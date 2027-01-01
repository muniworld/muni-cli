use muni_compiler::lexer::{lex, Tok};
use muni_compiler::model::{Agent, Kind, Program};
use muni_compiler::units::Dim;
use muni_compiler::Rat;
use muni_interfaces::{IntuitionLayer, Origin, TickRecord, World};
use muni_runtime::{Disturbance, Executor, Experiences, ExternalEngine, ExternalWorld, ReferenceLayer, SimWorld, TeamExecutor};
use std::io::{BufReader, BufWriter, Write};
use std::time::Duration;

struct Options {
    file: String,
    agent: Option<String>,
    ticks: u64,
    world: Option<Disturbance>,
    seed: Option<u64>,
    set: Vec<(String, String)>,
    engine: Option<String>,
    simulator: Option<String>,
    timeout: Duration,
    trace: Option<String>,
    experience: Option<String>,
    from: Origin,
    quiet: bool,
}

fn options(args: &[String]) -> Result<Options, String> {
    let mut o = Options {
        file: String::new(),
        agent: None,
        ticks: 30,
        world: None,
        seed: None,
        set: vec![],
        engine: None,
        simulator: None,
        timeout: Duration::from_millis(1000),
        trace: None,
        experience: None,
        from: Origin::Simulator,
        quiet: false,
    };
    let mut args = args.iter();
    while let Some(a) = args.next() {
        if a == "--quiet" {
            o.quiet = true;
            continue;
        }
        if !a.starts_with("--") {
            if !o.file.is_empty() {
                return Err("only one file can run at a time".into());
            }
            o.file = a.clone();
            continue;
        }
        if !["--agent", "--ticks", "--world", "--seed", "--set", "--engine", "--simulator", "--timeout", "--trace", "--experience", "--from"].contains(&a.as_str()) {
            return Err(format!("unknown option `{a}`"));
        }
        let v = args.next().ok_or_else(|| format!("`{a}` needs a value"))?;
        let number = || v.parse::<u64>().map_err(|_| format!("`{a}` needs a whole number, not `{v}`"));
        match a.as_str() {
            "--agent" => o.agent = Some(v.clone()),
            "--ticks" => o.ticks = number()?,
            "--seed" => o.seed = Some(number()?),
            "--timeout" => o.timeout = Duration::from_millis(number()?),
            "--engine" => o.engine = Some(v.clone()),
            "--simulator" => o.simulator = Some(v.clone()),
            "--trace" => o.trace = Some(v.clone()),
            "--experience" => o.experience = Some(v.clone()),
            "--from" => {
                o.from = match v.as_str() {
                    "device" => Origin::Device,
                    "simulator" => Origin::Simulator,
                    _ => return Err(format!("`--from` is device or simulator, not `{v}`")),
                }
            }
            "--set" => {
                let (n, v) = v.split_once('=').ok_or("`--set` looks like name=value")?;
                o.set.push((n.trim().into(), v.trim().into()));
            }
            _ => {
                o.world = Some(match v.as_str() {
                    "calm" => Disturbance::None,
                    "random" => Disturbance::Random,
                    "worst" => Disturbance::Worst,
                    _ => return Err(format!("`--world` is calm, random or worst, not `{v}`")),
                })
            }
        }
    }
    if o.file.is_empty() {
        return Err("which file should run?".into());
    }
    if o.simulator.is_some() && (o.world.is_some() || o.seed.is_some() || !o.set.is_empty()) {
        return Err("`--world`, `--seed` and `--set` are for the built-in world, so give such options to the simulator".into());
    }
    if o.from == Origin::Device && o.simulator.is_none() {
        return Err("`--from device` needs a program that talks to the device, so name it with `--simulator`".into());
    }
    Ok(o)
}

/// Reads a value such as `0.9m` for a sensed quantity of the agent.
fn value_for(agent: &Agent, name: &str, text: &str) -> Result<Rat, String> {
    let q = (agent.quantities.iter())
        .find(|q| q.name == name && matches!(q.kind, Kind::Sense { .. }))
        .ok_or_else(|| format!("`{}` does not sense `{name}`", agent.name))?;
    let toks = lex(text).map_err(|d| format!("`{text}`: {}", d[0].message))?;
    match toks.as_slice() {
        [(Tok::Number(v, dim), _), (Tok::Eof, _)] if *dim == q.dim => Ok(*v),
        [(Tok::Number(..), _), (Tok::Eof, _)] => Err(format!("`{name}` is a {}, but `{text}` is not", q.dim)),
        _ => Err(format!("`{text}` is not a value")),
    }
}

/// Splits a command such as `python3 room.py --outside 5`.
pub(crate) fn command(option: &str, text: &str) -> Result<(String, Vec<String>), String> {
    let mut words = text.split_whitespace().map(String::from);
    let program = words.next().ok_or_else(|| format!("`{option}` is empty"))?;
    Ok((program, words.collect()))
}

/// The experiences in a file, to which more can be added. They can be from many runs.
fn recall(file: &str, program: &Program, name: &str, from: Origin) -> Result<Experiences, String> {
    let mut all = Experiences::new(program, name, from).ok_or_else(|| format!("there is no `{name}`"))?;
    match std::fs::File::open(file) {
        Ok(f) => all.read(BufReader::new(f)).map_err(|e| format!("cannot read {file}: {e}"))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("cannot read {file}: {e}")),
    }
    // Find out now and not after a long run.
    std::fs::OpenOptions::new().append(true).create(true).open(file).map_err(|e| format!("cannot write {file}: {e}"))?;
    Ok(all)
}

/// Writes beside the file first, so that nothing is lost if this is interrupted.
fn remember(file: &str, all: &Experiences) -> Result<(), String> {
    let cannot = |e: std::io::Error| format!("cannot write {file}: {e}");
    let new = format!("{file}.new");
    all.write(BufWriter::new(std::fs::File::create(&new).map_err(cannot)?)).map_err(cannot)?;
    std::fs::rename(&new, file).map_err(cannot)
}

/// One agent, or a team of them.
enum Runner<'a> {
    One(Executor<'a>),
    Team(TeamExecutor<'a>),
}

pub fn run(args: &[String]) -> Result<bool, String> {
    let o = options(args)?;
    let report = crate::load(&o.file)?;
    let Some(program) = report.proved_program() else {
        println!("{}: NOT proved, so it will not run", o.file);
        return Ok(false);
    };
    let team = match &o.agent {
        None => program.teams.first(),
        Some(n) => program.teams.iter().find(|t| t.name == *n),
    };
    // What the world knows. For a team that is everything its members know.
    let whole = match (&o.agent, team) {
        (_, Some(t)) => &t.joint,
        (None, _) => program.agents.first().ok_or("this file has no agent")?,
        (Some(n), _) => {
            program.agents.iter().find(|a| a.name == *n).ok_or_else(|| format!("there is no agent `{n}`"))?
        }
    };

    // The two kinds are kept apart, so that a failure can be reported at the end.
    let mut simulator = match &o.simulator {
        None => None,
        Some(text) => {
            let (program, args) = command("--simulator", text)?;
            let world = ExternalWorld::start(&program, &args, whole, SIMULATOR_TIMEOUT)
                .map_err(|e| format!("cannot start the simulator `{program}`: {e}"))?;
            Some(world)
        }
    };
    let mut builtin_world = SimWorld::new(whole, o.world.unwrap_or(Disturbance::Random), o.seed.unwrap_or(1))
        .ok_or("cannot find a starting point for this agent")?;
    for (name, text) in &o.set {
        builtin_world.set(name, value_for(whole, name, text)?);
    }
    let mut external = match &o.engine {
        None => None,
        Some(text) => {
            let (program, args) = command("--engine", text)?;
            let engine = ExternalEngine::start(&program, &args, o.timeout)
                .map_err(|e| format!("cannot start the engine `{program}`: {e}"))?;
            Some(engine)
        }
    };
    let mut builtin = ReferenceLayer;
    let mut trace = match &o.trace {
        None => None,
        Some(f) => Some(BufWriter::new(std::fs::File::create(f).map_err(|e| format!("cannot write {f}: {e}"))?)),
    };

    let mut experience = match &o.experience {
        None => None,
        Some(f) => Some(recall(f, program, &whole.name, o.from)?),
    };
    let save = |all: &Option<Experiences>| match (all, &o.experience) {
        (Some(e), Some(f)) => remember(f, e),
        _ => Ok(()),
    };

    let mut totals = Totals::default();
    let mut runner = {
        let world: &mut dyn World = match &mut simulator {
            Some(w) => w,
            None => &mut builtin_world,
        };
        let started = match team {
            Some(t) => TeamExecutor::start(&report, Some(&t.name), world).map(Runner::Team),
            None => Executor::start(&report, Some(&whole.name), world).map(Runner::One),
        };
        started.map_err(|e| e.to_string())?
    };
    for tick in 0..o.ticks {
        // Somebody can stop a long run at any time.
        if tick % SAVE_EVERY == SAVE_EVERY - 1 {
            save(&experience)?;
        }
        let world: &mut dyn World = match &mut simulator {
            Some(w) => w,
            None => &mut builtin_world,
        };
        let layer: &mut dyn IntuitionLayer = match &mut external {
            Some(e) => e,
            None => &mut builtin,
        };
        let line = match &mut runner {
            Runner::One(ex) => {
                let r = match ex.step(world, layer) {
                    Ok(r) => r,
                    Err(e) => {
                        save(&experience)?;
                        return Err(e.to_string());
                    }
                };
                totals.add([&r].into_iter(), true);
                if !o.quiet {
                    println!("{:>4}  {}", r.tick, describe(whole, &r));
                }
                if let Some(e) = &mut experience {
                    e.see(&r);
                }
                serde_json::to_string(&r)
            }
            Runner::Team(ex) => {
                let r = match ex.step(world, layer) {
                    Ok(r) => r,
                    Err(e) => {
                        save(&experience)?;
                        return Err(e.to_string());
                    }
                };
                totals.add(r.members.values(), r.invariants_hold);
                for m in ex.team().members.iter().filter(|_| !o.quiet) {
                    println!("{:>4}  {}: {}", r.tick, m.name, describe(&program.agents[m.agent], &r.members[&m.name]));
                }
                if let Some(e) = &mut experience {
                    e.see_team(&r);
                }
                serde_json::to_string(&r)
            }
        };
        if let Some(t) = &mut trace {
            writeln!(t, "{}", line.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        }
    }
    if let Some(t) = &mut trace {
        t.flush().map_err(|e| e.to_string())?;
    }
    save(&experience)?;

    let name = external.as_ref().map_or(builtin.name(), |e| e.name());
    let place = simulator.as_ref().map_or(String::new(), |w| format!(" in {}", w.name()));
    println!(
        "{} ran for {} ticks{place} with the {name} intuition layer: {} chosen actions, {} fallbacks, goals met in {}, invariants {}",
        whole.name,
        o.ticks,
        totals.decisions - totals.fallbacks,
        totals.fallbacks,
        totals.goals_met,
        if totals.broken > 0 {
            format!("BROKEN in {}", totals.broken)
        } else if totals.uncovered > 0 {
            format!("held, but NOT PROVED in {} because an assumption was broken", totals.uncovered)
        } else {
            "always held".to_string()
        },
    );
    if let Some(why) = external.as_ref().and_then(|e| e.failure()) {
        eprintln!("muni: the intuition engine was stopped: {why}");
    }
    if let Some(why) = simulator.as_ref().and_then(|w| w.failure()) {
        eprintln!("muni: the simulator was stopped: {why}");
    }
    Ok(totals.broken + totals.uncovered == 0)
}

/// How many ticks of experience can get lost if a run is stopped.
const SAVE_EVERY: u64 = 1000;

/// Physics can take a while.
pub(crate) const SIMULATOR_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Default)]
pub(crate) struct Totals {
    /// One for each agent in each tick.
    pub decisions: u64,
    pub fallbacks: u64,
    /// These count ticks.
    pub goals_met: u64,
    pub broken: u64,
    pub uncovered: u64,
}

impl Totals {
    pub fn add<'r>(&mut self, records: impl Iterator<Item = &'r TickRecord>, shared: bool) {
        let (mut met, mut held, mut covered) = (true, shared, true);
        for r in records {
            self.decisions += 1;
            self.fallbacks += u64::from(r.fallback);
            met &= r.goal_gap == 0.0;
            held &= r.invariants_hold;
            covered &= r.breaches.is_empty();
        }
        self.goals_met += u64::from(met);
        self.broken += u64::from(!held);
        self.uncovered += u64::from(!covered);
    }
}

/// What happened, such as `gap=1.2m  -> come_closer(step=0.05m)  [space]`.
fn describe(agent: &Agent, r: &TickRecord) -> String {
    // Records are in base units, such as joules, and people read kilowatt hours.
    let show = |v: f64, d: Dim| format!("{}{}", (v / d.scale().to_f64() * 1000.0).round() / 1000.0 + 0.0, d.suffix());
    let values: Vec<String> = (agent.quantities.iter())
        .map(|q| format!("{}={}", q.name, show(r.values[&q.name], q.dim)))
        .collect();
    let args: Vec<String> = (agent.actions.iter())
        .filter(|a| a.name == r.action)
        .flat_map(|a| &a.params)
        .filter_map(|p| Some(format!("{}={}", p.name, show(*r.args.get(&p.name)?, p.dim))))
        .collect();
    let by = r.candidates.iter().find(|c| c.verdict == muni_interfaces::Verdict::Ran);
    let mut why = by.map_or("fallback".to_string(), |c| format!("{} {:.0}%", c.source, c.confidence * 100.0));
    if let Some(risk) = &r.risk {
        why.push_str(&format!(", {risk}"));
    }
    for b in &r.breaches {
        why.push_str(&format!(", ASSUMPTION BROKEN: {b}"));
    }
    format!("{}  -> {}({})  [{why}]", values.join("  "), r.action, args.join(", "))
}
