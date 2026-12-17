mod difference;
mod markdown;

use std::fs;

use clap::CommandFactory;

use self::difference::Difference;
use self::markdown::Reference;
use super::tree;
use crate::cli::CliArgs;
use crate::command::Argument;

/// The page that lists the commands, which sits beside the other docs.
const PAGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/commands.md");

/// The page, as the commands declare it.
fn written() -> String {
    let global = CliArgs::command()
        .get_arguments()
        .filter(|argument| argument.is_global_set() && !argument.is_hide_set())
        .map(Argument::from)
        .collect();
    Reference {
        commands: tree().listed().collect(),
        global,
    }
    .to_markdown()
}

/// The page, as it is kept in the repository, whatever the line endings of its checkout.
fn kept() -> String {
    fs::read_to_string(PAGE)
        .unwrap_or_default()
        .replace("\r\n", "\n")
}

#[test]
fn given_the_commands_when_writing_their_reference_then_docs_commands_md_holds_it() {
    let written = written();
    let difference = Difference::between(&kept(), &written);

    match std::env::var_os("UPDATE_DOCS") {
        Some(_) => fs::write(PAGE, &written).unwrap(),
        None => assert!(
            difference.is_none(),
            "docs/commands.md is out of date: {}\nRun `UPDATE_DOCS=1 cargo test -p tracel-cli docs_commands_md` to write it.",
            difference
                .map(|difference| difference.to_string())
                .unwrap_or_default(),
        ),
    }
}
