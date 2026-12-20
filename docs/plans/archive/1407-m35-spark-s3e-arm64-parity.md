---
plan_id: PLAN-1407
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: m35-spark-s3e-arm64-parity
author: [Codex]
plan_revision: 1
created_at: 2026-12-20
updated_at: 2026-12-20

# /auto-plan:review 逐项核过 §5 的 SD-* 后定稿（无契约变化则保持为空）：
supersedes_spec_components: [docs/specs/auto-test-case/ace-linux-suite.md]
new_spec_components: []
touched_goals: []             # 引用 docs/specs/goals.md 的 GOAL-NNN

affects: [auto-test-case/ace-linux-suite]                   # 受影响的 specs 路径，如 [auto-lang/vm]
current_step: 7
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
cargo build --locked -p auto-lang --bin auto-case -p ace-av --bin av-worker -p ace-a2x-worker --bin a2x-worker -p ace-av-core --bin mn-linux-av-runner
for cpu in aarch64 x86_64; do
  cargo build --locked --profile runtime-dev --target "$cpu-unknown-linux-gnu" -p ace-text-runtime -p ace-collections-runtime -p ace-sched-runtime
done
cargo build --locked -p ace-native --example ace-linux-hello --example ace-linux-ac-lang -p ace-av --example ace-linux-stdlib-prep --example ace-linux-foreign-prep
cargo rustc --locked --target aarch64-unknown-linux-gnu -p ace-av-core --bin mn-linux-av-runner -- -C target-feature=+crt-static
for stage in pilot controls stdlib language; do
  "$P/py/bin/python" -B scripts/spark_parity.py "$stage" --out "$P/$stage"
done
# language 有已知失败，单独保留 rc=1 后再进行本段。空闲窗口逐条计时
rustc -Vv
cargo build --locked -p ace-native --example ace-linux-hello
cargo rustc --locked --target aarch64-unknown-linux-gnu -p ace-av-core --bin mn-linux-av-runner -- -C target-feature=+crt-static
cargo build --locked -p ace-a2x-worker --bin a2x-worker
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
- [x] T-02 work · 接 T-01，crates/native/examples/ace-linux-ac-lang.rs 与 scripts/spark_parity.py（新），V2/AC-02。
- [x] T-03 work · 接 T-01，crates/av/examples/ace-linux-stdlib-prep.rs 与 spark_runtime_1404，V3/AC-03。
- [x] T-04 work · 接 T-02 pilot，crates/native/examples/ace-linux-hello.rs、scripts/spark_parity.py，V4/AC-04。
- [x] T-05 work · 接前四项，核修复、重验、§9 交接与 SD-01，AC-01～04。
- [x] T-06 review · 冻结提交逐条复审，复核 SD、遗漏与债务，AC-01～04。
- [x] T-07 merge · 复审通过后核冻结并集、采用、归档及清理，AC-05。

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

### V2 全量 · bbbcb65a1

- 02:48:24～02:55:55，§6 language 返回 1，451.220s，2174 唯一声明 = 1979 PASS + 80 FAIL + 115 SKIP。auto-case 发现 4.205s，provider 制备约 6.92s。AV 工作者墙钟合计 65.408s，AC 制备/目标 165.222/0.455s，A2R 发射编译/目标 204.296/0.907s，清理计入逐项总时间未独立计。最慢旧样本 av.parity.1124.json-csv-packages 的 AC 3.146847s。三端同有 RUN 的 632 例中 629 三端通过，差 1093 Rust 三例。
- AV 启动 worker 751，499 成功、151 预期诊断、31 预期陷阱、70 非预期准入拒绝。2 个 C provider 未制备。AC 492 成品运行，含成功 467 与运行负例 25，generic 179、collections 251、closures 39、sched 23。另 139 预期制备诊断，5 外部拒绝。13 项完整值与 OS 状态不同（1080 pipe-neighbor-binop 603/91）。A2R 530 成品运行，含成功 524 与运行负例 6，另 129 前端及 8 后端预期诊断，3 外部拒绝。工程 AV/AC/A2R 为 43/27/34，其中多文件 30/24/29，包能力 15/5/7。
- 每格 PASS/FAIL/SKIP。缺声明不补格。AC SKIP 原因 AC-SCOPE-PYTHON 67、D-1144-01 36、D-1144-C1 12。历史 1377 的 x64 结果不搬用。

| 模块 | AV | AC-direct | A2R |
|---|---|---|---|
| 01_controls | 19/0/0 | 19/0/0 | 19/0/0 |
| 02_basics | 24/0/0 | 24/0/0 | 24/0/0 |
| 03_numbers | 33/0/0 | 32/0/1 | 33/0/0 |
| 04_text | 5/0/0 | 5/0/0 | 5/0/0 |
| 05_calls | 30/0/0 | 30/0/0 | 30/0/0 |
| 06_functions | 34/0/0 | 34/0/0 | 34/0/0 |
| 07_collections | 63/0/0 | 63/0/0 | 63/0/0 |
| 08_types | 43/0/0 | 43/0/0 | 43/0/0 |
| 09_patterns | 15/0/0 | 15/0/0 | 15/0/0 |
| 10_dynamic | 42/0/0 | 38/0/4 | 42/0/0 |
| 11_modules | 23/0/0 | 10/0/13 | 14/0/0 |
| 12_ownership | 64/0/0 | 63/0/1 | 63/0/0 |
| 13_errors | 25/0/0 | 25/0/0 | 25/0/0 |
| 14_generators | 29/0/0 | 28/0/1 | 29/0/0 |
| 15_generics | 120/0/0 | 118/0/2 | 120/0/0 |
| 16_comptime | 26/0/0 | 25/0/1 | 26/0/0 |
| 17_async | 47/0/0 | 26/0/21 | 45/0/0 |
| 18_metadata | 20/0/0 | 16/0/2 | 18/0/0 |
| 19_ffi | 0/5/0 | 0/5/0 | 0/3/0 |
| 20_script | 3/67/0 | 3/0/67 | 3/0/0 |
| 21_composition | 4/0/0 | 2/0/2 | 4/0/0 |
| 22_domain | 1/0/0 | 1/0/0 | 1/0/0 |
| 23_stdlib | 11/0/0 | 11/0/0 | 11/0/0 |

- 独立重算 2.622s。按 index 从新建 inventory 核每行 declaration、源及 oracle 摘要、状态、成功业务值、ELF SHA/机器、AC 目标/nonce 和 530 份 A2R manifest 共 1590 个源文件。工具锁及内容匹配，host.json SHA 262f9e729d43410e0a54be8346808dbfca71c51c3cadf53e94c1991a737afca0。results.jsonl SHA 6322ae8204675e4c245a6cd64820dbafbbb9fdc0b8a4a5e0305ca3140fc3994b。按原始行序，ace_linux_inputs.digest 对 [case,check,result] 列表为 c644761513600fc45c91933d0ee15b8e267d8a2bde16a86a6231b68f79a4d331，对失败 [case,check] 列表为 cfcde39b884cb7bd8eff5de80897b6ce30f8a17c7318a875636f1d1ea799dd20。
- **反例与边界**。以 §6 language 追加 --case av.parity.1093.rust-length-not-strlen、--case av.parity.1093.explicit-c-library、--case py.float-args.1129.torch-lr-computed 可最小复现。80 失败恰为三端所有 RUN 且有 foreign 绑定的键。AV py 67 与 f0_text 3 实际 foreign.manifest，C parity1093_c 两条在制备 manual.validate 因 foreign.abi 被拒。A2R 三条 f0_text 在 load_prepared_foreign 选冻结 Win64 F0 目标时拒 ARM。AC 5 条均 mn.foreign.target。含 AV/AC/A2R 16/2/1 条预期报错也因阶段或错误码不符判 FAIL。新增借用视图、帧和外部静态链接需 ABI owner 另立合同，不旁路准入。D-1405-01 仍开。

### V4 · 1378 ARM 扩展

- [✅ 已完成] T-04 · bbbcb65a1。本机 Ubuntu 24.04.3 Linux 6.11.0-1014-nvidia AArch64，GB10 20 逻辑 CPU，127606636 KiB，rustc 1.100.1，binutils 2.42，无清缓存和 CPU 固定。早前 ToDesk_Session 占约四核，02:53:37 起确认已退出，未停止任何进程。语料跑完 02:55:55，核完结果后才启动 B10。02:56:23～29 进程复核无其他编译/测试/重载，mpstat 前后 99.32/98.17% idle，load 1.80/4.34/6.66 → 1.66/4.27/6.62。仅有低占用后台服务。AutoTerm 编译在其后约 02:56:39 开始。满足原独占窗口，未把竞争测量计入。
- 成本从已备三库和已有 target 起算。/usr/bin/time 仅在单独 RSS 腿使用。制备外墙钟 21.199s，rustc -Vv 0.015s，cargo build --locked -p ace-native --example ace-linux-hello 17.062s，§6 静态 runner cargo rustc 0.102s，cargo build --locked -p ace-a2x-worker --bin a2x-worker 3.206s，spark_b10.py 制备 0.812s（内部 0.756808s），外层差 0.002s。末项内 AV wire 与 AC 生成链接共享 0.154117s，A2R 发射 0.071965s，rustc 0.344625s，其余 0.241293s 含解释器、复制与核验。单独构建的 a2x-worker SHA a2373441…ef6d 与语言联合制备 a1aeaeef…6446 分列，Hello 工具 f3103faf…6259。生成 manifest aa6912a2…69af，复算 main.rs、generated.rs、a2x_runtime.rs 与来源一致。
- 46 B 源 b29d31de…2721，manifest SHA d8cb3e540a5b728b4d3fec04175a351c4800cee0ce6f7c9e3b04fac49bb9e9ff。运行闭包按路径和内容均 5 件 30,969,822 B，ABC 305、owner 5、AV runner 25,513,136、AC 2,528、A2R 5,453,848 B，加制备源清单 6 件 30,969,868 B。三件 readelf 均 EM183 无 INTERP/NEEDED，AC EXEC，AV/A2R 静态 PIE 有调试信息。没有 A2C、GUI、发行包、x86 计量。
- 六次副本反控合计 0.668s。错外部摘要、改 revision 重绑、改 host 重绑、用 A2R 替 AC、不重绑改源、改 AC e_machine=62 后重绑（秒 0.077162/0.102393/0.114866/0.114227/0.116747/0.108953），全部退出 2 且未建输出，原件再验成功。V2 重绑 17/43 实际业务失败见上。
- 原件先三端正控，首样与热样计时 18、另测 RSS 18，逐次核退出 0、14 B Hello, world! 加 LF、stderr 空、AV guest success 和 0，命令总计 0.169s。samples.jsonl SHA 46fa4430782d8def4352774140cf9bbf851d38181b937eb3ffbf51f14abfc2f3。热样次序 ABC/BCA/CAB/ABC/BCA（A=AV、B=AC、C=A2R）。下表为首样再五热，时间单位 ns。

| 后端 | 首输出 | 双流收完及回收 | GNU time %M KiB |
|---|---|---|---|
| AV | 680704,552657,561248,553392,552768,547728 | 961840,815777,815728,808288,802480,791632 | 6 次均 4740 |
| AC | 177360,153312,101920,113488,114672,103472 | 206880,184768,124800,139024,138928,128928 | 6 次均 192 |
| A2R | 405264,231536,181872,204353,205921,227872 | 461280,291824,238192,262849,259457,279792 | 6 次均 772 |

热中位及范围 ns，AV 552768 [547728,561248] / 808288 [791632,815777]，AC 113488 [101920,153312] / 138928 [124800,184768]，A2R 205921 [181872,231536] / 262849 [238192,291824]。只比较本机同源小样，不扩展到 S5c 或 D7。

### 里程碑双端交接 · M3.5 · auto-lang / PLAN-1407 r1 · AC-01～04

本机非图形。来源 bbbcb65a1132f7a4848a62e6ea0ee98018ac2e7b，基线 1f2402e63，依赖 auto-down 48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9。输入和锁见上，实际采用见 T-07 映射。各端重建，不能复用本地二进制。失败保留该端上一已验工具和数据，再实跑旧入口，按源、工具、目标、ABI 和结果逐项复核。

| item / owner | target 与影响 | inputs / checks / rollback | 状态 |
|---|---|---|---|
| V1·V2 / W1 1399 | Windows-native 语言与标准库 | auto-case migration-inventory v2，比较同 revision 的 suite/case/check、工程、绑定、oracle、skip。按原生 AV/A2R 请求核 1078 14↔17、1085 42↔43、多文件缺件，不改预期。恢复作者文件后重跑。无发行包 | 本机见 V1/V2，Windows 未验 |
| V3 / W1 1399 | Windows-native 文件、回环、纯数据包 | build_stdlib_inputs 输出原五例，沿 Windows 适用的本机入口核 1111511、文本、失败保旧、真实 GET 与权限恢复。不可把 Linux shim 和 PyO3 准入移作 Win64 | 本机见 V3，Windows 未验 |
| V2·V3 / W2 1400 | Windows-native 直接 AC、PE/COFF 与动态库 | 核原 Win64 直接 AC 的 1078/1085、错误与完整值、1093 C/Rust 授权、错架构拒绝及合法 DLL 恢复。Linux 示例 opt-in 仅验宿主构建，不能把 ELF 当 PE 或把 AV 结果算给 AC。没有变更默认 Win64 ABI | Windows 未验 |
| V2·V3 / OS-102 V-09 | Aunix-x64-CLI | 按 docs/guides/m35-spark-execution.md §10 原 /3 与 /4 入口重建，显式核来源、锁、manifest 和 suite 摘要。使用默认 x86 示例，核 EM62、实际运行、同版语言与标准库、错摘要/错 ISA、旧件恢复。1398/1403/1405 的 SysV 另验。ARM 本地探针不发布来宾包 | Aunix 未验 |
| V4 / W2 与 OS-102 各自复核 | Windows-native 与 Aunix-x64-CLI 分机 | 只在本机核原 Hello、原始双流、guest 与 1078/1085。新 B10 只扩 Spark 栏，旧 1378 x86 独立保留，跨机错配拒绝。回退至原 1378 同源入口 | 未替签任何 x64 成本 |

未动 GUI、发行选择、工具链默认、D-1405-01、M7。所改 ACE Linux 示例和 Python 探针不参与产品安装。W3a/b 现场与 S5c/D7 另案。

### Work 交接

- [✅ 已完成] T-02 · 逐项重建、V2 和反控见上。交付是按适用范围实测和保留缺口。80 个原始失败与 115 个跳过均未签 PASS。没有修改 ABI、前端或期望。新入口是显式编译集成工具，语料与五个标准库样本均沿用，不加入日常测试。新增反控耗时见 V2/V4。
- [✅ 已完成] T-03 · V3 另核 1391/1404。02:56:40 见 AutoTerm 4170373 等待 10s，空窗后按 1404 §6 as 两观察器并设输出目录。cargo test --locked -p ace-native --test spark_runtime_1404 --test spark_elf_1391 依次 --no-run、-- --list、-- --include-ignored --test-threads=1。制备 52.445s、发现 0.139s、执行 5.947s。22/22，含嵌套重放一次不重计。错机器/库、缺符号、回退、页与系统 I/O、调度和清理均通过。另 cargo build --locked -p ace-av --features test-toolchain --example prepare_1398 后运行 prepare_1398 "$AV_SCALAR_FIXTURES" aarch64-unknown-linux-gnu（11.591+0.440s），同包同 feature 的 --test plan1398_dynamic_scalar 制备 17.963s、发现 0.118s、串行执行 0.350s，7/7，含受检 Auto 源和动态库拒绝/重开，证明已支持标量路径正常。以上均未单独量清理。
- [✅ 已完成] T-05 · a6eff6e1d658bd35cfcc9364c6e2d714fdb91001 仅追加 SD-01 和 D-1407-01/02，代码同 bbbcb65a1。复验 stdlib 12/12（13.466s），controls 6 组（7.224s），pilot 6/6（6.018s），未加 --aarch64 时 C/Rust 制备仍为旧目标，Hello 生成 EM62 不运行（合计 0.162s）。脚本 46/46（0.804s），四个 Rust 示例 rustfmt --check 0.020s，git diff --check 干净。未改依赖中的既存编译警告保留，变更示例无新增警告。
- stage: work · PLAN-1407 r1 · outcome: pass（调查合同，保留外部失败）· plan-1407-dev @ a6eff6e1d，§3 专树与 §9 来源。next: review T-06，冻结代码。T-07 复核采用、固定组、归档及清理。普通案不要求 x64 实机签收。

### 独立复审

- [✅ 已完成] T-06 · stage: review · review_scope: final · PLAN-1407 r1 · outcome: pass · next: merge。独立上下文 s3e_review 核对 AC-01～04、SD-01 与两个开放缺口，reviewed_commit a6eff6e1d658bd35cfcc9364c6e2d714fdb91001，[复审](../../reviews/plan-1407.md) 4dd8322b8eb30e9fc26fe02faffc9ab1e1640882。完整重算 2.435s，成品定向重放含清理 12/12 用 0.712s，脚本 46/46 测试 0.714s 命令 0.819s，格式 0.017s、diff 0.023s、链接 0.025s。未重测成本。
- 工具身份补记。全量联合制备 AV 3e349a70…80f7，1398 后 checkpoint 为 eb00e853…482f，A2R 两轮分别见 V4，复验未替换原始全量。静态 GNU runner 链接提示 getaddrinfo/getpwuid_r 路径可能需要对应 glibc，只签 Hello 无 INTERP/NEEDED。未发现改判、未批准延后或新增未处理警告。AC-05 待冻结并集与合入。

### T-07 · 冻结门与采用

- stage: merge · prepared / landed / canonical_verified。复审后仅同步主线簿记，守卫前后 clean。专树 git rebase master，git range-diff 1f2402e63..4dd8322b8 ac292dd27..46732a318 共 7 个等价提交。实测 bbbcb65a1 → 456cc5734bee223d63aa81113879459838003825，规范和债务 a6eff6e1d → 6b4ef39a1efa616c66a1783fc1b3461d30cfa2d3，复审文件 4dd8322b8 → 46732a31832712680c6a4126edff22fd63639baf。非文档差为零，输入、工具链、锁和同组依赖不变，复用 V1～4 及 1391/1404/1398 同身份结果。master 自 ac292dd27 fast-forward 至 46732a318，核 SD-01 SHA256 868059adbeae67390ebc1d7d79583381a7989b858974687cdf1e7abda221f251，复审 b9b561fa4357563e2d5b5f817f2d8f6d7f47102e677557a484470f72a37a5c37，债务仅新增 8 行，无遗失并行改动。
- 四组固定联合验证在 46732a318 专树，先核全机。03:04:13 首轮准备至第 3 组时上层会话退出 143，原因未定，未生成完整 prepared.json，未算执行。03:05:09 AutoTerm rustc 50646 占用，等待 5s 后新目录重试。cargo t --list 和 cargo t 下述四组 --select-only 0.096/0.079s，选择不算 PASS。相同组名一次 --prepare-only --debug-tools --out "$P/final2-prep" 后 --run-prepared "$P/final2-prep/prepared.json" --out "$P/final2-verify"，命令 58.269/98.143s，驱动 58.113/96.771s，合计墙钟 156.412s。prepared SHA256 692c4d61842c86f2dc17ab5fdb5453a927c8caa20f71ee9f88171e1617e99a68，结果 9dd5cc2e80850dc73eadbe8f51632a8759452940e9166ea5e08a5348337d18b5。
- 逐项核对 0.159s，gate_passed、source_state、4/4 child_validation 均通过，discovery 和 run 各 exit 0。各组调用含发现与清理，未独立拆时。ace-spark-av 4/4 用 49.731974s，ace-spark-a2r 19/19 用 33.482494s，ace-spark-stdlib 13/13 用 9.347950s，ace-spark-platform-io 12/12 用 2.548219s。48 项全部 event ok，条件排除 0，not_run 0，另 A2R 组外 inventory_941 和 plan1116_t01_pilots 各 2 原样未选。既有 spark_1383 的 1365_ct_denial_and_1090_capture 最长 AV 47.841860s 与 A2R 30.563606s，未设新样本或削减原义务。
- 批量台账 f9486f370d8944e70cfc6c3b94907d8dddef64d9 后的 1380/1390 依 1404、1406 §9 归 Windows 主检出原队列。1400 尚未交付，1407 不新增整十号或里程碑触发。未执行 cargo t all 或移动指针。
- archived · [报告](../../reports/plan-1407.md) 与路线图、Design 83 同步。归档提交 8eaecce28，归档时 6/7，清理后 7/7。

- [✅ 已完成] T-07 · cleaned · AC-05。沿用 1391、1404、1406 的 Spark Linux 守卫，本机无 D 盘及 pwsh，未运行 Windows 脚本。先核 Git 注册、分支祖先、脏态、属主、进程 cwd/exe/fd/argv、挂载、scripts/check-junctions.sh 与全深度文件类型。工作树无链接。仓外独立 venv 的 py/lib64 → lib 先核实并只摘链接。三处终检 clean。删除前文件数、字节和耗时如下。

| 绝对根 | 文件 | 字节 | 删除秒 |
|---|---:|---:|---:|
| /home/zpm/.codex/worktrees/lang-1407/auto-lang | 54970 | 24578739441 | 4.7876 |
| /home/zpm/.codex/worktrees/lang-1407/auto-down | 1376 | 27489546 | 0.0260 |
| /home/zpm/autostack/plan-artifacts/plan-1407 | 61568 | 7139866812 | 2.0745 |

专树仅 target 与 scripts/full-regression-driver/target 有忽略缓存。材料区含 old、py、tmp、各轮探针、制备、工具、语言产物、Hello、计量、反控、review、final-prep 与 final2-prep/verify，均随本案删除。未用独立 SDK 或其他盘。分支、组和材料根均不存在，登记 deleted。两条开放债务可从作者键重放，无额外持有。无推送或对外发送。主检出同期其他计划由各自 owner 维护。

## 10. 待澄清事项

无待裁定。2026-12-20 用户确认保留 1378 独占判据。ToDesk_Session 持续约四核时仅交带竞争参考值，正式签收等待空闲窗口，不停止他人进程。实际空窗已取得，见 V4。若新 ABI、外部 provider 能力或成本判据需改变，交用户裁定，先完成不依赖该决定的部分。
