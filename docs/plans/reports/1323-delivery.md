# PLAN-1323 · A2R 桌面编辑器宿主交付

2026-12-10 · r1。AutoLang `0c08a624cc510529c6bd8fe91eec9bdecad7519a` 与 AutoUI `4a6de6674979fc9f5c8cf259e94499d98577af6f` 已分别快进至本地 `master`。AutoLang 合入前重放了仅含文档的主线提交，逐个核对 14 个提交，并确认受检实现、依赖配置与批准的规范增量保持字节一致。

| 验证 | 实际结果 | 关键用时 |
|---|---|---|
| 完整 `ace-a2x` Windows 固定组 | 672 通过、0 失败、13 条件排除。原七项 PLAN-981 和一项 Web 源码边界检查全部通过 | 准备 51.150 秒，发现 20.861 秒，运行进程 106.182 秒，已备产物命令 127.839 秒 |
| Rust 动态属性与有符号 i64 显式构建 | 2 通过，7 未选。实际编译 Rust、加载 DLL，并读回负整数 | 编译准备 11.260 秒，用例 0.338 和 0.413 秒，命令 13.125 秒 |
| AutoUI guest 集成 | 8 通过，1515 未选。另一次真实 Rust handler 从编辑器读回 `中文🦉`，无派发错误 | 工具 50.791 秒，集成执行 1.026 秒，集成命令 48.389 秒，实机探针写收据 2.189 秒 |
| AutoEdit Windows ACE/A2R merged | 进程内 ACE/AV 后端、真实包 Rust DLL 和原生窗口；文件菜单有不透明底色、名称及快捷键，工具栏靠右 | 从进程启动到捕获并核对窗口 295.324 秒 |

SD-01 的 A2R 宿主接线与 SD-02 的 A2PY 目录边界已入现行规范。A2PY 继续对依赖外部视图表的八项操作具名拒绝。后继 PLAN-1324 负责发行安装态和业务签收。PLAN-1320 已触发的独立 M2 批量回归按路线台账继续。

[归档计划](../archive/1323-a2r-editor-host-and-a2py-catalog.md) · [正式复审](../../reviews/1323-a2r-editor-host-and-a2py-catalog-review.md#最终复审--2026-12-10) · [ACE/AutoUI 规范](../../specs/ace-migration/m2-autoui.md#2026-12-10-plan-1323--受检-a2r-桌面编辑器宿主) · [六后端矩阵](../../specs/stdlib/design/ace-six-backend-matrix.md)
