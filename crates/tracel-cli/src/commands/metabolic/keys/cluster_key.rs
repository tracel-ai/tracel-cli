use std::fmt;

use chrono::{DateTime, Utc};
use serde::{Serialize, Serializer};
use tracel_client::console::metabolic::MetabolicClusterKeyResponse;

/// Whether a key opens the cluster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyStatus {
    Active,
    Expired,
    Revoked,
}

impl KeyStatus {
    /// Whether `key` opens the cluster at `now`. A revoked key never does, and one with an
    /// expiry stops at it. An expiry that isn't a time counts as not reached.
    pub fn of(key: &MetabolicClusterKeyResponse, now: DateTime<Utc>) -> Self {
        if key.revoked_at.is_some() {
            return Self::Revoked;
        }
        let expiry = key
            .expires_at
            .as_deref()
            .and_then(|expiry| DateTime::parse_from_rfc3339(expiry).ok());
        match expiry {
            Some(expiry) if expiry <= now => Self::Expired,
            _ => Self::Active,
        }
    }
}

impl fmt::Display for KeyStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Active => "active",
            Self::Expired => "expired",
            Self::Revoked => "revoked",
        })
    }
}

/// As JSON it is the word that `Display` writes.
impl Serialize for KeyStatus {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// A key as the Tracel Console describes it, with whether it opens the cluster.
#[derive(Serialize)]
pub struct ClusterKey {
    #[serde(flatten)]
    pub key: MetabolicClusterKeyResponse,
    pub status: KeyStatus,
}

impl ClusterKey {
    pub fn at(key: MetabolicClusterKeyResponse, now: DateTime<Utc>) -> Self {
        let status = KeyStatus::of(&key, now);
        Self { key, status }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::commands::metabolic::sample;

    fn now() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-12-15T09:00:00Z")
            .unwrap()
            .to_utc()
    }

    #[rstest]
    #[case::never_expiring(None, None, KeyStatus::Active)]
    #[case::not_yet_expired(None, Some("2027-03-15T09:00:00Z"), KeyStatus::Active)]
    #[case::expired(None, Some("2026-12-14T09:00:00Z"), KeyStatus::Expired)]
    #[case::expiring_right_now(None, Some("2026-12-15T09:00:00Z"), KeyStatus::Expired)]
    #[case::revoked(Some("2026-12-10T09:00:00Z"), None, KeyStatus::Revoked)]
    #[case::revoked_and_expired(
        Some("2026-12-10T09:00:00Z"),
        Some("2026-12-14T09:00:00Z"),
        KeyStatus::Revoked
    )]
    #[case::expiry_that_is_not_a_time(None, Some("soon"), KeyStatus::Active)]
    fn given_a_key_when_saying_whether_it_opens_the_cluster_then_revoking_comes_before_expiring(
        #[case] revoked_at: Option<&str>,
        #[case] expires_at: Option<&str>,
        #[case] expected: KeyStatus,
    ) {
        let mut key = sample::key("support-bot");
        key.revoked_at = revoked_at.map(String::from);
        key.expires_at = expires_at.map(String::from);

        let status = KeyStatus::of(&key, now());

        assert_eq!(status, expected);
    }
}
