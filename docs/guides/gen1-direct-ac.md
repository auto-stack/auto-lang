# Spark ARM64 直接 AC Gen1 编译器入口（PLAN-1448）

[PLAN-1448](../plans/1448-m4-aace-gen1-direct-ac.md) · [Host 消费范围](../specs/auto-ac/aac-hosted-profile.md#spark-gen1-direct-ac) · [1406 原路径报告](../reports/plan-1406.md)

本指南交付 M4 第五批的 `debug` 所需的直接 AC 构建路径：在 DGX Spark Linux ARM64 上，由 Gen0
把 `semantic_modules()` 与 `semantic_driver.at` 组成**完整同源语义入口**，经 AC 装配、检查、共享
MIR、Cranelift ARM64 ELF 发射与 LLD 静态链接，产出一个可执行的原生编译入口。它**不使用 A2R
或 rustc 生成 Gen1**，不新增公开模式，也不替代 [1449](../plans/1449-m4-aace-gen1-build-modes.md)
的模式选择、Worker 接线和正式发布。旧 `probe-native-compile <scratch-dir>` 入口保持原样兼容。

## 1. 入口与产物

```text
target/debug/probe-native-compile --spark-compile <new-absolute-dir>
```

需要预先构建本树运行库与探针工具，并以环境变量给出运行库和链接器：

```bash
export P=~/autostack/plan-artifacts/plan-1448
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=6
export ACE_LINUX_ELF_LINKER="$(rustc --print sysroot)/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld"
export ACE_AAC_COLLECTIONS_LIB="$PWD/target/aarch64-unknown-linux-gnu/runtime-dev/libace_collections_runtime.a"
```

在 Spark 新树从源码复建：

```bash
cargo build --offline --locked --profile runtime-dev --target aarch64-unknown-linux-gnu \
  -p ace-collections-runtime -p ace-text-runtime -p ace-sched-runtime
cargo build --offline --locked -p ace-aac-gen1-conformance \
  --bin probe-native-compile --bin abc-av-run
cargo test --offline --locked -p ace-aac-gen1-conformance --bin probe-native-compile
target/debug/probe-native-compile --spark-compile "$P/native"
```

成功时目录里只有完整产物与记录，均为先写临时文件/暂存目录再原子放置或改名：

- `aac-gen1-direct.elf`：静态 ARM64 ELF64 可执行文件（入口 `_start`，`e_machine=183`，无动态解释器/依赖）。
- `direct-ac-record.json`：结构记录（`schema: "gen1.direct-ac/1"`），含来源提交、模块清单摘要、编译路径、
  代码生成后端、目标/ABI、运行库与工具身份、请求/实际授权、模块级主机导入集合、链接凭据摘要与摘录、
  ELF 大小与摘要、分段耗时、预算与失败阶段（成功为 `null`）；不是旧 `compile.manifest`。
- `aac-gen1-direct.link.txt`：LLD 链接收据原文；记录中保存路径、长度、BLAKE3/SHA-256 和节选；`authorization.host_imports` 是模块级 lower 主机导入集合（83 项，含未触发面），实际生效授权以 `authorization.granted_caps`（可达 5 项）为准。

失败时目录里没有 `aac-gen1-direct.elf`、`direct-ac-record.json` 或链接收据，只留
`direct-ac-failure.json`（`status: "refused"`、`failure_stage`、`code`、`message`、分段/阶段 trace），
进程非零退出，并尝试回收 `.stage-1448` 暂存目录。成功记录只在 ELF、收据、暂存回收与记录本身全部
完成后发布；任何一步失败都删除已放置的半成品后写失败记录。

旧入口的用法与返回合同保持原样：`probe-native-compile <abs-dir>` 仍执行旧 AC(mn) 探针，
打印 `PROBE assembled ok` / `PROBE native link REFUSED` 并以 0 退出（该拒绝现状不变）。
`--spark-compile` 的目录必须是新的或空目录，否则退出 2。

## 2. 闭包、后端与授权

`--spark-compile` 的输入固定为 `semantic_modules()`（65 个模块）加 `main.at = semantic_driver.at`，
共 66 个输入模块（清单摘要 `5f4d59a8a35bae3c8fc941deb680dc5ddd3d8f0d46bbf8826f79a103699cff66`）。
经 `assemble_stdlib_sys_inputs` 装配后进入检查的是 94 个模块（摘要
`afd04d7209a1efd476e53c356e22d4af7b120c880e0c9a71119607d8a477fac2`，含 stdlib/sys 同源集合）。
探针对 `AssemblyBackend::A2R` 与 `AssemblyBackend::Ac` 的装配输入逐个模块名/内容/provider 做对照；
当前两者闭包**逐模块相同**，`only_a2r`、`only_direct_ac`、`content_diff_modules`、
`provider_diff_modules` 与 `provider_selection_diff_modules` 均为空（没有后端专属库差额）。
若后续出现 backend 专属 provider 候选，记录会逐项列出差异模块与摘要，不能用“同源”概括。

- 编译路径：`compile_path: "direct-ac"`；代码生成：`codegen_backend: "cranelift"`；目标：
  `aarch64-unknown-linux-gnu`；链接：真实 LLD 静态链接 + `libace_collections_runtime.a`。
- 生成阶段不调用 rustc/A2R：`runtime_generation: {"a2r": false, "rustc": false}`。在没有 `rustc`/`cargo`
  的 `PATH=/usr/bin:/bin`、`RUSTC=/bin/false` 下实跑成功，`strace -f -e trace=execve` 只见 probe、git
  与 `ld.lld`/`rust-lld` 的版本/链接调用，未见 rustc 或 A2R 子进程。
- 预算未放宽：前端 `WORK_OWNED_64MIB`（64 MiB）、输入上限 4 MiB、MIR 验证分析上限 16 MiB、
  链接输入上限 128 MiB；不声明 `AGE_ELEM_VIEW_CAPABILITY`（`age_caps: false`）。
- 授权可缩不可扩：默认请求仍沿用 sys 向量 12 项；入口实际可达并获得的是 5 项：
  `platform.file`、`platform.mem`、`platform.file.path`、`platform.env`、`platform.clock`。
  记录中的 `host_imports` 是 lower 后模块级主机导入全集（83 项，含未触发面），不是逐项授权；生效授权只看
  `granted_caps` 与实际 MIR capabilities。
  测试用 `AAC1448_REQUEST_CAPS` 只能填上述已知项的子集，出现未知/额外项立即拒绝；缺所需项则在
  lowering 的 `authorize` 阶段以 `mn.unsupported.host.unauthorized` 拒绝。

## 3. 编译真实用户用例

产物就是 Gen1 语义编译入口，输入/输出协议与 [1406](../reports/plan-1406.md) 的
`aac1053-compile` 相同：设置 `AAC1047_INPUT`、`AAC1047_OUTPUT`、`AAC1047_TYPED=1`、
`AAC1047_HIR=verify|mir`，需要 ABC 时设置 `AAC1055_ABC`，`A2X_RT_BUDGET=33554432`。在输入目录下
以 8 秒预算运行；`mir` 报告为 `MIR aac.base-mir/1 <字节数>`，ABC 字节数必须等于报告长度。
ABC 交 `target/debug/abc-av-run <abc> [owner-module]` 在 AV 独立解码、验证并执行，读取 JSON 的 `value`。

已实测（与同版 A2R 基线 `target/debug/prepare-gen1` 产物 `reference/aac1053-compile.exe` 对照）：

| 输入 | HIR | 基线报告/ABC | 直接 AC 报告/ABC | `abc-av-run` |
|---|---|---|---|---|
| `return 2 + 3 * 4` | mir | `MIR aac.base-mir/1 280` / 280 B, SHA-256 `862944cb…` | 同左逐字节相同 | `14` |
| `return 257` | mir | `MIR aac.base-mir/1 140` / 140 B, `1f922985…` | 同左 | `257` |
| `return 81 - 38` | mir | `MIR aac.base-mir/1 210` / 210 B, `a299d418…` | 同左 | `43` |
| `return 2 + 3 * 5` | mir | `MIR aac.base-mir/1 280` / 280 B, `68ba8148…` | 同左 | `17` |
| `return missing_name` | verify / mir | `ERROR bind.unresolved 0 23..35`，无 ABC | 同左 | — |
| `return 2 + 3 * 4`（verify） | verify | `hir(schema: "auto.hir.core.draft", …)` | 同左逐字节相同 | — |

拒绝后消费者不得复用同路径残留的旧 ABC：驱动在错误输入下不写 ABC（保持旧文件不变），调用方必须在
每次 `mir` 运行前清理/隔离 ABC 路径，并仅在报告不是 `ERROR` 时承认新 ABC。实测把上次成功 ABC 留在
同目录再运行 `missing_name`，旧 ABC 字节未变、报告为 `ERROR`、重跑合法例重新得到 280 B / `14`。

## 4. 拒绝、回收与恢复

每类失败都有可辨阶段与代码，且不留下成功记录或半成品 ELF：

| 注入 | `failure_stage` / `code` | 观察 |
|---|---|---|
| `ACE_AAC_COLLECTIONS_LIB` 缺失 | `runtime` / `runtime.env` | 退出 1，只有拒绝记录 |
| `AAC1448_REQUEST_CAPS=platform.mem,av.aggregates/1` | `authorization` / `caps.request` | 拒绝额外能力，未进入编译 |
| 运行库换成 x86-64 归档 | `target_gate_rejected` / `mn.unsupported.target-runtime` | 报告实际 ELF 机器 62 与目标 183 |
| `AAC1448_REQUEST_CAPS=platform.mem`（缺真实所需项） | `authorize` / `mn.unsupported.host.unauthorized` | 点名缺 `platform.file` 与导入 `auto.platform.file.close.v1` |
| 链接器退出非零 | `link` / `mn.infra` | 报告 `ELF linker exit Some(42)`，无暂存残留 |
| 链接器写出错误架构/坏 ELF | `link` / `mn.admit.elf` | 报告 `not executable`，无暂存残留 |
| 链接器挂起，`MN818_TEST_LINK_WALL_MS=800` | `link` / `mn.infra` | `exec deadline exceeded after 800ms… clean-up completed=true`，进程树被杀死并回收 |
| `probe-native-compile --spark-compile relative-dir` 或多余参数 | 进程退出 2 | 仅用法信息，不建目录 |

上述负控后恢复原条件再运行 `--spark-compile` 新目录成功，并重跑合法例得到 `14`/`257`。链接失败的
不透明 ELF 或超时都不会发布 `direct-ac-record.json`，因此不可被 1449 消费为成功件。

## 5. 实测时间与适用判断（交 1449）

Spark 同机串行、同输入、全新目录成对测 3 次（未并发压测）。A2R 基线 `prepare-gen1`（compile-only，
`target/debug/prepare-gen1`，`ACE_PREPARE_GEN1_COMPILE_ONLY=1`）与直接 AC `--spark-compile` 总墙钟：

| 样本 | A2R 基线 | 直接 AC | 差值（AC−基线） |
|---|---:|---:|---:|
| 1 | 101.04 s | 102.76 s | +1.72 s |
| 2 | 100.77 s | 100.41 s | −0.36 s |
| 3 | 103.99 s | 103.54 s | −0.45 s |
| 中位 / 范围 | 101.04 s（100.77–103.99） | 102.76 s（100.41–103.54） | 中位 +1.72 s（−0.45–+1.72） |

基线用 `strace -f -tt -e trace=execve` 定位 rustc 启动点，分两段：装配+检查+A2R 发射
58.39–59.87 s，rustc+链接 40.90–44.23 s。直接 AC 的分段（3 次，ms）：
assemble 129–131；closure_compare 293–334；check 17411–17579；authorize 5–6；lowering
5583–5795；units_admit 26020–27964；emit 42467–43519；link 736–792；publish 1–2；
总 100.4–103.5 s。直接 AC 免掉了 A2R 和 rustc，但 MIR 单元准入与 Cranelift 发射合计约 70 s，
整体并不比基线更快（中位慢约 1.7 s）；这是保留的变慢样本，不据此宣称提速。`stages_ms` 同时含 `lower_emit_link`
 汇总项（与其分段重复），记录顶层的 `publish_ms` 为 6600–6885 ms（发布收据、移入 ELF、暂存回收与记录串行化的时间，
 在记录对象构造前计），逐段与总墙钟的差额主要来自此项及进程外口径。

产物作为 Gen1 编译器的用例时间（全新目录，8 s 预算，5/3 次样本）：

| 场景 | A2R 基线中位（范围） | 直接 AC 中位（范围） |
|---|---:|---:|
| 最小拒绝路径（启动+I/O） | 0.0021 s（0.0016–0.0031） | 0.0040 s（0.0026–0.0045） |
| 单例 `2 + 3 * 4` → ABC → AV | 0.231 s（0.229–0.251） | 0.767 s（0.759–0.817） |
| 连续小批 5 例（14/257/43/17/42） | 1.198 s（1.177–1.201） | 3.728 s（3.721–3.749） |

逐例报告与 ABC 摘要和基线相同；直接 AC 的单例执行约慢 3 倍，但远低于 8 s 用例预算。适用场景需由
[1449](../plans/1449-m4-aace-gen1-build-modes.md) 结合模式、缓存与周转目标综合判断；本指南不把直接 AC
外推到 M7 自举、完整 AACE 认证或 Windows/PE 启动。平台路由的宽标量签名集合与类型表白名单一致（I64/U64/I8/U8/U32/F32/F64）；
编译闭包实测需要 U64 签名与 I64 取负，F32/F64 取负臂复用 collections 发射约定并已实现，但当前语义闭包未直接触发该臂。

## 6. 未开放面与后继

- 只交付独立探针路径与记录格式；不新增公开模式或 `prepare-gen1` 参数（归 1449）。
- 不提供缓存、命中/失效或增量（归 1447）；不提供旧的 `compile.manifest` 伪造件。
- 不支持直接 AC → LLVM、rustc Cranelift 或 rustc 优化级实验；不支持 Windows PE、Win32 SDK、
  D-1045-01 的 A2R argv 读回、完整 Host SDK、M5 稳定服务或 M7 三代固定点。
- 未在集合、调度、动态对象或外部 provider 上宣称新能力；只在当前语义入口实际使用的语言/标准库范围内
  完成正反例与恢复。
