---
plan_id: PLAN-1335
plan_revision: 1
review_scope: final
verdict: pass
reviewed_commit: a6ec7b09471e8459b642403e21a668b44db7e35c
reviewed_web_commit: 8254ff17f5a230e19c90bb73290899f18ad277d7
---

# PLAN-1335 独立复审

## 第一轮

独立复审由分离上下文 final_review 执行，未参与原实现。冻结 AutoWeb a5ebc384547182c5a07b5d5868a79659d7fee6fd，AutoLang 6266ca73d56ab81c074f4c5549d59b05bc63f8bd，AutoDown 6cdc26304a4c5273a33fe8ab7b13cd5729fd8207。复审沿 PLAN-1335 r1 和提报的实际原样、编辑、负例、迁移证据核查公开生成、文件发布及合入范围。

- F-1335-01（P1，AC-01/02/03）。rust_sidecar 的模块名可与已验证的 provider 桥接文件冲突。api_gen 在发射并记录哈希后施加侧车，覆盖 src/__auto_web_provider.rs，但发布 generation.json 前未核对最终字节。对照台在原样夹具加入同名侧车后，正式 generate_api 返回 0、写出收据及非准入的侧车字节。运行 2.957 秒，侧车摘要 7ccb2bed84d09d008988f1a904ba189a0a08d45d8451e4d7b13a42b1c51740c9。修复前置名字冲突并在发布收据前校验最终桥接文件。核查 Windows 大小写别名。
- F-1335-02（P1，AC-01/03）。共享 target 下 native DLL 名只含 provider 内容身份。V-01 和 V-04 的 DLL 同名，SHA-256 分别为 00f03dcae0513d32194f0f6a50d7a8d435557757eeff89ecd481512c77ae3cad 和 c4c4557a424ecc784c6818ac5d103d59077bacca9c83dfd2c5e17626d3dc2c3d。在共享 profile 目录会争用路径，Windows 活动实例可能阻挡写入。给成员绑定不同链名，分发保持同一成员身份，补共享 target 双成员与现有实例同时运行验证。
- 合入检查。AutoLang master 不含 scoped Web 发射接口，冻结枝祖先包含五个无关 Reader 提交及两笔仍在执行的 PLAN-1329 改动。当前语言工作枝不能整体进入 master。合入候选必须从当前主线隔离必要接缝，保留其他计划和原发布验收边界。
- 规范增量目标为 AutoWeb 自有 HTTP 合同及生成成员分发规范。AutoLang 的现有项目文档是所有权指针，应保留单一来源。

结论 needs_fix，返回 PLAN-1335 work，待修复后复审新冻结提交。

## 终审

独立复审 final_review 对 AutoLang a6ec7b09471e8459b642403e21a668b44db7e35c、AutoWeb 8254ff17f5a230e19c90bb73290899f18ad277d7、AutoDown 6cdc26304a4c5273a33fe8ab7b13cd5729fd8207 给出 AC-04 pass。AutoWeb 的实现收口为 b261600，规范提交为 8254ff1。两项复审发现已关闭，文档核对范围为 AutoWeb 的 docs/specs/http-contracts.md 与 docs/specs/generated-service-member-delivery.md。

- F-1335-01 在工作区创建前拒绝后端伴生和 rust_sidecar 的桥接保留名及 Windows 大小写变体，发布收据前校验最终 provider 文件。新增冲突用例实测通过，0.089 秒。
- F-1335-02 链名绑定成员和 provider，采用暂存后重命名。相同 provider 两服务共享 target，第二个在首服务存活期间完成实际 Cargo 构建。每个 DLL 的路径独立，第一份运行文件摘要保持，两个实际 HTTP 请求均返回 200 / JSON 4。首次验证两次 Cargo 构建分别为 8.851 和 6.089 秒。
- AutoLang 从 ef00c42fed 主线隔离配对 scope 和所需伴生签名、异步接缝。保留主线 copy 标识符及 Bearer 发射，未带入 Reader 原生或导航提交以及 PLAN-1329 的 tag、构造器尾逗号、Bearer 实现或其测试及计划文档。两笔窄补丁保持主线 copy 语法和嵌套 try 的生成绑定。首个主线前移探针暴露旧 r-copy 已由 PLAN-1331 退役，删除该陈旧关键字引用后通过。
- 主线候选的原样、provider 编辑、具名拒绝、纯 Auto 及迁移完整回放通过。迁移清单中的两个源修订与冻结候选一致。以缓存可用版本离线解析包内锁，从空 target 锁定构建 173.816 秒，通过后直接冷启读到 HTTP 200 / JSON 4（0.638 秒）。之前离线施工选中了未缓存的 chrono 0.4.46，退出 101，改为离线解析锁后完成验证。
- Web 新增用例 4/4，进程墙钟分别为 1.901、0.088、0.089、3.194 秒，显式准备 3.926 秒。既有 scope、types 合计 3/3，准备 7.815 秒，分别执行 2.675 与 3.904 秒。语言 web_lib 定向 6/6，准备 34.274 秒，执行 0.081 秒。原嵌套 JSON/try 断言通过。现有权威断言保持。
- 合并阶段单独执行 a2r-std、auto-host-runtime、auto-generation-core、ace-source、ace-a2x 的冻结固定组，并核对最终落地及受检清理。独立复审结果不包含该门。
