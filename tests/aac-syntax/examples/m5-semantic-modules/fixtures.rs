//! PLAN-1464 independent samples and hand-written expectations for `aac` and
//! `auto-plain` across Layer F (`semantic_frontend`) and Layer T
//! (`semantic_tree`).

/// Expected AST row slice (independent hand-written oracle, never copied from
/// runtime output): `(parent_kind, field_role, kind, exact_source_slice)`.
#[derive(Debug, Clone, Copy)]
pub struct ExpectedSlice {
    pub parent_kind: Option<&'static str>,
    pub field_role: &'static str,
    pub kind: &'static str,
    pub slice: &'static str,
}

/// Expected domain role row: `(kind_name, role_name, exact_source_slice)`.
#[derive(Debug, Clone, Copy)]
pub struct ExpectedRole {
    pub kind: &'static str,
    pub role: &'static str,
    pub slice: &'static str,
}

/// Complete hand-written specification for one configuration (`aac` or
/// `auto-plain`).
#[derive(Debug, Clone, Copy)]
pub struct ConfigSpec {
    pub config: &'static str,
    pub grammar_name: &'static str,
    pub domain_map_hash: &'static str,
    pub n_tokens: usize,
    pub n_rules: usize,
    pub n_fields: usize,
    pub n_domain_roles: usize,
    pub overlay_count: usize,
    pub probe_role_rule: &'static str,
    pub probe_role_name: &'static str,
    pub role_defs: &'static [(usize, &'static str)],
    // Layer F samples
    pub sample_empty_roles: &'static str,
    pub sample_with_roles: &'static str,
    pub sample_illegal: &'static str,
    // Layer F hand-written expectations
    pub empty_roles_expected_slices: &'static [ExpectedSlice],
    pub with_roles_expected_slices: &'static [ExpectedSlice],
    pub with_roles_expected_roles: &'static [ExpectedRole],
    pub illegal_first_diag_span: (usize, usize),
    pub illegal_first_diag_substr: &'static str,
    // Layer T samples (single + two files with multibyte UTF-8 + modified 2nd + bad)
    pub tree_single: &'static str,
    pub tree_file_a: &'static str,
    pub tree_file_b: &'static str,
    pub tree_file_b2: &'static str,
    pub tree_bad: &'static str,
}

pub const AAC_SPEC: ConfigSpec = ConfigSpec {
    config: "aac",
    grammar_name: "auto-source/aac",
    domain_map_hash: "e66c6a1ea648ccd272eed7c04dce20b1b1197cba9a3556d7d2c0972b64007766",
    n_tokens: 125,
    n_rules: 485,
    n_fields: 182,
    n_domain_roles: 11,
    overlay_count: 0,
    probe_role_rule: "age-node-item",
    probe_role_name: "age-node",
    role_defs: &[
        (0, "age-field"),
        (1, "age-let"),
        (2, "age-node"),
        (3, "age-node-body"),
        (4, "age-node-head"),
        (5, "age-node-member"),
        (6, "age-text"),
        (7, "age-use-module"),
        (8, "age-use-sym"),
        (9, "age-view-item"),
        (10, "age-view-member"),
    ],
    sample_empty_roles: "pub spec fn x() int\nfn main() int { return 1 }\n",
    sample_with_roles: "node Box {\n    view {\n        text \"hi\" {}\n    }\n}\n",
    sample_illegal: "fn main() int { return 1 + 2",
    empty_roles_expected_slices: &[
        ExpectedSlice {
            parent_kind: Some("program"),
            field_role: "_",
            kind: "item",
            slice: "pub spec fn x() int",
        },
        ExpectedSlice {
            parent_kind: Some("fn-require-p"),
            field_role: "name",
            kind: "ident",
            slice: "x",
        },
        ExpectedSlice {
            parent_kind: Some("program"),
            field_role: "_",
            kind: "item",
            slice: "fn main() int { return 1 }",
        },
        ExpectedSlice {
            parent_kind: Some("fn-tail"),
            field_role: "name",
            kind: "ident",
            slice: "main",
        },
        ExpectedSlice {
            parent_kind: Some("int-literal"),
            field_role: "value",
            kind: "int-lit",
            slice: "1",
        },
    ],
    with_roles_expected_slices: &[
        ExpectedSlice {
            parent_kind: None,
            field_role: "_",
            kind: "program",
            slice: "node Box {\n    view {\n        text \"hi\" {}\n    }\n}",
        },
        ExpectedSlice {
            parent_kind: Some("age-node-c-item"),
            field_role: "name",
            kind: "ident",
            slice: "Box",
        },
        ExpectedSlice {
            parent_kind: Some("age-node-head"),
            field_role: "kw",
            kind: "ident",
            slice: "node",
        },
        ExpectedSlice {
            parent_kind: Some("age-view-member"),
            field_role: "view",
            kind: "r-view",
            slice: "view",
        },
        ExpectedSlice {
            parent_kind: Some("age-view-member"),
            field_role: "_",
            kind: "age-view-item",
            slice: "text \"hi\" {}",
        },
    ],
    with_roles_expected_roles: &[
        ExpectedRole {
            kind: "age-node-c-item",
            role: "age-node",
            slice: "node Box {\n    view {\n        text \"hi\" {}\n    }\n}",
        },
        ExpectedRole {
            kind: "age-node-head",
            role: "age-node-head",
            slice: "node",
        },
        ExpectedRole {
            kind: "age-node-c-body",
            role: "age-node-body",
            slice: "view {\n        text \"hi\" {}\n    }",
        },
        ExpectedRole {
            kind: "age-node-member",
            role: "age-node-member",
            slice: "view {\n        text \"hi\" {}\n    }",
        },
        ExpectedRole {
            kind: "age-view-member",
            role: "age-view-member",
            slice: "view {\n        text \"hi\" {}\n    }",
        },
        ExpectedRole {
            kind: "age-view-item",
            role: "age-view-item",
            slice: "text \"hi\" {}",
        },
    ],
    illegal_first_diag_span: (0, 28),
    illegal_first_diag_substr: "recovered at malformed",
    tree_single: "fn solo() Str { return \"汉字_α\" }",
    tree_file_a: "fn alpha() Str { return \"中文_α\" }",
    tree_file_b: "fn beta() Str { return \"π_β\" }",
    tree_file_b2: "fn gamma() int { return 7 + 8 }",
    tree_bad: "fn broken() int { return 1 +",
};

pub const AUTO_PLAIN_SPEC: ConfigSpec = ConfigSpec {
    config: "auto-plain",
    grammar_name: "auto-source/auto",
    domain_map_hash: "bcaa81046d5553438e94b0733b56d4c2f220d8ec7d12034e7766ccae74f7f1c3",
    n_tokens: 119,
    n_rules: 263,
    n_fields: 134,
    n_domain_roles: 3,
    overlay_count: 0,
    probe_role_rule: "age-node-item",
    probe_role_name: "age-node",
    role_defs: &[(0, "age-node"), (1, "age-node-head"), (2, "age-text")],
    sample_empty_roles: "#[inline]\nfn main() int { return 42 }\n",
    sample_with_roles: "node Box {\n    view {\n        text \"hi\" {}\n    }\n}\n",
    sample_illegal: "fn main() int { return 1 + 2",
    empty_roles_expected_slices: &[
        ExpectedSlice {
            parent_kind: None,
            field_role: "_",
            kind: "program",
            slice: "#[inline]\nfn main() int { return 42 }",
        },
        ExpectedSlice {
            parent_kind: Some("fn-tail"),
            field_role: "name",
            kind: "ident",
            slice: "main",
        },
        ExpectedSlice {
            parent_kind: Some("int-literal"),
            field_role: "value",
            kind: "int-lit",
            slice: "42",
        },
    ],
    with_roles_expected_slices: &[
        ExpectedSlice {
            parent_kind: None,
            field_role: "_",
            kind: "program",
            slice: "node Box {\n    view {\n        text \"hi\" {}\n    }\n}",
        },
        ExpectedSlice {
            parent_kind: Some("age-node-item"),
            field_role: "name",
            kind: "ident",
            slice: "Box",
        },
        ExpectedSlice {
            parent_kind: Some("age-node-head"),
            field_role: "kw",
            kind: "ident",
            slice: "node",
        },
        ExpectedSlice {
            parent_kind: Some("age-text-item"),
            field_role: "component",
            kind: "ident",
            slice: "text",
        },
    ],
    with_roles_expected_roles: &[
        ExpectedRole {
            kind: "age-node-item",
            role: "age-node",
            slice: "node Box {\n    view {\n        text \"hi\" {}\n    }\n}",
        },
        ExpectedRole {
            kind: "age-node-head",
            role: "age-node-head",
            slice: "node",
        },
        ExpectedRole {
            kind: "age-text-item",
            role: "age-text",
            slice: "text \"hi\" {}",
        },
    ],
    illegal_first_diag_span: (0, 28),
    illegal_first_diag_substr: "recovered at malformed",
    tree_single: "fn solo() Str { return \"汉字_α\" }",
    tree_file_a: "fn alpha() Str { return \"中文_α\" }",
    tree_file_b: "fn beta() Str { return \"π_β\" }",
    tree_file_b2: "fn gamma() int { return 7 + 8 }",
    tree_bad: "fn broken() int { return 1 +",
};

pub fn config_spec(config: &str) -> Result<&'static ConfigSpec, String> {
    match config {
        "aac" => Ok(&AAC_SPEC),
        "auto-plain" => Ok(&AUTO_PLAIN_SPEC),
        other => Err(format!(
            "unsupported config `{other}` (expected `aac` or `auto-plain`)"
        )),
    }
}

pub fn auto_str_lit(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub const FRONTEND_DRIVER_TEMPLATE: &str = include_str!("frontend_driver.at");
pub const TREE_DRIVER_TEMPLATE: &str = include_str!("tree_driver.at");

fn replace_slot(src: &str, marker: &str, value: &str) -> Result<String, String> {
    let idx = src
        .find(marker)
        .ok_or_else(|| format!("driver template missing marker {marker}"))?;
    let after_marker = &src[idx + marker.len()..];
    let line_end = after_marker.find('\n').unwrap_or(after_marker.len());
    let mut out = String::with_capacity(src.len() + value.len());
    out.push_str(&src[..idx]);
    out.push_str(&auto_str_lit(value));
    out.push_str(&after_marker[line_end..]);
    Ok(out)
}

pub fn render_frontend_driver(spec: &ConfigSpec) -> Result<String, String> {
    let s = replace_slot(
        FRONTEND_DRIVER_TEMPLATE,
        "/*__SAMPLE_EMPTY_ROLES__*/",
        spec.sample_empty_roles,
    )?;
    let s = replace_slot(&s, "/*__SAMPLE_WITH_ROLES__*/", spec.sample_with_roles)?;
    let s = replace_slot(&s, "/*__SAMPLE_ILLEGAL__*/", spec.sample_illegal)?;
    replace_slot(&s, "/*__PROBE_ROLE_RULE__*/", spec.probe_role_rule)
}

pub fn render_tree_driver(spec: &ConfigSpec) -> Result<String, String> {
    let s = replace_slot(
        TREE_DRIVER_TEMPLATE,
        "/*__TREE_SINGLE__*/",
        spec.tree_single,
    )?;
    let s = replace_slot(&s, "/*__TREE_FILE_A__*/", spec.tree_file_a)?;
    let s = replace_slot(&s, "/*__TREE_FILE_B__*/", spec.tree_file_b)?;
    let s = replace_slot(&s, "/*__TREE_FILE_B2__*/", spec.tree_file_b2)?;
    replace_slot(&s, "/*__TREE_BAD__*/", spec.tree_bad)
}
