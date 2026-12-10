# PLAN-1323 正式评审

2026-12-10 · `plan_revision: 1` · `review_scope: final` · `outcome: needs_fix`

评审由 Codex 在本会话执行。评审者参与过实施，故本记录用于签发问题和未通过裁决，独立交付签发尚待后续复审。

## 冻结基线

| 仓库 | Plan 基线 | reviewed_commit |
| --- | --- | --- |
| auto-lang · `plan-1323-dev` | `d6aa2f1bdf4c461416aaa6fddf1ed130608dbad0`，同 `f81dae3668` 的实现 | `efe782b21374dbc591b310016403933824c9560f`，实现截至 `d054df298a` |
| auto-ui · `codex/plan-1323-editor-host` | `d50a3ac340f99f215f1faf78b2db3511a38866a1` | `37b6c206d801f249129697bea2018444cb801aad` |

语言工作树 `C:/Users/zhaop/.codex/worktrees/lang-1323/auto-lang` 干净。AutoUI 专用工作树在评审前已从登记中移除，分支和提交仍可核验，使用 Git 对象读取冻结差异。原始实窗依赖为 auto-edit `b46d850`、auto-web `60ff12f`、auto-down `6cdc263`。评审合同为冻结提交中的 [Plan 第 5–8 节](../plans/1323-a2r-editor-host-and-a2py-catalog.md#5-详细设计)。两仓主分支均已前移，最终联合候选须对当时的主分支和依赖重新验证。

## 验收核对

| 验收 | 可核验结果 | 限制 |
| --- | --- | --- |
| AC-01 · A2R 编辑器宿主 | `SemanticView` 按目录和 capability 准入，Rust 模块通过 `a2r.widget.bind.v1` 接入 AutoUI。原始 merged 探针实际派发一次 Rust handler，执行编辑器写入和读回，得到 `中文🦉`，无错误。 | 复用已录制实机证据。本次未在现行主分支联合候选上重跑。 |
| AC-02 · A2PY 平台目录 | 原始单元 5 通过。覆盖实际 port 的签名和 Python 运行时，并对八个依赖 foreign view table 的操作断言具名拒绝。较早固定组中，修正后的 A2PY 目录用例通过。 | A2PY 的单项验收成立，完整必跑组仍有失败。 |
| AC-03 · 真实 auto-edit merged | 复核原实窗、渲染快照和 stdout。启动路径为 `package / merged`，进程内后端，Rust DLL 已生成并加载，编辑器和文件菜单均已绘制。 | 冷启动用时约 6 分 30 秒，使用原冻结联合身份。 |

SD-01 涉及事件模块接入现有 widget host，SD-02 涉及已有 A2PY 平台能力的覆盖口径。本轮未冻结可发布的规范增量或 Design/Roadmap 更新。修复后复审应逐项核对宿主流程的当前规范和 A2PY 测试边界。

## 失败归因与交付裁决

| 编号 | 失败、复验与影响 | 通过条件 |
| --- | --- | --- |
| F-1323-01 · 阻断 · Web Rust 源码边界 | `boundaries::source_face_no_forbidden_references` 检查 `crates/a2x-rust/src/web_lib.rs`，实际发现 `a2r_std`。本计划未修改该文件或守卫。在原基线 checkout 用守卫的同目录及同字符串列表重放，146 个 Rust 文件中命中 1 个。现有 PLAN-1322 固定组的 Rust 守卫也报同一错误。 | 明确 Web Rust 生成运行时的正式边界并修复，保留守卫和真实代码发射断言，原用例重跑通过。 |
| F-1323-02 · 阻断 · PLAN-981 包计算路径 | `plan981_age_package_a2r` 4 项和 `plan981_rust_public` 3 项经 `SemanticView::from_checked` 进入 `lower_program`。共同首错为隐藏视图函数 `sf_p3_appm4_main___age_p_hidden_widget_view_0_0` 的 `ListNew` 被标量面拒绝，尚未执行生成产物。PLAN-1322 的独立完整组逐项复现同名同首错。auto-edit 实窗验收使用另一个入口 `assemble_event_program_module`。 | 修复包入口与受检隐藏视图的边界，原有 7 项以原始输入和真实 Rust 执行 oracle 通过。 |
| F-1323-03 · 阻断 · 每日测试内编译 | 计划更改了 `crates/a2x-rust/tests/plan1074_event_module.rs` 中 `a2r_dyn_share_list_push_object_ctor_and_display_compile_with_rustc` 的输入和断言。该用例无 ignore，`ace-a2x` 的 `--tests` 会执行用例内的 `Command::new("rustc") --emit=metadata`。这条编译调用在基线已存在，本计划改动后的用例仍进入每日组。 | 保存原编译验证，在独立构建或显式集成腿执行。每日组使用已准备产物或只检查源码降阶，保持原行为断言与新动态属性断言。 |

这 8 项固定组失败与 auto-edit 实机启动证据相容，且完整固定组是合并门禁。当前未达到合并条件。复审通过后合并阶段仍须用冻结的当期联合候选跑完整受影响组和必要的 AutoUI 消费者验证。当前保留开发分支、工作树及验证材料。

## 评审执行记录

| 实际范围 | 结果 | 准备 | 发现 | 执行 | 清理 | 总墙钟 |
| --- | --- | --- | --- | --- | --- | --- |
| 原基线的同规则源码守卫重放（Python，精确提取 Rust 守卫列表） | 146 文件，1 处命中 | 未单列 | 未单列 | 1.715 秒 | 不适用 | 工具墙钟 2.160 秒 |
| 两仓冻结差异及 `git diff --check` | 通过 | 不适用 | 不适用 | 工具墙钟不足 1 秒／仓 | 不适用 | 各不足 1 秒 |
| 历史正式 `ace-a2x` 收据，PLAN-1323 文本修复版本 | 663 通过、8 失败、15 跳过，复用 | Debug 43.756 秒 | 见原收据 | 126.293 秒 | 未单列 | 未单列 |
| 历史明确构建腿 `plan1074_event_module --include-ignored` | 8 通过，复用 | 21.330 秒 | 未单列 | 0.770 秒 | 未单列 | 未单列 |

历史固定组的新增编辑器检查用时 0.102 秒、标题检查 0.100 秒、A2PY 目录检查 0.050 秒。最终修改的 `i64` 构建腿及动态属性构建腿只保留了整组执行时间，正式复审须补其独立计时。原 8 项固定组收据见 `D:/autostack/plan-artifacts/plan-1323/fixed-ace-a2x-title/0/run.stdout`，交叉收据见 `D:/autostack/plan-artifacts/plan-1322/fixed-current/0/run.stdout`。
\n
在原基线和评审提交间核对了包前端、隐藏视图生成、两个 PLAN-981 用例源文件，以及共同标量降阶入口，均未变化。记录见同目录的 baseline-path-identity.log。原基线上的七项 Rust 原生重放在本轮未运行。21:12–21:22 期间，PLAN-1322 与 PLAN-1326 先后占用 Cargo 和 rustc，评审未启动另一轮准备或完整组。以上两份独立固定组的实际关闭诊断与源码等价核验足以判定门禁仍失败。完整门禁和最终联合候选回归在修复后执行。