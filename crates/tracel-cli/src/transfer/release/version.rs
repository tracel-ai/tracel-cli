use std::fmt;
use std::str::FromStr;

use serde::{Serialize, Serializer};

/// A release number, which the Tracel Console writes `v0.9.0` and people write `0.9.0`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(semver::Version);

#[derive(Debug, thiserror::Error)]
#[error("'{0}' is not a version such as 0.9.0")]
pub struct NotAVersion(String);

impl Version {
    /// The version of this executable.
    pub fn installed() -> Self {
        env!("CARGO_PKG_VERSION")
            .parse()
            .expect("the package version is a release number")
    }

    /// The Tracel Console's spelling: `v0.9.0`.
    pub fn tag(&self) -> String {
        format!("v{}", self.0)
    }
}

impl FromStr for Version {
    type Err = NotAVersion;

    fn from_str(text: &str) -> Result<Self, NotAVersion> {
        semver::Version::parse(text.strip_prefix('v').unwrap_or(text))
            .map(Self)
            .map_err(|_| NotAVersion(text.to_string()))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl Serialize for Version {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::plain("0.9.0")]
    #[case::tagged("v0.9.0")]
    fn given_a_version_written_either_way_when_reading_it_then_it_is_the_same_release(
        #[case] text: &str,
    ) {
        let version: Version = text.parse().unwrap();

        assert_eq!(version.to_string(), "0.9.0");
        assert_eq!(version.tag(), "v0.9.0");
    }

    #[rstest]
    #[case::word("latest")]
    #[case::two_numbers("0.9")]
    #[case::empty("")]
    #[case::double_tag("vv0.9.0")]
    fn given_text_that_is_not_a_version_when_reading_it_then_it_is_refused(#[case] text: &str) {
        let error = text.parse::<Version>().unwrap_err();

        assert!(error.to_string().contains(&format!("'{text}'")), "{error}");
    }

    #[test]
    fn given_two_releases_when_comparing_them_then_the_numbers_decide_not_the_text() {
        let older: Version = "0.9.0".parse().unwrap();
        let newer: Version = "0.10.0".parse().unwrap();

        assert!(older < newer);
    }
}
