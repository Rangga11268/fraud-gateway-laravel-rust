use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{LazyLock, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;

const WINDOW_5M_SECS: u64 = 300;
const WINDOW_1H_SECS: u64 = 3600;
const MAX_EVENTS_PER_ACCOUNT: usize = 128;
const MAX_TRACKED_ACCOUNTS: usize = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Decision {
    Approve,
    Review,
    Block,
}

impl Decision {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Approve => "APPROVE",
            Self::Review => "REVIEW",
            Self::Block => "BLOCK",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ScoreInput {
    pub external_tx_id: String,
    pub account_id: String,
    pub amount_cents: i64,
    pub currency: String,
    pub merchant_category: String,
    pub country_code: String,
    pub device_id: String,
    pub ip_address: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScoreResult {
    pub external_tx_id: String,
    pub decision: Decision,
    pub risk_score: f64,
    pub expected_loss_approve_cents: i64,
    pub expected_loss_block_cents: i64,
    pub reason_codes: Vec<String>,
    pub scoring_latency_us: i64,
}

#[derive(Debug, Clone, Copy)]
pub struct CostMatrixConfig {
    pub fraud_loss_multiplier: f64,
    pub false_positive_penalty_cents: i64,
    pub block_loss_ratio: f64,
    pub hard_block_risk_threshold: f64,
}

impl Default for CostMatrixConfig {
    fn default() -> Self {
        Self {
            fraud_loss_multiplier: 1.5,
            false_positive_penalty_cents: 2_500,
            block_loss_ratio: 2.0,
            hard_block_risk_threshold: 0.75,
        }
    }
}

#[derive(Debug, Clone)]
struct AccountEvent {
    ts_secs: u64,
    amount_cents: i64,
}

#[derive(Debug, Default)]
struct AccountWindow {
    events: VecDeque<AccountEvent>,
    known_countries: HashSet<String>,
    known_devices: HashSet<String>,
}

impl AccountWindow {
    fn prune(&mut self, now_secs: u64) {
        let cutoff = now_secs.saturating_sub(WINDOW_1H_SECS);
        while let Some(front) = self.events.front() {
            if front.ts_secs < cutoff {
                self.events.pop_front();
            } else {
                break;
            }
        }
    }

    fn stats(&self, now_secs: u64) -> (usize, i64, usize, i64) {
        let cutoff_5m = now_secs.saturating_sub(WINDOW_5M_SECS);
        let mut count_5m = 0usize;
        let mut sum_5m = 0i64;
        let mut count_1h = 0usize;
        let mut sum_1h = 0i64;

        for ev in &self.events {
            count_1h += 1;
            sum_1h = sum_1h.saturating_add(ev.amount_cents);
            if ev.ts_secs >= cutoff_5m {
                count_5m += 1;
                sum_5m = sum_5m.saturating_add(ev.amount_cents);
            }
        }
        (count_5m, sum_5m, count_1h, sum_1h)
    }

    fn record(&mut self, now_secs: u64, amount_cents: i64, country: &str, device: &str) {
        if self.events.len() >= MAX_EVENTS_PER_ACCOUNT {
            self.events.pop_front();
        }
        self.events.push_back(AccountEvent {
            ts_secs: now_secs,
            amount_cents,
        });
        if self.known_countries.len() < 32 {
            self.known_countries.insert(country.to_owned());
        }
        if self.known_devices.len() < 32 {
            self.known_devices.insert(device.to_owned());
        }
    }
}

/// Bounded in-memory sliding-window store per account.
pub struct ScoringEngine {
    // ponytail: global Mutex over HashMap; upgrade to sharded DashMap if cross-core lock contention appears under high concurrency.
    accounts: Mutex<HashMap<String, AccountWindow>>,
    config: CostMatrixConfig,
}

impl Default for ScoringEngine {
    fn default() -> Self {
        Self::new(CostMatrixConfig::default())
    }
}

impl ScoringEngine {
    pub fn new(config: CostMatrixConfig) -> Self {
        Self {
            accounts: Mutex::new(HashMap::new()),
            config,
        }
    }

    pub fn evaluate(&self, input: &ScoreInput) -> ScoreResult {
        self.evaluate_with_config(input, &self.config)
    }

    pub fn evaluate_with_config(&self, input: &ScoreInput, config: &CostMatrixConfig) -> ScoreResult {
        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.evaluate_at_with_config(input, now_secs, config)
    }

    pub fn evaluate_at(&self, input: &ScoreInput, now_secs: u64) -> ScoreResult {
        self.evaluate_at_with_config(input, now_secs, &self.config)
    }

    pub fn evaluate_at_with_config(
        &self,
        input: &ScoreInput,
        now_secs: u64,
        config: &CostMatrixConfig,
    ) -> ScoreResult {
        let started = Instant::now();

        let (count_5m, sum_5m, count_1h, _sum_1h, is_new_country, is_new_device) = {
            let mut map = self.accounts.lock().unwrap_or_else(|e| e.into_inner());
            if !map.contains_key(&input.account_id)
                && map.len() >= MAX_TRACKED_ACCOUNTS
                && let Some(evict_key) = map.keys().next().cloned()
            {
                map.remove(&evict_key);
            }
            let window = map.entry(input.account_id.clone()).or_default();
            window.prune(now_secs);
            let (c5, s5, c1h, s1h) = window.stats(now_secs);
            let new_country =
                !window.known_countries.is_empty() && !window.known_countries.contains(&input.country_code);
            let new_device =
                !window.known_devices.is_empty() && !window.known_devices.contains(&input.device_id);
            window.record(now_secs, input.amount_cents, &input.country_code, &input.device_id);
            (c5, s5, c1h, s1h, new_country, new_device)
        };

        let mut p_fraud = 0.02_f64;
        let mut reason_codes = Vec::new();

        if input.amount_cents >= 500_000 {
            p_fraud += 0.35;
            reason_codes.push("VERY_HIGH_AMOUNT".to_owned());
        } else if input.amount_cents >= 100_000 {
            p_fraud += 0.20;
            reason_codes.push("HIGH_AMOUNT".to_owned());
        }

        if count_5m >= 3 || sum_5m >= 300_000 {
            p_fraud += 0.25;
            reason_codes.push("VELOCITY_SPIKE_5M".to_owned());
        }
        if count_1h >= 10 {
            p_fraud += 0.15;
            reason_codes.push("VELOCITY_SPIKE_1H".to_owned());
        }

        if is_high_risk_mcc(&input.merchant_category) {
            p_fraud += 0.20;
            reason_codes.push("HIGH_RISK_MERCHANT".to_owned());
        }
        if is_new_country {
            p_fraud += 0.20;
            reason_codes.push("NEW_COUNTRY".to_owned());
        }
        if is_new_device {
            p_fraud += 0.15;
            reason_codes.push("NEW_DEVICE".to_owned());
        }

        let risk_score = (p_fraud.clamp(0.0, 1.0) * 10_000.0).round() / 10_000.0;
        let (decision, expected_loss_approve_cents, expected_loss_block_cents) =
            route_decision(risk_score, input.amount_cents, config);

        let elapsed_us = started.elapsed().as_micros().min(i64::MAX as u128) as i64;

        ScoreResult {
            external_tx_id: input.external_tx_id.clone(),
            decision,
            risk_score,
            expected_loss_approve_cents,
            expected_loss_block_cents,
            reason_codes,
            scoring_latency_us: elapsed_us,
        }
    }
}

pub static GLOBAL_ENGINE: LazyLock<ScoringEngine> = LazyLock::new(ScoringEngine::default);

pub fn route_decision(
    risk_score: f64,
    amount_cents: i64,
    config: &CostMatrixConfig,
) -> (Decision, i64, i64) {
    let p = risk_score.clamp(0.0, 1.0);
    let expected_loss_approve_cents =
        (p * (amount_cents.max(0) as f64) * config.fraud_loss_multiplier).round() as i64;
    let expected_loss_block_cents =
        ((1.0 - p) * (config.false_positive_penalty_cents.max(0) as f64)).round() as i64;

    let decision = if p >= config.hard_block_risk_threshold
        || (expected_loss_approve_cents as f64)
            > (expected_loss_block_cents as f64) * config.block_loss_ratio
    {
        Decision::Block
    } else if expected_loss_approve_cents >= expected_loss_block_cents {
        Decision::Review
    } else {
        Decision::Approve
    };

    (decision, expected_loss_approve_cents, expected_loss_block_cents)
}

fn is_high_risk_mcc(mcc: &str) -> bool {
    matches!(
        mcc.to_ascii_lowercase().as_str(),
        "crypto" | "gambling" | "wire_transfer" | "gift_cards"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_input(account_id: &str, amount_cents: i64) -> ScoreInput {
        ScoreInput {
            external_tx_id: "tx-1".to_owned(),
            account_id: account_id.to_owned(),
            amount_cents,
            currency: "USD".to_owned(),
            merchant_category: "retail".to_owned(),
            country_code: "ID".to_owned(),
            device_id: "dev-1".to_owned(),
            ip_address: "10.0.0.1".to_owned(),
        }
    }

    #[test]
    fn low_risk_small_transaction_is_approved() {
        let engine = ScoringEngine::default();
        let res = engine.evaluate_at(&sample_input("acc-1", 1_500), 1_000);
        assert_eq!(res.decision, Decision::Approve);
        assert!(res.risk_score < 0.1);
        assert!(res.reason_codes.is_empty());
        assert!(res.expected_loss_approve_cents < res.expected_loss_block_cents);
    }

    #[test]
    fn velocity_burst_and_new_country_device_trigger_block() {
        let engine = ScoringEngine::default();
        for i in 0..3 {
            let mut tx = sample_input("acc-burst", 5_000);
            tx.external_tx_id = format!("tx-{i}");
            let r = engine.evaluate_at(&tx, 10_000 + i);
            assert_eq!(r.decision, Decision::Approve);
        }

        let mut suspicious = sample_input("acc-burst", 250_000);
        suspicious.country_code = "NG".to_owned();
        suspicious.device_id = "dev-unknown".to_owned();
        suspicious.merchant_category = "crypto".to_owned();

        let res = engine.evaluate_at(&suspicious, 10_010);
        assert_eq!(res.decision, Decision::Block);
        assert!(res.risk_score >= 0.75);
        assert!(res.reason_codes.contains(&"VELOCITY_SPIKE_5M".to_owned()));
        assert!(res.reason_codes.contains(&"NEW_COUNTRY".to_owned()));
        assert!(res.reason_codes.contains(&"NEW_DEVICE".to_owned()));
        assert!(res.reason_codes.contains(&"HIGH_RISK_MERCHANT".to_owned()));
    }

    #[test]
    fn sliding_window_expires_after_one_hour() {
        let engine = ScoringEngine::default();
        for i in 0..4 {
            let tx = sample_input("acc-expire", 5_000);
            engine.evaluate_at(&tx, 1_000 + i);
        }
        // 3601 seconds later: previous events are pruned.
        let res = engine.evaluate_at(&sample_input("acc-expire", 5_000), 5_000);
        assert_eq!(res.decision, Decision::Approve);
        assert!(!res.reason_codes.contains(&"VELOCITY_SPIKE_5M".to_owned()));
    }

    #[test]
    fn asymmetric_cost_matrix_boundary_routes_review_then_block() {
        let cfg = CostMatrixConfig::default();
        // Low risk, moderate amount => APPROVE
        let (d1, _, _) = route_decision(0.05, 10_000, &cfg);
        assert_eq!(d1, Decision::Approve);

        // Medium risk, amount where E[approve] >= E[block] but <= 2*E[block]
        // p=0.20, amount=10_000 => E[approve] = 0.2*10000*1.5 = 3000; E[block] = 0.8*2500 = 2000 -> REVIEW
        let (d2, el_app, el_blk) = route_decision(0.20, 10_000, &cfg);
        assert_eq!(el_app, 3_000);
        assert_eq!(el_blk, 2_000);
        assert_eq!(d2, Decision::Review);

        // Higher amount => E[approve] = 0.2*20000*1.5 = 6000 > 2*2000 => BLOCK
        let (d3, _, _) = route_decision(0.20, 20_000, &cfg);
        assert_eq!(d3, Decision::Block);
    }
}
