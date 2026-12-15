mod aws_kms_signer;
mod key_id;
mod minisign;
mod platform;
mod release;
mod signature;
mod signer;
#[cfg(test)]
mod test_support;
mod version;

use std::path::PathBuf;

use clap::Parser;

use crate::aws_kms_signer::AwsKmsSigner;
use crate::key_id::KeyId;
use crate::release::ReleaseSigner;
use crate::version::ReleaseVersion;

/// Signs the six release archives of the Tracel CLI with a minisign signature each.
///
/// Every signature is made before any file is written, so a signing error
/// leaves the directory without signatures. A write that fails partway can
/// leave the signatures written before it.
#[derive(Parser)]
struct Arguments {
    /// Directory holding the six archives
    #[arg(long)]
    directory: PathBuf,
    /// Release tag, such as v0.8.0
    #[arg(long)]
    version: ReleaseVersion,
    /// ARN of the KMS key that signs
    #[arg(long)]
    key_arn: String,
    /// Minisign key id of that key, as 16 hexadecimal digits
    #[arg(long)]
    key_id: KeyId,
}

fn main() -> anyhow::Result<()> {
    let arguments = Arguments::parse();
    let signer = ReleaseSigner::new(AwsKmsSigner::new(arguments.key_arn), arguments.key_id);

    for signature in signer.sign(&arguments.directory, &arguments.version)? {
        println!("{}", signature.display());
    }

    Ok(())
}
