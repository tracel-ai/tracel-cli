use std::cell::Cell;
use std::path::Path;
use std::process::{Command, Stdio};
use std::rc::Rc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signer as _, SigningKey};

use crate::key_id::KeyId;
use crate::signature::Signature;
use crate::signer::{Signer, SignerError};

const SEED: [u8; 32] = [7; 32];
const KEY_ID: &str = "0123456789abcdef";
const MINISIGN: &str = "minisign";
const LEGACY_FORMAT_PREFIX: &[u8] = b"Ed";

pub struct LocalKeySigner {
    key: SigningKey,
    calls: Rc<Cell<usize>>,
    refuses_from_call: Option<usize>,
}

impl LocalKeySigner {
    pub fn new() -> Self {
        Self {
            key: SigningKey::from_bytes(&SEED),
            calls: Rc::default(),
            refuses_from_call: None,
        }
    }

    pub fn refusing_from_call(mut self, call: usize) -> Self {
        self.refuses_from_call = Some(call);
        self
    }

    pub fn calls(&self) -> Rc<Cell<usize>> {
        Rc::clone(&self.calls)
    }
}

impl Signer for LocalKeySigner {
    fn sign(&self, message: &[u8]) -> Result<Signature, SignerError> {
        let call = self.calls.get();
        self.calls.set(call + 1);
        if self.refuses_from_call.is_some_and(|first| call >= first) {
            return Err(SignerError::AwsCliFailed {
                stderr: "AccessDeniedException".to_owned(),
            });
        }

        Ok(Signature::new(self.key.sign(message).to_bytes()))
    }
}

pub fn key_id() -> KeyId {
    KEY_ID.parse().unwrap()
}

pub fn minisign_accepts(archive: &Path, signature: &Path) -> bool {
    Command::new(MINISIGN)
        .args(["-V", "-P", &public_key()])
        .arg("-m")
        .arg(archive)
        .arg("-x")
        .arg(signature)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .expect("minisign must be installed to run these tests")
        .success()
}

fn public_key() -> String {
    let verifying_key = SigningKey::from_bytes(&SEED).verifying_key();

    STANDARD.encode(
        [
            LEGACY_FORMAT_PREFIX,
            key_id().as_bytes(),
            verifying_key.as_bytes(),
        ]
        .concat(),
    )
}
