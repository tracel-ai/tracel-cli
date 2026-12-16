use serde::Serialize;

use super::stderr::Terminal;
use super::stdout::{Data, Output, Render, Report};

/// What a flow did: its data, for JSON output, and what its session ends on.
pub struct FlowResult<T> {
    pub data: T,
    /// What it did, as a sentence, such as "Cancelled job 3."
    pub summary: String,
    /// The commands to run next.
    pub next_steps: Vec<String>,
}

impl<T> FlowResult<T> {
    pub fn new(data: T, summary: impl Into<String>) -> Self {
        Self {
            data,
            summary: summary.into(),
            next_steps: Vec::new(),
        }
    }

    /// Suggest `commands` to run next.
    pub fn followed_by(mut self, commands: impl IntoIterator<Item = String>) -> Self {
        self.next_steps.extend(commands);
        self
    }
}

/// What a command leaves to show when it finishes.
pub struct Outcome {
    /// Its result, unless it wrote to stdout as it ran.
    report: Option<Box<dyn Report>>,
    /// What its session ends on, unless the command ended it.
    ending: Option<Ending>,
}

struct Ending {
    summary: String,
    next_steps: Vec<String>,
}

impl Outcome {
    /// Nothing more: the command wrote to stdout as it ran, such as streamed events or
    /// the output of a program it ran.
    pub fn streamed() -> Self {
        Self {
            report: None,
            ending: None,
        }
    }

    /// End the session on `summary`, which says what the command did.
    pub fn ending_on(mut self, summary: impl Into<String>) -> Self {
        self.ending = Some(Ending {
            summary: summary.into(),
            next_steps: Vec::new(),
        });
        self
    }

    /// Suggest `commands` to run next, under the summary the session ends on.
    pub fn followed_by(mut self, commands: impl IntoIterator<Item = String>) -> Self {
        if let Some(ending) = &mut self.ending {
            ending.next_steps.extend(commands);
        }
        self
    }

    /// End the command's session on `terminal`, and write its result on `output`.
    pub fn finish(self, output: &Output, terminal: &Terminal) -> anyhow::Result<()> {
        match self.ending {
            Some(ending) if ending.next_steps.is_empty() => terminal.outro(&ending.summary),
            Some(ending) => terminal.next_steps(&ending.summary, &ending.next_steps),
            None => {}
        }
        output.finish(self.report.as_deref())
    }
}

impl<T: Render + 'static> From<T> for Outcome {
    fn from(result: T) -> Self {
        Self {
            report: Some(Box::new(result)),
            ending: None,
        }
    }
}

impl<T: Serialize + 'static> From<FlowResult<T>> for Outcome {
    fn from(result: FlowResult<T>) -> Self {
        Self {
            report: Some(Box::new(Data(result.data))),
            ending: Some(Ending {
                summary: result.summary,
                next_steps: result.next_steps,
            }),
        }
    }
}
