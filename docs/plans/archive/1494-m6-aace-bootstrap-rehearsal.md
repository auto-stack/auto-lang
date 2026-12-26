---
plan_id: PLAN-1494
status: archived
feature_name: "M6 C2 · 换目录离线最小自举预演与多宿主重放"
author: [Antigravity]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1468, PLAN-1472, PLAN-1473, PLAN-1474, PLAN-1475, PLAN-1476, PLAN-1477, PLAN-1478, PLAN-1479, PLAN-1480]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac, auto-abi, auto-av, auto-a2r]
current_step: 6
total_steps: 6
---

# [PLAN-1494] M6 C2 · 换目录离线最小自举预演与多宿主重放

## 0. 变更摘要

按 [M6 专项路线图 §4](../design/strategy/v06-m6-delivery-roadmap.md#exit) C2 要求，用现有工具与 AAC 同源核声明、生成适配及最小调用方，在**换目录的独立离线 Rust 工程**（自有 `Cargo.toml`/`Cargo.lock`、生成绑定与显式原生依赖，零网络）中重建并实跑 Auto→Rust 与 Rust→Auto；注入“删除一件依赖、替换版本/库、断开服务”三类负控并验证具名失败与恢复复跑；同时重放 AGE/组件、AV 调度、ROS2 既有视图（`p1007_foreign_views`）与前端方言插件（`m5-dialect-rebuild`）。

## 1. 目标

证明 M6 交付的服务、绑定与离线依赖集合脱离原开发目录后仍可无网重建、实跑并在单轴破坏时具名失败、恢复后可重跑，为 M7 AAC/AAV/AA2R 完整自举打通可复现基线。

## 2. 架构方案

新增离线自举预演驱动 `scripts/m6_c2_bootstrap_rehearsal.py` 与自测 `scripts/test_m6_c2_bootstrap_rehearsal.py`：
1. **阶段 A（同源声明、生成适配与最小调用方）**：从已交付工具制备 `prepare_m6_bulk`（`import_rust_auto_for_crate` 生成绑定 + 显式原生库 `libm6_bulk.a`/`libm6_resource.a`）与 `M5PS/1` + `M4CE/1` 工具包。
2. **阶段 B（换目录离线 Rust 工程组装与重建）**：把声明、生成适配、锁文件与显式原生静态库复制到全新的仓外目录 `$P/relocated-offline/`（不含对原工作区 `.wt` 相对路径的隐式假设），离线运行 `cargo build --offline --locked` 与真实执行，验证：
   - Auto→Rust 1093/批量（`"A中😀\0"` = 9B、批量调用、`[3,5,8] -> [4,6,9]`、RAII 句柄 `created == drops && live == 0`）
   - Rust→Auto 进程内/会话（消费 `M5PS/1` 会话 + `InProcessServiceHost`）
3. **阶段 C（三类破坏负控与恢复复跑）**：在换目录离线工程副本上逐项注入：
   - **删除一件显式原生依赖**（删除静态归档 `.a`）→ 具名拒绝/链接失败（非零退出）
   - **替换库/版本身份**（篡改库字节或锁/身份摘要）→ 调用前具名拒绝（0 派发）
   - **断开会话服务**（终止/移除 `M5PS/1` 服务进程）→ 具名失联错误并保留旧良品，无残留进程
   - 撤回破坏后恢复重建并再次实跑通过！
4. **阶段 D（四类既有消费者重放）**：
   - AGE/组件联合会话（`m5-host-session verify-joint`）
   - AV 调度器（`ace-av` 调度器/异步实测 `linux_async` + `plan1405_callbacks` + `sched`）
   - ROS2 既有视图（`cargo test --offline --locked -p ace-av --test p1007_foreign_views`；实板仍归 ROS2 专项，不代签）
   - 前端方言插件离线复建（`m5-dialect-rebuild`）

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、Cargo `--offline --locked`、A2R 生成 Rust 工程、`auto-bindgen`、`M5PS/1`、`M4CE/1`、`ace-av`、`m5-dialect-rebuild`。产品默认 RACE，AACE 显式启用，`aace-dev` 只读。

## 4. 需求分析与背景调查

[M6 专项路线图 §4](../design/strategy/v06-m6-delivery-roadmap.md#exit) · [服务清单 §4.2](../guides/m6-service-inventory.md) · [PLAN-1474 报告](../reports/plan-1474.md) · [PLAN-1476 报告](../reports/plan-1476.md) · [PLAN-1480 报告](../reports/plan-1480.md)

- M6 首批与第二批 12/12（含 `auto-ui/master@7628a783` B6 三宿主）已全部归档，`D-1405-01` 已关闭。
- AA2R 领取视图（服务清单 §4.2）唯一剩余阻塞项即本案的换目录离线 Rust 工程重建与删依赖负控。
- `auto-parser@1f0973b4` 为离线代码生成与文件交接（无运行期 FFI），本案通过 `m5-dialect-rebuild` 复核前端方言插件离线复建。

## 5. 详细设计

1. 新增 `scripts/m6_c2_bootstrap_rehearsal.py`，分 `prepare` / `rehearse` 两阶段，显式接收 `--root "$P/c2"` 与 `--out "$P/run"`，输出结构化 `$P/run/c2-report.json`，记录全部路径、SHA-256、离线构建命令、三类负控精确拒绝码/阶段、恢复结果与四类消费者重放计数。
2. 换目录离线工程 `$P/relocated-offline/` 必须位于仓库目录树之外（`$HOME/autostack/plan-artifacts/plan-1494/relocated-offline`），其生成 A2R 调用方工程仅依赖本地离线静态库与离线 vendored/local crate（严格 `--offline --locked`，断网环境变量 `CARGO_NET_OFFLINE=true`）。
3. 三类负控均需检查具体错误文本/阶段（禁止宽泛 `rc != 0` 混过），并验证恢复后同命令再次通过、临时目录与子进程归零。
4. 新增 `scripts/test_m6_c2_bootstrap_rehearsal.py` 验证报告结构与负控断言逻辑（`<= 10s`）。

## 6. 测试设计

```bash
set -e
P="$HOME/autostack/plan-artifacts/plan-1494"
mkdir -p "$P/tmp"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=8 CARGO_NET_OFFLINE=true
python3 -B scripts/m6_c2_bootstrap_rehearsal.py prepare --root "$P/c2"
python3 -B scripts/m6_c2_bootstrap_rehearsal.py rehearse --root "$P/c2" --out "$P/run"
python3 -B scripts/test_m6_c2_bootstrap_rehearsal.py
```

- V-01 / AC-01：换目录离线 Rust 工程在 `CARGO_NET_OFFLINE=true` 下 `--offline --locked` 成功编译并实跑 Auto→Rust（`"A中😀\0"`=9、批量 `[4,6,9]`、RAII `live=0`）与 Rust→Auto。
- V-02 / AC-02：删 1 件显式依赖、替换版本/库、断开服务三类负控全部具名失败，撤回破坏后恢复复跑通过，零残留进程。
- V-03 / AC-03：AGE/组件（`m5-host-session verify-joint`）、AV 调度与异步（`plan1405_callbacks` + `linux_async` + AV scheduler 用例）、ROS2 视图（`p1007_foreign_views` 7/7）与前端方言插件（`m5-dialect-rebuild`）全部在 Spark ARM64 重放通过。
- V-04 / AC-04：独立复审复跑全链，核对无隐式网络或原目录逃逸，产出报告并归档清理。

## 7. 验收标准

- AC-01 · work：换目录离线工程真实重建并实跑通过，零网络、零隐式回退。
- AC-02 · work：删依赖、换版本、断服务三负控全部具名失败且恢复复跑通过。
- AC-03 · work：AGE/组件、AV 调度、ROS2 既有视图与 `m5-dialect-rebuild` 全部重放通过，实板边界诚实单列。
- AC-04 · review / merge：独立复审通过，更新服务清单 AA2R 领取状态与交付报告，归档清理。

## 8. 执行步骤

- [x] T-01 work · 盘点 C2 离线装配输入（1474 生成绑定与静态库、1475/1476 会话与进程内宿主、1461 `m5-dialect-rebuild`、AV 调度与 `p1007_foreign_views`）。
- [x] T-02 work · 实现 `scripts/m6_c2_bootstrap_rehearsal.py` 的换目录离线工程组装、无网构建实跑与三类负控/恢复。
- [x] T-03 work · 接入四类消费者重放与 `scripts/test_m6_c2_bootstrap_rehearsal.py`，全链实跑记录完整证据。
- [x] T-04 work · 清理临时状态，核零残留进程、零告警与 `aace-module-dependencies.py --check`，提交专树。
- [x] T-05 review · 同树独立复跑 `prepare`/`rehearse` 与自测，核查换目录隔离、负控真值与四类重放。
- [x] T-06 merge · 冻结复验，合回 `master`，发布报告、更新服务清单与路线图、归档清理。

## 9. 复审记录

- `stage: new` · `PLAN-1494 r1` · `outcome: pass`。
- `stage: review` · 冻结提交 `9b625323fc` · `outcome: pass`（`dd9f66d215`，[plan-1494.md](../reviews/plan-1494.md)）：一次通过，0 阻断项；独立重放 `rehearse` 全绿（`82.941s`），换目录离线工程零符号链接/零 `.wt/` 逃逸/零外部 crates.io 依赖，三类具名负控与恢复全通过，四类消费者重放全绿，`test_m6_c2_bootstrap_rehearsal.py` 8/8（`0.003s`），`ZERO_LINGERING_PROCS`。
- `stage: merge` · 变基主线（`git range-diff` 2/2 精确 `=`：`84e7740a7f`/`a9ff633d06`），`--ff-only` 合回 `master`，发布[报告](../reports/plan-1494.md)、更新清单与路线图并归档清理。
