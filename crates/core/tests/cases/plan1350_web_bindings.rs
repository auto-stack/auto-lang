//! PLAN-1350: checked Web function bindings (`use.web <fn>[, <fn>] from
//! "<path>"`) on the real AGE package entry — W1.
//!
//! The page mirrors the Reader consumer shapes (three string arguments and a
//! `Promise<string>`, zero-argument picks, a two-argument transfer, a
//! synchronous pure-Auto port). The host (AutoUI) supplies one binding per
//! (module, written path, name); every case below is the same page with one
//! fact changed, so each negative is distinguished by its diagnostic code
//! and its source position:
//!
//! - positive: synchronous pure-Auto port + asynchronous Web exports;
//! - signature: wrong argument type, too few / too many arguments, a missing
//!   `.wait`, an export whose signature the host cannot declare;
//! - resolution: a name the host did not bind, a name bound twice from two
//!   paths, a name colliding with a local declaration, a local module
//!   without the public function;
//! - targets: a compilation with no host scope, and the unchanged native
//!   foreign-declaration rule inside a Web compile.
//!
//! Clean and incremental identities agree: the bindings enter `input_hash`,
//! so a changed signature is a changed input while identical inputs keep
//! one identity.

use ace_core::atom_text::Diagnostic;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{
    compile_age_package_widget_runtime, compile_age_package_widget_runtime_web,
};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_core::source::web_imports::{
    AgeWebBinding, AgeWebHostFn, AgeWebImports, AgeWebResolution, AgeWebType,
};

const PICKER_PATH: &str = "src/front/ports/picker_mode.at";
const ENGINE_PATH: &str = "src/front/ports/engine_host.at";
const FILE_PATH: &str = "src/front/ports/file_host.at";

fn unit(id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

fn picker() -> PackageModuleInput {
    unit(
        "picker_mode",
        "pub fn usesNativeFileDialog() bool { return false }\n",
    )
}

fn reader_page() -> String {
    format!(
        "use.web mountProductEngine from \"{ENGINE_PATH}\"\n\
         use.web usesNativeFileDialog from \"{PICKER_PATH}\"\n\
         use.web pickLocalFiles, transferLocalFile, cancelActiveTransfer from \"{FILE_PATH}\"\n\
         \n\
         widget Page {{\n\
         \x20   msg {{ Load(str, str, str), Pick, Move(str) }}\n\
         \x20   model {{\n\
         \x20       note str = \"\"\n\
         \x20       ready bool = false\n\
         \x20       files str = \"[]\"\n\
         \x20   }}\n\
         \x20   on {{\n\
         \x20       .Load(a, b, c) -> {{\n\
         \x20           let result str = mountProductEngine(a, b, c).wait\n\
         \x20           .note = result\n\
         \x20           .ready = usesNativeFileDialog()\n\
         \x20       }}\n\
         \x20       .Pick -> {{\n\
         \x20           let picked str = pickLocalFiles().wait\n\
         \x20           .files = picked\n\
         \x20       }}\n\
         \x20       .Move(local_id) -> {{\n\
         \x20           let moved str = transferLocalFile(local_id, \"book\").wait\n\
         \x20           let ignored str = cancelActiveTransfer().wait\n\
         \x20           .files = moved\n\
         \x20           .note = ignored\n\
         \x20       }}\n\
         \x20   }}\n\
         \x20   view {{\n\
         \x20       text .note {{}}\n\
         \x20   }}\n\
         }}\n"
    )
}

fn export(
    export_module: &str,
    export_name: &str,
    params: &[&str],
    asynchronous: bool,
) -> AgeWebHostFn {
    AgeWebHostFn {
        export_module: export_module.into(),
        export_name: export_name.into(),
        params: params
            .iter()
            .map(|param| (param.to_string(), AgeWebType::Str))
            .collect(),
        result: AgeWebType::Str,
        asynchronous,
    }
}

fn binding(path: &str, name: &str, resolution: AgeWebResolution) -> AgeWebBinding {
    AgeWebBinding {
        module: "app::main".into(),
        path: path.into(),
        name: name.into(),
        resolution,
    }
}

/// The host bindings of the positive page: one synchronous pure-Auto port
/// and four asynchronous Web exports.
fn positive_bindings() -> AgeWebImports {
    let host = |export_name: &str, params: &[&str]| {
        AgeWebResolution::Host(export("src/front/file_host.ts", export_name, params, true))
    };
    AgeWebImports {
        bindings: vec![
            binding(
                ENGINE_PATH,
                "mountProductEngine",
                AgeWebResolution::Host(export(
                    "src/front/engine_host.ts",
                    "mountProductEngine",
                    &["sessionId", "bookId", "sourceHash"],
                    true,
                )),
            ),
            binding(
                PICKER_PATH,
                "usesNativeFileDialog",
                AgeWebResolution::Local {
                    module: "picker_mode".into(),
                },
            ),
            binding(FILE_PATH, "pickLocalFiles", host("pickLocalFiles", &[])),
            binding(
                FILE_PATH,
                "transferLocalFile",
                host("transferLocalFile", &["localId", "kind"]),
            ),
            binding(
                FILE_PATH,
                "cancelActiveTransfer",
                host("cancelActiveTransfer", &[]),
            ),
        ],
    }
}

fn compile(inputs: &[PackageModuleInput], web: &AgeWebImports) -> (String, Vec<Diagnostic>) {
    match compile_age_package_widget_runtime_web(
        inputs,
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
        web,
    ) {
        Ok(compiled) => (compiled.input_hash, Vec::new()),
        Err(diagnostics) => (String::new(), diagnostics),
    }
}

/// (code, message) of the single rejection a page must produce.
fn rejection(diagnostics: &[Diagnostic]) -> (&str, &str) {
    assert_eq!(
        diagnostics.len(),
        1,
        "expected one named rejection: {:?}",
        diagnostics
            .iter()
            .map(|d| (&d.code, &d.message))
            .collect::<Vec<_>>()
    );
    (
        diagnostics[0].code.as_str(),
        diagnostics[0].message.as_str(),
    )
}

fn at(page: &str, needle: &str) -> (usize, usize) {
    let start = page.find(needle).expect("needle present in the page");
    (start, start + needle.len())
}

/// Source position the relabelled diagnostics carry (`module:line:column`).
fn located(diagnostics: &[Diagnostic]) -> (&str, &str) {
    let (code, message) = rejection(diagnostics);
    let position = message
        .strip_prefix("app::main:")
        .and_then(|rest| rest.split_once(':'))
        .map(|(line, rest)| (line, rest.split(':').next().unwrap_or("")))
        .expect("diagnostic carries its module line and column");
    assert_ne!(position, ("", ""), "{message}");
    (code, message)
}

#[test]
fn w1_pure_auto_sync_port_and_web_exports_are_checked_together() {
    let page = reader_page();
    let web = positive_bindings();
    let compiled = compile_age_package_widget_runtime_web(
        &[unit("main", &page), picker()],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
        &web,
    )
    .unwrap_or_else(|ds| {
        panic!(
            "{:?}",
            ds.iter().map(|d| (&d.code, &d.message)).collect::<Vec<_>>()
        )
    });
    // Every Web export the checked sources call is reported once, in symbol
    // order, with the identity the consumer generates its ES import from.
    let calls: Vec<(&str, &str, &str, &str, usize, bool)> = compiled
        .web_calls
        .iter()
        .map(|call| {
            (
                call.symbol.as_str(),
                call.local.as_str(),
                call.path.as_str(),
                call.host.export_name.as_str(),
                call.host.params.len(),
                call.host.asynchronous,
            )
        })
        .collect();
    let async_engine = ace_core::source::web_imports::web_call_symbol(&export(
        "src/front/engine_host.ts",
        "mountProductEngine",
        &["sessionId", "bookId", "sourceHash"],
        true,
    ));
    assert!(
        async_engine.starts_with("auto.web.await.v1/"),
        "{async_engine}"
    );
    assert_eq!(
        calls
            .iter()
            .filter(|(_, local, ..)| *local == "mountProductEngine")
            .map(|(symbol, _, path, export_name, arity, asynchronous)| {
                (*symbol, *path, *export_name, *arity, *asynchronous)
            })
            .collect::<Vec<_>>(),
        vec![(
            async_engine.as_str(),
            ENGINE_PATH,
            "mountProductEngine",
            3,
            true
        )]
    );
    for (local, arity) in [
        ("pickLocalFiles", 0),
        ("transferLocalFile", 2),
        ("cancelActiveTransfer", 0),
    ] {
        let (_, _, _, export_name, found, asynchronous) = calls
            .iter()
            .find(|(_, name, ..)| *name == local)
            .copied()
            .unwrap_or_else(|| panic!("{local} is a checked Web call: {calls:?}"));
        assert_eq!((export_name, found, asynchronous), (local, arity, true));
    }
    assert_eq!(
        calls
            .iter()
            .filter(|(_, local, ..)| *local == "usesNativeFileDialog")
            .count(),
        0,
        "a pure-Auto port is an ordinary checked function, not a Web call"
    );
    assert_eq!(
        compiled.web_imports_digest.as_deref(),
        Some(web.digest().as_str())
    );
}

#[test]
fn w1_argument_count_and_type_are_checked_at_the_call() {
    // One argument short for the three-string engine call.
    let page = reader_page().replace(
        "mountProductEngine(a, b, c).wait",
        "mountProductEngine(a, b).wait",
    );
    let (_, diagnostics) = compile(&[unit("main", &page), picker()], &positive_bindings());
    let (code, message) = located(&diagnostics);
    assert_eq!(code, "source.use-web.argument");
    assert!(
        message.contains("expects 3 argument(s), got 2"),
        "{message}"
    );
    let (start, _) = at(&page, "mountProductEngine(a, b).wait");
    assert_eq!(diagnostics[0].span.start, start, "{message}");

    // One argument too many for the zero-argument pick.
    let page = reader_page().replace(
        "pickLocalFiles().wait",
        "pickLocalFiles(\"extra\", \"more\").wait",
    );
    let (_, diagnostics) = compile(&[unit("main", &page), picker()], &positive_bindings());
    let (code, message) = located(&diagnostics);
    assert_eq!(code, "source.use-web.argument");
    assert!(
        message.contains("expects 0 argument(s), got 2"),
        "{message}"
    );

    // A boolean where the transfer's second string belongs.
    let page = reader_page().replace(
        "transferLocalFile(local_id, \"book\").wait",
        "transferLocalFile(local_id, usesNativeFileDialog()).wait",
    );
    let (_, diagnostics) = compile(&[unit("main", &page), picker()], &positive_bindings());
    let (code, message) = located(&diagnostics);
    assert_eq!(code, "source.use-web.argument");
    assert!(message.contains("argument 2"), "{message}");
    assert!(message.contains("expects `str`, found `bool`"), "{message}");
    // The rejection covers the call expression itself.
    let (start, end) = at(&page, "transferLocalFile(local_id, usesNativeFileDialog())");
    let span = diagnostics[0].span;
    assert_eq!((span.start, span.end), (start, end), "{message}");

    // A named argument is rejected even when count and types fit.
    let page = reader_page().replace(
        "mountProductEngine(a, b, c).wait",
        "mountProductEngine(pdfsid: a, b, c).wait",
    );
    let (_, diagnostics) = compile(&[unit("main", &page), picker()], &positive_bindings());
    let (code, message) = located(&diagnostics);
    assert_eq!(code, "source.use-web.argument");
    assert!(
        message.contains("takes positional arguments only"),
        "{message}"
    );
    assert_eq!(diagnostics.len(), 1, "{:?}", diagnostics);
}

#[test]
fn w1_missing_wait_is_a_named_rejection() {
    // The engine call consumed without `.wait`.
    let page = reader_page().replace(
        "let result str = mountProductEngine(a, b, c).wait",
        "let result str = mountProductEngine(a, b, c)",
    );
    let (_, diagnostics) = compile(&[unit("main", &page), picker()], &positive_bindings());
    assert!(
        diagnostics
            .iter()
            .any(|d| d.code == "source.type-mismatch" || d.code == "source.age.await"),
        "an unwaited asynchronous call must be rejected by name: {:?}",
        diagnostics
            .iter()
            .map(|d| (&d.code, &d.message))
            .collect::<Vec<_>>()
    );

    // The asynchronous result discarded as a bare statement.
    let page = reader_page().replace(
        "let result str = mountProductEngine(a, b, c).wait\n            .note = result",
        "mountProductEngine(a, b, c)",
    );
    let (_, diagnostics) = compile(&[unit("main", &page), picker()], &positive_bindings());
    let (code, message) = located(&diagnostics);
    assert_eq!(code, "source.age.await", "{message}");
    assert!(
        message.contains("must be explicitly `.wait`ed"),
        "{message}"
    );
}

#[test]
fn w1_resolution_rejections_name_the_import() {
    // A name the host did not bind.
    let mut web = positive_bindings();
    web.bindings
        .retain(|b| !(b.path == FILE_PATH && b.name == "pickLocalFiles"));
    let page = reader_page();
    let (_, diagnostics) = compile(&[unit("main", &page), picker()], &web);
    let (code, message) = rejection(&diagnostics);
    assert_eq!(code, "source.use-web.unbound");
    assert!(message.contains("`pickLocalFiles`"), "{message}");
    assert!(message.contains(FILE_PATH), "{message}");
    let (start, end) = at(&page, "pickLocalFiles");
    assert_eq!(
        (diagnostics[0].span.start, diagnostics[0].span.end),
        (start, end)
    );

    // The same name bound from two different paths.
    let page = reader_page().replace(
        &format!("use.web mountProductEngine from \"{ENGINE_PATH}\""),
        &format!(
            "use.web mountProductEngine from \"{ENGINE_PATH}\"\nuse.web mountProductEngine from \"src/front/other.at\""
        ),
    );
    let mut web = positive_bindings();
    web.bindings.push(binding(
        "src/front/other.at",
        "mountProductEngine",
        AgeWebResolution::Host(export(
            "src/front/other.ts",
            "mountProductEngine",
            &["a", "b", "c"],
            true,
        )),
    ));
    let (_, diagnostics) = compile(&[unit("main", &page), picker()], &web);
    let (code, message) = rejection(&diagnostics);
    assert_eq!(code, "source.use-web.conflict");
    assert!(
        message.contains(ENGINE_PATH) && message.contains("src/front/other.at"),
        "{message}"
    );
    // The rejection points at the second import's name.
    let line = page
        .find("use.web mountProductEngine from \"src/front/other.at\"")
        .expect("second import present");
    let start = line + "use.web ".len();
    assert_eq!(
        (diagnostics[0].span.start, diagnostics[0].span.end),
        (start, start + "mountProductEngine".len())
    );

    // A Web import colliding with a declaration of the same module.
    let page = reader_page().replace("widget Page {", "widget Page {");
    let page = format!("{page}\nfn pickLocalFiles() str {{ return \"[]\" }}\n");
    let (_, diagnostics) = compile(&[unit("main", &page), picker()], &positive_bindings());
    let (code, message) = rejection(&diagnostics);
    assert_eq!(code, "source.use-web.duplicate");
    assert!(message.contains("pickLocalFiles"), "{message}");

    // A local module without the public function.
    let mut web = positive_bindings();
    web.bindings.retain(|b| b.name != "usesNativeFileDialog");
    web.bindings.push(binding(
        PICKER_PATH,
        "usesNativeFileDialog",
        AgeWebResolution::Local {
            module: "picker_mode".into(),
        },
    ));
    let private_picker = unit(
        "picker_mode",
        "fn usesNativeFileDialog() bool { return false }\n",
    );
    let page = reader_page();
    let (_, diagnostics) = compile(&[unit("main", &page), private_picker], &web);
    let (code, message) = rejection(&diagnostics);
    assert_eq!(code, "source.use-web.export");
    assert!(message.contains("app::picker_mode"), "{message}");

    // A local binding naming a module that is not in the closure.
    let mut web = positive_bindings();
    web.bindings.retain(|b| b.name != "usesNativeFileDialog");
    web.bindings.push(binding(
        PICKER_PATH,
        "usesNativeFileDialog",
        AgeWebResolution::Local {
            module: "missing_port".into(),
        },
    ));
    let (_, diagnostics) = compile(&[unit("main", &page), picker()], &web);
    let (code, message) = rejection(&diagnostics);
    assert_eq!(code, "source.use-web.module");
    assert!(message.contains("app::missing_port"), "{message}");

    // An export whose signature the host cannot declare.
    let mut web = positive_bindings();
    web.bindings
        .retain(|b| !(b.path == FILE_PATH && b.name == "transferLocalFile"));
    web.bindings.push(binding(
        FILE_PATH,
        "transferLocalFile",
        AgeWebResolution::Unresolved {
            reason: "parameter `options` has an object type".into(),
        },
    ));
    let (_, diagnostics) = compile(&[unit("main", &page), picker()], &web);
    let (code, message) = rejection(&diagnostics);
    assert_eq!(code, "source.use-web.signature");
    assert!(message.contains("object type"), "{message}");
}

#[test]
fn w1_targets_without_web_bindings_keep_the_named_rejections() {
    let page = reader_page();
    // No host scope at all (ordinary modules, every other target).
    let diagnostics = compile_age_package_widget_runtime(
        &[unit("main", &page), picker()],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect_err("a Web import without a host scope is rejected");
    let (code, message) = rejection(&diagnostics);
    assert_eq!(code, "source.use-web.target");
    assert!(message.contains("mountProductEngine"), "{message}");
    assert_eq!(
        diagnostics[0].span.start,
        at(&page, "use.web mountProductEngine").0
    );

    // A host scope left by a caught panic must not authorize the next
    // compilation on this thread.
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        ace_core::source::web_imports::with_web_imports(&positive_bindings(), || {
            panic!("host gave up mid-compilation");
        });
    }));
    assert!(caught.is_err(), "the closure panicked");
    let inputs = [unit("main", &page), picker()];
    let diagnostics = compile_age_package_widget_runtime(
        &inputs,
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect_err("the stale scope is gone: no host, no Web import");
    let (code, _) = rejection(&diagnostics);
    assert_eq!(code, "source.use-web.target", "{:?}", diagnostics);

    // The native foreign-declaration rule is unchanged inside a Web
    // compile: a package module still cannot carry `use.rs`.
    let foreign_port = unit(
        "picker_mode",
        "use.rs f0_text\npub fn usesNativeFileDialog() bool { return false }\n",
    );
    let (_, diagnostics) = compile(&[unit("main", &page), foreign_port], &positive_bindings());
    let (code, message) = rejection(&diagnostics);
    assert_eq!(code, "source.use-rs.surface", "{message}");
}

#[test]
fn w1_bindings_enter_the_input_identity() {
    let inputs = [unit("main", &reader_page()), picker()];
    let base = compile(&inputs, &positive_bindings());
    assert!(base.1.is_empty(), "{:?}", base.1);
    let same = compile(&inputs, &positive_bindings());
    assert_eq!(
        base.0, same.0,
        "identical sources and bindings share one identity"
    );

    // A changed signature is a changed input: a renamed parameter keeps the
    // call shape legal, so the identity comparison is on a clean compile.
    let mut changed = positive_bindings();
    for binding in &mut changed.bindings {
        if binding.name == "mountProductEngine" {
            let AgeWebResolution::Host(host) = &mut binding.resolution else {
                panic!("engine is a Web export");
            };
            host.params[0].0 = "pdfsid".into();
        }
    }
    let (changed_hash, diagnostics) = compile(&inputs, &changed);
    assert!(diagnostics.is_empty(), "{:?}", diagnostics);
    assert_ne!(base.0, changed_hash, "a changed signature is a new input");

    // A changed export identity with the same call shape.
    let mut renamed = positive_bindings();
    for binding in &mut renamed.bindings {
        if binding.name == "pickLocalFiles" {
            let AgeWebResolution::Host(host) = &mut binding.resolution else {
                panic!("pick is a Web export");
            };
            host.export_module = "src/front/file_host_v2.ts".into();
        }
    }
    let renamed = compile(&inputs, &renamed);
    assert!(renamed.1.is_empty(), "{:?}", renamed.1);
    assert_ne!(
        base.0, renamed.0,
        "a moved export changes the package identity"
    );

    // A synchronous export of the same shape is a different binding. It is
    // consumed directly: `.wait` on it is the existing named rejection.
    let mut sync = positive_bindings();
    for binding in &mut sync.bindings {
        if binding.name == "cancelActiveTransfer" {
            let AgeWebResolution::Host(host) = &mut binding.resolution else {
                panic!("cancel is a Web export");
            };
            host.asynchronous = false;
        }
    }
    let (_, diagnostics) = compile(&inputs, &sync);
    let (code, message) = located(&diagnostics);
    assert_eq!(code, "source.age.await", "{message}");
    assert!(message.contains("`.wait` needs a `~T`"), "{message}");
    let sync_page = reader_page().replace("cancelActiveTransfer().wait", "cancelActiveTransfer()");
    let sync = compile(&[unit("main", &sync_page), picker()], &sync);
    assert!(sync.1.is_empty(), "{:?}", sync.1);
    assert_ne!(base.0, sync.0);
    assert_ne!(
        positive_bindings().digest(),
        sync_bindings().digest(),
        "the binding identity itself moves with the signature"
    );
}

/// The positive bindings with `cancelActiveTransfer` synchronous.
fn sync_bindings() -> AgeWebImports {
    let mut web = positive_bindings();
    for binding in &mut web.bindings {
        if binding.name == "cancelActiveTransfer" {
            let AgeWebResolution::Host(host) = &mut binding.resolution else {
                panic!("cancel is a Web export");
            };
            host.asynchronous = false;
        }
    }
    web
}

#[test]
fn w1_incremental_modes_agree_with_the_whole_package_and_the_http_lane() {
    use ace_core::source::age_package::{
        compile_age_package_widget_runtime_lazy, compile_age_package_widget_runtime_lazy_web,
        WidgetLazyMode,
    };
    let caps = || vec![PACKAGES_CAPABILITY.to_string()];
    let single = |message: &str| WidgetLazyMode::SingleHandler {
        target_component: ("app::main".into(), "Page".into()),
        target_message: message.into(),
        hints: Default::default(),
    };
    let codes =
        |result: Result<ace_core::source::age_package::AgePackageCompilation, Vec<Diagnostic>>| {
            match result {
                Ok(_) => Vec::new(),
                Err(diagnostics) => diagnostics
                    .iter()
                    .map(|d| d.code.clone())
                    .collect::<Vec<_>>(),
            }
        };
    let described = |diagnostics: &[Diagnostic]| {
        diagnostics
            .iter()
            .map(|d| format!("{}: {}", d.code, d.message))
            .collect::<Vec<_>>()
    };
    let page = reader_page();
    let inputs = [unit("main", &page), picker()];

    // The whole-package entry AutoUI falls back to.
    let whole = compile(&inputs, &positive_bindings());
    assert!(whole.1.is_empty(), "{:?}", whole.1);

    // The incremental entry: the Web bindings apply to the handler it asks
    // for, and its verdict on a Web call is the whole package's verdict.
    let short = page.replace(
        "mountProductEngine(a, b, c).wait",
        "mountProductEngine(a, b).wait",
    );
    let short_inputs = [unit("main", &short), picker()];
    assert_eq!(
        codes(compile_age_package_widget_runtime_lazy_web(
            &short_inputs,
            "app::main",
            LegacyWidgetAlias::Accept,
            &caps(),
            &single("Load"),
            &positive_bindings(),
        )),
        vec!["source.use-web.argument".to_string()],
        "the single-handler consumer gets the same named rejection"
    );
    assert_eq!(
        codes(compile_age_package_widget_runtime_lazy_web(
            &short_inputs,
            "app::main",
            LegacyWidgetAlias::Accept,
            &caps(),
            &WidgetLazyMode::EagerAll,
            &positive_bindings(),
        )),
        vec!["source.use-web.argument".to_string()]
    );

    // CONTROL — the same handler shapes with HTTP instead of Web calls,
    // through the UNCHANGED entries. Whatever the single-handler mode does
    // with a handler that stores an awaited text, it must do the same for
    // the Web lane: this plan adds no rule of its own to that mode.
    // The pure-Auto port stays: it is an ordinary module import, not a
    // Web call.
    let http_page = page
        .lines()
        .filter(|line| !line.starts_with("use.web "))
        .collect::<Vec<_>>()
        .join(
            "
",
        )
        .replacen(
            "widget Page {",
            &format!(
                "use picker_mode: usesNativeFileDialog

widget Page {{"
            ),
            1,
        )
        .replace(
            "mountProductEngine(a, b, c).wait",
            "Http.post_json(\"/api/mount\", a)",
        )
        .replace(
            "transferLocalFile(local_id, \"book\").wait",
            "Http.post_json(\"/api/move\", local_id)",
        )
        .replace("pickLocalFiles().wait", "Http.get(\"/api/pick\")")
        .replace("cancelActiveTransfer().wait", "Http.get(\"/api/cancel\")");
    let http_inputs = [unit("main", &http_page), picker()];
    let http_caps = [
        PACKAGES_CAPABILITY.to_string(),
        ace_core::source::http_ops::HTTP_CAPABILITY.to_string(),
    ];
    let http_whole = compile_age_package_widget_runtime(
        &http_inputs,
        "app::main",
        LegacyWidgetAlias::Accept,
        &http_caps,
    );
    assert!(
        http_whole.is_ok(),
        "the HTTP control page is a whole package: {:?}",
        described(&http_whole.err().unwrap_or_default())
    );
    let http_single = codes(compile_age_package_widget_runtime_lazy(
        &http_inputs,
        "app::main",
        LegacyWidgetAlias::Accept,
        &http_caps,
        &single("Load"),
    ));
    let web_single = compile_age_package_widget_runtime_lazy_web(
        &inputs,
        "app::main",
        LegacyWidgetAlias::Accept,
        &caps(),
        &single("Load"),
        &positive_bindings(),
    );
    let web_single_codes = match &web_single {
        Ok(_) => Vec::new(),
        Err(diagnostics) => diagnostics
            .iter()
            .map(|d| d.code.clone())
            .collect::<Vec<_>>(),
    };
    assert_eq!(
        web_single_codes, http_single,
        "the single-handler mode treats the Web lane exactly as the HTTP lane"
    );
    eprintln!(
        "PLAN-1350 W1 verdict: single-handler(Load) HTTP control={http_single:?} Web={web_single_codes:?}"
    );
    if let Ok(compiled) = &web_single {
        let runtime = &compiled.widget_runtime[0];
        assert!(
            runtime.handlers.iter().any(|h| h.message == "Load")
                || !runtime.lazy_handlers.is_empty(),
            "the requested handler was compiled: {:?}",
            runtime
                .handlers
                .iter()
                .map(|h| &h.message)
                .collect::<Vec<_>>()
        );
        assert!(
            compiled
                .web_calls
                .iter()
                .any(|call| call.local == "mountProductEngine"),
            "{:?}",
            compiled
                .web_calls
                .iter()
                .map(|c| &c.local)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            compiled.web_imports_digest.as_deref(),
            Some(positive_bindings().digest().as_str())
        );
        // The startup mode AutoUI uses leaves the page's handlers lazy
        // (none is an eager seed); the bindings still travel with it.
        let startup = compile_age_package_widget_runtime_lazy_web(
            &inputs,
            "app::main",
            LegacyWidgetAlias::Accept,
            &caps(),
            &WidgetLazyMode::LazyStartup,
            &positive_bindings(),
        )
        .expect("the startup compile takes the Web bindings");
        assert_eq!(
            startup.web_imports_digest.as_deref(),
            Some(positive_bindings().digest().as_str())
        );
    }
}
