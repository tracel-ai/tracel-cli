use serde_json::Value;

use crate::error::{CliError, ErrorKind};

/// Read `--metadata`, which must be a JSON object.
pub fn parse_metadata(value: &str) -> Result<Value, CliError> {
    let metadata: Value = serde_json::from_str(value).map_err(|error| {
        CliError::new(ErrorKind::Usage, format!("--metadata isn't JSON: {error}"))
    })?;
    if !metadata.is_object() {
        return Err(CliError::new(
            ErrorKind::Usage,
            "--metadata must be a JSON object.",
        ));
    }
    Ok(metadata)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[test]
    fn given_a_json_object_when_parsing_metadata_then_it_is_the_metadata() {
        let metadata = parse_metadata(r#"{"format": "bin"}"#).unwrap();

        assert_eq!(metadata, serde_json::json!({"format": "bin"}));
    }

    #[rstest]
    #[case::array("[]")]
    #[case::number("1")]
    #[case::null("null")]
    fn given_json_that_is_not_an_object_when_parsing_metadata_then_it_must_be_an_object(
        #[case] value: &str,
    ) {
        let error = parse_metadata(value).unwrap_err();

        assert_eq!(error.kind, ErrorKind::Usage);
        let message = error.to_string();
        assert!(message.contains("JSON object"), "{message}");
    }

    #[test]
    fn given_text_that_is_not_json_when_parsing_metadata_then_it_says_so() {
        let error = parse_metadata("{format: bin}").unwrap_err();

        assert_eq!(error.kind, ErrorKind::Usage);
        let message = error.to_string();
        assert!(message.contains("isn't JSON"), "{message}");
    }
}
