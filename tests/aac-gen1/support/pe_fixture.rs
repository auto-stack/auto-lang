//! Minimal AMD64 executable headers for host-admission tests. Never executed.
pub fn synthetic_pe(extra: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0u8; 1024];
    bytes[..2].copy_from_slice(b"MZ");
    bytes[0x3c] = 0x40;
    bytes[0x40..0x44].copy_from_slice(b"PE\0\0");
    bytes[0x44..0x46].copy_from_slice(&0x8664u16.to_le_bytes());
    bytes[0x46] = 1;
    bytes[0x54] = 240;
    bytes[0x56] = 0x22;
    bytes[0x58..0x5a].copy_from_slice(&0x20bu16.to_le_bytes());
    bytes[0x68..0x6c].copy_from_slice(&4096u32.to_le_bytes());
    let s = 0x58 + 240;
    bytes[s..s + 5].copy_from_slice(b".text");
    for (field, value) in [
        (8, 512u32),
        (12, 4096),
        (16, 512),
        (20, 512),
        (36, 0x60000020),
    ] {
        bytes[s + field..s + field + 4].copy_from_slice(&value.to_le_bytes());
    }
    bytes[512..512 + extra.len()].copy_from_slice(extra);
    bytes
}
