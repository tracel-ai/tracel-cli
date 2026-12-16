use rstest::rstest;

use super::linked_project_to_keep;
use crate::test_support::WorkingFolder;

const LINKED: &str = "namespace = \"alice\"\nproject = \"demo\"\n";
const UNREADABLE: &str = "namespace = = =";

#[rstest]
#[case::linked(LINKED, false, Some("alice/demo"))]
#[case::linked_with_force(LINKED, true, None)]
#[case::unreadable(UNREADABLE, false, None)]
fn given_a_tracel_toml_when_asking_which_link_init_keeps_then_only_a_readable_one_without_force_stays(
    #[case] contents: &str,
    #[case] force: bool,
    #[case] kept: Option<&str>,
) {
    let _folder = WorkingFolder::cargo_workspace().with_file("tracel.toml", contents);

    let linked = linked_project_to_keep(force).unwrap();

    let linked = linked.map(|workspace| workspace.get_project().to_string());
    assert_eq!(linked.as_deref(), kept);
}
