//! `muni practice`: tests an AI against a proven program, and lets it learn.
//!
//! The AI only ever suggests, so it can be as wrong as it likes while it learns. The
//! exam has the same runs every time, and they are never part of the lessons.

use crate::run::{command, Totals, SIMULATOR_TIMEOUT};
use muni_compiler::model::Agent;
use muni_compiler::Report;
use muni_interfaces::{CueQuery, IntuitionLayer, Reading, TickRecord, Verdict, World};
use muni_runtime::{Disturbance, Executor, ExternalEngine, ExternalWorld, ReferenceLayer, SimWorld};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::time::Duration;

struct Options {
    file: String,
    agent: Option<String>,
    engine: String,
    simulator: Option<String>,
    learn: Option<String>,
    lessons: String,
    rounds: u64,
    episodes: u64,
    ticks: u64,
    seed: u64,
    timeout: Duration,
}

fn options(args: &[String]) -> Result<Options, String> {
    let mut o = Options {
        file: String::new(),
        agent: None,
        engine: String::new(),
        simulator: None,
        learn: None,
        lessons: "lessons.jsonl".into(),
        rounds: 5,
        episodes: 20,
        ticks: 50,
        seed: 1,
        timeout: Duration::from_millis(1000),
    };
    let mut only_learning = None;
    let mut args = args.iter();
    while let Some(a) = args.next() {
        if !a.starts_with("--") {
            if !o.file.is_empty() {
                return Err("only one file can be practised at a time".into());
            }
            o.file = a.clone();
            continue;
        }
        let known = ["--agent", "--engine", "--simulator", "--learn", "--lessons", "--rounds", "--episodes", "--ticks", "--seed", "--timeout"];
        if !known.contains(&a.as_str()) {
            return Err(format!("unknown option `{a}`"));
        }
        let v = args.next().ok_or_else(|| format!("`{a}` needs a value"))?;
        let number = || v.parse::<u64>().map_err(|_| format!("`{a}` needs a whole number, not `{v}`"));
        let count = || number().and_then(|n| if n > 0 { Ok(n) } else { Err(format!("`{a}` must be at least 1")) });
        if ["--lessons", "--rounds"].contains(&a.as_str()) {
            only_learning = Some(a);
        }
        match a.as_str() {
            "--agent" => o.agent = Some(v.clone()),
            "--engine" => o.engine = v.clone(),
            "--simulator" => o.simulator = Some(v.clone()),
            "--learn" => o.learn = Some(v.clone()),
            "--lessons" => o.lessons = v.clone(),
            "--rounds" => o.rounds = count()?,
            "--episodes" => o.episodes = count()?,
            "--ticks" => o.ticks = count()?,
            "--seed" => o.seed = number()?,
            _ => o.timeout = Duration::from_millis(number()?),
        }
    }
    if o.file.is_empty() {
        return Err("which file should be practised?".into());
    }
    if o.engine.is_empty() {
        return Err("which AI should practise? Name it with `--engine`".into());
    }
    if let (Some(a), None) = (only_learning, &o.learn) {
        return Err(format!("`{a}` only means something together with `--learn`"));
    }
    Ok(o)
}

/// What one exam, or one round of practice, came to.
#[derive(Default)]
struct Marks {
    totals: Totals,
    /// Suggestions that were not proven safe at that moment, and all of them.
    refused: u64,
    suggestions: u64,
    gap: f64,
}

impl Marks {
    fn add(&mut self, r: &TickRecord) {
        self.totals.add([r].into_iter(), true);
        self.suggestions += r.candidates.len() as u64;
        self.refused += r.candidates.iter().filter(|c| c.verdict == Verdict::NotSafeNow).count() as u64;
        self.gap += r.goal_gap;
    }
    fn show(&self, name: &str) {
        let t = &self.totals;
        let ticks = t.decisions.max(1) as f64;
        println!(
            "{name:>9}  {:>10.1}%  {:>9.4}  {:>9} of {:<8} {:>8}  {:>6}",
            100.0 * t.goals_met as f64 / ticks,
            self.gap / ticks,
            self.refused,
            self.suggestions,
            t.fallbacks,
            t.broken,
        );
    }
}

/// What the program does on its own, when no cue ever matches.
struct Silence;

impl IntuitionLayer for Silence {
    fn name(&self) -> String {
        "silence".into()
    }
    fn read(&mut self, _: &CueQuery) -> Option<Reading> {
        None
    }
}

/// Who takes an exam or practises.
enum Student {
    Nobody(Silence),
    Builtin(ReferenceLayer),
    Ai(ExternalEngine),
}

struct School<'a> {
    o: &'a Options,
    report: &'a Report,
    agent: &'a Agent,
    /// Rules or assumptions that were broken in any run, lessons included.
    broken: u64,
    uncovered: u64,
}

impl School<'_> {
    /// Starts the AI anew, so that it reads what it has learned.
    fn ai(&self, round: u64, practice: bool) -> Result<Student, String> {
        // So that an AI can try new things while it practises, and only then.
        std::env::set_var("MUNI_PRACTICE", if practice { "1" } else { "0" });
        std::env::set_var("MUNI_SEED", self.o.seed.wrapping_add(round).to_string());
        let (program, args) = command("--engine", &self.o.engine)?;
        ExternalEngine::start(&program, &args, self.o.timeout)
            .map(Student::Ai)
            .map_err(|e| format!("cannot start the engine `{program}`: {e}"))
    }
    /// The same runs for everyone who takes the exam.
    fn exam(&mut self, name: &str, student: Student) -> Result<(), String> {
        self.runs(student, None, None).map(|m| m.show(name))
    }
    /// Runs all episodes, as an exam or as the practice of a round.
    fn runs(&mut self, mut student: Student, practice: Option<u64>, mut lessons: Option<&mut BufWriter<File>>) -> Result<Marks, String> {
        let mut marks = Marks::default();
        for episode in 0..self.o.episodes {
            // Every exam has the same runs. Practice never has those, and never repeats.
            let number = practice.map_or(0, |round| round * self.o.episodes) + episode;
            let seed = self.o.seed.wrapping_add(number);
            let mut builtin;
            let mut simulator;
            let world: &mut dyn World = match &self.o.simulator {
                Some(text) => {
                    std::env::set_var("MUNI_SEED", seed.to_string());
                    let (program, args) = command("--simulator", text)?;
                    simulator = ExternalWorld::start(&program, &args, self.agent, SIMULATOR_TIMEOUT)
                        .map_err(|e| format!("cannot start the simulator `{program}`: {e}"))?;
                    &mut simulator
                }
                None => {
                    let kind = if episode % 2 == 0 { Disturbance::Random } else { Disturbance::Worst };
                    builtin = SimWorld::new(self.agent, kind, seed).ok_or("cannot find a starting point for this agent")?;
                    &mut builtin
                }
            };
            let mut ex = Executor::start(self.report, Some(&self.agent.name), world).map_err(|e| e.to_string())?;
            let mut before: Option<TickRecord> = None;
            for _ in 0..self.o.ticks {
                let layer: &mut dyn IntuitionLayer = match &mut student {
                    Student::Nobody(s) => s,
                    Student::Builtin(s) => s,
                    Student::Ai(s) => s,
                };
                let r = ex.step(world, layer).map_err(|e| e.to_string())?;
                if let Student::Ai(engine) = &student {
                    if let Some(why) = engine.failure() {
                        return Err(format!("the engine was stopped: {why}"));
                    }
                }
                marks.add(&r);
                if let (Some(out), Some(b)) = (lessons.as_mut(), &before) {
                    // What a suggestion was good for shows one tick later.
                    let lesson = serde_json::json!({ "round": practice, "episode": episode, "tick": b, "next_goal_gap": r.goal_gap });
                    writeln!(out, "{lesson}").map_err(|e| format!("cannot write {}: {e}", self.o.lessons))?;
                }
                before = Some(r);
            }
        }
        self.broken += marks.totals.broken;
        self.uncovered += marks.totals.uncovered;
        Ok(marks)
    }
}

pub fn practice(args: &[String]) -> Result<bool, String> {
    let o = options(args)?;
    let report = crate::load(&o.file)?;
    let Some(program) = report.proved_program() else {
        println!("{}: NOT proved, so nobody can practise with it", o.file);
        return Ok(false);
    };
    let agent = match &o.agent {
        None => program.agents.first().ok_or("this file has no agent")?,
        Some(n) => program.agents.iter().find(|a| a.name == *n).ok_or_else(|| format!("there is no agent `{n}`"))?,
    };
    if agent.goals.is_empty() {
        eprintln!("muni: `{}` has no `goal`, so the exam cannot say how useful the AI is", agent.name);
    }
    let mut school = School { o: &o, report: &report, agent, broken: 0, uncovered: 0 };

    println!("{}: {} runs of {} ticks for each exam", agent.name, o.episodes, o.ticks);
    println!("     exam    goals met   goal gap    refused suggestions   fallback  broken");
    // Without these nobody could tell what the AI adds to the program.
    school.exam("no AI", Student::Nobody(Silence))?;
    school.exam("built-in", Student::Builtin(ReferenceLayer))?;
    let ai = school.ai(0, false)?;
    school.exam(if o.learn.is_some() { "before" } else { "your AI" }, ai)?;
    if let Some(learn) = &o.learn {
        let (learner, args) = command("--learn", learn)?;
        let cannot = |e: std::io::Error| format!("cannot write {}: {e}", o.lessons);
        let mut lessons = BufWriter::new(File::create(&o.lessons).map_err(cannot)?);
        for round in 1..=o.rounds {
            let ai = school.ai(round, true)?;
            school.runs(ai, Some(round), Some(&mut lessons))?;
            lessons.flush().map_err(cannot)?;
            let status = std::process::Command::new(&learner)
                .args(&args)
                .arg(&o.lessons)
                .stdout(std::io::stderr())
                .status()
                .map_err(|e| format!("cannot start `{learner}`: {e}"))?;
            if !status.success() {
                return Err(format!("`{learn}` failed in round {round}: {status}"));
            }
            let ai = school.ai(round, false)?;
            school.exam(&format!("round {round}"), ai)?;
        }
    }
    let (broken, uncovered) = (school.broken, school.uncovered);
    println!(
        "invariants {}{}",
        if broken > 0 { format!("BROKEN in {broken} ticks") } else { "always held".into() },
        match (uncovered, &o.learn) {
            (0, Some(_)) => ", also while it was learning".to_string(),
            (0, None) => String::new(),
            (n, _) => format!(", but NOT PROVED in {n} ticks because an assumption was broken"),
        },
    );
    Ok(broken + uncovered == 0)
}
