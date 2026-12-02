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

## Benchmark Results

Measured with `./scripts/bench.sh` (`ab -k -l -n 2000 -c 32` against `cargo build --release` on `POST /api/transactions/score`, including PostgreSQL database queue dispatch):

- **Throughput:** `3313.44 req/s` (`2000` requests in `0.604s`, `0` failed)
- **P50 latency:** `9 ms` (`0.302 ms` mean per concurrent request)
- **P95 latency:** `11 ms`
- **P99 latency:** `30 ms`
- **In-process scoring engine:** `~3 µs` (`scoring_latency_us`)

See [PLAN.md](./PLAN.md) for the full phased implementation checklist and [AGENTS.md](./AGENTS.md) for agent handoff instructions.
