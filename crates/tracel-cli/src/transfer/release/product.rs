use minisign_verify::PublicKey;

use super::platform::Platform;

/// The minisign public keys the Tracel CLI is signed with.
const TRACEL_CLI_KEYS: [&str; 1] = ["RWSfFwFn1BCHEy9CstO+He+1xHMq3SY3BWJKdzjD0aulVcpFcmupKLpd"];

/// A program the Tracel Console serves, under `/v1/<slug>/`, and the keys its releases are
/// signed with. A product with no key is checked against its SHA-256 alone.
pub struct Product {
    slug: &'static str,
    executable: &'static str,
    keys: Vec<PublicKey>,
}

impl Product {
    pub fn new(slug: &'static str, executable: &'static str, keys: Vec<PublicKey>) -> Self {
        Self {
            slug,
            executable,
            keys,
        }
    }

    pub fn tracel_cli() -> Self {
        let keys = TRACEL_CLI_KEYS
            .map(|key| PublicKey::from_base64(key).expect("a key of the Tracel CLI is valid"));
        Self::new("tracel-cli", "tracel", keys.to_vec())
    }

    pub fn slug(&self) -> &str {
        self.slug
    }

    pub fn keys(&self) -> &[PublicKey] {
        &self.keys
    }

    /// The file name of the program on `platform`.
    pub fn executable_name(&self, platform: Platform) -> String {
        platform.executable_name(self.executable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_the_keys_built_into_the_cli_when_making_its_product_then_every_one_is_a_valid_key() {
        let product = Product::tracel_cli();

        assert_eq!(product.keys().len(), TRACEL_CLI_KEYS.len());
    }
}
