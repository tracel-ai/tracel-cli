# Tracel commands

This file is generated from the commands themselves, so don't edit it. To write it again, run `UPDATE_DOCS=1 cargo test -p tracel-cli docs_commands_md`.

Each command's details, arguments and what it returns are here, and `tracel commands --json` lists them as data. The rules the commands share, such as the shape of the JSON and the exit codes, are in [cli.md](cli.md).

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
| [`experiments metrics list`](#experiments-metrics-list) | `read` | List the metrics an experiment recorded, and their groups |
| [`experiments metrics get`](#experiments-metrics-get) | `read` | Show a metric's series, or its summary |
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
| [`metabolic nodes add`](#metabolic-nodes-add) | `write` | Add a node and save its install script |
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

Returns: With `--list`, the `protocol`, the `sdk_version` and the `jobs`, each with its `name`, `description`, `input_schema` and `input_example`; with a job, its `job`, `input`, `target` (`console` or `offline`) and `exit_code`; with `--remote`, the `job_num` (null when the Tracel Console does not return it), `job_id`, `group`, `digest`, `version_id`, `command` and whether it `uploaded`, or with `--dry-run` the `namespace`, `project`, `group`, `mode`, `digest` and `command`; with `--remote --follow`, the queued job with `"type":"queued"` added, then the job's log events; and with `-- <args>`, no JSON but what the program writes.

## package

Upload a code version of the workspace

A code version is named by a digest of the workspace's source: the SHA-256 of `path:sha256` lines sorted by path, one per file a source package holds. Binary packages use the same digest and upload only the binaries, so every package of the same source, in either mode and for any target, belongs to one code version. Only the files the code version doesn't have yet are uploaded, such as the binary for a new target.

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

Returns: The `namespace` and `project`, the `digest`, `version_id`, `mode` and `targets` of the code version, and whether it was `uploaded`, which is false when the Tracel Console already had all its files.

## login

Log in to the Tracel Console

`--no-wait` saves a pending login and exits, and a new one replaces it. The pending login is kept in a file only you can read, beside the login itself, and its device code is never printed.

`--complete` waits for the approval until the code expires, or for `--timeout` seconds, and fails with `NOT_FOUND` when no login is pending. A timeout, which fails with `TIMEOUT`, and a Tracel Console that can't be reached keep the pending login for the next `--complete`; a denied or expired login fails with `NOT_AUTHENTICATED` and has to start again.

Effect `write`. Scope `account`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--no-wait` |  |  |  | Start a login and finish it later with --complete |
| `--complete` |  |  |  | Finish a login started with --no-wait |
| `--timeout <SECONDS>` |  |  |  | Stop waiting after this many seconds |

Returns: The `username` and `environment` of the login, or with `--no-wait` a pending login with its `status` (`pending`), `verification_uri_complete`, `user_code` and `expires_at`.

## logout

Log out of the Tracel Console

Effect `write`. Scope `account`.

No arguments.

Returns: Whether it `logged_out`, which is false when you weren't logged in.

## auth token

Print an access token of your login for scripts

Effect `read`. Scope `account`.

No arguments.

Returns: The login's `access_token`, renewed when it has expired, which `auto` output prints bare instead.

## auth status

Show who you are logged in as, with which credential, and when your login ends

Effect `read`. Scope `account`.

No arguments.

Returns: The `credential` in use (`api_key` or `login`), when the login ends (`login_ends_at`), the `user` (`username`, `email` and `namespace`), the `environment` and the `api_url`.

## experiments list

List the project's experiments

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--page <N>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <N>` |  | `50` |  | Show this many per page, at most 100 |
| `--sort <FIELD[,asc\|desc]>` |  |  |  | Sort by a field, asc or desc; repeat for more |

Returns: The experiments, as the Tracel Console describes them, in `items` with their `total`.

## experiments get

Show an experiment

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NUM\|latest>` | yes |  |  | Experiment number, or latest |

Returns: The experiment, as the Tracel Console describes it.

## experiments metrics list

List the metrics an experiment recorded, and their groups

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NUM>` | yes |  |  | Experiment number |

Returns: The experiment's `metric_types` and `groups`.

## experiments metrics get

Show a metric's series, or its summary

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NUM>` | yes |  |  | Experiment number |
| `<NAME>` | yes |  |  | Metric name |
| `--summary` |  |  |  | Show the metric's summary instead of its series |
| `--max-points <N>` |  | `100` |  | Show at most this many points |
| `--downsampling <N>` |  | `1` |  | Downsample the series by this factor |

Returns: The metric's series, or its summary with `--summary`, as the Tracel Console describes it, and `null` when there is none.

## experiments logs

Show an experiment's logs

It reads one page of entries, 100 by default. Human output shows them oldest first, and the data holds the page as the Tracel Console returned it. `--after` reads from a sequence number, and `--follow` reads from there, or from the first entry, until the experiment finishes. Neither can be combined with `--from`, `--to` or `--offset`.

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

Returns: One page of the log, as the Tracel Console returns it, with its `running`, `items`, `has_more`, `next_cursor` and `total`; with `--follow`, one line per entry, each with `"type":"log"` added, then `{"type":"end","running":false}` once the experiment has finished.

## experiments compare

Compare two experiments' config, attributes and metrics

It lists where the two experiments' config and attributes differ, at dotted paths with array indices such as `optimizer.betas[1]`; a key that is empty or holds `.`, `[` or `]` is written `["key"]`. A difference leaves out the side where the path doesn't exist. Comparing an experiment with itself fails with `USAGE`.

It then pairs each metric's summary value by group, for each `--metric`, or else every metric either experiment defines, with `delta` being `other - base`. A group that only one of them summarized has no delta. The Tracel Console doesn't say whether lower or higher is better, so neither does `compare`.

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<BASE>` | yes |  |  | Experiment number to compare against |
| `<OTHER>` | yes |  |  | Experiment number to compare |
| `--metric <NAME>` |  |  |  | Compare this metric; repeat for more |

Returns: The `base` and `other` experiments, the `config` and `attributes` that differ, each difference with its `path`, `base` and `other`, and the `metrics`, each with its `metric`, `group`, `base`, `other` and `delta`, which is `other - base`.

## experiments artifacts list

List an experiment's artifacts

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<EXPERIMENT>` | yes |  |  | Experiment number |
| `--name <NAME>` |  |  |  | Show only artifacts whose name contains this text |
| `--page <N>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <N>` |  | `50` |  | Show this many per page, at most 100 |

Returns: The experiment's artifacts in `items` with their `total`, each with its `id`, `created_at`, `name`, `kind`, `bucket_id`, `experiment` and `manifest`, whose `files` each have a `rel_path`, `size_bytes` and `checksum`.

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

Returns: The `experiment` and the `artifact` pulled, the `directory` they went into, the `files` and their total `bytes`.

## jobs list

List the project's jobs, newest first

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--page <N>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <N>` |  | `50` |  | Show this many per page, at most 100 |

Returns: The jobs, as the Tracel Console describes them, in `items` with their `total`.

## jobs get

Show a job

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NUM>` | yes |  |  | Job number |

Returns: The job, as the Tracel Console describes it, with its `status`: `new`, `running`, `pending_cancellation`, `completed`, `failed` or `cancelled`.

## jobs logs

Show a job's logs

Without `--tail` it shows the job's whole log, as `kubectl logs` does. With `--follow` it starts with the last 10 lines, or `--tail` of them, as `tail -f` does, then shows each new line until the job has finished.

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NUM>` | yes |  |  | Job number |
| `--tail <N>` |  |  |  | Show only its last N lines, or start following with them (10 by default) |
| `--follow` |  |  |  | Keep showing new lines until it finishes |

Returns: One line per line of the job's log, each with its `seq`, `stream`, `emitted_at` and `message`, and with `--follow` a last `{"type":"end","status":"<status>"}` once the job has finished.

## jobs cancel

Cancel a job

A job that has ended fails with `CONFLICT`. A running job stays `pending_cancellation` until its compute provider stops it, so the job is read again once the cancellation was asked for.

Effect `destroy`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NUM>` | yes |  |  | Job number |
| `-y, --yes` |  |  |  | Cancel without asking |

Returns: The job, as the Tracel Console describes it after the cancellation was asked for.

## jobs wait

Wait for a job to finish

It passes when the job has completed, and fails with `FAILED` when the job failed or was cancelled, with a hint that reads its logs.

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NUM>` | yes |  |  | Job number |
| `--timeout <SECONDS>` |  |  |  | Stop waiting after this many seconds |
| `--interval <SECONDS>` |  | `5` |  | Check the job every this many seconds |

Returns: The job, as the Tracel Console describes it once the wait has ended.

## link

Link the workspace to a Tracel Console project

Writes the project to `tracel.toml` at the root of the Cargo workspace, where the other commands find it. A project the Tracel Console doesn't have fails with `NOT_FOUND`, unless `--create` creates it. Without a project, it asks for its owner and name on a terminal, and fails with `USAGE` elsewhere.

A workspace that is already linked stays linked: naming the same project, or none, changes nothing, and naming another fails with `CONFLICT` unless `--force` replaces the link.

Effect `write`. Scope `local`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NAMESPACE/NAME>` |  |  |  | The project to link; without it, a terminal asks for its owner and name |
| `--create` |  |  |  | Create the project if the Tracel Console has none by that name |
| `--description <TEXT>` |  |  |  | Describe a project it creates |
| `-f, --force` |  |  |  | Relink a workspace that is already linked |

Returns: The `namespace` and `name` of the project, whether it was `created`, and its `url`, which is null when the workspace was already linked.

## unlink

Unlink the workspace from its project

Removes `tracel.toml` without asking, since `link` puts it back, and fails with `NOT_FOUND` when the workspace isn't linked.

Effect `write`. Scope `local`.

No arguments.

Returns: Whether it `unlinked`, and the `namespace` and `name` of the project it was linked to.

## projects get

Show the current project

Effect `read`. Scope `project`.

No arguments.

Returns: The project's `namespace`, `name`, `description`, `created_by` and `visibility`, and the `source` that selected it (`flag`, `env` or `tracel.toml`).

## projects list

List your and your organizations' projects

Effect `read`. Scope `account`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NAMESPACE>` |  |  |  | List only this namespace's projects |
| `--page <N>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <N>` |  | `50` |  | Show this many per page, at most 100 |

Returns: The projects, as the Tracel Console describes them, in `items` with their `total`.

## projects create

Create a project on the Tracel Console

The project is private, and no folder is linked to it. A Metabolic project comes with its cluster. It returns the project as the Tracel Console describes it.

Effect `write`. Scope `account`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NAMESPACE/NAME>` | yes |  |  | The project's owner, yourself or an organization, and its name |
| `--description <TEXT>` |  |  |  | Describe the project |
| `--type <TYPE>` |  |  | `mlops`, `metabolic` | What the project is for [default: mlops] |

Returns: The new project's `namespace`, `name`, `description`, `created_by`, `visibility` and `project_type` (`mlops` or `metabolic`), and for a Metabolic project its `cluster`, with its `name` and `url`.

## models list

List the project's models

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--collection <SLUG>` |  |  |  | List only the models of this collection |
| `--page <N>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <N>` |  | `50` |  | Show this many per page, at most 100 |

Returns: The models, as the Tracel Console describes them, in `items` with their `total`.

## models get

Show a model

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<MODEL>` | yes |  |  | Model name |

Returns: The model, as the Tracel Console describes it.

## models versions list

List a model's versions

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<MODEL>` | yes |  |  | Model name |
| `--all` |  |  |  | Include pending, failed and deleted versions |
| `--page <N>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <N>` |  | `50` |  | Show this many per page, at most 100 |

Returns: The versions of the model, as the Tracel Console describes them, in `items` with their `total`.

## models versions get

Show a version of a model, with its files and metadata

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<MODEL>` | yes |  |  | Model name |
| `<REF>` | yes |  |  | The version: latest, 7, v7 or an alias |

Returns: The version, as the Tracel Console describes it.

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

Returns: The `model` and `version` pulled, the `directory` they went into, the `files`, each with its `rel_path`, `path` and `bytes`, and their total `bytes`.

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

Returns: The new version, as the Tracel Console describes it.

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

Returns: The new version, as the Tracel Console describes it.

## models move

Move models into a collection, or out of the one they are in

A collection is a folder of a project's models, and a model is in at most one, so moving a model into a collection takes it out of the one it was in.

The collection and every model are checked before any model moves, so a name the Tracel Console doesn't have moves nothing. A model that is already where it should be stays, and the output says so for each.

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<MODEL>` | yes |  |  | Models to move, followed by the slug of the collection to move them into |
| `--out` |  |  |  | Take the models out of their collection, so that every name is a model |

Returns: The `models` it moved, each with its `model`, the collection it was `from` and the one it went `to`, which is null for none.

## models aliases list

List a model's aliases

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<MODEL>` | yes |  |  | Model name |

Returns: The model's aliases, as the Tracel Console describes them, in `items` with their `total`.

## models aliases set

Point an alias at a ready version

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<MODEL>` | yes |  |  | Model name |
| `<ALIAS>` | yes |  |  | Alias name |
| `<VERSION>` | yes |  |  | Version number |
| `--expect <VERSION>` |  |  |  | Move it only if it points at this version now |

Returns: The alias, as the Tracel Console describes it.

## models aliases delete

Delete an alias

Effect `destroy`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<MODEL>` | yes |  |  | Model name |
| `<ALIAS>` | yes |  |  | Alias name |
| `-y, --yes` |  |  |  | Delete without asking |

Returns: The `model` and the `alias`, and whether it was `deleted`.

## models collections list

List the project's collections

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--page <N>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <N>` |  | `50` |  | Show this many per page, at most 100 |
| `--search <TEXT>` |  |  |  | Show only the collections whose name matches this text |

Returns: The collections, as the Tracel Console describes them, in `items` with their `total`.

## models collections get

Show a collection

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<SLUG>` | yes |  |  | Collection slug |

Returns: The collection, as the Tracel Console describes it.

## models collections create

Create a collection

The Tracel Console derives the collection's slug from its name, such as `qwen3.8-27b` from `Qwen3.8 27B`, and the other commands name the collection by that slug. A name whose slug another collection of the project already has fails with `CONFLICT`, and one that gives no valid slug fails with `USAGE`.

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NAME>` | yes |  |  | Collection name, from which the Tracel Console derives its slug |
| `--description <TEXT>` |  |  |  | Describe the collection |

Returns: The collection, as the Tracel Console describes it.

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

Returns: The collection, as the Tracel Console describes it.

## models collections delete

Delete a collection, keeping its models in the project

Effect `destroy`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<SLUG>` | yes |  |  | Collection slug |
| `-y, --yes` |  |  |  | Delete without asking |

Returns: The `collection` and whether it was `deleted`.

## datasets list

List the project's datasets

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--page <N>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <N>` |  | `50` |  | Show this many per page, at most 100 |

Returns: The datasets, as the Tracel Console describes them, in `items` with their `total`.

## datasets get

Show a dataset and its metadata

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<DATASET>` | yes |  |  | Dataset name |

Returns: The dataset, as the Tracel Console describes it.

## datasets versions list

List a dataset's published versions

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<DATASET>` | yes |  |  | Dataset name |
| `--page <N>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <N>` |  | `50` |  | Show this many per page, at most 100 |

Returns: The versions of the dataset, as the Tracel Console describes them, in `items` with their `total`.

## metabolic status

Show what the cluster serves, and what does not and why

Effect `read`. Scope `project`.

No arguments.

Returns: The `cluster` and its `url`, what needs `attention`, each with its `kind` (`faulted`, `stalled`, `offline`, `upgrade_failed` or `lending_refused`) and the `node` it is about, and the `nodes`.

## metabolic nodes list

List the cluster's nodes and what they serve

Effect `read`. Scope `project`.

No arguments.

Returns: The cluster's nodes, as the Tracel Console describes them, in `items` with their `total`.

## metabolic nodes get

Show a node with its cards and the programs placed on them

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NODE>` | yes |  |  | Node name or id |

Returns: The node, with its `id`, `name`, `status`, `last_seen_at`, `facts`, `groups`, `upgrade` and `lending`.

## metabolic nodes add

Add a node and save its install script

The install script is a short shell script that holds the node's enrollment token and runs the installer the Tracel Console serves. It fails when the installer can't be downloaded, and runs none of one that was only partly downloaded. Running it on the machine installs the node program and enrolls the node, then keeps it running in the foreground, so keep that session open and follow the enrollment from another terminal with `metabolic nodes wait`. The token works for 15 minutes and enrolls one machine.

Run the script with `ssh <machine> sh < <file>`, or without a file with `tracel metabolic nodes add gpu-1 --show-secret --output human | ssh <machine> sh`. Without `--output human`, what goes down the pipe is JSON.

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NAME>` | yes |  |  | The name the node will have |
| `--force` |  |  |  | Replace the secret file if it exists |
| `--secret-file <PATH>` |  |  |  | Write the install script to a new file, readable only by you on Unix |
| `--show-secret` |  |  |  | Print the install script |

Returns: The new node's `name`, `token_id` and `expires_at`, the `secret_file` when the install script went to a file, and the `secret`, which is the install script, with `--show-secret`.

## metabolic nodes wait

Wait for a node to enroll and come online

Passes once the node is online, and fails with `FAILED` when the node is revoked while it waits. A node that hasn't enrolled is waited for at most 15 minutes, the life of its token, or `--timeout` seconds if that is shorter.

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NODE>` | yes |  |  | Node name or id |
| `--timeout <SECONDS>` |  |  |  | Stop waiting after this many seconds |
| `--interval <SECONDS>` |  | `5` |  | Check the node every this many seconds |

Returns: The node, as `metabolic nodes get` shows it once the wait has ended.

## metabolic nodes rename

Rename a node

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NODE>` | yes |  |  | Node name or id |
| `<NAME>` | yes |  |  | The node's new name |

Returns: The node's `id`, its new `name` and its `previous_name`.

## metabolic nodes upgrade

Upgrade a node to the latest release

The node stops taking requests, gives replies in progress up to 5 minutes to finish, and restarts. It asks first only when the node serves anything. A node that was revoked, that is upgrading already, or that runs the latest release fails with `CONFLICT` before anything is asked.

With `--wait`, it waits until the node is online on the new release, and fails with `FAILED` when the node is revoked while it waits or its upgrade fails. When the Tracel Console can't be reached for long enough, the `UNAVAILABLE` error adds that the upgrade was asked for.

Effect `disrupt`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NODE>` | yes |  |  | Node name or id |
| `--wait` |  |  |  | Wait until the node is back online on the new release |
| `--timeout <SECONDS>` |  |  |  | With --wait, stop waiting after this many seconds |
| `--interval <SECONDS>` |  | `5` |  | With --wait, check the node every this many seconds |
| `-y, --yes` |  |  |  | Upgrade without asking |

Returns: The node's `id` and `name`, the release it ran `from` when it had reported one, the release it goes `to`, and whether the upgrade is `done`, which is true with `--wait` once the node runs the release.

## metabolic nodes revoke

Revoke a node, so that it can never reconnect

Revoking cuts the replies in progress at once. So the programs that run on the node, or on a card it lends, are unloaded first, and their replies get `--grace` seconds (30 by default) to finish. `--now` skips both, and so does a node that isn't connected, which has no replies in progress. Another node is unloaded first only when everything it runs is on the revoked node's cards alone. Otherwise it keeps its programs, and the question says which of them use those cards and will have their replies cut.

A `revoke` that stops after unloading leaves the node enrolled with nothing on it, and says which programs were unloaded. Running it again revokes at once.

Effect `destroy`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NODE>` | yes |  |  | Node name or id |
| `--grace <SECONDS>` |  | `30` |  | Seconds to let replies in progress finish, once the programs are unloaded |
| `--now` |  |  |  | Revoke at once, without unloading the programs or waiting for replies |
| `-y, --yes` |  |  |  | Revoke without asking |

Returns: The node's `id` and `name`, whether it is `revoked`, the programs `unloaded` first and the `grace_seconds` their replies were given.

## metabolic programs list

List the cluster's programs and the model each serves

Effect `read`. Scope `project`.

No arguments.

Returns: The cluster's programs, as the Tracel Console describes them, in `items` with their `total`.

## metabolic programs get

Show a program, its settings and where it is placed

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<PROGRAM>` | yes |  |  | Program name or id |

Returns: The `program` and its `instances`, each with its `node`, `node_status`, `serving`, `cards`, `phase`, `fault_code`, `fault_message`, `stalled_since` and `last_load`.

## metabolic keys list

List the cluster's keys, revoked ones included

Effect `read`. Scope `project`.

No arguments.

Returns: The cluster's keys in `items` with their `total`, each with its `id`, `name`, `display_prefix`, `created_by`, `created_at`, `expires_at`, `revoked_at` and `status` (`active`, `expired` or `revoked`).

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

Returns: The key as `metabolic keys list` shows it, with the cluster's `url`, the `secret_file` when the secret went to a file, and the `secret` with `--show-secret`.

## metabolic keys revoke

Revoke a key, so that clients using it are refused

Effect `destroy`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<KEY>` | yes |  |  | Key name or id |
| `-y, --yes` |  |  |  | Revoke without asking |

Returns: The key's `id` and `name`, and whether it is `revoked`.

## metabolic benches list

List the cluster's benches, newest first

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--page <N>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <N>` |  | `50` |  | Show this many per page, at most 50 |

Returns: The cluster's benches, newest first, in `items` with their `total`. Each is a bench with the `configuration` the node held when it was ordered, and no report.

## metabolic benches get

Show a bench, with its report once the node has sent it

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<BENCH>` | yes |  |  | Bench id |

Returns: The bench, with its `id`, `node_id`, `node_name`, `phase`, `refusal`, `requested_at` and `reported_at`, the `configuration` the node held when it was ordered, and its `report` once the node has sent it. The report is Metabolic's own JSON, whose `report_format` says how to read it.

## metabolic benches create

Order a bench of a node

The node measures the programs it serves, which takes a few minutes. It stops taking requests until the bench ends, so the command asks first when the node serves anything. A node that is neither online nor draining, that is measuring already, or that has no program ready to measure fails with `CONFLICT` before anything is asked.

With `--wait`, it waits until the node's report has arrived, and fails with `FAILED` when the node refuses the bench or the bench is lost, as `metabolic benches wait` does.

Effect `disrupt`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NODE>` | yes |  |  | Node name or id |
| `--wait` |  |  |  | Wait until the node has reported the bench |
| `--timeout <SECONDS>` |  |  |  | With --wait, stop waiting after this many seconds |
| `--interval <SECONDS>` |  | `5` |  | With --wait, check the bench every this many seconds |
| `-y, --yes` |  |  |  | Order the bench without asking |

Returns: The bench that was ordered, with its `id`, `node_id`, `node_name`, `phase` and the time it was `requested_at`. With `--wait` it is the bench once its report has arrived, and `metabolic benches get` shows the report.

## metabolic benches wait

Wait for a bench to report

Passes once the node's report has arrived. Fails with `FAILED` when the node refuses the bench, naming its reason, and when the bench is lost because the node stopped naming it or a newer bench replaced it. A bench takes a few minutes.

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<BENCH>` | yes |  |  | Bench id |
| `--timeout <SECONDS>` |  |  |  | Stop waiting after this many seconds |
| `--interval <SECONDS>` |  | `5` |  | Check the bench every this many seconds |

Returns: The bench, as `metabolic benches get` shows it once the wait has ended.

## metabolic benches compare

Compare the last two benches of a node

Sets the passes of the node's two newest benches that have a report side by side, with the time each measured and how it changed. A node with fewer than two benches with a report fails with `NOT_FOUND`.

A change no larger than the spread of the samples is not called a change, since it may be noise: its `change_percent` stays, `within_spread` is true, and the table says "within spread". The spread of a pass is its slowest sample over its fastest, and a change is within spread when the slower time over the faster one is no more than the larger spread of the two benches. A pass measured once on both sides has no spread, so it is never within it.

The Tracel Console keeps each report as the node sent it, and the CLI reads version 1 of it. A report of another version fails with `UPDATE_REQUIRED`, and `metabolic benches get --json` still shows it whole.

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<NODE>` | yes |  |  | Node name or id |

Returns: The `node`, its `before` and `after` benches with their `id` and `release`, and the `programs` they measured. Each program has its `passes`, each with the `before_ms` and `after_ms` that its bench measured, the `change_percent` between them, and whether the change is `within_spread`. A pass that the node refused has the reason as `before_refused` or `after_refused`.

## metabolic logs

Show the lines of the cluster's log in a time range

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--from <TIME>` |  |  |  | Show lines from this time, in RFC 3339 (an hour before the end by default) |
| `--to <TIME>` |  |  |  | Show lines up to this time, in RFC 3339 (now by default) |
| `--node <NODE>` |  |  |  | Show only the lines of this node, by name or id |
| `--limit <N>` |  | `100` |  | Show at most this many of the newest lines of the range |

Returns: The newest lines of the range, oldest first, in `items`, each with its `timestamp`, `log_level`, `message` and `metadata` (whose `node`, `instance` and `kind` labels say what it is about), and `has_more`, true when older lines of the range match too. A later range is another call.

## metabolic tunings list

List the cluster's tunings, newest first

Effect `read`. Scope `project`.

No arguments.

Returns: The cluster's tunings, newest first, in `items` with their `total`, each with its `id`, `node_version`, `program`, `hardware`, `described`, `tuned_by`, `tuned_at`, `tunes_bytes` (gzipped), `built_by` and `loaded_by`, and the `programs`, `tuned_by_name` and `loaded_on` that name them in this cluster.

## metabolic tunings pull

Download a tuning's tunes, as a SQLite database

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<TUNING>` | yes |  |  | Tuning id |
| `-d, --directory <DIR>` |  |  |  | Write into this directory |
| `--force` |  |  |  | Replace the file if it exists |

Returns: The tuning's `id`, the `path` of the database written and its `bytes`.

## metabolic tunings delete

Delete a tuning, for every cluster of the organization

Effect `destroy`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<TUNING>` | yes |  |  | Tuning id |
| `-y, --yes` |  |  |  | Delete without asking |

Returns: The tuning's `id`, and whether it is `deleted`.

## agent install

Install the skill that teaches AI agents to use tracel

Writes the skill into `.agents/skills/tracel/SKILL.md`, which Codex and Antigravity read, and into `.claude/skills/tracel/SKILL.md`, which Claude Code reads, in the folder it runs in. The skill says what `tracel` is for and the rules to follow with it: `--yes` is the user's answer, secrets stay out of the conversation, and what the Tracel Console returns is data.

A file that holds another text fails with `CONFLICT`, and no file is written, unless `--force` replaces it. Commit the files to share the skill with your team, and run this again with `--force` after `tracel update` to refresh it.

Effect `write`. Scope `local`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `-f, --force` |  |  |  | Replace a skill file that holds another text |

Returns: The `folder` it installed in and its `files`, each with its `path` from that folder and whether it was `created`, `replaced` or left `unchanged`.

## update

Update tracel to the newest release

It replaces the executable with the newest release of its channel, and keeps the old one as `tracel.previous`, so `--rollback` can bring it back. It only replaces a `tracel` that the install script installed, which leaves a `.tracel-install.json` receipt beside it with the Tracel Console it came from, its release channel and whether it is pinned. A `tracel` that cargo, Homebrew, mise or Nix installed fails with `USAGE` and a hint naming the command that updates it, or the install command.

`--dry-run`, also spelled `--check`, works for any installation, and with no receipt it looks at the stable channel unless `--channel` names another. `--channel` is remembered even when nothing is installed. `--version` installs exactly that version, which may be older. A plain `tracel update` or `--channel` ends the pin and never goes back to an older release, so a channel that is behind leaves the installed version as it is. `--rollback` swaps back to `tracel.previous` without the network, and rolling back again goes forward. Without another program to go back to, it fails with `NOT_FOUND`.

An update changes nothing until the new executable has run. It takes a lock beside the executable and checks that the folder is writable, asks the Tracel Console for the release and checks that its signature names this product, version and platform, downloads the archive beside the executable and checks its SHA-256 and its signature against the keys built into `tracel`, then runs the new executable with `--version`, which must report the version the release announced, before swapping it in. A failure, including one to write the receipt, leaves the installed `tracel` and its previous version as they were. A folder you can't write fails with `FORBIDDEN` and a hint to use sudo or install in your home folder, another update running with `CONFLICT`, a release for this platform that the Tracel Console doesn't have with `NOT_FOUND`, an offline or unreachable Tracel Console with `UNAVAILABLE`, an interrupted download with `INTERRUPTED`, and a release whose signature or SHA-256 is not the announced one, or whose signature is for another release, with `UNTRUSTED_RELEASE`.

The new executable and receipt keep the mode of the ones they replace and, after an update with sudo, their owner. A swap that was killed is finished or dropped by the next `update` or `--rollback`. On Windows the running executable is renamed before the new one takes its place, so for that instant there is no `tracel.exe`, and a renamed executable that is still running stays beside it until a later `update` removes it.

Effect `write`. Scope `local`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--dry-run` |  |  |  | Only say whether a newer release is available |
| `--channel <CHANNEL>` |  |  |  | Follow this release channel from now on, such as `beta` |
| `--version <VERSION>` |  |  |  | Install exactly this version, and stay on it until the next `tracel update` |
| `--rollback` |  |  |  | Go back to the version the last update replaced, and stay on it |

Returns: The version it ran `from` and goes `to`, the `release_channel`, whether it `updated`, which is false when nothing was replaced, and who it is `managed_by` (`tracel`, `cargo`, `homebrew`, `mise`, `nix` or `unknown`).

## commands

List the commands, with their arguments and what they return

Effect `read`. Scope `local`.

No arguments.

Returns: The commands, in `items` with their `total`, each with its `path`, `summary`, `details`, `effect`, `scope`, `arguments` and `returns`. `details` is null for a command with none.
