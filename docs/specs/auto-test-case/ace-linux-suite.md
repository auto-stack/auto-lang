# ACE Linux 原生专组

## 固定入口

`cargo t ace-linux` 显式选择 `experimental/ace` 的 `ace-native` 包、`linux` 集成测试目标和
`(^|::)linux::` 命名空间。Windows 常规、ACE 聚合和正式 PERF 入口都排除该专项。
原生 Linux x86-64 的平台检查在准备前执行。Windows、WSL 和其他架构会在此步退出。
`--list` 和 `--select-only` 支持只读预览。

## Windows 准备与 Aunix 验收

在干净、冻结的 Windows 原生工作树执行：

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

- **准备职责（Windows 干净冻结工作树）**：通过 `auto-case migration-inventory --schema-version 2` 从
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
