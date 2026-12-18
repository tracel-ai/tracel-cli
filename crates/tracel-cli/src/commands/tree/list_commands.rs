use std::io;

use clap::Args;

use super::tree;
use crate::command::{Command, Declaration, Effect, Local};
use crate::context::CliContext;
use crate::ui::{Human, Listed, Render, Table};

/// List the commands, with their arguments and what they return
#[derive(Args, Debug)]
pub struct ListCommands;

impl Command for ListCommands {
    const NAME: &'static str = "commands";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str = "The commands, in `items` with their `total`, each with its `path`, `summary`, `details`, `effect`, `scope`, `arguments` and `returns`. `details` is null for a command with none.";
    type Scope = Local;
    type Output = Listed<Declaration>;

    fn run(self, _: Local, _: &CliContext) -> anyhow::Result<Self::Output> {
        Ok(tree().listed().collect::<Vec<_>>().into())
    }
}

impl Render for Listed<Declaration> {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new(["COMMAND", "EFFECT", "SUMMARY"])
            .shrink("SUMMARY")
            .rows(self.items.iter().map(|declaration| {
                [
                    declaration.path.clone(),
                    declaration.effect.to_string(),
                    declaration.summary.clone(),
                ]
            }))
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(self.tally(["command", "commands"], "No commands."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::{Greet, Sing, Tree};
    use crate::test_support::{context, plain};

    fn declared() -> Listed<Declaration> {
        let tree = Tree::default().command::<Greet>().command::<Sing>();
        tree.declarations().collect::<Vec<_>>().into()
    }

    #[test]
    fn given_the_tree_when_listing_the_commands_then_each_comes_once_with_the_words_that_run_it() {
        let listed = ListCommands.run(Local, &context(&[])).unwrap();

        let count = |path: &str| listed.items.iter().filter(|item| item.path == path).count();
        assert_eq!(count("commands"), 1);
        assert_eq!(count("models aliases delete"), 1);
    }

    #[test]
    fn given_the_tree_when_listing_the_commands_then_the_total_counts_every_one() {
        let listed = ListCommands.run(Local, &context(&[])).unwrap();

        assert_eq!(listed.total, listed.items.len() as u64);
    }

    #[test]
    fn given_commands_when_showing_them_then_each_row_has_its_path_effect_and_summary() {
        let text = plain(&declared());

        let row_of = |path: &str| text.lines().find(|line| line.starts_with(path)).unwrap();
        assert!(text.lines().next().unwrap().contains("EFFECT"), "{text}");
        assert!(row_of("sing").contains("read"), "{text}");
        assert!(row_of("sing").contains("Sing a song"), "{text}");
    }

    #[test]
    fn given_commands_when_summing_them_up_then_the_summary_counts_them() {
        assert_eq!(declared().summary().unwrap(), "2 commands.");
    }
}
