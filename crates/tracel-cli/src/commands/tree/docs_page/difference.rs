//! Where two texts part.

use std::fmt;

/// The first line where two texts differ.
pub struct Difference {
    /// The line, counting from 1.
    pub line: usize,
    /// The line of the first text, or `None` when it has ended.
    pub first: Option<String>,
    /// The line of the second text, or `None` when it has ended.
    pub second: Option<String>,
}

impl Difference {
    /// Where `first` and `second` first differ, which is `None` when they are the same. A
    /// text that lacks a final newline ends one line earlier than one that has it.
    pub fn between(first: &str, second: &str) -> Option<Self> {
        let first: Vec<&str> = first.split('\n').collect();
        let second: Vec<&str> = second.split('\n').collect();
        let lines = first.len().max(second.len());
        (0..lines)
            .find(|&index| first.get(index) != second.get(index))
            .map(|index| Self {
                line: index + 1,
                first: first.get(index).map(ToString::to_string),
                second: second.get(index).map(ToString::to_string),
            })
    }
}

impl fmt::Display for Difference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shown = |line: &Option<String>| line.clone().unwrap_or("(the text ends)".into());
        write!(
            f,
            "line {} differs.\n  file: {}\n  code: {}",
            self.line,
            shown(&self.first),
            shown(&self.second)
        )
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::the_same("a\nb\n", "a\nb\n", None)]
    #[case::a_changed_line("a\nb\nc\n", "a\nx\nc\n", Some((2, Some("b"), Some("x"))))]
    #[case::a_shorter_second_text("a\nb\n", "a\n", Some((2, Some("b"), Some(""))))]
    #[case::a_longer_second_text("a\n", "a\nb\n", Some((2, Some(""), Some("b"))))]
    #[case::a_missing_final_newline("a\n", "a", Some((2, Some(""), None)))]
    fn given_two_texts_when_finding_where_they_differ_then_it_is_the_first_line_that_does_not_match(
        #[case] first: &str,
        #[case] second: &str,
        #[case] expected: Option<(usize, Option<&str>, Option<&str>)>,
    ) {
        let difference = Difference::between(first, second);

        let found = difference.map(|d| (d.line, d.first, d.second));
        let expected = expected
            .map(|(line, first, second)| (line, first.map(String::from), second.map(String::from)));
        assert_eq!(found, expected);
    }

    #[test]
    fn given_a_difference_when_showing_it_then_it_names_the_line_and_both_sides() {
        let difference = Difference::between("a\nb", "a\nc").unwrap();

        assert_eq!(
            difference.to_string(),
            "line 2 differs.\n  file: b\n  code: c"
        );
    }
}
