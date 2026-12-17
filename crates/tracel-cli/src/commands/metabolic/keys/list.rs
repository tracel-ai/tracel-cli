use std::io;

use chrono::Utc;
use clap::Args;

use super::cluster_key::ClusterKey;
use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::context::CliContext;
use crate::ui::{Human, Listed, Render, Table, list_summary, when};

/// List the cluster's keys, revoked ones included
#[derive(Args, Debug)]
pub struct ListKeys;

impl Command for ListKeys {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str = "The cluster's keys in `items` with their `total`, each with its `id`, `name`, `display_prefix`, `created_by`, `created_at`, `expires_at`, `revoked_at` and `status` (`active`, `expired` or `revoked`).";
    type Scope = Project;
    type Output = Listed<ClusterKey>;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Listed<ClusterKey>> {
        let cluster = ProjectCluster::find(project, context)?;
        let now = Utc::now();
        let keys: Vec<ClusterKey> = cluster
            .keys()?
            .into_iter()
            .map(|key| ClusterKey::at(key, now))
            .collect();
        Ok(keys.into())
    }
}

impl Render for Listed<ClusterKey> {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new(["NAME", "KEY", "STATUS", "CREATED BY", "CREATED", "EXPIRES"])
            .rows(self.items.iter().map(row))
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(list_summary(
            self.items.len(),
            self.total,
            ["key", "keys"],
            "No keys in this cluster yet.",
        ))
    }
}

fn row(listed: &ClusterKey) -> [String; 6] {
    let key = &listed.key;
    [
        key.name.clone(),
        format!("{}…", key.display_prefix),
        listed.status.to_string(),
        key.created_by
            .as_ref()
            .map(|creator| creator.username.clone())
            .unwrap_or_default(),
        when(&key.created_at),
        key.expires_at
            .as_deref()
            .map_or_else(|| "never".into(), when),
    ]
}
