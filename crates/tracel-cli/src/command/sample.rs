//! Commands for the tests of the tree and its groups.

use clap::Args;

use super::{Command, Effect, Project};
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
