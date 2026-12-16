use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

const LONGEST_NAME_IN_BYTES: usize = 128;

/// A line of releases the Tracel Console keeps, such as `stable` or `beta`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ReleaseChannel(String);

#[derive(Debug, thiserror::Error)]
#[error("'{0}' is not a release channel: use letters, numbers, '-' and '_'")]
pub struct NotAReleaseChannel(String);

impl ReleaseChannel {
    pub fn stable() -> Self {
        Self("stable".to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for ReleaseChannel {
    type Err = NotAReleaseChannel;

    fn from_str(name: &str) -> Result<Self, NotAReleaseChannel> {
        let allowed = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        match !name.is_empty() && name.len() <= LONGEST_NAME_IN_BYTES && name.chars().all(allowed) {
            true => Ok(Self(name.to_string())),
            false => Err(NotAReleaseChannel(name.to_string())),
        }
    }
}

impl TryFrom<String> for ReleaseChannel {
    type Error = NotAReleaseChannel;

    fn try_from(name: String) -> Result<Self, NotAReleaseChannel> {
        name.parse()
    }
}

impl From<ReleaseChannel> for String {
    fn from(channel: ReleaseChannel) -> Self {
        channel.0
    }
}

impl fmt::Display for ReleaseChannel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::stable("stable")]
    #[case::dashed("nightly-2")]
    #[case::underscored("early_access")]
    fn given_a_name_of_letters_numbers_and_dashes_when_reading_it_then_it_is_a_channel(
        #[case] name: &str,
    ) {
        let channel: ReleaseChannel = name.parse().unwrap();

        assert_eq!(channel.as_str(), name);
    }

    #[rstest]
    #[case::empty("")]
    #[case::space("my channel")]
    #[case::slash("beta/../stable")]
    #[case::query("beta&version=v1.0.0")]
    #[case::accent("bêta")]
    fn given_a_name_that_could_change_a_request_when_reading_it_then_it_is_refused(
        #[case] name: &str,
    ) {
        let error = name.parse::<ReleaseChannel>().unwrap_err();

        assert!(error.to_string().contains(&format!("'{name}'")), "{error}");
    }

    #[test]
    fn given_a_name_longer_than_the_console_takes_when_reading_it_then_it_is_refused() {
        let name = "a".repeat(LONGEST_NAME_IN_BYTES + 1);

        assert!(name.parse::<ReleaseChannel>().is_err());
    }
}
