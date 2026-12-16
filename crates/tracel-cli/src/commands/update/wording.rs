use url::Url;

use super::decision::Decision;
use crate::error::{CliError, ErrorKind};
use crate::installation::Installer;
use crate::transfer::{Release, Version};
use crate::ui::size;

/// The command that installs the released build of tracel, which updates itself, on this
/// operating system.
pub fn install_command(web_console: &Url) -> String {
    match cfg!(windows) {
        true => format!("irm {web_console}install.ps1 | iex"),
        false => format!("curl -fsSL {web_console}install.sh | sh"),
    }
}

/// Why `tracel update` can't replace a tracel that `installer` installed, and what to run
/// instead.
pub fn unmanaged(installer: Installer, web_console: &Url) -> CliError {
    let message = match installer {
        Installer::Unknown | Installer::Tracel => {
            "This tracel wasn't installed by the Tracel install script, so it can't replace itself."
                .to_string()
        }
        other => format!(
            "{} installed this tracel, so it can't replace itself.",
            other.display_name()
        ),
    };
    let released = format!(
        "install the released build, which updates itself: `{}`",
        install_command(web_console)
    );
    let hint = match installer.update_command() {
        Some(command) => format!("Run `{command}` to update it, or {released}."),
        None => format!("Update it the way it was installed, or {released}."),
    };
    CliError::new(ErrorKind::Usage, message).with_hint(hint)
}

/// What the Tracel Console offers `installed`, whether it was installed or not.
pub fn found(installed: &Version, release: &Release, decision: Decision) -> String {
    match decision {
        Decision::Install => format!(
            "tracel {} is available on the {} channel.",
            release.version, release.channel
        ),
        Decision::UpToDate => format!("tracel {installed} is already installed."),
        Decision::ChannelBehind => format!(
            "The {} channel is at {}, behind the {installed} installed, so tracel stays on {installed}.",
            release.channel, release.version
        ),
    }
}

pub fn updating(from: &Version, release: &Release) -> String {
    format!(
        "Updating tracel {from} to {} ({})",
        release.version, release.channel
    )
}

pub fn downloaded(bytes: u64, signed: bool) -> String {
    match signed {
        true => format!("Downloaded {}, signed by Tracel", size(bytes)),
        false => format!("Downloaded {}", size(bytes)),
    }
}

pub fn updated(from: &Version, release: &Release, pinned: bool) -> String {
    match pinned {
        false => format!(
            "Updated tracel to {}. `tracel update --rollback` goes back to {from}.",
            release.version
        ),
        true => format!(
            "Installed tracel {} and pinned it. `tracel update` ends the pin, and `tracel update --rollback` goes back to {from}.",
            release.version
        ),
    }
}

pub fn rolled_back(to: &Version) -> String {
    format!("Went back to tracel {to} and pinned it. `tracel update` ends the pin.")
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::transfer::release_fixtures::linux_release;

    #[rstest]
    #[case::newer(Decision::Install, "0.7.0", "tracel 0.8.0 is available")]
    #[case::up_to_date(Decision::UpToDate, "0.8.0", "tracel 0.8.0 is already installed")]
    #[case::channel_behind(Decision::ChannelBehind, "0.9.0", "so tracel stays on 0.9.0")]
    fn given_a_decision_when_saying_what_was_found_then_it_says_what_happens_to_tracel(
        #[case] decision: Decision,
        #[case] installed: &str,
        #[case] said: &str,
    ) {
        let found = found(&installed.parse().unwrap(), &linux_release(), decision);

        assert!(found.contains(said), "{found}");
    }

    #[rstest]
    #[case::following_the_channel(false, "Updated tracel to 0.8.0")]
    #[case::pinned(true, "Installed tracel 0.8.0 and pinned it")]
    fn given_an_update_when_saying_what_it_did_then_a_pin_is_mentioned(
        #[case] pinned: bool,
        #[case] said: &str,
    ) {
        let updated = updated(&"0.7.0".parse().unwrap(), &linux_release(), pinned);

        assert!(updated.starts_with(said), "{updated}");
    }

    #[rstest]
    #[case::signed(true, true)]
    #[case::checksum_only(false, false)]
    fn given_a_download_when_saying_it_is_done_then_only_a_signed_one_says_so(
        #[case] signed: bool,
        #[case] says_signed: bool,
    ) {
        let downloaded = downloaded(2048, signed);

        assert_eq!(downloaded.contains("signed by Tracel"), says_signed);
    }

    fn web_console() -> Url {
        Url::parse("https://console.tracel.ai/").unwrap()
    }

    #[rstest]
    #[case::cargo(Installer::Cargo, "cargo install tracel-cli")]
    #[case::homebrew(Installer::Homebrew, "brew upgrade tracel")]
    #[case::mise(Installer::Mise, "mise upgrade")]
    fn given_a_tracel_a_tool_installed_when_refusing_to_update_it_then_the_tool_is_named_with_its_command(
        #[case] installer: Installer,
        #[case] command: &str,
    ) {
        let error = unmanaged(installer, &web_console());

        let hint = format!("{error:?}");
        assert_eq!(error.kind, ErrorKind::Usage);
        assert!(
            error.to_string().contains(installer.display_name()),
            "{error}"
        );
        assert!(hint.contains(command), "{hint}");
    }

    #[rstest]
    #[case::nix(Installer::Nix)]
    #[case::unknown(Installer::Unknown)]
    fn given_a_tracel_nobody_can_name_a_command_for_when_refusing_to_update_it_then_the_install_command_is_offered(
        #[case] installer: Installer,
    ) {
        let error = unmanaged(installer, &web_console());

        let hint = format!("{error:?}");
        assert!(hint.contains(&install_command(&web_console())), "{hint}");
    }

    #[test]
    fn given_a_web_console_when_writing_the_install_command_then_it_installs_from_that_console() {
        let command = install_command(&web_console());

        assert!(
            command.contains("https://console.tracel.ai/install."),
            "{command}"
        );
    }
}
