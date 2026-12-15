use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperatingSystem {
    Linux,
    MacOs,
    Windows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Architecture {
    X86_64,
    Arm64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Platform {
    pub os: OperatingSystem,
    pub arch: Architecture,
}

impl Platform {
    pub const ALL: [Platform; 6] = [
        Platform {
            os: OperatingSystem::Linux,
            arch: Architecture::X86_64,
        },
        Platform {
            os: OperatingSystem::Linux,
            arch: Architecture::Arm64,
        },
        Platform {
            os: OperatingSystem::MacOs,
            arch: Architecture::X86_64,
        },
        Platform {
            os: OperatingSystem::MacOs,
            arch: Architecture::Arm64,
        },
        Platform {
            os: OperatingSystem::Windows,
            arch: Architecture::X86_64,
        },
        Platform {
            os: OperatingSystem::Windows,
            arch: Architecture::Arm64,
        },
    ];
}

impl OperatingSystem {
    pub fn archive_extension(self) -> &'static str {
        match self {
            OperatingSystem::Windows => "zip",
            OperatingSystem::Linux | OperatingSystem::MacOs => "tar.gz",
        }
    }
}

impl fmt::Display for OperatingSystem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            OperatingSystem::Linux => "linux",
            OperatingSystem::MacOs => "macos",
            OperatingSystem::Windows => "windows",
        })
    }
}

impl fmt::Display for Architecture {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Architecture::X86_64 => "x86_64",
            Architecture::Arm64 => "arm64",
        })
    }
}
