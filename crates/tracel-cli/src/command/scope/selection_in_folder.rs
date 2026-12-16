use super::{NoFlags, ProjectSelection, Scope, ScopeFlags};
use crate::error::{ErrorKind, ErrorReport, classify};
use crate::test_support::{WorkingFolder, context, suggested};
use crate::workspace::ProjectSource;

const UNREADABLE: &str = "namespace = = =";

fn selection() -> ProjectSelection {
    ProjectSelection::resolve(&ScopeFlags::default(), NoFlags).unwrap()
}

#[test]
fn given_no_project_anywhere_when_asking_for_it_if_there_is_one_then_there_is_none() {
    let _folder = WorkingFolder::cargo_workspace();

    let project = selection().optional();

    assert!(project.unwrap().is_none());
}

#[test]
fn given_no_project_anywhere_when_requiring_it_then_it_is_not_found() {
    let _folder = WorkingFolder::cargo_workspace();

    let error = selection().required(&context(&[])).err().unwrap();

    assert_eq!(classify(&error), ErrorKind::NotFound);
}

#[test]
fn given_an_unreadable_tracel_toml_when_asking_for_the_project_if_there_is_one_then_it_fails() {
    let _folder = WorkingFolder::cargo_workspace().with_file("tracel.toml", UNREADABLE);

    let error = selection().optional().err().unwrap();

    assert_eq!(classify(&error), ErrorKind::Usage);
    assert!(error.to_string().contains("tracel.toml"), "{error}");
}

#[test]
fn given_a_linked_workspace_when_requiring_the_project_then_tracel_toml_selects_it() {
    let _folder = WorkingFolder::cargo_workspace()
        .with_file("tracel.toml", "namespace = \"alice\"\nproject = \"demo\"\n");

    let project = selection().required(&context(&[])).unwrap();

    assert_eq!(project.to_string(), "alice/demo");
    assert_eq!(project.source, ProjectSource::TracelToml);
}

#[test]
fn given_an_unreadable_tracel_toml_when_naming_the_header_then_it_names_no_project() {
    let _folder = WorkingFolder::cargo_workspace().with_file("tracel.toml", UNREADABLE);

    let header = selection().project();

    assert_eq!(header, None);
}

#[test]
fn given_no_project_anywhere_when_requiring_it_then_the_hint_links_where_the_command_works() {
    let _folder = WorkingFolder::cargo_workspace();
    let context = context(&["-C", "training", "--dev"]);

    let error = selection().required(&context).err().unwrap();

    let hint = ErrorReport::new(&error).hint.unwrap();
    assert_eq!(
        hint,
        "Run `tracel link -C training --dev`, or pass --project <namespace>/<name>."
    );
    suggested(hint);
}
