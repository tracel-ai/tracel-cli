use std::fmt;
use std::io::{self, Write};
use std::path::PathBuf;

use serde::Serialize;

use crate::context::CliContext;
use crate::ui::{Human, Render};

/// Where a secret went. As JSON it holds the path of the file, and the secret only when the
/// user asked to see it.
#[derive(Serialize)]
pub struct DeliveredSecret {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret_file: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret: Option<String>,
}

impl DeliveredSecret {
    /// Print the secret the user asked to see, for a command that is about to fail without
    /// returning it, and say whether it was printed.
    pub fn print(&self, context: &CliContext) -> bool {
        self.secret.is_some() && context.output().event(self).is_ok()
    }
}

/// As text it is the secret, when the user asked to see it.
impl Render for DeliveredSecret {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        match &self.secret {
            Some(secret) => writeln!(out, "{secret}"),
            None => Ok(()),
        }
    }
}

/// Redacts the secret.
impl fmt::Debug for DeliveredSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeliveredSecret")
            .field("secret_file", &self.secret_file)
            .field("secret", &self.secret.as_ref().map(|_| "[REDACTED]"))
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_a_delivered_secret_when_printing_it_for_debugging_then_the_secret_is_redacted() {
        let delivered = DeliveredSecret {
            secret_file: None,
            secret: Some("tcl_ck_k3x9Qm2v7B4n8C1z6W5x0R3t9Y2u7I4o1".into()),
        };

        let printed = format!("{delivered:?}");

        assert!(!printed.contains("tcl_ck"), "{printed}");
    }
}
