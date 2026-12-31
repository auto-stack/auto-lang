---
plan_id: LOCAL-LANG-CALC-AC
status: executed
feature_name: calc-ac-release
author: [Codex]
created_at: 2026-12-28
updated_at: 2026-12-28
plan_revision: 1
current_step: 3
total_steps: 3
depends_on: []
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
---
# AC 多模块桌面发行编译与语义修复

> **主线接续**　两仓从 `master` 获取代码，后续见 [Spark 桌面路线](../design/strategy/v06-m9-m13-delivery-roadmap.md#spark-handoff)。以下记录保留当时的试验分支、路径和验收范围。

## 0. 变更摘要
本地项目，用户已授权实现与实测。未在 Spark 取号，待集中登记，不更新计数器。无上传、部署或主线合并。

## 1. 目标
以未修改 AutoCalc 2.1.1 的 Windows x64 原生 release 为验收对象。开发测试留在本机，不替换已安装应用。

## 2. 架构方案
沿用 ac.mod/1、ac.state/1、AutoUI 和 Iced。AC 在构建机编译应用事件与计算。窗口绑定和资源同批预编译，任何不兼容都要显式失败。不得在客户端加载源码、启动编译器、用 AV 执行内置功能或回退 A2R 事件。

## 3. 技术栈
Windows x64 MSVC、Rust、Cranelift、AutoUI、Python 3、PowerShell 7。

## 4. 需求分析与背景调查
基线 auto-lang@0a8f688635，参见 docs/design/63-ac-autoui-native-host-seam.md、docs/specs/auto-ac/component-package-wiring.md 和 docs/design/strategy/auto-native-backend-evolution.md。AutoPacs 发行规范 docs/specs/software/release-build.md。旧实验 D:/autostack/plan-artifacts/calc-ac-a2r/ac/README.md 复现单源拒绝、117 处字符串不匹配、15 处所有权、短路循环和内存表问题。冻结 auto-calc@e3b63e935c128bd6b15ee12996b0e89b24e71f01，不能用上轮改写副本通过验收。

## 5. 详细设计
crates/native 的组件入口接收完整源图，保留原始模块身份，发行模式显式请求优化。使条件循环每一轮复核短路条件，连接宿主需要的存储接口。

### 规范增量
SD-01 docs/specs/auto-ac/component-loadable-module.md 将现有开发组件扩展为显式离线发行构建，增加受控存储入口和优化条件。 对应 AC-01..03，正式发布状态留待复审后登记。

## 6. 测试设计
V-01 对照冻结七个文件的 Git 对象和 SHA256，除正常案例外复现旧版失败。V-02 在真实 Win64 调用路径核验 du_trim("0") 和非零串、2−3、2+3、科学及位运算，核对结果和重启恢复。V-03 缺失、错配或损坏组件拒绝，禁止静默回退。分别核对编译、大小、首帧、工作集、私有内存、运算和系统负载。重型准备、人工性能实验与日常测试分开，新增用例每例不超过 10 秒。复审和汇总固定组由后续合入阶段执行。

## 7. 验收标准
AC-01 原始应用零改动、发行优化有证据。AC-02 原生执行正确、无开发依赖，宿主能保留历史。AC-03 负控与对照测量可重放，清楚说明未覆盖项。

## 8. 执行步骤
D:/autostack/.wt/calc-ac-release/auto-lang，分支 local/calc-ac-release，证据 D:/autostack/plan-artifacts/calc-ac-release。本地两仓协作，合入另行复审。
- [x] T-01 work · 原版七模块编译、主题资源、借用和所有权诊断。 V-01 / AC-01
- [x] T-02 work · 修复复合循环的短路行为，验证右侧不能执行及连续运算。 V-02 / AC-02
- [x] T-03 work · 提供原生优化、存储 ABI、加载回执，完成实际宿主交接。 V-03 / AC-03

## 9. 复审记录
stage: new · LOCAL-LANG-CALC-AC r1 · outcome: pass · next: work。仅本地立项，用户本轮已授权。未执行正式复审、合并或上传。


stage: work · LOCAL-LANG-CALC-AC r1 · outcome: executed · next: review。2026-12-28 本地执行 3/3。尚未独立正式复审、合入、上传或部署。

- T-01 / V-01 已通过。afab09aeed 增加 ac-native build-package 和构建期兼容层，读取原始七模块。lang/check_snapshot.log 对照 Git 对象、主题与库。lang/no-overlay-1 验证不带计算属性补充的原生模块也可独立编译。从实际工作目录直接构建另见 current.log。旧入口负控与失败原因留在相邻 calc-ac-a2r/ac/README.md。
- T-02 / V-02 已通过。eab1dae8a6 修复复合循环条件求值。loops/test-before.log 有一个预期失败，loops/test-after.log 10/10，0.30 秒。loops/README.md 记录短路与 continue 正负控及 Win64 连续计算。原始键盘操作覆盖 2−3 与 2+3、50 条历史截断。
- T-03 / V-03 已通过。afab09aeed 提供 speed 编译、导出表与来源回执。lang/test-acmod.log 9/9，0.04 秒。lang/verify.log 复核 5 份原生模块，错配和损坏均拒绝。最终模块见 ac-current/module，宿主及 181 组对照见 final-guest.log。SD-01 已同步组件规范第 11 节。保留旧入口，其余平台与更一般的类型推导仍按已有能力工作。

交付与性能证据根目录为 D:/autostack/plan-artifacts/calc-ac-release。详见 报告.md、summary.json 与 validation.log。复核命令为 python -B validate.py。直接重建为 python -B rebuild.py ac。各次编译准备与重复性能实验独立计时，未并入短回归。合入前另行处理正式编号、复审与固定组验证。

## 10. 待澄清事项
正式编号待 Spark 主检出按仓分配。禁止代填。仅验证 Windows x64。
