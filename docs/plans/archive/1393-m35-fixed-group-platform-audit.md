---
plan_id: PLAN-1393
status: archived
feature_name: M3.5 D1 · 固定测试组平台依赖与可迁移清单
author: [Codex]
created_at: 2026-12-19
updated_at: 2026-12-19
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: ["M3.5-D1"]
affects: [auto-test-case]
current_step: 7
total_steps: 7
---

# [PLAN-1393] M3.5 D1 · 固定测试组平台依赖与可迁移清单

## 0. 变更摘要

**主开发机　DGX Spark · Linux ARM64。** 可立即开始，与 1392 并行。只在 Windows 核该机适用的组及条件。先给 1394、1395、1396 交试点清单，再补齐所有固定组。

## 1. 目标

对语言仓固定组建立可重建的静态分母，分清可直接实跑、混合平台、仅 Windows、仅专用 Linux 和缺证。验证每一条推荐入口有对应证据。无需在 Spark 盲跑全量。

## 2. 架构方案

读取现有固定组配置，复用现有选择器并附人工核查依据。独立审计脚本输出可比较的结果。生产调度仍以原 TOML 与驱动为准。脚本只读，不调用测试或构建。

## 3. 技术栈

Python 3.11+ 标准库、tomllib、unittest、nextest 固定组、Case 原入口，Git 版本和 SHA-256。

## 4. 需求分析与背景调查

依据 [D 路线](../../design/strategy/v06-m35-delivery-roadmap.md#d1)、[主机判定](../../design/83-spark-native-linux-and-arm64.md#spark-first)、[执行指南](../../guides/m35-spark-execution.md#d-work)及[规范总览](../../specs/overview.md)。规划基面为 auto-lang `8a3944214c`，开工先核主检出最新计划、实际采用提交及依赖，不能把规划时版本当执行结果。

[固定组所有权](../../specs/auto-test-case/fixed-regression-baseline-and-ownership.md)、[1381](../../reports/plan-1381.md)、[1380](../../reports/plan-1380.md)交付当前入口与初步计量。规划时 `scripts/test-groups.toml` 有 173 个 group（nextest 80、case 82、python 11），另有 sets.ace 和默认 daily。开工按采用提交重算，不能把 173 写成永久常量。`--list` 还显示集合别名。`all`、`ace` 和测试默认范围互不等同。

重点核 `scripts/fixed-tests.py` 的 configuration、select、invocations、case_inventory、run_case、prepare_plan、execute_plan，`scripts/test-governance/prepare_tools.py`、nextest 配置和实际 Cargo 测试源码。混合组里即使一个用例通过，也可能有 Windows 条件排除了其余用例。

用户批准 D 路线和本批立项。分派执行后只写 auto-lang 的本案文件。主检出维护计划，其他仓只读。

## 5. 详细设计

### 5.1 分母与分类

拟增 `scripts/m35_group_audit.py` 与 `scripts/tests/test_m35_group_audit.py`，先查有无等价实现。以 TOML 原生 name 为主键，集合与默认入口单列，逐组保留 runner、domain、workspace、包或文件、表达式、工具、超时、all 属性和 ignore 条件。静态读取优先复用 configuration/select，若导入带副作用则以静态解析加原驱动对照。禁止调用构建、自动发现或改写原组。产物附配置和脚本版本、来源行、相对路径、主办仓与下游负责人。

每组分别记录 host、target、执行机、条件与证据等级。区分“候选可跑”“同版已实跑”“混合需分端”“专属平台”“未知”。静态候选与实测分开。每个明确受限项给源码位置和原因。核 cfg、运行时 if、真实工具、MSVC/PE、动态库、图形、服务、目标 triple、宿主路径及条件提前返回。未知输出缺口及下一步，禁止靠名字自动判绿。平台限定测试保留原范围，不能统一忽略。

### 5.2 优先交付三份切片

1. D2 核 ace-syntax、ace-semantics、ace-lowering、ace-source、ace-av 与四个 ace-spark-* 的工具差异，标出 AV/A2R 原生子集和未覆盖的通用消费者。
2. D3 核 ace-aac、ace-aac-host、ace-aac-bridge、ace-aac-syntax、ace-aac-incremental、ace-aac-gen1、case-aac-gen1-language-parity。区分编译可用、用例实际出现和需 Windows 预制件。
3. D6 只推荐有准确 Windows 调用身份与真实原生验证的最小集合。用 ace-syntax 首发，区分原始组与 aggregate alias。D6 自行审定允许项，报告不能直接变成运行许可。

### 5.3 验证与维护

输出按 name 排序，稳定字段与机器、时间、绝对路径等观察值分列。审计目录不进入 Git。表的复建命令和未迁类别可沉淀到既有规范。比较两个版本时明确新增、删除、改工具和改平台的组，旧证据只在来源与输入不变时沿用。试点真实执行至少覆盖一项通用正控和一项 Spark 专属正控，再以真实 Windows 专属源码核排除。Case、Python、nextest 各检查一条真实调用定义。找不到适用实跑环境则保留未知及责任方，不运行有副作用的自动发现。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/fixed-regression-baseline-and-ownership.md` | 补固定组平台审计入口、分类证据和失效条件 | 防止静态推断替代测试 | AC-01～03 |

设计与排期单列维护。实测后由本案负责人回填 [D 线](../../design/strategy/v06-m35-delivery-roadmap.md#d1) 的状态、采用入口、版本和限制。正式采用或归档时再改链接，不能代签上游或其他平台。

## 6. 测试设计

**全部待执行。** 下表的预期来自既有合同或独立样本。拟增脚本在实现前不可用。留存首次失败、修复及重放，不以选中、零发现、未执行或条件排除代替通过。

| ID | 输入或操作 | 可核预期与反控 | 验收 |
|---|---|---|---|
| V-01 | 配置与集合 | 每个 TOML group 唯一出现，默认、ace 和 all 展开对照原选择器，别名不占分母 | AC-01 |
| V-02 | 混合与未知 | cfg Windows 片段和手动条件保留，删掉工具来源的副本变成待核，不自动推荐 | AC-02 |
| V-03 | 错误与确定性 | 重复组、非法 runner、越界 workspace 和丢一组逐项拒绝；同版两次稳定字段相同 | AC-01 |
| V-04 | 实跑与假绿 | 通用和 Spark 原生均有真实终态。给仅 --select-only、空例、错版本回执均不能升级为已验 | AC-02 |
| V-05 | 三份切片 | D2/D3/D6 拿到可复建版本及具体限制，旧 Windows 和 Spark 结果分别标注 | AC-03 |
| V-06 | 变化对照 | 在副本新增、删除组和修改工具依赖，差异可定位，变更项撤销原推荐 | AC-03 |

### 执行与复核

在 Spark 原生 Bash 的本案专树执行，建议组内 `.wt/lang-1393/auto-lang`。按[指南 §1](../../guides/m35-spark-execution.md)登记材料根，设置 `PLAN_NO=1393`、`M35_SCOPE` 和新 `RUN_ID`，初始化 `$P` 及 `run_m35`。Windows 对照在该机同一候选的干净验证树执行，材料归本计划对应仓，不能在 Windows 运行 Linux 或 WSL 用例。

下列为拟定审计 CLI，D1 实现后执行。`--out` 为本案新文件，禁止覆盖。始终在专树根用原选择器交叉核对。

```bash
python3 -B scripts/fixed-tests.py --list > "$P/groups.txt"
python3 -B scripts/fixed-tests.py ace-syntax ace-spark-av --select-only > "$P/select.json"
python3 -B scripts/fixed-tests.py case-aac-gen1-language-parity --select-only > "$P/gen1.json"
python3 -B scripts/m35_group_audit.py --out "$P/inventory.json"
python3 -B -m unittest discover -s scripts/tests -p 'test_m35_group_audit.py' -v
cargo t ace-syntax ace-spark-av --out "$P/probes"
```

Case 选择结果用 stdout，不对该选择传 --out。若原工具不能合并运行，保留首败后分组用新目录。核 `select` 在 Windows 对 daily-core 的追加与 Spark 的差异。Windows 复核 D0 的同版 ace-syntax 证据。审计专测中用替身证明静态模式不会启动 Cargo，禁止抹掉原组告警与截止。若实际改动原驱动或其配置，再核 `cargo t infra-fixed` 和被改组。

记录实际命令、完整提交、源码和配置摘要、宿主与目标、实跑键、发现与执行数、首次红、跳过、用时、清理和退出。重负载、批量测试及真实桌面互斥，优先复用同身份已验结果。固定组如有内部 check 或条件过滤，逐层核对。禁止为节省时间降低原样本、需求或预期。

## 7. 验收标准

| ID | 责任 | 通过条件 |
|---|---|---|
| AC-01 | work | V-01、03 分母无漏、无重，可重建。 |
| AC-02 | work | V-02、04 静态与实跑身份分明，有能检出误判的反例。 |
| AC-03 | work | V-05、06 三份切片可消费，新增/失效项可追。 |
| AC-04 | review | 独立复算三类 runner 各一组并核一个条件空集和错误证据。 |
| AC-05 | merge | 冻结审计工具和测试，在原单一分组来源下交规范与回退说明。 |

## 8. 执行步骤

预定 `plan-1393-dev`，一案一实施树，复用已有获准树。禁止目录链接。另一端只验冻结候选。任务系统如有沿用以下 ID，逐项记录执行人、采用提交和证据。实施、独立复审、合入依次交接。

- [x] T-01 · work · 核 Git、清单及 selection，作为独立预期先列三份切片（V-01，AC-01）。
- [x] T-02 · work · 接 T-01。实现静态清点及配置错误专测，不改入口（V-01、03，AC-01）。
- [x] T-03 · work · 接 T-02。逐组标平台依据、工具与混合面，先交 D2/D3/D6 具名切片（V-02、05，AC-02、03）。
- [x] T-04 · work · 接 T-03。在专树实跑两组，接 Windows 回执，补空集和假绿控制（V-04，AC-02）。注：Spark 无 Windows 通道，已按指南 §8 保留同版 Windows `ace-syntax` 回执为待签状态，绝不伪造。
- [x] T-05 · work · 接 T-04。全表对账，做版本增删与失效对照，交更新步骤（V-05、06，AC-03）。
- [x] T-06 · review · 接 T-01～05。独立按 AC-01～04 对实际差异、原始输出和反控复审，检查漏项、跨机身份、格式、告警与规范影响。缺项退回对应任务，§9 记录 reviewer 和冻结提交。
- [x] T-07 · merge · 接 T-06。按 AC-05 核最终并集、回退与采用入口，沉淀已核规范，修归档链接。对账各机材料、仅保留具名未决项，按仓守卫清理工作树与分支。

## 9. 复审记录

2026-12-19 · stage: new · PLAN-1393 r1 · outcome: pass · next: work（T-01）。依据用户批准的 Spark First 分工及本案 §4～8 立项。仅完成静态规划核查。产品实测、跨机交接和独立复审均待执行。

2026-12-19 · stage: work, review & merge (T-01～T-07 **PASS**, archived) · host: DGX Spark (`Linux 6.11.0-1014-nvidia aarch64`, `rustc 1.100.1 (20ddd0171 2026-11-25)`, `host: aarch64-unknown-linux-gnu`, `cargo-nextest 0.9.154`, `Python 3.12.3`, pagesize `4096`, `glibc 2.39`) · adopted base: `eefe3abf1` (rebased cleanly onto `109d7d452` after concurrent `PLAN-1392` amend) · feature commit: `2239887d5` (`plan-1393-dev`) · merged commit: `f4dd1600c2149e33fbc3711d17afa46f53209dff` (`--no-ff` on `master`) · scope: `/home/zpm/github/plan-artifacts/plan-1393/auto-lang/1393-r01/` (cleaned on merge):

- **交付文件与内容指纹（未改动 `scripts/test-groups.toml`、`scripts/fixed-tests.py` 或任何既有生产入口）**：
  - `scripts/m35_group_audit.py`（2239 行，`sha256=8fdc56bcf91a824dedc21ff049e472d21f7003df6c40315ad6f8558e468f12b3`）：只读审计 / `--diff` / `--receipt` 校验 CLI，支持 `m35-group-audit/1`、`m35-group-audit-diff/1`、`fixed-test-run/1`、`m35-audit-receipt/1`、`m35-win-result/1`，原子写入且拒绝覆盖已有输出，稳定区（`stable`）与观察区（`observation`）严格分离。
  - `scripts/tests/test_m35_group_audit.py`（458 行，`sha256=0fb1bacf31615681b8f8e735c77f663886ee67f32e31a71554a5ccde930c85c6`）。
  - 基线输入摘要：`Cargo.lock=f5eecabe5c8764389f3123f00075d90bfb179ea9ad05818eb841aaf3ba2024c1`、`scripts/test-groups.toml=d7fd81e698a39e6c57a9ea58075ad8491e08a13eff0851ec574ea204a0390d10`、`scripts/test-governance/toolchains.json=1ff16dd1b5fd57cf29962c01129cb5fc41672f26842fb4918c499e1fc2949b87`、`scripts/fixed-tests.py=b8f680ed4ce655dfb30f6670b70427a77cc0d857d57b47686c20915769db263c`。
- **静态分母与确定性（V-01 / V-03 / AC-01）**：
  - `scripts/fixed-tests.py --list` 输出 174 行（1 个集合别名 `ace` + 173 个 TOML 原生组）；`all` 展开 36 组 → 35 invocations；Linux 默认 `daily`，Windows 默认追加 `daily-core`。
  - 全量分母：`group_count=173`（`case`: 82、`nextest`: 80、`python`: 11；`ace`: 125、`legacy`: 48；`all_true`: 36、`all_false`: 137）。
  - 静态分类：`candidate_runnable=43`、`mixed_split_required=105`、`platform_exclusive=15`、`unknown=10`、`live_verified_same_rev=0`（静态模式绝不升级实跑状态）。10 个 `unknown` 组为无静态 `recipe:` 字段的 Case 套件，均已给出 `unknown_gaps`。
  - 两次独立运行稳定区完全一致，`stable_sha256=0df675c83dbb1e64e6baba3b8c0d41b1ffac8c2bd7ba9e959469c24407745fd9`；`driver_crosscheck` 全项通过（`all`、`default`、`set:ace`）；覆盖写入 `--out` 拒收（exit 2）；毒丸 `PATH`（`cargo`/`cargo-nextest`/`auto-case`）证明静态模式零构建/测试调用。
- **首败修复与验证矩阵（V-01～V-06）**：
  - **V-02 专测首败与修复**：首轮 `test_m35_group_audit.py` 6/7 通过，1 失败（`ace-semantics` 未检出 `crates/semantics-store/tests/cases/` 下 6 个 `#![cfg(windows)]` 文件，因 `autotests = false` 入口通过 `#[path = "cases/..."]` 引入子模块）。已于 `select_rust_files_for_package` 新增递归 `#[path = "..."]` 展开，重跑 **7/7 OK**（`30.829s`，0 skipped）。
  - **V-04 Spark 实跑探针**：首跑无准备 `cargo t ace-syntax ace-spark-av --out ...` 如期拒收（`exit=2`, `PREPARATION_REQUIRED`）；随后 `--prepare-only` exit 0（`230.195s`）、`--run-prepared` exit 0（`67.293s`）：`ace-syntax` **PASS 175/175**（`3.187s`）、`ace-spark-av` **PASS 4/4**（`63.607s`）。回执摄入将 `ace-syntax` 升为 `live_verified_same_rev`（`ev=live_verified_spark`，`win=not_run`），`ace-spark-av` 保留 `static=platform_exclusive`（`ev=live_verified_spark`，`win=not_run`）。
  - **V-04 假绿拒收与 V-02/V-06 CLI 控制**：`select.json`、`zero-executed.json`、`wrong-revision.json` 3/3 拒收（0 accepted）；删去 `text-runtime` 的 `toolchains.json` 副本使 `daily-core` 退为 `unknown`（`missing_tool_source=true`）；突变 TOML 副本 `--diff` 准确检出 `added=['m35-probe-added']`、`removed=['infra-ace-policy']`、`tools_changed=['ace-lowering']` 并撤销全部 3 项旧推荐。
  - **V-05 优先切片**：D2（9 组：`ace-semantics` 含 6 个 Windows 文件，`ace-source`/`ace-av` 含 `.lib` + `av-providers`，对照 4 个 `ace-spark-*`）、D3（7 组：区分 Spark 可编译、非 `cfg` 用例如 `aac1050_mir.rs` 103 例 / `protocol.rs` 1 例与 Windows 预制件）、D6（仅 `ace-syntax` 原始组，排除 `all`/`ace`/`default`，`advisory_only_not_execution_permit=true`）。
- **T-06 独立复审（AC-01～AC-04）**：
  - AC-04 独立复算三类 runner：`nextest` `ace-semantics`（6 个 `#![cfg(windows)]` 文件精确匹配）、`case` `case-aac-gen1-language-parity`（`active_recipes=['ac-aac-gen1/native-run-v1']`）、`python` `infra-meter`（L11 `@unittest.skipUnless(os.name == "nt", ...)`，Linux 条件空集实测 `total=14 active=0 ignored=14`）。
  - `stable` 含 0 个本地绝对路径与 0 凭据（`C:\` 命中均为源码中 `vswhere.exe` 引用片段）；实施树 0 symlink；既有治理套件 `test_fixed_groups.py` 138 例 → 134 PASS、3 Windows skip、1 正交已知项（`PLAN-1377` `test_linux_prepare_missing_inputs_are_listed_before_bundle_creation`）。
- **T-07 合入后冻结验证、规范沉淀与清理（AC-05）**：
  - 规范沉淀：`SD-01` → [fixed-regression-baseline-and-ownership.md](../../specs/auto-test-case/fixed-regression-baseline-and-ownership.md)；排期同步 → [v06-m35-delivery-roadmap.md](../../design/strategy/v06-m35-delivery-roadmap.md) `#d1`。
  - 重建命令：`python3 -B scripts/m35_group_audit.py --out <new-file>`、`python3 -B -m unittest discover -s scripts/tests -p 'test_m35_group_audit.py' -v`、`python3 -B scripts/m35_group_audit.py --diff <old> <new> --out <diff>`。
  - **跨机未决项（非伪造）**：Spark 当前仅开通至 Aunix 的 SSH 通道，无 Windows 自动执行/回签通道；`ace-syntax` 同版 Windows `m35-win-result/1` 实跑回执保留待 Windows D0/D6 负责人回签（历史 Windows 引用已在切片中单独标注，不升级为同版已验）。
  - **清理对账**：移除前 `find /home/zpm/github/.wt/lang-1393 -type l` 与 `scripts/check-junctions.sh` 均 clean（0 symlink），已移除工作树 `/home/zpm/github/.wt/lang-1393/{auto-lang,auto-down}`、组目录 `lang-1393`、分支 `plan-1393-dev` 与临时材料 `/home/zpm/github/plan-artifacts/plan-1393`；并行 `lang-1392` 与 `plan-1392` 未受触动。

## 10. 待澄清事项

遇到运行时生成的工具列表或无法静态确定的条件，交相应 runner 维护人，保留未知。若组定义改变，按实际版本重算并通知 D2/D3/D6，不强行维持旧数字。
