# AAC Gen1 语言对等（PLAN-1053 SD-01 预备稿，PLAN-1141 修订）

> 状态：work 阶段预备 delta（按 PLAN-1053 §5 SD-01：work 准备、review 核
> 实际 revision、merge 再沉淀为 canonical）。本稿描述的是**已实测交付**
> 的行为与合同，不是规划。

## 1. 主体与工具身份

- **Gen1 整机编译器** = `experimental/ace/aac/**` 全部 60 个 Auto 模块的
  单一产物，经绑定 Gen0 工具链（sys 装配 → 编译 → 后端）产出两种真实
  原生可执行入口（Windows x64）：
  - `aac1053-gen1.exe`（AC(mn) 车道整机产物；boot 入口触达每一子系统）；
  - `aac1053-compile.exe`（整机编译命令；PLAN-1047 交付的语义管线驱动
    复用为入口，A2R+rustc 车道；env 合同 `AAC1047_INPUT/HIR/AAC1055_ABC`）。
- **工具身份合同**：`prepare-gen1` 产出准备目录，三份 manifest 钉扎
  （driver/compile/tools：全源 fingerprint、exe blake3、runtime 摘要、
  工具摘要、rustc 身份）；stale/篡改/替换一律具名拒绝。被 spawn 的
  corpus worker（gen1-worker）以 prep 钉扎副本为准，父侧核摘要。

## 2. 机器后端服务边界

编译产物的机器后端走 PLAN-1051 的 `ace-aac-bridge` 服务（独立进程，
AQ01/AR01 帧）；请求模式只携带 MIR ABC 与身份钉，**无源码字段**
（serde deny_unknown_fields）。Gen1 机器产物的 PE 导入面只允许 OS 系统
DLL（实测 KERNEL32+BCRYPT）；collections runtime 为静态摘要钉扎对象
链接；任何 Rust 前端/编译器服务库不得成为其动态依赖。

## 3. 语料接管合同（PLAN-1141 修订）

- **视图与选择**。固定组 `case-aac-gen1-language-parity`（target
  `gen1`）执行语料中声明的 `ac-aac-gen1/native-run-v1` 检查。CL 矩阵重放
  入口 `gen1_cl_matrix_replay`（`crates/auto-lang-core/src/test_cases/
  ac_gen1.rs`，`#[ignore]` 手工档，绝对路径 `AAC1054_CL_SUITE` /
  `AAC1054_CL_OUT` + `AAC1053_GEN1_DIR`）以同一套件的 AV 语言源检查
  （`ac-av/language-source-run-v1`、`ac-av/core-run-v1`）为独立预期，逐行
  交给 Gen1 链判定；AV 只作独立对照，Gen1 行只从所声明的 AAC 路径产生。
  `Auto` 与 `AutoScript`（`.as`，`ac-av/language-source-run-v1` 已准入的
  同一方言）都按原字节送编译器，不由适配器预拒。
- **观测契约**。父端只判真实观测，worker 不臆造值。**已交付且可判定**的
  面：进程退出码、stdout/stderr 字节、编译器诊断（阶段/码/消息）与入口
  通道；入口通道来自解码 ABC 的入口签名，`unit` 无载荷、`value` 的载荷即
  真实 PE 退出码。`result` 文本、`artifacts`（逻辑路径 → 字节）、`trace`
  （事件序列）、`nodes`（视图文本）的**契约判定已接线**，但原生程序车道
  当前没有这些生产者：worker 返回 `observable: false` 并给出生产边界，父端
  记具名缺口，绝不把未生产的观测当作 PASS（见 §4）。诊断 PASS 只在适配器
  能比较完整声明身份（阶段 + 码 + 可选消息）时成立；尚未纳入阶段映射的
  诊断族（如部分 `source.*`/`instance.*`/`aac.pending-work/1`）即使码文本
  相同也只记具名缺口，阶段映射的扩展归生产侧 owner，不得以同码推断 PASS。
  请求与响应一一对应：除入口通道（每个运行行总是观测，用于区分 unit 与
  int 0 并绑定退出码）外，父端只请求 oracle 声明的面；未请求的面出现即拒绝
  （替换/陈旧 worker 控制）。
- **Unit 通道**（PLAN-862）。unit 无 i32 载荷，仅通道名可与 int 0 区分；
  本车道的消费者映射是 PE 退出 0，adapter 同时核通道名与退出码，任一不符
  即红。带非空 stdout 的 unit 行照常比较两个流。
- **AV 专属选项**。`foreign`（prepared provider 绑定）、
  `error-kind`/`error-span`（PLAN-1094 语言错误分类/源跨度）、`session`、
  `product-from` 与 `entry-unit` profile 在本车道没有等价观测；这些行不
  得因其余面通过而 PASS，记为具名缺口（owner 见 §4）。编译器若在这些面
  之前已具名拒绝，则以更早的拒绝为缺口。
- **逐行结果与收据**。行结果取自闭集 `PASS` / `FAIL` / `named_gap` /
  `declared_skip` / `no_paired_av_check`。`named_gap` 携带 gap family/code
  与 owner；`FAIL` 携带与 oracle 的具体矛盾；`adapter_error` 只表示不可信
  的基础设施失败，合格重放必须为 0。收据 `aac-cl-receipt/1` 冻结：schema、
  代际、套件路径与 SHA-256、三份准备清单摘要、`rows_total`、required
  `denominator`（总数减语料自带适用性排除）、状态计数、以及逐行记录
  （case/check、独立预期 `expect`、源/预期摘要、阶段、码、通道、工具与
  产物身份、detail）。身份字段按算法命名（`*_blake3`），消费方不得按
  SHA-256 比对；`evidence.executable_blake3` 是单次重链的工件身份，跨跑
  不稳定，PE 确定性必须按 `normalize_pe_for_determinism` 判定。校验
  fail-closed：少报分母、重复 `(case, check)`、闭集外状态、无源/预期身份
  或无真实观测的 PASS、run 阶段 PASS 缺入口通道或原生产物身份、无 owner
  的缺口一律拒绝。该收据是 PLAN-1143 三代认证的逐行输入。

## 4. 已知缺口（named pending，owner 见 PLAN-1053 §10 / PLAN-1141 §9）

PLAN-1141 已把适配器侧的接入缺口（`av_channel`、`result`、`artifacts`、
`trace`、`nodes`、AutoScript 入口、AV 专属选项）转为逐行具名结果；当前
矩阵里不再有 `unsupported_entry` / `unsupported_av_options` /
无归属 `adapter_error`。仍开放的是生产侧能力，owner 为 PLAN-1142（1068
保留其已认领的 M2 三端与 provider 范围）：

- `aac.pending-work/1` 四族：模板形参（1）、编译期（2）、效果
  `try/catch/await/yield/task`（3）、FFI `use rs/c/py`（4）；
- 前端绑定/定型缺口：控制台 `print` 等内建未绑定（`bind.unresolved`）、
  AutoScript 方言（`bind.duplicate`/`instance.*`）、`type.*`/`hir.unsupported`
  /`mir.*` 覆盖面；
- 观测面边界：文本/对象程序结果通道、corpus 声明的 artifacts、mark trace
  与 AGE node 域在 AAC profile 下尚无生产者；
- FFI provider 与语言错误分类/跨度观测（PLAN-1142 T-09；provider 侧沿用
  1068 既有范围）。

## 5. 多前端同源对照与未适用项判定（M4 / PLAN-1422 SD-01，仅 `aace-dev` 研发线）

> 状态：PLAN-1422 在 `aace-dev` 研发线交付的 M4 语料基线与比较器合同，
> 不改变 `master` 产品线、M3/M3.5 冻结候选或 §1–§4 的 Gen1 三代认证规则。

- **唯一检查键**：`m4-aace-corpus-manifest/1` 按
  `(case_id, check_id, source_file, sibling_files, syntax, source_sha256, oracle_sha256)`
  建立唯一键，直接由 `auto_test_case::discovery::load_suite` 读取
  `crates/auto-lang/test/cases/language.suite.ad`（公共预期只读）。
  任何重复 `(case_id, check_id)` 在清单构建阶段 fail-closed 拒绝。
- **状态分桶与外部范围隔离**：每条检查落入闭集状态
  `unpaired` / `declared_skip` / `not_selected` / `unexecuted` /
  `prior_failure` / `approved_diff` / `scope_excluded` / `verified`。
  `AC-SCOPE-PYTHON` 的 67 项按 `crates/auto-test-cases/src/ac_gen1.rs`
  单列为 `scope_excluded`（外部 Python FFI 服务范围，归 PLAN-1164），
  不因缩进语法通过而计入通过，也不混入待修复缺陷。
  与 PLAN-1375 的基线对账须同时记录 `47` 文件、`821` Case、`3104` 检查及
  `69` 个无 `ac-av/language-source-run-v1` / `core-run-v1` 配对 AV 检查的 Case。
- **多前端执行身份与未验声明**：比较入口
  `tests/aac-syntax/tests/m4/corpus.rs`（固定组 `ace-aac-frontend`）
  显式区分三种执行者：`rust-reference`、`handwritten-auto-av` 与
  `generated-auto-av`，每条观测绑定 `entrypoint`、`build_version`、
  `platform`、`profile`、`grammar_sha256` 与 `status`。
  生成版未接入前恒报 `status: "unverified"`（不得构造通过结果），
  `is_full_m4_pass()` 恒为 `false`。
- **fail-closed 差分判据**：比较器 `compare_frontends` 对下列副本变异必须
  使总判定失败并定位确切键：
  1. 缺失条目（删除一条）→ `MissingKey`；
  2. 重复条目（复制一条）→ `DuplicateKey`；
  3. 诊断字节范围偏移（改动一个 span）→ `SpanMismatch`；
  4. 执行者身份互换 → `ExecutorSwap`；
  5. 要求生成版时其仍为未验 → `GeneratedUnverified`。
- **代表性配对矩阵**：显式登记普通函数、别名、借用、插值、AGE、配置与增量
  七类配对，缺乏语料或生成接线的类别（如 `config` 尚无
  `language.suite.ad` 用例）按具名缺失和负责人单列，供 PLAN-1423～1426 与
  Parser-021 消费。

### 5.1 同版逐阶段实际观测（M4 / PLAN-1432 SD-01，仅 `aace-dev` 研发线）

> 状态：PLAN-1432 在 `aace-dev` 研发线交付的消费侧重放合同。§5 的静态语料
> 配对与比较入口不变；本节把“登记了什么”推进到“同一次运行里实际走到了哪一步”。
> `master` 产品线、M3/M3.5 冻结候选与 §1–§4 的 Gen1 三代认证规则不受影响。

- **逐类实际观测**：`tests/aac-syntax/tests/m4/consumer_replay.rs`
  （固定组 `ace-aac-frontend`）为七类各留一行重放表 `FROZEN_REPLAY`，行内给出
  清单冻结的样本、本案实际重放的对象、负例、真实入口、两端执行者、必验最深阶段
  与实测结果。每行只调用样本拥有者模块的既有入口，不另建执行路径；某一步没走到
  就连同负责人列入 `unexecuted`，不得由其他步骤的结果代替。
- **身份与内容分开判**：比较器先核执行者身份，再核内容。`ExpectedIdentity::exact`
  逐字段核对 `entrypoint`、`build_version`、`platform`、`status`。两种身份不符的
  处理不同：执行者互换报 `ExecutorSwap` 并就此停止，不再比较树与诊断；其余身份
  字段不符报 `IdentityMismatch`，先于内容核记，随后仍继续比较并与之并列报告。
  清单里的 `verified`
  只能由干净比较报告经 `promote_verified_rows` 晋级，构建阶段不得预设。
- **格式差异与树差异分开判**：两端转储先把无符号节点哨兵还原为有符号再比行数。
  哨兵写法不同（`n4294967294` 对 `n-1`，即 `u32::MAX - k -> -k`）只是格式；
  归一后仍不同的行数才是两端产出了不同的树，该行数写入重放表。
- **独立 Config 用例**：`language.suite.ad` 没有 `config-document` 用例。配置类
  使用 PLAN-1429 由 `auto-parser` 生成的独立样本包
  `tests/aac-syntax/fixtures/aace-domain-rows/{conf-a,conf-b}`，不计入公共分母，
  也不伪造 Case ID；样本生成器与八配置重锁来源在生成器源码上须零差异，否则先重锁。
- **宿主来源分类**：同一条行为可能由不同来源产生，记录时必须写明是哪一种：
  Rust 参考、手写 Auto、生成 Auto、现有宿主入口、已接入 AACE 的宿主入口。
  现有宿主入口跑通只证明该条参考路径，不证明宿主已接入 AACE。
- **实测基线（`aace-dev`，Spark Linux ARM64）**：普通函数两端一致且执行值为
  用例自带的 `14`；别名、借用、插值与 AGE `1095` 在 `scalar` 档两端均解析出错并
  恢复成不同的树；按仓内约定 `u32::MAX - k -> -k` 归一已知哨兵后 CST 行差为 0
  （PLAN-1432 曾以双补码归一记录 alias 35、borrow 19、interpolation 241、age 14
  行差异，为错误映射产生的伪差异，PLAN-1452 更正）；Rust 受检车道对别名停在
  `resolve`，对借用与 AGE 停在 `bind`，插值到 `typecheck`；配置类结构回读通过；
  增量样本错误步与修复步串联后与干净解析一致，但两步的复用声明数均为 0。这些
  是待上游对齐的具名差异，不是通过项。

#### 5.1.1 按实际配置与执行身份的生成前端晋级（M4 / PLAN-1452 SD-01）

> 状态：PLAN-1452 在 `aace-dev` 研发线把生成版占位替换为真实调用证据。生成包
> 采用 `auto-parser@c72274ca65aeb6cad5f6ffbe3a600597f8321b4b`；原 `scalar` 失败
> 基线保留为独立列，各领域另在适用配置复算，不把占位结果当适用行结果。

- **固定列**：`FROZEN_REPLAY` 每行固定 `sample`、`replayed`、`negative`、`config`
  （适用配置）、`baseline_config`（原 `scalar` 基线）、`generator` 版本、
  `actual_runner`、三类执行者（Rust 参考、手写 Auto、生成 Auto）、`deepest` 最深
  阶段、`observed`（原基线）与 `applicable`（适用配置实测）。`none:` 必须携带
  精确的具名原因，篡改 `replayed` 由 `replayed_mismatches` 具名。
- **真实生成前端调用**：`tests/aac-syntax/tests/m4/consumer_replay_generated.rs`
  经预制备原生驱动调用 `tests/aac-syntax/aace_generated_frontend.at::frontend_observe_semantic_source`
  取得身份、严格/容错结果、原始捕获、CST、诊断顺序、字节跨度和十列 AST；预制备
  包绑定闭合源码摘要、生成器版本、GrammarId/锁与二进制摘要，缺失或陈旧时具名
  拒绝，不在测试内编译。适用配置：普通函数 `scalar`，别名/借用/插值 `auto`，
  `1095` `age-h0`（Counter 补充 `age-component`），配置 `config-document`（独立
  `conf-a/conf-b`），增量 `scalar`。原 `scalar` 树差异按正确哨兵归一后为 0 行
  （1432 的 35/19/241/14 为错误双补码归一的伪差异，本案更正并重测）；scalar
  检查车道停在 `resolve`/`bind`/`typecheck` 的差异仍单列。
- **语义与执行者如实记录**：别名/借用/AGE 的名称、类型、受检 HIR/MIR/ABC 由已
  制备的 `AAC1053_GEN1_DIR` 编译入口执行（该入口在本树注册手写 `aac`
  `semantic_frontend`，测试同时核对其源码身份）；普通函数另经生成前端闭合
  驱动追到真实共享 binding/typecheck/core HIR/base MIR/ABC，`14` 与改常量后的
  `17` 由 ABC 实际执行得到；插值与 AGE Counter 的真实事件即 1430 入口。记录
  `actual_runner` 和 `applicable.pipeline_runner`，不由历史函数名推断后端。
- **哨兵、原始差异与负控**：仅已知无符号节点哨兵可按 `u32::MAX - k -> -k`
  （k=1..4）还原为 Auto 表示，独立 `4294967295 -> -1` 用于字段位；未知 10 位
  `n4...` 哨兵保留原文并由 `normalize_replay_sentinels` 报出，继续计为内容差异，
  不改语法树内容。插值在 `auto` 档保留 Rust 原始语法树与生成/手写
  归一化树的 903 行差异，以及手写对生成单行虚拟跨度差异；分隔符错例固定为
  `source.fstr-syntax` `37..38` 无捕获、无 ABC。V-04 覆盖删行、替换样本、执行者
  互换、旧包、错阶段、错误值、偏移一字节、未知哨兵、假成功、`none:` 与篡改
  `replayed`；生成版未验或结果不完整时 `promote_verified_rows` 拒绝晋级，只有
  `is_full_m4_pass()` 且键列入 `CompareReport::verified_keys` 的完整匹配才晋级。
- **具名未运行/差异**：手写 Auto 没有 `age-h0` 配置表（其 `aac` 表为
  `aac+auto-file-mode`）；别名/借用的生成版完整语义管线未在本树验证，Gen1 编译
  入口仍为手写 `aac` 前端，交 PLAN-1454；增量连续复用与重开归 PLAN-1453，本案
  只记单次错误步/修复步冷解析对等及复用 `0/0`；Windows/Aunix 归 M8.5。
