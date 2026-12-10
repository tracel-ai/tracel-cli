//! The command a job runs its program with: how `tracel run` writes it, and how it is read
//! back to be shown.

use std::borrow::Cow;
use std::str::Chars;

use serde_json::Value;

/// Write the job command that gives the program `arguments` unchanged.
///
/// The compute provider splits the command into words with shell quoting rules (quotes,
/// backslashes, and `#` comments, without expansions), so every argument the split would
/// change is single-quoted.
pub fn job_command(arguments: &[String]) -> String {
    arguments
        .iter()
        .map(|argument| quote(argument))
        .collect::<Vec<_>>()
        .join(" ")
}

fn quote(argument: &str) -> Cow<'_, str> {
    let unchanged = !argument.is_empty()
        && !argument.starts_with('#')
        && !argument.contains([' ', '\t', '\n', '\'', '"', '\\']);
    if unchanged {
        return Cow::Borrowed(argument);
    }
    Cow::Owned(format!("'{}'", argument.replace('\'', r"'\''")))
}

/// Read the job and input of a command `tracel run <job> --remote` queued, as
/// [`job_command`] writes it; `None` for any other command.
pub fn job_invocation(command: &str) -> Option<(String, Value)> {
    let [job, input] = <[String; 2]>::try_from(job_arguments(command)?).ok()?;
    let input: Value = serde_json::from_str(&input).ok()?;
    let named = !job.is_empty() && !job.starts_with('-');
    (named && input.is_object()).then_some((job, input))
}

/// Split a command [`job_command`] wrote into its arguments; `None` when it quotes in a
/// way [`job_command`] doesn't.
fn job_arguments(command: &str) -> Option<Vec<String>> {
    let mut arguments = Vec::new();
    let mut argument = None::<String>;
    let mut chars = command.chars();
    while let Some(c) = chars.next() {
        match c {
            ' ' => arguments.extend(argument.take()),
            '\'' => argument
                .get_or_insert_default()
                .push_str(&take_quoted(&mut chars)?),
            '\\' => argument.get_or_insert_default().push(chars.next()?),
            '"' | '\t' | '\n' => return None,
            c => argument.get_or_insert_default().push(c),
        }
    }
    arguments.extend(argument);
    Some(arguments)
}

/// Take the rest of a single-quoted part; `None` when its closing quote is missing.
fn take_quoted(chars: &mut Chars<'_>) -> Option<String> {
    let mut part = String::new();
    loop {
        match chars.next()? {
            '\'' => return Some(part),
            c => part.push(c),
        }
    }
}

/// Name what `job_command` runs: the job, for a command `tracel run <job> --remote` queued,
/// or else the command.
pub fn shown_command(job_command: &str) -> String {
    match job_invocation(job_command) {
        Some((name, _)) => name,
        None => job_command.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde_json::json;

    use super::*;

    fn command(arguments: &[&str]) -> String {
        let arguments: Vec<String> = arguments
            .iter()
            .map(|argument| argument.to_string())
            .collect();
        job_command(&arguments)
    }

    #[test]
    fn given_plain_arguments_when_writing_a_job_command_then_they_are_joined_unchanged() {
        let written = command(&["train", "--epochs", "10", "--lr=0.01", "$HOME", "*.rs"]);

        assert_eq!(written, "train --epochs 10 --lr=0.01 $HOME *.rs");
    }

    #[rstest]
    #[case::empty("", "''")]
    #[case::space("my run", "'my run'")]
    #[case::leading_hash("#tag", "'#tag'")]
    #[case::double_quote(r#"say "hi""#, r#"'say "hi"'"#)]
    #[case::backslash(r"C:\data", r"'C:\data'")]
    #[case::single_quote("it's", r"'it'\''s'")]
    fn given_an_argument_the_split_would_change_when_writing_a_job_command_then_it_is_single_quoted(
        #[case] argument: &str,
        #[case] expected: &str,
    ) {
        let written = command(&[argument]);

        assert_eq!(written, expected);
    }

    #[test]
    fn given_a_job_command_when_reading_it_back_then_it_gives_the_same_arguments() {
        let arguments = [
            "--name",
            "my run",
            "",
            "it's",
            "#tag",
            r#"{"label":"a \"b\""}"#,
        ];
        let written = command(&arguments);

        let read = job_arguments(&written).unwrap();

        assert_eq!(read, arguments);
    }

    #[test]
    fn given_a_job_and_its_input_queued_by_tracel_run_when_reading_the_command_then_both_are_found()
    {
        let input = json!({"epochs": 2, "optimizer": {"lr": 0.01}});
        let queued = command(&["train", &input.to_string()]);

        let invocation = job_invocation(&queued);

        assert_eq!(invocation, Some(("train".to_string(), input)));
    }

    #[rstest]
    #[case::flags("train --epochs 10")]
    #[case::input_not_an_object("train '[1]'")]
    #[case::flag_for_a_job("--epochs '{}'")]
    #[case::extra_argument("train '{}' extra")]
    fn given_another_command_when_reading_it_as_a_job_and_input_then_there_is_none(
        #[case] queued: &str,
    ) {
        let invocation = job_invocation(queued);

        assert_eq!(invocation, None);
    }

    #[test]
    fn given_a_job_tracel_run_queued_by_name_when_showing_its_command_then_it_is_the_job_name() {
        let shown = shown_command(r#"train '{"epochs":2}'"#);

        assert_eq!(shown, "train");
    }

    #[test]
    fn given_another_command_when_showing_it_then_it_is_shown_as_it_is() {
        let shown = shown_command("train --epochs 2");

        assert_eq!(shown, "train --epochs 2");
    }
}
