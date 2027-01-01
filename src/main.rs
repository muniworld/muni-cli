//! The `muni` command.

mod lsp;
mod practice;
mod run;

use muni_compiler::diag::closest;
use muni_compiler::library;
use muni_compiler::{check, Domain, IntentState, Report, Severity};
use std::process::ExitCode;
use std::time::Instant;

const HELP: &str = "\
muni - check, run and edit Muni programs

Usage:
  muni check <file>... [--proofs]   Check programs and prove their invariants
  muni run <file> [options]         Run a proven program in a simulated world
  muni practice <file> --engine <command> [options]
                                    Test an AI with a proven program, or let it learn from it
  muni new <file>                   Create a small program to start from
  muni intents                      List every intent state
  muni parts [name]                 List the standard library, or show one part
  muni lsp                          Start the language server for editors
  muni help | --version

Options for `muni run`:
  --agent <name>       Which agent or team to run (default: the first team, or else the first agent)
  --ticks <n>          How long to run (default: 30)
  --world <kind>       calm, random or worst (default: random)
  --seed <n>           Repeats the same random run (default: 1)
  --set <name=value>   Starting value of a sensed quantity, as in --set human.stress=0.4
  --simulator <command>  A program that is the world, instead of the built-in one
  --engine <command>   An intuition engine to use instead of the built-in one
  --timeout <ms>       How long the engine may think about one cue (default: 1000)
  --trace <file>       Write everything that happened, one JSON object per tick
  --experience <file>  Add what was done and what came of it to this file
  --from <where>       device if --simulator talks to a real one (default: simulator)
  --quiet              Only print the summary

Options for `muni practice`, besides --agent, --engine, --simulator, --timeout and --seed:
  --episodes <n>       How many runs make one exam (default: 20)
  --ticks <n>          How long each run is (default: 50)
  --learn <command>    Called after every round of practice, with the file of lessons as its
                       last argument. Without it there is one exam and no practice
  --rounds <n>         How often to practise and learn (default: 5)
  --lessons <file>     Where the lessons go, one JSON object per tick (default: lessons.jsonl)
";

const TEMPLATE: &str = r#"// A robot that keeps its distance from a person.
// Try `muni check` and `muni run` on this file, then change the numbers.

agent Greeter {
  state: observed.seeing
  intent: aligned.gentle

  // The person can move up to 10cm per tick on their own.
  sense distance(self, human): length in 0m..5m drift 10cm

  start when distance(self, human) >= 1m

  reflex step_back {
    distance(self, human) += 15cm
  }

  action come_closer(step: length in 0cm..20cm)
    requires distance(self, human) >= 1.3m
  {
    distance(self, human) -= step
  }

  // Runs whenever nothing else is allowed.
  fallback step_back

  perceive space {
    when distance(self, human) is sensed with "wide open" {
      intend gently.come_closer()
    }
  }

  invariant personal_space {
    assert distance(self, human) >= 1m
  }

  goal chat {
    prefer distance(self, human) <= 1.5m
  }
}
"#;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest = args.get(1..).unwrap_or_default();
    let result = match args.first().map(String::as_str) {
        Some("check") => check_files(rest),
        Some("run") => run::run(rest),
        Some("practice") => practice::practice(rest),
        Some("new") => new_file(rest),
        Some("intents") => {
            intents();
            Ok(true)
        }
        Some("parts") => parts(rest),
        Some("lsp") => lsp::serve(std::io::stdin().lock(), std::io::stdout().lock())
            .map(|()| true)
            .map_err(|e| e.to_string()),
        Some("--version" | "-V" | "version") => {
            println!("muni {}", env!("CARGO_PKG_VERSION"));
            Ok(true)
        }
        Some("help" | "--help" | "-h") => {
            print!("{HELP}");
            Ok(true)
        }
        None => Err(format!("no command given\n\n{HELP}")),
        Some(other) => Err(format!("unknown command `{other}`\n\n{HELP}")),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        // The program has problems, and they have been printed.
        Ok(false) => ExitCode::from(1),
        // The command itself could not be carried out.
        Err(message) => {
            eprintln!("muni: {message}");
            ExitCode::from(2)
        }
    }
}

/// Reads and checks a file, and prints what is wrong with it.
fn load(file: &str) -> Result<Report, String> {
    let src = std::fs::read_to_string(file).map_err(|e| format!("cannot read {file}: {e}"))?;
    let report = check(&src);
    for d in &report.diagnostics {
        eprintln!("{}", d.render(file, &src));
    }
    Ok(report)
}

fn check_files(args: &[String]) -> Result<bool, String> {
    let (flags, files): (Vec<_>, Vec<_>) = args.iter().partition(|a| a.starts_with("--"));
    if let Some(f) = flags.iter().find(|f| **f != "--proofs") {
        return Err(format!("unknown option `{f}`"));
    }
    if files.is_empty() {
        return Err("which file should be checked?".into());
    }
    let mut ok = true;
    for file in files {
        let started = Instant::now();
        let report = load(file)?;
        let ms = started.elapsed().as_secs_f64() * 1000.0;
        if !flags.is_empty() {
            for p in &report.proofs {
                println!("  proved: {}", p.claim);
            }
        }
        if report.is_proved() {
            println!("{file}: proved, {} claims in {ms:.1} ms", report.proofs.len());
        } else {
            let n = report.diagnostics.iter().filter(|d| d.severity == Severity::Error).count();
            println!("{file}: NOT proved, {n} error{}", if n == 1 { "" } else { "s" });
            ok = false;
        }
    }
    Ok(ok)
}

fn new_file(args: &[String]) -> Result<bool, String> {
    let [file] = args else {
        return Err("give one file name, as in `muni new greeter.muni`".into());
    };
    // `create_new` never overwrites an existing file.
    let mut f = std::fs::File::create_new(file).map_err(|e| format!("cannot create {file}: {e}"))?;
    std::io::Write::write_all(&mut f, TEMPLATE.as_bytes()).map_err(|e| e.to_string())?;
    println!("created {file}; next, try `muni check {file}` and `muni run {file}`");
    Ok(true)
}

fn parts(args: &[String]) -> Result<bool, String> {
    let all = library::entries();
    match args {
        [] => {
            for e in &all {
                println!("{}\n  {}\n", e.path, e.about);
            }
            println!("`muni parts <name>` shows the source of a part.");
            Ok(true)
        }
        [name] => {
            // `keep_distance` is enough, without the module.
            let hit = all.iter().find(|e| e.path == *name || e.path.rsplit('.').next() == Some(name));
            let e = hit.ok_or_else(|| {
                let names = all.iter().flat_map(|e| [e.path.as_str(), e.path.rsplit('.').next().unwrap_or("")]);
                match closest(name, names) {
                    Some(c) => format!("there is no part `{name}`; did you mean `{c}`?"),
                    None => format!("there is no part `{name}`; `muni parts` lists them all"),
                }
            })?;
            println!("// {}\n//\n{}", e.path, e.source);
            Ok(true)
        }
        _ => Err("give one name, as in `muni parts keep_distance`".into()),
    }
}

fn intents() {
    for d in Domain::ALL {
        println!("{}", d.name());
        for i in IntentState::all().filter(|i| i.domain() == d) {
            println!("  {:<20} {}", i.to_string(), i.meaning());
        }
    }
}
