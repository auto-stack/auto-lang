// Shared by Gen1 and the AA2R cold-recovery producer. Both must emit
// the exact HOST wire declarations validated by the AV and native bridge.
use super::platform_wire as wire;

/// Compile the frozen platform source signatures into ordinary AAC source.
/// The shape word stores arity above the eight borrowed-text parameter bits.
/// Emit a name-keyed lookup as `table` (a dispatcher over two halves) plus
/// `table_first` / `table_rest`. Each half returns -1 when its rows do not
/// match, as the single function did; the dispatcher keeps the table's
/// result. The halves have their own control-flow graphs, so the bridge
/// verifier's ownership analysis bounds each one on its own.
fn split_name_table(table: &str, key: &str, rows: &str) -> String {
    use std::fmt::Write as _;
    let lines: Vec<&str> = rows.lines().collect();
    let mut out = format!("pub fn {table}({key} Str) int {{\n");
    if lines.len() < 8 {
        out.push_str(rows);
        out.push_str("    return -1\n}\n");
        return out;
    }
    let (first, rest) = lines.split_at(lines.len() / 2);
    writeln!(out, "    let early = {table}_first({key}.clone())").expect("write to string");
    writeln!(out, "    if (early >= 0) {{ return early }}").expect("write to string");
    writeln!(out, "    return {table}_rest({key})").expect("write to string");
    out.push_str("}\n");
    for (suffix, half) in [("_first", first), ("_rest", rest)] {
        writeln!(out, "pub fn {table}{suffix}({key} Str) int {{").expect("write to string");
        for line in half {
            out.push_str(line);
            out.push('\n');
        }
        out.push_str("    return -1\n}\n");
    }
    out
}

pub fn platform_signatures_source() -> String {
    use ace_core::source::{platform_io::PLATFORM_SOURCE_OPS, resolve::VT};
    use std::fmt::Write as _;

    // PLAN-1143 T-02B: the two name-keyed tables are emitted as a dispatcher
    // over halves (see `split_name_table`): one function holding every row
    // exceeded the bridge verifier's per-function ownership budget.
    let mut identity = String::new();
    let mut shapes = String::from("pub fn platform_args_word(index int) int {\n");
    let mut symbols = String::from("pub fn platform_symbol(index int) Str {\n");
    let mut categories = String::from("pub fn platform_category(index int) Str {\n");
    let mut capabilities = String::from("pub fn platform_capability(index int) Str {\n");
    let mut limits = String::from("pub fn platform_call_limit(index int) int {\n");
    let mut cap_ids = String::from("pub fn platform_capability_id(index int) int {\n");
    let mut symbol_ids = String::new();
    let mut known_capabilities = std::collections::BTreeMap::new();
    assert!(
        PLATFORM_SOURCE_OPS.len() < 700,
        "platform reference namespace"
    );
    for (index, operation) in PLATFORM_SOURCE_OPS.iter().enumerate() {
        assert_eq!(operation.result, VT::I32);
        assert!(operation.params.len() <= 8);
        let mut mask = 0;
        for (position, lane) in operation.params.iter().enumerate() {
            match lane {
                VT::I32 => {}
                VT::Str => mask |= 1 << position,
                lane => panic!(
                    "{} has unsupported AAC parameter {lane:?}",
                    operation.callee
                ),
            }
        }
        let word = operation.params.len() * 256 + mask;
        writeln!(
            identity,
            "    if (name == {:?}) {{ return {index} }}",
            operation.callee
        )
        .expect("write to string");
        writeln!(shapes, "    if (index == {index}) {{ return {word} }}").expect("write to string");
        let spec = wire::lookup_symbol(operation.symbol)
            .expect("source platform operation has a wire declaration");
        assert_eq!(spec.capability, operation.capability);
        let next_capability = known_capabilities.len();
        let cap_id = known_capabilities
            .entry(spec.capability)
            .or_insert(next_capability);
        writeln!(cap_ids, "    if (index == {index}) {{ return {cap_id} }}")
            .expect("write to string");
        writeln!(
            symbol_ids,
            "    if (symbol == {:?}) {{ return {index} }}",
            spec.symbol
        )
        .expect("write to string");
        writeln!(
            symbols,
            "    if (index == {index}) {{ return {:?} }}",
            spec.symbol
        )
        .expect("write to string");
        writeln!(
            categories,
            "    if (index == {index}) {{ return {:?} }}",
            spec.category
        )
        .expect("write to string");
        writeln!(
            capabilities,
            "    if (index == {index}) {{ return {:?} }}",
            spec.capability
        )
        .expect("write to string");
        writeln!(
            limits,
            "    if (index == {index}) {{ return {} }}",
            spec.max_call_bytes
        )
        .expect("write to string");
    }
    let identity = split_name_table("platform_name_index", "name", &identity);
    shapes.push_str("    return -1\n}\n");
    cap_ids.push_str("    return -1\n}\n");
    let symbol_ids = split_name_table("platform_symbol_index", "symbol", &symbol_ids);
    for strings in [&mut symbols, &mut categories, &mut capabilities] {
        strings.push_str("    return \"\"\n}\n");
    }
    limits.push_str("    return -1\n}\n");
    writeln!(
        limits,
        "pub fn platform_import_limit() int {{ return {} }}",
        wire::MAX_PLATFORM_IMPORTS
    )
    .expect("write to string");
    identity + &shapes + &symbols + &categories + &capabilities + &limits + &cap_ids + &symbol_ids
}
