# PLAN-1327 · ACE A2R 与 AV 后端复审

2026-12-11 · `plan_revision: 2` · `review_scope: final` · `outcome: blocked`。冻结后由本聊天的 Codex 复核。同一助手参与了实施和复核，本记录签发阻断结论。

## 冻结基线

| 仓库 | 分支与基线 | 冻结提交 |
| --- | --- | --- |
| AutoLang | `codex/lang-1327-a2r-codegen`，`f94058ac7c491068d26aa57a125b7218884a2642` | `407efe3fc005467b5cc9326f6a680fc31be626b7` |
| AutoUI | `codex/ui-for-lang-1327`，`f505bf21957ec4a18d34b26eca86156bd6564aaf` | `4797803c1b1130dff9b2eead7dc62ff141fcd4fe` |

组目录为 `C:/Users/zhaop/.codex/worktrees/lang-1327`。两仓候选干净，冻结差异通过 `git diff --check`。r2 验收合同 SHA-256 为 `355f66d02e843d995d91aa62ee028adae26b9c11f228af3ddc109afc78b9c9fa`。首轮固定组和 AV 补跑使用 AutoLang `870f11e619269fb25b72bc0c23311951995b44e2`，生产代码与 `407efe3fc0` 一致。两提交间只修 `tests/conformance/build.rs`，复验范围为受影响的 Rust lowering 组。上述提交包含 PLAN-175 的主线生产变化。28 应用历史候选及各仓、app 的 pin 见 `review-frozen-inputs.json` 和 `candidate-http-repair.*-pins.json`。

## 验收核对

| 验收 | 证据与限制 |
| --- | --- |
| AC-01 | A2R 固定组 673/673。Rust lowering 4/4。AutoUI A2R guest 日常 4/4、显式构建 5/5。新增受检 HTTP 续跑与 JSON、文件、环境用例 2/2。AutoLang 全固定组门禁失败，明细见下节。AutoUI `av_backend` 全文件 5/6，`017-chat` demo 的 `pub` 源码准入失败已在 PLAN-1323 基线复现，诊断 span 323..326。 |
| AC-02 | 具名记录 seed、动态打包及往返由 `plan1074_event_module.rs` 的发射断言和显式 DLL 用例覆盖，原记录保持可读。宽事件以 AutoUI 宿主加载混合参数 DLL 并拒绝错参。历史 28 应用审计中 Video Player、Photo Gallery 达到首帧，Calendar、Chat、Database、AutoGet、Weather、Charts、RealWorld 跨过原前端阻断，Jade Edit、File Manager 已触达生成 Rust 的冷编译。 |
| AC-03 | AutoUI 两项定向覆盖 HTTP 418 的长请求续跑与正文、受检 JSON 片段、文件和环境读取。历史候选中 AutoMusk、Paint、Sys Monitor 达到首帧，Jade Garden 和 Tetris 进入后端源码类型诊断。 |
| AC-04 | 在表列 AutoLang、AutoUI 和 AutoOS `1945bd6eb39ec9f660ea7be2990e4b33753d636b` 重建、盖章并复跑。同一批 28 个 app pin 全部有终态，SHA-256 匹配，V-NEG/B-A01 5/5，提交及入口回读 `verified`，首帧 10/28。相比历史候选 9/28，Minesweeper 恢复，原 9 个通过项全部保持通过。 |

SD-01 和 SD-02 在冻结 AutoLang 提交的 `docs/specs/ace-migration/m2-autoui.md` 中。核对了 `pack_to_dyn` 与具名布局解码、`module.rs` 的短/宽 handler 符号、AutoUI `ace_a2r_guest.rs` 的宽事件分派和 `native_proxy/av_backend/host.rs` 的挂起/续跑。`COLL_TRAPS_FROZEN` 值不变。规范增量在候选分支待发布。

## 固定回归结果

| 固定组 | 选择 | 通过 | 失败 | 未终态 |
| --- | ---: | ---: | ---: | ---: |
| `ace-source` | 1362 | 1359 | 3 | 0 |
| `ace-av` | 2487 | 2463 | 24 | 0 |
| `ace-a2x` | 673 | 673 | 0 | 0 |
| `ace-rust-lowering` | 4 | 4 | 0 | 0 |
| 合计 | 4526 | 4499 | 27 | 0 |

排除 16 项沿用原配置。首轮全组 debug 准备 791.744 秒，执行墙钟 1988.699 秒，退出 1。AV 触达 1800.020 秒的组预算，有 429 项未终态。用归档和原选择精确补跑，保留首次工具参数和二进制 ID 选择错误的空跑记录。有效补跑先得到 400/432 终态，再将余项和准备失败分批复跑至完整覆盖。三项 SQLite 失败中两项在显式准备 provider 后通过。累计按测试 ID 去重，保留原组门禁和所有复验收据。第二次补跑有 29 项停在 `runtime-dev` 原生集合库准备检查。随后以原 `cargo t` 流程重新准备归档和原生库并定向复验，均已越过准备检查。

- `ace-source` 3 项与 PLAN-175 主线历史收据首诊断一致。用例属 `plan116_bool_property`、`plan1216_wave4g`、`plan981_g2_hooks`。分别涉及布尔分支单次触发、`.to_int` 与 `Option` 类型、`Sweep2D` 端口准入。
- AV 首轮 22 项均在历史主线收据找到同名同首诊断。收口后的 24 项中，19 项沿用这批失败，另有 API 生成文档漂移和 AV/C FFI 数量 21/20，均有 PLAN-175 基线对照。最后 3 项是 SQLite `__chkstk` 链接失败，以及 `wave9b_numerics_1278`、`wave9c_protocols_1279` 的生成 Rust `E0277`。后一对用例的 `List<f64>` 和 `List<i64>` 在集合运行时缺少元素实现。与基线核对，运行时选择及相关 trait 源块、原生 SQLite 实现和三项测试输入一致。首轮时这三项尚缺主线单独复验。当前主线复验见下节。
- `ace-rust-lowering` 首轮 4 项都打开了迁移前计算出的错误目录。`407efe3fc0` 修正 `CARGO_MANIFEST_DIR` 上溯层数，原输出断言和输入均保留。官方 `cargo t` 重准备 23.989 秒，发现 1.077 秒，测试进程 6.130 秒，总执行墙钟 8.142 秒，4/4，子事件绑定通过。
- AutoUI guest 显式准备 376.669 秒，日常和构建两段测试分别 0.07 和 1.88 秒，两次执行墙钟合计 2.391 秒。宽事件单项测试 0.52 秒，墙钟 1.479 秒。后端模块显式准备 85.086 秒，新增 HTTP 2.27 秒、JSON/文件/环境 0.06 秒，完整文件测试 3.73 秒。

官方 `cargo t ace-av` 重准备 46.872 秒，定向 `stdlib_list_946_native_end_pop` 通过，单例 0.603 秒，执行墙钟 18.820 秒。基于同一已校验归档，按原选择精确筛出 29 项原生准备失败和 1 项系统进程预算失败。29 项并行补测 26 通过、3 失败，执行墙钟 235.142 秒。单独的标准库语料用例通过，测试 1195.577 秒，执行墙钟 1206.931 秒。系统进程预算用例在本次复验通过。最后两份补跑为 `review-av-runtime-remaining-results/results.json` 和 `review-av-runtime-corpus-results/results.json`，均保留实际子事件绑定。

## 28 应用复验

三个 debug 工具 `auto`、`auto-ui-tool`、`ui-desktop` 分别构建 81.434、87.509、77.523 秒，AutoOS 健康检查为 28 个 active repo、0 个缺 `pac.at`。2 秒首帧窗口与 240 秒启动预算保持一致。全量 1158.487 秒，10 项首帧通过，12 项 AV 后端源码诊断、3 项前端源码诊断、3 项冷启动超时。所有失败应用的首个诊断与历史候选一致。Video Player 4 帧，Photo Gallery 5 帧，Minesweeper 14 帧。Launcher 240.209 秒、Jade Edit 240.199 秒、File Manager 240.412 秒，生成文件大小分别为 63,453,247、53,907,050、79,793,912 字节。

`audit-28-review.md` 与 `audit-28-review/report.json` 记录逐应用过程和冻结输入。原始报告 SHA-256 为 `41e8288222b68f30b8b20da127a315e823efbba377f34e6dfbba32a7d584d4eb`。在组内 AutoOS 检出执行 `python -B D:/autostack/plan-artifacts/plan-1327/run-audit.py --candidate-name candidate-review --output-dir <新结果目录>` 可用同一盖章候选复跑。

本轮冻结后 PLAN-176 又向 AutoLang 主线交付至 `a336297821`，AutoUI 主线推进至 `22502f4e`。上表证据绑定本轮冻结提交。恢复最终复审时需要同步交付基线并验证受影响的组与联合候选。

## 可复跑材料

`D:/autostack/plan-artifacts/plan-1327/` 下保留 `review-fixed-prepared/prepared.json`、`review-fixed-results/results.json`、`review-fixed-av-replay-complete/replay.json`、`review-fixed-av-replay-tail/replay.json`、原始日志与 `review-fixed-coverage.md`。`python -B assemble-fixed-coverage.py` 根据这些收据重新计数。目录中还保留应用的 `run-audit.py`、盖章候选 SHA-256 和 `audit-28-final/report.json`。

在固定的 AutoLang 工作树中，首轮使用 `cargo t ace-source ace-av ace-a2x ace-rust-lowering --prepare-only --debug-tools --out <新准备目录>`，再以 `cargo t ace-source ace-av ace-a2x ace-rust-lowering --run-prepared <新准备目录>/prepared.json --out <新结果目录>` 执行。配置 SHA-256 为 `13ca423842d8d3e660dc93a21c093c6f556ea0a0476c74009fe3c429c8b87564`，使用 Windows debug，`NEXTEST_TEST_THREADS=12`。首轮收据与补跑输入绑定 `870f11e619`。验证 harness 修复时以 `407efe3fc0` 显式准备并单独运行 `ace-rust-lowering`。本轮未更改用例的时间上限、固定组选择或断言。

## 裁决和交接

AC-01 的固定组通过条件未满足。PLAN 保持 `executing`，保留分支、工作树和证据，合并与归档未执行。继续复审需要使要求的固定组门禁通过，并核对通过的冻结候选。

历史审计中的 15 项源码诊断和 Minesweeper 首帧波动已记入 AutoOS PLAN-096（`74839c3`）。Launcher、Jade Edit、File Manager 的冷编译超时和生成 Rust 字节数已记入 AutoLang PLAN-1328（`a421d61ecf`）。

## 当前主线三项失败复验

2026-12-11 · `plan_revision: 2` · `review_scope: final` · `outcome: blocked`。本聊天在 AutoLang 主线 `4d6c8e54bc9915b3b6aacb402a1fbe3980c7b2d3` 复核三项归因，候选为 `407efe3fc005467b5cc9326f6a680fc31be626b7`。用同一计划工作树临时检出主线，完成后恢复原分支和提交，工作树干净。

使用同一 Windows debug 工具链、`ace-av` 固定组配置、`NEXTEST_TEST_THREADS=12`、`CARGO_BUILD_JOBS=4` 和 SQLite provider SHA-256 `72627ebf6c61115b74d8ef8f8d6802ef13fab18c1ee59c3038308610f3034c15`。`cargo t ace-av --prepare-only --debug-tools --out <准备目录>` 准备用时 337.456 秒。初次派生选择时抄错协议用例名，启动前的身份断言拦住了该次尝试。修正后复用同一归档及准备收据，`cargo t ace-av --run-prepared <三项精确选择收据> --out <结果目录>` 执行墙钟 83.149 秒。发现 3.285 秒，测试进程 78.322 秒，三项均有原 ID 的终态且子事件绑定有效。

| 用例 | 主线秒 | 主线与候选共同诊断 |
| --- | ---: | --- |
| `sqlite_1301_v02_ac_pe_zero_env_sibling_and_override` | 1.398 | `rust-lld` 缺 `__chkstk`，引用来自 `pio_sqlite::resolve_sqlite_dll_handle` |
| `wave9b_1278_bigint_decimal_stats_linalg_six_backends` | 76.075 | 生成 Rust `E0277`，集合运行时缺 `f64: A2xCollElem` |
| `wave9c_1279_protocols_six_backends` | 5.814 | 生成 Rust `E0277`，集合运行时缺 `i64: A2xCollElem` |

主线三项均复现候选诊断，归类为基线失败。本轮无需针对这三项修改 PLAN-1327 的实现。上轮未通过的 27 项现在均有基线对照，其中 24 项是历史收据，3 项为本轮主线复跑。AC-01 的完整固定组通过条件仍未满足。复审保持阻断，候选和工作树保留，合并与归档待门禁通过。

本轮材料为 `D:/autostack/plan-artifacts/plan-1327/review-current-main-3-comparison.md`、`review-current-main-3/selection.json` 与 `review-current-main-3/results/results.json`。主线收据 SHA-256 为 `444ab6aacfa385a7ef67a94e2565c7351cbd76d6f77ec62fb6787073203ce79a`。

## 后端接收者回归修复复核

2026-12-11 · `plan_revision: 2` · `outcome: blocked`。本聊天复核 AutoUI 候选 `b1841091d24e216498286a0d5ad3e0c2d9b9e2d8`，AutoLang 依赖 `407efe3fc005467b5cc9326f6a680fc31be626b7`。AutoUI 原候选 `4797803c1b1130dff9b2eead7dc62ff141fcd4fe` 的 `host::adapt` 在包绑定前直接改写 `http.get` 和 `fs.write`。同包 `http`、`use helper as fs` 和局部 `http` 对象三个原用例在 PLAN-1323 保留的 AutoUI 基线库通过，原候选均报 `source.type-mismatch`。基线原始返回值分别为 `"module:sample"`、`"sample:content"`、`"sample42"`。

修复把新增兼容调用注册为普通包模块，候选的源码绑定先处理已有的局部值、类型、全局值和导入别名。已有同名模块时保留该模块的成员。没有同名模块时，由兼容模块导出原宿主操作，沿用 HTTP 挂起续跑及文件写入实现。对修复版使用三份原输入通过 `open_checked_file_session` 与合并后端的 API 调度再次执行，返回值分别与基线一致。三项重放墙钟为 0.245、0.079、0.143 秒。

`cargo test --locked --offline -j 4 -p auto-ui-runtime --features ace-bridge --test av_backend --no-run` 使用 debug 构建 64.410 秒。新覆盖用例 `checked_backend_preserves_bound_http_and_fs_receivers` 单项执行 0.08 秒，含启动收尾 0.272 秒。JSON、文件、环境对照 0.09 秒，HTTP 418 与响应体续跑对照 2.29 秒。整组 6 通过、1 失败，测试 3.98 秒。剩余一项仍是 `017-chat` demo 的历史 `pub` 诊断，span 323..326。

三轮证据保存在 `D:/autostack/plan-artifacts/plan-1327/repair-bound-backend/` 的 `pre-fix-receipts.json`、`fixed-probe-receipts.json` 与 `fixed-test-results.json`。本次修复复核通过。AutoLang 未改，完整固定组 AC-01 的 27 项基线失败仍阻断整体合并。28 应用结果继续绑定原审计候选，本次修复验证采用后端真实入口和对照用例。

## r3 Phase 4 最终复审

2026-12-11 · `stage: review | plan: PLAN-1327 | plan_revision: 3 | review_scope: final | outcome: pass`。本聊天按冻结差异、程序行为和原始执行收据复核。

| 检出 | AutoLang | AutoUI |
|---|---|---|
| 合并主线 | `63d640a61add7e9e42a10b0ae6fbcdf1b10fd4e2` | `7326173006d69525b53cb1f15d76c2c03f169d5f` |
| 同配置基线 | `d6d7284970a50b57080349ef1ef399ef8bc5b58c` | `7326173006d69525b53cb1f15d76c2c03f169d5f` |
| 合并候选 | `f2a5098808e54d8fffc69799893dc543c618670f` | `c00f6a61edde6869597aad716858ab49c65207d3` |

- **AC-01、AC-05 通过。** AutoMusk 修复后的完整固定候选 `9b8bbde098` 共选中 5,074 项，5,073 通过，1 项同诊断基线失败，0 未终态。043 合入后按已核对范围刷新，五个完整固定组及 AV 74 个候选用例共 2,656 项，2,655 通过、1 项同诊断基线失败、0 未终态、零新增失败。所余为 Native 的 `ENV_GET` 闭包指纹断言，主线和候选均返回 `e9082b7f5289a35f`。原 27 项全部通过。七项独占计时复跑沿用原断言和预算。两次完整 AV 组的原始 1,800 秒上限及后续补跑收据已保留。[固定回归证据](../../../plan-artifacts/plan-1327/plan-1327-fixed-evidence.zip)
- **AC-01 AutoUI 通过。** 8 项 guest 模块用例和 1 项宽帧显式构建用例通过，三项受检后端定向通过。完整后端主线为 3 通过、1 失败，候选为 6 通过、1 失败。两侧均在 Chat 示例后端的文本阶段报告 `source.unsupported`，位置 323..326。复核了模块、导入别名和局部对象的接收者解析。[产品审计证据](../../../plan-artifacts/plan-1327/plan-1327-product-evidence.zip)
- **AC-02 通过。** Video Player 与 Photo Gallery 发布首帧，Database、AutoGet、Jade Edit、Chat、Calendar 的现诊断在后端。Weather、Charts 和 RealWorld 已到达后端。File Manager 已生成与对照相同的 79,793,912 字节 Rust，并显露 `E0382` 已移动值诊断。具名记录 seed 的 UTF-8 布局、实编译加载、普通宽帧的实参不足及 Wave 2 专用帧的负控均核验。[固定与产品收据](../plans/reports/1327-replay.md)
- **AC-03 通过。** AutoMusk、Paint 发布首帧，Sys Monitor 在同候选的两次独立冷跑中分别用时 19.098、20.431 秒且均出首帧。两轮主流程的 Sys Monitor 生成 Rust 摘要一致。Jade Garden 首诊断已落在 `List<Str>` HOF 元素域，Tetris 落在 `str` 下标字义。HTTP 的状态和正文、文件环境操作与异步续跑均有通过的后端定向检查。[产品审计证据](../../../plan-artifacts/plan-1327/plan-1327-product-evidence.zip)
- **AC-04 通过。** 28 个固定 app 全量均取得终态，输入回读 verified，三件候选 SHA-256 回读通过，V-NEG/B-A01 5/5。单轮首帧 9/28。计入 Sys Monitor 的同条件补跑后，确认 10/28，与历史通过名单一致。Launcher 冷启动 240.173 秒到预算，Jade Edit 和 File Manager 本轮分别在 170.011、231.733 秒到达后端源码和 Rust 诊断，三者各自的生成 Rust 与历史快照逐字节一致。[逐应用报告与复跑入口](../plans/reports/1327-replay.md)

SD-01 的具名记录 seed、普通宽帧和 Wave 2 专用帧边界，以及 SD-02 的受检 JSON／文件／HTTP 与续跑，均核对至现行 `m2-autoui.md`。标准库生成 API 文档 `--check` 验证 143,691 字节。集合运行时的 `COLL_TRAPS_FROZEN` 声明和语言数值运行时字节与原边界一致。合入范围只含规范、实现、测试和计划证据。
