//! Handing a secret to the user: into a file only they can read, or onto their screen when
//! they ask for it.

mod delivery;
mod private_file;

pub use delivery::{DeliveredSecret, SecretDelivery};
