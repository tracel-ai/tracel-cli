use std::io;

use anyhow::Context;
use clap::Args;
use serde::Serialize;

use crate::command::{Account, Command, Effect};
use crate::console::connect;
use crate::context::CliContext;
use crate::ui::{Details, Human, Render};

/// Show who you are logged in as
#[derive(Args, Debug)]
pub struct ShowUser;

#[derive(Serialize)]
pub struct CurrentUser {
    pub username: String,
    pub email: Option<String>,
    pub namespace: String,
    pub environment: String,
    pub api_url: String,
}

impl Command for ShowUser {
    const NAME: &'static str = "me";
    const EFFECT: Effect = Effect::Read;
    type Scope = Account;
    type Output = CurrentUser;

    fn run(self, _: Account, context: &CliContext) -> anyhow::Result<CurrentUser> {
        let client = connect(context)?;
        let user = client.get_current_user().context("Can't read your user")?;

        Ok(CurrentUser {
            username: user.username,
            email: user.email,
            namespace: user.namespace,
            environment: context.environment_name(),
            api_url: context.api_url().to_string(),
        })
    }
}

impl Render for CurrentUser {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Details::new()
            .optional("Email", self.email.as_ref())
            .field("Namespace", &self.namespace)
            .field("API URL", &self.api_url)
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(format!("Logged in as {}.", self.username))
    }
}
