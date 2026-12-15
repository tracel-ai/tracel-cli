use std::fmt;
use std::str::FromStr;

const PREFIX: &str = "v";
const PART_COUNT: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseVersion(String);

#[derive(Debug, thiserror::Error)]
#[error("`{0}` is not a release version like v1.2.3")]
pub struct InvalidReleaseVersion(String);

impl FromStr for ReleaseVersion {
    type Err = InvalidReleaseVersion;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let parts: Vec<_> = text
            .strip_prefix(PREFIX)
            .unwrap_or_default()
            .split('.')
            .collect();
        let is_release = parts.len() == PART_COUNT && parts.iter().all(|part| is_number(part));

        is_release
            .then(|| Self(text.to_owned()))
            .ok_or_else(|| InvalidReleaseVersion(text.to_owned()))
    }
}

impl fmt::Display for ReleaseVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

fn is_number(part: &str) -> bool {
    !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::first_test_release("v0.0.1")]
    #[case::several_digits("v12.345.6")]
    fn given_a_release_version_when_parsed_then_it_is_kept_as_written(#[case] text: &str) {
        let version: ReleaseVersion = text.parse().unwrap();

        assert_eq!(version.to_string(), text);
    }

    #[rstest]
    #[case::no_prefix("1.2.3")]
    #[case::two_parts("v1.2")]
    #[case::four_parts("v1.2.3.4")]
    #[case::pre_release("v1.2.3-rc.1")]
    #[case::not_a_number("v1.2.x")]
    #[case::empty("")]
    fn given_a_tag_that_is_not_a_release_version_when_parsed_then_it_is_refused(
        #[case] text: &str,
    ) {
        let version = text.parse::<ReleaseVersion>();

        assert!(version.is_err());
    }
}
