#!/usr/bin/env bash
# PLAN-1442: isolated offline consumer acceptance for the M5 generated frontend SDK.
# Run the delivered copy from a blank consumer directory copied out of the SDK template.
# Every named case is a single fresh-process verification; run them in the order shown
# in README.md (V-03 cases share the staged install root under --work).
# PLAN-1459: the v05-* cases add the offline A->B->A upgrade with the parse cache
# (each consumer process is fresh; V-05 cases share --work/run/v05-cache).
set -euo pipefail

CONSUMER="$(cd "$(dirname "$0")" && pwd -P)"
DELIVERY="${M5_DELIVERY_ROOT:-}"
WORK="${M5_VERIFY_WORK:-}"
CASE="${M5_VERIFY_CASE:-}"
declare -a FORBID=()

usage() {
    cat >&2 <<'EOF'
usage: verify.sh --delivery <dir> --work <dir> --case <case> [--forbid <prefix>]...
cases:
  build
  v01-scalar-legal | v01-scalar-bad
  v01-auto-legal | v01-auto-script | v01-auto-bad
  v01-auto-plain-legal | v01-auto-plain-script | v01-auto-plain-bad
  v01-script-distinction
  v02-rejections
  v03-a-initial | v03-a-bad-initial | v03-bad-b-preflight | v03-a-after-bad
  v03-a-bad-after-bad | v03-b-adopt | v03-b-bad-adopt | v03-rollback-a | v03-a-bad-rollback
  v05-a-cold | v05-a-hit | v05-a-bad-direct | v05-b-preflight | v05-b-adopt-cold | v05-b-hit
  v05-b-bad-direct | v05-rollback-a-cold | v05-rollback-a-hit | v05-rollback-a-bad
  v05-inject-wrong-generation | v05-corrupt-store
  v05-reject-host | v05-reject-target | v05-reject-config | v05-reject-content
  v05-reject-outer-manifest | v05-reject-same-path
  v05-interrupt-after-record | v05-restart-after-record
  v05-interrupt-after-root | v05-restart-after-root
EOF
    exit 2
}

while [ "$#" -gt 0 ]; do
    case "$1" in
        --delivery) [ "$#" -ge 2 ] || usage; DELIVERY="$2"; shift 2 ;;
        --work) [ "$#" -ge 2 ] || usage; WORK="$2"; shift 2 ;;
        --case) [ "$#" -ge 2 ] || usage; CASE="$2"; shift 2 ;;
        --forbid) [ "$#" -ge 2 ] || usage; FORBID+=("$2"); shift 2 ;;
        *) echo "unknown argument: $1" >&2; usage ;;
    esac
done
[ -n "$DELIVERY" ] || usage
[ -n "$WORK" ] || usage
[ -n "$CASE" ] || usage
[ -d "$DELIVERY" ] || { echo "delivery dir missing: $DELIVERY" >&2; exit 2; }
DELIVERY="$(cd "$DELIVERY" && pwd -P)"
mkdir -p "$WORK"
WORK="$(cd "$WORK" && pwd -P)"

for cfg in scalar auto auto-plain; do
    [ -d "$DELIVERY/$cfg/package" ] || { echo "missing $DELIVERY/$cfg/package" >&2; exit 2; }
    [ -f "$DELIVERY/$cfg/trusted.m5sdk" ] || { echo "missing $DELIVERY/$cfg/trusted.m5sdk" >&2; exit 2; }
done

RUN="$WORK/run"
mkdir -p "$RUN/home" "$RUN/cargo-home" "$RUN/target" "$RUN/trusted"
INSTALLED="$CONSUMER/installed"
mkdir -p "$INSTALLED"

fail() {
    echo "CASE|$CASE|FAIL| $*" >&2
    exit 1
}

case_start() { CASE_T0=$(date +%s%N); }
case_end() {
    local t1
    t1=$(date +%s%N)
    echo "CASE|$CASE|PASS|ms=$(( (t1 - CASE_T0) / 1000000 ))"
}

# ---------------------------------------------------------------------------
# Isolated offline build of the std-only consumer (part of each case's setup;
# the explicit `build` case exists as its own timing/evidence row).
# ---------------------------------------------------------------------------
ensure_build() {
    ORIG_HOME="${HOME:-}"
    RUSTUP_HOME_EFF="${RUSTUP_HOME:-${ORIG_HOME:+$ORIG_HOME/.rustup}}"
    (
        cd "$CONSUMER"
        env -i \
            PATH="$PATH" \
            HOME="$RUN/home" \
            CARGO_HOME="$RUN/cargo-home" \
            RUSTUP_HOME="$RUSTUP_HOME_EFF" \
            CARGO_TARGET_DIR="$RUN/target" \
            CARGO_NET_OFFLINE=true \
            cargo build --offline --locked
    ) >"$RUN/build.log" 2>&1 || {
        cat "$RUN/build.log" >&2
        fail "offline locked consumer build failed"
    }
    CONSUMER_BIN="$RUN/target/debug/m5-sdk-consumer"
    [ -x "$CONSUMER_BIN" ] || fail "consumer binary missing after build: $CONSUMER_BIN"
}

# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------
snapshot_closure() {
    local dir="$1" out="$2"
    [ -d "$dir" ] || fail "closure snapshot dir missing: $dir"
    : > "$out"
    while IFS= read -r -d '' p; do
        local bn
        bn="$(basename "$p")"
        if [ -L "$p" ]; then
            printf 'SYMLINK  %s\n' "$bn" >> "$out"
        elif [ -f "$p" ]; then
            local sha
            sha="$(sha256sum "$p" | awk '{print $1}')"
            printf '%s  %s\n' "$sha" "$bn" >> "$out"
        else
            printf 'SPECIAL  %s\n' "$bn" >> "$out"
        fi
    done < <(find "$dir" -mindepth 1 -maxdepth 1 -print0 | sort -z)
    sort -k2 -o "$out" "$out"
    [ "$(wc -l < "$out")" -eq 10 ] || fail "closure snapshot expected 10 files: $dir"
}

extract_sections() {
    awk '
        $0 == "CST" { mode = "CST"; print; next }
        $0 == "DIAGS" { mode = "DIAGS"; print; next }
        $0 == "AST" { mode = "AST"; print; next }
        /^ROLES\|/ { mode = ""; next }
        /^CONSUMER\|/ { mode = ""; next }
        mode != "" { print }
    ' "$1"
}

profile_for_cfg() {
    case "$1" in
        auto-plain) echo "auto" ;;
        *) echo "$1" ;;
    esac
}

copy_trusted() {
    local cfg="$1"
    cp "$DELIVERY/$cfg/trusted.m5sdk" "$RUN/trusted/$cfg.m5sdk"
    echo "$RUN/trusted/$cfg.m5sdk"
}

install_version() {
    local src="$1" root_abs="$2" version="$3"
    rm -rf "$root_abs"
    mkdir -p "$root_abs"
    cp -R "$src" "$root_abs/$version"
    printf '%s\n' "$version" > "$root_abs/active"
}

run_consumer() {
    local root_arg="$1" trusted="$2" mode="$3" source="${4:-}" out="$5"
    local version="" extra=()
    if [ "$#" -gt 6 ]; then version="$6"; extra=("${@:7}"); elif [ "$#" -eq 6 ]; then version="$6"; fi
    local tmpdir="$RUN/tmp-$CASE-$$"
    rm -rf "$tmpdir"
    mkdir -p "$tmpdir"
    local -a args=(--install-root "$root_arg")
    if [ -n "$version" ]; then
        args+=(--version "$version")
    fi
    args+=(--trusted "$trusted")
    args+=("${extra[@]}")
    if [ "$mode" = "verify-only" ]; then
        args+=(--verify-only)
    else
        args+=(--source "$source")
    fi
    set +e
    ( cd "$CONSUMER" && env -i \
        PATH="$PATH" HOME="$RUN/home" CARGO_HOME="$RUN/cargo-home" TMPDIR="$tmpdir" \
        "$CONSUMER_BIN" "${args[@]}" ) >"$out" 2>"$out.err"
    local rc=$?
    set -e
    rm -rf "$tmpdir"
    return "$rc"
}

assert_parse_case() {
    local out="$1" cfg="$2" expected="$3" label="$4"
    local profile
    profile="$(profile_for_cfg "$cfg")"
    [ -f "$out" ] || fail "$label: output missing"
    grep -q "M5SDK|parse|status=ok" "$out" || { cat "$out.err" >&2; fail "$label: parse not ok"; }
    grep -q "CONSUMER|ok|" "$out" || fail "$label: consumer did not report ok"
    grep -q "LOCKED|config=$cfg profile=$profile " "$out" || fail "$label: planted config identity missing"
    grep -q "IDENTITY|id=generated-auto-av" "$out" || fail "$label: generated runtime identity missing"
    grep -Fq "LOADED|tool=$CONSUMER/installed" "$out" || fail "$label: loaded tool path not under installed relative root"
    grep -Fq "M5SDK|source|path=" "$out" || fail "$label: source path not recorded"
    extract_sections "$out" > "$out.sections"
    diff -u "$expected" "$out.sections" > "$out.diff" || {
        cat "$out.diff" >&2
        fail "$label: CST/DIAGS/AST differs from fixed independent reference"
    }
}

assert_reject_case() {
    local out="$1" expected_code="$2" label="$3"
    grep -q "CONSUMER|rejected|$expected_code|" "$out.err" || {
        cat "$out.err" >&2
        cat "$out" >&2
        fail "$label: expected named rejection $expected_code"
    }
}

# ---------------------------------------------------------------------------
# V-01 individual cases: one fresh consumer process per sample
# ---------------------------------------------------------------------------
case_v01_parse() {
    local cfg="$1" sample="$2" expected_suffix="$3" label="$4"
    ensure_build
    local trusted root_abs root_rel out
    trusted="$(copy_trusted "$cfg")"
    root_abs="$INSTALLED/v01-$cfg"
    root_rel="installed/v01-$cfg"
    install_version "$DELIVERY/$cfg/package" "$root_abs" pkg
    local source="$CONSUMER/samples/$sample.at"
    out="$RUN/v01-$cfg-$sample.out"
    command -v strace >/dev/null 2>&1 || fail "$label requires strace for the forbidden-path trace"
    # Trace every V-01 parse: only the installed SDK copy, system loader
    # files, and the consumer-provided runtime source/samples are allowed.
    local trace="$RUN/v01-$cfg-$sample.trace"
    local tmpdir="$RUN/tmp-trace-$cfg-$sample-$$"
    rm -rf "$tmpdir"; mkdir -p "$tmpdir"
    set +e
    ( cd "$CONSUMER" && env -i \
      PATH="$PATH" HOME="$RUN/home" CARGO_HOME="$RUN/cargo-home" TMPDIR="$tmpdir" \
      strace -f -e trace=%file,execve -o "$trace" \
        "$CONSUMER_BIN" --install-root "$root_rel" --trusted "$trusted" --source "$source" ) \
        >"$out" 2>"$out.err"
    local rc=$?
    set -e
    rm -rf "$tmpdir"
    [ "$rc" -eq 0 ] || { cat "$out.err" >&2; fail "$label traced parse failed"; }
    grep -Fq "$root_abs/pkg/closure/" "$trace" || fail "$label trace missing loaded installed closure"
    grep -Fq "$CONSUMER_BIN" "$trace" || fail "$label trace missing consumer executable"
    for f in "${FORBID[@]}" "$DELIVERY"; do
        if grep -Fq "$f" "$trace"; then
            grep -F "$f" "$trace" >&2 || true
            fail "$label hidden read of forbidden path: $f"
        fi
    done
    assert_parse_case "$out" "$cfg" "$CONSUMER/expected/${cfg}__${expected_suffix}.txt" "$label"
    if [ "$cfg" = "auto" ]; then
        grep -q "overlays=auto-file-mode modules=" "$out" || fail "$label overlay identity missing"
    else
        grep -q "overlays= modules=" "$out" || fail "$label expected no overlays"
    fi
    if [ "$sample" = "bad" ]; then
        grep -q "STRICT|rc=-" "$out" || fail "$label bad input not rejected by strict path"
        grep -A3 '^DIAGS$' "$out" | grep -q '\.\.' || fail "$label diagnostics lack positions"
    fi
    if [ "$cfg" = "auto" ] && [ "$sample" = "script" ]; then
        grep -q "file-mode-item" "$out.sections" || fail "$label missing file-mode-item"
    fi
    if [ "$cfg" = "auto-plain" ] && [ "$sample" = "script" ]; then
        if grep -q "file-mode-item" "$out.sections"; then
            fail "$label auto-plain unexpectedly contains file-mode-item"
        fi
        grep -q "QUERY|n_rules=263" "$out" || fail "$label expected n_rules=263"
    fi
    if [ "$sample" = "legal" ]; then
        grep -Fq "M5SDK|source|path=$source|" "$out" || fail "$label source path not recorded"
    fi
}

case_v01_script_distinction() {
    ensure_build
    [ -f "$RUN/v01-auto-script.out.sections" ] || fail "prepared prerequisite missing: run v01-auto-script first"
    [ -f "$RUN/v01-auto-plain-script.out.sections" ] || fail "prepared prerequisite missing: run v01-auto-plain-script first"
    grep -q "file-mode-item" "$RUN/v01-auto-script.out.sections" || fail "auto script missing file-mode-item"
    if grep -q "file-mode-item" "$RUN/v01-auto-plain-script.out.sections"; then
        fail "auto-plain script unexpectedly contains file-mode-item"
    fi
    if cmp -s "$RUN/v01-auto-script.out.sections" "$RUN/v01-auto-plain-script.out.sections"; then
        fail "auto and auto-plain script blocks are identical"
    fi
}

# ---------------------------------------------------------------------------
# V-02 helpers: tamper a generated module + rewrite inner manifest, and re-sign
# the outer manifests (to prove the inner PLAN-1438 lock still refuses when the
# outer trusted digest is deliberately bypassed).
# ---------------------------------------------------------------------------
tamper_generated_and_rewrite_inner() {
    local closure="$1"
    local ast="$closure/aace_gen_ast.at"
    printf '\n// tampered generated module\n' >> "$ast"
    local size sha
    size="$(wc -c < "$ast" | tr -d ' ')"
    sha="$(sha256sum "$ast" | awk '{print $1}')"
    sed -i -E         "s|\{\"name\": \"aace_gen_ast.at\", \"bytes\": [0-9]+, \"sha256\": \"[0-9a-f]+\"\}|{\"name\": \"aace_gen_ast.at\", \"bytes\": ${size}, \"sha256\": \"${sha}\"}|"         "$closure/manifest.json"
    grep -q "\"bytes\": ${size}, \"sha256\": \"${sha}\"" "$closure/manifest.json" || fail "inner manifest rewrite failed"
}

resign_outer_manifest() {
    local pkg="$1" trusted="$2"
    local closure="$pkg/closure"
    local entries="$RUN/resign.entries" tree="$RUN/resign.tree"
    : > "$entries"
    : > "$tree"
    while IFS= read -r -d '' f; do
        local bn size mode sha
        bn="$(basename "$f")"
        size="$(stat -c %s "$f")"
        mode="$(stat -c %a "$f")"
        sha="$(sha256sum "$f" | awk '{print $1}')"
        printf 'closure_file %s %s %s\n' "$bn" "$size" "$sha" >> "$entries"
        printf '%s\t%s\t%s\t%s\n' "$bn" "$mode" "$size" "$sha" >> "$tree"
    done < <(find "$closure" -mindepth 1 -maxdepth 1 -type f -print0 | sort -z)
    sort -t $'\t' -k1,1 "$tree" -o "$tree"
    local tree_sha
    tree_sha="$(sha256sum "$tree" | awk '{print $1}')"
    awk -v tree="$tree_sha" '
        /^closure_tree_sha256 / { print "closure_tree_sha256 " tree; next }
        /^closure_file / { next }
        { print }
    ' "$pkg/manifest.m5sdk" > "$RUN/resign.manifest"
    cat "$entries" >> "$RUN/resign.manifest"
    cp "$RUN/resign.manifest" "$pkg/manifest.m5sdk"
    cp "$RUN/resign.manifest" "$trusted"
}

# ---------------------------------------------------------------------------
# V-02: named receiver rejections before use
# ---------------------------------------------------------------------------
case_v02_rejections() {
    ensure_build
    local trusted root_abs root_rel bad_trusted fake_script fake_len fake_sha
    local bad_root="$CONSUMER/installed-bad"
    rm -rf "$bad_root"
    mkdir -p "$bad_root"
    trusted="$(copy_trusted scalar)"

    make_bad() {
        local name="$1"
        root_abs="$bad_root/$name"
        root_rel="installed-bad/$name"
        rm -rf "$root_abs"
        mkdir -p "$root_abs"
        cp -R "$DELIVERY/scalar/package" "$root_abs/pkg"
        printf 'pkg\n' > "$root_abs/active"
    }

    make_bad missing-module
    rm -f "$root_abs/pkg/closure/aace_gen_ast.at"
    run_consumer "$root_rel" "$trusted" verify-only "" "$RUN/bad-missing-module.out" || true
    assert_reject_case "$RUN/bad-missing-module.out" "closure-entry-mismatch" "V-02 missing module"

    make_bad replaced-tool
    cp /bin/true "$root_abs/pkg/tool/ace-aac-frontend-sdk"
    run_consumer "$root_rel" "$trusted" verify-only "" "$RUN/bad-replaced-tool.out" || true
    assert_reject_case "$RUN/bad-replaced-tool.out" "tool-sha-mismatch" "V-02 replaced tool"

    make_bad tamper-module
    tamper_generated_and_rewrite_inner "$root_abs/pkg/closure"
    run_consumer "$root_rel" "$trusted" verify-only "" "$RUN/bad-tamper.out" || true
    assert_reject_case "$RUN/bad-tamper.out" "closure-sha-mismatch" "V-02 tampered generated module/inner manifest"

    # 3b. Same tampered module + rewritten inner manifest, then re-sign BOTH
    # outer manifests to the tampered closure: the receiver preflight passes,
    # but the genuine installed tool's inner PLAN-1438 lock still refuses it.
    make_bad outer-bypass-inner-lock
    bad_trusted="$RUN/trusted/bad-outer-bypass.m5sdk"
    cp "$trusted" "$bad_trusted"
    tamper_generated_and_rewrite_inner "$root_abs/pkg/closure"
    resign_outer_manifest "$root_abs/pkg" "$bad_trusted"
    run_consumer "$root_rel" "$bad_trusted" verify-only "" "$RUN/bad-outer-bypass.out" || true
    grep -q "CONSUMER|rejected|tool-failed|" "$RUN/bad-outer-bypass.out.err" || {
        cat "$RUN/bad-outer-bypass.out.err" >&2
        fail "V-02 outer-bypass not rejected by inner lock"
    }
    grep -q "generated module validation failed" "$RUN/bad-outer-bypass.out.err" || {
        cat "$RUN/bad-outer-bypass.out.err" >&2
        fail "V-02 outer-bypass rejection missing named inner-lock detail"
    }

    make_bad wrong-host
    bad_trusted="$RUN/trusted/bad-host.m5sdk"
    cp "$trusted" "$bad_trusted"
    sed -i -e 's|^runtime_host .*|runtime_host linux/x86_64|' -e 's|^target .*|target x86_64-unknown-linux-gnu|' \
        "$root_abs/pkg/manifest.m5sdk" "$bad_trusted"
    run_consumer "$root_rel" "$bad_trusted" verify-only "" "$RUN/bad-host.out" || true
    assert_reject_case "$RUN/bad-host.out" "host-mismatch" "V-02 wrong host"

    make_bad same-name-package-only
    fake_script=$'#!/bin/sh\necho fake-tool'
    printf '%s\n' "$fake_script" > "$root_abs/pkg/tool/ace-aac-frontend-sdk"
    chmod 755 "$root_abs/pkg/tool/ace-aac-frontend-sdk"
    fake_len="$(wc -c < "$root_abs/pkg/tool/ace-aac-frontend-sdk" | tr -d ' ')"
    fake_sha="$(sha256sum "$root_abs/pkg/tool/ace-aac-frontend-sdk" | awk '{print $1}')"
    sed -i -e "s|^tool_bytes .*|tool_bytes ${fake_len}|" -e "s|^tool_sha256 .*|tool_sha256 ${fake_sha}|" \
        "$root_abs/pkg/manifest.m5sdk"
    run_consumer "$root_rel" "$trusted" verify-only "" "$RUN/bad-same-name-pkg.out" || true
    assert_reject_case "$RUN/bad-same-name-pkg.out" "manifest-mismatch" "V-02 same-name package manifest rewrite"

    make_bad same-name-trusted
    printf '%s\n' "$fake_script" > "$root_abs/pkg/tool/ace-aac-frontend-sdk"
    chmod 755 "$root_abs/pkg/tool/ace-aac-frontend-sdk"
    run_consumer "$root_rel" "$trusted" verify-only "" "$RUN/bad-same-name.out" || true
    assert_reject_case "$RUN/bad-same-name.out" "tool-sha-mismatch" "V-02 same-name tool"

    # 5c. Same-name fake tool with BOTH outer manifests rewritten to its digest:
    # the receiver still refuses because the fake implementation does not
    # produce the required verify contract (self-declared identity is not enough).
    make_bad same-name-outer-updated
    printf '%s\n' "$fake_script" > "$root_abs/pkg/tool/ace-aac-frontend-sdk"
    chmod 755 "$root_abs/pkg/tool/ace-aac-frontend-sdk"
    fake_len="$(wc -c < "$root_abs/pkg/tool/ace-aac-frontend-sdk" | tr -d ' ')"
    fake_sha="$(sha256sum "$root_abs/pkg/tool/ace-aac-frontend-sdk" | awk '{print $1}')"
    bad_trusted="$RUN/trusted/bad-same-name-updated.m5sdk"
    cp "$trusted" "$bad_trusted"
    sed -i -e "s|^tool_bytes .*|tool_bytes ${fake_len}|" -e "s|^tool_sha256 .*|tool_sha256 ${fake_sha}|" \
        "$root_abs/pkg/manifest.m5sdk" "$bad_trusted"
    run_consumer "$root_rel" "$bad_trusted" verify-only "" "$RUN/bad-same-name-updated.out" || true
    assert_reject_case "$RUN/bad-same-name-updated.out" "tool-output-invalid" "V-02 same-name tool with outer digest updated"

    make_bad missing-runtime-dep
    bad_trusted="$RUN/trusted/bad-lib.m5sdk"
    cp "$trusted" "$bad_trusted"
    printf 'runtime_library libm5_sdk_missing.so\n' >> "$root_abs/pkg/manifest.m5sdk"
    printf 'runtime_library libm5_sdk_missing.so\n' >> "$bad_trusted"
    run_consumer "$root_rel" "$bad_trusted" verify-only "" "$RUN/bad-lib.out" || true
    assert_reject_case "$RUN/bad-lib.out" "missing-runtime-dependency" "V-02 missing runtime dependency"

    make_bad removed-tool
    rm -f "$root_abs/pkg/tool/ace-aac-frontend-sdk"
    [ -f "$DELIVERY/scalar/package/tool/ace-aac-frontend-sdk" ] || fail "V-02 original tool path unexpectedly absent"
    run_consumer "$root_rel" "$trusted" verify-only "" "$RUN/bad-removed-tool.out" || true
    assert_reject_case "$RUN/bad-removed-tool.out" "tool-missing" "V-02 removed installed tool"

    make_bad wrong-version
    bad_trusted="$RUN/trusted/bad-version.m5sdk"
    cp "$trusted" "$bad_trusted"
    sed -i -e 's|^tool_version .*|tool_version m5-sdk-tool/9|' \
        "$root_abs/pkg/manifest.m5sdk" "$bad_trusted"
    run_consumer "$root_rel" "$bad_trusted" verify-only "" "$RUN/bad-version.out" || true
    assert_reject_case "$RUN/bad-version.out" "unsupported-tool-version" "V-02 wrong tool version"

    make_bad wrong-config
    bad_trusted="$RUN/trusted/bad-config.m5sdk"
    cp "$trusted" "$bad_trusted"
    sed -i -e 's|^config scalar|config auto|' -e 's|^profile scalar|profile auto|' \
        -e 's|^overlays none|overlays auto-file-mode|' \
        "$root_abs/pkg/manifest.m5sdk" "$bad_trusted"
    run_consumer "$root_rel" "$bad_trusted" verify-only "" "$RUN/bad-config.out" || true
    grep -q "CONSUMER|rejected|tool-failed|" "$RUN/bad-config.out.err" || {
        cat "$RUN/bad-config.out.err" >&2
        fail "V-02 wrong config not rejected by inner lock"
    }
    grep -q "generated module validation failed" "$RUN/bad-config.out.err" || {
        cat "$RUN/bad-config.out.err" >&2
        fail "V-02 wrong config rejection missing named inner validation detail"
    }

    make_bad manifest-only
    printf '\n' >> "$root_abs/pkg/manifest.m5sdk"
    run_consumer "$root_rel" "$trusted" verify-only "" "$RUN/bad-manifest.out" || true
    assert_reject_case "$RUN/bad-manifest.out" "manifest-mismatch" "V-02 manifest mismatch"

    make_bad template-tamper
    printf '\n tampered template\n' >> "$root_abs/pkg/template/README.md"
    run_consumer "$root_rel" "$trusted" verify-only "" "$RUN/bad-template.out" || true
    grep -q "CONSUMER|rejected|tool-failed|" "$RUN/bad-template.out.err" || {
        cat "$RUN/bad-template.out.err" >&2
        fail "V-02 template tamper not rejected by tool"
    }
    grep -q "template tree mismatch" "$RUN/bad-template.out.err" || {
        cat "$RUN/bad-template.out.err" >&2
        fail "V-02 template tamper rejection missing named detail"
    }

    make_bad readme-tamper
    printf '\n tampered delivery readme\n' >> "$root_abs/pkg/README.md"
    run_consumer "$root_rel" "$trusted" verify-only "" "$RUN/bad-readme.out" || true
    grep -q "CONSUMER|rejected|tool-failed|" "$RUN/bad-readme.out.err" || {
        cat "$RUN/bad-readme.out.err" >&2
        fail "V-02 delivery README tamper not rejected by tool"
    }
    grep -q "delivery README mismatch" "$RUN/bad-readme.out.err" || {
        cat "$RUN/bad-readme.out.err" >&2
        fail "V-02 delivery README tamper rejection missing named detail"
    }
}

# ---------------------------------------------------------------------------
# V-03: staged update/rollback cases sharing $WORK/run/v03 state
# ---------------------------------------------------------------------------
v03_root_abs="$INSTALLED/v03"
v03_root_rel="installed/v03"

ensure_v03_versions() {
    mkdir -p "$v03_root_abs"
    if [ ! -d "$v03_root_abs/A" ]; then
        cp -R "$DELIVERY/scalar/package" "$v03_root_abs/A"
    fi
    if [ ! -d "$v03_root_abs/B" ]; then
        cp -R "$DELIVERY/auto/package" "$v03_root_abs/B"
    fi
    if [ ! -f "$RUN/v03-A-initial.closure" ]; then snapshot_closure "$v03_root_abs/A/closure" "$RUN/v03-A-initial.closure"; fi
    if [ ! -f "$RUN/orig-scalar.closure" ]; then snapshot_closure "$DELIVERY/scalar/package/closure" "$RUN/orig-scalar.closure"; fi
    if [ ! -f "$RUN/orig-auto.closure" ]; then snapshot_closure "$DELIVERY/auto/package/closure" "$RUN/orig-auto.closure"; fi
    return 0
}

case_v03_a_initial() {
    ensure_build
    ensure_v03_versions
    local trusted legal out
    trusted="$(copy_trusted scalar)"
    legal="$CONSUMER/samples/legal.at"
    out="$RUN/v03-a-initial.out"
    printf 'A\n' > "$v03_root_abs/active"
    run_consumer "$v03_root_rel" "$trusted" parse "$legal" "$out" || {
        cat "$out.err" >&2
        fail "V-03 initial A failed"
    }
    assert_parse_case "$out" "scalar" "$CONSUMER/expected/scalar__legal.txt" "V-03 initial A"
}

case_v03_bad_b_preflight() {
    ensure_build
    ensure_v03_versions
    local trusted out
    trusted="$(copy_trusted auto)"
    out="$RUN/v03-b-bad.out"
    rm -rf "$v03_root_abs/B-bad"
    cp -R "$DELIVERY/auto/package" "$v03_root_abs/B-bad"
    rm -f "$v03_root_abs/B-bad/closure/aace_gen_ast.at"
    printf 'A\n' > "$v03_root_abs/active"
    run_consumer "$v03_root_rel" "$trusted" verify-only "" "$out" "B-bad" || true
    assert_reject_case "$out" "closure-entry-mismatch" "V-03 bad B preflight"
    [ "$(cat "$v03_root_abs/active")" = "A" ] || fail "V-03 bad B preflight changed active"
}

case_v03_a_after_bad() {
    ensure_build
    ensure_v03_versions
    [ -f "$RUN/v03-a-initial.out.sections" ] || fail "prepared prerequisite missing: run v03-a-initial first"
    local trusted legal out
    trusted="$(copy_trusted scalar)"
    legal="$CONSUMER/samples/legal.at"
    out="$RUN/v03-a-after-bad.out"
    printf 'A\n' > "$v03_root_abs/active"
    run_consumer "$v03_root_rel" "$trusted" parse "$legal" "$out" || {
        cat "$out.err" >&2
        fail "V-03 A unavailable after bad B preflight"
    }
    assert_parse_case "$out" "scalar" "$CONSUMER/expected/scalar__legal.txt" "V-03 A after bad B"
    diff -u "$RUN/v03-a-initial.out.sections" "$out.sections" > "$RUN/v03-a-stable.diff" || {
        cat "$RUN/v03-a-stable.diff" >&2
        fail "V-03 A changed after bad B preflight"
    }
}

case_v03_b_adopt() {
    ensure_build
    ensure_v03_versions
    local trusted legal out preflight
    trusted="$(copy_trusted auto)"
    legal="$CONSUMER/samples/legal.at"
    out="$RUN/v03-b-good.out"
    preflight="$RUN/v03-b-preflight.out"
    printf 'A\n' > "$v03_root_abs/active"
    run_consumer "$v03_root_rel" "$trusted" verify-only "" "$preflight" "B" || {
        cat "$preflight.err" >&2
        fail "V-03 good B side-by-side preflight failed"
    }
    grep -q "CONSUMER|preflight-ok|" "$preflight" || fail "V-03 good B preflight marker missing"
    [ "$(cat "$v03_root_abs/active")" = "A" ] || fail "V-03 good B preflight changed active"
    printf 'B\n' > "$v03_root_abs/active"
    run_consumer "$v03_root_rel" "$trusted" parse "$legal" "$out" || {
        cat "$out.err" >&2
        fail "V-03 good B adoption failed"
    }
    assert_parse_case "$out" "auto" "$CONSUMER/expected/auto__legal.txt" "V-03 good B"
    grep -q "overlays=auto-file-mode modules=" "$out" || fail "V-03 B overlays identity mismatch"
    grep -q "CONSUMER|ok|active=B|config=auto|profile=auto|" "$out" || fail "V-03 B adopted identity mismatch"
    printf 'A\n' > "$v03_root_abs/active"
}

case_v03_rollback_a() {
    ensure_build
    ensure_v03_versions
    [ -f "$RUN/v03-a-initial.out" ] || fail "prepared prerequisite missing: run v03-a-initial first"
    local trusted legal out
    trusted="$(copy_trusted scalar)"
    legal="$CONSUMER/samples/legal.at"
    out="$RUN/v03-a-rollback.out"
    printf 'A\n' > "$v03_root_abs/active"
    run_consumer "$v03_root_rel" "$trusted" parse "$legal" "$out" || {
        cat "$out.err" >&2
        fail "V-03 rollback A failed"
    }
    assert_parse_case "$out" "scalar" "$CONSUMER/expected/scalar__legal.txt" "V-03 rollback A"
    diff -u "$RUN/v03-a-initial.out" "$out" > "$RUN/v03-rollback.diff" || {
        cat "$RUN/v03-rollback.diff" >&2
        fail "V-03 rollback A output differs from initial A"
    }
    snapshot_closure "$v03_root_abs/A/closure" "$RUN/v03-A-after.closure"
    cmp -s "$RUN/v03-A-initial.closure" "$RUN/v03-A-after.closure" || {
        cat "$RUN/v03-A-after.closure" >&2
        fail "V-03 installed A ten-file closure rewritten"
    }
    snapshot_closure "$v03_root_abs/B/closure" "$RUN/v03-B-after.closure"
    [ -f "$RUN/v03-B-initial.closure" ] || snapshot_closure "$DELIVERY/auto/package/closure" "$RUN/v03-B-initial.closure"
    cmp -s "$RUN/v03-B-initial.closure" "$RUN/v03-B-after.closure" || fail "V-03 installed B closure rewritten"
    snapshot_closure "$DELIVERY/auto/package/closure" "$RUN/orig-auto-after.closure"
    cmp -s "$RUN/orig-auto.closure" "$RUN/orig-auto-after.closure" || fail "V-03 original auto ten-file closure rewritten"
    snapshot_closure "$DELIVERY/scalar/package/closure" "$RUN/orig-scalar-after.closure"
    cmp -s "$RUN/orig-scalar.closure" "$RUN/orig-scalar-after.closure" || fail "V-03 original scalar ten-file closure rewritten"
}

case_v03_a_bad_initial() {
    ensure_build
    ensure_v03_versions
    local trusted bad out
    trusted="$(copy_trusted scalar)"
    bad="$CONSUMER/samples/bad.at"
    out="$RUN/v03-a-bad-initial.out"
    printf 'A\n' > "$v03_root_abs/active"
    run_consumer "$v03_root_rel" "$trusted" parse "$bad" "$out" || {
        cat "$out.err" >&2
        fail "V-03 initial A bad-input parse failed"
    }
    assert_parse_case "$out" "scalar" "$CONSUMER/expected/scalar__bad.txt" "V-03 initial A bad input"
    grep -q "STRICT|rc=-" "$out" || fail "V-03 initial A bad input not rejected by strict path"
}

case_v03_a_bad_after_bad() {
    ensure_build
    ensure_v03_versions
    [ -f "$RUN/v03-a-bad-initial.out.sections" ] || fail "prepared prerequisite missing: run v03-a-bad-initial first"
    local trusted bad out
    trusted="$(copy_trusted scalar)"
    bad="$CONSUMER/samples/bad.at"
    out="$RUN/v03-a-bad-after-bad.out"
    printf 'A\n' > "$v03_root_abs/active"
    run_consumer "$v03_root_rel" "$trusted" parse "$bad" "$out" || {
        cat "$out.err" >&2
        fail "V-03 A bad-input unavailable after bad B preflight"
    }
    assert_parse_case "$out" "scalar" "$CONSUMER/expected/scalar__bad.txt" "V-03 A bad input after bad B"
    diff -u "$RUN/v03-a-bad-initial.out.sections" "$out.sections" > "$RUN/v03-a-bad-stable.diff" || {
        cat "$RUN/v03-a-bad-stable.diff" >&2
        fail "V-03 A bad-input diagnostics changed after bad B preflight"
    }
}

case_v03_b_bad_adopt() {
    ensure_build
    ensure_v03_versions
    local trusted bad out
    trusted="$(copy_trusted auto)"
    bad="$CONSUMER/samples/bad.at"
    out="$RUN/v03-b-bad.out"
    printf 'B\n' > "$v03_root_abs/active"
    run_consumer "$v03_root_rel" "$trusted" parse "$bad" "$out" || {
        cat "$out.err" >&2
        fail "V-03 good B bad-input adoption failed"
    }
    assert_parse_case "$out" "auto" "$CONSUMER/expected/auto__bad.txt" "V-03 good B bad input"
    grep -q "STRICT|rc=-" "$out" || fail "V-03 good B bad input not rejected by strict path"
    printf 'A\n' > "$v03_root_abs/active"
}

case_v03_a_bad_rollback() {
    ensure_build
    ensure_v03_versions
    [ -f "$RUN/v03-a-bad-initial.out" ] || fail "prepared prerequisite missing: run v03-a-bad-initial first"
    local trusted bad out
    trusted="$(copy_trusted scalar)"
    bad="$CONSUMER/samples/bad.at"
    out="$RUN/v03-a-bad-rollback.out"
    printf 'A\n' > "$v03_root_abs/active"
    run_consumer "$v03_root_rel" "$trusted" parse "$bad" "$out" || {
        cat "$out.err" >&2
        fail "V-03 rollback A bad-input parse failed"
    }
    assert_parse_case "$out" "scalar" "$CONSUMER/expected/scalar__bad.txt" "V-03 rollback A bad input"
    diff -u "$RUN/v03-a-bad-initial.out" "$out" > "$RUN/v03-bad-rollback.diff" || {
        cat "$RUN/v03-bad-rollback.diff" >&2
        fail "V-03 rollback A bad-input output differs from initial A"
    }
}

# ---------------------------------------------------------------------------
# PLAN-1459 V-05: offline A->B->A upgrade with the parse cache (real PLAN-1444
# entry inside the delivered tool). A = scalar package, B = auto package: two
# independently packaged, independently trusted deliveries whose generated
# closures differ in content (source_hash/modules_digest) and in parse result.
# ---------------------------------------------------------------------------
v05_root_abs="$INSTALLED/v05"
v05_root_rel="installed/v05"
v05_cache="$RUN/v05-cache"

ensure_v05() {
    ensure_build
    mkdir -p "$v05_root_abs"
    [ -d "$v05_root_abs/A" ] || cp -R "$DELIVERY/scalar/package" "$v05_root_abs/A"
    [ -d "$v05_root_abs/B" ] || cp -R "$DELIVERY/auto/package" "$v05_root_abs/B"
}

v05_active() { printf '%s\n' "$1" > "$v05_root_abs/active"; }

# One fresh cache-aware consumer process of the active version.
v05_run() {
    # v05_run <active> <cfg> <sample> <out> [extra consumer args...]
    v05_active "$1"
    local trusted="$RUN/trusted/$2.m5sdk"
    cp "$DELIVERY/$2/trusted.m5sdk" "$trusted"
    run_consumer "$v05_root_rel" "$trusted" parse "$CONSUMER/samples/$3.at" "$4" "" \
        --cache "$v05_cache" "${@:5}"
}

# Field of the tool's CACHE line: cfield <out> <key>
cfield() { grep '^CACHE|' "$1" | tr '|' '\n' | sed -n "s/^$2=//p" | head -1; }

v05_nodes() { sed -n '/^NODES$/,/^ENDNODES$/p' "$1" | sed '1d;$d'; }

# v05_assert <out> <active> <cfg> <sample> <hit:0|1> <label>
#   sample != bad: node rows of the cache result must equal the independently
#   derived expected rows (Rust syntax runtime, `reference-nodes`).
#   sample == bad: diagnostic input is never cached; the direct parse must
#   match the fixed expected CST/DIAGS/AST block.
v05_assert() {
    local out="$1" active="$2" cfg="$3" sample="$4" hit="$5" label="$6"
    grep -q "CONSUMER|ok|active=$active|config=$cfg|" "$out" || {
        cat "$out.err" >&2; cat "$out" >&2
        fail "$label: consumer did not report ok for $active/$cfg"
    }
    grep -q '^CACHE|status=ok|' "$out" || fail "$label: CACHE status line missing"
    grep -q "M5SDK|parse|status=ok" "$out" || fail "$label: parse not ok"
    local action producer label_cache
    action="$(cfield "$out" action)"
    producer="$(cfield "$out" producer_calls)"
    label_cache="$(sed -n 's/^CONSUMER|ok|.*|cache=\([a-z]*\)|node_count=.*$/\1/p' "$out")"
    if [ "$sample" = "bad" ]; then
        [ "$action" = "direct" ] || fail "$label: bad input was cached (action=$action)"
        [ "$producer" = "1" ] || fail "$label: bad input producer_calls=$producer"
        [ "$label_cache" = "direct" ] || fail "$label: bad input cache label $label_cache"
        assert_parse_case "$out" "$cfg" "$CONSUMER/expected/${cfg}__bad.txt" "$label"
        return 0
    fi
    [ "$action" = "hit" ] || [ "$action" = "cold-isolated" ] || [ "$action" = "cold-publish" ] || {
        cat "$out.err" >&2; fail "$label: unexpected cache action $action"
    }
    if [ "$hit" = "1" ]; then
        [ "$action" = "hit" ] || fail "$label: expected a cache hit, got $action"
        [ "$producer" = "0" ] || fail "$label: hit reported producer_calls=$producer"
        [ "$(cfield "$out" admit_code)" = "0" ] || fail "$label: hit without admit_code=0"
        [ "$label_cache" = "hit" ] || fail "$label: hit label $label_cache"
    else
        [ "$action" != "hit" ] || fail "$label: expected a rebuild, got a hit"
        [ "$producer" = "1" ] || fail "$label: rebuild producer_calls=$producer"
        [ "$label_cache" = "cold" ] || fail "$label: rebuild label $label_cache"
    fi
    v05_nodes "$out" > "$out.nodes"
    diff -u "$CONSUMER/expected/${cfg}__${sample}.nodes" "$out.nodes" > "$out.nodes.diff" || {
        cat "$out.nodes.diff" >&2
        fail "$label: cached node rows differ from the independent reference"
    }
    [ "$(wc -l < "$out.nodes")" = "$(cfield "$out" node_count)" ] || fail "$label: node_count mismatch"
}

# Shared-state note: the cases run in the documented order. v05-a-cold resets
# the cache; gen0 = A, gen1 = B, gen2 = A (rollback). The inject and corrupt
# cases rely on gen1 being B's intact generation, so they precede the reject
# group; the interrupt/restart cases reset the cache again and come last.
# V-05 traced variant: the forbidden-path check also covers the cache path.
v05_run_traced() {
    # v05_run_traced <active> <cfg> <sample> <out>
    v05_active "$1"
    local trusted="$RUN/trusted/$2.m5sdk" out="$4"
    cp "$DELIVERY/$2/trusted.m5sdk" "$trusted"
    command -v strace >/dev/null 2>&1 || fail "V-05 traced case requires strace"
    local trace="$out.trace" tmpdir="$RUN/tmp-trace-v05-$$"
    rm -rf "$tmpdir"; mkdir -p "$tmpdir"
    set +e
    ( cd "$CONSUMER" && env -i \
        PATH="$PATH" HOME="$RUN/home" CARGO_HOME="$RUN/cargo-home" TMPDIR="$tmpdir" \
        strace -f -e trace=%file,execve -o "$trace" \
        "$CONSUMER_BIN" --install-root "$v05_root_rel" --trusted "$trusted" \
          --source "$CONSUMER/samples/$3.at" --cache "$v05_cache" ) >"$out" 2>"$out.err"
    local rc=$?
    set -e
    rm -rf "$tmpdir"
    [ "$rc" -eq 0 ] || { cat "$out.err" >&2; fail "V-05 traced parse failed"; }
    grep -Fq "$v05_cache/" "$trace" || fail "V-05 trace missing cache store access"
    for f in "${FORBID[@]}" "$DELIVERY"; do
        if grep -Fq "$f" "$trace"; then
            grep -F "$f" "$trace" >&2 || true
            fail "V-05 hidden read of forbidden path: $f"
        fi
    done
}

case_v05_a_cold() {
    ensure_v05
    rm -rf "$v05_cache"; mkdir -p "$v05_cache"
    local out="$RUN/v05-a-cold.out"
    v05_run A scalar legal "$out"
    v05_assert "$out" A scalar legal 0 "V-05 A cold"
    [ "$(cfield "$out" restore)" = "no-store" ] || fail "V-05 A cold restore=$(cfield "$out" restore)"
    [ "$(cfield "$out" gen)" = "gen0" ] || fail "V-05 A cold generation $(cfield "$out" gen)"
    [ "$(cat "$v05_cache/visible")" = "$v05_cache/gen0/store" ] || fail "V-05 A cold pointer not switched to gen0"
    printf '%s\n' "$(cfield "$out" record_sha)" > "$RUN/v05-a-cold.record_sha"
}

case_v05_a_hit() {
    ensure_v05
    local out="$RUN/v05-a-hit.out"
    v05_run_traced A scalar legal "$out"
    v05_assert "$out" A scalar legal 1 "V-05 A hit"
    [ "$(cfield "$out" gen)" = "gen0" ] || fail "V-05 A hit generation $(cfield "$out" gen)"
    [ "$(cfield "$out" record_sha)" = "$(cat "$RUN/v05-a-cold.record_sha")" ] || fail "V-05 A hit record differs from the cold-built record"
}

case_v05_a_bad_direct() {
    ensure_v05
    local out="$RUN/v05-a-bad-direct.out"
    v05_run A scalar bad "$out"
    v05_assert "$out" A scalar bad 0 "V-05 A bad"
}

case_v05_b_preflight() {
    ensure_v05
    local out="$RUN/v05-b-preflight.out"
    v05_active A
    run_consumer "$v05_root_rel" "$RUN/trusted/auto.m5sdk" verify-only "" "$out" "B" || {
        cat "$out.err" >&2; fail "V-05 B candidate preflight failed"
    }
    grep -q "CONSUMER|preflight-ok|active=B|" "$out" || fail "V-05 B preflight marker missing"
    [ "$(cat "$v05_root_abs/active")" = "A" ] || fail "V-05 B preflight changed active"
}

case_v05_b_adopt_cold() {
    ensure_v05
    local out="$RUN/v05-b-adopt-cold.out"
    v05_run B auto legal "$out"
    v05_assert "$out" B auto legal 0 "V-05 B adopted"
    # The record at this input slot was published by A: the real admission
    # refuses it (8 = frontend mismatch) instead of a cross-version hit.
    [ "$(cfield "$out" restore)" = "found" ] || fail "V-05 B restore=$(cfield "$out" restore)"
    [ "$(cfield "$out" admit_code)" = "8" ] || fail "V-05 B did not refuse the A record (admit_code=$(cfield "$out" admit_code))"
    [ "$(cfield "$out" axis)" = "2" ] || fail "V-05 B refusal axis $(cfield "$out" axis)"
    [ "$(cfield "$out" gen)" = "gen1" ] || fail "V-05 B isolated generation $(cfield "$out" gen)"
    printf '%s\n' "$(cfield "$out" record_sha)" > "$RUN/v05-b-cold.record_sha"
}

case_v05_b_hit() {
    ensure_v05
    local out="$RUN/v05-b-hit.out"
    v05_run_traced B auto legal "$out"
    v05_assert "$out" B auto legal 1 "V-05 B hit"
    [ "$(cfield "$out" gen)" = "gen1" ] || fail "V-05 B hit generation $(cfield "$out" gen)"
    [ "$(cfield "$out" record_sha)" = "$(cat "$RUN/v05-b-cold.record_sha")" ] || fail "V-05 B hit record differs from the B cold-built record"
}

case_v05_b_bad_direct() {
    ensure_v05
    local out="$RUN/v05-b-bad-direct.out"
    v05_run B auto bad "$out"
    v05_assert "$out" B auto bad 0 "V-05 B bad"
}

case_v05_rollback_a_cold() {
    ensure_v05
    local out="$RUN/v05-rollback-a-cold.out"
    v05_run A scalar legal "$out"
    v05_assert "$out" A scalar legal 0 "V-05 rollback A"
    [ "$(cfield "$out" admit_code)" = "8" ] || fail "V-05 rollback A did not refuse the B record"
    [ "$(cfield "$out" gen)" = "gen2" ] || fail "V-05 rollback A generation $(cfield "$out" gen)"
    printf '%s\n' "$(cfield "$out" record_sha)" > "$RUN/v05-a-rollback.record_sha"
}

case_v05_rollback_a_hit() {
    ensure_v05
    local out="$RUN/v05-rollback-a-hit.out"
    v05_run A scalar legal "$out"
    v05_assert "$out" A scalar legal 1 "V-05 rollback A hit"
    [ "$(cfield "$out" gen)" = "gen2" ] || fail "V-05 rollback A hit generation $(cfield "$out" gen)"
    [ "$(cfield "$out" record_sha)" = "$(cat "$RUN/v05-a-rollback.record_sha")" ] || fail "V-05 rollback A hit record differs"
    # Same frontend generation as the first A build: identical bound identity.
    local key
    for key in record_key frontend_key build_key bound_key fact_key; do
        [ "$(cfield "$RUN/v05-rollback-a-cold.out" "$key")" = "$(cfield "$RUN/v05-a-cold.out" "$key")" ] || {
            fail "V-05 rollback A $key differs from the first A generation"
        }
    done
}

case_v05_rollback_a_bad() {
    ensure_v05
    local out="$RUN/v05-rollback-a-bad.out"
    v05_run A scalar bad "$out"
    v05_assert "$out" A scalar bad 0 "V-05 rollback A bad"
    diff -u "$RUN/v05-a-bad-direct.out.sections" "$out.sections" > "$out.stable.diff" || {
        cat "$out.stable.diff" >&2
        fail "V-05 A bad-input diagnostics changed after B and rollback"
    }
}

# Candidate B tampered in one dimension, preflighted while A stays active;
# afterwards A's legal (cache hit) and bad (direct) results and the active
# identity are unchanged. Each step is a fresh process.
v05_reject() {
    # v05_reject <name> <expected rejection> <setup function> <tool-side detail or ->
    ensure_v05
    local name="$1" code="$2" setup="$3" detail="$4"
    local trusted="$RUN/trusted/v05-cand.m5sdk"
    rm -rf "$v05_root_abs/B-cand"
    cp -R "$DELIVERY/auto/package" "$v05_root_abs/B-cand"
    cp "$DELIVERY/auto/trusted.m5sdk" "$trusted"
    v05_active A
    "$setup" "$v05_root_abs/B-cand" "$trusted"
    local out="$RUN/v05-reject-$name.out"
    run_consumer "$v05_root_rel" "$trusted" verify-only "" "$out" "B-cand" || true
    assert_reject_case "$out" "$code" "V-05 reject $name"
    if [ "$detail" != "-" ]; then
        grep -q "$detail" "$out.err" || fail "V-05 reject $name missing detail: $detail"
    fi
    [ "$(cat "$v05_root_abs/active")" = "A" ] || fail "V-05 reject $name changed active"
    rm -rf "$v05_root_abs/B-cand"
    local hit="$RUN/v05-reject-$name-a.out" bad="$RUN/v05-reject-$name-a-bad.out"
    v05_run A scalar legal "$hit"
    v05_assert "$hit" A scalar legal 1 "V-05 after reject $name: A legal"
    # The bad-input check is the plain direct parse (the fixed expected block).
    run_consumer "$v05_root_rel" "$RUN/trusted/scalar.m5sdk" parse "$CONSUMER/samples/bad.at" "$bad" || {
        cat "$bad.err" >&2; fail "V-05 after reject $name: A bad-input parse failed"
    }
    assert_parse_case "$bad" scalar "$CONSUMER/expected/scalar__bad.txt" "V-05 after reject $name: A bad"
    diff -u "$RUN/v05-a-bad-direct.out.sections" "$bad.sections" > "$bad.stable.diff" || {
        cat "$bad.stable.diff" >&2
        fail "V-05 after reject $name: A diagnostics changed"
    }
}

v05_setup_host() { sed -i -e 's|^runtime_host .*|runtime_host linux/x86_64|' -e 's|^target .*|target x86_64-unknown-linux-gnu|' "$1/manifest.m5sdk" "$2"; }
v05_setup_target() { sed -i 's|^target .*|target x86_64-unknown-linux-gnu|' "$1/manifest.m5sdk" "$2"; }
v05_setup_config() { sed -i -e 's|^config auto|config scalar|' -e 's|^profile auto|profile scalar|' -e 's|^overlays auto-file-mode|overlays none|' "$1/manifest.m5sdk" "$2"; }
v05_setup_content() { tamper_generated_and_rewrite_inner "$1/closure"; }
v05_setup_outer() { tamper_generated_and_rewrite_inner "$1/closure"; resign_outer_manifest "$1" "$2"; }
v05_setup_same_path() {
    # The candidate path holds A's (scalar) content under B's (auto) trusted manifest.
    rm -rf "$1"
    cp -R "$DELIVERY/scalar/package" "$1"
}

case_v05_reject_host() { v05_reject host host-mismatch v05_setup_host -; }
case_v05_reject_target() { v05_reject target host-mismatch v05_setup_target "SDK target"; }
case_v05_reject_config() { v05_reject config tool-failed v05_setup_config "generated module validation failed"; }
case_v05_reject_content() { v05_reject content closure-sha-mismatch v05_setup_content -; }
case_v05_reject_outer_manifest() { v05_reject outer-manifest tool-failed v05_setup_outer "generated module validation failed"; }
case_v05_reject_same_path() { v05_reject same-path manifest-mismatch v05_setup_same_path -; }

# Power loss at a named point of the first-ever publish (fresh cache): the
# process exits 70 and nothing further runs. The installed A stays usable.
v05_interrupt() {
    # v05_interrupt <stage>
    ensure_v05
    rm -rf "$v05_cache"; mkdir -p "$v05_cache"
    local out="$RUN/v05-interrupt-$1.out"
    # The interrupted process exits non-zero by design.
    v05_run A scalar legal "$out" --interrupt "$1" || true
    grep -q "M5SDK|interrupt|stage=$1" "$out.err" || { cat "$out.err" >&2; fail "V-05 interrupt $1 not reached"; }
    grep -q "exit Some(70)" "$out.err" || fail "V-05 interrupt $1 exit code"
    grep -q "CONSUMER|rejected|tool-failed|" "$out.err" || fail "V-05 interrupt $1 consumer status"
    [ ! -f "$v05_cache/visible" ] && [ ! -s "$v05_cache/visible" ] || fail "V-05 interrupt $1 switched the pointer"
    [ -d "$v05_cache/gen0/store" ] || fail "V-05 interrupt $1 left no generation directory"
    # The interrupted publish never became visible; A's direct result is intact.
    local direct="$RUN/v05-interrupt-$1-direct.out"
    v05_active A
    run_consumer "$v05_root_rel" "$RUN/trusted/scalar.m5sdk" parse "$CONSUMER/samples/legal.at" "$direct" || {
        cat "$direct.err" >&2; fail "V-05 interrupt $1: A unusable"
    }
    assert_parse_case "$direct" scalar "$CONSUMER/expected/scalar__legal.txt" "V-05 after interrupt $1"
}

v05_restart() {
    # v05_restart <stage>
    ensure_v05
    local out="$RUN/v05-restart-$1.out" hit="$RUN/v05-restart-$1-hit.out"
    v05_run A scalar legal "$out"
    v05_assert "$out" A scalar legal 0 "V-05 restart after $1"
    # The torn gen0 is never reused: the restart builds into the next generation.
    [ "$(cfield "$out" restore)" = "no-store" ] || fail "V-05 restart after $1 restore=$(cfield "$out" restore)"
    [ "$(cfield "$out" gen)" = "gen1" ] || fail "V-05 restart after $1 generation $(cfield "$out" gen)"
    [ "$(cat "$v05_cache/visible")" = "$v05_cache/gen1/store" ] || fail "V-05 restart after $1 pointer"
    printf '%s\n' "$(cfield "$out" record_sha)" > "$RUN/v05-restart-$1.record_sha"
    v05_run A scalar legal "$hit"
    v05_assert "$hit" A scalar legal 1 "V-05 restart after $1: hit"
    [ "$(cfield "$hit" record_sha)" = "$(cat "$RUN/v05-restart-$1.record_sha")" ] || fail "V-05 restart after $1: hit record differs"
}

case_v05_interrupt_after_record() { v05_interrupt after-record; }
case_v05_restart_after_record() { v05_restart after-record; }
case_v05_interrupt_after_root() { v05_interrupt after-root; }
case_v05_restart_after_root() { v05_restart after-root; }

# A corrupted visible store (one flipped byte in a content block) is refused
# without any read of its records; the rebuild goes to an isolated generation.
case_v05_corrupt_store() {
    ensure_v05
    local visible gen out="$RUN/v05-corrupt-store.out" hit="$RUN/v05-corrupt-store-hit.out"
    visible="$(cat "$v05_cache/visible")"
    gen="$(basename "$(dirname "$visible")")"
    local block
    block="$(find "$visible/blocks" -type f -printf '%s %p\n' | sort -n | tail -1 | cut -d' ' -f2-)"
    [ -n "$block" ] || fail "V-05 corrupt: no content block in the visible store"
    cp "$block" "$RUN/v05-corrupt-store.block.orig"
    printf '\xa5' | dd of="$block" bs=1 seek=64 conv=notrunc status=none
    [ "$(cat "$v05_cache/visible")" = "$visible" ] || fail "V-05 corrupt: pointer moved"
    v05_run A scalar legal "$out"
    v05_assert "$out" A scalar legal 0 "V-05 corrupt store"
    case "$(cfield "$out" restore)" in
        store-corrupt*) ;;
        *) fail "V-05 corrupt store not refused: restore=$(cfield "$out" restore)" ;;
    esac
    [ "$(cfield "$out" producer_calls)" = "1" ] || fail "V-05 corrupt store used without rebuild"
    [ "$(cfield "$out" gen)" != "$gen" ] || fail "V-05 corrupt store rebuilt into the corrupt generation"
    v05_run A scalar legal "$hit"
    v05_assert "$hit" A scalar legal 1 "V-05 corrupt store: hit after repair"
    [ "$(cfield "$out" record_sha)" = "$(cfield "$hit" record_sha)" ] || fail "V-05 corrupt store: hit record differs from the repaired record"
    [ "$(v05_nodes "$hit")" = "$(v05_nodes "$out")" ] || fail "V-05 corrupt store: node rows differ after repair"
    if cmp -s "$block" "$RUN/v05-corrupt-store.block.orig"; then
        fail "V-05 corrupt: test did not change the block"
    fi
}

# Explicit wrong-generation injection: the pointer names a generation that
# holds only the OTHER version's record for this input.
case_v05_inject_wrong_generation() {
    ensure_v05
    local out="$RUN/v05-inject.out" hit="$RUN/v05-inject-hit.out" bgen
    # gen1 was published by B; name it visible while A is active (a managed
    # store is bound to its own path, so the injection moves the pointer, not
    # the store).
    [ -d "$v05_cache/gen1/store" ] || fail "V-05 inject: B generation gen1 missing"
    printf '%s\n' "$v05_cache/gen1/store" > "$v05_cache/visible"
    v05_run A scalar legal "$out"
    v05_assert "$out" A scalar legal 0 "V-05 injected wrong generation"
    [ "$(cfield "$out" restore)" = "found" ] || fail "V-05 inject restore=$(cfield "$out" restore)"
    [ "$(cfield "$out" admit_code)" = "8" ] || fail "V-05 inject: A used B's record (admit_code=$(cfield "$out" admit_code))"
    [ "$(cfield "$out" gen)" != "gen1" ] || fail "V-05 inject: rebuilt into the injected generation"
    v05_run A scalar legal "$hit"
    v05_assert "$hit" A scalar legal 1 "V-05 inject: hit after isolation"
    [ "$(cfield "$hit" gen)" = "$(cfield "$out" gen)" ] || fail "V-05 inject: hit not in the isolated generation"
    for key in record_key frontend_key build_key bound_key fact_key; do
        [ "$(cfield "$out" "$key")" = "$(cfield "$RUN/v05-a-cold.out" "$key")" ] || {
            fail "V-05 inject: isolated A $key is not the first A generation's"
        }
    done
    diff -u <(v05_nodes "$RUN/v05-a-cold.out") <(v05_nodes "$hit") > "$hit.gen.diff" || {
        cat "$hit.gen.diff" >&2
        fail "V-05 inject: A rows after isolation differ from the first A generation"
    }
}

case_start
case "$CASE" in
    build)
        ensure_build
        ;;
    v01-scalar-legal) case_v01_parse scalar legal legal "V-01 scalar legal" ;;
    v01-scalar-bad) case_v01_parse scalar bad bad "V-01 scalar bad" ;;
    v01-auto-legal) case_v01_parse auto legal legal "V-01 auto legal" ;;
    v01-auto-script) case_v01_parse auto script script "V-01 auto script" ;;
    v01-auto-bad) case_v01_parse auto bad bad "V-01 auto bad" ;;
    v01-auto-plain-legal) case_v01_parse auto-plain legal legal "V-01 auto-plain legal" ;;
    v01-auto-plain-script) case_v01_parse auto-plain script script "V-01 auto-plain script" ;;
    v01-auto-plain-bad) case_v01_parse auto-plain bad bad "V-01 auto-plain bad" ;;
    v01-script-distinction) case_v01_script_distinction ;;
    v02-rejections) case_v02_rejections ;;
    v03-a-initial) case_v03_a_initial ;;
    v03-a-bad-initial) case_v03_a_bad_initial ;;
    v03-bad-b-preflight) case_v03_bad_b_preflight ;;
    v03-a-after-bad) case_v03_a_after_bad ;;
    v03-a-bad-after-bad) case_v03_a_bad_after_bad ;;
    v03-b-adopt) case_v03_b_adopt ;;
    v03-b-bad-adopt) case_v03_b_bad_adopt ;;
    v03-rollback-a) case_v03_rollback_a ;;
    v03-a-bad-rollback) case_v03_a_bad_rollback ;;
    v05-a-cold) case_v05_a_cold ;;
    v05-a-hit) case_v05_a_hit ;;
    v05-a-bad-direct) case_v05_a_bad_direct ;;
    v05-b-preflight) case_v05_b_preflight ;;
    v05-b-adopt-cold) case_v05_b_adopt_cold ;;
    v05-b-hit) case_v05_b_hit ;;
    v05-b-bad-direct) case_v05_b_bad_direct ;;
    v05-rollback-a-cold) case_v05_rollback_a_cold ;;
    v05-rollback-a-hit) case_v05_rollback_a_hit ;;
    v05-rollback-a-bad) case_v05_rollback_a_bad ;;
    v05-reject-host) case_v05_reject_host ;;
    v05-reject-target) case_v05_reject_target ;;
    v05-reject-config) case_v05_reject_config ;;
    v05-reject-content) case_v05_reject_content ;;
    v05-reject-outer-manifest) case_v05_reject_outer_manifest ;;
    v05-reject-same-path) case_v05_reject_same_path ;;
    v05-interrupt-after-record) case_v05_interrupt_after_record ;;
    v05-restart-after-record) case_v05_restart_after_record ;;
    v05-interrupt-after-root) case_v05_interrupt_after_root ;;
    v05-restart-after-root) case_v05_restart_after_root ;;
    v05-corrupt-store) case_v05_corrupt_store ;;
    v05-inject-wrong-generation) case_v05_inject_wrong_generation ;;
    *) echo "unknown case: $CASE" >&2; usage ;;
esac
case_end
