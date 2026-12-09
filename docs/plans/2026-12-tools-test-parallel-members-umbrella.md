# Umbrella — tools-test: set member ごとに 1 つの interpreter、上限 J で並列 (案 2 (B)、draft 2、2026-12-07)

## §0 Status

**Lane**: CI/tools。**Nature**: repo infrastructure — `scripts/python-suites.sh` (driver と guard の heredoc — guard は PM 1643 で `scripts/python_suites_guard.py` に、driver は PM 1646 で `scripts/python_suites_driver.py` に移した、header = 手順の
SSoT) とその pin、`ci.yml` の `tools` job の comment、plan of record
(`docs/plans/2026-07-citation-hygiene-Aiii-suite-scheduler.md`、以下「A-iii memo」) の改訂注記。`crates/**` の diff は 0。

**この memo は何か**: program の umbrella。slice の順、slice をまたぐ不変条件、各 slice の終わりの状態を持つ。設計の中身
(決定、振る舞いの差、pin、測定) は per-PR plan が持つ:

- [PR-a plan](2026-12-tools-test-parallel-members-pr-a-member-interpreter.md) — 各 member を自分の interpreter で、直列のまま。
- [PR-b plan](2026-12-tools-test-parallel-members-pr-b-parallel-scheduler.md) — 上限 J の並列、捕獲と解放の順、中断、予算。

**Status**: draft 2 (2026-12-07)。PR-a は実装済みで同じ branch の PR、PR-b は実装前。branch `ci-tools-test-parallel` (origin/main `7936eafd` から)。draft 1 は 1 本の memo
(`docs/plans/2026-12-tools-test-parallel-members.md`、commit `d93bdec7`) で、この commit で 3 本に置き換えた (§10)。

**決まっていること (この family では開き直さない)**:

- **案 (B)** — 並列の機構は driver の 1 か所。(A) root 単位の並列だけ、と (C) githooks の H12 行列 test の中の並列は棄却済み。
  出典: `elidex-pm-trial/handoff/ci-tools/ci-speed/an2-direction-2026-12-07.md` (lens 表の全行が (B))。
- **PM 1639** — umbrella + PR-a + PR-b に分ける (*Edge-dense work* は判断ではなく規則。先例 PM 1134)。draft 1 の §10 Q1 は
  これで閉じた。
- **PM 1640** — PR-b の測定 R3 (nextest と同時に、J = CPU 数) は 1 回だけ許される。review の agent や他の測定と同時に
  走らせない。条件は PR-b plan §8.2 に書いた。draft 1 の §10 Q2 はこれで閉じた。
- **PM 1643** (2026-12-08) — PR-b の base は prereq の後 (PR-b の後に `scripts/python-suites.sh` が 1000 行を越える見込み (base で 858 行、PR-b で 985〜1030 行) なので、touch-time split として offline guard を先に `scripts/python_suites_guard.py` に移した。振る舞いは変えない。refuse の pin G15 を足した)。以下の本文で guard の本文 (`_install`、`_TABLE`、exit 97) を指す「guard の heredoc」は、この後は `scripts/python_suites_guard.py` を指す (`GUARD_TABLE` と `load` は driver の側に残る)。
- **PM 1646** (2026-12-08) — PR-b の base はこの prereq の後 (driver の heredoc を `scripts/python_suites_driver.py` に移し、bash 部はそれを前と同じ `$tmp/driver/python_suites.py` に copy する。振る舞いは変えない。refuse の pin G16 を足した。**PM 1647**: tracked な `.py` になった driver の file は step 3(b) の entry point の述語に当たるので、3(b) の population からその 1 path だけを除いた (driver の本文の唯一の変更。pin P5b、mutant SM26)。3(b) の述語の一般化はしない)。以下の本文で driver の symbol (`run`、`load`、`GUARD_TABLE` 等) を `scripts/python-suites.sh` で引く箇所は、この後は `scripts/python_suites_driver.py` を指す (header と bash 部は `scripts/python-suites.sh` に残る)。

**gate の順**: umbrella の草稿は `/elidex-plan-review` の前に PM に出す (path と head)。PM が architect の構造 review に回し、
PASS と PM の go の後に per-PR plan の plan-review を回す (`/drive` §2 の umbrella の入口、`/architect` §4)。PR-a と PR-b は
それぞれ実装前に自分の `/elidex-plan-review` を通る (終端の単位、§5.4)。

**数字の扱い**: A-iii memo §0 の規則 (plan memo は測定値も自己測定の装置も持たない) に従う。性質は per-PR plan の pin か測定
手順で確かめる。この family が持つ数字は 2 種類だけで、どちらも出典を横に書く: M1 の local 測定
(`elidex-pm-trial/handoff/ci-tools/ci-speed/m1-results-2026-12-07.md`、frame = detached `7936eafd`、python 3.15.2、macOS
10 コア) と、設計の前提を決めた小さな測定 (§0.5 の表)。

## §0.5 外部の事実の表

spec の節番号を持つ参照は無い (`webref` の範囲外)。設計が前提にする外部の事実と、その確かめ方を 1 行ずつ置く。測定は
2026-12-07、macOS (Darwin 25.6.0)。Linux の値は未測定で、各行に確かめる場所を書いた。

| ID | Citation | Anchor | Used by |
|---|---|---|---|
| [C1] | bash: `trap … EXIT` を持つ script が foreground の子を待っている間に SIGTERM を受けると、EXIT trap は子が生きている間に走る (順: 子の開始 → trap の開始 → trap の終了 → 子の終了、exit 143) | 測定 F3 (scout、bash 3.2.57 = `/bin/bash` と 5.3.20 の両方。log は session の scratchpad の `f3/`、driver と designer が読んだ) | PR-b plan §4.3 (tmp の所有)、pin Q22 |
| [C2] | bash: `exec <command>` は shell を置き換える — PID は同じで、EXIT trap は走らない (exec した子に SIGTERM を送ると、trap の記録が無いまま exit 143) | 測定 (designer、同じ 2 つの bash。`trap 'echo … >> log' EXIT; exec sh -c '…'` に SIGTERM、log に trap の行が無く、bash の `$$` と子の `$$` が一致) | PR-b plan §4.3、pin Q22 |
| [C3] | bash: 明示の `trap … TERM` を置いた時の順 | **未測定**。この family の機構は依存しない (PR-b plan §4.3 が棄却した案の側) | — |
| [C4] | TCP: `SO_REUSEADDR` も `SO_REUSEPORT` も付けない socket が `127.0.0.1:P` に bind して listen しないまま保持している間、`127.0.0.1:P` への connect は成功しない — 他の socket が P に bind や listen を試みても。他の socket が bind できるかどうかは主張に含めない (platform と相手の option・address で変わる) | macOS: 測定 (表の下の「[C4] の測定の行列」)。Linux: 測定 (PR #915 の Ra2、run 47841918875、ubuntu-24.04、python 3.15.2: Q17 (iii) の 8 組とも bind は errno 98 (`EADDRINUSE`)、probe の connect は即時の `ECONNREFUSED` (111)。どの組も接続しない)。出典は表の下の「[C4] の Linux の出典」 | PR-a plan §4.2、pin Q17 |
| [C5] | CPython: `os.process_cpu_count()` (この process が使える CPU 数、None があり得る) | 測定 (pin の interpreter 3.15.2 で 10 を返す)。Linux の runner の値は PR-b の run の jobs 行が記録する | PR-b plan §4.1 |
| [C6] | POSIX: session と process group — 新しい session で起動した子は端末の foreground group に属さず、group への signal は leader の PID を key に送れる | CPython の `subprocess` の `start_new_session` (setsid(2)) と `os.killpg` (killpg(2)) で使う。pin の `_launch` が scratch run に使う (自分の session、group に SIGKILL)。loader には使わない — PR-b plan draft 6.0 で loader は driver の group に居る | PR-b plan §4.4 |

**[C4] の測定の行列** (designer が自分で走らせた、2026-12-07、python 3.15.2、macOS 26.6.2 arm64 = Darwin 25.6.0。script は
session の scratchpad の `f1/m.py` と、Axis 4 の reviewer の `ax4/t.py`・`ax4/t2.py` の再実行で、結果は一致)。保持側 (holder) は
`127.0.0.1:P` に bind して listen しない。binder は同じ P に bind を試み、成功したら listen する。その後で別の socket が
`127.0.0.1:P` に connect する (timeout 3 s)。holder の `SO_REUSEADDR` の有無の両方で測り、16 通りすべてで holder の option に
よる差は無かった。

| binder の address | binder の option | binder の bind | その後の `127.0.0.1:P` への connect |
|---|---|---|---|
| `127.0.0.1` (exact) | なし / `SO_REUSEADDR` / `SO_REUSEPORT` / 両方 | `EADDRINUSE` (errno 48)、4 通りとも | 成功しない (timeout) |
| `0.0.0.0` (wildcard) | なし | `EADDRINUSE` | 成功しない (timeout) |
| `0.0.0.0` (wildcard) | `SO_REUSEADDR` / `SO_REUSEPORT` / 両方 | **成功**、listen も成功、3 通りとも | 成功しない (timeout。wildcard の listener は接続を受けない — exact の holder が勝つ) |

- binder が無い時、timeout を置かない connect は `ETIMEDOUT`、7.8 s。close した port への connect は即時に `ECONNREFUSED`。
- `socket.socket()` は既定で `SO_REUSEADDR` / `SO_REUSEPORT` を付けない (`getsockopt` が 0)。`socket.create_server` は
  `SO_REUSEADDR` を付ける (`getsockopt` が 0 でない)。
- 読み: macOS で「他の socket は bind できない」は exact の address でしか成り立たない。draft 2 の「`SO_REUSEADDR` 付きでも
  bind できない」は測定の範囲より広かった (plan-review A4-1)。主張を connect の側に置き直した。

**[C4] の Linux の出典** (書いた時点では Linux を走らせられなかったので primary source の引用だけ。2026-12-07 に PR #915 の Ra2 が測り、予測どおりだった — 上の表の [C4] の行):

- socket(7) (Linux man-pages 6.19) `SO_REUSEADDR`: "Indicates that the rules used in validating addresses supplied in a
  bind(2) call should allow reuse of local addresses. For AF_INET sockets this means that a socket may bind, except when
  there is an active listening socket bound to the address. When the listening socket is bound to INADDR_ANY with a specific
  port then it is not possible to bind to this port for any local address." — この文は、先に bind した側が option を
  持たない時にどうなるかを言っていない。
- socket(7) `SO_REUSEPORT`: "This option must be set on each socket (including the first socket) prior to calling bind(2) on
  the socket." — holder は付けないので、binder の `SO_REUSEPORT` は効かない。
- ip(7): "only one IP socket may be bound to any given local (address, port) pair." — 既定の option の exact の bind が
  失敗することの根拠 (Q17 の (ii))。
- kernel の source `net/ipv4/inet_connection_sock.c` の `inet_bind_conflict` (tag v6.12 で読んだ): 衝突を緩める枝の条件は
  `sk->sk_reuse && sk2->sk_reuse && sk2->sk_state != TCP_LISTEN` で、**両側**の `SO_REUSEADDR` を要する。そうでない枝は、両側が
  `sk_reuseport` を持たない限り衝突を返す。holder はどちらの option も持たないので、この関数に届いた組は binder の option に
  依らず衝突になる。読んでいないもの: この関数の前にある address の一致の判定 (wildcard と exact の比べ方) と、runner の
  kernel の版でのこの関数の形 — だから wildcard の行と全体の結論は Ra2 の測定に置く。
- connect(2) `ECONNREFUSED`: "A connect() on a stream socket found no one listening on the remote address." — bind 済みで
  listen していない port への connect の Linux での失敗の形の見込み。
- 読み: Linux では holder が `SO_REUSEADDR` を持つと、同じ option の binder が exact の address に bind して listen でき、
  connect が成功し得る。holder に option を付けないことが主張の要 (PR-a plan §4.2 の決定、§6.3 の「SM にしないもの」)。

---

## §1 位置と最終形

**位置。** この program は至上命題の検証そのものではなく、その検証を運ぶ gate の時間を扱う。local の `mise run ci` の
critical path は tools-test で (M1 (a): 単独 787 s、うち githooks の root が 606 s、`test_githooks_admission.py` 1 本が
350 s。nextest は build 済みで 241 s)、全 lane が push の前にこれを払う。paydown の終了条件 (PM 118) のうち CI を緑に保つ項は、
gate が回る速さに依る。長期の目的は「tracked な Python suite を、隔離して、offline で、決定的に、最長の member の時間で
回す」こと。今の位置は A-iii が置いた「root ごとに 1 つの interpreter、直列」の次の段。

**選択肢。** 出し切った一覧 (方向の文書と draft 1 から):

| 案 | 中身 | 処分 |
|---|---|---|
| (A) | root 単位の並列だけ | 棄却。下限が最長の root (githooks 606 s) に縛られ、member の間の隔離は復元頼みのまま |
| (B) | member ごとの interpreter、driver の scheduler 1 つで上限 J の並列 | **採用** |
| (C) | githooks の H12 行列 test の中の並列 | 棄却。並列の機構が 2 か所になる (*One issue, one way*) |
| (B) の中: 開始順を所要時間の記録で決める | run の外に状態を持つ 2 つ目の registry | 棄却 (PR-b plan §4.1) |
| (B) の中: 終わった順に出力する | 速く見える | 棄却。報告が J と負荷に依る (PR-b plan §4.2) |
| (B) の中: tmp の削除を bash の trap に残す | 今の形 | 棄却。[C1] のとおり loader が生きている間に消える (PR-b plan §4.3) |

**最終形。** 実行単位は member の 1 種類。隔離は「復元に頼る」から「構造で成り立つ」に変わる (CLAUDE.md *Security by
structure* を tooling に当てた形)。並列は driver の scheduler 1 か所、J の規則は 1 つ (*One issue, one way*)。tmp は loader を
reap する process が消す (*Concurrency by ownership and phases* — 所有の移転)。header が手順の SSoT のまま。

---

## §2 slice をまたぐ不変条件

J1〜J8 は 1 つの観測 (driver の run が set 全体を隔離して offline で走らせ、決定的に報告するか) の 8 つの不変条件で、28 組が
交わる。組の交点は per-PR plan の §2 が 1 行ずつ持つ。ここは「どの slice が成立させ、どの slice が保つか」と「組がどこに
書かれているか」だけを持つ。

| 不変条件 | 中身 (1 行) | 成立させる | 保つ |
|---|---|---|---|
| **J1** one member, one interpreter | set の各 member は、それだけを load する loader process で走る | PR-a | PR-b (scheduler は loader の起動の仕方を変えるが、1 loader = 1 member を変えない) |
| **J2** 各 member が regime の下で始まる | loader の環境は member ごとに `regime_env` で作る。`XDG_CACHE_HOME` は member ごと、proxy の port は run の間保持 | PR-a | PR-b (同時に走る member が可変の資源を共有しない) |
| **J3** 並列度の上限 | 同時に生きている loader は J 個以下、J の規則は 1 つ | PR-b | — |
| **J4** 報告の決定性と帰属 | verdict 行の列は tree と各 member の結果だけで決まる。各 member の出力は 1 つの連続した block、(root, member) の順 | PR-a (直列の下で、形と帰属) | PR-b (J > 1 の下で、捕獲と解放の順) |
| **J5** 止められた run の終わり方 | 止められた run は緑にならない (`FAIL` の 1 行と exit 1)。loader は driver の process group に居て、止める signal (SIGINT・SIGTERM・SIGHUP) で member の後始末を走らせる。driver は止める signal か例外で終わる時、走っている loader を PID で止めて reap してから tmp を消す。残り得るもの (driver だけへの SIGKILL、約 1.5 s を越える後始末、自分の session に移った子、正常な終わりで残った子) は PR-b plan §4.3 の限界 (PR-b plan draft 6.0 — user の決定、PM 1662・PM 1663: 止める経路は tier (3)。draft 5.0 の「深さに依らず子孫を残さない」は置き換わった) | PR-b | — |
| **J6** 負荷耐性 | wall-clock の待ちを持つ member が、互いに、また nextest と同時に走っても緑 | PR-b (final head の測定) | — |
| **J7** header が SSoT | 手順の文言は header にあり、pin が文言と振る舞いを結ぶ | 両方 (各 PR が自分の変更の文言を同じ commit で) | — |
| **J8** 予算 | `tools` の `timeout-minutes` を ci.yml の規則で再導出する。local の critical path を測る | 両方 (再導出は各 PR、critical path は PR-b) | — |

**組の置き場** (28 組すべてがどちらかの plan の §2 に 1 行ある):

- PR-a plan §2: J1・J2・J4・J7・J8 の間の 10 組。
- PR-b plan §2: J3・J5・J6 を含む 18 組 (相手が J1・J2・J4 の組を含む — slice をまたぐ組はすべて PR-b の側に書く。PR-b が
  PR-a の終わりの状態の上に立つので)、および並列で中身が変わる 4 組 (J1 × J4、J4 × J7、J4 × J8、J7 × J8) の PR-b の側の版。

**PR-b が PR-a の終わりの状態に置く前提** (PR-a の exit criterion がこれを満たす。PR-b の plan-review はこれを与件として読む):

1. `load` は member 1 つだけを受け取り、`_restore_regime` と guard の table は存在しない。
2. `regime_env` は member ごとに呼ばれ、`XDG_CACHE_HOME` は member ごとの新しい空の directory、proxy の port は driver が
   run の間 `127.0.0.1` に bind したまま (`SO_REUSEADDR` / `SO_REUSEPORT` なし、listen なし) 保持している。その port への connect
   は run の間成功しない ([C4])。
3. 報告の stdout の形は member ごとに「member の出力 → verdict 行 → time 行」で、最後に要約と wall 行がある。
4. loader が結果なしに終わった時、その member だけが名指しされ、他の member は走って報告される。
5. live tree で「前の member の副作用に依って緑だった member」は 0 件 (PR-a の緑の run が証拠)。

---

## §3. Spec coverage map

**No spec surface** — shell script・その pin・CI job の comment・plan memo だけで、spec が定める振る舞いに触れない。行ごとの
対応は per-PR plan の §3 が持つ (preflight の対象はその 2 本)。

| Spec section | Step | Branch | Touch | Full enum | User-input flow |
|---|---|---|---|---|---|
| none (this family) PR-a plan §3 | header step 4 / Environment half / Behaviour half / 報告の形 | PR-a plan §3 の各行 | `run`、`load`、`regime_env`、guard の heredoc | ✓ (PR-a plan) | no |
| none (this family) PR-b plan §3 | 並列度 / 捕獲と解放 / 中断と tmp / 入れ子 / 予算 | PR-b plan §3 の各行 | `run` の scheduler (NEW)、bash 部の最後の行、`_launch` | ✓ (PR-b plan) | no |

---

## §4 今の driver の現状の表

`origin/main` (`7936eafd`) の `scripts/python-suites.sh` と helper のうち、この program が置き換える箇所。Site は symbol 名
(行番号は後の編集で動くので書かない。`/usr/bin/grep -n '<symbol>' scripts/python-suites.sh` で引ける)。Tier は T1 = 正しさ
(隔離・帰属・後始末)、T2 = 時間。

| Site | Syntax | Emits | Observable | Tier | Slice |
|---|---|---|---|---|---|
| `run` の root loop (`subprocess.run([... "load", root, rdir, out] + rmembers)`) | 同じ root の 2 つ以上の member | 1 つの interpreter に全 member | `sys.modules`・cwd・`sys.path`・regime 以外の環境変数が次の member に残る | T1 | PR-a |
| `load` の `_restore_regime` (定義と呼び出し 2 か所) | 前の member が regime key か socket guard を変える | member の前に復元 | 隔離が復元に頼る。復元の範囲は `REGIME_KEYS` と guard だけ | T1 | PR-a |
| guard の heredoc の `GUARD_TABLE` と、`load` の「table が空なら 98」 | guard の再設置 | table を publish | 読み手は `_restore_regime` だけ (それが消えると dead code) | T1 | PR-a |
| `run` の `cache_dir` (`xdg-cache-%d`、root ごと) | 同じ root の 2 member が cache に書く | 共有の directory | 直列の間だけ無害 | T1 | PR-a |
| `closed_local_port` | proxy の port | bind して番号を取り、close | run の間に他の process がその port を取り得る | T1 | PR-a |
| `run` の「root %s: loader exited %d without a result」 | member が import 中に `os._exit` / segfault | root 全体を 1 行で失う | 同じ root の後の member は走らず無報告 | T1 | PR-a |
| `run` の root loop (直列) | set 全体 | root を順に、member を順に | 単独で 787 s (M1 (a))、下限は合計 | T2 | PR-b |
| bash 部の `trap 'rm -rf …' EXIT` と最後の行 (foreground の `python3 -I … run`) | bash への SIGTERM | EXIT trap が子より先に走る ([C1]) | loader が生きている間に tmp (guard・cache・結果の file) が消える | T1 | PR-b |
| `run` の `subprocess.run` (中断の扱いなし) | Ctrl-C / driver への SIGTERM | 走っている loader だけが止まるか、何も止まらない | まだ走っていない root は無報告。SIGTERM では loader が残り得る | T1 | PR-b |
| `python_suites_fixtures._launch` の例外経路 | pin が scratch driver を止める | group に SIGKILL | 変えない (PR-b plan draft 6.0: loader は scratch driver の group に居るので、この SIGKILL は loader にも届く) | — | — |

---

## §5 Slice plan

### §5.1 表

| # | Slice | Primary module(s) | Slot | Tier | Deps |
|---|---|---|---|---|---|
| 1 | **PR-a — member ごとの interpreter (直列のまま)。** J1・J2 を成立させ、J4 の形と帰属を直列の下で成立させる。`_restore_regime` と guard の table を削除する。plan = [PR-a plan](2026-12-tools-test-parallel-members-pr-a-member-interpreter.md)。Acceptance: その §12 (exit criterion) | `scripts/python-suites.sh`、`scripts/test_python_suites_{driver,regime}.py`、`scripts/test_python_suites_member.py` (NEW)、`scripts/python_suites_fixtures.py` | — | T1 | — |
| 2 | **PR-b — 上限 J の並列、捕獲と解放の順、中断と tmp の所有、予算。** J3・J5・J6 を成立させ、J4 を J > 1 の下で保つ。plan = [PR-b plan](2026-12-tools-test-parallel-members-pr-b-parallel-scheduler.md)。Acceptance: その §12 (exit criterion) | `scripts/python-suites.sh`、`scripts/test_python_suites_sched.py` (NEW、Q15・Q16・Q20)、`scripts/test_python_suites_interrupt.py` (NEW、Q19 の 2 本。PR-b plan draft 4.2 で pin を 2 つの member に割り、draft 6.0 で止める経路の pin を Q19 だけにした。draft 4.11 が 3 行目に置いた job control parity の PR は PM 1658 で閉じ、行ごと外した)、`scripts/test_python_suites_member.py` (Q14・Q17 (c2)・Q21、PR-b plan §6.1)、`scripts/python_suites_fixtures.py`、`.github/workflows/ci.yml` (comment)、A-iii memo (改訂注記) | — | T1 と T2 | 1 |

### §5.2 切り方の根拠

境界は不変条件の軸に沿う。PR-a は **隔離の軸** (member の process が何であり、何の下で始まるか — J1・J2 と、その単位での
報告の形)。PR-b は **時間の軸** (いつ、いくつ同時に走り、どう止まり、いくらかかるか — J3・J5・J6・J8 と、並列の下での J4)。
2 つの軸は観測が別である: PR-a の pin は J を知らず (`PYSUITES_JOBS` は PR-a に存在しない)、PR-b の pin は member の process の
中の regime (J2 の主張) を見ない (在席の file・出力の順・PID と、scheduler と中断に関わる 2 点だけを見る: member の環境に
`PYSUITES_JOBS` が無いこと (PR-b plan Q20) と、member の後始末の時点で tmp が在ること (同 Q19 (2)))。持ち主はどちらも CI/tools lane で、分野の境界をまたがない。

A-iii memo §9 の「分けると script とその唯一の観測が離れる」理由はここでは成り立たない: 各 slice が自分の pin という観測を
持つ。

### §5.3 各 slice の終わりの状態

- **PR-a の後**: 実行単位は member の 1 種類だけ。root ごとの loader は残らない (`load` は member を 1 つしか受け取らず、
  2 つ目を渡す呼び出しは usage の失敗)。`_restore_regime`・`GUARD_TABLE`・「table が空なら 98」は tree に無い。driver は
  member を (root, member) の順に 1 つずつ走らせる。これは **1 つの機構** で、strangler の中間状態ではない: 古い経路と
  新しい経路が共存する時点が無い。この状態はそれだけで landing に値する (隔離が構造で成り立ち、失敗の帰属が member 単位に
  なり、time 行が以後の run の member ごとの時間を log に残す)。時間は縮まない — interpreter の起動が member の数だけ
  増える分、わずかに延び得る (PR-a plan §8 が測って記録する)。
- **PR-b の後**: 同じ単位を上限 J で同時に走らせる scheduler が 1 つ。出力は member ごとに捕獲され (root, member) の順に
  解放される。bash は `exec` で driver に置き換わり、loader は driver の process group に居る。止める signal か例外で終わる driver は走っている loader を止めて reap し、
  その後に tmp を消す (PR-b plan §4.3。tier (3))。local の単独の wall は最長の member の時間に近づく。

### §5.4 終端の単位

PR-a と PR-b は、承認済みの umbrella の下で plan-review を通った per-PR slice = 終端の単位
(`.claude/skills/elidex-plan-review/SKILL.md`「When to invoke」の base case)。どちらも `scripts/python-suites.sh` を触るが、
同じ subsystem を触ること自体は再分割の理由にしない (同じ節)。

### §5.5 PM 1639 の分け方からの調整

PM 1639 の分け方 (PR-a = J1・J2・J4 の block 化・J7、draft 1 の §4.1〜§4.4・§4.6、pin §6.1・Q14・Q17・Q18。PR-b = J3・J5・
J6・J8、§4.5・§4.7・§4.8・§8、Q15・Q16・Q19・Q20) を、中身が求める 4 点で調整した。

1. **出力の捕獲 (member ごとの file に向けて後で解放する) を PR-a から PR-b へ。** 捕獲の存在理由は「J > 1 の下で終わった順を
   報告に出さない」こと (J3 × J4) で、直列では member の出力は捕獲しなくても連続した block になる。捕獲だけを PR-a に入れると、
   PR-a と PR-b の間の状態で、中断された run が走っていた member の途中の出力を失う (今は live で出ている。中断時に途中の block
   を出す経路は J5 = PR-b)。よって PR-a は J4 のうち **形と帰属** (member ごとに 出力 → verdict 行 → time 行、失敗は member を
   名指し) を持ち、PR-b が **捕獲と解放の順** を持つ。loader の stderr が block に入る差 (draft 1 §5 行 4) も PR-b へ移る。
   変異 SM5 (捕獲せずに流す) は PR-b のまま (殺すのは Q16)。
2. **time 行と wall 行は PR-a、jobs 行は PR-b。** time 行は member という単位の属性で、PR-a の run が member ごとの時間を
   記録すれば、PR-b の見積りは M1 (root ごとの interpreter での時間) ではなく PR-a の後の実測から置ける。
3. **J8 (予算) と J7 (header) は両方の PR に掛かる。** ci.yml の規則は「suite の cost を足す PR は同じ PR で `timeout-minutes` を
   再導出する」で、PR-a も pin と変異を足す。header は各 PR が自分の変更の文言を同じ commit で書く (step 4 の文は PR-a の版を
   PR-b が書き足す)。負荷の測定 (R1〜R4) と local の critical path は PR-b だけ。
4. **新しい pin の file を 2 本に。** draft 1 は Q14〜Q20 を 1 本 (`test_python_suites_sched.py`) に置いた。PR-a の pin
   (Q14・Q17・Q18) は scheduler の pin ではないので `scripts/test_python_suites_member.py` (NEW、PR-a) に、PR-b の pin は
   `scripts/test_python_suites_sched.py` (NEW、PR-b) に置く。どちらも既存の pin file (`test_python_suites_driver.py` と `test_python_suites_regime.py`。PM 1639 の時点で 806 行と 853 行、
`278a6d62` で 836 行と 889 行) を 1000 行に近づけない。

加えて、draft 1 に無かった機構が 1 つ入った: F3 ([C1]) が draft 1 §4.7 の前提 (bash が driver を待ってから EXIT trap で tmp を
消す) を崩したので、PR-b は tmp の所有を driver に移す (PR-b plan §4.3)。これは J5 の中で、分け方は変えない。

---

## §6 他の program との面

| 相手 | 面 | 決め方 |
|---|---|---|
| **A-iii memo** (`docs/plans/2026-07-citation-hygiene-Aiii-suite-scheduler.md`、plan of record) | step 4、Environment half、G11 / G14 / P10 の行、pin の file 数 | 各 PR が改訂注記で書き換える (python-pin PR-1 の先例と同じ形)。正準形を別々に決めない — header が SSoT、A-iii memo はその記録 |
| **python-pin program** (`docs/plans/2026-10-python-pin-umbrella.md`、PR-2a `docs/plans/2026-12-python-pin-pr2a-prepush-ratchet-launch.md`、PR-2) | githooks の member (set の一部) とその時間、header の Step 1 の区間、`tools` の timeout の再導出 (PR-2 も再導出する) | header の文面は重ならない (この program は step 4 と regime と bash 部の最後の行、python-pin は Step 1)。timeout の行は後に入る PR が自分の run から足す (raise-only)。**編集する file は重なる**: PR-2 (plan `375369ec`、未 push) の実装と PR-a は、`scripts/test_python_suites_driver.py`・A-iii memo・`ci.yml` の `tools` の comment を両方が編集する。後に入る側が rebase で文面を合わせる (PR-a plan §13) |
| **ci-lock** (CI/tools lane、plan `78a78c4f`、`tools` に Q / R 群と mutation proof の suite の member 4 本を足す予定。signal・SIGKILL・hold-until-told の子・`start_new_session` を使う) | `tools` の set と時間、ci.yml の `tools` comment。PR-b の process の木の変更 (PR-b plan §5 行 7: loader は自分の session、SIGINT の handler は `default_int_handler`) — `start_new_session` の子は driver の中断の signal を受けないので member が自分で止める (同 §4.3 の限界 (iii) と header の member への契約)。PR-b plan §4.5 の後から足す member の要求 ((a) temp の state dir、(b) 待ちのある member の nextest と同時の run) | どちらが先でも、後の PR が final head で測り直す。process の木と §4.5 の要求は PR-b plan §13 |
| **案 3 / 案 4** (ci-speed の design §6) | `mise.toml` の `tasks.ci`、既定の J | この program は `mise.toml` に触れない。既定の J (= CPU の半分、PR-b plan §4.1) は、今の `tasks.ci` の形 (cargo の task と `tools-test` が同時に走る) の下で PR-b の R2 / R3 が確かめたもの。案 3 / 案 4 が `tasks.ci` の形を変えるなら、その PR が自分の final head で R3 を回し直す (architect r1 の注 (2)) |
| **ADR / docs/design / docs/architecture** | 無い (`git grep -l -i 'python-suites\|tools-test' -- docs/design docs/architecture` は 0 件、2026-12-07。対照: 同じ式を `-- scripts .github` に向けると hit する) | — |

---

## §7 順序

PR-a → PR-b。未着地の前提は無い (base は origin/main `7936eafd`)。PR-b の後続に置いていた job control parity の PR (PM 1654・PM 1655) は PM 1658 で閉じた (job control は止め方の要求に無い)。python-pin PR-2a / PR-2 との前後は自由で、後に入る側が §6 の
とおり測り直す。`dependency-order.md` (architect の state) への記入は architect の構造 review が決める — この program は
engine の component を持たないので、技術的な依存は「python-pin PR-1 (着地済み) の後」だけ。

---

## §8 Defer slots

| Slot | Why deferred | Trigger | Re-eval |
|---|---|---|---|
| `#11-tools-test-admission-floor` | J 並列の後、`tools` job の member の wall の下限は最長の member で、admission (`.claude/tools/githooks/test_githooks_admission.py` の `H12_ROWS`) がその候補。割るのは githooks の member の PR (PR-b plan §12 の 8)。slot の文面は PR-b plan §11 | 測定した `tools` job の run で、admission の time 行が最長で、run の wall がその 1.2 倍以下 | 2027-03-31 |
| — | 上の 1 件のほかに 0 件。draft 4.11 が置いた job control parity の slot は登録されないまま PM 1658 で閉じた (PR-b plan §11)。PR-b plan §4.3 の限界 (driver だけへの SIGKILL、supervisor の kill より長い後始末、自分の session に移った子など) は範囲の明示で slot にしない (PM 1662: tier (3) の穴は 1 行の限界として書き、困った時に直す) | — | — |

---

## §9 Open questions

draft 1 の Q1 (1 PR か分割か) と Q2 (R3 の幅) は削除した — PM 1639 と PM 1640 が答えた (§0)。

**PM への問い**: 0 件。

**事実の確認**: 残りは 0 件。番号に欠番がある (FQ2 は designer が grep で答えた、PR-a plan §4.1)。

- **FQ1 (閉じた、2026-12-07、driver)**: 読み残しの 2 本も、固定の path への書き込みと固定の port は 0 件だった。
  - `test_refresh.py` が書くのは `tempfile.TemporaryDirectory()` の下だけ。
  - `test_inventory_diff.py` は純粋関数 (`_webref.diff.diff_inventories`、`_webref.inventory._tc39_ref_id`) を呼ぶだけ。
  - 対照: 同じ検索式が `test_refresh.py` の `tempfile` と `write_text` に当たる。
  - これで F1 の結論は 20 member の全体について成り立つ → PR-b plan §4.5。記録: `/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/ci-speed/an2-fq1-fq3-2026-12-07.md`
- **FQ3 (閉じた、同日、driver)**: scratch の set の最大は 7 member。`test_python_suites_regime.py` の G7 が、plant 6 本と `c/test_count.py` を使う。
  - 方法: pin と fixtures の dict literal を AST で走査した。member を含む literal は 40 個で、動的に足される key は `helper.py` (member ではない) だけ。
  - draft 1 の値は正しかった → PR-b plan §4.4。記録: 同じ file。

**scout が 2026-12-07 に答えたもの** (どこに畳んだか): F1 (固定の path への書き込みは 0 件、port は `bind((host, 0))`、読むだけの
machine 状態への依存が 2 つ) → PR-b plan §4.5。F2 (前の member の process 内の状態に依る member は、読んだ範囲で 0 件) →
PR-a plan §5 行 8 と §12。F3 → §0.5 [C1]、PR-b plan §4.3。

---

## §10 Landing steps (umbrella-level) と provenance

1. この umbrella と 2 本の per-PR plan を PM に出す (path と head) → architect の構造 review → PASS と PM の go。
2. PR-a plan の `/elidex-plan-review` → 実装 → PR-a の landing (PR-a plan §12・§13)。
3. PR-b plan の見積り (§8.1) を PR-a の run の time 行で置き直し、`/elidex-plan-review` → 実装 → PR-b の landing。
4. PR-b の landing を PM に報告する: J の既定、`PYSUITES_JOBS`、測定の数字。

**Provenance.**

- 出発点: ci-speed の design (`design-2026-12-05.md` §3.5 / §3.6 / §6 の案 2)、M1 (`m1-results-2026-12-07.md`、PM 1636)、方向
  (`an2-direction-2026-12-07.md`、案 (B))。
- Draft 1 (2026-12-07、`d93bdec7`): 1 本の memo。§4 の決定、pin Q14〜Q20、変異 SM1〜SM12、§8 の測定手順。
- Draft 2 (2026-12-07): PM 1639 で umbrella + PR-a + PR-b に分けた。draft 1 の file は削除した (3 本のどれかに名前を継がせると、
  接尾辞の無い名前が「program 全体」と「その 1 片」のどちらを指すか曖昧になる)。PM 1640 の条件を PR-b plan §8.2 に書いた。
  scout の F1〜F3 を畳んだ。F3 で draft 1 §4.7 の前提が崩れたので tmp の所有を driver に移した。draft 1 §4.2 の「bind 済みの
  port への connect は拒否される」は macOS で成り立たないと測って直した ([C4])。分け方の調整 4 点 (§5.5)。
- Draft 2 の改訂 (2026-12-07、PR-a の `/elidex-plan-review` の Fix decision F1・F5): [C4] を「connect は成功しない」の主張と
  測定の行列・Linux の出典に書き直した (§0.5。draft 2 の「`SO_REUSEADDR` 付きでも bind できない」は macOS の wildcard の bind で
  成り立たない)。§2 の前提 2 と §6 の python-pin の行 (編集する file の重なり) を合わせた。
- 2026-12-08 の改訂 (PR-b plan draft 5.0、plan delta 11。user の決定 PM 1658 (2)・PM 1660 = 要求の変更): J5 を「止まった run は子孫を
  残さない」に置き直した (§2)。job control parity の slice (§5.1 の 3 行目)、その順 (§7)、その slot (§8) を外した — PM 1658 が閉じた。
  種の memo `2026-12-tools-test-job-control-parity.md` は削除した。
- 2026-12-09 の改訂 (PR-b plan draft 6.0、plan delta 12。user の決定 PM 1662・PM 1663 = test / CI の道具の 3 段): 止める経路は tier (3) で
  案 (ii) (loader は driver の group、loader は SIGTERM で後始末、driver は自分の終わり方で loader を PID で止める)。J5 (§2)、[C6] の行 (§0.5)、
  `_launch` の行 (§4)、§5.1 の 2 行目、§5.3、§8 の行を合わせた。tier (1) の不変条件 (J1〜J4・J6〜J8) は変えていない。
