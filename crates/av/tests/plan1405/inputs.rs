pub const HEADER: &str = include_str!("callbacks.h");
pub const RUST: &str = include_str!("callbacks.rs");
pub const INPUTS: [(&str, &str); 5] = [
    ("callbacks.h", HEADER),
    ("callbacks.c", include_str!("callbacks.c")),
    ("callbacks.rs", RUST),
    ("from_c.c", include_str!("from_c.c")),
    ("from_rust.rs", include_str!("from_rust.rs")),
];

pub fn identity() -> String {
    let mut hash = blake3::Hasher::new();
    hash.update(include_bytes!("../../examples/prepare_1405.rs"));
    for (name, src) in INPUTS {
        hash.update(name.as_bytes());
        hash.update(src.as_bytes());
    }
    hash.finalize().to_hex().to_string()
}
