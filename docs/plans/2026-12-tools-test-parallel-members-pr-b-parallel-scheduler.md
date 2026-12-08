# PR-b plan — tools-test: 上限 J の並列、捕獲と解放の順、中断と tmp の所有 (draft 4.10、2026-12-08)

## §0 Status

**Lane**: CI/tools。**Program**: tools-test の member 並列、umbrella
[umbrella](2026-12-tools-test-parallel-members-umbrella.md) (以下「umbrella」)。**Slice**: PR-b、umbrella §5.1 の 2 行目。
**前の slice**: [PR-a plan](2026-12-tools-test-parallel-members-pr-a-member-interpreter.md) (member ごとの interpreter、直列)。
この PR は PR-a の後に入る。

**Nature**: repo infrastructure — `scripts/python-suites.sh` (driver の `run`、bash 部の最後の行、header)、新しい pin の member 3 本
`scripts/test_python_suites_sched.py` (NEW、scheduling)・`scripts/test_python_suites_interrupt.py` (NEW、interruption の止める経路)・`scripts/test_python_suites_jobcontrol.py` (NEW、job control。draft 4.10)、既存の pin `scripts/test_python_suites_member.py` (Q14・Q17 (c2)・Q21、§6.1)、
helper `scripts/python_suites_fixtures.py` (`_launch`) と `scripts/python_suites_scenes.py` (NEW、中断の scene の builder。draft 4.10 の follow-up)、driver の file `scripts/python_suites_driver.py` (tmp を作ること、guard と自分の copy、終わり方、job control の停止)、既存の pin `scripts/test_python_suites_driver.py` (G15・G16 の置き場の移動、§6.1)、`ci.yml` の `tools` job の comment、A-iii memo (`docs/plans/2026-07-citation-hygiene-Aiii-suite-scheduler.md`) の改訂注記。`crates/**` と `_webref` の
diff は 0。gate の意味 (何が red か) の変更は §5 に列挙したものだけ。

**Status**: draft 4.10 (2026-12-08)、実装前。**draft 4.10 (PM 1653、focused re-review of `cf402092`)** は draft 4.9 の機構を保ったまま 5 つを直す: (1) 止める signal を取ったか保留にある時、driver は述語で自分を止めない (止める signal が先。中断の報告は背景 + `TOSTOP` でも端末に出る)。(2) 述語はこれから書く fd だけを読む (4 つの `attend` で stdout、stderr は最後の reap の後で stderr に書くと決まった時だけ)。(3) SIGCONT を 8 つ目の block する signal にして `attend` で読み、再開のたびに「この背景の区間で送った」の状態を戻す (背景のまま再開された driver はもう 1 度止まる。draft 4.9 の (δ) は無くなる)。(4) 述語は `(OSError, termios.error)` を握り、`os.tcgetpgrp` を先に読む。Q31 は pty が無ければ skip ではなく red。(5) pin の時間: signal を送る前に red が決まった run は猶予を待たずに片付け、interrupt の member を cohesion の seam で 2 本 (止める経路 / job control) に割る。pin は Q32、変異は SM45・SM46 を足して 33 個、pin の member は 3 本 (§6)。**同 follow-up (driver の決定、§14)**: 中断の scene の builder は fixtures ではなく helper module `scripts/python_suites_scenes.py` に置く (fixtures を 1000 行に寄せない、§4.6・§7)。起動時に無視されていた止める signal・停止 signal は block しない — 設定の文 1a が disposition を先に読み、block する集合 `HELD` を 1 度計算する (Linux は block した SIG_IGN の signal を保留にするので、「block しても保留にならない」に依らない形にした。SIGCONT は除かない、§4.3)。PM 1650〜PM 1652 の決定のうち覆るのは draft 4.9 の (δ) (「1 度止まった後の `bg` は書いてよい」) だけ。以下は draft 4.9 の記録: **draft 4.9 (PM 1652 の form P と、focused review of `4145d349` の MIN 7 つ)** は draft 4.8 の機構 (block して `attend` で読む) を保ったまま、`stty tostop` の下の背景の driver を止める: `attend` が述語「背景にいて (`os.tcgetpgrp(fd) != os.getpgrp()`)、端末の `TOSTOP` が立っている」を読み、真なら driver が自分の group に SIGTTOU を送って保留にし、今ある job control の応じ方 (loader の group に SIGSTOP → unblock で止まる → block → SIGCONT) を通る。送るのは背景の区間につき 1 回 (状態を書くのは `attend` だけ)。`attend` を呼ぶ所は 4 つ: 2 つの loop の先頭と、loader の居ない静止点 2 つ (最初の出力の直前、最後の reap の直後)。draft 4.8 の「変わる振る舞い」(背景の出力が止まらずに出る) は、名指した 3 つの残りに狭まる (§4.3 の限界 (iv))。pin は Q28 の stage (iii) と Q31、変異は SM40〜SM44 を足して 31 個 (§6)。PM 1650・PM 1651 の決定は変えない。以下は draft 4.8 の記録: **draft 4.8 (PM 1651)** は signal の扱いを 1 つの機構に作り直した: driver は 7 つの signal (止める 4 つと job control の停止 3 つ) を起動の最初に block し、handler を 1 つも入れず、保留を main の流れの 1 か所 (`attend`) で読んで応じる。draft 4.7 までの「handler の中で応じる + 記録だけの区間の flag + 終わり方の disposition の戻し」と、`pthread_sigmask` を 2 つ目の機構として棄却した記述を覆す (§4.3、§14)。PM 1650 の振る舞いの決定 (最初の止める signal での死と `128 + N` の fallback、job control の転送、tmp は signal を押さえた後に driver が作る、継いだ SIG_IGN、`WNOWAIT`、crash report 0) は変えない。変わる振る舞いは 1 つ: `stty tostop` の下の背景の driver の出力は止まらずに出る (draft 4.9 が狭めた、§4.3 の限界 (iv))。pin は Q29・Q30、変異は SM38・SM39 を足して 26 個 (draft 4.9 で 31 個、§6)。以下は draft 4.7 までの記録:focused re-review 4 (IMP-A: 終わり方の 4 段 — core を切り、止める signal を SIG_DFL に戻してから決める — ほか MIN-a〜c) を §4.3・§6・§12 に入れた (§14)。draft 4.7 は draft 4.6 の焦点を絞った再 review の指摘 (IMP-1、MIN-1〜8) を入れた:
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
| none (this memo) §4.3 | 中断と tmp の所有 | `exec` / `exec` の前の失敗 / 起動の窓 (signal の block の前、tmp はまだ無い) / tmp を作る (block の後) と guard・自分の copy の失敗 / SIGINT・SIGTERM・SIGHUP・SIGQUIT / 継いだ SIG_IGN / 猶予後の SIGKILL / 2 つ目の signal / 終わった・走っていた・始まっていない member / 終わった loader の group (§4.3.1) / tmp の削除 (正常・red・中断・例外・copy の失敗) / 最初の止める signal での死 (返った時の `128 + N`) / SIGTSTP・SIGTTIN・SIGTTOU (走っている間・猶予の間・最後の reap の後) と SIGCONT (読むだけ: 再開のたびに状態を戻す) / 背景 + `TOSTOP` (書く fd ごと、止める signal が先、orphaned の group) / SIGKILL・SIGSTOP (stated) | bash 部の `trap` と最後の行、driver の `run` | ✓ driver の終わり方 5 種、止める signal 4 種と job control の停止 3 種と SIGCONT | no |
| none (this memo) §4.4 | 入れ子 | scratch driver の J / fan-out の上限 / `_launch` の中断経路 / scratch の loader の後始末 (scene の run ごと) と来ない待ちの上限 | `python_suites_fixtures._launch` | ✓ scratch の driver を起動する pin member (PR-a の後で 3 本: driver・regime・member、この PR で sched・interrupt・jobcontrol が加わり 6 本) | no |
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
  (PM 1650)、loader が全部 reap された後に消える。driver が job control の停止 signal (SIGTSTP・SIGTTIN・SIGTTOU) で止まっている間、
  reap していない loader の group も止まっている (PM 1650)。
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
| J5 × J6 | 中断の猶予 (SIGINT から SIGKILL まで) は driver が決めた値 (driver-defined)。負荷で猶予内に止まらない member は SIGKILL で止まる。猶予は driver が止まっていた時間 (job control の停止) を数えない (PM 1650、§4.3) |
| J5 × J7 | 中断の入口 (`exec` の後は driver の PID の 1 つ)、signal 4 種 (継いだ SIG_IGN は除く)、止める group の範囲、tmp を作る時と消す順、終わり方 (最初の止める signal での死)、job control の停止 3 種と SIGCONT を header の INTERRUPTION に書き、Q19・Q22・Q25・Q26・Q27・Q28・Q32 が結ぶ |
| J5 × J8 | CI の job timeout や cancel は外側の中断で、driver が block して読む signal (§4.3 の 8 つ) で届けば、終わった member の block と走っていた member の途中の block が log に残る。driver はその signal で死ぬので、step の結果は signal による終わりとして runner に見える (R5 で読む、§10) |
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
- **上書き**: 環境変数 `PYSUITES_JOBS`。値は `^[1-9][0-9]*$` だけを受け付け、それ以外 (空・0・負・数字以外・前後の空白) は
  member を 1 つも走らせる前に `FAIL jobs: PYSUITES_JOBS=<repr> is not a positive decimal integer` で red。黙って既定に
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
#    PYSUITES_JOBS when set (a positive decimal integer, else the run fails naming
#    it), otherwise half the CPUs this process may use (at least 1); never more than
#    the set. PYSUITES_JOBS is the driver's alone: no loader sees it. A member's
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
- **signal の機構は 1 つ: block して、main の流れの 1 か所で読む (draft 4.8、PM 1651。draft 4.10 で SIGCONT を足して 8 つ、PM 1653).** driver が関わる signal は 8 つ — 止める
  signal の SIGINT・SIGTERM・SIGHUP・SIGQUIT (`STOP_SIGNALS`、PM 1644)、job control の停止の SIGTSTP・SIGTTIN・SIGTTOU
  (`JOB_SIGNALS`、PM 1650 (2))、再開を知らせる SIGCONT (PM 1653)。driver が block する集合 `HELD` は、2 つの定数のうち起動時に SIG_IGN を継いでいないものと SIGCONT の和で (下の「設定」の文 1a、draft 4.10 の follow-up)、無視を継いだものが無ければ 8 つすべて。この memo の「8 つを block」は `HELD` を指す。driver は `HELD` を起動の最初に
  `signal.pthread_sigmask` で block し、**Python の handler を 1 つも入れない**。block された signal は kernel の保留の集合に
  残り、driver はそれを main の流れの 1 つの関数 (`attend`、下) で読んで、その場で応じる。signal が driver の制御の流れに割り込む
  所は無い。**SIGCONT は応じる signal ではなく、読むだけの signal**: 止まっている process は SIGCONT が生成された時に再開し、それは
  block にも disposition にも依らない (POSIX の signal の生成の規則)。block するのは、再開の後に「再開された」が保留として残るように
  するためで (probe (G1))、`attend` はそれを読んで「この背景の区間で送った」の状態を戻す (下の「端末への書き込み」の「SIGCONT の読み」)。
  block する signal の役割は 3 つ (止める・job control の停止・再開の知らせ) で、どれも同じ block・同じ保留の読み・同じ `attend` を通る。
  draft 4.7 までの形 (handler の中で応じる + 起動と reap の区間は記録だけの flag + 終わり方は disposition の戻し) は
  すべてこの 1 つに置き換える (§14 の Draft 4.8 に覆したものの一覧)。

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
  **端末と job control の停止の probe (draft 4.9。focused review of `4145d349` の reviewer の `tty_probe.py` を designer が再実行し、
  (E5)〜(E7) を足した。macOS、Python 3.15.2、pty、同時に 2 process、送ったのは SIGTSTP・SIGTTOU・SIGCONT・SIGKILL と SIGUSR1・SIGUSR2
  だけ)**: (E1) SIGTTOU を block した背景の process の `stty tostop` の下の書き込みは通り、保留は生まれない。(E2) 背景から
  `os.tcgetpgrp` と `termios.tcgetattr` を読んでも signal は生まれない (保留は空のまま)。(E3) 保留の SIGTTOU (kill で送ったもの・
  自分で送ったもの) と保留の SIGTSTP は、unblock で既定の動作として届き、process は `pthread_sigmask` の中で止まり、SIGCONT で返る
  (draft 4.8 が「probe していない」と書いた規則)。(E4) block していない背景の書き込みは SIGTTOU で止まる (PR-a の後の形)。(E5) 述語
  (下の「端末への書き込み」) は {背景, 前景} × {`TOSTOP` あり, なし} の 4 通りで「背景かつあり」の時だけ真で、どの読みも保留を
  生まない。pipe の fd では `os.tcgetpgrp` が `ENOTTY` で、述語は偽。(E6) block したまま `os.killpg(os.getpgrp(), signal.SIGTTOU)` を
  呼ぶと自分に保留になり、unblock で止まる。親の `os.waitid(…, WSTOPPED | WEXITED | WNOWAIT)` は `si_code` = `CLD_STOPPED`、
  `si_status` = 22 (SIGTTOU) を返す。(E7) block した 2 つの signal (SIGUSR1 = 30、SIGUSR2 = 31) を両方保留にして同時に unblock
  すると、送った順に依らず番号の小さい方で死ぬ (−30)。
  **SIGCONT と orphaned の group の probe (draft 4.10。focused re-review of `cf402092` の reviewer の `probe49.py` を designer が再実行し、
  (G4)〜(G6) を足した。macOS、Python 3.15.2、同時に 2 process、送ったのは SIGTTOU・SIGCONT・SIGKILL だけ)**: (G1) SIGCONT を block した
  process が SIGTTOU で止まり、SIGCONT で再開すると、SIGCONT は保留に残る (再開は block に依らず起きる)。(G2) 走っている process に
  送った SIGCONT も保留に残る。(G3) 停止 signal の生成は保留の SIGCONT を捨てる (SIGCONT が保留の時に自分の group へ SIGTTOU を送ると、
  保留は SIGTTOU だけになる)。(G4) 走っている process が保留の SIGCONT を unblock → block すると、保留は空になり、ほかには何も起きない
  (2 回送っても保留は 1 つ)。(G5) SIGCONT は SIG_IGN でも、block していれば保留になり、止まって再開した後も保留に残る — (A3) は
  SIGCONT には当たらない。(G6) orphaned の group (自分の session の leader) では、自分の group に送った SIGTTOU は保留になり、unblock
  すると止まらずに消える (`pthread_sigmask` は返り、親の `waitid` に停止は現れない)。その group でも停止 signal の生成は保留の SIGCONT を
  捨てる。(G7) 親の `os.waitid(…, WSTOPPED | WNOHANG)` は 1 つの停止を 1 度だけ報告する。(G8) `termios.error` は `OSError` の subclass
  ではない (MRO は `error` → `Exception`)。**probe していないもの**: Linux での (E1)〜(E7) と (G1)〜(G7) (§12 の 19 が実装の最初に
  確かめる)、Linux での (A3) (同 19 の (f)。設計は (A3) に依らなくなった: 下の「継いだ SIG_IGN の規則」)、制御端末でない端末の fd への `os.tcgetpgrp` (規則では `ENOTTY`)。

- **設定 — driver の最初の 3 文 (`run` の時だけ。loader (`load`) は走らせない。draft 4.10 の follow-up で 1a を足した)**:
  - 1a. `HELD = frozenset(s for s in (*STOP_SIGNALS, *JOB_SIGNALS) if signal.getsignal(s) is not signal.SIG_IGN) | {signal.SIGCONT}` —
     module の最初 (`signal`・`sys` 以外の import より前。2 つの定数の定義の直後)。**先に disposition を読む**: 止める signal 4 つと
     停止 signal 3 つのうち、起動時に SIG_IGN を継いでいないものだけを集め、SIGCONT は disposition に依らず入れる (下の「SIGCONT は
     除かない」)。`HELD` は 1 度だけ計算し、以後変えない。driver の側で `signal.getsignal` を呼ぶのはこの 1 文だけ。
  - 1b. `INHERITED_MASK = signal.pthread_sigmask(signal.SIG_BLOCK, HELD)` — 1a の直後。`HELD` を block し、返り値 (driver が継いだ
     mask) を控える。**この memo の「文 1」「block の文」は 1b を指し**、「文 1 より前」は 1a を含む (1a は読むだけで、何も作らない)。
     「8 つを block する」と書いた所は `HELD` を block する意味で、無視を継いだ signal が無ければ 8 つすべて。**1a と 1b が走る条件は
     argv の形だけ (draft 4.9、MIN-6)**:
     argv が `run ROOT` の形ちょうどの時 (`sys.argv` を読むだけで決まる)。それ以外 (`load`、未知の mode、引数の数が合わない `run`)
     では block しない — usage の誤りは block より前に決まる (下の「4 段を通らない終わり方」)。
  - 2. `if signal.SIGINT in HELD: signal.signal(signal.SIGINT, signal.SIG_DFL)` — CPython が起動時に
     入れた `default_int_handler` を外す。条件は 1a の結果を読む (disposition を 2 度読まない)。**driver の一生で、8 つの disposition を
     変えるのはこの 1 文だけ**で、block の下で走る。以後 driver の中で `KeyboardInterrupt` は起きない。

  **順は「disposition を読む (1a) → 計算した集合を block する (1b)」**。1a と 1b の間に disposition は変わらない (変えるのは driver
  自身だけで、thread は無い)。間に届いた signal は起動の窓 (下) の中の出来事。逆の順 (8 つを block してから無視のものを unblock する) は
  採らない: block している間に Linux では保留が生まれ得る (下)。

  **継いだ SIG_IGN の規則 (PM 1644) は構造で成り立つ — 起動時に無視されていた signal は block しない (draft 4.10 の follow-up、driver の
  決定 2)**: 起動時に SIG_IGN だった止める signal・停止 signal は `HELD` に入らない (1a)。**block されず、保留にならず、無視のまま** —
  無視されていて block されていない signal は kernel が生成の時に捨てる (POSIX の signal の生成の規則で、macOS でも Linux でも同じ)。
  `attend` に現れないので driver は扱わない (caller が無視を選んだ: `nohup` の SIGHUP、非対話の shell の background job の SIGINT・
  SIGQUIT)。loader と member の子は disposition を `exec` をまたいで継ぐ (B4) ので、**loader の中でも無視のまま**で、run の全体が同じに
  振る舞う。driver は SIG_IGN の disposition に触れない (文 2 の条件は `HELD` を読む)。**`HELD` は 1 度計算した 1 つの集合で、保留の
  読み・`sigwait`・unblock・block が使う集合はこれだけ**: `attend` と応じ方の保留の読みは `signal.sigpending() & HELD`、止める signal は
  `STOP_SIGNALS` の順でその中にあるもの、応じ方の unblock と block は `JOB_HELD` (= `HELD & frozenset(JOB_SIGNALS)`、文 2 の後に 1 度
  計算する)、終わり方の段 3 は N か `HELD`。signal ごとの条件は 1a の 1 か所だけで、ほかに無い。
  - **覆したもの (draft 4.8〜4.10 の「8 つを無条件に block する」)**: その形は probe (A3) (macOS: SIG_IGN の signal は block していても
    保留にならない) に依っていた。**Linux は、block されている signal を disposition が SIG_IGN でも保留にする** (kernel の
    `sig_ignored()` は block された signal を無視と数えない — unblock までに disposition が変わり得るため。driver が渡した事実で、
    designer は測っていない。§12 の 19 の (f) が実装の最初に記録する)。無条件の block では、`nohup` の下の SIGHUP や非対話の shell の
    background job の SIGINT が Linux で driver の保留に現れ、`attend` が止める signal として取る (PM 1644 に反する)。block しなければ、
    2 つの platform に同じ規則が当たる。(A3) は設計の前提から外れ、probe の記録として残る。
  - **継いだ mask と継いだ無視が重なる時**: 起動時に既に block されていて、かつ SIG_IGN の signal は `HELD` に無く、driver は unblock も
    しない (mask は継いだまま)。Linux ではそれが保留に現れ得るので、保留の読みを `HELD` と交わす — `HELD` に無い保留は見ない。
  - **SIGCONT は除かない (無視を継いでいても `HELD` に入れる。決まった段は仕様)**: lens —
    *仕様* (POSIX の signal の生成と端末の access control) → 除かない。SIGCONT の生成による再開は disposition に依らず、走っている
    process への SIGCONT は SIG_DFL でも SIG_IGN でも何も起こさない。止める 4 つと停止の 3 つは既定の動作が終了・停止なので「無視」が
    caller の選びになるが、SIGCONT の無視には driver が尊重すべき選びが無い。背景の group の書き込みが再開のたびに止まることも
    disposition に依らない。*One issue, one way* → 除かない。除くと、SIGCONT を無視して起動された driver だけ、状態「この背景の区間で
    送った」を戻す合図が無くなる — 応じ方の unblock からの戻りは「止まって再開された」と「保留の停止 signal が捨てられた」(orphaned の
    group、(G6)) を区別しないので代わりにできず、その caller の下でだけ draft 4.9 の (δ) (再開の後は止まらずに書く) に戻る。
    *PM 1644 の規則* → どちらでも保たれる (規則は driver が応じる signal のもので、SIGCONT は読むだけ)。全行が「除かない」。
    棄却: 除く。block した SIG_IGN の SIGCONT は macOS で保留になり (probe (G5))、Linux でも上の kernel の規則で保留になる (§12 の 19 の
    (d) が確かめる) ので、読み方は 1 つ。`_settle` の unblock → block で取ると、無視として捨てられて保留が空になる。loader には継いだ
    mask と disposition をそのまま渡すので、loader の中の SIGCONT は caller が渡したまま。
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
  job control の停止は窓の中では既定の動作 (driver だけが止まる。loader は無い) で、再開すると続きを走る。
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
  - fork から `_restore_mask` までの子は `HELD` を block している。その間に driver の group に届いた signal (端末の Ctrl-C は group に
    届き、fork した子はまだその一員であり得る) は子の中で保留になり、戻した時に子の disposition (`HELD` の止める signal・停止 signal は SIG_DFL) で
    届く: 止める signal なら子は `exec` の前に死に、driver は同じ signal を自分でも受けているので止める手順に入る (その loader は
    結果の無い loader として報告される)。残るものは無い。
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
- **`attend` — signal を読んで応じる 1 か所 (draft 4.8。draft 4.9 で呼ぶ所を 4 つにし、述語を足した。draft 4.10 で書く fd を引数にし、
  SIGCONT の読みと「止める signal が先」を足した、PM 1653).** `attend(loaders, fds)` は 1 つの関数で、下の 1〜4 の順に走る。`fds` は、
  呼んだ所が次の `attend` までに書く fd の組 (下の「書く fd」)。**呼ぶ所は 4 つ** (draft 4.9、PM 1652):
  - (L1) scheduler の loop の毎回の先頭、(L2) 猶予の loop の毎回の先頭 — どちらも 1 回呼び、その後に 50 ms の `time.sleep(POLL)`。
    **1 周の形**: `attend` → 待ち → loader の終わりの観測と解放 → 空いた枠への起動。`attend` は 1 周に 1 回、先頭だけにある。起動した
    loader の終わりを driver が見るのは次の周より後なので、ある loader の起動と、その終わりで空いた枠への次の loader の起動の間には、
    `attend` が必ず 1 回ある (Q28 (iii) と Q32 がこの形に依る)。
  - (S1) **最初の出力の直前**: `run` が set を導き終え、最初の行 (set の行) を書く前。loader はまだ無いので `attend([], fds)`。
  - (S2) **最後の reap の直後**: 終わり方のすべてが通る片付けの中で、全 loader を reap した後、その終わり方の出力 (中断の報告、
    `GREEN` / `RED` と wall の行、S1 より前に決まった失敗の `FAIL` 行、例外の traceback) を書く前。reap していない loader は無いので
    `attend([], fds)`。

  S1 と S2 は loader の居ない静止点で、loop の外の書き込みを述語 (下の「端末への書き込み」) で覆うためにある: driver が stdout・
  stderr に書く文は、どれも 4 つのうちのどれかの `attend` の後、次の `attend` (または終わり方の 4 段) までの間にある。S1 より前に
  書く文は無い — S1 より前に決まった失敗 (guard・自分の copy の失敗、set の導出の失敗) の行は、片付けの S2 の後に書く。ほかの所
  (loader の起動、終わりの観測、解放、止める手順の SIGINT・SIGKILL・reap、報告、tmp の削除) は `attend` を呼ばない — その間に届いた
  signal は保留のまま次の `attend` か終わり方の段 3 を待つ。S2 は全 loader の reap の後なので、「reap した PID の group に送らない」
  (§4.3.1) は引数が空であることで成り立つ (S1・S2 の応じ方は driver だけを止める)。

  **書く fd (draft 4.10、IMP-B、PM 1653)** — 述語が読むのは、その `attend` の後に driver が書く fd だけ:

  | 呼ぶ所 | `fds` | その間に driver が書くもの |
  |---|---|---|
  | L1・L2・S1 | stdout | set の行、jobs 行、解放する member の block と verdict・time の行。driver はこの間 stderr に書かない (loader の stderr は捕獲されて block の中、§4.2) |
  | S2 | stdout。その終わり方が stderr に書くと決まっている時だけ stderr も | stdout: 報告、`GREEN` / `RED`、wall の行。stderr: guard・自分の copy の失敗の `FAIL` 行と、例外の traceback — その終わり方かどうかは S2 の時点で決まっている |

  1. `pend = signal.sigpending() & HELD` — 保留の集合を 1 度読む (`HELD` と交わす: 継いだ mask の下で保留になっている、`HELD` に無い signal は見ない)。
  2. **止める signal**: `STOP_SIGNALS` の順 (SIGINT・SIGTERM・SIGHUP・SIGQUIT) に、`pend` にあるものを `signal.sigwait({s})` で 1 つ
     ずつ取る (保留を消す。消さないと同じ番号の 2 つ目が見えない)。取ったものを数え、最初の 1 つを「最初の止める signal」N として
     控える。`sigwait` が待たされることは無い: 保留の止める signal が消えるのは、届く (block しているので無い)・ほかの thread が
     取る (thread は無い)・disposition が SIG_IGN になる (driver は変えない) のどれかだけ。
  3. **SIGCONT**: `pend` に SIGCONT があれば取り (`signal.pthread_sigmask(signal.SIG_UNBLOCK, {signal.SIGCONT})` と、続く
     `signal.pthread_sigmask(signal.SIG_BLOCK, {signal.SIGCONT})` の 2 文。走っている process に届く SIGCONT の既定の動作は何もしない、
     probe (G4))、状態「この背景の区間で送った」を偽に戻す (下の「SIGCONT の読み」)。**SIGCONT は `sigwait` で取らない**: 保留の SIGCONT は
     停止 signal が生成されると kernel が捨てるので (probe (G3))、`sigpending` と `sigwait` の間に Ctrl-Z が来ると `sigwait` が次の SIGCONT
     まで返らない。
  4. **job control の停止**: 止める signal を取っておらず (N が無い)、`pend` にも止める signal が無い時だけ、`_pend_tostop(fds)` を 1 回
     呼ぶ (下の「端末への書き込み」: `fds` のどれかで述語が真で、状態が偽なら、自分の group に SIGTTOU を送って保留にする)。
     そのうえで `JOB_HELD` のどれかが保留 (`pend` にあったもの、またはいま自分で保留にしたもの — `signal.sigpending() & HELD` を読み直す)
     なら、下の「応じ方」を 1 回走らせる。**3 と 4 は 1 つの関数 `_settle(pend, fds)`** で、呼ぶのはここと応じ方の 4 の 2 か所。**順は
     固定: 保留の読み → SIGCONT で状態を戻す → (止める signal が無ければ) 述語**。SIGCONT を述語より先に読むのは、述語が状態を見るため
     (逆の順では、再開された driver が古い状態のまま述語を通り過ぎ、1 周ぶん書いてから次の `attend` で止まる) と、`_pend_tostop` が
     送る SIGTTOU が保留の SIGCONT を捨てるため (G3。先に読んでおかないと「再開された」が読まれないまま消える)。**止める signal が先
     (draft 4.10、IMP-A、PM 1653 (a))**: 止める signal が届いた run では、driver は述語で自分を止めない (下の「止める signal が先」)。
     外から来た停止 signal には、止める signal の後でもこれまでどおり応じる (Q28 (ii))。**job control の停止は
     `sigwait` で取らない**: 保留の停止 signal は SIGCONT が届くと kernel が捨てるので (POSIX の signal の生成の規則)、`sigpending` と
     `sigwait` の間に SIGCONT が来ると `sigwait` が次の停止 signal まで返らない。保留は、応じ方の中で既定の動作として届かせて消す。
  `attend` は止まっていた時間を返す (止まっていなければ 0)。状態 (N と数、「この背景の区間で送った」) は plain な属性で、書くのは
  `attend` と、それだけが呼ぶ `_settle`・`_pend_tostop` だけ、読むのは loop と終わり方だけ — どれも同じ 1 つの流れの中。
- **driver が止める signal を取ったら** (scheduler の loop が `attend` の後に N を見る): 新しい loader を起動しない → 起動した
  loader の group すべて (生きているもの・終わったもの、§4.3.1) に SIGINT → 猶予 (生きている loader が全部終わるか 5 s、
  driver-defined) の後、全 group に SIGKILL → 全 loader を reap → `attend([], fds)` (S2) → 報告 (終わった member の block を順に解放。走っていた member は
  途中の block の後に `FAIL <m>: interrupted (still running)`、始まっていない member は `FAIL <m>: interrupted (not started)`。
  どれも (root, member) の順) → `RED` → tmp を消す → **最初の止める signal で自分を終わらせる** (次の bullet、PM 1650 (1))。SIGINT を
  先に送るのは、member の中の後始末 (pin の `_launch` が scratch driver を止める経路、admission の `killpg`) を走らせるため。猶予の
  loop も毎回 `attend` を呼び、取った止める signal の数が増えたら、残りの猶予を待たずに SIGKILL に進む。driver を終わらせるのは
  **最初に取った**止める signal (2 つ目は猶予を打ち切るだけ)。
  **非主張 (保留は集合)**: 1 回の `attend` (50 ms の 1 周) の間に届いた同じ番号の signal は 1 つに畳まれ (A1。Ctrl-C を 50 ms の
  中で 2 回押しても猶予は打ち切られない。次の 1 回で打ち切る)、同じ 1 周の中に違う番号の止める signal が 2 つ届いた時、どちらが
  先かは見えないので `STOP_SIGNALS` の順で先のものを N にする。
- **終わり方 — 最初の止める signal での死 (PM 1650 (1)。draft 4.8 で段を置き直した).** 止める手順・報告・tmp の削除の後、driver は
  stdout と stderr を flush し (best-effort、下の「4 段を通らない終わり方」)、**終わり方の 4 段**を走らせる。4 段は終わり方のすべて (GREEN の 0、RED の 1、guard・自分の copy の
  失敗の 1、例外、中断) が通る 1 つの規則で、順は固定。disposition は触らない (止める signal は、継いだ SIG_IGN でなければ始めから
  SIG_DFL):
  1. `RLIMIT_CORE` の soft の上限を 0 にする — signal に依らず毎回 (この後の死がどの signal でも core file を残さない)。
  2. N があれば自分に N を送る (`os.kill(os.getpid(), N)`、**送り直しの 1 文**)。N は block されているので保留になる。
  3. unblock する: N があれば `signal.pthread_sigmask(signal.SIG_UNBLOCK, {N})` — N だけ。保留の N が既定の動作で届き、driver は
     この呼び出しから返らずに N で死ぬ (C1)。caller には「signal N による終わり」が見える (shell の `$?` は 128 + N、`Popen` の
     returncode は −N)。返った時だけ `128 + N` で exit する (fallback、PM 1650 (1))。N が無ければ
     `signal.pthread_sigmask(signal.SIG_UNBLOCK, HELD)` — `HELD` のすべて (保留の SIGCONT は何も起こさずに消える、G4)。`attend` に読まれないまま保留だった止める signal があれば、
     driver はここでその signal で死ぬ (C2)。保留の job control の停止があれば driver だけが止まり (loader はもう無い)、再開で続く。
  4. 原因ごとの終わり方: GREEN の exit 0、RED と copy の失敗の exit 1、例外の exit 1 (下)。
  **終わり方が決まった後の止める signal (focused re-review 4 の IMP-A の窓) は構造で無い**: 止める signal は、段 3 より前に届けば
  保留で、段 3 の unblock が届かせる。段 3 の後に届けば block されていないので既定の動作で driver を終わらせる。「記録だけされて、
  run は exit 0 / 1 で普通に終わり、呼び出した script が続く」状態が在り得る所が無い — 記録という状態そのものが無い (Q30・SM39 が
  pin する)。core file は段 1 が先なので作られない。**「最初の止める signal」も窓を持たない**: N がある時に unblock するのは N だけ
  なので、N を取った後に届いた別の止める signal は保留のまま残り、driver は必ず N で死ぬ (draft 4.7 の「段 2 と送り直しの間に来た
  2 つ目の signal で死ぬ」非主張は無くなる)。
  **tree の形 (draft 4.9 で書き直した)**: driver が自分に届く signal を送る文は 2 つで、形が違う。(1) **送り直し**
  `os.kill(os.getpid(), N)` — 自分の PID に、止める signal を。tree に `os.kill(os.getpid()` はちょうど 1 回現れ、§6 の差し替え (d2) の
  find はこの文。driver の `os.kill(` の呼び出しはこれだけ (loader には `os.killpg` で送る)。(2) **`_pend_tostop` の 1 文**
  `os.killpg(os.getpgrp(), signal.SIGTTOU)` — 自分の group に、SIGTTOU だけを (下の「端末への書き込み」)。tree に
  `os.killpg(os.getpgrp()` はちょうど 1 回現れる。2 つは呼ぶ関数も相手の式も違うので、(d2) の find は (2) に一致しない。応じ方は
  自分に送らない (保留を届かせるだけ)。終わり方に signal ごとの分岐は無い。SM28 と経路 (i)〜(iii) が送り直しそのものを走らせ、経路 (iv)
  は差し替えで見る (§6)。
  **4 段を通らない終わり方 (draft 4.9、MIN-6)** — 次の 3 つだけ: (1) **usage の誤り**: argv が `run ROOT` の形でない起動は、設定の
  文 1 より前に決まり、今の usage の `FAIL` 行と exit で終わる。signal は block されず既定のままで、作ったものは無い (loader の
  `load` は driver ではない)。(2) 文 1 より前の死 (上の「起動の窓」)。(3) SIGKILL (限界 (ii))。**最後の flush は best-effort**: 4 段の
  前の stdout・stderr の flush は `OSError` を握って進む (読み手が閉じた pipe の `BrokenPipeError` — `python-suites.sh | head`)。flush の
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
- **job control の停止 — SIGTSTP・SIGTTIN・SIGTTOU (PM 1650 (2)。draft 4.8 で同じ 1 つの機構に).** loader が自分の session に
  移ったので、端末の Ctrl-Z (foreground の group への SIGTSTP) と、背景の job への SIGTTIN・SIGTTOU は、driver の group にだけ届く。
  loader は制御端末を持たない自分の session にいるので、端末からこの 3 つを受けることは無い。PR-a の後は bash・driver・loader が
  同じ group で一緒に止まっていたので、driver だけが止まり loader が走り続けるのは PR-a に無かった後退で、PM 1644 (SIGQUIT) と同じ
  読みで限界にせず直す。3 つは 1 つの集合 (`JOB_SIGNALS`) で、止める signal と同じ block・同じ `attend` を通る。
  - **応じ方** (`attend` の 4。plain な文の列で、間に `attend` も reap も無い。draft 4.10 で 4 を `_settle` にした):
    1. reap していない各 loader の group (終わった loader の group を含む、§4.3.1) に SIGSTOP。
    2. `t0 = time.monotonic()`、`signal.pthread_sigmask(signal.SIG_UNBLOCK, JOB_HELD)` — 保留の停止 signal が既定の動作で届き、
       driver はこの呼び出しの中で止まる。SIGCONT で再開すると呼び出しが返る。SIGCONT は block したままなので、再開の後も保留に残る
       (probe (G1))。
    3. `signal.pthread_sigmask(signal.SIG_BLOCK, JOB_HELD)`、止まっていた時間 (`time.monotonic() - t0`) を返り値に足す。
    4. **再開の直後の読み直し (draft 4.9、PM 1652。draft 4.10 で順を決めた、PM 1653)**: 保留を読み直し (`signal.sigpending() & HELD`)、
       `attend` の 3・4 と同じ `_settle` を走らせる — 保留の SIGCONT があれば取って状態を戻す → 止める signal を取っておらず保留にも
       無い時だけ `_pend_tostop(fds)` → `JOB_HELD` のどれかが保留なら 2 に戻る (loader は止まったまま)。Ctrl-Z で止まった driver を
       `bg` で背景に再開した時、述語はここで初めて真になる — driver は loader を再開せず、何も書かずに、もう 1 度 (SIGTTOU で) 止まる。
       SIGTTOU で止まった driver を `bg` で背景のまま再開した時も同じ: SIGCONT が状態を戻すので、もう 1 度止まる (draft 4.9 では
       止まらなかった)。止める signal が保留にある再開 (`kill %1`、端末を閉じた時) では述語を読まず、5 に進む。
    5. 同じ各 group に SIGCONT。

    応じ方そのものは driver に signal を送らない (保留を届かせるだけ。保留にするのは外からの signal か `_pend_tostop` の 1 文)。
    caller (shell) には「その signal で止まった」が見える。
  - **「driver が止まっている間、reap していない loader の group も止まっている」(J5) は文の順で成り立つ**: driver が job control の
    停止で止まり得るのは 2 の unblock から 3 の block までの間だけで、それは 1 の SIGSTOP の後・5 の SIGCONT の前。2 と 3 の間に
    もう 1 度停止 signal が届けば driver はもう 1 度止まる (loader は止まったまま)。3 の後・4 の読みまでに届いたものは 4 が 2 に
    戻して応じ (loader は止まったまま)、4 の後に届いたものは保留で、次の `attend` がもう 1 回応じる (その間 driver は止まって
    いない)。draft 4.7 の「handler の入れ直しと SIGCONT の順」「応じている間の記録」「記録の読み方」「handler が呼ぶもの」の規則は、
    守る対象 (handler と記録) が無くなったので無い。
  - **SIGCONT が先に来た時**: 保留の停止 signal は SIGCONT で捨てられる。1 の後・2 の前に SIGCONT が来れば、2 の unblock は何も
    届かせずに返り、driver は止まらない。その SIGCONT は保留に残るので 4 が読んで状態を戻し、書く fd が背景 + `TOSTOP` なら
    `_pend_tostop` がもう 1 度送って 2 に戻る (止まる)。そうでなければ 5 で loader を再開する (loader が止まっていたのは数文の間)。
  - **SIGSTOP を loader に、既定の動作を自分に**: loader の group に SIGTSTP・SIGTTIN・SIGTTOU を送っても止まらない。各 loader は
    自分の session の leader で、その group は orphaned process group であり、既定の動作が止めることになるこの 3 つを kernel は捨てる
    (POSIX XSH 2.4.3。probe P1、delta 8 の designer: macOS で `killpg(SIGTSTP)` の後も `Ss`、SIGSTOP では `Ts`。Linux は未 probe、規則は
    同じ)。member が 3 つを自分で扱う余地を残す理由も無い (member は端末を持たない)。driver 自身は受けた signal の既定の動作で
    止まる: driver の group が orphaned の時 (再開できる shell が居ない) は kernel が同じ規則で捨てるので、driver は止まらずに
    2 から返り、直ちに loader を SIGCONT で再開する (probe P3 (b) と (G6))。SIGSTOP で自分を止めると、その場合に誰も再開しない
    process が残る。`_pend_tostop` が自分で送った SIGTTOU も同じに捨てられ (G6)、述語は真のまま残り、再開が無いので SIGCONT も来ない —
    状態「この背景の区間で送った」が真のまま残るので、driver は 50 ms ごとに loader を止めては再開することをしない (Q32・SM41)。
  - **猶予は止まっていた時間を数えない**: 猶予の loop は `deadline += attend(loaders, fds)` の形で、`attend` の返り値 (止まっていた
    時間) を締め切りに足す (再開した member が後始末を 5 s 分続けられるように)。足すのも読むのも同じ loop の続きの文で、間に
    割り込むものは無い。pin しない: 区別には経過時間の assert が要る (§6 の時間の規則)。
  - **端末への書き込み (`stty tostop`) — 述語で自分を止める (draft 4.9、PM 1652 の form P。draft 4.10 で書く fd ごと・止める signal が
    先・SIGCONT の読み、PM 1653)**: SIGTTOU を block している process が
    背景から端末に書くと、kernel は signal を送らずに書き込みを通す (POSIX の端末の access control の規則。probe (E1))。よって
    **driver 自身の書き込みは SIGTTOU を生まない**: draft 4.7 が避けていた「handler の後の `write` の再試行 (PEP 475) と SIGTTOU の
    繰り返し」は起きる所が無い。draft 4.8 はここで止め、「背景の driver の出力は止まらずに出る」を限界にした。PR-a の後は group ごと
    止まっていたので、それは PR-a に無かった後退だった (focused review of `4145d349` の IMP-1)。draft 4.9 から、kernel が書き込みの時に
    見る条件を driver が `attend` で読み、同じ応じ方で止まる:
    - **述語 `_background_tostop(fd)` (draft 4.10: fd は引数、MIN-2・MIN-4)**: 1 つの fd について、`os.tcgetpgrp(fd) != os.getpgrp()`
      (その端末の前景の group が自分の group でない = 背景) かつ `termios.tcgetattr(fd)[3] & termios.TOSTOP` (`TOSTOP` が立っている)
      なら真。**評価の順は固定で、`os.tcgetpgrp` が先**: 前景なら `termios` を呼ばずに偽。端末でない fd と driver の制御端末でない
      端末は `os.tcgetpgrp` の `OSError` (`ENOTTY`) で偽になり、`termios.tcgetattr` に届かない。握る例外は `(OSError, termios.error)` の
      2 つ — `termios.error` は `OSError` の subclass ではないので (probe (G8))、`OSError` だけを握る形では `tcgetattr` の失敗が `attend`
      から例外として抜ける。読むだけで、signal を生まず (probe (E2)・(E5))、端末の設定を変える呼び出し (`tcsetattr`・`tcsetpgrp`) は
      無い。stdout を file や pipe に向けた run (CI、`> log &`、`| tee log`、pin の `_launch`) では、stdout について常に偽。
    - **どの fd を読むか (draft 4.10、IMP-B、PM 1653)**: `_pend_tostop(fds)` は、呼んだ `attend` が受けた `fds` (上の「書く fd」) の
      どれかで述語が真なら真と読む。draft 4.9 は stdout・stderr の「どちらか」を毎回読んだ。それでは `python-suites.sh > log &`
      (stdout は file、stderr は端末) の run が、緑で終わる限り端末に 1 byte も書かないのに、背景 + `TOSTOP` で止まる — PR-a の後には
      止まらなかった run で、後退だった (focused re-review of `cf402092` の IMP-B)。書く fd だけを読めば、driver が止まるのは、その fd に
      これから書く時だけになる。
    - **`_pend_tostop(fds)` — 再開が無い限り、背景の区間に 1 回**: SIGTTOU が `HELD` にあり (無視を継いだ SIGTTOU なら送らない — SIGTTOU を無視する process の背景の書き込みを端末は止めない、POSIX の
      端末の access control。送っても自分には捨てられ、同じ group のほかの process にだけ届く。draft 4.10 の follow-up)、`fds` のどれかで述語が真で、状態「この背景の区間で送った」が偽
      なら、状態を真にして `os.killpg(os.getpgrp(), signal.SIGTTOU)` を 1 回呼ぶ (block しているので保留になる、probe (E6))。どの fd でも
      偽なら状態を偽に戻す (背景の区間が終わった)。呼ぶのは `_settle` だけ (`attend` の 4 と応じ方の 4 が通る 1 か所)。状態を偽に
      戻すのは 2 つ: ここ (述語が偽) と、`_settle` が保留の SIGCONT を読んだ時。保留になった SIGTTOU は外から来た SIGTTOU と同じ 1 つの
      応じ方を通る: loader の group に SIGSTOP → unblock で driver が止まる (shell には「端末への出力で止まった」が見える) → 再開で
      block → 読み直し → SIGCONT。応じ方は 2 つ目を作らない (*One issue, one way*)。
    - **止める signal が先 (draft 4.10、IMP-A、PM 1653 (a))**: 止める signal を取った後 (N がある) と、止める signal が保留にある時、
      `_settle` は `_pend_tostop` を呼ばない。決まった段は設計原則 (この節の「止める signal は終わり方を何より先に決める」と同じ規則):
      bash の `kill %1` (SIGTERM、続けて SIGCONT) と、端末を閉じた時に kernel が送る SIGHUP + SIGCONT は、止まっている job を再開して
      終わらせるためのもので、再開した driver が述語でもう 1 度止まると、止める signal が保留のまま job が残る。draft 4.9 は応じ方の
      4 が無条件に `_pend_tostop` を呼び、下の「止まっている間の止める signal」の記述と食い違っていた (focused re-review of `cf402092` の
      IMP-A)。帰結は 1 つ: **止める signal が終わらせる run の報告は、背景 + `TOSTOP` でも止まらずに端末に出る** (限界 (iv))。条件を
      書くのは `_settle` の 1 か所 (Q28 (iii) の (t3)・SM46)。
    - **なぜ自分の group に送るか** (決まった段: 仕様 — 端末の規則): kernel は背景の書き込みに対して、書いた process の **process
      group** に SIGTTOU を送る。`os.killpg(os.getpgrp(), …)` は相手も signal も同じ: driver と同じ group の process (`python-suites.sh |
      tee log` の `tee`、driver を呼んだ `make` や script) も PR-a の後と同じに一緒に止まり、shell は job 全体を「止まった」と見る。
      自分の PID だけに送ると driver だけが止まり、job は走っているように見えたまま進まない。形が送り直しの文と違うので (上の「tree の
      形」)、(d2) の find の一意も保たれる。
    - **SIGCONT の読み (draft 4.10、PM 1653。draft 4.9 の §10 の問い (2) を採った)**: 決まった段は仕様 — POSIX の端末の access control の
      規則では、`TOSTOP` の立った端末に背景の process group の process が書くと、(SIGTTOU を block も無視もしていなければ) その度に
      group に SIGTTOU が送られる。止まって `bg` で再開された job の次の書き込みも同じに止まる。PM 1650 の読み (PR-a の後の group の
      振る舞いを限界にせず保つ) と合わせて、draft 4.9 の「1 度止まった後の `bg` を『書いてよい』と読む」(driver-defined、(δ)) を覆す:
      driver は再開されたことを保留の SIGCONT で知り、状態を戻して、書く前にもう 1 度止まる。
      - **再開された driver は、状態を戻すか、もう 1 度止まるかのどちらか**: 再開の後、SIGCONT は保留に残る (G1)。それが読まれる前に
        消えるのは、停止 signal が生成された時だけ (G3) で、その時は停止 signal が保留にあるので、応じ方が 2 に戻って driver は
        もう 1 度止まり、次の再開でまた SIGCONT が保留になる。
      - **走っている driver への SIGCONT** (`kill -CONT`) も保留になり (G2)、状態を戻す。保留は「止まっていて再開された」と「走っていて
        SIGCONT を受けた」を区別しない。driver-defined: どちらも「再開された」と読む (書く fd が背景 + `TOSTOP` の driver は、次の
        `attend` でもう 1 度止まる)。
      - **取る 2 文の間の SIGCONT**: unblock と block の間に届いた SIGCONT は既定の動作で消え、保留に残らない。その時 driver は走って
        いて、状態はその直前の保留で既に戻してあるので、読み落としても結果は変わらない。
      - **MIN-1 (focused re-review of `cf402092`: 先の停止が「区間に 1 回」を使い切る) は無くなる**: 状態は再開のたびに戻るので、
        Ctrl-Z → `bg` の読み直しや wrapper の停止で送った 1 回が、同じ背景の区間の後の書き込みの分を使い切ることが無い。
    - **なぜ状態が要るか (draft 4.10 で役割が狭まった)**: 再開された driver は SIGCONT で状態が戻るので、状態が効くのは「送ったのに
      止まらなかった」時だけ — driver の group が orphaned の時 (再開できる shell が居ない)。kernel は停止 signal を捨てるので driver は
      止まらず (G6)、述語は真のまま残り、SIGCONT も来ない。状態が無いと、driver は 50 ms ごとに loader の全 group を SIGSTOP → SIGCONT
      する。状態があるので 1 回だけ (loader が止まるのは数文の間。Q32 が pin し、SM41 が殺される)。その場合の出力は端末に出る — PR-a の
      後は、orphaned の背景の group の書き込みは止まる代わりに `EIO` で失敗していた (POSIX の同じ規則。probe していない) ので、書ける
      ようになる側の差。
    - **PR-a との差 (PM 1652 が名指すよう求めたもの。draft 4.10 で置き直した)**: (α) **書く時より前に止まる**。PR-a の後は group が
      止まるのは書き込みの時だった。driver は、書く fd が背景 + `TOSTOP` であることを最初に読んだ `attend` で止まる (長い member を
      待っていて出力が無い間でも)。止まる run の集合は広がらない: 読むのは書く fd だけで、stdout には遅くとも最後の報告を必ず書き、
      stderr は書くと決まった S2 でしか読まないので、driver が止まる run は、PR-a の後もその書き込みの時に止まっていた run (IMP-B の
      前の「どちらかの fd」の形ではこの議論が成り立たなかった)。差は止まる時刻が早まることだけで、見えるのは、その書き込みより前に
      利用者が `fg` か `stty -tostop` をしていた時。(β) **述語を読んでから書くまでの窓**: 述語を読んだ後・次の `attend` までの間に
      状態が変わると (ほかの process が `stty tostop` を立てた等)、その 1 周 (loop の中は 50 ms + 1 周の仕事、S1 の後は最初の loop
      まで、S2 の後は最後の報告と終わりまで) の出力は止まらずに端末に出て、次の `attend` が止める。(γ) **再開の直後の読み直し**:
      応じ方の 4。Ctrl-Z → `bg` も、SIGTTOU で止まった後の `bg` も窓を作らない (再開した driver は書く前にもう 1 度止まる)。
      (δ) **無くなった (draft 4.10)**: draft 4.9 の「同じ背景の区間の 2 度目は止まらない」は SIGCONT の読みで無くなり、PR-a の後と同じに
      `bg` のたびに止まる (進めるには `fg` か `stty -tostop`)。(ε) **中断の報告は止まらずに出る (draft 4.10)**: 止める signal が
      終わらせる run では driver は述語で止まらず、報告を端末に書いてからその signal で死ぬ。PR-a の後は、同じ signal が group を既定の
      動作で終わらせ、報告そのものが無かった (止まっている job への `kill %1` は再開の時に死んだ)。書くものが増える側の差で、
      止める signal を送った利用者が受け取るのは、その run の報告。
    - 外から来た SIGTTOU (driver の group のほかの process の書き込みで kernel が group に送ったもの、`kill` で送られたもの) は
      これまでどおり保留になり、`attend` が同じ応じ方で応じる (Q28 (ii))。SIGTTIN も同じ: driver は端末を読まない。
  - **time 行**: member の time 行は loader の起動から終了までの wall で、止まっていた時間を含む (driver-defined、§4.2 の要約と
    同じ扱いで verdict に入らない)。
  - **重なり** (どれも `attend` の 1 つの応じ方で決まる):
    - *起動の時* (文 1 の前): 既定の動作で driver だけが止まる。loader は無い。文 1 の後・最初の `attend` の前 (set の導出の間) に
      届いたものは保留で、最初の `attend` が応じる (reap していない loader はまだ無いので driver だけが止まる)。
    - *猶予の間*: 猶予の loop の `attend` が応じる。SIGINT を受けて後始末中の member も止まり、再開で続ける。
    - *止める手順の SIGKILL・reap の間*: `attend` を呼ばないので保留のまま。reap の直後の S2 が応じる: reap していない loader は
      もう無いので driver だけが止まり、再開で報告に進む (N があればその後 N で死ぬ)。reap した PID の group に SIGSTOP・SIGCONT を
      送る経路は無い (ID が空いているため、§4.3.1) — 応じ方は `attend` の中だけで、`attend` は reap の間に呼ばれず、S2 の引数は空。
    - *報告・tmp の削除の間* (S2 の後): 保留のまま。終わり方の段 3 が届かせる: N があれば driver は N で死に (保留の停止は消える)、
      N が無ければ driver だけが止まる (loader は全部 reap 済み)。
    - *止まっている間の止める signal*: block しているので保留。再開すると driver は応じ方の 3 (block)・4 (読み直し: 保留の SIGCONT で
      状態を戻し、止める signal が保留にあるので `_pend_tostop` は呼ばない)・5 (loader の group に SIGCONT) を終え、次の `attend` が
      止める signal を取って止める手順に入るので、SIGINT は再開した loader に届く。書く fd が背景 + `TOSTOP` でも同じで、driver は
      もう 1 度止まらない (上の「止める signal が先」。Q28 (iii) の (t3))。bash の `kill %1` は止まった job に SIGCONT も送り、端末を
      閉じた時は kernel が orphaned になった止まっている group に SIGHUP と SIGCONT を送るので、どちらも再開してから止める手順に入る。
  - **不変条件との突き合わせ** (衝突は無い):
    - `WNOWAIT` で PGID を押さえる (§4.3.1): SIGSTOP・SIGCONT は `os.killpg` で、送る相手は reap していない loader の group だけ。
      `waitid` は `WEXITED` だけを見るので、止まった loader を終わったと読まない (`WSTOPPED`・`WCONTINUED` を求めない)。
    - 止める手順の前に reap しない: `attend` (と `_settle`・`_pend_tostop`) は `killpg` と `pthread_sigmask` と `sigpending` / `sigwait` と、述語の読み
      (`os.tcgetpgrp`・`os.getpgrp`・`termios.tcgetattr`、渡された fd に対して) だけを呼び、`Popen.poll` / `wait` / `send_signal` を呼ばない。zombie だけの group への `EPERM` と `ESRCH` は今の `_signal_group` のとおり
      無視する。
    - SIGCHLD を SIG_DFL に戻す (`run` の冒頭、§4.3.1): SIGCHLD は `HELD` に無い (block しない)。loader の停止と再開は driver に
      SIGCHLD を生むが、SIG_DFL では捨てられるだけで、子の自動の reap は起きない (自動の reap は SIG_IGN の時だけ)。
    - 継いだ SIG_IGN は扱わない: 3 つにも同じ構造が当たる (上の「継いだ SIG_IGN の規則」)。無視を継いだ停止 signal は `JOB_HELD` に
      無く、block も unblock もされない。非対話の bash は background の子の
      SIGTSTP を SIG_IGN にしない (probe P5。非対話の shell が SIG_IGN にするのは SIGINT と SIGQUIT)。
- **IMP の類と新しい機構 (draft 4.8、PM 1651)** — 5 回の焦点を絞った再 review が挙げた IMP の類ごとに、構造で無くなるかどうか:

  | 類 | draft 4.7 までの形で起きた理由 | draft 4.8 | 理由 |
  |---|---|---|---|
  | (a) 入れ子の Python handler (handler の途中で別の handler が走り、flag と記録の順が崩れる) | Python の handler は任意の bytecode の境で、handler の中でも走る | **無くなる** | driver の process に Python の handler が無い。応じるのは main の流れの `attend` だけ |
  | (b) flag を下ろす文と記録を読む文の順 | 「記録だけ」の区間の終わりで、2 つの文の間に handler が走る | **無くなる** | flag も記録も無い。「まだ応じていない signal」は kernel の保留の集合で、読むのは `attend` の 1 文 |
  | (c) 終わり方が決まった後・exit の前の止める signal が記録だけされる | 終わり方の読みの後は記録を見る者が居ない | **無くなる** | 段 3 の前は保留で段 3 の unblock が届かせ、段 3 の後は既定の動作。Q30・SM39 が pin |
  | (d) CPython の `signal.signal()` が disposition の切り替えの間に届いた signal を捨てる (`Signal %i ignored due to race condition`) | handler ↔ SIG_DFL を run の間に何度も切り替えた (job control の応じ方、終わり方の段 2) | **無くなる** | 捨てられるのは「C の handler が受け、Python の handler が走る前に disposition が変わった」signal。8 つは block されていて C の handler が走らない。disposition を変えるのは設定の文 2 の 1 回だけ (probe (D): 0 / 328,367) |
  | (e) main が `killpg`・reap の途中に handler が応じる (reap 済みの PID の group に送る) | handler は reap の `waitpid` と集合から外す文の間にも走る | **無くなる** | 応じ方は `attend` の中だけで、`attend` は reap の間に呼ばれない |
  | (f) `stty tostop` の下の handler の書き込みと `write` の再試行の繰り返し (PEP 475) | SIGTTOU が handler に届き、CPython が同じ `write` を再試行する | **無くなる** | handler が無く、SIGTTOU を block した process の書き込みを kernel は signal なしで通す。**代わりに義務が 1 つ増える**: kernel が止めない背景の書き込みを、driver が、これから書く fd の述語を読んで自分で止め、再開を保留の SIGCONT で読む (draft 4.9・draft 4.10、上の「端末への書き込み」。残りは限界 (iv)) |
  | (g) 猶予の締め切りのずらしと loop の読みの競合 | ずらすのは handler、読むのは loop | **無くなる** | 足すのも読むのも猶予の loop の続きの文 (`deadline += attend(loaders, fds)`) |
  | (h) loader の起動の区間 (fork した loader がまだ `loaders` に無い時に handler が応じる) | handler は `Popen` と `loaders.append` の間にも走る | **無くなる** | その間に `attend` は呼ばれない。**代わりに義務が 1 つ増える**: 子に継がれる mask を戻す (`_restore_mask`、Q29・SM38) |
  | (i) N を記録した後に来た別の止める signal で死ぬ (draft 4.7 の非主張) | 段 2 が 4 つすべてを SIG_DFL に戻した | **無くなる** | N がある時に unblock するのは N だけ |

  **無くならないもの (名指し)**:
  - **応じるまでの遅れ**: signal が効くのは次の `attend` で、届いた瞬間ではない。loop の中では 50 ms + 1 周の仕事。loop の外
    (最初の `attend` の前の set の導出、止める手順の reap、報告、tmp の削除) では、その段が終わるまで保留。driver の 1 歩が返らない
    時 (読み手の止まった pipe への報告の `write`、返らない `git`) は、その間どの signal にも応じない — 残る手段は SIGKILL
    (限界 (ii))。止める signal については draft 4.7 と同じ (handler は記録するだけで、応じるのは loop だった)。job control の停止は
    draft 4.7 では handler がその場で応じたので、遅れが 0 から 50 ms 以内 (loop の中) / その段の終わりまで (loop の外) に変わる。
  - **保留は集合**: 上の「非主張 (保留は集合)」。同じ番号の 2 つは 1 周の中で畳まれ、違う番号の 2 つの順は 1 周の中では見えない。
  - **起動の窓**: 文 1 の前の signal は既定の動作。残すものが無いことは作る順で閉じてある (上)。
  - **`stty tostop`**: 述語が覆わない 3 つ (1 周の窓、止める signal が終わらせる run の報告、orphaned の group) — 限界 (iv)。
  - **Linux で probe していない kernel の規則** (macOS は draft 4.9 の probe (E1)〜(E7) と draft 4.10 の (G1)〜(G7) で確かめた): 保留の
    停止 signal の unblock での停止、SIGTTOU を block した背景の書き込み、述語の読みが signal を生まないこと、同時に unblock した 2 つの
    保留の届く順、block した SIGCONT が再開の後と走っている時に保留に残ること、停止 signal の生成が保留の SIGCONT を捨てること、
    保留の SIGCONT の unblock が何も起こさないこと、orphaned の group で自分に送った SIGTTOU が止めずに消えること、block した SIG_IGN の
    SIGCONT が保留になること ((G5)。止める signal・停止 signal の (A3) には設計は依らない — 無視を継いだものは block しない) (§12 の 19 が実装の最初に確かめる。成り立たない platform があれば機構を
    混ぜずに plan に戻る)。
- **限界 (stated)**: (i) loader の group を離れた子孫 (自分で `start_new_session` / `setsid` した process) には driver の signal (止める
  手順の SIGINT・SIGKILL、job control の停止の SIGSTOP・SIGCONT) は届かない。止まるのは、その親が SIGINT で後始末をした時だけ。
  admission は自分の hook の子を `start_new_session` で起動して自分で `killpg` している (`git grep -n 'start_new_session\|killpg' --
  .claude/tools/githooks/test_githooks_admission.py`)。(ii) driver への SIGKILL は block も保留も通らない: loader と tmp が残る (今も
  bash への SIGKILL で同じ)。SIGSTOP 中の loader は止まったまま残る。(iii) driver への SIGSTOP (Ctrl-Z の SIGTSTP ではなく、block
  できない signal) は driver だけを止める。(iv) **`stty tostop` の残り (draft 4.9 で狭め、draft 4.10 で置き直した)**: これから書く fd が
  背景 + `TOSTOP` の端末である driver は、書く前に自分で止まり、背景のまま再開されればもう 1 度止まる (上の「端末への書き込み」)。
  それでも止まらずに端末に出るのは次の 3 つだけ: 述語を読んでから次の `attend` までの 1 周の出力 ((β) の窓)、止める signal が
  終わらせる run の報告 (止める signal を取ったか保留にある時、driver は述語で止まらない。(ε)、PM 1653 (a))、driver の group が
  orphaned の時の出力 (止める shell が居ない。PR-a の後は `EIO`)。loader は端末に書かない (出力は file に捕獲される) ので、出るのは
  driver の報告だけ。draft 4.9 の残りの 1 つ「同じ背景の区間で 1 度止まって `bg` で再開した後の出力」((δ)) は、SIGCONT の読みで
  無くなった。draft 4.8 は「背景の出力はすべて止まらずに出る」を限界にしていた。起動の窓は限界ではない (上の
  「起動の窓」で構造的に閉じた)。

header の新しい小節の案文:

```text
# ----------------------------------------------------------------------------
# INTERRUPTION
#
# The last step of this script is `exec`: from then on the process the caller
# launched IS the Python driver. The driver's first act is to block the signals
# it answers -- SIGINT, SIGTERM, SIGHUP and SIGQUIT (the stop signals), and
# SIGTSTP, SIGTTIN and SIGTTOU (job control) -- and SIGCONT, which it only
# reads; it installs no handler: a blocked signal stays pending, and the driver
# reads the pending ones at one place (once per pass of its loop, once before
# its first line and once before its final report) and answers them there. Only
# then does it make the temporary directory, and it is the one to remove it: a
# stop signal before the block ends a driver that has made nothing and started
# nothing. A stop or job-control signal that was ignored when the driver
# started is left unblocked and ignored (in the loaders too), so it is never
# pending and never answered. Each
# loader starts with the signal mask the driver itself was started with, in its
# own session, and the driver sees a loader's exit without reaping it until the
# end, so a group ID it signals is never reused. On a stop signal the driver
# starts no further loader, sends SIGINT to the process group of every loader
# it started (by the PID it started), waits a grace period for the live ones to
# exit (a second signal ends the grace), sends SIGKILL to all those groups,
# reaps them all, and prints the report in (root, member) order: a finished
# member as usual, an unfinished one by name -- `interrupted (still running)`
# after its output so far, or `interrupted (not started)`. It then removes the
# temporary directory and ends itself by the first stop signal, at its default
# action and without a core file, so a calling script stops too (128 + the
# signal number only if that returns). A run that ends otherwise stops the
# groups the same way first. Every ending turns core files off and unblocks
# the stop signals before it exits, so a stop signal that arrives at any point
# up to the exit ends the run by a stop signal: none is left pending and
# unanswered. The directory is never removed while a loader is alive. On
# SIGTSTP (Ctrl-Z), SIGTTIN or SIGTTOU the driver sends SIGSTOP to the group of
# every unreaped loader (a loader's own session discards those three), lets the
# pending signal stop it, and when continued sends those groups SIGCONT; the
# grace does not count the time stopped. A signal is answered at the loop's
# next pass, not at the instant it arrives. THE STATED LIMIT: a descendant that
# left its loader's process group gets none of these signals and is stopped
# only by its own parent's cleanup; SIGKILL to the driver leaves loaders and
# the directory behind, and SIGSTOP to it stops the driver alone; under
# `stty tostop` the driver, which blocks SIGTTOU, is not stopped by its own
# writes, so when the descriptor it is about to write is a terminal it is in
# the background of, it stops itself (and the loaders) first, and again each
# time it is continued there (a pending SIGCONT tells it). What is written all
# the same: the output of the pass in which that state began; the report of a
# run that a stop signal is ending (a stop signal comes first); and all of it
# when no shell can continue the job (an orphaned group is not stopped).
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
- **zombie の数 (MIN-5)**: zombie は run の終わりまで残る。外側の driver で高々 24 (set の大きさ)、各 scratch driver で高々 S = 7
  (§4.4)。同時に在り得る scratch driver は §4.4 の 6 + 1 (G7) なので (draft 4.10 で pin の member が 1 本増えた)、**zombie ≤ 24 + 6 × 7 + 7 = 73**、process の総数 (zombie と
  生きている driver・loader) は 1 + 24 + 7 × (1 + 7) = 81 以下 (§4.4 の式の `min(J, S)` は生きている loader の数で、zombie を含めると
  S)。zombie は `RLIMIT_NPROC` (macOS は `kern.maxprocperuid`) に数えられる。この machine (macOS) の値は 5333 (`sysctl`、
  2026-12-08) で、81 はその 2 桁下。
- 止める手順 (中断でも GREEN / RED でも同じ 1 つ): 起動した各 loader の group に SIGINT → 猶予 (生きている loader が全部終わるか
  5 s、2 つ目の signal で打ち切り) → 全 group に SIGKILL → 全 loader を reap → tmp を消す。正常な終わり方では生きている loader が
  居ないので、猶予は即座に終わる (終わった member の子は SIGINT の直後に SIGKILL を受ける。終わった member の後始末は member の
  側の責任で、driver はその子の終わりを poll せずには見られない)。
- **SIGSTOP と SIGCONT も同じ集合に (draft 4.6、PM 1650 (2))**: job control の停止の転送 (§4.3) は止める手順と同じ集合 — reap して
  いない loader の group すべて (終わった loader の group を含む) — に `_signal_group` で送る。最後の reap の後は送らない (ID が
  空くため)。送るのは `attend` の中だけで、`attend` は reap の間に呼ばれないので (§4.3、draft 4.8)、`waitpid` が返ってから集合から外すまでの PID にも送らない。終わった loader が group に残した子 (Q26 の形) も止まり、再開する。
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

pin の member (`scripts/test_python_suites_{driver,regime,member}.py` と新しい `sched`・`interrupt`・`jobcontrol`) は scratch repository で driver を
起動する。入れ子の driver も同じ規則で J を決める (上書きは継がない、§4.1)。入れ子の幅は `min(既定 J, scratch の set)`。

- **上限**: 外側の J 個の loader のうち、driver を起動する pin member は同時に高々 6 本 (`278a6d62` で scratch driver を起動する
  のは driver・regime・member の 3 本。`test_python_suites_ci.py` は起動しない。この PR が sched・interrupt・jobcontrol を足す。draft 4.10 で 5 → 6)。各々が 1 度に起動する scratch driver
  は 1 つ (pin の test は member の中で直列)。よって driver と loader の数は
  1 (外側の driver) + J (外側の loader) + 6 × (1 + min(J, S)) (scratch driver とその loader) + (1 + min(J, S)) (G7 の
  入れ子の 1 段の driver とその loader) で抑えられる。member と scratch の member が自分で起動する子 (probe など) は
  member の性質で、この式に入れない。
  S は scratch の set の最大で、**7** (G7。umbrella §9 FQ3 で確かめた。2026-12-07 の pin の dict literal の AST 走査。PR-a が足した
  `test_python_suites_member.py` の scratch の set は最大 3 (Q18) で、7 を変えない)。Q15 の 3 member、Q28 (iii)・Q32 の 6 member と並べる (どれも 7 を越えない)。
- **`_launch` の中断経路**: 今は例外で scratch driver の group に SIGKILL を送る。この PR の後は scratch driver の loader が
  別の session にいるので、SIGKILL では loader が残る。よって `_launch` は SIGINT → SIGCONT → 待ち (driver の猶予 + 余裕) →
  SIGKILL の順にする (§4.3 と同じ順)。SIGCONT は、Q28 の stage (§6.2) で止まっている scratch driver が SIGINT を受けて止める手順に
  入れるようにするためで、止まっていない driver には何も起こさない (draft 4.6。draft 4.10 の driver は保留の SIGCONT を読んで状態を
  戻すが、SIGINT が先に保留にあるので述語では止まらない、§4.3 の「止める signal が先」)。G9 の accounting (全 launch が `_launch` を
  通る) は変えない。
  - **signal を送る前に red が決まった run は、猶予を待たずに片付ける (draft 4.10、PM 1653 (5) の case 4)**: callback が、pin が
    scratch driver に signal を 1 つも送らないうちに `AssertionError` で抜けた時、`_launch` は SIGINT → 猶予の待ちを通らず、scratch
    driver の group に直ちに SIGKILL を送って reap する。その時の driver は止める手順に入っておらず、loader は走ったままなので、
    猶予 (5 s + 余裕) は何も待っていない — SM23 の run では、SIGINT を継いで無視する driver を 7.5〜8 s 待ち切っていた (§8.1)。
    SIGKILL された driver が残すもの (限界 (ii)) は今ある 2 つの後始末が拾う: loader とその子は、pin が記録した group への run ごとの
    SIGKILL (下の「scratch の loader の後始末」)、tmp は scene の `TMPDIR` の下 (下の「interrupt の scene の `TMPDIR`」)。**条件は run の
    性質で、変異の id の一覧ではない**: 「signal を送る前」は scene の builder が知っている (pid の file を待って記録した後、最初の
    signal を送るまでの assert の列を 1 つの区間として印を付ける。形は実装が選ぶ)。pin 本体の同じ区間の assert が落ちた時も同じに
    片付く。**その区間の assert は pid の file を記録した後に置く** (記録の前に SIGKILL すると、記録していない loader が自分の上限
    まで残る)。この区間で red になる変異の run (導いた一覧、§6.3): SM13 (Q22 (1))、SM23・SM25 ((d1))、SM38 ((m1))、SM40 ((t1))、
    SM41 ((t4))。kill の判定 (理由の引数) は変えない。**猶予と H_m の値は変えない**。SIGINT → SIGCONT → 猶予 → SIGKILL の経路は、
    signal を送った後に red になる run (SM17・SM29・SM31・SM33・SM34・SM45・SM46) と pin 本体の後の区間の失敗が今までどおり通る。
- **Q19 の scene の起動の形 (draft 4.6、PM 1650 (2))**: Q19 の scene (止める経路の member の 4 経路と、job control の member の 3 経路。Q32 だけは下) は scratch run を、pin の session の中の新しい process group で
  起動する (`start_new_session` ではなく `process_group=0` の形。`_launch` が選べるようにし、G9 の accounting は変えない)。新しい
  session では scratch driver の group が orphaned になり、driver に届く SIGTSTP・SIGTTOU の既定の動作 (停止) を kernel が捨てるので (probe P3 (b))、
  Q28 の停止が起きない。pin (= その scene を走らせている loader) は同じ session の別の group にいるので、scratch driver の group は
  orphaned ではない。group への signal (経路 (i) の SIGINT、`_launch` の中断経路、timeout) は今のまま group に届く。scratch の
  launcher は 4 つの止める signal に加えて job control の停止 signal 3 つと SIGCONT も SIG_DFL に戻す (pin の側で無視されていても、scene の
  結果を決めないため)。launcher は mask を `signal.pthread_sigmask(signal.SIG_SETMASK, …)` でちょうど決める (draft 4.9、MIN-5。draft 4.8 の
  「7 つを unblock する」は、pin が継いでいたほかの block を残した): Q29 の経路 (i) 以外は空の集合、Q29 の経路 (i) だけ `{SIGUSR1}`
  ちょうど (SIGUSR1 は driver が扱わない signal)。scene の結果は pin の mask に依らず、Q29 の「loader の mask は SIGUSR1 ちょうど」は
  launcher が置いた値との一致になる — loader の mask が「空」ではなく「driver が継いだ mask」であることを見る (§6.2)。
  **Q32 の scene だけは新しい session で起動する** (draft 4.10。`_launch` の既定の形): scratch driver の group を orphaned にして、
  「送っても止まらず、再開も来ない」状態を作る (§6.2 の Q32、probe (G6))。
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
  loader とその子が残り、local の `mise run ci` のたびに溜まる。よって **scratch run を起動する sched・interrupt・jobcontrol の pin は、scratch の
  member が書く pid の file (`os.getpid()` と `os.getpgrp()` の組、§6 の書き方) を記録し、scene の run ごとに (`finally` で、assert の
  失敗でも) 記録した各 group に `os.killpg(pgid, SIGKILL)` を送る** (`ProcessLookupError` と `PermissionError` は無視。`PermissionError` は macOS で zombie だけが残った group を表す — §4.3.1)。test の終わりだけにしないのは、
  1 つの kill の test が scene を何度も回す時 (変異ごと) に前の run の残り (SM9 の `b`・`c`、SM17 の `b` と子) が後の run と同時に
  生きて、上の process の上限を越えるため。run ごとの後始末で、残りは高々その run の分になる。止める対象は pin が記録した ID
  だけで、名前の pattern で探さない (user の global 規則: kill は PID で)。loader の親は scratch driver なので pin は loader を
  `waitpid` できない — SIGKILL の後の孤児は init が reap する。
  - **interrupt の scene の `TMPDIR`**: interrupt と jobcontrol の各 scene は scratch の driver の `TMPDIR` を test の `tmpdir` の下 (scratch の作業ツリーの外) の directory に向ける。殺された driver が残す tmp も pin の `tmpdir` の後始末で消える (draft 4.5、MIN-9)。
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
  `sched`・`interrupt`・`jobcontrol` を足す (どれも pin file、draft 4.2・draft 4.10)、冒頭の「The Python half …」の段落の 2 文目を「scripts/python_suites_driver.py and the offline guard is
  scripts/python_suites_guard.py. The bash part ends by `exec`-ing the driver, which blocks the signals it answers first and then makes
  the temporary directory, copies itself and the guard into it (a missing one stops the run) and owns it (INTERRUPTION below). They
  need …」の形にする (draft 4.6、§4.3)。bash 部の `mktemp -d` / `mkdir` / 2 つの `cp` は driver に移り (driver の file の有無の確かめは
  bash に残る、G16)、最後の行は `exec python3 -I "$root/scripts/python_suites_driver.py" run "$root"` (§4.3)。
- **driver の file** (`scripts/python_suites_driver.py`、draft 4.6): 先頭の comment を `# The python-suites driver.
  scripts/python-suites.sh exec's this file; it copies itself to driver/python_suites.py in the temporary directory it makes, and each
  loader runs that copy.` に、`main` の usage を `run ROOT` に直す。`STOP_SIGNALS` の上の comment (今は「Its handlers go in first …」) を
  §4.3 の機構に書き直す (draft 4.8): 「The driver blocks STOP_SIGNALS and JOB_SIGNALS first and installs no handler; attend() reads
  the pending ones (header INTERRUPTION). A signal that was ignored at start is left unblocked and ignored.」の形 (文言は実装が書く)。`_Stop` と
  `_on_stop_signal` は消え、状態は `attend` だけが書く属性になる。`run` の `except subprocess.CalledProcessError` の枝も消える (§4.3 の
  「driver の同期の helper」)。`run` の docstring の `a stop signal makes
  the exit 128 + the first one's number` は `a stop signal ends the driver by that signal (128 + its number only if re-sending it
  returns)` に。`run` の冒頭の `linecache` の保持 (driver の source が tmp にあった時の理由) は、driver が tracked file から走るので
  消す (dead code)。
- **A-iii memo**: 改訂注記の形 (「(amended 2026-12-XX by #<n>, tools-test PR-b)」) で、§4.2 の step 4 と §6 の pin の file 数
  (P6 の行と Lines の段落は 3 本 — `sched`・`interrupt`・`jobcontrol` — を名指す。draft 4.10 で plan の commit が先に合わせた)。
- **`scripts/python_suites_fixtures.py`**: docstring の pin file 名、`PIN_FILES` に `scripts/test_python_suites_sched.py`・
  `scripts/test_python_suites_interrupt.py`・`scripts/test_python_suites_jobcontrol.py` と helper module
  `scripts/python_suites_scenes.py` (draft 4.10 で +2)、`_launch` の中断経路 (§4.4。
  signal を送る前に red が決まった run の即時の片付けを含む)。pin file が共に使うもの — cap を引数に取る scene の
  hang の変換 (`hung: <待ちの名前> after <cap> s`、§6)、記録した group の scene の run ごとの SIGKILL と `_launch` の後の居ない group の除外 (§4.4)、pid と印の file の
  一時名 + `os.replace` の書き方 (§6) — はここに 1 つ置き、pin file に複製しない (draft 4.2。形は実装が選ぶ)。P6 の helper の対照の集合
  (`test_python_suites_driver.py` の P6 が「helper として見つかる」と確かめる 2 つ) と、`scripts/python-suites.sh` の header の pins の
  段落の helper module の名前に scenes を足す。
- **`scripts/python_suites_scenes.py` (NEW、helper module。draft 4.10 の follow-up、driver の決定 1)**: `q19_scene` と `q22_scene` の
  builder、それが使う helper、scratch の member の text を置く。draft 4.10 は fixtures に置いた (PM 1653 (5)) が、fixtures の見込みの
  上端が 1000 行に届くので、seam を先に採って別の module にした (§7)。interrupt と jobcontrol の
  2 本が同じ builder を呼ぶ (interrupt は 4 経路を stage なしで、jobcontrol は経路 (i)・(ii)・(iii) を stage 付きで。stage・差し替え・
  launcher の mask・tree の形は builder の引数)。Q19 (1)〜(4) と
  Q22 (1)〜(3) の assert は builder の中に 1 つだけあり、どちらの member の run にも当たる。
  - **import の向き**: scenes は fixtures を import し (`DriverCase`・`_launch`・共に使う helper)、fixtures は scenes を import しない
    (循環なし)。2 本の pin file は fixtures と同じ形で import する (`from python_suites_scenes import q19_scene, q22_scene`)。builder は
    case を引数に取る module の関数にする (`DriverCase` の method にはしない — method は fixtures に戻る)。
  - **member ではない**: `test_*.py` ではないので driver の set に入らず (§13 の本数 21 → 24 は変わらない)、kill の test を持たない
    (閉じた列の和に id を足さない、§6.3)。
  - **`PIN_FILES` には helper の行として載る** (fixtures・readers と同じ扱い): `PIN_FILES` は「pin の一部であるすべての file (member と
    helper module)」の列で、P6 の completeness は「pin file が import する `scripts/` の module は列にある」と「pin helper を import する
    file は列にある」の両方を確かめる (branch の head `284c097d` の `scripts/python_suites_fixtures.py` の `PIN_FILES` の上の comment と
    `scripts/test_python_suites_driver.py` の P6 を designer が読んだ。列は今も `python_suites_fixtures.py` と `python_suites_readers.py` を
    含む)。scenes は pin file に import され、自分は fixtures を import するので、載せないと P6 が red になる。driver の決定の「pin file
    ではない」は「member ではない」として保ち、列には helper として載せる。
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
| 6c | 端末の Ctrl-Z (SIGTSTP)、背景の job の端末の読み (SIGTTIN)・`stty tostop` の下の書き (SIGTTOU) と `fg` / `bg` | group (bash・driver・loader) が一緒に止まり、一緒に再開する | driver が loader の group すべてを SIGSTOP で止めてから同じ signal で自分も止まり、再開で SIGCONT を送る。猶予は止まっていた時間を数えない (PM 1650)。応じるのは loop の次の 1 周 (50 ms 以内)。driver 自身の `stty tostop` の下の書きは SIGTTOU を生まないので、driver が背景 + `TOSTOP` を `attend` で読み、これから書く fd が背景 + `TOSTOP` の端末なら、書く前に自分の group ごと止まり、背景のまま再開されるたびにもう 1 度止まる (書く時より前に止まる。止める signal が終わらせる run の報告は止まらずに出る。残りは §4.3 の限界 (iv)。draft 4.9・draft 4.10、PM 1652・PM 1653) |
| 6d | `exec` の後・driver が signal を block する前に届く止める signal | (bash が `exec` しないので該当なし。bash への signal は [C1] の欠陥) | driver が既定の動作で終わる。loader も tmp もまだ無いので残るものは無い (draft 4.5 の形では tmp が残った。PM 1650) |
| 6e | guard の file か driver の file が無い | bash が `FAIL guard` / `FAIL driver` を stderr に出して exit 1 | 同じ文言と exit 1。driver の file は bash が `exec` の前に確かめ (G16)、guard は driver が signal の block と `mkdtemp` の後に copy して、失敗では作った tmp を消す (G15、§6.1) |
| 9 | 同じ時刻に走ることで壊れる member (共有の path、待ちの上限) | 緑 (直列) | **red か揺れる** (§4.5 の census と §8.2 の測定で live tree に 0 件を示す) |

**Newly-red**: 4 と 9。9 は live tree で 0 件が landing の条件 (§12)。それ以外の gate の意味 (set・complement・skip-is-red・
offline) は変えない。

---

## §6 Pins

新しい pin は cohesion の seam で 3 つの member に置く (draft 4.2 で 2 つ、draft 4.10 で interrupt を 2 つに割って 3 つ、PM 1653 (5)。
PR-a plan §6 と同じ理由で既存の file に足さない):

- **`scripts/test_python_suites_sched.py` (NEW、scheduling)**: 上限 J、開始と終了の重なり、捕獲と順の解放、jobs 行、`PYSUITES_JOBS`
  の検査と非継承 — Q15・Q16・Q20 と、それを殺す変異 SM2・SM3・SM4・SM5・SM10・SM11。正しい driver の run は signal を受けずに終わる。
- **`scripts/test_python_suites_interrupt.py` (NEW、interruption の止める経路)**: 止める signal、猶予、SIGKILL、tmp の所有と削除の順、
  後始末、終わり方、起動の窓、終わり方の後の signal — Q19・Q22・Q25・Q26・Q27・Q30 と、それを殺す変異 SM9・SM13・SM16・SM17・SM18・
  SM23・SM24・SM25・SM28・SM32・SM37・SM39・SM42。Q25・Q26 も Q19・Q22 の run に assert を当てる (draft 4.4、draft 4.6)。Q22 は Q19 の
  scene の結果に assert を当てるので (§6.2)、2 つは同じ file に要る。4 経路は Q28 の stage を含まない (draft 4.10)。crash report の
  確かめ (r1) はこの file に置く (SIGQUIT を送る scene はこの file の経路 (iv) だけ)。
- **`scripts/test_python_suites_jobcontrol.py` (NEW、job control。draft 4.10)**: job control の停止と再開、loader の mask、背景 +
  `TOSTOP` の述語とその応じ方、再開の読み、orphaned の group — Q28・Q29・Q31・Q32 と、それを殺す変異 SM29・SM30・SM31・SM33・SM34・
  SM38・SM40・SM41・SM43・SM44・SM45・SM46。**自分の経路 (i)・(ii)・(iii) の run を持つ**: `scripts/python_suites_scenes.py` の `q19_scene` (§4.6) を stage 付きで
  呼ぶ (interrupt の run を借りない)。Q32 は自分の run を 1 つ、Q31 は driver を走らせない scene を 1 つ持つ。この file は SIGQUIT を
  送らない。
- **`scripts/test_python_suites_driver.py` (既存、draft 4.6)**: G15・G16 の置き場の移動 (§6.1) と、それを殺す変異 SM35・SM36。

seam の根拠: sched は残りの 2 つと scene を共有しない。interrupt と jobcontrol は 1 つの builder (`q19_scene`、`scripts/python_suites_scenes.py`) を共に使うが、
見る性質が分かれる — interrupt は「止める signal で run がどう終わるか」(driver を止める signal だけを送る)、jobcontrol は「止まって
再開する driver と loader」(停止 signal・SIGCONT・印を送り、止める signal は経路の終わりに 1 回)。builder を pin file の外の helper module に置くので、
file の間で run を借りる必要が無く、割っても assert は複製されない (draft 4.9 までの「Q28 は Q19 の run に stage を足す」は、同じ
file にあることを前提にしていた。割った後は jobcontrol が同じ builder で自分の run を払う: pin 本体の run が 3 つ増える、§8.1)。
並列の単位は member なので、割ると 3 つは J の中で並ぶ (§8.1)。PR-b の 33 個の変異は、それぞれ pin file のちょうど 1 つ (それが殺す
scene の file。SM35・SM36 は G15 の `test_python_suites_driver.py`、ほかは sched か interrupt か jobcontrol) に載る (SM2 は Q15 (i) を
殺すので sched。landed の変異の置き場は変えない、§6.3)。3 つの file は共に pin file で (P6 の `PIN_FILES`、header の pins の段落、
§4.6)、共に使う helper は fixtures に、中断の scene の builder は `scripts/python_suites_scenes.py` に 1 つ置く (§4.6)。閉じた列の確かめ (`list(SM_MUTANTS)` = 全 pin file の kill の test が
名指す id の和、§6.3) は pin file の和のままで、file が 1 本増えても形は変わらない。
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

**cap は scene の引数 (draft 4.1、IMP-A)**: hang で落ちる変異 (SM2・SM17・SM24、§6.3。draft 4.3 で SM9 を外し、draft 4.4 で SM24 を足した) を H で殺すと 1 つにつき 120 s 以上かかり、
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
  3 つの変異 (SM2・SM17・SM24、上の cap の段落と同じ集合) は、kill の判定で message にその待ちの名前があることも見る (PR-a の行の判定 = 任意の `AssertionError` は変えない。
  PR-b の 3 つの file の側の判定だけ。fixtures に 1 つ置く、§4.6)。その 1 つは `assertMutantKilled` の理由の引数 (`AssertionError`
  の message に含まれるべき文字列。省けば今の「任意の `AssertionError`」) で、hang の待ちの名前と、SM23・SM25 の (d1)・SM37 の (d2)・SM38 の (m1)・SM39 の (e1)・SM40 の (t1)・SM41 の (t4)・SM42 の (e2)・SM43 の (q2)・SM44 の (p1)・SM45 の (t2)・SM46 の (t3) の
  印の message が同じ引数を使う (実装前の曖昧点 5、*One issue, one way*)。**理由の引数は今の `hung=` を置き換える 1 つの機構**
  (focused re-review 4 の MIN-c): `assertMutantKilled` の keyword 引数 `hung=` (`scripts/python_suites_fixtures.py`、`278a6d62` で
  `def assertMutantKilled(self, mid, *scenes, hung=None)`、message に `"hung: " + hung + " after"` を求める) を理由の引数 1 つに
  置き換え、hang の kill はその引数に `hung: <待ちの名前> after` を渡す。`hung=` と理由の引数を並べて残さない (landed の `hung=` の
  呼び出しは同じ commit で書き換える)。**理由の文字列は印**: run の出力に偶然には現れない、scene が assert の message として
  組み立てる文字列にする (例: `(d1) SIGQUIT is not blocked`、`(d1) SIGINT is SIG_DFL`、`(d2) RLIMIT_CORE soft is 1`、`(m1) loader mask is`、`(e1) status is`、
  `(t1) the loop went round without stopping`、`(t2) driver ran on in the background after it was continued`、`(t3) driver stopped with a stop signal pending`、`(t4) the driver sent itself SIGTTOU again with no continue`、`(e2) status is`、
  `(q2) no interrupted line`、`(p1) predicate is`、`hung: scratch run after`)。`SIG_DFL` や `131` のような、正しくない run の出力や Python の traceback に別の理由で現れ得る断片は
  理由にしない (別の red を kill と数えないため)。`assertMutantKilled` は msg に `scene.__name__` を使うので、cap を束ねた scene は
  名前を持つ形 (内側の `def` など、`functools.partial` ではない) で渡す。
- **既知の例外 1 つ (draft 4.1、MIN-1。draft 4.6 で同じ猶予に 1 つ足した)**: Q19 (3) (`b` が `KeyboardInterrupt` の印を書く) と Q22 (2)
  は、driver の SIGINT から SIGKILL までの猶予 (5 s) の中で `b` の handler が走ることに依る。Q28 (ii) は同じ猶予の中で、`b` の印を
  見た pin の SIGTTOU が driver に届くことに依る (`b` の印が出てから猶予の残りは pin の反応 1 回分より桁で長い)。猶予は driver が
  約束した値でこの pin の対象そのもので、`b` は自分の SIGINT の handler を入れ、その最初の処理として印を書く (他の処理の前、下の
  書き方で原子的に)。間に合わない時は Q19 (3) か Q28 (ii) を名指して red になる (黙って緑にならない)。経過時間に依る箇所はこれ
  以外に無い。
- **pid と印の file の書き方 (draft 4.1、MIN-4)**: この PR の scene (sched・interrupt・jobcontrol の pin と、§6.1 の Q14・Q17 (c2)) で scratch の member
  が書く pid の file と印の file は、同じ directory の一時名に書いてから `os.replace` で置く。読む側は file が現れた時点で
  中身が揃っている (空の file を読んで `assertNotEqual` などが空振りすることが無い)。

**crash report を作らない (draft 4.6、PM の条件 (b))**: pin は sandbox の外の user の state に書かない。macOS は process が core を書く
signal (SIGQUIT・SIGILL・SIGTRAP・SIGABRT・SIGFPE・SIGBUS・SIGSEGV・SIGSYS) で死ぬたびに `~/Library/Logs/DiagnosticReports/` に `.ips`
を書く (`RLIMIT_CORE` が 0 でも、probe P4)。PM は 2026-12-08 に SIGQUIT の report を 16 件数えた (10:46〜12:10 JST、親は python3)。
**1 回の run で増える report は 0** にする。

- **列挙 — どの scene・変異が core を書く signal で死ぬ process を作るか** (draft 4.5 の tree と draft 4.6 の設計。`git grep -n -E
  'SIGQUIT|SIGILL|SIGTRAP|SIGABRT|SIGFPE|SIGBUS|SIGSEGV|SIGSYS|os\.abort' -- '*.py' '*.sh'` の hit は `scripts/python_suites_driver.py`・
  `scripts/python-suites.sh`・`scripts/python_suites_fixtures.py`・`scripts/test_python_suites_interrupt.py` の SIGQUIT だけ、`fd5e18cb`、
  2026-12-08。SIGQUIT の行が同じ式で出ることが対照。draft 4.10 で足す `scripts/test_python_suites_jobcontrol.py` は SIGQUIT を送らず、この列に加わらない — §12 の 17 が tree で確かめる):
  - **SM23 の run** (経路 (iv)): draft 4.5 の tree の変異の driver は SIGQUIT を既定の動作のまま受けて死に、run ごとに 1 つ
    書いた (PM の 16 件の出どころと読める。未確認)。
  - **Q25 の経路 (iv) の pin 本体**: 正しい driver は最初の止める signal (SIGQUIT) を自分に送り直して unblock するので、
    差し替えなしでは run ごとに 1 つ書く。
  - 死なないもの: SM23・SM25 の run (signal を送る前に red)、Q27・SM32 と Q30・SM39 (SIGTERM)、SM28 と経路 (i)〜(iii) (SIGINT・
    SIGTERM・SIGHUP)、Q28 の stage と SM29〜SM31・SM33・SM34 (停止は死ではない)、Q29・SM38 (signal を送る前の assert)、Q28 の stage (iii) と SM40・SM45・SM46 (停止・SIGCONT・SIGHUP)、Q32・SM41 (SIGTERM。SM41 は signal を送る前に red)、
    SM42 (SIGINT と自分への SIGHUP)、SM43 (SIGTSTP・SIGINT)、Q31・SM44 (述語の読みだけ。送るのは後始末の SIGKILL)、`_launch` の
    中断経路と §4.4 の後始末 (SIGINT・SIGCONT・SIGKILL)。どれも core を書く signal ではない。
- **判定の形 — 死なせない**:
  - **規則**: pin は core を書く signal を、それを既定の動作のまま block せずに持つ process に送らない。送る前に、相手がその signal を
    block していることを印で確かめる (draft 4.8。draft 4.7 までは「handler を持つこと」)。
  - **Q25 の経路 (iv)**: scene は scratch の driver の写しに差し替えを 2 つ当てる (fault injection。Q27 と同じく変異と同じ当て方で、
    find がちょうど 1 回現れることを assert し、SM の表には載せない): (d1) 設定の文 2 (§4.3。SIGINT の disposition の文) の直後に、
    8 つの signal の disposition (SIG_IGN / SIG_DFL / それ以外)、block されている signal の集合
    (`signal.pthread_sigmask(signal.SIG_BLOCK, [])`)、その時の `RLIMIT_CORE` の soft の値を印に書く 1 文を足す。pin は `_launch` の
    callback の中で、signal を 1 つも送る前にこの印を読み、SIGINT と SIGHUP が SIG_IGN (継いだ)、SIGTERM と SIGQUIT が SIG_DFL、
    block の集合が 8 つのうちの 6 つ (SIGTERM・SIGQUIT・SIGTSTP・SIGTTIN・SIGTTOU・SIGCONT) ちょうどで、無視を継いだ SIGINT と SIGHUP が
    無いこと (draft 4.10 の follow-up。無視を継いだ signal は block しない、§4.3 の文 1a。assert は block の集合を先に見る)、soft が 0 でない (経路 (iv) の launcher が置いた 1、§4.4) ことを assert する。外れたら
    SIGQUIT を送らずに red (`_launch` の中断経路が送るのは SIGINT・SIGCONT・SIGKILL だけ)。(d2) 終わり方の段 2 の送り直しの 1 文
    (`os.kill(os.getpid(), N)`) を、「N・`RLIMIT_CORE` の soft の値・4 つの止める signal のその時の disposition・block の集合を印に
    書いて `os._exit(128 + N)`」に置き換える。(d2) は段 2 の文なので、印は段 1 を通った後・段 3 の unblock の前の状態を書く。
    経路 (iv) の Q19 (1) は status 131 と (d2) の印 — N = 3、soft = 0 (段 1)、SIGTERM と SIGQUIT が SIG_DFL、SIGINT と SIGHUP が
    SIG_IGN (driver は継いだ無視に触れない)、SIGQUIT が block の集合にある (送り直しは block の下) — を見る。**soft は始めに 0 で
    なく、終わりに 0** (draft 4.7、IMP-1): (d1) の 0 でない値と (d2) の 0 の組が、driver 自身が終わり方の段 1 で soft を 0 にした
    ことを示す。launcher が置いた 1 を 0 にするのは段 1 だけで、段 1 を落とした driver (SM37) では 1 のまま。
    **find の一意 (draft 4.9 で書き直した)**: (d2) の find は送り直しの 1 文そのもの (`os.kill(os.getpid(), N)`) で、tree に
    `os.kill(os.getpid()` はちょうど 1 回現れる。driver が自分に届く signal を送るもう 1 つの文 — `_pend_tostop` の
    `os.killpg(os.getpgrp(), signal.SIGTTOU)` — は呼ぶ関数も相手の式も違うので、この find に一致しない (§4.3 の「tree の形」)。
    scene は差し替えの前に、tracked の driver の text で `os.kill(` がちょうど 1 回 (送り直し) であることも assert する。find が 1 回で
    なければ scene が red になる (黙って片方だけを差し替えない)。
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
    SIGQUIT を送るのは経路 (iv) の scene (pin 本体と SM37 の run。SM23・SM25 は送る前に red で 0 回) だけで、そこで pin が送る
    SIGQUIT は 1 回。その scene の driver は (d2) の差し替えで段 2 の所で `os._exit` するので、段 3 に届かず、SIGQUIT を unblock
    する文を走らせない。driver が SIGQUIT より前に N なしで終わり方に入ることも無い — 経路 (iv) の `b`・`c` は来ない印を待ち、driver の
    SIGINT・SIGKILL か自分の上限 (cap の 2 倍、§4.4) でしか終わらない (pin は `_launch` の callback の中で送り、callback は cap の中に
    ある)。SIGQUIT の後に pin・`_launch` の中断経路・§4.4 の後始末が送るのは SIGINT・SIGCONT・SIGKILL だけで、どれも core を書かない。
    経路 (i)〜(iii) と他の scene (Q30 の自分への SIGTERM を含む) は SIGQUIT を送らない (上の列挙)。
  - 経路 (i)〜(iii) は送り直しの文に差し替えを当てず (経路 (i) の段 1 の直前の 1 文は Q30 の行、経路 (iii) の述語の本体は Q28 の行の別の差し替え、§6.2)、本物の自分への送り直しを見る (−2・−15・−1)。SM28 は経路 (i) で殺す。**主張の範囲**:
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
| **P6** | pin file の集合が閉じている | `PIN_FILES` に `scripts/test_python_suites_sched.py`・`scripts/test_python_suites_interrupt.py`・`scripts/test_python_suites_jobcontrol.py` と helper module `scripts/python_suites_scenes.py` を足す (draft 4.2、draft 4.10 で +2)。scenes は member ではなく helper の行 (fixtures・readers と同じ)。pin file (interrupt・jobcontrol) が import し、自分は fixtures を import するので、P6 の completeness の 2 つの確かめ (pin file が import する `scripts/` の module は列にある / pin helper を import する file は列にある) がどちらも列に載せることを求める — 載せ忘れは P6 が red。P6 の「helper として見つかる」の対照の集合に scenes を足す (§4.6) |
| **G9** | 全 launch が `_launch` を通る | 変更なし。Q19 の launch も `_launch` を通す (signal を送る間の callback を `_launch` が受ける形などは実装が選ぶ) |
| **G15** (#916) | guard の file が無い run は、member を 1 つも load せずに拒否される。今: bash が `cp` の前に検査し、`FAIL guard: cannot install the offline guard from <path> -- refusing to run unguarded` を stderr に出して exit 1。pin (`test_G15_guard_file_missing_refuses_to_run`) が見るのは `_launch` の出力 (stderr を stdout に合わせたもの) で、exit が 0 でないこと、`FAIL` 行に `guard: cannot install the offline guard` があること、`member(s) in` の行が無いこと | **置き場が driver に移る** (§4.3): driver が signal の block と `mkdtemp` の後に copy し、失敗では同じ文言を stderr に出し、作った tmp を消して exit 1。pin の変更: (1) exit が **1 ちょうど** (signal による死でも `128 + N` でもない。bash の時と同じ値)、(2) 文言は今のまま (`FAIL` 行の `guard: cannot install the offline guard`)、(3) `member(s) in` の行が無い、(4) scene の `TMPDIR` (scene の directory の下、§4.4 と同じ置き場) が空 (driver が作った tmp を消し、bash の `pin_err` も無い)。stream は今の pin と同じく分けない (`_launch` は stderr を stdout に合わせる。stderr に出すことは driver の code と header の規則)。殺す変異: SM35 (copy の失敗で止まらずに走る、fail open) を (1)・(3) で、SM36 (copy の失敗で tmp を消さずに exit) を (4) で。copy の失敗と止める signal が重なった run は §4.3 の「止める signal は終わり方を何より先に決める」でその signal で死ぬ — G15 の scene は signal を送らないので (1) の exit 1 ちょうどとは衝突しない (実装前の曖昧点 1) |
| **G16** (#917) | driver の file が無い run は拒否される。今: bash が `[ -f ]` と `cp` で検査し、`FAIL driver: cannot install the driver from <path> -- refusing to run` を stderr に出して exit 1。pin (`test_G16_driver_file_missing_refuses_to_run`) が見るものは G15 と同じ形で、文言は `driver: cannot install the driver` | **検査は bash に残り、copy は driver に移る** (§4.3): bash は driver の file が在ることだけを確かめ (無ければ同じ文言・stderr・exit 1)、`exec` する。driver の自分の copy (先頭で読んだ byte を tmp に書く) の失敗は guard の copy と同じ 1 つの関数を通り、`FAIL driver` の同じ文言・exit 1・tmp の削除になる。pin の変更: (1) exit が 1 ちょうど、(2) 文言は今のまま、(3) `member(s) in` の行が無い、(4) scene の `TMPDIR` が空 (bash は tmp を作らず、`pin_err` は trap が消した)。(4) は SM32 (bash が `exec` の前に tmp を作る) も捕まえるが、SM32 の kill の置き場は Q27 のまま。driver の自分の copy の失敗は tree からは起こせない (作ったばかりの tmp への書き込みの失敗) ので pin しない — guard の copy と同じ関数なので、SM35・SM36 の kill がその関数の fail closed と削除を覆う。bash 部の `cp` / `mktemp` に find を持つ変異は無い (`SM_MUTANTS` で bash の file に当たるのは SM13 の `exec` の行だけ、`fd5e18cb`) |
| G11・G14・P10・Q18 | (PR-a plan §6) | 変更なし |
| **Q17** (PR-a) | (i) member ごとの空の `XDG_CACHE_HOME` と run で 1 つの port、(ii) 保持中の port への既定の bind は `EADDRINUSE`、(iii) [C4] の行列で connect が成功しない、(c2): run の後に、run が使った port を再 bind できる (`test_Q17_iii_…` の後半。code の comment がこの行を受け側に名指している) | **PR-a からの受け取り** (PR-a の `/code-review` と `/elidex-review` Axis 3、2026-12-07。landed の comment がこの行を受け側に名指している): run が閉じた port を他の process が再 bind の前に取ると `EADDRINUSE` で red になる (driver と無関係)。J 並列では他の member の `bind(0)` が空いた port を取り得るので、起きやすくなる。**決定 (draft 4)**: (c2) を、後で誰がその port を bind するかに依らない event の確かめに置き換える — scratch の driver が返った後、run の process がすべて居ない: driver は `_launch` が reap 済み、各 loader は member が自分の `os.getpid()` と `os.getpgrp()` を out の file に書き (§6 の書き方)、pin は**まず各 loader で pgid = PID を assert し** (§4.3 で loader は自分の session の leader。draft 4.1、MIN-2: 自分の session で起動しない変異では loader は driver の group にいて、`killpg(pid, 0)` は loader が生きていても `ESRCH` を返すので、この assert が無いと空振りの緑になる)、**それから**その group に `os.killpg(pid, 0)` を送って `ProcessLookupError` を見る。正しい driver は終わる前に loader を全部 reap する (J5) ので待ちは無い。**主張の範囲 (draft 4.1、MIN-3)**: `278a6d62` で保持中の socket (`held_proxy_socket`) を持つのは driver だけで、loader には継承されない (`pass_fds` なし、socket は既定で継承されない)。よってこの scene の性質は「driver の reap (`_launch`) と loader の group が全部居ないこと」で、group を離れた子孫はこの確かめの外 (§4.3 の限界 (i)。この scene の member は子を起動しない)。「run の process が全部居ない」とは主張しない。後の再 bind は確かめに使わない (外す)。(i)〜(iii) は変更なし |

### §6.2 新しい pin (Q15・Q16・Q20 は `scripts/test_python_suites_sched.py`、Q19・Q22・Q25・Q26・Q27・Q30 は `scripts/test_python_suites_interrupt.py`、Q28・Q29・Q31・Q32 は `scripts/test_python_suites_jobcontrol.py`)

| Pin | 性質 (§2) | 形 (control 付き) |
|---|---|---|
| **Q15** (sched) | J3: 並列が起き、上限を守る | (i) 重なり: `a` は開始の印を書き、`b` の印を cap (§6: pin 本体は H、SM2 の run は H_m。scene が scratch の member に env で渡す) まで待ち、終了の印を書く。`b` は `a` の開始の印ができるのを cap まで待ち、`a` の終了の印がまだ無いことを assert して自分の印を書く。`PYSUITES_JOBS=2` で緑 (2 つは同時に起動されるので、どちらの待ちも相手の書き込みで終わる)。対照は `PYSUITES_JOBS=1` に `a` の待ちを省く env を付けた run で、`a` が終わってから `b` が始まるので `b` が `a` の終了の印を見て red (`b` の test を名指し) — 時間に依らない。(ii) 上限: 3 member、`PYSUITES_JOBS=2`。各 member は pin が渡した directory に在席の file を作り、5 s の窓のあいだ在席の数を見て、3 を見たら fail、そうでなければ自分の file を消して緑。窓は hang cap ではない: 正しい driver では 3 が同時に在席しないので窓が尽きても緑で、窓の長さは SM3 の検出の強さだけに効く |
| **Q16** (sched) | J4: 報告が J と終わった順に依らない | member は `a`・`b`・`c` (draft 4.5、IMP-2)。`a` は開始時と終了時に 1 行ずつ (1 行は stderr に) 出し、間で `c` の**開始**の印を H まで待つ (窓: 来なくても緑。尽きると SM4・SM5 の検出だけが弱まる)。`b` は 1 行出して終わる。`c` は最初に開始の印を書き (§6 の書き方)、1 行出して終わる。`PYSUITES_JOBS=2` では `a` と `b` が先に起動され、`c` は driver が `b` の終わりを見て枠を空けた後にしか始まらないので、「driver が `b` の終わりを見る → `c` が始まる → `a` が終わる」が event だけで順に並ぶ (poll の間隔や `b` の interpreter の後始末の長さに依らない、§4.3.1)。この stdout と、`PYSUITES_JOBS=1` で `a` の待ちを省く env を付けた同じ 3 member の stdout を、time 行・wall 行の値と jobs 行の値を伏せて比べ、byte で一致。加えて `a` の 2 行が連続し、その間に `b`・`c` の行が無いこと (block の連続性)、`a` の stderr の行が stdout の block の中にあること。SM4 (`b` の block が毎回 `a` より前) と SM5 (`b` の行は毎回 `a` の終了の行より前に出るが、J=1 の対照では後に出るので、byte の比較が毎回合わない) は毎回の run で殺される |
| **Q19** (interrupt) | J5: 中断で子を残さない | tree: `a` (すぐ緑)、`b` (自分の SIGINT の handler を入れる — handler は最初に `KeyboardInterrupt` の印を書き (印には自分の regime の directory が在るかも書く、Q22 (2))、それから `KeyboardInterrupt` を上げる (§6 の例外)。子 process を 1 つ (普通) 起動し、経路 (ii) の scene だけはもう 1 つ SIGINT を無視する子 (cap の 2 倍で自分から終わる、§4.4) を起動する。自分と子の pid・pgid を file に書き、1 行出して、来ない印を cap の 2 倍まで待つ (§4.4)。`KeyboardInterrupt` の後は子を `wait` する — 経路 (ii) では SIGINT を無視する子が終わらないので、`b` を終わらせるのは driver が猶予の後に group へ送る SIGKILL だけ)、`c` (pid・pgid を書いて同じ印を待つ)、`d` (緑)。`PYSUITES_JOBS=2`: `a` が終わると `c` が始まり、`b` と `c` が枠を持つので `d` は始まらない。pin は `_launch` の callback の中で pid の file ができるのを H まで待ち、Q22 (1) を assert してから signal を送る。**scene は fixtures の builder `q19_scene` (§4.6、draft 4.10)** で、interrupt の member は 4 経路を stage なしで呼ぶ (signal は pid の file と Q22 (1) の後にそのまま送る)。job control の member は同じ builder を経路 (i)・(ii)・(iii) で stage 付きで呼び、自分の run を持つ (Q28 の行。そこでは経路 (i) の SIGINT は stage (i) が止まっている driver に送り、経路 (iii) の SIGHUP は stage (iii) が止まっている driver に送る)。下の (1)〜(4) は builder の中の assert で、どちらの member の run にも当たる。scene は scratch run を pin の session の中の新しい process group で起動する (§4.4)。経路: (i) scratch run の process group に SIGINT、(ii) 起動した PID に SIGTERM、(iii) 起動した PID に SIGHUP、(iv) SIGINT と SIGHUP を無視する設定で起動した driver の PID に SIGHUP を送り、続けて SIGQUIT (draft 4.4、Q25。draft 4.3 までは SIGTERM。SIGTERM は (ii) が持つ)。`a` は待たずに抜ける子を自分の group に 1 つ残す (Q26)。SIGKILL の経路 (SIGINT を無視する子) を (ii) の 1 つに置くのは、猶予の 5 s を 4 回払わないため (中断の手順は signal に依らず 1 つ、§4.3)。scratch run の `_launch` は `timeout=cap`。各経路で (どれも event と順、経過時間は見ない。(3) だけ §6 の例外): (1) driver が経路の最初の止める signal N で死んでいる: `_launch` の返す status が −N (`Popen` の returncode。draft 4.6、PM 1650 (1))。`128 + M` の exit (再送を落とした driver、SM28) と、N 以外の signal での死は red。scene はこれを (3) より先に見る (最初の止める signal を取り違えた driver は猶予も打ち切り得るので)。経路 (iv) だけは §6 の「crash report を作らない」の差し替えで、status 131 と印を見る。(2) `a` の `ok` 行が出る、`b` の 1 行の後に `interrupted (still running)`、`c` も `interrupted (still running)`、`d` は `interrupted (not started)`、この順。(3) `b` が `KeyboardInterrupt` の印を書いている。(4) `b`・その子・`c` の pid が居なくなる (`b` と `c` は driver が reap 済み。`b` の子は孤児として init が reap するので、pin は居なくなるのを cap まで待つ)。pin は記録した group を scene の run ごとに止める (§4.4)。SM17 (SIGKILL を送らない) では経路 (ii) で `b` が子の `wait` で止まり、driver は `b` を reap できず終わらないので、`_launch` の cap (H_m) が尽きて red (`hung: scratch run`)。SM9 (loader を止めずに抜ける) では `b` に SIGINT が届かないので、driver が終わった後の (3) で red (`KeyboardInterrupt` の印が無い。event で、(4) の待ちには届かない。cap は H のまま、draft 4.3) |
| **Q20** (sched) | J3: 上書きの検査と非継承 | `PYSUITES_JOBS` = `0` / `-1` / `x` / 空 / ` 2` のそれぞれで red、`jobs` の FAIL 行で名指し、`test` 行は 0。`PYSUITES_JOBS=2` の run で member が `PYSUITES_JOBS` を環境に持たないこと、jobs 行が `jobs 2 (PYSUITES_JOBS)` であること。上書きなしの run で jobs 行の source が `process_cpu_count()=` で始まること |
| **Q25** (interrupt) | J5 × J7: 止める signal 4 種と継いだ SIG_IGN (PM 1644) | 新しい scratch run を足さず、Q19 の 4 経路に signal を 1 つずつ割り当てる: (i) SIGINT、(ii) SIGTERM、(iii) SIGHUP、(iv) SIGQUIT。経路 (i)〜(iii) の Q19 (1)〜(4) と Q22 (3) が、その signal で止める手順 (止める → reap → 報告 → tmp の削除 → その signal での死) が走ったことを event で示す (−2・−15・−1)。経路 (iv) は crash report を作らない形 (§6、PM の条件 (b)): scene は driver の写しに 差し替え (d1)・(d2) を当て、pin は signal を送る前に disposition の印で SIGINT・SIGHUP が SIG_IGN (継いだ)、SIGTERM・SIGQUIT が SIG_DFL で、block の集合が無視を継いだ SIGINT・SIGHUP を除く 6 つちょうどであることを assert し (draft 4.8、draft 4.10 で SIGCONT、同 follow-up で「無視を継いだ signal は block しない」。draft 4.7 までは「handler であること」)、それから SIGHUP (block されず無視のままなので、どの platform でも kernel が捨てる) と SIGQUIT を送る。経路 (iv) の launcher は `RLIMIT_CORE` の soft を 1 にし (§4.4、draft 4.7、IMP-1)、(d1) の印で soft が 0 でないことも assert する。終わりは差し替えた最後の 1 文で、status 131 と (d2) の印 (N = 3、`RLIMIT_CORE` の soft = 0、SIGQUIT は SIG_DFL で block の集合にある)。soft の始めの 0 でない値と終わりの 0 の組が driver の `setrlimit` を示し、SM37 (それを落とす) は (d2) の soft = 1 で red。手順が SIGQUIT で走ったことは同じ経路の Q19 (2)〜(4) と Q22 (3) が示す。SM23 (SIGQUIT を外す) と SM25 (無視を継いだ signal も block して扱う) は (d1) の印で、signal を送る前に red (draft 4.6。draft 4.5 までは SIGQUIT を送って status の 131 / 129 で見ていた)。経過時間は見ない (status・印・順だけ) |
| **Q26** (interrupt) | J5: 終わった loader の group も止める (PM 1645、§4.3.1) | 新しい pin 本体の scratch run は足さない。Q22 の緑の run の 1 member と Q19 の `a` が、自分の group に子を 1 つ残して (`start_new_session` なし、待たない) 緑で終わる。子は pid・pgid を書いて来ない印を cap の 2 倍まで待つ (§4.4)。driver が終わった後、pin はその子の pid が居なくなるのを cap まで待つ (孤児は init が reap する。Q19 (4) と同じ形)。この待ちは **scene の本体の中**で、§4.4 の `finally` の後始末より前に置く (後始末が先に子を SIGKILL すると、SM24 の run でも子が居なくなり SM24 が生き残る。MIN-4)。緑の run は正常な終わり方の側、Q19 の 4 経路は中断の側を見る。event だけで、経過時間は assert しない |
| **Q27** (interrupt) | J5: 起動の窓 (PM 1650 (3)) | scratch run を 1 つ足す (1 member、緑の `PASSING`、cap は H)。scene は scratch の driver の写しの、設定の文 1b (`HELD` を block する文、§4.3。差し替えは 1a の後・1b の前に入り、どちらも起動の窓の中) の**直前**に、自分に SIGTERM を送る 1 文を足す (fault injection。`mutated_texts` と同じ当て方で、find はその block の文で、tree にちょうど 1 回現れることを assert する。SM の表には載せない。draft 4.7、MIN-5: draft 4.6 の「写しの先頭」では、driver の側の順 (block → `mkdtemp`) を崩して `mkdtemp` を block より前に置いた driver も、先頭の SIGTERM で tmp を作る前に死んで緑になった。直前に置くと、block より前の段がすべて走った後に死ぬので、その driver は tmp を残して (2) で red。bash の側の順は SM32 が見る)。launcher が 4 つの止める signal を SIG_DFL にしているので、driver は bash の `exec` の後・block の前に既定の動作で終わる — 時刻に依らずその窓を作る。assert: (1) status が −15 (SIGTERM による死)、(2) scene の `TMPDIR` (§4.4) が空 (bash の `pin_err` も run の directory も残っていない)。SM32 (bash が `exec` の前に run の directory を作る) は (2) で red。event だけで、経過時間は見ない |
| **Q28** (jobcontrol) | J5: job control の停止で loader の group も止まり、再開で動く (PM 1650 (2))。背景 + `TOSTOP` では書く前に止まり、再開のたびに止まり、止める signal が先 (PM 1652、PM 1653) | job control の member は自分の scratch run を 3 つ持つ (draft 4.10、PM 1653 (5)): `scripts/python_suites_scenes.py` の `q19_scene` を経路 (i)・(ii)・(iii) で stage 付きで呼ぶ (interrupt の run は借りない。Q19 (1)〜(4) の assert は builder の中にあり、この run にも当たる — SM30・SM43 はそれで red になる)。scratch の `b`・`c`、`a` の残した子 (Q26)、経路 (ii) の SIGINT を無視する子は、来ない印を待つ間に印 `tick` も見て、見たら最初の 1 回だけ `ran-<名前>` を書く (§6 の書き方)。**(i) 走っている間、SIGTSTP** (経路 (i)、pid の file ができ Q22 (1) を見た後、SIGINT の前): pin は scratch driver の group に SIGTSTP (端末の Ctrl-Z の形) → driver が止まるのを cap まで待つ (pin は親なので `waitid(P_PID, driver, WSTOPPED \| WEXITED \| WNOHANG \| WNOWAIT)`。止まらずに終わったら red) → `tick` を書く → `b`・`c`・`a` の子の 3 つ (`b` の普通の子は待たない: それは `b` と同じ group にいて、`b` の `T` が同じ `killpg` の結果を示し、group でなく PID に送る形は `a` の子 (終わった loader の group で loader でない process) が既に殺すので、足しても殺す変異が増えない。実装前の曖昧点 4) の state が全部 `T` (`ps -o stat=`) になるか、どれかの `ran-*` ができるかを cap まで待ち、`ran-*` なら red (driver が止まっている間に loader が走った。driver が止まるのは応じ方の unblock の中で、その前に SIGSTOP を送り終えているので (§4.3)、`tick` は 3 つに SIGSTOP が保留された後に書かれ、正しい driver ではどれも `tick` を見る前に止まる) → **経路 (i) の SIGINT を止まっている driver の group に送り、続けて SIGCONT** (bash の `kill %1` の形。draft 4.9、MIN-4: draft 4.8 は SIGCONT → SIGINT の順)。SIGINT は止まっている driver の保留になり、再開した driver は応じ方を終えてから次の `attend` でそれを取って止める手順に入る (§4.3 の「止まっている間の止める signal」)。再開の性質はその後の Q19 (3) が示す (止まったままの `b` には SIGINT の handler が走らず、印が無い)。応じ方で `JOB_SIGNALS` ではなく `HELD` のすべてを unblock する driver (SM43) は、再開の時に保留の SIGINT の既定の動作で死に、止める手順を走らせないので、Q19 (2) で red (status は −2 のままで (1) は通る)。**(ii) 猶予の間、SIGTTOU** (経路 (ii)、SIGTERM の後): pin は `b` の `b-sigint` の印 (driver が SIGINT を送った = 猶予が始まった。`b` は SIGINT を無視する子を `wait` するので猶予は 5 s 続く) を cap まで待つ → driver の group に SIGTTOU (背景の job が `stty tostop` の下で端末に書いた時に kernel が送るものと同じ signal を kill で送る。scene に端末は無い) → driver が止まるのを cap まで待つ (止まらずに終わったら red) → `tick` を書く → SIGINT を無視する子の state が `T` になるか、その子の `ran-*` ができるかを cap まで待ち、`ran-*` なら red、その子が居なければ即座に red (driver が止まったのは SIGKILL の後 = 猶予の中で応じていない) → SIGCONT → 経路 (ii) の残り (猶予の後の SIGKILL)。この stage は、止める signal を取った後でも外から来た停止 signal には応じること (§4.3 の「止める signal が先」が止めるのは `_pend_tostop` だけ) も示す。(i)・(ii) の 2 つの stage は集合の 2 つの要素 (SIGTSTP・SIGTTOU) を送るので、集合を読まない driver も SIGTSTP だけを扱う driver も殺される (SIGTTIN は §6.3 の「SM にしないもの」)。(ii) は §6 の既知の例外に依る。**(iii) 背景 + `TOSTOP`: 書く前に止まる・再開のたびに止まる・止める signal が先** (経路 (iii)。draft 4.9 の stage を draft 4.10 で SIGHUP に依らない形に作り直した、IMP-A・PM 1653): scene は scratch の driver の写しの述語の関数 `_background_tostop` (§4.3) の本体を「印 `tostop-mark` の file が在れば真」(fd に依らない) に置き換える (fault injection。find は関数の本体で、tree にちょうど 1 回現れることを assert する。SM の表には載せない。scene に端末は無い — 本物の述語は Q31 が見る)。**tree は 6 member** (builder の引数): `a`・`b` は Q19 と同じ。`c` は印 `release-c` を見たら緑で終わる (無い間は Q19 の `c` と同じに待つ)。`d` は開始の印 `d-started` を書いてすぐ緑で終わる。`e` は開始の印 `e-started` を書き、Q19 の `c` と同じに来ない印を待つ。`f` は緑。`PYSUITES_JOBS=2` なので、`d` は `c` が終わった後に、`e` は `d` が終わった後にしか始まらない。pid の file ができ Q22 (1) を見た後、5 段: **(s1)** pin は `tostop-mark` を置き、**その後に** `release-c` を置く (§6 の書き方) → 「driver が止まる」か「`e-started` ができる」かを cap まで待つ。`e-started` が先なら red (`(t1) the loop went round without stopping`: driver は述語を読まずに loop を回した)。**正しい driver では停止が必ず先**: `d` の起動は `release-c` より後 = 印より後で、`e` の起動の前には `d` の起動より後の `attend` が 1 回ある (§4.3 の「1 周の形」)。印より後の最初の `attend` で driver は止まるので、`e` は再開の後にしか始まらない。時刻に依らない。止まったら、止めた signal が SIGTTOU であること (`waitid` の `si_status`。driver が自分で保留にした signal) を assert → `tick` を書く → `b` と `a` の子が `T` になるか `ran-*` ができるかを cap まで待ち、`ran-*` なら red (`c`・`d` は印と停止のどちらが先かで生死が分かれるので見ない)。**(s2)** **印を置いたまま** driver の group に SIGCONT → 「driver がもう 1 度止まる」か「`e-started` ができる」かを cap まで待つ。`e-started` が先なら red (`(t2) driver ran on in the background after it was continued`: 再開の SIGCONT で状態が戻っていない)。正しい driver は応じ方の 4 で保留の SIGCONT を読んで状態を戻し、loader を再開せずにもう 1 度 SIGTTOU で止まる (draft 4.9 の (t2) の期待値の逆、PM 1653)。**(s3)** 印を消して SIGCONT → `e-started` を cap まで待つ (run の形を決める: `a`・`c`・`d` は終わり、`b` と `e` が枠を持ち、`f` は始まらない)。**(s4)** 印を置き直す → driver が止まるのを cap まで待つ (新しい背景の区間。SIGTTOU を assert)。**(s5)** **止まっている driver に経路 (iii) の SIGHUP を送り、印を置いたまま SIGCONT** (端末を閉じた時に kernel が送る SIGHUP + SIGCONT、bash の `kill %1` と同じ形) → 「driver が終わる」か「もう 1 度止まる」かを cap まで待つ。止まったら red (`(t3) driver stopped with a stop signal pending`)。正しい driver は応じ方の 4 で止める signal が保留にあるのを見て `_pend_tostop` を呼ばず、loader を再開し、次の `attend` で SIGHUP を取って止める手順に入り、述語が真のまま報告を書いて −1 で死ぬ (§4.3 の「止める signal が先」)。その後は経路 (iii) の残り: Q19 (1) は −1、(2) は `a`・`c`・`d` の `ok`、`b` の 1 行と `interrupted (still running)`、`e` の `interrupted (still running)`、`f` の `interrupted (not started)` (builder は tree の形に合わせて期待する列を受け取る)、(3)・(4)。stage (iii) の停止の待ちは `waitid(P_PID, driver, WSTOPPED \| WNOHANG)` (`WEXITED` も `WNOWAIT` も付けない: 停止の報告だけを受け取り、子は reap しない。受け取った停止は 2 度報告されないので、次の報告は新しい停止、probe (G7))。driver の終わりは別の `waitid(P_PID, driver, WEXITED \| WNOHANG \| WNOWAIT)` で見る (reap は `_launch`)。(s1)〜(s4) で driver が止まらずに終わったら red。callback は red で抜ける時も `finally` で印を消す (`_launch` の中断経路が再開した変異の driver がもう 1 度止まらないように)。event と順だけで、経過時間は assert しない。draft 4.9 の形 (印の後に SIGHUP を送り、「止まる」と「`b` の印」のどちらが先かを見る) は取れない: draft 4.10 の正しい driver は、止める signal が保留にあれば述語で止まらない |
| **Q29** (jobcontrol) | J5: loader は driver が継いだ mask で走る (draft 4.8、§4.3 の「loader の mask」) | 新しい scratch run を足さず、job control の member の経路 (i) の run に assert を 1 つ足す。経路 (i) の launcher は mask を `SIG_SETMASK` で `{SIGUSR1}` ちょうどにして scratch driver を起動する (§4.4、draft 4.9、MIN-5)。`b` と `c` は pid の file に自分の mask (`sorted(signal.pthread_sigmask(signal.SIG_BLOCK, []))`) も書く。pin は `_launch` の callback の中で、signal を 1 つも送る前に、`b` と `c` の mask が SIGUSR1 ちょうどであることを assert する: 8 つのどれも無い = driver の block が loader に継がれていない (SIGCONT を含む。draft 4.10)。SIGUSR1 が在る = 「空にする」ではなく「driver が継いだ mask に戻す」。外れた時の message は印 `(m1) loader mask is` で始める。SM38 (`_restore_mask` を渡さずに loader を起動する) は mask に 8 つが入るので red (経路 (i) の launcher は 8 つを SIG_DFL に戻すので `HELD` は 8 つすべてで、draft 4.10 の follow-up でも期待値は変わらない)。event だけで、経過時間は見ない |
| **Q30** (interrupt) | J5: 終わり方に入った後に届いた止める signal でも run はその signal で終わる (draft 4.8。focused re-review 4 の IMP-A の窓、§4.3 の表の (c)) | scratch run を 1 つ足す (1 member、緑の `PASSING`、cap は H。Q27 と同じ tree)。scene は scratch の driver の写しの、終わり方の段 1 の `setrlimit` の文の**直前**に、自分に SIGTERM を送る 1 文を足す (fault injection。find は SM37 と同じ `setrlimit` の文で、tree にちょうど 1 回現れることを assert する。SM の表には載せない)。その SIGTERM は block されていて保留になり、その後に `attend` は呼ばれない (loop は終わっている) — 時刻に依らず「member は全部報告され、tmp は消え、終わり方に入った後に届いた止める signal」を作る。assert: (1) status が −15 (段 3 の unblock が届かせた。message は印 `(e1) status is` で始める)、(2) 出力に `GREEN` の行がある (報告は終わっていた)、(3) scene の `TMPDIR` (§4.4) が空。SM39 (段 3 の、N が無い側の unblock を落とす) は exit 0 で終わり (1) で red。**N がある側 — driver は必ず N で死ぬ (draft 4.9、MIN-3)**: interrupt の member の Q19 の経路 (i) の scene (pin 本体の run。run は足さない。job control の member の経路 (i) には当てない) にも同じ形の差し替えを当てる — 段 1 の `setrlimit` の文の直前に、自分に **SIGHUP** を送る 1 文 (find は同じ文)。経路 (i) の N は SIGINT で、SIGHUP は終わり方に入った後に保留になる 2 つ目の、違う止める signal。段 3 は N だけを unblock するので driver は SIGINT で死に、Q19 (1) は −2 (外れた時の message は印 `(e2) status is` で始める)。SM42 (N がある時も `HELD` のすべてを unblock する) は、保留の SIGHUP (1) と SIGINT (2) が同時に届き、番号の小さい SIGHUP で死ぬので −1 で red (届く順は kernel の規則: macOS は probe (E7)、Linux は §12 の 19)。event だけで、経過時間は見ない |
| **Q31** (jobcontrol) | J5: 述語は、渡された fd が「背景かつ `TOSTOP`」の端末の時だけ真で、読んでも signal を生まない (draft 4.9、PM 1652。draft 4.10 で fd ごとの形、PM 1653。§4.3 の「端末への書き込み」) | scratch run は足さない (driver を走らせない)。pin は小さい helper の process を 1 つ起動する (`start_new_session` で session の leader にする)。helper は pty を 1 組開いて slave を自分の制御端末にし (`TIOCSCTTY`)、子を 1 つ fork して別の process group に置く (同時に 2 process、probe (E5) と同じ形)。子は 3 つの停止 signal を block し、scene の scratch repository の driver の写しを module として load して (mode が `run` でないので設定の 2 文は走らない)、**述語 `_background_tostop(fd)` を fd を渡して直接呼ぶ** (draft 4.10、MIN-4: 述語は fd を引数に取るので、pin は driver の stdout・stderr を差し替えずに slave の fd を渡せる)。helper は前景の group (`tcsetpgrp`) と `TOSTOP` (`tcsetattr`) を切り替え (自分の SIGTTOU は SIG_IGN)、子は結果と、その時の自分の保留の集合を pipe で返す。assert: slave の fd について {背景, 前景} × {`TOSTOP` あり, なし} の 4 通りで述語が真なのは「背景かつあり」だけ、4 回とも保留が空 (読みは signal を生まない)。**fd ごと (IMP-B)**: 「背景かつあり」の状態のまま、pipe の fd と、`/dev/null` を開いた fd に対しては偽 (`os.tcgetpgrp` の `OSError` で偽になり、例外が抜けない) — 同じ時刻に slave の fd は真なので、述語が見ているのは渡された fd であって process の制御端末ではない。外れた時の message は印 `(p1) predicate is` で始める。子は最後まで止まらない (helper は子の終了を待って結果を読むだけ)。SM44 (述語から `TOSTOP` の条件を落とす) は「背景・なし」が真になり red。**pty が無ければ red (draft 4.10、MIN-3)**: `pty.openpty()` か `TIOCSCTTY` が `OSError` の時、pin はその error を理由に名指して fail する (`skipTest` しない)。この suite では skip は red (driver は `addSkip` を red と数える、PR-a plan) なので、draft 4.9 の「理由を書いて skip」は pty の無い環境で理由の見えにくい red になるだけだった。pty の無い環境でこの pin は緑にならない — macOS と `ubuntu-24.04` の runner で pty が使えることは §12 の 19 が実装の最初に確かめる。event だけで、経過時間は見ない。**主張の範囲**: Q31 は本物の述語を、Q28 (iii) は述語を差し替えた driver の応じ方を見る。どの `attend` がどの fd を渡すか (§4.3 の「書く fd」の表) は pin せず、§12 の 16 が tree で確かめる。本物の端末の下で本物の述語が driver を止めることの end-to-end は pin せず、実装の時に 1 度手で確かめて PR に記録する (§12 の 19) |
| **Q32** (jobcontrol) | J5: 再開が来ない group (orphaned) では、driver が自分に SIGTTOU を送るのは背景の区間に 1 回 (draft 4.10、§4.3 の「なぜ状態が要るか」) | scratch run を 1 つ足す (Q28 (iii) と同じ 6 member の tree、同じ述語の差し替え、cap は H)。**この scene だけ scratch run を新しい session で起動する** (`_launch` の既定の形、§4.4): scratch driver の group は orphaned で、kernel は driver への停止を捨てる (probe (G6))。差し替えをもう 1 つ当てる: `_pend_tostop` の 1 文 `os.killpg(os.getpgrp(), signal.SIGTTOU)` の**直前**に、file `sent` に 1 行足す 1 文 (fault injection。find はその 1 文で、tree にちょうど 1 回、§4.3 の「tree の形」。SM の表には載せない)。pid の file ができた後: pin は `tostop-mark` を置く → `sent` に 1 行できるのを cap まで待つ (driver は述語を読んで自分に送った。group が orphaned なので止まらない) → `release-c` を置く → `e-started` を cap まで待つ (`d` の起動は `release-c` より後 = 最初の送信より後で、`e` の起動の前に `attend` がもう 1 回ある、§4.3 の「1 周の形」) → `sent` が **1 行ちょうど**であることを assert (外れた時の message は印 `(t4) the driver sent itself SIGTTOU again with no continue` で始める) → driver に停止の報告が無いこと (`waitid(…, WSTOPPED \| WNOHANG)` が空) → 印を消し、driver の PID に SIGTERM を送って、status が −15、scene の `TMPDIR` が空であることを見る。SM41 (状態を見ない) は、`e` の起動の前の `attend` でもう 1 度送るので、`e-started` の時点で `sent` は 2 行以上 — `sent` の行は driver 自身が送る文の直前に同期に書くので、時刻に依らない。pin は assert の前に signal を 1 つも送っていないので、SM41 の run は §4.4 の即時の片付けを通る。event だけで、経過時間は見ない |
| **Q22** (interrupt) | J5: tmp の所有と削除の順 | Q19 の 4 つの run をそのまま使い (Q19 と同じ scene の結果に Q22 の assert を当てる。同じ tree の run を 2 度払わない)、加えて緑の run と red の run を 1 つずつ: (1) `b` の `os.getppid()` が pin の起動した PID と等しい (`exec`)。signal を送る前に callback の中で assert する。(2) `b` の handler が最初に書く印 (§6 の例外) で、自分の regime の directory (`PYTHONPATH` の先頭の親 = run の tmp) が存在したことを pin が assert。(3) driver が終わった後、その tmp が存在しない — 経路 (i)〜(iv) と、緑の run と、red の run のそれぞれで。**古い順を捕まえること**: bash が EXIT trap で tmp を消す形 (SM13) では、`b` の親は起動した PID (= bash) ではなくその子の driver なので、(1) が signal を送る前に偽になる (hang を待たない)。どれも経過時間ではなく event の有無 |

### §6.3 変異 (SM、DM と同じ形)

規則は PR-a plan §6.3 と同じ。id は draft 1 の番号を保つ。置き場は PR-a と同じ 1 つの表
`python_suites_fixtures.SM_MUTANTS` (id → (find, replace) の組)、適用は `mutated_driver`、判定は `DriverCase.assertMutantKilled`。
`278a6d62` の表の id (#916 は表を変えていない) は SM1・SM6・SM7・SM8・SM12・SM14・SM15・SM19・SM20・SM21・SM22 で、下の 33 個と重ならない (#917 の SM26 も重ならない。SM27 は退役、下の「SM にしないもの」)。
`mutated_driver` は file 全体 (bash 部を含む) に適用するので、bash 部の変異 SM13 も同じ表に載る。
*(rebase onto `003aaef3`, #917)*: driver は `scripts/python_suites_driver.py` に移ったので、適用は `mutated_texts` に
なった — 各 find を `scripts/python_suites_driver.py` と `scripts/python-suites.sh` のうちそれを含むちょうど 1 つに当てる
(2 つを合わせて 1 回だけ現れることを assert)。SM13 は bash の file に、他の行は driver の file に当たる。表は 1 つのまま。

この PR で要ること (`278a6d62` の tree から):

- `test_python_suites_member.py` の `test_SM_mutants_are_killed` は `list(SM_MUTANTS)` を PR-a の 11 個の列と比べている (閉じた
  列)。この PR はその列を広げるか、閉じた列の確かめを別の 1 か所に移す (どちらかは実装が選ぶ。表は 1 つのまま)。
  性質は 2 つで、別々に確かめる (draft 4.3、IMP-2):
  - **PR-b の 33 個の変異**は、それぞれ kill の test を pin file のちょうど 1 つに持つ (下の表の File 列。SM35・SM36 は driver、ほかは sched か interrupt か jobcontrol)。
  - **閉じた列**: `list(SM_MUTANTS)` が、すべての pin file の kill の test が名指す id の和に等しい (和は `PIN_FILES` の member の全体。draft 4.10 で jobcontrol が加わっても、確かめは和のまま 1 か所。helper module (`python_suites_scenes.py` を含む) は kill の test を持たず、和に id を足さない)。landed の置き場はそのまま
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

hang で殺す変異は SM2・SM17・SM24 の 3 つで、その run だけ cap = H_m (§6。SM9 は Q19 (3) の event で殺す、draft 4.3)。変異の scene は 1 つの
経路か run だけを回す (4 経路・3 経路を回すのは pin 本体)。**interrupt の member** (stage なしの `q19_scene`): Q19 で殺す変異 (SM9・SM13・
SM16・SM17・SM18) は経路 (ii)、SM23・SM25・SM37 は経路 (iv)、SM28・SM42 は経路 (i)、SM24 は Q22 の緑の run、SM32 は Q27 の run、SM39 は
Q30 の run。**jobcontrol の member** (stage 付きの `q19_scene`): SM29・SM30・SM33・SM38・SM43 は経路 (i)、SM31・SM34 は経路 (ii)、SM40・
SM45・SM46 は経路 (iii)、SM41 は Q32 の run、SM44 は Q31 の scene。SM35・SM36 は G15 の run (driver の pin file)。draft 4.6 の 9 つと
draft 4.7 の SM37 と draft 4.8 の SM38・SM39 と draft 4.9 の SM40〜SM44 と draft 4.10 の SM45・SM46 はどれも hang ではなく event で殺す
(cap は H のまま。hang で殺す変異は 3 つのまま)。どの変異の run も scratch の loader を残し得るので、§4.4 の cleanup が scene の run
ごとに後始末する。**signal を送る前に red が決まる run (SM13・SM23・SM25・SM38・SM40・SM41) は、`_launch` が猶予を待たずに scratch
driver の group を SIGKILL する** (§4.4、draft 4.10、PM 1653 (5) の case 4)。kill の判定は変わらない (下の表の理由の引数)。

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
| SM25 | 起動時に SIG_IGN を継いだ止める signal も扱う (draft 4.5、MIN-3。draft 4.10 の follow-up の形: 設定の文 1a の条件を外し、8 つすべてを `HELD` に入れる — 無視を継いだ signal も block され、文 2 が SIGINT を SIG_DFL にする。draft 4.8 の形は「文 2 の条件を外す」で、条件が 1a の 1 か所になったので置き直した) | Q25 (経路 (iv) の scene。印 (d1) で block の集合に SIGHUP があるので、signal を送る前に red。macOS では block した SIG_IGN の signal は保留にならず (A3)、振る舞いでは正しい driver と区別できないので、判定は block の集合の印。kill の判定は (d1) の印の message (`(d1) SIGHUP is blocked though inherited as ignored`) で、`assertMutantKilled` の理由の引数で見る (構文の誤りや別の assert の red では数えない、実装前の曖昧点 5)。event で cap は H。片付けは SM23 と同じ即時の SIGKILL) | interrupt |
| SM24 | 止める手順で生きている loader の group だけに signal を送る (終わった loader の group を飛ばす、PM 1645) | Q26 (Q22 の緑の run、cap = H_m。残した子が居なくならず `hung: leftover child` で red。子は §4.4 の後始末が止める) | interrupt |
| SM28 | 終わり方で最初の止める signal を自分に送らず、`128 + N` で exit する (draft 4.5 の形、PM 1650 (1)) | Q19 (1) (経路 (i) の scene、status が 130 で −2 でない。event で cap は H) | interrupt |
| SM29 | job control の停止で loader の group に SIGSTOP を送らず、driver だけが止まる | Q28 (i) (経路 (i) の scene、driver が止まっている間に `b`・`c` が `tick` を見て `ran-*` を書く。event で cap は H。`_launch` の中断経路の SIGINT → SIGCONT で driver は止める手順を走らせて終わる) | jobcontrol |
| SM30 | 再開で loader の group に SIGCONT を送らない | Q19 (3) (経路 (i) の scene、Q28 (i) の後。止まったままの `b` は SIGINT を処理できず、猶予の後の SIGKILL で終わるので印が無い。event で cap は H) | jobcontrol |
| SM31 | 止める手順の猶予の loop が `attend` を呼ばない (scheduler の loop だけが呼ぶ。draft 4.8 の形) | Q28 (ii) (経路 (ii) の scene。猶予の間に pin が送った SIGTTOU は保留のまま残り、応じるのは猶予の後の SIGKILL と reap の直後の `attend` (S2、draft 4.9) なので、driver が止まった時に SIGINT を無視する子はもう居ない → Q28 (ii) の「その子が居なければ即座に red」。draft 4.8 の本文の理由 (「段 3 で止まる」) は誤りだった (focused review of `4145d349` の MIN-2): 経路 (ii) は N = SIGTERM なので段 3 は N だけを unblock し、S2 の無い draft 4.8 の形では driver は止まらずに −15 で死んで、Q28 (ii) の「止まらずに終わったら red」で殺された。どちらの形でも Q28 (ii) で red。event で cap は H) | jobcontrol |
| SM32 | bash 部が `exec` の前に run の directory を作る (draft 4.5 の順、PM 1650 (3)) | Q27 (2) (scene の `TMPDIR` に directory が残る。event で cap は H) | interrupt |
| SM33 | SIGSTOP を生きている loader の group にだけ送る (終わった loader の group を飛ばす。SM24 の job control 版) | Q28 (i) (経路 (i) の scene、`a` が残した子が `tick` を見て `ran-a-child` を書く。event で cap は H) | jobcontrol |
| SM34 | job control の停止 signal の集合 `JOB_SIGNALS` から SIGTTOU を外す (draft 4.6、driver の決定。draft 4.8: 外れた SIGTTOU は block されない) | Q28 (ii) (経路 (ii) の scene。SIGTTOU が既定の動作で driver だけを止め、SIGINT を無視する子が `tick` を見て `ran-*` を書く。event で cap は H) | jobcontrol |
| SM35 | guard の copy の失敗で止まらずに走る (fail open、PM の条件 (a)) | G15 (1)・(3) (exit が 1 でなく、`member(s) in` の行が出る。event) | driver |
| SM36 | guard の copy の失敗で、作った tmp を消さずに exit 1 (PM の条件 (a)) | G15 (4) (scene の `TMPDIR` に directory が残る。event) | driver |
| SM37 | 終わり方の段 1 (`RLIMIT_CORE` の soft を 0 にする、§4.3。focused re-review 4 の IMP-A から signal に依らず毎回) を落とす (draft 4.7、IMP-1。置き換えは `setrlimit` の文を `pass` にし、構文を保つ、focused re-review 2 の MIN-D) | Q25 (経路 (iv) の scene。launcher が soft を 1 にしているので、(d2) の印の soft が 1 のままで red。kill の判定は (d2) の印が soft = 1 であることで、`assertMutantKilled` の理由の引数 `(d2) RLIMIT_CORE soft is 1` で見る (どれかの red では数えない、実装前の曖昧点 5)。段 2・3 は残るので (d2) の disposition と block の組は正しい driver と同じ。SIGQUIT は block の下で `attend` が取り、終わりは差し替えた `os._exit` なので、どの process も SIGQUIT で死なない (§6 の「crash report を作らない」)。event で cap は H) | interrupt |
| SM38 | loader を、継いだ mask に戻さずに起動する (`Popen` に `_restore_mask` を渡さない。draft 4.8) | Q29 (job control の member の経路 (i) の scene。`b` の mask に driver の 8 つが入り、signal を送る前に red。kill の判定は印 `(m1) loader mask is` を理由の引数で見る。event で cap は H。signal を送る前の red なので `_launch` は猶予を待たずに SIGKILL する (§4.4、draft 4.10。draft 4.9 までは、SIGINT を block したままの loader が猶予を使い切っていた)。残った loader は §4.4 の後始末が止める) | jobcontrol |
| SM39 | 終わり方の段 3 で、N が無い時に unblock しない (保留の止める signal を届かせずに exit する。draft 4.8、§4.3 の表の (c)) | Q30 (1) (status が 0 で −15 でない。kill の判定は印 `(e1) status is` を理由の引数で見る。event で cap は H) | interrupt |
| SM40 | `_settle` が述語を読まない (`_pend_tostop(fds)` の呼び出しを `pass` にする。`attend` の 4 と応じ方の 4 が通る 1 か所。draft 4.9、PM 1652。draft 4.10 で置き場が `_settle`) | Q28 (iii) の (s1) (経路 (iii) の scene。印を置いても driver は止まらず、`release-c` の後に loop が回って `e` が始まる。kill の判定は印 `(t1) the loop went round without stopping` を理由の引数で見る。hang ではなく event で、cap は H。signal を送る前の red なので `_launch` は猶予を待たずに SIGKILL する、§4.4) | jobcontrol |
| SM41 | `_pend_tostop` が「この背景の区間で送った」の状態を見ない (述語が真なら毎回 SIGTTOU を送る。draft 4.9) | Q32 (orphaned の group の run。driver は止まらず、再開も来ないので、次の `attend` でもう 1 度送り、`e-started` の時点で `sent` が 2 行以上。kill の判定は印 `(t4) the driver sent itself SIGTTOU again with no continue` を理由の引数で見る。event で cap は H。signal を送る前の red で、即時の SIGKILL。draft 4.9 の殺し方 (Q28 (iii) で「印を置いたままの SIGCONT の後にもう 1 度止まる」を red と見る) は取れない: draft 4.10 の正しい driver は SIGCONT で状態を戻してもう 1 度止まるので、再開のある group では SM41 は正しい driver と同じに振る舞う) | jobcontrol |
| SM42 | 終わり方の段 3 で、N がある時も `HELD` のすべてを unblock する (draft 4.9、MIN-3。「driver は必ず N で死ぬ」を壊す) | Q30 の N がある側 = Q19 (1) (interrupt の member の経路 (i) の scene。段 1 の直前に保留になった SIGHUP が SIGINT と同時に届き、status が −1 で −2 でない。kill の判定は印 `(e2) status is` を理由の引数で見る。event で cap は H) | interrupt |
| SM43 | job control の応じ方の unblock と block が `JOB_HELD` (draft 4.10 の follow-up。それまでは `JOB_SIGNALS`) ではなく `HELD` のすべてを対象にする (draft 4.9、MIN-4) | Q19 (2) (job control の member の経路 (i) の scene、Q28 (i) の「SIGINT → SIGCONT」の再開。止まっている間に保留になった SIGINT が再開の時に既定の動作で driver を終わらせ、止める手順も報告も走らない。status は −2 で (1) は通り、`interrupted` の行が無い (2) で red。kill の判定は印 `(q2) no interrupted line` を理由の引数で見る。event で cap は H。止まったままの loader は §4.4 の後始末が止める) | jobcontrol |
| SM44 | 述語から `TOSTOP` の条件を落とす (背景なら真。draft 4.9) | Q31 (「背景・`TOSTOP` なし」が真になる。kill の判定は印 `(p1) predicate is` を理由の引数で見る。event) | jobcontrol |
| SM45 | `_settle` が保留の SIGCONT を読んでも状態「この背景の区間で送った」を戻さない (SIGCONT は取る。draft 4.10、PM 1653) | Q28 (iii) の (s2) (経路 (iii) の scene。印を置いたままの SIGCONT の後、driver はもう 1 度止まらずに loader を再開し、loop が回って `e` が始まる = draft 4.9 の (δ) の振る舞い。kill の判定は印 `(t2) driver ran on in the background after it was continued` を理由の引数で見る。event で cap は H。callback が印を消し、`_launch` の中断経路の SIGINT → SIGCONT が止める手順を走らせる) | jobcontrol |
| SM46 | `_settle` が、止める signal を取ったか保留にある時も `_pend_tostop` を呼ぶ (条件を落とす。draft 4.10、IMP-A、PM 1653 (a)) | Q28 (iii) の (s5) (経路 (iii) の scene。SIGHUP が保留のまま再開した driver が、応じ方の 4 でもう 1 度自分に SIGTTOU を送って止まる。kill の判定は印 `(t3) driver stopped with a stop signal pending` を理由の引数で見る。event で cap は H。callback が印を消し、`_launch` の中断経路の SIGINT → SIGCONT で driver は再開して止める手順を走らせる) | jobcontrol |

**SM にしないもの (draft 4.6)**:

- **SM27 は退役 (番号を再利用しない)**: 実装の commit `fd5e18cb` が足した変異 (`run ROOT TMP` が TMP を、自分の作った directory で
  なくても消す) は、その guard (`os.path.realpath(tmp)` が driver 自身の写しの 2 つ上の directory = bash が作った tmp と等しい時だけ消す) と kill の test (`scripts/test_python_suites_driver.py`
  の `test_SM27_mutant_is_killed`) とともに、(3) と同じ実装の commit で外す (driver の決定)。同じ scene を使う対の test
  `test_P5c_a_foreign_tmp_directory_is_left_alone` と、2 つが共に呼ぶ `foreign_tmp_scene` (どれも `scripts/test_python_suites_driver.py`、
  `66a0b88f` で 688〜715 行の 28 行) も同じ commit で外す (draft 4.7、MIN-6): scene は `run ROOT TMP` の形で driver を直接呼ぶので、
  TMP を引数に取らない `run` では成り立たず、守る性質 (作っていない directory を消さない) は下の構造で成り立つ。(3) の後の `run` は TMP を引数に取らず、
  消すのは自分の `mkdtemp` が返した path だけなので、「作っていない directory を消さない」は構造で成り立ち、壊す変異の find が
  残らない。SM27 の番号は後の変異に使わない (記録の読み違いを避けるため)。
- **SIGTTIN を集合から外す変異**: 置かない。SIGTTIN は SIGTSTP・SIGTTOU と同じ 1 つの集合 (`JOB_SIGNALS`)・同じ block・同じ応じ方を通り、集合の
  要素ごとに違う code は無い (§4.3)。Q28 の 2 つの stage は SIGTSTP と SIGTTOU を送るので、集合を読まない形と SIGTSTP だけを扱う形は
  殺される。残るのは集合の定数から SIGTTIN だけが落ちる形で、それを殺すには 3 つ目の stage が要る (経路 (iii) か (iv) に足す)。
  集合を 1 つの定数に置き、header の INTERRUPTION が 3 つを名指すこと (§12 の 5) で保つ。
- **本物の端末の下の end-to-end (draft 4.9。draft 4.8 の「端末への書き込みから生じる SIGTTOU」を置き換えた)**: 置かない。背景 +
  `TOSTOP` の下で driver の run 全体を走らせる pin には、pty の session の中の scratch run (driver・loader・helper) が要る。性質は
  2 つに分けて pin する: 述語そのもの (Q31・SM44、本物の pty) と、述語が真の時の応じ方 (Q28 (iii)・Q32・SM40・SM41・SM45・SM46、述語を差し替えた
  driver)。2 つをつなぐのは `_pend_tostop` の 1 文で、end-to-end は実装の時に 1 度手で確かめる (§12 の 19)。
- **応じ方の 4 (再開の直後の読み直し) と静止点 S1・S2 を落とす変異 (draft 4.9)**: 置かない。落とした driver も次の `attend` (50 ms
  + 1 周の後) で同じ保留と述語を読んで止まるので、差は「その 1 周の間 loader が走り、出力が出たか」だけで、区別には 1 周の中の時刻が
  要る (§6 の時間の規則)。§12 の 16 が tree で確かめる (`_settle` を呼ぶ所は 2 つ、`_pend_tostop` を呼ぶ所は `_settle` の 1 つ、
  `attend` を呼ぶ所は 4 つ)。
- **`attend` が渡す fd を取り違える変異 (draft 4.10、IMP-B)**: 置かない。「L1・L2・S1 で stderr も読む」「S2 で stderr を読まない」を
  殺すには、stdout と stderr が別々の端末・非端末である scratch run が pty の session の中に要る (上の「本物の端末の下の
  end-to-end」と同じ理由)。述語が渡された fd だけを読むことは Q31 が pin し、どの `attend` がどの fd を渡すかは §12 の 16 が tree で
  確かめる (§4.3 の「書く fd」の表のとおり、`sys.stderr` の fd を渡す `attend` は S2 の 1 つで、条件付き)。
- **SIGCONT の取り方 (unblock → block の 2 文) を `sigwait` にする変異、SIGCONT を述語の後に読む変異 (draft 4.10)**: 置かない。前者は
  `sigpending` と `sigwait` の間に停止 signal が届いた時だけ、後者は 1 周の中の出力の有無だけが違い、どちらも区別に時刻が要る。
  §12 の 16 が tree で確かめる (`sigwait` に渡すのは止める signal だけ、`_settle` の文の順)。
- **取り除いた機構を狙う変異 (draft 4.8)**: 無い。draft 4.7 の handler・記録だけの flag・記録の読みの順・handler が呼ぶものの規則
  には SM が無く (§12 の 16 の tree の確かめだけだった)、機構ごと無くなったので、落とす SM も無い。SM23・SM25・SM31・SM34・SM37 は
  同じ性質を新しい機構の上の形に書き直した (上の表)。足したのは新しい機構が負う 2 つ: 子に継がれる mask (SM38) と、終わり方の
  unblock (SM39)。
- **保留が集合であることの 2 つ (同じ番号の畳み込み、1 周の中の違う番号の順、§4.3 の非主張)**: 置かない。区別には 50 ms の中の
  2 つの signal の時刻が要る (§6 の時間の規則)。
- **`attend` を reap の間や loader の起動の間に呼ぶ形、handler を足す形**: 変異にしない。§12 の 16 が tree で確かめる (`attend` を
  呼ぶ所は 4 つ — 2 つの loop の先頭と静止点 S1・S2、1 周に 1 回で先頭だけ、`signal.signal` は 2 つ、`threading` なし)。

---

## §7 Layering check / scope

**VM host/ / ECS-native**: 対象外 (`crates/` に触れない)。

**変更する file** (実装 PR の `git diff --name-only origin/main...HEAD` の見込み): `scripts/python-suites.sh`、
`scripts/test_python_suites_sched.py` (NEW)、`scripts/test_python_suites_interrupt.py` (NEW)、`scripts/test_python_suites_jobcontrol.py` (NEW、draft 4.10)、`scripts/test_python_suites_member.py` (Q14 の `PYSUITES_JOBS` の明示と `=2` の形、
Q17 (c2) の確かめ方の置き換えと、その landed の comment を §6.1 の Q17 の行に向け直すこと、Q21 の jobs 行、SM の閉じた列、§6.3)、
`scripts/python_suites_fixtures.py`、`scripts/python_suites_scenes.py` (NEW、helper module。draft 4.10 の follow-up)、`scripts/test_python_suites_driver.py` (G15・G16、P6 の helper の対照)、`.github/workflows/ci.yml` (comment だけ)、
`docs/plans/2026-07-citation-hygiene-Aiii-suite-scheduler.md` (改訂注記)、この memo と umbrella (landing の記録)。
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
signal (§4.3 の 8 つ) で、猶予と報告が runner の kill より先に済む。設計は変えず、§2 の J5 × J8 の行が CI の cancel でも成り立つことの記録に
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
run id、end-to-end の秒、jobs 行の J、`ceil(4 x t min) = k, not above 24, so the value stays 24` (§8.1 の見込みは k ≈ 19〜21、draft 4.10。draft 4.2 の時点では 16〜17。
余裕は小さいので、R4 の t が 6 分を越えれば (k ≥ 25) raise-only の規則どおり上げる)。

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
幅は PM 1640 が答えた (§8.2)。(2) (draft 4.9 の (δ)、SIGCONT を 8 つ目の signal にするか) は **PM 1653 が採った** (§4.3 の「SIGCONT の
読み」。draft 4.9 が「probe していない」と書いた block した SIGCONT の保留の規則は probe (G1)〜(G5) で確かめた)。

(3) (draft 4.10、scope、§7。fixtures の見込みの上端が 1000 行に届く) は閉じた: driver が seam を先に採ると決めた (draft 4.10 の follow-up。
中断の scene の builder は helper module `scripts/python_suites_scenes.py`、§4.6・§7)。

**driver への問い**: 0 件。draft 4.1 の 1 件 (sched の pin を複数の member の file に割るか) は driver が決めた (draft 4.2): cohesion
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

**1 件 (slot の草稿、PM が登録する)**。この program は admission の分割を提案しない (umbrella §0 の案 (C) の棄却と別の話で、
分割は member の file を割る member 側の PR。§12 の 8)。下限を下げる道の受け側として次を置く:

- **`#11-tools-test-admission-floor`** — Defect: J 並列の後、`tools` job の member の wall の下限は最長の member で、
  admission (`.claude/tools/githooks/test_githooks_admission.py` の `test_h12_start_form` が回す `H12_ROWS` の行列) が
  その候補。**Trigger**: 測定した `tools` job の run (end-to-end) で、admission の time 行がその run の最長の time 行 (critical
  path) で、かつ run の wall が admission の time 行の 1.2 倍以下の時 (= admission で下限に届いている。§12 の 3 と同じ基準)。
  draft 4 の固定値 170 s (= Linux の J = 2 の見積りの wall) は、新しい pin の member が J = 2 の critical path に乗って見積りが約 278 s
  (draft 4.1、1 本) / 約 233 s (draft 4.2、2 本に割った後) になった (§8.1) ので根拠を失った。値ではなく「admission が critical path の member で、wall がそれで決まっている」
  ことを測った run で見る形に置き換えた。**Owner**: CI/tools lane (割るのは githooks の member の PR)。
  **Re-eval-date**: 2027-03-31。

**範囲の明示 (slot にしない)**: §4.4 の cleanup の残る範囲 (記録した group の ID の再利用、秒の窓) も同じ種類。§4.3 の限界 4 つ (group を離れた子孫、driver への SIGKILL、driver への SIGSTOP、`stty tostop` の残り — 1 周の窓・止める signal が終わらせる run の報告・orphaned の group) は guard の stated limit と同じ種類の「範囲の明示」で
(終わった loader の group の ID の再利用は §4.3.1 が、起動の窓は §4.3 (draft 4.6) が構造で閉じたので limit に入らない。job control の
停止 3 つは §4.3 が直したので limit に入らない)、slot にしない (前者を直す機構は member の側にあり、admission は既に自分で止めている。
SIGKILL と SIGSTOP は block も読みもできない signal の性質、`stty tostop` の残りは SIGTTOU を block する機構 (PM 1652 の form P)・「止める signal が先」(PM 1653 (a))・kernel が orphaned の group を止めないことの帰結。draft 4.9 の (δ) は PM 1653 が SIGCONT の読みで閉じた)。

---

## §12 Exit criterion

1. **Green**: `bash scripts/python-suites.sh` が pin の interpreter で緑 (§8.2 の R1〜R3)、`tools` job が緑 (R4)。
2. **pin**: §6.1 の変更 (G15・G16 を含む) と §6.2 の Q15・Q16・Q19・Q20・Q22・Q25・Q26・Q27・Q28・Q29・Q30・Q31・Q32 が緑、§6.3 の 33 の変異が全部殺される。
   新しい pin は 3 本の member (draft 4.10): `scripts/test_python_suites_sched.py` に Q15・Q16・Q20 と SM2・SM3・SM4・SM5・SM10・SM11、
   `scripts/test_python_suites_interrupt.py` に Q19・Q22・Q25・Q26・Q27・Q30 と SM9・SM13・SM16・SM17・SM18・SM23・SM24・SM25・SM28・SM32・
   SM37・SM39・SM42、`scripts/test_python_suites_jobcontrol.py` に Q28・Q29・Q31・Q32 と SM29・SM30・SM31・SM33・SM34・SM38・SM40・SM41・
   SM43・SM44・SM45・SM46。3 本とも `PIN_FILES` (P6) と header の pins の段落にある。helper module `scripts/python_suites_scenes.py` も `PIN_FILES` にあり (member ではない)、header の pins の段落が helper として名指す。SM35・SM36 の kill は
   `scripts/test_python_suites_driver.py` (G15)。PR-b の 33 個の変異はそれぞれ kill の test を pin file のちょうど 1 つに持つ。それとは別に、閉じた列 `list(SM_MUTANTS)` が全 pin file の
   kill の test が名指す id の和に等しいことを 1 か所で確かめる (landed の置き場 — SM1 は member と regime、SM8 は regime、SM12 は
   driver — は変えない。§6.3、draft 4.3)。
3. **下限**: R1 の wall ≤ 1.2 × 同じ run の最長の time 行。
4. **§5 行 9 が live tree で 0 件**: R1〜R3 が緑 (umbrella §9 FQ1 は「書き込みなし」で閉じた)。
5. **header**: step 4 と INTERRUPTION の文言が §4 の案文どおり。
6. **tree**: bash 部の最後の行が `exec python3 -I "$root/scripts/python_suites_driver.py" run "$root"` で、bash 部に `mktemp -d` も `cp` も
   無い (bash が作る一時の物は `pin_err` だけで、`exec` の前に消える)。driver は 8 つの signal を module の最初の文で block し (§4.3 の設定の文 1)、tmp を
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
9. **Q17 (c2) (IMP-1)**: §6.1 の Q17 の行の event の確かめ (scratch の driver が返った後、各 loader の pgid = PID で、その
   process group が全部居ない) が緑で、再 bind の確かめは tree に無い。`scripts/test_python_suites_member.py` の (c2) の comment が
   「decided at PR-b's plan-review」ではなく §6.1 の Q17 の行を指している。
10. **時間の規則 (IMP-3、draft 4.1 の IMP-A・MIN-1)**: §6.2 と §6.1 の pin の正しい driver の経路に経過時間の assert が無く、
    正しい経路の時間の上限は H (120 s) だけ。hang で殺す変異 (SM2・SM17・SM24) の run だけ cap = H_m (20 s) で、その kill は `hung: <待ちの
    名前>` の message を見る。ほかに時間の上限は 2 つあり、どちらも経過時間の assert ではない (draft 4.3、MIN-d): (a) H_m は変異の
    run にだけ使い、尽きることが期待する失敗 (kill) で、正しい経路の verdict に入らない。(b) scratch の member の自分の上限 = cap
    の 2 倍 (来ない印を待つ `b`・`c` と、経路 (ii) の SIGINT を無視する子、§4.4) は backstop で、正しい driver では signal と
    SIGKILL が先に来るので尽きず、尽きても pin の verdict を緑にも red にもしない (pin が見るのは event だけ)。経過時間に依る例外は Q19 (3) / Q22 (2) の 1 つ (`b` の handler が猶予の中で最初に印を書く) だけで、
    外れた時は Q19 (3) を名指して red。
11. **後始末 (draft 4.1、IMP-B)**: scratch run を起動する sched・interrupt・jobcontrol の pin は、scratch の member が書いた pid・pgid を記録し、
    scene の run ごとに (`finally` で) 記録した group に SIGKILL を送り、各 `_launch` の後に居ない group を記録から外す (名前の
    pattern を使わない。helper は fixtures に 1 つ、§4.6。draft 4.3、MIN-a・MIN-b)。確かめ: 3 つの pin の
    file をそれぞれ (変異の kill を含めて) 走らせた後、記録した group が 1 つも存在しない (`os.killpg(pgid, 0)` が `ProcessLookupError`。孤児の reap を H まで
    待つ)。
12. **pid と印の file (draft 4.1、MIN-2・MIN-4)**: この PR の scene の pid と印の file が一時名 + `os.replace` で書かれ、Q17 (c2)
    が `killpg(pid, 0)` の前に pgid = PID を assert している。
13. **止める signal と終わり方 (PM 1644、PM 1650 (1)。draft 4.8 の機構、PM 1651)**: driver の止める signal の集合 `STOP_SIGNALS` が
    SIGINT・SIGTERM・SIGHUP・SIGQUIT の 4 つで、継いだ SIG_IGN の signal は扱われない (block されず、保留にならない: 設定の文 1a が disposition を先に読み、SIG_IGN でない止める signal・停止 signal と SIGCONT だけを `HELD` に入れる。driver が disposition に触れる
    のは設定の文 2 だけで、SIGINT が `HELD` に無ければ触れない)。header の INTERRUPTION が §4.3 の案文どおり。Q25 が緑で SM23・SM25 が
    殺される。driver は最初に取った止める signal で自分を終わらせる (返った時だけ `128 + N`)。**終わり方の 4 段**: どの終わり方
    (GREEN・RED・copy の失敗・例外・中断) も、tmp の削除と flush の後に同じ順で `RLIMIT_CORE` の soft を 0 (signal に依らず毎回) →
    N があれば送り直しの 1 文 → unblock (N があれば N だけ、無ければ 8 つ) → 原因ごとの exit を走らせ、この順を外れて終わる経路が
    tree に無い。例外で終わる run は、片付けの後に driver が traceback を stderr に best-effort で出し、4 段を通って exit 1 (投げ直す
    枝が tree に無い)。Q19 (1) は経路 (i)〜(iii) で −N を期待し、SM28 が殺される。Q30 が緑で SM39 が殺される (終わり方に入った後の
    止める signal)。Q19 (1) の経路 (i) が段 1 の直前の SIGHUP の差し替えの下で −2 で、SM42 が殺される (N がある時、driver は必ず N で
    死ぬ。draft 4.9、MIN-3)。tree の形 (draft 4.9): driver が自分に届く signal を送る文は 2 つで形が違う — 送り直し (`os.kill(os.getpid()` が
    tree にちょうど 1 回で、§6 の (d2) の find。driver の `os.kill(` はこれだけ) と、`_pend_tostop` の 1 文 (`os.killpg(os.getpgrp()` が
    tree にちょうど 1 回、送るのは SIGTTOU だけ)。終わり方に signal ごとの分岐は無い。4 段を通らない終わり方は usage の誤り (設定の
    文 1 の条件が argv の `run ROOT` の形で、それ以外は block の前に終わる)・文 1 より前の死・SIGKILL だけで、4 段の前の flush は
    `OSError` を握る (draft 4.9、MIN-6)。経路 (iv) の launcher は soft を 1 にし、(d1) の印で 0 でなく (d2) の印で 0、(d1) の印で
    block の集合が SIGINT・SIGHUP を除く 6 つちょうどで、SIGTERM・SIGQUIT が SIG_DFL かつ SIGINT・SIGHUP が SIG_IGN であることを Q25 が見て、段 1 を落とす SM37 が
    soft = 1 で殺される。どの scene も SIGQUIT を unblock した driver に SIGQUIT を送らない (§6 の「unblock の後の SIGQUIT」)。
    `assertMutantKilled` の理由の引数が `hung=` を置き換えた 1 つの引数で、理由の文字列は scene が組み立てる印 (MIN-c)。
14. **終わった loader の group (draft 4.4、PM 1645)**: driver は loader を止める手順の後まで reap せず (終わりは `WNOWAIT` で見る)、
    中断でも正常な終わり方でも「起動した loader の group すべて」に止める手順を当ててから tmp を消す。`run` に `killpg(pgid, 0)`
    の probe で group を選ぶ段が無い。Q26 が緑で SM24 が殺される (残した子の消滅の待ちは scene の本体で、後始末の前)。
15. **draft 4.5 (`229249f7` の再 review)**: 記録した group への `killpg` は `ESRCH` と `EPERM` を無視し、猶予の終わりは `waitid`
    (`WNOWAIT`) で読む (IMP-1)。Q16 は member `c` の開始の印を待つ event だけの形で、SM4・SM5 が毎回の run で殺される (IMP-2)。
    driver は止める手順の前に `Popen.poll` / `wait` / `send_signal` を呼ばない (MIN-6)。interrupt の scene は scratch の driver の
    `TMPDIR` を scene の directory の下に向ける (MIN-9)。§10 の分割の問いに PM の答えがある (MIN-8)。
16. **signal の機構は 1 つ (draft 4.8、PM 1651。PM 1650 (2)・(3) の振る舞いを載せる。draft 4.10 で SIGCONT と fd、PM 1653)**: tree で確かめる —
    (a) driver の module の最初の 2 文 (`run` の時だけ) が、`HELD` の計算 (設定の文 1a: `STOP_SIGNALS` + `JOB_SIGNALS` のうち `signal.getsignal` が SIG_IGN でないものと SIGCONT。driver の側の `signal.getsignal(` はこの 1 つで、`HELD` と `JOB_HELD` に代入する文は 1 つずつ。draft 4.10 の follow-up) と、その `HELD` の
    `signal.pthread_sigmask(signal.SIG_BLOCK, …)` で、その返り値を控えている。(b) driver の側 (`load` の外) の `signal.signal(` の
    呼び出しは 2 つだけ: 設定の文 2 (SIGINT、`HELD` にある時だけ SIG_DFL) と `run` の冒頭の SIGCHLD。handler として渡される関数が
    無く、`_Stop`・`_on_stop_signal`・記録だけの flag (`responding` など) が無い。(c) `signal.sigpending` と `signal.sigwait` は
    `attend` と、それだけが呼ぶ `_settle` の中だけにあり、`signal.sigpending()` の読みはどれも `& HELD` の形で、`sigwait` に渡すのは止める signal だけ (job control の停止も SIGCONT も
    `sigwait` しない)。(d) `attend` を呼ぶ所は
    4 つ (draft 4.9): scheduler の loop と猶予の loop の先頭 (L1・L2。1 周に 1 回、先頭だけ)、最初の出力の直前 (S1、`attend([], fds)`)、片付けの全 loader の reap の
    直後・その終わり方の出力の前 (S2、`attend([], fds)`)。loader の起動 (`Popen` から `loaders` への追加まで)・止める手順の SIGKILL と reap・
    報告・tmp の削除の間に呼ぶ所が無く、S1 より前に stdout・stderr に書く文が無い (S1 より前に決まった失敗の行は S2 の後)。
    **(d2) `fds` (draft 4.10、IMP-B)**: L1・L2・S1 が渡すのは stdout の fd だけ。stderr の fd を渡す `attend` は S2 の 1 つで、その
    終わり方が stderr に書く時 (guard・自分の copy の失敗、例外) だけ。L1〜S1 の間に driver が stderr に書く文が無い。
    (e) job control の応じ方は SIGSTOP → `JOB_HELD` の unblock → block → 保留の読み直しと `_settle` (保留があれば unblock に
    戻る) → SIGCONT の文の列で、応じ方の中に signal を送る文は loader の group への SIGSTOP・SIGCONT だけ。猶予の loop は `attend` の
    返り値を締め切りに足す。(e2) 述語 `_background_tostop(fd)` は渡された fd の `os.tcgetpgrp`・`os.getpgrp`・`termios.tcgetattr`
    だけを呼び (`tcsetattr`・`tcsetpgrp` が tree に無い)、`os.tcgetpgrp` が先で、握る例外は `(OSError, termios.error)` (draft 4.10、
    MIN-2)。`_settle` を呼ぶ所は `attend` の 3・4 と応じ方の 4 の 2 つ、`_pend_tostop` を呼ぶ所は `_settle` の 1 つで (送るのは SIGTTOU が `HELD` にある時だけ)、「この背景の
    区間で送った」の状態を書くのは `_pend_tostop` と `_settle` (SIGCONT を読んだ時) だけ。**`_settle` の中は「SIGCONT (あれば unblock →
    block の 2 文で取り、状態を戻す) → 止める signal を取っておらず保留にも無い時だけ `_pend_tostop` → 保留の読み直し」の順** (draft 4.10、
    PM 1653)。`attend` の中は「保留を読む → 止める signal → `_settle`」の順。(f) `_restore_mask` を渡す `Popen` は loader の
    起動の 1 つで、`git` の helper は渡さない。`run` に `except subprocess.CalledProcessError` の枝が無い。(g) driver が `threading` を
    import しない。(h) `pthread_sigmask` の呼び出しは 7 つ: 設定の文 1、`_restore_mask`、応じ方の unblock と block、`_settle` が SIGCONT を
    取る unblock と block、終わり方の段 3。
    Q28 ((i)・(ii)・(iii) の (s1)〜(s5)) が緑で SM29・SM30・SM31・SM33・SM34・SM40・SM43・SM45・SM46 が殺される (SM40・SM45・SM46 は (t1)・(t2)・(t3) の印で、hang では
    なく event)。Q32 が緑で SM41 が (t4) の印で殺される。Q31 が macOS と `ubuntu-24.04` で緑で SM44 が殺される (pty が無ければ skip ではなく、理由を名指した red)。Q29 が緑で SM38 が殺される。`_launch` の中断経路は
    SIGINT の後に SIGCONT を送り、signal を送る前に red が決まった run は猶予を待たずに SIGKILL する (§4.4)。Q19 の scene は pin の session の中の新しい process group で scratch run を起動し (Q32 だけ新しい session)、scratch の launcher は
    8 つを SIG_DFL に戻して mask を `SIG_SETMASK` でちょうど決める (空。job control の member の経路 (i) だけ `{SIGUSR1}`、draft 4.9、MIN-5)。(3) Q27 が緑で SM32 が殺される (Q27 の差し替えは設定の文 1b の直前で、
    find はちょうど 1 回)。G15・G16 が §6.1 の形 (exit 1 ちょうど、今の文言、`member(s) in` なし、scene の `TMPDIR` が空) で緑で、
    SM35・SM36 が殺される (PM の条件 (a))。実装の commit `fd5e18cb` の rmtree の guard・SM27・その kill の test は (3) と同じ実装の
    commit で外れていて、`SM_MUTANTS` に SM27 が無く、後の変異もその番号を使っていない。
17. **crash report (draft 4.6、PM の条件 (b))**: §6 の「crash report を作らない」のとおり、どの scene も core を書く signal を既定の
    動作のままの process に送らない。Q25 の経路 (iv) は差し替え (d1)・(d2) で判定し、SM23・SM25 は signal を送る前に red になり、SM37 は (d2) の soft で red になる
    (どちらも SIGQUIT で死ぬ process は無い)。pin が SIGQUIT を送る相手は、(d1) の印で SIGQUIT を block していると確かめた driver だけ (draft 4.8)。`scripts/test_python_suites_jobcontrol.py` に SIGQUIT が無く (§6 の列挙の `git grep` に現れない、draft 4.10)、interrupt の pin file の (r1) が緑で (`.ips` の parser の literal の対照が通り、増えた `.ips`
    に parse できないものが無い、draft 4.7、MIN-7。`pid` か `parentPid` が pin の PID なら型に依らず red、`pid` の無い file を
    外すのは `bug_type` が既知の crash 以外の deny list にある時だけで、list に無い型は `pid` を求め、読めない file は短く読み直して
    (pin が決める 0.2 s / 2 s) から red、parser の対照に未知の型の literal と、deny list の型で pin の PID を持つ literal (red を期待、PID が先、focused re-review 4 の MIN-b) がある、focused re-review 2 の MIN-C、focused re-review 3 の
    IMP-1・MIN-4)、macOS の R1 の (r2) が 0 件 (`*.ips` を時刻と pid で絞る)。tracked の driver に test 専用の分岐が無い。
18. **実装の時に確かめる事実 (delta 8 の scout の問いを coder の確かめに。plan の問いではない)**: (a) driver を `run ROOT TMP` の形で
    直接呼ぶ test が、`foreign_tmp_scene` とそれを呼ぶ 2 つの test (`test_P5c_a_foreign_tmp_directory_is_left_alone`・
    `test_SM27_mutant_is_killed`、`scripts/test_python_suites_driver.py`。3 つは SM27 と同じ commit で外す、§6.3、draft 4.7、MIN-6) のほかに
    あるか (あれば `run ROOT` の形に直す)。(b) `_launch` に `process_group=0` の形を足した時、G9 の accounting と、`start_new_session` に依る他の scene (timeout の
    group kill) に影響が無いこと。(c) `ubuntu-24.04` の runner で `ps -o stat= -p <pid>` が使え (procps)、停止の state が `T` で出ること。
    (d) G15・G16 の今の assert と、bash の `cp` / `mktemp` に find を持つ変異の有無は designer が `fd5e18cb` で読んだ (§6.1 の G15・G16 の
    行) — 実装の時に同じ tree で一致を見直す。(e) `ubuntu-24.04` の runner で `ulimit -Hc` が 0 でないこと (経路 (iv) の launcher が soft を
    1 に置ける。0 なら pin が launch の前に `resource.getrlimit` で見て値を名指して red、§4.4。macOS は draft 4.7 の probe で unlimited) (focused re-review 2 の MIN-D)。(f) macOS の
    `.ips` の header の `bug_type` のうち、body に `pid` を持たない crash 以外の型の値 (deny list、§6 の (r1)、focused re-review 2 の
    MIN-C、focused re-review 3 の IMP-1)。
19. **draft 4.8・4.9・4.10 の機構が頼る kernel の規則 (実装の最初に確かめる。plan の問いではない)**: (a) 保留の停止 signal (SIGTSTP、kill で
    送った SIGTTOU、自分の group に送った SIGTTOU) を unblock すると driver が既定の動作で止まり、SIGCONT で `pthread_sigmask` から返る
    こと — macOS は draft 4.9 の probe (E3)・(E6) で確かめた。Q28 の stage (i) と (iii) を実装の最初に書いて、macOS と `ubuntu-24.04` の
    両方で緑にする。成り立たない platform があれば、handler を足して機構を混ぜず、plan に戻る (PM 1651)。(b) pin の interpreter で
    `signal.sigwait`・`signal.sigpending`・`signal.pthread_sigmask` が在り、`Popen` の `preexec_fn` が warning なしで使えること (macOS、
    Python 3.15.2 は確かめた。Linux は pin の版で確かめる)。(c) `git_lines` のほかに driver が起動する同期の helper があるか (あれば
    driver の mask のまま走らせる、§4.3)。**helper が常駐の子を残さないこと (draft 4.9、MIN-7)**: driver の `git` の呼び出しが、helper の
    終わった後も生き残る子 (fsmonitor の daemon、背景の `gc --auto` / maintenance など) を起動しないことを、呼んでいる subcommand と
    その run の後の process で確かめる。残る子は `HELD` を block した mask を継いだまま走り、止める signal が効かない。在れば、その
    helper の呼び出しに常駐を止める設定 (`-c core.fsmonitor=false` など) を足し (mask は戻さない)、PR に記録する。(d) **`ubuntu-24.04` の
    runner での draft 4.9・4.10 の規則 (macOS は probe (E1)〜(E7) と (G1)〜(G7))**: pty が使えて Q31 が緑であること (pty が無ければ Q31 は
    理由を名指して red。R4 と macOS の R1 の log の jobcontrol の member に skip が 0)、SIGTTOU を block した背景の書き込みが通ること、述語の読みが signal を生まないこと (Q31 の保留の
    assert)、`waitid` が停止の `si_status` に SIGTTOU を返し、受け取った停止を 2 度報告しないこと (Q28 (iii))、同時に unblock した
    2 つの保留が番号の小さい方から届くこと (SM42 の kill が依る。外れる platform では SM42 が生き残って kill の test が red になるので
    黙って通らない — その時は plan に戻る)。**SIGCONT (draft 4.10、PM 1653。Linux は未 probe)**: block した SIGCONT が、止まって
    再開した後と、走っている時に送られた後に、保留に残ること ((G1)・(G2)。Q28 (iii) の (s2) が依る — 残らない platform では正しい
    driver が (t2) で red になるので黙って通らない)。停止 signal の生成が保留の SIGCONT を捨てること ((G3)。捨てない platform でも
    `_settle` の順は成り立つ: 先に読んで取るので)。block した SIGCONT が、disposition が SIG_IGN でも保留になること ((G5)。SIGCONT を無視して起動された driver の再開の読みが依る、§4.3 の「SIGCONT は除かない」)。保留の SIGCONT の unblock → block が保留を空にし、ほかに何も起こさないこと ((G4)。
    実装の最初に `ubuntu-24.04` で probe の形を 1 回走らせて PR に記録する)。orphaned の group で、自分の group に送った SIGTTOU が
    unblock で止めずに消えること ((G6)。Q32 が依る — 止まる platform では Q32 が「停止の報告が無い」で red)。(e) **本物の端末での
    end-to-end を 1 度** (pin しない、§6.3): macOS の対話の shell で
    `stty tostop` の後に `bash scripts/python-suites.sh &` を起動し、shell が job を「端末への出力で止まった」と報告すること、`bg` で
    もう 1 度「止まった」と報告されること (draft 4.10)、`fg` で続きが走って報告が出ることを見る。加えて `bash scripts/python-suites.sh > log &`
    (stdout は file) が止まらずに緑で終わること (draft 4.10、IMP-B)、止まっている job への `kill %1` で job が終わり、中断の報告が端末に
    出ること (draft 4.10、IMP-A) を見て、PR に記録する (終わったら `stty -tostop`)。(f) **Linux での (A3) (draft 4.10。同 follow-up で、設計の前提ではなく記録に)**:
    `ubuntu-24.04` で「SIG_IGN の signal を block して自分に送り、`sigpending()` を読む」を SIGHUP・SIGINT で 1 回走らせ、結果を PR に
    記録する (probe (A3) の形)。見込みは「保留になる」(Linux は block された signal を無視と数えない、§4.3) で、**設計はどちらの結果にも
    依らない** — 無視を継いだ signal は block しない (設定の文 1a)。記録が示すのは、文 1a の条件が Linux で要ること (外すと PM 1644 に
    反する)。対照として「block していない SIG_IGN の signal を自分に送り、保留にならない」も同じ 2 つで 1 回 (文 1a が依る、どの platform
    でも成り立つ規則)。Q25 の経路 (iv) が pin として見る ((d1) の block の集合に SIGINT・SIGHUP が無い、(d2) の N = 3)。
20. **pin の時間と member の分け方 (draft 4.10、PM 1653 (5))**: (a) signal を送る前に red が決まった callback の後、`_launch` は猶予を
    待たずに scratch driver の group を SIGKILL する。その区間の assert は pid の file を記録した後にあり、SM13・SM23・SM25・SM38・SM40・
    SM41 の kill の test がその経路を通る (各 run が猶予 + 余裕を待たない)。猶予 (5 s、§4.3) と H_m (20 s、§6) の値はこの memo のまま。(b) interrupt の pin は 2 本: `scripts/test_python_suites_interrupt.py` (Q19・Q22・Q25・Q26・Q27・Q30) と
    `scripts/test_python_suites_jobcontrol.py` (Q28・Q29・Q31・Q32)。job control の member は自分の経路 (i)・(ii)・(iii) の run を持ち、
    interrupt の 4 経路は stage を含まない。(c) `q19_scene`・`q22_scene` の builder と scratch の member の text は
    helper module `scripts/python_suites_scenes.py` に 1 つあり、2 本の pin file にも fixtures にも複製が無い (Q19 (1)〜(4)・Q22 (1)〜(3) の assert は builder の中)。
    scenes は fixtures を import し、fixtures は scenes を import しない。fixtures と scenes の行数を PR に記録する (§7 の見込みは約 710〜745 行と
    約 235〜285 行で、どちらも 1000 から遠い。draft 4.10 の follow-up)。(d) `PIN_FILES` は 3 本の pin file と helper の `python_suites_scenes.py` を名指し (P6 が緑)、閉じた列の
    確かめは全 pin file の和で緑。(e) R4 の time 行で interrupt と jobcontrol の 2 本を §8.1 の見込み (約 75 s と約 42 s) と並べて記録し、
    §8.3 の timeout は R4 の t から規則どおりに決める。

---

## §13 Coordination

相手の一覧は umbrella §6。landing の前に PR-a plan §13 の走査 command を再実行する。

新しい `test_*.py` を足す PR は、この PR の後では他の member と同時に走る。その member が固定の path に書くか、短い待ちの
上限を持つなら、その PR の `tools` job が揺れ得る (§5 行 9)。走査で見つかった PR は umbrella §6 に行を足す。
この PR の後、member が自分の group に残して待たなかった子は run の終わりに driver が止める (§5 行 6b、§4.3.1)。run の後まで
子が生き残ることに頼る member は無い (§4.5 の census は子の寿命に触れていない。在れば走査で umbrella §6 に行を足す)。

§10 の分割の問いで driver の heredoc を別の file に移すなら、python-pin PR-2 (下) の Step 1 と driver の文面の重なりも
その file に移る (draft 4.5、MIN-8)。この PR 自身は set に member を 3 本足す (21 → 24、scripts の root は 6 → 9。draft 4.2 で 2 本、draft 4.10 で interrupt を割って 3 本)。helper module `scripts/python_suites_scenes.py` (draft 4.10 の follow-up) は member ではないので本数は変わらず、`PIN_FILES` の行が 1 つ増えるだけ — 下の重なりの確かめ (`PIN_FILES` を触るほかの plan の有無) は行の数に依らないので、そのまま成り立つ。`PIN_FILES` (fixtures) と header の pins の
段落を同時に触る PR があれば (下の 2 つは触らない — driver が 2026-12-08 に確かめた: `git grep -n 'PIN_FILES' 375369ec -- docs/plans/2026-10-python-pin-pr2-*.md` と `78a78c4f -- docs/plans/2026-12-local-ci-exclusive-lock.md` が 0 件、対照の同じ式は `278a6d62 -- docs/plans` で 17 件。PR-2 の plan の「§9 SM1–SM6」は plan の sweep の行の番号で、`SM_MUTANTS` の id ではない)、後に入る側が 3 本の名前をすべて合わせる。fixtures に移す `q19_scene`・`q22_scene` (draft 4.10) は `scripts/python_suites_fixtures.py` の末尾に足す塊で、同じ file を触る PR があれば (landing checklist の 1 の走査で見る)、後に入る側が rebase で合わせる。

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
