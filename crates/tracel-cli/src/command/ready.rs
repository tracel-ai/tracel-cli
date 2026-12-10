use crate::context::CliContext;
use crate::ui::Outcome;

/// A command that knows where it works, ready to run once its channels are open.
pub struct ReadyCommand {
    project: Option<String>,
    run: Box<dyn FnOnce(CliContext) -> anyhow::Result<Outcome>>,
}

impl ReadyCommand {
    pub fn new(
        project: Option<String>,
        run: impl FnOnce(CliContext) -> anyhow::Result<Outcome> + 'static,
    ) -> Self {
        Self {
            project,
            run: Box::new(run),
        }
    }

    /// The project its header names.
    pub fn project(&self) -> Option<&str> {
        self.project.as_deref()
    }

    pub fn run(self, context: CliContext) -> anyhow::Result<Outcome> {
        (self.run)(context)
    }
}
