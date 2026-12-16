use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use anyhow::Context;

use super::announced::Release;
use super::console::ReleaseConsole;
use super::product::Product;
use crate::error::{CliError, ErrorKind};
use crate::transfer::interrupt::{self, Watch};
use crate::ui::{Progress, Terminal};

const CHUNK_BYTES: usize = 64 * 1024;
const ARCHIVE_NAME: &str = "archive";

/// Download the archive of `release` into `directory` under a progress bar, and check it is
/// the release: the file it returns is the announced one, signed as announced.
pub fn download_archive(
    terminal: &Terminal,
    console: &ReleaseConsole,
    product: &Product,
    release: &Release,
    directory: &Path,
) -> anyhow::Result<PathBuf> {
    let watch = interrupt::watch()?;
    let mut response = console.download(product, release)?;
    let archive = directory.join(ARCHIVE_NAME);
    let file =
        File::create(&archive).with_context(|| format!("Can't write '{}'", archive.display()))?;
    let progress = terminal.transfer(
        format!("Downloading tracel {}", release.version),
        response.content_length().unwrap_or_default(),
    );
    let copied = copy_watching(&mut response, file, &progress, &watch);
    progress.clear();
    copied?;
    release.check(&archive)?;
    Ok(archive)
}

/// Copy `from` to `to` a chunk at a time, showing the bytes moved and stopping when a signal
/// asks the step to stop.
fn copy_watching(
    from: &mut impl Read,
    mut to: impl Write,
    progress: &Progress,
    watch: &Watch,
) -> anyhow::Result<()> {
    let mut chunk = vec![0; CHUNK_BYTES];
    let mut moved = 0u64;
    loop {
        if watch.interrupted() {
            return Err(
                CliError::new(ErrorKind::Interrupted, "Cancelled while downloading.").into(),
            );
        }
        let read = from.read(&mut chunk).map_err(|error| {
            CliError::new(
                ErrorKind::Unavailable,
                format!("The download stopped: {error}"),
            )
        })?;
        if read == 0 {
            return to.flush().context("Can't write the archive");
        }
        to.write_all(&chunk[..read])
            .context("Can't write the archive")?;
        moved += read as u64;
        progress.set_position(moved);
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;
    use std::sync::Arc;

    use super::*;
    use crate::error::classify;
    use crate::test_support::quiet_terminal;
    use crate::transfer::interrupt::Interrupt;

    #[test]
    fn given_a_download_when_copying_it_then_every_byte_arrives() {
        let bytes: Vec<u8> = (0..3 * CHUNK_BYTES + 5).map(|byte| byte as u8).collect();
        let mut copied = Vec::new();
        let interrupt = Arc::new(Interrupt::default());
        let progress = quiet_terminal().transfer("Downloading", bytes.len() as u64);

        copy_watching(
            &mut Cursor::new(&bytes),
            &mut copied,
            &progress,
            &interrupt.watch(),
        )
        .unwrap();

        assert_eq!(copied, bytes);
    }

    #[test]
    fn given_a_signal_when_copying_a_download_then_it_stops_interrupted() {
        let interrupt = Arc::new(Interrupt::default());
        let watch = interrupt.watch();
        interrupt.signalled();
        let mut copied = Vec::new();
        let progress = quiet_terminal().transfer("Downloading", 4);

        let error =
            copy_watching(&mut Cursor::new(b"data"), &mut copied, &progress, &watch).unwrap_err();

        assert_eq!(classify(&error), ErrorKind::Interrupted);
        assert!(copied.is_empty());
    }
}
