use std::fmt::Debug;

use clap::Args;

use super::Effect;
use super::scope::Scope;
use crate::context::CliContext;
use crate::ui::{Layout, Outcome};

/// A command: a type whose fields are its arguments and whose doc comment is its help.
pub trait Command: Args + Debug + 'static {
    const NAME: &'static str;
    const EFFECT: Effect;
    /// Where it works, found before it runs.
    type Scope: Scope;
    type Output: Into<Outcome>;

    /// How it shows on a terminal.
    fn layout(&self) -> Layout {
        Self::EFFECT.layout()
    }

    fn run(self, scope: Self::Scope, context: &CliContext) -> anyhow::Result<Self::Output>;
}
