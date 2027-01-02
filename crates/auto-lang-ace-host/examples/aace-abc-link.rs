//! PLAN-1585 standalone CLI for deterministic sharded AVAD (`.abc`) fragment
//! splitting and linking (`split` / `link`). Used by `aace_l2_cache_measure.py`
//! and scripts; shares 100% of logic with `auto_lang_ace_host::abc_link`.

use auto_lang_ace_host::abc_link::{
    link_module_fragments, parse_link_manifest, split_abc_by_module,
};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;
use std::time::Instant;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: aace-abc-link <split|link> ...");
        process::exit(2);
    }
    let t0 = Instant::now();
    match args[0].as_str() {
        "split" => {
            // aace-abc-link split <in.abc> <in.sym> <plan.tsv> <out_receipt.json>
            // plan.tsv lines: <mod_logical>\t<out.abc>\t<out.sym>
            if args.len() != 5 {
                eprintln!("usage: aace-abc-link split <in.abc> <in.sym> <plan.tsv> <out_receipt.json>");
                process::exit(2);
            }
            let abc_bytes = fs::read(&args[1]).unwrap_or_else(|e| {
                eprintln!("read {}: {e}", args[1]);
                process::exit(1);
            });
            let sym_text = fs::read_to_string(&args[2]).unwrap_or_else(|e| {
                eprintln!("read {}: {e}", args[2]);
                process::exit(1);
            });
            let plan_text = fs::read_to_string(&args[3]).unwrap_or_else(|e| {
                eprintln!("read {}: {e}", args[3]);
                process::exit(1);
            });
            let mut outputs = Vec::new();
            for line in plan_text.lines() {
                let t = line.trim();
                if t.is_empty() || t.starts_with('#') {
                    continue;
                }
                let p: Vec<&str> = t.split('\t').collect();
                if p.len() != 3 {
                    eprintln!("bad split plan line: {t}");
                    process::exit(1);
                }
                outputs.push((p[0].to_string(), PathBuf::from(p[1]), PathBuf::from(p[2])));
            }
            let res = split_abc_by_module(&abc_bytes, &sym_text, &outputs).unwrap_or_else(|e| {
                eprintln!("split failed: {e}");
                process::exit(1);
            });
            let elapsed_ms = t0.elapsed().as_millis() as u64;
            let mut entries = serde_json::Map::new();
            for (k, (abc_b3, sym_b3, fns)) in res {
                entries.insert(
                    k,
                    serde_json::json!({
                        "abc_blake3": abc_b3,
                        "sym_blake3": sym_b3,
                        "fn_count": fns,
                    }),
                );
            }
            let out_json = serde_json::json!({
                "ok": true,
                "elapsed_ms": elapsed_ms,
                "modules": entries,
            });
            fs::write(&args[4], serde_json::to_string_pretty(&out_json).unwrap() + "\n")
                .unwrap_or_else(|e| {
                    eprintln!("write {}: {e}", args[4]);
                    process::exit(1);
                });
        }
        "link" => {
            // aace-abc-link link <manifest.tsv> <out.abc>
            if args.len() != 3 {
                eprintln!("usage: aace-abc-link link <manifest.tsv> <out.abc>");
                process::exit(2);
            }
            let text = fs::read_to_string(&args[1]).unwrap_or_else(|e| {
                eprintln!("read {}: {e}", args[1]);
                process::exit(1);
            });
            let manifest = parse_link_manifest(&text).unwrap_or_else(|e| {
                eprintln!("parse manifest: {e}");
                process::exit(1);
            });
            let sum = link_module_fragments(&manifest, &PathBuf::from(&args[2])).unwrap_or_else(
                |e| {
                    eprintln!("link failed: {e}");
                    process::exit(1);
                },
            );
            let elapsed_ms = t0.elapsed().as_millis() as u64;
            println!(
                "{}",
                serde_json::json!({
                    "ok": true,
                    "elapsed_ms": elapsed_ms,
                    "module_count": sum.module_count,
                    "function_count": sum.function_count,
                    "type_count": sum.type_count,
                    "const_count": sum.const_count,
                    "abc_bytes": sum.abc_bytes,
                    "abc_sha256": sum.abc_sha256,
                })
            );
        }
        other => {
            eprintln!("unknown subcommand `{other}`");
            process::exit(2);
        }
    }
}
