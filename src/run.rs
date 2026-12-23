use muni_compiler::lexer::{lex, Tok};
use muni_compiler::model::{Agent, Kind};
use muni_compiler::Rat;
use muni_interfaces::{IntuitionLayer, TickRecord};
use muni_runtime::{Disturbance, Executor, ExternalEngine, ReferenceLayer, SimWorld};
use std::io::{BufWriter, Write};
use std::time::Duration;

struct Options {
    file: String,
    agent: Option<String>,
    ticks: u64,
    world: Disturbance,
    seed: u64,
    set: Vec<(String, String)>,
    engine: Option<String>,
    timeout: Duration,
    trace: Option<String>,
    quiet: bool,
}

fn options(args: &[String]) -> Result<Options, String> {
    let mut o = Options {
        file: String::new(),
        agent: None,
        ticks: 30,
        world: Disturbance::Random,
        seed: 1,
        set: vec![],
        engine: None,
        timeout: Duration::from_millis(1000),
        trace: None,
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
        if !["--agent", "--ticks", "--world", "--seed", "--set", "--engine", "--timeout", "--trace"].contains(&a.as_str()) {
            return Err(format!("unknown option `{a}`"));
        }
        let v = args.next().ok_or_else(|| format!("`{a}` needs a value"))?;
        let number = || v.parse::<u64>().map_err(|_| format!("`{a}` needs a whole number, not `{v}`"));
        match a.as_str() {
            "--agent" => o.agent = Some(v.clone()),
            "--ticks" => o.ticks = number()?,
            "--seed" => o.seed = number()?,
            "--timeout" => o.timeout = Duration::from_millis(number()?),
            "--engine" => o.engine = Some(v.clone()),
            "--trace" => o.trace = Some(v.clone()),
            "--set" => {
                let (n, v) = v.split_once('=').ok_or("`--set` looks like name=value")?;
                o.set.push((n.trim().into(), v.trim().into()));
            }
            _ => {
                o.world = match v.as_str() {
                    "calm" => Disturbance::None,
                    "random" => Disturbance::Random,
                    "worst" => Disturbance::Worst,
                    _ => return Err(format!("`--world` is calm, random or worst, not `{v}`")),
                }
            }
        }
    }
    if o.file.is_empty() {
        return Err("which file should run?".into());
    }
    Ok(o)
}

/// Reads a value such as `0.9m` for a sensed quantity of the agent.
fn value_for(agent: &Agent, name: &str, text: &str) -> Result<Rat, String> {
    let q = (agent.quantities.iter())
        .find(|q| q.name == name && matches!(q.kind, Kind::Sense { .. }))
        .ok_or_else(|| format!("`{}` does not sense `{name}`", agent.name))?;
    let toks = lex(text).map_err(|d| format!("`{text}`: {}", d.message))?;
    match toks.as_slice() {
        [(Tok::Number(v, dim), _), (Tok::Eof, _)] if *dim == q.dim => Ok(*v),
        [(Tok::Number(..), _), (Tok::Eof, _)] => Err(format!("`{name}` is a {}, but `{text}` is not", q.dim)),
        _ => Err(format!("`{text}` is not a value")),
    }
}

pub fn run(args: &[String]) -> Result<bool, String> {
    let o = options(args)?;
    let report = crate::load(&o.file)?;
    let Some(program) = report.proved_program() else {
        println!("{}: NOT proved, so it will not run", o.file);
        return Ok(false);
    };
    let agent = match &o.agent {
        None => program.agents.first().ok_or("this file has no agent")?,
        Some(n) => program.agents.iter().find(|a| a.name == *n).ok_or_else(|| format!("there is no agent `{n}`"))?,
    };
    let mut world = SimWorld::new(agent, o.world, o.seed).ok_or("cannot find a starting point for this agent")?;
    for (name, text) in &o.set {
        world.set(name, value_for(agent, name, text)?);
    }

    // The two kinds are kept apart, so that a failure can be reported at the end.
    let mut external = match &o.engine {
        None => None,
        Some(command) => {
            let mut words = command.split_whitespace().map(String::from);
            let program = words.next().ok_or("`--engine` is empty")?;
            let engine = ExternalEngine::start(&program, &words.collect::<Vec<_>>(), o.timeout)
                .map_err(|e| format!("cannot start the engine `{program}`: {e}"))?;
            Some(engine)
        }
    };
    let mut builtin = ReferenceLayer;
    let mut trace = match &o.trace {
        None => None,
        Some(f) => Some(BufWriter::new(std::fs::File::create(f).map_err(|e| format!("cannot write {f}: {e}"))?)),
    };

    let mut ex = Executor::start(&report, Some(&agent.name), &mut world).map_err(|e| e.to_string())?;
    let mut totals = Totals::default();
    for _ in 0..o.ticks {
        let layer: &mut dyn IntuitionLayer = match &mut external {
            Some(e) => e,
            None => &mut builtin,
        };
        let r = ex.step(&mut world, layer).map_err(|e| e.to_string())?;
        totals.add(&r);
        if !o.quiet {
            println!("{}", describe(agent, &r));
        }
        if let Some(t) = &mut trace {
            serde_json::to_writer(&mut *t, &r).map_err(|e| e.to_string())?;
            t.write_all(b"\n").map_err(|e| e.to_string())?;
        }
    }
    if let Some(t) = &mut trace {
        t.flush().map_err(|e| e.to_string())?;
    }

    let name = external.as_ref().map_or(builtin.name(), |e| e.name());
    println!(
        "{} ran for {} ticks with the {name} intuition layer: {} chosen actions, {} fallbacks, goals met in {}, invariants {}",
        agent.name,
        totals.ticks,
        totals.ticks - totals.fallbacks,
        totals.fallbacks,
        totals.goals_met,
        if totals.broken == 0 { "always held".to_string() } else { format!("BROKEN in {}", totals.broken) },
    );
    if let Some(why) = external.as_ref().and_then(|e| e.failure()) {
        eprintln!("muni: the intuition engine was stopped: {why}");
    }
    Ok(totals.broken == 0)
}

#[derive(Default)]
struct Totals {
    ticks: u64,
    fallbacks: u64,
    goals_met: u64,
    broken: u64,
}

impl Totals {
    fn add(&mut self, r: &TickRecord) {
        self.ticks += 1;
        self.fallbacks += u64::from(r.fallback);
        self.goals_met += u64::from(r.goal_gap == 0.0);
        self.broken += u64::from(!r.invariants_hold || !r.breaches.is_empty());
    }
}

/// One line per tick, such as `  3  gap=1.2m  -> come_closer(step=0.05m)  [space]`.
fn describe(agent: &Agent, r: &TickRecord) -> String {
    let round = |v: f64| (v * 1000.0).round() / 1000.0 + 0.0;
    let values: Vec<String> = (agent.quantities.iter())
        .map(|q| format!("{}={}{}", q.name, round(r.values[&q.name]), q.dim.suffix()))
        .collect();
    let args: Vec<String> = (agent.actions.iter())
        .filter(|a| a.name == r.action)
        .flat_map(|a| &a.params)
        .filter_map(|p| Some(format!("{}={}{}", p.name, round(*r.args.get(&p.name)?), p.dim.suffix())))
        .collect();
    let by = r.candidates.iter().find(|c| c.verdict == muni_interfaces::Verdict::Ran);
    let mut why = by.map_or("fallback".to_string(), |c| format!("{} {:.0}%", c.source, c.confidence * 100.0));
    if let Some(risk) = &r.risk {
        why.push_str(&format!(", {risk}"));
    }
    for b in &r.breaches {
        why.push_str(&format!(", ASSUMPTION BROKEN: {b}"));
    }
    format!("{:>4}  {}  -> {}({})  [{why}]", r.tick, values.join("  "), r.action, args.join(", "))
}
