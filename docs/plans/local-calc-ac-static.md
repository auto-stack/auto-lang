---
plan_id: LOCAL-LANG-CALC-STATIC
status: execution_done
feature_name: calc-ac-static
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
# auto-lang · AutoCalc 静态原生桌面试点

> **主线接续**　两仓从 `master` 获取代码，后续见 [Spark 桌面路线](../design/strategy/v06-m9-m13-delivery-roadmap.md#spark-handoff)。以下记录保留当时的试验分支、路径和验收范围。

## 0. 变更摘要
本地增量项目。用户已授权两仓实施和实测，禁止上传。依照 Spark 统一取号规则保留本地标识，不写计数器。

## 1. 目标
Windows x64 原版 AutoCalc 2.1.1 直接 release 编译，消除逐事件全量复制、A2R 视图依赖、启动展开模块。修复对照链运算分组。

## 2. 架构方案
应用逻辑由 AC 编译，AutoUI 只用原始声明绑定原生控件。对象在构建期与宿主链接，保留旧动态路径。静态数据和多实例边界要可验证。两仓协作，A2R 基线须走实际修复版发射器。

## 3. 技术栈
Rust、Cranelift、MSVC、AutoUI/Iced、Python 3。本机 Release SDK。

## 4. 需求分析与背景调查
基线 auto-lang@88b4076efc，docs/plans/local-calc-ac-release.md 第 9 节、AutoLang docs/design/63-ac-autoui-native-host-seam.md 及 docs/specs/auto-ac/component-loadable-module.md。上轮宿主每事件读 53 字段、12 键，先生成 A2R 再改装并展开 DLL。上轮 6 例程序员除法丢括号。冻结 auto-calc@e3b63e935c128bd6b15ee12996b0e89b24e71f01。只在独立工作树修改，旧工作树及用户改动保留。

## 5. 详细设计
为 crates/native 的 ac-native build-package 新增静态目标及清单，链接独立原生代码与支持库。
在写入边界提供可靠的增量信息。验证字符串替换、同值更新、重复事件、生命周期。
核验符号、实际桌面链接、非静态路径兼容与跨仓正确性。

### 规范增量
SD-01 更新 docs/specs/auto-ac/component-loadable-module.md，补入静态构建与增量交接，保留兼容边界。对应 AC-01 至 AC-03。不改路线图或默认发布策略。

## 6. 测试设计
V-01 核对原始 Git 对象和静态产物，禁用 A2R 输入，拒绝错误来源和签名。V-02 核验字段读回次数和完整状态、窗口与重启。V-03 用真实发射器重放 181 场景，独立核对除零和优先级；重复计时构建、大小、启动、内存、交互、求值。工作阶段以目标回归和实物联调为主，单例 10 秒内。显式准备、性能实验另计，合入门禁后置。

## 7. 验收标准
AC-01 原始七模块一致，AC 无需生成 A2R 业务/视图或启动展开原生模块。AC-02 增量同步可验证且 UI/存储正确。AC-03 原六例修复并无新增差异，有可复验比较报告。

## 8. 执行步骤
D:/autostack/.wt/calc-ac-static/auto-lang，local/calc-ac-static。证据 D:/autostack/plan-artifacts/calc-ac-static。
- [x] T-01 work · 为 crates/native 的 ac-native build-package 新增静态目标及清单，链接独立原生代码与支持库。 V-01 / AC-01
- [x] T-02 work · 在写入边界提供可靠的增量信息。验证字符串替换、同值更新、重复事件、生命周期。 V-02 / AC-02
- [x] T-03 work · 核验符号、实际桌面链接、非静态路径兼容与跨仓正确性。 V-03 / AC-03

## 9. 复审记录
stage: new · LOCAL-LANG-CALC-STATIC r1 · outcome: pass · next: work。用户本轮授权，待实际验证与后续独立复审。


stage: work · r1 · outcome: execution_done · next: review。工作树 D:/autostack/.wt/calc-ac-static/auto-lang，分支 local/calc-ac-static。AutoLang 73a3637a9c，AutoUI 3b564a742。用户仅授权本地，尚未正式独立复审、分配 Spark 编号、合入或上传。

- T-01 / V-01 · 73a3637a9c。静态构建使用 ac-native build-package --release --static 和 ace-collections-runtime/static-host。原始 7 模块哈希一致，827 个 COFF 对象、1 个归档与 ac.static/1 清单交付。run/ac/module/app.acstatic.json 和 lang/static-final/app.acstatic.json 同 SHA-256，见 run/validation.log。
- T-02 / V-02 · 73a3637a9c。根尾部按字段顺序累计位图，存储写入版本只在成功时推进。lang/probe-static-final/run.log 默认栈验证 224 次事件、10,560 个字段、566 个值变化全部命中，运行约 5.2 毫秒。lang/negative/probe.log 覆盖同长度字符串、回滚、短缓冲、重开与版本负控。标记允许保守误报。初次发现的大帧跨栈保护页已在静态发行 ISA 启用内联逐页探测后复核。
- T-03 / V-03 · lang/test-acmod.log 13/13，0.02 秒。lang/negative/controls.log 拒绝旧库及损坏对象，旧清单不受影响。静态宿主与修复后的对照版在 181 场景无差异。动态模式保留，尚未做全平台回归。SD-01 已写入组件规范 §12。

证据根目录 D:/autostack/plan-artifacts/calc-ac-static。报告.md 与 run/all-metrics.json 由原始数据生成。运行 run/validate.py 验证身份和样本，host/replay.ps1 -Mode Run -Build ./shipped 在 host 目录重放已准备的测试。编译准备、重复性能测量和界面取图独立于短例。合入阶段的固定组和全量平台门禁仍待执行。A2R 发射器本轮编译单元使用优化构建，其余工具依赖复用本机调试缓存，两版应用使用相同 Release SDK。高后台负载下的启动数据只适用于本次实验。

## 10. 待澄清事项
正式编号待 Spark 分配。仅本地，未授权上传和主线合入。
