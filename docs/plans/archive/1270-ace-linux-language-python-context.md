---
plan_id: PLAN-1270
status: archived
feature_name: ACE Linux Python 调用、上下文与值桥接验收与修复
author: [Codex]
created_at: 2026-12-07
updated_at: 2026-12-08
plan_revision: 1
current_step: 7
total_steps: 7
depends_on: [PLAN-1268]
supersedes_spec_components: [docs/specs/auto-test-case/feature-organized-corpus.md, docs/specs/auto-test-case/ace-linux-suite.md]
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-ac, auto-a2r]
---

# PLAN-1270 · ACE Linux Python 调用、上下文与值桥接验收与修复

## 0. 变更摘要

2026-12-07 r1。将本批语言内容纳入 Linux 原生验收。沿用 1181、1251 已交付的 Windows 原生交叉构建、SCP、Aunix 实跑和独立预期判定。用户授权建立剩余各批计划，实施按仓库流程启动。

## 1. 目标

验收 Python 调用、上下文与值桥接 的现行 AutoDown 原源及适用后端。按真实失败阶段修复差异，对照 Windows 原入口与 Aunix 原生行为。为本批具名跳过、缺检查和旧 VM 专项交付逐项结论。

## 2. 架构方案

`language.suite.ad` → `auto-case migration-inventory --schema-version 2` → Windows 准备并认证交付包 → SCP → Aunix 运行 → 按原独立预期判断。AV 以 Linux worker 执行，直接 AC 生成原生 ELF，A2R 发出 Rust 后交叉编译。Windows 保持原三个后端的验收入口。每格记录 Case ID、Check ID、后端、平台、源和预期摘要、构建/运行阶段与回执。

本批重点入口为 `scripts/ace_linux_suite.py` 的 `python_oracle` 与 Windows `case-av-language-parity`/`ace-python` 所用脚本桥接入口。

## 3. 技术栈和执行位置

Windows x64 专属检出 `D:/autostack/.wt/lang-1270/auto-lang` 与分支 `plan-1270-dev`。复用现有 Rust musl、Zig、Linux ELF 链接器和 Python 工具。Aunix `visus@192.168.29.131` 只接收验证包和有据的目标依赖。暂存目录为 `D:/autostack/plan-artifacts/plan-1270/` 和 `/home/visus/plan-artifacts/plan-1270/`，按修订、工具档、分包分目录留痕。

## 4. 需求分析与背景调查

依赖 PLAN-1268。入口、分批与交付去向见 [普通语言路线](../design/testing/ace-feature-organized-autodown-corpus.md#7-linux-普通语言后续批次)、[1181 回执](archive/1181-ace-linux-language-basics-controls.md#8-执行步骤)、[1251 回执](archive/1251-ace-linux-language-numbers-text-data.md#8-执行步骤) 和 [Linux 验收规范](../specs/auto-test-case/ace-linux-suite.md)。

2026-12-07 以现有 `auto-case.exe` 对主检出 `4cfb936063` 的语料做只读 v2 投影，suite SHA-256 为 `4c051302434046d5ae08527cf8d90d4fd0f48ae2ba3512206ec9e348f5447fe1`。本批 25 个 Case，31 项启用、22 项具名跳过，另有 0 个只有旧 VM 检查的 Case。启用检查分布为 AV 25、直接 AC 3、A2R 3。保留外部依赖版本和真实调用证据，库无法导入、缺目标支持、预期拒绝及语义失败分别统计。 工作阶段以当前工具和冻结语料重取，差额须逐行解释。

本批 canonical 作者文件

- `crates/auto-lang/test/cases/language/20_script/python-context.case.ad`
- `crates/auto-lang/test/cases/language/20_script/python-mixed.case.ad`

## 5. 详细设计

| 验收包或阶段 | 选择边界 | Case | 启用 / 跳过 | 传输估算 |
| --- | --- | ---: | ---: | --- |
| 脚本调用、异常及上下文协议 | `20_script/python-context.case.ad` | 14 | 16 / 13 | 参考 413 MiB |
| 混合 Auto/Python 值 | `20_script/python-mixed.case.ad` | 11 | 15 / 9 | 参考 421 MiB |

估算以 1251 的约 406 MiB 基础包、每个 A2R ELF 约 6 MiB、每个实际 AC ELF 平均约 1.28 MiB 为参考。密集、需外部运行时或高风险的批次以单包实测修正。独立分包复用 Windows 已构建工具，源和 oracle 身份在各包保持一致。

先冻结 Aunix 目标 CPython 可执行文件、模块搜索路径、provider 协议与工具身份，证明 Auto 调用真实进到脚本解释器。对 22 项既有 AC 跳过逐条定出当前 API 支持责任，已承诺者须补原三端路径。A2PY 的单独验收按其当前计划记录。

失败先重放 Windows 同源原预期，再沿 Aunix 的实际执行或预期诊断入口定位。保留非零退出、信号、原始双流、诊断 stage/code 和原检查要求的生命周期观测。已有跳过保留 issue、reason、owner。确认适用的缺检查应从独立语言契约添加并重冻结。确认适用的跳过只能在原预期和双平台验证成立后转为通过。平台或后端边界须有现行合同与原 owner 的结论。环境阻塞、支持义务未完成及结果未执行时，保持本批相应验收项打开。

保留独立分包出口、交叉构建/SCP/运行分项耗时、各包大小和每格终态，供后续计划直接复用。

### 规范增量

| ID | 目标 | 计划交付记录 |
| --- | --- | --- |
| SD-01 | `docs/specs/auto-test-case/feature-organized-corpus.md` | 把本批实际双平台覆盖、执行边界及剩余义务写入当前规范，引用本计划，不提前登记通过。对应 AC-01、AC-04、AC-07 |
| SD-02 | `docs/specs/auto-test-case/ace-linux-suite.md` | 记录 Linux `x86_64-unknown-linux-gnu` 动态 `av-worker-gnu`、`dlopen` 外来 provider（`providers/*/out/*.so`）、`_gnu_runtime_env` CPython `LD_PRELOAD`/`PYTHONHOME` 桥接及 `foreign`/`error_kind`/`error_span` 判定扩展。对应 AC-02、AC-03、AC-05 |

若实施改变已有 Linux 路由、包规范或兼容行为，复审前为实际行为追加 Spec delta，关联具体代码路径与验收条款。合入时同步普通语言路线中本批的交付状态及链接。

## 6. 测试设计

| ID | Case ID | 原预期与区分点 |
| --- | --- | --- |
| V-01 | `av.parity.1094.context-manager-close` | 成功和异常退出均核对 close 的次数与次序 |
| V-02 | `av.parity.1094.python-error-uncaught` | 从原脚本调用取得未捕获异常的类型和文本 |
| V-03 | `py.mixed.1133.explicit-extraction` | 脚本原值的显式提取及坏类型失败按独立预期判定 |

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

- **分支与冻结提交（`plan-1270-dev`，基面 `811bd82767`）**：
  - 代码实现：`03893f3b886c125c02bcd532d02254d2b0d1b270`（`feat(ace-linux): support Linux gnu dlopen foreign providers and py-bridge (Plan 1270)`）→ `49d83f454168243b736708d79ca49ba2662bd4ee`（`fix(ace-linux): read error_span from language_error.span on caught errors (Plan 1270)`）。
  - 规范增量：`dc09cc0db30c9e6c700d5e240036db8222f11723`（`docs(ace-linux): deposit PLAN-1270 spec deltas for Python context/mixed and Linux gnu providers (Plan 1270)`）。
- **T-01 语料对账与基线（`t01/ledger.json`）**：
  - `language.suite.ad` SHA-256 `4c051302434046d5ae08527cf8d90d4fd0f48ae2ba3512206ec9e348f5447fe1`；本批 25 个 Case（`python-context.case.ad` 14、`python-mixed.case.ad` 11），三端 **31 启用 / 22 跳过 / 0 仅旧 VM**（`av`: 25、`ac-direct`: 3 + 22 跳过、`a2r`: 3；另有 25 项 `a2py` 归属独立 A2PY 计划）。
  - 22 项 `ac-direct` 跳过全部维持 `AC-SCOPE-PYTHON`（owner `PLAN-1164`）。
- **Aunix 运行时与独立预言机**：
  - Nix store：`PY_ENV=/nix/store/qkjn8a7px0sblbv1x3p7i1gf9q757p6q-python3-3.13.15-env`，`NIX_PATH=nixpkgs=/nix/store/vygrvdb4kblx4vhvhp7j3jvzskx4pnzk-source`，CPython `3.13.15` + `numpy` `2.4.4`（无系统级修改）。
  - 独立 Python 预言机探测（`V-01..V-03` + `np.array` `len` 分派）：`ORACLE_PROBES_OK`。
  - T-02 种子包 `t02/bundle-seeds`（`V-01..V-03`）：`3 PASS / 0 FAIL / 3 SKIP`（`0.823s`，`work_leftovers: []`）。
- **Aunix T-04 冻结实跑（代码提交 `49d83f4541`）**：
  - `t04/bundle-py-context`（`555.74 MiB`，准备 `97.42s`，`tar | ssh` `35.59s`，清单 `409675e96eb3583c7fcd247970a00ab19f3cd103055838303e2762ef767032e2`）：**16 PASS / 0 FAIL / 13 SKIP**（`2.738s`，`work_leftovers: []`）。
  - `t04/bundle-py-mixed-frozen`（`555.84 MiB` / `582,844,297 B`，准备 `59.67s`，`tar | ssh` `35.46s`，清单 `1ff65ac663316d6142d40429adb737bd26b77e2572c4f798830b614c5f8494b3`）：**15 PASS / 0 FAIL / 9 SKIP**（`2.135s`，`work_leftovers: []`）。
  - 并集对账（`t04/reconcile.json`）：**25 Case / 53 三端格：31 PASS / 0 FAIL / 22 SKIP**（`av` 25/0/0、`ac-direct` 3/0/22、`a2r` 3/0/0；`missing: []`、`extra: []`、`duplicates: []`、`exact_match: true`）。
  - 冻结公共阶段与负控：`--stage hello` 4/4 `0.310s`、`--stage repl` 2/2 `0.585s`、`--stage tests` 11+2 `4.170s` 全部 `exit 0`；Neg 1 坏清单哈希 `exit 2`（`PREPARATION_REQUIRED`）；Neg 2 真实选中行 `py.mixed.1133.explicit-extraction` 预言机变异 `exit 1`（`FAIL`，`stdout mismatch`）。
- **Windows T-04 冻结固定组（代码提交 `49d83f4541`）**：
  - `cargo t ace-python case-ac-language-parity case-a2r-language-parity infra-fixed`：全部 PASS（`ace-python` `4.05s`、`case-ac-language-parity` `87.40s`、`case-a2r-language-parity` `62.62s`、`infra-fixed` `12.10s`）。
  - `cargo t case-av-language-parity`：本批 **25/25 PASS**（整组 `2697` 项：`PASS=624, SKIP=348, NOT_RUN=1724, ERROR=1`，唯一 `ERROR` 为既有范围外 `PLAN-1271` 用例 `py.float-args.1129.torch-lr-computed`）。
  - `cargo test -p auto-bindgen --all-targets`：`18/18 PASS`；`cargo test -p auto-lang-core --lib test_cases::inventory`：`7/7 PASS`；`python -B -m unittest scripts/tests/test_fixed_groups.py -k linux_language`：`7/7 PASS`。
- **对下一批（PLAN-1271）输入交接**：Linux `av-worker-gnu`、`libpy_bridge.so` 与 `_gnu_runtime_env` 已就绪；PLAN-1271 可直接基于 Nix store `python313.withPackages (ps: [ps.numpy ps.torch])` 与同一准备/运行链推进。

## 9. 复审记录

2026-12-07 · stage `new` · PLAN-1270 r1 · outcome `pass` · next `work`。已核对作者范围和分包，工作入口等待列明的依赖与仓库开工流程。
2026-12-08 · stage `review` · PLAN-1270 T-06 · outcome `pass` · next `merge`。绑定冻结提交 `49d83f454168243b736708d79ca49ba2662bd4ee`（代码）与 `dc09cc0db30c9e6c700d5e240036db8222f11723`（规范增量 SD-01/SD-02）；共 9 文件 `+389/-43`，无临时绕过或残留调试输出，与 `master` 零冲突；Aunix 25 Case / 53 三端格 `31 PASS / 0 FAIL / 22 SKIP` 与 `t01/ledger.json` 1:1 精确对账，Windows 冻结固定组全核通过。
2026-12-08 · stage `merge` · PLAN-1270 T-07 · outcome `pass` · terminal `archived`。`plan-1270-dev` 合入 `master`（`73b5723d86d1fc8872a7f627a3b7e1ce9fbb3f8c`），主线回读 SD-01/SD-02 一致，路线文档已更新；已执行 delete-at-merge 清空 Windows（`23,244` 文件 / `4,207,621,716 B`）与 Aunix（`310` 文件 / `2,323,463,682 B`）暂存材料，剩余 `0 B`，`D:/autostack/.wt/lang-1270` 经 `wt-guard.ps1` `clean` 后移除。

## 10. 待澄清事项

T-01 负责当前语料增量、既有跳过和缺失后端的适用性核对。T-02 负责本批代表行的真实路径、工具及 fixture 取证。如发现需要变更已有语言语义或平台支持合同，由相应 owner 确认前置条件后继续。
