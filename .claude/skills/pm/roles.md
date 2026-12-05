# pm/roles.md — /pm §3.4 の本文 (節番号は SKILL.md と同じ)

### 3.4 relay・記録・who-asks / who-edits

- lane への relay は user が見た option の本文で (規則は `~/.claude/CLAUDE.md`「判断と確認」)。
- **聞くのは常に PM、書くのは許された者**: user の承認が要るものは、どの lane のものでも PM が PM session
  で聞く。lane に user へ直接聞かせない。harness が「peer 経由の承認での編集」を禁じるもの (repo
  `CLAUDE.md` 等) は、直接承認を持つ PM が自分で 1 commit として当てる (PM 445/446)。その commit は専用 worktree
  (`git worktree add -b <branch> <dir> origin/main`) で作る — 共有の checkout (PM の checkout を含む) で
  commit しない。lane は最終文言と前後の diff を PM に送り、PM の commit の上に自分の PR を積む。
- global 変更 (`~/.claude/**`): 適用前に「global で全プロジェクトに効く」と明示 → `$PMD/backup/` に
  backup → diff を user に見せる → 適用 → dotfiles session に報告。skill を変えた後の検証は新しい agent で。
  `~/.claude/**` を書く主体 (PM・pmo・coder など、どの agent でも) は、別の path に書き → diff を見せ → 置き換える (その場で書き換えない、PM 527 / 973)。
  global の hook を変える brief は、参照元の検索に hook を使う repo 側も入れる (`git grep -n '<hook 名>'` を各 repo で、hook を読む parity test を拾うため、PM 530)。
