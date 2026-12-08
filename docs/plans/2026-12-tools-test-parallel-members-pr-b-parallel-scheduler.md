# PR-b plan — tools-test: 上限 J の並列、捕獲と解放の順、中断と tmp の所有 (draft 4.7、2026-12-08)

## §0 Status

**Lane**: CI/tools。**Program**: tools-test の member 並列、umbrella
[umbrella](2026-12-tools-test-parallel-members-umbrella.md) (以下「umbrella」)。**Slice**: PR-b、umbrella §5.1 の 2 行目。
**前の slice**: [PR-a plan](2026-12-tools-test-parallel-members-pr-a-member-interpreter.md) (member ごとの interpreter、直列)。
この PR は PR-a の後に入る。

**Nature**: repo infrastructure — `scripts/python-suites.sh` (driver の `run`、bash 部の最後の行、header)、新しい pin の member 2 本
`scripts/test_python_suites_sched.py` (NEW、scheduling) と `scripts/test_python_suites_interrupt.py` (NEW、interruption)、既存の pin `scripts/test_python_suites_member.py` (Q14・Q17 (c2)・Q21、§6.1)、
helper `scripts/python_suites_fixtures.py` (`_launch`)、driver の file `scripts/python_suites_driver.py` (tmp を作ること、guard と自分の copy、終わり方、job control の停止)、既存の pin `scripts/test_python_suites_driver.py` (G15・G16 の置き場の移動、§6.1)、`ci.yml` の `tools` job の comment、A-iii memo (`docs/plans/2026-07-citation-hygiene-Aiii-suite-scheduler.md`) の改訂注記。`crates/**` と `_webref` の
diff は 0。gate の意味 (何が red か) の変更は §5 に列挙したものだけ。

**Status**: draft 4.7 (2026-12-08)、実装前。focused re-review 4 (IMP-A: 終わり方の 4 段 — core を切り、止める signal を SIG_DFL に戻してから決める — ほか MIN-a〜c) を §4.3・§6・§12 に入れた (§14)。draft 4.7 は draft 4.6 の焦点を絞った再 review の指摘 (IMP-1、MIN-1〜8) を入れた:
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
| none (this memo) §4.3 | 中断と tmp の所有 | `exec` / `exec` の前の失敗 / 起動の窓 (handler の前、tmp はまだ無い) / tmp を作る (handler の後) と guard・自分の copy の失敗 / SIGINT・SIGTERM・SIGHUP・SIGQUIT / 継いだ SIG_IGN / 猶予後の SIGKILL / 2 つ目の signal / 終わった・走っていた・始まっていない member / 終わった loader の group (§4.3.1) / tmp の削除 (正常・red・中断・例外・copy の失敗) / 最初の止める signal での死 (返った時の `128 + N`) / SIGTSTP・SIGTTIN・SIGTTOU (走っている間・猶予の間・最後の reap の後) と SIGCONT / SIGKILL・SIGSTOP (stated) | bash 部の `trap` と最後の行、driver の `run` | ✓ driver の終わり方 5 種、止める signal 4 種と job control の停止 3 種 | no |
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
  終わらせる (PM 1650)。正常な終わり方でも tmp を消す前に同じ手順で group を止める。tmp は driver が handler を入れた後に作り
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
| J5 × J7 | 中断の入口 (`exec` の後は driver の PID の 1 つ)、signal 4 種 (継いだ SIG_IGN は除く)、止める group の範囲、tmp を作る時と消す順、終わり方 (最初の止める signal での死)、job control の停止 3 種と SIGCONT を header の INTERRUPTION に書き、Q19・Q22・Q25・Q26・Q27・Q28 が結ぶ |
| J5 × J8 | CI の job timeout や cancel は外側の中断で、driver が handler を持つ signal で届けば、終わった member の block と走っていた member の途中の block が log に残る。driver はその signal で死ぬので、step の結果は signal による終わりとして runner に見える (R5 で読む、§10) |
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
- **tmp は driver が作り、driver が消す (draft 4.6、PM 1650 (3)).** driver は止める signal の handler を module の最初 (`signal` 以外の
  import より前) に入れ、その直後に自分の source の byte を 1 度読む。tmp を作るのは `run` の中で、handler の後: `mkdtemp`
  (`${TMPDIR:-/tmp}` の下、名前は今の `python-suites.XXXXXX` の形) → `driver/python_suites.py` に読んだ byte を書く (loader はこの
  copy を走らせる) → guard の file を `guard/sitecustomize.py` に copy する。2 つの copy は 1 つの関数で、どちらも fail closed: 失敗
  すると今の bash と同じ文言の `FAIL` 行 (guard は `FAIL guard: cannot install the offline guard from <path> -- refusing to run
  unguarded`、自分の copy は `FAIL driver: cannot install the driver from <path> -- refusing to run`) を stderr に出し、作った tmp を
  消して exit 1 (G15、SM35・SM36、§6.1)。copy の失敗の前か途中で止める signal を既に受けていた時は、下の「止める signal は終わり方を
  何より先に決める」が優先し、`FAIL` 行と tmp の削除の後に exit 1 ではなくその signal で死ぬ (実装前の曖昧点 1。G15 の scene は
  signal を送らないので、G15 の「exit 1 ちょうど」とは衝突しない)。作った直後から、終わり方のすべて (GREEN、RED、中断、例外、copy の失敗) で、起動した loader を
  全部 reap した後に tmp を消す。消すのは `mkdtemp` が返した path だけで、引数で受けた directory を消す経路は無い (`run` は TMP を
  引数に取らない)。
- **起動の窓 (draft 4.6、PM 1650 (3)).** draft 4.5 の形 (bash が tmp を作り、driver の copy と guard を入れてから `exec`) では、`exec`
  の後・driver の handler の前 (interpreter の起動、PATH の `python3` が shim ならその実行、driver の先頭の数行) に止める signal が
  届くと、driver は既定の動作で終わり、bash の EXIT trap はもう無いので tmp が残った。

  lens — 窓をどう扱うか (案: (x) tmp を作るのを handler の後の driver に移す、(y) STATED LIMIT に書く):
  - *Concurrency by ownership and phases* → (x)。tmp の寿命 (作る・使う・消す) が 1 つの process に収まり、所有の移転そのものが
    無くなる (§1 の「所有は移転する」より強い形)。
  - *Security by structure* → (x)。窓の中で死んだ driver が残すものが無いことを、signal の届く時刻ではなく作る順で成り立たせる。
  - *One issue, one way* → (x)。tmp を作る場所と消す場所が driver の `run` の 1 か所に並ぶ。bash の `mktemp -d` / `mkdir` / 2 つの
    `cp` が無くなる。
  - *Design discipline* (新しい機構を足す前に既存のもので) → (x)。足すのは `tempfile.mkdtemp` と copy だけで、bash 部から同じ
    量が消える。
  - *Ideal over pragmatic* → (x)。(y) は閉じられる窓を記録するだけ。

  全行が (x)。棄却: (y)。(z) bash が `exec` の前に止める signal を SIG_IGN にする — 継いだ SIG_IGN には handler を入れない規則
  (driver の先頭、PM 1644) と衝突する (PM 1650 が棄却)。(w) bash が `exec` をまたいで signal を block する (block と保留は
  `exec` を越える) — bash 3.2 に signal mask を変える builtin が無く、mask を変える小さな launcher を間に挟むとその launcher の起動
  に同じ窓ができる。

  **決定 (x)**: 窓の中で止める signal が既定の動作で driver を終わらせても、loader は 1 つも無く、tmp もまだ無い。残るのは何も無い
  (bash の `pin_err` は `exec` の前に消えている)。SIGINT は CPython が起動時に `default_int_handler` を入れるので、窓の中では
  `KeyboardInterrupt` で終わる (3.8 から CPython は自分に SIGINT を送り直して終わる)。どちらでも残るものは無い。
  **残る非主張 (limit ではない)**: loader が走らせる copy は driver が先頭で読んだ byte で、interpreter が読んだ byte と同じことは、
  その間 (同じ process の起動の数 ms) に tracked file が置き換えられない限りにおいて。draft 4.5 の bash の copy は driver 自身が
  走る file だったので完全に同じだった。この差は gate の意味に入らない: CI の checkout は run の間に変わらず、local で run の
  途中に tree を書き換えた時は、member 自身も run を通して読まれ続けるので verdict は元から定まらない。
- **各 loader は自分の session で起動し、driver はその leader の PID を持つ** (umbrella §0.5 [C6])。端末の Ctrl-C は foreground
  の group (driver) にだけ届き、loader には driver が送る。driver だけに signal を送る supervisor (CI の cancel、`timeout`) でも
  同じ結果になる。名前の pattern で process を探さない。
- **loader は起動時に SIGINT の handler を `signal.default_int_handler` にする.** CPython は起動時に継いだ SIG_IGN を
  そのまま保つ (SIGINT が無視されていなければ `default_int_handler` を入れる) ので、SIGINT を無視する設定を継いで起動された
  driver (shell の background job など) の下では、戻さないと member に SIGINT が届かない。SIG_DFL にしないのは、SIG_DFL は
  `KeyboardInterrupt` を経ずに process を終わらせ、member の後始末 (`finally`・`addCleanup`・`_launch` の中断経路) が
  走らないため。戻した後は member が `KeyboardInterrupt` を受けて自分の後始末を走らせられる。
- **止める signal は 4 つ: SIGINT・SIGTERM・SIGHUP・SIGQUIT (PM 1644)。** driver は 4 つのそれぞれに同じ handler を入れる。ただし
  起動時に SIG_IGN を継いだ signal には入れない (caller が無視を選んだ: `nohup` の SIGHUP など。CPython が継いだ SIGINT の SIG_IGN
  を保つのと同じ規則)。SIGQUIT を入れるのは、PR-a の後は端末の Ctrl-\ (SIGQUIT) が foreground の group (bash・driver・loader)
  の全部を既定の動作で止めていたのに、loader が自分の session に移ると driver だけが止まり、loader と tmp が残るため (PR-a に
  無かった後退)。棄却: (B) SIGQUIT を STATED LIMIT に足すだけ — その後退を記録するだけで直さない。
- **driver が 4 つのどれかを受けたら**: 新しい loader を起動しない → 起動した loader の group すべて (生きているもの・終わったもの、
  §4.3.1) に SIGINT → 猶予 (生きている loader が全部終わるか 5 s、driver-defined) の後、全 group に SIGKILL → 全 loader を reap → 報告 (終わった member の block を順に解放。
  走っていた member は途中の block の後に `FAIL <m>: interrupted (still running)`、始まっていない member は
  `FAIL <m>: interrupted (not started)`。どれも (root, member) の順) → `RED` → tmp を消す → **最初の止める signal で自分を終わらせる** (次の
  bullet、draft 4.6、PM 1650 (1))。SIGINT を先に送るのは、member の中の後始末 (pin の `_launch` が scratch
  driver を止める経路、admission の `killpg`) を走らせるため。猶予の間に 2 つ目の signal が来たら、残りの猶予を待たずに
  SIGKILL に進む。driver を終わらせるのは**最初に受けた**止める signal (2 つ目は猶予を打ち切るだけ。Q25 (iv)・SM25 が見る)。
- **終わり方 — 最初の止める signal での死 (draft 4.6、PM 1650 (1)。段の順は focused re-review 4 の IMP-A).** 止める手順・報告・
  tmp の削除の後、driver は stdout と stderr を flush し、**終わり方の 4 段**を走らせる。4 段は終わり方のすべて (GREEN の 0、RED の 1、
  guard・自分の copy の失敗の 1、例外、中断) が通る 1 つの規則で、順は固定:
  1. `RLIMIT_CORE` の soft の上限を 0 にする — signal に依らず毎回 (この後の死がどの signal でも core file を残さない)。
  2. driver が handler を入れた止める signal をすべて SIG_DFL に戻す。起動時に SIG_IGN を継いだもの (handler を入れなかったもの) は
     触らない (caller が選んだ無視を保つ)。job control の停止の 3 つは最後の reap の後に既に SIG_DFL (下の「handler の期間」)。
  3. 止める signal の記録 (最初に受けたもの、N) を読む。
  4. 決める: N があれば自分に N を送る (`os.kill(os.getpid(), N)`、送り直しの 1 文)。driver は N で死に、caller には「signal N による
     終わり」が見える (shell の `$?` は 128 + N、`Popen` の returncode は −N)。送った呼び出しが返った時だけ (N が driver の外で block
     されている等) `128 + N` で exit する (fallback)。N が無ければ原因ごとの終わり方 (GREEN の exit 0、RED と copy の失敗の exit 1、
     例外の投げ直し) に進む。
  **段 2 の後に来た止める signal**: handler を通らず既定の動作で driver を終わらせる。結果は段 4 で送り直したのと同じ (止める signal
  による死。core file は段 1 が先なので作られない)。段 2 の前に来たものは handler が記録し、段 3 が読む。よって終わり方が決まった後・
  exit の前に来た止める signal が「記録だけされ、run は exit 0 / 1 / 例外の投げ直しで普通に終わり、呼び出した script が続く」窓は無い
  (draft 4.7 までは段 3 にあたる読みの後に来た signal がこの窓に落ちた。focused re-review 4 の IMP-A — limit に書かず構造で閉じる)。
  **非主張**: N を記録した後、段 2 と送り直しの間に別の止める signal が来ると、driver はその 2 つ目の signal で死ぬ (どちらも止める
  signal による死で、caller の shell が止まることは同じ)。「最初の止める signal」の主張 (猶予の打ち切りと送り直す signal の選択、
  Q25 (iv)・SM25) はこの数 bytecode の窓に及ばず、pin もこの窓を作らない (§6 の「段 2 の後の SIGQUIT」)。
  **tree の形 (draft 4.7、MIN-4。focused re-review 4 の IMP-A で分岐を 0 に)**: 送り直しは 1 つの文で、その文の text は job control の
  停止で自分に S を送る文 (下の応じ方) と違う (§6 の差し替え (d2) の find が tree にちょうど 1 回現れるため)。終わり方に signal ごとの
  分岐は無い — 段 1 の `setrlimit` も N に依らず毎回走る (draft 4.7 では SIGQUIT の時だけの 1 段だった)。SM28 と経路 (i)〜(iii) が
  送り直しそのものを走らせ、経路 (iv) は差し替えで見る (§6)。
  **止める signal は終わり方を何より先に決める (実装前の曖昧点 1・2)**: 止める signal を受けた後の run は、何がその run を終わらせても
  (止める手順、guard・自分の copy の失敗、例外) group を止め、全 loader を reap し、tmp を消した後に 4 段を走らせ、段 4 で最初の止める
  signal を送り直しの 1 文で自分に送る。例外で終わる run は、止める signal を既に受けていればその例外を投げ直さずに送り直し、受けて
  いなければ今と同じく (group を止め、reap し、tmp を消した後に) 投げ直す。**送り直しの前の traceback (focused re-review 4 の MIN-a)**:
  例外で終わる run が送り直す時は、段 4 の送り直しの直前に、その例外の traceback を stderr に出して flush する (best-effort: 書けなくて
  も握って送り直しに進む。handler の外の終わり方の流れで書くので「handler が呼ぶもの」の禁止 (1) に触れない)。投げ直す時は interpreter
  が出すので足さない。終わり方の分かれ目は段 3 の読みの 1 つで、記録が無い時だけ原因ごとの終わり方に分かれる (*One issue, one way*。
  送り直しの文は 1 つのままで、(d2) の find の一意は保たれる)。
  理由: shell は、foreground の子が SIGINT による死で終わった時にだけ自分の script を止める。子が handler の後に `exit(130)` で
  終わると、`python-suites.sh; next` の形の呼び出し側の script は続く (probe P2、delta 8 の designer、2026-12-08: `/bin/bash` 3.2.57 で
  `child; echo CONTINUED` は子の exit 130 で `CONTINUED` を出し、子が SIGINT を送り直すと bash 自身も SIGINT で死んだ)。4 つの signal に
  同じ規則を当てる (手順は signal に依らず 1 つ、*One issue, one way*)。
  残余 (production の側、verdict に無害): SIGQUIT の死では、macOS は `RLIMIT_CORE` が 0 でも ReportCrash の report
  (`~/Library/Logs/DiagnosticReports/python3.*.ips`) を書く (probe P4)。Linux で `core_pattern` が pipe (systemd-coredump) の時は 0 でも
  記録が残り得る。端末の Ctrl-\ は PR-a の後も foreground の group (python の driver と loader を含む) を SIGQUIT で終わらせていたので、
  利用者の側では増えない。pin の側は 1 つも作らない (§6 の「crash report を作らない」、PM の条件 (b))。
- **job control の停止 — SIGTSTP・SIGTTIN・SIGTTOU と SIGCONT (draft 4.6、PM 1650 (2)).** loader が自分の session に移ったので、端末の
  Ctrl-Z (foreground の group への SIGTSTP) と、背景の job が端末を読む時の SIGTTIN・`stty tostop` の下で書く時の SIGTTOU は、
  driver の group にだけ届く。loader は制御端末を持たない自分の session にいるので、端末からこの 3 つを受けることは無い。PR-a の後は
  bash・driver・loader が同じ group で一緒に止まっていたので、driver だけが止まり loader が走り続けるのは PR-a に無かった後退で、
  PM 1644 (SIGQUIT) と同じ読みで限界にせず直す。SIGTTIN・SIGTTOU も同じ後退なので限界に書かず、SIGTSTP と同じ 1 つの機構に載せる
  (driver の決定。PM 1650 の読み: PR-a からの後退は限界として書かない)。3 つは 1 つの集合 (job control の停止 signal) で、handler・
  応じ方・期間・継いだ SIG_IGN の規則を共有する (*One issue, one way*)。
  - **handler の期間**: driver は 3 つの handler を、最初の loader を起動する直前に入れ、最後の reap の後に SIG_DFL に戻す。
    reap していない loader が無い間 (起動の時、最後の reap の後) は既定の動作 (driver が止まる) がそのまま正しい — 転送する
    相手が居ない。継いだ SIG_IGN には入れず、戻しもしない (止める signal と同じ規則。caller が無視を選んだ run はその signal で
    止まらない。loader と member の子も `exec` をまたいで SIG_IGN を継ぐので、run の全体が同じに振る舞う)。
  - **応じ方**: 受けた signal を S として (応じる前に複数受けた時は最初のもの)、reap していない各 loader の group (終わった loader の
    group を含む、§4.3.1) に SIGSTOP → S を SIG_DFL にして自分に S を送る (止まる) → 戻ったら (= SIGCONT で再開した) **まず S の
    handler を入れ直し、それから**同じ各 group に SIGCONT (draft 4.7、MIN-1)。この順にするのは、入れ直しと SIGCONT の間に来た 2 つ目の
    Ctrl-Z が、応じている間の記録に畳まれ (下)、応じ終わりにもう 1 回応じるため。逆の順 (SIGCONT → 入れ直し) では、その間に来た S は
    SIG_DFL のまま driver だけを止め、再開した loader が走り続ける (PM 1650 (2) が直した後退と同じ形)。
  - **handler はその場で応じ、loader の起動の区間だけは後で (draft 4.6、delta 8 の designer)**: handler は、loader の起動の区間
    (`Popen` の fork から `loaders` への追加まで) の外ではその場で上の順に応じ、区間の中では記録だけして、区間の終わりで記録を
    読んで応じる (読み方は下の「記録の読み方」)。区間の中で応じないのは、fork した loader がまだ `loaders` に無く、止め損ねるため。delta 8 の草稿の形 (handler は
    記録だけで、scheduler と猶予の loop の各回で読む) を取らないのは SIGTTOU のため: `stty tostop` の下で背景の driver が端末に
    書くと、kernel は driver の group に SIGTTOU を送って `write` を中断し (handler があると `EINTR`)、CPython は handler を走らせた後に
    同じ `write` を再び試す (PEP 475) ので、記録だけの handler では driver が `write` の再試行と SIGTTOU を繰り返して loop に戻らない
    (kernel の規則から導いた。tty の要る probe はしていない)。その場で止まれば、`fg` の後の再試行は foreground で通り、`bg` のまま
    なら再び止まる。応じている間に来た job control の停止 signal は記録だけにして、応じ終わりに記録があればもう 1 回応じる (1 回に
    畳む。読み方は下の「記録の読み方」)。止める signal の handler は今の形のまま: 応じている途中に来た止める signal は、再開の後に止める手順が扱う。
  - **reap の区間も記録だけ (draft 4.7、MIN-2)**: 止める手順の最後の reap (最初の reap の呼び出しから、最後の loader の reap が返り、
    その loader を「reap していない」集合から外すまで) は、loader の起動の区間と同じ記録だけの区間に入れる。区間の外で応じると、
    reap の呼び出しが `waitpid` から返ってから集合から外すまでの間 (`Popen.wait` なら `waitpid` と `returncode` の代入の間) に、
    reap 済みの PID の group — ID が空いて再利用され得る (§4.3.1) — に SIGSTOP・SIGCONT を送り得る。区間の終わりに記録があれば、
    残る (reap していない) group に応じる (読み方は下の「記録の読み方」)。最後の reap の後なら集合は空なので driver だけが止まり、下の「最後の reap の後」と同じ
    結果になる。区間の中で driver は書かない (報告は reap の後) ので、記録だけの区間で SIGTTOU の繰り返し (上) は起きない。loader は
    猶予の後の SIGKILL を受けた後なので、reap の待ちは短い (区間が長く記録を抱えない)。棄却: 3 つの signal を reap の間
    `signal.pthread_sigmask` で block する — 「この区間では応じない」に 2 つ目の機構を足す (*One issue, one way*)。起動の区間に mask
    を使わない理由 (fork した loader が block された mask を継ぎ、`exec` もそれを保つ) は reap の区間には無いが、区間ごとに機構が割れ、
    handler の側の記録と応じ終わりの読み (1 つ) を 2 つ目の経路が迂回する。
  - **記録の読み方 (draft 4.7、focused re-review 2 の MIN-A)**: Python の handler は handler の中でも入れ子に走る (応じている handler の
    途中で来た signal の handler は、その handler が終わるのを待たずに次の bytecode の境で走る。probe: SIGUSR1 の handler の中で自分に
    SIGUSR2 を送ると、SIGUSR2 の handler が SIGUSR1 の handler の途中で走った、macOS、Python 3.15.2)。よって「記録だけ」の状態を示す
    flag (応じている間の `responding`、起動の区間、reap の区間) を終える所はどれも同じ規則で書く: **先に flag を下ろし、それから記録を
    取って空にし、その後で応じる**。取って空にするのは間に呼び出しを挟まない 1 文 (`s, self.rec = self.rec, None`、`rec` は plain な
    属性で property にしない) で、応じるのはその文の後 (focused re-review 3 の MIN-1)。読む文と空にする文を分けると、その間で入れ子に
    走った handler が付けた記録を後の空にする文が消す。CPython が handler を走らせるのは eval breaker の検査の所 (呼び出し・後ろ向きの
    jump など) で、呼び出しの無い 1 文の読みと書きの間には無い (CPython の実装の事実で、pin しない)。応じている間に再び記録が付けば、記録が空になるまで繰り返す (loop)。逆の順 (記録を読む →
    flag を下ろす) では、その間に来た S は flag を見て記録だけされ、もう読まれない — driver は応じずに走り続け、loader も止まらない。
    flag を下ろした後に来た S は handler がその場で応じるので、読みと二重になっても集合への SIGSTOP・自分への S が 2 回になるだけで
    (1 回目の再開の後にもう 1 回止まる。Ctrl-Z を 2 回押したのと同じ)、取りこぼしは無い。応じ方の終わり (`responding`)・起動の区間の
    終わり・reap の区間の終わりの 3 か所が、この 1 つの規則を共有する (*One issue, one way*)。
  - **handler が呼ぶもの (draft 4.7、MIN-3。focused re-review 2 の MIN-B で禁止と許可の形に)**: どの handler (止める signal と job control の
    停止の両方) にも次の 3 つを禁じる: (1) stdout・stderr に書く、(2) reap する (`Popen.poll` / `wait` / `send_signal`、`os.waitpid`・
    `os.waitid` の `WNOWAIT` なし)、(3) 例外を投げる (送る相手の `EPERM`・`ESRCH` は `_signal_group` のとおり handler の中で握る)。
    handler に許すのは次だけ: `os.killpg`・`os.kill`・`signal.signal`、`os.getpid()` (または driver が控えた自分の PID を読むこと)、
    `time.monotonic()` を読むこと (止まっていた時間を測り、猶予の締め切りをずらすため。下の「猶予は止まっていた時間を数えない」)、
    driver の Python の属性の読みと代入 (記録・flag・締め切り・loader の集合)、素の Python の制御 (条件・loop・`try` / `except OSError`
    で送る相手の `EPERM`・`ESRCH` を握ること)、driver 自身の helper の呼び出し (`_signal_group` など、その helper も同じ 3 つの禁止と
    この許可の内だけで書かれているもの) (focused re-review 3 の MIN-3)。
    (1) の理由: `stty tostop` の下の背景の driver では、handler の書き込みが、その handler が割り込んだ driver 自身の `write` と同じ
    `BufferedWriter` に再入して `RuntimeError` (reentrant call) になるか、SIGTTOU を再び生む。報告と FAIL 行は handler の外の止める手順
    だけが書く。(2) の理由: reap は止める手順の最後の 1 か所 (§4.3.1)。(3) の理由: handler の例外は割り込んだ任意の文から出て、その文の
    後始末 (`finally` の中の reap の区間など) を途中で切る。
  - **SIGSTOP を loader に、S を自分に**: loader の group に SIGTSTP・SIGTTIN・SIGTTOU を送っても止まらない。各 loader は自分の
    session の leader で、その group は orphaned process group であり、既定の動作が止めることになるこの 3 つを kernel は捨てる
    (POSIX XSH 2.4.3。probe P1、delta 8 の designer: macOS で `killpg(SIGTSTP)` の後も `Ss`、SIGSTOP では `Ts`。Linux は未 probe、規則は
    同じ)。member が 3 つを自分で扱う余地を残す理由も無い (member は端末を持たない)。driver 自身は S で止まる: caller (shell) には
    「S で止まった」が見え、driver の group が orphaned の時 (再開できる shell が居ない) は kernel が同じ規則で捨てるので、driver は
    止まらずに戻り、直ちに loader を SIGCONT で再開する (probe P3 (b))。SIGSTOP で自分を止めると、その場合に誰も再開しない
    process が残る。
  - **猶予は止まっていた時間を数えない**: 止める手順の猶予の間に応じた時、driver は猶予の締め切りを止まっていた時間だけ後ろに
    ずらす (再開した member が後始末を 5 s 分続けられるように)。ずらしは handler の中で、自分に S を送る前と戻った後に
    `time.monotonic()` を読んで差を締め切りに足す (上の「handler が呼ぶもの」の許可の内)。足すのは応じている間 — `responding` を
    下ろす前 — で、下ろした後ではない (focused re-review 3 の MIN-2): 下ろした後は記録の読みがもう 1 回応じ得て (入れ子の handler も
    その場で応じる)、その応じ方が読む締め切りがずれる前の値になり、猶予の loop も同じ古い値で早すぎる SIGKILL を送り得る。pin しない: 区別には経過時間の assert が要る (§6 の時間の規則)。
  - **time 行**: member の time 行は loader の起動から終了までの wall で、止まっていた時間を含む (driver-defined、§4.2 の要約と
    同じ扱いで verdict に入らない)。
  - **重なり** (どれも同じ 1 つの応じ方で決まる):
    - *起動の時* (handler の前、最初の loader の前): S は既定の動作で driver を止める。loader は無い。再開すると続きを走る。
    - *猶予の間*: handler がその場で応じる。SIGINT を受けて後始末中の member も止まり、再開で続ける。
    - *最後の reap の後*: handler は SIG_DFL に戻っているので既定の動作 (driver だけが止まる。reap した PID には送らない — ID が
      空いているため、§4.3.1)。reap の区間の中で来た S は記録され、区間の終わりで残る group に応じる (上、draft 4.7)。区間の
      終わりと SIG_DFL への戻しの間に来た S は、reap していない group が無いので自分だけが止まる。
    - *止まっている間の止める signal*: 止まった process への signal (SIGKILL・SIGCONT 以外) は再開まで保留される。再開すると
      driver はまず各 group に SIGCONT を送り (応じ方の最後)、その後に止める手順に入るので、SIGINT は再開した loader に届く。
      bash の `kill %1` は止まった job に SIGCONT も送り、端末を閉じた時は kernel が orphaned になった止まっている group に SIGHUP
      と SIGCONT を送るので、どちらも再開してから止める手順に入る。
    - *止まっている間の S*: 止まった driver は S の disposition が SIG_DFL なので、もう 1 度止まるだけ (何も起きない)。
  - **不変条件との突き合わせ** (衝突は無い):
    - `WNOWAIT` で PGID を押さえる (§4.3.1): SIGSTOP・SIGCONT は `os.killpg` で、送る相手は reap していない loader の group だけ。
      `waitid` は `WEXITED` だけを見るので、止まった loader を終わったと読まない (`WSTOPPED`・`WCONTINUED` を求めない)。
    - 止める手順の前に reap しない: handler の中の転送は `killpg` と自分への `kill` だけで、`Popen.poll` / `wait` / `send_signal` を
      呼ばない。zombie だけの group への `EPERM` と `ESRCH` は今の `_signal_group` のとおり無視する。reap した PID の group には
      送らない: reap は記録だけの区間の中で、集合から外すまで handler は応じない (上の reap の区間、draft 4.7、MIN-2)。
    - SIGCHLD を SIG_DFL に戻す: loader の停止と再開は driver に SIGCHLD を生むが、SIG_DFL では捨てられるだけで、子の自動の reap は
      起きない (自動の reap は SIG_IGN の時だけ)。
    - 継いだ SIG_IGN には handler を入れない: 3 つにも同じ規則を当てる (上)。非対話の bash は background の子の SIGTSTP を
      SIG_IGN にしない (probe P5。非対話の shell が SIG_IGN にするのは SIGINT と SIGQUIT)。
    - 終わり方 (上の bullet): 止める signal での死は最後の reap の後で、その時 3 つは SIG_DFL に戻っている。終わり方の段 2 は 3 つに
      触れない (止める signal だけを戻す)。
- **限界 (stated)**: (i) loader の group を離れた子孫 (自分で `start_new_session` / `setsid` した process) には driver の signal (止める
  手順の SIGINT・SIGKILL、job control の停止の SIGSTOP・SIGCONT) は届かない。止まるのは、その親が SIGINT で後始末をした時だけ。
  admission は自分の hook の子を `start_new_session` で起動して自分で `killpg` している (`git grep -n 'start_new_session\|killpg' --
  .claude/tools/githooks/test_githooks_admission.py`)。(ii) driver への SIGKILL は handler を通らない: loader と tmp が残る (今も bash
  への SIGKILL で同じ)。SIGSTOP 中の loader は止まったまま残る。(iii) driver への SIGSTOP (Ctrl-Z の SIGTSTP ではなく、handler を
  持てない signal) は driver だけを止める。起動の窓は限界ではない (上の「起動の窓」で構造的に閉じた)。

header の新しい小節の案文:

```text
# ----------------------------------------------------------------------------
# INTERRUPTION
#
# The last step of this script is `exec`: from then on the process the caller
# launched IS the Python driver. The driver puts its signal handlers in first,
# then makes the temporary directory, and is the one to remove it: a stop signal
# before the handlers ends a driver that has made nothing and started nothing.
# Each loader runs in its own session, and the driver sees a loader's exit
# without reaping it until the end, so a group ID it signals is never reused. A
# signal inherited as ignored gets no handler. On SIGINT, SIGTERM, SIGHUP or
# SIGQUIT the driver starts no further loader, sends SIGINT to the process group
# of every loader it started (by the PID it started), waits a grace period for the
# live ones to exit (a second signal ends the grace), sends SIGKILL to all those
# groups, reaps them all, and prints the report in (root, member) order: a
# finished member as usual, an unfinished one by name -- `interrupted (still
# running)` after its output so far, or `interrupted (not started)`. It then
# removes the temporary directory and ends itself by the first stop signal, at
# its default action and without a core file, so a calling script stops too
# (128 + the signal number only if that returns). A run that ends otherwise stops
# the groups the same way first, and still ends by the first stop signal if one
# has arrived. Every ending first turns core files off and returns the stop
# signals it handles to their default action, and only then decides how to end,
# so a stop signal that arrives at any point up to the exit ends the run by a
# stop signal. The directory is never removed while a loader is alive. On
# SIGTSTP (Ctrl-Z), SIGTTIN or SIGTTOU, while a loader is unreaped, the
# driver sends SIGSTOP to all those groups (a loader's own session discards those
# three), stops itself by the same signal, and when continued sends them SIGCONT;
# the grace does not count the time stopped. THE STATED LIMIT: a descendant that
# left its loader's process group gets none of these signals and is stopped only
# by its own parent's cleanup; SIGKILL to the driver leaves loaders and the
# directory behind, and SIGSTOP to it stops the driver alone.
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
  **50 ms の poll** (draft 4.5、MIN-6。draft 4.4 は SIGCHLD の wakeup と書いたが実装は poll で、意図して残す: 止める signal の
  handler が返った後、PEP 475 は blocking の `waitpid` を再開するので、SIGCHLD を blocking で待つ形は止める手順を遅らせる)。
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
  5 s、2 つ目の signal で打ち切り) → 全 group に SIGKILL → 全 loader を reap → tmp を消す。正常な終わり方では生きている loader が
  居ないので、猶予は即座に終わる (終わった member の子は SIGINT の直後に SIGKILL を受ける。終わった member の後始末は member の
  側の責任で、driver はその子の終わりを poll せずには見られない)。
- **SIGSTOP と SIGCONT も同じ集合に (draft 4.6、PM 1650 (2))**: job control の停止の転送 (§4.3) は止める手順と同じ集合 — reap して
  いない loader の group すべて (終わった loader の group を含む) — に `_signal_group` で送る。最後の reap の後は送らない (ID が
  空くため)。reap の区間は記録だけの区間なので (§4.3、draft 4.7、MIN-2)、`waitpid` が返ってから集合から外すまでの PID にも送らない。終わった loader が group に残した子 (Q26 の形) も止まり、再開する。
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
  `test_python_suites_member.py` の scratch の set は最大 3 (Q18) で、7 を変えない)。Q15 の 3 member と並べる。
- **`_launch` の中断経路**: 今は例外で scratch driver の group に SIGKILL を送る。この PR の後は scratch driver の loader が
  別の session にいるので、SIGKILL では loader が残る。よって `_launch` は SIGINT → SIGCONT → 待ち (driver の猶予 + 余裕) →
  SIGKILL の順にする (§4.3 と同じ順)。SIGCONT は、Q28 の stage (§6.2) で止まっている scratch driver が SIGINT を受けて止める手順に
  入れるようにするためで、止まっていない driver には何も起こさない (draft 4.6)。G9 の accounting (全 launch が `_launch` を通る) は
  変えない。
- **Q19 の scene の起動の形 (draft 4.6、PM 1650 (2))**: Q19 の scene は scratch run を、pin の session の中の新しい process group で
  起動する (`start_new_session` ではなく `process_group=0` の形。`_launch` が選べるようにし、G9 の accounting は変えない)。新しい
  session では scratch driver の group が orphaned になり、driver の自分への SIGTSTP・SIGTTOU を kernel が捨てるので (probe P3 (b))、
  Q28 の停止が起きない。pin (= その scene を走らせている loader) は同じ session の別の group にいるので、scratch driver の group は
  orphaned ではない。group への signal (経路 (i) の SIGINT、`_launch` の中断経路、timeout) は今のまま group に届く。scratch の
  launcher は 4 つの止める signal に加えて job control の停止 signal 3 つも SIG_DFL に戻す (pin の側で無視されていても、scene の
  結果を決めないため)。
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
  loader とその子が残り、local の `mise run ci` のたびに溜まる。よって **scratch run を起動する sched と interrupt の pin は、scratch の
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
  `sched` と `interrupt` を足す (どちらも pin file、draft 4.2)、冒頭の「The Python half …」の段落の 2 文目を「scripts/python_suites_driver.py and the offline guard is
  scripts/python_suites_guard.py. The bash part ends by `exec`-ing the driver, which puts its signal handlers in first and then makes
  the temporary directory, copies itself and the guard into it (a missing one stops the run) and owns it (INTERRUPTION below). They
  need …」の形にする (draft 4.6、§4.3)。bash 部の `mktemp -d` / `mkdir` / 2 つの `cp` は driver に移り (driver の file の有無の確かめは
  bash に残る、G16)、最後の行は `exec python3 -I "$root/scripts/python_suites_driver.py" run "$root"` (§4.3)。
- **driver の file** (`scripts/python_suites_driver.py`、draft 4.6): 先頭の comment を `# The python-suites driver.
  scripts/python-suites.sh exec's this file; it copies itself to driver/python_suites.py in the temporary directory it makes, and each
  loader runs that copy.` に、`main` の usage を `run ROOT` に直す。`STOP_SIGNALS` の上の comment に「SIGTSTP, SIGTTIN and SIGTTOU are
  handled only while a loader is unreaped, under the same inherited-SIG_IGN rule」の 1 文。`run` の docstring の `a stop signal makes
  the exit 128 + the first one's number` は `a stop signal ends the driver by that signal (128 + its number only if re-sending it
  returns)` に。`run` の冒頭の `linecache` の保持 (driver の source が tmp にあった時の理由) は、driver が tracked file から走るので
  消す (dead code)。
- **A-iii memo**: 改訂注記の形 (「(amended 2026-12-XX by #<n>, tools-test PR-b)」) で、§4.2 の step 4 と §6 の pin の file 数。
- **`scripts/python_suites_fixtures.py`**: docstring の pin file 名、`PIN_FILES` に `scripts/test_python_suites_sched.py` と
  `scripts/test_python_suites_interrupt.py`、`_launch` の中断経路 (§4.4)。2 つの pin file が共に使うもの — cap を引数に取る scene の
  hang の変換 (`hung: <待ちの名前> after <cap> s`、§6)、記録した group の scene の run ごとの SIGKILL と `_launch` の後の居ない group の除外 (§4.4)、pid と印の file の
  一時名 + `os.replace` の書き方 (§6) — はここに 1 つ置き、2 つの file に複製しない (draft 4.2。形は実装が選ぶ)。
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
| 6c | 端末の Ctrl-Z (SIGTSTP)、背景の job の端末の読み (SIGTTIN)・`stty tostop` の下の書き (SIGTTOU) と `fg` / `bg` | group (bash・driver・loader) が一緒に止まり、一緒に再開する | driver が loader の group すべてを SIGSTOP で止めてから同じ signal で自分も止まり、再開で SIGCONT を送る。猶予は止まっていた時間を数えない (PM 1650) |
| 6d | `exec` の後・driver の handler の前に届く止める signal | (bash が `exec` しないので該当なし。bash への signal は [C1] の欠陥) | driver が既定の動作で終わる。loader も tmp もまだ無いので残るものは無い (draft 4.5 の形では tmp が残った。PM 1650) |
| 6e | guard の file か driver の file が無い | bash が `FAIL guard` / `FAIL driver` を stderr に出して exit 1 | 同じ文言と exit 1。driver の file は bash が `exec` の前に確かめ (G16)、guard は driver が handler と `mkdtemp` の後に copy して、失敗では作った tmp を消す (G15、§6.1) |
| 9 | 同じ時刻に走ることで壊れる member (共有の path、待ちの上限) | 緑 (直列) | **red か揺れる** (§4.5 の census と §8.2 の測定で live tree に 0 件を示す) |

**Newly-red**: 4 と 9。9 は live tree で 0 件が landing の条件 (§12)。それ以外の gate の意味 (set・complement・skip-is-red・
offline) は変えない。

---

## §6 Pins

新しい pin は cohesion の seam で 2 つの member に置く (draft 4.2、driver の決定。PR-a plan §6 と同じ理由で既存の file に足さない):

- **`scripts/test_python_suites_sched.py` (NEW、scheduling)**: 上限 J、開始と終了の重なり、捕獲と順の解放、jobs 行、`PYSUITES_JOBS`
  の検査と非継承 — Q15・Q16・Q20 と、それを殺す変異 SM2・SM3・SM4・SM5・SM10・SM11。正しい driver の run は signal を受けずに終わる。
- **`scripts/test_python_suites_interrupt.py` (NEW、interruption)**: signal、猶予、SIGKILL、tmp の所有と削除の順、後始末、終わり方、
  job control の停止、起動の窓 — Q19・Q22・Q25・Q26・Q27・Q28 と、それを殺す変異 SM9・SM13・SM16・SM17・SM18・SM23・SM24・SM25・
  SM28・SM29・SM30・SM31・SM32・SM33・SM34・SM37。Q25・Q26・Q28 も Q19・Q22 の run に assert を当てる (draft 4.4、draft 4.6)。Q22 は Q19 の
  scene の結果に assert を当てるので (§6.2)、2 つは同じ file に要る。
- **`scripts/test_python_suites_driver.py` (既存、draft 4.6)**: G15・G16 の置き場の移動 (§6.1) と、それを殺す変異 SM35・SM36。

seam の根拠: 2 つの群は scene を共有しない (Q22 だけが Q19 の run を使い、同じ側にある)。並列の単位は member なので、割ると
2 つは J の中で並ぶ (§8.1)。PR-b の 24 個の変異は、それぞれ pin file のちょうど 1 つ (それが殺す scene の file。SM35・SM36 は G15 の
`test_python_suites_driver.py`、ほかは sched か interrupt) に載る (SM2 は Q15 (i) を殺すので sched。landed の変異の置き場は変えない、§6.3)。
2 つの file は共に pin file で (P6 の `PIN_FILES`、header の pins の段落、§4.6)、共に使う helper は fixtures に 1 つ置く (§4.6)。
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
  PR-b の 2 つの file の側の判定だけ。fixtures に 1 つ置く、§4.6)。その 1 つは `assertMutantKilled` の理由の引数 (`AssertionError`
  の message に含まれるべき文字列。省けば今の「任意の `AssertionError`」) で、hang の待ちの名前と、SM23・SM25 の (d1)・SM37 の (d2) の
  印の message が同じ引数を使う (実装前の曖昧点 5、*One issue, one way*)。**理由の引数は今の `hung=` を置き換える 1 つの機構**
  (focused re-review 4 の MIN-c): `assertMutantKilled` の keyword 引数 `hung=` (`scripts/python_suites_fixtures.py`、`278a6d62` で
  `def assertMutantKilled(self, mid, *scenes, hung=None)`、message に `"hung: " + hung + " after"` を求める) を理由の引数 1 つに
  置き換え、hang の kill はその引数に `hung: <待ちの名前> after` を渡す。`hung=` と理由の引数を並べて残さない (landed の `hung=` の
  呼び出しは同じ commit で書き換える)。**理由の文字列は印**: run の出力に偶然には現れない、scene が assert の message として
  組み立てる文字列にする (例: `(d1) SIGQUIT is SIG_DFL`、`(d1) SIGHUP is a handler`、`(d2) RLIMIT_CORE soft is 1`、
  `hung: scratch run after`)。`SIG_DFL` や `131` のような、正しくない run の出力や Python の traceback に別の理由で現れ得る断片は
  理由にしない (別の red を kill と数えないため)。`assertMutantKilled` は msg に `scene.__name__` を使うので、cap を束ねた scene は
  名前を持つ形 (内側の `def` など、`functools.partial` ではない) で渡す。
- **既知の例外 1 つ (draft 4.1、MIN-1。draft 4.6 で同じ猶予に 1 つ足した)**: Q19 (3) (`b` が `KeyboardInterrupt` の印を書く) と Q22 (2)
  は、driver の SIGINT から SIGKILL までの猶予 (5 s) の中で `b` の handler が走ることに依る。Q28 (ii) は同じ猶予の中で、`b` の印を
  見た pin の SIGTTOU が driver に届くことに依る (`b` の印が出てから猶予の残りは pin の反応 1 回分より桁で長い)。猶予は driver が
  約束した値でこの pin の対象そのもので、`b` は自分の SIGINT の handler を入れ、その最初の処理として印を書く (他の処理の前、下の
  書き方で原子的に)。間に合わない時は Q19 (3) か Q28 (ii) を名指して red になる (黙って緑にならない)。経過時間に依る箇所はこれ
  以外に無い。
- **pid と印の file の書き方 (draft 4.1、MIN-4)**: この PR の scene (sched と interrupt の pin と、§6.1 の Q14・Q17 (c2)) で scratch の member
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
  - **SM23 の run** (経路 (iv)): 変異の driver は SIGQUIT を既定の動作のまま受けて死ぬ。draft 4.5 の tree で既に run ごとに 1 つ
    書く (PM の 16 件の出どころと読める。未確認)。
  - **Q25 の経路 (iv) の pin 本体**: draft 4.6 の正しい driver は最初の止める signal (SIGQUIT) を SIG_DFL に戻して自分に送るので、
    差し替えなしでは run ごとに 1 つ書く。
  - 死なないもの: SM25 の run (SIGQUIT を受けるが handler が扱い、SIGHUP で死ぬ)、Q27 と SM32 (SIGTERM)、SM28 と経路 (i)〜(iii) (SIGINT・
    SIGTERM・SIGHUP)、Q28 の stage と SM29〜SM31・SM33・SM34 (停止は死ではない)、`_launch` の中断経路と §4.4 の後始末 (SIGINT・
    SIGCONT・SIGKILL)。どれも core を書く signal ではない。
- **判定の形 — 死なせない**:
  - **規則**: pin は core を書く signal を、それを既定の動作のまま持つ process に送らない。送る前に、相手がその signal に handler を
    持つことを印で確かめる。
  - **Q25 の経路 (iv)**: scene は scratch の driver の写しに差し替えを 2 つ当てる (fault injection。Q27 と同じく変異と同じ当て方で、
    find がちょうど 1 回現れることを assert し、SM の表には載せない): (d1) 止める signal と job control の停止 signal の handler を
    入れ終えた所に、7 つの signal の disposition (handler / SIG_IGN / SIG_DFL) と、その時の `RLIMIT_CORE` の soft の値を印に書く 1 文を
    足す。pin は `_launch` の callback の中で、signal を 1 つも送る前にこの印を読み、SIGINT と SIGHUP が SIG_IGN (継いだ)、SIGTERM と
    SIGQUIT が handler であること、soft が 0 でない (経路 (iv) の launcher が置いた 1、§4.4) ことを assert する。外れたら SIGQUIT を
    送らずに red (`_launch` の中断経路が送るのは SIGINT・SIGCONT・SIGKILL だけ)。(d2) 終わり方の自分への送り直しの 1 文
    (`os.kill(os.getpid(), N)`) を、「N・`RLIMIT_CORE` の soft の値・4 つの止める signal のその時の disposition を印に書いて
    `os._exit(128 + N)`」に置き換える。(d2) は終わり方の段 4 (§4.3) の文なので、印は段 1〜3 を通った後の状態を書く。経路 (iv) の
    Q19 (1) は status 131 と (d2) の印 — N = 3、soft = 0 (段 1)、SIGTERM と SIGQUIT が SIG_DFL (段 2 が戻した)、SIGINT と SIGHUP が
    SIG_IGN (継いだ無視を段 2 が触らない) — を見る (focused re-review 4 の IMP-A で disposition を N だけから 4 つに広げた)。**soft は
    始めに 0 でなく、終わりに 0** (draft 4.7、IMP-1): (d1) の 0 でない値と (d2) の 0 の組が、driver 自身が終わり方の段 1 で soft を 0 に
    したことを示す。draft 4.6 の形では launcher が始めから 0 にしていたので、(d2) の「soft = 0」は driver が `setrlimit` を落としても
    成り立った (空振り)。段 1 が signal に依らず毎回走るようになっても (focused re-review 4 の IMP-A) 区別は保たれる: launcher が置いた
    1 を 0 にするのは段 1 だけで、(d2) の「終わりに 0」はその段が走ったことを示し、段 1 を落とした driver (SM37) では 1 のまま。
    **find の一意 (draft 4.7、MIN-4)**: (d2) の find は送り直しの 1 文そのもので、tree にちょうど 1 回現れる — job control の停止で
    自分に S を送る文とは text が違い、終わり方に signal ごとの分岐は無い (§4.3 の「tree の形」。4 段は終わり方のすべてが通る 1 つの
    流れで、送り直しの文を増やさない)。N ごとに別の送り直しの文がある tree では find が 1 回にならず scene が red になる (黙って片方
    だけを差し替えない)。
  - SM23 (SIGQUIT を外す) は (d1) で SIGQUIT が SIG_DFL なので、SM25 (継いだ SIG_IGN にも handler) は (d1) で SIGHUP が handler なので、
    どちらも signal を送る前に red になり、SIGQUIT は送られない。kill の判定は SM37 と同じ形で、(d1) の印の message (SM23 は SIGQUIT が
    SIG_DFL、SM25 は SIGHUP が handler) が `AssertionError` の message にあることを見る (構文の誤りや別の assert の red は殺したと数え
    ない、実装前の曖昧点 5)。SM37 (終わり方の段 1 の `setrlimit` を落とす、draft 4.7。focused re-review 4 の IMP-A で段 1 は signal に
    依らず毎回走る) は (d2) の印の soft が 1 のままなので red。SM37 の置き換えは `setrlimit` の文を `pass` にする (focused re-review 2 の
    MIN-D): 文を消すと、それが block の中の唯一の文の時に構文が壊れ、scratch の driver が起動できずに別の理由の red になる。kill の
    判定は「どれかが red」ではなく、(d2) の印があり、その soft が 1 であることを見る (理由の引数 `(d2) RLIMIT_CORE soft is 1`。構文の
    誤りや別の assert の red では殺したと数えない)。SM37 は段 1 だけを落とし、段 2 (SIG_DFL に戻す) は残るので、(d2) の disposition の
    組は正しい driver と同じで、red の理由は soft の 1 つだけ。SIGQUIT は送られるが、その時 driver は handler を持ち (段 2 の前)、終わりは
    差し替えた `os._exit` なので、どの process も SIGQUIT で死なない。
  - **段 2 の後の SIGQUIT (focused re-review 4 の IMP-A)**: 終わり方の段 2 の後は driver の SIGQUIT も既定の動作なので、その後に
    SIGQUIT を受けた driver は crash report を書く。どの scene もこの形を作らない。理由: SIGQUIT を送るのは経路 (iv) の scene (pin 本体と
    SM23・SM25・SM37 の run) だけで、そこで pin が送る SIGQUIT は 1 回 (SM23・SM25 は送る前に red で 0 回)。その 1 回が driver を終わり方に
    入れる最初の止める signal で、driver は段 2 に入る前にそれを handler で受けている — 経路 (iv) の `b`・`c` は来ない印を待ち、driver の
    SIGINT・SIGKILL か自分の上限 (cap の 2 倍、§4.4) でしか終わらないので、driver は SIGQUIT より前に終わり方に入らない (pin は
    `_launch` の callback の中で送り、callback は cap の中にある)。SIGQUIT の後に pin・`_launch` の中断経路・§4.4 の後始末が送るのは
    SIGINT・SIGCONT・SIGKILL だけで、どれも core を書かない。経路 (iv) の SIGHUP は継いだ SIG_IGN のままで、段 2 が触らない。経路 (i)〜
    (iii) と他の scene は SIGQUIT を送らない (上の列挙)。よって段 2 の後に SIGQUIT が届く scene は無く、段 2 の後に届き得る止める signal
    (`_launch` の中断経路の SIGINT) の既定の動作は core を書かない。
  - 経路 (i)〜(iii) は差し替えを当てず、本物の自分への送り直しを見る (−2・−15・−1)。SM28 は経路 (i) で殺す。**主張の範囲**:
    SIGQUIT の時の自分への送り直しそのものは pin が走らせない。送り直しは signal に依らない 1 つの文 (上の find の一意) で経路 (i)〜(iii)
    が走らせ、終わり方の 4 段も signal に依らない (段 1 の `setrlimit` は経路 (i)〜(iii) でも走るが、そこでは launcher の soft が 0 なので
    印には見えない)。段 1 の効果は (d1)・(d2) の印の組 (始めに 0 でなく、終わりに 0) と SM37 が経路 (iv) で見る。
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
| **P6** | pin file の集合が閉じている | `PIN_FILES` に `scripts/test_python_suites_sched.py` と `scripts/test_python_suites_interrupt.py` を足す (draft 4.2) |
| **G9** | 全 launch が `_launch` を通る | 変更なし。Q19 の launch も `_launch` を通す (signal を送る間の callback を `_launch` が受ける形などは実装が選ぶ) |
| **G15** (#916) | guard の file が無い run は、member を 1 つも load せずに拒否される。今: bash が `cp` の前に検査し、`FAIL guard: cannot install the offline guard from <path> -- refusing to run unguarded` を stderr に出して exit 1。pin (`test_G15_guard_file_missing_refuses_to_run`) が見るのは `_launch` の出力 (stderr を stdout に合わせたもの) で、exit が 0 でないこと、`FAIL` 行に `guard: cannot install the offline guard` があること、`member(s) in` の行が無いこと | **置き場が driver に移る** (§4.3): driver が handler と `mkdtemp` の後に copy し、失敗では同じ文言を stderr に出し、作った tmp を消して exit 1。pin の変更: (1) exit が **1 ちょうど** (signal による死でも `128 + N` でもない。bash の時と同じ値)、(2) 文言は今のまま (`FAIL` 行の `guard: cannot install the offline guard`)、(3) `member(s) in` の行が無い、(4) scene の `TMPDIR` (scene の directory の下、§4.4 と同じ置き場) が空 (driver が作った tmp を消し、bash の `pin_err` も無い)。stream は今の pin と同じく分けない (`_launch` は stderr を stdout に合わせる。stderr に出すことは driver の code と header の規則)。殺す変異: SM35 (copy の失敗で止まらずに走る、fail open) を (1)・(3) で、SM36 (copy の失敗で tmp を消さずに exit) を (4) で。copy の失敗と止める signal が重なった run は §4.3 の「止める signal は終わり方を何より先に決める」でその signal で死ぬ — G15 の scene は signal を送らないので (1) の exit 1 ちょうどとは衝突しない (実装前の曖昧点 1) |
| **G16** (#917) | driver の file が無い run は拒否される。今: bash が `[ -f ]` と `cp` で検査し、`FAIL driver: cannot install the driver from <path> -- refusing to run` を stderr に出して exit 1。pin (`test_G16_driver_file_missing_refuses_to_run`) が見るものは G15 と同じ形で、文言は `driver: cannot install the driver` | **検査は bash に残り、copy は driver に移る** (§4.3): bash は driver の file が在ることだけを確かめ (無ければ同じ文言・stderr・exit 1)、`exec` する。driver の自分の copy (先頭で読んだ byte を tmp に書く) の失敗は guard の copy と同じ 1 つの関数を通り、`FAIL driver` の同じ文言・exit 1・tmp の削除になる。pin の変更: (1) exit が 1 ちょうど、(2) 文言は今のまま、(3) `member(s) in` の行が無い、(4) scene の `TMPDIR` が空 (bash は tmp を作らず、`pin_err` は trap が消した)。(4) は SM32 (bash が `exec` の前に tmp を作る) も捕まえるが、SM32 の kill の置き場は Q27 のまま。driver の自分の copy の失敗は tree からは起こせない (作ったばかりの tmp への書き込みの失敗) ので pin しない — guard の copy と同じ関数なので、SM35・SM36 の kill がその関数の fail closed と削除を覆う。bash 部の `cp` / `mktemp` に find を持つ変異は無い (`SM_MUTANTS` で bash の file に当たるのは SM13 の `exec` の行だけ、`fd5e18cb`) |
| G11・G14・P10・Q18 | (PR-a plan §6) | 変更なし |
| **Q17** (PR-a) | (i) member ごとの空の `XDG_CACHE_HOME` と run で 1 つの port、(ii) 保持中の port への既定の bind は `EADDRINUSE`、(iii) [C4] の行列で connect が成功しない、(c2): run の後に、run が使った port を再 bind できる (`test_Q17_iii_…` の後半。code の comment がこの行を受け側に名指している) | **PR-a からの受け取り** (PR-a の `/code-review` と `/elidex-review` Axis 3、2026-12-07。landed の comment がこの行を受け側に名指している): run が閉じた port を他の process が再 bind の前に取ると `EADDRINUSE` で red になる (driver と無関係)。J 並列では他の member の `bind(0)` が空いた port を取り得るので、起きやすくなる。**決定 (draft 4)**: (c2) を、後で誰がその port を bind するかに依らない event の確かめに置き換える — scratch の driver が返った後、run の process がすべて居ない: driver は `_launch` が reap 済み、各 loader は member が自分の `os.getpid()` と `os.getpgrp()` を out の file に書き (§6 の書き方)、pin は**まず各 loader で pgid = PID を assert し** (§4.3 で loader は自分の session の leader。draft 4.1、MIN-2: 自分の session で起動しない変異では loader は driver の group にいて、`killpg(pid, 0)` は loader が生きていても `ESRCH` を返すので、この assert が無いと空振りの緑になる)、**それから**その group に `os.killpg(pid, 0)` を送って `ProcessLookupError` を見る。正しい driver は終わる前に loader を全部 reap する (J5) ので待ちは無い。**主張の範囲 (draft 4.1、MIN-3)**: `278a6d62` で保持中の socket (`held_proxy_socket`) を持つのは driver だけで、loader には継承されない (`pass_fds` なし、socket は既定で継承されない)。よってこの scene の性質は「driver の reap (`_launch`) と loader の group が全部居ないこと」で、group を離れた子孫はこの確かめの外 (§4.3 の限界 (i)。この scene の member は子を起動しない)。「run の process が全部居ない」とは主張しない。後の再 bind は確かめに使わない (外す)。(i)〜(iii) は変更なし |

### §6.2 新しい pin (Q15・Q16・Q20 は `scripts/test_python_suites_sched.py`、Q19・Q22・Q25・Q26・Q27・Q28 は `scripts/test_python_suites_interrupt.py`)

| Pin | 性質 (§2) | 形 (control 付き) |
|---|---|---|
| **Q15** (sched) | J3: 並列が起き、上限を守る | (i) 重なり: `a` は開始の印を書き、`b` の印を cap (§6: pin 本体は H、SM2 の run は H_m。scene が scratch の member に env で渡す) まで待ち、終了の印を書く。`b` は `a` の開始の印ができるのを cap まで待ち、`a` の終了の印がまだ無いことを assert して自分の印を書く。`PYSUITES_JOBS=2` で緑 (2 つは同時に起動されるので、どちらの待ちも相手の書き込みで終わる)。対照は `PYSUITES_JOBS=1` に `a` の待ちを省く env を付けた run で、`a` が終わってから `b` が始まるので `b` が `a` の終了の印を見て red (`b` の test を名指し) — 時間に依らない。(ii) 上限: 3 member、`PYSUITES_JOBS=2`。各 member は pin が渡した directory に在席の file を作り、5 s の窓のあいだ在席の数を見て、3 を見たら fail、そうでなければ自分の file を消して緑。窓は hang cap ではない: 正しい driver では 3 が同時に在席しないので窓が尽きても緑で、窓の長さは SM3 の検出の強さだけに効く |
| **Q16** (sched) | J4: 報告が J と終わった順に依らない | member は `a`・`b`・`c` (draft 4.5、IMP-2)。`a` は開始時と終了時に 1 行ずつ (1 行は stderr に) 出し、間で `c` の**開始**の印を H まで待つ (窓: 来なくても緑。尽きると SM4・SM5 の検出だけが弱まる)。`b` は 1 行出して終わる。`c` は最初に開始の印を書き (§6 の書き方)、1 行出して終わる。`PYSUITES_JOBS=2` では `a` と `b` が先に起動され、`c` は driver が `b` の終わりを見て枠を空けた後にしか始まらないので、「driver が `b` の終わりを見る → `c` が始まる → `a` が終わる」が event だけで順に並ぶ (poll の間隔や `b` の interpreter の後始末の長さに依らない、§4.3.1)。この stdout と、`PYSUITES_JOBS=1` で `a` の待ちを省く env を付けた同じ 3 member の stdout を、time 行・wall 行の値と jobs 行の値を伏せて比べ、byte で一致。加えて `a` の 2 行が連続し、その間に `b`・`c` の行が無いこと (block の連続性)、`a` の stderr の行が stdout の block の中にあること。SM4 (`b` の block が毎回 `a` より前) と SM5 (`b` の行は毎回 `a` の終了の行より前に出るが、J=1 の対照では後に出るので、byte の比較が毎回合わない) は毎回の run で殺される |
| **Q19** (interrupt) | J5: 中断で子を残さない | tree: `a` (すぐ緑)、`b` (自分の SIGINT の handler を入れる — handler は最初に `KeyboardInterrupt` の印を書き (印には自分の regime の directory が在るかも書く、Q22 (2))、それから `KeyboardInterrupt` を上げる (§6 の例外)。子 process を 1 つ (普通) 起動し、経路 (ii) の scene だけはもう 1 つ SIGINT を無視する子 (cap の 2 倍で自分から終わる、§4.4) を起動する。自分と子の pid・pgid を file に書き、1 行出して、来ない印を cap の 2 倍まで待つ (§4.4)。`KeyboardInterrupt` の後は子を `wait` する — 経路 (ii) では SIGINT を無視する子が終わらないので、`b` を終わらせるのは driver が猶予の後に group へ送る SIGKILL だけ)、`c` (pid・pgid を書いて同じ印を待つ)、`d` (緑)。`PYSUITES_JOBS=2`: `a` が終わると `c` が始まり、`b` と `c` が枠を持つので `d` は始まらない。pin は `_launch` の callback の中で pid の file ができるのを H まで待ち、Q22 (1) を assert してから signal を送る。経路 (i) と (ii) では signal の前後に Q28 の stage が入る (Q28 の行)。scene は scratch run を pin の session の中の新しい process group で起動する (§4.4)。経路: (i) scratch run の process group に SIGINT、(ii) 起動した PID に SIGTERM、(iii) 起動した PID に SIGHUP、(iv) SIGINT と SIGHUP を無視する設定で起動した driver の PID に SIGHUP を送り、続けて SIGQUIT (draft 4.4、Q25。draft 4.3 までは SIGTERM。SIGTERM は (ii) が持つ)。`a` は待たずに抜ける子を自分の group に 1 つ残す (Q26)。SIGKILL の経路 (SIGINT を無視する子) を (ii) の 1 つに置くのは、猶予の 5 s を 4 回払わないため (中断の手順は signal に依らず 1 つ、§4.3)。scratch run の `_launch` は `timeout=cap`。各経路で (どれも event と順、経過時間は見ない。(3) だけ §6 の例外): (1) driver が経路の最初の止める signal N で死んでいる: `_launch` の返す status が −N (`Popen` の returncode。draft 4.6、PM 1650 (1))。`128 + M` の exit (再送を落とした driver、SM28) と、N 以外の signal での死は red。scene はこれを (3) より先に見る (最初の止める signal を取り違えた driver は猶予も打ち切り得るので)。経路 (iv) だけは §6 の「crash report を作らない」の差し替えで、status 131 と印を見る。(2) `a` の `ok` 行が出る、`b` の 1 行の後に `interrupted (still running)`、`c` も `interrupted (still running)`、`d` は `interrupted (not started)`、この順。(3) `b` が `KeyboardInterrupt` の印を書いている。(4) `b`・その子・`c` の pid が居なくなる (`b` と `c` は driver が reap 済み。`b` の子は孤児として init が reap するので、pin は居なくなるのを cap まで待つ)。pin は記録した group を scene の run ごとに止める (§4.4)。SM17 (SIGKILL を送らない) では経路 (ii) で `b` が子の `wait` で止まり、driver は `b` を reap できず終わらないので、`_launch` の cap (H_m) が尽きて red (`hung: scratch run`)。SM9 (loader を止めずに抜ける) では `b` に SIGINT が届かないので、driver が終わった後の (3) で red (`KeyboardInterrupt` の印が無い。event で、(4) の待ちには届かない。cap は H のまま、draft 4.3) |
| **Q20** (sched) | J3: 上書きの検査と非継承 | `PYSUITES_JOBS` = `0` / `-1` / `x` / 空 / ` 2` のそれぞれで red、`jobs` の FAIL 行で名指し、`test` 行は 0。`PYSUITES_JOBS=2` の run で member が `PYSUITES_JOBS` を環境に持たないこと、jobs 行が `jobs 2 (PYSUITES_JOBS)` であること。上書きなしの run で jobs 行の source が `process_cpu_count()=` で始まること |
| **Q25** (interrupt) | J5 × J7: 止める signal 4 種と継いだ SIG_IGN (PM 1644) | 新しい scratch run を足さず、Q19 の 4 経路に signal を 1 つずつ割り当てる: (i) SIGINT、(ii) SIGTERM、(iii) SIGHUP、(iv) SIGQUIT。経路 (i)〜(iii) の Q19 (1)〜(4) と Q22 (3) が、その signal で handler の手順 (止める → reap → 報告 → tmp の削除 → その signal での死) が走ったことを event で示す (−2・−15・−1)。経路 (iv) は crash report を作らない形 (§6、PM の条件 (b)): scene は driver の写しに 差し替え (d1)・(d2) を当て、pin は signal を送る前に disposition の印で SIGINT・SIGHUP が SIG_IGN (継いだ)、SIGTERM・SIGQUIT が handler であることを assert し、それから SIGHUP (捨てられる) と SIGQUIT を送る。経路 (iv) の launcher は `RLIMIT_CORE` の soft を 1 にし (§4.4、draft 4.7、IMP-1)、(d1) の印で soft が 0 でないことも assert する。終わりは差し替えた最後の 1 文で、status 131 と (d2) の印 (N = 3、`RLIMIT_CORE` の soft = 0、N は SIG_DFL)。soft の始めの 0 でない値と終わりの 0 の組が driver の `setrlimit` を示し、SM37 (それを落とす) は (d2) の soft = 1 で red。手順が SIGQUIT で走ったことは同じ経路の Q19 (2)〜(4) と Q22 (3) が示す。SM23 (SIGQUIT を外す) と SM25 (継いだ SIG_IGN にも handler) は disposition の印で、signal を送る前に red (draft 4.6。draft 4.5 までは SIGQUIT を送って status の 131 / 129 で見ていた)。経過時間は見ない (status・印・順だけ) |
| **Q26** (interrupt) | J5: 終わった loader の group も止める (PM 1645、§4.3.1) | 新しい pin 本体の scratch run は足さない。Q22 の緑の run の 1 member と Q19 の `a` が、自分の group に子を 1 つ残して (`start_new_session` なし、待たない) 緑で終わる。子は pid・pgid を書いて来ない印を cap の 2 倍まで待つ (§4.4)。driver が終わった後、pin はその子の pid が居なくなるのを cap まで待つ (孤児は init が reap する。Q19 (4) と同じ形)。この待ちは **scene の本体の中**で、§4.4 の `finally` の後始末より前に置く (後始末が先に子を SIGKILL すると、SM24 の run でも子が居なくなり SM24 が生き残る。MIN-4)。緑の run は正常な終わり方の側、Q19 の 4 経路は中断の側を見る。event だけで、経過時間は assert しない |
| **Q27** (interrupt) | J5: 起動の窓 (PM 1650 (3)) | scratch run を 1 つ足す (1 member、緑の `PASSING`、cap は H)。scene は scratch の driver の写しの、止める signal の handler を入れる文の**直前**に、自分に SIGTERM を送る 1 文を足す (fault injection。`mutated_texts` と同じ当て方で、find はその handler を入れる文で、tree にちょうど 1 回現れることを assert する。SM の表には載せない。draft 4.7、MIN-5: draft 4.6 の「写しの先頭」では、driver の側の順 (handler → `mkdtemp`) を崩して `mkdtemp` を handler より前に置いた driver も、先頭の SIGTERM で tmp を作る前に死んで緑になった。直前に置くと、handler より前の段がすべて走った後に死ぬので、その driver は tmp を残して (2) で red。bash の側の順は SM32 が見る)。launcher が 4 つの止める signal を SIG_DFL にしているので、driver は bash の `exec` の後・handler の前に既定の動作で終わる — 時刻に依らずその窓を作る。assert: (1) status が −15 (SIGTERM による死)、(2) scene の `TMPDIR` (§4.4) が空 (bash の `pin_err` も run の directory も残っていない)。SM32 (bash が `exec` の前に run の directory を作る) は (2) で red。event だけで、経過時間は見ない |
| **Q28** (interrupt) | J5: job control の停止で loader の group も止まり、再開で動く (PM 1650 (2)) | 新しい scratch run を足さず、Q19 の経路 (i) と (ii) に stage を 1 つずつ足す。scratch の `b`・`c`、`a` の残した子 (Q26)、経路 (ii) の SIGINT を無視する子は、来ない印を待つ間に印 `tick` も見て、見たら最初の 1 回だけ `ran-<名前>` を書く (§6 の書き方)。**(i) 走っている間、SIGTSTP** (経路 (i)、pid の file ができ Q22 (1) を見た後、SIGINT の前): pin は scratch driver の group に SIGTSTP (端末の Ctrl-Z の形) → driver が止まるのを cap まで待つ (pin は親なので `waitid(P_PID, driver, WSTOPPED \| WEXITED \| WNOHANG \| WNOWAIT)`。止まらずに終わったら red) → `tick` を書く → `b`・`c`・`a` の子の 3 つ (`b` の普通の子は待たない: それは `b` と同じ group にいて、`b` の `T` が同じ `killpg` の結果を示し、group でなく PID に送る形は `a` の子 (終わった loader の group で loader でない process) が既に殺すので、足しても殺す変異が増えない。実装前の曖昧点 4) の state が全部 `T` (`ps -o stat=`) になるか、どれかの `ran-*` ができるかを cap まで待ち、`ran-*` なら red (driver が止まっている間に loader が走った。driver は自分を止める前に SIGSTOP を送り終えているので、`tick` は 3 つに SIGSTOP が保留された後に書かれ、正しい driver ではどれも `tick` を見る前に止まる) → driver の group に SIGCONT (`fg` の形) → 続けて経路 (i) の SIGINT。再開の性質はその後の Q19 (3) が示す (止まったままの `b` には SIGINT の handler が走らず、印が無い)。**(ii) 猶予の間、SIGTTOU** (経路 (ii)、SIGTERM の後): pin は `b` の `b-sigint` の印 (driver が SIGINT を送った = 猶予が始まった。`b` は SIGINT を無視する子を `wait` するので猶予は 5 s 続く) を cap まで待つ → driver の group に SIGTTOU (背景の job が `stty tostop` の下で端末に書いた時に kernel が送るものと同じ signal を kill で送る。scene に端末は無い) → driver が止まるのを cap まで待つ (止まらずに終わったら red) → `tick` を書く → SIGINT を無視する子の state が `T` になるか、その子の `ran-*` ができるかを cap まで待ち、`ran-*` なら red、その子が居なければ即座に red (driver が止まったのは SIGKILL の後 = 猶予の中で応じていない) → SIGCONT → 経路 (ii) の残り (猶予の後の SIGKILL)。2 つの stage は集合の 2 つの要素 (SIGTSTP・SIGTTOU) を送るので、集合を読まない driver も SIGTSTP だけを扱う driver も殺される (SIGTTIN は §6.3 の「SM にしないもの」)。(ii) は §6 の既知の例外に依る。event と順だけで、経過時間は assert しない |
| **Q22** (interrupt) | J5: tmp の所有と削除の順 | Q19 の 4 つの run をそのまま使い (Q19 と同じ scene の結果に Q22 の assert を当てる。同じ tree の run を 2 度払わない)、加えて緑の run と red の run を 1 つずつ: (1) `b` の `os.getppid()` が pin の起動した PID と等しい (`exec`)。signal を送る前に callback の中で assert する。(2) `b` の handler が最初に書く印 (§6 の例外) で、自分の regime の directory (`PYTHONPATH` の先頭の親 = run の tmp) が存在したことを pin が assert。(3) driver が終わった後、その tmp が存在しない — 経路 (i)〜(iv) と、緑の run と、red の run のそれぞれで。**古い順を捕まえること**: bash が EXIT trap で tmp を消す形 (SM13) では、`b` の親は起動した PID (= bash) ではなくその子の driver なので、(1) が signal を送る前に偽になる (hang を待たない)。どれも経過時間ではなく event の有無 |

### §6.3 変異 (SM、DM と同じ形)

規則は PR-a plan §6.3 と同じ。id は draft 1 の番号を保つ。置き場は PR-a と同じ 1 つの表
`python_suites_fixtures.SM_MUTANTS` (id → (find, replace) の組)、適用は `mutated_driver`、判定は `DriverCase.assertMutantKilled`。
`278a6d62` の表の id (#916 は表を変えていない) は SM1・SM6・SM7・SM8・SM12・SM14・SM15・SM19・SM20・SM21・SM22 で、下の 24 個と重ならない (#917 の SM26 も重ならない。SM27 は退役、下の「SM にしないもの」)。
`mutated_driver` は file 全体 (bash 部を含む) に適用するので、bash 部の変異 SM13 も同じ表に載る。
*(rebase onto `003aaef3`, #917)*: driver は `scripts/python_suites_driver.py` に移ったので、適用は `mutated_texts` に
なった — 各 find を `scripts/python_suites_driver.py` と `scripts/python-suites.sh` のうちそれを含むちょうど 1 つに当てる
(2 つを合わせて 1 回だけ現れることを assert)。SM13 は bash の file に、他の行は driver の file に当たる。表は 1 つのまま。

この PR で要ること (`278a6d62` の tree から):

- `test_python_suites_member.py` の `test_SM_mutants_are_killed` は `list(SM_MUTANTS)` を PR-a の 11 個の列と比べている (閉じた
  列)。この PR はその列を広げるか、閉じた列の確かめを別の 1 か所に移す (どちらかは実装が選ぶ。表は 1 つのまま)。
  性質は 2 つで、別々に確かめる (draft 4.3、IMP-2):
  - **PR-b の 24 個の変異**は、それぞれ kill の test を pin file のちょうど 1 つに持つ (下の表の File 列。SM35・SM36 は driver、ほかは sched か interrupt)。
  - **閉じた列**: `list(SM_MUTANTS)` が、すべての pin file の kill の test が名指す id の和に等しい。landed の置き場はそのまま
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

hang で殺す変異は SM2・SM17・SM24 の 3 つで、その run だけ cap = H_m (§6。SM9 は Q19 (3) の event で殺す、draft 4.3)。Q19 で殺す変異 (SM9・SM13・SM16・SM17・SM18) と
SM31・SM34 の scene は経路 (ii) の 1 つだけを回し、SM23・SM25・SM37 は経路 (iv) の 1 つ、SM28・SM29・SM30・SM33 は経路 (i) の 1 つ、SM24 は Q22 の
緑の run の 1 つ、SM32 は Q27 の run の 1 つ、SM35・SM36 は G15 の run の 1 つだけを回す (4 経路を回すのは pin 本体)。draft 4.6 の 9 つと draft 4.7 の SM37 は
どれも hang ではなく event で殺す (cap は H のまま)。どの変異の run も scratch の loader を残し得るので、§4.4 の
cleanup が scene の run ごとに後始末する。

| Id | 変異 (振る舞い) | 殺す pin | File |
|---|---|---|---|
| SM2 | J を無視して直列に走らせる | Q15 (i)、cap = H_m (`a` の `b` の印の待ちが H_m で尽きて red、`hung:` の名指しを見る。変異の側でだけ尽きる) | sched |
| SM3 | 上限を守らない (全部を一度に起動) | Q15 (ii)。極端な負荷で 3 番目の起動が 5 s を越えると生き残り得る (偽の緑の向きだけ) | sched |
| SM4 | 終わった順に block を出す | Q16 | sched |
| SM5 | 出力を捕まえずに流す (block にしない) | Q16 (連続性と stderr の位置) | sched |
| SM9 | 中断で loader を止めずに抜ける | Q19 (ii) の (3) (`b` に SIGINT が届かず `KeyboardInterrupt` の印が無い。driver が終わった後の event で、cap は H のまま。残った `b`・`c` は §4.4 の run ごとの後始末が止める) | interrupt |
| SM10 | `PYSUITES_JOBS` を loader に渡す | Q20 | sched |
| SM11 | 不正な `PYSUITES_JOBS` を黙って既定にする | Q20 | sched |
| SM13 | bash 部を `exec` しない形に戻す (driver を bash の子として走らせる。find は draft 4.6 の最後の行 `exec python3 -I "$root/scripts/python_suites_driver.py" run`) | Q22 (1) (経路 (ii) の scene、signal の前の callback で偽。hang を待たないので cap は H のまま) | interrupt |
| SM16 | driver が loader を止める前に tmp を消す | Q22 (2) | interrupt |
| SM17 | 猶予の後の SIGKILL を送らない | Q19 (ii)、cap = H_m (`b` が子の `wait` で止まり driver が終わらない。`_launch` の H_m が尽きて red) | interrupt |
| SM18 | 中断時に走っていた member の途中の block を出さない | Q19 (`b` の 1 行) | interrupt |
| SM23 | 止める signal の集合から SIGQUIT を外す (PM 1644) | Q25 (経路 (iv) の scene。signal を送る前の disposition の印 (d1) で SIGQUIT が SIG_DFL なので red。kill の判定は (d1) の印の message (SIGQUIT が SIG_DFL) で、`assertMutantKilled` の理由の引数で見る (構文の誤りや別の assert の red では数えない、実装前の曖昧点 5)。SIGQUIT は送られず、どの process も SIGQUIT で死なない (§6 の「crash report を作らない」、draft 4.6、PM の条件 (b))。event で cap は H。scratch driver は `_launch` の中断経路 (SIGINT・SIGCONT・SIGKILL) が止め、残った loader は §4.4 の後始末が止め、tmp は scene の `TMPDIR` の下にあって pin の tmpdir の後始末が消す (draft 4.5、MIN-9)。draft 4.5 までの殺し方 (SIGQUIT を送り、既定の動作で死んだ driver の status を見る) は macOS で run ごとに crash report を 1 つ書いた) | interrupt |
| SM25 | 起動時に SIG_IGN を継いだ止める signal にも handler を入れる (draft 4.5、MIN-3) | Q25 (経路 (iv) の scene。disposition の印 (d1) で SIGHUP が handler なので、signal を送る前に red。kill の判定は (d1) の印の message (SIGHUP が handler) で、`assertMutantKilled` の理由の引数で見る (構文の誤りや別の assert の red では数えない、実装前の曖昧点 5)。event で cap は H) | interrupt |
| SM24 | 止める手順で生きている loader の group だけに signal を送る (終わった loader の group を飛ばす、PM 1645) | Q26 (Q22 の緑の run、cap = H_m。残した子が居なくならず `hung: leftover child` で red。子は §4.4 の後始末が止める) | interrupt |
| SM28 | 終わり方で最初の止める signal を自分に送らず、`128 + N` で exit する (draft 4.5 の形、PM 1650 (1)) | Q19 (1) (経路 (i) の scene、status が 130 で −2 でない。event で cap は H) | interrupt |
| SM29 | job control の停止で loader の group に SIGSTOP を送らず、driver だけが止まる | Q28 (i) (経路 (i) の scene、driver が止まっている間に `b`・`c` が `tick` を見て `ran-*` を書く。event で cap は H。`_launch` の中断経路の SIGINT → SIGCONT で driver は止める手順を走らせて終わる) | interrupt |
| SM30 | 再開で loader の group に SIGCONT を送らない | Q19 (3) (経路 (i) の scene、Q28 (i) の後。止まったままの `b` は SIGINT を処理できず、猶予の後の SIGKILL で終わるので印が無い。event で cap は H) | interrupt |
| SM31 | 止める手順の猶予の間は job control の停止に応じない (scheduler の間と最後の reap の後だけで応じる) | Q28 (ii) (経路 (ii) の scene。driver は猶予の後の SIGKILL と reap の後に止まるので、止まった時に SIGINT を無視する子が居ない。event で cap は H) | interrupt |
| SM32 | bash 部が `exec` の前に run の directory を作る (draft 4.5 の順、PM 1650 (3)) | Q27 (2) (scene の `TMPDIR` に directory が残る。event で cap は H) | interrupt |
| SM33 | SIGSTOP を生きている loader の group にだけ送る (終わった loader の group を飛ばす。SM24 の job control 版) | Q28 (i) (経路 (i) の scene、`a` が残した子が `tick` を見て `ran-a-child` を書く。event で cap は H) | interrupt |
| SM34 | job control の停止 signal の集合から SIGTTOU を外す (draft 4.6、driver の決定) | Q28 (ii) (経路 (ii) の scene。SIGTTOU が既定の動作で driver だけを止め、SIGINT を無視する子が `tick` を見て `ran-*` を書く。event で cap は H) | interrupt |
| SM35 | guard の copy の失敗で止まらずに走る (fail open、PM の条件 (a)) | G15 (1)・(3) (exit が 1 でなく、`member(s) in` の行が出る。event) | driver |
| SM36 | guard の copy の失敗で、作った tmp を消さずに exit 1 (PM の条件 (a)) | G15 (4) (scene の `TMPDIR` に directory が残る。event) | driver |
| SM37 | 終わり方の段 1 (`RLIMIT_CORE` の soft を 0 にする、§4.3。focused re-review 4 の IMP-A から signal に依らず毎回) を落とす (draft 4.7、IMP-1。置き換えは `setrlimit` の文を `pass` にし、構文を保つ、focused re-review 2 の MIN-D) | Q25 (経路 (iv) の scene。launcher が soft を 1 にしているので、(d2) の印の soft が 1 のままで red。kill の判定は (d2) の印が soft = 1 であることで、`assertMutantKilled` の理由の引数 `(d2) RLIMIT_CORE soft is 1` で見る (どれかの red では数えない、実装前の曖昧点 5)。段 2 は残るので (d2) の disposition の組は正しい driver と同じ。SIGQUIT は段 2 の前に handler が扱い、終わりは差し替えた `os._exit` なので、どの process も SIGQUIT で死なない (§6 の「crash report を作らない」)。event で cap は H) | interrupt |

**SM にしないもの (draft 4.6)**:

- **SM27 は退役 (番号を再利用しない)**: 実装の commit `fd5e18cb` が足した変異 (`run ROOT TMP` が TMP を、自分の作った directory で
  なくても消す) は、その guard (`os.path.realpath(tmp)` が driver 自身の写しの 2 つ上の directory = bash が作った tmp と等しい時だけ消す) と kill の test (`scripts/test_python_suites_driver.py`
  の `test_SM27_mutant_is_killed`) とともに、(3) と同じ実装の commit で外す (driver の決定)。同じ scene を使う対の test
  `test_P5c_a_foreign_tmp_directory_is_left_alone` と、2 つが共に呼ぶ `foreign_tmp_scene` (どれも `scripts/test_python_suites_driver.py`、
  `66a0b88f` で 688〜715 行の 28 行) も同じ commit で外す (draft 4.7、MIN-6): scene は `run ROOT TMP` の形で driver を直接呼ぶので、
  TMP を引数に取らない `run` では成り立たず、守る性質 (作っていない directory を消さない) は下の構造で成り立つ。(3) の後の `run` は TMP を引数に取らず、
  消すのは自分の `mkdtemp` が返した path だけなので、「作っていない directory を消さない」は構造で成り立ち、壊す変異の find が
  残らない。SM27 の番号は後の変異に使わない (記録の読み違いを避けるため)。
- **SIGTTIN を集合から外す変異**: 置かない。SIGTTIN は SIGTSTP・SIGTTOU と同じ 1 つの集合・同じ handler・同じ応じ方を通り、集合の
  要素ごとに違う code は無い (§4.3)。Q28 の 2 つの stage は SIGTSTP と SIGTTOU を送るので、集合を読まない形と SIGTSTP だけを扱う形は
  殺される。残るのは集合の定数から SIGTTIN だけが落ちる形で、それを殺すには 3 つ目の stage が要る (経路 (iii) か (iv) に足す)。
  集合を 1 つの定数に置き、header の INTERRUPTION が 3 つを名指すこと (§12 の 5) で保つ。
- **端末への書き込みから生じる SIGTTOU (記録だけの handler の livelock、§4.3)**: pin には端末 (pty) と別の scratch run が要るので
  置かない。Q28 (ii) は SIGTTOU を kill で送るので、記録だけの handler と handler の中で応じる形を区別しない。性質は「handler は
  loader の起動の区間の外でその場で応じる」構造 (§4.3) で保ち、§12 の 16 が tree で確かめる。

---

## §7 Layering check / scope

**VM host/ / ECS-native**: 対象外 (`crates/` に触れない)。

**変更する file** (実装 PR の `git diff --name-only origin/main...HEAD` の見込み): `scripts/python-suites.sh`、
`scripts/test_python_suites_sched.py` (NEW)、`scripts/test_python_suites_interrupt.py` (NEW)、`scripts/test_python_suites_member.py` (Q14 の `PYSUITES_JOBS` の明示と `=2` の形、
Q17 (c2) の確かめ方の置き換えと、その landed の comment を §6.1 の Q17 の行に向け直すこと、Q21 の jobs 行、SM の閉じた列、§6.3)、
`scripts/python_suites_fixtures.py`、`.github/workflows/ci.yml` (comment だけ)、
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

**R5 の読み方 (M1)**: (1) 終わった member の block と `interrupted` の行が log にある → cancel は driver が handler を持つ
signal で、猶予と報告が runner の kill より先に済む。設計は変えず、§2 の J5 × J8 の行が CI の cancel でも成り立つことの記録に
なる。(2) jobs 行より後に何も無い、または block はあるが `interrupted` の行が無い → runner が handler を通らない signal を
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
run id、end-to-end の秒、jobs 行の J、`ceil(4 x t min) = k, not above 24, so the value stays 24` (§8.1 の見込みは k ≈ 17、16〜17、draft 4.2。
余裕は小さいので、R4 の t が 6 分を越えれば (k ≥ 25) raise-only の規則どおり上げる)。

---

## §9 Edge-dense assessment

program 全体は edge-dense (umbrella §2) で、PM 1639 が umbrella + per-PR plan に分けた。この memo はその per-PR slice で、
J3・J5・J6 を含む 18 組と、並列で中身が変わる 4 組を §2 に列挙した。実装前の `/elidex-plan-review` は必須。承認済みの
umbrella の下で plan-review を通れば終端の単位 (umbrella §5.4)。

---

## §10 Open questions

**PM への問い**: 1 件 (draft 4.5、MIN-8、scope): `scripts/python-suites.sh` が 998〜1002 行の見込みで 1000 を越え得る (§7)。
seam の候補は driver の heredoc を `scripts/python_suites_driver.py` に移すこと (#916 の先例)。分割するか、するなら standalone の
prereq か PR-b の中か。draft 4 の designer が開いた「要求 (a) の置き場」は driver が決めた (header の THE PROCEDURE step 4、§4.5)。draft 1 の Q2 = R3 の幅は PM 1640 が答えた (§8.2)。

**driver への問い**: 0 件。draft 4.1 の 1 件 (sched の pin を複数の member の file に割るか) は driver が決めた (draft 4.2): cohesion
の seam で scheduling (`test_python_suites_sched.py`) と interruption (`test_python_suites_interrupt.py`) の 2 本に割る (§6 冒頭)。
PR-b の新しい file の中の決定で、決まった決定は変えない。見積りの効果は Linux の J = 2 の wall 約 278 s → 約 233 s、R4 約 287 s →
約 242 s、§8.3 の k 約 20 → 約 17 (§8.1。どれも推定で、R4 が置き直す)。

**事実の確認**: 0 件。umbrella §9 の FQ1 (→ §4.5) と FQ3 (→ §4.4) は 2026-12-07 に閉じた (draft 3 で umbrella §9 の「閉じた」を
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

**範囲の明示 (slot にしない)**: §4.4 の cleanup の残る範囲 (記録した group の ID の再利用、秒の窓) も同じ種類。§4.3 の限界 3 つ (group を離れた子孫、driver への SIGKILL、driver への SIGSTOP) は guard の stated limit と同じ種類の「範囲の明示」で
(終わった loader の group の ID の再利用は §4.3.1 が、起動の窓は §4.3 (draft 4.6) が構造で閉じたので limit に入らない。job control の
停止 3 つは §4.3 が直したので limit に入らない)、slot にしない (前者を直す機構は member の側にあり、admission は既に自分で止めている。
後の 2 つは handler を持てない signal の性質)。

---

## §12 Exit criterion

1. **Green**: `bash scripts/python-suites.sh` が pin の interpreter で緑 (§8.2 の R1〜R3)、`tools` job が緑 (R4)。
2. **pin**: §6.1 の変更 (G15・G16 を含む) と §6.2 の Q15・Q16・Q19・Q20・Q22・Q25・Q26・Q27・Q28 が緑、§6.3 の 24 の変異が全部殺される。
   新しい pin は 2 本の member (`scripts/test_python_suites_sched.py` に Q15・Q16・Q20 と SM2・SM3・SM4・SM5・SM10・SM11、
   `scripts/test_python_suites_interrupt.py` に Q19・Q22・Q25・Q26・Q27・Q28 と SM9・SM13・SM16・SM17・SM18・SM23・SM24・SM25・SM28・SM29・
   SM30・SM31・SM32・SM33・SM34・SM37) で、両方が `PIN_FILES` (P6) と header の pins の段落にある。SM35・SM36 の kill は
   `scripts/test_python_suites_driver.py` (G15)。PR-b の 24 個の変異はそれぞれ kill の test を pin file のちょうど 1 つに持つ。それとは別に、閉じた列 `list(SM_MUTANTS)` が全 pin file の
   kill の test が名指す id の和に等しいことを 1 か所で確かめる (landed の置き場 — SM1 は member と regime、SM8 は regime、SM12 は
   driver — は変えない。§6.3、draft 4.3)。
3. **下限**: R1 の wall ≤ 1.2 × 同じ run の最長の time 行。
4. **§5 行 9 が live tree で 0 件**: R1〜R3 が緑 (umbrella §9 FQ1 は「書き込みなし」で閉じた)。
5. **header**: step 4 と INTERRUPTION の文言が §4 の案文どおり。
6. **tree**: bash 部の最後の行が `exec python3 -I "$root/scripts/python_suites_driver.py" run "$root"` で、bash 部に `mktemp -d` も `cp` も
   無い (bash が作る一時の物は `pin_err` だけで、`exec` の前に消える)。driver は止める signal の handler を module の最初に入れ、tmp を
   作るのは `run` の中 (handler の後) の 1 か所、消すのも `run` の 1 か所で、消す path は `mkdtemp` が返したものだけ。guard と自分の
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
11. **後始末 (draft 4.1、IMP-B)**: scratch run を起動する sched と interrupt の pin は、scratch の member が書いた pid・pgid を記録し、
    scene の run ごとに (`finally` で) 記録した group に SIGKILL を送り、各 `_launch` の後に居ない group を記録から外す (名前の
    pattern を使わない。helper は fixtures に 1 つ、§4.6。draft 4.3、MIN-a・MIN-b)。確かめ: 2 つの pin の
    file をそれぞれ (変異の kill を含めて) 走らせた後、記録した group が 1 つも存在しない (`os.killpg(pgid, 0)` が `ProcessLookupError`。孤児の reap を H まで
    待つ)。
12. **pid と印の file (draft 4.1、MIN-2・MIN-4)**: この PR の scene の pid と印の file が一時名 + `os.replace` で書かれ、Q17 (c2)
    が `killpg(pid, 0)` の前に pgid = PID を assert している。
13. **止める signal (draft 4.4、PM 1644)**: driver の止める signal の集合が SIGINT・SIGTERM・SIGHUP・SIGQUIT の 4 つで、継いだ SIG_IGN
    には handler を入れない。header の INTERRUPTION が §4.3 の案文どおり 4 つを名指す。Q25 が緑で SM23・SM25 が殺される。driver は最初に受けた止める signal で自分を終わらせる (返った時だけ `128 + N`)。**終わり方の 4 段 (focused re-review 4 の IMP-A)**: どの終わり方 (GREEN・RED・copy の失敗・例外・中断) も、tmp の削除と flush の後に同じ順で `RLIMIT_CORE` の soft を 0 (signal に依らず毎回) → handler を入れた止める signal をすべて SIG_DFL (継いだ SIG_IGN は触らない) → 記録を読む → 決める (記録があれば送り直し、無ければ原因ごとの exit / 投げ直し) を走らせ、この順を外れて終わる経路が tree に無い (段 2 の後の止める signal は既定の動作で driver を終わらせる)。例外で終わる run が送り直す時は、直前に traceback を stderr に best-effort で出す (handler の外、MIN-a)。Q19 (1) は経路 (i)〜(iii) で −N を期待し、SM28 が殺される (draft 4.5、MIN-3。draft 4.6、PM 1650 (1))。tree の形 (draft 4.7、MIN-4): 終わり方の自分への送り直しは 1 つの文で、その text は job control の停止で自分に S を送る文と違い (§6 の (d2) の find が tree にちょうど 1 回現れる)、終わり方に signal ごとの分岐は無い (focused re-review 4 の IMP-A で `RLIMIT_CORE` の段も signal に依らない)。経路 (iv) の launcher は soft を 1 にし、(d1) の印で 0 でなく (d2) の印で 0、(d2) の印で SIGTERM・SIGQUIT が SIG_DFL かつ SIGINT・SIGHUP が SIG_IGN であることを Q25 が見て、段 1 を落とす SM37 が soft = 1 で殺される (draft 4.7、IMP-1)。どの scene も段 2 の後の driver に SIGQUIT を送らない (§6 の「段 2 の後の SIGQUIT」)。`assertMutantKilled` の理由の引数が `hung=` を置き換えた 1 つの引数で、理由の文字列は scene が組み立てる印 (MIN-c)。
14. **終わった loader の group (draft 4.4、PM 1645)**: driver は loader を止める手順の後まで reap せず (終わりは `WNOWAIT` で見る)、
    中断でも正常な終わり方でも「起動した loader の group すべて」に止める手順を当ててから tmp を消す。`run` に `killpg(pgid, 0)`
    の probe で group を選ぶ段が無い。Q26 が緑で SM24 が殺される (残した子の消滅の待ちは scene の本体で、後始末の前)。
15. **draft 4.5 (`229249f7` の再 review)**: 記録した group への `killpg` は `ESRCH` と `EPERM` を無視し、猶予の終わりは `waitid`
    (`WNOWAIT`) で読む (IMP-1)。Q16 は member `c` の開始の印を待つ event だけの形で、SM4・SM5 が毎回の run で殺される (IMP-2)。
    driver は止める手順の前に `Popen.poll` / `wait` / `send_signal` を呼ばない (MIN-6)。interrupt の scene は scratch の driver の
    `TMPDIR` を scene の directory の下に向ける (MIN-9)。§10 の分割の問いに PM の答えがある (MIN-8)。
16. **draft 4.6 (PM 1650)**: (2) job control の停止 signal (SIGTSTP・SIGTTIN・SIGTTOU) は 1 つの集合で、handler は最初の loader の前に
    入り最後の reap の後に SIG_DFL に戻る (継いだ SIG_IGN には入れない)。この戻しは終わり方の 4 段 (13、§4.3) より前で、4 段は止める
    signal だけを SIG_DFL に戻す — 4 段の段 1〜4 の順はどの終わり方でも同じで、job control の停止の戻しとは別の段 (focused re-review 4
    の IMP-A)。handler は loader の起動の区間の外ではその場で応じ、区間の
    中では記録して区間の終わりで応じる (記録だけの handler を待ちの loop で読む形が tree に無い、§4.3): reap していない loader の
    group すべてに SIGSTOP → 受けた signal を SIG_DFL にして自分に送る → 再開で**まず** S の handler を入れ直し、**それから**同じ group に
    SIGCONT (draft 4.7、MIN-1。間に来た 2 つ目の S は記録に畳まれる)。止める手順の reap (最初の reap から、最後の loader を「reap して
    いない」集合から外すまで) は起動の区間と同じ記録だけの区間で、reap 済みの PID の group に SIGSTOP・SIGCONT を送る経路が無い
    (draft 4.7、MIN-2。`pthread_sigmask` の 2 つ目の機構は無い)。記録だけの flag を終える 3 か所 (応じ方の終わり・起動の区間の
    終わり・reap の区間の終わり) はどれも flag を先に下ろしてから記録を取って空にし (間に呼び出しの無い 1 文
    `s, self.rec = self.rec, None`、focused re-review 3 の MIN-1)、その後で応じ、記録が空になるまで繰り返す (handler は入れ子に走る、
    focused re-review 2 の MIN-A)。どの handler も stdout・stderr に書かず、reap せず、例外を投げず、呼ぶのは `os.killpg`・`os.kill`・
    `signal.signal`・`os.getpid()`・`time.monotonic()`、属性の読みと代入、素の制御 (`except OSError` を含む) と同じ禁止に従う driver の
    helper だけ (draft 4.7、MIN-3。focused re-review 2 の MIN-B、focused re-review 3 の MIN-3)。猶予は止まっていた時間を
    数えない (締め切りのずらしは handler の中の `time.monotonic()` の差で、`responding` を下ろす前に足す、focused re-review 3 の MIN-2)。Q28 が緑で SM29・SM30・SM31・SM33・SM34 が殺される。`_launch` の中断経路は SIGINT の後に SIGCONT を送り、Q19 の scene は
    pin の session の中の新しい process group で scratch run を起動し、scratch の launcher は job control の停止 signal 3 つも SIG_DFL に
    戻す。(3) Q27 が緑で SM32 が殺される (Q27 の差し替えは止める signal の handler を入れる文の直前で、find はちょうど 1 回、draft 4.7、MIN-5)。G15・G16 が §6.1 の形 (exit 1 ちょうど、今の文言、`member(s) in` なし、scene の `TMPDIR` が空)
    で緑で、SM35・SM36 が殺される (PM の条件 (a))。実装の commit `fd5e18cb` の rmtree の guard・SM27・その kill の test は (3) と同じ
    実装の commit で外れていて、`SM_MUTANTS` に SM27 が無く、後の変異もその番号を使っていない。
17. **crash report (draft 4.6、PM の条件 (b))**: §6 の「crash report を作らない」のとおり、どの scene も core を書く signal を既定の
    動作のままの process に送らない。Q25 の経路 (iv) は差し替え (d1)・(d2) で判定し、SM23・SM25 は signal を送る前に red になり、SM37 は (d2) の soft で red になる
    (どちらも SIGQUIT で死ぬ process は無い)。interrupt の pin file の (r1) が緑で (`.ips` の parser の literal の対照が通り、増えた `.ips`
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

---

## §13 Coordination

相手の一覧は umbrella §6。landing の前に PR-a plan §13 の走査 command を再実行する。

新しい `test_*.py` を足す PR は、この PR の後では他の member と同時に走る。その member が固定の path に書くか、短い待ちの
上限を持つなら、その PR の `tools` job が揺れ得る (§5 行 9)。走査で見つかった PR は umbrella §6 に行を足す。
この PR の後、member が自分の group に残して待たなかった子は run の終わりに driver が止める (§5 行 6b、§4.3.1)。run の後まで
子が生き残ることに頼る member は無い (§4.5 の census は子の寿命に触れていない。在れば走査で umbrella §6 に行を足す)。

§10 の分割の問いで driver の heredoc を別の file に移すなら、python-pin PR-2 (下) の Step 1 と driver の文面の重なりも
その file に移る (draft 4.5、MIN-8)。この PR 自身は set に member を 2 本足す (21 → 23、scripts の root は 6 → 8、draft 4.2)。`PIN_FILES` (fixtures) と header の pins の
段落を同時に触る PR があれば (下の 2 つは触らない — driver が 2026-12-08 に確かめた: `git grep -n 'PIN_FILES' 375369ec -- docs/plans/2026-10-python-pin-pr2-*.md` と `78a78c4f -- docs/plans/2026-12-local-ci-exclusive-lock.md` が 0 件、対照の同じ式は `278a6d62 -- docs/plans` で 17 件。PR-2 の plan の「§9 SM1–SM6」は plan の sweep の行の番号で、`SM_MUTANTS` の id ではない)、後に入る側が 2 本の名前を両方とも合わせる。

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
