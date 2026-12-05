# 文档式用例（AutoDown Document Cases）

> 状态：**delivered（PLAN-1066 B 收口，2026-11-17）**。76 个固定 case 组的活跃 include 全为文档式(183 个 include 文件 = document 183 / 旧围栏 0)；四族原生目录发现 1060 项/1171 判决角色，四族执行、VM cache、cookbook 选择与 inventory/trace 身份全部以文档为唯一作者源。1062 的冻结集合（75 组/176 份/1174 位置）保留为历史事实。此前批次（PLAN-1002 试点、PLAN-1057/1059 两批 44 例/88 检查）已并入该总量。
> 完整目标格式见 [docs/design/testing/autodown-document-cases.md](../../design/testing/autodown-document-cases.md)。
> 解码器即合同：`crates/auto-test-case/src/author.rs`（逐标题/属性拒绝集以它为准）。
> 收口口径（阶段门、expected-red 元 oracle、A↔B 映射与历史/外仓边界）见
> [document-migration-closure](document-migration-closure.md)。

## 入口与分派

- suite 仍用既有 `test-suite` 围栏显式选文件；**case 文件**按文件级分派：
  顶层（围栏外）出现 `## Case: <key>` 二级标题 → 文档式解码；出现
  `test-case` 围栏 → 旧合同路径。同一文件混用两种入口是定位错误。
- 文档式文件编译为既有 `CaseSpec`/`CheckSpec`（schema 记 `autolang.case/2`），
  走同一 resolve/execute/比较/报告链；lint、list、inspect、inventory、
  identity-inventory、run、module-case、stale 全部可用。
- 结构判定用 AutoDown 块树 + 原文围栏范围（`document.rs`）；标题行号按
  顺序+层级与树配对（树的标题文本会剥内联标记，故不做逐字对比；配不上
  的结构在文档式解码处定位拒绝，旧合同文件不受影响）。

## 已接通标题（首批）

| 三级标题 | 产物 |
|---|---|
| `Auto` | 源码（单文件一个 `auto` 围栏；`path`/`final-newline` pair；默认 `<key>.at`、入口 program；用例层 `entry-mode` 可覆盖为 script）。PLAN-1148 起可带 `import-module`（导入夹具，见下） |
| `VM result` | avm/run 成功 + `legacy-display` 结果文本（默认 check id `vm`） |
| `VM diagnostic` | avm/run 失败（`stage`+`code` 必填；parse/type/run） |
| `Rust` | a2r/emit；单直接 `rust` 围栏或 `#### <产物路径>` 多产物；期望内联 |
| `Probe <check-id>` | probe/run；已接通 recipe 见下；`recipe`/`entry`/`caps`/`exit`，console 另可 `channel` 或成对 `stage`+`code` |
| `Notes` | 自由说明（不参与执行） |

- 四级标题：`Rust` 下=产物相对路径（载荷选项 `final-newline`/`compare`；**PLAN-1066 T-05**：产物小节也接受有限断言 `exists: true` 与 `contains: [...]`，两者与全文围栏互斥、`final-newline/compare` 在有限模式下拒绝，未知键/空数组/空串/重复项/`exists: false` 全部定位拒绝；`Exists`（显式 exists）与 `Contains`（仅 contains）分型，不凭空补 exists 断言。多文件工程用 `### Auto` 直接围栏作 entry + `#### <虚拟路径>` 附加源，产物以有限断言判据）；
  console Probe 下=`stdout`/`stderr`（各一个 `text` 围栏，空围栏=零字节）。
- 已接通探针 recipe：`ac-av/core-run-v1`、`ac-av/console-run-v1`、`ac-av/scheduler-source-run-v1`（PLAN-1066 T-04 起为文档式：`entry: d_main`、成功例 `exit` + 双流，负例 `stage`+`code`，S11 保 `message-contains`）、
  `ac/mir-native-scalar-v1`（默认各一步 run）。console 要求 `entry=d_main` 与
  stdout/stderr 双流显式断言（失败例亦不得省略）；成功例可带 `exit` 与可选
  `channel`（`value`/`unit`），失败例以成对 `stage`+`code` 表达
  （parse/resolve/typecheck/verify/run），且不得同时声明 `exit` 或 `channel`。
  `channel: unit` 不得带 `exit`；`caps` 显式空列表原样保留，加载器不补授权。
  其余 recipe 在文档式中定位拒绝。
- **PLAN-1078 双流省略补零（user ruling）**：要求双流字节断言的 console 族
  recipe（`ac-av/console-run-v1`、`ac-av/scheduler-source-run-v1`、
  `ac-av/language-source-run-v1`）加载时把**省略的** stdout 或 stderr 独立补成
  预期零字节（`compare: bytes` + 空文本），再交现有校验；显式填写的流按原
  预期比较，成功例与诊断例均适用，其他检查族保留原省略语义。作者文件因此
  可以省略空流段落；省略的流一旦实际输出一个字节（含换行）仍判失败。
- 属性紧跟所属标题（`key: value`，Atom 值语法），遇空行/下一标题/围栏即止；
  正文段落后出现的属性行、未知键、重复键、未知/未接通标题均带行号拒绝。
- **导入夹具 `import-module`（PLAN-1148，SD-01）**：`### Auto` 下的可选属性，值为一个
  **fixture 根相对虚拟路径**（语言语料的 fixture 根即 `test/cases`），指向用例运行时要从工程之外
  导入的一个外部模块文件（Python 模块等）。合同字段为 `source.import_module`，解码处按与
  `file:` 载荷相同的路径域校验（拒 `..`、绝对路径、盘符、反斜杠），其扩展名属于外部模块而不受
  源码 `syntax` 约束。
  - **读取与诊断**：`resolve_case` 用与 sidecar 相同的有界读取（`max_sidecar_bytes`，含各级祖先
    reparse point 拒绝）读入并哈希；缺件、越界、超限都以 `path: "import_module"` 的具名准备错误
    报出，不静默降级为"导入失败"。夹具路径不得与工程文件虚拟路径重名（`collides with a project
    file path`）。夹具字节**不**写进工程，只物化到本次运行的产物目录。
  - **输入身份**：夹具的 `(虚拟路径, sha256)` 追加进 `source_sha256`（仅声明时追加，未声明用例
    的身份逐字节不变）；作者源自身的 `files[..].sha256` 保持独立。夹具内容或映射一变，相关运行
    收据即失效（STALE）。可追溯性：inventory 的 `input_paths` 列出夹具路径，AV 运行的
    `probe-receipt.json` 带 `import_module { path, sha256 }`，运行报告的 `identity.source` 含其哈希。
  - **作用域**：夹具只属于声明它的那个用例。运行器把**准入时读到的字节**写入本次运行产物目录的
    `import-fixture/<模块文件名>`（与 `file:` 载荷一样传字节而非路径，运行导入的就是被哈希的那份），
    把该目录随 `ac-av/language-source-run-v1` 请求的 `import_module { path, dir }` 交给本次 worker；
    worker 在**该次运行自己的 provider 会话**上把它插到解释器模块搜索路径的最前（运行前插入、运行后
    弹出，成败皆弹出；准备或释放失败都是具名错误，用例不运行或结果不被采信）。provider 闭包随每次
    链加载与释放，所以跨请求、跨链的预置无效，这正是作用域的保证。未声明的相邻检查得不到导入
    能力，搜索路径上已有的同名模块不能替代声明文件。
  - **适用面**：只有 AV 语言源探针（`ac-av/language-source-run-v1` + `foreign`）消费该声明；在 AV
    运行器里，声明了夹具而探针未绑定外部 provider 是具名错误。其它适配器（avm/a2r/a2py/gen1）**不
    消费**该声明——它们既不安装夹具也不报错，但夹具仍在 `resolve_case` 被读取、哈希并进入该用例
    的源码身份。因此带其它适配器检查的用例不要依赖 `import-module` 提供导入能力。
- 元数据：文件层 `tags`/`links`；用例层 `id`/`tags`/`links`/`module-name`/`entry-mode`
  （两级按序合并去重；`module-name` 只传 a2r；`entry-mode` 取 program/script，默认
  program 且不跨 case 继承）。默认 case id =
  suite 相对路径（去 `.case.ad`）+ `#<key>`；默认 check id：vm/rust；
  Probe 的 id 即节名。
- 文本载荷：LF 逻辑行（CRLF 规整），默认保留末尾换行；`final-newline: false`
  只删紧邻闭栏的一个换行；`compare: bytes|lf`。

## 内联期望与身份

- 期望产物（如 Rust 金样）以 `ArtifactPayload::Inline { bytes, open_line,
  close_line }` 随文档一次读入：执行/比较链不再打开 sidecar 文件；报告、
  inventory 与 proposal 以文档行号定位（`inline@<line>`）。
- oracle 内容哈希覆盖内联字节（改一个字节即 oracle 轴漂移→旧报告 STALE）；
  旧 sidecar 引用的哈希公式不变（console-863 / immutable-avm-920 旧 suite
  四身份轴与改动前逐字节一致；ace-m1-base 仅携带 file 产物的 24 个 check 行
  contract/check 表示轴随结构体表示变化漂移，source/oracle 内容轴不变）。
- 对照投影：`auto-case migration-inventory --suite <path>` 只读导出 schema
  `autolang.case-migration/1`，分 `semantic`（case/check/options/expect 的规范化值，
  可选值以 null 表达缺席，空串/空列表与缺席分别比较）与 `origin`（suite/fixture 根、
  case_file 与原文行号、payload 来源与来源摘要、input_paths）两部分。迁移对照工具
  `scripts/test-governance/document_case_migration.py`（pair/verify/controls）以它做
  新旧等价、actual 记录与具名负控；既有 `inventory`/`identity-inventory` schema 不变。
- 迁移对照记录：`pair` 每侧产出 `autolang.case-migration-record/1`（冻结提交、源码树
  状态、工具 sha/配置、原 suite/文档摘要、规范化投影、精确命令与返回码、report 路径/
  hash，以及每个 `(case, check)` 的唯一 run 目录与 actual 文件清单（路径/长度/hash））。
  `verify` 以"独立固定预期 + 规范化声明 + 真实 actual"三方核对；缺文件、来源不匹配、
  坏 hash、重复/missing 行与换回执均拒绝（成功 0 / 语义差异 1 / 缺证与格式错 2）。
- 试点语料：`crates/auto-lang/test/cases/ace-m2/document-pilot-1002/`
  （4 例 7 检查，B01/O03/B18/NB18 与旧 suite 同 ID 对照）；固定组
  `case-ace-document-pilot-1002`（`runner = "case"`、`domain = "ace"`、
  `all = false`）。
- 零检查用例在加载期 fail-close（定位到 `## Case:` 行），不产出可运行的
  空报告——比"六行清单点名缺行"更早拒绝（复审 F1 建议记录）。

## 活跃语料与固定组（PLAN-1057 首批 + PLAN-1059 第二批）

四份文档在 `crates/auto-lang/test/cases/ace-m2/documents/`，各自 suite 与固定组同根于
`crates/auto-lang/test/cases/`；固定组名沿用调用方历史名，`suite` 字段指向活跃文档：

| 文档 | 例/检查 | 活跃 suite | 固定组 |
|---|---:|---|---|
| `scalar.case.ad`（标量四路径：ac-native/av/autovm/a2r-snapshot） | 10/40 | `ace-document-base.suite.ad`（与 composite 文档合计 24 例 68 检查 + 4 份旧 M1 文件 29 检查 = 36 例 97 检查；`fixture_root: "ace-m1"`） | `case-ace-m1-base` |
| `composite.case.ad`（K/R/T/V 复合值例：每例 `### Auto` + `### VM result`(check-id `autovm`) + `### Rust`(check-id `a2r-snapshot`)；显式 `id`/`module-name`/`path: "main.at"`，VM 数字文本 `final-newline: false`) | 14/28 | 同上共用 `ace-document-base.suite.ad` | 同上共用 `case-ace-m1-base` |
| `console.case.ad`（console 成功/unit/value 与 parse/resolve/run 失败） | 15/15 | `ace-document-console.suite.ad` | `case-ace-m1-console-863` |
| `immutable-assignment.case.ad`（B18 三负例 + NB18/NB18S 合法邻例） | 5/5 | `ace-document-immutable.suite.ad` | `case-ace-m1-immutable-avm-920` |

- 被取代的 `ace-m1/b-scalar.case.ad`、`ace-m1/console-863/console-863.case.ad`、
  `ace-m1/immutable-avm-920.case.ad`、`ace-m1/legacy-composite.case.ad`（含其
  14 份 src 与 14 份 oracle）及其 suite 保留为**冻结历史**：仍是 M1 验收、
  来源摘要、`ace-m1-expanded` 义务表与旧回放（`document_case_migration.py pair`
  的 old 侧）的输入，日常入口不再经过它们。改写语料时新文档是唯一作者源；
  旧 suite 的被动运行结果不构成对新语料的覆盖。
- PLAN-1059 对照器家族：`document_case_migration.py` 的 `--family composite` 以
  BASE 97 全集做新旧投影/实跑对照（28 迁移对 + 40 首批文档对 + 29 旧格式对），
  `controls --family composite` 提供 15 个具名负控（NC-01～15）；离线 `verify`
  对 VM 文本重读文件、对 Rust 产物重算摘要后才判据（缓存自洽不能替代 actual）。
- 宿主侧接线：`experimental/ace` 的 `ace_m1_base_suite_green`、
  `ace_m1_base_negative_oracle_fails`、`ace_m1_golden_drift_is_red` 与
  `console.rs::corpus()` 已指向文档式 suite，负控变异落在内联载荷上。

## 未验证面（下一批选例依据）

- 多文件 Auto（`####` 源码节）、`VM`/`VM stderr`/`VM exit` 合并单次运行、
  C/Python 产物、诊断完整消息断言（本批 message 断言为 null）、多步 recipe、
  非试点 recipe 接线、集合资源与多步会话扩面、具名 fixture 引用
  （非 UTF-8/CRLF 逐字节资产）。
- 已知既有缺口（非本格式引入）：`auto-case stale` 对 `ac/mir-native-scalar-v1`
  行的 worker 家族解析落入 sema 桶（recipe 轴噪声），修复属 stale 家族表
  owner（1024 线）。

## A2PY 夹具消费（PLAN-1169，SD-02）

`import-module` 夹具由 A2PY 车道同样消费：TestCase 适配器把 `resolve_case` 已读入、已哈希并做过
转义检查的**同一份字节**落到本检查自己的工件目录，随 `ac-a2py/hir-stdlib-run-v1` 的 `run-py` 请求
以 `import_module { path, dir, sha256 }` 交给 a2x worker；worker 重新读取、重算哈希后只把这一个文件
复制到生成的入口旁，隔离子进程以 `-I -B` 导入。缺件、哈希不符、目录内出现第二个文件、不是纯 `.py`
模块名或目的地已被占用，都是 `a2py.import-fixture` 的具名拒绝（工具阶段，不是语言判定）。夹具只在
python-script profile 上服务，其余 profile 声明夹具是合同违反。语料中声明夹具的 17 个 Case 在
`case-a2py-language-parity` 下全部实跑通过。
