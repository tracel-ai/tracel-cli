<div align="center">

<h1>Tracel CLI</h1>

[![Current Crates.io Version](https://img.shields.io/crates/v/tracel-cli)](https://crates.io/crates/tracel-cli)
[![Minimum Supported Rust Version](https://img.shields.io/crates/msrv/tracel-cli)](https://crates.io/crates/tracel-cli)
[![Test Status](https://github.com/tracel-ai/tracel-cli/actions/workflows/ci.yml/badge.svg)](https://github.com/tracel-ai/tracel-cli/actions/workflows/ci.yml)
![license](https://shields.io/badge/license-MIT%2FApache--2.0-blue)

---

</div>

The Tracel CLI (`tracel`) works with the
[Tracel Console](https://console.tracel.ai/), where
[Burn](https://github.com/tracel-ai/burn) users track experiments, share models
and run training on compute providers. Together with the
[Tracel SDK](https://github.com/tracel-ai/tracel) in your project, it lets you:

- run your program's jobs, on your machine or on compute providers, and browse
  their experiments, metrics and logs;
- package your code for compute providers;
- push, pull and promote models, and download artifacts and datasets;
- see what a Metabolic cluster serves, and why something does not, and manage
  its nodes and the keys clients call it with;
- teach an AI agent such as Claude Code or Codex to use it, with `tracel agent install`.

## Installation

```bash
cargo install tracel-cli
```

Or build it from source:

```bash
git clone https://github.com/tracel-ai/tracel-cli.git
cd tracel-cli
cargo install --path crates/tracel-cli
```

You need Rust 1.97 or later, an account on the
[Tracel Console](https://console.tracel.ai/), and the Tracel SDK in your Burn
project.

## Getting started

```bash
tracel login      # approve the login in your browser
tracel link my-name/mnist --create  # link this workspace to a new Console project
tracel run --list # list the jobs your program defines
tracel run train  # run one, recording it on the Console
tracel experiments list
```

Every command takes `--help`. Commands print tables and messages on a terminal,
and JSON when their output goes to another program; `--json` asks for JSON
anywhere. `--no-input` makes a command fail instead of asking a question, and
`--project <namespace>/<name>` picks a project other than the one the workspace
is linked to. The [CLI reference](docs/cli.md) covers output formats, exit
codes and credentials, and [every command](docs/commands.md) lists its arguments
and how it behaves. `tracel commands --json` lists the commands and their
arguments as data.

## Commands

### `tracel login`, `logout` and `auth`

`tracel login` shows a link and a code, and offers to open the link in your
browser. Approve the login there and the CLI is logged in for seven days.

```bash
tracel login
tracel logout
tracel auth status    # who you are, which credential commands use, and when the login ends
```

Scripts can log in in two steps, or use an API key from the Console instead:

```bash
tracel login --no-wait      # prints the link and the code to approve
tracel login --complete     # waits for the approval
TRACEL_API_KEY=... tracel auth status
curl -H "Authorization: Bearer $(tracel auth token)" \
  https://console.tracel.ai/api/v1/user/organizations
```

### `tracel link` and `unlink`

Link the workspace, the Cargo workspace you run it in, to a project on the
Tracel Console. `--create` creates the project if it doesn't exist. The link is
saved in `tracel.toml` at the workspace root.

```bash
tracel link my-org/mnist
tracel link my-org/mnist --create --description "Digits"
tracel unlink
```

`--force` links a workspace that is already linked to another project.

### `tracel projects`

Show the project the workspace is linked to, or list your projects and your
organizations' projects. `tracel projects create` creates a private project without
linking a folder. Add `--type metabolic` to get a Metabolic cluster with it.

```bash
tracel projects get
tracel projects list
tracel projects list my-org
tracel projects create my-org/chat --type metabolic
```

### `tracel run`

Run a job your program defines, on this machine or on a compute provider. Its
input starts from the job's example, or from the input an experiment recorded
with `--like`; `-c` merges JSON files onto it, and the job's own flags or `--set`
change single values. `tracel run <job> --help` lists the job's flags. The run
is recorded on the Tracel Console when the workspace is linked and you're logged
in, and on this machine otherwise. Ctrl-C stops the job.

With `--remote`, the workspace is packaged as `tracel package` does and the job
is queued on a compute provider group once you confirm. `--follow` then shows
its logs until it finishes. Without a job, `tracel run` is `cargo run --release`.

```bash
tracel run --list
tracel run train --help
tracel run train --epochs 5 --optimizer.lr 0.01
tracel run train --set epochs=5 -c base.json --like 42
tracel run train --offline
tracel run train --remote gpu --mode binary --yes --follow
tracel run -- --epochs 10
```

### `tracel package`

Upload a code version of the workspace, the code compute providers run: a
compiled binary, or the source to build there. Packaging the same source again
gives the same code version.

```bash
tracel package
tracel package --mode binary --target x86_64-unknown-linux-gnu --json
tracel package --mode source
```

### `tracel experiments`

Browse the project's experiments by their number, along with their metrics,
logs and artifacts, and compare two of them. Download an artifact by name or id.

```bash
tracel experiments list --sort created_at,desc --limit 10
tracel experiments get latest
tracel experiments metrics list 42
tracel experiments metrics get 42 loss
tracel experiments logs 42 --level warn --level error
tracel experiments logs 42 --follow
tracel experiments compare 41 42 --metric loss
tracel experiments artifacts list 42
tracel experiments artifacts pull 42 weights --directory ./weights
```

### `tracel models`

Browse the project's models and their versions, download and upload versions,
make an experiment's artifact a new version, point aliases at versions, and
file models into collections, which are folders of models. A version is a
number such as `7` or `v7`, an alias, or `latest`.

```bash
tracel models list
tracel models get my-model
tracel models versions list my-model --all
tracel models versions get my-model production
tracel models pull my-model --version v7 --directory ./weights
tracel models push my-model --directory ./weights --create
tracel models promote my-model --experiment 42 --artifact weights
tracel models aliases set my-model production 7
```

A collection is named by the slug the Tracel Console derives from its name, and
a model is in at most one, so a model is put in a collection from the model.

```bash
tracel models collections create "Qwen3.8 27B" --description "Every Qwen3.8 27B fine-tune"
tracel models collections list --search qwen
tracel models move my-model my-other-model qwen3.8-27b
tracel models move my-other-model --out
tracel models list --collection qwen3.8-27b
tracel models push my-model --directory ./weights --collection qwen3.8-27b
```

### `tracel datasets`

Browse the project's datasets and their published versions.

```bash
tracel datasets list
tracel datasets get images
tracel datasets versions list images
```

### `tracel jobs`

Browse the project's jobs on compute providers, read and follow their logs,
cancel them, and wait for them to finish.

```bash
tracel jobs list
tracel jobs get 12
tracel jobs logs 12 --follow
tracel jobs cancel 12
tracel jobs wait 12 --timeout 3600
```

### `tracel metabolic`

Operate the project's Metabolic cluster on the Tracel Console: see what it
serves and what needs attention, look at its nodes and programs, enroll and
retire nodes, measure what they serve and compare the results, read its logs and
tunings, and manage the keys that let clients call its models. A node, a program or a
key is named by its name or its id, and a bench or a tuning by its id.

```bash
tracel metabolic status
tracel metabolic nodes list
tracel metabolic nodes get gpu-1
tracel metabolic nodes add gpu-1 --secret-file gpu-1.sh
tracel metabolic nodes wait gpu-1
tracel metabolic nodes rename gpu-1 gpu-a
tracel metabolic nodes upgrade gpu-a --wait
tracel metabolic nodes revoke gpu-a
tracel metabolic programs list
tracel metabolic programs get support
tracel metabolic keys list
tracel metabolic keys create support-bot --secret-file support.key
tracel metabolic keys revoke support-bot
tracel metabolic benches create gpu-a --wait
tracel metabolic benches list
tracel metabolic benches get <bench-id>
tracel metabolic benches compare gpu-a
tracel metabolic logs --node gpu-a --from 2026-12-18T10:00:00Z --to 2026-12-18T12:00:00Z
tracel metabolic tunings list
tracel metabolic tunings pull <tuning-id>
tracel metabolic tunings delete <tuning-id>
```

A key lasts 90 days unless `--expires <days>` or `--no-expiry` says otherwise.
Its secret is written to the file `--secret-file` names, readable only by you on Unix,
and printed only with `--show-secret`.

`nodes add` writes a short install script that holds the node's enrollment token,
which works for 15 minutes. Run it on the machine with `ssh <machine> sh < gpu-1.sh`,
and follow the enrollment from another terminal with `nodes wait`, since the node
runs in the foreground once it is installed. `nodes revoke` always asks first and
`nodes upgrade` and `benches create` ask when the node is serving. They name the programs
that will stop serving. `tunings delete` always asks too, since every cluster of the
organization loses the tuning. `benches compare` sets the passes of a node's last two benches
side by side and calls out a change smaller than the spread of the samples.

## Development

```bash
cargo run --bin tracel -- --help
cargo test
```

The repository is a Cargo workspace: the CLI is in `crates/tracel-cli`, and
`xtask` holds the build tasks. [AGENTS.md](AGENTS.md) lists the checks CI runs
and the rules for a change, and [ARCHITECTURE.md](ARCHITECTURE.md) says how the
code is put together.

## Contributing

Issues and pull requests are welcome, whether they report a bug, ask for a
feature or improve the documentation.

## License

Licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.

## Links

- [Tracel Console](https://console.tracel.ai/)
- [Tracel SDK](https://github.com/tracel-ai/tracel)
- [Burn](https://github.com/tracel-ai/burn)
