use laravel::db;
use laravel::prelude::*;
use serde::Serialize;

#[derive(db::FromRow)]
struct DecisionCountRow {
    decision: String,
    count: i64,
}

#[derive(db::FromRow)]
struct AlertStatusCountRow {
    status: String,
    count: i64,
}

#[derive(db::FromRow)]
struct LatencyPercentilesRow {
    p50_us: f64,
    p95_us: f64,
    p99_us: f64,
}

#[derive(Serialize)]
struct DecisionBreakdown {
    approve: i64,
    review: i64,
    block: i64,
}

#[derive(Serialize)]
struct AlertMetrics {
    open: i64,
    confirmed_fraud: i64,
    false_positive: i64,
    false_positive_rate: f64,
}

#[derive(Serialize)]
struct LatencyMetrics {
    p50_us: f64,
    p95_us: f64,
    p99_us: f64,
    p50_ms: f64,
    p95_ms: f64,
    p99_ms: f64,
}

#[derive(Serialize)]
struct MetricsResponse {
    total_evaluated: i64,
    decisions: DecisionBreakdown,
    alerts: AlertMetrics,
    latency: LatencyMetrics,
}

pub async fn index() -> laravel::Result<impl IntoResponse> {
    let rows = db::query!(
        "SELECT decision, COUNT(*) AS count FROM transactions GROUP BY decision"
    )
    .select_as::<DecisionCountRow>()
    .await?;

    let mut approve = 0i64;
    let mut review = 0i64;
    let mut block = 0i64;
    for row in rows {
        match row.decision.as_str() {
            "APPROVE" => approve = row.count,
            "REVIEW" => review = row.count,
            "BLOCK" => block = row.count,
            _ => {}
        }
    }
    let total_evaluated = approve + review + block;

    let alert_rows = db::query!(
        "SELECT status, COUNT(*) AS count FROM fraud_alerts GROUP BY status"
    )
    .select_as::<AlertStatusCountRow>()
    .await?;

    let mut open = 0i64;
    let mut confirmed_fraud = 0i64;
    let mut false_positive = 0i64;
    for row in alert_rows {
        match row.status.as_str() {
            "OPEN" => open = row.count,
            "CONFIRMED_FRAUD" => confirmed_fraud = row.count,
            "FALSE_POSITIVE" => false_positive = row.count,
            _ => {}
        }
    }
    let reviewed = confirmed_fraud + false_positive;
    let false_positive_rate = if reviewed > 0 {
        ((false_positive as f64 / reviewed as f64) * 10_000.0).round() / 10_000.0
    } else {
        0.0
    };

    let pct = db::query!(
        "SELECT \
            COALESCE(percentile_cont(0.50) WITHIN GROUP (ORDER BY latency_us), 0)::float8 AS p50_us, \
            COALESCE(percentile_cont(0.95) WITHIN GROUP (ORDER BY latency_us), 0)::float8 AS p95_us, \
            COALESCE(percentile_cont(0.99) WITHIN GROUP (ORDER BY latency_us), 0)::float8 AS p99_us \
         FROM transactions"
    )
    .select_one_as::<LatencyPercentilesRow>()
    .await?
    .unwrap_or(LatencyPercentilesRow {
        p50_us: 0.0,
        p95_us: 0.0,
        p99_us: 0.0,
    });

    Ok(Json(MetricsResponse {
        total_evaluated,
        decisions: DecisionBreakdown {
            approve,
            review,
            block,
        },
        alerts: AlertMetrics {
            open,
            confirmed_fraud,
            false_positive,
            false_positive_rate,
        },
        latency: LatencyMetrics {
            p50_us: pct.p50_us,
            p95_us: pct.p95_us,
            p99_us: pct.p99_us,
            p50_ms: pct.p50_us / 1000.0,
            p95_ms: pct.p95_us / 1000.0,
            p99_ms: pct.p99_us / 1000.0,
        },
    }))
}
