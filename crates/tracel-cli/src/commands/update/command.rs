use std::fs;

use clap::Args;
use url::Url;

use super::decision::{Decision, decide};
use super::replacement::replace_with_release;
use super::result::Updated;
use super::wording;
use crate::command::{Command, Effect, Local};
use crate::context::CliContext;
use crate::installation::{
    Installation, Installer, LockedInstallation, ManagedInstallation, Receipt,
};
use crate::transfer::{
    Platform, Product, Release, ReleaseChannel, ReleaseConsole, Version, download_archive,
};
use crate::ui::{FlowResult, Layout};

/// Update tracel to the newest release
///
/// It replaces the executable with the newest release of its channel, and keeps the old one as
/// `tracel.previous`, so `--rollback` can bring it back. It only replaces a `tracel` that the
/// install script installed, which leaves a `.tracel-install.json` receipt beside it with the
/// Tracel Console it came from, its release channel and whether it is pinned. A `tracel` that
/// cargo, Homebrew, mise or Nix installed fails with `USAGE` and a hint naming the command that
/// updates it, or the install command.
///
/// `--dry-run`, also spelled `--check`, works for any installation, and with no receipt it looks
/// at the stable channel unless `--channel` names another. `--channel` is remembered even when
/// nothing is installed. `--version` installs exactly that version, which may be older. A plain
/// `tracel update` or `--channel` ends the pin and never goes back to an older release, so a
/// channel that is behind leaves the installed version as it is. `--rollback` swaps back to
/// `tracel.previous` without the network, and rolling back again goes forward. Without another
/// program to go back to, it fails with `NOT_FOUND`.
///
/// An update changes nothing until the new executable has run. It takes a lock beside the
/// executable and checks that the folder is writable, asks the Tracel Console for the release and
/// checks that its signature names this product, version and platform, downloads the archive
/// beside the executable and checks its SHA-256 and its signature against the keys built into
/// `tracel`, then runs the new executable with `--version`, which must report the version the
/// release announced, before swapping it in. A failure, including one to write the receipt,
/// leaves the installed `tracel` and its previous version as they were. A folder you can't write
/// fails with `FORBIDDEN` and a hint to use sudo or install in your home folder, another update
/// running with `CONFLICT`, a release for this platform that the Tracel Console doesn't have with
/// `NOT_FOUND`, an offline or unreachable Tracel Console with `UNAVAILABLE`, an interrupted
/// download with `INTERRUPTED`, and a release whose signature or SHA-256 is not the announced
/// one, or whose signature is for another release, with `UNTRUSTED_RELEASE`.
///
/// The new executable and receipt keep the mode of the ones they replace and, after an update
/// with sudo, their owner. A swap that was killed is finished or dropped by the next `update` or
/// `--rollback`. On Windows the running executable is renamed before the new one takes its place,
/// so for that instant there is no `tracel.exe`, and a renamed executable that is still running
/// stays beside it until a later `update` removes it.
#[derive(Args, Debug)]
pub struct UpdateTracel {
    /// Only say whether a newer release is available
    #[arg(long, visible_alias = "check", conflicts_with = "rollback")]
    dry_run: bool,

    /// Follow this release channel from now on, such as `beta`
    #[arg(long, value_name = "CHANNEL", conflicts_with = "rollback")]
    channel: Option<ReleaseChannel>,

    /// Install exactly this version, and stay on it until the next `tracel update`
    #[arg(long = "version", value_name = "VERSION", conflicts_with = "rollback")]
    version: Option<Version>,

    /// Go back to the version the last update replaced, and stay on it
    #[arg(long)]
    rollback: bool,
}

impl UpdateTracel {
    /// What this run does, as its session opens.
    fn title(&self) -> String {
        match (self.rollback, self.dry_run, &self.version) {
            (true, _, _) => "Roll back tracel".to_string(),
            (false, true, _) => "Check for a tracel update".to_string(),
            (false, false, Some(version)) => format!("Install tracel {version}"),
            (false, false, None) => "Update tracel".to_string(),
        }
    }
}

impl Command for UpdateTracel {
    const NAME: &'static str = "update";
    const EFFECT: Effect = Effect::Write;
    const RETURNS: &'static str = "The version it ran `from` and goes `to`, the `release_channel`, whether it `updated`, which is false when nothing was replaced, and who it is `managed_by` (`tracel`, `cargo`, `homebrew`, `mise`, `nix` or `unknown`).";
    type Scope = Local;
    type Output = FlowResult<Updated>;

    fn layout(&self) -> Layout {
        Layout::flow(self.title())
    }

    fn run(self, _: Local, context: &CliContext) -> anyhow::Result<Self::Output> {
        let update = Update {
            request: &self,
            context,
            product: Product::tracel_cli(),
            installed: Version::installed(),
        };
        match Installation::locate()? {
            Installation::Managed(installation) => update.managed(installation),
            Installation::Unmanaged { installer } => update.unmanaged(installer),
        }
    }
}

/// One run of `tracel update`.
struct Update<'a> {
    request: &'a UpdateTracel,
    context: &'a CliContext,
    product: Product,
    installed: Version,
}

impl Update<'_> {
    fn managed(&self, installation: ManagedInstallation) -> anyhow::Result<FlowResult<Updated>> {
        match (self.request.rollback, self.request.dry_run) {
            (true, _) => self.roll_back(installation.lock()?),
            (false, true) => self.look(
                installation.receipt().console_api()?,
                self.channel_following(installation.receipt()),
                Installer::Tracel,
            ),
            (false, false) => self.update(installation),
        }
    }

    fn unmanaged(&self, installer: Installer) -> anyhow::Result<FlowResult<Updated>> {
        match self.request.dry_run {
            true => self.look(
                self.context.api_url(),
                self.request
                    .channel
                    .clone()
                    .unwrap_or_else(ReleaseChannel::stable),
                installer,
            ),
            false => {
                Err(
                    wording::unmanaged(installer, &self.context.web_console(), &self.commands())
                        .into(),
                )
            }
        }
    }

    fn channel_following(&self, receipt: &Receipt) -> ReleaseChannel {
        self.request
            .channel
            .clone()
            .unwrap_or_else(|| receipt.release_channel.clone())
    }

    fn asked_for_version(&self) -> bool {
        self.request.version.is_some()
    }

    /// Ask the Tracel Console for the release to install.
    fn find(&self, console: &ReleaseConsole, channel: &ReleaseChannel) -> anyhow::Result<Release> {
        let spinner = self.context.terminal().spinner("Looking for releases");
        let release = Platform::current()
            .map_err(anyhow::Error::from)
            .and_then(|platform| {
                console.release(
                    &self.product,
                    channel,
                    self.request.version.as_ref(),
                    platform,
                )
            });
        spinner.clear();
        release
    }

    /// Report what an update would do, and change nothing.
    fn look(
        &self,
        api: Url,
        channel: ReleaseChannel,
        installer: Installer,
    ) -> anyhow::Result<FlowResult<Updated>> {
        let release = self.find(&ReleaseConsole::new(api)?, &channel)?;
        Ok(self.offered(&release, installer))
    }

    /// What a dry run says of the `release` it found.
    fn offered(&self, release: &Release, installer: Installer) -> FlowResult<Updated> {
        let decision = decide(&self.installed, &release.version, self.asked_for_version());
        let summary = wording::found(&self.installed, release, decision);
        FlowResult::new(self.result(release, decision, false, installer), summary)
            .followed_by(self.next_steps(installer, decision))
    }

    fn update(&self, installation: ManagedInstallation) -> anyhow::Result<FlowResult<Updated>> {
        let channel = self.channel_following(installation.receipt());
        let console = ReleaseConsole::new(installation.receipt().console_api()?)?;
        let installation = installation.lock()?;
        let release = self.find(&console, &channel)?;
        match decide(&self.installed, &release.version, self.asked_for_version()) {
            Decision::Install => self.install(&console, &release, installation),
            decision @ (Decision::UpToDate | Decision::ChannelBehind) => {
                self.stay(&release, decision, installation)
            }
        }
    }

    /// The receipt an update to the channel of `release` leaves.
    fn following(&self, release: &Release, current: &Receipt) -> Receipt {
        Receipt {
            release_channel: release.channel.clone(),
            pinned: self.asked_for_version(),
            ..current.clone()
        }
    }

    /// Download the release, check it, and put it in place of the executable.
    fn install(
        &self,
        console: &ReleaseConsole,
        release: &Release,
        installation: LockedInstallation,
    ) -> anyhow::Result<FlowResult<Updated>> {
        let terminal = self.context.terminal();
        terminal.info(&wording::updating(&self.installed, release));
        let archive = download_archive(
            terminal,
            console,
            &self.product,
            release,
            installation.staging(),
        )?;
        let bytes = fs::metadata(&archive)?.len();
        terminal.step(&wording::downloaded(bytes));
        let next = self.following(release, installation.receipt());
        let spinner = terminal.spinner(format!("Installing tracel {}", release.version));
        let replaced = replace_with_release(&archive, release, &self.product, installation, &next);
        spinner.clear();
        replaced?;
        Ok(FlowResult::new(
            self.result(release, Decision::Install, true, Installer::Tracel),
            wording::updated(&self.installed, release, next.pinned, &self.commands()),
        ))
    }

    /// Install nothing, but keep the channel to follow and whether tracel is pinned.
    fn stay(
        &self,
        release: &Release,
        decision: Decision,
        installation: LockedInstallation,
    ) -> anyhow::Result<FlowResult<Updated>> {
        let next = self.following(release, installation.receipt());
        installation.keep(&next)?;
        Ok(FlowResult::new(
            self.result(release, decision, false, Installer::Tracel),
            wording::found(&self.installed, release, decision),
        ))
    }

    /// Go back to the executable the last update replaced, without the network.
    fn roll_back(&self, installation: LockedInstallation) -> anyhow::Result<FlowResult<Updated>> {
        let release_channel = installation.receipt().release_channel.clone();
        let to = installation.roll_back()?;
        let summary = wording::rolled_back(&to, &self.commands());
        let result = Updated {
            from: self.installed.clone(),
            to,
            release_channel,
            updated: true,
            managed_by: Installer::Tracel,
        };
        Ok(FlowResult::new(result, summary))
    }

    /// What the command reports: the version it ends on is the one offered only when it
    /// installs it.
    fn result(
        &self,
        release: &Release,
        decision: Decision,
        updated: bool,
        installer: Installer,
    ) -> Updated {
        let to = match decision {
            Decision::Install => release.version.clone(),
            Decision::UpToDate | Decision::ChannelBehind => self.installed.clone(),
        };
        Updated {
            from: self.installed.clone(),
            to,
            release_channel: release.channel.clone(),
            updated,
            managed_by: installer,
        }
    }

    /// The command that installs the release a dry run found.
    fn next_steps(&self, installer: Installer, decision: Decision) -> Vec<String> {
        match (decision, installer) {
            (Decision::UpToDate | Decision::ChannelBehind, _) => Vec::new(),
            (Decision::Install, Installer::Tracel) => vec![self.update_command()],
            (Decision::Install, other) => vec![
                other
                    .update_command()
                    .map(str::to_string)
                    .unwrap_or_else(|| wording::install_command(&self.context.web_console())),
            ],
        }
    }

    /// `tracel update` with the channel and version the dry run was given.
    fn update_command(&self) -> String {
        let version = self.request.version.as_ref().map(ToString::to_string);
        let channel = self.request.channel.as_ref().map(ReleaseChannel::as_str);
        let mut arguments = Vec::new();
        arguments.extend(
            channel
                .into_iter()
                .flat_map(|channel| ["--channel", channel]),
        );
        arguments.extend(
            version
                .iter()
                .flat_map(|version| ["--version", version.as_str()]),
        );
        self.context.console_command::<UpdateTracel>(&arguments)
    }

    fn commands(&self) -> wording::Commands {
        wording::Commands {
            update: self.context.console_command::<UpdateTracel>(&[]),
            roll_back: self
                .context
                .console_command::<UpdateTracel>(&["--rollback"]),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use rstest::rstest;

    use super::*;
    use crate::error::{ErrorKind, classify};
    use crate::test_support::{arguments, context};
    use crate::transfer::release_fixtures::linux_release;

    const RECEIPT: &str = ".tracel-install.json";

    /// Run `tracel update` with `flags` as the `installed` version of tracel.
    fn with_update<T>(flags: &[&str], installed: &str, run: impl FnOnce(&Update) -> T) -> T {
        let request: UpdateTracel = arguments(flags);
        let context = context(&[]);
        run(&Update {
            request: &request,
            context: &context,
            product: Product::tracel_cli(),
            installed: installed.parse().unwrap(),
        })
    }

    fn receipt(channel: &str, pinned: bool) -> Receipt {
        Receipt {
            console_url: "https://console.tracel.ai/api".to_string(),
            release_channel: channel.parse().unwrap(),
            pinned,
        }
    }

    fn installed_in(directory: &Path, receipt: &Receipt) -> ManagedInstallation {
        std::fs::write(
            directory.join(RECEIPT),
            serde_json::to_string(receipt).unwrap(),
        )
        .unwrap();
        ManagedInstallation::of(&directory.join("tracel"))
            .unwrap()
            .unwrap()
    }

    #[rstest]
    #[case::the_newest(&[], "Update tracel")]
    #[case::another_channel(&["--channel", "beta"], "Update tracel")]
    #[case::a_dry_run(&["--dry-run"], "Check for a tracel update")]
    #[case::a_version(&["--version", "0.9.0"], "Install tracel 0.9.0")]
    #[case::a_dry_run_of_a_version(&["--version", "0.9.0", "--dry-run"], "Check for a tracel update")]
    #[case::a_rollback(&["--rollback"], "Roll back tracel")]
    fn given_a_way_to_run_update_when_its_session_opens_then_the_title_says_what_it_does(
        #[case] flags: &[&str],
        #[case] title: &str,
    ) {
        let update: UpdateTracel = arguments(flags);

        assert_eq!(update.layout(), Layout::flow(title));
    }

    #[cfg(unix)]
    fn program(directory: &Path, name: &str, version: &str) {
        use std::os::unix::fs::PermissionsExt;

        let path = directory.join(name);
        std::fs::write(&path, format!("#!/bin/sh\necho \"tracel {version}\"\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn given_a_previous_version_when_rolling_back_then_it_runs_and_is_pinned() {
        let directory = tempfile::tempdir().unwrap();
        program(directory.path(), "tracel", "0.8.0");
        program(directory.path(), "tracel.previous", "0.7.0");
        let installation = installed_in(directory.path(), &receipt("beta", false));

        let result = with_update(&["--rollback"], "0.8.0", |update| {
            update.managed(installation)
        })
        .unwrap();

        assert_eq!(
            (
                result.data.from.to_string(),
                result.data.to.to_string(),
                result.data.updated
            ),
            ("0.8.0".to_string(), "0.7.0".to_string(), true)
        );
        assert_eq!(
            Receipt::read(directory.path()).unwrap(),
            Some(receipt("beta", true))
        );
    }

    #[test]
    fn given_no_previous_version_when_rolling_back_then_nothing_is_found_or_pinned() {
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(directory.path().join("tracel"), "0.8.0").unwrap();
        let installation = installed_in(directory.path(), &receipt("stable", false));

        let error = with_update(&["--rollback"], "0.8.0", |update| {
            update.managed(installation)
        })
        .err()
        .unwrap();

        assert_eq!(classify(&error), ErrorKind::NotFound);
        assert_eq!(
            Receipt::read(directory.path()).unwrap(),
            Some(receipt("stable", false))
        );
    }

    #[rstest]
    #[case::up_to_date(&[], "0.8.0", Decision::UpToDate, receipt("stable", false))]
    #[case::channel_behind(&[], "0.9.0", Decision::ChannelBehind, receipt("stable", false))]
    #[case::version_asked_for_is_installed(
        &["--version", "0.8.0"],
        "0.8.0",
        Decision::UpToDate,
        receipt("stable", true)
    )]
    fn given_nothing_to_install_when_updating_then_only_the_receipt_takes_its_channel_and_pin(
        #[case] flags: &[&str],
        #[case] installed: &str,
        #[case] decision: Decision,
        #[case] kept: Receipt,
    ) {
        let directory = tempfile::tempdir().unwrap();
        let installation = installed_in(directory.path(), &receipt("beta", false));
        let locked = installation.lock().unwrap();
        let release = linux_release();

        let result = with_update(flags, installed, |update| {
            update.stay(&release, decision, locked)
        })
        .unwrap();

        assert_eq!(
            (result.data.to.to_string(), result.data.updated),
            (installed.to_string(), false)
        );
        assert_eq!(Receipt::read(directory.path()).unwrap(), Some(kept));
    }

    #[test]
    fn given_a_console_flag_when_naming_the_update_commands_then_they_repeat_it() {
        let request: UpdateTracel = arguments(&[]);
        let context = context(&["--dev"]);
        let update = Update {
            request: &request,
            context: &context,
            product: Product::tracel_cli(),
            installed: "0.8.0".parse().unwrap(),
        };

        let commands = update.commands();

        assert_eq!(
            (commands.update.as_str(), commands.roll_back.as_str()),
            ("tracel update --dev", "tracel update --rollback --dev")
        );
    }

    #[rstest]
    #[case::a_plain_dry_run(&["--dry-run"], Installer::Tracel, "tracel update")]
    #[case::of_a_channel(&["--dry-run", "--channel", "beta"], Installer::Tracel, "tracel update --channel beta")]
    #[case::of_a_version(&["--dry-run", "--version", "0.8.0"], Installer::Tracel, "tracel update --version 0.8.0")]
    #[case::installed_by_cargo(&["--dry-run"], Installer::Cargo, "cargo install tracel-cli")]
    #[case::installed_by_homebrew(&["--dry-run"], Installer::Homebrew, "brew upgrade tracel")]
    fn given_a_newer_release_when_looking_then_the_next_step_installs_it_the_way_tracel_was(
        #[case] flags: &[&str],
        #[case] installer: Installer,
        #[case] next: &str,
    ) {
        let result = with_update(flags, "0.7.0", |update| {
            update.offered(&linux_release(), installer)
        });

        assert_eq!(result.next_steps, [next]);
        assert_eq!(
            (result.data.to.to_string(), result.data.updated),
            ("0.8.0".to_string(), false)
        );
    }

    #[rstest]
    #[case::unknown(Installer::Unknown)]
    #[case::nix(Installer::Nix)]
    fn given_a_newer_release_and_no_command_to_update_with_when_looking_then_the_install_command_is_next(
        #[case] installer: Installer,
    ) {
        let result = with_update(&["--dry-run"], "0.7.0", |update| {
            update.offered(&linux_release(), installer)
        });

        let web_console = context(&[]).web_console();
        assert_eq!(result.next_steps, [wording::install_command(&web_console)]);
    }

    #[rstest]
    #[case::up_to_date("0.8.0")]
    #[case::channel_behind("0.9.0")]
    fn given_no_newer_release_when_looking_then_there_is_no_next_step(#[case] installed: &str) {
        let result = with_update(&["--dry-run"], installed, |update| {
            update.offered(&linux_release(), Installer::Tracel)
        });

        assert!(result.next_steps.is_empty());
        assert_eq!(result.data.to.to_string(), installed);
    }

    #[test]
    fn given_a_tracel_another_tool_installed_when_updating_then_it_is_a_usage_error() {
        let error = with_update(&[], "0.8.0", |update| update.unmanaged(Installer::Cargo))
            .err()
            .unwrap();

        assert_eq!(classify(&error), ErrorKind::Usage);
    }
}
