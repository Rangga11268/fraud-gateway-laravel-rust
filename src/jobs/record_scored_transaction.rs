use laravel::db::Json;
use laravel::model::create;
use laravel::queue::{Queueable, job};

use crate::models::{FraudAlert, Transaction};

#[derive(Queueable)]
pub struct RecordScoredTransaction {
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
    pub reason_codes: Vec<String>,
    pub latency_us: i64,
}

#[job]
impl RecordScoredTransaction {
    pub async fn handle(self) -> laravel::Result<()> {
        if Transaction::query()
            .filter(Transaction::external_tx_id.eq(&self.external_tx_id))
            .first()
            .await?
            .is_some()
        {
            return Ok(());
        }

        let tx = create!(Transaction {
            external_tx_id: self.external_tx_id,
            account_id: self.account_id.clone(),
            amount_cents: self.amount_cents,
            currency: self.currency,
            merchant_category: self.merchant_category,
            country_code: self.country_code,
            device_id: self.device_id,
            ip_address: self.ip_address,
            risk_score: self.risk_score,
            expected_loss_approve_cents: self.expected_loss_approve_cents,
            expected_loss_block_cents: self.expected_loss_block_cents,
            decision: self.decision.clone(),
            latency_us: self.latency_us,
        })
        .await?;

        if self.decision != "APPROVE" {
            create!(FraudAlert {
                transaction_id: tx.id,
                account_id: self.account_id,
                decision: self.decision,
                reason_codes: Json(self.reason_codes),
                status: "OPEN".to_owned(),
            })
            .await?;
        }

        Ok(())
    }
}
