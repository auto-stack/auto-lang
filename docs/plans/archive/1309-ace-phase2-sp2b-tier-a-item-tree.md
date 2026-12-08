# PLAN-1309: ACE Phase 2 (`SP2-B`) — `ace-core` Tier A 声明骨架扫描器（`ModuleItemTree`）与增量符号索引

- **关联设计**: [Design 76 §3.2 / §3.4](../design/76-ace-demand-driven-streaming-pipeline.md)
- **实施路线**: [ACE 三阶段路线 Phase 2 SP2-B](../design/strategy/ace-demand-driven-streaming-roadmap.md)
- **上游基线**: `auto-lang/master`（`PLAN-1308` `b3d0602733`）
- **状态**: `completed`
- **日期**: 2026-12-08

## 1. 目标与范围

在 `ace-core` 构建按模块按需触发的 **Tier A 浅层声明骨架扫描器与增量跨模块导出索引**，彻底解除“未进入执行路径也要解析/检查全包函数体与上百个 handler 体”的前置约束：

1. **`item_tree.rs` 注释/字符串/`f"..."` 感知的括号平衡扫描器**：
   - 仅解析顶层 `use` / `pub use` / `fn` 头 / `type` 头（含字段与方法头）/ `enum` / `spec` / `ext` 头 / `const` / `var` / `style` / `store` / `widget` / `node` 声明骨架；
   - 遇到函数体、`model`、`msg`、`view`、以及 `on { .Msg[(params)] -> { ... } }` 单个 handler 体时，保留 `(LocalSpan, ContentHash)` 切片而不解析内部语句（确保严格感知 `//`、`/* */`、`"..."`、`f"...${...}..."` 与字符字面量）；
   - 同模块顶层重名声明（`fn`/`type`/`enum`/`spec`/`store`/`widget`/`node`/`const`/`var`/`style`）给出确定性 `source.redefinition` 诊断。
2. **行号保真的未触达 handler 桩化（`stub_untouched_handlers`）**：
   - 将未命中 `keep_handlers` 的 `{ ... }` handler 体就地替换为空块 `{...同换行符数...}`，在保留精确源码行号的同时为 `SP2-C` 按需编译闭环提供零冗余脱糖底座。
3. **顺序无关的增量包索引（`IncrementalPackageIndex`：`ExportMap` + `ExtIndex` + `NegativeDep`）**：
   - `register_source` 不触发解析；`ensure_module_scanned` 与 `resolve_symbol` 只扫描被触达模块；
   - `resolve_ext_method` 对候选模块集合做规范排序后按需扫描，保障 `G-ORD` 严格顺序无关；
   - 记录负依赖（`MissingSymbol` / `MissingModule` / `MissingExtMethod`），并在 `update_source` 时产出 `ModuleUpdateDiff`（只重扫变更模块、精准判定纯函数体改动 `exports_changed == false` 以及使失效的负依赖集合）。

## 2. 验收清单

- [x] [item_tree.rs](../../experimental/ace/crates/core/src/source/item_tree.rs)（零新增 crate 依赖、零 `unsafe`）8 组单元测试与真实 `auto-edit` 大文件（`editor_store.at` + `app.at`）语料扫描全绿（8/8 PASS，耗时 `0.02s`）。
- [x] `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-core --lib item_tree` 全套通过（8/8 PASS，改动文件零新增警告）。
- [x] `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --lib` 全套通过（57/57 PASS，无回归）。
- [x] 归档计划并 `--no-ff` 合入 `auto-lang/master`，同步更新路线文档 `SP2-B` 进度。
