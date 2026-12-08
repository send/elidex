# PR-b plan — tools-test: 上限 J の並列、捕獲と解放の順、止め方と tmp の所有 (draft 5.0、2026-12-08)

## §0 Status

**Lane**: CI/tools。**Program**: tools-test の member 並列、umbrella
[umbrella](2026-12-tools-test-parallel-members-umbrella.md) (以下「umbrella」)。**Slice**: PR-b、umbrella §5.1 の 2 行目。
**前の slice**: [PR-a plan](2026-12-tools-test-parallel-members-pr-a-member-interpreter.md) (member ごとの interpreter、直列)。
この PR は PR-a の後に入る。

**Nature**: repo infrastructure — `scripts/python-suites.sh` (driver の `run`、bash 部の最後の行、header)、新しい pin の member 2 本
`scripts/test_python_suites_sched.py` (NEW、scheduling)・`scripts/test_python_suites_interrupt.py` (NEW、interruption)、既存の pin `scripts/test_python_suites_member.py` (Q14・Q17 (c2)・Q21、§6.1)、
helper `scripts/python_suites_fixtures.py` (`_launch`)、driver の file `scripts/python_suites_driver.py` (tmp を作ること、guard と自分の copy、止める signal の block と保留の読み、止める手順)、既存の pin `scripts/test_python_suites_driver.py` (G15・G16 の置き場の移動、§6.1)、`ci.yml` の `tools` job の comment、A-iii memo (`docs/plans/2026-07-citation-hygiene-Aiii-suite-scheduler.md`) の改訂注記。`crates/**` と `_webref` の
diff は 0。gate の意味 (何が red か) の変更は §5 に列挙したものだけ。

**Status**: draft 5.0 (2026-12-08、plan delta 11)。**要求の変更であって修正ではない (user の決定、PM 1658 (2)・PM 1660)**: 止め方に求める
ものは「run が止まる時 — 正常な終わり・例外・SIGTERM / SIGINT / SIGHUP — に、深さに依らず子孫を 1 つも残さない (member が自分の session に
移した孫を含む)」の 1 つになった。端末の意味論 (signal による死を caller に伝える、2 つ目の signal で猶予を縮める、signal の区別、Ctrl-C が
呼び出した script を止める、job control) は要求に無い。draft 5.0 は §4.3・§4.3.1・§4.4・§6・§7・§8.1・§8.2・§10・§11・§12 を要求から
導き直した。**保つ**: `exec`、止める signal の block、SIGINT → 猶予 → loader の `default_int_handler` と `doCleanups` → SIGKILL → reap、
`WNOWAIT`、SIGCHLD の戻し、例外の経路、tmp は driver が作り reap の後に消す形。**外す**: `Stops` と `attend` の取り方、猶予の打ち切り、
終わり方の 4 段 (送り直し・`RLIMIT_CORE`・unblock・`128 + N`)、中断の報告、SIGQUIT の区別と crash report の機構、起動の窓の主張、job control の
slot と種の memo。pin は Q19・Q22・Q25・Q26・Q29 を縮めて保ち、Q27・Q30・Q33・(r1) を外し、Q34・Q35 を足す。変異は 28 → **18 個** (§6.3)。
interrupt の member の見込みは約 141 → 約 98 s (§8.1)。**覆った決定**: PM 1650 (1)・(2)・(3) の一部と条件 (b)、PM 1651 の一部、PM 1652、
PM 1653 の項ごと、PM 1654・PM 1655、PM 1656、PM 1657 — 部分ごとの一覧は §11 の表。PM 1644・PM 1645 は覆らない。**PM への問い 5 件** (§10)。
実装の基準は branch `ci-tools-test-parallel-sched` の `51d20a48` (PR #918。draft 4.12 までの実装が入っている)。draft 5.0 の差分は、
この plan の `/elidex-plan-review` (構造の変更なので Step 1 から) の後に coder が入れる。R1〜R4 はその head で測り直す (§8.2)。

**draft 4.12 までの Status (記録。止める経路の機構の記述は draft 5.0 で現行ではない — 現行は §4.3)**: draft 4.12 (2026-12-08)。draft 4.12 code-review-high fixes (`_launch` の中断は SIGTERM、`run()` の stderr の `None`、`'ab'` の文言、Q19 の b-child-failed、Q20 の 999999)。draft 4.11 の実装は branch `ci-tools-test-parallel-sched` の `6e02fed9` まで。draft 4.12 の差分は焦点を絞った再 review の後に coder が入れる。**draft 4.12 (`/code-review` max on `003aaef3...6e02fed9`)** は draft 4.11 の機構を変えずに、実装と plan の食い違い 1 つと pin の穴 2 つと小さな指摘 9 つを直す: (IMP-1) 猶予を打ち切るのは **取った止める signal の数が 2 以上** という絶対の条件で、猶予に入った経路 (scheduler の loop で取った後か、例外の経路で最初の signal がまだ保留の時か) に依らない (§4.3。実装の「猶予に入った時の数より増えたら」は、例外の経路では保留の最初の signal で猶予を即座に打ち切り、1 周で 2 つを取った時は打ち切らなかった)。(IMP-2・IMP-1 の pin) Q33 を足す: scratch の写しの `GRACE` を差し替えで上げ、(a) 普通の経路で猶予の間に 2 つ目の止める signal を送って run が打ち切りの event で終わること、(b) 例外の経路 (差し替えで自分に SIGTERM を送ってから例外を上げる) で、保留の最初の signal が猶予を打ち切らないこと。変異 SM47 (打ち切りを消す) と SM48 (猶予に入った時の数との比較に戻す)。(IMP-3) loader の `default_int_handler` と `KeyboardInterrupt` の後の `doCleanups()` を Q19 の `c` の `addCleanup` の印で見る (SM49・SM50)。小さな指摘: Q22 の残す子は SIGINT を無視し、`b` の普通の子は SIGINT の印を書く (SM51 = SIGKILL を生きている loader の group だけに、SM52 = SIGINT を group でなく PID に)、header の SIGINT の例外を狭めて限界 (vi)・(vii) を足す、`_launch` は自分への `KeyboardInterrupt` で scratch の group を即座に SIGKILL、block の file は追記 (`'ab'`)、SM42 の理由の文字列の末尾のコンマ、`PYSUITES_JOBS` の桁数の上限、guard の header が driver の `install()` を名指す、`finish` は `None` の stream を飛ばす。pin は 11 個 (Q33 を足す)、変異は 28 個 (§6)。interrupt の member の見込みは約 75.5 → 約 140 s (§8.1)。**4.12 re-review fixes** (焦点を絞った再 review、draft 番号は 4.12 のまま): `b` の普通の子は handler を入れてから ready を知らせ、`b` は ready を読んでから `record_ids` (IMP-A、Q19 (5))、Q33 の launcher は `ignore=()`、Q26 の子は ids の前に SIG_IGN、SM28 の理由は `(e2) status is 130,`、Q33 の `g` は上限で `AssertionError`、行数・時間・数の古い文言 (§4.6・§6.3・§7・§8.1・§10・§12)、SM51 の find の一意。event kill への置き換えは棄却 (§14)。**以下は draft 4.11 までの記録**: **draft 4.11 (PM 1654、user の答え = 案 Y)** は job control を PR-b から外し、後続の PR (slot `#11-tools-test-job-control-parity`、種の memo job control parity の種の memo (`2026-12-tools-test-job-control-parity.md`、draft 5.0 で削除)、§11) に移す: driver が block して `attend` で読むのは止める signal 4 つ (無視を継いだものを除く) だけで、SIGTSTP・SIGTTIN・SIGTTOU・SIGCONT には触れない。Ctrl-Z は driver だけを既定の動作で止め、loader は走り続ける — PR-a の後に無かった差で、header の THE STATED LIMIT と §4.3 の限界 (v) に名指す。**外したもの**: 停止 signal 3 つと SIGCONT の扱い、背景 + `TOSTOP` の述語と `_pend_tostop`、`attend` の 3・4 と `fds` と静止点 S1・S2 (`attend` を呼ぶ所は 2 つに戻る)、job control の応じ方、限界 (iv)、Q28・Q31・Q32、`scripts/test_python_suites_jobcontrol.py`、helper module `scripts/python_suites_scenes.py`、変異 SM29・SM30・SM31・SM33・SM34・SM40・SM41・SM43・SM44・SM45・SM46 (この 11 個の番号は PR-b では退役で、ほかの変異に再利用しない。follow-up の slot が同じ番号で足す)。**保ったもの**: 止める signal の block (無視を継いだものは block しない) と `attend`、終わり方 (`RLIMIT_CORE` 0、送り直し、`128 + N` の fallback)、起動の窓の構造での閉じ方、`WNOWAIT`、crash report 0、signal を送る前に red が決まった run の即時の SIGKILL (SM13・SM23・SM25・SM38)。interrupt の member は 1 本に戻し、Q29・SM38 はその経路 (i) に移した。scene の builder は interrupt の pin file に残る (scenes は作らない。fixtures の見込みは約 685〜710 行、§7)。**draft 4.10 の review の残りのうち止める経路の側**も直した: `a` が残す子の pid の file を signal の前の区間より先に待つ (§4.4)、header の「loader の中でも無視」の SIGINT の例外 (§4.3)、scenes の名残の文言。pin は 10 個 (Q15・Q16・Q19・Q20・Q22・Q25・Q26・Q27・Q29・Q30)、変異は 22 個、新しい pin の member は 2 本 (§6)。PM 1650 (2)・PM 1652・PM 1653 の job control の決定は覆さず、follow-up に移る (§14 の Draft 4.11。*Ideal over pragmatic* の、user が選んだ明示の例外)。**以下は draft 4.10 までの記録** (job control・`jobcontrol` の member・scenes に触れる所は draft 4.11 で follow-up に移った): **draft 4.10 (PM 1653、focused re-review of `cf402092`)** は draft 4.9 の機構を保ったまま 5 つを直す: (1) 止める signal を取ったか保留にある時、driver は述語で自分を止めない (止める signal が先。中断の報告は背景 + `TOSTOP` でも端末に出る)。(2) 述語はこれから書く fd だけを読む (4 つの `attend` で stdout、stderr は最後の reap の後で stderr に書くと決まった時だけ)。(3) SIGCONT を 8 つ目の block する signal にして `attend` で読み、再開のたびに「この背景の区間で送った」の状態を戻す (背景のまま再開された driver はもう 1 度止まる。draft 4.9 の (δ) は無くなる)。(4) 述語は `(OSError, termios.error)` を握り、`os.tcgetpgrp` を先に読む。Q31 は pty が無ければ skip ではなく red。(5) pin の時間: signal を送る前に red が決まった run は猶予を待たずに片付け、interrupt の member を cohesion の seam で 2 本 (止める経路 / job control) に割る。pin は Q32、変異は SM45・SM46 を足して 33 個、pin の member は 3 本 (§6)。**同 follow-up (driver の決定、§14)**: 中断の scene の builder は fixtures ではなく helper module `scripts/python_suites_scenes.py` に置く (fixtures を 1000 行に寄せない、§4.6・§7)。起動時に無視されていた止める signal・停止 signal は block しない — 設定の文 1a が disposition を先に読み、block する集合 `HELD` を 1 度計算する (Linux は block した SIG_IGN の signal を保留にするので、「block しても保留にならない」に依らない形にした。SIGCONT は除かない、§4.3)。PM 1650〜PM 1652 の決定のうち覆るのは draft 4.9 の (δ) (「1 度止まった後の `bg` は書いてよい」) だけ。以下は draft 4.9 の記録: **draft 4.9 (PM 1652 の form P と、focused review of `4145d349` の MIN 7 つ)** は draft 4.8 の機構 (block して `attend` で読む) を保ったまま、`stty tostop` の下の背景の driver を止める: `attend` が述語「背景にいて (`os.tcgetpgrp(fd) != os.getpgrp()`)、端末の `TOSTOP` が立っている」を読み、真なら driver が自分の group に SIGTTOU を送って保留にし、今ある job control の応じ方 (loader の group に SIGSTOP → unblock で止まる → block → SIGCONT) を通る。送るのは背景の区間につき 1 回 (状態を書くのは `attend` だけ)。`attend` を呼ぶ所は 4 つ: 2 つの loop の先頭と、loader の居ない静止点 2 つ (最初の出力の直前、最後の reap の直後)。draft 4.8 の「変わる振る舞い」(背景の出力が止まらずに出る) は、名指した 3 つの残りに狭まる (§4.3 の限界 (iv))。pin は Q28 の stage (iii) と Q31、変異は SM40〜SM44 を足して 31 個 (§6)。PM 1650・PM 1651 の決定は変えない。以下は draft 4.8 の記録: **draft 4.8 (PM 1651)** は signal の扱いを 1 つの機構に作り直した: driver は 7 つの signal (止める 4 つと job control の停止 3 つ) を起動の最初に block し、handler を 1 つも入れず、保留を main の流れの 1 か所 (`attend`) で読んで応じる。draft 4.7 までの「handler の中で応じる + 記録だけの区間の flag + 終わり方の disposition の戻し」と、`pthread_sigmask` を 2 つ目の機構として棄却した記述を覆す (§4.3、§14)。PM 1650 の振る舞いの決定 (最初の止める signal での死と `128 + N` の fallback、job control の転送、tmp は signal を押さえた後に driver が作る、継いだ SIG_IGN、`WNOWAIT`、crash report 0) は変えない。変わる振る舞いは 1 つ: `stty tostop` の下の背景の driver の出力は止まらずに出る (draft 4.9 が狭めた、§4.3 の限界 (iv))。pin は Q29・Q30、変異は SM38・SM39 を足して 26 個 (draft 4.9 で 31 個、§6)。以下は draft 4.7 までの記録:focused re-review 4 (IMP-A: 終わり方の 4 段 — core を切り、止める signal を SIG_DFL に戻してから決める — ほか MIN-a〜c) を §4.3・§6・§12 に入れた (§14)。draft 4.7 は draft 4.6 の焦点を絞った再 review の指摘 (IMP-1、MIN-1〜8) を入れた:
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
| none (this memo) §4.3 | 止め方と tmp の所有 | `exec` / `exec` の前の失敗 / block の前に loader を起動しない / tmp を作る (block の後) と guard・自分の copy の失敗 / SIGINT・SIGTERM・SIGHUP・SIGQUIT / 継いだ SIG_IGN / loop の先頭の保留の読み / 猶予後の SIGKILL / 終わった loader の group (§4.3.1) / tmp の削除 (正常・red・止められた・例外・copy の失敗) / 止められた run の `FAIL` の 1 行と exit 1 / SIGKILL・SIGSTOP・supervisor の止め方・group を離れた子孫 (stated) | bash 部の最後の行、driver の設定・`schedule`・`run`、loader の `load` | ✓ driver の終わり方 5 種、止める signal 4 種 | no |
| none (this memo) §4.4 | 入れ子 | scratch driver の J / fan-out の上限 / `_launch` の 2 つの終わり方 (例外と timeout / `KeyboardInterrupt`) / scratch の loader の後始末 (scene の run ごと) と来ない待ちの上限 | `python_suites_fixtures._launch` | ✓ scratch の driver を起動する pin member (PR-a の後で 3 本: driver・regime・member、この PR で sched・interrupt が加わり 5 本) | no |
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
- **J5 — 止まった run は子孫を残さない (draft 5.0、PM 1658 (2)・PM 1660).** どの終わり方 (GREEN・RED・例外・止める signal) でも、driver は
  起動した loader の process group をすべて止め (追跡している PID で。終わった loader の group を含む、§4.3.1)、全 loader を reap して
  から tmp を消す。止め方は SIGINT → 猶予 → SIGKILL で、SIGINT は member に自分の後始末を走らせる — loader の group を離れた子孫
  (member が自分の session に移した孫) に届く道はそれだけ。止められた run は新しい loader を起動せず、`FAIL` の 1 行と exit 1 で終わる。
  端末の意味論 (signal による死を伝える、2 つ目の signal、signal の区別、job control) は J5 に入れない。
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
| J3 × J5 | 止まる時に生きている loader は J 個以下で、driver はその全部の PID を持っている。止まることに気づいた後は新しい loader を起動しない。終わった loader は (zombie として残っていても) J に数えない — J は生きている loader の数 (§4.3.1) |
| J3 × J6 | J が大きいほど負荷が増える。既定の J と、その 2 倍 (= local の CPU 数) で緑であることを §8 の R2 と R3 で確かめる |
| J3 × J7 | J の規則 (上書き・既定・頭打ち・非継承) は header の step 4 に書き、Q15 と Q20 が結ぶ |
| J3 × J8 | 見積りの wall は J と開始順で決まる (§8.1 の表)。J ≥ 3 で local の下限に届く見積り |
| J1 × J5 | 止める単位は loader の process group (= member)。group の leader は driver が起動した PID で、名前の pattern で探さない。leader は終わりの手順まで reap しないので、その PGID は run の間ほかの group に再利用されない (§4.3.1) |
| J2 × J5 | guard は loader の中の性質で、中断の経路は driver の外側から process group に届く。guard は signal に関わらない。regime が渡す directory (guard・cache) は tmp の下にあり、loader が生きている間は消えない (§4.3) |
| J4 × J5 | 止められた run の報告も決定的: 止める前に解放された member の block と verdict が (root, member) の順に出ていて、その後は `FAIL run: stopped by a signal …` の 1 行と `RED` だけ。走っていた member と始まっていない member は名指ししない (draft 5.0。要求に無い、§4.3) |
| J5 × J6 | 猶予 (SIGINT から SIGKILL まで) は driver が決めた値 (driver-defined) で、縮める条件は無い。負荷で猶予内に後始末が終わらない member は SIGKILL で止まり、自分の session に移した孫は残り得る (§4.3 の限界 (v)) |
| J5 × J7 | 要求、入口 (`exec` の後は driver の PID の 1 つ)、止める signal 4 種 (継いだ SIG_IGN は除く)、止める group の範囲、tmp を消す順、member への契約 (`finally` か `addCleanup`)、限界を header の INTERRUPTION に書き、Q19・Q22・Q25・Q26・Q29・Q34・Q35 が結ぶ |
| J5 × J8 | CI の job timeout や cancel は外側の止め方で、止める signal が driver に届けば同じ手順が走り、log に `stopped by a signal` の行が残る。何がどこに届くかは測っていない (§4.3 の限界 (ii)、§8.2 の R5、§10 の 2) |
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
- **止められた時 (draft 5.0)**: 止める前に解放された block だけが出ている。走っていた member の file の途中までの出力は出さない
  (途中の block と `interrupted` の行は要求に無いので外した、§4.3。PR-a の後の直列では途中の出力は live で出ていた — §5 の行 5)。
- **要約・wall 行**: PR-a と同じ。

### §4.3 止め方と tmp の所有 (J5。draft 5.0 で要求から導き直した)

**要求 (user の決定、PM 1658 (2)・PM 1660。修正ではなく要求の変更)**: run が止まる時 — 正常な終わり (GREEN / RED)、driver の中の
例外、止める signal (SIGTERM・SIGINT・SIGHUP) — に、run が起動した process を深さに依らず 1 つも残さない。member が自分の session に
移した孫 (githooks admission、`scripts/python_pin.py`、pin の `_launch`) を含む。**要求に入らないもの (端末の意味論)**: signal による死を
caller に伝えること、2 つ目の signal で猶予を縮めること、signal を区別すること、Ctrl-C が呼び出した script を止めること、job control。
draft 4.4〜4.12 はこれらを機構に載せていた。draft 5.0 は要求が求めるものだけを残し、越えるものを外す (下の「外したもの」、§14)。

**崩れた前提 (draft 2 から変わらない)。** bash は foreground の子を待っている間に SIGTERM を受けると、子が生きている間に EXIT trap を
走らせる (umbrella §0.5 [C1])。PR-a の後の script (`trap 'rm -rf …' EXIT` と foreground の `python3 -I … run`) では、bash への SIGTERM で
tmp が loader の足元から消え、driver も loader も走り続ける。よって signal を受ける PID は loader を持つ process そのものにする。

**決定 (a) — bash は `exec` で driver に置き換わり、tmp は driver が作って消す (変えない):**

- bash 部の最後の行は `exec python3 -I "$root/scripts/python_suites_driver.py" run "$root"`。`exec` の後、caller が起動した PID は
  Python の driver そのもの (umbrella §0.5 [C2])。bash が持つのは pin の一時 file (`pin_err`) だけで、`exec` の直前に消す。EXIT trap は
  `exec` より前の失敗の片付けに残る。driver の file の有無は bash が確かめる (G16)。
- 棄却 (draft 2 のまま): (b) bash が signal を trap して driver に転送する — 2 つの process が signal の届く順で協調する形が残る
  (*Concurrency by ownership and phases*)。(c) 削除の合図を file で渡す — 3 つ目の機構。
- **tmp を driver が作る形を保つ理由 (brief の問い: 「子孫を残さない」に要るか)**: 要るのは 2 つ — (1) 受ける PID が loader の持ち主で
  あること (`exec`。SM13・Q22 (1))、(2) tmp が全 loader の reap の後に消えること (member の後始末は猶予の間に走る。その間に regime の
  directory — guard の `PYTHONPATH` の entry と cache — が消えると、後始末が起動する Python の子は guard なしで走る。SM16・Q22 (2))。
  `exec` の後に tmp を消せるのは driver だけなので、消す者 = driver は (1) から従う。**作る者**を bash に戻しても消える code は無く
  (bash 部に `mktemp -d`・`mkdir`・2 つの `cp` が戻り、G15・G16 の置き場がもう 1 度動く)、所有が 2 つの process にまたがる形に戻るだけ
  なので、今の形 (signal を block した後に driver が `mkdtemp` し、guard と自分の copy を 1 つの関数で置く。fail closed、G15・SM35・SM36)
  を保つ。**外すのは主張と pin**: 「block の前の signal が tmp を残さない」(起動の窓、PM 1650 (3)) は子孫の話ではないので、header の
  主張から外し、Q27 と SM32 を外す (bash が `exec` の前に directory を作る形は G16 (4) が今も red にする、§6.1)。要求が要るのは
  「block の前に loader を 1 つも起動しない」で、これは driver の文の順で成り立つ (最初の loader の起動は `schedule` の loop の中)。

**loader の置き場 — loader ごとの session を保つ (PM からの比較の依頼、user の問い)。** 比べた案: (S) 今の形 — 各 loader を自分の
session で起動する。(G) 全 loader を driver が持つ 1 つの process group に入れ、どの終わり方でもその group に SIGINT → 猶予 →
SIGKILL (shell の `trap … EXIT` + `kill 0` に近い形)。draft 4.x が (S) の理由に挙げた「端末の Ctrl-C が driver の group にだけ届く」は、
端末の振る舞いが要求から外れたので理由にならない。要求から見て比べる:

- **(a) caller の group に当てずに自分の group を作れるか**: driver 自身の group は使えない — `exec` された driver は caller の group の
  一員で (`mise run ci` の並列の task、親の shell)、`kill 0` はそれらに届く。driver が group leader なら `setsid` は `EPERM`、leader で
  なければ `setpgid(0, 0)` はできるが、driver が caller の group を出るので caller の `killpg` と端末の signal が driver に届かなくなる。
  よって loader の側に新しい group を作る。形は 2 つ: (G1) 最初の loader を leader にする (`process_group=0`、以後は
  `process_group=<その PID>`) — group の ID を run の終わりまで保つには leader を reap しないことが要り (`WNOWAIT` が 1 つ残る)、zombie
  だけになった group への `setpgid` が macOS で通るかは測っていない。(G2) ID を持つだけの子 (holder) を 1 つ挟み、全 loader をその group に
  入れる — process が 1 つ増え、driver が SIGKILL された時に holder が残らない仕掛け (親の死を読む pipe) も要る。scheduler ごと子に移して
  その子を自分の session に置く形 (G3) は、親と子の 2 つの process が協調する形で、親は loader を reap できない (決定 (a) の (b) と同じ棄却)。
- **(b) 自分の session に移った孫**: (S) でも (G) でも届く道は 1 つ — SIGINT → member の後始末。(G) もこれを保てる。ただし (G1)・(G2) の
  loader は **caller の端末の session の background の group** になる: 端末を読んだ member (またはその子) は SIGTTIN で止まり、止まった
  member は SIGINT の後始末を走らせない (SIGKILL は効くが、孫は残る)。(S) の loader は制御端末を持たない session の leader で、kernel は
  端末の停止 signal を orphaned の group に届けないので、この形が無い。
- **(c) loader ごとの group に載っていた要求が要らなくなるか**: 終わった member が自分の group に残した子を止めること (PM 1645) は要求
  そのもので、(G) でも残る。(G) で消えるのは実現の側 — loader ごとの `WNOWAIT` (`_exit_status`)、「止める手順の前に `Popen` の reap を
  呼ばない」規則、group ごとの loop、zombie の数の勘定 (§4.3.1)。代わりに holder (か reap しない leader) の 1 つに同じ規則が残る。
- **(d) 消える行と pin**: driver で約 −15〜−20 行 (`_exit_status`、group ごとの loop)、holder の起動と親の死の読みで約 +10〜+15 行。変異は
  SM24・SM51 (生きている loader の group だけに送る — group が 1 つなら壊す対象が無い) の 2 つが消え、interrupt の member は hang の H_m
  2 つ分 (約 41 s) 短くなる。Q17 (c2) の「pgid = PID」と pin の group の記録は形が変わる。

  lens — (S) か (G) か:
  - *Security by structure* → (S)。member が端末の停止で止められない (後始末が走れる) ことを、session の構造で成り立たせる。(G) は
    loader の stdin を閉じても `/dev/tty` を開く子を防げず、要求に効く穴 ((b)) が 1 つ増える。
  - *設計優先* (新しい型を足す前に今ある抽象で) → (S)。(G2) は ID を持つためだけの process を足す。(S) が使うのは kernel の規則 2 つ
    (session leader は自分の group の leader、reap されない leader の ID は再利用されない) だけ。
  - *One issue, one way* → (G) 寄り。止める相手が 1 つの ID になる。ただし (S) の「起動した loader の group すべて」も 1 つの規則で、
    loader ごとに違う扱いは無い。
  - *Concurrency by ownership and phases* → どちらも driver が持ち主。(G3) だけが所有を 2 つの process に分ける (棄却)。
  - *Ideal over pragmatic* → 実装済みであることは理由にしない。割れたのは *One issue, one way* の 1 行で、(G) が減らすのは実現の行と
    変異 2 つ、増やすのは process 1 つと要求に効く穴 1 つ。

  **決定: (S) を保つ。** 理由 (1 行): loader ごとの session は「caller の group に当たらない止める相手」と「端末に止められない member」を
  process を足さずに与え、(G) は holder と background の group の穴を足して `WNOWAIT` の規則を 1 つに減らすだけ。(G2) の holder が親の死を
  読める点は、限界 (ii) (driver への SIGKILL) を閉じる機構の候補になる — 要求を越える新しい機構なので設計せず、§10 の PM への問いに置く。

**止まることに気づく形 — block して、loop の先頭で保留を読む (handler は入れない)。** 要求は気づき方を決めないので、後始末を
取りこぼせない最も単純な形を選ぶ。案: (x) 止める signal を block し、scheduler の loop の毎回の先頭で保留の有無を読む。(y) handler が
1 度だけ例外を上げ、その場で残りの止める signal を無視にする。

- *Security by structure* → (x)。(y) の例外は任意の bytecode の境で上がる: `Popen` が返ってから `loaders` に足すまでの間なら、起動済みで
  追跡されていない loader が残り、止める手順の `killpg` と reap の間なら手順が途中で切れる (draft 4.7 までの再 review が窓ごとに IMP を
  見つけた類 — §14 の Draft 4.8)。(x) では signal が driver の制御の流れに割り込む所が無い: 止める手順は 1 度始まれば最後の reap まで
  走り切り、**2 つ目の signal がそれを飛ばすことが構造で無い**。
- *設計優先* → (x)。(y) は窓を 1 つずつ塞ぐ修正の列に戻る。
- *One issue, one way* → (x)。気づく所は loop の先頭の 1 文。
- *Ideal over pragmatic* → (x)。費用は loader の mask を戻す 1 文 (`_restore_mask`) で、(y) の「無視にする」文より少なくない代わりに窓が無い。

全行が (x)。draft 4.8 (PM 1651) の機構のうち **block は保ち、`attend` は保留の有無を読む 1 文に縮む** (取る・数える・順を決めるは外す):

- **設定 (`run ROOT` の形の時だけ、module の最初)**: `HELD = frozenset(s for s in STOP_SIGNALS if signal.getsignal(s) is not
  signal.SIG_IGN)` → `INHERITED_MASK = signal.pthread_sigmask(signal.SIG_BLOCK, HELD)`。`STOP_SIGNALS` は SIGINT・SIGTERM・SIGHUP・SIGQUIT。
  **driver は `HELD` を run の終わりまで block したままにする** (unblock する文は無い。保留のまま exit した signal は消える)。SIGINT の
  disposition を SIG_DFL にする文 (draft 4.8 の文 2) は外す: block している間 CPython の C の handler は走らず、`KeyboardInterrupt` は
  起きない (その文は終わり方の unblock のためだった)。
- **起動時に無視されていた止める signal は block しない (PM 1644 の規則。保つ)**: 無視を継いだ signal は `HELD` に入らず、無視のまま。
  理由: caller が無視を選んだ signal (`nohup` の SIGHUP、非対話の shell の background job の SIGINT・SIGQUIT) で run を止めないこと。
  条件を外すと、Linux は block された SIG_IGN の signal を保留にするので、driver がそれで止まる (macOS は保留にしない — probe (A3))。
  1 文の条件で両方の platform に同じ規則が当たる。Q25 (v) が見る (§6.2)。
- **気づく所**: scheduler の loop の毎回の先頭で `if signal.sigpending() & HELD:` — 真なら loop を抜ける。読むだけで、取らない
  (`sigwait` は無い)。数も番号も控えない。猶予の loop は読まない。気づくまでの遅れは loop の 1 周 (50 ms の poll + その周の仕事)。
  loop の前 (set の導出) に届いた signal は最初の周で気づく (loader はまだ無い)。最後の周の後に届いた signal は気づかれず、run は自分の
  終わり方で終わる — どの終わり方も同じ止める手順を通るので、残るものは変わらない。
- **loader の mask**: block した mask は fork と `exec` を越えて継がれる (probe (B1))。loader は `Popen(…, start_new_session=True,
  preexec_fn=_restore_mask)` で起動し、`_restore_mask` は `signal.pthread_sigmask(signal.SIG_SETMASK, INHERITED_MASK)` の 1 文 (probe (B2)。
  driver は thread を持たない)。戻さないと driver の SIGINT が member に届かず、後始末が走らない — **要求に要る** (Q29・SM38)。driver の
  同期の helper (`git`) は driver の mask のまま走る (helper は driver の 1 歩の一部)。
- **loader は起動時に SIGINT の handler を `signal.default_int_handler` にする** (`load` の最初)。無視を継いで起動された run でも member が
  `KeyboardInterrupt` を受けて自分の後始末を走らせるため。`KeyboardInterrupt` の後、loader はその時の test の `doCleanups()` を走らせる
  (unittest は `KeyboardInterrupt` を `doCleanups()` の前に投げ直す)。自分の session に移った孫に届く道はこれだけなので **要求に要る**
  (Q19 (6)・SM49・SM50)。
- **止める手順 (どの終わり方でも同じ 1 つ。`stop_loaders`)**: 起動した loader の group すべて (終わったものを含む、§4.3.1) に SIGINT →
  猶予 (生きている loader が全部終わるか `GRACE` = 5 s。driver-defined) → 全 group に SIGKILL → 全 loader を reap。**猶予を縮める条件は
  無い** (`Stops`・絶対の数・2 つ目の signal を外した。Q33・SM47・SM48、PM 1656・PM 1657)。正常な終わり方では生きている loader が居ない
  ので猶予は即座に終わる。呼ぶ所は `schedule` の 1 か所で、正常な終わり・気づいた止める signal・例外のどれもそこを通る形にする
  (`finally` など。形は実装が選ぶ。draft 4.12 の「`stop_loaders` が例外なら `kill_loaders`」の 2 段目は外す — 手順に割り込む流れが無い)。
  その後 `run` が tmp を消す (`mkdtemp` が返した path だけ)。
- **止められた run の終わり方**: loop を抜けた後、新しい loader を起動せず、止める手順を通り、`FAIL run: stopped by a signal before
  every member was reported` の 1 行を failure に足して、いつもの終わり方 (`RED -- N failure(s)`、tmp の削除、exit 1) で終わる。
  **exit は plain な 1** (signal による死でも `128 + N` でもない)。それまでに解放された member の verdict はそのまま出ている。
  - **1 行を残す理由**: exit 1 の run は原因を `FAIL` 行で名指す (今の報告の規則)。この 1 行が無いと、止められた run の log は途中で
    切れた緑の log と区別できない。signal の番号は書かない (区別は要求に無い)。
  - **外す報告**: 走っていた member の途中の block、`interrupted (still running)`・`interrupted (not started)`、`RED -- stopped by signal
    N`、止めた後の 1 回の `collect()` と解放 (§4.2、SM18)。止められた run の log に残るのは、止める前に解放された member だけ。
- **例外で終わる run**: 例外は止める手順と tmp の削除を通った後にそのまま上がり、interpreter が traceback を出して exit 1。draft 4.8 の
  「driver が traceback を自分で出して 4 段を通る」は外す (4 段が無い)。
- **終わり方の 4 段を外す (PM 1650 (1)、PM 1651 の終わり方の側)**: `RLIMIT_CORE` を 0 にする文、最初の止める signal の自分への送り直し、
  unblock、`128 + N` の fallback、最後の flush の best-effort (`finish`) はどれも「signal による死を caller に見せる」ためのもので、
  要求に無い。`run` は exit の値を返すだけ。

**SIGQUIT — 止める signal に残す (PM 1644 を保つ)。** 要求が名指すのは SIGTERM・SIGINT・SIGHUP だが、既定の動作のままの SIGQUIT は
driver を core 付きで終わらせ、loader (それぞれ自分の session) を孤児として残す — 要求に反する終わり方が 1 つ増える。`STOP_SIGNALS` に
置く費用は tuple の要素 1 つで、扱いはほかの 3 つと同じ (区別しない)。**crash report の機構は要らなくなる**: 送り直しが無いので driver は
SIGQUIT で死なず、pin は core を書く signal を 1 つも送らない (§6)。よって `RLIMIT_CORE` の文、経路 (iv) の差し替え (d1)・(d2)、launcher の
soft の引数、`.ips` の確かめ (r1)・(r2) を外す。SIGQUIT が集合にあることは、pin が `STOP_SIGNALS` の値を読んで見る (Q25、振る舞いは
signal に依らない 1 つの文なのでほかの 3 つの run が走らせる)。

**外したもの (draft 5.0。要求を越えるもの — PM 1660 の一覧)**: `Stops` (最初の signal の番号と数)、`attend` の `sigwait`・順・数え、
猶予の打ち切り、`finish` の 4 段、SIGINT を SIG_DFL にする文、中断の報告、`stop_loaders` → `kill_loaders` の 2 段目、SIGQUIT の区別
(crash report の機構)、起動の窓の主張、job control の限界の文と slot。pin と変異は §6。

**保ったもの (要求に要る)**: `exec`、block と `HELD` (無視を継いだものは除く)、loop の先頭の保留の読み、`_restore_mask`、loader の
`default_int_handler` と `doCleanups()`、SIGINT → 猶予 → SIGKILL → reap、`WNOWAIT` (`_exit_status`)・`_signal_group`・`kill_loaders`、
SIGCHLD を SIG_DFL に戻す文、例外の経路、tmp は reap の後に driver が消すこと。

**probe (記録。設計が今も依るものだけ)**: macOS、Python 3.15.2、送ったのは SIGUSR1・SIGUSR2 だけ (draft 4.8 の designer)。(A2) block した
signal は保留に現れ、`time.sleep` を中断しない。(B1) `Popen` の子は親の block した mask を継ぐ。(B2) `preexec_fn` の
`pthread_sigmask(SIG_SETMASK, …)` で子の mask が戻り、warning は出ない。(B4) 親の SIG_IGN は子に残る。(A3) macOS は block した SIG_IGN の
signal を保留にしない (Linux はする — driver が渡した事実。設計はどちらにも依らない)。unblock での死と届く順の probe ((C1)・(C2)・(E7)) は
設計の前提から外れた。draft 5.0 で新しい probe は走らせていない。

**限界 (stated。header の THE STATED LIMIT)**:

- (i) **driver への SIGKILL は気づけない**: loader (それぞれ自分の session) は孤児になり、member が終わるまで走る。tmp も残る。
  SIGSTOP と端末の停止 (Ctrl-Z) は driver だけを止め、loader は走り続ける (job control は要求に無い、PM 1658)。
- (ii) **supervisor の止め方は測っていない**: Claude Code の TaskStop と GitHub Actions の cancel が、どの signal をどの PID か group に
  送るかは分かっていない。止める signal が driver の PID (か、driver を含む group) に届けば上の手順が走り、SIGKILL だけが届けば (i)。
  記録する受け側は §8.2 の R5 (置き直した) — §10。
- (iii) **loader の group を離れた子孫に driver の signal は届かない**: 止めるのは member の後始末だけ。よって member への契約を header に
  1 文置く — 自分の session か group で process を起動する member は、それを起動した test の `finally` か `addCleanup` で止める
  (`tearDown`・class・module の後始末は `KeyboardInterrupt` では走らない)。契約を満たさない member の孫は残る。**今の member の適合**
  (designer が `51d20a48` で 3 か所を読んだ。網羅の確かめではない): `scripts/python_pin.py` は `except BaseException` で reap する
  (適合)。pin の `_launch` は下の §4.4 の形にする。`.claude/tools/githooks/test_githooks_admission.py` の `start_new_session=True` の
  3 か所 (:313・:348・:786 の `Popen`) は、`Popen` から `killpg` / `drained` までの間に `finally` も `addCleanup` も見当たらず、その間の
  `KeyboardInterrupt` で hook の子が自分の上限まで残り得る — この PR は admission を編集しないので、**§10 の PM への問い**に置く。
- (iv) **member に SIGINT が届かない 2 つの場合**: 無視を継いだ loader が `load` の `signal.signal` の文の前に受けた SIGINT (kernel が
  捨てる) と、caller が SIGINT を block して起動した run (loader は継いだ mask のままで、SIGINT は保留に残る)。どちらの member も後始末を
  走らせず、猶予の後の SIGKILL で止まる (孫は残る)。2 つ目を閉じる形 (loader が SIGINT を unblock する 1 文) は §10 の問い。
- (v) **猶予に間に合わない後始末**: 5 s の中で終わらない後始末は SIGKILL で切れる。
- (vi) **入れ子の driver**: pin が起動した scratch driver は、止める合図を受けて自分の loader を同じ手順で止める (§4.4)。それが自分の
  猶予を使い切る時は、外側の run より最大でその分だけ長く残り得る (外側と内側の `GRACE` は同じ値)。

header の新しい小節の案文:

```text
# ----------------------------------------------------------------------------
# INTERRUPTION
#
# The requirement: however a run ends -- green, red, an exception in the
# driver, or a stop signal (SIGINT, SIGTERM, SIGHUP, SIGQUIT) -- it leaves no
# process it started behind. The last step of this script is `exec`: from then
# on the process the caller launched IS the Python driver, so a signal to that
# PID reaches the process that owns the loaders. The driver's first act is to
# block the stop signals (one that was ignored when it started is left alone:
# ignored, never noticed); it installs no handler, never unblocks them, and
# looks for a pending one once per pass of its loop. It starts no loader
# before the block. Each loader starts in its own session, with the signal
# mask the driver was started with, and the driver sees a loader's exit
# without reaping it until the end, so a group ID it signals is never reused.
# At EVERY ending the driver sends SIGINT to the process group of every loader
# it started (finished ones too: a finished member's group may still hold
# children), waits a grace period for the live loaders to exit, sends SIGKILL
# to all those groups, reaps every loader, and only then removes the temporary
# directory it made. A loader puts SIGINT's default handler back as it starts
# its member, so the member gets KeyboardInterrupt and its own cleanup runs
# (the current test's doCleanups too): that is the only thing that stops a
# descendant that left the loader's group, so a member that starts a process
# in a session or group of its own stops it in a `finally` or an `addCleanup`
# of the test that started it. A run a stop signal ended starts no further
# loader, has reported the members released so far, fails with one line
# saying it was stopped, and exits 1 -- a plain exit status: which signal it
# was, a second signal, and stopping the caller's script are no part of the
# claim, and a stop signal is noticed at the loop's next pass, not when it
# arrives.
# THE STATED LIMIT: SIGKILL to the driver cannot be noticed: its loaders,
# each in its own session, run on until their members end, and the directory
# stays; SIGSTOP or a terminal stop (Ctrl-Z) stops the driver alone. What a
# supervisor's stop sends, and to which process or group -- Claude Code's
# TaskStop, a GitHub Actions cancel -- is not measured here. A descendant
# outside its loader's group is left running when its member does not stop it
# as above, when the member gets no SIGINT (it came before the loader had put
# the handler back under an inherited ignored SIGINT, or the caller started
# the run with SIGINT blocked), or when the cleanup does not finish within the
# grace period; cleanup placed in tearDown or in class or module fixtures is
# not run. A nested driver that a pin started is told to stop and waited for;
# one that needs its whole grace period can outlive the outer run by that
# much.
```

### §4.3.1 終わった loader の group と PGID の再利用 (PM 1645。保つ)

終わった member が自分の group に残した子 (待たずに抜けた子) を止めることは要求そのもの (深さに依らず残さない)。reap 済みの leader の
PID を PGID として signal すると、その ID が再利用されていれば無関係の group に届く。**決定 (A) (draft 4.4 から変えない)**: leader を
止める手順の最後まで reap しない。zombie の leader は group の一員なので、その PGID は reap まで再利用されない (*Security by structure*:
窓を limit に書かず、所有 — reap するまで ID は driver のもの — で閉じる)。棄却 (B): 終わりを見たらすぐ reap し、`killpg(pgid, 0)` で
残りのある group を記録する — 記録から SIGKILL までの間に ID が空く。

- driver は loader の終わりを reap せずに見る (`os.waitid(P_PID, pid, WEXITED | WNOHANG | WNOWAIT)`、`_exit_status`)。観測は 50 ms の
  poll (loop の 1 周が保留の読みと終わりの観測の両方の間隔)。終わりを見た時点で枠を空け (J は生きている loader の数)、結果を読む。
  **止める手順の前に reap する呼び出しをしない**: `Popen.poll` / `Popen.wait` / `Popen.send_signal` は reap し得るので使わず、signal は
  `os.killpg` で送る (reap は `kill_loaders` の最後の 1 か所)。
- `run` の冒頭で SIGCHLD を SIG_DFL に戻す (SIG_IGN を継ぐと子が自動で reap され、zombie が ID を押さえる前提が崩れる)。
- **`ESRCH` と `EPERM` を無視する (`_signal_group`)**: macOS は zombie (leader) しか居ない group への `killpg` に `EPERM` を返す (reviewer の
  probe、Python 3.15.2)。`WNOWAIT` の下ではその ID は driver 自身の未 reap の子の PID なので、「無関係の group に送ろうとした」の読みは
  起きない。猶予の終わりの判定は `killpg(pgid, 0)` ではなく各 leader の `_exit_status`。
- **zombie の数**: 外側の driver で高々 23 (set の大きさ)、各 scratch driver で高々 S = 7、同時に在り得る scratch driver は §4.4 の 5 + 1 で、
  zombie ≤ 23 + 5 × 7 + 7 = 65、process の総数は 72 以下 (この machine の `kern.maxprocperuid` は 5333)。
- **Q16 への影響 (変えない)**: `b` の zombie は run の終わりまで残るので、Q16 は member `c` の開始の印を待つ形 (§6.2)。

### §4.4 入れ子の driver と fan-out

pin の member (`scripts/test_python_suites_{driver,regime,member}.py` と新しい `sched`・`interrupt`) は scratch repository で driver を
起動する。入れ子の driver も同じ規則で J を決める (上書きは継がない、§4.1)。入れ子の幅は `min(既定 J, scratch の set)`。

- **上限**: 外側の J 個の loader のうち、driver を起動する pin member は同時に高々 5 本で、各々が 1 度に起動する scratch driver は 1 つ。
  driver と loader の数は 1 + J + 5 × (1 + min(J, S)) + (1 + min(J, S)) (最後は G7 の入れ子の 1 段) で抑えられる。S は scratch の set の
  最大で **7** (G7。umbrella §9 FQ3)。Q15 の 3 member、Q19 の 4 member はどれも 7 を越えない。
- **`_launch` の終わり方は 2 つ (draft 5.0 で 3 つから)**:
  - **例外と timeout**: scratch driver の group に SIGINT → 待ち (driver の猶予 + 余裕、`GRACE + 2.5`) → SIGKILL。scratch の loader は別の
    session にいるので、SIGINT で scratch driver に自分の止める手順を走らせる (SIGKILL だけでは loader が残る)。G9 の accounting は変えない。
  - **pin 自身が止められた時 (`KeyboardInterrupt`) — SIGTERM を送って、終わるまで待つ (draft 4.12 の「待たない」を覆す。要求から)**:
    外側の driver の SIGINT は pin の中で `KeyboardInterrupt` として `_launch` を抜ける。`_launch` は scratch driver の PID に SIGTERM を
    送り (`proc.send_signal`。reap 済みなら送らない)、**その終わりを待ってから** 投げ直す。SIGKILL は送らない (scratch driver を殺すと、
    その loader を止める者が居なくなる)。待つ理由: 待たずに抜けると pin の loader が先に終わり、外側の run は scratch driver とその loader が
    まだ止まる途中のまま終わる — 要求 (run が終わった時に残さない) に反する。待てば、scratch run が猶予を使わずに止まる普通の場合、
    外側の猶予の中で全部が居なくなる。待ちに pin の側の上限は置かない: scratch driver は止める手順を必ず終える (猶予は 5 s で切れる) ので
    待ちは尽き、外側の driver の下では猶予の後の SIGKILL が pin を止める。残る範囲は §4.3 の限界 (vi)。Q35 が見る (§6.2)。
  - **外したもの**: signal を送る前に red が決まった run の即時の SIGKILL (`before_signals`、PM 1653 (5) の case 4)。対象だった変異の run の
    うち SM23・SM25 は無くなり、残る SM13・SM38 と pin 本体の早い失敗は「例外と timeout」の経路を通る (SM38 の run だけが猶予 5 s を払う、
    §8.1)。`_launch` の分岐と scene の区間の印が 1 つ減る。
- **scene の起動の形**: scene は scratch run を `_launch` の既定の形 (新しい session) で起動する。scratch の launcher は 4 つの止める
  signal を SIG_DFL に戻し (pin の側で無視されていても scene の結果を決めないため)、scene が名指したものだけを SIG_IGN にして (経路 (iii) の
  SIGINT、Q25 (v) の SIGHUP)、mask を空にする。**launcher から外すもの**: `RLIMIT_CORE` の soft の引数と、経路 (i) の `{SIGUSR1}`
  ちょうどの mask (Q29 は「止める signal が loader の mask に無い」だけを見る)。
- **scratch の loader の後始末 (pin 自身が子を残さないため。保つ)**: scratch run を起動する sched・interrupt の pin は、scratch の member が
  書く pid の file (`os.getpid()` と `os.getpgrp()` の組) を記録し、scene の run ごとに (`finally` で) 記録した各 group に
  `os.killpg(pgid, SIGKILL)` を送る (`ProcessLookupError` と `PermissionError` は無視。`RecordedGroups`)。変異の run (SM9 は loader を止めない、
  SM17 は `b` が残る) と assert が途中で落ちた run の残りを、その run の分に抑える。Q19 の `c` が自分の session に移す孫の group も記録する。
  止める対象は pin が記録した ID だけで、名前の pattern で探さない。各 `_launch` が返った直後に `os.killpg(pgid, 0)` で居ない group を
  記録から外す (ID の再利用の窓を scene の run の残りの assert の間に抑える。stated)。
  - **interrupt の scene の `TMPDIR`**: scratch の driver の `TMPDIR` を test の `tmpdir` の下に向ける (殺された driver が残す tmp も pin の
    後始末で消える)。
- **来ない印の待ちの上限**: 「来ない印」を待つ scratch の member (`b`・`c`、SIGINT を無視する子、残した子、`c` の孫) は、その scene の cap の
  2 倍を自分の上限にする (正しい driver では signal で終わるので尽きない。後始末が走らなかった時の backstop を兼ねる)。SM17 の run
  (cap = H_m) では `_launch` の H_m が子の上限 (2 × H_m) より先に尽きるので、kill は変わらない。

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

基準は実装の head `51d20a48` (draft 4.12 までの実装が入っている)。draft 5.0 の差分は、そこから外すものが主。

- **header** (`scripts/python-suites.sh`): INTERRUPTION の小節を §4.3 の案文に置き換える (51 行 → 42 行)。step 4 (§4.1 の案文、§4.5 の (a) の
  member の契約の 1 文を含む)、pins の段落 (`sched`・`interrupt`)、冒頭の段落、最後の行の `exec` は `51d20a48` のまま。bash 部は変えない。
- **driver の file** (`scripts/python_suites_driver.py`): §4.3 のとおり — `STOP_SIGNALS` の上の comment を「The driver blocks them first,
  installs no handler and never unblocks them; the scheduler's loop looks for a pending one (header INTERRUPTION). One that was ignored at
  start is left alone.」の形に (文言は実装が書く)。設定から SIGINT を SIG_DFL にする文を外す。`Stops`・`attend`・`finish` を消し、loop の
  先頭を保留の読みの 1 文に、`stop_loaders` から打ち切りを外し、止める手順の呼び出しを 1 か所に、`release` と `done` から `interrupted` を
  外し、止められた run の `FAIL` の 1 行を足す。`run` は例外をそのまま上げる (tmp の削除は `finally`)。`run`・`stop_loaders` の docstring を
  合わせる。`import resource` を外す。
- **A-iii memo**: §4.2 の step 4 の改訂注記の「owns the temporary directory and the interruption」を、要求の形 (どの終わり方でも loader の
  group を止めて reap してから directory を消す) に合わせる (この commit で直した)。pin file の数 (2 本) は変わらない。
- **`scripts/python_suites_fixtures.py`**: `_launch` の docstring と終わり方 (§4.4: `before_signals` を外し、`KeyboardInterrupt` は SIGTERM →
  待つ)、launcher (`NO_CORE_IGNORING`) から `RLIMIT_CORE` と mask の引数を外し、名前を実体 (止める signal の disposition を決めて起動する) に
  合わせる。`SM_MUTANTS` から 10 行を外す (§6.3)。SM9・SM16・SM17・SM24・SM51・SM52 の find を新しい `schedule`・`stop_loaders` に合わせ直す
  (`mutated_driver` は find が 1 回だけ現れることを assert する)。pin file が共に使うもの (cap を引数に取る scene の hang の変換、
  `RecordedGroups`、一時名 + `os.replace` の書き方、`assertMutantKilled` の理由の引数) は今のまま 1 つ。
- **`scripts/test_python_suites_interrupt.py`**: §6.2 のとおり — 経路 (iv)・差し替え (d1)・(d2)・Q27・Q30・Q33 (builder `q33_scene`、member
  `g`、(g1)・(g2))・(r1) (`ips_verdict`・`reports`・`setUpModule`・`tearDownModule`) と 10 個の kill を外し、経路 (iii) を「SIGINT を無視して
  起動、SIGHUP」に、Q19 (1)・(2) を新しい終わり方に、`c` に自分の session の孫を足し、Q25 (b)・(v)、Q34、Q35 を足す。builder
  (`q19_scene`・`q22_scene`) と scratch の member の text はこの file の中に残る (使い手は 1 本。fixtures に置く理由は無い、§7)。
- **`scripts/test_python_suites_member.py`**: (c2) の comment は §6.1 の Q17 の行を指したまま。閉じた列の所の comment から job control の
  follow-up の slot への言及を外す (slot は閉じた、§11)。
- **guard の file の header・`held_proxy_socket` の docstring・ci.yml の `tools` comment・mise.toml**: `51d20a48` のまま (draft 4.12 までに
  入っている。ci.yml の timeout の行は R4 を測り直した値で書く、§8.3)。

---

## §5 Behaviour deltas

基準は PR-a の後の状態。

| # | Input | PR-a の後 | After |
|---|---|---|---|
| 1 | local の単独の wall (M1 (a) と同じ条件) | member の時間の合計 (M1 (a) で 787 s、PR-a の local run で 781 s) | 約 351 s の見込み (§8.1、J = 5) |
| 2 | 正常な run の出力の出方 | member の出力が live で流れる | member が終わり、前の member が全部報告されてから block で出る。jobs 行が増える |
| 3 | loader の stderr | driver の stderr に直接 | member の block の中 (stdout と同じ descriptor) |
| 4 | `PYSUITES_JOBS=0` / `-1` / `x` / 空 / 前後に空白 | 無視 (変数が無い) | **red**、member を走らせる前に名指し |
| 5 | Ctrl-C (driver の group への SIGINT) | 走っている loader が止まり、残りは無報告 | driver が次の周で気づき、全 loader の group を止めて reap し、`FAIL run: stopped by a signal …` の 1 行と `RED` を出し、tmp を消して **exit 1** (plain な exit。shell の `$?` は 1 で、呼び出した script は自分の規則で続くか止まる — signal による死は伝えない、PM 1658)。止める前に解放された member の報告は出ている。走っていた member の途中の出力は出ない |
| 6 | caller が起動した PID への SIGTERM / SIGHUP | bash が EXIT trap で tmp を消して終わり、driver と loader は走り続ける ([C1]) | 行 5 と同じ手順と exit 1 |
| 7 | process の木 | bash → driver → loader (同じ group) | driver (caller が起動した PID) → loader (それぞれ自分の session) |
| 8 | pin の `_launch` の終わり方 | 例外で scratch driver の group に SIGKILL | 例外と timeout は SIGINT → 待ち → SIGKILL。pin 自身が止められた時 (`KeyboardInterrupt`) は scratch driver に SIGTERM を送って終わるまで待つ (§4.4) |
| 6a | 端末の Ctrl-\ (SIGQUIT) | foreground の group (bash・driver・loader) が既定の動作 (core) で終わる | 行 5 と同じ手順と exit 1 (driver は SIGQUIT で死なない。core も crash report も作らない。PM 1644) |
| 6b | 終わった member が自分の group に残した子 | run の後も走り続ける | 中断でも正常な終わりでも、tmp を消す前に driver が止める (§4.3.1、PM 1645) |
| 6c | 端末の Ctrl-Z (SIGTSTP)、背景の job の SIGTTIN・SIGTTOU と `fg` / `bg` | group (bash・driver・loader) が一緒に止まり、一緒に再開する | driver だけが既定の動作で止まり、loader は走り続ける。`fg` / `bg` で driver は続きを走る。PR-a に無かった差だが、job control は要求に無い (PM 1658) ので直さず、header の THE STATED LIMIT に事実として書く (§4.3 の限界 (i)) |
| 6d | `exec` の後・driver が signal を block する前に届く止める signal | (bash が `exec` しないので該当なし) | driver が既定の動作 (SIGINT は `KeyboardInterrupt`) で終わる。loader はまだ 1 つも無い。tmp も作っていない (形は保つが、主張と pin は外した、§4.3) |
| 6e | guard の file か driver の file が無い | bash が `FAIL guard` / `FAIL driver` を stderr に出して exit 1 | 同じ文言と exit 1。driver の file は bash が `exec` の前に確かめ (G16)、guard は driver が signal の block と `mkdtemp` の後に copy して、失敗では作った tmp を消す (G15、§6.1) |
| 9 | 同じ時刻に走ることで壊れる member (共有の path、待ちの上限) | 緑 (直列) | **red か揺れる** (§4.5 の census と §8.2 の測定で live tree に 0 件を示す) |

**Newly-red**: 4 と 9。9 は live tree で 0 件が landing の条件 (§12)。それ以外の gate の意味 (set・complement・skip-is-red・
offline) は変えない。

---

## §6 Pins

新しい pin は cohesion の seam で 2 つの member に置く (draft 4.2 の決定。PR-a plan §6 と同じ理由で既存の file に足さない):

- **`scripts/test_python_suites_sched.py` (NEW、scheduling)**: 上限 J、開始と終了の重なり、捕獲と順の解放、jobs 行、`PYSUITES_JOBS`
  の検査と非継承 — Q15・Q16・Q20 と、それを殺す変異 SM2・SM3・SM4・SM5・SM10・SM11。正しい driver の run は signal を受けずに終わる。
- **`scripts/test_python_suites_interrupt.py` (NEW、止め方)**: どの終わり方でも子孫を残さないこと — Q19・Q22・Q25・Q26・Q29・Q34・Q35 と、
  それを殺す変異 SM9・SM13・SM16・SM17・SM24・SM38・SM49・SM50・SM51・SM52。scene の builder (`q19_scene`・`q22_scene`) はこの file の中 (§4.6)。
- **`scripts/test_python_suites_driver.py` (既存)**: G15・G16 の置き場の移動 (§6.1) と、それを殺す変異 SM35・SM36。

seam の根拠: sched と interrupt は scene を共有しない (sched の正しい driver の run は signal を受けずに終わり、interrupt の run はどれも
止め方を見る)。PR-b の 18 個の変異は、それぞれ pin file のちょうど 1 つに載る (§6.3)。2 つの file は共に pin file で (P6 の `PIN_FILES`、
header の pins の段落)、共に使う helper は fixtures に 1 つ置く (§4.6)。A-iii memo §6 の規則 (live tree で driver を走らせない、scratch
repository、全 `GIT_*` を落とす、launch は `_launch` を通る (G9)) はそのまま。

**draft 5.0 の数え直し (要求の変更、§4.3)**: `51d20a48` の interrupt の pin file は `def test` が 21 個 — うち 6 個は scratch の member の
text の中 (`test_a`・`test_b`・`test_c`・`test_records`・`test_fails`・`test_g`)、15 個が `TestInterruptionPins` の pin の test (経路
(i)〜(iv) の 4、Q22/Q26 の緑と red の run、Q27、Q30、Q33 (a)・(b)、(r1) の parser の対照、変異の kill 5 群)。draft 5.0 の後は pin の test が
**11 個** (経路 (i)〜(iii) の 3、Q22/Q26 の緑と red の run、Q25 (b) の `STOP_SIGNALS` の値、Q25 (v)、Q34、Q35、変異の kill 3 群 — 経路 (i) の
event の群、経路 (iii) の SM49、hang の群)、scratch の member の text の `def test` は 5 個 (`test_g` が無くなる)。分け方は実装が選ぶ (数は見込み)。

| 扱い | pin | 理由 |
|---|---|---|
| 保つ (形を縮める) | **Q19**・**Q22**・**Q25**・**Q26**・**Q29** | 要求の event (子孫が居ない、tmp は reap の後、signal ごとに同じ手順、終わった loader の group、loader に SIGINT が届く)。経路 (iv)、status の −N、中断の報告、`{SIGUSR1}` の mask は外す |
| 外す | **Q27** (起動の窓)、**Q30** (終わり方に入った後の signal)、**Q33** (猶予の打ち切り)、**(r1)** (crash report の parser) | 守る振る舞いが要求の外 (§4.3 の「外したもの」)。番号は退役で再利用しない |
| 新しい | **Q34** (例外の経路)、**Q35** (`_launch` が止められた時) | 要求が名指す終わり方 (例外) と孫 (pin の `_launch`) で、pin が無かった |

**時間の規則 (draft 4 から変えない)**: 正しい driver の経路で assert するのは event と順だけで、経過時間は assert しない。先例:
`#11-sw-respond-with-gc-test-wallclock-timeout` は待ちの wall-clock を verdict に入れ、負荷で 3 回以上再発した (#606 で閉じた)。正しい
driver の経路に残す時間の上限は hang cap の **H = 120 s** の 1 つだけで、pin の側と scratch の member の側のすべての「印を待つ」と、
scratch run の `_launch(timeout=)` に使う。正しい driver ではどの待ちも driver が起こす event (相手の member の起動、pin が送る signal、
group への SIGKILL、driver の終了) で終わり、最も遅い段は interpreter の起動と 5 s の猶予で、H より 1 桁以上短い。観測の窓 (尽きても
緑で、尽きると変異の検出だけが弱まるもの) は hang cap ではなく、§6.2 の行に「窓」と書く。

**cap は scene の引数**: hang で落ちる変異 (SM2・SM17・SM24・SM51、§6.3) を H で殺すと 1 つにつき 120 s 以上かかるので、scene は cap を
引数に取り、**正しい driver の run (pin 本体) は H = 120 s、期待する失敗が hang である変異の run は H_m = 20 s** で呼ぶ。ほかの変異の
run は H のまま。20 s の根拠: 該当する待ちを正しい driver が終わらせるまでの最も遅い段は interpreter の起動 + pid の file の待ち + 5 s の
猶予 (Linux で約 7 s) で、H_m はその約 3 倍。cap の置き場は 1 つの scene の引数で、待ちの種類ごとに値を足さない (来ない印の上限は
cap の 2 倍、§4.4)。

- **hang と他の失敗の区別**: cap が尽きた待ちは、どの待ちかを名指す `AssertionError` (`hung: <待ちの名前> after <cap> s`) にする。
  `_launch` の timeout (`subprocess.TimeoutExpired`) は scene が変換する。hang で殺す 4 つの変異は、kill の判定で message にその待ちの
  名前があることも見る。その判定は `assertMutantKilled` の **理由の引数** 1 つ (`AssertionError` の message に含まれるべき文字列。
  省けば「任意の `AssertionError`」) で、landed の keyword 引数 `hung=` を置き換える (並べて残さない)。理由の文字列は scene が assert の
  message として組み立てる印で、run の出力に偶然には現れないものにする: `hung: scratch run after`、`hung: leftover child after`、
  `(m1) loader mask holds`、`(c1) c's cleanup mark is missing`、`(s1) b's child has no SIGINT mark`。`assertMutantKilled` は msg に
  `scene.__name__` を使うので、cap を束ねた scene は名前を持つ形 (内側の `def` など) で渡す。
- **既知の例外 1 つ**: Q19 (3) (`b` が `KeyboardInterrupt` の印を書く)、Q22 (2)、Q19 (5) (`b` の普通の子の SIGINT の印)、Q19 (6) (`c` の
  後始末の印) は、driver の SIGINT から SIGKILL までの猶予 (5 s) の中で handler と後始末が走ることに依る。猶予は driver が約束した値で
  この pin の対象そのもの。間に合わない時は該当の番号を名指して red になる (黙って緑にならない)。経過時間に依る箇所はこれ以外に無い。
- **pid と印の file の書き方**: scratch の member が書く pid の file と印の file は、同じ directory の一時名に書いてから `os.replace` で
  置く (読む側は現れた時点で中身が揃っている)。

**core を書く signal を送らない (draft 5.0 で規則 1 つに)**: pin は sandbox の外の user の state に書かない。macOS は process が core を
書く signal で死ぬたびに `~/Library/Logs/DiagnosticReports/` に report を書く。draft 4.6〜4.12 は SIGQUIT を pin が送るために、送る前の
印 (d1)・終わりの差し替え (d2)・`RLIMIT_CORE`・report の数え (r1)・(r2) を持っていた。draft 5.0 では **pin は SIGQUIT を含む core を書く
signal を、どの process にも 1 つも送らない** — driver は SIGQUIT で自分を終わらせなくなり (§4.3)、SIGQUIT の扱いはほかの 3 つと同じ
1 文なので、振る舞いは SIGINT・SIGTERM・SIGHUP の run が走らせ、SIGQUIT が集合にあることは値で見る (Q25)。確かめは tree の形:
`git grep -n -E 'SIGQUIT|SIGILL|SIGTRAP|SIGABRT|SIGFPE|SIGBUS|SIGSEGV|SIGSYS|os\.abort' -- scripts/test_python_suites_*.py
scripts/python_suites_fixtures.py` の hit が、Q25 の値の比較と launcher の「4 つを SIG_DFL に戻す」の SIGQUIT だけで、`os.kill` /
`os.killpg` / `send_signal` の引数に無い (§12 の 13。対照: 同じ式は driver の `STOP_SIGNALS` の行で hit する)。DiagnosticReports は読まない。

### §6.1 既存の pin で変わるもの

| Row | 今の性質 (PR-a の後) | 変更 |
|---|---|---|
| **G7** | 入れ子の run の verdict 行が直接の run と一致 | 性質は変更なし (同じ machine の 2 run なので J は同じ。捕獲の後も verdict 行の列は決定的)。jobs 行は prefix の外 |
| **Q14** (PR-a) | 1 member 1 interpreter (`Q14_A` が印と pid の file を書き、`Q14_B` がそれを読んで別の process であることを見る。leak の対照は 1 member に同じ 2 つ) | どの形も `PYSUITES_JOBS` を明示する: landed の `q14_scene` は `PYSUITES_JOBS` を渡さないので、この PR の後は 4 CPU 以上の machine で既定の J = 2 になり、`Q14_CHECK` が `a` の pid の file を待たずに開く形は `b` が先に読むと偽の red になる。よって (1) 今の形 (上書きなし) を `PYSUITES_JOBS=1` の形に置き換え、(2) `PYSUITES_JOBS=2` の形を足し、そこでは `b` が `a` の pid の file ができるのを H まで待つ (`a` と `b` は同時に起動されるので、正しい driver では `a` の書き込みで待ちが終わる)、(3) leak の対照 (1 member) も `PYSUITES_JOBS=1` を明示する。`Q14_A` の印と pid の file は §6 の書き方 (一時名に書いて `os.replace`) にする — 開いてから書く今の形では、(2) で `b` が現れた直後の空の file を読み、`assertNotEqual` が空振りし得る (MIN-4)。SM1 を殺すことは変えない |
| **Q21** (PR-a) | 報告の行の順 (`ORDERED`: root の見出し → test 行 → verdict 行 → time 行、最後に GREEN と wall。set 行と `python3 -VV` の行は比べる前に落とす) | jobs 行の位置 (set 行の後) を足す。そのために set 行を落とさずに `ORDERED` に入れ、その次に jobs 行を置く。残りは同じ |
| **P6** | pin file の集合が閉じている | `PIN_FILES` に `scripts/test_python_suites_sched.py`・`scripts/test_python_suites_interrupt.py` を足す (draft 4.2)。helper module は足さない。P6 の「helper として見つかる」の対照の集合 (fixtures と readers) は変えない |
| **G9** | 全 launch が `_launch` を通る | 変更なし。Q19 の launch も `_launch` を通す (signal を送る間の callback を `_launch` が受ける形などは実装が選ぶ) |
| **G15** (#916) | guard の file が無い run は、member を 1 つも load せずに拒否される。今: bash が `cp` の前に検査し、`FAIL guard: cannot install the offline guard from <path> -- refusing to run unguarded` を stderr に出して exit 1。pin (`test_G15_guard_file_missing_refuses_to_run`) が見るのは `_launch` の出力 (stderr を stdout に合わせたもの) で、exit が 0 でないこと、`FAIL` 行に `guard: cannot install the offline guard` があること、`member(s) in` の行が無いこと | **置き場が driver に移る** (§4.3): driver が signal の block と `mkdtemp` の後に copy し、失敗では同じ文言を stderr に出し、作った tmp を消して exit 1。pin の変更: (1) exit が **1 ちょうど** (signal による死でも `128 + N` でもない。bash の時と同じ値)、(2) 文言は今のまま (`FAIL` 行の `guard: cannot install the offline guard`)、(3) `member(s) in` の行が無い、(4) scene の `TMPDIR` (scene の directory の下、§4.4 と同じ置き場) が空 (driver が作った tmp を消し、bash の `pin_err` も無い)。stream は今の pin と同じく分けない (`_launch` は stderr を stdout に合わせる。stderr に出すことは driver の code と header の規則)。殺す変異: SM35 (copy の失敗で止まらずに走る、fail open) を (1)・(3) で、SM36 (copy の失敗で tmp を消さずに exit) を (4) で。copy の失敗の run は loader を 1 つも起動せず、止める signal が重なっても exit は 1 (§4.3: driver は signal で自分を終わらせない) |
| **G16** (#917) | driver の file が無い run は拒否される。今: bash が `[ -f ]` と `cp` で検査し、`FAIL driver: cannot install the driver from <path> -- refusing to run` を stderr に出して exit 1。pin (`test_G16_driver_file_missing_refuses_to_run`) が見るものは G15 と同じ形で、文言は `driver: cannot install the driver` | **検査は bash に残り、copy は driver に移る** (§4.3): bash は driver の file が在ることだけを確かめ (無ければ同じ文言・stderr・exit 1)、`exec` する。driver の自分の copy (先頭で読んだ byte を tmp に書く) の失敗は guard の copy と同じ 1 つの関数を通り、`FAIL driver` の同じ文言・exit 1・tmp の削除になる。pin の変更: (1) exit が 1 ちょうど、(2) 文言は今のまま、(3) `member(s) in` の行が無い、(4) scene の `TMPDIR` が空 (bash は tmp を作らず、`pin_err` は trap が消した)。(4) は bash が `exec` の前に tmp を作る形も red にする (その形を狙った SM32 と Q27 は draft 5.0 で外した、§6.3)。driver の自分の copy の失敗は tree からは起こせない (作ったばかりの tmp への書き込みの失敗) ので pin しない — guard の copy と同じ関数なので、SM35・SM36 の kill がその関数の fail closed と削除を覆う。bash 部の `cp` / `mktemp` に find を持つ変異は無い (`SM_MUTANTS` で bash の file に当たるのは SM13 の `exec` の行だけ、`fd5e18cb`) |
| G11・G14・P10・Q18 | (PR-a plan §6) | 変更なし |
| **Q17** (PR-a) | (i) member ごとの空の `XDG_CACHE_HOME` と run で 1 つの port、(ii) 保持中の port への既定の bind は `EADDRINUSE`、(iii) [C4] の行列で connect が成功しない、(c2): run の後に、run が使った port を再 bind できる (`test_Q17_iii_…` の後半。code の comment がこの行を受け側に名指している) | **PR-a からの受け取り** (PR-a の `/code-review` と `/elidex-review` Axis 3、2026-12-07。landed の comment がこの行を受け側に名指している): run が閉じた port を他の process が再 bind の前に取ると `EADDRINUSE` で red になる (driver と無関係)。J 並列では他の member の `bind(0)` が空いた port を取り得るので、起きやすくなる。**決定 (draft 4)**: (c2) を、後で誰がその port を bind するかに依らない event の確かめに置き換える — scratch の driver が返った後、run の process がすべて居ない: driver は `_launch` が reap 済み、各 loader は member が自分の `os.getpid()` と `os.getpgrp()` を out の file に書き (§6 の書き方)、pin は**まず各 loader で pgid = PID を assert し** (§4.3 で loader は自分の session の leader。draft 4.1、MIN-2: 自分の session で起動しない変異では loader は driver の group にいて、`killpg(pid, 0)` は loader が生きていても `ESRCH` を返すので、この assert が無いと空振りの緑になる)、**それから**その group に `os.killpg(pid, 0)` を送って `ProcessLookupError` を見る。正しい driver は終わる前に loader を全部 reap する (J5) ので待ちは無い。**主張の範囲 (draft 4.1、MIN-3)**: `278a6d62` で保持中の socket (`held_proxy_socket`) を持つのは driver だけで、loader には継承されない (`pass_fds` なし、socket は既定で継承されない)。よってこの scene の性質は「driver の reap (`_launch`) と loader の group が全部居ないこと」で、group を離れた子孫はこの確かめの外 (§4.3 の限界 (iii)。この scene の member は子を起動しない)。「run の process が全部居ない」とは主張しない。後の再 bind は確かめに使わない (外す)。(i)〜(iii) は変更なし |

### §6.2 新しい pin (Q15・Q16・Q20 は `scripts/test_python_suites_sched.py`、Q19・Q22・Q25・Q26・Q29・Q34・Q35 は `scripts/test_python_suites_interrupt.py`)

| Pin | 性質 (§2) | 形 (control 付き) |
|---|---|---|
| **Q15** (sched) | J3: 並列が起き、上限を守る | (i) 重なり: `a` は開始の印を書き、`b` の印を cap (§6: pin 本体は H、SM2 の run は H_m。scene が scratch の member に env で渡す) まで待ち、終了の印を書く。`b` は `a` の開始の印ができるのを cap まで待ち、`a` の終了の印がまだ無いことを assert して自分の印を書く。`PYSUITES_JOBS=2` で緑 (2 つは同時に起動されるので、どちらの待ちも相手の書き込みで終わる)。対照は `PYSUITES_JOBS=1` に `a` の待ちを省く env を付けた run で、`a` が終わってから `b` が始まるので `b` が `a` の終了の印を見て red (`b` の test を名指し) — 時間に依らない。(ii) 上限: 3 member、`PYSUITES_JOBS=2`。各 member は pin が渡した directory に在席の file を作り、5 s の窓のあいだ在席の数を見て、3 を見たら fail、そうでなければ自分の file を消して緑。窓は hang cap ではない: 正しい driver では 3 が同時に在席しないので窓が尽きても緑で、窓の長さは SM3 の検出の強さだけに効く |
| **Q16** (sched) | J4: 報告が J と終わった順に依らない | member は `a`・`b`・`c` (draft 4.5、IMP-2)。`a` は開始時と終了時に 1 行ずつ (1 行は stderr に) 出し、間で `c` の**開始**の印を H まで待つ (窓: 来なくても緑。尽きると SM4・SM5 の検出だけが弱まる)。`b` は 1 行出して終わる。`c` は最初に開始の印を書き (§6 の書き方)、1 行出して終わる。`PYSUITES_JOBS=2` では `a` と `b` が先に起動され、`c` は driver が `b` の終わりを見て枠を空けた後にしか始まらないので、「driver が `b` の終わりを見る → `c` が始まる → `a` が終わる」が event だけで順に並ぶ (poll の間隔や `b` の interpreter の後始末の長さに依らない、§4.3.1)。この stdout と、`PYSUITES_JOBS=1` で `a` の待ちを省く env を付けた同じ 3 member の stdout を、time 行・wall 行の値と jobs 行の値を伏せて比べ、byte で一致。加えて `a` の 2 行が連続し、その間に `b`・`c` の行が無いこと (block の連続性)、`a` の stderr の行が stdout の block の中にあること。SM4 (`b` の block が毎回 `a` より前) と SM5 (`b` の行は毎回 `a` の終了の行より前に出るが、J=1 の対照では後に出るので、byte の比較が毎回合わない) は毎回の run で殺される |
| **Q19** (interrupt) | J5: 止められた run は子孫を残さない | tree: `a` (すぐ緑。待たずに抜ける子を自分の group に 1 つ残す、Q26)、`b` (自分の SIGINT の handler を入れる — handler は最初に `KeyboardInterrupt` の印を書き (印には自分の regime の directory が在るかも書く、Q22 (2))、それから `KeyboardInterrupt` を上げる。子 process を 1 つ起動する (普通の子。自分の SIGINT の handler を入れ、handler は SIGINT の印を書いてから終わる。handler を入れてから ready を知らせ、`b` は ready を読んでから自分と子の pid・pgid を書く — pin は pid の file を記録してから signal を送るので、子の handler は signal より先に入っている)。経路 (ii) の scene だけはもう 1 つ SIGINT を無視する子 (同じ handshake。cap の 2 倍で自分から終わる、§4.4) を起動する。読んだ行が `ready` でなければ「子が起動しなかった」という別の理由 (印 `b-child-failed`) で red。1 行出して、来ない印を cap の 2 倍まで待つ。`KeyboardInterrupt` の後は子を `wait` する — 経路 (ii) では `b` を終わらせるのは猶予の後の SIGKILL だけ)、`c` (自分の SIGINT の handler は入れない。test の最初に、**自分の session に移した子** (`start_new_session=True`。pid・pgid を書いて来ない印を cap の 2 倍まで待つ) を起動し、`addCleanup` で「その子の group を SIGKILL して待ち、後始末の印を書く」関数を登録する — header の member への契約の形そのもの。pid・pgid を書いて同じ印を待つ)、`d` (緑)。`PYSUITES_JOBS=2`: `a` が終わると `c` が始まり、`b` と `c` が枠を持つので `d` は始まらない。pin は `_launch` の callback の中で `b`・`b` の子・`c`・`c` の孫・`a` が残した子の pid の file ができるのを H まで待って記録し (§4.4)、Q22 (1) と Q29 を assert してから signal を送る。scene は interrupt の pin file の中の builder `q19_scene` で、3 経路を呼ぶ: **(i)** scratch run の process group に SIGINT、**(ii)** 起動した PID に SIGTERM (SIGINT を無視する子が居る — 猶予の 5 s を払うのはこの 1 経路だけ)、**(iii)** SIGINT を無視する設定で起動した driver (launcher が SIGINT を SIG_IGN) の PID に SIGHUP。scratch run の `_launch` は `timeout=cap`。各経路で (どれも event と順。(3)・(5)・(6) は §6 の例外): **(1)** status が **1 ちょうど** (plain な exit。signal による死でも `128 + N` でもない) で、出力に `FAIL run: stopped by a signal before every member was reported` の行と `RED` の行がある。**(2)** `a` の `ok` 行が出ていて、`b`・`c`・`d` の verdict 行が無い (止める前に解放されたものだけが報告される)。**(3)** `b` が `KeyboardInterrupt` の印を書いている (driver の SIGINT が届いた。SM9 は印が無く red)。**(4)** 記録した pid — `b`・`b` の子・`c`・`c` の孫・`a` が残した子 — が全部居なくなる (`b` と `c` は driver が reap 済み。孤児は init が reap するので、pin は居なくなるのを cap まで待つ)。**(5)** `b` の普通の子が SIGINT の印を書いている — driver の SIGINT が loader の PID ではなく group に届いた (SM52 は印が無く red、理由 `(s1) b's child has no SIGINT mark`)。**(6)** `c` の後始末の印がある (理由 `(c1) c's cleanup mark is missing`) — `c` は自分の handler を持たないので、印は loader の `default_int_handler` による `KeyboardInterrupt` と、その後の `doCleanups()` の両方を通った時だけでき、その時 `c` の孫 (自分の session。driver の signal は届かない) は後始末が止めている ((4) が居ないことを見る)。経路 (iii) の loader は SIGINT の無視を継ぐので、`load` が handler を戻さない変異 SM49 では `c` に SIGINT が届かず印が無い。`doCleanups()` を消す変異 SM50 はどの経路でも印が無い。SM17 (SIGKILL を送らない) は経路 (ii) で `b` が子の `wait` で止まり、driver が終わらないので `_launch` の cap (H_m) が尽きて red (`hung: scratch run`) |
| **Q20** (sched) | J3: 上書きの検査と非継承 | `PYSUITES_JOBS` = `0` / `-1` / `x` / 空 / ` 2` / `1000000` (7 桁、draft 4.12 の桁数の上限、§4.1) のそれぞれで red、受理する対照 `PYSUITES_JOBS=999999` (6 桁) の run の jobs 行 (J は member の数で頭打ち、`jobs 2 (PYSUITES_JOBS)`。`JOBS_RE` が狭まれば落ちる)、`jobs` の FAIL 行で名指し、`test` 行は 0。`PYSUITES_JOBS=2` の run で member が `PYSUITES_JOBS` を環境に持たないこと、jobs 行が `jobs 2 (PYSUITES_JOBS)` であること。上書きなしの run で jobs 行の source が `process_cpu_count()=` で始まること |
| **Q22** (interrupt) | J5: tmp は全 loader の reap の後に driver が消す | Q19 の 3 つの run をそのまま使い、加えて緑の run と red の run を 1 つずつ: (1) `b` の `os.getppid()` が pin の起動した PID と等しい (`exec`)。signal を送る前に callback の中で assert する。(2) `b` の handler が最初に書く印で、自分の regime の directory (`PYTHONPATH` の先頭の親 = run の tmp) が存在したことを pin が assert。(3) driver が終わった後、その tmp が存在しない — 経路 (i)〜(iii)、緑の run、red の run、Q34 の run のそれぞれで。bash が driver を子として走らせる形 (SM13) は (1) が signal を送る前に偽になり、止める前に tmp を消す形 (SM16) は (2) で red。どれも event の有無 |
| **Q25** (interrupt) | J5 × J7: 止める signal と継いだ SIG_IGN (PM 1644) | (a) Q19 の 3 経路に signal を 1 つずつ割り当てる — (i) SIGINT、(ii) SIGTERM、(iii) SIGHUP。各経路の Q19 (1)〜(6) と Q22 (3) が、その signal で同じ手順が走ったことを event で示す。(b) **SIGQUIT は値で見る**: pin は driver の `STOP_SIGNALS` を読み (fixtures が driver を module として load している形のまま)、SIGINT・SIGTERM・SIGHUP・SIGQUIT の 4 つちょうどであることを assert する。SIGQUIT は送らない (§6 の「core を書く signal を送らない」)。気づく文は signal に依らない 1 つなので、(a) の 3 経路がその文を走らせる。(v) **無視を継いだ signal では止まらない**: scratch run を 2 つ足す (1 member `h`。pid・pgid を書いて pin の go の file を cap の 2 倍まで待ち、来たら緑で終わる)。1 つ目は launcher が SIGHUP を SIG_IGN にして起動し、pin は pid の file を記録 → driver の PID に SIGHUP → go を書く。assert: status 0、`GREEN` の行、`h` の `ok` 行。2 つ目 (対照) は SIGHUP を無視しない launcher で同じ tree を起動し、SIGHUP を送って go を書かない。assert: status 1 と `stopped by a signal` の行 — 同じ signal が、無視を継いでいなければ run を止める (1 つ目の緑が空振りでないことを示す)。event だけ。無視を継いだ signal も block する形の driver は Linux で 1 つ目が red になり得る (保留に現れる)。macOS では区別できない (probe (A3)) ので SM にはしない (§6.3) |
| **Q26** (interrupt) | J5: 終わった loader の group も止める (PM 1645、§4.3.1) | 新しい pin 本体の scratch run は足さない。Q22 の緑の run の 1 member と Q19 の `a` が、自分の group に子を 1 つ残して (`start_new_session` なし、待たない) 緑で終わる。子は pid・pgid を書いて来ない印を cap の 2 倍まで待つ。**Q22 の緑の run の子は SIGINT を無視する**: 子は pid・pgid を書く前に SIGINT を SIG_IGN にする。止める手順の SIGINT では終わらず、終わった loader の group への SIGKILL でだけ居なくなる — SIGKILL を生きている loader の group だけに送る変異 SM51 を殺す (SM24 は SIGINT と SIGKILL の両方を飛ばすので、同じ run で殺される)。driver が終わった後、pin はその子の pid が居なくなるのを cap まで待つ。この待ちは scene の本体の中で、§4.4 の `finally` の後始末より前に置く (後始末が先に子を SIGKILL すると SM24 が生き残る)。緑の run は正常な終わり方の側、Q19 の 3 経路は止められた側を見る。event だけ |
| **Q29** (interrupt) | J5: driver の block は loader に継がれない (§4.3 の「loader の mask」) | 新しい scratch run を足さず、Q19 の経路 (i) の run に assert を 1 つ足す。`b` と `c` は pid の file に自分の mask (`sorted(signal.pthread_sigmask(signal.SIG_BLOCK, []))`) も書く。pin は `_launch` の callback の中で、signal を 1 つも送る前に、`b` と `c` の mask に 4 つの止める signal のどれも無いことを assert する (継がれていれば、driver の SIGINT が member に届かず、後始末が走らない)。外れた時の message は印 `(m1) loader mask holds` で始める。SM38 (`_restore_mask` を渡さずに loader を起動する) は mask に 4 つが入るので red。event だけ |
| **Q34** (interrupt、NEW) | J5: 例外で終わる run も子孫を残さない | scratch run を 1 つ足す (Q19 と同じ tree、`PYSUITES_JOBS=2`、cap は H)。scene は scratch の driver の写しの、scheduler の loop の中の 1 文 (find は実装が選び、tracked の driver にちょうど 1 回現れることを assert する) の直前に、「scene の trigger の file があれば、message に `(x1) injected` を持つ `RuntimeError` を上げる」1 文を足す (fault injection。変異と同じ当て方で、SM の表には載せない。tracked の driver に test 専用の分岐・環境変数は足さない)。pin は `b`・`c` などの pid の file を記録してから trigger を書く (signal は送らない)。assert: (1) status が 1 で、出力に `(x1) injected` がある (interpreter の traceback = 例外の経路を通った)。(2) Q19 (3)〜(6) と同じ — `b` の `KeyboardInterrupt` の印、記録した pid が全部居ない、`b` の子の SIGINT の印、`c` の後始末の印。(3) Q22 (3) (tmp が無い)。SM9 (止める手順を呼ばない) はこの run でも (2) で red — 例外の経路が同じ止める手順を通ることの kill。event だけ |
| **Q35** (interrupt、NEW) | J5: pin の `_launch` は、止められた時に scratch run を止め切ってから返る (§4.4) | scratch run を 1 つ足す (2 member。どちらも pid・pgid を書いて来ない印を cap の 2 倍まで待つ。`PYSUITES_JOBS=2`)。pin は `_launch` を `during` の callback 付きで呼び、callback は 2 つの pid の file を記録してから `KeyboardInterrupt` を上げる (外側の driver の SIGINT が pin に届いた時と同じ例外。signal は送らない)。assert: `_launch` が `KeyboardInterrupt` を上げ (`assertRaises`)、**その時点で** (待たずに) scratch driver の PID が reap 済みで、記録した 2 つの member の group が居ない (`os.killpg(pgid, 0)` が `ProcessLookupError`。loader は scratch driver が reap 済み)。対照: callback の中、例外の前に、同じ 2 つの group が居ること (`os.killpg(pgid, 0)` が成功) を assert する。待たずに抜ける `_launch` (draft 4.12 の形) は、返った時点で scratch driver が止める手順の途中なので red になり得る (時刻に依るので SM にはしない。fixtures は `SM_MUTANTS` の対象でもない)。event だけ |

### §6.3 変異 (SM、DM と同じ形)

規則は PR-a plan §6.3 と同じ。id は draft 1 の番号を保つ。置き場は PR-a と同じ 1 つの表
`python_suites_fixtures.SM_MUTANTS` (id → (find, replace) の組)、適用は `mutated_driver`、判定は `DriverCase.assertMutantKilled`。
`278a6d62` の表の id (#916 は表を変えていない) は SM1・SM6・SM7・SM8・SM12・SM14・SM15・SM19・SM20・SM21・SM22 で、下の 18 個と重ならない (#917 の SM26 も重ならない。SM27 は退役、下の「SM にしないもの」)。
`mutated_driver` は file 全体 (bash 部を含む) に適用するので、bash 部の変異 SM13 も同じ表に載る。
*(rebase onto `003aaef3`, #917)*: driver は `scripts/python_suites_driver.py` に移ったので、適用は `mutated_texts` に
なった — 各 find を `scripts/python_suites_driver.py` と `scripts/python-suites.sh` のうちそれを含むちょうど 1 つに当てる
(2 つを合わせて 1 回だけ現れることを assert)。SM13 は bash の file に、他の行は driver の file に当たる。表は 1 つのまま。

この PR で要ること (`278a6d62` の tree から):

- `test_python_suites_member.py` の `test_SM_mutants_are_killed` は `list(SM_MUTANTS)` を PR-a の 11 個の列と比べている (閉じた
  列)。この PR はその列を広げるか、閉じた列の確かめを別の 1 か所に移す (どちらかは実装が選ぶ。表は 1 つのまま)。
  性質は 2 つで、別々に確かめる (draft 4.3、IMP-2):
  - **PR-b の 18 個の変異** (draft 5.0 で 28 個から 10 個を外した、下) は、それぞれ kill の test を pin file のちょうど 1 つに持つ (下の表の File 列。SM35・SM36 は driver、ほかは sched か interrupt)。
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

hang で殺す変異は SM2・SM17・SM24・SM51 の 4 つで、その run だけ cap = H_m (§6)。変異の scene は 1 つの経路か run だけを回す (3 経路を
回すのは pin 本体)。SM9・SM13・SM16・SM38・SM50・SM52 は経路 (i) (SM9 は Q34 の run でも)、SM17 は経路 (ii)、SM49 は経路 (iii)、SM24・SM51 は
Q22 の緑の run、SM35・SM36 は G15 の run (driver の pin file)。hang の 4 つのほかはどれも event で殺す (cap は H のまま)。どの変異の
run も scratch の loader を残し得るので、§4.4 の cleanup が scene の run ごとに後始末する。

**draft 5.0 で外した変異 (10 個。守る振る舞いが要求の外に出た。番号は退役で、再利用しない)**:

| Id | 変異だったもの | 外す理由 |
|---|---|---|
| SM18 | 中断時に走っていた member の途中の block を出さない | 中断の報告を外した (§4.3) |
| SM23 | `STOP_SIGNALS` から SIGQUIT を外す | 殺す形が (d1) の印 (SIGQUIT を送る前の確かめ) だった。SIGQUIT を送らないので、集合は Q25 (b) の値の比較で見る |
| SM25 | 無視を継いだ止める signal も block する | 殺す形が (d1) の印。振る舞いでは macOS で区別できない (probe (A3))。Q25 (v) が Linux の側を見る |
| SM28 | 最初の止める signal を自分に送らず `128 + N` で exit | 送り直しを外した |
| SM32 | bash が `exec` の前に run の directory を作る | 起動の窓の主張と Q27 を外した (G16 (4) は今も red にする) |
| SM37 | 終わり方の `RLIMIT_CORE` を落とす | その文を外した |
| SM39・SM42 | 終わり方の unblock (N が無い側 / N だけ) | unblock を外した |
| SM47・SM48 | 猶予の打ち切り (消す / 入った時の数との比較) | 打ち切りを外した |

job control の 11 個 (SM29・SM30・SM31・SM33・SM34・SM40・SM41・SM43・SM44・SM45・SM46) は draft 4.11 で follow-up の番号として空けて
あった。follow-up は閉じた (PM 1658) ので、SM27 とともに退役のまま (`SM_MUTANTS` に無く、後の変異も使わない)。draft 5.0 は新しい
変異を足さない (SM9 の kill の run が 1 つ増えるだけ)。

| Id | 変異 (振る舞い) | 殺す pin | File |
|---|---|---|---|
| SM2 | J を無視して直列に走らせる | Q15 (i)、cap = H_m (`a` の `b` の印の待ちが H_m で尽きて red、`hung:` の名指しを見る。変異の側でだけ尽きる) | sched |
| SM3 | 上限を守らない (全部を一度に起動) | Q15 (ii)。極端な負荷で 3 番目の起動が 5 s を越えると生き残り得る (偽の緑の向きだけ) | sched |
| SM4 | 終わった順に block を出す | Q16 | sched |
| SM5 | 出力を捕まえずに流す (block にしない) | Q16 (連続性と stderr の位置) | sched |
| SM9 | どの終わり方でも loader を止めずに抜ける (止める手順の呼び出しを `pass` に) | Q19 (i) の (3) (`b` に SIGINT が届かず `KeyboardInterrupt` の印が無い。event で cap は H) と、Q34 (2) (例外の経路でも同じ)。残った `b`・`c` は §4.4 の run ごとの後始末が止める | interrupt |
| SM10 | `PYSUITES_JOBS` を loader に渡す | Q20 | sched |
| SM11 | 不正な `PYSUITES_JOBS` を黙って既定にする | Q20 | sched |
| SM13 | bash 部を `exec` しない形に戻す (driver を bash の子として走らせる。find は最後の行 `exec python3 -I "$root/scripts/python_suites_driver.py" run`) | Q22 (1) (経路 (i) の scene、signal の前の callback で偽。event で cap は H) | interrupt |
| SM16 | driver が loader を止める前に tmp を消す | Q22 (2) (経路 (i)) | interrupt |
| SM17 | 猶予の後の SIGKILL を送らない | Q19 (ii)、cap = H_m (`b` が子の `wait` で止まり driver が終わらない。`_launch` の H_m が尽きて red、理由 `hung: scratch run after`) | interrupt |
| SM24 | 止める手順で生きている loader の group だけに signal を送る (終わった loader の group を飛ばす、PM 1645) | Q26 (Q22 の緑の run、cap = H_m。残した子が居なくならず `hung: leftover child after` で red) | interrupt |
| SM35 | guard の copy の失敗で止まらずに走る (fail open、PM の条件 (a)) | G15 (3) (`member(s) in` の行が出る。event。guard の無い loader は exit 98 で拒否し run は exit 1 で終わるので (1) では殺せない — 実装 d1c1e7be で判明、G15 の assert は (3) を (2) より先に置く) | driver |
| SM36 | guard の copy の失敗で、作った tmp を消さずに exit 1 (PM の条件 (a)) | G15 (4) (scene の `TMPDIR` に directory が残る。event) | driver |
| SM38 | loader を、継いだ mask に戻さずに起動する (`Popen` に `_restore_mask` を渡さない) | Q29 (経路 (i) の scene。`b` の mask に `HELD` の 4 つが入り、signal を送る前に red。理由 `(m1) loader mask holds`。`_launch` の例外の経路の SIGINT で scratch driver は止める手順に入るが、loader は SIGINT を block したままなので、この run は猶予 5 s を払う) | interrupt |
| SM49 | loader の `load` が SIGINT の handler を `default_int_handler` に戻さない (`signal.signal(signal.SIGINT, signal.default_int_handler)` を消す) | Q19 (6) (経路 (iii) の scene。loader は SIGINT の無視を継いだままで、`c` に SIGINT が届かず後始末の印が無い。理由 `(c1) c's cleanup mark is missing`。`c` は猶予の後の SIGKILL で止まるので猶予 5 s を払う。`c` の孫は §4.4 の後始末が止める) | interrupt |
| SM50 | loader が `KeyboardInterrupt` の後に `doCleanups()` を走らせない (その呼び出しを消す) | Q19 (6) (経路 (i) の scene。`c` に `KeyboardInterrupt` は起きるが後始末の印が無い。理由 `(c1) c's cleanup mark is missing`。event で cap は H) | interrupt |
| SM51 | 猶予の後の SIGKILL を、生きている loader の group だけに送る (`kill_loaders` の条件を「reap していない」から「終わりをまだ見ていない」(`_exit_status(proc) is None`) にする。SM24 の SIGKILL の半分だけ) | Q26 (Q22 の緑の run、cap = H_m。SIGINT を無視する残した子が居なくならず `hung: leftover child after` で red。find は一意に — `kill_loaders` の続く 1 行まで含める) | interrupt |
| SM52 | 止める手順の SIGINT を loader の group ではなく loader の PID に送る (`os.kill(pid, SIGINT)`) | Q19 (5) (経路 (i) の scene。`b` には届くが `b` の普通の子に届かず、SIGINT の印が無い。理由 `(s1) b's child has no SIGINT mark`。`b` はその子を `wait` するので、この run は猶予 5 s を払う) | interrupt |

**SM にしないもの (draft 5.0 で置き直した)**:

- **SM27 と job control の 11 個は退役** (上)。SM27 の guard・kill の test・`foreign_tmp_scene` は実装の commit で外れている (§12 の 14)。
- **気づく文を消す変異 (保留を読まない)**: 止める signal に気づかない driver の下では Q19 の run が終わらず、pin 本体が H で red になる。
  kill に H_m の hang を 1 つ足すだけなので SM にしない (経路 (i)〜(iii) の pin 本体が見る)。
- **無視を継いだ signal も block する変異 (旧 SM25)**: macOS では正しい driver と振る舞いが同じ (probe (A3)) で、両方の platform で
  殺せない。Q25 (v) が Linux の側で red にする。
- **止める手順の SIGINT だけを、終わった loader の group について飛ばす変異**: 残した子が SIGINT で後始末をしたことを見る event が
  要り、猶予が即座に終わる経路では時刻に依る (draft 4.6 から変えない)。
- **`_launch` の変異 (待たない、SIGKILL を送る)**: fixtures は `SM_MUTANTS` の対象ではない。Q35 の対照 (止める前に group が居る) が
  空振りを防ぐ。
- **取り除いた機構を狙う変異**: `Stops`・`attend` の取り方・`finish`・起動の窓・crash report には、壊す対象が tree に無い (§12 の 13 の
  tree の確かめ)。

---

## §7 Layering check / scope

**VM host/ / ECS-native**: 対象外 (`crates/` に触れない)。

**変更する file** (実装 PR の `git diff --name-only origin/main...HEAD` の見込み): `scripts/python-suites.sh`、`scripts/python_suites_driver.py`、
`scripts/test_python_suites_sched.py` (NEW)、`scripts/test_python_suites_interrupt.py` (NEW)、`scripts/test_python_suites_member.py` (Q14 の `PYSUITES_JOBS` の明示と `=2` の形、
Q17 (c2) の確かめ方の置き換えと、その landed の comment を §6.1 の Q17 の行に向け直すこと、Q21 の jobs 行、SM の閉じた列、§6.3)、
`scripts/python_suites_fixtures.py`、`scripts/test_python_suites_driver.py` (G15・G16)、`.github/workflows/ci.yml` (comment だけ)、
`docs/plans/2026-07-citation-hygiene-Aiii-suite-scheduler.md` (改訂注記)、この memo と umbrella (landing の記録)。
`scripts/python_suites_guard.py` は header の comment だけ (draft 4.12 で入っている。guard は loader の中の性質で、止め方と並列に関わらない)。
draft 4.10 の `scripts/test_python_suites_jobcontrol.py` と `scripts/python_suites_scenes.py` は作らない (job control の follow-up は PM 1658 で閉じた)。

**行数 (draft 5.0。基準は `51d20a48` の `wc -l`。draft 4.4〜4.12 の見込みの経緯は `51d20a48` のこの節と §14)**: どの file も 1000 行から遠く、
draft 5.0 はどれも減らす (touch-time split の対象は無い)。

| File | `51d20a48` | draft 5.0 で減るもの・増えるもの | 見込み |
|---|---:|---|---:|
| `scripts/python_suites_driver.py` | 852 | `Stops` と `attend` の取り方 (−17、保留の読みの 2 行が残る)、`finish` (−19)、猶予の打ち切り (−3)、SIGINT を SIG_DFL にする文 (−2)、中断の報告 (`release` の `interrupted` の枝・止めた後の `collect()` と 2 つの loop・`RED -- stopped by signal`、−14)、`run` の traceback の自前の出力 (−8)、例外の 2 段目 (−4)、`import resource`。止められた run の `FAIL` の 1 行と `finally` の形 (+3〜5) | **約 785〜800** |
| `scripts/python-suites.sh` | 289 | header の INTERRUPTION が 51 行 → §4.3 の案文の 42 行 (−9)。bash 部は変わらない | **約 280** |
| `scripts/python_suites_fixtures.py` | 761 | `_launch` の `before_signals` の分岐と印 (−8〜−10) と `KeyboardInterrupt` の待ち (+1〜2)、launcher (`NO_CORE_IGNORING`) の `RLIMIT_CORE` と mask の引数 (−6〜−8。名前も実体に合わせて変える)、`SM_MUTANTS` の 10 行分 (SM18・SM23・SM25・SM28・SM32・SM37・SM39・SM42・SM47・SM48、−32〜−36) | **約 710〜720** |
| `scripts/test_python_suites_interrupt.py` | 741 | 経路 (iv) と差し替え (d1)・(d2) (−40〜−50)、Q27 (−12)、Q30 と経路 (i) の差し替え (−30〜−35)、Q33 の builder・member `g`・(g2) (−105〜−115)、(r1) の parser・`reports`・`setUpModule`・`tearDownModule` (−55〜−60)、10 個の kill (−30〜−35)。Q34 (+18〜25)、Q35 (+15〜22)、Q25 (b)・(v) (+20〜28)、`c` の孫と後始末 (+8〜12)、SM9 の Q34 の kill (+3) | **約 500〜560** |
| `scripts/test_python_suites_member.py` | — | 閉じた列の comment の job control の slot への言及 (:392 の周り) を外す (±0〜−2) | 変わらず |
| `scripts/test_python_suites_sched.py`・`scripts/test_python_suites_driver.py` | — | 変更なし (G15・G16 の assert は今のまま通る) | 変わらず |

**One issue, one way**: 並列の機構は driver の scheduler 1 つ、J の規則は 1 つ、止まることに気づく所は 1 つ (loop の先頭)、止める手順を
呼ぶ所は 1 つ、tmp を消す所は 1 つ。直列の経路は別に残さない (`PYSUITES_JOBS=1` は同じ scheduler の J = 1)。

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

**draft 4.4〜4.12 の差分の経緯は `51d20a48` のこの節にある** (interrupt の見込みは 約 52 → 73 → 113 → 127 → (job control を外して) 75.5 →
(draft 4.12) 約 141 s と動いた。実測は macOS の J = 1 で約 135 s — lane driver の measurement、`51d20a48`)。以下は draft 5.0 の置き直し。

**draft 5.0 の置き直し (推定、要求の変更)**: 猶予 (5 s) と H_m (20 s) は変えない。単位は draft 4.10〜4.12 の表と同じ「Linux の推定の秒」。
draft 4.12 の推定 141 s に対して macOS の実測が約 135 s だったので、macOS の値はほぼ同じ数字と読む (draft 4.x の ×1.46 の比は実測と
合わなかったので使わない)。

| 部分 (interrupt、秒、推定) | draft 4.12 | draft 5.0 |
|---|---:|---:|
| pin 本体 | 約 11 (Q19 の 4 run と経路 (ii) の猶予、Q22 の 2 run、Q27、Q30、Q33 の 2 run) | **約 9** (Q19 の 3 run と経路 (ii) の猶予 約 6.2、Q22 の 2 run 0.8、Q25 (v) の 2 run 約 1、Q34 約 0.5、Q35 約 0.5) |
| hang で殺す変異 (H_m) | SM17 (26.65)・SM24 (20.4)・SM47 (約 28)・SM51 (約 21): 約 96 | SM17 (26.65)・SM24 (20.4)・SM51 (約 21): **約 68** |
| 猶予を払う変異 | SM16・SM18 (各 5.4)、SM49・SM52 (各 6.5): 約 24 | SM38 (約 5.5 — 即時の片付けを外した)、SM49 (6.5)、SM52 (約 5.5): **約 17.5** |
| ほかの変異 | 約 10 | SM9 (経路 (i) と Q34、約 1)、SM13 (約 1)、SM16 (経路 (i) に移して約 0.5)、SM50 (約 1): **約 3.5** |
| 計 | 約 141 (128〜164) | **約 98 (90〜112)** |

- **読み**: interrupt は約 141 → **約 98 s** (実測 135 s の側から読めば約 90〜95 s)。inventory (lane driver、2026-12-08) の「20〜40 s」には
  届かない: 残る時間の約 7 割は hang で殺す 3 つの変異 (SM17・SM24・SM51) の H_m で、3 つとも要求が要る振る舞い (猶予の後の SIGKILL、
  終わった loader の group) を守るので外せない。H_m を縮める・hang の kill を event に置き換える案は draft 4.12 の再 review で棄却済み
  (§14) で、draft 5.0 は開き直さない。
- **sched**: 約 52 s のまま。2 本の和は約 150 s (draft 4.12 は約 193 s)。
- **Linux の set の最長**: interrupt (約 98 s) は umbrella-check (111.6 s)・admission (108.2 s) を下回り、最長ではなくなる見込み
  (draft 4.12 では最長だった)。

| | draft 4.12 (23 本) | draft 5.0 (23 本) |
|---|---:|---:|
| Linux J = 1 の wall | 約 531 s (511〜563) | 約 487 s (474〜506) |
| Linux J = 2 の wall | 約 295 s (282〜318) | **約 252 s (244〜272)** |
| R4 (job の end-to-end = wall + 9 s) | 約 304 s (291〜327) | **約 261 s (253〜281)** |
| §8.3 の k = `ceil(4 × t / 60)` | 20〜22 | **17〜19** |
| macOS J = 1 の wall | 約 1088 s | 約 975〜985 s |
| macOS J = 2 の wall | 約 621 s | 約 510〜555 s |
| macOS J = 5 (local の既定) の wall | 約 351 s (admission) | 約 351 s (admission) |

読み: Linux の J = 2 では interrupt が約 154 s に始まり約 252 s に終わる (その枠で `test_tracked_tool_config.py` が続く。その time 行は
この memo に無いので上端に幅を持たせた)。もう 1 つの枠は driver → member → regime → sched で約 235 s に終わる。critical path は
interrupt の枠。k は 24 を越えない見込み (25 になるのは t が 360 s を越えた時)。macOS の J = 5 は admission で決まり変わらない。
どれも推定で、R1・R4 の time 行で置き直す (§8.2: R1〜R4 は draft 5.0 の実装の head で測り直す)。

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
| **R5** (draft 5.0 で置き直した。行うかは PM の答え、§10 の 2) | 観測だけ: (a) 実装 PR の GitHub run を、`Python suites` の step が member を走らせている間に 1 回 cancel する (R4 とは別の run)。(b) 受けた signal を file に書く trap だけを持つ sleeper (子と、自分の session に移した孫) を Claude Code の背景の task にして TaskStop する | 各 **1 回だけ** | 合否ではなく記録: (a) log に `stopped by a signal` の行が出るか。(b) どの process が何を受けたか |

**R3 の条件 (PM 1640)**: R3 は driver の中の並列が CPU 数になり、nextest (`test-threads = "num-cpus"`) と重なるので、machine
全体を占める。許されるのは **1 回だけ**。review の agent・他の測定・他の session の local の検証が 1 つも走っていない時に
走らせ、その確認 (`pgrep -fl` の記録) を run の前後に残す。red でも同じ head でやり直さない — 結果を添えて driver に返す
(下の「不合格の時」)。R1・R2 と同時に走らせない。

**R1〜R4 は draft 5.0 の実装の head で測り直す** (`51d20a48` までの R1〜R3 の値は、head が変わり interrupt の member が縮むので使わない)。

**R5 の読み方 (draft 5.0)**: 知りたいのは §4.3 の限界 (ii) — supervisor の止め方が driver に何を届けるか。(a) で `stopped by a signal` の行が
log にあれば、cancel は止める signal を driver (か、driver を含む group) に送り、止める手順が runner の kill より先に報告まで進んだ。
無ければ、SIGKILL が先に届くか、signal が driver に届いていない (限界 (i) の形) — その時も設計はその場で変えず、記録して PM に返す
(閉じるには要求を越える機構が要る、§10 の 1)。(b) の sleeper は pin でも member でもなく、tree に入れない (scratchpad に置く)。こちらから
signal は送らない (送るのは TaskStop の側)。job timeout は R5 で代表させない (届くのは hang の時だけ)。どちらも 1 回だけ。

記録するもの: 各 run の wall、member ごとの time 行、census の file に属する member の R2 / R1 の比。draft 4.7 の (r2) (macOS の crash report の数え) は外した — driver も pin も core を書く signal で死ぬ process を作らない (§6)。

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

**PM への問い (draft 5.0、5 件。どれも要求 — 止まった run は子孫を残さない — の縁にあり、この memo は決めていない)**:

1. **driver への SIGKILL を閉じるか (限界 (i))**: 閉じるには、要求を越える新しい機構が要る (例: loader か holder が親の死を pipe の
   EOF で読んで自分の group を止める。§4.3 の loader の置き場の (G2) の holder はその候補)。designer は設計していない。閉じると決める
   なら別の plan。
2. **TaskStop と GitHub Actions の cancel が何をどこに送るか (限界 (ii))**: 分かっていない。designer の提案は R5 を「観測だけ」に
   置き直すこと (§8.2): (a) cancel — 実装 PR の run を `Python suites` の step が member を走らせている間に 1 回 cancel し、log に
   `stopped by a signal` の行が出るかを読む (出れば止める signal が driver に届いた。出なければ SIGKILL か、driver に届いていない)。
   (b) TaskStop — 受けた signal を file に書く trap だけを持つ sleeper (子と、自分の session に移した孫を 1 つずつ) を Claude Code の
   背景の task として起動して TaskStop し、どの process が何を受けたかを読む (送るのは道具の側。こちらからは signal を送らない)。
   どちらの結果も landing の条件にせず、記録だけにする (SIGKILL だけが届くと分かれば問い 1 に戻る)。**PM が決めること**: R5 をこの形で
   PR-b の中で行うか、着地の後の測定にするか、行わないか。
3. **githooks admission が契約を満たしていない見込み (限界 (iii))**: `.claude/tools/githooks/test_githooks_admission.py` の
   `start_new_session=True` の 3 か所 (:313・:348・:786) は、`Popen` の後に `finally` も `addCleanup` も見当たらない (designer が
   `51d20a48` でその 3 か所の前後だけを読んだ。file 全体の確かめは scout に)。そこで `KeyboardInterrupt` を受けると hook の子
   (自分の session) が自分の終わりまで残る。要求は admission を名指しているので、admission の側の修正 (githooks の member の PR) が
   要る見込み。この PR は admission を編集しない。**PM が決めること**: その修正の置き場 (PR-b に入れる / githooks の lane の PR /
   契約の文だけで受け入れる)。
4. **caller が SIGINT を block して起動した run (限界 (iv) の 2 つ目)**: loader が `load` の最初で SIGINT を unblock する 1 文を足せば
   閉じる (handler を戻す文の隣)。member に渡る mask が caller のものと 1 点だけ違う形になり、pin の scene が 1 つ増える。designer は
   限界のままにした (要求が名指した起動の形ではない)。閉じるかどうか。
5. **loader の置き場の (G) (全 loader を 1 つの group に)**: designer は (S) (loader ごとの session) を保った (§4.3 の比較と lens)。
   (G2) を採ると変異 2 つと interrupt の約 41 s が減り、holder の process と background の group の穴が増える。user の問いへの答えと
   して PM が別の判断をするなら、plan を戻す (構造の変更)。

**閉じた問い (記録)**: draft 4.5 の分割 (PM 1646、#917)、draft 1 の R3 の幅 (PM 1640)、draft 4.10 の fixtures の 1000 行 (前提ごと無く
なった)、draft 4.10 の後の job control の置き場 (PM 1654 が follow-up に移し、**PM 1658 が follow-up ごと閉じた** — job control は要求に
無い。種の memo は draft 5.0 で削除した)。

**driver への問い**: 0 件。draft 4.12 の「interrupt の member を割るか」は前提が無くなった: interrupt の見込みは約 98 s で Linux の set の
最長ではなくなる (§8.1)。R4 の t が約 340 s を越えた時だけ開き直す (§12 の 8)。draft 4.1 の「sched の pin を割るか」は driver が決めた
(draft 4.2: sched と interrupt の 2 本)。

**事実の確認 (scout に回す候補)**: (1) 上の問い 3 の admission の 3 か所と、set のほかの member に `start_new_session` / `setsid` /
`process_group=` で子を起動して `finally` / `addCleanup` を持たない所があるか (`git grep -n -E 'start_new_session|setsid|process_group='
-- '*.py' '*.sh'` は lane driver の inventory で 7 件)。(2) `_launch` の `KeyboardInterrupt` の経路で、scratch driver の終わりを待つ間に
stdout の pipe を読み切る形 (`communicate`) が今の code でそのまま使えるか。umbrella §9 の FQ1・FQ3 は閉じている。

**umbrella [C4] / [C5] への依り方 (draft 3 から変えない)**: [C4] に触れるのは §2 の J2 × J6 だけで、PR-a が成り立たせた性質 (J2) を
与件として引くだけ。[C5] に触れるのは §4.1 の既定の J だけで、値には依らない。

---

## §11 Defer slots + per-PR ≤3 audit

**1 件 (slot の草稿、PM が登録する。per-PR の上限 3 の内)**。draft 4.11 の 2 件目 (job control parity の slot) は **PM 1658 が閉じた**
(user の決定: job control は要求に無い。登録されないまま閉じたので台帳に移る状態は無い)。その種の memo は draft 5.0 で削除し、umbrella
§5.1 の 3 行目・§7・§8 の行も外した。

<!-- BEGIN slot-text #11-tools-test-admission-floor -->

**`#11-tools-test-admission-floor`** — Defect: J 並列の後、`tools` job の member の wall の下限は最長の member で、
admission (`.claude/tools/githooks/test_githooks_admission.py` の `test_h12_start_form` が回す `H12_ROWS` の行列) が
その候補。**Trigger**: 測定した `tools` job の run (end-to-end) で、admission の time 行がその run の最長の time 行 (critical
path) で、かつ run の wall が admission の time 行の 1.2 倍以下の時 (= admission で下限に届いている。§12 の 3 と同じ基準)。
draft 4 の固定値 170 s (= Linux の J = 2 の見積りの wall) は、新しい pin の member が J = 2 の critical path に乗って見積りが動いた
(§8.1) ので根拠を失った。値ではなく「admission が critical path の member で、wall がそれで決まっている」
ことを測った run で見る形に置き換えた。**Owner**: CI/tools lane (割るのは githooks の member の PR)。
**Re-eval-date**: 2027-03-31。

<!-- END slot-text #11-tools-test-admission-floor -->

**範囲の明示 (slot にしない)**: §4.3 の限界 (i)〜(vi) は header の THE STATED LIMIT に書く範囲の明示で、slot にしない。うち (i)・(ii)・
(iii) の admission・(iv) の 2 つ目は、閉じるかどうかを PM に問うている (§10 の 1〜4) — PM が「閉じる」と決めたものは、その時に受け側
(slot か PR) を置く (*TODO 先送り禁止*: この memo は実装を先送りしていない。問いの答えが受け側を決める)。§4.4 の cleanup の残る範囲
(記録した group の ID の再利用、秒の窓) も範囲の明示。job control (Ctrl-Z で driver だけが止まる) は PR-a に無かった差だが、要求の外と
決まった (PM 1658) ので、限界 (i) の文に事実として書くだけにする。

**要求の変更で覆った決定 (draft 5.0。user の決定 PM 1658 (2)・PM 1660 による。修正ではない)** — どの部分が覆り、どの部分が残るか:

| 決定 | 覆った部分 | 残る部分 |
|---|---|---|
| PM 1650 (1) | 最初の止める signal で自分を終わらせること (送り直し、`RLIMIT_CORE` 0、`128 + N` の fallback) | — (exit は plain な 1) |
| PM 1650 (2) | job control を限界にせず直すこと (PM 1654 が follow-up に移し、PM 1658 が閉じた) | — |
| PM 1650 (3) | 起動の窓を「閉じた」と主張し pin すること (Q27・SM32) | tmp は block の後に driver が作る形、guard と自分の copy は driver の 1 つの関数 (G15・G16、SM35・SM36)、PM の条件 (a) |
| PM 1650 の条件 (b) | crash report の確かめの機構 ((d1)・(d2)・(r1)・(r2)、launcher の soft) | 目的 (pin は crash report を作らない) は「core を書く signal を送らない」の 1 規則で保つ |
| PM 1651 | `attend` が signal を `sigwait` で取り、数え、最初の 1 つを控えること。終わり方の unblock | block して handler を入れないこと、保留を main の流れの 1 か所で読むこと、`_restore_mask` |
| PM 1652 | 全部 (背景 + `TOSTOP` の述語。PM 1654 で follow-up に移り、PM 1658 で閉じた) | — |
| PM 1653 | (1) 止める signal が述語より先、(2) 述語が読む fd、(3) SIGCONT を 8 つ目の signal に、(4) 述語の例外と評価の順 — 4 つとも job control の項で、follow-up とともに閉じた。(5) のうち case 4 (signal を送る前に red が決まった run の即時の SIGKILL、`before_signals`) と case 1 (interrupt を 2 本に割る — draft 4.11 で既に 1 本に戻っていた) | (5) のうち「猶予と H_m の値は変えない」 |
| PM 1654・PM 1655 | job control を後続の PR に移すこと、その順 (slot と種の memo) | — (PM 1658 が置き換えた) |
| PM 1656 | 猶予を打ち切る条件 = 取った止める signal の絶対の数 (`Stops.count >= 2`)。打ち切りごと無くなる (Q33・SM47・SM48) | — |
| PM 1657 | 同じ `attend` で 2 つ取った時の猶予 0 と、その時も止める手順が走ること — 数える機構が無い | 「止める手順は必ず走る」は構造で保つ (§4.3 の (x)) |
| PM 1644 | 覆らない (SIGQUIT は 4 つ目の止める signal のまま、無視を継いだ signal は扱わないまま)。変わるのは pin の形だけ — SIGQUIT は送らずに値で見る、無視は Q25 (v) で見る | 全部 |
| PM 1645 | 覆らない | 全部 (§4.3.1) |

---

## §12 Exit criterion

1. **Green**: `bash scripts/python-suites.sh` が pin の interpreter で緑 (§8.2 の R1〜R3)、`tools` job が緑 (R4)。どれも draft 5.0 の実装の
   head で測る (`51d20a48` までの R1〜R3 の値は使わない)。
2. **pin**: §6.1 の変更 (G15・G16 を含む) と §6.2 の Q15・Q16・Q19・Q20・Q22・Q25・Q26・Q29・Q34・Q35 が緑、§6.3 の 18 の変異が全部殺される。
   新しい pin は 2 本の member: `scripts/test_python_suites_sched.py` に Q15・Q16・Q20 と SM2・SM3・SM4・SM5・SM10・SM11、
   `scripts/test_python_suites_interrupt.py` に Q19・Q22・Q25・Q26・Q29・Q34・Q35 と SM9・SM13・SM16・SM17・SM24・SM38・SM49・SM50・SM51・SM52。
   SM35・SM36 の kill は `scripts/test_python_suites_driver.py` (G15)。2 本とも `PIN_FILES` (P6) と header の pins の段落にある。PR-b の
   18 個の変異はそれぞれ kill の test を pin file のちょうど 1 つに持つ。それとは別に、閉じた列 `list(SM_MUTANTS)` (30 個 = landed の 12 個 +
   18 個) が全 pin file の kill の test が名指す id の和に等しいことを 1 か所で確かめる (landed の置き場は変えない、§6.3)。`SM_MUTANTS` に
   SM18・SM23・SM25・SM27・SM28・SM32・SM37・SM39・SM42・SM47・SM48 と job control の 11 個が無い。
3. **下限**: R1 の wall ≤ 1.2 × 同じ run の最長の time 行。
4. **§5 行 9 が live tree で 0 件**: R1〜R3 が緑 (umbrella §9 FQ1 は「書き込みなし」で閉じた)。
5. **header**: step 4 と INTERRUPTION の文言が §4 の案文どおり。INTERRUPTION は要求の文、member への契約の文 (`finally` か
   `addCleanup`)、THE STATED LIMIT の 6 つ (§4.3 の限界 (i)〜(vi)) を持ち、job control の slot の名前・猶予の打ち切り・最初の止める signal
   での死・`interrupted` の報告の文を持たない。
6. **tree (tmp と `exec`)**: bash 部の最後の行が `exec python3 -I "$root/scripts/python_suites_driver.py" run "$root"` で、bash 部に
   `mktemp -d` も `cp` も無い。tmp を作るのは `run` の中 (block の後) の 1 か所、消すのも `run` の 1 か所で、消す path は `mkdtemp` が
   返したものだけ。guard と自分の copy は 1 つの関数。
7. **記録**: §8.2 の census と R1〜R4 の数字 (draft 5.0 の実装の head)、R3 の前後の `pgrep` の記録、R5 について PM の答え (§10 の 2) と、
   行ったならその観測、§8.3 の timeout の行、`tools` comment の Timeout の規則の延長 (§4.5 の (b)) が PR に揃っている。A-iii memo の
   改訂注記が入っている。
8. **landing の報告 (architect r1 の注 (1))**: 残る下限とその member を書く。今の見込みは macOS で
   `.claude/tools/githooks/test_githooks_admission.py` の約 350 s (M1)、Linux で `.claude/tools/test_plan_memo_umbrella_check.py` の
   111.6 s (PR-a の run 47841918875)。R1 と R4 の最長の time 行で置き直す。下げる道は長い member を file で割ること (割る側の member の
   PR。受け側は §11 の slot の草稿 `#11-tools-test-admission-floor`)。interrupt の member を割る問いは、R4 の t が約 340 s を越えた時だけ
   開き直す (§10)。§10 の PM への問い 1〜5 の答えを並べる。
9. **Q17 (c2)**: §6.1 の Q17 の行の event の確かめ (scratch の driver が返った後、各 loader の pgid = PID で、その process group が全部
   居ない) が緑で、再 bind の確かめは tree に無い。`scripts/test_python_suites_member.py` の (c2) の comment が §6.1 の Q17 の行を指している。
10. **時間の規則**: §6.2 と §6.1 の pin の正しい driver の経路に経過時間の assert が無く、正しい経路の時間の上限は H (120 s) だけ。hang で
    殺す変異 (SM2・SM17・SM24・SM51) の run だけ cap = H_m (20 s) で、その kill は `hung: <待ちの名前>` の message を見る。ほかの時間の
    上限は scratch の member の自分の上限 (cap の 2 倍、§4.4) だけで、backstop (verdict を緑にも red にもしない)。経過時間に依る例外は
    猶予の中で印を書く Q19 (3)・(5)・(6) と Q22 (2) だけで、外れた時は該当の番号を名指して red。
11. **pin 自身の後始末**: scratch run を起動する sched・interrupt の pin は、scratch の member が書いた pid・pgid (`c` の孫を含む) を記録し、
    scene の run ごとに (`finally` で) 記録した group に SIGKILL を送り、各 `_launch` の後に居ない group を記録から外す (名前の pattern を
    使わない。helper は fixtures に 1 つ)。確かめ: 2 つの pin の file をそれぞれ (変異の kill を含めて) 走らせた後、記録した group が 1 つも
    存在しない (孤児の reap を H まで待つ)。
12. **pid と印の file**: この PR の scene の pid と印の file が一時名 + `os.replace` で書かれ、Q17 (c2) が `killpg(pid, 0)` の前に
    pgid = PID を assert している。
13. **止め方の形 (draft 5.0。tree で確かめる)**:
    (a) driver の module の最初 (`run ROOT` の形の時だけ) が `HELD` の計算 (`STOP_SIGNALS` = SIGINT・SIGTERM・SIGHUP・SIGQUIT のうち
    `signal.getsignal` が SIG_IGN でないもの) と、その `HELD` の `signal.pthread_sigmask(signal.SIG_BLOCK, …)` で、返り値を控えている。
    (b) driver の側 (`load` の外) の `signal.signal(` の呼び出しは `run` の冒頭の SIGCHLD の 1 つだけで、handler として渡される関数が無い。
    (c) `signal.sigpending` は scheduler の loop の先頭の 1 か所だけにあり (`& HELD` の形)、`signal.sigwait` は tree に無い。
    (d) `pthread_sigmask` を呼ぶ所は 2 つ (設定の block と `_restore_mask`)。`SIG_UNBLOCK` は driver の file に無い。
    (e) **外したものが tree に無い**: `Stops`、`attend`、`finish`、`resource` の import と `RLIMIT_CORE`、`os.kill(os.getpid()`、
    `128 +`、`interrupted (`、`stopped by signal %d`、猶予の loop の中の打ち切りの条件 — `git grep -n -E
    'Stops|attend\(|def finish|RLIMIT_CORE|os\.kill\(os\.getpid|128 \+|interrupted \(|SIG_UNBLOCK|sigwait' -- scripts/python_suites_driver.py`
    が 0 件 (対照: 同じ式に `sigpending` を足すと hit が出る)。
    (f) 止める手順を呼ぶ所は `schedule` の 1 か所で、正常な終わり・気づいた止める signal・例外のどれもそこを通る。`os.killpg` で送る
    signal は SIGINT と SIGKILL だけ。
    (g) `_restore_mask` を `preexec_fn` に渡す `Popen` は loader の起動の 1 つで、driver が `threading` を import しない。
    (h) **core を書く signal を送らない**: §6 の grep の hit が Q25 (b) の値の比較と launcher の disposition の戻しだけ。fixtures の
    launcher に `RLIMIT_CORE` が無く、interrupt の pin file に `DiagnosticReports`・`.ips` が無い。
    (i) `_launch` の終わり方は 2 つ (例外と timeout = SIGINT → 待ち → SIGKILL、`KeyboardInterrupt` = SIGTERM → 待つ) で、
    `before_signals` の印と分岐が tree に無い。
    Q19・Q22・Q25・Q26・Q29・Q34・Q35 が緑で、SM9・SM13・SM16・SM17・SM38・SM49・SM50・SM52 が殺される。
14. **終わった loader の group (PM 1645) と退役した番号**: driver は loader を止める手順の後まで reap せず (終わりは `WNOWAIT` で見る。
    止める手順の前に `Popen.poll` / `wait` / `send_signal` を呼ばない)、どの終わり方でも「起動した loader の group すべて」に止める手順を
    当ててから tmp を消す。記録した group への `killpg` は `ESRCH` と `EPERM` を無視し、猶予の終わりは `waitid` (`WNOWAIT`) で読む。
    Q26 が緑で SM24・SM51 が殺される (残した子の消滅の待ちは scene の本体で、後始末の前)。rmtree の guard・SM27・その kill の test・
    `foreign_tmp_scene` が tree に無い。G15・G16 が §6.1 の形で緑で、SM35・SM36 が殺される。
15. **実装の時に確かめる事実 (coder の確かめ。plan の問いではない)**: (a) pin の interpreter (macOS と `ubuntu-24.04`) で
    `signal.sigpending`・`signal.pthread_sigmask` が在り、`Popen` の `preexec_fn` が warning なしで使えること。(b) `git_lines` のほかに
    driver が起動する同期の helper があるか、helper が常駐の子 (fsmonitor の daemon など) を残さないこと — 残る子は `HELD` を block した
    mask を継いだまま走る。在れば、その呼び出しに常駐を止める設定を足して PR に記録する。(c) Q25 (v) の 1 つ目の run が
    `ubuntu-24.04` で緑であること (無視を継いだ signal を block しない形が Linux で要ることの確かめを兼ねる)。(d) §10 の事実の確認の
    2 件 (scout の結果を受けて)。
16. **pin の時間**: interrupt の pin は 1 本で、builder (`q19_scene`・`q22_scene`) と scratch の member の text はその file の中に 1 つあり、
    fixtures に複製が無い。fixtures と interrupt の pin file の行数を PR に記録する (§7 の見込み: 約 710〜720 行と約 500〜560 行)。R1 と
    R4 の time 行で interrupt と sched の 2 本を §8.1 の見込み (約 98 s と約 52 s) と並べて記録し、§8.3 の timeout は R4 の t から規則どおりに
    決める。猶予 (5 s) と H_m (20 s) の値はこの memo のまま。
17. **draft 5.0 の記録**: この memo の §0・§11・§14 に、要求の変更 (PM 1658 (2)・PM 1660) と覆った決定の一覧がある。種の memo
    `docs/plans/2026-12-tools-test-job-control-parity.md` が tree に無く、`scripts/python-suites.sh` と
    `scripts/test_python_suites_member.py` に job control の slot の名前が無い。

---

## §13 Coordination

相手の一覧は umbrella §6。landing の前に PR-a plan §13 の走査 command を再実行する。

新しい `test_*.py` を足す PR は、この PR の後では他の member と同時に走る。その member が固定の path に書くか、短い待ちの
上限を持つなら、その PR の `tools` job が揺れ得る (§5 行 9)。走査で見つかった PR は umbrella §6 に行を足す。
この PR の後、member が自分の group に残して待たなかった子は run の終わりに driver が止める (§5 行 6b、§4.3.1)。run の後まで
子が生き残ることに頼る member は無い (§4.5 の census は子の寿命に触れていない。在れば走査で umbrella §6 に行を足す)。

§10 の分割の問いで driver の heredoc を別の file に移すなら、python-pin PR-2 (下) の Step 1 と driver の文面の重なりも
その file に移る (draft 4.5、MIN-8)。この PR 自身は set に member を 2 本足す (21 → 23、scripts の root は 6 → 8)。helper module は足さない (draft 4.11)。`PIN_FILES` (fixtures) と header の pins の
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
  ので、driver の中断の signal は届かず、member が `KeyboardInterrupt` で自分の子を止める必要がある (§4.3 の限界 (iii) と header の member への契約。admission と
  同じ)。(2) §4.5 の要求: (a) 固定名の lock・state dir を使わない (temp の state dir であること)、(b) wall-clock の待ち (TERM →
  10 s → KILL、hold-until-told の readiness) は `tools` comment の延長した規則に従い、自分の final head で nextest と同時の run を
  1 回回す。どちらが先でも、後の PR が final head で測り直す (umbrella §6)。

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
- **Draft 5.0 (2026-12-08、plan delta 11。source = user の決定 PM 1658 (2)・PM 1660、lane driver の inventory
  `prb-stop-scope-inventory-2026-12-08.md`、基準は実装の head `51d20a48` = PR #918。designer = fable。修正ではなく要求の変更)**。
  - **要求**: run が止まる時 (正常な終わり・例外・SIGTERM / SIGINT / SIGHUP) に、深さに依らず子孫を 1 つも残さない (member が自分の
    session に移した孫を含む)。端末の意味論 (signal による死を caller に伝える、2 つ目の signal で猶予を縮める、signal の区別、Ctrl-C が
    呼び出した script を止める、job control) は要求に無い。
  - **保ったもの**: `exec`、止める signal の block と `HELD`、loader の session と `_restore_mask`、loader の `default_int_handler` と
    `doCleanups()`、SIGINT → 猶予 → SIGKILL → reap、`WNOWAIT`・`_signal_group`・`kill_loaders`、SIGCHLD の戻し、例外の経路、tmp は driver が
    block の後に作り reap の後に消す形 (§4.3)。pin Q19・Q22・Q25・Q26・Q29 (形を縮めた)、変異 18 個。
  - **外したもの**: `Stops`、`attend` の `sigwait`・順・数え、猶予の打ち切り (Q33・SM47・SM48)、`finish` の 4 段 (送り直し・`RLIMIT_CORE`・
    unblock・`128 + N`。SM28・SM37・SM39・SM42、Q30)、SIGINT を SIG_DFL にする文、中断の報告 (SM18)、例外の 2 段目、SIGQUIT の区別と crash
    report の機構 ((d1)・(d2)・(r1)・(r2)・launcher の soft。SM23・SM25)、起動の窓の主張 (Q27・SM32)、`_launch` の `before_signals` の即時の
    SIGKILL、launcher の `{SIGUSR1}` の mask、job control の限界の文・slot `#11-tools-test-job-control-parity` (PM 1658 が閉じた)・種の memo
    (削除)・umbrella §5.1 の 3 行目と §7・§8 の行。
  - **designer の決定 (lens は §4.3)**: (1) 気づき方は block + loop の先頭の保留の読み (handler が 1 度上げる形は、起動済みで追跡して
    いない loader と、途中で切れる止める手順の窓を戻す)。(2) SIGQUIT は止める signal に残す (既定の動作のままでは loader が孤児になる。
    費用は tuple の要素 1 つ)。driver が SIGQUIT で死ななくなり pin も送らないので、crash report の機構は全部外れる。(3) tmp を driver が
    作る形は保ち、起動の窓の主張と pin だけを外す (bash に戻しても消える code が無い)。(4) 止められた run は `FAIL run: stopped by a
    signal …` の 1 行と exit 1 (原因を名指す今の報告の規則。番号は書かない)。途中の block と `interrupted` の行は外す。(5) `_launch` は
    `KeyboardInterrupt` で SIGTERM を送って**待つ** (draft 4.12 の「待たない」を覆す。要求が pin の `_launch` の孫を名指すため)。
    (6) 新しい pin Q34 (例外の経路)・Q35 (`_launch`)、Q19 の `c` に自分の session の孫を足す。(7) member への契約の 1 文を header に置く
    (`finally` か `addCleanup`)。(8) loader の置き場は (S) を保つ — (G) (全 loader を 1 つの group に、PM からの比較の依頼) との比較は §4.3。
  - **覆った決定の一覧**: §11 の表 (PM 1650 (1)・(2)・(3) と条件 (b)、PM 1651、PM 1652、PM 1653 の項ごと、PM 1654・PM 1655、PM 1656、
    PM 1657。PM 1644・PM 1645 は覆らない)。draft 4.6〜4.12 の項 (下) は当時の記録で、止める経路の機構の記述は現行ではない。
  - **PM への問い 5 件** (§10): driver への SIGKILL、TaskStop と cancel の測定 (R5 の置き直し)、admission の契約への適合、caller が block
    した SIGINT、loader の置き場の (G)。
  - **数**: plan は 2305 行から縮んだ (§4.3〜§4.4、§6、§7、§8.1 の差分の経緯、§12 を書き直した)。interrupt の member の見込みは約 141 →
    約 98 s (§8.1)。R1〜R4 は実装の head で測り直す。この改訂は構造の変更なので、`/elidex-plan-review` を Step 1 から通す。
