# Auto Plugin Engine 首期宿主契约

PLAN-1183 交付 `editor.syntax/v1` 的 Windows 原生 AutoEdit 路径。运行示例和管理命令随 AutoEdit 的 TOML 包维护。

## 本地包与版本

- `auto-ape pack` 读取静态 Auto 对象字段 `schema`、`id`、`version`、`point`、`language`、`suffix` 和 `payload`。首期 schema 为 `ape.plugin/v1`，扩展点为 `editor.syntax/v1`，载荷类型为 `resource`、`source`、`abc` 或 `treesitter_query`。分发清单 `plugin.atom` 绑定声明、SHA-256 和该类型规定的固定载荷文件名。
- `treesitter_query` 载荷固定文件名为 `highlights.scm`（≤ 64 KiB、S-expr 括号深度 ≤ 64、UTF-8 且无 NUL），声明须同时提供 `parser` 与正整数 `parser_abi` 并由宿主通过 `PackageStore::apply_with` 校验内置 parser 身份与 ABI 精确匹配，编译查询失败不推进目录修订号。
- `Category` 支持 `keyword`、`constant`、`number`、`string`、`comment`、`function`、`type`、`variable` 和 `punctuation`。
- 启动和后缀选择读取已提交目录。未匹配的包无需读取、编译或执行载荷。后缀比较忽略 ASCII 大小写。多个包匹配时返回冲突。
- 安装、更新和回滚先校验内容并试运行，再用比较修订号与原子替换发布目录。更新失败保留当前版本。回滚选择上一个可用载荷，分配新代次。删除先持久撤路由，再回收未引用载荷。Windows 文件共享暂阻回收时上报诊断，重复卸载重试回收且保持目录修订号。
- 资源型载荷为 UTF-8 全词字面量规则，最多 8 KiB / 64 项。单次文档最多 128 KiB，结果最多 4096 项。返回正长度、升序且互不重叠的半开 UTF-8 字节区间和 token 类别。

## Auto 和 ABC

源码经 ACE 普通单模块包前门生成 closures ABC。启用 `av` 的 `auto-ape` 能打包两种独立分发件。ABC 载入只做解码、签名和准入检查。入口为 `main(input str) []int`，每三个整数依次为起点、终点、类别码。类别码 1 到 5 分别为 keyword、constant、number、string 和 comment。AV 要求显式 `ac.runtime.text.v1` 和 `av.text-entry.i32-list/1`，将整数列表脱离 guest arena 后交给宿主验证。

此扩展点拒绝 Host 导入、外部导入、模块全局和初始化。源码限 32 KiB、ABC 限 256 KiB，AV 单次最多 250000 步、32 帧、1 MiB slot 和 50 ms。准入、资源拒绝与坏结果均有错误分类。插件分发信任范围为显式安装的本地包。

## 扩展点登记、第二扩展点（`editor.outline/v1`）与分宿主目录隔离（PLAN-1198, SD-01）

- **扩展点描述符与登记表**：`ExtensionPointDescriptor` 与 `ExtensionRegistry`（`ExtensionRegistry::autoedit_default()`、`ExtensionRegistry::autodown_default()`）声明各宿主允许的扩展点 ID（含主版本）、载荷白名单与单宿主归属。`verify_package(host_id, package)` 拒绝未登记扩展点、未知主版本、非允许载荷及 `package.host()` 与当前 `host_id` 不匹配的贡献（返回 `Error::Compatibility`）。
- **第二扩展点 `editor.outline/v1`**：支持 `resource` 载荷（`OutlineRules` JSON 规则，≤ 8 KiB、≤ 32 条、`prefix` 1..=32 B、`level` 1..=6）。单次输入 ≤ 128 KiB，输出 `OutlineItem { title, level, start, end }`（≤ 256 项、标题 ≤ 256 B、`start < end` 且为严格升序 UTF-8 字符边界），经 `validate_outline` 校验；越界、空标题或过期修订结果不提交/不绘制。
- **分宿主目录与独立授权**：`PackageStore::for_host(root, host_id)` 将状态持久化至 `<root>/hosts/<host_id>/catalog.json`；`Command::Authorize` / `Command::Revoke`（CLI：`auto-ape --host <HOST> authorize|revoke <ROOT> <ID>`）独立维护各宿主激活态，卸载或撤销一侧不影响另一宿主。
- **VM 原生只读查询**：`auto-lang-core` 注册原生端点 `auto.code_editor.ape_outline`（ID `9924`，内建 `code_editor_ape_outline(key) -> String`），经 `CodeEditorHostProvider::ape_outline` 返回当前编辑器活跃大纲 JSON（无大纲或未启用时返回 `"[]"`）。
