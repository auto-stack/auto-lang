---
plan_id: PLAN-1407
status: executing               # drafting → executing → execution_done → reviewed → archived
feature_name: m35-spark-s3e-arm64-parity
author: [Codex]
plan_revision: 1
created_at: 2026-12-20
updated_at: 2026-12-20

# /auto-plan:review 逐项核过 §5 的 SD-* 后定稿（无契约变化则保持为空）：
supersedes_spec_components: []
new_spec_components: []
touched_goals: []             # 引用 docs/specs/goals.md 的 GOAL-NNN

affects: [auto-test-case/ace-linux-suite]                   # 受影响的 specs 路径，如 [auto-lang/vm]
current_step: 1
total_steps: 7
---

# [PLAN-1407] m35-spark-s3e-arm64-parity

## 0. 变更摘要

用户由 01a28efe-4551-7da0-bc44-5699278cad28 分派本会话在 Spark 新建并实施 S3e，授权范围内修复、验证、条件式复审合入归档。只改 auto-lang，不推送。并行 S5b、1406 D4 与 NOTES-009 各有 owner。

## 1. 目标

交付可重建的 ARM64 本机三端语言及标准库实测与 B10 扩展，明确每个未通过、未执行和未声明的键。保留 x86 判据和原始回退入口。

## 2. 架构方案

复用 migration-inventory v2、1397 独立输入、Linux 现有 judge 与 1404 显式目标 API。单列 Spark 本机集成入口，验目标、来源、输出与恢复，不改变 Aunix 包协议和默认选择。

## 3. 技术栈

Linux AArch64，Rust dev/runtime-dev，ld.lld，Python 3，readelf，GNU time。真实 auto-down 同组 detached。材料 /home/zpm/autostack/plan-artifacts/plan-1407/auto-lang，执行树 /home/zpm/.codex/worktrees/lang-1407/auto-lang，plan-1407-dev。

## 4. 需求分析与背景调查

- docs/design/strategy/v06-m35-delivery-roadmap.md §2 S3e，docs/design/83-spark-native-linux-and-arm64.md §2，docs/specs/overview.md 的多目标职责，docs/specs/auto-test-case/{language-feature-matrix,ace-linux-suite}.md 与 docs/specs/auto-ac/linux-native-platform.md。限定本机扩展，S5c、D7、M7、GUI 和跨机签收除外。
- docs/plans/archive/{1375,1378,1383,1384,1391,1404}-*.md §9 及 docs/reports/plan-*.md。1375 原 SHA 9dc0f8c675 不在本地对象库，历史重写后的候选从 530639131 父 3601c359a 核锁及输入。821/3104 只作旧基线。1378 x86 B10 的 AV runner、直接 AC、A2R 分段规则保留。1383 仅子集，1384 文件和回环，1391 启动、1404 三库与静态链接。1405 AV 不证明 AC 外部异步端口，D-1405-01 仍开。
- 本地 master ce042fa72 对 103b91dc1 及 f3dcedbb8 无非文档变化。远端 ls-remote master 00bea2bbb，计数器 1403，双方独有 83/14，不同步、不重置，未见重复。scripts/new-plan.sh 原子占号，52ad00cc7。

## 5. 详细设计

以 suite/case/check 为键，文件、source/工程、绑定、oracle、skip 和所属模块为属性。两版原始输入独立导出后全外连接。本版从作者行生成独立业务预期，模块和后端分列。每个 RUN 保留生成/编译、实际执行、业务值或诊断、工具失效、拒绝和清理。无运行的诊断通过不充执行。未声明、声明跳过、未支持、失败分别保留。真实失败做最小反例与正控、根因修复和相邻消费者重验。超出批准的能力扩展具名交回，禁止改分母或改预期。
用显式目标区分单源、工程与系统包。AV 用原生 worker，A2R 核发射源、编译和 ELF，AC 核受检机器码与目标库、nonce、错误及完整值，禁止回退其它端。文档同步路线图 §2、报告与 §9 里程碑交接。
### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-test-case/ace-linux-suite.md | x86 B10 → 补 Spark 本机三端重建、身份及适用边界 | 分清两机结果 | AC-01～04 |

## 6. 测试设计

初始均未执行。work 在专树按 1404 §6 构建三库与 ABI 观察器，cargo build --locked 制备 auto-case、av-worker、a2x-worker、mn-linux-av-runner 与 Linux 示例。按 docs/guides/m35-spark-execution.md §10 导出 inventory、inputs 与 stdlib。新增 scripts/spark_parity.py 或等价显式集成，实跑每个适用键，输出在材料区。review 独立重算与反控。merge 冻结并集 cargo t ace-spark-av ace-spark-a2r ace-spark-stdlib ace-spark-platform-io 及 cargo test --locked -p ace-native --test spark_runtime_1404 --test spark_elf_1391 -- --include-ignored --test-threads=1，按实改扩组。检查占用后错峰，各阶段单列时间和条件排除。

- V1 两版键、声明、源码与预期逐项比较，拒绝缺键、重键、错摘要。V2 全语言，1078 值 14→17 原预期失败→恢复，1085 lib.at 工程 42，核负例明确诊断和宽值，不能仅验低字节。
- V3 五个标准库输入按声明投影，核文件替换、回环服务端与实际值，1404 错机、缺符号、拒绝与旧件重开，1384 权限与恢复。
- V4 1378 Hello 三端同一源，EM183、身份/错件控制，14 字节精确输出、空错误流、退出 0，AV guest 0。空闲时首样 + 5 热轮换，首输出、回收双流、独立 RSS、体积/共享依赖、制备分段和总时长。保留原始值、环境和竞争，拒跨机拼对。

### 本机复建

从干净实施树根目录运行。P 为本案已登记的新一轮绝对材料目录，TMPDIR 在其下。Python 用材料区内 --copies 建独立 venv，装 numpy==2.2.6 torch==2.7.1，使用系统 Python 3.12 与 libpython，Rust provider 用锁匹配的离线 pyo3。先核全机空闲。各目录必须全新。默认 x86 示例不带 --aarch64，Aunix 仍用原制备与准入。脚本只接受本机受信任源码与工具，执行前核制备提交、源锁和工具哈希。

```bash
export ACE_LINUX_ELF_LINKER="$(rustc --print sysroot)/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld"
export M35_RUNTIME_DIR="$PWD/target/aarch64-unknown-linux-gnu/runtime-dev"
export M35_X86_RUNTIME_DIR="$PWD/target/x86_64-unknown-linux-gnu/runtime-dev"
export ACE_LINUX_TEXT_OBJECT="$M35_RUNTIME_DIR/libac_text_runtime.a"
export M35_ABI_DIR="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=5 RUST_MIN_STACK=16777216
mkdir -p "$TMPDIR"
cargo build --locked -p auto-lang --bin auto-case -p ace-av --bin av-worker -p ace-a2x-worker --bin a2x-worker
for cpu in aarch64 x86_64; do
  cargo build --locked --profile runtime-dev --target "$cpu-unknown-linux-gnu" -p ace-text-runtime -p ace-collections-runtime -p ace-sched-runtime
done
cargo build --locked -p ace-native --example ace-linux-hello --example ace-linux-ac-lang -p ace-av --example ace-linux-stdlib-prep --example ace-linux-foreign-prep
cargo rustc --locked --target aarch64-unknown-linux-gnu -p ace-av-core --bin mn-linux-av-runner -- -C target-feature=+crt-static
for stage in pilot controls stdlib language; do
  "$P/py/bin/python" -B scripts/spark_parity.py "$stage" --out "$P/$stage"
done
python3 -B scripts/spark_b10.py "$P/hello"
# H 取制备返回的 SHA256，独立复算后在空闲窗口执行
python3 -B scripts/spark_b10.py "$P/hello" --manifest-sha256 "$H" --out "$P/b10"
```

## 7. 验收标准

- AC-01 work/review · V1 分母和差额可复建。
- AC-02 work/review · V2 三端每键可追，失败、拒绝、未覆盖与恢复真实，范围内缺陷修复并验消费者。
- AC-03 work/review · V3 按实际平台和支持分列标准库与运行库。
- AC-04 work/review · V4 同机可比实测，无跨机或冷启动推断。§9 给 W1、W2、OS-102。
- AC-05 merge · 最终来源与主线核对，落规范、报告、归档及守卫清理。

## 8. 执行步骤

- [x] T-01 work · 独立，scripts/ace_linux_inputs.py 与两树 inventory，V1/AC-01。
- [ ] T-02 work · 接 T-01，crates/native/examples/ace-linux-ac-lang.rs 与 scripts/spark_parity.py（新），V2/AC-02。
- [ ] T-03 work · 接 T-01，crates/av/examples/ace-linux-stdlib-prep.rs 与 spark_runtime_1404，V3/AC-03。
- [ ] T-04 work · 接 T-02 pilot，crates/native/examples/ace-linux-hello.rs、scripts/spark_parity.py，V4/AC-04。
- [ ] T-05 work · 接前四项，核修复、重验、§9 交接与 SD-01，AC-01～04。
- [ ] T-06 review · 冻结提交逐条复审，复核 SD、遗漏与债务，AC-01～04。
- [ ] T-07 merge · 复审通过后核冻结并集、采用、归档及清理，AC-05。

## 9. 复审记录

stage: new · PLAN-1407 r1 · outcome: pass · next: work。以本次合同提交 §0～8 为授权快照。无原生任务跟踪器时以 §8 为准。
合同 824953e07 §0～8，依据用户明确实施委派进入 work。

- [✅ 已完成] T-01 · 7714fbf8d，专树与 §3 一致，auto-down 48cd962。空窗 5 jobs，cargo build --locked dev 四工具 69.098s，ARM/x86 三库 1.297/1.120s。git archive 3601c359a crates/auto-lang/test/cases 到材料区，同一当前 auto-case migration-inventory --schema-version 2 --suite 各自 language.suite.ad 用 4.212/4.189s。3601c359a 为本地 1375 最后代码合并点，锁 f5eecabe…24c1 与归档匹配，语言输入树无差，非原 SHA 或原工具复跑。suite/case/check 全外连接，仅替换绝对根后两版各 47 文件/821 Case/3104 唯一键，增删改 0。按键排序的 [suite,case,check,semantic] 列表紧凑 UTF8 sort_keys SHA256 11c2d20407d2edf0d72fcdeb6e1c1a1f728ef488b45a2c120ddfd007e26008cf。V1 比对及 compare_rows 删末项、重首项、改首 oracle_sha256 均按预期拒，合计 1.150s。
- ace_linux_inputs.py 0.295s 三端语义 2f559ee118efa3b0fa407606101f5768e8179d399598987e528564fe0c185335，2174 键，AV 753、AC-direct 636+115 SKIP、A2R 670，三端该 check ID 缺声明 68/70/151。另 ac-native 两条 scalar SKIP（1080 pipe、1092 with）属旧 117，其 1078 RUN 是 Gen1，与 28 gen1 合 29。其余 930 只对账。五标准库输入 0.061s，17 格含 5 A2Py。未把声明充实跑。

### 开发与首轮

- 在 02:38:14 起观察到 1406 cargo-nextest archive ace-aac-host 4069932，后有 4086885、4100746 的重制备和 4106588 run-prepared。先做比对、轻量改动与文档，02:45:43 进程空窗才启四例构建（距首次观察约 449s，含并行轻工作）。scripts/tests 的 test_ace_linux_*.py 19 项 0.726s，扩 test_*ace_linux*.py 46 项全部通过，0.829s 含运行 0.728s，不叠加。无产品判据变化。
- d74a7171d 示例构建 40.410s，静态 GNU AV runner 10.572s。首轮 pilot 4/6（5.804s）和 stdlib 10/12（15.173s）。新脚本误写 libac_collections_runtime.a，导致 4 项 AC 制备失败，未启动目标。e69c47d36 修正为 libace_collections_runtime.a，并显式核三库。同步主线 1f2402e63 的 D4 环境变量与标量改动，653f6aeb1 重编工具/示例 9.986/10.970s，未改锁与语料。保留原 1406 全部内容。
- V2 pilot 6/6（6.250s，结果 83ed8e10…5d1f），controls 6 组实改 + 恢复全部符合（7.443s，含导出输入）。新控制逐项业务墙钟（秒，含制备、子进程和工作目录清理）为 1078 AV 0.075070/0.061457、AC 0.225558/0.232259、A2R 0.313617/0.293346，1085 AV 0.147561/0.132892、AC 0.223442/0.232103、A2R 0.309917/0.307530。新源和新 ELF 绑定，原预期 14、42 各收到 17、43 并拒绝，恢复原源码后重新通过。
- V3 stdlib 12/12（18.564s，结果 5868e9f4…d833），重用 1397 既有五例，AV 与 A2R 的 conv 1111511、math 0、text 内核 83343165 后返回 0，三端文件失败保旧、替换为 new 后重读并清理，三端 HTTP 各收到一次 GET / HTTP/1.1、200 OK、hello。AC 前三个未声明，A2Py 5 属本案外。制备 9.9556s + Rust 0.2126/0.1876/0.2104/0.3804/0.6973s，运行 AV 0.2642/0.1022/0.1410/2.3399/3.1249s，A2R 0.0012/0.0012/0.0018/0.0024/0.0237s，AC 0.0019/0.0049s。发现与清理未单计。
- 1093 显式 C provider 尝试 5.245s，manual.validate 首拒，旧示例 expect 导致进程 101，整批未执行。bbbcb65a1 改为显式退出 2、每个 provider 的失败分列，并继续独立行。重编示例 4.493s，移除旧未使用导入。本机全语料基线 bbbcb65a1132f7a4848a62e6ea0ee98018ac2e7b，锁 940cb44c20a24f98b12b87740ff816140cd76f5d8412f83e4f9ada378ab88d05，套件 939069704eed636a827215f41f16c573c8f8ffbad6deca5a2764b5f7eccc66cc，inputs f0a5d944abc017ccf90992ca4cb2bc1678acf4a8f5065a8da774a7a362c878c4。

### 里程碑双端交接 · M3.5 · auto-lang / PLAN-1407 r1 · AC-01～04

本机非图形。来源 bbbcb65a1132f7a4848a62e6ea0ee98018ac2e7b，基线 1f2402e63，依赖 auto-down 48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9。输入和锁见上，采用待合入。各端重建，不能复用本地二进制。失败保留该端上一已验工具和数据，再实跑旧入口，按源、工具、目标、ABI 和结果逐项复核。

| item / owner | target 与影响 | inputs / checks / rollback | 状态 |
|---|---|---|---|
| V1·V2 / W1 1399 | Windows-native 语言与标准库 | auto-case migration-inventory v2，比较同 revision 的 suite/case/check、工程、绑定、oracle、skip。按原生 AV/A2R 请求核 1078 14↔17、1085 42↔43、多文件缺件，不改预期。恢复作者文件后重跑。无发行包 | 本机见 V1/V2，Windows 未验 |
| V3 / W1 1399 | Windows-native 文件、回环、纯数据包 | build_stdlib_inputs 输出原五例，沿 Windows 适用的本机入口核 1111511、文本、失败保旧、真实 GET 与权限恢复。不可把 Linux shim 和 PyO3 准入移作 Win64 | 本机见 V3，Windows 未验 |
| V2·V3 / W2 1400 | Windows-native 直接 AC、PE/COFF 与动态库 | 核原 Win64 直接 AC 的 1078/1085、错误与完整值、1093 C/Rust 授权、错架构拒绝及合法 DLL 恢复。Linux 示例 opt-in 仅验宿主构建，不能把 ELF 当 PE 或把 AV 结果算给 AC。没有变更默认 Win64 ABI | Windows 未验 |
| V2·V3 / OS-102 V-09 | Aunix-x64-CLI | 按 docs/guides/m35-spark-execution.md §10 原 /3 与 /4 入口重建，显式核来源、锁、manifest 和 suite 摘要。使用默认 x86 示例，核 EM62、实际运行、同版语言与标准库、错摘要/错 ISA、旧件恢复。1398/1403/1405 的 SysV 另验。ARM 本地探针不发布来宾包 | Aunix 未验 |
| V4 / W2 与 OS-102 各自复核 | Windows-native 与 Aunix-x64-CLI 分机 | 只在本机核原 Hello、原始双流、guest 与 1078/1085。新 B10 只扩 Spark 栏，旧 1378 x86 独立保留，跨机错配拒绝。回退至原 1378 同源入口 | 未替签任何 x64 成本 |

未动 GUI、发行选择、工具链默认、D-1405-01、M7。所改 ACE Linux 示例和 Python 探针不参与产品安装。W3a/b 现场与 S5c/D7 另案。

## 10. 待澄清事项

2026-12-20 用户确认保留 1378 独占判据。ToDesk_Session 持续约四核时仅交带竞争参考值，正式签收等待空闲窗口，不停止他人进程。若新 ABI、外部 provider 能力或成本判据需改变，交用户裁定，先完成不依赖该决定的部分。
