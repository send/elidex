# pm 参照 — budget

`SKILL.md` (`/pm`) の §6 の本文。節番号は `SKILL.md` と同じで、`/pm` §6 等の参照はここを指す。いつ読むかは `SKILL.md` の同じ見出しの下にある。

## 6. Budget

- hook の yellow / red は **ペースの信号**。運用上の上限は **PM がその日の朝に決めて `$PF` に書いた自己 cap**
  (PM 178)。cap は日ごと (`budget_today`)、週の reset とは別 (11-03 の訂正)。reset の時刻は
  `usage-pace.py status` の `next_reset` (JST の ISO) をそのまま使う (`resets_at` の epoch を自分で変換しない)。
- 自己 cap に近づいたら: 新しい単位を始めない。**走行中の agent は止めない** (PM 321)。lane は単位の境界で
  済 / 残を報告して止まる。
- yellow の日: 新しい fan-out をしない。lane の agent は 1 体ずつ。skill 既定の fan-out (plan-review / review の 5 軸) も
  1 軸ずつ回す (PM 504 — 走行中の agent は止めない (PM 321) ので、軸の境目を止まれる点にする)。
  `model` を既定より下げない (hook `agent-model-floor.py` が deny)。
- Codex driver の lane の独立 Codex session の gate (PM 994) は Codex 側の消費で、Claude の cap に数えない。relay の Claude 側の token は数える (PM 912)。
- Claude の budget で止まるのは Claude 側の単位 (Claude lane の driver、helper の gate、plan-review、PM、pmo) だけ。本節の止まる規則 (lane は止まる・新しい作業は翌日を含む) は Claude 側の単位にだけ効き、Codex lane だけが gate の要らない作業を続ける (PM 945)。
- cap 到達: 新しい作業は翌日。削る lane の選択は範囲の取捨なので user。`enforce` mode は user の OK でのみ。
- 5 本目の session は勧めない。空いた lane に parked lane を渡す。
