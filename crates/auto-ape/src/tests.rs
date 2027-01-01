use crate::store::pack;
use crate::{Category, Command, PackageStore, Rules, Token, MAX_RULES, MAX_TOKENS};
use std::fs;
use std::path::{Path, PathBuf};

/// 测试用解释器名：Windows 的 python.org 安装只有 `python`，多数 Linux
/// 发行版 PATH 上只有 `python3`。
const PY: &str = if cfg!(windows) { "python" } else { "python3" };

fn distribution(root: &Path, version: &str, rules: &[u8]) -> PathBuf {
    let source = root.join("plugin.at");
    let payload = root.join("syntax.json");
    fs::write(
        &source,
        format!(
            r#"{{
                schema: "ape.plugin/v1"
                id: "autoedit.toml"
                version: "{version}"
                point: "editor.syntax/v1"
                language: "toml"
                suffix: ".toml"
                payload: "resource"
            }}"#,
        ),
    )
    .unwrap();
    fs::write(&payload, rules).unwrap();
    let out = root.join(version);
    pack(&source, &payload, &out).unwrap();
    out
}

#[test]
fn rejects_bad_update_without_publishing() {
    let temp = tempfile::tempdir().unwrap();
    let store = PackageStore::new(temp.path().join("catalog"));
    let first = distribution(
        temp.path(),
        "1",
        br#"[{"word":"true","category":"constant"}]"#,
    );
    let second = distribution(
        temp.path(),
        "2",
        br#"[{"word":"true","category":"keyword"}]"#,
    );
    let good = store.apply(0, Command::Install(&first)).unwrap();
    let (package, _) = good.select(".toml").unwrap().unwrap();
    let bytes = store.read_payload(package).unwrap();

    let mut manifest = fs::read_to_string(second.join("plugin.atom")).unwrap();
    let escaped = manifest.replacen('{', "{ resource: \"../escape\",", 1);
    fs::write(second.join("plugin.atom"), escaped).unwrap();
    assert!(matches!(
        store.apply(1, Command::Update(&second)),
        Err(crate::Error::Manifest(_))
    ));
    manifest = manifest.replace("editor.syntax/v1", "editor.syntax/v9");
    fs::write(second.join("plugin.atom"), &manifest).unwrap();
    assert!(matches!(
        store.apply(1, Command::Update(&second)),
        Err(crate::Error::Compatibility(_))
    ));

    let manifest = manifest.replace("editor.syntax/v9", "editor.syntax/v1");
    fs::write(second.join("plugin.atom"), &manifest).unwrap();
    fs::write(second.join("syntax.json"), b"bad payload").unwrap();
    assert!(matches!(
        store.apply(1, Command::Update(&second)),
        Err(crate::Error::Integrity)
    ));
    let active = store.catalog().unwrap();
    let (selected, generation) = active.select(".TOML").unwrap().unwrap();
    assert_eq!(generation, 1);
    assert_eq!(selected.version(), "1");
    assert_eq!(store.read_payload(selected).unwrap(), bytes);
}

#[test]
fn rollback_creates_new_generation_and_stale_update_cannot_reinstall() {
    let temp = tempfile::tempdir().unwrap();
    let store = PackageStore::new(temp.path().join("catalog"));
    let first = distribution(
        temp.path(),
        "1",
        br#"[{"word":"true","category":"constant"}]"#,
    );
    let second = distribution(
        temp.path(),
        "2",
        br#"[{"word":"true","category":"keyword"}]"#,
    );
    store.apply(0, Command::Install(&first)).unwrap();
    store.apply(1, Command::Update(&second)).unwrap();
    store.apply(2, Command::Rollback("autoedit.toml")).unwrap();
    let restored = store.catalog().unwrap();
    let (package, generation) = restored.select(".toml").unwrap().unwrap();
    assert_eq!((package.version(), generation), ("1", 3));
    assert_eq!(
        Rules::parse(&store.read_payload(package).unwrap())
            .unwrap()
            .highlight("é = true")
            .unwrap(),
        vec![Token {
            start: 5,
            end: 9,
            category: Category::Constant
        }]
    );
    store.apply(3, Command::Uninstall("autoedit.toml")).unwrap();
    assert!(matches!(
        store.apply(3, Command::Update(&second)),
        Err(crate::Error::Conflict(_))
    ));
    assert_eq!(
        store
            .apply(4, Command::Uninstall("autoedit.toml"))
            .unwrap()
            .revision(),
        4
    );
    assert!(store.catalog().unwrap().select(".toml").unwrap().is_none());
    assert!(matches!(
        store.read_payload(package),
        Err(crate::Error::Io(_))
    ));
}

#[test]
fn literal_rules_and_tokens_have_hard_boundaries() {
    let rules = |count: usize| {
        serde_json::to_vec(
            &(0..count)
                .map(|i| {
                    serde_json::json!({
                        "word": format!("word{i}"), "category": "keyword"
                    })
                })
                .collect::<Vec<_>>(),
        )
        .unwrap()
    };
    let full = Rules::parse(&rules(MAX_RULES)).unwrap();
    let mut byte_edge = rules(1);
    byte_edge.resize(Rules::MAX_BYTES, b' ');
    assert!(Rules::parse(&byte_edge).is_ok());
    byte_edge.push(b' ');
    assert!(matches!(
        Rules::parse(&byte_edge),
        Err(crate::Error::Budget("rule bytes"))
    ));
    assert!(matches!(
        Rules::parse(&rules(MAX_RULES + 1)),
        Err(crate::Error::Budget("rules"))
    ));
    assert_eq!(
        full.highlight(&"word0 ".repeat(MAX_TOKENS)).unwrap().len(),
        MAX_TOKENS
    );
    assert!(matches!(
        full.highlight(&"word0 ".repeat(MAX_TOKENS + 1)),
        Err(crate::Error::Budget("tokens"))
    ));
    assert!(crate::validate_tokens(
        "é",
        &[Token {
            start: 1,
            end: 2,
            category: Category::Keyword
        }]
    )
    .is_err());
}

#[test]
fn discovery_uses_only_committed_metadata() {
    let temp = tempfile::tempdir().unwrap();
    let installed = temp.path().join("catalog");
    let store = PackageStore::new(&installed);
    let first = distribution(
        temp.path(),
        "1",
        br#"[{"word":"true","category":"constant"}]"#,
    );
    let second = distribution(
        temp.path(),
        "2",
        br#"[{"word":"true","category":"keyword"}]"#,
    );
    store.apply(0, Command::Install(&first)).unwrap();
    let before = fs::read(installed.join("catalog.json")).unwrap();

    // A staged index is not a committed one, even if the writer disappeared.
    fs::write(
        installed.join("catalog.json.staged"),
        b"incomplete candidate",
    )
    .unwrap();
    let current = store.catalog().unwrap();
    let (active, _) = current.select(".toml").unwrap().unwrap();
    fs::remove_file(installed.join(format!("{}.blob", active.digest()))).unwrap();
    assert_eq!(store.catalog().unwrap().revision(), 1);
    assert!(current.select(".txt").unwrap().is_none());
    assert!(store.read_payload(active).is_err());
    assert_eq!(fs::read(installed.join("catalog.json")).unwrap(), before);

    store.apply(1, Command::Update(&second)).unwrap();
    let reopened = PackageStore::new(&installed).catalog().unwrap();
    assert_eq!(reopened.revision(), 2);
    assert_eq!(reopened.select(".toml").unwrap().unwrap().0.version(), "2");
}

#[cfg(windows)]
#[test]
fn uninstall_retry_reclaims_a_previously_locked_blob() {
    use std::os::windows::fs::OpenOptionsExt;

    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("catalog");
    let store = PackageStore::new(&root);
    let source = distribution(
        temp.path(),
        "1",
        br#"[{"word":"true","category":"constant"}]"#,
    );
    let active = store.apply(0, Command::Install(&source)).unwrap();
    let (package, _) = active.select(".toml").unwrap().unwrap();
    let blob = root.join(format!("{}.blob", package.digest()));
    let locked = fs::OpenOptions::new()
        .read(true)
        .share_mode(0x1 | 0x2)
        .open(&blob)
        .unwrap();

    let uninstalled = store.apply(1, Command::Uninstall(package.id())).unwrap();
    assert!(uninstalled.select(".toml").unwrap().is_none());
    assert!(blob.is_file(), "the open handle excludes file deletion");
    drop(locked);
    let retry = store.apply(2, Command::Uninstall(package.id())).unwrap();
    assert_eq!(retry.revision(), 2);
    assert!(!blob.exists(), "retry must reclaim the retired payload");
}

#[test]
fn treesitter_query_pack_validates_metadata_depth_and_host_admission() {
    use crate::{validate_query_source, Payload, MAX_QUERY_BYTES, MAX_QUERY_DEPTH};

    let temp = tempfile::tempdir().unwrap();
    let missing_parser = temp.path().join("missing_parser.at");
    let query_file = temp.path().join("highlights.scm");
    fs::write(&query_file, b"(string) @string\n").unwrap();
    fs::write(
        &missing_parser,
        r#"{
            schema: "ape.plugin/v1"
            id: "autoedit.json"
            version: "1.0.0"
            point: "editor.syntax/v1"
            language: "json"
            suffix: ".json"
            payload: "treesitter_query"
        }"#,
    )
    .unwrap();
    assert!(matches!(
        pack(&missing_parser, &query_file, &temp.path().join("bad1")),
        Err(crate::Error::Manifest(_))
    ));

    let parser_on_resource = temp.path().join("parser_on_resource.at");
    let rules_file = temp.path().join("syntax.json");
    fs::write(&rules_file, br#"[{"word":"true","category":"constant"}]"#).unwrap();
    fs::write(
        &parser_on_resource,
        r#"{
            schema: "ape.plugin/v1"
            id: "autoedit.toml"
            version: "1.0.0"
            point: "editor.syntax/v1"
            language: "toml"
            suffix: ".toml"
            payload: "resource"
            parser: "toml"
            parser_abi: 14
        }"#,
    )
    .unwrap();
    assert!(matches!(
        pack(&parser_on_resource, &rules_file, &temp.path().join("bad2")),
        Err(crate::Error::Manifest(_))
    ));

    assert!(matches!(
        validate_query_source(b""),
        Err(crate::Error::Resource(_))
    ));
    assert!(matches!(
        validate_query_source(b"(string"),
        Err(crate::Error::Resource(_))
    ));
    assert!(matches!(
        validate_query_source(br#"(string) ; "unclosed in comment ok"#),
        Ok(_)
    ));
    assert!(matches!(
        validate_query_source(br#"("unclosed) @string"#),
        Err(crate::Error::Resource(_))
    ));
    let mut oversized = b"(string) @string\n".to_vec();
    oversized.resize(MAX_QUERY_BYTES + 1, b' ');
    assert!(matches!(
        validate_query_source(&oversized),
        Err(crate::Error::Budget("query bytes"))
    ));
    let too_deep = format!(
        "{}(string){}",
        "(".repeat(MAX_QUERY_DEPTH),
        ")".repeat(MAX_QUERY_DEPTH)
    );
    assert!(matches!(
        validate_query_source(too_deep.as_bytes()),
        Err(crate::Error::Budget("query depth"))
    ));

    let valid_decl = temp.path().join("plugin.at");
    fs::write(
        &valid_decl,
        r#"{
            schema: "ape.plugin/v1"
            id: "autoedit.json"
            version: "1.0.0"
            point: "editor.syntax/v1"
            language: "json"
            suffix: ".json"
            payload: "treesitter_query"
            parser: "json"
            parser_abi: 14
        }"#,
    )
    .unwrap();
    let v1_dir = temp.path().join("v1");
    pack(&valid_decl, &query_file, &v1_dir).unwrap();
    assert!(v1_dir.join("highlights.scm").is_file());
    assert!(v1_dir.join("plugin.atom").is_file());

    let store = PackageStore::new(temp.path().join("catalog"));
    let installed = store
        .apply_with(0, Command::Install(&v1_dir), |pkg, _| {
            assert_eq!(pkg.payload(), Payload::TreesitterQuery);
            assert_eq!(pkg.parser(), Some("json"));
            assert_eq!(pkg.parser_abi(), Some(14));
            Ok(())
        })
        .unwrap();
    assert_eq!(installed.revision(), 1);

    let v2_decl = temp.path().join("plugin2.at");
    fs::write(
        &v2_decl,
        fs::read_to_string(&valid_decl)
            .unwrap()
            .replace("1.0.0", "2.0.0"),
    )
    .unwrap();
    let v2_dir = temp.path().join("v2");
    pack(&v2_decl, &query_file, &v2_dir).unwrap();
    assert!(matches!(
        store.apply_with(1, Command::Update(&v2_dir), |_, _| {
            Err(crate::Error::Compatibility("abi mismatch".into()))
        }),
        Err(crate::Error::Compatibility(_))
    ));
    let after_failed = store.catalog().unwrap();
    assert_eq!(after_failed.revision(), 1);
    assert_eq!(
        after_failed.select(".json").unwrap().unwrap().0.version(),
        "1.0.0"
    );
}

#[test]
fn extension_registry_outline_validation_and_host_isolation() {
    use crate::{
        validate_outline, ExtensionPointDescriptor, ExtensionRegistry, OutlineItem,
        OutlineProvider, OutlineRules, MAX_OUTLINE_ITEMS, MAX_OUTLINE_TITLE_BYTES,
        OUTLINE_POINT,
    };

    let mut reg = ExtensionRegistry::autoedit_default();
    assert!(matches!(
        reg.register(ExtensionPointDescriptor {
            id: OUTLINE_POINT.into(),
            host_id: "autoedit".into(),
            allowed_payloads: vec![crate::Payload::Resource],
        }),
        Err(crate::Error::Conflict(_))
    ));

    let rules = br####"[{"prefix":"# ","level":1},{"prefix":"## ","level":2},{"prefix":"### ","level":3}]"####;
    let parsed = OutlineRules::parse(rules).unwrap();
    let doc = "# 总览\n正文\n## 中文节\n内容\n### 细节 β\n";
    let items = parsed.outline(doc).unwrap();
    assert_eq!(
        items,
        vec![
            OutlineItem { title: "总览".into(), level: 1, start: 0, end: 8 },
            OutlineItem { title: "中文节".into(), level: 2, start: 16, end: 28 },
            OutlineItem { title: "细节 β".into(), level: 3, start: 36, end: 49 },
        ]
    );
    assert!(matches!(
        validate_outline(
            doc,
            &[OutlineItem { title: "bad".into(), level: 1, start: 3, end: 8 }]
        ),
        Err(crate::Error::Result)
    ));
    assert!(matches!(
        validate_outline(
            doc,
            &[OutlineItem { title: "a".repeat(MAX_OUTLINE_TITLE_BYTES + 1), level: 1, start: 0, end: 8 }]
        ),
        Err(crate::Error::Budget("outline title"))
    ));
    let many: Vec<_> = (0..=MAX_OUTLINE_ITEMS)
        .map(|i| OutlineItem { title: format!("h{i}"), level: 1, start: i, end: i + 1 })
        .collect();
    assert!(matches!(
        validate_outline(&"x".repeat(MAX_OUTLINE_ITEMS + 2), &many),
        Err(crate::Error::Budget("outline items"))
    ));

    let temp = tempfile::tempdir().unwrap();
    let pack_outline = |name: &str, ver: &str, point: &str, host_line: &str| {
        let decl = temp.path().join(format!("{name}.at"));
        let payload = temp.path().join(format!("{name}.json"));
        let out = temp.path().join(name);
        fs::write(
            &decl,
            format!(
                r#"{{
                    schema: "ape.plugin/v1"
                    id: "common.md-outline"
                    version: "{ver}"
                    point: "{point}"
                    language: "markdown"
                    suffix: ".md"
                    payload: "resource"
                    {host_line}
                }}"#
            ),
        )
        .unwrap();
        fs::write(&payload, rules).unwrap();
        pack(&decl, &payload, &out).unwrap();
        out
    };

    let v1 = pack_outline("v1", "1.0.0", OUTLINE_POINT, "");
    let v2 = pack_outline("v2", "2.0.0", OUTLINE_POINT, "");
    let autoedit_only = pack_outline("ae_only", "1.0.0", OUTLINE_POINT, r#"host: "autoedit""#);

    let bad_major_decl = temp.path().join("v9.at");
    fs::write(
        &bad_major_decl,
        r#"{ schema: "ape.plugin/v1", id: "bad.v9", version: "1.0.0", point: "editor.outline/v9", language: "markdown", suffix: ".md", payload: "resource" }"#,
    ).unwrap();
    let bad_payload = temp.path().join("bad.json");
    fs::write(&bad_payload, rules).unwrap();
    assert!(matches!(
        pack(&bad_major_decl, &bad_payload, &temp.path().join("v9")),
        Err(crate::Error::Compatibility(_))
    ));

    let shared_root = temp.path().join("shared");
    let host_ae = PackageStore::for_host(&shared_root, "autoedit").unwrap();
    let host_ad = PackageStore::for_host(&shared_root, "autodown").unwrap();

    assert!(matches!(
        host_ad.apply(0, Command::Install(&autoedit_only)),
        Err(crate::Error::Compatibility(_))
    ));

    host_ae.apply(0, Command::Install(&v1)).unwrap();
    host_ad.apply(0, Command::Install(&v1)).unwrap();

    let ae_cat = host_ae.apply(1, Command::Revoke("common.md-outline")).unwrap();
    assert!(matches!(
        ae_cat.select_for_point(OUTLINE_POINT, ".md"),
        Err(crate::Error::Permission(_))
    ));
    let ad_cat = host_ad.catalog().unwrap();
    let (ad_pkg, ad_gen) = ad_cat.select_for_point(OUTLINE_POINT, ".md").unwrap().unwrap();
    assert_eq!((ad_pkg.version(), ad_gen), ("1.0.0", 1));
    assert!(OutlineProvider::prepare(ad_pkg.payload(), &host_ad.read_payload(ad_pkg).unwrap()).is_ok());

    host_ad.apply(1, Command::Update(&v2)).unwrap();
    let ad_reopened = PackageStore::for_host(&shared_root, "autodown").unwrap().catalog().unwrap();
    assert_eq!(ad_reopened.select_for_point(OUTLINE_POINT, ".md").unwrap().unwrap().0.version(), "2.0.0");
    host_ae.apply(2, Command::Authorize("common.md-outline")).unwrap();
    let ae_reopened = PackageStore::for_host(&shared_root, "autoedit").unwrap().catalog().unwrap();
    assert_eq!(ae_reopened.select_for_point(OUTLINE_POINT, ".md").unwrap().unwrap().0.version(), "1.0.0");
}

#[cfg(feature = "av")]
fn compile_sample_abc(category_code: i32) -> Vec<u8> {
    let src = format!(
        r#"fn main(q str) []int {{
    if q == "é = true\n" {{
        return [5, 9, {category_code}]
    }}
    if q == "spin\n" {{
        return [0, burn(10000), 2]
    }}
    return List<int>.new()
}}

fn burn(n int) int {{
    if n == 0 {{
        return 1
    }}
    return burn(n - 1)
}}
"#
    );
    crate::av::compile_abc(src.as_bytes()).unwrap()
}

#[cfg(feature = "av")]
#[test]
fn publisher_signing_verification_and_tamper_rejection() {
    let dir = tempfile::tempdir().unwrap();
    let trusted = crate::KeyPairFile::generate("k1").unwrap();
    let rogue = crate::KeyPairFile::generate("k-rogue").unwrap();

    let abc = compile_sample_abc(2);
    let abc_path = dir.path().join("hl.abc");
    fs::write(&abc_path, &abc).unwrap();

    let pack_signed = |name: &str, perms: &str, key: Option<(&crate::KeyPairFile, &str)>| {
        let decl = dir.path().join(format!("{name}.at"));
        fs::write(
            &decl,
            format!(
                "{{\n  schema: \"ape.plugin/v1\"\n  id: \"third.toml\"\n  version: \"1.0.0\"\n  point: \"editor.syntax/v1\"\n  language: \"toml\"\n  suffix: \".toml\"\n  payload: \"abc\"\n  permissions: {perms}\n}}\n"
            ),
        )
        .unwrap();
        let pkg = dir.path().join(format!("{name}-pkg"));
        crate::store::pack(&decl, &abc_path, &pkg).unwrap();
        if let Some((k, pub_id)) = key {
            crate::store::sign_package_dir(k, pub_id, &pkg).unwrap();
        }
        pkg
    };

    let valid_pkg = pack_signed("valid", "[\"code.abc\"]", Some((&trusted, "acme.dev")));
    let wrong_key = pack_signed("wrong_key", "[\"code.abc\"]", Some((&rogue, "acme.dev")));
    let unknown_pub = pack_signed("unknown_pub", "[\"code.abc\"]", Some((&rogue, "rogue.dev")));
    let unsigned = pack_signed("unsigned", "[\"code.abc\"]", None);
    let no_perm = pack_signed("no_perm", "[]", Some((&trusted, "acme.dev")));

    // Tamper ABC bytes after signing.
    let tampered = dir.path().join("tampered-pkg");
    crate::store::pack(
        &dir.path().join("valid.at"),
        &abc_path,
        &tampered,
    )
    .unwrap();
    crate::store::sign_package_dir(&trusted, "acme.dev", &tampered).unwrap();
    let mut bad_abc = abc.clone();
    bad_abc[0] ^= 0xff;
    fs::write(tampered.join("highlight.abc"), &bad_abc).unwrap();

    // Manifest field replay: mutate suffix in signed plugin.atom without re-signing.
    let replayed = dir.path().join("replayed-pkg");
    crate::store::pack(
        &dir.path().join("valid.at"),
        &abc_path,
        &replayed,
    )
    .unwrap();
    crate::store::sign_package_dir(&trusted, "acme.dev", &replayed).unwrap();
    let atom_text = fs::read_to_string(replayed.join("plugin.atom")).unwrap();
    fs::write(
        replayed.join("plugin.atom"),
        atom_text.replace("\".toml\"", "\".json\""),
    )
    .unwrap();

    // Third-party signed source package rejected.
    let src_decl = dir.path().join("src_pkg.at");
    fs::write(
        &src_decl,
        "{\n  schema: \"ape.plugin/v1\"\n  id: \"third.src\"\n  version: \"1.0.0\"\n  point: \"editor.syntax/v1\"\n  language: \"toml\"\n  suffix: \".toml\"\n  payload: \"source\"\n  permissions: [\"code.abc\"]\n}\n",
    )
    .unwrap();
    let src_file = dir.path().join("hl.at");
    fs::write(&src_file, "fn main(q str) []int { return List<int>.new() }\n").unwrap();
    let src_pkg = dir.path().join("src-pkg");
    crate::store::pack(&src_decl, &src_file, &src_pkg).unwrap();
    crate::store::sign_package_dir(&trusted, "acme.dev", &src_pkg).unwrap();

    let store = PackageStore::new(dir.path().join("store"));
    store
        .update_trust(|cfg| {
            cfg.require_signed = true;
            cfg.add_publisher_key("acme.dev", "k1", &trusted.public_key_hex)
        })
        .unwrap();

    assert!(matches!(
        store.apply(0, Command::Install(&wrong_key)),
        Err(crate::Error::Trust(_))
    ));
    assert!(matches!(
        store.apply(0, Command::Install(&unknown_pub)),
        Err(crate::Error::Trust(_))
    ));
    assert!(matches!(
        store.apply(0, Command::Install(&unsigned)),
        Err(crate::Error::Trust(_))
    ));
    assert!(matches!(
        store.apply(0, Command::Install(&no_perm)),
        Err(crate::Error::Permission(_))
    ));
    assert!(matches!(
        store.apply(0, Command::Install(&tampered)),
        Err(crate::Error::Integrity)
    ));
    assert!(matches!(
        store.apply(0, Command::Install(&replayed)),
        Err(crate::Error::Trust(_))
    ));
    assert!(matches!(
        store.apply(0, Command::Install(&src_pkg)),
        Err(crate::Error::Permission(_))
    ));
    assert_eq!(store.catalog().unwrap().revision(), 0);

    let cat = store.apply(0, Command::Install(&valid_pkg)).unwrap();
    assert_eq!(cat.revision(), 1);
    let (pkg, _) = cat.select(".toml").unwrap().unwrap();
    let provider = crate::Provider::prepare(pkg.payload(), &store.read_payload(pkg).unwrap()).unwrap();
    let tokens = provider.highlight("é = true\n").unwrap();
    assert_eq!(tokens, vec![crate::Token { start: 5, end: 9, category: crate::Category::Constant }]);
}

#[cfg(feature = "av")]
#[test]
fn permission_escalation_pending_revocation_and_rollback_enforcement() {
    let dir = tempfile::tempdir().unwrap();
    let key = crate::KeyPairFile::generate("k1").unwrap();
    let abc_v1 = compile_sample_abc(2); // Constant
    let abc_v2 = compile_sample_abc(1); // Keyword
    let p1 = dir.path().join("v1.abc");
    let p2 = dir.path().join("v2.abc");
    fs::write(&p1, &abc_v1).unwrap();
    fs::write(&p2, &abc_v2).unwrap();

    let d1 = dir.path().join("d1.at");
    let d2 = dir.path().join("d2.at");
    fs::write(
        &d1,
        "{\n  schema: \"ape.plugin/v1\"\n  id: \"third.toml\"\n  version: \"1.0.0\"\n  point: \"editor.syntax/v1\"\n  language: \"toml\"\n  suffix: \".toml\"\n  payload: \"abc\"\n  permissions: [\"code.abc\"]\n}\n",
    )
    .unwrap();
    fs::write(
        &d2,
        "{\n  schema: \"ape.plugin/v1\"\n  id: \"third.toml\"\n  version: \"2.0.0\"\n  point: \"editor.syntax/v1\"\n  language: \"toml\"\n  suffix: \".toml\"\n  payload: \"abc\"\n  permissions: [\"code.abc\", \"net.fetch\"]\n}\n",
    )
    .unwrap();
    let pkg1 = dir.path().join("pkg1");
    let pkg2 = dir.path().join("pkg2");
    crate::store::pack(&d1, &p1, &pkg1).unwrap();
    crate::store::pack(&d2, &p2, &pkg2).unwrap();
    crate::store::sign_package_dir(&key, "acme.dev", &pkg1).unwrap();
    crate::store::sign_package_dir(&key, "acme.dev", &pkg2).unwrap();

    let store_root = dir.path().join("store");
    let store = PackageStore::new(&store_root);
    store
        .update_trust(|cfg| {
            cfg.require_signed = true;
            cfg.add_publisher_key("acme.dev", "k1", &key.public_key_hex)
        })
        .unwrap();

    let cat1 = store.apply(0, Command::Install(&pkg1)).unwrap();
    assert_eq!(cat1.revision(), 1);

    // Update with new permission "net.fetch" stages in pending; v1 remains active.
    let cat2 = store.apply(1, Command::Update(&pkg2)).unwrap();
    assert_eq!(cat2.revision(), 2);
    assert_eq!(cat2.select(".toml").unwrap().unwrap().0.version(), "1.0.0");
    assert_eq!(cat2.pending_for("third.toml").unwrap().version(), "2.0.0");

    // Approve update -> promotes v2.
    let cat3 = store.apply(2, Command::ApproveUpdate("third.toml")).unwrap();
    assert_eq!(cat3.select(".toml").unwrap().unwrap().0.version(), "2.0.0");
    assert!(cat3.pending_for("third.toml").is_none());

    // Revoke v1 version -> rollback to v1 must be rejected.
    let (_, cat4) = store
        .update_trust(|cfg| {
            cfg.revoke_package("third.toml", "1.0.0");
            Ok(())
        })
        .unwrap();
    assert!(matches!(
        store.apply(cat4.revision(), Command::Rollback("third.toml")),
        Err(crate::Error::Permission(_))
    ));

    // Revoke publisher -> active v2 becomes unauthorized and survives reload from disk.
    let (_, cat5) = store
        .update_trust(|cfg| {
            cfg.revoke_publisher("acme.dev");
            Ok(())
        })
        .unwrap();
    assert!(matches!(
        cat5.select(".toml"),
        Err(crate::Error::Permission(_))
    ));
    let reopened = PackageStore::new(&store_root).catalog().unwrap();
    assert!(matches!(
        reopened.select(".toml"),
        Err(crate::Error::Permission(_))
    ));
}

#[cfg(feature = "av")]
#[test]
fn abc_cancellation_budget_and_weak_release() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    let abc = compile_sample_abc(2);
    let provider = Arc::new(crate::Provider::prepare(crate::Payload::Abc, &abc).unwrap());
    let weak = Arc::downgrade(&provider);

    // Over-budget spin hits Error::Budget.
    assert!(matches!(
        provider.highlight("spin\n"),
        Err(crate::Error::Budget(_))
    ));

    // Pre-cancelled / in-flight cancelled run returns Error::Cancelled.
    let cancel = AtomicBool::new(true);
    assert!(matches!(
        provider.highlight_with_cancel("é = true\n", &cancel),
        Err(crate::Error::Cancelled)
    ));
    cancel.store(false, Ordering::Relaxed);
    assert_eq!(
        provider.highlight_with_cancel("é = true\n", &cancel).unwrap().len(),
        1
    );

    drop(provider);
    assert_eq!(weak.strong_count(), 0);
}

fn spawn_test_http_server(
    routes: std::collections::BTreeMap<String, (u16, Vec<(String, String)>, Vec<u8>)>,
) -> (
    String,
    std::sync::Arc<std::sync::atomic::AtomicBool>,
    std::thread::JoinHandle<()>,
) {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = stop.clone();
    let handle = std::thread::spawn(move || {
        while !stop_flag.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let mut buf = [0u8; 2048];
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let path = req
                        .lines()
                        .next()
                        .and_then(|l| l.split_whitespace().nth(1))
                        .unwrap_or("/");
                    if let Some((code, headers, body)) = routes.get(path) {
                        let mut head = format!("HTTP/1.1 {code} OK\r\nConnection: close\r\n");
                        let mut has_cl = false;
                        for (k, v) in headers {
                            if k.eq_ignore_ascii_case("content-length") {
                                has_cl = true;
                            }
                            head.push_str(&format!("{k}: {v}\r\n"));
                        }
                        if !has_cl && *code == 200 {
                            head.push_str(&format!("Content-Length: {}\r\n", body.len()));
                        }
                        head.push_str("\r\n");
                        let _ = stream.write_all(head.as_bytes());
                        let _ = stream.write_all(body);
                    } else {
                        let _ = stream.write_all(
                            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                        );
                    }
                }
                Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });
    (format!("http://{addr}"), stop, handle)
}

#[cfg(feature = "av")]
#[test]
fn remote_catalog_install_cache_hit_and_rollback() {
    use std::collections::BTreeMap;
    use std::sync::atomic::Ordering;

    let dir = tempfile::tempdir().unwrap();
    let key = crate::KeyPairFile::generate("k1").unwrap();
    let abc_v1 = compile_sample_abc(2); // Constant
    let abc_v2 = compile_sample_abc(1); // Keyword
    let p1 = dir.path().join("v1.abc");
    let p2 = dir.path().join("v2.abc");
    fs::write(&p1, &abc_v1).unwrap();
    fs::write(&p2, &abc_v2).unwrap();

    let d1 = dir.path().join("d1.at");
    let d2 = dir.path().join("d2.at");
    fs::write(
        &d1,
        "{\n  schema: \"ape.plugin/v1\"\n  id: \"third.toml\"\n  version: \"1.0.0\"\n  point: \"editor.syntax/v1\"\n  language: \"toml\"\n  suffix: \".toml\"\n  payload: \"abc\"\n  permissions: [\"code.abc\"]\n}\n",
    )
    .unwrap();
    fs::write(
        &d2,
        "{\n  schema: \"ape.plugin/v1\"\n  id: \"third.toml\"\n  version: \"2.0.0\"\n  point: \"editor.syntax/v1\"\n  language: \"toml\"\n  suffix: \".toml\"\n  payload: \"abc\"\n  permissions: [\"code.abc\"]\n}\n",
    )
    .unwrap();
    let pkg1 = dir.path().join("pkg1");
    let pkg2 = dir.path().join("pkg2");
    crate::store::pack(&d1, &p1, &pkg1).unwrap();
    crate::store::pack(&d2, &p2, &pkg2).unwrap();
    crate::store::sign_package_dir(&key, "acme.dev", &pkg1).unwrap();
    crate::store::sign_package_dir(&key, "acme.dev", &pkg2).unwrap();
    let (p1_meta, _) = crate::store::open_distribution(&pkg1).unwrap();
    let (p2_meta, _) = crate::store::open_distribution(&pkg2).unwrap();

    let mut routes: BTreeMap<String, (u16, Vec<(String, String)>, Vec<u8>)> = BTreeMap::new();
    routes.insert(
        "/v1/plugin.atom".to_string(),
        (200, vec![], fs::read(pkg1.join("plugin.atom")).unwrap()),
    );
    routes.insert(
        "/v1/highlight.abc".to_string(),
        (200, vec![], fs::read(pkg1.join("highlight.abc")).unwrap()),
    );
    routes.insert(
        "/v2/plugin.atom".to_string(),
        (200, vec![], fs::read(pkg2.join("plugin.atom")).unwrap()),
    );
    routes.insert(
        "/v2/highlight.abc".to_string(),
        (200, vec![], fs::read(pkg2.join("highlight.abc")).unwrap()),
    );

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let _ = port;

    let (base_url, stop, handle) = spawn_test_http_server(routes);
    // Re-run with catalog.json referencing the bound base_url:
    stop.store(true, Ordering::Relaxed);
    handle.join().unwrap();

    let mut routes: BTreeMap<String, (u16, Vec<(String, String)>, Vec<u8>)> = BTreeMap::new();
    routes.insert(
        "/v1/plugin.atom".to_string(),
        (200, vec![], fs::read(pkg1.join("plugin.atom")).unwrap()),
    );
    routes.insert(
        "/v1/highlight.abc".to_string(),
        (200, vec![], fs::read(pkg1.join("highlight.abc")).unwrap()),
    );
    routes.insert(
        "/v2/plugin.atom".to_string(),
        (200, vec![], fs::read(pkg2.join("plugin.atom")).unwrap()),
    );
    routes.insert(
        "/v2/highlight.abc".to_string(),
        (200, vec![], fs::read(pkg2.join("highlight.abc")).unwrap()),
    );
    let _ = base_url;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://{addr}");
    let cat_json = serde_json::json!({
        "schema": "ape.remote-catalog/v1",
        "source": base_url,
        "entries": [
            {
                "id": "third.toml",
                "version": "1.0.0",
                "point": "editor.syntax/v1",
                "language": "toml",
                "suffix": ".toml",
                "payload": "abc",
                "publisher": "acme.dev",
                "digest": p1_meta.digest(),
                "manifest_path": "v1/plugin.atom",
                "payload_path": "v1/highlight.abc"
            },
            {
                "id": "third.toml",
                "version": "2.0.0",
                "point": "editor.syntax/v1",
                "language": "toml",
                "suffix": ".toml",
                "payload": "abc",
                "publisher": "acme.dev",
                "digest": p2_meta.digest(),
                "manifest_path": "v2/plugin.atom",
                "payload_path": "v2/highlight.abc"
            }
        ]
    })
    .to_string()
    .into_bytes();
    routes.insert("/catalog.json".to_string(), (200, vec![], cat_json));
    listener.set_nonblocking(true).unwrap();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop_flag = stop.clone();
    let handle = std::thread::spawn(move || {
        use std::io::{Read, Write};
        while !stop_flag.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let mut buf = [0u8; 2048];
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let path = req
                        .lines()
                        .next()
                        .and_then(|l| l.split_whitespace().nth(1))
                        .unwrap_or("/");
                    if let Some((code, headers, body)) = routes.get(path) {
                        let mut head = format!("HTTP/1.1 {code} OK\r\nContent-Length: {}\r\nConnection: close\r\n", body.len());
                        for (k, v) in headers {
                            head.push_str(&format!("{k}: {v}\r\n"));
                        }
                        head.push_str("\r\n");
                        let _ = stream.write_all(head.as_bytes());
                        let _ = stream.write_all(body);
                    } else {
                        let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
                    }
                }
                Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });

    let store = PackageStore::new(dir.path().join("store"));
    store
        .update_trust(|cfg| {
            cfg.require_signed = true;
            cfg.add_publisher_key("acme.dev", "k1", &key.public_key_hex)
        })
        .unwrap();
    store.set_remote_source(&base_url).unwrap();

    let listed = store.remote_list().unwrap();
    assert_eq!(listed.len(), 2);
    assert!(listed.iter().all(|e| e.installed_version.is_none() && !e.cached));

    let (cat1, hit1) = store.remote_install_with("third.toml", "1.0.0", |_, _| Ok(())).unwrap();
    assert!(!hit1);
    assert_eq!(cat1.active_version("third.toml"), Some("1.0.0"));

    // Uninstall and reinstall 1.0.0 -> hits verified cache.
    store.apply(cat1.revision(), Command::Uninstall("third.toml")).unwrap();
    let (cat2, hit2) = store.remote_install_with("third.toml", "1.0.0", |_, _| Ok(())).unwrap();
    assert!(hit2);
    assert_eq!(cat2.active_version("third.toml"), Some("1.0.0"));

    // Update to 2.0.0, then rollback to 1.0.0.
    let (cat3, hit3) = store.remote_update_with("third.toml", "2.0.0", |_, _| Ok(())).unwrap();
    assert!(!hit3);
    assert_eq!(cat3.active_version("third.toml"), Some("2.0.0"));
    let cat4 = store.apply(cat3.revision(), Command::Rollback("third.toml")).unwrap();
    assert_eq!(cat4.active_version("third.toml"), Some("1.0.0"));

    stop.store(true, Ordering::Relaxed);
    handle.join().unwrap();
}

#[cfg(feature = "av")]
#[test]
fn remote_faults_truncation_mismatch_revocation_and_offline() {
    use std::collections::BTreeMap;
    use std::sync::atomic::Ordering;

    let dir = tempfile::tempdir().unwrap();
    let key = crate::KeyPairFile::generate("k1").unwrap();
    let abc = compile_sample_abc(2);
    let p_abc = dir.path().join("v1.abc");
    fs::write(&p_abc, &abc).unwrap();

    let decl = dir.path().join("d1.at");
    fs::write(
        &decl,
        "{\n  schema: \"ape.plugin/v1\"\n  id: \"third.toml\"\n  version: \"1.0.0\"\n  point: \"editor.syntax/v1\"\n  language: \"toml\"\n  suffix: \".toml\"\n  payload: \"abc\"\n  permissions: [\"code.abc\"]\n}\n",
    )
    .unwrap();
    let pkg = dir.path().join("pkg1");
    crate::store::pack(&decl, &p_abc, &pkg).unwrap();
    crate::store::sign_package_dir(&key, "acme.dev", &pkg).unwrap();
    let (meta, _) = crate::store::open_distribution(&pkg).unwrap();
    let manifest_bytes = fs::read(pkg.join("plugin.atom")).unwrap();
    let payload_bytes = fs::read(pkg.join("highlight.abc")).unwrap();
    let mut bad_payload = payload_bytes.clone();
    bad_payload[0] ^= 0xff;

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://{addr}");

    let cat_json = serde_json::json!({
        "schema": "ape.remote-catalog/v1",
        "source": base_url,
        "entries": [
            {
                "id": "third.toml",
                "version": "1.0.0",
                "point": "editor.syntax/v1",
                "language": "toml",
                "suffix": ".toml",
                "payload": "abc",
                "publisher": "acme.dev",
                "digest": meta.digest(),
                "manifest_path": "ok/plugin.atom",
                "payload_path": "ok/highlight.abc"
            },
            {
                "id": "third.toml",
                "version": "1.0.1",
                "point": "editor.syntax/v1",
                "language": "toml",
                "suffix": ".toml",
                "payload": "abc",
                "publisher": "acme.dev",
                "digest": meta.digest(),
                "manifest_path": "ok/plugin.atom",
                "payload_path": "truncated/highlight.abc"
            },
            {
                "id": "third.toml",
                "version": "1.0.2",
                "point": "editor.syntax/v1",
                "language": "toml",
                "suffix": ".toml",
                "payload": "abc",
                "publisher": "acme.dev",
                "digest": meta.digest(),
                "manifest_path": "ok/plugin.atom",
                "payload_path": "bad/highlight.abc"
            },
            {
                "id": "third.toml",
                "version": "1.0.3",
                "point": "editor.syntax/v1",
                "language": "toml",
                "suffix": ".toml",
                "payload": "abc",
                "publisher": "acme.dev",
                "digest": meta.digest(),
                "manifest_path": "redirect/plugin.atom",
                "payload_path": "ok/highlight.abc"
            }
        ]
    })
    .to_string()
    .into_bytes();

    let mut routes: BTreeMap<String, (u16, Vec<(String, String)>, Vec<u8>)> = BTreeMap::new();
    routes.insert("/catalog.json".into(), (200, vec![], cat_json));
    routes.insert("/ok/plugin.atom".into(), (200, vec![], manifest_bytes));
    routes.insert("/ok/highlight.abc".into(), (200, vec![], payload_bytes.clone()));
    routes.insert(
        "/truncated/highlight.abc".into(),
        (
            200,
            vec![("Content-Length".into(), (payload_bytes.len() + 50).to_string())],
            payload_bytes,
        ),
    );
    routes.insert("/bad/highlight.abc".into(), (200, vec![], bad_payload));
    routes.insert(
        "/redirect/plugin.atom".into(),
        (302, vec![("Location".into(), "http://127.0.0.1:1/x".into())], vec![]),
    );

    listener.set_nonblocking(true).unwrap();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop_flag = stop.clone();
    let handle = std::thread::spawn(move || {
        use std::io::{Read, Write};
        while !stop_flag.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let mut buf = [0u8; 2048];
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let path = req
                        .lines()
                        .next()
                        .and_then(|l| l.split_whitespace().nth(1))
                        .unwrap_or("/");
                    if let Some((code, headers, body)) = routes.get(path) {
                        let mut head = format!("HTTP/1.1 {code} OK\r\nConnection: close\r\n");
                        let has_cl = headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("content-length"));
                        for (k, v) in headers {
                            head.push_str(&format!("{k}: {v}\r\n"));
                        }
                        if !has_cl {
                            head.push_str(&format!("Content-Length: {}\r\n", body.len()));
                        }
                        head.push_str("\r\n");
                        let _ = stream.write_all(head.as_bytes());
                        let _ = stream.write_all(body);
                    } else {
                        let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
                    }
                }
                Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });

    let store_root = dir.path().join("store");
    let store = PackageStore::new(&store_root);
    store
        .update_trust(|cfg| {
            cfg.require_signed = true;
            cfg.add_publisher_key("acme.dev", "k1", &key.public_key_hex)
        })
        .unwrap();
    store.set_remote_source(&base_url).unwrap();

    // Faults: truncated Content-Length, digest mismatch, manifest/version mismatch (1.0.1 has manifest 1.0.0), 302 redirect.
    assert!(matches!(
        store.remote_install_with("third.toml", "1.0.1", |_, _| Ok(())),
        Err(crate::Error::Integrity)
    ));
    assert!(matches!(
        store.remote_install_with("third.toml", "1.0.2", |_, _| Ok(())),
        Err(crate::Error::Integrity)
    ));
    assert!(matches!(
        store.remote_install_with("third.toml", "1.0.3", |_, _| Ok(())),
        Err(crate::Error::Trust(_))
    ));
    assert!(matches!(
        store.fetch_remote_catalog(Some("http://127.0.0.1:1")),
        Err(crate::Error::Trust(_))
    ));
    assert_eq!(store.catalog().unwrap().revision(), 0);
    // Zero orphaned temp dirs left in store root.
    let leftovers: Vec<_> = fs::read_dir(&store_root)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty());

    // Install valid 1.0.0, then shut down server (offline).
    let (cat1, _) = store.remote_install_with("third.toml", "1.0.0", |_, _| Ok(())).unwrap();
    assert_eq!(cat1.revision(), 1);
    stop.store(true, Ordering::Relaxed);
    handle.join().unwrap();

    // Offline: installed package still loads and highlights; remote_list fails cleanly; revoked version stays blocked.
    let reopened = PackageStore::new(&store_root);
    let cat_off = reopened.catalog().unwrap();
    let (pkg, _) = cat_off.select(".toml").unwrap().unwrap();
    let provider = crate::Provider::prepare(pkg.payload(), &reopened.read_payload(pkg).unwrap()).unwrap();
    assert_eq!(provider.highlight("é = true\n").unwrap().len(), 1);
    assert!(reopened.remote_list().is_err());

    reopened
        .update_trust(|cfg| {
            cfg.revoke_package("third.toml", "1.0.0");
            Ok(())
        })
        .unwrap();
    assert!(matches!(
        reopened.catalog().unwrap().select(".toml"),
        Err(crate::Error::Permission(_))
    ));
}

#[test]
fn v2_multi_contribution_activation_settings_and_apepkg_lifecycle() {
    let dir = tempfile::tempdir().unwrap();
    let src_root = dir.path().join("src");
    fs::create_dir_all(src_root.join("syntax")).unwrap();
    fs::create_dir_all(src_root.join("outline")).unwrap();
    fs::write(
        src_root.join("syntax/md.json"),
        br#"[{"word":"true","category":"constant"}]"#,
    )
    .unwrap();
    fs::write(
        src_root.join("outline/md.json"),
        br##"[{"prefix":"# ","level":1,"strip_prefix":true}]"##,
    )
    .unwrap();

    let decl_v1 = dir.path().join("v1.at");
    fs::write(
        &decl_v1,
        r####"{
  schema: "ape.plugin/v2"
  id: "acme.markdown"
  version: "1.0.0"
  host: "autoedit"
  host_api: ">=1.0.0"
  activation_events: ["on_language:markdown", "on_suffix:.md"]
  settings: {
    tab_width: { kind: "int", default: 2, min: 1, max: 8, description: "Indent" }
    mode: { kind: "enum", default: "strict", values: ["strict", "loose"] }
  }
  contributes: [
    { id: "md_syntax", point: "editor.syntax/v1", language: "markdown", suffixes: [".md", ".markdown"], payload: "resource", file: "syntax/md.json" },
    { id: "md_outline", point: "editor.outline/v1", language: "markdown", suffixes: [".md"], payload: "resource", file: "outline/md.json" }
  ]
}
"####,
    )
    .unwrap();

    let pkg_v1 = dir.path().join("acme.markdown-1.0.0.apepkg");
    crate::store::pack_apepkg(&decl_v1, &src_root, &pkg_v1).unwrap();

    let key = crate::KeyPairFile::generate("k1").unwrap();
    crate::store::sign_apepkg(&key, "acme.dev", &pkg_v1).unwrap();
    let inspected = crate::store::inspect_apepkg(&pkg_v1).unwrap();
    assert_eq!(inspected.schema(), "ape.plugin/v2");
    assert_eq!(inspected.contributions().len(), 2);

    let store_root = dir.path().join("store");
    let store = PackageStore::for_host(&store_root, "autoedit").unwrap();
    store
        .update_trust(|cfg| {
            cfg.require_signed = true;
            cfg.add_publisher_key("acme.dev", "k1", key.public_key_hex.clone())
        })
        .unwrap();

    let cat1 = store.apply(0, Command::Install(&pkg_v1)).unwrap();
    assert_eq!(cat1.revision(), 1);
    assert_eq!(cat1.matching_activation("on_language:markdown"), vec!["acme.markdown"]);
    assert!(cat1.matching_activation("on_language:python").is_empty());

    // Both syntax and outline are selectable from the single .apepkg installation.
    let (pkg_syn, c_syn, g_syn) = cat1.select_contribution(crate::SYNTAX_POINT, ".markdown").unwrap().unwrap();
    assert_eq!(g_syn, 1);
    let syn_bytes = store.read_contribution_payload(pkg_syn, &c_syn).unwrap();
    let syn_prov = crate::Provider::prepare(c_syn.payload, &syn_bytes).unwrap();
    assert_eq!(syn_prov.highlight("true\n").unwrap().len(), 1);

    let (pkg_out, c_out, g_out) = cat1.select_contribution(crate::OUTLINE_POINT, ".md").unwrap().unwrap();
    assert_eq!(g_out, 1);
    let out_bytes = store.read_contribution_payload(pkg_out, &c_out).unwrap();
    let out_prov = crate::OutlineProvider::prepare(c_out.payload, &out_bytes).unwrap();
    assert_eq!(out_prov.outline("# Hello\n").unwrap().len(), 1);

    // Settings validation works.
    let tab_spec = pkg_syn.settings().get("tab_width").unwrap();
    assert!(tab_spec.validate_value(&serde_json::json!(4)).is_ok());
    assert!(tab_spec.validate_value(&serde_json::json!(16)).is_err());

    // Update to v2, rollback to v1, then uninstall & verify blobs reclaimed.
    fs::write(
        src_root.join("syntax/md.json"),
        br#"[{"word":"true","category":"keyword"}]"#,
    )
    .unwrap();
    let decl_v2 = dir.path().join("v2.at");
    fs::write(
        &decl_v2,
        fs::read_to_string(&decl_v1)
            .unwrap()
            .replace("version: \"1.0.0\"", "version: \"2.0.0\""),
    )
    .unwrap();
    let pkg_v2 = dir.path().join("acme.markdown-2.0.0.apepkg");
    crate::store::pack_apepkg(&decl_v2, &src_root, &pkg_v2).unwrap();
    crate::store::sign_apepkg(&key, "acme.dev", &pkg_v2).unwrap();

    let cat2 = store.apply(1, Command::Update(&pkg_v2)).unwrap();
    assert_eq!(cat2.active_version("acme.markdown"), Some("2.0.0"));
    let cat3 = store.apply(2, Command::Rollback("acme.markdown")).unwrap();
    assert_eq!(cat3.active_version("acme.markdown"), Some("1.0.0"));

    let cat4 = store.apply(3, Command::Uninstall("acme.markdown")).unwrap();
    assert!(cat4.active_version("acme.markdown").is_none());
    let blobs: Vec<_> = fs::read_dir(store.root())
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".blob"))
        .collect();
    assert!(blobs.is_empty());
}

#[test]
fn v2_negative_controls_apepkg_tamper_traversal_deps_cycle_and_host_api() {
    let dir = tempfile::tempdir().unwrap();
    let src_root = dir.path().join("src");
    fs::create_dir_all(&src_root).unwrap();
    fs::write(
        src_root.join("rules.json"),
        br#"[{"word":"true","category":"constant"}]"#,
    )
    .unwrap();

    let decl_bad_api = dir.path().join("bad_api.at");
    fs::write(
        &decl_bad_api,
        r#"{
  schema: "ape.plugin/v2"
  id: "bad.api"
  version: "1.0.0"
  host_api: ">=99.0.0"
  contributes: [{ id: "c1", point: "editor.syntax/v1", suffixes: [".txt"], payload: "resource", file: "rules.json" }]
}
"#,
    )
    .unwrap();
    assert!(matches!(
        crate::store::pack_apepkg(&decl_bad_api, &src_root, &dir.path().join("bad_api.apepkg")),
        Err(crate::Error::Compatibility(_))
    ));

    let decl_bad_setting = dir.path().join("bad_setting.at");
    fs::write(
        &decl_bad_setting,
        r#"{
  schema: "ape.plugin/v2"
  id: "bad.setting"
  version: "1.0.0"
  settings: { count: { kind: "int", default: 99, min: 1, max: 10 } }
  contributes: [{ id: "c1", point: "editor.syntax/v1", suffixes: [".txt"], payload: "resource", file: "rules.json" }]
}
"#,
    )
    .unwrap();
    assert!(matches!(
        crate::store::pack_apepkg(&decl_bad_setting, &src_root, &dir.path().join("bad_set.apepkg")),
        Err(crate::Error::Manifest(_))
    ));

    // Path traversal inside .apepkg is rejected on read.
    let mut bad_entries = std::collections::BTreeMap::new();
    bad_entries.insert("../evil.json".into(), b"{}".to_vec());
    assert!(matches!(
        crate::pkg::write_apepkg(&bad_entries, &dir.path().join("trav.apepkg")),
        Err(crate::Error::Manifest(_))
    ));

    // Tampered .apepkg payload byte is rejected by SHA-256 check.
    let decl_a = dir.path().join("a.at");
    fs::write(
        &decl_a,
        r#"{
  schema: "ape.plugin/v2"
  id: "pkg.a"
  version: "1.2.0"
  contributes: [{ id: "ca", point: "editor.syntax/v1", suffixes: [".aaa"], payload: "resource", file: "rules.json" }]
}
"#,
    )
    .unwrap();
    let pkg_a = dir.path().join("a.apepkg");
    crate::store::pack_apepkg(&decl_a, &src_root, &pkg_a).unwrap();
    let mut raw = fs::read(&pkg_a).unwrap();
    let last = raw.len() - 1;
    raw[last] ^= 0xff;
    let tampered = dir.path().join("tampered.apepkg");
    fs::write(&tampered, &raw).unwrap();
    assert!(matches!(
        crate::store::inspect_apepkg(&tampered),
        Err(crate::Error::Integrity)
    ));

    // Dependency missing + satisfied + uninstall blocked by dependent.
    let decl_b = dir.path().join("b.at");
    fs::write(
        &decl_b,
        r#"{
  schema: "ape.plugin/v2"
  id: "pkg.b"
  version: "1.0.0"
  dependencies: [{ id: "pkg.a", version: "^1.0.0" }]
  contributes: [{ id: "cb", point: "editor.syntax/v1", suffixes: [".bbb"], payload: "resource", file: "rules.json" }]
}
"#,
    )
    .unwrap();
    let pkg_b = dir.path().join("b.apepkg");
    crate::store::pack_apepkg(&decl_b, &src_root, &pkg_b).unwrap();

    let store = PackageStore::new(dir.path().join("store"));
    assert!(matches!(
        store.apply(0, Command::Install(&pkg_b)),
        Err(crate::Error::Conflict(_))
    ));
    let cat1 = store.apply(0, Command::Install(&pkg_a)).unwrap();
    let cat2 = store.apply(cat1.revision(), Command::Install(&pkg_b)).unwrap();
    assert_eq!(cat2.active_version("pkg.b"), Some("1.0.0"));
    assert!(matches!(
        store.apply(cat2.revision(), Command::Uninstall("pkg.a")),
        Err(crate::Error::Conflict(_))
    ));
}

#[test]
fn host_abi_v2_commands_diagnostics_and_atomic_action_edits() {
    use crate::abi::{
        apply_action_edits, validate_commands, validate_diagnostics, ActionEditBatch,
        CommandDescriptor, DiagnosticItem, DiagnosticSeverity, TextEdit,
    };

    let dir = tempfile::tempdir().unwrap();
    let src_root = dir.path().join("src");
    fs::create_dir_all(&src_root).unwrap();
    fs::write(
        src_root.join("commands.json"),
        r#"[{"id":"acme.format","title":"Format Document","keybinding":"Ctrl+Shift+F"}]"#,
    )
    .unwrap();
    fs::write(src_root.join("diag.json"), "[]").unwrap();
    fs::write(src_root.join("action.json"), "{}").unwrap();
    let decl = dir.path().join("plugin.at");
    fs::write(
        &decl,
        r#"{
  schema: "ape.plugin/v2"
  id: "acme.ide"
  version: "1.0.0"
  host: "autoedit"
  permissions: ["editor.read", "editor.edit"]
  activation_events: ["on_command:acme.format"]
  contributes: [
    { id: "cmd", point: "editor.command/v1", language: "auto", suffixes: [".at"], payload: "resource", file: "commands.json" },
    { id: "diag", point: "editor.diagnostics/v1", language: "auto", suffixes: [".at"], payload: "resource", file: "diag.json" },
    { id: "act", point: "editor.action/v1", language: "auto", suffixes: [".at"], payload: "resource", file: "action.json" }
  ]
}
"#,
    )
    .unwrap();
    let pkg_path = dir.path().join("acme.ide.apepkg");
    crate::store::pack_apepkg(&decl, &src_root, &pkg_path).unwrap();

    let store = PackageStore::for_host(dir.path().join("store"), "autoedit").unwrap();
    let registry = crate::ExtensionRegistry::autoedit_default();
    let cat = store
        .apply_with(0, Command::Install(&pkg_path), |pkg, _| {
            registry.verify_package("autoedit", pkg)
        })
        .unwrap();
    assert_eq!(cat.select_all_for_point(crate::COMMAND_POINT).unwrap().len(), 1);
    assert_eq!(cat.select_all_for_point(crate::DIAGNOSTICS_POINT).unwrap().len(), 1);
    assert_eq!(cat.select_all_for_point(crate::ACTION_POINT).unwrap().len(), 1);

    let cmds = vec![CommandDescriptor {
        id: "acme.format".into(),
        title: "Format Document".into(),
        keybinding: Some("Ctrl+Shift+F".into()),
        when: Some("editorTextFocus".into()),
    }];
    validate_commands(&cmds).unwrap();
    assert!(matches!(
        validate_commands(&[cmds[0].clone(), cmds[0].clone()]),
        Err(crate::Error::Manifest(_))
    ));

    let text = "fn main() {\n  // 注释\n}\n";
    let comment_start = text.find("注释").unwrap();
    let diags = vec![DiagnosticItem {
        start: comment_start,
        end: comment_start + "注释".len(),
        severity: DiagnosticSeverity::Warning,
        code: Some("W001".into()),
        message: "non-ascii comment".into(),
    }];
    validate_diagnostics(text, &diags).unwrap();
    assert!(matches!(
        validate_diagnostics(
            text,
            &[DiagnosticItem {
                start: comment_start + 1, // mid UTF-8 char
                end: comment_start + "注释".len(),
                severity: DiagnosticSeverity::Error,
                code: None,
                message: "bad boundary".into(),
            }]
        ),
        Err(crate::Error::Result)
    ));

    let batch = ActionEditBatch {
        base_revision: 7,
        edits: vec![
            TextEdit {
                start: 3,
                end: 7,
                new_text: "entry".into(),
            },
            TextEdit {
                start: comment_start,
                end: comment_start + "注释".len(),
                new_text: "note".into(),
            },
        ],
    };
    let updated = apply_action_edits(text, 7, &batch).unwrap();
    assert_eq!(updated, "fn entry() {\n  // note\n}\n");

    // Stale base_revision rejected
    assert!(matches!(
        apply_action_edits(text, 8, &batch),
        Err(crate::Error::Conflict(_))
    ));
    // Overlapping edits rejected
    assert!(matches!(
        apply_action_edits(
            text,
            7,
            &ActionEditBatch {
                base_revision: 7,
                edits: vec![
                    TextEdit { start: 0, end: 5, new_text: "a".into() },
                    TextEdit { start: 4, end: 6, new_text: "b".into() },
                ],
            }
        ),
        Err(crate::Error::Result)
    ));
}

#[test]
fn fine_grained_capabilities_storage_workspace_http_and_escalation() {
    use crate::abi::{
        read_workspace_file_bounded, require_capability, require_http_capability,
        CAP_EDITOR_EDIT, CAP_EDITOR_READ, CAP_FS_WORKSPACE_READ, CAP_STORAGE_PLUGIN,
    };

    let dir = tempfile::tempdir().unwrap();
    let ws = dir.path().join("workspace");
    fs::create_dir_all(ws.join("src")).unwrap();
    fs::write(ws.join("src/lib.rs"), "pub fn ok() {}\n").unwrap();

    let src_root = dir.path().join("src");
    fs::create_dir_all(&src_root).unwrap();
    fs::write(src_root.join("rules.json"), "[]").unwrap();

    let decl_v1 = dir.path().join("v1.at");
    fs::write(
        &decl_v1,
        r#"{
  schema: "ape.plugin/v2"
  id: "acme.helper"
  version: "1.0.0"
  host: "autoedit"
  permissions: ["editor.read", "storage.plugin", "fs.workspace.read", "net.http:https://api.example.com/v1"]
  contributes: [{ id: "c1", point: "editor.diagnostics/v1", language: "rust", suffixes: [".rs"], payload: "resource", file: "rules.json" }]
}
"#,
    )
    .unwrap();
    let pkg_v1 = dir.path().join("helper-1.0.0.apepkg");
    crate::store::pack_apepkg(&decl_v1, &src_root, &pkg_v1).unwrap();

    let store = PackageStore::for_host(dir.path().join("store"), "autoedit").unwrap();
    let cat1 = store.apply(0, Command::Install(&pkg_v1)).unwrap();
    let granted = cat1.granted_permissions("acme.helper").unwrap();

    require_capability(granted, CAP_EDITOR_READ).unwrap();
    require_capability(granted, CAP_STORAGE_PLUGIN).unwrap();
    require_capability(granted, CAP_FS_WORKSPACE_READ).unwrap();
    assert!(matches!(
        require_capability(granted, CAP_EDITOR_EDIT),
        Err(crate::Error::Permission(_))
    ));

    require_http_capability(granted, "https://api.example.com/v1/lint").unwrap();
    assert!(matches!(
        require_http_capability(granted, "https://api.example.com.evil.com/v1/lint"),
        Err(crate::Error::Permission(_))
    ));

    let ws_bytes = read_workspace_file_bounded(granted, &ws, "src/lib.rs").unwrap();
    assert_eq!(ws_bytes, b"pub fn ok() {}\n");
    assert!(matches!(
        read_workspace_file_bounded(granted, &ws, "../secret.txt"),
        Err(crate::Error::Permission(_))
    ));

    let storage = store.plugin_storage("acme.helper", &cat1).unwrap();
    storage.set("theme", "dark").unwrap();
    assert_eq!(storage.get("theme").unwrap().as_deref(), Some("dark"));
    assert_eq!(storage.list_keys().unwrap(), vec!["theme".to_string()]);
    assert!(storage.remove("theme").unwrap());
    assert_eq!(storage.get("theme").unwrap(), None);

    // Other plugin without storage.plugin is isolated & denied
    let decl_other = dir.path().join("other.at");
    fs::write(
        &decl_other,
        r#"{
  schema: "ape.plugin/v2"
  id: "acme.other"
  version: "1.0.0"
  host: "autoedit"
  permissions: ["editor.read"]
  contributes: [{ id: "c1", point: "editor.diagnostics/v1", language: "toml", suffixes: [".toml"], payload: "resource", file: "rules.json" }]
}
"#,
    )
    .unwrap();
    let pkg_other = dir.path().join("other-1.0.0.apepkg");
    crate::store::pack_apepkg(&decl_other, &src_root, &pkg_other).unwrap();
    let cat2 = store.apply(cat1.revision(), Command::Install(&pkg_other)).unwrap();
    assert!(matches!(
        store.plugin_storage("acme.other", &cat2),
        Err(crate::Error::Permission(_))
    ));

    // Escalating to editor.edit suspends update in pending until ApproveUpdate
    let decl_v2 = dir.path().join("v2.at");
    fs::write(
        &decl_v2,
        r#"{
  schema: "ape.plugin/v2"
  id: "acme.helper"
  version: "2.0.0"
  host: "autoedit"
  permissions: ["editor.read", "editor.edit", "storage.plugin", "fs.workspace.read", "net.http:https://api.example.com/v1"]
  contributes: [{ id: "c1", point: "editor.diagnostics/v1", language: "rust", suffixes: [".rs"], payload: "resource", file: "rules.json" }]
}
"#,
    )
    .unwrap();
    let pkg_v2 = dir.path().join("helper-2.0.0.apepkg");
    crate::store::pack_apepkg(&decl_v2, &src_root, &pkg_v2).unwrap();
    let cat3 = store.apply(cat2.revision(), Command::Update(&pkg_v2)).unwrap();
    assert_eq!(cat3.active_version("acme.helper"), Some("1.0.0"));
    let cat4 = store
        .apply(cat3.revision(), Command::ApproveUpdate("acme.helper"))
        .unwrap();
    assert_eq!(cat4.active_version("acme.helper"), Some("2.0.0"));
    require_capability(
        cat4.granted_permissions("acme.helper").unwrap(),
        CAP_EDITOR_EDIT,
    )
    .unwrap();
}

#[cfg(feature = "av")]
#[test]
fn resident_session_preserves_state_across_safepoint_hotswap_and_releases_weak() {
    use crate::resident::{
        compile_resident_units, link_resident_snapshot, ResidentPluginSession, ResidentState,
    };
    use ace_av_core::av::ExecLimits;
    use ace_av_core::contract::{ExecOutcome, Value};

    // Manifest negative control: lifecycle: "resident" requires code.abc
    let dir = tempfile::tempdir().unwrap();
    let src_dir = dir.path().join("src");
    fs::create_dir_all(&src_dir).unwrap();
    fs::write(src_dir.join("rules.json"), "[]").unwrap();
    let bad_decl = dir.path().join("bad.at");
    fs::write(
        &bad_decl,
        r#"{
  schema: "ape.plugin/v2"
  id: "acme.res_bad"
  version: "1.0.0"
  lifecycle: "resident"
  permissions: ["editor.read"]
  contributes: [{ id: "c1", point: "editor.syntax/v1", suffixes: [".rs"], payload: "resource", file: "rules.json" }]
}
"#,
    )
    .unwrap();
    let bad_pkg = dir.path().join("bad.apepkg");
    assert!(matches!(
        crate::store::pack_apepkg(&bad_decl, &src_dir, &bad_pkg),
        Err(crate::Error::Permission(_))
    ));

    let v1_src = r#"fn step(acc int) int {
    return acc + 1
}

fn loop_step(i int, n int, acc int) int {
    if i >= n {
        return acc
    }
    return loop_step(i + 1, n, step(acc))
}

fn main() int {
    return loop_step(0, 10, 0)
}
"#;
    let v2_src = r#"fn step(acc int) int {
    return acc + 10
}

fn loop_step(i int, n int, acc int) int {
    if i >= n {
        return acc
    }
    return loop_step(i + 1, n, step(acc))
}

fn main() int {
    return loop_step(0, 10, 0)
}
"#;
    let units_v1 = compile_resident_units(v1_src, "d_main").unwrap();
    let units_v2 = compile_resident_units(v2_src, "d_main").unwrap();
    let snap1 = link_resident_snapshot(&units_v1, "d_main", 1).unwrap();
    let snap2 = link_resident_snapshot(&units_v2, "d_main", 2).unwrap();

    let mut session = ResidentPluginSession::start(
        "acme.res",
        snap1,
        ExecLimits {
            max_steps: 200_000,
            ..ExecLimits::default()
        },
        15,
    );
    let m1 = session.step_slice();
    assert_eq!(m1.state, ResidentState::Running);
    assert_eq!(m1.generation, 1);
    assert!(m1.total_fuel > 0);

    let swap = session.hotswap_at_safepoint(snap2).unwrap();
    assert!(swap.reached_boundary);
    assert_eq!(swap.generation, 2);

    while session.metrics().state == ResidentState::Running {
        session.step_slice();
    }
    let final_metrics = session.metrics();
    assert_eq!(final_metrics.state, ResidentState::Finished);
    assert_eq!(final_metrics.generation, 2);
    match session.outcome() {
        Some(ExecOutcome::Success {
            value: Value::I32(v),
            ..
        }) => {
            // Mix of v1 (+1) and v2 (+10) across the preserved loop without restart
            assert!(
                *v > 10 && *v <= 100,
                "expected preserved accumulator between 11 and 100, got {v}"
            );
        }
        other => panic!("unexpected outcome: {other:?}"),
    }

    session.release_retired_generations();
    assert_eq!(swap.retired_weak.strong_count(), 0);
    assert_eq!(session.live_old_weak_count(), 0);
}

#[cfg(feature = "av")]
#[test]
fn resident_session_fault_isolation_and_cancel_do_not_affect_siblings() {
    use crate::resident::{
        compile_resident_units, link_resident_snapshot, ResidentPluginSession, ResidentState,
    };
    use ace_av_core::av::ExecLimits;
    use ace_av_core::contract::{ExecOutcome, Value};

    let inf_src = r#"fn spin(x int) int {
    return spin(x + 1)
}

fn main() int {
    return spin(0)
}
"#;
    let good_src = r#"fn main() int {
    return 42
}
"#;
    let inf_units = compile_resident_units(inf_src, "d_main").unwrap();
    let good_units = compile_resident_units(good_src, "d_main").unwrap();
    let inf_snap = link_resident_snapshot(&inf_units, "d_main", 1).unwrap();
    let good_snap = link_resident_snapshot(&good_units, "d_main", 1).unwrap();

    let mut bad = ResidentPluginSession::start(
        "acme.bad",
        inf_snap.clone(),
        ExecLimits {
            max_steps: 200,
            ..ExecLimits::default()
        },
        40,
    );
    let mut good = ResidentPluginSession::start(
        "acme.good",
        good_snap,
        ExecLimits {
            max_steps: 10_000,
            ..ExecLimits::default()
        },
        40,
    );

    while bad.metrics().state == ResidentState::Running {
        bad.step_slice();
    }
    assert_eq!(bad.metrics().state, ResidentState::Faulted);
    assert!(bad
        .metrics()
        .last_fault
        .as_deref()
        .is_some_and(|s| s.contains("ape.budget")));

    while good.metrics().state == ResidentState::Running {
        good.step_slice();
    }
    assert_eq!(good.metrics().state, ResidentState::Finished);
    assert!(matches!(
        good.outcome(),
        Some(ExecOutcome::Success {
            value: Value::I32(42),
            ..
        })
    ));

    let mut cancelled = ResidentPluginSession::start(
        "acme.cancel",
        inf_snap,
        ExecLimits {
            max_steps: 50_000,
            ..ExecLimits::default()
        },
        25,
    );
    assert_eq!(cancelled.step_slice().state, ResidentState::Running);
    cancelled.cancel();
    let m = cancelled.step_slice();
    assert_eq!(m.state, ResidentState::Stopped);
    assert_eq!(m.last_fault.as_deref(), Some("ape.cancelled"));
}

#[test]
fn ui_panel_status_and_settings_form_derivation() {
    use crate::ui::{
        derive_settings_form, validate_and_persist_setting, validate_panel_descriptor,
        validate_status_item, PanelDescriptor, PanelLocation, StatusAlignment,
        StatusItemDescriptor, CAP_UI_RENDER, UI_PANEL_POINT, UI_SETTINGS_POINT, UI_STATUS_POINT,
    };

    let dir = tempfile::tempdir().unwrap();
    let src_dir = dir.path().join("src");
    fs::create_dir_all(&src_dir).unwrap();
    fs::write(
        src_dir.join("panel.json"),
        r#"{"id":"acme.explorer","title":"Explorer","location":"left","view":{"kind":"column","children":[{"kind":"text","value":"Files"},{"kind":"button","label":"Refresh","action":"acme.refresh"}]}}"#,
    )
    .unwrap();
    fs::write(
        src_dir.join("status.json"),
        r#"{"id":"acme.stat","text":"APE Ready","alignment":"right","priority":10}"#,
    )
    .unwrap();
    fs::write(src_dir.join("settings_ui.json"), "{}").unwrap();

    let decl = dir.path().join("plugin.at");
    fs::write(
        &decl,
        r#"{
  schema: "ape.plugin/v2"
  id: "acme.ui_ext"
  version: "1.0.0"
  host: "autoedit"
  permissions: ["ui.render", "storage.plugin"]
  activation_events: ["on_view:acme.explorer"]
  settings: {
    tab_size: { kind: "int", default: 4, min: 2, max: 8 }
    show_badge: { kind: "bool", default: true }
  }
  contributes: [
    { id: "panel", point: "ui.panel/v1", language: "auto", suffixes: [".at"], payload: "resource", file: "panel.json" },
    { id: "status", point: "ui.status/v1", language: "auto", suffixes: [".at"], payload: "resource", file: "status.json" },
    { id: "settings", point: "ui.settings/v1", language: "auto", suffixes: [".at"], payload: "resource", file: "settings_ui.json" }
  ]
}
"#,
    )
    .unwrap();
    let apkg = dir.path().join("acme.ui_ext.apepkg");
    crate::store::pack_apepkg(&decl, &src_dir, &apkg).unwrap();

    let store = PackageStore::for_host(dir.path().join("store"), "autoedit").unwrap();
    let reg = crate::ExtensionRegistry::autoedit_default();
    let cat = store
        .apply_with(0, Command::Install(&apkg), |pkg, _| {
            reg.verify_package("autoedit", pkg)
        })
        .unwrap();

    let panels = cat.select_all_for_point(UI_PANEL_POINT).unwrap();
    assert_eq!(panels.len(), 1);
    let panel_bytes = store.read_contribution_payload(panels[0].0, &panels[0].1).unwrap();
    let panel: PanelDescriptor = serde_json::from_slice(&panel_bytes).unwrap();
    assert_eq!(panel.location, PanelLocation::Left);
    let granted = cat.granted_permissions("acme.ui_ext").unwrap();
    assert!(granted.contains(CAP_UI_RENDER));
    validate_panel_descriptor(&panel, Some(granted)).unwrap();

    let statuses = cat.select_all_for_point(UI_STATUS_POINT).unwrap();
    assert_eq!(statuses.len(), 1);
    let status_bytes = store.read_contribution_payload(statuses[0].0, &statuses[0].1).unwrap();
    let status: StatusItemDescriptor = serde_json::from_slice(&status_bytes).unwrap();
    assert_eq!(status.alignment, StatusAlignment::Right);
    validate_status_item(&status, Some(granted)).unwrap();

    assert_eq!(cat.select_all_for_point(UI_SETTINGS_POINT).unwrap().len(), 1);
    let storage = store.plugin_storage("acme.ui_ext", &cat).unwrap();
    let spec = &panels[0].0.settings()["tab_size"];
    validate_and_persist_setting("tab_size", spec, &serde_json::json!(2), &storage).unwrap();
    assert!(matches!(
        validate_and_persist_setting("tab_size", spec, &serde_json::json!(99), &storage),
        Err(crate::Error::Resource(_))
    ));
    let form = derive_settings_form(panels[0].0.settings(), Some(&storage)).unwrap();
    let tab_field = form.iter().find(|f| f.key == "tab_size").unwrap();
    assert_eq!(tab_field.value, serde_json::json!(2));
}

#[test]
fn ui_negative_controls_missing_permission_and_unsafe_or_deep_view() {
    use crate::ui::{
        validate_panel_descriptor, validate_ui_node, PanelDescriptor, PanelLocation, UiNode,
        MAX_UI_DEPTH,
    };

    let panel = PanelDescriptor {
        id: "acme.bad".into(),
        title: "Bad".into(),
        location: PanelLocation::Bottom,
        icon: None,
        view: UiNode::Text {
            value: "ok".into(),
        },
    };
    let no_render: std::collections::BTreeSet<String> =
        ["editor.read".to_string()].into_iter().collect();
    assert!(matches!(
        validate_panel_descriptor(&panel, Some(&no_render)),
        Err(crate::Error::Permission(_))
    ));

    let unsafe_node = UiNode::Text {
        value: "<script>alert(1)</script>".into(),
    };
    assert!(matches!(
        validate_ui_node(&unsafe_node),
        Err(crate::Error::Resource(_))
    ));

    let mut deep = UiNode::Text {
        value: "leaf".into(),
    };
    for _ in 0..=MAX_UI_DEPTH {
        deep = UiNode::Column {
            children: vec![deep],
        };
    }
    assert!(matches!(
        validate_ui_node(&deep),
        Err(crate::Error::Budget(_))
    ));
}

#[test]
fn language_intelligence_completions_hover_edits_and_stale_rejection() {
    use crate::abi::TextEdit;
    use crate::lsp::{
        validate_intelligence_response, CompletionItem, HoverInfo, IntelligenceResponse,
        LANG_INTELLIGENCE_POINT, MAX_COMPLETIONS,
    };

    let dir = tempfile::tempdir().unwrap();
    let src_dir = dir.path().join("src");
    fs::create_dir_all(&src_dir).unwrap();
    fs::write(src_dir.join("intelligence.json"), "{}").unwrap();
    let decl = dir.path().join("plugin.at");
    fs::write(
        &decl,
        r#"{
  schema: "ape.plugin/v2"
  id: "acme.intel"
  version: "1.0.0"
  host: "autoedit"
  permissions: ["editor.read"]
  contributes: [
    { id: "intel", point: "language.intelligence/v1", language: "auto", suffixes: [".at"], payload: "resource", file: "intelligence.json" }
  ]
}
"#,
    )
    .unwrap();
    let apkg = dir.path().join("intel.apepkg");
    crate::store::pack_apepkg(&decl, &src_dir, &apkg).unwrap();
    let store = PackageStore::for_host(dir.path().join("store"), "autoedit").unwrap();
    let reg = crate::ExtensionRegistry::autoedit_default();
    let cat = store
        .apply_with(0, Command::Install(&apkg), |pkg, _| {
            reg.verify_package("autoedit", pkg)
        })
        .unwrap();
    assert_eq!(cat.select_all_for_point(LANG_INTELLIGENCE_POINT).unwrap().len(), 1);

    let text = "fn main() { // 注释\n}\n";
    let resp = IntelligenceResponse {
        base_revision: 5,
        completions: vec![CompletionItem {
            label: "println".into(),
            kind: "function".into(),
            detail: Some("print line".into()),
            insert_text: "println()".into(),
            sort_text: None,
        }],
        hover: Some(HoverInfo {
            contents: "fn main()".into(),
            start: Some(3),
            end: Some(7),
        }),
        edits: vec![TextEdit {
            start: 0,
            end: 2,
            new_text: "fn".into(),
        }],
    };
    validate_intelligence_response(text, 5, &resp).unwrap();
    assert!(matches!(
        validate_intelligence_response(text, 6, &resp),
        Err(crate::Error::Conflict(_))
    ));

    let mut too_many = resp.clone();
    too_many.completions = vec![resp.completions[0].clone(); MAX_COMPLETIONS + 1];
    assert!(matches!(
        validate_intelligence_response(text, 5, &too_many),
        Err(crate::Error::Budget(_))
    ));

    let bad_utf8 = IntelligenceResponse {
        base_revision: 5,
        completions: vec![],
        hover: Some(HoverInfo {
            contents: "x".into(),
            start: Some(text.find("注释").unwrap() + 1),
            end: Some(text.len()),
        }),
        edits: vec![],
    };
    assert!(matches!(
        validate_intelligence_response(text, 5, &bad_utf8),
        Err(crate::Error::Result)
    ));
}

#[test]
fn managed_lsp_stdio_jsonrpc_lifecycle_sha256_and_permission_controls() {
    use crate::lsp::{
        encode_lsp_frame, read_lsp_frame_bounded, validate_lsp_server_spec, LspServerSpec,
        ManagedLspProcess, CAP_PROCESS_LSP, MAX_LSP_FRAME_BYTES,
    };
    use std::io::Cursor;

    let dir = tempfile::tempdir().unwrap();
    let script_path = dir.path().join("mock_lsp.py");
    fs::write(
        &script_path,
        r#"import sys, json
while True:
    headers = {}
    while True:
        line = sys.stdin.buffer.readline()
        if not line:
            sys.exit(0)
        s = line.decode('utf-8').strip()
        if not s:
            break
        k, v = s.split(':', 1)
        headers[k.lower()] = v.strip()
    n = int(headers.get('content-length', '0'))
    body = sys.stdin.buffer.read(n)
    req = json.loads(body)
    if 'id' in req:
        resp = {'jsonrpc': '2.0', 'id': req['id'], 'result': {'method': req.get('method'), 'items': [{'label': 'auto_ok'}]}}
        raw = json.dumps(resp).encode('utf-8')
        sys.stdout.buffer.write(f'Content-Length: {len(raw)}\r\n\r\n'.encode('utf-8') + raw)
        sys.stdout.buffer.flush()
"#,
    )
    .unwrap();

    let spec = LspServerSpec {
        id: "acme.mock_lsp".into(),
        language: "auto".into(),
        command: PY.into(),
        args: vec![
            "-u".into(),
            script_path.to_string_lossy().into_owned(),
        ],
        binary_sha256: None,
        initialization_options: None,
    };

    // Missing process.lsp rejected
    let no_lsp: std::collections::BTreeSet<String> =
        ["editor.read".to_string()].into_iter().collect();
    assert!(matches!(
        validate_lsp_server_spec(&spec, Some(&no_lsp), Some(&[PY])),
        Err(crate::Error::Permission(_))
    ));

    // Shell injection & allowlist negative controls
    let mut bad_cmd = spec.clone();
    bad_cmd.command = "python;whoami".into();
    assert!(matches!(
        validate_lsp_server_spec(&bad_cmd, None, None),
        Err(crate::Error::Permission(_))
    ));
    let mut not_allowed = spec.clone();
    not_allowed.command = "rust-analyzer".into();
    assert!(matches!(
        validate_lsp_server_spec(&not_allowed, None, Some(&[PY])),
        Err(crate::Error::Permission(_))
    ));

    // Oversized frame rejected
    let oversized = format!("Content-Length: {}\r\n\r\n", MAX_LSP_FRAME_BYTES + 1);
    let mut cur = Cursor::new(oversized.as_bytes());
    assert!(matches!(
        read_lsp_frame_bounded(&mut cur),
        Err(crate::Error::Budget(_))
    ));
    let framed = encode_lsp_frame(br#"{"jsonrpc":"2.0"}"#).unwrap();
    let mut cur_ok = Cursor::new(framed);
    assert_eq!(read_lsp_frame_bounded(&mut cur_ok).unwrap(), br#"{"jsonrpc":"2.0"}"#);

    // Real child process stdio JSON-RPC lifecycle + SHA-256 mismatch check
    let perms: std::collections::BTreeSet<String> = [CAP_PROCESS_LSP.to_string()].into_iter().collect();
    let mut bad_sha = spec.clone();
    bad_sha.binary_sha256 = Some("0".repeat(64));
    let fake_bin = dir.path().join("fake.exe");
    fs::write(&fake_bin, b"not-matching").unwrap();
    assert!(matches!(
        ManagedLspProcess::spawn(&bad_sha, &perms, Some(&[PY]), Some(&fake_bin), dir.path()),
        Err(crate::Error::Integrity)
    ));

    let mut proc = ManagedLspProcess::spawn(&spec, &perms, Some(&[PY]), None, dir.path()).unwrap();
    assert!(proc.is_alive());
    let init = proc
        .request("initialize", serde_json::json!({"rootUri": "file:///ws"}))
        .unwrap();
    assert_eq!(init["result"]["method"], "initialize");
    proc.notify("textDocument/didOpen", serde_json::json!({"uri": "file:///ws/a.at"}))
        .unwrap();
    let comp = proc
        .request("textDocument/completion", serde_json::json!({}))
        .unwrap();
    assert_eq!(comp["result"]["items"][0]["label"], "auto_ok");
    proc.stop();
    assert!(!proc.is_alive());
}

#[test]
fn marketplace_tuf_lite_anti_downgrade_multi_source_and_sideload() {
    use crate::marketplace::{
        sideload_apepkg, sign_tuf_catalog, validate_marketplace_url,
        verify_and_advance_tuf_catalog, RemoteSource, SourceRegistry,
    };
    use crate::remote::RemoteEntry;
    use crate::{KeyPairFile, Payload};

    validate_marketplace_url("https://plugins.auto-lang.org/v1").unwrap();
    validate_marketplace_url("http://127.0.0.1:8080/ape").unwrap();
    assert!(matches!(
        validate_marketplace_url("http://untrusted.example.com/ape"),
        Err(crate::Error::Trust(_))
    ));

    let dir = tempfile::tempdir().unwrap();
    let kp_official = KeyPairFile::generate("official-k1").unwrap();
    let kp_mirror = KeyPairFile::generate("mirror-k1").unwrap();

    let mut reg = SourceRegistry::default();
    reg.upsert_source(RemoteSource {
        id: "official".into(),
        url: "https://plugins.auto-lang.org".into(),
        priority: 100,
        allow_override: false,
        root_key_id: kp_official.key_id.clone(),
        root_pubkey_hex: kp_official.public_key_hex.clone(),
    })
    .unwrap();
    reg.upsert_source(RemoteSource {
        id: "third_mirror".into(),
        url: "https://mirror.example.org".into(),
        priority: 10,
        allow_override: false,
        root_key_id: kp_mirror.key_id.clone(),
        root_pubkey_hex: kp_mirror.public_key_hex.clone(),
    })
    .unwrap();
    assert_eq!(reg.sources[0].id, "official");

    let entry = RemoteEntry {
        id: "acme.pkg".into(),
        version: "1.0.0".into(),
        point: "editor.syntax/v1".into(),
        language: "toml".into(),
        suffix: ".toml".into(),
        payload: Payload::Resource,
        publisher: Some("acme".into()),
        digest: "a".repeat(64),
        manifest_path: "plugin.atom".into(),
        payload_path: "syntax.json".into(),
    };

    let cat_v2 = sign_tuf_catalog("official", 2, 2_000_000_000, vec![entry.clone()], &kp_official).unwrap();
    verify_and_advance_tuf_catalog(&mut reg, &cat_v2, 1_700_000_000).unwrap();
    reg.save(dir.path()).unwrap();
    let reloaded = SourceRegistry::load(dir.path()).unwrap();
    assert_eq!(reloaded.watermarks.get("official"), Some(&2));

    // Downgrade replay rejected
    let cat_v1 = sign_tuf_catalog("official", 1, 2_000_000_000, vec![entry.clone()], &kp_official).unwrap();
    assert!(matches!(
        verify_and_advance_tuf_catalog(&mut reg, &cat_v1, 1_700_000_000),
        Err(crate::Error::Trust(_))
    ));

    // Expired catalog rejected
    let cat_exp = sign_tuf_catalog("official", 3, 1_600_000_000, vec![entry.clone()], &kp_official).unwrap();
    assert!(matches!(
        verify_and_advance_tuf_catalog(&mut reg, &cat_exp, 1_700_000_000),
        Err(crate::Error::Trust(_))
    ));

    // Tampered signature rejected
    let mut cat_bad_sig = cat_v2.clone();
    cat_bad_sig.catalog_version = 4;
    assert!(matches!(
        verify_and_advance_tuf_catalog(&mut reg, &cat_bad_sig, 1_700_000_000),
        Err(crate::Error::Trust(_))
    ));

    // Cross-source hijack rejected
    let hijack = sign_tuf_catalog("third_mirror", 1, 2_000_000_000, vec![entry], &kp_mirror).unwrap();
    assert!(matches!(
        verify_and_advance_tuf_catalog(&mut reg, &hijack, 1_700_000_000),
        Err(crate::Error::Conflict(_))
    ));

    // Offline .apepkg sideload
    let src_dir = dir.path().join("src");
    fs::create_dir_all(&src_dir).unwrap();
    fs::write(src_dir.join("rules.json"), r#"[{"word":"ok","category":"keyword"}]"#).unwrap();
    let decl = dir.path().join("side.at");
    fs::write(
        &decl,
        r#"{
  schema: "ape.plugin/v2"
  id: "acme.sideload"
  version: "1.0.0"
  host: "autoedit"
  contributes: [{ id: "syn", point: "editor.syntax/v1", language: "auto", suffixes: [".xyz"], payload: "resource", file: "rules.json" }]
}
"#,
    )
    .unwrap();
    let apkg = dir.path().join("side.apepkg");
    crate::store::pack_apepkg(&decl, &src_dir, &apkg).unwrap();
    let store = PackageStore::for_host(dir.path().join("store"), "autoedit").unwrap();
    let cat = sideload_apepkg(&store, 0, &apkg, |_, _| Ok(())).unwrap();
    assert_eq!(cat.active_version("acme.sideload"), Some("1.0.0"));
}

#[test]
fn dev_toolchain_init_test_pack_publish_and_dev_sandbox_reload() {
    use crate::dev::{
        dev_reload_once, init_plugin_project, publish_plugin_to_tuf_catalog, test_plugin_project,
        DevTemplate,
    };
    use crate::host_sdk::ApeHostSdk;
    use crate::KeyPairFile;

    let dir = tempfile::TempDir::new().unwrap();
    for (idx, tpl) in [
        DevTemplate::Syntax,
        DevTemplate::Outline,
        DevTemplate::Command,
        DevTemplate::UiPanel,
        DevTemplate::Lsp,
        DevTemplate::DiffFilter,
        DevTemplate::DiffProvider,
        DevTemplate::EditorTab,
        DevTemplate::ProcessTask,
    ]
    .into_iter()
    .enumerate()
    {
        let pdir = dir.path().join(format!("proj-{idx}"));
        let id = format!("acme.tpl{idx}");
        init_plugin_project(&pdir, &id, tpl).unwrap();
        let report = test_plugin_project(&pdir).unwrap();
        assert!(report.manifest_ok);
        assert!(report.permission_guard_ok);
        assert!(report.utf8_budget_ok);
        assert!(report.apepkg_roundtrip_ok);
    }

    // Command template publish + third-host install
    let cmd_proj = dir.path().join("proj-2");
    let pair = KeyPairFile::generate("pub-k1").unwrap();
    let pub_dir = dir.path().join("tuf-out");
    let published = publish_plugin_to_tuf_catalog(
        &cmd_proj,
        &pair,
        "acme-dev",
        "local-dev",
        &pub_dir,
        1,
        4_000_000_000,
    )
    .unwrap();
    assert!(published.pkg_path.exists());
    assert!(published.catalog_path.exists());

    let host_root = dir.path().join("automan-root");
    let sdk = ApeHostSdk::for_automan(&host_root).unwrap();
    sdk.store()
        .update_trust(|cfg| cfg.add_publisher_key("acme-dev", "pub-k1", &pair.public_key_hex))
        .unwrap();
    let cat = sdk.sideload(&published.pkg_path).unwrap();
    assert_eq!(cat.active_version("acme.tpl2"), Some("0.1.0"));

    // Dev sandbox reload: v1 -> v2 -> broken v3 preserves v2 -> fixed v4 recovers,
    // without touching production trust.json.
    let sandbox_root = dir.path().join("sandbox-host");
    let r1 = dev_reload_once(&cmd_proj, &sandbox_root).unwrap();
    assert!(r1.reloaded);
    assert!(r1.state.dev_mode);
    assert_eq!(r1.state.badge, "[DEV]");
    assert_eq!(r1.state.generation, 1);

    let pac_v2 = fs::read_to_string(cmd_proj.join("pac.at"))
        .unwrap()
        .replace("0.1.0", "0.2.0");
    fs::write(cmd_proj.join("pac.at"), pac_v2).unwrap();
    let r2 = dev_reload_once(&cmd_proj, &sandbox_root).unwrap();
    assert!(r2.reloaded);
    assert_eq!(r2.state.active_version, "0.2.0");
    assert_eq!(r2.state.generation, 2);

    fs::write(cmd_proj.join("plugin.at"), "fn broken() {\n SYNTAX_ERROR\n").unwrap();
    let r3 = dev_reload_once(&cmd_proj, &sandbox_root).unwrap();
    assert!(!r3.reloaded);
    assert!(r3.preserved_previous);
    assert_eq!(r3.state.active_version, "0.2.0");
    assert_eq!(r3.state.generation, 2);
    assert!(r3.diagnostic.is_some());

    fs::write(
        cmd_proj.join("plugin.at"),
        "fn run_command(arg str) str {\n    return \"fixed\"\n}\n",
    )
    .unwrap();
    let r4 = dev_reload_once(&cmd_proj, &sandbox_root).unwrap();
    assert!(r4.reloaded);
    assert_eq!(r4.state.generation, 3);
    assert!(r4.diagnostic.is_none());
    assert!(!sandbox_root.join("trust.json").exists());
}

#[test]
fn third_host_sdk_automan_isolation_and_reuse() {
    use crate::dev::{init_plugin_project, DevTemplate};
    use crate::host_sdk::{ApeHostSdk, TOOL_COMMAND_POINT};

    let dir = tempfile::TempDir::new().unwrap();
    let automan_root = dir.path().join("automan-host");
    let autoedit_root = dir.path().join("autoedit-host");

    let mut sdk = ApeHostSdk::for_automan(&automan_root).unwrap();
    let cmd_proj = dir.path().join("cmd-plugin");
    init_plugin_project(&cmd_proj, "acme.cli", DevTemplate::Command).unwrap();
    let apkg = dir.path().join("acme.cli.apepkg");
    crate::store::pack_apepkg(&cmd_proj.join("pac.at"), &cmd_proj.join("payload"), &apkg).unwrap();

    sdk.sideload(&apkg).unwrap();
    let selected = sdk.select_contribution(TOOL_COMMAND_POINT, ".any").unwrap();
    assert!(selected.is_some());

    sdk.record_invocation("acme.cli", 120, None);
    let snap = sdk.metrics_snapshot().unwrap();
    assert_eq!(snap.host_id, "automan");
    assert_eq!(snap.metrics["acme.cli"].invocations, 1);
    assert_eq!(snap.metrics["acme.cli"].total_fuel, 120);

    // Reject AutoEdit-only syntax plugin on automan host
    let syn_proj = dir.path().join("syn-plugin");
    init_plugin_project(&syn_proj, "acme.syn", DevTemplate::Syntax).unwrap();
    let syn_apkg = dir.path().join("acme.syn.apepkg");
    crate::store::pack_apepkg(&syn_proj.join("pac.at"), &syn_proj.join("payload"), &syn_apkg)
        .unwrap();
    assert!(sdk.sideload(&syn_apkg).is_err());

    // Revoke & uninstall cleanly without touching AutoEdit root
    sdk.revoke("acme.cli").unwrap();
    assert!(sdk.select_contribution(TOOL_COMMAND_POINT, ".any").is_err());
    sdk.uninstall("acme.cli").unwrap();
    assert!(!autoedit_root.exists());
}

/// Register a host registry exposing only the `harness.tool/v1` point with an
/// `abc` payload whitelist (the shape the harness host uses).
#[cfg(feature = "av")]
fn harness_tool_registry() -> crate::ExtensionRegistry {
    let mut reg = crate::ExtensionRegistry::new();
    reg.register(crate::ExtensionPointDescriptor {
        id: crate::host_sdk::HARNESS_TOOL_POINT.into(),
        host_id: "harness-probe".into(),
        allowed_payloads: vec![crate::Payload::Abc],
    })
    .unwrap();
    reg
}

/// Write a minimal `ape.plugin/v2` manifest plus ABC payload for one harness
/// tool package and pack it into an `.apepkg` archive.
#[cfg(feature = "av")]
fn pack_harness_tool_pkg(root: &Path, pkg_id: &str, selector: &str, abc: &[u8]) -> PathBuf {
    let proj = root.join(pkg_id);
    fs::create_dir_all(proj.join("payload")).unwrap();
    fs::write(
        proj.join("pac.at"),
        format!(
            "{{\n  schema: \"ape.plugin/v2\"\n  id: \"{pkg_id}\"\n  version: \"1.0.0\"\n  contributes: [\n    {{ id: \"probe\", point: \"harness.tool/v1\", suffixes: [\"{selector}\"], payload: \"abc\", file: \"probe.abc\" }}\n  ]\n}}\n"
        ),
    )
    .unwrap();
    fs::write(proj.join("payload").join("probe.abc"), abc).unwrap();
    let out = root.join(format!("{pkg_id}.apepkg"));
    crate::store::pack_apepkg(&proj.join("pac.at"), &proj.join("payload"), &out).unwrap();
    out
}

#[cfg(feature = "av")]
#[test]
fn harness_tool_point_pack_sideload_revoke_authorize_and_reopen() {
    use crate::host_sdk::{ApeHostSdk, HARNESS_TOOL_POINT};
    use sha2::{Digest, Sha256};

    let dir = tempfile::tempdir().unwrap();
    let host_root = dir.path().join("harness-host");
    let mut sdk = ApeHostSdk::open("harness-probe", &host_root, harness_tool_registry()).unwrap();

    // Two distinct `str -> str` ABC payloads from the public av compiler entry
    // (the same fixture shape the downstream harness probe compiles).
    let src_a = "fn main(input str) str { return \"{\\\"text\\\":\\\"M1-A\\\"}\" }";
    let src_b = "fn main(input str) str { return \"{\\\"text\\\":\\\"M1-B\\\"}\" }";
    let abc_a = crate::av::compile_text_str_abc(src_a.as_bytes()).unwrap();
    let abc_b = crate::av::compile_text_str_abc(src_b.as_bytes()).unwrap();
    assert_ne!(abc_a, abc_b);
    let sha = |bytes: &[u8]| format!("{:x}", Sha256::digest(bytes));

    let pkg_a_path = pack_harness_tool_pkg(dir.path(), "musk-probe-a", ".musk-probe-a", &abc_a);
    let pkg_b_path = pack_harness_tool_pkg(dir.path(), "musk-probe-b", ".musk-probe-b", &abc_b);
    sdk.sideload(&pkg_a_path).unwrap();
    sdk.sideload(&pkg_b_path).unwrap();

    // Select by point + each package's own selector: right package id,
    // contribution, digest, payload bytes and fresh-install generation order.
    let (pkg_a, contrib_a, gen_a) = sdk
        .select_contribution(HARNESS_TOOL_POINT, ".musk-probe-a")
        .unwrap()
        .unwrap();
    assert_eq!(pkg_a.id(), "musk-probe-a");
    assert_eq!(contrib_a.id, "probe");
    assert_eq!(contrib_a.point, HARNESS_TOOL_POINT);
    assert_eq!(contrib_a.digest, sha(&abc_a));
    assert_eq!(gen_a, 1);
    assert_eq!(
        sdk.store()
            .read_contribution_payload(&pkg_a, &contrib_a)
            .unwrap(),
        abc_a
    );

    let (pkg_b, contrib_b, gen_b) = sdk
        .select_contribution(HARNESS_TOOL_POINT, ".musk-probe-b")
        .unwrap()
        .unwrap();
    assert_eq!(pkg_b.id(), "musk-probe-b");
    assert_eq!(contrib_b.digest, sha(&abc_b));
    assert_eq!(gen_b, 2);
    assert_eq!(
        sdk.store()
            .read_contribution_payload(&pkg_b, &contrib_b)
            .unwrap(),
        abc_b
    );

    // Revoke A: retrieval reports the permission rejection while B is untouched.
    sdk.revoke("musk-probe-a").unwrap();
    let revoked = sdk
        .select_contribution(HARNESS_TOOL_POINT, ".musk-probe-a")
        .unwrap_err();
    assert!(
        matches!(revoked, crate::Error::Permission(_)),
        "expected Permission, got {revoked:?}"
    );
    assert!(sdk
        .select_contribution(HARNESS_TOOL_POINT, ".musk-probe-b")
        .is_ok());

    // Re-authorize A, then reopen the same host root: both stay distinguishable.
    sdk.authorize("musk-probe-a").unwrap();
    assert!(sdk
        .select_contribution(HARNESS_TOOL_POINT, ".musk-probe-a")
        .unwrap()
        .is_some());
    let reopened = ApeHostSdk::open("harness-probe", &host_root, harness_tool_registry()).unwrap();
    assert_eq!(
        reopened
            .select_contribution(HARNESS_TOOL_POINT, ".musk-probe-a")
            .unwrap()
            .unwrap()
            .0
            .id(),
        "musk-probe-a"
    );
    assert_eq!(
        reopened
            .select_contribution(HARNESS_TOOL_POINT, ".musk-probe-b")
            .unwrap()
            .unwrap()
            .0
            .id(),
        "musk-probe-b"
    );
}

#[test]
fn harness_tool_unknown_point_still_rejected_with_compatibility() {
    let dir = tempfile::tempdir().unwrap();
    let payload = dir.path().join("payload");
    fs::create_dir_all(&payload).unwrap();
    // Bytes are irrelevant: an unlisted point fails at declaration
    // verification, before candidate admission ever reads the payload.
    fs::write(payload.join("probe.abc"), b"placeholder").unwrap();
    for point in ["harness.tool/v9", "editor.syntax/v9"] {
        let decl = dir.path().join("pac.at");
        fs::write(
            &decl,
            format!(
                "{{\n  schema: \"ape.plugin/v2\"\n  id: \"musk-probe-x\"\n  version: \"1.0.0\"\n  contributes: [\n    {{ id: \"probe\", point: \"{point}\", suffixes: [\".musk-probe-x\"], payload: \"abc\", file: \"probe.abc\" }}\n  ]\n}}\n"
            ),
        )
        .unwrap();
        let err = crate::store::pack_apepkg(
            &decl,
            &payload,
            &dir.path().join("out.apepkg"),
        )
        .unwrap_err();
        match &err {
            crate::Error::Compatibility(reported) => assert_eq!(reported, point),
            other => panic!("point {point}: expected Compatibility, got {other:?}"),
        }
    }
}

fn der_tlv(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    let len = content.len();
    if len < 128 {
        out.push(len as u8);
    } else if len < 256 {
        out.push(0x81);
        out.push(len as u8);
    } else {
        out.push(0x82);
        out.push((len >> 8) as u8);
        out.push((len & 0xff) as u8);
    }
    out.extend_from_slice(content);
    out
}

fn generate_loopback_ed25519_cert() -> (
    rustls_pki_types::CertificateDer<'static>,
    rustls_pki_types::PrivateKeyDer<'static>,
) {
    use ring::signature::{Ed25519KeyPair, KeyPair};
    let rng = ring::rand::SystemRandom::new();
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
    let keypair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
    let pub_bytes = keypair.public_key().as_ref();

    // OID 1.3.101.112 (Ed25519)
    let ed_alg = der_tlv(0x30, &[0x06, 0x03, 0x2b, 0x65, 0x70]);
    // CN=localhost
    let atv = der_tlv(
        0x30,
        &[
            &[0x06, 0x03, 0x55, 0x04, 0x03][..],
            &der_tlv(0x0c, b"localhost"),
        ]
        .concat(),
    );
    let name = der_tlv(0x30, &der_tlv(0x31, &atv));
    // Validity: 2020-01-01 .. 2040-01-01
    let validity = der_tlv(
        0x30,
        &[
            der_tlv(0x17, b"200101000000Z"),
            der_tlv(0x17, b"400101000000Z"),
        ]
        .concat(),
    );
    // SPKI
    let mut pub_bits = vec![0x00];
    pub_bits.extend_from_slice(pub_bytes);
    let spki = der_tlv(0x30, &[ed_alg.as_slice(), &der_tlv(0x03, &pub_bits)].concat());

    // Extensions: SAN(DNS:localhost, IP:127.0.0.1) for end-entity self-signed root cert
    let san_val = der_tlv(
        0x30,
        &[
            der_tlv(0x82, b"localhost"),
            der_tlv(0x87, &[127, 0, 0, 1]),
        ]
        .concat(),
    );
    let san_ext = der_tlv(
        0x30,
        &[
            &[0x06, 0x03, 0x55, 0x1d, 0x11][..], // OID 2.5.29.17
            &der_tlv(0x04, &san_val),
        ]
        .concat(),
    );
    let exts = der_tlv(0xa3, &der_tlv(0x30, &san_ext));

    let tbs = der_tlv(
        0x30,
        &[
            der_tlv(0xa0, &der_tlv(0x02, &[2])), // v3
            der_tlv(0x02, &[1]),                 // serial=1
            ed_alg.clone(),
            name.clone(),
            validity,
            name,
            spki,
            exts,
        ]
        .concat(),
    );
    let sig = keypair.sign(&tbs);
    let mut sig_bits = vec![0x00];
    sig_bits.extend_from_slice(sig.as_ref());
    let cert_der = der_tlv(
        0x30,
        &[tbs, ed_alg, der_tlv(0x03, &sig_bits)].concat(),
    );
    (
        rustls_pki_types::CertificateDer::from(cert_der),
        rustls_pki_types::PrivateKeyDer::Pkcs8(
            rustls_pki_types::PrivatePkcs8KeyDer::from(pkcs8.as_ref().to_vec()),
        ),
    )
}

#[test]
fn https_tls_tuf_catalog_real_handshake_and_untrusted_ca_rejection() {
    use crate::dev::{init_plugin_project, publish_plugin_to_tuf_catalog, DevTemplate};
    use crate::marketplace::{
        fetch_and_verify_tuf_catalog_with_roots, install_from_tuf_source_with_roots,
        RemoteSource, SourceRegistry,
    };
    use crate::KeyPairFile;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::Arc;

    let dir = tempfile::TempDir::new().unwrap();
    let proj = dir.path().join("cmd-proj");
    init_plugin_project(&proj, "acme.https", DevTemplate::Command).unwrap();
    let pair = KeyPairFile::generate("https-k1").unwrap();
    let pub_dir = dir.path().join("pub");
    let published = publish_plugin_to_tuf_catalog(
        &proj,
        &pair,
        "acme-pub",
        "https-src",
        &pub_dir,
        2,
        4_000_000_000,
    )
    .unwrap();
    let pkg_bytes = fs::read(&published.pkg_path).unwrap();

    let (cert_der, key_der) = generate_loopback_ed25519_cert();
    let mut roots = rustls::RootCertStore::empty();
    roots.add(cert_der.clone()).unwrap();

    let server_cfg = Arc::new(
        rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert_der], key_der)
        .unwrap(),
    );

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let base_url = format!("https://127.0.0.1:{port}");

    // Rewrite catalog entry URL to point to our HTTPS loopback server
    let mut signed_cat: crate::SignedRemoteCatalog =
        serde_json::from_slice(&fs::read(&published.catalog_path).unwrap()).unwrap();
    signed_cat.entries[0].manifest_path = format!("{base_url}/pkg.apepkg");
    signed_cat.entries[0].payload_path = format!("{base_url}/pkg.apepkg");
    // Re-sign catalog after URL rewrite
    let signed_cat = crate::sign_tuf_catalog(
        "https-src",
        2,
        4_000_000_000,
        signed_cat.entries,
        &pair,
    )
    .unwrap();
    let cat_bytes = serde_json::to_vec(&signed_cat).unwrap();
    let downgrade_cat = crate::sign_tuf_catalog(
        "https-src",
        1,
        4_000_000_000,
        signed_cat.entries.clone(),
        &pair,
    )
    .unwrap();
    let downgrade_bytes = serde_json::to_vec(&downgrade_cat).unwrap();

    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop_srv = stop.clone();
    let srv = std::thread::spawn(move || {
        listener.set_nonblocking(true).unwrap();
        while !stop_srv.load(std::sync::atomic::Ordering::Relaxed) {
            match listener.accept() {
                Ok((mut tcp, _)) => {
                    let _ = tcp.set_nonblocking(false);
                    let mut conn = rustls::ServerConnection::new(server_cfg.clone()).unwrap();
                    let mut tls = rustls::Stream::new(&mut conn, &mut tcp);
                    let mut buf = [0u8; 2048];
                    if let Ok(n) = tls.read(&mut buf) {
                        let req = String::from_utf8_lossy(&buf[..n]);
                        let path = req
                            .lines()
                            .next()
                            .and_then(|l| l.split_whitespace().nth(1))
                            .unwrap_or("/");
                        let (status, body): (&str, &[u8]) = if path == "/tuf-catalog.json" {
                            ("200 OK", &cat_bytes)
                        } else if path == "/downgrade.json" {
                            ("200 OK", &downgrade_bytes)
                        } else if path == "/pkg.apepkg" {
                            ("200 OK", &pkg_bytes)
                        } else if path == "/redirect" {
                            ("302 Found", b"")
                        } else {
                            ("404 Not Found", b"")
                        };
                        let header = if status.starts_with("302") {
                            format!(
                                "HTTP/1.1 {status}\r\nLocation: {base_url}/pkg.apepkg\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                            )
                        } else {
                            format!(
                                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                body.len()
                            )
                        };
                        let _ = tls.write_all(header.as_bytes());
                        let _ = tls.write_all(body);
                        let _ = tls.flush();
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });

    let mut reg = SourceRegistry {
        schema: "ape.sources/v1".into(),
        sources: vec![RemoteSource {
            id: "https-src".into(),
            url: format!("https://127.0.0.1:{port}"),
            priority: 1,
            allow_override: false,
            root_key_id: "https-k1".into(),
            root_pubkey_hex: pair.public_key_hex.clone(),
        }],
        ..Default::default()
    };

    // 1. Untrusted/empty roots must fail TLS handshake
    let empty_roots = rustls::RootCertStore::empty();
    let untrusted = fetch_and_verify_tuf_catalog_with_roots(
        &mut reg,
        "https-src",
        &format!("https://127.0.0.1:{port}/tuf-catalog.json"),
        1_700_000_000,
        Some(&empty_roots),
    );
    assert!(untrusted.is_err());

    // 2. Valid root CA downloads & installs over real HTTPS + TLS
    let store = PackageStore::for_host(dir.path().join("automan-store"), "automan").unwrap();
    store
        .update_trust(|cfg| cfg.add_publisher_key("acme-pub", "https-k1", &pair.public_key_hex))
        .unwrap();
    let cat = install_from_tuf_source_with_roots(
        &store,
        &mut reg,
        "https-src",
        &format!("https://127.0.0.1:{port}/tuf-catalog.json"),
        "acme.https",
        "0.1.0",
        1_700_000_000,
        Some(&roots),
        |_, _| Ok(()),
    )
    .unwrap();
    assert_eq!(cat.active_version("acme.https"), Some("0.1.0"));
    assert_eq!(reg.watermarks.get("https-src").copied(), Some(2));

    // 3. Downgrade catalog over HTTPS rejected
    let downgrade = fetch_and_verify_tuf_catalog_with_roots(
        &mut reg,
        "https-src",
        &format!("https://127.0.0.1:{port}/downgrade.json"),
        1_700_000_000,
        Some(&roots),
    );
    assert!(downgrade.is_err());
    assert_eq!(reg.watermarks.get("https-src").copied(), Some(2));

    // 4. 302 redirect over HTTPS refused
    let redir = crate::remote::http_get_bounded_with_roots(
        &format!("https://127.0.0.1:{port}/redirect"),
        1024,
        Some(&roots),
    );
    assert!(redir.is_err());

    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let _ = srv.join();
}


#[test]
fn diff_filter_resource_admission_and_limits() {
    use crate::store::pack_apepkg;
    use crate::{
        parse_diff_filter_resource, DIFF_FILTER_POINT, MAX_DIFF_FILTER_REGEX_BYTES,
        MAX_DIFF_FILTER_RESOURCE_BYTES, MAX_DIFF_FILTER_RULES,
    };

    let valid = serde_json::json!({
        "schema": "ape.diff-filter/v1",
        "rules": [
            { "id": "ws-trim", "kind": "ignore_leading_trailing_ws" },
            { "id": "comments", "kind": "line_comment_prefixes", "prefixes": ["//", "#"] },
            { "id": "iso-ts", "kind": "unimportant_regex", "pattern": r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z" }
        ]
    });
    let valid_bytes = serde_json::to_vec(&valid).unwrap();
    assert_eq!(
        parse_diff_filter_resource(&valid_bytes).unwrap().rules.len(),
        3
    );

    // > 8 KiB but <= 16 KiB must succeed for diff.filter/v1.
    let mut padded = valid_bytes.clone();
    padded.resize(12 * 1024, b' ');
    assert!(parse_diff_filter_resource(&padded).is_ok());

    // > 16 KiB rejected with Error::Budget.
    let mut over_16k = valid_bytes.clone();
    over_16k.resize(MAX_DIFF_FILTER_RESOURCE_BYTES + 1, b' ');
    assert!(matches!(
        parse_diff_filter_resource(&over_16k),
        Err(crate::Error::Budget("diff filter bytes"))
    ));

    // > 64 rules rejected.
    let too_many_rules: Vec<_> = (0..=MAX_DIFF_FILTER_RULES)
        .map(|i| serde_json::json!({ "id": format!("r{i}"), "kind": "ignore_all_ws" }))
        .collect();
    let over_rules = serde_json::to_vec(&serde_json::json!({
        "schema": "ape.diff-filter/v1",
        "rules": too_many_rules
    }))
    .unwrap();
    assert!(matches!(
        parse_diff_filter_resource(&over_rules),
        Err(crate::Error::Budget("diff filter rules"))
    ));

    // Regex pattern > 256 B rejected.
    let over_regex = serde_json::to_vec(&serde_json::json!({
        "schema": "ape.diff-filter/v1",
        "rules": [{ "id": "big", "kind": "unimportant_regex", "pattern": "a".repeat(MAX_DIFF_FILTER_REGEX_BYTES + 1) }]
    }))
    .unwrap();
    assert!(matches!(
        parse_diff_filter_resource(&over_regex),
        Err(crate::Error::Budget("diff filter regex bytes"))
    ));

    // Invalid regex rejected with Error::Resource.
    let bad_regex = serde_json::to_vec(&serde_json::json!({
        "schema": "ape.diff-filter/v1",
        "rules": [{ "id": "bad", "kind": "unimportant_regex", "pattern": "([a-z" }]
    }))
    .unwrap();
    assert!(matches!(
        parse_diff_filter_resource(&bad_regex),
        Err(crate::Error::Resource(_))
    ));

    // PackageStore admission for > 8 KiB <= 16 KiB diff.filter/v1 .apepkg + fs.* rejection.
    let dir = tempfile::tempdir().unwrap();
    let src_dir = dir.path().join("pkg_src");
    fs::create_dir_all(&src_dir).unwrap();
    fs::write(src_dir.join("diff_filter.json"), &padded).unwrap();
    fs::write(
        src_dir.join("plugin.at"),
        format!(
            r#"{{
                schema: "ape.plugin/v2"
                id: "acme.diff-filters"
                version: "1.0.0"
                host: "autoedit"
                contributes: [{{
                    id: "auto-comments"
                    point: "{DIFF_FILTER_POINT}"
                    language: "auto"
                    suffixes: [".at"]
                    payload: "resource"
                    file: "diff_filter.json"
                }}]
                activation_events: ["on_suffix:.at"]
            }}"#
        ),
    )
    .unwrap();
    let apkg = dir.path().join("filters.apepkg");
    pack_apepkg(&src_dir.join("plugin.at"), &src_dir, &apkg).unwrap();
    let store = PackageStore::for_host(dir.path().join("store"), "autoedit").unwrap();
    let cat = store.apply(0, Command::Install(&apkg)).unwrap();
    assert_eq!(cat.select_all_for_point(DIFF_FILTER_POINT).unwrap().len(), 1);

    // Forbid fs.workspace.read on diff.filter/v1.
    fs::write(
        src_dir.join("bad_perm.at"),
        format!(
            r#"{{
                schema: "ape.plugin/v2"
                id: "acme.bad-filter"
                version: "1.0.0"
                host: "autoedit"
                permissions: ["fs.workspace.read"]
                contributes: [{{
                    id: "auto-comments"
                    point: "{DIFF_FILTER_POINT}"
                    language: "auto"
                    suffixes: [".at"]
                    payload: "resource"
                    file: "diff_filter.json"
                }}]
            }}"#
        ),
    )
    .unwrap();
    let bad_apkg = dir.path().join("bad.apepkg");
    assert!(matches!(
        pack_apepkg(&src_dir.join("bad_perm.at"), &src_dir, &bad_apkg),
        Err(crate::Error::Permission(_))
    ));
}

#[test]
fn diff_provider_manifest_permissions_and_output_validation() {
    use crate::{
        validate_diff_permissions, validate_diff_provider_output, DiffProviderOutput,
        ExtensionRegistry, Payload, DIFF_PROVIDER_POINT, MAX_DIFF_PROVIDER_LINES,
    };

    let reg = ExtensionRegistry::autoedit_default();
    assert!(reg.get(DIFF_PROVIDER_POINT).is_some());

    // Resource payload rejected for diff.provider/v1.
    assert!(matches!(
        validate_diff_permissions(DIFF_PROVIDER_POINT, Payload::Resource, &[]),
        Err(crate::Error::Compatibility(_))
    ));
    // Abc without code.abc rejected.
    assert!(matches!(
        validate_diff_permissions(DIFF_PROVIDER_POINT, Payload::Abc, &[]),
        Err(crate::Error::Permission(_))
    ));
    // fs.* or net.* rejected even with code.abc.
    assert!(matches!(
        validate_diff_permissions(
            DIFF_PROVIDER_POINT,
            Payload::Abc,
            &["code.abc".into(), "fs.workspace.read".into()]
        ),
        Err(crate::Error::Permission(_))
    ));
    assert!(matches!(
        validate_diff_permissions(
            DIFF_PROVIDER_POINT,
            Payload::Abc,
            &["code.abc".into(), "net.http:https://example.com".into()]
        ),
        Err(crate::Error::Permission(_))
    ));
    assert!(validate_diff_permissions(DIFF_PROVIDER_POINT, Payload::Abc, &["code.abc".into()]).is_ok());

    // Output validation: orig_line length mismatch -> Error::Result.
    let mismatch = DiffProviderOutput::CanonicalLines {
        lines_a: vec!["a".into(), "b".into()],
        lines_b: vec!["a".into()],
        orig_line_a: vec![1],
        orig_line_b: vec![1],
        unimportant_lines_a: vec![],
        unimportant_lines_b: vec![],
        diagnostics: vec![],
    };
    assert!(matches!(
        validate_diff_provider_output(&mismatch),
        Err(crate::Error::Result)
    ));

    // Output validation: lines > MAX_DIFF_PROVIDER_LINES -> Error::Budget.
    let too_many_lines = DiffProviderOutput::CanonicalLines {
        lines_a: vec!["x".into(); MAX_DIFF_PROVIDER_LINES + 1],
        lines_b: vec![],
        orig_line_a: vec![1; MAX_DIFF_PROVIDER_LINES + 1],
        orig_line_b: vec![],
        unimportant_lines_a: vec![],
        unimportant_lines_b: vec![],
        diagnostics: vec![],
    };
    assert!(matches!(
        validate_diff_provider_output(&too_many_lines),
        Err(crate::Error::Budget("diff provider lines"))
    ));

    // Output validation: typed StructuredTable (Wave VI-A2) rejects empty columns and accepts valid rows.
    let invalid_table = DiffProviderOutput::StructuredTable {
        columns: vec![],
        rows: vec![],
        diagnostics: vec![],
    };
    assert!(matches!(
        validate_diff_provider_output(&invalid_table),
        Err(crate::Error::Result)
    ));
    let valid_table = DiffProviderOutput::StructuredTable {
        columns: vec![
            crate::TableColumn {
                id: "k".into(),
                title: "Key".into(),
                width_hint: Some(120),
            },
            crate::TableColumn {
                id: "v".into(),
                title: "Value".into(),
                width_hint: None,
            },
        ],
        rows: vec![crate::StructuredTableRow {
            row_id: "r1".into(),
            status: crate::TableDiffRowStatus::Modified,
            cells: vec!["port".into(), "8080 -> 9090".into()],
            changed_cells: vec![false, true],
            orig_line_a: Some(3),
            orig_line_b: Some(3),
        }],
        diagnostics: vec![],
    };
    assert!(validate_diff_provider_output(&valid_table).is_ok());
}

#[cfg(feature = "av")]
#[test]
fn diff_provider_av_execution_and_fallback_controls() {
    use crate::{
        av::compile_text_str_abc, DiffProviderConfig, DiffProviderInput, DiffProviderOutput,
        DiffProviderRunOutcome, DiffProviderRunner, Payload,
    };
    use std::sync::atomic::AtomicBool;

    let source = br#"fn main(input str) str {
        return "{\"mode\":\"canonical_lines\",\"lines_a\":[\"{\\\"a\\\":1}\"],\"lines_b\":[\"{\\\"a\\\":2}\"],\"orig_line_a\":[2],\"orig_line_b\":[1],\"unimportant_lines_a\":[],\"unimportant_lines_b\":[],\"diagnostics\":[]}"
    }"#;
    let abc = compile_text_str_abc(source).unwrap();
    let runner = DiffProviderRunner::prepare(Payload::Abc, &abc).unwrap();
    let cfg = DiffProviderConfig::default();
    let cancel = AtomicBool::new(false);
    let input = DiffProviderInput {
        path_a: "a.json".into(),
        path_b: "b.json".into(),
        text_a: "{}".into(),
        text_b: "{}".into(),
        settings: serde_json::json!({}),
    };
    match runner.run_with_cancel("acme.json-diff", &input, &cfg, &cancel) {
        DiffProviderRunOutcome::Ok(DiffProviderOutput::CanonicalLines {
            lines_a,
            orig_line_a,
            ..
        }) => {
            assert_eq!(lines_a, vec!["{\"a\":1}"]);
            assert_eq!(orig_line_a, vec![2]);
        }
        other => panic!("expected CanonicalLines, got {other:?}"),
    }

    // 1. Oversized input -> automatic fallback `input_too_large`.
    let oversized = DiffProviderInput {
        path_a: "a.json".into(),
        path_b: "b.json".into(),
        text_a: "x".repeat(cfg.max_input_bytes + 1),
        text_b: "{}".into(),
        settings: serde_json::json!({}),
    };
    match runner.run_with_cancel("acme.json-diff", &oversized, &cfg, &cancel) {
        DiffProviderRunOutcome::Fallback(n) => assert_eq!(n.code, "input_too_large"),
        other => panic!("expected input_too_large fallback, got {other:?}"),
    }

    // 2. Cancelled -> `av_cancelled`.
    let cancelled = AtomicBool::new(true);
    match runner.run_with_cancel("acme.json-diff", &input, &cfg, &cancelled) {
        DiffProviderRunOutcome::Fallback(n) => assert_eq!(n.code, "av_cancelled"),
        other => panic!("expected av_cancelled fallback, got {other:?}"),
    }

    // 3. Diagnostics non-empty -> `provider_diagnostic`.
    let diag_src = br#"fn main(input str) str {
        return "{\"mode\":\"canonical_lines\",\"lines_a\":[],\"lines_b\":[],\"orig_line_a\":[],\"orig_line_b\":[],\"diagnostics\":[\"invalid JSON at line 1\"]}"
    }"#;
    let diag_runner = DiffProviderRunner::prepare(Payload::Source, diag_src).unwrap();
    match diag_runner.run_with_cancel("acme.json-diff", &input, &cfg, &cancel) {
        DiffProviderRunOutcome::Fallback(n) => {
            assert_eq!(n.code, "provider_diagnostic");
            assert!(n.message.contains("invalid JSON"));
        }
        other => panic!("expected provider_diagnostic fallback, got {other:?}"),
    }

    // 4. Infinite loop -> `av_budget`.
    let loop_src = br#"fn main(input str) str {
        while true {}
        return ""
    }"#;
    let loop_runner = DiffProviderRunner::prepare(Payload::Source, loop_src).unwrap();
    let tight = DiffProviderConfig {
        max_steps: 1000,
        ..cfg
    };
    match loop_runner.run_with_cancel("acme.json-diff", &input, &tight, &cancel) {
        DiffProviderRunOutcome::Fallback(n) => assert_eq!(n.code, "av_budget"),
        other => panic!("expected av_budget fallback, got {other:?}"),
    }
}


#[cfg(feature = "av")]
#[test]
fn text_str_entry_capability_and_filter_code_gating() {
    use crate::{
        av::compile_text_str_abc, DiffFilterCodeRunner, DiffProviderInput, Payload,
        MAX_DIFF_FILTER_CODE_INPUT_BYTES,
    };
    use ace_av_core::abc::decode_abc_limited;
    use ace_av_core::abc_verify::{verify_abc, AbcAdmissionError};
    use ace_av_core::contract::{MIR_CLOSURES_SCHEMA, TEXT_STR_ENTRY_CAPABILITY};
    use ace_av_core::mir::OwnerScope;
    use std::sync::atomic::AtomicBool;

    let src = br#"fn main(input str) str {
        return "{\"unimportant_lines_a\":[0],\"unimportant_lines_b\":[0],\"diagnostics\":[]}"
    }"#;
    let abc = compile_text_str_abc(src).unwrap();

    // Stripping TEXT_STR_ENTRY_CAPABILITY must be rejected with mir.entry-sig.
    let mut decoded = decode_abc_limited(&abc, 256 * 1024).unwrap();
    decoded
        .module
        .capabilities
        .retain(|cap| cap != TEXT_STR_ENTRY_CAPABILITY);
    let owner = OwnerScope {
        schema: MIR_CLOSURES_SCHEMA.into(),
        module: "packages".into(),
    };
    let err = verify_abc(decoded, &owner).unwrap_err();
    assert!(matches!(
        err,
        AbcAdmissionError::Verify(e) if e.code() == "mir.entry-sig"
    ));

    // DiffFilterCodeRunner small-file gating (<= 256 KiB ok, > 256 KiB Error::Budget).
    let runner = DiffFilterCodeRunner::prepare(Payload::Abc, &abc).unwrap();
    let cancel = AtomicBool::new(false);
    let ok_input = DiffProviderInput {
        path_a: "a.at".into(),
        path_b: "b.at".into(),
        text_a: "a".into(),
        text_b: "b".into(),
        settings: serde_json::json!({}),
    };
    let out = runner.run_with_cancel(&ok_input, 1, 1, &cancel).unwrap();
    assert_eq!(out.unimportant_lines_a, vec![0]);

    let too_big = DiffProviderInput {
        path_a: "a.at".into(),
        path_b: "b.at".into(),
        text_a: "x".repeat(MAX_DIFF_FILTER_CODE_INPUT_BYTES + 1),
        text_b: "b".into(),
        settings: serde_json::json!({}),
    };
    assert!(matches!(
        runner.run_with_cancel(&too_big, 1, 1, &cancel),
        Err(crate::Error::Budget("diff filter code input bytes"))
    ));
}

#[test]
fn ui_node_table_validation_and_negative_controls() {
    use crate::{
        validate_ui_node, validate_ui_view_bytes, TableCell, TableColumn, TableRow, UiNode,
        MAX_EDITOR_TAB_VIEW_BYTES, MAX_TABLE_CELL_BYTES, MAX_TABLE_COLUMNS, MAX_TABLE_ROWS,
    };

    let cols = vec![
        TableColumn {
            id: "col_a".into(),
            title: "Column A".into(),
            width_hint: Some(160),
        },
        TableColumn {
            id: "col_b".into(),
            title: "Column B".into(),
            width_hint: None,
        },
    ];
    let ok_table = UiNode::Table {
        id: "csv_diff".into(),
        columns: cols.clone(),
        rows: vec![TableRow {
            row_id: "row-1".into(),
            cells: vec![
                TableCell {
                    text: "alpha".into(),
                    tone: Some("same".into()),
                },
                TableCell {
                    text: "beta".into(),
                    tone: Some("modified".into()),
                },
            ],
            source_line: Some(1),
            source_line_b: Some(2),
        }],
        total_rows: 10,
        offset: 0,
        row_action: Some("jump_row".into()),
    };
    assert_eq!(validate_ui_node(&ok_table).unwrap(), 1);
    assert!(validate_ui_view_bytes(&ok_table, MAX_EDITOR_TAB_VIEW_BYTES).is_ok());

    // > 32 columns rejected
    let too_many_cols = UiNode::Table {
        id: "t".into(),
        columns: (0..=MAX_TABLE_COLUMNS)
            .map(|i| TableColumn {
                id: format!("c{i}"),
                title: format!("C{i}"),
                width_hint: None,
            })
            .collect(),
        rows: vec![],
        total_rows: 0,
        offset: 0,
        row_action: None,
    };
    assert!(matches!(
        validate_ui_node(&too_many_cols),
        Err(crate::Error::Budget("ui table columns"))
    ));

    // > 200 rows rejected
    let too_many_rows = UiNode::Table {
        id: "t".into(),
        columns: cols.clone(),
        rows: (0..=MAX_TABLE_ROWS)
            .map(|i| TableRow {
                row_id: format!("r{i}"),
                cells: vec![
                    TableCell { text: "a".into(), tone: None },
                    TableCell { text: "b".into(), tone: None },
                ],
                source_line: None,
                source_line_b: None,
            })
            .collect(),
        total_rows: MAX_TABLE_ROWS + 1,
        offset: 0,
        row_action: None,
    };
    assert!(matches!(
        validate_ui_node(&too_many_rows),
        Err(crate::Error::Budget("ui table rows"))
    ));

    // Cell > 512 B rejected
    let oversized_cell = UiNode::Table {
        id: "t".into(),
        columns: cols.clone(),
        rows: vec![TableRow {
            row_id: "r1".into(),
            cells: vec![
                TableCell {
                    text: "x".repeat(MAX_TABLE_CELL_BYTES + 1),
                    tone: None,
                },
                TableCell {
                    text: "ok".into(),
                    tone: None,
                },
            ],
            source_line: None,
            source_line_b: None,
        }],
        total_rows: 1,
        offset: 0,
        row_action: None,
    };
    assert!(matches!(
        validate_ui_node(&oversized_cell),
        Err(crate::Error::Budget("ui table cell bytes"))
    ));

    // offset + rows.len() > total_rows rejected
    let bad_offset = UiNode::Table {
        id: "t".into(),
        columns: cols.clone(),
        rows: vec![TableRow {
            row_id: "r1".into(),
            cells: vec![
                TableCell { text: "a".into(), tone: None },
                TableCell { text: "b".into(), tone: None },
            ],
            source_line: None,
            source_line_b: None,
        }],
        total_rows: 5,
        offset: 5,
        row_action: None,
    };
    assert!(matches!(
        validate_ui_node(&bad_offset),
        Err(crate::Error::Resource(_))
    ));

    // Unsafe markup rejected
    let xss_cell = UiNode::Table {
        id: "t".into(),
        columns: cols,
        rows: vec![TableRow {
            row_id: "r1".into(),
            cells: vec![
                TableCell {
                    text: "<script>alert(1)</script>".into(),
                    tone: None,
                },
                TableCell {
                    text: "javascript:void(0)".into(),
                    tone: None,
                },
            ],
            source_line: None,
            source_line_b: None,
        }],
        total_rows: 1,
        offset: 0,
        row_action: None,
    };
    assert!(matches!(
        validate_ui_node(&xss_cell),
        Err(crate::Error::Resource(_))
    ));
}

#[test]
fn editor_tab_admission_and_host_isolation_autoscape() {
    use crate::{
        validate_editor_tab_permissions, validate_tab_descriptor, ExtensionRegistry,
        PackageStore, Payload, TabDescriptor, UiNode, UI_EDITOR_TAB_POINT,
    };
    use std::collections::BTreeSet;

    let edit_reg = ExtensionRegistry::autoedit_default();
    let scape_reg = ExtensionRegistry::autoscape_default();
    assert!(edit_reg.get(UI_EDITOR_TAB_POINT).is_some());
    assert!(scape_reg.get(UI_EDITOR_TAB_POINT).is_some());

    // Missing ui.render permission rejected
    assert!(matches!(
        validate_editor_tab_permissions(UI_EDITOR_TAB_POINT, Payload::Resource, &[]),
        Err(crate::Error::Permission(_))
    ));
    // Abc without code.abc rejected
    assert!(matches!(
        validate_editor_tab_permissions(
            UI_EDITOR_TAB_POINT,
            Payload::Abc,
            &["ui.render".to_string()]
        ),
        Err(crate::Error::Permission(_))
    ));

    let desc = TabDescriptor {
        tab_type: "csv-diff".into(),
        title: "CSV Diff".into(),
        icon: Some("table".into()),
        activation: vec!["on_suffix:.csv".into()],
        supports_multiple_instances: true,
        view: Some(UiNode::Text {
            value: "ready".into(),
        }),
    };
    let no_perm = BTreeSet::new();
    assert!(matches!(
        validate_tab_descriptor(&desc, Some(&no_perm)),
        Err(crate::Error::Permission(_))
    ));
    let mut granted = BTreeSet::new();
    granted.insert("ui.render".into());
    assert!(validate_tab_descriptor(&desc, Some(&granted)).is_ok());

    // Verify PackageStore::for_host isolation for autoscape
    let dir = tempfile::TempDir::new().unwrap();
    let pkg_dir = dir.path().join("pkg");
    std::fs::create_dir_all(&pkg_dir).unwrap();
    let tab_json = serde_json::to_vec(&desc).unwrap();
    let pac = r#"{
  schema: "ape.plugin/v2"
  id: "acme.scape-tab"
  version: "1.0.0"
  host: "autoscape"
  permissions: ["ui.render"]
  contributes: [
    { id: "csv-tab", point: "ui.editor_tab/v1", payload: "resource", file: "editor_tab.json" }
  ]
}"#;
    let dec = dir.path().join("pac.at");
    let pay_dir = dir.path().join("payload");
    std::fs::create_dir_all(&pay_dir).unwrap();
    std::fs::write(&dec, pac).unwrap();
    std::fs::write(pay_dir.join("editor_tab.json"), &tab_json).unwrap();
    let apkg = dir.path().join("scape-tab.apepkg");
    crate::store::pack_apepkg(&dec, &pay_dir, &apkg).unwrap();

    let scape_store = PackageStore::for_host(dir.path(), "autoscape").unwrap();
    let cat = scape_store
        .apply_with(0, Command::Install(&apkg), |pkg, _| {
            scape_reg.verify_package("autoscape", pkg)
        })
        .unwrap();
    assert!(cat.select_all_for_point(UI_EDITOR_TAB_POINT).unwrap().len() == 1);

    // Cross-host install into autoedit must fail compatibility
    let edit_store = PackageStore::for_host(dir.path(), "autoedit").unwrap();
    assert!(matches!(
        edit_store.apply_with(0, Command::Install(&apkg), |pkg, _| {
            edit_reg.verify_package("autoedit", pkg)
        }),
        Err(crate::Error::Compatibility(_))
    ));
}

#[test]
fn editor_tab_multi_instance_stale_generation_and_close_recovery() {
    use crate::{
        EditorTabManager, EditorTabReply, TabDescriptor, TabInstanceStatus, UiNode,
    };
    use std::collections::BTreeSet;
    use std::sync::atomic::Ordering;

    let mut granted = BTreeSet::new();
    granted.insert("ui.render".into());

    let multi_desc = TabDescriptor {
        tab_type: "csv-diff".into(),
        title: "CSV Diff".into(),
        icon: None,
        activation: vec![],
        supports_multiple_instances: true,
        view: Some(UiNode::Text {
            value: "init".into(),
        }),
    };

    let mut mgr = EditorTabManager::new();
    let t1 = mgr
        .open_tab(
            "acme.csv",
            "csv-tab",
            1,
            &multi_desc,
            &granted,
            serde_json::json!({"file": "a.csv"}),
            None,
        )
        .unwrap();
    let t2 = mgr
        .open_tab(
            "acme.csv",
            "csv-tab",
            1,
            &multi_desc,
            &granted,
            serde_json::json!({"file": "b.csv"}),
            None,
        )
        .unwrap();
    assert_ne!(t1.tab_id, t2.tab_id);
    assert_eq!(mgr.open_count(), 2);

    // Event on t1 advances only t1's request_gen and state
    let (gen1, cancel1, req1, _, _, _) = mgr
        .begin_event(
            &t1.tab_id,
            "filter",
            &serde_json::json!({"q": "foo"}),
            serde_json::json!({}),
        )
        .unwrap();
    assert_eq!(gen1, 2);
    assert_eq!(req1.state, serde_json::json!({"file": "a.csv"}));

    // A newer event on t1 cancels gen1 and bumps to gen3
    let (gen2, _cancel2, _, _, _, _) = mgr
        .begin_event(
            &t1.tab_id,
            "filter",
            &serde_json::json!({"q": "bar"}),
            serde_json::json!({}),
        )
        .unwrap();
    assert!(cancel1.load(Ordering::Acquire));
    assert_eq!(gen2, 3);

    // Stale gen1 result must be dropped silently!
    let stale_committed = mgr
        .commit_async_result(
            &t1.tab_id,
            gen1,
            Ok(EditorTabReply {
                title: Some("STALE".into()),
                view: UiNode::Text {
                    value: "stale".into(),
                },
                state: None,
                host_action: None,
            }),
        )
        .unwrap();
    assert!(!stale_committed);
    assert_eq!(mgr.get_view(&t1.tab_id).unwrap().title, "CSV Diff");

    // Current gen2 result commits only to t1; t2 remains untouched
    let committed = mgr
        .commit_async_result(
            &t1.tab_id,
            gen2,
            Ok(EditorTabReply {
                title: Some("CSV Diff (bar)".into()),
                view: UiNode::Text {
                    value: "bar-rows".into(),
                },
                state: Some(serde_json::json!({"file": "a.csv", "q": "bar"})),
                host_action: None,
            }),
        )
        .unwrap();
    assert!(committed);
    assert_eq!(
        mgr.get_view(&t1.tab_id).unwrap().view,
        Some(UiNode::Text {
            value: "bar-rows".into()
        })
    );
    assert_eq!(
        mgr.get_view(&t2.tab_id).unwrap().view,
        Some(UiNode::Text {
            value: "init".into()
        })
    );

    // Fault on t1 preserves last_good_view and keeps t2 Active
    let (gen3, _, _, _, _, _) = mgr
        .begin_event(&t1.tab_id, "boom", &serde_json::json!({}), serde_json::json!({}))
        .unwrap();
    mgr.commit_async_result(&t1.tab_id, gen3, Err(crate::Error::Budget("AV execution")))
        .unwrap();
    let faulted = mgr.get_view(&t1.tab_id).unwrap();
    assert_eq!(faulted.status, TabInstanceStatus::Faulted);
    assert_eq!(
        faulted.view,
        Some(UiNode::Text {
            value: "bar-rows".into()
        })
    );
    assert_eq!(mgr.get_view(&t2.tab_id).unwrap().status, TabInstanceStatus::Active);

    // Close t1 reclaims t1 without affecting t2
    assert!(mgr.close_tab(&t1.tab_id));
    assert!(mgr.get_view(&t1.tab_id).is_none());
    assert_eq!(mgr.open_count(), 1);
    assert_eq!(mgr.get_view(&t2.tab_id).unwrap().status, TabInstanceStatus::Active);

    // Single-instance tab rejects second open
    let single_desc = TabDescriptor {
        tab_type: "singleton".into(),
        title: "Single".into(),
        icon: None,
        activation: vec![],
        supports_multiple_instances: false,
        view: Some(UiNode::Divider),
    };
    mgr.open_tab("acme.s", "s", 2, &single_desc, &granted, serde_json::json!({}), None)
        .unwrap();
    assert!(matches!(
        mgr.open_tab("acme.s", "s", 2, &single_desc, &granted, serde_json::json!({}), None),
        Err(crate::Error::Conflict(_))
    ));
}

#[cfg(feature = "av")]
#[test]
fn editor_tab_av_execution_and_single_tab_fault_isolation() {
    use crate::{
        av::compile_text_str_abc, EditorTabCodeRunner, EditorTabExecConfig, EditorTabManager,
        Payload, TabDescriptor, TabInstanceStatus, UiNode,
    };
    use std::collections::BTreeSet;
    use std::sync::atomic::AtomicBool;

    let src_ok = br#"fn main(input str) str {
        return "{\"title\":\"Live CSV\",\"view\":{\"kind\":\"table\",\"id\":\"csv\",\"columns\":[{\"id\":\"k\",\"title\":\"Key\"}],\"rows\":[{\"row_id\":\"1\",\"cells\":[{\"text\":\"ok\",\"tone\":\"same\"}]}],\"total_rows\":1,\"offset\":0},\"state\":{\"count\":1}}"
    }"#;
    let abc_ok = compile_text_str_abc(src_ok).unwrap();
    let runner_ok = EditorTabCodeRunner::prepare(Payload::Abc, &abc_ok).unwrap();

    let src_loop = br#"fn main(input str) str {
        while true {}
        return "{}"
    }"#;
    let abc_loop = compile_text_str_abc(src_loop).unwrap();
    let runner_loop = EditorTabCodeRunner::prepare(Payload::Abc, &abc_loop).unwrap();

    let mut granted = BTreeSet::new();
    granted.insert("ui.render".into());
    granted.insert("code.abc".into());
    let desc = TabDescriptor {
        tab_type: "live-csv".into(),
        title: "Live".into(),
        icon: None,
        activation: vec![],
        supports_multiple_instances: true,
        view: None,
    };

    let mut mgr = EditorTabManager::new();
    let cfg = EditorTabExecConfig::default();
    let cancel = AtomicBool::new(false);
    let init_req = crate::EditorTabRequest {
        op: "open".into(),
        tab_id: "ape-tab-1".into(),
        tab_type: "live-csv".into(),
        request_gen: 1,
        init: serde_json::json!({}),
        state: serde_json::json!({}),
        action: None,
        payload: None,
        settings: serde_json::json!({}),
    };
    let reply1 = runner_ok.run_with_cancel(&init_req, &cfg, &cancel);
    let snap1 = mgr
        .open_tab("acme.live", "live", 1, &desc, &granted, serde_json::json!({}), Some(reply1))
        .unwrap();
    let snap2 = mgr
        .open_tab(
            "acme.live",
            "live",
            1,
            &desc,
            &granted,
            serde_json::json!({}),
            Some(runner_ok.run_with_cancel(&init_req, &cfg, &cancel)),
        )
        .unwrap();
    assert_eq!(snap1.status, TabInstanceStatus::Active);
    assert!(matches!(snap1.view, Some(UiNode::Table { .. })));

    // Tab 1 hits infinite loop AV budget -> Faulted, last_good_view preserved, Tab 2 unaffected
    let (g1, c1, r1, _, _, _) = mgr
        .begin_event(&snap1.tab_id, "loop", &serde_json::json!({}), serde_json::json!({}))
        .unwrap();
    let small_cfg = EditorTabExecConfig {
        max_steps: 2_000,
        ..cfg
    };
    let loop_out = runner_loop.run_with_cancel(&r1, &small_cfg, &c1);
    mgr.commit_async_result(&snap1.tab_id, g1, loop_out).unwrap();
    let s1_after = mgr.get_view(&snap1.tab_id).unwrap();
    assert_eq!(s1_after.status, TabInstanceStatus::Faulted);
    assert!(matches!(s1_after.view, Some(UiNode::Table { .. })));
    assert_eq!(mgr.get_view(&snap2.tab_id).unwrap().status, TabInstanceStatus::Active);
}

#[test]
fn structured_table_viewport_projection_and_bounds() {
    use crate::{
        structured_table_to_ui_node, StructuredTableRow, TableColumn, TableDiffRowStatus, UiNode,
    };

    let cols = vec![
        TableColumn {
            id: "name".into(),
            title: "Name".into(),
            width_hint: None,
        },
        TableColumn {
            id: "val".into(),
            title: "Value".into(),
            width_hint: None,
        },
    ];
    let rows: Vec<StructuredTableRow> = (0..5)
        .map(|i| StructuredTableRow {
            row_id: format!("r{i}"),
            status: if i % 2 == 0 {
                TableDiffRowStatus::Same
            } else {
                TableDiffRowStatus::Modified
            },
            cells: vec![format!("k{i}"), format!("v{i}")],
            changed_cells: vec![false, i % 2 != 0],
            orig_line_a: Some(i + 1),
            orig_line_b: Some(i + 1),
        })
        .collect();
    let node = structured_table_to_ui_node("csv", &cols, &rows, 1, 2, Some("jump")).unwrap();
    match node {
        UiNode::Table {
            rows: view_rows,
            total_rows,
            offset,
            ..
        } => {
            assert_eq!(total_rows, 5);
            assert_eq!(offset, 1);
            assert_eq!(view_rows.len(), 2);
            assert_eq!(view_rows[0].cells[1].tone.as_deref(), Some("modified"));
            assert_eq!(view_rows[0].source_line, Some(2));
        }
        other => panic!("expected Table, got {other:?}"),
    }
}

#[test]
fn process_task_security_admission_and_negative_controls() {
    use crate::{
        parse_task_specs_resource, resolve_task_cwd, validate_extra_task_args,
        validate_process_task_permissions, validate_task_spec, ExtensionRegistry, Payload,
        TaskSpec, PROCESS_TASK_POINT,
    };
    use std::collections::{BTreeMap, BTreeSet};

    let edit_reg = ExtensionRegistry::autoedit_default();
    let man_reg = ExtensionRegistry::automan_default();
    assert!(edit_reg.get(PROCESS_TASK_POINT).is_some());
    assert!(man_reg.get(PROCESS_TASK_POINT).is_some());

    // Missing process.task permission rejected
    assert!(matches!(
        validate_process_task_permissions(PROCESS_TASK_POINT, Payload::Resource, &[]),
        Err(crate::Error::Permission(_))
    ));
    // Non-resource payload rejected
    assert!(matches!(
        validate_process_task_permissions(
            PROCESS_TASK_POINT,
            Payload::Abc,
            &["process.task".to_string()]
        ),
        Err(crate::Error::Compatibility(_))
    ));

    let mut granted = BTreeSet::new();
    granted.insert("process.task".to_string());
    let allowlist = ["auto", "cargo"];

    let ok_spec = TaskSpec {
        id: "auto.check".into(),
        title: "Auto Check".into(),
        command: "auto".into(),
        args: vec!["check".into()],
        cwd_rel: Some("sub".into()),
        env: BTreeMap::from([("AUTO_LOG".into(), "info".into())]),
        binary_sha256: None,
        timeout_ms: Some(5000),
        max_output_bytes: Some(4096),
        problem_matcher: Some("auto".into()),
    };
    assert!(validate_task_spec(&ok_spec, Some(&granted), Some(&allowlist)).is_ok());

    // Command not in allowlist
    let mut bad_cmd = ok_spec.clone();
    bad_cmd.command = "powershell".into();
    assert!(matches!(
        validate_task_spec(&bad_cmd, Some(&granted), Some(&allowlist)),
        Err(crate::Error::Permission(_))
    ));

    // Shell metacharacters in command or args or extra_args
    let mut meta_cmd = ok_spec.clone();
    meta_cmd.command = "auto|whoami".into();
    assert!(matches!(
        validate_task_spec(&meta_cmd, Some(&granted), None),
        Err(crate::Error::Permission(_))
    ));
    let mut meta_arg = ok_spec.clone();
    meta_arg.args = vec!["check;rm -rf /".into()];
    assert!(matches!(
        validate_task_spec(&meta_arg, Some(&granted), Some(&allowlist)),
        Err(crate::Error::Permission(_))
    ));
    assert!(matches!(
        validate_extra_task_args(&ok_spec, &["--flag&&evil".into()]),
        Err(crate::Error::Permission(_))
    ));

    // Forbidden env keys
    for bad_key in ["PATH", "LD_PRELOAD", "RUSTC_WRAPPER"] {
        let mut bad_env = ok_spec.clone();
        bad_env.env.insert(bad_key.into(), "evil".into());
        assert!(matches!(
            validate_task_spec(&bad_env, Some(&granted), Some(&allowlist)),
            Err(crate::Error::Permission(_))
        ));
    }

    // cwd_rel traversal rejected
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("sub")).unwrap();
    assert!(resolve_task_cwd(dir.path(), Some("sub")).is_ok());
    assert!(matches!(
        resolve_task_cwd(dir.path(), Some("../outside")),
        Err(crate::Error::Permission(_))
    ));
    assert!(matches!(
        resolve_task_cwd(dir.path(), Some("C:\\Windows")),
        Err(crate::Error::Permission(_))
    ));

    // SHA-256 mismatch -> Error::Integrity
    let fake_exe = dir.path().join("fake.exe");
    std::fs::write(&fake_exe, b"hello").unwrap();
    let mut sha_spec = ok_spec.clone();
    sha_spec.command = "fake.exe".into();
    sha_spec.cwd_rel = None;
    sha_spec.binary_sha256 = Some("0".repeat(64));
    let mut mgr = crate::TaskManager::new();
    assert!(matches!(
        mgr.spawn_task(
            "acme.dev",
            1,
            &sha_spec,
            &[],
            &granted,
            Some(&["fake.exe"]),
            Some(&fake_exe),
            dir.path()
        ),
        Err(crate::Error::Integrity)
    ));

    // Resource parser rejects invalid JSON and empty list
    assert!(parse_task_specs_resource(b"[]").is_err());
    let json = serde_json::to_vec(&vec![ok_spec]).unwrap();
    assert_eq!(parse_task_specs_resource(&json).unwrap().len(), 1);
}

#[test]
fn process_task_streaming_truncation_timeout_cancel_and_revoke_reap() {
    use crate::{
        Command, ExtensionRegistry, PackageStore, TaskManager, TaskSpec, TaskStatus, TaskStream,
    };
    use std::collections::{BTreeMap, BTreeSet};

    let dir = tempfile::TempDir::new().unwrap();
    let helper = dir.path().join("helper.py");
    std::fs::write(
        &helper,
        r#"import sys, time
mode = sys.argv[1]
if mode == "stream":
    sys.stdout.write("line-1\n")
    sys.stdout.flush()
    sys.stderr.write("src/main.at:12:4: error: bad symbol\n")
    sys.stderr.flush()
    sys.exit(7)
elif mode == "flood":
    for i in range(400):
        sys.stdout.write("x" * 64 + "\n")
    sys.stdout.flush()
elif mode == "sleep":
    time.sleep(10)
"#,
    )
    .unwrap();

    let mut granted = BTreeSet::new();
    granted.insert("process.task".to_string());
    let allow = [PY];
    let mut mgr = TaskManager::new();

    // 1. Streaming stdout + stderr + exit code + problem matcher
    let stream_spec = TaskSpec {
        id: "stream".into(),
        title: "Stream".into(),
        command: PY.into(),
        args: vec!["-u".into(), "helper.py".into(), "stream".into()],
        cwd_rel: None,
        env: BTreeMap::new(),
        binary_sha256: None,
        timeout_ms: Some(10_000),
        max_output_bytes: Some(64 * 1024),
        problem_matcher: Some("auto".into()),
    };
    let s0 = mgr
        .spawn_task(
            "acme.dev",
            1,
            &stream_spec,
            &[],
            &granted,
            Some(&allow),
            None,
            dir.path(),
        )
        .unwrap();
    let mut next_seq = s0.next_seq;
    let mut collected = s0.chunks.clone();
    let mut final_snap = s0;
    for _ in 0..80 {
        if final_snap.status != TaskStatus::Running {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
        let snap = mgr.poll_task(&final_snap.run_id, next_seq).unwrap();
        next_seq = snap.next_seq;
        collected.extend(snap.chunks.clone());
        final_snap = snap;
    }
    assert_eq!(final_snap.status, TaskStatus::Exited);
    assert_eq!(final_snap.exit_code, Some(7));
    assert!(collected.iter().any(|c| c.stream == TaskStream::Stdout && c.text.contains("line-1")));
    assert!(collected.iter().any(|c| c.stream == TaskStream::Stderr && c.text.contains("bad symbol")));
    assert_eq!(final_snap.problems.len(), 1);
    assert_eq!(final_snap.problems[0].line, 12);
    assert_eq!(final_snap.problems[0].col, Some(4));

    // 2. Output truncation without pipe deadlock
    let flood_spec = TaskSpec {
        id: "flood".into(),
        title: "Flood".into(),
        command: PY.into(),
        args: vec!["-u".into(), "helper.py".into(), "flood".into()],
        cwd_rel: None,
        env: BTreeMap::new(),
        binary_sha256: None,
        timeout_ms: Some(10_000),
        max_output_bytes: Some(512),
        problem_matcher: None,
    };
    let f0 = mgr
        .spawn_task(
            "acme.dev",
            1,
            &flood_spec,
            &[],
            &granted,
            Some(&allow),
            None,
            dir.path(),
        )
        .unwrap();
    let mut f_snap = f0;
    for _ in 0..80 {
        if f_snap.status != TaskStatus::Running {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
        f_snap = mgr.poll_task(&f_snap.run_id, 0).unwrap();
    }
    assert_eq!(f_snap.status, TaskStatus::Exited);
    assert!(f_snap.output_truncated);

    // 3. Timeout kills & reaps child
    let timeout_spec = TaskSpec {
        id: "sleep-timeout".into(),
        title: "Sleep Timeout".into(),
        command: PY.into(),
        args: vec!["-u".into(), "helper.py".into(), "sleep".into()],
        cwd_rel: None,
        env: BTreeMap::new(),
        binary_sha256: None,
        timeout_ms: Some(80),
        max_output_bytes: Some(4096),
        problem_matcher: None,
    };
    let t0 = mgr
        .spawn_task(
            "acme.dev",
            1,
            &timeout_spec,
            &[],
            &granted,
            Some(&allow),
            None,
            dir.path(),
        )
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(180));
    let t_snap = mgr.poll_task(&t0.run_id, 0).unwrap();
    assert_eq!(t_snap.status, TaskStatus::TimedOut);

    // 4. Cancel kills & reaps child
    let cancel_spec = TaskSpec {
        timeout_ms: Some(10_000),
        ..timeout_spec.clone()
    };
    let c0 = mgr
        .spawn_task(
            "acme.dev",
            1,
            &cancel_spec,
            &[],
            &granted,
            Some(&allow),
            None,
            dir.path(),
        )
        .unwrap();
    assert!(mgr.cancel_task(&c0.run_id));
    let c_snap = mgr.poll_task(&c0.run_id, 0).unwrap();
    assert_eq!(c_snap.status, TaskStatus::Cancelled);

    // 5. Catalog revoke kills running task via reconcile_catalog
    let store = PackageStore::for_host(dir.path(), "autoedit").unwrap();
    let reg = ExtensionRegistry::autoedit_default();
    let pkg_dir = dir.path().join("pkg");
    std::fs::create_dir_all(&pkg_dir).unwrap();
    let pac = dir.path().join("pac.at");
    std::fs::write(
        &pac,
        r#"{
  schema: "ape.plugin/v2"
  id: "acme.tasks"
  version: "1.0.0"
  host: "autoedit"
  permissions: ["process.task"]
  contributes: [{ id: "tasks", point: "process.task/v1", payload: "resource", file: "tasks.json" }]
}"#,
    )
    .unwrap();
    std::fs::write(
        pkg_dir.join("tasks.json"),
        serde_json::to_vec(&vec![cancel_spec.clone()]).unwrap(),
    )
    .unwrap();
    let apkg = dir.path().join("acme.tasks.apepkg");
    crate::store::pack_apepkg(&pac, &pkg_dir, &apkg).unwrap();
    let cat = store
        .apply_with(0, Command::Install(&apkg), |p, _| {
            reg.verify_package("autoedit", p)
        })
        .unwrap();
    let gen = cat
        .select_all_for_point(crate::PROCESS_TASK_POINT)
        .unwrap()[0]
        .2;
    let r0 = mgr
        .spawn_task(
            "acme.tasks",
            gen,
            &cancel_spec,
            &[],
            &granted,
            Some(&allow),
            None,
            dir.path(),
        )
        .unwrap();
    assert_eq!(mgr.active_count(), 1);
    let revoked = store
        .apply_with(cat.revision(), Command::Revoke("acme.tasks"), |p, _| {
            reg.verify_package("autoedit", p)
        })
        .unwrap();
    let killed = mgr.reconcile_catalog(&revoked);
    assert_eq!(killed, vec![r0.run_id.clone()]);
    assert_eq!(mgr.active_count(), 0);
    assert_eq!(mgr.poll_task(&r0.run_id, 0).unwrap().status, TaskStatus::Cancelled);
}

#[test]
fn process_task_problem_matcher_parsing_and_bounds() {
    use crate::abi::{DiagnosticSeverity, MAX_DIAGNOSTICS};
    use crate::parse_task_problems;

    let sample = "D:\\proj\\src\\main.at:14:9: error: undefined identifier `foo`\n\
                  src/lib.rs:3:1: warning: unused import\n\
                  main.c:42: note: declared here\n\
                  unrelated stdout line\n";
    let items = parse_task_problems("auto", sample);
    assert_eq!(items.len(), 3);
    assert_eq!(items[0].path, "D:\\proj\\src\\main.at");
    assert_eq!(items[0].line, 14);
    assert_eq!(items[0].col, Some(9));
    assert_eq!(items[0].severity, DiagnosticSeverity::Error);
    assert_eq!(items[1].severity, DiagnosticSeverity::Warning);
    assert_eq!(items[2].col, None);
    assert_eq!(items[2].severity, DiagnosticSeverity::Hint);

    let flood: String = (1..=300)
        .map(|i| format!("a.rs:{i}:1: error: err {i}\n"))
        .collect();
    assert_eq!(parse_task_problems("rustc", &flood).len(), MAX_DIAGNOSTICS);
}

#[test]
fn editor_syntax_v2_viewport_carry_state_and_negative_controls() {
    use crate::editor_view::{
        validate_viewport_syntax_response, ViewportSyntaxRequest, ViewportSyntaxResponse,
        ViewportSyntaxRules, MAX_VIEWPORT_BYTES,
    };
    use crate::{Category, Error, Token};

    let rules = ViewportSyntaxRules::parse(
        br#"{
            "words": [{"word": "fn", "category": "keyword"}],
            "line_comments": ["//"],
            "block_comment": {"start": "/*", "end": "*/"},
            "string_delimiters": ["\""],
            "highlight_numbers": true
        }"#,
    )
    .unwrap();

    // Slice 1 opens a block comment without closing it -> next_state = Some("block_comment").
    let req1 = ViewportSyntaxRequest {
        document_revision: 7,
        language: "auto".into(),
        start_line: 0,
        text: "fn a() /* unclosed\n".into(),
        carry_state: None,
    };
    let resp1 = rules.highlight_viewport(&req1).unwrap();
    assert_eq!(resp1.next_state.as_deref(), Some("block_comment"));
    assert_eq!(resp1.tokens.len(), 2);
    assert_eq!(resp1.tokens[0].category, Category::Keyword);
    assert_eq!(resp1.tokens[1].category, Category::Comment);

    // Slice 2 continues block comment from carry_state, closes it, then highlights number 42.
    let req2 = ViewportSyntaxRequest {
        document_revision: 7,
        language: "auto".into(),
        start_line: 1,
        text: "still comment */ 42\n".into(),
        carry_state: resp1.next_state.clone(),
    };
    let resp2 = rules.highlight_viewport(&req2).unwrap();
    assert_eq!(resp2.next_state, None);
    assert_eq!(resp2.tokens[0].category, Category::Comment);
    assert_eq!(resp2.tokens[1].category, Category::Number);

    // Negative controls: stale revision, out-of-bounds/non-UTF-8 token, oversized slice.
    let stale = ViewportSyntaxResponse {
        document_revision: 6,
        start_line: 1,
        tokens: vec![],
        next_state: None,
    };
    assert!(matches!(
        validate_viewport_syntax_response(&req2, &stale),
        Err(Error::Conflict(_))
    ));

    let multibyte_req = ViewportSyntaxRequest {
        document_revision: 7,
        language: "auto".into(),
        start_line: 0,
        text: "你好".into(),
        carry_state: None,
    };
    let bad_utf8 = ViewportSyntaxResponse {
        document_revision: 7,
        start_line: 0,
        tokens: vec![Token {
            start: 0,
            end: 1,
            category: Category::Keyword,
        }],
        next_state: None,
    };
    assert!(matches!(
        validate_viewport_syntax_response(&multibyte_req, &bad_utf8),
        Err(Error::Result)
    ));

    let oversized = ViewportSyntaxRequest {
        document_revision: 7,
        language: "auto".into(),
        start_line: 0,
        text: "a".repeat(MAX_VIEWPORT_BYTES + 1),
        carry_state: None,
    };
    assert!(matches!(
        rules.highlight_viewport(&oversized),
        Err(Error::Budget(_))
    ));
}

#[test]
fn editor_folding_v1_strategies_and_negative_controls() {
    use crate::editor_view::{
        validate_folding_response, FoldingKind, FoldingRange, FoldingRequest, FoldingResponse,
        FoldingRules, MAX_FOLDING_RANGES,
    };
    use crate::Error;

    let rules = FoldingRules::parse(
        br##"[
            {"strategy": "marker_pair", "start_prefix": "// #region", "end_prefix": "// #endregion", "kind": "region", "collapsed_text": "..."},
            {"strategy": "delimiter_pair", "open": "{", "close": "}", "kind": "block"},
            {"strategy": "indent_block", "min_indent_step": 2, "ignore_blank_lines": true, "comment_prefixes": ["#"], "kind": "block"}
        ]"##,
    )
    .unwrap();

    let req = FoldingRequest {
        document_revision: 3,
        language: "auto".into(),
        start_line: 0,
        total_lines: 7,
        text: "// #region demo\nfn main() {\n  let x = 1\n}\n// #endregion\n".into(),
    };
    let resp = rules.fold(&req).unwrap();
    assert!(resp.ranges.iter().any(|r| r.start_line == 0 && r.end_line == 4 && r.kind == FoldingKind::Region));
    assert!(resp.ranges.iter().any(|r| r.start_line == 1 && r.end_line == 3 && r.kind == FoldingKind::Block));

    // Indent block only
    let indent_rules = FoldingRules::parse(
        br#"[{"strategy": "indent_block", "min_indent_step": 2, "kind": "block"}]"#,
    )
    .unwrap();
    let indent_req = FoldingRequest {
        document_revision: 1,
        language: "python".into(),
        start_line: 0,
        total_lines: 4,
        text: "def f():\n  a = 1\n  b = 2\nreturn\n".into(),
    };
    let indent_resp = indent_rules.fold(&indent_req).unwrap();
    assert_eq!(indent_resp.ranges.len(), 1);
    assert_eq!(indent_resp.ranges[0].start_line, 0);
    assert_eq!(indent_resp.ranges[0].end_line, 2);

    // Negative controls: start >= end, out of bounds, unsorted/duplicate, too many ranges.
    let bad_order = FoldingResponse {
        document_revision: 3,
        ranges: vec![
            FoldingRange { start_line: 2, end_line: 3, kind: FoldingKind::Block, collapsed_text: None },
            FoldingRange { start_line: 2, end_line: 4, kind: FoldingKind::Block, collapsed_text: None },
        ],
    };
    assert!(matches!(validate_folding_response(&req, &bad_order), Err(Error::Result)));

    let inverted = FoldingResponse {
        document_revision: 3,
        ranges: vec![FoldingRange { start_line: 3, end_line: 3, kind: FoldingKind::Block, collapsed_text: None }],
    };
    assert!(matches!(validate_folding_response(&req, &inverted), Err(Error::Result)));

    let flood = FoldingResponse {
        document_revision: 3,
        ranges: (0..=MAX_FOLDING_RANGES)
            .map(|i| FoldingRange { start_line: i, end_line: i + 1, kind: FoldingKind::Block, collapsed_text: None })
            .collect(),
    };
    assert!(matches!(validate_folding_response(&req, &flood), Err(Error::Budget(_))));
}

#[test]
fn editor_decoration_v1_validation_and_negative_controls() {
    use crate::editor_view::{
        validate_decoration_response, DecorationItem, DecorationKind, DecorationRequest,
        DecorationResponse, DecorationRules, DecorationTone, MAX_DECORATIONS,
    };
    use crate::Error;

    let rules = DecorationRules::parse(
        br#"[
            {"needle": "TODO", "kind": "gutter_badge", "text": "TODO", "tone": "warning", "hover": "Pending item", "action_id": "open_todo"},
            {"needle": "let x", "match_prefix_only": true, "kind": "inlay_hint", "text": ": int", "tone": "muted"}
        ]"#,
    )
    .unwrap();

    let req = DecorationRequest {
        document_revision: 9,
        language: "auto".into(),
        file_path: Some("src/main.at".into()),
        start_line: 10,
        end_line: 12,
        text: "  let x = 1\n// TODO fix\n".into(),
    };
    let resp = rules.decorate(&req).unwrap();
    assert_eq!(resp.items.len(), 2);
    assert_eq!(resp.items[0].line, 10);
    assert_eq!(resp.items[0].kind, DecorationKind::InlayHint);
    assert_eq!(resp.items[0].col_byte, Some(7));
    assert_eq!(resp.items[1].line, 11);
    assert_eq!(resp.items[1].kind, DecorationKind::GutterBadge);

    // Negative controls: unsafe markup, non-UTF-8 col_byte, out-of-viewport line, oversized count.
    assert!(matches!(
        DecorationRules::parse(br#"[{"needle":"x","kind":"line_end","text":"<script>alert(1)</script>","tone":"info"}]"#),
        Err(Error::Resource(_))
    ));

    let utf8_req = DecorationRequest {
        document_revision: 9,
        language: "auto".into(),
        file_path: None,
        start_line: 0,
        end_line: 1,
        text: "你好".into(),
    };
    let bad_col = DecorationResponse {
        document_revision: 9,
        items: vec![DecorationItem {
            line: 0,
            col_byte: Some(1),
            kind: DecorationKind::InlayHint,
            text: "x".into(),
            tone: DecorationTone::Info,
            hover: None,
            action_id: None,
        }],
    };
    assert!(matches!(validate_decoration_response(&utf8_req, &bad_col), Err(Error::Result)));

    let out_of_range = DecorationResponse {
        document_revision: 9,
        items: vec![DecorationItem {
            line: 12,
            col_byte: None,
            kind: DecorationKind::LineEnd,
            text: "blame".into(),
            tone: DecorationTone::Muted,
            hover: None,
            action_id: None,
        }],
    };
    assert!(matches!(validate_decoration_response(&req, &out_of_range), Err(Error::Result)));

    let flood = DecorationResponse {
        document_revision: 9,
        items: vec![
            DecorationItem {
                line: 10,
                col_byte: None,
                kind: DecorationKind::LineEnd,
                text: "a".into(),
                tone: DecorationTone::Muted,
                hover: None,
                action_id: None,
            };
            MAX_DECORATIONS + 1
        ],
    };
    assert!(matches!(validate_decoration_response(&req, &flood), Err(Error::Budget(_))));
}

#[test]
fn editor_view_apepkg_and_dev_templates_roundtrip() {
    use crate::{Command, ExtensionRegistry, PackageStore};
    use tempfile::TempDir;
    let dir = TempDir::new().unwrap();
    for (name, tpl) in [
        ("v2", crate::DevTemplate::SyntaxV2),
        ("fold", crate::DevTemplate::Folding),
        ("decor", crate::DevTemplate::Decoration),
    ] {
        let proj = dir.path().join(name);
        crate::init_plugin_project(&proj, &format!("acme.{name}"), tpl).unwrap();
        let report = crate::test_plugin_project(&proj).unwrap();
        assert!(report.manifest_ok);
        assert!(report.permission_guard_ok);
        assert!(report.utf8_budget_ok);
        assert!(report.apepkg_roundtrip_ok);

        let apkg = dir.path().join(format!("{name}.apepkg"));
        crate::store::pack_apepkg(&proj.join("pac.at"), &proj.join("payload"), &apkg).unwrap();
        let store = PackageStore::for_host(dir.path().join(format!("store_{name}")), "autoedit").unwrap();
        let cat = store
            .apply_with(0, Command::Install(&apkg), |pkg, _| {
                ExtensionRegistry::autoedit_default().verify_package("autoedit", pkg)
            })
            .unwrap();
        assert_eq!(cat.summaries().len(), 1);
    }

    // Multi-contribution pack with editor.decoration/v1 + process.task/v1 must be admitted together.
    let multi = dir.path().join("multi");
    std::fs::create_dir_all(&multi).unwrap();
    std::fs::write(multi.join("decor.json"), br#"[{"needle":"TODO","kind":"gutter_badge","text":"TODO","tone":"warning"}]"#).unwrap();
    std::fs::write(multi.join("tasks.json"), br#"[{"id":"auto.check","title":"Check","command":"auto"}]"#).unwrap();
    let pac = multi.join("pac.at");
    std::fs::write(
        &pac,
        r#"{
  schema: "ape.plugin/v2"
  id: "acme.auto-dev"
  version: "1.0.0"
  host: "autoedit"
  permissions: ["process.task"]
  contributes: [
    { id: "decor", point: "editor.decoration/v1", language: "auto", suffixes: [".at"], payload: "resource", file: "decor.json" },
    { id: "tasks", point: "process.task/v1", language: "auto", suffixes: [".at"], payload: "resource", file: "tasks.json" }
  ]
}"#,
    )
    .unwrap();
    let multi_apkg = dir.path().join("multi.apepkg");
    crate::store::pack_apepkg(&pac, &multi, &multi_apkg).unwrap();
    let pkg = crate::store::inspect_apepkg(&multi_apkg).unwrap();
    ExtensionRegistry::autoedit_default()
        .verify_package("autoedit", &pkg)
        .unwrap();
}

#[cfg(feature = "av")]
#[test]
fn editor_view_abc_execution_cancel_and_permission_gate() {
    use crate::av::compile_text_str_abc;
    use crate::editor_view::{
        DecorationProvider, DecorationRequest, FoldingProvider, FoldingRequest,
        ViewportSyntaxProvider, ViewportSyntaxRequest,
    };
    use crate::{Category, Error, ExtensionRegistry, Payload};
    use std::sync::atomic::AtomicBool;
    use tempfile::TempDir;

    let syn_src = br#"fn main(input str) str {
        return "{\"document_revision\":4,\"start_line\":0,\"tokens\":[{\"start\":0,\"end\":2,\"category\":\"keyword\"}],\"next_state\":null}"
    }"#;
    let syn_abc = compile_text_str_abc(syn_src).unwrap();
    let syn_prov = ViewportSyntaxProvider::prepare(Payload::Abc, &syn_abc).unwrap();
    let syn_req = ViewportSyntaxRequest {
        document_revision: 4,
        language: "auto".into(),
        start_line: 0,
        text: "fn a()".into(),
        carry_state: None,
    };
    let syn_resp = syn_prov
        .highlight_viewport_with_cancel(&syn_req, &AtomicBool::new(false))
        .unwrap();
    assert_eq!(syn_resp.tokens.len(), 1);
    assert_eq!(syn_resp.tokens[0].category, Category::Keyword);

    // Pre-cancelled flag aborts cleanly.
    assert!(matches!(
        syn_prov.highlight_viewport_with_cancel(&syn_req, &AtomicBool::new(true)),
        Err(Error::Cancelled)
    ));

    // Infinite loop hits AV step/wall budget.
    let loop_src = br#"fn main(input str) str {
        while true {}
        return "{}"
    }"#;
    let loop_abc = compile_text_str_abc(loop_src).unwrap();
    let loop_prov = ViewportSyntaxProvider::prepare(Payload::Abc, &loop_abc).unwrap();
    assert!(matches!(
        loop_prov.highlight_viewport_with_cancel(&syn_req, &AtomicBool::new(false)),
        Err(Error::Budget(_))
    ));

    // Folding ABC provider.
    let fold_src = br#"fn main(input str) str {
        return "{\"document_revision\":2,\"ranges\":[{\"start_line\":0,\"end_line\":2,\"kind\":\"block\"}]}"
    }"#;
    let fold_abc = compile_text_str_abc(fold_src).unwrap();
    let fold_prov = FoldingProvider::prepare(Payload::Abc, &fold_abc).unwrap();
    let fold_req = FoldingRequest {
        document_revision: 2,
        language: "auto".into(),
        start_line: 0,
        total_lines: 4,
        text: "fn a() {\n  let x = 1\n}\n".into(),
    };
    let fold_resp = fold_prov
        .fold_with_cancel(&fold_req, &AtomicBool::new(false))
        .unwrap();
    assert_eq!(fold_resp.ranges.len(), 1);

    // Decoration ABC provider.
    let dec_src = br#"fn main(input str) str {
        return "{\"document_revision\":5,\"items\":[{\"line\":0,\"kind\":\"line_end\",\"text\":\"Alice, 2d\",\"tone\":\"muted\"}]}"
    }"#;
    let dec_abc = compile_text_str_abc(dec_src).unwrap();
    let dec_prov = DecorationProvider::prepare(Payload::Abc, &dec_abc).unwrap();
    let dec_req = DecorationRequest {
        document_revision: 5,
        language: "auto".into(),
        file_path: Some("src/a.at".into()),
        start_line: 0,
        end_line: 1,
        text: "let x = 1\n".into(),
    };
    let dec_resp = dec_prov
        .decorate_with_cancel(&dec_req, &AtomicBool::new(false))
        .unwrap();
    assert_eq!(dec_resp.items[0].text, "Alice, 2d");

    // Missing code.abc permission on Abc contribution must be rejected.
    let dir = TempDir::new().unwrap();
    let pkg_dir = dir.path().join("no_perm");
    std::fs::create_dir_all(&pkg_dir).unwrap();
    std::fs::write(pkg_dir.join("dec.abc"), &dec_abc).unwrap();
    let pac = pkg_dir.join("pac.at");
    std::fs::write(
        &pac,
        r#"{
  schema: "ape.plugin/v2"
  id: "acme.no-abc-perm"
  version: "1.0.0"
  host: "autoedit"
  contributes: [{ id: "dec", point: "editor.decoration/v1", language: "auto", suffixes: [".at"], payload: "abc", file: "dec.abc" }]
}"#,
    )
    .unwrap();
    let apkg = dir.path().join("no_perm.apepkg");
    crate::store::pack_apepkg(&pac, &pkg_dir, &apkg).unwrap();
    let pkg = crate::store::inspect_apepkg(&apkg).unwrap();
    assert!(matches!(
        ExtensionRegistry::autoedit_default().verify_package("autoedit", &pkg),
        Err(Error::Permission(_))
    ));
}

#[test]
fn lsp_utf16_coords_symbols_locations_and_formatting_validation() {
    use crate::lsp::{
        byte_offset_to_lsp_pos, lsp_pos_to_byte_offset, lsp_text_edits_to_action_batch,
        parse_lsp_document_symbols, parse_lsp_locations, path_to_file_uri,
        project_lsp_symbols_to_outline, LspPosition, MAX_LSP_SYMBOL_DEPTH,
    };
    use crate::Error;
    use std::path::Path;

    let text = "fn 你好() {\r\n    let x = \"😀\";\r\n}\r\n";
    let emoji_line = 1u32;
    // "    let x = \"" is 13 UTF-16 code units; "😀" is 2 UTF-16 code units (4 UTF-8 bytes).
    let before_emoji = lsp_pos_to_byte_offset(text, LspPosition { line: emoji_line, character: 13 }).unwrap();
    assert_eq!(&text[before_emoji..before_emoji + 4], "😀");
    let after_emoji = lsp_pos_to_byte_offset(text, LspPosition { line: emoji_line, character: 15 }).unwrap();
    assert_eq!(&text[after_emoji..after_emoji + 2], "\";");
    // Splitting surrogate pair at character 14 must return None.
    assert!(lsp_pos_to_byte_offset(text, LspPosition { line: emoji_line, character: 14 }).is_none());
    assert_eq!(
        byte_offset_to_lsp_pos(text, after_emoji),
        Some(LspPosition { line: emoji_line, character: 15 })
    );
    assert!(path_to_file_uri(Path::new("C:\\repo\\main.at")).starts_with("file:///C:/repo/main.at"));

    // Hierarchical DocumentSymbol[] + Outline projection
    let syms_json = serde_json::json!([
        {
            "name": "你好",
            "kind": 12,
            "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 2, "character": 1 } },
            "selectionRange": { "start": { "line": 0, "character": 3 }, "end": { "line": 0, "character": 5 } },
            "children": [
                {
                    "name": "x",
                    "kind": 13,
                    "range": { "start": { "line": 1, "character": 4 }, "end": { "line": 1, "character": 17 } },
                    "selectionRange": { "start": { "line": 1, "character": 8 }, "end": { "line": 1, "character": 9 } }
                }
            ]
        }
    ]);
    let syms = parse_lsp_document_symbols(&syms_json).unwrap();
    assert_eq!(syms.len(), 1);
    assert_eq!(syms[0].children.len(), 1);
    let outline = project_lsp_symbols_to_outline(text, &syms);
    assert_eq!(outline.len(), 2);
    assert_eq!(outline[0].title, "你好");
    assert_eq!(outline[0].level, 1);
    assert_eq!(outline[1].title, "x");
    assert_eq!(outline[1].level, 2);

    // Depth negative control
    let mut deep = serde_json::json!({
        "name": "leaf",
        "kind": 12,
        "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 1 } }
    });
    for _ in 0..=MAX_LSP_SYMBOL_DEPTH {
        deep = serde_json::json!({
            "name": "node",
            "kind": 12,
            "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 1 } },
            "children": [deep]
        });
    }
    assert!(matches!(
        parse_lsp_document_symbols(&serde_json::json!([deep])),
        Err(Error::Budget(_))
    ));

    // LocationLink[] + Formatting TextEdit[] validation
    let locs = parse_lsp_locations(&serde_json::json!([
        {
            "targetUri": "file:///C:/repo/main.at",
            "targetRange": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 2 } },
            "targetSelectionRange": { "start": { "line": 0, "character": 3 }, "end": { "line": 0, "character": 5 } }
        }
    ]))
    .unwrap();
    assert_eq!(locs.len(), 1);
    assert_eq!(locs[0].range.start.character, 3);

    let batch = lsp_text_edits_to_action_batch(
        text,
        5,
        &serde_json::json!([
            { "range": { "start": { "line": 1, "character": 8 }, "end": { "line": 1, "character": 9 } }, "newText": "y" }
        ]),
    )
    .unwrap();
    assert_eq!(batch.base_revision, 5);
    assert_eq!(batch.edits.len(), 1);
    assert_eq!(batch.edits[0].new_text, "y");

    // Overlapping edits must be rejected.
    let overlap = lsp_text_edits_to_action_batch(
        text,
        5,
        &serde_json::json!([
            { "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 5 } }, "newText": "a" },
            { "range": { "start": { "line": 0, "character": 3 }, "end": { "line": 0, "character": 6 } }, "newText": "b" }
        ]),
    );
    assert!(matches!(overlap, Err(Error::Result)));
}

#[test]
fn lsp_session_manager_deep_bridge_and_revoke_reap() {
    use crate::lsp::{LspPosition, LspServerSpec, LspSessionManager, CAP_PROCESS_LSP};
    use crate::{Command, ExtensionRegistry, PackageStore};
    use std::collections::BTreeSet;
    use tempfile::TempDir;

    let dir = TempDir::new().unwrap();
    let mock_py = dir.path().join("mock_lsp.py");
    std::fs::write(
        &mock_py,
        r#"import json, sys

def read_msg():
    headers = {}
    while True:
        line = sys.stdin.buffer.readline()
        if not line:
            return None
        s = line.decode("utf-8").strip()
        if not s:
            break
        if ":" in s:
            k, v = s.split(":", 1)
            headers[k.strip().lower()] = v.strip()
    n = int(headers.get("content-length", "0"))
    body = sys.stdin.buffer.read(n)
    return json.loads(body.decode("utf-8"))

def send_msg(obj):
    raw = json.dumps(obj).encode("utf-8")
    sys.stdout.buffer.write(f"Content-Length: {len(raw)}\r\n\r\n".encode("ascii") + raw)
    sys.stdout.buffer.flush()

while True:
    msg = read_msg()
    if msg is None:
        break
    method = msg.get("method")
    mid = msg.get("id")
    if method == "initialize":
        send_msg({"jsonrpc": "2.0", "id": mid, "result": {"capabilities": {"documentSymbolProvider": True}}})
    elif method == "textDocument/documentSymbol":
        send_msg({"jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": {"uri": msg["params"]["textDocument"]["uri"], "diagnostics": []}})
        send_msg({"jsonrpc": "2.0", "id": mid, "result": [{"name": "main", "kind": 12, "range": {"start": {"line": 0, "character": 0}, "end": {"line": 2, "character": 1}}, "selectionRange": {"start": {"line": 0, "character": 3}, "end": {"line": 0, "character": 7}}}]})
    elif method == "textDocument/definition":
        send_msg({"jsonrpc": "2.0", "id": mid, "result": [{"uri": msg["params"]["textDocument"]["uri"], "range": {"start": {"line": 0, "character": 3}, "end": {"line": 0, "character": 7}}}]})
    elif method == "textDocument/references":
        send_msg({"jsonrpc": "2.0", "id": mid, "result": [{"uri": msg["params"]["textDocument"]["uri"], "range": {"start": {"line": 1, "character": 2}, "end": {"line": 1, "character": 6}}}]})
    elif method == "textDocument/formatting":
        send_msg({"jsonrpc": "2.0", "id": mid, "result": [{"range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 2}}, "newText": "fn"}]})
"#,
    )
    .unwrap();

    let pkg_dir = dir.path().join("lsp_pkg");
    std::fs::create_dir_all(&pkg_dir).unwrap();
    let spec = LspServerSpec {
        id: "acme.lsp".into(),
        language: "auto".into(),
        command: PY.into(),
        args: vec!["-u".into(), "mock_lsp.py".into()],
        binary_sha256: None,
        initialization_options: None,
    };
    std::fs::write(pkg_dir.join("lsp.json"), serde_json::to_vec(&spec).unwrap()).unwrap();
    let pac = pkg_dir.join("pac.at");
    std::fs::write(
        &pac,
        r#"{
  schema: "ape.plugin/v2"
  id: "acme.lsp-pack"
  version: "1.0.0"
  host: "autoedit"
  permissions: ["process.lsp"]
  contributes: [{ id: "lsp", point: "language.lsp/v1", language: "auto", suffixes: [".at"], payload: "resource", file: "lsp.json" }]
}"#,
    )
    .unwrap();
    let apkg = dir.path().join("acme.lsp-pack.apepkg");
    crate::store::pack_apepkg(&pac, &pkg_dir, &apkg).unwrap();

    let store = PackageStore::for_host(dir.path().join("store"), "autoedit").unwrap();
    let cat = store
        .apply_with(0, Command::Install(&apkg), |pkg, _| {
            ExtensionRegistry::autoedit_default().verify_package("autoedit", pkg)
        })
        .unwrap();

    let mut mgr = LspSessionManager::new();
    let mut granted = BTreeSet::new();
    granted.insert(CAP_PROCESS_LSP.to_string());
    let gen = cat.summaries()[0].generation;
    let key = LspSessionManager::session_key("acme.lsp-pack", "auto", dir.path());

    mgr.ensure_session(
        "acme.lsp-pack",
        gen,
        &spec,
        &granted,
        Some(&[PY]),
        None,
        dir.path(),
    )
    .unwrap();
    assert_eq!(mgr.active_count(), 1);

    let doc_text = "fn main() {\n  main()\n}\n";
    let uri = "file:///C:/repo/main.at";
    mgr.sync_document(&key, uri, "auto", 1, doc_text).unwrap();
    mgr.notify_save(&key, uri, Some(doc_text)).unwrap();

    let proc = mgr.get_mut(&key).unwrap();
    let syms = proc.document_symbols(uri).unwrap();
    assert_eq!(syms.len(), 1);
    assert_eq!(syms[0].name, "main");
    let defs = proc.definition(uri, LspPosition { line: 1, character: 2 }).unwrap();
    assert_eq!(defs.len(), 1);
    let refs = proc.references(uri, LspPosition { line: 0, character: 3 }, false).unwrap();
    assert_eq!(refs.len(), 1);
    let fmt = proc.formatting(uri, 4, true, doc_text, 1).unwrap();
    assert_eq!(fmt.edits.len(), 1);

    // Revoking package kills and removes the LSP child session.
    let revoked = store.apply(cat.revision(), Command::Revoke("acme.lsp-pack")).unwrap();
    let reaped = mgr.reconcile_catalog(&revoked);
    assert_eq!(reaped, vec![key]);
    assert_eq!(mgr.active_count(), 0);
}

#[test]
fn document_event_dispatcher_hooks_debounce_and_stale_fence() {
    use crate::abi::{DocumentEvent, DocumentEventDispatcher, DocumentEventKind};
    use crate::pkg::validate_activation_event;
    use crate::{Command, ExtensionRegistry, PackageStore};
    use std::time::Duration;
    use tempfile::TempDir;

    validate_activation_event("on_did_save:.at").unwrap();
    validate_activation_event("on_did_change:auto").unwrap();
    validate_activation_event("on_did_open:*").unwrap();
    validate_activation_event("on_did_close:.rs").unwrap();
    assert!(validate_activation_event("on_did_save:../bad").is_err());

    let dir = TempDir::new().unwrap();
    let pkg_dir = dir.path().join("hook_pkg");
    std::fs::create_dir_all(&pkg_dir).unwrap();
    std::fs::write(pkg_dir.join("cmds.json"), br#"[{"id":"fmt.save","title":"Format on Save"}]"#).unwrap();
    let pac = pkg_dir.join("pac.at");
    std::fs::write(
        &pac,
        r#"{
  schema: "ape.plugin/v2"
  id: "acme.save-hook"
  version: "1.0.0"
  host: "autoedit"
  activation_events: ["on_did_save:.at", "on_did_change:auto"]
  contributes: [{ id: "cmd", point: "editor.command/v1", language: "auto", suffixes: [".at"], payload: "resource", file: "cmds.json" }]
}"#,
    )
    .unwrap();
    let apkg = dir.path().join("acme.save-hook.apepkg");
    crate::store::pack_apepkg(&pac, &pkg_dir, &apkg).unwrap();
    let store = PackageStore::for_host(dir.path().join("store"), "autoedit").unwrap();
    let cat = store
        .apply_with(0, Command::Install(&apkg), |pkg, _| {
            ExtensionRegistry::autoedit_default().verify_package("autoedit", pkg)
        })
        .unwrap();

    let mut dispatcher = DocumentEventDispatcher::with_debounce(Duration::from_secs(60));
    let c1 = dispatcher.dispatch(
        &cat,
        &DocumentEvent {
            kind: DocumentEventKind::DidChange,
            uri: "file:///a.at".into(),
            language: "auto".into(),
            suffix: ".at".into(),
            revision: 2,
            text_bytes: 10,
        },
    );
    assert_eq!(c1.dispatched_plugins, vec!["acme.save-hook"]);
    assert!(!c1.stale_skipped && !c1.debounced);

    // Older or equal revision -> stale_skipped
    let stale = dispatcher.dispatch(
        &cat,
        &DocumentEvent {
            kind: DocumentEventKind::DidChange,
            uri: "file:///a.at".into(),
            language: "auto".into(),
            suffix: ".at".into(),
            revision: 2,
            text_bytes: 10,
        },
    );
    assert!(stale.stale_skipped);
    assert!(stale.dispatched_plugins.is_empty());

    // Higher revision within 60s window -> debounced
    let debounced = dispatcher.dispatch(
        &cat,
        &DocumentEvent {
            kind: DocumentEventKind::DidChange,
            uri: "file:///a.at".into(),
            language: "auto".into(),
            suffix: ".at".into(),
            revision: 3,
            text_bytes: 12,
        },
    );
    assert!(debounced.debounced);
    assert!(debounced.dispatched_plugins.is_empty());

    // DidSave is never debounced
    let saved = dispatcher.dispatch(
        &cat,
        &DocumentEvent {
            kind: DocumentEventKind::DidSave,
            uri: "file:///a.at".into(),
            language: "auto".into(),
            suffix: ".at".into(),
            revision: 3,
            text_bytes: 12,
        },
    );
    assert_eq!(saved.dispatched_plugins, vec!["acme.save-hook"]);
}

#[test]
fn viewport_syntax_ignore_case_and_case_sensitive_default() {
    use crate::{Category, ViewportSyntaxRequest, ViewportSyntaxRules};
    let ci_json = br#"{"words":[{"word":"SELECT","category":"keyword"},{"word":"FROM","category":"keyword"}],"ignore_case":true}"#;
    let ci_rules = ViewportSyntaxRules::parse(ci_json).unwrap();
    let req = ViewportSyntaxRequest {
        document_revision: 1,
        language: "sql".into(),
        start_line: 0,
        text: "select id From users; SELECT 1".into(),
        carry_state: None,
    };
    let resp = ci_rules.highlight_viewport(&req).unwrap();
    let matched: Vec<(&str, Category)> = resp
        .tokens
        .iter()
        .map(|t| (&req.text[t.start..t.end], t.category))
        .collect();
    assert_eq!(
        matched,
        vec![
            ("select", Category::Keyword),
            ("From", Category::Keyword),
            ("SELECT", Category::Keyword),
            ("1", Category::Number),
        ]
    );

    // Default remains case-sensitive when ignore_case is omitted.
    let cs_json = br#"{"words":[{"word":"SELECT","category":"keyword"}]}"#;
    let cs_rules = ViewportSyntaxRules::parse(cs_json).unwrap();
    let cs_resp = cs_rules.highlight_viewport(&req).unwrap();
    let cs_matched: Vec<&str> = cs_resp
        .tokens
        .iter()
        .map(|t| &req.text[t.start..t.end])
        .collect();
    assert_eq!(cs_matched, vec!["SELECT", "1"]);
}

#[test]
fn autodown_registry_admits_v2_points_and_rejects_v1_syntax() {
    use crate::{
        ExtensionRegistry, FOLDING_POINT, OUTLINE_POINT, SYNTAX_POINT, SYNTAX_V2_POINT,
    };
    let reg = ExtensionRegistry::autodown_default();
    assert!(reg.get(OUTLINE_POINT).is_some());
    assert!(reg.get(SYNTAX_V2_POINT).is_some());
    assert!(reg.get(FOLDING_POINT).is_some());
    assert!(reg.get(SYNTAX_POINT).is_none());
}

fn sha256_hex_for_test(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let out = Sha256::digest(bytes);
    let mut s = String::with_capacity(64);
    for b in out {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

#[test]
fn compiler_dialect_v1_pack_sign_sideload_rollback_gc_and_negatives() {
    use crate::dialect::{
        parse_compiler_dialect_manifest, validate_compiler_dialect_permissions,
        CompilerDialectManifest, COMPILER_DIALECT_POINT, COMPILER_DIALECT_SCHEMA,
    };
    use crate::host_sdk::ApeHostSdk;
    use crate::pkg::{read_apepkg, write_apepkg};
    use crate::store::{pack_apepkg, sign_apepkg, Command};
    use crate::trust::KeyPairFile;
    use crate::{Error, PackageStore, Payload};
    use std::collections::BTreeMap;

    let tmp = tempfile::tempdir().unwrap();
    let stage = tmp.path().join("stage");
    std::fs::create_dir_all(&stage).unwrap();

    let make_pkg = |name: &str,
                    version: &str,
                    apg: &[u8],
                    apd: &[u8],
                    abc: Option<&[u8]>,
                    permissions: &[&str],
                    key: Option<(&KeyPairFile, &str)>|
     -> std::path::PathBuf {
        let dir = stage.join(format!("{name}-{version}"));
        std::fs::create_dir_all(&dir).unwrap();
        let apg_hash = sha256_hex_for_test(apg);
        let apd_hash = sha256_hex_for_test(apd);
        std::fs::write(dir.join("grammar.apg"), apg).unwrap();
        std::fs::write(dir.join("dialect.apd"), apd).unwrap();
        let (abc_entry, abc_s256, abc_b3) = if let Some(b) = abc {
            std::fs::write(dir.join("lower.abc"), b).unwrap();
            let h = sha256_hex_for_test(b);
            (Some("lower.abc".to_string()), Some(h.clone()), Some(h))
        } else {
            (None, None, None)
        };
        let mut budget = BTreeMap::new();
        budget.insert("max_fuel".to_string(), 1_000_000);
        budget.insert("max_mem_bytes".to_string(), 4 * 1024 * 1024);
        budget.insert("max_output_nodes".to_string(), 1024);
        let manifest = CompilerDialectManifest {
            schema: COMPILER_DIALECT_SCHEMA.to_string(),
            dialect_id: "age-lite".to_string(),
            grammar_id: "gid-age-lite-v1".to_string(),
            grammar_entry: "grammar.apg".to_string(),
            grammar_sha256: apg_hash.clone(),
            grammar_blake3: apg_hash,
            apd_entry: "dialect.apd".to_string(),
            apd_sha256: apd_hash.clone(),
            apd_blake3: apd_hash,
            lower_abc_entry: abc_entry,
            lower_abc_sha256: abc_s256,
            lower_abc_blake3: abc_b3,
            cte_budget: budget,
        };
        std::fs::write(
            dir.join("dialect_manifest.json"),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();
        let perms_at = permissions
            .iter()
            .map(|p| format!("\"{p}\""))
            .collect::<Vec<_>>()
            .join(", ");
        let pac = format!(
            "{{\n\
             schema: \"ape.plugin/v2\"\n\
             id: \"acme.age-lite\"\n\
             version: \"{version}\"\n\
             host: \"automan\"\n\
             host_api: \"1.0.0\"\n\
             permissions: [{perms_at}]\n\
             contributes: [\n\
               {{\n\
                 id: \"compiler-dialect\"\n\
                 point: \"compiler.dialect/v1\"\n\
                 language: \"age-lite\"\n\
                 suffixes: [\".agel\"]\n\
                 payload: \"resource\"\n\
                 file: \"dialect_manifest.json\"\n\
               }}\n\
             ]\n\
             }}\n"
        );
        let pac_path = dir.join("pac.at");
        std::fs::write(&pac_path, pac).unwrap();
        let out_pkg = tmp.path().join(format!("{name}-{version}.apepkg"));
        pack_apepkg(&pac_path, &dir, &out_pkg).unwrap();
        if let Some((kp, pub_id)) = key {
            sign_apepkg(kp, pub_id, &out_pkg).unwrap();
        }
        out_pkg
    };

    // Permission redline checks
    for forbidden in [
        "fs.workspace.read",
        "net.http:https://example.com",
        "process.task",
    ] {
        let err = validate_compiler_dialect_permissions(
            COMPILER_DIALECT_POINT,
            Payload::Resource,
            &[forbidden.to_string()],
        )
        .unwrap_err();
        assert!(matches!(err, Error::Permission(_)), "expected Permission for {forbidden}, got {err:?}");
    }
    assert!(matches!(
        validate_compiler_dialect_permissions(COMPILER_DIALECT_POINT, Payload::Abc, &[]),
        Err(Error::Compatibility(_))
    ));
    assert!(matches!(
        validate_compiler_dialect_permissions(COMPILER_DIALECT_POINT, Payload::Source, &[]),
        Err(Error::Compatibility(_))
    ));

    // Manifest cte_budget negative checks
    let bad_budget = br#"{
        "schema":"compiler.dialect.manifest/v1",
        "dialect_id":"d",
        "grammar_id":"g",
        "grammar_entry":"g.apg",
        "grammar_sha256":"0000000000000000000000000000000000000000000000000000000000000000",
        "grammar_blake3":"0000000000000000000000000000000000000000000000000000000000000000",
        "apd_entry":"d.apd",
        "apd_sha256":"1111111111111111111111111111111111111111111111111111111111111111",
        "apd_blake3":"1111111111111111111111111111111111111111111111111111111111111111",
        "cte_budget":{"unknown_key":10}
    }"#;
    assert!(matches!(
        parse_compiler_dialect_manifest(bad_budget),
        Err(Error::Manifest(_))
    ));
    let zero_budget = br#"{
        "schema":"compiler.dialect.manifest/v1",
        "dialect_id":"d",
        "grammar_id":"g",
        "grammar_entry":"g.apg",
        "grammar_sha256":"0000000000000000000000000000000000000000000000000000000000000000",
        "grammar_blake3":"0000000000000000000000000000000000000000000000000000000000000000",
        "apd_entry":"d.apd",
        "apd_sha256":"1111111111111111111111111111111111111111111111111111111111111111",
        "apd_blake3":"1111111111111111111111111111111111111111111111111111111111111111",
        "cte_budget":{"max_fuel":0}
    }"#;
    assert!(matches!(
        parse_compiler_dialect_manifest(zero_budget),
        Err(Error::Manifest(_))
    ));

    // Signed lifecycle: install -> read_dialect_bundle -> update -> rollback -> uninstall GC
    let kp = KeyPairFile::generate("k1").unwrap();
    let v1_pkg = make_pkg(
        "age-lite",
        "0.1.0",
        b"APG-V1",
        b"APD1-V1",
        Some(b"ABC-V1"),
        &[],
        Some((&kp, "acme")),
    );
    let v2_pkg = make_pkg(
        "age-lite",
        "0.2.0",
        b"APG-V2",
        b"APD1-V2",
        Some(b"ABC-V2"),
        &[],
        Some((&kp, "acme")),
    );

    // Over-privileged pack rejected fail-closed at pack_apepkg
    let bad_perm_dir = stage.join("bad-perm");
    std::fs::create_dir_all(&bad_perm_dir).unwrap();
    let pac_bad = "{\n\
        schema: \"ape.plugin/v2\"\n\
        id: \"acme.bad\"\n\
        version: \"0.1.0\"\n\
        host: \"automan\"\n\
        permissions: [\"fs.workspace.read\"]\n\
        contributes: [{\n\
            id: \"d\"\n\
            point: \"compiler.dialect/v1\"\n\
            language: \"bad\"\n\
            suffixes: [\".bad\"]\n\
            payload: \"resource\"\n\
            file: \"dialect_manifest.json\"\n\
        }]\n\
    }\n";
    std::fs::write(bad_perm_dir.join("pac.at"), pac_bad).unwrap();
    std::fs::write(bad_perm_dir.join("dialect_manifest.json"), b"{}").unwrap();
    assert!(matches!(
        pack_apepkg(
            &bad_perm_dir.join("pac.at"),
            &bad_perm_dir,
            &tmp.path().join("bad.apepkg")
        ),
        Err(Error::Permission(_))
    ));

    let store_root = tmp.path().join("host-store");
    let store = PackageStore::for_host(&store_root, "automan").unwrap();
    // Untrusted publisher rejected when require_signed=true
    let (_, t_cat) = store
        .update_trust(|t| {
            t.require_signed = true;
            Ok(())
        })
        .unwrap();
    assert!(matches!(
        store.apply(t_cat.revision(), Command::Install(&v1_pkg)),
        Err(Error::Trust(_))
    ));

    // Trust publisher key and install via ApeHostSdk::for_automan
    let (_, cat) = store
        .update_trust(|t| {
            t.add_publisher_key("acme", "k1", kp.public_key_hex.clone())?;
            Ok(())
        })
        .unwrap();
    let sdk = ApeHostSdk::for_automan(&store_root).unwrap();
    let cat1 = sdk.sideload(&v1_pkg).unwrap();
    assert_eq!(cat1.active_version("acme.age-lite"), Some("0.1.0"));
    let (_, _, _, b1) = sdk.select_dialect_bundle(".agel").unwrap().unwrap();
    assert_eq!(b1.grammar_apg, b"APG-V1");
    assert_eq!(b1.dialect_apd, b"APD1-V1");
    assert_eq!(b1.lower_abc.as_deref(), Some(&b"ABC-V1"[..]));

    // Stale expected revision must fail closed
    assert!(matches!(
        store.apply(cat.revision(), Command::Update(&v2_pkg)),
        Err(Error::Conflict(_))
    ));

    // Tampered embedded asset inside .apepkg must fail integrity check
    let tampered_pkg = tmp.path().join("tampered-v2.apepkg");
    let mut entries = read_apepkg(&v2_pkg).unwrap();
    entries.get_mut("dialect.apd").unwrap()[0] ^= 0xff;
    write_apepkg(&entries, &tampered_pkg).unwrap();
    assert!(matches!(
        sdk.update_package(&tampered_pkg),
        Err(Error::Integrity)
    ));

    // Valid update v1 -> v2, rollback v2 -> v1, uninstall & GC
    let cat2 = sdk.update_package(&v2_pkg).unwrap();
    assert_eq!(cat2.active_version("acme.age-lite"), Some("0.2.0"));
    let (_, _, _, b2) = sdk.select_dialect_bundle(".agel").unwrap().unwrap();
    assert_eq!(b2.dialect_apd, b"APD1-V2");

    let cat_rb = store
        .apply(cat2.revision(), Command::Rollback("acme.age-lite"))
        .unwrap();
    assert_eq!(cat_rb.active_version("acme.age-lite"), Some("0.1.0"));
    let (_, _, _, brb) = sdk.select_dialect_bundle(".agel").unwrap().unwrap();
    assert_eq!(brb.dialect_apd, b"APD1-V1");

    let mut sdk_mut = sdk;
    let cat_un = sdk_mut.uninstall("acme.age-lite").unwrap();
    assert_eq!(cat_un.active_version("acme.age-lite"), None);
    let remaining_blobs = std::fs::read_dir(&store_root)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".blob"))
        .count();
    assert_eq!(remaining_blobs, 0, "all dialect asset blobs must be GC'd on uninstall");
}

#[test]
fn editor_parser_v1_manifest_permissions_lifecycle_and_gc() {
    use crate::parser_point::{
        parse_editor_parser_manifest, validate_editor_parser_permissions, EditorParserManifest,
        EDITOR_PARSER_POINT, EDITOR_PARSER_SCHEMA,
    };
    use crate::pkg::{read_apepkg, write_apepkg};
    use crate::store::{pack_apepkg, sign_apepkg, Command, PackageStore, Payload};
    use crate::trust::KeyPairFile;
    use crate::{sha256_hex, Error, ExtensionRegistry};

    let tmp = tempfile::TempDir::new().unwrap();
    let store_root = tmp.path().join("store");
    let store = PackageStore::for_host(&store_root, "autoedit").unwrap();
    let kp = KeyPairFile::generate("k1").unwrap();

    let build_pkg = |dir_name: &str,
                     out_name: &str,
                     version: &str,
                     apg: &[u8],
                     sym: Option<&[u8]>,
                     perms: &[&str]| {
        let dir = tmp.path().join(dir_name);
        std::fs::create_dir_all(&dir).unwrap();
        let apg_hash = sha256_hex(apg);
        std::fs::write(dir.join("grammar.apg"), apg).unwrap();
        let (symbols_entry, symbols_sha256, symbols_blake3) = if let Some(sbytes) = sym {
            std::fs::write(dir.join("symbols.bin"), sbytes).unwrap();
            let sh = sha256_hex(sbytes);
            (Some("symbols.bin".to_string()), Some(sh.clone()), Some(sh))
        } else {
            (None, None, None)
        };
        let manifest = EditorParserManifest {
            schema: EDITOR_PARSER_SCHEMA.to_string(),
            grammar_id: "tsmini@1".to_string(),
            grammar_entry: "grammar.apg".to_string(),
            grammar_sha256: apg_hash.clone(),
            grammar_blake3: apg_hash,
            container_version: 2,
            scanner_abi: 3,
            parser_abi: 4,
            symbols_entry,
            symbols_sha256,
            symbols_blake3,
        };
        std::fs::write(
            dir.join("parser_manifest.json"),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();
        let perms_list = perms
            .iter()
            .map(|p| format!("\"{p}\""))
            .collect::<Vec<_>>()
            .join(", ");
        let pac = format!(
            "{{\n\
             schema: \"ape.plugin/v2\"\n\
             id: \"acme.tsmini\"\n\
             version: \"{version}\"\n\
             host: \"autoedit\"\n\
             host_api: \"1.0.0\"\n\
             permissions: [{perms_list}]\n\
             contributes: [\n\
               {{\n\
                 id: \"parser\"\n\
                 point: \"editor.parser/v1\"\n\
                 language: \"tsmini\"\n\
                 suffixes: [\".tsm\"]\n\
                 payload: \"resource\"\n\
                 file: \"parser_manifest.json\"\n\
               }}\n\
             ]\n\
             }}\n"
        );
        let pac_path = dir.join("plugin.atom");
        std::fs::write(&pac_path, pac).unwrap();
        let out = tmp.path().join(out_name);
        let res = pack_apepkg(&pac_path, &dir, &out);
        if res.is_ok() {
            sign_apepkg(&kp, "acme", &out).unwrap();
        }
        (out, res)
    };

    // 1. Registered on all four host registries as Resource-only
    for (host_id, reg) in [
        ("autoedit", ExtensionRegistry::autoedit_default()),
        ("autodown", ExtensionRegistry::autodown_default()),
        ("autoscape", ExtensionRegistry::autoscape_default()),
        ("automan", ExtensionRegistry::automan_default()),
    ] {
        let desc = reg.get(EDITOR_PARSER_POINT);
        assert!(
            desc.is_some_and(|d| d.host_id == host_id && d.allowed_payloads == vec![Payload::Resource]),
            "missing or wrong editor.parser/v1 descriptor for host `{host_id}`"
        );
    }

    // 2. Zero-permission & resource-only redline
    assert!(matches!(
        validate_editor_parser_permissions(EDITOR_PARSER_POINT, Payload::Resource, &["fs.workspace.read".into()]),
        Err(Error::Permission(_))
    ));
    assert!(matches!(
        validate_editor_parser_permissions(EDITOR_PARSER_POINT, Payload::Abc, &[]),
        Err(Error::Compatibility(_))
    ));
    assert!(matches!(
        validate_editor_parser_permissions(EDITOR_PARSER_POINT, Payload::Source, &[]),
        Err(Error::Compatibility(_))
    ));

    // 3. Manifest negative controls (unknown field, bad schema, bad container_version, bad path, partial symbols)
    let bad_schema = br#"{"schema":"wrong/v9","grammar_id":"g","grammar_entry":"grammar.apg","grammar_sha256":"0000000000000000000000000000000000000000000000000000000000000000","grammar_blake3":"0000000000000000000000000000000000000000000000000000000000000000","container_version":2,"scanner_abi":3,"parser_abi":4}"#;
    assert!(matches!(parse_editor_parser_manifest(bad_schema), Err(Error::Compatibility(_))));
    let bad_ver = br#"{"schema":"editor.parser.manifest/v1","grammar_id":"g","grammar_entry":"grammar.apg","grammar_sha256":"0000000000000000000000000000000000000000000000000000000000000000","grammar_blake3":"0000000000000000000000000000000000000000000000000000000000000000","container_version":9,"scanner_abi":3,"parser_abi":4}"#;
    assert!(matches!(parse_editor_parser_manifest(bad_ver), Err(Error::Compatibility(_))));
    let bad_path = br#"{"schema":"editor.parser.manifest/v1","grammar_id":"g","grammar_entry":"../evil.apg","grammar_sha256":"0000000000000000000000000000000000000000000000000000000000000000","grammar_blake3":"0000000000000000000000000000000000000000000000000000000000000000","container_version":2,"scanner_abi":3,"parser_abi":4}"#;
    assert!(matches!(parse_editor_parser_manifest(bad_path), Err(Error::Manifest(_))));
    let unknown_field = br#"{"schema":"editor.parser.manifest/v1","grammar_id":"g","grammar_entry":"grammar.apg","grammar_sha256":"0000000000000000000000000000000000000000000000000000000000000000","grammar_blake3":"0000000000000000000000000000000000000000000000000000000000000000","container_version":2,"scanner_abi":3,"parser_abi":4,"extra":true}"#;
    assert!(matches!(parse_editor_parser_manifest(unknown_field), Err(Error::Resource(_))));
    let partial_sym = br#"{"schema":"editor.parser.manifest/v1","grammar_id":"g","grammar_entry":"grammar.apg","grammar_sha256":"0000000000000000000000000000000000000000000000000000000000000000","grammar_blake3":"0000000000000000000000000000000000000000000000000000000000000000","container_version":2,"scanner_abi":3,"parser_abi":4,"symbols_entry":"symbols.bin"}"#;
    assert!(matches!(parse_editor_parser_manifest(partial_sym), Err(Error::Manifest(_))));

    // 4. Reject package requesting permissions at pack time
    let (_, bad_perm_res) =
        build_pkg("bad_perm", "bad.apepkg", "0.1.0", b"APG-1", None, &["fs.workspace.read"]);
    assert!(
        matches!(bad_perm_res, Err(Error::Permission(_))),
        "expected Error::Permission, got: {bad_perm_res:?}"
    );

    // 5. Full signed lifecycle: install -> read_editor_parser_bundle -> tamper reject -> update -> rollback -> uninstall GC
    let (v1_pkg, v1_res) = build_pkg("v1", "v1.apepkg", "0.1.0", b"APG-V1", Some(b"SYM1-V1"), &[]);
    v1_res.unwrap();
    let (v2_pkg, v2_res) = build_pkg("v2", "v2.apepkg", "0.2.0", b"APG-V2", None, &[]);
    v2_res.unwrap();

    let (_, cat0) = store
        .update_trust(|t| {
            t.add_publisher_key("acme", "k1", kp.public_key_hex.clone())?;
            Ok(())
        })
        .unwrap();
    let cat1 = store.apply(cat0.revision(), Command::Install(&v1_pkg)).unwrap();
    let (p1, c1, _) = cat1
        .select_contribution(EDITOR_PARSER_POINT, ".tsm")
        .unwrap()
        .unwrap();
    let b1 = store.read_editor_parser_bundle(&p1, &c1).unwrap();
    assert_eq!(b1.grammar_apg, b"APG-V1");
    assert_eq!(b1.symbols.as_deref(), Some(&b"SYM1-V1"[..]));

    // Tampered grammar.apg inside .apepkg fails integrity check
    let tampered = tmp.path().join("tampered.apepkg");
    let mut entries = read_apepkg(&v2_pkg).unwrap();
    entries.get_mut("grammar.apg").unwrap()[0] ^= 0xff;
    write_apepkg(&entries, &tampered).unwrap();
    assert!(matches!(
        store.apply(cat1.revision(), Command::Update(&tampered)),
        Err(Error::Integrity)
    ));

    // Update -> Rollback -> Uninstall & GC blobs
    let cat2 = store.apply(cat1.revision(), Command::Update(&v2_pkg)).unwrap();
    let (p2, c2, _) = cat2
        .select_contribution(EDITOR_PARSER_POINT, ".tsm")
        .unwrap()
        .unwrap();
    let b2 = store.read_editor_parser_bundle(&p2, &c2).unwrap();
    assert_eq!(b2.grammar_apg, b"APG-V2");
    assert!(b2.symbols.is_none());

    let cat_rb = store.apply(cat2.revision(), Command::Rollback("acme.tsmini")).unwrap();
    let (prb, crb, _) = cat_rb
        .select_contribution(EDITOR_PARSER_POINT, ".tsm")
        .unwrap()
        .unwrap();
    assert_eq!(store.read_editor_parser_bundle(&prb, &crb).unwrap().grammar_apg, b"APG-V1");

    let _ = store.apply(cat_rb.revision(), Command::Uninstall("acme.tsmini")).unwrap();
    let remaining_blobs = std::fs::read_dir(&store_root)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".blob"))
        .count();
    assert_eq!(remaining_blobs, 0, "all editor.parser/v1 asset blobs must be GC'd on uninstall");
}

#[test]
fn editor_parser_v1_symbols_asset_tamper_and_gc() {
    use crate::parser_point::{EditorParserManifest, EDITOR_PARSER_POINT, EDITOR_PARSER_SCHEMA};
    use crate::pkg::{read_apepkg, write_apepkg};
    use crate::store::{pack_apepkg, sign_apepkg, Command, PackageStore};
    use crate::trust::KeyPairFile;
    use crate::{sha256_hex, Error, ExtensionRegistry};

    let tmp = tempfile::TempDir::new().unwrap();
    let store_root = tmp.path().join("store");
    let store = PackageStore::for_host(&store_root, "autoedit").unwrap();
    let kp = KeyPairFile::generate("k1").unwrap();

    let dir = tmp.path().join("pkg");
    std::fs::create_dir_all(&dir).unwrap();
    let apg = b"APG-V2-DUMMY";
    let sym = b"SYM1-DUMMY-PAYLOAD";
    std::fs::write(dir.join("grammar.apg"), apg).unwrap();
    std::fs::write(dir.join("symbols.sym1"), sym).unwrap();

    let manifest = EditorParserManifest {
        schema: EDITOR_PARSER_SCHEMA.to_string(),
        grammar_id: "tsmini@1".to_string(),
        grammar_entry: "grammar.apg".to_string(),
        grammar_sha256: sha256_hex(apg),
        grammar_blake3: sha256_hex(apg),
        container_version: 2,
        scanner_abi: 3,
        parser_abi: 4,
        symbols_entry: Some("symbols.sym1".to_string()),
        symbols_sha256: Some(sha256_hex(sym)),
        symbols_blake3: Some(sha256_hex(sym)),
    };
    std::fs::write(
        dir.join("parser_manifest.json"),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();
    let pac = "{\n\
        schema: \"ape.plugin/v2\"\n\
        id: \"acme.tsmini-sym\"\n\
        version: \"0.1.0\"\n\
        host: \"autoedit\"\n\
        host_api: \"1.0.0\"\n\
        permissions: []\n\
        contributes: [\n\
          {\n\
            id: \"parser\"\n\
            point: \"editor.parser/v1\"\n\
            language: \"tsmini\"\n\
            suffixes: [\".ts\"]\n\
            payload: \"resource\"\n\
            file: \"parser_manifest.json\"\n\
          }\n\
        ]\n\
        }\n";
    let pac_path = dir.join("plugin.atom");
    std::fs::write(&pac_path, pac).unwrap();
    let apkg = tmp.path().join("tsmini-sym.apepkg");
    pack_apepkg(&pac_path, &dir, &apkg).unwrap();
    sign_apepkg(&kp, "acme", &apkg).unwrap();

    let (_, cat0) = store
        .update_trust(|t| {
            t.add_publisher_key("acme", "k1", kp.public_key_hex.clone())?;
            Ok(())
        })
        .unwrap();

    // Tampering 1 byte of symbols.sym1 must fail install with Error::Integrity.
    let tampered = tmp.path().join("tsmini-sym-bad.apepkg");
    let mut raw = read_apepkg(&apkg).unwrap();
    raw.get_mut("symbols.sym1").unwrap()[0] ^= 0xff;
    write_apepkg(&raw, &tampered).unwrap();
    assert!(matches!(
        store.apply(cat0.revision(), Command::Install(&tampered)),
        Err(Error::Integrity)
    ));

    // Valid install passes autoedit registry verification and exposes both assets.
    let cat1 = store.apply(cat0.revision(), Command::Install(&apkg)).unwrap();
    let (pkg, contrib, _) = cat1
        .select_contribution(EDITOR_PARSER_POINT, ".ts")
        .unwrap()
        .unwrap();
    ExtensionRegistry::autoedit_default()
        .verify_package("autoedit", &pkg)
        .unwrap();
    let bundle = store.read_editor_parser_bundle(&pkg, &contrib).unwrap();
    assert_eq!(bundle.grammar_apg, apg);
    assert_eq!(bundle.symbols.as_deref(), Some(&sym[..]));

    // Uninstall GC reclaims both grammar.apg and symbols.sym1 blobs.
    let _ = store.apply(cat1.revision(), Command::Uninstall("acme.tsmini-sym")).unwrap();
    let remaining_blobs = std::fs::read_dir(&store_root)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".blob"))
        .count();
    assert_eq!(remaining_blobs, 0, "both grammar.apg and symbols.sym1 blobs must be GC'd");
}




#[test]
fn plan1587_v01_hosting_mode_resolution_and_redlines() {
    use crate::preview::{
        resolve_effective_hosting_mode, HostingMode, HostingSpec, StateModel,
    };
    use crate::Error;

    // Stateless plugin may switch across static/cdylib/service when trusted.
    let stateless_spec = HostingSpec {
        supported: vec![HostingMode::Static, HostingMode::Cdylib, HostingMode::Service],
        default: HostingMode::Cdylib,
        abi: Some("ape.preview.cabi/v1".into()),
    };
    assert_eq!(
        resolve_effective_hosting_mode(
            Some(StateModel::Stateless),
            Some(&stateless_spec),
            None,
            true
        )
        .unwrap(),
        HostingMode::Cdylib
    );
    assert_eq!(
        resolve_effective_hosting_mode(
            Some(StateModel::Stateless),
            Some(&stateless_spec),
            Some(HostingMode::Service),
            false
        )
        .unwrap(),
        HostingMode::Service
    );
    assert_eq!(
        resolve_effective_hosting_mode(
            Some(StateModel::Stateless),
            Some(&stateless_spec),
            Some(HostingMode::Static),
            false
        )
        .unwrap(),
        HostingMode::Static
    );
    // Untrusted policy forbids in-process cdylib.
    assert!(matches!(
        resolve_effective_hosting_mode(
            Some(StateModel::Stateless),
            Some(&stateless_spec),
            Some(HostingMode::Cdylib),
            false
        ),
        Err(Error::Permission(_))
    ));
    // Unsupported override rejected.
    assert!(matches!(
        resolve_effective_hosting_mode(
            Some(StateModel::Stateless),
            Some(&stateless_spec),
            Some(HostingMode::Abc),
            true
        ),
        Err(Error::Compatibility(_))
    ));

    // shared_state and scheduled must lock to service only.
    for sm in [StateModel::SharedState, StateModel::Scheduled] {
        let bad_spec = HostingSpec {
            supported: vec![HostingMode::Cdylib, HostingMode::Service],
            default: HostingMode::Service,
            abi: None,
        };
        assert!(matches!(bad_spec.verify(Some(sm)), Err(Error::Manifest(_))));

        let service_only = HostingSpec {
            supported: vec![HostingMode::Service],
            default: HostingMode::Service,
            abi: None,
        };
        assert_eq!(
            resolve_effective_hosting_mode(Some(sm), Some(&service_only), None, true).unwrap(),
            HostingMode::Service
        );
        assert!(matches!(
            resolve_effective_hosting_mode(Some(sm), None, Some(HostingMode::Cdylib), true),
            Err(Error::Permission(_))
        ));
    }

    // Duplicate supported entries / default outside supported / bad abi rejected.
    let dup = HostingSpec {
        supported: vec![HostingMode::Cdylib, HostingMode::Cdylib],
        default: HostingMode::Cdylib,
        abi: None,
    };
    assert!(matches!(dup.verify(Some(StateModel::Stateless)), Err(Error::Manifest(_))));
    let bad_def = HostingSpec {
        supported: vec![HostingMode::Service],
        default: HostingMode::Cdylib,
        abi: None,
    };
    assert!(matches!(bad_def.verify(Some(StateModel::Stateless)), Err(Error::Manifest(_))));
    let bad_abi = HostingSpec {
        supported: vec![HostingMode::Cdylib],
        default: HostingMode::Cdylib,
        abi: Some("../evil".into()),
    };
    assert!(matches!(bad_abi.verify(Some(StateModel::Stateless)), Err(Error::Manifest(_))));
}

#[test]
fn plan1587_v02_v03_native_cdylib_trust_tiered_budget_and_gc() {
    use crate::pkg::{read_apepkg, write_apepkg, MAX_APEPKG_BYTES, MAX_APEPKG_ENTRY_BYTES};
    use crate::preview::{
        NativeArtifactEntry, NativeCdylibManifest, CAP_CODE_NATIVE_CDYLIB, CAP_PREVIEW_FILE_READ,
        EXPLORER_PREVIEW_POINT, MAX_NATIVE_CDYLIB_BYTES, NATIVE_CDYLIB_MANIFEST_SCHEMA,
    };
    use crate::store::{pack_apepkg, sign_apepkg};
    use crate::trust::KeyPairFile;
    use crate::{sha256_hex, ApeHostSdk, Error};
    use std::collections::BTreeMap;

    let tmp = tempfile::TempDir::new().unwrap();
    let store_root = tmp.path().join("store");
    let kp = KeyPairFile::generate("k1").unwrap();

    let build_native_pkg = |tag: &str,
                            version: &str,
                            bin_bytes: &[u8],
                            perms: &[&str],
                            signed: bool| {
        let dir = tmp.path().join(tag);
        std::fs::create_dir_all(dir.join("native")).unwrap();
        let rel = "native/auto_image_preview.dll";
        std::fs::write(dir.join(rel), bin_bytes).unwrap();
        let mut artifacts = BTreeMap::new();
        artifacts.insert(
            "x86_64-pc-windows-msvc".to_string(),
            NativeArtifactEntry {
                file: rel.to_string(),
                sha256: sha256_hex(bin_bytes),
            },
        );
        let manifest = NativeCdylibManifest {
            schema: NATIVE_CDYLIB_MANIFEST_SCHEMA.to_string(),
            abi: "ape.preview.cabi/v1".to_string(),
            artifacts,
        };
        std::fs::write(
            dir.join("native_manifest.json"),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();
        let perms_str = perms
            .iter()
            .map(|p| format!("\"{p}\""))
            .collect::<Vec<_>>()
            .join(", ");
        let pac = format!(
            "{{\n\
            schema: \"ape.plugin/v2\"\n\
            id: \"auto.image.preview\"\n\
            version: \"{version}\"\n\
            host: \"autoexplorer\"\n\
            host_api: \"1.0.0\"\n\
            state_model: \"stateless\"\n\
            hosting: {{\n\
              supported: [\"static\", \"cdylib\", \"service\"]\n\
              default: \"cdylib\"\n\
              abi: \"ape.preview.cabi/v1\"\n\
            }}\n\
            permissions: [{perms_str}]\n\
            contributes: [\n\
              {{\n\
                id: \"image\"\n\
                point: \"{EXPLORER_PREVIEW_POINT}\"\n\
                suffixes: [\".png\", \".jpg\"]\n\
                payload: \"native_cdylib\"\n\
                file: \"native_manifest.json\"\n\
              }}\n\
            ]\n\
            }}\n"
        );
        let pac_path = dir.join("plugin.atom");
        std::fs::write(&pac_path, pac).unwrap();
        let out = tmp.path().join(format!("{tag}.apepkg"));
        let res = pack_apepkg(&pac_path, &dir, &out);
        if res.is_ok() && signed {
            sign_apepkg(&kp, "auto_first_party", &out).unwrap();
        }
        (out, res)
    };

    // V-03: 512 KiB native/ binary passes; non-native 257 KiB and >2 MiB non-native total fail.
    let bin_v1 = vec![0xA5u8; 512 * 1024];
    let (unsigned_pkg, unsigned_res) = build_native_pkg(
        "unsigned",
        "1.0.0",
        &bin_v1,
        &[CAP_PREVIEW_FILE_READ, "ui.render", CAP_CODE_NATIVE_CDYLIB],
        false,
    );
    unsigned_res.unwrap();

    // Missing code.native_cdylib fails at pack time.
    let (_, missing_perm_res) = build_native_pkg(
        "no_perm",
        "1.0.0",
        b"FAKE-DLL",
        &[CAP_PREVIEW_FILE_READ, "ui.render"],
        false,
    );
    assert!(matches!(missing_perm_res, Err(Error::Permission(_))));

    // V-03: non-native entry 257 KiB still rejected; non-native total > 2 MiB still rejected.
    let mut bad_entry = BTreeMap::new();
    bad_entry.insert("plugin.atom".to_string(), b"x".to_vec());
    bad_entry.insert("payload.bin".to_string(), vec![1u8; MAX_APEPKG_ENTRY_BYTES + 1024]);
    assert!(matches!(
        write_apepkg(&bad_entry, &tmp.path().join("bad_entry.apepkg")),
        Err(Error::Budget("apepkg entry bytes"))
    ));
    let mut bad_total = BTreeMap::new();
    let chunk = vec![2u8; 200 * 1024];
    for i in 0..11 {
        bad_total.insert(format!("res_{i}.json"), chunk.clone());
    }
    assert!(bad_total.len() * chunk.len() > MAX_APEPKG_BYTES);
    assert!(matches!(
        write_apepkg(&bad_total, &tmp.path().join("bad_total.apepkg")),
        Err(Error::Budget("apepkg total bytes"))
    ));
    // Oversized native/ entry (> 16 MiB) rejected.
    let mut bad_native = BTreeMap::new();
    bad_native.insert(
        "native/too_big.dll".to_string(),
        vec![0u8; MAX_NATIVE_CDYLIB_BYTES + 1],
    );
    assert!(matches!(
        write_apepkg(&bad_native, &tmp.path().join("bad_native.apepkg")),
        Err(Error::Budget("apepkg entry bytes"))
    ));

    // V-02: unsigned native_cdylib rejected even with require_signed = false.
    let sdk = ApeHostSdk::for_autoexplorer(&store_root).unwrap();
    assert!(matches!(
        sdk.sideload(&unsigned_pkg),
        Err(Error::Trust(_))
    ));

    // Signed with unknown publisher rejected.
    let (signed_pkg, signed_res) = build_native_pkg(
        "signed_v1",
        "1.0.0",
        &bin_v1,
        &[CAP_PREVIEW_FILE_READ, "ui.render", CAP_CODE_NATIVE_CDYLIB],
        true,
    );
    signed_res.unwrap();
    assert!(matches!(
        sdk.sideload(&signed_pkg),
        Err(Error::Trust(_))
    ));

    // Trust publisher, verify tampered binary fails integrity check.
    sdk.store()
        .update_trust(|t| {
            t.add_publisher_key("auto_first_party", "k1", kp.public_key_hex.clone())?;
            Ok(())
        })
        .unwrap();
    let tampered_pkg = tmp.path().join("tampered_native.apepkg");
    let mut entries = read_apepkg(&signed_pkg).unwrap();
    entries
        .get_mut("native/auto_image_preview.dll")
        .unwrap()[0] ^= 0xff;
    write_apepkg(&entries, &tampered_pkg).unwrap();
    assert!(matches!(
        sdk.sideload(&tampered_pkg),
        Err(Error::Integrity)
    ));

    // Valid signed install -> read artifact -> missing target fails -> uninstall GC.
    sdk.sideload(&signed_pkg).unwrap();
    let (pkg, contrib, _) = sdk
        .select_contribution(EXPLORER_PREVIEW_POINT, ".PNG")
        .unwrap()
        .unwrap();
    let (manifest, loaded_bin) = sdk
        .store()
        .read_native_cdylib_artifact(&pkg, &contrib, "x86_64-pc-windows-msvc")
        .unwrap();
    assert_eq!(manifest.abi, "ape.preview.cabi/v1");
    assert_eq!(loaded_bin, bin_v1);
    assert!(matches!(
        sdk.store()
            .read_native_cdylib_artifact(&pkg, &contrib, "aarch64-unknown-linux-gnu"),
        Err(Error::Compatibility(_))
    ));

    // Revoking publisher key rejects re-install.
    let mut sdk_uninstalled = sdk;
    sdk_uninstalled.uninstall("auto.image.preview").unwrap();
    let blob_dir = store_root.join("hosts").join("autoexplorer");
    let remaining_blobs = std::fs::read_dir(&blob_dir)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".blob"))
        .count();
    assert_eq!(remaining_blobs, 0, "native_cdylib blobs must be GC'd on uninstall");

    sdk_uninstalled
        .store()
        .update_trust(|t| {
            t.revoke_key("auto_first_party", "k1");
            Ok(())
        })
        .unwrap();
    assert!(matches!(
        sdk_uninstalled.sideload(&signed_pkg),
        Err(Error::Permission(_))
    ));

    // BF-02 negative controls:
    // (a) Dummy 0-byte native/dummy.dll cannot lift the 2 MiB non-native total cap.
    let mut bypass_total = BTreeMap::new();
    bypass_total.insert("native/dummy.dll".to_string(), Vec::new());
    let chunk2 = vec![3u8; 200 * 1024];
    for i in 0..11 {
        bypass_total.insert(format!("res_{i}.json"), chunk2.clone());
    }
    assert!(matches!(
        write_apepkg(&bypass_total, &tmp.path().join("bypass_total.apepkg")),
        Err(Error::Budget("apepkg total bytes"))
    ));
    // Also verify read_apepkg enforces the exact same cap on a hand-crafted archive.
    {
        let mut header_entries = Vec::new();
        let mut body = Vec::new();
        for (path, bytes) in &bypass_total {
            header_entries.push(serde_json::json!({
                "path": path,
                "size": bytes.len(),
                "sha256": sha256_hex(bytes),
            }));
            body.extend_from_slice(bytes);
        }
        let header = serde_json::to_vec(&serde_json::json!({
            "schema": "ape.pkg/v2",
            "entries": header_entries,
        }))
        .unwrap();
        let mut raw = Vec::new();
        raw.extend_from_slice(crate::pkg::APEPKG_MAGIC);
        raw.extend_from_slice(&(header.len() as u32).to_le_bytes());
        raw.extend_from_slice(&header);
        raw.extend_from_slice(&body);
        let crafted = tmp.path().join("crafted_bypass_total.apepkg");
        std::fs::write(&crafted, raw).unwrap();
        assert!(matches!(
            read_apepkg(&crafted),
            Err(Error::Budget("apepkg total bytes"))
        ));
    }

    // (b) Non-binary file under native/ (e.g. native/fake.json) keeps the 256 KiB per-entry cap.
    let mut fake_native_json = BTreeMap::new();
    fake_native_json.insert(
        "native/fake.json".to_string(),
        vec![b'a'; MAX_APEPKG_ENTRY_BYTES + 1024],
    );
    assert!(matches!(
        write_apepkg(&fake_native_json, &tmp.path().join("fake_native.apepkg")),
        Err(Error::Budget("apepkg entry bytes"))
    ));

    // (c) Unsigned non-native .apepkg smuggling an unreferenced native/junk.dll is rejected.
    let smuggle_dir = tmp.path().join("smuggle");
    std::fs::create_dir_all(&smuggle_dir).unwrap();
    std::fs::write(
        smuggle_dir.join("preview.json"),
        br#"{"kind":"image","asset_handle":"tok_ok","fit":"contain"}"#,
    )
    .unwrap();
    let smuggle_pac = format!(
        "{{\n\
        schema: \"ape.plugin/v2\"\n\
        id: \"acme.smuggle\"\n\
        version: \"1.0.0\"\n\
        host: \"autoexplorer\"\n\
        host_api: \"1.0.0\"\n\
        permissions: [\"ui.render\"]\n\
        contributes: [{{ id: \"p\", point: \"{EXPLORER_PREVIEW_POINT}\", suffixes: [\".bmp\"], payload: \"resource\", file: \"preview.json\" }}]\n\
        }}\n"
    );
    let smuggle_pac_path = smuggle_dir.join("plugin.atom");
    std::fs::write(&smuggle_pac_path, smuggle_pac).unwrap();
    let smuggle_pkg = tmp.path().join("smuggle.apepkg");
    pack_apepkg(&smuggle_pac_path, &smuggle_dir, &smuggle_pkg).unwrap();
    let mut smuggle_entries = read_apepkg(&smuggle_pkg).unwrap();
    smuggle_entries.insert("native/junk.dll".to_string(), vec![0x90u8; 64 * 1024]);
    write_apepkg(&smuggle_entries, &smuggle_pkg).unwrap();
    assert!(matches!(
        sdk_uninstalled.sideload(&smuggle_pkg),
        Err(Error::Manifest(_))
    ));

    // Degenerate target triple (empty segment) rejected.
    let bad_target_manifest = serde_json::json!({
        "schema": NATIVE_CDYLIB_MANIFEST_SCHEMA,
        "abi": "ape.preview.cabi/v1",
        "artifacts": {
            "a--": { "file": "native/x.dll", "sha256": sha256_hex(b"x") }
        }
    });
    assert!(matches!(
        crate::preview::parse_native_cdylib_manifest(&serde_json::to_vec(&bad_target_manifest).unwrap()),
        Err(Error::Manifest(_))
    ));
}

#[test]
fn plan1587_v04_ui_node_image_validation() {
    use crate::ui::{validate_ui_node, ImageFit, UiNode};
    use crate::Error;

    // Valid opaque handle & /api/preview/asset/<token>
    let ok_opaque = UiNode::Image {
        asset_handle: "media:0123456789abcdef_v1".into(),
        width: Some(512),
        height: Some(384),
        fit: ImageFit::Contain,
        alt: Some("Sample photo".into()),
    };
    assert!(validate_ui_node(&ok_opaque).is_ok());

    let ok_api = UiNode::Image {
        asset_handle: "/api/preview/asset/tok-abc_123.png".into(),
        width: None,
        height: None,
        fit: ImageFit::ScaleDown,
        alt: None,
    };
    assert!(validate_ui_node(&ok_api).is_ok());

    // Disallowed schemes, traversal, base64 data URIs, unsafe markup.
    for bad_handle in [
        "",
        "http://evil.example/a.png",
        "https://evil.example/a.png",
        "https:evil.com",
        "HTTP:evil.com",
        "http:evil.com",
        "file:secret.png",
        "about:blank",
        "tauri:localhost",
        "file:///C:/secret.png",
        "data:image/png;base64,iVBORw0KGgo=",
        "blob:https://example.com/1",
        "javascript:alert(1)",
        "/api/preview/asset/../secret",
        "/api/preview/asset/.",
        "/api/preview/asset/.hidden",
        "/api/preview/asset/",
        ".",
        "../escape.png",
        ":leading",
        "trailing:",
        "<script>alert(1)</script>",
    ] {
        let node = UiNode::Image {
            asset_handle: bad_handle.into(),
            width: None,
            height: None,
            fit: ImageFit::Contain,
            alt: None,
        };
        assert!(
            matches!(validate_ui_node(&node), Err(Error::Resource(_))),
            "expected Resource error for asset_handle={bad_handle:?}"
        );
    }

    // Invalid fit rejected by serde.
    let bad_fit = br#"{"kind":"image","asset_handle":"tok_1","fit":"stretch_evil"}"#;
    assert!(serde_json::from_slice::<UiNode>(bad_fit).is_err());

    // Zero or oversized dimensions rejected.
    let bad_dim = UiNode::Image {
        asset_handle: "tok_1".into(),
        width: Some(0),
        height: None,
        fit: ImageFit::Cover,
        alt: None,
    };
    assert!(matches!(validate_ui_node(&bad_dim), Err(Error::Resource(_))));
}

#[test]
fn plan1587_v05_v06_autoexplorer_lifecycle_and_sig_v2_compat() {
    use crate::preview::{EXPLORER_PREVIEW_POINT, HostingMode, StateModel};
    use crate::store::{pack_apepkg, sign_apepkg};
    use crate::trust::KeyPairFile;
    use crate::{ApeHostSdk, Error};

    let tmp = tempfile::TempDir::new().unwrap();
    let store_root = tmp.path().join("store");
    let kp = KeyPairFile::generate("k1").unwrap();

    // Build a resource-backed explorer.preview/v1 plugin (v1, then v2 with escalated permission).
    let build_res_pkg = |tag: &str, version: &str, perms: &[&str], with_hosting: bool| {
        let dir = tmp.path().join(tag);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("preview.json"),
            br#"{"kind":"image","asset_handle":"preview_tok_1","fit":"contain"}"#,
        )
        .unwrap();
        let perms_str = perms
            .iter()
            .map(|p| format!("\"{p}\""))
            .collect::<Vec<_>>()
            .join(", ");
        let hosting_block = if with_hosting {
            "state_model: \"stateless\"\nhosting: { supported: [\"static\", \"service\"], default: \"service\" }\n"
        } else {
            ""
        };
        let pac = format!(
            "{{\n\
            schema: \"ape.plugin/v2\"\n\
            id: \"acme.preview-demo\"\n\
            version: \"{version}\"\n\
            host: \"autoexplorer\"\n\
            host_api: \"1.0.0\"\n\
            {hosting_block}\
            permissions: [{perms_str}]\n\
            contributes: [\n\
              {{\n\
                id: \"card\"\n\
                point: \"{EXPLORER_PREVIEW_POINT}\"\n\
                suffixes: [\".webp\"]\n\
                payload: \"resource\"\n\
                file: \"preview.json\"\n\
              }}\n\
            ]\n\
            }}\n"
        );
        let pac_path = dir.join("plugin.atom");
        std::fs::write(&pac_path, pac).unwrap();
        let out = tmp.path().join(format!("{tag}.apepkg"));
        pack_apepkg(&pac_path, &dir, &out).unwrap();
        sign_apepkg(&kp, "acme", &out).unwrap();
        out
    };

    // V-06: omitting state_model/hosting keeps legacy ape.sig/v2 preimage without those lines.
    let v1_no_hosting = build_res_pkg("v1_legacy", "1.0.0", &["ui.render"], false);
    let v1_with_hosting = build_res_pkg(
        "v1_hosting",
        "1.0.0",
        &["ui.render"],
        true,
    );
    let pkg_legacy = crate::store::inspect_apepkg(&v1_no_hosting).unwrap();
    let pre_legacy = String::from_utf8(pkg_legacy.signing_preimage()).unwrap();
    assert!(!pre_legacy.contains("state_model="));
    assert!(!pre_legacy.contains("hosting="));

    let pkg_hosting = crate::store::inspect_apepkg(&v1_with_hosting).unwrap();
    assert_eq!(pkg_hosting.state_model(), Some(StateModel::Stateless));
    assert_eq!(
        pkg_hosting.hosting().unwrap().default,
        HostingMode::Service
    );
    let pre_hosting = String::from_utf8(pkg_hosting.signing_preimage()).unwrap();
    assert!(pre_hosting.contains("state_model=stateless\n"));
    assert!(pre_hosting.contains("hosting=supported=service,static|default=service|abi=\n"));

    // V-05: full lifecycle via ApeHostSdk::for_autoexplorer.
    let sdk = ApeHostSdk::for_autoexplorer(&store_root).unwrap();
    sdk.store()
        .update_trust(|t| {
            t.add_publisher_key("acme", "k1", kp.public_key_hex.clone())?;
            Ok(())
        })
        .unwrap();
    sdk.sideload(&v1_with_hosting).unwrap();
    let (_, _, g1) = sdk
        .select_contribution(EXPLORER_PREVIEW_POINT, ".WEBP")
        .unwrap()
        .unwrap();

    // Revoke rejects selection with Permission, authorize restores.
    sdk.revoke("acme.preview-demo").unwrap();
    assert!(matches!(
        sdk.select_contribution(EXPLORER_PREVIEW_POINT, ".webp"),
        Err(Error::Permission(_))
    ));
    sdk.authorize("acme.preview-demo").unwrap();
    assert!(sdk
        .select_contribution(EXPLORER_PREVIEW_POINT, ".webp")
        .unwrap()
        .is_some());

    // Escalated update stays pending until approved.
    let v2_escalated = build_res_pkg(
        "v2_esc",
        "2.0.0",
        &["ui.render", "preview.file.read"],
        true,
    );
    sdk.update_package(&v2_escalated).unwrap();
    let (p_before, _, _) = sdk
        .select_contribution(EXPLORER_PREVIEW_POINT, ".webp")
        .unwrap()
        .unwrap();
    assert_eq!(p_before.version(), "1.0.0");

    sdk.approve_pending("acme.preview-demo").unwrap();
    let (p_after, _, g2) = sdk
        .select_contribution(EXPLORER_PREVIEW_POINT, ".webp")
        .unwrap()
        .unwrap();
    assert_eq!(p_after.version(), "2.0.0");
    assert!(g2 > g1);

    // Rollback restores 1.0.0 with a new generation.
    let rev = sdk.catalog().unwrap().revision();
    sdk.store()
        .apply(rev, crate::Command::Rollback("acme.preview-demo"))
        .unwrap();
    let (p_rb, _, g3) = sdk
        .select_contribution(EXPLORER_PREVIEW_POINT, ".webp")
        .unwrap()
        .unwrap();
    assert_eq!(p_rb.version(), "1.0.0");
    assert!(g3 > g2);

    // Unregistered extension point still rejected with Compatibility.
    let bad_dir = tmp.path().join("bad_point");
    std::fs::create_dir_all(&bad_dir).unwrap();
    std::fs::write(bad_dir.join("syntax.json"), b"[]").unwrap();
    let bad_pac = "{\n\
        schema: \"ape.plugin/v2\"\n\
        id: \"acme.bad-host\"\n\
        version: \"1.0.0\"\n\
        host: \"autoexplorer\"\n\
        contributes: [{ id: \"s\", point: \"editor.syntax/v1\", suffixes: [\".txt\"], payload: \"resource\", file: \"syntax.json\" }]\n\
        }\n";
    let bad_pac_path = bad_dir.join("plugin.atom");
    std::fs::write(&bad_pac_path, bad_pac).unwrap();
    let bad_apkg = tmp.path().join("bad_point.apepkg");
    pack_apepkg(&bad_pac_path, &bad_dir, &bad_apkg).unwrap();
    assert!(matches!(
        sdk.sideload(&bad_apkg),
        Err(Error::Compatibility(_))
    ));
}
