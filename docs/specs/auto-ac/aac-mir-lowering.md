# AAC 共享 Typed MIR lowering 与资源保真 (aac-mir-lowering)

PLAN-1050 交付的 Auto 侧 HIR→共享 Typed MIR lowering 扩展。基座为 PLAN-1055
的 `aac.base-mir/1`（闭合单态标量控制流）；本包在同一实现上扩展 record 与
owned-text 数据域，并经 1051 桥的 AV 与 native 消费腿真实验证。

## 1. 已交付表面（Windows x64 hosted+alloc）

Auto 模块 `aac/mir/{base_ir,lower_base,verify_base,base_abc}.at` 经 Gen0 前端
装配（packages-aggregates-ct 车道）编译、AV/native 执行：

- **标量基座**（1055 承继，零回归）：函数/槽/块/指令分配、短路 RHS 只走被选
  CFG 路径、精确整数/浮点常量、命名实参源码序求值与声明序落位、循环
  break/continue、可观测 trap 顺序。
- **record 域**（本包）：`record_ctor`→Aggregate（操作数按字段声明序）、
  `field_get`→FieldGet（路径检查）、借用视图参数（RecordView，owned 线代际
  v2/profile 3）、record 型 `read_local` 折叠到原槽位（禁止 Record→RecordView
  复制）。记录类型表含 TY_RECORD+TY_RECORDVIEW（owner="m"/name="t<id>"/字段
  名+类型）；函数 sig 索引随类型表偏移（9+2*rec_count+text_types+fn）。
- **owned-text 域**（本包）：str 字面量（`\n`/`\t`/`\"`/`\\` 转义解码，texts
  表行首存源 AST 行、encoder/verify 按行定位序号）→StrView 常量（CONST_STR
  线形式）、`len()`→StrLen、StrView 参数跨调用。Str/StrView 为裸类型项。
- **泛型实例**：1048 实例展开先重写源（template→具体 `_i32` 等），本包
  lowering 消费单态代码，无独立泛型 MIR 语义。
- **准入与反控**：`verify_base` 执行类型/CFG/初始化/字段路径/聚合操作数类型
  检查；mir 控制 `mir-defref/type/cfg/uninitialized/change-constant`（标量）
  与 `mir-aggregate-ty/field-index`（数据面）变异均阶段定位拒绝且不发布 ABC，
  合法近邻独立执行。
- **1051 桥消费**：Auto 产 ABC 经 `ace-aac-bridge` 客户端送桥——AV 腿
  （CompileTime）返回独立值、native 腿（NativeObjects）真实发射 COFF 单元
  +wrapper；record/text 面 AV/native 双端一致。

信任边界：Auto 序列化 checked 位不具权威；Rust `ace_av_core::verify_abc`
在消费端重新准入（类型/CFG/初始化/ownership token 纪律），后端不接
unchecked 对象。机器 ABI/layout 映射（Cranelift/COFF/PE）属 Rust 后端职责，
不重做 source semantics。

## 2. 具名供给缺口（Design59 归属，解除动作）

| 缺口 | 现状 | owner / 解除动作 |
|---|---|---|
| closures/dynamic/async/scheduler HIR | 1252 已落地 `OP_SCHED_*` 与捕获闭包降低，1536 已验证 1370-460 受检输入与 794 B 真实 ABC 独立准入（见 §7）；通用无栈状态机帧布局与 M:N 调度仍属后继 | 帧生命周期归 M11、结构化调度归 M12；动态模型按既有差额账承接 |
| owned Str/record 跨函数与入口返回 | typecheck `type.return` 拒所有 Str/record 结果 | 前端 typecheck owner；放开后补 drop/borrow 显式化与释放计数验证 |
| foreign 调用 MIR 绑定 | driver mir 路径停 `aac.pending-work/1`（JSON 页准入后未进 MIR） | 声明绑定/imports 段供给 |
| globals getter/setter/init | intrinsic+init 链需 imports 段与 snapshot 接线 | 机器/链路 owner |
| 高阶 CT（生成类型/资源） | 字面 CT 腿已工作；生成组合受 1048 LowerCt 供给与桥 Value 协议限制 | 1048 / 桥协议 owner |

以上缺口不缩最终 CL 目标（1053 收口）；本包验收按阶段合同以具名差额账
承接，1068 做三端最终验收。

## 3. 证据与验证

- 固定组：`cargo t ace-aac-syntax`（127/127，含 1055 标量 MIR 零回归）、
  `ace-lowering`、`ace-aac`、`ace-aac-bridge` 全绿；`ace-native`/`ace-av`
  失败集为既有基线红（与开工基线逐一比对一致）。
- 新增用例逐例 ≤10s（0.325–1.94s）；driver 经 prepare-native 源绑定预建
  （fingerprint 含 Auto 源+Cargo.lock）。

## 4. HIR Builtin Callee 与 MIR/ABC 文本原语扩展（SD-AACCL-03，PLAN-1068）

- **HIR Builtin Callee 闭集**：`core_hir.at` 新增 `callee: "b:<name>"` 形态及 verify 白名单，覆盖迭代与原语内建调用；未知 builtin 在 verify 阶段具名拒绝，既有 HIR 文本逐字节不变。
- **文本原语与借用配平**：`base_ir` / `lower_base` / `verify_base` / `base_abc.at` 落地 `Str ==`/`!=`（`STR_CMP` `0x19`）、`Str + Str`（`STR_CONCAT` `0x17`）、`.slice`（`STR_SLICE` `0x16`）与迭代/原语 MIR/ABC lowering；owned 操作数经 `VIEW` 借用并在每条指令读后配平 `BORROW_END`，owned 位置新鲜字面量显式 clone，多实参内建调用登记全部实参。

## 5. PLAN-1252 更新（效果、调度、外部调用与 Native Lowering，2026-12-07）

- **效果与异常控制流**：`try/catch/finally/rethrow` 与生成器 `yield`/`close`/错误路径通过
  `TERM_INVOKE` / `TERM_RAISE` / `TERM_LANG_FAIL` 降低到共享 Typed MIR 与 ABC（零新增线格式 tag，
  复用 `AV_CLOSURES_PROFILE`）。
- **异步调度与捕获闭包**：`async/await`、`task` 与 actor 通过 `OP_SCHED_*` 与捕获闭包降低；
  Rust `collections_lower.rs` 增加 `may_be_sched_empty` native lowering 守卫。
- **精确窄整数常量**：`core_hir.at` 补齐 `u32` `int-lit` 精确类型降低。
- **外部调用指令（`OP_FOREIGN_CALL`）**：`core_ops.at`（`foreign_call_op = 85`）、`base_ir.at`
  （`foreign_call_instruction = 0x36` on `AVOD`）、`core_hir.at`（`checked_core_atom_with_foreign`）、
  `lower_base.at`、`verify_base.at` 与 `base_abc.at`（`encode_base_abc_with_foreign`）实现受检
  C/Rust 外部调用降低，保持零新增线格式 tag。

## 6. PLAN-1535 更新（MIR 独立槽位校验、原操作定位与隐式移动跟踪，SD-02，2026-12-31）

- **原操作定位与合流初始化**：`aac/mir/verify_base.at` 的 `verify_initialization` 与 `verify_base_with_blame` 在 CFG 控制流合流点仅当所有可达前驱均已初始化且未移动时才允许读取；槽位重置建立新代（仅在赋值右侧求值完成后生效），异常控制流（`try/catch/finally`）保留原槽位借用结束与清理义务，拒绝诊断通过模块局部编辑逆映射回源码原操作位置。
- **隐式移动、闭包捕获与变体载荷双移防护**：`verify_initialization` 经 `apply_instruction_moves` 统一跟踪显式 `OP_MOVE` 及 `CALL`、`CALL_CLOSURE`、`CREATE_CLOSURE`（拥有捕获）、`RECORD_NEW`、`VARIANT_PACK`、`FIELD_SET`、`LIST_PUSH`、`LIST_SET`、`LIST_INSERT` 触发的隐式所有权转移（`lane_is_owned` 覆盖 `Str`、资源记录、闭包、列表与全部变体类型），并以 `payload_moved` 位图拒绝拥有载荷 `variant_project_instruction()` 的二次移出（对齐 `av-core/src/ownership.rs`）。
- **改写后参数写入守卫与独立信任边界**：`verify_base.at::check_instruction` 拒绝改写后仍残留的向 `parameter_slot()` 执行 `FIELD_SET` 的指令（阻断未改写 `mut` 形参静默丢写回）。Auto 侧受检验证与消费端 Rust `ace_av_core::verify_abc` 均保持独立准入，不改动 ABC 线格式或默认 RACE 轨道。

## 7. PLAN-1536 更新（460 受检输入、真实 794 B ABC 与独立准入边界，SD-02，2027-01-01）

- **受检输入与真实 ABC 产出**：1370 `460`（`async-borrow-consumed-before-wait`）经 `before_resource_rewrite` 核验同步借用结束且异步体仅捕获标量后进入既有 `lower_base`/`verify_base`/`base_abc.at`，在 Debug SDK 与静态 Gen2 SDK 上零差异产出真实 `794 B` ABC（SHA-256 `ecd40164fc30f0682dc59394898d7873fbeadb3ed68eff72c0b37d5631c02ba3`）；改加数 `+36 → +35` 产出同宽 `794 B` ABC（`a8157e7465dc…`），`460 → 470 → 460` 同工程恢复与冷建字节恒等。
- **独立准入与双端执行分列**：`tests/aac-syntax/examples/m9_1536_abc.rs` 以 `MIR_CLOSURES_SCHEMA` 与显式所有者 `app.main` 调用 Rust `ace_av_core::verify_abc_bytes` 独立准入，核验可达异步体、标量捕获槽、`sleep` 与等待指令并拒绝字节/模块/常量/移克隆/等待槽位篡改；Rust AV 独立对照返回 `42`（`+35` 返回 `41`，33 步、`parked_awaits=1, woken_awaits=1, live_text_after_cleanup=0`），与纯 Auto post-1537 AAV（`i32:42` / `i32:41`，21 步）分列记录、不互相替代。同候选端到端与 1537 联验由 PLAN-1539 收口。
