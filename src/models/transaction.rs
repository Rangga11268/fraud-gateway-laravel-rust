use laravel::model::{HasMany, model};
use laravel::time::Timestamp;

use crate::models::FraudAlert;

#[model]
pub struct Transaction {
    pub id: i64,
    pub external_tx_id: String,
    pub account_id: String,
    pub amount_cents: i64,
    pub currency: String,
    pub merchant_category: String,
    pub country_code: String,
    pub device_id: String,
    pub ip_address: String,
    pub risk_score: f64,
    pub expected_loss_approve_cents: i64,
    pub expected_loss_block_cents: i64,
    pub decision: String,
    pub latency_us: i64,
    #[default]
    pub created_at: Timestamp,

    #[has_many]
    pub fraud_alerts: HasMany<FraudAlert>,
}
