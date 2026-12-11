---
plan_id: PLAN-1335
plan_revision: 1
review_scope: final
verdict: needs_fix
---

# PLAN-1335 独立复审

## 第一轮

独立复审由分离上下文 final_review 执行，未参与原实现。冻结 AutoWeb a5ebc384547182c5a07b5d5868a79659d7fee6fd，AutoLang 6266ca73d56ab81c074f4c5549d59b05bc63f8bd，AutoDown 6cdc26304a4c5273a33fe8ab7b13cd5729fd8207。复审沿 PLAN-1335 r1 和提报的实际原样、编辑、负例、迁移证据核查公开生成、文件发布及合入范围。

- F-1335-01（P1，AC-01/02/03）。rust_sidecar 的模块名可与已验证的 provider 桥接文件冲突。api_gen 在发射并记录哈希后施加侧车，覆盖 src/__auto_web_provider.rs，但发布 generation.json 前未核对最终字节。对照台在原样夹具加入同名侧车后，正式 generate_api 返回 0、写出收据及非准入的侧车字节。运行 2.957 秒，侧车摘要 7ccb2bed84d09d008988f1a904ba189a0a08d45d8451e4d7b13a42b1c51740c9。修复前置名字冲突并在发布收据前校验最终桥接文件。核查 Windows 大小写别名。
- F-1335-02（P1，AC-01/03）。共享 target 下 native DLL 名只含 provider 内容身份。V-01 和 V-04 的 DLL 同名，SHA-256 分别为 00f03dcae0513d32194f0f6a50d7a8d435557757eeff89ecd481512c77ae3cad 和 c4c4557a424ecc784c6818ac5d103d59077bacca9c83dfd2c5e17626d3dc2c3d。在共享 profile 目录会争用路径，Windows 活动实例可能阻挡写入。给成员绑定不同链名，分发保持同一成员身份，补共享 target 双成员与现有实例同时运行验证。
- 合入检查。AutoLang master 不含 scoped Web 发射接口，冻结枝祖先包含五个无关 Reader 提交及两笔仍在执行的 PLAN-1329 改动。当前语言工作枝不能整体进入 master。合入候选必须从当前主线隔离必要接缝，保留其他计划和原发布验收边界。
- 规范增量目标为 AutoWeb 自有 HTTP 合同及生成成员分发规范。AutoLang 的现有项目文档是所有权指针，应保留单一来源。

结论 needs_fix，返回 PLAN-1335 work，待修复后复审新冻结提交。
