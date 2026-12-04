---
name: clean-merged
description: Explicitly requested, proof-based cleanup of local branches and worktrees already merged into main.
---

# Clean merged branches

Only run when explicitly requested by the user.

1. Fetch and verify with `git branch --merged main` and `gh pr list --state merged` that a branch is truly merged.
2. Never delete `main`, the current checked-out branch, or any branch with unmerged commits or uncommitted worktree changes.
3. Report which local branches/worktrees were removed and which were skipped with reasons.
