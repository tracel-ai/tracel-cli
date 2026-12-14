//! Where a download may put its files.

use std::path::{Component, Path};

use crate::error::{CliError, ErrorKind};

/// Fail unless `rel_path` is a plain relative path that stays inside its directory.
pub fn validate_rel_path(rel_path: &str) -> anyhow::Result<()> {
    let path = Path::new(rel_path);
    let windows_prefix = rel_path.as_bytes().get(1) == Some(&b':');
    if rel_path.is_empty()
        || rel_path.contains(['\\', '\0'])
        || windows_prefix
        || rel_path.split('/').any(|part| part == ".")
        || !path
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
    {
        anyhow::bail!("Unsafe download path '{rel_path}'.");
    }
    Ok(())
}

/// Fail unless `directory`, which the user chose, can hold a download.
pub fn require_directory(directory: &Path) -> Result<(), CliError> {
    if directory.as_os_str().is_empty() || (directory.exists() && !directory.is_dir()) {
        return Err(CliError::new(
            ErrorKind::Usage,
            format!("'{}' isn't a directory.", directory.display()),
        ));
    }
    Ok(())
}

/// Fail unless `name`, which says what `what` is, can name the directory a download goes
/// into when the user chose none. `what` is such as "Model name".
pub fn require_plain_name(what: &str, name: &str) -> Result<(), CliError> {
    if validate_rel_path(name).is_err() || Path::new(name).components().count() != 1 {
        return Err(CliError::new(
            ErrorKind::Usage,
            format!("{what} '{name}' needs an explicit destination directory."),
        )
        .with_hint("Pass --directory <DIR>."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::ErrorReport;

    #[rstest]
    #[case::file("weights.bin")]
    #[case::nested("nested/weights.bin")]
    fn given_a_relative_path_when_validating_it_then_it_is_safe(#[case] rel_path: &str) {
        let validated = validate_rel_path(rel_path);

        assert!(validated.is_ok());
    }

    #[rstest]
    #[case::empty("")]
    #[case::current_directory("./a")]
    #[case::parent("../a")]
    #[case::inner_parent("a/../b")]
    #[case::absolute("/a")]
    #[case::windows_drive("C:a")]
    #[case::backslash(r"a\b")]
    #[case::nul("a\0b")]
    fn given_a_path_that_can_leave_its_directory_when_validating_it_then_it_is_refused(
        #[case] rel_path: &str,
    ) {
        let validated = validate_rel_path(rel_path);

        assert!(validated.is_err());
    }

    #[test]
    fn given_a_plain_name_when_naming_a_download_directory_then_it_is_accepted() {
        let required = require_plain_name("Model name", "weights");

        assert!(required.is_ok());
    }

    #[rstest]
    #[case::nested("team/weights")]
    #[case::parent("../weights")]
    #[case::absolute("/weights")]
    fn given_a_name_that_is_not_one_plain_directory_when_naming_a_download_directory_then_one_must_be_passed(
        #[case] name: &str,
    ) {
        let error = anyhow::Error::new(require_plain_name("Model name", name).unwrap_err());

        let report = ErrorReport::new(&error);
        assert!(report.message.starts_with("Model name '"), "{error}");
        assert!(report.hint.unwrap().contains("--directory"));
    }

    #[test]
    fn given_an_existing_directory_when_requiring_a_directory_then_it_is_accepted() {
        let directory = tempfile::tempdir().unwrap();

        let required = require_directory(directory.path());

        assert!(required.is_ok());
    }

    #[test]
    fn given_a_directory_that_does_not_exist_yet_when_requiring_a_directory_then_it_is_accepted() {
        let parent = tempfile::tempdir().unwrap();

        let required = require_directory(&parent.path().join("weights"));

        assert!(required.is_ok());
    }

    #[test]
    fn given_a_file_when_requiring_a_directory_then_it_is_a_usage_error() {
        let parent = tempfile::tempdir().unwrap();
        let file = parent.path().join("weights.bin");
        std::fs::write(&file, b"weights").unwrap();

        let error = require_directory(&file).unwrap_err();

        assert_eq!(error.kind, ErrorKind::Usage);
    }

    #[test]
    fn given_an_empty_path_when_requiring_a_directory_then_it_is_a_usage_error() {
        let error = require_directory(Path::new("")).unwrap_err();

        assert_eq!(error.kind, ErrorKind::Usage);
    }
}
