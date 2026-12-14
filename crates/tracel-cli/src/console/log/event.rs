use std::io;

use serde::Serialize;

use crate::ui::{Human, Render};

/// An event of a log being shown. As JSON, a line gains `"type": "log"`, and what the log
/// ended on `"type": "end"`.
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LogEvent<'a, L, E> {
    Log(&'a L),
    End(&'a E),
}

impl<L: Render, E: Serialize> Render for LogEvent<'_, L, E> {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        match self {
            Self::Log(line) => line.render(out),
            Self::End(_) => Ok(()),
        }
    }
}
