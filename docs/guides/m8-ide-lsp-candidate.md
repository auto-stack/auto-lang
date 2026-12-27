# M8-B1 · IDE / LSP 与长驻增量编辑 AACE 净仓候选实证指南（Spark Linux ARM64）

[PLAN-1511](../plans/1511-m8-b1-ide-lsp-incremental-aace-candidate.md) · [M8 专项路线图 §3](../design/strategy/v06-m8-delivery-roadmap.md#batch2) · [M8 候选台账](m8-candidate-inventory.md) · [M6 统一服务签收清单 `SVC-02`/`SVC-14`](m6-service-signoff-checklist.md) · [验收脚本 `m8_b1_lsp_verify.py`](../../scripts/m8_b1_lsp_verify.py) · [快速负控自测 `test_m8_b1_lsp_verify.py`](../../scripts/test_m8_b1_lsp_verify.py)

> **定位与红线声明**：本文记录 **PLAN-1511（M8-B1）** 在 **Spark Linux ARM64（`aarch64-unknown-linux-gnu`）** 上基于最新 M8 生成式前端锁件（`auto-parser@58dfaa8437`，`handwritten_syntax_files = 0`）完成的 **IDE / LSP 与长驻增量编辑会话** 净仓 AACE 候选实证结果。
> - 产品默认保持 **RACE**（默认路径 `zero_aace_invocations = true`），AACE 仅在显式启用时激活；
> - 全程严禁触碰主仓 `auto-ui` 的 `spark-desktop-parity` 工作分支（`8909a68b721e85bf21a348e9486b166a57be5c3b`，运行前后零变更）；所有 `auto-ui` 验证均在独立临时目录 `$P/ro-ui-b1` 下以只读 detached worktree（`auto-ui@7628a783`，tag `v0.6-M6`，0 符号链接）执行，并在 `finally:` 中强制移除，`leftover_worktrees = 0`、`lingering_processes = 0`；
> - `ui290_v01` 断言代码更新严格留交 **M8.5**（`auto-ui` `spark-desktop-parity` 合入后由 `auto-ui` 自身核销），本文与结构化收据 `b1-lsp-report.json`（Schema `m8.b1-lsp-verify/1`）仅诚实记录 M8 生成式 `gen1-release` 下的精确观测实态。

---

## 1. 实证基线与新鲜制备身份（`m8.b1-lsp-verify/1`）

| 维度 | 实测值 |
|---|---|
| 目标平台 | `aarch64-unknown-linux-gnu`（`Linux spark-805f 6.11.0-1014-nvidia #14-Ubuntu SMP aarch64`） |
| 工具链 | `rustc 1.100.1 (20ddd0171 2026-11-25)` · `CARGO_NET_OFFLINE=true` · `RUSTC_WRAPPER=""` |
| `auto-lang` 基面 | `master@f7943b9dbb`（`Cargo.lock` SHA-256: `5cc066a37f65ab6f…`） |
| `auto-parser` 锁件 | `main@58dfaa8437e86ce0dab69cc2ab81883684975d03`（`profile_identity.rs` 与新鲜制备 `profile-aac/manifest.json` 双向一致） |
| 只读 `auto-ui` 基面 | `v0.6-M6` → `7628a783df4db4a24dc2f4bf481d9e0c4078cdf1`（`auto-ui` 主检出 `spark-desktop-parity@8909a68b72` 零触碰） |
| 协同只读仓 | `auto-down@ec81459e1b` · `auto-web@f5ea2536d5` |
| M8 生成式 `gen1-release` | `$HOME/autostack/plan-artifacts/plan-1509/gen1-release`（`frontend_mode = "generated-auto-av"`, `handwritten_syntax_files = 0`, `compiler_digest = 645dfa1faf4b5226…`） |
| 依赖与 M8 净仓门禁 | `aace-module-dependencies.py --check --check-m8-isolation` **PASS**（`violations = 0`，`auto-host-runtime` 67 `.rs` 0 禁用边） |

### 1.1 新鲜制备的前端配置身份（`$P/m8-b1/prep`）

全部长驻会话与单次检查前端包均由当前 M8 提交（`auto-parser@58dfaa8437`）现场制备：

| 制备产物 | 配置 | 实测身份 / 摘要 |
|---|---|---|
| `profile-aac` | `prepare-m4-profile aac` | `auto_parser_commit = 58dfaa8437…`, `modules_digest = 7d3eba07cf37e1de…` |
| `m5ps-ordinary` | `m5-project-session prepare --config rules-v1` | `9a98f7af01085311bf297fcfe6d955546fb83d168ba1030d030f6eb3d6693083` |
| `m5ps-component` | `m5-project-session prepare --config rules-age-component-v1` | `7779e52b3dc1b1ce5e032bb7cd397dab282d5379767ebe633ae95116802e4ba4` |
| `m5ps-package` | `m5-project-session prepare --config rules-age-package-v1` | `9f25c446d9a3aeed5909a3663e7a308b4f837e8e9bd5cbfadd88859b2deb739d` |
| `m4pc-ordinary` | `m4-project-check prepare --config rules-v1` | `9f763caeed684c3a69697dd96b19520a036f84c55d8b4fffaca5bc6b2bb42b1e` |
| `m4pc-component` | `m4-project-check prepare --config rules-age-component-v1` | `5dbc97e92f9867d46449434050369a1b3112dfe21916fbbdbe3981c82adcfbc0` |
| `m4ce-identity.json` | `m4-checked-events prepare --gen1 <plan-1509/gen1-release>` | SHA-256 `323622da2ebb63a46a5602493a88cb45c22d36b7cdb84278ebf98260fc3072b8` |

---

## 2. 语言仓 IDE / LSP 与增量编辑实测矩阵（8/8 套件，109/109 全绿）

| 套件键 | 执行目标 | 通过 / 失败 / 忽略 | 耗时 (s) | 覆盖能力与净仓要点 |
|---|---|---:|---:|---|
| `m5_host_session` | `ace-aac-syntax-conformance --features m4-generated-driver --example m5-host-session` | `21 / 0 / 0` | `92.024` | UTF-16 诊断、两文件编辑修复、组件/普通配置切换、取消/迟到拒覆、同进程重启恢复与 30 轮资源清零 |
| `verify_joint` | `m5-host-session verify-joint`（联合 `M5PS/1` + `M4CE/1`） | `1 / 0 / 0` | `2.454` | `status=ok`, `session_exit=0`, 终态 `STATS sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0` |
| `m6_session_consumer` | `auto-host-runtime --example m6_session_consumer` | `1 / 0 / 0` | `5.649` | 零 RACE 依赖中性门面消费 `M5PS/1` + `M4PC/1` 对照、`hold` 释放与关闭清零（`impl=auto ops=8 checks=2`） |
| `auto_ape_lsp` | `cargo test --offline --locked -p auto-ape --lib lsp` | `3 / 0 / 0` | `0.204` | `auto-ape` 默认零 RACE 依赖：stdio JSON-RPC 生命周期、SHA-256 与权限控制、UTF-16 坐标/符号/定位/格式化、会话深度桥与撤销回收 |
| `auto_ape_full` | `cargo test --offline --locked -p auto-ape --lib` | `40 / 0 / 0` | `0.623` | `auto-ape` 全量编辑器标签、增量语法视口、语言智能补全/悬停/陈旧拒控、文档事件防抖与扩展隔离 |
| `aac_syntax_incremental` | `ace-aac-syntax-conformance --features portable-frontend --test portable_frontend m4::incremental` | `17 / 0 / 0` | `27.168` | 增量词法/语法复用、边界失效与编辑后重解析一致性 |
| `aac_syntax_editor_diagnostics` | `ace-aac-syntax-conformance --features portable-frontend --test portable_frontend m4::editor_diagnostics` | `23 / 0 / 1` | `69.273` | UTF-16 编辑器诊断投影、跨文件清零、重复开关/世界重置与定界符错误记录（1 条 `#[ignore]` 为旧手写机 48s 原生标注用例） |
| `default_race_m5_ace_impl` | `auto-lang-ace-host --test m5_ace_impl`（scrubbed env） | `3 / 0 / 0` | `5.207` | 清除全部 AACE 环境变量后默认 RACE 轨道零受扰 |

### 2.1 长驻会话终态资源清零与零泄漏实证

- `verify-joint` 终态实读：`STATS sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0`；
- `m6_session_consumer` 实读：`m6_session_consumer: ok conn_gen=1 impl=auto ops=8 checks=2 sent=926B recv=5490B confirmed_releases=1 confirmed_closes=1`；
- 进程审计：`lingering_processes = []`（`0` 个残留子进程）。

---

## 3. 只读隔离 `auto-ui@7628a783` `auto-lsp`（UI-294）对照实证（5/5 套件，42/42 全绿）

在 `$P/ro-ui-b1` 下以零符号链接（`symlink_count = 0`）独立挂载 `auto-ui@7628a783` + 当前 `auto-lang` + `auto-parser@58dfaa8437` + `auto-down@ec81459e1b` + `auto-web@f5ea2536d5`，对接 §1.1 新鲜制备的 M8 前端包执行全部 UI-294 LSP 套件与 `m4_aace_checked_events` 兄弟套件：

| 套件键 | 执行命令（只读 `ro-ui-b1/auto-ui`） | 启用模式 | 通过 / 失败 / 忽略 | 耗时 (s) | 结论 |
|---|---|---|---:|---:|---|
| `ui294_m6_lsp_session` | `cargo test --offline --locked -p auto-lsp --test m6_aace_lsp_session` | 显式 AACE (`M6_AACE_UI=1`) | `8 / 0 / 0` | `88.973` | M8 `M5PS/1` 长驻 LSP 会话全绿、零 RACE 回落 |
| `ui294_legacy_m4pc_ordinary` | `cargo test --offline --locked -p auto-lsp --test m4_aace_diagnostics` | 显式 AACE (`M4_AACE_LSP=1`, `rules-v1`) | `10 / 0 / 0` | `13.498` | 普通工程 `M4PC/1` UTF-16 诊断全绿 |
| `ui294_legacy_m4pc_component` | `cargo test --offline --locked -p auto-lsp --test m5_aace_component_diagnostics` | 显式 AACE (`M4_AACE_LSP=1`, `rules-age-component-v1`) | `7 / 0 / 0` | `12.509` | 组件工程 `M4PC/1` 诊断全绿 |
| `ui294_default_race` | `cargo test --offline --locked -p auto-lsp --test integration_test --test lsp_protocol_test` | 默认 RACE（scrubbed env） | `8 / 0 / 0` | `6.160` | 默认 RACE 路径 `zero_aace_invocations = true` |
| `ui295_legacy_m4ce_siblings` | `cargo test --offline --locked -p age-ace-session --test m4_aace_checked_events -- --skip ui290_v01_...` | 显式 AACE (`AUTO_UI_M4_AACE=1` + M8 `gen1-release`) | `9 / 0 / 0` | `35.926` | 除 `ui290_v01` 外全部 9 条 `M4CE/1` 受检事件用例在 M8 生成式 `gen1-release` 上全绿 |

### 3.1 隔离卫生与外仓零触碰审计

- 挂载创建 `worktrees_created = 5`，`finally:` 销毁 `worktrees_removed = 5`；
- 销毁后跨五仓核查 `leftover_worktrees = []`（计数 `0`）；
- `/home/zpm/autostack/auto-ui` 工作分支运行前后均为 `spark-desktop-parity@8909a68b721e85bf21a348e9486b166a57be5c3b`（`head_unchanged = true`, `untouched = true`）。

---

## 4. `ui290_v01` 在 M8 生成式 `gen1-release` 下的精确核销台账

对 M6 移交项 `ui290_v01_wrong_producer_identity_or_tampered_package_is_refused`（位于只读 `auto-ui@7628a783` `crates/age-ace-session/tests/m4_aace_checked_events.rs`），使用 M8 最新生成式 `gen1-release`（`frontend_mode = "generated-auto-av"`, `handwritten_syntax_files = 0`, `plan-1509/gen1-release`）执行了精确复验：

| 核验项 | 实测事实 |
|---|---|
| 兄弟用例 (`m4_aace_checked_events` 其余 9 案) | **9 / 9 PASS**（`0` 失败） |
| `ui290_v01` 前半段（`swapped()` 错配生产者身份，line 189） | **PASS**（按预期拒控为 `source.session.checked-rejected`） |
| `ui290_v01` 后半段（篡改 `compile.manifest`，line 206） | 实测退出码 `101`，精确命中 **`PLAN-1482`（`auto-lang@04a8cebe6d`）前移 fail-closed 拒控**：`source.session.checked-failed: producer-manifest-refused producer (unlocated): stripped or conflicting event preparation identity` |
| 结论分类（`b1-lsp-report.json`） | `outcome = "plan1482_hardened_refusal_delta"`（`delta_observed = true`） |
| 是否归因于 M8 生成式前端回归 | **否**——安全拒控行为比旧测试断言更严格（在准备身份校验阶段即 fail-closed 拒控，不进入后续执行阶段），与 M6 基线完全一致 |
| 明确收口责任方与时机 | 归属 **`auto-ui` `age-ace-session`**，在 `spark-desktop-parity` 合并后于 **M8.5** 将 `m4_aace_checked_events.rs:206` 断言更新为同时接受 `source.session.checked-rejected` 与 `source.session.checked-failed`（M8 全期严禁越权修改 `auto-ui` `spark-desktop-parity`） |

---

## 5. 一键复验命令与负控门禁

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1511"
mkdir -p "$P/tmp" "$P/m8-b1"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

# 1. 全量实跑 M8-B1（语言仓 8 套件 + 只读 auto-ui@7628a783 UI-294 & ui290_v01，产出 $P/m8-b1/b1-lsp-report.json）
python3 -B scripts/m8_b1_lsp_verify.py --run --out "$P/m8-b1"

# 2. 快速 Schema、全部负控与本文一致性自测（<= 10.000s，零隐式构建）
python3 -B scripts/test_m8_b1_lsp_verify.py

# 3. 依赖拓扑与 M8 净仓隔离门禁
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```

> `scripts/test_m8_b1_lsp_verify.py` 覆盖 `m8.b1-lsp-verify/1` 正例及全部核心负控：漏跑任一语言仓或 `auto-ui` 套件、失败计数非零、终态资源泄漏（`sessions > 0` / `holds > 0` / `bytes > 0`）、残留 detached worktree（`leftover_worktrees > 0`）、残留进程、非零符号链接、默认 RACE 误调用 AACE（`zero_aace_invocations = false`）、缺失或松散 `ui290_v01` 登记、`auto-ui` 工作区被触碰以及本文关键条目缺失。
