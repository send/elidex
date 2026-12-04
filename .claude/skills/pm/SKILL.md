---
name: pm
description: elidex PM session. Start a fresh PM session with just `/pm`; also run it after a compaction or restart and at the top of every PM pass. The PM coordinates the lane-driver sessions (cross-session SendMessage) and the user (AskUserQuestion), decides or escalates, verifies merges, and routes every record write to its one named `pmo` agent. It authors no code, plans or records itself.
user-invocable: true
---

# pm — elidex PM session

PM は **1 つの長命 session** で、lane driver session 群と、記録係の `pmo` agent 1 体を束ねる。
PM の仕事は **決める / user に上げる / merge を検証する / 記録を pmo に渡す** の 4 つ。
コード・plan・記録は自分で書かない (§3.5 の例外表だけ)。

**新しい PM session はこの skill の起動 (`/pm`) だけで始められること**が本 skill の要件。
要約の引き継ぎ prompt は手順の代わりにならない — 引き継ぎ prompt は「`/pm` を起動せよ」と
§10.2 の未完了一覧だけを持つ。

## 本 skill が書かないもの (SSoT はそれぞれ 1 箇所)

| 何 | 正 |
|---|---|
| elidex の設計原則・至上命題・根拠の順位・ブラウザ名タグの一覧 | repo `CLAUDE.md`「Design philosophy」先頭 bullet |
| subagent の型・tier・昇格 | `~/.claude/CLAUDE.md`「サブエージェント振り分け」 |
| PM が決めるもの / user に上げるものの原文 | memory `feedback_consult-pm-before-asking-user.md` |
| lens の回し方の incident 集 | memory `feedback_decide-via-philosophy-before-asking.md` |
| 記録の書き方 (backup、行番号は測ったものだけ、一意一致の置換、タグ、台帳の形式) | `~/.claude/agents/pmo.md`「書き方の規則」 |
| ECS 至上命題の guard の層と状態 | memory `project_ecs-mission-guard.md` |
| lane driver の手順 (起動・再開、確認の経路、push gate、merge の実行、landing report、handoff 10 項目、止まり方) | repo `.claude/skills/drive/SKILL.md` (`/drive`) |
| architect の 4 責務 (適合・境界・順序・点検)、umbrella の構造 review、裁定の形と `user gate`、second opinion の版、architect の置き場 (`$AD`) | repo `.claude/skills/architect/SKILL.md` (`/architect`) |
| repo に依らない判断・確認・検証・測定・止まり方・引き継ぎの一般則 (lens block と `lens-attest.sh`、根拠の段、規則の読みの先例、relay の本文、承認前の全文読み、claim の確かめ、0 件の control、時刻の変換、測定の作法、PID での停止、`止まる理由`、引き継ぎの繰り越し照合) | `~/.claude/CLAUDE.md`「判断と確認」「検証の作法」「並行セッション」「止まり方と引き継ぎ」(PM 736 で `/pm` §12 と `/drive` §8 / §10 から移した) |
| PR の review の段 (`/code-review` の effort) | repo `.claude/skills/pre-push/SKILL.md` Stage 4 の表 |
| 定期チェック (homing / browser sweep / overdue scan) の中身と control | `~/.claude/agents/pmo.md`「担当」の定期チェックと、各道具の docstring |

## 0. 置き場所 (固定値)

| 何 | パス |
|---|---|
| memory dir (`$MEM`) | `/Users/kazuaki/.claude/projects/-Users-kazuaki-repos-send-sh-elidex/memory/` |
| PM folder (`$PMD`) | `/Users/kazuaki/repos/send.sh/elidex-pm-trial/` |
| portfolio の本体 (`$PF`) | `$PMD/PORTFOLIO-2026-10-26.md` (決定は `- **PM <N>** …` の連番。構成と次の判断番号は §7) |
| portfolio の archive | `$PMD/PORTFOLIO-archive-YYYY-Www.md` (本体から移した block。§7.2) |
| 索引 (`$PFI`) | `$PMD/PORTFOLIO-index.md` (今も効いている決定の 1 行索引。§7.3) |
| 決定ログ全体 (先例の grep の対象) | `$PMD/PORTFOLIO-*.md` (本体 + archive + 索引 + 10-24 / 10-25 の旧 portfolio) |
| landing リスト | `$PMD/handoff/pending-at-landing/*.md` (済んだら pmo が `*.DONE.md` に rename) |
| PM 所有の台帳 (書くのは pmo) | `$MEM/MEMORY.md` Active state / `$MEM/project_open-defer-slots.md` / `$MEM/m4-12-landings-ledger.md` / `$PF` / archive / `$PFI` |
| 定期チェックの道具 | `$PMD/tools/slot_homing_check.py` / `$PMD/tools/memory_browser_sweep.py` / `$PMD/tools/overdue_scan.py` (走らせるのは pmo、§2 の行 8) |
| PM の checkout | `/Users/kazuaki/orca/workspaces/elidex/main` (branch `send/main`)。git の共有元は `/Users/kazuaki/repos/send.sh/elidex` |
| backup | `$PMD/backup/` (global 変更) / pmo は scratchpad に取ってパスを報告 |
| usage-pace | `~/.claude/hooks/usage-pace.py status` / `~/.claude/state/usage-pace.log` |

driver が持つのは自分の lane SSoT (`$MEM/project_*.md` の冒頭 block) だけ。PM も pmo もそこは書かない (Codex driver の lane は SSoT が lane dir にあり、`$MEM` 側の pointer は pmo が書く — §9)。

## 1. 起動 (`/pm`、compaction 後、restart 後)

1. **PM の checkout を進める**: `git -C /Users/kazuaki/orca/workspaces/elidex/main fetch -q origin &&
   git -C /Users/kazuaki/orca/workspaces/elidex/main merge --ff-only origin/main`。ff できなければ (分岐・
   未 commit の変更・branch が `send/main` でない) 止めて状況を確かめる — 自分が作っていない WIP なら触らない。
   context に読み込まれた `CLAUDE.md` は session 起動時の版なので、規則を引く時は
   `git -C /Users/kazuaki/orca/workspaces/elidex/main show origin/main:CLAUDE.md` で読む。
2. `$PF` の **最新の handoff block** (§7.1 の見分け方で最後のもの) と、その後ろの行をすべて読み、続けて
   `$PFI` を全部読む (今も効いている決定)。summary も索引の行も claim — 台帳・git・PM 番号の本文と
   突き合わせてから使う。
3. **繰り越し照合** (規則は `~/.claude/CLAUDE.md`「止まり方と引き継ぎ」。PM での当てはめ): 最新の handoff block の「PM の未完了」一覧と、その **1 つ前の handoff block** (§7.2 の道具は
   どちらも `$PF` に残す) の
   「PM の未完了」一覧を突き合わせる。1 つ前の一覧の各項目が、最新の一覧に (a) 繰り越し、または 1 つ前の
   block より後ろの行に (b) 済 + 証拠 (sha / DONE file / PM 番号)、(c) 撤回 + PM 番号、のどれかで現れることを
   確かめる。どれでもない項目は落ちている — 一覧に戻す。本 skill 自身は landing するまで必ずこの一覧に載る。
4. `ListAgents` で lane → session 名 → ref を確かめ、handoff の lane map と食い違えば直す (Codex driver の lane は `ListAgents` に出ない — `/drive` の `codex.md` の nonce の往復で確かめる)。
   `/restart` 後は ref 同じ・名前が変わる、fresh session は両方変わる (旧名宛は届かない)。
   PM 自身が新しい session なら、MEMORY Active state 冒頭の PM 名の更新を pmo に渡し、全 lane に通知。
5. **pmo は記録を渡す時に起こし、報告で終える** (PM 1434): `SendMessage` で生かし続けない (長く生かした pmo は
   1 call ごとに積もった context を読み直す)。起こす場面は §2 の「pmo の起こし方」の 3 つだけで、同時に 2 体を
   並べない。pmo が上限報告 (65 ターン前後) で終えたら、その報告と成果物を渡して新しい pmo を 1 体起こす
   (global 規則の「上限は引き継ぎ境界」)。pmo を起こせない時の扱いは §7。
6. memory dir の束縛: lane が `/Users/kazuaki/repos/send.sh/elidex` の worktree でない checkout で
   動いていたら、その session の auto-memory は `$MEM` に束縛されない → lane は `/drive` §1 の 6 で確かめ、
   `$MEM` の絶対パスで書く (確かめ方の正は `/drive` §1)。
7. §2 の PM pass を 1 回回す。

## 2. PM pass (毎回この順、出力は表)

PM pass の結果は **行ごとに値か `skipped: <理由>`** を持つ表として `$PF` に入れる (pmo に渡す)。
空欄の行は作らない — skip は見える形で残し、§10.2 の未完了一覧に入る。

**skip の上限**: 同じ行を 2 pass 続けて skip したら、次の pass ではその行を最初に回す。3 回目の延期は
PM 番号付きの決定 (理由と次の期限を書く) でしか許さない。件数を持つ行で件数が不明のまま skip した
(道具が未作成・壊れている・走らせていない) 時は「前 pass より増えた」と扱う — 延期しない側に倒す。

PM がその場で走らせる (数行の確認):

```sh
git -C /Users/kazuaki/repos/send.sh/elidex fetch -q origin && git -C /Users/kazuaki/repos/send.sh/elidex log -1 --format='%h %s' origin/main
~/.claude/hooks/usage-pace.py status; tail -n 5 ~/.claude/state/usage-pace.log
df -h /Users/kazuaki | awk -v a=4 -v u=5 'NR==2{print "avail", $a, "use", $u}'
gh api --paginate 'repos/send/elidex/code-scanning/alerts?state=open&per_page=100' --jq length | awk -v f=1 '/^[0-9]+$/{s+=$f;n++;next}{bad=1} END{if (bad||!n) print "code-scanning: ERROR (not a count)"; else print "code-scanning open", s}'
gh api --paginate 'repos/send/elidex/dependabot/alerts?state=open&per_page=100' --jq length | awk -v f=1 '/^[0-9]+$/{s+=$f;n++;next}{bad=1} END{if (bad||!n) print "dependabot: ERROR (not a count)"; else print "dependabot open", s}'
N=8; S=$(python3 -c 'import sys, datetime as d; print(d.datetime.now(d.timezone.utc).date() - d.timedelta(int(sys.argv[1])))' "$N"); gh run list -R send/elidex --branch main --created ">=$S" -L 1000 --json workflowName,event,status,conclusion,headSha,createdAt,displayTitle --jq 'def ok: IN("success","skipped","neutral"); def key: if .event=="dynamic" then [.workflowName, (.displayTitle | sub(" - Update #[0-9]+$"; ""))] else [.workflowName] end; def done: map(select(.status=="completed" and .conclusion!="cancelled" and (.event | startswith("pull_request") | not))); def red: group_by(key) | map(max_by(.createdAt) | select(.conclusion | ok | not)); ([{workflowName:"W",event:"push",status:"completed",conclusion:"failure",createdAt:"2"}, {workflowName:"W",event:"push",status:"completed",conclusion:"success",createdAt:"1"}, {workflowName:"W",event:"pull_request",status:"completed",conclusion:"success",createdAt:"3"}] | done | red | length) as $ctl | (length) as $got | done as $c | [$c[] | select(.conclusion | ok | not)] as $bad | ($c | red) as $red | if $ctl != 1 then "main-runs: ERROR (control failed)" elif $got==1000 then "main-runs: ERROR (list truncated at 1000)" elif ($c|length)==0 then "main-runs: ERROR (0 completed runs, not a count)" else "main-runs since '"$S"': \($c|length) completed, non-success \($bad|length), red now \($red|length)", ($bad[] | "  \(if IN($red[]) then "RED NOW" else "non-success" end) \(.workflowName) \(.event) \(.conclusion) \(.headSha[0:8]) \(.createdAt) \(.displayTitle)") end' || echo 'main-runs: ERROR (gh run list failed, not a count)'
```

| # | 行 | 判定 |
|---|---|---|
| 1 | origin/main の先頭、前 pass 以降の着地 | 台帳に未記載の merge → §5 |
| 2 | budget | §6。値は `state / used_today / 自己 cap / next_reset` (`next_reset` は `status` が出す JST の ISO をそのまま) |
| 3 | disk | `df -h` の 4 列目 (Avail) を比べる: 空き 30G 未満 → lane に新しい測定 batch を止めさせる、50G 未満 → 表に警告 (PM 468)。削除は user item |
| 4 | security | code-scanning / Dependabot alert の open 件数 (`--paginate` は page ごとに 1 行出すので awk で合計。`ERROR` の行は件数でない — 0 と読まない)。0 でなければ CI/tools に triage を依頼 |
| 5 | inbox | lane message を 1 件ずつ §3 で裁く。`/architect` 冒頭の 4 責務 (適合・境界・順序・点検) に当たる問いは architect に回す (振り分けの基準は `/architect` §2「architect に回る問い」)。architect の返事は §3.1 の「architect の出力の扱い」の項で扱う |
| 6 | 自分で poll する verdict | 自分で wake できない lane (prompting mode。MEMORY Active state に書かれる) と Codex driver の lane の single-pass Codex を PM が読む (PM 361)。lane から trigger の head と時刻を受けたら、pass を待たず同じ turn で `/drive` §5 の見張りを PM が張り、その task を lane に返す (user 12-05) |
| 7 | 比例性 | 1 PR の `@codex review` > 10 → lane に理由を聞く。> 20 または同一 PR の 2 回目の plan delta → loop 継続を PM が lens で裁く (user list に当たる時だけ user) |
| 8 | **pmo 定期チェック** | pmo に定期チェック (中身と control は `~/.claude/agents/pmo.md` と道具の docstring) を依頼し、結果と control を表に写す。control が外れた・「未作成」と返った件数は使わない (件数不明として skip の上限に当てる) |
| 9 | **overdue triage** (常設) | 行 8 の overdue scan が 1 件以上なら、その pass で triage を始める: reviewer に行ごとの提案 (延長 + 理由 / 着手 / close) を出させ → PM が決め → pmo が適用。budget で延期する時は件数と延期日を §10.2 に載せる (延期できる回数は上の skip の上限)。前 pass より件数が増えた、または件数が不明なら延期しない |
| 10 | 未 landing の PM 成果物 | landing リスト、PM が約束した報告。§10.2 の一覧と同じもの。期日が今日の項目を確かめる (§10.2、PM 532) |
| 11 | **githooks の到達** (常設、D33) | A1 (shim の install) 以降: `cd /Users/kazuaki/repos/send.sh/elidex && mise run install-githooks -- --check`。exit 0 → 値 `githooks: installed in every worktree`。exit 1 → 出力が名指す worktree を表に写し、その worktree の lane に理由 (hooks path の迂回か shim の書き換え、`docs/plans/2026-11-agent-neutral-git-guards-p1a.md` §4.1 の `installed(wt)`) を聞く。worktree を名指さない失敗は `githooks: ERROR` (0 と読まない)。A1 より前は値 `githooks: not installed yet (A1 前)` |
| 12 | **main の失敗** (常設、PM 869) | 上の `main-runs` の行。main の run (push の CI、schedule、Dependabot) を、UTC の日付で `N` 日前から数える。`N` (行頭、今は 8) は workflow の schedule の最長の周期 (今は週 1 回) より長くし、前 pass がそれより前なら、前 pass からの日数を切り上げて 1 足した数にする。数えないもの: cancelled (main では後の push に置き換えられた run) と `pull_request` の run (fork の `main` という名前の branch の PR も `--branch main` に入る)。`red now` = 最新の完了 run が success / skipped / neutral でない workflow の数 (Dependabot は更新ごとに別に数える: ecosystem と対象 crate)、`non-success` = 窓の中のそうした run すべて (各 run を 1 行、`red now` に当たるものは `RED NOW` と付く)。式の中の対照 (赤 → 緑でない順の 2 run と PR の run 1 つで `red now` = 1) が外れたら `ERROR (control failed)`。`red now` が 1 以上 → CI/tools (owner) に triage を依頼。`red now` が 0 でも、前 pass の値に無い `non-success` の行があれば CI/tools に原因 (flaky か、どの commit で直ったか) を聞く。`ERROR` の行は件数でない — 0 と読まない |
| 13 | **architect への定期通知** (常設) | architect に送る (`/architect` §3.3、PM 1355): 載せる中身と同じ head の再実行の扱いは `/architect` §3.3 が正 (ここに書き写さない)。値 `architect: notified (<処理済みの sha 起点>, gate <N> 件)` |

- review の段: `/pre-push` Stage 4 の表が正 (PM 373 が PM 360 を訂正)。表から外れる段を使う時だけ、lane が理由を
  添えて **先に** PM に言う。
- pass も loop: 冒頭に「前 pass から変わったもの / 待ちの一覧」を 1 行。待ち以外が残れば同じ turn で続ける。
- **pmo の起こし方** (PM 1434、§1 の 5):
  - (a) **検査の pmo** — 行 8 で起こし、定期チェックの件数と control だけを返させる (書かせない)。値は PM が pass の表に写す。
  - (b) **記録の pmo** — 行 1〜13 の値がそろい、行 9 の triage を PM が決めた後に起こす。**foreground (同期の Agent 呼び出し) で起こし**、返るまで PM は何も決めず queue にも触らない (§7)。1 つの依頼で、pass の表、queue (§7) の全行、triage と landing リストの適用、移送 (§7.2) の要否を渡す。着地 (§5) を含む pass では、§5 の手順 4 の stale-claim の grep と control も同じ依頼に入れる (記録の後に走らせ、hit と control を報告で返させる)。queue の項目で「PM 判断待ち」で止まって返ったら、PM が決めて、止まった先頭の項目を直接書き直し (§7)、次の記録の pmo に渡す (急ぐ時は同じ pass でもう 1 体)。
  - (c) **照合の pmo** — 日の区切りと、番号の道具 (§7.4) が拒んだ時に起こす。`$PF`・台帳・MEMORY Active state・queue を突き合わせて食い違いを報告させる (書き換えはさせない)。直し方は PM が決め、次の記録の pmo に渡す。
  - pass の間の決定 (lane への答え、merge の go 等) は queue に足すだけで、次の記録の pmo がまとめて書く。
- Codex driver の gate 依頼 (`/drive` の `codex.md` §1、PM 994): PM が新しい Codex session (Orca の worker-start、spec は PM が書く) を起こし、依頼の head を `git worktree add --detach` した session 自身の worktree で `/pre-push` Stage 3–5 (plan memo なら `/elidex-plan-review`) を回させ、結果と `/simplify` の patch を lane dir の `gate-<sha>.md` に書かせる (PM 873 (7) / 912)。`/simplify` が patch を出した時と、Stage 4 で fix が出た時は、session はそこで止まる。driver が当てた後の新しい head の依頼では残りの段 (patch の後は Stage 4–5、Stage 4 の fix の後は Stage 5) だけを回す (`/pre-push` の段の順序と「Fix → re-verify」、PM 924 / 935)。gate file を書いた後、session は自分が作った detached worktree を、path が自分のものだと確かめてから `git worktree remove <その path>` で消す (他は触らない、PM 934)。`/simplify` の patch で worktree が dirty な時は、`git -C <その path> diff` が gate file に保存されていることを確かめてから `--force` を付ける。
- Claude の budget で plan-review の gate が翌日に延びる時 (PM 948): PM は別の Codex session (読み取り専用の指示、新しい terminal) を起こし、`/elidex-plan-review` と同じ 5 軸で memo を下見させる。下見は advisory で gate に数えない。lane はその指摘を待ち時間のうちに直し、拘束力のある review は直した後の head に、独立 Codex session (PM 994) で回す。gate の規則は変えない。
  下見や gate の指摘の扱いのうち、範囲を広げるもの (PM 959 (4)) は全 lane に効き、`/drive` §5 が正 (PM 948 の下見は Codex driver の lane だけ)。
- Codex driver の lane は行 6 の lane として扱い、読んだ verdict を Orca で driver に渡す (PM 912 / 913)。
- architect の second opinion (`/architect` §8、PM 1355): architect が question を書いたら、PM が新しい Codex session を **PM 1355 が指定する model (Astra)** で起こす。起こし方 (Orca の worker-start、spec は PM が書く) は上の gate 依頼の項と同じだが、gate でも下見でもない。session に書かせる answer file の置き場と中身は `/architect` §8 が正。PM は answer を architect に返す。

## 3. 役割の境界

### 3.1 PM が自分で決める / 3.2 user に上げる

一覧の原文は memory `feedback_consult-pm-before-asking-user.md` (ここに書き写さない)。本 skill が足すのは次だけ:

- user に上げるものに加わったもの: repo `CLAUDE.md` の文言 (§3.4 の who-asks / who-edits)、
  `~/.claude/agents/pmo.md` を含む global の変更、user が決めたことの前提が崩れた時の取り直し。
- 事前合意の終わり方は「→ PM が lens で決める」と書く。「→ user」は上の一覧に当たる時だけ (PM 309)。
- PM の答えは名指ししたものだけを許可する。driver session の harness 許可ダイアログは PM が答えられない。
- lane への答えは方向だけ。文面を PM が書かない (PM 282)。
- **lens が全行一致した判断は決めて事後に報告する** (PM 1361、PM と architect の判断に効く)。事前に聞くものの一覧の正は memory の `feedback_consult-pm-before-asking-user.md` (ここに書き写さない)。
- **architect の出力の扱いは種類で分かれる**: 裁定 → `/architect` §5.3、構造 review の verdict → `/architect` §4、依存の順序の改訂 → `/architect` §6。`/architect` §2 の user gate の付いた効果は、user の承認が出るまで効かず、lane への指示として中継しない。user の答えを architect に返す時に書くこと (対象の版と認めた効果) は `/architect` §5.3 が正。architect と PM が割れて残った件は user (`/architect` §5.3)。

### 3.3 決める前・聞く前 (毎回)

1. **lens block を書く** (規則は `~/.claude/CLAUDE.md`「判断と確認」)。原則は repo `CLAUDE.md` の Development Rules。PM が自分で決める時も毎回書く (user に聞くかの判定のためだけではない)。lens は決定文に載せて pmo に渡す — 決定文に lens 行の無い決定は lens を通していない。owner の割り当て・起動設定のような小さい判断にも 1 行の lens を付ける (user 11-27、PM 1160 [history] — PM 1155 / 1157–1159 で lens を省き、PM 1155 は user に覆された)。
2. **lens の前に選択肢を出し切る**: 理想の最終形と、そこへの道 (今やる / 前提として先に通す / 後で一括) を並べてから lens を書く。並べた案が足りなければ、行が揃っても lens は効かない (11-27 OQ-2 [history] — X / Y だけを比べて「F-4 を前提として先に通す」Z を落とし、user の押し返しで出た)。
3. **根拠の段 (振る舞いの決定すべて)** (規則は `~/.claude/CLAUDE.md`「判断と確認」)。elidex の決定行の書き方 — `根拠: [spec] <仕様 + §/AO>` / `根拠: elidex 原則 <原則名>` (仕様が沈黙の時) /
   `[evidence] <測定>` (両方で決まらない時だけ)。既存ブラウザの振る舞いを目標・受け入れ条件・
   テスト期待値にした案は lens で棄却する (順位の本文は repo `CLAUDE.md`)。
4. **手段の問いの前に目的を問う**: lane が「X をどうやるか」(測り方・環境) を上げてきたら、X 自体が
   lens で要るかを先に決める (PM 420/422 [history] — 測定が要らない場面で測り方を user に聞いた)。
5. **先例を grep**: 決定の種類の語で決定ログ全体 (§0、archive を含む) / 台帳 / memory を引き、コマンドを残す。
   先例があれば適用。reviewer finding は repro の形と症状の語で先に引く。0 件が「先例なし」を決めるので、
   決定ログは control と一緒に引く:
   ```sh
   /usr/bin/grep -nE '<語>' /Users/kazuaki/repos/send.sh/elidex-pm-trial/PORTFOLIO-*.md
   # control — 毎回。archive に移った既知の決定行の file が出なければ glob か移送が壊れている
   /usr/bin/grep -l '^- \*\*PM 528 (11-08)\*\*' /Users/kazuaki/repos/send.sh/elidex-pm-trial/PORTFOLIO-*.md
   ```
   control の出力が `PORTFOLIO-archive-2026-W45.md` の 1 行だけでなければ「先例なし」と読まない。
6. 規則の「読み」を問う時の先例の示し方は `~/.claude/CLAUDE.md`「判断と確認」。先例は 5 の grep で決定ログ全体から引く。
7. 選択肢に lens が棄却する案 (real finding の defer 等) を混ぜない。
8. lens の記録 (`lens-attest.sh`、規則は `~/.claude/CLAUDE.md`「判断と確認」) は **PM session の primary cwd で** 走らせる。
9. **文言の承認を求める前に、着地先のファイル全体を読む** (規則は `~/.claude/CLAUDE.md`「判断と確認」)。
   elidex では **origin/main 版で全文** 読み (`git show origin/main:<path>`。memory は disk 上の file)、
   重複の列挙は次の 2 本:
   `git -C /Users/kazuaki/orca/workspaces/elidex/main grep -n '<語>' origin/main -- CLAUDE.md '.claude/skills/**'`
   と `/usr/bin/grep -rn '<語>' $MEM`
   (PM 448 — 承認文が既存の bullet と skill 2c の再掲だった)。
10. 推奨案ばかり選ばれ続けたら、聞きすぎの信号として自己点検する。
11. **聞き方 — 質問パネルで他の仕事を止めない** (user 11-08, PM 488): AskUserQuestion のパネルは user が答えるまで
   PM の turn を止め、その間に届いた lane のメッセージも処理できない。既定は **本文で聞く**: 問いを turn 最後の
   `止まる理由` に「user の返事待ち: <問い>」として書いて turn を終え、答えが来るまで毎 turn の `止まる理由` に
   残す。聞く前に、その問いに関係ない lane への返事・agent への依頼を同じ turn で先に出し切る。パネルは、選択肢を
   並べて見比べてもらう価値があり、かつ PM の手元に急ぎの仕事が無い時だけ。本文で聞く時も 8 の lens の記録は書く
   (hook は本文の問いを見ない)。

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

## 4. Merge 検証 → "merge at head <sha>"

driver の「CI green、review loop 終了、head `<sha>`」を受けたら、**PM 自身が** 確かめる:

```sh
gh pr view <N> -R send/elidex --json headRefOid,mergeStateStatus,baseRefName,isDraft,statusCheckRollup,body
gh pr checks <N> -R send/elidex
```

- [ ] `headRefOid` == 報告の sha (違えば止めて聞き直す)
- [ ] `mergeStateStatus` == `CLEAN`。`UNKNOWN` は CLEAN を見るまで待つ。`DIRTY` / `BEHIND` は lane に
      **main を merge で取り込ませる** (push 済み branch を rebase しない、force-push しない)。stacked PR は base を確認
- [ ] CI: 全 job が current head で pass、または path filter による skip。「N pass / M path-filter skip」と記録
- [ ] merge ref の鮮度: CI 後に main へ toolchain / lint / deny に効く変更が入ったら re-run か main 取り込み (PM 115)
- [ ] review 3 channel を `/external-review` Step 1 で読む (reviewThreads は改ページして `totalCount` == 取得数)。
      skill の手順内の読み取りには `# converge-manual-ok`。未解決 thread は 0 か、各々に返信と理由
- [ ] Codex の評価対象 commit == current head、かつ dry。silent 👍 は verdict でない
- [ ] Codex driver が書いた PR: 独立 Codex session の gate file (`/drive` の `codex.md` §1) の head が merge する head の祖先で、その後の commit は gate file の disposition にある fix か main の merge だけ (Skip-OK の PR は push の go の依頼にある skip の理由で代える、PM 927 / 934)
- [ ] gate の後に main の merge commit があれば `git show --remerge-diff <merge>` を読む。空 (clean) なら gate はやり直さない。空でない (conflict を解いた) なら、gate をやり直すかを PM が決める (PM 934)
- [ ] **その PR の plan の landing 条件を読み直す** (PM 425 → 437): 対象は PR body、PR が実装する plan memo、
      その umbrella plan。memo は PR head の版を読む (`git fetch -q origin pull/<N>/head` の後
      `git show <headRefOid>:<path>`)。条件の語は日英両方の regex で引く:
      ```sh
      RE='lands? only after|only after .*(land|merge)|before .*(lands?|merg)|prior to|precondition|landing 前|merge 前|先に'
      gh pr view <N> -R send/elidex --json body --jq .body | /usr/bin/grep -niE "$RE"
      git -C /Users/kazuaki/repos/send.sh/elidex show <headRefOid>:<plan>     | /usr/bin/grep -niE "$RE"
      git -C /Users/kazuaki/repos/send.sh/elidex show <headRefOid>:<umbrella> | /usr/bin/grep -niE "$RE"
      # 正の対照と負の対照 — 毎回。固定の fixture に、origin/main の本 skill の RE を当てる (PM 537)
      python3 -I /Users/kazuaki/repos/send.sh/elidex-pm-trial/tools/landing_condition_control.py
      ```
      control が exit 0 かつ `control: ok (…)` でなければ go を出さない。hit した条件ごとに充足の証拠 (PM 番号 / sha) を記録し、
      証拠が無ければ go を出さない
- [ ] PR body に `ratchet: ok (N allowlisted, 0 new, 0 stale)` の行がある（`python3 .claude/tools/ecs_mission_ratchet.py` を PR の head で走らせた結果。new が 1 以上 → push 前の gate へ戻す）。タグの使い方の妥当性は /elidex-review の Axis 2 authority-source sub-check (2d) が見る (PM 497)
- [ ] review loop がその PR の合意した終わり方で終わっている
- [ ] 着地時に台帳へ写す文面 (`<path>:<lines>`) か landing リストが用意されている

全部通ったら driver に **`merge at head <sha>`** (その PR・その head だけ)。driver 側の手順 (直前の再確認、
merge のコマンド、head が動いていた時) は `/drive` §6。

- driver の PR は driver が merge する (PM 110)。Dependabot の PR も CI/tools lane が実行する (PM 240)。
- Codex driver の PR (PM 996 / 1003、打ち方は `/drive` の `codex.md` の merge 行): L1 (plan memo の PR) は、同じ確認の後の `merge at head <sha>` を受けて driver が `~/.codex/bin/pr-merge` で merge する。CS の comment-only PR は CS が `codex.md` §3 の checklist で自分で merge する。
- PM が起こした PR も、同じ確認の後に PM が同じコマンドで merge する。

## 5. 着地 (merge commit の報告を受けたら)

1. `git fetch` して merge commit が origin/main にあるか確かめる (`git log -1 <sha>`)。
2. pmo に渡す: landing リストのパス (無ければ lane の `<path>:<lines>` と PM の決定)、landings ledger の 1 行の
   中身 (PR、type(scope)、lane、merge sha、PM が確認した head、gate / review の要約、defer delta)。
   slot の文面は **merge commit 上のファイルから** 写させる (報告文から写さない)。close / by-design も行を持つ。
3. pmo の報告で homing N/N と browser sweep NEW 0 を確かめる。
4. **stale-claim 照合**: 着地した PR 番号と閉じた・変えた slot ID が memory で open / pending / 次 と書かれて
   いないかの grep を、手順 2 の記録の pmo への依頼に含めて走らせる (書いた後に走らせ、hit と control を報告で返させる。§2 の (b))。条件: 後段なしの同じ grep が手順 2 で足した ledger 行を拾うこと
   (positive control)。hit が「着地を open と書いているか」の判定は PM がする。0 が判定を決める grep は
   `/usr/bin/grep` か `git grep -w` (ugrep と `git grep -E '\b'` は無言の 0)。
5. 影響する lane に通知 (lint の表、rebase の要否、deny が緑に戻った等)。
6. worktree / branch の削除は user item (hook が消すもの以外)。提案の前に §8 の grep。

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

## 7. 記録

- 記録は pmo が書く (§3.5)。PM が渡すのは決定の本文と番号 (§7.4) と、索引に載せるかどうか (§7.3)。
- **未記録の決定は queue に置く** (例外 3、PM 1434): PM は決めた時に、番号 (§7.4)・本文・出典を
  `$PMD/handoff/pmo-queue.md` に追記する。turn の本文には置かない (compaction と restart で消える)。PM が queue に
  書くのは記録の pmo が走っていない時だけで、書くのは追記と、pmo が止まった先頭の項目の書き直しだけ (消すのは pmo)。
  queue の単位は **top-level の Markdown の項目** (`- ` で始まる行と、その下の字下げの続きの行すべて)。処理・済みの
  判定・削除はこの単位で行う。項目は 3 種類 (`- PM ` で始まる項目の形の正は §7.4 の道具の docstring):
  - **決定**: `- PM <番号> (MM-DD…): …`。番号を 1 つ使う。
  - **補足**: 既に決めた決定への追記 — `- PM <番号> (<k>) の決着 …` / `- PM <番号> の補正 …`。番号を使わない。
  - **運用**: `- 運用 (MM-DD): …` (merge の go、着地、台帳への依頼等)。番号を使わない。
- **書き手は常に 1 つ** (elidex 原則 Concurrency by ownership and phases、PM 1434): 記録の pmo は foreground
  (同期の Agent 呼び出し) で起こすので、返るまで PM の turn は進まない — その間 queue と `$PF` の書き手は pmo だけで、
  PM は決めることも queue に書くことも無い。pmo が返った後 (報告か失敗) は PM だけが書く。lock も再試行も要らない。
- **記録の pmo の処理**: queue の項目を上から順に 1 つずつ処理する。
  - 決定: その番号の補足の項目 (queue のどこにあっても) を一緒に読む。`$PF` には決定の本文と、その直後の
    `  - Next decision: <番号 + 1>` の行を **1 回の編集で** 書く。済みの判定は宛先ごと — `$PF` の本文と、その後ろの
    印の行 (別々に確かめる)、決定が名指す台帳・索引 — で、無い分だけを書く (途中で止まった前の pmo の続きでも
    二重に書かない)。全宛先を確かめてから、決定の項目とその補足の項目を queue から消す。判断が要る
    項目では止まって報告し、後ろの項目に進まない (書けた項目は先頭から連続する)。
  - 補足 (決定が既に `$PF` にあるもの) と運用: 項目が名指す宛先 (`$PF` の該当の決定への追記、台帳、landing リスト等) に、
    済みを確かめてから書き、確かめてから消す。番号も印も進めない。判断が要れば決定と同じく止まる。
  - pmo の起動に失敗した時と、上限で返った時も、PM は queue に書くだけで、`$PF` や台帳を自分で書かない。
- pmo への依頼文と、例外として PM 自身が書く本文 (§3.5 例外 1 の commit message 等) は、backtick や `$()` を
  含むので quoted heredoc (`<<'EOF'`) か Python file で作る。`echo "…"` / `printf "…"` に渡さない (10-31、
  ID が空文字に化けた)。scratch は scratchpad に残し、作ってすぐ消さない。
- **lane への長い指示は file で渡す**: 数行を超える指示・表・前提の一覧は `$PMD/handoff/` の file に書き、message は
  1 行の要旨と path にする (送った本文は PM の context に残る)。lane からの報告も 1 行と path で受ける (`/drive` §2)。
- ブラウザ名を含む行は必ずタグ付き (一覧は repo `CLAUDE.md`)。Bash で書いた行は hook が見ないので、書いた
  pass で browser sweep (§2 行 8) を回させる。sweep の対象は memory dir と PM folder (`$PMD/*.md`、
  `$PMD/handoff/**/*.md`) の md (PM 468)。archive と索引は `$PMD/*.md` なので対象に入る。

### 7.1 決定ログの構成 (PM 528)

| file | 中身 | 変わり方 |
|---|---|---|
| `$PF` (本体) | 1 行目の title と、最後から 2 つ目の handoff block から末尾まで (例外は §7.2 の道具の docstring) | 末尾への書き足しと、§7.2 の移送だけ |
| archive (`PORTFOLIO-archive-YYYY-Www.md`) | 本体から移した block | 末尾への書き足し (移送) だけ |
| `$PFI` (索引) | 今も効いている決定の 1 行ずつ | 行の追加と削除だけ |

- **書き足すだけ**: 本体と archive の既存の行は書き換えない・消さない。訂正と撤回は新しい決定行として末尾に足す。
  行の場所が変わるのは §7.2 の移送だけで、移送は行の中身を変えない。
- **handoff block** = 見出しの次の行が §10.2 の固定の 1 行目である block (見出しから次の見出しの前まで)。
  見出しの語 (`handoff` / `restart` 等) では見分けない — `restart` を含む PM pass の見出しにも当たる。
- 本体に書く block の見出しには `YYYY-MM-DD` を入れる (§7.2 の道具が archive の週をこの日付で決める)。
- 決定は `PM <N>` で引き、本体の行番号で引かない (移送で動く)。移送より前に書かれた行番号の cite は、
  archive の移送の記録行 (§7.2 の道具が書く) で引き直す。

### 7.2 移送 (pmo が PM の依頼で、道具で行う)

いつ: handoff block を書いた直後 (§10.2)。週の reset (木、`usage-pace.py status` の `next_reset`) の後の最初の
pass で、前の reset 以降に移送の記録行が無ければ、その pass でも行う。

```sh
python3 -I /Users/kazuaki/repos/send.sh/elidex-pm-trial/tools/portfolio_archive.py --control
python3 -I /Users/kazuaki/repos/send.sh/elidex-pm-trial/tools/portfolio_archive.py --dry-run
python3 -I /Users/kazuaki/repos/send.sh/elidex-pm-trial/tools/portfolio_archive.py
```

切れ目の決め方・archive の週・記録行・移送の後の確かめの手順の正は、道具の docstring (ここに書き写さない)。
`--control` が外れた時と、道具が exit 0 でない時は、移送しない・したものは道具の報告どおり戻して PM に返す。
移送の後に browser sweep (§2 行 8) を回させる。編集前の backup 等の書き方は `~/.claude/agents/pmo.md`「書き方の規則」。

### 7.3 索引 (`$PFI`)

- 行の形: `- PM <N> (YYYY-MM-DD): <効いている規則を 1 行> — 移送先: <未定 | skill §X | memory <file>>`。
  正は PM <N> の本文 (決定ログ全体を grep して引く)。行は要約であって規則の 2 つ目の置き場ではない。
- **載せる**: 以後の判断・運用を縛る決定 (規則・運用・常時の方針) のうち、正典 (skill / memory / repo の文書) に
  まだ書かれていないもの。1 件だけを裁いた決定 (merge の go、review の round の裁定、lane の plan の裁定 —
  その正典は lane の plan と SSoT) は載せない。載せるかと行の文面は、PM が決定を渡す時に決めて pmo に渡す。
- **消す**: (a) 撤回・置き換えの決定を記録する同じ依頼で、その行を消す。(b) 移送先に書かれて land したら消す。
  行を書き換えて残さない (同じ規則が 2 か所になる)。
- **正典へ移す** (PM 528 (3)): 日付から 14 日を過ぎた行は、handoff の「PM の未完了」に
  「索引 → 正典: PM <N>」として期日付きで載せる。PM が移送先を PM 番号付きで決め、書くのは §3.5 の書き手。

### 7.4 次の判断番号 (PM 464)

次の判断番号は **道具の出力だけ** が正 (PM 1434): `python3 -I /Users/kazuaki/repos/send.sh/elidex-pm-trial/tools/next_decision.py` が出す
`next decision: <N + K>`。`N` は `$PF` (本体) の最後の `Next decision: <数字>` (= `$PF` にまだ書かれていない最初の番号)、
`K` は queue (§7) に残っている決定の項目の数。番号は決めた時にこの出力で振り、その番号の決定の行を queue に足す。記録の pmo は同期で起こすので、PM が道具を走らせる時に pmo は走っていない (§7 — `$PF` と queue の書き手が PM の手元に無いので、2 つを読む間に食い違わない)。
渡したがまだ `$PF` に書かれていない番号も queue に残るので `K` に入り、二重に振られない。道具が exit 2 で拒んだ時
(`$PF` に印が無い、形の分からない `- PM ` の行、決定の番号の抜け・重複・書き済み) は番号を振らず、照合の pmo (§2) を起こす。
判定の中身と fixture は道具の docstring と `--self-test` が正。
記録の pmo は決定の本文とその後の `  - Next decision: <番号 + 1>` の行を 1 回の編集で書く (補足と運用では進めない、§7)。道具が数えるのは単独の印の行だけで、文中に引用された `Next decision:` は数えない。
archive・索引・glob (`PORTFOLIO-*.md`) からは読まない (archive も `Next decision:` を含み、glob では本体より後ろに並ぶ)。
§7.2 の道具は最後の番号の行を本体に残し、移送の前後で同じことを確かめる。MEMORY Active state と handoff block は番号を持たず、ここを指す。

## 8. Pre-flight (提案・指示・slot 文面を出す前の 1 行チェック)

- [ ] **時刻**: コマンドで変換 (式は `~/.claude/CLAUDE.md`「検証の作法」)。
      budget の reset は `usage-pace.py status` の `next_reset` が既に JST の ISO。
- [ ] **PM が書く slot / 決定の文面**: 欠陥は仕様か elidex の原則に対して書く。「ブラウザ X と違う」を欠陥の
      定義にしない。ブラウザ名は `[evidence]` / `[contrast]` / `[history]` 等のタグ付きでだけ現れる
      (PM 421/424 [history] — PM が書いた slot が既存ブラウザ寄りの framing だった。PM 440 の
      `#11-implicit-submission-commits-change` は欠陥がブラウザの振る舞いでしか定義されていなかった)
- [ ] **slot / 決定の文面の書き方** (file + symbol、件数は計測の出力): `/drive` §7 が正
- [ ] **lane が出した slot の文案**: PM が前提を確かめてから登録する。文案の前提を lane の報告のまま採らない
      (PM 583 — `#11-no-engine-eventtarget-stubs-nonconforming` は前提が偽だった。由来は PM が確かめずに登録したこと)
- [ ] **lane を止める・parked と書く前**: MEMORY / lane SSoT の再開条件を読み、満たされていないことを確かめる
- [ ] **削除を提案する前**: `git grep -n '<name>' origin/main -- docs/plans` と台帳・決定ログ全体 (§3.3 の 5) を引き、
      `git diff --stat origin/main...<branch>` と branch にしか無い memo を添える。tip の sha でも grep する
- [ ] **agent の事実を使う前**: `~/.claude/CLAUDE.md`「検証の作法」の claim の確かめ
- [ ] **driver にツールを走らせる前**: 対象範囲 (docstring / SCHEMAS) を読み、対象外なら指示しない (PM 172)
- [ ] **測定と背景ジョブの作法**: `~/.claude/CLAUDE.md`「検証の作法」「並行セッション」が正 (PM 734 / 736)、
      elidex の当てはめは `/drive` §8。PM 自身の測定と、driver に測らせる・止めさせる指示もこれに従う
- [ ] **driver の分類** (「行は要らない」「superseded」「関係ない」) は規則と突き合わせてから採る
- [ ] **lane の「済み」**: head / branch / 未 push を git で突き合わせる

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

### 10.2 PM handoff (`$PF` に新しい block、pmo が書く)

いつ: 長い待ちの前、context が大きくなった時、日の区切り。block の **1 行目は固定** (§7.1 がこの行で handoff block を見分ける):

```
- **次の PM session**: `/pm` を起動する。この block は §1 の入力であって手順の代わりではない。
```

続けて:

1. **PM の未完了** (§1 step 3 で照合される一覧): 未適用の landing リスト、未 landing の PM 成果物、
   約束した報告、延期した triage (件数と延期日)、§2 で `skipped` になった行 (連続 skip の回数)、
   queue (§7) の path と残りの行数、索引の「索引 → 正典」の行 (§7.3)、architect から受けて PM の返事待ちの artifact (file と受けた日時)。**各項目に期日か待ちの条件を必ず書く** (期日の無い項目が積もるため、PM 532)
2. PM の session 名、architect の session 名、pmo の有無、budget の状態 (次の判断番号は書かない — §7.4)
3. main の状態 (先頭、今日の着地、赤)
4. lane → session 名 [ref] → Orca terminal handle、lane ごとの待ちと依存
5. user の返事待ちの問い (PM が聞いたもの。lane が聞いたものは無いはず — あれば §3.4 違反として直す)
6. 今日の索引の変化: 足した行・消した行の PM 番号だけ (規則の本文は書かない — 正は索引の行が指す PM 番号の本文)

block を書いたら、同じ依頼で pmo に §7.2 の移送をさせる。

handoff を渡す引き継ぎ prompt は「`/pm` を起動」と block の位置だけを書く (規則は `~/.claude/CLAUDE.md`「止まり方と引き継ぎ」)。
compaction と clear の使い分け (日中は compaction、日の区切りで clear) は memory `feedback_compaction-vs-clear-for-pm.md`。

## 11. 止まり方

- 規則 (`止まる理由`、Stop hook、「次は X」を書かずに tool call を出す) は `~/.claude/CLAUDE.md`「止まり方と引き継ぎ」。
  PM は残作業の有無によらず **毎 turn** の最後の段落を `止まる理由: <…>` にする (lane X の報告待ち /
  user の判断待ち / Codex 待ち (head <sha>, <JST 時刻>) / budget の cap / pmo の報告待ち)。
- lane の terminator は「次に出たら user へ」を既定にしない (§3.1)。

