#!/usr/bin/env bash
# PLAN-1442: isolated offline consumer acceptance for the M5 generated frontend SDK.
# Run the delivered copy from a blank consumer directory copied out of the SDK template.
# Every named case is a single fresh-process verification; run them in the order shown
# in README.md (V-03 cases share the staged install root under --work).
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
    local root_arg="$1" trusted="$2" mode="$3" source="${4:-}" out="$5" version="${6:-}"
    local tmpdir="$RUN/tmp-$CASE-$$"
    rm -rf "$tmpdir"
    mkdir -p "$tmpdir"
    local -a args=(--install-root "$root_arg")
    if [ -n "$version" ]; then
        args+=(--version "$version")
    fi
    args+=(--trusted "$trusted")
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
    *) echo "unknown case: $CASE" >&2; usage ;;
esac
case_end
