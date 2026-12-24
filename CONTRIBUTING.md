# Contributing to muni-cli

This repository holds the `muni` command, its language server and the colors for editors. The language, the prover and the examples live in [muni](https://github.com/muniworld/muni), and so do [ideas for them](https://github.com/muniworld/muni/blob/main/CONTRIBUTING.md). Write in any language.

## Start

You need [Rust](https://rustup.rs) 1.82 or later.

```bash
git clone https://github.com/muniworld/muni-cli
```

```bash
cd muni-cli && cargo test
```

```bash
cargo run -- new try.muni
```

```bash
cargo run -- run try.muni --world worst
```

## First tasks

- **Start the language server from the VS Code extension.** `muni lsp` works, but [`editors/vscode`](editors/vscode) only adds colors so far.
- **Colors and a setup guide** for Neovim, Helix, Zed, Emacs or the editor that you use.
- **A clearer message.** If one confused you, that is reason enough.
- **Packages** for Homebrew, Scoop, Nix or your distribution.

Open an issue to say that you are working on one, so that nobody does it twice.

## Before you open a pull request

```bash
cargo test
```

```bash
cargo clippy --all-targets -- -D warnings
```

A bug fix comes with a test that failed before. You may use AI tools, but please read and understand what you send.

By contributing you agree that your work is released under the [MIT license](LICENSE). The [code of conduct](https://github.com/muniworld/muni/blob/main/CODE_OF_CONDUCT.md) of the main repository holds here too.
