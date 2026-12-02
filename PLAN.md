# Implementation Plan — Fraud Gateway (Laravel Rust)

Target workspace: `/home/darellrangga/Projects/fraud-gateway`

> [!NOTE]
> `rustc` and `cargo` are **not yet installed** on this Fedora 45 machine (`psql` 18.3 is already installed). Phase 0 must install the toolchain and scaffold Laravel Rust cleanly without overwriting `README.md`, `PLAN.md`, or `AGENTS.md`.

---

## Phase 0 — Toolchain & Laravel Rust Scaffolding

- [x] Verify / install Rust toolchain (`rustup` → `rustc`, `cargo`) and ensure `~/.cargo/bin` is in `PATH`.
- [x] Verify / install Laravel CLI (`curl -fsSL https://laravel.com/install.sh | sh`) and ensure `~/.laravel/bin` is in `PATH`.
- [x] Verify PostgreSQL 18.3 service status (`systemctl status postgresql`) and create a local database (e.g., `fraud_gateway`).
- [x] Scaffold Laravel Rust into a temporary directory (`laravel new /tmp/fraud-gateway-scaffold --rust`), then move scaffold files into `/home/darellrangga/Projects/fraud-gateway` **without overwriting** `README.md`, `PLAN.md`, and `AGENTS.md` (merge `README.md` only if needed).
- [x] Configure `.env`, run `laravel key:generate`, `laravel migrate`, and confirm `laravel dev` boots cleanly.

## Phase 1 — Database Schema & Domain Models

- [x] Design & create migrations:
  - `transactions`: `id`, `external_tx_id` (unique), `account_id` (indexed), `amount_cents` (i64), `currency`, `merchant_category`, `country_code`, `device_id`, `ip_address`, `risk_score` (f64), `expected_loss_approve_cents` (i64), `expected_loss_block_cents` (i64), `decision` (`APPROVE` | `REVIEW` | `BLOCK`), `latency_us` (i64), `created_at`.
  - `fraud_alerts`: `id`, `transaction_id` (FK), `account_id`, `decision`, `reason_codes` (JSON/text), `status` (`OPEN` | `CONFIRMED_FRAUD` | `FALSE_POSITIVE`), `created_at`.
- [x] Create typed models and verify migrations + rollback work cleanly.

## Phase 2 — Real-Time Scoring Engine & API

- [x] Implement a pure, unit-tested scoring module:
  - In-memory sliding-window state per `account_id` (bounded ring buffer / TTL map, e.g., tx count & total amount in last 5m / 1h, velocity spike, new country/device flag).
  - Heuristic/linear risk probability `p_fraud` in `[0.0, 1.0]` with explicit `reason_codes`.
  - **Asymmetric Cost Matrix** decision router:
    - Compare expected cost of `APPROVE` (`p_fraud * amount_cents * fraud_loss_multiplier`) vs `BLOCK` (`(1 - p_fraud) * false_positive_penalty_cents`) vs `REVIEW` band.
- [x] Implement `POST /api/transactions/score`:
  - Strict typed request validation.
  - Measure scoring duration in microseconds (`std::time::Instant`).
  - Return HTTP `200` with `decision`, `risk_score`, `reason_codes`, and `scoring_latency_us`.
- [x] Implement `GET /api/health`.

## Phase 3 — Asynchronous Persistence & Alerting (Queue)

- [x] Dispatch a Queue job from `POST /api/transactions/score` so DB writes (`transactions` + `fraud_alerts` when `decision != APPROVE`) happen off the hot response path.
- [x] Implement `GET /api/alerts` (paginated/filterable) and `PATCH /api/alerts/{id}` (analyst feedback: `CONFIRMED_FRAUD` / `FALSE_POSITIVE`).
- [x] Implement `GET /api/metrics` (total evaluated, breakdown by decision, P50/P95/P99 latency in ms/µs).

## Phase 4 — Verification, Tests & Benchmark

- [x] Write unit tests for the scoring engine & asymmetric cost matrix edge cases (boundary amounts, velocity burst, invalid payloads).
- [x] Write HTTP integration tests for `/api/health`, `/api/transactions/score`, `/api/alerts`, and `/api/metrics`.
- [x] Add a reproducible benchmark script (e.g., `scripts/bench.sh` using `hey`/`wrk` or `oha`) and record measured throughput (req/s) & P50/P99 latency in `README.md`.

## Phase 5 — Production Readiness & Improvements

- [x] Add `FraudConfig` (`src/config/fraud.rs`) for `FRAUD_GATEWAY_API_KEY` and env-configurable Asymmetric Cost Matrix parameters.
- [x] Add constant-time `require_api_key` middleware (`X-API-Key` / `Authorization: Bearer`) protecting `/api/transactions/score`, `/api/alerts`, `/api/alerts/{id}`, and `/api/metrics` while keeping `/api/health` public.
- [x] Include `external_tx_id` in scoring response and alert feedback metrics (`open`, `confirmed_fraud`, `false_positive`, `false_positive_rate`) in `GET /api/metrics`.
- [x] Add `Dockerfile`, update `scripts/bench.sh` with API key auth, and document sidecar integration in `README.md`.
