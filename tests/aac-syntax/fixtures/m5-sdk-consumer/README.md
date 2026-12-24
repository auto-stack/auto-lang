# M5 offline SDK consumer template

PLAN-1442 · Spark Linux ARM64 (research line `aace-dev`) only.

This is a standard-library-only Rust Cargo project. It never links the compiler,
generated frontend, or any Auto crate. It receives an installed SDK directory and
an independently delivered trusted manifest, verifies the tool and closure
contents before use, passes a runtime source file to the installed tool, and
prints the tool's real structural/diagnostic result.

## Layout

- `Cargo.toml`, `Cargo.lock`, `src/main.rs` — the offline consumer. No external
  dependencies; `Cargo.lock` is checked in so `--offline --locked` succeeds with an
  empty `CARGO_HOME`.
- `samples/legal.at`, `samples/script.at`, `samples/bad.at` — runtime sources
  supplied to the consumer process (not baked into the tool or SDK closure).
- `expected/*.txt` — fixed independent expected CST/DIAGS/AST blocks produced by
  the Rust syntax-runtime reference (`m5-frontend-sdk reference`).
- `verify.sh` — isolated build/preflight/update/rollback acceptance script.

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
2. Preflight before switching:
   `m5-sdk-consumer --install-root <root> --trusted <external-trusted> --verify-only`
3. Switch only after preflight passes: write `<version>` to `<install-root>/active`.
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

## Acceptance script

Each named case is one fresh-process verification (10-second budget per case);
run them in sequence sharing the same `--work` directory:

```bash
# <delivery> contains scalar/package + scalar/trusted.m5sdk,
# auto/... and auto-plain/... (trusted files outside each package)
for c in build v01-scalar-legal v01-scalar-bad \
         v01-auto-legal v01-auto-script v01-auto-bad \
         v01-auto-plain-legal v01-auto-plain-script v01-auto-plain-bad \
         v01-script-distinction v02-rejections \
         v03-a-initial v03-bad-b-preflight v03-a-after-bad v03-b-adopt v03-rollback-a; do
  bash verify.sh --delivery <delivery> --work <work-dir> --case "$c" \
    --forbid <repository-or-source-prefix>
done
```

Cases cover V-01 (scalar, auto with Overlay, auto-plain; legal/bad/script
runtime inputs; fixed expected blocks; changed source; loaded paths and syscall
trace with forbidden-path check), V-02 (named rejections: missing module,
replaced/same-name tool, tampered module + rewritten inner manifest, wrong
host, missing runtime dependency, removed installed tool while the original
path remains, wrong version/config, manifest mismatch), and V-03 (bad B
preflight while A is usable, A parity after rejected B, good B adoption
identity, rollback to A and byte-unchanged ten-file closures). The script
prints `CASE|<id>|PASS|ms=<elapsed>` for each case.

## Failure classes

`manifest-mismatch`, `host-mismatch`, `unsupported-tool-version`,
`missing-runtime-dependency`, `tool-missing`, `tool-sha-mismatch`,
`closure-missing`, `closure-entry-mismatch`, `closure-module-missing`,
`closure-sha-mismatch`, `trusted-not-absolute`, `trusted-inside-sdk`,
`tool-failed`, `tool-output-invalid`. The installed tool additionally verifies
the inner PLAN-1438 assembly lock; bypassing the outer trusted digest still
exposes same-name different-content closure modules.

## Rebuild steps and M8.5 handoff

Only Spark Linux ARM64 is accepted here; the product line (`master`, Windows,
Aunix) is not changed. To rebuild the delivered SDK on another host, build
`m5-frontend-sdk` with `--offline --locked` on that host, generate/verify the
five generated modules from the locked generator (`auto-parser@8125b5c`,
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

Research applicability: validating `aace-dev`/Spark ARM64 generated frontend
SDK mechanics and M8.5 handoff input only. Product applicability: none until
the M8.5 cross-platform rebuild and acceptance are completed.
