//! PLAN-981（SOURCE 批）：**grammar 裁剪的作用域不变量**。
//!
//! ## 这条测试能证明什么、不能证明什么（复查者必读）
//!
//! 冻结值是**本交付时**（commit `11545e9de`）的实测值。它防的是**将来**：任何
//! 后续改动若波及这些面，会立刻变红并报出 profile 名。
//!
//! 它**无法**证明"本交付没有改动过它们"——因为冻结动作发生在 grammar 改动
//! **之后**。而我当初那句"其余 profile 字节不变"的声明，就栽在这个时序上：
//! 实测对比 `ca88cde14` 与 HEAD，**`age-component` 确实变了**
//! （`b244ee16…` → `9c78ebbd…`），原因是它的 `age-view-member` 与新增的
//! `age-view2d/3d-member` 共用同一个 `age-node-member` alt 列表，规则体被重排。
//! 其余 13 个面（含 `age-h0`、`text-record`）**逐字节未变**。
//!
//! 也就是说：`age-component` 的那一行冻结值是"变后值"，不是"变前值"。它现在只能
//! 防止**再次**漂移。这已是既成事实，故如实记录而非假装未发生——把已变的值改回
//! 去会让当前代码红，而把声明改成"确实改了一个面"才是真实结论。
use ace_core::source::SourceProfile;

fn id_of(p: SourceProfile) -> String {
    let g = ace_core::source::cst::profile_grammar(p).expect("grammar");
    format!("{}", g.program().identity.grammar_id.0)
}

/// 这些面的 grammar id 必须与**记录的冻结值**逐字相同。
///
/// 注意范围：`age-component` 与 `age-h0` 也在列表里，所以本用例名不叫
/// "does not touch non-age profiles"——那两个是 AGE 面，且 `age-component` 的
/// 冻结值**不是** SOURCE 交付时的值（它在本批被重排过，见文件头注释）。
/// 断言消息只说"与记录的冻结值相同"，不断言"与交付前相同"，避免对那一行说谎。
#[test]
fn p981_grammar_ids_match_the_recorded_frozen_values() {
    // PLAN-1331: the shared scanner changed when tag and copy became identifiers.
    // Freeze the newly measured IDs for every affected profile.
    for (p, frozen) in [
        (
            SourceProfile::Core,
            "5408d0f29cbd6034b4880a47962d538dde2bba11d53ee8e45df6575116daf781",
        ),
        (
            SourceProfile::Scalar,
            "c6105d6196fe36b4b8e7113bfedfb5a24858ddb9376787f3bc62d935dfaa00c4",
        ),
        (
            SourceProfile::Text,
            "1ed07f2b0788b8544afcebece314649c33e6fd7a7c5cdb5a4c0fd0c401666df5",
        ),
        (
            SourceProfile::Record,
            "a7f11f19acc8cf23440d17e0cc155978ebad2fe675e86edba1fccc9b45a5b2a1",
        ),
        // PLAN-975（T-03 MODULE text 侧，`52d2720dd`）：`r-pub`/`public-fn` 准入 `text-record`（使 `sqlite.at` 单源服务 packages/foreign 双 lane），
        // 该面 grammar id 由基线 `d820ae7fe3a0a1c02e06d5a6fa5887a8264cc350e488298ac1bd45762ec8e752` 变为下述 post-change 值；
        // 其余 13 个 profile 逐字节未变（下表全部仍与冻结值相等）。
        (
            SourceProfile::TextRecord,
            "41600cf8b2a641f4a3938517a33de25a351fec2e1d128a4f8c9e194fdf9e6f2f",
        ),
        (
            SourceProfile::EntryUnit,
            "1631b6a0cfd797ad73a4d12d5953081510726c50c9c74a28bc2e5f6d9443cf93",
        ),
        (
            SourceProfile::HostConsole,
            "e17b63f94c76f9886cc2d82138fc44dd6e43a9a40000150b967a523aafde78f0",
        ),
        // PLAN-1083（AVP-05 类型/模式刀）：enum-arm 增 auto 面多元组载荷尾/
        // 命名字段载荷/`= N` 判别/臂后逗号吸收 + enum 体 fn 成员 + agg 臂
        // 多绑定/or/guard/return 臂 + 尾逗号（全部 [auto] 门控步骤）——
        // Collections 裁剪面因 enum-arm 公共 alt 内步骤表变化重冻结
        // 3e1193e9…→e320297e…、Aggregates 539a8bed…→f31c1e33…、Scheduler f26f3786…→8788b679…；其余邻居逐字节不变（Closures/Numeric/
        // Scheduler/Core/Scalar/Text/Record/TextRecord/EntryUnit/
        // HostConsole/age-* 实测不变）。
        (
            SourceProfile::Collections,
            "42806bd60c5d725841be35eb906e460311c974324fcd0f0127010c7b99d37fd4",
        ),
        // D-1190-05：Closures、Aggregates、Scheduler 的身份随共享
        // `object-key` 规则两次迁移。PLAN-1097 `083f8d661d` 为对象键位
        // 增加 11 个硬关键字备选；PLAN-1074 `c436a27b37` 为 flow-diagram
        // 的 `{ from: ..., to: ... }` 增加 `r-to`。逐 profile 对比两个
        // 提交的父子程序，三面均只有 `object-key` 规则变化。
        // PLAN-1182 和 PLAN-1206 合入前后，这三面的身份均相同。
        (
            SourceProfile::Closures,
            "cd42874994543e4adf7c78211c32f69e0d9555d0847220c26ffec630bc92a4d8",
        ),
        (
            SourceProfile::Numeric,
            "eb06894bebd8296e6c6e61f790aa2387ca64b39c7d67fada49590f347665914c",
        ),
        (
            SourceProfile::Aggregates,
            // PLAN-1026（2026-11-18）：aggregates 面的 py 训练通道语法扩是
            // 本次身份变化的唯一原因（语义差如实记录）：
            //   - 新增 `use-py-item`（`use.py <module.path>: <members>`）及
            //     `use-py-mod-tail`/`use-py-member-tail` 两条 many 尾规则，
            //     均标注 `profiles: [aggregates]`；
            //   - `use-rs-item`/`use-c-item` 的声明位 alt 与规则本体准入
            //     aggregates 面（py 通道的 ABI 对齐拼写）；
            //   - 所以只有 aggregates profile 的 grammar id 必须移动；其余
            //     邻居行的字节未变（本表逐行冻结，任何邻居漂移都会红）。
            // PLAN-1094（2026-11-21）：普通 AV py lane 语法扩再次移动该面——
            //   - `use-py-item` 放宽为多成员（`int, str` 按源序形）普通面准入；
            //   - 新增 `with-stmt`/`with-resource`/`with-tail` 语句面
            //     （`with expr as name { … }`，Python 上下文管理器）；
            //   - 只有 aggregates 移动（前值 ea0f50bc…→96383c1a…），其余
            //     13 面逐字节不变（本表逐行冻结，任何邻居漂移都会红）。
            // PLAN-1307（2026-12-08）：`extern type <Name>` 语法前门（FFI-2B 句柄类型声明）
            // 通过 `r-extern` 与 `extern-type-item` 加入 CST `program` 声明 alt 列表，
            // 仅门控 `profiles: [aggregates, auto, auto-packages]`；只有 aggregates（与未
            // 冻结的 auto/auto-packages）的 grammar id 移动（21772e88…→984f0c48…），
            // 其余 13 个冻结面逐字节不变。
            "d96548329b1dae0f90956a65ec8107df7c22ba1605339a2a3a991f32b9c85678",
        ),
        (
            SourceProfile::Scheduler,
            "0e12363284bcfa17f50426f2cf55d5196b949d8e3cfe2c69156a8300e137e552",
        ),
        // R65-5（2026-11-16）：**980 WEB #6i（`b043117b8`）的语法域扩**是本次身份
        // 变化的唯一原因，语义差如实记录（不是"把哈希替成当前值"）：
        //   - `age-msg-member` 增加可选具名段 `ident(field:"msg_name")`；
        //   - `age-on-widget-handler` 增加可选参数段，并新增 `age-on-handler-params`
        //     / `age-on-handler-param-tail` 两条辅助规则；
        //   - 新段/新规则均标注 `profiles: [age-component, age-package]`，所以**只有**
        //     这两个 profile 的 grammar id 必须移动；13 个邻居行的字节未变（本表逐行
        //     冻结，任何邻居漂移都会红）。
        // 981 侧对这些新段的消费（具名集合/参数/未知消息的 A 语义）见
        // `plan981_event_a.rs`；身份基线不替代行为用例。        // AGE 自己的既有两面同样是"不得被本次打包裁剪波及"的邻居。
        // B-LANGUAGE-I（2026-11-16）：age-component 的 `msg` payload 语法修复（`Set(int)`
        // 此前在两个面都解析失败，整 node 退化成 `expected fn, found node` @0；现在用独立
        // 的 `age-msg-payload`/`age-msg-ty`，两个面都能解析 payload）。
        // resync（2026-11-16，并入 master 的 980/972 面）后该行再次变化：age-package 采纳
        // 980 富 view 时给 AGE 规则的 profile 门列表补了 `age-package`，规则文本字节变、
        // 语义不变（age-component 仍不收 view-2d/3d 与 node-ref）。
        // 此前一段历史：注意 `age-component` 的这一行是**变后值**——它在阶段 H 因与新增的
        // `age-view2d/3d-member` 共用同一个 alt 列表而被重排，基线 `ca88cde14`
        // 的值是 `b244ee1614428379afb61a756e84adfd8c947fc8584e92d7a0f04bc7bf7222e0`。
        // 保留变后值 + 在此注明，是为了让后来者看得到"这个面确实变过"，
        // 而不是被一个看似中性的数字掩盖。
        // PLAN-980 WEB #6m（2026-11-18 具名重基线）：widget 工程面语法收
        // 敛——事件键修饰符链（age-event-key，双 AGE 面）+ age-component 侧
        // 事件绑定调用形（age-event-binding）与元素括号属性行
        // （age-element-props-block）。前值 96ecc437…→1fb56340…（#6m）→f35cf593…
        //（#6o：头参数表/`;`/调用语句语法收全）随批漂移；其余 13 profile 逐字节不变（下表仍与冻结值相等）。
        // PLAN-981（D-981-GFX-SPAWN-SPELLING，2026-11-18 具名重基线）：AGE 两面
        // 的 `postfix-step` 组增 `spawn` 成员位专用臂（021 冻结拼写
        // `render2d.spawn`；保留 token 走独立臂、token 表零新增）——**只有**
        // age-component/age-package 移动（前值 f35cf593… / 0290d0ab… 之前值
        // 2d1e0547…）；其余 12 个邻居逐字节不变（下表逐行冻结，任何漂移都会红）。
        // PLAN-981（G1+G2，2026-11-18 用户裁定后同批二次具名重基线——一次重基线
        // 覆盖两处功能，13 邻居逐字节不变）：
        //   - G2：`age-on-member` 体改 `age-on-stmt`（赋值两面共用；hook-local
        //     `age-on-let`/`age-on-if` 仅 age-package 臂）——两面都动；
        //   - G1：`layer: render-only` 冻结属性行（`age-attr` 双臂包装 +
        //     `r-render-only` 单 token，仅 age-package）。
        //   前值：age-component f35cf593…→19a1376e…（spawn）→8292feae…（本批）→620a0f73…（980 view-if）→e3859aed…（980 on-if）；
        //   age-package 2d1e0547…→0290d0ab…（spawn）→5398368c…（本批）。
        //   其余 13 行（age-h0 + 12 非 AGE 邻居）本批逐字节不变——本表逐行冻结，
        //   任何邻居漂移都会在此红。
        (
            SourceProfile::AgeComponent,
            // PLAN-980 view-if 刀重基线：age-view-item 增 age-view-if/then/
            // else 三规则（两 AGE 面同开）——8292feae…→620a0f73…。
            // PLAN-980 on-if 刀：age-view-stmt 增 if 镜像臂——620a0f73…→
            // e3859aed…（master 线）。
            // PLAN-981（on-if 组件面刀，分支线 620a0f73…→ab4c2000…）：
            // `on` 体 hook-local `let`/`if` 两面同开（age-on-let/-if/-else
            // 与 age-on-stmt 双臂去 age-package 门）+ widget 形 handler 体换
            // `age-on-widget-stmt` 并集 + 分支体 `age-on-branch-stmt` 并集
            //（裸名/点前缀赋值+let+if）。
            // F-R21-3 并集第三次重基线：双线合流（980 view 方言 if 臂 +
            // 981 on 面开臂）+ age-on-widget-stmt 增 age-view-if-stmt 兜底
            // 臂 + age-on-else 增 else-if chain 臂——e3859aed…/ab4c2000…
            // 双前值均失真，按并集树实测重冻结；13 邻居逐字节不变（下表
            // 逐行冻结，任何邻居漂移都会红）。
            // PLAN-1072 刀A（组件面 style）：style-head/style-item 开
            // age-component + item 位 alt（params 步骤保持包面门控）——
            // 61799f12…→4755265c…。
            // PLAN-1072 刀A 第二刀（005 真语料）：age-event-key 增 type-kw
            // 键臂（`type: "password"` input 属性——type 是全局 token，键位
            // 直收；两面同改）——4755265c…→c8a7479d…；13 邻居逐字节不变。
            // PLAN-1072 刀B（010 真语料）：age-view-for 循环项 + view-data
            // 惰性字面量文法（模型无类型 alt）+ age-entry-value if-expr 臂
            //（条件样式值）——c8a7479d…→42afe2cb…。
            // PLAN-1072 T-03（expose 点前缀对齐）：age-expose-item / tail 兼容
            // `.name` 与裸名及可选逗号（两面同开）——42afe2cb…→fad57c5f…；
            // 13 邻居逐字节不变。
            // PLAN-124: route link elements in the AGE component and package profiles.
            // PLAN-125: retain a text literal followed by parenthesized view properties.
            // PLAN-105 W105：generic-atom（`List<T>.member` 原子）alt×2 + 规则
            // 三处 profile 回归 age-component（W38 首开、W85 重建丢失）——
            // 2dfb9edf…→ac48cc92…；13 邻居逐字节不变。
            // PLAN-1093 and AutoUI PLAN-107: freeze the combined angle-bracket
            // C header provider rule and checked chart syntax.
            // PLAN-114: untyped view data supports nested list fields and optional var.
            // PLAN-114: accept the gallery's empty message block.
            // PLAN-114: view loops can omit the index binding.
            // AutoUI PLAN-107: AGE block comments.
            // AutoUI PLAN-107: parameter-name structure and timer guards.
            // PLAN-114: gallery route targets preserve hyphenated module stems.
            // PLAN-114: a route outlet can carry view properties.
            // PLAN-1095（2026-11-22 具名重基线）：普通 `auto` 面接纳 H0 node
            // 声明——共享 age-node-head/age-node-body/age-text-item 与四个
            // contextual name 的门控表增 `auto`，age-text-item 的文本表达式
            // 按 profile 选 pratt（wide-ops vs auto 的 aggregates-ops）——
            // **三个 AGE 面逐字节漂移**（本行 AgeComponent 为变后值）；其余
            // 邻居（age-h0 见下、12 个非 AGE 面）不受影响。
            // AutoUI PLAN-123: the two AGE view profiles admit spacer/divider
            // blocks, authored href links and contextual for/to property keys.
            // PLAN-106（014 真语料，交付刀）：条件条目值 else-if 链臂（age-if-else
            // chain）+ handler 多行 view-data 列表重写语句（age-view-assign-
            // viewdata-stmt）+ 对象字面量开 age-component——b9d1d2d8…→456a54b4…。
            // PLAN-113（026 真语料，交付刀）：view-data 记录字段键收 `type` 保留字
            //（`{ type: "INTEGER", … }` schema 元数据行，两 AGE 面同开）——
            // 456a54b4…→c8a67456…；其余 13 邻居逐字节不变。
            // PLAN-113（026 真语料，同批第二刀）：if/for/while 分支体语句面
            //（age-on-branch-stmt）增 view-data 列表赋值臂（SelectTable 每表
            // 分支 `.schemaColumns = [ { … } ]`）——c8a67456…→08c8cdbd…。
            // PLAN-113（026 真语料，同批第三刀）：handler 参数类型注解开组件面
            //（`.PageChanged(ev str)`，msg payload 定型同一条 notation 校验）——
            // 08c8cdbd…→c36f1ec3…；age-package 面规则文本等值（该臂包面本有）。
            // PLAN-113（026 真语料，同批第四刀）：postfix 成员位收 `type` 保留字
            //（`c.type` 记录字段读，AGE 两面）——c36f1ec3…→817d81cf…。
            // PLAN-117: checked handlers and coalescing, component imports, Carousel
            // properties, inline text and message lists. All neighboring profiles
            // retain the canonical bytes computed from master.
            // PLAN-117: restore named record constructors in component values
            // without committing on a bare name followed by a block.
            // PLAN-118（2026-11-24 具名重基线，用户裁定①）：显式空参数 handler
            // `.Msg() ->`（age-on-handler-params-empty，两面共用）——
            // 前值 5aed2a9d… → 本值；其余 13 邻居逐字节不变。
            // PLAN-116 and PLAN-122: combined checked grammar; other frozen profile IDs match master.
            // AutoUI PLAN-121: contiguous compound view tag names.
            // PLAN-120（2026-11-26 具名重基线，合入重算）：本分支的 `actions`
            // 注册表成员（AutoUI PLAN-120，前值 43696578…）与主线 PLAN-111 的
            // AGE 视图软关键字 `tag` 拼写（前值 cc512467…）合并在同一份
            // `auto-source.at` 上，profile 字节因此同时变化；其余 13 邻居逐字节
            // 不变（下表逐行冻结）。AgeComponent 合并值为 183af1be…。
            // PLAN-1153（2026-11-28 具名重基线，011 真语料）：条件条目值的
            // then/else 臂改走 `age-if-value`（嵌套条件值：`else { if … { … }
            // else { … } }`）——38e54991… → 20f7af84…；其余邻居逐字节不变。
            // PLAN-1162（2026-11-29 具名重基线，画廊 index 真语料）：
            // `age-view-item` 增 `age-text-attrs-literal-body` 臂（`text (属性)
            // { "<label>" }`，两 AGE 面同开）——20f7af84… → 本值；其余邻居
            // 逐字节不变（下表逐行冻结）。
            // PLAN-1215 (`A08`/`A09` single-file AGE syntax): enable `age-view-key-head`
            // and `age-view-for-key` on `age-component`, and add `age-view-entry-sep`
            // (`;` / `,` separator on `age-view-entry`) at the end of the rules section.
            // PLAN-1216（2026-12-06 具名重基线，各波改共用规则时漏记）：5a `lbrace`
            // `cut: true`（`age-node-c-item`/`age-store-item`/`age-model-member`/
            // `age-msg-member`/`age-on-widget-member`，两面共用）、5c `age-handler-param-name`
            // 取代 handler 参数位 `ident`、5d `age-var-name` 取代 `age-on-let` 名位 `ident`、
            // 5l `age-on-try-body` / `age-keyword-field-name` / 成员位 `r-task`、5d 把未门控的
            // `ctor-field` 包进 `alt { … }` 以加入包面专属 `r-link` 臂（单臂包裹对非
            // age-package profile 规范化后字节不变）——
            // c94f79d2… → 本值；收尾当时 10 个非 AGE 邻居中仅 D-1190-05 已登记的
            // Closures/Aggregates/Scheduler 三面不等（其余逐行相等）。
            // PLAN-156（8715f99dfb）为 AGE 的普通赋值和软关键字赋值加入可选分号。
            // 此处冻结它与 PLAN-1299 的 .wait 规则合在一起编译得到的 AgeComponent。
            "1961994b5623da641a1ae4f1265880196ad885e5464ba80de2961f8dffee09ba",
        ),
        (
            SourceProfile::AgeH0,
            // PLAN-1095（2026-11-22 具名重基线）：同上——H0 面与 auto 共享
            // node 规则门控，前值 70d732d6… → 本值；语义不变。
            "9651eb39d5d0e899fdadf00521745eb69596c7da552ef4a7db818c3277e59f47",
        ),
    ] {
        assert_eq!(
            id_of(p),
            frozen,
            "{p:?}: this profile's grammar must be byte-identical to the value \
             recorded when this check was written. For age-component that recorded \
             value is POST-change (reordered in this batch), so a red here means it \
             drifted AGAIN -- not that this batch left it untouched."
        );
    }
}

/// 新面**确实**与所有邻居都不同——它不是任何既有面的别名。
#[test]
fn p981_age_package_grammar_is_not_an_alias_of_any_neighbour() {
    let mine = id_of(SourceProfile::AgePackage);
    for other in [
        SourceProfile::Core,
        SourceProfile::Scalar,
        SourceProfile::Text,
        SourceProfile::Record,
        SourceProfile::TextRecord,
        SourceProfile::EntryUnit,
        SourceProfile::HostConsole,
        SourceProfile::Collections,
        SourceProfile::Closures,
        SourceProfile::Numeric,
        SourceProfile::Aggregates,
        SourceProfile::Scheduler,
        SourceProfile::AgeComponent,
        SourceProfile::AgeH0,
    ] {
        assert_ne!(
            mine,
            id_of(other),
            "age-package must not be an alias of {other:?}"
        );
    }
}

/// 同一 profile 反复取 id 稳定（身份不是每次重算的偶然值）。
#[test]
fn p981_age_package_grammar_identity_is_stable_across_lookups() {
    let a = id_of(SourceProfile::AgePackage);
    let b = id_of(SourceProfile::AgePackage);
    assert_eq!(a, b, "grammar identity must be deterministic");
    assert_eq!(a.len(), 64, "it is a sha256 hex digest");
}

/// R59-7：age-package 的裁剪身份也被钉住（此前只钉了邻接面的 13 个冻结值）。
///
/// LANGUAGE-I 改变了它（五 view/msg payload/成员槽位），这是**有意的面扩展**：
/// 值随批次推进更新，但必须与 §6.7 的记录逐字一致，且不得在无声中漂移。
#[test]
fn p981_age_package_grammar_id_is_frozen() {
    // PLAN-980 WEB #6m（2026-11-18 具名重基线）：共享 age-event-key 规则
    // 族（事件键修饰符）进 age-package 面——前值 14561796… 随本批漂移。
    // PLAN-981（D-981-AGE-F32-SURFACE，2026-11-18 具名重基线）：`ann-ty` /
    // `ret-ty` 增 f32 注解臂（fn 参数/返回/let 注解）——**只有** age-package
    // 漂移（前值 6c1bb477…）；age-component 与 12 个非 AGE 邻居逐字节不变
    //（上表逐行冻结，任何邻居漂移都会红）。age-component 侧的 f32 走 ident
    // 拼写，不需要该臂（其 `pub fn` 本就不在面内）。
    // D-981-GFX-SPAWN-SPELLING（2026-11-18 二次重基线）：`spawn` 成员位臂
    // 进两面——前值 2d1e0547… → 本值；age-component 同批前值 f35cf593…。
    // PLAN-980 P3（2026-11-18 三次重基线，981 回签 edfa4220c）：style 声明面
    // （style-item/style-params/style-param + contextual style-head）只进
    // age-package——前值 0290d0ab… → 2d272979…（P3 单独基线）；age-component
    // 仍 19a1376e…；12 个非 AGE 邻居逐字节不变。
    // PLAN-981（G1+G2，2026-11-18 同批叠加重基线，叠在 P3 style 面之后）：
    // G2 `age-on-stmt` 双臂（两面）+ G1 `layer: render-only` 冻结属性行（仅
    // age-package）——P3 值 2d272979… → 本值；age-component 同批 19a1376e… →
    // 8292feae…（上表 AgeComponent 行）；13 邻居（age-h0 + 12 非 AGE）逐字节
    // 不变（上表逐行冻结，任何邻居漂移都会红）。
    assert_eq!(
        id_of(SourceProfile::AgePackage),
        // PLAN-980 view-if 刀重基线：c0e635d2…→30834de6…（同批双值）。
        // PLAN-980 on-if 刀：30834de6…→7497650a…（master 线）。
        // PLAN-981（on-if 组件面刀，分支线 30834de6…→a8fe5d99…）。
        // F-R21-3 并集第三次重基线：双线合流 + age-on-widget-stmt 兜底臂 +
        // age-on-else chain 臂——7497650a…/a8fe5d99… 双前值均失真，按并集
        // 树实测重冻结；age-component 同批（上表 AgeComponent 行）；13 邻居
        // 逐字节不变。
        // PLAN-1072 刀A 第二刀（age-event-key 增 type-kw 键臂，两面同改）：
        // 93cd6814…→c337685c…。
        // PLAN-1072 刀B（age-view-for/view-data/if-expr 臂两面同开）：
        // c337685c…→91c53cde…。
        // PLAN-1072 T-03（age-expose-item / tail 两面同开）：
        // 91c53cde…→06809c84…。
        // PLAN-124: route links and structural projection of package host commands.
        // PLAN-125: retain a text literal followed by parenthesized view properties.
        // PLAN-114: untyped view data supports nested list fields and optional var.
        // PLAN-114: project widget component imports and empty message blocks.
        // PLAN-114: retain the ordered text IDs from gallery list properties.
        // PLAN-114: view-loop value bindings and widget parameter defaults use the
        // same text-list expressions as properties and model initializers.
        // PLAN-114: parse formatted string expressions at their original spans.
        // PLAN-114: helper while statements, indexing and object expressions.
        // PLAN-114: typed collection models and shared list literals.
        // AutoUI PLAN-107: AGE block comments.
        // AutoUI PLAN-107: use float in AGE helper annotations.
        // Consume PLAN-114 component package declarations and list projection.
        // AutoUI PLAN-107: package handler var bindings and checked bare writes.
        // AutoUI PLAN-107: chart list parameters, indexed handlers, and timer guards.
        // PLAN-114: explicit generic collection types on widget parameters.
        // PLAN-114: gallery route targets preserve hyphenated module stems.
        // PLAN-114: a route outlet can carry view properties.
        // AutoUI PLAN-107: a model record can spell its graph destination `to`.
        // PLAN-114: scope `$event` to checked child bindings and retain named events.
        // PLAN-114: check widget handler binder annotations against their messages.
        // AutoUI PLAN-107: checked list pop statements and the layout's `take` local.
        // PLAN-114: checked same-widget calls scope to the package grammar.
        // PLAN-1093: the C header provider rule is also part of age-package.
        // PLAN-1095: ordinary Auto admits the shared H0 node declarations.
        // PLAN-114: keep the authored condition of a package timer.
        // PLAN-114: typed handler parameters, mutable locals and while statements.
        // PLAN-114: same-widget message calls in handler branches.
        // PLAN-114: explicit .to(int) in AGE package directory metadata helpers.
        // PLAN-114: package watches and the scoped ui.focus statement.
        // AutoUI PLAN-123: the same authored Gallery view forms as AgeComponent.
        // PLAN-106（014 真语料，交付刀）：else-if 链臂 + handler 多行 view-data
        // 列表重写语句 + 对象字面量开 age-component（同 AgeComponent 行）——
        // 363fd950…→6d2df8f9…。
        // PLAN-113（026 真语料，交付刀）：view-data 记录字段键收 `type` 保留字
        //（两 AGE 面同开，同 AgeComponent 行）——6d2df8f9…→b250ed41…。
        // PLAN-113（026 真语料，同批第四刀）：postfix 成员位收 `type` 保留字
        //（同 AgeComponent 行）——4641d973…→9bd00590…。
        // PLAN-113（026 真语料，同批第五刀）：view-stmt 调用语句臂开包面
        //（tab 按钮 `onclick: () => { .SelectTab("data") }` lambda 体）——
        // 9bd00590…→2308100f…；age-component 面编译字节不变（该臂组件面本有）。
        // PLAN-117: checked handlers and coalescing, Carousel properties,
        // inline text and message lists, including the PLAN-113 package additions.
        // PLAN-118（2026-11-24 具名重基线，用户裁定①）：包面范围循环
        //（stmt/for-range-stmt/range-iter/range-dots/dotdot 增 age-package）
        // + 显式空参数 handler——c7d31df8… → efb064f2…。
        // AutoUI PLAN-122: keyed view loops, handler early return, module helper
        // loops and else-if, captured input arguments before `$event`, and
        // logical right-hand-side line continuation on the AGE package profile.
        // PLAN-116 and PLAN-122: combined checked grammar; other frozen profile IDs match master.
        // AutoUI PLAN-121: contiguous compound view tag names.
        // PLAN-121 r2: optional AGE package model field annotations.
        // PLAN-120（2026-11-26 具名重基线，合入重算）：同上——`actions` 成员
        //（前值 5554fc45…）与 PLAN-111 软关键字 `tag`（前值 1e44f49f…）合并后
        // 的 age-package profile 字节；其余邻居不变。合并值为 1f6577f1…。
        // PLAN-1154（029 真语料，2026-11-28 具名重基线）：模块 fn 体的
        // `try { … } catch { … }` 对 age-package 开臂（try-stmt / catch-clause /
        // finally-clause / catch-bind / r-finally；resolve 侧 finally 与 catch
        // 绑定形仍具名拒）——前值 aae5ece1… → 本值；age-component 与 13 个
        // 非 AGE 邻居逐字节不变（上表逐行冻结）。
        // PLAN-1153（2026-11-28，叠在 PLAN-1154 之上重算，2026-11-29 合入时取值）：
        // PLAN-1153（2026-11-28 具名重基线，011/018 真语料）：条件条目值的
        // then/else 臂改走 `age-if-value`（嵌套条件值）＋ postfix 增中缀数值
        // 转换 `expr as T` 臂（int/i32/float/f32，复用 `.as(T)` 投影）——
        // aae5ece1… → 77cf35fc…；其余邻居逐字节不变。
        // PLAN-1162（2026-11-29 具名重基线，画廊 index 真语料）：
        // `age-view-item` 增 `age-text-attrs-literal-body` 臂（`text (属性)
        // { "<label>" }`，两 AGE 面同开）——77cf35fc… → 本值；age-component
        // 见上表；12 个非 AGE 邻居逐字节不变（逐行冻结在
        // `p981_grammar_ids_match_the_recorded_frozen_values` 的表里）。
        // PLAN-1102 accepts nested scene members under group2d/group3d.
        // On this base, the live package profile moved 14cc1b30… → 885e50ac….
        // Compiling both grammar sources verified all 16 neighboring profiles retain their bytes.
        // PLAN-1102 also admits the package-only Life.Start / Life.Tick prefix
        // in handler blocks. All 16 neighboring profiles retain their IDs.
        // PLAN-1206 (OS-064 frontdoor) + PLAN-1190 (026/027/041 age-package front
        // door: format strings, `on-for-range`, param type annotations, package
        // index assignment, labeled props blocks) merged; every other frozen
        // profile remains byte-identical. The value below is the merged grammar's
        // measured identity.
        // PLAN-1215 (`A08`/`A09`): `age-view-entry` now accepts `age-view-entry-sep`
        // (`;` or `,`), moving `age-component` and `age-package`; all other frozen
        // profiles remain byte-identical.
        // PLAN-1216 Wave 5a: `cut: true` on `lbrace` in `age-node-c-item`, `age-store-item`,
        // `age-model-member`, `age-msg-member`, `age-on-widget-member`, plus `age-text-attrs-expr-body`
        // (`text (attrs) { expr }`) on `age-package`.
        // PLAN-1216 Wave 5c: `ctor-fields` optional trailing comma and `age-on-try`
        // optional `catch <ident>` binder on `age-package`; all other frozen profiles
        // remain byte-identical.
        // PLAN-1216 Wave 5l: age-on-try-body (age-package many), age-event-key on "str", postfix/field r-task.
        // PLAN-1216 Wave 5o (2026-12-06 具名重基线，85796eec81 改文法时漏记): age-package-only
        // `age-on-let-soft` / `age-on-assign-soft`, `r-tag`/`r-ext`/`r-has` as handler
        // parameter names / `age-var-name` members / object keys, `age-on-try-catch-err`
        // (`catch (e)`), object-literal trailing comma — every added arm is gated
        // `profiles: [age-package]`; 3077950b… → 本值。本波未动 age-component；其与冻结
        // 表的差来自上文 5a/5c/5d/5l 改共用规则时漏记，见 AgeComponent 条目的重基线注记
        //（上文 5c 注记"其余 profile 逐字节不变"据此更正）。
        // PLAN-156 adds AGE assignment terminators and a package-only view call
        // arm. This identity also includes the PLAN-1299 .wait rules.
        // PLAN-1328: comma-separated record field declarations enter the AGE
        // package profile. The previous identity began with 63a09123.
        // PLAN-1324: sharing the two keyword field rules with Auto changed
        // their names. Keep the prior package identity as a second check.
        // PLAN-1350: the `use.web <fn>[, <fn>] from "<path>"` import arm
        // (`age-use-web-fn-item` / `age-use-web-fn-tail`) is age-package only;
        // every other frozen profile keeps its ID. 572ce679… → this value.
        // PLAN-1526 (ded52db0e2/34e632de78): named and package-root `pac.`
        // imports expand age-package; 93ad28e8… → this value.
        // Desktop AC: package calls allow a trailing comma and widgets allow setup. The other
        // 27 profiles, including aac (already enabled via auto), keep their IDs.
        "606b1d42db78d7afdfd331270c9899e628b49839d99cadeb221409d14ae7b469"
    );

    let prior_names = include_str!("../../../../grammars/auto-source.at")
        .replace("keyword-field-member", "age-keyword-field-member")
        .replace("keyword-field-name", "age-keyword-field-name");
    let prior = ace_syntax_grammar::compile_profile(&prior_names, "age-package")
        .expect("AGE package with the original field rule names");
    assert_eq!(
        prior.identity.grammar_id.0.to_string(),
        // PLAN-1350: same renamed-field replay now carries the Web function
        // import arm as well. 07ee56a6… → 812afaa3….
        // PLAN-1526 (ded52db0e2/34e632de78): same renamed-field replay now
        // carries the named and package-root `pac.` imports as well.
        // The original-field replay also covers package call lists and setup.
        "909c4035fc3edd25da8bb998357ea5daa701e9df4f9e8df99dc79f32bbf506f0"
    );

    use ace_core::source::cst::FrontBudget;
    use ace_core::source::packages::{PACKAGES_CAPABILITY, project_age_package_unit};

    let source = "pub type Row {\n    label: str,\n    x: int,\n}\n";
    let capabilities = [PACKAGES_CAPABILITY.to_owned()];
    let parse = |source| {
        project_age_package_unit(
            source,
            "app",
            &[],
            &capabilities,
            FrontBudget::WORK_OWNED_64MIB,
        )
    };
    parse(source).expect("AGE package accepts comma-separated record fields");
    let malformed = source.replace("label: str,", "label: str,,");
    let diagnostics = parse(&malformed).expect_err("AGE package rejects the extra comma");
    assert!(diagnostics.iter().any(|d| d.code == "source.syntax"));
}

#[test]
fn age_package_call_separator_requires_a_preceding_argument() {
    use ace_core::source::age_component::ComponentStmt;
    use ace_core::source::ast::ExprKind;
    use ace_core::source::cst::FrontBudget;
    use ace_core::source::packages::{project_age_package_unit, PACKAGES_CAPABILITY};

    let parse = |args: &str| {
        let source = format!(
            r#"widget App {{
    model {{ var n int = 0 }}
    on {{
        Life.Start -> {{
            dispatch({args})
        }}
    }}
    view {{ text "ok" {{}} }}
}}
"#
        );
        project_age_package_unit(
            &source,
            "app",
            &[],
            &[PACKAGES_CAPABILITY.to_owned()],
            FrontBudget::WORK_OWNED_64MIB,
        )
    };
    for (args, expected) in [
        ("", 0),
        ("1", 1),
        ("1,", 1),
        ("1, 2, 3", 3),
        ("nested(1,), 2,", 2),
        ("\n1,\n.n,\n3,\n4,\n5,\n6,\n7,\n8,\n9,\n10,\n11\n", 11),
        ("\n1,\n.n,\n3,\n4,\n5,\n6,\n7,\n8,\n9,\n10,\n11,\n", 11),
    ] {
        let unit = parse(args).unwrap_or_else(|ds| panic!("dispatch({args}) failed: {ds:?}"));
        let stmts = &unit.age_components[0].0.handlers[0].stmts;
        let [ComponentStmt::Effect { value, .. }] = stmts.as_slice() else {
            panic!("expected one dispatched effect: {stmts:?}");
        };
        let ExprKind::Call { args: actual, .. } = &value.kind else {
            panic!("expected dispatched call: {value:?}");
        };
        assert_eq!(actual.len(), expected, "dispatch({args})");
    }
    for args in [",", ",1", "\n  ,1", "1,,", "1,,2", "1 2", "nested(,), 2"] {
        let ds = parse(args).expect_err(args);
        assert!(
            ds.iter().any(|d| d.code == "source.syntax"),
            "{args}: {ds:?}"
        );
    }
}

/// age-component 的冻结值单独受检：`p981_grammar_ids_match_the_recorded_frozen_values`
/// 的逐行循环在 D-1190-05 已登记的 Closures 漂移处首失即停，走不到本条目。
#[test]
fn p981_age_component_grammar_id_is_frozen() {
    // 与上表 AgeComponent 条目同值（PLAN-1216 2026-12-06 具名重基线，见该条注记）。
    assert_eq!(
        id_of(SourceProfile::AgeComponent),
        "1961994b5623da641a1ae4f1265880196ad885e5464ba80de2961f8dffee09ba"
    );
}
