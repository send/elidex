# pm 参照 — PM が Codex session を起こす場面

`SKILL.md` (`/pm`) の §2 (PM pass) のうち、PM が Codex session を起こす 3 項目の本文。`/pm` §2 の gate 依頼の項等の参照はここを指す。いつ読むかは `SKILL.md` §2 の「PM が Codex session を起こす場面」の項にある。

## 2. PM pass (Codex session を起こす項目)

- Codex driver の gate 依頼 (`/drive` の `codex.md` §1、PM 994): PM が新しい Codex session (Orca の worker-start、spec は PM が書く) を起こし、依頼の head を `git worktree add --detach` した session 自身の worktree で `/pre-push` Stage 3–5 (plan memo なら `/elidex-plan-review`) を回させ、結果と `/simplify` の patch を lane dir の `gate-<sha>.md` に書かせる (PM 873 (7) / 912)。`/simplify` が patch を出した時と、Stage 4 で fix が出た時は、session はそこで止まる。driver が当てた後の新しい head の依頼では残りの段 (patch の後は Stage 4–5、Stage 4 の fix の後は Stage 5) だけを回す (`/pre-push` の段の順序と「Fix → re-verify」、PM 924 / 935)。gate file を書いた後、session は自分が作った detached worktree を、path が自分のものだと確かめてから `git worktree remove <その path>` で消す (他は触らない、PM 934)。`/simplify` の patch で worktree が dirty な時は、`git -C <その path> diff` が gate file に保存されていることを確かめてから `--force` を付ける。
- Claude の budget で plan-review の gate が翌日に延びる時 (PM 948): PM は別の Codex session (読み取り専用の指示、新しい terminal) を起こし、`/elidex-plan-review` と同じ 5 軸で memo を下見させる。下見は advisory で gate に数えない。lane はその指摘を待ち時間のうちに直し、拘束力のある review は直した後の head に、独立 Codex session (PM 994) で回す。gate の規則は変えない。
  下見や gate の指摘の扱いのうち、範囲を広げるもの (PM 959 (4)) は全 lane に効き、`/drive` §5 が正 (PM 948 の下見は Codex driver の lane だけ)。
- architect の second opinion (`/architect` §8、PM 1355): architect が question を書いたら、PM が新しい Codex session を **PM 1355 が指定する model (Astra)** で起こす。起こし方 (Orca の worker-start、spec は PM が書く) は上の gate 依頼の項と同じだが、gate でも下見でもない。session に書かせる answer file の置き場と中身は `/architect` §8 が正。PM は answer を architect に返す。
