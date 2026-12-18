# Working on the Tracel CLI

This repository is `tracel`, the command line of the Tracel Console: one crate,
`crates/tracel-cli`, and `xtask` for the build tasks. This page holds the rules
for changing it, for people and agents alike, and says where everything else is
written. Each fact is written once; follow the links rather than guessing.

## Where to look

| To learn | Read |
| --- | --- |
| What the CLI does for its users | [README.md](README.md) |
| The rules every command follows: output, JSON, lists, exit codes, questions, credentials | [docs/cli.md](docs/cli.md) |
| Every command: its arguments, effect, scope and how it behaves | [docs/commands.md](docs/commands.md), or `tracel commands` |
| How the code is put together, and why | [ARCHITECTURE.md](ARCHITECTURE.md) |
| What a module holds | its `//!` comment, in `mod.rs` |
| What `tracel agent install` teaches the agents of our users | [skill.md](crates/tracel-cli/src/commands/agent/skill.md) |

Read [ARCHITECTURE.md](ARCHITECTURE.md) before you add a command or change how
one works. [docs/cli.md](docs/cli.md) is a contract that scripts and agents rely
on.

## Checks

CI runs these on every pull request. Run them before you push:

```bash
cargo xtask check format
cargo xtask check lint
cargo xtask check audit
cargo xtask test unit
cargo xtask test integration
cargo xtask doc tests
typos
```

Lint through `xtask`: it runs clippy without the tests, so code that only tests
read is dead code there, which `cargo clippy --all-targets` doesn't show.

[docs/commands.md](docs/commands.md) is written from the commands themselves, and
a test fails when it is behind. Write it again with:

```bash
UPDATE_DOCS=1 cargo test -p tracel-cli docs_commands_md
```

## Running your build

A build of `tracel` uses your own login, and `logout` or a failed login can
clear it. On Linux and macOS, give it a login store of its own:

```bash
cargo build --bin tracel
store=$(mktemp -d)
HOME=$store XDG_STATE_HOME=$store target/debug/tracel auth status
```

When users will see a change, build `main` as well and compare the two: the help
screens, the JSON, the exit codes, and how it looks on a terminal.

## Rules

### What users and scripts rely on

- Command names, flags, JSON fields, error codes and exit codes are a contract.
  Adding a command, a flag or a field is fine. Renaming or removing one breaks
  scripts: it waits for a release planned to break them, all at once, and the
  pull request says so.
- An error's code says what a script should do next, not which thing failed, so
  a new area rarely needs a new one.

### Commands

- A command is a type, in a file of its own, in its group's folder, declared as
  [ARCHITECTURE.md](ARCHITECTURE.md#a-command-is-a-type) shows. Name it by the
  [vocabulary](ARCHITECTURE.md#naming-commands).
- A command returns what happened and never prints it.
- Its doc comment is its help. The first line is the summary that `-h` shows.
  The paragraphs after a blank line, which `--help` adds, say how it behaves: the
  order of its steps, what it checks before it changes anything, and which
  condition fails with which code. An argument's doc comment says what that
  argument means.
- A command that disrupts, spends or destroys asks first, through
  `Confirmation`, and has a test that it fails with `CONFIRMATION_REQUIRED`
  without a terminal and without `--yes`. Add it to the commands that ask in
  [skill.md](crates/tracel-cli/src/commands/agent/skill.md).
- Never type out a `tracel` command in a string. Build it from the command's
  type, as [suggested commands](ARCHITECTURE.md#suggested-commands) are, so it
  repeats the user's flags and follows a rename.

### Documentation

- A fact is written once, where its reader looks, and linked from elsewhere:
  - how one command behaves: its doc comment, which `--help` and
    [docs/commands.md](docs/commands.md) show;
  - a rule that more than one command follows: [docs/cli.md](docs/cli.md);
  - how the code is put together: [ARCHITECTURE.md](ARCHITECTURE.md), or the
    module's `//!` comment;
  - [README.md](README.md) is a tour with examples, not a reference.
- Never edit [docs/commands.md](docs/commands.md) by hand.
- [skill.md](crates/tracel-cli/src/commands/agent/skill.md) tells our users'
  agents how to use `tracel`, not how to work on it. It points at
  `tracel commands` and `--help` rather than listing what they say.
- The repository is public. Code, comments and docs name no internal service,
  hidden flag or internal environment, and carry no planning history. A comment
  says what the code does now.

### Rust

- A module is private (`mod`), its items are `pub`, and its `mod.rs` names what
  leaves it with `pub use`. Use `pub(crate)` or `pub(super)` only where no
  module boundary can say the same. A `mod.rs` holds only modules and `use`.
- Name a module for what it holds. There is no `helpers`, `utils`, `tools` or
  `common`.
- One way to do each thing: before you write a helper, look for it in the
  modules [ARCHITECTURE.md](ARCHITECTURE.md#shared-pieces) lists.
- Leave the code you touch cleaner than you found it. A cleanup that has nothing
  to do with the change goes in a commit of its own.

### Tests

- One behavior per test, named `given_<state>_when_<action>_then_<outcome>`, with
  arrange, act and assert apart by blank lines, and no comments.
- Several inputs to one behavior are `rstest` cases with names,
  `#[case::name(...)]`, not a loop over a table.
- Assert an error's kind and the facts in it, such as the value it refused or
  the command its hint names, not its whole sentence.
- Don't test clap, serde or other crates, one-liners, or the code against
  itself.
- No test imitates the Tracel Console with responses written by hand, and no
  test reaches a real one. [ARCHITECTURE.md](ARCHITECTURE.md#tests) says what
  tests cover instead.

### Pull requests

- One concern per pull request, from the current `main`, with a short title in
  the imperative.
- The description is a short paragraph on what changed and why, a few plain
  bullets, a line on what users notice, and a short "Test plan". Commits and
  descriptions carry no AI attribution.
- A version bump is a pull request of its own, "Bump the version to X.Y.Z". The
  tag `vX.Y.Z` on its commit publishes the crate.
