---
plan_id: PLAN-1240
status: archived
feature_name: ace-auto-gen-uk10-migration
author:
  - antigravity
created_at: 2026-12-05
updated_at: 2026-12-05

supersedes_spec_components: []
new_spec_components:
  - auto_lang_ace_host::template
  - auto-gen/ace-migration
touched_goals: []

affects:
  - ace-migration/m2-man-gen
current_step: 6
total_steps: 6
---

# [PLAN-1240] Revive & Migrate `auto-gen` (`autodbc` / `autodcm`, UK-10) to Public ACE Host

## 变更摘要

为 `D:/autostack/auto-gen`（`UK-10`，`crates/auto-gen`、`crates/autodbc`、`crates/autodcm`）立项并实施向公开 ACE 宿主的全面迁移：
1. 在 `auto-lang-ace-host` 新增公开零回退模板求值桥 `pub mod template`（`eval_template`），将翻转后的 Auto 模板编译运行在 ACE AV（`SourceProfile::Auto` + `ConsoleCapture`），零 `auto_lang::interp::Interpreter` / `AutoInterpreter` 回退；
2. 迁移 `D:/autostack/auto-gen` 根工作区与 `crates/auto-gen`：彻底移除旧 `auto-lang` 依赖（`Cargo.toml` / `Cargo.lock` 零残留），切换至 `auto-lang-core` + `auto-lang-ace-host` + `auto-val` + `auto-atom`，并实现失败保旧的原子生成 `try_gen()`；
3. 复活并迁移 `crates/autodbc` 与 `crates/autodcm` 进入 `[workspace] members`：清理 2024 年失效 `gpui`/`auto-ui` 存根，更新 `autoval -> auto_val` API，迁离旧 `autolang::eval_template`/`Universe`/`interpret` 至 `auto-gen` ACE 公开宿主与 `clap` CLI，并提供真实 `.dbc`/`.cdd` 模板端到端与负控测试；
4. 收口更新 `docs/specs/ace-migration/m2-man-gen.md` 与 `ab-obligations.tsv` SHA-16 锚点，独立复审并合入双仓 `master`，归档计划并在 `PLAN-984` 闭环审计脚本关闭 `UK-10`。

## 目标

- **关闭 `UK-10`**：`D:/autostack/auto-gen` 全仓（`auto-gen` / `autodbc` / `autodcm`）编译测试全绿，零旧 `auto-lang` 依赖，所有模板渲染通过公开 ACE 宿主 `auto_lang_ace_host::template::eval_template`（`engine="av"`, `legacy_dispatches=0`）。
- **事务保旧（fail-closed）**：任意模板语法错、未绑定变量、不合法绑定名或运行时错误均返回结构化诊断并逐字节保留既有输出文件。

## 执行步骤

- [✅] **T-01**: 分配 `PLAN-1240`（`auto-lang@d3815e12eb`）并建组 worktree `D:/autostack/.wt/lang-1240/{auto-lang, auto-gen, auto-down}` 与 `D:/autostack/plan-artifacts/plan-1240/`
- [✅] **T-02**: `auto-lang-ace-host` 实现公开 `template` 模块（`crates/auto-lang-ace-host/src/template.rs`，支持 `List<T>` / 稀疏 `List<Obj>` 架构统一 / 大列表 `__tpl_el_*` 与 `__tpl_list_*` 辅助函数拆分 / 自定义 `note` 与负控）；`cargo test -p auto-lang-ace-host --lib` 6/6 PASS（0.18s）
- [✅] **T-03**: 迁移 `auto-gen` 根工作区与 `crates/auto-gen` 至 `auto-lang-ace-host::template`（`AutoGen::try_gen` 失败逐字节保旧）
- [✅] **T-04**: 复活并迁移 `crates/autodbc` 与 `crates/autodcm`（`auto_val`、`gen.rs`、`clap` CLI、真实 `CanIf_*`/`Dcm_*` `.at.*` 模板、修复 `Display` 无限递归与 `common_prefix` 边界）
- [✅] **T-05**: 全量编译测试、CLI 实跑与零 legacy 依赖审计：
  - `cargo test --workspace`（`auto-gen`）：**22/22 PASS**（`auto_gen` 6/6、`autodbc` 2/2 含真实 `assets/t1n.dbc`、`autodcm` 14/14 含真实 `assets/sample.cdd`，workspace 0 警告）
  - `autodbc.exe parse/gen`（41 msgs / 375 signals）与 `autodcm.exe parse/gen`（`sample.cdd`）均退出 0，`engine=av legacy_dispatches=0 files=2`
  - `cargo metadata --format-version 1`：`total_pkgs=563`, `legacy_auto_lang_present=False`, `ace_host_present=True`；`Select-String` 源码零 `autolang`/`Interpreter::with_scope`/`AutoInterpreter`/`gpui`/`DynaApp`
- [✅] **T-06**: 更新 `docs/specs/ace-migration/m2-man-gen.md`（SHA-16=`e57762fb0e3868e6`）与 `ab-obligations.tsv`（7 行重钉，`obligation_ledger` **8/8 PASS**）；独立复审（`f8856bd7`）`PASS`；双仓合入 `master`（`auto-gen@da14682`、`auto-lang@12ef9bca03` → `b855ec61ca`），归档计划并关闭 `UK-10`。

## 复审记录

- **独立复审子代理**（`f8856bd7-2cd8-413e-b441-5c7ab3533c49`，2026-12-05）：Verdict = **`PASS`**，无阻断缺陷。确认：
  1. `auto-lang-ace-host::template` 无内部 ACE 类型泄漏、无 legacy `Interpreter`/`AutoInterpreter` 回退；
  2. `auto-gen` 工作区 3 个 crate 全部纳入 `[workspace] members`，依赖图零 `"auto-lang"`，源码零 `autolang`/`gpui`/`DynaApp`；
  3. `AutoGen::try_gen`、`autodbc::gen::gen_code_in`、`autodcm::gen::gen_code_in` 均先全量内存渲染再写盘，负控验证失败逐字节保旧；
  4. `m2-man-gen.md` 与 `ab-obligations.tsv` SHA-16 锚点一致（`e57762fb0e3868e6`）。
