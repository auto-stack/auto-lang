//! PLAN-1390: product ELF emission on Spark. Inspect code, symbols and
//! relocations independently of the structural cache admission checks.
#![cfg(all(target_os = "linux", target_arch = "aarch64"))]

use ace_artifacts::store::ManagedStore;
use ace_av_core::mir::{MirConst, MirModule};
use ace_native::mn_target::{TargetDesc, TargetStage};
use ace_native::MnError;
use ace_native::{
    cache,
    config::{CONSOLE_WRITE_SYMBOL, LINUX_EXIT_SYMBOL},
    console, emit, symbols,
};
use cranelift_codegen::isa::CallConv;
use cranelift_object::object::{
    self, elf, Object, ObjectSection, ObjectSymbol, RelocationFlags, RelocationTarget, SectionKind,
    SymbolKind,
};
use std::{fs, path::Path};

fn inspect(bytes: &[u8], exported: &str, calls: &[&str], data_refs: usize, expected: Option<u32>) {
    let obj = object::File::parse(bytes).unwrap();
    assert_eq!(obj.architecture(), object::Architecture::Aarch64);
    assert_eq!(obj.format(), object::BinaryFormat::Elf);
    assert_eq!(obj.kind(), object::ObjectKind::Relocatable);
    assert!(obj.is_little_endian() && obj.is_64());
    let mut exports = obj
        .symbols()
        .filter(|s| s.is_definition() && s.is_global() && s.kind() == SymbolKind::Text);
    let sym = exports.next().unwrap();
    assert_eq!(sym.name().unwrap(), exported);
    assert!(exports.next().is_none());
    let sec = obj.section_by_index(sym.section_index().unwrap()).unwrap();
    assert_eq!(sec.kind(), SectionKind::Text);
    assert!(
        matches!(sec.flags(),object::SectionFlags::Elf{sh_flags} if sh_flags & elf::SHF_EXECINSTR as u64 !=0)
    );
    assert!(sec.align() >= 4 && sym.address() % 4 == 0 && sym.size() % 4 == 0);
    let body = sec.data_range(sym.address(), sym.size()).unwrap().unwrap();
    let word = |i: usize| u32::from_le_bytes(body[i..i + 4].try_into().unwrap());
    if let Some(n) = expected {
        assert_eq!(word(0) & 0xffe0001f, 0x52800000); // movz w0, imm16
        assert_eq!(word(0) >> 5 & 65535, n);
        assert_eq!(word(4), 0xd65f03c0); // ret
    }
    let mut refs = vec![];
    let mut data = 0;
    for (pos, r) in sec.relocations() {
        let RelocationTarget::Symbol(idx) = r.target() else {
            panic!("missing symbol")
        };
        let target = obj.symbol_by_index(idx).unwrap();
        let name = target.name().unwrap();
        assert!(!name.is_empty());
        let off = usize::try_from(pos.checked_sub(sym.address()).unwrap()).unwrap();
        assert_eq!(
            r.flags(),
            RelocationFlags::Elf {
                r_type: elf::R_AARCH64_ABS64
            }
        );
        assert_eq!(r.addend(), 0);
        assert_eq!(off % 4, 0);
        assert_eq!(&body[off..off + 8], &[0; 8]);
        // LDR Xt, PC+8 followed by a B over the inline 64-bit literal.
        let load = word(off - 8);
        assert_eq!(load & !31, 0x58000040);
        assert_eq!(word(off - 4), 0x14000003);
        if target.is_undefined() {
            assert!(target.is_global());
            assert_eq!(word(off + 8), 0xd63f0000 | ((load & 31) << 5)); // BLR Xt
            refs.push(name);
        } else {
            assert!(target.is_definition() && target.kind() == SymbolKind::Data);
            let dst = obj
                .section_by_index(target.section_index().unwrap())
                .unwrap();
            assert!(target.address() + target.size() <= dst.size());
            assert!(matches!(
                dst.kind(),
                SectionKind::ReadOnlyData | SectionKind::UninitializedData
            ));
            data += 1;
        }
    }
    assert_eq!(refs, calls);
    assert_eq!(data, data_refs);
}

const ARM: TargetDesc = TargetDesc::LINUX_AARCH64;
const X86: TargetDesc = TargetDesc::LINUX_X86_64;
const CALL: &str = "fn helper(v int) int { return v * 3 }\nfn main() int { return helper(14) }\n";
const HELLO: &str = include_str!("cases/linux_hello.at");

fn checked(source: &str) -> Vec<MirModule> {
    let module = console::console_compile(source, "d_main").expect("checked MIR");
    console::console_authorize(&module, &["console.stdout".into()]).unwrap();
    ace_av::cache::split_units(&module).unwrap()
}

fn emit_arm(
    unit: &MirModule,
    name: &str,
    source: &str,
    calls: &[&str],
    data_refs: usize,
    value: Option<u32>,
) -> emit::UnitObject {
    let obj = emit::emit_console_unit_elf_for_target(ARM, unit).unwrap();
    assert_eq!(
        obj.symbol,
        symbols::function_symbol(&unit.owner, &unit.funcs[0].name)
    );
    inspect(&obj.bytes, &obj.symbol, calls, data_refs, value);
    if let Some(dir) = std::env::var_os("M35_OBJECT_OUT") {
        let dir = Path::new(&dir);
        fs::create_dir_all(dir).unwrap();
        let meta =
            cache::CoffMeta::for_unit_elf_target(unit, cache::content_hash(source.as_bytes()), ARM)
                .unwrap();
        let key = cache::elf_unit_key(&meta);
        let index = serde_json::json!({
            "source_blake3":meta.fp,"target":meta.target,"abi":meta.abi,"unit":meta.unit,
            "export":obj.symbol,"calls":calls,"data_refs":data_refs,"layer":key.layer,
            "key":key.components,"file":format!("{name}.o"),"object_blake3":cache::content_hash(&obj.bytes)
        });
        fs::write(dir.join(format!("{name}.o")), &obj.bytes).unwrap();
        fs::write(
            dir.join(format!("{name}.json")),
            serde_json::to_vec_pretty(&index).unwrap(),
        )
        .unwrap();
    }
    obj
}

#[test]
fn explicit_isa_and_stage_guards() {
    for t in TargetDesc::ALL {
        let isa = emit::make_isa_for_target(t).unwrap();
        assert_eq!(isa.triple().to_string(), t.triple());
        assert!(!isa.flags().is_pic());
        assert_eq!(
            isa.default_call_conv(),
            if t == TargetDesc::WINDOWS_X86_64 {
                CallConv::WindowsFastcall
            } else {
                CallConv::SystemV
            }
        );
    }
    assert!(TargetDesc::parse("riscv64gc-unknown-linux-gnu").is_err());
    let unit = &checked(CALL)[0];
    assert!(matches!(
        emit::emit_console_unit_elf_for_target(TargetDesc::WINDOWS_X86_64, unit),
        Err(MnError::Unsupported("target", _))
    ));
    ARM.require(TargetStage::Objects).unwrap();
    ARM.require(TargetStage::Executable).unwrap();
    ARM.require(TargetStage::Runtime).unwrap();
    // Stage delivery does not authorize a missing staticlib.
    assert!(matches!(
        ARM.require_runtime_library(std::path::Path::new("")),
        Err(MnError::Infra(message)) if message.contains("PREPARATION_REQUIRED")
    ));
}

#[test]
fn checked_scalar_changes_code_and_invalid_source_is_rejected() {
    let bad = console::console_compile("fn main() int { return true }", "d_main").unwrap_err();
    assert_eq!(bad.code, "source.type-mismatch");
    for value in [42, 43] {
        let source = format!("fn main() int {{ return {value} }}");
        let u = &checked(&source)[0];
        assert_eq!(u.consts, [MirConst::I32(value)]);
        emit_arm(
            u,
            &format!("scalar-{value}"),
            &source,
            &[],
            0,
            Some(value as u32),
        );
    }
}

#[test]
fn imported_helper_and_console_literal_relocations() {
    let units = checked(CALL);
    assert_eq!(units.len(), 2);
    let unit = |name: &str| units.iter().find(|u| u.funcs[0].name == name).unwrap();
    let callee = emit_arm(
        unit("d_helper"),
        "helper",
        CALL,
        &[LINUX_EXIT_SYMBOL],
        0,
        None,
    );
    let caller = emit_arm(unit("d_main"), "caller", CALL, &[&callee.symbol], 0, None);
    assert_eq!(
        caller.imports,
        [("fn:d_helper".to_string(), callee.symbol.clone())]
    );
    let mir = console::console_compile(HELLO, "d_main").unwrap();
    assert_eq!(
        console::console_authorize(&mir, &[]).unwrap_err().code,
        "host.unauthorized"
    );
    emit_arm(
        &checked(HELLO)[0],
        "hello",
        HELLO,
        &[CONSOLE_WRITE_SYMBOL, LINUX_EXIT_SYMBOL],
        2,
        None,
    );
}

fn scratch(tag: &str) -> std::path::PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("spark1390-{tag}-{}-{nonce}", std::process::id()));
    fs::create_dir(&root).unwrap();
    root
}

#[test]
fn same_source_reopens_both_slots_without_crossing_targets() {
    let unit = &checked(HELLO)[0];
    let root = scratch("aba");
    let fp = cache::content_hash(HELLO.as_bytes());
    let a = cache::CoffMeta::for_unit_elf(unit, fp.clone()).unwrap();
    let b = cache::CoffMeta::for_unit_elf_target(unit, fp, ARM).unwrap();
    assert_ne!(cache::elf_unit_key(&a), cache::elf_unit_key(&b));
    let x86 = emit::emit_console_unit_elf(unit).unwrap().bytes;
    assert_eq!(
        x86,
        emit::emit_console_unit_elf_for_target(X86, unit)
            .unwrap()
            .bytes
    );
    let arm = emit::emit_console_unit_elf_for_target(ARM, unit)
        .unwrap()
        .bytes;
    ace_av::elf_admission::check_elf_relocatable(&x86).unwrap();
    assert!(ace_av::elf_admission::check_elf_relocatable(&arm).is_err());
    {
        let store = ManagedStore::open(&root).unwrap();
        for (meta, bytes) in [(&a, &x86), (&b, &arm)] {
            assert_eq!(cache::get_unit_elf(&store, meta).unwrap(), None);
            cache::put_unit_elf(&store, None, meta, bytes).unwrap();
        }
        assert_eq!(
            cache::get_unit_elf(&store, &a).unwrap().as_ref(),
            Some(&x86)
        );
        let mut wrong = b.clone();
        wrong.abi = a.abi.clone();
        assert!(matches!(
            cache::get_unit_elf(&store, &wrong),
            Err(MnError::Admit("target", _))
        ));
        assert!(matches!(
            cache::put_unit_elf(&store, None, &b, &x86),
            Err(MnError::Admit("elf", _))
        ));
    }
    {
        let store = ManagedStore::open_existing(&root).unwrap();
        for (meta, bytes) in [(&a, &x86), (&b, &arm)] {
            assert_eq!(
                cache::get_unit_elf(&store, meta).unwrap().as_ref(),
                Some(bytes)
            );
        }
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn corrupt_objects_are_refused_even_with_matching_envelope_hashes() {
    use ace_artifacts::{codec::ChunkKind, store::PutRequest};
    use ace_native::config::ELF_UNIT_LAYER;
    let root = scratch("restore");
    let caller = checked(CALL)
        .into_iter()
        .find(|u| u.funcs[0].name == "d_main")
        .unwrap();
    let fp = cache::content_hash(CALL.as_bytes());
    let arm = emit::emit_console_unit_elf_for_target(ARM, &caller)
        .unwrap()
        .bytes;
    let x86 = emit::emit_console_unit_elf(&caller).unwrap().bytes;
    let coff = emit::emit_console_unit_coff(&caller).unwrap().bytes;
    for (target, good, other, foreign_type) in [(ARM, &arm, &x86, 1u32), (X86, &x86, &arm, 257u32)]
    {
        let meta = cache::CoffMeta::for_unit_elf_target(&caller, fp.clone(), target).unwrap();
        let dir = root.join(target.triple());
        let store = ManagedStore::open(&dir).unwrap();
        cache::put_unit_elf(&store, None, &meta, good).unwrap();
        let key = cache::elf_unit_key(&meta);
        let payload = store
            .get_artifact(ELF_UNIT_LAYER.id, &key)
            .unwrap()
            .unwrap()
            .payload;
        let header = std::str::from_utf8(payload.strip_suffix(good.as_slice()).unwrap()).unwrap();
        for (field, replacement) in [("schema", "stale"), ("sha256", "wrong")] {
            let original = header
                .lines()
                .find(|line| line.starts_with(&format!("{field} ")))
                .unwrap();
            let mut damaged = header
                .replace(original, &format!("{field} {replacement}"))
                .into_bytes();
            damaged.extend_from_slice(good);
            let copy = ManagedStore::open(&dir.join(field)).unwrap();
            copy.put_artifact(PutRequest {
                layer: ELF_UNIT_LAYER.id,
                key: key.clone(),
                kind: ChunkKind::LayoutData,
                payload: damaged,
                edges: vec![],
                project: None,
            })
            .unwrap();
            assert!(
                matches!(cache::get_unit_elf(&copy, &meta), Err(MnError::Admit(k, _)) if k == field)
            );
        }
        let parsed = object::File::parse(&good[..]).unwrap();
        let shoff = u64::from_le_bytes(good[40..48].try_into().unwrap()) as usize;
        let text_header = shoff + 64 * parsed.section_by_name(".text").unwrap().index().0;
        let rel = parsed
            .section_by_name(".rela.text")
            .unwrap()
            .file_range()
            .unwrap()
            .0 as usize;
        let change = |at: usize, replacement: &[u8]| {
            let mut copy = good.clone();
            copy[at..at + replacement.len()].copy_from_slice(replacement);
            assert_ne!(copy, *good);
            copy
        };
        let mut relabeled = other.clone();
        relabeled[18..20].copy_from_slice(&target.elf_machine().to_le_bytes());
        let mut bad = vec![
            ("machine", other.clone()),
            ("header-only", relabeled),
            ("coff", coff.clone()),
            ("section", change(40, &u64::MAX.to_le_bytes())),
            ("name-index", change(62, &u16::MAX.to_le_bytes())),
            ("name-offset", change(text_header, &u32::MAX.to_le_bytes())),
            ("alignment", change(text_header + 48, &5u64.to_le_bytes())),
            ("offset", change(rel, &u64::MAX.to_le_bytes())),
            ("kind", change(rel + 8, &foreign_type.to_le_bytes())),
            ("symbol", change(rel + 12, &u32::MAX.to_le_bytes())),
        ];
        let function = meta.symbol.as_bytes();
        let name_offset = good
            .windows(function.len())
            .position(|w| w == function)
            .unwrap();
        bad.push(("export", change(name_offset, b"z")));
        if target == ARM {
            bad.push((
                "call-on-data",
                change(rel + 8, &elf::R_AARCH64_CALL26.to_le_bytes()),
            ));
            bad.push(("unaligned", change(rel, &1u64.to_le_bytes())));
            bad.push(("addend", change(rel + 16, &1u64.to_le_bytes())));
        }
        for (tag, bytes) in bad {
            let copy = ManagedStore::open(&dir.join(tag)).unwrap();
            if target == ARM {
                assert!(matches!(
                    cache::put_unit_elf(&copy, None, &meta, &bytes),
                    Err(MnError::Admit("elf", _))
                ));
                assert!(cache::get_unit_elf(&copy, &meta).unwrap().is_none());
                // Inject after the writer. Rebind the real envelope's hash and
                // length so that only the inner object check can reject it.
                let mut forged = header
                    .replace(&cache::content_hash(good), &cache::content_hash(&bytes))
                    .replace(
                        &format!("len {}", good.len()),
                        &format!("len {}", bytes.len()),
                    )
                    .into_bytes();
                forged.extend_from_slice(&bytes);
                copy.put_artifact(PutRequest {
                    layer: ELF_UNIT_LAYER.id,
                    key: key.clone(),
                    kind: ChunkKind::LayoutData,
                    payload: forged,
                    edges: vec![],
                    project: None,
                })
                .unwrap();
            } else {
                cache::put_unit_elf(&copy, None, &meta, &bytes).expect("legacy pollution control");
            }
            let err = cache::get_unit_elf(&copy, &meta).unwrap_err();
            assert!(matches!(&err, MnError::Admit("elf", _)), "{tag}: {err:?}");
            assert_eq!(
                cache::get_unit_elf(&store, &meta).unwrap().as_ref(),
                Some(good)
            );
        }
    }
    fs::remove_dir_all(root).unwrap();
}
