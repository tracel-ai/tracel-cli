use rstest::rstest;

use crate::error::{ErrorKind, ErrorReport, classify};
use crate::test_support::WorkingFolder;

#[rstest]
#[case::flags_before_the_workspace(
    &["package", "--mode", "source", "--target", "x86_64-unknown-linux-gnu"],
    false,
    ErrorKind::Usage,
    "--target is only valid with --mode binary."
)]
#[case::workspace_before_the_project(
    &["package", "--mode", "source", "--project", "alice/demo"],
    false,
    ErrorKind::Usage,
    "Not in a Cargo workspace."
)]
#[case::project_before_the_login(
    &["package", "--mode", "source"],
    true,
    ErrorKind::NotFound,
    "No project here."
)]
#[case::login_last(
    &["package", "--mode", "source", "--project", "alice/demo"],
    true,
    ErrorKind::NotAuthenticated,
    "Not logged in."
)]
fn given_several_things_missing_when_packaging_then_it_stops_on_the_first_it_needs(
    #[case] args: &[&str],
    #[case] in_a_workspace: bool,
    #[case] kind: ErrorKind,
    #[case] message: &str,
) {
    let folder = if in_a_workspace {
        WorkingFolder::cargo_workspace()
    } else {
        WorkingFolder::empty()
    };

    let error = folder.failure(args);

    assert_eq!(classify(&error), kind);
    assert_eq!(ErrorReport::new(&error).message, message);
}
