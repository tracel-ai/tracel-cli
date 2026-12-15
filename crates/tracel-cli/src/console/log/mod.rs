//! Reading a log the Tracel Console keeps, and following it while it grows.

mod cursor;
mod event;
mod follower;
mod page;
mod position;
mod reader;

pub use follower::LogFollower;
pub use page::{LogPage, Numbered};
pub use position::LogPosition;
pub use reader::LogReader;
