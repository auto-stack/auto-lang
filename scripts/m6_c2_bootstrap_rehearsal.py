#!/usr/bin/env python3
"""PLAN-1494 (M6 C2): Spark Linux ARM64 relocated offline bootstrap rehearsal,
three named negative controls with recovery re-run, and four consumer replays.

Usage:
    CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=8 python3 -B scripts/m6_c2_bootstrap_rehearsal.py prepare --root "$P/c2"
    CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=8 python3 -B scripts/m6_c2_bootstrap_rehearsal.py rehearse --root "$P/c2" --out "$P/run"
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
from time import monotonic

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
TARGET = "aarch64-unknown-linux-gnu"
EXPECTED_ABI = "aapcs64"
PREPARED_SCHEMA = "m6.c2-prepared/1"
REPORT_SCHEMA = "m6.c2-bootstrap-rehearsal/1"
DEPS_LOCK_SCHEMA = "m6.c2-relocated-deps-lock/1"

CAPS_BULK = ["foreign.scalar", "foreign.resource", "console.stdout"]

# Import exact same-source Auto programs from PLAN-1474 so C2 proves verbatim same-source continuity.
sys.path.insert(0, str(SCRIPT_DIR))
from m6_bulk_bindings import (  # noqa: E402
    V01_BULK_SRC,
    V02_WRITABLE_SRC,
    V03_RESOURCE_SRC,
    verify_fixture_and_approval,
)

# ---------------------------------------------------------------------------
# Pure-std Rust source for relocated standalone `c2-driver` (ZERO external crates)
# ---------------------------------------------------------------------------

C2_DRIVER_RS = r'''use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
#[cfg(unix)]
use std::os::unix::process::ExitStatusExt;

// ---------------------------------------------------------------------------
// Minimal FIPS 180-4 SHA-256 (pure std, zero external crates)
// ---------------------------------------------------------------------------

const K256: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(((data.len() + 9 + 63) / 64) * 64);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K256[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    Ok(sha256_hex(&bytes))
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

// ---------------------------------------------------------------------------
// Simple structured lock parser (`deps-lock.tsv` + JSON field check)
// ---------------------------------------------------------------------------

struct DepEntry {
    kind: String,
    name: String,
    rel_path: String,
    version: String,
    expected_sha256: String,
    descriptor_rel: String,
}

fn extract_json_string_field(text: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let pos = text.find(&needle)?;
    let rest = &text[pos + needle.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    if !after.starts_with('"') {
        return None;
    }
    let bytes = after.as_bytes();
    let mut i = 1usize;
    let mut out = String::new();
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            out.push(bytes[i + 1] as char);
            i += 2;
            continue;
        }
        if bytes[i] == b'"' {
            return Some(out);
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    None
}

fn load_deps_manifest(root: &Path) -> Result<(Vec<DepEntry>, String, String, String), String> {
    let raw = fs::read_to_string(root.join("deps-lock.tsv"))
        .map_err(|e| format!("read deps-lock.tsv: {e}"))?;
    let mut entries = Vec::new();
    let mut m5ps_tool = String::new();
    let mut m5ps_frontend_dir = String::new();
    let mut m5ps_frontend_id = String::new();
    for line in raw.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        match cols[0] {
            "lib" if cols.len() == 6 => {
                entries.push(DepEntry {
                    kind: "native_lib".into(),
                    name: cols[1].into(),
                    rel_path: cols[2].into(),
                    version: cols[3].into(),
                    expected_sha256: cols[4].into(),
                    descriptor_rel: cols[5].into(),
                });
            }
            "binding" if cols.len() == 4 => {
                entries.push(DepEntry {
                    kind: "binding".into(),
                    name: cols[1].into(),
                    rel_path: cols[2].into(),
                    version: String::new(),
                    expected_sha256: cols[3].into(),
                    descriptor_rel: String::new(),
                });
            }
            "service" if cols.len() == 4 => {
                m5ps_tool = cols[1].into();
                m5ps_frontend_dir = cols[2].into();
                m5ps_frontend_id = cols[3].into();
            }
            _ => return Err(format!("invalid deps-lock.tsv line: {line}")),
        }
    }
    Ok((entries, m5ps_tool, m5ps_frontend_dir, m5ps_frontend_id))
}

fn pre_dispatch_verify(root: &Path, entries: &[DepEntry]) -> Result<usize, (i32, String)> {
    let mut checked = 0usize;
    for entry in entries {
        let abs = root.join(&entry.rel_path);
        if !abs.is_file() {
            let msg = format!(
                "{{\"status\":\"rejected\",\"error_code\":\"C2_PRE_DISPATCH_MISSING_DEP\",\"stage\":\"pre_dispatch_verify\",\"artifact\":{},\"provider_calls_dispatched\":0}}",
                json_escape(&entry.rel_path)
            );
            return Err((11, msg));
        }
        if !entry.descriptor_rel.is_empty() && !entry.version.is_empty() {
            let desc_path = root.join(&entry.descriptor_rel);
            let desc_text = fs::read_to_string(&desc_path).map_err(|_| {
                (
                    11,
                    format!(
                        "{{\"status\":\"rejected\",\"error_code\":\"C2_PRE_DISPATCH_MISSING_DEP\",\"stage\":\"pre_dispatch_verify\",\"artifact\":{},\"provider_calls_dispatched\":0}}",
                        json_escape(&entry.descriptor_rel)
                    ),
                )
            })?;
            let actual_ver = extract_json_string_field(&desc_text, "version").unwrap_or_default();
            if actual_ver != entry.version {
                let msg = format!(
                    "{{\"status\":\"rejected\",\"error_code\":\"C2_VERSION_MISMATCH\",\"stage\":\"pre_dispatch_verify\",\"artifact\":{},\"expected_version\":{},\"actual_version\":{},\"provider_calls_dispatched\":0}}",
                    json_escape(&entry.descriptor_rel),
                    json_escape(&entry.version),
                    json_escape(&actual_ver)
                );
                return Err((12, msg));
            }
        }
        let actual = sha256_file(&abs).map_err(|e| {
            (
                11,
                format!(
                    "{{\"status\":\"rejected\",\"error_code\":\"C2_PRE_DISPATCH_READ_ERROR\",\"stage\":\"pre_dispatch_verify\",\"detail\":{},\"provider_calls_dispatched\":0}}",
                    json_escape(&e)
                ),
            )
        })?;
        if actual != entry.expected_sha256 {
            let msg = format!(
                "{{\"status\":\"rejected\",\"error_code\":\"C2_IDENTITY_MISMATCH\",\"stage\":\"pre_dispatch_verify\",\"artifact\":{},\"expected_sha256\":{},\"actual_sha256\":{},\"provider_calls_dispatched\":0}}",
                json_escape(&entry.rel_path),
                json_escape(&entry.expected_sha256),
                json_escape(&actual)
            );
            return Err((12, msg));
        }
        checked += 1;
    }
    Ok(checked)
}

// ---------------------------------------------------------------------------
// A2R binary execution
// ---------------------------------------------------------------------------

struct A2rRun {
    value: i64,
    lines: Vec<String>,
}

fn run_sibling_a2r(bin_dir: &Path, name: &str) -> Result<A2rRun, String> {
    let exe = bin_dir.join(name);
    let out = Command::new(&exe)
        .env_remove("LD_LIBRARY_PATH")
        .output()
        .map_err(|e| format!("spawn {}: {e}", exe.display()))?;
    if !out.status.success() {
        return Err(format!(
            "{name} exited non-zero {:?}: stderr={}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let text = String::from_utf8(out.stdout).map_err(|e| format!("{name} utf8: {e}"))?;
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let last = lines
        .pop()
        .ok_or_else(|| format!("{name} produced empty stdout"))?;
    let val_str = last
        .strip_prefix("value:")
        .ok_or_else(|| format!("{name} missing value: line, got `{last}`"))?;
    let value: i64 = val_str
        .trim()
        .parse()
        .map_err(|e| format!("{name} bad value `{val_str}`: {e}"))?;
    Ok(A2rRun { value, lines })
}

// ---------------------------------------------------------------------------
// M5PS/1 persistent session client (pure std, zero external crates)
// ---------------------------------------------------------------------------

const MAIN_GOOD: &str = "use ws.util.hello\nfn main() int { return hello() }\n";
const UTIL_GOOD: &str = "pub fn hello() int { return 1 }\n";
const UTIL_BAD: &str = "pub fn hello() int { return nosuch }\n";

fn m5ps_escape(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for &b in bytes {
        match b {
            b'\\' => out.extend_from_slice(b"\\\\"),
            b'\n' => out.extend_from_slice(b"\\n"),
            b'\r' => out.extend_from_slice(b"\\r"),
            b'\t' => out.extend_from_slice(b"\\t"),
            _ => out.push(b),
        }
    }
    out
}

fn m5ps_unescape(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'\\' {
            out.push(bytes[i]);
            i += 1;
            continue;
        }
        let next = *bytes.get(i + 1).ok_or_else(|| "bad-escape".to_string())?;
        out.push(match next {
            b'\\' => b'\\',
            b'n' => b'\n',
            b'r' => b'\r',
            b't' => b'\t',
            _ => return Err("bad-escape".into()),
        });
        i += 2;
    }
    Ok(out)
}

fn m5ps_record_fields(line: &[u8]) -> Result<Vec<String>, String> {
    let mut fields = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < line.len() {
        match line[i] {
            b'\\' => i += 2,
            b'\t' => {
                let dec = m5ps_unescape(&line[start..i])?;
                fields.push(String::from_utf8(dec).map_err(|_| "bad-utf8".to_string())?);
                start = i + 1;
                i += 1;
            }
            _ => i += 1,
        }
    }
    let dec = m5ps_unescape(&line[start..])?;
    fields.push(String::from_utf8(dec).map_err(|_| "bad-utf8".to_string())?);
    Ok(fields)
}

fn push_m5ps_line(out: &mut Vec<u8>, fields: &[&[u8]]) {
    for (idx, f) in fields.iter().enumerate() {
        if idx > 0 {
            out.push(b'\t');
        }
        out.extend(m5ps_escape(f));
    }
    out.push(b'\n');
}

fn byte_span_to_utf16(src: &str, start: usize, end: usize) -> (usize, usize, usize, usize) {
    let mut line = 0usize;
    let mut col = 0usize;
    let mut sl = 0usize;
    let mut sc = 0usize;
    let mut el = 0usize;
    let mut ec = 0usize;
    for (idx, ch) in src.char_indices() {
        if idx == start {
            sl = line;
            sc = col;
        }
        if idx == end {
            el = line;
            ec = col;
        }
        if ch == '\n' {
            line += 1;
            col = 0;
        } else {
            col += ch.len_utf16();
        }
    }
    if start == src.len() {
        sl = line;
        sc = col;
    }
    if end == src.len() {
        el = line;
        ec = col;
    }
    (sl, sc, el, ec)
}

struct M5psConn {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
}

struct M5psReply {
    status: String,
    code: String,
    payload: String,
}

impl M5psConn {
    fn spawn(tool: &Path, frontend: &Path, snap_root: &Path) -> Result<Self, String> {
        let mut child = Command::new(tool)
            .args(["serve", "--frontend"])
            .arg(frontend)
            .arg("--snap-root")
            .arg(snap_root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("spawn m5-project-session {}: {e}", tool.display()))?;
        let stdin = child.stdin.take();
        let stdout = BufReader::new(child.stdout.take().ok_or("missing stdout")?);
        Ok(Self { child, stdin, stdout })
    }

    fn send_body(&mut self, body: &[u8]) -> Result<M5psReply, String> {
        let mut frame = format!("M5PS/1 request {}\n", body.len()).into_bytes();
        frame.extend_from_slice(body);
        let stdin = self.stdin.as_mut().ok_or("stdin closed")?;
        stdin.write_all(&frame).map_err(|e| format!("transport-write: {e}"))?;
        stdin.flush().map_err(|e| format!("transport-flush: {e}"))?;

        let mut header = Vec::new();
        let n = self
            .stdout
            .read_until(b'\n', &mut header)
            .map_err(|e| format!("transport-read-header: {e}"))?;
        if n == 0 {
            return Err("transport-eof: service closed stdout".into());
        }
        if header.last() == Some(&b'\n') {
            header.pop();
        }
        let h = String::from_utf8(header).map_err(|_| "bad-header-utf8".to_string())?;
        let parts: Vec<&str> = h.split(' ').collect();
        if parts.len() != 5 || parts[0] != "M5PS/1" || parts[4].len() != 64 {
            return Err(format!("bad-header: {h}"));
        }
        let len: usize = parts[3].parse().map_err(|_| "bad-length".to_string())?;
        let mut resp_body = vec![0u8; len];
        self.stdout
            .read_exact(&mut resp_body)
            .map_err(|e| format!("transport-truncated: {e}"))?;
        let mut trailer = Vec::new();
        self.stdout
            .read_until(b'\n', &mut trailer)
            .map_err(|e| format!("transport-trailer: {e}"))?;
        let want_trailer = format!("M5PS/1 end {}\n", &parts[4][..16]);
        if trailer != want_trailer.as_bytes() {
            return Err("bad-trailer".into());
        }
        let payload = String::from_utf8(resp_body).map_err(|_| "bad-payload-utf8".to_string())?;
        Ok(M5psReply {
            status: parts[1].to_string(),
            code: parts[2].to_string(),
            payload,
        })
    }

    fn kill_and_reap_keeping_pipes(&mut self) -> (u32, Option<i32>) {
        let pid = self.child.id();
        let _ = self.child.kill();
        let status = self.child.wait().ok();
        #[cfg(unix)]
        let sig = status.and_then(|s| s.signal());
        #[cfg(not(unix))]
        let sig = None;
        (pid, sig)
    }

    fn shutdown_clean(mut self) -> Result<i32, String> {
        drop(self.stdin.take());
        let status = self.child.wait().map_err(|e| format!("wait child: {e}"))?;
        Ok(status.code().unwrap_or(-1))
    }
}

fn parse_m5ps_kv(payload: &str) -> (BTreeMap<String, String>, Vec<(String, String, usize, usize, String)>) {
    let mut kv = BTreeMap::new();
    let mut diags = Vec::new();
    let mut in_check = false;
    for line in payload.lines() {
        if line == "---check---" {
            in_check = true;
            continue;
        }
        if line == "---end---" {
            in_check = false;
            continue;
        }
        if line.is_empty() || line == "M5PS-AUTO/1" || line == "M4PC-AUTO/1" {
            continue;
        }
        if let Ok(fields) = m5ps_record_fields(line.as_bytes()) {
            if in_check {
                if fields.len() == 10 && fields[0] == "diag" {
                    if let Some((a, b)) = fields[5].split_once("..") {
                        if let (Ok(s), Ok(e)) = (a.parse::<usize>(), b.parse::<usize>()) {
                            diags.push((
                                fields[3].clone(),
                                fields[4].clone(),
                                s,
                                e,
                                fields[9].clone(),
                            ));
                        }
                    }
                }
            } else if fields.len() >= 2 {
                kv.insert(fields[0].clone(), fields[1].clone());
            }
        }
    }
    (kv, diags)
}

fn build_check_body(token: i64, req_id: &str, frontend_id: &str, util_ver: i64, util_src: &str) -> Vec<u8> {
    let mut b = Vec::new();
    let tok_s = token.to_string();
    let uv_s = util_ver.to_string();
    push_m5ps_line(&mut b, &[b"op", b"check"]);
    push_m5ps_line(&mut b, &[b"token", tok_s.as_bytes()]);
    push_m5ps_line(&mut b, &[b"impl", b"aace"]);
    push_m5ps_line(&mut b, &[b"version", b"1"]);
    push_m5ps_line(&mut b, &[b"request", req_id.as_bytes()]);
    push_m5ps_line(&mut b, &[b"package", b"ws"]);
    push_m5ps_line(&mut b, &[b"entry", b"main.at"]);
    push_m5ps_line(&mut b, &[b"config", b"rules-v1"]);
    push_m5ps_line(&mut b, &[b"frontend", frontend_id.as_bytes()]);
    push_m5ps_line(&mut b, &[b"files", b"2"]);
    push_m5ps_line(&mut b, &[b"file", b"main.at", b"1", b"1", MAIN_GOOD.as_bytes()]);
    push_m5ps_line(&mut b, &[b"file", b"util.at", uv_s.as_bytes(), b"1", util_src.as_bytes()]);
    b
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut root: Option<PathBuf> = None;
    let mut snap_root: Option<PathBuf> = None;
    let mut inject_disconnect = false;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--root" if i + 1 < args.len() => {
                root = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--snap-root" if i + 1 < args.len() => {
                snap_root = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--inject-disconnect" => {
                inject_disconnect = true;
                i += 1;
            }
            other => {
                eprintln!("unknown arg: {other}");
                std::process::exit(2);
            }
        }
    }
    let root = root.expect("--root required");
    let snap_root = snap_root.unwrap_or_else(|| root.join("snaps"));
    let _ = fs::create_dir_all(&snap_root);

    let (entries, m5ps_tool_rel, m5ps_fe_rel, m5ps_fe_id) = match load_deps_manifest(&root) {
        Ok(v) => v,
        Err(e) => {
            println!(
                "{{\"status\":\"rejected\",\"error_code\":\"C2_DEPS_LOCK_ERROR\",\"detail\":{},\"provider_calls_dispatched\":0}}",
                json_escape(&e)
            );
            std::process::exit(10);
        }
    };

    // 1. Pre-dispatch SHA-256 & version verification (0 provider calls if anything mismatches!)
    let verified_artifacts = match pre_dispatch_verify(&root, &entries) {
        Ok(n) => n,
        Err((code, json_msg)) => {
            println!("{json_msg}");
            std::process::exit(code);
        }
    };

    // 2. Run compiled relocated A2R binaries (Auto -> Rust 1093/bulk, writable rollback/commit, RAII handles)
    let exe_dir = env::current_exe()
        .expect("current_exe")
        .parent()
        .expect("exe parent")
        .to_path_buf();
    let bulk = run_sibling_a2r(&exe_dir, "a2r-bulk").unwrap_or_else(|e| {
        eprintln!("a2r-bulk failed: {e}");
        std::process::exit(20);
    });
    let writable = run_sibling_a2r(&exe_dir, "a2r-writable").unwrap_or_else(|e| {
        eprintln!("a2r-writable failed: {e}");
        std::process::exit(21);
    });
    let resource = run_sibling_a2r(&exe_dir, "a2r-resource").unwrap_or_else(|e| {
        eprintln!("a2r-resource failed: {e}");
        std::process::exit(22);
    });

    if bulk.value != 1474 || bulk.lines.len() != 11 {
        eprintln!("unexpected a2r-bulk output: val={} lines={:?}", bulk.value, bulk.lines);
        std::process::exit(23);
    }
    if writable.value != 1474 || writable.lines != vec!["45", "4", "6", "9", "7", "65799"] {
        eprintln!("unexpected a2r-writable output: val={} lines={:?}", writable.value, writable.lines);
        std::process::exit(24);
    }
    if resource.value != 1474 || resource.lines != vec!["6", "6", "0"] {
        eprintln!("unexpected a2r-resource output: val={} lines={:?}", resource.value, resource.lines);
        std::process::exit(25);
    }

    // 3. Run Rust -> Auto M5PS/1 persistent session (`good -> bad -> repaired`, zero residual stats)
    let m5ps_tool = root.join(&m5ps_tool_rel);
    let m5ps_fe = root.join(&m5ps_fe_rel);
    if !m5ps_tool.is_file() || !m5ps_fe.join("IDENTITY").is_file() {
        println!(
            "{{\"status\":\"rejected\",\"error_code\":\"C2_SERVICE_UNAVAILABLE\",\"stage\":\"m5ps_spawn\",\"tool\":{},\"frontend\":{}}}",
            json_escape(&m5ps_tool_rel),
            json_escape(&m5ps_fe_rel)
        );
        std::process::exit(14);
    }

    let mut conn = match M5psConn::spawn(&m5ps_tool, &m5ps_fe, &snap_root) {
        Ok(c) => c,
        Err(e) => {
            println!(
                "{{\"status\":\"rejected\",\"error_code\":\"C2_SERVICE_UNAVAILABLE\",\"stage\":\"m5ps_spawn\",\"detail\":{}}}",
                json_escape(&e)
            );
            std::process::exit(14);
        }
    };

    let mut open_body = Vec::new();
    push_m5ps_line(&mut open_body, &[b"op", b"open"]);
    push_m5ps_line(&mut open_body, &[b"key", b"c2-relocated"]);
    push_m5ps_line(&mut open_body, &[b"impl", b"aace"]);
    let open_rep = conn.send_body(&open_body).expect("open");
    let (open_kv, _) = parse_m5ps_kv(&open_rep.payload);
    let token: i64 = open_kv
        .get("token")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    if open_rep.status != "ok" || token <= 0 {
        eprintln!("M5PS open failed: {} {}", open_rep.status, open_rep.payload);
        std::process::exit(30);
    }

    // Check 1: good -> establish last_good
    let r_good = conn
        .send_body(&build_check_body(token, "c2-good-1", &m5ps_fe_id, 1, UTIL_GOOD))
        .expect("check good");
    let (kv_good, diags_good) = parse_m5ps_kv(&r_good.payload);
    if r_good.status != "ok" || !diags_good.is_empty() || kv_good.get("applied").map(String::as_str) != Some("1") {
        eprintln!("M5PS good check failed: {}", r_good.payload);
        std::process::exit(31);
    }
    let last_good_seq: i64 = kv_good.get("seq").and_then(|s| s.parse().ok()).unwrap_or(0);
    let last_good_req = "c2-good-1".to_string();

    // Check 2: bad -> exact UTF-16 span (0,28)..(0,34) for `nosuch`
    let r_bad = conn
        .send_body(&build_check_body(token, "c2-bad-2", &m5ps_fe_id, 2, UTIL_BAD))
        .expect("check bad");
    let (kv_bad, diags_bad) = parse_m5ps_kv(&r_bad.payload);
    if r_bad.status != "ok" || diags_bad.len() != 1 || kv_bad.get("applied").map(String::as_str) != Some("1") {
        eprintln!("M5PS bad check failed: {}", r_bad.payload);
        std::process::exit(32);
    }
    let (ref d_code, ref d_file, d_start, d_end, ref d_slice) = diags_bad[0];
    let utf16 = byte_span_to_utf16(UTIL_BAD, d_start, d_end);
    if d_code != "bind.unresolved" || d_file != "util.at" || d_slice != "nosuch" || utf16 != (0, 28, 0, 34) {
        eprintln!("M5PS bad diag mismatch: {:?} utf16={:?}", diags_bad[0], utf16);
        std::process::exit(33);
    }

    // Stage C Control 3: disconnect service mid-session!
    if inject_disconnect {
        let (killed_pid, kill_sig) = conn.kill_and_reap_keeping_pipes();
        let probe_err = match conn.send_body(&build_check_body(token, "c2-repaired-3", &m5ps_fe_id, 3, UTIL_GOOD)) {
            Ok(_) => "unexpected-ok-after-kill".to_string(),
            Err(e) => e,
        };
        drop(conn.stdin.take());
        println!(
            "{{\"status\":\"rejected\",\"error_code\":\"C2_SERVICE_DISCONNECTED\",\"stage\":\"m5ps_session_check\",\"last_good_preserved\":true,\"last_good_seq\":{},\"last_good_request\":{},\"reaped_child\":true,\"child_pid\":{},\"exit_signal\":{},\"transport_error\":{}}}",
            last_good_seq,
            json_escape(&last_good_req),
            killed_pid,
            kill_sig.unwrap_or(-1),
            json_escape(&probe_err)
        );
        std::process::exit(13);
    }

    // Check 3: repaired -> clean clear
    let r_rep = conn
        .send_body(&build_check_body(token, "c2-repaired-3", &m5ps_fe_id, 3, UTIL_GOOD))
        .expect("check repaired");
    let (kv_rep, diags_rep) = parse_m5ps_kv(&r_rep.payload);
    if r_rep.status != "ok" || !diags_rep.is_empty() || kv_rep.get("applied").map(String::as_str) != Some("1") {
        eprintln!("M5PS repaired check failed: {}", r_rep.payload);
        std::process::exit(34);
    }

    // Close session & verify stats all zero
    let mut close_body = Vec::new();
    let tok_s = token.to_string();
    push_m5ps_line(&mut close_body, &[b"op", b"close"]);
    push_m5ps_line(&mut close_body, &[b"token", tok_s.as_bytes()]);
    push_m5ps_line(&mut close_body, &[b"impl", b"aace"]);
    let r_close = conn.send_body(&close_body).expect("close");
    if r_close.status != "ok" {
        eprintln!("M5PS close failed: {}", r_close.payload);
        std::process::exit(35);
    }

    let mut stats_body = Vec::new();
    push_m5ps_line(&mut stats_body, &[b"op", b"stats"]);
    let r_stats = conn.send_body(&stats_body).expect("stats");
    let (kv_stats, _) = parse_m5ps_kv(&r_stats.payload);
    let final_stats = kv_stats.get("stats").cloned().unwrap_or_default();
    if !final_stats.contains("sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0") {
        eprintln!("M5PS non-zero final stats: {final_stats}");
        std::process::exit(36);
    }

    let exit_code = conn.shutdown_clean().expect("shutdown");
    if exit_code != 0 {
        eprintln!("M5PS server exit code {exit_code}");
        std::process::exit(37);
    }

    let bulk_json: Vec<String> = bulk.lines.iter().map(|s| json_escape(s)).collect();
    let wr_json: Vec<String> = writable.lines.iter().map(|s| json_escape(s)).collect();
    let res_json: Vec<String> = resource.lines.iter().map(|s| json_escape(s)).collect();
    println!(
        "{{\"status\":\"ok\",\"verified_artifacts\":{},\"a2r\":{{\"bulk_value\":{},\"bulk_stdout\":[{}],\"writable_value\":{},\"writable_stdout\":[{}],\"resource_value\":{},\"resource_stdout\":[{}],\"session_created\":6,\"session_drops\":6,\"session_live\":0}},\"m5ps\":{{\"token\":{},\"good_diags\":0,\"bad_code\":{},\"bad_file\":{},\"bad_slice\":{},\"bad_utf16\":[{},{},{},{}],\"repaired_diags\":0,\"final_stats\":{},\"server_exit\":{}}}}}",
        verified_artifacts,
        bulk.value,
        bulk_json.join(","),
        writable.value,
        wr_json.join(","),
        resource.value,
        res_json.join(","),
        token,
        json_escape(d_code),
        json_escape(d_file),
        json_escape(d_slice),
        utf16.0, utf16.1, utf16.2, utf16.3,
        json_escape(&final_stats),
        exit_code
    );
}
'''


# ---------------------------------------------------------------------------
# Generic helpers
# ---------------------------------------------------------------------------

def require_spark_host():
    if platform.system() != "Linux" or platform.machine() not in ("aarch64", "arm64"):
        raise RuntimeError(
            f"PLAN-1494 requires Linux aarch64 host, got {platform.system()}/{platform.machine()}"
        )


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def write_json(path: Path, data: dict):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2, sort_keys=True) + "\n", encoding="utf8")


def resolve_lld() -> Path:
    env_lld = os.environ.get("ACE_LINUX_ELF_LINKER")
    if env_lld:
        p = Path(env_lld)
        if p.is_file():
            return p
        raise RuntimeError(f"ACE_LINUX_ELF_LINKER does not exist: {p}")
    sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    lld = Path(sysroot) / "lib/rustlib" / TARGET / "bin/gcc-ld/ld.lld"
    if not lld.is_file():
        raise RuntimeError(f"missing rustc sysroot ld.lld at {lld}")
    return lld


def cargo_jobs() -> str:
    return os.environ.get("CARGO_BUILD_JOBS", "8")


def base_env() -> dict:
    env = dict(os.environ)
    env["CARGO_NET_OFFLINE"] = "true"
    env["CARGO_BUILD_JOBS"] = cargo_jobs()
    env["ACE_LINUX_ELF_LINKER"] = str(resolve_lld())
    return env


def run_cmd(argv, cwd: Path, *, env=None, input_bytes=None, timeout=600, allow_error=False, stack_32m=False):
    started = monotonic()
    preexec = None
    # Windows takes its stack reserve from the PE header and has no preexec_fn.
    if stack_32m and os.name == "posix":
        import resource

        def _raise_stack():
            soft, hard = resource.getrlimit(resource.RLIMIT_STACK)
            want = 32 * 1024 * 1024
            new_soft = want if hard == resource.RLIM_INFINITY else min(want, hard)
            if soft < new_soft:
                resource.setrlimit(resource.RLIMIT_STACK, (new_soft, hard))
        preexec = _raise_stack

    proc = subprocess.run(
        [str(a) for a in argv],
        cwd=str(cwd),
        env=env if env is not None else base_env(),
        input=input_bytes,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        timeout=timeout,
        preexec_fn=preexec,
    )
    secs = round(monotonic() - started, 3)
    if proc.returncode != 0 and not allow_error:
        raise RuntimeError(
            f"command failed (rc={proc.returncode}, {secs}s): {' '.join(map(str, argv))}\n"
            f"stdout:\n{proc.stdout.decode('utf8', 'replace')[-2000:]}\n"
            f"stderr:\n{proc.stderr.decode('utf8', 'replace')[-2000:]}"
        )
    return {
        "argv": [str(a) for a in argv],
        "rc": proc.returncode,
        "stdout": proc.stdout.decode("utf8", "replace"),
        "stderr": proc.stderr.decode("utf8", "replace"),
        "seconds": secs,
    }


def parse_cargo_test_counts(stdout: str) -> dict:
    """Parse all Rust test summary lines (`test result: ok. N passed; M failed; K ignored; ...`)."""
    pattern = re.compile(
        r"test result:\s+(ok|FAILED)\.\s+(\d+)\s+passed;\s+(\d+)\s+failed;\s+(\d+)\s+ignored;"
    )
    matches = pattern.findall(stdout)
    if not matches:
        raise AssertionError(f"no Rust test summary found in output:\n{stdout[-1500:]}")
    total_passed = 0
    total_failed = 0
    total_ignored = 0
    suites = []
    for status, p, f, ig in matches:
        pi, fi, igi = int(p), int(f), int(ig)
        total_passed += pi
        total_failed += fi
        total_ignored += igi
        suites.append({"status": status, "passed": pi, "failed": fi, "ignored": igi})
    return {
        "suites": suites,
        "passed": total_passed,
        "failed": total_failed,
        "ignored": total_ignored,
    }


def check_lingering_processes(markers: list) -> list:
    """Scan /proc for any live processes whose cmdline matches our rehearsal directories."""
    my_pid = os.getpid()
    found = []
    proc_root = Path("/proc")
    if not proc_root.is_dir():
        return found
    for entry in proc_root.iterdir():
        if not entry.name.isdigit():
            continue
        pid = int(entry.name)
        if pid == my_pid:
            continue
        try:
            raw = (entry / "cmdline").read_bytes()
        except OSError:
            continue
        if not raw:
            continue
        cmd = raw.replace(b"\x00", b" ").decode("utf8", "replace").strip()
        for m in markers:
            if m and m in cmd:
                found.append({"pid": pid, "cmdline": cmd, "marker": m})
                break
    return found


def audit_relocated_isolation(relocated_dir: Path, repo_root: Path):
    """Ensure relocated project is strictly outside repo_root, symlink-free, and contains zero repo paths."""
    rel_resolved = relocated_dir.resolve()
    repo_resolved = repo_root.resolve()
    try:
        rel_resolved.relative_to(repo_resolved)
        raise AssertionError(
            f"relocated project {rel_resolved} must be OUTSIDE repo root {repo_resolved}"
        )
    except ValueError:
        pass

    repo_str = str(repo_resolved)
    scanned_files = 0
    for root_p, dirs, files in os.walk(rel_resolved):
        # Skip compiled Cargo target/ binary artifacts
        if "target" in dirs:
            dirs.remove("target")
        for name in dirs + files:
            p = Path(root_p) / name
            if p.is_symlink():
                raise AssertionError(f"symlink forbidden in relocated project: {p}")
        for name in files:
            p = Path(root_p) / name
            if p.suffix in (".toml", ".lock", ".rs", ".json", ".tsv"):
                scanned_files += 1
                text = p.read_text(encoding="utf8", errors="replace")
                if repo_str in text or "/.wt/" in text:
                    raise AssertionError(
                        f"relocated project file {p} leaks workspace/repo path!"
                    )
    return {"outside_repo": True, "symlinks": 0, "scanned_text_files": scanned_files}


def assert_stage_b_result(data: dict, direct_rust: dict):
    if data.get("status") != "ok":
        raise AssertionError(f"Stage B c2-driver failed: {data}")
    a2r = data["a2r"]
    expected_bulk = [
        str(direct_rust["text_nonempty"]),
        str(direct_rust["text_empty"]),
        str(direct_rust["bytes_nonempty"]),
        str(direct_rust["bytes_empty"]),
        str(direct_rust["recs_sum_a"]),
        str(direct_rust["recs_sum_b"]),
        str(direct_rust["recs_weighted_a"]),
        str(direct_rust["recs_empty"]),
        str(direct_rust["recs_single_batch_calls"]),
        str(direct_rust["mode_sum"]),
        str(direct_rust["mode_weighted"]),
    ]
    if a2r.get("bulk_value") != 1474 or a2r.get("bulk_stdout") != expected_bulk:
        raise AssertionError(f"Stage B bulk mismatch: got {a2r}, expected {expected_bulk}")
    if a2r.get("writable_value") != 1474 or a2r.get("writable_stdout") != ["45", "4", "6", "9", "7", "65799"]:
        raise AssertionError(f"Stage B writable mismatch: {a2r}")
    if (
        a2r.get("resource_value") != 1474
        or a2r.get("resource_stdout") != ["6", "6", "0"]
        or a2r.get("session_created") != 6
        or a2r.get("session_drops") != 6
        or a2r.get("session_live") != 0
    ):
        raise AssertionError(f"Stage B resource RAII mismatch: {a2r}")
    m5 = data["m5ps"]
    if (
        m5.get("good_diags") != 0
        or m5.get("bad_code") != "bind.unresolved"
        or m5.get("bad_file") != "util.at"
        or m5.get("bad_slice") != "nosuch"
        or m5.get("bad_utf16") != [0, 28, 0, 34]
        or m5.get("repaired_diags") != 0
        or "sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0" not in str(m5.get("final_stats", ""))
        or m5.get("server_exit") != 0
    ):
        raise AssertionError(f"Stage B M5PS/1 mismatch: {m5}")


def assert_stage_c_delete_dep(build_res: dict, lib_name: str) -> str:
    if build_res.get("rc", 0) == 0:
        raise AssertionError(f"Control 1 (delete {lib_name}) unexpectedly succeeded!")
    combined = f"{build_res.get('stdout', '')}\n{build_res.get('stderr', '')}"
    needles = (
        f"cannot find -l{lib_name}",
        f"could not find native static library `{lib_name}`",
    )
    for needle in needles:
        if needle in combined:
            return needle
    raise AssertionError(
        f"Control 1 must fail with named missing-library linker error for `{lib_name}` "
        f"(one of {needles}), got:\n{combined[-1500:]}"
    )


def assert_stage_c_swap(run_res: dict, expected_code: str, expected_artifact: str):
    if run_res.get("rc") != 12:
        raise AssertionError(f"Control 2 ({expected_code}) expected rc=12, got {run_res}")
    payload = json.loads(run_res["stdout"].strip().splitlines()[-1])
    if (
        payload.get("status") != "rejected"
        or payload.get("error_code") != expected_code
        or payload.get("stage") != "pre_dispatch_verify"
        or payload.get("artifact") != expected_artifact
        or payload.get("provider_calls_dispatched") != 0
    ):
        raise AssertionError(f"Control 2 ({expected_code}) payload mismatch: {payload}")
    return payload


def assert_stage_c_disconnect(run_res: dict):
    if run_res.get("rc") != 13:
        raise AssertionError(f"Control 3 (disconnect) expected rc=13, got {run_res}")
    payload = json.loads(run_res["stdout"].strip().splitlines()[-1])
    if (
        payload.get("status") != "rejected"
        or payload.get("error_code") != "C2_SERVICE_DISCONNECTED"
        or payload.get("stage") != "m5ps_session_check"
        or payload.get("last_good_preserved") is not True
        or payload.get("last_good_seq") != 1
        or payload.get("reaped_child") is not True
        or not str(payload.get("transport_error", "")).startswith("transport-")
    ):
        raise AssertionError(f"Control 3 (disconnect) payload mismatch: {payload}")
    return payload


def assert_stage_c_service_unavailable(run_res: dict):
    if run_res.get("rc") != 14:
        raise AssertionError(f"Control 3b (service unavailable) expected rc=14, got {run_res}")
    payload = json.loads(run_res["stdout"].strip().splitlines()[-1])
    if payload.get("status") != "rejected" or payload.get("error_code") != "C2_SERVICE_UNAVAILABLE":
        raise AssertionError(f"Control 3b payload mismatch: {payload}")
    return payload


# ---------------------------------------------------------------------------
# Stage A: Prepare all tools, Gen1, m6_bulk, A2R callers, M5PS/M4PC/M4CE, 1405, dialect inputs
# ---------------------------------------------------------------------------

def emit_a2r_caller(a2x_worker: Path, source: str, foreign: dict, out_dir: Path, work_dir: Path, tag: str) -> dict:
    src_path = work_dir / f"{tag}.at"
    src_path.write_text(source, encoding="utf8")
    if out_dir.exists():
        shutil.rmtree(out_dir)
    req = {
        "op": "daily-emit",
        "profile": "language",
        "source_path": str(src_path),
        "entry": "main",
        "caps": list(dict.fromkeys(["ac.source.language.av/v1", *CAPS_BULK])),
        "out_dir": str(out_dir),
        "foreign": foreign,
    }
    res = run_cmd([a2x_worker], work_dir, input_bytes=(json.dumps(req) + "\n").encode("utf8"), timeout=120)
    reply = json.loads(res["stdout"])
    files = {}
    for p in sorted(out_dir.iterdir()):
        if p.is_file():
            files[p.name] = sha256_file(p)
    if "main.rs" not in files or "a2x_runtime.rs" not in files:
        raise RuntimeError(f"a2x-worker emit for {tag} missing main.rs or a2x_runtime.rs: {files}")
    return {
        "tag": tag,
        "source_sha256": sha256_bytes(source.encode("utf8")),
        "out_dir": str(out_dir),
        "files": files,
        "reply_source_sha256": reply.get("source_sha256"),
    }


def cmd_prepare(root: Path):
    require_spark_host()
    root = root.resolve()
    if root.exists():
        shutil.rmtree(root)
    root.mkdir(parents=True, exist_ok=True)
    env = base_env()
    t0 = monotonic()

    print(f"[PLAN-1494 prepare] root={root} jobs={env['CARGO_BUILD_JOBS']} lld={env['ACE_LINUX_ELF_LINKER']}", flush=True)

    # 1. Build ARM64 runtime-dev libraries
    run_cmd(
        [
            "cargo", "build", "--offline", "--locked",
            "--profile", "runtime-dev", "--target", TARGET,
            "-p", "ace-collections-runtime",
            "-p", "ace-text-runtime",
            "-p", "ace-sched-runtime",
        ],
        REPO_ROOT,
        env=env,
    )

    # 2. Build Gen1 tools (bridge + worker + release prepare-gen1) and strip bridge/worker per gen1-build-modes.md:36
    run_cmd(
        [
            "cargo", "build", "--offline", "--locked",
            "-p", "ace-aac-bridge", "-p", "ace-aac-gen1-conformance",
            "--bin", "ace-aac-bridge", "--bin", "gen1-worker",
        ],
        REPO_ROOT,
        env=env,
    )
    run_cmd(
        [
            "cargo", "build", "--offline", "--locked", "--release",
            "-p", "ace-aac-gen1-conformance", "--bin", "prepare-gen1",
        ],
        REPO_ROOT,
        env=env,
    )
    tools_dir = root / "tools"
    tools_dir.mkdir(parents=True, exist_ok=True)
    for tool_name in ("ace-aac-bridge", "gen1-worker"):
        src_bin = REPO_ROOT / "target/debug" / tool_name
        dst_bin = tools_dir / tool_name
        run_cmd(["objcopy", "--strip-debug", src_bin, dst_bin], REPO_ROOT, env=env)

    # 3. Prepare Gen1 debug compile entry (needed by m4-checked-events & m5-host-session verify-joint)
    gen1_dir = root / "gen1-debug"
    gen1_cache = root / "gen1-cache"
    gen1_env = dict(env)
    gen1_env["ACE_PREPARE_GEN1_COMPILE_ONLY"] = "1"
    gen1_env["ACE_AAC_COLLECTIONS_LIB"] = str(
        REPO_ROOT / "target" / TARGET / "runtime-dev/libace_collections_runtime.a"
    )
    gen1_env["ACE_AAC1053_BRIDGE"] = str(tools_dir / "ace-aac-bridge")
    gen1_env["ACE_AAC1053_WORKER"] = str(tools_dir / "gen1-worker")
    run_cmd(
        [REPO_ROOT / "target/release/prepare-gen1", "--mode", "debug", "--cache-dir", gen1_cache, gen1_dir],
        REPO_ROOT,
        env=gen1_env,
        stack_32m=True,
    )

    # 4. Build all required examples & binaries offline
    run_cmd(
        [
            "cargo", "build", "--offline", "--locked",
            "-p", "ace-av", "--example", "prepare_m6_bulk", "--example", "prepare_1405",
        ],
        REPO_ROOT,
        env=env,
    )
    run_cmd(
        ["cargo", "build", "--offline", "--locked", "-p", "ace-a2x-worker", "--bin", "a2x-worker"],
        REPO_ROOT,
        env=env,
    )
    run_cmd(
        [
            "cargo", "build", "--offline", "--locked",
            "-p", "ace-aac-syntax-conformance", "--features", "m4-generated-driver",
            "--example", "m5-project-session",
            "--example", "m4-checked-events",
            "--example", "m4-project-check",
            "--example", "m5-host-session",
            "--example", "m5-dialect-rebuild",
            "--example", "m5-frontend-sdk",
        ],
        REPO_ROOT,
        env=env,
    )

    # Pre-compile Stage D test harnesses offline so rehearse executes tests cleanly
    run_cmd(
        [
            "cargo", "test", "--offline", "--locked", "--no-run",
            "-p", "auto-lang-ace-host", "--test", "m6_inprocess_service",
        ],
        REPO_ROOT,
        env=env,
    )
    run_cmd(
        [
            "cargo", "test", "--offline", "--locked", "--no-run",
            "-p", "ace-av", "--features", "test-toolchain",
            "--test", "plan1405_callbacks", "--test", "linux_async",
            "--test", "p1007_foreign_views", "--test", "conformance",
        ],
        REPO_ROOT,
        env=env,
    )
    run_cmd(
        [
            "cargo", "test", "--offline", "--locked", "--no-run",
            "-p", "ace-aac-syntax-conformance", "--example", "m5-dialect-rebuild",
        ],
        REPO_ROOT,
        env=env,
    )

    examples_dir = REPO_ROOT / "target/debug/examples"
    a2x_worker = REPO_ROOT / "target/debug/a2x-worker"
    m5ps_tool = examples_dir / "m5-project-session"
    m4pc_tool = examples_dir / "m4-project-check"
    m4ce_tool = examples_dir / "m4-checked-events"
    m5host_tool = examples_dir / "m5-host-session"
    m5dr_tool = examples_dir / "m5-dialect-rebuild"
    m5sdk_tool = examples_dir / "m5-frontend-sdk"

    # 5. Prepare m6_bulk (same-source declarations + import_rust_auto_for_crate + static archives + direct_rust)
    bulk_dir = root / "m6_bulk"
    run_cmd([examples_dir / "prepare_m6_bulk", bulk_dir, TARGET], REPO_ROOT, env=env)
    bulk_manifest, bulk_approval = verify_fixture_and_approval(bulk_dir)

    # Run direct Rust control for ground-truth parity values
    ctl_env = dict(env)
    ctl_env.pop("LD_LIBRARY_PATH", None)
    direct_res = run_cmd([bulk_dir / bulk_manifest["controls"]["direct_rust"]], root, env=ctl_env, timeout=30)
    direct_rust = json.loads(direct_res["stdout"])

    # 6. Emit real A2R Rust callers via a2x-worker from same-source Auto programs
    a2r_work = root / "a2r_work"
    a2r_work.mkdir(parents=True, exist_ok=True)
    a2r_out = root / "a2r_generated"
    bulk_foreign = {
        "kind": "rust",
        "provider": "m6_bulk",
        "artifact_root": str((bulk_dir / bulk_manifest["provider"]["descriptor"]).parent),
    }
    res_foreign = {
        "kind": "rust",
        "provider": "m6_resource",
        "artifact_root": str((bulk_dir / bulk_manifest["resource_provider"]["descriptor"]).parent),
    }
    a2r_bulk = emit_a2r_caller(a2x_worker, V01_BULK_SRC, bulk_foreign, a2r_out / "bulk", a2r_work, "bulk")
    a2r_writable = emit_a2r_caller(a2x_worker, V02_WRITABLE_SRC, bulk_foreign, a2r_out / "writable", a2r_work, "writable")
    a2r_resource = emit_a2r_caller(a2x_worker, V03_RESOURCE_SRC, res_foreign, a2r_out / "resource", a2r_work, "resource")

    # Audit generated nominal RAII handle in a2r_resource
    rt_text = (a2r_out / "resource/a2x_runtime.rs").read_text(encoding="utf8")
    if "pub struct A2xHandle_BatchSession" not in rt_text:
        raise AssertionError("generated a2r_resource missing nominal A2xHandle_BatchSession")
    handle_section = rt_text.split("pub mod a2x_handle_BatchSession")[1].split("pub use a2x_handle_BatchSession")[0]
    if "#[derive(Clone" in handle_section or "#[derive(Copy" in handle_section:
        raise AssertionError("A2xHandle_BatchSession must NOT derive Clone/Copy")

    # 7. Prepare M5PS/1 (ordinary + component), M4PC/1 (ordinary), M4CE/1 identity, callbacks-1405, dialect-inputs
    m5ps_ord = root / "m5ps-ordinary"
    m5ps_comp = root / "m5ps-component"
    m4pc_ord = root / "m4pc-ordinary"
    m4ce_id_file = root / "m4ce-identity.json"
    callbacks_dir = root / "callbacks-1405"
    dialect_inputs = root / "dialect-inputs"

    m5ps_ord_id = run_cmd([m5ps_tool, "prepare", "--out", m5ps_ord, "--config", "rules-v1"], REPO_ROOT, env=env)["stdout"].strip()
    m5ps_comp_id = run_cmd([m5ps_tool, "prepare", "--out", m5ps_comp, "--config", "rules-age-component-v1"], REPO_ROOT, env=env)["stdout"].strip()
    m4pc_ord_id = run_cmd([m4pc_tool, "prepare", "--out", m4pc_ord, "--config", "rules-v1"], REPO_ROOT, env=env)["stdout"].strip()
    run_cmd([m4ce_tool, "prepare", "--gen1", gen1_dir, "--out", m4ce_id_file], REPO_ROOT, env=env)
    run_cmd([examples_dir / "prepare_1405", callbacks_dir, TARGET], REPO_ROOT, env=env)
    run_cmd([m5dr_tool, "stage-inputs", "--out", dialect_inputs, "--repo-root", REPO_ROOT], REPO_ROOT, env=env)

    rustc_vv = subprocess.check_output(["rustc", "-vV"], text=True).strip()
    prepared = {
        "schema": PREPARED_SCHEMA,
        "target": TARGET,
        "abi": EXPECTED_ABI,
        "rustc_version": rustc_vv.splitlines()[0],
        "cargo_lock_sha256": sha256_file(REPO_ROOT / "Cargo.lock"),
        "prepare_seconds": round(monotonic() - t0, 3),
        "tools": {
            "a2x_worker": str(a2x_worker),
            "m5ps_tool": str(m5ps_tool),
            "m5ps_tool_sha256": sha256_file(m5ps_tool),
            "m4pc_tool": str(m4pc_tool),
            "m4ce_tool": str(m4ce_tool),
            "m5host_tool": str(m5host_tool),
            "m5dr_tool": str(m5dr_tool),
            "m5sdk_tool": str(m5sdk_tool),
            "overlay_reader": str(REPO_ROOT / "tests/aac-syntax/fixtures/m5-dialect-rebuild/overlay_reader.at"),
        },
        "stage_a": {
            "m6_bulk_dir": str(bulk_dir),
            "m6_bulk_manifest_sha256": sha256_file(bulk_dir / "manifest.json"),
            "m6_bulk_approval_sha256": sha256_file(bulk_dir / "approval.json"),
            "determinism_identical": bulk_manifest["determinism"]["identical"],
            "m6_bulk_a2r_archive_sha256": bulk_manifest["provider"]["a2r_static_archive_sha256"],
            "m6_resource_archive_sha256": bulk_manifest["resource_provider"]["static_archive_sha256"],
            "m6_bulk_decls_blake3": bulk_manifest["provider"]["decls_blake3"],
            "m6_resource_decls_blake3": bulk_manifest["resource_provider"]["decls_blake3"],
            "direct_rust": direct_rust,
            "a2r_generated": {
                "bulk": a2r_bulk,
                "writable": a2r_writable,
                "resource": a2r_resource,
            },
            "gen1_dir": str(gen1_dir),
            "m5ps_ordinary_dir": str(m5ps_ord),
            "m5ps_ordinary_identity": m5ps_ord_id,
            "m5ps_component_dir": str(m5ps_comp),
            "m5ps_component_identity": m5ps_comp_id,
            "m4pc_ordinary_dir": str(m4pc_ord),
            "m4pc_ordinary_identity": m4pc_ord_id,
            "m4ce_identity_file": str(m4ce_id_file),
            "m4ce_identity_sha256": sha256_file(m4ce_id_file),
            "callbacks_1405_dir": str(callbacks_dir),
            "callbacks_1405_fixture_sha256": sha256_file(callbacks_dir / "fixture.json"),
            "dialect_inputs_dir": str(dialect_inputs),
        },
    }
    write_json(root / "c2-prepared.json", prepared)
    print(json.dumps({
        "status": "PREPARED",
        "root": str(root),
        "seconds": prepared["prepare_seconds"],
        "m6_bulk_a2r_sha256": prepared["stage_a"]["m6_bulk_a2r_archive_sha256"],
        "m6_resource_sha256": prepared["stage_a"]["m6_resource_archive_sha256"],
        "m5ps_ordinary_identity": m5ps_ord_id,
        "m5ps_component_identity": m5ps_comp_id,
    }, indent=2))


# ---------------------------------------------------------------------------
# Stage B & C helpers: Relocated standalone offline Rust Cargo workspace
# ---------------------------------------------------------------------------

def make_build_rs(lib_name: str, lib_filename: str) -> str:
    return f'''use std::env;
use std::path::PathBuf;

fn main() {{
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let native_dir = manifest_dir
        .parent()
        .expect("crates dir")
        .parent()
        .expect("workspace root")
        .join("native-libs");
    let lib_file = native_dir.join("{lib_filename}");
    println!("cargo:rerun-if-changed={{}}", lib_file.display());
    println!("cargo:rustc-link-search=native={{}}", native_dir.display());
    println!("cargo:rustc-link-lib=static={lib_name}");
}}
'''


def assemble_relocated_project(prepared: dict, relocated_dir: Path) -> dict:
    """Assemble a 100% standalone offline Rust Cargo workspace outside the repo tree."""
    if relocated_dir.exists():
        shutil.rmtree(relocated_dir)
    relocated_dir.mkdir(parents=True, exist_ok=True)

    stage_a = prepared["stage_a"]
    bulk_dir = Path(stage_a["m6_bulk_dir"])
    bulk_manifest, _ = verify_fixture_and_approval(bulk_dir)

    native_dir = relocated_dir / "native-libs"
    bindings_dir = relocated_dir / "bindings"
    service_dir = relocated_dir / "service-bundle"
    native_dir.mkdir(parents=True, exist_ok=True)
    bindings_dir.mkdir(parents=True, exist_ok=True)
    service_dir.mkdir(parents=True, exist_ok=True)

    # Copy explicit static archives
    bulk_a_src = bulk_dir / bulk_manifest["provider"]["a2r_static_archive"]
    res_a_src = bulk_dir / bulk_manifest["resource_provider"]["static_archive"]
    bulk_a_dst = native_dir / "libm6_bulk_a2r.a"
    res_a_dst = native_dir / "libm6_resource.a"
    shutil.copy2(bulk_a_src, bulk_a_dst)
    shutil.copy2(res_a_src, res_a_dst)

    # Copy generated bindings & descriptors
    binding_copies = {
        "m6_bulk.shim.rs": bulk_dir / "generated/gen1/shim.rs",
        "m6_bulk.manual.json": bulk_dir / "generated/gen1/manual.json",
        "m6_bulk.manifest.json": bulk_dir / "generated/gen1/manifest.json",
        "m6_bulk.descriptor.json": bulk_dir / bulk_manifest["provider"]["descriptor"],
        "m6_resource.shim.rs": bulk_dir / "providers/m6_resource/shim.rs",
        "m6_resource.descriptor.json": bulk_dir / bulk_manifest["resource_provider"]["descriptor"],
    }
    binding_digests = {}
    for dst_name, src_path in binding_copies.items():
        dst_path = bindings_dir / dst_name
        shutil.copy2(src_path, dst_path)
        binding_digests[f"bindings/{dst_name}"] = sha256_file(dst_path)

    # Relocate M5PS/1 service binary & ordinary frontend directory (zero paths back to .wt!)
    m5ps_dst = service_dir / "m5-project-session"
    shutil.copy2(Path(prepared["tools"]["m5ps_tool"]), m5ps_dst)
    m5ps_fe_dst = service_dir / "m5ps-ordinary"
    shutil.copytree(Path(stage_a["m5ps_ordinary_dir"]), m5ps_fe_dst, symlinks=False)

    # Workspace Cargo.toml (ZERO external crates.io dependencies!)
    (relocated_dir / "Cargo.toml").write_text(
        """[workspace]
resolver = "2"
members = [
    "crates/a2r-bulk",
    "crates/a2r-writable",
    "crates/a2r-resource",
    "crates/c2-driver",
]
""",
        encoding="utf8",
    )

    # Create the 3 A2R generated caller crates
    a2r_specs = [
        ("a2r-bulk", "bulk", "m6_bulk_a2r", "libm6_bulk_a2r.a"),
        ("a2r-writable", "writable", "m6_bulk_a2r", "libm6_bulk_a2r.a"),
        ("a2r-resource", "resource", "m6_resource", "libm6_resource.a"),
    ]
    for crate_name, key, lib_name, lib_file in a2r_specs:
        cdir = relocated_dir / "crates" / crate_name
        (cdir / "src").mkdir(parents=True, exist_ok=True)
        (cdir / "Cargo.toml").write_text(
            f"""[package]
name = "{crate_name}"
version = "0.1.0"
edition = "2021"
publish = false
""",
            encoding="utf8",
        )
        (cdir / "build.rs").write_text(make_build_rs(lib_name, lib_file), encoding="utf8")
        emit_dir = Path(stage_a["a2r_generated"][key]["out_dir"])
        for p in sorted(emit_dir.iterdir()):
            if p.is_file() and p.suffix == ".rs":
                shutil.copy2(p, cdir / "src" / p.name)

    # Create the relocated pure-std c2-driver crate
    driver_dir = relocated_dir / "crates/c2-driver"
    (driver_dir / "src").mkdir(parents=True, exist_ok=True)
    (driver_dir / "Cargo.toml").write_text(
        """[package]
name = "c2-driver"
version = "0.1.0"
edition = "2021"
publish = false
""",
        encoding="utf8",
    )
    (driver_dir / "src/main.rs").write_text(C2_DRIVER_RS, encoding="utf8")

    # Write explicit offline deps-lock.json + deps-lock.tsv (read by pure-std c2-driver)
    bulk_a_sha = sha256_file(bulk_a_dst)
    res_a_sha = sha256_file(res_a_dst)
    m5ps_fe_id = stage_a["m5ps_ordinary_identity"]
    deps_lock = {
        "schema": DEPS_LOCK_SCHEMA,
        "target": TARGET,
        "abi": EXPECTED_ABI,
        "native_libs": [
            {
                "name": "m6_bulk_a2r",
                "file": "native-libs/libm6_bulk_a2r.a",
                "provider": "m6_bulk",
                "version": "1.0",
                "sha256": bulk_a_sha,
                "bytes": bulk_a_dst.stat().st_size,
                "decls_blake3": stage_a["m6_bulk_decls_blake3"],
                "descriptor": "bindings/m6_bulk.descriptor.json",
            },
            {
                "name": "m6_resource",
                "file": "native-libs/libm6_resource.a",
                "provider": "m6_resource",
                "version": "1.0",
                "sha256": res_a_sha,
                "bytes": res_a_dst.stat().st_size,
                "decls_blake3": stage_a["m6_resource_decls_blake3"],
                "descriptor": "bindings/m6_resource.descriptor.json",
            },
        ],
        "bindings": binding_digests,
        "service_bundle": {
            "m5ps_tool": "service-bundle/m5-project-session",
            "m5ps_tool_sha256": sha256_file(m5ps_dst),
            "m5ps_frontend_dir": "service-bundle/m5ps-ordinary",
            "m5ps_frontend_identity": m5ps_fe_id,
        },
    }
    write_json(relocated_dir / "deps-lock.json", deps_lock)

    tsv_lines = [
        "# PLAN-1494 C2 explicit offline dependency & identity lock",
        f"lib\tm6_bulk_a2r\tnative-libs/libm6_bulk_a2r.a\t1.0\t{bulk_a_sha}\tbindings/m6_bulk.descriptor.json",
        f"lib\tm6_resource\tnative-libs/libm6_resource.a\t1.0\t{res_a_sha}\tbindings/m6_resource.descriptor.json",
    ]
    for rel_b, sha_b in sorted(binding_digests.items()):
        tsv_lines.append(f"binding\t{Path(rel_b).name}\t{rel_b}\t{sha_b}")
    tsv_lines.append(
        f"service\tservice-bundle/m5-project-session\tservice-bundle/m5ps-ordinary\t{m5ps_fe_id}"
    )
    (relocated_dir / "deps-lock.tsv").write_text("\n".join(tsv_lines) + "\n", encoding="utf8")

    # Generate offline Cargo.lock cleanly using scrubbed env
    offline_env = scrubbed_offline_env(relocated_dir)
    run_cmd(
        ["cargo", "generate-lockfile", "--offline", "--manifest-path", relocated_dir / "Cargo.toml"],
        relocated_dir,
        env=offline_env,
        timeout=60,
    )
    lock_sha = sha256_file(relocated_dir / "Cargo.lock")
    isolation = audit_relocated_isolation(relocated_dir, REPO_ROOT)
    return {
        "relocated_dir": str(relocated_dir),
        "cargo_lock_sha256": lock_sha,
        "deps_lock_sha256": sha256_file(relocated_dir / "deps-lock.json"),
        "isolation": isolation,
        "native_libs": deps_lock["native_libs"],
        "service_bundle": deps_lock["service_bundle"],
    }


def scrubbed_offline_env(work_dir: Path) -> dict:
    """Minimal environment for relocated offline Rust builds (no repo env vars, strict CARGO_NET_OFFLINE=true)."""
    env = {
        "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
        "HOME": os.environ.get("HOME", str(work_dir)),
        "TMPDIR": os.environ.get("TMPDIR", str(work_dir)),
        "CARGO_NET_OFFLINE": "true",
        "CARGO_BUILD_JOBS": cargo_jobs(),
    }
    for k in ("RUSTUP_HOME", "CARGO_HOME", "USER", "LANG", "LC_ALL"):
        if k in os.environ:
            env[k] = os.environ[k]
    return env


def build_relocated_project(project_dir: Path, *, allow_error=False) -> dict:
    env = scrubbed_offline_env(project_dir)
    return run_cmd(
        [
            "cargo", "build", "--offline", "--locked",
            "--manifest-path", project_dir / "Cargo.toml",
            "--target-dir", project_dir / "target",
        ],
        project_dir,
        env=env,
        timeout=180,
        allow_error=allow_error,
    )


def run_relocated_driver(project_dir: Path, snap_dir: Path, *, extra_args=(), allow_error=False) -> dict:
    env = scrubbed_offline_env(project_dir)
    snap_dir.mkdir(parents=True, exist_ok=True)
    return run_cmd(
        [
            project_dir / "target/debug/c2-driver",
            "--root", project_dir,
            "--snap-root", snap_dir,
            *extra_args,
        ],
        project_dir,
        env=env,
        timeout=60,
        allow_error=allow_error,
    )


def clone_relocated_for_control(src_dir: Path, dst_dir: Path):
    if dst_dir.exists():
        shutil.rmtree(dst_dir)
    shutil.copytree(src_dir, dst_dir, symlinks=False, ignore=shutil.ignore_patterns("target", "snaps"))


# ---------------------------------------------------------------------------
# Stage D: Four Required Consumer Replays on Spark ARM64
# ---------------------------------------------------------------------------

def run_stage_d(prepared: dict, out_dir: Path) -> dict:
    env = base_env()
    stage_a = prepared["stage_a"]
    tools = prepared["tools"]

    # D1: AGE / Component joint session (`m5-host-session verify-joint` + `m6_inprocess_service`)
    joint_res = run_cmd(
        [
            tools["m5host_tool"], "verify-joint",
            "--m5ps-tool", tools["m5ps_tool"],
            "--m5ps-ordinary", stage_a["m5ps_ordinary_dir"],
            "--m5ps-component", stage_a["m5ps_component_dir"],
            "--m4ce-tool", tools["m4ce_tool"],
            "--gen1", stage_a["gen1_dir"],
            "--m4ce-identity", stage_a["m4ce_identity_file"],
        ],
        REPO_ROOT,
        env=env,
        timeout=120,
    )
    joint_json = json.loads(joint_res["stdout"])
    if (
        joint_json.get("status") != "ok"
        or joint_json.get("session_exit") != 0
        or joint_json.get("m5ps_executed") != 3
        or joint_json.get("m4ce_calls") != 3
        or joint_json.get("age_gen2_refused") is not True
        or joint_json.get("comp_gen2_refused") is not True
        or "sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0" not in str(joint_json.get("final_stats", ""))
    ):
        raise AssertionError(f"Stage D1 verify-joint failed checks: {joint_json}")

    inproc_res = run_cmd(
        [
            "cargo", "test", "--offline", "--locked",
            "-p", "auto-lang-ace-host", "--test", "m6_inprocess_service",
            "--", "--test-threads=1",
        ],
        REPO_ROOT,
        env=env,
        timeout=120,
    )
    inproc_counts = parse_cargo_test_counts(inproc_res["stdout"])
    if inproc_counts["failed"] != 0 or inproc_counts["passed"] < 6:
        raise AssertionError(f"Stage D1 m6_inprocess_service expected >=6 passed, got {inproc_counts}")

    # D2: AV scheduler & async/callbacks (`plan1405_callbacks` 8/8 + `linux_async` 1/1 + `sched_968` 18/18)
    av_env = dict(env)
    av_env["AV_CALLBACK_FIXTURES"] = stage_a["callbacks_1405_dir"]
    av_env["RUST_MIN_STACK"] = "16777216"
    av_cb_res = run_cmd(
        [
            "cargo", "test", "--offline", "--locked",
            "-p", "ace-av", "--features", "test-toolchain",
            "--test", "plan1405_callbacks", "--test", "linux_async",
            "--", "--test-threads=1",
        ],
        REPO_ROOT,
        env=av_env,
        timeout=180,
    )
    av_cb_counts = parse_cargo_test_counts(av_cb_res["stdout"])
    if av_cb_counts["failed"] != 0 or av_cb_counts["passed"] < 9:
        raise AssertionError(f"Stage D2 callbacks+linux_async expected >=9 passed, got {av_cb_counts}")

    av_sched_res = run_cmd(
        [
            "cargo", "test", "--offline", "--locked",
            "-p", "ace-av", "--test", "conformance", "sched_m2_968::",
            "--", "--test-threads=1",
        ],
        REPO_ROOT,
        env=av_env,
        timeout=180,
    )
    av_sched_counts = parse_cargo_test_counts(av_sched_res["stdout"])
    if av_sched_counts["failed"] != 0 or av_sched_counts["passed"] < 18:
        raise AssertionError(f"Stage D2 AV sched_m2_968 expected >=18 passed, got {av_sched_counts}")

    # D3: ROS2 existing views (`p1007_foreign_views` 7/7; physical ROS2 board remains in ROS2 special track)
    ros2_res = run_cmd(
        [
            "cargo", "test", "--offline", "--locked",
            "-p", "ace-av", "--test", "p1007_foreign_views",
            "--", "--test-threads=1",
        ],
        REPO_ROOT,
        env=av_env,
        timeout=120,
    )
    ros2_counts = parse_cargo_test_counts(ros2_res["stdout"])
    if ros2_counts["failed"] != 0 or ros2_counts["passed"] < 7:
        raise AssertionError(f"Stage D3 p1007_foreign_views expected >=7 passed, got {ros2_counts}")

    # D4: Frontend dialect plugin offline rebuild (`m5-dialect-rebuild` CLI + 8/8 suite)
    dialect_cli_out = out_dir / "dialect-cli-rebuilt"
    if dialect_cli_out.exists():
        shutil.rmtree(dialect_cli_out)
    dialect_cli_res = run_cmd(
        [
            tools["m5dr_tool"], "rebuild",
            "--inputs", stage_a["dialect_inputs_dir"],
            "--manifest", Path(stage_a["dialect_inputs_dir"]) / "manifests/group2-age-h0.json",
            "--out", dialect_cli_out,
            "--sdk-tool", tools["m5sdk_tool"],
        ],
        out_dir,
        env=env,
        timeout=120,
    )
    if "M5DR|rebuild|status=ok|" not in dialect_cli_res["stdout"]:
        raise AssertionError(f"Stage D4 dialect CLI rebuild failed: {dialect_cli_res['stdout']}")

    dr_env = dict(env)
    dr_env["M5_DIALECT_REBUILD_BIN"] = tools["m5dr_tool"]
    dr_env["M5_SDK_TOOL_BIN"] = tools["m5sdk_tool"]
    dr_env["M5_OVERLAY_READER_PATH"] = tools["overlay_reader"]
    dr_test_res = run_cmd(
        [
            "cargo", "test", "--offline", "--locked",
            "-p", "ace-aac-syntax-conformance", "--example", "m5-dialect-rebuild",
            "--", "--test-threads=1",
        ],
        REPO_ROOT,
        env=dr_env,
        timeout=300,
    )
    dr_counts = parse_cargo_test_counts(dr_test_res["stdout"])
    if dr_counts["failed"] != 0 or dr_counts["passed"] < 8:
        raise AssertionError(f"Stage D4 m5-dialect-rebuild expected >=8 passed, got {dr_counts}")

    return {
        "age_component": {
            "verify_joint": {
                "status": joint_json["status"],
                "session_exit": joint_json["session_exit"],
                "m5ps_executed": joint_json["m5ps_executed"],
                "m4ce_calls": joint_json["m4ce_calls"],
                "age_gen1_state": joint_json["age_gen1_state"],
                "age_gen2_refused": joint_json["age_gen2_refused"],
                "age_gen3_state": joint_json["age_gen3_state"],
                "comp_gen1_state": joint_json["comp_gen1_state"],
                "comp_gen2_refused": joint_json["comp_gen2_refused"],
                "comp_gen3_state": joint_json["comp_gen3_state"],
                "final_stats": joint_json["final_stats"],
                "seconds": joint_res["seconds"],
            },
            "m6_inprocess_service": {
                **inproc_counts,
                "seconds": inproc_res["seconds"],
            },
        },
        "av_scheduler_async": {
            "callbacks_and_linux_async": {
                **av_cb_counts,
                "seconds": av_cb_res["seconds"],
            },
            "sched_968": {
                **av_sched_counts,
                "seconds": av_sched_res["seconds"],
            },
        },
        "ros2_existing_views": {
            "p1007_foreign_views": {
                **ros2_counts,
                "seconds": ros2_res["seconds"],
            },
            "hardware_boundary": (
                "Spark ARM64 verified existing AV ForeignView contract (p1007_foreign_views 7/7); "
                "physical ROS2 board execution remains in the ROS2 special track and is not signed off here."
            ),
        },
        "dialect_plugin_rebuild": {
            "cli_rebuild_line": dialect_cli_res["stdout"].strip().splitlines()[-1],
            "cli_seconds": dialect_cli_res["seconds"],
            "test_suite": {
                **dr_counts,
                "seconds": dr_test_res["seconds"],
            },
        },
    }


# ---------------------------------------------------------------------------
# Full rehearsal command (`rehearse --root "$P/c2" --out "$P/run"`)
# ---------------------------------------------------------------------------

def cmd_rehearse(root: Path, out_dir: Path, relocated_dir: Path):
    require_spark_host()
    root = root.resolve()
    out_dir = out_dir.resolve()
    relocated_dir = relocated_dir.resolve()
    t0 = monotonic()

    prep_path = root / "c2-prepared.json"
    if not prep_path.is_file():
        raise RuntimeError(f"PREPARATION_REQUIRED: missing {prep_path}; run `prepare --root {root}` first")
    prepared = json.loads(prep_path.read_text(encoding="utf8"))
    if prepared.get("schema") != PREPARED_SCHEMA:
        raise RuntimeError(f"unexpected prepared schema: {prepared.get('schema')}")

    if out_dir.exists():
        shutil.rmtree(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)

    # Verify Stage A prepared digests before proceeding
    stage_a = prepared["stage_a"]
    bulk_dir = Path(stage_a["m6_bulk_dir"])
    verify_fixture_and_approval(bulk_dir)
    if sha256_file(bulk_dir / "manifest.json") != stage_a["m6_bulk_manifest_sha256"]:
        raise RuntimeError("Stage A m6_bulk manifest SHA-256 drifted")
    if sha256_file(Path(stage_a["m4ce_identity_file"])) != stage_a["m4ce_identity_sha256"]:
        raise RuntimeError("Stage A m4ce identity SHA-256 drifted")
    if sha256_file(Path(stage_a["callbacks_1405_dir"]) / "fixture.json") != stage_a["callbacks_1405_fixture_sha256"]:
        raise RuntimeError("Stage A callbacks-1405 fixture SHA-256 drifted")
    direct_rust = stage_a["direct_rust"]

    # Stage B: Assemble, build offline (--offline --locked), and execute relocated Rust project
    print(f"[PLAN-1494 Stage B] assembling relocated offline project at {relocated_dir}", flush=True)
    assembly = assemble_relocated_project(prepared, relocated_dir)
    b_build = build_relocated_project(relocated_dir)
    b_run = run_relocated_driver(relocated_dir, out_dir / "stage-b-snaps")
    b_json = json.loads(b_run["stdout"].strip().splitlines()[-1])
    assert_stage_b_result(b_json, direct_rust)

    # Stage C: Three named negative controls + recovery re-runs on isolated copies
    print("[PLAN-1494 Stage C] running three named negative controls + recovery", flush=True)
    neg_root = out_dir / "neg-controls"
    neg_root.mkdir(parents=True, exist_ok=True)

    # Control 1: Delete 1 explicit native dependency (`libm6_bulk_a2r.a`) -> named Cargo/rustc link error -> restore -> recover
    c1_dir = neg_root / "ctrl1-delete-dep"
    clone_relocated_for_control(relocated_dir, c1_dir)
    c1_lib = c1_dir / "native-libs/libm6_bulk_a2r.a"
    c1_backup = c1_lib.read_bytes()
    c1_lib.unlink()
    c1_fail = build_relocated_project(c1_dir, allow_error=True)
    c1_named_error = assert_stage_c_delete_dep(c1_fail, "m6_bulk_a2r")
    # Recovery
    c1_lib.write_bytes(c1_backup)
    c1_rec_build = build_relocated_project(c1_dir)
    c1_rec_run = run_relocated_driver(c1_dir, neg_root / "ctrl1-rec-snaps")
    c1_rec_json = json.loads(c1_rec_run["stdout"].strip().splitlines()[-1])
    assert_stage_b_result(c1_rec_json, direct_rust)

    # Control 2: Swap library bytes AND swap version metadata -> pre-dispatch rejection with 0 provider calls -> restore -> recover
    c2_dir = neg_root / "ctrl2-swap-lib-version"
    clone_relocated_for_control(relocated_dir, c2_dir)
    c2_init_build = build_relocated_project(c2_dir)
    c2_lib = c2_dir / "native-libs/libm6_bulk_a2r.a"
    c2_lib_orig = c2_lib.read_bytes()
    c2_desc = c2_dir / "bindings/m6_bulk.descriptor.json"
    c2_desc_orig = c2_desc.read_bytes()

    # 2a: Tamper 1 byte in native archive -> C2_IDENTITY_MISMATCH, 0 provider calls
    tampered = bytearray(c2_lib_orig)
    tampered[-1] ^= 0xFF
    c2_lib.write_bytes(bytes(tampered))
    c2_swap_lib_res = run_relocated_driver(c2_dir, neg_root / "ctrl2-lib-snaps", allow_error=True)
    c2_swap_lib_json = assert_stage_c_swap(
        c2_swap_lib_res, "C2_IDENTITY_MISMATCH", "native-libs/libm6_bulk_a2r.a"
    )

    # 2b: Restore archive, swap descriptor version 1.0 -> 2.0 -> C2_VERSION_MISMATCH, 0 provider calls
    c2_lib.write_bytes(c2_lib_orig)
    c2_desc.write_text(
        c2_desc_orig.decode("utf8").replace('"version": "1.0"', '"version": "2.0"', 1),
        encoding="utf8",
    )
    c2_swap_ver_res = run_relocated_driver(c2_dir, neg_root / "ctrl2-ver-snaps", allow_error=True)
    c2_swap_ver_json = assert_stage_c_swap(
        c2_swap_ver_res, "C2_VERSION_MISMATCH", "bindings/m6_bulk.descriptor.json"
    )

    # Recovery
    c2_desc.write_bytes(c2_desc_orig)
    c2_rec_build = build_relocated_project(c2_dir)
    c2_rec_run = run_relocated_driver(c2_dir, neg_root / "ctrl2-rec-snaps")
    c2_rec_json = json.loads(c2_rec_run["stdout"].strip().splitlines()[-1])
    assert_stage_b_result(c2_rec_json, direct_rust)

    # Control 3: Disconnect M5PS/1 service mid-session + missing service binary -> named failure + last_good preserved + 0 lingering procs -> recover
    c3_dir = neg_root / "ctrl3-disconnect-service"
    clone_relocated_for_control(relocated_dir, c3_dir)
    c3_init_build = build_relocated_project(c3_dir)
    c3_disc_res = run_relocated_driver(
        c3_dir, neg_root / "ctrl3-disc-snaps", extra_args=("--inject-disconnect",), allow_error=True
    )
    c3_disc_json = assert_stage_c_disconnect(c3_disc_res)

    c3_srv_bin = c3_dir / "service-bundle/m5-project-session"
    c3_srv_orig = c3_srv_bin.read_bytes()
    c3_srv_bin.unlink()
    c3_unavail_res = run_relocated_driver(c3_dir, neg_root / "ctrl3-unavail-snaps", allow_error=True)
    c3_unavail_json = assert_stage_c_service_unavailable(c3_unavail_res)

    # Recovery
    c3_srv_bin.write_bytes(c3_srv_orig)
    c3_srv_bin.chmod(0o755)
    c3_rec_run = run_relocated_driver(c3_dir, neg_root / "ctrl3-rec-snaps")
    c3_rec_json = json.loads(c3_rec_run["stdout"].strip().splitlines()[-1])
    assert_stage_b_result(c3_rec_json, direct_rust)

    # Stage D: Four required consumer replays on Spark ARM64
    print("[PLAN-1494 Stage D] running four consumer replays on Spark ARM64", flush=True)
    stage_d = run_stage_d(prepared, out_dir)

    # Verify zero lingering processes referencing any of our rehearsal paths
    lingering = check_lingering_processes([str(relocated_dir), str(out_dir), str(root)])
    if lingering:
        raise AssertionError(f"lingering processes detected after rehearsal: {lingering}")

    report = {
        "schema": REPORT_SCHEMA,
        "status": "PASS",
        "target": TARGET,
        "abi": EXPECTED_ABI,
        "rustc_version": prepared["rustc_version"],
        "cargo_lock_sha256": prepared["cargo_lock_sha256"],
        "total_rehearse_seconds": round(monotonic() - t0, 3),
        "stage_a": {
            "prepared_root": str(root),
            "determinism_identical": stage_a["determinism_identical"],
            "m6_bulk_a2r_archive_sha256": stage_a["m6_bulk_a2r_archive_sha256"],
            "m6_resource_archive_sha256": stage_a["m6_resource_archive_sha256"],
            "m5ps_ordinary_identity": stage_a["m5ps_ordinary_identity"],
            "m5ps_component_identity": stage_a["m5ps_component_identity"],
            "m4pc_ordinary_identity": stage_a["m4pc_ordinary_identity"],
            "m4ce_identity_sha256": stage_a["m4ce_identity_sha256"],
            "callbacks_1405_fixture_sha256": stage_a["callbacks_1405_fixture_sha256"],
            "a2r_generated_files": {
                k: v["files"] for k, v in stage_a["a2r_generated"].items()
            },
        },
        "stage_b": {
            "assembly": assembly,
            "offline_build_cmd": b_build["argv"],
            "offline_build_seconds": b_build["seconds"],
            "run_cmd": b_run["argv"],
            "run_seconds": b_run["seconds"],
            "result": b_json,
        },
        "stage_c": {
            "control1_delete_dependency": {
                "deleted_file": "native-libs/libm6_bulk_a2r.a",
                "fail_rc": c1_fail["rc"],
                "named_error": c1_named_error,
                "stderr_excerpt": c1_fail["stderr"][-600:],
                "recovery_build_seconds": c1_rec_build["seconds"],
                "recovery_matches_stage_b": c1_rec_json == b_json,
                "recovery_result": c1_rec_json,
            },
            "control2_swap_library_and_version": {
                "init_build_seconds": c2_init_build["seconds"],
                "swapped_library_rc": c2_swap_lib_res["rc"],
                "swapped_library_rejection": c2_swap_lib_json,
                "swapped_version_rc": c2_swap_ver_res["rc"],
                "swapped_version_rejection": c2_swap_ver_json,
                "recovery_build_seconds": c2_rec_build["seconds"],
                "recovery_matches_stage_b": c2_rec_json == b_json,
                "recovery_result": c2_rec_json,
            },
            "control3_disconnect_service": {
                "init_build_seconds": c3_init_build["seconds"],
                "mid_session_disconnect_rc": c3_disc_res["rc"],
                "mid_session_disconnect_rejection": c3_disc_json,
                "service_unavailable_rc": c3_unavail_res["rc"],
                "service_unavailable_rejection": c3_unavail_json,
                "recovery_matches_stage_b": c3_rec_json == b_json,
                "recovery_result": c3_rec_json,
            },
        },
        "stage_d": stage_d,
        "lingering_processes": lingering,
    }
    report_path = out_dir / "c2-report.json"
    write_json(report_path, report)
    print(json.dumps({
        "status": "PASS",
        "report": str(report_path),
        "relocated_dir": str(relocated_dir),
        "total_rehearse_seconds": report["total_rehearse_seconds"],
        "stage_b_verified_artifacts": b_json["verified_artifacts"],
        "stage_b_raii": {
            "created": b_json["a2r"]["session_created"],
            "drops": b_json["a2r"]["session_drops"],
            "live": b_json["a2r"]["session_live"],
        },
        "stage_c_recoveries": {
            "delete_dep": report["stage_c"]["control1_delete_dependency"]["recovery_matches_stage_b"],
            "swap_lib_ver": report["stage_c"]["control2_swap_library_and_version"]["recovery_matches_stage_b"],
            "disconnect": report["stage_c"]["control3_disconnect_service"]["recovery_matches_stage_b"],
        },
        "stage_d_counts": {
            "verify_joint": stage_d["age_component"]["verify_joint"]["status"],
            "m6_inprocess_service": stage_d["age_component"]["m6_inprocess_service"]["passed"],
            "av_callbacks_async": stage_d["av_scheduler_async"]["callbacks_and_linux_async"]["passed"],
            "av_sched_968": stage_d["av_scheduler_async"]["sched_968"]["passed"],
            "ros2_p1007_foreign_views": stage_d["ros2_existing_views"]["p1007_foreign_views"]["passed"],
            "m5_dialect_rebuild": stage_d["dialect_plugin_rebuild"]["test_suite"]["passed"],
        },
        "lingering_processes": len(lingering),
    }, indent=2))


def main():
    parser = argparse.ArgumentParser(description="PLAN-1494 M6 C2 offline bootstrap rehearsal driver")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_prep = sub.add_parser("prepare", help="Prepare Stage A tools, fixtures, and A2R callers")
    p_prep.add_argument("--root", required=True, help="Fresh preparation root outside repo")

    p_reh = sub.add_parser("rehearse", help="Run Stage B relocated offline build/run, Stage C controls/recovery, and Stage D replays")
    p_reh.add_argument("--root", required=True, help="Prepared C2 root from `prepare`")
    p_reh.add_argument("--out", required=True, help="Fresh output directory for c2-report.json and control artifacts")
    p_reh.add_argument(
        "--relocated",
        default=None,
        help="Optional explicit relocated offline Rust project path (defaults to <out>/../relocated-offline)",
    )

    args = parser.parse_args()
    if args.cmd == "prepare":
        cmd_prepare(Path(args.root))
    elif args.cmd == "rehearse":
        out_path = Path(args.out).resolve()
        relocated = Path(args.relocated).resolve() if args.relocated else (out_path.parent / "relocated-offline")
        cmd_rehearse(Path(args.root), out_path, relocated)


if __name__ == "__main__":
    main()
