---
plan_id: PLAN-1007
status: archived
feature_name: ROS2 SDK平台、真实任务与provider合同
author: [Codex]
created_at: 2026-11-12
updated_at: 2026-12-09
plan_revision: 24
current_step: 24
total_steps: 24
depends_on: [PLAN-967, PLAN-968, PLAN-969, PLAN-978]
supersedes_spec_components: []
new_spec_components: [docs/specs/ros2-sdk/platform-and-provider.md, docs/specs/ros2-sdk/official-example-input.md]
touched_goals: []
---

# [PLAN-1007] ROS2 SDK平台、真实任务与provider合同

## 0. 变更摘要

2026-12-09 r24（T-B07/T-06完成、合入落主、规范沉淀、清理并归档，24/24）：前置 `PLAN-1299` 已于 `a5b99ece42`/`fda4a3f70f` 合入 `auto-lang` `master`，将 `plan-1007-dev` 对齐至 post-1299 / FFI-3A `master`（解决 7 处过期 1299 冲突 + 6 处 FFI-1..3A 共有文件合并并适配 `FnFact`/`ResourceSig`/`#[cfg(windows)]`），提交 `797928e392f92d7d1189b649f4fd534e08293d9b` 后以零重叠（`overlap=0`、`cached=0`）无冲突合入 `master`（`cbdd0622fc900c3d641fde2db2a69e5ba3f326fa`）。对齐后重验全绿：Windows 侧 11 组（`auto-bindgen` 42/42、`auto-lang-ace-host`、`ace-foreign-contract`、`ace-core` 165/165+1 ignored、`ace-av-core` 130/130、`ace-a2x-rust` 6+12+3、`ace-av` `p1007_*` 18+5+7、`ace-abi --lib` 58/58、`p1007_event` 14/14、`ffi_` 29/29 串行 & `ffi_2c` 4/4、`ace-m2-build` 3/3、`ace-native` 34/34）；WSL `Ubuntu-22.04` 侧 `p1007_phase_b_linux_contract` 2/2+1 ignored、`live ROS2 Humble` AV==A2R 1/1（`large_allocs=0, live_after=0, external_c_rmw_allocs=unknown`）、`p1007_ros2_provider` 3/3 与 `NO_STRAY_ROS_PROCS`。规范 `docs/specs/ros2-sdk/{project,platform-and-provider,official-example-input}.md` 与 `docs/specs/overview.md` 索引行已同源提交至 `98235ae3d2`；经 `wt-guard.ps1` `clean` 移除了 `.wt/lang-1007/auto-lang` 与 `plan-1007-dev` 分支，删除 `D:/autostack/plan-artifacts/plan-1007/`（7,457 文件 / 1,345,260,997 字节）与 WSL `/home/visus/.cache/p1007-linux-target`（21,889 文件 / 9,560,498,815 字节）并更新 `.retention/policy.json`（无 held item）；因主检出 `KNOWN-DEBT-AND-RISKS.md` 与 `docs/design/76-ace-demand-driven-streaming-pipeline.md` 属他方并发会话 WIP，严格未动他方文件并在本归档计划 §9 留存完整债务 `D-1007-08..11` 与编号记账。Plan 归档为 `archived 24/24`。

2026-12-09 r23（T-B03/B04/T-05完成，status→reviewed，22/24；T-B07/T-06待PLAN-1299落主与master清理）：依据用户2026-12-09对第2项真实业务的正式裁定（当前暂不接物理设备，先围绕ROS 2基础支持与常见官方示例+通用传感器二进制样本验证；目标硬件含瑞芯微**RK3588** / 地瓜**RDK S100P**；**Humble**；预算沿用通用；**Aunix**即原Autonix，基于NixOS实现底层、Auto实现桌面，安装依赖后与Ubuntu一致运行常见ROS 2软件与Auto示例即可）及第1项酌情判断，决定暂缓合入（`T-B07`/`T-06`待`PLAN-1299`先落主、`master` 19处并发会话未提交改动清理以及设计文档`76`编号消歧后执行），先在唯一worktree完成**T-B03**、**T-B04**与**T-05**全量独立复审并提交`373e152576`（`docs/design/ros2/platform-and-provider-contract.md` + `docs/design/00-intro.md`）。冻结两级支持矩阵（`x86_64` WSL Humble AV/A2R实测PASS + Aunix VM `.so` `dlopen` 2/2 PASS vs `aarch64` RK3588/RDK S100P 明确`NOT_RUN`）、通用`DP-01..08`预算（`external_c_rmw_allocs=unknown`）、Aunix安装ROS 2 Humble交`PLAN-1012`、全量负控及`1008–1012`/`1018–1019`正式交接表；`T-05`只读审计确认代码零改动（`git diff 6d8ad34fe5 -- crates/ experimental/`空）、工作区零ROS2依赖（`rg_exit=1`）、`docs/specs/ros2-sdk`零提前写入（`wt_specs=False, master_specs=False`）、`rustfmt --check`全绿（`rustfmt_exit=0`）与8文件零调试标记（`hygiene_rg_exit=1`），登记债务候选`D-1007-08..12`。Plan状态推进至`reviewed 22/24`。

2026-12-09 r22（T-B01/B02/B05/B06完成，20/24）：按用户“进入Phase B”授权完成并独立复审**T-B01**（Linux自动binding/shim、目标/ABI/资源/cross-thread callback合同）、**T-B02**（零修改ACE核心下的真实Auto源码AV与A2R双后端同源一致性+Live ROS2 Humble双端实测）、**T-B05**（冻结官方示例有限输入切片，暂存SD-02：`docs/design/ros2/official-example-input.md`与`00-intro.md`）与**T-B06**（阶段切片独立复审）。分支提交：`6d8ad34fe5`（`T-B01/T-B02`合同与测试，`experimental/ace/crates/abi/{Cargo.toml,tests/p1007_phase_b_linux_contract.rs}`，Zero ACE core edits / Zero workspace Cargo injection）与`f37a6af849`（`T-B05/T-B06`有限输入文档与阶段复审收据）。实测全绿（最终编辑+`rustfmt --check`后重跑）：WSL `Ubuntu-22.04` `p1007_phase_b_linux_contract` non-ignored **2/2**（+1 ignored，2.41s，0 warnings）、live ROS2 Humble `--ignored` **1/1**（4.72s，`T-B02 ROS2 DUAL-BACKEND PARITY PASS: AV == A2R (17 lines, 64KiB/1MiB large_allocs=0, live_after=0, absent/QoS=-110 on both)`，`external_c_rmw_allocs=unknown`）、`p1007_ros2_provider --ignored` **3/3**（3.25s）、`NO_STRAY_ROS_PROCS`；Windows `ace-abi --lib` **58/58**（3.16s）、`conformance p1007_event` **14/14**（3.81s）。同时确认13个Humble `dpkg`精确版本、13份IDL实测SHA256（修正`std_msgs/msg/String.idl`笔误为`2430b9...`、闭环`turtlesim` `/clear` `/reset`=`std_srvs/srv/Empty`、消歧两份`Fibonacci`）。保留`T-B03`/`T-B04`（待用户真实传感器/设备/架构/预算/Autonix事实）、`T-B07`（待显式merge授权及`PLAN-1299`对齐）与`T-05`/`T-06`（待闭环）未勾选；未合并、未建`docs/specs/ros2-sdk/*.md`。

2026-12-08 r21（T-C05完成、Phase C完结，16/24）：完成并独立复审**T-C05**（Linux ROS2 Humble `rclrs 0.8.0` / `ros-env 0.3.0` / `async-std 1.13.2` provider ABI、事件/零拷贝视图路径与WSL实机验证，分支提交`bf30501570`、设计76 §14 `14c0a6d510`）。在`experimental/ace/crates/abi/rustside/ros2_humble.rs`实现`CountingAlloc`、`OWNED_IMAGES`及12个导出函数（`ros_init(node_name, generation)`、`ros_set_topic`、`ros_meter_begin`/`stat`、`ros_pub_prepare`/`wait_received`/`pub_image`、`ros_sub_image_start`/`recv`/`stop`、`ros_add_two_ints`、`ros_shutdown`），根与ACE工作区`Cargo.toml`零ROS2依赖；在`rust_provider.rs`暴露`ros2_humble_provider_source()`并补合同准入/篡改单测；在`tests/p1007_ros2_provider.rs`验证`AddTwoInts`（C++官方服务端`42`/`-12`、缺失服务`-110`）、`64 KiB` / `1 MiB` `Image`零额外复制收发（provider `large_allocs=0`、host `large_allocs=0`、`rclpy`逐字节校验和`OK`，C/RMW/FastDDS内部分配具名记`unknown`；provider `copy_mode=1`与host `view_materialize`负控各`large=1, bytes=1048576`）、QoS与类型错配`-110`、`ros_shutdown`释放未读队列（`live_before=2 -> live_after=0`、`after_rel >= before_rel + 3`）以及`NO_STRAY_ROS_PROCS`。终稿格式化后Windows（`ace-abi --lib` 58/58、`conformance p1007_event` 14/14）与WSL `Ubuntu-22.04`（`ace-abi --lib` 1/1、`p1007_ros2_provider` 3/3 5.63s）全绿；零新增警告与格式漂移。`T-C05`勾选完成（Phase C `T-C00..T-C05`全部完结）；暂停于Phase C闸门，等待用户对Phase B实施与合并的明确授权。

2026-12-08 r20（T-C04完成，15/24）：完成并独立复审**T-C04**（Linux glibc `dlopen` provider装载、ELF64解析、`auto-lang-ace-host`门面放宽、`ace-m2-build` SDK打包与迁移执行、Unix进程组子进程隔离，分支提交`fe57584519`、设计76 §13）。落地`foreign-contract`/`auto-bindgen` `x86_64-unknown-linux-gnu` + `sysv64`合同校验、`ace-abi`跨平台`inspect_rust_elf_cdylib`与`linux_dl`（`RTLD_NOW | RTLD_LOCAL`、禁止裸相对名隐式搜索、`musl`具名拒绝、`-C strip=debuginfo`对齐Windows `.pdb`体积控制以守住`M2Build` 8 MiB回执预算）、`ace-core/link.rs` `#[cfg(unix)]`进程组隔离（解除了Linux下`rustc`/`cargo`被`ContainmentUnavailable`阻断的缺陷）、`ace-m2-build` Linux `TargetAxis::host()`（修原`env="unix"`为`"gnu"`/`"musl"`）＋`recipe.rs` Unix路径分隔符修复，以及`auto-lang-ace-host` Linux `run_foreign`/`run_console_text`接线。终稿在Windows（`ace-core --lib` 156+1 ignored、`ace-foreign-contract` 60、`auto-bindgen` 27、`ace-abi --lib` 57、`conformance p1007_event` 14、`ace-m2-build` 3+5+10、`auto-lang-ace-host --lib` 6）、WSL `Ubuntu-22.04`（`ace-foreign-contract` 60、`ace-abi` lib 2 + `p1007_linux_provider` 4、`ace-m2-build` lib 3 + `p1007_linux_sdk` 1、`auto-lang-ace-host --lib` 7）及Aunix NixOS VM `visus@192.168.29.131`（预构建`.so` + `p1007_linux_provider` 2/2 0.05s）全部通过；零新增警告与格式漂移；按§4具名登记Aunix无预装`rustc`（走预构建闭包）、`run_sys_script` Win32专属以及Linux `native`/`A2R`缺口。`T-C04`勾选完成（`C01..C04`全部已审）；下一步按r8顺序进`T-C05`（WSL/Humble真实ROS2 `rclrs` provider）。未合并。

2026-12-08 r19（T-C02完成，14/24）：完成并独立复审**T-C02**（外部provider线程经`AceEventHostCtx`/`ace_port_complete`与有界订阅队列异步完成端口，分支提交`9819a78c77`、设计76 §12 `7096987ae7`）。落地中立合同`event_host.rs`（`EVENT_HOST_MAGIC`/`VERSION`、`SubOverflowPolicy`）、`auto-bindgen`事件shim前导（仅对事件manifest发出）、AV `EventSubTable`＋`AV_EVENT_HOSTS`＋`ace_port_complete`导出、A2R `A2xEventHostCtx`＋`A2xSubTable`＋`sched_rt.txt`排空接线，并修复`PortRegistryInner::complete`（事件端口已发布未被`take_event`消费前再次投递判`DropLate`而不覆盖）。关闭`D-1007-07`与C01复审遗留项`F4`（`ctx`不再写死`0`）；同步跨线程回调桥仍具名拒绝（`i64::MIN`）。复审捕获并修复`EventSubTable::push_view`持锁早退`release`隐患，全部8个`.rs`文件0格式漂移、零新增警告，终稿11项全绿：`ace-foreign-contract` 59+3、`auto-bindgen` 26/26、`p1007_event_provider_threads` 5/5、`ace-abi p1007_event` 14/14（含5 AV＋2 A2R真实OS线程cdylib）、`p1007_foreign_views` 7/7、`p1007_foreign_views_a2r` 3/3、`p1007_event_ports` 18/18、`p1007_event_ports_a2r` 12/12、`ace-av-core --lib` 115/115、`ace-a2x-rust --lib` 6/6、`ace-native --lib -- --skip linux_lang` 34/34。`T-C02`勾选完成；下一步按r8顺序进`T-C04`。未合并。

2026-12-08 r18（T-C03完成，13/24）：完成并独立复审**T-C03**（`ForeignView`与`ByteView`，分支提交`4a8eeaf9e0`、设计76 §11 `a9eebef192`）。落地`ForeignView`/`PORT_FORMAT` v3（`PortValue::View`）/`Completion::EventView`/`auto-bindgen` `form=complete_event ret=view`/8个`platform.view`只读原语（AV经`ForeignViewTable`、`Scheduler`面按`CAP_VIEW`准入、A2R经`A2xViewTable`与`sched_rt.txt`、`ace-native`补诚实具名不支持`SYS973_KINDS`桩）。全部6条生命周期路径（正常关闭、slice/share末持释放、取消/迟到`DropLate`、teardown/代次推进、`view_materialize`后关闭、预算/代次拒绝）均已核对锁外触发且只释放一次。终稿重跑11项测试全绿：`p1007_foreign_views` 7/7、`p1007_foreign_views_a2r` 3/3、`p1007_event_ports` 18/18、`p1007_event_ports_a2r` 12/12、`ace-foreign-contract` 58+3、`auto-bindgen` 25/25、`ace-abi p1007_event` 7/7、`ace-av-core --lib` 115/115、`ace-a2x-rust --lib` 6/6、`ace-native --lib -- --skip linux_lang` 34/34、`ace-core --lib` 156/156；零新增编译警告、零格式漂移新增。`T-C03`勾选完成；下一步按r8顺序进`T-C02`。未合并。

2026-12-08 r17（T-C01完成，12/24）：按实质无回归原则接受C01-AV证据为已复审（`c031c21cf8`上适用用例全部有终态、4例基线存量在`7c934ddd17`已复现、2例crypto串行通过，`cargo t ace-av`仍如实记红，D-1007-08/09记债）；完成并独立复审**C01-A2R**（`5daf0c59f9`、`ff5b996c4a`）。A2R桥接与调度运行时现已支持`Completion::Event`/`EventUnit`、代次安全u64端口、取消与drain关闭；定向`p1007_event_ports_a2r` 12/12、`a2r_rich_foreign_bridge_1250` 2/2、`ace-a2x-rust --lib` 6/6、`ace-abi`真实`auto-bindgen`+cdylib双端（AV 4例＋A2R 3例）7/7全部通过，零新增警告与格式漂移。`T-C01`勾选完成（native保持具名缺口）；下一步按r8顺序进T-C03（`ForeignView`/`ByteView`）。未合并。

2026-12-08 r16（C01-AV收证与独立复审，仍为11/24）：冻结提交`c031c21cf8`上跑齐五个固定组并在同一提交补跑`ace-av`未到达的67例，适用用例全部有终态。**没有由C01-AV引入的失败**；仍红的5例（`wave9b_1278`、`wave9c_1279`、`stdlib_autodown_1291_ffi_parity_coverage`、`p116_bool…`、及负载下超预算的crypto两例）已逐项定性：4例在基线`7c934ddd17`上以相同方式失败，crypto两例单独重放通过。`cargo t ace-av`如实记红（截止超时＋基线存量）。**与批准口径字面有出入**：口径写“唯一失败为`wave9b_1278`”，现在基线存量是5个（另外4个由合并新master/1299带入），**待用户确认是否接受**。独立复审完成：补代次安全用例、修`av.rs`4段格式漂移；C01-AV代码到`22de3b29de`。C01-AV标为已复审（证据口径待确认）；T-C01整体未完（C01-A2R未做）。未合并。

2026-12-08 r15（C01-AV片3c，仍为11/24）：用户裁定改走更小路径——`ret=unit`用`f.wait`语句完成，复用`SchedAwait`与closures profile零宽临时槽，方案A降为后备；provider继续返回`i32`启动状态，`ret=unit`只声明等待类型。**复用路径成立**：`f.wait`→`__sched_await(f)`→现有`SchedAwait`，无新opcode/指令，`mir.unit-placement`不变；r14的A/B/C选择作废。验收：源码级17例、真实管线4例通过（冻结提交`c031c21cf8`）。**落地顺序变更**：`plan-1299-dev`已并入本分支，PLAN-1299须先合并。**未收齐**：冻结提交上的固定组——D盘可用空间不足2GiB被入口守卫拒绝（盘上另有会话在构建），待空间释放后补跑；C01-AV暂不标reviewed。未合并。

2026-12-08 r14（C01-AV片3b，仍为11/24）：用户裁定——drain维持现有语义（结案）；固定组允许本阶段一次性例外（冻结提交上分段全覆盖、唯一失败须可归因于基线存量）；先补齐`ret=unit`。`ret=unit`已做到MIR边界（合同`EventUnit`、定型、bindgen、启动shim、加载器；分支提交3fac52bf74），但**源码层卡住**：语法没有“`await`作语句”，且类型化MIR禁止unit占槽而`SchedAwait`必带结果槽——需要一个不带结果槽的await指令（wire新opcode）。这是设计选择，**未擅自实施，等用户在方案A/B/C中裁定**（设计76 §10.6）。固定组未在冻结提交上重跑（冻结要等`ret=unit`定案）。未合并。

2026-12-08 r13（C01-AV片3a，仍为11/24）：独立复审的12项发现中9项已处理并提交（`71faf1b63b`）。其中F1是**我对用户接受规则的偏离**：main退出后未决的外部端口此前被我置为专门的失败消息，现已改回按规则——与未应答的ask同样置Closed、等待方得到“task closed without replying”。固定组`ace-av`在`a09ff7119d`上整组仍未通过（截止超时＋1个基线存量失败），未到达的68例单独补跑68/68通过，覆盖完整但门禁仍红。**复审修复提交`71faf1b63b`之后尚未再跑固定组**。未合并。

2026-12-08 r12（C01-AV片2c，仍为11/24）：真实provider管线打通——注解`form=complete_event`经bindgen生成启动shim、rustc构建DLL、加载后在AV调度器上启动事件作业（拒绝→`await`具名失败；受理→链挂起直到取消）。修掉一个片1留下的洞：启动返回**正数**（生成shim对panic的报告）此前被当作“已受理”，会让端口永远无人完成。源码级用例12个全绿，bindgen 22个、真实管线2个。固定组`ace-av`正在冻结提交a09ff7119d上重跑，结果待记。未独立review、未合并。

2026-12-08 r11（C01-AV片2a/2b，仍为11/24）：源码层已在AV上端到端可用——`let f = fetch(1001)` / `await f`直接从源码编译执行，事件用例11个全绿。新增一个此前不存在的合并编译入口（调度源码＋foreign provider）。真实DLL provider路径（bindgen识别`form=complete_event`、shim转发）与`ret=unit`仍未做；固定组`ace-av`未在本次改动上重跑；未独立review、未合并。

2026-12-08 r10（T-C01拆分并开工，11/24）：用户裁定**AV先行、然后A2R**（native未裁定，登记具名缺口）；T-C01拆为C01-AV与C01-A2R，各自独立复审。C01-AV片1已提交（分支890e3b78ca）：合同`PortValue::Unit`、注册表事件端口与唤醒、AV调度循环让provider完成的作业**挂起链而不是阻塞执行器线程**；9个执行器用例全绿、5轮稳定，默认构建无回归。**对设计76 §3.1有一处待用户知悉的偏差**：不新增opcode/MIR指令，复用“端口＋await”（设计76 §10.1）。源码层尚不可用（片2/片3未做）。固定组`ace-av`未在本次改动上重跑。未独立review、未合并。

2026-12-08 r9（T-C01a完成，10/24）：隔离探针表明执行器**无需重构调度循环**即可对外部完成端口正确挂起/唤醒——在“无可运行链”分支前加一个“存在外部挂起则阻塞”的闸，唤醒仍走原有wake pass；虚拟时钟在外部等待期间冻结。十个用例全绿、5轮稳定。探针以feature `c01a-probe`隔离，默认关闭，不进产品。结论与设计输入见设计76 §8与§9“C01a探针收据”。本步未做独立review；固定组`ace-av`未完整通过（1800秒截止，2235/2298跑完，1例失败为基线存量），不充PASS。next=T-C01。

2026-12-08 r8用户裁定：同意C00设计方向（`docs/design/76-ace-external-events-views-and-linux-provider.md`，分支提交61042e832f），授权T-C01a开工；T-C00据此完成（9/23）。四项裁定见§9“r8裁定”。边界：`CompletionPorts`已提供线程安全的完成登记，执行器能否正确挂起并被唤醒由C01a证明；Linux AV是phase C首批交付范围，ROS2 SDK后续仍要对账A2R发布路径。本次确认覆盖phase C，B批实施与合并仍按原计划授权；复制计量沿Design57 DP-03/04/06，Autonix正式交付沿1012。

2026-12-07 r7用户裁定：(1) A02先冻结通用基线，正式设备/业务/性能阈值留B03；(2) ROS只装在本机WSL，A类原生探针允许继续在WSL运行，既有A批证据有效；(3) 五项ACE能力缺口改为在本计划内新增phase C解决。据此A02按通用基线口径完成（8/23），新增T-C00..C05六项（设计闸门C00先行，用户确认设计后才实施代码），B批依赖改为C01–C04。本修订扩大了r2“不修改ACE核心”的授权：phase C可改ACE核心，但须先有经确认的架构设计文档、在独立worktree内实施、与ROS provider改动分离，且不绕过各ACE规范自身的review。未合并。

2026-12-07 r6：用户要求继续完成本计划。A批新增完成A03（反向原生互操作，含官方客户端→Rust服务端）、A05（静态补充）、A07（官方示例库存）、A08（原生数据路径计量）、A06（A交接汇总），进度2/17→7/17；A02仍等待设备/业务信息。B进入门经只读核查后判定为能力未齐：外部线程回调、语言级等待外部事件、可保活大缓冲视图、Linux原生FFI构建均无已审已落主来源，按§2停止条件记为B待办并停B腿。未修改ACE核心/标准库/根构建，未合并。实施树已变基到master `084c51355a`，新提交 `6a5e24ccd7`（仅2份设计/索引文档）。

2026-11-13 r5：纠正整体依赖元数据。原depends_on为空只适用于A的独立原生准备，不能表示整Plan无ACE前置；现登记967/968/969/978，§2/§8保留A可提前开工、B逐切片核正式来源的规则。此修订不增加功能/任务，不改原2/17进度，不扩大A授权、不授权B或merge。

2026-11-12 r4数据路径增补：用户要求针对ROS2数据专门适配并减少复制/序列化，纳入Design57 §12 DP-01..08。本轮只修合同，不运行新探针、不改ACE核心/上游，不放宽M1-TAG或当前不合并限制；原任务/AC与历史证据保留，旧功能绿不核销新增计量/生命周期义务。

2026-11-12 r3：仅规划修订，纳入官方示例原生库存/反例与新增1018/1019交接；原A01/A04完成证据保持，新增任务不倒算已完成；A-only/no-merge和B/M1-TAG门不变。

2026-11-12 r2：用户授权修订A/B两批并创建独立worktree开始1007-A；**暂不合并，不修改ACE核心，不绕过M1-TAG**。A仅独立合同、环境、原生ROS/provider/ROSIDL与Autonix可行性验证；B为ACE接缝与最终平台/业务合同核验，当前未授权实施。总体保持executing，A局部通过不等整Plan完成/交付。

设计权威：[Design57](../design/57-auto-ros2-sdk.md)；[专项路线](../design/strategy/ros2-sdk-delivery-roadmap.md)。负责R06-01/12输入冻结，保留r1全部required和AC-01..06；r1 T-01..04尚未执行，现拆为T-A01..06/T-B01..04（映射见§8），原T-05/06继续负责独立复审/merge。r2总数6→12；r3增T-A07及B05/06/07后总数16，当前r4增数据路径T-A08后总数17，不保留重复勾选项。

## 1. 目标

A提前消除宿主库、接口映射与部署风险；B消费正式ACE接口并交最终合同。工作场景已由用户选定为**传感器采集与数据处理**，设备/消息/采样率/处理流程与性能要求待补充；本机WSL Ubuntu22.04/ROS2 Humble用于A实验，不自动变成v0.6支持矩阵。

非目标：实现正式SDK、修改ACE/标准库/自动binding/调度、启动1008–1012、建新产品仓、改发行版配置或运行设备控制、签章发布。独立原生探针不是Auto SDK运行证据。

## 2. 架构方案与A/B进入门

frontmatter依赖描述整个1007完成所需的ACE能力owner，不是A全部工作的统一开工门。A仍按下列独立路径提前推进；B须逐项记录其所需正式切片的repo/SHA/接口/验证来源，不能由Plan号或M1 tag推断能力已齐。967/F0的同步文本/标量切片不足以覆盖ROS资源、异步回调、Linux与大buffer。无需等待整个ACE M2最终签章，但需先交本包真正消费的FFI/调度/宿主/构建能力。

A路径：冻结输入/原生ROS接口→原生rclrs或C++/Python对端→原生RMW→结果/状态/资源观察。A可在ACE M1 tag前实施，因为不消费/修改未交ACE接缝。

B路径：普通Auto源码→公共SDK→受检FFI/provider→真实ROS2。B进入须重新授权，核ACE M1正式交付/tag身份及所需967/968/969/978/Linux接口的已审已落主来源；M1 tag本身不证明这些能力齐备。

A允许：独立worktree中的交付设计/接口合同文档；统一材料scope中的原生探针、上游源码副本、Cargo/colcon外部工作区、日志和生成物；在既有WSL ROS环境运行有限原生互操作。无需先完成最终业务预算才能做功能探针，但探针临时规模不是产品预算，不能据观察值倒设阈值。

A禁止：修改crates/**、experimental/ace/**、stdlib/**、根Cargo/测试分组或ACE依赖；使用未合入M1/M2分支作为正式接口；借1007实施945–948；手写Auto native数字ID/manifest绕967；GUI/ISO/真实传感器部署未具名之前不自动执行；全机升级、全局安装Rust/ROS替换、真实设备控制不在此次范围。

A停止条件：发现必须补ACE能力→记录B待办并停该腿；缺业务/设备/阈值→询问用户并继续原生通用探针；ROS/Nix依赖缺失→如实记录，不把静态检查/模拟当运行绿；跨仓产品改动→保留方案，不直接写其他仓。

## 3. 技术栈与路径

原生rclrs首选候选、C++/rclpy独立oracle、ROSIDL parser、已有WSL Humble/RMW；rclrs具体版本/来源先锁定再验证。ROSIDL研究只生成/读取原生类型，不生成正式Auto类型（1008职责）。Autonix=NixOS＋COSMIC，Nix可用不等于Autonix环境可用。

唯一语言实施树D:/autostack/.wt/lang-1007/auto-lang，分支plan-1007-dev；共享Plan簿记在主检出。本轮不合并、不清理该实施树。实施材料统一D:/autostack/plan-artifacts/plan-1007/，登记owner=PLAN-1007、用途=1007-A原生验证/上游副本/外置target、status=in-flight；原始探针源码与结果不进仓。禁止junction/symlink。Cargo/colcon输出显式位于scope，绝不从语言根构建。

拟交付文档路径（worktree内新文件）：docs/design/ros2/provider-feasibility.md。它描述目标合同/研究结论；原始证据只在scope，摘要折叠到本Plan。SDK产品承载仓留待正式决定，本次不建新仓。

## 4. 需求分析与背景调查

授权历史：r1仅设计规划；当前用户明确授权A提前实施/独立worktree，并限定不合并、不改ACE核心、不绕M1门，需要业务设备时及时询问。未指定工期或模型；不派agent。

当前主检出HEAD 1169f135940e38e6a567826ce406785134e356e3；存在其他会话文档WIP，代码路径preflight无WIP。仅消费该master已合入基线，不加入他方未提交设计/代码。唯一树创建后记录实际base/branch。

只读确认：本机WSL Ubuntu-22.04为Ubuntu22.04.5 x86_64，/opt/ros/humble、rclpy/rosidl_parser/colcon、Rust1.97.1和Nix2.35.3存在；test_msgs未安装。用户确认本机WSL有ROS2，并选择传感器采集与数据处理。RMW实际实现、上游版本和可运行性由A记录；不据安装目录判互操作PASS。

取材：[总览](../specs/overview.md)、[ABI事实](../specs/auto-abi/shared-interface-and-scalar-bridge.md)、[装配现状](../specs/stdlib/design/ace-binding-and-assembly.md)、[M2分母](../specs/ace-migration/m2-denominator.md)。Design55 §1.1明确945–948（含前探）等待M1-TAG；A不承接其任何任务。其余来源及Autonix ROADMAP blob见Design57 §2。B开工时重核当前Spec/接口，不继承A原生探针为ACE证据。

## 5. 详细设计

传感器方向优先研究sensor_msgs/Image、PointCloud2、Imu及header/time/QoS与二进制缓冲区；实际首消息待设备决定。研究类型长度/字节序/stride/field offsets和bounded sequence，不预先承诺特定传感器/零拷贝/频率。Service/Action探针只验证通用任务能力，不能代真实传感器业务验收。

### 官方示例原生预验证（r3增补）

本轮用户要求新增第一组计划/路线，仅修改文档；原A-only/no-merge授权保持，不在本轮运行新例子，不新增GUI/安装权限。T-A07负责官方包/节点/接口/调用方向库存和反例合同；T-A03在后续获准的原生验证中优先选官方headless对端补Rust客户端方向。turtlesim的Pose/Spawn/RotateAbsolute可先作接口调查；实际Qt节点启动必须先有具名运行环境与对应授权，不能绕当前GUI停止点。T-A04已完成的五种传感器研究证据保留；它不包含新增官方类型，也不被新任务冒充覆盖。

### 官方示例输入的有限交接

设备/生产负载/Autonix最终合同不能卡住官方例子。B新增T-B05先冻结官方例子所需ROS/RMW/实验平台/SDK仓与公共API/类型身份/资源/功能样本预算及实际ACE接缝来源，形成有限输入切片；T-B06独立复审其实现/反例与原required的边界，T-B07在未来获得merge授权后核同源落主交接。下游1008/1009可消费该具名切片，不必等A02/A05/B03/B04的最终设备/部署合同。阶段交接不把整个1007标完成，不改变AC-01..06或R06-10..12最终义务；整体Plan仍executing，唯一树保留。

B05/06/07均属B，当前未授权实施或合并，仍需M1正式tag和B01/B02所需正式ACE接口。未经review/正式落主的A分支、草案或B05候选不能作为下游已交来源。1008/1009 frontmatter的1007依赖按此具名切片核对；1011/1012的真实业务和最终发行仍等待完整相关合同。

### ROS数据路径专门适配（本轮仅规划）

数据路径调查与预算：新增T-A08只处理原生路径/类型支持表示、源buffer/loan能力/隐式C↔Rust转换的调查与有限计量配方；本轮未执行，不把原A04已完成的schema/值检查当复制计量。B05先冻结官方例子所需受检buffer/owner/模式与账目接口；B03/B04补实际传感器负载、额外复制/编码预算和原生基线。需改ACE、启用新RMW/系统shared-memory配置、安装工具或超出已授试验范围时停该腿，不借A实施。

按[Design57 §12](../design/57-auto-ros2-sdk.md#12-ros2传感器数据的专门适配与低复制合同2026-11-12仅规划)核DP-01..08，元数据/payload、provider转换/FFI/队列/应用变换/RMW编码分账；unobserved标unknown。借用不能牺牲所有权/取消安全，RMW零拷贝仅对实际消息/profile证明，不普遍承诺。

### 规范增量

| delta_id | add/modify/retire | target | before/after rule | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | add | docs/specs/ros2-sdk/platform-and-provider.md（拟新增） | 目前无已交SDK平台规范；B最终核验/独立review/获准merge后只沉淀受验事实和拒绝集 | A不合并、不发布canonical支持声明 | AC-01..06 |
| SD-02 | add | docs/specs/ros2-sdk/official-example-input.md（拟新增） | 当前无正式输入切片；未来独立review且获准落主后只记官方例子平台/API/来源及明确排除 | 不让设备/发行合同反向阻塞教程，也不假称完整SDK交付 | AC-08..10 |
| SD-DATA | add | docs/specs/ros2-sdk/platform-and-provider.md（拟新增部分） | 增加本包负责的DP数据表示/复制编码账/所有权/能力与拒绝模式，仅实际交付后沉淀 | 防SDK适配退化成重复转换或不安全借用 | AC-DATA |

A只写研究/目标合同与Plan摘要，不更新现状Specs。touched_goals仍为空，不凭历史伞形文档生成未存在目标ID。

## 6. 测试设计

| Case / owner | input→entrypoint | distinguishing oracle | boundary |
|---|---|---|---|
| V-DATA / AC-DATA | 不同大小Image/PointCloud2、原生转换/borrow开关、源buffer生命周期；先冻结计量窗口和样本，受控加一次复制/编码须可见；未知计数不填0；入口：原生客户端/类型支持→宿主buffer的路径/来源与所有权，借用和owned模式，必要复制/编码及可测方法 | DP规定的实际数据/资源/调用与独立负控观察；禁止只自报计数或模式flag | 当前未执行；不以既有小消息/原生绿核销 |
| V-A01 / A01 | 已有WSL/工具/ROS库→只读preflight | 报实际版本/来源/缺项，不以缺可选包冒整个ROS失败 | 环境事实，不是SDK通过 |
| V-A02 / A03 | 原生Rust节点↔独立rclpy/C++节点 | Topic载荷一致、Service响应相关、Action反馈/结果/取消状态独立核对；不只节点内自发自收 | 原生provider，非Auto/ACE |
| V-A03 / A03 | QoS不匹配、晚加入、有限队列、退出/重复关闭、参数/ROS时钟 | 合法正控仍可用，负控产生预期状态/拒绝；资源释放以进程/线程终态核，不只timeout | 选定WSL/RMW小规模功能，不报性能基准 |
| V-A04 / A04 | 已安装sensor_msgs/项目原生接口→ROSIDL parser | 字段/嵌套/sequence/数据缓冲布局与原生消息类型一致；缺接口明确记录 | 不生成Auto SDK/binding |
| V-A05 / A05 | Autonix候选、Nix/容器依赖和网络设备边界→profile研究 | 区分源码审查/求值/真实安装运行；没有镜像或设备不得称部署已通过 | 不更改发行配置、不构建ISO |
| V-A07 / A07、A03 | 官方talker/listener/AddTwoInts/Fibonacci及turtlesim接口库存→原生CLI/schema/provider | 包名/接口hash/角色与上游语义一致；先库存再验证，记录未装/未运行；原生Rust客户端接官方server不代Auto | A07合同研究；A03原生运行另列，Qt GUI仍守进入门 |
| V-B01 / B01..04 | 真实Auto源→受检Linux FFI→AV/A2R | ABI/provider错配命名拒绝，合法两端行为等价；资源线程/取消与负控按Design57 | B未授权/未实施，禁止拿A核销 |

A runner在材料scope内显式限定进程超时、消息次数、ROS_DOMAIN_ID及本机loopback，不接真实控制网络；probe退出码不代子项断言。保原红、环境归因和重放绿；原生样本小规模仅功能，不称R06-12负载验收。A零语言代码触面不跑cargo t/ACE/AG全套；Rust探针独立Cargo manifest/target，不加入语言workspace。B职责组候选仍为ace-foreign-contract/ace-abi及实际影响组，留待B进入核定。

## 7. 验收标准

| AC | owner_stage | outcome / method |
|---|---|---|
| AC-DATA | work | A08/B05/B03/B04落实本包§5/§6与DP责任；有真实payload/复制分配编码/生命周期/模式及正负控证据；未测项不写0，多次复制差额保留，阶段review与最终review均核覆盖 |
| AC-01 | work/B最终 | 原T-01完整平台/业务/API/预算合同冻结；A可先冻结实验基线，未知项具名，不替代最终决定 |
| AC-02 | work/A+B | 原T-02原生provider及ACE接缝分别验证；A只能交原生部分，Linux ABI/Auto前门留B |
| AC-03 | work/A+B | 原T-03部署可行性与本地运行合同保留；A源码/环境研究不替真实Autonix部署运行 |
| AC-04 | work/A+B | 原T-04反例/预算/命令与依赖交接齐；A临时探针规模不能替业务预算，未合并A不放行下游 |
| AC-05 | review | T-05独立核完整AC/R06责任、diff、遗漏/延期/workaround、warning/format/debug和SD-01；A自测不代最终review |
| AC-06 | merge | T-06按后续授权合入/沉淀/来源核对/清理；当前禁止执行 |
| AC-07 | work/A | T-A07官方包/接口/角色/停止点合同完整，缺项与原生/Auto两层覆盖分列；不由静态库存宣称样例运行通过 |
| AC-08 | work/B05 | 官方例子输入切片的实际SDK/API/ABI/类型/平台/资源与正负控来源齐，设备/产品预算/发行pending显式保留 |
| AC-09 | review/B06 | 独立核B05有限输入、来源、反例及未完成分母，无偷偷降低原required |
| AC-10 | merge/B07 | 未来获准落主后身份/规范/phase收据可核，下游只消费该切片；无授权不执行 |
| AC-A | work | A每项据V-A观察结果独立标完成或pending；交接无ACE写面、无M1门绕过、无merge、无虚报运行通过 |

本包原work任务同时承担§5/§6/AC-DATA，具体owner为A08/B05/B03/B04；review逐项核新增数据义务，不改变未受影响证据的适用性。

## 8. 执行步骤（唯一任务表）

| Task | batch / owner_stage | dependencies | action / result | AC / verification |
|---|---|---|---|---|
| [x] T-A01 | A/work | 当前授权 | 建唯一worktree、核branch/base、登记材料scope并盘点WSL/ROS/工具/包/RMW；不碰ACE/根构建 | AC-A/01；V-A01 |
| [x] T-A02 | A/work | 用户裁定2026-12-07：先冻结通用基线 | 实验基线已冻结（见§9“通用基线”）；真实设备/架构/发行版/负载与性能阈值、Autonix角色具名留B03，不冒最终冻结 | AC-01；具名基线＋缺项 |
| [x] T-A03 | A/work | A01；不依赖A02最终设备决定 | 锁定rclrs候选并实现原生Topic/Service/Action/参数/时间/关闭及QoS正负控，与独立原生对端运行；依赖缺失准确记账 | AC-A/02/04；V-A02/03 |
| [x] T-A04 | A/work | A01；可与A03并行 | 研究ROSIDL与sensor_msgs类型/缓冲布局，形成生成输入/类型身份/拒绝/复制预算候选，不生成正式Auto类型 | AC-A/01/04；V-A04 |
| [x] T-A07 | A/work | A01；本轮只规划 | 冻结官方包/可执行/真实接口与调用方向库存、源/版本/类型hash、OF/TS样本反例及GUI停止点；传感器研究不被替代，原生运行留A03后续，不生成Auto类型/不改ACE | AC-A/07；V-A07 |
| [x] T-A08 | A/work | A01及A03已有原生来源；本轮仅规划 | 调查并设计Image/PointCloud2原生buffer/表示转换/loan能力与copy/alloc/encode计量及加一次复制负控；原生有限试验依原授权，超范围/改ACE/系统配置停该腿；不以现有schema/小消息结果核销 | AC-DATA；V-DATA、DP-01/06/07 |
| [x] T-A05 | A/work | A01；不依赖ACE | 核Autonix锁定ROS userspace/原生Nix方案、host/container/设备/网络/GUI与更新恢复，具名指出哪些只有静态证据及所缺候选 | AC-A/03；V-A05 |
| [x] T-A06 | A/work | A01..05/A07/A08结果逐项核对 | 汇总来源/命令/反例/结果、API与sensor数据路径候选、缺项和B进入条件；分支保留，不交正式已合入依赖，不将未完成A项核销 | AC-A；范围/路径与证据检查 |
| [x] T-C00 | C/design | 用户裁定2026-12-07（r7） | 为五项ACE能力缺口撰写架构设计文档并登记设计索引：逐项合同、与967/968/978规范的衔接、代码插入点、分步与正负控；**用户确认设计后才允许实施** | 设计评审；未确认不写代码 |
| [x] T-C01a | C/work | r8裁定 | 隔离探针（不进产品）：用可控模拟provider验证执行器对外部完成端口能否正确挂起/唤醒——完成早于挂起、挂起后完成、取消与完成竞争、会话关闭后迟到、多任务同时等待；验收=无丢唤醒、无重复恢复、空闲无忙轮询、关闭能退出；记录外部事件与虚拟时钟的交错规则并验证同一轨迹可重放。若需重构调度循环，先回报证据与方案再定C01范围 | C01进入条件 |
| [x] T-C01 | C/work | C01a结论；r9裁定AV先行（**C01-AV已复审（r16/r17，`c031c21cf8`..`22de3b29de`）；C01-A2R已复审（r17，`5daf0c59f9`..`ff5b996c4a`）；native保持具名缺口**） | 外部事件唤醒：Auto能在语言级等待原生事件/完成端口（含非I32载荷），取消与代次安全。**r9拆分**：C01-AV先行（合同、`form=complete_event`、`SchedAwaitExternal`、AV执行器、轨迹），C01-A2R紧随其后，各自独立复审；native未裁定，登记具名缺口。范围见设计76 §9 | AC-C |
| [x] T-C02 | C/work | C00确认（**AV＋A2R＋真实OS线程cdylib均已独立复审（r19，`9819a78c77`..`7096987ae7`）；跨线程同步回调仍具名拒绝`i64::MIN`**） | 外部线程事件进入宿主的安全通道：由执行器tick派发、不跨线程直接重入；替代现行“跨线程回调具名拒绝”；具体范围以C00设计为准 | AC-C |
| [x] T-C03 | C/work | C00确认（**AV＋A2R均已独立复审（r18，`4a8eeaf9e0`..`a9eebef192`）；native保持`ERR_UNSUPPORTED`具名缺口**） | provider持有、代次受限、可跨await/队列保活的只读大容量缓冲视图与owner转移/显式物化；具体范围以C00设计为准 | AC-C；DP-03/04 |
| [x] T-C04 | C/work | C00确认（**WSL＋Aunix VM＋Windows均已独立复审（r20，`fe57584519`）；Aunix无预装`rustc`、`run_sys_script` Win32专属及Linux `native`/`A2R`缺口已具名记账**） | Linux上的provider装载、宿主facade与构建/运行目标；具体范围以C00设计为准 | AC-C |
| [x] T-C05 | C/work | C01–C04（**WSL ROS2 Humble＋Windows合同均已独立复审（r21，`bf30501570`..`14c0a6d510`）；C/RMW/FastDDS分配具名记`unknown`**） | ROS2 provider面（rclrs接入）与接口生成输入；具体范围以C00设计为准 | AC-C；DP-01 |
| [x] T-B01 | B/work | 新授权、M1正式tag/交付、所需967正式来源、C01–C04已审（**已验证并复审（r22，`6d8ad34fe5`）：Linux auto-bindgen/ABI/资源/cross-thread callback 契约非ignored 2/2 PASS**） | 检验Linux自动binding/shim、目标/ABI/资源/callback合同，不手写旁路 | AC-02；V-B01 |
| [x] T-B02 | B/work | B01、968/969/978等已交切片（**已验证并复审（r22，`6d8ad34fe5`）：0 ACE核心改动下 AV == A2R 17行同源一致 + 64KiB/1MiB large_allocs=0，`external_c_rmw_allocs=unknown`，live_after=0，absent/QoS=-110**） | 真实Auto源接缝与AV/A2R必要路径验证；没有能力不得补进ACE核心绕原owner | AC-02/04；V-B01 |
| [x] T-B05 | B/work | B01/B02、A03/A07；仍需B实施授权（**已冻结并暂存SD-02（r22，`f37a6af849`）：13 dpkg+13 IDL SHA256+`std_srvs/Empty`闭环+OF/TS/DP契约；待T-B07合入；R0/真实业务分母仍pending**） | 冻结官方样例所需实验平台/公共API/SDK仓/类型/资源和ACE正式来源；形成有限输入，不等待最终设备/Autonix合同 | AC-08；实际接口/普通消费者与反例 |
| [x] T-B06 | B/review | B05冻结提交（**已通过阶段独立复审（r22，`f37a6af849` §8）：仅限B01/B02/B05有限切片，明确不冒充T-05**） | 对该有限切片独立审查实际接口/来源/反例，保留完整R0及真实业务未决分母；不冒最终T-05完成 | AC-09；阶段revision/commit收据 |
| [x] T-B07 | B/merge | B06 pass及未来merge授权（**已完成（r24）：对齐`797928e392`、合入`master` `cbdd0622fc`、沉淀`SD-02` `docs/specs/ros2-sdk/official-example-input.md` (`98235ae3d2`)，解除下游`1008`/`1009`/`1018`/`1019`输入依赖**） | 核已审同源落主、SD-02与phase交接；保持executing/唯一树，刷新受影响身份；不归档/不删树，不冒最终T-06完成 | AC-10；下游输入来源；已完成 |
| [x] T-B03 | B/work | A02/03/04/05及B02（**已冻结（r23，`373e152576`）：常见示例+通用传感器样本、`x86_64`实测 vs `aarch64` RK3588/S100P `NOT_RUN`、Humble+`DP`通用预算、零ROS2工作区依赖**） | 冻结最终平台/provider/API/支持拒绝集、真实任务预算与SDK仓/命令；设备或部署未验不报完整 | AC-01/03/04 |
| [x] T-B04 | B/work | B03（**已冻结（r23，`373e152576`）：Aunix定位与未装ROS2交`PLAN-1012`、全量负控表与`1008–1019`交接表；已合入落主**） | 核全反例和Autonix真实可行性/职责组、形成1008–1012交接；未merge前仅待交付 | AC-01..04 |
| [x] T-05 | review | A+B work完整（**整计划独立复审PASS（r23，`373e152576` §7）：全量AC核对+5项只读审计零漂移+`D-1007-08..12`记债**） | 同一树独立复审；遗漏/延期/workaround具名记债，校验SD-01与冻结来源 | AC-05 |
| [x] T-06 | merge | 独立pass及未来merge授权（**已完成（r24）：同源合入`cbdd0622fc`、沉淀`SD-01`/`SD-02`/`SD-DATA` `98235ae3d2`、`wt-guard`清理树与暂存区并归档**） | 核已审来源合入、规范沉淀与Plan摘要；全路径对账、guard后清理/归档 | AC-06；已完成 |

| AC-C | C/work+review | 五项ACE缺口逐项有合同、正控与负控证据，三lane行为一致或在设计中具名差异；未实现项不勾选，B批只消费C阶段已审来源 |

phase C为r7新增，任务文字在C00设计确认后按设计细化；细化只改任务描述与验证方式，不减少AC-01..10、AC-DATA与R06义务。

原T-01→A01/A02/A04/B03；原T-02→A03/B01/B02；原T-03→A05/B04；原T-04→A06/B03/B04。原AC/required不减少，A/B不增加Plan状态。不把后续B/T-05/06勾上来制造A完成。

## 9. 复审记录与执行证据

2026-12-09 r24 merge/archive收据：stage=merge；outcome=archived（**`24/24` 终态**）；`PLAN-1299` 已于 `a5b99ece42`/`fda4a3f70f` 合入 `auto-lang` `master`。分支对齐提交：`797928e392f92d7d1189b649f4fd534e08293d9b`（`plan-1007-dev` 对齐 post-1299 / FFI-3A `master` `fda4a3f70f`，7 处过期 1299 冲突取 `master`＋6 处 FFI 共有文件双向合并且零冲突标记 `diff_check_exit=0`，根/ACE `Cargo.toml` 零 ROS2 依赖 `ros_deps_rg_exit=1`）；`master` 合入提交：`cbdd0622fc900c3d641fde2db2a69e5ba3f326fa`（`--no-ff`，89 涉及文件 / 77 merge summary 变更，`overlap=0`、`cached=0`）；规范沉淀提交：`98235ae3d24ef5cfa503ad024ca118e345dba4d4`。

### 对齐后终稿验证与规范哈希（`797928e392` / `98235ae3d2`）

- **Windows 侧复跑验证**：`auto-bindgen` 42/42、`auto-lang-ace-host --lib` PASS、`ace-foreign-contract` PASS、`ace-core --lib` 165/165 (+1 ignored)、`ace-av-core --lib` 130/130（串行与并行重跑均全绿）、`ace-a2x-rust --lib` 6/6 + `p1007_event_ports_a2r` 12/12 + `p1007_foreign_views_a2r` 3/3、`ace-av` `p1007_event_ports` 18/18 + `p1007_event_provider_threads` 5/5 + `p1007_foreign_views` 7/7、`ace-m2-build --lib` 3/3、`ace-native --lib -- --skip linux_lang` 34/34（8 `linux_lang` 按 2026-11-14 裁定归专用 Linux 环境）、`ace-abi conformance ffi_`（`--test-threads=1` 隔离全局回调状态）29/29；在 `rust_provider.rs` 为 `PLAN-1308` C/MSVC 入口补 `#[cfg(windows)]` 门控后最终重跑：`ace-abi --lib` **58/58**（3.13s）、`conformance p1007_event` **14/14**（2.34s）、`conformance ffi_2c` **4/4**（6.06s）。
- **WSL `Ubuntu-22.04` 终稿重跑**：`p1007_phase_b_linux_contract` non-ignored **2/2**（+1 ignored，1.34s，`ace-abi` 0 warnings）、live ROS2 Humble parity `--ignored` **1/1**（4.88s，`AV == A2R` 17 行一致、`64KiB`/`1MiB` `large_allocs=0`、`live_after=0`、absent/QoS `-110`、`external_c_rmw_allocs=unknown`）、`p1007_ros2_provider --ignored` **3/3**（3.37s）、`NO_STRAY_ROS_PROCS`。
- **Canonical Spec 落地（SHA256 验证）**：
  - `docs/specs/ros2-sdk/project.md`：`975a069d6e0cf22b2ab0f6e9aab6d525fd2cc886824331e012316698eb75c536`（1,843 bytes）
  - `docs/specs/ros2-sdk/platform-and-provider.md`（`SD-01` + `SD-DATA`）：`18774ae7dec5ccc96b46eb517c2eee6f179f7daea2666babcc7958bd6ee1c498`（4,510 bytes）
  - `docs/specs/ros2-sdk/official-example-input.md`（`SD-02`）：`f6d2d2334561af6ee89824023833f4acc7b3cc17efb52baa6b7e19738925f074`（3,788 bytes）
  - `docs/specs/overview.md`：外围与实验表登记 `[ros2-sdk](ros2-sdk/project.md)`。

### 全路径对账、清理与并发边界说明

| 原路径 | 处置 | 数量 / 字节 / 守卫结果 |
|---|---|---|
| `D:/autostack/.wt/lang-1007/auto-lang` | `wt-guard.ps1` `clean` (`exit 0`) → `worktree remove` + `branch -d plan-1007-dev` + 删空组目录 `.wt/lang-1007` | `wt_exists_after=False` |
| `D:/autostack/plan-artifacts/plan-1007/` | reparse 扫描 `0` → 整目录删除；刷新 `.retention/policy.json` (`status: deleted-at-merge`, 无 held) | **7,457 文件 / 1,345,260,997 bytes**，`artifacts_exists_after=False` |
| WSL `/home/visus/.cache/p1007-linux-target` | Linux 专用 Cargo target 缓存 → `rm -rf` 删除 | **21,889 文件 / 9,560,498,815 bytes**，`wsl_removed=True` |

- **并发工作区保留项（严格未动他方 WIP）**：主检出上 19 个并发会话已修改跟踪文件（含 `docs/plans/KNOWN-DEBT-AND-RISKS.md`）及未跟踪项（含 `docs/design/76-ace-demand-driven-streaming-pipeline.md`，与已合入的 `docs/design/76-ace-external-events-views-and-linux-provider.md` 同占 `76` 编号）均原样未碰；`D-1007-08..11` 债务（固定组 sqlite 准备缺失、`ace-av` 1800s 截止、`ace-native` `ERR_UNSUPPORTED` / Linux native 缺口、RK3588/S100P `aarch64` 与 Aunix ROS 2 Humble 安装实测延后至 `PLAN-1012`/硬件阶段）完整留存于本归档计划 §7/§9，供主检出 `KNOWN-DEBT-AND-RISKS.md` 空闲时按需合录与解决 `76` 编号重排。

2026-12-09 r23交接：stage=review（`T-B03` / `T-B04` 合同冻结与 **`T-05` 整计划独立复审 PASS**）；outcome=pass（待合入闸门 `T-B07`/`T-06`）；worktree_path=D:/autostack/.wt/lang-1007/auto-lang；branch=plan-1007-dev；frozen_code_commit=6d8ad34fe577ae881fab42b938026c5e0993a81e；official_example_doc_commit=f37a6af849709d7bb35ade88cae1f5fc3d65e37a；final_doc_review_commit=373e15257655cb7e89850a11b1444dbc4539a41b（`docs/design/ros2/platform-and-provider-contract.md` + `docs/design/00-intro.md`）。暂存规范路径（合入前未写 `docs/specs/ros2-sdk/*.md`）：`SD-01` + `SD-DATA` -> `docs/design/ros2/platform-and-provider-contract.md`、`SD-02` -> `docs/design/ros2/official-example-input.md`。Plan 状态推进至 `reviewed 22/24`；`next=暂停于合入门 T-B07/T-06（须先等 PLAN-1299 合入 master、master 19处并发未提交改动清理、以及解决 docs/design/76-ace-demand-driven-streaming-pipeline.md 与本分支 docs/design/76-ace-external-events-views-and-linux-provider.md 的 76 编号冲突；之后再将 plan-1007-dev 对齐最新 master 并合入沉淀 docs/specs/ros2-sdk/*.md 与入 KNOWN-DEBT）`。

### T-05 整计划独立复审收据（2026-12-09）

- **全量 AC 核对**：`AC-A` (`394af104d9`)、`AC-C` (`c031c21cf8`..`14c0a6d510`)、`AC-02` (`6d8ad34fe5`)、`AC-08`/`AC-09` (`f37a6af849`)、`AC-01`/`AC-03`/`AC-04`/`AC-DATA` (`373e152576`)、`AC-05` (`373e152576` §7) 全部核实 PASS；`AC-10`/`AC-06` 明确标为 pending 合入闸门。
- **只读审计验证（`D:/autostack/.wt/lang-1007/auto-lang`）**：
  - `git diff 6d8ad34fe5 -- crates/ experimental/`：空（冻结代码提交后零修改）；
  - `rg -n "rclrs|ros-env|rosidl|rmw" Cargo.toml experimental/ace/Cargo.toml`：`rg_exit=1`（0 匹配，根与 ACE 工作区零 ROS2 依赖）；
  - `Test-Path docs\specs\ros2-sdk`：worktree 与 master 均 `False`；
  - `rustfmt --edition 2021 --check` 4 份 1007 `.rs` 核心/测试文件：`rustfmt_exit=0`；
  - `rg -n "dbg!|<<<<<<<|>>>>>>>"` 8 份 1007 `.rs`（`checked_files=8`）：`hygiene_rg_exit=1`（0 匹配）。
- **两级硬件与 Aunix 诚实边界**：PC WSL `Ubuntu 22.04.5` (`x86_64` Humble AV+A2R) PASS、Aunix VM `x86_64` (`.so` `dlopen` 2/2) PASS；**RK3588 / RDK S100P (`aarch64-unknown-linux-gnu`) 标 `NOT_RUN`**，Aunix 上安装 ROS 2 Humble 依赖与 ARM64 实板验证交接 `PLAN-1012`；`external_c_rmw_allocs=unknown` 保持。
- **债务与合入前置候选（Merge 时入 `KNOWN-DEBT-AND-RISKS.md`）**：`D-1007-08`（固定组 sqlite provider 准备缺失）、`D-1007-09`（`ace-av` 负载下 1800s 截止超时）、`D-1007-10`（`ace-native` `ERR_UNSUPPORTED` / Linux native 具名缺口）、`D-1007-11`（RK3588/S100P `aarch64` 与 Aunix ROS 2 Humble 实测延后至 `PLAN-1012`/硬件阶段）、`D-1007-12`（`PLAN-1299` 先落主 + `master` 工作区清理 + 设计文档 `76` 编号冲突解决后才可执行 `T-B07`/`T-06`）。

2026-12-09 r22交接：stage=review（phase B 有限切片 `T-B01`/`T-B02`/`T-B05`/`T-B06` 完成，独立阶段复审 PASS）；outcome=in_progress；worktree_path=D:/autostack/.wt/lang-1007/auto-lang；branch=plan-1007-dev；base_commit=14c0a6d510（Phase C 收尾基准）；code_commit=6d8ad34fe577ae881fab42b938026c5e0993a81e（`T-B01`/`T-B02` 合同测试，仅改动 `experimental/ace/crates/abi/{Cargo.toml,tests/p1007_phase_b_linux_contract.rs}`，0 ACE 核心改动 / 0 workspace Cargo 依赖注入）；doc_commit=f37a6af849709d7bb35ade88cae1f5fc3d65e37a（`T-B05` `docs/design/ros2/official-example-input.md` + `docs/design/00-intro.md` + `§8 T-B06` 阶段复审收据）。实测验证（全部在最终编辑后重跑）：WSL `Ubuntu-22.04`（`/mnt/d/autostack/plan-artifacts/plan-1007/native/run_phase_b.sh` exit 0，`0` warnings on `p1007_phase_b_linux_contract`）：non-ignored `p1007_phase_b_linux_contract` **2 passed, 0 failed, 1 ignored**（2.41s）、ignored live ROS2 Humble AV/A2R parity **1 passed, 0 failed**（4.72s，`T-B02 ROS2 DUAL-BACKEND PARITY PASS: AV == A2R (17 lines, 64KiB/1MiB large_allocs=0, live_after=0, absent/QoS=-110 on both)`，`external_c_rmw_allocs=unknown`）、`p1007_ros2_provider --ignored` 回归 **3 passed, 0 failed**（3.25s）、`NO_STRAY_ROS_PROCS`；Windows `ace-abi --lib` **58 passed, 0 failed**（3.16s）、`conformance p1007_event` **14 passed, 0 failed**（3.81s）；`rustfmt --edition 2021 --check` exit 0（0 diff）。未建 `docs/specs/ros2-sdk/*.md`（遵守规范红线，仅在分支暂存 `SD-02`）；Plan 推进至 `executing 20/24`（`T-B07`、`T-B03`、`T-B04`、`T-05`、`T-06` 均仍 `[ ]`）。`next=暂停于 T-B07（B/merge，需用户显式 merge 授权与 PLAN-1299 对齐）及 T-B03/T-B04（需用户补充真实传感器/设备/架构/生产预算/Autonix 事实）闸门。`

2026-12-08 r21交接：stage=work（phase C / T-C05完成，Phase C `T-C00..T-C05`全部完结）；outcome=in_progress；execution_authorized=A＋phase C（未含B批与合并）；merge_authorized=false；Plan推进至executing 16/24。next=暂停于Phase C闸门，等待用户对Phase B（`T-B01..T-B07`/`T-05`/`T-06`）或`merge`的明确授权。

### T-C05实现与独立复审（2026-12-08）

- **代码与设计提交**：`plan-1007-dev` `bf30501570`（`ros2_humble.rs`、`rust_provider.rs`、`Cargo.toml`、`p1007_ros2_provider.rs`）、设计76 §14 `14c0a6d510`（基面`77db0cb9cf`）。
- **WSL / Windows终稿验证（格式化提交`bf30501570`重跑全绿）**：
  - ELF64检查：`libprovider_unit.so`包含全部`ros2_*_v1`动态导出，`DT_NEEDED`含`librcl.so*`与`libc.so*`；根/ACE工作区`Cargo.toml`零ROS2依赖。
  - Windows `ace-abi --lib` **58通过/0失败**（含`ros2_humble_imports_as_linux_manifest_and_rejects_tampered_shape`）；`conformance p1007_event` **14通过/0失败**（291 filtered out）。
  - WSL `ace-abi --lib` **1通过/0失败**；`p1007_ros2_provider`（`--ignored --test-threads=1`）**3通过/0失败**（5.63s）：`AddTwoInts`（42/-12，缺失`-110`）、`64 KiB`与`1 MiB` `Image`零拷贝（provider `large_allocs=0`、host `large_allocs=0`、`rclpy`校验和`OK`，C/RMW/FastDDS分配具名`unknown`；provider `_copy`与host `view_materialize`负控各`large=1, bytes=1048576`）、QoS/类型错配`-110`、`ros_shutdown`释放 unread 队列（`live_before=2 -> live_after=0`、`after_rel >= before_rel + 3`）、`NO_STRAY_ROS_PROCS`。
- **独立复审**：`rustfmt --edition 2021 --check` 0新增漂移；`ace-abi`在Windows/Linux均0新增编译警告；diff无调试打印或workaround。

2026-12-08 r19交接：stage=work（phase C / T-C02完成：AV与A2R外部provider线程完成＋有界订阅队列均已独立复审）；outcome=in_progress；execution_authorized=A＋phase C；merge_authorized=false；Plan推进至executing 14/24。next=T-C04（Linux `dlopen` provider装载、facade `cfg`放宽、`ac-build` Linux产物与Aunix VM验证）。`PLAN-1299`尚未并入`master`（HEAD `d9e91ec60a`为PLAN-1309 merge，仍有`cargo-nextest`运行）。

### T-C02实现与独立复审（2026-12-08）

- **代码与设计提交**：`plan-1007-dev` `9819a78c77`（实现＋真实OS线程cdylib/负控测试）、设计76 §12 `7096987ae7`（基面`a9eebef192`）。
- **核心契约与缺陷关闭**：
  - `ace-foreign-contract::event_host`：定义`AceEventHostCtx`（magic `0x4143_4545_5654_0001`、version `1`、`host_id`＋7个函数指针）、`SubOverflowPolicy::{DropOldest, DropNewest}`、`ViewReleaseReason::DroppedOverflow`、处置/推入状态码及`validate_event_host_ctx`。
  - `auto-bindgen`：新增`event_shim_prelude.rs`，仅对含`Event`/`EventUnit`/`EventView`的manifest emits，`ace_port_complete*` / `ace_sub_*`无外部链接符号依赖并在无效`ctx`调用`*_view`时先释放`owner` 1次再返回`-1`。
  - AV ＋ A2R：AV新增`EventSubTable`＋`AV_EVENT_HOSTS`（固定`AceEventHostCtx`指针传入`start_event`）＋`ace_port_complete`导出；A2R在`sched_rt.txt`新增`A2X_EVENT_HOST_CTX`＋`A2xSubTable`＋`a2x_sub_close_all()`。关闭`D-1007-07`与C01复审遗留项`F4`。
  - 同次捕获并修复`PortRegistryInner::complete`：事件端口在发布后尚未被`take_event`消费前再次投递现按`open.released || (event && published.contains_key(&port))`判`DropLate`。
- **终稿测试复验（`9819a78c77`）**：`ace-foreign-contract` 59 lib + 3 conformance、`auto-bindgen` 26/26、`p1007_event_provider_threads` 5/5（跨线程同步回调仍返回`i64::MIN`且0次进入Auto、Drop后迟到释放1次、`DropOldest`/`DropNewest`/取消竞态/`bump_generation`、空与篡改`ctx`负控）、`ace-abi p1007_event` 14/14（7例既有＋5 AV＋2 A2R真实OS线程cdylib端到端）、`p1007_foreign_views` 7/7、`p1007_foreign_views_a2r` 3/3、`p1007_event_ports` 18/18、`p1007_event_ports_a2r` 12/12、`ace-av-core --lib` 115/115、`ace-a2x-rust --lib` 6/6、`ace-native --lib -- --skip linux_lang` 34/34（8个`linux_lang`按2026-11-14裁定跳过）。
- **健康检查**：复审修复`EventSubTable::push_view`持锁早退`release`后，全部8个改动/新增`.rs`文件`rustfmt --check`均0 diffs，零新增编译警告，diff无调试打印或临时workaround。

2026-12-08 r18交接：stage=work（phase C / T-C03完成：AV与A2R `ForeignView` / `ByteView`均已独立复审）；outcome=in_progress；execution_authorized=A＋phase C；merge_authorized=false；Plan推进至executing 13/24。next=T-C02（真实provider线程异步完成与有界订阅队列，r8排序为C01→C03→C02→C04→C05）。`PLAN-1299`尚未并入`master`（HEAD `2394c1643a`，仍有`cargo-nextest`运行），后续对齐`master`时机在规划阶段定。

### T-C03实现与独立复审（2026-12-08）

- **代码与设计提交**：`plan-1007-dev` `4a8eeaf9e0`（实现＋AV/A2R双端测试）、设计76 §11 `a9eebef192`（基面`ff5b996c4a`）。
- **核心契约**：`ForeignView`＋`ViewReleaseFn`＋`ViewResidencyBudget`（64 MiB / 256 views）、`PORT_FORMAT` v3（`PortValue::View(u64)`）、`Completion::EventView`（`auto-bindgen` `form=complete_event ret=view`）、`CAP_VIEW = "platform.view"`与8个只读原语（`view_len`/`view_at`/`view_slice`/`view_share`/`view_materialize`/`view_buf_at`/`view_buf_free`/`view_close`）。`SourceProfile::Scheduler`仅准入`CAP_VIEW`原语；`av.rs`/`host.rs`将`auto.platform.view.*`路由到`ForeignViewTable`而保持其余`platform.*`原闸门不变；`ace-native`通过`SYS973_KINDS`给出诚实具名不支持（`ERR_UNSUPPORTED`）。
- **释放恰好一次复审**：核查`ForeignViewTable`与`A2xViewTable`所有6条路径（正常关闭、slice/share引用归零、取消/迟到`DropLate`、teardown/代次推进、物化后关闭视图、预算/过期代次拒绝），全部在释放`Mutex`锁之后经`released`守卫仅调用`release(owner)`一次。
- **终稿测试复验（`4a8eeaf9e0`）**：`p1007_foreign_views` 7/7、`p1007_foreign_views_a2r` 3/3、`p1007_event_ports` 18/18、`p1007_event_ports_a2r` 12/12、`ace-foreign-contract` 58+3、`auto-bindgen` 25/25、`ace-abi p1007_event` 7/7、`ace-av-core --lib` 115/115、`ace-a2x-rust --lib` 6/6、`ace-native --lib -- --skip linux_lang` 34/34（8个`linux_lang`按2026-11-14裁定归专用Linux环境，未跳过时唯一失败为含pre-1299 `await`的`scheduler_task_routes_to_sched_arm_instead_of_native_unsupported`）、`ace-core --lib` 156/156。
- **健康检查**：新增3个`.rs`文件0格式漂移；修改文件`rustfmt --check`均不高于基线；改动文件与新增测试零新增编译警告；diff内无调试打印、冲突标记或临时workaround。

2026-12-08 r17交接：stage=work（phase C / T-C01完成：C01-AV与C01-A2R均已独立复审）；outcome=in_progress；execution_authorized=A＋phase C；merge_authorized=false；Plan推进至executing 12/24。next=T-C03（`ForeignView`与`ByteView`，r8排序为C01→C03→C02→C04→C05）。合并前仍须待PLAN-1299落主后将`plan-1007-dev`对齐至最新`master`。

### C01-AV证据定案与C01-A2R实现复审（2026-12-08）

- **C01-AV证据定案**：冻结提交`c031c21cf8`的五个固定组中，适用用例全部到达终态且**零C01-AV引入的失败**（另外3例基线存量`wave9c_1279`、`stdlib_autodown_1291`、`p116_bool…`已在基线`7c934ddd17`回放证实相同失败，`crypto_1229`/`crypto_x509_1245`单独串行通过）。在`PLAN-1299`正在执行最终`cargo-nextest`门禁且`master`已前移的情况下，按实质无回归接受C01-AV为已复审；`cargo t ace-av`仍如实记红，D-1007-08/D-1007-09保留为merge时入KNOWN-DEBT的候选。
- **C01-A2R实现**（`plan-1007-dev` `5daf0c59f9`、设计76 §10.9 `ff5b996c4a`）：
  - `a2x-rust/src/foreign_bridge.rs`：`decl.is_event()`（1–4 `I32`、`Pure { ret: I32 }`）生成`extern "C" fn(ctx: i64, port: u64, args: *const i32, argc: u8) -> i32`与`a2x_foreign_<name>`，经`a2x_sched_event_start(..., decl.is_event_unit())`接入；域外签名具名拒`a2r.foreign-unsupported`。
  - `a2x-rust/src/sched_rt.txt`：新增`A2xEventDisposition`、代次标记`u64`端口（`(generation << 32) | seq`）、4096条有界墓碑、`a2x_sched_event_start`（锁外调用start）、`a2x_sched_event_complete_i32`/`status`/`unit`及`ace_a2r_port_complete`、`a2x_sched_cancel_event`、`a2x_sched_reset_for_next_run`；更新`a2x_sched_detach`/`a2x_sched_drain`（设`draining`、关闭后台等待端口、推进代次）。
  - `a2x-rust/src/lower_coll.rs`/`lower.rs`/`provider.rs`：非调度模块（`!has_sched_ops()`）拒`a2r.foreign-unsupported`；`lower.rs`补充`VTy::Unit => "a2x_un_unit"`。
- **C01-A2R验证**（`5daf0c59f9`，`-j 2`避让`PLAN-1299` nextest）：
  - `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-a2x-rust --test p1007_event_ports_a2r`：12通过/0失败（并发task、普通语言通道`lang_channel`、早完成、`ret=unit`、拒绝`-7`/启动失败`1`、status完成失败、取消与迟到`DropLate`、后台`go`被`drain`关闭、跨代次安全`gen=1`不唤醒`gen=2`、非调度拒、桥接单测）。
  - `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-a2x-rust --test a2r_rich_foreign_bridge_1250`：2通过/0失败。
  - `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-a2x-rust --lib`：6通过/0失败（字节身份与既有运行时无回归）。
  - `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance p1007_event`：7通过/0失败（AV 4例＋A2R真实`auto-bindgen`+`rustc cdylib`+`-l f0_text_provider` 3例）。
- **C01-A2R独立复审**：逐条核对验收通过；改动现有文件`rustfmt --check`漂移段数与基线`22de3b29de`相同（3/6/1/0/0），新建`p1007_event_ports_a2r.rs`已格式化且`--check`通过；`ace-a2x-rust --tests`与`ace-abi --test conformance`零新增警告；diff无调试打印/冲突标记/workaround。

2026-12-08 r16交接：stage=work（phase C / C01-AV已复审，口径待确认）；outcome=in_progress；execution_authorized=A＋phase C；merge_authorized=false；Plan保持executing 11/24。**停止点**：固定组证据的口径与批准字面有出入（基线存量5例而非1例），请用户确认；确认后进C01-A2R。落地顺序：PLAN-1299须先合并（`plan-1299-dev`已并入本分支；1299当前在rebase，头`f5d507d4b3`，本分支合入的是其旧头`7c934ddd17`，合并前需再对齐）。

### C01-AV冻结收证与独立复审（2026-12-08）

**冻结提交**`c031c21cf8`；其后`79f3f0783a`（`av.rs`事件臂rustfmt排版，漂移回到基线的50段）、`12680b9f50`（代次安全用例）、`22de3b29de`（设计76 §10.8）。后三者不改语义；固定组证据取自`c031c21cf8`。

**固定组**（`python scripts/fixed-tests.py ace-source ace-foreign-contract auto-bindgen ace-abi ace-av`，`--prepare-only`后`--run-prepared`，总耗时1958秒；收据`plan-artifacts/plan-1007/freeze-receipts/results.json`，日志`logs/c01av-freeze-*.log`）：

| 组 | 首跑 | 补跑 |
|---|---|---|
| ace-foreign-contract | 通过 | — |
| auto-bindgen | 通过 | — |
| ace-abi | 405/407（8跳过） | 缺`ace_std_sqlite.dll`的2例补建后2/2通过 |
| ace-source | 1326/1327（1跳过） | `p116`仍红 |
| ace-av | 1800秒截止，到达2358/2425：2345通过、12失败、1忽略 | 未到达67例＋11失败共78例同配置补跑：74通过、4失败 |

**仍红5例的定性**：

- 基线存量4例：`wave9b_1278`；`wave9c_1279`、`stdlib_autodown_1291_ffi_parity_coverage`、`p116_bool_properties_emit_the_boolean_branch_shape`——后三例在**基线检出`7c934ddd17`**（本分支去掉1007改动）上以相同方式失败（`i64: A2xCollElem`未满足；avc模块21≠20；每分支压入0≠2）。基线检出建在`D:/autostack/.wt/lang-1007/auto-lang-base`，wt-guard clean后已移除。
- 负载1例：`crypto_x509_1245`首跑与补跑均超时间预算；`crypto_1229`同样。两例单独串行重放通过（8.4s、90s）。
- 补跑中转绿6例（`error_testing_1237`、`sys973_v03`、`v02_d06`、`wave9a_1276`为负载；`sqlite_1301`×3为缺DLL）。

**口径**：批准的是“适用用例全部有终态且唯一失败可归因于`wave9b_1278`”。实际基线存量为5例——`wave9c_1279`、`stdlib_autodown_1291`、`p116`来自合并进来的新master与1299分支，`crypto`两例是负载。按“新增失败先查明”已全部查明，均非C01-AV引入；但字面上超出了批准的口径，**未擅自视为已接受**。`cargo t ace-av`如实记红。

**独立复审**：

1. 验收逐条核对——语言级等待、非I32载荷、取消、迟到完成、重放、drain有用例；**代次安全没有直接用例**，已补（端口id跨运行相同，旧代次完成`DropLate`，新运行不被唤醒）。事件用例18/18。
2. 健康——改动文件零新增编译警告（现存4条警告在未触碰文件，基线自带）；无调试打印/冲突标记；`av.rs`有4段我的代码漂移，已修，其余逐文件与基线相同。
3. 遗漏/延后/workaround——无。`rust_import.rs`的`unreachable!("filtered above")`核对为不可达。

**过程记录**：固定组入口三次未能启动/中断——先是D盘可用空间低于2GiB守卫，其后磁盘清理与准备构建两次相撞（构建缓存被删）；清理结束后重跑成功。本计划未清理任何非自有目录。

**债务候选**（merge时入KNOWN-DEBT）：D-1007-06、D-1007-07（见r15）；D-1007-08固定组准备步骤不构建`ace-sqlite-provider`，`sqlite_1301`三例与abi两例在冻结配置下必然先红；D-1007-09`ace-av`在负载下撞1800秒截止，HTTP重用例饥饿（本轮补跑78例即耗时1853秒）。

2026-12-08 r15交接：stage=work（phase C / C01-AV）；outcome=in_progress；execution_authorized=A＋phase C；merge_authorized=false；Plan保持executing 11/24。**停止点**：固定组证据因磁盘空间未收齐（见下），收齐并独立复审后才标C01-AV reviewed、才进C01-A2R。

### r14后用户裁定（2026-12-08）

`ret=unit`先走更小路径：`f.wait`语句＋现有`SchedAwait`＋closures profile零宽临时槽；源码与PLAN-1299对齐；A（无结果槽指令）只作走不通时的后备。保留unit作业的启动拒绝通道：Rust provider继续返回`i32`启动状态，`ret=unit`单独声明等待结果。验收同时覆盖`Unit`完成后恰好恢复一次、启动拒绝时`.wait`返回具名错误。

### C01-AV片3c收据（2026-12-08）：`ret=unit`经`f.wait`结案

**结论**：复用路径经源码、MIR、ABC、AV执行跑通，r14“卡在MIR边界”的判断的前提（需要具名槽或新指令）不成立——`f.wait`作语句的结果槽是`SlotKind::Temp`，PLAN-964已放行。设计76 §10.7。

**改动**（计划分支）：

- `7ae9dd0e51` 合并`plan-1299-dev`（`.wait`语法），无冲突；唯一重叠文件`core/src/source/resolve.rs`自动合并。合并同时把本分支带到当前master。
- `0e30033104` bindgen：事件provider返回一律`-> i32`，`ret=unit`只声明等待类型，`()`返回按`rust-import.domain`拒绝；shim对unit作业透传启动状态。事件用例的`await`全部迁为`.wait`。新增源码级3例、真实管线2例。事件用例的启动记录由全局改为每次运行一份（并行隔离缺陷，既有用例此前侥幸未触发）。
- `c031c21cf8` 复审修正：删除过期注释与常量。**冻结提交**。

**验证**（`c031c21cf8`；合并与迁移部分在`0e30033104`上执行，两者差异仅bindgen注释/常量与一条测试注释，`cargo test -p auto-bindgen`在`c031c21cf8`重跑24/0）：

| 项 | 结果 |
|---|---|
| `cargo test -p auto-bindgen` | 24通过/0失败 |
| `cargo test -p ace-av --test p1007_event_ports` | 17通过/0失败，连跑6次稳定 |
| `cargo test -p ace-abi --test conformance p1007_event` | 4通过/0失败（真实rustc cdylib） |
| 格式 | 4个改动rs文件`rustfmt --check`干净 |
| 固定组`ace-source`/`ace-foreign-contract`/`auto-bindgen`/`ace-abi`/`ace-av` | **未执行**：`fixed-tests.py --prepare-only`被守卫拒绝（`less than 2 GiB free before Cargo workload`）；D盘681G已用约679G，可用在1.7–5.6GiB间波动，另有会话在构建 |

**验收覆盖**：`let f = p1007_start(1001)`＋`f.wait`——`Unit`完成后恢复一次、端口释放一次、二次完成`DropLate`、信号唤醒<150ms；拒绝（-7）与启动失败（1）在`.wait`处具名报错且其后代码不执行；真实管线`begin(-5)`→`status -5`、`begin(1)`停驻至取消。负控：绑定/打印unit等待的值被拒。

**独立复审发现**（已修）：过期注释、常量`ok_arm`、一条测试注释与所测内容不符。无遗漏子项；无workaround。

**债务候选**（merge时入KNOWN-DEBT；该文件master上有用户未提交改动，不在worktree改）：

1. D-1007-06：`let f = <事件调用>`后不等待不报错（i32与unit事件相同），future由drain关闭。1299的“不得丢弃未等待future”只约束裸调用语句。本阶段不收紧。
2. D-1007-07：真实管线上“`Unit`完成后恰好恢复一次”未覆盖——真DLL完成端口需C02的`ace_port_complete`；真实管线只覆盖到停驻与拒绝。

2026-12-08 r14交接：stage=work（phase C / C01-AV）；outcome=in_progress；execution_authorized=A＋phase C；merge_authorized=false；Plan保持executing 11/24。**停止点**：`ret=unit`的源码层需要新增MIR指令或放宽PLAN-862不变量，待用户裁定；裁定前C01-AV不标reviewed、不进C01-A2R。

### r13后用户裁定（2026-12-08）

1. drain维持现有语义：main退出时未决外部端口与无人应答的ask同样置Closed，等待方收到“task closed without replying”，迟到完成记DropLate。结案。
2. 固定组允许本阶段一次性例外：代码冻结后在同一提交、同一测试配置下补跑未到达的用例；全部有终态且唯一失败可归因为基线`wave9b_1278`即接受本阶段证据。`cargo t ace-av`仍记红，超时与存量失败单独跟踪；出现新增失败先查明再放行。
3. `ret=unit`按原范围补齐，用provider声明、bindgen与Auto `await`串一条验收用例；`ace_port_complete`仍归C02。顺序：补齐`ret=unit`→冻结提交上收齐证据并独立复审→标C01-AV已复审→C01-A2R。

### C01-AV片3b收据（2026-12-08）：`ret=unit`到MIR边界

**改动**（计划分支）：`3fac52bf74`——合同`Completion::EventUnit`与`SourceDecl::is_event_unit`；`source_sig`/`source_sig_readonly`对unit事件给出`Deferred(()->Unit)`；bindgen接受`form=complete_event ret=unit`（provider写`-> ()`，`()`返回仅在带宿主通道时放行），shim对unit作业固定返回0；加载器把`EventUnit`绑成Event可调用。`f1c4f53e1b`——设计76 §10.6。

**设计说明**：事件条目的资源`ret`是启动status通道（i32），不是`await`到的值；`await`到的值由完成种类决定。没有给`ResOut`加Unit变体（90余处匹配且牵涉物理计划）。

**结果**：`cargo test -p auto-bindgen` 24通过/0失败（新增2例：unit导入与shim；4种不匹配形状的具名拒绝）。回归：`ace-core`1327、`ace-source-query`186、合同59、`ace-av-core`184、调度20、事件用例14、真实管线2，均0失败；格式漂移与基线逐文件相同；`parser.rs`无改动。

**卡点（停止）**：用户要求的验收用例“provider声明→bindgen→Auto `await`”在源码层无法成立——

- `await f`作语句被CST拒绝（`source.syntax: expected statement, found await`）：调度面走CST语法项目，表达式语句起始只允许ident/true/false/int。
- `let v = await f`过语法，但降级出的`SchedAwait`带unit结果槽，被`mir.unit-placement`拒绝（PLAN-862：unit零宽，只能是入口返回操作数）。

我试过给手写解析器加await语句分派：对调度面不生效（它走CST），已撤回，未进入提交。

**需要用户裁定的设计选择**（设计76 §10.6）：A 新增无结果槽的`SchedAwaitUnit`指令与opcode（含两套解析器放行await语句；A2R/native日后再接）；B 放宽`mir.unit-placement`允许零宽临时槽（改动小，但动PLAN-862不变量）；C `ret=unit`不在C01交付，登记具名缺口（`EventUnit`在合同及以下各层成立、源码层不可达）。未采纳把unit在类型层伪装成i32。

2026-12-08 r13交接：stage=work（phase C / C01-AV）；outcome=in_progress；execution_authorized=A＋phase C；merge_authorized=false；Plan保持executing 11/24。next=在`71faf1b63b`上重跑固定组（或由用户裁定以“a09ff7119d全覆盖＋其后仅小改”为准）→C01-AV标reviewed→C01-A2R。

### C01-AV复审发现的处理（2026-12-08）

**改动**（计划分支）：`71faf1b63b`——F1 drain改回按用户接受的规则；F2 `source_sig_readonly`补事件分支；F3 正数status的文档；F5 保留具名错误码；F6 drain段重写；F7 drain时即释放注册表端口；F8 新增非调度面用例；F9 仅为已受理作业登记端口；F12 修字符串。`62a15a4731`——设计76 §10.5。

**F1的说明**：这不是实现缺陷，是我对已接受规则的一处未申报偏离——我给了外部作业一条自认为更贴切的失败消息，却没把它当偏离提出来。用户在复审后未被明确问及即未表态，我按事先说明的默认（改回）处理。**若用户希望对外部作业用专门消息，那是对“main退出沿用drain”规则的修订**，需另行记录后实施。

**结果**：`cargo test -p ace-av --test p1007_event_ports` 14通过/0失败（新增：非调度面调用事件函数为具名`Infra`且作业不启动；事件作业活过main时被drain关闭、之后到达的完成为`DropLate`、端口释放一次）。回归：`ace-core`1327、`ace-source-query`186、合同59、`ace-av-core`184、bindgen 22、调度20、真实管线2，均0失败；`av.rs`格式漂移由基线728行降到714行；警告数与基线相同。

**未处理的发现，登记为债务候选**（`KNOWN-DEBT-AND-RISKS.md`在master工作区有用户未提交改动，未直接写入；merge前须登记）：
1. 宿主导出`ace_port_complete`缺失——真实provider DLL尚不能从自己线程完成端口（C02范围）。
2. `ret=unit`未端到端可达（`ResOut`无Unit，bindgen要求`ret i32`）。
3. `verify.rs`对Deferred型foreign结果没有专门规则（现有校验只是不拒绝）。
4. 合并编译入口未覆盖source-query路径。
5. native/A2R无外部事件支持——§9.5的“仅AV”具名缺口，须落规范。
6. `ctx`写死为0（F4）。
7. `FACTS_FORMAT`未升版而`FnFact`为`deny_unknown_fields`：旧二进制读新manifest会硬拒绝（F11）。
8. 取消的completion-export端口墓碑无上界（存量，非本步引入）。
9. 重放的来源是注册表事件日志（依赖观测开关），不是执行器轨迹。
10. bindgen里一个有守卫的`unreachable!`（F10）。

**固定组补跑**：`a09ff7119d`上未到达终态的68例，用组内同一nextest配置与过滤表达式单独执行：**68通过/0失败**，耗时2106秒。至此该提交上2310例全部有终态，失败仅基线存量`wave9b_1278`一例。组本身仍为红（1800秒截止＋存量失败）。**注意**：本条的覆盖对象是`a09ff7119d`；其后的`71faf1b63b`改了drain、只读签名与事件调用臂，尚未重跑固定组。

**环境性失败**：`ace-m2-build`的`py_project_1107`三个A2py用例在本轮观察到偶发失败（`python interpreter unavailable`），未在基线重放。

### C01-AV独立复审记录（2026-12-08，范围`e18087b61c..a09ff7119d`）

**方式**：只读复审任务，逐项对照设计76 §8–§10与本计划三份收据；不构建、不运行，通过与否只核对测试是否存在且断言是否成立。**结论：yes-with-follow-ups，尚不能标reviewed**——固定组未出结果、片3未做、下列发现未处理。

**核实为真的部分**（按代码阅读）：无丢唤醒（`complete`持锁插入并通知，`wait_events`在同一互斥量下先查后等）；虚假唤醒不会自旋；事件端口每条 settle路径恰好释放一次，失败的启动被二次cancel是无害空操作；有界墓碑不会淘汰活端口；探针与`c01a-probe`无残留；新增范围内无`todo!`/`dbg!`/`println!`/`#[allow]`；合并入口此前无人以`(Scheduler, Some(provider))`调用，且不会二次脱糖；`FnFact`的32处构造点中除bindgen外全部写`None`，既有manifest字节不变。

**发现**：

| ID | 级别 | 内容 |
|---|---|---|
| F1 | major | drain把main退出后仍未决的外部端口置为`Failed("external job cancelled: main finished")`，而用户未提异议、按建议实施的规则是“沿用drain，端口置Closed，等待方得到task closed without replying”。这是一处**未标为待用户知悉的偏离**，与§10.1的opcode偏离不同，我没有把它当偏离提出来 |
| F2 | major（潜伏） | `source_sig_readonly`没有事件分支：typecheck与HIR定型看到事件函数结果是`I32`，而resolve把调用点定为`Deferred`，两个权威对同一声明不一致。现有用例未踩到 |
| F3 | minor | “启动status为正数＝启动失败”已实现，但provider作者能读到的文档（`EventStartFn`、bindgen报错文案、设计76 §9.2样例）都没写 |
| F4 | minor | `ctx`写死为0 |
| F5 | minor | 事件调用臂把非Panic的拒绝一律写成笼统的“rejected before it started”，丢了具名错误码 |
| F6 | minor | drain那段的`origin:`字面量缩进错位；收据里“`av.rs`格式漂移与基线相同”一句对此不成立 |
| F7 | minor | drain之后、teardown之前，迟到的完成仍判`Publish`而非`DropLate`；只经注册表API可观察，对等待方无影响，但与§9.3“之后到达的完成按DropLate丢弃”不完全一致 |
| F8 | minor | 非调度模块里调用事件函数返回具名`Infra`，但没有用例覆盖 |
| F9 | nit | 被拒/失败的启动仍把端口id留在`ext`里 |
| F10 | nit | bindgen里新增了一个有守卫的`unreachable!` |
| F11 | nit | `FnFact`是`deny_unknown_fields`且`FACTS_FORMAT`未升版：旧二进制读到带`completion`的新manifest会硬拒绝（仅前向兼容） |
| F12 | nit | 测试里一处跨行的panic字符串 |

**固定组`ace-av`在`a09ff7119d`上的结果（2026-12-08）——整组未通过，不记PASS**：`python scripts/fixed-tests.py ace-av --prepare-only`后`cargo t ace-av`，组exit=1，总耗时2629秒。nextest在1800秒截止被杀（exit 124），执行2242/2310，68例未到达终态；已执行的2242例中失败仅1例：`wave9b_numerics_1278::wave9b_1278_bigint_decimal_stats_linalg_six_backends`（170秒，与C01a时同一例、同一原因，已在基线树上归因为存量）。**本步改动未引入新的失败，但固定组作为门禁仍是红的**：截止超时与该存量失败都不属于本步，本步也没有去修。68个未到达的用例已用同一配置单独补跑，结果另记。

**需在规范沉淀时更新的行**：`m2-host.md:34`（合同仍写`completion-port/1`）与`:222`（完成形态无`complete_event`）；`auto-bindgen/project.md:20-25`（形态与参数域）；`m2-scheduler.md:36-38`（`await`只描述任务应答端口，且须写明仅AV）；`av-rust-provider-coverage.md:124`（B-10）。

**处理计划**：固定组结束后处理F1–F9；F1按用户裁定处理（见下方待决）。F2、F3、F5–F9进片3；F10–F12与F11的版本边界随规范沉淀。

2026-12-08 r12交接：stage=work（phase C / C01-AV）；outcome=in_progress；execution_authorized=A＋phase C；merge_authorized=false；Plan保持executing 11/24。next=固定组`ace-av`结果→C01-AV片3→独立复审→C01-A2R。

### C01-AV片2c收据（2026-12-08）

**改动**（计划分支）：`ef5ad35e6b`——启动status为**正数**时`await`具名失败（生成shim把panic报告为1；片1只把负数当拒绝，正数会被当作已受理而端口永不完成）；`4638abe79d`——bindgen：`RustCompletion::Event`、宿主通道`EventCtx/EventPort`（`ctx: i64, port: u64`，只允许作为`complete_event`函数的前两个参数、不计入4参上限、对源码不可见）、`form=complete_event`的具名形状校验、启动shim `fn(ctx, port, args: *const i32, argc: u8) -> i32`（argc不符返回-1，panic返回1）、manifest只在Event时写`completion`；`a09ff7119d`——加载器把Event导出绑成`ForeignCallable::Event`，真实管线用例。

**结果**：

| 套件 | 结果 |
|---|---|
| `cargo test -p auto-bindgen` | 22通过/0失败（新增4例：正控形状与shim文本、5种域外形状的具名拒绝、宿主通道必须配事件形态、既有manifest字节不变） |
| `cargo test -p ace-abi --test conformance p1007_event_provider` | 2通过/0失败：真实注解→bindgen→生成shim→rustc cdylib→加载→AV调度执行 |
| `cargo test -p ace-av --test p1007_event_ports` | 12通过/0失败（新增正数启动status一例） |

**回答了设计76 §10.3的疑问**：注解`symbol=`必须是带点的逻辑符号（如`p1007.refuse.v1`），bindgen的`sanitize_symbol`导出物理名（`p1007_refuse_v1`）；桩表与物理导出名用后者。

**过程中的自身缺陷（均已由测试暴露并修正）**：（1）正数启动status被当作已受理（见上）；（2）修它时新分支一度把status 0也吞掉，12例中多数立即变红；（3）真实DLL用例首版访问冲突——我把加载DLL的`RawLibrary`放在被丢弃的局部里，DLL被卸载后导出地址悬垂，用临时打印定位到“崩在导出内部”后修正；这是测试缺陷，不是产品缺陷；（4）两次写出的测试文件含占位废稿，已删除重写，未进入提交。

**回归**：`ace-abi`过滤`source_foreign`36、`sys973`2、`f0_rich`3、`completion`1、`sdk`1、`rust`16通过；`ace-m2-build`67通过。**未通过/未执行，如实记录**：

- `ace-m2-build`的`p1123_*`两例失败：`prepared.missing: no provider closure at …/target/debug/avrs-tls`——本worktree未跑过该provider的准备步骤，报错发生在进入本步改动之前。**环境性，未在基线上重放**。
- `ace-abi`的`avrs_stdlib_1114::v01_avrs_core_values_via_rust_provider`观察到1次失败（`open_assembled_rs_stdlib_session`的构建/开会话步骤，provider构建线程panic），随后16次重跑全过。按位置归因于构建步骤，与本步执行路径无关；**观察到一次，未在基线上重放**。
- 固定组`ace-av`：在`a09ff7119d`上重跑中，结果待记。

**未做**：真实provider从自己线程完成端口（宿主导出`ace_port_complete`，属C02接线）；`ret=unit`；`source_sig_readonly`与`verify.rs`对Deferred结果的专门规则；合并入口对source-query路径的覆盖；native/A2R；规范沉淀；独立review。

2026-12-08 r11交接：stage=work（phase C / C01-AV）；outcome=in_progress；execution_authorized=A＋phase C；merge_authorized=false；Plan保持executing 11/24。next=C01-AV片2c（bindgen与shim）→片3→固定组→独立复审→C01-A2R。

### C01-AV片2a/2b收据（2026-12-08）

**新发现的现状**：调度源码与foreign源码此前是两个互不相通的编译入口，没有任何公开入口能编译“带task且调用foreign函数”的程序。设计76 §9.4的范围清单漏了这一项，本步补上合并入口`compile_scheduler_source_with_foreign`。

**改动**（计划分支）：`85e1fe392f`——`FnFact.completion`（`Sync/Async/Event`，默认None且None不序列化）、29处既有构造点补`None`、`SourceDecl::is_event`、`source_sig`把事件调用的结果定为`Deferred`；`cf4c7aeb28`——合并编译入口（core `adapter.rs`的`(Scheduler, Some(provider))`分派臂与`resolve_with_sched_foreign_source`）、源码级用例；`39d1b2f412`——设计76 §10.4。

**结果**：`cargo test -p ace-av --test p1007_event_ports` 11通过/0失败，连续3轮一致。新增两例：源码级`let f = p1007_fetch(1001)`/`await f`编译并执行、输出`9`；负控——事件结果不`await`当值用被拒、对普通i32 foreign结果`await`被拒。

**回归**：`ace-core` 1327通过、`ace-source-query` 186、`ace-foreign-contract` 59、`ace-av-core` 184、调度用例19，均0失败。`ace-core`警告与基线逐条相同（26条）；`adapter.rs`格式漂移行数与基线相同（523）。**未跑**：固定组`ace-av`、native/A2R lane、真实DLL provider路径。

**过程中的一次操作失误（已修复，无损失）**：在已提交的干净树上执行`git stash`后`git stash pop`，弹出了仓库里早已存在的他人stash条目（stash跨worktree共享），在4个无关文档（`docs/specs/auto-test-case/*`）上产生冲突标记。已用`git checkout HEAD --`恢复，确认工作树干净、无冲突标记、stash列表4条原样保留。该旧stash的内容未被丢弃或改写。

**未做**：bindgen识别`form=complete_event`与shim转发（`foreign_source`/`m2-build`接线）、`ret=unit`、`source_sig_readonly`与`verify.rs`对Deferred结果的专门规则、合并入口对source-query路径的覆盖、固定组、独立review、规范沉淀。

2026-12-08 r10交接：stage=work（phase C / C01-AV）；outcome=in_progress；execution_authorized=A＋phase C；merge_authorized=false；Plan保持executing 11/24。next=C01-AV片2（源码层类型与bindgen）→片3→独立复审→C01-A2R。

### C01-AV片1收据（2026-12-08）

**裁定**：AV先行，然后A2R（用户，2026-12-08）；native AC未裁定，不在C01内声称。

**改动**（计划分支）：`890e3b78ca`——`foreign-contract/src/port.rs`（`PortValue::Unit`，`PORT_FORMAT`→`completion-port/2`）、`av-core/src/foreign_exec.rs`（事件端口、`wait_events`/`wake`、重放、有界墓碑、`ForeignCallable::Event`与`start_event`）、`av-core/src/av.rs`（调度循环的外部端口：`ForeignCall`的Event臂、`SchedAwait`先拉取、wake pass刷新、空闲时在注册表上等待、drain与收尾）、`av/tests/p1007_event_ports.rs`＋`p1007_event_cases.rs`（9例）；探针`av_ext_probe.rs`、`c01a_ext_probe.rs`与feature `c01a-probe`已删除。`38cc92f7c3`——设计76 §10。

**对设计76 §3.1的偏差（待用户知悉）**：不新增`__sched_await_port`/`SchedAwaitExternal`/新opcode，外部作业复用“端口＋`await`”。依据：`await`对任何`Deferred`都成立；AV调度lane本就允许调度指令与foreign调用共存（§3.1引用的`admit_sched_unit`拒绝是native lane的行为）；§3.1称空闲的ABC区`0x4C-0x53`实际已全部占用。详见设计76 §10.1。

**结果**（`cargo test -p ace-av --test p1007_event_ports -- --test-threads=1`）：9通过/0失败，连续5轮一致。覆盖：挂起后完成由信号唤醒；完成早于挂起被保留；启动被拒与status完成令`await`具名失败；经`wake`与未经`wake`的取消都能退出；运行结束后迟到`DropLate`；按记录重放一致；重放耗尽为具名`Infra`。每个场景断言端口恰好释放一次。

**默认构建回归**：`cargo test -p ace-av-core --lib` 115通过/0失败（全量库测试）；`cargo test -p ace-av --features test-case-batch -- sched` 19通过/0失败；`cargo test -p ace-foreign-contract`全通过；`cargo check -p ace-av-core`警告与基线相同（3条存量）。**未跑**：固定组`ace-av`（留到C01-AV冻结提交）；native/A2R lane。

**过程中自己引入并纠正的缺陷**：（1）`wake()`初版只让等待重新计时，取消实际仍靠轮询；（2）`cancel`初版直接删端口条目，使2个存量完成端口用例变红（迟到完成从`DropLate`变成`UnknownPort`），已恢复墓碑。两者都由测试暴露，不是推断。

**片1的边界**：用例在MIR层把`ask`替换成`ForeignCall`后执行，未经源码层类型检查；源码里`let f = fetch(1)`的类型仍是`int`，`await f`会被resolve拒绝。`ret=unit`只在合同与注册表支持。未做：源码级可用性（片2）、源码级正负控（片3）、独立review、固定组、规范沉淀。

2026-12-08 r9交接：stage=work（phase C / C01a完成）；outcome=in_progress；execution_authorized=A＋phase C；merge_authorized=false；Plan保持executing 10/24。next=T-C01（范围按设计76 §3.1与§8的设计输入细化后实施）。未独立review、未合并。

### C01开工前核对（2026-12-08，设计76 §9，分支提交f8676ef473）

核对现状时发现设计76 §1的G1证据行有漏：`form=complete_async`已交付（m2-host规范、bindgen、m2-build测试），Auto源码可直接调用。实测其行为是宿主自起worker线程、**执行器线程阻塞等待**（`foreign_exec.rs`的`dispatch_completion`），在多链调度里会让全部链停摆，且调度单元本就拒绝foreign调用。缺口改述为“链挂起而非线程阻塞、provider线程发信号、非i32载荷”，C01定为对`complete_async`的扩展。

已提交评审的材料：`form=complete_event`注解样例（新具名域，不放宽F0；Auto侧沿用`await`）、外部等待与定时器并存的规则（建议：外部挂起时虚拟时钟冻结）、main退出时后台任务外部等待的语义（建议：沿用drain，端口置Closed）。**待用户决定**：native/A2R与AV同一步交付，还是AV先行。C01代码未动。

### C01a探针收据（2026-12-08）

**改动**（计划分支，默认构建不含）：`5491f2c407`——`experimental/ace/crates/av-core/src/av_ext_probe.rs`（探针注册表与钩子）、`av.rs`调度循环5处`#[cfg(feature = "c01a-probe")]`门控钩子（`SchedTables`两个门控字段、`SCHED_ASK`认领、`SCHED_AWAIT`先拉取、wake pass前刷新、空闲分支阻塞）、`av/tests/c01a_ext_probe.rs`（十个用例）、两个crate的feature与test登记；`416393e5d0`——设计76 §8。

**探针模型**：借`ask`作“启动外部作业”、`await`作“挂起”。完成由provider线程送入注册表，每次到达用`ace_foreign_contract::completion_disposition`分类；拉取即释放。阻塞用条件变量，250ms超时仅用于轮询cancel。

**结果**（`cargo test -p ace-av --features c01a-probe --test c01a_ext_probe -- --test-threads=1`）：

| 用例 | 断言要点 |
|---|---|
| completion_before_park_is_not_lost | stdout `7`；恢复1、释放1；`blocks=0` |
| completion_after_park_wakes_exactly_once | stdout `9`；恢复恰好1；第二次投递`DropLate`；超时唤醒0；拉取事件恰1条 |
| idle_executor_does_not_busy_poll | 700ms挂起，超时唤醒2–3次；总耗时≥700ms |
| provider_that_never_completes_exits_by_cancel | `Cancelled`；发布0、恢复0、释放1 |
| cancel_racing_completion_settles_exactly_once | 40轮×5次运行；每轮释放1、恢复≤1；终态Cancelled或Success（5轮合计201/200为Cancelled） |
| late_after_session_close_is_dropped_or_named | `DropLate`×1、`UnknownPort`×1；恢复数不变、释放仍为1 |
| three_jobs_reverse_completion_all_resume | stdout `60`；发布3/恢复3/释放3；拉取序1,2,3；轨迹=发布序3,2,1 |
| recorded_trace_replays_identically_without_blocking | 重放3次stdout与拉取序一致；`blocks=0`、超时唤醒0 |
| replay_with_a_missing_completion_is_a_named_error | `Infra`含“c01a replay exhausted”；未await的完成保留到收尾释放 |
| virtual_clock_freezes_across_external_wait | `block vclock=50`与`wake vclock=50`；恢复后`sleep(50)`照常完成 |

**默认构建**：`cargo check -p ace-av-core`警告数与基线相同（3条存量）；`av.rs`的`rustfmt --check`差异行数与基线相同（676行存量）。定向回归：`cargo test -p ace-av-core -- av` 83通过/0失败（7个target，101例被过滤未跑）；`cargo test -p ace-av --features test-case-batch -- sched` 19通过/0失败。

**固定组`ace-av`（默认feature）——未通过，不充PASS**：`python scripts/fixed-tests.py ace-av --prepare-only`后`cargo t ace-av`，组exit=1，总耗时2813秒。nextest在1800秒截止被杀（exit 124），跑到2235/2298，63例未到达；已跑部分仅1例失败：`wave9b_numerics_1278::wave9b_1278_bigint_decimal_stats_linalg_six_backends`（148秒，`generated.rs`编译错误`f64: a2x_runtime::A2xCollElem`不满足）。**归因**：去掉本步全部改动的基线树（35a6079426）上重放同一用例，同样失败（exit 101，同一E0277），属存量；与本步触面（cfg门控的调度循环）无关。63个未到达用例**未执行**，留待C01收尾时在冻结提交上重跑本组。另：第一次组运行与一次`git stash`重叠，结果作废未采用；本收据只记稳定树上的重跑。

**过程中的夹具修正（非执行器缺陷，如实记录）**：调度源码的`main`退出值恒为0，oracle须用stdout；provider线程的第二次投递需显式等待后才能读统计；唤醒延迟须从发布时刻起算而非阻塞时刻；“完成早于挂起”的发布若尚未被await，会保留到收尾才释放（这是期望语义，初版断言写错）。

**本步未做**：独立review；固定组完整通过；持续订阅的有界队列；native/A2R lane上的任何验证（探针仅AV）；三lane一致性。

2026-12-08 r8交接：stage=work（phase C / C01a）；outcome=in_progress；execution_authorized=A＋phase C（可改ACE核心，C01a为不进产品的隔离探针）；merge_authorized=false；Plan保持executing 9/23。next=T-C01a。

2026-12-07 r7交接：stage=design（phase C）；outcome=in_progress；Plan保持executing 8/23。A批8项全部完成（A02为通用基线口径）。用户裁定把五项ACE缺口收回本计划以phase C解决，并确认WSL可继续用于A类原生探针。next=T-C00：起草ACE能力设计文档并提交用户确认；C01–C05与B批在确认前不实施。未合并、未独立review。

2026-12-07 r6交接：stage=work；outcome=in_progress；execution_authorized仍为A-only，merge_authorized=false；Plan保持executing 7/17。B腿因能力缺口停止（见下方B进入门核查），B/T-05/T-06未实施，不进入execution_done/reviewed。next=A02等待用户提供设备/业务信息；B等待下列ACE能力的已审已落主来源与B实施授权。

### 1007-A r6执行收据（2026-12-07）

- 实施树：`D:/autostack/.wt/lang-1007/auto-lang`，branch=plan-1007-dev；原提交394af104d9变基到master `084c51355a`，当前code_commit=`6a5e24ccd7`（基于master 084c51355a）。变更仅 `docs/design/ros2/provider-feasibility.md`（SHA256 `56409d529d36ccea784b5eca47f2ab26d53c0ed550a71f2102fc094bffc299d3`）与 `docs/design/00-intro.md` 一行索引；crates/experimental/stdlib/scripts/根Cargo零diff。未合并、未push。`wt-guard` clean（无reparse point），未删树。设计文档提交前由当前实现者自检，非独立review。
- 环境复核：WSL Ubuntu22.04.5 x86_64、Humble、`rmw_fastrtps_cpp` 6.2.10、rclrs 0.8.0（Cargo.lock SHA256仍为 `ca005141…4be5`，未新增依赖）；官方示例包已装（demo_nodes 0.20.9、examples_rclcpp/py 0.15.5、action_tutorials 0.20.9、turtlesim 1.4.3）；仍无docker/podman/bwrap/proot/qemu。
- T-A03完成（原生功能范围）：`native/run_reverse.sh` exit0，Rust原生节点对官方headless对端，独立rclpy oracle观察，`logs/reverse-results.json` SHA256 `a345564ca0cb07e01bdec15a0bec17656b993930e2641b680934022a425e9a6c`。16项=15 pass＋1 observed：Rust客户端→官方`add_two_ints_server`（42/-12/2147483647）；不存在的服务1.5秒内未就绪且未调用；Rust action client→官方py fibonacci（Succeeded、结果[0,1,1,2,3]）与→官方cpp fibonacci；取消官方cpp服务端返回Accept约2ms、终态Cancelled；Rust订阅←官方talker计数连续（Python独立见39个连续计数）；Rust发布→官方cpp listener stdout 5/5；有界队列50条突发/深度2收到16或26条且保留最新；80轮建/销节点（含全部primitive与两种析构顺序）fd 21→21、线程13→13；5次额外context同样不变。
- T-A03补充（官方客户端→Rust服务端）：`native/run_server.sh` exit0，`logs/server-results.json` SHA256 `8f5e6bef4ef29a2180ba208f18eb96ddcbf76ad0a713401cce50ad70b4e58a7e`。官方`add_two_ints_client`得到5；官方`fibonacci_action_client`收到10条反馈与结果并succeeded；Rust服务端进程外部停止后exit 0。官方带取消的`examples_rclcpp_minimal_action_client` 3次运行均报“Action server not available after waiting”；对照实验显示它对官方cpp/py fibonacci服务端同样报not available（`logs/control-cancel-client.json`），失败在该示例或本机环境而非Rust服务端，具体原因未查；该方向未验证（记为缺口，不充PASS）。
- T-A03观察（非失败、非已解决）：(a) 进程内发往官方py服务端的首个goal请求在到达该腿的12次运行中有8次无应答，重发后才应答，而服务端日志显示首个goal照样执行——重试会导致重复执行；官方cpp服务端在有记录的至少8次运行中全部首次应答；rclrs无超时/重试。(b) 官方py服务端同步execute阻塞单线程executor：执行中的取消约10.0–10.1秒后才返回GoalTerminated、终态Succeeded；cpp服务端可即时取消。(c) `-r fibonacci:=/x`重映射的py服务端：可用性恒false且goal无应答，根因未定，改用默认名顺序切换。(d) VmRSS 80轮后约28MB→35–37MB，fd/线程不泄漏已核，内存是否泄漏未定。
- T-A07完成（静态库存）：`native/official_inventory.py` exit0，`logs/official-inventory.json` SHA256 `eff9d396c6ac9ce233070091b816aa4282348d8478f2477c4c7a1c3c38aca16c`。清单内22包全装、86个可执行入口、15个接口取得IDL SHA256；Humble无type hash边车，身份=发行版＋包版本＋IDL SHA256。turtlesim仅库存接口，未启动Qt节点；`turtlesim/srv/Reset`在Humble不存在（清单误列，已更正）；test_msgs未装。
- T-A08完成（原生有限计量）：`native/run_datapath.sh` exit0，`logs/datapath-results.json` SHA256 `ca274abd9acf5b4abdeaa296b3723f6dc4d6ac291a6932fdefd46515f2f14d1a`。计数分配器量Rust侧≥payload一半的分配；C侧分配为unknown不记0。接收方向每条消息Rust侧payload分配：idiomatic 1.0、Box 1.0、RMW原生0（64KiB/1MiB/4MiB一致，校验和全对）；受控多复制一次负控：idiomatic 2.0、RMW原生1.0，计量增量可见。loan：`rmw::Image`与POD `rmw::Vector3`的`can_loan_messages`均false，borrow/take均Unsupported（`rmw_take.cpp:493`），带loan回调的订阅使spin抛错退出——不支持腿具名fail-closed。发布方向两种构造Rust侧均只有应用暂存缓冲1.00次，C侧转换复制为unknown；发布保真仅64KiB被独立验证，1MiB/4MiB为unknown。序列化/RMW传输复制/队列驻留/延迟均unknown。观察值不倒设阈值。
- T-A05完成（静态研究范围）：本机仍非NixOS，无容器/虚拟机运行时；`auto-stack/auto-os-distro`匿名访问404、raw被重置，11-12的blob证据本次未复核；本地auto-os main `4abef0ad`不是发行仓，其088软件基线计划仍drafting且无ROS/容器条目；APT候选`ros-humble-ros-base 0.10.0-…20261110`高于本机已装版本，未升级。三种部署候选仍只有静态证据，真实Autonix安装/容器/设备运行留B04/1012。
- T-A06完成（A交接汇总）：上述来源/命令/反例/结果与缺口汇总于设计文档§8–§11；A02未完成，未核销；分支不作为下游已合入依赖。
- T-A02保持pending：传感器/数据类型、实际硬件/架构/ROS环境、采集/处理目的与频率/体积/延迟、可用样本、Autonix目标角色均待用户提供。
- 原红与更正保留：`ros2 run`包装进程被中断后留下官方节点孤儿，三组并存曾造成“反馈三倍/取消异常”的假象——已清理12个孤儿进程，改为直接启动官方可执行并按进程组终止，oracle前置检查发现残留即拒绝运行；更正探针注释里“首条反馈因晚加入丢失”的错误推断（教程每个goal只发长度3/4/5三条，独立订阅者同样如此）；更正清单里的`turtlesim/srv/Reset`；早先未加超时的两次运行在py腿挂到90秒总超时，随后为所有action等待加预算与一次重发计数。历史r2证据文件保持原哈希（`logs/native-results.json`=`79eefa89…`），首轮前向14项当日重放通过且哈希一致（`logs/native-results.replay-2026-12-07.json`）。各次首红日志保留在 `logs/reverse-*-run*` 与 `logs/datapath-*-rust.log`。
- 口径说明：本批原生探针依本计划r2授权在本机WSL运行，是计划实验而非语言仓测试组用例；2026-11-14“Windows环境不执行Linux/WSL用例”裁定针对固定组/全量回归，本批未运行任何 `cargo t` 组，也未据此判红或充PASS。若该裁定应扩展到计划实验，需用户裁定后改由专用Linux环境重跑。
- 路径对账：全部输出在scope内（`native/`、`native/src/`、`logs/`、`targets/native`约738MB、`cargo-home`约105MB，均为可删除计划缓存）；未产生仓内log目录、`D:/autostack-build`或其他散落目录；系统临时文件已删。收尾时WSL无残留ROS/探针进程。

### B进入门核查（2026-12-07，只读；B未授权、未实施）

- `v0.6-ACE-M1`=`b923362f47`（2026-11-13）。967/968/969/978落主提交 `d9439e32af`/`2fe30f52f1`/`6fd48b4f1c`/`b8f80afcf` 均为master祖先，但均不在M1 tag内（位于 `v0.6-ACE-M2`=`58a1046b52`）。“tag身份＋已审已落主来源”事实成立，依据是master/M2。
- 已交付可消费：`use.rs <provider>`前门与`auto-bindgen`自动binding/shim；同步逐调用FFI（标量/借用文本/`{ptr,len}`缓冲/句柄）；逐调用同步回调；完成端口（值仅I32/Status）；`task`/`on`协作调度与`sleep`；可重定位SDK构建。
- 缺口（B待办，owner不在本计划，禁止在ROS包内旁路）：①外部线程回调进入Auto为具名拒绝；②语言级等待外部事件不存在，调度器对完成端口的消费UNVERIFIED；③可跨语句/跨await保活的大容量只读缓冲视图不存在（现借用逐调用不可逃逸、输出帧在1MiB量级预算内），而A08表明idiomatic表示已占掉一次物化，所需正是该表示；④Linux上使用原生FFI的ACE构建/运行无正式来源（provider装载与宿主facade为`#[cfg(windows)]`，`ac-build`无Linux目标）；⑤ROS2 provider/接口生成面零实现。
- 依§2 A停止条件，B腿停止；B01/B02/B05/B06/B07/B03/B04与T-05/T-06保持未执行。`v0.6-ACE-M2` tag的存在不改变上述能力缺口。

2026-11-13 r5依赖纠正：stage=new，仅文档；补depends_on四项，A/B任务/AC/范围/既有证据与2/17进度不变。next=A按已授范围继续；B等待M1-TAG、所需正式接口与授权；最终review/merge仍pending。

2026-11-12数据合同交接：stage=new，revision=4，仅文档修订；新增V-DATA/AC-DATA/SD-DATA及T-A08，全部未执行。保留历史完成标记/原红/限制；不声明新计量、零拷贝或安全借用通过。

2026-11-12规划交接：stage=new，revision=3；本轮仅修合同，未运行新增样例。保留原进度/原证据，新增官方覆盖未执行，功能独立review/merge仍pending。next=按当前授权/正式依赖继续，未授予新Plan实施或GUI权限。


r1历史：2026-11-12仅规划，drafting0/6、未建树/运行；stage=new草案检查pass不代表功能复审。

r2授权：本轮开始A；stage=work，outcome=in_progress，execution_authorized=A-only，merge_authorized=false，ACE_core_writes=false；Plan保持executing。角色为当前实现者进行内部检查，正式独立review后续由T-05负责，本次不声称独立review已完成。

### 1007-A 首轮执行收据（2026-11-12）

- stage=work；outcome=in_progress；worktree_path=D:/autostack/.wt/lang-1007/auto-lang；branch=plan-1007-dev；base_commit=1169f135940e38e6a567826ce406785134e356e3；code_commit=394af104d94ffb17c6a9c021cf3931704bd242c4。提交仅2份设计/索引文档，未合并、未push；核心crates/experimental/stdlib/scripts/根Cargo零diff。无auto-down兄弟树：本批只运行外部独立原生Cargo manifest，不构建语言仓，不需要该依赖；如后续需要语言构建，必须按进入门另行核定并补齐依赖。
- T-A01完成：已核唯一树/branch/base，材料登记在主检出.retention/policy.json；scope为D:/autostack/plan-artifacts/plan-1007/（in-flight，外置targets/native与cargo-home均为可删除计划缓存）。WSL Ubuntu22.04.5、x86_64、ROS Humble、rmw_fastrtps_cpp；Rust/cargo1.97.1、Python3.10.12、colcon-core0.21.0、rosidl-parser3.1.9、Nix2.35.3。rcl5.3.13/rclpy3.3.21/rmw_fastrtps_cpp6.2.10/sensor_msgs4.9.2/rosidl_generator_rs0.4.12由现有dpkg包提供；test_msgs未装，不为此全局安装。
- 原生来源：rclrs=0.8.0、ros-env=0.3.0、rosidl_runtime_rs=0.7.0、async-std=1.13.2，Cargo.lock SHA256 `ca0051411065cb1cc1a615851a65bde4b068c1c38f8d72fa7999ca97de054be5`；官方examples源码副本commit a3940266c160c285c8d7dacb35d7b0f67365be99，仅参考，未修改其仓。全部探针源码/下载/targets只在统一scope。
- T-A03部分完成：`wsl -d Ubuntu-22.04 --exec sh /mnt/d/autostack/plan-artifacts/plan-1007/native/build.sh` 最终exit0、无编译warning；该入口显式外部manifest/target/CARGO_HOME。`.../native/run.sh` exit0；Rust原生节点与独立rclpy进程经真实FastDDS互通，ROS_DOMAIN_ID207、ROS_LOCALHOST_ONLY1，没有连接真实控制设备。14项观察=13项功能正负控通过＋1项明确unsupported，不能报14项SDK通过。
- 13项功能观察：transient_local晚加入；Image二进制4字节与4096字节；PointCloud2原始bytes；QoS不兼容端点可发现/无数据（Rust零计数核对）；Service关联响应42和-12；gain参数设置/类型拒绝；仿真时钟精确12s+345ns→1s+345ns回跳；Action成功/反馈/结果、拒绝goal、取消回执与最终canceled；QoS负控/停止命令及Rust真实exit0。部分计数是分层断言，非独立ROS功能族数；两个退出相关观察共用一次正常退出。Rust日志：NATIVE_PASS images=8 mismatch=0 graceful_stop=true。当前只测Rust服务/Action服务端与Python客户端方向；未测反向客户端、长稳/饱和、进程内重复close/泄漏、真实设备性能。时钟用例只证明观测到精确stamp及回跳，不声称完整暂停/跳变竞争覆盖。
- unsupported原始结果保留：rclrs的use_sim_time运行期切换被只读参数拒绝。首次请求动态启用失败留logs/attempt2-native-results.json；之后以启动参数use_sim_time:=true验证原生clock随动，同时断言运行期切换仍被拒绝。未改上游、未改SDK验收为成功。动态切换/明确重建node政策留B/1009选择，不将该缺口静默核销。
- T-A04完成（研究边界）：`.../native/schema.sh` exit0，实际ROSIDL Message.structure与原生Python字段顺序核对Image/PointCloud2/PointField/Imu/LaserScan五种接口，3项有效值/拒绝控制通过、1项语义缺口观察。原生Image允许step×height与data长度不符，已写入候选语义helper责任；uint32负值拒绝、pointcloud float32/endianness样本正确。没有生成Auto接口。交付设计位于唯一树docs/design/ros2/provider-feasibility.md，定义bytes/布局/QoS/线程/时钟与停止条件；文档检查pass。
- T-A05部分完成：Nix只读求值builtins.currentSystem→x86_64-linux；本机为Ubuntu而非NixOS，未发现docker/podman/proot/bwrap/qemu-system-x86_64命令。只读Autonix main ROADMAP blob808985be33acfdb017356026a58309c9bbbac0ab；main的flake.nix不存在。按ROADMAP所示研究plan-001-dev的flake.nix blob7ce5260732006ae003e234932ec7fc2e05f0ff1e、profiles/target.nix blob5ba06a225fbe84a0d6067f0a7d2c9b990ca2a2e3（仅研究，不作正式已交来源）：锁NixOS26.05、COSMIC/VMware目标；没有据此证明ROS容器/原生Nix安装可行。未安装运行时、未构建ISO/启动GUI、未写发行仓。
- 首红/修正保留：WSL继承localhost10809代理不可达→本任务命令禁用代理后Git/Cargo下载成功，未改全局配置；shell换行、ROS setup与nounset、非login PATH准备问题已修正；Humble Action反馈字段实际为partial_sequence而非其他接口的sequence，按原生类型修正；Humble无新版本rclpy.parameter_client便利模块，oracle使用实际SetParameters服务；原生spin短超时是正常idle事件，只用timeout_ok过滤明确Timeout，其他错误仍传播。首次Rust idle timeout错误收据在logs/attempt1-*。ROSIDL最初按根Structure取元素为空，按真实Message.structure模型更正后通过；未改ROS库。
- 路径纠正：两次colcon extensions查询默认写到主检出log与worktree/log，并产生内部latest链接。已核本次唯一extensions目录、无活动colcon及全部链接目标在其log内，仅unlink4个链接；4个普通文件（合计1112字节）迁移至scope/logs/colcon-discovery-main与colcon-discovery-worktree，逐文件SHA256前后一致，两个仓内log目录均已移走。迁移清单logs/colcon-relocation.json；后续colcon必须显式--log-base至scope。`wt-guard.sh D:/autostack/.wt/lang-1007/auto-lang` exit0/clean，无reparse point；未删除worktree。
- 证据入口均为scope相对路径：logs/native-results.json SHA256 `79eefa89c9229e4ae287ed36d4f34309ead84248fbd9b708c590f23b3665709d`；logs/rosidl-schema.json SHA256 `e977e5bf7016fec60000932e2be19352bb28f239f925b5a865b1cec49c5d0003`；logs/environment.json、logs/artifact-index.json及attempt1/2原红。原始材料未入git；记录只证明A原生探索，不证明Auto/ACE/正式SDK/产品负载通过。
- next_responsible_role=当前work实现者继续A。A02等待设备/负载等事实，但用户明确先通用数据路径，不追加阻塞确认；A03反向/资源/队列反例与A05真实部署环境仍pending。A06已有首轮摘要，完整A交接尚未完成。B/T-05/T-06未实施，不进入execution_done/reviewed，不合并、不签章。

### 通用基线（T-A02，2026-12-07用户裁定“先冻结通用基线”）

- 平台：本机WSL Ubuntu22.04.5 x86_64、ROS Humble、`rmw_fastrtps_cpp` 6.2.10、rclrs 0.8.0/ros-env 0.3.0。它是实验环境，不自动进入v0.6支持矩阵。
- 数据类型：Image（mono8单通道）、PointCloud2（单字段float32点）为已运行的二进制载荷；Imu、LaserScan只有schema研究。
- 规模：64KiB/1MiB/4MiB图像功能样本；有界队列深度2–4；QoS为best_effort＋keep_last（传感器流）与reliable（请求/结果）。样本规模不是产品限制。
- 方向：pub/sub、service、action（goal/feedback/result/cancel）、参数、ROS时钟；Rust两端对官方py/cpp headless对端均已运行，turtlesim仅接口库存。
- 复制目标（结构性，不是性能阈值）：接收窗口内SDK侧额外payload物化以0为目标；已知idiomatic表示为1次、RMW原生表示为0次（§9 T-A08）。loan在本机不支持。
- 未冻结并留B03：真实传感器与设备、目标架构（x86_64/ARM64）、正式ROS/RMW发行版、采集频率/体积/延迟/吞吐/CPU/RSS预算、可用录制样本、Autonix角色。这些缺项不阻塞C阶段与B01/B02/B05。

### r8用户裁定（2026-12-08，覆盖phase C）

同意C00设计方向，先开始C01a。

1. 同意外部线程只发信号：provider线程向宿主发布完成通知，由Auto执行器在自己的线程恢复任务。一次性完成端口至多交付一次；持续订阅使用有界队列，明确积压时的丢弃与释放规则。
2. 同意C01a做隔离探针：验收看无丢唤醒、无重复恢复、空闲时无忙轮询、关闭能退出；记录外部事件与虚拟时钟的交错规则，验证同一输入轨迹可重放。若探针表明要重构调度循环，先回报证据和方案，再定C01写入范围。
3. 接受G4首批只承诺Linux AV：C04在Aunix VM验通无ROS依赖的provider装载与调用；C05在现有WSL/Humble环境验真实ROS provider；Autonix上链接ROS的正式构建、装包与复验交1012，Linux native/A2R缺口逐项登记。
4. 同意顺序C01a→C01→C03→C02→C04→C05，每步独立复审。C01先用小值验证等待和唤醒；C03验证只读视图跨await保活；C02再接真实provider线程。视图须明确发布成功、拒绝、取消、丢帧、会话关闭、最后一个持有者离开各由谁释放。原生缓冲可保留时测SDK段零额外载荷复制，无法保留时允许一次受计量的owned物化。

本次确认覆盖phase C；B批实施与merge仍按原计划授权。

### r7用户裁定（2026-12-07）

1. A02按通用基线冻结，业务/设备/阈值待补。
2. A类原生探针允许在本机WSL运行（ROS只装在WSL），既有A批证据有效；前述“口径说明”中的WSL疑问就此关闭。
3. 五项ACE能力缺口在本计划内以phase C解决；B批在C01–C04已审前不进入。C00是设计闸门：设计文档经用户确认后才实施。

## 10. 待澄清事项与停止点

2026-12-08 r10后：C01-AV片1已提交但源码层尚不可用；设计76 §10.1的“不新增opcode”偏差待用户知悉——若要求保留独立opcode，执行器逻辑可原样移入新指令的执行臂。仍待用户决定的只剩B批实施授权与merge授权（以及是否把native排入C01）。此前记录：C01a未触发“先回报再定C01范围”的停止点（探针未表明需要重构调度循环），C01按r8授权继续；### r9用户裁定（2026-12-08，C01交付顺序）

AV先行，然后做A2R。native AC未裁定：C01不在native上声称，登记为具名缺口。两条规则未提异议，按建议实施。C01拆为C01-AV与C01-A2R两步，各自独立复审（设计76 §9.5）。

仍待用户决定的只剩B批实施授权与merge授权。A02的业务/设备/阈值信息随时可以补充，用于B03替换通用基线。未合并、不归档、不清理实施树与材料scope。

B批待C01–C04已审且用户授权实施后进入（r7）；945–948的M1-TAG门保持。其他计划仍只消费已审已落主来源，A分支即使内部验证绿也不能放行1008–1012。无合并/归档/清理请求，保留唯一worktree与材料scope供继续。
