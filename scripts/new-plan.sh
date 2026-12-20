#!/usr/bin/env bash
# new-plan.sh <slug> — 中央取号并创建 plan 文件骨架（v2 frontmatter，Plan 467 对齐 auto-plan 范式）
#
# 仅 Windows 的 master 主检出取号。Spark 同步已分配的计划，不能用本机锁跨主机排重。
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

if [[ $OSTYPE != msys && $OSTYPE != cygwin ]] ||
   [[ ! -d "$ROOT/.git" || $(git -C "$ROOT" symbolic-ref -q HEAD) != refs/heads/master ]]; then
  echo "error: 仅 Windows 的 master 主检出可创建 auto-lang 计划。请从 Windows 同步已分配的计划文件和编号。" >&2
  exit 1
fi

if [ ! -f "$ID_FILE" ]; then
  echo "error: $ID_FILE not found" >&2
  exit 1
fi

# 对并发取号串行化。锁只覆盖选号、落盘和更新计数器。
lock_dir="$PLANS_DIR/.next-id.lock"
if ! mkdir "$lock_dir" 2>/dev/null; then
  echo "error: cannot acquire $lock_dir; check for another allocator" >&2
  exit 1
fi
trap 'rmdir "$lock_dir"' EXIT

HIGH="$(tr -d '[:space:]' < "$ID_FILE")"
if ! [[ "$HIGH" =~ ^[1-9][0-9]*$ ]]; then
  echo "error: invalid next plan number in $ID_FILE" >&2
  exit 1
fi

plan_exists() {
  compgen -G "$PLANS_DIR/$1-*.md" >/dev/null ||
    compgen -G "$PLANS_DIR/archive/$1-*.md" >/dev/null
}

# .next-id 必须大于已有计划号。只复用明确释放的编号，其他历史空洞不动。
# 计划文件本身即占号记录，归档后也不可再领。
next_available() {
  local candidate
  if [[ -f "$PLANS_DIR/.released-ids" ]]; then
    while IFS= read -r candidate || [[ -n "$candidate" ]]; do
      candidate=${candidate%$'\r'}
      [[ "$candidate" =~ ^[1-9][0-9]*$ ]] || continue
      if (( candidate < HIGH )) && ! plan_exists "$candidate"; then
        echo "$candidate"
        return
      fi
    done < "$PLANS_DIR/.released-ids"
  fi
  echo "$HIGH"
}

ID="$(next_available)"
if plan_exists "$ID"; then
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

if (( ID == HIGH )); then
  HIGH=$((HIGH + 1))
  echo "$HIGH" > "$ID_FILE"
fi
echo "created: $PLAN_FILE"
echo "next id: $(next_available)"
echo "提醒：请先在 master 上 commit .next-id 与 plan 骨架，再创建分组平铺 worktree：git worktree add D:/autostack/.wt/lang-${ID}/auto-lang -b plan-${ID}-dev（Plan 529 布局）。"
