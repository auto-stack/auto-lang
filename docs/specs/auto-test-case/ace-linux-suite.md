# ACE Linux 原生专组

## 固定入口

`cargo t ace-linux` 显式选择 `ace-native` 包、`linux` 集成测试目标和
`(^|::)linux::` 命名空间。Windows 常规、ACE 聚合和正式 PERF 入口都排除该专项。
原生 Linux x86-64 的平台检查在准备前执行。Windows、WSL 和其他架构会在此步退出。
`--list` 和 `--select-only` 支持只读预览。

## Windows 或 Spark 制备与 Aunix 验收

Windows 在干净、冻结的工作树沿用原命令。Spark 在同一命令追加 `--spark-toolchain <X1 toolchain.json>`。两机各自在本机取得 Zig，目标链接器均为同代来宾可用的 x86-64 ELF。

```text
python -B scripts/prepare_ace_linux.py --out <绝对交付包路径> --zig <Zig路径> --elf-linker <供VM执行的ELF链接器>
```

输出路径是计划材料目录内的新目录。准备入口使用 Rust 的 `x86_64-unknown-linux-musl` 调试/测试目标、
Zig 和明确给定的 Linux 链接器，输出 `ace-linux-bundle/2` 清单。清单绑定源码修订、Cargo.lock、
工具身份、组配置、预期测试名、命令结果及各交付文件的 SHA-256。
交付内容包括同源 Hello、AV ABC 与 runner、AV 交互入口 `av-repl`、AC ELF、A2R/A2C 可用的 ELF、Linux 集成测试程序、
目标运行时对象与 VM 链接器。外层通过 SCP 交付。准备和传输时间与 VM 用例时间分开记录。

在原生 Linux x86-64 环境用 Python 3.11 或更高版本执行：

```text
python3 /abs/bundle/ace_linux_suite.py --bundle /abs/bundle --revision <修订> --manifest-sha256 <摘要> --out /abs/hello-result --stage hello
python3 /abs/bundle/ace_linux_suite.py --bundle /abs/bundle --revision <修订> --manifest-sha256 <摘要> --out /abs/tests-result --stage tests
```

结果目录在交付包的同一父目录下新建。有同版本源码检出时也可用
`cargo t ace-linux --linux-bundle <bundle> --linux-revision <修订> --linux-manifest-sha256 <摘要> --out <新目录>`，
加 `--discover-only` 可核对发现。执行入口先校验平台、清单、固定组、哈希、ELF 类型和 ABI；
缺失或漂移的预构建产物使入口拒绝，执行端无补构建路径。

Hello 四路同源分别核对退出 0、stdout 为 `Hello, world!` 加单个 LF、空 stderr。
AV 另核宿主执行摘要和 guest 返回值。准备阶段报告受阻的路径记 `NOT_RUN`。
完整组核对真实 libtest 发现与清单逐名一致，逐条实跑并保存独立的原始双流、终态、时长与收尾。
过程使用本地绝对路径与受管进程组。截止时定点清理专项进程组。

## S4d 双宿主制备与逐键签收（PLAN-1397 SD-01）

- [执行指南 §10](../../guides/m35-spark-execution.md#s4d) 给出双端命令、分批选择、验收与回退。宿主只允许
  Windows x64 MSVC 和 Linux AArch64 GNU。Spark 校验 X1 的工具与 Zig 身份，宿主选用 AArch64 rust-lld，
  生成器显式启用 Cranelift x86。X1 的 GNU 2.42 应用目标不参与语言包链接。交付物中的 `elf-linker`
  是经独立核验的目标工具。准备前拒绝混用两类链接器、目标环境污染和覆盖已有输出。
- 无选择器产出 /2，模块或显式用例产出 /3，独立 `--stdlib-spec` 产出 /4。三类选择不得混用。
  `ace_linux_inputs.py` 从同版 inventory v2 和仓内断言重建语言与标准库输入。/3 按源、兄弟文件、
  预期和具名跳过核每个声明键。主包及静态归档沿用 musl。动态 worker、Python、Rust 和 C 的共享库
  走 GNU 2.38，按实际依赖核装载条件。目标 Python 要求 CPython 3.14 x86-64 的匹配 SOABI。
  GNU Linux 制备机可静态读取已准备的 provider。直接 AC 只接受 Linux x86-64 SysV 合同和 .a，
  不在 ARM 宿主装载目标库。每包记录 provider 锁，双方核同批一致。
- 同代 Aunix x86-64 执行后，`compare_ace_linux_results.py` 完整模式要求外部提供输入、标准库和索引
  三份文件摘要，核实每轮清单、结果、原始双流、批次与真实系统代际。重放保留原失败和理由，
  最终轮无失败、无未清理工作目录。仅同一制备方且公共输入相同的后续批次可复用公共结果。
  核 12 批 2174 个语言声明格（2059 个执行项、115 个具名跳过项）与 5 例 17 个标准库格。
  只核单批或单宿主不能签全量。先由
  `ace_linux_resources.py` 验证动态端口、内存采样及回收计数，并保留原始流摘要。
  `compare_ace_linux_results.py` 的 `native_stdout` 仅对 `av.parity.1090.typed-handle-return`
  的指定 AC 调度臂允许两个独立任务的输出换序，要求两行各一次、退出 42。AV 仍核原序及完整捕获。
- 旧 /1～/4 的平台和阶段边界保留。制备通过不授予 ARM64 执行 x64 专组的能力，也不改变
  Windows 本机验收、正式传输或桌面发行要求。版本、输入、工具或平台条件失配时保留旧入口，
  先恢复经验证的 Windows 制备包并复核 Hello 与多文件 pilot。

## AV 交互入口与回归（PLAN-1179）

进入交付包目录运行 `./av-repl`。在提示符输入 `2 + 3 * 4` 得到 `14`，再输入 `var n = 41` 和 `n + 1` 得到 `42`。交互命令与支持范围见 [ACE 会话规范](../ace-migration/m2-sessions.md)。

`ace-linux-bundle/2` 的完整测试运行同包中的 REPL 进程，检查算术、布尔、跨行变量、错误后的继续执行、重置、退出及 EOF。用 `--stage repl` 单独重放。纯发现或具名测试过滤维持原选择。执行入口继续接收 `ace-linux-bundle/1` 的原有阶段。

## 普通语言语料三端验收（PLAN-1181）

`scripts/prepare_ace_linux.py` 支持可选参数 `--language-modules <模块名 ...>`（如 `01_controls 02_basics`）
与 `--language-cases <Case ID ...>`。显式传入后输出 `ace-linux-bundle/3`（未传时保持 `ace-linux-bundle/2`）：

```text
python -B scripts/prepare_ace_linux.py --out <绝对交付包路径> --zig <Zig路径> --elf-linker <Linux链接器> --language-modules 01_controls 02_basics
python3 /abs/bundle/ace_linux_suite.py --bundle /abs/bundle --revision <修订> --manifest-sha256 <摘要> --out /abs/lang-result --stage language [--case <Case ID>] [--backend av|ac-direct|a2r]
```

- **准备职责（Windows 或 Spark 干净冻结工作树）**：通过 `auto-case migration-inventory --schema-version 2` 从
  `language.suite.ad` 无损投影选中模块/用例，拒绝零选择；交叉构建静态 musl `av-worker`、
  `no_std` Linux 静态运行时（`libac_text_runtime.a` / `libace_collections_runtime.a`），用
  `ace-linux-ac-lang` 为直接 AC 启用行生成通过依赖审计的静态 ELF64（或捕获 `mn.source-diagnostic/1`），
  用 `a2x-worker` `daily-emit` + `rustc --target x86_64-unknown-linux-musl` 为 A2R 启用行生成静态 ELF64
  （或捕获 `a2x.source-diagnostic/1`），写入 `language-plan.json` 与清单文件哈希。
- **执行职责（Aunix 原生 Linux x86-64）**：`--stage language` 先验平台、清单、全部文件哈希、静态 ELF64
  头与 `language-plan.json` 网格完整性（缺格、重复、源哈希漂移、零选择、非 ELF/COFF 均在执行前以 exit 2 拒绝）；
  随后在 Aunix 本机以 `av-worker case-serve` 实跑 AV（含诊断与文本/单元通道），直接执行 AC/A2R 静态 ELF 并保存
  原始双流与退出/信号，按原 TestCase oracle 独立判定并输出 **Case ID × Check ID × 后端 × 平台** 报告。
  具名跳过行记为 `SKIP` 并保留原 `issue`/`reason`/`owner`，不执行、不充 PASS；变异 oracle 必判 `FAIL`（exit 1）。
- **兼容承诺**：`ace_linux_suite.py` 保持接收 `ace-linux-bundle/1`、`/2` 与 `/3`；对 `/2` 包调用 `--stage language`
  以 `PREPARATION_REQUIRED` 拒绝，`--stage hello`、`--stage repl`、`--stage tests` 行为不变。

## 普通语言车道的项目、运行期观测与节点 oracle（PLAN-1251）

`ace-linux-bundle/3` 的语言计划与判定在 PLAN-1251 起补齐下列与 Windows 父侧对等的义务；包 schema 不变
（仍为 `/3`），下列能力以计划行与判定器版本体现：

- **多文件 Case（项目）**：`migration-inventory --schema-version 2` 的 `semantic.case.files` 是入口源之外的
  兄弟模块。准备端把它们与入口源一并落到工作目录，在计划行写 `project: {entry_path, files: [{path, text, sha256}]}`，
  并按 Windows 父侧的同一形状投递：AV `case-serve` 请求带 `project`（`{entry_path, files: [{path, source_b64}]}`），
  `ace-linux-ac-lang` 请求带 `project`（经 `build_direct_ac_linux_project` → `request_language_project` 前门），
  `a2x-worker` `daily-emit` 请求带 `package: "app"`，有兄弟模块时另带 `files: [{path, text, package}]`（包名按
  `ac_a2r_lang.rs` `package_closure` 的 `use` 推导）。声明 `ac.source.modules.packages/v1` 的单文件行同样走项目入口。
- **准入**：兄弟模块的 `sha256` 漂移、项目内重复路径在执行前以 exit 2 拒绝。前端诊断的信封按 Windows 父侧
  （`ac_mn.rs`）的同一规则绑定：取信封 `path` 所指文件的源哈希——入口或任一兄弟模块；`path` 不对应任何项目文件时回落到入口。
  其余哈希判 `source_sha256 mismatch`。单文件 Case 始终绑定其唯一源。
- **运行期传输（直接 AC）**：判定器移植原生父侧的三个读取器（`config::language_run_trap`、
  `language_run_result`、`strip_lang_transport_lines`）。`MN-LANG-TRAP <nonce> <mn.trap.*>` 与 exit 70 配对，
  作为 run 阶段的 `mn.trap.*` 诊断按原预期判定；`MN-LANG-RESULT <nonce> <text|object> <hex>` 与 exit 0 配对，
  作为 `av_channel`/`result` 预期的观测，声明标量出口的行拒绝结果帧；两类传输行从 guest stderr 剥离后再比较
  声明的 stderr。与原生读取器一致，遇到一条不合规定的行即整个流“无观测”：nonce 不符、种类不在白名单、重复的传输行、
  畸形帧（缺通道、通道名不符、奇数位或非十六进制）；行按 LF 切分，匹配前去掉行尾 ASCII 空白。陷阱只在 `completion` 为 error 的
  预期下充当诊断。未捕获的语言错误（exit 73 加认证尾行）在 error 预期下是 `lang.error` 诊断，在成功预期下判该行 `FAIL`。
- **运行期陷阱（AV）**：step 的 `outcome: "trap"` 以其独立的 `trap` 种类在 run 阶段判定，与 `ac_av.rs` 一致。
- **阶段词表**：直接 AC 的原生 `verify` 阶段映射为探针词表的 `typecheck`，但 code 为 `mir.*` 的 cause 保持 `verify`
  （`ac_mn.rs` 的 `mapped_stage`）；AV 与 A2R 的预期保留各自生产者的阶段名。
- **节点 oracle**：计划行的 `expect.nodes` 非空时，AV 取 step 的 `nodes`，直接 AC 以
  `av-worker node-observe`（stdin `{"source_b64","source_path"}`，stdout 一行
  `{"schema":"avworker/1","op":"node-observe","nodes":[…]|null}`）取得同一 979 生产者对同源的观测。
  每个声明的 `name → [视图文本]` 须找到同名节点且文本逐项、按序相等；无节点报告（含旧包的 `av-worker`
  不识别该操作）是该行的具名 `FAIL`。A2R 的预期不带 `nodes`，不判定。
- **兼容承诺**：不带 `project`、`nodes` 或传输行的计划行判定与此前相同；`--stage hello`、`--stage repl`、
  `--stage tests` 不变。
- **32 位宽退出码认证传输（PLAN-1258 SD-02，2026-12-07）**：
  - POSIX 内核仅保留退出码低 8 位（`code & 0xff`），导致预期大于 `255` 或为负数的 `i32` 标量退出码
    （如 `av.parity.1080.pipe-neighbor-binop` 预期 `603`、`posix_exit = 91`）无法单靠 `waitpid` 区分高位。
  - Linux ELF 包装器在 `lang_nonce != 0` 且为标量 `i32` 入口时，若返回码 `< 0 || > 255`，在 `mn_exit` 前通过
    `mn_lang_exit_report` 向 stderr 写出带当前链接 nonce 的认证帧
    `MN-LANG-EXIT <16-hex-nonce> <8-lowercase-hex-u32>\n`；正常 `0..=255` 退出零输出。
  - `ace_linux_suite.py::_language_wide_exit` 校验 nonce 与 `(wide_exit & 0xff) == posix_exit`
    并将该行从 guest stderr 剥离，随后对 `expect['exit']` 执行完整 32 位有符号整数比对（错 nonce 忽略、内核低位不符判 FAIL）。
- **collections-source AV 配方与 A2R 结构化 lowering 拒绝（PLAN-1263 SD-03，2026-12-07）**：
  - `prepare_ace_linux.py` 纳入 `ac-av/collections-source-run-v1`（`av`），`ace_linux_suite.py::judge_language_av`
    对该配方校验 `av_core_version == 'av.collections/1'` 并兼容无 `step.console` 的响应负载。
  - `ace_linux_suite.py::_a2r_backend_outcome` 与 `judge_language_a2r` 对齐 Windows `ac_a2r_lang.rs::backend_outcome`，
    在 `expect.completion.kind == 'error'` 且非 `link`/`tool` 阶段时将 `lowering`（提取 `a2x.*` 码）/ `compile` /
    `frontend` 拒绝按原结构化 stage/code/message oracle 判定。
- **Linux `sched` 静态库打包、`sched` 臂尾行认证与 A2R 非零运行时退出判定（PLAN-1267 SD-03，2026-12-08）**：
  - `prepare_ace_linux.py` 同步交叉构建 `-p ace-sched-runtime`（`libac_sched_runtime.a`）并经 `sched_lib_linux` 字段传给 `ace-linux-ac-lang`。
  - `ace_linux_suite.py::judge_language_ac` 对 `arm == 'sched'` 在退出码为 `73` 时同样校验 `MN-LANG-EXIT <nonce>` 尾行并分类为 `run / lang.error`
    （覆盖 `lang_error=false` 但经 `mn_sched_lang_fail` 报告的调度拒绝）。
  - `ace_linux_suite.py::judge_language_a2r` 对 `prepared.status == 'ready'` 且 `expect.completion.kind == 'error'` 时将非零退出按 `run / a2x.program-exit` 匹配原 oracle。
- **Linux `x86_64-unknown-linux-gnu` 动态 `av-worker-gnu`、`dlopen` 外来 provider 与 CPython 桥接（PLAN-1270 SD-02，2026-12-08）**：
  - `av/src/foreign_source.rs` 新增原生 Unix（非 musl）`dlopen`/`dlsym`/`dlclose`/`dlerror`（`RTLD_NOW | RTLD_GLOBAL`）动态库加载器及宿主目标校验（`x86_64-unknown-linux-gnu` vs `x86_64-pc-windows-msvc`），静态 `musl` 构建保留 `foreign.platform` 拒绝；`crates/auto-bindgen/src/rust_import.rs` 补充 `F0_LINUX_TARGET = "x86_64-unknown-linux-gnu"`。
  - `av/examples/ace-linux-foreign-prep.rs` 与 `scripts/prepare_ace_linux.py::_prepare_foreign_providers` 使用 `zig cc -target x86_64-linux-gnu.2.38` 交叉构建 `av-worker-gnu` 及 `providers/<name>/out/lib<name>.so`（Python provider 经 `PYO3_CONFIG_FILE` CPython 3.13 与 `-Wl,--allow-shlib-undefined` 链接），并以 `check_elf(..., static=False)` 校验；`crates/auto-lang-core/src/test_cases/inventory_probe.rs` 与 `prepare_ace_linux.py` 透传 `foreign`、`error_kind` 与 `error_span`。
  - `scripts/ace_linux_suite.py::admit_bundle` 放行 `providers/` 下静态资产与动态 `.so`（`check_elf(..., static=False)`）；`judge_language_av` 在 `row.get('foreign')` 存在时经 `_gnu_runtime_env` 探测 Aunix `ld-linux-x86-64.so.2`、`LD_PRELOAD=libpython3.13.so` 与 `PYTHONHOME=sys.prefix` 拉起 `av-worker-gnu`，并在 `error_span` 比对中回落读取 `language_error.span`。
- **Python `import_module` 夹具、CPython 3.14 桥接、Torch 缓存隔离与活体独立参考边界（PLAN-1271 SD-02，2026-12-08）**：
  - `crates/auto-lang-core/src/test_cases/inventory.rs` 在 v2 投影（`semantic.case`）中对声明了 `import_module` 的用例追加 `import_module: {virtual_path, bytes, sha256, text}`；`scripts/prepare_ace_linux.py` 将其透传至 `language-plan.json`；`scripts/ace_linux_suite.py::admit_language_plan` 校验其 SHA-256 并在 `judge_language_av` 物化至 `work/import-<tag>` 传入 `req['import_module']`（收尾清理 `import-*`）。
  - `scripts/prepare_ace_linux.py::_prepare_foreign_providers` 将 `PYO3_CONFIG_FILE` 升级至 CPython `3.14`（`lib_name=python3.14`）；`scripts/ace_linux_suite.py::judge_language_av` 在 `foreign` 存在时将超时升至 `45s` 并将 `TORCHINDUCTOR_CACHE_DIR` 隔离至 `store/torchinductor`，保证 `work_leftovers: []`。
  - 对存在跨 OS PyTorch `f32` 1-ULP 差异的 `py.float-args.1129.torch-lr-computed`，`prepare_ace_linux.py` 打包规范参考 `crates/auto-lang/test/cases/ace-m2/python-1129/float_args_ref.py` 与 SHA-256；`ace_linux_suite.py` 校验 `python_reference` SHA-256，现场运行 `python3 -I -B` 独立参考，要求 Auto/AV stdout 与本机参考 **100% 字节一致** 且本机参考与静态 oracle 每行差值不超过 **1 ULP（IEEE-754 `f32`）**。
- **Linux Rust (`f0_text`) / C (`parity1093_c`) 外来 provider 与静态 ELF 链接（PLAN-1272 SD-02，2026-12-08）**：
  - `crates/auto-bindgen/src/{rust_import.rs,c_import.rs}` 保持默认 `to_manual_manifest` / `parse_provider_header` 对 Windows 宿主的既有靶向拒绝（保护冻结 `ace-abi` 401 项测试），并新增显式 `to_manual_manifest_for_target` 与 `parse_provider_header_for_target` 供 Linux 交叉准备（`ace-linux-foreign-prep.rs`）、跨平台 `foreign_source.rs` 与 `a2x-worker` 调用；`crates/auto-lang-core/src/test_cases/inventory_probe.rs` 在 `native` 与 `a2x_hir` 绑定上同步投影 `foreign`。
  - `scripts/prepare_ace_linux.py` 在逐用例编译循环前准备 `f0_text`（`libf0_text_provider.so` + musl `libf0_text_provider.a`）与 `parity1093_c`（`libparity1093_c.so` + musl `libparity1093_c.a`），并将 `foreign` 及 musl `self-contained/{libc.a,libunwind.a}` 传给 `ace-linux-ac-lang` 与 `rustc`。
  - `experimental/ace/crates/native/src/{foreign_lower.rs,lower.rs,emit.rs,linux_lang.rs,link_driver.rs,platform_io_linux.rs}` 贯通 System V `CallConv`、`emit_language_foreign_unit_elf_with`、静态链接归档序（provider `.a` 先于 musl `libc.a`/`libunwind.a`）、`link_elf_with_libs_opts(..., allow_multiple_definition=true)`（处理 `std` Rust foreign staticlib 与 `no_std` `ac_text_runtime` 的 `rust_begin_unwind`/`rust_eh_personality` 重叠）及 `audit_elf_dependencies` 对静态 ELF 内 `STB_WEAK` 符号的放行。

## 首批迁移义务

| 来源 | 用例或 oracle |
|---|---|
| PLAN-1040 ELF-00 | 本机 argv、缺失产物与不可执行文件准入 |
| PLAN-1040 ELF-01 | 真实静态 ELF、双流 UTF-8/NUL 和退出 42 |
| PLAN-1040 ELF-02 | openat 第四参数、文件 mode 与 errno |
| PLAN-1040 ELF-03 | ELF 跨目标缓存身份、恢复、错误 ABI/COFF 拒绝。Windows PE twin 独立保留 |
| PLAN-1040 ELF-04 | 未定义外部符号导致真实链接拒绝 |
| PLAN-1040 ELF-05 | AV console、mmap、文件操作、取消及上限 |
| PLAN-1040 ELF-06 | 截止清理父子进程与独立邻居存活 |
| PLAN-1040 VMEM | AC 匿名映射、页粒度、借用/释放生命周期 |
| PLAN-1041 OUT-01 AC | 静态 ELF 原始双流及依赖审计 |
| PLAN-1041 OUT-01 AV | 字节 sink kind 2、双流 UTF-8/NUL/emoji、guest 返回 20 |
| PLAN-1041 OUT-04 | AC 默认 SIGPIPE 和真实断管 |

WSL 分发与路径映射属于既往执行证据。当前准入控制覆盖错平台、清单/文件哈希漂移、缺工具、
ABI/COFF 错件以及本机进程清理。Windows 的构建与测试收据和 Aunix 的发现、实跑与清理收据独立记账。

## PLAN-1377 r3 `/4` standard-library admission amendment (2026-12-18)

- `scripts/ace_linux_suite.py::admit_stdlib_plan` now requires `manifest.stdlib` summary and
  rejects missing/non-integer `total_rows`/`ready_rows`/`error_rows`, row-count mismatch, duplicate
  `(id, backend)`, and ready/error count drift before creating output or spawning a test process.
  This closes a T-04 copy-control finding where a dropped `stdlib-plan` row with a refreshed
  manifest file hash was accepted as 16 PASS. Covered by
  `AceLinuxBundleAdmissionControls.test_admit_stdlib_plan_rejects_count_duplicate_status_and_summary_drift`.
- PLAN-1377 r3 records a regenerated x86-64 baseline (5 cases / 17 declared rows) from current
  stdlib code/tests; original PLAN-1063 36/130 is historical and not an exact-reproduction gate.
  See `docs/specs/stdlib/design/linux-validation.md` §4 and PLAN-1377 §9. Aunix results remain
  platform-specific; unsupported `std.math` I64 / `std.text` Char AC-direct combinations are
  named boundaries and are not counted PASS.

## 与 Spark 原生 ARM64 主机探针的边界（PLAN-1379 SD-02 / PLAN-1381 SD-02）

`cargo t ace-linux` 及其配套脚本 `scripts/ace_linux_suite.py`（`TARGET = 'x86_64-unknown-linux-musl'`）
是面向 Windows 或 Spark 交叉制备、`x86_64-unknown-linux-musl` 静态包与 Aunix x86-64 目标机的显式专项入口。
它不承担 DGX Spark（`aarch64-unknown-linux-gnu`）本机宿主准入与原生测试探针职责；在 ARM64 Linux
宿主上运行该专项必须保持在 `check_platform()` 前置拒绝（`ace-linux requires native Linux x86-64; got Linux aarch64`），
同时保留 `cargo t ace-linux --select-only` 与 `cargo t --list` 的只读可读性，不得通过放宽架构校验冒用旧入口。
Spark 原生固定组走独立的 `prepare_plan` 宿主绑定与 `verify_native_artifact_arch` 门禁。

## 同源静态对照与成本口径（PLAN-1378 B10，2026-12-19）

- **同源样本。** `ace-linux-bundle/3` 的 `--stage hello` 与 `--stage language` 是同一修订、manifest
  摘要和静态 x86-64 musl 产物上的可比较入口。hello 的 `hello.at` 须与
  `crates/native/tests/cases/linux_hello.at` 逐字节相同；AV 用 `hello.abc`、`av-owner.txt` 和
  `mn-linux-av-runner`，直接 AC 用 `hello-ac.elf`，A2R 用由实际生成 Rust 和 rustc 命令得到的
  `hello-a2r.elf`，A2C 行保留来源并单列。四路都要求退出 0、stdout 精确 `Hello, world!\n`、空 stderr，
  AV 另核 guest 摘要的成功终态和入口值 0；A2C 或框架退出 0 不并入三端结论。
- **语言同源正控。** `av.parity.1078.baseline-value` 的 AV/AC/A2R 业务值为 14（A2R 的 stdout 为
  `value:14\n`），`av.parity.1085.multifile-call` 连同 `lib.at` 的同一工程为 42（A2R 为
  `value:42\n`）；逐 Case、逐 Check、逐后端判定，退出 0 本身不等于通过。host、adapter、工具和来源
  摘要随行保留；畸形或缺失反馈回到对应 owner，不改写原预期。
- **身份与反控。** 执行前核修订、manifest SHA-256、全部清单文件哈希、静态 ELF 类型/机器和语言网格
  的源/预期摘要。错修订、错 manifest 摘要，或替换源/二进制而未重绑身份，必须在创建输出、执行目标
  前以 exit 2 拒绝。把源或二进制合法重绑为值 17 的副本，原 14 预期仍必须执行后判 exit 1 FAIL
  （`expected 14, actual 17`）；不得以新值回填旧预期或把重绑副本当作正控。
- **时间边界。** 启动项从直接创建目标子进程前量到首次 stdout 观察，端到端另量到退出被回收且双流
  收完；两值分别留原数，不把传输、验包外层或计时工具有的开销混进去。至少保留每端一次首样与五次热
  运行，按 AV→AC→A2R、AC→A2R→AV、A2R→AV→AC 轮换，逐次留原始数与中位数、范围。首样在本轮已验正控
  之后量取，页面缓存为热，不宣称冷缓存；不设性能门槛。
- **内存与体积边界。** 单子进程峰值 RSS 用目标机可用的进程统计工具量取，单位为 KiB（例如 GNU time
  的 `%M`，并由每次同 argv 的独立运行核业务结果）；AV 包含 runner，不把进程树各进程峰值相加。
  体积分别列 ABC/ELF、必须的运行器和 provider/资源、共享依赖及完整交付总量，按路径和内容去重；
  静态 musl ELF 的“无动态依赖”须由 ELF 头核实。源码、链接器、测试框架、日志与仅制备用产物不计入
  hello 运行闭包，完整 manifest 总量另列。
- **制备成本。** 以 `manifest.json` 的 `commands` 和同级 `*-preparation/commands.json` 的逐条墙钟
  为源，归类为公共工具/身份核对、AV runner 编译、AC 生成与链接、A2R 发射与 rustc、单列 A2C、
  共享 worker 构建和其他测试语料工作。单条命令同时生成 AV wire 和 AC ELF 时只记一次并标明共享，
  不把同一墙钟复制给多个端；工具自身合并的阶段只报可量边界。命令和与最外层准备墙钟之差另列为
  控制器开销；顺序命令是在已有 target 缓存上实测，不宣称为每端清洁构建耗时。
- **适用边界。** 本节的成本与判定只属于该 x86-64 Aunix、musl、控制台样本；不是 GUI、跨主机、
  跨架构或发布 SLA 的数字。GUI 直接 AC 的入口与阻断见
  [语言源原生车道](../auto-ac/language-native-lane.md)；Spark ARM64 的未验列交本案 §9 与 S3e。

## PLAN-1377 r5 amendment — AV Python identity, Linux AC diagnostics and run transport (2026-12-19)

- **AV Python interpreter/provider identity.** The GNU `av-worker` and its Python provider are
  prepared with `PYO3_CONFIG_FILE` for CPython 3.14 (`version=3.14`, `abi3=false`,
  `lib_name=python3.14`). The runner process must use a matching Python3.14 environment; running
  the suite under the older Python 3.13.15 env does not supply the matching SOABI/libpython or
  numpy/torch and misreported 60 language rows. On the Aunix host the existing
  `python3-3.14.7-env` (`SOABI=cpython-314-x86_64-linux-gnu`, numpy 2.4.4, torch 2.11.0) is used
  for the suite process only, with `_gnu_runtime_env` supplying its `PYTHONHOME`/libpython.
  Missing modules, worker exits and Python exception classes remain real FAILs; `SKIP` is not
  converted, and no global Python installation is changed. `py.float-args.1129.torch-lr-computed`
  retains the pre-existing 2 s AV wall-clock boundary on a cold torch import (D-1129-04); isolated
  warm replay succeeds and the wall budget was not relaxed.
- **Direct AC source refusals.** `build_module_elf` returns `LinuxAcBuildOutcome::Diagnosed`
  (not the generic build_error) for the real native closure-capture refusal: a bound
  `mn.source-diagnostic/1` snapshot with path/source hash/`Operation::cold`, primary 0, stage
  `verify`, code `mn.unsupported.capture`. Other `Unsupported` reasons and ordinary link/build
  failures remain `Error`; capture types were not widened. Linux scalar generic ELFs use a
  TrapProbe lowering with an `mn_typed_trap(reason)` shim; the shim writes the authenticated
  `MN-LANG-TRAP <nonce> <label>` line for the six `typed_entry::trap_label` arithmetic reasons
  and exits 70. The Linux `_language_transport` reader accepts the same authenticated trap
  names as the Windows `scalar_trap` path (existing collection trap list plus the five scalar
  overflow names); unknown/forged/wrong-nonce lines remain no-observation.
- **Entry and stage mapping.** Linux direct AC language lowering now uses the same
  domain-to-arm dispatch and `effective_language_entry` role selection as Windows (script
  coexisting with declared `main` returns 42; declaration-only/normal addition controls stay
  unchanged). The AV judge has its own `_av_corpus_stage` mirroring `ac_av.rs::map_diag_stage`
  (known stages unchanged, unknown defaults to verify); the shared A2R `_corpus_stage` stays
  unchanged. The existing source oracles and counts are not rewritten.

## Spark 到 x86-64 独立交叉工具链边界（PLAN-1386 SD-01，2026-12-19）

- `scripts/aunix_cross.py` 提供面向 DGX Spark（`aarch64-unknown-linux-gnu`）的独立 GNU 交叉工具链模块
  （`configure` / `verify` / `probe` / `target_env` / `merge_env` / `verify_x86_64_elf` / `verify_x86_64_archive`），
  默认目标 `x86_64-unknown-linux-gnu`（`zig cc -target x86_64-linux-gnu.2.42`），用于 Rust、C、C++ 与混合静态库探针
  及 UI 下游交叉构建复用（`UI-264`/`UI-265`/`UI-266`）。
- 与 `scripts/prepare_ace_linux.py`、`scripts/ace_linux_suite.py`（`x86_64-unknown-linux-musl` 完整语言包与 `cargo t ace-linux`）
  严格分离：`aunix_cross.py` 不修改旧包入口，其小样本探针结果**不能**替代完整 Linux 语言回归或正式 `ace-linux` 专组签收。

## Spark 本机三端对照（PLAN-1407）

在 Linux AArch64 的可信检出根运行[本机集成入口](../../../scripts/spark_parity.py)。先按计划 §6 同版构建 dev 工具与三份 runtime-dev 归档，指定全新、绝对、仓外的输出路径。四个 Linux 制备示例使用显式 `--aarch64`，省略时仍制备 x86。入口从当前 auto-case 导出 migration-inventory v2，经 [独立输入](../../../scripts/ace_linux_inputs.py) 核来源与语义。语料漂移时须先对差，保留新增检查。

- `pilot` 运行 1078 和 1085，`controls` 分别修改主源和兄弟模块并复原，按原预期识别错误。`language` 按声明逐键制备和执行，支持重复传入 `--case` 做定向调查。缺声明、原 SKIP、预期诊断与实际成品执行分别统计。任一 RUN 不满足原预期时命令返回 1。制备外部库失败时保留受影响键，继续独立检查。
- AV 用本机 GNU worker，A2R 在本机从生成的 Rust 编译，直接 AC 用显式目标的单源、工程与系统包入口，核 ELF64 LE 的 EM_AARCH64，沿用认证报告与完整值判读。`stdlib` 从五例系统探针选择三端各自声明，核文件操作和回环服务端证据。ARM 静态 AC 不接外部归档。旧 F0 文本视图和 Python 帧不属于已准入的 AAPCS64 签名，详见 D-1407-01/02。
- [B10 入口](../../../scripts/spark_b10.py)先以一个新目录制备 Linux Hello 三端，保留返回的清单 SHA-256。复核来源和主机并取得空闲窗口后，传同一目录、`--manifest-sha256` 与全新 `--out`。本机静态 GNU runner 和 A2R、零 CRT AC 均无解释器与共享库依赖。首样和五个轮换热样的首次输出、端到端、独立 RSS 按上文 1378 分项核验。仅限同机控制台，不与 Aunix musl、GUI 或其他主机拼对。
