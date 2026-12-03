use crate::store::pack;
use crate::{Category, Command, PackageStore, Rules, Token, MAX_RULES, MAX_TOKENS};
use std::fs;
use std::path::{Path, PathBuf};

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
