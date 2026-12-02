---
plan_id: PLAN-1187
status: drafting
feature_name: ace-a2r-graphics-host-lane
author: []
created_at: 2026-12-02
updated_at: 2026-12-02
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [ace-a2r, age-graphics]
current_step: 0
total_steps: 6
---

# [PLAN-1187] ACE A2R Graphics Host Lane (MAP/ASSET/PBR/CLIP)

## 变更摘要

Split D-1103-03 out of PLAN-1103: deliver the A2R AGE graphics host/guest lane
and the four capability player arms/oracles. See design 71.

## 目标

- HostAlgorithm 16 op 全部可发射（含端口 record 与必要字符串参数）。
- A2R 组件事件模块导出 graphics hook 与 camera 入口。
- A2R tilemap/scene guest 提供 camera/map_files/tick/update_module 等价语义。
- `age-map-player`/`age-scene-player --a2r-load` 跑 Plan 099–102 原 oracle 与负控。

## 架构方案

见 `docs/design/71-a2r-graphics-host-lane.md`：A2R world/asset 模块静态状态 +
host-table 服务调用；guest 复用 `AgeSession` 业务，图形 hook 走 A2R 导出。

## 需求分析与背景调查

- 基础面已随 PLAN-1103 落地（auto-lang `da89db4ad4`/`d81d0aacd2`/`10fe3bea0b`、
  auto-ui `206a9b5d`/`449b635b`）：HostAlgorithm lowering、`a2x_age_host_call`、端口
  record、CPU `query2d.sweep` 对拍、`a2r.hook.v1` 导出与 `A2rAssetGuest::call_hook`。
  本计划的 T-01/T-02 部分消费这些基础，不重复实现。
- 仍缺：camera 导出/求值、map_files admission、tick/update_module、玩家臂。
- AC 参考：`AcAssetGuest` 的 camera/map_files/tick/candidate；A2C `acmod` hook。

## 详细设计

1. `RExpr::AgeHost` 覆盖 16 op；str 参数编码与结果字段。
2. `assemble_event_program_module_with_exports` 发 hook/camera 包装。
3. `A2rAssetModule::build_with_exports` + `A2rAssetGuest` guest 方法。
4. tilemap/scene A2R prepare/mount/tick/stop 分支。
5. players `--a2r-load` 与报告 backend=a2r。
6. Plan 099–102 oracle + 负控 A2R 实跑。

## 测试设计

- a2x-rust host-lane 单测/CPU 对拍（已有 sweep 基线，扩 segment/input/render2d）。
- `age-map-player --a2r-load` MAP oracle；`age-scene-player --a2r-load` ASSET/PBR/CLIP。
- 负控：错模块、坏资源、stale generation、tick budget。

## 验收标准

- 四能力原 oracle 在 A2R 真窗口/GPU 全绿，报告 backend=a2r。
- 无 AC 结果冒充；未支持 op 具名拒。
- 更新 m2-age §A2R graphics host lane 与 IF-AGE-GFX-A2R/{MAP,ASSET,PBR,CLIP}。

## 执行步骤

- [ ] T-01 16 op lowering + record/str 通道
- [ ] T-02 hook/camera exports + build_with_exports
- [ ] T-03 A2rAssetGuest camera/map_files/tick/update_module
- [ ] T-04 tilemap/scene A2R prepare/mount/tick/stop
- [ ] T-05 players --a2r-load + 报告
- [ ] T-06 Plan 099–102 oracle/负控实跑与证据

## 复审记录

## 待澄清事项

- A2R 无 candidate/root：`update_module` 恢复语义采用模块重建还是 named 部分支持，执行时裁定。
