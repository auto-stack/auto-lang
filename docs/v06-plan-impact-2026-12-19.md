# v0.6 联合 M4～M13 · 现有计划的 Spark 迁移核查

2026-12-19 · [逐阶段分工](design/strategy/v06-m4-m13-platforms.md) · [M3.5 已有分派](design/strategy/v06-m35-delivery-roadmap.md#dispatch) · [上次核查](v06-plan-impact-2026-12-13.md)

**集中验收调整（2026-12-19）**　[双端分工](design/strategy/v06-m4-m13-platforms.md#windows-acceptance)按首次采用里程碑执行。Parser-012、013 已归档，014 已复审，保留原记录。Parser-015 采用 r4，UI-167 采用 r5，两端对照移交首次采用期的 Mx-W 和 Mx-A，签名/装载与已知 AutoPub 回归可提前验证。下表保留历史扫描与各端检查范围，实际版本和状态以计划为准。

**操作时机（2026-12-24 更新）**　保留下表原检查范围。M4～M8 只在 Spark Linux ARM64 签收，平台项汇总到 [M8.5](design/strategy/v06-m4-m13-platforms.md#m85)，先 Spark、Aunix ARM64 KVM，再 Windows 和 VMware Aunix x64，最后正式切换。M9～M13 沿用逐期两案。

这五案可为联合 M4～M13 提前提供语料、工具和宿主证据。各里程碑仍独立验收，其余计划的分派建议保持不变。

<a id="first"></a>

## 1. 优先调整的五案

| 顺序与计划 | 建议交 Spark 实施 | 需保留的验证及写入边界 |
|---|---|---|
| 1 · [Parser-012](../../auto-parser/docs/plans/archived/012-dialect-schema-v2-full-auto-and-domain.md) → M4 | 在 010、011 已交基线上推进 T-01～04 的 schema/2、完整 Auto 输入、领域侧表、受控展开。先跑可用的 AV、A2R 与 Python | T-05 保留 AV、直接 AC、A2R、A2PY 四端和 A2C 既有对照。ARM64 直接 AC 未覆盖样本时把同源输入交已验 AMD64 环境，以原合同核四端。缺后端仍记缺口，不拼成一次 ARM64 全绿 |
| 2 · [Parser-013](../../auto-parser/docs/plans/archived/013-incremental-unit-projection-and-tier-a.md) → M4/M5 | 接 011、012 的单元边界。做增量投影、编辑回滚、源码定位与大文件基准 | 保留 100 步编辑序列、增量与全新构建对照。Windows 复验路径、换行与跨度，性能改进在同机同配置计算 |
| 3 · [Parser-014](../../auto-parser/docs/plans/014-aot-dual-mode-codegen-rust-and-auto.md) → M4/M7 | 接 011～013。生成 Rust/Auto、验证确定性和试点规则。T-05 同组增加 auto-lang，先与 M4 锁定试点文件及合入次序 | Windows 核同源生成工程和路径，涉及目标产物时另验 Linux AMD64。保留旧规则差分、实际调用和回退。生成器通过不等于 AAC 三代通过 |
| 4 · [Parser-015](../../auto-parser/docs/plans/015-ape-compiler-dialect-plugin-and-cutover.md) → M5/M8 | 接 011、012、014，做 APE 方言包、权限、更新与回滚。012 冻结后只提前做 T-01/02 允许的只读调查 | 保留 auto-parser、auto-lang 和按需接入的 auto-man 边界。Windows 核实际装载和路径，Linux 发行采用时验 Aunix。避免与 M5 同改包服务 |
| 与解析器并行 · [UI-167](../../auto-ui/docs/plans/167-rust-component-programmatic-scroll.md) → M4/M5/M8 | T-01 先核 AutoPub G-01 当前是否仍复现。对照 Rust 组件与桌面宿主，跑已有 `p043_scrollable_offset_pending_registry`，再用 Spark X11 观察真实视口与回报。T-02 仅修仍存在的差异 | 队列出入测试无法证明画面移动。Windows 复验 AutoPub 原始路径、第二次命令、超界与过期视口。公共宿主变更时补 Aunix Wayland。与 UI-275 共用已验配置、错峰用窗，保留各案独立验收 |

**迁移前先做两件事。** 本次主检出中 Parser-011 已归档，auto-parser 的 `main` 在 `2afeb76`，比本地跟踪分支多 9 笔提交。auto-lang 归档时的配套语法改动为 `e305668a70`，本轮 rebase 后对应 `068e196a72`。分派方先确认 Spark 能取得两仓匹配的已发布版本，复核依赖锁、工具和现有工作树。缺少提交时不要在 Spark 重写 011。该检查只读，未推送这两笔基线。

第二步由计划所属仓把固定 Windows 实施路径改为该机工作根下的同组专树，例如 `.wt/parser-014/{auto-parser,auto-lang}` 或 `.wt/ui-167/auto-ui`。先核原计划分支、兄弟仓解析和材料登记。每案只设一台可编辑主机，对端按同一提交做验证。保留原任务号和验收范围，合同变更递增修订号。发现已有实施分支或未交接证据则维持现状。

<a id="rest"></a>

## 2. 其余 31 份草案

| 数量 | 计划 | 本次建议 |
|---:|---|---|
| 10 | Lang-1390～1395、UI-265、266、271、275 | 已分派 Spark。分别交原生 AC、开发工作流、交叉制备和原生 UI。按 [M3.5 依赖](design/strategy/v06-m35-delivery-roadmap.md#dispatch)走，后续复用成果 |
| 3 | Lang-1385、1389、1396 | Windows 主办目标身份、交付通道和 Windows 回归。保留 Spark 与 Aunix 的配合步骤 |
| 2 | [Down-088](../../auto-down/docs/plans/088-publishing-long-document-template-profiling.md)、[Reader-014](../../auto-reader/docs/plans/014-autodown-books-and-card-reading.md) | 可优先在 Spark 做模板分段计量、书包解析和通用 UI。先核原机复现与依赖。088 保留 4 页和 34 页样稿及原机对照，014 保留 Down-087 交付和 Vue／原生实读。独立应用计划 |
| 3 | Input-024、025、Launcher-003 | 部分适合。024 按草案先验 Windows，Spark 补 Linux 共享方案。025 接 024 语料后可在 Spark 做排序实验，原生提交和 Windows 夹具照验。003 接 Launcher-002，仅通用检索与插件逻辑可先迁 |
| 9 | Input-013、020、026～028，OS-080、087，Lookup-001，Launcher-002 | 保留 Windows 主办。TSF、系统输入、桌面授权、离线安装与 Win32 入口有明确 Windows 验收。抽离出的通用库可另按实际消费者安排 |
| 4 | Lang-1018 → 1019 → 1011 → 1012 | ROS2 独立推进。Spark 可做已核依赖的普通源码、控制台和 ARM64 Linux 补充验证。Humble 官方对端、AMD64 基线、Aunix 安装和指定板卡按[原平台合同](design/ros2/platform-and-provider-contract.md)分别取证 |

## 3. 其余 26 份在途计划保留原机

| 当时状态 | 清单 | 处理 |
|---|---|---|
| executing · 12 | Edit-029、Explorer-007、Launcher-001、Man-007/008、Pacs-001/002/003、Pub-011、Reader-012、UI-216/261 | 原树继续。M5 取真实依赖清单，M8 对采用的安装、服务、编辑器与应用补验 |
| in_progress · 3 | Pub-002/003/004 | 保留上游复现与既有桌面场景，UI-167 可以取样 |
| execution_done · 4 | Get-009/010、Lang-1377、Weather-008 | 由原负责人核实复审和未闭项。1377 的 Linux AMD64 结果只按其逐项记录复用 |
| reviewed · 7 | Down-089、OS-077、Pub-001/008/009/010/012 | 沿原流程收尾。实际交付以归档和采用版本为准 |

旧核查中列出的 Forge-001～004、OS-075 和 Lang-1338 已有归档，后续只消费对应记录。AGE 历史 M4、Man 局部 M4 和 Edit 历史版本号与联合 M4 分开。已归档计划不回写，未执行的目标不计通过。

## 4. 核查口径

核对 `D:/autostack` 下有独立 `.git` 目录的主检出及 `E:/AutoOS/src/auto-os-distro`，共 61 个仓。39 个有 `docs/plans/`，其中 16 个仓在该目录顶层有带状态的在途数字编号 Markdown。按仓与编号去重，36 份 drafting 加 26 份其余在途，共 62 份。另有 53 份无状态旧稿或报告。归档目录和分支专树不计入待分派集合，UI-274 等独立工作树不据此改派。仅核本地主检出，未据此推断远端或机器就绪。执行前重读各仓主检出、计划修订与占用情况。
