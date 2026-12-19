---
plan_id: PLAN-1410
status: reviewed
feature_name: Web 后端有类型的列表与标量生成
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-a2r/ordinary-language-and-stdlib.md]
new_spec_components: []
touched_goals: []
current_step: 4
total_steps: 5
---
# PLAN-1410 · Web 后端有类型的列表与标量生成

## 0. 变更摘要

受 TERM-029、UI-280 原样工程编译失败触发。只修语言仓 Rust 生成，独立取号，不代产品或 S5b 签收。

## 1. 目标

使已支持的 List 读写、标量转换及相关参数在后端模块正确生成可运行 Rust，保留非 List 接收者和既有 ABI。

## 2. 架构方案

在现有 ACE 后端模块生成器用类型和调用签名选分支。区分全局锁和局部、值与引用。调用方继续持有包及 UI 责任。

## 3. 技术栈

Rust、ACE AST、ace-a2x-rust、cargo t、aarch64 Linux。

## 4. 需求分析与背景调查

依据 docs/specs/overview.md、多目标条目与 docs/specs/auto-a2r/ordinary-language-and-stdlib.md，核 PLAN-1320 后 crates/a2x-rust/src/web_lib.rs 的 emit_web_module 及 crates/auto-generation-core/src/shared_generation.rs 的 transpile_db_to_rs。基线 4c065e47e，取号前在途 1400～02、1408～09 无重叠。真实 C05 经 UI-280 侧车修复后 447 个编译错误，含 i64 直接 Vec.get、返回 Option、缺 set/str。UI 负责独立的模块接线、终端事件与窗口。

## 5. 详细设计

限定 web_lib.rs 及受影响的同层用例。按已知类型选择生成表达式，避免全局 Mutex 重入、移动后复用和重复求值。沿现有 Index 与标准操作语义，不改变 AV 或 CLI，不按产品名特判。用原样产品发射复核，拒绝手改产物。

### 规范增量

SD-01 修改 docs/specs/auto-a2r/ordinary-language-and-stdlib.md，补明 Web 后端的 List 读写、所有权和受支持标量边界，AC-01、02。不变更里程碑。

## 6. 测试设计

V-01 专树下新建最小正反例，cargo test --locked -p ace-a2x-rust --lib 指定过滤，核实际生成、类型和同锁参数。V-02 由 UI-280 在自有专树解析同一冻结源码，原样发射并编译 AutoTerm，核实际执行和独立消费者缺口。V-03 冻结门 cargo t ace-a2x，涵盖 a2x-rust 与 worker 集成，原配置 performance 排除。无 AST、AV、共享编译器或其他仓测试所有权变化。大编译前查全机占用，记录时间、发现、通过、排除与清理。

## 7. 验收标准

AC-01 work · V-01 列表值读写、标量转换与参数正确，原非列表路径保留。AC-02 work · V-02 语言侧错误消除，以实际产物复核。AC-03 review · 独立复审冻结差异、锁和可执行反例。AC-04 merge · V-03 固定组通过，规范沉淀、归档和守卫清理，单独核批量到期。

## 8. 执行步骤

- [✅] T-01 work · 建独立专树和材料，查调用与复现，V-01。
- [✅] T-02 work · 接 T-01 补生成和正反例，V-01，AC-01。
- [✅] T-03 work · 接 T-02 原样消费 V-02，AC-02。
- [✅] T-04 review · 接 T-03 核冻结差异与 SD-01，AC-03。
- [ ] T-05 merge · 接复审 V-03 固定组与本地收尾，AC-04。

## 9. 复审记录

stage: review · final pass · feeaa232c · AC-01～03 和 SD-01 通过，见[独立复审](../../reviews/plan-1410.md)。AC-04 交 merge。

stage: work · 第二轮修复 pass · feeaa232c414e13840519d31f13cd430a5618a78。把 receiver 与下标写入的读取独立计数，按词法绑定在发射点区分局部和全局。对 xs 传值再 set、形参 ys 遮蔽同名全局再 set/get 两个旧版 E0382 都重放，值分别为 5 与 6，保留并通过首轮所有反例。V-01 11/11，过滤 7，运行 0.06s、全命令 1.335s，探针制备/发射/编译/执行 0.913/0.062/0.187/0.012s，均退出 0。V-02 c8 以 UI-280@1a7dbaed 和 TERM-029@ec8812a 原样发射 1.435s，生成 main.rs SHA256 3a053c9e7f0d8d077b056521fe26d92440f0b1954d662afa4f518cd6ddf02f92，Cargo.lock cb4bc3e537ae02c18a507d168b01a683b69c1f117858c2dd412bf262dd8251e3，编译 23.489s 零错误。产物、运行及下游窗口由对应两案继续核验。
stage: review · final needs_fix · r1 · 21802573a。独立复审确认首轮四项已修，AC-01、03 另发现传值后 set 的 E0382。首轮仅以 set 或 get 开始，未在前面加一次取所有权的调用，读计数错误被遮住。补入 first(xs) 后写入、同名全局 ys 遮蔽后读回的执行断言，旧版两处编译均重现 E0382。修正方向为读取与突变分别统计，保守计入同名接收者，由作用域判断全局。重新打开 T-02、03。

stage: work · repair pass · 21802573abb400fd7f14fe448b0d866ab61ec976。前轮反例均已在旧生成物编译或运行复现，见[复审](../../reviews/plan-1410.md)。set 纳入突变登记，块退出恢复外层符号，全局 clone 与 set 两实参分语句，推断数组将文本存储归一为 String。V-01 10/10 过滤 7，运行 0.07s，全命令 1.417s。V-01 外部重放新增只 set 的 xs、局部遮蔽后读全局、推断列表和嵌套 clone，结果 42、5、甲、id42、乙!。制备、发射、编译、执行分别 0.873/0.073/0.166/0.002s，均退出 0。V-02 UI-280@1a7dbaed 同源 c7（c6 错传语言工作组作 UI 根，发射 1.428s 拒绝），原样编译 30.245s、finalize 15.934s，main.rs SHA256 6b631be64afad0dba769202637c5c7e6aa3b8dd6af6b2106bb58a0632a2f4c48，ELF b24d07b78eea7edd755ab4c642d3ee09437323a3f6b9680d941121e9f1cf751b。申请重新复审。

stage: review · final needs_fix · r1 · fb23f4563 · 独立上下文 lang_review 发现 AC-01、03 未通过。仅 set 的形参未标可变，ids.set(0, ids.clone().get(0)) 持锁至 match 结束，块内遮蔽泄漏，推断文本数组值类型有误。已重现 E0596、去掉首例后 timeout 3 退出 124，重开 T-02、03，保留原 V-02 消费记录。

stage: work · r1 · pass · AC-01、02。用户明确确认按语言仓规独立处理 C05 的生成问题。契约 849672679 §1～8，专树 /home/zpm/.codex/worktrees/lang-1410/auto-lang，codex/lang-1410，auto-down 48cd962，rustc 1.100.1，Linux aarch64，冻结 fb23f456386daa5f2a4babaa13770affb40b1199。无其他仓改动在此树。材料 ~/autostack/plan-artifacts/plan-1410/auto-lang。

- V-01 · 先核全机，dev 离线、5 jobs，cargo test --locked --offline -p ace-a2x-rust --lib web_lib::tests -- --test-threads=1。原 7/7 0.07s 全命令 46.052s，3c9ad6f85 后 9/9 0.06s 全命令 1.771s，冻结 9/9 0.06s 全命令 2.358s，均过滤 7，退出 0。新增全局 ids.push/set/get/str 及局部字符串、命名原生项与 auto.json 区分。生成层补 non-core auto.<module> 的具名导入，与既有整模块同源。静态守卫在值取出后释放，set 的匹配绑定不捕获调用者局部。无新增告警。固定组与单项实测由 merge 复核。
- V-01 外部反例 · rustc --edition=2024 使用 UI-280 同树产物 libace_a2x_rust-69c868360b6619e8.rlib 调 emit_web_module 后，编译未编辑的输出并执行断言。初次只列 rlib 漏过程宏，改列全路径又触发 collect2 参数过长，-Ldependency 加 .so 解决，制备/生成/编译/执行为 2.809/0.076/0.159/0.002s。ids.push(41)、ids.set(0,ids.get(0)+1)、ids.push(ids.get(0))，字符串列表拼接及同锁赋值读回 id42。局部列表名 idx 的 set 和中文乙! 通过。无超时、无死锁。
- V-02 · UI-280 在专树内以同提交 detached 语言树，emit-aunix-a2r-app emit --package-target spark-arm64-dev --emitter rust-ui 后 cargo build --locked --offline -j5 --bin autonix-auto-term。最初 447 错误，3c9ad6f85 后仅产品混合 String 与 &str 的 9 处，产品侧车接受 AsRef 后为零。最终 c4 工程源 b39d1025ed5565174cea7a2d52a6412bfda0850b5f88802f590e8c5cbdc2e8e6，编译 45.739s，strip --strip-debug 后 ELF 9b0e61dfc58df37768402eb32887610acad5edaaf3dc1981420e9e5692118086，独立 RQ 宿主实跑 pwd、stty、sleep 中断、复用及 exit 37，进程退出 0。UI 生成物既有命名/未使用类告警另由 UI-280 核。仅签后端模块生成，其他窗口与平台归各案。
- SD-01 拟写入既有普通语言规范。Web 后端对已知 List 的 get 返回元素值，set 写回变量所持列表，受检下标沿 Rust Index，越界不作缺省恢复。全局读取不跨调用持锁，标量 str 生成 to_string，非核心 auto 模块具名导入落 crate。保持现有 stdlib 及其他生成器边界。

stage: new · r1 · outcome: pass · 用户针对 C05 生成失败已明确授权按语言仓规独立处理、定向验证及本地合入，已呈示具体范围，无推送或发布。

## 10. 待澄清事项

无。非语言消费问题交还各自责任仓。
