# Architecture

How `tracel` is put together, and the rules that keep it that way. What users
see is in [docs/cli.md](docs/cli.md) and [docs/commands.md](docs/commands.md);
this page is about the code. [AGENTS.md](AGENTS.md) has the checks and the rules
for a change. Paths are under `crates/tracel-cli/src`.

## A command is a type

Each command is a struct that derives `clap::Args` and implements `Command`
(`command/definition.rs`). Its fields are its arguments, its doc comment is its
help, and the trait declares the rest. From `commands/jobs/cancel.rs`:

```rust
/// Cancel a job
///
/// A job that has ended fails with `CONFLICT`. A running job stays `pending_cancellation` until
/// its compute provider stops it, so the job is read again once the cancellation was asked for.
#[derive(Args, Debug)]
#[command(mut_arg("yes", |yes| yes.help("Cancel without asking")))]
pub struct CancelJob {
    /// Job number
    #[arg(value_parser = clap::value_parser!(i32).range(1..))]
    pub num: i32,
    #[command(flatten)]
    pub confirmation: Confirmation,
}

impl Command for CancelJob {
    const NAME: &'static str = "cancel";
    const EFFECT: Effect = Effect::Destroy;
    type Scope = Project;
    type Output = FlowResult<JobResponse>;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        self.confirmation.ask(context.terminal(), question(self.num))?;
        let console = project.connect(context)?;
        // ...
    }
}
```

A group lists its commands, as `commands/jobs/group.rs` does, and
`commands/tree.rs` lists the groups and the commands of one word. Adding a
command is its type and one line in its group. There are no `Subcommand` enums
and no `match` that routes a command: `cli.rs` parses the command line, finds the
command's scope, runs it and writes its result, the same way for every command.

The trait's other methods have defaults. `layout` says how the command shows on
a terminal. `check` refuses arguments that can't go together when clap can't
say so, before the scope is looked for. `extend` and `help` let `run` take the
flags of the job it names, which only the command line reveals.

The same declaration gives the command's `--help`, its entry in
`tracel commands --json` and its section of [docs/commands.md](docs/commands.md),
which `commands/tree/docs_page.rs` writes and checks. `tracel commands --json` is
an index: each command's path, summary, effect, scope and arguments. How a
command behaves is in its help. What it returns isn't declared: the JSON shows
it.

## Effects

`EFFECT` says what a command does to the world: `Read`, `Write`, `Disrupt`,
`Spend` or `Destroy`. [docs/commands.md](docs/commands.md#effects) says what each
means, written from `Effect` itself.

- Only `Disrupt`, `Spend` and `Destroy` ask first, and they take `--yes`. Such a
  command flattens `Confirmation` (`command/confirmation.rs`), the flag and its
  question in one field, and calls `ask` where it is ready to act: `run --remote`
  asks once it knows the digest of the code it will queue. `Confirmation::check`
  stops a command before slow work when nobody could answer the question.
- `Write` doesn't ask. Replacing a file or a link takes `--force`.
- The tree tests check that exactly the commands that can ask take `--yes`.
  Nothing checks that a command calls `ask`, so each one that asks has a test of
  its own.
- `run` is the one command whose effect depends on a flag: it declares `Spend`
  for `--remote`.

## Scopes

`type Scope` says where a command works, and `cli.rs` finds it before `run`,
without asking the Tracel Console. [docs/commands.md](docs/commands.md#scopes)
says what each scope means: `Local`, `Account`, `Project`, and
`ProjectSelection`, listed as `optional_project`, which `run` and `package` use
because they also work where no project is linked.

- A command never looks for the project itself. It takes the one its scope
  found.
- A scope that reads flags of its own declares them as `Scope::Flags`, and the
  tree adds them to every command on that scope, so none can forget them.

## Talking to the Tracel Console

`tracel-client` owns the requests, the responses and their types, and the CLI
owns the words. A request or a response type that has to change, changes in
`tracel-client` first.

- A command on a project connects with `project.connect(context)?`, which logs in
  when it can, and asks through `ProjectConsole` (`console/project.rs`): `find`
  for one thing, `ask` for the project as a whole, `ask_about` for something of a
  thing, and `look_for` for something that may not exist. When the Console
  doesn't have it, the error names what is missing, the thing or the project,
  and the command that lists what exists.
- Each group describes the things it asks for in its own `resource.rs`, so a new
  one touches no shared file.
- A command without a project connects with `console::connect(context)`.
- The client is used as it is, with no trait in front of it to fake it in tests.

## Results

`run` returns `Self::Output`, which turns into an `Outcome`, and never prints.
`cli.rs` writes it: the JSON envelope [docs/cli.md](docs/cli.md#json) describes,
or, in human output, the text of its `Render` impl (`ui/stdout.rs`).

- A command that reads returns its data, and its `Render` writes it as text and
  gives the line that sums it up.
- A command that does work returns `FlowResult::new(data, "Cancelled job 3.")`,
  with `.followed_by(...)` for the commands to run next. Its session ends on that
  sentence, so a result can't forget to say what happened.
- A command that streams writes its events to `context.output()` as they come,
  and returns `Outcome::streamed()`.
- A list returns `Listed` (`ui/listed.rs`). A list that grows takes `Paging`,
  which is `--page` and `--limit`.
- Progress, questions, warnings and errors go to stderr, through
  `context.terminal()`.

## Suggested commands

Hints and next steps name commands by their type:
`context.command::<GetJob>(&["3"])`, `context.console_command` for a command
that doesn't work on a project, and `context.workspace_command` for one on the
project the folder is linked to. Each repeats the flags that said where this
command works, such as `-C` and `--project`, and follows a rename. Code below
the commands, which can't name their types, uses `context.remedies()`.

## Errors

A failure is a `CliError` of an `ErrorKind` (`error.rs`), which gives its error
code and exit code. [docs/cli.md](docs/cli.md#exit-codes) lists them. The kind
says what a script should do next. An error that has a fix carries a hint that
names the command that fixes it.

## Shared pieces

A command's file holds its arguments, its requests and how its result reads.
What commands share sits below them, in modules named for what they hold. Each
module's `//!` comment says more.

| Module | Holds |
| --- | --- |
| `command/` | The model: `Command`, `Effect`, the scopes, `Group`, `Tree`, `Confirmation` and `Declaration` |
| `commands/` | One folder per group and one file per command, with `poller.rs` for the commands that wait |
| `console/` | Connecting and logging in, `ProjectConsole`, `Resource`, and following a log |
| `transfer/` | Uploads and downloads under one progress bar, stopping on Ctrl-C, and signed releases |
| `workspace/` | The Cargo workspace, `tracel.toml` and which project is selected |
| `packaging/` | Source archives, binaries for each target, the digest that names a code version, cross builds |
| `secret/` | Handing a secret to the user, in a private file or on the screen |
| `installation/` | The `tracel` that is running: who installed it, and replacing it |
| `ui/` | What the user sees: `Outcome`, `FlowResult`, `Render`, `Layout`, `Listed`, `Paging`, `Terminal` |

- Arguments stop at `run`. The code below it takes plain values.
- A decision is a plain function of data, with no client and no terminal, and
  its tests call it that way.
- A question belongs to the command. Shared code returns what it found, and the
  command asks.
- `workspace/` and `packaging/` use neither `ui/` nor `console/`.
- One group uses another only through what it exports, as `run` uses `package`.

## Naming commands

Someone who knows one command should be able to guess the next.

1. What lives on the Tracel Console is nouns, then a verb:
   `tracel <group> [<resource>] <verb>`, with at most two nouns, and resources
   plural.
2. What acts on this machine, the login or the CLI itself is one word: `login`,
   `logout`, `link`, `unlink`, `package`, `run`, `update`, `commands`.
3. The parent comes first, as an argument: `models versions list <model>`. What
   the project already settles isn't repeated, such as the one cluster of a
   Metabolic project.
4. No flag changes what a command returns or what it does to the world. `run`,
   whose one command line moves between this machine and a compute provider, and
   `login --no-wait` are the exceptions.
5. One word for one act: `list`, `get`, `status`, `create`, `set`, `update`,
   `delete`, `cancel`, `push`, `pull`, `logs`, `wait`, `compare`, `promote`,
   `install`. `add` and `remove` are for something that exists on its own, such
   as a machine, and `revoke` for a key the Console keeps listing. A new verb
   needs a reason, such as being the Console's own word.

Flags follow rule 5 too: `--page`, `--limit`, `--yes`, `--force`, `--create`,
`--dry-run`, `--follow`, `--tail`, `--timeout`, `--interval`, `--directory`,
`--secret-file` and `--show-secret` each mean one thing wherever they appear.

## Tests

The tests in `commands/tree.rs` walk every command, so they hold for commands
that aren't written yet. They check that help lists the commands in order, that
exactly the commands that ask take `--yes`, that no argument takes the name of a
flag of `tracel`, that every command and argument is explained, and that the
commands errors suggest repeat the user's flags. Another checks that
[docs/commands.md](docs/commands.md) is current.

Beside them, a command is covered by three kinds of test, and none imitates the
Tracel Console:

| Proves | How |
| --- | --- |
| It decides right | Call the plain function on the client's own types |
| It says what happened | Check the facts in its result's summary and next steps |
| It stops before the Console when it should | Run it with no terminal and no login: `jobs cancel 3` fails with `CONFIRMATION_REQUIRED`, and with `--yes`, `NOT_AUTHENTICATED` |

Tests pass no login, so none can use the developer's. `command/sample.rs` holds
the commands that the tests of the model use, and `test_support.rs` the helpers.
Whether the Console accepts a request is checked by hand, against a real one.

## Decided against

- **A macro to declare a command.** About a third of the commands don't fit one,
  and it would need a crate of its own. It would expand to the same trait, so it
  can still come later.
- **Output schemas.** They would need a derive on every response type of
  `tracel-client`, and nothing reads them yet. If something comes to, generate
  them from the output types rather than describing the output by hand.
- **Traits in front of the client.** They would only serve fakes of the Console,
  which the tests don't use.
