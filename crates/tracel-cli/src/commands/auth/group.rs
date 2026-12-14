use super::status::ShowAuthStatus;
use super::token::PrintAccessToken;
use crate::command::Group;

pub fn group() -> Group {
    Group::new("auth", "Show your login, or print an access token")
        .command::<PrintAccessToken>()
        .command::<ShowAuthStatus>()
}
