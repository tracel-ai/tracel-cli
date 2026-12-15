use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Command;

/// Start a cargo command, with the cargo `CARGO` names when it is set.
pub fn cargo_command() -> Command {
    Command::new(std::env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo")))
}

/// Find the manifest of the Cargo workspace around the current directory.
pub fn locate_manifest() -> Option<PathBuf> {
    let output = cargo_command()
        .args(["locate-project", "--workspace", "--message-format", "plain"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let path = String::from_utf8(output.stdout).ok()?;
    Some(PathBuf::from(path.trim_end_matches(['\r', '\n'])))
}
