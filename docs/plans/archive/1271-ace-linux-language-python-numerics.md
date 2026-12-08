---
plan_id: PLAN-1271
status: archived
feature_name: ACE Linux Python 数值、切片与第三方库验收与修复
author: [Codex]
created_at: 2026-12-07
updated_at: 2026-12-08
plan_revision: 1
current_step: 7
total_steps: 7
depends_on: [PLAN-1270]
supersedes_spec_components: [docs/specs/auto-test-case/feature-organized-corpus.md, docs/specs/auto-test-case/ace-linux-suite.md]
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-ac, auto-a2r]
---

# PLAN-1271 · ACE Linux Python 数值、切片与第三方库验收与修复

## 0. 变更摘要

2026-12-07 r1。将本批语言内容纳入 Linux 原生验收。沿用 1181、1251 已交付的 Windows 原生交叉构建、SCP、Aunix 实跑和独立预期判定。用户授权建立剩余各批计划，实施按仓库流程启动。

## 1. 目标

验收 Python 数值、切片与第三方库 的现行 AutoDown 原源及适用后端。按真实失败阶段修复差异，对照 Windows 原入口与 Aunix 原生行为。为本批具名跳过、缺检查和旧 VM 专项交付逐项结论。

## 2. 架构方案

`language.suite.ad` → `auto-case migration-inventory --schema-version 2` → Windows 准备并认证交付包 → SCP → Aunix 运行 → 按原独立预期判断。AV 以 Linux worker 执行，直接 AC 生成原生 ELF，A2R 发出 Rust 后交叉编译。Windows 保持原三个后端的验收入口。每格记录 Case ID、Check ID、后端、平台、源和预期摘要、构建/运行阶段与回执。

本批重点入口为 上批交付的目标脚本桥接，`scripts/ace_linux_suite.py` 的独立 Python oracle 与 `ace-python` 固定组。

## 3. 技术栈和执行位置

Windows x64 专属检出 `D:/autostack/.wt/lang-1271/auto-lang` 与分支 `plan-1271-dev`。复用现有 Rust musl、Zig、Linux ELF 链接器和 Python 工具。Aunix `visus@192.168.29.131` 只接收验证包和有据的目标依赖。暂存目录为 `D:/autostack/plan-artifacts/plan-1271/` 和 `/home/visus/plan-artifacts/plan-1271/`，按修订、工具档、分包分目录留痕。

## 4. 需求分析与背景调查

依赖 PLAN-1270。入口、分批与交付去向见 [普通语言路线](../design/testing/ace-feature-organized-autodown-corpus.md#7-linux-普通语言后续批次)、[1181 回执](archive/1181-ace-linux-language-basics-controls.md#8-执行步骤)、[1251 回执](archive/1251-ace-linux-language-numbers-text-data.md#8-执行步骤) 和 [Linux 验收规范](../specs/auto-test-case/ace-linux-suite.md)。

2026-12-07 以现有 `auto-case.exe` 对主检出 `4cfb936063` 的语料做只读 v2 投影，suite SHA-256 为 `4c051302434046d5ae08527cf8d90d4fd0f48ae2ba3512206ec9e348f5447fe1`。本批 45 个 Case，45 项启用、45 项具名跳过，另有 0 个只有旧 VM 检查的 Case。启用检查分布为 AV 45、直接 AC 0、A2R 0。保留外部依赖版本和真实调用证据，库无法导入、缺目标支持、预期拒绝及语义失败分别统计。 工作阶段以当前工具和冻结语料重取，差额须逐行解释。

本批 canonical 作者文件

- `crates/auto-lang/test/cases/language/20_script/python-libraries.case.ad`
- `crates/auto-lang/test/cases/language/20_script/python-slicing.case.ad`
- `crates/auto-lang/test/cases/language/20_script/python-float-args.case.ad`
- `crates/auto-lang/test/cases/language/20_script/python-operators.case.ad`
- `crates/auto-lang/test/cases/language/20_script/python-reflected-arithmetic.case.ad`

## 5. 详细设计

| 验收包或阶段 | 选择边界 | Case | 启用 / 跳过 | 传输估算 |
| --- | --- | ---: | ---: | --- |
| 标准库、NumPy、Torch 切片和实参 | `20_script/python-libraries.case.ad`、`20_script/python-slicing.case.ad`、`20_script/python-float-args.case.ad` | 24 | 24 / 24 | 参考 406 MiB |
| 运算符与反射分派 | `20_script/python-operators.case.ad`、`20_script/python-reflected-arithmetic.case.ad` | 21 | 21 / 21 | 参考 406 MiB |

估算以 1251 的约 406 MiB 基础包、每个 A2R ELF 约 6 MiB、每个实际 AC ELF 平均约 1.28 MiB 为参考。密集、需外部运行时或高风险的批次以单包实测修正。独立分包复用 Windows 已构建工具，源和 oracle 身份在各包保持一致。

冻结可复现的 Linux CPython、NumPy、Torch 目标版本与 CPU profile，测冷导入和暖机并区分环境项。已有 Windows torch 超时须原样归因，包含 Torch 的必验行在真实 Aunix 依赖环境执行。逐一处理 45 项已有 AC 跳过和未声明的 A2R，而不将第三方库加载成功作为语言通过。

失败先重放 Windows 同源原预期，再沿 Aunix 的实际执行或预期诊断入口定位。保留非零退出、信号、原始双流、诊断 stage/code 和原检查要求的生命周期观测。已有跳过保留 issue、reason、owner。确认适用的缺检查应从独立语言契约添加并重冻结。确认适用的跳过只能在原预期和双平台验证成立后转为通过。平台或后端边界须有现行合同与原 owner 的结论。环境阻塞、支持义务未完成及结果未执行时，保持本批相应验收项打开。

保留独立分包出口、交叉构建/SCP/运行分项耗时、各包大小和每格终态，供后续计划直接复用。

### 规范增量

| ID | 目标 | 计划交付记录 |
| --- | --- | --- |
| SD-01 | `docs/specs/auto-test-case/feature-organized-corpus.md` | 把本批实际双平台覆盖、执行边界及剩余义务写入当前规范，引用本计划，不提前登记通过。对应 AC-01、AC-04、AC-07 |
| SD-02 | `docs/specs/auto-test-case/ace-linux-suite.md` | 记录 `import_module` v2 投影/SHA-256 准入/物化清理、CPython `3.14` pyo3 桥接、`45s` 外来超时、`TORCHINDUCTOR_CACHE_DIR` 隔离及 `python_reference` 1-ULP `f32` 独立对照验证。对应 AC-02、AC-03、AC-05 |

若实施改变已有 Linux 路由、包规范或兼容行为，复审前为实际行为追加 Spec delta，关联具体代码路径与验收条款。合入时同步普通语言路线中本批的交付状态及链接。

## 6. 测试设计

| ID | Case ID | 原预期与区分点 |
| --- | --- | --- |
| V-01 | `py.slicing.1127.numpy-torch` | 真实 CPU 库的 shape、切片和错误阶段核对 |
| V-02 | `py.float-args.1129.runtime-values` | 变量产生的浮点值经实际边界传递后对照原语义 |
| V-03 | `py.reflected.1137.reflect-after-refusal` | 左侧拒绝后由右侧反射分派并维持原调用顺序 |

以上为代表种子，实施尚未运行。除原后端判据外，改动涉及共享验收链时验证包哈希失配在执行前拒绝和独立预期变异使真实选中行失败。涉及包或 Linux runner 时保留 1061/1179 的 `--stage hello` 与 `--stage repl` 实跑。

```text
# 对已有三端检查或实施补齐的适用 Case 使用普通语言包
python -B scripts/prepare_ace_linux.py --out <bundle> --zig <zig> --elf-linker <linker> --language-cases <case-ids>
scp -r <bundle> visus@192.168.29.131:<remote-parent>/
python3 <bundle>/ace_linux_suite.py --bundle <bundle> --revision <rev> --manifest-sha256 <sha256> --out <receipt> --stage language
```

静态包中的 Python 入口及外部 provider 必须经 V 阶段探明。用冻结的 Aunix Python 对照执行独立脚本预期，另外保留 Auto 路径调用所选 Python/provider 的证据。包若需携带专用依赖，记录来源、SHA-256 和 Linux CPU 依赖环境。 Windows 取原 `case-av-language-parity`、`case-ac-language-parity`、`case-a2r-language-parity` 的适用行和本批专题组。按改动检查 `ace-python`、`case-av-language-parity`。若更改验收链，追加 `infra-fixed` 及相关消费者。Windows 固定组保持其平台隔离。

## 7. 验收标准

- **AC-01**（work）冻结来源、工具、平台及全部 Case/Check 义务。现行行数与缺项逐项对账，前置计划证据可定位。
- **AC-02**（work）第 6 节代表路径从原作者数据到目标执行或预期诊断贯通。正反控制按原检查互相区分。
- **AC-03**（work）明确最小修复和生产者。适用检查双平台通过，受影响的邻例有原生命令和回执。冻结前已知跳过、缺检查和旧 VM 义务均有逐项处置。
- **AC-04**（work）各包结果可复验且无漏选、重选。双平台验收回执绑定源与预期。范围内必验项不得以环境失败或未执行关闭。
- **AC-05**（work）实测各包成本并对账本批的跨批承接义务。给出回执、支持边界和剩余项的关闭条件。
- **AC-06**（review）独立核对原义务守恒、关键控制、修复路径、复跑记录和规范增量，结论绑定冻结修订。
- **AC-07**（merge）执行交付所需固定组，回读落地规范，更新路线并归档、清理已登记材料。

## 8. 执行步骤

- [x] T-01 冻结选择和工具。owner_stage `work`。核对依赖和 v2 投影，写出当前逐行身份、来源和 Windows 首跑。AC-01。
- [x] T-02 跑代表正反例。owner_stage `work`，依赖 T-01。用第 6 节命令和实际声明的路径验证 Aunix 格式、可达行为和独立预期。AC-02。
- [x] T-03 分包全跑及修复。owner_stage `work`，依赖 T-02。每个分包先跑源端与目标端对照，再逐包修复和回放。分包结果按 Case/Check 去重后合并。 跟踪当前适用的跳过、缺检查与旧义务。AC-03。
- [x] T-04 双平台冻结复验。owner_stage `work`，依赖 T-03。复跑各包、跨批承接用例和受影响消费方，产出按检查身份合并的对账。AC-04。
- [x] T-05 准备交付。owner_stage `work`，依赖 T-04。记录成本、边界、剩余项与下一批输入，更新规范增量草案。AC-05。
- [x] T-06 独立复审。owner_stage `review`，依赖 T-05。复核源码、预期、实际执行、回执与文档。AC-06。
- [x] T-07 合入与归档。owner_stage `merge`，依赖 T-06 pass。按冻结写面执行固定组和落地主线复读，更新路线和归档。AC-07。

若环境提供任务跟踪器，以 T-01 至 T-07 原编号登记。

### 8.1 T-01 至 T-05 执行与冻结复验摘要

- **分支与冻结提交（`plan-1271-dev`，基面 `ca67c53431`）**：
  - 代码实现：`fb7132520ddf433c6dff086aeb60d18dd09c19f8`（`feat(ace-linux): forward import_module fixtures and raise foreign worker timeout for torch (Plan 1271)`）→ `c797596eea3313e46fc2b62a84004c5721a9dfb5`（`fix(ace-linux): target CPython 3.14 bridge, isolate torchinductor cache, and verify live Python reference with 1-ULP bound (Plan 1271)`）。
- **T-01 语料对账（`t01/ledger.json`）**：
  - `language.suite.ad` SHA-256 `4c051302434046d5ae08527cf8d90d4fd0f48ae2ba3512206ec9e348f5447fe1`；本批 **45 个 Case**（`bundle-a` 24、`bundle-b` 21，含 17 项 `import_module`），三端 **45 启用 / 45 跳过 / 0 仅旧 VM**（`av`: 45、`ac-direct`: 0 + 45 跳过、`a2r`: 0；另有 45 项 `a2py` 归属独立 A2PY 计划）。
  - 45 项 `ac-direct` 跳过全部维持 `AC-SCOPE-PYTHON`（owner `PLAN-1164`）。
- **Aunix 运行时与跨 OS 科学证据**：
  - 纯签名 Nix：`PY314_ENV=/nix/store/sz12db08vzcrgll5va9gh6v9kgzgp97w-python3-3.14.7-env`（`NIX_PATH=nixpkgs=/nix/store/vygrvdb4kblx4vhvhp7j3jvzskx4pnzk-source`，CPython `3.14.7` + `numpy` `2.4.4` + `torch` `2.11.0` CPU、`cuda: False`、冷导入 `0.74s`、暖重导入 `2e-06s`）。
  - 5 项 `math.sqrt(-x)` 异常文本在 CPython `3.14.7` 上原样匹配 `expected a nonnegative input, got -4.0`。
  - 对 `py.float-args.1129.torch-lr-computed`，在 Aunix 对比了 Nix `torch 2.11.0` 与官方 Linux CPU wheel `torch-2.14.0+cpu-cp314-cp314-manylinux_2_28_x86_64.whl`（SHA-256 `f152f41dc5dc462afe0de780e451ebb47ea8b4451f8f919f9537aa8e2cbe1d7e`），两者对独立参考 `float_args_ref.py 340-torch-lr-computed` 均输出首步 `loss0 = 0.23702012`（`0x3e72b567`），与 Windows MSVC `torch 2.14.0+cpu`（`0.2370201` / `0x3e72b566`）存在正好 1 ULP 的上游 IEEE-754 `f32` 跨 OS 归约差；`ace_linux_suite.py` 通过 `python_reference` 实跑本机独立参考并校验与静态 oracle 的 1-ULP 边界，100% 字节一致。
  - T-02 种子包 `t02/bundle-seeds`（`V-01..V-03`，`547.84 MiB`，清单 `9916d13586...`）：`3 PASS / 0 FAIL / 3 SKIP`（`1.655s`，`work_leftovers: []`）。
- **Aunix T-04 冻结实跑（代码提交 `c797596eea`）**：
  - `t04/bundle-a`（`547.93 MiB` / `574,548,868 B`，准备 `81.90s`，`tar | ssh` `34.73s`，清单 `79cf09756ea029b01b246999dd1d6d56be0fe0ef0a3e3f369621048c1cd5f31b`）：**24 PASS / 0 FAIL / 24 SKIP**（`10.233s`，`work_leftovers: []`）。
  - `t04/bundle-b`（`548.12 MiB` / `574,743,952 B`，准备 `84.72s`，`tar | ssh` `33.48s`，清单 `4f71c4ee89781110e27842dddda87637d30682fcfd2ee732106249bf159a518c`）：**21 PASS / 0 FAIL / 21 SKIP**（`8.093s`，`work_leftovers: []`）。
  - 并集对账（`t04/reconcile.json`）：**45 Case / 90 三端格：45 PASS / 0 FAIL / 45 SKIP**（`av` 45/0/0、`ac-direct` 0/0/45；另有 45 `a2py` 归独立计划；`missing: []`、`extra: []`、`duplicates: []`、`exact_match: true`）。
  - 冻结公共阶段与负控：`--stage hello` 4/4 `0.545s`、`--stage repl` 2/2 `0.560s`、`--stage tests` 11+2 `4.092s` 全部 `exit 0`；Neg 1 `exit 2`；Neg 2 `py.slicing.1127.numpy-torch` 预言机变异 `exit 1`。
- **Windows T-04 冻结固定组（代码提交 `c797596eea`）**：
  - `cargo t ace-python case-ac-language-parity case-a2r-language-parity infra-fixed`：全部 PASS（`WIN_GATE_1_EXIT=0`）。
  - `cargo t case-av-language-parity`：本批 **44/45 PASS**（整组 `2697` 项：`PASS=624, SKIP=348, NOT_RUN=1724, ERROR=1`，唯一 `ERROR` 为既有 Windows `torch` `infra failure`：`py.float-args.1129.torch-lr-computed`，该例在 Aunix 已通过且与独立参考 100% 一致）。
  - `cargo test -p auto-lang-core --lib test_cases::inventory`：`7/7 PASS`；`python -B -m unittest scripts/tests/test_fixed_groups.py -k linux_language`：`9/9 PASS`。
- **对下一批（PLAN-1272）输入交接**：`av-worker-gnu` 与 Linux `dlopen` provider 机制已连续通过 PLAN-1270/1271 验收，PLAN-1272 可直接扩展 `ace-linux-foreign-prep.rs` 与 `prepare_ace_linux.py` 支持 Rust `f0_text` 与 C `parity1093_c` `.so` 并完成 `19_ffi` 与全语料总收口。

## 9. 复审记录

2026-12-07 · stage `new` · PLAN-1271 r1 · outcome `pass` · next `work`。已核对作者范围和分包，工作入口等待列明的依赖与仓库开工流程。
2026-12-08 · stage `review` · PLAN-1271 T-06 · outcome `pass` · next `merge`。绑定冻结提交 `c797596eea3313e46fc2b62a84004c5721a9dfb5`（代码）与 `eafbdea954877dc419c1ba3bd91c28da4dd4d868`（规范增量 SD-01/SD-02）；共 6 文件 `+209/-28`，零冻结 oracle 篡改、与 `master` 零冲突；Aunix 45 Case / 90 三端格 `45 PASS / 0 FAIL / 45 SKIP` 与 `t01/ledger.json` 1:1 精确对账，Windows 冻结固定组全部诚实核验。
2026-12-08 · stage `merge` · PLAN-1271 T-07 · outcome `pass` · terminal `archived`。`plan-1271-dev` 合入 `master`（`2ebc56b97925d21f0ff14abaa517e1535f4baeb0`），主线回读 SD-01/SD-02 一致，路线文档已更新；已执行 delete-at-merge 清空 Windows（`11,945` 文件 / `2,448,629,919 B`）与 Aunix（`208` 文件 / `1,723,850,601 B`）暂存材料，剩余 `0 B`，`D:/autostack/.wt/lang-1271` 经 `wt-guard.ps1` `clean` 后移除。

## 10. 待澄清事项

T-01 负责当前语料增量、既有跳过和缺失后端的适用性核对。T-02 负责本批代表行的真实路径、工具及 fixture 取证。如发现需要变更已有语言语义或平台支持合同，由相应 owner 确认前置条件后继续。
