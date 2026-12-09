# PLAN-1308: ACE Phase 2 (`SP2-A`) — `av-core` `ProgramSnapshot` `CompileLazy` 桩与追加式 `GlobalTable`

- **关联设计**: [Design 76 §3.4 / §4.2](../design/76-ace-demand-driven-streaming-pipeline.md)
- **实施路线**: [ACE 三阶段路线 Phase 2 SP2-A](../design/strategy/ace-demand-driven-streaming-roadmap.md)
- **上游基线**: `auto-lang/master`（`PLAN-1305` `f14a6e06e4`）
- **状态**: `completed`
- **日期**: 2026-12-08

## 1. 目标与范围

为 `ace-av-core` 提供 `CompileLazy` 运行时接缝，使 [ProgramSnapshot](../../experimental/ace/crates/av-core/src/program_snapshot.rs) 不再强求启动前把整包函数表和全局表彻底冻结：

1. **安全追加式稳定槽表（`AppendOnlySlots<T>`，零 `unsafe`）**：
   - 分块指数容量的仅追加向量，早先分配的 `Arc<FunctionCode>` / `MirGlobal` / `SpanSegments` 借用在后续 `CompileLazy` 扩槽期间始终有效、绝不移动。
2. **延迟绑定目标与编译回调契约（`BindingTarget` / `LazyCompileHook`）**：
   - `ProgramSnapshot::link_lazy` 支持将已知入口或引用挂为 `BindingTarget::Lazy(LazyUnitId)`；
   - 执行路径遇到未实现入口（`resolve_or_compile_entry`）或 `MirInstr::Call` / `CreateClosure` 命中 `Lazy` 槽时，调用宿主注入的 `LazyCompileHook::compile_unit`，实现**真按需（CompileLazy）**单函数/小批次装载，并对未触达分支保持零编译。
3. **事务性语义准入防线（不放松 I-2）**：
   - 新装载单元必须经过 `admit_unit_mir` 或 `verify_abc`（产生 `Arc<FunctionCode>`），且链接接缝在**提交任何状态之前**完整校验：
     - Owner 匹配（`B2-C01`，拒绝外来模块单元）；
     - 单函数包装及无重名冲突；
     - `collections_family` 兼容性；
     - `call-site` / `LazyStub` 期望的签名（`FnSig`）与闭包环境布局（`env`）；
     - `new_globals` 与既有 `global_types`、不可变/只读 `host_inputs` 契约以及 `GlobalGet`/`GlobalTake`/`GlobalSet` 槽类型一致性；
     - B2-C02 调用闭包检查（拒绝调用 `Unbound` 导入）与重入编译拒止（`av.lazy.reentrant`）。
   - 任何校验失败或 hook 错误整体回滚，**绝不破坏**运行中的 `cells`、签名表与既有绑定。
4. **追加式 `GlobalTable` 与事务回滚对齐**：
   - 惰性编译的单元可声明 `new_globals` 并附带默认初始值；
   - `with_global_transaction` / `preview_global_update` / `reset_global_cells` / `restore_global_cells` / `validate_store_cell` 与追加式全局表长度保持严格同步（回滚保留槽位并复位默认值）。
5. **观测面（为 `SP2-D` `G-DEMAND` 与 `G-ORD` 门禁奠基）**：
   - 暴露 `is_materialized`、`lazy_compile_count`、`materialized_lazy_names`、`total_code_count`、`total_globals_count`。

## 2. 验收清单

- [x] 新增 [lazy.rs](../../experimental/ace/crates/av-core/src/program_snapshot/lazy.rs)（零 `unsafe`），包含 `AppendOnlySlots`、按需触发、传递发现、追加全局表与回滚、闭包 env 校验、安全拒止与 `G-ORD` 顺序无关 8 组单元测试全绿（`program_snapshot::lazy::tests` 8/8 PASS）。
- [x] `cargo test --manifest-path Cargo.toml -p ace-av-core` 全套通过：**196/196 PASS**（单元测试 127/127 + 集成测试 `dynamic` 55/55、`foreign_resources` 11/11、`p982_config_super_put` 2/2、`p982_console_stdin_contract` 1/1），改动文件零新增编译警告。
- [x] `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --lib` 全套通过：**57/57 PASS**，无回归。
- [x] 归档计划并 `--no-ff` 合入 `auto-lang/master`，同步更新路线文档 `SP2-A` 进度。
