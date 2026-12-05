# pm 参照 — relay・承認と書き手

`SKILL.md` (`/pm`) の §3.4・§3.5 の本文。節番号は `SKILL.md` と同じで、`/pm` §3.4 等の参照はここを指す。いつ読むかは `SKILL.md` の同じ見出しの下にある。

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

### 3.5 委譲 — 誰が書くか

| 書くもの | 書き手 | PM がすること |
|---|---|---|
| 台帳 (slot / landings)、`$PF` の決定行と pass 表、archive への移送、`$PFI` の行、MEMORY Active state、landing リストの適用 | **pmo** | 決定の本文・番号・出典 (`<path>:<lines> @ <sha>` か lane の file:line) を渡し、報告の表を読む |
| homing / browser sweep / overdue scan | **pmo** | 件数と control を読み、判断の要る hit を裁く |
| plan / code / doc / citation / review 後の fix 適用 / 道具の作成 | global 表の型 (coder / designer …) | brief と verdict |
| repo `CLAUDE.md` の user 承認済み hunk | **PM** (例外 1) | §3.4 |
| merge 可否の確認 (§4) | **PM** (例外 2) | 自分で走らせる |
| global `~/.claude/**` の変更 | PM か coder (user OK の後) | §3.4 |
| 未記録の決定の queue (`$PMD/handoff/pmo-queue.md`) | **PM** (例外 3、PM 1434) | §7。記録の pmo が走っていない時だけ、追記と、止まった先頭の項目の書き直し。項目を消すのは記録の pmo |

- pmo が「PM 判断待ち」で返した項目は PM が決めて pmo に戻す (queue の項目なら止まった先頭の項目を書き直す、§7)。pmo の判断を待たずに PM が自分で書き直さない。
- 「数行だから自分で速い」は委譲の合図。PM が `$PF` や台帳に Bash で書いていたら止めて pmo に渡す
  (PM 452 — pmo ができた後も PM が書き続けた)。
