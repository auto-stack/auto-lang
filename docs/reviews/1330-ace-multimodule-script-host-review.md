# PLAN-1330 r2 复审

- 复审范围：最终实现验收。当前会话冻结实现后单独按验收条目重放，证据绑定 AutoLang `259934fc16`，其中本计划实现为 `fc1feb0850`，PLAN-1331 接线依赖为 `f0e49e3331`。
- 基面 AutoLang `380cab507b`，AutoMan `43dacde`。消费提交 AutoMan `810dc77`，模板与只读依赖 AutoDown `6cdc263`、AutoUI `4a6de667`、AutoWeb `60ff12f`。Windows debug/incremental。两个实现工作树均干净。
- 裁定：工作验收通过。冻结固定组门和合入检查留待 merge。

| 验收 | 接受和反例 |
| --- | --- |
| AC-01 | 真实 `std.env.get` 与短名 `use env: get` 经受检包绑定入 AV，短名 alias 只在无同名用户模块时装配。宿主同时执行两类导入。CLI 测到 UTF-8 JSON 中的中文值。 |
| AC-02 | 以相同的宿主入口检查拒绝未授予 env 或 console 的项目请求。读取授权下 env.set/remove 返回失败且进程键仍不存在。Windows 后端仅实现 env 读取，受检执行在所有实际链接单元验证能力。 |
| AC-03 | AutoMan 两条车道都以源码解析得到的依赖候选寻找传递闭包。含独立 `probe.at` 与带连字符的无关文件仍返回预期 JSON。缺失模块与坏引用有原模块，模块 `m.at` 与 `m/mod.at` 冲突具名，退出 1 且 stdout 为空。 |
| AC-04 | 真实 CLI 运行项目 stdin/argv，PLAN-982 单文件双输入保留行为。零墙钟与已取消请求分别命名失败。复用 AV 的闭包目标与初始化器可达算法，既有 AGE 闭包以及普通包的全局初始化隔离均通过。 |
| AC-05 | 见组合复跑。CLI 的 JSON oracle 来自成功的真实模块脚本，真实出版模板仍有已批准保留的 A5 阻塞。 |
| AC-06 | 复审实际 diff 和副产物。实现有疑点的起点保存在 §9，复跑证据替代未证实假设。编译器报告的警告落于未改行。各仓 `git diff --check` 通过。 |

组合 CLI `cargo nextest run --locked --offline -j 2 -p auto --no-default-features --features core,ace-candidate --test plan1330_project_script_cli -E 'test(p1330_)'`。新例 3/3，执行耗时分别 0.147 秒（缺失模块）、0.919 秒（stdin/argv）、2.836 秒（双方道 JSON）。构建 43.15 秒，测试阶段 2.985 秒，发现与清理未单独观测。另在同一 CLI 上重放冲突、坏引用、取消与墙钟，4/4，分项 0.090、0.116、0.119、0.117 秒。

真实 AutoDown 出版模板从 `6cdc263` 读取。组合候选 SHA-256 `a15edcd8fd3e2223917fe63d197d842a7fc4fe5d84ad26c12c7ee218b0be5238`，通过 `auto main.at` 携带四项实际环境变量输入。原件退出 1，3.633 秒，stdout 0 字节，诊断 `office_book` 导入晚置。只给临时副本补 `pub` 和导入顺序后，退出 1，5.472 秒，stdout 0 字节，第一处 `academic.at:63` 参数 `b` 的 `source.view-escape`。两个名字未改，保留独立探针文件，使用真实 env 模块。A5 维持批准的只读规则。

规范增量 SD-01/02 沉淀到 `docs/specs/ace-migration/m2-tools.md` 和 `m2-host.md`，明确脚本宿主、输出、导入闭包和授权边界。SD-03 由消费提交的两份 README 承载。Windows 验收只计实际 Windows 结果。Linux/WSL 由专用环境负责。
