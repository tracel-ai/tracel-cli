use std::io::Write;
use std::process::Command;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use tempfile::NamedTempFile;

use crate::signature::Signature;
use crate::signer::{Signer, SignerError};

const AWS_CLI: &str = "aws";
const PAGER_VARIABLE: &str = "AWS_PAGER";
const RAW_ED25519: [&str; 6] = [
    "kms",
    "sign",
    "--message-type",
    "RAW",
    "--signing-algorithm",
    "ED25519_SHA_512",
];
const SIGNATURE_AS_TEXT: [&str; 4] = ["--query", "Signature", "--output", "text"];

pub struct AwsKmsSigner {
    key_arn: String,
}

impl AwsKmsSigner {
    pub fn new(key_arn: String) -> Self {
        Self { key_arn }
    }
}

impl Signer for AwsKmsSigner {
    fn sign(&self, message: &[u8]) -> Result<Signature, SignerError> {
        let mut message_file = NamedTempFile::new().map_err(SignerError::Message)?;
        message_file
            .write_all(message)
            .map_err(SignerError::Message)?;

        let output = Command::new(AWS_CLI)
            .args(RAW_ED25519)
            .args(SIGNATURE_AS_TEXT)
            .arg("--key-id")
            .arg(&self.key_arn)
            .arg("--message")
            .arg(format!("fileb://{}", message_file.path().display()))
            .env(PAGER_VARIABLE, "")
            .output()
            .map_err(SignerError::AwsCliUnavailable)?;

        if !output.status.success() {
            return Err(SignerError::AwsCliFailed {
                stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            });
        }

        decode_signature(&output.stdout)
    }
}

fn decode_signature(text: &[u8]) -> Result<Signature, SignerError> {
    let bytes = STANDARD
        .decode(text.trim_ascii())
        .map_err(|_| SignerError::MalformedSignature)?;
    let bytes: [u8; Signature::LENGTH_BYTES] = bytes
        .try_into()
        .map_err(|_| SignerError::MalformedSignature)?;

    Ok(Signature::new(bytes))
}
