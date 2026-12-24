# M4 生成器同版重锁与回退

PLAN-1451 · Spark Linux ARM64 研究线 `aace-dev`。本页记录当前采用的生成器版本、独立重建配方、准入判据和回退方法；M4 生产默认入口与 `master` 不变。

## 1. 采用版本

- **生成器**：`auto-parser@c72274ca65aeb6cad5f6ffbe3a600597f8321b4b`（`main`，含 Parser-027 候选 `64219b2`；生成器对象 `2888a2ab5207…`，修订 `v3-inc-diags-host-output`）。
- **输入文法**：`grammars/auto-source.at` SHA-256 `f5d5b424d6fb98207410b9eab2d0864fd2b5ab8d7f977f0bfdef66fa1a55a988`；Overlay 顺序保持不变。
- **契约**：`aace-frontend/v2`、codec `v6`、内部页宽 `256`、宿主页宽 `32768`、源上限 `524288 B`。
- **选择理由**：原锁 `8125b5c` 在 V-04 的新增词法诊断编辑上不匹配（`MATCH 0`），越界编辑头触发 AV `trap:Overflow`；`c72274c` 在同源四类编辑上 `MATCH 1`、越界返回 `BAD_BOUNDS`，且宿主输出内部一致。历史 `2f7175c` 不能复现 1429 角色样本且不拒 CRLF 篡改；1429 样本实际由 `dfbe052`/`288c0bc`（`v2-fstr-capture`）生成。`6ca4374` 与原锁生成器相同但 core 有变化，不用于最终采用。
- **源构建**：按提交导出只读源码，在其同级放置真实 `auto-lang` 检出。依该版 Cargo 清单离线构建 `auto-parser-cli --features dialect --bin auto-parser`。四版均在 `--locked` 下因 lock 缺一行 `rustix` 先失败，记录后再以 `--offline` 构建并把 `Cargo.lock` 的 `+ "rustix",` 差异留档还原；不改上游仓。

## 2. 重建成品

从采用提交生成的当前锁定结果（`tests/aac-syntax/fixtures/aace-frontend/profiles.locked.json`）：

| config | profile | overlays | grammar_id | source_hash | domain_hash | total bytes |
|---|---|---|---|---|---|---:|
| `scalar` | `scalar` | none | `c6105d6196fe36b4…` | `b6e489cc603b196c…` | `74fddb96231c3a88…` | 298029 |
| `auto` | `auto` | auto-file-mode | `f4c22ff542915db2…` | `7d7d2de1940858e0…` | `bcaa81046d555343…` | 594129 |
| `auto-plain` | `auto` | none | `edab9c303a9c6c78…` | `e731fb700d249e68…` | `bcaa81046d555343…` | 587147 |
| `aac` | `aac` | none | `63e783c054cfc519…` | `2bce6a20c3999195…` | `e66c6a1ea648ccd2…` | 900736 |
| `config-document` | `config-document` | auto-config | `130f7519724d77c0…` | `c52ce5c314e89653…` | `a9e57b94e18b54b8…` | 356288 |
| `age-h0` | `age-h0` | auto-age | `15b9c30ebc84dbdd…` | `f9043844002dd547…` | `819c511e8add1b99…` | 321745 |
| `age-component` | `age-component` | auto-ui-component | `e7c37b715a495059…` | `a5b594c2ebfd8d5b…` | `cbf77b6dd8bd6615…` | 540423 |
| `age-package` | `age-package` | auto-ui-component | `1a2e1a2b4fff6232…` | `eb1ace3e0b5409b2…` | `93fa828740254642…` | 648664 |

独立角色样本（`tests/aac-syntax/fixtures/aace-domain-rows/`，`domain_rows.rs` 锁定逐文件摘要）：

- `conf-a` / `conf-b`：`config-document` + `auto-config` + `--domain-map cfg-roles-a/b.json`（B 仅将 `cfg-pair` 改为 `cfg-setting`）；GrammarId `130f7519724d77c0…`，source_hash `ae05d28db19cc6f3…` / `59da158ff4f0febd…`（完整值见 `domain_rows.rs`）。
- `cus-a` / `cus-b`：自定义文法 `custom-ui2.at` + `custom-ui2-a/b.json`（B 仅将 `widget_box` 改为 `panel-v2`）；GrammarId `176919ecdc004b8d…`，source_hash `ec284c645498757f…` / `2c71788e889d79a3…`。
- `ui-component`：`age-component` + `auto-ui-component` + `--domain-map ui-component-roles.json`；GrammarId `e7c37b715a495059…`，source_hash `5f4b9bdac6f14db4…`。
- `mini-age`：`--dialect` 样例；GrammarId `b3833991fa80b5d2…`，source_hash `3427d7920ff7f13b…`。

角色映射 JSON 与 `custom-ui2.at` 的记录见 PLAN-1429 报告（`master:docs/reports/plan-1429.md`）§4；在途副本曾置于本案材料 `plan-artifacts/plan-1451/inputs/`（merge 随材料删除）；不能从待验结果推导预期。

## 3. 独立重建命令

```bash
# $AP 为采用提交导出/只读源码根；同级 auto-lang 为真实检出
# 先按该版 `--locked` 尝试并留档预期的 lock 差异（见 §1）；还原后以 `--offline` 构建
cargo build --manifest-path "$AP/Cargo.toml" --offline -j 12 \
  -p auto-parser-cli --features dialect --bin auto-parser --target-dir "$P/parser-c72274c"
CLI="$P/parser-c72274c/debug/auto-parser"
# 八配置：两目录 gen1/gen2 各生成一次，比对逐字节与 --check，并做单字节/CRLF 负控
#   codegen --grammar <lang>/grammars/auto-source.at [--overlay <ov>] --profile <profile> \
#     --target aace-frontend --json -o <new-dir>
# 六角色样本：按第 2 节参数加 --domain-map 或 --dialect
```

- 每种版本在两个新目录生成；逐字节比较、`--check --json` 通过后才可复制入夹具。
- 装配：`prepare-m4-profile <config> <new-absolute-dir> --bundle <absolute-bundle-dir>` 只向新目录发布。
- 重开：`reopen_assembled_profile` 纯磁盘校验十文件闭包；`m4::generated_profiles` 的 `v01_external_reopen_*` 可直接消费 `M4_EXTERNAL_ASSEMBLED_ROOT`。

## 4. 准入、失败与回退

- 新锁在编译前拒绝旧锁整包（例如 `scalar` `aace_frontend_rt.at` SHA-256 drift）、单字节/CRLF 篡改、缺件、多件、换模块、伪造清单与重复目标；拒绝后不产生输出目录，既有发布包保持不变。
- 篡改后恢复原字节即可向新目录发布成功（旧完整包不就地覆盖）。
- **回退步骤**：实施前先保留上一完整包（原锁包目录/制品及其树/锁）。需要回退时，在该旧树的锁下纯磁盘重开并复验旧结果身份，再用旧版 `prepare-m4-profile --bundle` 向新目录重开；不得把旧包冒充新锁，也不得自动回落到手写前端。已验证旧树 `v01_external_reopen_scalar` 重开通过、旧结果身份为 `8125b5c` 锁。
- 变更生成器后必须同时更新：`tests/aac-syntax/fixtures/aace-frontend/`（40 文件）、`profiles.locked.json`、`scalar/manifest.json`、`tests/aac-syntax/src/m4_profiles.rs`、六个角色样本与 `domain_rows.rs` 常量，并重跑 `cargo t ace-aac ace-aac-frontend ace-aac-incremental` 及 1440/1442/1444 的显式消费入口。

## 5. 边界与未验

仅 Spark Linux ARM64 研究线 `aace-dev`。`master`、Windows、Aunix、真实 AGE/AutoUI/LSP 宿主、完整连续编辑（1453）、最终联合签收（1454）不在本案；M8.5 跨端重建按各自指南另验。
