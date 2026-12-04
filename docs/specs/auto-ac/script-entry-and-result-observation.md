# 直接 AC 脚本入口、文本/对象返回值与外部 Provider 面域（PLAN-1164）

> Status: **delivered（PLAN-1164，2026-12-04）**。Owner：`experimental/ace/crates/native`（`mn-worker` / `driver` / `collections_driver` / `collections_lower`）、`experimental/ace/crates/collections-runtime`、`crates/auto-test-case` 与 `crates/auto-lang-core`（`ac_mn`）。
> 上游基础：[language-native-lane.md](language-native-lane.md)（PLAN-1163/1170）、[project.md](project.md)、[feature-organized-corpus.md](../auto-test-case/feature-organized-corpus.md)。

## 1. 范围与加法边界

本规范定义共享公共语言语料直接 AC 视图（`--target ac`，`ac/mir-native-language-v1`）在既有标量/语言车道之外的四个面域合同，**全部以加法方式接在 `ac/mir-native-language-v1` 上**：

- `ac/mir-native-scalar-v1`（标量事实面，PLAN-1144 既有 21 行）保持原样：仍只受理 `.at` 源，仍拒绝 `channel`/`result`/`foreign`/`nodes`。
- `av` / `a2r` / `a2py` / `gen1` 视图的判据与选择规则不变。

## 2. 脚本入口面域（`auto-script` / `.as`，N1）

- **结论**：`auto-script`（`.as`）属于直接 AC 语言车道义务，**无需另立新前端 profile**。PLAN-1139/1163/1168/1170 之后，`ace_core::source::adapter::compile_language_source_with_metadata` 已按模块路径扩展名（`.as` vs `.at`）统一承载脚本方言（含 `script_errors` 运行期 `TypeError` 规则）；AV、A2R 与 Gen1 均已复用该入口。
- **协议**：
  - `ac_mn` 仅对 `ac/mir-native-language-v1` 放行 `Syntax::AutoScript`（须配 `.as` 入口路径）；非语言 MN recipe（含 `ac/mir-native-scalar-v1`）继续在适配器层拒绝 `auto-script`。
  - `mn-worker` `serve_language` 接受可选字段 `source_syntax`（`"auto"` | `"auto-script"`，默认 `"auto"`）与 `source_path`（必须与 `source_syntax` 扩展名一致，错配即 `mn.worker.request` 拒绝），并将其透传至 `MnDriver::request_language_with` → `compile_language(src, module_path, caps)`。
  - `ac/mir-native-language-v1` 同样在父侧比对显式声明的 `#### stdout`（由 `stdout_hex` 解码逐字节比对）；未声明 `#### stdout` 时保持历史省略语义，不破坏既有 337 行。
- **反控**：`ac/mir-native-scalar-v1` 收到 `auto-script` 必拒；错 `stdout` 或错诊断 `stage`/`code` 必红。

## 3. 文本与对象返回值观测（`channel: text|object` + `result`，N3）

- **通道取舍（避免与 `console.stdout` 冲突）**：
  - 诸如 `legacy.04_control_flow.004_if_with_bool` 同时调用 `print("I won!")`（写 `stdout`）并返回尾值 `"succ"`（`channel: "text"`, `result: "succ"`）。若将返回值混入 guest `stdout`，会破坏 `console.stdout` 独立判据。
  - 因此返回值走 **独立、每请求随机 nonce 认证的 stderr 传输帧**（与 PLAN-1170 `MN-LANG-EXIT <nonce>` 同源安全模型，复用 `admit_lang_error_channel` 镜像读能力门）：
    `MN-LANG-RESULT <16-hex-nonce> <text|object> <hex-utf8>\n`
- **原生包装器与运行时**：
  - `collections_lower::ExitMode::DynAuto` 在语言车道且 `lang_nonce != 0` 时取代 `ExitMode::DynI32`：在只读 COFF 数据段放入规范 6 项类型指纹表（`i32` / `bool` / `nil` / `utf8` / `list<bool>` / `list<utf8>`），调用 `mn_coll_dyn_result(out, &table)`，随后 `mn_coll_drop(out)` → `mn_coll_summary()` → `ExitProcess(exit_val)`。
  - 顶层为 `i32` / `bool` 时直接以该整数退出、不写结果帧（既有整数脚本行判据零变化）；顶层为 `Str` / `List` / `Nil` 时按 AV `display_result` 规范格式写出 `channel = text` 帧并以 `0` 退出；顶层为 `Object` 时按 `{k: v}` 格式写出 `channel = object` 帧并以 `0` 退出。
  - `mn-worker` 校验 `exit_code == Some(0)` 且 `<nonce>` 匹配，从 `stderr_hex` 剥离内部传输行，并在 `ok` 中返回 `result_channel` 与 `result_text`。
- **父侧判据与反控**：
  - `author.rs` 仅允许 `ac/mir-native-language-v1` 声明 `channel: "text" | "object"`（必须配 `result`，与 `exit` / `stage` 互斥）。
  - `ac_mn` 校验 `exit_code == 0`、`result_channel` 精确相等、`result_text` UTF-8 逐字相等，并与显式 `stdout` 独立判定；声明 `exit` 却收到结果帧、声明错误 `channel` 或错 `result`、或伪造/错 nonce 帧均必红。

## 4. 运行期 Trap 观测（`D-1144-04`）

- 既有 `MN-COLL-TRAP code=<N>` 保持逐字节不变（保护 `aac-bridge` / `ac-gen1` / `collections` 既有测试）。
- 仅在 `lang_nonce != 0`（语言车道）时，`collections-runtime` 追踪触发原因（`DYN_TYPE` / `OBJECT_MISSING`）并在 `mn_coll_abort` 内附加认证行：
  `MN-LANG-TRAP <16-hex-nonce> <mn.trap.*>\n`
- `mn-worker` 仅在 `exit_code == Some(70)` 且 nonce 与白名单 trap 码均合法时将其映射为 `diagnostic.code = mn.trap.*`（`ac_mn` 映射 `Stage::Run`），并从 `stderr_hex` 剥离该内部行；非语言车道与普通标量 `exit: 70` 行为不受影响。

## 5. 外部 Provider（F1）与节点 CPU Oracle（F3）

- **Rust / C prepared provider（`19_ffi`，5 行）**：
  - 属于直接 AC 义务。`prepare_tools.py` 为 `ac/mir-native-language-v1` 同步准备 `av-providers`（`ACE_AV_PROVIDER_ROOT`），`prepare-av-providers` 同时落盘 `f0_text` 与 `parity1093_c` 的 `.dll` + 导入 `.lib` + `.descriptor.json`；日常测试内零编译。
  - `ac_mn` 校验父端白名单 `[("rust", "f0_text"), ("c", "parity1093_c")]` 与 `ACE_AV_PROVIDER_ROOT`（未设置即具名失败，不编译）；`mn-worker` 经 `ace_av::foreign_source::load_provider_for_native` 核验描述符/stamp/DLL SHA-256 并导出 `AdmittedForeign` + `.lib`/`.dll`；`driver.rs` 经 `compile_language_source_with_foreign` 编译、将 `.lib` 接入 `rust-lld` 并在运行前将 `.dll` 暂存至 PE 同目录执行真实原生调用。
  - 无权限（缺 `foreign.scalar`/`foreign.resource`）与未准入头拼写（`use.c <string.h>`）在前端 `resolve` 阶段以 `source.foreign-capability` / `source.use-rs.provider` 具名拒绝。
- **Python foreign provider（`20_script`，67 行）**：
  - **已裁定不适用（直接原生 AC 域外）**：直接原生 AC 产物为无 CPython 运行时的独立 Windows x64 PE（仅链 `kernel32.lib` 及显式静态/导入库），不内嵌 CPython 解释器；`use.py`（`foreign: { kind: "python", provider: "py" }`）由 AV 与 A2PY 车道承接（与 PLAN-1168 A2R 裁定一致）。
  - 67 行在语料中保行、保原 oracle，统一登记 `skip-issue: "AC-SCOPE-PYTHON"`、`skip-owner: "PLAN-1164"`；若显式向 `ac/mir-native-language-v1` 提交 Python foreign 请求，`mn-worker` 具名拒绝 `mn.unsupported.foreign-python`。
- **节点 CPU Oracle（`F3`，`22_domain/node-values.case.ad`，1 行）**：
  - 属于直接 AC 义务。`ac/mir-native-language-v1` 允许声明 `nodes: { Name: [texts] }`；`mn-worker` 在真实 PE 运行成功后，对含 `node` 声明的同一份源码调用共享 979 producer（`ace_av::age_h0::observe_age_h0`）产出 `ok.nodes`，由 `ac_mn` 在父侧逐节点逐文本精确比对。

## 6. PLAN-1164 冻结面域结论表（2026-12-04）

| 面域 / 批次 | 基线行数 | 结论 | 实测结果 | 备注与 Owner |
|---|---|---|---|---|
| `T-01` `ac-native` 并库 | 42 案 | 并库 20 案 + 引用/去重 22 案 | 20/20 PASS | 共享语料 `37/625/2009 → 41/645/2029`；旧 `ac-native.suite.ad` 原样保留 |
| `T-02` `auto-script`（`N1`） | 21 行 | 属于直接 AC 语言车道义务（无需新前端 profile） | 20/21 PASS；1 行越过脚本入口止于后端 `mn.unsupported.place` | `py.mixed.1133.list-pure` 保 `D-1144-01`（owner `PLAN-1068`）；零 `D-1144-N1` 残留 |
| `T-03` 文本/对象返回值（`N3`） | 18 行 | 属于直接 AC 语言车道义务（nonce 认证 `MN-LANG-RESULT` 通道） | 18/18 PASS | 与 `console.stdout` 独立判值；修复 `hir_adapter` `Stmt::Assign` `StrView` `BorrowEnd` 序；零 `D-1144-N3` 残留 |
| `T-04` Rust/C FFI（`F1`） | 5 行 | 属于直接 AC 语言车道义务（prepared provider `.lib`+`.dll` 链接） | 5/5 PASS | `f0_text` 与 `parity1093_c` 实机原生调用；日常测试零编译；零 `D-1144-F1` 残留 |
| `T-04` Python FFI（`F1`） | 67 行 | **已裁定不适用**（直接原生 PE 无 CPython 运行时） | 67/67 登记 `AC-SCOPE-PYTHON` | `owner: PLAN-1164`；直接提交返回 `mn.unsupported.foreign-python`；归 AV 与 A2PY |
| `T-04` 节点 CPU oracle（`F3`） | 1 行 | 属于直接 AC 语言车道义务（复用 979 `observe_age_h0`） | 1/1 PASS | `domain.node.1095.coexist` 增 `nodes: { Hello: ["你好"] }`；零 `D-1144-F3` 残留 |
| `T-04` 运行期 trap（`D-1144-04`） | 8 行 | 属于直接 AC 语言车道义务（nonce 认证 `MN-LANG-TRAP`） | 8/8 PASS | 保持非语言 `MN-COLL-TRAP code=N` 逐字节不变；零 `D-1144-04` 残留 |

