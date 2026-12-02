use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct FraudConfig {
    #[env("FRAUD_GATEWAY_API_KEY")]
    pub api_key: Option<String>,
    #[env("FRAUD_LOSS_MULTIPLIER")]
    pub fraud_loss_multiplier: Option<f64>,
    #[env("FALSE_POSITIVE_PENALTY_CENTS")]
    pub false_positive_penalty_cents: Option<i64>,
    #[env("BLOCK_LOSS_RATIO")]
    pub block_loss_ratio: Option<f64>,
    #[env("HARD_BLOCK_RISK_THRESHOLD")]
    pub hard_block_risk_threshold: Option<f64>,
}
