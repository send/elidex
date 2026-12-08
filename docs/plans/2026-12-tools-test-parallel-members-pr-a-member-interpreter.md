# PR-a plan — tools-test: set member ごとに 1 つの interpreter (直列のまま) (draft 6、2026-12-07)

## §0 Status

> **読み替え (2026-12-08、PM 1646)**: 本 memo が `scripts/python-suites.sh` に対して引く driver の symbol・文・grep は、移動の後は `scripts/python_suites_driver.py` を指す (guard は #916 から `scripts/python_suites_guard.py`)。本 memo は landed の記録として本文の検索式を書き換えない (§4.3 の行だけは対象の file を足してある)。

**Lane**: CI/tools。**Program**: tools-test の member 並列、umbrella
[umbrella](2026-12-tools-test-parallel-members-umbrella.md) (以下「umbrella」)。**Slice**: PR-a、umbrella §5.1 の 1 行目。
**次の slice**: [PR-b plan](2026-12-tools-test-parallel-members-pr-b-parallel-scheduler.md) (並列。この PR の後)。

**Nature**: repo infrastructure — `scripts/python-suites.sh` (driver と guard の heredoc、header)、その pin
(`scripts/test_python_suites_{driver,regime}.py`、helper `scripts/python_suites_fixtures.py`、新しい member
`scripts/test_python_suites_member.py` (NEW))、`ci.yml` の `tools` job の comment (timeout の行)、A-iii memo
(`docs/plans/2026-07-citation-hygiene-Aiii-suite-scheduler.md`) の改訂注記。`crates/**` と `_webref` の diff は 0。gate の
意味 (何が red か) の変更は §5 に列挙したものだけ。

**Status**: draft 6 (2026-12-07、plan-review の F1〜F6 と、3 回の focused re-review の指摘を反映)。実装は branch `ci-tools-test-parallel` のこの PR (code review の指摘と PM 1642 の追記は §14)。`/elidex-plan-review` 必須 (§9)。**Base**: origin/main `7936eafd`。file・symbol・
件数は 2026-12-07 にそこで読んだもので、command を横に書く。

**決まっていること (開き直さない)**: umbrella §0 (案 (B)、PM 1639、PM 1640) と umbrella §5 の切り方。この PR に並列は無い —
`PYSUITES_JOBS`、scheduler、出力の捕獲、中断の扱い、bash 部の `exec` は PR-b のもの。

**Altitude**: memo は性質を決め、mechanism は実装が選び、各性質を §6 の pin で示す (A-iii memo draft 6 と同じ)。ただし header
の step 4 と regime の文言は SSoT の変更そのものなので、§4.1 / §4.2 に案文を置く。

### §0.1 What this PR is

今の driver は root ごとに 1 つの interpreter を起こし、その中で root の member を直列に load する (`run` の root loop と
`load` の member loop)。この PR は loader の単位を member に下げる: driver は member を (root, member) の順に 1 つずつ、
それぞれ新しい interpreter で走らせる。member の間の隔離は `_restore_regime` (復元) ではなく process の境界 (構造) で
成り立つ。時間は縮めない。

---

## §3. Spec coverage map

**No spec surface** — shell script・その pin・CI job の comment・plan memo だけで、spec が定める振る舞いに触れない。外部の参照
は umbrella §0.5 の表 (この PR が使うのは [C4]) で、`webref` の範囲外。表は tooling plan の既存の形
(`docs/plans/2026-09-citation-hygiene-k2-fgit-hermetic-cr2-plan-liveness-2.md` §3 の「none (this memo) §N」行) に従う。
preflight はこの label を unmapped として soft-warn し exit 0 になる。

| Spec section | Step | Branch | Touch | Full enum | User-input flow |
|---|---|---|---|---|---|
| none (this memo) §4.1 | header step 4 (実行単位) | member ごとの interpreter / 1 つずつ (root, member) 順 / `sys.path` の先頭 = member の root / cwd = repo root / module 名 / directory を歩かない / path 以外から来た member は red / `load` に member が 1 つでない呼び出し | `run` の loop、`load`、`main` の usage | ✓ step 4 の文の節すべて | no |
| none (this memo) §4.2 | Environment half | `PYTHONPATH` / proxy 2 key (port の保持: `127.0.0.1` の exact、`SO_REUSEADDR` / `SO_REUSEPORT` なし、listen なし) / `NO_PROXY` 2 key / `XDG_CACHE_HOME` / `GIT_*` | `regime_env` の呼び出し、`closed_local_port` → `held_proxy_socket` (NEW) | ✓ `REGIME_KEYS` の 6 key と `GIT_*` (G6 の spelling tie と同じ集合) | no |
| none (this memo) §4.3 | Behaviour half | install-once の marker / exit 97 / exit 98 (marker) / exit 98 (table が空) / guard の table | guard heredoc の `_install`、`load` の冒頭 | ✓ 97 と 98 の発生箇所すべて (`/usr/bin/grep -n 'exit(9[78])\|_exit(97)' scripts/python-suites.sh`: 3 行、verified 2026-12-07。PM 1643 の後は guard の本文 (`_install`、exit 97) が `scripts/python_suites_guard.py` にあるので、同じ式を `scripts/python-suites.sh scripts/python_suites_guard.py` に当てる: 4 行 (98 が 3、97 が 1)、verified 2026-12-08。PM 1646 の後は exit 98 が `scripts/python_suites_driver.py` にあるので、同じ式を `scripts/python-suites.sh scripts/python_suites_guard.py scripts/python_suites_driver.py` に当てる: 4 行 (98 が 3、97 が 1)、verified 2026-12-08) | no |
| none (this memo) §4.4 | 復元 | `_restore_regime` の定義 / member の前の呼び出し / 最後の呼び出し | `load` | ✓ (`/usr/bin/grep -n '_restore_regime' scripts/python-suites.sh`: 3 行、verified 2026-12-07) | no |
| none (this memo) §4.5 | 報告の形 | root の見出し / member の出力 / verdict 行 3 種 / time 行 / 要約 / wall 行 / 結果なしで終わった loader | `run` の結果処理 | ✓ verdict prefix 4 種 (`G7_VERDICT_PREFIXES`: `test` / `FAIL` / `ok` / `RED`) と新しい 2 行種 (time、wall) | no |
| none (this memo) §8 | 時間 | `tools` の `timeout-minutes` の再導出 | `ci.yml` の `tools` comment | ✓ | no |

### §3.1 User-input touch audit + discovery method

**web-content の入力は無い。** 入力は CI の trigger と tracked file の集合。この PR は driver の環境変数を足さない。

**Discovery method.** repo の事実は origin/main (`7936eafd`) に対する `git` / `grep` を主張の横に書く。0 件が判定を決める
検索は `/usr/bin/grep` か `git grep -w` / `-P` で、対照 (同じ式で既知の hit が出ること) を付ける。

---

## §1 Ideal anchor — 隔離は構造で

A-iii の step 4 は「root ごとに 1 つの interpreter」を選んだ。理由は非再帰 (Q9)、同名 module の分離、regime の 1 回の設定。
どれも root より細かい単位でも成り立つ。一方、root 単位では member の間の隔離が不完全である: `_restore_regime` が戻すのは
`REGIME_KEYS` と socket guard だけで、`sys.modules`・cwd・`sys.path`・その他の環境変数・process の状態は前の member から次の
member へ残る。

member ごとの interpreter にすると、隔離は「復元に頼る」から「構造で成り立つ」に変わる (CLAUDE.md *Security by structure* を
tooling に当てた形)。復元の機構は dead code になるので削除する (*Design discipline*)。

---

## §2 Coupled invariants

この PR が成立させるのは J1・J2・J4 (形と帰属)、掛かるのは J7・J8 (umbrella §2 の表)。J3・J5・J6 は PR-b。

- **J1 — one member, one interpreter.** set の各 member はそれだけを load する loader process で走る。`sys.path` の先頭 =
  member の dirname、cwd = repo root、path から stem と違う module 名で load し、directory を歩かない。member の process 内の
  変更は他の member に届かない。
- **J2 — 各 member が regime の下で始まる.** 各 loader の環境は driver が `regime_env` で作る。guard は loader の起動時に
  1 回だけ入る (marker = 1、さもなくば exit 98)。`XDG_CACHE_HOME` は member ごとに新しい空の directory。proxy の port は
  run の間 driver が `127.0.0.1` に bind して (`SO_REUSEADDR` / `SO_REUSEPORT` なし) listen しないまま保持する。
- **J4 — 報告の形と帰属 (直列の下で).** member ごとに「member の出力 → verdict 行 → time 行」が隣り合い、(root, member) の
  順に出る。verdict 行の列は tree と各 member の結果だけで決まる。失敗は member ごとに名指しされ、1 つの member の loader が
  結果なしに終わっても他の member は走って報告される。
- **J7 — header が SSoT で、pin と結ばれている.** step 4 と regime の文言は header にあり、pin (G6 の spelling tie、§6 の行)
  がその文言と振る舞いを結ぶ。
- **J8 — 予算.** この PR は pin と変異を足し、interpreter の起動を member の数だけ増やす。`tools` の `timeout-minutes` を
  ci.yml の規則で再導出する。

| pair | intersection |
|---|---|
| J1 × J2 | regime は interpreter の属性なので、interpreter が member ごとになれば regime の設定も member ごと (`regime_env` の呼び出しが member ごと)。復元の必要が消える (§4.4) |
| J1 × J4 | 1 member の出力は 1 つの loader の出力に閉じ、driver は loader が終わってから verdict 行と time 行を出すので、直列では捕獲なしで連続した block になる。loader が死んでも失うのはその member の結果だけ |
| J1 × J7 | header の step 4 の文が「member ごと」を言い、P10 (path から load) と Q14 (1 member 1 interpreter) が振る舞いを結ぶ |
| J1 × J8 | interpreter の起動は root の数から member の数に増える。増分は time 行と wall 行で測り、M1 (a) の合計と並べる (§8) |
| J2 × J4 | regime の失敗 (97 / 98) は member の verdict として、その member の位置で名指しされる (`FAIL <member>: loader exited 97 without a result`) |
| J2 × J7 | G6 の spelling tie は header の Environment-half の区間を読む。区間の終わりの目印 (今は "Before each member") が文言の変更で動くので、G6 は同じ commit で目印を更新する (§6.1) |
| J2 × J8 | `XDG_CACHE_HOME` を member ごとに作るのは mkdir が member の数だけ。proxy の port の保持は socket 1 つ。時間への影響は time 行で確かめる |
| J4 × J7 | 報告の形 (member の出力、verdict 行、time 行、wall 行) は header の step 4 に書き、G7 (入れ子の verdict の一致) と Q21 (行の順) が結ぶ |
| J4 × J8 | time 行があるので、以後の run は member ごとの時間を log に残す。PR-b の見積りはこの行から置く (umbrella §10 の 3) |
| J7 × J8 | header は時間の数字を持たない。数字は ci.yml の comment (規則の再導出の記録) と PR の記録だけ |

---

## §4 The design

### §4.1 Step 4 — 実行単位 (J1)

決定 (根拠の段を各行に):

- **loader は member 1 つだけを受け取る.** `load ROOT RDIR OUT MEMBER` の形で、member が 1 つでない呼び出しは usage の失敗。
  根拠: 設計原則 (*Security by structure* — 2 つ目の member を同じ interpreter に入れる経路そのものを無くす)。
- **driver は member を (root, member) の順に 1 つずつ走らせる.** root を sorted 順、root の中で member を sorted 順 (今の
  2 重 loop と同じ順)。根拠: 設計原則 (*One issue, one way* — 順の key は 1 つで、PR-b の開始順と解放順も同じ key)。
- **`sys.path` の先頭 = member の dirname (= その member の root)、cwd = repo root** (今と同じ値)。根拠: A-iii memo §4.2
  step 4 の理由がそのまま成り立つ — `_webref` の sibling import の idiom は member の directory が先頭にあることに依る。
- **module 名は `python_suites_member_<stem>`.** 今は `python_suites_member_<n>_<stem>` で、n は同じ interpreter の中の
  member を分ける番号。1 process に member は 1 つなので番号の役目が無くなり、消す (*Design discipline*: 役目の無いものを
  残さない)。stem と違う名前であることは保つ: member 自身や sibling が stem で import した時に loader の module と別物になり、
  「path から load したものが走る」性質が残る。番号に依る読み手は driver の外に無い (`git grep -n
  'python_suites_member_\|MEMBER_MODULE_PREFIX' -- scripts .claude` は `scripts/python-suites.sh` の 2 行だけ、
  verified 2026-12-07。同じ式がその 2 行を出すのが対照)。
- **directory を歩かない**、**path 以外から来た member は red (両方を名指し)**: 変更なし。
- **roots**: set の dirname の集合として毎回導出する (変更なし)。root は `sys.path` の先頭の値と報告の見出し
  (`root <r> (<n> member(s))`) にだけ使う。

header step 4 の案文 (英語、header の文体のまま。PR-b が J と捕獲の文を足す):

```text
# 4. The roots are the set's unique dirnames, derived on every run. Each MEMBER runs
#    in its own interpreter (the loader), NON-recursively, one at a time in (root,
#    member) order: the loader imports exactly that one member, loaded from its PATH
#    under a module name that is not its stem (sys.path[0] = the member's root, cwd =
#    the repository root); a member that does not come from its own path fails,
#    naming both. The loader never walks a directory. A member's output is followed
#    by its verdict line and its time line. A loader that ends without a result fails
#    that member alone, by name; the other members still run. Every loader runs under
#    the offline regime below.
```

### §4.2 Environment half — member ごとの regime (J2)

- **`XDG_CACHE_HOME`: member ごとに新しい空の directory.** 根拠: 設計原則 (*Security by structure* — member の間で共有される
  書き込み先を無くす。J1 の「他の member に届かない」は process の中だけでなく、regime が渡す directory にも及ぶ)。
- **proxy の port: run に 1 つ、driver が run の間 bind したまま listen しない socket で保持する.** 今の `closed_local_port`
  は bind して番号を取り、すぐ close する。close した port は run の間に他の process (member が開く loopback listener を
  含む) が取って listen でき、そうなると proxy 経由の接続が成功する。「閉じている」ことは構造で保たれていない。
  - **保持する socket の形 (決定)**: `socket.socket(AF_INET, SOCK_STREAM)` を `("127.0.0.1", 0)` に bind する (今の
    `closed_local_port` と同じ address)。`SO_REUSEADDR` も `SO_REUSEPORT` も付けない (`setsockopt` を呼ばない。
    `socket.create_server` は使わない — CPython の実装が Windows 以外で `SO_REUSEADDR` を付ける (POSIX の要件ではない)。測定: `getsockopt` が 0 でない値を返す、python
    3.15.2、macOS、2026-12-07)。`listen` を呼ばない。run の終わりまで close しない。関数は `held_proxy_socket` (NEW) に改名し、保持した socket を返す (今の `closed_local_port` は番号だけを返して close する。意味が反転するので名前も変える。re-review 2026-12-07)。option が 0 であることは Q23 が platform に依らず pin する。listen していないことは Q17 の (iii) が connect の結果として pin する (SM20)。根拠: 設計原則 (*Security by
    structure*) と [C4] — option を付けないことは Linux で主張の要になる (保持側が `SO_REUSEADDR` を持つと、同じ option の
    binder が exact の address に bind して listen できる、[C4] の Linux の出典の `inet_bind_conflict`)。
  - **regime の主張 (これだけ)**: run の間、`127.0.0.1:<port>` への connect は成功しない — 他の socket がその port に bind や
    listen を試みても。主張は「他の socket が bind できない」ことには**頼らない**: bind の結果は platform と binder の
    option と address で変わる ([C4] の行列。macOS では `SO_REUSEADDR` か `SO_REUSEPORT` を付けた `0.0.0.0:<port>` への bind
    と listen は成功する)。それでも connect は成功しない (macOS: 測定、wildcard の listener は接続を受けなかった。Linux:
    未測定、[C4] の出典、測るのは §8 の Ra2 の Q17)。
  - platform で変わらない bind の事実は 1 つだけ使う: 既定の option で `127.0.0.1:<port>` (exact) に bind すると
    `EADDRINUSE` (macOS: 測定。Linux: ip(7) の "only one IP socket may be bound to any given local (address, port) pair"、
    未測定で Ra2 が測る)。Q17 の (ii) がこれを pin する。
  - port は読むだけの値なので member の間で共有してよい。
  - lens: *Security by structure* → 保持。*Ideal over pragmatic* → 保持。*One issue, one way* → port は run に 1 つ (member
    ごとに取り直さない)。全行が同じ案。
  - 棄却した案: (i) 今のまま (bind して close) — 「閉じている」が運に依る。(ii) driver が listen して accept した接続を
    すぐ切る — 失敗を速くするためだけに driver に thread を足す。速く失敗することは regime の主張ではない。
  - **stated**: 失敗の形は platform が決める。macOS では bind 済みで listen していない port への connect は拒否ではなく
    `ETIMEDOUT` (測定で約 7.8 s、[C4])。Linux では connect(2) の `ECONNREFUSED` ("A connect() on a stream socket found no
    one listening on the remote address.") が当たる見込みで、未測定 (Ra2 の Q17 が結果を記録する。主張はどちらの形でも
    成り立つ)。影響を受けるのは unguarded-child class のうち proxy 経由で接続を試みる子だけ (guard の下の Python は connect
    の前に guard が止める)。既存の pin はそういう接続をしていない (`git grep -n -i 'proxy' --
    'scripts/test_python_suites_*.py' scripts/python_suites_fixtures.py` の hit は環境変数の値の検査だけ、2026-12-07)。
    新しい Q17 だけが意図してその接続を試みる (§6.2)。live tree の member にそういう子があれば、macOS の Ra1 では §8 の
    time 行に約 8 s の倍数の増分として現れる — その時は止めて driver に返す (Linux の Ra2 では即時の拒否になる見込みなので、
    この増分は Ra1 でだけ見える)。
- `PYTHONPATH` (guard の directory が先頭)・`NO_PROXY` / `no_proxy` (無し)・`GIT_*` (全部落とす): 値の作り方は変えない。
  `regime_env` を member ごとに呼ぶ。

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
# another member. The proxy port is held by one socket bound to 127.0.0.1 with
# neither SO_REUSEADDR nor SO_REUSEPORT, never listening, until the run ends: the
# claim is that no connection to it succeeds during the run (how it fails -- refused
# or timed out -- is the platform's), not that no other socket can bind the port.
```

G6 の spelling tie は今 `text.index("Environment half")` から `text.index("Before each member")` までを読む。案文では区間の
後ろの段落が "Each loader starts" で始まるので、G6 の終わりの目印をそれに替える (§6.1)。list の行の集合は変わらない
(port の主張の文は目印の後ろにあり、G6 の区間に入らない)。

### §4.3 Behaviour half — marker・97・98・table (J2)

- **install-once の marker と exit 97**: 変更なし。guard は loader の起動時に入り、入らなければ exit 97 (fail closed)。
- **exit 98 (marker ≠ 1)**: 変更なし。loader は member を load する前に marker を確かめる。報告は member を名指しする
  (`FAIL <member>: loader exited 98 without a result`。今は root を名指し)。
- **guard が publish する table (`GUARD_TABLE` / `_TABLE`) は残す** (PM 1642 で改訂。draft 6 までは削除だった)。読み手は
  `_restore_regime` の再設置から、`load()` の同一性の検査に替わる: member を import する前に、table が空なら 98
  (`published no table`)、entry が 1 つでも置き換わっていれば 98 (`was displaced`)。再 install はしない。header の
  Behaviour half にこの 98 の条件を書く (文言: "the table the guard published (the functions it installed) is present and non-empty, and every entry of it is still in place when the member is about to be imported"。pin Q24、SM21、SM22)。
- 入れ子の driver (pin の scratch run) で guard が marker を見て skip する性質: 変更なし (G7)。

### §4.4 `_restore_regime` — 削除する (J1 × J2)

今の役目は「前の member が process の中で regime key か socket guard を変えても、次の member を守る」こと。member ごとの
interpreter では「次の member」が同じ process に存在しない。loader は member の後に結果の JSON を file に書くだけで、
network も regime key も使わない。よって呼び出し 2 か所と定義を削除する。`load` の
`snapshot = {k: os.environ.get(k) for k in REGIME_KEYS}` (`scripts/python-suites.sh:662`) も同時に削除する — 読み手は
`_restore_regime` の呼び出し 2 か所だけ (`/usr/bin/grep -n 'snapshot' scripts/python-suites.sh` は 5 行: `_restore_regime`
の定義 :547 とその loop :553、:662 の代入、呼び出し :672 と :716。verified 2026-12-07)。根拠: 設計原則 (*Design discipline* — 機構が構造で
成り立つなら復元の機構は dead code)。

- 同じ member の中の test 同士は loader が隔離しない (今も隔離していない。`_restore_regime` は member の前にしか走らない)。
  変更なし。
- G11 (2 本) と G14 の後半はこの関数の pin だった。性質を「member の間の隔離」に言い直して残す (§6.1)。

### §4.5 報告の形 (J4)

決定:

- **loader の出力は今と同じく driver の stdout / stderr を継ぐ** (捕獲しない)。driver は loader を起動する前に自分の出力を
  flush する。直列なので、member の出力は他の member の行と混ざらない。捕獲と解放の順は PR-b (umbrella §5.5 の 1)。
- **member ごとの順**: root の最初の member の前に `root <r> (<n> member(s))` の見出し → 「member の出力 (test 行・
  traceback・member の子の出力)」→ verdict 行 → time 行。今は root の全 member の test 行の後に root の verdict 行がまとまって
  出る。
- **verdict 行**: 結果がある時は今と同じ `ok   <m>: <n> test(s) passed` / `FAIL <m>: <n> test(s) passed`。loader が結果なしに
  終わった時は `FAIL <m>: loader exited <rc> without a result`。
- **失敗の帰属**: loader が結果なしに終わったら、その member だけを名指しし、同じ root の他の member は普通に走って報告
  される (今は root 全体を 1 行で失い、その root の残りの member が走らない)。
- **time 行**: `python-suites: time <m> <秒、小数 1 桁>` (loader の起動から終了まで)。verdict prefix ではない
  (`G7_VERDICT_PREFIXES` の 4 種に入らない) ので、G7 の比較に現れない。
- **最後の要約**: complement の失敗 (step 3) → member の問題を (root, member) 順 → `RED -- <n> failure(s)` か
  `GREEN -- <m> member(s), <t> test(s) passed, offline`。今と同じ形。その後に `python-suites: wall <秒、小数 1 桁>` を 1 行。

### §4.6 記録の更新

- **header** (`scripts/python-suites.sh`): step 4 (§4.1 の案文)、Environment half と次の段落 (§4.2 の案文)、pins の段落の
  file 名 (`{driver,regime,ci}` に `member` を足す)、"The Python half (driver, per-root loader, …)" (:10) の "per-root" を
  "per-member" に。
- **driver の heredoc の comment** (`scripts/python-suites.sh:544`): "The per-root loader (runs under the regime)." を
  "per-member" に (header の外なので上の項に含まれない。`/usr/bin/grep -n 'per-root' scripts/python-suites.sh` は :10 と
  :544 の 2 行、verified 2026-12-07)。
- **A-iii memo**: 改訂注記の形 (「(amended 2026-12-XX by #<n>, tools-test PR-a)」、python-pin PR-1 の先例と同じ) で、§4.2 の
  step 4、§4.3 の冒頭 (:265 "The script runs each root's interpreter under an **offline regime**" →
  member ごと)、§4.3 の Environment half の段落 (:278 "(a closed local port)" → driver が保持する port と §4.2 の主張、
  および「restores the regime keys before each member」。3 つの句は `/usr/bin/grep -c` で合わせて 3 行、
  2026-12-07)、§11 の `#11-aiii-gate-tamper-hardening` の段落への注記 (下の項)、§6 の pin の file 数、§6.1 の G11 / G14 / P10 の行を書き換える。
- **`scripts/python_suites_fixtures.py`**: docstring の pin file 名、`PIN_FILES` に `scripts/test_python_suites_member.py`。
- **ci.yml の `tools` comment**: timeout の再導出の行 (§8)。`timeout-minutes` の値と job の構造は変えない。
- **mise.toml**: 変更なし。
- **`#11-aiii-gate-tamper-hardening` の項目 (7) の範囲** (台帳 :906、driver が確かめた): 項目 (7) のうち reload /
  monkeypatch の経路 (前の member が同じ interpreter の中で guard や loader を差し替えて次の member に効かせる) は、member
  ごとの process で構造上無くなる。chained `sitecustomize` の経路 (起動時に入るので process の境界で止まらない) は残る。
  A-iii memo §11 の slot の段落に、その旨の改訂注記を足す。
  なお旧い loader の restore は、chained `sitecustomize` が起動時に guard を外す経路 (例: `socket.socket.connect` を元に戻す) も member の前に直していた。PR-a はその保証を、member を import する前に guard の entry が 1 つでも置き換わっていたら 98 で拒否することで保つ (guard が publish する (owner, 属性名, 入れた関数) の表を loader が `is` で照合する。再 install も restore もしない。PM 1642、pin Q24、SM21)。項目 (7) はこれでも閉じない (chained `sitecustomize` は他のこともできる。脅威モデルは変わらない)。台帳の文言の更新は landing の報告で PM に出す (driver は台帳を
  書かない、§13)。

---

## §5 Behaviour deltas

| # | Input | `origin/main` | After |
|---|---|---|---|
| 1 | 同じ root の 2 member、前の member が `os.environ` の regime 以外の key・`sys.modules`・cwd を変える | 次の member に残る (復元は regime key と guard だけ) | 残らない (別 process) |
| 2 | member が import 中に `os._exit(3)` / segfault | root 全体が「loader exited」、同じ root の後の member は走らず無報告 | その member だけが red で名指し、他の member は走って報告される |
| 3 | 正常な run の出力 | root ごとに「全 member の test 行」→「各 member の ok 行」 | member ごとに「出力」→「ok / FAIL 行」→「time 行」。最後に wall 行 |
| 4 | 同じ root の 2 member が同じ `XDG_CACHE_HOME` に書く | 共有 (root ごと) | member ごとに別 |
| 5 | proxy の port に run の途中で他の process が bind して listen しようとする | bind も listen もでき、その後の proxy 経由の接続は成功する (port は手放されている) | 既定の option で `127.0.0.1:<port>` (exact) への bind は `EADDRINUSE`。他の形の bind の結果は platform と option に依る ([C4] の行列) が、どの場合も `127.0.0.1:<port>` への connect は成功しない |
| 6 | unguarded な子が proxy 経由で接続を試みる | 即時に拒否 (port が取られていなければ) | 成功しない。形は platform 依存 (macOS は約 7.8 s の `ETIMEDOUT`、測定。Linux は connect(2) の `ECONNREFUSED` の見込み、未測定で Ra2 の Q17 が記録する。[C4]) |
| 7 | guard が table を publish しない | exit 98 | 対象外 (table は無い。98 は marker ≠ 1 だけ) |
| 8 | 前の member の副作用に依って緑だった member | 緑 | **red** (それ自体が隔離の欠陥の発見) |
| 9 | Ctrl-C / SIGTERM | 中断の扱いは無い (Ctrl-C で走っている loader は止まり、残りは無報告。bash への SIGTERM は umbrella §4 の行) | 同じ (中断の扱いは PR-b。この PR は変えない) |

**Newly-red**: 8 だけ。live tree で 0 件が landing の条件 (§12)。scout が読んだ範囲では 0 件 (F2、2026-12-07): 前の member の
process 内の状態に依る member は見つからなかった。気づいた点は 2 つで、どちらも向きが逆 (前の member が残す側):
`.claude/tools/_webref/test_body_respec.py` は `ELIDEX_WEBREF_NO_CACHE` を pop して戻さず、
`_webref/sources/webref_data.py` の `_INDEX` を patch する。この PR の後はどちらも次の member に届かない。F2 は読んだ結果で、
member を単独で走らせた確認ではない — この PR の緑の run (各 member が単独の interpreter) がその確認になる。それ以外の gate の
意味 (set・complement・skip-is-red・offline) は変えない。

---

## §6 Pins

pin は既存の `scripts/test_python_suites_{driver,regime}.py` と、新しい member `scripts/test_python_suites_member.py` (NEW)
にある。新しい file に分けるのは、member の隔離と報告の形の pin が 1 つのまとまりで、既存の pin file (`wc -l`: driver 806、
regime 853、2026-12-07) に足すと 1000 行に近づくから (CLAUDE.md *1000-line debt*)。A-iii memo §6 の規則 (live tree で
driver を走らせない、scratch repository、全 `GIT_*` を落とす、launch は `_launch` を通る (G9)) はそのまま。

### §6.1 既存の pin で変わるもの

| Row | 今の性質 | 変更 |
|---|---|---|
| **G6** | spelling tie: header の Environment-half の list = `REGIME_KEYS` + `GIT_*` | 区間の終わりの目印を "Before each member" から §4.2 の案文の "Each loader starts" へ。list の集合と残りの assertion は同じ |
| **G7** | marker が loader と子で 1、入れ子の run の verdict 行が直接の run と一致、install 失敗で 97 | 性質は変更なし (verdict 行の列は直列で決定的、time 行と wall 行は prefix の外)。97 の assertion の文言は新しい verdict 行 (`<member>: loader exited 97 without a result`) に合わせる |
| **G11** (2 本) | loader が member の前に regime key と guard を復元する | 性質を「member の process 内の変更は他の member に届かない」に言い直す (test 名も)。fixture (mutator と checker、undo と connect) と leak control はそのまま。SM1 を殺す pin の 1 つになる |
| **G14** | 前半: chained sitecustomize が marker を上げると 98。後半: 前の member が上げた marker を次の member の count test が見る | 前半は変更なし。後半は 2 つに分ける: (a) 2 member で、bump した member の次の member の count test は **緑** (別 process、SM1 を殺す)。(b) 1 member の中で bump する test の後の count test は **red** (loader は member の中で marker を戻さない) |
| **P10** | sibling member が親 directory を `sys.path` に入れても、同名の別 file ではなく本物が走る | sibling の変更は別 process なので届かなくなり、今の形は name-import の変異を殺せない。形を替える: `PYTHONPATH` に後置した directory の chained `sitecustomize` が、member の stem と同名で緑の module を起動時に `sys.modules` に入れる (G8 と同じ「後置の sitecustomize」の経路)。path から load する loader では本物 (失敗する) が走って red、名前で import する変異 (SM12) では偽物が走って緑 |
| **Q1** | 全 member が count 付きで名指し | 変更なし (正規表現は `ok   <m>: <n> test(s) passed` の行で、位置に依らない) |
| **Q9** | 非再帰、test id はちょうど 1 回 | 変更なし |
| **P6** | pin file の集合が閉じている | `PIN_FILES` に `scripts/test_python_suites_member.py` を足す (P6 の完全性の検査が要求する) |
| **G9** | 全 launch が `_launch` を通り、regime を変える launch は名前付き | 変更なし |
| DM / FM | Step 1 の変異 | 変更なし |

### §6.2 新しい pin (すべて `scripts/test_python_suites_member.py`)

| Pin | 性質 (§2) | 形 (control 付き) |
|---|---|---|
| **Q14** | J1: 1 member 1 interpreter | 同じ root の `a` と `b`。`a` は `sys` の属性に印を付け、regime 以外の環境変数を立て、cwd を変え、`os.getpid()` を pin が渡した directory に書く。`b` は印と変数が無いこと、cwd が repo root であること、自分の pid が `a` の pid と違うことを assert。**leak control**: 同じ snippet を 1 member の 2 test に入れると red (検出器が漏れを見られる) |
| **Q17** | J2: member ごとの regime | 同じ root の `a` と `b`。**cache**: 各 member は `XDG_CACHE_HOME` が存在して空であることを assert して印の file を書く (`b` は `a` の印を見ない)。両者の `XDG_CACHE_HOME` が違う (pin が渡した directory に書いた値で比べる)。**proxy** (P = `http_proxy` の port): (i) 両者の P が同じ。(ii) member が既定の option で `127.0.0.1:P` に bind を試みて `EADDRINUSE`。(iii) member が [C4] の行列の binder (address: `127.0.0.1` / `0.0.0.0` × option: なし / `SO_REUSEADDR` / `SO_REUSEPORT` / 両方) を **1 組ずつ** 試す。組ごとに、bind する → bind できたら listen する → 下の probe を走らせる → その binder を close してから次の組に進む。こうすると、記録の 1 行は [C4] の行列の 1 マス (holder は driver の 1 つ) に対応し、connect が成功した時はどの組が原因かを記録から言える。各 bind の結果は pin が渡した directory に記録するだけで、(ii) の 1 つ以外は assert しない (platform で変わる)。(ii) と (iii) は別の test method にして、片方が red でももう片方が走るようにする (SM7 を両方が独立に殺すため)。各組の probe: unguarded な子 (`sys.executable -I`。guard の下の process では connect の前に guard が止めるので、主張の対象である unguarded-child class の子で確かめる) が `127.0.0.1:P` に connect して**成功しない** (拒否でも timeout でもよい。結果の種別は記録する。timeout の値は実装が選ぶ — loopback の成功は即時なので短くてよい)。(ii) と (iii) の assertion は両 platform で同じ式。**control**: (c1) 同じ子の probe を、member 自身が `bind(("127.0.0.1", 0))` して listen している port に向けると成功する (検出器が成功を見られる)。(c2) run が終わった後、pin 自身が P に bind できる (port は run の外では保持されない) |
| **Q18** | J4: 失敗の帰属 | 同じ root の `a` (import 中に `os._exit(3)`)、`b` (緑)、別の root の `c` (緑)。run は red で `FAIL a: loader exited 3 without a result` を名指し、`b` と `c` は `ok` 行を持つ |
| **Q24** | J2: guard の entry が置き換わった member は走らない | scratch root の `PYTHONPATH` (継承した entry の後ろ。`pythonpath_after`) に chained `sitecustomize.py` (`import socket, _socket; socket.socket.connect = _socket.socket.connect`) を置く。root の member は red で、loader は 98 で終わり、FAIL 行が member と最初に置き換わった属性 (`socket.connect`) を名指し、`-- refusing to run` で終わる。test は走らない。2 つ目の場面: 同じ undo が `del socket._python_suites_guard_table` もすると、FAIL 行は `published no table -- refusing to run` (SM22)。**control**: 同じ root を chained file なしで走らせると緑。旧い restore が直していた起動時の un-guard を、PR-a は拒否で保つ (PM 1642) |
| **Q23** | J2: 保持する socket の形 (platform に依らない) | pin が `python_suites_fixtures.DRV` (driver の heredoc を path から load した module、既存) の `held_proxy_socket` を呼ぶ。返った socket について: `getsockopt(SOL_SOCKET, SO_REUSEADDR) == 0`、`SO_REUSEPORT` が定義された platform では同じく 0、`getsockname()[0] == "127.0.0.1"`。listen していないことは Q23 では見ない。macOS では `SO_ACCEPTCONN` が定義されているのに `getsockopt` が `ENOPROTOOPT` を返すので (測定: python 3.15.2、darwin、2026-12-07)、listen の有無は platform に依らない形では読めない。listen していないことは Q17 の (iii) が connect の結果として守る。pin は、返った socket と control の socket を `addCleanup` で close する。**control**: 同じ検査を `socket.create_server(("127.0.0.1", 0))` が返す socket に当てると `SO_REUSEADDR` の assert が red になる (POSIX。検出器が 0 でない値を見られる)。Q17 の (iii) が Linux でしか殺せない「保持側の option」の退行を、macOS でも殺す (re-review の IMP、設計原則 *Security by structure*) |
| **Q21** | J4: 報告の形 | 同じ root の `a` (2 test) と `b` (1 test)。stdout の行の順が: root の見出し → `a` の test 行 2 本 → `a` の ok 行 → `a` の time 行 → `b` の test 行 → `b` の ok 行 → `b` の time 行 → GREEN → wall 行。time 行は member ごとにちょうど 1 回で、形は `python-suites: time <m> <数字>.<1 桁>`。time 行と wall 行は `G7_VERDICT_PREFIXES` のどれでも始まらない |

### §6.3 変異 (SM、DM と同じ形)

DM の規則に従う: (id, file, find, replace, 殺す pin)。find の文字列は live の file にちょうど 1 回ある (stale な行は red)。
置換を scratch の写しに書き、殺す pin の場面を mutant の scratch で走らせて fail することを assert する。1 つの test が SM の
id の列を assert する。find / replace の文字列は実装が決める (mechanism の詳細なので)。id は draft 1 の番号を保ち、PR-b の
番号と重ならない (PR-b: SM2〜SM5、SM9〜SM11、SM13、SM16〜SM18)。

| Id | 変異 (振る舞い) | 殺す pin |
|---|---|---|
| SM1 | root ごとに 1 loader に戻す (2 member を 1 interpreter に) | Q14、G11 (2 本)、G14 (a) |
| SM6 | `XDG_CACHE_HOME` を root ごとに共有 | Q17 |
| SM7 | proxy の port を今の `closed_local_port` のように閉じて手放す | Q17 ((ii) と (iii) の両方) |
| SM8 | loader に regime ではなく driver の環境を渡す (member ごとの regime を落とす) | G1、G6 (既存の plant が member ごとに走る) |
| SM12 | member を path でなく名前で import する | P10 (§6.1 の新しい形) |
| SM14 | loader が結果なしに終わったら同じ root の残りを走らせない | Q18 |
| SM15 | verdict 行を root の全 member の後にまとめて出す (今の形) | Q21 |
| SM19 | 保持する socket に `SO_REUSEADDR` を付ける (または `socket.create_server` で作る) | Q23 (macOS でも Linux でも)。Linux では Q17 の (iii) も殺す見込み (Ra2) |
| SM20 | 保持する socket が `listen()` する (`held_proxy_socket` に `listen()` を足す) | Q17 の (iii): probe の connect が成功する。8 組のどれでも殺す (bind が `EADDRINUSE` の組も probe は走る)。macOS は測定済み (対照 = listen しない: 全組 timeout、変異: 全組 CONNECTED、python 3.15.2、darwin、2026-12-07、3 回目の re-review)。Linux は未測定 (listen している socket への connect は accept 前に handshake が済む見込み)。Ra2 で確かめる |
| SM21 | loader の `load()` から guard の entry の同一性の検査を外す | Q24 |
| SM22 | loader の `load()` から「table が空なら 98」の検査を外す | Q24 の 2 つ目の場面 (undo が table も消す) |
| SM26 | step 3(b) の population から driver 自身の file (`scripts/python_suites_driver.py`) を除く 1 行を外す (2026-12-08、PR-b の prereq、PM 1647) | A-iii memo の P5b (scratch の木は driver の file を track し、どの scratch member もそれを名指さない) |

**SM にしないもの**: 0 件。draft 3 は「保持する socket に `SO_REUSEADDR` を付ける」変異を、macOS では Q17 の結果が変わらない ([C4] の行列) ので SM にしなかった。re-review (2026-12-07) の IMP を受けて、option を直接読む Q23 を足し、SM19 として表に入れた。Linux では Q17 の (iii) も殺す見込み ([C4] の出典の `inet_bind_conflict`)。

---

## §7 Layering check / scope

**VM host/ / ECS-native**: 対象外 (`crates/` に触れない)。

**変更する file** (実装 PR の `git diff --name-only origin/main...HEAD` の見込み): `scripts/python-suites.sh`、
`scripts/test_python_suites_driver.py`、`scripts/test_python_suites_regime.py`、`scripts/test_python_suites_member.py` (NEW)、
`scripts/python_suites_fixtures.py`、`.github/workflows/ci.yml` (comment だけ)、
`docs/plans/2026-07-citation-hygiene-Aiii-suite-scheduler.md` (改訂注記)、この memo と umbrella (landing の記録)。
`scripts/test_python_suites_ci.py` は変わらない見込み (ci.yml の構造を変えないので)。

**1000 行**: `wc -l` (2026-12-07): `scripts/python-suites.sh` 830、`scripts/test_python_suites_driver.py` 806、
`scripts/test_python_suites_regime.py` 853、`scripts/python_suites_fixtures.py` 309。driver は `_restore_regime` と table の
削除で減り、member の loop と time 行で増える。実装の途中でどれかが 1000 行を越える見込みになったら、越える前に止めて
driver に報告する (分割の seam は driver 側の判断)。

**One issue, one way**: 実行単位は member の 1 種類。root ごとの loader と member ごとの loader は共存しない (umbrella §5.3)。

---

## §8 Budget — 測定と timeout

**条件** (user の global 規則に従う): checkout = final head (sha を記録)。python = pin の install を絶対 path で PATH の先頭に
置き、mise は呼ばない。測定の process は同時に 1 本。review の agent や他の測定と同時に走らせない。

| Run | 内容 | 回数 | 合格 |
|---|---|---|---|
| **Ra1** | `bash scripts/python-suites.sh` 単独、local | 1 回 | GREEN (§5 行 8 が live tree で 0 件) |
| **Ra2** | 実装 PR の GitHub run の `tools` job (Linux の runner)。[C4] の Linux の測定を兼ねる: Q17 の (ii)・(iii) が緑であること、Q17 が記録した bind の結果と connect の失敗の種別を PR に写す | final head の run | GREEN |

記録するもの: 各 run の wall 行と member ごとの time 行。Ra1 は M1 (a) の member ごとの時間
(`m1-2026-12-07/m1a.log`) と並べ、member ごとの比を出す — interpreter の起動の増分と、§4.2 の stated (約 8 s の倍数の増分) を
見るため。約 8 s という数字は macOS の Ra1 だけのもの (bind 済みで listen していない port への connect が約 7.8 s で
`ETIMEDOUT`、[C4])。Linux の Ra2 では同じ接続が即時に拒否される見込み (connect(2)、未測定) なので、Ra2 の time 行にこの増分は
現れない見込みで、Ra2 に「増分が無いこと」の合格条件は置かない。Q17 自身は意図して connect を試みるので、macOS では probe
の timeout の分だけ `scripts/test_python_suites_member.py` の time 行が延びる。延びの上限は (Q17 の (iii) の組の数 8) × (Q17 を走らせる scratch run の数 = 緑の run 1 + Q17 で殺す mutant の run (SM6・SM7)) × probe の timeout。SM19 の mutant run は Q23 で殺し、local では Q17 を走らせない。SM20 の mutant run は Q17 を走らせるが、connect が即座に成功するので timeout の分は増えない。値は実装が選び、PR に記録する。合計が M1 (a) の 787 s より明らかに延びた時 (目安: 1.1 倍を越える) は、member ごとの比を添えて driver に返す。

**`tools` の timeout の再導出**: ci.yml の規則 (「a PR that adds suite cost re-derives `timeout-minutes` in the same PR from its
own run of this job」) に従う。Ra2 の end-to-end の時間 t 分から `ceil(4 × t)` を計算し、22 を越えなければ 22 のまま
(raise-only、comment の PR #586 の行の先例)。comment に 1 行足す: PR 番号、run id、end-to-end の秒、
`ceil(4 × t) = k, not above 22, so the value stays 22` (越えた時は値を上げてその導出を書く)。

---

## §9 Edge-dense assessment

program 全体は edge-dense (umbrella §2: 8 つの不変条件、28 組) で、PM 1639 が umbrella + per-PR plan に分けた。この memo は
その per-PR slice で、この PR の 5 つの不変条件の 10 組を §2 に列挙した。実装前の `/elidex-plan-review` は必須。承認済みの
umbrella の下で plan-review を通れば終端の単位 (umbrella §5.4)。

---

## §10 Open questions

**PM への問い**: 0 件。

**事実の確認**: この PR の実装の前に要るものは 0 件 (module 名の番号に依る読み手は §4.1 で確かめた)。umbrella §9 の FQ1 と FQ3
は PR-b のもの。

---

## §11 Defer slots + per-PR ≤3 audit

**0 件** (slot としては)。PR の間の受け渡しが 1 件: Q17 (c2) の再 bind の取り合い (run が閉じた port を他の process が先に取ると
red) は、PR-b の plan §6.1 の Q17 の行が受ける (J 並列で起きやすくなるため。test の (c2) の comment にも同じ受け先を書いた)。§4.2 の stated (失敗の形が platform 依存) は範囲の明示で、欠陥ではない (regime の主張は「proxy 経由の接続が成功
しない」で、それは保たれる。bind の成否は主張に含めない)。(§6.3 の「SM にしないもの」は draft 4 で 0 件になった。保持側の option は Q23 が守る。)**既存の slot への影響**: `#11-aiii-gate-tamper-hardening` の項目 (7) のうち reload / monkeypatch の経路は、member
ごとの process で構造上無くなる。chained `sitecustomize` の経路は残る (§4.6)。slot は閉じない。台帳の文言の更新は landing
の報告で PM に出す。中断の扱い (§5 行 9) は defer ではなく PR-b の scope で、受け側は PR-b plan §4.3。

---

## §12 Exit criterion

1. **Green**: Ra1 と Ra2 が緑。
2. **pin**: §6.1 の変更と §6.2 の Q14・Q17・Q18・Q21・Q23・Q24 が緑、§6.3 の 11 の変異が全部殺される。
3. **§5 行 8 が live tree で 0 件**: Ra1 が緑であること。
4. **header**: step 4・Environment half の文言が §4 の案文どおり、G6 が新しい目印で緑。
5. **tree**: `_restore_regime` が `scripts/python-suites.sh` に無い。`load` の `snapshot` も無い
   (`/usr/bin/grep -c '_restore_regime\|snapshot' scripts/python-suites.sh` が 0。`GUARD_TABLE` / `_TABLE` は §4.3 の改訂で
   残る)。古くなる文も無い: `/usr/bin/grep -c 'per-root\|closed local port' scripts/python-suites.sh` が 0
   (対照: origin/main では 3 行 — :10、:73、:544)、`/usr/bin/grep -c 'closed_local_port' scripts/python-suites.sh` が 0 (対照: origin/main では 2 行)、`/usr/bin/grep -c "each root's interpreter\|(a closed local
   port)\|restores the regime keys before each member" docs/plans/2026-07-citation-hygiene-Aiii-suite-scheduler.md` が 0
   (対照: origin/main では 3 行)。
6. **umbrella の前提**: umbrella §2 の「PR-b が PR-a の終わりの状態に置く前提」の 5 項が成り立つ。
7. **記録**: §8 の数字と timeout の行が PR に揃っている。A-iii memo の改訂注記が入っている (§4.6 の全項)。
8. **[C4] の Linux の測定**: Ra2 で Q17 が緑で、Q17 が記録した Linux の bind の結果 (行列の 8 つ) と connect の失敗の種別が
   PR にあり、umbrella §0.5 の [C4] の「Linux: 未測定」をその値で置き換えている。Ra2 で Q17 の (ii) か (iii) が red なら、
   設計の前提が Linux で崩れているので、pin を緩めずに止めて driver に返す。

---

## §13 Coordination

相手の一覧は umbrella §6。**lane の事実は導出する** (A-iii memo §13 の形): landing の前に全 open PR を走査する。

```sh
gh pr list --state open --limit 200 --json number --jq '.[].number' | while read n; do git fetch -q origin "refs/pull/$n/head" && git diff --stat origin/main...FETCH_HEAD -- scripts/python-suites.sh 'scripts/test_python_suites_*.py' scripts/python_suites_fixtures.py .github/workflows/ci.yml ':(glob)**/test_*.py' | sed "s/^/#$n /"; done
```

**編集する file が重なる既知の相手**: python-pin PR-2 (plan `375369ec`、未 push)。PR-2 の実装は
`scripts/test_python_suites_driver.py`・A-iii memo・`ci.yml` の `tools` の comment を編集する (PR-2 の plan が 3 つとも名指し
している: `git show 375369ec:docs/plans/2026-10-python-pin-pr2-entry-point-guard.md | /usr/bin/grep -c <name>` が 2 / 1 / 7、
2026-12-07)。この PR も同じ 3 つを編集する (§7)。未 push なので下の走査には現れない。前後は自由 (umbrella §7) で、後に入る
側が rebase で文面を合わせる (A-iii memo の改訂注記は両方を残し、`tools` の timeout の行は後の PR が自分の run から足す)。

新しい `test_*.py` を足す PR は、この PR の後では自分の interpreter で走る。その member が同じ root の前の member の副作用に
依っていれば、その PR の `tools` job が red になる (§5 行 8)。走査で見つかった PR は umbrella §6 に行を足す。

**Landing checklist**

1. 上の走査を再実行する。
2. §12 を全部満たす。
3. landing を PM に報告する: §8 の数字、time 行の log の場所 (PR-b の見積りの入力)、[C4] の Linux の測定値 (§12 の 8)、
   `#11-aiii-gate-tamper-hardening` の項目 (7) の範囲の変更 (§11。台帳の文言は PM が更新する)。

---

## §14 Provenance

- Draft 1 (2026-12-07、`d93bdec7`): 1 本の memo (`docs/plans/2026-12-tools-test-parallel-members.md`) の §4.1〜§4.4・§4.6 の
  一部、pin の §6.1、Q14・Q17・Q18、SM1・SM6・SM7・SM8・SM12。
- Draft 2 (2026-12-07): PM 1639 で per-PR plan に分けた。draft 1 からの変更: 出力の捕獲を PR-b へ (umbrella §5.5 の 1)、
  module 名の番号を消す (§4.1)、proxy の port の前提を測定で直す (§4.2、[C4])、Q21・SM14・SM15 を足す、Q17 の control を
  「run の後に bind できる」に替える、timeout の再導出をこの PR にも置く (§8)、F2 を §5 に畳む。
- Draft 3 (2026-12-07): `/elidex-plan-review` (head `ccaa5b48`) の Fix decision F1〜F6。F1: port の主張を「connect は成功
  しない」だけにし、bind の失敗に頼らない。保持する socket の形 (exact、option なし) を決め、[C4] を自分の測定の行列と
  Linux の出典で書き直し、Q17 を両 platform で同じ式にし、Ra2 を Linux の測定に置いた (§4.2、§5 行 5・6、§6.2、§6.3、§8、
  §12 の 8)。F2: connect(2) の出典、約 8 s は Ra1 だけ (§4.2、§8)。F3: 古くなる文 3 か所 (§4.6、§12 の 5)。F4: `snapshot`
  (§4.4、§12 の 5)。F5: python-pin PR-2 との file の重なり (§13)。F6: tamper slot の項目 (7) (§4.6、§11)。
- **draft 4 (2026-12-07、driver)**: focused re-review (c7ed09b7) の IMP 1・MIN 3 を当てた。保持する socket の option を直接読む Q23 と、それが殺す SM19 を足した (macOS でも殺せる)。Q17 (iii) は 1 組ずつ測る形にし、(ii) と (iii) を別の test method に分けた。`closed_local_port` は `held_proxy_socket` に改名する (§4.2、§12 の 5)。記録: `handoff/ci-tools/ci-speed/pr-a-plan-review-ccaa5b48.md`。
- **draft 5 (2026-12-07、driver)**: 2 回目の focused re-review (99393cfe) の IMP 1・MIN 4 を当てた。Q23 から `SO_ACCEPTCONN` を外した (macOS では読めない。listen の有無は Q17 が守る)。socket の close を明記した。§11 の古い参照を直した。§8 の延びの見積りを、組の数 × run の数の式に直した。題と §0 を draft 5 にした。
- **draft 6 (2026-12-07、driver)**: 3 回目の focused re-review (ae8067f4) の IMP 1・MIN 2 を当てた。SM20 (保持する socket が listen する。Q17 の (iii) が殺す) を足した。§4.2 の Q23 の旧い記述と、§8 の括弧を直した。
- **draft 6 への追記 (2026-12-07、driver、PM 1642)**: code review の指摘を当てた。旧い restore は chained `sitecustomize` の起動時の un-guard も直していたが、PR-a で restore を外して loader が marker だけを見るようになり、その経路が緑の "offline" になっていた。option B を採った: guard が (owner, 属性名, 入れた関数) の表を publish し、`load()` が member の import の前に全 entry の `is` を照合して、1 つでも違えば FAIL (member と最初の属性) で 98。再 install はしない。pin Q24 と mutant SM21 (§6.2、§6.3、§12 の 10 の変異)、§4.6 の項目 (7) の注記を足した。項目 (7) はなお閉じない。focused re-review (13a04945) の IMP 2・MIN 2 を当てた: table が空なら 98 (Q24 の 2 つ目の場面、SM22 が殺される。変異は 11)、§4.3 と §12 の 5 を table を残す形に直し、header に 98 の条件を足し、§6.3 の SM21 の行を末尾に移した。
