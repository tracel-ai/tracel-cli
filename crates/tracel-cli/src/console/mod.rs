//! The Tracel Console: connecting to it with the user's login, asking it about one project,
//! saying when it has none, creating one, and following a log it keeps.

mod approval;
mod connect;
mod log;
mod login;
mod missing_project;
mod new_project;
mod page;
mod project;
mod resource;
mod user_agent;

pub use approval::{approval_instructions, log_in};
pub use connect::{ConnectError, connect, login_needed};
pub use log::{LogFollower, LogPage, LogPosition, LogReader, Numbered};
pub use login::Login;
pub use missing_project::{list_projects_hint, missing_project};
pub use new_project::{Owner, validate_project_name};
pub use page::{listed_page, page_request};
pub use project::ProjectConsole;
pub use resource::Resource;
pub use user_agent::user_agent;
