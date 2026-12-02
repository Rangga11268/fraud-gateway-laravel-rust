use laravel::prelude::*;

use crate::config::fraud::FraudConfig;
use crate::jobs::RecordScoredTransaction;
use crate::scoring::{CostMatrixConfig, GLOBAL_ENGINE, ScoreInput};

#[laravel::input]
#[validate(anyone)]
pub struct ScoreTransactionInput {
    #[validate(required, max_length(128))]
    pub external_tx_id: String,
    #[validate(required, max_length(128))]
    pub account_id: String,
    #[validate(min_value(1))]
    pub amount_cents: i64,
    #[validate(required, max_length(8))]
    pub currency: String,
    #[validate(required, max_length(64))]
    pub merchant_category: String,
    #[validate(required, min_length(2), max_length(8))]
    pub country_code: String,
    #[validate(required, max_length(128))]
    pub device_id: String,
    #[validate(required, max_length(45))]
    pub ip_address: String,
}

pub async fn score(
    config: laravel::config::Section<FraudConfig>,
    Valid(input): Valid<ScoreTransactionInput>,
) -> laravel::Result<impl IntoResponse> {
    let score_input = ScoreInput {
        external_tx_id: input.external_tx_id.clone(),
        account_id: input.account_id.clone(),
        amount_cents: input.amount_cents,
        currency: input.currency.clone(),
        merchant_category: input.merchant_category.clone(),
        country_code: input.country_code.clone(),
        device_id: input.device_id.clone(),
        ip_address: input.ip_address.clone(),
    };

    let defaults = CostMatrixConfig::default();
    let matrix = CostMatrixConfig {
        fraud_loss_multiplier: config
            .fraud_loss_multiplier
            .unwrap_or(defaults.fraud_loss_multiplier),
        false_positive_penalty_cents: config
            .false_positive_penalty_cents
            .unwrap_or(defaults.false_positive_penalty_cents),
        block_loss_ratio: config.block_loss_ratio.unwrap_or(defaults.block_loss_ratio),
        hard_block_risk_threshold: config
            .hard_block_risk_threshold
            .unwrap_or(defaults.hard_block_risk_threshold),
    };

    let result = GLOBAL_ENGINE.evaluate_with_config(&score_input, &matrix);

    RecordScoredTransaction {
        external_tx_id: input.external_tx_id,
        account_id: input.account_id,
        amount_cents: input.amount_cents,
        currency: input.currency,
        merchant_category: input.merchant_category,
        country_code: input.country_code,
        device_id: input.device_id,
        ip_address: input.ip_address,
        risk_score: result.risk_score,
        expected_loss_approve_cents: result.expected_loss_approve_cents,
        expected_loss_block_cents: result.expected_loss_block_cents,
        decision: result.decision.as_str().to_owned(),
        reason_codes: result.reason_codes.clone(),
        latency_us: result.scoring_latency_us,
    }
    .dispatch()
    .await?;

    Ok(Json(result))
}
