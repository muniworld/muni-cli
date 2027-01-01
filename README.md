<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
  <img src="assets/logo.svg" alt="Muni" width="240">
</picture>

### The `muni` command: check, run and edit programs

[![CI](https://github.com/muniworld/muni-cli/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/muniworld/muni-cli/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-2b2a63)](LICENSE)
[![Contributions welcome](https://img.shields.io/badge/contributions-welcome-00794a)](CONTRIBUTING.md)

**English** · [한국어](README.ko.md)

</div>

The `muni` command checks, runs and helps you edit programs in [Muni](https://github.com/muniworld/muni), a language for agents in which intuition suggests and proof decides.

[muniworld.org](https://muniworld.org/) says what Muni is. The picture shows the [playground](https://muniworld.org/playground/), which has the same compiler inside.

![A program is proved. After one number changes, it is rejected with a situation in which it would fail.](https://raw.githubusercontent.com/muniworld/muni/main/assets/demo.gif)

## Install

On Linux and macOS, this puts `muni` in `~/.local/bin`:

```bash
curl -fsSL https://raw.githubusercontent.com/muniworld/muni-cli/main/install.sh | sh
```

On Windows, download `muni-x86_64-pc-windows-msvc.zip` from the [latest release](https://github.com/muniworld/muni-cli/releases/latest) and put `muni.exe` in a folder on your `PATH`.

You can also build it yourself with [Rust](https://rustup.rs) 1.82 or later:

```bash
cargo install --git https://github.com/muniworld/muni-cli
```

## First steps

Create a small program, prove it, and run it in a simulated world where a person always moves in the least convenient way:

```bash
muni new greeter.muni
```

```bash
muni check greeter.muni --proofs
```

```bash
muni run greeter.muni --world worst --set "distance(self, human)=4m"
```

Then change a number in the file, such as `1.3m` to `1.2m`, and check it again. You will see a situation in which the program would break its own rule.

## Commands

| Command | What it does |
| :--- | :--- |
| `muni check <file>...` | Finds mistakes and proves the invariants. `--proofs` lists every claim |
| `muni run <file>` | Runs a proven program in a simulated world |
| `muni practice <file>` | Tests an AI with a proven program, or lets it learn from it |
| `muni new <file>` | Creates a small program to start from |
| `muni intents` | Lists every intent state and its meaning |
| `muni parts [name]` | Lists the [standard library](https://github.com/muniworld/muni/blob/main/spec/standard-library.md), or shows the source of one part |
| `muni lsp` | Language server: errors and failed proofs as you type, and hover help |

`muni help` lists the options of `muni run`. The most useful are `--world calm|random|worst`, `--seed` to repeat a run, `--set` for starting values, `--trace` to record every decision as JSON, and `--simulator` to use a world of your own.

`muni run robot.muni --experience robot.jsonl` writes down what was done in which situation, what came of it one tick later, and how often. The file grows from run to run, and [its format](https://github.com/muniworld/muni/blob/main/spec/experience.md) is one JSON object in each line. No decision reads it. If your `--simulator` talks to a real device, add `--from device`, so that nobody takes one for the other later. Such a file can say a lot about the people around the device, so nothing is written unless you ask for it.

The exit code is 0 if everything is fine, 1 if the program has a problem, and 2 if the command could not be carried out.

## Using your own intuition engine

The built-in intuition layer only compares a word such as "subtle" with the strength of a signal. To use something better, give `muni run` a program that speaks the [engine protocol](https://github.com/muniworld/muni/blob/main/spec/engine-protocol.md):

```bash
muni run greeter.muni --engine "python3 my_engine.py"
```

The engine only makes suggestions. If it is wrong, slow or crashes, the invariants still hold.

## Testing and training an AI

`muni practice` gives an engine the same exam every time and says how useful it was: how often the goals were met, and how many of its suggestions were not safe. With `--learn` it also practises between the exams. Each round writes what the engine suggested, what became of it and how near the goal was afterwards to a file of lessons, and then starts your training program with that file.

```bash
muni practice greeter.muni --engine "python3 examples/learner.py" \
                           --learn "python3 examples/learner.py"
```

The [example](examples/learner.py) knows nothing at first. Only allowed actions run, so it can try anything while it learns, and the exam never uses runs from the lessons. An engine can tell them apart by `MUNI_PRACTICE`, which is `1` while it practises, and `MUNI_SEED` is a number for its random choices. `--simulator` works here too, and it also gets a `MUNI_SEED`. That the rules hold is only as true as what the program says about the world.

Every exam also shows the program without any AI and with the built-in one. If your AI is no better than `no AI`, the program leaves it nothing to decide, or it is better off silent.

For language models there is a [second example](examples/llm.py) that talks to any server with the usual `/chat/completions`:

```bash
export LLM_URL=http://localhost:11434/v1 LLM_MODEL=llama3.2
muni practice greeter.muni --timeout 60000 --engine "python3 examples/llm.py" --learn "python3 examples/llm.py"
```

It learns by reading notes about what worked, and also writes them as example conversations for a program that changes the weights. Muni itself does not do that.

## Using your own simulator

The built-in world behaves exactly as your program declares. To find out whether the real one does too, connect a simulator in any language that speaks the [world protocol](https://github.com/muniworld/muni/blob/main/spec/world-protocol.md):

```bash
muni run room.muni --simulator "python3 room.py"
```

When its physics do not match what you declared, the run says which assumption was broken. The [bridges](https://github.com/muniworld/muni/tree/main/bridges) of the main repository contain a helper for Python, a simulated room and a cart in the MuJoCo physics engine.

## Teams

If a file has a [team](https://github.com/muniworld/muni/blob/main/spec/language.md#teams), `muni run` runs all of its members together. `--agent <name>` picks another team, or a single agent. In `--set`, the member comes first: `--set left.gap=3m`.

## Editors

[`editors/vscode`](editors/vscode) adds colors, comments and brackets for `.muni` files to Visual Studio Code. To try it, copy that folder to `~/.vscode/extensions/muni` and restart the editor.

For errors as you type, configure any editor with a language server client to run `muni lsp` for `.muni` files. The VS Code extension does not start it yet.

## Join in

A clearer message, a missing option or support for your editor are good first changes. [CONTRIBUTING](CONTRIBUTING.md) shows how to start. Ideas for the language itself belong in the [main repository](https://github.com/muniworld/muni/blob/main/CONTRIBUTING.md).

## License

[MIT](LICENSE)
