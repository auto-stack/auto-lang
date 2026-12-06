# ACE M2 认证（A阶段）——规范与证据边界

> 适用范围：M2-A 阶段出口（M2A-08）的认证口径、分母账本与组合证据。B 阶段
> （W1/W2/W3/OS 波与全产品、安装/退役）在 [PLAN-985](../../plans/985-ace-m2-certification.md)
> 及 986/987 按原合同收口；本文件只沉淀 A 阶段**已验证**事实，未交付面保持 B-pending，
> 不以计划代现状。来源基线：PLAN-985 r29（work f93508199＋ecc282df1，独立phase复审
> pass；M2A-08 正式收据与 delivery SHA 见该计划 §5/§9）。

## 1. 阶段口径（WAVES/EVENT-SPLIT，2026-11-16 用户裁定链）

- M2 拆 A/B 逐切片交付：A＝普通语言/新库/非图形 FFI/SDK 原范围＋MIN-A 三件
  （MIN-A-UI＝980/NATIVE、MIN-A-AGE＝981 SOURCE/SESSION/LANGUAGE/PROOF 的 A 部分、
  MIN-A-OS＝OS064 HOST/PROOF 的 A 部分）＋RG-A01/02/06；完整 UI/Widgets/图形三波、
  OS 全量、安装/退役归 B，逐行保 owner/关闭 oracle，不删分母。
- 985 是消费者/认证者：正式来源＝**已合入 master＋已复审收据**（repo/SHA、
  源闭包 hash、Schema/SDK 身份、独立 oracle、producer→consumer）；工作树 WIP、
  整包 executing 不充接口缺失，也不以整包未勾拒收已交切片。
- #6i 冻结身份：980 WEB 语法扩展造成的 grammar-id 漂移由 981 事件 A 切片关闭
  （冻结测试 `plan981_grammar_scope` 新基线绿）；985 拒过期来源，旧身份按 MISS 规则失效。
- R69-2 替代口径（已裁定接受）：带参/带载荷事件派发在 A 以**一律不可执行的具名拒**
  （fail-closed＋零状态/UI 效果）兜底；错 arity/type、重复 binder、未绑定名的逐项
  诊断归 B-W1（`D-981-EVENT-A-REMAINDER`）。A 业务引入带参时按 EVENT-SPLIT 提升规则
  只提升所用最小子面。

## 2. A 分母与义务账本（autolang.ab-obligations/1）

- 载体：`crates/auto-lang/test/cases/ace-m2/m2-cert-985/ab-obligations.tsv`
  （162 父行＝959 冻结 L/S/A/B/C/D/E/F/K＋Design56 FFI/LIB 增补；每行
  successor×phase×disposition×evidence_state×evidence_ref）。
- 校验：`cargo test -p auto-lang-core --lib obligation_ledger`——缺行/重复/错
  source/非收据路径/pending 虚报（证据膨胀）必红；`landed` 行必须锚定
  `docs/specs/` 或 `docs/plans/archive/` 实文件且 sha16 前缀匹配当前内容
  （陈旧/伪造收据红）；收据漂移随 master 沉淀重钉，不以旧 pass 冒当前来源。
- 词表（r29 扩展）：disposition 含 `user-deferred`，仅允许具名 Godot 目标行
  （B-04/B-06，M2-TARGET-SCOPE-20261116 用户裁定；allowlist 外＝红），
  且必须保持 pending（deferred 永不记 PASS/NA）。
- 已裁定归 B 的 A 行（映射理由记 PLAN-985 §5 r26/r29）：L-45（NavCall，A-min
  条件位空→W1 起）、S-20/S-21（media/terminal，产品宿主域 successor＝980/984/OS064，
  A 见证零消费→波次）、S-25（c 面，route C：GAP-982-CONFIG-ACE→B）。
- 准入四族负控（旧 binary/陈旧身份、emit 冒 run、假 worker PASS、timeout 冒负例）
  绑定 `m2-cover-985` 语料与 av_protocol 具名控件；父侧独立裁判，worker 不见期望。

## 3. 组合认证（MIX-01..07 A 腿）

- **MIX-07（同一工程组合，A 实跑）**：`ace-abi conformance f0_t16_mix07` 两例——
  1043 平台文件选择（suffix 装配 TargetOs＝Windows 选 `.rs.at` 实现）→配置文件
  真机读取＋钉版 serde_json=1.0.151 解析（use.rs 公开 API，真 cargo 单元机器码，
  独立 oracle＝进程内另一份 serde 副本）→被证等值流入 use.c SQLite（钉版 3.46.0
  融合库 cl 真码）写入/聚合回读→双车道协作取消（Cancelled 分类独立，取消后项目
  coherent）；V-08 负控三具名（删实现文件＝`load.no-provider-impl` 红、坏配置
  文档＝解析失败值 -1＋恢复、缺路径＝-8）。单例 ≤10s 门。装配道支持 dep 标注
  走真依赖 cargo 构建（dep-free 原路不变）。owned/读帧轴绑定 `out_frame_1064`
  （AV OutBytes）已交证据；仓外安装/退役复核归 986/987。
- MIX-01..06 A 腿绑定 owner 正式证据（不重跑未变输入）：MIX-01→960/962/963/964
  归档套件＋m2-cover owned-relay；MIX-02→966＋978（t14 精确失效）；MIX-03→968＋
  974＋983/A（PORT/PROOF 真 TCP），完整 UI×HTTP×Web 产品组合＝B；MIX-04→961＋
  975＋976＋967 六路径；MIX-05→981 PROOF-A 组合包，direct/RQ 两视图＝B W1+；
  MIX-06→984/A B-EMBED＋OS064/A MIN-A-OS，真实 OS 终验＝B。

## 4. M2A-01..08 门级（A 出口现值）

| 门 | 现值（收据回链见 PLAN-985 §5 r29） |
|---|---|
| M2A-01 分母/矩阵 | 959 冻结＋162 行重冻＋ledger 8/8 |
| M2A-02 语言 | 962-970/972 归档＋976/977-PY/979/980-A/981 MIN-A-AGE 接收 |
| M2A-03 标准库 | 947/948/972＋973/974/975→1064/1065 归档（S-07..S-18 landed） |
| M2A-04 FFI/装配 | 966/967/968＋File(1065)＋978＋T-09 审计＋MIX-07 实跑 |
| M2A-05 RG-A01..06 | 971/A＋RG-A01/02/06＋MIN-A-UI/AGE/OS 三件 |
| M2A-06 T-A01..A03 | 闭环（T-A01 矩阵/T-A02 cover/T-A03 重冻＋并集） |
| M2A-07 | 966/970/978 归档 |
| **M2A-08** | **成立**（A批 phase fold 落主；正式收据＋delivery SHA 见 PLAN-985 §9） |

A-required 无 unknown/NOT_RUN；Linux 全部实跑认证归 1063（NOT_RUN 不充 PASS）。

## 5. B-pending（具名，不因 A 出口消失）

977/B（REVERSE 等）、980 B 批（B-AV/W1 起、WEB/TAURI/RUST 产品）、981-B
（W1/W3 余量、EVENT-B 三件、`D-981-PROOF-AV-SCENE` 等）、982-984 B、OS064 B 波
（A01-28/ASSEMBLY）、1066-B（载体迁移/250 编译）、1067/1068（AC 补齐/三端一致）、
986/987（安装/退役）、1063（Linux 实跑）。矩阵 B 行＋user-deferred 两行＋
KNOWN-DEBT 台账为索引，关闭以各自原 owner 收据为准。

## 6. 来源

[PLAN-985](../../plans/985-ace-m2-certification.md)（r29 A批 work/review/fold
收据链）、[Design55](../../design/55-ace-m2-complete-language-and-product-replacement.md)、
各 owner 归档计划与 `docs/specs/ace-migration/m2-*.md` 已沉淀规范。


## PLAN-1096 增量（AV 语言齐平完整验收）

AV 语言出口证书（`IF-AV-LANGUAGE-PARITY/1`）本包落地：唯一 canonical 语料
AV 视图逐 required 行真实执行，新增 control-effects / source-change / uncaught
三条收口 case；FINAL-COVERAGE（逐行身份+实际结果）与 FINAL-CONTROLS（删行/
改 oracle/错源/零选中可区分失败）齐备。AC/A2R 未交执行行保持 pending 给
1068，不在迁移表消失、不冒多端 PASS；非 AV 检查不计入本 AV 证书。历史收据
不改，来源见 [PLAN-1096](../../plans/1096-av-parity-full-language-certification.md)。

## PLAN-1068 增量（M2-B 多后端总体验收与出口收据，SD-EXIT / SD-AC-WAVE2）

- **M2-B 五后端齐平出口成立**：AV / AC / A2R / A2C / A2PY 逐行矩阵、库/调度/ABI/构件、`PLAN-1169`（A2PY 623 PASS / 2 SKIP）、`PLAN-1171`（AC 前端）、`PLAN-1222`（A2R 544 PASS）、`PLAN-1223`（AC 原生 528 PASS）、`PLAN-1224`（包标准库/OutBytes/SQLite）、`PLAN-1225`（W2 原页 AC）、`PLAN-1226`（调度/固定组）及 `PLAN-1061 V-HELLO`（A2C Linux 控制台 `5e814f8d6c`）均已完成接收，详见 [m2-three-backend-parity.md](m2-three-backend-parity.md)。
- **A2C 口径修订（SD-EXIT）**：A2C 保留原 required ABI/构建/运行与 `V-HELLO`；完整语言齐平记为增强项，不阻 M2-B 出口。
- **桌面 W2/W3 与 AGE**：W2 原页 AC 与 W3/AGE 实证均已接收，A2R 静态/标量页沿 2026-12-03 `a2r_overlay` 裁定闭合；`obligation_ledger` `L-29` `D-1108-03` 钉漂移（`3 passed; 5 failed`）继续归 `PLAN-985` 处理。

## PLAN-985 r47 阶段接收（M2-B 义务账本 134/162 landed）

- **正式接收**：已归档的 [PLAN-1068](../../plans/archive/1068-ace-m2b-three-backend-parity-and-aac-proof.md)（`4eddc8def1` + `0fb9fc3c81` 收尾修复）及其前置（`1169`、`1171`、`1188`、`1190`、`1217`、`1222`–`1226`、`1234`、`1235`）以及已归档的 `980` / `977` / `971` / `984/SHELL` 正式收据已纳入 M2-B 认证账本。
- **账本状态（`ab-obligations.tsv`）**：由 `126/162 landed` 推进至 **`134/162 landed`（`28 pending`、`0 inflight`）**，新增落位 8 行（`L-45`、`C-01`、`C-04`、`C-09`、`C-10`、`B-07`、`D-09`、`F-13`），并重钉全部 `landed` 行的最新规范 SHA-16 摘要；`obligation_ledger` **8/8 PASS**（关闭当前 `master` 上的 `D-1108-03` 钉漂移）。
- **余留 `pending`（28 行，具名归属）**：`2` 行用户裁定延期（`B-04`、`B-06`）；`1` 行 M3/v0.7（`C-05`）；`1` 行 `PLAN-982`（`A-11`）；`12` 行 `PLAN-984` / `auto-os/PLAN-064`（`S-20`、`S-21`、`F-01`..`F-05`、`F-08`、`F-09`、`F-14`、`K-03`、`K-05`）；`12` 行 `PLAN-986` / `987` / `959` 安装切换与退役（`S-25`、`B-10`、`C-08`、`C-11`、`F-12`、`F-15`、`K-01`、`K-02`、`K-04`、`K-06`、`K-07`、`K-08`）。

## PLAN-985 r48 阶段接收（M2-B 义务账本 137/162 landed）

- **正式接收**：将 [m2-os-apps.md](m2-os-apps.md)（SHA-16 `c5ec2d5ffe431739`）沉淀的 `984` 全部 6 个非 OS 产品批次（`EMBED` / `SHELL` / `AI` / `EDIT` / `CODERS` / `CODER`）、非清单可达消费者子批次（`B-CLOSURE-BOOK` / `B-CLOSURE-ASHGUI`）以及 `auto-os/PLAN-064` 已落主的 `B-A08 (028-launcher)` 阶段收据纳入 M2-B 认证账本。
- **账本状态（`ab-obligations.tsv`）**：由 `134/162 landed` 推进至 **`137/162 landed`（`25 pending`、`0 inflight`）**，新增落位 3 行（`F-05`、`F-08`、`F-09`），并重钉 `F-13` 至 `m2-os-apps.md:c5ec2d5ffe431739`。
- **余留 `pending`（25 行，具名归属）**：`2` 行用户裁定延期（`B-04`、`B-06`）；`1` 行 M3/v0.7（`C-05`）；`1` 行 `PLAN-982`（`A-11`）；`9` 行 `PLAN-984` / `auto-os/PLAN-064`（`S-20`、`S-21`、`F-01`..`F-04`、`F-14`、`K-03`、`K-05`）；`12` 行 `PLAN-986` / `987` / `959` 安装切换与退役（`S-25`、`B-10`、`C-08`、`C-11`、`F-12`、`F-15`、`K-01`、`K-02`、`K-04`、`K-06`、`K-07`、`K-08`）。

## PLAN-985 r49 阶段接收（M2-B 义务账本 142/162 landed）

- **正式接收**：`auto-os/PLAN-064` 归档收据（r32、`103/103`，`b6f303a`；`main@66661fd`，closeout `110e834`）及其在 [m2-os-apps.md](m2-os-apps.md)（SHA-16 `dd1f963e777d6679`）的「OS-064 归档收据」节：`B-HOST` / `B-PROOF` / `V-MIX`、`A01`–`A30` 逐批 I/V/R、`V-SHELL-AGE`、画廊容器与桌面 Vue 车道，两份独立复审 PASS。
- **账本状态（`ab-obligations.tsv`）**：由 `137/162 landed` 推进至 **`142/162 landed`（`20 pending`、`0 inflight`）**，新增落位 5 行（`S-20`、`S-21`、`F-02`、`F-03`、`F-04`），并重钉既有锚点 `F-05` / `F-08` / `F-09` / `F-13` 至 `m2-os-apps.md:dd1f963e777d6679`。
- **随收据保留的具名边界**：`D-984-08`（桌面 `shell/*.at` A2R 车道 → `PLAN-1249`）、`D-984-09`（AC 车道缺同源 `ac_text_runtime.lib` → `PLAN-986`）、`D-984-10`（已交付产品内的旧引擎可达 → `987`）。
- **余留 `pending`（20 行，具名归属）**：`2` 行用户裁定延期（`B-04`、`B-06`）；`1` 行 M3/v0.7（`C-05`）；`1` 行 `PLAN-982`（`A-11`）；`4` 行 `PLAN-984` / `auto-os/PLAN-064` 余项（`F-01`、`F-14`、`K-03`、`K-05`）；`12` 行 `PLAN-986` / `987` / `959` 安装切换与退役（`S-25`、`B-10`、`C-08`、`C-11`、`F-12`、`F-15`、`K-01`、`K-02`、`K-04`、`K-06`、`K-07`、`K-08`）。

## PLAN-985 r53 B 候选验收：未通过（不签发候选收据）

**结论**：2026-12-06 按 [PLAN-985](../../plans/985-ace-m2-certification.md) r52 候选交接门执行 T-04，同版候选 **未通过**，`AC-B-TEST-AUDIT` 的阻签条件触发；本轮不签发候选收据、不向 PLAN-986 交付候选。本节只登记已审事实与下游待证，**不是**候选能力或产品验收的签收。逐项数字、命令与归因见 PLAN-985 §0 r53 与 §9 的 T-05 复审记录。

- **候选身份**：auto-lang `3a597e300d`（账本/规范簿记 `a51b66879e` 叠加，代码同源）、auto-ui `deb0d921`、auto-man `2078b810`、auto-web `5d974063`、auto-down `5b2dd60`、auto-os `f6fd61c8`；工具包 sha256 前 16 `auto-ui-tool.exe 4b71d556a8230bed`、`auto.exe 9e31aba98ded400d`、`ui-desktop.exe 1018fb9ea8d4142c`。
- **义务账本**（`crates/auto-lang/test/cases/ace-m2/m2-cert-985/ab-obligations.tsv`）：接收 PLAN-984 归档，`F-14` 落位；**162 行 = `143 landed` / `19 pending` / `0 inflight`**。19 行 pending 的归属：用户裁定延期 3（`B-04`、`B-06`、`C-05`，终验按已裁定的具名延期记终态）；交 986 FINAL 8（`C-11`、`F-12`、`K-01`、`K-04`、`K-06`、`K-07`、`K-08`、`K-05`）；交 987 7（`S-25`、`A-11`、`B-10`、`C-08`、`K-02`、`K-03`、`F-15`）；`F-01` 只剩 AC 分项（`D-984-09` → 986 FINAL）。
- **候选实查**：`K-03`、`K-05` 在候选上仍开；`F-15` 的 959 冻结账与现状不符（`auto-forge-legacy` 后端路径依赖 auto-lang 仓的 `auto-atom`/`auto-val`），账目更正归 987。
- **未通过的必验项**：主检出 `cargo t all` 31 PASS / 4 FAIL / 3 N/A，`auto-lang` 组整组未执行（`D-1148-02`），`infra-fixed` 新红（`ace-ape` 入 `all`，PLAN-1183 `4adcb804a7`）；ACE 官方组 4604 个不同用例有终态、75 个在任何组未通过（含文法 ID 冻结、`List.new()` 推断、控制台负控失效、`governance`/`ace_m1` 套件、text 运行时 `_fltused` 19 条等）；`ace-workspace` 在 1800s 截止下留 2083 条未执行。
- **候选上通过的面**：OS-064 四道门在候选工具包上 `V-SHELL-AGE` 21/21、`V-NEG`+`B-A01` 5/5、宿主/证明/组合 4/4、子模块 healthy；桌面五模块 AV 5/5、A2R 5/5，AC 0/5（`D-984-09`）；`ace-native` 530/530、`ace-adapters` 122/122。
- **未执行**：`ace-perf`；AutoUI 三波逐页、逐 App 与 Web/Man/Gen 产品收据在本候选上的复验；`V-B-TEST-DEFECT`。
- **构建前提**：auto-man 与 auto-os 主干 `Cargo.lock` 未随 auto-lang 新增依赖更新，`desktop.ps1` 的 `--locked` 在本候选上构建不出 `auto.exe`/`ui-desktop.exe`（锁差异为纯新增：`regex`、`rustls`、`rustls-pki-types`、`ureq`、`webpki-roots`、`ring`、`ace-source-cte`）。PLAN-986 打包前须先落锁。

**下游待证（随记录交接，不随候选签发）**：986 FINAL——`D-984-09`（入口：OS-064 模块构建流程并冻结同源 `ac_text_runtime.lib`；关闭条件：桌面五模块 AC 车道 5/5 存活）、`D-984-03`、UK-11/UK-12、`K-05` 及安装/发行行；987——`D-984-10`、UK-06（987 侧尚无接收记录）、`K-03`、`F-15` 账目更正及退役行。候选重新送审的前置：上述阻断项由各 owner 关闭并在同版候选上复跑。

## PLAN-985 r54 B 候选认证通过与 PLAN-986 交接收据

**结论**：2026-12-07 按 [PLAN-985](../../plans/archive/985-ace-m2-certification.md) r54 合同完成 M2-B 同版候选最终验收与 T-05 独立只读复审（`pass`，0 blocker）；六仓清洁基线 `--locked --offline` 候选工具包与完整义务账本已正式认证并落主，向 **PLAN-986 FINAL** 签发下游安装与发行交接收据。

- **六仓候选身份**（全部工作树 clean、`--locked --offline`）：
  - `auto-lang`：`plan-985-dev` 独立复审代码基线 `264674389fc0ae0aa822826b7ec5d02395c17866` → 变基等价（`git range-diff` 28/28 全 `=`）落主 `b2805875ebe1e298fe68727d9626145dc6913208`（后接纯文档/规范交付提交）；
  - `auto-ui`：`deb0d921649657288cf9021c682e7d3d3b47ebf4`；
  - `auto-man`：`3d9d879db2fcfa4cf82767ae6a7a1bfc011974f2`；
  - `auto-web`：`5d974063ba0d44c6052de0432c211595867f9d45`；
  - `auto-down`：`5b2dd60ef50070c769221fb9d3506fd094a0a042`；
  - `auto-os`：`e201e5a4a03df1b2339d78a23c8e8c93e10e9a65`。
- **盖章候选产物清单**（`ace-candidate.json`，`format: 1`，`plan: "PLAN-064/B-HOST-I"`；具名保留目录 `D:/autostack/plan-artifacts/plan-985/formal-candidate-264674389f/candidate/`，owner：`PLAN-985 -> PLAN-986 FINAL`）：
  - `auto-ui-tool.exe`：blake3 `7fc7954b7bc070b6340818f787f54f9c72ce486aad1611214a76a561805c5882`，SHA-256 `5BD26F71E190A2818720C9A81D160B934E02C0149D9995937C4431064289184F`；
  - `ui-desktop.exe`：blake3 `a5dbb44a8fbd52dee82e96eb8ba66710fd779886919d410d9e3dbd79c5b4495f`，SHA-256 `48F9A701A04C1E0E993DDACBCC019A889F823F649C1556BDFE93049F34826EC2`；
  - `auto.exe`：blake3 `37ea60a3c95625f9085b34136e4d8faa2a6e98eca7db2b625d846cd55f7d519a`，SHA-256 `964A678497677F26D542F6D6B559AB80650CFFC070F1ED9A6E72C33E184743E7`。
- **完整固定组与单测实跑结果**：
  - `auto-lang-core`：`1695 executed / 11 excluded`，PASS（`38.32s`；`obligation_ledger` **8/8**、`aac_baseline` **8/8**、`value_json` **3/3**、`plan814` **3/3**）；
  - `auto-lang`：`1777 executed / 871 excluded`，PASS（`191.61s`）；
  - `auto-generation-core`：**51/51 PASS**（`41.97s`）；
  - `infra-fixed`：**113/113 PASS**、`corpus`：**240/240 PASS**、`ace-batch`：**12/12 PASS**、`ace-source`：**1325/1325 PASS**（`125.25s`）；
  - `ace-facade`：**226/226 PASS**（`54.68s`）、`ace-runtime`：**84/84 PASS**、`ace-native`：**530/530 PASS**（`94.33s`）；
  - `ace-host-suites`：**25/25 PASS**（`1 excluded`，`50.58s`）、`ace-rust-lowering`：**4/4 PASS**（`3.90s`）、`ace-toolchain`：**97/97 PASS**；
  - `ace-abi`：**397/397 PASS**（`0 excluded / 8 skipped`，0 live descendants after `264674389f`）；
  - `ace-adapters`：**122/122 PASS**（`5 excluded`）；
  - `ace-av`：并发全跑 `2256 PASS / 4 FAIL`（4 条均为并发墙钟预算触发），`-j 1` 串行重放 **4/4 PASS**（`74.36s`：`crypto_1229_v01a` `6.345s`、`crypto_x509_1245_v04b` `39.371s`、`error_testing_1237_v03` `2.481s`、`sys973_v03` `26.159s`）；
  - `ace-native-worker`：**43/43 PASS**（`10.75s`，关闭 `SF-1` 含 `cache::native_cache_trace_records_stage_spans` 与 `protocol::ac_stage_valid_check_carries_canonical_hir_and_trace`）与 `auto-test-case`：**169/169 PASS**（`2.15s`），联合墙钟 `14.92s`。
- **OS-064 四道门实跑**（绑定 `AUTO_OS_CANDIDATE_DIR=.../formal-candidate-264674389f/candidate`）：
  - `test_v_shell_age.py --strict-shell`：**21/21 PASS**（`exit=0`）；
  - `test_v_neg_and_ba01.py`：**5/5 PASS**（`exit=0`）；
  - `test_host_proof_mix.py`（显式回显 `AUTO_OS_CANDIDATE_DIR` 与 `ace-candidate.json`）：**4/4 OK**（`68.934s`，`exit=0`）；
  - `check-app-submodules.ps1`：**healthy**（`manifest_repo_entries=28 / missing_pac_at=0`，`exit=0`）。
- **义务账本终态**（`ab-obligations.tsv` SHA-256 `72B2B96047A3769E87D00CC6A339A4E8016EB9BFDCDB9E33A9CE127C8048DF9B`，**162 行 = `143 landed` / `19 pending` / `0 inflight`**）：
  - 用户裁定延期至 v0.7（3 行，`r51` 裁定）：`B-04`、`B-06`、`C-05`；
  - 正式交接 **PLAN-986 FINAL**（9 行）：`F-01`（桌面 AC 车道 `D-984-09`）、`C-11`、`F-12`、`K-01`、`K-04`、`K-05`、`K-06`、`K-07`、`K-08`；
  - 正式交接 **PLAN-987**（7 行）：`S-25`、`A-11`、`B-10`、`C-08`、`F-15`（含 `auto-forge-legacy` `auto-atom`/`auto-val` 账目修正）、`K-02`、`K-03`。
- **诚实边界与排除项**：`ace-perf` 按 2026-11-12 裁定（PLAN-1016）独立于日常与每计划收尾门；Linux/WSL 用例按 2026-11-14 裁定在 Windows 宿主排除，归专用 Linux 环境与 `PLAN-1063`；AutoUI 3 波 104 页、30 OS App 及 Web/Man/Gen 逐页矩阵沿各已归档 M2-B 计划收据（`1068`/`1072`/`1073`/`1074`/`1097`/`982`/`983`/`984`/`OS-064`）并与 OS-064 同版四门联合核验；`V-SHELL-AGE` 桌面 AC 车道所用回退 `ac_text_runtime.lib` 保持具名债务 `D-984-09`，随候选交 **PLAN-986 FINAL** 冻结与闭合。
