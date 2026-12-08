# PR-b plan — tools-test: 上限 J の並列、捕獲と解放の順、中断と tmp の所有 (draft 4.12、2026-12-08)

## §0 Status

**Lane**: CI/tools。**Program**: tools-test の member 並列、umbrella
[umbrella](2026-12-tools-test-parallel-members-umbrella.md) (以下「umbrella」)。**Slice**: PR-b、umbrella §5.1 の 2 行目。
**前の slice**: [PR-a plan](2026-12-tools-test-parallel-members-pr-a-member-interpreter.md) (member ごとの interpreter、直列)。
この PR は PR-a の後に入る。

**Nature**: repo infrastructure — `scripts/python-suites.sh` (driver の `run`、bash 部の最後の行、header)、新しい pin の member 2 本
`scripts/test_python_suites_sched.py` (NEW、scheduling)・`scripts/test_python_suites_interrupt.py` (NEW、interruption)、既存の pin `scripts/test_python_suites_member.py` (Q14・Q17 (c2)・Q21、§6.1)、
helper `scripts/python_suites_fixtures.py` (`_launch`)、driver の file `scripts/python_suites_driver.py` (tmp を作ること、guard と自分の copy、止める signal の block と `attend`、終わり方)、既存の pin `scripts/test_python_suites_driver.py` (G15・G16 の置き場の移動、§6.1)、`ci.yml` の `tools` job の comment、A-iii memo (`docs/plans/2026-07-citation-hygiene-Aiii-suite-scheduler.md`) の改訂注記。`crates/**` と `_webref` の
diff は 0。gate の意味 (何が red か) の変更は §5 に列挙したものだけ。

**Status**: draft 4.12 (2026-12-08)。draft 4.12 code-review-high fixes (`_launch` の中断は SIGTERM、`run()` の stderr の `None`、`'ab'` の文言、Q19 の b-child-failed、Q20 の 999999)。draft 4.11 の実装は branch `ci-tools-test-parallel-sched` の `6e02fed9` まで。draft 4.12 の差分は焦点を絞った再 review の後に coder が入れる。**draft 4.12 (`/code-review` max on `003aaef3...6e02fed9`)** は draft 4.11 の機構を変えずに、実装と plan の食い違い 1 つと pin の穴 2 つと小さな指摘 9 つを直す: (IMP-1) 猶予を打ち切るのは **取った止める signal の数が 2 以上** という絶対の条件で、猶予に入った経路 (scheduler の loop で取った後か、例外の経路で最初の signal がまだ保留の時か) に依らない (§4.3。実装の「猶予に入った時の数より増えたら」は、例外の経路では保留の最初の signal で猶予を即座に打ち切り、1 周で 2 つを取った時は打ち切らなかった)。(IMP-2・IMP-1 の pin) Q33 を足す: scratch の写しの `GRACE` を差し替えで上げ、(a) 普通の経路で猶予の間に 2 つ目の止める signal を送って run が打ち切りの event で終わること、(b) 例外の経路 (差し替えで自分に SIGTERM を送ってから例外を上げる) で、保留の最初の signal が猶予を打ち切らないこと。変異 SM47 (打ち切りを消す) と SM48 (猶予に入った時の数との比較に戻す)。(IMP-3) loader の `default_int_handler` と `KeyboardInterrupt` の後の `doCleanups()` を Q19 の `c` の `addCleanup` の印で見る (SM49・SM50)。小さな指摘: Q22 の残す子は SIGINT を無視し、`b` の普通の子は SIGINT の印を書く (SM51 = SIGKILL を生きている loader の group だけに、SM52 = SIGINT を group でなく PID に)、header の SIGINT の例外を狭めて限界 (vi)・(vii) を足す、`_launch` は自分への `KeyboardInterrupt` で scratch の group を即座に SIGKILL、block の file は追記 (`'ab'`)、SM42 の理由の文字列の末尾のコンマ、`PYSUITES_JOBS` の桁数の上限、guard の header が driver の `install()` を名指す、`finish` は `None` の stream を飛ばす。pin は 11 個 (Q33 を足す)、変異は 28 個 (§6)。interrupt の member の見込みは約 75.5 → 約 140 s (§8.1)。**4.12 re-review fixes** (焦点を絞った再 review、draft 番号は 4.12 のまま): `b` の普通の子は handler を入れてから ready を知らせ、`b` は ready を読んでから `record_ids` (IMP-A、Q19 (5))、Q33 の launcher は `ignore=()`、Q26 の子は ids の前に SIG_IGN、SM28 の理由は `(e2) status is 130,`、Q33 の `g` は上限で `AssertionError`、行数・時間・数の古い文言 (§4.6・§6.3・§7・§8.1・§10・§12)、SM51 の find の一意。event kill への置き換えは棄却 (§14)。**以下は draft 4.11 までの記録**: **draft 4.11 (PM 1654、user の答え = 案 Y)** は job control を PR-b から外し、後続の PR (slot `#11-tools-test-job-control-parity`、種の memo [job control parity](2026-12-tools-test-job-control-parity.md)、§11) に移す: driver が block して `attend` で読むのは止める signal 4 つ (無視を継いだものを除く) だけで、SIGTSTP・SIGTTIN・SIGTTOU・SIGCONT には触れない。Ctrl-Z は driver だけを既定の動作で止め、loader は走り続ける — PR-a の後に無かった差で、header の THE STATED LIMIT と §4.3 の限界 (v) に名指す。**外したもの**: 停止 signal 3 つと SIGCONT の扱い、背景 + `TOSTOP` の述語と `_pend_tostop`、`attend` の 3・4 と `fds` と静止点 S1・S2 (`attend` を呼ぶ所は 2 つに戻る)、job control の応じ方、限界 (iv)、Q28・Q31・Q32、`scripts/test_python_suites_jobcontrol.py`、helper module `scripts/python_suites_scenes.py`、変異 SM29・SM30・SM31・SM33・SM34・SM40・SM41・SM43・SM44・SM45・SM46 (この 11 個の番号は PR-b では退役で、ほかの変異に再利用しない。follow-up の slot が同じ番号で足す)。**保ったもの**: 止める signal の block (無視を継いだものは block しない) と `attend`、終わり方 (`RLIMIT_CORE` 0、送り直し、`128 + N` の fallback)、起動の窓の構造での閉じ方、`WNOWAIT`、crash report 0、signal を送る前に red が決まった run の即時の SIGKILL (SM13・SM23・SM25・SM38)。interrupt の member は 1 本に戻し、Q29・SM38 はその経路 (i) に移した。scene の builder は interrupt の pin file に残る (scenes は作らない。fixtures の見込みは約 685〜710 行、§7)。**draft 4.10 の review の残りのうち止める経路の側**も直した: `a` が残す子の pid の file を signal の前の区間より先に待つ (§4.4)、header の「loader の中でも無視」の SIGINT の例外 (§4.3)、scenes の名残の文言。pin は 10 個 (Q15・Q16・Q19・Q20・Q22・Q25・Q26・Q27・Q29・Q30)、変異は 22 個、新しい pin の member は 2 本 (§6)。PM 1650 (2)・PM 1652・PM 1653 の job control の決定は覆さず、follow-up に移る (§14 の Draft 4.11。*Ideal over pragmatic* の、user が選んだ明示の例外)。**以下は draft 4.10 までの記録** (job control・`jobcontrol` の member・scenes に触れる所は draft 4.11 で follow-up に移った): **draft 4.10 (PM 1653、focused re-review of `cf402092`)** は draft 4.9 の機構を保ったまま 5 つを直す: (1) 止める signal を取ったか保留にある時、driver は述語で自分を止めない (止める signal が先。中断の報告は背景 + `TOSTOP` でも端末に出る)。(2) 述語はこれから書く fd だけを読む (4 つの `attend` で stdout、stderr は最後の reap の後で stderr に書くと決まった時だけ)。(3) SIGCONT を 8 つ目の block する signal にして `attend` で読み、再開のたびに「この背景の区間で送った」の状態を戻す (背景のまま再開された driver はもう 1 度止まる。draft 4.9 の (δ) は無くなる)。(4) 述語は `(OSError, termios.error)` を握り、`os.tcgetpgrp` を先に読む。Q31 は pty が無ければ skip ではなく red。(5) pin の時間: signal を送る前に red が決まった run は猶予を待たずに片付け、interrupt の member を cohesion の seam で 2 本 (止める経路 / job control) に割る。pin は Q32、変異は SM45・SM46 を足して 33 個、pin の member は 3 本 (§6)。**同 follow-up (driver の決定、§14)**: 中断の scene の builder は fixtures ではなく helper module `scripts/python_suites_scenes.py` に置く (fixtures を 1000 行に寄せない、§4.6・§7)。起動時に無視されていた止める signal・停止 signal は block しない — 設定の文 1a が disposition を先に読み、block する集合 `HELD` を 1 度計算する (Linux は block した SIG_IGN の signal を保留にするので、「block しても保留にならない」に依らない形にした。SIGCONT は除かない、§4.3)。PM 1650〜PM 1652 の決定のうち覆るのは draft 4.9 の (δ) (「1 度止まった後の `bg` は書いてよい」) だけ。以下は draft 4.9 の記録: **draft 4.9 (PM 1652 の form P と、focused review of `4145d349` の MIN 7 つ)** は draft 4.8 の機構 (block して `attend` で読む) を保ったまま、`stty tostop` の下の背景の driver を止める: `attend` が述語「背景にいて (`os.tcgetpgrp(fd) != os.getpgrp()`)、端末の `TOSTOP` が立っている」を読み、真なら driver が自分の group に SIGTTOU を送って保留にし、今ある job control の応じ方 (loader の group に SIGSTOP → unblock で止まる → block → SIGCONT) を通る。送るのは背景の区間につき 1 回 (状態を書くのは `attend` だけ)。`attend` を呼ぶ所は 4 つ: 2 つの loop の先頭と、loader の居ない静止点 2 つ (最初の出力の直前、最後の reap の直後)。draft 4.8 の「変わる振る舞い」(背景の出力が止まらずに出る) は、名指した 3 つの残りに狭まる (§4.3 の限界 (iv))。pin は Q28 の stage (iii) と Q31、変異は SM40〜SM44 を足して 31 個 (§6)。PM 1650・PM 1651 の決定は変えない。以下は draft 4.8 の記録: **draft 4.8 (PM 1651)** は signal の扱いを 1 つの機構に作り直した: driver は 7 つの signal (止める 4 つと job control の停止 3 つ) を起動の最初に block し、handler を 1 つも入れず、保留を main の流れの 1 か所 (`attend`) で読んで応じる。draft 4.7 までの「handler の中で応じる + 記録だけの区間の flag + 終わり方の disposition の戻し」と、`pthread_sigmask` を 2 つ目の機構として棄却した記述を覆す (§4.3、§14)。PM 1650 の振る舞いの決定 (最初の止める signal での死と `128 + N` の fallback、job control の転送、tmp は signal を押さえた後に driver が作る、継いだ SIG_IGN、`WNOWAIT`、crash report 0) は変えない。変わる振る舞いは 1 つ: `stty tostop` の下の背景の driver の出力は止まらずに出る (draft 4.9 が狭めた、§4.3 の限界 (iv))。pin は Q29・Q30、変異は SM38・SM39 を足して 26 個 (draft 4.9 で 31 個、§6)。以下は draft 4.7 までの記録:focused re-review 4 (IMP-A: 終わり方の 4 段 — core を切り、止める signal を SIG_DFL に戻してから決める — ほか MIN-a〜c) を §4.3・§6・§12 に入れた (§14)。draft 4.7 は draft 4.6 の焦点を絞った再 review の指摘 (IMP-1、MIN-1〜8) を入れた:
経路 (iv) の launcher が `RLIMIT_CORE` の soft を 1 にして (d2) の「0 にした」を空振りでなくし、変異 SM37 (送り直しの前の `setrlimit` を
落とす) を足した (§4.4、§6、§6.2、§6.3)。job control の停止の応じ方は再開で handler を先に入れ直してから SIGCONT、reap の区間を
記録だけの区間に入れる、handler は書かない (§4.3、§4.3.1)。(d2) の find の一意と signal ごとの分岐の禁止 (§4.3、§6)、Q27 の差し替えを
handler を入れる文の直前に (§6.2)、SM27 と一緒に外す test の名指し (§6.3、§7)、crash report の確かめの対照と glob (§6、§8.2)、§8.1 の
SM23・SM25 の内訳。PM 1650 の決定は変えない。draft 4.6 は plan delta 8 (PM 1650 と、PM が付けた条件 2 つ): (1) 止める signal で中断された
driver は、片付けの後に最初の止める signal で自分を終わらせる (SIG_DFL に戻して自分に送る。SIGQUIT は先に `RLIMIT_CORE` を 0。返った
時だけ `128 + N`) — 呼び出した shell の script が子の signal による死を見て止まるため (§4.3、Q19 (1)、SM28)。(2) job control の停止
(SIGTSTP・SIGTTIN・SIGTTOU) を限界にせず、driver が loader の group を SIGSTOP で止めて同じ signal で自分も止まり、再開で SIGCONT を
送る (§4.3、Q28、SM29〜SM31・SM33・SM34)。(3) 起動の窓 (bash の `exec` の後、driver の handler の前) を構造で閉じる: tmp を作るのは
driver で、handler を入れた後 (§4.3、Q27、SM32)。guard の copy も driver に移るので、G15・G16 が新しい置き場で同じ失敗を捕まえる
(§6.1、SM35・SM36、PM の条件 (a))。pin は crash report を 1 つも作らない: core を書く signal を既定の動作のままの process に送らず、
Q25 の経路 (iv) は driver の写しの終わりの 1 文を差し替えて判定する (§6、PM の条件 (b))。決まった決定 (PM 1644・PM 1645・§4.3.1 の
(A)) は変えない。draft 4.5 は plan delta 6 (draft 4.4) の焦点を絞った再 review (`229249f7`) の指摘
(IMP-1・IMP-2、MIN-3〜9) を入れた: macOS の zombie だけの group への `killpg` の `EPERM` を無視 (§4.3.1)、Q16 を event だけの形 (member `c`、
§6.2)、変異 SM25 (継いだ SIG_IGN にも handler を入れる、§6.3)、zombie の上限、50 ms の poll とその理由、`Popen` の reap の禁止 (§4.3.1)、
§7 の行数の置き直しと分割の問い (PM へ)、§8.1。決まった決定 (PM 1644・PM 1645・§4.3.1 の (A)) は変えない。
draft 4.4 は plan delta 6 (PM 1644: SIGQUIT、PM 1645: 終わった loader の group も止める、Q25・Q26・SM23・SM24)。draft 4.3 以前の
変更は §14。`/elidex-plan-review` 必須 (§9)。**Base**: origin/main `278a6d62` (#916 の merge = PM 1643 の prereq: offline guard を
`scripts/python_suites_guard.py` に移し、driver は bash 部で `$tmp/guard/sitecustomize.py` に copy する (fail closed、pin G15。draft 4.6 から copy は driver が行う、§4.3)。
`scripts/python-suites.sh` は 772 行)。

**決まっていること (開き直さない)**: umbrella §0 (案 (B)、PM 1639、PM 1640) と umbrella §5 の切り方。

**Altitude**: memo は性質を決め、mechanism は実装が選び、各性質を §6 の pin で示す。例外は 2 つ: header の文言 (§4.1・§4.3 に
案文) と、tmp の所有の機構 (§4.3 — 測定が前の案の前提を崩したので、機構まで決める)。

### §0.1 What this PR is

PR-a の後の driver は member を 1 つずつ、それぞれの interpreter で走らせる。この PR はそれを上限 J で同時に走らせる。
同時に走ると 3 つのことが要る: 終わった順を報告に出さないこと (出力の捕獲と解放の順)、中断で全部を止めること (signal と
tmp の所有)、負荷で緑が崩れないことの測定。local の単独の wall の下限は最長の member (macOS の M1 で admission、約 350 s。Linux の PR-a の run では
`test_plan_memo_umbrella_check.py` の 111.6 s が最長で、admission は 108.2 s) になる。

---

## §3. Spec coverage map

**No spec surface** — shell script・その pin・CI job の comment・plan memo だけで、spec が定める振る舞いに触れない。外部の参照
は umbrella §0.5 の表 ([C1]・[C2]・[C5]・[C6]) で、`webref` の範囲外。表の形は PR-a plan §3 と同じ (preflight は label を
unmapped として soft-warn し exit 0)。

| Spec section | Step | Branch | Touch | Full enum | User-input flow |
|---|---|---|---|---|---|
| none (this memo) §4.1 | 並列度 J | 既定 / 上書き / 不正値 5 種 / set の大きさで頭打ち / loader に渡さない / jobs 行 / 開始順 | `run` の scheduler (NEW) | ✓ | no (入力は環境変数 1 つ) |
| none (this memo) §4.2 | 捕獲と解放 | member の file / stdout と stderr / 解放の順 / 見出し / 中断時の途中の block | `run` の結果処理 | ✓ verdict prefix 4 種 (`G7_VERDICT_PREFIXES`) と time・wall・jobs の 3 行種 | no |
| none (this memo) §4.3 | 中断と tmp の所有 | `exec` / `exec` の前の失敗 / 起動の窓 (signal の block の前、tmp はまだ無い) / tmp を作る (block の後) と guard・自分の copy の失敗 / SIGINT・SIGTERM・SIGHUP・SIGQUIT / 継いだ SIG_IGN / 猶予後の SIGKILL / 2 つ目の signal / 終わった・走っていた・始まっていない member / 終わった loader の group (§4.3.1) / tmp の削除 (正常・red・中断・例外・copy の失敗) / 最初の止める signal での死 (返った時の `128 + N`) / SIGKILL・SIGSTOP (stated) / SIGTSTP・SIGTTIN・SIGTTOU と `stty tostop` (既定の動作で driver だけが止まる。stated、follow-up の slot) | bash 部の `trap` と最後の行、driver の `run` | ✓ driver の終わり方 5 種、止める signal 4 種 | no |
| none (this memo) §4.4 | 入れ子 | scratch driver の J / fan-out の上限 / `_launch` の中断経路 / scratch の loader の後始末 (scene の run ごと) と来ない待ちの上限 | `python_suites_fixtures._launch` | ✓ scratch の driver を起動する pin member (PR-a の後で 3 本: driver・regime・member、この PR で sched・interrupt が加わり 5 本) | no |
| none (this memo) §4.5 | 共有資源 | 固定の path への書き込み / port / 読むだけの machine 状態 / 読み残し | (変更なし。census) | ✓ 21 member (umbrella §9 FQ1 で閉じた 20 本と、PR-a が足した `test_python_suites_member.py`) | no |
| none (this memo) §8 | 時間 | 見積り / 負荷の測定 R1〜R4 / `tools` の `timeout-minutes` の再導出 / local critical path | `ci.yml` の `tools` comment | ✓ | no |

### §3.1 User-input touch audit + discovery method

**web-content の入力は無い。** 入力は CI の trigger、tracked file の集合、driver の環境変数 (新しく `PYSUITES_JOBS`、§4.1)。
`PYSUITES_JOBS` は driver が読んで検査し、loader に渡さない。

**Discovery method.** PR-a plan §3.1 と同じ。member ごとの時間は M1 の log (`m1-2026-12-07/m1a.log`、`m1b.log`、macOS) と、
PR-a の run 47841918875 の `Python suites` job の time 行 (Linux、§8.1)。

---

## §1 Ideal anchor — 並列の置き場は driver の 1 か所、tmp は reap する者が消す

PR-a が単位を member にしたので、並列の粒度は member になる。並列の機構は driver の scheduler 1 つで、J を決める規則も 1 つ
(*One issue, one way*)。mise.toml も ci.yml も値を持たない。

同時に走る process を止める責任と、その process が使う directory を消す責任は、同じ 1 つの process に置く (*Concurrency by
ownership and phases*)。今は bash が tmp を持ち、Python の driver が loader を持つ。2 つの process が signal の届く順で
辻褄を合わせる形で、測定 (umbrella §0.5 [C1]) はその順が成り立たないことを示した。

---

## §2 Coupled invariants

この PR が成立させるのは J3・J5・J6、J > 1 の下で保つのは J4、掛かるのは J7・J8。J1・J2 は PR-a の終わりの状態として与件
(umbrella §2)。

- **J3 — 並列度の上限.** 同時に生きている loader は J 個以下。J は 1 つの規則で決まる (§4.1)。不正な上書きは red。上書きは
  member に渡さない。
- **J4 — 報告の決定性と帰属 (J > 1 の下で).** verdict 行の列は tree と各 member の結果だけで決まり、J にも終わった順にも
  依らない。各 member の出力は 1 つの連続した block で、(root, member) の順に出る。
- **J5 — 中断で子を残さない.** 中断された run は、起動した loader の process group をすべて止め (追跡している PID で。終わった
  loader の group を含む、§4.3.1)、終わった member を順に報告し、終わっていない member を名指しし、最初の止める signal で自分を
  終わらせる (PM 1650)。正常な終わり方でも tmp を消す前に同じ手順で group を止める。tmp は driver が signal を block した後に作り
  (PM 1650)、loader が全部 reap された後に消える。job control の停止 (SIGTSTP・SIGTTIN・SIGTTOU) は J5 に入れない: driver だけが
  止まり、loader は走り続ける (§4.3 の限界 (v)。follow-up の slot `#11-tools-test-job-control-parity`、PM 1654)。
- **J6 — 負荷耐性.** wall-clock の待ち (`timeout=` / `time.sleep` / readiness loop) を持つ member が、互いに、また nextest と
  同時に走っても緑である。推測ではなく final head での測定 (§8) で示す。
- **J7 — header が SSoT.** J の規則、捕獲と解放、中断の文言は header にあり、pin がその文言と振る舞いを結ぶ。
- **J8 — 予算.** `tools` の `timeout-minutes` を再導出し、local の critical path の変化を §8 の手順で測る。

J3・J5・J6 を含む 18 組:

| pair | intersection |
|---|---|
| J1 × J3 | J は「同時に生きている loader の数」で数える。1 loader = 1 member なので、J は member の同時実行数そのもの |
| J2 × J3 | 同時に走る member が同じ可変の資源を regime から受け取らない: `XDG_CACHE_HOME` は member ごと、proxy の port は読むだけの共有。`PYSUITES_JOBS` は regime key ではなく、loader の環境から落とす |
| J3 × J4 | 終わった順は J と負荷で変わる。解放は (root, member) 順に、前の member が全部報告された時だけ行うので、J は報告に現れない (jobs 行を除く) |
| J3 × J5 | 中断時に生きている loader は J 個以下で、driver はその全部の PID を持っている。中断の後は新しい loader を起動しない。終わった loader は (zombie として残っていても) J に数えない — J は生きている loader の数 (§4.3.1) |
| J3 × J6 | J が大きいほど負荷が増える。既定の J と、その 2 倍 (= local の CPU 数) で緑であることを §8 の R2 と R3 で確かめる |
| J3 × J7 | J の規則 (上書き・既定・頭打ち・非継承) は header の step 4 に書き、Q15 と Q20 が結ぶ |
| J3 × J8 | 見積りの wall は J と開始順で決まる (§8.1 の表)。J ≥ 3 で local の下限に届く見積り |
| J1 × J5 | 止める単位は loader の process group (= member)。group の leader は driver が起動した PID で、名前の pattern で探さない。leader は終わりの手順まで reap しないので、その PGID は run の間ほかの group に再利用されない (§4.3.1) |
| J2 × J5 | guard は loader の中の性質で、中断の経路は driver の外側から process group に届く。guard は signal に関わらない。regime が渡す directory (guard・cache) は tmp の下にあり、loader が生きている間は消えない (§4.3) |
| J4 × J5 | 中断の報告も決定的な順: 終わった member の block を順に解放し、走っていた member は途中の block の後に、始まっていない member はそのまま、順に名指しする |
| J5 × J6 | 中断の猶予 (SIGINT から SIGKILL まで) は driver が決めた値 (driver-defined)。負荷で猶予内に止まらない member は SIGKILL で止まる。driver が job control の停止で止まっていた時間は猶予に数えられる (loader は止まらないので、その間も後始末を続けている。§4.3 の限界 (v)) |
| J5 × J7 | 中断の入口 (`exec` の後は driver の PID の 1 つ)、signal 4 種 (継いだ SIG_IGN は除く)、止める group の範囲、tmp を作る時と消す順、終わり方 (最初の止める signal での死)、job control を loader に渡さない限界を header の INTERRUPTION に書き、Q19・Q22・Q25・Q26・Q27・Q29・Q30 が結ぶ |
| J5 × J8 | CI の job timeout や cancel は外側の中断で、driver が block して読む signal (§4.3 の止める signal 4 つ) で届けば、終わった member の block と走っていた member の途中の block が log に残る。driver はその signal で死ぬので、step の結果は signal による終わりとして runner に見える (R5 で読む、§10) |
| J1 × J6 | member の間の process 内の状態漏れは PR-a で無くなっているので、負荷での失敗は「待ちの上限」か「共有の資源」のどちらかに絞られる。後者は §4.5 の census |
| J2 × J6 | proxy の port は driver が保持している (`127.0.0.1`、option なし、listen なし) ので、同時に走る member が loopback listener を開いても、その port への connect が成功することはない (umbrella §0.5 [C4]、PR-a plan §4.2。主張は member がその port を bind できるかどうかに依らない)。[C4] は PR-a の性質 (J2) で、この PR は足しも頼り直しもしない (§10) |
| J4 × J6 | time 行は唯一の非決定的な値で、verdict prefix に含めない。負荷の測定はこの行を読む |
| J6 × J7 | wall-clock の待ちを持つ member の census は command で再現できる形で §8.2 に書く (header には書かない。member の性質なので) |
| J6 × J8 | 負荷の測定と timeout の再導出は同じ final head の run を使う |

PR-a plan §2 の組のうち、並列で中身が変わる 4 組 (この PR の側の版):

| pair | intersection |
|---|---|
| J1 × J4 | 1 member の出力は 1 つの loader の stdout と stderr (同じ file descriptor) に閉じるので、file に捕獲して block として解放できる。複数 member を 1 process に入れる変異は block の境界を壊す |
| J4 × J7 | 捕獲・解放の順・jobs 行は header の step 4 に書き、G7 (入れ子の verdict の一致) と Q16 (J = 1 と J = 2 の一致) が結ぶ |
| J4 × J8 | time 行は loader の起動から終了までで、解放を待った時間を含まない。負荷の比 (R2 / R1) はこの行で取る |
| J7 × J8 | header は時間の数字も J の値も持たない (規則だけ)。数字は ci.yml の comment と PR の記録 |

---

## §4 The design

### §4.1 並列度 J (J3)

lens:

- *One issue, one way* → J を決める規則は driver に 1 つ。mise.toml / ci.yml が値を持たない。既存の allowlist が塞ぐ範囲:
  N7 (python-pin PR-1 の pin、`docs/plans/2026-10-python-pin-pr1-tests.md` §6.2) は `[tasks.tools-test]` の key だけを、D1
  (A-iii の pin) は `tools` job / step の key と workflow の `env:` の key を見る。mise の top-level `[env]` は穴で、tamper slot
  `#11-aiii-gate-tamper-hardening` の項目 (3) に記録済み。そこで `PYSUITES_JOBS` を置かれても J が変わるだけで verdict は
  変わらない (J は報告に現れない、J4) ので、影響は時間と負荷に限られる。
- *Ideal over pragmatic* → 固定の magic number ではなく、実行する machine の事実 (使える CPU 数) から導く。
- *Concurrency by ownership and phases* → local の caller (`mise run ci`) は cargo の task と同時に走る (nextest は
  `test-threads = "num-cpus"`)。driver は 2 つの caller を区別しない (A-iii L1: caller の違いは「どこで」だけ)。
- *Supported-surface testing* → pin は machine の CPU 数に依らず J を指定できる必要がある (2 vCPU の runner で J ≥ 2 の pin
  が走れないと、並列の pin が CI で意味を失う)。

決定:

- **既定**: `J = max(1, os.process_cpu_count() // 2)`。`process_cpu_count()` が None なら 1 (umbrella §0.5 [C5])。根拠の段:
  設計原則 (上の lens) と測定 (M1 の時間から、今の set では J ≥ 3 で local の下限に届く見積り、§8.1)。local (10 コア) は 5 で、
  cargo と nextest に残りの半分を残す。CI の runner の値は driver が jobs 行に出すので、PR の run の log が測定になる。
- **上書き**: 環境変数 `PYSUITES_JOBS`。値は `^[1-9][0-9]{0,5}$` だけを受け付け、それ以外 (空・0・負・数字以外・前後の空白・7 桁以上) は
  member を 1 つも走らせる前に `FAIL jobs: PYSUITES_JOBS=<repr> is not a positive decimal integer of at most six digits` で red。
  **桁数の上限 (draft 4.12、code review の nit 10)**: 上限の無い `[1-9][0-9]*` は、CPython の整数の文字列変換の桁数の上限 (既定 4300 桁)
  を越える値で `int()` が `ValueError` を投げ、検査を通った値が FAIL 行ではなく例外の経路で終わる。J は set の大きさで頭打ちなので
  6 桁 (999999) は J の用途を狭めない。値は driver-defined。黙って既定に
  戻さない (fail closed)。用途: pin (machine に依らず J を固定する)、§8 の測定、flake の切り分け (`PYSUITES_JOBS=1` は member を
  1 つずつ走らせる = PR-a の後の直列と同じ走り方)。
- **頭打ち**: `min(J, set の大きさ)`。
- **loader に渡さない**: driver が読んだ後、loader の環境から落とす。理由: pin の member が起動する scratch driver が外側の
  上書きを継いで、入れ子の幅が外側の指定で変わるのを防ぐ (§4.4)。regime key ではない (guard の主張に関わらない) ので、
  `REGIME_KEYS` にも unguarded-child class の定義にも入れない。
- **jobs 行**: `python-suites: jobs <J> (<source>)` を set 行の後に出す。source は `PYSUITES_JOBS` か
  `process_cpu_count()=<n>`。verdict prefix ではない。
- **[C5] への依り方**: 既定の J の入力として API の存在と None の可能性だけを使い、値には依らない (pin は `PYSUITES_JOBS` で
  J を固定し、Q20 は source の接頭辞だけを見る)。GitHub の public repository の `ubuntu-24.04` の標準 runner は 4 vCPU なので
  J = 2 の見込み (未測定。PR-b の run の jobs 行が記録する)。
- **開始順**: (root, member) の順 (報告と同じ key)。所要時間の記録で長いものを先に起動する案は棄却: 時間の記録は 2 つ目の
  registry で、run の外の状態を持つ (*One issue, one way* と、set が「見つける、列挙しない」という A-iii の原則に反する)。
  開始順の費用は §8.1 の見積りに出す。

header step 4 の案文 (PR-a の版に J と捕獲の文と、§4.5 の (a) の member の契約の 1 文を足した全文):

```text
# 4. The roots are the set's unique dirnames, derived on every run. Each MEMBER runs
#    in its own interpreter (the loader), NON-recursively: the loader imports exactly
#    that one member, loaded from its PATH under a module name that is not its stem
#    (sys.path[0] = the member's root, cwd = the repository root); a member that does
#    not come from its own path fails, naming both. The loader never walks a
#    directory. At most J loaders run at once, started in (root, member) order. J is
#    PYSUITES_JOBS when set (a positive decimal integer of at most six digits,
#    else the run fails naming it), otherwise half the CPUs this process may use
#    (at least 1); never more than the set. PYSUITES_JOBS is the driver's alone:
#    no loader sees it. A member's
#    output (stdout and stderr, its children's included) is held until every member
#    before it in that order has been reported, then printed as one block followed by
#    its verdict line and its time line, so the report does not depend on J or on
#    which member finishes first. A loader that ends without a result fails that
#    member alone, by name; the other members still run. A member writes only under
#    its own tempfile directory and binds only (host, 0): no fixed path, port or lock
#    name, since up to J members run at once. Every loader runs under the offline
#    regime below.
```

### §4.2 捕獲と解放の順 (J4)

決定:

- **member の block**: loader の stdout と stderr を 1 つの file descriptor (tmp の member ごとの file) に向ける。block =
  その file の中身 (member の test 行・traceback・member の子の出力)。同じ descriptor なので、`write(2)` の単位では
  stdout と stderr の前後は書かれた順のまま。Python の層の buffering はこの主張の外で member の側: loader は `-u` なしで
  走り、file に向いた stdout は block-buffered なので、stdout に print した行と stderr の行の前後は flush の時点で決まる
  (Q16 は `a` の stderr の行が block の中にあることだけを見るので変わらない)。pipe ではなく file にするのは、読み手が遅れても member が書き込みで止まらないため。
  **driver は block の file を追記 (`'ab'`、`O_APPEND`) で開く (draft 4.12、code review の nit 7)**: `O_APPEND` が末尾への追記を保証するのは、
  driver が開いた descriptor (loader とその子が継ぐもの) を通る書き込みだけ。`/dev/stdout` を path で開き直した子は新しい file description を
  得て、切り詰めや上書きをし得る (保証の外)。file は driver が member ごとに
  新しく作る名前なので、追記で前の中身を継ぐことは無い。pin しない (継いだ descriptor の書き込みが末尾に着くことは kernel の `O_APPEND` の
  規則で、block の順の性質は Q16 が見る)。
- **解放の順**: (root, member) の順。member k の block は、k が終わり、かつ k より前の member が全部報告された時に出す。
  root の最初の member の block の前に `root <r> (<n> member(s))` の見出しを出す。block の後は PR-a と同じ verdict 行 → time 行。
  終わった順に出す案 (速い表示) は棄却: J4 と G7 の比較を壊す。
- **live で流すもの**: 解放された block だけ。member の開始の通知は出さない (順が非決定的になるため)。費用: 長い member
  (admission) の後ろの block は、それが終わるまで出ない。
- **中断時**: 走っていた member の file には途中までの出力がある。それを block として出してから `FAIL <m>: interrupted
  (still running)` を出す (§4.3)。PR-a の後の直列では途中の出力は live で出ているので、捕獲がそれを失わせないための規則。
- **要約・wall 行**: PR-a と同じ。

### §4.3 中断と tmp の所有 (J5)

**崩れた前提。** draft 1 は「bash が SIGINT / SIGTERM を受けても、Python の driver が手順を終えるのを待ってから EXIT trap で
tmp を消す」と書いた。測定はこれを否定する (umbrella §0.5 [C1]): bash は foreground の子を待っている間に SIGTERM を受けると、
子が生きている間に EXIT trap を走らせる。今の script (`trap 'rm -rf …' EXIT` と foreground の `python3 -I … run`) では、bash
への SIGTERM で guard・cache・結果の file が loader の足元から消え、driver も loader も走り続ける。これは origin/main に今
ある欠陥で、並列は生きている loader の数を増やすだけである。

**lens — tmp を誰が消すか:**

- *Concurrency by ownership and phases* → loader を reap する process が tmp を消す。所有は移転する (共有しない)。
- *Security by structure* → 「全 loader の reap → 削除」の順は 1 つの process の制御の流れで成り立たせる。2 つの process の
  signal の届く順に頼らない。
- *One issue, one way* → signal の入口は 1 つ、`exec` の後の削除の場所は 1 つ。
- *Design discipline* (新しい機構を足す前に既存のもので) → `exec` は機構を足さず、process を 1 つ減らす。

全行が同じ案 (下の (a))。棄却した案:

- (b) bash が TERM / INT を trap し、driver を background で起動して `wait` し、signal を driver に転送してから tmp を消す。
  2 つの process が協調する形が残り、bash 3.2 と 5 の両方での `wait` と trap の順の測定が要る (umbrella §0.5 [C3]、未測定)。
- (c) tmp の削除を bash に残し、driver が終了の合図を file で渡す。合図の経路が 3 つ目の機構になる。

**決定 (a) — bash は `exec` で driver に置き換わり、tmp は driver が消す:**

- **bash 部の最後の行を `exec python3 -I "$root/scripts/python_suites_driver.py" run "$root"` にする.** `exec` の後、caller が起動した
  PID は Python の driver そのもので、bash は存在しない (umbrella §0.5 [C2]: PID は同じ、EXIT trap は走らない)。「bash への signal」
  という経路が無くなる。bash は driver の file が在ることだけを確かめ (無ければ今の `FAIL driver` の文言・stderr・exit 1 で止まる、
  G16)、tmp を作らない (draft 4.6、PM 1650 (3))。
- **`exec` の前に bash が持つものは bash が片付ける.** bash が持つのは pin の一時 file (`pin_err`) だけで、`exec` の直前に消す。EXIT
  trap は残す — `exec` より前の失敗 (Step 1 の拒否、driver の file が無い、`exec` 自体の失敗) では bash が `exec` せずに終わり、trap が
  `pin_err` を消す。その時点で loader も tmp も存在しない。
- **signal の機構は 1 つ: block して、main の流れの 1 か所で読む (draft 4.8、PM 1651。draft 4.11 で対象を止める signal だけに、PM 1654).** driver が応じる signal は 4 つ — 止める
  signal の SIGINT・SIGTERM・SIGHUP・SIGQUIT (`STOP_SIGNALS`、PM 1644)。driver が block する集合 `HELD` は、そのうち起動時に SIG_IGN を
  継いでいないもの (下の「設定」の文 1a、draft 4.10 の follow-up) で、無視を継いだものが無ければ 4 つすべて。driver は `HELD` を起動の最初に
  `signal.pthread_sigmask` で block し、**Python の handler を 1 つも入れない**。block された signal は kernel の保留の集合に
  残り、driver はそれを main の流れの 1 つの関数 (`attend`、下) で読んで、その場で応じる。signal が driver の制御の流れに割り込む
  所は無い。**機構の規則は「driver が応じる signal は block して `attend` で読む。応じない signal には触らない」**: job control の
  停止 signal (SIGTSTP・SIGTTIN・SIGTTOU) と SIGCONT は応じない側で、block も handler も disposition の変更もしない (既定の動作の
  まま。下の「job control の停止」と限界 (v))。block できない SIGSTOP (限界 (iii)) と同じ側に置くだけなので、2 つ目の機構は生まれない。
  draft 4.7 までの形 (handler の中で応じる + 起動と reap の区間は記録だけの flag + 終わり方は disposition の戻し) は
  すべてこの 1 つに置き換える (§14 の Draft 4.8 に覆したものの一覧)。draft 4.8〜4.10 が同じ機構に載せていた job control の応じ方
  (停止 signal 3 つと SIGCONT の block、背景 + `TOSTOP` の述語) は follow-up に移した (§14 の Draft 4.11)。

  lens — 機構をどう選ぶか (案: (P) block + 保留の読み、handler なし。(H) draft 4.7 の handler + flag の区間。(W) 何もしない
  handler + `signal.set_wakeup_fd` + `select`。(T) 専用の thread で `sigwait`):
  - *設計優先* → (P)。5 回の焦点を絞った再 review は、どれも前の修正が足した窓の中に IMP を見つけた ((H) の窓ごとの修正は
    reactive fix の列)。(P) は窓を生む層 (handler = 任意の bytecode の境で走る 2 つ目の制御の流れ) ごと取り除く。
  - *One issue, one way* → (P)。「signal をいつ扱うか」の答えが 1 つ (`attend` の中) になる。(H) は handler の中・区間の終わり・
    終わり方の段で 3 つ、focused re-review 5 の案は 4 つ目 (終わり方だけ block) を足す形だった。
  - *Ideal over pragmatic* → (P)。(W) は handler を残すので、入れ子の handler と `signal.signal` の取りこぼし (下の表の (a)・(d)) が
    残る。(T) は 2 つ目の制御の流れを thread として残し、`preexec_fn` (下) を thread と併用できなくする。
  - *Security by structure* → (P)。「reap した PID の group に送らない」「止まっている driver の loader は止まっている」「終わり方が
    決まった後の止める signal を落とさない」を、signal の届く時刻や flag の順ではなく、応じる所が 1 つであることで成り立たせる。

  全行が (P)。**macOS で使える primitive (probe、draft 4.8 の designer、macOS、Python 3.15.2、SIGUSR1・SIGUSR2 だけ)**:
  `signal.sigtimedwait` と `signal.sigwaitinfo` は無い (`hasattr` が偽。timeout 付きの待ちが無いので、待ちは今の 50 ms の poll のまま)。
  在るのは `pthread_sigmask`・`sigpending`・`sigwait`。確かめたこと: (A1) SIG_DFL (既定の動作が終了) の signal を block すると、自分に
  送っても死なずに `sigpending()` に現れ、2 回送っても保留は 1 つ、`sigwait({s})` は直ちに返って保留が空になる。(A2) block した
  signal は `time.sleep(0.05)` を中断しない。(A3) SIG_IGN の signal は block していても保留にならない (kernel が生成の時に捨てる)。
  (B1) `Popen` の子は親の block した mask をそのまま継ぐ。(B2) `preexec_fn` で `pthread_sigmask(SIG_SETMASK, <継いだ mask>)` を
  呼ぶと子の mask は空で、`DeprecationWarning` は出ない。(B3) 親の保留は子に継がれない。(B4) 親の SIG_IGN は `preexec_fn` の形でも
  子に残る。(C1) block したまま自分に送り、その signal だけを unblock すると、`pthread_sigmask` から返らずにその signal で死ぬ
  (returncode −30)。(C2) 読まれないまま保留だった signal も、unblock の時にその signal で死ぬ (−31)。(D) handler を持つ SIGUSR1 を
  別の process が送り続ける中で「block → `signal.signal(SIGUSR1, SIG_DFL)` → 保留を `sigwait` で取る」を 328,367 回繰り返して、
  `Signal 30 ignored due to race condition` は **0 件** (block なしの切り替えは 1.81M 回で 19,241 件、PM 1651 の brief の測定)。
  **(E7) (draft 4.9 の probe。macOS、Python 3.15.2、送ったのは SIGUSR1・SIGUSR2 だけ)**: block した 2 つの signal (SIGUSR1 = 30、
  SIGUSR2 = 31) を両方保留にして同時に unblock すると、送った順に依らず番号の小さい方で死ぬ (−30)。SM42 の kill が依る (§6.2 の Q30)。
  draft 4.9・4.10 のほかの probe ((E1)〜(E6) と (G1)〜(G8): 端末、job control の停止、SIGCONT、orphaned の group) はこの PR の設計の
  前提から外れ、follow-up の種の memo に移した (§11)。**probe していないもの**: Linux での (C1)・(C2)・(E7) (§12 の 19 が実装の最初に
  確かめる)、Linux での (A3) (同 19 の (f)。設計は (A3) に依らない: 下の「継いだ SIG_IGN の規則」)。

- **設定 — driver の最初の 3 文 (`run` の時だけ。loader (`load`) は走らせない。draft 4.10 の follow-up で 1a を足した)**:
  - 1a. `HELD = frozenset(s for s in STOP_SIGNALS if signal.getsignal(s) is not signal.SIG_IGN)` —
     module の最初 (`signal`・`sys` 以外の import より前。定数 `STOP_SIGNALS` の定義の直後)。**先に disposition を読む**: 止める signal 4 つ
     のうち、起動時に SIG_IGN を継いでいないものだけを集める。`HELD` は 1 度だけ計算し、以後変えない。driver の側で
     `signal.getsignal` を呼ぶのはこの 1 文だけ。
  - 1b. `INHERITED_MASK = signal.pthread_sigmask(signal.SIG_BLOCK, HELD)` — 1a の直後。`HELD` を block し、返り値 (driver が継いだ
     mask) を控える。**この memo の「文 1」「block の文」は 1b を指し**、「文 1 より前」は 1a を含む (1a は読むだけで、何も作らない)。
     **1a と 1b が走る条件は argv の形だけ (draft 4.9、MIN-6)**:
     argv が `run ROOT` の形ちょうどの時 (`sys.argv` を読むだけで決まる)。それ以外 (`load`、未知の mode、引数の数が合わない `run`)
     では block しない — usage の誤りは block より前に決まる (下の「4 段を通らない終わり方」)。
  - 2. `if signal.SIGINT in HELD: signal.signal(signal.SIGINT, signal.SIG_DFL)` — CPython が起動時に
     入れた `default_int_handler` を外す。条件は 1a の結果を読む (disposition を 2 度読まない)。**driver の一生で、止める signal の
     disposition を変えるのはこの 1 文だけ**で、block の下で走る。以後 driver の中で `KeyboardInterrupt` は起きない。

  **順は「disposition を読む (1a) → 計算した集合を block する (1b)」**。1a と 1b の間に disposition は変わらない (変えるのは driver
  自身だけで、thread は無い)。間に届いた signal は起動の窓 (下) の中の出来事。逆の順 (4 つを block してから無視のものを unblock する) は
  採らない: block している間に Linux では保留が生まれ得る (下)。

  **継いだ SIG_IGN の規則 (PM 1644) は構造で成り立つ — 起動時に無視されていた止める signal は block しない (draft 4.10 の follow-up、driver の
  決定 2)**: 起動時に SIG_IGN だった止める signal は `HELD` に入らない (1a)。**block されず、保留にならず、無視のまま** —
  無視されていて block されていない signal は kernel が生成の時に捨てる (POSIX の signal の生成の規則で、macOS でも Linux でも同じ)。
  `attend` に現れないので driver は扱わない (caller が無視を選んだ: `nohup` の SIGHUP、非対話の shell の background job の SIGINT・
  SIGQUIT)。loader と member の子は disposition を `exec` をまたいで継ぐ (B4) ので、**loader の中でも無視のまま — SIGINT だけは例外**
  (draft 4.11。draft 4.10 の review の MIN-1): loader は起動時に SIGINT の handler を `default_int_handler` にする (下の「loader は起動時に」)。
  driver が loader を止めるのに送る signal が SIGINT で、無視のままでは member の後始末が走らないため。無視を継いだ SIGINT に driver は
  応じないので、その loader が SIGINT を受けるのは、driver が別の止める signal で止める手順に入った時 (と、外から loader の group に
  送られた時) だけ。SIGTERM・SIGHUP・SIGQUIT の無視は loader の中にそのまま残る。**SIGINT の例外の範囲 (draft 4.12、code review の
  nit 4)**: 例外が効くのは loader が `load` の `signal.signal` の文を走らせた後だけ。それより前 (loader の `exec` から interpreter の
  起動と driver の写しの先頭まで) に届いた SIGINT は、無視を継いだ loader では kernel が捨てる。また caller が SIGINT を block して
  driver を起動した時は、loader は同じ mask で起動される (`_restore_mask`、Q29) ので、SIGINT は loader の中で block されたまま保留に
  なり、member に届かない。どちらの loader も猶予の後の SIGKILL で止まる。`_restore_mask` は変えない (継いだ mask を渡すのが規則で、
  例外を作ると mask が 2 つの規則になる)。限界 (vi) に名指す。driver は SIG_IGN の disposition に触れない (文 2 の
  条件は `HELD` を読む)。**`HELD` は 1 度計算した 1 つの集合で、保留の読み・`sigwait`・unblock が使う集合はこれだけ**: `attend` の
  保留の読みは `signal.sigpending() & HELD`、止める signal は `STOP_SIGNALS` の順でその中にあるもの、終わり方の段 3 は N か `HELD`。
  signal ごとの条件は 1a の 1 か所だけで、ほかに無い。
  - **覆したもの (draft 4.8〜4.10 の「無条件に block する」)**: その形は probe (A3) (macOS: SIG_IGN の signal は block していても
    保留にならない) に依っていた。**Linux は、block されている signal を disposition が SIG_IGN でも保留にする** (kernel の
    `sig_ignored()` は block された signal を無視と数えない — unblock までに disposition が変わり得るため。driver が渡した事実で、
    designer は測っていない。§12 の 19 の (f) が実装の最初に記録する)。無条件の block では、`nohup` の下の SIGHUP や非対話の shell の
    background job の SIGINT が Linux で driver の保留に現れ、`attend` が止める signal として取る (PM 1644 に反する)。block しなければ、
    2 つの platform に同じ規則が当たる。(A3) は設計の前提から外れ、probe の記録として残る。
  - **継いだ mask と継いだ無視が重なる時**: 起動時に既に block されていて、かつ SIG_IGN の signal は `HELD` に無く、driver は unblock も
    しない (mask は継いだまま)。Linux ではそれが保留に現れ得るので、保留の読みを `HELD` と交わす — `HELD` に無い保留は見ない。
  **継いだ mask**: driver が起動された時に既に block されていた signal も、driver は同じに扱う (driver-defined。block は「保留」で
  あって無視ではない)。loader には継いだ mask をそのまま渡す (下の「loader の mask」)。
  **文 2 と CPython の取りこぼし**: 文 1 の後は `HELD` のどれの C の handler も走らない (kernel が届けない。文 2 が触る SIGINT は `HELD` にある時だけ) ので、文 2 が disposition を
  変える間に signal が「届いて捨てられる」ことは無い (D)。文 1 より前に CPython の C の handler が受けた SIGINT は、起動の窓 (下) の
  中の出来事で、その時 driver は何も作っていない (probe (D) は handler が走る中で block と切り替えを繰り返して取りこぼし 0 件。CPython が
  どの呼び出しで保留の Python handler を走らせるかは実装の事実で、主張は probe の結果だけ。230,071 回は probe の全体での handler の実行の数)。

- **tmp は driver が作り、driver が消す (draft 4.6、PM 1650 (3)).** driver は上の 3 文の直後に自分の source の byte を 1 度読む。tmp を
  作るのは `run` の中で、block の後: `mkdtemp` (`${TMPDIR:-/tmp}` の下、名前は今の `python-suites.XXXXXX` の形) →
  `driver/python_suites.py` に読んだ byte を書く (loader はこの copy を走らせる) → guard の file を `guard/sitecustomize.py` に copy
  する。2 つの copy は 1 つの関数で、どちらも fail closed: 失敗すると今の bash と同じ文言の `FAIL` 行 (guard は `FAIL guard: cannot
  install the offline guard from <path> -- refusing to run unguarded`、自分の copy は `FAIL driver: cannot install the driver from
  <path> -- refusing to run`) を stderr に出し、作った tmp を消して exit 1 (G15、SM35・SM36、§6.1)。copy の失敗の前か途中で止める
  signal が届いていた時は、その signal は保留のままで、`FAIL` 行と tmp の削除の後、終わり方の段 3 (下) の unblock で driver はその
  signal で死ぬ (実装前の曖昧点 1 の結果を保つ。G15 の scene は signal を送らないので「exit 1 ちょうど」とは衝突しない)。作った
  直後から、終わり方のすべて (GREEN、RED、中断、例外、copy の失敗) で、起動した loader を全部 reap した後に tmp を消す。消すのは
  `mkdtemp` が返した path だけで、引数で受けた directory を消す経路は無い (`run` は TMP を引数に取らない)。
- **起動の窓 (draft 4.6、PM 1650 (3)。draft 4.8 で「handler の前」を「block の前」に).** draft 4.5 の形 (bash が tmp を作り、driver の
  copy と guard を入れてから `exec`) では、`exec` の後・driver が signal を押さえる前 (interpreter の起動、PATH の `python3` が shim
  ならその実行、driver の先頭の数行) に止める signal が届くと、driver は既定の動作で終わり、bash の EXIT trap はもう無いので tmp が
  残った。

  lens — 窓をどう扱うか (案: (x) tmp を作るのを block の後の driver に移す、(y) STATED LIMIT に書く):
  - *Concurrency by ownership and phases* → (x)。tmp の寿命 (作る・使う・消す) が 1 つの process に収まり、所有の移転そのものが
    無くなる (§1 の「所有は移転する」より強い形)。
  - *Security by structure* → (x)。窓の中で死んだ driver が残すものが無いことを、signal の届く時刻ではなく作る順で成り立たせる。
  - *One issue, one way* → (x)。tmp を作る場所と消す場所が driver の `run` の 1 か所に並ぶ。bash の `mktemp -d` / `mkdir` / 2 つの
    `cp` が無くなる。
  - *Design discipline* (新しい機構を足す前に既存のもので) → (x)。足すのは `tempfile.mkdtemp` と copy だけで、bash 部から同じ
    量が消える。
  - *Ideal over pragmatic* → (x)。(y) は閉じられる窓を記録するだけ。

  全行が (x)。棄却: (y)。(z) bash が `exec` の前に止める signal を SIG_IGN にする — 継いだ SIG_IGN は扱わない規則 (PM 1644) と
  衝突する (PM 1650 が棄却)。(w) bash が `exec` をまたいで signal を block する (block と保留は `exec` を越える) — bash 3.2 に signal
  mask を変える builtin が無く、mask を変える小さな launcher を間に挟むとその launcher の起動に同じ窓ができる。

  **決定 (x)**: 窓の中 (文 1 より前) で止める signal が既定の動作で driver を終わらせても、loader は 1 つも無く、tmp もまだ無い。
  残るのは何も無い (bash の `pin_err` は `exec` の前に消えている)。SIGINT は CPython が起動時に `default_int_handler` を入れるので、
  窓の中では `KeyboardInterrupt` で終わる (3.8 から CPython は自分に SIGINT を送り直して終わる)。どちらでも残るものは無い。
  **窓の端の 1 点 (draft 4.9、MIN-1。CPython の source からの推論で、probe していない)**: CPython の C の handler が文 1 の直前に
  SIGINT を受け、Python の handler がまだ走っていない時、`KeyboardInterrupt` は block の後に上がる (`signal.pthread_sigmask` は mask を
  変えた後に、受け取り済みの signal の Python の handler を走らせる)。捕まえる者は居ないので interpreter が終わらせる: CPython は
  SIGINT を SIG_DFL に戻して自分に送るが、SIGINT はもう block されているので保留になるだけで、process は `128 + 2` の exit で終わる。
  SIGINT による死ではないので、この 1 点 (C の handler から文 1 の system call までの µs) では `python-suites.sh; next` の形の
  呼び出し側の script が続く。作ったものは無い (文 1 は tmp より前)。pin しない (時刻に依る)。
  job control の停止は窓の中でも外でも既定の動作 (driver だけが止まる。窓の中では loader はまだ無い) で、再開すると続きを走る。
  **残る非主張 (limit ではない)**: loader が走らせる copy は driver が先頭で読んだ byte で、interpreter が読んだ byte と同じことは、
  その間 (同じ process の起動の数 ms) に tracked file が置き換えられない限りにおいて。draft 4.5 の bash の copy は driver 自身が
  走る file だったので完全に同じだった。この差は gate の意味に入らない: CI の checkout は run の間に変わらず、local で run の
  途中に tree を書き換えた時は、member 自身も run を通して読まれ続けるので verdict は元から定まらない。
- **各 loader は自分の session で起動し、driver はその leader の PID を持つ** (umbrella §0.5 [C6])。端末の Ctrl-C は foreground
  の group (driver) にだけ届き、loader には driver が送る。driver だけに signal を送る supervisor (CI の cancel、`timeout`) でも
  同じ結果になる。名前の pattern で process を探さない。
- **loader の mask — 継いだ mask に戻して起動する (draft 4.8).** block した mask は fork と `exec` を越えて子に継がれる (B1)。
  そのまま起動すると、loader と member とその子が `HELD` を block したまま走り、driver が止める手順で送る SIGINT が member に届かない。
  よって driver は loader を `Popen(…, start_new_session=True, preexec_fn=_restore_mask)` で起動し、`_restore_mask` は
  `signal.pthread_sigmask(signal.SIG_SETMASK, INHERITED_MASK)` の 1 文 — 子が `exec` の前に、driver が起動された時の mask に戻す
  (B2)。disposition は変えない: SIG_DFL と SIG_IGN は `exec` を越えてそのまま残り (B4)、driver は handler を持たないので `exec` で
  既定に戻るものも無い。loader が見る mask と disposition は、driver を起動した caller が渡したものと同じになる (Q29・SM38)。
  - `preexec_fn` は fork した子の中で Python を走らせるので、thread のある process では安全でない。driver は thread を持たない
    (`threading` を import しない、§12 の 16)。走らせるのは system call 1 つの wrapper だけ。
  - fork から `_restore_mask` までの子は `HELD` を block している。その間に driver の group に届いた止める signal (端末の Ctrl-C は group に
    届き、fork した子はまだその一員であり得る) は子の中で保留になり、戻した時に子の disposition (`HELD` の signal は SIG_DFL) で
    届く: 子は `exec` の前に死に、driver は同じ signal を自分でも受けているので止める手順に入る (その loader は
    結果の無い loader として報告される)。残るものは無い。停止 signal は block していないので、fork した子が自分の session に移る前に
    端末の停止 signal を受ければ、driver の group の一員として止まり、同じ group への SIGCONT で再開する (移った後の子の group は
    orphaned で、既定の動作が停止になる 3 つを kernel は捨てる — POSIX の orphaned process group の規則。probe していない)。
  - 棄却: (p) loader が自分の最初の文で unblock する — member の interpreter の起動が block の下で走り、戻す先の mask を別の経路で
    渡すことになる。(q) driver が `Popen` の前後で unblock する — その間に届いた止める signal が既定の動作で driver を終わらせ、
    loader と tmp が残る。(r) `os.posix_spawn` の `setsigmask` — cwd を渡せず、起動の形が `Popen` と 2 つになる。
  - **driver の同期の helper (`git_lines` の `git`) は driver の mask のまま走る**: helper は driver の 1 歩の一部で、端末の止める
    signal で helper だけが先に死ぬと、signal の効果が `attend` の外の 2 つ目の所 (helper の失敗という例外) に現れる。block を継いだ
    helper は走り切り、driver は次の `attend` で応じる。`278a6d62` の `run` の `except subprocess.CalledProcessError` の「git が止める
    signal で終わった」の枝は無くなる (起きない)。mask を戻して起動するのは loader だけで、`_restore_mask` を渡す `Popen` は tree に
    1 つ。
- **loader は起動時に SIGINT の handler を `signal.default_int_handler` にする** (loader の側。driver の「handler を入れない」は driver
  の process の規則で、loader は member の interpreter)。CPython は起動時に継いだ SIG_IGN をそのまま保つ (SIGINT が無視されて
  いなければ `default_int_handler` を入れる) ので、SIGINT を無視する設定を継いで起動された driver (shell の background job など) の
  下では、戻さないと member に SIGINT が届かない。SIG_DFL にしないのは、SIG_DFL は `KeyboardInterrupt` を経ずに process を
  終わらせ、member の後始末 (`finally`・`addCleanup`・`_launch` の中断経路) が走らないため。戻した後は member が
  `KeyboardInterrupt` を受けて自分の後始末を走らせられる。
- **`attend` — 止める signal を読んで応じる 1 か所 (draft 4.8。draft 4.11 で draft 4.8 の形に戻した: 呼ぶ所は 2 つ、読むのは止める signal
  だけ、PM 1654).** `attend()` は 1 つの関数で、引数も返り値も無く、下の 1・2 の順に走る。**呼ぶ所は 2 つ**:
  (L1) scheduler の loop の毎回の先頭、(L2) 猶予の loop の毎回の先頭 — どちらも 1 回呼び、その後に 50 ms の `time.sleep(POLL)`。
  **1 周の形**: `attend` → 待ち → loader の終わりの観測と解放 → 空いた枠への起動。`attend` は 1 周に 1 回、先頭だけにある。
  ほかの所 (set の導出、loader の起動、終わりの観測、解放、止める手順の SIGINT・SIGKILL・reap、報告、tmp の削除) は `attend` を
  呼ばない — その間に届いた止める signal は保留のまま、次の `attend` か終わり方の段 3 を待つ。draft 4.9・4.10 の静止点 S1・S2、引数
  `fds`、返り値 (止まっていた時間)、`_settle`・`_pend_tostop` は無い (目的は背景 + `TOSTOP` の述語で書き込みを覆うことと、停止の
  時間を猶予から除くことだけだった。follow-up、§11)。
  1. `pend = signal.sigpending() & HELD` — 保留の集合を 1 度読む (`HELD` と交わす: 継いだ mask の下で保留になっている、`HELD` に無い signal は見ない)。
  2. **止める signal**: `STOP_SIGNALS` の順 (SIGINT・SIGTERM・SIGHUP・SIGQUIT) に、`pend` にあるものを `signal.sigwait({s})` で 1 つ
     ずつ取る (保留を消す。消さないと同じ番号の 2 つ目が見えない)。取ったものを数え、最初の 1 つを「最初の止める signal」N として
     控える。`sigwait` が待たされることは無い: 保留の止める signal が消えるのは、届く (block しているので無い)・ほかの thread が
     取る (thread は無い)・disposition が SIG_IGN になる (driver は変えない) のどれかだけ。

  状態 (N と数) は plain な属性で、書くのは `attend` だけ、読むのは loop と終わり方だけ — どれも同じ 1 つの流れの中。
- **driver が止める signal を取ったら** (scheduler の loop が `attend` の後に N を見る): 新しい loader を起動しない → 起動した
  loader の group すべて (生きているもの・終わったもの、§4.3.1) に SIGINT → 猶予 (生きている loader が全部終わるか 5 s、
  driver-defined) の後、全 group に SIGKILL → 全 loader を reap → 報告 (終わった member の block を順に解放。走っていた member は
  途中の block の後に `FAIL <m>: interrupted (still running)`、始まっていない member は `FAIL <m>: interrupted (not started)`。
  どれも (root, member) の順) → `RED` → tmp を消す → **最初の止める signal で自分を終わらせる** (次の bullet、PM 1650 (1))。SIGINT を
  先に送るのは、member の中の後始末 (pin の `_launch` が scratch driver を止める経路、admission の `killpg`) を走らせるため。driver を
  終わらせるのは **最初に取った**止める signal (2 つ目は猶予を打ち切るだけ)。
  **猶予の打ち切りの条件 (draft 4.12、code review の IMP-1)**: 猶予の loop は毎回、先頭の `attend` の後に **`Stops.count >= 2`** (run の
  始めから `attend` が取った止める signal の数が 2 以上) を読み、真なら残りの猶予を待たずに SIGKILL に進む。条件は絶対の数で、
  猶予に入った時の数を控えて比べる形は取らない。よって打ち切りは猶予に入った経路に依らない:
  - **scheduler の loop で 1 つ目を取って入った時** (普通の中断): 猶予の `attend` が 2 つ目を取った周で打ち切る。
  - **例外の経路で入った時** (例: 端末の Ctrl-C が `tee` を止め、報告の `write` の `BrokenPipeError` が scheduler の loop の `attend` より
    前に上がる): 1 つ目はまだ保留にあり、猶予の最初の `attend` が取る。数は 1 なので打ち切らない — 1 つ目は N を決めるだけ。draft 4.11 の
    実装 (`6e02fed9`、猶予に入った時の数 `seen` を控えて `Stops.count > seen`) はここで猶予を即座に打ち切っていた。
  - **1 周の `attend` で違う番号の 2 つを取った時** (scheduler の loop でも猶予の loop でも): 数は 2 なので、猶予の最初の周 (または
    その周) で打ち切る。`seen` の形はこの時、猶予に入る前に取った 2 つを数えず、打ち切らなかった。
  - **正常な終わり方 (GREEN / RED) の猶予**の中で取った 1 つ目は N を決めるだけで打ち切らない (生きている loader が居ないので、猶予は
    どのみち即座に終わる)。
  打ち切りを読むのは猶予の loop だけで、`Stops.count` を書くのは `attend` だけ (下の「状態」)。Q33 が両方の経路を pin し、SM47 (打ち切り
  を消す)・SM48 (`seen` の形に戻す) を殺す (§6.2・§6.3)。
  **非主張 (保留は集合)**: 1 回の `attend` (50 ms の 1 周) の間に届いた同じ番号の signal は 1 つに畳まれ (A1。Ctrl-C を 50 ms の
  中で 2 回押しても猶予は打ち切られない。次の 1 回で打ち切る)、同じ 1 周の中に違う番号の止める signal が 2 つ届いた時、どちらが
  先かは見えないので `STOP_SIGNALS` の順で先のものを N にする (2 つを数えるので、猶予は上の条件で打ち切られる)。
- **終わり方 — 最初の止める signal での死 (PM 1650 (1)。draft 4.8 で段を置き直した).** 止める手順・報告・tmp の削除の後、driver は
  stdout と stderr を flush し (best-effort、下の「4 段を通らない終わり方」)、**終わり方の 4 段**を走らせる。4 段は終わり方のすべて (GREEN の 0、RED の 1、guard・自分の copy の
  失敗の 1、例外、中断) が通る 1 つの規則で、順は固定。disposition は触らない (止める signal は、継いだ SIG_IGN でなければ始めから
  SIG_DFL):
  1. `RLIMIT_CORE` の soft の上限を 0 にする — signal に依らず毎回 (この後の死がどの signal でも core file を残さない)。
  2. N があれば自分に N を送る (`os.kill(os.getpid(), N)`、**送り直しの 1 文**)。N は block されているので保留になる。
  3. unblock する: N があれば `signal.pthread_sigmask(signal.SIG_UNBLOCK, {N})` — N だけ。保留の N が既定の動作で届き、driver は
     この呼び出しから返らずに N で死ぬ (C1)。caller には「signal N による終わり」が見える (shell の `$?` は 128 + N、`Popen` の
     returncode は −N)。返った時だけ `128 + N` で exit する (fallback、PM 1650 (1))。N が無ければ
     `signal.pthread_sigmask(signal.SIG_UNBLOCK, HELD)` — `HELD` のすべて。`attend` に読まれないまま保留だった止める signal があれば、
     driver はここでその signal で死ぬ (C2)。
  4. 原因ごとの終わり方: GREEN の exit 0、RED と copy の失敗の exit 1、例外の exit 1 (下)。
  **終わり方が決まった後の止める signal (focused re-review 4 の IMP-A の窓) は構造で無い**: 止める signal は、段 3 より前に届けば
  保留で、段 3 の unblock が届かせる。段 3 の後に届けば block されていないので既定の動作で driver を終わらせる。「記録だけされて、
  run は exit 0 / 1 で普通に終わり、呼び出した script が続く」状態が在り得る所が無い — 記録という状態そのものが無い (Q30・SM39 が
  pin する)。core file は段 1 が先なので作られない。**「最初の止める signal」も窓を持たない**: N がある時に unblock するのは N だけ
  なので、N を取った後に届いた別の止める signal は保留のまま残り、driver は必ず N で死ぬ (draft 4.7 の「段 2 と送り直しの間に来た
  2 つ目の signal で死ぬ」非主張は無くなる)。
  **tree の形 (draft 4.11 で draft 4.8 の形に戻した)**: driver が自分に signal を送る文は 1 つ — **送り直し**
  `os.kill(os.getpid(), N)`。tree に `os.kill(os.getpid()` はちょうど 1 回現れ、§6 の差し替え (d2) の find はこの文。driver の
  `os.kill(` の呼び出しはこれだけで、`os.killpg` の相手は loader の group だけ (自分の group に送る文は無い)。終わり方に signal ごとの
  分岐は無い。SM28 と経路 (i)〜(iii) が送り直しそのものを走らせ、経路 (iv) は差し替えで見る (§6)。
  **4 段を通らない終わり方 (draft 4.9、MIN-6)** — 次の 3 つだけ: (1) **usage の誤り**: argv が `run ROOT` の形でない起動は、設定の
  文 1 より前に決まり、今の usage の `FAIL` 行と exit で終わる。signal は block されず既定のままで、作ったものは無い (loader の
  `load` は driver ではない)。(2) 文 1 より前の死 (上の「起動の窓」)。(3) SIGKILL (限界 (ii))。**最後の flush は best-effort**: 4 段の
  前の stdout・stderr の flush は、`None` の stream (閉じた fd 1・2 で起動された interpreter では `sys.stdout`・`sys.stderr` が `None`。
  draft 4.12、code review の nit 12) を飛ばし、`OSError` を握って進む (読み手が閉じた pipe の `BrokenPipeError` — `python-suites.sh | head`)。flush の
  失敗は 4 段を飛ばさない。報告の途中の `write` の `BrokenPipeError` は「例外で終わる run」(下) の経路 — 片付け → traceback を
  best-effort → 4 段 → exit 1 — を通る。読み手が閉じた pipe の下での exit の値は主張しない (interpreter 自身の終了時の flush が
  値を変え得る。CPython の振る舞いで、pin しない)。
  **止める signal は終わり方を何より先に決める (実装前の曖昧点 1・2)**: 止める signal が届いた run は、何がその run を終わらせても
  (止める手順、guard・自分の copy の失敗、例外) group を止め、全 loader を reap し、tmp を消した後に 4 段を走らせ、その signal で
  死ぬ (取っていれば段 2・3 の N、まだ保留なら段 3 の unblock)。**例外で終わる run**: 片付け (group を止め、reap し、tmp を消す) の
  後、driver は例外の traceback を自分で stderr に出して flush し (best-effort: 書けなくても握って進む)、4 段を走らせ、段 4 は
  exit 1。draft 4.7 の「止める signal を受けていなければ投げ直す」の分かれ目は無くす: 投げ直しは interpreter の traceback と exit 1
  で、caller に見えるものは同じ。分かれ目を残すと、段 3 で初めて届く保留の signal の時に traceback が出ない (投げ直す前に死ぬ)。
  理由: shell は、foreground の子が SIGINT による死で終わった時にだけ自分の script を止める。子が `exit(130)` で終わると、
  `python-suites.sh; next` の形の呼び出し側の script は続く (probe P2、delta 8 の designer、2026-12-08: `/bin/bash` 3.2.57 で
  `child; echo CONTINUED` は子の exit 130 で `CONTINUED` を出し、子が SIGINT を送り直すと bash 自身も SIGINT で死んだ)。4 つの signal に
  同じ規則を当てる (手順は signal に依らず 1 つ、*One issue, one way*)。
  残余 (production の側、verdict に無害): SIGQUIT の死では、macOS は `RLIMIT_CORE` が 0 でも ReportCrash の report
  (`~/Library/Logs/DiagnosticReports/python3.*.ips`) を書く (probe P4)。Linux で `core_pattern` が pipe (systemd-coredump) の時は 0 でも
  記録が残り得る。端末の Ctrl-\ は PR-a の後も foreground の group (python の driver と loader を含む) を SIGQUIT で終わらせていたので、
  利用者の側では増えない。pin の側は 1 つも作らない (§6 の「crash report を作らない」、PM の条件 (b))。
- **job control の停止 — SIGTSTP・SIGTTIN・SIGTTOU には応じない (draft 4.11、PM 1654。user の答え = 案 Y).** 3 つの停止 signal と
  SIGCONT は block せず、handler も入れず、disposition も変えない (既定の動作のまま)。loader が自分の session に移ったので、端末の
  Ctrl-Z (foreground の group への SIGTSTP) と、背景の job への SIGTTIN・SIGTTOU は driver の group にだけ届く。帰結:
  - **Ctrl-Z は driver だけを止め、loader は走り続ける。** 走っていた loader は終わるまで走る (止まっている driver は新しい loader を
    起動せず、終わった loader を観測も reap もしない)。`fg` / `bg` の SIGCONT で driver は止まっていた所から続きを走る (driver の制御の
    流れは変わらない — PR-a の後の driver も Ctrl-Z の既定の動作で止まっていた)。
  - **`stty tostop` の下の背景の driver は、端末に書く所で止まる** (kernel が driver の group に SIGTTOU を送る。block していないので
    PR-a の後と同じ形)。loader は端末に書かない (出力は file に捕獲される、§4.2) ので止まらない。
  - **止まっていた時間は猶予に数えられる。** 猶予の締め切りは `time.monotonic()` の値で、後から動かす文は無い。driver が猶予の間に
    止まり、再開した時に締め切りが過ぎていれば、直ちに SIGKILL へ進む。loader は止まっていないので、その間も SIGINT の後始末を
    続けている。
  - **止まっている間に届いた止める signal** は block しているので保留に残り、失われない。再開の後の最初の `attend` (loop の外なら
    終わり方の段 3) が取る。bash の `kill %1` (SIGTERM + SIGCONT) と、端末を閉じた時に kernel が送る SIGHUP + SIGCONT は、再開して
    から止める手順に入る。
  - **time 行**: member の time 行は loader の起動から、driver がその終わりを見るまでの wall で、driver が止まっていた時間を含み得る
    (driver-defined、§4.2 の要約と同じ扱いで verdict に入らない)。
  - **PR-a との差 (限界 (v))**: PR-a の後は bash・driver・loader が 1 つの group で一緒に止まり、一緒に再開していた。driver だけが
    止まるのは PR-a に無かった後退で、PM 1650 (2) は限界にせず直すと決めていた。draft 4.6〜4.10 はそれを同じ機構に載せた (loader の
    group に SIGSTOP → 自分が止まる → 再開で SIGCONT、背景 + `TOSTOP` の述語、SIGCONT の読み)。PM 1654 (user の答え) は、その決定を
    覆さずに置き場を後続の PR に移した: slot `#11-tools-test-job-control-parity` (§11)、種の memo は
    [job control parity](2026-12-tools-test-job-control-parity.md)。PR-b は差を限界として header に名指す (下の案文)。
  - **機構との整合**: 応じない signal に触らないだけなので、block・`attend`・終わり方のどれも変わらない。停止 signal は `HELD` に
    無いので、終わり方の段 3 の unblock にも現れない。driver は loader の group に SIGSTOP・SIGCONT を送らないので、「reap した PID の
    group に送らない」(§4.3.1) は止める手順の SIGINT・SIGKILL だけの規則のまま。`waitid` は `WEXITED` だけを見る。
- **IMP の類と新しい機構 (draft 4.8、PM 1651)** — 5 回の焦点を絞った再 review が挙げた IMP の類ごとに、構造で無くなるかどうか:

  | 類 | draft 4.7 までの形で起きた理由 | draft 4.8 | 理由 |
  |---|---|---|---|
  | (a) 入れ子の Python handler (handler の途中で別の handler が走り、flag と記録の順が崩れる) | Python の handler は任意の bytecode の境で、handler の中でも走る | **無くなる** | driver の process に Python の handler が無い。応じるのは main の流れの `attend` だけ |
  | (b) flag を下ろす文と記録を読む文の順 | 「記録だけ」の区間の終わりで、2 つの文の間に handler が走る | **無くなる** | flag も記録も無い。「まだ応じていない signal」は kernel の保留の集合で、読むのは `attend` の 1 文 |
  | (c) 終わり方が決まった後・exit の前の止める signal が記録だけされる | 終わり方の読みの後は記録を見る者が居ない | **無くなる** | 段 3 の前は保留で段 3 の unblock が届かせ、段 3 の後は既定の動作。Q30・SM39 が pin |
  | (d) CPython の `signal.signal()` が disposition の切り替えの間に届いた signal を捨てる (`Signal %i ignored due to race condition`) | handler ↔ SIG_DFL を run の間に何度も切り替えた (job control の応じ方、終わり方の段 2) | **無くなる** | 捨てられるのは「C の handler が受け、Python の handler が走る前に disposition が変わった」signal。`HELD` は block されていて C の handler が走らない。disposition を変えるのは設定の文 2 の 1 回だけ (probe (D): 0 / 328,367) |
  | (e) main が `killpg`・reap の途中に handler が応じる (reap 済みの PID の group に送る) | handler は reap の `waitpid` と集合から外す文の間にも走る | **無くなる** | 応じ方は `attend` の中だけで、`attend` は reap の間に呼ばれない |
  | (f) `stty tostop` の下の handler の書き込みと `write` の再試行の繰り返し (PEP 475) | SIGTTOU が handler に届き、CPython が同じ `write` を再試行する | **無くなる** | handler が無い。SIGTTOU は block もしない既定の動作で、背景の driver は書き込みの所で止まる (PR-a の後と同じ。loader は止まらない — 限界 (v)) |
  | (g) 猶予の締め切りのずらしと loop の読みの競合 | ずらすのは handler、読むのは loop | **無くなる** | 締め切りをずらす文が無い (止まっていた時間は猶予に数える、限界 (v))。締め切りを読むのは猶予の loop だけ |
  | (h) loader の起動の区間 (fork した loader がまだ `loaders` に無い時に handler が応じる) | handler は `Popen` と `loaders.append` の間にも走る | **無くなる** | その間に `attend` は呼ばれない。**代わりに義務が 1 つ増える**: 子に継がれる mask を戻す (`_restore_mask`、Q29・SM38) |
  | (i) N を記録した後に来た別の止める signal で死ぬ (draft 4.7 の非主張) | 段 2 が 4 つすべてを SIG_DFL に戻した | **無くなる** | N がある時に unblock するのは N だけ |

  **無くならないもの (名指し)**:
  - **応じるまでの遅れ**: signal が効くのは次の `attend` で、届いた瞬間ではない。loop の中では 50 ms + 1 周の仕事。loop の外
    (最初の `attend` の前の set の導出、止める手順の reap、報告、tmp の削除) では、その段が終わるまで保留。driver の 1 歩が返らない
    時 (読み手の止まった pipe への報告の `write`、返らない `git`) は、その間どの止める signal にも応じない — 残る手段は SIGKILL
    (限界 (ii))。draft 4.7 と同じ (handler は記録するだけで、応じるのは loop だった)。
  - **保留は集合**: 上の「非主張 (保留は集合)」。同じ番号の 2 つは 1 周の中で畳まれ、違う番号の 2 つの順は 1 周の中では見えない。
  - **起動の窓**: 文 1 の前の signal は既定の動作。残すものが無いことは作る順で閉じてある (上)。
  - **job control**: driver だけが止まり、loader は走り続ける — 限界 (v)、follow-up の slot。
  - **Linux で probe していない kernel の規則** (macOS は probe (C1)・(C2)・(E7) で確かめた): 保留の止める signal の unblock での死
    (N だけの時と `HELD` のすべての時)、同時に unblock した 2 つの保留の届く順 (§12 の 19 が実装の最初に確かめる。成り立たない
    platform があれば機構を混ぜずに plan に戻る)。
- **限界 (stated)**: (i) loader の group を離れた子孫 (自分で `start_new_session` / `setsid` した process) には driver の signal (止める
  手順の SIGINT・SIGKILL) は届かない。止まるのは、その親が SIGINT で後始末をした時だけ。
  admission は自分の hook の子を `start_new_session` で起動して自分で `killpg` している (`git grep -n 'start_new_session\|killpg' --
  .claude/tools/githooks/test_githooks_admission.py`)。(ii) driver への SIGKILL は block も保留も通らない: loader と tmp が残る (今も
  bash への SIGKILL で同じ)。(iii) driver への SIGSTOP (block できない signal) は driver だけを止める。(iv) 欠番 — draft 4.9・4.10 の
  「`stty tostop` の残り」で、述語とともに follow-up に移った (番号は再利用しない)。(v) **job control は loader に渡らない (draft 4.11、
  PM 1654。slot `#11-tools-test-job-control-parity` の PR が直すまでの限界)**: SIGTSTP (Ctrl-Z)・SIGTTIN・SIGTTOU は既定の動作で
  driver だけを止め、loader は終わるまで走り続ける。`stty tostop` の下の背景の driver は端末への書き込みの所で止まるが、止まるのは
  driver だけ。driver が止まっていた時間は猶予に数えられる。止まっている間の止める signal は保留に残り、再開の後に応じる。(i)〜(iii) と
  違い、PR-a の後は group ごと止まっていたので PR-a に無かった差 (上の「job control の停止」)。(vi) **driver の SIGINT が member に
  届かない 2 つの場合 (draft 4.12、code review の nit 4)**: 無視を継いだ loader が `load` の `signal.signal` の文の前に受けた SIGINT
  (kernel が捨てる) と、caller が SIGINT を block して起動した run (loader は継いだ mask のままで、SIGINT は保留に残る)。どちらの member も
  後始末を走らせず、猶予の後の SIGKILL で止まる。(vii) **loader が `KeyboardInterrupt` で走らせる後始末は、その時の test の
  `doCleanups()` だけ (draft 4.12、code review の nit 8)**: `tearDown`、class の後始末 (`tearDownClass`・`doClassCleanups`)、module の
  後始末 (`tearDownModule`・`doModuleCleanups`) は走らない。それらに後始末を置いた member は、中断で残す物を自分で持つ (猶予の後の
  SIGKILL は loader の group だけを止める)。起動の窓は限界ではない (上の「起動の窓」で構造的に閉じた)。同じ `attend()` で取った 2 つの止める signal も絶対の数 (2 以上) で数えるので、猶予は 0 になる — それでも WNOWAIT で固定した group への止める手順は走るので、loader は残らない (PM 1657)。

header の新しい小節の案文:

```text
# ----------------------------------------------------------------------------
# INTERRUPTION
#
# The last step of this script is `exec`: from then on the process the caller
# launched IS the Python driver. The driver's first act is to block the signals
# it answers -- SIGINT, SIGTERM, SIGHUP and SIGQUIT (the stop signals) -- and
# it installs no handler: a blocked signal stays pending, and the driver reads
# the pending ones at one place, once per pass of its loop, and answers them
# there. Only then does it make the temporary directory, and it is the one to
# remove it: a stop signal before the block ends a driver that has made nothing
# and started nothing. A stop signal that was ignored when the driver started
# is left unblocked and ignored, so it is never pending and never answered; the
# loaders ignore it too, except SIGINT, whose handler a loader puts back as
# it starts its member: it is the signal the driver stops a loader with. Each
# loader starts with the signal mask the driver itself was started with, in its
# own session, and the driver sees a loader's exit without reaping it until the
# end, so a group ID it signals is never reused. On a stop signal the driver
# starts no further loader, sends SIGINT to the process group of every loader
# it started (by the PID it started), waits a grace period for the live ones to
# exit (once a second stop signal has been taken, by whatever path the driver
# came to the grace, the grace ends), sends SIGKILL to all those groups,
# reaps them all, and prints the report in (root, member) order: a finished
# member as usual, an unfinished one by name -- `interrupted (still running)`
# after its output so far, or `interrupted (not started)`. It then removes the
# temporary directory and ends itself by the first stop signal, at its default
# action and without a core file, so a calling script stops too (128 + the
# signal number only if that returns). A run that ends otherwise stops the
# groups the same way first. Every ending turns core files off and unblocks
# the stop signals before it exits, so a stop signal that arrives at any point
# up to the exit ends the run by a stop signal: none is left pending and
# unanswered. The directory is never removed while a loader is alive. A stop
# signal is answered at the loop's next pass, not at the instant it arrives.
# THE STATED LIMIT: a descendant that left its loader's process group gets
# none of these signals and is stopped only by its own parent's cleanup;
# SIGKILL to the driver leaves loaders and the directory behind, and SIGSTOP
# to it stops the driver alone. Job control is not passed on to the loaders
# yet (#11-tools-test-job-control-parity): Ctrl-Z (SIGTSTP), SIGTTIN and
# SIGTTOU are not blocked, so they stop the driver alone at their default
# action, and the loaders, each in its own session, keep running until they
# end -- before parallel members the whole group stopped together. Under
# `stty tostop` a background driver stops when it writes to the terminal, as
# before, but its loaders run on. Time the driver spends stopped counts
# against the grace period. A stop signal that arrives while it is stopped
# stays pending and is answered once it is continued. A SIGINT reaches no
# member when it comes before the loader has put the handler back under an
# inherited ignored SIGINT, or when the caller started the run with SIGINT
# blocked (the loaders keep that mask); such a member is stopped only by the
# SIGKILL after the grace. On SIGINT a loader runs only the current test's
# cleanups (doCleanups): tearDown and the class and module cleanups are not
# run.
```

### §4.3.1 終わった loader の group と PGID の再利用 (PM 1645)

**欠陥 (`/code-review` max、`dcdad7fa`)**: draft 4.3 の手順は「生きている各 loader の group」を止め、J5 の「起動した loader の
group をすべて」と食い違っていた。終わった member が自分の group に残した子 (例: 待たずに抜けた子) は中断でも正常な終わりでも
止まらない。また、reap 済みの leader の PID を PGID として signal すると、その ID が別の group に再利用されていれば無関係の
group に届く (review の finding 4)。

**lens — 終わった loader の group をどう安全に止めるか** (案 (A): leader を終わりの手順まで reap しない、(B): 終わりを見たら
すぐ reap し、`killpg(pgid, 0)` で残りのある group を記録して終わりに signal、消えて再利用される窓は STATED LIMIT に):

- *Security by structure* → (A)。zombie の leader は group の一員なので、その PGID は reap まで再利用されない (POSIX: process
  group の寿命の間その ID は再利用されない)。(B) は記録した group の子孫が全部終わった時点で ID が空き、終わりの SIGKILL まで
  の窓が run の長さだけ開く (probe し直しても再利用された group を「在る」と読む)。構造で閉じるものを review の慣行と limit に回さない。
- *Concurrency by ownership* → (A)。driver は reap するまで ID を所有し、所有を手放す (reap) のは signal を全部送った後の 1 か所。
- *One issue, one way* → (A)。「生きている group」と「残りのある group」の 2 つの集合と probe の段が無くなり、止める対象は
  「起動した loader の group すべて」1 つになる。
- *Ideal over pragmatic* → (A)。窓を limit に書く (B) は現実解。

全行が (A)。PM 1645 が示した (B) の残余 (猶予の間に子孫が全部終わると ID が空く) も (A) では起きない (leader の zombie が残る)。
よって STATED LIMIT に足すものは無い。

**決定 (A)**:

- driver は loader の終わりを reap せずに見る (`os.waitid(P_PID, pid, WEXITED | WNOHANG | WNOWAIT)` を pid ごとに)。見る間隔は
  driver は `run` の冒頭で SIGCHLD を SIG_DFL に戻す (起動時に SIG_IGN を継ぐと子が自動で reap され、zombie が PGID を押さえる前提が崩れるため。draft 4.5 の re-review)。終わりの観測は
  **50 ms の poll** (draft 4.5、MIN-6。draft 4.4 は SIGCHLD の wakeup と書いたが実装は poll で、意図して残す。draft 4.8: signal は block されていて
  待ちを中断せず、macOS には timeout 付きの `sigtimedwait` が無いので (§4.3 の probe)、loop の 1 周が `attend` と終わりの観測の両方の間隔になる。
  blocking の `waitpid` や `sigwait` で片方を待つ形は、もう片方を待たせる)。
  Q16 はこの間隔に依らない (§6.2、IMP-2)。終わりを見た時点で枠を空け (J は生きている loader の数、§2 J3 × J5)、結果を読み、
  解放の規則 (§4.2) に従う。**止める手順の前に reap する呼び出しをしない**: `Popen.poll` / `Popen.wait` / `Popen.send_signal`
  (3.9 から送る前に `poll` を呼ぶ) はどれも reap し得るので使わず、終わりは `os.waitid` (`WNOWAIT`)、signal は `os.killpg` で送る
  (reap は止める手順の最後の 1 か所)。
- **zombie の数 (MIN-5)**: zombie は run の終わりまで残る。外側の driver で高々 23 (set の大きさ)、各 scratch driver で高々 S = 7
  (§4.4)。同時に在り得る scratch driver は §4.4 の 5 + 1 (G7) なので、**zombie ≤ 23 + 5 × 7 + 7 = 65**、process の総数 (zombie と
  生きている driver・loader) は 1 + 23 + 6 × (1 + 7) = 72 以下 (§4.4 の式の `min(J, S)` は生きている loader の数で、zombie を含めると
  S)。zombie は `RLIMIT_NPROC` (macOS は `kern.maxprocperuid`) に数えられる。この machine (macOS) の値は 5333 (`sysctl`、
  2026-12-08) で、72 はその 2 桁下。
- 止める手順 (中断でも GREEN / RED でも同じ 1 つ): 起動した各 loader の group に SIGINT → 猶予 (生きている loader が全部終わるか
  5 s。取った止める signal の数が 2 以上になった周で打ち切り、猶予に入った経路に依らない、§4.3 の draft 4.12) → 全 group に SIGKILL → 全 loader を reap → tmp を消す。正常な終わり方では生きている loader が
  居ないので、猶予は即座に終わる (終わった member の子は SIGINT の直後に SIGKILL を受ける。終わった member の後始末は member の
  側の責任で、driver はその子の終わりを poll せずには見られない)。
- **`ESRCH` と `EPERM` を無視する (draft 4.5、IMP-1)**: 記録した group への `killpg` は、macOS では group に zombie (leader) しか
  居ない時 `EPERM` を返す (signal 0・SIGINT・SIGKILL のどれも。zombie の leader と生きている子が居る group には成功する。reviewer
  の probe、Python 3.15.2)。Linux は 0 を返す (未 probe)。`EPERM` にここで他の意味は無い: `WNOWAIT` の下ではその PGID は driver
  自身の未 reap の子の PID で、別の group (他の user のものを含む) に再利用されていないので、「無関係の group に送ろうとした」の
  読みは起きない。残る読みは「その group に driver が signal を送れる生きた member が居ない」だけで、driver にできることは無い
  (credential を変えた子孫は member の性質で、§4.3 の限界 (i) と同じく driver の外)。**猶予の終わりの判定**は `killpg(pgid, 0)` の
  probe ではなく各 leader の `waitid` (`WNOWAIT`) で、zombie の leader は「終わった」と読まれる (probe の結果が macOS の `EPERM`
  と Linux の 0 で割れても判定は変わらない)。
- **Q16 への影響**: `b` の pid の消滅を待つ形 (`kill(pid, 0)`) は `b` の zombie が run の終わりまで残るので使えない。draft 4.4 の
  「`b` の終了の印」も driver が見る終わりの順を決めない (`b` は印の後も interpreter の後始末で生き、50 ms の poll の 1 回で `a` と
  `b` の両方の終わりを拾うと順は走査の順になる。IMP-2)。よって Q16 は member `c` の**開始**の印を待つ形にする (§6.2、draft 4.5)。

### §4.4 入れ子の driver と fan-out

pin の member (`scripts/test_python_suites_{driver,regime,member}.py` と新しい `sched`・`interrupt`) は scratch repository で driver を
起動する。入れ子の driver も同じ規則で J を決める (上書きは継がない、§4.1)。入れ子の幅は `min(既定 J, scratch の set)`。

- **上限**: 外側の J 個の loader のうち、driver を起動する pin member は同時に高々 5 本 (`278a6d62` で scratch driver を起動する
  のは driver・regime・member の 3 本。`test_python_suites_ci.py` は起動しない。この PR が sched・interrupt を足す)。各々が 1 度に起動する scratch driver
  は 1 つ (pin の test は member の中で直列)。よって driver と loader の数は
  1 (外側の driver) + J (外側の loader) + 5 × (1 + min(J, S)) (scratch driver とその loader) + (1 + min(J, S)) (G7 の
  入れ子の 1 段の driver とその loader) で抑えられる。member と scratch の member が自分で起動する子 (probe など) は
  member の性質で、この式に入れない。
  S は scratch の set の最大で、**7** (G7。umbrella §9 FQ3 で確かめた。2026-12-07 の pin の dict literal の AST 走査。PR-a が足した
  `test_python_suites_member.py` の scratch の set は最大 3 (Q18) で、7 を変えない)。Q15 の 3 member、Q19 の 4 member と並べる (どれも 7 を越えない)。
- **`_launch` の中断経路**: 今は例外で scratch driver の group に SIGKILL を送る。この PR の後は scratch driver の loader が
  別の session にいるので、SIGKILL では loader が残る。よって `_launch` は SIGINT → 待ち (driver の猶予 + 余裕) →
  SIGKILL の順にする (§4.3 と同じ順)。G9 の accounting (全 launch が `_launch` を通る) は変えない。
  - **pin 自身が中断された時は、scratch driver に SIGTERM を送って待たない (draft 4.12、code review の nit 5。code-review-high の fix で
    SIGKILL から置き直した)**: 外側の driver が pin の loader に送る SIGINT は、pin の中で `KeyboardInterrupt` として `_launch` を抜ける。
    その時 `_launch` は SIGINT → 猶予 + 余裕 (7.5 s) の経路を通らず、scratch driver の **PID** に SIGTERM を送り、待たずに
    `KeyboardInterrupt` を投げ直す。理由: scratch driver の group への SIGKILL は scratch driver を殺すが、loader (それぞれ自分の session) は
    止めない — 止める手順を走らせる者がいなくなり、loader が孤児として残る。SIGTERM はどの scene の経路でも `HELD` にある (経路 (iv) が
    無視するのは SIGINT と SIGHUP だけで、launcher は `ignore=()`) ので、scratch driver は自分の通常の止める手順で自分の loader を止める (scene の launcher を通らない sched・member・driver の pin の素の run では、pin が継いだ disposition のまま。孤児は生まない)。送るのは `proc.send_signal` (reap 済みなら送らない)。
    scratch driver は自分の session にいるので、外側の SIGKILL は届かず、手順は外側の猶予の後も走り切る。記録した group への run ごとの
    SIGKILL (下の「scratch の loader の後始末」、`RecordedGroups` の `finally`) はそのまま残る。判定は例外の型 (`KeyboardInterrupt`) で、
    印は要らない。pin しない: 確かめには外側の driver が pin を中断する 2 段の入れ子の run が要り、守る性質は後始末で verdict ではない
    (§12 の 21 が tree で確かめる)。
  - **signal を送る前に red が決まった run は、猶予を待たずに片付ける (draft 4.10、PM 1653 (5) の case 4)**: callback が、pin が
    scratch driver に signal を 1 つも送らないうちに `AssertionError` で抜けた時、`_launch` は SIGINT → 猶予の待ちを通らず、scratch
    driver の group に直ちに SIGKILL を送って reap する。その時の driver は止める手順に入っておらず、loader は走ったままなので、
    猶予 (5 s + 余裕) は何も待っていない — SM23 の run では、SIGINT を継いで無視する driver を 7.5〜8 s 待ち切っていた (§8.1)。
    SIGKILL された driver が残すもの (限界 (ii)) は今ある 2 つの後始末が拾う: loader とその子は、pin が記録した group への run ごとの
    SIGKILL (下の「scratch の loader の後始末」)、tmp は scene の `TMPDIR` の下 (下の「interrupt の scene の `TMPDIR`」)。**条件は run の
    性質で、変異の id の一覧ではない**: 「signal を送る前」は scene の builder が知っている (pid の file を待って記録した後、最初の
    signal を送るまでの assert の列を 1 つの区間として印を付ける。形は実装が選ぶ)。pin 本体の同じ区間の assert が落ちた時も同じに
    片付く。**その区間の assert は pid の file を記録した後に置く** (記録の前に SIGKILL すると、記録していない loader が自分の上限
    まで残る)。**待って記録する pid の file は `b`・`c` のものと、`a` が残した子 (Q26) のものの 3 つ** (draft 4.11): `a` の子の
    interpreter の起動が `c` の pid の file より遅れると、即時の SIGKILL の時点で `a` の group が記録に無く、その子が自分の上限まで
    残るので、pin は 3 つすべてができるのを H まで待って記録してから、この区間に入る。記録の後に起動される loader は無い (`b`・`c` が
    枠を持つ間 `d` は始まらず、枠を空ける印はこの tree に無い) ので、即時の SIGKILL の後に残る loader はどれも記録済み。
    この区間で red になる変異の run (導いた一覧、§6.3): SM13 (Q22 (1))、SM23・SM25 ((d1))、SM38 ((m1))。kill の判定 (理由の引数) は
    変えない。**猶予と H_m の値は変えない**。SIGINT → 猶予 → SIGKILL の経路は、signal を送った後に red になって driver が残る run
    (SM17) と pin 本体の後の区間の失敗が今までどおり通る。
- **Q19 の scene の起動の形 (draft 4.11 で `_launch` の既定に戻した)**: Q19 の scene は scratch run を `_launch` の既定の形 (新しい
  session、今の tree の `start_new_session=True`) で起動する。draft 4.6〜4.10 の「pin の session の中の新しい process group
  (`process_group=0`)」は、Q28 の停止を起こすためだけの形だった (新しい session の group は orphaned で、driver への停止を kernel が
  捨てる) ので、Q28 とともに follow-up に移した — `_launch` の起動の形は 1 つのまま (*One issue, one way*)。group への signal (経路 (i) の
  SIGINT、`_launch` の中断経路、timeout) は今のまま scratch driver の group に届く。scratch の launcher は 4 つの止める signal を
  SIG_DFL に戻す (pin の側で無視されていても、scene の結果を決めないため。経路 (iv) だけは SIGINT・SIGHUP を SIG_IGN にして起動する、
  §6.2 の Q25)。launcher は mask を `signal.pthread_sigmask(signal.SIG_SETMASK, …)` でちょうど決める (draft 4.9、MIN-5): 経路 (i) は
  `{SIGUSR1}` ちょうど (SIGUSR1 は driver が扱わない signal。Q29)、ほかは空の集合。scene の結果は pin の mask に依らず、Q29 の
  「loader の mask は SIGUSR1 ちょうど」は launcher が置いた値との一致になる — loader の mask が「空」ではなく「driver が継いだ mask」で
  あることを見る (§6.2)。
- **launcher の `RLIMIT_CORE` (draft 4.7、IMP-1)**: launcher (`NO_CORE_IGNORING`、fixtures) は今どの run でも `RLIMIT_CORE` の soft を
  0 にする。そのままでは経路 (iv) の差し替え (d2) の「終わり方の段 1 で driver が soft を 0 にした」(§4.3) が空振りになる (driver が何もしなくても
  0)。よって **経路 (iv) の scene だけ、launcher は soft を 1 にする** (hard は継いだまま。ほかの scene は 0 のまま)。値の選択: 1 は
  (a) 0 でないので driver の `setrlimit` の有無を (d2) の印が区別でき、(b) core file の最小の大きさより小さいので、仮に core を書く死が
  起きても core file は作られない。継いだ値 (0 でなければそのまま) は取らない: GitHub の runner と多くの shell の既定の soft は 0 で、
  そこでは確かめが再び空振りになり、unlimited を継げば core file を書き得る。経路 (iv) では (d2) が本物の自分への送り直しを
  `os._exit` に置き換えるので、正しい driver でも変異 SM37 でも core を書く signal での死は起きない (1 は二重の備え)。hard が 0 の
  環境では 1 を置けないので、scene は red で hard の値を名指す (skip して空振りの緑にしない)。確かめるのは pin の側で、経路 (iv) の
  scratch run を launch する前に `resource.getrlimit(resource.RLIMIT_CORE)` の hard を読み、0 ならその値を名指して red にする
  (launcher は継いだ hard をそのまま持つので、pin の値と同じ)。launcher の中では確かめない (launcher は soft を置くだけ。実装前の
  曖昧点 3)。この machine (macOS、Python 3.15.2) の
  hard は unlimited で、soft を 1 と 0 に置けることを確かめた (2026-12-08、draft 4.7 の designer、`setrlimit` だけの probe)。
- **scratch の loader の後始末 (draft 4.1、IMP-B。draft 4.3、MIN-a・MIN-b)**: `_launch` が止めるのは scratch driver の group だけで、
  scratch の loader は別の session にいる。正しい driver では loader は driver が reap するが、変異の run (SM9 は loader を止めない、
  SM17 は `b` が SIGINT を無視する子を `wait` したまま残る、SM13 は bash だけが終わる) と、pin の assert が途中で落ちた run では、
  loader とその子が残り、local の `mise run ci` のたびに溜まる。よって **scratch run を起動する sched・interrupt の pin は、scratch の
  member が書く pid の file (`os.getpid()` と `os.getpgrp()` の組、§6 の書き方) を記録し、scene の run ごとに (`finally` で、assert の
  失敗でも) 記録した各 group に `os.killpg(pgid, SIGKILL)` を送る** (`ProcessLookupError` と `PermissionError` は無視。`PermissionError` は macOS で zombie だけが残った group を表す — §4.3.1)。test の終わりだけにしないのは、
  1 つの kill の test が scene を何度も回す時 (変異ごと) に前の run の残り (SM9 の `b`・`c`、SM17 の `b` と子) が後の run と同時に
  生きて、上の process の上限を越えるため。run ごとの後始末で、残りは高々その run の分になる。止める対象は pin が記録した ID
  だけで、名前の pattern で探さない (user の global 規則: kill は PID で)。loader の親は scratch driver なので pin は loader を
  `waitpid` できない — SIGKILL の後の孤児は init が reap する。
  - **interrupt の scene の `TMPDIR`**: interrupt の各 scene は scratch の driver の `TMPDIR` を test の `tmpdir` の下 (scratch の作業ツリーの外) の directory に向ける。殺された driver が残す tmp も pin の `tmpdir` の後始末で消える (draft 4.5、MIN-9)。
  - **ID の再利用 (MIN-a)**: sched の pin には「居なくなった」を見る段が無いので、記録を test の終わりまで持つと再利用の窓は test
    の終わりまで続く。よって pin は各 `_launch` が返った直後に、記録した各 group に `os.killpg(pgid, 0)` を送り、
    `ProcessLookupError` か `PermissionError` のもの (居ない group、または zombie だけの group — §4.3.1) を記録から外す (Q19 (4) などで居なくなったのを見た group も外す)。記録に残るのは
    まだ生きている group (変異の run の残り) だけで、生きている group の ID は再利用されない。残る範囲 (stated): その確かめで
    生きていた group が、同じ run の後始末までの間に居なくなり、その ID が再利用されること (窓は 1 つの scene の run の残りの
    assert の間で、test の終わりまでではない)。`b` の子は `b` の group にいるので `b` の pgid で止まる。group を離れる子は
    scratch の member に作らせない。
- **来ない印の待ちの上限 (draft 4.1。draft 4.3、MIN-c)**: Q19 の `b`・`c` のように「来ない印」を待つ scratch の member は、その scene の
  cap の 2 倍を自分の上限にする (正しい driver では signal で終わるので尽きない)。2 倍にするのは、pin が「pid が居なくなる」を
  cap まで待つ間に member が自分の上限で終わって居なくなり、止めない形の変異が Q19 (4) を生き残るのを防ぐため (SM9 は Q19 (3)
  で先に殺されるので、この上限に依らない、§6.3)。**経路 (ii) の SIGINT を無視する子も、cap の 2 倍で自分から終わる**。よって
  その子を `wait` する `b` の待ちも尽きる。正しい driver では猶予の後の SIGKILL が先に来るので尽きない。SM17 の run (cap = H_m)
  では `_launch` の H_m が子の上限 (2 × H_m) より先に尽きるので、kill は変わらない。これらの上限は、後始末が走らなかった時
  (pin の process への SIGKILL) に loader とその子が残り続けないための backstop を兼ねる。他の上限は足さない。

### §4.5 共有資源の census (J6 の入力)

同時に走る 2 つの member が同じ資源に書くと並列で壊れる。今の member の census (下の一覧) は header に書かない (member の
性質で、member が増減すると古くなる。§2 の J6 × J7)。set に入る全 member に掛かる契約 (下の (a)) は header に書く。scout の census (F1、2026-12-07、origin/main `7936eafd`):

- **固定の path への書き込み**: 0 件。member の書き込みはすべて `tempfile` / `mkdtemp` の下。
- **port**: すべて `bind((host, 0))` (kernel が選ぶ)。固定の port は 0 件。
- **読むだけの machine 状態への依存** (2 つ): `scripts/test_python_pin.py` は `MISE_STATE_DIR` か `~/.local/state/mise` を
  読み、`.claude/tools/test_ecs_mission_ratchet.py` は `~/.claude/hooks/ecs-mission-guard.py` を読む。読むだけなので並列で
  競合しない。この PR は変えない。
- **読み残し**: 0 件。`.claude/tools/_webref/test_refresh.py` と `.claude/tools/_webref/test_inventory_diff.py` は umbrella §9 FQ1 で閉じた (固定の path も port も 0 件)。
  PR-a が足した `scripts/test_python_suites_member.py` は draft 3 で読んだ: 書き込みは `self.tmpdir(...)` (`mkdtemp`) と
  scratch run の `XDG_CACHE_HOME` の下だけ、bind は `0` か scratch driver が保持する port (kernel が選ぶ) だけ。census は
  `e3c05334` の 21 member の全体に及ぶ (#916 は member を変えていない。`278a6d62` でも 21 本)。

census は読んだ結果で、走らせた結果ではない。走らせた確認は §8.2 の R1〜R3。以後に足される member が固定の path に書けば、
それは member の欠陥で、R の形の測定か `tools` の flake として現れる (§13)。

**後から足す member に求めること (J6、architect r1 の注 (3))**: この PR の後、set に入る member は次を満たす。置き場は項目
ごとに分ける (review の慣行だけに置かない。(a) は header、(b) は `ci.yml` の comment、(c) は構造):
- (a) 書き込みは `tempfile` / `mkdtemp` の下だけにし、port は `bind((host, 0))` にする。固定の path、固定の port、固定名の lock は使わない。
  **置き場**: header の THE PROCEDURE の step 4 (§4.1 の案文) に、set に入る member の契約として 1 文足す (draft 4 の driver の
  決定)。J6 × J7 が header から外したのは wall-clock の待ちを持つ member の census (今の member の性質の一覧で、member が
  増減すると古くなる) であって、set に入る全 member に掛かる規則ではない。規則は THE PROCEDURE (one way for a suite to
  enter) の領分で、member の作者が入口として読む場所でもある。文言は §4.1 の案文 (step 4 の「A member writes only under its own
  tempfile directory …」の 1 文)。
- (b) wall-clock の待ち (`timeout=`、`time.sleep`、readiness loop) を持つなら、その上限は「既定の J 本の member と nextest が同時に走る」負荷の下でも足りる値にする。その member の PR は、自分の final head で R2 の形 (nextest と同時) を 1 回回し、その time 行を PR に書く。
  **置き場**: `ci.yml` の `tools` job の comment。既存の規則「a PR that adds suite cost re-derives `timeout-minutes` in the same PR
  from its own run of this job」を、この PR が同じ comment を編集する時に延ばす (§4.6): 「a member with a wall-clock wait also
  records, from its PR's final head, one run of the driver beside nextest and the member's time line」の形 (文言は実装が書く)。
- (c) 前の member の process 内の状態に頼らない。PR-a の後は別の interpreter なので頼れず、頼った member は順にも J にも
  依らず red になる (J1 の構造が強制する。揺れにならない)。慣行としての置き場は要らない。

### §4.6 記録の更新

- **header** (`scripts/python-suites.sh`): step 4 (§4.1 の案文、§4.5 の (a) の member の契約の 1 文を含む)、INTERRUPTION の小節 (§4.3 の案文)、pins の段落の file 名に
  `sched`・`interrupt` を足す (どちらも pin file、draft 4.2)、冒頭の「The Python half …」の段落の 2 文目を「scripts/python_suites_driver.py and the offline guard is
  scripts/python_suites_guard.py. The bash part ends by `exec`-ing the driver, which blocks the signals it answers first and then makes
  the temporary directory, copies itself and the guard into it (a missing one stops the run) and owns it (INTERRUPTION below). They
  need …」の形にする (draft 4.6、§4.3)。bash 部の `mktemp -d` / `mkdir` / 2 つの `cp` は driver に移り (driver の file の有無の確かめは
  bash に残る、G16)、最後の行は `exec python3 -I "$root/scripts/python_suites_driver.py" run "$root"` (§4.3)。
- **driver の file** (`scripts/python_suites_driver.py`、draft 4.6): 先頭の comment を `# The python-suites driver.
  scripts/python-suites.sh exec's this file; it copies itself to driver/python_suites.py in the temporary directory it makes, and each
  loader runs that copy.` に、`main` の usage を `run ROOT` に直す。`STOP_SIGNALS` の上の comment (今は「Its handlers go in first …」) を
  §4.3 の機構に書き直す (draft 4.8): 「The driver blocks STOP_SIGNALS first and installs no handler; attend() reads
  the pending ones (header INTERRUPTION). A stop signal that was ignored at start is left unblocked and ignored.」の形 (文言は実装が書く)。`_Stop` と
  `_on_stop_signal` は消え、状態は `attend` だけが書く属性になる。`run` の `except subprocess.CalledProcessError` の枝も消える (§4.3 の
  「driver の同期の helper」)。`run` の docstring の `a stop signal makes
  the exit 128 + the first one's number` は `a stop signal ends the driver by that signal (128 + its number only if re-sending it
  returns)` に。`run` の冒頭の `linecache` の保持 (driver の source が tmp にあった時の理由) は、driver が tracked file から走るので
  消す (dead code)。
- **A-iii memo**: 改訂注記の形 (「(amended 2026-12-XX by #<n>, tools-test PR-b)」) で、§4.2 の step 4 と §6 の pin の file 数
  (P6 の行と Lines の段落は 2 本 — `sched`・`interrupt` — を名指す。draft 4.11 で plan の commit が 3 本から戻した)。
- **`scripts/python_suites_fixtures.py`**: docstring の pin file 名、`PIN_FILES` に `scripts/test_python_suites_sched.py`・
  `scripts/test_python_suites_interrupt.py` (draft 4.2)、`_launch` の中断経路 (§4.4。
  signal を送る前に red が決まった run の即時の片付けを含む)。pin file が共に使うもの — cap を引数に取る scene の
  hang の変換 (`hung: <待ちの名前> after <cap> s`、§6)、記録した group の scene の run ごとの SIGKILL と `_launch` の後の居ない group の除外 (§4.4)、pid と印の file の
  一時名 + `os.replace` の書き方 (§6) — はここに 1 つ置き、pin file に複製しない (draft 4.2。形は実装が選ぶ)。P6 の helper の対照の集合と
  header の pins の段落の helper module の名前は変えない (fixtures と readers の 2 つ)。
- **中断の scene の builder は interrupt の pin file の中 (draft 4.11。helper module `scripts/python_suites_scenes.py` は作らない)**:
  `q19_scene`・`q22_scene` と scratch の member の text は、今の tree のとおり `scripts/test_python_suites_interrupt.py` に置く。
  draft 4.10 が builder を pin file の外 (fixtures、同 follow-up で scenes) に出したのは、interrupt と jobcontrol の 2 本が同じ builder を
  使うためだった。使う member が 1 本に戻ったので、外に出す理由が無い (*設計優先*: 新しい module を足す前に今あるもので)。1000 行の
  規則からも要らない: fixtures の見込みは約 742〜753 行、interrupt の pin file は builder を含めて実測 741 行 (§7。
  仮に builder を fixtures に置くと約 990〜1060 行で 1000 に届き得るので、builder は interrupt の pin file に残す — 決定は変わらない)。
  2 本目の使い手が現れる follow-up が、その時に builder の置き場を決める (§11 の slot)。Q19 (1)〜(6) と Q22 (1)〜(3) の assert は
  builder の中に 1 つだけある。
- **guard の file の header (`scripts/python_suites_guard.py`、draft 4.12、code review の nit 11)**: 先頭の comment の「scripts/python-suites.sh
  copies this file to `sitecustomize.py` in the guard directory」を、copy する者の今の名前に直す: 「the python-suites driver's `install()`
  (scripts/python_suites_driver.py) copies this file to `sitecustomize.py` in the guard directory of the run's temporary directory」の形
  (文言は実装が書く)。draft 4.6 から copy は driver の `install` が行う (§4.3)。
- **Q33 の scene (draft 4.12)**: builder `q33_scene` と scratch の member の text は、`q19_scene`・`q22_scene` と同じく interrupt の pin file の
  中に置く (使い手は 1 本)。`GRACE` の差し替え (g1) と例外の差し替え (g2) は Q27・Q30 の差し替えと同じ当て方 (§6.2)。
- **`held_proxy_socket` の docstring** (`scripts/python-suites.sh`): "Linux pending the Ra2 run" を、PR #915 の Ra2 の測定 (8 組とも接続しない、`ECONNREFUSED`) に書き換える (PR-a の §12 の 8 の残り。この PR が header を触るので一緒に直す)。
- **ci.yml の `tools` comment**: timeout の再導出の行 (§8.3) と、Timeout の規則の延長 (§4.5 の (b))。`timeout-minutes` の値と
  job の構造は変えない (今の値は PR #915 が上げた 24。`ceil(4 × t)` が 24 を越えた時だけ上げる)。
- **`scripts/test_python_suites_member.py` の (c2) の comment**: 「decided at PR-b's plan-review」を、§6.1 の Q17 の行
  (決まった確かめ方) を指す文に書き換える。
- **mise.toml**: 変更なし。

---

## §5 Behaviour deltas

基準は PR-a の後の状態。

| # | Input | PR-a の後 | After |
|---|---|---|---|
| 1 | local の単独の wall (M1 (a) と同じ条件) | member の時間の合計 (M1 (a) で 787 s、PR-a の local run で 781 s) | 約 351 s の見込み (§8.1、J = 5) |
| 2 | 正常な run の出力の出方 | member の出力が live で流れる | member が終わり、前の member が全部報告されてから block で出る。jobs 行が増える |
| 3 | loader の stderr | driver の stderr に直接 | member の block の中 (stdout と同じ descriptor) |
| 4 | `PYSUITES_JOBS=0` / `-1` / `x` / 空 / 前後に空白 | 無視 (変数が無い) | **red**、member を走らせる前に名指し |
| 5 | Ctrl-C | 走っている loader が止まり、残りは無報告 | 全 loader の group を止め、終わった member を報告、走っていた member と始まっていない member を名指し、tmp を消して SIGINT で自分を終わらせる (shell の `$?` は 130、呼び出した script も止まる。PM 1650) |
| 6 | caller が起動した PID への SIGTERM | bash が EXIT trap で tmp を消して終わり、driver と loader は走り続ける ([C1]) | driver が受け、全 loader を止めて reap し、報告し、tmp を消し、SIGTERM で自分を終わらせる (`$?` は 143) |
| 7 | process の木 | bash → driver → loader (同じ group) | driver (caller が起動した PID) → loader (それぞれ自分の session) |
| 8 | pin の `_launch` の例外経路 | scratch driver の group に SIGKILL | SIGINT → 待ち → SIGKILL |
| 6a | 端末の Ctrl-\ (SIGQUIT) | foreground の group (bash・driver・loader) が既定の動作 (core) で終わる | driver が受け、行 6 と同じ手順の後、core file なしで SIGQUIT で自分を終わらせる (`$?` は 131。macOS は crash report を 1 つ書く — PR-a の後は group の python の数だけ書いていた。PM 1644・PM 1650) |
| 6b | 終わった member が自分の group に残した子 | run の後も走り続ける | 中断でも正常な終わりでも、tmp を消す前に driver が止める (§4.3.1、PM 1645) |
| 6c | 端末の Ctrl-Z (SIGTSTP)、背景の job の端末の読み (SIGTTIN)・`stty tostop` の下の書き (SIGTTOU) と `fg` / `bg` | group (bash・driver・loader) が一緒に止まり、一緒に再開する | **driver だけが既定の動作で止まり、loader は走り続ける** (終わるまで。止まっている driver は新しい loader を起動せず、終わった loader を reap しない)。`fg` / `bg` で driver は続きを走る。`stty tostop` の下の背景の driver は端末への書き込みの所で止まる (PR-a の後と同じ) が、loader は止まらない。止まっていた時間は猶予に数えられ、止まっている間の止める signal は保留に残って再開の後に応じる。**PR-a に無かった後退**で、§4.3 の限界 (v) として header に名指し、follow-up の slot `#11-tools-test-job-control-parity` の PR が直す (draft 4.11、PM 1654) |
| 6d | `exec` の後・driver が signal を block する前に届く止める signal | (bash が `exec` しないので該当なし。bash への signal は [C1] の欠陥) | driver が既定の動作で終わる。loader も tmp もまだ無いので残るものは無い (draft 4.5 の形では tmp が残った。PM 1650) |
| 6e | guard の file か driver の file が無い | bash が `FAIL guard` / `FAIL driver` を stderr に出して exit 1 | 同じ文言と exit 1。driver の file は bash が `exec` の前に確かめ (G16)、guard は driver が signal の block と `mkdtemp` の後に copy して、失敗では作った tmp を消す (G15、§6.1) |
| 9 | 同じ時刻に走ることで壊れる member (共有の path、待ちの上限) | 緑 (直列) | **red か揺れる** (§4.5 の census と §8.2 の測定で live tree に 0 件を示す) |

**Newly-red**: 4 と 9。9 は live tree で 0 件が landing の条件 (§12)。それ以外の gate の意味 (set・complement・skip-is-red・
offline) は変えない。

---

## §6 Pins

新しい pin は cohesion の seam で 2 つの member に置く (draft 4.2。draft 4.10 は interrupt を割って 3 つにしたが、draft 4.11 で job control の
member が follow-up に移り、2 つに戻った。PR-a plan §6 と同じ理由で既存の file に足さない):

- **`scripts/test_python_suites_sched.py` (NEW、scheduling)**: 上限 J、開始と終了の重なり、捕獲と順の解放、jobs 行、`PYSUITES_JOBS`
  の検査と非継承 — Q15・Q16・Q20 と、それを殺す変異 SM2・SM3・SM4・SM5・SM10・SM11。正しい driver の run は signal を受けずに終わる。
- **`scripts/test_python_suites_interrupt.py` (NEW、interruption)**: 止める signal、猶予、SIGKILL、tmp の所有と削除の順、
  後始末、終わり方、起動の窓、終わり方の後の signal、loader の mask、猶予の打ち切り — Q19・Q22・Q25・Q26・Q27・Q29・Q30・Q33 と、それを殺す変異 SM9・SM13・
  SM16・SM17・SM18・SM23・SM24・SM25・SM28・SM32・SM37・SM38・SM39・SM42・SM47・SM48・SM49・SM50・SM51・SM52 (draft 4.12 で Q33 と SM47〜SM52)。Q25・Q26・Q29 も Q19・Q22 の run に assert を当てる (draft 4.4、
  draft 4.6、draft 4.11)。Q22 は Q19 の scene の結果に assert を当てるので (§6.2)、2 つは同じ file に要る。scene の builder
  (`q19_scene`・`q22_scene`・`q33_scene`) はこの file の中 (§4.6)。crash report の確かめ (r1) はこの file に置く (SIGQUIT を送る scene はこの file の
  経路 (iv) だけ)。
- **`scripts/test_python_suites_driver.py` (既存、draft 4.6)**: G15・G16 の置き場の移動 (§6.1) と、それを殺す変異 SM35・SM36。

seam の根拠: sched と interrupt は scene を共有しない (sched の正しい driver の run は signal を受けずに終わり、interrupt の run は
どれも止める signal か終わり方を見る)。並列の単位は member なので、2 つは J の中で並ぶ (§8.1)。**interrupt は割らない (draft 4.11)**:
draft 4.10 が割ったのは job control の run を別の member に払わせるためで、job control の抜けた interrupt は約 75 s (§8.1)、Linux でも
set の最長の member ではない (draft 4.12 の差分で見込みは約 140 s になり、Linux では set の最長になる見込み — §8.1 の draft 4.12 と §10)。PR-b の 28 個の変異は、それぞれ pin file のちょうど 1 つ (それが殺す
scene の file。SM35・SM36 は G15 の `test_python_suites_driver.py`、ほかは sched か interrupt) に載る (SM2 は Q15 (i) を
殺すので sched。landed の変異の置き場は変えない、§6.3)。2 つの file は共に pin file で (P6 の `PIN_FILES`、header の pins の段落、
§4.6)、共に使う helper は fixtures に 1 つ置く (§4.6)。閉じた列の確かめ (`list(SM_MUTANTS)` = 全 pin file の kill の test が
名指す id の和、§6.3) は pin file の和のまま。
A-iii memo §6 の規則 (live tree で driver を走らせない、scratch repository、全
`GIT_*` を落とす、launch は `_launch` を通る (G9)) はそのまま。

**時間の規則 (draft 4)**: 正しい driver の経路で assert するのは event と順だけで、経過時間は assert しない (「X 秒以内に
終わる」「X 秒以内に印ができる」を書かない)。先例: `#11-sw-respond-with-gc-test-wallclock-timeout` は待ちの wall-clock を
verdict に入れ、負荷で 3 回以上再発した (#606 で閉じた)。正しい driver の経路に残す時間の上限は hang cap の **H = 120 s** の 1 つだけで (変異の run の H_m と、scratch の member の
自分の上限 = cap の 2 倍は下の段落と §4.4。どちらも経過時間の assert ではない、§12 の 10)、pin の側と scratch の member の側の
すべての「印を待つ」に使い、Q19・Q22 の scratch run の `_launch(timeout=)` にも使う。120 s は他の
pin の hang cap と同じ桁 (Q17 の probe の `timeout=60`、`_launch` の既定 `LAUNCH_TIMEOUT = 600`)。正しい driver ではどの待ちも
driver が起こす event (相手の member の起動、pin が送る signal、group への SIGKILL、driver の終了) で終わり、その間の最も
遅い段は interpreter の起動と 5 s の猶予で、H より 1 桁以上短い。H が尽きるのは、待っている event を起こさない driver
(直列に戻す・止めない・SIGKILL を送らない変異) の時だけで、尽きた時は red (変異の側)。観測の窓 (尽きても緑で、尽きると
変異の検出だけが弱まるもの) は hang cap ではなく、§6.2 の行に「窓」と書く。

**cap は scene の引数 (draft 4.1、IMP-A)**: hang で落ちる変異 (SM2・SM17・SM24・SM47・SM51、§6.3。draft 4.3 で SM9 を外し、draft 4.4 で SM24 を、draft 4.12 で SM47・SM51 を足した) を H で殺すと 1 つにつき 120 s 以上かかり、
`assertMutantKilled` はそれを直列に回す。よって scene は cap を引数に取り、**正しい driver の run (pin 本体) は H = 120 s、
期待する失敗が hang である変異の run は H_m = 20 s** で呼ぶ。他の変異 (SM16・SM18 など、driver が終わる変異) の run は H の
まま。H_m は正しい経路では使われない (正しい経路は H で、しかも event を assert するので cap に届かない)。変異の run では
hang そのものが期待する失敗なので、H_m が尽きることが kill である。20 s の根拠: 該当する待ちを正しい driver が終わらせるまでの
最も遅い段は interpreter の起動 + pid の file の待ち + 5 s の猶予 (Linux で約 7 s) で、H_m はその約 3 倍。よって H_m が尽きる
ことは「event が来なかった」を意味し、「負荷で遅れた」とは読み違えにくい。cap の置き場は 1 つの scene の引数で、待ちの種類
ごとに値を足さない (来ない印の上限は cap の 2 倍、§4.4)。
- **hang と他の失敗の区別**: cap が尽きた待ちは、どの待ちかを名指す `AssertionError` (`hung: <待ちの名前> after <cap> s`) に
  する。`_launch` の timeout は `subprocess.TimeoutExpired` を投げ (`AssertionError` ではない)、そのままだと
  `assertMutantKilled` の `assertRaises(AssertionError)` を抜けて kill の test が error になるので、scene が変換する。scratch の
  member の側の待ち (Q15 (i) の `a`) も同じ文の失敗で終わり、scene の assert の message (run の出力) に現れる。hang で殺す
  5 つの変異 (SM2・SM17・SM24・SM47・SM51、上の cap の段落と同じ集合) は、kill の判定で message にその待ちの名前があることも見る (PR-a の行の判定 = 任意の `AssertionError` は変えない。
  PR-b の 2 つの file の側の判定だけ。fixtures に 1 つ置く、§4.6)。その 1 つは `assertMutantKilled` の理由の引数 (`AssertionError`
  の message に含まれるべき文字列。省けば今の「任意の `AssertionError`」) で、hang の待ちの名前と、SM23・SM25 の (d1)・SM37 の (d2)・SM38 の (m1)・SM39 の (e1)・SM42 の (e2)・SM48 の (g3)・SM49・SM50 の (c1)・SM52 の (s1) の
  印の message が同じ引数を使う (実装前の曖昧点 5、*One issue, one way*)。**理由の引数は今の `hung=` を置き換える 1 つの機構**
  (focused re-review 4 の MIN-c): `assertMutantKilled` の keyword 引数 `hung=` (`scripts/python_suites_fixtures.py`、`278a6d62` で
  `def assertMutantKilled(self, mid, *scenes, hung=None)`、message に `"hung: " + hung + " after"` を求める) を理由の引数 1 つに
  置き換え、hang の kill はその引数に `hung: <待ちの名前> after` を渡す。`hung=` と理由の引数を並べて残さない (landed の `hung=` の
  呼び出しは同じ commit で書き換える)。**理由の文字列は印**: run の出力に偶然には現れない、scene が assert の message として
  組み立てる文字列にする (例: `(d1) SIGQUIT is not blocked`、`(d1) SIGINT is SIG_DFL`、`(d2) RLIMIT_CORE soft is 1`、`(m1) loader mask is`、`(e1) status is`、
  `(e2) status is`、`(g3) run ended before g's second grace mark`、`(c1) c's cleanup mark is missing`、`(s1) b's child has no SIGINT mark`、
  `hung: scratch run after`)。**数の理由は区切りまで書く (draft 4.12、code review の nit 9)**: status の値を含む理由は、message の
  `%d` の直後の `,` まで含める (SM42 は `(e2) status is -1,`、SM28 は `(e2) status is 130,`。数の理由はどれもこの形)。`(e2) status is -1` は `(e2) status is -15` の前方一致でもあり、別の
  status の red を kill と数え得る。`SIG_DFL` や `131` のような、正しくない run の出力や Python の traceback に別の理由で現れ得る断片は
  理由にしない (別の red を kill と数えないため)。`assertMutantKilled` は msg に `scene.__name__` を使うので、cap を束ねた scene は
  名前を持つ形 (内側の `def` など、`functools.partial` ではない) で渡す。
- **既知の例外 1 つ (draft 4.1、MIN-1)**: Q19 (3) (`b` が `KeyboardInterrupt` の印を書く) と Q22 (2)、および経路 (ii) の Q19 (5)
  (`b` の普通の子の SIGINT の印、draft 4.12。ほかの経路では `b` がその子を `wait` してから終わるので、猶予はその子の印の後にしか終わらない)
  は、driver の SIGINT から SIGKILL までの猶予 (5 s) の中で `b` の handler が走ることに依る。猶予は driver が
  約束した値でこの pin の対象そのもので、`b` は自分の SIGINT の handler を入れ、その最初の処理として印を書く (他の処理の前、下の
  書き方で原子的に)。間に合わない時は Q19 (3) を名指して red になる (黙って緑にならない)。経過時間に依る箇所はこれ
  以外に無い。
- **pid と印の file の書き方 (draft 4.1、MIN-4)**: この PR の scene (sched・interrupt の pin と、§6.1 の Q14・Q17 (c2)) で scratch の member
  が書く pid の file と印の file は、同じ directory の一時名に書いてから `os.replace` で置く。読む側は file が現れた時点で
  中身が揃っている (空の file を読んで `assertNotEqual` などが空振りすることが無い)。

**crash report を作らない (draft 4.6、PM の条件 (b))**: pin は sandbox の外の user の state に書かない。macOS は process が core を書く
signal (SIGQUIT・SIGILL・SIGTRAP・SIGABRT・SIGFPE・SIGBUS・SIGSEGV・SIGSYS) で死ぬたびに `~/Library/Logs/DiagnosticReports/` に `.ips`
を書く (`RLIMIT_CORE` が 0 でも、probe P4)。PM は 2026-12-08 に SIGQUIT の report を 16 件数えた (10:46〜12:10 JST、親は python3)。
**1 回の run で増える report は 0** にする。

- **列挙 — どの scene・変異が core を書く signal で死ぬ process を作るか** (draft 4.5 の tree と draft 4.6 の設計。`git grep -n -E
  'SIGQUIT|SIGILL|SIGTRAP|SIGABRT|SIGFPE|SIGBUS|SIGSEGV|SIGSYS|os\.abort' -- '*.py' '*.sh'` の hit は `scripts/python_suites_driver.py`・
  `scripts/python-suites.sh`・`scripts/python_suites_fixtures.py`・`scripts/test_python_suites_interrupt.py` の SIGQUIT だけ、`fd5e18cb`、
  2026-12-08。SIGQUIT の行が同じ式で出ることが対照):
  - **SM23 の run** (経路 (iv)): draft 4.5 の tree の変異の driver は SIGQUIT を既定の動作のまま受けて死に、run ごとに 1 つ
    書いた (PM の 16 件の出どころと読める。未確認)。
  - **Q25 の経路 (iv) の pin 本体**: 正しい driver は最初の止める signal (SIGQUIT) を自分に送り直して unblock するので、
    差し替えなしでは run ごとに 1 つ書く。
  - 死なないもの: SM23・SM25 の run (signal を送る前に red)、Q27・SM32 と Q30・SM39 (SIGTERM)、SM28 と経路 (i)〜(iii) (SIGINT・
    SIGTERM・SIGHUP)、Q29・SM38 (signal を送る前の assert)、SM42 (SIGINT と自分への SIGHUP)、`_launch` の
    中断経路と §4.4 の後始末 (SIGINT・SIGKILL)、Q33 と SM47・SM48 (SIGINT・SIGTERM・SIGHUP と、差し替え (g2) の自分への SIGTERM)、
    SM51 (Q22 の緑の run)・SM52 (経路 (ii))。どれも core を書く signal ではない。
  - **SM49・SM50 の run (draft 4.12)**: 経路 (iv) の scene で、pin 本体・SM37 と同じく SIGQUIT を 1 回送る。変異は loader の側 (`load`)
    だけを変え、driver の設定・終わり方は正しい driver と同じなので、(d1) の印で SIGQUIT が block されていることを確かめてから送り、終わりは
    差し替え (d2) の `os._exit` — どの process も SIGQUIT で死なない (下の「判定の形」の規則のまま)。
- **判定の形 — 死なせない**:
  - **規則**: pin は core を書く signal を、それを既定の動作のまま block せずに持つ process に送らない。送る前に、相手がその signal を
    block していることを印で確かめる (draft 4.8。draft 4.7 までは「handler を持つこと」)。
  - **Q25 の経路 (iv)**: scene は scratch の driver の写しに差し替えを 2 つ当てる (fault injection。Q27 と同じく変異と同じ当て方で、
    find がちょうど 1 回現れることを assert し、SM の表には載せない): (d1) 設定の文 2 (§4.3。SIGINT の disposition の文) の直後に、
    4 つの止める signal の disposition (SIG_IGN / SIG_DFL / それ以外)、block されている signal の集合
    (`signal.pthread_sigmask(signal.SIG_BLOCK, [])`)、その時の `RLIMIT_CORE` の soft の値を印に書く 1 文を足す。pin は `_launch` の
    callback の中で、signal を 1 つも送る前にこの印を読み、SIGINT と SIGHUP が SIG_IGN (継いだ)、SIGTERM と SIGQUIT が SIG_DFL、
    block の集合が SIGTERM・SIGQUIT の 2 つちょうどで、無視を継いだ SIGINT と SIGHUP が無いこと (draft 4.10 の follow-up。無視を
    継いだ signal は block しない、§4.3 の文 1a。draft 4.11 で集合は止める signal だけ。経路 (iv) の launcher の mask は空なので、
    印の集合は driver が block したものちょうど。assert は block の集合を先に見る)、soft が 0 でない (経路 (iv) の launcher が置いた 1、§4.4) ことを assert する。外れたら
    SIGQUIT を送らずに red (`_launch` の中断経路が送るのは SIGINT・SIGKILL だけ)。(d2) 終わり方の段 2 の送り直しの 1 文
    (`os.kill(os.getpid(), N)`) を、「N・`RLIMIT_CORE` の soft の値・4 つの止める signal のその時の disposition・block の集合を印に
    書いて `os._exit(128 + N)`」に置き換える。(d2) は段 2 の文なので、印は段 1 を通った後・段 3 の unblock の前の状態を書く。
    経路 (iv) の Q19 (1) は status 131 と (d2) の印 — N = 3、soft = 0 (段 1)、SIGTERM と SIGQUIT が SIG_DFL、SIGINT と SIGHUP が
    SIG_IGN (driver は継いだ無視に触れない)、SIGQUIT が block の集合にある (送り直しは block の下) — を見る。**soft は始めに 0 で
    なく、終わりに 0** (draft 4.7、IMP-1): (d1) の 0 でない値と (d2) の 0 の組が、driver 自身が終わり方の段 1 で soft を 0 にした
    ことを示す。launcher が置いた 1 を 0 にするのは段 1 だけで、段 1 を落とした driver (SM37) では 1 のまま。
    **find の一意 (draft 4.11 で draft 4.8 の形に戻した)**: (d2) の find は送り直しの 1 文そのもの (`os.kill(os.getpid(), N)`) で、tree に
    `os.kill(os.getpid()` はちょうど 1 回現れる。driver が自分に signal を送る文はこれだけ (§4.3 の「tree の形」)。
    scene は差し替えの前に、tracked の driver の text で `os.kill(` がちょうど 1 回 (送り直し) であることも assert する。find が 1 回で
    なければ scene が red になる (黙って別の文を差し替えない)。
  - SM23 (`STOP_SIGNALS` から SIGQUIT を外す) は (d1) で SIGQUIT が block の集合に無いので、SM25 (設定の文 1a の条件を外す = 無視を
    継いだ signal も `HELD` に入れて block し、文 2 が SIGINT を SIG_DFL にして扱う) は (d1) で SIGHUP が block の集合にあるので、どちらも signal を送る前に red になり、SIGQUIT は
    送られない。kill の判定は SM37 と同じ形で、(d1) の印の message (SM23 は `(d1) SIGQUIT is not blocked`、SM25 は
    `(d1) SIGHUP is blocked though inherited as ignored`) が `AssertionError` の message にあることを見る (構文の誤りや別の assert の red は殺したと数えない、
    実装前の曖昧点 5)。SM37 (終わり方の段 1 の `setrlimit` を落とす、draft 4.7) は (d2) の印の soft が 1 のままなので red。SM37 の
    置き換えは `setrlimit` の文を `pass` にする (focused re-review 2 の MIN-D): 文を消すと、それが block の中の唯一の文の時に構文が
    壊れ、scratch の driver が起動できずに別の理由の red になる。kill の判定は「どれかが red」ではなく、(d2) の印があり、その soft が
    1 であることを見る (理由の引数 `(d2) RLIMIT_CORE soft is 1`)。SM37 は段 1 だけを落とすので、(d2) の disposition と block の組は
    正しい driver と同じで、red の理由は soft の 1 つだけ。SIGQUIT は送られるが、その時 driver は SIGQUIT を block していて ((d1) で
    確かめた)、`attend` が取り、終わりは差し替えた `os._exit` なので、どの process も SIGQUIT で死なない。
  - **unblock の後の SIGQUIT (draft 4.8。draft 4.7 の「段 2 の後の SIGQUIT」)**: 終わり方の段 3 の後は driver の SIGQUIT は block
    されていない既定の動作なので、その後に SIGQUIT を受けた driver は crash report を書く。どの scene もこの形を作らない。理由:
    SIGQUIT を送るのは経路 (iv) の scene (pin 本体と SM37・SM49・SM50 の run。SM23・SM25 は送る前に red で 0 回) だけで、そこで pin が送る
    SIGQUIT は 1 回。その scene の driver は (d2) の差し替えで段 2 の所で `os._exit` するので、段 3 に届かず、SIGQUIT を unblock
    する文を走らせない。driver が SIGQUIT より前に N なしで終わり方に入ることも無い — 経路 (iv) の `b`・`c` は来ない印を待ち、driver の
    SIGINT・SIGKILL か自分の上限 (cap の 2 倍、§4.4) でしか終わらない (pin は `_launch` の callback の中で送り、callback は cap の中に
    ある)。SIGQUIT の後に pin・`_launch` の中断経路・§4.4 の後始末が送るのは SIGINT・SIGKILL だけで、どれも core を書かない。
    経路 (i)〜(iii) と他の scene (Q30 の自分への SIGTERM を含む) は SIGQUIT を送らない (上の列挙)。
  - 経路 (i)〜(iii) は送り直しの文に差し替えを当てず (経路 (i) の段 1 の直前の 1 文は Q30 の行、§6.2)、本物の自分への送り直しを見る (−2・−15・−1)。SM28 は経路 (i) で殺す。**主張の範囲**:
    SIGQUIT の時の自分への送り直しそのものは pin が走らせない。送り直しは signal に依らない 1 つの文 (上の find の一意) で経路 (i)〜(iii)
    が走らせ、終わり方の 4 段も signal に依らない (段 1 の `setrlimit` は経路 (i)〜(iii) でも走るが、そこでは launcher の soft が 0 なので
    印には見えない)。段 3 の unblock での死そのもの (N が無い側) は Q30 が SIGTERM で走らせる。段 1 の効果は (d1)・(d2) の印の組 (始めに 0 でなく、終わりに 0) と SM37 が経路 (iv) で見る。
  - **production に test 専用の分岐は入れない**: 差し替えは scene が作る scratch repository の driver の写しにだけ当たり、tracked の
    `scripts/python_suites_driver.py` には条件も環境変数も足さない。find が一致しなくなれば scene が red になる (黙って本物の
    SIGQUIT を送る形に戻らない)。
- **0 の確かめ** (どちらも read-only。既存の file を消さず、新しい file を作らない):
  - (r1) **interrupt の pin file の module の後始末** (macOS の時だけ): module の始めに `~/Library/Logs/DiagnosticReports/` の `*.ips` の
    名前を控え、終わりに増えた file のうち、body の `pid` か `parentPid` が pin の process か、pin が起動・記録した PID (scratch driver・
    記録した loader と子) のものがあれば red。他の session の crash は PID で外れる。report の書き込みは遅れ得るので、これは backstop。
    **parser の対照 (draft 4.7、MIN-7)**: `.ips` の parser (1 行目の JSON の header と、残りの JSON の body から `pid`・`parentPid` を
    取り出す) は、pin file の中の固定の literal (`.ips` の形の文字列で、`pid` と `parentPid` が既知の値) を毎回読み、その 2 つの値を
    取り出せることを assert する。literal は DiagnosticReports にも他の場所にも書かない (memory の中で parse する)。
    **判定の順 (focused re-review 3 の IMP-1。focused re-review 2 の MIN-C の crash の型の allow-list を逆にした)**: 増えた各 file を
    次の順で決める。(1) body の `pid` か `parentPid` が pin の PID (上の集合) と一致すれば、`bug_type` が何であれ red。(2) `pid` を
    持たない file を「pin のものではない」と記録して外すのは、header の `bug_type` が既知の crash 以外の型の deny list (hang・資源の
    report など、body に `pid` を持たない形があり得る型) にある時だけ。(3) deny list に無い `bug_type` (未知の型・新しい型を含む) は
    `pid` を求める側に入る: `pid` が無ければ「読めない」。allow-list (crash の型だけに `pid` を求める) の形は fail-open だった — 未知の
    型の report が pin の crash でも「pin のものではない」と外れる。deny list の値は実装の時に確かめる (§12 の 18 (f))。parser の対照の
    literal は 4 つ: crash の型 (`pid` と `parentPid` を取り出す)、deny list の型で `pid` の無いもの (外すと読む)、どちらの list にも無い
    未知の `bug_type` で `pid` の無いもの (「読めない」と読む。memory の中なので読み直しは無く、分類だけを assert する)、deny list の
    型で body の `pid` が pin の PID (literal を読む時に pin 自身の PID を埋める) のもの (期待値は red。判定の順 (1) が (2) より先 —
    PID の一致が型の deny list より先に決まる — を pin する、focused re-review 4 の MIN-b)。増えた `.ips`
    のうち parse できないもの (header か body が JSON でない、header に `bug_type` が無い、(3) で `pid` が無い) は、書き込みの途中かも
    しれないので短い間隔で読み直し (0.2 s ごとに 2 s まで。pin が決める値で driver の振る舞いではない、focused re-review 3 の MIN-4)、
    それでも読めなければ red — 「読めない」を「pin のものではない」と読まない。読み直しは file ごとなので、最悪は読めない file の数
    N × 2 s (MIN-4)。
  - (r2) **§8.2 の R1 の各 run** の前と、終わりから 60 s 後に、同じ directory の `*.ips` の名前を控える。増えた各 file を (r1) と同じ
    parser で読み (型の分け方と読み直しも (r1) と同じ。読み直しても parse できないものは R1 の不合格として記録)、run の窓 (開始から終わりの 60 s 後まで) の時刻を持つものを数え、
    `pid`・`parentPid` (run の driver の PID と、それを親に持つ loader) で他の session のものを切り分けて記録する (期待値 0)。名前の glob で絞らない: report の名前は process 名で始まり、大文字で始まり得る (draft 4.6 の `python*.ips` は大小を区別する
    glob で、`Python-…` の名前を漏らす。draft 4.7、MIN-7)。
  - Linux には crash report の機構が無い。core file は launcher の `RLIMIT_CORE` の soft (0、経路 (iv) だけ 1) で作られない (§4.4)。

### §6.1 既存の pin で変わるもの

| Row | 今の性質 (PR-a の後) | 変更 |
|---|---|---|
| **G7** | 入れ子の run の verdict 行が直接の run と一致 | 性質は変更なし (同じ machine の 2 run なので J は同じ。捕獲の後も verdict 行の列は決定的)。jobs 行は prefix の外 |
| **Q14** (PR-a) | 1 member 1 interpreter (`Q14_A` が印と pid の file を書き、`Q14_B` がそれを読んで別の process であることを見る。leak の対照は 1 member に同じ 2 つ) | どの形も `PYSUITES_JOBS` を明示する: landed の `q14_scene` は `PYSUITES_JOBS` を渡さないので、この PR の後は 4 CPU 以上の machine で既定の J = 2 になり、`Q14_CHECK` が `a` の pid の file を待たずに開く形は `b` が先に読むと偽の red になる。よって (1) 今の形 (上書きなし) を `PYSUITES_JOBS=1` の形に置き換え、(2) `PYSUITES_JOBS=2` の形を足し、そこでは `b` が `a` の pid の file ができるのを H まで待つ (`a` と `b` は同時に起動されるので、正しい driver では `a` の書き込みで待ちが終わる)、(3) leak の対照 (1 member) も `PYSUITES_JOBS=1` を明示する。`Q14_A` の印と pid の file は §6 の書き方 (一時名に書いて `os.replace`) にする — 開いてから書く今の形では、(2) で `b` が現れた直後の空の file を読み、`assertNotEqual` が空振りし得る (MIN-4)。SM1 を殺すことは変えない |
| **Q21** (PR-a) | 報告の行の順 (`ORDERED`: root の見出し → test 行 → verdict 行 → time 行、最後に GREEN と wall。set 行と `python3 -VV` の行は比べる前に落とす) | jobs 行の位置 (set 行の後) を足す。そのために set 行を落とさずに `ORDERED` に入れ、その次に jobs 行を置く。残りは同じ |
| **P6** | pin file の集合が閉じている | `PIN_FILES` に `scripts/test_python_suites_sched.py`・`scripts/test_python_suites_interrupt.py` を足す (draft 4.2)。helper module は足さない (draft 4.11: scenes は作らない、§4.6)。P6 の「helper として見つかる」の対照の集合 (fixtures と readers) は変えない |
| **G9** | 全 launch が `_launch` を通る | 変更なし。Q19 の launch も `_launch` を通す (signal を送る間の callback を `_launch` が受ける形などは実装が選ぶ) |
| **G15** (#916) | guard の file が無い run は、member を 1 つも load せずに拒否される。今: bash が `cp` の前に検査し、`FAIL guard: cannot install the offline guard from <path> -- refusing to run unguarded` を stderr に出して exit 1。pin (`test_G15_guard_file_missing_refuses_to_run`) が見るのは `_launch` の出力 (stderr を stdout に合わせたもの) で、exit が 0 でないこと、`FAIL` 行に `guard: cannot install the offline guard` があること、`member(s) in` の行が無いこと | **置き場が driver に移る** (§4.3): driver が signal の block と `mkdtemp` の後に copy し、失敗では同じ文言を stderr に出し、作った tmp を消して exit 1。pin の変更: (1) exit が **1 ちょうど** (signal による死でも `128 + N` でもない。bash の時と同じ値)、(2) 文言は今のまま (`FAIL` 行の `guard: cannot install the offline guard`)、(3) `member(s) in` の行が無い、(4) scene の `TMPDIR` (scene の directory の下、§4.4 と同じ置き場) が空 (driver が作った tmp を消し、bash の `pin_err` も無い)。stream は今の pin と同じく分けない (`_launch` は stderr を stdout に合わせる。stderr に出すことは driver の code と header の規則)。殺す変異: SM35 (copy の失敗で止まらずに走る、fail open) を (1)・(3) で、SM36 (copy の失敗で tmp を消さずに exit) を (4) で。copy の失敗と止める signal が重なった run は §4.3 の「止める signal は終わり方を何より先に決める」でその signal で死ぬ — G15 の scene は signal を送らないので (1) の exit 1 ちょうどとは衝突しない (実装前の曖昧点 1) |
| **G16** (#917) | driver の file が無い run は拒否される。今: bash が `[ -f ]` と `cp` で検査し、`FAIL driver: cannot install the driver from <path> -- refusing to run` を stderr に出して exit 1。pin (`test_G16_driver_file_missing_refuses_to_run`) が見るものは G15 と同じ形で、文言は `driver: cannot install the driver` | **検査は bash に残り、copy は driver に移る** (§4.3): bash は driver の file が在ることだけを確かめ (無ければ同じ文言・stderr・exit 1)、`exec` する。driver の自分の copy (先頭で読んだ byte を tmp に書く) の失敗は guard の copy と同じ 1 つの関数を通り、`FAIL driver` の同じ文言・exit 1・tmp の削除になる。pin の変更: (1) exit が 1 ちょうど、(2) 文言は今のまま、(3) `member(s) in` の行が無い、(4) scene の `TMPDIR` が空 (bash は tmp を作らず、`pin_err` は trap が消した)。(4) は SM32 (bash が `exec` の前に tmp を作る) も捕まえるが、SM32 の kill の置き場は Q27 のまま。driver の自分の copy の失敗は tree からは起こせない (作ったばかりの tmp への書き込みの失敗) ので pin しない — guard の copy と同じ関数なので、SM35・SM36 の kill がその関数の fail closed と削除を覆う。bash 部の `cp` / `mktemp` に find を持つ変異は無い (`SM_MUTANTS` で bash の file に当たるのは SM13 の `exec` の行だけ、`fd5e18cb`) |
| G11・G14・P10・Q18 | (PR-a plan §6) | 変更なし |
| **Q17** (PR-a) | (i) member ごとの空の `XDG_CACHE_HOME` と run で 1 つの port、(ii) 保持中の port への既定の bind は `EADDRINUSE`、(iii) [C4] の行列で connect が成功しない、(c2): run の後に、run が使った port を再 bind できる (`test_Q17_iii_…` の後半。code の comment がこの行を受け側に名指している) | **PR-a からの受け取り** (PR-a の `/code-review` と `/elidex-review` Axis 3、2026-12-07。landed の comment がこの行を受け側に名指している): run が閉じた port を他の process が再 bind の前に取ると `EADDRINUSE` で red になる (driver と無関係)。J 並列では他の member の `bind(0)` が空いた port を取り得るので、起きやすくなる。**決定 (draft 4)**: (c2) を、後で誰がその port を bind するかに依らない event の確かめに置き換える — scratch の driver が返った後、run の process がすべて居ない: driver は `_launch` が reap 済み、各 loader は member が自分の `os.getpid()` と `os.getpgrp()` を out の file に書き (§6 の書き方)、pin は**まず各 loader で pgid = PID を assert し** (§4.3 で loader は自分の session の leader。draft 4.1、MIN-2: 自分の session で起動しない変異では loader は driver の group にいて、`killpg(pid, 0)` は loader が生きていても `ESRCH` を返すので、この assert が無いと空振りの緑になる)、**それから**その group に `os.killpg(pid, 0)` を送って `ProcessLookupError` を見る。正しい driver は終わる前に loader を全部 reap する (J5) ので待ちは無い。**主張の範囲 (draft 4.1、MIN-3)**: `278a6d62` で保持中の socket (`held_proxy_socket`) を持つのは driver だけで、loader には継承されない (`pass_fds` なし、socket は既定で継承されない)。よってこの scene の性質は「driver の reap (`_launch`) と loader の group が全部居ないこと」で、group を離れた子孫はこの確かめの外 (§4.3 の限界 (i)。この scene の member は子を起動しない)。「run の process が全部居ない」とは主張しない。後の再 bind は確かめに使わない (外す)。(i)〜(iii) は変更なし |

### §6.2 新しい pin (Q15・Q16・Q20 は `scripts/test_python_suites_sched.py`、Q19・Q22・Q25・Q26・Q27・Q29・Q30・Q33 は `scripts/test_python_suites_interrupt.py`)

| Pin | 性質 (§2) | 形 (control 付き) |
|---|---|---|
| **Q15** (sched) | J3: 並列が起き、上限を守る | (i) 重なり: `a` は開始の印を書き、`b` の印を cap (§6: pin 本体は H、SM2 の run は H_m。scene が scratch の member に env で渡す) まで待ち、終了の印を書く。`b` は `a` の開始の印ができるのを cap まで待ち、`a` の終了の印がまだ無いことを assert して自分の印を書く。`PYSUITES_JOBS=2` で緑 (2 つは同時に起動されるので、どちらの待ちも相手の書き込みで終わる)。対照は `PYSUITES_JOBS=1` に `a` の待ちを省く env を付けた run で、`a` が終わってから `b` が始まるので `b` が `a` の終了の印を見て red (`b` の test を名指し) — 時間に依らない。(ii) 上限: 3 member、`PYSUITES_JOBS=2`。各 member は pin が渡した directory に在席の file を作り、5 s の窓のあいだ在席の数を見て、3 を見たら fail、そうでなければ自分の file を消して緑。窓は hang cap ではない: 正しい driver では 3 が同時に在席しないので窓が尽きても緑で、窓の長さは SM3 の検出の強さだけに効く |
| **Q16** (sched) | J4: 報告が J と終わった順に依らない | member は `a`・`b`・`c` (draft 4.5、IMP-2)。`a` は開始時と終了時に 1 行ずつ (1 行は stderr に) 出し、間で `c` の**開始**の印を H まで待つ (窓: 来なくても緑。尽きると SM4・SM5 の検出だけが弱まる)。`b` は 1 行出して終わる。`c` は最初に開始の印を書き (§6 の書き方)、1 行出して終わる。`PYSUITES_JOBS=2` では `a` と `b` が先に起動され、`c` は driver が `b` の終わりを見て枠を空けた後にしか始まらないので、「driver が `b` の終わりを見る → `c` が始まる → `a` が終わる」が event だけで順に並ぶ (poll の間隔や `b` の interpreter の後始末の長さに依らない、§4.3.1)。この stdout と、`PYSUITES_JOBS=1` で `a` の待ちを省く env を付けた同じ 3 member の stdout を、time 行・wall 行の値と jobs 行の値を伏せて比べ、byte で一致。加えて `a` の 2 行が連続し、その間に `b`・`c` の行が無いこと (block の連続性)、`a` の stderr の行が stdout の block の中にあること。SM4 (`b` の block が毎回 `a` より前) と SM5 (`b` の行は毎回 `a` の終了の行より前に出るが、J=1 の対照では後に出るので、byte の比較が毎回合わない) は毎回の run で殺される |
| **Q19** (interrupt) | J5: 中断で子を残さない | tree: `a` (すぐ緑)、`b` (自分の SIGINT の handler を入れる — handler は最初に `KeyboardInterrupt` の印を書き (印には自分の regime の directory が在るかも書く、Q22 (2))、それから `KeyboardInterrupt` を上げる (§6 の例外)。子 process を 1 つ (普通。自分の SIGINT の handler を入れ、handler は SIGINT の印を書いてから終わる、draft 4.12。**handler を入れてから ready を知らせ、`b` は自分と子の pid・pgid を書く (`record_ids`) 前にその ready を読む** — 経路 (ii) の SIGINT を無視する子 (builder の `IGNORING`) と同じ handshake、4.12 re-review fixes の IMP-A。`b` は普通の子と `IGNORING` の両方で、読んだ行がちょうど `ready` であることを確かめ、EOF やほかの行は (s1) の driver の欠陥ではなく「子が起動しなかった」という別の理由で red にする (印 `b-child-failed`、pin は signal を送る前にそれを読んで即時の片付けを通る。**その前に、すでに期待する loader の pid の file (`c` と `a` の子) も H まで待って記録し、即時の片付けがその group を殺す。H の間に現れなければ、同じ「`b`'s child failed to start」の理由で red にする** (code-review-high の fix)。focused re-review の MIN)) 起動し、経路 (ii) の scene だけはもう 1 つ SIGINT を無視する子 (cap の 2 倍で自分から終わる、§4.4) を起動する。自分と子の pid・pgid を file に書き、1 行出して、来ない印を cap の 2 倍まで待つ (§4.4)。`KeyboardInterrupt` の後は子を `wait` する — 経路 (ii) では SIGINT を無視する子が終わらないので、`b` を終わらせるのは driver が猶予の後に group へ送る SIGKILL だけ)、`c` (test の最初に `addCleanup` で後始末の印を書く関数を登録し (draft 4.12、code review の IMP-3)、pid・pgid を書いて同じ印を待つ。自分の SIGINT の handler は入れない)、`d` (緑)。`PYSUITES_JOBS=2`: `a` が終わると `c` が始まり、`b` と `c` が枠を持つので `d` は始まらない。pin は `_launch` の callback の中で `b`・`c`・`a` が残した子の pid の file ができるのを H まで待って記録し (§4.4)、Q22 (1) を assert してから signal を送る。**scene は interrupt の pin file の中の builder `q19_scene` (§4.6)** で、4 経路を呼ぶ。下の (1)〜(4) は builder の中の assert。scene は scratch run を `_launch` の既定の形 (新しい session) で起動する (§4.4)。経路: (i) scratch run の process group に SIGINT、(ii) 起動した PID に SIGTERM、(iii) 起動した PID に SIGHUP、(iv) SIGINT と SIGHUP を無視する設定で起動した driver の PID に SIGHUP を送り、続けて SIGQUIT (draft 4.4、Q25。draft 4.3 までは SIGTERM。SIGTERM は (ii) が持つ)。`a` は待たずに抜ける子を自分の group に 1 つ残す (Q26)。SIGKILL の経路 (SIGINT を無視する子) を (ii) の 1 つに置くのは、猶予の 5 s を 4 回払わないため (中断の手順は signal に依らず 1 つ、§4.3)。scratch run の `_launch` は `timeout=cap`。各経路で (どれも event と順、経過時間は見ない。(3) だけ §6 の例外): (1) driver が経路の最初の止める signal N で死んでいる: `_launch` の返す status が −N (`Popen` の returncode。draft 4.6、PM 1650 (1))。`128 + M` の exit (再送を落とした driver、SM28) と、N 以外の signal での死は red。scene はこれを (3) より先に見る (最初の止める signal を取り違えた driver は猶予も打ち切り得るので)。経路 (iv) だけは §6 の「crash report を作らない」の差し替えで、status 131 と印を見る。(2) `a` の `ok` 行が出る、`b` の 1 行の後に `interrupted (still running)`、`c` も `interrupted (still running)`、`d` は `interrupted (not started)`、この順。(3) `b` が `KeyboardInterrupt` の印を書いている。(4) `b`・その子・`c` の pid が居なくなる (`b` と `c` は driver が reap 済み。`b` の子は孤児として init が reap するので、pin は居なくなるのを cap まで待つ)。pin は記録した group を scene の run ごとに止める (§4.4)。SM17 (SIGKILL を送らない) では経路 (ii) で `b` が子の `wait` で止まり、driver は `b` を reap できず終わらないので、`_launch` の cap (H_m) が尽きて red (`hung: scratch run`)。SM9 (loader を止めずに抜ける) では `b` に SIGINT が届かないので、driver が終わった後の (3) で red (`KeyboardInterrupt` の印が無い。event で、(4) の待ちには届かない。cap は H のまま、draft 4.3)。**draft 4.12 の 2 つ** (どれも 4 経路で、(3) の後に見る。event): (5) `b` の普通の子が SIGINT の印を書いている — driver の SIGINT が loader の PID ではなく group に届いた (SM52 は経路 (ii) で印が無く red、理由 `(s1) b's child has no SIGINT mark`)。**子は handler を入れてから ready を知らせ、`b` は ready を読んでから `record_ids` する** (`IGNORING` の子と同じ handshake): pin は pid の file を記録してから signal を送るので、子の handler は signal より先に入っている。handshake が無いと、J = 2 の負荷で子の interpreter の起動が遅れた時、handler の前の SIGINT が子を既定の動作で殺し、正しい driver が (s1) で red になる (時刻に依る、4.12 re-review fixes の IMP-A)。(6) `c` の後始末の印がある (理由 `(c1) c's cleanup mark is missing`) — `c` は自分の handler を持たないので、印は loader の `default_int_handler` による `KeyboardInterrupt` と、loader が `KeyboardInterrupt` の後に走らせる `doCleanups()` の両方を通った時だけできる。経路 (iv) の loader は SIGINT の無視を継ぐので、`load` が handler を戻さない変異 SM49 では `c` に SIGINT が届かず (猶予の後の SIGKILL で止まる)、`doCleanups()` を消す変異 SM50 では `KeyboardInterrupt` は起きても印ができない。どちらも経路 (iv) で red |
| **Q20** (sched) | J3: 上書きの検査と非継承 | `PYSUITES_JOBS` = `0` / `-1` / `x` / 空 / ` 2` / `1000000` (7 桁、draft 4.12 の桁数の上限、§4.1) のそれぞれで red、受理する対照 `PYSUITES_JOBS=999999` (6 桁) の run の jobs 行 (J は member の数で頭打ち、`jobs 2 (PYSUITES_JOBS)`。`JOBS_RE` が狭まれば落ちる)、`jobs` の FAIL 行で名指し、`test` 行は 0。`PYSUITES_JOBS=2` の run で member が `PYSUITES_JOBS` を環境に持たないこと、jobs 行が `jobs 2 (PYSUITES_JOBS)` であること。上書きなしの run で jobs 行の source が `process_cpu_count()=` で始まること |
| **Q25** (interrupt) | J5 × J7: 止める signal 4 種と継いだ SIG_IGN (PM 1644) | 新しい scratch run を足さず、Q19 の 4 経路に signal を 1 つずつ割り当てる: (i) SIGINT、(ii) SIGTERM、(iii) SIGHUP、(iv) SIGQUIT。経路 (i)〜(iii) の Q19 (1)〜(4) と Q22 (3) が、その signal で止める手順 (止める → reap → 報告 → tmp の削除 → その signal での死) が走ったことを event で示す (−2・−15・−1)。経路 (iv) は crash report を作らない形 (§6、PM の条件 (b)): scene は driver の写しに 差し替え (d1)・(d2) を当て、pin は signal を送る前に disposition の印で SIGINT・SIGHUP が SIG_IGN (継いだ)、SIGTERM・SIGQUIT が SIG_DFL で、block の集合が SIGTERM・SIGQUIT の 2 つちょうど (無視を継いだ SIGINT・SIGHUP が無い) であることを assert し (draft 4.8。draft 4.10 の follow-up で「無視を継いだ signal は block しない」、draft 4.11 で集合は止める signal だけ。draft 4.7 までは「handler であること」)、それから SIGHUP (block されず無視のままなので、どの platform でも kernel が捨てる) と SIGQUIT を送る。経路 (iv) の launcher は `RLIMIT_CORE` の soft を 1 にし (§4.4、draft 4.7、IMP-1)、(d1) の印で soft が 0 でないことも assert する。終わりは差し替えた最後の 1 文で、status 131 と (d2) の印 (N = 3、`RLIMIT_CORE` の soft = 0、SIGQUIT は SIG_DFL で block の集合にある)。soft の始めの 0 でない値と終わりの 0 の組が driver の `setrlimit` を示し、SM37 (それを落とす) は (d2) の soft = 1 で red。手順が SIGQUIT で走ったことは同じ経路の Q19 (2)〜(4) と Q22 (3) が示す。SM23 (SIGQUIT を外す) と SM25 (無視を継いだ signal も block して扱う) は (d1) の印で、signal を送る前に red (draft 4.6。draft 4.5 までは SIGQUIT を送って status の 131 / 129 で見ていた)。経過時間は見ない (status・印・順だけ) |
| **Q26** (interrupt) | J5: 終わった loader の group も止める (PM 1645、§4.3.1) | 新しい pin 本体の scratch run は足さない。Q22 の緑の run の 1 member と Q19 の `a` が、自分の group に子を 1 つ残して (`start_new_session` なし、待たない) 緑で終わる。子は pid・pgid を書いて来ない印を cap の 2 倍まで待つ (§4.4)。**Q22 の緑の run の子は SIGINT を無視する (draft 4.12、code review の nit 6)**: 子は pid・pgid を書く前に SIGINT を SIG_IGN にする (書いた後にすると、記録の後・SIG_IGN の前に届いた SIGINT で子が終わり、SM51 が生き残り得る。4.12 re-review fixes の MIN-2)。 止める手順の SIGINT では終わらず、終わった loader の group への SIGKILL (`kill_loaders`) でだけ居なくなる — SIGKILL を生きている loader の group だけに送る変異 SM51 を殺す (SM24 は SIGINT と SIGKILL の両方を飛ばすので、同じ run で今までどおり殺される)。Q19 の `a` の子は今のまま (SIGINT で終わる。SM51 は Q22 の緑の run の 1 つで殺す)。driver が終わった後、pin はその子の pid が居なくなるのを cap まで待つ (孤児は init が reap する。Q19 (4) と同じ形)。この待ちは **scene の本体の中**で、§4.4 の `finally` の後始末より前に置く (後始末が先に子を SIGKILL すると、SM24 の run でも子が居なくなり SM24 が生き残る。MIN-4)。緑の run は正常な終わり方の側、Q19 の 4 経路は中断の側を見る。event だけで、経過時間は assert しない |
| **Q27** (interrupt) | J5: 起動の窓 (PM 1650 (3)) | scratch run を 1 つ足す (1 member、緑の `PASSING`、cap は H)。scene は scratch の driver の写しの、設定の文 1b (`HELD` を block する文、§4.3。差し替えは 1a の後・1b の前に入り、どちらも起動の窓の中) の**直前**に、自分に SIGTERM を送る 1 文を足す (fault injection。`mutated_texts` と同じ当て方で、find はその block の文で、tree にちょうど 1 回現れることを assert する。SM の表には載せない。draft 4.7、MIN-5: draft 4.6 の「写しの先頭」では、driver の側の順 (block → `mkdtemp`) を崩して `mkdtemp` を block より前に置いた driver も、先頭の SIGTERM で tmp を作る前に死んで緑になった。直前に置くと、block より前の段がすべて走った後に死ぬので、その driver は tmp を残して (2) で red。bash の側の順は SM32 が見る)。launcher が 4 つの止める signal を SIG_DFL にしているので、driver は bash の `exec` の後・block の前に既定の動作で終わる — 時刻に依らずその窓を作る。assert: (1) status が −15 (SIGTERM による死)、(2) scene の `TMPDIR` (§4.4) が空 (bash の `pin_err` も run の directory も残っていない)。SM32 (bash が `exec` の前に run の directory を作る) は (2) で red。event だけで、経過時間は見ない |
| **Q29** (interrupt) | J5: loader は driver が継いだ mask で走る (draft 4.8、§4.3 の「loader の mask」。draft 4.11 で interrupt の経路 (i) に) | 新しい scratch run を足さず、Q19 の経路 (i) の run に assert を 1 つ足す。経路 (i) の launcher は mask を `SIG_SETMASK` で `{SIGUSR1}` ちょうどにして scratch driver を起動する (§4.4、draft 4.9、MIN-5)。`b` と `c` は pid の file に自分の mask (`sorted(signal.pthread_sigmask(signal.SIG_BLOCK, []))`) も書く。pin は `_launch` の callback の中で、signal を 1 つも送る前に、`b` と `c` の mask が SIGUSR1 ちょうどであることを assert する: 4 つの止める signal のどれも無い = driver の block が loader に継がれていない (継がれていれば、driver が止める手順で送る SIGINT が member に届かない)。SIGUSR1 が在る = 「空にする」ではなく「driver が継いだ mask に戻す」。外れた時の message は印 `(m1) loader mask is` で始める。SM38 (`_restore_mask` を渡さずに loader を起動する) は mask に 4 つの止める signal が入るので red (経路 (i) の launcher は 4 つを SIG_DFL に戻すので `HELD` は 4 つすべて)。signal を送る前の red なので §4.4 の即時の片付けを通る。event だけで、経過時間は見ない |
| **Q30** (interrupt) | J5: 終わり方に入った後に届いた止める signal でも run はその signal で終わる (draft 4.8。focused re-review 4 の IMP-A の窓、§4.3 の表の (c)) | scratch run を 1 つ足す (1 member、緑の `PASSING`、cap は H。Q27 と同じ tree)。scene は scratch の driver の写しの、終わり方の段 1 の `setrlimit` の文の**直前**に、自分に SIGTERM を送る 1 文を足す (fault injection。find は SM37 と同じ `setrlimit` の文で、tree にちょうど 1 回現れることを assert する。SM の表には載せない)。その SIGTERM は block されていて保留になり、その後に `attend` は呼ばれない (loop は終わっている) — 時刻に依らず「member は全部報告され、tmp は消え、終わり方に入った後に届いた止める signal」を作る。assert: (1) status が −15 (段 3 の unblock が届かせた。message は印 `(e1) status is` で始める)、(2) 出力に `GREEN` の行がある (報告は終わっていた)、(3) scene の `TMPDIR` (§4.4) が空。SM39 (段 3 の、N が無い側の unblock を落とす) は exit 0 で終わり (1) で red。**N がある側 — driver は必ず N で死ぬ (draft 4.9、MIN-3)**: Q19 の経路 (i) の scene (pin 本体の run。run は足さない) にも同じ形の差し替えを当てる — 段 1 の `setrlimit` の文の直前に、自分に **SIGHUP** を送る 1 文 (find は同じ文)。経路 (i) の N は SIGINT で、SIGHUP は終わり方に入った後に保留になる 2 つ目の、違う止める signal。段 3 は N だけを unblock するので driver は SIGINT で死に、Q19 (1) は −2 (外れた時の message は印 `(e2) status is` で始める)。SM42 (N がある時も `HELD` のすべてを unblock する) は、保留の SIGHUP (1) と SIGINT (2) が同時に届き、番号の小さい SIGHUP で死ぬので −1 で red (届く順は kernel の規則: macOS は probe (E7)、Linux は §12 の 19)。event だけで、経過時間は見ない |
| **Q22** (interrupt) | J5: tmp の所有と削除の順 | Q19 の 4 つの run をそのまま使い (Q19 と同じ scene の結果に Q22 の assert を当てる。同じ tree の run を 2 度払わない)、加えて緑の run と red の run を 1 つずつ: (1) `b` の `os.getppid()` が pin の起動した PID と等しい (`exec`)。signal を送る前に callback の中で assert する。(2) `b` の handler が最初に書く印 (§6 の例外) で、自分の regime の directory (`PYTHONPATH` の先頭の親 = run の tmp) が存在したことを pin が assert。(3) driver が終わった後、その tmp が存在しない — 経路 (i)〜(iv) と、緑の run と、red の run のそれぞれで。**古い順を捕まえること**: bash が EXIT trap で tmp を消す形 (SM13) では、`b` の親は起動した PID (= bash) ではなくその子の driver なので、(1) が signal を送る前に偽になる (hang を待たない)。どれも経過時間ではなく event の有無 |
| **Q33** (interrupt) | J5: 猶予を打ち切るのは取った止める signal の数が 2 以上になった時で、猶予に入った経路に依らない (draft 4.12、code review の IMP-1・IMP-2、§4.3 の「猶予の打ち切りの条件」) | scratch run を 2 つ足す (どちらも 1 member `g`、`PYSUITES_JOBS=1`、cap は H)。launcher は `ignore=()` (起動の前に 4 つの止める signal を SIG_DFL に戻す。経路 (iv) を除くほかの scene と同じ、§4.4) — pin が `nohup` の下で走っても (b) の 2 つ目の SIGHUP は無視を継がず `HELD` に入る (4.12 re-review fixes の MIN-1)。**差し替え (g1)** (両方の run): scene は scratch の driver の写しの `GRACE` の定義の文 (今の `GRACE = 5.0`) を `GRACE = 3600.0` に置き換える (fault injection。Q25 の (d1)・(d2)、Q27・Q30 と同じ当て方で、find が tracked の driver にちょうど 1 回現れることを assert し、SM の表には載せない。tracked の driver に test 専用の分岐・環境変数は足さない)。3600 s は H より十分大きいので、正しい driver の run は猶予の時間切れでは終わらず、打ち切りの event でだけ終わる (経過時間は assert しない)。**member `g`**: 自分の SIGINT の handler を入れる — handler は印 1 を書き、pin の go の file を cap の 2 倍まで待ち、印 2 を書き、その後は来ない印を cap の 2 倍まで待ち、上限に達したら `AssertionError` を上げて終わる (`GRACE` 3600 の scratch driver が pin より 1 時間長く残らないため、4.12 re-review fixes の MIN-4)。test の本体は pid・pgid を書いて来ない印を cap の 2 倍まで待つ。印 1 は driver が止める手順の SIGINT を送った後にしかできない (`g` は自分の session にいて、pin は `g` に signal を送らない) ので、印 1 の後の driver は猶予の中にいる。**(a) 普通の経路**: pin は `_launch` の callback の中で `g` の pid の file を待って記録し、scratch run の group に SIGINT (1 つ目。scheduler の loop の `attend` が取る) → 印 1 を H まで待つ → go を書く → 印 2 を H まで待つ → driver の PID に SIGTERM (2 つ目。猶予の `attend` が取り、数が 2 になる)。assert: (1) status が −2 (N は 1 つ目のまま。2 つ目は打ち切るだけ)、(2) `g` の `interrupted (still running)` が出る、(3) scene の `TMPDIR` が空。SM47 (打ち切りを消す) は猶予 (3600 s) を待ち続け、`_launch` の cap (H_m) が尽きて red (`hung: scratch run`)。**(b) 例外の経路 (IMP-1 の形)**: (g1) に加えて **差し替え (g2)**: scheduler の loop の `attend` の後・次の `attend` の前の 1 文 (find は実装が選び、tracked の driver にちょうど 1 回現れることを assert) の直前に、「scene の trigger の file があれば、自分に SIGTERM を送り (`os.kill(os.getpid(), signal.SIGTERM)`)、message に `(g2) injected` を持つ `RuntimeError` を上げる」1 文を足す (trigger の path は scene が literal で埋める)。SIGTERM は block されているので保留のまま、例外が `schedule` の `except BaseException` から止める手順に入る — **1 つ目の止める signal が保留のまま猶予に入る形を、時刻に依らずに作る** (実際の契機は報告の `write` の `BrokenPipeError` などで、§4.3)。pin は `g` の pid の file を記録 → trigger を書く → 「印 1、または run の終わり」を H まで待つ → go を書く → 「印 2、または run の終わり」を H まで待つ → driver の PID に SIGHUP (2 つ目)。run が印 2 より先に終わったら、その時点で red (理由 `(g3) run ended before g's second grace mark`、event)。assert: (1) status が −15 (N は保留だった SIGTERM で、猶予の最初の `attend` が取った)、(2) 出力に `(g2) injected` (driver が例外の traceback を出した = 例外の経路を通った)、(3) scene の `TMPDIR` が空。正しい driver は数 1 では打ち切らないので、`g` は猶予の中で印 2 まで進む。SM48 (猶予に入った時の数を控えて「それより増えたら」と比べる、`6e02fed9` の形) は猶予の最初の周で打ち切って `g` に SIGKILL を送り、run は印 2 より先に −15 で終わるので (g3) で red (event。cap は H)。SM48 が生き残るのは、driver の SIGINT と SIGKILL の間 (`attend` の system call 1 回) に `g` の handler・pin の読み・`g` の読みが全部走った時だけで、偽の緑の向きだけ。**core を書く signal は使わない**: 送るのは SIGINT・SIGTERM・SIGHUP と (g2) の自分への SIGTERM だけ (§6 の「crash report を作らない」の列挙)。**pin しない形**: 1 周の `attend` で違う番号の 2 つを取って猶予に入る形 (§4.3 の 3 つ目) は、2 つの signal を 50 ms の 1 周に収める時刻が要る (§6 の時間の規則) ので pin しない — 条件は 1 つの絶対の数なので、(a)・(b) と SM48 が同じ式を見る |

### §6.3 変異 (SM、DM と同じ形)

規則は PR-a plan §6.3 と同じ。id は draft 1 の番号を保つ。置き場は PR-a と同じ 1 つの表
`python_suites_fixtures.SM_MUTANTS` (id → (find, replace) の組)、適用は `mutated_driver`、判定は `DriverCase.assertMutantKilled`。
`278a6d62` の表の id (#916 は表を変えていない) は SM1・SM6・SM7・SM8・SM12・SM14・SM15・SM19・SM20・SM21・SM22 で、下の 28 個と重ならない (#917 の SM26 も重ならない。SM27 は退役、下の「SM にしないもの」)。
`mutated_driver` は file 全体 (bash 部を含む) に適用するので、bash 部の変異 SM13 も同じ表に載る。
*(rebase onto `003aaef3`, #917)*: driver は `scripts/python_suites_driver.py` に移ったので、適用は `mutated_texts` に
なった — 各 find を `scripts/python_suites_driver.py` と `scripts/python-suites.sh` のうちそれを含むちょうど 1 つに当てる
(2 つを合わせて 1 回だけ現れることを assert)。SM13 は bash の file に、他の行は driver の file に当たる。表は 1 つのまま。

この PR で要ること (`278a6d62` の tree から):

- `test_python_suites_member.py` の `test_SM_mutants_are_killed` は `list(SM_MUTANTS)` を PR-a の 11 個の列と比べている (閉じた
  列)。この PR はその列を広げるか、閉じた列の確かめを別の 1 か所に移す (どちらかは実装が選ぶ。表は 1 つのまま)。
  性質は 2 つで、別々に確かめる (draft 4.3、IMP-2):
  - **PR-b の 28 個の変異** (draft 4.12 で SM47〜SM52 の 6 個を足した) は、それぞれ kill の test を pin file のちょうど 1 つに持つ (下の表の File 列。SM35・SM36 は driver、ほかは sched か interrupt)。
  - **閉じた列**: `list(SM_MUTANTS)` が、すべての pin file の kill の test が名指す id の和に等しい (和は `PIN_FILES` の member の全体。helper module は kill の test を持たず、和に id を足さない)。landed の置き場はそのまま
    (`278a6d62` で SM1 は `test_python_suites_member.py` と `test_python_suites_regime.py` の両方、SM8 は regime、SM12 は
    `test_python_suites_driver.py` で殺される。1 つの id が複数の file で殺されることはこの確かめの外で、landed の kill を
    動かさない)。
- PR-a の行のうち find が `run` の本体にあるもの (SM6 の cache_dir、SM7 の port、SM8 の `regime_env`、SM14・SM15 の
  `say(verdict)` の周り) は、この PR が `run` を書き換えると find が一致しなくなり得る。`mutated_driver` は find が 1 回だけ
  現れることを assert するので、古い行は red になる (黙って生き残らない)。この PR で find を新しい `run` に合わせ直し、
  振る舞いの変異の意味は変えない。
- **SM14 と SM15 は find も replace も導き直す** (M4)。今の replace は直列の loop を前提にした形 (SM14 = verdict の後の
  `if result is None: break`、SM15 = `late.append` と最後の flush) で、scheduler の下では「loop を抜ける」「verdict を後に
  回す」の置き場が変わる。新しい `run` の上で、それぞれ同じ性質を壊す形に書き直す:
  - SM14 が壊す性質 = **結果の無い loader は自分の member だけを fail させ、他の member は走って報告される** (Q18)。新しい
    形: 結果の無い member の verdict を出した時点で、以後の member を起動も報告もせずに run を終える。殺すのは Q18 (後の
    member の `ok` 行が無い)。
  - SM15 が壊す性質 = **各 member の verdict 行と time 行はその member の block の直後に出る** (Q21 の `ORDERED`)。新しい
    形: 解放の時に verdict 行を溜め、全 member の後にまとめて出す。殺すのは Q21。

hang で殺す変異は SM2・SM17・SM24・SM47・SM51 の 5 つで、その run だけ cap = H_m (§6。SM9 は Q19 (3) の event で殺す、draft 4.3)。変異の scene は 1 つの
経路か run だけを回す (4 経路を回すのは pin 本体)。Q19 で殺す変異 (SM9・SM13・SM16・SM17・SM18) は経路 (ii)、SM23・SM25・SM37 は
経路 (iv)、SM28・SM38・SM42 は経路 (i)、SM24・SM51 は Q22 の緑の run、SM32 は Q27 の run、SM39 は Q30 の run。draft 4.12: SM52 は経路 (ii)、SM49・SM50 は経路 (iv)、SM47 は Q33 の (a) の run、SM48 は Q33 の (b) の run。SM35・SM36 は G15 の run
(driver の pin file)。hang の 5 つのほかはどれも event で殺す (cap は H のまま)。どの変異の run も scratch の loader を残し得るので、
§4.4 の cleanup が scene の run ごとに後始末する。**signal を送る前に red が決まる run (SM13・SM23・SM25・SM38) は、`_launch` が猶予を
待たずに scratch driver の group を SIGKILL する** (§4.4、draft 4.10、PM 1653 (5) の case 4)。kill の判定は変わらない (下の表の理由の引数)。

**番号 (draft 4.12)**: 足す 6 個は SM47〜SM52 — SM1〜SM46 は使用済みか退役 (SM27 と下の 11 個) で、follow-up が同じ番号で足す 11 個とも
重ならない。pin の番号 Q33 は、この plan・umbrella・PR-a plan・種の memo (follow-up が保つ Q28・Q31・Q32 を含む) のどれにも無い次の番号
(4 つの memo の Q の最大は Q32、`/usr/bin/grep -oE '\bQ[0-9]+\b'`、2026-12-08。tree の `git grep -nwE 'Q3[3-9]|SM4[7-9]|SM5[0-9]'` は 0 件)。

**follow-up に移った番号 (draft 4.11、PM 1654)**: SM29・SM30・SM31・SM33・SM34・SM40・SM41・SM43・SM44・SM45・SM46 の 11 個は job control の
変異で、slot `#11-tools-test-job-control-parity` (§11) の PR が同じ番号で足す。PR-b の `SM_MUTANTS` には載らず、PR-b はこの番号を
ほかの変異に使わない (退役。SM27 と同じく、記録の読み違いを避けるため)。

| Id | 変異 (振る舞い) | 殺す pin | File |
|---|---|---|---|
| SM2 | J を無視して直列に走らせる | Q15 (i)、cap = H_m (`a` の `b` の印の待ちが H_m で尽きて red、`hung:` の名指しを見る。変異の側でだけ尽きる) | sched |
| SM3 | 上限を守らない (全部を一度に起動) | Q15 (ii)。極端な負荷で 3 番目の起動が 5 s を越えると生き残り得る (偽の緑の向きだけ) | sched |
| SM4 | 終わった順に block を出す | Q16 | sched |
| SM5 | 出力を捕まえずに流す (block にしない) | Q16 (連続性と stderr の位置) | sched |
| SM9 | 中断で loader を止めずに抜ける | Q19 (ii) の (3) (`b` に SIGINT が届かず `KeyboardInterrupt` の印が無い。driver が終わった後の event で、cap は H のまま。残った `b`・`c` は §4.4 の run ごとの後始末が止める) | interrupt |
| SM10 | `PYSUITES_JOBS` を loader に渡す | Q20 | sched |
| SM11 | 不正な `PYSUITES_JOBS` を黙って既定にする | Q20 | sched |
| SM13 | bash 部を `exec` しない形に戻す (driver を bash の子として走らせる。find は draft 4.6 の最後の行 `exec python3 -I "$root/scripts/python_suites_driver.py" run`) | Q22 (1) (経路 (ii) の scene、signal の前の callback で偽。hang を待たないので cap は H のまま。signal を送る前の red なので、`_launch` は猶予を待たずに bash と driver の group を SIGKILL する、§4.4、draft 4.10) | interrupt |
| SM16 | driver が loader を止める前に tmp を消す | Q22 (2) | interrupt |
| SM17 | 猶予の後の SIGKILL を送らない | Q19 (ii)、cap = H_m (`b` が子の `wait` で止まり driver が終わらない。`_launch` の H_m が尽きて red) | interrupt |
| SM18 | 中断時に走っていた member の途中の block を出さない | Q19 (`b` の 1 行) | interrupt |
| SM23 | 止める signal の集合 `STOP_SIGNALS` から SIGQUIT を外す (PM 1644。draft 4.8: 外れた SIGQUIT は block も `attend` もされない) | Q25 (経路 (iv) の scene。signal を送る前の印 (d1) で SIGQUIT が block の集合に無いので red。kill の判定は (d1) の印の message (`(d1) SIGQUIT is not blocked`) で、`assertMutantKilled` の理由の引数で見る (構文の誤りや別の assert の red では数えない、実装前の曖昧点 5)。SIGQUIT は送られず、どの process も SIGQUIT で死なない (§6 の「crash report を作らない」、draft 4.6、PM の条件 (b))。event で cap は H。signal を送る前の red なので、scratch driver は `_launch` が猶予を待たずに SIGKILL で止め (§4.4、draft 4.10。draft 4.9 までは SIGINT を継いで無視する driver を猶予 + 余裕だけ待ち切っていた)、残った loader は §4.4 の後始末が止め、tmp は scene の `TMPDIR` の下にあって pin の tmpdir の後始末が消す (draft 4.5、MIN-9)。draft 4.5 までの殺し方 (SIGQUIT を送り、既定の動作で死んだ driver の status を見る) は macOS で run ごとに crash report を 1 つ書いた) | interrupt |
| SM25 | 起動時に SIG_IGN を継いだ止める signal も扱う (draft 4.5、MIN-3。draft 4.10 の follow-up の形: 設定の文 1a の条件を外し、4 つすべてを `HELD` に入れる — 無視を継いだ signal も block され、文 2 が SIGINT を SIG_DFL にする。draft 4.8 の形は「文 2 の条件を外す」で、条件が 1a の 1 か所になったので置き直した) | Q25 (経路 (iv) の scene。印 (d1) で block の集合に SIGHUP があるので、signal を送る前に red。macOS では block した SIG_IGN の signal は保留にならず (A3)、振る舞いでは正しい driver と区別できないので、判定は block の集合の印。kill の判定は (d1) の印の message (`(d1) SIGHUP is blocked though inherited as ignored`) で、`assertMutantKilled` の理由の引数で見る (構文の誤りや別の assert の red では数えない、実装前の曖昧点 5)。event で cap は H。片付けは SM23 と同じ即時の SIGKILL) | interrupt |
| SM24 | 止める手順で生きている loader の group だけに signal を送る (終わった loader の group を飛ばす、PM 1645) | Q26 (Q22 の緑の run、cap = H_m。残した子が居なくならず `hung: leftover child` で red。子は §4.4 の後始末が止める) | interrupt |
| SM28 | 終わり方で最初の止める signal を自分に送らず、`128 + N` で exit する (draft 4.5 の形、PM 1650 (1)) | Q19 (1) (経路 (i) の scene、status が 130 で −2 でない。kill の判定は理由の引数 `(e2) status is 130,` — 末尾のコンマまで (4.12 re-review fixes の MIN-3、§6 の規則を SM42 と揃える)。event で cap は H) | interrupt |
| SM32 | bash 部が `exec` の前に run の directory を作る (draft 4.5 の順、PM 1650 (3)) | Q27 (2) (scene の `TMPDIR` に directory が残る。event で cap は H) | interrupt |
| SM35 | guard の copy の失敗で止まらずに走る (fail open、PM の条件 (a)) | G15 (3) (`member(s) in` の行が出る。event。guard の無い loader は exit 98 で拒否し run は exit 1 で終わるので (1) では殺せない — 実装 d1c1e7be で判明、G15 の assert は (3) を (2) より先に置く) | driver |
| SM36 | guard の copy の失敗で、作った tmp を消さずに exit 1 (PM の条件 (a)) | G15 (4) (scene の `TMPDIR` に directory が残る。event) | driver |
| SM37 | 終わり方の段 1 (`RLIMIT_CORE` の soft を 0 にする、§4.3。focused re-review 4 の IMP-A から signal に依らず毎回) を落とす (draft 4.7、IMP-1。置き換えは `setrlimit` の文を `pass` にし、構文を保つ、focused re-review 2 の MIN-D) | Q25 (経路 (iv) の scene。launcher が soft を 1 にしているので、(d2) の印の soft が 1 のままで red。kill の判定は (d2) の印が soft = 1 であることで、`assertMutantKilled` の理由の引数 `(d2) RLIMIT_CORE soft is 1` で見る (どれかの red では数えない、実装前の曖昧点 5)。段 2・3 は残るので (d2) の disposition と block の組は正しい driver と同じ。SIGQUIT は block の下で `attend` が取り、終わりは差し替えた `os._exit` なので、どの process も SIGQUIT で死なない (§6 の「crash report を作らない」)。event で cap は H) | interrupt |
| SM38 | loader を、継いだ mask に戻さずに起動する (`Popen` に `_restore_mask` を渡さない。draft 4.8) | Q29 (経路 (i) の scene。`b` の mask に driver の `HELD` の 4 つが入り、signal を送る前に red。kill の判定は印 `(m1) loader mask is` を理由の引数で見る。event で cap は H。signal を送る前の red なので `_launch` は猶予を待たずに SIGKILL する (§4.4、draft 4.10。draft 4.9 までは、SIGINT を block したままの loader が猶予を使い切っていた)。残った loader は §4.4 の後始末が止める) | interrupt |
| SM39 | 終わり方の段 3 で、N が無い時に unblock しない (保留の止める signal を届かせずに exit する。draft 4.8、§4.3 の表の (c)) | Q30 (1) (status が 0 で −15 でない。kill の判定は印 `(e1) status is` を理由の引数で見る。event で cap は H) | interrupt |
| SM42 | 終わり方の段 3 で、N がある時も `HELD` のすべてを unblock する (draft 4.9、MIN-3。「driver は必ず N で死ぬ」を壊す) | Q30 の N がある側 = Q19 (1) (経路 (i) の scene。段 1 の直前に保留になった SIGHUP が SIGINT と同時に届き、status が −1 で −2 でない。kill の判定は理由の引数 `(e2) status is -1,` — 末尾のコンマまで (draft 4.12、code review の nit 9: `(e2) status is -1` は −15 の message の前方一致でもある、§6)。event で cap は H) | interrupt |
| SM47 | 猶予の打ち切りを消す (2 つ目の止める signal を取っても猶予を待ち続ける。draft 4.12、code review の IMP-2。置き換えは打ち切りの条件の文を、loop の残りの構文を保って消す) | Q33 (a) (scratch の `GRACE` は (g1) で 3600 s。`_launch` の cap = H_m が尽きて red、理由 `hung: scratch run after`。hang) | interrupt |
| SM48 | 猶予の打ち切りを、猶予に入った時の数との比較に戻す (`seen = Stops.count` を控えて `Stops.count > seen`、`6e02fed9` の形。draft 4.12、code review の IMP-1) | Q33 (b) (例外の経路で保留だった 1 つ目を猶予の最初の `attend` が取り、即座に打ち切る。`g` は印 2 の前に SIGKILL され、run が先に終わって red、理由 `(g3) run ended before g's second grace mark`。event で cap は H) | interrupt |
| SM49 | loader の `load` が SIGINT の handler を `default_int_handler` に戻さない (`signal.signal(signal.SIGINT, signal.default_int_handler)` を消す。draft 4.12、code review の IMP-3) | Q19 (6) (経路 (iv) の scene。loader は SIGINT の無視を継いだままで、`c` に SIGINT が届かず後始末の印が無い。理由 `(c1) c's cleanup mark is missing`。`c` は猶予の後の SIGKILL で止まるので、この run は猶予 5 s を払う。SIGQUIT は (d1) の確かめの後に 1 回で、終わりは (d2) の `os._exit`。event で cap は H) | interrupt |
| SM50 | loader が `KeyboardInterrupt` の後に `doCleanups()` を走らせない (その呼び出しを消す。draft 4.12、code review の IMP-3) | Q19 (6) (経路 (iv) の scene。`c` に `KeyboardInterrupt` は起きるが後始末の印が無い。理由 `(c1) c's cleanup mark is missing`。SIGQUIT の扱いは SM49 と同じ。event で cap は H) | interrupt |
| SM51 | 猶予の後の SIGKILL を、生きている loader の group だけに送る (`kill_loaders` の条件を「reap していない」から「終わりをまだ見ていない」(`_exit_status(proc) is None`) にする。SM24 の SIGKILL の半分だけ。draft 4.12、code review の nit 6) | Q26 (Q22 の緑の run、cap = H_m。SIGINT を無視する残した子が居なくならず `hung: leftover child` で red。子は §4.4 の後始末が止める。**実装の注意**: find は一意に — `if proc.returncode is None:` は `stop_loaders` と `kill_loaders` の両方に現れるので、`kill_loaders` の続く 1 行まで含める) | interrupt |
| SM52 | 止める手順の SIGINT を loader の group ではなく loader の PID に送る (`os.kill(pid, SIGINT)`。draft 4.12、code review の nit 6) | Q19 (5) (経路 (ii) の scene。`b` には届くが `b` の普通の子に届かず、SIGINT の印が無い。理由 `(s1) b's child has no SIGINT mark`。その子は猶予の後の group への SIGKILL で止まる。event で cap は H) | interrupt |

**SM にしないもの (draft 4.6)**:

- **SM27 は退役 (番号を再利用しない)**: 実装の commit `fd5e18cb` が足した変異 (`run ROOT TMP` が TMP を、自分の作った directory で
  なくても消す) は、その guard (`os.path.realpath(tmp)` が driver 自身の写しの 2 つ上の directory = bash が作った tmp と等しい時だけ消す) と kill の test (`scripts/test_python_suites_driver.py`
  の `test_SM27_mutant_is_killed`) とともに、(3) と同じ実装の commit で外す (driver の決定)。同じ scene を使う対の test
  `test_P5c_a_foreign_tmp_directory_is_left_alone` と、2 つが共に呼ぶ `foreign_tmp_scene` (どれも `scripts/test_python_suites_driver.py`、
  `66a0b88f` で 688〜715 行の 28 行) も同じ commit で外す (draft 4.7、MIN-6): scene は `run ROOT TMP` の形で driver を直接呼ぶので、
  TMP を引数に取らない `run` では成り立たず、守る性質 (作っていない directory を消さない) は下の構造で成り立つ。(3) の後の `run` は TMP を引数に取らず、
  消すのは自分の `mkdtemp` が返した path だけなので、「作っていない directory を消さない」は構造で成り立ち、壊す変異の find が
  残らない。SM27 の番号は後の変異に使わない (記録の読み違いを避けるため)。
- **job control の変異と、draft 4.6〜4.10 の「SM にしないもの」の 5 項** (SIGTTIN を集合から外す形、本物の端末の下の end-to-end、
  応じ方の読み直しと静止点 S1・S2 を落とす形、`attend` が渡す fd の取り違え、SIGCONT の取り方と読む順): follow-up に移した (§11 の
  slot、種の memo)。PR-b の driver には、壊す対象の code が無い。
- **取り除いた機構を狙う変異 (draft 4.8)**: 無い。draft 4.7 の handler・記録だけの flag・記録の読みの順・handler が呼ぶものの規則
  には SM が無く (§12 の 16 の tree の確かめだけだった)、機構ごと無くなったので、落とす SM も無い。SM23・SM25・SM37 は
  同じ性質を新しい機構の上の形に書き直した (上の表。SM31・SM34 は follow-up)。足したのは新しい機構が負う 2 つ: 子に継がれる mask (SM38) と、終わり方の
  unblock (SM39)。
- **止める手順の SIGINT だけを、終わった loader の group に送らない形 (SM24 の SIGINT の半分、draft 4.12)**: 置かない。終わった
  group の子が SIGINT で後始末をしたことを見るには、子の handler が driver の SIGKILL より先に走る必要があり、生きている loader が
  すぐ終わる経路では猶予が即座に終わるので、時刻に依る (§6 の時間の規則)。SIGKILL の半分は SM51、両方は SM24 が殺す。
- **保留が集合であることの 2 つ (同じ番号の畳み込み、1 周の中の違う番号の順、§4.3 の非主張)**: 置かない。区別には 50 ms の中の
  2 つの signal の時刻が要る (§6 の時間の規則)。
- **`attend` を reap の間や loader の起動の間に呼ぶ形、handler を足す形、停止 signal を block する形**: 変異にしない。§12 の 16 が
  tree で確かめる (`attend` を呼ぶ所は 2 つ — 2 つの loop の先頭、1 周に 1 回で先頭だけ。`signal.signal` は 2 つ、`threading` なし、
  driver の file に停止 signal と SIGCONT の名前が無い)。

---

## §7 Layering check / scope

**VM host/ / ECS-native**: 対象外 (`crates/` に触れない)。

**変更する file** (実装 PR の `git diff --name-only origin/main...HEAD` の見込み): `scripts/python-suites.sh`、`scripts/python_suites_driver.py`、
`scripts/test_python_suites_sched.py` (NEW)、`scripts/test_python_suites_interrupt.py` (NEW)、`scripts/test_python_suites_member.py` (Q14 の `PYSUITES_JOBS` の明示と `=2` の形、
Q17 (c2) の確かめ方の置き換えと、その landed の comment を §6.1 の Q17 の行に向け直すこと、Q21 の jobs 行、SM の閉じた列、§6.3)、
`scripts/python_suites_fixtures.py`、`scripts/test_python_suites_driver.py` (G15・G16)、`.github/workflows/ci.yml` (comment だけ)、
`docs/plans/2026-07-citation-hygiene-Aiii-suite-scheduler.md` (改訂注記)、この memo と umbrella (landing の記録)。
draft 4.10 の `scripts/test_python_suites_jobcontrol.py` と `scripts/python_suites_scenes.py` は作らない (draft 4.11。前者は follow-up の PR)。
`scripts/python_suites_guard.py` (#916) は変更しない (guard は loader の中の性質で、中断と並列に関わらない。§2 J2 × J5)。

**1000 行の確認 (M3)**: `278a6d62` で `scripts/python-suites.sh` 772 行、`scripts/python_suites_fixtures.py` 410 行、
`scripts/test_python_suites_member.py` 371 行 (`wc -l`)。PM 1643 の見込み (base 858 行 + PR-b で 985〜1030 行) は #916 が
guard を移して 86 行減らした後の base で次のとおり置き直す。`scripts/python-suites.sh` への追加の見込み (部分ごと):

| 部分 | 行 |
|---|---:|
| header step 4 (§4.1 の案文の差分、(a) の契約の 1 文を含む) | +7 |
| header INTERRUPTION (§4.3 の案文。draft 4.4 で SIGQUIT・SIG_IGN・終わった group の文) | +17〜19 |
| header の `exec` の 1 文 | +2〜3 |
| bash 部の `pin_err` と trap (`exec` の直前の削除) | +4〜6 |
| `PYSUITES_JOBS` (検査・既定・jobs 行・loader の環境から落とす) | +13〜19 |
| scheduler (J 個の枠、(root, member) 順の起動) | +30〜45 |
| 順の解放 | +8〜12 |
| 中断の処理 (signal → SIGINT → 猶予 → SIGKILL → reap) | +30〜40 |
| 中断の報告 (途中の block と 2 種の `interrupted`) | +10〜13 |
| tmp の削除 (driver の終わり方のすべて) | +5〜8 |
| loader の SIGINT の handler の復元 | +4〜5 |
| 止める signal 4 種と継いだ SIG_IGN (draft 4.4、PM 1644) | +2〜4 |
| 終わりを reap せずに見る (50 ms の poll と `WNOWAIT`、draft 4.5) と、正常な終わり方の止める手順 (draft 4.4、PM 1645) | +12〜20 |
| 計 | +144〜201 |

上の表 (draft 4.4) の見込みは 772 + 144〜201 ≈ 916〜973 行だった。**置き直し (draft 4.5、MIN-8)**: 実装の WIP (`229249f7` の
作業 tree、未 commit) は既に **997 行**で、見込みの上端を越えている。WIP が既に持つもの: scheduler・順の解放・中断の手順と報告・
tmp の削除・loader の SIGINT の復元 (`1c48577d`・`dcdad7fa` までで 973 行) に加えて、delta 6 のうち継いだ SIG_IGN の規則、
`WNOWAIT` で終わりを見る `_exit_status`、止める手順を終わり方のすべてに当てること、`killpg` の `ESRCH`・`EPERM` の無視、header の
INTERRUPTION のその文 (+24)。delta 6 と draft 4.5 で残るもの: `STOP_SIGNALS` への SIGQUIT (+0〜1)、header の signal の列挙に
SIGQUIT (+0〜1)、`EPERM` を無視する理由の comment (§4.3.1、+1〜3)。よって **998〜1002 行で、上端は 1000 を越える**。分割の
seam の候補: Python の driver の heredoc (`<<'PY_DRIVER'`、WIP の 243〜983 行、約 740 行) を `scripts/python_suites_driver.py` に
移し、bash 部が `$tmp/driver/` に copy する形 (#916 が guard の heredoc を `scripts/python_suites_guard.py` に移した先例と同じ
cohesion: bash 部 = 起動と tmp の用意、driver = Python の 1 つの program)。**分割するか・どの PR でするか (#916 のような standalone
の prereq か) は scope の問いで PM に上げる** (§10、この memo は決めない)。`held_proxy_socket` の docstring の書き換え (§4.6) は
行数を変えない見込み。`scripts/python_suites_fixtures.py` は `_launch` の中断経路と `PIN_FILES` の 2 行、2 つの pin file が共に使う
helper (cap の変換、記録した group の cleanup、一時名 + `os.replace` の書き方、§4.6) で 410 + 約 25〜40 ≈ 435〜450 行。

**置き直し (rebase onto `003aaef3`、#917)**: #917 が driver の heredoc を `scripts/python_suites_driver.py` に移した (上の分割の
seam、PM 1646)。上の表の driver の部分は driver の file に、bash 部と header の部分は `scripts/python-suites.sh` に入る。実装の
後の行数 (`wc -l`): `scripts/python-suites.sh` 267 行、`scripts/python_suites_driver.py` 747 行で、どちらも 1000 から遠い。
`scripts/python_suites_fixtures.py` は 648 行 (上の見込み 435〜450 を、記録した group の後始末・launcher・
`mutated_texts` と 3 つの変異の行で越えた)。

**draft 4.6 の差分 (推定、PM 1650 とその条件 2 つ。基準は `fd5e18cb` の `wc -l`)**: `scripts/python-suites.sh` (266 行) は header の
INTERRUPTION (+7〜9) と冒頭の段落 (±0〜2)、bash 部から `mktemp -d`・`mkdir`・2 つの `cp` の塊が抜ける (−10〜−14、driver の file の有無の
確かめは残る) ので、約 259〜265 行。`scripts/python_suites_driver.py` (760 行) は source の読み (+3〜5)、tmp を作ることと 2 つの copy
(1 つの関数、fail closed、+12〜18)、終わり方 (+6〜9)、job control の停止 (3 つの集合・期間・その場で応じることと起動の区間・猶予の
ずらし、+26〜38) が増え、`linecache` の保持と rmtree の guard が抜ける (−5〜−8) ので、約 800〜825 行。
`scripts/test_python_suites_interrupt.py` (287 行) は Q27 の scene、Q28 の 2 つの stage、`tick` を見る scratch の member の待ち、経路 (iv)
の差し替え (d1)・(d2)、crash report の確かめ (r1)、7 つの kill で約 +90〜140 (約 377〜427 行)。`scripts/python_suites_fixtures.py`
(664 行) は `_launch` の process group の形と SIGCONT、launcher の job control の停止 3 つ、SM28〜SM36 の 9 行、SM27 の行の削除で約
+15〜30 (約 680〜695 行)。`scripts/test_python_suites_driver.py` (896 行) は G15・G16 の assert (+8〜14) と SM35・SM36 の kill (+8〜12)、
`foreign_tmp_scene`・`test_P5c_a_foreign_tmp_directory_is_left_alone`・`test_SM27_mutant_is_killed` の削除 (−28、`66a0b88f` の 688〜715 行。
draft 4.7、MIN-6。draft 4.6 は −15〜−25 で `test_P5c_a_…` を数えていなかった) で約 884〜894 行。どれも 1000 を越えない
(`scripts/test_python_suites_driver.py` は 1000 まで 100 行以上残る)。
**draft 4.7 の差分 (推定)**: `scripts/python_suites_driver.py` は終わり方の送り直しを 1 文に、reap の区間を記録だけの区間に入れる
(±0〜4、約 800〜829 行)。`scripts/test_python_suites_interrupt.py` は (d1) の soft の assert、(d2) の組の assert、`.ips` の parser の
literal の対照、SM37 の kill で約 +12〜20 (約 389〜447 行)。`scripts/python_suites_fixtures.py` は launcher の soft の引数 (経路 (iv)
だけ 1。hard が 0 の確かめは pin の側の launch の前、§4.4) と SM37 の行で約 +4〜7 (約 684〜702 行)。どれも 1000 から遠い。

**draft 4.8 の差分 (推定、PM 1651)**: `scripts/python_suites_driver.py` は、draft 4.7 が見込んだ handler の機構 (止める signal と job
control の停止の 2 つの handler、記録だけの区間の flag 3 つ、記録の読みの loop、handler の入れ直し、終わり方の段 2 の戻し) の代わりに、
設定の 2 文・`_restore_mask`・`attend` (約 20〜25 行)・終わり方の段 2・3 を持つ。実装の head `32e10e86` の tree は draft 4.7 の handler の
機構をまだ持たない (760 行、`_Stop` と `_on_stop_signal` の 17 行だけ) ので、比べる先は draft 4.7 の見込み (約 800〜829 行): handler の
機構の見込み分が要らなくなり、正味は約 −10〜+5 (約 790〜834 行)。`scripts/test_python_suites_interrupt.py` は Q29 の assert、Q30 の
scene、(d1)・(d2) の印の block の集合、SM38・SM39 の kill で約 +25〜40 (約 414〜487 行)。`scripts/python_suites_fixtures.py` は launcher の
unblock と SIGUSR1 の引数、SM38・SM39 の行で約 +6〜10 (約 690〜712 行)。どれも 1000 から遠い。

**draft 4.9 の差分 (推定、PM 1652)**: `scripts/python_suites_driver.py` は述語 `_background_tostop`、`_pend_tostop` と状態、静止点
S1・S2 の呼び出し、応じ方の 4 の loop、flush の best-effort、文 1 の条件で約 +18〜28 (約 808〜862 行)。
`scripts/test_python_suites_interrupt.py` は Q28 の stage (iii) と述語の差し替え、経路 (i) の段 1 の直前の差し替え、Q31 の helper
(pty、2 process)、SM40〜SM44 の kill で約 +70〜110 (約 484〜597 行)。`scripts/python_suites_fixtures.py` は launcher の
`SIG_SETMASK` と SM40〜SM44 の 5 行で約 +8〜12 (約 698〜724 行)。どれも 1000 から遠い。

**draft 4.10 の差分 (推定、PM 1653)**: `scripts/python_suites_driver.py` は `HELD` の SIGCONT、`_settle` (SIGCONT を取る 2 文・状態の戻し・
止める signal の条件)、`attend` と `_pend_tostop` の `fds` の引数、述語の例外と評価の順で約 +10〜16 (約 818〜878 行)。pin の 2 つの file と
fixtures は割り直す: `q19_scene`・`q22_scene` の builder と scratch の member の text (`fd5e18cb` の interrupt の file で 42〜140 行と
172〜255 行の約 180 行。draft 4.6〜4.10 の `tick`・6 member の tree・差し替えの引数の分を足して約 220〜260 行の見込み。stage の callback は jobcontrol の file に置き、builder は受け取るだけ) が helper module `scripts/python_suites_scenes.py` に移る (draft 4.10 の follow-up。draft 4.10 は fixtures)。
`scripts/test_python_suites_interrupt.py` (止める経路: 4 経路・Q22 の 2 run・Q27・Q30 の呼び出しと assert、(r1)、13 の kill) は
約 240〜320 行、`scripts/test_python_suites_jobcontrol.py` (3 経路の stage、Q31 の helper、Q32、12 の kill) は約 280〜380 行。
`scripts/python_suites_fixtures.py` は draft 4.9 の見込み (約 698〜724 行) に即時の片付けの区間の印と `_launch` の分岐 (+8〜15)、
SM45・SM46 の 2 行、`PIN_FILES` の 2 行を足して **約 710〜745 行**。**`scripts/python_suites_scenes.py` (NEW、helper module。draft 4.10 の
follow-up、driver の決定 1)** は builder の約 220〜260 行に docstring と import の約 15〜25 行で **約 235〜285 行**。どちらも 1000 から遠い。
draft 4.10 は builder を fixtures に置き (PM 1653 (5))、その見込みは約 930〜1000 行で上端が 1000 に届いた。file を線の上に計画しない
(CLAUDE.md の 1000 行の規則: cohesion の seam があれば先に割る) ので、seam を先に採った: 「中断と job control の scene」(scratch の member の
text、`q19_scene`・`q22_scene` とその helper) は、fixtures の残り (driver の load、`DriverCase`、`_launch`、変異の表) と別のまとまりで、
使うのは 2 本の pin file だけ。PM 1653 (5) が決めたこと (builder は 1 つで、2 本の pin file に複製しない) は保ち、置き場だけが fixtures から
helper module に変わる (§4.6)。同 follow-up の残りの差分: `scripts/python_suites_driver.py` は設定の文 1a と `HELD` との交わり
(`sigpending() & HELD`、`JOB_HELD`、`_pend_tostop` の条件) で約 +3〜6 (約 821〜884 行)、`scripts/python-suites.sh` の header は
INTERRUPTION の「無視を継いだ signal」の文の書き直しで +1 行と、pins の段落の helper module の名前 (行は増えない見込み)、
`scripts/test_python_suites_driver.py` は P6 の helper の対照の集合に scenes を足す (同じ行の中)。
**draft 4.11 の置き直し (推定、PM 1654)**: 上の draft 4.6〜4.10 の差分は当時の記録で、job control・`jobcontrol` の member・scenes の分は
follow-up に移った。基準は branch の head の tree (`wc -l`、2026-12-08): `scripts/python-suites.sh` 266 行、
`scripts/python_suites_driver.py` 760 行、`scripts/python_suites_fixtures.py` 664 行、`scripts/test_python_suites_interrupt.py` 287 行、
`scripts/test_python_suites_sched.py` 238 行、`scripts/test_python_suites_driver.py` 896 行。

| File | 増えるもの・減るもの | 見込み |
|---|---|---:|
| `scripts/python_suites_driver.py` | source の読み (+3〜5)、tmp を作ることと 2 つの copy (+12〜18)、設定の 3 文と `_restore_mask` (+8〜12)、`attend` (止める signal だけ、+8〜12)、終わり方の 4 段・例外の traceback・best-effort の flush (+14〜22)。`_Stop`・`_on_stop_signal` (−17)、`linecache` の保持と rmtree の guard (−5〜−8)、`CalledProcessError` の枝 (−3〜−5) | 約 780〜805 行 (draft 4.10 の見込みは約 821〜884) |
| `scripts/python-suites.sh` | header の INTERRUPTION が §4.3 の案文で 40 行 (今の tree の同じ小節は 17 行、+23)、冒頭の段落 (±0〜2)。bash 部から `mktemp -d`・`mkdir`・2 つの `cp` (−10〜−14) | 約 275〜281 行 |
| `scripts/test_python_suites_interrupt.py` | builder と scratch の member の text は今のまま中にある (約 180 行)。Q27 の scene (+15〜25)、Q30 の scene と経路 (i) の差し替え (+18〜28)、経路 (iv) の差し替え (d1)・(d2) と印の assert (+25〜40)、crash report の (r1) と parser の対照 (+45〜70)、Q29 の assert と pid の file の mask (+6〜10)、signal の前の区間の印と 3 つの pid の file の待ち (+4〜8)、SM28・SM32・SM37・SM38・SM39・SM42 の kill (+36〜54) | 約 440〜530 行 |
| `scripts/python_suites_fixtures.py` | `_launch` の即時の片付け (+8〜15)、launcher の `SIG_SETMASK` と soft の引数 (+7〜12)、SM28・SM32・SM35〜SM39・SM42 の 8 行と SM27 の行の削除 (+7〜12)、理由の引数 (±0〜3) | **約 685〜710 行** |
| `scripts/test_python_suites_driver.py` | draft 4.7 の見込みのまま (G15・G16、SM35・SM36、`foreign_tmp_scene` などの削除) | 約 884〜894 行 |

**draft 4.12 の置き直し (`6e02fed9` の実際の行数から)**: driver 849 行 (打ち切りの条件・`JOBS_RE`・`'ab'`・`finish` の `None` で ±0〜3)、
header の INTERRUPTION は 40 → 47 行 (SIGINT の例外と打ち切りの文、限界 (vi)・(vii) の 6 行、+7)、interrupt の pin file 565 行に Q33 の
builder・member・2 つの差し替え (+60〜90)、Q19 (5)・(6) と `c`・`b` の子・Q22 の子の text (+10〜18)、SM47〜SM52 の kill (+15〜25) で
**約 650〜700 行** (実測は interrupt 741 行・fixtures 761 行 (`72578969`)。見込みの上端を越えたが 1000 から遠く、builder の置き場の判断は変わらない)、fixtures 727 行に `_launch` の `KeyboardInterrupt` の即時の片付け (+3〜6)、SM47〜SM52 の 6 行 (+12〜20) で **約 742〜753 行**、
guard の file は header の 1〜2 行。どれも 1000 に届かない。

どれも 1000 から遠い。**scenes は作らない (1000 行の規則の確認)**: draft 4.10 の follow-up が `scripts/python_suites_scenes.py` を
分けたのは、2 本の pin file が使う builder を fixtures に置くと見込みが約 930〜1000 行になるためだった。job control の builder の分
(stage の引数、`tick`、6 member の tree、述語の差し替え) が抜け、使う member が 1 本に戻ったので、builder は今の tree のとおり interrupt の
pin file に残る: fixtures は約 742〜753 行 (上の draft 4.12 の置き直し) で、1000 まで約 250 行ある。仮に builder (Q33 の分を含めて約
250〜310 行) を fixtures に置くと約 990〜1060 行で 1000 に届き得るので、builder は interrupt の pin file に残す (決定は変わらない。
scenes を分ける理由にもならない、§4.6)。

**新しい pin file の行数 (draft 4.2、推定)**: 比べる先は PR-a の `scripts/test_python_suites_member.py` (371 行で Q14・Q17・Q18・Q21 と
11 の変異の kill)。`scripts/test_python_suites_sched.py` は 4 つの scene (Q15 (i)・(ii)、Q16、Q20) と 6 の変異で約 250〜330 行、
`scripts/test_python_suites_interrupt.py` は Q19 の 4 経路と Q22 の 2 run (scratch の member が handler・子・pid の file を持つので
scene 1 つが長い) と 8 の変異 (Q25・Q26 は同じ run に当てる assert) で約 330〜430 行 (draft 4.4)。どちらも 1000 行から遠く、seam は §6 冒頭のとおり scene の共有の有無。

**One issue, one way**: 並列の機構は driver の scheduler 1 つ、J の規則は 1 つ、signal の入口は 1 つ、`exec` の後の tmp の
削除の場所は 1 つ。直列の経路は別に残さない (`PYSUITES_JOBS=1` は同じ scheduler の J = 1)。

---

## §8 Budget — 時間の見積り・測定・timeout

### §8.1 見積り (member の time 行から、開始は (root, member) 順)

方法 (draft 2 と同じ): member ごとの測定時間を (root, member) 順に J 個の枠へ詰める (空いた枠に次の member を入れる)。
待ち・起動の費用・負荷による伸びは入れない。入力は 2 つで、どちらも**直列の run での測定**、表の wall は**推定**。

- **Linux**: PR-a の run 47841918875 (`Python suites` job、`ubuntu-24.04`、PR head `c042a988`、merge `e3c05334`) の 21 本の
  `python-suites: time` 行。合計 337.3 s、wall 行 337.4 s、job の end-to-end 346 s。最長は `test_plan_memo_umbrella_check.py`
  111.6 s、次が admission 108.2 s。
- **macOS**: M1 (a) (`m1a.log`、`7936eafd`、python 3.15.2、10 コア) の 20 本の時間。合計 786 s、admission 350.2 s。PR-a が
  足した `test_python_suites_member.py` は M1 に無いので、Linux の 13.8 s を `test_python_suites_driver.py` の比 (12.57 / 8.6)
  で伸ばした約 20 s を入れた (推定。21 本の合計 806 s。どの J でも critical path に乗らない)。PR-a の local の直列 run
  (`23d7d824`、tools-test 単独) は 781 s で、M1 (a) と同じ水準 (member ごとの値は無い)。

| J | Linux: admission の開始 | Linux: 見積りの wall | macOS: admission の開始 | macOS: 見積りの wall | 根拠 |
|---|---:|---:|---:|---:|---|
| 1 (直列) | 153 s | 337 s (測定 337.4) | 236 s | 806 s (M1 (a) の 20 本で 787、PR-a の local で 781) | 合計 |
| 2 (Linux の runner の見込みの既定) | 32 s | 約 169 s | 116 s | 約 466 s | `.claude/tools` の root の長い member が先に枠を取る |
| 3 | 11 s | 約 120 s | 30 s | 約 380 s | |
| 4 | 10 s | 約 118 s | 24 s | 約 374 s | |
| 5 (local の既定) | 1 s | 約 112 s | 1 s | 約 351 s | 2 つの速い枠が `_webref` を流し、githooks の 2 本がすぐ始まる |

上の表は今の 21 本だけで、この PR が足す 2 本の pin の member を含まない。**新しい member の見積り (draft 4.3。部分の数え方は draft
4.1 の IMP-A のものを、§6 の割り方で 2 つの file に配り、draft 4.3 で SM9 の H_m を外して猶予の費用を足した)**: 部分ごと (Linux、すべて推定。測定は上の 21 本の time 行だけ):

| 部分 | sched (秒) | interrupt (秒) |
|---|---:|---:|
| 固定の待ち: sched = Q15 (ii) の窓 2 回 (10) と SM3 の窓 (5)。interrupt = Q19 (ii) の猶予 (5)、SM16・SM18 の猶予 (5 + 5)、`_launch` の中断経路の SIGINT → 猶予 + 余裕 → SIGKILL を払う SM13 (Q22 (1) の assert が callback を抜ける時) と SM17 (H_m が尽きた後) (各 5〜7.5、計 10〜15、MIN-e) | 約 15 | 約 25〜30 |
| hang で殺す変異 × H_m (20 s): sched = SM2、interrupt = SM17 (SM9 は Q19 (3) の event で殺すので払わない、IMP-1) | 約 20 | 約 20 |
| scratch run の数 (pin 本体: sched 12 = Q15 (i) 2・(ii) 1・Q16 2・Q20 7、interrupt 6 = Q19 4・Q22 の緑と red。変異: interrupt 5 = 各 1 つの経路 (ii) の scene、sched は残りの約 21 = SM10・SM11 が Q20 の 7 run ずつ、SM2・SM4・SM5 が 2、SM3 が 1) × 1 回 0.3〜0.5 s (PR-a の run の `test_python_suites_driver.py` 8.6 s と `test_python_suites_member.py` 13.8 s から) | 33 回、約 10〜17 | 11 回、約 3〜6 |
| 計 (下端は部分の和の下端。上端は部分の和の上端 (sched 52、interrupt 56) に、負荷の下の interpreter の起動の揺れの余裕 (sched +8、interrupt +14、draft 4.2 の幅を引き継いだ推定) を足した値) | **約 50 (45〜60)** | **約 52 (48〜70)** |

部分の和は sched 45〜52、interrupt 48〜56 (draft 4.2 の interrupt の下端 55 は部分の和の下端 58 を下回っていた、MIN-f)。
2 本の和は約 102 s (93〜130)。draft 4.2 の約 110 s から、SM9 の H_m (−20) と SM13・SM17 の猶予の費用 (+10〜15) の差だけ
減った。割っても仕事は減らない (割って変わるのは開始の時刻だけ)。scratch run の数の file ごとの内訳は draft 4.1 が記録しなかったので、
上の配り方 (変異の scene の run の数) は推定。macOS は driver の pin の比 (12.57 / 8.6) で伸ばして sched 約 73 s (66〜88)、interrupt
約 76 s (70〜102) (固定の待ちも同じ比で伸ばすので、macOS の値は高めの側)。H_m を置かずに H で殺すと、hang の
変異 (draft 4 の数え方で SM2・SM9・SM13×2・SM17) だけで 5 × 120 = 600 s 足される (IMP-A が指摘した形)。draft 4.1 は H_m に加えて、
SM13 を signal の前の Q22 (1) で殺し (hang を待たない、2 × H_m = 40 s)、draft 4.3 は SM9 を Q19 (3) の event で殺し (H_m の 20 s を払わない)、SIGKILL の経路を Q19 の経路 (ii) だけに置き (猶予 3 回 =
15 s)、Q22 を Q19 の run に当てた (4 run、約 20 s) (§6.2・§6.3)。

2 本は scripts の root で `(root, member)` 順に並ぶ: `test_python_suites_driver.py` → **interrupt** → `test_python_suites_member.py`
→ `test_python_suites_regime.py` → **sched** → `test_tracked_tool_config.py`。上と同じ詰め方で 2 本を入れた 23 本の見積り (wall は
両方の幅の下端・中央・上端で詰めた値):

| J | Linux: interrupt / sched の開始 | Linux: 見積りの wall | macOS: interrupt / sched の開始 | macOS: 見積りの wall |
|---|---:|---:|---:|---:|
| 1 | 314 / 389 s | 約 439 s (430〜467) | 776 / 881 s | 約 955 s (942〜996) |
| 2 | 154 / 183 s | **約 233 s (228〜243)** | 310 / 415 s | 約 488 s (475〜529) |
| 3 | 83 / 126 s | 約 176 s (171〜186) | 136 / 242 s | 約 380 s (admission) |
| 4 | 41 / 67 s | 約 118 s (118〜127) | 100 / 134 s | 約 374 s (admission) |
| 5 | 22 / 43 s | 約 112 s (umbrella-check) | 53 / 102 s | 約 351 s (admission) |

読み: Linux の J = 2 の wall は draft 4.1 の 1 本の見積り約 278 s (268〜302) から約 233 s (228〜243) に下がる (約 45 s)。critical
path は依然として遅く始まる member で、今は sched (約 183 s に始まり約 233 s に終わる)。interrupt は約 154 s に始まり約 206 s に
終わる (draft 4.3、幅 202〜224 s) ので、interrupt 単独が最長で遅く始まる形ではない。interrupt は J = 2 の critical path に乗らないので、
draft 4.3 の interrupt の変化 (約 60 → 約 52 s。SM9 の H_m −20、MIN-e の猶予 +10〜15) は J = 2 の wall を動かさず (約 233 s のまま)、
interrupt の終わりを約 214 → 約 206 s に、J = 1 の wall を約 447 → 約 439 s にするだけ。sched を含めない 21 本の約 169 s には
戻らない (2 本の和 約 102 s が 2 つの枠に足されるので、J = 2 では約 64 s 延びる)。local (macOS、J = 5) の見込みは変わらない (約 351 s、§5 の 1。
admission で決まる)。macOS の J = 2 は admission の 350 s が枠を占めるので割っても縮まない (約 488 s。sched が interrupt と同じ枠で後に続くので、
interrupt の短縮の分だけ早まる)。

下限は最長の member: Linux は umbrella-check の 111.6 s、macOS は admission の 350 s。macOS で nextest と同時の場合、
admission は M1 (b) で 1.11 倍だったので、J = 5 の wall は約 390 s の見込み。PR-a の local の `mise run ci` の中の tools-test は
約 920〜1015 s: 出典は PR-a の branch での local の `mise run ci` 3 回 (macOS、CI の全 task と同時) の tools-test の wall
920.2 / 975.3 / 1014.7 s (同じ branch の `23d7d824` の tools-test 単独は 781.4 s)。#916 の local の `mise run ci` (`278a6d62` の
親で、CI の全 task と同時) では 975.0 s。どれも cargo と重なった値で、§8.2 の critical path と並べる。

**R4 の見込み (draft 4.2)**: runner の J が 2 なら、member の wall は約 233 s (228〜243、2 本を含む)、job の end-to-end は
約 346 − 337 + 233 ≈ **242 s** (237〜252)。§8.3 の `ceil(4 × t)` は約 **17** (16〜17) で 24 を越えない見込み。draft 4.1 の約 287 s / 20
は 1 本の member の見積り、draft 4 の約 178 s / 12 は新しい member を入れていなかった。測定は PR-a の run の time 行・wall 行・job の
end-to-end だけで、新しい 2 本の秒とその詰め方の結果はすべて推定 (R4 で置き直す)。

**draft 4.4 の差分 (推定。上の 2 つの表は draft 4.3 の値のまま)**: Q25・Q26 は pin 本体の scratch run を足さない (Q19・Q22 の run に
当てる)。正常な終わり方の止める手順は生きている loader が居ないので猶予を払わない。足すのは interrupt の変異の run 2 つだけ:
SM23 (経路 (iv)、driver が既定の動作で終わるので猶予なし、0.3〜0.5 s) と SM24 (Q22 の緑の run、hang で H_m = 20 s)。interrupt は
約 52 → **約 73 s (69〜91)** (Linux)、macOS は同じ比で約 107 s (101〜133)。Linux の J = 2 では interrupt は critical path の外の枠
(約 154 s に始まる) にあり、終わりが約 206 → 約 227 s になる。sched は別の枠で約 233 s に終わるので、wall は
**約 233〜254 s** (下端: その枠で interrupt の後に続く `test_tracked_tool_config.py` が 6 s 以内で sched の終わりを越えない時。
上端: 延びた 21 s が全部 critical path に乗る時。その member の time 行はこの memo に無いので幅で書く)。J = 1 は約 460 s
(451〜488)、macOS の J = 2 は sched が interrupt と同じ枠で後に続くので約 519 s (506〜560)、macOS の J = 5 は admission で決まり
約 351 s のまま。R4 は約 242〜263 s、§8.3 の k は約 17〜18 で 24 を越えない見込み。どれも R4 で置き直す。

**draft 4.5 の差分 (推定、上の 2 つの表と draft 4.4 の差分に足す)**: Q16 の member `c` (IMP-2) は Q16 の 6 run (pin 本体 2、SM4・SM5
各 2) に loader を 1 つずつ足す (Linux 1 つ約 0.05〜0.15 s、`a` の待ちは `c` の起動で終わるので待ちは増えない): sched は約 50 → **約 51 s
(45〜61)**、macOS 約 74 s (66〜90)。SM25 (MIN-3) は経路 (iv) の変異の run 1 つで、経路 (iv) に SIGINT を無視する子は無いので猶予は
すぐ終わる (+0.3〜1 s): interrupt は **約 74 s (69〜92)**、macOS 約 108 s (101〜135)。**macOS の J = 1 は draft 4.4 で置き直して
いなかった** (MIN-7。表の約 955 s は draft 4.3 の値で、draft 4.4 の値は 806 + 73 + 107 ≈ 986 s (973〜1027)): draft 4.5 は
806 + 74 + 108 ≈ **約 988 s (973〜1031)**。Linux の J = 1 は約 462 s (451〜490)、J = 2 は sched が critical path にあるので約 **234〜256 s**、
macOS の J = 2 は約 521 s (507〜563)、J = 5 は約 351 s のまま。R4 は約 243〜265 s、§8.3 の k は約 17〜18 のまま。どれも R4 で置き直す。

**draft 4.6 の差分 (推定、PM 1650 とその条件 2 つ。上の 2 つの表と draft 4.4・4.5 の差分に足す)**: interrupt の pin 本体は Q27 の run 1 つ
(driver が handler の前で死ぬので bash 部の分だけ、0.3〜0.5 s) と、Q28 の 2 つの stage (停止の確かめと `ps` の数回、各 0.2〜0.5 s。
(ii) の停止は猶予を延ばすが延びるのは止まっていた時間だけ) で約 +1 s (1〜2)。経路 (iv) の差し替えは run を足さない。変異の run:
SM28・SM29・SM33 は経路 (i) (SIGINT を無視する子が無く猶予はすぐ終わる) で各 1〜2 s、SM32 は Q27 の run で 0.3〜0.5 s、SM30 は止まった
ままの loader が猶予 5 s を使い切るので 6〜7 s、SM31・SM34 は経路 (ii) の猶予と `_launch` の中断経路で各 6〜8 s。SM23・SM25 は signal を
送る前に red になり、`_launch` の中断経路で SIGINT を継いで無視する driver を猶予 + 余裕だけ待って SIGKILL するので、各 +5〜7.5 s
(draft 4.5 の 0.3〜1 s から)。計 約 +39 s (33〜46)。interrupt は約 74 → **約 113 s (102〜138)** (Linux)、macOS は同じ比 (×1.46) で
約 108 → 約 165 s (149〜202)。driver の pin の file は SM35・SM36 の run 2 つと SM27 の run の削除で約 +1 s (critical path の外)。
Linux の J = 2 では interrupt (約 154 s に始まる) の終わりが約 267 s (256〜292) になり、sched の終わり (約 234 s) を越えるので critical
path は interrupt とその枠で後に続く `test_tracked_tool_config.py` になる: wall は **約 267〜302 s** (下端: interrupt の中央の終わり。
上端: draft 4.5 の上端 256 に足した 46 s が全部乗る時)。J = 1 は約 501 s (484〜536)、macOS の J = 1 は約 1045 s (1021〜1098)、macOS の
J = 2 は sched と interrupt が同じ枠なので約 578 s (555〜630)、macOS の J = 5 は admission で決まり約 351 s のまま (interrupt は約 53 s に
始まり約 218 s に終わる)。R4 は約 276〜311 s、§8.3 の k は約 19〜21 で 24 を越えない見込み。どれも R4 で置き直す。

**draft 4.7 の差分 (推定、MIN-8 の訂正と SM37)**: draft 4.6 の「SM23・SM25 は各 +5〜7.5 s」は 2 つの run の違いを見ていなかった。
**SM23** では経路 (iv) の driver は SIGINT を継いだ SIG_IGN のまま持つ (正しい規則) ので、`_launch` の中断経路の SIGINT は捨てられ、
SIGCONT の後に猶予 + 余裕 (GRACE 5 s + 2.5 s) を待ち切ってから SIGKILL する: 約 **7.5〜8 s**。**SM25** では変異が SIGINT にも handler
を入れるので、中断経路の SIGINT で driver が止める手順を走らせ、経路 (iv) には SIGINT を無視する子が無いので猶予はすぐ終わる:
約 **1〜2 s**。2 つの計は 10〜15 s から 8.5〜10 s (中央で約 −3 s)。**SM37** は経路 (iv) の run 1 つで、正しい driver と同じく止める
手順を走らせ (猶予はすぐ終わる)、差し替えた `os._exit` で終わる: 約 +1〜2 s。正味は約 −2 s (−3.5〜0) で、interrupt は約 113 → 約
**111 s (101〜135)** (Linux)、macOS は同じ比で約 162 s (148〜197)。差は draft 4.6 の各合計の幅 (Linux の J = 2 は約 267〜302 s、
J = 1 は約 501 s (484〜536)、macOS の J = 1 は約 1045 s、J = 2 は約 578 s、R4 は約 276〜311 s、k は約 19〜21) の中に収まり、どれも
推定なので合計は置き直さない (R4 で置き直す)。

**draft 4.8 の差分 (推定、PM 1651)**: 機構の作り直しで増える時間は 3 つ。(1) 応じるまでの遅れ: signal は次の `attend` で効くので、
pin が送る signal 1 つにつき最大 50 ms (draft 4.7 では止める signal は同じ poll、job control の停止だけが handler の中で即時)。
interrupt の全 run で送る signal は 30 個に満たず、計 +1.5 s 以下。(2) pin 本体: Q29 は Q19 の経路 (i) の assert で run を足さない。
Q30 は 1 member の緑の run 1 つ (driver の起動と loader 1 つ、Linux で約 0.5〜1 s)。(3) 変異の run: SM38 は経路 (i) で signal を送る
前に red になり、`_launch` の中断経路の SIGINT で driver は止める手順に入るが、loader が SIGINT を block したままなので猶予 5 s を
使い切る: 約 6〜7 s。SM39 は Q30 の run で約 0.5〜1 s。SM23・SM25・SM31・SM34・SM37 の run の形は変わらない (SM23 は継いだ SIG_IGN の
SIGINT のまま猶予 + 余裕を待ち切る約 7.5〜8 s、SM25 は中断経路の SIGINT を `attend` が取って約 1〜2 s)。計 約 **+9 s (7〜11)**。
interrupt は約 111 → **約 120 s (108〜146)** (Linux)、macOS は同じ比 (×1.46) で約 162 → 約 175 s (158〜213)。Linux の J = 2 は
interrupt が critical path にあるので wall は約 267〜302 → **約 276〜313 s**、J = 1 は約 501 → 約 510 s (491〜547)、macOS の J = 1 は
約 1045 → 約 1058 s、macOS の J = 2 は約 578 → 約 591 s、macOS の J = 5 は admission で決まり約 351 s のまま。R4 は約 276〜311 →
約 285〜322 s、§8.3 の k は約 19〜22 で 24 を越えない見込み。どれも推定で、R4 で置き直す。

**draft 4.9 の差分 (推定、PM 1652 と MIN)**: 足した変異はどれも event で殺す (hang で殺す変異は 3 つのまま。H_m は増えない)。
(1) pin 本体: Q28 の stage (iii) は経路 (iii) の run の中の停止の確かめと `ps` の数回 (0.2〜0.5 s)、Q31 は driver を走らせない
2 process の scene (0.3〜0.6 s)。経路 (i) の段 1 の直前の差し替え、Q28 (i) の再開の順、launcher の `SIG_SETMASK`、静止点 S1・S2 は
run も待ちも足さない。計 +0.5〜1.1 s。(2) 変異の run: SM40・SM41 は経路 (iii) (SIGINT を無視する子が無く、callback が印を消すので
`_launch` の中断経路の SIGINT が猶予を打ち切る)、SM42・SM43 は経路 (i) で、各 1〜2 s。SM44 は Q31 の scene で 0.3〜0.6 s。計
+4.3〜8.6 s。SM31 の run の形は変わらない (猶予を使い切ってから S2 で止まる。draft 4.6 の 6〜8 s のまま)。合わせて 約 **+7 s (5〜10)**。
interrupt は約 120 → **約 127 s (113〜156)** (Linux)、macOS は同じ比 (×1.46) で約 175 → 約 185 s (165〜228)。Linux の J = 2 は
interrupt が critical path にあるので wall は約 276〜313 → **約 283〜323 s**、J = 1 は約 510 → 約 517 s (496〜557)、macOS の J = 1 は
約 1058 → 約 1068 s、macOS の J = 2 は約 591 → 約 601 s、macOS の J = 5 は admission で決まり約 351 s のまま。R4 は約 285〜322 →
**約 292〜332 s**、§8.3 の k は `ceil(4 × 292 / 60)` = 20 から `ceil(4 × 332 / 60)` = 23 で、**24 を越えない見込み** (k が 25 に
なるのは t が 360 s を越えた時で、上端から 28 s)。SM40 を hang で殺す形 (H_m = 20 s) にしていれば上端は 352 s で k = 24 だった。
どれも推定で、R4 で置き直す。

**draft 4.10 の差分 (推定、PM 1653 (5)。上の表と各 draft の差分の合計を、member を割った形で置き直す)**: 2 つを同じ PR-b で行う。
猶予 (5 s) と H_m (20 s) は変えない。

- **case 4 — signal を送る前に red が決まった run の即時の片付け (§4.4)**: SM13 (5〜7.5 → 約 0.5 s)、SM23 (7.5〜8 → 約 0.5 s)、SM25
  (1〜2 → 約 0.5 s)、SM38 (6〜7 → 約 0.5 s)、SM40 (1〜2 → 約 0.7 s)。計 約 **−21 s (−18〜−24)**。
- **case 1 — interrupt を 2 本に割る (§6)**: job control の member が自分の経路 (i)・(ii)・(iii) の run を払うので、pin 本体の run が
  3 つと経路 (ii) の猶予 5 s が増える (約 +6.2 s)。Q28 (iii) の 5 段 (停止 3 回と 6 member の tree、約 +0.8 s)、Q32 の run (約 1.5 s)、
  SM41 の run (Q32、即時の片付けで約 0.7 s。draft 4.9 の 1〜2 s から)、SM45・SM46 (経路 (iii)、各 1.5〜2 s) で、計 約 **+11 s (9〜14)**。

| 部分 (Linux、秒、推定) | interrupt (止める経路) | jobcontrol |
|---|---:|---:|
| pin 本体 | Q19 の 4 run と経路 (ii) の猶予 (約 6.6)、Q22 の 2 run (0.8)、Q27 (0.4)、Q30 (0.75)、応じるまでの遅れ (0.5): 約 9 | 3 run と経路 (ii) の猶予 (約 6.2)、stage (i)・(ii) (0.7)、stage (iii) (約 1.2)、Q31 (0.45)、Q32 (約 1.5)、遅れ (1): 約 11 |
| hang で殺す変異 (H_m) | SM17 (20 + 中断経路 6.25 + run 0.4)、SM24 (20.4): 約 47 | — |
| 猶予を払う変異 | SM16・SM18 (各 5.4): 約 11 | SM30 (6.5)、SM31・SM34 (各 7): 約 20.5 |
| ほかの変異 | SM9 (0.4)、SM13・SM23・SM25 (各 0.5)、SM28・SM37・SM42 (各 1.5)、SM32 (0.4)、SM39 (0.75): 約 7.5 | SM29・SM33・SM43 (各 1.5)、SM38 (0.5)、SM40・SM41 (各 0.7)、SM44 (0.45)、SM45・SM46 (各 1.75): 約 10.5 |
| 計 | **約 75 (67〜92)** | **約 42 (37〜52)** |

2 本の和は約 117 s (104〜144) で、draft 4.9 の 1 本の約 127 s (113〜156) から約 −10 s (case 4 の −21 と case 1 の +11)。macOS は同じ比
(×1.46) で interrupt 約 110 s (98〜134)、jobcontrol 約 61 s (54〜76)。幅は draft 4.9 の幅の比 (−11% / +23%) をそのまま当てた。

**詰め直し (24 本)**: scripts の root の順は `test_python_suites_driver.py` → **interrupt** → **jobcontrol** → `test_python_suites_member.py` →
`test_python_suites_regime.py` → **sched** → `test_tracked_tool_config.py`。Linux の J = 2 では、draft 4.3 の詰め方 (interrupt は約 154 s に
始まり、もう 1 つの枠で driver → member → regime が約 183 s に終わる) から: interrupt は 154 s に始まり 154 + 75 = 約 229 s に終わる。
jobcontrol は driver の後の枠に入り、その枠は member と regime の後で 183 + 42 = 約 225 s に空く。sched は先に空く枠で始まるので、
開始は min(154 + interrupt, 183 + jobcontrol) = 約 225 s、終わりは約 276 s。

| | draft 4.9 (interrupt 1 本、23 本) | draft 4.10 (2 本に割り、case 4、24 本) |
|---|---:|---:|
| Linux J = 1 の wall | 約 517 s (496〜557) | 約 505 s (486〜542) |
| Linux J = 2 の wall | 約 283〜323 s | **約 276 s (265〜296)** |
| R4 (job の end-to-end = wall + 9 s) | 約 292〜332 s | **約 285 s (274〜305)** |
| §8.3 の k = `ceil(4 × t / 60)` | 20〜23 | **19〜21** |
| macOS J = 1 の wall | 約 1068 s | 約 1051 s |
| macOS J = 2 の wall | 約 601 s | 約 560 s |
| macOS J = 5 (local の既定) の wall | 約 351 s (admission) | 約 351 s (admission) |

読み: Linux の J = 2 の critical path は sched に戻る (約 225 s に始まり約 276 s に終わる)。interrupt は約 229 s に終わり、その枠で
`test_tracked_tool_config.py` が続く。J = 2 の wall の下端は 3 本の和で決まり (2 つの枠に約 168 s ずつの 21 本 + 新しい 3 本の約 168 s を
足して 2 で割ると約 252 s)、詰め方の残りが約 24 s。割った効果が wall に出るのは、interrupt の 1 本が critical path を独りで延ばして
いた分 (draft 4.9 の上端 323 → 296) で、中央の差は小さい (約 283 → 約 276)。macOS の J = 2 は admission (約 350 s) が 1 つの枠を
占めるので、もう 1 つの枠に interrupt (310 → 約 420 s)・jobcontrol (→ 約 481 s) が続き、admission の枠が 466 s に空いて member と sched が
入る (sched は約 486 s に始まり約 560 s に終わる)。macOS の J = 5 は admission で決まり変わらない。**timeout は変えない前提を置かない**:
§8.3 の規則のとおり、R4 の測定の t から `ceil(4 × t)` を計算し、24 を越えた時だけ上げる (見込みは 19〜21 で、25 になるのは t が 360 s を
越えた時。上端から 55 s)。どれも推定で、R4 で置き直す。
**draft 4.11 の置き直し (推定、PM 1654)**: 上の「draft 4.10 の差分」のうち jobcontrol の列と 24 本の詰め直しは follow-up の入力で、この
PR の見込みではない。job control の member (約 42 s) が丸ごと抜け、新しい pin は 2 本 (set は 23 本)。case 4 (即時の片付け) は残る。
猶予 (5 s) と H_m (20 s) は変えない。

- **interrupt**: draft 4.10 の止める経路の列 (約 75 s) に、Q29 の assert (経路 (i) の pin 本体の run に当てる。run は足さない) と SM38 の
  run (経路 (i)、即時の片付けで約 0.5 s) を足して **約 75.5 s (67〜93)**。内訳: pin 本体 (Q19 の 4 run と経路 (ii) の猶予、Q22 の 2 run、
  Q27、Q30、応じるまでの遅れ) 約 9、hang で殺す変異 (SM17・SM24) 約 47、猶予を払う変異 (SM16・SM18) 約 11、ほかの変異 (SM9、SM13・
  SM23・SM25・SM38 各 0.5、SM28・SM37・SM42 各 1.5、SM32、SM39) 約 8。macOS は同じ比 (×1.46) で約 110 s (98〜136)。
- **sched**: 約 51 s (45〜61) のまま (macOS 約 74 s)。2 本の和は約 126 s (112〜154)。
- **割らない**: interrupt は PR-b の新しい pin の中では最長だが、set の最長ではない (Linux は umbrella-check 111.6 s と admission
  108.2 s)。draft 4.10 が割った理由は job control の run を別の member に払わせることだった。

**詰め直し (23 本)**: scripts の root の順は draft 4.3 と同じ (`test_python_suites_driver.py` → **interrupt** → `test_python_suites_member.py` →
`test_python_suites_regime.py` → **sched** → `test_tracked_tool_config.py`)。Linux の J = 2 では interrupt は約 154 s に始まり約 229 s に
終わる。sched はもう 1 つの枠 (driver → member → regime が約 183 s に終わる) で始まり、約 234 s に終わる。

| | draft 4.10 (24 本) | draft 4.11 (23 本) |
|---|---:|---:|
| Linux J = 1 の wall | 約 505 s (486〜542) | 約 464 s (449〜491) |
| Linux J = 2 の wall | 約 276 s (265〜296) | **約 235 s (230〜255)** |
| R4 (job の end-to-end = wall + 9 s) | 約 285 s (274〜305) | **約 244 s (239〜264)** |
| §8.3 の k = `ceil(4 × t / 60)` | 19〜21 | **16〜18** |
| macOS J = 1 の wall | 約 1051 s | 約 990 s |
| macOS J = 2 の wall | 約 560 s | 約 523 s |
| macOS J = 5 (local の既定) の wall | 約 351 s (admission) | 約 351 s (admission) |

読み: Linux の J = 2 の critical path は sched (約 183 s に始まり約 234 s に終わる)。interrupt の枠は約 229 s に空き、
`test_tracked_tool_config.py` が続く (その time 行はこの memo に無いので、幅は draft 4.5 と同じ取り方: 下端は sched の下端の終わり、
上端は interrupt の上端の後にその member が続く時)。下限は (337 + 126) / 2 ≈ 231 s で、詰め方の残りは約 4 s。macOS の J = 2 は
admission (約 350 s) が 1 つの枠を占め、もう 1 つの枠に interrupt (310 → 約 420 s) → member → regime → sched (約 449 → 約 523 s) が続く。
macOS の J = 5 は admission で決まり変わらない。k は `ceil(4 × 239 / 60)` = 16 から `ceil(4 × 264 / 60)` = 18 で、24 を越えない見込み
(25 になるのは t が 360 s を越えた時で、上端から 96 s)。timeout は §8.3 の規則のとおり R4 の測定から決める。どれも推定で、R4 で置き直す。

**draft 4.12 の差分 (推定、code review の IMP-1〜3 と nit 6・10)**: 猶予 (5 s) と H_m (20 s) は変えない。interrupt の pin 本体の
scratch run は Q33 の 2 つだけ増える (Q19 (5)・(6) と Q26 の SIGINT を無視する子は今ある run に当てる。Q22 の緑の run は生きている
loader が居ないので、子が SIGINT を無視しても猶予は即座に終わる)。

| 部分 (Linux、秒、推定) | interrupt の増分 |
|---|---:|
| pin 本体: Q33 (a)・(b) の 2 run (interpreter の起動、印の受け渡し、打ち切りの event で終わる。(g1) の 3600 s は正しい driver では払わない) | 約 1.5 (1〜2.5) |
| SM47 (Q33 (a)、hang): H_m 20 + `_launch` の中断経路の SIGINT → 猶予 + 余裕 (7.5) → SIGKILL (打ち切りの無い scratch driver は SIGINT でも猶予を待つ) | 約 28 (27〜29) |
| SM48 (Q33 (b)、event: run が印 2 より先に終わる) | 約 1 (0.75〜1.5) |
| SM49 (経路 (iv)、`c` が SIGKILL まで残るので猶予 5 s を払う) | 約 6.5 (6〜7) |
| SM50 (経路 (iv)、event) | 約 1.5 (1〜2) |
| SM51 (Q22 の緑の run、hang の H_m) | 約 21 (20〜22) |
| SM52 (経路 (ii)、猶予 5 s を払う — 経路 (ii) は SIGINT を無視する子が居るので正しい driver でも払う形) | 約 6 (5.5〜7) |
| 計 | **約 +65.5 (+61〜+71)** |

- **interrupt**: 約 75.5 → **約 141 s (128〜164)** (Linux)。macOS は同じ比 (×1.46) で約 110 → 約 206 s (187〜240)。hang で殺す変異の
  H_m の 2 つ (SM47・SM51) が増分の 3/4 を占める。
- **sched**: Q20 の 7 桁の値の run が pin 本体と SM10・SM11 の run に 1 つずつ増え (各 0.3〜0.5 s)、約 51 → 約 52 s (46〜63)。
- **Linux の set の最長が interrupt になる** (umbrella-check 111.6 s、admission 108.2 s を越える)。J = 2 の詰め方 (draft 4.11 と同じ順):
  interrupt は約 154 s に始まり約 295 s (282〜318) に終わる。もう 1 つの枠は driver → member → regime (約 183 s) → sched (約 235 s) →
  `test_tracked_tool_config.py` と進み、interrupt より先に空く。critical path は interrupt に移り、wall は interrupt の終わりで決まる。

| | draft 4.11 (23 本) | draft 4.12 (23 本) |
|---|---:|---:|
| Linux J = 1 の wall | 約 464 s (449〜491) | 約 531 s (511〜563) |
| Linux J = 2 の wall | 約 235 s (230〜255) | **約 295 s (282〜318)** |
| R4 (job の end-to-end = wall + 9 s) | 約 244 s (239〜264) | **約 304 s (291〜327)** |
| §8.3 の k = `ceil(4 × t / 60)` | 16〜18 | **20〜22** |
| macOS J = 1 の wall | 約 990 s | 約 1088 s |
| macOS J = 2 の wall | 約 523 s | 約 621 s (interrupt 310 → 約 516 s、続く member → regime → sched の約 103 s) |
| macOS J = 5 (local の既定) の wall | 約 351 s (admission) | 約 351 s (admission。interrupt は約 53 s に始まり約 259 s に終わる) |

読み: k は 24 を越えない見込み (25 になるのは t が 360 s を越えた時で、上端から 33 s)。§12 の 8 の「残る下限とその member」は
Linux で interrupt に替わる見込みで、R1・R4 の time 行で置き直す。interrupt を割るかは §10 の driver への問い。どれも推定で、R4 で置き直す。

### §8.2 負荷耐性と critical path の測定 (final head で、J6 / J8)

**wall-clock の待ちの census** (実装 PR の final head で再実行して PR の記録に貼る):

```sh
git grep -n -P 'timeout\s*=|time\.sleep\(|deadline|monotonic\(|TIMEOUT' -- ':(glob)**/test_*.py' scripts/python_suites_fixtures.py
```

`278a6d62` では次の file に hit がある (`… | awk -F: '{print $1}' | sort -u`、verified 2026-12-08、draft 4。`e3c05334` と同じ 9 file):
`_webref/test_body_respec.py`、`githooks/test_githooks_admission.py`、`test_ecs_mission_ratchet_rev.py`、
`test_review_watch.py`、`python_suites_fixtures.py`、`test_python_pin.py`、`test_python_suites_member.py` (PR-a が足した。
Q17 の probe の `timeout=60`)、`test_python_suites_regime.py`、`test_tracked_tool_config.py`。

**条件** (M1 と同じ。user の global 規則に従う): checkout = final head (sha を記録)。python = pin の install を絶対 path で
PATH の先頭に置き、mise は呼ばない。`rustc --version` と `cargo nextest --version` を同じ command の中で出す。
`RUSTUP_TOOLCHAIN` を unset。各 run の前後に `pgrep -fl 'cargo|rustc|nextest|mise'` を記録し、自分の測定以外が 0 本である
こと。**測定の process は同時に 2 本まで** (driver と nextest)。driver の中の J 個の loader は測定対象そのもので、測定の
process に数えない。どの run も review の fan-out と並走させない。

| Run | 内容 | 回数 | 合格 |
|---|---|---|---|
| **R1** | driver 単独、既定の J | 3 回、直列 | 3 回とも GREEN。wall ≤ 1.2 × 同じ run の最長の time 行 (下限に届いたこと) |
| **R2** | `cargo nextest run --workspace --all-features --no-run` で build した後、nextest と driver を同時に起動 | 3 回、直列 | 3 回とも GREEN (nextest も緑) |
| **R3** | R2 と同じ形で `PYSUITES_JOBS` = local の CPU 数 (既定の 2 倍) | **1 回だけ** (下の条件) | GREEN (既定より広い幅での余裕) |
| **R4** | 実装 PR の GitHub run の `tools` job | final head の run | GREEN。log の jobs 行・time 行・wall 行を記録 |
| **R5** | 実装 PR の GitHub run を、`Python suites` job が member を走らせている間に 1 つ cancel する (R4 とは別の run) | **1 回だけ** | 合否ではなく記録: job の log に、終わった member の block と verdict 行、`interrupted (still running)` / `interrupted (not started)` の行、`RED` が出るか |

**R3 の条件 (PM 1640)**: R3 は driver の中の並列が CPU 数になり、nextest (`test-threads = "num-cpus"`) と重なるので、machine
全体を占める。許されるのは **1 回だけ**。review の agent・他の測定・他の session の local の検証が 1 つも走っていない時に
走らせ、その確認 (`pgrep -fl` の記録) を run の前後に残す。red でも同じ head でやり直さない — 結果を添えて driver に返す
(下の「不合格の時」)。R1・R2 と同時に走らせない。

**R5 の読み方 (M1)**: (1) 終わった member の block と `interrupted` の行が log にある → cancel は driver が block して読む
signal (§4.3 の止める signal 4 つ) で、猶予と報告が runner の kill より先に済む。設計は変えず、§2 の J5 × J8 の行が CI の cancel でも成り立つことの記録に
なる。(2) jobs 行より後に何も無い、または block はあるが `interrupted` の行が無い → runner が driver の読めない signal (SIGKILL) を
送るか、猶予 (5 s) と報告が runner の kill に間に合わない。その場で猶予を変えず、log を添えて driver に返し、plan を改訂する
(§8.2 の「不合格の時」と同じ扱い。猶予の値か J5 × J8 の主張の範囲を設計として決め直す)。job timeout は R5 で代表させない
(`timeout-minutes` は run の 4 倍で、届くのは hang の時だけ)。cancel は 1 回だけで、同じ head でやり直さない。

記録するもの: 各 run の wall、member ごとの time 行、census の file に属する member の R2 / R1 の比。macOS の R1 では各 run の前と終わりから 60 s 後の `~/Library/Logs/DiagnosticReports/` の `*.ips` の増えたもののうち、run の窓の時刻を持ち run の pid で切り分けたものの数 (期待値 0、§6 の「crash report を作らない」の (r2)。名前の glob で絞らない — `python*.ips` は大小を区別し `Python-…` を漏らす、draft 4.7、MIN-7。増えた `.ips` を parse できなければ不合格として記録。read-only で、既存の file は消さない)。

**不合格の時**: J の式や待ちの上限をその場で調整しない。失敗した test・run・比を添えて driver に返し、plan を改訂する
(designer)。理由: 既定の J と開始順はこの memo の決定で、測定がそれを崩したら立て直しは設計の作業 (global CLAUDE.md の
tiering 規則の「計測が前提を崩した後の立て直し」)。

**local の critical path**: 実装 PR の pre-push の `mise run ci` の log から `tools-test` の task の時間を記録する (追加の測定は
しない)。M1 (a) の 787 s、PR-a の `23d7d824` の 781.4 s (単独) と 920.2〜1014.7 s (PR-a の branch の `mise run ci` の中、3 回)、
#916 の 975.0 s (`278a6d62` の親の `mise run ci` の中)、ci-speed の design §3.5 の
1131〜1313 s (cargo と重なった値) と並べる。

### §8.3 `tools` の timeout の再導出

ci.yml の規則 (「a PR that adds suite cost re-derives `timeout-minutes` in the same PR from its own run of this job」) に従う。
この PR は Q15〜Q22 と変異を足し (cost を足す)、実行を並列にする (cost を減らす)。R4 の run の end-to-end の時間 t 分から
`ceil(4 × t)` を計算し、今の値 24 (PR #915 の run 47841918875、346 s、`ceil(4 x 5.77 min) = 24` で 22 から上げた) を越えなければ
24 のまま、越えた時だけ上げる (raise-only、comment の PR #586 の行の先例。PR #915 の行の次に足す)。comment に 1 行足す: PR 番号、
run id、end-to-end の秒、jobs 行の J、`ceil(4 x t min) = k, not above 24, so the value stays 24` (§8.1 の見込みは k ≈ 16〜18、draft 4.11。
R4 の t が 6 分を越えれば (k ≥ 25) raise-only の規則どおり上げる)。

---

## §9 Edge-dense assessment

program 全体は edge-dense (umbrella §2) で、PM 1639 が umbrella + per-PR plan に分けた。この memo はその per-PR slice で、
J3・J5・J6 を含む 18 組と、並列で中身が変わる 4 組を §2 に列挙した。実装前の `/elidex-plan-review` は必須。承認済みの
umbrella の下で plan-review を通れば終端の単位 (umbrella §5.4)。

---

## §10 Open questions

**PM への問い**: 0 件 (開いているもの)。(1) (draft 4.5、MIN-8、scope) は閉じた: `scripts/python-suites.sh` が 1000 行を越え得る件は、
PM 1646 が分割を決め、#917 が driver の heredoc を `scripts/python_suites_driver.py` に移した (§7 の「置き直し (rebase onto `003aaef3`、
#917)」)。draft 4 の designer が開いた「要求 (a) の置き場」は driver が決めた (header の THE PROCEDURE step 4、§4.5)。draft 1 の Q2 = R3 の
幅は PM 1640 が答えた (§8.2)。(2) (draft 4.9 の (δ)、SIGCONT を 8 つ目の signal にするか) は PM 1653 が採り、draft 4.11 で job control と
ともに follow-up に移った (§11 の slot)。

(3) (draft 4.10、scope、§7。fixtures の見込みの上端が 1000 行に届く) は、draft 4.11 で前提ごと無くなった: 中断の scene の builder は
interrupt の pin file に残り、fixtures の見込みは約 742〜753 行 (§4.6・§7 の draft 4.12)。helper module `scripts/python_suites_scenes.py` は作らない。

(4) (draft 4.10 の review の後、scope。job control を PR-b に残すか) は **PM 1654 (user の答え = 案 Y)** が決めた: 後続の PR に移す
(§4.3 の限界 (v)、§11 の slot、§14 の Draft 4.11)。job control に関する問い (背景 + `TOSTOP`、SIGCONT、orphaned の group、Linux での
probe) は、この memo では開かない — 種の memo [job control parity](2026-12-tools-test-job-control-parity.md) が受ける。

**driver への問い**: 1 件 (draft 4.12)。**interrupt の member を割るか**: draft 4.12 の差分で interrupt の見込みは約 141 s になり、
Linux の set の最長で J = 2 の critical path になる (§8.1 の draft 4.12、wall 約 235 → 約 295 s、k 16〜18 → 20〜22)。draft 4.11 が
「割らない」とした前提 (set の最長ではない) が崩れる。designer の推奨は **R4 の測定まで割らない**: lens — *1000 行の規則* → interrupt の
pin file は約 650〜700 行の見込み (§7) で、割る理由にならない。*One issue, one way* → 中断の scene の builder の使い手は 1 本のまま
(割ると builder の置き場がまた問いになる — draft 4.10 の scenes の経緯)。*Supported-surface testing* → 守る pin と変異は割っても同じ。
*Ideal over pragmatic* → 割る効果は wall だけで、k は 24 の内側。割れた原則は無いが、wall が R4 で k = 24 に近づいた時 (t が約 340 s を
越えた時) は、hang の H_m を払う変異の kill (SM17・SM24・SM47・SM51) を cohesion の seam で 2 本目に出す案が残る。決めるのは driver
(member の分け方は draft 4.2 で driver が決めた種類の決定)。**driver は R4 の後に閉じる**: R4 で測った interrupt の member の t が上の閾値 (約 340 s) を越えた時だけ割り、越えなければ割らない。どちらの結果も PR に記録する。

draft 4.1 の 1 件 (sched の pin を複数の member の file に割るか) は driver が決めた (draft 4.2): cohesion
の seam で scheduling (`test_python_suites_sched.py`) と interruption (`test_python_suites_interrupt.py`) の 2 本に割る (§6 冒頭)。
PR-b の新しい file の中の決定で、決まった決定は変えない。見積りの効果は Linux の J = 2 の wall 約 278 s → 約 233 s、R4 約 287 s →
約 242 s、§8.3 の k 約 20 → 約 17 (§8.1。どれも推定で、R4 が置き直す)。

**事実の確認**: 0 件。draft 4.10 の 1 件 (Linux で、block している SIG_IGN の signal が保留になるか) は driver が答えた (draft 4.10 の
follow-up): なる。設計はそれに依らない形にした (§4.3 の設定の文 1a: 無視を継いだ signal は block しない)。§12 の 19 の (f) は確かめとして残る。
umbrella §9 の FQ1 (→ §4.5) と FQ3 (→ §4.4) は 2026-12-07 に閉じた (draft 3 で umbrella §9 の「閉じた」を
確かめた。PR-a が足した 21 本目の member も §4.5・§4.4 で読んだ)。

**umbrella [C4] / [C5] への依り方 (draft 3)**: [C4] に触れるのは §2 の J2 × J6 だけで、PR-a が成り立たせた性質 (J2) を与件として
引くだけ — この PR は保持する socket にも proxy の regime にも手を入れず、J 並列で変わるのは port を同時に使う member の数だけ
なので、主張 (connect が成功しない) の範囲は変わらない。Linux の値は PR-a の run 47841918875 の Q17 (iii) が記録した (8 組とも
bind は errno 98、probe は `NOT ConnectionRefusedError 111`)。[C5] に触れるのは §4.1 の既定の J だけで、値には依らない (§4.1)。

**測定で確かめること (実装の中で)**: CI の cancel が driver にどの signal をどの間隔で送るかは、この PR の R5 (§8.2) で
測る (draft 3 の「未測定」の記録は受け側が無かったので置き換えた)。§4.3 の手順は SIGINT・SIGTERM・SIGHUP・SIGQUIT のどれでも
同じなので設計は依存しないが、猶予 (5 s) が外側の kill より長ければ途中の block が log に残らない — R5 の (2) がそれで、
その時は plan に戻る。job timeout の経路は hang の時にしか通らないので測らない (§8.2)。

---

## §11 Defer slots + per-PR ≤3 audit

**2 件 (slot の草稿、PM が登録する。per-PR の上限 3 の内)**。この program は admission の分割を提案しない (umbrella §0 の案 (C) の棄却と別の話で、
分割は member の file を割る member 側の PR。§12 の 8)。下限を下げる道の受け側として 1 つ目を、PR-b が限界として残す job control の
受け側として 2 つ目 (draft 4.11、PM 1654・PM 1655) を置く:

<!-- BEGIN slot-text #11-tools-test-admission-floor -->

**`#11-tools-test-admission-floor`** — Defect: J 並列の後、`tools` job の member の wall の下限は最長の member で、
admission (`.claude/tools/githooks/test_githooks_admission.py` の `test_h12_start_form` が回す `H12_ROWS` の行列) が
その候補。**Trigger**: 測定した `tools` job の run (end-to-end) で、admission の time 行がその run の最長の time 行 (critical
path) で、かつ run の wall が admission の time 行の 1.2 倍以下の時 (= admission で下限に届いている。§12 の 3 と同じ基準)。
draft 4 の固定値 170 s (= Linux の J = 2 の見積りの wall) は、新しい pin の member が J = 2 の critical path に乗って見積りが約 278 s
(draft 4.1、1 本) / 約 233 s (draft 4.2、2 本に割った後) になった (§8.1) ので根拠を失った。値ではなく「admission が critical path の member で、wall がそれで決まっている」
ことを測った run で見る形に置き換えた。**Owner**: CI/tools lane (割るのは githooks の member の PR)。
**Re-eval-date**: 2027-03-31。

<!-- END slot-text #11-tools-test-admission-floor -->

<!-- BEGIN slot-text #11-tools-test-job-control-parity -->

**`#11-tools-test-job-control-parity`** — owner **CI/tools**。**Re-eval-date**: 2026-12-22。**Trigger**: tools-test PR-b (umbrella
`docs/plans/2026-12-tools-test-parallel-members-umbrella.md` §5.1 の 2 行目) の着地。**順**: PR-b の着地の後、githooks のテスト費用の提案の P1 (PM 1649) より先。
**Edge-dense: 実装前の `/elidex-plan-review` 必須** (signal の block × job control × 端末の access control × orphaned の group ×
再開の読み)。

**欠陥 (PR-b が限界として書いたもの)**: PR-b の後の driver (`scripts/python_suites_driver.py`) は止める signal 4 つだけを block して
`attend` で読み、SIGTSTP・SIGTTIN・SIGTTOU には応じない。各 loader は自分の session にいるので、端末の Ctrl-Z と背景の job への
SIGTTIN・SIGTTOU は driver の group にだけ届き、driver だけが止まって loader は走り続ける。`stty tostop` の下でも止まるのは driver
だけで、driver が止まっていた時間は猶予に数えられる。PR-a の後は bash・driver・loader が 1 つの group で一緒に止まっていたので、
PR-a に無かった後退 (PM 1650 (2) は限界にしないと決めていた。PM 1654 = user の答えが、その決定を覆さずにこの slot の PR へ移した)。
場所: `scripts/python-suites.sh` の header の INTERRUPTION の THE STATED LIMIT の、この slot を名指す文。

**届けるもの**: (1) job control の停止を `attend` の同じ機構に載せる — 停止 signal 3 つと SIGCONT を `HELD` に加え (無視を継いだものは
除く。SIGCONT は除かない)、loader の group に SIGSTOP → 保留を unblock して自分が止まる → 再開で block → 読み直し → SIGCONT。猶予は
止まっていた時間を数えない。(2) 背景 + `TOSTOP` の述語 `_background_tostop(fd)` (書く fd だけを読み、`(OSError, termios.error)` を握り、
`os.tcgetpgrp` を先に読む)、`_pend_tostop` (再開が無い限り背景の区間に 1 回、止める signal が先)、保留の SIGCONT の読み、静止点
S1・S2。(3) **開いている指摘の処置** — draft 4.10 の review の IMP-1 (caller が SIGTTOU を block して driver を起動した時: `_pend_tostop` の
条件に「SIGTTOU ∉ 継いだ mask」を足す 1 条件の修正)、MIN-3 (IMP-B を守る fd ごとの印の pin)、MIN-4 (S2 の後の例外の traceback が S2 を
通るか)、IMP-2 (signal を送る前の即時の SIGKILL の時点で、記録の後に起動された loader — Q28 (iii)・Q32 の `d`・`e` — が記録に無い)。
文面と修正の形は PM の記録 (PM 1653・PM 1654) が正で、4 つの指摘は種の memo [job control parity](2026-12-tools-test-job-control-parity.md) の §1 に並べてある。(4) pin Q28 (stage (i)〜(iii))・Q31 (pty、無ければ red)・Q32 (orphaned) と、変異 SM29・SM30・SM31・SM33・
SM34・SM40・SM41・SM43・SM44・SM45・SM46 (番号はそのまま使う。PR-b はこの番号を退役として空けてある)。pin の member
`scripts/test_python_suites_jobcontrol.py` と、2 本の member が使う scene の builder の置き場 (helper module に出すか)。SM38 の red の内容と、Q29 の「止める signal が無い」集合を `HELD` の 8 つに広げる。Q29 の assert (mask は `{SIGUSR1}` ちょうど。launcher が置く) は変えない。
Linux での probe (E1)〜(E6)・(G1)〜(G8) の確かめ ((E7) は PR-b の §12 の 19 (d) が確かめ済みで、この follow-up はそれが足す分だけ見直す) と、本物の端末での end-to-end を 1 回 (PR に記録)。
(5) header の限界の文を外し、PR-b plan §5 の行 6c の振る舞いを PR-a の後と同じにする。

**plan の出どころ**: `docs/plans/2026-12-tools-test-job-control-parity.md` (種。未 plan-review)。決定の出どころは PM 1650 (2)・PM 1651・
PM 1652・PM 1653・PM 1654。

<!-- END slot-text #11-tools-test-job-control-parity -->

**範囲の明示 (slot にしない)**: §4.4 の cleanup の残る範囲 (記録した group の ID の再利用、秒の窓) も同じ種類。§4.3 の限界 (i)〜(iii) (group を離れた子孫、driver への SIGKILL、driver への SIGSTOP) は guard の stated limit と同じ種類の「範囲の明示」で
(終わった loader の group の ID の再利用は §4.3.1 が、起動の窓は §4.3 (draft 4.6) が構造で閉じたので limit に入らない)、slot にしない
(前者を直す機構は member の側にあり、admission は既に自分で止めている。SIGKILL と SIGSTOP は block も読みもできない signal の性質)。§4.3 の限界 (vi) (無視を継いだ loader の `load` 前の SIGINT と、caller が block した SIGINT) と (vii) (`KeyboardInterrupt` で走るのは `doCleanups()` だけ) も同じ種類で、どちらも PR-a の後に無かった差ではない: (vi) は PR-a の後の member (`subprocess.run`、session も signal の disposition・mask も変えない) も driver の process group の中で driver の disposition と mask を同じように継いでいたので、無視を継げば SIGINT は同じく捨てられ、block を継げば同じく保留に残った。(vii) は PR-a の後の `load` が `KeyboardInterrupt` を投げ直すだけで、unittest の `tearDown`・class・module の後始末は同じく走らず、PR-b はその上に test の `doCleanups()` を足すので、新しい差ではない。
**限界 (v) (job control) は範囲の明示ではない**: PR-a に無かった差なので、上の slot を受け側にする (*TODO 先送り禁止*)。

---

## §12 Exit criterion

1. **Green**: `bash scripts/python-suites.sh` が pin の interpreter で緑 (§8.2 の R1〜R3)、`tools` job が緑 (R4)。
2. **pin**: §6.1 の変更 (G15・G16 を含む) と §6.2 の Q15・Q16・Q19・Q20・Q22・Q25・Q26・Q27・Q29・Q30・Q33 が緑、§6.3 の 28 の変異が全部殺される。
   新しい pin は 2 本の member (draft 4.11): `scripts/test_python_suites_sched.py` に Q15・Q16・Q20 と SM2・SM3・SM4・SM5・SM10・SM11、
   `scripts/test_python_suites_interrupt.py` に Q19・Q22・Q25・Q26・Q27・Q29・Q30・Q33 と SM9・SM13・SM16・SM17・SM18・SM23・SM24・SM25・SM28・SM32・
   SM37・SM38・SM39・SM42・SM47・SM48・SM49・SM50・SM51・SM52。2 本とも `PIN_FILES` (P6) と header の pins の段落にある。`scripts/test_python_suites_jobcontrol.py` と
   `scripts/python_suites_scenes.py` は tree に無く、`SM_MUTANTS` に SM29・SM30・SM31・SM33・SM34・SM40・SM41・SM43・SM44・SM45・SM46 が無い
   (follow-up の番号)。SM35・SM36 の kill は
   `scripts/test_python_suites_driver.py` (G15)。PR-b の 28 個の変異はそれぞれ kill の test を pin file のちょうど 1 つに持つ。それとは別に、閉じた列 `list(SM_MUTANTS)` が全 pin file の
   kill の test が名指す id の和に等しいことを 1 か所で確かめる (landed の置き場 — SM1 は member と regime、SM8 は regime、SM12 は
   driver — は変えない。§6.3、draft 4.3)。
3. **下限**: R1 の wall ≤ 1.2 × 同じ run の最長の time 行。
4. **§5 行 9 が live tree で 0 件**: R1〜R3 が緑 (umbrella §9 FQ1 は「書き込みなし」で閉じた)。
5. **header**: step 4 と INTERRUPTION の文言が §4 の案文どおり (INTERRUPTION は、無視を継いだ signal の文の SIGINT の例外と、THE STATED LIMIT の job control の文と slot の名前を含む)。
6. **tree**: bash 部の最後の行が `exec python3 -I "$root/scripts/python_suites_driver.py" run "$root"` で、bash 部に `mktemp -d` も `cp` も
   無い (bash が作る一時の物は `pin_err` だけで、`exec` の前に消える)。driver は `HELD` (止める signal のうち無視を継いでいないもの) を module の最初で block し (§4.3 の設定の文 1a・1b)、tmp を
   作るのは `run` の中 (block の後) の 1 か所、消すのも `run` の 1 か所で、消す path は `mkdtemp` が返したものだけ。guard と自分の
   copy は 1 つの関数 (draft 4.6)。
7. **記録**: §8.2 の census と R1〜R4 の数字、R3 の前後の `pgrep` の記録、R5 の log の読み (§8.2 の (1) か (2)。(2) なら
   plan に戻った記録)、§8.3 の timeout の行、`tools` comment の Timeout の規則の延長 (§4.5 の (b)) が PR に揃っている。
   A-iii memo の改訂注記が入っている。
8. **landing の報告 (architect r1 の注 (1))**: 残る下限とその member を書く。今の見込みは macOS で `.claude/tools/githooks/test_githooks_admission.py` の約 350 s (M1)、Linux で
   `.claude/tools/test_plan_memo_umbrella_check.py` の 111.6 s (PR-a の run 47841918875)。R1 と R4 の最長の time 行で置き直す。
   - 下げる道: 長い member を file で割る (例: admission の H12 の行列 test 群を別の `test_*.py` に分ける)。並列の単位は member なので、割れば J の中で並ぶ。
   - 割るのはこの PR の範囲の外で、割る側の member の PR が行う。受け側は §11 の slot の草稿 `#11-tools-test-admission-floor`
     (PM が登録する)。
   - interrupt の member を割るかの問い (§10 の driver への問い) は、driver が R4 の後に閉じる (割るのは R4 の t が約 340 s を越えた時だけ)。結果は PR に記録する。
9. **Q17 (c2) (IMP-1)**: §6.1 の Q17 の行の event の確かめ (scratch の driver が返った後、各 loader の pgid = PID で、その
   process group が全部居ない) が緑で、再 bind の確かめは tree に無い。`scripts/test_python_suites_member.py` の (c2) の comment が
   「decided at PR-b's plan-review」ではなく §6.1 の Q17 の行を指している。
10. **時間の規則 (IMP-3、draft 4.1 の IMP-A・MIN-1)**: §6.2 と §6.1 の pin の正しい driver の経路に経過時間の assert が無く、
    正しい経路の時間の上限は H (120 s) だけ。hang で殺す変異 (SM2・SM17・SM24・SM47・SM51) の run だけ cap = H_m (20 s) で、その kill は `hung: <待ちの
    名前>` の message を見る。ほかに時間の上限は 2 つあり、どちらも経過時間の assert ではない (draft 4.3、MIN-d): (a) H_m は変異の
    run にだけ使い、尽きることが期待する失敗 (kill) で、正しい経路の verdict に入らない。(b) scratch の member の自分の上限 = cap
    の 2 倍 (来ない印を待つ `b`・`c` と、経路 (ii) の SIGINT を無視する子、§4.4) は backstop で、正しい driver では signal と
    SIGKILL が先に来るので尽きず、尽きても pin の verdict を緑にも red にもしない (pin が見るのは event だけ)。経過時間に依る例外は Q19 (3) / Q22 (2) と経路 (ii) の Q19 (5) の 1 つ (`b` の handler と `b` の普通の子の handler が猶予の中で印を書く) だけで、Q33 は scratch の `GRACE` を 3600 s に上げて打ち切りの event だけで終わる (draft 4.12)。
    外れた時は Q19 (3) を名指して red。
11. **後始末 (draft 4.1、IMP-B)**: scratch run を起動する sched・interrupt の pin は、scratch の member が書いた pid・pgid を記録し、
    scene の run ごとに (`finally` で) 記録した group に SIGKILL を送り、各 `_launch` の後に居ない group を記録から外す (名前の
    pattern を使わない。helper は fixtures に 1 つ、§4.6。draft 4.3、MIN-a・MIN-b)。確かめ: 2 つの pin の
    file をそれぞれ (変異の kill を含めて) 走らせた後、記録した group が 1 つも存在しない (`os.killpg(pgid, 0)` が `ProcessLookupError`。孤児の reap を H まで
    待つ)。
12. **pid と印の file (draft 4.1、MIN-2・MIN-4)**: この PR の scene の pid と印の file が一時名 + `os.replace` で書かれ、Q17 (c2)
    が `killpg(pid, 0)` の前に pgid = PID を assert している。
13. **止める signal と終わり方 (PM 1644、PM 1650 (1)。draft 4.8 の機構、PM 1651)**: driver の止める signal の集合 `STOP_SIGNALS` が
    SIGINT・SIGTERM・SIGHUP・SIGQUIT の 4 つで、継いだ SIG_IGN の signal は扱われない (block されず、保留にならない: 設定の文 1a が disposition を先に読み、SIG_IGN でない止める signal だけを `HELD` に入れる。driver が disposition に触れる
    のは設定の文 2 だけで、SIGINT が `HELD` に無ければ触れない)。header の INTERRUPTION が §4.3 の案文どおり。Q25 が緑で SM23・SM25 が
    殺される。driver は最初に取った止める signal で自分を終わらせる (返った時だけ `128 + N`)。**終わり方の 4 段**: どの終わり方
    (GREEN・RED・copy の失敗・例外・中断) も、tmp の削除と flush の後に同じ順で `RLIMIT_CORE` の soft を 0 (signal に依らず毎回) →
    N があれば送り直しの 1 文 → unblock (N があれば N だけ、無ければ `HELD`) → 原因ごとの exit を走らせ、この順を外れて終わる経路が
    tree に無い。例外で終わる run は、片付けの後に driver が traceback を stderr に best-effort で出し、4 段を通って exit 1 (投げ直す
    枝が tree に無い)。Q19 (1) は経路 (i)〜(iii) で −N を期待し、SM28 が殺される。Q30 が緑で SM39 が殺される (終わり方に入った後の
    止める signal)。Q19 (1) の経路 (i) が段 1 の直前の SIGHUP の差し替えの下で −2 で、SM42 が殺される (N がある時、driver は必ず N で
    死ぬ。draft 4.9、MIN-3)。tree の形 (draft 4.11): driver が自分に signal を送る文は送り直しの 1 つ (`os.kill(os.getpid()` が
    tree にちょうど 1 回で、§6 の (d2) の find。driver の `os.kill(` はこれだけで、`os.killpg(os.getpgrp()` は tree に無い)。
    終わり方に signal ごとの分岐は無い。4 段を通らない終わり方は usage の誤り (設定の
    文 1 の条件が argv の `run ROOT` の形で、それ以外は block の前に終わる)・文 1 より前の死・SIGKILL だけで、4 段の前の flush は
    `OSError` を握る (draft 4.9、MIN-6)。経路 (iv) の launcher は soft を 1 にし、(d1) の印で 0 でなく (d2) の印で 0、(d1) の印で
    block の集合が SIGTERM・SIGQUIT の 2 つちょうどで、SIGTERM・SIGQUIT が SIG_DFL かつ SIGINT・SIGHUP が SIG_IGN であることを Q25 が見て、段 1 を落とす SM37 が
    soft = 1 で殺される。どの scene も SIGQUIT を unblock した driver に SIGQUIT を送らない (§6 の「unblock の後の SIGQUIT」)。
    `assertMutantKilled` の理由の引数が `hung=` を置き換えた 1 つの引数で、理由の文字列は scene が組み立てる印 (MIN-c)。
14. **終わった loader の group (draft 4.4、PM 1645)**: driver は loader を止める手順の後まで reap せず (終わりは `WNOWAIT` で見る)、
    中断でも正常な終わり方でも「起動した loader の group すべて」に止める手順を当ててから tmp を消す。`run` に `killpg(pgid, 0)`
    の probe で group を選ぶ段が無い。Q26 が緑で SM24 が殺される (残した子の消滅の待ちは scene の本体で、後始末の前)。
15. **draft 4.5 (`229249f7` の再 review)**: 記録した group への `killpg` は `ESRCH` と `EPERM` を無視し、猶予の終わりは `waitid`
    (`WNOWAIT`) で読む (IMP-1)。Q16 は member `c` の開始の印を待つ event だけの形で、SM4・SM5 が毎回の run で殺される (IMP-2)。
    driver は止める手順の前に `Popen.poll` / `wait` / `send_signal` を呼ばない (MIN-6)。interrupt の scene は scratch の driver の
    `TMPDIR` を scene の directory の下に向ける (MIN-9)。§10 の分割の問いに PM の答えがある (MIN-8)。
16. **signal の機構は 1 つ (draft 4.8、PM 1651。draft 4.11 で対象は止める signal だけ、PM 1654)**: tree で確かめる —
    (a) driver の module の最初の 2 文 (`run` の時だけ) が、`HELD` の計算 (設定の文 1a: `STOP_SIGNALS` のうち `signal.getsignal` が
    SIG_IGN でないもの。driver の側の `signal.getsignal(` はこの 1 つで、`HELD` に代入する文は 1 つ) と、その `HELD` の
    `signal.pthread_sigmask(signal.SIG_BLOCK, …)` で、その返り値を控えている。(b) driver の側 (`load` の外) の `signal.signal(` の
    呼び出しは 2 つだけ: 設定の文 2 (SIGINT、`HELD` にある時だけ SIG_DFL) と `run` の冒頭の SIGCHLD。handler として渡される関数が
    無く、`_Stop`・`_on_stop_signal`・記録だけの flag (`responding` など) が無い。(c) `signal.sigpending` と `signal.sigwait` は
    `attend` の中だけにあり、`signal.sigpending()` の読みは `& HELD` の形。(d) `attend` を呼ぶ所は 2 つ: scheduler の loop と猶予の loop の
    先頭 (L1・L2。1 周に 1 回、先頭だけ)。set の導出・loader の起動 (`Popen` から `loaders` への追加まで)・止める手順の SIGKILL と reap・
    報告・tmp の削除の間に呼ぶ所が無い。`attend` は引数も返り値も持たない。(e) **job control に触れない (draft 4.11)**: driver の file に
    停止 signal・SIGCONT・SIGSTOP・端末の読みの名前が無い — `git grep -n -E 'SIGTSTP|SIGTTIN|SIGTTOU|SIGCONT|SIGSTOP|termios|tcgetpgrp' --
    scripts/python_suites_driver.py` が 0 件 (対照: 同じ式の alternation に `SIGQUIT` を足すと hit が出る)。猶予の締め切りを後から
    動かす文が無く、`os.killpg` で送る signal は SIGINT と SIGKILL だけ。この 0 件の確かめは comment も数えるので、job control を扱わない旨の説明は driver の comment に置かず、bash の header の INTERRUPTION にある (確かめは code だけを見る形のまま)。(f) `_restore_mask` を渡す `Popen` は loader の
    起動の 1 つで、`git` の helper は渡さない。`run` に `except subprocess.CalledProcessError` の枝が無い。(g) driver が `threading` を
    import しない。(h) `pthread_sigmask` を呼ぶ所は 3 つ: 設定の文 1b、`_restore_mask`、終わり方の段 3。
    Q29 が緑で SM38 が殺される。`_launch` の中断経路は SIGINT → 待ち → SIGKILL で、signal を送る前に red が決まった run は猶予を
    待たずに SIGKILL する (§4.4)。Q19 の scene は `_launch` の既定の形 (新しい session) で scratch run を起動し、scratch の launcher は
    4 つの止める signal を SIG_DFL に戻して (経路 (iv) だけ SIGINT・SIGHUP を SIG_IGN) mask を `SIG_SETMASK` でちょうど決める (空。
    経路 (i) だけ `{SIGUSR1}`、draft 4.9、MIN-5)。(3) Q27 が緑で SM32 が殺される (Q27 の差し替えは設定の文 1b の直前で、
    find はちょうど 1 回)。G15・G16 が §6.1 の形 (exit 1 ちょうど、今の文言、`member(s) in` なし、scene の `TMPDIR` が空) で緑で、
    SM35・SM36 が殺される (PM の条件 (a))。実装の commit `fd5e18cb` の rmtree の guard・SM27・その kill の test は (3) と同じ実装の
    commit で外れていて、`SM_MUTANTS` に SM27 が無く、後の変異もその番号を使っていない。
17. **crash report (draft 4.6、PM の条件 (b))**: §6 の「crash report を作らない」のとおり、どの scene も core を書く signal を既定の
    動作のままの process に送らない。Q25 の経路 (iv) は差し替え (d1)・(d2) で判定し、SM23・SM25 は signal を送る前に red になり、SM37 は (d2) の soft で red になる
    (どちらも SIGQUIT で死ぬ process は無い)。pin が SIGQUIT を送る相手は、(d1) の印で SIGQUIT を block していると確かめた driver だけ (draft 4.8)。interrupt の pin file の (r1) が緑で (`.ips` の parser の literal の対照が通り、増えた `.ips`
    に parse できないものが無い、draft 4.7、MIN-7。`pid` か `parentPid` が pin の PID なら型に依らず red、`pid` の無い file を
    外すのは `bug_type` が既知の crash 以外の deny list にある時だけで、list に無い型は `pid` を求め、読めない file は短く読み直して
    (pin が決める 0.2 s / 2 s) から red、parser の対照に未知の型の literal と、deny list の型で pin の PID を持つ literal (red を期待、PID が先、focused re-review 4 の MIN-b) がある、focused re-review 2 の MIN-C、focused re-review 3 の
    IMP-1・MIN-4)、macOS の R1 の (r2) が 0 件 (`*.ips` を時刻と pid で絞る)。tracked の driver に test 専用の分岐が無い。
18. **実装の時に確かめる事実 (delta 8 の scout の問いを coder の確かめに。plan の問いではない)**: (a) driver を `run ROOT TMP` の形で
    直接呼ぶ test が、`foreign_tmp_scene` とそれを呼ぶ 2 つの test (`test_P5c_a_foreign_tmp_directory_is_left_alone`・
    `test_SM27_mutant_is_killed`、`scripts/test_python_suites_driver.py`。3 つは SM27 と同じ commit で外す、§6.3、draft 4.7、MIN-6) のほかに
    あるか (あれば `run ROOT` の形に直す)。(b)・(c) は draft 4.11 で follow-up に移った (`_launch` の `process_group=0` の形と、runner の
    `ps -o stat=` の停止の state。どちらも Q28 のためのもの)。
    (d) G15・G16 の今の assert と、bash の `cp` / `mktemp` に find を持つ変異の有無は designer が `fd5e18cb` で読んだ (§6.1 の G15・G16 の
    行) — 実装の時に同じ tree で一致を見直す。(e) `ubuntu-24.04` の runner で `ulimit -Hc` が 0 でないこと (経路 (iv) の launcher が soft を
    1 に置ける。0 なら pin が launch の前に `resource.getrlimit` で見て値を名指して red、§4.4。macOS は draft 4.7 の probe で unlimited) (focused re-review 2 の MIN-D)。(f) macOS の
    `.ips` の header の `bug_type` のうち、body に `pid` を持たない crash 以外の型の値 (deny list、§6 の (r1)、focused re-review 2 の
    MIN-C、focused re-review 3 の IMP-1)。
19. **機構が頼る kernel の規則 (実装の最初に確かめる。plan の問いではない。draft 4.11 で止める経路の分だけに)**: (a) 保留の止める
    signal を unblock すると、driver が `pthread_sigmask` から返らずにその signal で死ぬこと ((C1)・(C2)。macOS は draft 4.8 の probe で
    確かめた) — Q19 の経路 (i) と Q30 を実装の最初に書いて、macOS と `ubuntu-24.04` の両方で緑にする。成り立たない platform が
    あれば、handler を足して機構を混ぜず、plan に戻る (PM 1651)。(b) pin の interpreter で
    `signal.sigwait`・`signal.sigpending`・`signal.pthread_sigmask` が在り、`Popen` の `preexec_fn` が warning なしで使えること (macOS、
    Python 3.15.2 は確かめた。Linux は pin の版で確かめる)。(c) `git_lines` のほかに driver が起動する同期の helper があるか (あれば
    driver の mask のまま走らせる、§4.3)。**helper が常駐の子を残さないこと (draft 4.9、MIN-7)**: driver の `git` の呼び出しが、helper の
    終わった後も生き残る子 (fsmonitor の daemon、背景の `gc --auto` / maintenance など) を起動しないことを、呼んでいる subcommand と
    その run の後の process で確かめる。残る子は `HELD` を block した mask を継いだまま走り、止める signal が効かない。在れば、その
    helper の呼び出しに常駐を止める設定 (`-c core.fsmonitor=false` など) を足し (mask は戻さない)、PR に記録する。(d) 同時に unblock した
    2 つの保留が番号の小さい方から届くこと ((E7)。SM42 の kill が依る。外れる platform では SM42 が生き残って kill の test が red に
    なるので黙って通らない — その時は plan に戻る)。(e) follow-up に移った (draft 4.11): pty、背景 + `TOSTOP`、SIGCONT の保留、
    orphaned の group、本物の端末での end-to-end (§11 の slot)。(f) **Linux での (A3) (draft 4.10。同 follow-up で、設計の前提ではなく記録に)**:
    `ubuntu-24.04` で「SIG_IGN の signal を block して自分に送り、`sigpending()` を読む」を SIGHUP・SIGINT で 1 回走らせ、結果を PR に
    記録する (probe (A3) の形)。見込みは「保留になる」(Linux は block された signal を無視と数えない、§4.3) で、**設計はどちらの結果にも
    依らない** — 無視を継いだ signal は block しない (設定の文 1a)。記録が示すのは、文 1a の条件が Linux で要ること (外すと PM 1644 に
    反する)。対照として「block していない SIG_IGN の signal を自分に送り、保留にならない」も同じ 2 つで 1 回 (文 1a が依る、どの platform
    でも成り立つ規則)。Q25 の経路 (iv) が pin として見る ((d1) の block の集合に SIGINT・SIGHUP が無い、(d2) の N = 3)。
20. **pin の時間と member の分け方 (draft 4.10、PM 1653 (5)。draft 4.11 で置き直した)**: (a) signal を送る前に red が決まった callback の後、
    `_launch` は猶予を待たずに scratch driver の group を SIGKILL する。その区間の assert は、`b`・`c`・`a` が残した子の 3 つの pid の
    file を待って記録した後にあり、SM13・SM23・SM25・SM38 の kill の test がその経路を通る (各 run が猶予 + 余裕を待たない)。猶予 (5 s、
    §4.3) と H_m (20 s、§6) の値はこの memo のまま。(b) interrupt の pin は 1 本: `scripts/test_python_suites_interrupt.py` (Q19・Q22・Q25・
    Q26・Q27・Q29・Q30・Q33)。(c) `q19_scene`・`q22_scene` の builder と scratch の member の text は interrupt の pin file の中に 1 つあり、
    fixtures に複製が無い (Q19 (1)〜(6)・Q22 (1)〜(3) の assert は builder の中)。fixtures と interrupt の pin file の行数を PR に記録する
    (§7 の実測は interrupt 741 行・fixtures 761 行で、どちらも 1000 に届かない)。(d) `PIN_FILES` は 2 本の新しい pin file を名指し (helper の
    行は fixtures と readers のまま、P6 が緑)、閉じた列の確かめは全 pin file の和で緑。(e) R4 の time 行で interrupt と sched の 2 本を
    §8.1 の見込み (draft 4.12: 約 141 s と約 52 s) と並べて記録し、§8.3 の timeout は R4 の t から規則どおりに決める。

21. **draft 4.12 (`/code-review` max on `003aaef3...6e02fed9`)**: (a) **猶予の打ち切り**: 猶予の loop の打ち切りの条件は
    `Stops.count >= 2` の 1 つで (§4.3)、猶予に入った時の数を控える変数 (`seen` など) が tree に無い。Q33 の (a)・(b) が緑で、
    SM47・SM48 が殺される。Q33 の差し替え (g1)・(g2) は scratch の写しにだけ当たり、find はそれぞれ tracked の driver にちょうど 1 回
    (tracked の driver に test 専用の分岐・環境変数が無い)。(b) **loader の SIGINT と後始末**: Q19 (5)・(6) が 4 経路で緑で、SM49・
    SM50 (経路 (iv))・SM52 (経路 (ii)) が殺される。Q26 の Q22 の緑の run の子は SIGINT を無視し、SM51 が殺される (SM24 も同じ run で
    殺されたまま)。(c) **header**: INTERRUPTION の SIGINT の例外の文が「`load` が handler を戻した後」に狭まり、THE STATED LIMIT に
    §4.3 の限界 (vi)・(vii) の文がある (§4.3 の案文どおり)。`_restore_mask` は変わっていない。(d) **小さな指摘**: `_launch` は
    `KeyboardInterrupt` で scratch driver の PID に SIGTERM を送り、待たずに投げ直す (SIGKILL ではない: SIGKILL は loader を孤児にする。scratch driver が
    自分の止める手順で loader を止める。tree と手で確かめる。猶予 + 余裕の待ちを通らない)。
    driver は block の file を `'ab'` で開く。`JOBS_RE` は `[1-9][0-9]{0,5}` で、Q20 の 7 桁の値が red。`finish` の flush は `None` の
    stream を飛ばす。guard の file の header が driver の `install()` を名指す。SM42 の理由の引数は `(e2) status is -1,`。(e) 番号: Q33 と
    SM47〜SM52 が、この plan・umbrella・PR-a plan・種の memo と tree のどれとも重ならない (§6.3 の「番号」)。

---

## §13 Coordination

相手の一覧は umbrella §6。landing の前に PR-a plan §13 の走査 command を再実行する。

新しい `test_*.py` を足す PR は、この PR の後では他の member と同時に走る。その member が固定の path に書くか、短い待ちの
上限を持つなら、その PR の `tools` job が揺れ得る (§5 行 9)。走査で見つかった PR は umbrella §6 に行を足す。
この PR の後、member が自分の group に残して待たなかった子は run の終わりに driver が止める (§5 行 6b、§4.3.1)。run の後まで
子が生き残ることに頼る member は無い (§4.5 の census は子の寿命に触れていない。在れば走査で umbrella §6 に行を足す)。

§10 の分割の問いで driver の heredoc を別の file に移すなら、python-pin PR-2 (下) の Step 1 と driver の文面の重なりも
その file に移る (draft 4.5、MIN-8)。この PR 自身は set に member を 2 本足す (21 → 23、scripts の root は 6 → 8。draft 4.10 の 3 本目 `jobcontrol` は follow-up の PR が足す)。helper module は足さない (draft 4.11)。`PIN_FILES` (fixtures) と header の pins の
段落を同時に触る PR があれば (下の 2 つは触らない — driver が 2026-12-08 に確かめた: `git grep -n 'PIN_FILES' 375369ec -- docs/plans/2026-10-python-pin-pr2-*.md` と `78a78c4f -- docs/plans/2026-12-local-ci-exclusive-lock.md` が 0 件、対照の同じ式は `278a6d62 -- docs/plans` で 17 件。PR-2 の plan の「§9 SM1–SM6」は plan の sweep の行の番号で、`SM_MUTANTS` の id ではない)、後に入る側が 2 本の名前をすべて合わせる。

**編集する file が重なる既知の相手 (draft 4)**:

- **python-pin PR-2** (plan `375369ec`、未 push なので走査には現れない。PR-a plan §13 の注と同じ)。重なり: (1) この PR は
  `scripts/python-suites.sh` の Step 1 の trap と `pin_err` の寿命を変える (§4.3: `exec` の直前に消す、EXIT trap は `exec` より
  前の失敗の片付けに残る) — PR-2 の plan は driver の Step 1 と `python_pin.py` の protocol に触れる (同 plan の EM13 など)。
  (2) A-iii memo の改訂注記。(3) `ci.yml` の `tools` comment (timeout の行と、この PR が延ばす Timeout の規則)。後に入る側が
  rebase で文面を合わせる (改訂注記は両方を残し、timeout の行は後の PR が自分の run から足す)。なお #916 (`278a6d62`) が
  header の冒頭の段落と THE OFFLINE REGIME の Behaviour half の文面を書き換え、Step 1 と driver の heredoc の後に guard の copy を
  足した。PR-2 の plan がそれより前の文面を指していれば、後に入る側が合わせる。
- **ci-lock** (plan `78a78c4f`、CI/tools lane。`.claude/tools/ci-lock/` に member を 4 本足す: `test_ci_lock_queue.py`・
  `test_ci_lock_run.py`・`test_ci_lock_tasks.py`・`test_ci_lock_mutants.py`。signal・SIGKILL・hold-until-told の子・
  `start_new_session` を使う)。この PR の後の set の時間に加えて、(1) process の木の変更 (§5 行 7: loader は自分の session、
  SIGINT の handler は `default_int_handler`): ci-lock の member が `start_new_session` で起動する子は loader の group を離れる
  ので、driver の中断の signal は届かず、member が `KeyboardInterrupt` で自分の子を止める必要がある (§4.3 の限界 (i)、admission と
  同じ)。(2) §4.5 の要求: (a) 固定名の lock・state dir を使わない (temp の state dir であること)、(b) wall-clock の待ち (TERM →
  10 s → KILL、hold-until-told の readiness) は `tools` comment の延長した規則に従い、自分の final head で nextest と同時の run を
  1 回回す。どちらが先でも、後の PR が final head で測り直す (umbrella §6)。
- **job control parity** (slot `#11-tools-test-job-control-parity`、種の memo `docs/plans/2026-12-tools-test-job-control-parity.md`、
  CI/tools lane。draft 4.11)。この PR の着地の後に、同じ file (driver、header の INTERRUPTION、interrupt の pin file、fixtures、
  A-iii memo の pin file の数) を触る。この PR の後に入るので rebase の相手ではないが、この PR が退役として空けた 11 個の SM の
  番号と、header の THE STATED LIMIT の slot を名指す文は、その PR が使う・外すもの。

**Landing checklist**

1. 走査を再実行する。
2. §12 を全部満たす。
3. landing を PM に報告する: J の既定、`PYSUITES_JOBS`、§8 の数字 (umbrella §10 の 4)。

---

## §14 Provenance

- Draft 1 (2026-12-07、`d93bdec7`): 1 本の memo (`docs/plans/2026-12-tools-test-parallel-members.md`) の §4.5〜§4.8・§8、
  Q15・Q16・Q19・Q20、SM2〜SM5・SM9〜SM11。
- Draft 2 (2026-12-07): PM 1639 で per-PR plan に分けた。draft 1 からの変更: 出力の捕獲をこの PR に (umbrella §5.5 の 1)、
  F3 で崩れた前提を直して tmp の所有を driver に移す (§4.3、`exec`)、中断の経路を 3 つから「driver の PID の 1 つ」に、
  SIGHUP と 2 つ目の signal と「始まっていない member」の扱いを足す、中断時に途中の block を出す (§4.2)、loader が SIGINT を
  既定に戻す、F1 を §4.5 に畳む、PM 1640 の条件を R3 に書く (§8.2)、Q22・SM13・SM16〜SM18 を足す。
- Draft 3 (2026-12-07、base `e3c05334` = PR-a #915 の merge): umbrella §10 の 3 の置き直し。§8.1 を PR-a の run 47841918875 の
  Linux の time 行と M1 (a) で置き直した。PR-a の事実 (`SM_MUTANTS` の閉じた列と `run` に anchor した行、Q14・Q17・Q21 の
  landed の形、21 member、`timeout-minutes` 24、[C4] の Linux の値) を §6.1・§6.3・§4.5・§4.6・§8・§10 に反映した。前提を
  崩した事実は 0 件。
- Draft 4 (2026-12-08、base `278a6d62` = #916 の merge、PM 1643): plan-review の指摘と driver の処置。#916 の後の tree で file 一覧・
  行数・guard の参照を読み直した (guard の copy の失敗を `exec` の前の失敗に、`python_suites_guard.py` は変更しない file)。IMP-1: Q17 (c2)
  を loader の group が全部居ない event の確かめに (§12 の 9)。IMP-2: Q14 のどの形も `PYSUITES_JOBS` を明示。IMP-3: §6 の時間の規則
  (正しい経路は event と順だけ、H = 120 s。Q15 (ii) の 5 s と Q16 の待ちは窓。§12 の 10)。IMP-4: §4.5 (b) を `tools` comment の Timeout
  の規則の延長に、(a) を step 4 に。M1: R5。M2: slot の草稿 `#11-tools-test-admission-floor`。M3: §7 の 1000 行の確認。M4: SM14・SM15 の
  導き直し。M5: `default_int_handler`。M6: stdout と stderr の順を `write(2)` の単位に。M7: §4.1 の N7・D1。M8: 920〜1015 s の出典。
  M9: §4.4 の式。M10・M11: §13 の python-pin PR-2・ci-lock。M12: umbrella §5 の scope-doc の整合。
- Draft 4.1 (2026-12-08): draft 4 の再 review。IMP-A: cap を scene の引数に、hang で殺す変異だけ H_m = 20 s (`hung:` の名指し、
  `TimeoutExpired` の変換)、SM13 を Q22 (1) で、SIGKILL の経路を Q19 (ii) に、Q22 を Q19 の run に。IMP-B: 記録した group の SIGKILL と
  来ない印の上限 = cap の 2 倍。MIN-1: 時間の規則の唯一の例外 (Q19 (3))。MIN-2: Q17 (c2) の pgid = PID の assert。MIN-3: Q17 (c2) の
  主張の範囲。MIN-4: 一時名 + `os.replace`。MIN-5: §4.5 冒頭と step 4 の (a) の 1 文。
- Draft 4.2 (2026-12-08): driver の決定 1 つ: 新しい pin を cohesion の seam で `test_python_suites_sched.py` と
  `test_python_suites_interrupt.py` に割った (§6 冒頭・§6.3 の File 列・§12 の 2、helper は fixtures に 1 つ)。§4.4 の式の pin member を
  4 → 5 本、§7・§8.1 を置き直した (Linux J = 2 の wall 約 278 → 約 233 s、R4 約 242 s、k 約 17)。
- Draft 4.3 (2026-12-08): draft 4.2 の再 review (round 2)。IMP-1: SM9 を Q19 (3) の event で殺す (hang で殺す変異は SM2・SM17)。IMP-2:
  「PR-b の変異は sched / interrupt のちょうど 1 つ」と「閉じた列 = 全 pin file の kill の id の和 (landed の置き場は変えない)」に分けた。
  MIN-a: 各 `_launch` の後に居ない group を記録から外す。MIN-b: 後始末を scene の run ごとに。MIN-c: SIGINT を無視する子も cap の 2 倍で
  終わる。MIN-d: §12 の 10 に H_m と cap の 2 倍。MIN-e: `_launch` の中断経路の猶予 (+10〜15 s)。MIN-f: interrupt の下端と 23 本の表
  (interrupt 約 52 s、Linux J = 1 約 439 s、macOS J = 1 約 955 s・J = 2 約 488 s)。各 draft の全文は git の履歴にある。
- Draft 4.4 (2026-12-08、base `278a6d62`、plan delta 6): PM 1644・PM 1645 と `/code-review` max on `dcdad7fa` の指摘を入れた。
  - PM 1644: SIGQUIT を 4 つ目の止める signal に (131、同じ手順)、継いだ SIG_IGN には handler を入れない (§4.3、header の案文、§3、§2 J5 × J7、§5 行 6a)。棄却: (B) STATED LIMIT に足すだけ (PR-a に無かった後退が残る)。STATED LIMIT (ii) は変えない。
  - PM 1644: Q25 (新しい run なしで Q19 の 4 経路に 4 つの signal を割り当て、経路 (iv) を SIGHUP の SIG_IGN + SIGQUIT に)、SM23 (SIGQUIT を外す、interrupt、Q25 の経路 (iv) で殺す) (§6.2・§6.3、§12 の 13)。
  - `/code-review` max on `dcdad7fa` + PM 1645: 終わった loader の group を止めない欠陥と、reap 済みの leader の PID を PGID として送る再利用の危険。PM 1645 の追加条件 (猶予の間に子孫が全部終わると PGID が空く窓) は、leader を止める手順の後まで reap しない案 (A) で構造的に閉じた (lens は §4.3.1。probe して signal する案 (B) と、その窓を STATED LIMIT に書く案を棄却)。§4.3.1 を新設、J5・§2 の J3 × J5・J1 × J5・§5 行 6b・§11・§13。
  - `/code-review` max on `dcdad7fa` + PM 1645: Q26 (残した子が run の後に居ない、Q22 の緑の run と Q19 の `a`)、SM24 (生きている loader の group だけに送る、interrupt、Q26、H_m) (§6、§12 の 14)。Q16 は `b` の終了の印を待つ形のまま (pid の消滅を待つ形は zombie が残るので窓を使い切る、§4.3.1)。
  - §7 の行数 916〜973 (draft 4.3 は 901〜946)、§8.1 の差分 (interrupt 約 73 s、Linux の J = 2 は約 233〜254 s、R4 約 242〜263 s、k 約 17〜18。推定)。
- Draft 4.5 (2026-12-08、base `278a6d62`): plan delta 6 の焦点を絞った再 review (focused re-review of `229249f7`) と driver の処置。
  PM 1644・PM 1645・§4.3.1 の (A) は変えていない。
  - IMP-1: macOS で zombie だけの group への `killpg` は `EPERM` (reviewer の probe)。`ESRCH` と `EPERM` を無視し、`WNOWAIT` の下で `EPERM` に他の意味が無い理由と、猶予の終わりが `waitid` で zombie を「終わった」と読むことを書いた (§4.3.1)。
  - IMP-2: Q16 を event だけの形に (member `c`、`a` は `c` の開始の印を待つ。「driver が `b` の終わりを見る → `c` が始まる → `a` が終わる」、SM4・SM5 は毎回殺される) (§6.2、§4.3.1)。
  - MIN-3: SM25 (継いだ SIG_IGN にも handler を入れる、Q25 (iv) の 129) と、終了の status は最初の止める signal で決まること (§4.3、§6.3、§12 の 13)。
  - 実装 (2026-12-08、driver): 新しい pin の番号を Q23・Q24 から Q25・Q26 に振り直した (PR-a の `scripts/test_python_suites_member.py` が Q23 (保持する socket の形)・Q24 (guard の entry の置き換え) を使っているため)。本文の Q25・Q26 は draft 4.4/4.5 の記録の Q23・Q24 と同じもの。
  - MIN-4: Q26 の子の消滅の待ちを scene の本体に (後始末より前) (§6.2)。
  - MIN-5: zombie ≤ 23 + 5 × 7 + 7 = 65、process ≤ 72、`RLIMIT_NPROC` / `kern.maxprocperuid` に数えること (§4.3.1)。
  - MIN-6: 50 ms の poll とその理由 (PEP 475)、`Popen.poll` / `wait` / `send_signal` を止める手順の前に呼ばない (§4.3.1、§12 の 15)。
  - MIN-7: macOS の J = 1 を置き直した (draft 4.4 は約 986 s、draft 4.5 は約 988 s (973〜1031)) (§8.1)。
  - MIN-8: §7 の行数を WIP の 997 行から置き直し 998〜1002 行。分割の seam (driver の heredoc、#916 の先例) を名指し、scope の問いとして PM に (§7、§10、§13)。
  - draft 4.5 の focused re-review (CRIT 0 / IMP 0 / MIN 4、driver が直した): §4.4 の後始末も `PermissionError` を無視 / Q16 の SM5 を殺す理由の文 / interrupt の scene の `TMPDIR` を §4.4 の規則に移し置き場を「test の `tmpdir` の下、作業ツリーの外」に / `run` の冒頭で SIGCHLD を SIG_DFL に戻す (§4.3.1)。
  - MIN-9: SM23 の core の残余 (pipe の `core_pattern`、ReportCrash) と、殺された driver の tmp は scene の directory の下 (`TMPDIR`) にあり pin の後始末が消すこと (§6.3)。
- Draft 4.6 (2026-12-08、plan delta 8、PM 1650 と PM が付けた条件 2 つ、driver の決定 4 つ。基準は `fd5e18cb` (実装の commit。`18d9f9ca`
  からの差分は code だけで、この memo は変わっていない)。全 lens が同じ案で、選択は開き直さない):
  - PM 1650 (1): 中断された driver は片付け (報告・止める手順・tmp の削除) の後、最初の止める signal を SIG_DFL に戻して自分に送る
    (SIGQUIT は先に `RLIMIT_CORE` の soft を 0)。`128 + N` は送った呼び出しが返った時だけの fallback。理由は shell が子の signal に
    よる死を見た時だけ script を止めること (probe P2、`/bin/bash` 3.2.57)。Q19 (1) は −N を期待し、SM28 (再送を落とす) を足した
    (§4.3、§6.2、§6.3、§12 の 13)。
  - PM 1650 (2): Ctrl-Z を限界にせず、driver が reap していない loader の group すべてに SIGSTOP を送り、同じ signal で自分も止まり、
    再開で SIGCONT を送る。SIGSTOP を loader に送るのは、loader の group が自分の session の orphaned process group で、SIGTSTP を kernel が
    捨てるため (POSIX XSH 2.4.3、probe P1)。driver 自身を受けた signal で止めるのは、caller に停止が見え、driver の group が orphaned の時に
    誰も再開しない停止を作らないため (probe P3)。§4.3.1 の (A)、止める手順の前に reap しないこと、SIGCHLD の SIG_DFL、継いだ SIG_IGN の
    規則との衝突は無かった。Q28、SM29・SM30・SM31・SM33、`_launch` の中断経路の SIGCONT、Q19 の scene を process group で起動 (§4.3、§4.3.1、
    §4.4、§6、§12 の 16)。STATED LIMIT に driver への SIGSTOP を足した (handler を持てない signal)。
  - driver の決定 (SIGTTIN・SIGTTOU): PM に問わず、SIGTSTP と同じ機構に載せる (PM 1650 の読み: PR-a からの後退は限界として書かない)。
    loader は制御端末の無い自分の session にいるので、この 2 つを受けるのは driver だけ。delta 8 の草稿の §10 の問いは消した。Q28 の
    stage (ii) を SIGTTOU に、SM34 (集合から SIGTTOU を外す) を足し、SIGTTIN は §6.3 の「SM にしないもの」に理由を書いた。
  - delta 8 の designer の発見: delta 8 の草稿の「handler は記録だけで、待ちの loop で応じる」形は、`stty tostop` の下で driver 自身の
    端末への `write` が生む SIGTTOU で `write` の再試行と SIGTTOU を繰り返し、loop に戻らない (PEP 475 と kernel の規則から導いた。
    tty の probe はしていない)。handler は loader の起動の区間の外でその場で応じ、区間の中だけ記録して区間の終わりで応じる形にした
    (§4.3)。pin には端末が要るので SM にしない (§6.3)。
  - PM 1650 (3): 起動の窓 (`exec` の後・driver の handler の前) を構造で閉じた: bash は tmp を作らず、driver が handler の後に `mkdtemp`
    し、自分の source (先頭で読んだ byte) と guard を copy する。lens は全行が同じ案 (§4.3)。棄却: STATED LIMIT に書く、bash が SIG_IGN
    にする (継いだ SIG_IGN の規則と衝突、PM 1650)、`exec` をまたいだ block (bash 3.2 に手段が無い)。Q27 と SM32。
  - driver の決定 (SM27): 実装の commit `fd5e18cb` の rmtree の guard と SM27 とその kill の test は、(3) と同じ実装の commit で外す
    (案ではなく決定)。「作っていない directory を消さない」は構造で成り立つ。SM27 の番号は退役 (§6.3)。
  - driver の決定 (scout の問い): delta 8 の草稿の「実装前に scout で確かめたい事実」は、plan の問いではなく実装の時の確かめとして
    §12 の 18 に置いた。G15・G16 の assert と bash の `cp` に find を持つ変異の有無は designer が `fd5e18cb` で読んだ (§6.1)。
  - PM の条件 (a): guard の copy が bash から driver に移るので、G15 (#916) と G16 (#917) が新しい置き場でも同じ失敗を捕まえるよう、
    §6.1 に 2 行 (各 pin の見るもの: 出力は stderr を合わせたもの、exit 1 ちょうど、今の文言、`member(s) in` なし、scene の `TMPDIR` が空)
    と SM35・SM36 を足し、A-iii memo の §4.2 と §6.1 の G15・G16 の行に注記を足した (同じ commit)。
  - PM の条件 (b): pin は crash report を作らない。core を書く signal で死ぬ process を作るのは SM23 の run (draft 4.5 の tree で既に) と
    Q25 の経路 (iv) の pin 本体 (draft 4.6 の終わり方) の 2 つで、経路 (iv) を driver の写しへの差し替え (d1)・(d2) で判定し、SM23・SM25 を
    signal を送る前に殺す形にした。production の driver に test 専用の分岐は無い。0 の確かめは (r1) (interrupt の pin file、macOS、PID で
    照合) と (r2) (R1 の前後) (§6、§8.2、§12 の 17)。probe P4 (delta 8 の designer) は report を 1 つ作った (扱いは driver が PM に報告)。
  - §0 の Nature と Status、§2 の J5 と 3 組、§3、§5 の行 5・6・6a と新しい 6c・6d・6e、§7 の行数、§8.1 の差分 (interrupt 約 113 s、
    Linux の J = 2 は約 267〜302 s、R4 約 276〜311 s、k 約 19〜21。推定)、§11。
- Draft 4.7 (2026-12-08、draft 4.6 `66a0b88f` の焦点を絞った再 review の指摘 IMP-1・MIN-1〜8。PM 1650 の決定 (SIG_DFL での送り直しと
  `128 + N` の fallback、SIGTSTP・SIGTTIN・SIGTTOU の SIGSTOP での転送、tmp は handler の後に driver が作る、run ごとの crash report 0、
  tracked の driver に test 専用の分岐なし) は変えない):
  - IMP-1 (driver が fixtures の launcher で確かめた: launcher は常に `RLIMIT_CORE` の soft を 0 にする): (d2) の「soft = 0」は空振り
    だった。経路 (iv) の launcher は soft を 1 にし (継いだ値は取らない: 既定の soft 0 の環境で再び空振り、unlimited なら core file を
    書き得る。hard が 0 なら scene は red で名指す)、(d1) が始めの soft を、(d2) が終わりの soft を印に書き、「始めに 0 でなく、終わりに
    0」を assert する。変異 SM37 (送り直しの前の `setrlimit` を落とす) を足し、Q25 の経路 (iv) で殺す (SIGQUIT で死ぬ process は無い)。
    変異は 24 個 (§4.4、§6、§6.2、§6.3、§7、§8.1、§12 の 2・13・17)。
  - MIN-1: job control の停止の応じ方は、再開で S の handler を先に入れ直し、それから SIGCONT (間に来た 2 つ目の Ctrl-Z は記録に畳む)
    (§4.3、§12 の 16)。
  - MIN-2: 止める手順の reap を、loader の起動の区間と同じ記録だけの区間に入れた (`waitpid` から集合から外すまでに reap 済みの PID の
    group へ送らない)。棄却: `signal.pthread_sigmask` で reap の間 block する (同じ「応じない区間」に 2 つ目の機構) (§4.3、§4.3.1、§12 の 16)。
  - MIN-3: handler が呼ぶのは `os.killpg`・`os.kill`・`signal.signal` だけで、どの handler も stdout・stderr に書かない (`tostop` の下の
    `BufferedWriter` への再入) (§4.3、§12 の 16)。
  - MIN-4: 終わり方の送り直しは 1 文で、job control の停止の自分への送りと text が違い ((d2) の find がちょうど 1 回)、signal ごとの
    分岐は `RLIMIT_CORE` の 1 段だけ (§4.3、§6、§12 の 13)。
  - MIN-5: Q27 の自分への SIGTERM を、止める signal の handler を入れる文の直前に (find はちょうど 1 回)。driver の側の順
    (handler → `mkdtemp`) も pin される (§6.2、§12 の 16)。
  - MIN-6: SM27 と同じ commit で `test_P5c_a_foreign_tmp_directory_is_left_alone` と `foreign_tmp_scene` も外す
    (`scripts/test_python_suites_driver.py` の 688〜715 行、−28)。行数を置き直した (§6.3、§7、§12 の 18 (a))。
  - MIN-7: `.ips` の parser に固定の literal の対照 (DiagnosticReports に書かない)、増えた `.ips` を parse できなければ red、(r2) は
    `*.ips` を時刻と pid で絞る (`python*.ips` は大小を区別し `Python-…` を漏らす) (§6、§8.2、§12 の 17)。
  - MIN-8: §8.1 の SM23 (猶予 + 余裕を待ち切る、約 7.5〜8 s) と SM25 (中断経路の SIGINT で止める手順、約 1〜2 s) の内訳を訂正し、SM37
    (約 1〜2 s) を足した。正味約 −2 s で各合計の幅の中なので合計は置き直さない (§8.1)。
  - probe (draft 4.7 の designer): `setrlimit(RLIMIT_CORE)` の soft を 1 と 0 に置けること (macOS、Python 3.15.2、hard unlimited) だけ。
    signal は送っていない。
  - focused re-review 2: MIN-A (記録だけの flag を終える 3 か所は flag を先に下ろしてから記録を読み、空になるまで繰り返す。handler は
    入れ子に走る — probe は SIGUSR1・SIGUSR2 だけ)、MIN-B (handler の規則を禁止 (書く・reap・例外) と許可 (`time.monotonic()` を含む) の
    形に)、MIN-C ((r1)・(r2) で `pid` を求めるのは `bug_type` が crash の型のものだけ、読めない file は短く読み直してから red)、MIN-D
    (SM37 は `setrlimit` の文を `pass` にして構文を保ち、kill は (d2) の soft = 1 で数える。`ulimit -Hc` を実装の時の確かめに)
    (§4.3、§6、§6.3、§12 の 16・17・18)。
  - focused re-review 3: IMP-1、MIN-1..4、実装前の曖昧点 1..5 — IMP-1 ((r1)・(r2) の判定を fail-closed に: pin の PID と一致すれば型に依らず red、`pid` の
    無い file を外すのは既知の crash 以外の deny list の型だけ、list に無い型は `pid` を求める、parser の対照に未知の型の literal、
    §6、§12 の 17・18 (f))、MIN-1 (記録は間に呼び出しの無い 1 文で取って空にし、応じるのはその後、§4.3 の「記録の読み方」、§12 の
    16)、MIN-2 (締め切りのずらしは `responding` を下ろす前、§4.3 の「猶予は止まっていた時間を数えない」)、MIN-3 (handler の許可に
    `os.getpid()`・属性の読み・素の制御・同じ禁止に従う helper、§4.3 の「handler が呼ぶもの」)、MIN-4 (読み直しの 0.2 s / 2 s は pin
    が決める値、最悪 N file × 2 s、§6 の (r1))。probe はしていない。
  - 実装前の曖昧点 1..5 (coder が plan を読んで挙げ、driver が決めた。実装は 0 行): 1 (copy の失敗と止める signal が重なれば signal
    で死ぬ、§4.3、§6.1 の G15)、2 (例外で終わる run も止める signal を受けていれば送り直し、受けていなければ投げ直し、§4.3 と header)、
    3 (経路 (iv) の hard が 0 かは pin が launch の前に `resource.getrlimit` で見る、§4.4、§7、§12 の 18 (e))、4 (Q28 (i) は `b` の
    普通の子を待たない — 殺す変異が増えない、§6.2)、5 (SM23・SM25・SM37 の kill は印の message を `assertMutantKilled` の理由の引数で
    見る、§6、§6.3)。`bug_type` の deny list の値は §12 の 18 (f) で実装の時に確かめるまま (driver の決定 6)。
  - focused re-review 4: IMP-A, MIN-a..c, hang count — IMP-A (終わり方の 4 段: `RLIMIT_CORE` の soft を 0 (signal に依らず毎回) →
    handler を入れた止める signal を SIG_DFL (継いだ SIG_IGN は触らない) → 記録を読む → 決める。どの終わり方も通る 1 つの規則で、段 2
    の後の止める signal は既定の動作で終わらせる。(d2) は 4 つの disposition を書き、SM37 は段 1 だけを落として soft = 1 で殺される。
    段 2 の後の driver に SIGQUIT を送る scene は無い、§4.3、§4.4、§6、§6.3、§12 の 13・16、header)、MIN-a (例外の後の送り直しの前に
    traceback を stderr に best-effort、§4.3)、MIN-b ((r1) の parser の対照に 4 つ目の literal: deny list の型で pin の PID を持つもの
    → red、§6、§12 の 17)、MIN-c (理由の引数は `hung=` を置き換える 1 つの機構、理由の文字列は scene が組み立てる印、§6)、hang で殺す
    変異は 3 つ (SM2・SM17・SM24) に §6 の段落を揃えた。probe はしていない。
- Draft 4.8 (2026-12-08、PM 1651。lens: 設計優先・One issue, one way・Ideal over pragmatic・Security by structure の全行が同じ案。
  generator-layer の除去 — 窓を生んでいた層 (Python の handler) ごと取り除く改訂で、patch ではない)。5 回の焦点を絞った再 review は
  どれも、前の修正が足した窓の中に IMP を見つけた。draft 4.8 は signal の扱いを 1 つの機構に作り直す: driver は 7 つの signal
  (SIGINT・SIGTERM・SIGHUP・SIGQUIT と SIGTSTP・SIGTTIN・SIGTTOU) を最初の文で `pthread_sigmask` で block し、handler を 1 つも
  入れず、保留を main の流れの 1 か所 (`attend`: `sigpending` → 止める signal は `sigwait` で取る、job control の停止は SIGSTOP →
  unblock → block → SIGCONT) で読んで応じる。終わり方は `RLIMIT_CORE` 0 → 送り直し → unblock → exit。loader は `preexec_fn` で
  driver が継いだ mask に戻して起動する (§4.3)。
  - **覆したもの** (どれも draft 4.6・4.7 と focused re-review 1〜4 の記述):
    - 「`signal.pthread_sigmask` は 2 つ目の機構」という棄却 (`32e10e86` の §4.3 の「reap の区間も記録だけ」の棄却、§12 の 16 の
      「`pthread_sigmask` の 2 つ目の機構は無い」、この節の Draft 4.7 の MIN-2 の「棄却」)。draft 4.8 では block が唯一の機構で、
      handler の側が無くなる。Draft 4.7 の項の記述は当時の記録として残す。
    - handler の中で応じる形 (delta 8 の designer の「handler はその場で応じ、loader の起動の区間だけは後で」)。
    - 記録だけの区間 (loader の起動、止める手順の reap、応じている間の `responding`) と、その終わりの規則 (flag を先に下ろし、1 文で
      記録を取って空にし、空になるまで繰り返す。focused re-review 2 の MIN-A、focused re-review 3 の MIN-1)。
    - handler が呼ぶものの禁止と許可 (draft 4.7 の MIN-3、focused re-review 2 の MIN-B、focused re-review 3 の MIN-3) と、締め切りの
      ずらしを `responding` を下ろす前に置く規則 (focused re-review 3 の MIN-2)。
    - job control の停止の handler の期間 (最初の loader の前に入れ、最後の reap の後に SIG_DFL に戻す) と、再開で handler を先に
      入れ直す順 (draft 4.7 の MIN-1)。driver は自分に停止 signal を送らない (保留を届かせる)。
    - 終わり方の 4 段の中身 (focused re-review 4 の IMP-A: 段 2 = handler を入れた止める signal を SIG_DFL に戻す、段 3 = 記録を読む)。
      段の数と「どの終わり方も通る 1 つの規則」は保ち、中身を「core を切る → 送り直す → unblock → exit」に置き直した。「N を記録
      した後に来た別の止める signal で死ぬ」非主張は無くなった。
    - 例外で終わる run の「止める signal を受けていなければ投げ直す」(実装前の曖昧点 2 の後半、focused re-review 4 の MIN-a)。driver が
      traceback を自分で出して exit 1 に揃えた (caller に見えるものは同じ)。
    - 「継いだ SIG_IGN には handler を入れない / 戻さない」の列挙。規則 (PM 1644) は保ち、成り立たせ方が「無視された signal は
      保留にならない」構造になった。
    - 50 ms の poll の理由 (PEP 475 が `waitpid` を再開する) を、`sigtimedwait` が macOS に無いことに置き直した (§4.3.1)。
  - **保ったもの**: PM 1650 (1) (最初の止める signal での死、SIG_DFL、`RLIMIT_CORE` の soft 0、返った時だけ `128 + N`)、(2) (job
    control の停止の転送、SIGTTIN・SIGTTOU も同じ集合)、(3) (tmp は signal を押さえた後に driver が作る)、継いだ SIG_IGN の規則、
    `WNOWAIT` と「止める手順の前に reap しない」、SIGCHLD の SIG_DFL、50 ms の poll、crash report 0 ((d1)・(d2) の差し替え、(r1)・
    (r2)、tracked の driver に test 専用の分岐なし)、理由の引数での kill。
  - **変わる振る舞い 1 つ (PM に名指す)**: `stty tostop` の下で背景に回された driver の出力は、止まらずに端末に出る (SIGTTOU を
    block した process の書き込みを kernel は signal なしで通す。§4.3 の限界 (iv)、§5 行 6c)。
  - **IMP の類の表**: §4.3 の「IMP の類と新しい機構」— (a) 入れ子の handler、(b) flag と記録の順、(c) 終わり方の後の止める signal、
    (d) `signal.signal()` の取りこぼし、(e) reap の途中の handler、(f) `tostop` の下の handler の書き込み、(g) 締め切りのずらし、
    (h) 起動の区間、(i) 2 つ目の signal での死 — はどれも構造で無くなる。残るものは同じ節に名指した: 応じるまでの遅れ (loop の
    中は 50 ms、loop の外はその段の終わりまで)、保留が集合であること、起動の窓 (作る順で閉じてある)、`tostop`、probe していない
    kernel の規則 2 つ。
  - **pin と変異**: Q29 (loader の mask) と Q30 (終わり方に入った後の止める signal) を足し、変異は SM38・SM39 を足して 26 個。
    SM23・SM25・SM31・SM34・SM37 は同じ性質を新しい機構の上の形に書き直した。落とした SM は無い (取り除いた機構には SM が無かった)。
    SM27 は退役のまま。Q25 の (d1) は「handler を持つ」から「block されている」に、Q27 の差し替えは block の文の直前に (§6、§6.2、
    §6.3、§12 の 2・13・16・17・19)。
  - **時間**: interrupt は約 +9 s (7〜11) で約 120 s (Linux)。各合計は §8.1 の「draft 4.8 の差分」。
  - **probe (draft 4.8 の designer、macOS、Python 3.15.2、SIGUSR1・SIGUSR2 だけ、同時に 2 process まで)**: §4.3 の (A1)〜(A3)・
    (B1)〜(B4)・(C1)・(C2)・(D)。SIGQUIT など core を書く signal は送っていない。SIGTSTP・SIGTTOU・端末は probe していない
    (§12 の 19 が実装の最初に確かめる)。
- Draft 4.9 (2026-12-08、PM 1652 の form P と、focused review of `4145d349` (fable の reviewer) の IMP-1・MIN 7 つ。draft 4.8 の機構
  — block して `attend` で読む — は変えず、その上に足した)。
  - **IMP-1 (`stty tostop`、PM 1652 が form P を選んだ)**: draft 4.8 は SIGTTOU を block するので、背景の driver の出力が止まらずに
    出た (PR-a に無かった後退)。draft 4.9 は `attend` の中で述語「背景にいて、端末の `TOSTOP` が立っている」を読み、真なら driver が
    自分の group に SIGTTOU を送って保留にし、今ある job control の応じ方を通る (§4.3 の「端末への書き込み」)。designer が決めたこと:
    (1) **`attend` を呼ぶ所は 4 つ** — 2 つの loop の先頭に、loader の居ない静止点 S1 (最初の出力の直前) と S2 (最後の reap の直後・
    終わり方の出力の前) を足した。S1 より前に書く文は無い (§4.3 の `attend`、§12 の 16 (d))。(2) **背景の区間に 1 回** — 状態は
    `_pend_tostop` だけが書く。orphaned の group では自分で送った SIGTTOU が捨てられて述語が真のまま残るので、状態が無いと 50 ms
    ごとに loader を止めては再開する。PR-a の後はその場合 `EIO` だった。(3) **自分に送る文は 2 つで形が違う** — 送り直しは
    `os.kill(os.getpid(), N)`、述語の側は `os.killpg(os.getpgrp(), signal.SIGTTOU)` (kernel が背景の書き込みに対して送る相手 = 書いた
    process の group と同じ)。(d2) の find (`os.kill(os.getpid()`) は一意のまま (§4.3 の「tree の形」、§6、§12 の 13)。draft 4.8 の
    「driver が自分に signal を送る文は tree に 1 つだけ」を覆した。(4) 応じ方に段 4 (再開の直後の読み直し) を足し、Ctrl-Z → `bg` を
    閉じた。保留があれば loader を再開せずに unblock に戻る。(5) `attend` の中の順を「保留を読む → 止める signal → 述語」に固定した。
    PM が名指すよう求めた差は §4.3 の (α) 書くものが無くても止まる、(β) 述語を読んでから書くまでの 1 周の窓、(γ) 再開の直後の
    読み直し。designer が足した残りは (δ) 同じ背景の区間の 2 度目は止まらない (§10 の PM への問い (2) に閉じる形の候補と lens)。
    限界 (iv) は「背景の出力はすべて出る」から 3 つの残りに狭まった。
  - **pin**: Q28 の stage (iii) (経路 (iii)、述語の本体を「印の file が在れば真」に差し替え)。PM の brief の形 (印 → 停止を待つ →
    `tick` → 印を消す → SIGCONT → SIGHUP) から 2 点変えた: (a) **SIGHUP を印の直後、停止の前に送る** — 述語を読まない driver (SM40) は
    印だけでは何も起こさず、「停止を待つ」は hang でしか殺せない (`tick` を停止の前に書く形は、正しい driver でも loader が 50 ms の
    間に `tick` を見得るので時刻に依る)。印の後の SIGHUP は SM40 に止める手順を始めさせ、`b` の `KeyboardInterrupt` の印という event を
    起こす。正しい driver では `attend` の中の順 (上の (5)) により、その印は SIGCONT より前にはできない。(b) **印を置いたまま
    SIGCONT する** — 「区間に 1 回」の状態を同じ stage で見る (SM41)。Q31 (本物の pty、2 process、述語の 4 通りと保留が空。pty の無い
    環境でだけ理由を書いて skip)。
  - **MIN-1**: 起動の窓の端の 1 点 (C の handler が文 1 の直前に受けた SIGINT は block の後に `KeyboardInterrupt` になり、SIGINT による
    死ではなく `128 + 2` の exit。CPython の source からの推論で、probe していない) を §4.3 に書いた。
  - **MIN-2**: SM31 の殺される理由を直した (draft 4.8 の「段 3 で止まる」は誤り: N = SIGTERM では段 3 は N だけを unblock する。
    draft 4.9 では reap の直後の S2 が応じ、SIGINT を無視する子が居ないので Q28 (ii) で red)。
  - **MIN-3**: 「driver は必ず N で死ぬ」の pin — Q19 の経路 (i) の run に、段 1 の直前に自分へ SIGHUP を送る差し替えを当て、−2 を
    期待する。SM42 (N がある時も 7 つを unblock) は −1。reviewer の例 (経路 (ii) に外から SIGHUP を足す) は採らなかった: 外から送った
    SIGHUP は猶予の loop の `attend` が取って猶予を打ち切り、段 3 まで保留に残らないので、SM42 が生き残る。差し替えなら時刻に依らず
    段 3 に保留が残る。経路 (i) にしたのは変異の run が猶予を払わないため。
  - **MIN-4**: Q28 (i) の再開を「SIGINT → SIGCONT」に (bash の `kill %1` の形)。SM43 (応じ方が `HELD` を unblock) は再開の時に SIGINT で
    死に、Q19 (2) で殺される。
  - **MIN-5**: launcher は mask を `SIG_SETMASK` でちょうど決める (空、Q29 の経路 (i) だけ `{SIGUSR1}`) (§4.4、Q29)。
  - **MIN-6**: 4 段を通らない終わり方は usage の誤り (設定の文 1 の条件を argv の `run ROOT` の形にし、block の前に決まる)・文 1 より
    前の死・SIGKILL の 3 つ。4 段の前の flush は best-effort (`BrokenPipeError` が 4 段を飛ばさない) (§4.3、§12 の 13)。
  - **MIN-7**: §12 の 19 (c) に、`git` の helper が常駐の子を残さないことの確かめ。
  - **変異**: SM40 (`attend` が述語を読まない、(t1))、SM41 (区間に 1 回の状態を見ない、(t2))、SM42 (N がある時も 7 つを unblock、
    (e2))、SM43 (応じ方が `HELD` を unblock、(q2))、SM44 (述語が `TOSTOP` を見ない、(p1)) を足して 31 個。どれも理由の引数付きの event で
    殺す。hang で殺す変異は 3 つのまま。変異にしないもの: 本物の端末の end-to-end、応じ方の 4 と S1・S2 を落とす形 (§6.3)。
  - **時間**: interrupt は約 +7 s (5〜10) で約 127 s (Linux)。Linux の J = 2 は約 283〜323 s、R4 は約 292〜332 s、k は 20〜23 で 24 を
    越えない見込み (§8.1 の「draft 4.9 の差分」)。
  - **probe (macOS、Python 3.15.2、同時に 2 process。SIGTSTP・SIGTTOU・SIGCONT・SIGKILL と SIGUSR1・SIGUSR2 だけ。core を書く signal は
    送っていない)**: reviewer の `tty_probe.py` を designer が再実行して (E1)〜(E4) を確かめ、(E5) 述語の 4 通りと pipe の fd、(E6)
    `os.killpg(os.getpgrp(), SIGTTOU)` の保留・停止と `waitid` の `si_status`、(E7) 同時に unblock した 2 つの保留の届く順を足した
    (§4.3)。Linux と orphaned の group は probe していない (§12 の 19)。
- Draft 4.10 (2026-12-08、**PM 1653** と、focused re-review of `cf402092` (fable の reviewer) の IMP-A・IMP-B・MIN-1〜4。draft 4.9 の機構 —
  block して `attend` で読み、述語で自分を止める — は変えず、その上で直した)。
  - **IMP-A (PM 1653 (a)) — 止める signal が先**: 止める signal を取ったか保留にある時、driver は `_pend_tostop` を呼ばない (§4.3 の
    「止める signal が先」)。draft 4.9 は応じ方の 4 が無条件に述語を読み、「止まっている間の止める signal」の記述 (再開して止める手順に
    入る) と食い違っていた: 止まっている job への `kill %1` や端末を閉じた時の SIGHUP + SIGCONT で、再開した driver がもう 1 度止まった。
    応じ方の番号を置き直し (3 = block、4 = 読み直し、5 = SIGCONT)、帰結 (中断の報告は背景 + `TOSTOP` でも端末に出る) を限界 (iv) と
    「PR-a との差」の (ε) に足した。
  - **IMP-B — 書く fd だけを読む**: 述語は fd を引数に取り、`attend(loaders, fds)` が渡す (L1・L2・S1 は stdout、S2 は stdout と、その
    終わり方が stderr に書く時だけ stderr。§4.3 の「書く fd」)。draft 4.9 の「どちらかの fd」では、`> log &` の緑の run が、端末に何も
    書かないのに止まった。(α) の議論 (止まる run は PR-a の後も止まっていた run) を書く fd の形で書き直した。MIN-4 (Q31 が述語をどう
    呼ぶか) は fd の引数で決まった。
  - **SIGCONT を 8 つ目の signal に (PM 1653。draft 4.9 の §10 の問い (2) を採った)**: `HELD` に SIGCONT を足し、`attend` が保留の
    SIGCONT を読んで「この背景の区間で送った」の状態を戻す。決まった段は仕様 (POSIX の端末の access control の規則: 背景の group の
    書き込みは、再開された後もその度に止まる) と PM 1650 の読み。**覆したもの: draft 4.9 の (δ)** (「1 度止まった後の `bg` を『書いて
    よい』と読む」、driver-defined)。順は「保留の読み → SIGCONT で状態を戻す → (止める signal が無ければ) 述語」で、`attend` の 3・4 と
    応じ方の 4 が通る 1 つの関数 `_settle`。SIGCONT は unblock → block の 2 文で取る (`sigwait` しない: 停止 signal の生成が保留の
    SIGCONT を捨てる、probe (G3))。状態の役割は「再開の来ない group (orphaned) で 50 ms ごとに送らない」に狭まった。loader は今までどおり
    継いだ mask で起動する (Q29 は 8 つを見る)。
  - **MIN-1** (先の停止が「区間に 1 回」を使い切る): SIGCONT の読みで無くなる — 状態は再開のたびに戻る (§4.3 の「SIGCONT の読み」)。
    **MIN-2**: 述語は `(OSError, termios.error)` を握り、`os.tcgetpgrp` を先に読む (`termios.error` は `OSError` の subclass ではない、
    probe (G8))。**MIN-3**: Q31 は pty が無ければ skip ではなく、理由を名指して red (この suite では skip は red)。
  - **pin の作り直し**: Q28 (iii) は SIGHUP に依らない 5 段 (s1)〜(s5) に — 6 member の tree で「`c` を放す → `d` が始まって終わる →
    `e` が始まる」を「印の後に loop が回った」の event にし、(t1) 述語を読まない (SM40)、(t2) 再開で状態を戻さない (SM45、draft 4.9 の
    (t2) の期待値の逆)、(t3) 止める signal が保留でも止まる (SM46) をどれも event で殺す (hang なし)。**SM41** (状態を見ない) は再開の
    ある group では正しい driver と同じに振る舞うので、Q28 (iii) では殺せない。新しい **Q32** (orphaned の group の run、送る文の直前に
    1 行書く差し替え) が (t4) の event で殺す (§12 の tree の確かめに落とさなかった)。Q31 は fd ごとの形。
  - **pin の時間 (PM 1653 (5)、どちらも PR-b の中)**: (case 4) signal を送る前に red が決まった run は `_launch` が猶予を待たずに
    SIGKILL する — SM13・SM23・SM25・SM38・SM40・SM41 (§4.4。kill の判定は変えず、猶予と H_m の値も変えない)。(case 1) interrupt の member を
    cohesion の seam で 2 本に: `test_python_suites_interrupt.py` (止める経路: Q19・Q22・Q25・Q26・Q27・Q30 と 13 の変異) と
    `test_python_suites_jobcontrol.py` (job control: Q28・Q29・Q31・Q32 と 12 の変異。自分の経路 (i)・(ii)・(iii) の run を持つ)。
    `q19_scene`・`q22_scene` は fixtures に移し、`PIN_FILES` は +1、閉じた列の確かめは pin file の和のまま。§4.4 の式 (pin member 6 本)、
    §4.3.1 の zombie の上限 (73) と process の上限 (81)、§13 (21 → 24 本)、A-iii memo の P6 と Lines。
  - **変異**: SM45・SM46 を足して 33 個 (SM40 は置き場を `_settle` に、SM41 は Q32 に、SM42・SM43 は `HELD` の 8 つに)。変異にしない
    もの: `attend` が渡す fd の取り違え、SIGCONT の取り方と読む順 (§6.3。§12 の 16 が tree で確かめる)。
  - **時間**: interrupt 約 75 s (67〜92)、jobcontrol 約 42 s (37〜52) (Linux。和は約 117 s、draft 4.9 の 1 本は約 127 s)。Linux の J = 2 は
    約 276 s (265〜296)、R4 は約 285 s (274〜305)、k は 19〜21 で 24 を越えない見込み。timeout は R4 の測定から規則どおりに決める (§8.1 の
    「draft 4.10 の差分」、§8.3)。
  - **§10**: 問い (2) は PM 1653 が答えた。開いたもの: (3) fixtures の行数 (見込みの上端が 1000 に届く。seam の候補を名指した)、
    事実の確認 1 件 (Linux で block した SIG_IGN の signal が保留になるか — draft 4.8 の「継いだ SIG_IGN の規則は構造で成り立つ」が
    依る (A3) は macOS の probe だけ。§12 の 19 の (f) が受ける)。
  - **probe (macOS、Python 3.15.2、同時に 2 process。送ったのは SIGTTOU・SIGCONT・SIGKILL だけ。core を書く signal は送っていない)**:
    reviewer の `probe49.py` を designer が再実行して (G1)〜(G3)・(G7)・(G8) を確かめ、(G4) 保留の SIGCONT の unblock → block、(G5) SIG_IGN の
    SIGCONT の保留、(G6) orphaned の group で自分に送った SIGTTOU を足した (§4.3)。Linux は probe していない (§12 の 19)。
  - **follow-up (2026-12-08、driver の決定 4 つ。draft 4.10 の §10 に designer が挙げた点への答え)**:
    - **(1) 中断の scene の置き場**: `q19_scene`・`q22_scene` の builder、その helper、scratch の member の text は、fixtures ではなく
      新しい helper module `scripts/python_suites_scenes.py` に置く。draft 4.10 の fixtures の見込み (約 930〜1000 行) は上端が 1000 に
      届いた — file を線の上に計画せず、seam を先に採る (CLAUDE.md の 1000 行の規則)。見込みは fixtures 約 710〜745 行、scenes 約
      235〜285 行 (§7)。scenes は fixtures を import し、2 本の pin file が scenes を import する。member ではない (本数 21 → 24 と閉じた
      列の和は変わらない)。**driver の決定との差 1 点**: 決定は「`PIN_FILES` に入れない」だったが、`PIN_FILES` は helper module も含む列で
      (fixtures・readers が載っている)、P6 が「pin file が import する module」と「pin helper を import する file」を列に求めるので、
      scenes は helper の行として載せる (載せないと P6 が red。§4.6、§6.1 の P6 の行)。§10 の (3) は閉じた。
    - **(2) 継いだ SIG_IGN の規則を 2 つの platform で構造に**: 設定の文 1a が止める signal 4 つと停止 signal 3 つの disposition を先に
      読み、SIG_IGN でないものと SIGCONT を `HELD` にして、文 1b がそれを block する。起動時に無視されていた signal は block されず、
      保留にならず、loader の中でも無視のまま。`HELD` は 1 度計算した 1 つの集合で、保留の読み (`sigpending() & HELD`)・`sigwait`・
      unblock・block はこれだけを使う (応じ方は `JOB_HELD`)。文 2 の条件は `SIGINT in HELD`。**覆したもの**: draft 4.8〜4.10 の「8 つを
      無条件に block する」と、それが依った「block した SIG_IGN の signal は保留にならない」(probe (A3)、macOS だけ) — Linux は保留に
      する (driver が渡した事実。designer は測っていない。§12 の 19 の (f) が記録する)。**SIGCONT は除かない** (lens は全行が同じ、
      §4.3): 無視に caller の選びが無く、除くと状態を戻す合図の代わりが無い。`_pend_tostop` は SIGTTOU が `HELD` にある時だけ送る。
      Q25 の (d1) は block の集合が SIGINT・SIGHUP を除く 6 つちょうどであることを先に見る。**SM25** は「文 1a の条件を外す」に置き
      直し、kill の印は `(d1) SIGHUP is blocked though inherited as ignored`。Q29 と SM38 の期待値は変わらない (経路 (i) の `HELD` は
      8 つ)。Q27 の差し替えは文 1b の直前。header の INTERRUPTION の文を書き直した (+1 行)。§10 の事実の確認は閉じた。
    - **(3) umbrella §5.1 の PR-b の行**: `scripts/test_python_suites_jobcontrol.py` と `scripts/python_suites_scenes.py` を足した。
    - **(4) MIN-1**: 読みは変えない (状態が再開のたびに戻るので無くなる)。re-review が review の本文と突き合わせる。
- Draft 4.11 (2026-12-08、**PM 1654 — user の答え = 案 Y**、PM 1655。draft 4.10 (`d8f04d43`) の review の後)。job control を PR-b から
  外し、後続の PR に移した。機構 (block して `attend` で読む、handler なし) は変えず、対象の集合が止める signal 4 つに小さくなる。
  - **決定の扱い — 覆さず、置き場を移す**: PM 1650 (2) (job control の停止を限界にせず直す)、PM 1652 (背景 + `TOSTOP` の述語、form P)、
    PM 1653 のうち job control の部分 ((a) 止める signal が先、書く fd だけを読む、SIGCONT の読み、Q28 (iii)・Q31・Q32 の形、member の
    分け方) は**覆していない**。効く場所が PR-b から follow-up の PR (slot `#11-tools-test-job-control-parity`、種の memo
    `docs/plans/2026-12-tools-test-job-control-parity.md`) に移った。PR-b の中では、その PR が着地するまで、PR-a に無かった差
    (Ctrl-Z で driver だけが止まる) が限界 (v) として残る。PM 1651 (機構は 1 つ) と PM 1653 (5) の case 4 (即時の片付け) は PR-b に残る。
  - **設計原則との関係**: scope を削る選択なので、*Ideal over pragmatic* の例外にあたる — user が明示して選んだ時だけ取れる路線で、
    PM 1654 がその明示 (user の答え、案 Y)。designer・driver の判断で取ったものではない。*TODO 先送り禁止* は §11 の slot (受け側、
    Re-eval-date 2026-12-22、順は PR-b の着地の後・githooks のテスト費用の提案の P1 (PM 1649) より先) で満たす。*One issue, one way* は保たれる: 機構の規則は
    「応じる signal は block して `attend` で読み、応じない signal には触らない」で、停止 signal は SIGSTOP と同じ側に移るだけ
    (2 つ目の機構・handler・disposition の切り替えを足さない)。
  - **外したもの**: 停止 signal 3 つと SIGCONT の block (`JOB_SIGNALS`・`JOB_HELD`・`HELD` の SIGCONT)、job control の応じ方、述語
    `_background_tostop`・`_pend_tostop`・`_settle`、`attend` の 3・4 と `fds` と返り値、静止点 S1・S2 (`attend` を呼ぶ所は 4 → 2)、
    「SIGCONT は除かない」、限界 (iv) (欠番)、§4.3.1 の SIGSTOP・SIGCONT、`_launch` の中断経路の SIGCONT、Q19 の scene の
    `process_group=0` の形 (`_launch` の既定に戻した)、Q28・Q31・Q32、`scripts/test_python_suites_jobcontrol.py`、probe (E1)〜(E6)・
    (G1)〜(G8) を前提として引く所、§12 の 18 の (b)・(c) と 19 の端末・SIGCONT・orphaned の確かめ。変異は SM29・SM30・SM31・SM33・SM34・
    SM40・SM41・SM43・SM44・SM45・SM46 の 11 個を外して 33 → **22 個** (番号は PR-b では退役、follow-up が同じ番号で足す)。
  - **保ったもの**: 止める signal 4 つの block (無視を継いだものは block しない、設定の文 1a・1b・2) と `attend`、`_restore_mask`、
    終わり方の 4 段 (`RLIMIT_CORE` 0、送り直し、N だけの unblock、`128 + N` の fallback)、起動の窓 (driver が block の後に tmp を作る)、
    `WNOWAIT`、crash report 0 ((d1)・(d2)、(r1)・(r2))、case 4 (SM13・SM23・SM25・SM38)。
  - **形が変わったもの**: `HELD` は `STOP_SIGNALS` のうち無視を継いでいないもの (最大 4 つ)。Q25 の (d1) の block の集合の期待値は
    「SIGTERM・SIGQUIT の 2 つちょうど」。SM25 は「4 つすべてを `HELD` に」(印は同じ)。Q29・SM38 は interrupt の経路 (i) に移り、期待値は
    「4 つの止める signal が無く、SIGUSR1 が在る」。SM42 の `HELD` は 4 つ。tree の形は「自分に送る文は送り直しの 1 つ」に戻った。
    `pthread_sigmask` を呼ぶ所は 7 → 3。zombie の上限は 65、process の上限は 72 (§4.3.1。draft 4.5 の値)。
  - **member と scenes (designer の決定、PM 1654 の基準)**: interrupt の member は 1 本に戻した — job control の抜けた interrupt は
    約 75.5 s で set の最長ではなく、割る理由 (job control の run を別の member に払わせる) が無い。helper module
    `scripts/python_suites_scenes.py` は作らない: lens — *設計優先* (新しい module を足す前に今あるもので) → builder は使い手が 1 本なので
    今の tree のとおり interrupt の pin file に残す。*1000 行の規則* → fixtures の見込みは約 685〜710 行 (builder を fixtures に置く形でも
    約 875〜925 行) で、分ける seam を先に採る理由が無い。*One issue, one way* → builder は 1 つのまま。全行が「作らない」。2 本目の
    使い手が現れる follow-up が置き場を決める (§4.6、§7、§11)。
  - **PR-b の中で直した draft 4.10 の review の残り (止める経路の側)**: (1) IMP-2 (即時の SIGKILL の時点で記録に無い loader) は止める
    経路の tree には当たらない (`b`・`c` が枠を持ち、枠を空ける印が無いので、記録の後に起動される loader が無い) が、`a` が残す子
    (Q26) の pid の file を signal の前の区間より先に待つと書いていなかった隙間を閉じた (§4.4、Q19 の行、§12 の 20 (a))。(2) MIN-1:
    header の「(in the loaders too)」は SIGINT について偽だった (loader は起動時に `default_int_handler` を入れる) — header の案文と
    §4.3 の「継いだ SIG_IGN の規則」に SIGINT の例外を書いた。(3) MIN-2: 「fixtures の `q19_scene`」(§6.2 の Q19 の行)、§13 の
    「fixtures に移す」、A-iii memo の helper module の数の名残を、上の決定に合わせて直した (A-iii memo の「two helper modules」は
    scenes を作らないので正しいまま)。job control の IMP-1・MIN-3・MIN-4・IMP-2 は直さず、slot と種の memo に未処理として載せた。
  - **header**: INTERRUPTION の 1 文目を止める signal だけにし、job control の応じ方と `stty tostop` の文を外して、THE STATED LIMIT に
    PR-a との差 (Ctrl-Z は driver だけを止め loader は走り続ける、`stty tostop` の下でも止まるのは driver だけ、止まっていた時間は
    猶予に数える、止まっている間の止める signal は再開の後に応じる) と slot の名前を書いた (§4.3 の案文、40 行)。
  - **時間 (推定)**: interrupt 約 75.5 s (67〜93)、sched 約 51 s、23 本。Linux の J = 2 は約 235 s (230〜255)、R4 は約 244 s (239〜264)、
    k は 16〜18。macOS は J = 1 約 990 s、J = 2 約 523 s、J = 5 約 351 s (§8.1 の「draft 4.11 の置き直し」)。行数は §7。
  - **ほかの file**: umbrella §5.1 (PR-b の行から `jobcontrol` と scenes を外し、3 行目に follow-up の PR)、A-iii memo (pin file の数を
    3 本から 2 本に戻した)、種の memo (新規、未 plan-review)。probe はしていない。
- **Draft 4.12 (2026-12-08、source = `/code-review` max on `003aaef3...6e02fed9`、branch `ci-tools-test-parallel-sched`。review が読んで確かめた指摘を
  plan に入れた。code は変えていない — coder が焦点を絞った再 review の後に入れる)**:
  - **IMP-1 (code と plan の食い違い)**: `6e02fed9` の `stop_loaders` は猶予に入った時の数 `seen = Stops.count` を控え、それより増えたら
    打ち切っていた。plan §4.3 は「最初の止める signal が N を決め、2 つ目が猶予を打ち切る」。例外の経路 (Ctrl-C が `tee` を止めた後の
    `release()` の `BrokenPipeError` など) では保留の 1 つ目を猶予の最初の `attend` が取って即座に打ち切り、1 周で違う番号の 2 つを
    取った時は打ち切らなかった。plan は条件を絶対の数 (`Stops.count >= 2`) と書き、経路に依らないことを 4 つの場合で示した (§4.3、
    §4.3.1、header の案文)。
  - **IMP-2・IMP-1 の pin**: Q33 (scratch の `GRACE` を差し替え (g1) で 3600 s に。(a) 普通の経路で猶予の間の 2 つ目で打ち切る、
    (b) 例外の経路 = 差し替え (g2) の自分への SIGTERM + 例外で、保留の 1 つ目は打ち切らない)、SM47 (打ち切りを消す、hang)・SM48
    (`seen` の形、(b) の event)。IMP-1 の変異の scene は core を書く signal なしで作れる (SIGINT・SIGTERM・SIGHUP と自分への SIGTERM だけ)
    ので、絶対の数の pin だけに縮めずに両方を置いた。
  - **IMP-3**: Q19 の `c` が `addCleanup` の印を書き (Q19 (6)、4 経路)、経路 (iv) で SM49 (`load` の `default_int_handler` を消す)・
    SM50 (`doCleanups()` を消す) を殺す。
  - **小さな指摘 (4)〜(12)**: header の SIGINT の例外を狭め、限界 (vi) (無視を継いだ loader の `load` 前の SIGINT と、caller が block した
    SIGINT) と (vii) (`doCleanups()` だけで、`tearDown`・class・module の後始末は走らない) を足した (`_restore_mask` は変えない)。`_launch`
    は自分への `KeyboardInterrupt` で scratch の group を即座に SIGKILL (§4.4)。Q22 の残す子は SIGINT を無視し、`b` の普通の子は
    SIGINT の印を書く (Q19 (5)、SM51・SM52)。block の file は `'ab'` (§4.2)。SM42 の理由は `(e2) status is -1,`。`JOBS_RE` は 6 桁まで
    (§4.1、Q20)。guard の header は driver の `install()` を名指す (§4.6)。`finish` は `None` の stream を飛ばす (§4.3)。
  - **番号**: Q33、SM47〜SM52 (SM1〜SM46 は使用済みか退役。follow-up が保つ Q28・Q31・Q32 と SM29〜SM46 の 11 個とも重ならない、§6.3)。
  - **時間 (推定)**: interrupt 約 75.5 → 約 141 s (128〜164)、sched 約 52 s。Linux の set の最長が interrupt になり、J = 2 の wall は約
    295 s (282〜318)、R4 は約 304 s (291〜327)、k は 20〜22 (§8.1 の draft 4.12)。interrupt を割るかは §10 の driver への問い (推奨は
    R4 まで割らない)。
  - **ほかの file**: なし (この plan だけ)。probe はしていない。
  - **4.12 re-review fixes (焦点を絞った再 review、draft 番号は 4.12 のまま)**: (IMP-A) Q19 (5): `b` の普通の子は J = 2 の負荷で handler を
    入れる前に SIGINT を受け得て、正しい driver が (s1) で red になる (時刻に依る) — 子は handler を入れてから ready を知らせ、`b` は
    `record_ids` の前に ready を読む (SIGINT を無視する子 `IGNORING` と同じ handshake、Q19 の builder の記述と (5))。(MIN-1) Q33 の launcher
    は `ignore=()` (4 つの止める signal を SIG_DFL にしてから起動) で、`nohup` の下でも (b) の SIGHUP は `HELD` に入る。(MIN-2) Q26 の子は
    ids を書く前に SIGINT を SIG_IGN にする。(MIN-3) SM28 の理由も `%d` の後の `,` まで (`(e2) status is 130,`) で、規則は数の理由すべてに
    一様。(MIN-4) Q33 の `g` は上限で `AssertionError` を上げて終わる。(MIN-5) 古い文言: §6.3 の hang の数 (5)、§4.6・§7・§10・§12 の 20 (c)
    の行数 (fixtures 約 742〜753、interrupt 約 650〜700。builder を fixtures に置く形は約 990〜1060 行で 1000 に届き得るが、builder を
    interrupt の pin file に残す決定は変わらない)、Q19 (1)〜(6)、§12 の 20 (b) に Q33、§8.1 の J = 2 は 282〜318 (R4 は 291〜327、
    k は 20〜22 のまま)。SM51 の find の一意 (`if proc.returncode is None:` は `stop_loaders` と `kill_loaders` の両方にあるので続く 1 行まで、§6.3)。
  - **棄却 (4.12 re-review fixes)**: SM47・SM51・SM24 を event で殺す形への置き換え (SM51 の ping/pong、`TimeoutExpired` の直後の即時の
    SIGKILL) は採らない。時間の節約 (H_m の 3 回分) は任意で、k が 20〜22 で 24 を下回る間は要らない (§8.3 の規則で timeout を上げずに済む)。
    R4 の測定で k が 24 に近づいたら、その時に置き直す。
- Draft 4.12 code-review-high fixes (2026-12-08、base `4232e87c`): `_launch` の `KeyboardInterrupt` は SIGTERM を scratch driver の PID に送り待たない (§4.4、§12 21 (d))、`'ab'` の保証の範囲 (§4.2)、Q19 の `b-child-failed` の経路 (loader の pid を待ってから red)、Q20 の `999999`、行数の見込みを実測 731 (§7) への pointer に、§4.3 の限界に同じ `attend()` の 2 つの signal (PM 1657)。
