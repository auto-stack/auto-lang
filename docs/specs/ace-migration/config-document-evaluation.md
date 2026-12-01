# ace-migration: config-document-evaluation — ACE 配置文档求值规范（PLAN-982）

> Status: **已交付并验证**（PLAN-982 B-CONFIG-I/V/R，两仓端到端实现与独立复审 PASS；
> 源设计：[docs/design/ace-config-document-evaluation.md](../../design/ace-config-document-evaluation.md)）。
> 本文件记录**已验现值合同、数据模型、资源预算、验证映射与具名边界**；未列入的能力不视为已支持。

## 1. 架构与求值管线

配置文档（`pac.at` / `am.at` / 配置源码）的求值通过**公开中立合同与执行桥分离**落地：

1. **中立合同层（`auto-lang-core`）**：
   - `crates/auto-lang-core/src/ace_config.rs`：纯数据请求/结果/身份/代价/预算模型
     （`AceConfigRequest`、`AceConfigReport`、`ConfigDocument`、`ConfigNode`、
     `ConfigValue`、`ConfigContext`、`ConfigEvalLimits`、`ConfigIdentity`、`ConfigCost`、
     `ConfigEngineChoice`）。零 ACE 运行时依赖，零旧 VM fallback。
   - `crates/auto-lang-core/src/ace_entry.rs`：`AceExecutor::eval_config`（默认实现具名
     返回 `HostFailure { code: "ace.config/executor-unsupported" }`）与 `eval_config_with_ace`。
   - `crates/auto-lang-core/src/config.rs`：`AutoConfig::from_{code,file}_with_engine(.., AceAv | LegacyVm)`。
2. **共享前端与 AV 运行时（`experimental/ace`）**：
   - `experimental/ace/crates/core/src/source/config_document.rs` + `config_ops.rs`：
     `SourceProfile::ConfigDocument`（`auto.source.config-document.v1`）将整份配置文档投影
     为**单个顺序入口** `d___cfg_document` 的受检 `auto.config.*` 调用（非逐字段独立求值），
     所需能力键 `config.document/1` 进入 `requires`。
   - `experimental/ace/crates/av-core/src/config_document.rs`：会话化 `ConfigDocumentBuilder`
     （node/object/list/value 句柄、kind 校验、防重挂与环检测、值节点/字节预算），经
     `PlatformCall` 运行期分流并在会话结束时导出 owned 快照（`OwnedDocument`/`OwnedNode`/`OwnedValue`）。
3. **宿主桥与产品消费（`auto-lang-ace-host` + `auto-man`）**：
   - `crates/auto-lang-ace-host/src/config_document.rs`：`eval_request` 全链
     （`compile_config_document` → `lower_checked_owned` → `verify_mir` → `encode_abc` /
     `verify_abc_bytes` → `open_session` → AV 执行 → `close_session` → 投影中立
     `ConfigDocument` → `ConfigIdentity::of(engine="av")`）；全部错误路径统一 abandon 会话、
     零 legacy 回退。
   - `auto-man/crates/auto-man-runtime/src/config_engine.rs`：覆盖四处 `pac.at` 读点
     （`automan.rs` 探针/正式、`pac.rs` dep、`ace_candidate.rs` 候选腿）及 `auto config`；
     桥已装默认走 `AceAv`，无桥构建走 legacy 并打印一次性可观测提示，显式
     `AUTO_CONFIG_ENGINE=av|ace` 在无桥时具名拒（`ace.host/executor-unregistered`），
     `observation()` 提供真实 `ace_dispatches`/`legacy_dispatches` 计数。

## 2. 已验语法、值面与语义

| 维度 | 已验行为 | 永久用例 / 门禁 |
|---|---|---|
| 文档语法 | 顶层 `key: value`、三形 dep（`dep bps{}` / `dep "stylekit"{}` / `dep("kernel"){}`）、`#` 行注释、JSON 形文档（字符串键/逗号/尾逗号）、块形对象、空列表 `[]`（config 专用规则 `cfg-empty-array-lit`，共享 `array-lit` 不变） | `plan982_config_document`、`p982_vcfg_cases`、`p982_config_empty_list` |
| 控制流与作用域 | `if`/`else`、`var` 重声明即赋值、块作用域、字面数组 `for` 展开（`for d in (["a","b"])` 或绑定字面数组的 `var`） | `p982_vcfg_cases`、`p982_config_for_unrolls_literal_lists` |
| 上下文注入 | `ConfigContext.args` 支持 bool/i32/char/text（内建 `on`/`off`）；注入值作为可变全局且**胜出**同名文档默认 pair（被覆盖的 RHS 不执行）；文档 `var` 可局部遮蔽；不支持种类具名 `ace.config/inject-unsupported`，越界具名 `ace.config/inject-range` | `p982_config_engine`、`p982_vcfg_cases` |
| 模板插值 | 普通字符串内 `${expr}` 重写为 `__fstr`；节点头占位默认留字面与 legacy 对齐；设 `AUTO_ACE_TEMPLATE_NODE_INTERP=1|true|yes|ace` 启用节点位插值 | `p982_pac_corpus_probe`、`plan982_ace_clib_template` |
| 宽标量 | 默认仅 i32/bool/char/text/对象/列表/节点；设 `AUTO_ACE_NUMBER_SURFACE=1|true|yes|ace` 接受 `f64`（按 bits 位精确）与 `u64`（十进制文本通道） | `p982_config_wide_scalars` |
| 对象字段搬运 | `picked: obj["x"]`、`picked: obj.x` 及节点体内 `heap: kernel["heap"]` / `heap: kernel.heap` 按名搬运保值 | `p982_config_field_spelling`、`p982_config_field_move`、`p982_config_dot_form` |
| 身份与代价 | `ConfigIdentity` 覆盖源内容哈希 + 结构化上下文值摘要 + engine；`ConfigCost` 记录 steps/nodes/bytes/depth/`callee_count` | `p982_vcfg_cases` |
| 真实语料对账 | 同树真实 `pac.at` 语料与 legacy 逐字比对 0 分歧（145 OK / 0 diff，注入 `name` 后模板族 296 一致） | `p982_pac_corpus_probe` |

## 3. 资源预算、错误与生命周期

- **预算映射（具名适配）**：`ConfigEvalLimits` 默认 nodes=100,000（同时约束宿主值节点与导出节点数复核）、wall=5s（覆盖解析→导出全段，编译/准入前与导出后均检查 deadline）；步数/字节/取消均映至具名 `ResourceDenied` / `Cancelled`。
- **深度边界**：`MAX_PROJECTION_DEPTH = 2048`（超限具名 `config.projection/too-deep`）；实测 ≤1976 层可完整服务（1980+ 触发冻结的 16 MiB `VerifyMemory` 预算具名拒绝，无 panic）。永久用例钉住 1000 层整链服务与 2000 层不崩。
- **失败保旧**：配置解析/求值/运行期 trap 错误在产物写盘前终止，绝不写 `state`/lock 或半成品，修复后下一次真实读/运行立即恢复。

## 4. 具名边界（不超宣称）

- **运行期列表 `for`**：迭代源为注入/计算列表时具名拒绝 `source.config-document/pending`。
- **表达式位对象读取与 FStr 对象字段**：对象字段正式用法为值位按名搬运；表达式标量读取与 `"${obj.x}"` 在 bind/类型期具名拒绝（`source.undefined` / `source.type-mismatch` / `source.fstr-syntax`）。
- **保留字键**：如 `tag:` 等保留字作 pair key 仍按保留 token 拒绝。
- **迭代式导出与完整二阶段 dep 上下文**：当前投影为带 2048 深度守卫的递归实现；dep props 作为注入 args 覆盖子包根属性，完整多阶段上下文解析未扩展。
- **平台**：执行桥 `auto-lang-ace-host` 为 Windows-only；非 Windows 下默认配置腿可观测落 legacy，显式 `AUTO_CONFIG_ENGINE=av` 具名拒绝 `ace.host/executor-unregistered`。
