# PLAN-1274 Delivery Report (T-07)

- **Plan**: `PLAN-1274` — Windows ACE CLI、服务与 Rust 转译默认切换
- **Date**: 2026-12-07
- **Status**: Delivered & Archived

## Landed Revisions

| Repo | Branch | Landed Commit | Summary |
|---|---|---|---|
| `auto-lang` | `master` | `3cf454e9b1` (code baseline `3f9a9926f30c`) | Plan baseline; zero Rust code changes (reuses Stage 1 `cargo t all` evidence). |
| `auto-man` | `master` | `659ac25` | Retired `AUTO_ACE_CANDIDATE=0/legacy`, `AUTO_CONFIG_ENGINE=legacy/vm`, `AUTO_ACE_RUST=legacy/vm`, `--server vm`; defaulted Rust/watch/config/script to ACE; fixed `man-install.py` `ace-candidate` `experimental/ase-m0` staging. |
| `auto-shell` | `main` | `e5aea62` | Switched `ScriptEngine::default()` to `Av`; removed `AutovmReplSession` from `Shell`; enforced `ash.engine/autovm-retired` in CLI, worker, and HTTP server. |
| `auto-web` | `master` | `9f2f1d4` | Extracted standalone `code_region_mask` (decoupled from `RustTrans`); added `validate_engine()` (`ace.web/legacy-retired`, `ace.web/unknown-engine`) and default A-slice ACE A2R routing. |

## Verification Evidence

- `auto-man`:
  - `cargo test --offline -p auto-man-runtime --lib`: 133 passed, 0 failed, 4 ignored (12.24s)
  - `cargo test --offline -p auto --test plan982_ace_watch_fastpath`: 4/4 passed (374.44s); `p982_watch_never_spawns_cargo_or_rustc` re-verified 1/1 after `659ac25` fix
  - `cargo test --offline -p auto --test plan982_ace_candidate_config --test plan982_ace_config_b --test plan982_av_http_service`: 5/5 + 2/2 + 17/17 passed
  - `cargo test --offline -p auto --test plan982_default_switch_cli --test plan982_rust_multifile_cli`: 5/5 (2.09s) + 3/3 (0.62s) passed after `659ac25` fix
  - `cargo check --offline --manifest-path core/Cargo.toml`: exit 0 (5m 52s)
- `auto-shell`:
  - `cargo test --offline --manifest-path ash-gui/ash-server/Cargo.toml --test script_engine_selection`: 7/7 passed (0.56s)
  - `cargo test --offline --manifest-path ash/Cargo.toml -p auto-shell --lib`: 775/775 passed (2.97s)
  - `cargo test --offline --manifest-path ash/Cargo.toml -p ash --test ace_repl --test ace_script`: 7/7 (32.58s) + 27/27 (6.68s on `ace_script` after `e5aea62` fix) passed
  - `cargo check --offline --manifest-path ash/Cargo.toml -p auto-shell -p ash`: exit 0
- `auto-web`:
  - `cargo test --offline -p auto-web --lib ace_a2r_lane`: 5/5 passed (0.05s)
  - `cargo test --offline -p auto-web --test http_runtime`: 10/10 passed (3.39s)
  - `cargo test --offline -p auto-web --test http_generation`: 3/3 passed (33.29s)
  - `cargo test --offline -p auto-web --test db_import_context`: 1/1 passed (637.63s)
- Downstream build checks:
  - `auto-ai` (`cargo check --offline`): exit 0 (37.01s)
  - `auto-down/autodown/packages/engine/rust` (`cargo check --offline`): exit 0 (1.88s)
- `auto-lang` baseline:
  - Rust sources unchanged from Stage 1 `cargo t all` (`3f9a9926f30c`: `32 PASS / 2 FAIL (known D-1108-03 aac_baseline + auto-tool-execution timing flake 1/1 PASS replay) / 2 NOT_APPLICABLE`, 4861 executed items).

## Spec Sync

- `docs/specs/ace-migration/m2-man-gen.md` (`SD-CLI`)
- `docs/specs/ace-migration/m2-web.md` (`SD-SERVICE`)
