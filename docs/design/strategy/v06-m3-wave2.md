# v0.6 联合 M3 · Wave 2 实施路线

2026-12-16 · r2 · [M3 总路线](v06-m3-delivery-roadmap.md#wave-2)的第二波，设计见 [Design 78 §8](../78-v06-aace-and-product-architecture.md#m3-wave2) 和 [Linux 运行与交付](../../../../auto-ui/docs/design/autoui/m3-linux-runtime-and-delivery.md)。语言五项已归档，后续见 [W3 语言线](v06-m3-wave3-language.md)。平台与发行进度以各仓计划为准。下文保留启动顺序和验收条件。

**目标**　消除 W1 已定位的语言错误，使开发者能在 Aunix 用 AV 调试，让用户能从只读安装目录运行预编译应用，并能将系统和用户软件分别恢复。W2 以 Counter 和最小服务样本验证各自路径。W3 才用真实产品完成公开入口组合、Notes 业务与首份集成镜像。

## 1. 启动顺序

原 A04 按语料、基础语义、数组与切片拆为三份，A05 按同步所有权和异步捕获拆为两份。其余 6 项沿用原分工，合计 **5 份语言、4 份桌面平台、2 份发行与安装，共 11 份**。计划号由各仓独立管理。B03、B04、B05 由主责仓各保留一份跨仓正文。依赖交付到具体任务即可推进，整案签收仍按原验收条件。

| 启动批次 | 可以做什么 | 在哪里等待 |
|---|---|---|
| ① 确认实施后 | 1354 先清点和核原预期。1359 只做 T-01/02 的旧材料路径隔离。1360、1361 可先各自保留最小复现。UI-250、251、252 与 OS-099 先对齐窗口、事件和包输入。Man-006 只读对照两种目录 | 不在同一文件上并行修改。完整 Rust 组先接 1359 的路径隔离。发行仓 002 等 OS-088 的实际交接 |
| ② 接首批产物 | 1358 接 1354 的语料。1359 继续数组实现。1360 核同步调用。UI-250 做 AV 独立窗，251 交只读首包，252 做 Unix 连接。OS-099 可先做包消费者与 CLI 参数测试 | AV/RQ 和安装包/RQ 需真实客户端与宿主。Man 的新参数不冒充已支持入口。目标安装验收等 D01 |
| ③ 合并与复验 | 1359 接 1358 的最新公共语料，1360 接 1359 共享文件，1361 接 1360 所有权接口。UI-252 复验两个客户端，OS-099 复验安装和委托。发行仓 002、Man-006 各验一种代际 | 剩余前置、未执行、失败或缺证逐项登记。不得跳过必做项，也不得让未启动的安装机阻塞独立语言与窗口工作 |

**首个跨仓检查点**　UI-251 先把 Counter 启动到可输入并交给 UI-252、OS-099。开发侧用 UI-250 的同一受检 AV 会话验证窗口选择。拿到 D01 安装目标后立即测菜单启动、只读首启和数据写入。若只有开发目录成功，先查包身份、加载、可写路径和服务装配，避免向应用层重复派修。

<a id="language"></a>

## 2. 语言线

[1352 语料与执行矩阵](../../plans/archive/1352-m3-language-feature-matrix.md)记录 737 个 Case、2784 行检查。同一旧定长负例使三端失败，A2R 另有异步捕获 E0382。AV 的两个 Python 超时须保留原结果并单独复核。[1338](../../plans/archive/1338-ace-memory-safety-acceptance.md) 的 P0/P1 已在其适用范围归档，A2R 要补自己的产物证据。[1353](../../plans/archive/1353-m3-aac-corpus-reconciliation.md) 的 Gen1 历史和当前差异交 A09 和 M7，不能作为直接 AC 结果。

| 代号与正式计划 | 独立交付 | 先核实的反例与退出条件 |
|---|---|---|
| A04a · [Lang-1354](../../plans/archive/1354-m3-public-case-and-array-oracles.md) | ✅ **已交付归档**（`503ece8859`）：补 20 个 `lang.*` AV/A2R 40 检查与 3 个直接 AC 检查，更新 `1346` 旧定长预期并追加 8 个 `1348` 定长正反例 | 745 Case / 2859 检查（`av` 677、`ac-direct` 562+115S、`a2r` 593、`a2py` 652+2S），`79/79` 新增/更新格实跑 PASS，5/5 负控拦截 |
| A04b · [Lang-1358（已归档）](../../plans/archive/1358-m3-scalar-expression-and-text-boundaries.md) | 词法与表达式、求值顺序、控制流、数值和 Unicode | 先冻结语言规则，再核各位宽溢出、负数、浮点与多字节文本。对比值、效果和拒绝阶段，未裁定的行为不由某端输出决定（已交付：`a46611a9b2`，+19 Case / +57 项三端校验 + `guarded_fdemote` 修复） |
| A04c · [Lang-1359（已归档）](../../plans/archive/1359-m3-array-slice-and-store-parity.md) | 先消除测试回写已归档 1348 路径，再交定长行实参、AGE 诊断、快照恢复、切片及 A2C 边界 | 长度相符恢复后仍定长，错长拒绝。现行[切片规范](../../specs/auto-semantics/array-slices.md)拒绝直接迭代，保留合法下标访问。新语法另议（✅ 已交付归档：`91909b8f06` + `93a04c7f51`，`+32` 检查 / `24/24` 三端全绿 / 关闭 `D-1348-01/02/03/05/06`） |
| A05a · [Lang-1360（已归档）](../../plans/archive/1360-m3-a2r-borrows-and-moves.md) | 借入嵌套行传参、含列表记录的移动与投影、切片连带诊断 | 两种拼写真运行都得到 24。合法资源转移为 2，非法读取受控拒绝。070 的 A2R 缺项在此单列，不重计 43 格（✅ **已交付归档** `96a87a0788`，闭合 `D-1346-03`/`04` 与 `D-1347-04`，10 倍数 `cargo t all` 34/35 + `auto-media-core` 隔离重放 62/62 PASS） |
| A05b · [Lang-1361（已归档）](../../plans/archive/1361-m3-a2r-owned-async-captures.md) | 修复 `av.parity.1090.owned-capture` 的生成代码，对照异步所有权和资源终态 | 从真实 E0382 复现到 rustc 编译及产物运行。区分合法持有与非法重用，不能以无条件克隆或删检查通过。通用任务和 FFI 组合归 A08（✅ **已交付归档** `fa0d92328b`：`case-a2r-language-parity` `621/621 PASS`、`ace-a2x` `710/710 PASS`、`plan1361_owned_async_capture` `5/5 PASS`；`verify_1361.py` `2949->2949` 5/5 负控；记录既有 `D-1361-01` `931` `rt.rs` 漂移与 `case-av` 2 条 PyTorch 超时） |

**共享修改顺序**

- 1359 T-01/02 可先单独复审、冻结和合入测试路径隔离，保留原工作树与计划执行状态。涉及原有数组写入点的完整组应在接收该阶段后运行。1359 的最终验收才依赖 1358，不能把这两个阶段合成循环依赖。
- 语料、suite、[特性矩阵](../../specs/auto-test-case/language-feature-matrix.md)及相同的规范段按 1354 → 1358 → 1359 → 1360 → 1361 依次更新。独立文件先做。1359 交回 `resolve.rs` 后 1360 再收敛切片诊断。1360 与 1361 先各自复现，`lower_coll.rs` 中同步调用与移动状态先交 1360，1361 在采用版本上处理异步捕获。
- 若 1354 或 1360 全组仍有 1361 所负责的 W1 失败，保留非零结果。先交换可复验的候选提交，不把后项整案归档设为前项的开发前提。若共同门要求同时修复，以合入顺序在专树组成候选，逐项独立复审后补验受影响并集。不得把失败组标绿、修改分母或新增跳过。
- W1 发现 `--timings` 的 Case 汇总可能报错，准备可计时，实跑核真实 `results.json` 和每组 `report.json`、退出码与墙钟。独立复核 Python 超时、测试工装、原压力项，按实际责任交测试治理或原 owner，保留关闭条件，不借本波降低预算。A09 复验未结公共差异及 AAC 输入增量。

<a id="platform"></a>

## 3. 桌面平台线

按 [UI-249](../../../../auto-ui/docs/specs/runtime/linux-entry-and-packaging-decision.md) 的预编译整包 ELF64 方案和 [OS-098](../../../../auto-os/docs/specs/release/m3-release-app-scope.md) 的五款应用范围。交叉构建在 Windows，原生实测在专用 Aunix x86-64 COSMIC/Wayland。GNU 桌面目标和静态 musl 语言样本分开。无需等自举。AC Native 对照仍归 B10。

| 代号与正式计划 | 唯一负责的修改 | 提供给下游的实物或接口 |
|---|---|---|
| B02 · ✅ [UI-250（已归档）](../../../../auto-ui/docs/plans/archive/250-m3-linux-av-window.md) | AV 工具、预制 ui980、独立窗口、受检 AV 会话到 RQ 的调用端 | **已归档**（`e994eb38` / `ba049c01`，规范 [linux-av-session.md](../../../../auto-ui/docs/specs/runtime/linux-av-session.md)）：Aunix 实测 `independent|rq` 交互 `0->2->0` 与失败关闭 |
| B03 · ✅ [UI-251（已归档）](../../../../auto-ui/docs/plans/archive/251-m3-a2r-linux-app-package.md) | 受检发射到整包 ELF、清单、XDG、服务和启动样本，另核 Linux 开发 guest | **已归档**（`826e74fd` / `35ed9c39`，规范 [linux-a2r-app-package.md](../../../../auto-ui/docs/specs/runtime/linux-a2r-app-package.md)）：`counter`/`inc2`/`service-counter` 只读空 HOME 实过，`plan251_linux_a2r_guest` `.131` 3/3 |
| B04 · ✅ [UI-252（已归档）](../../../../auto-ui/docs/plans/archive/252-m3-unix-rqhost.md) | Unix 传输、共享映射、客户端、独立 RQHost、生命周期 | **已归档**（`bba9adc8` / `30035fa1`，规范 [rq-execution-input-and-host-services.md](../../../../auto-ui/docs/specs/runtime/rq-execution-input-and-host-services.md) §7）：`auto-rqhost` 并发宿双客户端、重复退出 `0`、`SIGTERM` 回收恢复通过 |
| B05 · ✅ [OS-099（已归档）](../../../../auto-os/docs/plans/archive/099-m3-linux-launch-and-package-consumption.md) | OS 的安装入口和包核对、Man 的公开参数与工具委托 | **已归档**（OS `2c69958a` / `0d30af3`，Man `9dfb24a1`，规范 [linux-app-launch.md](../../../../auto-os/docs/specs/release/linux-app-launch.md) & [linux-av-window.md](../../../../auto-man/docs/specs/cli/linux-av-window.md)）：`ui-desktop` `independent|rq` 与 `--av-window` 全过 |

### 两个须在编码前对齐的接口

1. **开发命令。** 拟为 Linux 显式 AV 增加 `auto run -r av --av-window rq`。B05 解析并转发，B02 保持同一 AV 执行者，B04 提供客户端与独立 RQHost。缺省 `auto run -r av` 仍是独立窗。保留 `-r av/rs -q` 及现有不支持组合的明确拒绝。Windows、未选 AV、无效值、冲突和重复选项均测。须先交换接口定义，再做真实连接，避免两个执行方互等整个计划。
2. **安装启动。** B03 是 `package-manifest.json` 生产者，字段以 [UI 的包合同](../../../../auto-ui/docs/design/autoui/m3-linux-runtime-and-delivery.md) 为准。B05 消费同一最小包和逐字段损坏副本。拟用 `ui-desktop --launch-installed counter --render-mode independent` 或 `rq` 在进入桌面前完成装配检查，由菜单和命令共享，最终执行 `bin/autonix-counter`。记录入口、实际 ELF、源码与依赖来源、服务、输入与状态变化。独立发布清单绑定最终产物，包装脚本和 Nix 处理后的 ELF 分开验证。不能仅凭工具名或窗口截图认定后端。

B03 需要语言侧处理生成缺陷时，先提取可重复的受检输入。属于已有 A04/A05 计划的按原判据交接，超出范围时由语言仓补独立计划。B02～B05 不修改应用子模块。B07 只联调，不承担补写平台功能。

<a id="distribution"></a>

## 4. 发行与用户安装线

| 代号与正式计划 | 前置与隔离 | 退出条件 |
|---|---|---|
| D02 · ✅ 发行仓 [PLAN-002（已归档）](file:///E:/AutoOS/src/auto-os-distro/docs/plans/archive/002-m3-system-update-and-recovery.md) | 接 [OS-088 D01](../../../../auto-os/docs/plans/archive/088-autonix-software-baseline.md) 同版镜像（`629564db...`），逐条核 I01～I05 | **已归档**（`9e56e046` / `afe986fd`，复审 [002-system-update-and-recovery.md](file:///E:/AutoOS/src/auto-os-distro/docs/reviews/002-system-update-and-recovery.md)）：`I01..I05`/`U01`/`R02`/`R03`/`F01`/`F02` 全过；`R01` `--flake` 通过（裸 `--rollback` 退出 `1` 记债、`INSTALL.zh-CN.txt` L39 已更新） |
| D03 · ✅ [Man-006 r7（已归档）](../../../../auto-man/docs/plans/archived/006-install-cli-and-nix-provider.md#m3-d03) | 接 D01 `/etc/autonix/software-catalog.json` 50 项只读目录 | **已归档**（`2aba94e2` / `d3fd8481`，规范 `SD-01..03` 均已落盘）：`.131` Nix 2.34.9 用户 profile 全生命周期 + `.142` 默认目标目录发现与只读/系统拒绝全部通过 |

发行仓在独立根 `E:/AutoOS/src/auto-os-distro`，从该仓 `ROADMAP.md#m3-d02` 进入正文。OS-088 交付的目录使用 `schema_version=autonix.software-catalog/v1` 与 `entries`，Man 现有入口读取 `schema=auto-install-catalog/1` 与 `items`。两方都指向 `/etc/autonix/software-catalog.json`。先用真实导出核版本、角色和内容差异，再按 006 §5.4 适配。目录条目不等于用户软件安装记录，D01 的只读导出也不赋予写权限。缺受管用户项时保留真实安装未验。

**写入顺序**　D01 先交出目录和镜像配置。发行仓 002 与 Man-006 涉及同一模块时串行采用，系统代际变化不得污染用户安装测试。Man 的 `cli_spec.rs`、`main.rs` 涉及 B05、D03 时先约定同一基线，由修改者交回后再继续。B05 的应用包清单、D01 的系统目录和 D03 的用户软件状态保持各自用途。

## 5. 复审和 W3 交接

- 每份 Plan 有独立任务、规范增量、实际命令、负例和退出条件。实施前在所属仓重核 HEAD、上游采用版本和并行写入范围。按原有流程单独建树、复审、合入并归档。代码变更后复验对应真实消费者，未运行的目标不计通过。
- 语言验证保留首败、排除、单项重放与完整组结果，记录准备、发现、运行、清理及总耗时。Lang-1360 交付时按主检出批量台账核对编号触发条件，`cargo t all` 保持单实例。压力和图形全量单列。
- **交给 B06/B07**：两种窗口的输入来源、实际执行后端、宿主身份、异常退出与回收证据。交 **D04** 的是 D01 目标、采用的 B05 入口、B03 实包及 B07 的组合验证。D02 提供恢复方法，D03 交 D05，二者不额外阻塞可以独立推进的开发。
- **交给 C02/C03**：Counter 平台样本和 Notes 首款业务应用按 AV/A2R × 独立窗/独立 RQ 分别重验。独立 RQ 不替代桌面嵌载，W2 最小样本不替代 W3 产品。W1 未结问题、缺证与实际版本差异由原仓跟进。
