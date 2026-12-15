use std::ffi::OsString;

/// What `tracel` was started with, as a command reads it before its arguments are parsed.
pub struct CommandLine<'a> {
    /// Every argument, the program's name first.
    pub arguments: &'a [OsString],
    /// The arguments that every command takes.
    pub global: &'a [clap::Arg],
}
