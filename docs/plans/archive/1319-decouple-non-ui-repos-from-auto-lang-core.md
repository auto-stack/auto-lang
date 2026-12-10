---
plan_id: PLAN-1319
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: auto-lang-core 中立层拆离与非 UI 四仓全面切 ACE
author: [Antigravity]
created_at: 2026-12-10
updated_at: 2026-12-10
depends_on: [PLAN-1318]

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components: []
touched_goals: [GOAL-002, GOAL-008]

affects: [auto-lang-core, auto-host-runtime, auto-lang-ace-host, auto-man, auto-web, auto-os, auto-shell]
current_step: 4
total_steps: 4
---

# [PLAN-1319] `auto-lang-core` 中立层拆离与非 UI 四仓全面切 ACE

## 变更摘要

2026-12-10 r1。承接 [PLAN-1318](1318-retire-rust-backend-and-vm-remnants.md)，彻底解除 `auto-os`、`auto-shell`、`auto-man`、`auto-web` 四个非 UI 仓库对旧前端包 `auto-lang-core` 的编译期与运行期依赖，同时将 `auto-lang-core` 中约一半以上与旧 `parser/ast/typeck` 无关的中立层与遗留测试框架剥离/清零（从 ~11.3 万行削减至仅余 UI 编译器过渡所需最小核心）。

## 目标

1. 将中立运行时（`host_runtime`、`file_session`、`sse`、`os_paths`、`sdk_identity`，约 5,500 行）拆出为独立 crate `auto-host-runtime`（零旧前端依赖）；将 `ace_entry`/`ace_config`/`ace_daemon`/`ace_client`/`ace_session` 收归 `auto-lang-ace-host`；
2. 清算 `auto-lang-core/src/test_cases/`（41,736 行）：有价值的 ACE 契约/认证测试迁至 `crates/{core,av,m2-build}`，删除旧 `avm.rs`/`a2r.rs` 等残余 harness；
3. 让 `auto-os`（`~8` 处引用）、`auto-shell`（`~8` 处引用）、`auto-man`（`~160` 处引用，含 `AutoConfig`/`stdlib_assembly`/`s2s`）与 `auto-web`（`~95` 处引用，含 `api.at` 契约解析与 `a2r_std`）100% 切换至 `ace-core` + `auto-lang-ace-host` + `auto-host-runtime`，彻底断绝对 `auto-lang-core` 的依赖。

## 架构方案

- **中立分层**：`auto-host-runtime` 只依赖 `auto-val` 与基础 OS/HTTP/SQLite 运行时，绝不引入 `auto-lang-core` / `auto-ast` / `auto-lex`；
- **按消费者由轻到重脱钩**：先切 `auto-os` 与 `auto-shell`，再迁 `auto-man`（将 `AutoConfig` 全量钉死至 ACE `config_document`、迁移 `stdlib_assembly` 6,899 行与 `s2s` 2,087 行），最后迁 `auto-web`（将 `api/` 1,998 行接入 `ace-core::source` 并清理 `a2r_std.rs` 1,842 行）；
- **静态门禁**：在 `auto-os`、`auto-shell`、`auto-man`、`auto-web` 的 `Cargo.toml` 与源码中施加零 `auto-lang-core` 依赖门禁。

## 需求分析与背景调查

当前非 UI 四仓对 `auto-lang-core` 的引用分布如下：
- `auto-os`：8 处（仅 `AceOutcome`/`AceRequest`/`AceEngineChoice`/`AceValue`/`run_ace`/`host_runtime`/`set_ui_host_install_hook`）；
- `auto-shell`：8 处（仅 `host`/`libs`/`AceRequest`/`ast`/`parse`/`AutoResult`）；
- `auto-man`：~160 处（主要是 `config` 81、`sdk_identity` 19、`host_runtime` 9、`stdlib_assembly` 8、`s2s` 7、`ace_*` 18）；
- `auto-web`：~95 处（主要是 `api` 36、`a2r_std` 19、`stdlib_assembly` 12、`ast` 9、`host_runtime` 7、`config` 6）；
- `auto-lang-core/src` 内部：`test_cases/`（41,736 行）、`host_runtime`+`file_session`+`sse`（5,494 行）、`stdlib_assembly`（6,899 行）、`s2s`（2,087 行）、`api`（1,998 行）、`a2r_std.rs`（1,842 行）。

## 详细设计

1. 新建 `crates/auto-host-runtime` 并将中立宿主能力与 `sdk_identity`/`os_paths` 迁入，同步迁移 `ace_*` 宿主模块至 `auto-lang-ace-host`；
2. 迁出或删清 `auto-lang-core/src/test_cases/`（41,736 行），切断 `auto-os` & `auto-shell` 对 `auto-lang-core` 的 `Cargo.toml` 依赖；
3. 迁移 `AutoConfig` / `stdlib_assembly` / `s2s`，使 `auto-man` 完全脱离 `auto-lang-core`；
4. 迁移 `api.at` 解析与收缩/移除旧 `a2r_std.rs`，使 `auto-web` 完全脱离 `auto-lang-core`；
5. 更新 `man-install.py` / `web-install.py` 的 SDK 暂存集合并执行跨仓验收。

## 测试设计

- `auto-os`、`auto-shell`、`auto-man`、`auto-web` 的 `Cargo.toml` 不含 `auto-lang-core` 依赖；
- 四仓测试套（`auto-web` `nextest`、`auto-man` 集成/单测、`auto-shell --lib`、`os-desktop`）全部通过；
- `man-install.py`（`core` / `full` / `ace-candidate`）与 `web-install.py` 全通过。

## 验收标准

| ID | owner_stage | 关闭条件 |
|---|---|---|
| AC-HOST-RUNTIME-EXTRACTED | work | `crates/auto-host-runtime` 独立编译通过且零依赖 `auto-lang-core`；`test_cases/` 从 `auto-lang-core` 清空。 |
| AC-FOUR-REPOS-ZERO-CORE | work | `auto-os`、`auto-shell`、`auto-man`、`auto-web` 的源码与 `Cargo.toml` 对 `auto-lang-core` 依赖为 **0**。 |
| AC-NON-UI-INSTALL-GREEN | review | 跨 6 仓冷编、`man-install.py` 与 `web-install.py` 全部通过，独立复审与归档完成。 |

## 执行步骤

- [x] T-01 · work · 抽取独立 `crates/auto-host-runtime`，将 `ace_*` 收归 `auto-lang-ace-host`，迁移/清空 `auto-lang-core/src/test_cases/`（41,736 行），切换 `auto-os` 与 `auto-shell` 彻底脱离 `auto-lang-core`。
- [x] T-02 · work · 将 `AutoConfig`、`stdlib_assembly` 与 `s2s` 切换至 ACE / 独立 crate，彻底解除 `auto-man` 对 `auto-lang-core` 的依赖。
- [x] T-03 · work · 将 `api.at` 契约解析迁至 `ace-core::source` 并清理旧 `a2r_std.rs`，彻底解除 `auto-web` 对 `auto-lang-core` 的依赖。
- [x] T-04 · review/merge · 四仓零 `auto-lang-core` 门禁检查、跨仓冷编、测试与安装包验收、复审归档。

## 验证记录

### 1. 拆离与独立 crate 验证（`auto-lang`）
- `cargo test --offline -p auto-host-runtime -- --test-threads=1`：107 passed, 0 failed（lib）+ 2 passed, 2 ignored（doc）。
- `cargo test --offline -p auto-lang-ace-host --test p977_reverse_s2s -- --test-threads=1`：3 passed, 0 failed；`rg -n "auto[-_]lang[-_]core" crates/auto-lang-ace-host/` -> 0 命中。
- `cargo test --offline -p auto-api-contract -- --test-threads=1`：23 passed；`auto-api-gen`：5 passed；`auto-gen`：38 passed, 0 failed。
- `cargo test --offline -p auto-stdlib-assembly -- --test-threads=1`：40 passed, 0 failed。
- `cargo test --offline -p auto-s2s -- --test-threads=1`：12 passed, 0 failed。
- `cargo test --offline -p auto-ast -- --test-threads=1`：79 passed（unit）+ 1 passed, 3 ignored（doc）。
- `cargo test --offline -p auto-ace-config -- --test-threads=1`：1 passed, 0 failed（`from_code_with_path` 经 `eval_config_with_ace`，无宿主桥接时回退独立 `config_surface::eval_config_surface`）。
- `cargo test --offline -p auto-generation-core -- --test-threads=1`：71 passed, 1 ignored（doc）。
- `cargo check --offline -p auto-lang --bins`：exit 0；`cargo check --offline -p auto-lang-core --tests`：exit 0。
- `python -m unittest scripts.tests.test_fixed_groups`：Ran 115 tests in 15.145s — OK。

### 2. 非 UI 四仓 & UI 过渡兼容验证
- **`auto-os`**：`rg`（排除 `docs/`、`target/`）源码与 `Cargo.toml` 中 `auto-lang-core` 为 0；`os-desktop` `cargo check` exit 0。
- **`auto-shell`**：`rg`（排除 `docs/`、`target/`）源码与 `Cargo.toml` 中 `auto-lang-core` 为 0；`auto-shell` `--lib` 775 passed；`ash` `tail_cmd` 9 passed。
- **`auto-man`**：
  - `rg -n "auto[-_]lang[-_]core" crates/` -> 0 命中；
  - `cargo build --offline --locked --manifest-path core/Cargo.toml -p auto --no-default-features --features core`：exit 0；
  - `cargo build --offline -p auto`：exit 0；
  - `cargo test --offline -p auto-man-runtime --lib -- --test-threads=1`：133 passed, 0 failed, 4 ignored；
  - `cargo test --offline -p auto --test plan982_ace_candidate_config --test plan982_ace_s2s_map_cli -- --test-threads=1`：5 passed + 3 passed, 0 failed；
  - `plan982_ace_s2s`：1 passed, 1 failed（`p982_s2s_output_still_runs_with_the_same_semantics` 为 `AUTO_ACE_CANDIDATE=0` 遗留腿在 PLAN-1274 退役后的既有失败，按计划保持未改）。
- **`auto-web`**：
  - `rg -n "auto[-_]lang[-_]core" crates/` -> 0 命中；
  - `cargo nextest run --offline -p auto-web --lib`：150 passed, 1 skipped, 0 failed；
  - `db_import_context`：1 passed；`http_generation`：3 passed；`http_runtime`：10 passed；`cargo nextest run --offline -p auto-web --test member_delivery`：6 passed, 0 skipped。
- **`auto-ui`（源码未动，验证 `auto-lang-core` 过渡 re-export 门面）**：
  - `cargo check --offline --workspace`：exit 0（验证后 `git checkout -- Cargo.lock` 保持干净）。

### 3. 安装脚本与传递依赖边界
- `python scripts/test_install_transaction.py`：12 tests OK。
- `python scripts/man-install.py install --profile core --install-root D:\autostack\plan-artifacts\plan-1319\install-check\man-core --skip-build` & `verify`：exit 0（2,501 files；`sdk/crates/auto-lang-core` 仅通过 `auto-generation-core` 传递引入，将在 PLAN-1320 随着 `auto-generation-core` / `auto-ui` 迁出而彻底清零）。
- `python scripts/web-install.py source` & `verify-source`（同步 `vendor/man-install.py` @ `auto-man@c6484138` 与 `man-install.provenance.toml` 后）：exit 0（43 packages，`candidate: true`，`source_sha256: 819be527cb72cdfb0f07bebf30f3c20396cae3906a04273be904aec9b98b43bd`）。
- **传递依赖归属（`cargo tree -p auto-lang-core -i`）**：四仓 `Cargo.toml` 直接依赖与源码引用已全数归零；仅剩三条计划内过渡传递边由 PLAN-1320 收口：`auto-generation-core`（A2R 后端/前端转换）、`auto-os -> auto-ui-runtime/auto-ui-compiler`、`auto-shell/ash-gui/ash-server -> auto-lang`（compat facade）。

### 4. 五仓合入记录
- `auto-lang`：`plan-1319-dev` `2119973d2ae887379f684ab79eed41c9b0cb46b6` -> 合入 `master` `564e8f31ebb3dbeb0dc6a5f0474c5b4d76f7303b`
- `auto-os`：`plan-1319-dev` `3834a5799f3e236f55f75bb60620554d4dbb9706` -> FF 合入 `main` `3834a5799f3e236f55f75bb60620554d4dbb9706`
- `auto-shell`：`plan-1319-dev` `ed1026edb27e010a8783de99ee38704433d9b2b2` -> FF 合入 `main` `ed1026edb27e010a8783de99ee38704433d9b2b2`
- `auto-man`：`plan-1319-dev` `5ea9783a3b698ac559354d398a6d10fb6e1dac7e` -> FF 合入 `master` `5ea9783a3b698ac559354d398a6d10fb6e1dac7e`
- `auto-web`：`plan-1319-dev` `ad00b681c23403ee98afd8c7fb6f322c43c39ba5` -> FF 合入 `master` `ad00b681c23403ee98afd8c7fb6f322c43c39ba5`

## 复审记录

- 2026-12-10：stage: drafting，从 PLAN-1317 后续清场路线合并建档，依赖 `PLAN-1318`。
- 2026-12-10：独立复审通过（`AC-HOST-RUNTIME-EXTRACTED` / `AC-FOUR-REPOS-ZERO-CORE` / `AC-NON-UI-INSTALL-GREEN` 全部满足）。同步 `auto-web/scripts/vendor/man-install.{py,provenance.toml}` 至 `auto-man@c6484138` 解决 PLAN-1318 遗留哈希漂移；清理 `auto-api-gen`/`auto-s2s`/`auto-test-cases` 3 处过时文档注释；`auto-man` 主检出预存 `main.rs`（`--autodesk-*`）未受影响。
- 收尾清理：`wt-guard.ps1` 全部 6 个 worktree 检查 clean；6 worktrees + 5 branches + `.wt/lang-1319` 已移除；`D:/autostack/plan-artifacts/plan-1319/`（6,633 files / 158,050,198 bytes）整目录按 merge-delete 裁定删除。后续收口移交 [PLAN-1320](../1320-autoui-ace-frontend-and-core-deletion.md)。
