# Plan — tools-test: set member ごとに 1 つの interpreter、上限 J で並列 (案 2 (B))

## §0 Status

**Nature**: repo infrastructure — `scripts/python-suites.sh` (driver と guard の heredoc、header = 手順の SSoT) とその pin
(`scripts/test_python_suites_{driver,regime,ci}.py`、helper `scripts/python_suites_fixtures.py`、新しい member
`scripts/test_python_suites_sched.py` (NEW))、`ci.yml` の `tools` job の comment、plan of record
(`docs/plans/2026-07-citation-hygiene-Aiii-suite-scheduler.md`、以下「A-iii memo」) の改訂注記。`crates/**` の diff 0、
`_webref` の diff 0、gate の意味 (何が red か) の変更は §5 に列挙したものだけ。

**Status**: plan-memo draft 1 (2026-12-07)、実装前。`/elidex-plan-review` 必須 (§9)。branch `ci-tools-test-parallel`
(origin/main `7936eafd` から)。

**決まっていること (この memo では開き直さない)**: 案 (B) — set の各 member を自分の interpreter で走らせ (今の「root ごとに
1 つの interpreter で member を直列」の代わり)、同時に走るのは最大 J 個、結果は sorted の決定的な順で報告する。(A) root 単位の
並列だけ、と (C) githooks の H12 行列 test の中の並列は棄却済み (並列の機構は driver の 1 か所)。出典:
`elidex-pm-trial/handoff/ci-tools/ci-speed/an2-direction-2026-12-07.md` (lens 表の全行が (B))。

**数字の扱い**: A-iii memo §0 の規則 (plan memo は測定値も自己測定の装置も持たない) に従い、この memo が決める性質は §6 の pin
か、§8 の測定手順で確かめる。例外は §8 の見積りで、出典は M1 (`m1-results-2026-12-07.md`、frame = wt-aiii の detached
`7936eafd`、python 3.15.2、macOS 10 コア) の local 測定であることを明記して使う。

**Altitude**: A-iii memo draft 6 と同じく、memo は**性質**を決め、mechanism は実装が選び、各性質を §6 の pin で示す。ただし
header の step 4 と regime の文言は SSoT の変更そのものなので、§4.1 / §4.2 に案文を置く。

### §0.1 What this PR is

今の driver は root を sorted 順に直列に、root の中の member も 1 つの interpreter で直列に走らせる (`run` の root loop と
`load` の member loop、どちらも `scripts/python-suites.sh` の `PY_DRIVER` heredoc)。M1 (a) で単独 787 s、そのうち githooks root
が 606 s、`test_githooks_admission.py` 1 本が 350 s。local の `mise run ci` の critical path は tools-test である (nextest は
build 済みで 241 s)。この PR は driver の実行単位を member に下げ、上限 J の並列にする。下限は最長の member (admission、
約 351 s) になる。

---

## §3. Spec coverage map

**No spec surface** — shell script・その pin・CI job の comment・plan memo だけで、spec が定める振る舞いに触れない。外部の参照
(POSIX の signal と process group、CPython の `-I` と `os.process_cpu_count`) は `webref` の範囲外で、spec の節番号を持たない。
表は tooling plan の既存の形 (`docs/plans/2026-09-citation-hygiene-k2-fgit-hermetic-cr2-plan-liveness-2.md` §3 の
「none (this memo) §N」行) に従い、各行がこの memo の節を 1 つずつ対応させる。preflight はこの label を unmapped として
soft-warn し exit 0 になる (先例の memo で同じ結果を確かめた: `python3 .claude/skills/elidex-plan-review/preflight.py
--no-verify <memo>` が `unmapped-label rows: 3`、rc=0、2026-12-07)。

| Spec section | Step | Branch | Touch | Full enum | User-input flow |
|---|---|---|---|---|---|
| none (this memo) §4.1 | header step 4 (実行単位) | member ごとの interpreter / `sys.path[0]` = member の root / cwd = repo root / unique module name / directory を歩かない / path 以外から来た member は red | `run` の root loop、`load` | ✓ step 4 の文の節すべて (header 52–58 行の 5 節) | no |
| none (this memo) §4.2 | Environment half | `PYTHONPATH` / proxy 2 key / `NO_PROXY` 2 key / `XDG_CACHE_HOME` / `GIT_*` | `regime_env`、`closed_local_port` | ✓ `REGIME_KEYS` の 6 key と `GIT_*` (G6 の spelling tie と同じ集合) | no |
| none (this memo) §4.3 | Behaviour half | install-once の marker / exit 97 / exit 98 / guard の table | guard heredoc の `_install`、`load` の冒頭 | ✓ 97 と 98 の発生箇所すべて (`/usr/bin/grep -n 'exit(9[78])\|_exit(97)' scripts/python-suites.sh`: 3 行) | no |
| none (this memo) §4.4 | 復元 | `_restore_regime` の削除 | `load` | ✓ 呼び出し 2 か所と定義 (`/usr/bin/grep -n '_restore_regime' scripts/python-suites.sh`: 3 行) | no |
| none (this memo) §4.5 | 並列度 J | 既定 / 上書き / 不正値 / set の大きさで頭打ち / member に渡さない | `run` (NEW の scheduler) | ✓ | no (入力は環境変数 1 つ、§4.5) |
| none (this memo) §4.6 | 報告 | member の block / 解放の順 / verdict 行 / time 行 / RED・GREEN / 失敗の帰属 | `run` の結果処理 | ✓ verdict prefix 4 種 (`G7_VERDICT_PREFIXES`) と新しい 2 行種 | no |
| none (this memo) §4.7 | 中断 | group への SIGINT / bash への SIGTERM / Python driver への SIGTERM / 猶予後の SIGKILL / tmp の削除順 | `run`、bash 部の trap | ✓ | no |
| none (this memo) §4.8 | 入れ子 | pin の scratch driver の fan-out / `_launch` の中断経路 | `python_suites_fixtures._launch` | ✓ scratch の driver を起動する pin member: 今は driver と regime の 2 本 (`git grep -l -E 'self\.scratch\(\|pin_scratch\(' -- 'scripts/test_*.py'`、2026-12-07。githooks の `self.scratch` は別物の git sandbox)、この PR で `sched` が加わり 3 本 | no |
| none (this memo) §8 | 時間 | `tools` の `timeout-minutes` の再導出 / local critical path | `ci.yml` の `tools` comment | ✓ | no |

### §3.1 User-input touch audit + discovery method

**web-content の入力は無い。** 入力は CI の trigger、tracked file の集合、driver の環境変数 (新しく `PYSUITES_JOBS`、§4.5)。

**Discovery method.** repo の事実は `origin/main` (`7936eafd`) に対する `git` / `grep` を主張の横に書く。member ごとの時間は
M1 の log (`m1-2026-12-07/m1a.log`、`m1b.log`)。0 件が判定を決める検索は `/usr/bin/grep` か `git grep -w` / `-P`。

---

## §1 Ideal anchor — 実行単位は member、並列の置き場は driver の 1 か所

A-iii の step 4 は「root ごとに 1 つの interpreter」を選んだ。理由は非再帰 (Q9)、同名 module の分離、regime の 1 回の設定。
どれも root より細かい単位でも成り立つ。一方で root 単位には 2 つの代償がある。

- **隔離が member の間で不完全**: `_restore_regime` が戻すのは `REGIME_KEYS` と socket guard だけで、`sys.modules`・cwd・
  `sys.path`・その他の環境変数・process の状態は前の member から次の member へ残る。
- **並列の粒度が root に縛られる**: (A) の下限は githooks root の 606 s。

member ごとの interpreter にすると、隔離は「復元に頼る」から「構造で成り立つ」に変わる (CLAUDE.md の *Security by structure*
を tooling に当てた形)。並列は driver の scheduler 1 か所に置く (*One issue, one way*)。

---

## §2 Coupled invariants

- **J1 — one member, one interpreter.** set の各 member はそれだけを load する loader process で走る。`sys.path[0]` = member の
  dirname、cwd = repo root、path から unique module name で load し、directory を歩かない。member の process 内の変更は他の
  member に届かない。
- **J2 — 各 member が regime の下で始まる.** 各 loader の環境は driver が `regime_env` で作る。guard は loader の起動時に
  1 回だけ入る (marker = 1、さもなくば exit 98)。`XDG_CACHE_HOME` は member ごとに新しい空の directory。proxy の port は
  run の間 driver が bind して listen しないまま保持する (§4.2)。
- **J3 — 並列度の上限.** 同時に生きている loader は J 個以下。J は 1 つの規則で決まる (§4.5)。不正な上書きは red。上書きは
  member に渡さない。
- **J4 — 報告の決定性と帰属.** verdict 行 (`test` / `ok` / `FAIL` / `RED` / `GREEN`) の列は tree と各 member の結果だけで
  決まり、J にも終わった順にも依らない。各 member の出力は 1 つの連続した block で、(root, member) の順に出る。失敗は
  member ごとに名指しされる。
- **J5 — 中断で子を残さない.** 中断された run は、起動した loader の process group をすべて止め (追跡している PID で)、
  終わった member を順に報告し、終わっていない member を名指しし、非 0 で終わる。tmp directory は loader が全部止まった後に
  消える。
- **J6 — 負荷耐性.** wall-clock の待ち (`timeout=` / `time.sleep` / readiness loop) を持つ member が、互いに、また nextest と
  同時に走っても緑である。推測ではなく final head での測定 (§8) で示す。
- **J7 — header が SSoT で、pin と結ばれている.** step 4・regime・中断の文言は header にあり、pin (G6 の spelling tie、
  §6 の Q/SM 行) がその文言と振る舞いを結ぶ。
- **J8 — 予算.** `tools` の `timeout-minutes` は ci.yml の規則で再導出し、local の critical path の変化は §8 の手順で測る。

| pair | intersection |
|---|---|
| J1 × J2 | regime は interpreter の属性なので、interpreter が member ごとになれば regime の設定も member ごと (`regime_env` の呼び出しが member ごと)。復元の必要が消える (§4.4) |
| J1 × J3 | J は「同時に生きている loader の数」で数える。1 loader = 1 member なので、J は member の同時実行数そのもの |
| J1 × J4 | 1 member の出力は 1 process の stdout と stderr (同じ file descriptor) に閉じるので、block として捕まえられる。複数 member を 1 process に入れる変異は block の境界を壊す |
| J1 × J5 | 止める単位は loader の process group (= member)。group の leader は driver が起動した PID で、名前の pattern で探さない |
| J1 × J6 | member の間の状態漏れが無くなるので、負荷での失敗は「待ちの上限」か「共有 path」のどちらかに絞られる。後者は §10 F1 の census で先に潰す |
| J1 × J7 | header の step 4 の文が「member ごと」を言い、P10 (path から load) と Q14 (1 member 1 interpreter) が振る舞いを結ぶ |
| J1 × J8 | interpreter の起動は member ごとに 1 回増える (20 回)。M1 の driver 固定費 ≈ 1 s に比べて小さいことを §8 の time 行で確かめる |
| J2 × J3 | 並列の member が同じ可変の資源を regime から受け取らない: `XDG_CACHE_HOME` は member ごと、proxy port は読むだけの共有 (保持された閉じた port) |
| J2 × J4 | regime の失敗 (97 / 98) は member の verdict として、その member の位置で名指しされる (「<member>: loader exited 97 without a result」) |
| J2 × J5 | guard は loader の中の性質で、中断の経路は driver の外側から process group に届く。guard は signal に関わらない |
| J2 × J6 | proxy port を保持するので、並列の member が bind する loopback listener (G1 等の plant、githooks の sandbox) がその port を偶然取ることはない |
| J2 × J7 | G6 の spelling tie は header の Environment-half の区間を読む。区間の終わりの目印 (今は "Before each member") が文言の変更で動くので、G6 は同じ commit で目印を更新する (§6.1) |
| J2 × J8 | `XDG_CACHE_HOME` を member ごとに作るのは mkdir 20 回で、時間への影響は無視できる (time 行で確かめる) |
| J3 × J4 | 終わった順は J と負荷で変わる。解放は (root, member) 順に、前の member が全部報告された時だけ行うので、J は報告に現れない (jobs 行を除く) |
| J3 × J5 | 中断時に生きている loader は J 個以下で、driver はその全部の PID を持っている |
| J3 × J6 | J が大きいほど負荷が増える。既定の J (CPU の半分) と、その 2 倍 (= local の CPU 数) で緑であることを §8 R3 で確かめる |
| J3 × J7 | J の規則 (上書き・既定・頭打ち) は header の step 4 に書き、Q15 と Q20 が結ぶ |
| J3 × J8 | 見積りの wall は J と開始順で決まる (§8 の表)。J ≥ 3 で local の下限 (admission) に届く見積り |
| J4 × J5 | 中断の報告も決定的な順: 終わった member の block を順に解放し、終わっていない member を順に名指しする |
| J4 × J6 | time 行は唯一の非決定的な値で、verdict prefix に含めない。負荷の測定はこの行を読む |
| J4 × J7 | 報告の形 (block、解放の順、time 行) は header に書き、G7 (入れ子の verdict の一致) と Q16 (J=1 と J=2 の一致) が結ぶ |
| J4 × J8 | time 行があるので、以後の CI run は member ごとの時間を log に残す。M1 のような計測用の写しが要らなくなる |
| J5 × J6 | 中断の猶予 (SIGINT → SIGKILL) は driver が決めた値 (VM ではなく driver-defined)。負荷で猶予内に止まらない member は SIGKILL で止まる |
| J5 × J7 | 中断の 3 経路 (group / bash / Python driver) を header に書き、Q19 が経路ごとに結ぶ |
| J5 × J8 | CI の job timeout は外側の中断で、この時も終わった member の block が log に残る (今は直列なので「まだ走っていない member」は無報告) |
| J6 × J7 | wall-clock の待ちを持つ member の census は command で再現できる形で §8 に書く (header には書かない。member の性質なので) |
| J6 × J8 | 負荷の測定と timeout の再導出は同じ final head の run を使う |
| J7 × J8 | header は時間の数字を持たない。数字は ci.yml の comment (規則の再導出の記録) と PR の記録だけ |

---

## §4 The design

### §4.1 Step 4 — 実行単位 (J1)

決定:

- **loader は member 1 つだけを受け取る.** `load ROOT RDIR OUT MEMBER` の形で、member が 1 つでない呼び出しは usage の失敗
  (根拠: 設計原則 *Security by structure* — 2 つ目の member を同じ interpreter に入れる経路そのものを無くす)。
- **`sys.path[0]` = member の dirname (= その member の root)、cwd = repo root** (今と同じ値。根拠: A-iii memo §4.2 step 4 の
  理由はそのまま成り立つ — `_webref` の sibling import の idiom は member の directory が `sys.path[0]` にあることに依る)。
- **unique module name**: `python_suites_member_<k>_<stem>`、k は (root, member) 順の通し番号 (今は root 内の番号)。1 process に
  member は 1 つなので名前の衝突は起きないが、名前を stem と違えることで、member 自身や sibling が stem で import した時に
  loader の module と別物になる性質 (path から load したものが走る) を保つ (根拠: 仕様が沈黙、設計原則)。
- **directory を歩かない**、**path 以外から来た member は red (両方を名指し)**: 変更なし。
- **roots**: set の dirname の集合として毎回導出する (変更なし)。root は `sys.path[0]` の値と報告の見出し (`root <r> (<n>
  member(s))`) にだけ使う。

header step 4 の案文 (英語、header の文体のまま):

```text
# 4. The roots are the set's unique dirnames, derived on every run. Each MEMBER runs
#    in its own interpreter (the loader), NON-recursively: the loader imports exactly
#    that one member, loaded from its PATH under a unique module name (sys.path[0] =
#    the member's root, cwd = the repository root); a member that does not come from
#    its own path fails, naming both. The loader never walks a directory. At most J
#    loaders run at once, started in (root, member) order. J is PYSUITES_JOBS when set
#    (a positive decimal integer, else the run fails naming it), otherwise half the
#    CPUs this process may use (at least 1); never more than the set. PYSUITES_JOBS is
#    the driver's alone: no loader sees it. A member's output (stdout and stderr, its
#    children's included) is held until every member before it in that order has been
#    reported, then printed as one block with its verdict line and its time line, so
#    the report does not depend on J or on which member finishes first. Every loader
#    runs under the offline regime below.
```

### §4.2 Environment half — member ごとの regime (J2)

- **`XDG_CACHE_HOME`: member ごとに新しい空の directory.** 根拠: 設計原則 (*Concurrency by ownership* — 同時に走る 2 つの
  member が 1 つの書き込み先を共有すると競合が起きる。root ごとの共有は直列の時だけ無害だった)。
- **proxy port: run に 1 つ、driver が run の間 bind したまま listen しない socket で保持する.** 今の `closed_local_port` は
  bind して port 番号を取り、すぐ close する。close した port は他の process が取り得る。並列では loopback listener を開く
  member (G1 等の plant、githooks の sandbox) が同時に増えるので、port が「閉じている」ことを構造で保つ (bind 済み・未 listen
  の TCP port への connect は拒否され、他の process はその port を bind できない)。port は読むだけの値なので member 間で
  共有してよい。根拠: 設計原則 (*Security by structure*)。Q17 が「member から見て port が bind 済み」(`EADDRINUSE`) を確かめる。
- `PYTHONPATH` (guard の directory が先頭)・`NO_PROXY` / `no_proxy` (無し)・`GIT_*` (全部落とす): 値の作り方は変えない。
  `regime_env` を member ごとに呼ぶ。
- **`PYSUITES_JOBS` は loader の環境から落とす** (§4.5)。regime key ではない (guard の主張に関わらない) ので、`REGIME_KEYS`
  にも unguarded-child class の定義にも入れない。

Environment half の案文:

```text
# Environment half -- the REGIME KEYS, set for every member's interpreter:
#   PYTHONPATH            the guard's directory, first (inherited entries kept after it)
#   http_proxy/https_proxy  http://127.0.0.1:<a local port the driver holds bound, not listening, for the run>
#   NO_PROXY/no_proxy     absent
#   XDG_CACHE_HOME        a fresh empty directory per member
#   GIT_*                 every variable dropped (the driver's own git calls too)
# Each loader starts from the regime and runs one member, so nothing a member does in
# its own process -- to these keys, the socket guard or anything else -- reaches
# another member.
```

G6 の spelling tie は今 `text.index("Environment half")` から `text.index("Before each member")` までを読む。案文では区間の
後ろの段落が "Each loader starts" で始まるので、G6 の終わりの目印をそれに替える (§6.1)。list の行 (`#   <key>`) の集合は
変わらない。

### §4.3 Behaviour half — marker・97・98・table (J2)

- **install-once の marker と exit 97**: 変更なし。guard は loader の起動時に入り、入らなければ exit 97 (fail closed)。
- **exit 98 (marker ≠ 1)**: 変更なし。loader は member を load する前に marker を確かめる。報告は「`<member>`: loader exited
  98 without a result」(root でなく member を名指し)。
- **guard が publish する table (`GUARD_TABLE` / `_TABLE`) を削除する.** table の唯一の読み手は `_restore_regime` の guard の
  再設置で、§4.4 でそれが消える。「table が空なら 98」の分岐も同時に消える。根拠: CLAUDE.md *Design discipline* (dead code は
  削除、後方互換を維持しない)。header の Behaviour-half から "(re-installed from the table the guard publishes)" に当たる
  記述と、G-rows の table への言及を消す。
- 入れ子の driver (pin の scratch run) で guard が marker を見て skip する性質: 変更なし (G7)。

### §4.4 `_restore_regime` — 削除する (J1 × J2)

今の役目は「前の member が process の中で regime key か socket guard を変えても、次の member を守る」こと。member ごとの
interpreter では「次の member」が同じ process に存在しない。loader は member の後に結果の JSON を file に書くだけで、
network も regime key も使わない。よって呼び出し 2 か所と定義を削除する。

- 同じ member の中の test 同士は loader が隔離しない (今も隔離していない。`_restore_regime` は member の前にしか走らない)。
  これは変更なし。
- G11 (2 本) と G14 の後半はこの関数の pin だった。性質を「member の間の隔離」に言い直して残す (§6.1)。

根拠の段: 設計原則 (*Design discipline*: 機構が構造で成り立つなら復元の機構は dead code)。

### §4.5 並列度 J (J3)

lens:

- *One issue, one way* → J を決める規則は driver に 1 つ。mise.toml / ci.yml が値を持たない (N7 と D1 の allowlist もそれを
  強制している — `[tasks.tools-test]` の key と `tools` job / step の env key は allowlist の外が red)。
- *Ideal over pragmatic* → 固定の magic number ではなく、実行する machine の事実 (使える CPU 数) から導く。
- *Concurrency by ownership* → local の caller (`mise run ci`) は cargo の task と同時に走る (nextest は
  `test-threads = "num-cpus"`、design §3.5)。driver は 2 つの caller を区別しない (A-iii L1: caller の違いは「どこで」だけ)。
- *Supported-surface testing* → pin は machine の CPU 数に依らず J を指定できる必要がある (2 vCPU の runner で J ≥ 2 の pin
  が走れないと、並列の pin が CI で意味を失う)。

決定:

- **既定**: `J = max(1, os.process_cpu_count() // 2)`。`process_cpu_count()` が None なら 1。根拠の段: 設計原則 (上の lens) と
  測定 (M1 の時間から、今の set では J ≥ 3 で local の下限に届く見積り、§8)。local (10 コア) は 5、cargo と nextest に残りの
  半分を残す。GitHub の `ubuntu-24.04` (public repo の標準 runner、4 vCPU [evidence: GitHub の runner 文書、未測定]) では 2。
  実際の値は driver が jobs 行に出すので、PR の run の log が測定になる。
- **上書き**: 環境変数 `PYSUITES_JOBS`。値は `^[1-9][0-9]*$` だけを受け付け、それ以外 (空・0・負・数字以外・前後の空白) は
  member を 1 つも走らせる前に `FAIL jobs: PYSUITES_JOBS=<repr> is not a positive decimal integer` で red。黙って既定に
  戻さない (fail closed)。用途: pin (machine に依らず J を固定する)、§8 の測定、flake の切り分け (`PYSUITES_JOBS=1` は member を
  1 つずつ走らせる。各 member が自分の interpreter を持つ点は既定と同じで、今の root ごとの直列の再現ではない)。
- **頭打ち**: `min(J, set の大きさ)`。
- **loader に渡さない**: driver が読んだ後、loader の環境から落とす。理由: pin の member が起動する scratch driver が外側の
  上書きを継いで、入れ子の幅が外側の指定で変わるのを防ぐ。入れ子の幅は §4.8。
- **jobs 行**: `python-suites: jobs <J> (<source>)` を set 行の後に出す。source は `PYSUITES_JOBS` か
  `process_cpu_count()=<n>`。verdict prefix ではない。
- **開始順**: (root, member) の順 (報告と同じ key)。所要時間の記録で長いものを先に起動する案は棄却: 時間の記録は 2 つ目の
  registry で、run の外の状態を持つ (*One issue, one way* と、set が「見つける、列挙しない」という A-iii の原則に反する)。
  開始順の費用は §8 の見積りに出す。

### §4.6 報告 (J4)

決定:

- **member の block**: loader の stdout と stderr を 1 つの file descriptor (tmp の member ごとの file) に向ける。block =
  その file の中身 (member の test 行・traceback・member の子の出力)。同じ descriptor なので、member の中の stdout と stderr
  の前後は書かれた順のまま。pipe ではなく file にするのは、読み手が遅れても member が書き込みで止まらないため。
- **解放の順**: (root, member) の順。member k の block は、k が終わり、かつ k より前の member が全部報告された時に出す。
  root の最初の member の block の前に `root <r> (<n> member(s))` の見出しを出す。終わった順に出す案 (速い表示) は棄却:
  J4 と G7 の比較を壊す。
- **block の中の順**: [block の中身] → verdict 行 (`ok   <m>: <n> test(s) passed` / `FAIL <m>: ...`) → time 行
  (`python-suites: time <m> <秒、小数 1 桁>`)。今は root の全 member の test 行の後に root の verdict 行がまとまって出る。
  この PR では member ごとに隣り合う (帰属が読みやすい)。
- **失敗の帰属**: loader が結果なしに終わったら、その member だけを `FAIL <m>: loader exited <rc> without a result` と名指し、
  同じ root の他の member は普通に走って報告される (今は root 全体を 1 行で失い、残りの member が走らない)。
- **最後の要約**: complement の失敗 (step 3) → member の失敗を (root, member) 順 → `RED -- <n> failure(s)` か
  `GREEN -- <m> member(s), <t> test(s) passed, offline`。今と同じ形。
- **wall 行**: `python-suites: wall <秒>` を要約の後に 1 行。time 行と同じく verdict prefix ではない。
- **live で流すもの**: 解放された block だけ。member の開始の通知は出さない (順が非決定的になるため)。費用: 長い member
  (admission) の後ろの block は、それが終わるまで出ない。

### §4.7 中断 (J5)

決定 (性質。mechanism は実装が選ぶ):

- **各 loader は自分の session / process group で起動し、driver はその leader の PID を持つ.** 端末の Ctrl-C は foreground の
  group (bash と Python の driver) に届き、loader には driver が転送する。driver だけに signal を送る supervisor (CI の
  キャンセル、`timeout`) でも同じ結果になる。名前の pattern で process を探さない。
- **driver が SIGINT か SIGTERM を受けたら**: 生きている各 loader の group に SIGINT → 猶予 (5 s、driver-defined) の後も
  残る group に SIGKILL → 全 loader を reap → 終わった member の block を順に解放 → 終わっていない member を順に
  `FAIL <m>: interrupted (still running)` と名指し → `RED` → 非 0 (SIGINT なら 130)。SIGINT を先にするのは、member の
  中の後始末 (pin の `_launch` が scratch driver を止める経路、admission の `killpg`) を走らせるため。
- **bash の部分**: bash が SIGINT / SIGTERM を受けても、Python の driver が上の手順を終えるのを待ってから EXIT trap で tmp を
  消す。tmp は loader が全部止まった後にだけ消える。
- **限界 (stated)**: loader の group を離れた子孫 (自分で `start_new_session` / `setsid` した process) には driver の signal は
  届かない。止まるのは、その親が SIGINT で後始末をした時だけ。admission は自分の hook の子を `start_new_session` で起動して
  自分で `killpg` している (`git grep -n 'start_new_session\|killpg' -- .claude/tools/githooks/test_githooks_admission.py`)。

### §4.8 入れ子の driver と fan-out

pin の member (`scripts/test_python_suites_{driver,regime}.py` と新しい `sched`) は scratch repository で driver を起動する。
入れ子の driver も同じ規則で J を決める (上書きは継がない、§4.5)。scratch の set は小さい (最大は G7 の 7 member) ので、
入れ子の幅は `min(既定 J, scratch の set)`。

- **上限**: 外側の J 個の loader のうち、driver を起動する pin member は同時に高々 3 本。各々が 1 度に起動する scratch driver
  は 1 つ (pin の test は member の中で直列)。よって process の数は J + 3 × min(J, 7) + (G7 の入れ子の 1 段) で抑えられる。
- **`_launch` の中断経路**: 今は例外で scratch driver の group に SIGKILL を送る。SIGKILL では scratch driver が自分の loader を
  止められず、loader (別の session) が残る。よって `_launch` は SIGINT → 猶予 → SIGKILL の順にする (§4.7 と同じ順)。G9 の
  accounting (全 launch が `_launch` を通る) は変えない。

### §4.9 記録の更新

- **header** (`scripts/python-suites.sh`): step 4 (§4.1 の案文)、Environment half と次の段落 (§4.2 の案文)、Behaviour half の
  table の記述 (§4.3)、中断の段落 (§4.7 を英語で、新しい小節 "INTERRUPTION")、pins の段落の file 名 (`{driver,regime,ci}` に
  `sched` を足す)。
- **A-iii memo**: 改訂注記の形 (「(amended 2026-12-XX by #<n>, tools-test parallel members)」、python-pin PR-1 の先例と同じ)
  で、§4.2 step 4、§4.3 の Environment half の段落 (「restores the regime keys before each member」)、§6 の pin の file 数、
  §6.1 の G11 / G14 / P10 の行を書き換える。§2 L4 の文は変わらない (regime の範囲は同じ)。
- **`scripts/python_suites_fixtures.py`**: docstring の pin file 名、`PIN_FILES` に新しい member、`_launch` の中断経路 (§4.8)。
- **ci.yml の `tools` comment**: timeout の再導出の行 (§8)。`timeout-minutes` の値と job の構造は変えない (Q6〜Q8 / D1 / N4 は
  そのまま)。
- **mise.toml**: 変更なし。`[tasks.tools-test]` の comment の「the derived roots」は今も正しい (root は導出される)。

---

## §5 Behaviour deltas

| # | Input | `origin/main` | After |
|---|---|---|---|
| 1 | 同じ root の 2 member、前の member が `os.environ` の regime 以外の key・`sys.modules`・cwd を変える | 次の member に残る (復元は regime key と guard だけ) | 残らない (別 process) |
| 2 | member が import 中に `os._exit(3)` / segfault | root 全体が「loader exited」、同じ root の後の member は走らず無報告 | その member だけが red で名指し、同じ root の他の member は走って報告される |
| 3 | 正常な run の出力 | root ごとに [全 member の test 行] → [各 member の ok 行] | member ごとに [block] → [ok/FAIL 行] → [time 行]。jobs 行と wall 行が増える |
| 4 | loader の stderr | driver の stderr に直接 | member の block の中 (stdout と同じ descriptor) |
| 5 | `PYSUITES_JOBS=0` / `x` / 空 | 無視 (変数が無い) | **red**、member を走らせる前に名指し |
| 6 | Ctrl-C / driver への SIGTERM | 走っている root の loader を `subprocess.run` が kill、まだ走っていない root は無報告 | 全 loader の group を止め、終わった member を報告、走っていた member を名指し、非 0 |
| 7 | 同じ root の 2 member が同じ `XDG_CACHE_HOME` に書く | 共有 (root ごと) | member ごとに別 |
| 8 | guard が table を publish しない | exit 98 | 対象外 (table は無い。98 は marker ≠ 1 だけ) |
| 9 | 前の member の副作用に依って緑だった member | 緑 | **red** (それ自体が隔離の欠陥の発見。今の live tree で 0 件かは §8 R1 で確かめる) |
| 10 | local の単独の wall (M1 (a) と同じ条件) | 787 s | 約 353 s の見込み (§8、J = 5) |

**Newly-red**: 5 と 9。9 は live tree では 0 件が landing の条件 (§12)。それ以外の gate の意味 (set・complement・skip-is-red・
offline) は変えない。

---

## §6 Pins

pin は `scripts/test_python_suites_{driver,regime,ci}.py` と新しい member `scripts/test_python_suites_sched.py` (NEW) にある。
新しい file に分けるのは、scheduler の pin が 1 つのまとまりで、かつ driver の pin file (806 行) に足すと 1000 行を超える見込み
だから (CLAUDE.md *1000-line debt*: 触る時に越えさせない)。A-iii memo §6 の規則 (live tree で driver を走らせない、scratch
repository、全 `GIT_*` を落とす、launch は `_launch` を通る (G9)) はすべてそのまま。

### §6.1 既存の pin で変わるもの

| Row | 今の性質 | 変更 |
|---|---|---|
| **G6** | spelling tie: header の Environment-half の list = `REGIME_KEYS` + `GIT_*` | 区間の終わりの目印を "Before each member" から §4.2 の案文の "Each loader starts" へ。list の集合と残りの assertion は同じ |
| **G7** | marker が loader と子で 1、入れ子の run の verdict 行が直接の run と一致、install 失敗で 97 | 変更なし (同じ machine の 2 run なので J は同じ。block 化の後も verdict 行の列は決定的)。97 の assertion "loader exited 97" は新しい文言 ("<member>: loader exited 97 without a result") にも含まれる |
| **G11** (2 本) | loader が member の前に regime key と guard を復元する | 性質を「member の process 内の変更は他の member に届かない」に言い直す (test 名も `..._isolated_between_members` に)。fixture (mutator と checker、undo と connect) と leak control はそのまま。SM1 を殺す pin の 1 つになる |
| **G14** | 前半: chained sitecustomize が marker を上げると 98。後半: 前の member が上げた marker を次の member の count test が見る (再 stamp しない) | 前半は変更なし。後半は 2 つに分ける: (a) 2 member で、bump した member の次の member の count test は**緑** (別 process、SM1 を殺す)。(b) 1 member の中で `test_a_bumps` の後の `test_b_count` は**red** (loader は member の中で marker を戻さない) |
| **P10** | sibling member が親 directory を `sys.path` に入れても、同名の別 file ではなく本物が走る | sibling の変更は別 process なので届かなくなり、今の形は name-import の変異を殺せない。形を替える: `PYTHONPATH` に後置した directory の chained `sitecustomize` が、同名で緑の `test_refresh` module を起動時に `sys.modules` に入れる (G8 と同じ「後置の sitecustomize」の経路)。path から load する loader では本物 (失敗する) が走って red、名前で import する変異 (SM12) では偽物が走って緑 |
| **Q1** | 全 member が count 付きで名指し | 変更なし (正規表現は `ok   <m>: <n> test(s) passed` の行で、block の後の位置に依らない) |
| **Q9** | 非再帰、test id はちょうど 1 回 | 変更なし |
| **P6** | pin file の集合が閉じている | `PIN_FILES` に `scripts/test_python_suites_sched.py` を足す (P6 の完全性の検査が要求する) |
| **G9** | 全 launch が `_launch` を通り、regime を変える launch は名前付き | 変更なし。中断の pin (Q19) の launch も `_launch` を通す (signal を送る間の callback を `_launch` が受ける形などは実装が選ぶ) |
| DM / FM | Step 1 の変異 | 変更なし |

### §6.2 新しい pin (すべて `scripts/test_python_suites_sched.py`)

| Pin | 性質 (§2) | 形 (control 付き) |
|---|---|---|
| **Q14** | J1: 1 member 1 interpreter | 同じ root の `a` と `b`。`a` は `sys` の属性に印を付け、regime 以外の環境変数を立て、`os.getpid()` を pin が渡した directory に書く。`b` は印と変数が無いこと、自分の pid が `a` の pid と違うことを assert。J=1 と J=2 の両方で緑。**leak control**: 同じ snippet を 1 member の 2 test に入れると red (検出器が漏れを見られる) |
| **Q15** | J3: 並列が起き、上限を守る | (i) barrier: `a` は `b` が作る印の file を最大 30 s 待つ。`PYSUITES_JOBS=2` で緑、`PYSUITES_JOBS=1` で red (a の test を名指し)。(ii) 上限: 3 member、`PYSUITES_JOBS=2`。各 member は pin が渡した directory に在席の file を作り、最大 5 s のあいだ在席の数を見て、3 を見たら fail、そうでなければ自分の file を消して緑。正しい driver では 3 が同時に在席しないので、待ちの長さで偽の red は出ない (負荷で変異が生き残る向きの揺れだけがあり得る。SM3 の行に書く) |
| **Q16** | J4: 報告が J と終わった順に依らない | `a` は開始時と終了時に 1 行ずつ出し、間で `b` の終了の印を最大 20 s 待つ (来なくても緑)。`b` は 1 行出して印を作る。J=2 (b が先に終わる) の出力と、J=1 で待ちを省く env を付けた出力を、time 行の値と jobs 行の値を伏せて比べ、byte で一致。加えて `a` の 2 行が連続し、その間に `b` の行が無いこと (block の連続性)。各 member の time 行がちょうど 1 回、(root, member) 順 |
| **Q17** | J2: member ごとの regime | 同じ root の `a` と `b`、`PYSUITES_JOBS=1`。各 member は `XDG_CACHE_HOME` が存在して空であることを assert して印の file を書く (`b` は `a` の印を見ない)。両者の `XDG_CACHE_HOME` が違う (pin が渡した directory に書いた値で比べる)。proxy: member が `http_proxy` の port に bind を試みて `EADDRINUSE` (port は driver が保持している)。**control**: 同じ member の regime の外の baseline (G9 の形) は bind できる (port は run の外では保持されない) |
| **Q18** | J4: 失敗の帰属 | 同じ root の `a` (import 中に `os._exit(3)`) と `b` (緑)。run は red で `a: loader exited 3 without a result` を名指し、`b` は `ok` 行を持つ。`a` の block も `b` の block も出る |
| **Q19** | J5: 中断で子を残さない | 3 経路 × 1 tree: `a` (すぐ緑)、`b` (子 process を 1 つ起動し、自分と子の pid と `os.getppid()` (= Python の driver) を file に書いて、印を最大 120 s 待つ)。pin は pid の file を待ってから (i) scratch run の process group に SIGINT、(ii) bash (= `_launch` の child) に SIGTERM、(iii) Python の driver の pid に SIGTERM。各経路で: driver が猶予 + 余裕 (15 s) 以内に非 0 で終わる、`b` と子の pid がもう存在しない、`a` の `ok` 行が出る、`b` は `interrupted` で名指し、run の tmp directory が残っていない |
| **Q20** | J3: 上書きの検査と非継承 | `PYSUITES_JOBS` = `0` / `-1` / `x` / 空 / ` 2` のそれぞれで red、`jobs` の FAIL 行で名指し、`test ok` 行は 0。`PYSUITES_JOBS=2` の run で member が `PYSUITES_JOBS` を環境に持たないこと、jobs 行が `jobs 2 (PYSUITES_JOBS)` であること |

### §6.3 変異 (SM、DM と同じ形)

DM の規則に従う: (id, file, find, replace, 殺す pin)。find の文字列は live の file にちょうど 1 回ある (stale な行は red)。
置換を scratch の写しに書き、殺す pin の場面を mutant の scratch で走らせて fail することを assert する。1 つの test が SM の
id の列を assert する。find / replace の文字列は実装が決める (mechanism の詳細なので)。

| Id | 変異 (振る舞い) | 殺す pin |
|---|---|---|
| SM1 | root ごとに 1 loader に戻す (2 member を 1 interpreter に) | Q14、G11 (2 本)、G14 (a) |
| SM2 | J を無視して直列に走らせる | Q15 (i) |
| SM3 | 上限を守らない (全部を一度に起動) | Q15 (ii)。極端な負荷で 3 番目の起動が 5 s を越えると生き残り得る (偽の緑の向きだけ) |
| SM4 | 終わった順に block を出す | Q16 |
| SM5 | 出力を捕まえずに流す (block にしない) | Q16 (連続性) |
| SM6 | `XDG_CACHE_HOME` を root ごとに共有 | Q17 |
| SM7 | proxy port を今の `closed_local_port` のように閉じて手放す | Q17 |
| SM8 | loader に regime ではなく driver の環境を渡す (member ごとの regime を落とす) | G1、G6 (既存の plant が member ごとに走る) |
| SM9 | 中断で loader を止めずに抜ける | Q19 |
| SM10 | `PYSUITES_JOBS` を loader に渡す | Q20 |
| SM11 | 不正な `PYSUITES_JOBS` を黙って既定にする | Q20 |
| SM12 | member を path でなく名前で import する | P10 (§6.1 の新しい形) |

---

## §7 Layering check / scope

**VM host/ / ECS-native**: 対象外 (`crates/` に触れない)。

**変更する file** (実装 PR の `git diff --name-only origin/main...HEAD` の見込み): `scripts/python-suites.sh`、
`scripts/test_python_suites_driver.py`、`scripts/test_python_suites_regime.py`、`scripts/test_python_suites_sched.py` (NEW)、
`scripts/python_suites_fixtures.py`、`.github/workflows/ci.yml` (comment だけ)、
`docs/plans/2026-07-citation-hygiene-Aiii-suite-scheduler.md` (改訂注記)、この memo。`scripts/test_python_suites_ci.py` は
変わらない見込み (ci.yml の構造を変えないので)。

**1000 行**: `wc -l` (2026-12-07): `scripts/python-suites.sh` 830、`scripts/test_python_suites_driver.py` 806、
`scripts/test_python_suites_regime.py` 853、`scripts/python_suites_fixtures.py` 309。driver は scheduler と中断で増えるが、
`_restore_regime` と table の削除で減る。実装の途中でどれかが 1000 行を越える見込みになったら、越える前に止めて driver に
報告する (分割の seam は driver 側の判断)。

**One issue, one way**: 実行単位は member の 1 種類、並列の機構は driver の scheduler 1 つ、J の規則は 1 つ。root ごとの
loader と member ごとの loader は共存しない (strangler の中間状態を作らない)。

---

## §8 Budget — 時間の見積り・測定・timeout

### §8.1 見積り (M1 (a) の member の時間から、開始は (root, member) 順)

| J | admission の開始 | 見積りの wall | 根拠 |
|---|---:|---:|---|
| 1 (直列、member ごと) | — | 約 787 s | M1 (a) の合計 |
| 2 | 約 115 s | 約 466 s | `.claude/tools` root の 3 本の長い member が先に枠を取る |
| 3 | 約 30 s | 約 380 s | |
| 4 | 約 24 s | 約 374 s | |
| 5 (local の既定) | 約 3 s | 約 353 s | 2 つの速い枠が `_webref` を流し、githooks の 2 本が数秒で始まる |

推定であって測定ではない (M1 の各 member の時間を足し合わせた)。nextest と同時の場合、admission は M1 (b) で 1.11x だった
ので、wall は約 390 s の見込み。

### §8.2 負荷耐性と critical path の測定 (final head で、J6 / J8)

**wall-clock の待ちの census** (実装 PR の final head で再実行して PR の記録に貼る):

```sh
git grep -n -P 'timeout\s*=|time\.sleep\(|deadline|monotonic\(|TIMEOUT' -- ':(glob)**/test_*.py' scripts/python_suites_fixtures.py
```

`7936eafd` では 8 file に hit がある (`... | awk -F: '{print $1}' | sort -u`、2026-12-07): `_webref/test_body_respec.py`、
`githooks/test_githooks_admission.py`、`test_ecs_mission_ratchet_rev.py`、`test_review_watch.py`、`python_suites_fixtures.py`、
`test_python_pin.py`、`test_python_suites_regime.py`、`test_tracked_tool_config.py`。

**条件** (M1 と同じ。user の global 規則に従う): checkout = final head (sha を記録)。python = pin の install を絶対 path で
PATH の先頭に置き、mise は呼ばない。`rustc --version` と `cargo nextest --version` を同じ command の中で出す。
`RUSTUP_TOOLCHAIN` を unset。各 run の前後に `pgrep -fl 'cargo|rustc|nextest|mise'` を記録し、自分の測定以外が 0 本である
こと。**測定の process は同時に 2 本まで** (driver と nextest)。driver の中の J 個の loader は測定対象そのもので、測定の
process に数えない。

| Run | 内容 | 回数 | 合格 |
|---|---|---|---|
| **R1** | driver 単独、既定の J | 3 回、直列 | 3 回とも GREEN。wall ≤ 1.2 × 同じ run の最長の time 行 (下限に届いたこと) |
| **R2** | `cargo nextest run --workspace --all-features --no-run` で build した後、nextest と driver を同時に起動 | 3 回、直列 | 3 回とも GREEN (nextest も緑) |
| **R3** | R2 と同じ形で `PYSUITES_JOBS` = local の CPU 数 (既定の 2 倍) | 1 回 | GREEN (既定より広い幅での余裕) |
| **R4** | 実装 PR の GitHub run の `tools` job | final head の run | GREEN。log の jobs 行・time 行・wall 行を記録 |

記録するもの: 各 run の wall、member ごとの time 行、census の file に属する member の R2 / R1 の比。

**不合格の時**: J の式や待ちの上限をその場で調整しない。失敗した test・run・比を添えて driver に返し、plan を改訂する
(designer)。理由: 既定の J と開始順はこの memo の決定で、測定がそれを崩したら立て直しは設計の作業 (global CLAUDE.md の
tiering 規則の「計測が前提を崩した後の立て直し」)。

**local の critical path**: 実装 PR の pre-push の `mise run ci` の log から `tools-test` の task の時間を記録する (追加の測定は
しない)。M1 (a) の 787 s、design §3.5 の 1131〜1313 s (cargo と重なった値) と並べる。

### §8.3 `tools` の timeout の再導出

ci.yml の規則 (「a PR that adds suite cost re-derives `timeout-minutes` in the same PR from its own run of this job」) に従う。
この PR は Q14〜Q20 と SM を足し (cost を足す)、実行を並列にする (cost を減らす)。R4 の run の end-to-end の時間 t 分から
`ceil(4 × t)` を計算し、22 を越えなければ 22 のまま (raise-only、comment の PR #586 以降の先例)。comment に 1 行足す:
PR 番号、run id、end-to-end の秒、jobs 行の J、`ceil(4 × t) = k, not above 22, so the value stays 22`。

---

## §9 Edge-dense assessment

§2 の J1〜J8 は 1 つの観測 (driver の run が set 全体を隔離して offline で走らせ、決定的に報告するか) の 8 つの不変条件で、
28 組すべてが交わる (§2 の表)。edge-dense なので実装前の `/elidex-plan-review` は必須。

**PR の分け方 — 未決 (§10 Q1)**: CLAUDE.md の *Edge-dense work* は umbrella plan + per-PR plan への分割を求め、終端は
「承認済み umbrella の下で plan-review を通った per-PR slice」である。この memo は brief どおり 1 つの per-PR plan として
書いたが、上に立つ承認済みの umbrella は repo に無い (ci-speed の design と direction は handoff の文書で、plan-review を
通っていない)。A-iii memo §9 の「分けると script とその唯一の観測が離れる」理由はここでは成り立たない: 分割の候補
「PR-a = member ごとの interpreter を直列 (J1・J2・J4 の block 化・J7、§4.1〜§4.4・§4.6、pin の §6.1 と Q14・Q17・Q18)、
PR-b = 並列 (J3・J5・J6・J8、§4.5・§4.7・§4.8・§8、Q15・Q16・Q19・Q20)」は、それぞれ自分の pin という観測を持ち、PR-a の
終わりの状態は 1 つの機構 (strangler ではない)。各節の内容はこの 2 つに切り分けられる形で書いてある。

---

## §10 Open questions

- **Q1 (PM)**: 1 PR か、umbrella + PR-a / PR-b か (§9)。lens: *Edge-dense work* → 分割、*One issue, one way* → どちらでも
  (PR-a の終状態は 1 機構)、*Ideal over pragmatic* → どちらでも。割れているのは規則の読み (この memo が「brief で決まった
  per-PR plan」として終端に当たるか) だけ。
- **Q2 (PM)**: §8 R3 の幅 (local の CPU 数 = 10 の loader と nextest)。測定の process は 2 本だが、driver の中の並列が 10 に
  なる。global 規則の「測定の並列度 ≤ 2」をこの数え方で読んでよいか。
- **事実の確認 (scout に回す。実装の前に要る)**:
  - **F1**: set の member のうち、tempfile で一意にしない固定の path (repo の tree の中・`$HOME`・git の global config・
    固定名の lock file や port) に書くもの。2 member が同じ path に書くと並列で壊れる。`git grep` の手がかり:
    `open(.*['"]w`、`write_text`、`HOME`、`XDG_`、`git config --global`、`bind((`。
  - **F2**: 同じ root の前の member の process 内の状態 (`sys.modules`・`os.environ`・cwd・`sys.path`) に依って緑になって
    いる member の有無 (§5 行 9)。R1 で検出はされるが、先に分かれば実装の round が減る。
  - **F3**: bash が foreground の子を待っている間に SIGTERM を受けた時、EXIT trap が子より先に走るか (§4.7 の「tmp は loader が
    全部止まった後に消える」を mechanism でどう保つかの入力)。Q19 (ii) が結果を確かめるが、実装の選択に要る。

---

## §11 Defer slots + per-PR ≤3 audit

**0 件**。この PR が残す欠陥は無い: §4.7 の限界 (group を離れた子孫) は guard の stated limit と同じ種類の「範囲の明示」で、
slot にしない (直す機構は member の側にあり、admission は既に自分で止めている)。

---

## §12 Exit criterion

1. **Green**: `bash scripts/python-suites.sh` が pin の interpreter で緑 (§8 R1〜R3)、`tools` job が緑 (R4)。
2. **pin**: §6.1 の変更と §6.2 の Q14〜Q20 が緑、§6.3 の SM1〜SM12 が全部殺される。
3. **下限**: R1 の wall ≤ 1.2 × 同じ run の最長の time 行。
4. **§5 行 9 が live tree で 0 件**: R1 が緑であること。
5. **header**: step 4・Environment half・Behaviour half・INTERRUPTION の文言が §4 の決定どおり、G6 が新しい目印で緑。
6. **記録**: §8.2 の census と R1〜R4 の数字、§8.3 の timeout の行が PR に揃っている。A-iii memo の改訂注記が入っている。

---

## §13 Coordination

| Lane | 重なり | 順 |
|---|---|---|
| **ci-lock** (CI/tools lane、design §3.5 が「`tools` に Q / R 群と mutation proof の suite を足す」と書く) | `tools` の set と時間、ci.yml の `tools` comment | どちらが先でも、後の PR が final head で §8 を測り直し、timeout の行を足す |
| **案 3 / 案 4** (design §6) | `mise.toml` の `[tasks.ci]` | この PR は `mise.toml` に触れないので文面の衝突は無い。案 4 (scoped ci) が `tools-test` を条件付きにするなら、A-iii L3 (ungated) との関係はその plan の問題 |
| **python-pin PR-2a** (`docs/plans/2026-12-python-pin-pr2a-prepush-ratchet-launch.md`) | githooks の member (set の一部)、その時間 | PR-2a が先に入れば §8 は新しい githooks の member で測る |

**lane の事実は導出する** (A-iii memo §13 の形): landing の前に全 open PR を走査する。

```sh
gh pr list --state open --limit 200 --json number --jq '.[].number' | while read n; do git fetch -q origin "refs/pull/$n/head" && git diff --stat origin/main...FETCH_HEAD -- scripts/python-suites.sh 'scripts/test_python_suites_*.py' scripts/python_suites_fixtures.py .github/workflows/ci.yml ':(glob)**/test_*.py' | sed "s/^/#$n /"; done
```

新しい `test_*.py` を足す PR は、この PR の後では member ごとに並列で走る。その member が F1 の共有 path を持つなら、その PR
の `tools` job が揺れ得る。走査で見つかった PR は表に行を足す。

**Landing checklist**

1. 上の走査を再実行し、新しい行を表に足す。
2. §12 を全部満たす。
3. landing を PM に報告する: J の既定、`PYSUITES_JOBS`、§8 の数字、§10 Q1 の結論。

---

## §14 Provenance

- 出発点: design-2026-12-05 §3.5 / §3.6 / §6 (案 2)、M1 (`m1-results-2026-12-07.md`、PM 1636)、方向
  (`an2-direction-2026-12-07.md`、案 (B))。
- Draft 1 (2026-12-07): §4 の決定 (member ごとの loader、`XDG_CACHE_HOME` を member ごと、proxy port の保持、table と
  `_restore_regime` の削除、J の規則と `PYSUITES_JOBS`、block の解放順、time / wall / jobs 行、中断の 3 経路、`_launch` の
  中断経路)、pin の変更 (G6・G11・G14・P10・P6)、Q14〜Q20、SM1〜SM12、§8 の測定手順。
