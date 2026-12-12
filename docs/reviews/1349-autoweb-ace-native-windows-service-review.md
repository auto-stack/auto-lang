---
plan_id: PLAN-1349
plan_revision: 1
review_scope: final
verdict: pass
reviewed_commit: 6aa1512a3234c814ed9417d4e38e4e173ea571ad
reviewed_web_commit: 10db13179af1f1cf35ba9f5ca7d05bd9e37082f0
reviewed_man_commit: 1d29cc97e9bc514e1018b076abd3de2aae0353e0
reviewed_ui_lock_commit: 138a72f766eb1804b9921f0dd96787afcab762df
---

# PLAN-1349 r1 · Windows ACE Native 服务复审

## 第一轮 · 2026-12-13 · needs_fix

review_scope: final。独立复审人 Codex `/root/review1349` 只读检查提交、日志和契约。主会话负责实机重放及文档。批准快照为 AutoLang `454eb64dfe:docs/plans/1349-autoweb-ace-native-windows-service.md`，Git blob `b0a5d103e1e2e70754133b4ba610b7a7d1889f09`。固定 §1–7 及任务含义。

工作树位于 `C:/Users/zhaop/.codex/worktrees/lang-1349/`，分支 `codex/plan-1349-dev`。各自 base → reviewed_commit 为 AutoLang cc8f9bd241 → 27249782d5、AutoWeb 9d26397 → 91e1e8d、AutoMan 61a5239 → 9a5e4f0。依赖 AutoUI 7f2e29ab、AutoDown 84f67df。五树 clean。三仓 diff --check 通过。

原有用例和工作证据覆盖 Win64 ABI、PE 静态链接、坏源码保旧、配置、IPv6 和 Core 启动。主会话仅重放原版、变异版独立 PE，各 12 项通过，含清理 0.819/0.787s，墙钟 0.940/1.018s，echo(11) 为 22/33。复用 Web 8/8（171 未选，准备 6.10s，运行 1.207s），新增两个用例 0.080/0.081s，无隐式构建。未宣称运行了完整 A2R 冷编。SD-02 与实现一致。SD-01 有以下问题。

| 编号 | 影响与证据 | 复验要求 |
|---|---|---|
| F-01 | AC-02。Native dispatch 使用 server_route.rs::url_decode，将 %E4%B8%AD 逐字节转字符，路径和查询的中文会乱码。代码反例，原实机只覆盖 JSON。 | GET 路径、查询的多字节 UTF-8，非法编码 400，保留原 JSON。 |
| F-02 | AC-01/02。auto-api-contract 的 plan_param 按子串匹配，/foo/:ids 的 id 被错误归入 Path，/foo/2?id=3 无法取得 5。 | 精确段匹配，GET 查询和 POST body、参数顺序和缺参。 |
| F-03 | AC-04。AutoUI 的 Web 依赖块缺少三项新增依赖。工作树 cargo metadata --locked --offline --format-version 1 --filter-platform x86_64-pc-windows-msvc 返回 101。 | 同步必要下游锁，重新检查实际工作树解析。 |

将受影响工作交回修复。合入前需刷新 Lang 1336 落地后的依赖基线，再做独立终审及完整受影响组。

## 第二轮 · 2026-12-13

复审对象为 r1 修复收据 05ed8c4f9c，计划正文 Git blob 88d99fa8a4677644478ccd5d56950452a584e42c。技术范围、§1–7 与第一轮一致。独立复审由 Codex /root/review1349 在同组工作树只读执行，主会话负责实机确认与记录。实现提交见文首。Lang 基线 7530eb1973，Web 9d26397，Man 61a5239，UI 02722d41，Down 84f67df。四仓 Cargo.lock Git blob 前缀依次为 23feadc4ff、9666211cdd、87692cdc13、e961d974a6。身份复查时五树均 clean。

| 验收 | 结论及复验 |
|---|---|
| AC-01 | checked frontend → lower_checked_owned → verify_mir → emit_objects。受限单块、无状态、无调用，按名称、顺序及 carrier 对齐，带版本符号的分派对象与路由表一同链接。原样 PE 的 echo(11) 为 22，修改源乘数后为 33。混合四参返回最后一个 UTF-8 字符串，负整数正常。 |
| AC-02 | 独立 exe 仅系统导入。原样、变异、保旧及 IPv6 运行每次 12/12，另有 Core CLI IPv6 实测 12/12。F-01/F-02 六路由专例 15/15。查询、路径、请求体、错误后继续服务、关停与端口释放都有实测。 |
| AC-03 | float 在链接前具名拒绝，错误 SDK 根报 native-host，原 PE SHA-256 不变。effectful 调用在受检 MIR 层拒绝。 |
| AC-04 | 未引入 Core 反向依赖，Web 继续消费轻合同、ACE 和生成公共入口。Tauri/LSP 不在本次改动中。F-03 八处 locked 元数据回读成功，UI 仅同步三条依赖。AV 实连、A2R 发射已核，完整固定组由 merge 执行。 |

| 新增用例（test profile） | 断言 | 秒 |
|---|---|---:|
| native_service::builder::tests::checked_fixture_emits_win64_handler_objects | 六个导入与 x64 COFF | 0.159 |
| native_service::builder::tests::effectful_or_unbounded_handlers_cannot_link | d_echo 调用被拒 | 0.276 |
| native_service::builder::tests::prefix_siblings_keep_declaration_order_and_transport | 两种捕获写法、入参顺序和来源 | 0.134 |
| http_server::server_route::tests::native_route_decodes_utf8_and_rejects_invalid_arguments | UTF-8、加号、坏转义和 404 | 0.033 |
| contract::tests::capture_names_match_whole_segments | id/ids 分类的 GET 和 POST 正反例 | 0.009 |

五例均低于 10 秒，无日常用例内构建。构建、独立集成与资源等待分列于[计划 §9](../plans/archive/1349-autoweb-ace-native-windows-service.md)。Web 18/18，163 未选，契约定向 1/1，23 未选。编译警告如现有 server_model 的 glob 可见性、contract.rs 的 return_bare_name 和 native 旧 lowering 分支均在本次逻辑外。未添加调试打印。没有遗留待修的本范围缺项，复杂项目及完整冷编 A2R 保持原范围。

冻结 SD-01 [HTTP 契约](../../../auto-web/docs/specs/http-contracts.md) Git blob 73ba8783c20d2936b033d384c2bb927b6df25d4d、SD-02 [交付](../../../auto-web/docs/specs/delivery.md) 183b743985b7dedc9200cc3dd96d193686fd9624。均修改既有章节所在文档。无新增/退役语言规范组件，无目标或里程碑状态变更。

独立复审结论 pass。F-01、02、03 关闭。锁文件离线解析使用主会话记录。Lang 主干文档与四仓治理、UI 主干独立图形改动未触及本次交付路径。合入前需核对移基等价、执行 cargo t ace-native api 并回读达标。随后核对落地文档，归档并执行保护清理。

## 合入基线复核

独立复审人 /root/review1349 确认 Lang 8fcf2c482b、Man caf1e82、UI c8307ebf 的增量不改变首版行为证据。合入方核对补丁等价、预演树、四仓依赖锁与落地标识，刷新固定组。详见[报告](../reports/1349-autoweb-ace-native-windows-service-report.md)。
