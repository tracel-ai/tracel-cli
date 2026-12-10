//! Reading a log the Tracel Console keeps, and following it while it grows.

mod cursor;
mod event;
mod follower;
mod reader;

pub use follower::LogFollower;
pub use reader::{LogPage, LogPosition, LogReader, Numbered};
