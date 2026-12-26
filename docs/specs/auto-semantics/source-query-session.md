# auto-semantics 普通源码查询会话（SQ-A，934）

> **Status**: experimental（PLAN-934 冻结；实现 = `experimental/ace/crates/source-query/`）。
> 现行规则以本文为准；旧 `S796` 页语义、`ac796/*` 命名域与 796 探针**不变**，
> 934 是并行的新命名域，不占用也不改写字节含义。

## 定位与边界

- 934 位于 **core 绑定** 与 **consumers（AV/native/A2X/Rust/C）** 之间：
  依赖 core 公开 AST、796 中立求解器、语义契约与统一 artifacts；**无**
  AV/native/目标发射依赖。core 不依赖本层（方向单向）。
- 本层拥有：每 body 的**不可变事实页**、完整查询键、正负依赖、宿主安装协议、
  恢复准入与页持久化。**不**拥有：名字/作用域/签名绑定（core）、求解算法
  （复用 `ac796-bidir-worklist/1`，只扩输入不复制求解器）、HIR 发射/校验（core）、
  目标产物（各 consumer）。
- 有限面：Core/Scalar 的 i32/bool 普通函数/局部/控制流/直接调用/命名绑定。
  面外（record/enum/集合/闭包/text 方法等）是**受控拒绝**，不静默 Any、不回落旧推导。
- 与 935/936：本层不实现用户模板/CT 节点；935 实例、936 普通源码 CT 在其上叠加。

## 身份与版本（键）

生产/模式/算法/目标语义：
`producer=plan934/source-sq`、`schema=ac934/source-sq/v1`、
`profile=source-sq-scalar-i32/1`、`algo=ac796-bidir-worklist/1`（复用）、
`target=logical-only/v1`。

| 轴 | 内容 | 不入键 |
|---|---|---|
| 逻辑身份 | package + 真实 module + owner（`ac934/logical/v1` 哈希） | 928 目录 `content_sha`、目录 instance、ordinal |
| 签名轴 | 名字+参数名/mode/类型+结果（`ac934/fn-sig/v1`），**不含 body** | body 内容、span |
| body 轴 | 结构 token（kind/字面量值/名字/算子/实参绑定，`ac934/fn-body/v1`），**不含 span** | 绝对位置、空白、注释 |
| 能力集 | 调用方 capabilities（排序去重） | 调用顺序 |

- `QueryKey = query kind + logical + 签名轴 + body 轴 + profile/algo/schema/producer/target + caps`，
  canonical 为域分离长度前缀哈希；**同键不同 payload 必须拒绝并定位**，不靠清库。
- **逐查询正/负依赖**：
  - InferBody 正依赖 = 自身签名 + 实际读到的 callee 签名版本；负依赖 = 求解期
    "该 fn 名不存在/唯一"的候选集；不含无关 body/候选域。
  - FnSig 只读声明面；body-only 编辑不得使其失效。
  - 526/新增 record 字段闭包/SCC 属 935/后续，不在本层承诺。

PLAN-944 的显式模块装配可为每个真实 owner 提供声明 context（操作语义
版本/签名/mode/显式 requirements 的内容版本）。SignatureCatalog 在
`ac944/declaration-context/v1` 域组合基础签名轴与该 context；默认空映射
完整保留原934键。正依赖继续读取该 catalog 的当前版本，需求变更使真实
读者失效；物理 provider/完整 manifest不进入该签名轴。根 `/3` 恢复必须
匹配调用方当前 context，旧 `/2` 不重解释。跨两端单根发布与候选源图所有权
见 [ACE绑定与装配](../stdlib/design/ace-binding-and-assembly.md)。

## 事实页（`InferBodyFacts`）

- 自描述：`name`、`logical`、`body_version`、信封四元组、`revision`、`steps`。
- 节点事实按 **body 结构 id**（规范前序 walk）索引：`kind + PortableTy(i32/bool/void)`；
  binding 事实按声明节点，diagnostic 以节点引用（不持久化 span）。
- **同 span 多事实**：core parser 给一元表达式与其操作数同一 span（`!1` 两节点都是
  `30..31`）。solver 的 `expr_types` 按父先子后的出现序产出，walk 用
  `span_occurrences()` 同序对齐；供给侧 `TypeSupply::expr_tys(span)` 返回该 span 的
  全部事实，core 安装与本节点规则**相等**的那一条，一条都不等则 `source.fact-mismatch`。
  错配对不会静默成错类型：core 的逐节点规则检查在 bind 阶段打红。
- **不含** name/span/intern slot 作为身份；持久 payload 只有 portable 类型与名义引用。
- 准入（全部通过才可用）：信封（producer/schema/algo/profile）→ body 版本 →
  node id 存在/kind 匹配/无重复 → 覆盖每个表达式节点 → 无诊断。失败即拒，
  **不得**"查不到就推导"。

## 消费（事实驱动 HIR）

- core 保留绑定：`resolve_with_supply` 下每个 scalar 表达式/`let` 的 VT 由事实页安装，
  core 自身规则降为**校验**；不匹配/缺失 = bind 阶段 `source.fact-mismatch`/`source.fact-missing`，
  HIR 之前拒绝。旧 `compile_*` 入口保持原行为，仅作兼容/差分参照。
- 发射经 `emit_resolved_parts`（不 resolve、不 typecheck），随后真实 HIR 校验。
- 共享入口 `compile_via_facts`：parse → 每 body 事实 → 事实供给 bind → emit → verify → `CheckedModule`；
  有限面内与 legacy 入口产出**逐字节相同 HIR**（同一 checked 产物供四端消费）。
- **产品入口 `compile_scalar_product`**（T-08 起 AV/native/A2X 的默认冷路径）：
  - 接受路径 = 事实 lane：类型全部来自事实页，`Counters::diagnostic_verdicts == 0`；
  - **语言拒绝**（某 body 页携带 solver 诊断或缺覆盖）= 由 core 前端自身的诊断路径
    给出**逐字** stage/code/message/span（19 个冻结反例逐条相同）；事实 lane 不产出
    HIR、不安装事实、不缓存；若前端口径反而接受该模块则入口硬红
    （`source.fact-diagnostic`），**不静默回退**到旧类型生产；
  - 面外/资源/取消 = `source.unsupported`/`source.fact-resource` 受控拒绝，同样不回退。
  - 产品入口同时返回已准入的 `BodyTypeSupply`，供宿主用
    `core::source::resolve_env_with_supply` 把**保留环境**从同一批事实种子化
    （AV warm session / A2X cold assemble）；旧 `compile_*` 入口保持原行为，仅作
    兼容/差分参照。
- 只读查询返回绑定本 revision 的 view；命中报告 ≠ 可执行替换。

## 宿主安装（两阶段）与并发

1. `prepare`：按完整键查/解事实，不安装、不发布、不建 target。
2. target-ready：需要可执行目标的调用方附加 ready 句柄。
3. `commit` 重验：取消标志 → base revision（迟到不装）→ 当前源完整键 → 全部正依赖版本
   → fn 负候选集（PLAN-1031：候选读集含缺失 fn 名时，整个 fn 候选集指纹在提交点须仍
   等值——与会话缓存命中同一粗粒度规则；无关新增函数名同样失效，不做更细粒度）。任何
   重验失败在 `sink.put` 前拒绝、不发布不换 current/target；既有函数 body-only 编辑不改
   候选集/签名，候选保持可提交。
4. 一次切换 source/语义 root/target 的**单一 current 记录**；任何失败保旧。
- 提交点前依赖变更必须失效/重试；提交点后丢 ack 按原请求身份幂等恢复，不称回滚。
- single-flight 按完整键：一次计算共享；waiter 取消不污染他人；同键异 payload 拒。
- `PageSink` 为唯一存储缝；统一 ManagedStore 适配（层 `S934`、carrier `SnapshotRecord`、
  页 codec 版本化 + 读回准入 + project soft root）已实现；required-closure/根注册策略随 929 协议。

## 恢复（R 轴）

- 来源/CST/声明恢复归 929；934 只负责 facts 页与其准入。
- R 只做 decode/深验（当前源 body walk → 页版本 → id/kind/覆盖/诊断 → 信封），
  **不调 solver、不重建语义 body 再称 verify**；缺必要页 = 拒绝该恢复车道，
  显式 cold 是另一请求，不静默降级。
- 恢复页可 `seed` 入会话（须通过同一深验且 logical 属本模块），使恢复后**首个编辑**
  只重解被改 body；坏首编辑的页带诊断被拒，修复后再出干净页。
- 计数器在恢复前安装；未改单元额外 I/O = 0。

## 预算

- 求解沿用 796 原门：5s / 1,000,000 steps；页 ≤512KiB、managed 16MiB、hot8+scratch8；
  A2X 48MiB 含本层新增保留物；正式 release 父窗 P90≤2000ms（fresh 冷准备分列）。
- 缺样本/伪造 0/越界即红；预算/取消是资源状态，不持久成语言诊断。

## 实例层叠加（PLAN-935，SQ-B）

- `compile_scalar_product` 的**实例 lane**：capabilities 携带
  `ac.source.instances.scalar/v1` 时，统一前门以 `scalar-instances` 裁剪
  解析（`FRONT_CAPS_VERSION=ac-source-front/2`），实例层经求解器真 unify
  发现需求并**脱糖**（模板移除/实例落位/调用点按 (owner,span) 重绑），
  事实路径跑在脱糖程序上；plain 模块经 lane 与 plain 面逐字节同产物。
- 产品结果 `ProductCompile` 增 `instances`（身份在键不在装配名）与
  `program`（事实路径真实输入——env 保留宿主用它，不做第二次盲 parse）。
- 实例宿主协议（prepare_set→attach_target→commit 重验一步切换、按完整
  键单飞、S935 页持久化与 A→B→A 内容等值再准入）与恢复语义见
  [source-scalar-instances.md](source-scalar-instances.md)。
- 模板 body-only 变化：实例键变、实例体重产；调用者 body 页 hit（推导
  0）——签名轴不动，不重算所有 caller。

## 有限模块消费者（PLAN-950）

`source_query::modules` 在原 producer/session/store 之上接收保留 namespace/
可见性/导入事实的模块图。正签名依赖沿原 SignatureCatalog；缺失导出在绑定门
拒绝，失败候选不成为可执行缓存。单函数 body 编辑复用原 BodyTypeSupply 与
FnCandidate，不重产未变函数；签名漂移仍具名归非快路径。

`source-modules-root/2` 引用 A01/A02/A03、S934 事实和 core 声明环境；恢复无
源码解析/solver，首编辑不整图 resolve/emit。模块事实的 `sq-module-page/1`
地址把所读版本与语义事实绑定，临时请求 revision 规范为0；旧 bare S934
持久地址/codec 不重解释。source-bound AV/Rust target receipts 通过同一根的
required 边和强 digest 保活/准入，旧 target 不可重绑新 source-set。
完整边界见[有限模块合同](../auto-syntax/finite-source-modules.md)。

候选事务保留独立的不可变查询缓存根，事实页共享；准备和receipt写入不会替换已发布函数的页。
单函数与批量路径在拒绝、丢弃、取消或发布失败后均保留current缓存，只有成功commit安装候选缓存。
真实求解计数和请求revision持续累计，不随候选回滚；失败A后首次编辑独立B仍只求解B。
批量签名拒绝沿模块源映射保留模块身份和原文byte span，与单函数入口一致。

## CT 挂起/恢复与冻结回灌（PLAN-936，SD-04）

- HashExpr 是事实面一等节点（kind `expr.hash`，结构身份含包裹；**对推理透明**
  ——hash 类型=inner 类型，页 codec 携带该 kind）。fields-only record 声明是
  meta 源形状：catalog/produce/restore/apply 按 fn 逐体定型时跳过 Type 项
  （core resolve 仍注册 rec_index 供 selector 验证）。
- 回灌=同一事实车道：CT 值结构替换 hash 位→字面量后，`bind_with_facts`/
  emit/verify 照常（查询层为类型权威，HIR 与普通车道同产物）。实例 lane 先
  真实 concretize（935），hash 内模板调用点按 hash-span 键重绑到具体实例。
- CT 挂起/恢复沿 934 会话身份：冻结 envelope 经统一 store 跨上下文复用
  （hit 零 AV、R 窗真实读计量），实例/闭包版本轴经执行键闭包传递。

## bare S934 页的幂等重发布（PLAN-999，SD-05；关闭 D-950-1）

`ManagedStoreSink::put` 在发布前按完整键预读现存页：facts 除 per-request
`revision` 外逐字段相等 ⇒ **幂等返回现存 artifact id**（不再二次 put）；真异
内容照常 put，保留 store 同键异内容硬 Conflict。`revision` 是会话/宿主持有的
活视图数据，非语义事实；存储页内的 revision 语义为"首次发布时的请求视图戳"，
读取方不得当当前授权或当前请求 revision。页 codec（`SQ934P` v1）字节不变、
bare 旧页按原地址可读不被重写、模块 `sq-module-page/1` 配方（read-versions、
revision=0）零变化；公开 `QueryHost<ManagedStoreSink>` 同源连续 prepare/commit
不再 Conflict，宿主 revision 仍单调；跨进程/新句柄按完整键重读成功。

## 恢复事实页的 logical 归属校验（PLAN-941，SD-12）

- restore_verify/restore_bind 与 seed 同样在消费前核当前 package/module/name 推导的
  logical；同形同名跨域（外域/同形 owner/codec 还原）页 typed 拒。合法页、位置漂移恢复、
  fresh 等值与 seed solver-disabled 暖命中保持；实际 AV 失败后旧负例族可继续。
  （F-941-09；AC-02/05/07/18）

## AAC 增量驱动层的策略所有权交接（PLAN-1052 已交，SD-02）

AAC 增量驱动/持久缓存/编译发布策略主体已由 [AAC 增量驱动规范](auto-ac/aac-incremental-driver.md)
冻结（PLAN-1052）：Auto 模块 `experimental/ace/aac/store/` 与 `aac/driver/` 拥有六轴 BUILD
身份键、页键、恢复准入分类与发布三态决策，以及正负 read set/邻域判定；conformance 见
`experimental/ace/tests/incremental/`。本文（SQ-A 934）的 Rust 事实页/查询会话仍是事实
生产者，其 owner 与合同不变；AAC 策略层在其上决策，不重写本文件任何现行规则。

<a id="plan-1477-query-service-boundary"></a>
## 中立查询服务边界、F/T 事实消费与跨进程重开（PLAN-1477，SD-02）

- **版本化中立接口（`crates/source-query/src/service.rs`，`auto.source-query-service/1` v1）**：在 `SourceQuerySession`、`compile_scalar_product`、`restore_verify`/`restore_bind` 与 `ManagedStoreSink` 之上新增纯数据 JSON 服务边界（`QueryServiceRequest`/`QueryServiceResponse`、`FrontendIdentityBinding`、`FrontendSourceFacts`、`OwnerFactRecord`、`ServiceDiagnosticItem`、`ServiceOutcomeKind`、`ServicePublishIntent`、`InvalidationReason`、`bound_query_key`），跨边界不暴露 Rust 私有 AST 布局且不新增向上或横向依赖。
- **F/T 事实真消费与复用失效合同**：服务校验 F/T 作者字节区间并将 F/T 直接调用目标与求解器 `sig_reads` 交叉核对，单换同型调用目标但喂旧 F/T 事实时以 `query.frontend-fact-mismatch` 拒绝；仅改被调函数体（如 `b` 返 `3 → 4`）保持调用方签名依赖命中且真实 AV 观测 `3 → 4`，改签名与补齐缺失名称（`NegativeFlipped`）精准触发重算与诊断更新，产物与独立冷建一致。
- **跨进程重开、两阶段提交与零执行权**：独立 OS 进程重开 `S934` 页与 BLAKE3 校验清单 `service-query-reopen.json` 时，同身份请求零求解命中（`solver_runs == 0`），热编辑仅重算受影响 owner，前端身份/能力/所有者变化或损坏清单具名拒绝。两阶段 `prepare_scalar_product`/`commit_prepared` 保障拒绝、诊断、取消与迟到（`StaleGeneration`）均保旧（`RetainLastGood`）且不污染常驻缓存，恢复后可读新值。服务始终保持 `grants_execution_permit == false`、`ct_executed == false`（拒绝 `ac.source.cte.*`），供 PLAN-1478 CT 调度与执行许可分层消费。

