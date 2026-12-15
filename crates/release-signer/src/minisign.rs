use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use blake2::{Blake2b512, Digest};

use crate::key_id::KeyId;
use crate::signer::{Signer, SignerError};

const PREHASHED_ED25519: &[u8] = b"ED";
const UNTRUSTED_COMMENT: &str = "signature from the Tracel release signing key";

pub struct MinisignSigner<S> {
    signer: S,
    key_id: KeyId,
}

impl<S: Signer> MinisignSigner<S> {
    pub fn new(signer: S, key_id: KeyId) -> Self {
        Self { signer, key_id }
    }

    pub fn sign(&self, archive: &[u8], trusted_comment: &str) -> Result<String, SignerError> {
        let signature = self.signer.sign(&Blake2b512::digest(archive))?;
        let global_signature = self
            .signer
            .sign(&[signature.as_bytes(), trusted_comment.as_bytes()].concat())?;
        let signature_line = STANDARD.encode(
            [
                PREHASHED_ED25519,
                self.key_id.as_bytes(),
                signature.as_bytes(),
            ]
            .concat(),
        );
        let global_signature_line = STANDARD.encode(global_signature.as_bytes());

        Ok(format!(
            "untrusted comment: {UNTRUSTED_COMMENT}\n\
             {signature_line}\n\
             trusted comment: {trusted_comment}\n\
             {global_signature_line}\n"
        ))
    }
}

#[cfg(test)]
mod tests;
