use tracel_client::console::metabolic::MetabolicClusterKeyResponse;

/// What a value names among a cluster's keys.
pub enum Named {
    One(MetabolicClusterKeyResponse),
    Missing,
    Several(Vec<MetabolicClusterKeyResponse>),
}

/// The key that `value` names: the one with that id, else the one with that name. Names are
/// not unique, so a name that several keys share names the keys that haven't been revoked, or
/// a revoked one when it has no other.
pub fn named(keys: Vec<MetabolicClusterKeyResponse>, value: &str) -> Named {
    if let Some(position) = keys.iter().position(|key| key.id == value) {
        return keys
            .into_iter()
            .nth(position)
            .map_or(Named::Missing, Named::One);
    }
    let (mut live, revoked): (Vec<_>, Vec<_>) = keys
        .into_iter()
        .filter(|key| key.name == value)
        .partition(|key| key.revoked_at.is_none());
    match live.len() {
        0 => revoked
            .into_iter()
            .next()
            .map_or(Named::Missing, Named::One),
        1 => Named::One(live.remove(0)),
        _ => Named::Several(live),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::commands::metabolic::sample;

    fn key(id: &str, name: &str, revoked: bool) -> MetabolicClusterKeyResponse {
        let mut key = sample::key(name);
        key.id = id.into();
        key.revoked_at = revoked.then(|| "2026-12-10T09:00:00Z".into());
        key
    }

    fn ids(named: Named) -> Vec<String> {
        match named {
            Named::One(key) => vec![key.id],
            Named::Missing => Vec::new(),
            Named::Several(keys) => keys.into_iter().map(|key| key.id).collect(),
        }
    }

    #[rstest]
    #[case::by_id("k-2", &["k-2"])]
    #[case::by_name("support-bot", &["k-1"])]
    #[case::an_id_before_a_name("k-1", &["k-1"])]
    #[case::neither("billing-bot", &[])]
    fn given_keys_when_naming_one_by_a_value_then_its_id_matches_before_its_name(
        #[case] value: &str,
        #[case] expected: &[&str],
    ) {
        let keys = vec![key("k-1", "support-bot", false), key("k-2", "k-1", false)];

        let named = named(keys, value);

        assert_eq!(ids(named), expected);
    }

    #[rstest]
    #[case::a_live_key_over_a_revoked_one(&[("k-1", true), ("k-2", false)], &["k-2"])]
    #[case::only_revoked_keys(&[("k-1", true), ("k-2", true)], &["k-1"])]
    #[case::several_live_keys(&[("k-1", false), ("k-2", true), ("k-3", false)], &["k-1", "k-3"])]
    fn given_keys_sharing_a_name_when_naming_one_by_it_then_the_live_ones_are_preferred(
        #[case] keys: &[(&str, bool)],
        #[case] expected: &[&str],
    ) {
        let keys = keys
            .iter()
            .map(|(id, revoked)| key(id, "support-bot", *revoked))
            .collect();

        let named = named(keys, "support-bot");

        assert_eq!(ids(named), expected);
    }
}
