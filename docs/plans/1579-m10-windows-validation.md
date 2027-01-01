---
plan_id: PLAN-1579
status: drafting
feature_name: m10-windows-validation
author: [Codex]
created_at: 2027-01-01
updated_at: 2027-01-02
plan_revision: 1
priority: P1
milestone: v0.6-M10
depends_on: [PLAN-1578]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: []
current_step: 0
total_steps: 5
---

# [PLAN-1579] M10 · M10-W Windows 路径、权限、生成物与逐代重建

## 0. 变更摘要

领取 [1578](1578-m10-target-cache.md) 的冻结候选，在原生 Windows x64 重建工具、运行受控生成物、重复撤权和迁移用例。交 1581 同源且可复验的 Windows 结论。仅新增站端验证代码。

## 1. 目标

证明 Windows 上使用的实例、冻结值、目标 ABI、原文位置与本轮授权正确。合法程序能运行，拒绝后不外调、不发布，恢复后重新可用。新编译器可从既定来源逐代重建。

## 2. 架构方案

Spark 交已提交的产品源码、依赖与预期。Windows 在本案专树重制 x64 SDK，以两个不同根目录上的真实客户端消费。用独立 MSVC 探针核布局和实际 DLL，观察运行与权限边界。1580 使用同一产品来源，互不借用可执行件。

## 3. 技术栈

Windows AMD64、MSVC x64 开发环境、PowerShell 7、Python 3、Rust、AAC、AAV、Win64 DLL 和 PE32+。

## 4. 需求分析与背景调查

- [模块总览](../specs/overview.md)、[编译期执行](../specs/auto-ac/aac-instantiation-and-cte.md)及[服务边界](../specs/auto-ac/aac-service-boundary.md)规定既有调用身份与授权。1574～1578 新增行为在交站时逐项核实。
- [Design 88 `3～6](../design/88-v06-amp-comptime-and-generation.md#m10)、[M10 分案](../design/strategy/v06-m9-m13-delivery-roadmap.md#m10)和[平台表](../design/strategy/v06-m4-m13-platforms.md#m10)要求目标实证。参考 [Windows 手册 §2、C-01～03、C-06](../guides/m85-windows-intake-and-runbook.md) 与 [SDK 校验器](../../scripts/m8_sdk_package.py)，沿用制备和检查方法。M8.5 历史摘要不覆盖本次生成物。

## 5. 详细设计

1. 按 Git 字节核候选、各仓版本、语法与生成器、锁、种子、SDK 七件、运行库、配置、工具摘要和 1578 样本。站端脚本和产品分别记提交。只更换绝对根目录，源文件不做换行转换。
2. 用自持有的嵌套记录、跨模块 `Doc<int>`、增删公开字段和隐藏非零字段验证反射与生成。以手写求和作独立预期，另做生成与手写同一非法借用。操纵真实服务授权，观察调用计数、诊断字节区间和实际发布代次。
3. 为非对称 C 结构统一字段和位宽，独立记录 `sizeof`、`__alignof` 和 `offsetof`。让实际加载的 DLL 返回 Win64 专有标记，核绝对路径、摘要和结果。对数字布局恰好相同的目标仍要求选对库和约定。
4. 按手册 C-03 重验 Windows Boot 与 Compiler 的 Gen2/Gen3 固定点及受影响恢复路径。以新代再次编译、执行合法例并复验拒绝。产品修复回对应生产方，变更源或锁后重制同版候选并通知 1580、1581。

### 规范增量

无。验收已有合同，不改变语言或 SDK。实测、限制和输入摘要写入 §9，合入时更新 M10 分站进度。

## 6. 测试设计

以下为计划命令。按手册配置本案 `$P`、`$D`、`$G`、`$Win`、`$Cli`、`$WinSdk`、运行库及独立 target。所有输出在本案目录，逐令检查退出、子项及实际执行数。`replay.py` 和 `layout.c` 由 T-02 新增。自动反控逐项含清理 ≤10 秒，冷制备、实机集成和逐代重建分列，保留原预算。

~~~powershell
cargo build --offline --locked -p auto-lang-ace-host --example m8-aace-cli
python -B scripts/m8_sdk_package.py --target x86_64-pc-windows-msvc --validate-sdk $WinSdk
cargo test --offline --locked -p auto-lang-ace-host --test m6_inprocess_service -- --test-threads=1
cargo test --offline --locked -p ace-abi --test conformance -- --test-threads=1 win64
python -B tests/m10/product/1579/replay.py --self-test
python -B tests/m10/product/1579/replay.py --cli $Cli --sdk $WinSdk --out "$P/m10-w"
python -B scripts/m7_bootstrap_verify.py --target $Win --gen-next "$D/gen-next.exe" --gen1 $G --out "$P/bootstrap"
~~~

| 项 | 对照与预期 | 验收 |
|---|---|---|
| V-01 | 错源码摘要、错目标、错工具及空运行清单逐一拒绝。默认 RACE 独立检查。显式 `--ace-impl=auto` 不回落，核 PE 机器号 `0x8664`、DLL 实载与 C 探针对照。 | AC-01 |
| V-02 | 中文含空格路径冷建 → 无编辑 → 局部改动 → 重开 → 更换目录。跨进程读取嵌套值，生成及手写结果均 42 → 43 → 42，核可见字段、命中层与实际运行值。移动调用后非法借用指向当前原文。 | AC-02 |
| V-03 | 撤回执行或生成权限，换旧代次、旧目标页、超限或畸形值。应重算或按相应阶段拒绝。对拒绝项核宿主调用增量零、无新成功产物、旧件字节不变；恢复合法输入后与干净结果相同。 | AC-02 |
| V-04 | C-03 各代取本次输入，独立重算摘要。新代复跑 V-02/03。以错误种子摘要验证拒绝，单列恢复入口、运行库、耗时和实际结果。 | AC-03 |

## 7. 验收标准

- AC-01 work · V-01 核对输入、MSVC 实载与分轨，确认测试能识别混版。
- AC-02 work · V-02/03 对齐读取、权限、诊断与运行，首败及恢复各有记录。
- AC-03 work · V-04 逐代和恢复可重放，明确代次和真实编译器。
- AC-04 review · 独立按冻结提交复核 AC-01～03，检查负控、工具来源、过滤项和未覆盖面。Windows 排除 Linux 与 WSL，不计通过。
- AC-05 merge · 复审通过后核冻结差异与受影响验证并集，交 1581，清理本案输入副本与暂存。

## 8. 执行步骤

确认并同步 Spark 的 1578 后，在 Windows 建 `D:/autostack/.wt/lang-1579/auto-lang` 和 `plan-1579-dev`。登记 `$P = 'D:/autostack/plan-artifacts/plan-1579'` 的归属、状态和用途。无链接，制备和每次重放用新子目录。簿记在 Spark 主检出。

- [ ] T-01 work · 从 1578 §9 复建，按手册 §2 执行 §6 前两令并核 §10。
- [ ] T-02 work · 在 `tests/m10/product/1579/` 新增 `replay.py`、`layout.c` 和适用服务夹具。调用 MSVC 在本案目录制备探针，执行 §6 服务、ABI、自检及 V-01～03，核 AC-01/02。
- [ ] T-03 work · 执行 §6 末令及手册 C-03 恢复，独立输出重放 V-04，核 AC-03。
- [ ] T-04 review · 停写独审，复核 V-01～04 的子项、摘要、首败和反例，核 AC-04。
- [ ] T-05 merge · 在同一产品提交核验受影响组和集成，合回 Spark，折叠 §9、更新路线、归档。核站端全部输出和登记，守卫通过再清理，核 AC-05。

## 9. 复审记录

2027-01-01 · `stage: new` · PLAN-1579 r1 · `outcome: pass` 仅指草案完成。`next: work` 待确认且 1578 合入。未执行、未复审、未签收。

2027-01-02 · 用户确认 M9 收官与 M10 分案，PLAN-1579 r1 按 `9fcbd43757` 的 §5～8 实施。`next: work` 待 1578 合入并核实交件。当前未开工。

## 10. 待澄清事项

T-01 由 Windows 负责人确认候选提交、MSVC 版本、可用种子和权限变更入口，逐条填入 §9。缺任一必需入口保留待验，回交对应生产方。
