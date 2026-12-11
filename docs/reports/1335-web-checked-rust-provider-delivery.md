# PLAN-1335 交付报告

AutoLang `4070c900402bab7526589228bd66272391b0b3a9`，基线 `13e282c444b203b04c369cf4c466699c9f2a2202` 包含 PLAN-1327 `8a567333edf4a78fe991cef8f2fbb8ea1223af16`。AutoWeb `8254ff17f5a230e19c90bb73290899f18ad277d7`，含作用域修复 `2db8094`。两仓本地 `master` 均快进。AutoLang 三个已审补丁经 `git range-diff` 确认为等价，移基树与双亲合并预演树一致。AutoDown 固定 `6cdc26304a4c5273a33fe8ab7b13cd5729fd8207`，本计划源码改动落在 AutoWeb、AutoLang。

受检 HTTP 服务在 Windows x64 MSVC 上装配项目根 Rust provider，按模块解析调用并将 Cargo 构建产物随服务分发。成员各自拥有独立 DLL。首批 ABI 支持同步借用文本及纯 i32、bool 返回。实际 PDF 提取器由 Reader 项目继续接入。

| 固定组 | 执行通过 | 保留排除 | 测试进程墙钟（秒） |
| --- | ---: | ---: | ---: |
| `a2r-std` | 116 | 0 | 9.978 |
| `auto-host-runtime` | 143 | 0 | 4.066 |
| `auto-generation-core` | 45 | 0 | 1.037 |
| `ace-source` | 1362 | 1 | 15.029 |
| `ace-a2x` | 674 | 14 | 108.838 |

Windows x64 MSVC。`cargo t a2r-std auto-host-runtime auto-generation-core ace-source ace-a2x --prepare-only --debug-tools` 准备 542.122 秒，串行 `--run-prepared` 执行 152.326 秒，均退出 0。准备和执行前等待分别为 0.183 和 91.228 秒。执行收据 SHA-256 `34f5b8085ee793c4f9e6e9494974f2d828c822e36d03b0a3654084b1029a661e`，源码状态 `a077403066cd69e453e6d6c35f12d02d8750c20570bad240f7a0bba9912079f6`，固定组配置 `13ca423842d8d3e660dc93a21c093c6f556ea0a0476c74009fe3c429c8b87564`。三项历史 AGE 失败在 `ace-source` 中均实际通过。

AutoWeb 实际构建 0.883 秒，适配器链接 2.768 秒。Web 测试准备 7.599 秒，受检 provider 4 项、作用域对照 1 项、类型对照 2 项均通过。原样服务生成 1.621 秒、Cargo 构建 40.377 秒、冷启请求 0.690 秒，返回 HTTP 200 / JSON 4。只改 provider 函数体后，旧收据失效，重建后 HTTP 200 / JSON 41。缺源、身份和签名错配具名拒绝，纯 Auto 对照仍返回 200 / 4。导出包从空 target 以 `cargo build --offline --locked` 构建 177.966 秒、冷启请求 0.709 秒，返回 200 / 4。HTTP 收据 SHA-256 `1ec4a92ad73480be2c78820212b32525a0f4a63c09b9d83bff443f38b078975f`，导出清单 `6592a00060cdefbcc8a21a6957097538c5884f065c37c8fdf39a3c603988bc47`，适配器 `d619be60854ad4df8344fa101ced589d4a5010d27d372a7d440ea225e6044148`。首次手工链接探针缺少 Cargo 提供的 Windows 原生库搜索路径，退出 1。探针按 Cargo 构建回报补齐路径后重跑，双仓产品源码保持冻结。

- [http-contracts.md](../../../auto-web/docs/specs/http-contracts.md) `74c1670f03b0eb1703e70d7c7f76934450f71bbc48472aeca323fb635183b7c8`
- [generated-service-member-delivery.md](../../../auto-web/docs/specs/generated-service-member-delivery.md) `b711480a8390c6ab83a9909f17a0820642da35d74f35f4049f797fb661aefa6b`

[归档计划](../plans/archive/1335-web-checked-rust-provider.md) · [独立复审](../reviews/1335-web-checked-rust-provider-review.md)

已核验并清理本计划的工作树、分支和专有材料，明细见归档计划的 cleaned 记录。
