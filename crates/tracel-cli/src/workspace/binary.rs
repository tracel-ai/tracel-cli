use cargo_metadata::Metadata;

use crate::error::{CliError, ErrorKind};

/// A binary target of a workspace package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binary {
    pub package: String,
    pub name: String,
}

/// List the binary targets of the workspace's packages.
pub fn binaries(metadata: &Metadata) -> Vec<Binary> {
    metadata
        .workspace_packages()
        .into_iter()
        .flat_map(|package| {
            package
                .targets
                .iter()
                .filter(|target| target.is_bin())
                .map(|target| Binary {
                    package: package.name.to_string(),
                    name: target.name.clone(),
                })
        })
        .collect()
}

/// Find the binary `--bin <name>` names among `binaries`, with its package.
pub fn find_binary(binaries: &[Binary], name: &str) -> Result<Binary, CliError> {
    if let Some(binary) = binaries.iter().find(|binary| binary.name == name) {
        return Ok(binary.clone());
    }
    let names: Vec<&str> = binaries.iter().map(|binary| binary.name.as_str()).collect();
    Err(CliError::new(
        ErrorKind::Usage,
        format!("No binary '{name}'. Binaries: {}.", names.join(", ")),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_an_unknown_binary_when_finding_it_then_the_error_lists_the_binaries() {
        let binaries = [
            Binary {
                package: "tools".to_string(),
                name: "fmt-data".to_string(),
            },
            Binary {
                package: "trainer".to_string(),
                name: "train".to_string(),
            },
        ];

        let error = find_binary(&binaries, "serve").unwrap_err();

        assert_eq!(error.kind, ErrorKind::Usage);
        assert!(error.to_string().contains("fmt-data, train"), "{error}");
    }
}
