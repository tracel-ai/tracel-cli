use serde_json::Value;

/// The files an artifact's manifest lists.
pub fn files(manifest: &Value) -> Option<&Vec<Value>> {
    manifest.get("files").and_then(Value::as_array)
}

/// The size and checksum the manifest gives for the file at `rel_path`, when it does.
pub fn integrity(manifest: &Value, rel_path: &str) -> (Option<u64>, Option<String>) {
    let file = files(manifest).and_then(|files| {
        files
            .iter()
            .find(|file| file.get("rel_path").and_then(Value::as_str) == Some(rel_path))
    });
    match file {
        Some(file) => (
            file.get("size_bytes").and_then(Value::as_u64),
            file.get("checksum")
                .and_then(Value::as_str)
                .map(str::to_owned),
        ),
        None => (None, None),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn given_a_manifest_entry_for_a_file_when_reading_its_integrity_then_it_has_its_size_and_checksum()
     {
        let manifest =
            json!({"files": [{"rel_path": "weights.bin", "size_bytes": 7, "checksum": "abc"}]});

        let integrity = integrity(&manifest, "weights.bin");

        assert_eq!(integrity, (Some(7), Some("abc".to_string())));
    }

    #[test]
    fn given_a_file_the_manifest_does_not_list_when_reading_its_integrity_then_there_is_none() {
        let manifest = json!({"files": [{"rel_path": "weights.bin", "size_bytes": 7}]});

        let integrity = integrity(&manifest, "config.json");

        assert_eq!(integrity, (None, None));
    }
}
