use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn muni(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_muni")).args(args).output().unwrap()
}
fn out(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}
fn err(o: &Output) -> String {
    String::from_utf8(o.stderr.clone()).unwrap()
}
fn temp(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_file(&dir);
    dir
}

const TOO_CLOSE: &str = "tests/programs/too_close.muni";

#[test]
fn a_new_program_can_be_checked_and_run() {
    let file = temp("new.muni");
    let f = file.to_str().unwrap();
    assert!(muni(&["new", f]).status.success());
    // Never overwrites.
    assert_eq!(muni(&["new", f]).status.code(), Some(2));
    let o = muni(&["check", f, "--proofs"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(out(&o).contains("proved: `distance(self, human) >= 1m` holds after `come_closer`"), "{}", out(&o));

    let trace = temp("new.jsonl");
    let o = muni(&["run", f, "--ticks", "200", "--world", "worst", "--set", "distance(self, human)=4m", "--trace", trace.to_str().unwrap()]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(out(&o).contains("invariants always held") && out(&o).contains("come_closer(step="), "{}", out(&o));
    let lines = std::fs::read_to_string(trace).unwrap();
    assert_eq!(lines.lines().count(), 200);
    let first: serde_json::Value = serde_json::from_str(lines.lines().next().unwrap()).unwrap();
    assert_eq!(first["values"]["distance(self, human)"], 4.0);
}

/// It scales a number in every tick, and its invariant only repeats the range of a sensor.
#[test]
fn a_program_with_a_warning_still_runs_and_keeps_running() {
    let file = temp("fades.muni");
    let source = "agent Lamp {
  state: observed.seeing
  intent: aligned.careful
  sense room: ratio in 10%..1
  var level: ratio in 0..1 = 1
  reflex fade { level = level * 0.93 }
  fallback fade
  invariant lit { assert room >= 10% }
}";
    std::fs::write(&file, source).unwrap();
    let f = file.to_str().unwrap();
    let o = muni(&["check", f]);
    assert!(o.status.success() && err(&o).contains("warning: `room >= 10%` is assumed here"), "{}", err(&o));
    let o = muni(&["run", f, "--ticks", "500", "--quiet"]);
    assert!(o.status.success() && out(&o).contains("invariants always held"), "{}{}", out(&o), err(&o));
}

#[test]
fn an_unsafe_program_is_explained_and_does_not_run() {
    let o = muni(&["check", TOO_CLOSE]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("counterexample: ") && err(&o).contains("too_close.muni:"), "{}", err(&o));
    let o = muni(&["run", TOO_CLOSE]);
    assert_eq!(o.status.code(), Some(1));
    assert!(out(&o).contains("will not run") && !out(&o).contains("->"));
}

#[test]
fn mistakes_on_the_command_line_are_explained() {
    let file = temp("mistakes.muni");
    let f = file.to_str().unwrap();
    muni(&["new", f]);
    for (args, message) in [
        (vec!["fly"], "unknown command `fly`"),
        (vec!["check"], "which file"),
        (vec!["check", "/no/such.muni"], "cannot read"),
        (vec!["run", f, "--tikcs", "3"], "unknown option `--tikcs`"),
        (vec!["run", f, "--ticks", "many"], "whole number"),
        (vec!["run", f, "--set", "distance(self, human)=4N"], "is a length"),
        (vec!["run", f, "--set", "mood=1"], "does not sense `mood`"),
        (vec!["run", f, "--set", "distance(self, human)=0.5m"], "is not true"),
        (vec!["run", f, "--set", "distance(self, human)=9m"], "is not true"),
        (vec!["run", f, "--engine", "/no/such/engine"], "cannot start the engine"),
        (vec!["run", f, "--simulator", "/no/such/world"], "cannot start the simulator"),
        (vec!["run", f, "--simulator", "x", "--seed", "2"], "for the built-in world"),
        (vec!["run", f, "--agent", "Nobody"], "no agent `Nobody`"),
    ] {
        let o = muni(&args);
        assert_eq!(o.status.code(), Some(2), "{args:?}");
        assert!(err(&o).contains(message), "{args:?}: {}", err(&o));
    }
}

const PUMPS: &str = "tests/programs/pumps.muni";

#[test]
fn a_team_runs_together() {
    let trace = temp("pumps.jsonl");
    let o = muni(&["run", PUMPS, "--ticks", "50", "--world", "worst", "--set", "north.tank.volume=30L", "--trace", trace.to_str().unwrap()]);
    let text = out(&o);
    assert!(o.status.success(), "{text}{}", err(&o));
    assert!(text.contains("   0  north: tank.volume=30L") && text.contains("   0  south: tank.volume=30L"), "{text}");
    assert!(text.contains("Pumps ran for 50 ticks") && text.contains("always held"), "{text}");
    let line = std::fs::read_to_string(trace).unwrap();
    let first: serde_json::Value = serde_json::from_str(line.lines().next().unwrap()).unwrap();
    assert_eq!(first["members"]["south"]["action"], "fill");
    // One of them can still be tried alone.
    let alone = out(&muni(&["run", PUMPS, "--agent", "Pump", "--ticks", "1"]));
    assert!(alone.contains("Pump ran for 1 ticks"), "{alone}");
}

#[cfg(unix)]
#[test]
fn a_simulator_can_be_the_world() {
    use std::os::unix::fs::PermissionsExt;
    // A tank with a leak that is larger than the program assumes, from the third tick on.
    let file = temp("leak.sh");
    let script = r#"#!/bin/sh
read hello
echo '{"type":"hello","protocol":1,"name":"leaking tank","values":{"tank.volume":50,"owner.thirst":0}}'
for v in 52 54 40; do
  read act; n=$((n+1))
  echo "{\"type\":\"values\",\"id\":$n,\"values\":{\"tank.volume\":$v,\"owner.thirst\":0}}"
done
"#;
    std::fs::write(&file, script).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    let run = |ticks: &str| muni(&["run", PUMPS, "--agent", "Pump", "--ticks", ticks, "--simulator", file.to_str().unwrap()]);
    let o = run("3");
    assert!(o.status.success() && out(&o).contains("in leaking tank with"), "{}{}", out(&o), err(&o));
    let o = run("4");
    assert_eq!(o.status.code(), Some(1));
    assert!(out(&o).contains("ASSUMPTION BROKEN: `tank.volume` is 40L"), "{}", out(&o));
    assert!(out(&o).contains("NOT PROVED in 1"), "{}", out(&o));
}

#[test]
fn the_standard_library_can_be_listed_and_used() {
    let all = out(&muni(&["parts"]));
    assert!(all.contains("std.space.keep_distance\n  Never lets anyone"), "{all}");
    for name in ["keep_distance", "std.space.keep_distance"] {
        let one = out(&muni(&["parts", name]));
        assert!(one.contains("part keep_distance(") && !one.contains("part approach("), "{one}");
    }
    let o = muni(&["parts", "keep_distanc"]);
    assert!(o.status.code() == Some(2) && err(&o).contains("did you mean `keep_distance`"), "{}", err(&o));

    let file = temp("parts.muni");
    let agent = "agent A { state: observed.seeing intent: aligned.careful tick: 100ms\n";
    std::fs::write(&file, format!("{agent}use std.space.keep_distance(other = human) }}")).unwrap();
    let o = muni(&["run", file.to_str().unwrap(), "--world", "worst", "--ticks", "100"]);
    assert!(o.status.success() && out(&o).contains("invariants always held"), "{}{}", out(&o), err(&o));
    std::fs::write(&file, format!("{agent}use std.space.keep_distance(other = human, nearest = 6m) }}")).unwrap();
    let o = muni(&["check", file.to_str().unwrap()]);
    assert!(o.status.code() == Some(1) && err(&o).contains("this is inside `std.space.keep_distance`"), "{}", err(&o));
}

#[cfg(unix)]
#[test]
fn an_engine_that_crashes_does_not_stop_the_run() {
    let file = temp("engine.muni");
    let f = file.to_str().unwrap();
    muni(&["new", f]);
    let engine = temp("engine.sh");
    std::fs::write(&engine, "read l; echo '{\"type\":\"hello\",\"protocol\":1,\"name\":\"flaky\"}'; read l; exit 1\n").unwrap();
    let o = muni(&["run", f, "--ticks", "20", "--set", "distance(self, human)=4m", "--engine", &format!("sh {}", engine.display())]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(out(&o).contains("flaky") && out(&o).contains("20 fallbacks"), "{}", out(&o));
    assert!(err(&o).contains("engine was stopped"), "{}", err(&o));
}

#[test]
fn the_language_server_reports_errors_and_explains_intents() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_muni"))
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let doc = serde_json::json!({ "uri": "file:///a.muni", "text": "// first line\nagent A { state: observed.seeing intent: risk.bias use std.touch.soft_hold }" });
    // The editor counts the robot as two units, although it is one character.
    let line = "agent B { perceive p { when x is sensed with \"🤖\" oops";
    let column = line[..line.find("oops").unwrap()].encode_utf16().count();
    let emoji = serde_json::json!({ "uri": "file:///b.muni", "text": line });
    let messages = [
        serde_json::json!({ "id": 1, "method": "initialize", "params": {} }),
        serde_json::json!({ "method": "textDocument/didOpen", "params": { "textDocument": doc } }),
        serde_json::json!({ "method": "textDocument/didOpen", "params": { "textDocument": emoji } }),
        serde_json::json!({ "id": 2, "method": "textDocument/hover", "params": {
            "textDocument": { "uri": "file:///a.muni" }, "position": { "line": 1, "character": 22 } } }),
        serde_json::json!({ "id": 5, "method": "textDocument/hover", "params": {
            "textDocument": { "uri": "file:///a.muni" }, "position": { "line": 1, "character": 60 } } }),
        serde_json::json!({ "id": 3, "method": "no/such", "params": {} }),
        serde_json::json!({ "id": 4, "method": "shutdown" }),
        serde_json::json!({ "method": "exit" }),
    ];
    let mut stdin = child.stdin.take().unwrap();
    for m in messages {
        let body = m.to_string();
        write!(stdin, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    }
    drop(stdin);
    let o = child.wait_with_output().unwrap();
    assert!(o.status.success());
    let text = out(&o);
    assert!(text.contains("must be constructive") && text.contains(r#""start":{"character":41,"line":1}"#), "{text}");
    assert!(text.contains(&format!(r#""start":{{"character":{column},"line":0}}"#)), "{column}: {text}");
    assert!(text.contains("**observed.seeing**: visual input"), "{text}");
    assert!(text.contains("part soft_hold(strongest: force = 5N)"), "{text}");
    assert!(text.contains("no such method"), "{text}");
}

/// A room whose compressor has to rest, so that no single fallback fits.
const HEAT_PUMP: &str = "tests/programs/heat_pump.muni";

#[test]
fn a_fallback_can_have_an_order() {
    let o = muni(&["check", HEAT_PUMP, "--proofs"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(out(&o).contains("a fallback is allowed in every situation: `heat`, `cool`, `wait`"), "{}", out(&o));
    let o = muni(&["run", HEAT_PUMP, "--ticks", "300", "--world", "worst", "--set", "room.temperature=20degC", "--set", "people.cold=0"]);
    let text = out(&o);
    assert!(o.status.success() && text.contains("invariants always held"), "{text}{}", err(&o));
    for action in ["heat", "cool", "wait"] {
        assert!(text.contains(&format!("-> {action}()")), "`{action}` never ran: {text}");
    }
    let file = temp("gap.muni");
    std::fs::write(&file, std::fs::read_to_string(HEAT_PUMP).unwrap().replace(" else wait", "")).unwrap();
    let o = muni(&["check", file.to_str().unwrap()]);
    assert!(!o.status.success() && err(&o).contains("no fallback is allowed"), "{}", err(&o));
}

/// Amounts as near to a wish as is allowed, sensors that are not exact, and one that is late.
#[test]
fn what_nobody_knows_for_sure_is_taken_into_account() {
    for (name, claim, change) in [
        ("follower", "holds after `walk`", ("distance(self, human) - pace * tick >= 60cm", "distance(self, human) - pace * tick >= 50cm")),
        ("balance", "`ankle + board <= 7deg` holds after `lean`", ("give or take 0.5deg", "give or take 1.5deg")),
        ("chip", "`chip <= LIMIT` holds after `run`", ("<= LIMIT - 0.15degC", "<= LIMIT")),
    ] {
        let file = format!("tests/programs/{name}.muni");
        let o = muni(&["check", &file, "--proofs"]);
        assert!(o.status.success() && out(&o).contains(claim), "{name}: {}{}", out(&o), err(&o));
        for world in ["worst", "random"] {
            let o = muni(&["run", &file, "--ticks", "200", "--world", world, "--quiet"]);
            assert!(o.status.success() && out(&o).contains("invariants always held"), "{name}: {}{}", out(&o), err(&o));
        }
        let source = std::fs::read_to_string(&file).unwrap();
        assert!(source.contains(change.0), "{name}");
        let changed = temp(&format!("changed_{name}.muni"));
        std::fs::write(&changed, source.replace(change.0, change.1)).unwrap();
        let o = muni(&["check", changed.to_str().unwrap()]);
        assert!(!o.status.success() && err(&o).contains("cannot prove"), "{name}: {}", err(&o));
    }
}

/// Two thermometers that belong together, and a drift that depends on the situation.
const KETTLE: &str = "tests/programs/kettle.muni";
/// Two fans that shake one bed, in step or against each other.
const FANS: &str = "tests/programs/fans.muni";

#[test]
fn relations_and_waves_are_proved_and_run() {
    for (file, claim, change, broken) in [
        (KETTLE, "from `relation thermometers` holds after `open_the_vent`", ("- lower.reading <= 2degC", "- lower.reading <= 9degC"), "cannot prove"),
        (FANS, "`size(left.shake at 0deg + right.shake at fans.apart) <= 4N` holds after `blow_firmly`", ("fans.apart >= 115deg\n", "fans.apart >= 60deg\n"), "cannot prove"),
    ] {
        let o = muni(&["check", file, "--proofs"]);
        assert!(o.status.success() && out(&o).contains(claim), "{file}: {}{}", out(&o), err(&o));
        let o = muni(&["run", file, "--ticks", "200", "--world", "worst", "--quiet"]);
        assert!(o.status.success() && out(&o).contains("invariants always held"), "{file}: {}{}", out(&o), err(&o));
        let source = std::fs::read_to_string(file).unwrap();
        assert!(source.contains(change.0), "{file}");
        let changed = temp(&format!("changed_{}", file.rsplit('/').next().unwrap()));
        std::fs::write(&changed, source.replace(change.0, change.1)).unwrap();
        let o = muni(&["check", changed.to_str().unwrap()]);
        assert!(!o.status.success() && err(&o).contains(broken), "{file}: {}", err(&o));
    }
}

#[test]
fn an_invariant_can_say_what_a_decision_was_based_on() {
    let source = "agent Arm {
        state: observed.steady intent: aligned.careful
        sense switch.on: ratio in 0..1
        var torque: torque in 0Nm..12Nm = 0Nm
        reflex off { torque = 0Nm }
        action more requires torque <= 10Nm and switch.on >= 0.5 { torque += 2Nm }
        fallback off
        perceive hand { when switch.on >= 0.5 { intend more } }
        invariant switch { assert torque <= 0Nm when last switch.on < 0.5 }
    }";
    let file = temp("last.muni");
    let path = file.to_str().unwrap();
    std::fs::write(&file, source).unwrap();
    let o = muni(&["run", path, "--ticks", "200"]);
    let text = out(&o);
    assert!(o.status.success() && text.contains("-> more()") && text.contains("invariants always held"), "{text}{}", err(&o));
    std::fs::write(&file, source.replace(" and switch.on >= 0.5", "")).unwrap();
    let o = muni(&["check", path]);
    assert!(!o.status.success() && err(&o).contains("holds after `more`"), "{}", err(&o));
}

/// Experience grows from run to run, and a file is never lost.
#[test]
fn a_run_writes_down_what_came_of_it() {
    let (program, file) = (temp("experience.muni"), temp("experience.jsonl"));
    let (p, f) = (program.to_str().unwrap(), file.to_str().unwrap());
    let _ = std::fs::remove_file(&file);
    assert!(muni(&["new", p]).status.success());
    let count = || -> u64 {
        let text = std::fs::read_to_string(&file).unwrap();
        let lines = text.lines().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap()["times"].as_u64());
        lines.sum()
    };
    // The last tick of each run has nothing after it.
    for (seed, moments) in [("1", 1199), ("2", 2398)] {
        let o = muni(&["run", p, "--ticks", "1200", "--seed", seed, "--quiet", "--experience", f]);
        assert!(o.status.success(), "{}", err(&o));
        assert_eq!(count(), moments);
    }
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.lines().count() < 2398 && text.starts_with(r#"{"from":"simulator","#), "{text}");
    // A run that ends with an error keeps what there was.
    let o = muni(&["run", p, "--quiet", "--experience", f, "--simulator", "false", "--from", "device"]);
    assert!(!o.status.success() && std::fs::read_to_string(&file).unwrap() == text, "{}", err(&o));
    for (args, why) in [
        (&["--from", "device"][..], "--simulator"),
        (&["--from", "moon"], "device or simulator"),
        (&["--experience", "/nowhere/x.jsonl"], "cannot write /nowhere/x.jsonl"),
    ] {
        let o = muni(&[&["run", p], args].concat());
        assert!(!o.status.success() && err(&o).contains(why), "{}", err(&o));
    }
}

/// An AI that starts with guesses gets better, and no rule is broken on the way.
#[test]
fn an_ai_can_practise_and_learn() {
    let file = temp("practice.muni");
    let f = file.to_str().unwrap();
    assert!(muni(&["new", f]).status.success());
    let (lessons, memory) = (temp("lessons.jsonl"), temp("learner.json"));
    let learner = concat!("python3 ", env!("CARGO_MANIFEST_DIR"), "/examples/learner.py");
    let practise = |args: &[&str]| {
        let all = [&["practice", f, "--engine", learner], args].concat();
        Command::new(env!("CARGO_BIN_EXE_muni")).args(all).env("LEARNER_MEMORY", &memory).output().unwrap()
    };
    let exam = practise(&[]);
    assert!(exam.status.success() && !memory.exists(), "{}", err(&exam));
    assert!(out(&exam).contains("invariants always held\n"), "{}", out(&exam));
    // What the program does without any AI, and with the built-in one.
    assert!(out(&exam).contains("no AI") && out(&exam).contains("built-in"), "{}", out(&exam));

    let o = practise(&["--learn", learner, "--rounds", "3", "--episodes", "10", "--lessons", lessons.to_str().unwrap()]);
    assert!(o.status.success(), "{}", err(&o));
    let text = out(&o);
    assert!(text.contains("invariants always held, also while it was learning"), "{text}");
    // The goal gap and the refused suggestions of an exam.
    let marks = |name: &str| -> (f64, u64) {
        let words: Vec<&str> = text.split(name).nth(1).unwrap().split_whitespace().collect();
        (words[1].parse().unwrap(), words[2].parse().unwrap())
    };
    let (before, after) = (marks("before"), marks("round 3"));
    assert!(after.0 < before.0 / 2.0 && after.1 < before.1 / 2, "{text}");

    // 3 rounds of 10 runs, and the last of 50 ticks has nothing after it.
    let lines = std::fs::read_to_string(lessons).unwrap();
    assert_eq!(lines.lines().count(), 3 * 10 * 49);
    let first: serde_json::Value = serde_json::from_str(lines.lines().next().unwrap()).unwrap();
    assert!(first["tick"]["candidates"].is_array() && first["next_goal_gap"].is_number(), "{first}");
}

#[test]
fn practice_says_what_is_missing() {
    for (args, why) in [
        (&["practice"][..], "which file"),
        (&["practice", TOO_CLOSE], "which AI"),
        (&["practice", TOO_CLOSE, "--engine", "x", "--rounds", "2"], "together with `--learn`"),
        (&["practice", TOO_CLOSE, "--engine", "x", "--episodes", "0"], "at least 1"),
    ] {
        let o = muni(args);
        assert_eq!(o.status.code(), Some(2));
        assert!(err(&o).contains(why), "{}", err(&o));
    }
    let o = muni(&["practice", TOO_CLOSE, "--engine", "x"]);
    assert!(o.status.code() == Some(1) && out(&o).contains("NOT proved"), "{}", out(&o));
    // An AI that gives up fails its exam, although the agent would go on without it.
    let file = temp("gives_up.muni");
    assert!(muni(&["new", file.to_str().unwrap()]).status.success());
    let o = muni(&["practice", file.to_str().unwrap(), "--engine", "false"]);
    assert_eq!(o.status.code(), Some(2), "{}", out(&o));
}

/// The example for language models, with a server that only pretends to be one.
#[test]
fn a_language_model_can_practise() {
    use std::io::BufRead;
    let mut server =
        Command::new("python3").arg("tests/programs/fake_llm.py").stdout(Stdio::piped()).spawn().unwrap();
    let mut port = String::new();
    std::io::BufReader::new(server.stdout.take().unwrap()).read_line(&mut port).unwrap();
    let file = temp("llm.muni");
    let f = file.to_str().unwrap();
    assert!(muni(&["new", f]).status.success());
    let model = concat!("python3 ", env!("CARGO_MANIFEST_DIR"), "/examples/llm.py");
    let tuning = temp("tuning.jsonl");
    let o = Command::new(env!("CARGO_BIN_EXE_muni"))
        .args(["practice", f, "--engine", model, "--learn", model, "--rounds", "2", "--timeout", "20000"])
        .args(["--lessons", temp("llm.jsonl").to_str().unwrap()])
        .env("LLM_URL", format!("http://127.0.0.1:{}/v1", port.trim()))
        .env("LLM_NOTES", temp("notes.json"))
        .env("LLM_TUNING", &tuning)
        .env("NO_PROXY", "127.0.0.1")
        .output();
    server.kill().unwrap();
    server.wait().unwrap();
    let o = o.unwrap();
    assert!(o.status.success(), "{}", err(&o));
    let text = out(&o);
    let gap = |name: &str| -> f64 { text.split(name).nth(1).unwrap().split_whitespace().nth(1).unwrap().parse().unwrap() };
    assert!(gap("before") == gap("no AI") && gap("round 2") < gap("before") / 2.0, "{text}");
    for line in std::fs::read_to_string(tuning).unwrap().lines() {
        let talk: serde_json::Value = serde_json::from_str(line).unwrap();
        assert_eq!(talk["messages"][2]["role"], "assistant");
    }
}
