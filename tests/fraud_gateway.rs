use app::jobs::RecordScoredTransaction;
use app::models::FraudAlert;
use laravel::queue;
use laravel::testing::prelude::*;

const TEST_API_KEY: &str = "test-secret-key";

#[laravel::test]
async fn health_endpoint_is_public_and_returns_ok(app: Application) {
    app.get("/api/health")
        .await
        .assert_ok()
        .assert_json(json!({ "status": "ok" }));
}

#[laravel::test]
async fn protected_endpoints_require_valid_api_key(app: Application) {
    app.get("/api/metrics").await.assert_unauthorized();
    app.get("/api/alerts")
        .header("x-api-key", "wrong-key")
        .await
        .assert_unauthorized();
    app.post("/api/transactions/score")
        .json(json!({
            "external_tx_id": "tx-unauth",
            "account_id": "acc-1",
            "amount_cents": 1000,
            "currency": "USD",
            "merchant_category": "retail",
            "country_code": "ID",
            "device_id": "dev-1",
            "ip_address": "10.0.0.1"
        }))
        .await
        .assert_unauthorized();

    // Bearer token auth also succeeds
    app.get("/api/metrics")
        .token(TEST_API_KEY)
        .await
        .assert_ok();
}

#[laravel::test]
async fn score_validates_invalid_payload(app: Application) {
    app.post("/api/transactions/score")
        .header("x-api-key", TEST_API_KEY)
        .json(json!({
            "external_tx_id": "",
            "account_id": "acc-invalid",
            "amount_cents": 0,
            "currency": "USD",
            "merchant_category": "retail",
            "country_code": "X",
            "device_id": "dev-1",
            "ip_address": "10.0.0.1"
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["external_tx_id", "amount_cents", "country_code"]);
}

#[laravel::test]
async fn score_dispatches_job_when_queue_faked(app: Application) {
    let fake_queue = queue::fake();

    app.post("/api/transactions/score")
        .header("x-api-key", TEST_API_KEY)
        .json(json!({
            "external_tx_id": "tx-fake-q-1",
            "account_id": "acc-fake-q",
            "amount_cents": 2_500,
            "currency": "USD",
            "merchant_category": "retail",
            "country_code": "ID",
            "device_id": "dev-1",
            "ip_address": "10.0.0.2"
        }))
        .await
        .assert_ok()
        .assert_json_path("external_tx_id", "tx-fake-q-1")
        .assert_json_path("decision", "APPROVE");

    fake_queue.assert_pushed_where::<RecordScoredTransaction>(|job| {
        job.external_tx_id == "tx-fake-q-1" && job.decision == "APPROVE"
    });
}

#[laravel::test]
async fn score_persists_transaction_alert_feedback_and_metrics(app: Application) -> laravel::Result<()> {
    // 1. Low-risk transaction -> APPROVE (no fraud_alert)
    app.post("/api/transactions/score")
        .header("x-api-key", TEST_API_KEY)
        .json(json!({
            "external_tx_id": "tx-e2e-approve-1",
            "account_id": "acc-e2e-1",
            "amount_cents": 1_500,
            "currency": "USD",
            "merchant_category": "retail",
            "country_code": "ID",
            "device_id": "dev-a",
            "ip_address": "10.0.0.10"
        }))
        .await
        .assert_ok()
        .assert_json_path("external_tx_id", "tx-e2e-approve-1")
        .assert_json_path("decision", "APPROVE");

    app.assert_database_has(
        "transactions",
        json!({ "external_tx_id": "tx-e2e-approve-1", "decision": "APPROVE" }),
    )
    .await;

    // 2. High-risk transaction (new country + new device + crypto + very high amount) -> BLOCK + alert
    app.post("/api/transactions/score")
        .header("x-api-key", TEST_API_KEY)
        .json(json!({
            "external_tx_id": "tx-e2e-block-1",
            "account_id": "acc-e2e-1",
            "amount_cents": 600_000,
            "currency": "USD",
            "merchant_category": "crypto",
            "country_code": "NG",
            "device_id": "dev-z",
            "ip_address": "192.168.1.99"
        }))
        .await
        .assert_ok()
        .assert_json_path("external_tx_id", "tx-e2e-block-1")
        .assert_json_path("decision", "BLOCK");

    app.assert_database_has(
        "fraud_alerts",
        json!({ "account_id": "acc-e2e-1", "decision": "BLOCK", "status": "OPEN" }),
    )
    .await;

    // 3. List alerts filtered by account_id & status
    app.get("/api/alerts?account_id=acc-e2e-1&status=OPEN")
        .header("x-api-key", TEST_API_KEY)
        .await
        .assert_ok()
        .assert_json_path("data.0.decision", "BLOCK");

    // 4. Analyst feedback via PATCH /api/alerts/{id}
    let alert = FraudAlert::query()
        .filter(FraudAlert::account_id.eq("acc-e2e-1"))
        .first()
        .await?
        .expect("alert should exist");

    app.patch(format!("/api/alerts/{}", alert.id))
        .header("x-api-key", TEST_API_KEY)
        .json(json!({ "status": "CONFIRMED_FRAUD" }))
        .await
        .assert_ok()
        .assert_json_path("status", "CONFIRMED_FRAUD");

    app.assert_database_has(
        "fraud_alerts",
        json!({ "id": alert.id, "status": "CONFIRMED_FRAUD" }),
    )
    .await;

    // Invalid alert status is rejected
    app.patch(format!("/api/alerts/{}", alert.id))
        .header("x-api-key", TEST_API_KEY)
        .json(json!({ "status": "INVALID_STATUS" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["status"]);

    // 5. Metrics endpoint reports evaluated transactions, alert feedback, and latency percentiles
    app.get("/api/metrics")
        .header("x-api-key", TEST_API_KEY)
        .await
        .assert_ok()
        .assert_json_path("total_evaluated", 2)
        .assert_json_path("decisions.approve", 1)
        .assert_json_path("decisions.block", 1)
        .assert_json_path("alerts.confirmed_fraud", 1)
        .assert_json_path("alerts.false_positive", 0)
        .assert_json_path("alerts.false_positive_rate", 0.0);

    Ok(())
}
