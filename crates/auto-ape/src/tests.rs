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
