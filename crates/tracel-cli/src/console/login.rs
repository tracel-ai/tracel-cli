use std::sync::Arc;
use std::time::SystemTime;

use tracel_client::console::auth::DeviceAuthClient;
use tracel_client::console::{
    AppSession, Client, Env, FileSessionStore, SessionStore, TracelCredentials,
};
use tracel_client::{ApiErrorCode, ClientError};

use super::ConnectError;
use super::user_agent::user_agent;

const CLIENT_ID: &str = "tracel-cli";

/// How the user is logged in to one environment's Tracel Console: with `TRACEL_API_KEY`
/// when it is set, else with the app session `tracel login` stores.
pub struct Login {
    environment: Env,
    api_key: Option<TracelCredentials>,
    /// Where the app session is stored, or why this machine has no place for it, which
    /// only matters to a command that needs it.
    store: Result<FileSessionStore, ClientError>,
}

impl Login {
    /// The login of the user who runs `tracel`. The app session isn't read until a command
    /// needs it.
    pub fn of_user(environment: Env) -> Self {
        Self {
            api_key: TracelCredentials::from_env().ok(),
            store: FileSessionStore::for_server(&environment.get_url()).map_err(ClientError::from),
            environment,
        }
    }

    /// Connect to the Tracel Console with it.
    pub fn connect(&self) -> Result<Client, ConnectError> {
        let credentials = self
            .credentials()
            .map_err(ConnectError::SessionStore)?
            .ok_or(ConnectError::NoCredentials)?;

        self.client(&credentials).map_err(|error| match error {
            ClientError::SessionStore(_) => ConnectError::SessionStore(error),
            ClientError::Unauthenticated | ClientError::CredentialNotAllowed
                if self.uses_api_key() =>
            {
                ConnectError::ApiKeyRefused
            }
            ClientError::Unauthenticated | ClientError::AppSessionEnded => {
                ConnectError::InvalidCredentials
            }
            _ if matches!(error.code(), Some(ApiErrorCode::UnsupportedSdkVersion)) => {
                ConnectError::VersionRefused(error)
            }
            _ => ConnectError::ServerConnectionError(self.environment.get_url()),
        })
    }

    /// Connect to the Tracel Console with the app session, even when `TRACEL_API_KEY` is set.
    pub fn connect_with_app_session(&self) -> Result<Client, ClientError> {
        self.client(&TracelCredentials::app_session(self.app_session()?))
    }

    fn client(&self, credentials: &TracelCredentials) -> Result<Client, ClientError> {
        Client::connect_with_user_agent(self.environment.clone(), credentials, user_agent())
    }

    pub fn uses_api_key(&self) -> bool {
        self.api_key.is_some()
    }

    /// Whether it works without logging in again: with `TRACEL_API_KEY`, or an app session
    /// that hasn't ended.
    pub fn is_active(&self) -> Result<bool, ClientError> {
        if self.uses_api_key() {
            return Ok(true);
        }
        let stored = self.store()?.load()?;
        Ok(stored.is_some_and(|session| !session.has_ended_at(SystemTime::now())))
    }

    /// Open the app session, whether or not the user is logged in.
    pub fn app_session(&self) -> Result<AppSession, ClientError> {
        let store = self.store()?.clone();
        Ok(AppSession::new(Arc::new(store), self.device_auth()))
    }

    pub fn device_auth(&self) -> DeviceAuthClient {
        DeviceAuthClient::new(self.environment.clone(), CLIENT_ID).with_user_agent(user_agent())
    }

    pub fn store(&self) -> Result<&FileSessionStore, ClientError> {
        self.store
            .as_ref()
            .map_err(|error| ClientError::SessionStore(error.to_string()))
    }

    fn credentials(&self) -> Result<Option<TracelCredentials>, ClientError> {
        if let Some(api_key) = &self.api_key {
            return Ok(Some(api_key.clone()));
        }
        let app_session = self.app_session()?;
        Ok(app_session
            .stored()?
            .map(|_| TracelCredentials::app_session(app_session)))
    }
}

#[cfg(test)]
impl Login {
    /// No login: no API key, and a store that is empty and not the user's.
    pub fn none(environment: Env) -> Self {
        let removed = tempfile::tempdir().unwrap().path().join("session.json");
        Self {
            environment,
            api_key: None,
            store: Ok(FileSessionStore::new(removed)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_tracel_api_key_when_choosing_credentials_then_the_store_is_not_opened() {
        let login = Login {
            environment: Env::Development,
            api_key: Some(TracelCredentials::api_key("key")),
            store: Err(ClientError::SessionStore("no home directory".into())),
        };

        let credentials = login.credentials();

        assert!(matches!(credentials, Ok(Some(TracelCredentials::ApiKey(key))) if key == "key"));
    }
}
