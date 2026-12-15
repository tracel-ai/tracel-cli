use super::*;
use crate::commands::run::remote::queue;
use crate::error::{ErrorKind, classify};
use crate::helpers::{parse_project, require_cargo_workspace};
use crate::test_support::{WorkingFolder, context, parsed};

fn unreadable_tracel_toml() -> WorkingFolder {
    WorkingFolder::cargo_workspace().with_file("tracel.toml", "namespace = = =")
}

fn selection(flag: Option<&str>) -> ProjectSelection {
    ProjectSelection::flagged(flag.map(|flag| parse_project(flag).unwrap()))
}

fn handed_to_the_program(command: &std::process::Command) -> Vec<(String, String)> {
    command
        .get_envs()
        .filter_map(|(name, value)| {
            Some((name.to_str()?.to_string(), value?.to_str()?.to_string()))
        })
        .filter(|(name, _)| name == "TRACEL_NAMESPACE" || name == "TRACEL_PROJECT")
        .collect()
}

#[test]
fn given_an_unreadable_tracel_toml_when_listing_the_jobs_then_it_is_not_read() {
    let folder = unreadable_tracel_toml();

    let error = folder.failure(&["run", "--list"]);

    assert!(
        error.to_string().contains("depends on the `tracel` crate"),
        "{error}"
    );
}

#[test]
fn given_an_unreadable_tracel_toml_when_running_the_program_then_it_is_handed_no_project() {
    let _folder = unreadable_tracel_toml();

    let command = program_command(&["--epochs".into()], &selection(None), &context(&[]));

    assert_eq!(handed_to_the_program(&command), []);
}

#[test]
fn given_a_project_flag_and_an_unreadable_tracel_toml_when_running_the_program_then_it_is_handed_the_flag()
 {
    let _folder = unreadable_tracel_toml();

    let command = program_command(&[], &selection(Some("alice/demo")), &context(&[]));

    assert_eq!(
        handed_to_the_program(&command),
        [
            ("TRACEL_NAMESPACE".to_string(), "alice".to_string()),
            ("TRACEL_PROJECT".to_string(), "demo".to_string()),
        ]
    );
}

#[test]
fn given_an_unreadable_tracel_toml_when_queuing_the_workspace_then_it_needs_the_project() {
    let folder = unreadable_tracel_toml();

    let error = folder.failure(&["run", "--remote", "gpu", "--mode", "source", "--yes"]);

    assert_eq!(classify(&error), ErrorKind::Usage);
    assert!(error.to_string().contains("tracel.toml"), "{error}");
}

#[test]
fn given_an_unreadable_tracel_toml_when_queuing_a_job_then_it_needs_the_project() {
    let _folder = unreadable_tracel_toml();
    let run = RemoteRun {
        group: "gpu",
        command: "train".into(),
        packaging: parsed::<RunJob>(&["run", "--remote", "gpu"]).package,
        confirmation: parsed::<RunJob>(&["run", "--remote", "gpu", "--yes"]).confirmation,
        dry_run: false,
        follow: false,
    };

    let error = queue(
        run,
        &require_cargo_workspace().unwrap(),
        &selection(None),
        &context(&[]),
    )
    .err()
    .unwrap();

    assert!(error.to_string().contains("tracel.toml"), "{error}");
}

#[test]
fn given_an_unreadable_tracel_toml_when_starting_from_an_experiment_then_it_needs_the_project() {
    let _folder = unreadable_tracel_toml();
    let like = parsed::<RunJob>(&["run", "train", "--like", "latest"])
        .like
        .unwrap();

    let error = recorded_input(&selection(None), &like, &context(&[]))
        .err()
        .unwrap();

    assert!(error.to_string().contains("tracel.toml"), "{error}");
}

#[test]
fn given_a_dry_run_when_queuing_outside_a_workspace_then_it_is_not_asked_to_confirm() {
    let folder = WorkingFolder::empty();

    let error = folder.failure(&["run", "--remote", "gpu", "--mode", "source", "--dry-run"]);

    assert_eq!(error.to_string(), "Not in a Cargo workspace.");
}
