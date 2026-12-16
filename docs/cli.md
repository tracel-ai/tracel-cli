# Tracel CLI reference

This page states the rules the commands share. `tracel <command> --help` lists
each command's flags.

## Output

A command writes its result on stdout and everything else on stderr: progress,
questions, warnings and errors. The format is the first of these that is set:

1. `--json`, which can't be combined with `--output`;
2. `-o, --output <auto|human|json>`;
3. `TRACEL_OUTPUT=human` or `TRACEL_OUTPUT=json`;
4. `auto`: human on a terminal, and JSON when stdout goes to a file or another
   program.

`auth token` and `run -- <args>` are plain text under `auto` too: `auth token`
prints the bare token, and `run -- <args>` writes what the program it runs
writes. Help and version output keep clap's own format.

On a terminal, a command that reads shows its result in a frame titled with a
line that sums it up, the project and the environment when it isn't
production. A command that changes something says what it does and where,
shows its steps and questions, and ends on a line saying what it did. Times are
in your time zone, and tables shorten descriptions to fit the terminal. A
failure is its message, then a hint when one names what to do.

Human output that goes to a file or another program is plain text: no colors,
nothing shortened, and the summary line last. Commands that change something
write nothing on stdout in human output.

## JSON

A command writes one line of JSON on stdout. On success:

```json
{"ok":true,"data":{...}}
```

On failure:

```json
{"ok":false,"error":{"code":"NOT_FOUND","message":"No model 'weights' in alice/demo.","hint":"List models with `tracel models list`.","exit_code":5}}
```

`hint` is null when there is none. With JSON output, stderr carries only errors
and the instructions a login asks you to follow.

`tracel experiments logs --follow --json` writes one line of JSON per event
instead: each log entry, with `"type":"log"` added, then
`{"type":"end","running":false}` when the experiment has finished.
`tracel jobs logs --json` writes each line of the job's log the same way
(`seq`, `stream`, `emitted_at`, `message`), and with `--follow` ends with
`{"type":"end","status":"<status>"}`. `tracel run --remote --follow --json`
starts with the queued job, with `"type":"queued"` added, then writes the job's
log events. An error still writes the failure line.

The data of commands that read is the Tracel Console's own response, with
`null` for a metric series or summary that doesn't exist. The other commands
return:

| Command | Data |
| --- | --- |
| `login`, `login --complete` | `username`, `environment` |
| `login --no-wait` | `status` (`"pending"`), `verification_uri_complete`, `user_code`, `expires_at` |
| `logout` | `logged_out` (false when you weren't logged in) |
| `auth status` | `credential` (`"api_key"` or `"login"`), `login_ends_at`, `user` (`username`, `email`, `namespace`), `environment`, `api_url` |
| `auth token` | `access_token` |
| `link` | `namespace`, `name`, `created`, `url` (null when the workspace was already linked) |
| `unlink` | `unlinked`, `namespace`, `name` |
| `projects get` | `namespace`, `name`, `description`, `created_by`, `visibility`, `source` (`"flag"`, `"env"` or `"tracel.toml"`) |
| `projects create` | `namespace`, `name`, `description`, `created_by`, `visibility`, `project_type` (`"mlops"` or `"metabolic"`), and for a Metabolic project its `cluster` (`name`, `url`) |
| `package` | `namespace`, `project`, `digest`, `version_id`, `mode`, `targets`, `uploaded` (false when the code version already existed) |
| `models push`, `models promote` | the new version |
| `models pull` | `model`, `version`, `directory`, `files` (each `rel_path`, `path`, `bytes`), `bytes` |
| `models aliases set` | the alias |
| `models aliases delete` | `model`, `alias`, `deleted` |
| `models collections create`, `models collections update` | the collection |
| `models collections delete` | `collection`, `deleted` |
| `models move` | `models` (each `model`, `from`, `to`, with null for no collection) |
| `experiments artifacts list` | each item an artifact: `id`, `created_at`, `name`, `kind`, `bucket_id`, `experiment`, `manifest` (`files`, each `rel_path`, `size_bytes`, `checksum`) |
| `experiments artifacts pull` | `experiment`, `artifact`, `directory`, `files`, `bytes` |
| `experiments compare` | `base`, `other`, `config` and `attributes` (each difference `path`, `base`, `other`), `metrics` (each `metric`, `group`, `base`, `other`, `delta`) |
| `jobs cancel`, `jobs wait` | the job, as read afterwards |
| `run --list` | `protocol`, `sdk_version`, `jobs` (each `name`, `description`, `input_schema`, `input_example`) |
| `run <job>` | `job`, `input`, `target` (`"console"` or `"offline"`), `exit_code` |
| `run --remote` | `job_num` (null when the Tracel Console doesn't return it), `job_id`, `group`, `digest`, `version_id`, `command`, `uploaded` |
| `run --remote --dry-run` | `namespace`, `project`, `group`, `mode`, `digest`, `command` |
| `metabolic status` | `cluster`, `url`, `attention` (each with its `kind`: `faulted`, `stalled`, `offline`, `upgrade_failed` or `lending_refused`, in that order, and the `node` it is about), `nodes` |
| `metabolic nodes get` | the node: `id`, `name`, `status`, `last_seen_at`, `facts`, `groups`, `upgrade`, `lending` |
| `metabolic programs get` | `program`, `instances` (each `node`, `node_status`, `serving`, `cards`, `phase`, `fault_code`, `fault_message`, `stalled_since`, `last_load`) |
| `metabolic keys list` | each item a key: `id`, `name`, `display_prefix`, `created_by`, `created_at`, `expires_at`, `revoked_at`, `status` (`active`, `expired` or `revoked`) |
| `metabolic keys create` | the key, as `keys list` shows it, with the cluster's `url`, `secret_file` when the secret went to a file, and `secret` with `--show-secret` |
| `metabolic keys revoke` | `id`, `name`, `revoked` |
| `metabolic nodes add` | `name`, `token_id`, `expires_at`, `secret_file` when the install script went to a file, and `secret`, the install script, with `--show-secret` |
| `metabolic nodes wait` | the node, as `nodes get` shows it |
| `metabolic nodes rename` | `id`, `name`, `previous_name` |
| `metabolic nodes upgrade` | `id`, `name`, `from` (the release it ran, when it had reported one), `to`, `done` (true with `--wait`, once the node runs the release) |
| `metabolic nodes revoke` | `id`, `name`, `revoked`, `unloaded` (the programs unloaded first), `grace_seconds` |
| `update`, in every form | `from`, `to`, `release_channel`, `updated` (false when nothing was replaced), `managed_by` (`tracel`, `cargo`, `homebrew`, `mise`, `nix` or `unknown`) |

Times are RFC 3339 in UTC. A release can add fields to any data, so read the
fields you need and ignore the others.

## Lists

Every list's data is `{"items": [...], "total": N}`: `items` holds the page
shown and `total` counts the whole list. A list that grows takes `--page`,
counting from 0, and `--limit`, 50 by default and at most 100: `projects list`,
`experiments list`, `experiments artifacts list`, `jobs list`, `models list`,
`models versions list`, `models collections list`, `datasets list` and
`datasets versions list`. The other lists come whole. A page past the end has
no items and still counts the list.

Each page is read when it is asked for, not from a snapshot: what is added or
removed between two pages shifts the ones after it, so an item can show on two
pages or on none.

`experiments metrics list` (`metric_types`, `groups`), `experiments logs` and
`run --list` keep their own fields.

## Exit codes

| Error code | Exit code |
| --- | --- |
| Success | 0 |
| `INTERNAL` | 1 |
| `USAGE` | 2 |
| `NOT_AUTHENTICATED` | 3 |
| `FORBIDDEN` | 4 |
| `NOT_FOUND` | 5 |
| `CONFLICT` | 6 |
| `CONFIRMATION_REQUIRED` | 7 |
| `LIMIT_REACHED` | 8 |
| `FAILED` | 9 |
| `TIMEOUT` | 10 |
| `UNAVAILABLE` | 11 |
| `UPDATE_REQUIRED` | 12 |
| `UNTRUSTED_RELEASE` | 13 |
| `INTERRUPTED` | 130 |

`run -- <args>` exits with the code of the program it runs.

Ctrl-C, SIGTERM or SIGHUP cancels an upload or a download, which fails with `INTERRUPTED`,
130 being the code a shell reports for a process Ctrl-C ended. The transfer stops when its
next bytes move, so a connection that has gone silent delays it. A second signal ends the
command at once, and can leave a download's temporary directory behind; `update` removes
the one it left on its next run. Elsewhere a signal ends the command at once.

## Questions

A command asks whether to go ahead only before it disrupts something that is
serving, spends compute, such as `run --remote`, or destroys something, such as
`models aliases delete`; `--yes` answers yes. Other commands ask only for a
value they need and weren't given, such as the project `link` links. A command
asks a question only when stdin and stderr are terminals, the output is human,
and `CI` isn't set. `--no-input` turns questions off. A command that needs an
answer it can't ask fails with `USAGE`, or `CONFIRMATION_REQUIRED` for a yes or
no, and a hint naming the flag that answers it. Declining what a command asks
to do ends it without changing anything, with exit code 0.

## The project

A command that works on a project uses the first of these:

1. `--project <namespace>/<name>`;
2. `TRACEL_NAMESPACE` and `TRACEL_PROJECT`, each of which can also override
   its half of `tracel.toml`;
3. `tracel.toml` at the root of the Cargo workspace, which `tracel link` writes.
   Its only keys are `namespace` and `project`.

With the flag or both variables, `projects get`, `experiments`, `jobs`, `models`,
`datasets` and `metabolic` work in any directory. `package` and `run` need the
Cargo workspace, and `link` and `unlink` change `tracel.toml` whatever selects
the project. `-C <dir>` runs a command as if it started in `<dir>`.

`tracel link <namespace>/<name>` links the workspace to a project the Tracel
Console has, and fails with `NOT_FOUND` when it has none by that name, unless
`--create` creates it, described by `--description`. Without a project, it asks
for one on a terminal and fails with `USAGE` elsewhere. A linked workspace stays
linked to its project, and linking another fails with `CONFLICT` unless
`--force` replaces the link. `tracel unlink` removes the link without asking,
since `link` puts it back.

## Secrets

A command that hands out a secret, such as `metabolic keys create` or `metabolic nodes add`, needs
somewhere to put it, and fails with `USAGE` before it creates anything when
it has none. `--secret-file <path>` writes it to a new file that only you can
read (mode 0600 on Unix) and fails with `CONFLICT` when the path exists, unless
`--force` replaces it, and with `USAGE` when the file can't be made there. The file
is made before the secret is, and removed again if the command stops before then. `--show-secret` prints it, after the command's own
output in human mode and as `secret` in JSON. Without `--show-secret`, the
secret appears nowhere else: the JSON carries the file's path, never the secret.

`metabolic nodes add` hands out an install script instead of a bare secret: a short shell
script that holds the node's enrollment token and runs the installer the Tracel Console
serves. Run it on the machine with `ssh <machine> sh < <file>`, or with
`tracel metabolic nodes add gpu-1 --show-secret --output human | ssh <machine> sh`: without
`--output human`, what goes down the pipe is JSON. The token works for 15 minutes and enrolls
one machine. The script installs the node program and then runs it in the foreground, so keep
that session open and follow the enrollment from another terminal with `metabolic nodes wait`.
The script fails when the installer can't be downloaded.

`metabolic nodes wait` and `metabolic nodes upgrade --wait` check the node every `--interval`
seconds (5 by default). They fail with `FAILED` when the node is revoked while they wait, or
its upgrade fails, and with `TIMEOUT` when `--timeout` seconds pass first. `nodes wait` also
stops after 15 minutes if the node never enrolls, because its token has expired by then. These
two and `jobs wait` try again when the Tracel Console can't be reached, and fail with
`UNAVAILABLE` after 12 tries in a row.

`metabolic nodes revoke` always asks first, and `metabolic nodes upgrade` asks when the node
serves anything. Both name the programs that will stop serving, including those that run on a
card the node lends to another. Without a terminal they fail with `CONFIRMATION_REQUIRED` and
the same sentences, unless `--yes` answers. Revoking cuts the replies in progress at once, so
`revoke` first unloads the programs and gives their replies `--grace <seconds>` (30 by default)
to finish. `--now` skips both. Another node is unloaded first only when everything it runs is
on the node's cards alone. Otherwise it keeps its programs, and the question says which of them
use those cards and will have their replies cut. A `revoke` that stops after unloading leaves the node enrolled with nothing on it, and
running it again revokes at once.

A key created with `metabolic keys create` lasts 90 days. `--expires <days>`
chooses another length and `--no-expiry` lets it last until it is revoked.
Only a login can create a key: an API key or a job token fails with
`FORBIDDEN`.

## Credentials

Commands use `TRACEL_API_KEY` when it is set, and your login otherwise.
An API key reaches only the projects of the namespace it was created in: used
on another namespace's project, a command fails with `FORBIDDEN` and a message
naming both namespaces.
`tracel auth token` always prints the login's access token, renewed when it
has expired.

`tracel login --no-wait` saves a pending login and exits, and a new one
replaces it. The pending login is kept in a file only you can read, beside the
login itself, and its device code is never printed. `tracel login --complete`
waits for the approval until the code expires, or for `--timeout <seconds>`.
After a timeout, which exits with `TIMEOUT`, the pending login is kept for the
next `--complete`; a denied or expired login has to start again.

## Packaging

`tracel package` uploads a code version, named by a digest of the workspace's
source: the SHA-256 of `path:sha256` lines sorted by path, one per file a source
package holds. Binary packages use the same digest and upload only the
binaries, so every package of the same source, in either mode and for any
target, belongs to one code version. Only the files the code version doesn't
have yet are uploaded, such as the binary for a new target, and `uploaded` is
false when it already had them all.

- `--mode binary` builds a release binary for each `--target <triple>`, the
  host when there is none and no question can be asked. `--bin <name>` builds
  only that binary; without it, every binary is built, and you choose one when
  there are several. On Linux, building for another architecture needs its
  linker, and building for another OS needs `cargo-zigbuild` or, for Windows,
  `cargo-xwin`.
- `--mode source` uploads the workspace's files, to be built where the code
  runs. It leaves out what `.gitignore`, `.ignore`, `.git/info/exclude` and
  git's global excludes file match, with or without a git repository, and
  always `.git` and `target`. Hidden files are packaged only in a git
  repository. Packaging no file fails with `USAGE`.
- `--install-targets` installs missing Rust targets with rustup; without it, a
  missing target fails with `USAGE`.

## Downloads

`models pull` downloads into `./<model>-v<version>`, and `experiments artifacts
pull` into `./<artifact>` when the artifact's name is a plain file name; `-d,
--directory <dir>` chooses another directory. Every path and existing file is
checked before anything downloads, and `--force` overwrites existing files.
The files download into a temporary directory beside it, a large file in
several ranges at once, and each file's size and SHA-256 checksum are checked
before any of them moves in, so a failed or cancelled download leaves the
directory unchanged and removes the temporary one.

`models push` and the code versions `package` uploads send up to eight parts or
files at once. A transfer on a terminal shows the bytes moved, the rate and the
time left.

## Models

- A version is `latest`, a number such as `7` or `v7`, or an alias.
- `models push --create` and `models promote --create` create a missing model;
  without the flag, a missing model fails with `USAGE`.
  `--description` sets a created model's description and needs `--create`.
  `--metadata` is a JSON object.
- `models get <model>` shows a model, and `models versions get <model> <version>`
  one of its versions, with its files and metadata.
- `models promote --artifact` finds the artifact by id, then by a name only
  one artifact of the experiment has.
- `models push --collection <slug>` and `models promote --collection <slug>`
  file the model into that collection before uploading or promoting, moving it
  out of the one it was in. A missing collection fails before anything is
  created or uploaded.
- `models aliases set --expect <version>` moves the alias only if it points at
  that version.
- `models aliases delete <model> <alias>` asks first; `--yes` skips the
  question.

## Collections

- A collection is a folder of a project's models. A model is in at most one,
  so a model's collection is set from the model: `models move`, or
  `--collection` on `models push` and `models promote`.
- Commands name a collection by its slug, which the Tracel Console derives
  from its name: `Qwen3.8 27B` gives `qwen3.8-27b`. `models collections
  create` prints it, and a rename changes it.
- `models collections list` takes `--search`.
- `models collections update <slug>` takes `--name`, `--description` or
  `--no-description`, and keeps what isn't given.
- `models collections delete <slug>` asks first; `--yes` skips the question.
  Its models stay in the project, outside any collection.
- `models list --collection <slug>` lists the collection's models, in the same
  columns and fields as `models list`.
- `models move <model>... <slug>` moves each model into the collection, out of
  the one it was in. `models move <model>... --out` takes each model out of its
  collection, so every name is a model. The collection and every model are
  checked before any model moves, so a name the Tracel Console doesn't have
  moves nothing. A model already where it is stays, and the output says so for
  each.

## Experiments

- `experiments list` takes `--sort field`, `field,asc` or `field,desc`, which
  can repeat.
- `experiments metrics list <number>` lists the metrics, and
  `experiments metrics get <number> <name>` shows one's series, or its summary
  with `--summary`.
- `experiments logs <number>` reads one page of entries, 100 by default, and
  shows them oldest first. `--after <seq>` reads from a sequence number and
  can't be combined with `--from`, `--to` or `--offset`. `--follow` reads from
  there until the experiment finishes.
- `experiments compare <base> <other>` lists where the two experiments' config
  and attributes differ, at dotted paths with array indices such as
  `optimizer.betas[1]`; a key that is empty or holds `.`, `[` or `]` is written
  `["key"]`. A difference leaves out the side where the path doesn't exist.
  It then pairs each metric's summary value by group, for each `--metric`, or
  else every metric either experiment has, with `delta` being `other - base`.
  The Tracel Console doesn't say whether lower or higher is better, so neither
  does `compare`.

## Jobs

- A job's status is `new`, `running`, `pending_cancellation`, `completed`,
  `failed` or `cancelled`.
- `jobs logs <number>` shows the job's whole log, as `kubectl logs` does, and
  `--tail <n>` only its last `n` lines. `--follow` starts with the last 10
  lines, or `--tail` of them, as `tail -f` does, then shows each new line until
  the job has finished.
- `jobs cancel <number>` cancels a new or running job, after asking;
  `--yes` skips the question. A running job stays `pending_cancellation` until
  its compute provider stops it.
- `jobs wait <number>` checks the job every `--interval` seconds until it
  finishes. It fails with `FAILED` when the job fails or is cancelled, and
  with `TIMEOUT` when `--timeout` seconds pass first.

## Running jobs

- Jobs come from the binary of a workspace package that depends on the
  `tracel` crate and runs them with `tracel::runtime::Jobs`. `--bin <name>`
  picks one when there are several, unless the package's `default-run` names
  it.
- The binary is built with
  `cargo build --release --package <package> --bin <binary>`, the build
  `--remote --mode binary` uploads for this machine, and cargo's output shows
  only when the build fails. To list its jobs, it runs with
  `TRACEL_DESCRIBE=<path>` and has 10 seconds to write their definitions
  there. They're cached in `target/tracel/jobs.json` until the binary
  changes.
- `run <job>` starts from the job's example input, or from the input of the
  experiment `--like <number|latest>` names. Each `-c <file>` is merged onto it
  as a JSON merge patch (RFC 7386), then the job's flags set their fields, then
  each `--set <path>=<value>` sets one value at a dotted path with array
  indices, such as `layers[0].size`. A value that isn't JSON is a string. An
  input that doesn't match the job's schema fails with `USAGE`.
- A job whose input has a JSON schema has flags, one per field, typed by the
  schema. A nested field's flag joins the keys with dots and writes `_` as
  `-`, as in `--optimizer.weight-decay`. A boolean flag without a value is
  `true`, and an array, a map or an optional object takes JSON. A field whose
  flag has the name of one of `run`'s own, such as `offline`, is set with
  `--set`.
- The job runs as `<binary> <job> <input>`, with stdin closed. With JSON
  output, its stdout goes to stderr.
- The run is recorded on the Tracel Console when a project is linked and a
  credential is available, and on this machine otherwise or with `--offline`.
  The program gets `TRACEL_TARGET` (`console` or `offline`), `TRACEL_ENV`, and
  `TRACEL_NAMESPACE` and `TRACEL_PROJECT` when a project is linked.
- The program's exit code says how the job ended: 0 is completed, 2 is a job
  or input the program rejected, which fails with `USAGE`, and any other code
  or a signal is a failure, which fails with `FAILED`.
- Ctrl-C, SIGTERM or SIGHUP kills the job and the processes it started, and
  fails with `FAILED`.
- Without a job, `run -- <args>` is `cargo run --release -- <args>`.

## Remote runs

- `run <job> --remote <group>` packages the workspace with the flags of
  `package`, then queues the code version as a job on the compute provider
  group, with the resolved input. Without a job, the job command is the
  arguments after `--`. They reach the program unchanged: the job command
  single-quotes each argument that is empty, starts with `#`, or contains a
  space, tab, newline, quote or backslash.
- The command asks before uploading anything, naming the group and the code
  version, and `--yes` skips the question. Without a terminal it needs `--yes`,
  and fails with `CONFIRMATION_REQUIRED` before packaging.
- In human output, the command ends on the commands that follow the job's
  logs and wait for it.
- `--dry-run` packages and shows the job without logging in, uploading or
  queuing.
- `--follow` shows every line the job writes, then exits as `jobs wait` does.
  Without a job number from the Tracel Console, it fails after queuing, and the
  job stays queued.

## Updating

`tracel update` replaces the executable with the newest release of its channel.
It only replaces a `tracel` that the install script installed, which leaves a
`.tracel-install.json` receipt beside it with the Console it came from, its
release channel and whether it is pinned. A `tracel` that cargo, Homebrew, mise
or Nix installed fails with `USAGE` and a hint naming the command that updates
it, or the install command. `managed_by` says who installed it.

- `--dry-run`, also spelled `--check`, only says whether a newer release is
  available, for any installation, from the stable channel when there is no
  receipt.
- `--channel <channel>` switches to that channel and remembers it.
- `--version <version>` installs exactly that version, which may be older, and
  pins it. A plain `tracel update` or `--channel` ends the pin and never goes
  back to an older release, so a channel that is behind leaves the installed
  version as it is.
- `--rollback` swaps back to the executable the last update kept as
  `tracel.previous`, without the network, and pins it. Rolling back again goes
  forward. Without another version to go back to, it fails with `NOT_FOUND`.

An update changes nothing until the new executable has run. It takes a lock
and checks that the folder is writable, asks the Console for the release and
checks that its signature names this product, version and platform, downloads
the archive beside the executable and checks its SHA-256 and its signature
against the keys built into `tracel`, then runs the new executable with
`--version` before swapping it in. A failure, including one to write the
receipt, leaves the installed `tracel` and its previous version as they were: a
folder you can't write fails with `FORBIDDEN` and a hint to use sudo or install
in your home folder, another update running with `CONFLICT`, an offline or
unreachable Console with `UNAVAILABLE`, and an archive whose SHA-256 or
signature is not the announced one with `UNTRUSTED_RELEASE`. The new executable
and receipt keep the mode of the ones they replace and, after an update with
sudo, their owner. A swap that was killed is finished or dropped by the next
`update`.

On Windows the running executable is renamed before the new one takes its
place, so for that instant there is no `tracel.exe`. A renamed executable that
is still running stays beside it until a later `update` removes it.
