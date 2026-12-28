//! PLAN-1306 (`FFI-2A`): `#[repr(C)]` Struct & Enum Cross-Boundary Interop
//!
//! - V-01 (MSVC `cl.exe` layout oracle): compiles real C definitions with `cl.exe`
//!   to compute `sizeof`, `__alignof`, and `offsetof` and compares bit-for-bit against
//!   `CStructDef::layout()` and `win64_is_register_sized`.
//! - V-02 (AV/C): `#[repr(C)]` structs (1B/3B/8B/all-10-scalars/nested/fixed `[i32; 3]` array),
//!   signed & unsigned C enums (`CEnum` bitflags), Win64 register vs indirect/`sret`,
//!   `Const`/`Mut`/`Out` pointers, fallible struct & enum returns + Traps, and negative
//!   `foreign.enum`, `foreign.bool`, `foreign.char`, `foreign.array-len` boundary checks.
//! - V-03 (AV/Rust): symmetric `#[repr(C)] pub struct` + `#[repr(i32|u32)] pub enum`
//!   across `S`, `&S`, `&mut S`, `-> S`, `-> E`, `Result<S, i32>`, `Option<S>`.
//! - V-04 (AC Cranelift Win64 PE): compiles the exact `use.c` source from V-02 through
//!   `ace_native` + `rust-lld` + `collections_runtime` and verifies native PE exit code parity.
#![cfg(windows)]

use ace_abi::rust_provider::{
    build_c_dll_with, build_source, c_authority, open_c_provider, open_session_from_build,
    sdk_include_dirs, F0Session, RawLibrary,
};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::foreign_exec::{
    is_dynamic_admissible, resource_sig_hash, DynamicCallable, ForeignCallable, ForeignStub,
    ForeignStubTable,
};
use ace_foreign_contract::manual::{AdmittedForeign, SOURCE_CAP};
use ace_foreign_contract::resource::{
    win64_is_register_sized, CEnumDef, CFieldType, CStructDef, RESOURCE_CAP,
};
use std::path::{Path, PathBuf};

struct Scope(PathBuf);
impl std::ops::Deref for Scope {
    type Target = Path;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl Drop for Scope {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scope(tag: &str) -> Scope {
    let root = std::env::temp_dir().join(format!("p1306-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    Scope(root)
}

fn run_foreign_lang(
    source: &str,
    admitted: &AdmittedForeign,
    table: &mut ForeignStubTable,
) -> ExecOutcome {
    let caps = [
        "ac.source.language.av/v1".to_string(),
        SOURCE_CAP.to_string(),
        RESOURCE_CAP.to_string(),
    ];
    let program = ace_av::foreign_source::compile_foreign_program(
        source,
        "main.at",
        "d_main",
        &caps,
        admitted,
    )
    .expect("compile_foreign_program");
    let decoded = ace_av_core::abc::decode_abc(&program.abc).unwrap();
    let loaded =
        ace_av_core::abc_verify::verify_abc_foreign(decoded, &program.owner, table).expect("admits");
    ace_av_core::av::execute_foreign(
        &loaded,
        &ace_av_core::av::ExecLimits {
            wall: std::time::Duration::from_secs(10),
            ..Default::default()
        },
        &ace_av_core::av::CancelFlag::new(false),
        table,
    )
    .expect("execute_foreign")
    .0
}

fn run_avrs(source: &str, session: &mut F0Session) -> ExecOutcome {
    let caps = [
        "ac.source.language.av/v1".to_string(),
        SOURCE_CAP.to_string(),
        RESOURCE_CAP.to_string(),
    ];
    let program = ace_av::foreign_source::compile_foreign_program(
        source,
        "main.at",
        "d_main",
        &caps,
        &session.admitted,
    )
    .expect("avrs app compiles");
    let decoded = ace_av_core::abc::decode_abc(&program.abc).unwrap();
    let loaded = ace_av_core::abc_verify::verify_abc_foreign(
        decoded,
        &program.owner,
        session.session.table(),
    )
    .expect("avrs admits");
    session
        .session
        .execute(
            &loaded,
            &ace_av_core::av::ExecLimits {
                wall: std::time::Duration::from_secs(10),
                ..Default::default()
            },
            &ace_av_core::av::CancelFlag::new(false),
        )
        .expect("avrs runs")
        .0
}

const ORACLE_C_HEADER: &str = r#"// auto-ffi-c provider p1306_oracle/1 target=x86_64-pc-windows-msvc
#include <stdint.h>
#include <stdbool.h>

// auto-ffi-c fn p1306_oracle_probe form=pure ret=i32
int32_t p1306_oracle_probe(int32_t kind, int32_t idx);
"#;

const ORACLE_C_IMPL: &str = r#"#include "p1306_oracle.h"
#define offsetof(st, m) ((uint64_t)(const void*)&(((const st*)64)->m) - 64ULL)

typedef uint32_t char32_t;
typedef enum { OMODE_A = 0, OMODE_B = 2 } OracleMode;
typedef struct { uint8_t a; } OTiny1;
typedef struct { int8_t a; uint8_t b; } OTiny2;
typedef struct { int8_t a; uint8_t b; int8_t c; } OTiny3;
typedef struct { int32_t x; } OSmall4;
typedef struct { int8_t a; uint8_t b; uint8_t c; uint8_t d; uint8_t e; } OUnaligned5;
typedef struct { int32_t x; int32_t y; } OSmall8;
typedef struct { int32_t a; int32_t b; int32_t c; } OOdd12;
typedef struct { int8_t tag; int64_t val; } OPadded16;
typedef struct {
    int8_t a;
    int32_t b;
    uint8_t c;
    int64_t d;
    uint32_t e;
    float f;
    uint64_t g;
    bool h;
    double i;
    char32_t j;
} OAllScalars;
typedef struct {
    OSmall4 head;
    int32_t items[4];
    OracleMode mode;
    int8_t tail;
} ONestedWithArray;

int32_t p1306_oracle_probe(int32_t kind, int32_t idx) {
    // idx == -2 => sizeof, idx == -1 => alignof, idx >= 0 => field offset
    switch (kind) {
        case 0:
            if (idx == -2) return (int32_t)sizeof(OTiny1);
            if (idx == -1) return (int32_t)__alignof(OTiny1);
            return (int32_t)offsetof(OTiny1, a);
        case 1:
            if (idx == -2) return (int32_t)sizeof(OTiny2);
            if (idx == -1) return (int32_t)__alignof(OTiny2);
            return idx == 0 ? (int32_t)offsetof(OTiny2, a) : (int32_t)offsetof(OTiny2, b);
        case 2:
            if (idx == -2) return (int32_t)sizeof(OTiny3);
            if (idx == -1) return (int32_t)__alignof(OTiny3);
            if (idx == 0) return (int32_t)offsetof(OTiny3, a);
            if (idx == 1) return (int32_t)offsetof(OTiny3, b);
            return (int32_t)offsetof(OTiny3, c);
        case 3:
            if (idx == -2) return (int32_t)sizeof(OSmall4);
            if (idx == -1) return (int32_t)__alignof(OSmall4);
            return (int32_t)offsetof(OSmall4, x);
        case 4:
            if (idx == -2) return (int32_t)sizeof(OUnaligned5);
            if (idx == -1) return (int32_t)__alignof(OUnaligned5);
            return idx;
        case 5:
            if (idx == -2) return (int32_t)sizeof(OSmall8);
            if (idx == -1) return (int32_t)__alignof(OSmall8);
            return idx == 0 ? (int32_t)offsetof(OSmall8, x) : (int32_t)offsetof(OSmall8, y);
        case 6:
            if (idx == -2) return (int32_t)sizeof(OOdd12);
            if (idx == -1) return (int32_t)__alignof(OOdd12);
            if (idx == 0) return (int32_t)offsetof(OOdd12, a);
            if (idx == 1) return (int32_t)offsetof(OOdd12, b);
            return (int32_t)offsetof(OOdd12, c);
        case 7:
            if (idx == -2) return (int32_t)sizeof(OPadded16);
            if (idx == -1) return (int32_t)__alignof(OPadded16);
            return idx == 0 ? (int32_t)offsetof(OPadded16, tag) : (int32_t)offsetof(OPadded16, val);
        case 8:
            if (idx == -2) return (int32_t)sizeof(OAllScalars);
            if (idx == -1) return (int32_t)__alignof(OAllScalars);
            switch (idx) {
                case 0: return (int32_t)offsetof(OAllScalars, a);
                case 1: return (int32_t)offsetof(OAllScalars, b);
                case 2: return (int32_t)offsetof(OAllScalars, c);
                case 3: return (int32_t)offsetof(OAllScalars, d);
                case 4: return (int32_t)offsetof(OAllScalars, e);
                case 5: return (int32_t)offsetof(OAllScalars, f);
                case 6: return (int32_t)offsetof(OAllScalars, g);
                case 7: return (int32_t)offsetof(OAllScalars, h);
                case 8: return (int32_t)offsetof(OAllScalars, i);
                default: return (int32_t)offsetof(OAllScalars, j);
            }
        case 9:
            if (idx == -2) return (int32_t)sizeof(ONestedWithArray);
            if (idx == -1) return (int32_t)__alignof(ONestedWithArray);
            switch (idx) {
                case 0: return (int32_t)offsetof(ONestedWithArray, head);
                case 1: return (int32_t)offsetof(ONestedWithArray, items);
                case 2: return (int32_t)offsetof(ONestedWithArray, mode);
                default: return (int32_t)offsetof(ONestedWithArray, tail);
            }
        default:
            return -999;
    }
}
"#;

fn sdef(name: &str, fields: Vec<(&str, CFieldType)>) -> CStructDef {
    CStructDef {
        name: name.to_string(),
        fields: fields
            .into_iter()
            .map(|(n, ty)| (n.to_string(), ty))
            .collect(),
    }
}

#[test]
fn v01_msvc_cl_layout_oracle_matches_cstruct_layout() {
    let root = scope("oracle");
    std::fs::write(root.join("p1306_oracle.h"), ORACLE_C_HEADER).unwrap();
    std::fs::write(root.join("p1306_oracle.c"), ORACLE_C_IMPL).unwrap();
    let provider = open_c_provider(&root, "p1306_oracle").expect("open_c_provider");
    let dll = build_c_dll_with(&provider, &root, &[], &sdk_include_dirs()).expect("build oracle dll");
    let lib = RawLibrary::load(&dll).expect("load oracle dll");
    let probe: unsafe extern "C" fn(i32, i32) -> i32 =
        unsafe { std::mem::transmute(lib.symbol("p1306_oracle_probe").unwrap()) };

    let tiny1 = sdef("OTiny1", vec![("a", CFieldType::U8)]);
    let tiny2 = sdef("OTiny2", vec![("a", CFieldType::I8), ("b", CFieldType::U8)]);
    let tiny3 = sdef(
        "OTiny3",
        vec![
            ("a", CFieldType::I8),
            ("b", CFieldType::U8),
            ("c", CFieldType::I8),
        ],
    );
    let small4 = sdef("OSmall4", vec![("x", CFieldType::I32)]);
    let unaligned5 = sdef(
        "OUnaligned5",
        vec![
            ("a", CFieldType::I8),
            ("b", CFieldType::U8),
            ("c", CFieldType::U8),
            ("d", CFieldType::U8),
            ("e", CFieldType::U8),
        ],
    );
    let small8 = sdef(
        "OSmall8",
        vec![("x", CFieldType::I32), ("y", CFieldType::I32)],
    );
    let odd12 = sdef(
        "OOdd12",
        vec![
            ("a", CFieldType::I32),
            ("b", CFieldType::I32),
            ("c", CFieldType::I32),
        ],
    );
    let padded16 = sdef(
        "OPadded16",
        vec![("tag", CFieldType::I8), ("val", CFieldType::I64)],
    );
    let all_scalars = sdef(
        "OAllScalars",
        vec![
            ("a", CFieldType::I8),
            ("b", CFieldType::I32),
            ("c", CFieldType::U8),
            ("d", CFieldType::I64),
            ("e", CFieldType::U32),
            ("f", CFieldType::F32),
            ("g", CFieldType::U64),
            ("h", CFieldType::Bool),
            ("i", CFieldType::F64),
            ("j", CFieldType::Char),
        ],
    );
    let nested_with_array = sdef(
        "ONestedWithArray",
        vec![
            ("head", CFieldType::Struct(small4.clone())),
            (
                "items",
                CFieldType::Array {
                    elem: Box::new(CFieldType::I32),
                    len: 4,
                },
            ),
            (
                "mode",
                CFieldType::CEnum {
                    name: "OracleMode".into(),
                    unsigned: false,
                },
            ),
            ("tail", CFieldType::I8),
        ],
    );

    let cases: Vec<(i32, &CStructDef, bool)> = vec![
        (0, &tiny1, true),
        (1, &tiny2, true),
        (2, &tiny3, false),
        (3, &small4, true),
        (4, &unaligned5, false),
        (5, &small8, true),
        (6, &odd12, false),
        (7, &padded16, false),
        (8, &all_scalars, false),
        (9, &nested_with_array, false),
    ];

    for (kind, def, expect_reg) in cases {
        let lay = def.layout().expect("layout");
        let cl_size = unsafe { probe(kind, -2) } as u32;
        let cl_align = unsafe { probe(kind, -1) } as u32;
        assert_eq!(lay.size, cl_size, "{}: size mismatch", def.name);
        assert_eq!(lay.align, cl_align, "{}: align mismatch", def.name);
        assert_eq!(
            win64_is_register_sized(lay.size),
            expect_reg,
            "{}: win64_is_register_sized mismatch (size={})",
            def.name,
            lay.size
        );
        for (i, &off) in lay.field_offsets.iter().enumerate() {
            let cl_off = unsafe { probe(kind, i as i32) } as u32;
            assert_eq!(off, cl_off, "{} field #{i}: offset mismatch", def.name);
        }
    }
    let _ = CEnumDef {
        name: "OracleMode".into(),
        unsigned: false,
        variants: vec![("OMODE_A".into(), 0), ("OMODE_B".into(), 2)],
    };
}

const C_HEADER: &str = r#"// auto-ffi-c provider p1306_c/1 target=x86_64-pc-windows-msvc
#include <stdint.h>
#include <stdbool.h>
typedef uint32_t char32_t;

// auto-ffi-c fn c1306_tiny1_echo form=pure ret=struct:Tiny1
// auto-ffi-c fn c1306_tiny3_add form=pure ret=struct:Tiny3
// auto-ffi-c fn c1306_small8_add form=pure ret=struct:Small8
// auto-ffi-c fn c1306_big_mix_transform form=pure ret=struct:BigMix uenums=UnsignedFlags
// auto-ffi-c fn c1306_signed_mode_step form=pure ret=enum:SignedMode
// auto-ffi-c fn c1306_flags_or form=pure ret=enum:UnsignedFlags uenums=UnsignedFlags
// auto-ffi-c fn c1306_small8_init_out form=pure ret=void out=dst
// auto-ffi-c fn c1306_big_mix_mut_fallible form=fallible ret=struct:BigMix errors=fail:-7 uenums=UnsignedFlags
// auto-ffi-c fn c1306_fallible_enum form=fallible ret=enum:SignedMode errors=bad:-3
// auto-ffi-c fn c1306_bad_bool form=pure ret=struct:BoundaryBox
// auto-ffi-c fn c1306_bad_char form=pure ret=struct:BoundaryBox
// auto-ffi-c fn c1306_sum_box form=pure ret=i32

typedef enum {
    MODE_NEG = -5,
    MODE_ZERO = 0,
    MODE_TWO = 2,
    MODE_FIVE = 5,
    MODE_SEVEN = 7
} SignedMode;

typedef enum {
    FLAG_NONE = 0,
    FLAG_A = 1,
    FLAG_HIGH = 0x80000000U
} UnsignedFlags;

typedef struct {
    uint8_t a;
} Tiny1;

typedef struct {
    int8_t a;
    uint8_t b;
    int8_t c;
} Tiny3;

typedef struct {
    int32_t x;
    int32_t y;
} Small8;

typedef struct {
    int8_t a;
    uint8_t b;
    int32_t c;
    uint32_t d;
    int64_t e;
    uint64_t f;
    float g;
    double h;
    bool i;
    char32_t j;
} AllTen;

typedef struct {
    Small8 origin;
    int32_t arr[3];
    SignedMode mode;
    UnsignedFlags flags;
    bool active;
    char32_t glyph;
} BigMix;

typedef struct {
    bool flag;
    char32_t ch;
    int32_t vals[3];
} BoundaryBox;

Tiny1 c1306_tiny1_echo(Tiny1 v);
Tiny3 c1306_tiny3_add(Tiny3 a, Tiny3 b);
Small8 c1306_small8_add(Small8 a, const Small8* b);
BigMix c1306_big_mix_transform(BigMix input, const AllTen* all, SignedMode m, UnsignedFlags f);
SignedMode c1306_signed_mode_step(SignedMode m, int32_t delta);
UnsignedFlags c1306_flags_or(UnsignedFlags a, UnsignedFlags b);
void c1306_small8_init_out(Small8* dst, int32_t x, int32_t y);
int32_t c1306_big_mix_mut_fallible(BigMix* bm, int32_t ok, BigMix* out);
int32_t c1306_fallible_enum(int32_t ok, SignedMode* out);
BoundaryBox c1306_bad_bool(void);
BoundaryBox c1306_bad_char(void);
int32_t c1306_sum_box(const BoundaryBox* b);
"#;

const C_IMPL: &str = r#"#include "p1306_c.h"

Tiny1 c1306_tiny1_echo(Tiny1 v) {
    Tiny1 r;
    r.a = (uint8_t)(v.a + 3u);
    return r;
}

Tiny3 c1306_tiny3_add(Tiny3 a, Tiny3 b) {
    Tiny3 r;
    r.a = (int8_t)(a.a + b.a);
    r.b = (uint8_t)(a.b + b.b);
    r.c = (int8_t)(a.c + b.c);
    return r;
}

Small8 c1306_small8_add(Small8 a, const Small8* b) {
    Small8 r;
    r.x = a.x + b->x;
    r.y = a.y + b->y;
    return r;
}

BigMix c1306_big_mix_transform(BigMix input, const AllTen* all, SignedMode m, UnsignedFlags f) {
    BigMix r = input;
    r.origin.x += (int32_t)all->a + (int32_t)all->b + all->c;
    r.origin.y += (int32_t)all->d + (int32_t)(all->e / 1000000000LL) + (int32_t)(all->f / 1000000000ULL);
    if (all->i && all->g > 1.0f && all->h > 2.0 && all->j == 0x1F680u) {
        r.arr[0] += 10;
        r.arr[1] += 20;
        r.arr[2] += 30;
    }
    r.mode = (SignedMode)((int32_t)r.mode + (int32_t)m);
    r.flags = (UnsignedFlags)((uint32_t)r.flags | (uint32_t)f);
    r.active = !input.active;
    r.glyph = (char32_t)(input.glyph + 1u);
    return r;
}

SignedMode c1306_signed_mode_step(SignedMode m, int32_t delta) {
    return (SignedMode)((int32_t)m + delta);
}

UnsignedFlags c1306_flags_or(UnsignedFlags a, UnsignedFlags b) {
    return (UnsignedFlags)((uint32_t)a | (uint32_t)b);
}

void c1306_small8_init_out(Small8* dst, int32_t x, int32_t y) {
    dst->x = x;
    dst->y = y;
}

int32_t c1306_big_mix_mut_fallible(BigMix* bm, int32_t ok, BigMix* out) {
    if (ok == 0) {
        // Deliberately dirty the shadow buffer before returning failure to test atomicity.
        bm->origin.x = -9999;
        return -7;
    }
    bm->origin.x += 5;
    bm->arr[1] += 100;
    *out = *bm;
    return 0;
}

int32_t c1306_fallible_enum(int32_t ok, SignedMode* out) {
    if (ok == 0) {
        return -3;
    }
    *out = MODE_SEVEN;
    return 0;
}

BoundaryBox c1306_bad_bool(void) {
    BoundaryBox b;
    uint8_t* raw = (uint8_t*)&b.flag;
    *raw = 2;
    b.ch = 65;
    b.vals[0] = 1;
    b.vals[1] = 2;
    b.vals[2] = 3;
    return b;
}

BoundaryBox c1306_bad_char(void) {
    BoundaryBox b;
    b.flag = true;
    b.ch = 0xD800u;
    b.vals[0] = 1;
    b.vals[1] = 2;
    b.vals[2] = 3;
    return b;
}

int32_t c1306_sum_box(const BoundaryBox* b) {
    return b->vals[0] + b->vals[1] + b->vals[2];
}
"#;

const C_SOURCE_OK: &str = r#"use.c p1306_c

type Tiny1 { a u8 }
type Tiny3 { a i8; b u8; c i8 }
type Small8 { x int; y int }
type AllTen { a i8; b u8; c int; d u32; e i64; f u64; g f32; h f64; i bool; j char }
type BigMix { origin Small8; arr List<int>; mode int; flags u32; active bool; glyph char }

fn main() int {
    let t1 = c1306_tiny1_echo(Tiny1(10.to(u8)))
    if t1.a != 13.to(u8) { return -1 }

    let t3 = c1306_tiny3_add(Tiny3((-5).to(i8), 200.to(u8), 10.to(i8)), Tiny3(2.to(i8), 20.to(u8), (-3).to(i8)))
    if t3.a != (-3).to(i8) || t3.b != 220.to(u8) || t3.c != 7.to(i8) { return -2 }

    let s8 = c1306_small8_add(Small8(11, 22), Small8(33, 44))
    if s8.x != 44 || s8.y != 66 { return -3 }

    var out_s8 = Small8(999, 888)
    c1306_small8_init_out(out_s8.mut, 7, 8)
    if out_s8.x != 7 || out_s8.y != 8 { return -4 }

    var xs = List<int>.new()
    xs.push(1)
    xs.push(2)
    xs.push(3)
    let bm0 = BigMix(Small8(1, 2), xs, 2, 1.to(u32), true, 'A')
    let rocket = char.from_codepoint(128640)
    let high_bit = 1073741824.to(u32) * 2.to(u32)
    let all = AllTen((-4).to(i8), 10.to(u8), 20, 30.to(u32), 2000000000.to(i64) * 2.to(i64), 1000000000.to(u64) * 3.to(u64), 1.5.to(f32), 2.5.to(f64), true, rocket)
    let bm1 = c1306_big_mix_transform(bm0, all, 5, high_bit)
    if bm1.origin.x != (1 - 4 + 10 + 20) { return -5 }
    if bm1.origin.y != (2 + 30 + 4 + 3) { return -6 }
    if bm1.arr.get(0) != 11 || bm1.arr.get(1) != 22 || bm1.arr.get(2) != 33 { return -7 }
    if bm1.mode != 7 || bm1.flags != (high_bit + 1.to(u32)) || bm1.active || bm1.glyph != 'B' { return -8 }

    if c1306_signed_mode_step(-5, 5) != 0 { return -9 }
    if c1306_flags_or(1.to(u32), high_bit) != (high_bit + 1.to(u32)) { return -10 }

    var xs2 = List<int>.new()
    xs2.push(4)
    xs2.push(5)
    xs2.push(6)
    var bm_mut = BigMix(Small8(10, 20), xs2, -5, 1.to(u32), false, 'Z')
    let bm_ret = c1306_big_mix_mut_fallible(bm_mut.mut, 1)
    if bm_mut.origin.x != 15 || bm_mut.arr.get(1) != 105 { return -11 }
    if bm_ret.origin.x != 15 || bm_ret.origin.y != 20 || bm_ret.arr.get(1) != 105 { return -12 }

    let em = c1306_fallible_enum(1)
    if em != 7 { return -13 }

    return 1306
}
"#;

#[test]
fn v02_av_c_repr_c_structs_enums_and_boundaries() {
    let root = scope("c1306");
    std::fs::write(root.join("p1306_c.h"), C_HEADER).unwrap();
    std::fs::write(root.join("p1306_c.c"), C_IMPL).unwrap();

    let provider = open_c_provider(&root, "p1306_c").expect("open_c_provider");
    let dll = build_c_dll_with(&provider, &root, &[], &sdk_include_dirs()).expect("build_c_dll_with");
    let library = RawLibrary::load(&dll).expect("RawLibrary::load");
    let authority = c_authority(&provider, 1);
    let admitted = provider
        .manifest
        .clone()
        .admit(&authority)
        .expect("manifest.admit");
    let mut table = ForeignStubTable::new(1);
    for decl in admitted.source_declarations_ref() {
        let sym = decl.function.symbol.as_str();
        let ptr = library.symbol(sym).expect("export");
        let res = decl.resource().expect("resource sig");
        assert!(is_dynamic_admissible(res), "dynamic admissible: {sym}");
        table
            .insert(ForeignStub {
                provider: decl.provider.clone(),
                symbol: sym.to_string(),
                content_version: decl.content_version.clone(),
                generation: 1,
                callable: ForeignCallable::Dynamic(DynamicCallable {
                    addr: ptr as usize,
                    sig_hash: resource_sig_hash(res),
                }),
                frame: false,
            })
            .expect("insert");
    }

    let ok = run_foreign_lang(C_SOURCE_OK, &admitted, &mut table);
    assert!(
        matches!(ok, ExecOutcome::Success { value: Value::I32(1306), .. }),
        "AV/C expected 1306, got {ok:?}"
    );

    // 6 is undeclared. Reject 6 -> 7 before calling C, and 5 -> 6 on return.
    for (mode, expected_calls) in [(6, 0), (5, 1)] {
        let source = format!(
            "use.c p1306_c\nfn main() int {{ return c1306_signed_mode_step({mode}, 1) }}\n"
        );
        let calls = table.callee_count();
        let rejected = table.rejected_count();
        let out = run_foreign_lang(&source, &admitted, &mut table);
        assert!(
            matches!(out, ExecOutcome::Infra(ref m)
                if m.contains("foreign.enum") && m.contains("SignedMode")),
            "expected foreign.enum for SignedMode step({mode}, 1), got {out:?}"
        );
        assert_eq!(table.callee_count(), calls + expected_calls, "mode {mode}");
        assert_eq!(table.rejected_count(), rejected + 1, "mode {mode}");
    }

    // Fallible struct Trap
    let fail_struct = r#"use.c p1306_c
type Small8 { x int; y int }
type BigMix { origin Small8; arr List<int>; mode int; flags u32; active bool; glyph char }
fn main() int {
    var xs = List<int>.new()
    xs.push(1)
    xs.push(2)
    xs.push(3)
    var bm = BigMix(Small8(10, 20), xs, 0, 0.to(u32), true, 'A')
    let r = c1306_big_mix_mut_fallible(bm.mut, 0)
    return r.origin.x
}
"#;
    assert!(matches!(run_foreign_lang(fail_struct, &admitted, &mut table), ExecOutcome::Trap { .. }));

    // Fallible enum Trap
    let fail_enum = r#"use.c p1306_c
fn main() int {
    return c1306_fallible_enum(0)
}
"#;
    assert!(matches!(run_foreign_lang(fail_enum, &admitted, &mut table), ExecOutcome::Trap { .. }));

    // Negative boundary 1: invalid bool (2) -> foreign.bool
    let bad_bool = r#"use.c p1306_c
type BoundaryBox { flag bool; ch char; vals List<int> }
fn main() int {
    let b = c1306_bad_bool()
    return if b.flag { 1 } else { 0 }
}
"#;
    let out_bool = run_foreign_lang(bad_bool, &admitted, &mut table);
    assert!(
        matches!(out_bool, ExecOutcome::Infra(ref m) if m.contains("foreign.bool")),
        "expected foreign.bool, got {out_bool:?}"
    );

    // Negative boundary 2: invalid char (0xD800) -> foreign.char
    let bad_char = r#"use.c p1306_c
type BoundaryBox { flag bool; ch char; vals List<int> }
fn main() int {
    let b = c1306_bad_char()
    return 1
}
"#;
    let out_char = run_foreign_lang(bad_char, &admitted, &mut table);
    assert!(
        matches!(out_char, ExecOutcome::Infra(ref m) if m.contains("foreign.char")),
        "expected foreign.char, got {out_char:?}"
    );

    // Negative boundary 3: array len mismatch (2 instead of 3) -> foreign.array-len
    let bad_arr = r#"use.c p1306_c
type BoundaryBox { flag bool; ch char; vals List<int> }
fn main() int {
    var xs = List<int>.new()
    xs.push(10)
    xs.push(20)
    let b = BoundaryBox(true, 'A', xs)
    return c1306_sum_box(b)
}
"#;
    let out_arr = run_foreign_lang(bad_arr, &admitted, &mut table);
    assert!(
        matches!(out_arr, ExecOutcome::Infra(ref m) if m.contains("foreign.array-len")),
        "expected foreign.array-len, got {out_arr:?}"
    );
}

const RS_PROVIDER: &str = r#"//! auto-ffi provider p1306_rs/1 target=x86_64-pc-windows-msvc profile=ace.foreign.source/1

#[repr(i32)]
#[derive(Clone, Copy)]
pub enum RsMode {
    Neg = -2,
    Zero = 0,
    Pos = 5,
}

#[repr(u32)]
#[derive(Clone, Copy)]
pub enum RsMask {
    Zero = 0,
    Low = 1,
    High = 0x8000_0000,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RsSmall {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RsTiny3 {
    pub a: i8,
    pub b: u8,
    pub c: i8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RsAll {
    pub origin: RsSmall,
    pub arr: [i32; 3],
    pub mode: RsMode,
    pub mask: RsMask,
    pub b: bool,
    pub c: char,
    pub s8: i8,
    pub u64v: u64,
    pub f: f64,
}

// auto-ffi fn rs1306_small_add symbol=p1306.small_add.v1 form=pure ret=struct:RsSmall
pub fn rs1306_small_add(a: RsSmall, b: &RsSmall) -> RsSmall {
    RsSmall { x: a.x + b.x, y: a.y + b.y }
}

// auto-ffi fn rs1306_tiny3_flip symbol=p1306.tiny3_flip.v1 form=pure ret=struct:RsTiny3
pub fn rs1306_tiny3_flip(t: RsTiny3) -> RsTiny3 {
    RsTiny3 { a: -t.a, b: t.b + 1, c: t.c * 2 }
}

// auto-ffi fn rs1306_all_step symbol=p1306.all_step.v1 form=pure ret=struct:RsAll
pub fn rs1306_all_step(a: &mut RsAll, k: &RsSmall, m: RsMode, mask: RsMask) -> RsAll {
    a.origin.x += k.x;
    a.origin.y += k.y;
    a.arr[0] += 10;
    a.arr[2] += 30;
    a.mode = m;
    a.mask = mask;
    a.b = !a.b;
    a.s8 += 1;
    a.u64v += 100;
    a.f += 1.5;
    *a
}

// auto-ffi fn rs1306_try_small symbol=p1306.try_small.v1 form=fallible ret=struct:RsSmall errors=bad:-1
pub fn rs1306_try_small(ok: i32) -> Result<RsSmall, i32> {
    if ok == 0 { Err(-1) } else { Ok(RsSmall { x: 42, y: 58 }) }
}

// auto-ffi fn rs1306_opt_all symbol=p1306.opt_all.v1 form=fallible ret=struct:RsAll errors=missing:-2
pub fn rs1306_opt_all(a: &RsAll, keep: bool) -> Option<RsAll> {
    if keep { Some(*a) } else { None }
}

// auto-ffi fn rs1306_enum_echo symbol=p1306.enum_echo.v1 form=pure ret=enum:RsMask
pub fn rs1306_enum_echo(m: RsMask) -> RsMask {
    m
}
"#;

#[test]
fn v03_av_rust_repr_c_structs_enums() {
    let root = scope("rs1306");
    let build = build_source(&root, RS_PROVIDER).expect("build Rust provider");
    let mut session = open_session_from_build(&build, 1).expect("open_session_from_build");

    let source_ok = r#"use.rs p1306_rs

type RsSmall { x int; y int }
type RsTiny3 { a i8; b u8; c i8 }
type RsAll { origin RsSmall; arr List<int>; mode int; mask u32; b bool; c char; s8 i8; u64v u64; f f64 }

fn main() int {
    let s = rs1306_small_add(RsSmall(3, 4), RsSmall(7, 8))
    if s.x != 10 || s.y != 12 { return -1 }

    let t = rs1306_tiny3_flip(RsTiny3((-5).to(i8), 10.to(u8), 6.to(i8)))
    if t.a != 5.to(i8) || t.b != 11.to(u8) || t.c != 12.to(i8) { return -2 }

    var arr = List<int>.new()
    arr.push(1)
    arr.push(2)
    arr.push(3)
    let high_bit = 1073741824.to(u32) * 2.to(u32)
    var all = RsAll(RsSmall(1, 2), arr, 0, 1.to(u32), true, 'R', (-10).to(i8), 900.to(u64), 2.5.to(f64))
    let r = rs1306_all_step(all.mut, RsSmall(20, 30), 5, high_bit)
    if all.origin.x != 21 || all.origin.y != 32 || r.arr.get(0) != 11 || r.arr.get(2) != 33 { return -3 }
    if r.mode != 5 || r.mask != high_bit || r.b || r.c != 'R' { return -4 }
    if r.s8 != (-9).to(i8) || r.u64v != 1000.to(u64) { return -5 }

    let opt_ok = rs1306_opt_all(all, true)
    if opt_ok.origin.x != 21 { return -6 }

    let res_ok = rs1306_try_small(1)
    if res_ok.x + res_ok.y != 100 { return -7 }

    if rs1306_enum_echo(high_bit) != high_bit { return -8 }

    return 1306
}
"#;
    let out = run_avrs(source_ok, &mut session);
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(1306), .. }),
        "AV/Rust expected 1306, got {out:?}"
    );

    let fail_opt = r#"use.rs p1306_rs
type RsSmall { x int; y int }
type RsAll { origin RsSmall; arr List<int>; mode int; mask u32; b bool; c char; s8 i8; u64v u64; f f64 }
fn main() int {
    var arr = List<int>.new()
    arr.push(1)
    arr.push(2)
    arr.push(3)
    let all = RsAll(RsSmall(1, 2), arr, 0, 1.to(u32), true, 'R', 0.to(i8), 0.to(u64), 1.0.to(f64))
    let r = rs1306_opt_all(all, false)
    return r.origin.x
}
"#;
    assert!(matches!(run_avrs(fail_opt, &mut session), ExecOutcome::Trap { .. }));

    let fail_res = r#"use.rs p1306_rs
type RsSmall { x int; y int }
fn main() int {
    let r = rs1306_try_small(0)
    return r.x
}
"#;
    assert!(matches!(run_avrs(fail_res, &mut session), ExecOutcome::Trap { .. }));
}

fn run_native_c_source(
    root: &Path,
    tag: &str,
    source: &str,
    provider_obj: &Path,
    admitted: &AdmittedForeign,
) -> Option<i32> {
    let caps = [SOURCE_CAP.to_string(), RESOURCE_CAP.to_string()];
    let mut query = ace_source_query::SourceQuerySession::new("p1306", "m1306");
    let (_prod, units) = ace_native::foreign_lower::compile_source_units(
        source,
        tag,
        &caps,
        admitted,
        &mut query,
    )
    .expect("compile_source_units");
    let mut objects = Vec::new();
    for unit in &units {
        objects.push(
            ace_native::emit::emit_foreign_unit_coff(unit, admitted)
                .expect("emit_foreign_unit_coff"),
        );
    }
    let wrapper = ace_native::emit::emit_wrapper_coff(&objects[0].symbol).expect("wrapper");
    let rt_prep =
        ace_native::collections_runtime::prepare(None).expect("collections_runtime::prepare");
    let rt_dir = root.join(format!("rt-{tag}"));
    std::fs::create_dir_all(&rt_dir).unwrap();
    std::fs::write(
        rt_dir.join("runtime.c"),
        "__declspec(dllimport) void __stdcall ExitProcess(unsigned int code);\nvoid ace_foreign_fail(int status) { (void)status; ExitProcess(70); }\n",
    )
    .unwrap();
    let rt_obj = rt_dir.join("runtime.obj");
    ace_abi::ctool::compile_c(&rt_dir.join("runtime.c"), &rt_dir, &rt_obj).unwrap();

    let mut inputs: Vec<ace_native::link_driver::ObjectInput> = objects
        .iter()
        .enumerate()
        .map(|(i, o)| ace_native::link_driver::ObjectInput {
            name: format!("caller-{i}"),
            bytes: o.bytes.clone(),
        })
        .collect();
    inputs.push(ace_native::link_driver::ObjectInput {
        name: "provider".into(),
        bytes: std::fs::read(provider_obj).unwrap(),
    });
    inputs.push(ace_native::link_driver::ObjectInput {
        name: "runtime".into(),
        bytes: std::fs::read(&rt_obj).unwrap(),
    });
    let run_dir = root.join(format!("run-{tag}"));
    std::fs::create_dir_all(&run_dir).unwrap();
    let run = ace_native::link_driver::link_and_run(
        &inputs,
        &wrapper,
        "ac_start",
        &run_dir,
        &[rt_prep.library],
        "plan1306 ac parity",
    )
    .expect("link_and_run");
    run.exit_code
}

#[test]
fn v04_ac_cranelift_native_pe_repr_c_parity() {
    let root = scope("native1306");
    std::fs::write(root.join("p1306_c.h"), C_HEADER).unwrap();
    std::fs::write(root.join("p1306_c.c"), C_IMPL).unwrap();
    let provider = open_c_provider(&root, "p1306_c").expect("open_c_provider");
    let authority = c_authority(&provider, 1);
    let admitted = provider
        .manifest
        .clone()
        .admit(&authority)
        .expect("manifest.admit");

    let code_ok = run_native_c_source(&root, "ok", C_SOURCE_OK, &provider.object, &admitted);
    assert_eq!(code_ok, Some(1306), "AC native PE expected exit 1306");

    let fail_src = r#"use.c p1306_c
type Small8 { x int; y int }
type BigMix { origin Small8; arr List<int>; mode int; flags u32; active bool; glyph char }
fn main() int {
    var xs = List<int>.new()
    xs.push(1)
    xs.push(2)
    xs.push(3)
    var bm = BigMix(Small8(10, 20), xs, 0, 0.to(u32), true, 'A')
    let r = c1306_big_mix_mut_fallible(bm.mut, 0)
    return r.origin.x
}
"#;
    let code_fail = run_native_c_source(&root, "fail", fail_src, &provider.object, &admitted);
    assert_eq!(code_fail, Some(70), "AC fallible trap expected exit 70");
}
