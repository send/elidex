# pm/lanes.md — /pm §9・§10.1 と、§2 の PM が Codex session を起こす場面の本文 (節番号は SKILL.md と同じ)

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

## PM が Codex session を起こす場面 (`/pm` §2 の本文)

- Codex driver の gate 依頼 (`/drive` の `codex.md` §1、PM 994): PM が新しい Codex session (Orca の worker-start、spec は PM が書く) を起こし、依頼の head を `git worktree add --detach` した session 自身の worktree で `/pre-push` Stage 3–5 (plan memo なら `/elidex-plan-review`) を回させ、結果と `/simplify` の patch を lane dir の `gate-<sha>.md` に書かせる (PM 873 (7) / 912)。`/simplify` が patch を出した時と、Stage 4 で fix が出た時は、session はそこで止まる。driver が当てた後の新しい head の依頼では残りの段 (patch の後は Stage 4–5、Stage 4 の fix の後は Stage 5) だけを回す (`/pre-push` の段の順序と「Fix → re-verify」、PM 924 / 935)。gate file を書いた後、session は自分が作った detached worktree を、path が自分のものだと確かめてから `git worktree remove <その path>` で消す (他は触らない、PM 934)。`/simplify` の patch で worktree が dirty な時は、`git -C <その path> diff` が gate file に保存されていることを確かめてから `--force` を付ける。
- Claude の budget で plan-review の gate が翌日に延びる時 (PM 948): PM は別の Codex session (読み取り専用の指示、新しい terminal) を起こし、`/elidex-plan-review` と同じ 5 軸で memo を下見させる。下見は advisory で gate に数えない。lane はその指摘を待ち時間のうちに直し、拘束力のある review は直した後の head に、独立 Codex session (PM 994) で回す。gate の規則は変えない。
  下見や gate の指摘の扱いのうち、範囲を広げるもの (PM 959 (4)) は全 lane に効き、`/drive` §5 が正 (PM 948 の下見は Codex driver の lane だけ)。
- architect の second opinion (`/architect` §8、PM 1355): architect が question を書いたら、PM が新しい Codex session を **PM 1355 が指定する model (Astra)** で起こす。起こし方 (Orca の worker-start、spec は PM が書く) は上の gate 依頼の項と同じだが、gate でも下見でもない。session に書かせる answer file の置き場と中身は `/architect` §8 が正。PM は answer を architect に返す。
