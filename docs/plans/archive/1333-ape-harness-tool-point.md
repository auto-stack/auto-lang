---
plan_id: PLAN-1333
status: archived             # drafting → executing → execution_done → reviewed → archived
feature_name: ape-harness-tool-point
author: [ZCode]
created_at: 2026-12-11
updated_at: 2026-12-12
plan_revision: 4

# /auto-plan:review 结束时填写：
supersedes_spec_components: [docs/specs/ace-migration/ape-host.md]
new_spec_components: []
touched_goals: []             # 引用 docs/specs/goals.md 的 GOAL-NNN

affects: [auto-ape]            # 受影响的 specs 路径，如 [auto-lang/vm]
current_step: 5
total_steps: 5
---

# [PLAN-1333] ape-harness-tool-point

## 0. 变更摘要

为 APE 包声明增加扩展点 `harness.tool/v1`，让宿主（auto-musk 的原生 harness）能从已安装的包里取回 `str → str` 的 ABC 工具贡献。只放行声明与候选准入，不新增执行语义：有界执行仍走公开的 `ace-av-core`。

## 1. 目标

- 声明 `harness.tool/v1`、`payload=abc` 的贡献能通过 `pack_apepkg` 与 `sideload`，安装、撤销、授权、按点与选择键取回的既有行为不变。
- 未列出的点继续被 `Error::Compatibility` 拒绝；既有 18 个点的打包、安装与测试逐条不变。
- 宿主可用导出的常量引用该点，不必手写字面量。

## 2. 架构方案

新增常量 `HARNESS_TOOL_POINT`，与 `TOOL_COMMAND_POINT` 并列。声明白名单（`Contribution::verify_decl`）与候选准入（`admit_candidate_for_point`）各加一个分支；候选准入把该点并入命令类的那一支，ABC 载荷按不透明代码候选放行。库的再导出带上该常量。执行、预算与权限由宿主负责，auto-ape 不解释该点的载荷。

## 3. 技术栈

`crates/auto-ape`（Rust），既有 `pkg`、`store`、`host_sdk` 模块。不新增依赖，不改 ABI 版本。

## 4. 需求分析与背景调查

下游 auto-musk 的 PLAN-111 要用真实 APE 包承载 agent 工具（见该仓 `docs/plans/111-native-harness-ape-tools.md`）。它的公开路径探针（auto-musk `harness/probes/ape-public/`）在当前 master `697edee1` 上以 `ape_public_path_blocked` 退出 3：

- `crates/auto-ape/src/pkg.rs` 第 53–72 行的 `matches!` 白名单不含 `harness.tool/v1`，第 74 行返回 `Compatibility("harness.tool/v1")`。宿主侧 `ExtensionRegistry::register` 接受该点，只有打包器拒绝。
- 在隔离副本上只补白名单后，打包在 `crates/auto-ape/src/store.rs` 的 `admit_candidate_for_point`（约 1254 行）再次被拒，诊断为 `Code("unsupported profile, host import or module state")`：未知的点落到语法高亮提供方那条路径，要求 `main(input str) []int`，`str → str` 模块无法满足。`pack_apepkg` 与 `admit_all_contributions` 都调用它。
- 两处都补上后，下游探针的四个阶段全部通过（退出 0）：A/B 分别输出 `{"text":"M1-A"}` 与 `{"text":"M1-B"}`；撤销 A 后取回被拒而 B 不受影响；重开宿主仍能区分；非法载荷被拒且执行数为 0；撤权后分派被挡。

## 5. 详细设计

| 位置 | 操作 |
|---|---|
| `crates/auto-ape/src/host_sdk.rs`（`TOOL_COMMAND_POINT` 之后） | 新增 `pub const HARNESS_TOOL_POINT: &str = "harness.tool/v1";` 与文档注释 |
| `crates/auto-ape/src/pkg.rs`（白名单 `matches!`） | 加 `\| crate::host_sdk::HARNESS_TOOL_POINT` |
| `crates/auto-ape/src/store.rs`（`admit_candidate_for_point`） | 命令类条件加 `\|\| point == crate::host_sdk::HARNESS_TOOL_POINT` |
| `crates/auto-ape/src/lib.rs`（`pub use host_sdk::{…}`） | 再导出 `HARNESS_TOOL_POINT` |
| `crates/auto-ape/src/tests.rs` | 新增 `harness.tool/v1` 的打包、`sideload` 与载荷矩阵正例；未列出的点仍被拒绝的反例 |
| `docs/specs/ace-migration/ape-host.md` | 在 `tool.command/v1` 的说明旁记录新点：载荷为 ABC，`str → str` 入口，执行与预算归宿主 |

`CURRENT_HOST_API` 保持 `(1,0,0)`：新增一个可选的点不改变既有点的契约。

候选准入对该点直接放行 ABC（与 `tool.command/v1` 相同）。更严格的做法是在准入时用 crate 私有的 `TextStrCodeProvider::load` 校验入口签名；本计划不做，入口校验留给宿主在执行前完成。

## 6. 测试设计

| 用例 | 入口与证据 |
|---|---|
| V-01 | 用测试内的最小 manifest（`ape.plugin/v2`、`harness.tool/v1`、`payload=abc`、两个不同包 ID）调用 `pack_apepkg` 与 `sideload_apepkg`，均成功；`select_contribution` 按点与各自选择键取回，包 ID 与 digest 正确 |
| V-02 | `revoke` 后取回返回权限拒绝；`authorize` 后恢复；重开同一 `ApeHostSdk` 后两个包仍可区分 |
| V-03 | 把点改成未列出的名字（如 `harness.tool/v9`、`editor.syntax/v9`）仍得到 `Compatibility`；现有用例不受影响 |
| V-04 | 下游探针在本提交上 `verify` 退出 0（auto-musk PLAN-111 T-01 的四阶段），记录探针提交、包摘要与 ABC 的 SHA-256 |
| V-05 | `cargo test -p auto-ape` 全量通过；auto-ape-wasm 若编译受影响则一并构建 |

## 7. 验收标准

- [x] AC-01 声明 `harness.tool/v1` 的 ABC 贡献能被打包、安装、取回，撤销与授权对它生效。
- [x] AC-02 未列出的扩展点仍被拒绝，`tool.command/v1` 与其余 17 个点的既有测试逐条不变。
- [x] AC-03 下游 auto-musk 的公开路径探针在包含本改动的提交上四个阶段全部通过。

## 8. 执行步骤

worktree `D:/autostack/.wt/lang-1333/auto-lang`，分支 `plan-1333-dev`。

- [x] T-01 实现四处代码改动并补测试（owner_stage: work，V-01–03）。
- [x] T-02 更新 `ape-host.md` 的点说明（owner_stage: work）。
- [x] T-03 跑 `cargo test -p auto-ape`，并在下游探针上复跑四阶段（owner_stage: work，V-04、05）。
- [x] T-04 独立复审：未列出的点仍被拒绝、既有行为不变、下游探针的通过是真实的公开路径（owner_stage: review，AC-01–03）。
- [x] T-05 合入并归档；把落地提交与依赖版本交回 auto-musk PLAN-111（owner_stage: merge）。

## 9. 复审记录

- `stage: new` · `PLAN-1333 r1` · `outcome: confirmed` · `next: work T-01`。依据是下游 auto-musk PLAN-111 T-01 的具名阻塞收据与隔离实验（auto-musk `38e0416` 记录）。2026-12-12 用户确认执行（“执行1333”）。worktree `D:/autostack/.wt/lang-1333/auto-lang`，分支 `plan-1333-dev`。
- `stage: work` · `PLAN-1333 r2` · `outcome: execution_done` · `next: review T-04`。worktree `D:/autostack/.wt/lang-1333/auto-lang`，分支 `plan-1333-dev`；实现 `2918f868ea`、规范 `03c1084acf`，rebase 到 master `4da79be94d` 之后为 `b015d100e4` 与 `fb12a9e3a1`（rebase 前后 `wt-guard` 均 clean；两次提交之间 master 的 `crates/` 改动只涉及 `a2r-std` 与 `auto-host-runtime`）。
- 改动：`host_sdk.rs` 新增 `HARNESS_TOOL_POINT`；`pkg.rs` 白名单加该常量；`store.rs` 的 `admit_candidate_for_point` 把该点并入命令类分支；`lib.rs` 再导出。`CURRENT_HOST_API` 不变，准入不校验入口签名。
- 新测试（`crates/auto-ape/src/tests.rs`）：`harness_tool_point_pack_sideload_revoke_authorize_and_reopen`（需 `av` feature；用公开的 `compile_text_str_abc` 生成两份不同的 ABC，打包、`ApeHostSdk::sideload` 安装、按选择键取回核对包 ID、摘要与载荷，全新安装代次 1 与 2，撤销后取回为权限错误而另一包不受影响，授权后恢复，重开宿主仍可区分；0.181 s）与 `harness_tool_unknown_point_still_rejected_with_compatibility`（`harness.tool/v9`、`editor.syntax/v9` 仍为 `Compatibility`；0.03 s）。
- 实测（worktree，`--offline --locked`；机器上有其他计划的 cargo 任务，占用 3–12 个进程）：`cargo test -p auto-ape` 38 通过、0 失败、0 忽略（17.7 s）；`cargo test -p auto-ape --features av` 52 通过、0 失败、0 忽略（56.6 s）；`cargo check -p auto-ape` 两种 feature 组合无本 crate 警告；`cargo check -p auto-ape-wasm` 通过。基线上已存在的警告 `spawn_test_http_server is never used`（仅 `av` 门控的测试引用它）不是本计划引入。
- 下游探针（auto-musk `harness/probes/ape-public`，取自含 `76cd927` 的主分支，只在副本里把路径依赖指向本 worktree）：`verify` 退出 0、`pass`，四个阶段与对照全部通过；A 输出 `{"text":"M1-A"}`、B 输出 `{"text":"M1-B"}`；撤销 A 后取回被拒而 B 不受影响，授权后恢复，重开仍可区分；执行数各 1，非法载荷被拒且执行数 0，撤权后分派被挡；对照包重打包摘要不变。收据在 `plan-artifacts/plan-1333/home/ape_public_receipt.json`，绑定的上游提交是 rebase 前的 `03c1084acf`；复审在 rebase 后的提交上重跑。
- 事故记录：执行 agent 在空树上执行 `git stash push`（无操作）后执行 `git stash pop`，弹出了一条别人遗留的 stash（`stash@{0}` PLAN-1066 WIP）并冲突，随即 `git reset --hard HEAD` 恢复。该 stash 条目仍在列表里且未被改动，本计划的提交未受影响；stash 在各 worktree 之间共享，后续不要在本计划的 worktree 里用 stash。
- `stage: review` · `PLAN-1333 r3` · `outcome: pass` · `next: merge T-05`。reviewed_commit `fb12a9e3a1`（复审提交 `92d49a2c81`，仅文档），`review_scope: final`。独立复审 agent 在分离上下文执行：改动恰为六个文件，既有测试只增不改；`cargo t auto-ape ace-ape` 两组 PASS（38/38、52/52，驱动 18.884 s，新增三例 0.109 / 0.758 / 0.973 s）；在 rebase 后的提交上重做下游探针，`verify` 退出 0、`pass`，各阶段与负控全部复现。自设反例 16 项全部符合预期：点名字的大小写变体被拒；同点同名贡献与重叠选择键在取回时报冲突；空 ABC 可打包、安装、取回；257 KiB 载荷报预算错误；资源类载荷在命令类分支仍按描述符校验；一个真实的 `str -> []int` ABC 可以被不透明地准入，但宿主侧的公开执行路径在执行前拒绝它（准入不校验入口签名，与 §5 一致）。见[终审记录](../../reviews/1333-ape-harness-tool-point-review.md)。
- 随 pass 记录的非阻塞项：规范里“auto-ape 在此点不解释载荷”一句对 abc 与 source 成立，对资源类载荷不成立（命令类分支会把它当作命令描述符校验），措辞可更精确；验收只在 Windows 上做（仓库裁定，两个固定组都没有 Linux 分支）。
- `stage: merge` · `PLAN-1333 r4` · `checkpoint: landed + archived + cleaned（delivered）`。复审期间 master 前进到 `06b971b531`（其间 `crates/` 有 Plan 1334 等的代码改动）；`git rebase master` 前后 `wt-guard` 均 clean，`git range-diff` 三个补丁逐条等价（`b015d100e4→b5b5ae729d`、`fb12a9e3a1→350840fa60`、`92d49a2c81→c1444c0af6`），`crates/auto-ape` 与通过复审的提交逐字节相同。rebase 后在 worktree 重跑 `cargo t auto-ape ace-ape` 两组 PASS（占用 15 个其他 cargo/rustc 进程），并重建下游探针指向本 worktree：`verify` 退出 0、`pass`。`git merge --ff-only plan-1333-dev` 快进落地到 `c1444c0af6`（代码 `b5b5ae729d`、规范 `350840fa60`）。交付给 auto-musk PLAN-111 的依赖版本：auto-lang `c1444c0af6`。
- `stage: merge` · `PLAN-1333 r4` · `checkpoint: cleaned`。`plan-1333-dev` 已确认为 master 祖先后删除；worktree 移除前 `wt-guard` clean；组目录已空并删除；暂存区 `D:/autostack/plan-artifacts/plan-1333` 在收据折叠进本文件后整目录删除，并登记到保留登记表。无持有项。合入后是否触发固定组全量批次，按 auto-plan-regress 的到期规则另行判断。

## 10. 待澄清事项

- 是否在候选准入时校验 ABC 的入口签名（见 §5）。默认不做。
- `docs/specs/ace-migration/ape-host.md` 之外是否还需要登记到一个集中的扩展点清单：当前没有这样的常量或文档，本计划不新建。
