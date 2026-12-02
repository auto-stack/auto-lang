# Shell 脚本方言：动态类型与脚本入口

> PLAN-1182（承接 PLAN-984 B-SHELL 的语言侧）。实现位于
> `experimental/ace/crates/core/src/source/`（`infer.rs` 推导、`resolve.rs` 绑定、`cst/project.rs`
> 投影、`adapter.rs` 嫁接与入口、`shell_ops.rs` 能力名）、`experimental/ace/grammars/auto-source.at`
> （`auto` 面规则）、`stdlib/ace/asm/text.at`（文本比较）、`stdlib/ace/asm/map_str.at`（迁移 HashMap）
> 与 `crates/auto-lang-ace-host/src/shell_bridge.rs`（车道入口）。
> 本文件只记录**已验证**的语义、拒绝与边界；未列入的能力不视为已支持。
> 普通 Auto 面的静态推导逐字节保持——本节所有增量都由显式脚本方言能力开启。

## 支持入口与身份

脚本方言不新增 `SourceProfile`：它是在 `SourceProfile::Auto` 之上由**能力**开启的一组增量，
能力名 `shell.script-dialect/1`（`shell_ops::SCRIPT_DIALECT_CAPABILITY`）。车道
（`shell_bridge::lane_capabilities()`）同时盖宿主能力与该方言能力；不带方言能力的普通 Auto
源码走原来的严格路径。

**脚本入口按角色选取，不按名字。** 一个模块里同时有顶层语句序列和用户写的 `fn main` 时：
语句序列是入口，`fn main` 是保留其名称/签名/跨度的普通函数。`adapter::separate_script_entry`
在签名补全**之前**把脚本项改名为 `__script__`（def id `d___script__`）并公开
`auto_language_entry_def_id(checked)` 按角色回答入口；`AceRequest.entry_def_id` 仍以 `d_main`
表示"脚本自身的入口"。只有声明、没有顶层语句时入口仍是被声明的 `main`。

## 语义增量

| 形态 | 语义 | 边界 |
|---|---|---|
| 文本 + 数字的 `+` | 拼接（结果 owned 文本） | 仅方言；普通 Auto 仍判类型不匹配 |
| 文本比较 `<` `<=` `>` `>=` | 按码点字典序（标准库 `compare(s,t)` 单源） | 空串/前缀/相等/Unicode 均有对照；普通 Auto 仍拒绝 |
| `Str.replace(from, to)` | 文本方法，返回 owned 文本 | 嫁接库触发列表里含 `.replace(` |
| `for v in <计算列表>` | 单次求值后按元素迭代 | 普通 Auto 同采（此前只认裸 List 局部） |
| `for v in <Dyn 值>` | 标签检查通过则按列表迭代，元素保持动态；非列表是该次操作自身的具名 trap | 空表零轮；元素缺字段在该读处 trap |
| `for (k, v) in <map>` | 键值迭代，见下节 | 仅方言；值面未知是具名拒绝 |
| `for i in a..b` 的界 | 可为变量/形参 | 界需空格（affix-num 最长匹配） |
| 无值 `return` | 返回 Unit | 规则定义置于规则区段末尾，不挪动既有规则位置 |
| 空 `List.new()` | 元素类型取自同一函数的 push 实参 | 无 push、或 push 多于一种类型时保持 `source.list-new-empty` |

## 键值迭代合同

`for (k, v) in <map>` 在 `for` 的**共同入口**先试元组形——`for (` 只有元组形先试才不会被条件
`for` 吞掉后撞 `in` 硬错；`for-in`、`for-range`、条件 `for` 各自路径不变，两个绑定名保留写作
处的 span。

绑定期按容器的**静态值类型**降级为等价的单名列表迭代
（`for k in <map>.keys { var v = <map>.get_int/get_str(k) … }`）：

- 迭代的是容器自己的键存储，因此顺序就是**插入序**；
- 值走既有的 `get_int`/`get_str`，由值面决定用哪个——int map 不会被钉成文本；
- 键是已绑定的局部，不会二次求值；
- 值面未知时是具名拒绝 `source.map-face-unknown`，不猜。

实测合同：插入序保持；覆盖已有键保持位置；删除后重插入移到末尾；空表零轮。

## 具名拒绝（方言不解锁的边界）

| 码 | 触发 |
|---|---|
| `source.list-new-empty` | 空 `List.new()` 没有能定元素类型的 push |
| `source.map-face-unknown` | 键值迭代或 `get` 时容器值面未知 |
| `source.iterate-scrutinee` | `for` 的容器不是 Range/List/Iter/接受值面的 HashMap |
| `source.move-required` | 把临时值 push 进 owned 元素表（须先绑局部再 `.move`） |
| `source.legacy-to-uint` | `.to_uint()` 已退役：改用 `.parse_u64()` 并处理 `?u64` |
| `verify.view-escape` | 整个 owned 元素当值用（须投影字段或 `remove` 取出） |
| `source.inference` | 无注解形参没有调用点约束（含从未被调用的函数） |

## 与默认引擎的已知差异

- `try/catch` 不接陷阱（984 已确认的规范差异）。
- `--read-only` 下被拒命令：`av` exit 1 且后续不执行，默认引擎 exit 0 继续。
- 宿主管道输出与 `print` 的相对顺序不作承诺。
- 首条 `git add -A` 失败（128）后，默认引擎即退出，`av` 按 084 合同"命令已启动并返回非零则
  继续、状态可读"跑完全部三步。

逐例清单与独立预期见 `docs/plans/1182-ace-shell-script-dynamic-and-entry.md` §9。
