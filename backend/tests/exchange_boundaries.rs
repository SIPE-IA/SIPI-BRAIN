use sipibrain::{
    config::ExchangeConfig,
    integrations::{
        Authorization, ExchangeDecision, ExchangeFailure, ExchangeRequest, ExchangeTransport,
        RetrievedRfd, check_connection,
    },
};
use std::{future::pending, time::Duration};
use tokio::time::Instant;

const NOW: u64 = 10_000;
const MEDIATOR: &str = "test-mediator";

fn config() -> ExchangeConfig<'static> {
    ExchangeConfig::synthetic(&[("wiki-alfa", "source-agent")], &["recipient"], MEDIATOR)
}

fn request() -> ExchangeRequest {
    ExchangeRequest {
        requester: "recipient".into(),
        origin_wiki: "wiki-alfa".into(),
        destination: "recipient".into(),
        purpose: "synthetic estimate".into(),
        project_id: "alfa".into(),
        client_id: Some("client-alfa".into()),
        references: vec!["RFD-1".into(), "RFD-2".into()],
    }
}

fn record(reference: &str, project: &str) -> RetrievedRfd {
    RetrievedRfd {
        epistemic_kind: sipibrain::models::EpistemicKind::Assumption,
        state: sipibrain::models::RecordState::Active,
        review: None,
        reference: reference.into(),
        origin_wiki: "wiki-alfa".into(),
        project_id: project.into(),
        client_id: Some("client-alfa".into()),
        revision_id: "revision-1".into(),
        source_id: "source-1".into(),
        body: "Synthetic data".into(),
    }
}

struct Double {
    calls: Vec<String>,
    wrong_peer: bool,
    check_delay: Duration,
    authorization_delay: Duration,
    hang_after_delivery: bool,
    retrieval_ready_at: Option<Instant>,
    deliveries: usize,
    decision: Option<ExchangeDecision>,
}

impl Double {
    fn new(request: &ExchangeRequest) -> Self {
        Self {
            calls: vec![],
            wrong_peer: false,
            check_delay: Duration::ZERO,
            authorization_delay: Duration::ZERO,
            hang_after_delivery: false,
            retrieval_ready_at: None,
            deliveries: 0,
            decision: Some(ExchangeDecision {
                mediator: MEDIATOR.into(),
                decision_ref: "decision-1".into(),
                request: request.clone(),
                allowed: true,
                allowed_references: vec!["RFD-1".into()],
                decided_at: NOW,
                expires_at: NOW + 60,
            }),
        }
    }
}

impl ExchangeTransport for Double {
    async fn check_connection(&mut self, peer: &str) -> Result<String, ExchangeFailure> {
        self.calls.push(format!("check:{peer}"));
        tokio::time::sleep(self.check_delay).await;
        Ok(if self.wrong_peer { "other-agent" } else { peer }.into())
    }

    async fn authorize_exchange(
        &mut self,
        expected_mediator: &str,
        _request: &ExchangeRequest,
    ) -> Result<ExchangeDecision, ExchangeFailure> {
        assert_eq!(expected_mediator, MEDIATOR);
        self.calls.push("authorize".into());
        tokio::time::sleep(self.authorization_delay).await;
        self.decision.clone().ok_or(ExchangeFailure::Unavailable)
    }

    async fn retrieve_authorized(
        &mut self,
        _request: &ExchangeRequest,
        decision: &ExchangeDecision,
    ) -> Result<Vec<RetrievedRfd>, ExchangeFailure> {
        assert_eq!(decision.decision_ref, "decision-1");
        self.calls.push("retrieve".into());
        if let Some(ready_at) = self.retrieval_ready_at {
            tokio::time::sleep_until(ready_at).await;
        }
        self.deliveries += 1;
        if self.hang_after_delivery {
            return pending().await;
        }
        Ok(vec![
            record("RFD-1", "beta"),
            record("RFD-2", "alfa"),
            record("RFD-1", "alfa"),
        ])
    }
}

#[tokio::test(start_paused = true)]
async fn connection_and_mediation_are_distinct_and_return_only_allowed_records() {
    let request = request();
    let config = config();
    let mut double = Double::new(&request);
    check_connection(
        &mut double,
        &config,
        Some("recipient"),
        &request,
        Duration::from_secs(NOW),
    )
    .await
    .unwrap();
    assert_eq!(double.calls, ["check:source-agent", "check:recipient"]);

    let connected = check_connection(
        &mut double,
        &config,
        Some("recipient"),
        &request,
        Duration::from_secs(NOW),
    )
    .await
    .unwrap();
    let Authorization::Allowed(authorized) = connected.authorize_exchange().await.unwrap() else {
        panic!("matching trusted decision must allow retrieval");
    };
    let records = authorized.retrieve_authorized().await.unwrap();
    assert!(records == [record("RFD-1", "alfa")]);
    assert_eq!(
        &double.calls[2..],
        [
            "check:source-agent",
            "check:recipient",
            "authorize",
            "retrieve"
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn defaults_claimed_identity_and_unconfigured_peers_make_no_contact() {
    let request = request();
    let configured = config();
    let mut double = Double::new(&request);
    for (config, principal, expected) in [
        (
            ExchangeConfig::default(),
            Some("recipient"),
            ExchangeFailure::Unavailable,
        ),
        (configured, None, ExchangeFailure::Denied),
        (configured, Some("other"), ExchangeFailure::Denied),
        (
            ExchangeConfig::synthetic(&[("wiki-other", "source-agent")], &["recipient"], MEDIATOR),
            Some("recipient"),
            ExchangeFailure::Unavailable,
        ),
        (
            ExchangeConfig::synthetic(&[("wiki-alfa", "source-agent")], &["other"], MEDIATOR),
            Some("recipient"),
            ExchangeFailure::Unavailable,
        ),
    ] {
        assert_eq!(
            check_connection(
                &mut double,
                &config,
                principal,
                &request,
                Duration::from_secs(NOW)
            )
            .await
            .err(),
            Some(expected)
        );
        assert!(double.calls.is_empty());
    }
    double.wrong_peer = true;
    assert_eq!(
        check_connection(
            &mut double,
            &configured,
            Some("recipient"),
            &request,
            Duration::from_secs(NOW)
        )
        .await
        .err(),
        Some(ExchangeFailure::IdentityMismatch)
    );
    assert_eq!(double.calls, ["check:source-agent"]);
}

#[tokio::test(start_paused = true)]
async fn invalid_mediation_never_retrieves_and_explicit_denial_preserves_evidence() {
    let request = request();
    let config = config();
    for case in [
        "missing", "denied", "mediator", "proof", "expired", "scope", "refs",
    ] {
        let mut double = Double::new(&request);
        let decision = double.decision.as_mut().unwrap();
        match case {
            "missing" => double.decision = None,
            "denied" => {
                decision.allowed = false;
                decision.allowed_references.clear();
            }
            "mediator" => decision.mediator = "other-mediator".into(),
            "proof" => decision.decision_ref.clear(),
            "expired" => {
                decision.decided_at = NOW - 60;
                decision.expires_at = NOW;
            }
            "scope" => decision.request.client_id = Some("client-beta".into()),
            "refs" => decision.allowed_references.push("RFD-999".into()),
            _ => unreachable!(),
        }
        let connected = check_connection(
            &mut double,
            &config,
            Some("recipient"),
            &request,
            Duration::from_secs(NOW),
        )
        .await
        .unwrap();
        match (case, connected.authorize_exchange().await) {
            ("denied", Ok(Authorization::Denied(decision))) => {
                assert_eq!(decision.decision_ref, "decision-1")
            }
            ("missing", Err(ExchangeFailure::Unavailable)) => (),
            (_, Err(ExchangeFailure::Denied)) if case != "denied" && case != "missing" => (),
            _ => panic!("unexpected decision for {case}"),
        }
        assert_eq!(
            double.calls,
            ["check:source-agent", "check:recipient", "authorize"],
            "{case}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn stage_and_total_deadlines_never_retry_an_uncertain_retrieval() {
    let request = request();
    let config = config();
    let mut slow = Double::new(&request);
    slow.check_delay = Duration::from_secs(4);
    let began = Instant::now();
    assert_eq!(
        check_connection(
            &mut slow,
            &config,
            Some("recipient"),
            &request,
            Duration::from_secs(NOW)
        )
        .await
        .err(),
        Some(ExchangeFailure::Timeout)
    );
    assert_eq!(Instant::now() - began, Duration::from_secs(3));
    assert_eq!(slow.calls, ["check:source-agent"]);

    let mut uncertain = Double::new(&request);
    uncertain.check_delay = Duration::from_secs(2);
    uncertain.authorization_delay = Duration::from_secs(3);
    uncertain.hang_after_delivery = true;
    let began = Instant::now();
    let connected = check_connection(
        &mut uncertain,
        &config,
        Some("recipient"),
        &request,
        Duration::from_secs(NOW),
    )
    .await
    .unwrap();
    let Authorization::Allowed(authorized) = connected.authorize_exchange().await.unwrap() else {
        panic!()
    };
    assert_eq!(
        authorized.retrieve_authorized().await.err(),
        Some(ExchangeFailure::Indeterminate)
    );
    assert_eq!(Instant::now() - began, Duration::from_secs(10));
    assert_eq!(
        uncertain.calls,
        [
            "check:source-agent",
            "check:recipient",
            "authorize",
            "retrieve"
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn expired_permit_cannot_start_retrieval() {
    let request = request();
    let config = config();
    let mut double = Double::new(&request);
    double.decision.as_mut().unwrap().expires_at = NOW + 1;
    let connected = check_connection(
        &mut double,
        &config,
        Some("recipient"),
        &request,
        Duration::from_secs(NOW),
    )
    .await
    .unwrap();
    let Authorization::Allowed(authorized) = connected.authorize_exchange().await.unwrap() else {
        panic!()
    };
    tokio::time::advance(Duration::from_secs(1)).await;
    assert_eq!(
        authorized.retrieve_authorized().await.err(),
        Some(ExchangeFailure::Denied)
    );
    assert_eq!(
        double.calls,
        ["check:source-agent", "check:recipient", "authorize"]
    );
}

#[tokio::test(start_paused = true)]
async fn a_retrieval_ready_exactly_at_expiry_is_not_polled_for_delivery() {
    let request = request();
    let config = config();
    let mut double = Double::new(&request);
    let began = Instant::now();
    double.decision.as_mut().unwrap().expires_at = NOW + 1;
    double.retrieval_ready_at = Some(began + Duration::from_secs(1));
    let connected = check_connection(
        &mut double,
        &config,
        Some("recipient"),
        &request,
        Duration::from_secs(NOW),
    )
    .await
    .unwrap();
    let Authorization::Allowed(authorized) = connected.authorize_exchange().await.unwrap() else {
        panic!("decision is valid before expiry");
    };
    assert_eq!(
        authorized.retrieve_authorized().await.err(),
        Some(ExchangeFailure::Indeterminate)
    );
    assert_eq!(double.calls.last().map(String::as_str), Some("retrieve"));
    assert_eq!(double.deliveries, 0);
}
