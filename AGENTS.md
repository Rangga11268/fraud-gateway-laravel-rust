# Agent Handoff Guide — `fraud-gateway`

You are continuing work on **Fraud Gateway**, a first **Laravel for Rust** (`laravel-rust`) project for user `darellrangga` on **Fedora Linux 45 (KDE Plasma)**.

## Host Environment Facts (Verified 2026-12-02)

- **Workspace:** `/home/darellrangga/Projects/fraud-gateway`
- **Rust toolchain (`rustc` / `cargo`):** Not installed yet. Install via `rustup` in Phase 0.
- **Laravel CLI (`laravel`):** Check `which laravel` / `~/.laravel/bin/laravel`; install via `curl -fsSL https://laravel.com/install.sh | sh` if missing.
- **PostgreSQL:** `psql (PostgreSQL) 18.3` is installed on the host. Check if the service is running before running migrations.
- **Language preference:** Communicate with the user in **Indonesian** (concise, technical, practical).

## Rules for Executing `PLAN.md`

1. **Read `PLAN.md` first** and work phase by phase, updating `[ ]` → `[x]` as each item is verified complete.
2. **Do not overwrite** `README.md`, `PLAN.md`, or `AGENTS.md` when running `laravel new --rust`. Scaffold into a temp directory first if needed, then move files into this workspace.
3. **Check official Laravel Rust docs/generated files** before assuming APIs, traits, or CLI subcommands (`laravel-rust` just entered public beta on 2026-12-01).
4. **Keep it lean:** No unnecessary abstractions or extra dependencies unless needed for a clear requirement in `PLAN.md`.
5. **Verify every phase:** Run `cargo test` / `laravel test` and real HTTP checks before marking a phase done.
