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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[derive(Serialize)]
    struct Ended {
        running: bool,
    }

    #[derive(Serialize)]
    struct Entry;

    #[test]
    fn given_what_a_log_ended_on_when_writing_it_as_json_then_it_has_the_type_end_beside_its_fields()
     {
        let end = Ended { running: false };

        let event = serde_json::to_value(LogEvent::<Entry, _>::End(&end)).unwrap();

        assert_eq!(event, json!({ "type": "end", "running": false }));
    }
}
