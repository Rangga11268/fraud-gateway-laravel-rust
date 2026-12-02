# Fraud Gateway (Laravel Rust)

Real-Time Transaction Fraud Scoring & Ingestion Gateway built with **Laravel for Rust** (`laravel-rust`).

Inspired by the *StreamGuard* real-time fraud detection architecture: low-latency transaction evaluation using sliding-window features and an asymmetric cost matrix, paired with asynchronous persistence and alerting via Laravel Rust queues.

## Goals

- Sub-millisecond / low-millisecond API scoring latency (`P50` / `P99` tracked).
- Strict compile-time type safety and input validation for incoming transactions.
- Asynchronous PostgreSQL logging & high-risk alert dispatch so the hot scoring path stays fast.
- Reproducible load/latency benchmark comparing throughput and tail latency.

## Planned Tech Stack

- **Framework:** Laravel for Rust (`laravel-rust`, public beta)
- **Language:** Rust (`rustc` / `cargo` via `rustup`)
- **Database:** PostgreSQL 18.3 (already installed on host)
- **Queue / Async Worker:** Laravel Rust Queue

## Planned API Surface (MVP)

| Method | Endpoint | Purpose |
| :--- | :--- | :--- |
| `GET` | `/api/health` | Service & DB health check |
| `POST` | `/api/transactions/score` | Validate payload, compute risk score + asymmetric-cost decision (`APPROVE` / `REVIEW` / `BLOCK`), dispatch async log job |
| `GET` | `/api/metrics` | Aggregated counts, decision breakdown, and P50/P95/P99 scoring latency |
| `GET` | `/api/alerts` | List flagged (`REVIEW` / `BLOCK`) transactions |

## Quick Start (After Phase 0 Setup)

```bash
# 1. Install Rust toolchain (if not installed) & Laravel CLI
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
curl -fsSL https://laravel.com/install.sh | sh

# 2. Scaffold & run (see PLAN.md Phase 0 for exact non-destructive steps)
laravel migrate
laravel dev
```

## Sidecar Integration (Laravel PHP -> Fraud Gateway)

Run the gateway + queue worker on port `8001` (avoiding port `8000` if occupied by your main app):

```bash
./target/release/fraud-gateway serve --port 8001
./target/release/fraud-gateway queue:work
```

All protected endpoints (`/api/transactions/score`, `/api/alerts`, `/api/metrics`) require `X-API-Key: <FRAUD_GATEWAY_API_KEY>` or `Authorization: Bearer <FRAUD_GATEWAY_API_KEY>`:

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

## Benchmark Results

Measured with `./scripts/bench.sh` (`ab -k -l -n 2000 -c 32` with `X-API-Key` against `cargo build --release` on `POST /api/transactions/score`, including PostgreSQL database queue dispatch):

- **Throughput:** `3621.73 req/s` (`2000` requests in `0.552s`, `0` failed)
- **P50 latency:** `8 ms` (`0.276 ms` mean per concurrent request)
- **P95 latency:** `11 ms`
- **P99 latency:** `32 ms`
- **In-process scoring engine:** `~3 µs` (`scoring_latency_us`)

See [PLAN.md](./PLAN.md) for the full phased implementation checklist and [AGENTS.md](./AGENTS.md) for agent handoff instructions.
