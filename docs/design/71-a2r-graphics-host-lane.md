# 71 — A2R Graphics Host Lane and Component Guest

- Status: accepted design (PLAN-1187; split out of PLAN-1103 D-1103-03)
- Date: 2026-12-02
- Related: PLAN-1103, PLAN-099..102, `age_resources` AGE gfx table

## Problem

PLAN-1103 delivers Gallery and mixed Showcase on the A2R generated-world lane.
The four capability players (MAP/ASSET/PBR/CLIP) additionally need the AGE
graphics service lane:

- HostAlgorithm ops (`age.query2d.*`, `age.input.*`, `age.tick.dt.v1`,
  `age.row.*`, `age.render2d.*`) must lower to host-table calls with port
  record results.
- The component event module must export a graphics hook and camera entries.
- The tilemap/scene guest must provide `camera`, `map_files`, `tick`, and
  `update_module` semantics equivalent to `AcAssetGuest` (state-root and
  candidate/revison paths).

A2R already emits host calls and port records (PLAN-1103 work): `RExpr::AgeHost`,
`a2x_age_host_call`, typed getters, `A2rHostFrame` args[8]/results[32], and a
`query2d.sweep` CPU oracle. Missing is the component/module guest layer.

## Decision

Split the capability lane into PLAN-1187. PLAN-1103 remains the Gallery and
Showcase delivery and may archive with the four capability rows explicitly
deferred; PLAN-1187 owns the graphics host/guest architecture and the four
capability oracles.

## Design

1. `a2x-rust` keeps HostAlgorithm lowering; extend `AgeHostCall` to all 16 ops
   and string arguments where required.
2. `assemble_event_program_module_with_exports` exports:
   - `a2r.hook.v1` (argument-free graphics hook);
   - `a2r.camera.<name>.v1` (camera evaluation entries);
   - per-tick state remains module statics (no candidate root on A2R).
3. `A2rAssetGuest` gains:
   - `call_hook`, `camera(name)` by export;
   - `map_files(path)` via `TileMapFiles::load(root,path)`;
   - `tick` that calls the hook and advances a generation counter.
4. `PreparedTileMap::prepare_a2r` uses the same `AgeSession` business and
   A2R graphics guest; projection uses camera exports.
5. `age-map-player`/`age-scene-player` add `--a2r-load`; run Plan 099–102
   oracles with A2R backend and named negatives.

## Boundaries

- No fabricated host behavior: unsupported ops remain named rejections.
- A2R state is per-DLL static; document differences from AC candidate/revision
  semantics (update_module recovery may require module rebuild).
