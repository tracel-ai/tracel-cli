# Tracel commands

This file is generated from the commands themselves, so don't edit it. To write it again, run `UPDATE_DOCS=1 cargo test -p tracel-cli docs_commands_md`.

Each command's arguments and what it returns are here, and `tracel commands --json` lists them as data. The rules the commands share, such as the shape of the JSON and the exit codes, are in [cli.md](cli.md).

## Flags every command takes

Every command takes these, and `--help`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `-o, --output <value>` |  |  | `auto`, `human`, `json` | Choose the output format |
| `--json` |  |  |  | Print machine-readable JSON |
| `--no-input` |  |  |  | Fail instead of asking for input |
| `--project <value>` |  |  |  | Use this Tracel Console project |
| `-C <value>` |  |  |  | Run as if started in this directory |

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
| `project_selection` | Works with the project that `--project`, the environment or `tracel.toml` names, and looks for one only when it needs it. |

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
| [`update`](#update) | `write` | Update tracel to the newest release |
| [`commands`](#commands) | `read` | List the commands, with their arguments and what they return |

## run

Run a job locally or on a compute provider

Effect `spend`. Scope `project_selection`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<job>` |  |  |  | Job to run, then its own flags |
| `--list` |  |  |  | List the jobs your program defines |
| `-c, --config <value>` |  |  |  | Merge this JSON file onto the input; repeat for more |
| `--set <value>` |  |  |  | Set an input value, such as optimizer.lr=0.01; repeat for more |
| `--like <value>` |  |  |  | Start from the input this experiment recorded |
| `--offline` |  |  |  | Record the run on this machine |
| `--remote <value>` |  |  |  | Queue the job on this compute provider group |
| `--mode <value>` |  |  | `binary`, `source` | Package a compiled binary or the source |
| `--target <value>` |  |  |  | Build for this target triple; repeat for more |
| `--install-targets` |  |  |  | Install missing Rust targets with rustup |
| `--dry-run` |  |  |  | Package it without uploading or queuing anything |
| `--follow` |  |  |  | Follow its logs until it finishes |
| `<forwarded>` |  |  |  | Arguments for the program, without a job |
| `-h, --help` |  |  |  | Print help, with a job's own flags |
| `--bin <value>` |  |  |  | Binary to build, when there are several |
| `-y, --yes` |  |  |  | Queue without asking |

Returns: With `--list`, the `protocol`, the `sdk_version` and the `jobs`, each with its `name`, `description`, `input_schema` and `input_example`; with a job, its `job`, `input`, `target` (`console` or `offline`) and `exit_code`; with `--remote`, the `job_num` (null when the Tracel Console does not return it), `job_id`, `group`, `digest`, `version_id`, `command` and whether it `uploaded`, or with `--dry-run` the `namespace`, `project`, `group`, `mode`, `digest` and `command`; with `--remote --follow`, the queued job with `"type":"queued"` added, then the job's log events; and with `-- <args>`, no JSON but what the program writes.

## package

Upload a code version of the workspace

Effect `write`. Scope `project_selection`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--mode <value>` |  |  | `binary`, `source` | Package a compiled binary or the source |
| `--target <value>` |  |  |  | Build for this target triple; repeat for more |
| `--bin <value>` |  |  |  | Binary to build, when there are several |
| `--install-targets` |  |  |  | Install missing Rust targets with rustup |

Returns: The `namespace` and `project`, the `digest`, `version_id`, `mode` and `targets` of the code version, and whether it was `uploaded`, which is false when the code version already existed.

## login

Log in to the Tracel Console

Effect `write`. Scope `account`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--no-wait` |  |  |  | Start a login and finish it later with --complete |
| `--complete` |  |  |  | Finish a login started with --no-wait |
| `--timeout <value>` |  |  |  | Stop waiting after this many seconds |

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
| `--page <value>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <value>` |  | `50` |  | Show this many per page, at most 100 |
| `--sort <value>` |  |  |  | Sort by a field, asc or desc; repeat for more |

Returns: The experiments, as the Tracel Console describes them, in `items` with their `total`.

## experiments get

Show an experiment

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<experiment>` | yes |  |  | Experiment number, or latest |

Returns: The experiment, as the Tracel Console describes it.

## experiments metrics list

List the metrics an experiment recorded, and their groups

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<num>` | yes |  |  | Experiment number |

Returns: The experiment's `metric_types` and `groups`.

## experiments metrics get

Show a metric's series, or its summary

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<num>` | yes |  |  | Experiment number |
| `<metric>` | yes |  |  | Metric name |
| `--summary` |  |  |  | Show the metric's summary instead of its series |
| `--max-points <value>` |  | `100` |  | Show at most this many points |
| `--downsampling <value>` |  | `1` |  | Downsample the series by this factor |

Returns: The metric's series, or its summary with `--summary`, as the Tracel Console describes it, and `null` when there is none.

## experiments logs

Show an experiment's logs

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<num>` | yes |  |  | Experiment number |
| `--limit <value>` |  | `100` |  | Show at most this many entries |
| `--level <value>` |  |  | `trace`, `debug`, `info`, `warn`, `error` | Show only this level; repeat for more |
| `--after <value>` |  |  |  | Show entries after this sequence number |
| `--from <value>` |  |  |  | Show entries from this time |
| `--to <value>` |  |  |  | Show entries up to this time |
| `--offset <value>` |  |  |  | Skip this many entries |
| `--search <value>` |  |  |  | Show entries whose message contains this text |
| `--metadata <value>` |  |  |  | Show entries with this metadata; repeat for more |
| `--metadata-not <value>` |  |  |  | Hide entries with this metadata; repeat for more |
| `--metadata-exists <value>` |  |  |  | Show entries that have this metadata key |
| `--follow` |  |  |  | Keep showing new entries until the experiment ends |

Returns: One page of the log, as the Tracel Console returns it, with its `running`, `items`, `has_more`, `next_cursor` and `total`; with `--follow`, one line per entry, each with `"type":"log"` added, then `{"type":"end","running":false}` once the experiment has finished.

## experiments compare

Compare two experiments' config, attributes and metrics

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<base>` | yes |  |  | Experiment number to compare against |
| `<other>` | yes |  |  | Experiment number to compare |
| `--metric <value>` |  |  |  | Compare this metric; repeat for more |

Returns: The `base` and `other` experiments, the `config` and `attributes` that differ, each difference with its `path`, `base` and `other`, and the `metrics`, each with its `metric`, `group`, `base`, `other` and `delta`, which is `other - base`.

## experiments artifacts list

List an experiment's artifacts

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<experiment>` | yes |  |  | Experiment number |
| `--name <value>` |  |  |  | Show only artifacts whose name contains this text |
| `--page <value>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <value>` |  | `50` |  | Show this many per page, at most 100 |

Returns: The experiment's artifacts in `items` with their `total`, each with its `id`, `created_at`, `name`, `kind`, `bucket_id`, `experiment` and `manifest`, whose `files` each have a `rel_path`, `size_bytes` and `checksum`.

## experiments artifacts pull

Download an artifact by name or id

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<experiment>` | yes |  |  | Experiment number |
| `<artifact>` | yes |  |  | Artifact name or id |
| `-d, --directory <value>` |  |  |  | Download into this directory |
| `--force` |  |  |  | Overwrite existing files |

Returns: The `experiment` and the `artifact` pulled, the `directory` they went into, the `files` and their total `bytes`.

## jobs list

List the project's jobs, newest first

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--page <value>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <value>` |  | `50` |  | Show this many per page, at most 100 |

Returns: The jobs, as the Tracel Console describes them, in `items` with their `total`.

## jobs get

Show a job

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<num>` | yes |  |  | Job number |

Returns: The job, as the Tracel Console describes it.

## jobs logs

Show a job's logs

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<num>` | yes |  |  | Job number |
| `--tail <value>` |  |  |  | Show only its last N lines, or start following with them (10 by default) |
| `--follow` |  |  |  | Keep showing new lines until it finishes |

Returns: One line per line of the job's log, each with its `seq`, `stream`, `emitted_at` and `message`, and with `--follow` a last `{"type":"end","status":"<status>"}` once the job has finished.

## jobs cancel

Cancel a job

Effect `destroy`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<num>` | yes |  |  | Job number |
| `-y, --yes` |  |  |  | Cancel without asking |

Returns: The job, as the Tracel Console describes it after the cancellation was asked for.

## jobs wait

Wait for a job to finish

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<num>` | yes |  |  | Job number |
| `--timeout <value>` |  |  |  | Stop waiting after this many seconds |
| `--interval <value>` |  | `5` |  | Check the job every this many seconds |

Returns: The job, as the Tracel Console describes it once the wait has ended.

## link

Link the workspace to a Tracel Console project

Effect `write`. Scope `local`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<target>` |  |  |  | The project to link; without it, a terminal asks for its owner and name |
| `--create` |  |  |  | Create the project if the Tracel Console has none by that name |
| `--description <value>` |  |  |  | Describe a project it creates |
| `-f, --force` |  |  |  | Relink a workspace that is already linked |

Returns: The `namespace` and `name` of the project, whether it was `created`, and its `url`, which is null when the workspace was already linked.

## unlink

Unlink the workspace from its project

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
| `<owner>` |  |  |  | List only this namespace's projects |
| `--page <value>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <value>` |  | `50` |  | Show this many per page, at most 100 |

Returns: The projects, as the Tracel Console describes them, in `items` with their `total`.

## projects create

Create a project on the Tracel Console

Effect `write`. Scope `account`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<new_project>` | yes |  |  | The project's owner, yourself or an organization, and its name |
| `--description <value>` |  |  |  | Describe the project |
| `--type <value>` |  |  | `mlops`, `metabolic` | What the project is for [default: mlops] |

Returns: The new project's `namespace`, `name`, `description`, `created_by`, `visibility` and `project_type` (`mlops` or `metabolic`), and for a Metabolic project its `cluster`, with its `name` and `url`.

## models list

List the project's models

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--collection <value>` |  |  |  | List only the models of this collection |
| `--page <value>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <value>` |  | `50` |  | Show this many per page, at most 100 |

Returns: The models, as the Tracel Console describes them, in `items` with their `total`.

## models get

Show a model

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<model>` | yes |  |  | Model name |

Returns: The model, as the Tracel Console describes it.

## models versions list

List a model's versions

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<model>` | yes |  |  | Model name |
| `--all` |  |  |  | Include pending, failed and deleted versions |
| `--page <value>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <value>` |  | `50` |  | Show this many per page, at most 100 |

Returns: The versions of the model, as the Tracel Console describes them, in `items` with their `total`.

## models versions get

Show a version of a model, with its files and metadata

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<model>` | yes |  |  | Model name |
| `<reference>` | yes |  |  | The version: latest, 7, v7 or an alias |

Returns: The version, as the Tracel Console describes it.

## models pull

Download a model version

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<model>` | yes |  |  | Model name |
| `--version <value>` |  | `latest` |  | Download this version: latest, 7, v7 or an alias |
| `-d, --directory <value>` |  |  |  | Download into this directory |
| `--force` |  |  |  | Overwrite existing files |

Returns: The `model` and `version` pulled, the `directory` they went into, the `files`, each with its `rel_path`, `path` and `bytes`, and their total `bytes`.

## models push

Upload a directory as a new model version

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<model_name>` | yes |  |  | Model name |
| `-d, --directory <value>` | yes |  |  | Upload the files in this directory |
| `--create` |  |  |  | Create the model if it's missing |
| `--description <value>` |  |  |  | Describe a model it creates |
| `--metadata <value>` |  |  |  | Attach this JSON object to the new version |
| `--collection <value>` |  |  |  | File the model into this collection first |

Returns: The new version, as the Tracel Console describes it.

## models promote

Make an experiment artifact a new model version

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<model>` | yes |  |  | Model name |
| `--experiment <value>` | yes |  |  | Promote from this experiment number |
| `--artifact <value>` | yes |  |  | Promote this artifact, by name or id |
| `--alias <value>` |  |  |  | Point this alias at the new version |
| `--metadata <value>` |  |  |  | Attach this JSON object to the new version |
| `--create` |  |  |  | Create the model if it's missing |
| `--description <value>` |  |  |  | Describe a model it creates |
| `--collection <value>` |  |  |  | File the model into this collection first |

Returns: The new version, as the Tracel Console describes it.

## models move

Move models into a collection, or out of the one they are in

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<names>` | yes |  |  | Models to move, followed by the slug of the collection to move them into |
| `--out` |  |  |  | Take the models out of their collection, so that every name is a model |

Returns: The `models` it moved, each with its `model`, the collection it was `from` and the one it went `to`, which is null for none.

## models aliases list

List a model's aliases

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<model>` | yes |  |  | Model name |

Returns: The model's aliases, as the Tracel Console describes them, in `items` with their `total`.

## models aliases set

Point an alias at a ready version

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<model>` | yes |  |  | Model name |
| `<alias>` | yes |  |  | Alias name |
| `<version>` | yes |  |  | Version number |
| `--expect <value>` |  |  |  | Move it only if it points at this version now |

Returns: The alias, as the Tracel Console describes it.

## models aliases delete

Delete an alias

Effect `destroy`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<model>` | yes |  |  | Model name |
| `<alias>` | yes |  |  | Alias name |
| `-y, --yes` |  |  |  | Delete without asking |

Returns: The `model` and the `alias`, and whether it was `deleted`.

## models collections list

List the project's collections

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--page <value>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <value>` |  | `50` |  | Show this many per page, at most 100 |
| `--search <value>` |  |  |  | Show only the collections whose name matches this text |

Returns: The collections, as the Tracel Console describes them, in `items` with their `total`.

## models collections get

Show a collection

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<collection>` | yes |  |  | Collection slug |

Returns: The collection, as the Tracel Console describes it.

## models collections create

Create a collection

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<name>` | yes |  |  | Collection name, from which the Tracel Console derives its slug |
| `--description <value>` |  |  |  | Describe the collection |

Returns: The collection, as the Tracel Console describes it.

## models collections update

Rename a collection or change its description

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<collection>` | yes |  |  | Collection slug |
| `--name <value>` |  |  |  | Rename it, which gives it a new slug |
| `--description <value>` |  |  |  | Replace its description |
| `--no-description` |  |  |  | Clear its description |

Returns: The collection, as the Tracel Console describes it.

## models collections delete

Delete a collection, keeping its models in the project

Effect `destroy`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<collection>` | yes |  |  | Collection slug |
| `-y, --yes` |  |  |  | Delete without asking |

Returns: The `collection` and whether it was `deleted`.

## datasets list

List the project's datasets

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--page <value>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <value>` |  | `50` |  | Show this many per page, at most 100 |

Returns: The datasets, as the Tracel Console describes them, in `items` with their `total`.

## datasets get

Show a dataset and its metadata

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<dataset>` | yes |  |  | Dataset name |

Returns: The dataset, as the Tracel Console describes it.

## datasets versions list

List a dataset's published versions

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<dataset>` | yes |  |  | Dataset name |
| `--page <value>` |  | `0` |  | Show this page, counting from 0 |
| `--limit <value>` |  | `50` |  | Show this many per page, at most 100 |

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
| `<node>` | yes |  |  | Node name or id |

Returns: The node, with its `id`, `name`, `status`, `last_seen_at`, `facts`, `groups`, `upgrade` and `lending`.

## metabolic nodes add

Add a node and save its install script

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<name>` | yes |  |  | The name the node will have |
| `--force` |  |  |  | Replace the secret file if it exists |
| `--secret-file <value>` |  |  |  | Write the install script to a new file, readable only by you on Unix |
| `--show-secret` |  |  |  | Print the install script |

Returns: The new node's `name`, `token_id` and `expires_at`, the `secret_file` when the install script went to a file, and the `secret`, which is the install script, with `--show-secret`.

## metabolic nodes wait

Wait for a node to enroll and come online

Effect `read`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<node>` | yes |  |  | Node name or id |
| `--timeout <value>` |  |  |  | Stop waiting after this many seconds |
| `--interval <value>` |  | `5` |  | Check the node every this many seconds |

Returns: The node, as `metabolic nodes get` shows it once the wait has ended.

## metabolic nodes rename

Rename a node

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<node>` | yes |  |  | Node name or id |
| `<name>` | yes |  |  | The node's new name |

Returns: The node's `id`, its new `name` and its `previous_name`.

## metabolic nodes upgrade

Upgrade a node to the latest release

Effect `disrupt`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<node>` | yes |  |  | Node name or id |
| `--wait` |  |  |  | Wait until the node is back online on the new release |
| `--timeout <value>` |  |  |  | With --wait, stop waiting after this many seconds |
| `--interval <value>` |  | `5` |  | With --wait, check the node every this many seconds |
| `-y, --yes` |  |  |  | Upgrade without asking |

Returns: The node's `id` and `name`, the release it ran `from` when it had reported one, the release it goes `to`, and whether the upgrade is `done`, which is true with `--wait` once the node runs the release.

## metabolic nodes revoke

Revoke a node, so that it can never reconnect

Effect `destroy`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<node>` | yes |  |  | Node name or id |
| `--grace <value>` |  | `30` |  | Seconds to let replies in progress finish, once the programs are unloaded |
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
| `<program>` | yes |  |  | Program name or id |

Returns: The `program` and its `instances`, each with its `node`, `node_status`, `serving`, `cards`, `phase`, `fault_code`, `fault_message`, `stalled_since` and `last_load`.

## metabolic keys list

List the cluster's keys, revoked ones included

Effect `read`. Scope `project`.

No arguments.

Returns: The cluster's keys in `items` with their `total`, each with its `id`, `name`, `display_prefix`, `created_by`, `created_at`, `expires_at`, `revoked_at` and `status` (`active`, `expired` or `revoked`).

## metabolic keys create

Create a key that lets clients call the cluster's models, and keep its secret in a file

Effect `write`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<name>` | yes |  |  | Key name |
| `--expires <value>` |  |  |  | Days the key lasts, from now [default: 90] |
| `--no-expiry` |  |  |  | Never expire |
| `--secret-file <value>` |  |  |  | Write the secret to a new file, readable only by you on Unix |
| `--show-secret` |  |  |  | Print the secret |
| `--force` |  |  |  | Replace the secret file if it exists |

Returns: The key as `metabolic keys list` shows it, with the cluster's `url`, the `secret_file` when the secret went to a file, and the `secret` with `--show-secret`.

## metabolic keys revoke

Revoke a key, so that clients using it are refused

Effect `destroy`. Scope `project`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `<key>` | yes |  |  | Key name or id |
| `-y, --yes` |  |  |  | Revoke without asking |

Returns: The key's `id` and `name`, and whether it is `revoked`.

## update

Update tracel to the newest release

Effect `write`. Scope `local`.

| Argument | Required | Default | Values | Help |
| --- | --- | --- | --- | --- |
| `--dry-run` |  |  |  | Only say whether a newer release is available |
| `--channel <value>` |  |  |  | Follow this release channel from now on, such as `beta` |
| `--version <value>` |  |  |  | Install exactly this version, and stay on it until the next `tracel update` |
| `--rollback` |  |  |  | Go back to the version the last update replaced, and stay on it |

Returns: The version it ran `from` and goes `to`, the `release_channel`, whether it `updated`, which is false when nothing was replaced, and who it is `managed_by` (`tracel`, `cargo`, `homebrew`, `mise`, `nix` or `unknown`).

## commands

List the commands, with their arguments and what they return

Effect `read`. Scope `local`.

No arguments.

Returns: The commands, in `items` with their `total`, each with its `path`, `summary`, `effect`, `scope`, `arguments` and `returns`.
