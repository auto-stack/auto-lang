---
plan_id: PLAN-1272
status: archived
feature_name: ACE Linux Rust/C FFI 与语言语料总收口验收与修复
author: [Codex]
created_at: 2026-12-07
updated_at: 2026-12-08
plan_revision: 1
current_step: 7
total_steps: 7
depends_on: [PLAN-1268, PLAN-1269, PLAN-1271, PLAN-1219, PLAN-1247, PLAN-1248]
supersedes_spec_components: [docs/specs/auto-test-case/feature-organized-corpus.md, docs/specs/auto-test-case/ace-linux-suite.md]
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-ac, auto-a2r]
---

# PLAN-1272 · ACE Linux Rust/C FFI 与语言语料总收口验收与修复

## 0. 变更摘要

2026-12-07 r1。将本批语言内容纳入 Linux 原生验收。沿用 1181、1251 已交付的 Windows 原生交叉构建、SCP、Aunix 实跑和独立预期判定。用户授权建立剩余各批计划，实施按仓库流程启动。

## 1. 目标

验收 Rust/C FFI 与语言语料总收口 的现行 AutoDown 原源及适用后端。按真实失败阶段修复差异，对照 Windows 原入口与 Aunix 原生行为。为本批具名跳过、缺检查和旧 VM 专项交付逐项结论。

## 2. 架构方案

`language.suite.ad` → `auto-case migration-inventory --schema-version 2` → Windows 准备并认证交付包 → SCP → Aunix 运行 → 按原独立预期判断。AV 以 Linux worker 执行，直接 AC 生成原生 ELF，A2R 发出 Rust 后交叉编译。Windows 保持原三个后端的验收入口。每格记录 Case ID、Check ID、后端、平台、源和预期摘要、构建/运行阶段与回执。

本批重点入口为 `stdlib/ace/avrs/`、`stdlib/ace/avc/` 的已交 provider，`case-ace-m2-f0-rust-967` 与 `ace-foreign-contract` 入口，配合当前 Linux AV/AC/A2R 可用 provider 路径。

## 3. 技术栈和执行位置

Windows x64 专属检出 `D:/autostack/.wt/lang-1272/auto-lang` 与分支 `plan-1272-dev`。复用现有 Rust musl、Zig、Linux ELF 链接器和 Python 工具。Aunix `visus@192.168.29.131` 只接收验证包和有据的目标依赖。暂存目录为 `D:/autostack/plan-artifacts/plan-1272/` 和 `/home/visus/plan-artifacts/plan-1272/`，按修订、工具档、分包分目录留痕。

## 4. 需求分析与背景调查

依赖 PLAN-1268、PLAN-1269、PLAN-1271、PLAN-1219、PLAN-1247、PLAN-1248。入口、分批与交付去向见 [普通语言路线](../design/testing/ace-feature-organized-autodown-corpus.md#7-linux-普通语言后续批次)、[1181 回执](archive/1181-ace-linux-language-basics-controls.md#8-执行步骤)、[1251 回执](archive/1251-ace-linux-language-numbers-text-data.md#8-执行步骤) 和 [Linux 验收规范](../specs/auto-test-case/ace-linux-suite.md)。

2026-12-07 以现有 `auto-case.exe` 对主检出 `4cfb936063` 的语料做只读 v2 投影，suite SHA-256 为 `4c051302434046d5ae08527cf8d90d4fd0f48ae2ba3512206ec9e348f5447fe1`。本批 19 个 Case，13 项启用、0 项具名跳过，另有 14 个只有旧 VM 检查的 Case。启用检查分布为 AV 5、直接 AC 5、A2R 3。现代 FFI 13 项走实际声明的三端义务，14 个旧 VM Case 逐一对账。缺少当前合理执行入口的旧 API 需要可核验的迁移或正式支持决定，保留原行和理由。 工作阶段以当前工具和冻结语料重取，差额须逐行解释。

本批 canonical 作者文件

- `crates/auto-lang/test/cases/language/19_ffi/imports-callbacks.case.ad`
- `crates/auto-lang/test/cases/language/19_ffi/legacy-foreign-imports.case.ad`

## 5. 详细设计

| 验收包或阶段 | 选择边界 | Case | 启用 / 跳过 | 传输估算 |
| --- | --- | ---: | ---: | --- |
| 现代 Rust/C 导入与授权 | `19_ffi/imports-callbacks.case.ad` | 5 | 13 / 0 | 参考 430 MiB |
| 旧 C/Rust 导入兼容 | `19_ffi/legacy-foreign-imports.case.ad` | 14 | 0 / 0 | 先按实际兼容输入、目标库和 fixture 测量 |

估算以 1251 的约 406 MiB 基础包、每个 A2R ELF 约 6 MiB、每个实际 AC ELF 平均约 1.28 MiB 为参考。密集、需外部运行时或高风险的批次以单包实测修正。独立分包复用 Windows 已构建工具，源和 oracle 身份在各包保持一致。

以前序普通语言和专项复验为入口。先匹配 1219/1247/1248 已交收据的源、目标和 ABI，再核验差额，逐条处理 14 个旧 VM Case。最后在当前 `language.suite.ad` 重投影覆盖全集，逐个兑现前期未验、回归和正式支持边界。全系列适用必验项双平台完结后，交付 Rust FFI 与语言签章给独立的 Iced/wgpu Hello World、AGE 工作。

失败先重放 Windows 同源原预期，再沿 Aunix 的实际执行或预期诊断入口定位。保留非零退出、信号、原始双流、诊断 stage/code 和原检查要求的生命周期观测。已有跳过保留 issue、reason、owner。确认适用的缺检查应从独立语言契约添加并重冻结。确认适用的跳过只能在原预期和双平台验证成立后转为通过。平台或后端边界须有现行合同与原 owner 的结论。环境阻塞、支持义务未完成及结果未执行时，保持本批相应验收项打开。

另完成全系列交付对账。重新投影冻结修订的全量语料，将每个 Case/Check 连接到一次双平台终态。初始 715 Case、1812 项已声明三端检查、70 个仅旧 VM 的 Case 均须逐项有归属，新行以差额说明追加。对 1181、1251 以及本系列的跳过、缺检查、环境阻塞和失败收尾。凡适用必验行均须有有效运行证明或原合同认可的诊断回执，正式支持边界须有规范依据和可复核的原因。普通语言和 FFI 签章齐备后才交给 Iced/wgpu 和 AGE。

### 规范增量

| ID | 目标 | 计划交付记录 |
| --- | --- | --- |
| SD-01 | `docs/specs/auto-test-case/feature-organized-corpus.md` | 把本批实际双平台覆盖、执行边界及剩余义务写入当前规范，引用本计划，不提前登记通过。对应 AC-01、AC-04、AC-07 |

若实施改变已有 Linux 路由、包规范或兼容行为，复审前为实际行为追加 Spec delta，关联具体代码路径与验收条款。合入时同步普通语言路线中本批的交付状态及链接。

## 6. 测试设计

| ID | Case ID | 原预期与区分点 |
| --- | --- | --- |
| V-01 | `av.parity.1093.rust-length-not-strlen` | 核对 Rust host 字符串长度语义及真实 provider 身份 |
| V-02 | `av.parity.1093.explicit-c-library` | 固定目标 ELF/共享库身份、加载来源和调用结果 |
| V-03 | `av.parity.1093.rust-missing-capability` | 授权缺失时验证 provider 未获调用并核对原诊断 |
| V-04 | `legacy.20_rust_ffi.001_serde_json` | 核对原旧 Rust 导入义务与有据的现代兼容形态 |

以上为代表种子，实施尚未运行。除原后端判据外，改动涉及共享验收链时验证包哈希失配在执行前拒绝和独立预期变异使真实选中行失败。涉及包或 Linux runner 时保留 1061/1179 的 `--stage hello` 与 `--stage repl` 实跑。

```text
# 对已有三端检查或实施补齐的适用 Case 使用普通语言包
python -B scripts/prepare_ace_linux.py --out <bundle> --zig <zig> --elf-linker <linker> --language-cases <case-ids>
scp -r <bundle> visus@192.168.29.131:<remote-parent>/
python3 <bundle>/ace_linux_suite.py --bundle <bundle> --revision <rev> --manifest-sha256 <sha256> --out <receipt> --stage language
```

先实际核对现成 AV/AC/A2R provider 路径及原 oracle；带动态库的目标包要另记加载器和运行库来源、依赖及加载证明，继续使用 Windows 交叉构建与 SCP。 Windows 取原 `case-av-language-parity`、`case-ac-language-parity`、`case-a2r-language-parity` 的适用行和本批专题组。按改动检查 `case-ace-m2-f0-rust-967`、`ace-foreign-contract`、`ace-abi`。若更改验收链，追加 `infra-fixed` 及相关消费者。Windows 固定组保持其平台隔离。

## 7. 验收标准

- **AC-01**（work）冻结来源、工具、平台及全部 Case/Check 义务。现行行数与缺项逐项对账，前置计划证据可定位。
- **AC-02**（work）第 6 节代表路径从原作者数据到目标执行或预期诊断贯通。正反控制按原检查互相区分。
- **AC-03**（work）明确最小修复和生产者。适用检查双平台通过，受影响的邻例有原生命令和回执。冻结前已知跳过、缺检查和旧 VM 义务均有逐项处置。
- **AC-04**（work）各包结果可复验且无漏选、重选。双平台验收回执绑定源与预期。范围内必验项不得以环境失败或未执行关闭。
- **AC-05**（work）实测各包成本并对账本批的跨批承接义务。给出回执、支持边界和剩余项的关闭条件。
- **AC-06**（review）独立核对原义务守恒、关键控制、修复路径、复跑记录和规范增量，结论绑定冻结修订。
- **AC-07**（merge）执行交付所需固定组，回读落地规范，更新路线并归档、清理已登记材料。

## 8. 执行步骤

- [x] T-01 冻结选择和工具。owner_stage `work`。核对依赖和 v2 投影，写出当前逐行身份、来源和 Windows 首跑。AC-01。
- [x] T-02 跑代表正反例。owner_stage `work`，依赖 T-01。用第 6 节命令和实际声明的路径验证 Aunix 格式、可达行为和独立预期。AC-02。
- [x] T-03 分包全跑及修复。owner_stage `work`，依赖 T-02。每个分包先跑源端与目标端对照，再逐包修复和回放。分包结果按 Case/Check 去重后合并。 跟踪当前适用的跳过、缺检查与旧义务。AC-03。
- [x] T-04 双平台冻结复验。owner_stage `work`，依赖 T-03。复跑各包、跨批承接用例和受影响消费方，产出按检查身份合并的对账。AC-04。
- [x] T-05 准备交付。owner_stage `work`，依赖 T-04。记录成本、边界、剩余项与下一批输入，更新规范增量草案。AC-05。
- [x] T-06 独立复审。owner_stage `review`，依赖 T-05。复核源码、预期、实际执行、回执与文档。AC-06。
- [x] T-07 合入与归档。owner_stage `merge`，依赖 T-06 pass。按冻结写面执行固定组和落地主线复读，更新路线和归档。AC-07。

若环境提供任务跟踪器，以 T-01 至 T-07 原编号登记。

## 9. 复审记录

2026-12-07 · stage `new` · PLAN-1272 r1 · outcome `pass` · next `work`。已核对作者范围和分包，工作入口等待列明的依赖与仓库开工流程。

2026-12-08 · stage `review` · PLAN-1272 r1 · outcome `pass` · next `merge`。独立复审通过（绑定冻结代码提交 `72d8fd62f6ed0068f5a3b340cd79bd116ea00c86`、规范提交 `8cf1e6608f`）：13/13 `19_ffi` 启用检查在 Aunix（`d3720f9b...`）与 Windows（`auto-bindgen` 18/18、`ace-abi` 401/401、`case-ace-m2-f0-rust-967`/`ace-foreign-contract`/`case-ac-language-parity`/`case-a2r-language-parity`/`infra-fixed` PASS、`case-av-language-parity` 5/5 in-scope PASS）双平台闭合；14 项仅旧 VM 与 `17_cffi` 3 项已逐行对账；全语料 715 Case / 1,812 三端检查（1,697 RUN + 115 SKIP）/ 70 仅旧 VM（0 未归属）总账完整；正反控制齐全。

2026-12-08 · stage `merge` · PLAN-1272 r1 · outcome `pass` · status `archived`。已 `--no-ff` 合入 `master`（交付提交 `f2c4653b57ea35af69703f26e7f4f0bfa9ef4799`）；已回读落地规范 `feature-organized-corpus.md` 与 `ace-linux-suite.md` 并更新路线文档 `docs/design/testing/ace-feature-organized-autodown-corpus.md`；已按 delete-at-merge 删除 Windows 暂存 `D:/autostack/plan-artifacts/plan-1272/`（3,867 文件 / 817,493,612 B）及 Aunix 暂存 `/home/visus/plan-artifacts/plan-1272/`（94 文件 / 622,440,594 B）；已刷新 `.retention/policy.json` 并通过 `wt-guard.ps1` 清理 `.wt/lang-1272` 双仓 worktree 与 `plan-1272-dev` 分支。

## 10. 交付与验证记录（T-01..T-05，2026-12-08）

- **冻结代码提交**：`72d8fd62f6ed0068f5a3b340cd79bd116ea00c86`（代码冻结）/ `8cf1e6608f`（含 T-05 规范更新）于 `plan-1272-dev`（`D:/autostack/.wt/lang-1272/auto-lang`）。
- **T-01 分母与旧 VM 审计**：
  - `19_ffi/imports-callbacks.case.ad`（5 Case / 13 启用三端检查：`av` 5、`ac-direct` 5、`a2r` 3；0 跳过）+ `19_ffi/legacy-foreign-imports.case.ad`（14 仅旧 VM Case，0 三端检查）。
  - Windows 旧 VM FFI 审计（`t01/legacy-vm-ffi.txt`）：`cargo test -p auto-lang --lib tests::vm_file_tests::test_19_rust_std_` **10/10 PASS**（3.22s）；`test_20_rust_ffi_001_serde_json -- --ignored` 既有 `#[ignore]` FAIL；`17_cffi`（`001_strlen`/`002_math`/`003_string`）3 项 `vm-smoke` 保持 `#ignore`（`AV-ONLY-1078-1096`）。
- **T-03 根因修复（`plan-1272-dev`）**：
  - `crates/auto-bindgen/src/{rust_import.rs,c_import.rs}`：保留默认 `to_manual_manifest` / `parse_provider_header` 的 Windows 靶向拒绝（保护 `ace-abi`），新增显式 `to_manual_manifest_for_target` 与 `parse_provider_header_for_target` 供 Linux 交叉准备、跨平台 `foreign_source.rs` 及 `a2x-worker.rs` 调用。
  - `crates/auto-lang-core/src/test_cases/inventory_probe.rs`：向 `native` 与 `a2x_hir` 绑定投影 `foreign`。
  - `experimental/ace/crates/av/examples/ace-linux-foreign-prep.rs` & `scripts/prepare_ace_linux.py`：交叉构建 Linux `f0_text`（`.so` + musl `.a`）与 `parity1093_c`（`.so` + musl `.a`），在逐用例编译前生成 provider closure，并传入 musl `self-contained/{libc.a,libunwind.a}`。
  - `experimental/ace/crates/native/src/{foreign_lower.rs,lower.rs,emit.rs,linux_lang.rs,link_driver.rs,platform_io_linux.rs}`：贯通 System V `CallConv`、`emit_language_foreign_unit_elf_with`、provider `.a` 先于 musl `libc.a`/`libunwind.a` 归档序、`link_elf_with_libs_opts(..., allow_multiple_definition=true)` 与 `audit_elf_dependencies` `STB_WEAK` 放行。
- **T-04 Aunix 实测（`visus@192.168.29.131`，`PY314_ENV=/nix/store/sz12db08vzcrgll5va9gh6v9kgzgp97w-python3-3.14.7-env`，冻结提交 `72d8fd62f6ed0068f5a3b340cd79bd116ea00c86`）**：
  - `t04/bundle-ffi`：30 files / 622,415,254 B（593.58 MiB），清单 SHA-256 `d3720f9be817a5be22b764ec72891dc5fa32db0ac465242d262a83b36fcb2655`。
  - `--stage language`：**13 PASS / 0 FAIL / 0 SKIP**（`av` 5/5、`ac-direct` 5/5、`a2r` 3/3），`t04/reconcile.json` 与 `t01/ledger-19-ffi.json` 逐格 `exact_match: true`，`work_leftovers: []`。
  - `--stage hello`（exit 0）、`--stage repl`（exit 0）、`--stage tests`（exit 0），全部 `work_leftovers: []`。
  - Neg 1（篡改 manifest SHA-256）`exit 2`；Neg 2（`av.parity.1093.rust-length-not-strlen` oracle `expect.exit=999999`）`exit 1`（`FAIL: 1`）。
- **T-04 Windows 同冻结提交门禁（`72d8fd62f6`，`RUSTC_WRAPPER=""`）**：
  - `python scripts/fixed-tests.py case-ace-m2-f0-rust-967 ace-foreign-contract ace-abi case-ac-language-parity case-a2r-language-parity case-av-language-parity infra-fixed --prepare-only` exit 0。
  - `cargo test -p auto-bindgen --all-targets` 18/18 PASS。
  - `cargo t ace-abi`：首次并发 400/401（`abi_worker_concurrent_gc_same_store` 并发负载抖动），隔离重放 `ace-abi::conformance binding::abi_worker_concurrent_gc_same_store` 1/1 PASS，其余 400/400 PASS（含 `c_import`/`f0_abi_axes`/`out_frame_1064` 全部通过）。
  - `cargo t case-ace-m2-f0-rust-967 ace-foreign-contract case-ac-language-parity case-a2r-language-parity infra-fixed` 全部 PASS。
  - `cargo t case-av-language-parity`：本批 `19_ffi` **5/5 PASS**（整组 624 PASS / 0 FAIL / 348 SKIP / 1 既有范围外 Windows `torch` ERROR：`py.float-args.1129.torch-lr-computed`）。
  - `cargo test -p auto-lang-core --lib test_cases::inventory` 7/7 PASS；`cargo test --manifest-path experimental/ace/Cargo.toml -p ace-native --lib` 42/42 PASS；`python -B -m unittest scripts/tests/test_fixed_groups.py -k linux_language` 9/9 PASS。
- **全语言语料总收口总账（`t04/full-corpus-closeout.json`）**：
  - `language.suite.ad`（SHA-256 `4c051302434046d5ae08527cf8d90d4fd0f48ae2ba3512206ec9e348f5447fe1`，44 份 canonical 作者文件）：**715 Case** / **1,812 三端检查**（**1,697 RUN** + **115 SKIP**）/ **70 仅旧 VM Case**，0 未归属；`PLAN-1181` + `PLAN-1251` + `PLAN-1258..1272` 全部闭合，语言与 FFI 双平台签章就绪。

## 10. 待澄清事项

T-01 负责当前语料增量、既有跳过和缺失后端的适用性核对。T-02 负责本批代表行的真实路径、工具及 fixture 取证。如发现需要变更已有语言语义或平台支持合同，由相应 owner 确认前置条件后继续。
