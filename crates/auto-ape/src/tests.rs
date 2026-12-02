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
