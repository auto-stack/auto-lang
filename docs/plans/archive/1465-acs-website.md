---
roadmap_id: ACS-16C
plan_id: PLAN-1465
status: archived
feature_name: acs-website
author: [Codex]
created_at: 2026-12-25
updated_at: 2026-12-26
plan_revision: 1
lead_repo: auto-lang
depends_on: ["auto-os/PLAN-114"]
supersedes_spec_components: ["docs/specs/website/design/os-ai-introduction.md"]
new_spec_components: []
touched_goals: ["ACS-16C"]
affects: [auto-lang/website]
current_step: 3
total_steps: 3
---

# [PLAN-1465] ACS-16C · 中英文官网能力目录

## 0. 变更摘要

v0.6 实施计划 r1 · auto-lang 官网，AutoOS 核对发行输入。[登记与交接](https://github.com/auto-stack/auto-os/blob/main/docs/plans/acs-studio/README.md) · [交付范围](https://github.com/auto-stack/auto-os/blob/main/docs/roadmaps/autoos-capability-system.md#acs-16)

## 1. 目标

从中英文官网 OS 页找到 v0.6 系统能力，按版本和平台核对支持范围，能从能力走到相应应用与接入指南。

## 2. 架构方案

在网站构建时消费 AutoOS 发布的公开快照，静态输出稳定锚点。网址保留版本、平台和能力键。快照随站点版本固定，读者浏览网页时不访问本机服务。

## 3. 技术栈

`auto-lang/website` 的 VitePress、TypeScript、内容准备脚本与 Playwright。语言仓只维护网站实现和指向 AutoOS 的路线链接。

## 4. 需求分析与背景调查

`website/os.md`、`website/zh/os.md`、`website/apps.md`、`website/zh/apps.md` 与 `website/.vitepress/theme/data/navigation.ts` 已有 OS、应用入口。`website/package.json` 的 build 会先执行 `website/scripts/prepare-content.js`。参考设计 11 §9.1 和[官网现行说明](../specs/website/design/os-ai-introduction.md) 和 `website/tests/os-ai-introduction.spec.ts`。

依据 [设计 11 r7](https://github.com/auto-stack/auto-os/blob/main/docs/design/11-autoos-capability-system.md#capability-directory) 和 [设计 12 r2](https://github.com/auto-stack/auto-os/blob/main/docs/design/12-acs-capability-center.md)。AutoOS 调研基线为 `c08acdf`。用户已确认 ACS Studio 采用 AutoUI、独立交付和 ACS-16～18 的版本范围。按 [AutoOS 6954e49 · ACS-16C §0～10](https://github.com/auto-stack/auto-os/blob/6954e4909f99ecd58504c6b84e98fceae88d5820/docs/plans/acs-studio/ACS-16C-website.md) 登记。仅授权取号、文档回填及提交推送。功能、注册和装配均未启动。

前置为[ACS-16A · auto-os/PLAN-114](https://github.com/auto-stack/auto-os/blob/main/docs/plans/114-acs-release-catalog.md)。

官网实施从已同步的 master 建立 `~/autostack/.wt/lang-1465/auto-lang`（`plan-1465-dev`）。仅做网站构建和定向验证，不改语言引擎，不触发 Cargo 固定组或批量回归。

适用平台与时点见 [M8.5 分站验证](../design/strategy/v06-m4-m13-platforms.md#m85) 与 [M13 后联合验收](../roadmap-v0.6.md#v06-joint-acceptance)。M4～M8 的 AACE 验收仅在 Spark Linux ARM64 进行，不改变生产替换顺序。

## 5. 详细设计

1. 新增 `/os/capabilities`、`/zh/os/capabilities`，由两种语言的 OS 页和相关产品页进入。页面展示用例、全量支持矩阵、限制、提供方、示例及 Studio 内搜索词。无 Launcher 时保留网页可读内容。
2. 按版本、平台和类别筛选，换语言保留所选能力和筛选。历史版本不自动替换为最新。没有正式制品的项目不显示安装按钮。预览和仅宿主可用的接口不得标成通用支持。
3. 从可追溯的发布输入生成站点内容，仅保留公共字段，校验版本与摘要。将版本键集合及逐项状态与快照直接比对，防止遗漏、重复和翻译漂移。

### 规范增量

- SD-01 · 以 `auto-os/docs/design/11-autoos-capability-system.md` §9.1 为目标契约，在 `auto-lang/website/os/capabilities.md` 和 `auto-lang/website/zh/os/capabilities.md` 落实，回填本仓 `docs/specs/website/design/os-ai-introduction.md`。OS 和应用介绍扩展为版本化双语能力目录，支持范围及稳定链接以同一公共快照为准。对应 AC-01～03。

**文档回填。** 按实测范围更新[ACS 路线](https://github.com/auto-stack/auto-os/blob/main/docs/roadmaps/autoos-capability-system.md#acs-center)中本案的状态、正式编号与证据。产品行为差异需同步设计，保留原始验收范围。

## 6. 测试设计

在专树根目录执行 `cd website`，按锁文件执行 `npm ci`。先跑 V-03，再构建 V-01，最后 V-02 使用独占空闲端口和本次静态产物。ACS 专项测试文件待本案新增。**均未执行。**

- V-01 · 在 `auto-lang/website` 执行 `npm run build`。用 ACS-16A 夹具与独立期望集合对照中英文输出，逐项比较键、版本、提供方、限制和来源，不能只比总数。
- V-02 · `CI=1 AUTO_WEBSITE_TEST_PORT=4185 npm run test:e2e -- os-ai-introduction.spec.ts apps-introduction.spec.ts acs-capabilities.spec.ts`。覆盖移动与宽屏、OS ↔ 能力 ↔ 应用、旧版直达、换语言、空筛选、未知键及返回。断言无本机探测。
- V-03 · `node --test tests/acs-catalog-input.test.mjs`。缺快照、替换成另一版本、损坏摘要、含私有字段均阻止发布。合法旧版可重建。

## 7. 验收标准

下列 AC 由 work 提交对应 V 项结果，review 独立复核，merge 核验冻结版本与实际采用范围。

- AC-01 · 两种语言展示的公开事实逐项与输入相符。（V-01）
- AC-02 · 可从既有入口往返，旧链接可复用，无访客本机访问。（V-02）
- AC-03 · 错误输入在发布前失败且不改变已发布版本。（V-03）

## 8. 执行步骤

- [x] T-01 · owner_stage: work · 依赖 §4 · 在 `website/scripts/prepare-content.js` 接入新增的公开快照读取器及 `website/tests/acs-catalog-input.test.mjs`，锁定构建输入。V-03 / AC-03
- [x] T-02 · owner_stage: work · 依赖 T-01 · 新增 `website/os/capabilities.md`、`website/zh/os/capabilities.md` 与共用视图，接入两套 OS、应用页及导航。V-01 / AC-01
- [x] T-03 · owner_stage: work · 依赖 T-02 · 新增 `website/tests/acs-capabilities.spec.ts`，覆盖版本链接、双语切换、限制与无网络探测，回归原页面。V-02 / AC-02

独立复审者按 §6 重放正反例并核对原始证据。合入负责人锁定输入、核查受影响消费者和回退路径，再回填 §9。跨仓变更分别保留各仓提交与互链。

## 9. 复审记录

- 2026-12-25 · `stage: new` · `plan_id: PLAN-1465` · `roadmap_id: ACS-16C` · `plan_revision: 1` · `outcome: pass` · `next: 待 §4 前置交付后进入 work`。仅完成正式立项。T-01 尚未开始，无执行、复审或发行结论。
- 2026-12-26 · `stage: work` · `plan_id: PLAN-1465` · `roadmap_id: ACS-16C` · `plan_revision: 1` · `outcome: execution_done` · `worktree: /home/zpm/autostack/.wt/lang-1465/auto-lang` (`plan-1465-dev`, base `13d28c4034`, commit `a279835520`) · 完成 T-01～T-03 及 SD-01（`docs/specs/website/design/os-ai-introduction.md`）。锁定 `website/content/acs-catalog/` 双版本公开快照（`0.6.0-rc1` / `0.5.0`，禁止隐式读兄弟检出）。验证结果（Node v24.24.0 + Bun 1.4.5 + Playwright Chromium 147, Linux ARM64, 零 Cargo 回归）：V-03 `node --test tests/acs-catalog-input.test.mjs` 5/5 PASS (0.095s, max 0.021s)；V-01 `bun run build` PASS (101.679s, `Generated ACS catalog: 0.6.0-rc1(11), 0.5.0(8)`)；V-02 `CI=1 AUTO_WEBSITE_TEST_PORT=4185 bun run test:e2e -- os-ai-introduction.spec.ts apps-introduction.spec.ts acs-capabilities.spec.ts` 32/32 PASS (52.3s，新增 4 条 `acs-capabilities.spec.ts` 均 1.6s～2.2s <= 10.000s)。`next: review`。
- 2026-12-26 · `stage: review` · `review_scope: final` · `plan_id: PLAN-1465` · `reviewed_commit: a279835520` · `outcome: needs_fix` · 独立复审发现 F-01（顶栏 `UnifiedNavbar.vue` `.nav-lang` 丢弃查询参数/锚点并重置历史版本为最新）、F-02（`acs-catalog.mjs` 缺 `entry.sha256` 必填校验、中间目录 symlink 拦截、示例双语 `title.zh` 与清单 `label_*` 校验及 `data_class` 白名单）以及建议项 O-01（按当前筛选平台判断安装按钮）。`next: work repair`。
- 2026-12-26 · `stage: work` (repair round 1) · `plan_id: PLAN-1465` · `commit: 7a1f7b2c5a` · `outcome: execution_done` · 修复 F-01、F-02 全部 4 项及 O-01，补充 V-03.6 回归测试与 `.nav-lang`/平台级安装按钮 E2E 断言。复验结果：V-03 6/6 PASS (0.085s, max 0.012s)；V-01 `bun run build` PASS；V-02 `acs-capabilities.spec.ts` 4/4 PASS (8.9s, max 2.4s <= 10.000s) 及 `os-ai-introduction.spec.ts` + `apps-introduction.spec.ts` 28/28 PASS。`next: focused re-review`。
- 2026-12-26 · `stage: review` · `review_scope: final` · `plan_id: PLAN-1465` · `reviewed_commit: 7a1f7b2c5a0c1deb925085d03981710879c1d04e` · `outcome: pass` · 独立复核确认 F-01、F-02 四项及 O-01 全部关闭（V-03 6/6 PASS 70.62ms；V-02 ACS 4/4 PASS 9.5s，均 <= 2.6s），SD-01 冻结无误。正式复审记录见 [docs/reviews/plan-1465.md](../../reviews/plan-1465.md)。`next: merge`。
- 2026-12-26 · `stage: merge` · `plan_id: PLAN-1465` · `outcome: pass` · 变基至 `master@45de08714c`（`range-diff` 3/3 精确等价：`a279835520->345f157b95`, `7a1f7b2c5a->a8dc10d4d7`, `6483e34c8a->88e885ce0c`），复验 V-03 6/6 PASS (0.082s)，`--ff-only` 落地 `master`。发布报告 [docs/reports/plan-1465.md](../../reports/plan-1465.md)，移入 `docs/plans/archive/` 并清理 `lang-1465` 工作树。

## 10. 待澄清事项

官网维护者在 T-01 固定构建可取的版本化快照路径。开发夹具与正式输入分开，禁止构建时隐式读取某个开发者的兄弟检出。
