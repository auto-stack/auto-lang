#!/usr/bin/env bash
# new-plan.sh <slug> — 中央取号并创建 plan 文件骨架（v2 frontmatter，Plan 467 对齐 auto-plan 范式）
#
# 重要：必须在 master 主检出上运行（不要在 plan-NNN worktree 里取号），
# 否则并发 worktree 会撞号（历史教训：336/337/338/342/351/355/359 重复）。
# 取号成功后应立即 commit .next-id 与新 plan 骨架，再开分组平铺 worktree（Plan 529：git worktree add D:/autostack/.wt/lang-<NNN>/auto-lang -b plan-<NNN>-dev）。
# 范式：/auto-plan:new 起草（status: drafting）→ work 执行 → review 复审 → merge 沉淀归档。
# 骨架章节 §0–10 对应 auto-plan:new 的位置表；§5 的规范增量（SD-*）是 merge 落 Spec 的唯一依据（PLAN-1004）。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ID_FILE="$ROOT/docs/plans/.next-id"
PLANS_DIR="$ROOT/docs/plans"

if [ $# -lt 1 ]; then
  echo "usage: $0 <kebab-case-slug>" >&2
  exit 1
fi
SLUG="$1"

if [ ! -f "$ID_FILE" ]; then
  echo "error: $ID_FILE not found" >&2
  exit 1
fi

ID="$(tr -d '[:space:]' < "$ID_FILE")"
if ! [[ "$ID" =~ ^[0-9]+$ ]]; then
  echo "error: $ID_FILE does not contain a number: '$ID'" >&2
  exit 1
fi

# 防御：若该编号文件已存在（活跃区或归档区），直接报错，不覆盖
if ls "$PLANS_DIR/${ID}-"*.md "$PLANS_DIR/archive/${ID}-"*.md 2>/dev/null | grep -q .; then
  echo "error: plan $ID already exists on disk; bump .next-id manually after checking" >&2
  exit 1
fi

PLAN_FILE="$PLANS_DIR/${ID}-${SLUG}.md"
NOW="$(date +%F)"
cat > "$PLAN_FILE" <<EOF
---
plan_id: PLAN-${ID}
status: drafting               # drafting → executing → execution_done → reviewed → archived
feature_name: ${SLUG}
author: []
created_at: ${NOW}
updated_at: ${NOW}

# /auto-plan:review 逐项核过 §5 的 SD-* 后定稿（无契约变化则保持为空）：
supersedes_spec_components: []
new_spec_components: []
touched_goals: []             # 引用 docs/specs/goals.md 的 GOAL-NNN

affects: []                   # 受影响的 specs 路径，如 [auto-lang/vm]
current_step: 0
total_steps: 0
---

# [PLAN-${ID}] ${SLUG}

## 0. 变更摘要

## 1. 目标

## 2. 架构方案

## 3. 技术栈

## 4. 需求分析与背景调查
（承接哪条路线或已接受 Design；调用方今天能依赖什么：引用 docs/specs/overview.md 与相关 module Spec；
缺 Spec 时记明并核源码、测试与调用者）

## 5. 详细设计

### 规范增量
（每项已交付的契约变化一行，用稳定 SD-* ID；无契约变化时在此写明原因，表中不留占位行。
Design/Roadmap 状态更新单列在上方正文，不要求合成 Spec 增量）

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|

## 6. 测试设计

## 7. 验收标准
（每条用稳定 AC-* ID，并标明由 work、review 还是 merge 核验）

## 8. 执行步骤
（原子任务：精确文件路径 + 确切操作 + 验证命令；每步完成后追加 [✅ 已完成] 一行证据）

## 9. 复审记录
（本次计划的结果、数字、限制与来源写在这里，不写入 current-state Spec）

## 10. 待澄清事项
EOF

echo "$((ID + 1))" > "$ID_FILE"
echo "created: $PLAN_FILE"
echo "next id: $((ID + 1))"
echo "提醒：请先在 master 上 commit .next-id 与 plan 骨架，再创建分组平铺 worktree：git worktree add D:/autostack/.wt/lang-${ID}/auto-lang -b plan-${ID}-dev（Plan 529 布局）。"
