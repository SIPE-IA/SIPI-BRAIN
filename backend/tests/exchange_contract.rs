#[path = "common/exchange.rs"]
mod exchange;

use exchange::{Double, NOW, alfa, approved_config, four_rfds, unconfigured_destination};
use sipibrain::{models::ExchangeReceiptState as ExchangeStatus, services::execute_exchange};

use sipibrain::integrations::{
    ExchangeDecision, ExchangeFailure, ExchangeRequest, ExchangeTransport, RetrievedRfd,
};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use std::time::Duration;
use tokio::sync::oneshot;

#[tokio::test]
async fn authorized_exchange_retrieves_only_after_identity_and_mediation() {
    let (_db, pool) = exchange::database().await;
    let request = alfa();
    let mut double = Double::allowing(&request);
    double.records = four_rfds();
    double.records.remove(1);
    let result = execute_exchange(
        &pool,
        &mut double,
        &approved_config(),
        Some("estimator"),
        &request,
        NOW,
    )
    .await
    .unwrap();
    assert_eq!(result.status, ExchangeStatus::Transferred);
    let actual: Vec<_> = result
        .records
        .iter()
        .map(|rfd| rfd.reference.as_str())
        .collect();
    assert_eq!(actual, ["RFD-001", "RFD-003"]);
    assert!(
        result
            .records
            .iter()
            .all(|rfd| !rfd.body.contains(exchange::BETA_MARKER))
    );
    let receipt = result
        .receipt
        .expect("a completed exchange has an auditable receipt");
    assert_eq!(receipt.requested_refs, request.references);
    assert_eq!(receipt.requester_id, request.requester);
    assert_eq!(receipt.origin_wiki_id, request.origin_wiki);
    assert_eq!(receipt.recipient_id, request.destination);
    assert_eq!(receipt.purpose, request.purpose);
    assert_eq!(receipt.project_id, request.project_id);
    assert_eq!(receipt.client_id, request.client_id);
    assert_eq!(receipt.mediator_id.as_deref(), Some("synthetic-mediator"));
    assert_eq!(receipt.decision_ref.as_deref(), Some("synthetic-decision"));
    assert_eq!(receipt.expires_at, Some(NOW as i64 + 60));
    let delivered: String = sqlx::query_scalar(
        "SELECT delivered_refs FROM exchange_receipts WHERE id = $1 AND state = 'transferred'",
    )
    .bind(&receipt.id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        serde_json::from_str::<Vec<String>>(&delivered).unwrap(),
        ["RFD-001", "RFD-003"]
    );
    assert_eq!(&double.calls[2..], ["authorize", "retrieve"]);
    let mut checked = double.calls[..2].to_vec();
    checked.sort();
    assert_eq!(checked, ["check:estimator", "check:insight-agent"]);
}

#[tokio::test]
async fn claimed_identity_does_not_authenticate_and_unconfigured_destination_is_not_contacted() {
    let (_db, pool) = exchange::database().await;
    let request = alfa();
    for (configured, authenticated, status) in [
        (approved_config(), None, ExchangeStatus::Denied),
        (
            approved_config(),
            Some("other-agent"),
            ExchangeStatus::Denied,
        ),
        (
            unconfigured_destination(),
            Some("estimator"),
            ExchangeStatus::Unavailable,
        ),
    ] {
        let mut double = Double::allowing(&request);
        let result = execute_exchange(
            &pool,
            &mut double,
            &configured,
            authenticated,
            &request,
            NOW,
        )
        .await
        .unwrap();
        assert_eq!(result.status, status);
        assert!(result.records.is_empty());
        assert!(double.calls.is_empty(), "no adapter should be called");
    }
}

#[tokio::test]
async fn reachable_endpoint_with_wrong_identity_never_retrieves() {
    let (_db, pool) = exchange::database().await;
    let request = alfa();
    let mut double = Double::allowing(&request);
    double.wrong_identity = Some("insight-agent");
    let result = execute_exchange(
        &pool,
        &mut double,
        &approved_config(),
        Some("estimator"),
        &request,
        NOW,
    )
    .await
    .unwrap();
    assert_eq!(result.status, ExchangeStatus::Denied);
    assert!(result.records.is_empty());
    assert!(
        double
            .calls
            .iter()
            .any(|call| call == "check:insight-agent")
    );
    assert!(double.calls.iter().all(|call| call.starts_with("check:")));
}

#[tokio::test]
async fn unavailable_denied_expired_or_out_of_scope_mediation_does_not_read() {
    let (_db, pool) = exchange::database().await;
    let request = alfa();
    for case in [
        "missing",
        "denied",
        "expired",
        "wrong-project",
        "wrong-reference",
    ] {
        let mut double = Double::allowing(&request);
        let decision = double.decision.as_mut().unwrap();
        let status = match case {
            "missing" => {
                double.decision = None;
                ExchangeStatus::Unavailable
            }
            "denied" => {
                decision.allowed = false;
                decision.allowed_references.clear();
                ExchangeStatus::Denied
            }
            "expired" => {
                decision.expires_at = NOW - 1;
                ExchangeStatus::Denied
            }
            "wrong-project" => {
                decision.request.project_id = "project-beta".into();
                ExchangeStatus::Denied
            }
            "wrong-reference" => {
                decision.request.references.push("RFD-004".into());
                ExchangeStatus::Denied
            }
            _ => unreachable!(),
        };
        let result = execute_exchange(
            &pool,
            &mut double,
            &approved_config(),
            Some("estimator"),
            &request,
            NOW,
        )
        .await
        .unwrap();
        assert_eq!(result.status, status, "{case}");
        assert!(result.records.is_empty(), "{case}");
        assert_eq!(
            double.calls.last().map(String::as_str),
            Some("authorize"),
            "{case}"
        );
        assert_eq!(double.retrievals(), 0, "{case}");
        assert_eq!(result.receipt.is_some(), case == "denied");
    }
}

#[tokio::test]
async fn pre_delivery_timeout_and_indeterminate_transfer_do_not_claim_success_or_retry() {
    let (_db, pool) = exchange::database().await;
    let request = alfa();
    let mut unreachable = Double::allowing(&request);
    unreachable.timeout_identity = true;
    let unavailable = execute_exchange(
        &pool,
        &mut unreachable,
        &approved_config(),
        Some("estimator"),
        &request,
        NOW,
    )
    .await
    .unwrap();
    assert_eq!(unavailable.status, ExchangeStatus::Unavailable);
    assert!(unavailable.records.is_empty());
    assert_eq!(unreachable.retrievals(), 0);
    assert_eq!(unreachable.calls.len(), 1);
    assert!(unreachable.calls[0].starts_with("check:"));

    let mut uncertain = Double::allowing(&request);
    uncertain.unknown_transfer = true;
    let indeterminate = execute_exchange(
        &pool,
        &mut uncertain,
        &approved_config(),
        Some("estimator"),
        &request,
        NOW,
    )
    .await
    .unwrap();
    assert_eq!(indeterminate.status, ExchangeStatus::Indeterminate);
    assert!(indeterminate.records.is_empty());
    assert_eq!(uncertain.retrievals(), 1);
    let receipt = indeterminate
        .receipt
        .expect("the uncertain outcome must be recorded");
    assert_eq!(receipt.state, ExchangeStatus::Indeterminate);
    let durable: (String, String) =
        sqlx::query_as("SELECT state, delivered_refs FROM exchange_receipts WHERE id = $1")
            .bind(receipt.id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(durable, ("indeterminate".into(), "[]".into()));
}

#[tokio::test]
async fn receipt_write_failure_does_not_release_records() {
    let (_db, pool) = exchange::database().await;
    sqlx::raw_sql(
        "CREATE FUNCTION test_prevent_receipt() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN RAISE EXCEPTION 'synthetic write failure' USING ERRCODE = '23514'; END; $$;
         CREATE TRIGGER prevent_receipt BEFORE INSERT ON exchange_receipts
         FOR EACH ROW EXECUTE FUNCTION test_prevent_receipt();",
    )
    .execute(&pool)
    .await
    .unwrap();
    let request = alfa();
    let mut double = Double::allowing(&request);
    let result = execute_exchange(
        &pool,
        &mut double,
        &approved_config(),
        Some("estimator"),
        &request,
        NOW,
    )
    .await;
    assert!(matches!(
        result,
        Err(sipibrain::services::ExchangeError::AuditWrite {
            transport_outcome: ExchangeStatus::Indeterminate,
            ..
        })
    ));
    assert_eq!(double.retrievals(), 1);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM exchange_receipts")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
}

#[tokio::test]
async fn no_eligible_results_are_not_a_completed_transfer() {
    let (_dir, pool) = exchange::database().await;
    let request = alfa();
    let mut double = Double::allowing(&request);
    double.records = four_rfds()
        .into_iter()
        .filter(|r| r.project_id == "project-beta")
        .collect();
    let result = execute_exchange(
        &pool,
        &mut double,
        &approved_config(),
        Some("estimator"),
        &request,
        NOW,
    )
    .await
    .unwrap();
    assert!(result.records.is_empty());
    let receipt = result.receipt.unwrap();
    let row: (String, String) =
        sqlx::query_as("SELECT state, delivered_refs FROM exchange_receipts WHERE id = $1")
            .bind(receipt.id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(row.1, "[]");
    assert_ne!(
        result.status,
        ExchangeStatus::Transferred,
        "no records survived the scope filter; durable state: {}",
        row.0
    );
}

struct ObservableDouble {
    inner: Double,
    fetched: Option<oneshot::Sender<()>>,
}

impl ExchangeTransport for ObservableDouble {
    async fn check_connection(&mut self, peer: &str) -> Result<String, ExchangeFailure> {
        self.inner.check_connection(peer).await
    }

    async fn authorize_exchange(
        &mut self,
        mediator: &str,
        request: &ExchangeRequest,
    ) -> Result<ExchangeDecision, ExchangeFailure> {
        self.inner.authorize_exchange(mediator, request).await
    }

    async fn retrieve_authorized(
        &mut self,
        request: &ExchangeRequest,
        decision: &ExchangeDecision,
    ) -> Result<Vec<RetrievedRfd>, ExchangeFailure> {
        let response = self.inner.retrieve_authorized(request, decision).await;
        self.fetched.take().unwrap().send(()).unwrap();
        response
    }
}

#[tokio::test]
async fn decision_must_not_expire_before_first_release_of_records() {
    let (isolated, db) = exchange::database().await;
    db.close().await;
    let options: PgConnectOptions = isolated.dsn.parse().unwrap();
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .unwrap();
    let hold = pool.acquire().await.unwrap();
    let request = alfa();
    let mut inner = Double::allowing(&request);
    inner.decision.as_mut().unwrap().expires_at = NOW + 1;
    let (fetched, retrieved) = oneshot::channel();
    let mut double = ObservableDouble {
        inner,
        fetched: Some(fetched),
    };
    let config = approved_config();
    let pending = execute_exchange(
        &pool,
        &mut double,
        &config,
        Some("estimator"),
        &request,
        NOW,
    );
    let obstruct_audit = async {
        retrieved.await.unwrap();
        tokio::time::sleep(Duration::from_millis(1250)).await;
        drop(hold);
    };
    let (result, ()) = tokio::join!(pending, obstruct_audit);
    let result = result.unwrap();
    assert!(
        result.records.is_empty(),
        "released {} records after the verified permit expired (status {:?})",
        result.records.len(),
        result.status
    );
}
