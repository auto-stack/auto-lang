//! PLAN-1040: the Linux support object — raw machine code the build tool
//! generates and loads into the target link (`mn-linux-support`).
//!
//! Cranelift has no generic inline-asm surface, so the few pieces the
//! Linux lane needs below the Cranelift boundary are emitted here as
//! short hand-assembled x86-64 or AArch64 stubs inside one ELF64 relocatable object
//! (design §3: compiler-generated short machine-code stubs — the calling
//! semantics still come from the shared verify/MIR pipeline, there is no
//! second semantics path):
//!
//! - `_start` — the process entry: nulls the frame pointer, walks the
//!   kernel stack (argc/argv/envp) to auxv, stores `AT_PAGESZ` into
//!   `mn_pagesz`, aligns the stack and `call`s the Cranelift `ac_start`
//!   wrapper (which owns the explicit `exit_group`). If `ac_start` ever
//!   returns it still exits 70 (the frozen trap code) — never falls off.
//! - `mn_syscall1..6` — AAPCS64 to svc (x8, x0..x5) or System V to x86-64
//!   kernel ABI (`rax`=nr, args `rdi/rsi/rdx/r10/r8/r9`; `rcx`/`r11`
//!   clobbered), returning the raw kernel value bit-exact.
//! - `mn_exit` — `exit_group(code)` via `mn_syscall1`'s encoding; never
//!   returns (`ud2` guard).
//! - `mn_pagesz` — the 8-byte page-size slot `_start` fills.
//!
//! Zero libc/CRT, zero imports besides the two link-time references
//! (`ac_start`, and the local `mn_pagesz` slot).

use crate::config::{
    LINUX_EXIT_SYMBOL, LINUX_PAGESZ_SYMBOL, LINUX_START_TRAMPOLINE, LINUX_SYSCALL_SYMBOLS,
    MAX_COFF_BYTES,
};
use crate::MnError;
use cranelift_object::object::write::{
    Object, Relocation, RelocationFlags, Symbol as WriteSymbol, SymbolSection,
};
use cranelift_object::object::{
    elf::R_X86_64_PC32, elf::R_X86_64_PLT32, Architecture, BinaryFormat, Endianness, SectionKind,
    SymbolFlags, SymbolKind, SymbolScope,
};

/// Minimal label-based assembler for the fixed stub set below. Only the
/// pieces the Linux lane needs — internal jumps (rel8) are backpatched;
/// cross-object references (ac_start, mn_pagesz) become relocations.
struct StubAsm {
    out: Vec<u8>,
    labels: Vec<(&'static str, usize)>,
    holes: Vec<(usize, u8, &'static str)>,
}

impl StubAsm {
    fn new() -> Self {
        Self {
            out: Vec::new(),
            labels: Vec::new(),
            holes: Vec::new(),
        }
    }

    fn label(&mut self, name: &'static str) {
        self.labels.push((name, self.out.len()));
    }

    fn emit(&mut self, bytes: &'static [u8]) {
        self.out.extend_from_slice(bytes);
    }

    /// rel8 jump placeholder (opcode already emitted by `prefix`).
    fn rel8(&mut self, prefix: &'static [u8], target: &'static str) {
        self.emit(prefix);
        let at = self.out.len();
        self.emit(&[0]);
        self.holes.push((at, 1, target));
    }

    fn finish(mut self) -> Vec<u8> {
        let base = self.out.len();
        for (at, width, target) in self.holes.drain(..) {
            let pos = self
                .labels
                .iter()
                .find(|(n, _)| *n == target)
                .map(|(_, p)| *p)
                .unwrap_or_else(|| panic!("stub label {target} missing"));
            let disp = pos as i64 - (at as i64 + width as i64);
            let slice = &mut self.out[at..at + width as usize];
            match width {
                1 => {
                    let d = i8::try_from(disp).expect("rel8 in range");
                    slice.copy_from_slice(&d.to_le_bytes());
                }
                4 => {
                    let d = i32::try_from(disp).expect("rel32 in range");
                    slice.copy_from_slice(&d.to_le_bytes());
                }
                _ => unreachable!(),
            }
        }
        debug_assert_eq!(base, self.out.len());
        self.out
    }
}

const AT_PAGESZ: i64 = 6;

fn assemble_start() -> (Vec<u8>, usize, usize) {
    // Returns (code, lea_pagesz_hole_offset, call_start_hole_offset).
    let mut a = StubAsm::new();
    a.emit(&[0x31, 0xED]); // xor ebp, ebp
    a.emit(&[0x48, 0x89, 0xE7]); // mov rdi, rsp
    a.emit(&[0x48, 0x8B, 0x07]); // mov rax, [rdi]        (argc)
    a.emit(&[0x48, 0x8D, 0x77, 0x08]); // lea rsi, [rdi+8] (argv)
    a.emit(&[0x48, 0x8D, 0x34, 0xC6]); // lea rsi, [rsi+rax*8]
    a.emit(&[0x48, 0x83, 0xC6, 0x08]); // add rsi, 8        (skip argv NULL) → envp
    a.emit(&[0x48, 0x89, 0xF7]); // mov rdi, rsi
    a.emit(&[0x48, 0xC7, 0xC1, 0xFF, 0xFF, 0xFF, 0xFF]); // mov rcx, -1
    a.emit(&[0x31, 0xC0]); // xor eax, eax
    a.emit(&[0xFC]); // cld
    a.emit(&[0xF2, 0x48, 0xAF]); // repnz scasq → rdi = auxv (envp NULL consumed)
    a.label("aux");
    a.emit(&[0x48, 0x8B, 0x07]); // mov rax, [rdi]       (auxv key)
    a.emit(&[0x48, 0x83, 0xF8, AT_PAGESZ as u8]); // cmp rax, 6
    a.rel8(&[0x74], "found"); // je found
    a.emit(&[0x48, 0x85, 0xC0]); // test rax, rax
    a.rel8(&[0x74], "null"); // je null (AT_NULL)
    a.emit(&[0x48, 0x83, 0xC7, 0x10]); // add rdi, 16
    a.rel8(&[0xEB], "aux"); // jmp aux
    a.label("found");
    a.emit(&[0x48, 0x8B, 0x4F, 0x08]); // mov rcx, [rdi+8]  (AT_PAGESZ value)
    a.rel8(&[0xEB], "store"); // jmp store
    a.label("null");
    a.emit(&[0x31, 0xC9]); // xor ecx, ecx      (fail closed: no auxv → 0)
    a.label("store");
    // lea rdx, [rip+rel32]  → mn_pagesz (R_X86_64_PC32, addend -4)
    a.emit(&[0x48, 0x8D, 0x15]);
    let lea_hole = a.out.len();
    a.emit(&[0, 0, 0, 0]);
    a.emit(&[0x48, 0x89, 0x0A]); // mov [rdx], rcx
    a.emit(&[0x48, 0x83, 0xE4, 0xF0]); // and rsp, -16
                                       // call rel32 → ac_start (R_X86_64_PLT32, addend -4)
    a.emit(&[0xE8]);
    let call_hole = a.out.len();
    a.emit(&[0, 0, 0, 0]);
    a.emit(&[0xB8, 0xE7, 0x00, 0x00, 0x00]); // mov eax, 231 (exit_group)
    a.emit(&[0xBF, 0x46, 0x00, 0x00, 0x00]); // mov edi, 70 (frozen trap exit)
    a.emit(&[0x0F, 0x05]); // syscall
    a.emit(&[0xF4]); // hlt (never reached)
    (a.finish(), lea_hole, call_hole)
}

/// `mn_syscallN(nr, a1.., ..) -> i64` — SysV in, kernel ABI out.
/// Marshalling order avoids clobbering before the last read; only
/// caller-saved registers are touched (rcx/r11 die inside `syscall`).
fn assemble_syscall_n(n: usize) -> Vec<u8> {
    let mut c = Vec::new();
    let mut e = |b: &[u8]| c.extend_from_slice(b);
    if n >= 6 {
        e(&[0x4C, 0x8B, 0x5C, 0x24, 0x08]); // mov r11, [rsp+8]  (a6, stack arg)
    }
    e(&[0x48, 0x89, 0xF8]); // mov rax, rdi  (nr)
    e(&[0x48, 0x89, 0xF7]); // mov rdi, rsi  (a1)
    if n >= 2 {
        e(&[0x48, 0x89, 0xD6]); // mov rsi, rdx  (a2)
    }
    if n >= 3 {
        e(&[0x48, 0x89, 0xCA]); // mov rdx, rcx  (a3)
    }
    if n >= 4 {
        e(&[0x4D, 0x89, 0xC2]); // mov r10, r8   (a4)
    }
    if n >= 5 {
        e(&[0x4D, 0x89, 0xC8]); // mov r8, r9    (a5)
    }
    if n >= 6 {
        e(&[0x4D, 0x89, 0xD9]); // mov r9, r11   (a6)
    }
    e(&[0x0F, 0x05]); // syscall
    e(&[0xC3]); // ret
    c
}

/// `mn_exit(code)` — `exit_group` via the raw ABI; `ud2` guards the
/// never-returning contract.
fn assemble_exit() -> Vec<u8> {
    let mut c = Vec::new();
    c.extend_from_slice(&[0xB8, 0xE7, 0x00, 0x00, 0x00]); // mov eax, 231
    c.extend_from_slice(&[0x0F, 0x05]); // syscall (rdi = code already)
    c.extend_from_slice(&[0x0F, 0x0B]); // ud2
    c.extend_from_slice(&[0xC3]); // ret (unreachable; alignment)
    c
}

/// Emit the standalone `mn-linux-support` ELF64 relocatable object — the
/// Linux x86-64 target's support object (`TargetDesc::LINUX_X86_64`).
/// Symbols: `_start`, `mn_syscall1..6`, `mn_exit` (global text) and the
/// writable zero-initialized `mn_pagesz` slot. Exactly two relocations:
/// the `ac_start` call (PLT32) and the local `mn_pagesz` reference (PC32).
pub fn emit_linux_support_object() -> Result<Vec<u8>, MnError> {
    emit_linux_support_object_for(crate::mn_target::TargetDesc::LINUX_X86_64)
}

const SVC: u32 = 0xd4000001;
const RET: u32 = 0xd65f03c0;
const BRK: u32 = 0xd4200000;

fn arm_words(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

// Linux arm64 supplies a 16-byte aligned SP. Keep it intact across the BL.
// The only valid arm64 translation granules are 4, 16 and 64 KiB. Reject
// AT_NULL before AT_PAGESZ, a bad value, or an unexpected wrapper return.
fn arm_start(exit_group: u32) -> (Vec<u8>, usize, usize) {
    let code = arm_words(&[
        0x910003e9,                                               // mov x9, sp
        0xaa1f03fd,                                               // mov x29, xzr
        0xf2400d3f,                                               // tst x9, #15
        0x540002a1,                                               // b.ne fail
        0xf840852a,                                               // ldr x10, [x9], #8   (argc)
        0x8b0a0d29,                                               // add x9, x9, x10, lsl #3
        0xf840852a, // ldr x10, [x9], #8   (argv terminator)
        0xb500022a, // cbnz x10, fail
        0xf840852a, // env: ldr x10, [x9], #8
        0xb5ffffea, // cbnz x10, env
        0xaa0903ed, // mov x13, x9 (auxv base)
        0xa8c12d2a, // aux: ldp x10, x11, [x9], #16
        0xb400018a, // cbz x10, fail
        0xf100195f, // cmp x10, #6
        0x54ffffa1, // b.ne aux
        0xf140057f, // cmp x11, #1, lsl #12
        0x540000a0, // b.eq store
        0xf140117f, // cmp x11, #4, lsl #12
        0x54000060, // b.eq store
        0xf140417f, // cmp x11, #16, lsl #12
        0x54000081, // b.ne fail
        0x580000ec, // store: ldr x12, slot
        0xa900358b, // stp x11, x13, [x12] (page size, auxv)
        0x94000000, // 0x5c: bl ac_start
        0x52800000 | (crate::config::TRAP_EXIT_CODE as u32) << 5, // fail: mov w0, #70
        exit_group,
        SVC,
        BRK,
        0,
        0, // 0x70: slot: .xword mn_pagesz
    ]);
    (code, 0x70, 0x5c)
}

fn arm_syscall(n: usize) -> Vec<u8> {
    // Save nr first, then move x1..xn down one register in ascending order.
    // Only caller-saved registers, x30 holds the original return address.
    let mut words = vec![0xaa0003e8]; // mov x8, x0
    for dst in 0..n as u32 {
        words.push(0xaa0003e0 | ((dst + 1) << 16) | dst);
    }
    words.extend([SVC, RET]);
    arm_words(&words)
}

/// Emit the selected freestanding entry and syscall stubs. The default
/// entry above remains x86-64 even on an ARM build host.
pub fn emit_linux_support_object_for(
    target: crate::mn_target::TargetDesc,
) -> Result<Vec<u8>, MnError> {
    use cranelift_object::object::elf::{R_AARCH64_ABS64, R_AARCH64_CALL26};
    target.require_linux_door()?;
    let arm = target == crate::mn_target::TargetDesc::LINUX_AARCH64;
    let (arch, align, call_kind, slot_kind, addend, start, exit_code) = if arm {
        let nr = target.linux_syscalls().unwrap().exit_group as u32;
        let exit_group = 0xd2800008 | nr << 5; // mov x8, #__NR_exit_group
        (
            Architecture::Aarch64,
            8,
            R_AARCH64_CALL26,
            R_AARCH64_ABS64,
            0,
            arm_start(exit_group),
            arm_words(&[exit_group, SVC, BRK]),
        )
    } else {
        (
            Architecture::X86_64,
            1,
            R_X86_64_PLT32,
            R_X86_64_PC32,
            -4,
            assemble_start(),
            assemble_exit(),
        )
    };
    let mut obj = Object::new(BinaryFormat::Elf, arch, Endianness::Little);
    let text = obj.add_section(Vec::new(), b".text".to_vec(), SectionKind::Text);
    let bss = obj.add_section(Vec::new(), b".bss".to_vec(), SectionKind::UninitializedData);

    let (start_code, slot_hole, call_hole) = start;
    let start_len = start_code.len();
    let mut text_all = start_code;
    let mut stub_offs: Vec<(&str, usize, usize)> = Vec::new(); // (name, off, len)
    if arm {
        // Compiler-builtins for outlined atomics reference getauxval.
        // Read the actual kernel vector, including AT_HWCAP. The literal
        // immediately preceding this function is the relocated page slot.
        let getauxval = arm_words(&[
            0x58ffffc1, // ldr x1, .-8
            0xf9400421, // ldr x1, [x1, #8]
            0xa8c10c22, // next: ldp x2, x3, [x1], #16
            0xb40000a2, // cbz x2, missing
            0xeb00005f, // cmp x2, x0
            0x54ffffa1, // b.ne next
            0xaa0303e0, // mov x0, x3
            RET, 0xaa1f03e0, // missing: mov x0, xzr
            RET,
        ]);
        stub_offs.push(("getauxval", text_all.len(), getauxval.len()));
        text_all.extend_from_slice(&getauxval);
    }
    for (i, name) in LINUX_SYSCALL_SYMBOLS.iter().enumerate() {
        let code = if arm {
            arm_syscall(i + 1)
        } else {
            assemble_syscall_n(i + 1)
        };
        let off = text_all.len();
        let len = code.len();
        text_all.extend_from_slice(&code);
        stub_offs.push((name, off, len));
    }
    let exit_off = text_all.len();
    let exit_len = exit_code.len();
    text_all.extend_from_slice(&exit_code);

    let start_sym = obj.add_symbol(WriteSymbol {
        name: LINUX_START_TRAMPOLINE.as_bytes().to_vec(),
        value: 0,
        size: start_len as u64,
        kind: SymbolKind::Text,
        scope: SymbolScope::Linkage,
        weak: false,
        section: SymbolSection::Section(text),
        flags: SymbolFlags::None,
    });
    obj.add_symbol_data(start_sym, text, &text_all[..start_len], align);
    for (name, off, len) in &stub_offs {
        let sym = obj.add_symbol(WriteSymbol {
            name: name.as_bytes().to_vec(),
            value: 0,
            size: *len as u64,
            kind: SymbolKind::Text,
            scope: SymbolScope::Linkage,
            weak: false,
            section: SymbolSection::Section(text),
            flags: SymbolFlags::None,
        });
        obj.add_symbol_data(sym, text, &text_all[*off..*off + *len], 1);
    }
    let exit_sym = obj.add_symbol(WriteSymbol {
        name: LINUX_EXIT_SYMBOL.as_bytes().to_vec(),
        value: 0,
        size: exit_len as u64,
        kind: SymbolKind::Text,
        scope: SymbolScope::Linkage,
        weak: false,
        section: SymbolSection::Section(text),
        flags: SymbolFlags::None,
    });
    obj.add_symbol_data(exit_sym, text, &text_all[exit_off..exit_off + exit_len], 1);

    let pagesz_sym = obj.add_symbol(WriteSymbol {
        name: LINUX_PAGESZ_SYMBOL.as_bytes().to_vec(),
        value: 0,
        size: 8,
        kind: SymbolKind::Data,
        scope: SymbolScope::Linkage,
        weak: false,
        section: SymbolSection::Section(bss),
        flags: SymbolFlags::None,
    });
    obj.add_symbol_bss(pagesz_sym, bss, 8, 8);
    if arm {
        obj.append_section_bss(bss, 8, 8); // private auxv pointer at mn_pagesz + 8
    }

    // The `ac_start` import the `_start` trampoline calls.
    let ac_start_sym = obj.add_symbol(WriteSymbol {
        name: crate::config::START_SYMBOL.as_bytes().to_vec(),
        value: 0,
        size: 0,
        kind: SymbolKind::Text,
        scope: SymbolScope::Linkage,
        weak: false,
        section: SymbolSection::Undefined,
        flags: SymbolFlags::None,
    });

    obj.add_relocation(
        text,
        Relocation {
            offset: call_hole as u64,
            symbol: ac_start_sym,
            addend,
            flags: RelocationFlags::Elf { r_type: call_kind },
        },
    )
    .map_err(|e| MnError::Backend(format!("linux support call reloc: {e}")))?;
    obj.add_relocation(
        text,
        Relocation {
            offset: slot_hole as u64,
            symbol: pagesz_sym,
            addend,
            flags: RelocationFlags::Elf { r_type: slot_kind },
        },
    )
    .map_err(|e| MnError::Backend(format!("linux support pagesz reloc: {e}")))?;

    let bytes = obj
        .write()
        .map_err(|e| MnError::Backend(format!("write linux support object: {e}")))?;
    if bytes.len() > MAX_COFF_BYTES {
        return Err(MnError::Resource(
            "coff-size",
            format!(
                "linux support object {} bytes above the frozen cap",
                bytes.len()
            ),
        ));
    }
    Ok(bytes)
}
