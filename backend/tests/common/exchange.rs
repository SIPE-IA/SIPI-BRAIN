#![allow(dead_code)]

use sipibrain::integrations::{
    ExchangeDecision, ExchangeFailure, ExchangeRequest, ExchangeTransport, RetrievedRfd,
};

pub const NOW: u64 = 10_000;
pub fn approved_config() -> sipibrain::config::ExchangeConfig<'static> {
    sipibrain::config::ExchangeConfig::synthetic(
        &[("insight", "insight-agent")],
        &["estimator"],
        MEDIATOR,
    )
}

pub fn unconfigured_destination() -> sipibrain::config::ExchangeConfig<'static> {
    sipibrain::config::ExchangeConfig::synthetic(&[("insight", "insight-agent")], &[], MEDIATOR)
}
pub const MEDIATOR: &str = "synthetic-mediator";
pub const BETA_MARKER: &str = "SYNTHETIC-BETA-MUST-NOT-BE-DISCLOSED";

pub fn alfa() -> ExchangeRequest {
    ExchangeRequest {
        requester: "estimator".into(),
        origin_wiki: "insight".into(),
        destination: "estimator".into(),
        purpose: "estimate the synthetic Alfa requirements".into(),
        client_id: Some("client-alfa".into()),
        project_id: "project-alfa".into(),
        references: vec!["RFD-001".into(), "RFD-002".into(), "RFD-003".into()],
    }
}

pub fn four_rfds() -> Vec<RetrievedRfd> {
    (1..=4)
        .map(|n| {
            let (project, client, body) = if n == 4 {
                ("project-beta", "client-beta", BETA_MARKER.to_owned())
            } else {
                (
                    "project-alfa",
                    "client-alfa",
                    format!("Synthetic requirement {n}"),
                )
            };
            RetrievedRfd {
                reference: format!("RFD-{n:03}"),
                origin_wiki: "insight".into(),
                project_id: project.into(),
                client_id: Some(client.into()),
                revision_id: format!("rev-{n:03}"),
                source_id: format!("source-{n:03}"),
                body,
                epistemic_kind: sipibrain::models::EpistemicKind::Assumption,
                state: sipibrain::models::RecordState::Active,
                review: None,
            }
        })
        .collect()
}

pub struct Double {
    pub calls: Vec<String>,
    pub wrong_identity: Option<&'static str>,
    pub timeout_identity: bool,
    pub decision: Option<ExchangeDecision>,
    pub unknown_transfer: bool,
    pub records: Vec<RetrievedRfd>,
}

impl Double {
    pub fn allowing(scope: &ExchangeRequest) -> Self {
        Self {
            calls: vec![],
            wrong_identity: None,
            timeout_identity: false,
            decision: Some(ExchangeDecision {
                mediator: MEDIATOR.into(),
                decision_ref: "synthetic-decision".into(),
                request: scope.clone(),
                allowed: true,
                allowed_references: scope.references.clone(),
                decided_at: NOW - 1,
                expires_at: NOW + 60,
            }),
            unknown_transfer: false,
            records: four_rfds().into_iter().take(3).collect(),
        }
    }

    pub fn retrievals(&self) -> usize {
        self.calls.iter().filter(|call| *call == "retrieve").count()
    }
}

impl ExchangeTransport for Double {
    async fn check_connection(&mut self, agent: &str) -> Result<String, ExchangeFailure> {
        self.calls.push(format!("check:{agent}"));
        if self.timeout_identity {
            return Err(ExchangeFailure::Timeout);
        }
        Ok(if self.wrong_identity == Some(agent) {
            "impostor".into()
        } else {
            agent.into()
        })
    }

    async fn authorize_exchange(
        &mut self,
        expected_mediator: &str,
        _request: &ExchangeRequest,
    ) -> Result<ExchangeDecision, ExchangeFailure> {
        assert_eq!(expected_mediator, MEDIATOR);
        self.calls.push("authorize".into());
        self.decision.clone().ok_or(ExchangeFailure::Unavailable)
    }

    async fn retrieve_authorized(
        &mut self,
        _request: &ExchangeRequest,
        _decision: &ExchangeDecision,
    ) -> Result<Vec<RetrievedRfd>, ExchangeFailure> {
        self.calls.push("retrieve".into());
        if self.unknown_transfer {
            return Err(ExchangeFailure::Indeterminate);
        }
        Ok(self.records.clone())
    }
}

pub async fn database() -> (tempfile::TempDir, sqlx::SqlitePool) {
    let dir = tempfile::tempdir().unwrap();
    let pool = sipibrain::db::open(&dir.path().join("exchange.sqlite"))
        .await
        .unwrap();
    sqlx::raw_sql("
        INSERT INTO agents (id, name) VALUES ('insight-agent', 'Insight'), ('estimator', 'Estimator');
        INSERT INTO wikis (id, agent_id, name) VALUES ('insight', 'insight-agent', 'Insight');
        INSERT INTO clients VALUES ('client-alfa', 'Alfa');
        INSERT INTO projects VALUES ('project-alfa', 'Alfa', 'client-alfa');
    ").execute(&pool).await.unwrap();
    (dir, pool)
}
