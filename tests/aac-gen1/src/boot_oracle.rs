//! Independent boot reduction used to admit the generation's native product.

use sha2::Digest;

/// SHA-256 hex (FIPS 180-4) — the `digest.sha256_hex` contract.
fn sha256_hex_reference(bytes: &[u8]) -> String {
    let mut h = sha2::Sha256::new();
    h.update(bytes);
    hex(&h.finalize())
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// Mirror of `digest.identity_hex2` / `store.axis2`: blake3 over
/// "blake3-1.5\0<family>\0" + two length-prefixed UTF-8 parts.
fn axis2(domain: &str, a: &str, b: &str) -> String {
    let mut pre = Vec::new();
    pre.extend_from_slice(b"blake3-1.5");
    pre.push(0);
    pre.extend_from_slice(domain.as_bytes());
    pre.push(0);
    for part in [a.as_bytes(), b.as_bytes()] {
        pre.extend_from_slice(&(part.len() as u64).to_le_bytes());
        pre.extend_from_slice(part);
    }
    hex(blake3::hash(&pre).as_bytes())
}

/// Mirror of `host_client.fnv32_bytes`: FNV-1a in the wrap32 discipline.
fn fnv32_bytes(s: &str) -> i64 {
    let mut h: i64 = 2166136261;
    for b in s.as_bytes() {
        h = ((h ^ (*b as i64)) * 16777619) % 4294967296;
    }
    h
}

struct Fold {
    c: i64,
}

impl Fold {
    fn new() -> Self {
        Fold { c: 0 }
    }
    fn mix_str(&mut self, s: &str) {
        self.c = (self.c * 31 + fnv32_bytes(s)) % 4294967296;
    }
    fn mix_int(&mut self, v: i64) {
        self.mix_str(&format!("{v}"));
    }
    fn exit(self) -> i32 {
        (self.c % 2147483648) as i32
    }
}

/// The independently derived boot reduction over the frozen contract.
pub fn expected_boot_reduction() -> i32 {
    let mut f = Fold::new();
    // support digests / codecs / identity
    let sha_abc = sha256_hex_reference(b"abc");
    f.mix_str(&sha_abc);
    f.mix_str("ok truncated-header bad-magic unsupported-framing unknown-kind too-large truncated-payload trailing-bytes checksum-mismatch count-overflow unsupported-version unknown-schema duplicate-key non-canonical-order non-ascii-bytes empty-field");
    f.mix_str(&sha_abc);
    f.mix_str("aac.atom-data/v1");
    // generated 5-module syntax front end + profile identity (PLAN-1508: zero handwritten syntax)
    let aac_locked = ace_aac_syntax_conformance::m4_profiles::M4_LOCKED_PROFILES
        .iter()
        .find(|p| p.config == "aac")
        .expect("locked aac profile");
    f.mix_str("generated-auto-av"); // semantic_frontend.frontend_id()
    f.mix_str(aac_locked.grammar_id); // profile_identity.grammar_id()
    f.mix_int(4); // aace_frontend_rt.str_to_bytes("gen1").len()
    f.mix_int(aac_locked.n_tokens as i64); // aace_gen_kinds.n_tokens()
    f.mix_int(aac_locked.n_rules as i64); // aace_gen_kinds.n_rules()
    f.mix_int(aac_locked.n_fields as i64); // aace_gen_kinds.n_fields()
    f.mix_int(1); // aace_frontend_rt.flag_missing()
    f.mix_int(16384); // syntax_snapshot.page_size()
    f.mix_int(4); // aace_gen_lexer.lex_st_new(0).len()
    f.mix_int(5); // aace_gen_parser.first_word_width()
    f.mix_int(1); // aace_frontend_rt.fstr_default()
    // source projection
    f.mix_int(10); // aace_gen_ast.ast_stride()
    f.mix_int(0); // byte_offset_utf8(empty, 0, 0, 0)
    // semantics
    f.mix_int(0); // row_count(empty)
    f.mix_int(1); // function_decl
    f.mix_int(1); // integer_type
    f.mix_int(-20); // type_unknown
    f.mix_int(1); // pending_templates
    f.mix_int(-18); // initializer_cycle
    f.mix_int(-48); // type_pattern_error
    f.mix_int(-52); // choice_argument_error
    f.mix_int(-50); // type_recursive_layout_error
    f.mix_int(-37); // foreign_authority_error
    f.mix_int(0); // foreign_field_kind(empty page)
    f.mix_int(-70); // instance_unsupported
    // checked HIR through the synthesized frozen schema module (the harness
    // embeds the schema via Rust `{:?}` framing, which the Auto lexer
    // unescapes back to the exact schema bytes)
    f.mix_str(include_str!("../../../crates/core/schema/core-i32.atom"));
    f.mix_int(-30); // hir_unsupported
    f.mix_int(1); // constant_op
    f.mix_int(1); // getter_mode
    // typed MIR base
    f.mix_int(4); // function_stride
    f.mix_int(-62); // invalid_mir_type
    // driver / store / query / package identity axes
    let st = axis2("ac1052/axis2/v1", "s", "t");
    let sg = axis2("ac1052/axis2/v1", "l", "g");
    let pb = axis2("ac1052/axis2/v1", "p", "b");
    f.mix_str(&axis2(
        "ac1052/build/v1",
        &axis2("ac1052/pair/v1", &st, &sg),
        &pb,
    ));
    let qk = axis2("ac1052/q-kind/v1", "k", "l");
    let qa = axis2("ac1052/axes/v1", "a", "b");
    f.mix_str(&(axis2("ac1052/query/v1", &qk, &qa) + "c"));
    let sp = axis2("ac1052/pass/v1", "s", "p");
    let iv = axis2("ac1052/inputs/v1", "v", "g");
    f.mix_str(&axis2("ac1052/stage/v1", &sp, &iv));
    let lk = axis2("ac1052/lock/v1", "d", "p");
    let pt = axis2("ac1052/provider-target/v1", "r", "t");
    f.mix_str(&(axis2("ac1052/lock-closure/v1", &lk, &pt) + "c"));
    // host client surface
    f.mix_str(""); // join_bytes(empty)
    f.mix_int(200); // argv_shape(empty): n < 6
    f.mix_int(2); // nul_count([0, 0, 1])
    f.mix_str("__aac_ct_entry"); // ct_entry_name
    f.exit()
}
