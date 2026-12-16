use std::io;
use std::path::Path;

/// Give `to` the owner and mode of `from`, so that replacing a file, maybe with sudo or
/// under another umask, keeps who can read and run it.
#[cfg(unix)]
pub fn keep_access(from: &Path, to: &Path) -> io::Result<()> {
    use std::fs;
    use std::os::unix::fs::{MetadataExt, PermissionsExt, chown};

    let metadata = fs::metadata(from)?;
    // Only the superuser can give a file away, and anyone else's stays their own.
    let _ = chown(to, Some(metadata.uid()), Some(metadata.gid()));
    fs::set_permissions(to, fs::Permissions::from_mode(metadata.mode() & 0o777))
}

#[cfg(not(unix))]
pub fn keep_access(_: &Path, _: &Path) -> io::Result<()> {
    Ok(())
}
