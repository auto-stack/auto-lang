# PLAN-1305: ACE Phase 1 (`SP1-A` + `SP1-B`) — `WidgetProgram` 去冗余编码与 `ManagedStore` 持久化缓存

- **关联设计**: [Design 76 §4.1](../../design/76-ace-demand-driven-streaming-pipeline.md#41-产物缓存与-widgetprogram-持久化衔接-managedstore) · [Design 40](../../design/40-compiler-artifacts-and-cache-lifecycle.md)
- **实施路线**: [ACE 按需/增量/流式路线 Phase 1](../../design/strategy/ace-demand-driven-streaming-roadmap.md#2-phase-1持久化缓存止血与-functioncode-复用闭环短期)
- **状态**: `archived`
- **日期**: 2026-12-08

## 1. 目标

1. **`SP1-A` 去冗余编码往返**：
   - 在 `ace-av-core` 提供 `admit_unit_mir(unit: MirModule, expected_owner: &OwnerScope) -> Result<LoadedModule, AbcAdmissionError>`，严格执行与 `verify_abc` 等价的完整语义与 MIR 校验、profile/version 校验、owner 重钉及 closure 检查（守住 I-2），仅跳过内存内刚降低完就 `encode_abc` 再 `decode_abc` 的无效字节往返。
   - 改造 `WidgetProgram::prepare` 使用 `admit_unit_mir`，并为 `WidgetProgram` 显式持有 `init_names: Vec<String>`。
2. **`SP1-B` `ManagedStore` 持久化缓存**：
   - 新增 `experimental/ace/crates/av/src/age_package/live_session/cache.rs`，提供 `WidgetCacheStore`、`WidgetCacheStats`、`compute_widget_package_cache_key`、`WidgetProgram::save_to_cache`、`WidgetProgram::restore_from_cache` 与 `WidgetProgram::restore_from_cache_or_miss`。
   - 每个函数单元独立编码 ABC 并按 `(producer, owner, unit, body-sig, abc-codec, cache-ver)` 去重检查后通过 `ManagedStore::put_artifact_batch` 单事务批量落盘；包清单通过 `RefKind::RequiredData` 边关联各单元 `artifact_id` 并附带 `extra_meta`。
   - 恢复路径对每个恢复单元执行 `WireCodec::LegacyAbc.admit_bytes`（完整 `decode_abc` + `verify_abc` 重验）并运行 `ProgramSnapshot::link_with_host_inputs` 链接校验，任何篡改或损坏均 fail-closed 拒绝。

## 2. 涉及文件

- `experimental/ace/crates/av-core/src/abc_verify.rs`
- `experimental/ace/crates/av-core/src/lib.rs`
- `experimental/ace/crates/av/src/age_package/live_session.rs`
- `experimental/ace/crates/av/src/age_package/live_session/children.rs`
- `experimental/ace/crates/av/src/age_package/live_session/watch.rs`
- `experimental/ace/crates/av/src/age_package/live_session/cache.rs`（新增）

## 3. 验收清单

- [x] `admit_unit_mir` 拒绝非 `is_unit` / 未知 profile / 坏 MIR，合法单元通过 `FunctionCode::admit_unit`。
- [x] `WidgetProgram::prepare` 不再在热编译路径执行无意义的内存 `encode -> decode` 往返，既有包运行行为完全一致。
- [x] 多模块含子组件与 `store` 的 `WidgetProgram` 完成 `save_to_cache` → `restore_from_cache` → `mount` → 事件派发 → `package_view`，状态与视图与冷编译全同。
- [x] 单字符源码变更触发精确清单 miss 并按单元复用未变 ABC（`units_reused > 0`）。
- [x] 篡改磁盘 ABC chunk 时 `restore_from_cache` 报错拒绝、`restore_from_cache_or_miss` 安全返回 `None`。
- [x] `cargo test -p ace-av-core` 与 `cargo test -p ace-av --lib age_package::live_session` 全绿且新增文件零 warning。

## 4. 验收测试实录（2026-12-08）

- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av-core`：`116` unit + `55` + `11` + `2` + `1` = `185 passed, 0 failed`。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --lib age_package::live_session`：`24 passed, 0 failed`（含新增 3 项单元/缓存往返/失效与篡改拒绝测试），`cache.rs` 与 `live_session.rs` 零新增 warning。
