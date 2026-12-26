# OS 与 AI 介绍

> Status: active · 来源：PLAN-719 r2 · 技术栈：VitePress + Vue 3。

## 理念与现状

LaOS（Language as OS）是用 Auto 组织系统部件、适配不同生态与统一对外接口的实现理念。OS over OS 是它当前的产品视角：虚拟桌面与宿主桌面并行。AI + Lang + OS 是面向人的知识管理、工作生活的长期方向，三者连续而非互相替代。

宿主虚拟桌面是当前主要形态；复用现有内核形成独立 Linux/OpenHarmony 系统是未来方向；自有内核、语言底座自实现 native 是更长期研究。当前 Auto/Rust/生成代码与既有系统设施共同组成实现基础。接口与 UI 一致性是逐项实现和验证的目标，不作全平台兼容或像素全等承诺。

`auto-lang` 负责语言与框架，`auto-os` 负责桌面表面、应用组装与产品集成。桌面 Shell、AutoShell 命令接口、AutoTerm 终端基础设施分别说明。应用实际执行按声明与集成路径判断，编译壳不等同于全部 VM 应用已迁移。

AI 按应用/用户界面、Agent 工具、共享客户端、aaid 模型服务、提供商分层，配置服务支撑相关设置。模型通信和资源协调与命令/文件工具执行职责分开。已有模型接入和开发工具不写成完整个人知识体系或跨应用长期协作已交付。

## 页面职责与作者源

- `/os`：直接展示当前桌面六图、窗口/工作区、应用/Kanban、共享设置/配置图与宿主边界，再衔接理念、系统组成、三种形态、进展和长期方向。
- `/ai`：共享 AI 的原因、职责分层、已有接入、边界与长期方向。
- `/autoos/`：同语言兼容入口，canonical 指向 `/os`、noindex；保留已有 hash，默认定位 `#desktop-showcase`。无 JS 时提供主页面链接，不维护第二份正文。
- `/ui-desktop`：已有 Vue、VM/iced 和编译路径，各路径与平台覆盖分别说明。
- 首页仅 OS/AI 卡片摘要，v0.5 仅同步相关分层/现状/未来路线，其他发布材料保全。
- 两篇历史/展望长文：`/articles/autoos-history` 与 `/articles/auto-ai-history`。以上均有 `/zh` 镜像。

概括和架构层名由 `theme/data/os-ai-introduction.ts` 同源双语组织，`IntroductionFrame.vue` 及 OS/AI 包装组件呈现。正文使用作者维护的 Markdown，采用 VitePress 默认阅读布局，SSG 与 local search 可索引。头部是正文概要，不能成为第二套相矛盾的状态来源。

架构图显著标为关系示意，必须呈现宿主/内核及渲染/合成层，不作为真实运行输出。状态用文字表达并标资料时点；取消无依据的数字墙、无限模型与伪运行示例。真实桌面截图仍按 PLAN-720 的原图、捕获日、递进、放大与小组件前提契约展示。

## 历史文章与来源

四份文章用默认文档阅读宽度、H2/H3、目录与锚点。对应总览提供入口，文章返回总览、两文互链、语言切换保留主题。

叙事解释当时的问题、改变的原因、实现与证据、现状和未来，不以口号或日期清单代替解释。关键历史节点附近引用项目设计/提交/归档计划；注明资料截止日，区分历史验证与当前回归。不得把移动/归档日期当功能诞生日，把历史注释当当前架构，把编排阶段数当 Agent 数，把会话压缩当个人长期知识库。

公开引用落地时必须可访问且支持附近的主张。本地未发布记录保留在研究报告；网站改用公开等价材料并按该材料实际内容调整说明，记录替换理由，不能借可访问链接掩盖源内容差异。

## 验证

Category A：网站 build 与 scoped website e2e，不跑 Cargo/docs_gen。十二路由覆盖正文、入口、双语切换、目录/SSR/search；五宽度（360/390/768/1024/1440）两主题几何，390/1440 的 48 份真实页面图供人工审读。介绍导航目标至少 44px，表格允许局部滚动，不允许页面级横向溢出。截图前确认实际 URL、locale、非 404 正文，解码可见图片。

来源公开访问核验用 `website/scripts/p719-check-sources.mjs`；几何/图像收据用 `website/scripts/p719-shot.cjs`。证据见 `docs/reports/p719-os-ai-introduction.md`、`p719-public-sources.json` 与截图 manifest。

## 桌面与适配平台口径（PLAN-758 r3，2026-10-11 用户确认）

AutoUI 应用可在 Windows/Linux 上直接原生运行，也可在 Windows/Linux 宿主上的 AutoOS 虚拟桌面中运行。这是两个桌面环境的产品口径；Web、Windows、Linux 为三个适配平台。虚拟桌面继续复用宿主内核/驱动/服务，与独立发行版、OpenHarmony 集成或自有内核的未来路线分别表述。网站当前平台文案同步该口径；截图与自动验证的证据边界仍按各自实际载体标注。

## OS 主页面融合与桌面卡片（PLAN-767）

双语 `/os` 是完整桌面介绍的作者源与阅读入口，主页面直接包含原 AutoOS 专题的实质说明及四张 Kanban/配置历史图，保留与六张 2026-10-01 桌面图不同的来源边界。单一 H1、Markdown H2 目录、SSR/search 和架构/进展/未来区分保持。现行产品入口指向同语言 `/os#desktop-showcase`，历史 AutoOS 地址仅作兼容。

DesktopShowcase 在 OS 与 v0.5 共用六张完整原图，按浅/深桌面、浅/深 Launcher、多窗口游戏、编辑与待办顺序展示为纵向单列卡片：每张图均直接存在且不由 tab 隐藏，图片上方/下方顺序为图片、来源、编号/标题及场景说明。窄屏/宽屏均单列，lazy 图有原始宽高占位。EvidenceImage 的 Enter/Space 放大、原图链接、Esc 返回焦点保持；ScreenshotGallery 在其他场景继续可用。前置的四步骤说明由逐图介绍承接，不再要求读者切换或离页才能看后续场景。

## 网页截图传输（PLAN-769）

六卡保持截图内容、原尺寸/比例与捕获日期，网页图/放大图使用轻量WebP（单图<1MB）；保留PNG原始资产及显式原图下载链接，来源说明中的原图尺寸不表示默认下载PNG。隐藏放大窗口不挂载图片，打开后按需显示压缩图、关闭后卸载；不因提供原图下载而预先请求原图。

## 版本化双语系统能力目录（PLAN-1465 / ACS-16C）

- 双语入口 `/os/capabilities` 与 `/zh/os/capabilities` 从 `/os`、`/zh/os`、`/apps` 与 `/zh/apps` 往返连通，并保留稳定锚点 `#cap-<capability_key>` 及查询参数（`v`、`platform`、`cat`、`cap`）。语言切换保留当前版本、平台、类别与选中能力；历史版本（如 `?v=0.5.0`）直达时保持原版本，不自动替换为最新。
- 构建输入固定于 `website/content/acs-catalog/manifest.json` 及其版本化 `acs.catalog.public/1` 公开快照，由 `website/scripts/prepare-content.js` 调用 `website/scripts/acs-catalog.mjs` 在构建前核验文件 SHA-256、规范 `content_sha256`、版本绑定、九元组唯一性与隐私边界，生成 `.vitepress/theme/data/acs-catalog.generated.ts`。构建绝不隐式读取开发者兄弟检出；任何缺件、版本替换、摘要损坏或私有字段/路径均阻止发布并保留既有有效产物。
- 仅在快照显式声明可用正式制品（`optional_package.available === true`）时展示安装入口；`preview` 与 `host_only` 接口单独标识，不得标成通用支持。页面静态生成可读，浏览时零本机探测。验证入口：`website/tests/acs-catalog-input.test.mjs` 与 `website/tests/acs-capabilities.spec.ts`。
