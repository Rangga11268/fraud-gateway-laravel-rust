# Fraud Gateway

**Real-time transaction fraud scoring & ingestion gateway** built with **Laravel for Rust** (`laravel-rust`) and **PostgreSQL**.

Designed as a low-latency sidecar/microservice inspired by the *StreamGuard* architecture: incoming transactions are evaluated in microseconds using an in-memory sliding-window feature store and an **Asymmetric Cost Matrix**, while database persistence and alert creation run asynchronously off the hot response path via Laravel Rust queues.

---

## Highlights

- **Microsecond In-Process Scoring (`~3 µs`):** Bounded per-account sliding windows (`5m` & `1h`) track velocity spikes, new countries, new devices, high-risk merchant categories, and amount thresholds.
- **Asymmetric Cost Matrix:** Routes transactions to `APPROVE`, `REVIEW`, or `BLOCK` by comparing the expected cost of fraud loss against false-positive customer friction—tunable via `.env` without recompiling.
- **Non-Blocking Persistence:** `POST /api/transactions/score` dispatches `RecordScoredTransaction` to the queue so PostgreSQL writes (`transactions` & `fraud_alerts`) happen asynchronously.
- **Fail-Closed API Key Auth:** Protected endpoints require `X-API-Key` or `Authorization: Bearer <token>` with constant-time comparison.
- **Analyst Feedback Loop:** Review flagged alerts (`CONFIRMED_FRAUD` / `FALSE_POSITIVE`) and track live `false_positive_rate` plus `P50`/`P95`/`P99` latency via `/api/metrics`.

---

## Architecture

```mermaid
flowchart LR
    Caller["Main App / Payment Service"] -->|"POST /api/transactions/score<br/>X-API-Key / Bearer"| Auth["require_api_key"]
    Caller -->|"GET /api/health"| Health["Health Check (Public)"]
    Auth --> Score["Scoring Handler"]
    Score --> Engine["ScoringEngine<br/>5m/1h Sliding Window + Cost Matrix"]
    Engine -->|"~3 µs"| Score
    Score -->|"200 OK (decision, risk_score, reason_codes)"| Caller
    Score -.->|"Dispatch Job"| Queue["Laravel Queue (RecordScoredTransaction)"]
    Queue -->|"Async Write"| DB[("PostgreSQL 18<br/>transactions & fraud_alerts")]
    Auth -->|"GET/PATCH /api/alerts<br/>GET /api/metrics"| DB
```

### Decision Logic (Asymmetric Cost Matrix)

For each transaction, the engine computes a risk probability $p_{\text{fraud}} \in [0.0, 1.0]$ and evaluates:

- $\text{Loss}_{\text{approve}} = p_{\text{fraud}} \times \text{amount\_cents} \times \text{fraud\_loss\_multiplier}$
- $\text{Loss}_{\text{block}} = (1 - p_{\text{fraud}}) \times \text{false\_positive\_penalty\_cents}$

| Condition | Decision | Alert Created |
| :--- | :--- | :--- |
| $p_{\text{fraud}} \ge \text{hard\_block\_risk\_threshold}$ **or** $\text{Loss}_{\text{approve}} > \text{Loss}_{\text{block}} \times \text{block\_loss\_ratio}$ | `BLOCK` | Yes (`OPEN`) |
| $\text{Loss}_{\text{approve}} \ge \text{Loss}_{\text{block}}$ | `REVIEW` | Yes (`OPEN`) |
| Otherwise | `APPROVE` | No |

---

## Tech Stack

| Layer | Technology |
| :--- | :--- |
| **Framework** | Laravel for Rust (`laravel-rust` `0.1.4`) |
| **Language** | Rust (`edition = "2024"`, `rustc 1.100+`) |
| **Database** | PostgreSQL `18.3` |
| **Queue** | Laravel Rust Database Queue (`jobs` table) |
| **Container** | Multi-stage Docker (`rust:1.100-slim-bookworm` → `debian:bookworm-slim`) |

---

## API Reference

All endpoints except `/api/health` and `/api/version` require `X-API-Key: <FRAUD_GATEWAY_API_KEY>` or `Authorization: Bearer <FRAUD_GATEWAY_API_KEY>`.

| Method | Endpoint | Auth | Purpose |
| :--- | :--- | :--- | :--- |
| `GET` | `/api/health` | Public | Service health check |
| `POST` | `/api/transactions/score` | API Key | Validate, score transaction, and dispatch async persistence job |
| `GET` | `/api/alerts` | API Key | Paginated alerts filterable by `status`, `decision`, `account_id` |
| `PATCH` | `/api/alerts/{id}` | API Key | Analyst feedback (`OPEN` \| `CONFIRMED_FRAUD` \| `FALSE_POSITIVE`) |
| `GET` | `/api/metrics` | API Key | Decision counts, alert feedback stats, and `P50`/`P95`/`P99` latency |

<details>
<summary><strong>Example Requests & Responses</strong></summary>

#### `POST /api/transactions/score`

```bash
curl -X POST http://127.0.0.1:8001/api/transactions/score \
  -H "Content-Type: application/json" \
  -H "X-API-Key: dev-fraud-gateway-key" \
  -d '{
    "external_tx_id": "tx-98765",
    "account_id": "acc-42",
    "amount_cents": 250000,
    "currency": "USD",
    "merchant_category": "crypto",
    "country_code": "NG",
    "device_id": "dev-unknown",
    "ip_address": "192.168.1.50"
  }'
```

```json
{
  "external_tx_id": "tx-98765",
  "decision": "BLOCK",
  "risk_score": 0.42,
  "expected_loss_approve_cents": 157500,
  "expected_loss_block_cents": 1450,
  "reason_codes": ["HIGH_AMOUNT", "HIGH_RISK_MERCHANT"],
  "scoring_latency_us": 4
}
```

#### `GET /api/metrics`

```json
{
  "total_evaluated": 120,
  "decisions": { "approve": 102, "review": 10, "block": 8 },
  "alerts": {
    "open": 12,
    "confirmed_fraud": 5,
    "false_positive": 1,
    "false_positive_rate": 0.1667
  },
  "latency": {
    "p50_us": 4.0,
    "p95_us": 12.0,
    "p99_us": 25.0,
    "p50_ms": 0.004,
    "p95_ms": 0.012,
    "p99_ms": 0.025
  }
}
```

</details>

---

## Configuration

| Variable | Default | Description |
| :--- | :--- | :--- |
| `DATABASE_URL` | — | PostgreSQL connection string |
| `FRAUD_GATEWAY_API_KEY` | *(required, fail-closed)* | Shared secret for `X-API-Key` / `Bearer` auth |
| `FRAUD_LOSS_MULTIPLIER` | `1.5` | Chargeback/ops multiplier on approved fraud loss |
| `FALSE_POSITIVE_PENALTY_CENTS` | `2500` | Estimated customer friction cost (in cents) for blocking a valid tx |
| `BLOCK_LOSS_RATIO` | `2.0` | Ratio threshold where `BLOCK` is chosen over `REVIEW` |
| `HARD_BLOCK_RISK_THRESHOLD` | `0.75` | Risk probability at or above which `BLOCK` is forced |

---

## Quick Start

### Local Development

```bash
cp .env.example .env
# Set DATABASE_URL and FRAUD_GATEWAY_API_KEY in .env

laravel key:generate
laravel migrate
laravel dev
```

### Production Sidecar (Port `8001`)

Run the compiled release binary alongside your main app (e.g., Laravel PHP on port `8000`) and start the queue worker:

```bash
cargo build --release
./target/release/fraud-gateway serve --port 8001
./target/release/fraud-gateway queue:work
```

Or via Docker:

```bash
docker build -t fraud-gateway .
docker run -p 8001:8001 --env-file .env fraud-gateway
```

### Integrating from Laravel PHP

```php
$score = Http::withHeaders([
    'X-API-Key' => config('services.fraud_gateway.key'),
])->timeout(1.5)->post('http://127.0.0.1:8001/api/transactions/score', [
    'external_tx_id' => $tx->uuid,
    'account_id' => (string) $user->id,
    'amount_cents' => $amountCents,
    'currency' => 'USD',
    'merchant_category' => 'retail',
    'country_code' => $countryCode,
    'device_id' => $deviceId,
    'ip_address' => $request->ip(),
])->throw()->json();

if ($score['decision'] === 'BLOCK') {
    abort(403, 'Transaction blocked by risk policy.');
}
```

---

## Testing & Benchmark

```bash
# Unit + HTTP integration tests (11 tests)
cargo test

# Static analysis
cargo clippy --all-targets

# Reproducible release benchmark (2000 reqs, concurrency 32)
./scripts/bench.sh
```

### Measured Benchmark Results

Measured with `./scripts/bench.sh` (`ab -k -l -n 2000 -c 32` with `X-API-Key` against `cargo build --release` on `POST /api/transactions/score`, including PostgreSQL queue dispatch):

| Metric | Value |
| :--- | :--- |
| **Throughput** | `3621.73 req/s` (`2000` requests in `0.552s`, `0` failed) |
| **P50 Latency** | `8 ms` (`0.276 ms` mean per concurrent request) |
| **P95 Latency** | `11 ms` |
| **P99 Latency** | `32 ms` |
| **In-Process Scoring** | `~3 µs` (`scoring_latency_us`) |

---

See [PLAN.md](./PLAN.md) for the phased implementation checklist and [AGENTS.md](./AGENTS.md) for agent handoff notes.
