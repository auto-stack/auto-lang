# PLAN-1349 r1 · Windows ACE Native 服务交付

[归档计划和逐项耗时](../plans/archive/1349-autoweb-ace-native-windows-service.md) · [独立复审](../reviews/1349-autoweb-ace-native-windows-service-review.md)

在 Windows x64 MSVC 构建机上，`auto-web native-build <project-dir> <output.exe>` 生成单个 Windows 程序。开发时可用 `auto service --server native --dir <project-dir>` 构建并启动。编译器将受检 handler 直接生成为 COFF 机器码。固定 HTTP 宿主的链接需要 AutoWeb SDK 源码、Cargo 和 Windows 工具链。独立程序只依赖系统库，启动时可传 AUTO_HTTP_SERVICE_JSON。

首版支持单文件 src/back/api.at 的同步无状态 JSON 接口，限受检的直线逻辑、int、bool 和借用 str。未扩展数据库、伴生模块、异步、流、上传、文件或 IPC。详见 [HTTP 契约](../../../auto-web/docs/specs/http-contracts.md) 与 [构建交付](../../../auto-web/docs/specs/delivery.md)。

## 本地交付

| 仓库 | master 交付提交 | 范围 |
|---|---|---|
| AutoLang | 18f50f5e2f882b8140611cd83bc9f27399823465 | 受检调用对象、路径段分类、消费锁 |
| AutoWeb | 10db13179af1f1cf35ba9f5ca7d05bd9e37082f0 | 生成、静态链接、服务运行与两处合同 |
| AutoMan | 9e60b406fc294133a40147c766ee08ac30083bf4 | service 分派、子进程和锁 |
| AutoUI | 2ad5b71010e8ab0f88894d039492f62182fc9282 | 仅 Cargo.lock 三条 Web 依赖 |

## 复核和验证

首审发现 URL 编码、部分参数名误匹配及消费锁不完整，修复并经第二轮独立复审通过。锁定解析 8/8。修复提交上的 Web 定向 18/18，163 未选，运行 5.659s。五个新增用例各 0.009～0.276s。独立服务、源码变异、失败保旧、IPv6 和 Core CLI 各 12 项通过，额外参数测试 15 项通过。实机验证的原样 PE 为 14,341,632 字节，SHA-256 4a2b9e55379c167a4248142c47b65e4bfdb58c2ec60a3acc08b5ef39f4746ad9。移基后的依赖影响与复用依据见计划 §9。

本次限本地源码交付。未重新安装 CLI、构建发行包、远端发布或更新系统服务。既有安装需后续构建才可使用新入口。没有执行完整 UI 与 A2R 冷编套件。

## 合入门

第一轮固定组 559 项通过，准备 398.833s，墙钟执行 111.845s。因主干编译器更新，移基后刷新以下证据。

最终门使用 25ec29f1c4，07:36:22 双查空闲后选择 0.264s，cargo t ace-native api --prepare-only --debug-tools 墙钟 149.360s，包含 Native 和 API 归档构建 33.874s、17.573s。07:38:52 至 07:40:34 等待 1341，空闲后 cargo t ace-native api --run-prepared <prepared.json> --out <plan-1349/gate-run2> 墙钟 106.808s。两组均退出 0，子项核验通过，未运行和错误各 0。

| 固定组 | 发现（秒） | 运行（秒） | 结果 |
|---|---:|---:|---|
| ace-native | 11.524 | 92.571 | 530/530，另有 3 项 performance 未选 |
| api | 0.511 | 0.795 | 29/29，含 auto-api-contract 24、auto-api-gen 5 |

已有 k02_full_seam_sweep_every_injection_traps_clean_or_completes 和 parse_then_stringify_is_byte_identical_to_the_interpreter 分别 61.789s、41.215s。新增 capture_names_match_whole_segments 本轮 0.011s。各项原条件保留。来源 ca1cd2261edcfbbe04f2db88e358cb9ee760c975ea2b30cc336b084ea1af6544，results.json SHA-256 3625609b6e87375b4bb4a9c7489f368771d14c58eea12f2b5ab3bf4e47347bad。其后仅同步主线文档，补丁 47435290f7 / 95103a324a / 25ec29f1c4 → 678f5c0dbb / 35334b92e0 / 18f50f5e2f，range-diff 等价且 docs 外树差异为空。

四仓均以 git merge --ff-only 交付，前后未提交状态相同。文档 Git blob 与正式复审一致。周期性 Windows 全量回归已归 PLAN-1336 T-04 管理，未在本计划重复启动。

## 清理状态

已移除五个通过保护检查的工作树及四个合入分支。归档 ba41c8a6c6。自动审批拒绝清除空组目录和剩余 80 个临时文件，合计 147097578 字节。计划 §9 记录了 H-1349-cleanup，T-05 保持待收尾。交付、复审与固定组回归已完成。
