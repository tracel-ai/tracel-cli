//! The page that lists every command, written from what the commands declare.

use std::collections::{BTreeSet, HashMap};

use super::details;
use crate::command::{Argument, Declaration, Effect, ScopeKind, Tree};

/// The commands, and the flags every one of them takes, as `docs/commands.md` lists them.
pub struct Reference {
    commands: Vec<Declaration>,
    /// What each command's long help says after its summary, by the words that run it.
    details: HashMap<String, String>,
    global: Vec<Argument>,
}

impl Reference {
    /// The reference to the commands of `tree` that its help lists, and to the flags `global`
    /// that every one of them takes.
    pub fn of(tree: &Tree, global: Vec<Argument>) -> Self {
        Self {
            commands: tree.listed().collect(),
            details: details::of(&tree.clap()),
            global,
        }
    }

    /// The page in Markdown, which ends with one newline.
    pub fn to_markdown(&self) -> String {
        let sections = [
            introduction(),
            flags(&self.global),
            effects(&self.commands),
            scopes(&self.commands),
            index(&self.commands),
        ];
        let page = sections
            .into_iter()
            .chain(
                self.commands
                    .iter()
                    .map(|command| section(command, self.details.get(&command.path))),
            )
            .collect::<Vec<_>>()
            .join("\n\n");
        format!("{page}\n")
    }
}

fn introduction() -> String {
    "# Tracel commands\n\n\
     This file is generated from the commands themselves, so don't edit it. To write it \
     again, run `UPDATE_DOCS=1 cargo test -p tracel-cli docs_commands_md`.\n\n\
     Each command's details, effect, scope and arguments are here. `tracel commands --json` \
     lists the effect, scope and arguments as data, and `tracel <command> --help` shows one \
     command's details. The rules the commands share, such as the shape of the JSON and the exit \
     codes, are in [cli.md](cli.md)."
        .to_string()
}

fn flags(global: &[Argument]) -> String {
    format!(
        "## Flags every command takes\n\nEvery command takes these, and `--help`.\n\n{}",
        arguments_table(global)
    )
}

fn effects(commands: &[Declaration]) -> String {
    let used: BTreeSet<_> = commands.iter().map(|command| command.effect).collect();
    let rows = used
        .into_iter()
        .map(|effect| format!("| `{effect}` | {} |", effect_meaning(effect)));
    format!("## Effects\n\n{}", table(["Effect", "What it does"], rows))
}

fn scopes(commands: &[Declaration]) -> String {
    let used: BTreeSet<_> = commands.iter().map(|command| command.scope).collect();
    let rows = used
        .into_iter()
        .map(|scope| format!("| `{scope}` | {} |", scope_meaning(scope)));
    format!("## Scopes\n\n{}", table(["Scope", "Where it works"], rows))
}

fn effect_meaning(effect: Effect) -> &'static str {
    match effect {
        Effect::Read => "Changes nothing.",
        Effect::Write => "Creates or changes something on the Tracel Console or on this machine.",
        Effect::Spend => "Spends compute you pay for, such as queuing a job, and asks first.",
        Effect::Disrupt => {
            "Interrupts something that is serving and brings it back, asking first when something is."
        }
        Effect::Destroy => "Deletes something or stops it for good, and asks first.",
    }
}

fn scope_meaning(scope: ScopeKind) -> &'static str {
    match scope {
        ScopeKind::Local => "Works on this machine: the folder it runs in and what it keeps there.",
        ScopeKind::Account => "Works on your login, whatever the project.",
        ScopeKind::Project => {
            "Works on the project that `--project`, the environment or `tracel.toml` names, and fails when none does."
        }
        ScopeKind::ProjectSelection => {
            "Works with the project that `--project`, the environment or `tracel.toml` names when there is one, and looks for one only when it needs it."
        }
    }
}

fn index(commands: &[Declaration]) -> String {
    let rows = commands.iter().map(|command| {
        format!(
            "| [`{path}`](#{anchor}) | `{effect}` | {summary} |",
            path = command.path,
            anchor = command.path.replace(' ', "-"),
            effect = command.effect,
            summary = cell(&command.summary),
        )
    });
    format!(
        "## All commands\n\n{}",
        table(["Command", "Effect", "Summary"], rows)
    )
}

fn section(command: &Declaration, details: Option<&String>) -> String {
    let details = details
        .map(|details| format!("{details}\n\n"))
        .unwrap_or_default();
    format!(
        "## {path}\n\n{summary}\n\n{details}Effect `{effect}`. Scope `{scope}`.\n\n{arguments}",
        path = command.path,
        summary = command.summary,
        effect = command.effect,
        scope = command.scope,
        arguments = arguments_table(&command.arguments),
    )
}

fn arguments_table(arguments: &[Argument]) -> String {
    let rows = arguments.iter().map(|argument| {
        format!(
            "| `{label}` | {required} | {default} | {values} | {help} |",
            label = cell(&label(argument)),
            required = if argument.required { "yes" } else { "" },
            default = argument
                .default
                .as_deref()
                .map(|default| format!("`{default}`"))
                .unwrap_or_default(),
            values = argument
                .possible_values
                .iter()
                .map(|value| format!("`{value}`"))
                .collect::<Vec<_>>()
                .join(", "),
            help = cell(argument.help.as_deref().unwrap_or_default()),
        )
    });
    match arguments {
        [] => "No arguments.".to_string(),
        _ => table(["Argument", "Required", "Default", "Values", "Help"], rows),
    }
}

/// How the command line spells `argument`, with the name its help gives a value.
fn label(argument: &Argument) -> String {
    let name = argument.value_name.as_deref().unwrap_or(&argument.name);
    let value = argument
        .value_name
        .as_deref()
        .map(|name| format!(" <{name}>"))
        .unwrap_or_default();
    match (argument.short, argument.long.as_deref()) {
        (Some(short), Some(long)) => format!("-{short}, --{long}{value}"),
        (None, Some(long)) => format!("--{long}{value}"),
        (Some(short), None) => format!("-{short}{value}"),
        (None, None) => format!("<{name}>"),
    }
}

fn table<const COLUMNS: usize>(
    head: [&str; COLUMNS],
    rows: impl Iterator<Item = String>,
) -> String {
    let head = format!("| {} |", head.join(" | "));
    let rule = format!("|{}", " --- |".repeat(COLUMNS));
    [head, rule]
        .into_iter()
        .chain(rows)
        .collect::<Vec<_>>()
        .join("\n")
}

/// `text` as one cell of a table.
fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::command::{Greet, Group, Perform, Sing, Tree};

    fn performing() -> Tree {
        Tree::default()
            .command::<Greet>()
            .command::<Perform>()
            .group(Group::new("choir", "Sing together").command::<Sing>())
    }

    fn markdown(global: Vec<Argument>) -> String {
        Reference::of(&performing(), global).to_markdown()
    }

    /// The part of `text` that `## <heading>` opens, up to the next `##`.
    fn section<'a>(text: &'a str, heading: &str) -> &'a str {
        let opening = format!("## {heading}\n");
        let from = text.find(&opening).unwrap();
        let rest = &text[from..];
        rest[opening.len()..]
            .find("\n## ")
            .map_or(rest, |end| &rest[..opening.len() + end])
    }

    #[test]
    fn given_commands_when_writing_the_reference_then_each_has_a_section_after_the_shared_ones_in_the_order_listed()
     {
        let text = markdown(Vec::new());

        let headings: Vec<&str> = text
            .lines()
            .filter_map(|line| line.strip_prefix("## "))
            .collect();

        assert_eq!(
            headings,
            [
                "Flags every command takes",
                "Effects",
                "Scopes",
                "All commands",
                "greet",
                "perform",
                "choir sing",
            ]
        );
    }

    #[test]
    fn given_a_command_in_a_group_when_writing_the_index_then_its_row_links_to_its_section() {
        let text = markdown(Vec::new());

        let index = section(&text, "All commands");

        assert!(
            index.contains("| [`choir sing`](#choir-sing) | `read` | Sing a song |"),
            "{index}"
        );
    }

    #[test]
    fn given_commands_that_share_an_effect_when_writing_the_reference_then_each_effect_used_comes_once_in_order()
     {
        let text = markdown(Vec::new());

        let effects = section(&text, "Effects");

        let rows: Vec<&str> = effects
            .lines()
            .filter(|line| line.starts_with("| `"))
            .collect();
        assert_eq!(rows.len(), 2, "{effects}");
        assert!(rows[0].starts_with("| `read` |"), "{effects}");
        assert!(rows[1].starts_with("| `spend` |"), "{effects}");
    }

    #[test]
    fn given_commands_that_work_in_one_scope_when_writing_the_reference_then_that_scope_comes_once()
    {
        let text = markdown(Vec::new());

        let scopes = section(&text, "Scopes");

        let rows: Vec<&str> = scopes
            .lines()
            .filter(|line| line.starts_with("| `"))
            .collect();
        assert_eq!(rows.len(), 1, "{scopes}");
        assert!(rows[0].starts_with("| `project` |"), "{scopes}");
    }

    #[rstest]
    #[case::a_required_positional("| `<PIECE>` | yes |  |  | The piece to perform |")]
    #[case::a_short_and_long_flag_with_a_default(
        "| `-v, --volume <LEVEL>` |  | `5` |  | How loud to play, from 1 to 10 |"
    )]
    #[case::a_required_option_with_values(
        "| `--tempo <TEMPO>` | yes |  | `slow`, `fast` | How fast to play |"
    )]
    #[case::a_flag_without_a_value("| `--bow` |  |  |  | Play with a bow |")]
    fn given_a_command_with_arguments_when_writing_its_section_then_its_table_has_a_row_for_each(
        #[case] row: &str,
    ) {
        let text = markdown(Vec::new());

        let perform = section(&text, "perform");

        assert!(perform.lines().any(|line| line == row), "{perform}");
    }

    #[test]
    fn given_a_command_with_details_when_writing_its_section_then_they_follow_its_summary() {
        let text = markdown(Vec::new());

        let perform = section(&text, "perform");

        assert!(
            perform.starts_with(
                "## perform\n\nPerform a piece\n\nThe piece is played to its end, then applauded.\n\n\
                 A piece that isn't in the repertoire fails with `NOT_FOUND`.\n\nEffect `spend`."
            ),
            "{perform}"
        );
    }

    #[test]
    fn given_a_command_without_details_when_writing_its_section_then_its_summary_comes_before_its_effect()
     {
        let text = markdown(Vec::new());

        let greet = section(&text, "greet");

        assert!(
            greet.starts_with("## greet\n\nGreet\n\nEffect `read`."),
            "{greet}"
        );
    }

    #[test]
    fn given_a_command_without_arguments_when_writing_its_section_then_it_says_so() {
        let text = markdown(Vec::new());

        let greet = section(&text, "greet");

        assert!(greet.trim_end().ends_with("\n\nNo arguments."), "{greet}");
    }

    #[test]
    fn given_flags_every_command_takes_when_writing_the_reference_then_they_open_the_page_as_a_table()
     {
        let json = Argument::from(
            &clap::Arg::new("json")
                .long("json")
                .action(clap::ArgAction::SetTrue)
                .help("Write JSON"),
        );

        let text = markdown(vec![json]);

        let flags = section(&text, "Flags every command takes");
        assert!(
            flags.contains("| `--json` |  |  |  | Write JSON |"),
            "{flags}"
        );
    }

    #[test]
    fn given_a_value_name_with_a_bar_when_writing_the_flags_then_the_bar_does_not_break_the_table()
    {
        let like = Argument::from(&clap::Arg::new("like").long("like").value_name("NUM|latest"));

        let text = markdown(vec![like]);

        let flags = section(&text, "Flags every command takes");
        assert!(flags.contains("| `--like <NUM\\|latest>` |"), "{flags}");
    }

    #[test]
    fn given_the_commands_when_writing_the_reference_then_the_page_ends_with_one_newline() {
        let text = markdown(Vec::new());

        assert!(text.ends_with('\n') && !text.ends_with("\n\n"));
    }

    #[test]
    fn given_text_with_a_bar_and_a_line_break_when_putting_it_in_a_cell_then_neither_breaks_the_table()
     {
        assert_eq!(cell("a | b\nc"), "a \\| b c");
    }
}
