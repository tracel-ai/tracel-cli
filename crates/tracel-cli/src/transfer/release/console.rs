use std::time::Duration;

use reqwest::blocking::{Client, Response};
use serde::Deserialize;
use url::Url;

use super::announced::{ArchiveListing, Release};
use super::channel::ReleaseChannel;
use super::platform::Platform;
use super::product::Product;
use super::version::Version;
use crate::console::user_agent;
use crate::error::{CliError, ErrorKind};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const LISTING_TIMEOUT: Duration = Duration::from_secs(30);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30 * 60);

/// What the Tracel Console lists of a product's releases.
#[derive(Deserialize)]
struct Archives {
    archives: Vec<ArchiveListing>,
}

/// What the Tracel Console says when it refuses a request.
#[derive(Deserialize)]
struct Refusal {
    message: String,
}

/// The Tracel Console's public routes to a product's releases, which need no login. They are
/// asked without the SDK version header the Console's other routes require, so that a CLI
/// too old to be served can still update.
pub struct ReleaseConsole {
    client: Client,
    api: Url,
}

impl ReleaseConsole {
    /// Connect to the Tracel Console whose API is at `api`.
    pub fn new(mut api: Url) -> anyhow::Result<Self> {
        if !api.path().ends_with('/') {
            api.set_path(&format!("{}/", api.path()));
        }
        let client = Client::builder()
            .user_agent(user_agent().header().clone())
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(None::<Duration>)
            .build()
            .map_err(|error| {
                CliError::new(
                    ErrorKind::Internal,
                    format!("Can't set up a connection: {error}"),
                )
            })?;
        Ok(Self { client, api })
    }

    /// The release of `channel` for `platform` that the Console offers: the newest, or
    /// `wanted` exactly. It is refused unless its signature is for that very release.
    pub fn release(
        &self,
        product: &Product,
        channel: &ReleaseChannel,
        wanted: Option<&Version>,
        platform: Platform,
    ) -> anyhow::Result<Release> {
        let mut query = vec![("release_channel", channel.to_string())];
        query.extend(wanted.map(|version| ("version", version.tag())));
        let response = self.get(product, "archives", &query, LISTING_TIMEOUT)?;
        let listed: Archives = response
            .bytes()
            .map_err(|error| error.to_string())
            .and_then(|body| serde_json::from_slice(&body).map_err(|error| error.to_string()))
            .map_err(|error| {
                CliError::new(
                    ErrorKind::Unavailable,
                    format!("The Tracel Console's list of releases can't be read: {error}"),
                )
            })?;
        Release::announced(product, channel, platform, wanted, &listed.archives).map_err(Into::into)
    }

    /// Start the download of the archive of `release`, following the Console to wherever it
    /// keeps it.
    pub fn download(&self, product: &Product, release: &Release) -> anyhow::Result<Response> {
        let query = [
            ("os", release.platform.os.name().to_string()),
            ("arch", release.platform.arch.name().to_string()),
            ("release_channel", release.channel.to_string()),
            ("version", release.version.tag()),
        ];
        self.get(product, "download", &query, DOWNLOAD_TIMEOUT)
    }

    fn get(
        &self,
        product: &Product,
        route: &str,
        query: &[(&str, String)],
        timeout: Duration,
    ) -> anyhow::Result<Response> {
        let mut url = self
            .api
            .join(&format!("v1/{}/{route}", product.slug()))
            .map_err(|error| CliError::new(ErrorKind::Internal, error.to_string()))?;
        url.query_pairs_mut().extend_pairs(query);
        let response = self
            .client
            .get(url)
            .timeout(timeout)
            .send()
            .map_err(unreachable)?;
        match response.status().is_success() {
            true => Ok(response),
            false => Err(refused(response).into()),
        }
    }
}

fn unreachable(error: reqwest::Error) -> CliError {
    CliError::new(
        ErrorKind::Unavailable,
        format!("Can't reach the Tracel Console: {error}"),
    )
    .with_hint("Check your connection, and try again.")
}

fn refused(response: Response) -> CliError {
    let status = response.status();
    let message = response
        .bytes()
        .ok()
        .and_then(|body| serde_json::from_slice::<Refusal>(&body).ok())
        .map(|refusal| refusal.message)
        .unwrap_or_else(|| format!("The Tracel Console answered {status}."));
    CliError::new(refusal_kind(status.as_u16()), message)
}

/// What a status the Console refuses a request with means to the user.
fn refusal_kind(status: u16) -> ErrorKind {
    match status {
        400 | 422 => ErrorKind::Usage,
        404 => ErrorKind::NotFound,
        429 | 500..=599 => ErrorKind::Unavailable,
        _ => ErrorKind::Internal,
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::bad_channel(400, ErrorKind::Usage)]
    #[case::unknown_version(404, ErrorKind::NotFound)]
    #[case::busy(429, ErrorKind::Unavailable)]
    #[case::down(503, ErrorKind::Unavailable)]
    #[case::unexpected(418, ErrorKind::Internal)]
    fn given_a_status_the_console_refuses_with_when_reporting_it_then_it_means_what_the_user_can_do(
        #[case] status: u16,
        #[case] kind: ErrorKind,
    ) {
        assert_eq!(refusal_kind(status), kind);
    }

    #[rstest]
    #[case::without_a_slash("http://localhost:9001/api", "http://localhost:9001/api/")]
    #[case::with_a_slash("https://console.tracel.ai/api/", "https://console.tracel.ai/api/")]
    #[case::at_the_root("http://localhost:9001", "http://localhost:9001/")]
    fn given_the_api_of_a_console_when_connecting_then_routes_are_joined_below_it(
        #[case] api: &str,
        #[case] expected: &str,
    ) {
        let console = ReleaseConsole::new(Url::parse(api).unwrap()).unwrap();

        assert_eq!(console.api.as_str(), expected);
    }
}
