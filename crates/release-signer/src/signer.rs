use std::io;

use crate::signature::Signature;

pub trait Signer {
    fn sign(&self, message: &[u8]) -> Result<Signature, SignerError>;
}

#[derive(Debug, thiserror::Error)]
pub enum SignerError {
    #[error("cannot hand the message to `aws`")]
    Message(#[source] io::Error),
    #[error("cannot run `aws`")]
    AwsCliUnavailable(#[source] io::Error),
    #[error("`aws kms sign` failed: {stderr}")]
    AwsCliFailed { stderr: String },
    #[error("KMS did not answer with an Ed25519 signature")]
    MalformedSignature,
}
