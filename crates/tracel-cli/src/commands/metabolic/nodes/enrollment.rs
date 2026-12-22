use std::time::Duration;

use tracel_client::console::metabolic::{
    EnrollmentTokenStatus, IssuedMetabolicNodeEnrollmentTokenResponse,
    MetabolicNodeEnrollmentTokenResponse,
};

use super::add::AddNode;
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::commands::{Poller, Reading};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};

const INTERVAL: Duration = Duration::from_secs(5);

/// Wait for a machine to join `cluster` with the `issued` token, and return the id of the node
/// it became. It fails once the token can't be used any more.
pub fn wait_for_machine(
    cluster: &ProjectCluster<'_>,
    issued: &IssuedMetabolicNodeEnrollmentTokenResponse,
    context: &CliContext,
) -> anyhow::Result<String> {
    let spinner = context.terminal().spinner("Waiting for the machine");
    let joined = Poller::new(INTERVAL, None)
        .poll(|| Ok(judge(cluster.enrollment_token(&issued.id)?, context)));
    spinner.clear();
    Ok(joined??)
}

/// What `token` says of the machine it is for: the id of the node it became, or why there is
/// none.
fn judge(
    token: MetabolicNodeEnrollmentTokenResponse,
    context: &CliContext,
) -> Reading<Result<String, CliError>> {
    let name = &token.node_name;
    let unused = |reason: String| {
        let again = context.command::<AddNode>(&[name]);
        Err(CliError::new(ErrorKind::Failed, reason)
            .with_hint(format!("Get a new command with `{again}`.")))
    };
    match (token.status, token.node_id) {
        (EnrollmentTokenStatus::Redeemed, Some(node)) => Reading::Settled(Ok(node)),
        (EnrollmentTokenStatus::Expired, _) => Reading::Settled(unused(format!(
            "No machine joined as {name} before its token expired."
        ))),
        (EnrollmentTokenStatus::Cancelled, _) => Reading::Settled(unused(format!(
            "The token for {name} was cancelled before a machine joined."
        ))),
        _ => Reading::Going(unused(format!("No machine has joined as {name}.")), None),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::{ErrorReport, classify};
    use crate::test_support::context;

    fn token(
        status: EnrollmentTokenStatus,
        node_id: Option<&str>,
    ) -> MetabolicNodeEnrollmentTokenResponse {
        MetabolicNodeEnrollmentTokenResponse {
            id: "token-1".into(),
            node_name: "gpu-1".into(),
            status,
            node_id: node_id.map(str::to_string),
            expires_at: "2026-12-16T14:32:00.000Z".into(),
        }
    }

    #[test]
    fn given_a_token_a_machine_redeemed_when_judging_it_then_it_settles_on_the_node() {
        let token = token(EnrollmentTokenStatus::Redeemed, Some("node-1"));

        let reading = judge(token, &context(&[]));

        assert!(matches!(reading, Reading::Settled(Ok(node)) if node == "node-1"));
    }

    #[rstest]
    #[case::pending(EnrollmentTokenStatus::Pending)]
    #[case::unknown(EnrollmentTokenStatus::Unknown("paused".into()))]
    fn given_a_token_no_machine_redeemed_when_judging_it_then_the_wait_goes_on(
        #[case] status: EnrollmentTokenStatus,
    ) {
        let reading = judge(token(status, None), &context(&[]));

        assert!(matches!(reading, Reading::Going(_, None)));
    }

    #[rstest]
    #[case::expired(EnrollmentTokenStatus::Expired, "expired")]
    #[case::cancelled(EnrollmentTokenStatus::Cancelled, "cancelled")]
    fn given_a_token_that_ended_when_judging_it_then_it_fails_and_the_hint_adds_the_node_again(
        #[case] status: EnrollmentTokenStatus,
        #[case] reason: &str,
    ) {
        let context = context(&["--project", "acme/chat"]);

        let reading = judge(token(status, None), &context);

        let Reading::Settled(Err(error)) = reading else {
            panic!("the token has ended");
        };
        let error = anyhow::Error::new(error);
        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::Failed);
        assert!(report.message.contains(reason), "{}", report.message);
        let hint = report.hint.unwrap();
        assert!(
            hint.contains("tracel metabolic nodes add gpu-1 --project acme/chat"),
            "{hint}"
        );
    }
}
