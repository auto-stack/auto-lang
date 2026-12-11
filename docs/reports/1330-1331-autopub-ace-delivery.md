# PLAN-1330 / PLAN-1331 AutoPub ACE 交付

2026-12-11。AutoLang `master` 快进至 `fcd29324f1`，AutoMan `master` 快进至 `810dc7740`。AutoLang 在基面 `7c679d2051` 上重放六个补丁，`git range-diff` 与交付前候选逐项匹配，26 个计划所属文件内容一致。

- **PLAN-1330** 交付 `auto <file>` 的两条 ACE 多模块脚本入口，保留实际导入闭包，向脚本提供只读环境变量、独立控制台输出及进程终态。入口实现提交 `9e4b2f617e`。更新前一候选上的 AutoMan CLI 用例 3/3 通过，构建 276 s，执行 3.467 s，命令全段 304.718 s。 [计划](../plans/archive/1330-ace-multimodule-script-host.md) [复审](../reviews/1330-ace-multimodule-script-host-review.md)
- **PLAN-1331** 解除 `tag` 和 `copy` 的标识符保留。旧 `tag Name { … }` 在原位置报错并提示 `enum`。唯一确认由本次引入的失败为旧夹具漏迁，提交 `fcd29324f1` 将对应输入改为 `enum`。AV、Native、Python、宿主项目入口 8 个定向用例通过。 [计划](../plans/archive/1331-ace-tag-copy-identifiers.md) [复审](../reviews/1331-ace-tag-copy-identifiers-review.md)

## 门禁裁定

用户确认只修本次引入的失败并直接合并。固定门首轮维持 `gate_passed=false`。`ace-source` 有 3 项同诊断基线失败，`ace-host ace-console` 有 59 项失败，`ace-av` 有 52 项失败和 382 项无终态。AV 中 46 项也在独立回归失败，5 项为本轮预算失败，余下 1 项旧夹具已修复。未复跑固定组合门。PLAN-1330 触发的到期批量回归未在此次直接交付中执行。 [首轮固定门记录](../plans/archive/1330-ace-multimodule-script-host.md#9-复审记录)

真实 AutoDown 模板原样先遇到 `office_book` 的导入顺序限制。仅补公开性和导入顺序后，回放到 `academic.at:63` 的 `source.view-escape`。A5 按已批准的只读视图规则处理。

## 规范落点

| 路径 | Git blob |
| --- | --- |
| [聚合规范](../specs/ace-migration/m2-aggregates.md) | `462f19e8254781c8cf9d40fb8226c4887b1185f9` |
| [宿主规范](../specs/ace-migration/m2-host.md) | `8a6e0fe9bd0fc52093bc6a416c179d79e1b1591b` |
| [工具规范](../specs/ace-migration/m2-tools.md) | `380a466ac91068f26c276fb0716a285092793403` |

## 清理

两组共七个工作树通过路径及 reparse point 检查后移除，三个交付分支退役。首轮删除材料目录受执行策略阻止，经用户明确授权后重试，确认两个登记目录均已移除，共 77,315 个文件、37,237,310,582 逻辑字节。清理登记和计划收据已结清。
