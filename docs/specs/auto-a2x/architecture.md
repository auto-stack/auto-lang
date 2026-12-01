# auto-a2x 架构（视图/准备/目标契约与依赖方向）

> 状态：active（AX-A＋AX-B 形态）。ADR 级约定，源自 PLAN-892（Design 51
> §3）与 PLAN-902（Design 51 §5.3）。

## 数据流（AX-A 交付形态）

```
.at 源 + 显式 source profile
  → ac-core 前端（compile_source / compile_scalar_source / 暖路径 FnCandidate）
  → SemanticView（双域准入 + 声明事实 + 逐 body 防御走查）
  → FunctionPlan / 语义指纹（target 中立；span/名字/表序排除）
  → 目标 provider（a2x-rust：lower → print → 四文件集 + manifest）
  → 父侧判决（golden 逐字节 / 显式 certify 真编译运行）
```

## 关键裁定（ADR）

1. **不复制前端/执行器/ownership 分析**：共享 core 只消费已验证 HIR 与
   凭证；不通过运行 AV 取得转译产物；`emit_function_body` 只发 env 当前
   语义，编辑体在候选 parts（828 合同）。单函数片段视图按凭证准入
   （`SemanticView::from_parts`），其余 def 为签名-only ExternalFn（AX-B
   起 ExternalFn 携带验证 param modes）；**text/text-record 单体凭证=
   `verify_text_function`（携自身 BodyResourcePlan，排他种子来自保留环境），
   record 域沿 `verify_function_ref`（方法体 receiver=params[0] 同源）**。
   资源/模式事实出口见 [checked-resource-facts](checked-resource-facts.md)；
   凭证按声明上下文修订指纹绑定（`a2x.credential`）。
2. **身份按源名（名义）**：自由函数 Rust 名 `fn_<源名>`、方法 owner 限定
   `mt_<Owner>_<名>`——def 表索引跨整模块/单函数 bundle 漂移（F-828-R1），
   索引不可作跨 bundle 身份；模块内源名唯一；同布局异 owner record 是不同
   名义类型（上下文指纹与语义指纹均按名义+形状混入）。
3. **求值顺序是事实不是配置**：`Call.eval_args` 为源序（各求值一次），
   `bindings` 为落位图；目标按源序钉临时后按 binding 落位，不得反推。
   短路 `Logical` 降为惰性 if 表达式（RHS 临时在分支内）。owned 临时
   的释放同样锚定真实消费者（pin/语句根后作用域释放、侧块自责、move
   按值转移）——细则见
   [temporary-consumer-lifetime](temporary-consumer-lifetime.md)（PLAN-931
   关闭 D-925-2；Rust 打印轴随之外移 `a2x-print/2`，旧片段永不命中）。
4. **具名拒绝优先**：一切准入失败是 `A2xReject`（`a2x.*` 稳定码），与
   resource/infra 分列；防御深度预算具名 `a2x.too-deep`（400）。
5. **span 是可观测非身份**：source map v1（def origin → 生成注释 + manifest
   functions[]）；span/空白/表序不入语义指纹。

## 依赖方向（机械断言：boundaries 测试）

```
a2x-core   → auto-ac-prototype（HIR/verify/source 只读）
a2x-rust   → a2x-core
a2x-store  → a2x-core, a2x-rust, ac-artifact-probe（783 store 只读复用）
a2x-probe  → 以上全部（+windows-sys 仅 cfg(windows) 内存计数、serde_json 协议）
根 workspace ⇏ 任何 a2x crate（实验栈不入产品 workspace；消费经预构建 worker 进程）
```

## Collections 域与 AX-C（PLAN-904）

- `SemanticView` 准入扩至 collections 域（`Ty::List(u32)`/`Ty::Variant(u32)`/
  `Ty::Unit`；名义 variant 表/臂序=disc；受限 Str 面+record 构造/字段读+List/Variant
  节点集）。语义指纹增量 gated（902/892 字节不动）：list/variant op 标签、名义 digest
  闭包（变体臂+载荷传递图+list 元素）、`eval` 语句。
- 声明 required 闭包：候选 fragment 的 manifest/文件集绑定全部必需类型与片段；类型/
  元素/臂序/mode/被调事实变化失效，等价表序稳定。
- 配置分层失效：语义层 target 中立；目标 runtime/printer 变化→目标片段/manifest 失效；
  工具/认证配置变化→证书 STALE（execution_config 为证书键材）。
- **恢复边界（PLAN-931 记录）**：`restore_source_bound` 的 record-text/
  collections 纯恢复锚仍 C 目标 only；Rust record-text 无来源绑定锚，
  其 restore→首编辑无预热链待增量恢复线（PLAN-929）交付接缝后联验，
  现状不得宣称"Rust source-bound 纯恢复已证明"。

## PLAN-921：目标 provider 接缝（session 去目标耦合）

- `a2x-store` 不再 import 任何 `ace-a2x-rust`/`ace-a2x-c` 项：fragment
  key 目标尾字段、片段生产（miss 批量、miss_slots 保 loop 位序=冻结字节
  序）、runtime 文本选择、prelude seed（RT/COLL 记录表无损行式编解码）与
  fileset 装配全部经 `Box<dyn TargetProvider>` 委托。
- Rust 侧迁移是**字节同一**的（AXR1..3 键字段序 lang/edition/backend/
  backend_version/runtime_sha256/print_version 逐字保留；wrapper/manifest
  格式串原样迁移；RT/COLL prelude 经 seed 往返）；既有 Rust 全套
  （store_cache/incremental/902/904）是该迁移的字节同一 oracle。
- 语义层（AXS1..3）键不含目标字段；AXS1 consumers 注册增列
  `auto-a2x-c`（registry 元数据，键/字节不动）。
- 不支持族是命名拒绝：cold 入口 `ensure_target_supports`（C 支持
  Family::Scalar 与 Family::RecordText——record/text/text-record 三 profile
  按 source profile 分派（PLAN-925 CA-B）；Collections 经 C 目标仍为 `a2x.domain`）。

## PLAN-925：C record-text 目标与类型 prelude（CA-B）

- C provider 增 RT 通道：C 私有类型/模式/资源 runtime lowering（详见
  [auto-a2c/record-text-hir-backend](../auto-a2c/record-text-hir-backend.md)）；
  类型 prelude（record 表）以 provider-opaque **seed**（`a2xc-rt-seed/1`）随锚
  持久化、恢复时盲装配（view=None）——纯恢复不依赖活视图。
- consumer 面：`a2x-store`（锚发布/重绑/恢复经 `Box<dyn TargetProvider>` 委托，
  无 C 类型泄漏）、`a2x-c`（RT lowering/provider）、worker（`daily-emit-c`/
  `certify-c` 按 profile 分派两 C recipe）、`auto-lang-core` 适配器
  （`ac_a2c_hir` 双 recipe 分派）、`auto-test-case`（contract 注册
  `ac-a2c/hir-record-text-emit-v1`）、`boundaries` 依赖方向不变。
- 与 Rust record-text 目标边界：Rust 侧保持现状（恢复/锚不 widen，具名拒绝）；
  两通道 recipe/fileset/cert/runtime 身份严格互斥，跨通道配对=REJECTED。
- CA-D 交接：本包交付稳定资源/mode/符号/来源出口；内部 C struct 布局私有，
  不冒公开 AutoABI。未支持域（显式）：List/Variant（CA-C）、闭包/HOF、mut
  实例方法/ext/trait、Unit/script 入口、公开 wrapper/FFI。
- **PLAN-926 CA-C（collections C 通道）**：Family::Collections 在 C 目标服务
  （AXC3/AXP3/auto.a2x.c.collections.fileset/1/ace.a2c-hir.collections.cert/1，
  `certify-c`/`daily-emit-c` 按 profile 三分派）、`auto-lang-core` 适配器
  （`ac_a2c_hir` 三 recipe 分派+collections profile 校验）、`auto-test-case`
  （contract 注册 `ac-a2c/hir-collections-emit-v1`，五点）。Rust 集合目标行为
  不变；三 C 通道与全部 Rust 通道身份严格互斥。CA-D/CA-E 边界：内部 List/
  Variant C 表示私有、不冒公开 AutoABI；CA-E 只组合必需门不承担延期测试。



## PLAN-938 增量：foreign facts 边界与 provider 生产接缝（reviewed）

- `ForeignTargetProvider` 实现共享 `TargetProvider`（AXCF1 层）；与 sibling
  ExternalFn/原 C provider 边界不变；SemanticView 消费 Checked HIR，不复制分析。
- 中立文本生产接缝：provider 可携带 `SharedTextProduction`
  （`Arc<Mutex<dyn PageProduction+Send>>`）——fragment/runtime/fileset 文本按
  精确输出尺寸准入后才分配；fileset manifest 用借字段 struct 保持历史 json!
  插入序字节。restore 命中零生产。

## PLAN-1042 增量：Python 目标 provider、helper 端口与真实执行接缝

- `ace-a2x-python` 实现共享 `TargetProvider`（`AXPY1` Scalar / `AXPY2` RecordText / `AXPY3` Collections），消费 `a2x-core::SemanticView` 与标准操作端口目录（`ports.rs`）产出 `a2x_py_runtime.py`、`generated.py`、`a2x_main.py`、`source_map.json` 与 `manifest.json`。
- `boundaries` 静态约束扩列 `ace-a2x-python` 为独立目标 crate（仅依赖 `ace-a2x-core` 与 `ace-core`；`a2x-store` 不依赖任何目标 crate）。
- Worker（`daily-emit-py` / `run-py`）与 `ac_a2py_hir` 通过内容哈希与 `python_identity` 严格区分零生成 spawn-zero emit 与真实 OS Python 执行；细节契约与边界见 [python-stdlib-readiness](python-stdlib-readiness.md)。

## PLAN-979 增量：领域受检投影与 A2R 共源接面（verified，2026-11-16）

- 已验链路：领域前门（`compile_age_h0` / `compile_component_scenario(_observing)` /
  `compile_age_package`）→ 唯一 text-record verify → `CheckedModule` →
  `SemanticView::from_checked` → `lower_program(entry)` →
  `assemble_record_text_file_set` → **真实 rustc** → 运行取值。AV 与 A2R 共用同一
  `CheckedModule`，不重新解析源、不维护第二套领域语义。
- 已验值（绑定 `e352e462b`）：H0 文本叶（`Hello`/`你好`/改字符串变值）；组件场景
  514/259/516（plain/helper/N-tick）；`p981_age_package` 两实例工程 **6**（改 helper **16**）。
  A2R 入口契约：`fn main()` 零参、返回 `i32`。
- 边界（不得据此声明完整能力）：A2R 只观察实例 0 的值（实例 1 以状态符号存在性断言）；
  typed view 渲染文本只在 AV 侧观察；g01 的 `age.material2d.color.v1` 不在 compute 面
  （g01 不进 A2R）；模块级 `const`/`var` 触 `module.global.*` 拒绝（RUST 批）；
  AGE-L03 五 view 仅实现 3 个。
- 领域事实/边界详见 [ace-migration/m2-schema.md](../ace-migration/m2-schema.md)。

### A2C 普通语言控制台（PLAN-1068）

| 接口 | 合同 |
|---|---|
| 生成入口 | `a2xworker/1` 的 `daily-emit-c`，`profile: language`。普通语言前端验证单一源码模块，C 输出经现有 record/text lowering 生成。 |
| 产物身份 | `ac-a2c/hir-language-console-emit-v1`，manifest `auto.a2x.c.language-console.fileset/1` 绑定源码、生成片段和各文件的 SHA-256。可用 C11 工具链独立构建 `main.c` 和 `generated.c`，生成阶段不编译目标程序。 |
| 控制台 | Checked HIR 符号决定输出通道，生成前核对 `console.stdout` 或 `console.stderr`。文本、i32、布尔和 Unicode 标量保留字节内容，每次调用追加 LF。单次输出加 LF 至多 64 KiB，单次进程总输出至多 1 MiB。 |
| 进程 | 无参 `void` 入口正常退出 0。支持 i32 返回状态，trap 由 stderr 报出并返回非零。Linux 使用标准 C 流，Windows 包装入口将两流设为二进制。包、外部绑定和该通道未覆盖的操作由各自入口或能力诊断处理。 |

既有 scalar、record/text 和 collections 的 fileset、认证收据及缓存键保持各自版本。
