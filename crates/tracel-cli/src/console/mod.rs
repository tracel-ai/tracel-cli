//! The Tracel Console: connecting to it with the user's login, asking it about one project,
//! and following a log it keeps.

mod approval;
mod connect;
mod log;
mod login;
mod project;
mod resource;

pub use approval::{approval_instructions, log_in};
pub use connect::{ConnectError, connect, login_needed};
pub use log::{LogFollower, LogPage, LogPosition, LogReader, Numbered};
pub use login::Login;
pub use project::ProjectConsole;
pub use resource::Resource;
