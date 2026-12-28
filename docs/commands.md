# Tracel commands

This file is generated from the commands themselves, so don't edit it. To write it again, run `UPDATE_DOCS=1 cargo test -p tracel-cli docs_commands_md`.

Each command's details, effect, scope and arguments are here. `tracel commands --json` lists the effect, scope and arguments as data, and `tracel <command> --help` shows one command's details. The rules the commands share, such as the shape of the JSON and the exit codes, are in [cli.md](cli.md).

## Flags every command takes

Every command takes these, and `--help`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `-o, --output <OUTPUT>` |  |  | `auto`, `human`, `json` | Choose the output format |
| `--json` |  |  |  | Print machine-readable JSON |
| `--no-input` |  |  |  | Fail instead of asking for input |
| `--project <NAMESPACE/NAME>` |  |  |  | Use this Tracel Console project |
| `-C <DIR>` |  |  |  | Run as if started in this directory |

## Effects

| Effect | What it does |
| --- | --- |
| `read` | Changes nothing. |
| `write` | Creates or changes something on the Tracel Console or on this machine. |
| `spend` | Spends compute you pay for, such as queuing a job, and asks first. |
| `disrupt` | Interrupts something that is serving and brings it back, asking first when something is. |
| `destroy` | Deletes something or stops it for good, and asks first. |

## Scopes

| Scope | Where it works |
| --- | --- |
| `local` | Works on this machine: the folder it runs in and what it keeps there. |
| `account` | Works on your login, whatever the project. |
| `project` | Works on the project that `--project`, the environment or `tracel.toml` names, and fails when none does. |
| `optional_project` | Works with the project that `--project`, the environment or `tracel.toml` names when there is one, and looks for one only when it needs it. |

## All commands

| Command | Effect | Summary |
| --- | --- | --- |
| [`run`](#run) | `spend` | Run a job locally or on a compute provider |
| [`package`](#package) | `write` | Upload a code version of the workspace |
| [`login`](#login) | `write` | Log in to the Tracel Console |
| [`logout`](#logout) | `write` | Log out of the Tracel Console |
| [`auth token`](#auth-token) | `read` | Print an access token of your login for scripts |
| [`auth status`](#auth-status) | `read` | Show who you are logged in as, with which credential, and when your login ends |
| [`experiments list`](#experiments-list) | `read` | List the project's experiments |
| [`experiments get`](#experiments-get) | `read` | Show an experiment |
| [`experiments metrics list`](#experiments-metrics-list) | `read` | List an experiment's metric series |
| [`experiments metrics get`](#experiments-metrics-get) | `read` | Show a metric over its steps |
| [`experiments metrics points`](#experiments-metrics-points) | `read` | Show the points of a metric as they were logged |
| [`experiments logs`](#experiments-logs) | `read` | Show an experiment's logs |
| [`experiments compare`](#experiments-compare) | `read` | Compare two experiments' config, attributes and metrics |
| [`experiments artifacts list`](#experiments-artifacts-list) | `read` | List an experiment's artifacts |
| [`experiments artifacts pull`](#experiments-artifacts-pull) | `write` | Download an artifact by name or id |
| [`jobs list`](#jobs-list) | `read` | List the project's jobs, newest first |
| [`jobs get`](#jobs-get) | `read` | Show a job |
| [`jobs logs`](#jobs-logs) | `read` | Show a job's logs |
| [`jobs cancel`](#jobs-cancel) | `destroy` | Cancel a job |
| [`jobs wait`](#jobs-wait) | `read` | Wait for a job to finish |
| [`link`](#link) | `write` | Link the workspace to a Tracel Console project |
| [`unlink`](#unlink) | `write` | Unlink the workspace from its project |
| [`projects get`](#projects-get) | `read` | Show the current project |
| [`projects list`](#projects-list) | `read` | List your and your organizations' projects |
| [`projects create`](#projects-create) | `write` | Create a project on the Tracel Console |
| [`models list`](#models-list) | `read` | List the project's models |
| [`models get`](#models-get) | `read` | Show a model |
| [`models versions list`](#models-versions-list) | `read` | List a model's versions |
| [`models versions get`](#models-versions-get) | `read` | Show a version of a model, with its files and metadata |
| [`models pull`](#models-pull) | `write` | Download a model version |
| [`models push`](#models-push) | `write` | Upload a directory as a new model version |
| [`models promote`](#models-promote) | `write` | Make an experiment artifact a new model version |
| [`models move`](#models-move) | `write` | Move models into a collection, or out of the one they are in |
| [`models aliases list`](#models-aliases-list) | `read` | List a model's aliases |
| [`models aliases set`](#models-aliases-set) | `write` | Point an alias at a ready version |
| [`models aliases delete`](#models-aliases-delete) | `destroy` | Delete an alias |
| [`models collections list`](#models-collections-list) | `read` | List the project's collections |
| [`models collections get`](#models-collections-get) | `read` | Show a collection |
| [`models collections create`](#models-collections-create) | `write` | Create a collection |
| [`models collections update`](#models-collections-update) | `write` | Rename a collection or change its description |
| [`models collections delete`](#models-collections-delete) | `destroy` | Delete a collection, keeping its models in the project |
| [`datasets list`](#datasets-list) | `read` | List the project's datasets |
| [`datasets get`](#datasets-get) | `read` | Show a dataset and its metadata |
| [`datasets versions list`](#datasets-versions-list) | `read` | List a dataset's published versions |
| [`metabolic status`](#metabolic-status) | `read` | Show what the cluster serves, and what does not and why |
| [`metabolic nodes list`](#metabolic-nodes-list) | `read` | List the cluster's nodes and what they serve |
| [`metabolic nodes get`](#metabolic-nodes-get) | `read` | Show a node with its cards and the programs placed on them |
| [`metabolic nodes add`](#metabolic-nodes-add) | `write` | Add a node to the cluster |
| [`metabolic nodes wait`](#metabolic-nodes-wait) | `read` | Wait for a node to enroll and come online |
| [`metabolic nodes rename`](#metabolic-nodes-rename) | `write` | Rename a node |
| [`metabolic nodes upgrade`](#metabolic-nodes-upgrade) | `disrupt` | Upgrade a node to the latest release |
| [`metabolic nodes revoke`](#metabolic-nodes-revoke) | `destroy` | Revoke a node, so that it can never reconnect |
| [`metabolic programs list`](#metabolic-programs-list) | `read` | List the cluster's programs and the model each serves |
| [`metabolic programs get`](#metabolic-programs-get) | `read` | Show a program, its settings and where it is placed |
| [`metabolic keys list`](#metabolic-keys-list) | `read` | List the cluster's keys, revoked ones included |
| [`metabolic keys create`](#metabolic-keys-create) | `write` | Create a key that lets clients call the cluster's models, and keep its secret in a file |
| [`metabolic keys revoke`](#metabolic-keys-revoke) | `destroy` | Revoke a key, so that clients using it are refused |
| [`metabolic benches list`](#metabolic-benches-list) | `read` | List the cluster's benches, newest first |
| [`metabolic benches get`](#metabolic-benches-get) | `read` | Show a bench, with its report once the node has sent it |
| [`metabolic benches create`](#metabolic-benches-create) | `disrupt` | Order a bench of a node |
| [`metabolic benches wait`](#metabolic-benches-wait) | `read` | Wait for a bench to report |
| [`metabolic benches compare`](#metabolic-benches-compare) | `read` | Compare the last two benches of a node |
| [`metabolic logs`](#metabolic-logs) | `read` | Show the lines of the cluster's log in a time range |
| [`metabolic tunings list`](#metabolic-tunings-list) | `read` | List the cluster's tunings, newest first |
| [`metabolic tunings pull`](#metabolic-tunings-pull) | `write` | Download a tuning's tunes, as a SQLite database |
| [`metabolic tunings delete`](#metabolic-tunings-delete) | `destroy` | Delete a tuning, for every cluster of the organization |
| [`agent install`](#agent-install) | `write` | Install the skill that teaches AI agents to use tracel |
| [`update`](#update) | `write` | Update tracel to the newest release |
| [`commands`](#commands) | `read` | List the commands, with their arguments and what they return |

## run

Run a job locally or on a compute provider

It needs the Cargo workspace. Jobs come from the binary of a workspace package that depends on the `tracel` crate and runs them with `tracel::runtime::Jobs`. When several binaries do, `--bin <name>` picks one, and without it the `default-run` of their package does when they share one. Otherwise `run` fails with `USAGE`. The binary is built with `cargo build --release --package <package> --bin <binary>`, which is the build that `--remote --mode binary` uploads for this machine, and cargo's output shows only when the build fails. To list its jobs, it runs with `TRACEL_DESCRIBE=<path>` and has 10 seconds to write their definitions there, or `run` fails with `TIMEOUT`. They are cached in `target/tracel/jobs.json` until the binary changes.

`run <job>` starts from the job's example input, or from the input of the experiment `--like` names, which needs the project and fails with `NOT_FOUND` when that experiment recorded none. Each `-c` file is merged onto it as a JSON merge patch (RFC 7386), then the job's flags set their fields, then each `--set <path>=<value>` sets one value at a dotted path with array indices, such as `layers[0].size`. A value that isn't JSON is a string. An input that doesn't match the job's schema fails with `USAGE`, and a schema that can't be used only warns.

A job whose input has a JSON schema has flags, one per field, typed by the schema, and a job without one fails with `USAGE` when given a flag. A nested field's flag joins the keys with dots and writes `_` as `-`, as in `--optimizer.weight-decay`. A boolean flag without a value is `true`, and an array, a map or an optional object takes JSON. A field whose flag has the name of one of `run`'s own, such as `offline`, is set with `--set`.

The job runs as `<binary> <job> <input>`, with stdin closed, and with JSON output its stdout goes to stderr. The run is recorded on the Tracel Console when a project is selected and a credential is available, and on this machine otherwise or with `--offline`. The program gets `TRACEL_TARGET` (`console` or `offline`), `TRACEL_ENV`, and `TRACEL_NAMESPACE` and `TRACEL_PROJECT` when a project is selected. Its exit code says how the job ended: 0 is completed, 2 is a job or input the program rejected, which fails with `USAGE`, and any other code or a signal is a failure, which fails with `FAILED`. Ctrl-C, SIGTERM or SIGHUP kills the job, and on Unix the processes it started, and fails with `FAILED`. Without a job, `run -- <args>` is `cargo run --release -- <args>`.

`--remote <group>` packages the workspace as `package` does, then queues the code version as a job on that compute provider group, with the resolved input; with a job, the binary that defines it is the one packaged. Without a job, the job command is the arguments after `--`, each in single quotes when it is empty, starts with `#`, or contains a space, tab, newline, quote, double quote or backslash. It asks before uploading anything, naming the group and the code version, and without a terminal it fails with `CONFIRMATION_REQUIRED` before it packages anything unless `--yes` answers. In human output, it ends on the commands that follow the job's logs and wait for it. `--dry-run` packages and shows the job without logging in, uploading or queuing. `--follow` shows every line the job writes, then fails with `FAILED` unless the job completed, as `jobs wait` does. A queued job that the Tracel Console gave no number can't be followed: it fails with `INTERNAL` after queuing, and the job stays queued.

The data of `--list` is the jobs the program defines, and that of a job is its `target`, `input` and the program's `exit_code`. With `--remote` it is the queued job, whose `job_num` is null when the Tracel Console doesn't return it, and with `--dry-run` what would be queued. With `--remote --follow`, each event is a line of JSON: first the queued job with `"type":"queued"` added, then the job's log events, as `jobs logs --follow` writes them.

Effect `spend`. Scope `optional_project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<JOB>` |  |  |  | Job to run, then its own flags |
| `--list` |  |  |  | List the jobs your program defines |
| `-c, --config <FILE>` |  |  |  | Merge this JSON file onto the input; repeat for more |
| `--set <PATH=VALUE>` |  |  |  | Set an input value, such as optimizer.lr=0.01; repeat for more |
| `--like <NUM\|latest>` |  |  |  | Start from the input this experiment recorded |
| `--offline` |  |  |  | Record the run on this machine |
| `--remote <GROUP>` |  |  |  | Queue the job on this compute provider group |
| `--mode <MODE>` |  |  | `binary`, `source` | Package a compiled binary or the source |
| `--target <TRIPLE>` |  |  |  | Build for this target triple; repeat for more |
| `--install-targets` |  |  |  | Install missing Rust targets with rustup |
| `--dry-run` |  |  |  | Package it without uploading or queuing anything |
| `--follow` |  |  |  | Follow its logs until it finishes |
| `<ARGS>` |  |  |  | Arguments for the program, without a job |
| `-h, --help` |  |  |  | Print help, with a job's own flags |
| `--bin <NAME>` |  |  |  | Binary to build, when there are several |
| `-y, --yes` |  |  |  | Queue without asking |

## package

Upload a code version of the workspace

A code version is named by a digest of the workspace's source: the SHA-256 of `path:sha256` lines sorted by path, one per file a source package holds. Binary packages use the same digest and upload only the binaries, so every package of the same source, in either mode and for any target, belongs to one code version. Only the files the code version doesn't have yet are uploaded, such as the binary for a new target, and `uploaded` is false when it already had them all.

It checks its flags, then the workspace and the project, before it logs in or builds anything. Without `--mode`, a terminal asks for it and elsewhere it fails with `USAGE`, as it does for `--target` with `--mode source`.

`--mode binary` builds a release binary for each `--target`, or for the host when there is none and no question can be asked. Cargo's output shows only when a build fails. `--bin` builds only that binary; without it every binary is built, and a choice between several is asked, or fails with `USAGE` when no question can be asked. A target rustup hasn't installed fails with `USAGE` unless `--install-targets` installs it. On Linux, a build for another architecture links with `aarch64-linux-gnu-gcc` or `x86_64-linux-gnu-gcc`, unless your cargo config or `CARGO_TARGET_<TRIPLE>_LINKER` sets a linker. A build for another OS uses `cargo zigbuild`, or `cargo xwin` for Windows; without it, the command only warns, and the build may fail to link.

`--mode source` uploads the workspace's files, to be built where the code runs. It leaves out what `.gitignore`, `.ignore`, `.git/info/exclude` and git's global excludes file match, with or without a git repository, and always `.git` and `target`. Hidden files are packaged only in a git repository. Packaging no file fails with `USAGE`.

Effect `write`. Scope `optional_project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--mode <MODE>` |  |  | `binary`, `source` | Package a compiled binary or the source |
| `--target <TRIPLE>` |  |  |  | Build for this target triple; repeat for more |
| `--bin <NAME>` |  |  |  | Binary to build, when there are several |
| `--install-targets` |  |  |  | Install missing Rust targets with rustup |

## login

Log in to the Tracel Console

`--no-wait` saves a pending login and exits, and a new one replaces it. The pending login is kept in a file only you can read, beside the login itself, and its device code is never printed.

`--complete` waits for the approval until the code expires, or for `--timeout` seconds, and fails with `NOT_FOUND` when no login is pending. A timeout, which fails with `TIMEOUT`, and a Tracel Console that can't be reached keep the pending login for the next `--complete`; a denied or expired login fails with `NOT_AUTHENTICATED` and has to start again.

With `--no-wait` the output is the pending login: its `status` is `pending`, and it has the `verification_uri_complete` to open, the `user_code` and when it `expires_at`.

Effect `write`. Scope `account`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--no-wait` |  |  |  | Start a login and finish it later with --complete |
| `--complete` |  |  |  | Finish a login started with --no-wait |
| `--timeout <SECONDS>` |  |  |  | Stop waiting after this many seconds |

## logout

Log out of the Tracel Console

`logged_out` is false when you weren't logged in.

Effect `write`. Scope `account`.

No arguments.

## auth token

Print an access token of your login for scripts

It prints the login's token even when `TRACEL_API_KEY` is set, and renews it first when it has expired. With `auto` output it prints the bare token, so `$(tracel auth token)` is the token.

Effect `read`. Scope `account`.

No arguments.

## auth status

Show who you are logged in as, with which credential, and when your login ends

`credential` is `api_key` when `TRACEL_API_KEY` is set and `login` otherwise. `login_ends_at` is null when no login is stored, as when only an API key is set, and the user's `email` is null when the Tracel Console has none.

Effect `read`. Scope `account`.

No arguments.

## experiments list

List the project's experiments

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--page <N>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <N>` |  | `50` |  | Show this many per page, at most 100 |
| `--sort <FIELD[,asc\|desc]>` |  |  |  | Sort by a field, asc or desc; repeat for more |

## experiments get

Show an experiment

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NUM\|latest>` | yes |  |  | Experiment number, or latest |

## experiments metrics list

List an experiment's metric series

A series is one metric with one set of labels, and one activity when it was logged on one. Its `value` is the one logged without a step, or else its last one. `best` is its lowest or highest finite value and the step it was logged at, when the metric has a goal, and is null otherwise. `statistics` sums up its points, and is null when it has none, its value having been logged without a step. A metric that is an axis, such as `epoch`, only serves as an x axis of the others.

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NUM>` | yes |  |  | Experiment number |

## experiments metrics get

Show a metric over its steps

It sums up every series of the metric in at most `--buckets` buckets, each as wide as the others in steps, over the whole run or from `--from` to `--to`, both included. A bucket has the steps of its first and last points, how many points it holds, and the lowest, average and highest of its finite values, or a null `finite` when it has none. When a bucket holds one point, the three are its value. `experiments metrics points` shows the points as they were logged.

`series` is empty when the experiment has no such metric, and a series whose value was logged without a step has no buckets.

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NUM>` | yes |  |  | Experiment number |
| `<NAME>` | yes |  |  | Metric name |
| `--from <STEP>` |  |  |  | Read from this step |
| `--to <STEP>` |  |  |  | Read up to this step |
| `--buckets <N>` |  | `100` |  | Sum up each series in at most this many buckets, up to 2000 |

## experiments metrics points

Show the points of a metric as they were logged

It reads the first `--limit` points of every series of the metric, over the whole run or from `--from` to `--to`, both included. `has_more` says that a series has more points in those steps after the ones shown, which `--from` set to the step after its last one reads. `time_ms` is when a point was logged, and is null when no time was recorded. `experiments metrics get` sums up a whole run instead.

`series` is empty when the experiment has no such metric, and a series whose value was logged without a step has no points.

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NUM>` | yes |  |  | Experiment number |
| `<NAME>` | yes |  |  | Metric name |
| `--from <STEP>` |  |  |  | Read from this step |
| `--to <STEP>` |  |  |  | Read up to this step |
| `--limit <N>` |  | `100` |  | Show at most this many points of each series, up to 10000 |

## experiments logs

Show an experiment's logs

It reads one page of entries, 100 by default. Human output shows them oldest first, and the data holds the page as the Tracel Console returned it, with `has_more` and `next_cursor` for reading on. `--after` reads from a sequence number, and `--follow` reads from there, or from the first entry, until the experiment finishes. Neither can be combined with `--from`, `--to` or `--offset`.

With `--follow` each entry is a line of JSON with `"type":"log"` added, and `{"type":"end","running":false}` comes last, once the experiment has finished.

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NUM>` | yes |  |  | Experiment number |
| `--limit <N>` |  | `100` |  | Show at most this many entries |
| `--level <LEVEL>` |  |  | `trace`, `debug`, `info`, `warn`, `error` | Show only this level; repeat for more |
| `--after <SEQ>` |  |  |  | Show entries after this sequence number |
| `--from <TIME>` |  |  |  | Show entries from this time |
| `--to <TIME>` |  |  |  | Show entries up to this time |
| `--offset <N>` |  |  |  | Skip this many entries |
| `--search <TEXT>` |  |  |  | Show entries whose message contains this text |
| `--metadata <KEY=VALUE>` |  |  |  | Show entries with this metadata; repeat for more |
| `--metadata-not <KEY=VALUE>` |  |  |  | Hide entries with this metadata; repeat for more |
| `--metadata-exists <KEY>` |  |  |  | Show entries that have this metadata key |
| `--follow` |  |  |  | Keep showing new entries until the experiment ends |

## experiments compare

Compare two experiments' config, attributes and metrics

It lists where the two experiments' config and attributes differ, at dotted paths with array indices such as `optimizer.betas[1]`; a key that is empty or holds `.`, `[` or `]` is written `["key"]`. A difference leaves out the side where the path doesn't exist. Comparing an experiment with itself fails with `USAGE`.

It then pairs their metric series by metric name and labels, for each `--metric`, or else every metric either experiment has but its axes, such as `epoch`. The value compared is the best one when the metric has a goal, the lowest or highest finite value of the series, and otherwise the series' value: the one logged without a step, or else its last one. A metric whose goal one experiment alone declares is judged by it, and one with opposite goals has none.

`delta` is `other - base`, and `better` is `base`, `other` or `equal` by the goal. Both are null when a side is missing or not finite, and `better` is also null without a goal. When a name and labels have series in several activities, those logged on none are a pair and each of the others stands alone, since activities can't be matched across experiments by their ids.

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<BASE>` | yes |  |  | Experiment number to compare against |
| `<OTHER>` | yes |  |  | Experiment number to compare |
| `--metric <NAME>` |  |  |  | Compare this metric; repeat for more |

## experiments artifacts list

List an experiment's artifacts

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<EXPERIMENT>` | yes |  |  | Experiment number |
| `--name <NAME>` |  |  |  | Show only artifacts whose name contains this text |
| `--page <N>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <N>` |  | `50` |  | Show this many per page, at most 100 |

## experiments artifacts pull

Download an artifact by name or id

The artifact is found by its id, then by a name only one artifact of the experiment has; a name that several share fails with `CONFLICT`, and the hint lists their ids. The files go into `./<artifact>`, which fails with `USAGE` unless the artifact's name is a plain file name, or into `--directory`. A `--directory` that isn't a directory fails with `USAGE` before the Tracel Console is asked anything.

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<EXPERIMENT>` | yes |  |  | Experiment number |
| `<NAME\|ID>` | yes |  |  | Artifact name or id |
| `-d, --directory <DIR>` |  |  |  | Download into this directory |
| `--force` |  |  |  | Overwrite existing files |

## jobs list

List the project's jobs, newest first

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--page <N>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <N>` |  | `50` |  | Show this many per page, at most 100 |

## jobs get

Show a job

Its `status` is `new`, `running`, `pending_cancellation`, `completed`, `failed` or `cancelled`.

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NUM>` | yes |  |  | Job number |

## jobs logs

Show a job's logs

Without `--tail` it shows the job's whole log, as `kubectl logs` does. With `--follow` it starts with the last 10 lines, or `--tail` of them, as `tail -f` does, then shows each new line until the job has finished.

In JSON, each line of the log is a line of JSON with its `seq`, `stream`, `emitted_at` and `message`, and `--follow` ends on `{"type":"end","status":"<status>"}` once the job has finished.

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NUM>` | yes |  |  | Job number |
| `--tail <N>` |  |  |  | Show only its last N lines, or start following with them (10 by default) |
| `--follow` |  |  |  | Keep showing new lines until it finishes |

## jobs cancel

Cancel a job

A job that has ended fails with `CONFLICT`. A running job stays `pending_cancellation` until its compute provider stops it, so the job is read again once the cancellation was asked for.

Effect `destroy`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NUM>` | yes |  |  | Job number |
| `-y, --yes` |  |  |  | Cancel without asking |

## jobs wait

Wait for a job to finish

It passes when the job has completed, and fails with `FAILED` when the job failed or was cancelled, with a hint that reads its logs.

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NUM>` | yes |  |  | Job number |
| `--timeout <SECONDS>` |  |  |  | Stop waiting after this many seconds |
| `--interval <SECONDS>` |  | `5` |  | Check the job every this many seconds |

## link

Link the workspace to a Tracel Console project

Writes the project to `tracel.toml` at the root of the Cargo workspace, where the other commands find it. A project the Tracel Console doesn't have fails with `NOT_FOUND`, unless `--create` creates it. Without a project, it asks for its owner and name on a terminal, and fails with `USAGE` elsewhere.

A workspace that is already linked stays linked: naming the same project, or none, changes nothing, and naming another fails with `CONFLICT` unless `--force` replaces the link.

`created` says whether it created the project, and `url` is null when the workspace was already linked.

Effect `write`. Scope `local`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NAMESPACE/NAME>` |  |  |  | The project to link; without it, a terminal asks for its owner and name |
| `--create` |  |  |  | Create the project if the Tracel Console has none by that name |
| `--description <TEXT>` |  |  |  | Describe a project it creates |
| `-f, --force` |  |  |  | Relink a workspace that is already linked |

## unlink

Unlink the workspace from its project

Removes `tracel.toml` without asking, since `link` puts it back, and fails with `NOT_FOUND` when the workspace isn't linked.

Effect `write`. Scope `local`.

No arguments.

## projects get

Show the current project

`source` is what selected the project: `flag`, `env` or `tracel.toml`.

Effect `read`. Scope `project`.

No arguments.

## projects list

List your and your organizations' projects

Effect `read`. Scope `account`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NAMESPACE>` |  |  |  | List only this namespace's projects |
| `--page <N>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <N>` |  | `50` |  | Show this many per page, at most 100 |

## projects create

Create a project on the Tracel Console

The project is private, and no folder is linked to it. Its `project_type` is `mlops` or `metabolic`, and a Metabolic project comes with its cluster, which the output gives as `cluster` with its `name` and `url`.

Effect `write`. Scope `account`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NAMESPACE/NAME>` | yes |  |  | The project's owner, yourself or an organization, and its name |
| `--description <TEXT>` |  |  |  | Describe the project |
| `--type <TYPE>` |  |  | `mlops`, `metabolic` | What the project is for [default: mlops] |

## models list

List the project's models

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--collection <SLUG>` |  |  |  | List only the models of this collection |
| `--page <N>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <N>` |  | `50` |  | Show this many per page, at most 100 |

## models get

Show a model

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<MODEL>` | yes |  |  | Model name |

## models versions list

List a model's versions

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<MODEL>` | yes |  |  | Model name |
| `--all` |  |  |  | Include pending, failed and deleted versions |
| `--page <N>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <N>` |  | `50` |  | Show this many per page, at most 100 |

## models versions get

Show a version of a model, with its files and metadata

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<MODEL>` | yes |  |  | Model name |
| `<REF>` | yes |  |  | The version: latest, 7, v7 or an alias |

## models pull

Download a model version

The files go into `./<model>-v<version>`, with the number the version names, unless `--directory` chooses another directory. A `--directory` that isn't a directory fails with `USAGE`, and so does a model whose name isn't a plain name to give the default directory, before the Tracel Console is asked anything.

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<MODEL>` | yes |  |  | Model name |
| `--version <REF>` |  | `latest` |  | Download this version: latest, 7, v7 or an alias |
| `-d, --directory <DIR>` |  |  |  | Download into this directory |
| `--force` |  |  |  | Overwrite existing files |

## models push

Upload a directory as a new model version

Every file under the directory is uploaded, each named by its path from it. A directory that isn't one, or has no file in it, fails with `USAGE` before anything is sent.

A model that is missing fails with `USAGE` unless `--create` creates it. `--collection` files the model into that collection first, out of the one it was in, and a collection the Tracel Console doesn't have fails before anything is created or uploaded.

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<MODEL>` | yes |  |  | Model name |
| `-d, --directory <DIR>` | yes |  |  | Upload the files in this directory |
| `--create` |  |  |  | Create the model if it's missing |
| `--description <TEXT>` |  |  |  | Describe a model it creates |
| `--metadata <JSON>` |  |  |  | Attach this JSON object to the new version |
| `--collection <SLUG>` |  |  |  | File the model into this collection first |

## models promote

Make an experiment artifact a new model version

The artifact is found as `experiments artifacts pull` finds it, and `--create` and `--collection` work as they do for `models push`. With `--alias`, the alias is pointed at the new version once it exists, and the version shown has it.

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<MODEL>` | yes |  |  | Model name |
| `--experiment <NUM>` | yes |  |  | Promote from this experiment number |
| `--artifact <NAME\|ID>` | yes |  |  | Promote this artifact, by name or id |
| `--alias <ALIAS>` |  |  |  | Point this alias at the new version |
| `--metadata <JSON>` |  |  |  | Attach this JSON object to the new version |
| `--create` |  |  |  | Create the model if it's missing |
| `--description <TEXT>` |  |  |  | Describe a model it creates |
| `--collection <SLUG>` |  |  |  | File the model into this collection first |

## models move

Move models into a collection, or out of the one they are in

A collection is a folder of a project's models, and a model is in at most one, so moving a model into a collection takes it out of the one it was in.

The collection and every model are checked before any model moves, so a name the Tracel Console doesn't have moves nothing. A model that is already where it should be stays, and the output says so for each. `from` is the slug of the collection a model was in and `to` the one it went to: `from` is null for a model that was in none, and `to` is null under `--out`.

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<MODEL>` | yes |  |  | Models to move, followed by the slug of the collection to move them into |
| `--out` |  |  |  | Take the models out of their collection, so that every name is a model |

## models aliases list

List a model's aliases

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<MODEL>` | yes |  |  | Model name |

## models aliases set

Point an alias at a ready version

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<MODEL>` | yes |  |  | Model name |
| `<ALIAS>` | yes |  |  | Alias name |
| `<VERSION>` | yes |  |  | Version number |
| `--expect <VERSION>` |  |  |  | Move it only if it points at this version now |

## models aliases delete

Delete an alias

Effect `destroy`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<MODEL>` | yes |  |  | Model name |
| `<ALIAS>` | yes |  |  | Alias name |
| `-y, --yes` |  |  |  | Delete without asking |

## models collections list

List the project's collections

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--page <N>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <N>` |  | `50` |  | Show this many per page, at most 100 |
| `--search <TEXT>` |  |  |  | Show only the collections whose name matches this text |

## models collections get

Show a collection

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<SLUG>` | yes |  |  | Collection slug |

## models collections create

Create a collection

The Tracel Console derives the collection's slug from its name, such as `qwen3.8-27b` from `Qwen3.8 27B`, and the other commands name the collection by that slug. A name whose slug another collection of the project already has fails with `CONFLICT`, and one that gives no valid slug fails with `USAGE`.

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NAME>` | yes |  |  | Collection name, from which the Tracel Console derives its slug |
| `--description <TEXT>` |  |  |  | Describe the collection |

## models collections update

Rename a collection or change its description

What isn't given is kept as it is. A new name is refused as `create` refuses a name.

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<SLUG>` | yes |  |  | Collection slug |
| `--name <NAME>` |  |  |  | Rename it, which gives it a new slug |
| `--description <TEXT>` |  |  |  | Replace its description |
| `--no-description` |  |  |  | Clear its description |

## models collections delete

Delete a collection, keeping its models in the project

Effect `destroy`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<SLUG>` | yes |  |  | Collection slug |
| `-y, --yes` |  |  |  | Delete without asking |

## datasets list

List the project's datasets

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--page <N>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <N>` |  | `50` |  | Show this many per page, at most 100 |

## datasets get

Show a dataset and its metadata

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<DATASET>` | yes |  |  | Dataset name |

## datasets versions list

List a dataset's published versions

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<DATASET>` | yes |  |  | Dataset name |
| `--page <N>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <N>` |  | `50` |  | Show this many per page, at most 100 |

## metabolic status

Show what the cluster serves, and what does not and why

What needs `attention` is listed with faulted programs first, then stalled ones, then nodes that are offline, failed to upgrade or refused to lend their cards. Each item's `kind` is `faulted`, `stalled`, `offline`, `upgrade_failed` or `lending_refused`, and it names the `node` it is about.

Effect `read`. Scope `project`.

No arguments.

## metabolic nodes list

List the cluster's nodes and what they serve

Effect `read`. Scope `project`.

No arguments.

## metabolic nodes get

Show a node with its cards and the programs placed on them

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NODE>` | yes |  |  | Node name or id |

## metabolic nodes add

Add a node to the cluster

It shows the command to run on the machine, one for Linux or macOS and one for Windows, and waits until the machine has joined and its node is online. That command installs the node program and runs the node in the foreground, so the machine's terminal has to stay open.

The command to run holds a token that lets one machine join, for 15 minutes. It is shown on your terminal. Without one, `metabolic nodes add` fails with `USAGE` before it creates a token, unless `--show-secret` says to print it.

Stopping the wait leaves the token as it is, and `metabolic nodes wait` waits for the node again. It fails with `FAILED` when the token expires or is cancelled before a machine joins.

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NAME>` | yes |  |  | The name the node will have |
| `--show-secret` |  |  |  | Print the command to run on the machine, and the token it holds, without a terminal |

## metabolic nodes wait

Wait for a node to enroll and come online

Passes once the node is online, and fails with `FAILED` when the node is revoked while it waits. A node that hasn't enrolled is waited for at most 15 minutes, the life of its token, or `--timeout` seconds if that is shorter.

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NODE>` | yes |  |  | Node name or id |
| `--timeout <SECONDS>` |  |  |  | Stop waiting after this many seconds |
| `--interval <SECONDS>` |  | `5` |  | Check the node every this many seconds |

## metabolic nodes rename

Rename a node

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NODE>` | yes |  |  | Node name or id |
| `<NAME>` | yes |  |  | The node's new name |

## metabolic nodes upgrade

Upgrade a node to the latest release

The node stops taking requests, gives replies in progress up to 5 minutes to finish, and restarts. It asks first only when the node serves anything. A node that was revoked, that is upgrading already, or that runs the latest release fails with `CONFLICT` before anything is asked.

With `--wait`, it waits until the node is online on the new release, and fails with `FAILED` when the node is revoked while it waits or its upgrade fails. When the Tracel Console can't be reached for long enough, the `UNAVAILABLE` error adds that the upgrade was asked for.

`done` is false without `--wait`, which only asks for the upgrade, and `from` is null when the node hadn't reported its release.

Effect `disrupt`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NODE>` | yes |  |  | Node name or id |
| `--wait` |  |  |  | Wait until the node is back online on the new release |
| `--timeout <SECONDS>` |  |  |  | With --wait, stop waiting after this many seconds |
| `--interval <SECONDS>` |  | `5` |  | With --wait, check the node every this many seconds |
| `-y, --yes` |  |  |  | Upgrade without asking |

## metabolic nodes revoke

Revoke a node, so that it can never reconnect

Revoking cuts the replies in progress at once. So the programs that run on the node, or on a card it lends, are unloaded first, and their replies get `--grace` seconds (30 by default) to finish. `--now` skips both, and so does a node that isn't connected, which has no replies in progress. Another node is unloaded first only when everything it runs is on the revoked node's cards alone. Otherwise it keeps its programs, and the question says which of them use those cards and will have their replies cut.

A `revoke` that stops after unloading leaves the node enrolled with nothing on it, and says which programs were unloaded. Running it again revokes at once.

`unloaded` lists the programs unloaded first, and `grace_seconds` is how long their replies were given, which is 0 when nothing was unloaded.

Effect `destroy`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NODE>` | yes |  |  | Node name or id |
| `--grace <SECONDS>` |  | `30` |  | Seconds to let replies in progress finish, once the programs are unloaded |
| `--now` |  |  |  | Revoke at once, without unloading the programs or waiting for replies |
| `-y, --yes` |  |  |  | Revoke without asking |

## metabolic programs list

List the cluster's programs and the model each serves

Effect `read`. Scope `project`.

No arguments.

## metabolic programs get

Show a program, its settings and where it is placed

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<PROGRAM>` | yes |  |  | Program name or id |

## metabolic keys list

List the cluster's keys, revoked ones included

A key's `status` is `revoked` once it was revoked, `expired` once its `expires_at` has passed, and `active` otherwise.

Effect `read`. Scope `project`.

No arguments.

## metabolic keys create

Create a key that lets clients call the cluster's models, and keep its secret in a file

Only a login can create a key: an API key fails with `FORBIDDEN`, and so does a login the Tracel Console doesn't let create one. A name the Tracel Console refuses fails with `USAGE`.

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NAME>` | yes |  |  | Key name |
| `--expires <DAYS>` |  |  |  | Days the key lasts, from now [default: 90] |
| `--no-expiry` |  |  |  | Never expire |
| `--secret-file <PATH>` |  |  |  | Write the secret to a new file, readable only by you on Unix |
| `--show-secret` |  |  |  | Print the secret |
| `--force` |  |  |  | Replace the secret file if it exists |

## metabolic keys revoke

Revoke a key, so that clients using it are refused

Effect `destroy`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<KEY>` | yes |  |  | Key name or id |
| `-y, --yes` |  |  |  | Revoke without asking |

## metabolic benches list

List the cluster's benches, newest first

Each bench has the `configuration` the node held when it was ordered, and no report, which `metabolic benches get` shows.

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--page <N>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <N>` |  | `50` |  | Show this many per page, at most 50 |

## metabolic benches get

Show a bench, with its report once the node has sent it

`report` is null until the node has sent it. It is Metabolic's own JSON, and the bench's `report_format` says how to read it.

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<BENCH>` | yes |  |  | Bench id |

## metabolic benches create

Order a bench of a node

The node measures the programs it serves, which takes a few minutes. It stops taking requests until the bench ends, so the command asks first when the node serves anything. A node that is neither online nor draining, that is measuring already, or that has no program ready to measure fails with `CONFLICT` before anything is asked.

With `--wait`, it waits until the node's report has arrived, and returns the bench as it is then, which `metabolic benches get` shows with its report. It fails with `FAILED` when the node refuses the bench or the bench is lost, as `metabolic benches wait` does.

Effect `disrupt`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NODE>` | yes |  |  | Node name or id |
| `--wait` |  |  |  | Wait until the node has reported the bench |
| `--timeout <SECONDS>` |  |  |  | With --wait, stop waiting after this many seconds |
| `--interval <SECONDS>` |  | `5` |  | With --wait, check the bench every this many seconds |
| `-y, --yes` |  |  |  | Order the bench without asking |

## metabolic benches wait

Wait for a bench to report

Passes once the node's report has arrived. Fails with `FAILED` when the node refuses the bench, naming its reason, and when the bench is lost because the node stopped naming it or a newer bench replaced it. A bench takes a few minutes.

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<BENCH>` | yes |  |  | Bench id |
| `--timeout <SECONDS>` |  |  |  | Stop waiting after this many seconds |
| `--interval <SECONDS>` |  | `5` |  | Check the bench every this many seconds |

## metabolic benches compare

Compare the last two benches of a node

Sets the passes of the node's two newest benches that have a report side by side, with the time each measured and how it changed. A node with fewer than two benches with a report fails with `NOT_FOUND`.

A change no larger than the spread of the samples is not called a change, since it may be noise: its `change_percent` stays, `within_spread` is true, and the table says "within spread". The spread of a pass is its slowest sample over its fastest, and a change is within spread when the slower time over the faster one is no more than the larger spread of the two benches. A pass measured once on both sides has no spread, so it is never within it. A pass that the node refused has its reason as `before_refused` or `after_refused`.

The Tracel Console keeps each report as the node sent it, and the CLI reads version 1 of it. A report of another version fails with `UPDATE_REQUIRED`, and `metabolic benches get --json` still shows it whole.

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NODE>` | yes |  |  | Node name or id |

## metabolic logs

Show the lines of the cluster's log in a time range

Shows the newest lines of the range, oldest first. The range ends at --to, which is now by default, and starts at --from, which is an hour before its end by default. The log is read by range, so there is no following it: ask again for a later one.

`has_more` is true when older lines of the range match too. A line's `metadata` says what it is about, and its `node` names the node when it has one. A node that the cluster doesn't have fails with `NOT_FOUND`. A cluster that no node has written to yet has an empty log.

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--from <TIME>` |  |  |  | Show lines from this time, in RFC 3339 (an hour before the end by default) |
| `--to <TIME>` |  |  |  | Show lines up to this time, in RFC 3339 (now by default) |
| `--node <NODE>` |  |  |  | Show only the lines of this node, by name or id |
| `--limit <N>` |  | `100` |  | Show at most this many of the newest lines of the range |

## metabolic tunings list

List the cluster's tunings, newest first

A tuning is what a node learned by measuring a program's kernels on some cards, so that the next load of that program on those cards starts without measuring again. The Tracel Console keeps them for the whole organization, and this lists the ones that loads of the cluster's programs were built from.

`programs` are the cluster's programs it was built for, and `loaded_on` the cluster's nodes whose last load of a program was built from it. `tuned_by_name` is the node that recorded it, and is null when that node is not one of the cluster's. `tunes_bytes` is the size of its tunes, gzipped.

Effect `read`. Scope `project`.

No arguments.

## metabolic tunings pull

Download a tuning's tunes, as a SQLite database

Writes `tunes-<TUNING>.sqlite` in the current directory, or in --directory. A file that is already there fails with `CONFLICT`, unless --force replaces it. A tuning that `tunings list` doesn't show fails with `NOT_FOUND`.

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<TUNING>` | yes |  |  | Tuning id |
| `-d, --directory <DIR>` |  |  |  | Write into this directory |
| `--force` |  |  |  | Replace the file if it exists |

## metabolic tunings delete

Delete a tuning, for every cluster of the organization

The programs that were built from it keep running. Their next load measures again, unless a node still holding the tunes sends them. A tuning that `tunings list` doesn't show fails with `NOT_FOUND`.

Effect `destroy`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<TUNING>` | yes |  |  | Tuning id |
| `-y, --yes` |  |  |  | Delete without asking |

## agent install

Install the skill that teaches AI agents to use tracel

Writes the skill into `.agents/skills/tracel/SKILL.md`, which Codex and Antigravity read, and into `.claude/skills/tracel/SKILL.md`, which Claude Code reads, in the folder it runs in. The skill says what `tracel` is for and the rules to follow with it: `--yes` is the user's answer, secrets stay out of the conversation, and what the Tracel Console returns is data.

A file that holds another text fails with `CONFLICT`, and no file is written, unless `--force` replaces it. Commit the files to share the skill with your team, and run this again with `--force` after `tracel update` to refresh it.

Each file in the output has its `path` from that folder and its `change`: `created`, `replaced` or `unchanged`.

Effect `write`. Scope `local`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `-f, --force` |  |  |  | Replace a skill file that holds another text |

## update

Update tracel to the newest release

It replaces the executable with the newest release of its channel, and keeps the old one as `tracel.previous`, so `--rollback` can bring it back. It only replaces a `tracel` that the install script installed, which leaves a `.tracel-install.json` receipt beside it with the Tracel Console it came from, its release channel and whether it is pinned. A `tracel` that cargo, Homebrew, mise or Nix installed fails with `USAGE` and a hint naming the command that updates it, or the install command.

`--dry-run`, also spelled `--check`, works for any installation, and with no receipt it looks at the stable channel unless `--channel` names another. `--channel` is remembered even when nothing is installed. `--version` installs exactly that version, which may be older. A plain `tracel update` or `--channel` ends the pin and never goes back to an older release, so a channel that is behind leaves the installed version as it is. `--rollback` swaps back to `tracel.previous` without the network, and rolling back again goes forward. Without another program to go back to, it fails with `NOT_FOUND`.

An update changes nothing until the new executable has run. It takes a lock beside the executable and checks that the folder is writable, asks the Tracel Console for the release and checks that its signature names this product, version and platform, downloads the archive beside the executable and checks its SHA-256 and its signature against the keys built into `tracel`, then runs the new executable with `--version`, which must report the version the release announced, before swapping it in. A failure, including one to write the receipt, leaves the installed `tracel` and its previous version as they were. A folder you can't write fails with `FORBIDDEN` and a hint to use sudo or install in your home folder, another update running with `CONFLICT`, a release for this platform that the Tracel Console doesn't have with `NOT_FOUND`, an offline or unreachable Tracel Console with `UNAVAILABLE`, an interrupted download with `INTERRUPTED`, and a release whose signature or SHA-256 is not the announced one, or whose signature is for another release, with `UNTRUSTED_RELEASE`.

The new executable and receipt keep the mode of the ones they replace and, after an update with sudo, their owner. A swap that was killed is finished or dropped by the next `update` or `--rollback`. On Windows the running executable is renamed before the new one takes its place, so for that instant there is no `tracel.exe`, and a renamed executable that is still running stays beside it until a later `update` removes it.

In the output, `updated` is false when nothing was replaced, and `managed_by` says who installed this `tracel`: `tracel`, `cargo`, `homebrew`, `mise`, `nix` or `unknown`.

Effect `write`. Scope `local`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--dry-run` |  |  |  | Only say whether a newer release is available |
| `--channel <CHANNEL>` |  |  |  | Follow this release channel from now on, such as `beta` |
| `--version <VERSION>` |  |  |  | Install exactly this version, and stay on it until the next `tracel update` |
| `--rollback` |  |  |  | Go back to the version the last update replaced, and stay on it |

## commands

List the commands, with their arguments and what they return

Effect `read`. Scope `local`.

No arguments.
