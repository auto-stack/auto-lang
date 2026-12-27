# M8.5 Station A · Spark ARM64 双轨隔离门禁与差异台账权威合同（`SD-1517-01`）

[PLAN-1517](../plans/1517-m85-a1-dual-track-selector-cache-isolation-and-diff-gate.md) · [M8.5 专项路线图](../design/strategy/v06-m85-delivery-roadmap.md#station-a) · [M8 联合签收清单 (`v0.6-M8`)](m8-candidate-signoff-checklist.md) · [M8 净仓 CLI 与离线 SDK 指南](m8-aace-cli-and-sdk.md)

> **红线声明**：在 M8.5 Station A..D 全期，产品默认实现必须严格保持 **RACE**（`default_product_impl = "RACE"` / `AceImplChoice::Rust`），严禁提前切换默认或删除任何 RACE/手写语法源码。所有双轨实测必须消费 `PLAN-1516` 冻结基线（`m8.m85-migration-freeze/1`）与 `PLAN-1510` 离线 Spark ARM64 SDK（`m8.aace-sdk/1`），并在独立预期、跨轨缓存隔离、零静默回落与盘上 5 份手写语法零改动下通过 `scripts/m85_dual_track_gate.py` 门禁。

---

## 1. 冻结基线消费声明（只读输入）

| 输入项 | Schema | 版本 / 目标 | 冻结摘要（SHA-256） |
|---|---|---|---|
| `PLAN-1516` 迁移冻结清单 | `m8.m85-migration-freeze/1` | `v0.6-M8` / `aarch64-unknown-linux-gnu` | `0c1c804ba9e512e13297c85e2b3fd9e3b9badec5ffb5fcbb18cebe2f1cd412ce` |
| `PLAN-1510` 离线 AACE SDK | `m8.aace-sdk/1` | `0.6.0-m8.1` / `aarch64-unknown-linux-gnu` | `2d33ca91844c6757880b4a3da26598b2d65101c4aa275ea4fafca555bf127bf7` |

---

## 2. 冻结差异台账 Schema（`m85.dual-track-parity/1`）

贯穿 M8.5 Station A 全部双轨对比（CLI、SDK、IDE/LSP、AGE/UI、代表应用）的结构化差异报告必须严格遵守 `m85.dual-track-parity/1`：

- **顶层强制字段**：
  - `schema`: `"m85.dual-track-parity/1"`
  - `target_triple`: `"aarch64-unknown-linux-gnu"`
  - `default_product_impl`: `"RACE"`（严禁篡改为 `"AACE"` 或 `"auto"`）
  - `baseline`: 必须携带 `freeze_manifest_schema = "m8.m85-migration-freeze/1"`、`freeze_manifest_sha256`（64-hex）、`sdk_manifest_schema = "m8.aace-sdk/1"`、`sdk_digest`（64-hex）
  - `cache_isolation`: 必须满足 `shared_with_race = false`，`race_cache_namespace` 与 `aace_cache_namespace` 非空、互不相等且前缀零重叠；若记录物理路径 `race_cache_dir` / `aace_cache_dir`，亦必须物理不重叠
  - `cases_dropped`: 必须为 `0`（严禁静默删例或跳过用例）
  - `cases`: 非空用例列表；每条用例必须具备唯一 `case_id`、`same_source_sha256`（64-hex，与双轨观测一致）、`budget_profile`（与双轨观测一致），并严格**四栏分列**：
    1. `independent_expected`: 独立于 RACE 推导的客观预期对象（必含 `outcome` 与 `value_or_code`；严禁缺失或填写 `"same_as_race"` / `"matches_race"` / `source="race"` 等合并引用）；
    2. `race_observed`: RACE 实测对象（必含 `ace_impl = "rust"`、`aace_invocations = 0`、`sdk_probed = false`、`race_invocations >= 1`）；
    3. `aace_observed`: AACE 实测对象（必含 `ace_impl = "auto"`、`race_invocations = 0`、`project_rs_invocations = 0`、`aace_invocations >= 1`）；
    4. `parity_class`: 必须属于冻结 5 类枚举之一：

| `parity_class` | 语义定义 | 是否阻断 Station A 放行 |
|---|---|---|
| `EXACT_MATCH` | RACE 与 AACE 均匹配 `independent_expected` 且观测一致 | 否（绿灯） |
| `APPROVED_BOUNDARY` | 经批准的显式边界差异（如既定诊断码前缀差异或受限边界） | 否（须留档原因） |
| `AACE_IMPROVEMENT` | AACE 符合 `independent_expected` 且优于 RACE 旧行为 | 否（须留档依据） |
| `UNRESOLVED_DIFF` | 存在未裁决的双轨差异 | 是（待裁决/修复） |
| `FAIL` | 任一轨道违背独立预期或发生隔离/运行失败 | 是（硬阻断） |

---

## 3. 冻结 8 步切轨隔离收据 Schema（`m85.a1-isolation-receipt/1`）

`scripts/m85_dual_track_gate.py --run --out <dir>` 产出 `a1-isolation-receipt.json`（Schema `m85.a1-isolation-receipt/1`），由 `validate_isolation_receipt()` 强制核验：
- `schema = "m85.a1-isolation-receipt/1"`、`target_triple = "aarch64-unknown-linux-gnu"`、`default_product_impl = "RACE"`、`passed = true`、`symlinks_found = 0`；
- `baseline` 通过 `m8_c2_joint_signoff.validate_m85_freeze_manifest()` 与 `m8_sdk_package.validate_sdk_dir()`；
- `cache_isolation` 证明 `shared_with_race = false`、`race_poison_ignored_by_aace = true` 及物理缓存目录完全隔离；
- `steps` 严格包含顺序 `1..8` 的全部实测记录，且内嵌一份通过 `validate_dual_track_report()` 的 `parity_report`；
- `handwritten_syntax_on_disk` 证明盘上 5 份手写语法源码 0 字节改动。

---

## 4. 六类 Fail-Closed 具名拒控错误码（`SD-1517-01`）

| 错误码 | 触发条件 | 覆盖校验器 |
|---|---|---|
| `M85_ISO_CACHE_COLLISION` | `shared_with_race != false`、RACE/AACE 缓存命名空间或目录相等/前缀重叠、或 RACE 缓存毒化文件被触碰 | `validate_dual_track_report` / `validate_isolation_receipt` |
| `M85_ISO_SILENT_FALLBACK` | AACE 轨道出现 `race_invocations > 0` / `project_rs_invocations > 0` / `aace_invocations == 0`，或 RACE 轨道出现 `aace_invocations > 0` / `sdk_probed == true`，或非法选择器/篡改 SDK 后未零调用拒控 | `validate_dual_track_report` / `validate_isolation_receipt` |
| `M85_ISO_DROPPED_CASE` | `cases_dropped > 0`、用例列表为空、缺失 `expected_case_ids` 中任一用例、或缺失 `race_observed`/`aace_observed` | `validate_dual_track_report` |
| `M85_ISO_MERGED_EXPECTATION` | 缺失 `independent_expected`，或其字段引用 `"same_as_race"` / `"matches_race"` / `source="race"` 等将独立预期与 RACE 观测混为一栏的写法 | `validate_dual_track_report` |
| `M85_ISO_HANDWRITTEN_TAMPERED` | 盘上 5 份手写语法文件缺失、成为符号链接、或任一文件 SHA-256 偏离 M8 冻结摘要 | `validate_dual_track_report` / `validate_isolation_receipt` / `validate_contract_doc` |
| `M85_ISO_DEFAULT_NOT_RACE` | `default_product_impl != "RACE"` 或默认省略路径未路由至 RACE | `validate_dual_track_report` / `validate_isolation_receipt` |

> 补充资源/句柄泄漏守卫：`M85_ISO_HANDLE_OR_ALLOC_LEAK` 在任一 AACE `run` 收据出现 `aav_live_allocs != 0` 时立即 fail-closed 拒控。

---

## 5. Spark ARM64 实测 8 步往返切轨与故障注入证据

- 收据路径：`$HOME/autostack/plan-artifacts/plan-1517/m85-a1/a1-isolation-receipt.json`
- 收据 SHA-256：`609748cdd601231a06336d6988e2aabb11e0c3dedf108461fd36118f3e23f6ed`
- 运行主机：`linux / aarch64`（Spark ARM64），总耗时 `14.859s`，`symlinks_found = 0`，`passed = true`
- 共享缓存根：`<out>/work/shared-cache-root`（RACE 子目录 `.../race` vs AACE 实际目录 `.../aace/aace/aarch64-unknown-linux-gnu/2d33ca91844c-4721173dc13c-27182d99abd1`，`cache_key = 27182d99abd16798...`）

| 步骤 | 名称 | 关键实测断言 | 耗时 | 结果 |
|---|---|---|---|---|
| Step 1 | `default_omitted_race_check` | 省略 `--ace-impl` 传入不存在 `--sdk-root`：`ace_impl=rust`, `origin=default_omitted`, `sdk_probed=false`, `race_invocations=1`, `aace_invocations=0`, `verdict=clean` | `0.102s` | PASS |
| Step 2 | `explicit_race_check_and_cache_poison` | `--ace-impl=rust check` 通过（`origin=cli_flag`, `sdk_probed=false`, `aace_invocations=0`）；写入 RACE 缓存毒化哨兵 `poison-sentinel.bin`（SHA-256 `b98ad9d2b531...`） | `0.078s` | PASS |
| Step 3 | `explicit_aace_check_run_build_same_source_and_cache_root` | 同源码（SHA-256 `7f5e0800eb9a...`）与同缓存根执行 `--ace-impl=auto` `check` (`clean`) + `run` (`aav_result=i32:42`, `aav_steps=52`, `aav_live_allocs=0`) + `build --verify-run` (静态 ARM64 ELF64 `4712 B`, 退出码 `42`)；全程 `race_invocations=0`, `project_rs_invocations=0`；RACE 毒化文件 SHA-256 零变动；将 AACE 缓存指向 RACE 缓存即时触发 `aace.cache/race-collision` 拒控 | `8.569s` | PASS |
| Step 4 | `invalid_and_conflicting_selector_fail_closed` | `--ace-impl=bogus` → `exit=2`, `ace.impl/unknown`；`--ace-impl=rust --ace-impl=auto` → `exit=2`, `ace.impl/conflict`；两者均 `race_invocations=0`, `aace_invocations=0`, `sdk_probed=false` | `0.035s` | PASS |
| Step 5 | `tampered_sdk_1byte_fail_closed_zero_fallback` | `$P/tmp/m85-a1-tampered-sdk` 篡改 `bin/aav` 1 字节：`--ace-impl=auto run` 以 `exit=2`, `aace.sdk/digest-mismatch` 拒控，`race_invocations=0`, `project_rs_invocations=0`, `aace_invocations=0`（零静默回落 RACE） | `1.104s` | PASS |
| Step 6 | `immediate_race_recovery_after_aace_tamper_failure` | AACE 篡改失败后立即切回 `--ace-impl=rust check`（同源码同缓存根）：`exit=0`, `ok=true`, `verdict=clean`, `sdk_probed=false`, `aace_invocations=0`, `race_invocations=1` | `0.078s` | PASS |
| Step 7 | `dual_track_semantic_error_isolation_and_clean_recovery` | 注入未定义符号语义错误（SHA-256 `6ba9a569bc4d...`）：RACE 以 `source.undefined` 拒控（`aace_invocations=0`），AACE 以 `bind.unresolved` 拒控（`race_invocations=0`, `project_rs_invocations=0`）；恢复干净源码后 `--ace-impl=auto run` 恢复输出 `i32:42` 且 `aav_live_allocs=0` | `4.340s` | PASS |
| Step 8 | `auto_host_runtime_tests_handwritten_integrity_and_symlink_audit` | `auto-host-runtime` `ace_impl` **6/6 PASS**（`0.243s`）、`aace_cli` **5/5 PASS**（`0.229s`）；5 份手写语法 SHA-256 100% 一致；`symlinks_found = 0` | `0.475s` | PASS |

---

## 6. 盘上 5 份手写语法源码零改动守恒摘要（保留至 M8.5-E）

| 相对路径 | 字节数 | 冻结 SHA-256（与盘上实测 100% 一致） |
|---|---:|---|
| `aac/syntax/syntax_program.at` | 53,369 | `73dcd19160d78f16aa9c0fee6c390f116a69f6b204dd06d720ebb5bbe02b20bd` |
| `aac/syntax/syntax_lexer.at` | 27,295 | `1b34ab8318f1202896c895ec12986dbf8950177fa004abea9727fa69806e29fe` |
| `aac/syntax/syntax_parse.at` | 107,278 | `fc08f468f364fec3058406c075fe142fb2eec8dad9f5131a3d08d10c33b08697` |
| `aac/syntax/syntax_grammar_data.at` | 390,518 | `50aba80ebff248e5f49d2edfa44e37b80c91c4a080c40162ac820d13a9a9eae6` |
| `aac/syntax/syntax_frontend.at` | 9,540 | `e7702ba0af8cc2a6733dc1572d47074ab54e7ce6bd11dd65c0f43d69ec86b466` |

---

## 7. 一键离线复验命令

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1517"
mkdir -p "$P/tmp" "$P/m85-a1"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

# 1. 运行 8 步往返切轨与故障注入实测
python3 -B scripts/m85_dual_track_gate.py --run --out "$P/m85-a1"

# 2. 独立校验隔离收据、差异报告与合同文档
python3 -B scripts/m85_dual_track_gate.py --validate-isolation "$P/m85-a1/a1-isolation-receipt.json"
python3 -B scripts/m85_dual_track_gate.py --validate-parity "$P/m85-a1/a1-parity-report.json"
python3 -B scripts/m85_dual_track_gate.py --verify-doc docs/guides/m85-dual-track-contract.md

# 3. 快速单元测试 + 6 类负控（<= 10.000s，零 Cargo 调用）与 M8 既有门禁复核
python3 -B scripts/test_m85_dual_track_gate.py
python3 -B scripts/test_m8_isolation_audit.py
python3 -B scripts/test_m8_c2_joint_signoff.py
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```
