# M5 offline SDK consumer template

PLAN-1442 · PLAN-1459 · Spark Linux ARM64 (research line `aace-dev`) only.

This is a standard-library-only Rust Cargo project. It never links the compiler,
generated frontend, or any Auto crate. It receives an installed SDK directory and
an independently delivered trusted manifest, verifies the tool and closure
contents before use, passes a runtime source file to the installed tool, and
prints the tool's real structural/diagnostic result. With `--cache <dir>` the
installed tool consults the offline parse cache (the real PLAN-1444 entry
embedded in the delivered tool) before running the producer.

## Layout

- `Cargo.toml`, `Cargo.lock`, `src/main.rs` — the offline consumer. No external
  dependencies; `Cargo.lock` is checked in so `--offline --locked` succeeds with an
  empty `CARGO_HOME`.
- `samples/legal.at`, `samples/script.at`, `samples/bad.at` — runtime sources
  supplied to the consumer process (not baked into the tool or SDK closure).
- `expected/*.txt` — fixed independent expected CST/DIAGS/AST blocks produced by
  the Rust syntax-runtime reference (`m5-frontend-sdk reference`).
- `expected/<config>__<sample>.nodes` — fixed independent expected cache node
  rows (`parent|kind|start|end|flags|field`) produced by the Rust
  syntax-runtime reference (`m5-frontend-sdk reference-nodes`).
- `verify.sh` — isolated build/preflight/update/rollback/cache acceptance script.

## Build (isolated, offline)

Copy this template to a blank consumer directory, then use an empty Cargo home,
separate user home, and separate target directory:

```bash
WORK=/absolute/blank/work
mkdir -p "$WORK/home" "$WORK/cargo-home" "$WORK/target"
cd /absolute/blank/consumer
env -i PATH="$PATH" HOME="$WORK/home" CARGO_HOME="$WORK/cargo-home" \
  RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}" \
  CARGO_TARGET_DIR="$WORK/target" CARGO_NET_OFFLINE=true \
  cargo build --offline --locked
```

The template has no registry dependencies; no network operation is needed or
permitted. `verify.sh` performs this build and additionally records the paths
the installed tool actually loads (including a syscall trace when `strace` is
available).

## Deploy, switch and roll back

An install root looks like:

```text
<install-root>/
  active          # plain text version directory name, e.g. A or B
  A/              # delivered package (tool/, closure/, template/, manifest.m5sdk)
  B/              # another delivered package
```

1. Copy a delivered package to `<install-root>/<version>/`. Keep the separately
   delivered trusted manifest **outside** the package directory; remember the
   closure directory is never rewritten.
2. Preflight the candidate while the current version stays selected:
   `m5-sdk-consumer --install-root <root> --version <candidate> --trusted <external-trusted> --verify-only`
3. Switch only after preflight passes: write `<candidate>` to `<install-root>/active`.
4. Run from a fresh process with a runtime source file:
   `m5-sdk-consumer --install-root <root> --trusted <external-trusted> --source <source-file>`
5. Roll back by writing the old version name back to `active`; repeat the same
   source read and compare the structure/diagnostics with the first run.

The consumer tests host, target, required runtime library files, tool version and
SHA-256, package/manifest equality, exact closure file set and every closure
SHA-256 **before** starting the installed tool. It invokes the installed tool by
its relative path under the active install root and never falls back to a
repository, PATH, Cargo cache, old install, or user configuration. Rejections
exit non-zero with a named `CONSUMER|rejected|<code>|...` diagnostic.

## Offline upgrade with the parse cache (PLAN-1459)

A "version" here is a delivered frontend generation: the trusted manifest
pins its config, profile, overlays, generator commit, `source_hash`,
`modules_digest`, tool SHA-256, host and target. A and B below are two
independently packaged deliveries of two locked configurations, so their
generated closures differ in content **and** in parse result; the SDK schema
and tool version are unchanged. A same-configuration upgrade needs a second
approved generator source (handed to PLAN-1461); it is not simulated by
editing a version string or a manifest by hand.

The cache directory is supplied by the consumer and lives outside every
package:

```text
<cache>/
  visible          # text: path of the visible generation's store
  gen0/store/      # one managed store = one generation
  gen1/store/      # isolated generation after a refusal/corruption/interrupt
```

One cache slot per runtime source input. The record inside the slot is bound
to the full frontend identity by the real admission, so a record published by
another generation is refused (`admit_code=8`) instead of being used.

1. Adopt B with the cache (A stays usable until the switch):
   `verify-only --version B`, then write `B` to `active`, then
   `m5-sdk-consumer --install-root <root> --trusted <trusted-B> --source <file> --cache <cache>`.
   The first process after the switch refuses A's record for the same input,
   rebuilds with the real producer into a new isolated generation and switches
   `visible` only after the publish. The next process hits (`producer_calls=0`).
2. Roll back by writing `A` back to `active`. The first process refuses B's
   record the same way; the next process hits A's generation. A's rebuilt
   record keeps the `record_key`/`frontend_key`/`bound_key` of its first build.
3. An input with diagnostics is never cached: the tool reports
   `action=direct` and the direct parse result (fixed expected block).
4. Recovery needs no tooling: a process that finds a corrupt store
   (`restore=store-corrupt*`), a refused record, or no visible pointer never
   reads the bad entries and rebuilds into the next free `genN`. An
   interrupted generation directory is never reused. To start over, delete the
   cache directory; nothing in the install root depends on it.
5. Interruption replay: `--interrupt after-record` (record stored, root not
   switched) and `--interrupt after-root` (root switched, pointer not
   switched) stop the tool at those points with exit 70. Both leave `visible`
   unchanged and the installed version usable.

Handoff to PLAN-1461 (dialect plugins): the version manifest is the trusted
`.m5sdk` file; the fields that make a generation distinct are `config`,
`profile`, `overlays`, `generator_commit`, `source_hash`, `modules_digest`,
`tool_sha256`. The replay entry is the `v05-*` case sequence below on an
install root holding the two versions.

## Acceptance script

Each named case is one fresh-process verification and prints its elapsed
milliseconds; acceptance requires each case under 10 seconds. Run them in the
order below sharing the same `--work` directory:

```bash
# Produce the delivery layout from a locked checkout:
#   m5-frontend-sdk package --config <cfg> --out <delivery>/<cfg>/package \
#     --trusted-out <delivery>/<cfg>/trusted.m5sdk      (cfg = scalar|auto|auto-plain)
# <delivery> must contain <cfg>/package + <cfg>/trusted.m5sdk for each profile.
# `strace` is a verification-host prerequisite for the V-01 file-access trace.
for c in build v01-scalar-legal v01-scalar-bad \
         v01-auto-legal v01-auto-script v01-auto-bad \
         v01-auto-plain-legal v01-auto-plain-script v01-auto-plain-bad \
         v01-script-distinction v02-rejections \
         v03-a-initial v03-a-bad-initial v03-bad-b-preflight v03-a-after-bad \
         v03-a-bad-after-bad v03-b-adopt v03-b-bad-adopt v03-rollback-a \
         v03-a-bad-rollback \
         v05-a-cold v05-a-hit v05-a-bad-direct v05-b-preflight \
         v05-b-adopt-cold v05-b-hit v05-b-bad-direct \
         v05-rollback-a-cold v05-rollback-a-hit v05-rollback-a-bad \
         v05-inject-wrong-generation v05-corrupt-store \
         v05-reject-host v05-reject-target v05-reject-config v05-reject-content \
         v05-reject-outer-manifest v05-reject-same-path \
         v05-interrupt-after-record v05-restart-after-record \
         v05-interrupt-after-root v05-restart-after-root; do
  bash verify.sh --delivery <delivery> --work <work-dir> --case "$c" \
    --forbid <repository-or-source-prefix>
done
```

Cases cover V-01 (scalar, auto with Overlay, auto-plain; legal/bad/script
runtime inputs; fixed expected blocks; changed source; loaded paths and syscall
trace with forbidden-path check), V-02 (named rejections: missing module,
replaced/same-name tool including outer-digest rewrite, tampered module +
rewritten inner manifest and outer-digest rewrite rejected by the inner lock,
wrong host, missing runtime dependency, removed installed tool while the
original path remains, wrong version/config, manifest mismatch, template and
delivery-README tamper), and V-03 (side-by-side bad B preflight while A remains
active, A parity after rejected B, good B preflight/adoption identity, rollback
to A with legal and bad-input diagnostics matching the initial run, and
byte-unchanged ten-file closures). The script prints
`CASE|<id>|PASS|ms=<elapsed>` for each case.

The `v05-*` cases (PLAN-1459) run the A→B→A upgrade with the cache, in the
listed order (they share `--work/run/v05-cache`): cold build, cross-process
hit (traced, forbidden paths checked), bad input never cached, B preflight,
B adopted (A's record refused by the real admission, isolated rebuild), B
hit, rollback to A (B's record refused), A hit with the first A generation's
identity, explicit wrong-generation injection, corrupted visible store,
six rejected B candidates (host, target, config, closure content, re-signed
outer manifest, same-path wrong package; after each, A's legal hit and bad
diagnostics and the active identity are unchanged), and the two interruption
points with their restart. `gen0` = A, `gen1` = B, `gen2` = A after rollback;
the inject and corrupt cases need `gen1` to be B's intact generation, and the
interrupt/restart cases reset the cache, hence the order.

## Failure classes

Consumer rejections: `manifest-mismatch`, `host-mismatch`,
`unsupported-tool-version`, `missing-runtime-dependency`, `tool-missing`,
`tool-sha-mismatch`, `closure-missing`, `closure-entry-mismatch`,
`closure-module-missing`, `closure-sha-mismatch`, `trusted-not-absolute`,
`trusted-inside-sdk`, `trusted-missing`, `active-missing`, `active-invalid`,
`sdk-root-missing`, `sdk-root-invalid`, `closure-invalid`,
`closure-module-invalid`, `tool-failed`, `tool-output-invalid`, `usage`,
`cache-not-absolute`. In cache mode the consumer additionally requires the
tool's `CACHE|status=ok` line, agrees `hit` with `producer_calls` (a hit is
`admit_code=0` with no producer call), and checks the node-row block against
`node_count`; `verify.sh` compares the rows with the independent expected file.
The installed tool verifies its own running executable digest, the inner
PLAN-1438 assembly lock, template tree and delivery README before parse;
configuration/profile/Overlay/template/README drift rejected by the tool is
surfaced by the consumer as `tool-failed` with the named tool-side detail.
Bypassing the outer trusted digest still exposes same-name different-content
closure modules through the inner lock, and a non-conforming same-name tool
fails the required verify output contract.

## Rebuild steps and M8.5 handoff

Only Spark Linux ARM64 is accepted here; the product line (`master`, Windows,
Aunix) is not changed. To rebuild the delivered SDK on another host, build
`m5-frontend-sdk` with `--offline --locked` on that host, generate/verify the
five generated modules from the locked generator (`auto-parser@c72274c`,
`profiles.locked.json`), package on that host (`strip` is required at packaging
to keep the delivered tool minimal) so build host/target/libraries and tool
SHA-256 match, then run this same offline consumer acceptance. The verification
delivery uses the repository's ordinary test profile for the tool build to keep
each fresh-process consumer case inside its 10-second budget; no release profile
is used.

Missing native pieces handed to M8.5:
- Windows AMD64: native Rust toolchain/target, Windows loader/runtime library
  inventory and `.exe` tool path rules; Windows install selector and rollback
  checker; Windows GUI/host integration acceptance.
- Aunix x64: native Rust toolchain/target, Aunix dynamic loader/system library
  inventory, package/install selector rules, rebuilt closure from the locked
  generator, and real Aunix host acceptance.

Not verified here (handed to M8.5 / PLAN-1461): Windows/Aunix caches, a
same-configuration generator upgrade, record expiry in real time, and
concurrent writers to one cache directory.

Research applicability: validating `aace-dev`/Spark ARM64 generated frontend
SDK mechanics and M8.5 handoff input only. Product applicability: none until
the M8.5 cross-platform rebuild and acceptance are completed.
