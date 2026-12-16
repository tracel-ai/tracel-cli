use std::cmp::Ordering;

use crate::transfer::Version;

/// What an update does about the release the Tracel Console offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// The release offered is the one installed.
    UpToDate,
    /// The channel is behind the installed version, which an update that names no version
    /// doesn't go back to.
    ChannelBehind,
    Install,
}

/// Decide whether to install `offered` over `installed`. Only a version that was asked for
/// by number goes back to an older release, so a channel that falls behind, or a Console
/// that offers an old release, never moves the executable backwards.
pub fn decide(installed: &Version, offered: &Version, asked_for_version: bool) -> Decision {
    match (offered.cmp(installed), asked_for_version) {
        (Ordering::Equal, _) => Decision::UpToDate,
        (Ordering::Less, false) => Decision::ChannelBehind,
        (Ordering::Greater, _) | (Ordering::Less, true) => Decision::Install,
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::newer_release("0.8.0", "0.9.0", false, Decision::Install)]
    #[case::same_release("0.9.0", "0.9.0", false, Decision::UpToDate)]
    #[case::channel_behind("0.9.0", "0.8.0", false, Decision::ChannelBehind)]
    #[case::numbers_not_text("0.9.0", "0.10.0", false, Decision::Install)]
    #[case::version_asked_for_is_newer("0.8.0", "0.9.0", true, Decision::Install)]
    #[case::version_asked_for_is_installed("0.9.0", "0.9.0", true, Decision::UpToDate)]
    #[case::version_asked_for_is_older("0.9.0", "0.8.0", true, Decision::Install)]
    fn given_the_installed_and_the_offered_release_when_deciding_then_only_a_version_asked_for_goes_back(
        #[case] installed: &str,
        #[case] offered: &str,
        #[case] asked_for_version: bool,
        #[case] decision: Decision,
    ) {
        let installed: Version = installed.parse().unwrap();
        let offered: Version = offered.parse().unwrap();

        assert_eq!(decide(&installed, &offered, asked_for_version), decision);
    }
}
