# PLAN-1323 正式评审

2026-12-10 · `plan_revision: 1` · `review_scope: final` · `outcome: needs_fix`

评审由 Codex 在本会话执行。评审者参与过实施，故本记录用于签发问题和未通过裁决，独立交付签发尚待后续复审。

## 冻结基线

| 仓库 | Plan 基线 | reviewed_commit |
| --- | --- | --- |
| auto-lang · `plan-1323-dev` | `d6aa2f1bdf4c461416aaa6fddf1ed130608dbad0`，同 `f81dae3668` 的实现 | `efe782b21374dbc591b310016403933824c9560f`，实现截至 `d054df298a` |
| auto-ui · `codex/plan-1323-editor-host` | `d50a3ac340f99f215f1faf78b2db3511a38866a1` | `37b6c206d801f249129697bea2018444cb801aad` |

语言工作树 `C:/Users/zhaop/.codex/worktrees/lang-1323/auto-lang` 干净。AutoUI 专用工作树在评审前已从登记中移除，分支和提交仍可核验，使用 Git 对象读取冻结差异。原始实窗依赖为 auto-edit `b46d850`、auto-web `60ff12f`、auto-down `6cdc263`。评审合同为冻结提交中的 [Plan 第 5–8 节](../plans/archive/1323-a2r-editor-host-and-a2py-catalog.md#5-详细设计)。两仓主分支均已前移，最终联合候选须对当时的主分支和依赖重新验证。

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

在原基线和评审提交间核对了包前端、隐藏视图生成、两个 PLAN-981 用例源文件，以及共同标量降阶入口，均未变化。记录见同目录的 baseline-path-identity.log。原基线上的七项 Rust 原生重放在本轮未运行。21:12–21:22 期间，PLAN-1322 与 PLAN-1326 先后占用 Cargo 和 rustc，评审未启动另一轮准备或完整组。以上两份独立固定组的实际关闭诊断与源码等价核验足以判定门禁仍失败。完整门禁和最终联合候选回归在修复后执行。

## 最终复审 · 2026-12-10

`plan_revision: 1` · `review_scope: final` · `outcome: pass`。Codex 在同一会话执行单独的复核步骤，核对冻结差异、原失败输入、实际执行和规范，两仓均无另行指派的复审者。

| 仓库 | 联合候选的基面 | 实测提交 |
|---|---|---|
| AutoLang · `plan-1323-dev` | `8b9ec7db9d`，包括 PLAN-1326 的已审动态显示修复 | `7947a766bfb055490c1617f2b15625dce2efcebc` |
| AutoUI · `codex/plan-1323-editor-host` | `316fd7cddc7763c5912802a33a595f9c5ca09b34`，包括 PLAN-179 | `4a6de6674979fc9f5c8cf259e94499d98577af6f` |

计划合同见 [§5–8](../plans/archive/1323-a2r-editor-host-and-a2py-catalog.md#5-详细设计)。同组相对路径依赖为 AutoWeb `60ff12fbaaf1d86a3855f9db62eefcee2edc7c64` 和 AutoDown `6cdc26304a4c5273a33fe8ab7b13cd5729fd8207`。真实源码为 AutoEdit `b46d85067da3876da9e35bf364d0ec35812f61cc`。AutoLang 准备指纹 `d1cf75ff42f0eb21d6e8c1b5a17ed33598bfa01945664c425ac3a6fbd2398554`，固定组配置 `13ca423842d8d3e660dc93a21c093c6f556ea0a0476c74009fe3c429c8b87564`。两仓 Cargo.lock Git blob 分别为 `2b480cf7dcec44b3a6d4b312f20466bf90afb12f`、`7b26eb4a7090b45cb25260fb0ba8c7cbe97a38eb`。

| 验收 | 实际行为和证据 |
|---|---|
| AC-01 · 受检编辑器宿主 | 核对受检能力、生成绑定、host 参数及 AV provider。Windows merged 探针调用 `console.clear`、`editor.set-text` 及 `editor.text`，一次实际 Rust guest dispatch，读回 `中文🦉`，错误数为 0。 |
| AC-02 · A2PY 目录 | `a2py_platform_catalog_covers_ports_and_rejects_foreign_views` 据当前目录检查参数、实际平台 port 发射和纯运行时边界，八项外部 view table 操作继续具名拒绝。CPython 平台运行时及纯程序负控也在固定组通过。 |
| AC-03 · 真实 AutoEdit | `AUTO_UI_ENGINE=a2r`、`AUTO_UI_BACK_TOPOLOGY=merged`，真实包生成 Rust 并加载 DLL。首窗约 295.324 秒。stdout 为 `topology: merged (in-process backend, zero TCP)`。渲染树和像素核对文件树、编辑器、标签、右侧工具栏、文件菜单标签与快捷键。 |

F-1323-01 关闭。Web 发射器可向下游写入 `a2r_std` 字面量，编译器源码标识符和 manifest 依赖仍受查，原源码守卫实际通过 0.121 秒。F-1323-02 关闭。独立标量入口只跳过已识别的包内生成视图，受检调用、闭包、回调和初始化引用保留。四项 `plan981_age_package_a2r` 与三项 `plan981_rust_public` 的原生 Rust oracle 均按原用例执行，分别通过 1.762、1.586、1.291、3.156 秒及 1.140、1.121、2.185 秒。F-1323-03 关闭。每日回归检查实际发射的 handler，包含主线 PLAN-1326 的动态输入和静态整数对照。同时保留显式 Rust 编译和带符号 64 位模型读回。

| 实际命令或范围 | 结果 | 准备 | 发现 | 执行 | 清理 | 总墙钟 |
|---|---|---|---|---|---|---|
| `fixed-tests.py ace-a2x --prepare-only --debug-tools` 后 `--run-prepared` | 672 PASS、0 FAIL、13 条件排除（含显式构建腿） | 51.150 秒，另等资源 47.021 秒 | 20.861 秒 | nextest 进程 106.182 秒 | 未单列 | 已备产物执行 127.839 秒 |
| `plan1074_event_module --run-ignored ignored-only`，动态属性与 str/bool/i64 两条显式编译用例 | 2 PASS，7 未选 | 11.260 秒 | 未单列 | 0.413 秒 | 计入用例 | 13.125 秒 |
| AutoUI `cargo build --locked --offline -j 4 -p auto-ui-tools --bin auto-ui-tool` 与 `auto-ui-runtime --features ace-bridge --lib -E 'test(/ace_a2r_guest::tests/)'` | 8 PASS，1515 未选 | 50.791 秒 | 未单列 | 1.026 秒 | 未单列 | 48.389 秒 |
| Windows 编辑器探针及 AutoEdit 真窗 | Rust Unicode 探针及真实包各通过 | 用同一次候选工具构建 | 不适用 | 探针 2.189 秒，实窗 295.324 秒 | 独立退出 | 见实际进程记录 |

新增或修改的语言用例独立计时为编辑器 import 0.096 秒、标题别名 0.104 秒、动态值引用与静态对照 0.220 秒、A2PY 平台目录 0.078 秒、动态模块 Rust 编译 0.338 秒、i64 DLL 编译和读回 0.413 秒。生成 Rust 的显式编译成本计入用例，日常路径对本计划新改用例只做受检源码降阶。AutoEdit 冷启动属于真实应用验收。Windows 固定组保留原有 Linux/WSL 和专项条件。已对冻结 Rust 差异运行 `git diff --check`，与此前准备记录对照检查编译器告警类别。

规范增量确认 [SD-01 A2R 编辑器宿主](../specs/ace-migration/m2-autoui.md#2026-12-10-plan-1323--受检-a2r-桌面编辑器宿主) 与 [SD-02 A2PY 宿主服务覆盖](../specs/stdlib/design/ace-six-backend-matrix.md#2-l1-系统与宿主服务模块stdlib_sys_files--按需-opt-in-集合)。实际验收覆盖 Windows ACE/A2R merged、编辑器/控制台宿主及目录边界。Windows 安装态与逐应用业务签收在 PLAN-1324，阶段批量回归按 M2 路线执行。允许合入以上冻结代码和规范增量、归档并清理本计划分支与工作树。

Win32 运行态由实际 MCP 渲染树、截图和 `a2rmod.dll` 加载副本确认。生成 Rust 69,800,037 字节，DLL 72,108,032 字节。窗口标题 `Auto UI`。编辑器与文件下拉截图 SHA-256 分别为 `E80BC262149DF3AA832BD85B1C7121278ACDFA684B4FE0AB3E793ADF9FD6C500` 和 `B34E8700098B7F3FF6A64629496807CFEF5485E403FF1B05CDF26D0FDA61D2D4`。
