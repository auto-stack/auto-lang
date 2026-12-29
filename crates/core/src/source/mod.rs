//! Auto source-subset frontends for the `auto.source.core-i32.draft`
//! (PLAN-745) and `auto.source.scalar-i32.draft` (PLAN-767) profiles.
//!
//! Pipeline position (plan §2): `.at` source → S0 spanned tokens/AST
//! (this module: `lexer`/`ast`/`parser`) → signature pre-registration,
//! lexical name resolution and exact type checking (`resolve`, `typecheck`)
//! → Atom text emission with a generated-token → source-span map
//! (`adapter`) → the existing Schema binder (`crate::descriptor`) and
//! semantic verifier (`crate::verify`).
//!
//! The frontend is purely syntactic here: it accepts the statement-oriented
//! grammar of the plan §5.2 with byte spans into the original source and
//! rejects excluded-surface constructs with `source.*` diagnostics at stage
//! `text`. Which operator/loop surface a parse accepts is selected by the
//! explicit [`SourceProfile`] — the core profile's accept/reject sets are
//! unchanged by the scalar profile's wider surface.

pub mod adapter;
pub mod age_component;
pub mod age_h0;
/// PLAN-981（IF-981-MODULE）：AGE 多模块包前门。
pub mod age_package;
/// PLAN-981（IF-981-ORIGINAL）：AGE 资源服务的源侧 typed 声明。
pub mod age_resources;
pub mod ast;
pub(crate) mod closure_capture;
pub mod closures_context;
pub mod closures_fn;
/// PLAN-982（B-CONFIG-I）：配置文档面 —— 顶层文档语句序列物化为**一个**顺序
/// 入口的 source 前门（`auto.source.config-document.v1`）。
pub mod config_document;
/// PLAN-982（B-CONFIG-I）：配置文档源级原语目录（`config.document/1`）。
pub mod config_ops;
pub mod console;
pub mod http_ops;
pub mod json_ops;
pub mod shell_ops;
pub mod widget_host_ops;
pub mod cst;
pub mod decl_env;
pub mod domain;
// PLAN-980（IF-980-FIELDS）：字段级投影完整性清单的通用机制（接既有
// mapping_complete/component_coverage 的字段粒度层）。
pub mod field_manifest;
pub mod fstr;
/// PLAN-1080：普通 Auto 面无类型签名补全遍（parse 与 resolve 之间）。
pub(crate) mod infer;
/// Phase 2 (`SP2-B`): Tier A module declaration skeleton scanner & incremental index.
pub mod item_tree;
pub mod json_encode_synth;
pub mod map_synth;
#[cfg(any(test, feature = "legacy-syntax-oracle"))]
pub mod lexer;
pub mod modules;
pub mod packages;
pub mod parser;
pub mod platform_io;
pub mod py;
mod record_expansion;
pub mod resolve;
/// PLAN-1350：受检 Web 函数绑定（`use.web <fn> from "<path>"` 的宿主绑定与包计划）。
pub mod web_imports;
pub mod sched_desugar;
/// PLAN-1124：单文件标准库嫁接的按名引用分析（JSON/CSV 公开名）。
pub mod stdlib_refs;
/// Phase 3 (`SP3-A`): content-addressed global type interner across all 26 `VT` variants.
pub mod type_interner;
pub mod typecheck;

pub use adapter::{
    compile_aggregates_source, compile_aggregates_source_with_foreign, compile_closures_source,
    compile_closures_source_incremental, compile_collections_source, compile_entry_unit_source,
    compile_host_console_source, compile_language_source, compile_language_source_with_foreign,
    compile_numeric_source, compile_parts, compile_parts_with, compile_program_parts,
    compile_record_source, compile_scalar_source, compile_scheduler_source, compile_source,
    compile_text_record_source, compile_text_source, emit_collections_function_batch,
    emit_function_body, emit_resolved_module_parts, emit_resolved_packages_parts,
    emit_resolved_packages_parts_profile, emit_resolved_parts, prepare_candidate_document,
    prepare_function_candidate, prepare_module_candidate, BodyEmitReceipt, ClosuresFrontendLedger,
    CompiledSource, FnCandidate, SourceParts, RUNTIME_TEXT_CAPABILITY,
};
/// PLAN-982（B-CONFIG-I）：配置文档前门（文档行 → 单顺序入口）。
pub use config_document::{
    compile_config_document, compile_config_document_with_injection, config_profile_refusal,
    parse_config_document, ConfigArg, ConfigBody, ConfigDocumentFront, ConfigDocumentSyntax,
    ConfigFor, ConfigIf, ConfigLine, ConfigNode, ConfigNodeId, ConfigPair, ConfigPairValue,
    ConfigVar, InjectValue, CONFIG_DOCUMENT_DOMAIN, CONFIG_DOCUMENT_ENTRY_NAME,
    CONFIG_DOCUMENT_HIDDEN_PREFIX, CONFIG_DOCUMENT_VALUE_SCHEMA,
};
pub use item_tree::{
    scan_module_item_tree, stub_untouched_handlers, BodySlice, ContentHash, ExportEntry,
    ExportKind, HandlerSkeleton, IncrementalPackageIndex, LocalSpan, ModuleItemTree,
    ModuleUpdateDiff, NegativeDep,
};
pub use parser::{parse_program, parse_program_with};
// PLAN-929（T-10）：旧手写 parser 面（整源/三片段/词法）退役为差分 oracle——
// 仅测试/`legacy-syntax-oracle` feature 可见（编译期不可达=退役门）。
#[cfg(any(test, feature = "legacy-syntax-oracle"))]
pub use parser::{
    parse_closure_fragment, parse_function_fragment, parse_method_fragment,
    parse_program_with_handwritten, parser_is_oracle_gated,
};
pub use type_interner::{GlobalTypeInterner, PortableType, TypeId};
pub use resolve::{
    env_fn_body_identity, env_fn_count, env_fn_names, env_fn_regions, env_free_fn_index,
    env_method_index, env_note_cold_walks, recheck_function, resolve_closures_cached, resolve_env,
    resolve_env_with_supply, resolve_with, resolve_with_view, CachedOwner, CheckedEnv,
    ClosuresOwnerCache, ResolvedFn,
    ResolvedProgram, VT,
};
pub use typecheck::{check_body_in, typecheck_with, typecheck_with_skip};

pub use ace_source_ast::profile::{
    SourceProfile, AGE_COMPONENT_SOURCE_PROFILE, AGE_H0_SOURCE_PROFILE,
    AGE_PACKAGE_SOURCE_PROFILE, AGGREGATES_SOURCE_PROFILE, AUTO_SOURCE_ADMISSION_CAP,
    AUTO_SOURCE_PROFILE, CLOSURES_SOURCE_PROFILE, COLLECTIONS_SOURCE_PROFILE,
    CONFIG_DOCUMENT_SOURCE_PROFILE, ENTRY_UNIT_SOURCE_PROFILE, HOST_CONSOLE_SOURCE_PROFILE,
    NUMERIC_SOURCE_PROFILE, RECORD_SOURCE_PROFILE, SCALAR_SOURCE_PROFILE,
    SCHEDULER_SOURCE_PROFILE, SOURCE_PROFILE, TEXT_RECORD_SOURCE_PROFILE, TEXT_SOURCE_PROFILE,
};

/// Capability that activates the closed set of test-only trace intrinsics.
pub const TRACE_CAPABILITY: &str = "hir.test.trace.v1";

/// PLAN-962: document-level capability every aggregates-profile document
/// requires. It is the single admission key downstream verifiers use to
/// widen the frozen 822 one-layer element domain (nested List, composite
/// record/variant payloads): documents without it keep the strict
/// collections/closures admission byte-for-byte.
pub const AGGREGATES_ADMISSION_CAP: &str = "av.aggregates/1";

/// Map a source-level callee name to its intrinsic symbol. These names
/// resolve only when the caller provided [`TRACE_CAPABILITY`], and user
/// functions and locals always win over them.
pub fn trace_intrinsic(callee: &str) -> Option<&'static str> {
    match callee {
        "mark_a" => Some("hir.test.mark_a"),
        "mark_b" => Some("hir.test.mark_b"),
        _ => None,
    }
}

/// PLAN-936 (T-04): capability that activates the closed set of CT meta
/// query intrinsics (`ct_field_count` / `ct_has_field`). Defaults to
/// CLOSED; these names are PROTECTED on the CT face — with the capability
/// granted, a user declaration of the same name is a named conflict (it
/// never silently shadows the query).
pub const META_CAPABILITY: &str = "cte.meta.fields/v1";

/// Selecting method implementations is separate from reading field metadata.
pub const METHOD_CAPABILITY: &str = "cte.meta.methods/v1";

/// Map a source-level callee name to its meta-query intrinsic symbol
/// (PLAN-936 §5.2). The type/field operands are QUERY SELECTORS, never
/// runtime values: they are validated at bind and consumed by the CT
/// query layer; only i32/bool values ever reach the AV.
pub fn meta_intrinsic(callee: &str) -> Option<&'static str> {
    match callee {
        "ct_field_count" => Some("cte.meta.field_count"),
        "ct_has_field" => Some("cte.meta.has_field"),
        _ => None,
    }
}

