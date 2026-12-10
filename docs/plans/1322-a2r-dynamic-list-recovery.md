---
plan_id: PLAN-1322
status: executing
plan_revision: 2
feature_name: a2r-dynamic-list-recovery
author: []
created_at: 2026-12-10
updated_at: 2026-12-10
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [ace-a2x]
current_step: 1
total_steps: 2
---

# [PLAN-1322] ACE/A2R 动态列表降阶

## 0. 变更摘要

恢复 Rust 降阶中受检动态列表的读取和类型转换，随后实测 auto-edit 的 merged 启动。

## 1. 目标

编译器将动态列表转换为 A2R 的列表表示，按声明的元素类型验证值，保留源列表，失败时传播类型或资源错误。用真实桌面入口启动 auto-edit，并在窗口打开时留在桌面供用户查看。

## 2. 架构方案

沿用现有 HIR `DynCast` 和 Rust 列表运行时。列表物化通过受检元素转换和现有列表分配、错误清理完成。

## 3. 技术栈

Rust、ACE/A2X、Windows 桌面。auto-lang 基于 PLAN-1321 的 `ec0572fcf5`，auto-ui 固定 `fcd93e1c`，auto-edit 固定 `b46d850`。

## 4. 需求分析与背景调查

用户在上一轮 HTTP 切片后明确授权修复列表转换和 merged 实测。auto-edit 的设计见 `docs/designs/005-ace-a2r-rs-route.md` §4.2。PLAN-1321 真实启动已过 HTTP 准入，在 `lower_coll.rs` 拒绝 `DynCast -> list`。AV 的参照实现是 `crates/av-core/src/av.rs` 的 `dyn_materialize_to`，会在物化时只读源容器并按顺序检查元素。

## 5. 详细设计

复用已支持的动态标量转换和列表预算。嵌套列表递归物化，动态元素保留其既有值语义。类型不匹配时释放已物化的部分列表。

实际启动发现文件树将恢复出的列表写入动态对象，随后还要读原列表。列表装箱按读取操作降阶，保留源列表及其别名，并验证装箱后的再物化。

### 规范增量

- SD-01 对应 `crates/a2x-rust/src/lower_coll.rs`、`crates/a2x-rust/src/coll.rs`。Rust 目标为已有表示的动态列表增加到列表槽的物化，验证见 AC-01。此项补齐已有 HIR 行为。

## 6. 测试设计

通过普通语言前门验证 `DynCast` 降阶。用真实 ACE/A2R merged 桌面和受检 AV 后端验证 JSON 列表、元素顺序、文本保留和错误反例。单独运行 auto-edit 真实入口记录结果。固定组为 `ace-a2x`。

## 7. 验收标准

- AC-01（work，当前主线通过）真实 merged 桌面探针执行列表转换并保留顺序、文本和原列表，错误的顶层类型与元素类型均失败。生成运行时中直接验证 `DynType` 和部分列表清理。
- AC-02（work，当前候选已实测）auto-edit merged 越过列表转换和列表装箱错误。记录 HTTP 与列表之后的宿主原语首错。原候选为 `auto.widget.editor.set-text.v1`，当前候选为 `auto.widget.console.clear.v1`，均未创建窗口。

## 8. 执行步骤

- [x] T-01（work）在 `crates/a2x-rust/src/lower_coll.rs` 与 `coll.rs` 实现并验证 AC-01。
- [ ] T-02（work，依赖 T-01）构建同组 auto-ui 工具，执行 merged 窗口检查，验证 AC-02。

工作树为 `C:/Users/zhaop/.codex/worktrees/lang-1322/auto-lang`，分支 `plan-1322-dev`。同组 auto-ui、auto-down、auto-web 作为固定依赖。输出在 `D:/autostack/plan-artifacts/plan-1322`。

## 9. 复审记录

new 阶段确认授权和范围，版本为 1，交给 work。

work 阶段完成列表切片，独立复审和合并待办。编译器提交为 `0503549119`、`39790c2f51`，auto-ui 工具基于 `fcd93e1c`。auto-down 为 `72e5eca`，auto-web 为 `589326f`。

- 正常语言前门的 `cargo test -p ace-a2x-rust --test plan1115_t01_pilots` 共 16 项通过，测试执行 0.17 秒。新增用例单独运行 0.04 秒，含进程启动的墙钟为 1.658139 秒，日志为 `test-dyn-list-roundtrip.log`。
- 用 `--internal-vm-exec-ace`、`AUTO_UI_ENGINE=a2r`、`AUTO_UI_BACK_TOPOLOGY=merged` 启动真实列表探针。Rust 执行 `Fetch` 一次，渲染 21 帧，界面显示 `中文🐦`。错误元素与错误顶层类型各拒绝一次。记录在 `list-probe-merged-v3/evidence.json`。启动前一版探针中的借用语法错误已修正为显式移出列表元素。
- 在真实生成的 Rust 模块上验证 `DynType`、部分转换的节点与文本释放、数字列表 backing 释放、装箱后原列表与别名保留，共 2 项通过，见 `runtime-check-roundtrip.log`。一次额外负控显示旧文本释放路径的 backing 计数不回减，裸文本释放同样复现，使用独立文本计数和列表 backing 计数观察清理。
- AutoUI 的 `cargo test -p auto-ui-runtime --features ace-bridge --lib ace_a2r_guest::tests` 共 7 项通过，0.53 秒。固定组 `ace-a2x` 共 660 通过、1 失败、15 跳过，执行 83.132 秒。唯一失败为 PLAN-1321 已在主检出复现的 A2PY 平台原语计数，期望 172，实际 180。见 `test-ui-a2r.log` 与 `fixed-ace-a2x-roundtrip/results.json`。
- auto-edit 的首轮 merged 验证通过列表恢复后，在复用文件树列表 `g` 时报 `use-after-move`，已修复。第二轮真实启动越过该处，在 `call target not admitted (def #1388)` 退出。临时诊断构建解析出 `auto.widget.editor.set-text.v1`，见 `auto-edit-merged-diagnostic/stderr.txt`。诊断修改已撤回并恢复正常工具构建。

实测与测试记录均保留在 `D:/autostack/plan-artifacts/plan-1322`。

### 2026-12-10 删码后基面复审与适配

原候选 `0d991d3a0d` 基于 1321 旧 ABI 和删码前的编译器。正式 1321 已归档，AutoUI `1b8235a4`，AutoLang `1fd598bc56`。将 1322 在原工作树重放，保留现有 `a2x_dyn_unpack_list_with` 和标量转换，补嵌套 typed list 与 object 元素的选择。列表装箱统一以借用读取，保留已有单精度、双精度与 char 的受支持路径及读后使用语义。合并冲突解决后候选为 `43cf23f6f5`，旧候选业务和固定组日志继续保留历史。影响到新的编译器候选，T-01/T-02 重新开放。

- 当前目标：先重跑 `plan1115_t01_pilots` 的动态列表和原基本语义，再用同组工具重放真实 merged JSON 列表探针及 AutoEdit 首错。随后执行完整受影响 `ace-a2x`，依实际差额复审和合并。
- 同组入口来源：AutoUI `1b8235a4`、AutoDown `6cdc2630`、AutoWeb `60ff12fb`，AutoEdit `b46d850`。AutoLang 工作树中新代码合并后有针对性复验尚未完成。

### 2026-12-10 当前候选定向复验

- `cargo test --locked --offline -j 2 -p ace-a2x-rust --test plan1115_t01_pilots -- --test-threads=1`，16/16。编译 37.14s，执行 0.22s，命令墙钟 37.529s。新增的普通源入口检查单独重放，含启动和退出约 0.16s。
- `cargo build --locked --offline -j 2 -p auto-ui-tools --bin auto-ui-tool`，rc=0，墙钟 199.100s。工具 SHA-256 `8b005b735e7c1853daa3fd4d50d2db7f23ab8d423532029db90bd8b36386c181`，同组 AutoUI `1b8235a4`。
- 该工具以 `AUTO_UI_ENGINE=a2r`、`AUTO_UI_BACK_TOPOLOGY=merged` 和 `AUTO_UI_SCRIPT=2:click:0:0,8:click:0:1,14:click:0:2` 运行原 `list-probe`。4.232s / rc=0，真实窗口显示 `中文🐦`，Rust handler 成功派发一次，错误元素与错误顶层类型分别回滚。探针实际包含嵌套列表恢复、源别名读回及新列表写入。
- 使用该次真实生成 Rust 模块附加原清理与别名控制，将辅助调用对齐主线 `a2x_dyn_unpack_list_*`。`rustc --edition 2021 --test` 准备 0.491s，运行命令 0.080s，2/2。独立重放各约 0.01s，验证错误前缀释放、输入别名保留及改动恢复后副本时原列表不变。上述发现与清理未分测。
- T-02 同一新工具实跑 `auto-edit@b46d850` 的真实 merged 入口，98.287s / rc=1，首错 `intrinsic auto.widget.console.clear.v1 is outside the compute surface`，已越过列表恢复和列表装箱。当前 `AC-02` 已实测，console 宿主归 PLAN-1323。
- `stage: work` · `outcome: execution_done`。r2 实现 `a710dbc8fe`、`2bc9ad60ad`，新增借用断言及定向证据 `e8ef67932d`。工作步骤 2/2。完整 Windows `cargo t ace-a2x`、独立最终复审和合并待执行，且跨仓候选身份须同时满足本记录。

- `stage: review` · 当前只完成定向与代码审查。`cargo t ace-a2x --select-only` 核对选中六个固定包和 Windows 排除条件。选择结果无执行项，完整组需等机器上正在运行的 AutoEdit 大型 Rust 模块构建释放。见 [复审记录](../reviews/1322-a2r-dynamic-list-recovery-review.md)。

### 2026-12-10 完整固定组与复审裁决

`stage: review` · `review_scope: final` · `outcome: needs_fix`。对 `plan-1322-dev@743883cc2d` 执行同一冻结源的 `ace-a2x`，**661 PASS、9 FAIL、15 SKIP**，Linux/WSL 与正式性能腿按原合同排除。Windows `--prepare-only` 墙钟 563.814s，等待其他构建 305.193s。`--run-prepared` 发现 20.780s，完整执行进程 107.493s，nextest 用例执行 87.256s，命令墙钟 129.246s，清理未分测。只有选择结果的尝试明确返回 `PREPARATION_REQUIRED`，已用正式准备/运行入口恢复。日志 `fixed-current-prep.log`、`fixed-current/results.json`。

失败为 A2PY catalog 1 项（172/180）、Web Rust 源码边界 1 项（`a2r_std`）、PLAN-981 7 项（隐藏视图的 `ListNew` 进入标量计算）。工作树上 T-02 返回未完成，已有实窗、错误回滚、资源与别名证据随 §9 保留。未授予合并放行。A2PY 的同因修复已有 PLAN-1323 提交，另八项在独立的 1323 运行里也以一致首错出现。修复共享门后，以本计划实现在最终基面复验并重新提交审查。[复审记录](../reviews/1322-a2r-dynamic-list-recovery-review.md)

## 10. 待澄清事项

共享 A2X 失败需要生产路径修复或已审核的上游依赖。保持完整支持分母和关闭条件，等 `ace-a2x` 在最终代码和输入身份上全部绿后提交合并。
