# M6 统一服务签收清单与 M7 交接台账（Spark Linux ARM64）

[PLAN-1495](../plans/1495-m6-aace-spark-joint-signoff.md) · [M6 专项路线图 §4](../design/strategy/v06-m6-delivery-roadmap.md#exit) · [M6 服务清单](m6-service-inventory.md) · [C1 成本台账](m6-workload-cost-comparison.md) · [C2 自举预演报告](../reports/plan-1494.md) · [Design 78 §3](../design/78-v06-aace-and-product-architecture.md#m6-gate)

> **签收声明与平台边界**：本清单是联合 **v0.6-M6** 在 **Spark Linux ARM64（`aarch64-unknown-linux-gnu`）** 上面向 **M7（AAC、AAV、AA2R 自举）** 交付的唯一统一服务签收依据。全部 `SVC-01`～`SVC-14` 行均已在统一冻结提交上经 [m6_c3_joint_verify.py](../../scripts/m6_c3_joint_verify.py) 实跑核验并生成结构化台账 `$P/run/c3-joint-report.json`（`schema = m6.c3-joint-verify/1`）。产品默认保持 **RACE**，AACE 显式启用，`aace-dev` 只读保留。所有平台外、未验、历史保留债务及 C1 超预算项均在 §5 如实登记，**绝不代签、绝不隐藏**。

---

## 1. 统一冻结基面（六仓提交、依赖锁与工具链）

| 仓库 / 工件 | 冻结采用提交 / 身份 | 核验状态与说明 |
|---|---|---|
| `auto-lang`（统一工具与运行库源） | `f660cce03c70d5fcf70ece4e33060ac92d739e34`（`plan-1495-dev` 基面，含首批 1468～1471、B1～B5 1472～1480、C1 1493、C2 1494 及 PLAN-1482） | **统一冻结源**：所有语言仓正反例与 `auto-ui@7628a783` 三宿主工具均从此提交单点制备 |
| `auto-lang/Cargo.lock` | SHA-256 `bc95528dd5016c3ac8e8f6f448b34fdd688511bf1d9de48a4f1932917b22e784` | `aace-module-dependencies.py --check` PASS（84 仓内包、6 根、L01–L04 `0` 违例，`2.53s`） |
| `auto-ui`（只读冻结采用提交） | `7628a783df4db4a24dc2f4bf481d9e0c4078cdf1`（含 B6 UI-294 `22a0b966`、UI-295 `06c64099`、UI-296 `7628a783`；经 `git merge-base --is-ancestor` 核实为 `master@5757db65c142` 祖先） | **只读隔离 detached worktree 复验**（绝不触碰主检出 `spark-desktop-parity`），运行结束即彻底销毁（`leftover_worktrees = 0`） |
| `auto-parser`（只读 `main`） | `1f0973b43a43837f3229ef71b751ac5a1a14ff1c` | 仅离线代码生成与文件交接，运行期 FFI **不适用（N/A）**；同级只读挂载参与 `auto-ui` 编译 |
| `auto-man`（只读 `HEAD`） | `599270eb59ebb91496cabc829ef39daa451a41d1` | 消费中性 `auto-host-runtime`，产品 CLI `--ace-impl` 接线归 **M8.5** |
| `auto-down` / `auto-web`（只读 `master`） | `ec81459e1beb996235032d3f077124276cb858ab` / `f5ea2536d59ec9147fb449eab28cabcbab81c5ae` | 同级只读挂载参与 `auto-ui` `--offline --locked` 离线复建，零符号链接 |
| 工具链与运行主机 | `rustc 1.100.1 (20ddd0171 2026-11-25)` · target `aarch64-unknown-linux-gnu` · `Linux spark-805f 6.11.0-1014-nvidia aarch64` | 产品默认 **RACE**、AACE 显式启用、`aace-dev` 只读；`CARGO_NET_OFFLINE=true` |

**统一制备前端与事件身份（`$P/run/c3-joint-report.json` 实测）**：
- `M5PS_FRONTEND`（`rules-v1`）：`4b38015fd11b4257bc96d8532992e506ec2f44bb63f570d641bced7ee6ffe07c`
- `M5PS_COMPONENT_FRONTEND`（`rules-age-component-v1`）：`f434e255aa035a48f7f38b8b04d171ed0ece11da54b0d68eef2876bd87ba9456`
- `M5PS_PACKAGE_FRONTEND`（`rules-age-package-v1`）：`bc0fdb7c2597c8fa45d7aabcfa1c647684c4ba4b190b689b26254a8d5fd0e7e5`
- `M4PC_FRONTEND`（`rules-v1` / `rules-age-component-v1`）：`d7aba38612bd0ff7c4a90e70ebbb66281cd5728c0744e01bffa6aca7d61a9e17` / `1da2f35d68ba6a0fc4635781c6f5276d4ea380203f3aabc769c017ea7ab2f124`
- `M4CE_IDENTITY`（由 `gen1-release` 制备）：文件 SHA-256 `fd9f5613cd98442237bb48b6e86de55c92da3821c9064dbcf1f0e03e58ca9de7`

---

## 2. M7 三组件（AAC / AAV / AA2R）交接总览

| M7 消费组件 | Spark ARM64 必需服务集合 | 签收判定 | 核心入口与消费界面 | 显式保留边界（不阻塞 Spark M7 起步） |
|---|---|---|---|---|
| **AAC**（原生编译器自举） | `SVC-01`, `SVC-03`, `SVC-04`, `SVC-05`, `SVC-06`, `SVC-08`, `SVC-10`, `SVC-12` | **可领取（8/8 齐备）** | `prepare-m4-profile`, `m6-query-services` (`auto.source-query-service/1`), `ace-source-cte` 五阶段授权, `ace-aac-bridge` + `gen1-worker` (`Mode::NativeObjects`), `m6-async-probe --require-static --scope-cases`, `m6_abi_parity` + `m6_bulk_bindings` | `D-1405-01` 已 **CLOSED**；W1 `debug` 冷建（`21.24s`）与 1093 Rust 归档开销（`+107%`）标 `OVER_BUDGET` 留后续优化；A2C/`select`（`L-06`）、Windows/Aunix 归 M8.5 |
| **AAV**（字节码执行器与 UI 宿主） | `SVC-02`, `SVC-04`, `SVC-05`, `SVC-07`, `SVC-09`, `SVC-10`, `SVC-14` | **可领取（7/7 齐备）** | `auto-host-runtime::{service_session,service_diagnostic,service_authority,inprocess_contract}`, `auto-lang-ace-host::inprocess_service` (`InProcessServiceHost`), `ace-av` (`plan1405_callbacks`, `linux_async`, `p1007_foreign_views`), `auto-ui@7628a783` (`auto-lsp`, `age-ace-session`, `auto-ui-tools`) | 真实窗口 Iced 渲染与 IDE 扩展归 M8.5；W3 冷进程 `av-worker`（`91.17ms`）与 W4 `M5PS/1` 尾延迟（`167.2ms`）标 `OVER_BUDGET`（进程内派发已达 `2.50ms/轮`）；ROS2 实板归专项；UI-290 单例 PLAN-1482 收紧断言差额见 §4/§5 |
| **AA2R**（Rust 转译与离线恢复） | `SVC-01`, `SVC-11`, `SVC-12`（另关联产品钩子 `SVC-13`） | **可领取（3/3 齐备）** | `a2x-worker` (`daily-emit`), `ace-a2x-rust` (`foreign_bridge`, `A2xHandle_*`, `a2x_async_bridge`), `a2r-std`, `m6_c2_bootstrap_rehearsal.py` 换目录无网工程重建 | `L-04`（A2R `GeneralCallback`，0 消费方）维持 **OPEN** 并具名拒绝 `a2r.foreign-unsupported`；`L-05` A2C 与 A2R 异步、`L-06` A2C/`select` 维持边界；`SVC-13` `CS-34..37` 归 M8.5 |

---

## 3. 统一 M6 服务签收主表（`SVC-01`～`SVC-14`，按组件分列）

> 每行均以 **`服务键 × 方向 × 消费方 × 目标`** 定位，完整填写 `v06-m6-delivery-roadmap.md` §4 要求的全部 10 项必录字段及显式重放命令。

### AAC（原生编译器自举 · `SVC-01` / `SVC-03` / `SVC-04` / `SVC-05` / `SVC-06` / `SVC-08` / `SVC-10` / `SVC-12`）

| 服务键 × 方向 × 消费方 × 目标 | 来源与版本 | 独立预期 | 首次结果 | 拒绝阶段 | 恢复后实读 | 资源终态 | 成本与预算 | 复审提交 | 未验/阻断与责任方 | 重放命令 |
|---|---|---|---|---|---|---|---|---|---|---|
| `SVC-01` × Rust→Auto（离线文件） × AAC/AAV/AA2R 前端 × Spark ARM64 | `prepare-m4-profile`, `m5-frontend-sdk`, `m5-frontend-cache`, `m5-dialect-rebuild`; `m4-aace-frontend-assembled/1` & `ac1444-cst/v1` @ `auto-lang@f660cce0` | `aac`/`auto-plain` 各 9 闭包模块 SHA-256 精确一致、双档 25/25 身份 OK、单文件编辑失效 `hit=false`、APG1→APG2 离线复建可读 | M5 1451/1457/1459/1461 初版全绿；C1 首次揭示独立进程暖命中因 `3.3 MiB` AV 闭包装载地板受限于 `587–594 ms`（`1.30–1.33×`） | 坏包/错六轴/缺文件于 `pre-open`/`admit` 阶段非零拒且不覆旧包 | C2 `m5-dialect-rebuild` CLI `status=ok` (`apg_bytes=8623`) + 套件 8/8 PASS；C3 `prepare-m4-profile` 双档 + `aace-module-dependencies.py --check` PASS（`2.53s`） | `auto_live_pages=0`, `auto_plain_live_pages=0`, 临时目录零泄漏 | W2 `turnaround` `<=2000ms` **MET**（`593.9/586.8ms`）；建议独立进程 P90 `<=250ms` & `>=5×` **OVER_BUDGET**（Frontend/M7 常驻化优化） | `0125654f61` (1468), `eb4312d284` (1493), `a9ff633d06` (1494) | 第二生成器同配置对齐归 M7（Frontend/SDK）；`D-M4-1454-LOCKED-PROFILE-SUBSET` 与 `D-M4-1455-AUTOPARSER-1436-EOF` 保留登记 | `python3 -B scripts/aace-module-dependencies.py --check && python3 -B scripts/m6_c2_bootstrap_rehearsal.py rehearse --root "$P/c2" --out "$P/run"` |
| `SVC-03` × Auto↔Rust（F/T 查询） × AAC/source-cte × Spark ARM64 | `m6_ft_adapter.rs`, `ace-source-query/src/service.rs`; `auto.source-query-service/1` v1 @ `auto-lang@f660cce0` | 层 F=7 模块零 `std.*`、层 T=8 模块+`std.{bytes,text}`；体编辑 `3→4` 签名命中；单换调用目标验证真消费 F/T；5 子进程跨进程重开；`ct_executed=false`, `grants_execution_permit=false` | PLAN-1477 一次复审通过（消重 `-771` 行，16/16 新例 `<=8.72s`）；后续 `8b8414b0b1` 重绑 `1044` 身份 pin 后全绿 | 错装配/手写顶替/错 BLAKE3 重开/取消迟到均于 `prepare`/`reopen` 阶段拒并保旧 | C3 `m6-query-services` **18/18 PASS**（`54.015s`），L01–L04 零违例 | 5 子进程全部退出回收、`S934` 页零泄漏、`lingering_processes=0` | C1 W2 直接 Rust `m6-query-services` CLI P50 `13,365.7ms`（全链）、局部体编辑 `4,712.7ms`（RSS `392.8MB`） | `c218cb9e0b` (1477) | 直接由 F/T AST 降级替代 `parse_program_with` 归 M7（Query/Frontend）；Spark 闭环无阻断 | `cargo test --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --example m6-query-services -- --test-threads=1` |
| `SVC-04` × Rust→Rust（CT 授权调度） × AAC/AAV/Native/A2X × Spark ARM64 | `ace-source-cte/src/{product,schedule,service,store}.rs` + `auto-host-runtime::service_authority` @ `auto-lang@f660cce0` | 消费 1477 只读查询事实（强制 `grants_execution_permit=false`），五阶段重核现行权限与 `verify_frozen_type`；撤权期间 0 缓存探测/0 命中；失败不发布冻结页 | PLAN-1478 一次复审通过（`ace-source-cte` 57/57 + `service_authority` 6/6 全绿）；`ace-comptime` 5 项 Windows PE 例实测排除 | `Schedule`/`CacheProbe`/`CacheHitConsume`/`AvExecute`/`FreezePublish` 五阶段撤权均拒且 0 命中 | C3 `ace-source-cte` **57/57 PASS**（`2.157s`）+ `service_authority` **6/6 PASS**（`0.243s`） | 无跨会话驻留句柄，失败/撤权零冻结页发布，许可不持久化 | 进程内授权与 CT 校验毫秒级（`service_authority` 6 例共 `0.243s`） | `735ede4744` (1478) | M8 净仓移除 RACE 过渡消费者（CT/M8）；Windows PE `ace-comptime` 5 例归 M8.5 | `cargo test --offline --locked -p ace-source-cte --lib --tests && cargo test --offline --locked -p auto-host-runtime --lib service_authority` |
| `SVC-05` × Auto↔Rust（本地桥与 CT 域） × AAC Gen1/CT × Spark ARM64 | `ace-aac-bridge` (`AQ01`/`AR01` v1) + `aac/host/{bridge,cte-entry}` @ `auto-lang@f660cce0` | CT 标量 `19+23=42`；运行期 `print(42)` 派发 1 次；未授权 CT（直调/helper/回调偷渡/有效 Spark provider）外部调用严格 `= 0` | M5 1463 标量 CT 已通；1469 确认 Spark Bridge 仍拒 `bridge.foreign-domain`；1472 开放 `Mode::NativeObjects` 并保留 CT 零外调；1478 补双层隔离 | `bridge.capability` / `bridge.foreign-domain` 于执行前拒绝，CT 域外部调用恒 `0` | C3 `p1472_gen1_foreign_exec_{debug,release}` 各 **9/9 PASS**（含 Bridge CT 拒绝保旧）+ `p1478_ace_source_cte` **57/57 PASS** | 进程树超时回收（5s/10s），临时交换文件清理，`temp_leaks=0` | C1 W1 1093 外部发射：C 归档 `+13.6%～+17.7%`，Rust `std` 归档 `+106.5%～+107.2%` **OVER_BUDGET**（AAC/Bridge 后续按哈希缓存归档） | `1c892d8c3b` (1472), `735ede4744` (1478) | Spark 闭环无阻断；Windows/Aunix 归 M8.5；`ForeignPermit::load` 非 Windows 保持拒绝 | `python3 -B scripts/m6_c3_joint_verify.py --run --out "$P/run" --only p1472_gen1_foreign_exec_debug,p1472_gen1_foreign_exec_release,p1478_ace_source_cte` |
| `SVC-06` × Auto→Rust（Native 发射与链接） × AAC Direct AC × Spark ARM64 | `ace-native/src/{emit,linux_lang,link_driver,foreign_lower}.rs`, `elf_admission.rs`; ELF64 AArch64 AAPCS64 @ `auto-lang@f660cce0` | `debug` Cranelift 零 rustc/A2R 发射静态 ELF64 AArch64（零 `PT_INTERP`）；支持同步标量、六原型聚合、批量与零 CRT 异步车道；错机器/伪运行库拒绝保旧 ELF | 1471 实链暴露异步车道错传 `libac_text_runtime.a` 及缺 `ace_foreign_fail`；1472 复审 R1 捕获 F-01 `linux_lang.rs` 格式化并修复；1473/1479 补齐 HFA/`x8`/零 CRT 异步车道 | `archive_machine_check`/`link_arm` 预链拒绝错机器 `EM_X86_64`/冒充运行库/`pthread` 导入，原 ELF 逐字节保真 | C3 `p1472` debug+release **18/18**、`p1473` **14/14**、`p1474` PASS、`p1479/1480` 零 CRT 静态探针 **8/8** 全绿 | `debug_temp_leaks=0`, `release_temp_leaks=0`, `scratch_cleaned=true`, 零动态依赖 | C1 W1 无变暖重开 `211.0/192.7ms <= 1s` **MET**；`debug` 冷建 P50 `21,237.6ms` vs `<=20s` **OVER_BUDGET**（vs 1449 `-3.64%` 待确认，AAC/Direct-AC 优化 `units_admit`）；W3 256 项 P90 `2.31ms`（RSS `0.19MB`）待确认 | `1c892d8c3b` (1472), `40b720d4b1` (1473), `216ca8a7bf` (1479) | Windows PE / SysV x86-64 / Aunix 归 M8.5（Native/Platform）；`check_runtime_archive_bytes` 下沉 ELF64 头检为非阻断优化 | `python3 -B scripts/m6_c3_joint_verify.py --run --out "$P/run" --only p1472_gen1_foreign_exec_debug,p1473_abi_parity,p1479_p1480_async_probe_static_scopes` |
| `SVC-08` × Auto→Rust（Gen1 外部准入与实链） × AAC Gen1 × Spark ARM64 | `gen1-worker.rs`, `m6-foreign-admission.rs`, `m6-gen1-foreign-exec.rs`, `m6.foreign-approval/1` @ `auto-lang@f660cce0` | 双模式（`debug`/`release`）实跑 1093 均得 `text_byte_len("A中😀\0")=9`, `""=0`, `c_strlen("hello")=5`；两模式 ABC SHA-256 逐字节一致；缺能力/自证/换库/旧批准均执行前拒 | 1469 首批仅通只编译与 ABC（Worker 拒 `gen1.foreign`、Bridge 拒 `bridge.foreign-domain`）；1472 打通 `Mode::NativeObjects` 密封实跑，R1 修 F-01 格式化后终审全绿 | 缺能力 `source.foreign-capability`、裸头文件 `source.use-rs.provider`、自证 `approval.self-certifying`、换库/错机器于链接执行前拒并保旧 | C3 `p1472_gen1_foreign_exec_debug` **9/9 PASS**（`43.315s`）+ `p1472_gen1_foreign_exec_release` **9/9 PASS**（`33.423s`） | `/proc/self/fd` 密封执行，临时件归零（`temp_leaks=0`），零残留进程 | C1 W1 1093 外部相对同步增幅 `debug +106.49%` / `release +107.16%` **OVER_BUDGET**（C 归档仅 `+13.6%～+17.7%`，归 AAC/Bridge 后续优化 Rust 静态库校验缓存） | `0294aff09f` (1469), `1c892d8c3b` (1472) | Spark 闭环无阻断；`gen1-worker` 读上限对齐 64 MiB 为非阻断打磨；Windows/Aunix 归 M8.5 | `python3 -B scripts/m6_c3_joint_verify.py --run --out "$P/run" --only p1472_gen1_foreign_exec_debug,p1472_gen1_foreign_exec_release` |
| `SVC-10` × Auto↔Rust（零 CRT 异步、回调与取消） × AAC/AAV/AA2R × Spark ARM64 | `collections-runtime/src/async_port/linux_arm64.rs`（futex+`CLOCK_MONOTONIC`）, `av-core/src/callback_bridge.rs`, `a2x-rust` `a2x_async_bridge`, `m6-async-probe` @ `auto-lang@f660cce0` | Direct AC 零 CRT 静态 ELF `45`/`50`/`7`、门闩 `256→255→999→256`、`--scope-cases` 8/8；AV 回调租约锁外重入/64 槽防复用/CT 零回调；A2R 单调截止与 32× 跨线程取消压测全绿 | 1471 实链定位三层阻断（Layer-1 缺 `mn_coll_init_hosted`、Layer-2A 缺 `ace_foreign_fail`、Layer-2B 10 处 POSIX 符号）；1479 零 CRT 一次过审；1480 R1 捕获 F-01 提交前并发取消空指针/槽泄漏与 F-02 A2R `DEADLINE_NONE` Condvar 丢失唤醒，R2 修复关闭 `D-1405-01` | 缺 `foreign.async` 于 `compile_capability_gate` 拒；依赖 `pthread` 归档与错机器于预链拒保旧；CT/关会话/换代于租约与取消门零回调拦截 | C3 `m6-async-probe --require-static --scope-cases` **8/8**（`6.928s`）+ `plan1405_callbacks` & `linux_async` **9/9** + `callback_bridge` **10/10** + `async_wait_` **5/5** + A2R `m6_callback_cancellation` **2/2** 全绿 | `free_final=256`、`live_scopes=0`、`live_slots=0`、常驻镜像与调用租约分账清零、`nm -u` 零 POSIX/libc 导入 | 1480 全 12 项新单测 `0.13s～0.52s`；C3 全部异步/取消套件合计 `< 8.2s` | `f39cc130b3` (1471), `216ca8a7bf` (1479), `0c1a11c8fb` (1480，核准关闭 `D-1405-01`) | `D-1405-01` **CLOSED**；**`L-04`（A2R `GeneralCallback`）保持 OPEN**（0 消费方，责任方 AA2R 桥）；**`L-06`（A2C 与多异步 `select`）保持 OPEN**（责任方 A2C/异步调度） | `python3 -B scripts/m6_c3_joint_verify.py --run --out "$P/run" --only p1479_p1480_async_probe_static_scopes,p1480_av_callbacks_and_linux_async,p1480_av_core_callback_bridge,p1480_av_core_async_wait,p1480_a2r_callback_cancellation` |
| `SVC-12` × Auto↔Rust（AAPCS64 聚合、生成绑定与批量） × AAC/AAV/AA2R × Spark ARM64 | `auto-bindgen`, `ace-foreign-contract`, `prepare_m6_abi`, `prepare_m6_bulk`, `m6_abi_parity.py`, `m6_bulk_bindings.py` @ `auto-lang@f660cce0` | 混合标量与六原型（HFA/`x8`/B.4/栈溢出）三端+C/Rust 逐字段一致；两次 `import_rust_auto_for_crate` 逐字节一致；批量单批 **1 次**调用；可写 `[3,5,8]` 失败回滚再提交 `[4,6,9]`；256 元素 `65799`；`unwind`/`SIGABRT` 分层隔离 | 1473 一次复审通过（14/14）；1474 R1 捕获 F-01 缺 `ld.lld` 自动解析与宽泛负控断言、F-02 `List` 65536 上限标注及 A2R `>1 MiB`/非法 UTF-8/panic 回滚直测缺口，R2 修复后全绿 | 错布局/错机器/换库/旧声明/缺能力/超 1 MiB 均于派发前具名拒且调用计数 `= 0`；失败写回跳过提交 | C3 `p1473_abi_parity` **14/14 PASS**（`9.538s`）+ `p1474_bulk_bindings` PASS（`23.843s`, `v03_sessions=6/6/0`）+ `a2r_rich_foreign_bridge_1250` **4/4 PASS**（`1.349s`） | `live_object_drift=0`, `release_balance=0`, `session_created=drops=6, live=0`, 隔离进程 `-6` 重开恢复 | C1 W3 Direct AC 256 项 P90 `2.31ms`、A2R `2.07ms`、单批 `1` 次调用、漂移 `0`（待确认）；冷进程 `av-worker` `91.17ms > 8ms` **OVER_BUDGET**（AAV/UI 走进程内派发） | `40b720d4b1` (1473), `4c3ee27774` (1474), `eb4312d284` (1493) | SysV/Win64 ABI 归 M8.5；`L-07`（通用 C/Rust 生态）与 `L-08`（通用 pinned 零拷贝）为 M6 范围外边界（AutoABI 负责人） | `python3 -B scripts/m6_c3_joint_verify.py --run --out "$P/run" --only p1473_abi_parity,p1474_bulk_bindings,p1474_a2r_rich_foreign_bridge` |

### AAV（字节码执行器与 UI 生产宿主 · `SVC-02` / `SVC-07` / `SVC-09` / `SVC-14`）

| 服务键 × 方向 × 消费方 × 目标 | 来源与版本 | 独立预期 | 首次结果 | 拒绝阶段 | 恢复后实读 | 资源终态 | 成本与预算 | 复审提交 | 未验/阻断与责任方 | 重放命令 |
|---|---|---|---|---|---|---|---|---|---|---|
| `SVC-02` × Rust→Auto（长驻诊断会话与句柄） × AAV/LSP/UI 宿主 × Spark ARM64 | `auto-host-runtime::service_session` (`M5PS/1`, `M4PC/1`), `m5-project-session`, `m5-host-session`, `m6_session_consumer` @ `auto-lang@f660cce0` | 同 PID 复用会话；`util.at` UTF-16 `(0,28)..(0,34)` `nosuch`、`SelectDay` `(3,42)..(3,44)` & `(3,46)..(3,48)` 及修复清空；重启令牌本地零远端拒；W4 30 轮零泄漏 | 1458/1462 有固定容量与手写客户端耦合；1475 抽离中立共享客户端库一次复审全绿（`m5-host-session` 18/18、独立消费方全通、W4 30 轮 `3.69s`） | 错代/重启旧令牌本地拒（0 远端）；取消 `rc=5`、迟到 `rc=13` 保旧；断连/超时按进程组回收 | C3 `m5-host-session` **21/21 PASS**（`11.291s`）+ `verify-joint` **OK**（`2.504s`）+ `m6_session_consumer` **PASS**（`5.583s`） | `STATS sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0`，`session_exit=0`，零僵尸/残留子进程 | C1 W4 较单次 `M4PC/1`（`1,091.1ms`）提速 **9.7×**（P50 `112.8ms`，30 轮 RSS 增长 `0.00%` 待确认，终态全 `0` **MET**）；复合轮次 P90 `167.2ms > 150ms` **OVER_BUDGET**（Host/Perf 优化） | `ed48fbe898` (1470), `12ba082bb5` (1475), `eb4312d284` (1493) | `UI-291` 原完整 7 发送 `Calendar` 在 `M5PS/1` 锁定 1429 文法受限（`rc=16`），归 `D-M4-1454-LOCKED-PROFILE-SUBSET`（M7 文法同步）；Windows/Aunix 归 M8.5 | `python3 -B scripts/m6_c3_joint_verify.py --run --out "$P/run" --only p1475_m5_host_session,p1475_verify_joint,p1475_m6_session_consumer` |
| `SVC-07` × Rust↔Rust（AV 执行核与既有视图） × AAV/AGE/ROS2 视图 × Spark ARM64 | `ace-av-core`, `ace-av` (`plan981_age_package_av`, `p1007_foreign_views`, `plan1405_callbacks`, `sched_m2_968`) @ `auto-lang@f660cce0` | AV 受检执行、多实例 AGE `plan981` 5/5、AAPCS64 动态标量/聚合/回调全对拍、`ForeignView` 4 MiB 零拷贝只读视图 7/7、协作调度 19/19 全绿 | 1398/1403/1405/1412 已通同步与 POSIX 回调；1473/1474/1480 补齐三端交叉核、回调租约加固与 `CancelScope`；C2 重放全部通过 | 越界/失效视图、过期回调租约与越权操作于执行前拒，不污染已提交状态 | C3 `plan1405_callbacks` & `linux_async` **9/9** + `callback_bridge` **10/10** + `async_wait_` **5/5** + `p1007_foreign_views` **7/7**（`0.244s`）全绿 | `ForeignView` 引用归零、`MN-COLL` 零泄漏、租约与端口 256 空闲 | C1 W3 `plan981` P90 `128.33ms`（dev test）；冷进程 `av-worker` 256 项 P90 `91.17ms > 8ms` **OVER_BUDGET**（生产 AGE 使用进程内 `InProcessServiceHost` `1.15ms/派发`） | `0c1a11c8fb` (1480), `a9ff633d06` (1494) | **ROS2 实板执行不在 M6 范围内**（仅重放既有 AV `ForeignView`，实板归 ROS2 专项）；M7 AAV 逐步接管主体逻辑 | `python3 -B scripts/m6_c3_joint_verify.py --run --out "$P/run" --only p1480_av_callbacks_and_linux_async,p1480_av_core_callback_bridge,p1480_av_core_async_wait,ros2_p1007_foreign_views` |
| `SVC-09` × Rust→Auto（进程内反向派发、非标量所有权与四源诊断） × AAV/AGE/组件宿主 × Spark ARM64 | `auto-host-runtime::{service_diagnostic,inprocess_contract,service_authority}`, `auto-lang-ace-host::inprocess_service` (`auto.service-diagnostic/1` v1) @ `auto-lang@f660cce0` | 四源诊断无损投影与发布前关联（关闭 1462 O-1）；`Panel` 双实例零子进程派发；受检 `Str` 全局三态借用/复制/转移与 1× 析构；PLAN-1338 七类注入原子回滚 | 1470 一次过审关闭 O-1；1476 R1 捕获 F-01 `CompileTimeEval` 阶段隔离缺失与 F-02 `lib.rs` 格式化，R2 修复关闭 F-01/F-02 及 O-01～O-03；1480 补 CT/换会话零回调负控 | `PreDispatch`/`PreCommit` 精确分层拒绝（`authority.operation-mismatch`, `authority.revoked`, `inprocess.budget-exceeded`, `inprocess.caught-panic`, `inprocess.service-closed`），旧态无污染 | C3 `service_diagnostic` **4/4 PASS**（`0.215s`）+ `service_authority` **6/6 PASS**（`0.243s`）+ `m6_inprocess_service` **6/6 PASS**（`0.301s`） | `live_instances=0`, `active_call_leases=0`, `active_views=0`, `live_owned_bytes=0`, `live_av_arena_buffers=0`, `allocs==frees`, `external_process_spawns=0` | C1 W4 `InProcessServiceHost` 30 轮/60 派发 P90 **`2.50ms/轮`**（`1.15ms/派发`，0 子进程，较 `M4PC/1` 快 **440×**），`<=30ms/轮` 待确认，终态全 `0` **MET** | `ed48fbe898` (1470), `735ede4744` (1478), `7e534f9c9f` (1476), `0c1a11c8fb` (1480) | 当前 `M4CE/1` 运行期事件载荷限整数全局（独立受检模块已证 `Str` 全局所有权）；真实窗口宿主与 Windows/Aunix 归 M8.5 | `python3 -B scripts/m6_c3_joint_verify.py --run --out "$P/run" --only p1470_service_diagnostic,p1478_service_authority,p1476_m6_inprocess_service` |
| `SVC-14` × Rust↔Auto（跨仓三宿主采用：LSP / AGE / 组件） × `auto-ui@7628a783`（AAV 消费方） × Spark ARM64 | `auto-ui@7628a783`: `auto-lsp` (UI-294), `age-ace-session` (UI-295), `auto-ui-tools`/`auto-ui-compiler` (UI-296) 对接统一 `auto-lang@f660cce0` | UI-294 8/8 + 旧 `M4PC/1` 17/17 + RACE 8/8；UI-295 8/8 + 旧 `M4CE/1` + RACE 79/79；UI-296 8/8 + 旧 UI-291 10/10 + RACE 1231/1231；默认 RACE 零 AACE 调用 | 1468 初核 `auto-ui` `M5PS/1` 0 命中；B6 UI-294 R1 捕获 F-01/F-02 耗时超 10s 并修复；UI-295 一次过审；UI-296 R1 捕获 F-01 许可目标轴缺失与 F-02 关会话撤权并修复；C3 统一基面首次发现 PLAN-1482 (`04a8cebe6d`) 使旧 UI-290 `ui290_v01` 在篡改 `compile.manifest` 时更早触发 `checked-failed` | 缺工具/配置冲突/错身份/换代/撤权/关会话均 fail-closed（0 派发、0 发布、0 暂存残留），Gen 1 逐字节保旧 | C3 统一基面隔离复验全绿：UI-294 **8/8+10/10+7/7+8/8**、UI-295 **8/8+79/79** + 旧 `M4CE/1` **9/10 + 1 PLAN-1482 更严格早拒**（`m4_aace_checked_events.rs:206` 严格核实）、UI-296 **8/8+10/10+1231/1231** | 三宿主终态 `final_stats` 全 `0`、0 暂存目录、`lingering_processes=0`、`leftover_worktrees=0` | UI-294 30 轮 `5.21s`、UI-295 全单测 `<=6.34s`、UI-296 全单测 `<=8.68s`（全部 `<=10s`）；C3 跨仓全 10 套件总执行 ~`126s` | `262efc10` (UI-294), `049e7822` (UI-295), `c759e82f` (UI-296) | **1) `auto-parser@1f0973b4` 仅离线生成，运行期 FFI 不适用**；**2) 旧 UI-290 `ui290_v01` 断言更新**归 `auto-ui` `age-ace-session`（待 `spark-desktop-parity` 后接受 `checked-rejected` 或 `checked-failed`）；**3) 无头替身/真实 Iced 窗口/IDE/Windows/Aunix 归 M8.5** | `python3 -B scripts/m6_c3_joint_verify.py --run --out "$P/run"` |

### AA2R（Rust 转译、离线恢复与产品运行钩子 · `SVC-11` / `SVC-13`）

| 服务键 × 方向 × 消费方 × 目标 | 来源与版本 | 独立预期 | 首次结果 | 拒绝阶段 | 恢复后实读 | 资源终态 | 成本与预算 | 复审提交 | 未验/阻断与责任方 | 重放命令 |
|---|---|---|---|---|---|---|---|---|---|---|
| `SVC-11` × Auto→Rust（A2R 外部桥、RAII 与换目录离线装配） × AA2R 恢复链 × Spark ARM64 | `ace-a2x-rust/src/foreign_bridge.rs`, `a2r-std`, `a2x-worker`, `m6_c2_bootstrap_rehearsal.py` (`m6.c2-relocated-deps-lock/1`) @ `auto-lang@f660cce0` | 同步 `ResultI32`/`Option`/名义非 `Clone`/`Copy` `A2xHandle_*` 1× 析构（`6/6/0`）；`a2x_async_bridge` 单调截止+32× 跨线程取消；换目录独立离线工程无网 `cargo build --offline --locked` 复建实跑，删依赖/换库/换版/断服务具名拒并恢复 | 1468 核实缺 `L-04`/`L-05`/`L-06`；1474 交付同步 `L-05`（R1 补齐 `>1 MiB`/非法 UTF-8/panic 回滚直测）；1480 交付 `L-06` 异步取消（R1 修 F-02 Condvar 丢唤醒）；1494 C2 一次过审完成换目录离线预演与 3 类破坏负控 | 删依赖报具名链接错 `cannot find -lm6_bulk_a2r`；换库/换版于 `pre_dispatch_verify` 报 `C2_IDENTITY_MISMATCH`/`C2_VERSION_MISMATCH`（`provider_calls_dispatched=0`）；断服务报 `C2_SERVICE_DISCONNECTED` 保旧；`L-04` 报 `a2r.foreign-unsupported` | C2 换目录断网重建 `0.846s` + 3 类负控恢复 100% 一致；C3 `a2r_rich_foreign_bridge_1250` **4/4** + `m6_callback_cancellation` **2/2** + `test_m6_c2_bootstrap_rehearsal` **8/8** 全绿 | `session_created=drops=6, live=0`, `live_slots=0`, `outside_repo=true`, `symlinks=0`, 0 外部 crates.io 依赖，0 残留进程 | C1 W3 A2R 256 项批量纯执行 P90 `2.07ms`（`<=4ms` 待确认）；W1 A2R `release` 冷建 P50 `69,369.0ms`（vs 1449 `+0.75%` 待确认，执行较 `debug` 快 `30.3×`） | `4c3ee27774` (1474), `0c1a11c8fb` (1480), `a9ff633d06` (1494) | **`L-04`（A2R `GeneralCallback`）维持 OPEN**（0 AA2R 消费方，责任方 AA2R 桥，重开条件：M7 出现真实准入消费者）；`L-05` A2C 与 A2R 异步、`L-06` A2C/`select` 维持边界；三代固定点与无 Auto 种子恢复归 M7 | `python3 -B scripts/m6_c3_joint_verify.py --run --out "$P/run" --only p1474_a2r_rich_foreign_bridge,p1480_a2r_callback_cancellation,c2_selftest` |
| `SVC-13` × Rust→Rust（实现选择与产品运行钩子） × `auto-host-runtime` / `auto-lang-ace-host` / `auto-man` / `auto-ui` × Spark ARM64 | `auto-host-runtime/src/ace_impl.rs` (`AceImplChoice`, `CS-43`), `auto-lang-ace-host/tests/m5_ace_impl.rs`; `CS-34..37` 留档 @ `auto-lang@f660cce0` | 省略 `--ace-impl` 与环境变量时默认走 **RACE**（0 AACE 启动、0 磁盘探测）；跨实现/伪造子进程身份必 fail-closed；`CS-34..37` 保留为产品线实存钩子绝不误删 | M5 1460 交付 `AceImplChoice` 16/16；1468 首次在只读 `auto-ui` 查实 `CS-36`（`UiCompatInstaller`）与 `CS-37`（`load_backend_cdylib`）真实调用方，维持 `待判` 交 M8.5 | 缺身份 `ace.impl/missing-identity`、跨实现 `ace.impl/identity-mismatch` 于校验门 fail-closed 拒绝，无隐式回退 | C3 剥离全部 M4/M5/M6 环境变量下：`default_race_m5_ace_impl` **3/3** + `ui294_default_race` **8/8** + `ui295_default_race` **79/79** + `ui296_default_race` **1231/1231** 全绿（`zero_aace_invocations = true`） | 默认 RACE 路径零 AACE 子进程、零临时文件、零 AACE 环境变量依赖 | `m5_ace_impl` 3 例共 `0.372s`；三 UI 宿主默认 RACE 回归均在 `4.5s～9.3s` 内完成 | `0125654f61` (1468), `262efc10` (UI-294), `049e7822` (UI-295), `c759e82f` (UI-296) | **`CS-34..37` 维持 `待判`（不可移除），产品 CLI `--ace-impl`（含 `auto-man@599270eb`）与默认切换退役归 M8.5**（责任方：M8/M8.5 产品双轨负责人） | `python3 -B scripts/m6_c3_joint_verify.py --run --out "$P/run" --only default_race_m5_ace_impl,ui294_default_race,ui295_default_race,ui296_default_race` |

---

## 4. C3 统一基面联合重放台账（`$P/run/c3-joint-report.json` 实测）

采集时间：`2026-12-26T12:21:53Z` · 总墙钟：`389.736s`（含统一制备 `60.940s`）· 结论：**`all_passed = true`** · `lingering_processes = 0` · `leftover_worktrees = 0` · `default_race_isolation.zero_aace_invocations = true`。

### 4.1 统一语言仓核心套件（`auto-lang@f660cce03c`，22/22 套件 · 213 项测试全绿）

| 套件键 | 关联计划 / 服务 | 结果与计数 | 墙钟 (s) | 关键实测注记 |
|---|---|---|---:|---|
| `aace-module-dependencies.py --check` | 1441 / 1468 (`SVC-01`/`03`) | **PASS** | `2.530` | 84 包、6 根、锁 `bc95528dd501`、L01–L04 `0` 违例 |
| `p1472_gen1_foreign_exec_debug` | 1472 (`SVC-05`/`06`/`08`) | **9/9 PASS** | `43.315` | `debug` Cranelift 1093 `9`/`0`/`5` + 全部负控与恢复 |
| `p1472_gen1_foreign_exec_release` | 1472 (`SVC-05`/`06`/`08`) | **9/9 PASS** | `33.423` | `release` A2R/LLVM 1093 `9`/`0`/`5` + 全部负控与恢复 |
| `p1473_abi_parity` | 1473 (`SVC-06`/`12`) | **14/14 PASS** | `9.538` | AAPCS64 标量+六原型三端及 C/Rust 对照+八负控 |
| `p1474_bulk_bindings` | 1474 (`SVC-12`) | **PASS**（全链） | `23.843` | 确定性双生成+三端批量 1 调用+回滚+`v03_sessions=6/6/0` |
| `p1474_a2r_rich_foreign_bridge` | 1474 (`SVC-11`) | **4/4 PASS** | `1.349` | A2R 同步 `Option`/RAII `TypedHandle`/`>1 MiB`/panic 回滚 |
| `p1475_m5_host_session` | 1470/1475/1476/1478 (`SVC-02`/`09`) | **21/21 PASS** | `11.291` | 四源诊断+长驻句柄+许可+进程内联合测试全绿 |
| `p1475_verify_joint` | 1475/1476 (`SVC-02`/`09`) | **OK (1/1)** | `2.504` | `STATS sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0` |
| `p1475_m6_session_consumer` | 1475 (`SVC-02`) | **OK (1/1)** | `5.583` | `conn_gen=1 impl=auto ops=8 checks=2 confirmed_releases=1 confirmed_closes=1` |
| `p1476_m6_inprocess_service` | 1476/1480 (`SVC-09`) | **6/6 PASS** | `0.301` | 进程内零子进程派发、`Str` 全局、1338 七类负控、CT 零回调 |
| `p1477_m6_query_services` | 1477 (`SVC-03`) | **18/18 PASS** | `54.015` | 双档 F/T 严格重开、单换调用目标真消费、5 子进程重开 |
| `p1478_ace_source_cte` | 1478 (`SVC-04`) | **57/57 PASS** | `2.157` | 五阶段现行授权重验、撤权零探测、未授权 CT 零外调 |
| `p1478_service_authority` | 1478 (`SVC-04`/`09`) | **6/6 PASS** | `0.243` | 十轴不透明许可、防自授、UI-296 候选摘要绑定 |
| `p1470_service_diagnostic` | 1470 (`SVC-09`) | **4/4 PASS** | `0.215` | `auto.service-diagnostic/1` v1 四源无损投影与 UTF-16 |
| `p1479_p1480_async_probe_static_scopes` | 1479/1480 (`SVC-06`/`10`) | **8/8 PASS** | `6.928` | ARM64 零 CRT 静态 ELF 异步实链 + `CancelScope` 8 项全绿 |
| `p1480_av_callbacks_and_linux_async` | 1405/1480 (`SVC-07`/`10`) | **9/9 PASS** | `0.559` | `plan1405_callbacks` 8/8 + `linux_async` 1/1 |
| `p1480_av_core_callback_bridge` | 1480 (`SVC-07`/`10`) | **10/10 PASS** | `0.131` | 锁外重入、64 槽防复用、分账清零 |
| `p1480_av_core_async_wait` | 1480 (`SVC-07`/`10`) | **5/5 PASS** | `0.132` | `AsyncScopeTable` 有限等待与三态互斥 |
| `p1480_a2r_callback_cancellation` | 1480 (`SVC-10`/`11`) | **2/2 PASS** | `0.379` | `L-04` 具名拒 + 32× `DEADLINE_NONE` 真 `rustc` 跨线程取消 |
| `ros2_p1007_foreign_views` | ROS2 既有视图 (`SVC-07`/`14`) | **7/7 PASS** | `0.244` | AV `ForeignView` 零拷贝只读视图（实板留专项） |
| `default_race_m5_ace_impl` | 1460 (`SVC-13`) | **3/3 PASS** | `0.372` | 剥离全部 AACE 环境变量，默认 RACE 独立运行 |
| `c1_selftest` / `c2_selftest` | 1493 / 1494 (C1 / C2) | **10/10 + 8/8 PASS** | `0.082 + 0.082` | 成本与离线自举负控自测全绿 |

### 4.2 跨仓三宿主套件（`auto-ui@7628a783` 对接统一 `auto-lang@f660cce03c`，10/10 套件 · 1,378 项通过 + 1 项严格早拒差额）

| 套件键 | 宿主与协议 | 结果与计数 | 墙钟 (s) | 关键实测注记 |
|---|---|---|---:|---|
| `ui294_m6_lsp_session` | `auto-lsp` · `M5PS/1` (`M6_AACE_UI=1`) | **8/8 PASS** | `20.054` | 真实 stdio 同 PID 复用、双文件/组件 UTF-16、30 轮零残留 |
| `ui294_legacy_m4pc_ordinary` | `auto-lsp` · 旧 `M4PC/1` (`rules-v1`) | **10/10 PASS** | `13.176` | 同源旧协议零回归 |
| `ui294_legacy_m4pc_component` | `auto-lsp` · 旧 `M4PC/1` (`rules-age-component-v1`) | **7/7 PASS** | `11.771` | 组件旧协议零回归 |
| `ui294_default_race` | `auto-lsp` · 默认 RACE（无 AACE 环境变量） | **8/8 PASS** | `4.557` | `integration_test` 4/4 + `lsp_protocol_test` 4/4，0 AACE 调用 |
| `ui295_m6_age_session` | `age-ace-session` · `M5PS/1`+`M4CE/1`+1476+1478 | **8/8 PASS** | `12.040` | `Panel` 双实例零子进程派发、许可与原子换代全绿 |
| `ui295_legacy_m4ce` | `age-ace-session` · 旧 `M4CE/1`（UI-290） | **9/10 PASS + 1 PLAN-1482 严格早拒** | `5.606` | 9/9 通过；`ui290_v01` 前半 `swapped()` 通过，后半篡改 `compile.manifest` 于 `:206` 触发 PLAN-1482 (`04a8cebe6d`) 更早 fail-closed 拒绝（`source.session.checked-failed: producer-manifest-refused: stripped or conflicting event preparation identity`，0 事件执行） |
| `ui295_default_race` | `age-ace-session` · 默认 RACE 全包 | **79/79 PASS** | `9.275` | 0 AACE 调用，零退化 |
| `ui296_m6_component_session` | `auto-ui-tools` · 双协议 `widget Calendar` | **8/8 PASS** | `30.339` | 隔离暂存、`ComponentVerifyProduct` 许可、原子发布与重开全绿 |
| `ui296_legacy_ui291` | `auto-ui-tools` · 旧 UI-291 7 发送 `Calendar` | **10/10 PASS** | `10.779` | 同源旧协议零回归 |
| `ui296_default_race` | `auto-ui-compiler --lib` · 默认 RACE | **1231/1231 PASS** (2 ignored) | `8.559` | 默认生成逐字节不变，0 AACE 调用 |

---

## 5. 诚实排除项、开放债务与 M7 / M8.5 边界

1. **已关闭债务**：
   - **`D-1405-01`（Direct AC ARM64 异步端口链接）**：**CLOSED**（2026-12-26，由 `PLAN-1479` `240ef02597` + `PLAN-1480` `bdec3969da`/`fba6c5de99` 交付零 CRT ARM64 futex+`CLOCK_MONOTONIC` 异步端口与 `CancelScope`，经独立复审 `0c1a11c8fb` 正式核准关闭，并在 C3 统一基面复验 `--require-static --scope-cases` 8/8 全绿）。
2. **M6 范围外与仍保持 OPEN 的差距项（绝不代签）**：
   - **`L-04`（A2R `GeneralCallback`）**：**OPEN**。全仓调用图核实当前 AA2R 消费方为 `0`，`crates/a2x-rust/src/foreign_bridge.rs` 显式具名拒绝 `a2r.foreign-unsupported`（标明 `GeneralCallback (L-04)`）。责任方：**AA2R 桥负责人**；重开条件：M7/AA2R 出现经准入消费 `GeneralCallback` 的服务时按同终态合同补齐。
   - **`L-06`（语言级异步取消与多异步 `select`）**：Spark ARM64 AV / Direct AC / A2R 三端 `CancelScope` 已由 `PLAN-1480` 闭环；**A2C 有限等待与多异步 `select` / 调度器保持 OPEN**（责任方：A2C / 异步调度专项）。
   - **`L-05`（`TypedHandle` RAII 与 `Result`/`Option`）**：A2R 同步形态已由 `PLAN-1474` 闭环（`6/6/0`）；**A2C 与 A2R 异步句柄保持具名边界**。
   - **`auto-parser@1f0973b4`**：仅离线代码生成与文件交接，运行期 FFI **不适用（N/A）**；重开条件：若未来引入运行期动态插件。
   - **ROS2 真实硬件板级验证**：不在 M6 范围内；M6 在 C2/C3 复放既有 AV `ForeignView`（`p1007_foreign_views` 7/7），实板执行归 **ROS2 专项**。
   - **旧 UI-290 `ui290_v01` PLAN-1482 收紧断言差额**：`auto-lang@04a8cebe6d`（PLAN-1482）收紧 `gen1_native_record::admit_record` 核验 `preparation.receipt.json["fingerprint"]`，使冻结 `auto-ui@7628a783` 中篡改 `compile.manifest` 首行的旧用例更早以 `source.session.checked-failed: producer-manifest-refused` 失败关闭（安全收紧，0 事件执行）。责任方：**`auto-ui` `age-ace-session` 负责人**（待 `spark-desktop-parity` 完成后更新单测断言接受 `checked-rejected | checked-failed`）。
3. **M8.5 平台与产品切换边界（不计入 M6 签收）**：
   - **Windows、Aunix、真实 IDE 扩展、真实 Iced 窗口渲染、产品 CLI `--ace-impl` 默认切换与 RACE 退役**（含 `auto-man@599270eb` 及 `SVC-13` 产品钩子 `CS-34..37`）统一归 **M8.5**（责任方：M8/M8.5 平台与产品双轨负责人）。
   - 三代固定点自举与无 Auto 种子恢复归 **M7**，无 RACE 净仓归 **M8**。
4. **M5 / 主线保留债务（延续登记）**：
   - `D-M4-1454-LOCKED-PROFILE-SUBSET`、`D-M4-1455-AUTOPARSER-1436-EOF`、`D-BATCH-1440-WEB-MIGRATION-HISTORY-PIN`、`Parser-022` 与 `age-h0` 诊断差额继续由 M7 / 主线治理跟踪。
5. **C1 诚实 `OVER_BUDGET` 项（绝不隐藏、绝不放宽门槛，详见 [m6-workload-cost-comparison.md](m6-workload-cost-comparison.md)）**：
   - **W1 `debug` 冷建 P50 `21,237.6 ms` > `20,000 ms`**（瓶颈 `units_admit` `11.27s`；归 **AAC / Direct-AC**）。
   - **W1 1093 外部发射相对同步增幅 `+106.49%`（`debug`）/ `+107.16%`（`release`）> `+15.0%`**（C 归档仅 `+13.6%～+17.7%`，主因为 Rust `f0_text` 静态归档每次全成员重验与链接；归 **AAC / Bridge**）。
   - **W2 `auto`/`auto-plain` 独立进程暖命中 P90 `593.9 / 586.8 ms` > `250 ms` 且冷暖比 `1.33× / 1.30×` < `5.0×`**（受每进程重验 `3.3 MiB` AV 闭包 `~570 ms` 固定地板压制；归 **Frontend / M7 常驻与原生化**）。
   - **W3 冷进程 `av-worker` 256 项 P90 `91.17 ms` > `8.0 ms` VM 预算**（生产 UI/AGE 走进程内 `InProcessServiceHost` `1.15 ms/派发`；归 **AAV / UI**）。
   - **W4 长驻 `M5PS/1` 30 轮 P90 `167.2 ms/轮` > `150 ms/轮`**（P50=`112.8ms`、RSS 增长 `0.00%`，复合取消/迟到轮次拉高尾延迟；归 **Host / Perf Lead**）。

---

## 6. 一键复验命令（供 T-04 独立复审与 M7 交接）

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1495"
mkdir -p "$P/tmp" "$P/run"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=8
python3 -B scripts/m6_c3_joint_verify.py --run --out "$P/run"
python3 -B scripts/test_m6_c3_joint_verify.py
python3 -B scripts/aace-module-dependencies.py --check
```
