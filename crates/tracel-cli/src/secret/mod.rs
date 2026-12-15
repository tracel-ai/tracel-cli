//! Handing a secret to the user: into a file only they can read, or onto their screen when
//! they ask for it.

mod delivered;
mod delivery;
mod private_file;
mod staged;

pub use delivered::DeliveredSecret;
pub use delivery::SecretDelivery;
