//! Which project a command is about: the one `--project` names, the environment, or
//! `tracel.toml`.

use std::fmt::Display;
use std::path::Path;

use serde::Serialize;

use super::cargo::locate_manifest;
use super::tracel_toml::{TracelProject, TracelToml};
use crate::error::{CliError, ErrorKind};

/// Read a `--project` value, which is `<namespace>/<name>`.
pub fn parse_project(value: &str) -> Result<TracelProject, CliError> {
    if let Some((namespace, project)) = value.split_once('/')
        && !namespace.is_empty()
        && !project.is_empty()
        && !project.contains('/')
    {
        return Ok(TracelProject {
            namespace: namespace.to_owned(),
            name: project.to_owned(),
        });
    }

    Err(CliError::new(
        ErrorKind::Usage,
        format!("--project needs <namespace>/<name>, not '{value}'."),
    ))
}

/// Read a project that a command takes as its argument, `<namespace>/<name>`.
pub fn parse_project_argument(value: &str) -> Result<TracelProject, CliError> {
    parse_project(value).map_err(|_| {
        CliError::new(
            ErrorKind::Usage,
            format!("A project is named <namespace>/<name>, not '{value}'."),
        )
    })
}

/// What named the project a command is about.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub enum ProjectSource {
    #[serde(rename = "flag")]
    Flag,
    #[serde(rename = "env")]
    Env,
    #[serde(rename = "tracel.toml")]
    TracelToml,
}

impl Display for ProjectSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Flag => "--project",
            Self::Env => "TRACEL_NAMESPACE or TRACEL_PROJECT",
            Self::TracelToml => "tracel.toml",
        })
    }
}

/// A project, and what named it.
#[derive(Debug)]
pub struct ResolvedProject {
    pub project: TracelProject,
    pub source: ProjectSource,
}

/// Find the project `flag` names, else the one TRACEL_NAMESPACE and TRACEL_PROJECT
/// name, else `tracel.toml`'s. The variables each override their key. `None` when nothing
/// names one.
pub fn resolve_project(flag: Option<&TracelProject>) -> anyhow::Result<Option<ResolvedProject>> {
    resolve_project_from(
        flag,
        std::env::var("TRACEL_NAMESPACE").ok(),
        std::env::var("TRACEL_PROJECT").ok(),
        || {
            let manifest_path = locate_manifest();
            match manifest_path.as_deref().and_then(Path::parent) {
                Some(workspace_root) => Ok(read_tracel_toml(workspace_root)?),
                None => Ok(TracelToml::default()),
            }
        },
    )
}

/// Read the `tracel.toml` of `workspace_root`, empty when there is none.
fn read_tracel_toml(workspace_root: &Path) -> Result<TracelToml, CliError> {
    TracelToml::load(workspace_root)
        .map(Option::unwrap_or_default)
        .map_err(|error| {
            CliError::new(
                ErrorKind::Usage,
                format!(
                    "Can't read '{}': {error}",
                    TracelProject::path(workspace_root).display()
                ),
            )
        })
}

fn resolve_project_from(
    flag: Option<&TracelProject>,
    namespace: Option<String>,
    project: Option<String>,
    load_config: impl FnOnce() -> anyhow::Result<TracelToml>,
) -> anyhow::Result<Option<ResolvedProject>> {
    if let Some(project) = flag {
        return Ok(Some(ResolvedProject {
            project: project.clone(),
            source: ProjectSource::Flag,
        }));
    }

    let source = if namespace.is_some() || project.is_some() {
        ProjectSource::Env
    } else {
        ProjectSource::TracelToml
    };
    let config = if namespace.is_some() && project.is_some() {
        TracelToml::default()
    } else {
        load_config()?
    };

    let (Some(namespace), Some(name)) =
        (namespace.or(config.namespace), project.or(config.project))
    else {
        return Ok(None);
    };
    Ok(Some(ResolvedProject {
        project: TracelProject { namespace, name },
        source,
    }))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn tracel_toml(namespace: Option<&str>, project: Option<&str>) -> TracelToml {
        TracelToml {
            namespace: namespace.map(str::to_string),
            project: project.map(str::to_string),
        }
    }

    #[test]
    fn given_a_value_that_is_not_namespace_slash_name_when_reading_a_project_argument_then_the_error_names_it()
     {
        let error = parse_project_argument("demo").unwrap_err();

        assert_eq!(error.kind, ErrorKind::Usage);
        assert!(error.to_string().contains("'demo'"), "{error}");
        assert!(!error.to_string().contains("--project"), "{error}");
    }

    fn unread() -> anyhow::Result<TracelToml> {
        panic!("tracel.toml was read")
    }

    #[test]
    fn given_a_namespace_and_a_name_when_parsing_a_project_then_it_has_both() {
        let project = parse_project("alice/demo").unwrap();

        assert_eq!(project.namespace, "alice");
        assert_eq!(project.name, "demo");
    }

    #[rstest]
    #[case::empty("")]
    #[case::no_slash("alice")]
    #[case::no_namespace("/demo")]
    #[case::no_name("alice/")]
    #[case::extra_part("alice/demo/extra")]
    fn given_a_value_that_is_not_namespace_slash_name_when_parsing_a_project_then_it_is_a_usage_error(
        #[case] value: &str,
    ) {
        let error = parse_project(value).unwrap_err();

        assert_eq!(error.kind, ErrorKind::Usage);
        assert!(error.to_string().contains(&format!("'{value}'")), "{error}");
    }

    #[test]
    fn given_a_project_flag_when_resolving_the_project_then_the_flag_wins() {
        let flag = parse_project("alice/demo").unwrap();

        let resolved =
            resolve_project_from(Some(&flag), Some("env".into()), Some("env".into()), unread)
                .unwrap()
                .unwrap();

        assert_eq!(resolved.project.to_string(), "alice/demo");
        assert_eq!(resolved.source, ProjectSource::Flag);
    }

    #[test]
    fn given_both_variables_when_resolving_the_project_then_they_name_it_without_tracel_toml() {
        let resolved =
            resolve_project_from(None, Some("alice".into()), Some("demo".into()), unread)
                .unwrap()
                .unwrap();

        assert_eq!(resolved.project.to_string(), "alice/demo");
        assert_eq!(resolved.source, ProjectSource::Env);
    }

    #[test]
    fn given_no_flag_or_variable_when_resolving_the_project_then_tracel_toml_names_it() {
        let resolved = resolve_project_from(None, None, None, || {
            Ok(tracel_toml(Some("alice"), Some("demo")))
        })
        .unwrap()
        .unwrap();

        assert_eq!(resolved.project.to_string(), "alice/demo");
        assert_eq!(resolved.source, ProjectSource::TracelToml);
    }

    #[test]
    fn given_only_tracel_namespace_when_resolving_the_project_then_it_overrides_tracel_toml_namespace()
     {
        let resolved = resolve_project_from(None, Some("team".into()), None, || {
            Ok(tracel_toml(Some("alice"), Some("demo")))
        })
        .unwrap()
        .unwrap();

        assert_eq!(resolved.project.to_string(), "team/demo");
        assert_eq!(resolved.source, ProjectSource::Env);
    }

    #[test]
    fn given_no_project_anywhere_when_resolving_the_project_then_there_is_none() {
        let resolved = resolve_project_from(None, None, None, || Ok(tracel_toml(None, None)));

        assert!(resolved.unwrap().is_none());
    }
}
