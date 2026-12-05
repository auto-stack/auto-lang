# ACE M2-B 五后端齐平与出口收据（m2-three-backend-parity）

> **Status**: normative（PLAN-1068 SD-PARITY / SD-CFG-HANDOFF / SD-AC-DESKTOP / SD-CL-OWNER / SD-AC-WAVE2 沉淀）
> 基线来源：`master@700e25011f`（统一候选 `2d80dc2a56` + `PLAN-1234`/`PLAN-1216` 合入后增量验证）；前序阶段见 [m2-certification.md](m2-certification.md) 与 [replacement-scope-and-evidence.md](replacement-scope-and-evidence.md)。

## 1. 五后端支持范围与冻结实证矩阵

M2-B 在同一冻结作者源与独立预期下按各后端适用范围完成收口（Windows x64）：

| 后端 / 维度 | 适用范围 | 冻结实证结果 | 具名边界 / 归属 |
|---|---|---|---|
| **AV**（解释器/虚拟机） | 全 M2 公共语言 + 标准库 + UI/AGE W1/W2/W3 | `case-av-language-parity`: **623 PASS / 278 SKIP / 0 FAIL / 2 ERROR**；`stdlib_asm_972`: **15/15 PASS** | 仅余 2 条 PyTorch foreign wall 超时（`py.slicing.1127.numpy-torch`、`py.float-args.1129.torch-lr-computed`） |
| **AC**（Cranelift 原生机器码） | 直接 AC 前端/HIR/MIR/PE + 原生调度/包标准库/桌面宿主 | `case-ac-language-parity`: **528 PASS / 278 SKIP / 0 FAIL / 0 ERROR**；`case-ac-native`: **PASS**；`ace-native`: **530/530 PASS**（19 skipped） | `67` `AC-SCOPE-PYTHON` 保持按适用范围排除 |
| **A2R**（Auto→Rust） | 公共语言 + 标准库 + 调度 + W3/AGE 原生窗 | `case-a2r-language-parity`: **544 PASS / 278 SKIP / 0 FAIL / 0 ERROR**；`ace-a2x`: **PASS** | `av.parity.1090.typed-handle-return` 为 OS 线程并发合同边界（PLAN-1222） |
| **A2PY**（Auto→Python） | 公共语言 + Python 夹具/互操作 + 标准库 | `case-a2py-language-parity`: **623 PASS / 2 SKIP / 0 FAIL / 0 ERROR**；`ace-python`: **PASS** | 2 条 C-provider 跳过（`av.parity.1093.explicit-c-library` / `c-header-spelling-rejected`，`D-1169-02`） |
| **A2C**（Auto→C） | 原 required C ABI 与运行时校验；Linux 控制台 `V-HELLO` | `ace-a2c-abi`: **10/10 PASS**；`PLAN-1061 V-HELLO`: **4/4 PASS**（`master@5e814f8d6c`） | 完整语言齐平属增强项，不阻塞 M2-B 出口 |
| **共享运行时 / 构件 / 调度 / 契约** | 包标准库、外部契约、多端构建、构件、ABI | `ace-stdlib` / `ace-foreign-contract` / `case-ace-m2-scheduler-968` / `ace-m2-build` / `ace-artifacts` / `ace-abi` 全 **PASS**；`ace-toolchain` 补跑 **9/9 PASS** | `fix-1068-tail` 收尾修复 `py_binop_1137` 计数断言、A2R 包不可达函数裁剪 + `1195` 隔离使 `ace-abi` 达 100% PASS，并补齐 `PLAN-1234` `net_poll_ready` 的 A2R/A2PY 实证（`netpoll_1234` 2/2 PASS）与 `9aba26ad64` 上 T-07 `ace-m2-build`/`ace-artifacts` 复验 |

## 2. Linux / WSL 排除与跨平台口径

- **2026-11-14 用户裁定**：Windows 环境固定组/全量回归不再执行 Linux/WSL 用例；Linux 实跑与隔离认证全部归属 `PLAN-1061` / `PLAN-1063`，NOT_RUN 不充 PASS。
- `PLAN-1061 V-HELLO` 的 A2C Linux 控制台缺口已于 `master@5e814f8d6c` 修复并在 Aunix 实机四路（AV/AC/A2R/A2C）通过。

## 3. 配置切换与宿主/目标分离边界（SD-CFG-HANDOFF）

- 沿 [config-document-evaluation.md](../design/ace-config-document-evaluation.md) 与 `PLAN-982` 接收边界：区分宿主 AV 配置求值与目标（AC/A2R）真实业务执行，禁止以配置 AV 成功冒充目标业务或动态配置 API 已支持。
- `PLAN-982` route C 遗留面继续按 `GAP-982-CONFIG-ACE` 记账，不与 ACE 受检配置文档混同。

## 4. 桌面 W2 / W3 与 AGE 多端实证（SD-AC-DESKTOP / SD-AC-WAVE2）

- **AC 宿主与 W2**：`PLAN-1097`（宿主与 W2 主批）、`PLAN-1190`（027/026/041 AV/treeview/filetree AV+AC/W3 012·013 A2R）、`PLAN-1217`（关闭 `D-1190-03` 041 AC 动态值与 `treeview`/`filetree` A2R 递归记录）与 `PLAN-1225`（015-notes / 028-launcher / 029-photo-gallery / code-editor 原页 `AUTO_UI_ENGINE=ac` 真窗全部 `exit 0`、`errors=[]`）全部落地。
- **W3 与对称口径**：`PLAN-1074` / `1187` / `1192` / `1193` 已闭合；2026-12-03 用户裁定接受 `a2r_overlay` 对称口径并关闭 `D-1074-02`（见 [m2-autoui.md](m2-autoui.md) §15）。
- **AGE 2D/3D/Topdown**：`PLAN-1102` / `1104` / `1105` / `1191`（AC + 冷包）与 `1076` / `1077` / `auto-ui/PLAN-103`（A2R 独立发行 + 冷包）已独立复审归档。

## 5. AAC CL 所有权边界与具名遗留（SD-CL-OWNER）

- `PLAN-1068` T-05（`156/156 PASS`）与 T-11..T-17 完成 AAC CL 前端/语义/HIR/MIR/29-模块 Windows std 闭包与 `gen-next` Boot（`boot-exit=177196742`, `abc=667691B`, `objects=158`）实证；独立三代自举与剩余规模优化由 `PLAN-1142` / `PLAN-1143` 承接。
- **具名遗留边界**（不隐藏、不静默放宽）：
  - `obligation_ledger`: `3 passed; 5 failed`（`L-29` `m2-scheduler.md` sha256 钉漂移 `D-1108-03`，归 `PLAN-985`）。
  - `D-1068-GEN2-COMPILER-MEM`: `gen-next --compiler-entry` 需约 `23.45 MB > 16 MB` 冻结 `verify-memory` 上限（归 `ace-av` / `PLAN-1143`）。
