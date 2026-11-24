//! PLAN-116（U05 030 真语料）：`use.web component` 导入与宿主元素准入。
//!
//! 030 的 `playlist.at` 用手写的 `file_picker.vue` 做本地文件选择，写法：
//!
//! ```text
//! use.web component FilePicker from "src/front/file_picker.vue"
//! ...
//! FilePicker {
//!     trigger: .store.pick_seq,
//!     size: 0,
//!     onready: .LocalPickReady,
//!     onpick: .LocalPicked
//! }
//! ```
//!
//! 030 自己的设计文档写明两端的差别：Vue 端渲染 `display:none` 的
//! `<input type="file">`；**VM 端该组件不渲染**（`size: 0` 的占位、`onready`
//! 从不触发，`local_pick_ready` 恒 false，点按钮得到诚实降级文案）。所以 AGE
//! 面只需要：①接纳这条 import；②把该名字的视图元素当"不渲染的宿主元素"接收，
//! 不去解析成声明的子 widget。
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package;
use ace_core::source::packages::{parse_package_source_age, PackageModuleInput, PACKAGES_CAPABILITY};

fn unit(id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

fn caps() -> Vec<String> {
    vec![PACKAGES_CAPABILITY.to_string()]
}

fn parse(source: &str) -> Result<(), String> {
    parse_package_source_age(
        source,
        &caps(),
        ace_core::source::cst::FrontBudget::WORK_OWNED_64MIB,
        &ace_core::source::age_component::ComponentScenario {
            instances: 0,
            ops: Vec::new(),
        },
        0,
    )
    .map(|_| ())
    .map_err(|ds| {
        ds.iter()
            .map(|d| format!("{}: {}", d.code, d.message))
            .collect::<Vec<_>>()
            .join(" | ")
    })
}

const STORE_UNIT: &str = "store PlayerStore {\n\
    \x20   model {\n\
    \x20       var pick_seq int = 0\n\
    \x20   }\n\
    \x20   on {\n\
    \x20       .LocalPick -> {\n\
    \x20           .pick_seq = .pick_seq + 1\n\
    \x20       }\n\
    \x20   }\n\
}\n";

/// 030 `playlist.at` 的最小形：web 组件导入 + 视图里的隐藏元素。
const CONSUMER_UNIT: &str = "use player_store: PlayerStore\n\
use.web component FilePicker from \"src/front/file_picker.vue\"\n\
widget Playlist {\n\
    msg {\n\
        LocalPick,\n\
        LocalPickReady,\n\
        LocalPicked(str, str)\n\
    }\n\
    model { var n int = 0 }\n\
    view {\n\
        col {\n\
            button \"open\" {\n\
                onclick: .LocalPick\n\
            }\n\
            FilePicker {\n\
                trigger: .store.pick_seq,\n\
                size: 0,\n\
                onready: .LocalPickReady,\n\
                onpick: .LocalPicked\n\
            }\n\
        }\n\
    }\n\
    on {\n\
        .LocalPick -> { store.LocalPick() }\n\
        .LocalPickReady -> { .n = 1 }\n\
        .LocalPicked(a str, b str) -> { .n = 2 }\n\
    }\n\
}\n";

#[test]
fn p116_web_component_import_parses() {
    // parse 面（无 store 依赖）：import 语句与隐藏元素都能整项解析。
    let source = "use.web component FilePicker from \"src/front/file_picker.vue\"\n\
        widget W {\n\
        \x20   msg { Go }\n\
        \x20   model { var n int = 0 }\n\
        \x20   view {\n\
        \x20       col {\n\
        \x20           FilePicker {\n\
        \x20               size: 0\n\
        \x20           }\n\
        \x20       }\n\
        \x20   }\n\
        \x20   on { .Go -> { .n = 1 } }\n\
        }\n";
    parse(source).unwrap_or_else(|e| panic!("`use.web component` import failed: {e}"));
}

#[test]
fn p116_web_component_element_is_admitted_as_a_host_element() {
    let units = [unit("player_store", STORE_UNIT), unit("main", CONSUMER_UNIT)];
    match compile_age_package(&units, "app::main", LegacyWidgetAlias::Accept, &caps()) {
        Ok(compiled) => assert_eq!(compiled.description.components.len(), 1),
        Err(ds) => panic!(
            "web component element was not admitted: {}",
            ds.iter()
                .map(|d| format!("{}: {}", d.code, d.message))
                .collect::<Vec<_>>()
                .join(" | ")
        ),
    }
}

#[test]
fn p116_web_component_import_rejects_a_non_component_declaration() {
    // 负控：`kind`/`decl` 拼写不是 `web`/`component` 时具名拒，不放宽成通配导入。
    let bad = CONSUMER_UNIT.replace("use.web component FilePicker", "use.web widget FilePicker");
    let refused = parse(&bad).expect_err("`use.web widget` must stay refused");
    assert!(
        refused.contains("source."),
        "expected a named diagnostic, got {refused}"
    );
}
