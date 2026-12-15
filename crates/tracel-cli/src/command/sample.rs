//! Commands for the tests of the tree and its groups.

use clap::Args;

use super::scope::Scope;
use super::{Command, CommandLine, Effect, Project, ScopeFlags};
use crate::context::CliContext;
use crate::ui::{Layout, Outcome};

/// Greet
#[derive(Args, Debug)]
pub struct Greet;

impl Command for Greet {
    const NAME: &'static str = "greet";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = Outcome;

    fn layout(&self) -> Layout {
        Layout::flow("Greet")
    }

    fn run(self, _: Project, _: &CliContext) -> anyhow::Result<Outcome> {
        Ok(Outcome::streamed())
    }
}

/// Sing a song
#[derive(Args, Debug)]
pub struct Sing {
    /// The song
    pub song: String,
}

impl Command for Sing {
    const NAME: &'static str = "sing";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = Outcome;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Sing {}", self.song))
    }

    fn run(self, _: Project, _: &CliContext) -> anyhow::Result<Outcome> {
        Ok(Outcome::streamed())
    }
}

/// Hum along
#[derive(Args, Debug)]
pub struct Hum;

impl Command for Hum {
    const NAME: &'static str = "hum";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = Outcome;

    fn layout(&self) -> Layout {
        Layout::flow("Hum")
    }

    fn run(self, _: Project, _: &CliContext) -> anyhow::Result<Outcome> {
        Ok(Outcome::streamed())
    }
}

/// The flags of a choir.
#[derive(Args, Debug)]
pub struct Section {
    /// The part of the choir to sing with, yours when it isn't said
    #[arg(long, value_name = "NAME")]
    pub section: Option<String>,
}

/// A part of a choir: the one `--section` names, or the user's own, which a command can
/// only settle once it knows who the user is.
pub enum Choir {
    Named(String),
    Own,
}

impl Scope for Choir {
    type Flags = Section;

    fn resolve(_: &ScopeFlags<'_>, own: Section) -> anyhow::Result<Self> {
        Ok(own.section.map_or(Self::Own, Self::Named))
    }

    fn project(&self) -> Option<String> {
        match self {
            Self::Named(name) => Some(name.clone()),
            Self::Own => None,
        }
    }
}

/// Rehearse with a part of the choir
#[derive(Args, Debug)]
pub struct Rehearse;

impl Command for Rehearse {
    const NAME: &'static str = "rehearse";
    const EFFECT: Effect = Effect::Read;
    type Scope = Choir;
    type Output = Outcome;

    fn layout(&self) -> Layout {
        Layout::flow("Rehearse")
    }

    fn run(self, _: Choir, _: &CliContext) -> anyhow::Result<Outcome> {
        Ok(Outcome::streamed())
    }
}

/// Repeat what is heard
#[derive(Args, Debug)]
pub struct Echo;

impl Command for Echo {
    const NAME: &'static str = "echo";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = Outcome;

    /// Takes `--heard` when the command line holds it.
    fn extend(command: clap::Command, line: &CommandLine<'_>) -> clap::Command {
        let heard = line.arguments.iter().any(|argument| argument == "--heard");
        let taken_by_all = line
            .global
            .iter()
            .any(|argument| argument.get_long() == Some("heard"));
        if heard && !taken_by_all {
            command.arg(clap::Arg::new("heard").long("heard"))
        } else {
            command
        }
    }

    fn layout(&self) -> Layout {
        Layout::flow("Echo")
    }

    fn run(self, _: Project, _: &CliContext) -> anyhow::Result<Outcome> {
        Ok(Outcome::streamed())
    }
}
