use crate::error::{CliError, ErrorKind};

/// An operating system the Tracel Console builds for, named as it names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    Linux,
    Macos,
    Windows,
}

/// A processor architecture the Tracel Console builds for, named as it names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arch {
    X86_64,
    Arm64,
}

/// How an archive of a platform is packed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArchiveFormat {
    TarGz,
    Zip,
}

/// The operating system and architecture a release is built for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Platform {
    pub os: Os,
    pub arch: Arch,
}

const CURRENT_OS: Option<Os> = if cfg!(target_os = "linux") {
    Some(Os::Linux)
} else if cfg!(target_os = "macos") {
    Some(Os::Macos)
} else if cfg!(target_os = "windows") {
    Some(Os::Windows)
} else {
    None
};

const CURRENT_ARCH: Option<Arch> = if cfg!(target_arch = "x86_64") {
    Some(Arch::X86_64)
} else if cfg!(target_arch = "aarch64") {
    Some(Arch::Arm64)
} else {
    None
};

impl Os {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Linux => "linux",
            Self::Macos => "macos",
            Self::Windows => "windows",
        }
    }
}

impl Arch {
    pub const fn name(self) -> &'static str {
        match self {
            Self::X86_64 => "x86_64",
            Self::Arm64 => "arm64",
        }
    }
}

impl Platform {
    /// The platform this executable runs on, when the Tracel Console builds for it.
    pub fn current() -> Result<Self, CliError> {
        match (CURRENT_OS, CURRENT_ARCH) {
            (Some(os), Some(arch)) => Ok(Self { os, arch }),
            _ => Err(CliError::new(
                ErrorKind::Usage,
                "There is no release of tracel for this operating system and architecture.",
            )),
        }
    }

    /// The file name of the program `stem` here: `tracel`, or `tracel.exe` on Windows.
    pub fn executable_name(self, stem: &str) -> String {
        match self.os {
            Os::Windows => format!("{stem}.exe"),
            Os::Linux | Os::Macos => stem.to_string(),
        }
    }

    pub fn archive_format(self) -> ArchiveFormat {
        match self.os {
            Os::Windows => ArchiveFormat::Zip,
            Os::Linux | Os::Macos => ArchiveFormat::TarGz,
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn on(os: Os) -> Platform {
        Platform {
            os,
            arch: Arch::X86_64,
        }
    }

    #[rstest]
    #[case::linux(Os::Linux, "tracel", ArchiveFormat::TarGz)]
    #[case::macos(Os::Macos, "tracel", ArchiveFormat::TarGz)]
    #[case::windows(Os::Windows, "tracel.exe", ArchiveFormat::Zip)]
    fn given_a_platform_when_looking_for_its_program_then_the_name_and_packing_are_its_own(
        #[case] os: Os,
        #[case] executable: &str,
        #[case] format: ArchiveFormat,
    ) {
        let platform = on(os);

        assert_eq!(platform.executable_name("tracel"), executable);
        assert_eq!(platform.archive_format(), format);
    }
}
