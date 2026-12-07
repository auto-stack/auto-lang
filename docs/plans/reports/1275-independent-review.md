# PLAN-1275 r4 Independent Final Review Report

- **Plan**: [1275-windows-ace-ui-vue-retirement.md](../archive/1275-windows-ace-ui-vue-retirement.md) (`PLAN-1275`, `r4`)
- **Date**: 2026-12-07
- **Reviewer**: `Independent PLAN-1275 Final Reviewer` (`research` subagent `d1e43bd5-34a2-4c04-9696-5d762016e860`)
- **Verdict**: **`approved`**

## 1. Audited Frozen Commits
- `auto-ui` (`master` <- `plan-1275-dev`): `c5f66863ce20dba767ba88ae5870fda1975889ea`
- `auto-man` (`master` <- `plan-1275-dev`): `5ad481d6b5e4e6ebabaf183202e6b40bfa3f4168`
- `auto-os` (`main` <- `plan-1275-dev`): `4abef0ad12a426fbf9a2aeba03a7a3287b13c3dc`
- `auto-lang` (`master` r4 plan baseline): `314c3a4a7e21972469b8493ce92644e9bd09037f`

## 2. `UI-01`–`UI-05` Verification Summary
- **Windows Default ACE Lanes**:
  - `auto-man/crates/auto/src/main.rs:145-194`: propagates `AUTO_UI_ACE_VUE=1` (`vue`) and `AUTO_UI_ENGINE=a2r` (`iced`) by default on `cfg!(windows)`.
  - `auto-man/crates/auto/src/cmd_watch.rs:285-327`: enables ACE watch fastpath by default on `cfg!(windows)`.
  - `auto-ui/crates/auto-ui-tools/src/vue.rs:9400-9426, 9634-9660`: defaults `ace_front` and `ace_vue_sfcs` to `cfg!(windows)`; `lane_list_spelling` (`9616-9620`) emits `[]` when following `=`.
- **Retired Legacy UI/VM/HTTP-VM Entrypoints (Named Refusals)**:
  - `AUTO_UI_ACE_VUE=0|false|no|legacy|vm` -> `ace.vue/legacy-retired`
  - `AUTO_ACE_CANDIDATE=0|false|no|legacy|vm` -> `ace.engine/legacy-retired` (unknown -> `ace.engine/unknown-engine`)
  - `-r vm` / `render=vm` / `run_file_dynamic_ui` / `--internal-vm-exec` without `ace|a2r|ac` -> `ace.ui/vm-retired`
  - `--internal-vm-http-server` -> `ace.ui/vm-http-retired`
  - `AUTO_BACKEND_IMPL=vm` / split-mode VM HTTP / `desktop_backends` `managed_process()` or `profile == "vm"` -> `ace.backend/vm-retired`
- **External & Scope Boundaries Verified**:
  - `plan980_ace_vue_tool_wiring` step `⑨c` failure traced to external `D:/autostack/auto-notes/src/front/components/fp_editor.at` (`notes-008` `.TogglePreview`), unrelated to `PLAN-1275`.
  - `auto-lang-core/src/{vm,trans,interpreter}` and `test_cases/` untouched (deferred to `PLAN-1277` per r4 ruling).
  - Non-blocking findings logged: (1) `generate_tsconfig` (`vue.rs:2171-2176`) still checks `AUTO_UI_ACE_VUE == "1"` directly (masked by `auto-man` propagation, relevant only to direct `auto-ui-tool` invocation without env); (2) several `retired on Windows` checks omit `cfg!(windows)` guards.
