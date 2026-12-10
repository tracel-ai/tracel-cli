//! Writing commands for the user to run.

use std::borrow::Cow;

/// Write the command that a shell runs with `arguments` unchanged, its program first.
pub fn command<'a>(arguments: impl IntoIterator<Item = &'a str>) -> String {
    arguments
        .into_iter()
        .map(quote)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Single-quote an argument unless every shell leaves it as it is.
fn quote(argument: &str) -> Cow<'_, str> {
    let plain = |c: char| c.is_alphanumeric() || "-_./:@%+,".contains(c);
    if !argument.is_empty() && argument.chars().all(plain) {
        return Cow::Borrowed(argument);
    }
    Cow::Owned(format!("'{}'", argument.replace('\'', r"'\''")))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::option("--project")]
    #[case::path("../out/weights-v1.2")]
    #[case::project("alice/demo")]
    #[case::accents("modèle")]
    fn given_an_argument_no_shell_changes_when_writing_a_command_then_it_is_as_it_is(
        #[case] argument: &str,
    ) {
        assert_eq!(command(["tracel", argument]), format!("tracel {argument}"));
    }

    #[rstest]
    #[case::empty("", "''")]
    #[case::space("my weights", "'my weights'")]
    #[case::variable("$HOME/weights", "'$HOME/weights'")]
    #[case::home("~/weights", "'~/weights'")]
    #[case::pattern("weights*", "'weights*'")]
    #[case::quote("jo's", r"'jo'\''s'")]
    fn given_an_argument_a_shell_changes_when_writing_a_command_then_it_is_quoted(
        #[case] argument: &str,
        #[case] quoted: &str,
    ) {
        assert_eq!(command(["tracel", argument]), format!("tracel {quoted}"));
    }
}
