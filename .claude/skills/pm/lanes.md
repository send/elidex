# pm 参照 — lane の起動・再開と handoff

`SKILL.md` (`/pm`) の §9・§10.1 の本文。節番号は `SKILL.md` と同じで、`/pm` §9 等の参照はここを指す。いつ読むかは `SKILL.md` の同じ見出しの下にある。

## 9. Kickoff brief (lane を起こす・再開させる時)

brief は「`/drive <lane>` を起動」と **lane 固有の事実だけ** を持つ。手順 (`CLAUDE.md` の通読、確認の経路、push gate、
merge の分担、PR body の ratchet の行、landing report、handoff、止まり方) は `/drive`、測定の作法は `~/.claude/CLAUDE.md` が
正で、brief に書き写さない。brief に入れるもの:

- lane 名 (MEMORY Active state の lane 行と同じ語) と、持つもの / 持たないもの (PR・branch・memo・worktree)
- 最初の成果物 (edge-dense なら plan と plan-review が先 — 規則は repo `CLAUDE.md`)
- 先に読むもの (claim として渡す)
- 今日の自己 cap と disk の下限 (§6、§2 行 3)、その lane に効いている PM / user の決定の番号
- その lane だけの連絡先 (関係する lane の session 名)。PM の名は MEMORY Active state 冒頭にあるので書かない

brief と `/drive` が食い違ったら `/drive` が正 — 食い違いは brief の誤りとして直す。

Codex driver の lane では、brief に「repo `CLAUDE.md` (origin/main の版、`/drive` §1 の 4) → `/drive` → `/drive` の `codex.md` の順に読む」と書く。起動は sandbox の flag を渡せる形で、`orca terminal create --worktree path:<lane root> --command "<codex のフルパス> -s workspace-write --add-dir <lane dir> -C <lane root>"` の後に `orca orchestration worker-start --terminal <handle> --keep-open --spec …` (`worker-start --agent codex` は flag を渡せないので使わない、PM 935)。lane SSoT の置き場は `codex.md` で、`$MEM` の lane の file の冒頭に、それを指す pointer の 1 行を pmo に書かせる (PM 912)。

起動は `orca worktree create --agent claude` / `orca agent launch` (`orca-cli` skill)、Desktop の lane は user が貼る。

architect の kickoff (`/architect` §1): brief は「`/architect` を起動」と、起動時に要る事実だけを持つ。事実の項目は `/architect` §1 が正 (ここに書き写さない)。Fable で起動する。

## 10. Handoff

### 10.1 lane handoff

lane が自分の lane SSoT 冒頭に書く (項目は `/drive` §9)。PM は書かず、git と突き合わせる:
`git -C <worktree> log -1 --format=%h`、`git status --short`、`git log --oneline origin/main..HEAD`、
`git ls-remote origin <branch>`。一致したら user に「clear / restart してよい lane」を伝える。
`/clear` `/restart` は user の操作。PM が `orca terminal send` で `/clear` を打つのは、その都度 user の OK を得て、
`orca terminal read` で idle かつ許可画面が無いのを見てからだけ (Desktop lane には届かない)。
