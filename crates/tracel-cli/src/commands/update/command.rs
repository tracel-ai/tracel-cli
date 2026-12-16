use std::fs;
use std::path::Path;

use clap::Args;
use url::Url;

use super::decision::{Decision, decide};
use super::replacement::replace_with_release;
use super::result::Updated;
use super::wording;
use crate::command::{Command, Effect, Local};
use crate::context::CliContext;
use crate::installation::{
    Installation, Installer, Receipt, UpdateLock, exchange_with_previous, previous_executable,
    reported_version,
};
use crate::transfer::{
    Platform, Product, Release, ReleaseChannel, ReleaseConsole, Version, download_archive,
};
use crate::ui::FlowResult;

/// Update tracel to the newest release
///
/// A tracel the install script installed replaces itself with the newest release of its
/// channel, after checking the download is the release Tracel signed, and keeps the version
/// it replaces, so `--rollback` can go back to it. A tracel another tool installed, such as
/// cargo or Homebrew, says which command updates it.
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

impl Command for UpdateTracel {
    const NAME: &'static str = "update";
    const EFFECT: Effect = Effect::Write;
    type Scope = Local;
    type Output = FlowResult<Updated>;

    fn run(self, _: Local, context: &CliContext) -> anyhow::Result<Self::Output> {
        let update = Update {
            request: &self,
            context,
            product: Product::tracel_cli(),
            installed: Version::installed(),
        };
        match Installation::locate()? {
            Installation::Managed {
                executable,
                directory,
                receipt,
            } => update.managed(&executable, &directory, receipt),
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
    fn managed(
        &self,
        executable: &Path,
        directory: &Path,
        receipt: Receipt,
    ) -> anyhow::Result<FlowResult<Updated>> {
        match (self.request.rollback, self.request.dry_run) {
            (true, _) => self.roll_back(executable, directory, receipt),
            (false, true) => self.look(
                receipt.console_api()?,
                self.channel_following(&receipt),
                Installer::Tracel,
            ),
            (false, false) => self.update(executable, directory, receipt),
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
            false => Err(wording::unmanaged(installer, &self.context.web_console()).into()),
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
        let decision = decide(&self.installed, &release.version, self.asked_for_version());
        let summary = wording::found(&self.installed, &release, decision);
        Ok(
            FlowResult::new(self.result(&release, decision, false, installer), summary)
                .followed_by(self.next_steps(installer, decision)),
        )
    }

    fn update(
        &self,
        executable: &Path,
        directory: &Path,
        receipt: Receipt,
    ) -> anyhow::Result<FlowResult<Updated>> {
        let channel = self.channel_following(&receipt);
        let console = ReleaseConsole::new(receipt.console_api()?)?;
        let lock = UpdateLock::take(directory)?;
        let release = self.find(&console, &channel)?;
        let decision = decide(&self.installed, &release.version, self.asked_for_version());
        let next = Receipt {
            release_channel: channel,
            pinned: self.asked_for_version(),
            ..receipt.clone()
        };
        let summary = match decision {
            Decision::Install => {
                self.install(&console, &release, &lock, executable, &next)?;
                wording::updated(&self.installed, &release, next.pinned)
            }
            Decision::UpToDate | Decision::ChannelBehind => {
                keep(&lock, directory, &receipt, &next)?;
                wording::found(&self.installed, &release, decision)
            }
        };
        let installed = decision == Decision::Install;
        Ok(FlowResult::new(
            self.result(&release, decision, installed, Installer::Tracel),
            summary,
        ))
    }

    /// Download the release, check it, and put it in place of the executable.
    fn install(
        &self,
        console: &ReleaseConsole,
        release: &Release,
        lock: &UpdateLock,
        executable: &Path,
        next: &Receipt,
    ) -> anyhow::Result<()> {
        let terminal = self.context.terminal();
        terminal.info(&wording::updating(&self.installed, release));
        let archive = download_archive(terminal, console, &self.product, release, lock.staging())?;
        let bytes = fs::metadata(&archive)?.len();
        terminal.step(&wording::downloaded(bytes, release.is_signed()));
        replace_with_release(&archive, release, &self.product, lock, executable, next)
    }

    /// Go back to the executable the last update replaced, without the network.
    fn roll_back(
        &self,
        executable: &Path,
        directory: &Path,
        receipt: Receipt,
    ) -> anyhow::Result<FlowResult<Updated>> {
        let lock = UpdateLock::take(directory)?;
        let to = reported_version(&previous_executable(executable)?)?;
        let pinned = Receipt {
            pinned: true,
            ..receipt.clone()
        };
        let staged = pinned.stage(lock.staging())?;
        exchange_with_previous(executable)?;
        staged.commit(directory)?;
        let summary = wording::rolled_back(&to);
        let result = Updated {
            from: self.installed.clone(),
            to,
            release_channel: receipt.release_channel,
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
        let mut arguments = vec!["update"];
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
        self.context.console_command(&arguments)
    }
}

/// Write the receipt an update that installs nothing still changes: the channel it follows
/// and whether it is pinned.
fn keep(
    lock: &UpdateLock,
    directory: &Path,
    receipt: &Receipt,
    next: &Receipt,
) -> anyhow::Result<()> {
    match next == receipt {
        true => Ok(()),
        false => next.stage(lock.staging())?.commit(directory),
    }
}
