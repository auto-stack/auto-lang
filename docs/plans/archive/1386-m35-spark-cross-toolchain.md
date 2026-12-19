---
plan_id: PLAN-1386
status: archived
feature_name: M3.5 X1 · Spark 到 x86-64 的 Rust、C 和 C++ 工具链
author: [Codex]
created_at: 2026-12-18
updated_at: 2026-12-19
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case]
current_step: 7
total_steps: 7
---

# [PLAN-1386] M3.5 X1 · Spark 到 x86-64 的 Rust、C 和 C++ 工具链

## 0. 变更摘要

把 Spark 的 ARM64 宿主工具与 Aunix x86-64 输出拆开验证。先给 X2～X4 可复用的目标工具描述和一次混合链接样本，再在 Aunix 实跑。独立于直接 AC 的 AArch64 发射和整套 ACE Linux 包。

## 1. 目标

在 Spark 用本机 Cargo、rustc 和 Zig 完成 Rust、C、C++ 独立样本和 Rust 调用两种目标静态库的混合样本。保留 ARM64 宿主构建脚本实跑、x86-64 ELF 检测、真实失败和修复后重放。工具可由两个 UI 打包入口共用。无需先得到 OpenSSL 或完整 Auto 工程。

## 2. 架构方案

新增独立 Python 模块，输出有版本的工具描述和当前机器可执行的目标包装器。消费方按本机路径重建和验证。宿主生成程序走原生环境，目标构建显式选 triple，探针和应用共用调用规则。执行留给 Aunix。首版只处理 GNU x86-64，保留原 Windows、musl 和 AC 路径。

## 3. 技术栈

Python 3 标准库、Cargo 稳定工具链、Zig 的 cc/c++/ar、GNU readelf、SHA-256。 [执行指南](../guides/m35-spark-execution.md#cross)给出两机交接与命令约定。所有拟增入口在完成对应任务前保持未执行。

## 4. 需求分析与背景调查

依据 [v0.6 总路线](../roadmap-v0.6.md#v06-m35)、[Design 83](../design/83-spark-native-linux-and-arm64.md#cross)、[X1 排期](../design/strategy/v06-m35-delivery-roadmap.md#x1)、[规范总览](../specs/overview.md)和[ACE Linux 专组](../specs/auto-test-case/ace-linux-suite.md)与[固定组归属](../specs/auto-test-case/fixed-regression-baseline-and-ownership.md)。规划基面 auto-lang `a335a06856`，采用时重新核对。

先读 `scripts/prepare_ace_linux.py`、`scripts/ace_linux_suite.py`，对照 auto-ui 的[单包脚本](../../../auto-ui/scripts/build_aunix_a2r_package.py)、[工具脚本](../../../auto-ui/scripts/prepare_autoui_linux.py) 中的 `cross_env`、Zig 参数和链接包装。两份 UI 脚本会生成 Windows 命令文件。逐个核参数实际用途，Linux 不执行 .cmd，也不照抄 Windows 对响应文件的转写。旧 ace-linux 接受的是完整语言包，不能用于给本案小样本签收。

**接手条件**　可与 1379、1381、1382、1385 及 UI-264 同时读查和开发。实测接 1379 交付的 Spark 机器、工具和来源记录，避开 1380。1377 持有原包脚本，1381 持有固定组。本案不改两者。 按[共享文件分工](../design/strategy/v06-m35-delivery-roadmap.md#writers)交接。用户已批准规划，实施分派后仅改 auto-lang 本案范围。外仓依赖按实际采用提交只读核对，需改动时交责任仓。

## 5. 详细设计

### 5.1 固定工具与输出身份

- 拟新增 `scripts/aunix_cross.py` 和相邻专测。`configure --zig PATH --out DIR` 校验实际存在的原生可执行文件、版本、rustc sysroot、已装的 Rust 目标库和可用链接器。拒绝空路径、不可执行、未知版本或错误目标。缺工具时给出缺项和要求，由环境负责人处理。不要自动安装、下载或切换全局工具链。
- 按[交接格式](../guides/m35-spark-execution.md#cross)写 `toolchain.json`。`verify --toolchain FILE --zig PATH` 重算实际工具、版本、脚本和包装器的身份，重定位时在新目录重新生成。确定性指纹不包含时间或绝对工作目录。描述只存数据，拒绝未知版本和可执行命令串。
- 提供同源 Python 入口返回验证过的目标环境增量和 linker 路径。UI 按固定仓根导入受控模块，不能按清单中给出的任意路径执行脚本。保留 CLI 供独立诊断。测试含空格路径和同名前缀。

### 5.2 两套子进程环境

1. 原生生成器、build.rs 和过程宏运行在 AArch64。明确检查已有 `CARGO_BUILD_TARGET`、全局 RUSTFLAGS、编译包装、CC 和库路径覆盖。冲突须隔离或报错，不打印整份环境，不改父进程、用户配置或仓根 Cargo 配置。
2. 目标子进程使用 `cargo build --locked --target x86_64-unknown-linux-gnu`。设置 `CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER`、必要的目标 RUSTFLAGS、`CC_x86_64_unknown_linux_gnu`、同后缀的 CXX 和 AR。显式传递参数数组。cc 与 linker 对应 `zig cc -target x86_64-linux-gnu.2.42`，CXX 对应 `zig c++` 同目标，AR 对应 `zig ar`。按实际 Zig 版本验证参数与响应文件，不吞未知选项。
3. 分离本案的 Cargo target、Zig 缓存、临时目录和产物目录。记录实际子命令、编译日志、Cargo JSON、obj 和归档成员机器类型。无 SDK 时不引入宿主 pkg-config。X2 提供的是附加依赖，不能直接用它替代 libc。需要 C++ 运行库时明确链接方式和目标库来源。

### 5.3 做到可独立重放

拟增 `probe --toolchain FILE --out DIR`。实现无第三方依赖的受控小工程生成器。Rust、C、C++ 各自产生同名小写程序 `bin/rust`、`bin/c`、`bin/cpp`，独立返回 0 并打印带语言名的 42。混合工程 build.rs 记录 HOST、TARGET，实际调用两个目标编译器和归档工具。C 函数返回 19，C++ 以 C ABI 导出返回 23，Rust 调用相加输出 `mixed=42`。将 C 函数单独改为 20，重建后混合程序 `bin/mixed` 输出 `mixed=43`。保留两轮独立目录。保证所有 C++ 专用行为有实际引用。记录所需运行库和最终链接顺序。

用 Cargo 实际产物定位和 ELF 记录排除旧文件。逐个验证 ELF64、Machine、类型、解释器、动态依赖和符号版本上限，记录静态/动态差别。动态解释器必须在目标可装载。拒绝意外的宿主搜索目录和超出目标能力的依赖。探针报告逐项列路径、SHA-256、预期输出、失败阶段和返回码。在 Aunix 重算摘要后以普通用户运行，Spark 不运行目标文件。

**下游交接**　向 UI-264、265、266 交版本、入口、可重建命令、混合结果和未验清单。允许首份通过静态核验的描述先用于试接，正式接收重核已合入版本。S4d 另验语言包与 musl。 合入后同步[联合排期](../design/strategy/v06-m35-delivery-roadmap.md#x1)的状态、提交和归档入口。

### 规范增量

下列是拟沉淀内容。review 核实交付范围后才填写前置元数据。仅补实测而未改变合同的部分记原因，不用规划结果替代当前事实。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/ace-linux-suite.md` | 旧制备宿主 → 补充独立工具与正式包的边界 | 防止探针替代整套 Linux 回归 | AC-01、AC-03 |
| SD-02 | modify | `docs/specs/auto-test-case/fixed-regression-baseline-and-ownership.md` | 单一平台描述 → 分开宿主、输出和目标执行记录 | 保留原组与平台排除 | AC-02、AC-03 |

## 6. 测试设计

**全部待执行。** work 逐项给出正反控和原始结果，review 独立核对，merge 验冻结输入与实际影响并集。所有计量都注明平台、准备、发现、运行和清理范围。

| ID | 输入与路径 | 预期及能识别的错误 | 验收 |
|---|---|---|---|
| V-01 | ARM64 原生工具和已装目标，路径含空格 | 生成可验描述。缺 Rust 目标、Zig 指向错架构或替换包装器时提前拒绝 | AC-01 |
| V-02 | 同一环境构建原生小程序和目标工程 | 原生程序可运行，build.rs 的 HOST 为 ARM64，TARGET 为 x86-64。父环境不变 | AC-01 |
| V-03 | 四份样本及混合归档 | 四个 ELF 和库成员为 x86-64，参数、解释器和版本可追溯。替换 ARM 对象立即失败 | AC-02 |
| V-04 | 缓存复用，修改 19 为 20，另用不存在的目标库链接 | 重建后混合结果变 43。真实链接器报错，失败轮没有可接收产物 | AC-02 |
| V-05 | Aunix 同版四件与变体，另传摘要不符副本 | 原版打印约定的 42，变体为 43，退出均为 0。损坏件执行前被拒 | AC-03 |
| V-06 | 全新目录重建与旧 Windows 约定比对 | 语义指纹稳定，源和工具改变可识别，未修改旧包入口、全局配置或其他应用缓存 | AC-03 |

### 操作顺序

在获准的 Spark 原生 Bash 会话、本案专树根目录，先按[指南 §1](../guides/m35-spark-execution.md)设置已登记的 `M35_SCOPE`、`PLAN_NO=1386` 与新一轮 `RUN_ID`，执行初始化段定义 `P` 和 `run_m35`。下列为 T-02～04 实现后的预期命令。ZIG 是核准的 ARM64 Zig 绝对路径。先核已安装目标，不能仅查支持列表。

```bash
run_m35 host rustc -vV
run_m35 zig "$ZIG" version
run_m35 targets rustup target list --installed
run_m35 unit python3 -B -m unittest discover -s scripts -p 'test_aunix_cross.py' -v
run_m35 configure python3 -B scripts/aunix_cross.py configure --zig "$ZIG" --out "$P/tools"
TC="$P/tools/toolchain.json"
run_m35 verify python3 -B scripts/aunix_cross.py verify --toolchain "$TC" --zig "$ZIG"
run_m35 probe python3 -B scripts/aunix_cross.py probe --toolchain "$TC" --out "$P/probe"
run_m35 elf readelf -hW -lW -dW --version-info "$P/probe/bin/mixed"
```

若 1379 确认没有 rustup，改核 `rustc --print target-libdir --target x86_64-unknown-linux-gnu` 下的实际标准库和完整编译，保留差异。专测要报告用例数，零例失败。反控用独立轮次，按阶段断言具体诊断，避免缺工具造成假绿。

在 Aunix 的独立轮次按指南核收件，对四个 bin 和变体逐个用 `run_m35` 捕获、比对准确内容和退出。任何目标未执行都不勾 AC-03。本案只改独立工具时执行专测与真实探针。若发现必须改公共入口，先与 1377、1381 分工，再追加受影响固定组。

按[指南 §2](../guides/m35-spark-execution.md#groups)核本次适用固定组。原生入口未就绪时保留诊断，不用选组或编译成功代替实跑。 Windows 只验自身与获准交叉制备，不在 Windows 或 WSL 执行 Linux 用例。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | 验 V-01、V-02，描述可复建，宿主工具实跑，错件拒绝，宿主与目标环境隔离。 |
| AC-02 | work | 验 V-03、V-04，四样本、混合链接与真实负控成立，变更穿透缓存。 |
| AC-03 | work | 验 V-05、V-06，Aunix 原版与变体可重放，旧入口保留，UI 可按说明重建描述。 |
| AC-04 | review | 独立重查工具身份、归档成员和执行机。用错件验证拒绝原因，检查没有增加默认安装与全局覆盖。 |
| AC-05 | merge | 冻结后运行专测和受影响验证，交下游正式入口与版本，记录未覆盖的目标和正式语言套件边界。 |

## 8. 执行步骤

一案一树，预定 `plan-1386-dev`。分组参考 `D:/autostack/.wt/lang-1386/auto-lang` 或宿主已关联的本案专树，Spark 采用经核实的对应原生检出。已有实施树不重复创建。主检出维护本文件。登记 `D:/autostack/plan-artifacts/plan-1386/` 与远端实际路径，区分仓名，沿用下列任务 ID。

- [x] T-01 · work · 盘点 1379、现有两套 UI 包装和原 Linux 目标。列工具与冲突项，先给 X2～X4 格式样例，准备 V-01。
- [x] T-02 · work · 接 T-01。实现 configure、verify、环境函数和专测。跑 V-01、V-02，达到 AC-01 后交首个可调用版本。
- [x] T-03 · work · 接 T-02。生成四样本和产物清单，取实际编译与链接记录，完成 V-03 的正控。
- [x] T-04 · work · 接 T-03。加错对象、错摘要、缺库、缓存变体和搬迁测试，核 V-03、V-04、V-06 与 AC-02。
- [x] T-05 · work · 接 T-04。与 X2 共预约 Aunix 窗口，跑 V-05、V-06，核 AC-03，回填重建步骤和消费者反馈。
- [x] T-06 · review · 接 T-01～T-05。独立复核 AC-01、AC-02、AC-03、AC-04、从输入到真实消费者的证据、反控、平台排除、警告与遗漏。失败退回对应工作项，记录复审提交和 SD 结论。
- [x] T-07 · merge · 接 T-06。按 AC-05 验冻结并集、核合入身份及下游接收，沉淀规范、修归档链接、对账材料和受保护工作树，按本仓守卫与批量台账办理。

## 9. 复审记录

2026-12-18 · stage: new · PLAN-1386 r1 · outcome: pass · next: work（从 T-01 开始，不等完整 ACE 构建）。已核对计划结构、任务和验收对应关系、跨仓引用与 Bash 示例语法。未连接 Spark，未执行产品测试。按[指南 §4](../guides/m35-spark-execution.md)记录后续任务和未验项。

2026-12-18 · stage: work (T-01 + T-02/T-03 offline seam) · host: DGX Spark (`aarch64-unknown-linux-gnu`, `rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo 1.100.1`) · branch: `plan-1386-dev` @ `24efa8e4b5ccb181ab2e6ec9fe11437dcc984fb0` · worktree: `/home/zpm/github/.wt/lang-1386/auto-lang` · scope: `/home/zpm/github/plan-artifacts/plan-1386/1386-r01/` · status: blocked on missing host cross prerequisites (T-02..T-05 remain open, AC-01..AC-03 unchecked):
- Delivered in `plan-1386-dev`: `scripts/aunix_cross.py` (`configure`, `verify`, `probe`, `target_env` / `cross_env_for_target`, `merge_env`, `verify_x86_64_elf`, `verify_x86_64_archive`, `generate_probe_workspace`, POSIX wrapper emission, semantic fingerprint excluding `metadata`, and fail-closed diagnostics) + `scripts/test_aunix_cross.py`.
- Verified (after final edit on `24efa8e4b`):
  - `python3 -B -m unittest discover -s scripts -p 'test_aunix_cross.py' -v`: **14/14 PASS** (covers spaces in `--zig`/`--out`, relocated fingerprint stability, wrong-arch `EM_X86_64` Zig rejection, tampered wrapper & `schema_version`/command-key/traversal rejections, `rustup` proxy `rustc` resolution, real Spark missing `x86_64-unknown-linux-gnu` stdlib fail-closed detection, `merge_env` conflict detection, native AArch64 host binary execution alongside `target_env`, ELF64 & GNU `ar` `EM_AARCH64` member rejection, and v19/v20/`extra_link_lib` probe generation).
  - `cargo t infra-fixed`: **132/132 PASS** (`gate_passed: True`, `0` skipped, `0` failed, `6.203s` driver wall).
  - Real Spark CLI probe `python3 -B scripts/aunix_cross.py configure --zig /nonexistent/zig --out .../no-zig-out`: exited `2` with `ERROR [zig] ARM64 zig executable not found` and wrote zero partial files.
- **Exact external blockers preventing T-02..T-05 completion** (per §5.1, zero auto-install performed):
  1. No ARM64 `zig` binary installed on Spark.
  2. `rustup target list --installed` contains only `aarch64-unknown-linux-gnu` (missing `x86_64-unknown-linux-gnu` target stdlib at `/home/zpm/.rustup/toolchains/stable-aarch64-unknown-linux-gnu/lib/rustlib/x86_64-unknown-linux-gnu/lib`).
  3. Aunix target (`192.168.29.131:22`) SSH unreachable for V-05.
- **Next unblock actions**: Install ARM64 `zig` (`--zig <PATH>`) and `rustup target add x86_64-unknown-linux-gnu` on Spark, then re-run `configure`, `verify`, `probe`, and V-03/V-04 missing-lib negative control; execute V-05 once Aunix SSH is reachable.

2026-12-19 · stage: work (T-02, T-03, T-04 live Spark cross-compile PASS) · host: DGX Spark (`aarch64-unknown-linux-gnu`, `rustc 1.100.1`, `cargo 1.100.1`, `zig 0.17.1` at `/home/zpm/soft/zig-aarch64-linux-0.17.1/zig` ELF64 `AArch64` `sha256=e7eef14c4b674845fa65bbd6ad0dbf82037f6cb4364db7973ed23579a5fc26c0`) · installed target: `rustup target add x86_64-unknown-linux-gnu` (`libcore-66dcf66899dde14b.rlib`) · branch: `plan-1386-dev` @ `605efd4a2935e52b15124034e00c16527f48e80d` · scope: `/home/zpm/github/plan-artifacts/plan-1386/1386-r02/` · outcome: **AC-01 / AC-02 PASS on real Spark tools**; T-05 (V-05 Aunix execution / AC-03) remains open:
- Fixes committed on `605efd4a2`:
  1. `scripts/aunix_cross.py`: forced `LC_ALL=C` when invoking `readelf` (Spark defaults to `LANG=zh_CN.utf8`), and fixed brace-escaping in `generate_probe_workspace`'s `build.rs` template using a raw template + `json_escape`.
  2. `scripts/test_aunix_cross.py`: updated `test_05` to test missing-stdlib rejection via `_create_fake_rustc_with_x86_stdlib(..., include_target_stdlib=False)` so it stays deterministic after `x86_64-unknown-linux-gnu` is installed on Spark.
- Live Spark X1 probe results (`fingerprint=a605934d470ff7bd857a610c0b740f395f6de2e5f99a6e43b0cab7587f53c6c8`, target `x86_64-linux-gnu.2.42`):
  - `configure` & `verify`: PASS; V-06 relocated `configure` to `$P/tools-reloc` produced identical `fingerprint` (`RELOC_FP_STABLE=ok`).
  - `probe-v19` (4 samples + mixed static archives, all ELF64 little-endian `EM_X86_64=62`, `interp=/lib64/ld-linux-x86-64.so.2`, no RPATH/RUNPATH, no ARM contamination):
    - `bin/c`: `EXEC`, `NEEDED=[libc.so.6]`, `max_glibc=2.34`, `sha256=58276f7d0324c24e608eea3646a7b2f86c92bd316d7738f47a563139e2efc88e`
    - `bin/cpp`: `EXEC`, `NEEDED=[libc.so.6, ld-linux-x86-64.so.2]`, `max_glibc=2.36`, `sha256=5488985f77ff9e43664f48be5fb30fb9523776d2c65e41f1399e14f9f97185bd`
    - `bin/rust`: `DYN` (PIE), `NEEDED=[libc.so.6, ld-linux-x86-64.so.2]`, `max_glibc=2.34`, `sha256=3cd78b26438d588d8e0737a3db45665411f74a1a55e26646c272e2eb0c21ac30`
    - `bin/mixed`: `DYN` (PIE), `NEEDED=[libc.so.6, ld-linux-x86-64.so.2]`, `max_glibc=2.36`, `sha256=9d3f4955a5ea0b2a231e4a39acd71e499065d0d83b9f88e91b4a338c80709ea1`; `libprobe_c.a` (`add_c.o`, `x86_64`, `2256B`), `libprobe_cpp.a` (`add_cpp.o`, `x86_64`, `9952B`); `build_trace.json`: `host="aarch64-unknown-linux-gnu"`, `target="x86_64-unknown-linux-gnu"`.
  - `probe-v20` (`--c-value 20`): `bin/mixed` `sha256=ca7a1b0a62fc5df3f100196bb7b70e6d71dc285725712983a560e372e53ade1f` (differs from v19, `MIXED_DIFF=ok`).
  - V-04 missing-lib negative control (`--extra-link-lib nonexistent_m35_lib`): exit `2`, real `zig-ld` error `unable to find dynamic system library "nonexistent_m35_lib"`, zero `bin/mixed` produced.
  - `python3 -B -m unittest discover -s scripts -p 'test_aunix_cross.py' -v`: **14/14 PASS** (`1.059s`).
  - `cargo t infra-fixed`: **132/132 PASS** (`gate_passed: True`, `0` skipped, `0` failed, `4.708s` driver).
- **Remaining blocker**: T-05 / V-05 / AC-03 requires running the 4 `probe-v19` binaries + `probe-v20/bin/mixed` on reachable Aunix (`192.168.29.131:22`).

2026-12-19 · stage: work (T-05 / V-05 / V-06 / AC-03 **PASS** on live Aunix via C tunnel) · host: DGX Spark (`aarch64`) → Aunix (`visus`, `Linux x86_64`, `/nix/store/rig5byqhf47sgywip89qxqxb13adjyc5-nixos-system-nixos-26.05.19800101.dirty`, `glibc 2.42`, C tunnel `127.0.0.1:22022` `stricthostkeychecking true`) · branch: `plan-1386-dev` @ `605efd4a2935e52b15124034e00c16527f48e80d` · Spark scope: `/home/zpm/github/plan-artifacts/plan-1386/1386-r03/` · Aunix scope: `~/plan-artifacts/plan-1386/auto-lang/r03-*/` · outcome: **AC-01 / AC-02 / AC-03 PASS** (T-01～T-05 complete; T-06 review & T-07 merge remain open):
- **V-05 实机执行（`run_aunix_v05.sh`，按执行指南 §6 C 逐件 `rsync` → `sha256sum -c` → `mv -T incoming accepted` → `ldd` + `timeout 30` → `scp` 回收）**：
  - `v19-c`: `sha256=58276f7d0324c24e608eea3646a7b2f86c92bd316d7738f47a563139e2efc88e`, `rc=0`, `stdout=c=42`, empty stderr, `libc.so.6` / `ld-linux-x86-64.so.2` resolved to `/nix/store/fsd4vbp9zjd9iaicq2fb9lpc1h5j973y-glibc-2.42-100/`.
  - `v19-cpp`: `sha256=5488985f77ff9e43664f48be5fb30fb9523776d2c65e41f1399e14f9f97185bd`, `rc=0`, `stdout=cpp=42`, empty stderr, glibc 2.42-100.
  - `v19-rust`: `sha256=3cd78b26438d588d8e0737a3db45665411f74a1a55e26646c272e2eb0c21ac30`, `rc=0`, `stdout=rust=42`, empty stderr, glibc 2.42-100.
  - `v19-mixed`: `sha256=9d3f4955a5ea0b2a231e4a39acd71e499065d0d83b9f88e91b4a338c80709ea1`, `rc=0`, `stdout=mixed=42`, empty stderr, glibc 2.42-100.
  - `v20-mixed`: `sha256=ca7a1b0a62fc5df3f100196bb7b70e6d71dc285725712983a560e372e53ade1f`, `rc=0`, `stdout=mixed=43`, empty stderr, glibc 2.42-100.
  - **V-05 篡改负控 `v19-bad-sha`**（副本追加 `\x00`，`tampered_sha=564a2b2de6ec86e8ead75153b8f5e3c0cb453acb7c5a6d66b9cdc264ba43b5c1`）：Aunix 执行前 `sha256sum -c` 返回 `rc=1`（`incoming/probe: FAILED`），`accepted=absent`、`exec_rc=absent`（零执行）。
- **V-06 兼容性与稳定指纹**：`git diff --stat "$(git merge-base master HEAD)..HEAD"` 仅含 `scripts/aunix_cross.py` 与 `scripts/test_aunix_cross.py`（`1576` 行新增，旧 `prepare_ace_linux.py` / `ace_linux_suite.py` 未触动）；`aunix_cross.py verify` 通过且语义指纹保持 `a605934d470ff7bd857a610c0b740f395f6de2e5f99a6e43b0cab7587f53c6c8`。
- **材料留存**：保留 `1386-r02`、`1386-r03` 及 Aunix `~/plan-artifacts/plan-1386/auto-lang/r03-*` 供 T-06 复审与下游 X2（UI-264）消费；不提前清理。

2026-12-19 · stage: review & merge (T-06 / T-07 **PASS**, archived) · merged SHA: `a51d39bda957cf05b5bec50d7cd2fb48644d5fc8` (`--no-ff` from `plan-1386-dev@605efd4a2935e52b15124034e00c16527f48e80d`):
- **T-06 独立复审（AC-01～AC-04）**：
  - `git diff --stat $(git merge-base master plan-1386-dev)..plan-1386-dev` 仅含 `scripts/aunix_cross.py` 与 `scripts/test_aunix_cross.py`（`1576` 行新增）；`scripts/prepare_ace_linux.py` 与 `scripts/ace_linux_suite.py` 未触动；`find /home/zpm/github/.wt/lang-1386 -type l` 为空（0 symlink）。
  - 专测 `python3 -B -m unittest discover -s scripts -p 'test_aunix_cross.py' -v`：**14/14 PASS**（`1.099s`）；`aunix_cross.py verify` 返回 `verified: true`，指纹 `a605934d470ff7bd857a610c0b740f395f6de2e5f99a6e43b0cab7587f53c6c8`。
  - 确认无自动安装、无全局配置覆盖；SD-01/SD-02 沉淀范围准确。
- **T-07 冻结验证、规范沉淀与清理（AC-05）**：
  - 合入后 `master@a51d39bda` 复跑 `test_aunix_cross.py`：**14/14 PASS**（`1.051s`）。
  - `cargo t infra-fixed`：**134/135 PASS**（`4.665s`）；唯一失败 `test_fixed_groups.FixedGroups.test_linux_prepare_missing_inputs_are_listed_before_bundle_creation` 来自 `PLAN-1377`（`56ed86765`）在 Linux 宿主触发 `ValueError: prepare the cross-build on native Windows`，与 `PLAN-1386` 正交，未绕过。
  - 规范沉淀：`SD-01` → [ace-linux-suite.md](../../specs/auto-test-case/ace-linux-suite.md)；`SD-02` → [fixed-regression-baseline-and-ownership.md](../../specs/auto-test-case/fixed-regression-baseline-and-ownership.md)。
  - 清理记录：已移除工作树 `/home/zpm/github/.wt/lang-1386/auto-lang`（0 symlink）、删除分支 `plan-1386-dev`、删除组目录 `/home/zpm/github/.wt/lang-1386`、清理 Spark `/home/zpm/github/plan-artifacts/plan-1386/` 与 Aunix `~/plan-artifacts/plan-1386/`（下游可由 `master` 脚本即时 `configure` 重建）。

## 10. 待澄清事项

实际 Zig 版本、Rust 目标安装方式、Aunix 解释器及运行库位置随 1379 和 X2 核实。若当前工具无法表达约定 ABI，保留完整失败和最小样本，交工具负责人评估可用版本。不得静默改 triple、降低测试或改发 musl。
