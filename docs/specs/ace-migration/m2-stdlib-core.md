# M2 标准库核心（装配面）— 当前知识

> Current-state · PLAN-972 交付沉淀（2026-11-15；基线 commit c1b85904b）。
> 本文档是装配标准库（assembled std set）的权威现状：能力面、执行端、
> 分层、边界与已裁定偏差。历史与逐轮证据见归档计划
> [972](../../plans/archive/972-ace-m2-stdlib-core.md)。

## 能力面（69 公共符号，8 模块）

装配集 = `stdlib/ace/asm/{list,math,text,char,conv,hash,bytes,map}.at`，
经 `stdlib_assembled_files()` 冻结身份（include_str! 仓内源；仓外/漂移/
provider 层在绑定前 `ace.stdlib-reserved` 拒——防遮蔽）。lane =
packages-aggregates-ct 装配线（1043 来源后缀装配合同的消费面）。

| 模块 | 公共符号 |
|---|---|
| list | sum/find_first_gt/pop/total_len/reduce/find/any/all/filter/map/sort |
| math | abs/min/max/square/cube；abs_f/sqrt/powf/sin/cos（纯 Auto double 族） |
| text | byte_len/scalar_len/char_code_at/equal/starts_with/ends_with/contains/repeat/upper_ascii/lower_ascii/find/reverse/trim/replace/split/lines |
| char | is_digit/is_alpha_ascii/is_alphanum_ascii/is_ident_ascii/is_whitespace/to_upper_ascii/to_lower_ascii（codepoint 形） |
| conv | to_int/is_uint/from_uint/from_int/parse_u64/from_u64 |
| hash | codepoint_hash（S-06 裁定：codepoint 域默认） |
| bytes | byte_at/utf8_len/byte_of/byte_hash（byte 域）/to_hex/to_base64 |
| map | map_new/put/get/has/len/remove（交错 [k,v] 于 List<int>，引用语义） |

默认算法**全纯 Auto 单源**（AC-AUTO-STD：不以 libm/Rust 容器/C 库代签；
无 intrinsic 路径；外部引擎平价归 967）。double 族：sqrt=4^k 归一+Newton，
sin/cos=一次 trunc 归约+Maclaurin，powf=atanh-ln+Maclaurin-exp+2^k 缩放，
全递归。**已裁定偏差**：NaN 不可构造（checked ÷±0）→ sqrt/powf 非正输入
返 0.0；归约域 |sin/cos x|≤~1.4e18、|y·lnx|∈i32 域；~1e-15 相对精度非
正确舍入平价（五端同源同 IEEE 指令序 → 跨端同值）。

## 执行端（五端真跑同值）

AV（in-process）/ AC-native（mn 真机码 exit）/ A2R（rustc）/ A2C（cl）/
A2PY（真 OS Python）。常驻回归 = `v08_surface_972`（面清单奇偶校验 +
62 符号全演练独立 oracle 五端同值；删行/私增/改名即红）。六路径覆盖中
AV×C/AV×Rust 外库 dispatch 挂 967 merge（外部时序依赖，具名）。

## f64 发射面（T-09）

浮点字面量须显式宽度后缀（`2.5d`/`2.5f`；裸小数词法拒）。mn：cell word
承载 IEEE 位型（bitcast 按用）；fcmp 六比较/fadd/sub/mul/fdiv（÷±0 陷阱
-31）/fneg；Conv 三形（F32↔F64 精确；float→int 按 2^n 精确幂界守卫+sat
转换；int→float 源宽符号恢复+fcvt_from）。a2x-c：float/double 值型+结果
通道（a2x_result_f64/f32 三表）+比较内联/÷% 经 checked 助手。
a2x-rust：浮点比较内联（曾落助手名匹配前拒）。a2x-python：Collections
族参数/返回准入浮点。

## core/alloc 分层（T-10/V-10；978 具名清单）

core 28 符号（math 10/char 7/conv.to_int+is_uint/text 长度·索引·equal/
bytes 走查族/hash）不触 arena；alloc 26（text 物化构串族/conv 构串/
bytes 编码/list 全部/map 全部）经 mn arena=1039/1040 原生底座，无 malloc/
隐式宿主堆。V-10 证明（`v10_layers_972`）：core-only attempts=allocs=0；
alloc 平衡（invalid frees=0，账目闭合）；fail-Nth 注入=资源 trap 22+全清扫
无泄漏；欠配字节预算同陷阱。观察/注入/预算经 `MnDriver.resource_knobs`。

## 发射器修复（本包首触，常驻防回归）

mn I64 Div/Rem 在 I64 宽发射（I128 sdiv/srem 无 x64 降载）；mn 文本臂
（StrSlice/StrConcat/StrToOwned）入 dst 绑定表（新节点绑指纹，否则 Drop
校验 refusal=5/trap 70）；mn Conv 源宽符号恢复（窄 cell 零扩展字直
sextend 曾致负值 I32→I64=4294966875）；a2x-c `_mul128` 返回低位/出参高位
（曾颠倒——一切 i64 乘含 3×5 误溢出）；a2x-c View Record/Variant 实参
取址+VariantProject 根指针形+const 转换；a2x-rust View-List 参数名裸传。

## 源级纪律（模块内注释即规范）

owned Str 自由函数实参=移动（递归行走先 clone——contains_at 纪律）；尾调用
实参表先 bind 借用再移；borrow Str 参数直返须 clone；List<Str> push 元素
须整局部 `.move`；穷尽 `is` 于非 int/unit/Str 返回函数被面 filler 拒（匹配
收入 int 助手）；`to/from` 等保留字不作参数名；Str var 重赋值/取 s 的
helper 触 use-after-move；use 别名解跨模块同名。

## 已知边界与债务

- **a2x-c 发射器（KNOWN-DEBT）**：mut-ptr 局部被别名进"被返回的调用结果"
  时尾声双 free（堆损坏）——装配 stdlib 已源级规避（积累器 int 步函数+
  外层 tail-return 自有局部）；任意用户代码可触，修复=别名逃逸分析。
- mn/C 位算（& | ^ 发射）与 float rem：语法门已开（packages-aggregates-
  ct-ops pratt 表），发射面具名后续。
- hex/base64 解码：byte→Str 构造本面无（结构边界）；全 Unicode case/分类
  表：宿主数据表（967）；csv：数据表批；Str 键/泛型 map、比较闭包 sort：
  963 全泛型切片；regex/crypto（旧 #[vm] 族）：967 外部引擎；FStr 求值：
  964；I/O 原语：1041/973。
- Linux 执行腿：2026-11-14 裁定 NOT_RUN/owner=1063（Windows required 全跑）。

## 验证锚（常驻）

`stdlib_asm_972`（AV 正反例+五端整集腿+所有权/身份负例）、
`v08_surface_972`（面清单+62 符号五端）、`v10_layers_972`（core/alloc/
失败注入/预算）、`probe972`（装配 lane 前探）。冻结并集（T-01 表）为
merge 级门。

## PLAN-1082 增量（2026-11-20，HOF/List.new 方法面接 972 实集）

- **方法面直调冻结 stdlib**：`map/filter/reduce/find/any/all/pop` on List<int> 经 `compile_language_source` 按需 graft 冻结 `stdlib/ace/asm/list.at`（include_str 身份；`__std_list_` mangle + `pub` 剥离 + 方法形不动；字节稳定单测 `adapter::stdlib_list_graft_tests`）后 `CallFn` 直调——同源同编译器，无第二算法；packages-aggregates-ct 装配线身份/规则零改动。
- **`List.new(e1..en)` 受检兼容糖**（auto 面）：元素 VT 取自 e1 + 同质校验 + 同 push admission；零参具名拒 `source.list-new-empty`（`List<T>.new()` 承载空表）；不新增任意用户 varargs 语法。
- **边界**：~~非 i32 元素 `source.hof-elem-domain`（963 全泛型切片 owner）~~（PLAN-1120 起非 i32 元素的 map/reduce/find/any/all 走源内 typed 脱糖车道，见 language-parity PLAN-1120 增量；`filter` 已先行同车道；嵌套 List 元素仍具名拒）；`for_each`/`contains`/`sum`/`sort` 等未接方法面（972 集内未列或自由函数面，legacy 迁移以 `find`/`is` 规范化审计在案）；`pop` 保持 None-not-trap 空合同。
- 证据：`av.parity.1082.hof-real-call`（42）、`hof-family-legacy`（15/4/0/1）、`hof-pipeline-legacy`（60/5/5）、`hof-empty-face`（0/0）、`shims-int-list`（3/20/99/4/30/2/1）。

## PLAN-1120 增量（2026-11-23，非整数元素泛型 HOF 方法面）

- **整数实例限制更新到实测覆盖**：冻结 `list.at` graft 仍只承载 `List<int>` 实例（sum/find_first_gt/pop/total_len/reduce/find/any/all/filter/map/sort 实测公共方法覆盖未变）；非整数元素的 `map/reduce/find/any/all`（及先行落地的 `filter`）不再具名拒 `source.hof-elem-domain`，改由源解析器内联 typed 脱糖（snapshot 隔离 + 源序访问 + 冻结闭包/所有权契约），与整数 graft 车道并存、无第二 stdlib 算法。
- **回调与持有规则**：回调单参须为元素类型（`List<StrOwned>` 接受 `fn(Str)` 借用视图，同 filter）；记录元素走借用视图车道，其余 owned 元素每次访问克隆；`find` 绑定 AV `?T` Option 合同（Some 载荷 owned 元素 Move 入槽）；`reduce` 累加类型取自 init、可与元素类型不同，回调须返回累加类型；回调类型不符在绑定时具名拒 `source.type-mismatch`；`any/all/find` 短路、空表零回调、reduce 空表保持初值。
- 证据：`av.parity.1120.generic-list-hof`（`experimental/ace/crates/av/tests/cases/plan1120_generic_list_hof.rs`，9 例：V-01 独立预期 `2 2 world true true 3 1 3 6`、V-02 空表/未命中/短路计数/绑定拒绝、V-03 所有权/分配故障重放/回调失败经 try-catch 后输入可续用、int 近邻 graft 不变）；旧 `source.hof-elem-domain` 负控行迁移为回调类型不匹配负控（plan1082 `hof_non_int_callback_type_rejects`）。

## PLAN-1121 增量（2026-11-23，普通面 HashMap/HashSet 迁移容器）

- **迁移容器（非装配集）**：`stdlib/ace/asm/map_str.at` = 纯 Auto 记录类型
  `__std_HashMap`/`__std_HashSet`（keys/tags/ivals/svals 与 items 并行 List 底座，
  for-条件扫描，put owned-Str 移入、get_str 显式元素 clone、缺键/错面 `fail` 受检通道）。
  **不属于** 972 装配 62 符号面（`stdlib_assembled_files()` 不列本文件；v08 奇偶校验零改动）。
- **嫁接与拼写回写**：adapter 在普通 Auto 源提及 HashMap/HashSet 时嫁接（用户自声明同名
  类型优先，同 List 旧糖遮蔽规则）；resolve 拦截构造（`HashMap.new()` 未声明时落到
  `__std_HashMap`）与方法拼写（insert_str/insert_int/get_str/get_int → put/get 族；
  `insert`/`get` 按**接收者局部变量的静态值面**分派，int 为默认面——legacy `<str,int>`
  单态语义；面冲突/未知面 = `source.map-face-mismatch`/`source.map-face-unknown`）。
- **已验键值域**：字符串键；值域 {int, str}（每变量单态面；Dyn 实参经 `.to(int)` 显式转换，
  直插具名拒 `source.type-mismatch`；错值型在记录方法准入的 Verify 阶段
  `verify.type-mismatch` 拒）。首批公共操作：new/insert_str/insert_int/get_str/get_int/
  insert/get/contains/remove/clear/size/drop。
- **容器合同**：put 命中即原地覆盖（size 不增）；remove 命中返回 true 并压缩并行表；
  缺键 get = `fail("KeyError")`（try-catch 后 owner 可续用）；错面 get = 静态
  `source.map-face-mismatch`（graft 内运行时 ValueError 为纵深防御）；`drop()` 为
  显式"使用结束"标记（单元 no-op），释放观察在作用域退出（同 List 行归一）。
- **展示兼容规则**：AV 文本面 print(bool)=true/false；f-string 插值拒 bool
  （`source.fstr-arg`）——旧 [1,0] 展示迁移用显式 bool→int shim；V-01 原 oracle
  逐字保留（`age=30 score=100 has=1 size=1` / `apple=1 cherry=0 size=1`）。
- **证据**：`av.parity.1121.map-set`（`experimental/ace/crates/av/tests/cases/plan1121_map_set.rs`，
  26 例：V-01 旧行逐行承接含两条旧删除红例的成功删除重归类、V-02 覆盖/去重/错型具名拒、
  V-03 缺键协议/owner 存活/释放对账/整数 List 与 Dyn 近邻不回归）；
  旧行映射 `crates/auto-lang/test/cases/language/migration/legacy-map.tsv`（PLAN-1121 行组）。

## PLAN-1131 增量（2026-11-24，公共容器类型与旧导入）

- **可引用的容器类型**：类型注解位（形参/返回/字段/`var`/`let`）书写 `HashMap`/`HashSet`
  在程序未声明同名类型时绑定到**与构造器同一**嫁接记录（解析器 `grafted_migration_rec`：
  `__std_HashMap`/`__std_HashSet`）；用户自声明的同名记录类型优先（同构造回退的遮蔽规则）；同名枚举在注解位同样优先。
  注解是受检身份而非擦除：int、另一记录、另一容器作实参在 Verify 以 `source.type-mismatch` 拒。
- **StringBuilder 嫁接**：`stdlib/ace/asm/builder.at` 的 `__std_StringBuilder` 是纯 Auto 记录
  （`parts List<Str>` + `+` 拼接 + f-string 整数渲染；无自有缓冲或文本算法；**不属于** 972
  装配集）。`new(capacity)` 的容量提示接受不用；`append`/`append_char`/`append_int` 追加一个
  owned 片段；`build` 按追加序拼接（可重复读，builder 保留片段）；`len` 为拼接文本长度；
  `clear` 清空；`drop` 为使用结束标记（单元 no-op）。源提及 `StringBuilder` 时嫁接，同名用户类型优先。
- **文本方法**：`.upper()` 与 `to_upper` 走同一 case intrinsic；`.lines()` 接文本模块的 `lines`。
- **已验旧导入**：单文件普通面没有 `use` 项。适配器识别且仅识别**整行**的
  `use auto.str: a, b`（标识符列表）与 `use auto.result`，按字节原位抹空（字节数不变，跨度不变）；位于字符串字面量之内或含有引号的行是程序数据，绝不抹空，
  再把导入名经转发函数接到既有公共模块，不复制算法：
  - 文本模块 `stdlib/ace/asm/text.at`（`__std_text_*`）：`len`→`byte_len`、`is_empty`→`byte_len == 0`、
    `upper`/`lower`→`upper_ascii`/`lower_ascii`、`contains`/`starts_with`/`ends_with`/`trim`/`replace`/
    `reverse`→同名、`find`→`?int` 取值（缺省 -1，沿旧整数语义）、`char_at`→`char_code_at`；
  - 内建 Result 族（见下）。
  程序自声明的同名函数/类型优先（转发函数不附加该名）。其他 `use` 行（含 `use auto.<其他模块>`、
  非标识符列表）保持原有具名拒（Text `source.unsupported`）；导入了文本模块没有的名字 = 调用处
  `source.undefined`。
- **等价拼写与具名差异**：`Result.Ok(e)`/`Result.Err(e)` 是内建构造器的限定拼写
  （`Ok`→`Result<载荷类型, Str>`，`Err`→`Result<int, 载荷类型>`）；`is_ok()`/`is_err()` 即 `is` 的
  臂测试，只读具名局部（非局部具名拒 `source.unsupported`）。展示规则沿 1121：bool 打印
  `true`/`false`、char 打印字符；旧 `[1,0]` 与码点 oracle 由显式 int shim / `.to_codepoint()`
  逐字复现。`let p1 = parts[1]`（整元素作值）按元素复制纪律具名拒 `source.view-escape`，
  等价拼写 `parts.get(1).clone()`。
- **多文件包面（r2，2026-11-24 用户裁定"本计划补齐多文件包"）**：普通 Auto 包闭包（PLAN-1085 的
  `bind_packages_auto`，入口 `compile_package_product_auto`）得到同一套容器与导入：
  - `graft_package_migration_types` 在任一模块源提及容器名时，把 `map_str.at`/`builder.at` 作为
    一个隐藏段并入绑定后的程序——与单文件面同一份记录、同一解析器；
  - 包绑定器把 `HashMap`/`HashSet`/`StringBuilder` 当作内建名义类型：名字原样交给解析器，由
    嫁接回退绑定；**模块自己声明或导入的同名类型优先**（在同名判断之前解析）；
  - `use auto.str: a, b` 在包面是"模块成员导入"：冻结的 `auto::str` 模块承载 `text.at`
    （改名后的同一实现）与单文件面同一组转发函数（公开函数）；模块写了该导入而工程的 `auto` 包没带
    同名模块时，由 `compile_package_product_auto` 自动并入（工程自带的 `auto::str` 优先）；
  - `use auto.result` 是模块导入（同 `use std.json`）：冻结的 `auto::result` 模块只给导入一个
    目标，Result/Ok/Err 本身内建。
  - 该面既有边界（非本计划引入，未改）：非入口函数的 `!int` 形参不被接纳；`print` 需要宿主。
- **证据（r2）**：`experimental/ace/crates/av/tests/cases/plan1131_multi_module.rs`（15 例：
  跨模块形参/返回/记录字段/三模块链、集合去重与共享、构建器、错形状 `source.type-mismatch`、
  模块同名类型优先、依赖模块与入口的旧导入、工程同名模块优先、未知模块 `source.module-missing`、
  无容器对照）＋ adapter 单测 `package_face_legacy_pieces`、`legacy_import_mask_changes_nothing_without_an_import`。
- **证据**：`av.parity.1131.public-types`（`experimental/ace/crates/av/tests/cases/plan1131_public_types.rs`，
  27 例）＋ adapter 单测 4 例（builder 嫁接、导入抹空原位、非旧形态不抹、转发函数只调文本模块）；
  旧行映射 `crates/auto-lang/test/cases/language/migration/legacy-map.tsv`（PLAN-1131 行组 14 行）。

## PLAN-1122 · 宽无符号十进制

- `std.conv.parse_u64(s Str) -> ?u64` 接受 ASCII 十进制数字，允许一个前置 `+` 与前导零。
  有效零返回 `Some(0u64)`。空串、单独正号、负号、空白、其他字符与超出
  `18446744073709551615` 的输入返回 `None`。在乘加前检验上界。
- `std.conv.from_u64(n u64) -> Str` 返回规范十进制，零写作 `"0"`，其余值无前导零。
  装配 AV 对最大值、往返、溢出和零分别断言。原 i32 `to_int` 接面与值域保持。
  冻结装配按导入或已绑定的引用联入宽转换接口，旧消费者只使用原有符号时保持原有落地能力。
- 普通 AV 单文件和工程源码的 `str/Str.parse_u64()` 借用文本，通过同一纯 Auto
  解析函数返回 Option。工程的解析器来源纳入编译身份和诊断坐标。显示接面见
  [AV 语言齐平](../auto-av/language-parity.md)。[PLAN-1122](../../plans/archive/1122-av-stdlib-wide-unsigned-conversion.md)。

## PLAN-1186 · 公共流式摘要与校验（`std.digest` / `std.filedigest`）

- 新增纯 Auto `std.digest`（`stdlib/ace/asm/digest.at`）：FIPS 180-4 SHA-256（一次性/增量，32 原始字节 + 64 位小写 hex）与 IEEE CRC-32（`0xEDB88320`，`0xCBF43926` for `"123456789"`）。与 `std.hash.codepoint_hash` / `std.bytes.byte_hash` 区分，未迁移的 MD5 / SHA-1 / SHA-512 / HMAC / BLAKE3 公共面保持原责任不变。
- 新增 `std.filedigest`（`stdlib/ace/sys/filedigest.at`）：4 KiB 有界流式文件摘要与 `file_sha256` 兼容包装；`max_bytes > 1_048_576` 显式走 `transfer_begin`/`transfer_end`。完整合同见 [ace-digests-and-checksums](../stdlib/design/ace-digests-and-checksums.md)。

## PLAN-1202 · 纯 Auto Duration、UTC 日期时间与 RFC 3339（`std.datetime` / `std.time`）

- 新增纯 Auto `std.datetime`（`stdlib/ace/asm/datetime.at`）：纯 `i32` 公历历法（`1..=9999` 年，Howard Hinnant 算法）、归一化 `Duration`（`[days, ms_of_day]`）、UTC `DateTime` 运算与 RFC 3339 格式化/解析（`Z`/`+HH:MM`/`-HH:MM` 换算至 UTC），Windows AV/AC PE/A2R/A2PY 四端实跑通过。
- `std.time`（`stdlib/ace/sys/time.at`）新增 `now_rfc3339_utc() Str`，复用 `pf_now_ms()` 平台时钟端口。完整合同见 [ace-datetime-and-duration](../stdlib/design/ace-datetime-and-duration.md)。

## PLAN-1203 · 钉版 Unicode 16.0.0 文本核心（`std.unicode`）

- 新增纯 Auto `std.unicode`（`stdlib/ace/asm/unicode.at`，由 `scripts/gen_unicode_tables.py` 钉版 `16.0.0` 生成）：提供全 Unicode 分类、1:1 与多标量大小写折叠及 UAX #15 NFD/NFC 归一化（含算法 Hangul 音节与 Latin 组合表），Windows AV/AC PE/A2R/A2PY 四端实跑通过。`std.char` 既有 ASCII 兼容面保持不变。完整合同见 [ace-unicode-text](../stdlib/design/ace-unicode-text.md)。

## PLAN-1205 · 纯 Auto 有界正则引擎（`std.regex`）

- 新增纯 Auto `std.regex`（`stdlib/ace/asm/regex.at`）：Thompson NFA 字节码编译器与线性时间同步状态机（免疫 ReDoS），消费 `std.unicode` 字符类（`\d`/`\w`/`\s`/`(?i)`），提供 `regex_validate` / `regex_is_match` / `regex_find` / `regex_find_all` / `regex_replace_first` / `regex_replace_all`，Windows AV/AC PE/A2R/A2PY 四端实跑通过。完整合同见 [ace-bounded-regex](../stdlib/design/ace-bounded-regex.md)。

## PLAN-1194 · 包级 A2R `Map<str, V>` 合成与记录 `.clone()`（`1194/COMMON` + `1194/CODER-DATA`，2026-12-03）

- **包级 `Map<str, V>` 合成（`experimental/ace/crates/core/src/source/map_synth.rs`）**：在 `Faces::Auto` 包级编译链中将 `Map<str|Str, V>` 注解与 `Map.new()`/`Map<str, V>.new()` 合成纯 Auto 记录 `__std_Map_<V>`（`keys List<Str>` + `vals List<V>` + `new`/`set`/`insert`/`get`->`?V`/`get_or`/`contains`/`remove`/`clear`/`len`/`size`/`keys`）；非字符串键具名拒绝 `source.map-key-type`。
- **支持的值域与跨模块持有**：覆盖 `str`/`Str`（`1194/COMMON`）及 `Record`、`List<str>`、`u32`、`bool`、`?Map<str, str>` 返回（`1194/CODER-DATA`）；`resolve.rs`（`bind_instance_method`）、`verify.rs`（`check_collection_mut_calls`）与 `a2x-rust/src/lower_coll.rs`（`place_mut_chain`）放行记录字段上的 `__std_Map_*` 可变接收者（`s.vars.insert(...)` / `self.defs.set(...)`），`resolve.rs` 同时为 `SourceProfile::Auto` 无自定义 `clone` 方法的 record 开放内置 `.clone()`（`RExprKind::RecordClone`）。由 `p1194_package_stdlib_a2r`（V-02/V-04）与 `plan1194_stdlib_data_cli` 验证。

## PLAN-1063 · Linux 实机验证闭环（2026-12-03）

- `T-02-core-asm`（`math`/`text`/`char`/`conv`/`hash`/`bytes`/`list`/`map`/`url`/`digest`/`gzip`/`datetime`/`unicode`/`jsonstream`/`csvstream`/`regex`）已在 Aunix Linux `6.18.57`（`bundle-frozen` `06242db3...`）跨 AV / AC-Direct / A2R / A2PY 实跑通过（`core_conv_972` 在 AV/A2R/A2PY 通过，AC-Direct 受 closures `MirInstr::Conv` 边界约束）。详见 [linux-validation](../stdlib/design/linux-validation.md)。
