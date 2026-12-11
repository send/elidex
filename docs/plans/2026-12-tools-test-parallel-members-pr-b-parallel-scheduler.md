# PR-b plan — tools-test: 上限 J の並列、捕獲と解放の順、止め方と tmp の所有 (draft 6.0、2026-12-09)

**Tier (PM 1662・PM 1663)**: **tier (1)** = 並列が member を黙って落とさないこと (scheduler・解放の順・accounting・complement の検査とその pin) — §4.1・§4.2・§4.5・§6 (止める経路の Q19 を除く)・§8、engine と同じ厳密さで draft 5.0 から変えていない。**tier (3)** = 止める経路 (signal・止めた時の後始末・tmp の残り) — §4.3・§4.4 の `_launch`・§6.2 の Q19、単純さを優先し、穴は 1 行の限界として書き、実際に困った時に直す (plan-review の再走・変異・深い review の繰り返しは無い)。

## §0 Status

> **Amended 2026-12-10 by tooling review PR-6** (`docs/plans/2026-12-tooling-review.md` row D2 / Q4, user-approved PM 1668 (3)): SM2 (J ignored: one member at a time) is retired with its H_m (20 s) run. Its only kill was a hang, and a serial driver loses no member, only time (tier (3)). `SM_MUTANTS` loses the row, the pin files no longer name it, `H_M` and `assertMutantKilled`'s `reason=` (SM2's kill was its only caller) are gone. The closed-list check's logic is unchanged; only its two lists move SM2 from `pr_b` to `retired`. Q15's live-driver pins and SM3 / SM4 / SM5 / SM10 / SM11 / SM35 / SM36 are unchanged. Every SM2 / H_m mention below describes the state before this amendment.

**Lane**: CI/tools。**Program**: tools-test の member 並列、umbrella
[umbrella](2026-12-tools-test-parallel-members-umbrella.md) (以下「umbrella」)。**Slice**: PR-b、umbrella §5.1 の 2 行目。
**前の slice**: [PR-a plan](2026-12-tools-test-parallel-members-pr-a-member-interpreter.md) (member ごとの interpreter、直列)。
この PR は PR-a の後に入る。

**Nature**: repo infrastructure — `scripts/python-suites.sh` (bash 部の最後の行、header)、driver の file
`scripts/python_suites_driver.py` (scheduler、tmp を作って消すこと、guard と自分の copy、止める経路)、新しい pin の member 2 本
`scripts/test_python_suites_sched.py` (NEW、scheduling)・`scripts/test_python_suites_interrupt.py` (NEW、止める経路)、既存の pin
`scripts/test_python_suites_member.py` (Q14・Q17 (c2)・Q21、§6.1) と `scripts/test_python_suites_driver.py` (G15・G16、§6.1)、helper
`scripts/python_suites_fixtures.py` (`_launch`)、`ci.yml` の `tools` job の comment、A-iii memo
(`docs/plans/2026-07-citation-hygiene-Aiii-suite-scheduler.md`) の改訂注記。`crates/**` と `_webref` の diff は 0。gate の意味 (何が red か)
の変更は §5 に列挙したものだけ。

**Status**: draft 6.0 (2026-12-09、plan delta 12)。**user の決定 (PM 1662・PM 1663、trial)**: test / CI の道具は「ここが壊れると engine の
欠陥を見逃すか」で 3 段に分ける — (1) 見逃しに直結するものは engine と同じ厳密さ、(2) 偽の red は中くらいに直す、(3) どちらでもないもの
(止めた時の後始末・local の使い勝手・signal の扱い) は単純さを優先し、穴は 1 行の限界として書く。CLAUDE.md の設計原則は engine のためのもので、
test の道具にそのままは当てない。**#918 への当てはめ**: 止める経路は案 (ii) — loader は driver (= caller) の process group に居る (loader
ごとの session / group は作らない)。各 loader は数行で「SIGTERM を受けたら後始末」(SIGINT と同じ `KeyboardInterrupt` → 今ある `doCleanups` の
経路)。driver は自分の終わり方 (止める signal・例外) で、まだ走っている loader を PID で止めて reap する。TaskStop の約 1.5 s を越える後始末と、
正常な終わりで残るものは限界として書く (§4.3)。tier (1) の節と pin は変えていない。

**draft 6.0 で置き換わった決定 (短い記録。項ごとの表は `1dfb2a75` の §11)**: PM 1660 の「深さに依らず子孫を 1 つも残さない」は要求から外れた
(残り得るものは §4.3 の限界)。draft 5.0 の決定のうち (1) block + 保留の読み、(2) SIGQUIT を止める signal に、(5) `_launch` が SIGTERM を送って
待つ、(6) Q34・Q35 と `c` の孫、(8) loader ごとの session — は置き換わった。(3) tmp を driver が作って消す形、(4) 止められた run は `FAIL` の
1 行と exit 1、(7) member への契約の 1 文 — は残る。PM 1645 (終わった loader の group も止める) と PM 1644 のうち SIGQUIT の扱いは外れ、
PM 1644 の「無視を継いだ signal では止まらない」は条件 1 つとして残る (pin は無い)。PM 1656・PM 1657・PM 1660 の手順のうちこの決定と食い違う
部分 (plan-review の Step 1 からの再走、変異の表、止める経路の深い review) は置き換わった。PM 1661 の問い 1 (driver への SIGKILL) は
案 (ii) + 限界で閉じ、問い 3 (githooks admission)・問い 4 (loader の側の SIGINT の unblock) は限界の 1 行になった (§10)。

実装の基準は branch `ci-tools-test-parallel-sched` の `51d20a48` (PR #918。draft 4.12 までの実装が入っている。draft 5.0 は plan だけで、
実装されていない)。draft 6.0 の差分は §15 の spec のとおり coder が入れ、その後は `/code-review` (通常の tier) を 1 回 → local の CI → push →
CI → Codex は多くて 1 回 (PM 1663)。R1〜R4 はその head で測り直す (§8.2)。`/elidex-plan-review` は再走しない (§9)。

**Base**: origin/main `278a6d62` (#916 の merge = PM 1643 の prereq: offline guard を `scripts/python_suites_guard.py` に移した。fail closed、
pin G15。copy は driver が行う、§4.3)。

**決まっていること (開き直さない)**: umbrella §0 (案 (B)、PM 1639、PM 1640) と umbrella §5 の切り方。

**Altitude**: tier (1) の節は性質を決め、mechanism は実装が選び、各性質を §6 の pin で示す (例外は header の step 4 の案文、§4.1)。
tier (3) の止める経路は §15 が symbol の単位まで決める (coder に設計の判断を残さない)。

### §0.1 What this PR is

PR-a の後の driver は member を 1 つずつ、それぞれの interpreter で走らせる。この PR はそれを上限 J で同時に走らせる。
同時に走ると 3 つのことが要る: 終わった順を報告に出さないこと (出力の捕獲と解放の順、tier (1))、止められた時に走っている loader を
止めること (tier (3))、負荷で緑が崩れないことの測定。local の単独の wall の下限は最長の member (macOS の M1 で admission、約 350 s。Linux の PR-a の run では
`test_plan_memo_umbrella_check.py` の 111.6 s が最長で、admission は 108.2 s) になる。

---

## §3. Spec coverage map

**No spec surface** — shell script・その pin・CI job の comment・plan memo だけで、spec が定める振る舞いに触れない。外部の参照
は umbrella §0.5 の表 ([C1]・[C2]・[C5]・[C6]) で、`webref` の範囲外。表の形は PR-a plan §3 と同じ (preflight は label を
unmapped として soft-warn し exit 0)。

| Spec section | Step | Branch | Touch | Full enum | User-input flow |
|---|---|---|---|---|---|
| none (this memo) §4.1 | 並列度 J | 既定 / 上書き / 不正値 5 種 / set の大きさで頭打ち / loader に渡さない / jobs 行 / 開始順 | `run` の scheduler (NEW) | ✓ | no (入力は環境変数 1 つ) |
| none (this memo) §4.2 | 捕獲と解放 | member の file / stdout と stderr / 解放の順 / 見出し / 止められた時 | `run` の結果処理 | ✓ verdict prefix 4 種 (`G7_VERDICT_PREFIXES`) と time・wall・jobs の 3 行種 | no |
| none (this memo) §4.3 | 止め方と tmp の所有 (tier (3)) | `exec` / tmp を作ると guard・自分の copy の失敗 / 止める signal 3 種 (group へ / driver の PID だけへ) / driver の例外 / 止められた run の `FAIL` の 1 行と exit 1 / 限界 (stated) | bash 部の最後の行、driver の `run`・`schedule`、loader の `load` | 限界は §4.3 の一覧 | no |
| none (this memo) §4.4 | 入れ子 | scratch driver の J / fan-out の上限 / `_launch` の例外の経路 / scratch の loader の後始末と来ない待ちの上限 | `python_suites_fixtures._launch` | ✓ scratch の driver を起動する pin member (PR-a の後で 3 本: driver・regime・member、この PR で sched・interrupt が加わり 5 本) | no |
| none (this memo) §4.5 | 共有資源 | 固定の path への書き込み / port / 読むだけの machine 状態 / 読み残し | (変更なし。census) | ✓ 21 member (umbrella §9 FQ1 で閉じた 20 本と、PR-a が足した `test_python_suites_member.py`) | no |
| none (this memo) §8 | 時間 | 見積り / 負荷の測定 R1〜R4 / `tools` の `timeout-minutes` の再導出 / local critical path | `ci.yml` の `tools` comment | ✓ | no |

### §3.1 User-input touch audit + discovery method

**web-content の入力は無い。** 入力は CI の trigger、tracked file の集合、driver の環境変数 (新しく `PYSUITES_JOBS`、§4.1)。
`PYSUITES_JOBS` は driver が読んで検査し、loader に渡さない。

**Discovery method.** PR-a plan §3.1 と同じ。member ごとの時間は M1 の log (`m1-2026-12-07/m1a.log`、`m1b.log`、macOS) と、
PR-a の run 47841918875 の `Python suites` job の time 行 (Linux、§8.1)。

---

## §1 Ideal anchor — 並列の置き場は driver の 1 か所、tmp は driver が作って消す

PR-a が単位を member にしたので、並列の粒度は member になる。並列の機構は driver の scheduler 1 つで、J を決める規則も 1 つ
(*One issue, one way*)。mise.toml も ci.yml も値を持たない。

loader を起動する process と、loader が使う directory を消す process は同じ 1 つ (driver) にする。PR-a の後は bash が tmp を持ち、Python の
driver が loader を持っていて、測定 (umbrella §0.5 [C1]) は bash が子の生きている間に tmp を消すことを示した。止める経路そのものは
tier (3) で、ここに ideal を置かない (§4.3)。

---

## §2 Coupled invariants

この PR が成立させるのは J3・J5・J6、J > 1 の下で保つのは J4、掛かるのは J7・J8。J1・J2 は PR-a の終わりの状態として与件
(umbrella §2)。

- **J3 — 並列度の上限.** 同時に生きている loader は J 個以下。J は 1 つの規則で決まる (§4.1)。不正な上書きは red。上書きは
  member に渡さない。
- **J4 — 報告の決定性と帰属 (J > 1 の下で).** verdict 行の列は tree と各 member の結果だけで決まり、J にも終わった順にも
  依らない。各 member の出力は 1 つの連続した block で、(root, member) の順に出る。
- **J5 — 止められた run の終わり方 (draft 6.0、PM 1662・PM 1663。tier (3)).** 止められた run は緑にならない (`FAIL` の 1 行と exit 1 —
  この 1 点だけは tier (1) の側: 走らなかったものを緑に数えない)。止める signal か例外で終わる driver は、まだ走っている loader を PID で
  止めて reap し、その後に tmp を消す。loader は止める signal で member の後始末を走らせる。それ以上 (深さに依らず子孫を残さない、
  正常な終わりで残った子を止める、端末の意味論) は求めず、残り得るものは §4.3 の限界に 1 行ずつ書く。
- **J6 — 負荷耐性.** wall-clock の待ち (`timeout=` / `time.sleep` / readiness loop) を持つ member が、互いに、また nextest と
  同時に走っても緑である。推測ではなく final head での測定 (§8) で示す。
- **J7 — header が SSoT.** J の規則、捕獲と解放、止め方の文言は header にあり、pin がその文言と振る舞いを結ぶ (止め方は Q19 の 2 本だけ)。
- **J8 — 予算.** `tools` の `timeout-minutes` を再導出し、local の critical path の変化を §8 の手順で測る。

J3・J5・J6 を含む 18 組 (J5 を含む 7 組は draft 6.0 で tier (3) の形に書き直した):

| pair | intersection |
|---|---|
| J1 × J3 | J は「同時に生きている loader の数」で数える。1 loader = 1 member なので、J は member の同時実行数そのもの |
| J2 × J3 | 同時に走る member が同じ可変の資源を regime から受け取らない: `XDG_CACHE_HOME` は member ごと、proxy の port は読むだけの共有。`PYSUITES_JOBS` は regime key ではなく、loader の環境から落とす |
| J3 × J4 | 終わった順は J と負荷で変わる。解放は (root, member) 順に、前の member が全部報告された時だけ行うので、J は報告に現れない (jobs 行を除く) |
| J3 × J5 | 止まる時に走っている loader は J 個以下で、driver はその `Popen` を持っている (`live`)。止まると決まった後は新しい loader を起動しない |
| J3 × J6 | J が大きいほど負荷が増える。既定の J と、その 2 倍 (= local の CPU 数) で緑であることを §8 の R2 と R3 で確かめる |
| J3 × J7 | J の規則 (上書き・既定・頭打ち・非継承) は header の step 4 に書き、Q15 と Q20 が結ぶ |
| J3 × J8 | 見積りの wall は J と開始順で決まる (§8.1 の表)。J ≥ 3 で local の下限に届く見積り |
| J1 × J5 | 止める単位は loader の PID (= member)。driver は `Popen` を通して送る (`Popen` は reap 済みの PID に送らない) ので、名前の pattern も group の ID も使わない |
| J2 × J5 | guard は loader の中の性質で、止める経路に関わらない。regime が渡す directory (guard・cache) は tmp の下にあり、driver は loader を reap してから tmp を消す (Q19 (2) が後始末の時点で tmp が在ることを見る) |
| J4 × J5 | 止められた run の報告: 止める前に解放された member の block と verdict が (root, member) の順に出ていて、その後は `FAIL run: stopped by a signal …` の 1 行。走っていた member と始まっていない member は名指ししない |
| J5 × J6 | 猶予 (driver が loader に SIGTERM を送ってから SIGKILL まで、5 s、driver-defined) の中で終わらない後始末は切れる。supervisor が group を先に殺せばもっと短い (§4.3 の限界) |
| J5 × J7 | 入口 (`exec` の後は driver の PID)、loader の置き場 (driver の group)、止める signal 3 種、member への契約 (`finally` か `addCleanup`)、限界を header の INTERRUPTION に書き、Q19 (a)・(b) が結ぶ |
| J5 × J8 | CI の job timeout や cancel は外側の止め方で、何がどこに届くかは測っていない (§4.3 の限界、§8.2 の R5) |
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
  (途中の block と `interrupted` の行は draft 5.0 で外した、§4.3。PR-a の後の直列では途中の出力は live で出ていた — §5 の行 5)。
- **要約・wall 行**: PR-a と同じ。

### §4.3 止め方と tmp の所有 (J5。tier (3)、draft 6.0 = 案 (ii))

**求めるもの (PM 1662・PM 1663)**: 止められた run が緑にならないこと。止める signal で各 loader が member の後始末を走らせること。driver が
自分の終わり方 (止める signal・例外) で、走っている loader を止めて reap してから tmp を消すこと。それ以上は求めず、残り得るものは下の
限界に書く。この節は単純さで選ぶ — CLAUDE.md の設計原則の lens は当てない (PM 1662)。

**tmp の所有 (変えない)**: bash 部の最後の行は `exec python3 -I "$root/scripts/python_suites_driver.py" run "$root"`。bash は foreground の子を
待っている間の SIGTERM で、子が生きている間に EXIT trap を走らせる (umbrella §0.5 [C1]) ので、signal を受ける PID を driver そのものにする
([C2])。tmp は driver が `run` の中で `mkdtemp` し、guard と自分の copy を 1 つの関数 (`install`) で置き (fail closed、G15・G16・SM35・SM36 =
tier (1))、`run` の終わりに消す。bash が持つのは pin の一時 file (`pin_err`) だけ。

**機構 (案 (ii))**:

- **loader は driver の process group に居る。** `Popen` に `start_new_session` も `process_group` も渡さない (PR-a の後と同じ木の形)。
  よって caller や supervisor が group に送るもの — 端末の Ctrl-C、Claude Code の TaskStop (SIGTERM、約 1.5 s 後に group を kill。
  `taskstop-observation-2026-12-08.md` の測定) — は driver と全 loader に直接届く。後始末が間に合わない loader は孤児にならず、supervisor の
  kill で止まる。Ctrl-Z も group ごと止まる (PR-a と同じ)。
- **止める signal は SIGINT・SIGTERM・SIGHUP の 3 つ (`STOP_SIGNALS`)。driver も loader も同じ数行で扱う**: 起動時に無視されていない
  ものに handler `_stop` を入れる (`catch_stops`)。`_stop` は 3 つを SIG_IGN にしてから `KeyboardInterrupt` を上げる — 最初の 1 つだけが
  効き、2 つ目 (group への signal の後に driver が送る SIGTERM など) は始まった後始末を切らない。loader は SIGTERM だけは無視を継いでいても
  入れる (driver が loader を止める signal なので)。
- **loader**: `load` の最初で `catch_stops(always=(SIGTERM,))`。`KeyboardInterrupt` の後は今ある経路 — その時の test の `doCleanups()` を
  走らせて投げ直す。結果の file は書かれず、driver はその member を「結果の無い loader」として数える (止められた run は下の 1 行で red)。
- **driver**: `run` の最初で `catch_stops()`。`schedule` の loop は signal を見ない (保留の読みも block も無い)。`KeyboardInterrupt` でも
  ほかの例外でも `schedule` の `except BaseException` が `stop_loaders` を呼ぶ: まだ走っている loader (`live`) の各々に `Popen.terminate()`
  (SIGTERM を PID に。`Popen` は reap 済みの PID に送らないので PID の再利用に当たらない) → 猶予 `GRACE` = 5 s まで `wait` → 残りに
  `Popen.kill()` → `wait`。その後 `run` が tmp を消す。`KeyboardInterrupt` は `run` が受けて `FAIL run: stopped by a signal before every
  member was reported` の 1 行を出し、exit 1。ほかの例外はそのまま上がる (traceback、exit 1)。正常な終わりでは loader は全部終わって
  いて (`collect` が `Popen.poll()` で reap 済み)、止めるものは無い。
- **loader の終わりは `Popen.poll()` で見る。** `WNOWAIT` (`_exit_status`) は要らない — loader の group の ID を押さえるためのもので、group に
  送らなくなった。順の性質 (終わりを見た時に枠を空ける、Q16) は `poll()` で同じ。
- **SIGCHLD を SIG_DFL に戻す 1 文は残す** (理由が変わる: SIG_IGN を継ぐと kernel が loader を reap し、`Popen` は exit status を 0 と
  読む。verdict は `returncode == 0` を使うので、これは tier (1) の側)。

**designer の判断 (各 1 行)**:

- driver に handler は要る → 要る。signal が driver の PID だけに届いた時、loader を止める者が driver しか居ない。
- block + 保留の読み (draft 5.0) か handler か → handler。prelude の block・`HELD`・`INHERITED_MASK`・`_restore_mask`・`preexec_fn` が
  全部消える。失うのは「起動と記録の間の瞬間」の窓 1 つで、限界に書く。
- `WNOWAIT` / `_exit_status` → 消す (上)。SIGCHLD の戻し → 残す (上)。
- SIGQUIT → 扱わない (既定の動作。限界)。pin は core を書く signal をどの process にも送らない。
- 無視を継いだ signal → 条件 1 つで無視のまま (`nohup` の run を SIGHUP で止めない)。pin は無い。
- caller が block した signal → 何もしない (限界)。
- 2 つ目の signal で猶予を縮める → しない (`_stop` が無視にする。限界)。
- githooks admission の 3 か所 (`.claude/tools/githooks/test_githooks_admission.py` の :315・:348・:786 の `start_new_session=True`) → 直さない
  (案 (ii) に要らない。別の member で、自明な修正でもない)。限界に名指す。

**限界 (stated。header の THE STATED LIMITS。直すのは実際に困った時)**:

- driver だけへの SIGKILL: loader は member が終わるまで走り、tmp が残る。
- supervisor が最初の signal のすぐ後に group を kill する時 (TaskStop は約 1.5 s): それより長い後始末は切れ、tmp が残り得る。
- driver の PID だけに届いた signal は loader の PID にだけ渡る: member の子は member の後始末が止めるか、残る。
- member が自分の session か group に移した process (githooks admission の上の 3 か所、pin の `_launch` の scratch run)
  には、誰に送られた signal も届かない: 止めるのは member の `finally` / `addCleanup` だけ (header に member への契約の 1 文)。admission の
  3 か所は `Popen` の後に `finally` も `addCleanup` も見当たらず、hook の子が自分の上限まで残り得る。
- `KeyboardInterrupt` で loader が走らせるのは、その時の test の `doCleanups` だけ (`tearDown`・class・module の後始末は走らない)。
- 正常な終わり (GREEN / RED) は何も止めない: 終わった member が残した子は走り続ける (PM 1645 は置き換わった)。
- SIGQUIT は扱わない (group 全体が既定の動作で終わり、tmp が残る)。caller が block した止める signal は見えない。2 つ目の止める signal は
  猶予を縮めない。
- loader の起動 (`Popen` が返る) と記録 (`live` に入れる) の間、または driver が自分の例外で loader を止めている最中に届いた止める signal は、
  loader を 1 つ走らせたままにし得る (signal が group に届いていれば、その loader も自分で受けている)。
- GitHub Actions の cancel が何を送るかは測っていない (§8.2 の R5、push の後の観測だけ)。

header の INTERRUPTION の小節の全文 (今の 51 行を置き換える):

```text
# ----------------------------------------------------------------------------
# INTERRUPTION
#
# The last step of this script is `exec`: from then on the process the caller
# launched IS the Python driver, and the driver makes the temporary directory
# and is the one to remove it. The loaders run in the driver's own process
# group -- the caller's -- so whatever the caller or a supervisor sends to that
# group (a terminal's Ctrl-C; Claude Code's TaskStop: SIGTERM, then a kill
# about 1.5 s later) reaches the driver and every loader directly. The driver
# and each loader treat SIGINT, SIGTERM and SIGHUP alike (one that was ignored
# when the run started stays ignored, except that a loader always takes
# SIGTERM): the first raises KeyboardInterrupt, once, and later ones are
# ignored, so the cleanup it starts is not cut short by a second signal. In a
# loader the member's own cleanup then runs (its `finally` blocks and the
# current test's doCleanups). In the driver -- on a stop signal or any other
# exception -- no further loader starts; each loader still running gets SIGTERM
# by its PID, then SIGKILL if it has not ended within a grace period, and is
# reaped; only then is the directory removed. A run a stop signal ended has
# reported the members released so far, fails with one line saying it was
# stopped, and exits 1. A member that starts a process in a session or group
# of its own stops it in a `finally` or an `addCleanup` of the test that
# started it.
# THE STATED LIMITS (this part is kept simple on purpose; each is fixed when
# it hurts):
# - SIGKILL to the driver alone leaves its loaders running until their members
#   end, and the directory behind.
# - A supervisor that kills the group soon after its first signal (TaskStop:
#   about 1.5 s) cuts short any cleanup that takes longer; the directory may
#   stay.
# - A signal sent to the driver's PID alone is passed on to the loaders' PIDs
#   only: a member's children are stopped by their member's cleanup or not at
#   all. A process a member moved to a session or group of its own gets no
#   signal, whoever was signalled.
# - On KeyboardInterrupt a loader runs only the current test's cleanups:
#   tearDown and the class and module fixtures are not run.
# - A run that ends normally stops nothing: a child a finished member left
#   behind runs on.
# - SIGQUIT is not handled (the default action for the whole group; the
#   directory stays). A stop signal the caller had blocked is never seen. A
#   second stop signal does not shorten the grace period.
# - A stop signal that arrives in the instant between a loader's start and the
#   driver recording it, or while the driver is already stopping its loaders
#   for an exception of its own, can leave a loader running until its member
#   ends.
# - What a GitHub Actions cancel sends is not measured.
```

### §4.4 入れ子の driver と fan-out

pin の member (`scripts/test_python_suites_{driver,regime,member}.py` と新しい `sched`・`interrupt`) は scratch repository で driver を
起動する。入れ子の driver も同じ規則で J を決める (上書きは継がない、§4.1)。入れ子の幅は `min(既定 J, scratch の set)`。

- **上限**: 外側の J 個の loader のうち、driver を起動する pin member は同時に高々 5 本で、各々が 1 度に起動する scratch driver は 1 つ。
  driver と loader の数は 1 + J + 5 × (1 + min(J, S)) + (1 + min(J, S)) (最後は G7 の入れ子の 1 段) で抑えられる。S は scratch の set の
  最大で **7** (G7。umbrella §9 FQ3)。Q15 の 3 member、Q19 の 2 member はどれも 7 を越えない。
- **`_launch` の終わり方は 1 つ (tier (3)。PR-a の形に戻す)**: scratch run は自分の session で起動する (pin が scratch run の group に
  signal を送れるように。umbrella §0.5 [C6])。例外・timeout・pin 自身が止められた時 (`KeyboardInterrupt`) のどれでも、scratch run の group に
  SIGKILL を送って reap し、例外を投げ直す。scratch の loader は scratch driver の group に居る (§4.3) ので、この 1 つの SIGKILL が driver と
  loader の両方に届く。draft 4.12 / 5.0 の SIGINT → 猶予 → SIGKILL、`before_signals` の即時の SIGKILL、`KeyboardInterrupt` の SIGTERM は外す。
  殺された scratch driver の tmp は残る (PR-a と同じ。`TMPDIR` を test の directory の下に向けた scene では test と一緒に消える)。
  **限界**: pin の loader が `_launch` の例外の経路に届く前に SIGKILL されると、scratch run (自分の session) は member が終わるまで残る
  (scratch の member は cap の 2 倍で自分から終わる)。G9 の accounting は変えない。
- **scratch の loader の後始末 (pin 自身が子を残さないため。保つ)**: scratch run を起動する sched・interrupt の pin は、scratch の member が
  書く pid の file (`os.getpid()` と `os.getpgrp()` の組) を記録し、scene の run ごとに (`finally` で) 記録した各 group に
  `os.killpg(pgid, SIGKILL)` を送る (`ProcessLookupError` と `PermissionError` は無視。`RecordedGroups`)。draft 6.0 では記録される group は
  scratch run の group の 1 つになる (loader がそこに居る) — helper の形は変えない。止める対象は pin が記録した ID だけで、名前の pattern で
  探さない。各 `_launch` が返った直後に `os.killpg(pgid, 0)` で居ない group を記録から外す。
- **来ない印の待ちの上限**: 「来ない印」を待つ scratch の member は、その scene の cap の 2 倍を自分の上限にする (正しい driver では
  相手の event か signal で終わるので尽きない。後始末が走らなかった時の backstop を兼ねる)。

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

基準は実装の head `51d20a48` (draft 4.12 までの実装)。draft 6.0 の差分は §15 の spec が file と symbol の単位で決める。tier (1) の側
(header の step 4、pins の段落、`sched` の pin、G15・G16、guard の file の header、`held_proxy_socket` の docstring、ci.yml の `tools` comment、
mise.toml) は `51d20a48` のまま (ci.yml の timeout の行は R4 を測り直した値で書く、§8.3)。A-iii memo の step 4 の改訂注記は draft 6.0 の形
(loader は driver の group、止める経路は header の INTERRUPTION) に合わせた (この commit)。

---

## §5 Behaviour deltas

基準は PR-a の後の状態。

| # | Input | PR-a の後 | After |
|---|---|---|---|
| 1 | local の単独の wall (M1 (a) と同じ条件) | member の時間の合計 (M1 (a) で 787 s、PR-a の local run で 781 s) | 約 351 s の見込み (§8.1、J = 5) |
| 2 | 正常な run の出力の出方 | member の出力が live で流れる | member が終わり、前の member が全部報告されてから block で出る。jobs 行が増える |
| 3 | loader の stderr | driver の stderr に直接 | member の block の中 (stdout と同じ descriptor) |
| 4 | `PYSUITES_JOBS=0` / `-1` / `x` / 空 / 前後に空白 | 無視 (変数が無い) | **red**、member を走らせる前に名指し |
| 5 | Ctrl-C・TaskStop (group への SIGINT / SIGTERM) | 走っている loader が止まり、残りは無報告。bash への SIGTERM は tmp を loader の足元から消す ([C1]) | driver と全 loader が直接受ける。loader は member の後始末を走らせ、driver は残りを止めて reap し、tmp を消し、`FAIL run: stopped by a signal …` の 1 行と **exit 1**。止める前に解放された member の報告は出ている。走っていた member の途中の出力は出ない (tier (3)、§4.3) |
| 6 | caller が起動した PID だけへの SIGTERM / SIGHUP | bash が EXIT trap で tmp を消して終わり、driver と loader は走り続ける ([C1]) | driver が受け、loader の PID に SIGTERM を渡して行 5 と同じ終わり方 |
| 7 | process の木 | bash → driver → loader (同じ group) | driver (caller が起動した PID、`exec`) → loader (同じ group) |
| 8 | pin の `_launch` の終わり方 | 例外で scratch driver の group に SIGKILL | 同じ (draft 6.0 で PR-a の形に戻した。`during` の callback が加わるだけ、§4.4) |
| 6a | Ctrl-\ (SIGQUIT)、Ctrl-Z | group が既定の動作で終わる / 一緒に止まる | 同じ (扱わない。SIGQUIT では tmp が残る — §4.3 の限界) |
| 6b | guard の file か driver の file が無い | bash が `FAIL guard` / `FAIL driver` を stderr に出して exit 1 | 同じ文言と exit 1。driver の file は bash が `exec` の前に確かめ (G16)、guard は driver が `mkdtemp` の後に copy して、失敗では作った tmp を消す (G15、§6.1) |
| 9 | 同じ時刻に走ることで壊れる member (共有の path、待ちの上限) | 緑 (直列) | **red か揺れる** (§4.5 の census と §8.2 の測定で live tree に 0 件を示す) |

**Newly-red**: 4 と 9。9 は live tree で 0 件が landing の条件 (§12)。それ以外の gate の意味 (set・complement・skip-is-red・
offline) は変えない。

---

## §6 Pins

新しい pin は cohesion の seam で 2 つの member に置く (draft 4.2 の決定。PR-a plan §6 と同じ理由で既存の file に足さない):

- **`scripts/test_python_suites_sched.py` (NEW、scheduling。tier (1))**: 上限 J、開始と終了の重なり、捕獲と順の解放、jobs 行、`PYSUITES_JOBS`
  の検査と非継承 — Q15・Q16・Q20 と、それを殺す変異 SM2・SM3・SM4・SM5・SM10・SM11。正しい driver の run は signal を受けずに終わる。
- **`scripts/test_python_suites_interrupt.py` (NEW、止める経路。tier (3))**: Q19 の 2 本 (group への SIGTERM、driver の PID だけへの SIGTERM)。
  変異は無い。
- **`scripts/test_python_suites_driver.py` (既存、tier (1))**: G15・G16 の置き場の移動 (§6.1) と、それを殺す変異 SM35・SM36。

PR-b の 8 個の変異は、それぞれ pin file のちょうど 1 つに載る (§6.3)。2 つの新しい file は共に pin file で (P6 の `PIN_FILES`、
header の pins の段落)、共に使う helper は fixtures に 1 つ置く。A-iii memo §6 の規則 (live tree で driver を走らせない、scratch
repository、全 `GIT_*` を落とす、launch は `_launch` を通る (G9)) はそのまま。

**数 (draft 6.0)**: pin は draft 5.0 の 10 個 (Q15・Q16・Q19・Q20・Q22・Q25・Q26・Q29・Q34・Q35) から **4 個** (Q15・Q16・Q19・Q20)。`51d20a48` の
code にある Q22・Q25・Q26・Q27・Q29・Q30・Q33 と (r1) は外す (番号は退役で再利用しない。Q34・Q35 は実装されないまま取り下げ)。変異は draft 5.0 の
18 個 (code では 28 個) から **8 個**。interrupt の pin file の `TestInterruptionPins` の test は 15 個 → **2 個**。

**時間の規則 (draft 4 から変えない)**: 正しい driver の経路で assert するのは event と順だけで、経過時間は assert しない。先例:
`#11-sw-respond-with-gc-test-wallclock-timeout` は待ちの wall-clock を verdict に入れ、負荷で 3 回以上再発した (#606 で閉じた)。正しい
driver の経路に残す時間の上限は hang cap の **H = 120 s** の 1 つだけで、pin の側と scratch の member の側のすべての「印を待つ」と、
scratch run の `_launch(timeout=)` に使う。正しい driver ではどの待ちも driver が起こす event (相手の member の起動、pin が送る signal、
driver の終了) で終わり、H より 1 桁以上短い。観測の窓 (尽きても緑で、尽きると変異の検出だけが弱まるもの) は hang cap ではなく、
§6.2 の行に「窓」と書く。

**cap は scene の引数**: hang で落ちる変異 (SM2、§6.3) を H で殺すと 120 s 以上かかるので、scene は cap を
引数に取り、**正しい driver の run (pin 本体) は H = 120 s、期待する失敗が hang である変異の run は H_m = 20 s** で呼ぶ。ほかの変異の
run は H のまま。cap の置き場は 1 つの scene の引数で、待ちの種類ごとに値を足さない (来ない印の上限は cap の 2 倍、§4.4)。

- **hang と他の失敗の区別**: cap が尽きた待ちは、どの待ちかを名指す `AssertionError` (`hung: <待ちの名前> after <cap> s`) にする。
  `_launch` の timeout (`subprocess.TimeoutExpired`) は scene が変換する。hang で殺す変異は、kill の判定で message にその待ちの
  名前があることも見る。その判定は `assertMutantKilled` の **理由の引数** 1 つ (`AssertionError` の message に含まれるべき文字列。
  省けば「任意の `AssertionError`」)。`assertMutantKilled` は msg に `scene.__name__` を使うので、cap を束ねた scene は名前を持つ形
  (内側の `def` など) で渡す。
- **pid と印の file の書き方**: scratch の member が書く pid の file と印の file は、同じ directory の一時名に書いてから `os.replace` で
  置く (読む側は現れた時点で中身が揃っている)。
- **core を書く signal を送らない**: pin は SIGQUIT を含む core を書く signal をどの process にも送らない (macOS は core を書く signal で
  死んだ process ごとに `~/Library/Logs/DiagnosticReports/` に report を書く。pin は sandbox の外の user の state に書かない)。Q19 が送るのは
  SIGTERM だけ。

### §6.1 既存の pin で変わるもの

| Row | 今の性質 (PR-a の後) | 変更 |
|---|---|---|
| **G7** | 入れ子の run の verdict 行が直接の run と一致 | 性質は変更なし (同じ machine の 2 run なので J は同じ。捕獲の後も verdict 行の列は決定的)。jobs 行は prefix の外 |
| **Q14** (PR-a) | 1 member 1 interpreter (`Q14_A` が印と pid の file を書き、`Q14_B` がそれを読んで別の process であることを見る。leak の対照は 1 member に同じ 2 つ) | どの形も `PYSUITES_JOBS` を明示する: landed の `q14_scene` は `PYSUITES_JOBS` を渡さないので、この PR の後は 4 CPU 以上の machine で既定の J = 2 になり、`Q14_CHECK` が `a` の pid の file を待たずに開く形は `b` が先に読むと偽の red になる。よって (1) 今の形 (上書きなし) を `PYSUITES_JOBS=1` の形に置き換え、(2) `PYSUITES_JOBS=2` の形を足し、そこでは `b` が `a` の pid の file ができるのを H まで待つ (`a` と `b` は同時に起動されるので、正しい driver では `a` の書き込みで待ちが終わる)、(3) leak の対照 (1 member) も `PYSUITES_JOBS=1` を明示する。`Q14_A` の印と pid の file は §6 の書き方 (一時名に書いて `os.replace`) にする — 開いてから書く今の形では、(2) で `b` が現れた直後の空の file を読み、`assertNotEqual` が空振りし得る (MIN-4)。SM1 を殺すことは変えない |
| **Q21** (PR-a) | 報告の行の順 (`ORDERED`: root の見出し → test 行 → verdict 行 → time 行、最後に GREEN と wall。set 行と `python3 -VV` の行は比べる前に落とす) | jobs 行の位置 (set 行の後) を足す。そのために set 行を落とさずに `ORDERED` に入れ、その次に jobs 行を置く。残りは同じ |
| **P6** | pin file の集合が閉じている | `PIN_FILES` に `scripts/test_python_suites_sched.py`・`scripts/test_python_suites_interrupt.py` を足す (draft 4.2)。helper module は足さない。P6 の「helper として見つかる」の対照の集合 (fixtures と readers) は変えない |
| **G9** | 全 launch が `_launch` を通る | 変更なし。Q19 の launch も `_launch` を通す (signal を送る間の callback を `_launch` が受ける形などは実装が選ぶ) |
| **G15** (#916) | guard の file が無い run は、member を 1 つも load せずに拒否される。今: bash が `cp` の前に検査し、`FAIL guard: cannot install the offline guard from <path> -- refusing to run unguarded` を stderr に出して exit 1。pin (`test_G15_guard_file_missing_refuses_to_run`) が見るのは `_launch` の出力 (stderr を stdout に合わせたもの) で、exit が 0 でないこと、`FAIL` 行に `guard: cannot install the offline guard` があること、`member(s) in` の行が無いこと | **置き場が driver に移る** (§4.3): driver が `mkdtemp` の後に copy し、失敗では同じ文言を stderr に出し、作った tmp を消して exit 1。pin の変更: (1) exit が **1 ちょうど** (signal による死でも `128 + N` でもない。bash の時と同じ値)、(2) 文言は今のまま (`FAIL` 行の `guard: cannot install the offline guard`)、(3) `member(s) in` の行が無い、(4) scene の `TMPDIR` (scene の directory の下、§4.4 と同じ置き場) が空 (driver が作った tmp を消し、bash の `pin_err` も無い)。stream は今の pin と同じく分けない (`_launch` は stderr を stdout に合わせる。stderr に出すことは driver の code と header の規則)。殺す変異: SM35 (copy の失敗で止まらずに走る、fail open) を (1)・(3) で、SM36 (copy の失敗で tmp を消さずに exit) を (4) で。copy の失敗の run は loader を 1 つも起動しない |
| **G16** (#917) | driver の file が無い run は拒否される。今: bash が `[ -f ]` と `cp` で検査し、`FAIL driver: cannot install the driver from <path> -- refusing to run` を stderr に出して exit 1。pin (`test_G16_driver_file_missing_refuses_to_run`) が見るものは G15 と同じ形で、文言は `driver: cannot install the driver` | **検査は bash に残り、copy は driver に移る** (§4.3): bash は driver の file が在ることだけを確かめ (無ければ同じ文言・stderr・exit 1)、`exec` する。driver の自分の copy (先頭で読んだ byte を tmp に書く) の失敗は guard の copy と同じ 1 つの関数を通り、`FAIL driver` の同じ文言・exit 1・tmp の削除になる。pin の変更: (1) exit が 1 ちょうど、(2) 文言は今のまま、(3) `member(s) in` の行が無い、(4) scene の `TMPDIR` が空 (bash は tmp を作らず、`pin_err` は trap が消した)。(4) は bash が `exec` の前に tmp を作る形も red にする。driver の自分の copy の失敗は tree からは起こせない (作ったばかりの tmp への書き込みの失敗) ので pin しない — guard の copy と同じ関数なので、SM35・SM36 の kill がその関数の fail closed と削除を覆う。bash の file に find を持つ変異は無い (draft 6.0 で SM13 を外した) |
| G11・G14・P10・Q18 | (PR-a plan §6) | 変更なし |
| **Q17** (PR-a) | (i) member ごとの空の `XDG_CACHE_HOME` と run で 1 つの port、(ii) 保持中の port への既定の bind は `EADDRINUSE`、(iii) [C4] の行列で connect が成功しない、(c2): run の後に、run が使った port を再 bind できる (`test_Q17_iii_…` の後半。code の comment がこの行を受け側に名指している) | **PR-a からの受け取り** (PR-a の `/code-review` と `/elidex-review` Axis 3、2026-12-07): run が閉じた port を他の process が再 bind の前に取ると `EADDRINUSE` で red になる (driver と無関係)。J 並列では他の member の `bind(0)` が空いた port を取り得るので、起きやすくなる。**決定 (draft 4、形は draft 6.0)**: (c2) を、後で誰がその port を bind するかに依らない event の確かめに置き換える — scratch の driver が返った後 (`_launch` が reap 済み)、member が out の file に書いた loader の `os.getpid()` に `os.kill(pid, 0)` を送って `ProcessLookupError` を見る (正しい driver は終わる前に loader を全部 reap する。生きている loader には `os.kill(pid, 0)` が成功するので空振りの緑にならない)。**draft 6.0 で変わる点 (tier (3) の側の確かめ — 正常な終わりの reap で、member の accounting ではない)**: draft 4.1 の「pgid = PID を assert してから `killpg(pid, 0)`」は loader が自分の session の leader である形に依っていたので、PID への確かめに置き換える (loader は driver の group に居る、§4.3)。**主張の範囲**: 保持中の socket (`held_proxy_socket`) を持つのは driver だけで、loader には継承されない。この scene の member は子を起動しない。「run の process が全部居ない」とは主張しない (§4.3 の限界)。後の再 bind は確かめに使わない (外す)。(i)〜(iii) は変更なし |

### §6.2 新しい pin (Q15・Q16・Q20 は `scripts/test_python_suites_sched.py`、Q19 は `scripts/test_python_suites_interrupt.py`)

| Pin | 性質 (§2) | 形 (control 付き) |
|---|---|---|
| **Q15** (sched) | J3: 並列が起き、上限を守る | (i) 重なり: `a` は開始の印を書き、`b` の印を cap (§6: pin 本体は H、SM2 の run は H_m。scene が scratch の member に env で渡す) まで待ち、終了の印を書く。`b` は `a` の開始の印ができるのを cap まで待ち、`a` の終了の印がまだ無いことを assert して自分の印を書く。`PYSUITES_JOBS=2` で緑 (2 つは同時に起動されるので、どちらの待ちも相手の書き込みで終わる)。対照は `PYSUITES_JOBS=1` に `a` の待ちを省く env を付けた run で、`a` が終わってから `b` が始まるので `b` が `a` の終了の印を見て red (`b` の test を名指し) — 時間に依らない。(ii) 上限: 3 member、`PYSUITES_JOBS=2`。各 member は pin が渡した directory に在席の file を作り、5 s の窓のあいだ在席の数を見て、3 を見たら fail、そうでなければ自分の file を消して緑。窓は hang cap ではない: 正しい driver では 3 が同時に在席しないので窓が尽きても緑で、窓の長さは SM3 の検出の強さだけに効く |
| **Q16** (sched) | J4: 報告が J と終わった順に依らない | member は `a`・`b`・`c` (draft 4.5、IMP-2)。`a` は開始時と終了時に 1 行ずつ (1 行は stderr に) 出し、間で `c` の**開始**の印を H まで待つ (窓: 来なくても緑。尽きると SM4・SM5 の検出だけが弱まる)。`b` は 1 行出して終わる。`c` は最初に開始の印を書き (§6 の書き方)、1 行出して終わる。`PYSUITES_JOBS=2` では `a` と `b` が先に起動され、`c` は driver が `b` の終わりを見て枠を空けた後にしか始まらないので、「driver が `b` の終わりを見る → `c` が始まる → `a` が終わる」が event だけで順に並ぶ (poll の間隔や `b` の interpreter の後始末の長さに依らない)。この stdout と、`PYSUITES_JOBS=1` で `a` の待ちを省く env を付けた同じ 3 member の stdout を、time 行・wall 行の値と jobs 行の値を伏せて比べ、byte で一致。加えて `a` の 2 行が連続し、その間に `b`・`c` の行が無いこと (block の連続性)、`a` の stderr の行が stdout の block の中にあること。SM4 (`b` の block が毎回 `a` より前) と SM5 (`b` の行は毎回 `a` の終了の行より前に出るが、J=1 の対照では後に出るので、byte の比較が毎回合わない) は毎回の run で殺される |
| **Q19** (interrupt、tier (3)。draft 6.0 で 2 本に) | J5: 止められた run は緑にならず、各 loader が後始末を走らせ、driver が loader を reap してから tmp を消す | tree: member 2 つ (`a`・`b`、同じ text)。各 member は test の最初に `addCleanup` で「後始末の印を書く」関数を登録し (印には自分の regime の directory = run の tmp が在るかも書く)、pid・pgid を書いて、来ない印を cap の 2 倍まで待つ。自分の signal の handler は入れない (印は loader の `_stop` → `KeyboardInterrupt` → `doCleanups()` を通った時だけできる)。`PYSUITES_JOBS=2`、scene の `TMPDIR` は test の directory の下。pin は `_launch` の callback の中で 2 つの pid の file ができるのを H まで待って記録し、**(g1)** 記録した pgid が 2 つとも scratch run の group (`proc.pid`) に等しいことを assert してから signal を 1 つ送る: **(a)** scratch run の process group に SIGTERM (`os.killpg`。TaskStop と同じ形)、**(b)** 起動した PID だけに SIGTERM (`exec` の後は driver。driver が loader の PID に渡す)。各々で、run が返った後に (どれも event): **(1)** status が 1 で、出力に `FAIL run: stopped by a signal` の行があり、`GREEN` の行が無い。**(2)** `a` と `b` の後始末の印があり、どちらも「tmp が在った」と書いている。**(3)** 記録した 2 つの loader の PID が居ない (`os.kill(pid, 0)` が `ProcessLookupError`。driver が reap 済みなので待たない)。**(4)** scene の `TMPDIR` が空 (driver が tmp を消した)。(b) は bash が `exec` しない形と、driver が loader に渡さない形で red になる (印が無い / cap で `hung`)。変異は持たない (tier (3))。経過時間に依る所: (2) は supervisor の居ない pin の中では driver の猶予 5 s の中で印が書かれることに依る (後始末は file を 1 つ書くだけ) |
| **Q20** (sched) | J3: 上書きの検査と非継承 | `PYSUITES_JOBS` = `0` / `-1` / `x` / 空 / ` 2` / `1000000` (7 桁、draft 4.12 の桁数の上限、§4.1) のそれぞれで red、受理する対照 `PYSUITES_JOBS=999999` (6 桁) の run の jobs 行 (J は member の数で頭打ち、`jobs 2 (PYSUITES_JOBS)`。`JOBS_RE` が狭まれば落ちる)、`jobs` の FAIL 行で名指し、`test` 行は 0。`PYSUITES_JOBS=2` の run で member が `PYSUITES_JOBS` を環境に持たないこと、jobs 行が `jobs 2 (PYSUITES_JOBS)` であること。上書きなしの run で jobs 行の source が `process_cpu_count()=` で始まること |

### §6.3 変異 (SM、DM と同じ形)

規則は PR-a plan §6.3 と同じ。id は draft 1 の番号を保つ。置き場は PR-a と同じ 1 つの表
`python_suites_fixtures.SM_MUTANTS` (id → (find, replace) の組)、適用は `mutated_driver`、判定は `DriverCase.assertMutantKilled`。
`278a6d62` の表の id (#916 は表を変えていない) は SM1・SM6・SM7・SM8・SM12・SM14・SM15・SM19・SM20・SM21・SM22 で、下の 8 個と重ならない (#917 の SM26 も重ならない。SM27 は退役、下)。
*(rebase onto `003aaef3`, #917)*: driver は `scripts/python_suites_driver.py` に移ったので、適用は `mutated_texts` に
なった — 各 find を `scripts/python_suites_driver.py` と `scripts/python-suites.sh` のうちそれを含むちょうど 1 つに当てる
(2 つを合わせて 1 回だけ現れることを assert)。draft 6.0 の後は、どの行も driver の file に当たる。表は 1 つのまま。

この PR で要ること (`278a6d62` の tree から):

- `test_python_suites_member.py` の `test_SM_mutants_are_killed` は `list(SM_MUTANTS)` を PR-a の 11 個の列と比べている (閉じた
  列)。この PR はその列を広げるか、閉じた列の確かめを別の 1 か所に移す (どちらかは実装が選ぶ。表は 1 つのまま)。
  性質は 2 つで、別々に確かめる (draft 4.3、IMP-2):
  - **PR-b の 8 個の変異** (draft 6.0。`51d20a48` の 28 個から 20 個を外す、下) は、それぞれ kill の test を pin file のちょうど 1 つに持つ (下の表の File 列。SM35・SM36 は driver、ほかは sched)。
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

hang で殺す変異は SM2 の 1 つで、その run だけ cap = H_m (§6)。SM35・SM36 は G15 の run (driver の pin file)。どの変異の
run も scratch の loader を残し得るので、§4.4 の後始末が scene の run ごとに止める。

**draft 6.0 で外す変異 (20 個。止める経路 = tier (3) は変異を持たない、PM 1662。番号は退役で、再利用しない)**: SM9・SM13・SM16・SM17・SM18・
SM23・SM24・SM25・SM28・SM32・SM37・SM38・SM39・SM42・SM47・SM48・SM49・SM50・SM51・SM52 (うち SM18・SM23・SM25・SM28・SM32・SM37・SM39・SM42・
SM47・SM48 の 10 個は draft 5.0 が既に外していた)。SM27 と job control の 11 個 (SM29・SM30・SM31・SM33・SM34・SM40・SM41・SM43・SM44・SM45・
SM46) は以前から退役。退役の番号は `SM_MUTANTS` に無く、後の変異も使わない (閉じた列の test が見る、§15)。

| Id | 変異 (振る舞い) | 殺す pin | File |
|---|---|---|---|
| SM2 | J を無視して直列に走らせる | Q15 (i)、cap = H_m (`a` の `b` の印の待ちが H_m で尽きて red、`hung:` の名指しを見る。変異の側でだけ尽きる) | sched |
| SM3 | 上限を守らない (全部を一度に起動) | Q15 (ii)。極端な負荷で 3 番目の起動が 5 s を越えると生き残り得る (偽の緑の向きだけ) | sched |
| SM4 | 終わった順に block を出す | Q16 | sched |
| SM5 | 出力を捕まえずに流す (block にしない) | Q16 (連続性と stderr の位置) | sched |
| SM10 | `PYSUITES_JOBS` を loader に渡す | Q20 | sched |
| SM11 | 不正な `PYSUITES_JOBS` を黙って既定にする | Q20 | sched |
| SM35 | guard の copy の失敗で止まらずに走る (fail open、PM の条件 (a)) | G15 (3) (`member(s) in` の行が出る。event。guard の無い loader は exit 98 で拒否し run は exit 1 で終わるので (1) では殺せない — 実装 d1c1e7be で判明、G15 の assert は (3) を (2) より先に置く) | driver |
| SM36 | guard の copy の失敗で、作った tmp を消さずに exit 1 (PM の条件 (a)) | G15 (4) (scene の `TMPDIR` に directory が残る。event) | driver |

**SM にしないもの**: 止める経路 (handler、`stop_loaders`、loader の `catch_stops`、`_launch`) を壊す変異は置かない (tier (3))。Q19 の 2 本が
壊れ方の大きいもの (loader に渡さない、後始末が走らない、tmp を消さない、止められた run が緑) を red にする。

---

## §7 Layering check / scope

**VM host/ / ECS-native**: 対象外 (`crates/` に触れない)。

**変更する file** (実装 PR の `git diff --name-only origin/main...HEAD` の見込み): `scripts/python-suites.sh`、`scripts/python_suites_driver.py`、
`scripts/test_python_suites_sched.py` (NEW)、`scripts/test_python_suites_interrupt.py` (NEW)、`scripts/test_python_suites_member.py` (Q14 の `PYSUITES_JOBS` の明示と `=2` の形、
Q17 (c2) の確かめ方の置き換え、Q21 の jobs 行、SM の閉じた列、§6.3)、
`scripts/python_suites_fixtures.py`、`scripts/test_python_suites_driver.py` (G15・G16)、`.github/workflows/ci.yml` (comment だけ)、
`docs/plans/2026-07-citation-hygiene-Aiii-suite-scheduler.md` (改訂注記)、この memo と umbrella (landing の記録)。
`scripts/python_suites_guard.py` は header の comment だけ (draft 4.12 で入っている)。

**行数 (draft 6.0。基準は `51d20a48` の `wc -l`、見込み)**: どの file も 1000 行から遠く、draft 6.0 はどれも減らす (touch-time split の対象は無い)。

| File | `51d20a48` | draft 6.0 の差分 (§15) | 見込み |
|---|---:|---|---:|
| `scripts/python_suites_driver.py` | 852 | 消す約 −140 (prelude の block、`_exit_status`・`_signal_group`・`kill_loaders`・`Stops`・`attend`・`_restore_mask`・`finish`、中断の報告)、足す約 +30 (`_stop`・`catch_stops`・`stop_loaders`、`run` の `except KeyboardInterrupt`) | **約 740** |
| `scripts/python-suites.sh` | 289 | header の INTERRUPTION 51 行 → 46 行、冒頭の段落の 1 句。bash 部は変わらない | **約 284** |
| `scripts/python_suites_fixtures.py` | 761 | `_launch` を PR-a の形 + `during` に (約 −22)、`before_signals` (−14)、`Scratch.run` の `ignore`・`mask`・`core_soft` と launcher `NO_CORE_IGNORING` (約 −30)、`SM_MUTANTS` の 20 個 (約 −76) | **約 620** |
| `scripts/test_python_suites_interrupt.py` | 741 | Q19 の 2 本だけに書き直す | **約 110〜130** |
| `scripts/test_python_suites_member.py` | 414 | Q17 (c2) の確かめ (±0〜−3)、閉じた列の 2 つの list | ほぼ変わらず |
| `scripts/test_python_suites_sched.py`・`scripts/test_python_suites_driver.py` | 242・884 | 変更なし | 変わらず |

**One issue, one way**: 並列の機構は driver の scheduler 1 つ、J の規則は 1 つ、tmp を作る所と消す所は 1 つ (`run`)。直列の経路は別に
残さない (`PYSUITES_JOBS=1` は同じ scheduler の J = 1)。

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

上の表は今の 21 本だけで、この PR が足す 2 本の pin の member を含まない。**新しい member の見積り (Linux、すべて推定。測定は上の 21 本の
time 行だけ)**:

| 部分 | sched (秒) | interrupt (秒) |
|---|---:|---:|
| 固定の待ち: sched = Q15 (ii) の窓 2 回 (10) と SM3 の窓 (5) | 約 15 | 0 |
| hang で殺す変異 × H_m (20 s): sched = SM2 | 約 20 | 0 |
| scratch run の数 × 1 回 0.3〜0.5 s (PR-a の run の `test_python_suites_driver.py` 8.6 s と `test_python_suites_member.py` 13.8 s から): sched = pin 本体 12 (Q15 (i) 2・(ii) 1・Q16 2・Q20 7) と変異 約 21。interrupt = Q19 の 2 run (各 run は loader の起動 + signal + 後始末で約 1〜2 s) | 33 回、約 10〜17 | 2 回、約 2〜4 |
| 計 | **約 50 (45〜60)** | **約 3 (2〜5)** |

draft 4.12 の interrupt の実測は macOS の J = 1 で約 135 s、draft 5.0 の見込みは約 98 s だった (hang で殺す変異 3 つの H_m が約 7 割)。
draft 6.0 は止める経路の変異と猶予を払う run を全部外したので、interrupt は数秒になる。2 本の和は約 53 s (draft 5.0 は約 150 s)。

2 本は scripts の root で `(root, member)` 順に並ぶ: `test_python_suites_driver.py` → **interrupt** → `test_python_suites_member.py`
→ `test_python_suites_regime.py` → **sched** → `test_tracked_tool_config.py`。

**23 本の wall の見込み (推定。member ごとの time 行での詰め直しはしていない — R1・R4 の実測で置き直す)**: 21 本の表 (上) に 2 本の和
約 53 s を足す。Linux の J = 2 は、21 本の約 169 s と、2 本の和が約 102 s だった draft 4.2 の詰め直しの約 233 s の間で、**約 195〜215 s**
の見込み。job の end-to-end (R4) は wall + 約 9 s で約 205〜225 s、§8.3 の k = `ceil(4 × t / 60)` は **14〜15** (24 を越えない。25 になるのは
t が 360 s を越えた時)。Linux の J = 1 は約 337 + 53 ≈ 390 s。macOS の J = 5 (local の既定) は admission で決まり約 351 s のまま
(§5 の 1)。Linux の set の最長は umbrella-check (111.6 s)・admission (108.2 s) で、新しい 2 本は最長にならない。

下限は最長の member: Linux は umbrella-check の 111.6 s、macOS は admission の 350 s。macOS で nextest と同時の場合、
admission は M1 (b) で 1.11 倍だったので、J = 5 の wall は約 390 s の見込み。PR-a の local の `mise run ci` の中の tools-test は
約 920〜1015 s: 出典は PR-a の branch での local の `mise run ci` 3 回 (macOS、CI の全 task と同時) の tools-test の wall
920.2 / 975.3 / 1014.7 s (同じ branch の `23d7d824` の tools-test 単独は 781.4 s)。#916 の local の `mise run ci` (`278a6d62` の
親で、CI の全 task と同時) では 975.0 s。どれも cargo と重なった値で、§8.2 の critical path と並べる。

draft 4.x・5.0 の見積りの経緯 (interrupt の部分ごとの表、23 本の詰め直しの表) は `1dfb2a75` のこの節にある。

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
| **R5** (観測だけ。landing の条件ではない、PM 1661) | 実装 PR の GitHub run を、`Python suites` の step が member を走らせている間に 1 回 cancel する (R4 とは別の run、push の後)。TaskStop の側は測定済み (`taskstop-observation-2026-12-08.md`) | **1 回だけ** | 合否ではなく記録: log に `stopped by a signal` の行が出るか |

**R3 の条件 (PM 1640)**: R3 は driver の中の並列が CPU 数になり、nextest (`test-threads = "num-cpus"`) と重なるので、machine
全体を占める。許されるのは **1 回だけ**。review の agent・他の測定・他の session の local の検証が 1 つも走っていない時に
走らせ、その確認 (`pgrep -fl` の記録) を run の前後に残す。red でも同じ head でやり直さない — 結果を添えて driver に返す
(下の「不合格の時」)。R1・R2 と同時に走らせない。

**R1〜R4 は draft 6.0 の実装の head で測り直す** (`51d20a48` までの R1〜R3 の値は、head が変わり interrupt の member が縮むので使わない)。

**測定の記録 (head `2bdc3c48`、2026-12-09、macOS 10 CPU、python 3.15.2、rustc 1.99.1、cargo-nextest 0.9.130)**。各 run の前後で
cargo / rustc / nextest / mise run は自分の測定以外 0 本、新しい crash report は 0 件 (95 → 95)。
- **R1** (既定の J = 5、3 回直列): 3 回とも GREEN (23 member / 473 test)。wall 401.2 / 370.2 / 382.9 s、最長の time 行は 3 回とも
  `githooks/test_githooks_admission.py` で 399.5 / 368.6 / 381.2 s (比 1.00)。合格。
- **R2** (nextest と同時、3 回直列): driver は 3 回とも GREEN、wall 500.0 / 477.8 / 477.3 s (最長は同じ member、494.6 / 475.6 / 475.3 s)。
  nextest は 3 回とも 13855 passed (Summary 331 / 326 / 316 s)。合格。R2 / R1 の比 (中央値): census の member は admission 1.25・install 1.54
  (census 外)・ratchet_rev 1.32・python_pin 1.67・regime 1.45・member 1.15。CPU を取り合う member が伸びる (plan_memo_umbrella_check 3.99、
  ecs_mission_ratchet 2.62)。待ちの上限で落ちたものは無い。
- **R3** (`PYSUITES_JOBS=10`、nextest と同時、1 回): GREEN、wall 499.0 s (最長は同じ member で 498.3 s)。nextest 13855 passed
  (Summary 339 s)。合格。
- **R4** (run 48129172001、`tools` job 147700352484): GREEN、jobs 2 (process_cpu_count()=4)、wall 185.9 s、end-to-end 206 s。最長の
  time 行は `githooks/test_githooks_admission.py` 98.7 s (critical path)、次が `test_plan_memo_umbrella_check.py` 89.8 s。§8.3 の式で
  `ceil(4 x 3.43 min) = 14`、24 を越えないので値は 24 のまま (ci.yml の comment に 1 行)。
- **critical path**: local・CI とも githooks admission。§8.1 の見込み (Linux J = 2 で約 195〜215 s) に対し R4 は 185.9 s。

**R5 の読み方**: `stopped by a signal` の行が log にあれば、cancel は止める signal を driver (か group) に送り、driver が runner の kill より先に
報告まで進んだ。無ければ kill が先に届いたか、signal が届いていない (§4.3 の限界)。どちらでも設計はその場で変えず、記録して PM に返す。

記録するもの: 各 run の wall、member ごとの time 行、census の file に属する member の R2 / R1 の比。

**不合格の時**: J の式や待ちの上限をその場で調整しない。失敗した test・run・比を添えて driver に返し、plan を改訂する
(designer)。理由: 既定の J と開始順はこの memo の決定で、測定がそれを崩したら立て直しは設計の作業 (global CLAUDE.md の
tiering 規則の「計測が前提を崩した後の立て直し」)。

**local の critical path**: 実装 PR の pre-push の `mise run ci` の log から `tools-test` の task の時間を記録する (追加の測定は
しない)。M1 (a) の 787 s、PR-a の `23d7d824` の 781.4 s (単独) と 920.2〜1014.7 s (PR-a の branch の `mise run ci` の中、3 回)、
#916 の 975.0 s (`278a6d62` の親の `mise run ci` の中)、ci-speed の design §3.5 の
1131〜1313 s (cargo と重なった値) と並べる。

### §8.3 `tools` の timeout の再導出

ci.yml の規則 (「a PR that adds suite cost re-derives `timeout-minutes` in the same PR from its own run of this job」) に従う。
この PR は Q15・Q16・Q19・Q20 と変異を足し (cost を足す)、実行を並列にする (cost を減らす)。R4 の run の end-to-end の時間 t 分から
`ceil(4 × t)` を計算し、今の値 24 (PR #915 の run 47841918875、346 s、`ceil(4 x 5.77 min) = 24` で 22 から上げた) を越えなければ
24 のまま、越えた時だけ上げる (raise-only、comment の PR #586 の行の先例。PR #915 の行の次に足す)。comment に 1 行足す: PR 番号、
run id、end-to-end の秒、jobs 行の J、`ceil(4 x t min) = k, not above 24, so the value stays 24` (§8.1 の見込みは k ≈ 14〜15、draft 6.0。
R4 の t が 6 分を越えれば (k ≥ 25) raise-only の規則どおり上げる)。

---

## §9 Edge-dense assessment

program 全体は edge-dense (umbrella §2) で、PM 1639 が umbrella + per-PR plan に分けた。この memo はその per-PR slice。tier (1) の節
(§4.1・§4.2・§4.5、§6 の Q14〜Q21・G・P・SM の行、§8) は draft 4.x の `/elidex-plan-review` と再 review を通っていて、draft 6.0 は
変えていない。tier (3) の節 (止める経路) は plan-review を再走しない (user の決定、PM 1662・PM 1663: tier (3) の作業に必須の plan-review・
変異・深い review の繰り返しは無い)。実装の後は `/code-review` (通常の tier) を 1 回、local の CI、push、CI、Codex は多くて 1 回。

---

## §10 Open questions

**PM への問い**: 0 件。draft 5.0 の 5 件 (PM 1661 が受けた) は次のとおり閉じた:

1. driver への SIGKILL → 案 (ii) + 限界 (§4.3)。group への kill は loader にも届くので、残るのは driver だけが kill された時。
2. TaskStop と cancel が何を送るか → TaskStop は測った (`taskstop-observation-2026-12-08.md`: group に SIGTERM、約 1.5 s 後に group を kill)。
   GitHub Actions の cancel は push の後に観測だけ 1 回 (§8.2 の R5、PM 1661)。
3. githooks admission の 3 か所 → 直さない。限界に名指した (§4.3)。
4. caller が SIGINT を block して起動した run → 何もしない。限界の 1 行。
5. loader の置き場 → user が案 (ii) (全 loader を caller の group に) に決めた。draft 5.0 の (S) は置き換わった。

**閉じた問い (記録)**: draft 4.5 の分割 (PM 1646、#917)、draft 1 の R3 の幅 (PM 1640)、job control の置き場 (PM 1654 が follow-up に移し、
PM 1658 が follow-up ごと閉じた。draft 6.0 では group が一緒に止まるので差そのものが無い)、interrupt の member を割るか (数秒になった)。

**driver への問い**: 0 件。

**umbrella [C4] / [C5] への依り方 (draft 3 から変えない)**: [C4] に触れるのは §2 の J2 × J6 だけで、PR-a が成り立たせた性質 (J2) を
与件として引くだけ。[C5] に触れるのは §4.1 の既定の J だけで、値には依らない。

---

## §11 Defer slots + per-PR ≤3 audit

**1 件 (slot の草稿、PM が登録する。per-PR の上限 3 の内)**。draft 4.11 の 2 件目 (job control parity の slot) は PM 1658 が閉じた
(登録されないまま閉じたので台帳に移る状態は無い)。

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

**範囲の明示 (slot にしない)**: §4.3 の限界は header の THE STATED LIMITS に書く範囲の明示で、slot にしない (user の決定、PM 1662: tier (3) の
穴は 1 行の限界として書き、実際に困った時に直す — 受け側を先に置かない)。§4.4 の後始末の残る範囲 (記録した group の ID の再利用、
pin の loader が先に kill された時の scratch run) も範囲の明示。

**置き換わった決定 (draft 6.0。user の決定 PM 1662・PM 1663 による。短い記録 — draft 5.0 までの項ごとの表は `1dfb2a75` のこの節)**:

- PM 1660 (深さに依らず子孫を 1 つも残さない) → 要求から外れた。残り得るものは §4.3 の限界。
- PM 1645 (終わった loader の group も止める)、PM 1644 の SIGQUIT (4 つ目の止める signal) → 外れた (限界)。PM 1644 の「無視を継いだ
  signal では止まらない」は `catch_stops` の条件として残る (pin は無い)。
- PM 1650・PM 1651・PM 1656・PM 1657 のうち draft 5.0 に残っていた部分 (block して handler を入れない、保留を 1 か所で読む、
  `_restore_mask`、「止める手順は必ず走る」の構造) → handler + `except` の経路に置き換わった。tmp を driver が作って消す形と G15・G16・
  SM35・SM36 は残る。
- draft 5.0 の決定 (1)・(2)・(5)・(6)・(8) → 置き換わった。(3)・(4)・(7) は残る (§0)。
- PM 1661 の答え: 問い 1 は案 (ii) + 限界で閉じた。問い 2 の TaskStop は測定済み、cancel は観測だけ。問い 3・4 は限界 (§10)。
- PM 1656・PM 1657・PM 1660 の手順 (plan-review の Step 1 からの再走、止める経路の変異と深い review) → tier (3) には当てない。

---

## §12 Exit criterion

1. **Green**: `bash scripts/python-suites.sh` が pin の interpreter で緑 (§8.2 の R1〜R3)、`tools` job が緑 (R4)。どれも draft 6.0 の実装の
   head で測る (`51d20a48` までの R1〜R3 の値は使わない)。
2. **pin (tier (1))**: §6.1 の変更 (G15・G16 を含む) と §6.2 の Q15・Q16・Q20 が緑、§6.3 の 8 つの変異が全部殺される。
   `scripts/test_python_suites_sched.py` に Q15・Q16・Q20 と SM2・SM3・SM4・SM5・SM10・SM11、SM35・SM36 の kill は
   `scripts/test_python_suites_driver.py` (G15)。新しい 2 本とも `PIN_FILES` (P6) と header の pins の段落にある。PR-b の 8 個の変異は
   それぞれ kill の test を pin file のちょうど 1 つに持つ。それとは別に、閉じた列 `list(SM_MUTANTS)` (20 個 = landed の 12 個 + 8 個) が
   全 pin file の kill の test が名指す id の和に等しいことを 1 か所で確かめる (landed の置き場は変えない、§6.3)。`SM_MUTANTS` に §6.3 の
   退役の番号が無い。
3. **下限**: R1 の wall ≤ 1.2 × 同じ run の最長の time 行。
4. **§5 行 9 が live tree で 0 件**: R1〜R3 が緑 (umbrella §9 FQ1 は「書き込みなし」で閉じた)。
5. **header**: step 4 が §4.1 の案文どおり、INTERRUPTION が §4.3 の全文どおり。
6. **tree (tmp と `exec`)**: bash 部の最後の行が `exec python3 -I "$root/scripts/python_suites_driver.py" run "$root"` で、bash 部に
   `mktemp -d` も `cp` も無い。tmp を作るのは `run` の中の 1 か所、消すのも `run` の 1 か所で、消す path は `mkdtemp` が
   返したものだけ。guard と自分の copy は 1 つの関数。
7. **記録**: §8.2 の census と R1〜R4 の数字 (draft 6.0 の実装の head)、R3 の前後の `pgrep` の記録、§8.3 の timeout の行、`tools` comment の
   Timeout の規則の延長 (§4.5 の (b)) が PR に揃っている。A-iii memo の改訂注記が入っている。R5 (cancel の観測) は push の後に行ったなら
   その記録 (landing の条件ではない)。
8. **landing の報告 (architect r1 の注 (1))**: 残る下限とその member を書く。今の見込みは macOS で
   `.claude/tools/githooks/test_githooks_admission.py` の約 350 s (M1)、Linux で `.claude/tools/test_plan_memo_umbrella_check.py` の
   111.6 s (PR-a の run 47841918875)。R1 と R4 の最長の time 行で置き直す。下げる道は長い member を file で割ること (割る側の member の
   PR。受け側は §11 の slot の草稿 `#11-tools-test-admission-floor`)。
9. **Q17 (c2)**: §6.1 の Q17 の行の確かめ (scratch の driver が返った後、loader の PID に `os.kill(pid, 0)` が `ProcessLookupError`) が緑で、
   再 bind の確かめと pgid = PID の assert は tree に無い。
10. **時間の規則**: §6.2 と §6.1 の pin の正しい driver の経路に経過時間の assert が無く、正しい経路の時間の上限は H (120 s) だけ。hang で
    殺す変異 (SM2) の run だけ cap = H_m (20 s) で、その kill は `hung: <待ちの名前>` の message を見る。ほかの時間の
    上限は scratch の member の自分の上限 (cap の 2 倍、§4.4) だけで、backstop (verdict を緑にも red にもしない)。
11. **pin 自身の後始末**: scratch run を起動する sched・interrupt の pin は、scratch の member が書いた pid・pgid を記録し、
    scene の run ごとに (`finally` で) 記録した group に SIGKILL を送る (名前の pattern を使わない。helper は fixtures に 1 つ)。
12. **pid と印の file**: この PR の scene の pid と印の file が一時名 + `os.replace` で書かれている。
13. **止める経路 (tier (3))**: Q19 (a)・(b) が緑。§15 の「消すもの」が tree に無い — `git grep -n -E
    'HELD|INHERITED_MASK|_restore_mask|preexec_fn|start_new_session|_exit_status|WNOWAIT|_signal_group|kill_loaders|Stops|attend\(|def finish|RLIMIT_CORE|sigpending|sigwait|pthread_sigmask|killpg|interrupted \('
    -- scripts/python_suites_driver.py` が 0 件 (対照: 同じ式に `catch_stops` を足すと hit が出る)。pin と fixtures は SIGQUIT など core を
    書く signal を `os.kill` / `os.killpg` / `send_signal` に渡さない。
14. **draft 6.0 の記録**: この memo の §0・§11・§14 に user の決定 (PM 1662・PM 1663) と置き換わった決定の短い記録がある。

---

## §13 Coordination

相手の一覧は umbrella §6。landing の前に PR-a plan §13 の走査 command を再実行する。

新しい `test_*.py` を足す PR は、この PR の後では他の member と同時に走る。その member が固定の path に書くか、短い待ちの
上限を持つなら、その PR の `tools` job が揺れ得る (§5 行 9)。走査で見つかった PR は umbrella §6 に行を足す。

この PR 自身は set に member を 2 本足す (21 → 23、scripts の root は 6 → 8)。helper module は足さない (draft 4.11)。`PIN_FILES` (fixtures) と header の pins の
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
  `start_new_session` を使う)。この PR の後の set の時間に加えて、(1) 止める経路 (§4.3): loader は SIGINT・SIGTERM・SIGHUP を `KeyboardInterrupt` として受ける。ci-lock の member が
  `start_new_session` で起動する子には誰の signal も届かないので、member が `finally` か `addCleanup` で自分の子を止める
  (§4.3 の限界と header の member への契約。admission と同じ)。(2) §4.5 の要求: (a) 固定名の lock・state dir を使わない (temp の state dir であること)、(b) wall-clock の待ち (TERM →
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
- **Draft 4.4〜4.12・5.0 (2026-12-08、止める経路の経緯。項ごとの本文は `1dfb2a75` のこの節)**: PM 1644 (SIGQUIT、継いだ SIG_IGN)、PM 1645
  (終わった loader の group、`WNOWAIT`)、PM 1650 (signal による死の送り直し、job control、起動の窓、G15・G16 の置き場の移動)、PM 1651
  (block + `attend`)、PM 1652・PM 1653 (背景 + `TOSTOP`)、PM 1654・PM 1655 (job control を follow-up に)、PM 1656・PM 1657 (猶予の打ち切り)、
  PM 1658・PM 1660 (draft 5.0: 要求を「深さに依らず子孫を残さない」に置き直し、block + 保留の読みと loader ごとの session を保った)。
  このうち **tier (1) の側に残っているもの**: draft 4.5 の IMP-2 (Q16 を event だけの形に、member `c`)、draft 4.6 の G15・G16 の置き場の
  移動と SM35・SM36 (PM 1650 の条件 (a))、draft 4.12 の `PYSUITES_JOBS` の桁数の上限と Q20 の 999999・block の file の追記 (`'ab'`)。
  #917 (driver の file の分割、PM 1646) は着地済み。止める経路の機構・pin・変異は draft 6.0 が置き換えた。
- **Draft 6.0 (2026-12-09、plan delta 12。source = user の決定 PM 1662・PM 1663 (trial)、TaskStop の測定
  `taskstop-observation-2026-12-08.md`、基準は実装の head `51d20a48` = PR #918)**。
  - **決定**: test / CI の道具を 3 段に分ける (冒頭の Tier の行)。止める経路は tier (3) で、案 (ii) — loader は driver の group、loader は
    SIGTERM で後始末、driver は自分の終わり方で loader を PID で止める。限界は 1 行ずつ (§4.3)。
  - **designer の判断** (§4.3 に各 1 行): driver の handler は要る / block ではなく handler / `WNOWAIT` を消す / SIGCHLD の戻しは残す
    (exit status が verdict に入るので tier (1)) / SIGQUIT は扱わない / 無視を継いだ signal は条件 1 つで無視のまま / caller が block した
    signal と 2 つ目の signal は限界 / githooks admission の 3 か所は直さず限界に名指す / `_launch` は PR-a の形 (group に SIGKILL) に戻す /
    Q17 (c2) は PID の確かめに / 止められた run は `FAIL` の 1 行と exit 1 (draft 5.0 の (4) を保つ)。
  - **外したもの**: §4.3.1 (終わった loader の group と PGID の再利用)、止める経路の lens の比較、probe の記録、Q22・Q25・Q26・Q27・Q29・Q30・
    Q33・(r1)、Q34・Q35 (未実装のまま)、変異 20 個 (§6.3)、launcher、`before_signals`、PM への問い 5 件、項ごとの覆った決定の表、
    draft 4.4〜5.0 の §14 の本文。
  - **数**: plan は 1593 → 1140 行。pin は 10 → 4、変異は 18 (code は 28) → 8、interrupt の pin の test は 15 → 2、interrupt の member の
    見込みは約 98 s → 数秒 (§8.1)。tier (1) の節と pin は変えていない (Q17 (c2) の確かめ方と閉じた列の 2 つの list の中身だけが動く —
    §6.1・§15)。`/elidex-plan-review` は再走しない (§9)。

---

## §15 Code change spec (coder 向け。draft 6.0 の差分、基準は `51d20a48`)

設計の判断は残していない。下に無い判断が要ると分かったら、実装せずに止まって報告する。**止まる条件**: (1) 下の「変えない行」(tier (1) の
変異の find) を変えないと書けない。(2) `sched`・`driver`・`regime`・`ci` の pin file か、`member` の pin file の下に挙げた 2 か所以外を
変えないと緑にならない。(3) driver に足す行が約 40 行を越える。確かめは `python3 scripts/test_python_suites_<x>.py` ではなく、今までどおり
driver を通す (pin の interpreter で `bash scripts/python-suites.sh`)。SIGQUIT など core を書く signal はどの process にも送らない。

### §15.1 `scripts/python_suites_driver.py` (852 → 約 740 行)

**消す**:

- prelude の `if sys.argv[1:2] == ["run"] …:` の中の 4 行 (`HELD = …`、`INHERITED_MASK = …`、`if signal.SIGINT in HELD:` とその下の
  `signal.signal(signal.SIGINT, signal.SIG_DFL)`)。`SOURCE` を読む `try` は残す。
- `import resource`。
- 関数と class: `_exit_status`、`_signal_group`、`kill_loaders`、`Stops`、`attend`、`_restore_mask`、`finish`、今の `stop_loaders` (下の形に置き換える)。
- `schedule` の中: `loaders = []` とその comment、`start` の `start_new_session=True,` と `preexec_fn=_restore_mask,` と `loaders.append(proc)`、
  `release` の `interrupted` の枝 (`if interrupted is not None:` の 7 行)、loop の `attend()` と `if Stops.first is not None: break`、
  loop の後の 7 行 (`collect()  # only after a stop signal …` から 2 つ目の `for k in range(rel, len(order)): release(k)` まで)、
  `except BaseException:` の中の `try` / `except BaseException: kill_loaders(loaders)`、終わりの `elif Stops.first is not None:` の枝 (3 行)。
- `run` の中: `error` と traceback を自分で書く部分、`finish(code)`。

**足す・置き換える (足すのは約 30 行)**:

- 冒頭の comment と定数:

  ```python
  # Header INTERRUPTION: the stop signals. The driver (`run`) and every loader (`load`) take the
  # first one as KeyboardInterrupt, once (`catch_stops`); nothing is blocked.
  STOP_SIGNALS = (signal.SIGINT, signal.SIGTERM, signal.SIGHUP)
  ```

- `GRACE` の上の comment を「the grace (driver-defined) between the SIGTERM to each running loader and its SIGKILL」に。
- `jobs_setting` の後 (消した関数の所) に 3 つ:

  ```python
  def _stop(signum, frame):
      """The first stop signal: KeyboardInterrupt, once. Later ones are ignored, so the cleanup
      it starts is not cut short."""
      for s in STOP_SIGNALS:
          signal.signal(s, signal.SIG_IGN)
      raise KeyboardInterrupt


  def catch_stops(always=()):
      """Header INTERRUPTION: `_stop` for every stop signal that was not ignored at start, and
      for those in `always` even so."""
      for s in STOP_SIGNALS:
          if s in always or signal.getsignal(s) is not signal.SIG_IGN:
              signal.signal(s, _stop)


  def stop_loaders(procs):
      """Header INTERRUPTION, on the driver's way out by an exception: SIGTERM to each loader still
      running (by PID, through Popen, which never signals a reaped one), up to GRACE for them to
      end, SIGKILL to the rest, and every one reaped."""
      for proc in procs:
          proc.terminate()
      deadline = time.monotonic() + GRACE
      for proc in procs:
          try:
              proc.wait(max(0.0, deadline - time.monotonic()))
          except subprocess.TimeoutExpired:
              proc.kill()
              proc.wait()
  ```

- `run` の全体:

  ```python
  def run(root):
      """Header INTERRUPTION: the driver makes the run's directory and removes it at every ending,
      after `schedule` has stopped and reaped its loaders. A run a stop signal ended fails with
      one line and exits 1."""
      # An inherited SIG_IGN would have the kernel reap the loaders, and Popen would then read
      # every exit status as 0.
      signal.signal(signal.SIGCHLD, signal.SIG_DFL)
      catch_stops()
      tmp = None
      code = 1
      try:
          tmp = tempfile.mkdtemp(prefix="python-suites.", dir=os.environ.get("TMPDIR") or "/tmp")
          failure = install(root, tmp)
          if failure is not None:
              print("%s FAIL %s" % (PREFIX, failure), file=sys.stderr, flush=True)
          else:
              code = schedule(root, tmp)
      except KeyboardInterrupt:
          code = 1
          say("FAIL run: stopped by a signal before every member was reported")
      finally:
          if tmp is not None:  # only the directory this run made
              shutil.rmtree(tmp, ignore_errors=True)
      return code
  ```

- `schedule`: `done` の comment を `# k -> (exit status, seconds) once its loader has ended; not yet reported` に。`release` は
  `returncode, elapsed = done.pop(k)` (docstring の「and, if its loader ended, its time line」を「and its time line」に)。`collect` は
  `status = proc.poll()` と `done[k] = (status, time.monotonic() - t0)`。loop とその後:

  ```python
          # One pass: the wait, the ends seen and released, the free slots filled.
          while rel < len(order):
              time.sleep(POLL)
              collect()
              while rel in done:
                  release(rel)
                  rel += 1
              while nxt < len(order) and len(live) < jobs:
                  start(nxt)
                  nxt += 1
      except BaseException:  # a stop signal (KeyboardInterrupt) or a failure of the driver's own
          stop_loaders([proc for proc, _ in live.values()])
          raise
      finally:
          holder.close()
  ```

- `load`: 最初の comment 3 行と `signal.signal(signal.SIGINT, signal.default_int_handler)` を次に置き換える。`except KeyboardInterrupt:` の
  枝 (`doCleanups()` と `raise`) はそのまま。

  ```python
      # Header INTERRUPTION: the first stop signal is KeyboardInterrupt in the member, so its own
      # cleanup runs. SIGTERM always: it is what the driver stops a loader with.
      catch_stops(always=(signal.SIGTERM,))
  ```

**変えない行 (tier (1) の変異の find。`mutated_texts` が「ちょうど 1 回」を assert する)**: `len(live) < jobs` (SM2・SM3)、
`            while rel in done:\n                release(rel)\n                rel += 1\n` と `                del live[k]\n` (SM4・SM14)、
`stdout=f, stderr=subprocess.STDOUT,` (SM5)、`cache_dir = member_file(k, "xdg-cache")` の 2 行 (SM6)、`        port = holder.getsockname()[1]\n` (SM7)、
`env = regime_env(base, guard_dir, port, cache_dir)` (SM8)、`    base.pop(JOBS_VAR, None)  # the driver's alone (header step 4)\n` (SM10)、
`jobs_setting` の FAIL の行 (SM11)、`        say(verdict)\n`・`    total = 0\n    started = time.monotonic()\n`・`    if failures:\n        for f in failures:` (SM15)、
`        if failure is not None:\n` (SM35、file に 1 回だけ)、`run` の `print("%s FAIL %s" % (PREFIX, failure), file=sys.stderr, flush=True)` の行 (SM36)。
landed の SM1・SM12・SM19〜SM22・SM26 の find (`load`・guard の検査・`held_proxy_socket`・complement) にも触れない。

### §15.2 `scripts/python-suites.sh` (header だけ。bash 部は変えない)

- INTERRUPTION の小節 (`# INTERRUPTION` の行から、次の `# ----` の罫線の前の空の comment 行まで) を §4.3 の全文に置き換える。
- 冒頭の段落の「The bash part ends by `exec`-ing the driver, which blocks the signals it answers first and then makes the temporary
  directory, copies itself …」から「blocks the signals it answers first and then」を外す (「which makes the temporary directory, copies
  itself and the guard into it …」)。行の折り返しを整える。
- step 4・pins の段落・bash 部の comment (`header, INTERRUPTION` への参照) はそのまま。

### §15.3 `scripts/python_suites_fixtures.py` (761 → 約 620 行)

- `_launch`: origin/main の形に `during` を足した形にする — docstring は「Run `argv` in its own session and return (exit status, combined
  output). `during(proc)`, if given, runs once the process has started (e.g. to signal it). On any exception -- a timeout, `during`
  failing, this pin being stopped -- the process group gets SIGKILL (a scratch driver's loaders are in its group) and is reaped, and
  the exception propagates.」。本体の `try` は `if during is not None: during(proc)` → `stdout, _ = proc.communicate(timeout=timeout)`、
  `except BaseException:` は `os.killpg(proc.pid, signal.SIGKILL)` (`OSError` は無視) → `proc.communicate()` → `raise`。`KeyboardInterrupt` の
  分岐、`steps`、`DRV.GRACE`、`BEFORE_SIGNALS` の読みを消す。`start_new_session=True` とその comment は残す。
- 消す: `BEFORE_SIGNALS` と `before_signals()`、`NO_CORE_IGNORING` とその上の comment、`Scratch.run` の引数 `ignore`・`mask`・`core_soft` と
  launcher を前に置く `if ignore is not None:` の枝 (docstring は 1 文目だけ残す)、`RecordedGroups` の `self.pids` と `record` の中の
  `self.pids.update(…)` の行。
- `SM_MUTANTS` から 20 個の entry を消す (各 entry の上の comment ごと): SM9・SM13・SM16・SM17・SM18・SM23・SM24・SM25・SM28・SM32・SM37・SM38・
  SM39・SM42・SM47・SM48・SM49・SM50・SM51・SM52。残る 20 個 (SM1〜SM8、SM10〜SM12、SM14・SM15、SM19〜SM22、SM26、SM35・SM36) は
  1 字も変えない。
- comment の文言だけ: `H_M` の上の comment の変異の列を「SM2」に、`assertMutantKilled` の docstring の「`(d1) ...` and the like」を外す。
  ほか (`H`・`H_M`・`SCRATCH_HELPERS`・`wait_until`・`gone`・`read_json`・`read_ids`・`RecordedGroups` の残り・`DriverCase.recorded`・
  `PIN_FILES`) は変えない。

### §15.4 `scripts/test_python_suites_interrupt.py` (741 → 約 110〜130 行。書き直す)

残すのは module の docstring (書き直す: Q19 (a)・(b) だけ、tier (3)、変異は無い、時間の規則は「event だけ、待ちは H」)、import
(`json`・`os`・`signal`・`unittest`、fixtures から `H`・`SCRATCH_HELPERS`・`DriverCase`・`gone`・`read_ids`・`read_json`・`wait_until`)、
`TestInterruptionPins(DriverCase, unittest.TestCase)` と末尾の `unittest.main()` の形。ほかは全部消す (Q19 の `a`〜`d`、Q22・Q25・Q26・Q27・Q29・
Q30・Q33・(r1)、`PATHS`・`ORDER`・`MARK`・`D1`・`D2`・`G1`・`g2`・`PIN_PIDS`・`REPORTS`・`ips_verdict`・`reports`・`setUpModule`・`tearDownModule`・
`injected`・`assertChildGone`・`read_mark`・`assertD1`・`assertD2`・`launch_recorder`・`one_member_scene`、`test_SM_mutants_are_killed_*` の 5 つ)。

- scratch の member の text (2 つの member に同じものを使う):

  ```python
  Q19_MEMBER = SCRATCH_HELPERS + """
  import unittest

  NAME = os.path.splitext(os.path.basename(__file__))[0][len("test_"):]
  REGIME_TMP = os.path.dirname(os.environ["PYTHONPATH"].split(os.pathsep)[0])


  def cleanup():
      write_atomic("cleanup-%s.json" % NAME, json.dumps({"tmp_existed": os.path.isdir(REGIME_TMP)}))


  class M(unittest.TestCase):
      def test_waits(self):
          self.addCleanup(cleanup)
          record_ids(NAME)
          wait_for("never", 2 * CAP, NAME + " waits for a mark that never comes")
  """
  ```

- scene と 2 つの test:

  ```python
  class TestInterruptionPins(DriverCase, unittest.TestCase):
      def q19_scene(self, to_group):
          scratch = self.scratch({"q19/test_a.py": Q19_MEMBER, "q19/test_b.py": Q19_MEMBER})
          tmp = self.tmpdir("python-suites-pin-tmp-")
          with self.recorded("python-suites-pin-q19-") as rec:
              out = rec.out
              env = {"PYSUITES_PIN_OUT": out, "PYSUITES_PIN_CAP": str(H), "PYSUITES_JOBS": "2", "TMPDIR": str(tmp)}

              def during(proc):
                  wait_until(
                      lambda: all(os.path.exists(os.path.join(out, "ids-%s.json" % n)) for n in "ab"), H, "the pid files of a and b"
                  )
                  rec.record()
                  for n in "ab":  # (g1) the loaders are in the run's own process group
                      self.assertEqual(read_ids(out, n)["pgid"], proc.pid, "Q19 (g1): loader %s is not in the driver's group" % n)
                  if to_group:
                      os.killpg(proc.pid, signal.SIGTERM)
                  else:
                      proc.send_signal(signal.SIGTERM)

              code, text = rec.run(scratch, env, during=during)
              self.assertEqual(code, 1, text)  # (1)
              self.assertIn("FAIL run: stopped by a signal", text)
              self.assertNotIn("GREEN", text)
              for n in "ab":
                  mark = os.path.join(out, "cleanup-%s.json" % n)  # (2)
                  self.assertTrue(os.path.exists(mark), "Q19 (2): %s's cleanup did not run:\n%s" % (n, text))
                  self.assertTrue(read_json(out, "cleanup-%s.json" % n)["tmp_existed"], "Q19 (2): the directory went before %s's cleanup" % n)
                  self.assertTrue(gone(read_ids(out, n)["pid"]), "Q19 (3): loader %s outlived the driver" % n)
              self.assertEqual(os.listdir(str(tmp)), [], "Q19 (4): the run's directory outlived the driver")

      def test_Q19_a_sigterm_to_the_process_group(self):
          self.q19_scene(True)

      def test_Q19_b_sigterm_to_the_driver_alone(self):
          self.q19_scene(False)
  ```

  名前と message の文言は上のとおりでよい。helper の署名が上と違っていたら (例: `rec.out` の型、`self.tmpdir` の返り値)、署名の側に合わせる
  (判断ではない)。それ以外の食い違いは止まって報告する。

### §15.5 `scripts/test_python_suites_member.py` (2 か所だけ)

- **Q17 (c2)** (`test_Q17_iii_no_connection_to_the_held_port_succeeds_for_any_binder` の後半): `self.assertEqual(ids["pgid"], ids["pid"], ids)` を
  消し、`os.killpg(ids["pid"], 0)` を `os.kill(ids["pid"], 0)` に (`assertRaises(ProcessLookupError)` のまま)。上の comment を「once the scratch
  driver has returned (`_launch` reaped it), the loader's PID is gone: the driver reaps every loader before it ends. A live loader would
  answer os.kill(pid, 0), so this is not a vacuous pass. Outside the check: any descendant (header INTERRUPTION's stated limits); this
  member starts none …」の形に。`Q17_CACHE` の member の text は `"pgid": os.getpgrp()` を外し、その上の comment を `# pid for (c2).` に。
- **閉じた列** (`pr_b` と `retired` のある test): `pr_b = [2, 3, 4, 5, 10, 11, 35, 36]` (comment は「PR-b's eight: … SM35 / SM36 in the
  driver's, the others in the scheduling one」)。`retired = [9, 13, 16, 17, 18, 23, 24, 25, 27, 28, 29, 30, 31, 32, 33, 34, 37, 38, 39, 40, 41,
  42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52]` (comment は「Retired numbers stay unused: the stop path's mutants (tier (3), plan §6.3) and the
  job-control ones」。slot の名前 `#11-tools-test-job-control-parity` を外す)。test の形 (2 つの assert と loop) は変えない。

### §15.6 変えない file と、確かめ

- 変えない: `scripts/test_python_suites_sched.py`、`scripts/test_python_suites_driver.py`、`scripts/test_python_suites_regime.py`、
  `scripts/test_python_suites_ci.py`、`scripts/python_suites_guard.py`、`scripts/python_suites_readers.py`、`.github/workflows/ci.yml`
  (timeout の行は R4 の後、§8.3)、`mise.toml`。`sched` の docstring の「the interruption pins are test_python_suites_interrupt.py」は今も正しい。
- 確かめ (coder): `cargo fmt` は対象外。pin の interpreter で `bash scripts/python-suites.sh` が GREEN で、23 member、`sched`・`interrupt`・
  `member`・`driver` の time 行を控える。§12 の 13 の grep が 0 件で対照が hit する。`git grep -n -E 'before_signals|NO_CORE_IGNORING|core_soft|DRV\.GRACE' -- scripts`
  が 0 件。`wc -l` の 4 つの値を §7 の見込みと並べて報告する。
