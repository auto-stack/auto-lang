---
plan_id: PLAN-1409
status: execution_done
feature_name: "M3.5 D7 · 复核迁移成本、选择默认开发入口与演练回退"
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 1
current_step: 5
total_steps: 7
supersedes_spec_components: [docs/specs/auto-test-case/fixed-regression-baseline-and-ownership.md]
new_spec_components: []
touched_goals: []
affects: [auto-test-case]
---

# PLAN-1409 · M3.5 D7 · 默认开发入口与回退

## 0. 变更摘要

P1。对开发者的具体任务给出主办机、首选命令、强制复验目标和回退办法。用户本轮只授权起草。默认入口指开发分派与操作指南，不改变 Cargo 别名、目标三元组、产品启动参数、系统环境或发行默认值。

## 1. 目标

在同一候选上回答哪些日常工作可由 Spark 独立反馈，哪些需要双端验证，哪些继续留在原机。每个拟切换场景都须有功能证据、可比成本和切回旧入口后实际恢复的记录。没有可切换项也是有效的调查结论，不作为已完成迁移的声明。

## 2. 架构方案

[1408 / S5c](archive/1408-m35-spark-capacity-and-coverage.md) 负责采集、去重与比较，D7 按任务复核结果、补足回退演练并编制采用表。W1、W2、W3a、W3b 分别对其平台结果负责，W4 汇签。D7 可取各线分项，不用等待 W4 全案完成，也不能替 W4 或 S5d 签收。

## 3. 技术栈

Git、固定 Cargo 组、D1 审计、D0 交接模板、D6 已授权的离线验签工具、各仓原生入口。以后实施时在 `~/.codex/worktrees/lang-1409/auto-lang` 使用 `plan-1409-dev`，同组依赖按需创建，无链接。仓外按机、仓、轮次登记 `~/autostack/plan-artifacts/plan-1409/`。消费 S5c 持久摘要或经核验的独立交接，不依赖对方临时目录。

## 4. 需求分析与背景调查

- [总览](../specs/overview.md)、[Design 83 §1](../design/83-spark-native-linux-and-arm64.md)、[D7 排期](../design/strategy/v06-m35-delivery-roadmap.md#d7)、[指南 §8～9](../guides/m35-spark-execution.md#d-work) 和 [固定组规范](../specs/auto-test-case/fixed-regression-baseline-and-ownership.md)。基线为本地 `8eaecce28` 所含交付，先核候选与远端差异。
- D2～D6 均已归档。[D2](../reports/plan-1394.md) 保留平台差集，[D3](../reports/plan-1395.md) 只覆盖可移植部分，[D4](../reports/plan-1406.md) 的真实 Gen1 限单文件纯标量。[D5](../../../auto-ui/docs/reports/plan-275.md) 的组件结果与 [UI-277](../../../auto-ui/docs/reports/plan-277.md) 的 Counter 结果按业务动作分列。
- [D6](../reports/plan-1396.md) 的历史对照为两端各 180 个 ace-syntax 用例，Windows 枚举 183、条件排除 3。现行工具仅接批准的该单组。其他组、外仓和新输入按本轮职责复核。
- [S3e](../reports/plan-1407.md) 的 80 项失败与 115 项跳过保留在覆盖表。直接 AC 异步链接及 C/Rust 文本视图、Python 帧缺口见[债务记录](KNOWN-DEBT-AND-RISKS.md)。不得由已归档或计时改善推断缺口已消失。

## 5. 详细设计

### 5.1 采用表

按指南 §8.1 补齐每项的仓、负责人、主办机、核验目标、最晚回签时点、样本清单、失败后命令及上一良品。以下为评估范围，结果均待定。

| 场景 | Spark 证据入口 | 对端义务与限制 |
|---|---|---|
| 词法、语法和增量 | D2、D3，ace-syntax、ace-aac-frontend、ace-aac-incremental | W1 同源键，D6 只可核已准语法组 |
| 共享 MIR 与后端 | 语义、降层、AV/A2R、ARM 直接 AC 和实际受影响消费者 | W1/W2、Aunix 及受影响外仓按接口保留，不能只验解析 |
| 原生 AAC | D4 的 Host、Bridge、CT 及 Gen1 最小源 | MSVC、PE、未验代际与 M7 独立 |
| Win32 或跨平台 FFI | 纯共享逻辑、AAPCS64 动态标量、聚合与回调分行 | Win32 DLL 保留 Windows；SysV 真调用交 OS-102。不同 ABI 不互签 |
| UI、应用和 Man 工具 | D5、UI-277、S5b 后续交接、Man 实际命令及工具消费 | 区分 X11、Windows 原生、Aunix Wayland。IME、剪贴板、安装与恢复按实测平台签 |

### 5.2 判定、试用与撤回

1. 对每行按「候选提交与依赖 → 真实选择及终态 → 同源功能等价 → 成本与资源 → 回退」顺序核验。留存分子、分母和不可比项。若不是同一提交，须证明差异仅为簿记且构建和行为输入等价。受影响用例减少、旧结果冒用、零发现、负控误过、版本漂移均撤销复用。
2. 每项标明 **可改用 Spark**、**Spark 主办并保留对端验证** 或 **沿用原入口**。前两项都要写清证据和适用范围。按 1408 比较端到端时延、排队、交接、峰值、重试与失败；评价不得只取最快一轮。缺可比基线、关键回执、回退证据，或发现未解释成本恶化时，维持原已验路径，列出复核条件。保留 Spark First 已有分派。迁移比例目标不作为删减样本的理由。
3. 在隔离专树用单个真实可复现场景试用候选。故意换入失配的准备清单副本，验证目标检查拒绝且原良品未改。切回旧主办机或旧命令，用同一输入重建、执行并核清理；再回到正确候选。旧入口本身不通时禁止切换。平台专属入口必须由对应机器复核。
4. 拟交付 `docs/reports/plan-1409.md`，逐行给出采用建议、命令、证据摘要、例外、回退版本和再次评估触发条件。仅在后续授权、验收和复审通过后回填指南。涉及可执行默认值或外仓行为的额外改动交相应责任仓另审。

### 规范增量

| ID | 拟修改路径 | 预期变化 | 验收 |
|---|---|---|---|
| SD-01 | docs/specs/auto-test-case/fixed-regression-baseline-and-ownership.md | 在 S5c 同版计量规则之上补按职责采用、证据失效及回退条件。只写核实过的范围 | AC-01～04 |

1408 先维护测量口径，1409 只维护决策和恢复。回填路线与指南前复核双方最新内容。

## 6. 测试设计

以下均未执行。授权后先做 V-01。V-02、03 只复用版本有效的样本，缺项按原入口补。V-04 与 V-05 要求相应 S5c 数据到位；不得用历史 180 项结果替代现版。

| 用例 | 入口与操作 | 判据 |
|---|---|---|
| V-01 | 对 §5.1 每行读取实际组、工具、锁、作用域和双方结果；以 `cargo t ace-syntax --select-only` 对照组表 | 选中不计实跑；只在一端出现的键逐项列出。重复键、旧版本、少一条失败记录均须被发现。 |
| V-02 | 依 [D2](../reports/plan-1394.md) 按触面核前端与 1078/1085；依 [D4](../reports/plan-1406.md) 核 CT、Gen1 的运行和拒绝 | CT 得 7，Gen1 单源得 14，错误后可恢复；MIR 变体与真实 ELF 输出同源。不能由一个标量推出完整自举。 |
| V-03 | 对批准的 D6 请求按下方命令验原件和副本。分别换错输入哈希、重放旧请求、替换组、去掉子检查。另用指南 §9 手工核一个外仓样本 | 真回执可重算。拒绝错误绑定；相同请求不能重复计量。FAIL、BLOCKED、NOT_RUN 均不增加通过数。 |
| V-04 | 读 1408 同一份交接，将成本改善但少跑一例、无同版 Windows、资源激增和全条件满足分别代入 | 前三项保留原入口并给出具体原因；正控只能采用有证据的范围。不能用虚构对照产生正式决定。 |
| V-05 | 按下方命令在两个独立轮次核候选和良品，再以失配副本验证拒绝和恢复。另验可用的人工交接路径 | 故障不污染良品，同源选择、结果及退出码可复算；保留回退耗时、执行主机和实际命令。 |

在对应版本的专树分别使用全新的 `P`。若已有完全同身份的结果，先复核，避免重跑。下方仅为适用 ace-syntax 的示例。D6 的请求、来源及结果摘要须从独立记录读取，重试另按指南传前序摘要。

```bash
cargo t ace-syntax --prepare-only --out "$P/prep"
cargo t ace-syntax --run-prepared "$P/prep/prepared.json" --out "$P/run"
python3 -B scripts/m35_windows_regression.py verify-result \
  --request "$REQUEST" --sha256 "$REQUEST_SHA" --plan "$SOURCE_PLAN" \
  --revision "$REV" --inputs-sha256 "$INPUT_SHA" --group ace-syntax \
  --rustc-sha256 "$WIN_RUSTC_SHA" --result "$RESULT" --result-sha256 "$RESULT_SHA"
```

若更改工具才补其对应的 `scripts/tests/test_m35_windows_regression.py`、`test_m35_group_audit.py` 与受影响固定组。禁止扩大 D6 准入、自动向外发送请求、远程触发测试或把 Linux/WSL 用例塞入 Windows。

## 7. 验收标准

- AC-01 · work · V-01 全场景按覆盖和责任对账，分母与例外可追溯。
- AC-02 · work · V-02、03 真实执行与回执证据可区分，平台责任不丢。
- AC-03 · work · V-04 与 S5c 的口径一致，所有建议具备成本与功能依据。
- AC-04 · work · V-05 完成真实恢复。无成功演练的项不得推荐改用，具名保留原路径。
- AC-05 · review · 独立反查一条拟采用和一条保留项。无拟采用时复核最接近准入的反例和正控。
- AC-06 · merge · 同一冻结候选下核最终清单、指南、SD-01、交接、归档和清理。

## 8. 执行步骤

- [x] T-01 · work · 核本案基线、D2～D6、S5c 输入及各端责任，建立 §5.1 采用表。V-01 / AC-01。
- [x] T-02 · work · 接 T-01，核共享消费者、真实进程、平台差集。V-02 / AC-02。
- [x] T-03 · work · 接 T-01，核 D0/D6 与 W 线回执，做变异和重复检查。V-03 / AC-02。
- [x] T-04 · work · 接 T-02、03 及 1408 同版数据，出具各项初判与复测条件。V-04 / AC-03。
- [x] T-05 · work · 接 T-04，隔离试用、故障及回退演练，交可复算报告。V-05 / AC-04。
- [ ] T-06 · review · 冻结版本复核责任、反例、结论和 SD-01。AC-05。
- [ ] T-07 · merge · 复验差额、按已核结论更新指南，交 S5d、归档和核守卫清理。AC-06。

## 9. 复审记录

- 2026-12-20 · stage: new · PLAN-1409 r1 · outcome: pass（草案核对）· next: 等待用户另行授权。0/7。
- 2026-12-20 · stage: work · PLAN-1409 r1 · outcome: execution_done (5/7) · worktree: `/home/zpm/.codex/worktrees/lang-1409/auto-lang` (`plan-1409-dev`) · base: `1d797053339d3c9a0be62596dc29cd4b6b9267d4` · scope: `/home/zpm/autostack/plan-artifacts/plan-1409/auto-lang`。
  - **V-01（PASS）**：`ace-syntax --select-only`（`config_sha256=2f9da792...`），债务清单 `D-1405-01`/`D-1407-01`/`D-1407-02` 均 `OPEN`。
  - **V-02（PASS）**：复用同代已核 1408（`ace-syntax` 180/180、`ace-lowering` 12/12、Spark 四组 48/48）及 1406/1407 限定。
  - **V-03（PASS）**：`test_m35_windows_regression.py` **13/13 PASS**（0.437s）；手工核查 S5b 三仓 §9 记录诚实区分非 X11 已验与阻断。
  - **V-04（PASS）**：5/5 决策反控与正控全过；五类场景因缺同版 Windows/Aunix 基线、未关闭债务或 X11/A2R 阻断，本期全部诚实维持 **沿用原入口**（0 项“可改用 Spark”），列出明确重评条件。
  - **V-05（PASS）**：`ace-syntax` 隔离演练准备 `29.629s`、候选 `2.634s`（180/180 PASS）、篡改 `prepared.json` 拒收 `rc=2`（原摘要 `360eba2d...` 未变）、回退复跑 `2.612s`（180/180 PASS）。
  - **产出**：`docs/reports/plan-1409.md`、SD-01（`docs/specs/auto-test-case/fixed-regression-baseline-and-ownership.md`）。未改任何 Cargo 别名、目标三元组、`build.jobs` 或发行默认。next: T-06 独立复审。

## 10. 待澄清事项

S5c 负责人提供同版数据后，语言、UI、Man 负责人分别确认适用入口。跨机证据不足时保留原路径与解除条件。任何超出现有开发指南的实际默认配置变更须单列影响和授权。
