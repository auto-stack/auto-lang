# 按语言特性组织的共享 AutoDown 语料（feature-organized corpus）

> Status: **delivered（PLAN-1078 AVP-00 / PLAN-1079 AVP-01，2026-11-19）**。公共语言测试按语言特性
> 集中组织：同一份 Auto 源码供 AV/AC/A2R 等后端各自追加目标检查，避免重复维护。
> 设计合同见 [docs/design/testing/ace-feature-organized-autodown-corpus.md](../../design/testing/ace-feature-organized-autodown-corpus.md)；
> 本文件记录**实际交付**的作者/选择/迁移/忽略机制与支持事实。

## 1. 作者与选择（交付）

- 唯一活跃作者根：`crates/auto-lang/test/cases/language/`（按语言行为命名，
  不以 AV/AC/A2R、M1/M2 或计划号划分）。公共总选择 `language.suite.ad`。
- 每个公共 Case 一份 `### Auto` 源码（或多文件工程闭包）；各后端在 Case 内
  声明检查。suite/固定组只引用、选择，不复制 Case 形成后端视图。
- 固定组 `case-av-language-parity` 使用 `--target av` 选择已注册 AV recipe 的 run 检查。
  AV 视图按所选检查判定退出状态，报告记录目标，SKIP 和 NOT_RUN 各自保留。

## 2. 检查级 `#ignore`（交付）

- 裸 `#ignore` 紧跟检查小节标题、位于属性之前 → 该检查映射 `CheckSpec.skip`
  （reason=`AV阶段暂缓非AV检查`、issue=`AV-ONLY-1078-1096`、owner=PLAN-1078）。
- 只影响该检查；不能标整 Case 或共享 Auto 源；AV required 检查不得被关闭。
- 忽略的检查不启动其绑定/编译/链接/执行/外部工具准备（FC-08：prepare/
  dispatch=0），不阻 AV 门；后端任务逐项移除本阶段 `#ignore`，保原
  oracle/平台条件/历史 ignore，按同一源真实运行。
- `#ignore` 不放松公共文档结构/schema 准入；未注册的未来 recipe 保
  Notes/义务表 pending。

## 2.1 命名缺口跳过（PLAN-1144 交付）

后端行在**真实测过的缺口**上保行、保 oracle、带唯一 owner，而不是裸 `#ignore` 或删行：

- 形式：检查小节标题下第一行仍是 `#ignore`（触发检查级 skip），紧随其后可写
  `skip-issue` / `skip-reason` / `skip-owner` 三个属性；三者覆盖默认的 AV 阶段
  SkipSpec（`AV-ONLY-1078-1096`）。无 `#ignore` 时写这三个属性是定位错误。
- 语义：检查仍声明原 recipe/entry/exit 或 stage/code 预期；inventory 状态为 SKIP，
  不执行、不阻门；`skip-issue` 是缺口编号，`skip-owner` 是关闭责任人。
- 直接 AC 视图（`--target ac`，fixed group `case-ac-language-parity`）把 623 个
  共享 Case 逐项标记直接 AC 适用范围：625 行（623 `ac-direct` + 2 旧 `ac-native`）中
  21 行实测通过（15 行真实 PE 运行 + 6 行协议规定的诊断拒绝），604 行具名（`D-1144-C1` 前端 parse/surface 覆盖 443、
  `D-1144-C2` 语义分歧 36、`D-1144-C3` 脚本尾返回 8、`D-1144-C4` 运行期观测分歧 5、
  `D-1144-F1` 外部 provider 绑定 72、`D-1144-F3` 节点 CPU oracle 1、`D-1144-N1`
  auto-script 不适用 21、`D-1144-N3` 文本/对象返回值无进程出口 18）。缺口行（`C*`/`F*`）
  照旧声明该车道自己的 oracle（exit 或 stage+code），owner `PLAN-1068`；不适用行
  （`N*`）记明「无本车道可观测出口」，owner `PLAN-1144`。
- AV 视图不受影响：623 个已启用 AV 检查保持原判据与全绿身份；AC 行按同一源追加。

## 3. 迁移映射（交付）

- `language/migration/legacy-map.tsv`：旧义务（repo 路径/Case ID/check ID/动作/
  源指纹/旧 oracle/条件）→ canonical Case/check + 原因 + owner + 状态
  （mapped / research-hold / no-such-shape / parser-only-hold）。数据映射，
  不作新注册器；旧 ID 不丢，合并不减义务。

## 4. 支持/边界

- AV-ONLY 阶段（1078–1096）：非 AV 检查加 `#ignore` 或保持未选；共享文档/源码、
  AV 必需公共编译与语义验证仍正确。非 AV required 关闭是对应后端/1068/985
  的最终门，AV 阶段的忽略不当通过。
- 平台：Windows 执行；Linux/WSL 腿归专用 Linux 环境。

## 5. AVP-01（PLAN-1079）增量

- 新增唯一作者文件：`language/03_numbers/literals-conversions.case.ad`（3 个 Case：
  wide-exact / mixed-width-explicit / overflow-is-not-wrap）、
  `language/04_text/interpolation-unicode.case.ad`（2 个 Case：text-nul-and-format /
  text-literal-escapes）。`language.suite.ad` 只追加两条 canonical 引用。
- 固定组 `case-av-language-parity` 复跑 8/8（1078 三例 + 本包五例），单例
  0.45–0.54s，均在 10s 预算内；非 AV 行继续 `#ignore`/NOT_RUN，不充 PASS。
- `legacy-map.tsv` 追加 68 行（PLAN-1079 主承接的旧 VM 文档）：保留原 case ID、
  check ID、声明 oracle 与 Auto 源 SHA16；分类 mapped 22 / research-hold 34 /
  no-such-shape 12。hold 行在 reason 里写明形态、owner 与关闭条件，不缩分母。
- 门禁控制（真实执行）：oracle 变异（成功例 `exit: 41`）→ FAIL
  `exit[exit] mismatch: expected "41", actual "Some(42)"`；全部 AV 检查 `#ignore`
  的视图 → 组级 `NOT_APPLICABLE` 且单独运行 exit=1（零选中不绿）。


## PLAN-1080 增量（2026-11-19，calls 家族）

`language/05_calls/binding-pipeline.case.ad` 为 calls 家族唯一活跃作者
（22 例：§6 正/负例 + 10 份旧 VM 迁移 + PIPE-NEIGHBOR/CALL-SOURCE-ORDER
补充 ID）；`language.suite.ad` 增 canonical 引用。迁移判等以整份旧
`.case.ad` 文件字节 SHA256 前 16 hex 对账（10/10 零漂移）；保留词冲突的
`double`→`twice` 改名是唯一具名审计规范化（语义/oracle 不变）。旧
`test/vm` 文件零改动（具名冻结历史）；legacy-map 本包行 owner=PLAN-1080。
故意红元控制（oracle 三处变异各红、复原绿）实证语料判决器真实。

## PLAN-1081 增量（2026-11-20，functions 家族）

canonical 作者 `crates/auto-lang/test/cases/language/06_functions/references-closures.case.ad`（12 case：§6 合同 4 例 + 9 份旧文档迁移），`language.suite.ad` 追加 include。legacy-map.tsv 本包 9 行：mapped×7（27_function_reference 三例 `double`→`twice` 保留词规范化；007 untyped lambda 参数加 `int` 注解；d01b error-presence 精确化为 `bind/source.nested-fn-no-capture`），research-hold×2（010/013 `List.map` 算法归 stdlib/HOF owner——闭包+捕获语言面由 canonical `closure-hof-capture` 承接，oracle 3 不变）。`test/vm` 零改动（具名冻结历史）；AV-ONLY 阶段非 AV 检查 `#ignore`/NOT_RUN 不充 PASS。

## PLAN-1082 增量（2026-11-20，collections 家族）

canonical 作者 `crates/auto-lang/test/cases/language/07_collections/list-places.case.ad`（25 case：§6 合同 4 例 + PLACE-SIDE-EFFECT/BOUNDS 五面 + 迁移 12 例 + 具名反例 3 例），`language.suite.ad` 追加 include。legacy-map.tsv 本包 62 行（33 mapped 带审计规范化 / 29 research-hold 具名 owner：AVP-06×8、AVP-05×1、AVP-08×1、stdlib 容器×19）；跨批关闭 statement-surface 复合语句 6 行（mapped 至 `compound-statement-family`，原始 oracle 全保）；21_conv 2 行重定向 stdlib 容器批。`test/vm` 零改动（具名冻结历史）。故意红元控制：单 oracle 变异 42→43 → scratch 套件 FAIL=1/exit 1。infra：`fixed-tests.py` per-group `check` 选择器经 prepared 清单丢失已修（run-prepared 丢 `--check av` 致全量套件对滤后期望误判）；AV-ONLY 阶段非 AV 检查 `#ignore`/NOT_RUN 不充 PASS（67 AV 绿/34 NOT_RUN）。

## PLAN-1083 增量（2026-11-20，types/patterns 家族）

canonical 作者 `crates/auto-lang/test/cases/language/08_types/variants.case.ad`（23 case：§6 合同 1 例 + 016-019 全 oracle 迁移 + 标量枚举/int 码臂 + 28_enum 方法四例 + Option/Result 族 + idiom2 读面/034-036/008）与 `crates/auto-lang/test/cases/language/09_patterns/nested-match.case.ad`（12 case：§6 合同 2/3/4 例 + PATTERN-BIND 五面 + 尾值族），`language.suite.ad` 追加两 include（新 types/patterns 目录）。legacy-map.tsv 本包 52 行（45 mapped 含 7 具名拒映射 / 7 research-hold：AVP-08×4（m01/m02/m08/m09 方法字段写腿）+ 10.036 Str-through-element 腿 + AVP-10（28.005 泛型）+ stdlib/modules（28.006））；跨批 1 行（15_nested_mutation.015）owner 由本包改 AVP-08（读面已落、写缝归借用批）。具名审计规范化：fn-local enum 提升、fstr 包裹去包裹、display oracle 留 map、整 owned 元素绑定→经元素投影、`.helper(3)`→`self.helper(3)`、str 词臂→int 码、wildcard helper 内联（1080 未类型尾调用缺口）。`test/vm` 零改动（具名冻结历史）；SHA16=整文件字节前 16 hex 对账。故意红元控制：单 oracle 变异 exit 42→43 → 套件 FAIL exit=1，复原复绿。AV-ONLY 阶段非 AV 检查 `#ignore`/NOT_RUN 不充 PASS（111 AV 绿/41 NOT_RUN）。

## PLAN-1084 增量（dynamic 家族）

`language/10_dynamic/objects-null.case.ad` 是对象、混合集合与 null 的活跃作者。19 份迁入源字节和原检查 ID 均保留；AV 与旧 VM 参考共用作者源。原纸本路径保历史签章；普通 legacy 文档读者按精确迁移行读取活跃作者。

固定组 `case-av-language-parity` 以运行目标和 recipe 家族选择实际检查。显式阶段忽略报告 SKIP，其他未选报告 NOT_RUN。具 AV required 标签的 Case 必须有活跃的 AV run 检查。源码变更使旧 AV 结果陈旧，陈旧性检查按普通 AV worker 的实际身份对账。控制与复现摘要见 [PLAN-1084](../../plans/archive/1084-av-parity-dynamic-objects-and-null.md)。

## PLAN-1085 增量（modules 家族）

`language/11_modules/imports-globals.case.ad` 是本包统一作者，含 `03_variables` 八个原例与 `17_modules/001_use_fn` 的原 case/check、源和原 VM oracle。单独的 AV probe 共享工程文件闭包。原 VM 文档按 1066 保留为历史，生产清单与 Rust 包装读者沿迁移映射访问 canonical 文档。阶段 `#ignore` 仅作用于原 VM 检查。AV 切片用 `--target av` 按动作和 recipe 选择。工程依赖文件内容变化使旧证据陈旧，坏公共结构和缺必需 AV 检查使 AV 门失败。来源见 [PLAN-1085](../../plans/archive/1085-av-parity-modules-and-global-state.md)。

## PLAN-1086 增量（ownership 家族）

`crates/auto-lang/test/cases/language/12_ownership/borrows-moves.case.ad` 组织借用、写回、移动和资源值的同源语料。28 条主承接与 11 条接续保留原 Auto 字节、原检查身份和 VM 预期。原 VM 检查按阶段 `#ignore`，生产包装器按 `legacy-map.tsv` 读取唯一作者，旧文档作为冻结历史保留。普通 AV 按目标与 recipe 独立判定，新增 22 个具名检查覆盖视图、记录与文本写回、诊断、发布和复制。源身份对账和有意判错的控制见 [PLAN-1086](../../plans/archive/1086-av-parity-borrows-moves-and-storage.md)。

## PLAN-1087 增量（errors 家族）

`language/13_errors/catch-finally.case.ad` 是跨调用错误、展开和相邻控制流的唯一活跃作者。25 份原源和 27 条原 VM 检查在 `language/migration/legacy-map.tsv` 逐项保留原 SHA16、检查 ID、预期和执行条件。原 VM 检查阶段标记为 `#ignore`。具名差异各有独立的 AV 诊断检查，同一个 Auto 源继续承接旧 VM 预期。

普通 AV worker 向父端报告处理器进入计数和最近的错误类型、虚拟文件和字节区间。父端验证该位置属于提交源码，并独立判定 AV 的值、双流和诊断。语料控制与运行证据见 [PLAN-1087](../../plans/archive/1087-av-parity-errors-and-unwinding.md)。

## PLAN-1089 增量（generators 家族）

[generators/yield-close.case.ad](../../../crates/auto-lang/test/cases/language/14_generators/yield-close.case.ad) 是生成器挂起、取项、耗尽和关闭的活跃作者。四份旧 VM 文档的源码字节、case/check、输出和末尾换行通过 legacy-map.tsv 保留。旧 VM 生产发现和包装读者按映射读 canonical 文档，原文档供历史核对。原 VM 检查与新增间接返回的旧参考均应用阶段 #ignore。AV 实际检查按运行目标选择并独立比较。

三项父端资源观察重用同一 AutoDown 作者的源。实验分别从 AV 记录早停后的 Str/List/Variant、挂起期间的宿主取消以及关闭错误捕获后的释放。选择、oracle 与来源反控见 [PLAN-1089](../../plans/archive/1089-av-parity-generators-and-stream-lifetimes.md)。

## PLAN-1088 增量（generics 家族）

泛型、spec 分派与方法决议的活跃作者是 `language/15_generics/` 下的 `spec-methods.case.ad`、`list-methods.case.ad`、`spec-dispatch.case.ad` 和 `record-templates.case.ad`。主承接七份旧 VM 文档，附加承接泛型枚举 28.005，共八条路径依原 Case/check ID 映射至 canonical 作者。m08/m09 使用 ownership 家族既有条目。

同一 Auto 源下按阶段选择真实 AV 检查，原 VM oracle 随 `#ignore` 检查保留。旧路径由 `CanonicalVmCases` 通过迁移数据解析到 canonical 作者。可执行控制验证源码身份漂移、AV oracle 错误、重复活跃 Case、无有效 AV 检查及未选目标的工具隔离。实际结果及输入身份见 [PLAN-1088](../../plans/archive/1088-av-parity-generics-specs-and-methods.md)。

## PLAN-1091 增量（comptime 家族）

编译期装配、真实标量执行和宏的唯一公共作者文件为 [evaluation-macros.case.ad](../../../crates/auto-lang/test/cases/language/16_comptime/evaluation-macros.case.ad)，由 `language.suite.ad` 引用。21 个普通 AV 检查分别固定值、精确双流或具名错误。验证用真实 CT 调用次数和运行期调用次数区分编译期回灌与运行期计算。选择负控覆盖错 AV 预期、零条有效 AV 和重复 ID。非 AV 检查在对应视图按阶段报告 SKIP 或 NOT_RUN。

本包主承接旧 VM 文档为零。`legacy-map.tsv` 记录旧示例、编译器内部断言与 cookbook foreign-provider 文档的独立角色和原预期来源，这些记录不作为 AV 运行结果。源码身份和父侧检查结果见 [PLAN-1091](../../plans/archive/1091-av-parity-comptime-and-macros.md)。

## PLAN-1090 增量（async 家族）

`language.suite.ad` 引用任务和异步的唯一普通 AV 作者，共 41 条 AV 检查。13 份旧 Actor 文档保持原 Case ID、源码与 stdout，另保留 3 个历史 Rust 内联源码和 1 个纯语言 Cookbook 源码。迁移表区分原 VM ignored、原 A2R 预期角色和 AV 阶段选择。非 AV 原检查保留其原始条件、预期和 owner。[任务和异步语料](../../../crates/auto-lang/test/cases/language/17_async/tasks-actors.case.ad)

父端按目标独立判定值、双流与异常。控制覆盖改动源身份、故意改错 AV 预期、旧活作者重复、零有效 AV 与非 AV 工具隔离。冻结结果及原文件身份见 [PLAN-1090](../../plans/archive/1090-av-parity-tasks-async-and-actors.md)。

## PLAN-1092 增量（metadata 家族）

标注与字段元数据的唯一公共作者为 [attributes.case.ad](../../../crates/auto-lang/test/cases/language/18_metadata/attributes.case.ad)，由 `language.suite.ad` 引用。18 条普通 AV 检查独立判定值、双流和具名错误。其中一个共享 Case 持有依阶段忽略的 AC 检查。父端反控覆盖选错预期、零有效 AV、重复 Case 和源身份失效。

本包主承接旧 VM 文档为零。迁移表保 963/971/555/936/967、旧 Task shim 及独立的 A2R/A2C 目标预期。原消费端及判决见 [PLAN-1092](../../plans/archive/1092-av-parity-attributes-and-metadata.md)。

## PLAN-1093 增量（FFI 家族）

受检外来 provider 语言接面的唯一公共作者为
[imports-callbacks.case.ad](../../../crates/auto-lang/test/cases/language/19_ffi/imports-callbacks.case.ad)，
由 `language.suite.ad` 引用。5 条普通 AV 检查真实运行：Rust `f0_text`（9/0 与 panic
边界）、C `parity1093_c`（真实 `<string.h>` strlen=5）、缺 cap 与 provider 不匹配的
具名拒绝。case 携带声明性 `foreign` 绑定，父端经 `REGISTERED_FOREIGN_PROVIDERS`
核验并在 `ACE_AV_PROVIDER_ROOT` 缺省时具名失败（不静默 SKIP）。本包主承接 70 份旧
VM FFI 文档：迁移表逐行保留原身份与 owner，AV 阶段 `#ignore`。父端反控覆盖选错
oracle（必红）、缺 provider 闭包（必失败）与源身份失效。

## PLAN-1094 增量（script/Python 家族）

脚本模式与 Python 对象协议的唯一公共作者为
[python-context.case.ad](../../../crates/auto-lang/test/cases/language/20_script/python-context.case.ad)，
由 `language.suite.ad` 引用。12 条普通 AV 检查真实运行：嵌套 py 调用、ValueError
捕获/未捕获对（`python.5` 分类＋原始 span oracle）、context-manager `__exit__` 恰一次、
Unicode/NUL 往返、py `.len()` 分派与纯 Auto 原生不变、错误消息原文、py
TypeError 可捕获、WITH-EXITS（break/嵌套）关闭计数。case 携带声明性 `foreign:
{kind, provider: "py"}`，父端在 `py-unavailable` 标记存在时显式 NOT_RUN（"never
PASS"）。本包主承接 7 份旧 VM 文档（99_py_dispatch×2、99_script_err×5）：迁移表 7
行保原 ID/check/oracle/SHA16 与 owner=PLAN-1094，AV 阶段 `#ignore`（非 AV 目标
pending 交原 owner）；旧 obj_call 对 Auto 值的假阳性不复制。父端反控覆盖选错 oracle
（必红）、重复 Case ID（必红）与源身份失效。

来源 [PLAN-1094](../../plans/1094-av-parity-script-and-python-protocols.md)。


## PLAN-1095 增量（composition/domain 家族）

新增 canonical 作者 `language/21_composition/ordinary-projects.case.ad`（
module-closure-generic / task-language-composition / cte-and-ordinary-library）
与 `language/22_domain/node-values.case.ad`（node-ordinary-coexist），均加入
`language.suite.ad`。AV 检查真实执行；`node-ordinary-coexist` 使用新增
`nodes` oracle（`nodes: { Name: [texts] }`，仅普通 language-source 成功完成
允许）断言 979 producer 对同一源的真实 view 文本——变异必红（2026-11-22 故意红
实测）。129 份旧 VM 文档义务行追加至 `language/migration/legacy-map.tsv`
（owner=PLAN-1095，原 case/check/条件/oracle/SHA16 保留，canonical 按语言族
映射）。非 AV 检查在本包保持 AV-ONLY `#ignore`/未选，不 prepare、不 dispatch、
不计 PASS；后端任务逐 check 打开后按同一源真实运行。


## PLAN-1096 增量（final acceptance 家族）

新增 canonical 作者 `language/21_composition/control-effects.case.ad`（
combined-acceptance）、`language/06_functions/source-change.case.ad`（
source-mutation-sensitive，oracle 源绑定——改错必红，2026-11-22 故意红实测
`exit[exit] mismatch: expected 42 actual 63`）、
`language/13_errors/uncaught.case.ad`（uncaught-not-success，run 阶段 lang.error
消息保留），均加入 `language.suite.ad`。三条均真实 AV 执行；非 AV 检查在本包
保持 AV-ONLY `#ignore`/未选。0 份旧 VM 文档迁移行（§PLAN-1096 清单为 0），
全路线 required 并集由既有 canonical 语料承接。

## PLAN-1115 / 1145 / 1168 A2R 视图（PLAN-1168 冻结，2026-12-01）

固定组 `case-a2r-language-parity`（runner=case，target=a2r）选择 `language.suite.ad` 中
recipe 为 `ac-a2r/hir-language-run-v1` 的 probe/run 检查；普通源经 language 通道降落+真实
rustc 编译+受控执行，父侧按行自有 oracle 精确判定。

- **冻结规模**：suite 37 文件 / 625 Case / 2009 check；A2R **533 行**（194 基线 + 339 本计划
  新增；337 条 AV-only Case + 2 条 1168 邻例行），`cargo t case-a2r-language-parity`
  **533 PASS / 520 SKIP / 956 NOT_RUN，exit 0**（`prepared/5b227c996967d7d3`）。
- **计数规则**：429 AV-only = 337 已采纳 + 91 待办族 + 1 AV 侧红（D-1145-06，AV oracle 自身
  `verify.type-mismatch`，不计入规范分母 428）；边界、具名债、未闭合缺口与 AV 侧红一律不充 PASS。
- **取行规则**：每条 A2R 行取与 AV 行相同的 `### Auto` 源，携带 AV 行的准入 caps（仅打印行走
  console caps）；A2R 编译身份需要包前门的行声明 `ac.source.modules.packages/v1`（对应 AV 行
  通常已声明）；`a2x_hir.foreign:{kind,provider}` 用于同源 rust provider 行，C/Python provider
  在 A2R 域外（`a2x.foreign-kind`）。
- **未纳入/待办族**（逐族 owner 见计划 §5 与 KNOWN-DEBT）：python 67（A2PY 车道）、modules 9
  （标量域边界：5 类型拒 + 4 记录 take 准入侵拒）、generator 6（List 视图别名债 D-1168-01）、
  scheduler 5（变体载荷/`unreplied`/撤下的顺序行/跨线程 catch 债 D-1168-02..04）、ffi 2
  （C provider 准入边界）、t03 1（D-1145-04 语义差异）、t04 1（`#in sys` 两臂解析 D-1168-05）。

## PLAN-1164 增量（直接 AC 语料扩容与面域补齐，2026-12-04）

- **语料扩容与 `ac-native` 42 案归属（T-01）**：
  - 对 `crates/auto-lang/test/cases/ac-native/` 全部 42 案按 `(case id, source sha256, oracle)` 与共享语料 `language.suite.ad` 做三向对账：
    - **20 案并入共享语料**（新增 4 份唯一作者文件并追加至 `language.suite.ad`：`language/01_controls/loops-conditions.case.ad` 5 案、`language/02_basics/syntax-bindings.case.ad` 10 案、`language/03_numbers/overflow-traps.case.ad` 4 案、`language/05_calls/named-arguments.case.ad` 1 案），精确保留原 Auto 源并配独立 `ac/mir-native-language-v1` 预期，实测 20/20 PASS。
    - **22 案按规范引用/去重保留于原套件**：1 案与共享语料精确同源同预期（`220-scalar-div-zero-trap`）、9 案 HIR 文本专属、5 案旧标量/语法 profile 专属、3 案测试框架故意红反控、2 案 `trace-marks` 支持库专属、2 案同源多动作复用；`crates/auto-lang/test/cases/ac-native/ac-native.suite.ad` 保持原样供 `case-ac-native` / `case-ac-mn` 回归对拍。
  - **inventory 守恒**：`language.suite.ad` 从 37 文件 / 625 Case / 2,009 check 精确增至 **41 文件 / 645 Case / 2,029 check**（净增 +4 文件 / +20 Case / +20 `ac-direct` check）。
- **直接 AC 面域扩展（T-02～T-04，全部加法落在 `ac/mir-native-language-v1`）**：
  - `ac/mir-native-language-v1` 现支持 `syntax: "auto-script"`（`.as`）、`channel: "text" | "object"` + `result`（经 nonce 认证 stderr 传输帧，与 `#### stdout` 独立判定）、`foreign: { kind: "rust"|"c", provider }`（prepared provider `.lib` + `.dll` 链接，日常零编译）、`nodes: { Name: [texts] }`（复用 979 `observe_age_h0`）与 `Stage::Run` `mn.trap.*` 运行期 trap 观测；`ac/mir-native-scalar-v1` 仍严格拒绝上述扩展。详见 [script-entry-and-result-observation.md](../auto-ac/script-entry-and-result-observation.md)。
  - **逐族收口**：活跃 `ac-direct` 检查由 337 增至 **408**（+71 活跃行：T-01 20 + N1 20 + N3 18 + F1 Rust/C 5 + D-1144-04 8；另 F3 1 行在原活跃行上追加 `nodes` oracle）。`N1` 唯一未转 PASS 行 `py.mixed.1133.list-pure` 已通过 `.as` 前端并止于后端 `mn.unsupported.place`（`D-1144-01`，owner `PLAN-1068`）。Python foreign 67 行裁定不属于直接原生 AC PE 面域，保行保原 oracle 登记 `skip-issue: "AC-SCOPE-PYTHON"`（owner `PLAN-1164`，归 AV/A2PY）。原 `D-1144-N1`/`N3`/`F1`/`F3`/`04` 标记全部清零。

- **证据规则**：行级 `identity`（source/oracle sha256）、`detail` 的 `stage=` 归因、收据
  `parity-receipt.json`（533/194/339、337+92+1、`freeze_union` 与具名排除）；`--target av`
  视图不受 A2R 行影响。

## PLAN-1126 增量（script/Python 家族，delta-2026-11-23）

新增 canonical 作者
[python-libraries.case.ad](../../../crates/auto-lang/test/cases/language/20_script/python-libraries.case.ad)，
由 `language.suite.ad` 引用。3 个 Case 一源双端：每 Case 一份 `### Auto`，AV 普通源码入口
（`ac-av/language-source-run-v1`）与 A2PY `run-py`（`ac-a2py/hir-stdlib-run-v1`，PLAN-1110）
各一条真实执行检查，共用同一份冻结 oracle——NumPy 与标准库 `json` 的正例、真实 NumPy
`ValueError` 捕获后继续、真实 `json.JSONDecodeError` 未捕获。case 携带声明性
`foreign: {kind, provider: "py"}` 与错误类别/位置 oracle；A2PY 流 oracle 用 `compare: "lf"`
（程序输出走解释器文本流，Windows 上为 CRLF）。独立参考是
`crates/auto-lang/test/cases/ace-m2/python-1126/` 的手写原生 Python（不读 ACE 产物），由
`ace-a2x-python` 的 `py_libraries_1126` 按值与冻结 oracle 比对并钉住三个源码指纹。
0 份旧 VM 文档迁移行。父端反控覆盖错切片和、错 JSON 字段（源与 oracle）、错类别/位置/类型、
源指纹失效、A2PY oracle 漂移（均必红），以及缺 NumPy（两端具名 FAIL，不跳过）、未选中
（NOT_RUN）、只发射（worker 拒绝）。A2PY 的 `run-py` 腿按 1042 合同隔离运行，其声明解释器
须自带 NumPy（见 `docs/specs/auto-a2x/python-ecosystem-integration.md` §7）。其他视图
（A2R/AC）不选择本文件的检查。

## Python 冒号切片语料（PLAN-1127）

[python-slicing.case.ad](../../../crates/auto-lang/test/cases/language/20_script/python-slicing.case.ad)
是七个切片 Case 的唯一 Auto 作者文件，由 `language.suite.ad` 引用。
每个 Case 的 `av` 与 `a2py` 检查读取同一 `main.as` 字节和源身份，
分别调用 AV 普通语言运行和 A2PY `run-py`。固定输出覆盖两库切片矩阵、顺序、
旧索引形态与捕获或未捕获异常。错误检查包含分类及原始字节范围，
A2PY 另检查原异常名、捕获次数和实际退出码。
[独立原生 Python 参考](../../../crates/auto-lang/test/cases/ace-m2/python-1127/slicing_ref.py)
与两组固定预期逐行对照。来源见
[PLAN-1127](../../plans/archive/1127-ace-python-object-slice-syntax.md)。

## Python 运行时浮点实参语料（PLAN-1129）

[python-float-args.case.ad](../../../crates/auto-lang/test/cases/language/20_script/python-float-args.case.ad)
是十四个浮点实参 Case 的唯一 Auto 作者文件，由 `language.suite.ad` 引用。
每个 Case 的 `av` 与 `a2py` 检查读取同一 `main.as` 字节和源身份，分别调用 AV 普通语言运行
和 A2PY `run-py`。固定输出覆盖：运行时 `f32/f64` 的精确位值与 Python 实际收到的类型；
`f32` 先舍入再提升；重赋值后的当前值；普通文本 `F:1.25` 保持文本；实参的求值顺序与
单次求值；最外层是一元负号的浮点实参（局部变量、乘积、函数结果、f32、关键字、双重取负）
取反后到达 Python，取负的运行时操作数同样触发 `ValueError`；次正规、无穷、NaN 与两种宽度的有符号零（含程序算出的 f32 负零）；Python 对象
运算符右侧的运行时浮点操作数（`py_binop`，以标准库 `fractions.Fraction` 观察）；CPU PyTorch
按运行时输入计算的学习率（核对优化器
自报的 `param_groups[0]["lr"]`、两轮各自的 loss 轨迹、终态预测与形状）；以及运行时负值触发
`math.sqrt` `ValueError` 的捕获后继续、未捕获失败、嵌套实参先失败和带 UTF-8 前缀的源位移。
错误检查包含分类与原始半开字节范围，A2PY 另检查原异常名、捕获次数和实际退出码。
[独立原生 Python 参考](../../../crates/auto-lang/test/cases/ace-m2/python-1129/float_args_ref.py)
以 `python -I -B float_args_ref.py <case>` 逐个 Case 产生固定预期，训练用例直接调用 CPU
PyTorch；`ace-a2x-python` 的 `py_float_args_1129` 把参考输出与两组固定预期逐行对照并钉住
全部源码指纹。`torch-lr-computed` 含 torch 导入，AV 端受普通入口 2 秒执行预算约束，
机器有并行构建时须隔离重放。其他视图（A2R/AC）不选择本文件的检查。
来源见 [PLAN-1129](../../plans/archive/1129-ace-python-runtime-float-arguments.md)。

## 算术运算符绑定语料（PLAN-1136）

[operator-methods.case.ad](../../../crates/auto-lang/test/cases/language/08_types/operator-methods.case.ad)
是扩展运算方法的唯一作者文件，[python-operators.case.ad](../../../crates/auto-lang/test/cases/language/20_script/python-operators.case.ad)
是 Python 对象算术的作者文件，均由 `language.suite.ad` 引用。

`operator-methods`：`int-tensor-forward`（`main.as`，AV 与 A2PY `run-py`）和
`int-tensor-native`（`main.at`，AV 与 A2R 原生运行）是同一份源字节——A2R 运行要求 `.at`、
A2PY 要求 `.as`，同一 case 不能同时挂两种探针；两者相等由 `ace-a2x-rust` 的
`operator_methods_1136` 断言。整数 `Tensor` 覆盖四种运算符、`Tensor` 与标量两个 `+` 槽。
`order-and-once` 以哨兵输出证明左右操作数与方法各按源序执行一次。`tensor-forward` 是
镜像 PyTorch 输入的 `float` `Tensor`（`6 → 7`、`2.5`，`+`(rhs float) 与 `+`(rhs Tensor)
两个槽）：A2PY 的 collections seed 尚不接纳记录的 `float` 字段，该 case 只有 AV 探针，
A2PY 上的按名拒绝（`a2x.unsupported-type`）由 `ace-a2x-python` 的
`operator_methods_1136` 断言。七个拒绝 case 各带一条 AV 探针（`stage`/`code`/
`message-contains`）：无适用的右操作数类型、运算符未声明、基础类型左操作数无扩展、点调用
运算符方法、在类型体中声明、在基础类型上声明、同一槽两处可见定义。

`python-operators`：`gradient` 是用户 PyTorch 梯度示例（`relu(x1 * x2 + 1.0)`、
`backward()`，输出 `7`、`3`、`2`），AV 与 A2PY 共用；`python-object-on-the-right`
（`1.0 + x1`）在本计划交付时保 Python 对象只在右侧的 v1 具名拒绝，PLAN-1137 起以同一份源码
转为反向成功见证（输出 `3`，AV 与 A2PY 共用，参考 `right_ref.py`），见下文。

[独立参考](../../../crates/auto-lang/test/cases/ace-m2/python-1136/README.md)：
`tensor_ref.py` 为纯算术，`gradient_ref.py` 与 `right_ref.py` 直接调用 CPU PyTorch
（用户 site，解释器用 `-P -B`）。AV 视图的 stage 名 `parse`/`resolve` 对应 worker 的
`text`/`bind`。
来源见 [PLAN-1136](../../plans/archive/1136-ace-arithmetic-operator-overloads.md)。

## Python 反向算术语料（PLAN-1137）

[python-reflected-arithmetic.case.ad](../../../crates/auto-lang/test/cases/language/20_script/python-reflected-arithmetic.case.ad)
是 Python 对象在 `+ - * /` 任一侧的分派矩阵作者文件，由 `language.suite.ad` 引用，共十九个
Case，分两组：

- **torch 组**（`torch-both-sides`、`torch-runtime-left-values`）：带 `av-language-parity`
  标签与 `### Probe a2py`，由 `case-av-language-parity` 与 `case-a2py-language-parity` 运行。
  同一张量在右、在左各写一遍四种运算符，再加运行时 `int`/`f32`/`f64` 左值。
- **分派组**（十七个 Case）：依赖确定性模块
  [pyops_1137.py](../../../crates/auto-lang/test/cases/ace-m2/python-1137/pyops_1137.py)
  （小型类与事件表）。PLAN-1148 起这些 Case 在 `### Auto` 上声明它为导入夹具
  （`import-module: "ace-m2/python-1137/pyops_1137.py"`，声明与作用域见
  [文档式用例](document-cases.md) 的"导入夹具"条），`### Probe av` **不再带检查级 `#ignore`**：
  `case-av-language-parity` 直接执行这十七条检查（此前只能具名记为 SKIP，即 D-1137-01）。
  这些 Case 仍不带 `av-language-parity` 标签、没有 `### Probe a2py`（A2PY 侧继续走专项
  `ace-a2x-python` 的 `py_binop_1137`，现行入口不变）。
  检查与其 oracle 保持声明：`### Probe av` 是
  **lane 中立的 oracle**：`stdout`、`error-kind`、`error-span` 在 AV 与 A2PY 上必须相同，
  `message-contains` 写出 Python 类名（`error-type` 只属于 A2PY 探针，这里不用）。由
  `ace-abi` 的 `py_binop_1137`（AV 普通语言入口）与
  `ace-a2x-python` 的 `py_binop_1137`（生成的原生程序）在同一份作者源上执行（A2PY 侧以
  SHA-256 钉住源码）；`ace-abi` 的语料清单测试同时固定十七条"已启用且逐条声明同一夹具"。

每个分派 Case 打印各运算的结果（浮点）和随后的事件表；一个正向方法用一条算术规则从自身
值作答，其反向孪生方法用另一条规则，所以结果本身就指认了运行的方法。未捕获的四个 Case
各带半开 UTF-8 字节范围，其中 `shifted-positions` 是 `uncaught-type-error` 加一行非 ASCII
前缀注释：所有偏移随之移动，位移前的范围必然使检查失败。

[夹具与参考目录](../../../crates/auto-lang/test/cases/ace-m2/python-1137/README.md)：
`reflected_ref.py` 是手写的中缀表达式参考（`python -I -B reflected_ref.py <case>`），数值行与
lane 逐值对照、事件行逐字对照；`torch_ref.py` 直接调用 CPU PyTorch（`-P -B`）。冻结环境：
Windows x64，CPython 3.14.2，torch 2.14.0+cpu，rustc 1.98.0。

来源见 [PLAN-1137](../../plans/archive/1137-ace-python-reflected-arithmetic.md)；
分派组的直接执行方式与夹具声明见 [PLAN-1148](../../plans/archive/1148-av-corpus-python-fixtures.md)。

**PLAN-1148 实测（2026-11-29，Windows x64，提交 `12c94074f`）**：`case-av-language-parity` 在该
提交上三次运行，17 条分派检查逐条真实 PASS（0.68–1.04 s/条，逐条对原 `### Probe av` oracle 判定），
两条 torch 保持 PASS；与基线 `c646dbf6c` 的组级结果按名对账为新增 17 PASS、SKIP 178→161、消失 0，
其余逐名相同。Auto 源与 oracle 未改动；`ace-abi` 的 `py_binop_1137` 8 条全绿，
`case-a2py-language-parity` 38 PASS（A2PY 选择不变）。

## 两级编号与主类别（PLAN-1140，delta-2026-11-26）

- **类别目录**：作者根下按 `language/<NN>_<feature>/` 命名类别，`NN` 为两位数、按阅读顺序
  排列（`01_controls` 起）。目录仍按语言行为命名，不以 AV/AC/A2R、M1/M2 或计划号划分；
  `language/migration/legacy-map.tsv` 保持原位。
- **用例编号**：文档标题写作 `## Case: <NNN>-<slug>`（如 `010-if-true`）。`NNN` 是类别内
  三位序数，默认步长 10，预留空号供后续插入；`15_generics`（110 例）整体用步长 5，
  `01_controls`/`09_patterns` 的预留插入号也用 5；
  `slug` 为描述性小写 ASCII。标题形状受 `crates/auto-test-case/src/author.rs` 既有准入约束：
  用例名只能由 `[a-z0-9-]` 组成（因此分隔符是 `-`，不是 `_`）。
- **排序语义**：类别内按“基础行为 → 边界 → 错误/组合”的阅读顺序编号；一个类别可有多份
  子主题文件，编号跨文件连续。编号只用于浏览和定位，**不是执行顺序**——运行仍由固定组、
  target/recipe 选择与平台规则决定。
- **主类别唯一**：每个 Case 只登记一个主类别（它所在的作者目录）。跨特性覆盖沿 tags 记录，
  不复制作者、不为后端建目录。历史迁移用例若主断言属于别的类别，按本规则迁回该类别
  （旧 Case ID 和检查身份不变）。
- **旧 ID 兼容**：`id:` 保持稳定（`legacy.*`、`av.parity.*` 等历史身份）；标题和目录变化
  不改变 `legacy-map.tsv` 的旧路径/旧 ID/旧 check 行，`CanonicalVmCases` 仍只接纳
  “原 ID 与新 ID 相同、状态 `mapped`”的兼容项，按旧虚拟文档路径解析到 canonical Case。
- **新用例 ID 形状**：`lang.<NN>_<category>_<NNN>_<slug>`（如
  `lang.01_controls_010_if_true`），须通过既有 `valid_case_id`（小写起首，允许
  `[a-z0-9._-]`）；ID 内用 `_`/`.` 分词，标题用 `-`（如 `010-if-true`）。

**交付事实（PLAN-1140，2026-11-26）**：37 份作者文档 / 617 个 Case / 1003 条检查，类别目录为
`01_controls`、`02_basics`、`03_numbers`、`04_text`、`05_calls`、`06_functions`、
`07_collections`、`08_types`、`09_patterns`、`10_dynamic`、`11_modules`、`12_ownership`、
`13_errors`、`14_generators`、`15_generics`、`16_comptime`、`17_async`、`18_metadata`、
`19_ffi`、`20_script`、`21_composition`、`22_domain`、`23_stdlib`。试点先落
`01_controls/branches-loops.case.ad`（8 例），随后 21 例按主断言迁入：5 控制流/循环例
（`range-literal`、`range-inclusive`、`for-each-object`、`loop-keyword`、`loop-exits`）→
`01_controls`；3 个 `is` 模式例 → `09_patterns`；2 个数值 `as` 转换 → `03_numbers`；2 个
文本转换（`to-str`、`to-int-from-str`）→ `04_text`；8 个变量绑定例 + `asn-upper` →
`02_basics`。迁移只改标题行，617 个 Case 块体字节逐一相同；`(case, check)` 集、源码/oracle
摘要、期望与状态与迁移前 1003/1003 零差异（`auto-case inventory` 对账），套件与直接读者
按新路径读取。

## Linux 原生三端普通语言首批（PLAN-1181）

共享 `language.suite.ad` 的 `01_controls/branches-loops.case.ad`（13 Case）与
`02_basics/expressions.case.ad`（11 Case）通过 `auto-case migration-inventory --schema-version 2`
按唯一 Auto 源、原 Check ID 与原 oracle 无损投影到原生 Linux x86-64（`x86_64-unknown-linux-musl`）
执行，结果以 **Case ID × Check ID × 后端 × 平台** 独立记录，不改动既有 Windows 视图与作者源字节：

- **分母与适用性**：24 Case / 72 条三端检查（`av` 24 启用、`ac-direct` 21 启用 + 3 具名跳过、`a2r` 24 启用），
  Linux 与 Windows 对照基线均为 69/69 启用行 PASS、0 FAIL。
- **具名跳过保原归属**：`040-if-with-bool` 与 `070-if-in-array` 保留 `D-1144-N3`（`PLAN-1144`，直接 AC
  进程退出车道无文本/集合返回值通道）；`070-let-asn-error` 保留 `D-1144-C2`（`PLAN-1068`）。跳过行在 Linux 上
  **未执行**、不充 PASS。附带观察（仅 Windows `mn-worker case-run`，未在 Linux 复现）：该行在
  `ac/mir-native-scalar-v1` 与 `ac/mir-native-language-v1` 下当前均返回 `mn.source-diagnostic/1`，首因
  `verify/verify.immutable-write`，与原跳过理由（`mn.unsupported.frontend`）不同；是否解除跳过归 `PLAN-1068` 裁定。
- **执行与反控**：普通 Windows 选组仍无隐式 Linux/WSL 执行；Linux 交叉构建与 Aunix 实跑入口见
  [ACE Linux 原生专组](ace-linux-suite.md)。来源见 [PLAN-1181](../../plans/archive/1181-ace-linux-language-basics-controls.md)。

## Linux 原生三端普通语言 A 批（PLAN-1251）

`03_numbers`（`literals-conversions`、`wide-unsigned-conversion`、`overflow-traps`）、`04_text`
（`interpolation-unicode`）、`22_domain`（`node-values`）与 `23_stdlib`（`json-csv`）六份作者文件按同一投影
在原生 Linux x86-64 执行，**不改作者源字节、Check ID 与各端独立预期**：

- **分母**（冻结于 `language.suite.ad` SHA-256 `0c4a4f93…83c4`）：33 Case / 91 条所选后端检查，
  88 启用 + 3 具名 `ac-direct` 跳过。按后端：`av` 29、`ac-direct` 30 启用 + 3 跳过、`a2r` 29。
  直接 AC 启用行按实际构建臂为通用 12、集合 13、闭包 2 与前端诊断 3。Windows 基线与 Aunix 冻结复跑
  均为 88/88 启用行 PASS、0 FAIL，逐格一致。
- **一项义务由缺检查补齐**：`av.parity.1095.node-ordinary-coexist` 的 `nodes: { Hello: ["你好"] }` 是
  `av` 与 `ac-direct` 两个 probe 各自声明的原义务（PLAN-1095 F3），Windows 两个父侧均判定；migration-v2
  投影此前未带出该 oracle，Linux 端只核了 exit 42。现投影 `expect.nodes`（有序 `[name, [视图文本]]`），
  Linux 端 AV 取 step 自带的节点报告、直接 AC 取同一 979 生产者对同源的观测（`av-worker node-observe`）。
  检查数不变（仍 91），该行两端的判定从“仅出口”变为“出口 + 节点视图文本”。
- **具名跳过保原归属**（owner `PLAN-1068`，均在 Linux 以声明的 scalar recipe 复核、未执行充 PASS）：
  - `av.parity.1079.overflow-is-not-wrap`（`D-1144-C4`）：声明 `run/av.trap.int-overflow`；Windows 以 exit 70
    结束、无种类；Linux 在 lowering 以 `lower.domain`（`scalar-i32-draft` 不匹配集合族 lowering）拒绝。
    声明的 AV 词表陷阱码在原生车道两端都不可观测。
  - `av.parity.1122.legacy-global`（`D-1144-C1`）：Linux 与登记一致，`Text/source.unsupported`（`use`）。
  - `av.parity.1124.csv-rfc4180`（`D-1144-01`）：Windows 登记为 `mn.admit.runtime-value`；Linux 在
    `Text/source.syntax`（`try`）拒绝。两端拒绝点不同，均不满足声明的 exit 42。
- **平台边界**：Windows 默认组维持原平台约束（不执行 Linux/WSL）。来源见
  [PLAN-1251](../../plans/archive/1251-ace-linux-language-numbers-text-data.md)；执行入口与判定见
  [ACE Linux 原生专组](ace-linux-suite.md)。

## PLAN-1169 A2PY 视图（AV 语料逐例对账，2026-12-04）

固定组 `case-a2py-language-parity`（runner=case）选择 `language.suite.ad` 中 recipe 为
`ac-a2py/hir-language-run-v1` 或 `ac-a2py/hir-stdlib-run-v1` 的 probe/run 检查；`language.suite.ad`
的每个启用 AV Case 都有同 Case 的 `### Probe a2py` 行，取与 AV 行相同的 `### Auto` 源与包闭包。

- **冻结规模**：suite SHA256 `0c4a4f93bad040acae576723e1e0f74b7cf1b8ce83854c80caabd369a8b083c4`，
  645 Case、AV RUN 625、A2PY 625 行（555 条 language-run、70 条 stdlib-run 的 python-script profile）。
  `cargo t case-a2py-language-parity`：**623 PASS / 2 SKIP / 0 FAIL / 0 ERROR**。
- **取行规则**：A2PY 行是 AV oracle 的信封投影——AV 的 `exit: N` 且无 stdout 投影为 `exit: 0` 加
  stdout `value:N`；AV 的 run 期语言错误投影为 stdout 的 `trap:<Name>` 行；负例取受检前端同一
  阶段与错误码（前端阶段名 `bind`/`type` 对应语料的 `resolve`/`typecheck`）。被验证的语义、作者源
  与 AV 行字节不变；不得以观察值改写预期。
- **适用性**：top-level 脚本程序走 python-script profile；`.at` 程序与带 `fn main` 的 `.as` 程序走
  language profile；声明 Rust provider 的行由 `ACE_AV_PROVIDER_ROOT` 的准备闭包供给。
- **具名跳过（2）**：`av.parity.1093.explicit-c-library`、`av.parity.1093.c-header-spelling-rejected`
  ——A2X 各车道只收 Rust provider（worker 具名拒绝 `a2x.foreign-kind`，D-1169-02）。跳过行不充 PASS，
  保 AV 原判据供重开复验。Linux/WSL 用例依 2026-11-14 裁定不在 Windows 环境执行。
- **耗时读数**：Torch 导入相关的既有行在主机负载下 10–18 s，其余行均在 10 s 内。

## 迁移后的 VM 判决与批处理来源（PLAN-1253 SD-01）

旧 VM 单页迁至共享 Case 后，原分母行同时绑定别名和实际 canonical 判决。
绑定项包含文档、Case、虚拟路径、入口、源码 SHA-256、stdout/result 判决摘要及错误标志。
保留原 VM 包装器的适用条件与忽略状态。仅改 canonical oracle 也应触发分母拒绝。

批处理 pilot 从已解析 suite 的 Case/check 取得源位置，兼容原围栏与 document 作者。
判决仍从该 check 的独立 oracle 解析。变更源或判决各自改变对应的身份，
删除作者使入口拒绝，原 15 条独立/批处理对照及错误路径保持适用。

## Linux 调用、函数与模式匹配覆盖（PLAN-1258 SD-01，2026-12-07）

- **本批范围**：`05_calls/{binding-pipeline,named-arguments}.case.ad`、`06_functions/{references-closures,source-change}.case.ad`、
  `09_patterns/nested-match.case.ad`（51 Case / **151 启用 / 0 跳过**：`av` 50、`ac-direct` 51、`a2r` 50），
  以冻结提交 `64de99ac81` 分两包在 Aunix `x86_64-unknown-linux-musl` 实跑：**151/151 PASS**
  （`bundle-a` 112/112、`bundle-b` 39/39，去重并集与 v2 清单逐行一致，0 残留）。
- **兼容回放与关闭项**：`01_controls` + `02_basics`（39 Case / 87 启用）**87/87 PASS**，
  其中 `lang.02_basics_200_entry_missing/ac-direct` 返回可校验的 `mn.source-diagnostic/1`
  （`typecheck / mn.unsupported.adapter`），关闭 `D-1251-01`。`av.parity.1079.overflow-is-not-wrap`
  复核：`av`/`a2r` PASS、`ac-direct` 维持 `D-1144-C4` 具名跳过（owner `PLAN-1068`）。

## Linux 集合与可写位置覆盖（PLAN-1259 SD-01，2026-12-07）

- **本批范围**：`07_collections/list-places.case.ad`（26 Case / **77 启用 / 0 跳过**：`av` 26、`ac-direct` 25、`a2r` 26），
  以冻结基面 `a712234cb2` 单包（574.8 MiB，准备 93.06s，`tar | ssh` 51.41s）在 Aunix `x86_64-unknown-linux-musl`
  实跑：**77/77 PASS**（2.59s，`work_leftovers: []`，`--stage hello`/`repl`/`tests` 全部 `exit 0`），
  直接 AC 路由分布为 `collections` 12、`closures` 8、`generic` 2、预期诊断拒绝 3；
  Windows 同提交固定组（`run-0_if9rfg`）：`case-ac-language-parity`（528/528，含本批 25/25）、
  `case-a2r-language-parity`（544/544，含本批 27/27 `1082/1168`）、`case-ace-m1-collections-864`（17/17）、
  `case-ace-m1-native-collections-889`（40/40）全部 PASS，`case-av-language-parity` 含本批 27/27 PASS。
- **缺检查合同结论**：`av.parity.1168.nested-index-place-sequence` 由 `PLAN-1168`（`bf5da88f3a`）
  专为闭合 `D-1145-01`（AV/A2R 嵌套下标位置写对等）立项，仅声明 `av` / `a2py` / `a2r`；
  直接 AC 的嵌套位置与嵌套下标写由同文件 `av.parity.1082.nested-place` 与
  `av.parity.1082.nested-index-place` 覆盖，保持 `list-places.case.ad` 原契约不改动。

## Linux 类型、变体与运算符方法覆盖（PLAN-1260 SD-01，2026-12-07）

- **本批范围**：`08_types/variants.case.ad`（32 Case / 96 启用）与 `08_types/operator-methods.case.ad`
  （11 Case / 33 启用），合计 **43 Case / 129 启用 / 0 跳过**（`av` 43、`ac-direct` 43、`a2r` 43）。
- **双平台实测（冻结基面 `918cd3b173`）**：
  - Aunix `x86_64-unknown-linux-musl` 分两包实跑：**129/129 PASS / 0 FAIL / 0 SKIP**
    （`bundle-variants` 96/96 PASS、638.2 MiB、准备 77.30s、`tar | ssh` 56.72s、运行 2.56s；
    `bundle-ops` 33/33 PASS、431.3 MiB、准备 64.20s、`tar | ssh` 41.79s、运行 0.97s；`work_leftovers: []`；
    `--stage hello`/`repl`/`tests` 全部 `exit 0`）。
  - 直接 AC 路由分布：`collections: 25`、`generic: 11`（`variants` 7 + `ops` 4）、预期诊断拒绝 `7`；
    `MN-LANG-EXIT` 32 位宽退出码帧覆盖 `av.parity.1083.option-none-match`（`-1`, `posix_exit=255`）
    与 `av.parity.1083.result-family`（`-2`, `posix_exit=254`）。
  - Windows 同基面固定组（`run-wp_7naq0`）：`case-ac-language-parity`（528/528，含本批 43/43）、
    `case-a2r-language-parity`（544/544，含本批 43/43）、`case-ace-m1-typed-native-891`（12/12）全部 PASS，
    `case-av-language-parity` 含本批 43/43 全部 PASS。

## Linux 动态对象、别名与空值覆盖（PLAN-1261 SD-01，2026-12-07）

- **本批范围**：`10_dynamic/objects-null.case.ad`（42 Case / **122 启用 / 4 具名跳过**：`av` 42、`ac-direct` 38 + 4 跳过、`a2r` 42）。
  4 项 `ac-direct` 跳过全部保留原 `PLAN-1068` 合同（`mn.admit.runtime-value: invalid native collection value/layout`）：
  `legacy.15_nested_mutation.008_obj_array_element`（`D-1144-01`）、`legacy.15_nested_mutation.014_out_of_bounds_error`（`D-1144-C1`）、
  `av.parity.1084.list-object-nesting`（`D-1144-01`）与 `av.parity.1084.list-object-cycle`（`D-1144-C1`）。
- **双平台实测（冻结提交 `b34b14ca9a`）**：
  - Aunix `x86_64-unknown-linux-musl` 单包（696.8 MiB，准备 72.84s，`tar | ssh` 60.14s）实跑：**122 PASS / 0 FAIL / 4 SKIP**
    （3.25s，`work_leftovers: []`，`--stage hello`/`repl`/`tests` 全部 `exit 0`）；直接 AC 路由分布为
    `collections` 35、预期诊断拒绝 3、跳过 4；`MN-LANG-EXIT` 覆盖 `600` 退出码 3 项
    （`009_multiple_field_mutations`、`010_map_bracket_write`、`003_multiple_fields`，`posix_exit=88`）。
  - Windows 同提交固定组（`run-7tq7vpti`）：`case-ac-language-parity`（528/528，含本批 38 PASS / 4 SKIP）、
    `case-a2r-language-parity`（544/544，含本批 42/42）、`case-ace-m2-dynamic-964`（8/8）、`infra-fixed` 全部 PASS，
    `case-av-language-parity` 含本批 42/42 全部 PASS。

## Linux 模块、导入与全局初始化覆盖（PLAN-1262 SD-01，2026-12-07）

- **本批范围**：`11_modules/imports-globals.case.ad`（23 Case / **47 启用 / 13 具名跳过**：`av` 23、`ac-direct` 10 + 13 跳过、`a2r` 14 + 9 未声明）。
  - 13 项 `ac-direct` 跳过全部保留原 `PLAN-1068` 合同：4 项标量面解析/文本不支持（`D-1144-C1`：`module-global-once`、`diamond-initializer-order`、`same-module-name-in-two-packages`、`read-moved-dependency-global`）、7 项嵌套函数不可捕获外层局部/移动变量（`D-1144-01` ×6、`D-1144-C1` ×1，`Bind/source.nested-fn-no-capture`）与 2 项前向/未定义全局绑定（`D-1144-01`：`string-global-replacement`、`forward-initializer`）。
  - 9 项未声明 `a2r` 均为静态全局可变/所有权转移用例（`owned-global-move`、`read-moved-global`、`read-moved-dependency-global`、`reassign-moved-global`、`string-global-replacement`、`list-global`、`variant-global`、`closure-global`、`object-global`），按原契约不声明 A2R 静态全局对等检查。
- **双平台实测与跨批承接（冻结基面 `f5d6d73d20`）**：
  - Aunix `x86_64-unknown-linux-musl` 单包（459.3 MiB，准备 57.14s，`tar | ssh` 39.22s，清单 `20cbb385...`）实跑：**49 PASS / 0 FAIL / 14 SKIP**（3.22s，`work_leftovers: []`，`--stage hello`/`repl`/`tests` 全部 `exit 0`），其中 `11_modules` **47 PASS / 0 FAIL / 13 SKIP**（与 v2 清单 60 项逐行 1:1 一致；直接 AC `generic: 4`、预期诊断拒绝 `6`），承接复核 `av.parity.1122.legacy-global` 取得 `av`/`a2r` PASS、`ac-direct` 维持 `D-1144-C1` 跳过（owner `PLAN-1068`）。
  - Windows 同基面固定组（`run-wwlrp4yp`）：`case-ac-language-parity`（528/528，含本批 10 PASS）、`case-a2r-language-parity`（544/544，含本批 14 PASS）、`case-ace-m1-order-layout-914`（18/18）全部 PASS，`case-av-language-parity` 含本批 23/23 全部 PASS。

## Linux 借用、移动与资源所有权覆盖（PLAN-1263 SD-01，2026-12-07）

- **本批范围**：`12_ownership/borrows-moves.case.ad`（64 Case / **190 启用 / 1 具名跳过**：`av` 64、`ac-direct` 63 + 1 跳过、`a2r` 63 + 1 未声明）。
  - 1 项 `ac-direct` 跳过保留原 `PLAN-1068` 合同：`legacy.08_strings.016_heaprc_string_pool`（`D-1144-01`，`mn.unsupported.place: place element must be Copy (i32/bool)`）。
  - 1 项未声明 `a2r` 为 `legacy.14_borrow.017_str_slice_mixed`（`s.view` + `s.move` 借用冲突反例，`av` 与 `ac-direct` 验 `verify / mir.mut-conflict`、`a2py` 验 `backend / a2x.unsupported-expr`）。
- **双平台实测（冻结提交 `2ea4fc3be6`）**：
  - Aunix `x86_64-unknown-linux-musl` 分两包实跑：**190 PASS / 0 FAIL / 1 SKIP**
    （`bundle-a` 95/95 PASS、605.0 MiB、准备 68.93s、`tar | ssh` 44.73s、运行 2.44s、AC 臂 `collections: 18` + `generic: 10` + 预期诊断 `4`；
    `bundle-b` 95 PASS / 0 FAIL / 1 SKIP、611.0 MiB、准备 62.23s、`tar | ssh` 45.08s、运行 3.50s、AC 臂 `collections: 17` + `generic: 4` + `closures: 4` + 预期诊断 `6` + 跳过 `1`；
    两包去重并集与 v2 清单 191 项逐行 1:1 一致，`work_leftovers: []`，`--stage hello`/`repl`/`tests` 全部 `exit 0`）。
  - Windows 同提交固定组（`run-t7a5v7fl`）：`case-ac-language-parity`（528/528，含本批 63 PASS）、`case-a2r-language-parity`（544/544，含本批 63 PASS）、`case-ace-m1-native-resource-923`（9/9）、`infra-fixed` 全部 PASS，`case-av-language-parity` 含本批 64/64 全部 PASS。
  - 注：Windows `case-ace-m1-resource-915` 在 T-01 基线与主线存在 5 项既有的 `av/resource-run-v1 infra failure`（非本批引入）。

## Linux 错误传播与生成器清理覆盖（PLAN-1264 SD-01，2026-12-07）

- **本批范围**：`13_errors/{catch-finally,uncaught}.case.ad`（24 Case / 72 启用 / 0 跳过）+ `14_generators/yield-close.case.ad`（29 Case / 86 启用 / 1 跳过）= **53 Case / 158 启用 / 1 具名跳过**（`av` 53、`ac-direct` 52 + 1 跳过、`a2r` 53，零未声明后端）。
  - 1 项 `ac-direct` 跳过保留原 `PLAN-1068` 合同：`av.parity.1089.close-finally-once`（`D-1144-01`，`mn.unsupported.frontend: Bind/source.nested-fn-no-capture: nested fn __nested_main_values cannot capture outer local closed; nested fn items are not closures`）；另有 12 项历史 `vm-result`/`vm-stdout`/`legacy-reference`（`AV-ONLY-1078-1096`，owner `PLAN-1078`）继续保持跳过。
- **双平台实测（冻结提交 `7edcf71f4f`，零代码修改）**：
  - Aunix `x86_64-unknown-linux-musl` 分两包实跑：**158 PASS / 0 FAIL / 1 SKIP**
    （`bundle-errors` 72/72 PASS、571.84 MiB、准备 56.88s、`tar | ssh` 48.65s、运行 2.10s、清单 `31bac6ed...`；
    `bundle-generators` 86 PASS / 0 FAIL / 1 SKIP、601.74 MiB、准备 69.23s、`tar | ssh` 45.27s、运行 2.65s、清单 `b1bbdf32...`；
    两包去重并集与 v2 清单 159 项逐行 1:1 一致，`work_leftovers: []`，`--stage hello`/`repl`/`tests` 全部 `exit 0`，Neg 1 `exit 2`、Neg 2 `exit 1`）。
  - Windows 同提交固定组（`run-pku_qdqj`）：`case-ac-language-parity`（528/528 PASS）、`case-a2r-language-parity`（544/544 PASS，含本批 53 PASS）、`case-ace-m2-control-effects-965`（15/15 PASS）、`case-ace-m1-resource-events-919`（11/11 PASS）、`case-av-language-parity` 含本批 53/53 PASS（整组 624 PASS / 0 FAIL / 1 既有范围外 `py.float-args.1129.torch-lr-computed` ERROR）。

## Linux 泛型实例化与模板方法覆盖（PLAN-1265 SD-01，2026-12-07）

- **本批范围**：`15_generics/spec-methods.case.ad`（**61 Case / 183 三端启用 / 0 具名跳过**：`av` 61、`ac-direct` 61、`a2r` 61，零未声明后端；另有 3 项历史 `vm-stdout` 维持 `AV-ONLY-1078-1096` owner `PLAN-1078`）。
- **双平台实测（冻结提交 `0579c16da1`，零代码修改）**：
  - Aunix `x86_64-unknown-linux-musl` 分两包实跑：**183 PASS / 0 FAIL / 0 SKIP**
    （`bundle-a` 31 Case / 93/93 PASS、542.02 MiB、准备 63.77s、`tar | ssh` 45.71s、运行 2.39s、清单 `4696e05f...`；
    `bundle-b` 30 Case / 90/90 PASS、556.36 MiB、准备 64.89s、`tar | ssh` 42.75s、运行 2.37s、清单 `423554a4...`；
    两包去重并集与 v2 清单 183 项逐行 1:1 一致，`work_leftovers: []`，`--stage hello`/`repl`/`tests` 全部 `exit 0`，Neg 1 `exit 2`、Neg 2 `exit 1`）。
  - Windows 同提交固定组（`run-dqn1rdn7`）：`case-ac-language-parity`（528/528 PASS，含本批 61 PASS）、`case-a2r-language-parity`（544/544 PASS，含本批 61 PASS）、`case-ace-m2-generics-963`（10/10 PASS）、`case-ace-source-instances-935`（12/12 PASS）、`case-av-language-parity` 含本批 61/61 PASS（整组 624 PASS / 0 FAIL / 1 既有范围外 `py.float-args.1129.torch-lr-computed` ERROR）。

## Linux 泛型集合、Spec 分派与记录模板覆盖（PLAN-1266 SD-01，2026-12-08）

- **本批范围**：`15_generics/{list-methods,spec-dispatch,record-templates}.case.ad`（**50 Case / 147 三端启用 / 2 具名跳过**：`av` 50、`ac-direct` 47 + 2 跳过 + 1 未声明、`a2r` 50；另有 5 项历史 `vm-stdout` 维持 `AV-ONLY-1078-1096` owner `PLAN-1078`）。
  - 2 项 `ac-direct` 跳过保留原 `PLAN-1068` 合同：`av.parity.1088.filter-order-calls`（`D-1144-01`，`mn.unsupported.place: place element must be Copy (i32/bool)`）与 `av.parity.1088.dispatch-borrowed-implementation`（`D-1144-01`，`mn.admit.runtime-value: invalid native collection value/layout`）。
  - 1 项未声明 `ac-direct` 为 `av.parity.1168.closure-shared-capture-counts`（仅 `av`/`a2r`/`a2py`，`ac-direct` 闭包共享捕获不在本批范围）。
- **双平台实测（冻结提交 `fa62c8dd3d`，零代码修改）**：
  - Aunix `x86_64-unknown-linux-musl` 分两包实跑：**147 PASS / 0 FAIL / 2 SKIP**
    （`bundle-list-dispatch` 33 Case / 96 PASS / 0 FAIL / 2 SKIP、616.69 MiB、准备 68.08s、`tar | ssh` 52.01s、运行 2.89s、清单 `135d0f11...`；
    `bundle-records` 17 Case / 51 PASS / 0 FAIL / 0 SKIP、492.75 MiB、准备 60.25s、`tar | ssh` 35.69s、运行 1.64s、清单 `81edd0dc...`；
    两包去重并集与 v2 清单 149 项逐行 1:1 一致，`work_leftovers: []`，`--stage hello`/`repl`/`tests` 全部 `exit 0`，Neg 1 `exit 2`、Neg 2 `exit 1`）。
  - Windows 同提交固定组（`run-b65x_xf5`）：`case-ac-language-parity`（528/528 PASS，含本批 47 PASS / 2 SKIP）、`case-a2r-language-parity`（544/544 PASS，含本批 50 PASS）、`case-ace-m2-generics-963`（10/10 PASS）、`case-ace-m1-closures-fn-912`（13/13 PASS）、`case-av-language-parity` 含本批 50/50 PASS（整组 624 PASS / 0 FAIL / 1 既有范围外 `py.float-args.1129.torch-lr-computed` ERROR）。

## Linux 异步、任务与 Actor 调度覆盖（PLAN-1267 SD-01，2026-12-08）

- **本批范围**：`17_async/tasks-actors.case.ad`（**42 Case / 105 三端启用 / 19 具名跳过**：`av` 42、`ac-direct` 23 + 19 跳过、`a2r` 40 + 2 未声明；另有 13 项历史 `vm-stdout` 维持 `AV-ONLY-1078-1096` owner `PLAN-1078`）。
  - 19 项 `ac-direct` 跳过保留原 `PLAN-1068` 合同（`D-1144-01`/`D-1144-C1`：future/await-deferred/detach/`SchedStopping`/record-view callee/type-mismatch）。
  - 2 项未声明 `a2r` 为 `av.parity.1090.typed-handle-return` 与 `legacy.cookbook.asynchronous.002_timeout`。
  - **关闭 `D-1181-01`**：补齐 `ace-sched-runtime` 独立 Linux x86-64 裸 syscall 原语层（`libac_sched_runtime.a`）与 `linux_lang.rs` `sched` ELF 臂后，全部 23 项活跃 `ac-direct` 调度与 Actor 用例在 Aunix 原生通过。
- **双平台实测（冻结提交 `14b9f7b3cf`）**：
  - Aunix `x86_64-unknown-linux-musl` 单包实跑（`t04/bundle-async`）：**105 PASS / 0 FAIL / 19 SKIP**
    （668.16 MiB、准备 70.74s、`tar | ssh` 50.85s、运行 4.01s、清单 `ddf2a60b...`，与 v2 清单 124 项逐行 1:1 一致，`work_leftovers: []`，`--stage hello`/`repl`/`tests` 全部 `exit 0`，Neg 1 `exit 2`、Neg 2 `exit 1`）。
  - Windows 同提交固定组（`run-o66s_z_d`，227.16s）：`case-ac-language-parity`（528/528 PASS，含本批 23 PASS / 19 SKIP）、`case-a2r-language-parity`（544/544 PASS，含本批 40 PASS）、`case-ace-m2-scheduler-968`（11/11 PASS）、`infra-fixed` PASS、`case-av-language-parity` 含本批 42/42 PASS（整组 624 PASS / 0 FAIL / 1 既有范围外 `py.float-args.1129.torch-lr-computed` ERROR）；`ace-native --lib` 42/42 PASS。

## Linux 编译期、属性与普通语言组合覆盖（PLAN-1268 SD-01，2026-12-08）

- **本批范围**：`16_comptime/evaluation-macros.case.ad`（21 Case）、`18_metadata/attributes.case.ad`（18 Case）、`18_metadata/legacy-permission-values.case.ad`（2 仅旧 VM Case）、`21_composition/ordinary-projects.case.ad`（3 Case）与 `21_composition/control-effects.case.ad`（1 Case）= **45 Case / 124 三端启用 / 5 具名跳过 / 2 仅旧 VM**（`av` 43、`ac-direct` 38 + 5 跳过、`a2r` 43；另有 2 仅旧 VM 与历史 `vm-result`/`vm-stdout` 共 46 项维持 `AV-ONLY-1078-1096` owner `PLAN-1078`）。
  - 5 项 `ac-direct` 跳过全部保留原 `PLAN-1068` 合同：`av.parity.1091.readonly-module-value`（`D-1144-C1`，`Text/source.unsupported`）、`av.parity.1092.singleton-task-reuses-mailbox`（`D-1144-01`，`lower.sched-singleton`）、`av.parity.1092.async-attribute-keeps-future-effect`（`D-1144-01`，`__sched_future_0`）、`av.parity.1095.task-language-composition`（`D-1144-01`，`__sched_port_Q`）、`av.parity.1096.combined-acceptance`（`D-1144-01`，`mir.profile-type Dyn`）。
  - 2 项仅旧 VM 用例（`legacy.20_permission.001_scalar_mode`、`legacy.20_permission.002_ext_policy`）仅声明 `vm-stdout`（`adapter = avm`、`AV-ONLY-1078-1096`），Linux ACE 三端验证器不含旧 `avm` 阶段，在 Windows 通过 `crates/auto-lang/src/tests/vm_file_tests.rs`（`test_20_permission_001_scalar_mode` / `test_20_permission_002_ext_policy`）实跑 2/2 PASS。
- **双平台实测（冻结提交 `e10e196edb`，零代码修改）**：
  - Aunix `x86_64-unknown-linux-musl` 分两包实跑：**124 PASS / 0 FAIL / 5 SKIP**
    （`bundle-ctfe-meta` 39 Case / 114 PASS / 0 FAIL / 3 SKIP、553.54 MiB、准备 56.66s、`tar | ssh` 36.03s、运行 3.086s、清单 `3bc03236...`；
    `bundle-composition` 4 Case / 10 PASS / 0 FAIL / 2 SKIP、434.09 MiB、准备 46.68s、`tar | ssh` 29.14s、运行 0.614s、清单 `e622a1d2...`；
    两包去重并集与 v2 清单 129 项三端检查逐行 1:1 一致，`work_leftovers: []`，`--stage hello`/`repl`/`tests` 全部 `exit 0`，种子包 `V-01..V-04` 9 PASS / 0 FAIL / 3 SKIP、Neg 1 `exit 2`、Neg 2 `exit 1`）。
  - Windows 同基面固定组（242.56s）：`case-ac-language-parity`（528/528 PASS，含本批 38 PASS / 8 SKIP）、`case-a2r-language-parity`（544/544 PASS，含本批 43 PASS / 8 SKIP）、`ace-comptime`（136 项 PASS）、`case-ace-source-cte-936`（14/14 PASS）、`case-ace-m2-control-effects-965`（15/15 PASS）、`case-av-language-parity` 含本批 43/43 PASS（整组 623 PASS / 8 SKIP / 2 范围外既有 torch ERROR：`py.float-args.1129.torch-lr-computed`、`py.reflected.1137.torch-both-sides`）；`cargo test -p auto-lang --lib tests::vm_file_tests::test_20_permission_ -- --ignored` 2/2 PASS。
- **核心普通语言跨批收口**：至此 `PLAN-1181`、`PLAN-1251` 及 `PLAN-1258..1268` 普通语言核心全族（`01_controls`..`18_metadata` + `21_composition` + `22_domain` + `23_stdlib`）已在 Windows 与 Aunix 双平台全部闭合；剩余 4 批专项为 `PLAN-1269`（旧标准库 54 仅旧 VM）、`PLAN-1270`（Python 上下文 25 Case）、`PLAN-1271`（Python 数值/第三方库 45 Case）与 `PLAN-1272`（`19_ffi` + 全语料总收口 19 Case）。

## Linux 旧标准库兼容与 CSV 承接覆盖（PLAN-1269 SD-01，2026-12-08）

- **本批范围与契约边界**：
  - `23_stdlib/legacy-native-library.case.ad`（**54 仅旧 VM Case**：上半 27 `legacy.18_ffi.001_file_exists`..`031_str_starts_ends` + 下半 27 `032_char_is_alpha`..`058_read_text_range`）：声明 **0** 项 `av`/`ac-direct`/`a2r` 检查，全部 54 项仅含 `#ignore`d `vm-stdout`/`vm-result`（`AV-ONLY-1078-1096`，owner `PLAN-1078`）；Linux `ace_linux_suite.py` 不含旧 `avm` 阶段。
  - Windows `crates/auto-lang/src/tests/vm_file_tests.rs`（`cargo test -p auto-lang --lib tests::vm_file_tests::test_18_ffi_ -- --ignored`）：诚实实跑 **29 PASS / 25 既有 `#[ignore]` 旧 VM 漂移**（上半 13/27、下半 16/27；21 项布尔 `1`/`0` vs `true`/`false` 文本漂移、1 项 `019_math_abs_f` 浮点格式漂移、2 项 `038`/`042` 旧 JSON shim 漂移、1 项 `058_read_text_range` UTF-8 字节/字符范围漂移），均属主线既有 `#[ignore]` 漂移而非 Linux 回归。
  - 跨批承接 `av.parity.1124.csv-rfc4180`（`23_stdlib/json-csv.case.ad`）：保持 `av` + `a2r` 启用、`ac-direct` 维持 `D-1144-01` 具名跳过（`mn.admit.runtime-value: invalid native collection value/layout`，owner `PLAN-1068`）。
- **双平台实测（冻结基面 `121c7f7142`，零代码修改）**：
  - Aunix `av.parity.1124.csv-rfc4180` 语言包（`t02/bundle-csv`：412.72 MiB / 432,765,971 B，准备 179.46s，`tar | ssh` 23.4s，清单 `1bd3018b...`）：**2 PASS / 0 FAIL / 1 SKIP**（0.529s，`work_leftovers: []`），Neg 1 `exit 2`、Neg 2 `exit 1`。
  - Aunix `PLAN-1063` 路径 `--stage stdlib` 实跑复验（`t03/bundle-stdlib`：342.71 MiB / 359,359,802 B，准备 378.86s，`tar | ssh` 25.7s，清单 `ac35a921...`）：**13 PASS / 0 FAIL**（77.649s，`work_leftovers: []`，覆盖 `std1269_file_fs` 四端含 `ac-direct`、`std1269_text_char_math` 三端、`std1269_core_math_ac` 三端、`std1269_json_data` 三端）；`--stage hello`/`repl`/`tests` 全部 `exit 0`；与 [PLAN-1063](../../plans/archive/1063-ace-stdlib-linux-deferred-validation.md) 已交 `130/130 PASS` 实证一致。
  - Windows 同基面固定组（332.24s）：`ace-stdlib` PASS、`ace-abi` PASS、`case-ac-language-parity`（528/528 PASS）、`case-a2r-language-parity`（544/544 PASS）、`case-av-language-parity`（625/625 PASS，`av.parity.1124.csv-rfc4180` PASS）。

## Linux Python 调用、上下文与值桥接覆盖（PLAN-1270 SD-01，2026-12-08）

- **本批范围与契约边界**：
  - `20_script/python-context.case.ad`（14 Case：16 启用 / 13 跳过）+ `20_script/python-mixed.case.ad`（11 Case：15 启用 / 9 跳过）= **25 Case / 31 三端启用 / 22 具名跳过 / 0 仅旧 VM Case**（`av` 25、`ac-direct` 3 + 22 跳过、`a2r` 3；另有 25 项 `a2py` 检查归属独立 A2PY 计划）。
  - 22 项 `ac-direct` 具名跳过全部保留原 `PLAN-1164` 合同（`AC-SCOPE-PYTHON`，Python foreign provider `use.py` 超出直接原生 AC 范围，由 AV 与 A2PY 车道承接）。
- **双平台实测（冻结代码提交 `49d83f4541`）**：
  - Aunix 运行时基线：`PY_ENV=/nix/store/qkjn8a7px0sblbv1x3p7i1gf9q757p6q-python3-3.13.15-env`（`NIX_PATH=nixpkgs=/nix/store/vygrvdb4kblx4vhvhp7j3jvzskx4pnzk-source`，CPython `3.13.15` + `numpy` `2.4.4`）；独立 Aunix Python 预言机探测（`V-01..V-03` 及 `np.array` `len` 分派）通过（`ORACLE_PROBES_OK`）。
  - Aunix `x86_64-unknown-linux-gnu` `av-worker-gnu` + `providers/py/out/libpy_bridge.so`（`dlopen`）+ `ac-direct`/`a2r` 静态 musl ELF 分两包实跑：**31 PASS / 0 FAIL / 22 SKIP**
    （`bundle-py-context` 14 Case / 16 PASS / 0 FAIL / 13 SKIP、555.74 MiB、准备 97.42s、`tar | ssh` 35.59s、运行 2.738s、清单 `409675e9...`；
    `bundle-py-mixed-frozen` 11 Case / 15 PASS / 0 FAIL / 9 SKIP、555.84 MiB / 582,844,297 B、准备 59.67s、`tar | ssh` 35.46s、运行 2.135s、清单 `1ff65ac6...`；
    两包去重并集与 v2 清单 53 项三端检查逐行 1:1 一致，`work_leftovers: []`；`--stage hello` 4/4 `0.310s`、`--stage repl` 2/2 `0.585s`、`--stage tests` 11+2 `4.170s` 全部 `exit 0`；Neg 1 `exit 2`、Neg 2 `exit 1`）。
  - Windows 同冻结提交固定组：`ace-python`（4.05s）、`case-ac-language-parity`（87.40s）、`case-a2r-language-parity`（62.62s）、`infra-fixed`（12.10s）全部 PASS；`case-av-language-parity` 本批 **25/25 PASS**（整组 624 PASS / 348 SKIP / 1724 NOT_RUN / 1 既有范围外 `PLAN-1271` torch ERROR：`py.float-args.1129.torch-lr-computed`）；`auto-bindgen` 18/18 PASS；`auto-lang-core` `test_cases::inventory` 7/7 PASS；`scripts/tests/test_fixed_groups.py -k linux_language` 7/7 PASS。

## Linux Python 数值、切片与第三方库覆盖（PLAN-1271 SD-01，2026-12-08）

- **本批范围与契约边界**：
  - `20_script/python-libraries.case.ad`（3 Case）+ `20_script/python-slicing.case.ad`（7 Case）+ `20_script/python-float-args.case.ad`（14 Case）+ `20_script/python-operators.case.ad`（2 Case）+ `20_script/python-reflected-arithmetic.case.ad`（19 Case，含 17 项 `import-module: "ace-m2/python-1137/pyops_1137.py"`）= **45 Case / 45 启用 / 45 具名跳过 / 0 仅旧 VM Case**（`av` 45、`ac-direct` 0 + 45 跳过、`a2r` 0；另有 45 项 `a2py` 检查归属独立 A2PY 计划）。
  - 45 项 `ac-direct` 具名跳过全部保留原 `PLAN-1164` 合同（`AC-SCOPE-PYTHON`，Python foreign provider `use.py` 超出直接原生 AC 范围，由 AV 与 A2PY 车道承接）。
- **跨 OS 科学证据与双平台实测（冻结代码提交 `c797596eea`）**：
  - Aunix 纯签名 Nix 运行时：`PY314_ENV=/nix/store/sz12db08vzcrgll5va9gh6v9kgzgp97w-python3-3.14.7-env`（`NIX_PATH=nixpkgs=/nix/store/vygrvdb4kblx4vhvhp7j3jvzskx4pnzk-source`，CPython `3.14.7` + `numpy` `2.4.4` + `torch` `2.11.0` CPU、`cuda: False`、冷导入 `0.74s`、暖重导入 `2e-06s`）。CPython `3.14.7` 原生匹配 5 项 `math.sqrt(-x)` 异常文本（`expected a nonnegative input, got -4.0`）。
  - 对 `py.float-args.1129.torch-lr-computed`，Aunix 独立对照实测证明 Nix `torch 2.11.0` 与官方 Linux CPU wheel `torch-2.14.0+cpu-cp314-cp314-manylinux_2_28_x86_64.whl`（SHA-256 `f152f41dc5dc462afe0de780e451ebb47ea8b4451f8f919f9537aa8e2cbe1d7e`）的 `float_args_ref.py 340-torch-lr-computed` 输出完全一致，首步 `loss0 = 0.23702012`（`0x3e72b567`），与 Windows MSVC `torch 2.14.0+cpu`（`0.2370201` / `0x3e72b566`）存在正好 1 ULP 的上游 IEEE-754 `f32` 跨 OS 归约差；Linux 判定器实跑本机独立参考并与静态 oracle 核对 1-ULP 边界，100% 字节一致。
  - Aunix `x86_64-unknown-linux-gnu` `av-worker-gnu` + `providers/py/out/libpy_bridge.so`（CPython 3.14 `dlopen`）分两包实跑：**45 PASS / 0 FAIL / 45 SKIP**
    （`bundle-a` 24 Case / 24 PASS / 0 FAIL / 24 SKIP、547.93 MiB / 574,548,868 B、准备 81.90s、`tar | ssh` 34.73s、运行 10.233s、清单 `79cf0975...`；
    `bundle-b` 21 Case / 21 PASS / 0 FAIL / 21 SKIP、548.12 MiB / 574,743,952 B、准备 84.72s、`tar | ssh` 33.48s、运行 8.093s、清单 `4f71c4ee...`；
    两包去重并集与 v2 清单 90 项三端格逐行 1:1 一致，`work_leftovers: []`；`t02/bundle-seeds` `V-01..V-03` 3 PASS / 0 FAIL / 3 SKIP、`1.655s`；`--stage hello` 4/4 `0.545s`、`--stage repl` 2/2 `0.560s`、`--stage tests` 11+2 `4.092s` 全部 `exit 0`；Neg 1 `exit 2`、Neg 2 `exit 1`）。
  - Windows 同冻结提交固定组：`ace-python`、`case-ac-language-parity`、`case-a2r-language-parity`、`infra-fixed` 全部 PASS；`case-av-language-parity` 本批 **44/45 PASS**（唯一非通过为既有 Windows `torch` `infra failure`：`py.float-args.1129.torch-lr-computed`，整组 624 PASS / 348 SKIP / 1724 NOT_RUN / 1 ERROR）；`auto-lang-core` `test_cases::inventory` 7/7 PASS；`scripts/tests/test_fixed_groups.py -k linux_language` 9/9 PASS。

## Linux Rust/C FFI 覆盖与普通语言语料总收口（PLAN-1272 SD-01，2026-12-08）

- **本批范围与旧 VM FFI 对账**：
  - `19_ffi/imports-callbacks.case.ad`（5 Case / **13 三端启用 / 0 跳过**：`av` 5、`ac-direct` 5、`a2r` 3）+ `19_ffi/legacy-foreign-imports.case.ad`（14 仅旧 VM Case，声明 0 项三端检查）= **19 Case / 13 三端启用 / 0 跳过 / 14 仅旧 VM Case**。
  - Windows 旧 VM FFI 审计：`cargo test -p auto-lang --lib tests::vm_file_tests::test_19_rust_std_` **10/10 PASS**（3.22s）；`test_20_rust_ffi_001_serde_json -- --ignored` 为既有 `#[ignore]` 端到端 Rust FFI shim 未通过项；`17_cffi`（`001_strlen`/`002_math`/`003_string`）3 项 `vm-smoke` 维持 `#ignore`（`AV-ONLY-1078-1096`，owner `PLAN-1078`）。
- **双平台实测（冻结代码提交 `72d8fd62f6`）**：
  - Aunix `t04/bundle-ffi`（清单 `d3720f9b...`）：**13 PASS / 0 FAIL / 0 SKIP**（`av` 5/5、`ac-direct` 5/5、`a2r` 3/3，与 `t01/ledger-19-ffi.json` 逐格 1:1 `exact_match: true`，`work_leftovers: []`）；`--stage hello`/`--stage repl`/`--stage tests` 全部 `exit 0`；Neg 1（错清单摘要）`exit 2`；Neg 2（`av.parity.1093.rust-length-not-strlen` oracle `expect.exit=999999`）`exit 1`。
  - Windows 同冻结提交固定组：`auto-bindgen` 18/18 PASS、`ace-abi` 401/401 PASS（`abi_worker_concurrent_gc_same_store` 并发负载重放 PASS）、`case-ace-m2-f0-rust-967` PASS、`ace-foreign-contract` PASS、`case-ac-language-parity` PASS、`case-a2r-language-parity` PASS、`infra-fixed` PASS、`case-av-language-parity` 本批 **5/5 PASS**（整组 624 PASS / 0 FAIL / 348 SKIP / 1 既有范围外 Windows `torch` ERROR：`py.float-args.1129.torch-lr-computed`）、`auto-lang-core --lib test_cases::inventory` 7/7 PASS、`ace-native --lib` 42/42 PASS、`scripts/tests/test_fixed_groups.py -k linux_language` 9/9 PASS。
- **全语言语料总收口总账（`language.suite.ad` SHA-256 `4c051302434046d5ae08527cf8d90d4fd0f48ae2ba3512206ec9e348f5447fe1`，44 份 canonical 作者文件，0 未归属）**：
  - **总计**：**715 Case** / **1,812 项三端检查**（**1,697 RUN** + **115 SKIP**，均保留原合同 owner） / **70 个仅旧 VM Case**（`18_metadata` 2、`23_stdlib` 54、`19_ffi` 14）。
  - **覆盖批次**：`PLAN-1181`（首批）+ `PLAN-1251`（A 批）+ `PLAN-1258..1272`（全部 15 批）双平台全部闭合，完成面向 Iced/wgpu 与 AGE 的语言及 Rust/C FFI 双平台签章。来源见 [PLAN-1272](../../plans/archive/1272-ace-linux-language-ffi-closeout.md)。

## M3 Wave 2 A04a 增量（PLAN-1354，2026-12-16）

- **单端检查补齐（23 Case / 43 项）**：
  - `01_controls/loops-conditions.case.ad`（`090`..`130`，5 Case）、`02_basics/syntax-bindings.case.ad`（`120`..`210`，10 Case）、`03_numbers/overflow-traps.case.ad`（`160`..`190`，4 Case）、`05_calls/named-arguments.case.ad`（`230`，1 Case）在保留原 `id`、`### Auto` 与 `### Probe ac-direct` 不变的前提下补齐独立 `### Probe av` 与 `### Probe a2r`（+40 启用检查）；各端按真实诊断与陷阱命名（如 `200-entry-missing` 在 AV 为 `verify/lower`、在 A2R 为 `backend/a2x.entry`；`180`/`190` 除零陷阱在 AV 为 `av.trap.div-by-zero`、在 A2R 为 `trap:DivByZero`）。
  - `07_collections/list-places.case.ad`（`av.parity.1168.nested-index-place-sequence`，`exit: 78`）、`17_async/tasks-actors.case.ad`（`av.parity.1090.wait-chain-interleave`，`exit: 42` + stdout `before`/`other`/`after`/`42`）与 `15_generics/list-methods.case.ad`（`av.parity.1168.closure-shared-capture-counts`）补入 `### Probe ac-direct`（+3 启用检查）；其中 `1168.closure-shared-capture-counts` 按 [native-closures-source.md](../auto-ac/native-closures-source.md) §5.1 有限原生闭包合同具名断言 `typecheck/mn.unsupported.capture`（非 `#ignore`）。
- **定长数组 `[N]T` 落地与旧例修正（`07_collections/array-type-syntax.case.ad`）**：
  - 保留 `av.parity.1346.length-prefix-stays-rejected` 原 ID 与源码字节，四端预期由陈旧 `parse/source.unsupported` 更新为 live 实跑通过（`av`/`ac-direct` `exit: 1`、`a2py`/`a2r` `exit: 0` + `value:1`）。
  - 同文件追加 8 个同源 `av.parity.1348.*` 正反例（`120`..`190`，4 端各 +8 = +32 启用检查）：写/零长 `16`、传参拷贝 `193`、二维整行替换 `673`、混维 `2680`、只读切片 `250`，以及 `resolve/source.array-length`（短字面量）、`resolve/source.array-size`（`.push` 改长）与运行期等长越界 `a[3]` 陷阱（AV `av.trap.list-index`、AC `mn.trap.list-index`、A2R/A2Py `trap:ListIndex`）；A2C 拒绝与 `1346.move-then-read-rejected` A2R 仍归后继 `PLAN-1359`/`PLAN-1360`。
- **更新后 `language.suite.ad` 规模**：**745 Case** / **2,859 条声明检查**（`av` 677 RUN、`ac-direct` 562 RUN + 115 SKIP、`a2r` 593 RUN、`a2py` 652 RUN + 2 SKIP；其余为历史仅 VM/Gen1 声明）。

## M3 Wave 2 A04b 增量（PLAN-1358，2026-12-16）

- **基础表达式、数值宽度、浮点与 Unicode 边界（+19 Case / +57 条 RUN 检查）**：
  - `02_basics/expressions.case.ad`（`120`..`140`，3 Case）与 `01_controls/branches-loops.case.ad`（`085`，1 Case）：优先级/一元负号与注释/字符串字面量（`79`）、实参/二元运算严格从左到右求值序（`L/R/A/B/C`）、短路右臂 0/1 次计数及循环计数、进制带小数点 `0x1F.5` parse/`source.literal-range`。
  - `03_numbers/literals-conversions.case.ad`（`060`..`080`，3 Case）与 `03_numbers/overflow-traps.case.ad`（`200`..`250`，6 Case）：覆盖全部六种整数宽度（`i8`/`u8`=`byte`/`i32`=`int`/`u32`=`uint`/`i64`/`u64`）上下界、超 2⁵³ 精确 `i64` 差、负除法/余数截断方向与跨宽转换；暴露并保留混宽 `resolve/source.type-mismatch` 与超宽 `parse/source.literal-range`，运行期窄位加减溢出与 `MIN/-1` 除法/余数陷阱（为避免跨调用返回 `I8`/`U8`/`U32` 触及 `mn` data/owned helper 返回 ABI 边界，三则窄位运行期陷阱在 helper 内经 `.as(T)` 计算后以 `int` 返回）。
  - 新增 `03_numbers/float-boundaries.case.ad`（`010`..`050`，5 Case；纳入 `language.suite.ad`）：`x % ±0.0` 无序 NaN、`-0.0 == 0.0`、`(-0.9).as(int)==0` 与 `f64→f32` ties-to-even（精确半程 1+2⁻²⁴→1、1+2⁻²³>1），`x / ±0.0` 除零陷阱（`av.trap.div-by-zero` / `trap:DivByZero`），NaN 转整陷阱（AV `av.trap.float-to-int` / AC `70` / A2R `trap:InvalidScalar`），以及有限 `f64→f32` 缩窄溢出陷阱（AV `av.trap.float-overflow` / AC `70` / A2R `trap:Overflow`）。公共语料值与比较边界与 AV Rust 位型直测（[plan1079_language_semantics.rs](../../../crates/av/tests/cases/plan1079_language_semantics.rs) 对 `-0.0` 符号位 `to_bits` 与 ties-to-even）严格分列，不交叉冒充观测。
  - `04_text/interpolation-unicode.case.ad`（`050`，1 Case）：空串零长度、嵌入 NUL 后尾字节 `"A中😀\0Z"`（5 标量 / 10 UTF-8 字节）、预组合 `\u{e9}` 与组合序列 `e\u{301}`、非 BMP `\u{1d11e}`（1 标量 / 4 字节）及 3 参数 FStr 源序求值。
- **原生实现修复（`crates/native`）**：补正 `f64→f32` 缩窄有限溢出检查（共享 `lower::guarded_fdemote` 接入 `lower.rs`、`closures_lower.rs`、`collections_lower.rs`），消除有限 `f64` 转 `f32` 得 `±inf` 时原生 `ac-direct` 静默返回 `0` 的违约，并补入 `numeric_codegen_tier::mn_numeric_float_and_conv_edges`。
- **更新后 `language.suite.ad` 规模**：**47 份 canonical 文件 / 764 Case / 2,916 条声明检查**（`av` 696 RUN、`ac-direct` 581 RUN + 115 SKIP、`a2r` 612 RUN、`a2py` 652 RUN + 2 SKIP）。

## M3 Wave 2 A04c 增量（PLAN-1359，2026-12-16）

- **定长字面量 `push`、切片边界、Store 恢复、AGE 诊断与 A2C 受控拒绝（+8 Case / +32 条 RUN 检查）**：
  - `07_collections/array-type-syntax.case.ad`（`200`..`240`，5 Case）：`av.parity.1359.fixed-array-push-literal-move`（`[][3]int.push([mark(1,1),...].move)` 从左到右单次求值并与局部 `.move` 等价，四端 `221`）、`fixed-array-push-literal-without-move-rejected`（`resolve/source.move-required`，禁止无 `.move` 隐式转移）、`fixed-array-push-short-literal-rejected` 与 `fixed-array-push-long-literal-rejected`（`resolve/source.array-length`）及 `fixed-array-push-dynamic-list-rejected`（`resolve/source.array-convert`，禁止动态 `[]T` 隐式转定长）。内部同步补入 `plan1359_fixed_array_push_literal.rs` 验证嵌套 `[][2][2]int` 与动态 `[][]int` 异长可变行不受影响。
  - `07_collections/array-slice.case.ad`（`110`..`130`，3 Case）：`slice-empty-end-and-index-loop`（空切片 `slice(2,2)`、末端切片 `slice(4,4)` 及 `[]int`/`[4]int` 上合法 `for i < s.len()` 下标遍历，四端 `59`）、`slice-reversed-bounds-trap`（`slice(3,1)` 运行期陷阱：`av.trap.list-index` / `mn.trap.list-index` / `trap:ListIndex`）、`slice-for-in-rejected`（`for x in s` 保持 `resolve/source.slice-escape` 具名拒绝，不误标为已开放直接迭代）。
  - **路径隔离、AGE、AV Store 与 A2C 专测**：[plan1348_arrays_a2r.rs](../../../crates/a2x-rust/tests/plan1348_arrays_a2r.rs)、[plan1348_arrays_a2py.rs](../../../crates/a2x-python/tests/plan1348_arrays_a2py.rs)、[plan1348_arrays_native.rs](../../../crates/native/tests/cases/plan1348_arrays_native.rs) 隔离为独立 RAII 临时目录（零引用 `plan-1348/`）；AGE [widget_runtime.rs](../../../crates/core/src/source/age_package/widget_runtime.rs) 与 [plan1348_age_fixed_model.rs](../../../crates/core/tests/cases/plan1348_age_fixed_model.rs) 使 `insert`/`remove` 统一报 `source.array-size`（无关非法 handler 仍报 `source.age.widget-runtime-handler`）；`store.rs` `store::tests` 与 [plan1359_fixed_array_store_recovery.rs](../../../crates/av/tests/cases/plan1359_fixed_array_store_recovery.rs) 实证重索引消费恢复、坏长回滚与路由会话持久；[plan1359_fixed_array_reject.rs](../../../crates/a2x-c/tests/plan1359_fixed_array_reject.rs) 实证 A2C `Family::Collections` 对 `[N]T` 具名拒 `a2x.unsupported-type` 且同族动态列表对照产非空 C 片段。
- **更新后 `language.suite.ad` 规模**：**47 份 canonical 文件 / 772 Case / 2,948 条声明检查**（`av` 704 RUN、`ac-direct` 589 RUN + 115 SKIP、`a2r` 620 RUN、`a2py` 660 RUN + 2 SKIP）。


## PLAN-1376 Windows x64 同候选复验（2026-12-18）

本次只补 Windows x64 同候选观测，不新增或修改 Case/check/oracle，也不改变端选择、迁移义务或边界承诺。候选 `9dc0f8c675` 的同一套件仍为 **47 文件 / 821 Case / 3104 声明检查**（AV 753 RUN、直接 AC 636 RUN+117 SKIP、A2R 670 RUN、A2PY 668 RUN+2 SKIP、Gen1 29；其他声明和相邻视图不因本表追加）。`language.suite.ad` SHA-256 `939069704eed…66cc` 与 1375 同版，记录表除外语料字节未改。

- Windows 实测：AV 753 应跑得 752 PASS +1 ERROR（`py.float-args.1129.torch-lr-computed` 的既有 `av.resource.execution-wall`，隔离重放 PASS；原组 FAIL 保留）；直接 AC 636/636 PASS；A2R 670/670 PASS；348 条声明跳过保持，不按组重复累计。标准库 `ace-stdlib` 2/2、`ace-stdlib-full` 23/23（首跑缺 provider DLL 的 2 红保留，补 providers 后同源态重跑全绿）；`plan1369_` 4/4，`ace-av` 2624、`ace-abi`454 以及 A08 并集七组全部 PASS。
- 实际 PE `mn8-out-16648.exe`（2560B，SHA `d441270d…b428`）为 Windows x64 PE32+（COFF `0x8664` / optional `0x20b`），退出14；AArch64/ELF同 exit14 副本被平台校验报 8 项错配。以上仅 Windows x64；Linux/AArch64/Spark、16平台、Gen2/Gen3 未执行；D-1346-01、D-1361-01、D-1375-01、D-1375-02 保留 OPEN。原 `11_modules` 69 格（47 RUN/13 AC SKIP/9 A2R UNDECLARED）与迁移表/旧 ID 义务未改。证据交接见 PLAN-1376 §9 与 T-05 JSON。
