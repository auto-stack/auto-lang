// Plan 249: unified native catalog macro expansion needs higher recursion limit
#![recursion_limit = "512"]
pub use auto_lang_core::{
    drain_store_extra_files, find_project_root, get_error_limit, get_global_runtime,
    pac_declares_dep, pac_dep_version_violation, pac_workspace_member_dir, parse,
    parse_preserve_error, resolve_module_path, script_args, set_error_limit,
    set_external_back_root, set_script_args, set_ui_host_install_hook, store_name_snake,
    strip_line_block_comments, take_use_diags, use_diag, compiler_thread_stack_size, STORE_EXTRA_FILES,
};

// Plan 565 P0: counting global allocator for memory attribution — installed
// only with `--features mem-profile`; without the feature the System
// allocator stays in place (zero cost, no extra symbols).
#[cfg(feature = "mem-profile")]
#[global_allocator]
static MEM_PROFILE_ALLOC: mem_profile::CountingAlloc = mem_profile::CountingAlloc;

pub mod api {
    // PLAN-906: Web 生成器（Axum/TypeScript）不再经语言 facade 转发——四仓
    // 零外部消费者，Man/UI/生成工程均直连 auto_web::api。Target 回归 core
    // 单源（Tauri-only，经下方 glob 再导出，`auto_lang::api::Target` 路径不变）。
    pub use auto_lang_core::api::*;
}
// PLAN-799: 解析便利层（ParserExt 对 Code/Name/Expr/Is/Arrow/OnEvents 的
// 六类 impl + Parser 耦合测试）——模型已在 auto-ast，解析注入留上层。
// PLAN-814 R3-06/R5：crate 内测试消费面（cfg(test) 门——非测试构建下的
// 未用 import 告警为假信号，R5 口径按消费方条件声明）。
#[cfg(test)]
mod ast_parse_ext {
    pub use auto_lang_core::ast_parse_ext::*;
}
pub use auto_lang_core::atom;
// PLAN-814: 实现随前端门面组迁 auto-lang-core；本 crate 保持私有（Lexer
// 不是 auto-lang 公开面——PLAN-789 合同），消费方 crate::lexer::X 不变
// （cfg(test) 门同上）。
#[cfg(test)]
mod lexer {
    pub use auto_lang_core::lexer::*;
}
// a2r Standard Library - Rust implementations of AutoLang standard types
pub use auto_lang_core::a2r_std;
// Plan 084: Unified TypeStore for type declaration management
pub use auto_lang_core::types;
// Plan 090: Parser helpers to remove Universe dependency
pub use auto_lang_core::parser_helpers;
// Plan 085: Use statement scanner for AIE + AutoCache
// PLAN-814: 单一实现迁 crates/auto-lang-core（纯 SDK 首个机制切片）；
// 旧路径 auto_lang::use_scanner::* 经再导出保类型身份（同 crate origin）。
pub use auto_lang_core::use_scanner;
// Plan 092: Dep statement scanner for Rust FFI
pub use auto_lang_core::dep_scanner;
// Plan 085 Phase 5: Module cache for incremental compilation
pub use auto_lang_core::ast;
pub use auto_lang_core::atom_error;
pub use auto_lang_core::back_prefix; // PLAN-037: launch 期作用域化模块源前缀化 overlay（桌面后端供给——un-gated，模块读点在本文核心装载链）
pub use auto_lang_core::compile;
pub use auto_lang_core::config;
pub use auto_lang_core::database;
pub use auto_lang_core::dep;
pub use auto_lang_core::error;
pub use auto_lang_core::host; // Plan 011 (MS3-B): ShellHost bridge for system()/exit()/export()
pub use auto_lang_core::mcp; // Plan 265: MCP server for AI agent interaction
pub use auto_lang_core::module_cache;
pub use auto_lang_core::stdlib_assembly;
// PLAN-906: http_file_service 执行面归 auto_web 直连（本 crate 零消费者；a2r-std 描述符单源不变）。
pub use auto_lang_core::http_service_config; // PLAN-906: 合同单源迁语言仓后改指 core（合同+槽函数不变；RateLimiter/ServiceRuntime 留 auto_web）
// PLAN-906: http_service_observability 归 auto_web 直连（本 crate 零消费者）。
// PLAN-906: http_upload_service 归 auto_web 直连（本 crate 零消费者）。
                                                                                                               // PLAN-738: stdlib 装配契约（inventory/manifest/provider 目录纯模型层）
                                                                                                               // Plan 096 Phase 0: Scenario-based compilation
                                                                                                               // Plan 768: AutoDown TestCase adapters (avm/run, a2r/emit) + runner
                                                                                                               // orchestration; depends on the dependency-light `auto-test-case` core.
pub use auto_test_cases as test_cases;
// PLAN-900：aura/ui_ast/a2ui/design_tokens/ui_gen/generator_fingerprint
// 再导出随去 auto-ui 依赖退役——单源在 auto-ui-compiler（crate 根路径
// auto_ui_compiler::* 自 PLAN-814 起即正式公开面）。
// Stage B P-5（PLAN-590）：跨仓解析序定位 auto-os 侧资产（无 feature 门——
// ui_gen/docs 管线与 CLI 的无 ui 构建形态也要消费）。
pub use auto_lang_core::os_paths;
// PLAN-044：用户级状态文件写安全（原子替换 + 跨进程锁；键级合并写在
// vm::ffi::stdlib::storage_persist，锁路径跨仓约定单源在模块头）。
pub use auto_lang_core::state_file;
// Plan 152: Server-Sent Events (SSE) 解析
pub use auto_lang_core::sse;
pub use auto_lang_core::mode;
// Plan 222: Python FFI type definitions (no pyo3 dependency)
pub use auto_lang_core::py_ffi_types;
// Plan 073 Phase 9.3: Execution engine selection
pub use crate::infer::InferenceContext;
pub use crate::type_registry::SharedTypeRegistry;
pub use auto_lang_core::hash;
pub use auto_lang_core::indexer;
pub use auto_lang_core::infer;
pub use auto_lang_core::libs;
pub use auto_lang_core::macro_;
pub use auto_lang_core::maker;
// Plan 565 P0: counting allocator + stats (only with mem-profile feature)
#[cfg(feature = "mem-profile")]
pub mod mem_profile;
pub use auto_lang_core::dialect;
pub use auto_lang_core::ownership;
use auto_lang_core::parser;
pub use auto_lang_core::query;
pub use parser::Parser; // 方言扩展体系（PR-1 基建）
                        // PLAN-778: 方言外部化最小桥面 —— 外部 crate 实现 Dialect 时的唯一解析入口。
pub use auto_lang_core::parser_bridge;
pub use dialect::DialectPriority;
pub use parser_bridge::ParserBridge;
// Plan 088 Phase 6: Type checking module for parameter passing modes
pub use auto_lang_core::patch;
pub use auto_lang_core::typeck;
// Plan 078: ModuleResolver trait for dependency resolution
pub use auto_lang_core::resolver;
pub use auto_lang_core::scope;
pub use auto_lang_core::scope_manager;
pub use auto_lang_core::symbols;
pub use auto_lang_core::target;
pub use auto_lang_core::token;
pub use auto_lang_core::trait_checker;
// Plan 087: Type registry for REPL
pub use auto_lang_core::host_runtime;
pub use auto_lang_core::s2s;
pub use auto_lang_core::type_registry;
// Plan 109: AutoDown Document Format
pub mod autodown;
pub use auto_lang_core::util;
// Plan 095: Compile-Time Execution Engine
pub use auto_lang_core::comptime;

pub use atom::{Atom, AtomReader};

// 过程宏 - 支持 AutoLang 语法的内嵌 DSL
// 这些宏接受 AutoLang 代码字符串并解析为 Atom/Node/Value 结构体
pub use auto_macros::{atom, node, value};

pub use crate::symbols::SymbolLocation;

/// Run AutoLang code using the default execution engine
///
/// **Plan 081 Phase 1**: Default engine is AutoVM (faster bytecode VM)
/// Use environment variable `AUTO_EXECUTION_ENGINE=evaluator` to switch to TreeWalker
///
/// # Environment Variable
/// Set `AUTO_EXECUTION_ENGINE=autovm` or `=evaluator` to override
///
/// # Examples
/// ```ignore
/// let result = run("1 + 2").unwrap();  // Returns "3"
/// ```
/// PLAN-779: 内建宿主能力装配（composition root——crate 根是 ui→vm 单向
/// 接线的合法层；vm core 不引用 ui）。ui 构建下装配 frame_bench adapter
/// 为**兼容默认**（F779-R2-01：仅空槽补缺、同锁原子，不覆盖调用方显式
/// set 的默认）：恢复 779 迁移前"本 crate 全部生产执行路径在 ui 构建中
/// 可观测帧通道"的既有接线（F779-R1-01——程序轨 run 管线、测试/调试/
/// ABT/配置/REPL/解释器/back-proxy 各宿主入口统一经此装配）。
/// no-ui 构建=no-op（缺席=未捕获 0 语义，外部 consumer 自行注入）。
/// PLAN-785: clipboard text adapter 同纪律并入（2925/2926——core shim
/// 已不直引 ui::clipboard；缺席槽=no-ui 迁移前 VMError 语义）。
/// PLAN-790: clipboard media adapter 同纪律并入（2934..2937——core shim
/// 已不直引 ui::clipboard_native；windows+native-clipboard 下恢复 OS 接线，
/// 其余形态缺席槽=G3 值降级，非 Windows 不伪造可用 OS）。
/// PLAN-794: scroll host adapter 同纪律并入（9900..9905 + 9922/9923——
/// core 八 shim 已不直引 ui::scroll；ui 构建恢复 controller 注册表接线，
/// 缺席槽=T-01 冻结降级臂）。
/// PLAN-802: code editor host adapter 同纪律并入（22 native 全族——core
/// shim 已不直引 ui::code_editor；code-editor 构建恢复 editor 注册表
/// 接线，缺席槽=802 T-01 冻结缺席臂）。
/// PLAN-804: 两槽并入（2927/2928 + 2938）——本入口的门同时扩为
/// `any(ui, ui-dialog)`：dialog adapter 走 ui-dialog 单门控，**ui-dialog
/// only（无 ui）构建恢复迁移前高层对话框路径**（不把 OS 实现藏在 ui
/// renderer 门后）；dnd adapter 走 windows+native-dnd 双门控（模块本身
/// 在 ui 门内=三分），缺席槽=false/VMError 同旧。

/// SDK 钩子回调臂（旧=本包安装器自注册）：provider 实装委托 runtime
/// 单点。runtime 无 renderer 构建时其安装器为 no-op，语义与旧 no-op
/// 安装器一致。（PLAN-841 T-03：文法重装臂随函数表退役删除。）


// PLAN-814 R3-01/R3-04：上层装配的进程期自注册（SDK 收集点
// UiCompatInstaller——本 crate 被链接即生效；覆盖不经漏斗的直达调用：
// 旧公开入口/native dispatch 的槽未设路径）。非 inventory 依赖添加：
// SDK 侧已依赖，本 crate 经 re-export 面使用。
// PLAN-815 T-04: `strip_line_block_comments` re-exported at crate root above.

// PLAN-900：UiCompatInstaller 进程期收集点随宿主能力装配迁
// auto-ui-runtime（其 install 单点自注册 SDK 钩子——本 crate 零 auto-ui
// 依赖后不再承担装配扇入）。

// PLAN-841 T-01/T-03：UiGrammarSource inventory 收集点随文法函数表退役
// 删除——"UI 文法恒可用"的旧默认行为由显式领域端口（parse_domain）取代；
// Core 同名语义正反控见 auto-lang-core parser 测试（plan841_*）。

#[cfg(test)]
pub(crate) mod tests; // PLAN-726 T-02: heavy_gate 机器闸门跨档共用

// Plan 370 shared test support（build_component_from_app 等）：实装与全部
// 消费测试随 ui/ 迁 auto-ui-runtime::ui_tests（PLAN-814 T-04）。

// =============================================================================
// Plan 015: AutoUI Core (feature-gated)
// =============================================================================
// PLAN-814 T-04：ui/ 运行域整体迁 auto-ui-runtime；旧路径 auto_lang::ui::*
// 经再导出保类型身份（crate::ui::x 引用零改写）。
// PLAN-900：ui 运行域再导出随去 auto-ui 依赖退役——单源在
// auto-ui-runtime（crate::ui / 根再导出面）。

// PLAN-804: 宿主 OS 能力适配层（vm core 与 ui renderer 门之外的第三
// 落点——首员 = ui-dialog 单门控的 OS 文件对话框）。crate 根是宿主接线
// 的合法层；vm core 经 vm::host_capabilities provider 接口消费，不直引
// 本层。PLAN-814 T-04 随 UI 运行域迁 auto-ui-runtime。
// PLAN-900：host_adapters 再导出退役（单源 auto-ui-runtime::host_adapters）。

// PLAN-814 T-04：UI 动态构建管线兼容再导出（原 lib.rs 根项；实装随迁
// auto-ui-runtime::dynamic_build——run 族漏斗/CLI/examples/测试树旧路径保持）。
// Plan 446 批一 (C1-2) parse 错误定位换算回归：随 positioned_parse_errors
// 实装迁 auto-ui-runtime::dynamic_build（PLAN-814 T-04）。

// os-007 avatar 家族渲染探针随 PLAN-900 迁 auto-ui（ui::dynamic 域）。
// os-007 breadcrumb 折叠环守卫随 PLAN-900 迁 auto-ui（ui::dynamic 域）。

// PLAN-614 临时探针:VM 轨模块 fn 对 Obj 嵌套 children/List/bool 参数行为
// 隔离(tree 组件族 VM 端 first-light 排障;定位后可退役)。

// PLAN-618 探针:VM 轨模块 fn 递归(filter_tree)能力验证。

// PLAN-906: plan707 真 TCP relay e2e 随 http e2e 家族迁独立探针工程
// test/fixtures/modularity/lang-web-e2e/（facade 退役 auto-web 依赖；四仓
// fixture 门驱动）。

// ---- PLAN-814：run 入口族的上层装配包装（原三处隐式扇入收敛点） ----
// ui/ui-dialog 构建下，run 管线先装兼容宿主能力（if-absent 补缺，不覆盖
// 显式默认——779/785 三级装配契约），再委托 SDK 实现；纯 SDK 消费者无
// PLAN-900：run 族兼容包装（ui 构建先装宿主能力再委托 SDK）随去
// auto-ui 依赖退役——装配扇入已归 auto-ui-runtime install 单点（其
// inventory 收集点被链接即生效），此处无条件 re-export SDK 实现，
// 消费方签名与返回类型不变。
// Legacy VM run/capture entrypoints retired in PLAN-1317.
