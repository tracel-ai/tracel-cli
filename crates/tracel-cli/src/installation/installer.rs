use std::ffi::OsStr;
use std::path::{Component, Path};

use serde::Serialize;

/// Whatever put an executable of `tracel` where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Installer {
    /// The install script of the Tracel Console.
    Tracel,
    Cargo,
    Homebrew,
    Mise,
    Nix,
    Unknown,
}

impl Installer {
    /// Guess who installed the program at `executable`, which is not one the install script
    /// installed, from where it lives. `cargo_home` is where `cargo install` puts programs,
    /// when the environment names it.
    pub fn of(executable: &Path, cargo_home: Option<&Path>) -> Self {
        let folders: Vec<&OsStr> = executable
            .components()
            .filter_map(|component| match component {
                Component::Normal(folder) => Some(folder),
                _ => None,
            })
            .collect();
        let within = |names: &[&str]| {
            folders
                .windows(names.len())
                .any(|run| run.iter().zip(names).all(|(folder, name)| folder == name))
        };
        match () {
            _ if cargo_home.is_some_and(|home| executable.starts_with(home.join("bin"))) => {
                Self::Cargo
            }
            _ if within(&[".cargo", "bin"]) => Self::Cargo,
            _ if within(&["Cellar"]) => Self::Homebrew,
            _ if within(&["mise", "installs"]) => Self::Mise,
            _ if executable.starts_with("/nix/store") => Self::Nix,
            _ => Self::Unknown,
        }
    }

    /// How it is written in a sentence.
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Tracel => "The install script",
            Self::Cargo => "cargo",
            Self::Homebrew => "Homebrew",
            Self::Mise => "mise",
            Self::Nix => "Nix",
            Self::Unknown => "Another tool",
        }
    }

    /// The command that updates a `tracel` it installed, when it has one.
    pub fn update_command(self) -> Option<&'static str> {
        match self {
            Self::Cargo => Some("cargo install tracel-cli"),
            Self::Homebrew => Some("brew upgrade tracel"),
            Self::Mise => Some("mise upgrade github:tracel-ai/tracel-cli"),
            Self::Tracel | Self::Nix | Self::Unknown => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::cargo("/home/ada/.cargo/bin/tracel", Installer::Cargo)]
    #[case::homebrew_on_macos("/opt/homebrew/Cellar/tracel/0.9.0/bin/tracel", Installer::Homebrew)]
    #[case::homebrew_on_linux(
        "/home/linuxbrew/.linuxbrew/Cellar/tracel/0.9.0/bin/tracel",
        Installer::Homebrew
    )]
    #[case::mise(
        "/home/ada/.local/share/mise/installs/github-tracel-ai-tracel-cli/0.9.0/tracel",
        Installer::Mise
    )]
    #[case::nix("/nix/store/3k9-tracel-0.9.0/bin/tracel", Installer::Nix)]
    #[case::copied_by_hand("/usr/local/bin/tracel", Installer::Unknown)]
    #[case::in_a_project("/home/ada/Work/tracel/target/debug/tracel", Installer::Unknown)]
    fn given_where_a_program_lives_when_guessing_who_installed_it_then_the_folder_gives_it_away(
        #[case] executable: &str,
        #[case] installer: Installer,
    ) {
        assert_eq!(Installer::of(Path::new(executable), None), installer);
    }

    #[test]
    fn given_a_cargo_home_elsewhere_when_guessing_who_installed_a_program_in_it_then_it_was_cargo()
    {
        let executable = Path::new("/opt/rust/cargo/bin/tracel");

        let installer = Installer::of(executable, Some(Path::new("/opt/rust/cargo")));

        assert_eq!(installer, Installer::Cargo);
    }

    #[test]
    fn given_a_folder_that_only_looks_like_cargos_when_guessing_then_it_is_not() {
        let executable = Path::new("/home/ada/cargo/bin/tracel");

        let installer = Installer::of(executable, Some(Path::new("/opt/rust/cargo")));

        assert_eq!(installer, Installer::Unknown);
    }
}
