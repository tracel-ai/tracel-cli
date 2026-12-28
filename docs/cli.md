# Tracel CLI reference

This page states the rules the commands share. [commands.md](commands.md) lists
every command with its details and arguments, and `tracel <command> --help`
shows one command's help.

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

A command that streams, such as one that follows a log, writes one line of JSON
per event instead, with no `ok` or `data` around it. The command's details
say what an event holds. An error still writes the failure line.

For most of the commands that read, `data` is the Tracel Console's own
response.

Times are RFC 3339 in UTC, except the `time_ms` of a metric point and the
`last_time_ms` of a bucket, which are Unix milliseconds. A metric value that is not
finite is the string `"nan"`, `"+inf"` or `"-inf"`, since JSON has no number for it. A
release can add fields to any data, so read the fields you need and ignore the others.

## Finding commands

`tracel commands` lists every command with its effect and a summary. With
`--json` it also gives each command's scope and arguments. It is an index:
`tracel <command> --help` says how one command behaves, in the paragraphs after
its summary, which `-h` leaves out. [commands.md](commands.md) holds the same,
written from the code, with each command's details and what each effect and
scope means.

## Lists

Every list's data is `{"items": [...], "total": N}`: `items` holds the page
shown and `total` counts the whole list. A list that grows takes `--page`,
counting from 0, and `--limit`, 50 by default and at most 100, or 50 for
`metabolic benches list`. The other lists come whole. A page past the end has
no items and still counts the list.

Each page is read when it is asked for, not from a snapshot: what is added or
removed between two pages shifts the ones after it, so an item can show on two
pages or on none.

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

A question about a Metabolic node names the programs that will stop serving,
including those that run on a card the node lends to another, and so does the
failure a command ends on when no one can answer it.

## The project

A command that works on a project uses the first of these:

1. `--project <namespace>/<name>`;
2. `TRACEL_NAMESPACE` and `TRACEL_PROJECT`, each of which can also override
   its half of `tracel.toml`;
3. `tracel.toml` at the root of the Cargo workspace, which `tracel link` writes.
   Its only keys are `namespace` and `project`.

With the flag or both variables, `projects get`, `experiments`, `jobs`, `models`,
`datasets` and `metabolic` work in any directory. `link` and `unlink` change
`tracel.toml` whatever selects the project. `-C <dir>` runs a command as if it
started in `<dir>`.

## Credentials

Commands use `TRACEL_API_KEY` when it is set, and your login otherwise.
An API key reaches only the projects of the namespace it was created in: used
on another namespace's project, a command fails with `FORBIDDEN` and a message
naming both namespaces.

## Secrets

A command that hands out a secret, such as `metabolic keys create`, needs
somewhere to put it, and fails with `USAGE` before it creates anything when
it has none. `--secret-file <path>` writes it to a new file that only you can
read (mode 0600 on Unix) and fails with `CONFLICT` when the path exists, unless
`--force` replaces it, and with `USAGE` when the file can't be made there. The file
is made before the secret is, and removed again if the command stops before then. `--show-secret` prints it, after the command's own
output in human mode and as `secret` in JSON. Without `--show-secret`, the
secret appears nowhere else: the JSON carries the file's path, never the secret.

`metabolic nodes add` shows its secret on your terminal, and needs `--show-secret`
only without one.

## Downloads

`models pull` and `experiments artifacts pull` download into the directory
`-d, --directory <dir>` names, or into one of their own. Every path and existing
file is checked before anything downloads, and `--force` overwrites existing
files. The files download into a temporary directory beside it, a large file in
several ranges at once, and each file's size and SHA-256 checksum are checked
before any of them moves in, so a failed or cancelled download leaves the
directory unchanged and removes the temporary one.

## Uploads

`models push` and the code versions `package` uploads send up to eight parts or
files at once. A transfer on a terminal shows the bytes moved, the rate and the
time left.

## Waiting

`jobs wait`, `metabolic nodes wait`, `metabolic nodes upgrade --wait`,
`metabolic benches wait` and `metabolic benches create --wait` check what they
wait for every `--interval` seconds, 5 by default. Without `--timeout` they
wait as long as it takes, and with it they fail with `TIMEOUT` when that many
seconds pass first. They fail with `FAILED` when what they wait for can't
happen, and each command's own help says when that is. They try again when the
Tracel Console can't be reached, and fail with `UNAVAILABLE` after 12 checks
in a row that couldn't read it.
