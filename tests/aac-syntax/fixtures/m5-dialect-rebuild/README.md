# M5 AutoParser Dialect Plugin & Independent Rebuild Fixtures

PLAN-1461 · Spark Linux ARM64 (`auto-lang` `plan-1461-dev`, base `master@7f98e9c2a6`).

This directory contains the isolated declarative manifests, distinguishing corpus
samples, intentional conflict overlays, and verified Parser-028 pure Auto overlay
reader snapshot used by `tests/aac-syntax/examples/m5-dialect-rebuild.rs`.

## Frozen Cross-Repo Provenance

- **Locked generator (unchanged from PLAN-1451)**:
  `auto-parser@c72274ca65aeb6cad5f6ffbe3a600597f8321b4b`
  (`auto-parser 0.1.0 --target aace-frontend`, contract `aace-frontend/v2`,
  codec `v6`, internal page `256`, host page `32768`, max source `524288 B`).
- **Adopted Parser-028 overlay reader**:
  `auto-parser@9413f7411e2f8ffb95b49a1fb9a18924aa696bb9`
  (implementation `939d0eb2e340911c487a1c463c841dfaa7801f45`, review
  `adc59e357df11862dd4b7afc7ee4e96d17ba32bd`).
  - `overlay_reader.at` SHA-256:
    `c153552143cd70c2bd28b9f2cf77df22f05f787cc31862d87e7d13bf167c8d34`
  - Parser-028 does **not** modify `crates/auto-parser-core/src`,
    `crates/auto-parser-dialect/src`, or `crates/auto-parser-cli/src` relative
    to `c72274ca`, and does **not** constitute a second approved generator.
- **Grammar & overlay source digests** (identical across C4 `a62544e3e8`,
  M2 `67eb8bdc2d`, and `master@7f98e9c2a6`):
  - `grammars/auto-source.at`:
    SHA-256 `f5d5b424d6fb98207410b9eab2d0864fd2b5ab8d7f977f0bfdef66fa1a55a988`,
    BLAKE3 `7a105826eb7693c743bfe290c2bac7c1e8edcb1bc0a31e9b7a0fa4bcb7cf5764`
  - `grammars/overlays/auto-file-mode.at`:
    SHA-256 `256f3241b0ee15f899ac2d5e7cfba15d0f97b33971aa48a64e85f34b94d39463`,
    BLAKE3 `f4dda447c4214b3bc8e08522963c71da8e862e6df5f24f4febe137631de2bf83`
  - `grammars/overlays/auto-age.at`:
    SHA-256 `57851d77d36eda0bd4cd0f58c2263b48dc195c186fe97518ac18c8db906d68a9`,
    BLAKE3 `f38f24e90208b6f1d4687c6bd4f1ffbb980b2f3875bd3102afbf05269ba70f6c`
  - `grammars/overlays/auto-ui-component.at`:
    SHA-256 `b953c2489738e3172e73087fe0cda9c7d664af5156b0a32444e08c1a4bc64c24`,
    BLAKE3 `40d396a6cb2035c692291bf64d1e55aba8eb7dfd74a399386041221d8e8d229c`

## Two Trusted Declarative Input Sets

1. **Group 1 (`group1-auto-lifecycle`) — APG1 Base -> APG2 Extended**:
   - `manifests/group1-base-scalar.json`: `scalar` (`profile=scalar`,
     `overlays=[]`, `APG1` container v1, 6,024 B, BLAKE3 `31db029f...`,
     40 rules; used for APG1 -> APG2 cache isolation & rollback alongside 1459's
     A/B pair).
   - `manifests/group1-base-auto-plain.json`: `auto-plain` (`profile=auto`,
     `overlays=[]`, `APG1` container v1, 29,814 B, BLAKE3 `34c604cb...`,
     263 rules).
   - `manifests/group1-ext-auto.json`: `auto` (`profile=auto`,
     `overlays=[auto-file-mode]`, `APG2` container v2 + `OVM1`, 30,295 B,
     BLAKE3 `b65226e7...`, 266 rules).
   - Distinguishing sample `samples/script.at` (`#[script]\nfn main() int { return 42 }`):
     `auto-plain` (APG1) has no `file-mode-item` rule and reports syntax
     diagnostics; `auto` (APG2 + `auto-file-mode`) parses `file-mode-item`
     cleanly at byte range `0..9` (`STRICT|rc>=0`, 0 diagnostics).
   - Parser-028 subset check: `auto-file-mode.at` declares two `contextual`
     names plus `extend(slot: ...)` and is explicitly reported as
     `ERR_UNSUPPORTED` (`multi-contextual-name`) by `overlay_reader.at`.

2. **Group 2 (`group2-parser028-real-overlays`) — Parser-028 Supported Real Overlays**:
   - `manifests/group2-age-h0.json`: `age-h0` (`profile=age-h0`,
     `overlays=[auto-age]`, `APG2` container v2 + `OVM1`, 8,623 B, BLAKE3
     `bdb03645...`, 62 rules). `auto-age.at` is directly read on AV by
     Parser-028 `overlay_reader.at` (`OK`, 11 ordered facts, exact UTF-8 byte
     slices, cross-checked against Rust `compile_profile_overlay` and `OVM1`).
   - `manifests/group2-age-component.json`: `age-component`
     (`profile=age-component`, `overlays=[auto-ui-component]`, `APG2` container
     v2 + `OVM1`, 27,583 B, BLAKE3 `558463b6...`, 235 rules).
     `auto-ui-component.at` is directly read on AV by Parser-028
     `overlay_reader.at` (`OK`, 11 ordered facts, exact UTF-8 byte slices).
   - Distinguishing sample `samples/age-component.at`: strictly rejected by
     `age-h0` (`STRICT|rc=-7`, exact diagnostic byte range) and accepted cleanly
     by `age-component` (`STRICT|rc>=0`, 0 diagnostics).
   - Intentional conflict samples:
     - `samples/conflict-dangling-overlay.at` -> rejected by pure Auto
       `overlay_reader.at` (`ERR_DANGLING_REF`) and Rust `compile_profile_overlay`.
     - `samples/conflict-wrong-base-overlay.at` -> rejected by pure Auto
       `overlay_reader.at` (`ERR_WRONG_BASE`) and Rust `compile_profile_overlay`.

## Pre-Test Preparation & Clean Rebuild Commands

Daily tests never invoke `cargo` or `rustc`. Build the required tools once in an
explicit preparation stage:

```bash
P=/home/zpm/autostack/plan-artifacts/plan-1461
cargo build --offline --locked -j 4 --profile test -p ace-aac-syntax-conformance \
  --example m5-frontend-sdk --example m5-dialect-rebuild
```

Run the V-01..V-04 example test suite (dev/debug, every case <= 10.000s):

```bash
export M5_SDK_TOOL_BIN="$PWD/target/debug/examples/m5-frontend-sdk"
export M5_DIALECT_REBUILD_BIN="$PWD/target/debug/examples/m5-dialect-rebuild"
export M5_OVERLAY_READER_PATH="$PWD/../auto-parser/bootstrap/auto-parser-auto/overlay_reader.at"
cargo test --offline --locked -j 4 -p ace-aac-syntax-conformance --example m5-dialect-rebuild
```

Standalone clean-directory offline rebuild (e.g., two clean directories `clean-1`
and `clean-2`, optionally passing `--generator-bin <prepared-auto-parser>` and
`--sdk-tool <prepared-m5-frontend-sdk>`):

```bash
"$M5_DIALECT_REBUILD_BIN" stage-inputs --out "$P/clean1/inputs" \
  --overlay-reader "$M5_OVERLAY_READER_PATH"
"$M5_DIALECT_REBUILD_BIN" rebuild \
  --inputs "$P/clean1/inputs" \
  --manifest "$P/clean1/inputs/manifests/group1-ext-auto.json" \
  --out "$P/clean1/out-auto" \
  --generator-bin "$P/tools/auto-parser" \
  --sdk-tool "$M5_SDK_TOOL_BIN"
```

## Named Rejection Codes (V-03)

- `ERR_BAD_CONTAINER_VERSION` — APG container version mismatch or unsupported version
- `ERR_BAD_APG_CHECKSUM` — APG trailing BLAKE3 digest mismatch
- `ERR_BAD_APG_MAGIC` / `ERR_BAD_APG_TRUNCATED` / `ERR_BAD_APG_FLAGS` — malformed APG header
- `ERR_MAPPING_MISMATCH` — domain mapping digest differs from trusted manifest / closure
- `ERR_TARGET_MISMATCH` — runtime host or target triple mismatch
- `ERR_OVERLAY_MISMATCH` — OVM1 overlay manifest missing, corrupt, or disagrees with declared overlays
- `ERR_CLOSURE_DRIFT` — 10-file assembled closure fails PLAN-1438 reopen lock
- `ERR_MANIFEST_MISMATCH` — package manifest bytes differ from external trusted manifest
- `ERR_NONEMPTY_OUT` — rebuild output directory already exists or is non-empty
- `M5DIALECT-PREPARE-MISSING` — prepared external tool binary missing (never compiles on demand)

## Explicit Boundaries & M7 / Parser-022 Handoff

- **Documented `auto-parser@c72274ca` parser-diag observation**: when `age-h0`
  rejects `samples/age-component.at` (`STRICT|rc=-7`), CST, AST, and error span
  `19..22` match Rust `ace-syntax-runtime` byte-for-byte, while Rust emits one
  extra contextual-slot diagnostic (`19..22 expected 'view' at the declared
  'view' slot`) not emitted by `c72274ca`'s generated `aace_gen_parser.at`.
  Handed off to `auto-parser` alongside `c72274ca` for M7 triage.
- **Unverified**: same-configuration generator swap (still lacks a second
  approved generator source; `c72274ca` and `9413f741` share byte-identical
  generator codegen), full Atom grammar reading beyond Parser-028's first-edition
  subset (`auto-file-mode.at` and `auto-config.at` are deterministically rejected
  with `ERR_UNSUPPORTED` by `overlay_reader.at`), 5-file emission in pure Auto
  (belongs to M7 / Parser-022), Windows and Aunix acceptance (belongs to M8.5),
  and replacing the product default RACE frontend (belongs to M8.5).
