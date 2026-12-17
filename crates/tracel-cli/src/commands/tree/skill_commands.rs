//! What the skill for AI agents says about the commands is true of the tree.

use clap::CommandFactory;

use super::tree;
use crate::cli::CliArgs;
use crate::command::{Declaration, Effect};
use crate::commands::agent::SKILL;

/// The commands the skill writes, each starting at `tracel`: a line of a code block, or a
/// code span in a sentence.
fn written_commands(skill: &str) -> Vec<&str> {
    skill
        .lines()
        .flat_map(|line| match line.starts_with("tracel ") {
            true => vec![line],
            false => line
                .split('`')
                .skip(1)
                .step_by(2)
                .filter(|span| span.starts_with("tracel "))
                .collect(),
        })
        .collect()
}

/// The command of the tree that `written` runs, with the words that name it.
fn named_command<'a>(commands: &'a [Declaration], written: &str) -> Option<&'a Declaration> {
    let words: Vec<&str> = written
        .split_whitespace()
        .skip(1)
        .take_while(|word| !word.starts_with(['-', '<']))
        .collect();
    (1..=words.len()).rev().find_map(|count| {
        let path = words[..count].join(" ");
        commands.iter().find(|command| command.path == path)
    })
}

/// The flags of `written` that its command doesn't take, and `tracel` doesn't take anywhere.
fn unknown_flags(written: &str, command: &Declaration, global: &[String]) -> Vec<String> {
    written
        .split_whitespace()
        .filter_map(|word| word.strip_prefix("--"))
        .map(|flag| flag.split('=').next().unwrap_or(flag))
        .filter(|flag| !global.iter().any(|name| name == flag))
        .filter(|flag| {
            !command
                .arguments
                .iter()
                .any(|argument| argument.long.as_deref() == Some(flag))
        })
        .map(|flag| format!("{written}: no --{flag}"))
        .collect()
}

#[test]
fn given_the_skill_when_reading_the_commands_it_writes_then_each_is_a_command_with_those_flags() {
    let commands: Vec<Declaration> = tree().declarations().collect();
    let global: Vec<String> = CliArgs::command()
        .get_arguments()
        .filter(|argument| argument.is_global_set())
        .filter_map(|argument| argument.get_long().map(str::to_string))
        .collect();

    let wrong: Vec<String> = written_commands(SKILL)
        .into_iter()
        .filter(|written| !written.starts_with("tracel <"))
        .flat_map(|written| match named_command(&commands, written) {
            Some(command) => unknown_flags(written, command, &global),
            None => vec![format!("{written}: no such command")],
        })
        .collect();

    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn given_the_skill_when_reading_its_rules_then_it_names_every_command_that_asks_first() {
    let unnamed: Vec<String> = tree()
        .declarations()
        .filter(|command| {
            matches!(
                command.effect,
                Effect::Spend | Effect::Disrupt | Effect::Destroy
            )
        })
        .map(|command| command.path)
        .filter(|path| !SKILL.contains(&format!("`{path}")))
        .collect();

    assert!(unnamed.is_empty(), "{unnamed:?}");
}
