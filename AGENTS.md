# AGENTS.md

Tauri 2 desktop app (macOS and Windows) with a React + TypeScript frontend. All application logic is Rust inside the app; there is no server. See `README.md` for the layout and commands.

## Rules

- Application logic goes in `crates/core`, which must not depend on Tauri. `src-tauri` only bridges commands to it.
- Never edit `src/bindings.ts` by hand. After adding or changing a `#[tauri::command]`, register it in `collect_commands![...]` in `src-tauri/src/lib.rs` and run `pnpm bindings`.
- Call Rust from the frontend through `commands` in `src/bindings.ts`, not through `invoke` directly.
- Before finishing a change, run `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `pnpm typecheck`.

## Agent skills

### Issue tracker

Issues and specs live as local markdown files under `.scratch/<feature-slug>/`. See `docs/agents/issue-tracker.md`.

- Issue IDs are `SYK-NN` (`SYK-01`, `SYK-02`, ...), one sequence for the whole repo. Issue files are `.scratch/<feature-slug>/issues/SYK-NN-<slug>.md`.
- Work on an issue happens on its own branch, `feature/SYK-NN`.
- Pull request titles are `SYK-NN: <task title>`.

### Triage labels

The five default triage roles (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`), recorded as a `Status:` line in each issue file. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.
