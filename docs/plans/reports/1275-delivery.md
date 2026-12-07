# PLAN-1275 Delivery Report — Windows AutoUI, Vue Desktop Switch & Legacy Entry Retirement

- **Plan**: [1275-windows-ace-ui-vue-retirement.md](../archive/1275-windows-ace-ui-vue-retirement.md) (`PLAN-1275`, `r4`, `status: archived`)
- **Date**: 2026-12-07
- **Review Verdict**: `approved` ([1275-independent-review.md](1275-independent-review.md))

## 1. Landed Commits
| Repo | Branch | Commit | Scope |
|---|---|---|---|
| `auto-ui` | `master` | `c5f66863ce20dba767ba88ae5870fda1975889ea` | Windows-default ACE Vue (`vue.rs` + `lane_list_spelling` fix), retired `--internal-vm-http-server`, `--internal-vm-exec` without `ace\|a2r\|ac`, `AUTO_BACKEND_IMPL=vm`, split-mode VM HTTP, `desktop_backends` `managed_process`/`profile=="vm"`, `run_file_dynamic_ui`, and `plan1275_windows_ui_retirement` tests |
| `auto-man` | `master` | `5ad481d6b5e4e6ebabaf183202e6b40bfa3f4168` | Windows-default ACE Vue/Iced/Watch propagation (`main.rs`, `cmd_watch.rs`), `-r vm` & legacy dynamic UI interpreter refusals (`main.rs`, `cmd_run.rs`), and CLI negative controls |
| `auto-os` | `main` | `4abef0ad12a426fbf9a2aeba03a7a3287b13c3dc` | `test_vue_desktop_track.py` updated for Windows-default ACE Vue verification (`038-minesweeper` `a2x_rt` emission + `AUTO_UI_ACE_VUE=0` refusal) |

## 2. Verification Receipts
| Suite | Command / Scope | Result |
|---|---|---|
| `auto-ui` build | `cargo build --offline -p auto-ui-tools --bin auto-ui-tool` | `exit 0` |
| `auto-ui` tests | `plan1072_vue_web` (8/8), `plan1073_tauri_wiring -- --test-threads=1` (3/3), `plan124_ace_vue_routes` (3/3), `plan1275_windows_ui_retirement` (2/2), `plan980_010_form_short` (1/1), `web_consumers` (1/1) | `18/18 PASS` |
| `auto-ui` (`plan980_ace_vue_tool_wiring`) | Steps `①`–`⑨b` PASS; step `⑨c` failed on external `D:/autostack/auto-notes/src/front/components/fp_editor.at` (`notes-008` `.TogglePreview` drift) | `pre-existing external drift` |
| `auto-man` build | `cargo build --offline -p auto --bin auto` | `exit 0` |
| `auto-man` tests | `plan005_av_ui_cli -- --test-threads=1` (11/11), `plan982_default_switch_cli` (5/5), `plan982_iced_ui_cli` (4/4), `plan982_vue_ui_cli` (4/4), `plan982_ace_watch_fastpath p982_watch_never_spawns_cargo_or_rustc` (1/1) | `25/25 PASS` |
| `auto-os` Vue desktop track | `python scripts/tests/test_vue_desktop_track.py` (`AUTO_OS_CANDIDATE_DIR`, `AUTO_LANG_ROOT`, `AUTO_OS_APPS_ROOT`) | `4/4 PASS` (`64.638s`) |

## 3. Canonical Spec Updates
- [m2-autoui.md](../../specs/ace-migration/m2-autoui.md) (`SD-UI`)
- [m2-release.md](../../specs/ace-migration/m2-release.md) (`SD-RELEASE`)
- [m2-retirement.md](../../specs/ace-migration/m2-retirement.md) (`SD-RETIRE`)

## 4. Boundaries & Handoff to `PLAN-1277`
- Unmigrated Vue apps (e.g., `011-calculator`, `012-clock`) now fail closed with `ace.vue-lane-unsupported` on Windows rather than falling back to the retired legacy Vue emitter.
- Physical deletion of `auto-lang-core/src/{vm,trans,interpreter}`, `test_cases/`, whole-crate replacement of `auto-ui-runtime` (including `back_proxy`), and promotion of `experimental/` remain scoped to [PLAN-1277](../1277-ace-age-experimental-promotion.md) after in-flight worktrees (`1252`/`1143`/`1273`/`1279`) merge.
