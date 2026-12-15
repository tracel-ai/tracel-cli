//! The Tracel Console: connecting to it with the user's login, asking it about one project,
//! creating one, and following a log it keeps.

mod approval;
mod connect;
mod log;
mod login;
mod new_project;
mod project;
mod resource;
mod user_agent;

pub use approval::{approval_instructions, log_in};
pub use connect::{ConnectError, connect, login_needed};
pub use log::{LogFollower, LogPage, LogPosition, LogReader, Numbered};
pub use login::Login;
pub use new_project::{Owner, validate_project_name};
pub use project::ProjectConsole;
pub use resource::Resource;
