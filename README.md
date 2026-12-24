# muni-cli

The `muni` command checks, runs and helps you edit programs in [Muni](https://github.com/softkid/muni), a language for agents in which intuition suggests and proof decides.

[한국어](README.ko.md)

## Install

You need [Rust](https://rustup.rs) 1.82 or later.

```bash
cargo install --git https://github.com/softkid/muni-cli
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
| `muni new <file>` | Creates a small program to start from |
| `muni intents` | Lists every intent state and its meaning |
| `muni parts [name]` | Lists the [standard library](https://github.com/softkid/muni/blob/main/spec/standard-library.md), or shows the source of one part |
| `muni lsp` | Language server: errors and failed proofs as you type, and hover help |

`muni help` lists the options of `muni run`. The most useful are `--world calm|random|worst`, `--seed` to repeat a run, `--set` for starting values, and `--trace` to record every decision as JSON.

The exit code is 0 if everything is fine, 1 if the program has a problem, and 2 if the command could not be carried out.

## Using your own intuition engine

The built-in intuition layer only compares a word such as "subtle" with the strength of a signal. To use something better, give `muni run` a program that speaks the [engine protocol](https://github.com/softkid/muni/blob/main/spec/engine-protocol.md):

```bash
muni run greeter.muni --engine "python3 my_engine.py"
```

The engine only makes suggestions. If it is wrong, slow or crashes, the invariants still hold.

## Editors

[`editors/vscode`](editors/vscode) adds colors, comments and brackets for `.muni` files to Visual Studio Code. To try it, copy that folder to `~/.vscode/extensions/muni` and restart the editor.

For errors as you type, configure any editor with a language server client to run `muni lsp` for `.muni` files. The VS Code extension does not start it yet.

## License

[MIT](LICENSE)
