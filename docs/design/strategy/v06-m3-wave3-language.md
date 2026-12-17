# v0.6 M3 · Wave 3 语言线实施路线

2026-12-17 · r4 · [M3 总表](v06-m3-delivery-roadmap.md#wave-3) · [W3 联合排期与下游输入](v06-m3-wave3.md#language) · [Design 78 §9](../78-v06-aace-and-product-architecture.md#m3-wave3-language) · [上一波](v06-m3-wave2.md#language)

**进度**　2026-12-17：**Wave 3 语言线 8/8 全部已交付归档**——A06a（1362，交付 `8dba699e55` / 合入 `2ca8446686`）、A06b（1363，交付 `c3dffdbd20` / 合入 `44ef4ac473`）、A06c（1364，交付 `fcaae470f6` / 合入 `936b871867`）、A06d（1365，交付 `81242f3fda` / 合入 `d8b7f4774c`）、A07a（1366，交付 `52bf4d40bf` / 合入 `13806d3e0f`）、A07b（1367，交付 `7e85c42a02` / 合入 `30fced07f9`）、A07c（1368，交付 `48efc88777` / 合入 `7fdf01cae9`）与 A07d（1369，交付 `b7ee185bbf` / 合入 `607ec937fa`）；规范 [language-parity](../../specs/auto-av/language-parity.md)、[closure-environments](../../specs/auto-av/closure-environments.md)、[source-query-integration](../../specs/auto-cte/source-query-integration.md)、[m2-stdlib-data](../../specs/ace-migration/m2-stdlib-data.md)、[m2-stdlib-io](../../specs/ace-migration/m2-stdlib-io.md)、[m2-stdlib-network](../../specs/ace-migration/m2-stdlib-network.md) 与 [语言矩阵](../../specs/auto-test-case/language-feature-matrix.md) 已同步。外仓余下 B06、B07、D04、C02、C03 按各仓依赖推进；语言单项通过不签收应用、镜像或 M3。

## 1. 拆分依据

普通函数先决定名称和签名，再绑定实参、具体化类型、捕获环境。签名推导和递归要一起验证收敛。默认参数和高阶闭包都要区分调用者、被调者及实际执行次数。泛型需要观察具体实例与方法身份。编译期执行另有能力和预算，能在单独的服务边界验证。

多文件工程先解析包和声明，再按依赖初始化并管理全局状态。前者在绑定时就可能失败，后者需要观察真实程序代。数据编解码可在同源程序中比较。文件和网络还要核磁盘、对端和异常退出，分开安排测试环境。八案各自完成修复、负控、独立复审和交接，不另设只统计数量的计划。

| 代号 | 正式计划 | 主责范围 | 阶段交接 |
|---|---|---|---|
| <a id="a06a"></a>A06a · ✅ 已归档 | [1362 作用域、返回推导与递归](../../plans/archive/1362-m3-scope-return-and-recursion.md)（交付 `8dba699e55` / 合入 `2ca8446686`） | `infer.rs` 的签名、脚本入口与递归对照；三端 14 新 Case/42 RUN 与 HIR/首诊断言 | 已交签名稳定对照给 1363、1364 |
| <a id="a06b"></a>A06b · ✅ 已归档 | [1363 默认实参与高阶闭包](../../plans/archive/1363-m3-call-defaults-and-closures.md)（交付 `c3dffdbd20` / 合入 `44ef4ac473`） | `resolve.rs` 的实参补位、调用求值次数/顺序与高阶捕获生命周期；A2R Shared 多闭包共享单元 | 已交 A08 可复用的同步/共享捕获样本与具名边界 |
| <a id="a06c"></a>A06c · ✅ 已归档 | [1364 泛型约束组合与分派](../../plans/archive/1364-m3-generic-constraint-composition.md)（交付 `fcaae470f6` / 合入 `936b871867`） | `cst/project.rs` 记录模板 bound 完整 `spec_memberships` 闭包；多形参单槽、多遵从、实例身份/显式分派与暖冷/包键隔离 | 已交 A08 约束组合与显式分派样本、A09 三端正反对照（9 新 Case/27 RUN） |
| <a id="a06d"></a>A06d · ✅ 已归档 | [1365 编译期错误与预算](../../plans/archive/1365-m3-comptime-diagnostics-and-budgets.md)（交付 `81242f3fda` / 合入 `d8b7f4774c`） | 装配选择隔离、CT 求值/替换、能力撤销/恢复、UTF-8 偏移定位、五类预算/域诊断与 A→E 重试（`16_comptime` +5 例共 26 例） | 已交最小复现与 `Stage::Bind`/`resolve` 对照给 A09 |
| <a id="a07a"></a>A07a · ✅ 已归档 | [1366 包身份与可见性](../../plans/archive/1366-m3-package-identity-and-visibility.md)（交付 `52bf4d40bf` / 合入 `13806d3e0f`） | 包键、私有和间接重导出归因、双元素类型、显式 `[]byte` 定型、公开 spec 与 `D-1347-01/02` 结案 | 已交 `unit_key`/`fn_symbol` 包键与工程复现样本给 1364、1367、1368 |
| <a id="a07b"></a>A07b · ✅ 已归档 | [1367 全局初始化与所有权](../../plans/archive/1367-m3-global-initialization-and-ownership.md)（交付 `7e85c42a02` / 合入 `30fced07f9`） | 初始化顺序、钻石去重、失败零泄漏回滚、冷恢复、移动陷阱与 69 格/1262 适用性台账 | 已交失败回滚与回填最小复现给 A08、69 格与 `1122` 边界表给 A09 |
| <a id="a07c"></a>A07c · ✅ 已归档 | [1368 公开标准库与 JSON、CSV](../../plans/archive/1368-m3-stdlib-surface-and-json-csv.md)（交付 `48efc88777` / 合入 `7fdf01cae9`） | `stdlib.rs` `139` 项 + `adapter.rs` `2` 项嫁接双向对账、3 项清单负控、`54` 旧 ID 守恒、`json-csv.case.ad` 11 例四端全过与 UTF-8 字节预算/恢复 | 已交三行模块清单给 1369、覆盖差集与 `D-1368-01` 给 A08/A09 |
| <a id="a07d"></a>A07d · ✅ 已归档 | [1369 文件和网络的平台行为](../../plans/archive/1369-m3-stdlib-file-and-network-parity.md)（交付 `b7ee185bbf` / 合入 `607ec937fa`） | Windows AV/AC PE/A2R/A2PY 四端文件 NUL 6B 回读、empty vs missing、`replace_atomic` 保旧、回环 HTTP 9 场景与 `host.unauthorized` 恢复 | 已向 A09 与平台负责人交四端实证与 Linux/WSL 排除口径（语言区 8/8 全部已闭合归档） |

## 2. 按交接结果安排余下六案

接手时先读[执行指南](../../guides/m3-wave3-language-execution.md)与对应计划 §5、§6。1362 的签名和递归、1363 的默认参数和共享捕获已交付。计划在执行时沿用原树和已完成证据，尚未实施的计划按下表分批进入。

| 计划 | 第一项独立工作 | 等到什么再做下一步 | 交出去的结果 |
|---|---|---|---|
| 1364 · ✅ 已归档 | 多形参单槽/多遵从/继承 bound 与逐项缺失反例全部闭合；实现 `fcaae470f6` / 合入 `936b871867` | 独立复审 final pass；三端 27/27 PASS、AV 全组 741/741 重放 PASS，原负控/具名债务与排除保留 | 约束组合、实例身份/缓存隔离与显式分派记录已交下游 |
| 1366 · ✅ 已归档 | 同名双包 `unit_key`/`fn_symbol`、间接重导出归因、显式 `[]byte` 字面量定型与 `1124` 四端闭合 | 合入提交 `13806d3e0f`（关闭 `D-1347-01`/`02`，移除 `Target::Spec` 旁路） | 包键（`one::values`/`p3_onem6_values_val`）与四端工程基线已交 1364、1367、1368 |
| 1365 · ✅ 已归档 | 同服务 A→B→C→D→E 恢复、`#if` 未选/选中含 IO 调用分支、UTF-8 偏移定位与五类预算/域负控实跑通过 | 合入提交 `d8b7f4774c`（`plan1365_ct_recovery` 4/4 + `plan966_ct_product` + 4 车道 + `source-cte-936` 14/14） | 选中分支隔离、五类拒绝位置、同服务恢复及最小复现已交 A09 |
| 1368 · 可独立启动 | 先列 file、path、httpclient 三行给 1369，再核 54 条原 ID 和数据样本 | 跨包 JSON 复验接 1366 的原工程和可见性结论 | 给 1369 实现与消费者入口，给 A09 差集及实跑范围 |
| 1367 · ✅ 已归档 | `packages_1367_*`（3/3）、69 格守恒双负控、冻结组（`ace-source`/`ace-av`）与 4 车道全部实跑通过 | 合入提交 `30fced07f9`（13 条 AC 跳过保留 `D-1144-01`/`1262`，9 条 A2R 未声明保持 1262 边界） | 失败回滚、回填复现与 69 格台账已交 A08、A09 |
| 1369 · 可先备夹具 | 熟悉 1064 和 1184 的临时路径、回环端口及关闭机制 | 接 1368 T-01 三个模块暴露范围后冻结平台表，无需等待 JSON 验完 | 独立磁盘回读、服务端观察、错误阶段和清理结果 |

**调度建议**　先保护 1364、1366 的在途工作。若增加执行者，优先 1365 和 1368。1367、1369 分别接包键和模块清单。机器负载高时先做输入、负控和只读对账，把完整组安排到空闲窗口。每案写清接收的提交或具体样本、仍需等的输入以及下一条可执行任务。

## 3. 共享文件与合入

- 每个计划经确认后用自己的工作树、分支、target 和材料目录。开发阶段先写独立反例。需要改同一文件时，后到者先提交可复验输入和预期差异，接收前一提交并在自己的树重放后再写。共享文件只在实际需要时排队。
- `crates/core/src/source/` 下，1362 的 `infer.rs` 与 1363 的捕获修改已在主线。1364 接收这两个版本后再改 `resolve.rs`，保持原递归和默认实参反例。`cst/project.rs` 的泛型部分由 1364 负责。1365 独立修改 `crates/source-cte` 和编译期测试。若需进入包绑定，先与包线核交接。
- `packages/binding.rs` 优先 1366，随后 1367。1364 的包约束与 1365 的装配若也要改该文件，先保留独立反例，待 1366 交回后与 1367 串行。`packages/stdlib.rs` 由 1366 先核导出，1368 接收后核注册。1369 先在平台源和夹具内工作。A2R 共同文件如 `lower_coll.rs` 同样只由一人修改，保留 [Q1](../../reports/q1-tests.md) 已修的借入记录转移行为。
- 优先在已纳入 [language.suite.ad](../../../crates/auto-lang/test/cases/language.suite.ad) 的作者文件追加。1362 使用 06_functions/source-change，1363 使用 05_calls/named-arguments 和 06_functions/references-closures，1364 使用 15_generics，1365 使用 16_comptime。1366 写包专测，1367 写 11_modules，1368 写 23_stdlib，1369 写平台专测。跨案引用同一个 Case，同一原例仅由负责该文件的计划改写。
- 当前合入者接续维护 suite、[矩阵](../../specs/auto-test-case/language-feature-matrix.md)、共享规范和本表的归档链接。每次从最新版本复算检查集合，禁止把并行树里的旧总数直接相加。若两案共同消除一个失败，保留各自首败，在采用两份修改的候选上核并集，分别复审后按依赖顺序落主。

## 4. 验收与未决事项

以本节末尾 1363 的最终提交为交接参考，开工时在当前树重新执行 `auto-case identity-inventory`。最初 `fe9e44d049` 的 772 个 Case 与 2949 条声明只作增量对照。保留直接 AC 的两个 MIR-native recipe 与 Gen1 的区别，见[选择和对账说明](../../guides/m3-wave3-language-execution.md#case)。

| 需先核实的记录 | 主责 | 关闭依据 |
|---|---|---|
| 矩阵早期将函数、闭包与泛型缺例指向 1359 | 1362～1364 | 1359 实际归档范围是数组。按现有 963、1080、1081、1088 对照补例，各自回填矩阵 |
| `D-1144-02`、`D-1163-02` | 1362、1364 | 1362 已逐行复核旧脚本。1364 只回判 1088 的分派行，留存首败和当前终态 |
| 同一形参的多项约束 | 1364 | 区分多遵从、多个参数各自受限和单一参数多约束。缺少已批准写法时单列裁定，不擅自改语法 |
| `D-1347-01/02` | 1366，1368 复验 | 分开查双元素形参、字面量和公开 spec。用实际包和四端原检查复核 1124，保留真正私有项拒绝 |
| [1262](../../plans/archive/1262-ace-linux-language-modules-globals.md) 模块边界 | 1367 | 23 个工程逐端核。13 个 AC 跳过和 9 个 A2R 未声明有交集，逐项确认。不得把旧非标量边界直接改为支持 |
| 标准库与平台范围 | 1368、1369 | 以公开名和实际注册交叉核对。已有 54 项旧义务逐项关联消费者。新结论要能追到实际平台和产物 |

**复用测试准备**　各计划 §6 的命令按阶段执行。先在专树准备当前输入，单例使用对应目标的工具，修复后重新核对输入身份。使用 `--prepare-only --out` 的清单必须显式传给 `--run-prepared`，并保持相同组集合。附加的 Rust 职责组可用 `cargo t <组名...> --prepare-only` 在专树建立默认缓存，再按已准备的组名运行。`--test-name` 只用于原生组定向复现。每次在计划材料目录用新的输出路径保存首败、重放与最终结果。

**验证窗口**　开发先复现具名反例，按修改层补完整职责组。独立复审查真实生产者和消费者。合入前在冻结提交核受影响并集，同身份、同输入的有效证据可复用。三端公共组、四端旧债复验以及其他 Agent 的批量任务错峰。保留 [Q0/Q1 预算与用法](../../guides/q0-test-cost.md)。不把每份草案变成一次 `cargo t all`。按实际交付编号、里程碑与批量台账判断触发条件。

**A06b 交付后的当前分母**　2026-12-17 在交付提交 `c3dffdbd20` 复算：47 个作者 Case 文件、800 个唯一 Case、3033 条声明检查（AV RUN 732、直接 AC RUN 617、A2R RUN 649；PLAN-1362 与 1363 各增 14 Case / +42 RUN）。`case-av-language-parity` 730 PASS / 2 ERROR / 346 SKIP / 1955 未选，`case-ac-language-parity` 617 PASS / 346 SKIP / 2070 未选，`case-a2r-language-parity` 649 PASS / 346 SKIP / 2038 未选；两条 AV ERROR 仍为既有 PyTorch 墙钟项，空闲隔离重放均 PASS（2.003 / 2.607s），横幅 FAIL 保留。默认/命名求值、同步借用/逃逸、高阶环境隔离、owned-text 成功/失败释放与共享可变标量（含 A2R bool 自引用 RHS 修复）三端/允许面均有最终实测；A2R owned-Borrow debt 与直接 AC Shared/Borrow 有限域拒绝不放宽。归档、复审、首红与清理证据见 [1363 §9](../../plans/archive/1363-m3-call-defaults-and-closures.md#9-复审记录)。

**交出条件**　A06 与 A07 分别要求各自四案的承诺内失败闭合、已批准差异和未执行项有来源、实际消费者及采用提交可追溯。A08 接受泛型、同步捕获和资源失败的对照。A09 在同一候选复验三端与 AAC 增量。普通调用暴露的语言回归留在 M3，独属 AGE 事件的扩展交 M4。既有 931 金样漂移和 AV 的 Python 超时若在本轮遇到，逐项保留原结果并交原责任方，不扩大跳过。
