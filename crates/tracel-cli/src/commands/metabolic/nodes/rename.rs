use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;

use super::name_refusal::explain_refusal;
use super::revoked::refuse_revoked;
use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::context::CliContext;
use crate::ui::{FlowResult, Layout};

/// Rename a node
#[derive(Args, Debug)]
pub struct RenameNode {
    /// Node name or id
    #[arg(value_name = "NODE", value_parser = NonEmptyStringValueParser::new())]
    pub node: String,
    /// The node's new name
    #[arg(value_name = "NAME", value_parser = NonEmptyStringValueParser::new())]
    pub name: String,
}

#[derive(Serialize)]
pub struct NodeRenamed {
    pub id: String,
    pub name: String,
    pub previous_name: String,
}

impl Command for RenameNode {
    const NAME: &'static str = "rename";
    const EFFECT: Effect = Effect::Write;
    type Scope = Project;
    type Output = FlowResult<NodeRenamed>;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Rename node '{}'", self.node))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let cluster = ProjectCluster::find(project, context)?;
        let node = cluster.pick_node(cluster.nodes()?, &self.node)?;
        refuse_revoked(&node)?;
        cluster
            .rename_node(&node, &self.name)
            .map_err(|error| explain_refusal(error, &self.name, cluster.project(), context))?;
        let summary = format!("Renamed {} to {}.", node.name, self.name);
        let renamed = NodeRenamed {
            id: node.id,
            name: self.name,
            previous_name: node.name,
        };
        Ok(FlowResult::new(renamed, summary))
    }
}
