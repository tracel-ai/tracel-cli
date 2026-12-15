const LENGTH_BYTES: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signature([u8; LENGTH_BYTES]);

impl Signature {
    pub const LENGTH_BYTES: usize = LENGTH_BYTES;

    pub fn new(bytes: [u8; LENGTH_BYTES]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; LENGTH_BYTES] {
        &self.0
    }
}
