# tools-test: job control parity — 種 (未 plan-review、受け側 slot `#11-tools-test-job-control-parity` の種)

## §0 Status

**未 plan-review。受け側 slot `#11-tools-test-job-control-parity` の種。** 完全な plan の形ではない (spec coverage の表 — plan の §3 — が
無いので `/elidex-plan-review` の preflight は通らない。plan にする時に足す)。この memo は、tools-test PR-b の plan
([PR-b plan](2026-12-tools-test-parallel-members-pr-b-parallel-scheduler.md)、以下「PR-b plan」) の draft 4.10 から、PR-b の外に
出した job control の部分を切り出して置いたもの。

**Lane**: CI/tools。**Program**: tools-test の member 並列 ([umbrella](2026-12-tools-test-parallel-members-umbrella.md) §5.1 の
3 行目)。**順**: PR-b の着地の後、githooks のテスト費用の提案の P1 (PM 1649) より先。**Re-eval-date**: 2026-12-22。**Edge-dense**: 実装前の
`/elidex-plan-review` 必須 (signal の block × job control × 端末の access control × orphaned の group × 再開の読み)。

**決定の出どころ**: PM 1650 (2) (job control の停止を限界にせず直す)、PM 1651 (signal の機構は 1 つ: block して `attend` で読む)、
PM 1652 (`stty tostop` の下の背景の driver を述語で止める、form P)、PM 1653 (止める signal が先、書く fd だけを読む、SIGCONT の
読み、pin の時間と member の分け方)、PM 1654 (user の答え = 案 Y: これらの決定を覆さず、置き場を PR-b からこの後続の PR に移す)、
PM 1655 (この種の memo と umbrella の行)。

**欠陥 (PR-b が限界として書いたもの)**: PR-b の後の driver (`scripts/python_suites_driver.py`) は止める signal 4 つだけを block して
`attend` で読み、SIGTSTP・SIGTTIN・SIGTTOU には応じない。各 loader は自分の session にいるので、端末の Ctrl-Z と背景の job への
SIGTTIN・SIGTTOU は driver の group にだけ届き、driver だけが止まって loader は走り続ける。`stty tostop` の下でも止まるのは driver
だけで、driver が止まっていた時間は猶予に数えられる。PR-a の後は bash・driver・loader が 1 つの group で一緒に止まっていたので、
PR-a に無かった後退。場所: `scripts/python-suites.sh` の header の INTERRUPTION の THE STATED LIMIT の、この slot を名指す文
(PR-b plan §4.3 の限界 (v))。

**届けるもの**: (1) job control の停止を `attend` の同じ機構に載せる (下の §4)。(2) 背景 + `TOSTOP` の述語、`_pend_tostop`、
保留の SIGCONT の読み、静止点 S1・S2 (§4)。(3) 開いている指摘 (§1) の処置。(4) pin Q28・Q31・Q32 と変異 SM29・SM30・SM31・SM33・
SM34・SM40・SM41・SM43・SM44・SM45・SM46 (番号はそのまま使う。PR-b はこの番号をほかの変異に使っていない)、pin の member
`scripts/test_python_suites_jobcontrol.py` (§5)。(5) header の限界の文を外し、PR-b plan §5 の行 6c の振る舞いを PR-a の後と同じにする。

**読み方**: §4 以降の引用は PR-b plan draft 4.10 の文面そのままで、文中の節番号 (§4.3、§6.2、§12 の 16 など) と「この memo」は
PR-b plan draft 4.10 を指す。PR-b plan の draft 4.11 が変えた前提は §2 に並べた — plan にする時は §2 を先に当てる。

---

## §1 開いている指摘 (未処理)

draft 4.10 の review が job control の部分に挙げ、PR-b では直さなかったもの。文面と修正の形は PM の記録が正。

- **IMP-1 — caller が SIGTTOU を block して driver を起動した時**: `_pend_tostop` の条件に「SIGTTOU ∉ 継いだ mask
  (`INHERITED_MASK`)」を足す 1 条件の修正。SIGTTOU を block して起動された process の背景の書き込みを端末は止めないので、driver が
  自分で止まるのは PR-a の後に無かった停止になる (無視を継いだ SIGTTOU には draft 4.10 の follow-up が同じ理由で条件を足した)。
- **MIN-3 — IMP-B を守る pin**: 「述語が読むのは、その `attend` の後に driver が書く fd だけ」を、fd ごとの印の pin で守る (draft 4.10
  は Q31 が述語そのものを fd ごとに見て、どの `attend` がどの fd を渡すかは §12 の 16 の tree の確かめだけだった)。
- **MIN-4 — S2 の後の例外の traceback**: S2 の後に起きた例外の traceback の書き込みが S2 (stderr の述語の読み) を通るか。
- **IMP-2 — signal を送る前の即時の SIGKILL と、記録の後に起動された loader**: Q28 (iii)・Q32 の tree は `release-c` の後に `d`・`e` を
  起動するので、pin が pid の file を記録した後に起動された loader がある。signal を送る前に red が決まった run の即時の SIGKILL
  (PR-b plan §4.4) の時点で、その loader は記録に無い。止める経路の tree には枠を空ける印が無いので、PR-b には当たらない。

## §2 PR-b plan draft 4.11 が変えた前提 (plan にする時に当てる)

- **`HELD`**: PR-b の後の tree では `HELD` = `STOP_SIGNALS` のうち無視を継いでいないもの。この PR が `JOB_SIGNALS` (無視を継いだ
  ものは除く) と SIGCONT (除かない) を足し、`JOB_HELD` を導く。
- **`attend`**: PR-b の後の tree では `attend()` は引数も返り値も無く、呼ぶ所は 2 つ (L1・L2)。この PR が `fds`、返り値 (止まって
  いた時間)、`_settle`・`_pend_tostop`、静止点 S1・S2 を足す。猶予の loop は `deadline += attend(loaders, fds)` の形になる。
- **scene の builder の置き場**: PR-b の後の tree では `q19_scene`・`q22_scene` は `scripts/test_python_suites_interrupt.py` の中に
  ある (使う member が 1 本)。この PR で 2 本目の使い手 (`jobcontrol`) が現れるので、builder を helper module に出すかをこの PR の
  plan が決める (draft 4.10 の follow-up の形は `scripts/python_suites_scenes.py`。下の §5 の引用)。
- **Q19 の scene の起動の形**: PR-b の後の tree では `_launch` の既定 (新しい session)。この PR が Q28 のために
  `process_group=0` の形を足す (下の §4 の中の §4.4 の引用)。launcher が SIG_DFL に戻す signal も止める 4 つだけになっている。
- **Q29・SM38**: PR-b に残り、interrupt の member の経路 (i) にある (mask の期待値は「4 つの止める signal が無い」)。この PR は
  SM38 の red の内容と Q29 の「止める signal が無い」集合を「`HELD` の 8 つが無い」に広げる (Q29 の assert、mask は `{SIGUSR1}` ちょうど、は変えない)。
- **`_launch` の中断経路**: PR-b の後の tree では SIGINT → 待ち → SIGKILL。この PR が SIGCONT を足す。
- **限界の番号**: PR-b plan §4.3 の限界 (iv) は欠番、job control の限界は (v)。この PR が (v) を外す。
- **猶予の打ち切り (draft 4.12、PM 1657)**: 猶予を打ち切るのは取った止める signal の数が 2 以上になった時 (絶対の数。猶予に入った時の数との比較ではない。pin は Q33、変異 SM47・SM48)。この PR が `attend` の返り値 (止まっていた時間) を猶予の deadline に足す時も、この条件は変えない。
- **`_launch` の KeyboardInterrupt の経路 (draft 4.12)**: PR-b plan の `_launch` は自分への `KeyboardInterrupt` で `proc.send_signal` により scratch の driver の PID に SIGTERM を送り、待たない (SIGINT → 待ち → SIGKILL ではない)。上の「`_launch` の中断経路」の記述はこの形に置き換えて当てる。
- **時間**: PR-b plan §8.1 の draft 4.11 の見込み (Linux の J = 2 で約 235 s、23 本) に、下の §8 の jobcontrol の列 (約 42 s) を足す
  形で置き直す。

---

## §4 機構 — PR-b plan draft 4.10 からの切り出し

### §4.3 の「signal の機構は 1 つ」(8 つの signal の形)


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

### §4.3 の probe (E1)〜(E7)・(G1)〜(G8)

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

### §4.3 の設定の文 1a (8 つの形) と「SIGCONT は除かない」

  - 1a. `HELD = frozenset(s for s in (*STOP_SIGNALS, *JOB_SIGNALS) if signal.getsignal(s) is not signal.SIG_IGN) | {signal.SIGCONT}` —
     module の最初 (`signal`・`sys` 以外の import より前。2 つの定数の定義の直後)。**先に disposition を読む**: 止める signal 4 つと
     停止 signal 3 つのうち、起動時に SIG_IGN を継いでいないものだけを集め、SIGCONT は disposition に依らず入れる (下の「SIGCONT は
     除かない」)。`HELD` は 1 度だけ計算し、以後変えない。driver の側で `signal.getsignal` を呼ぶのはこの 1 文だけ。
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

### §4.3 の `attend` (3・4、書く fd の表、S1・S2 を含む)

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

### §4.3 の「job control の停止」の bullet の全体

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

### §4.3 の IMP の類の表の (f)・(g) と「無くならないもの」の 2 項

  | (f) `stty tostop` の下の handler の書き込みと `write` の再試行の繰り返し (PEP 475) | SIGTTOU が handler に届き、CPython が同じ `write` を再試行する | **無くなる** | handler が無く、SIGTTOU を block した process の書き込みを kernel は signal なしで通す。**代わりに義務が 1 つ増える**: kernel が止めない背景の書き込みを、driver が、これから書く fd の述語を読んで自分で止め、再開を保留の SIGCONT で読む (draft 4.9・draft 4.10、上の「端末への書き込み」。残りは限界 (iv)) |
  | (g) 猶予の締め切りのずらしと loop の読みの競合 | ずらすのは handler、読むのは loop | **無くなる** | 足すのも読むのも猶予の loop の続きの文 (`deadline += attend(loaders, fds)`) |

  - **`stty tostop`**: 述語が覆わない 3 つ (1 周の窓、止める signal が終わらせる run の報告、orphaned の group) — 限界 (iv)。
  - **Linux で probe していない kernel の規則** (macOS は draft 4.9 の probe (E1)〜(E7) と draft 4.10 の (G1)〜(G7) で確かめた): 保留の
    停止 signal の unblock での停止、SIGTTOU を block した背景の書き込み、述語の読みが signal を生まないこと、同時に unblock した 2 つの
    保留の届く順、block した SIGCONT が再開の後と走っている時に保留に残ること、停止 signal の生成が保留の SIGCONT を捨てること、
    保留の SIGCONT の unblock が何も起こさないこと、orphaned の group で自分に送った SIGTTOU が止めずに消えること、block した SIG_IGN の
    SIGCONT が保留になること ((G5)。止める signal・停止 signal の (A3) には設計は依らない — 無視を継いだものは block しない) (§12 の 19 が実装の最初に確かめる。成り立たない platform があれば機構を
    混ぜずに plan に戻る)。

### §4.3 の限界 (iv)

- (iv) **`stty tostop` の残り (draft 4.9 で狭め、draft 4.10 で置き直した)**: これから書く fd が
  背景 + `TOSTOP` の端末である driver は、書く前に自分で止まり、背景のまま再開されればもう 1 度止まる (上の「端末への書き込み」)。
  それでも止まらずに端末に出るのは次の 3 つだけ: 述語を読んでから次の `attend` までの 1 周の出力 ((β) の窓)、止める signal が
  終わらせる run の報告 (止める signal を取ったか保留にある時、driver は述語で止まらない。(ε)、PM 1653 (a))、driver の group が
  orphaned の時の出力 (止める shell が居ない。PR-a の後は `EIO`)。loader は端末に書かない (出力は file に捕獲される) ので、出るのは
  driver の報告だけ。draft 4.9 の残りの 1 つ「同じ背景の区間で 1 度止まって `bg` で再開した後の出力」((δ)) は、SIGCONT の読みで
  無くなった。draft 4.8 は「背景の出力はすべて止まらずに出る」を限界にしていた。起動の窓は限界ではない (上の
  「起動の窓」で構造的に閉じた)。

### header の INTERRUPTION の job control の文 (draft 4.10 の案文の後半)

```text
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

### §4.3.1 の SIGSTOP・SIGCONT

- **SIGSTOP と SIGCONT も同じ集合に (draft 4.6、PM 1650 (2))**: job control の停止の転送 (§4.3) は止める手順と同じ集合 — reap して
  いない loader の group すべて (終わった loader の group を含む) — に `_signal_group` で送る。最後の reap の後は送らない (ID が
  空くため)。送るのは `attend` の中だけで、`attend` は reap の間に呼ばれないので (§4.3、draft 4.8)、`waitpid` が返ってから集合から外すまでの PID にも送らない。終わった loader が group に残した子 (Q26 の形) も止まり、再開する。

### §4.4 の `_launch` の中断経路の SIGCONT、Q19 の scene の起動の形 (`process_group=0`)、Q32 の新しい session

- **`_launch` の中断経路**: 今は例外で scratch driver の group に SIGKILL を送る。この PR の後は scratch driver の loader が
  別の session にいるので、SIGKILL では loader が残る。よって `_launch` は SIGINT → SIGCONT → 待ち (driver の猶予 + 余裕) →
  SIGKILL の順にする (§4.3 と同じ順)。SIGCONT は、Q28 の stage (§6.2) で止まっている scratch driver が SIGINT を受けて止める手順に
  入れるようにするためで、止まっていない driver には何も起こさない (draft 4.6。draft 4.10 の driver は保留の SIGCONT を読んで状態を
  戻すが、SIGINT が先に保留にあるので述語では止まらない、§4.3 の「止める signal が先」)。G9 の accounting (全 launch が `_launch` を
  通る) は変えない。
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

### §5 の行 6c (draft 4.10 の After)

| # | Input | PR-a の後 | After |
|---|---|---|---|
| 6c | 端末の Ctrl-Z (SIGTSTP)、背景の job の端末の読み (SIGTTIN)・`stty tostop` の下の書き (SIGTTOU) と `fg` / `bg` | group (bash・driver・loader) が一緒に止まり、一緒に再開する | driver が loader の group すべてを SIGSTOP で止めてから同じ signal で自分も止まり、再開で SIGCONT を送る。猶予は止まっていた時間を数えない (PM 1650)。応じるのは loop の次の 1 周 (50 ms 以内)。driver 自身の `stty tostop` の下の書きは SIGTTOU を生まないので、driver が背景 + `TOSTOP` を `attend` で読み、これから書く fd が背景 + `TOSTOP` の端末なら、書く前に自分の group ごと止まり、背景のまま再開されるたびにもう 1 度止まる (書く時より前に止まる。止める signal が終わらせる run の報告は止まらずに出る。残りは §4.3 の限界 (iv)。draft 4.9・draft 4.10、PM 1652・PM 1653) |

---

## §5 pin と変異 — PR-b plan draft 4.10 からの切り出し

### §6 の job control の member と seam、§4.6 の scenes

- **`scripts/test_python_suites_jobcontrol.py` (NEW、job control。draft 4.10)**: job control の停止と再開、loader の mask、背景 +
  `TOSTOP` の述語とその応じ方、再開の読み、orphaned の group — Q28・Q29・Q31・Q32 と、それを殺す変異 SM29・SM30・SM31・SM33・SM34・
  SM38・SM40・SM41・SM43・SM44・SM45・SM46。**自分の経路 (i)・(ii)・(iii) の run を持つ**: `scripts/python_suites_scenes.py` の `q19_scene` (§4.6) を stage 付きで
  呼ぶ (interrupt の run を借りない)。Q32 は自分の run を 1 つ、Q31 は driver を走らせない scene を 1 つ持つ。この file は SIGQUIT を
  送らない。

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

### §6.2 の Q28・Q31・Q32 (Q29 は PR-b に残った。draft 4.10 の行を期待値の広げ先として並べる)

| Pin | 性質 (§2) | 形 (control 付き) |
|---|---|---|
| **Q28** (jobcontrol) | J5: job control の停止で loader の group も止まり、再開で動く (PM 1650 (2))。背景 + `TOSTOP` では書く前に止まり、再開のたびに止まり、止める signal が先 (PM 1652、PM 1653) | job control の member は自分の scratch run を 3 つ持つ (draft 4.10、PM 1653 (5)): `scripts/python_suites_scenes.py` の `q19_scene` を経路 (i)・(ii)・(iii) で stage 付きで呼ぶ (interrupt の run は借りない。Q19 (1)〜(4) の assert は builder の中にあり、この run にも当たる — SM30・SM43 はそれで red になる)。scratch の `b`・`c`、`a` の残した子 (Q26)、経路 (ii) の SIGINT を無視する子は、来ない印を待つ間に印 `tick` も見て、見たら最初の 1 回だけ `ran-<名前>` を書く (§6 の書き方)。**(i) 走っている間、SIGTSTP** (経路 (i)、pid の file ができ Q22 (1) を見た後、SIGINT の前): pin は scratch driver の group に SIGTSTP (端末の Ctrl-Z の形) → driver が止まるのを cap まで待つ (pin は親なので `waitid(P_PID, driver, WSTOPPED \| WEXITED \| WNOHANG \| WNOWAIT)`。止まらずに終わったら red) → `tick` を書く → `b`・`c`・`a` の子の 3 つ (`b` の普通の子は待たない: それは `b` と同じ group にいて、`b` の `T` が同じ `killpg` の結果を示し、group でなく PID に送る形は `a` の子 (終わった loader の group で loader でない process) が既に殺すので、足しても殺す変異が増えない。実装前の曖昧点 4) の state が全部 `T` (`ps -o stat=`) になるか、どれかの `ran-*` ができるかを cap まで待ち、`ran-*` なら red (driver が止まっている間に loader が走った。driver が止まるのは応じ方の unblock の中で、その前に SIGSTOP を送り終えているので (§4.3)、`tick` は 3 つに SIGSTOP が保留された後に書かれ、正しい driver ではどれも `tick` を見る前に止まる) → **経路 (i) の SIGINT を止まっている driver の group に送り、続けて SIGCONT** (bash の `kill %1` の形。draft 4.9、MIN-4: draft 4.8 は SIGCONT → SIGINT の順)。SIGINT は止まっている driver の保留になり、再開した driver は応じ方を終えてから次の `attend` でそれを取って止める手順に入る (§4.3 の「止まっている間の止める signal」)。再開の性質はその後の Q19 (3) が示す (止まったままの `b` には SIGINT の handler が走らず、印が無い)。応じ方で `JOB_SIGNALS` ではなく `HELD` のすべてを unblock する driver (SM43) は、再開の時に保留の SIGINT の既定の動作で死に、止める手順を走らせないので、Q19 (2) で red (status は −2 のままで (1) は通る)。**(ii) 猶予の間、SIGTTOU** (経路 (ii)、SIGTERM の後): pin は `b` の `b-sigint` の印 (driver が SIGINT を送った = 猶予が始まった。`b` は SIGINT を無視する子を `wait` するので猶予は 5 s 続く) を cap まで待つ → driver の group に SIGTTOU (背景の job が `stty tostop` の下で端末に書いた時に kernel が送るものと同じ signal を kill で送る。scene に端末は無い) → driver が止まるのを cap まで待つ (止まらずに終わったら red) → `tick` を書く → SIGINT を無視する子の state が `T` になるか、その子の `ran-*` ができるかを cap まで待ち、`ran-*` なら red、その子が居なければ即座に red (driver が止まったのは SIGKILL の後 = 猶予の中で応じていない) → SIGCONT → 経路 (ii) の残り (猶予の後の SIGKILL)。この stage は、止める signal を取った後でも外から来た停止 signal には応じること (§4.3 の「止める signal が先」が止めるのは `_pend_tostop` だけ) も示す。(i)・(ii) の 2 つの stage は集合の 2 つの要素 (SIGTSTP・SIGTTOU) を送るので、集合を読まない driver も SIGTSTP だけを扱う driver も殺される (SIGTTIN は §6.3 の「SM にしないもの」)。(ii) は §6 の既知の例外に依る。**(iii) 背景 + `TOSTOP`: 書く前に止まる・再開のたびに止まる・止める signal が先** (経路 (iii)。draft 4.9 の stage を draft 4.10 で SIGHUP に依らない形に作り直した、IMP-A・PM 1653): scene は scratch の driver の写しの述語の関数 `_background_tostop` (§4.3) の本体を「印 `tostop-mark` の file が在れば真」(fd に依らない) に置き換える (fault injection。find は関数の本体で、tree にちょうど 1 回現れることを assert する。SM の表には載せない。scene に端末は無い — 本物の述語は Q31 が見る)。**tree は 6 member** (builder の引数): `a`・`b` は Q19 と同じ。`c` は印 `release-c` を見たら緑で終わる (無い間は Q19 の `c` と同じに待つ)。`d` は開始の印 `d-started` を書いてすぐ緑で終わる。`e` は開始の印 `e-started` を書き、Q19 の `c` と同じに来ない印を待つ。`f` は緑。`PYSUITES_JOBS=2` なので、`d` は `c` が終わった後に、`e` は `d` が終わった後にしか始まらない。pid の file ができ Q22 (1) を見た後、5 段: **(s1)** pin は `tostop-mark` を置き、**その後に** `release-c` を置く (§6 の書き方) → 「driver が止まる」か「`e-started` ができる」かを cap まで待つ。`e-started` が先なら red (`(t1) the loop went round without stopping`: driver は述語を読まずに loop を回した)。**正しい driver では停止が必ず先**: `d` の起動は `release-c` より後 = 印より後で、`e` の起動の前には `d` の起動より後の `attend` が 1 回ある (§4.3 の「1 周の形」)。印より後の最初の `attend` で driver は止まるので、`e` は再開の後にしか始まらない。時刻に依らない。止まったら、止めた signal が SIGTTOU であること (`waitid` の `si_status`。driver が自分で保留にした signal) を assert → `tick` を書く → `b` と `a` の子が `T` になるか `ran-*` ができるかを cap まで待ち、`ran-*` なら red (`c`・`d` は印と停止のどちらが先かで生死が分かれるので見ない)。**(s2)** **印を置いたまま** driver の group に SIGCONT → 「driver がもう 1 度止まる」か「`e-started` ができる」かを cap まで待つ。`e-started` が先なら red (`(t2) driver ran on in the background after it was continued`: 再開の SIGCONT で状態が戻っていない)。正しい driver は応じ方の 4 で保留の SIGCONT を読んで状態を戻し、loader を再開せずにもう 1 度 SIGTTOU で止まる (draft 4.9 の (t2) の期待値の逆、PM 1653)。**(s3)** 印を消して SIGCONT → `e-started` を cap まで待つ (run の形を決める: `a`・`c`・`d` は終わり、`b` と `e` が枠を持ち、`f` は始まらない)。**(s4)** 印を置き直す → driver が止まるのを cap まで待つ (新しい背景の区間。SIGTTOU を assert)。**(s5)** **止まっている driver に経路 (iii) の SIGHUP を送り、印を置いたまま SIGCONT** (端末を閉じた時に kernel が送る SIGHUP + SIGCONT、bash の `kill %1` と同じ形) → 「driver が終わる」か「もう 1 度止まる」かを cap まで待つ。止まったら red (`(t3) driver stopped with a stop signal pending`)。正しい driver は応じ方の 4 で止める signal が保留にあるのを見て `_pend_tostop` を呼ばず、loader を再開し、次の `attend` で SIGHUP を取って止める手順に入り、述語が真のまま報告を書いて −1 で死ぬ (§4.3 の「止める signal が先」)。その後は経路 (iii) の残り: Q19 (1) は −1、(2) は `a`・`c`・`d` の `ok`、`b` の 1 行と `interrupted (still running)`、`e` の `interrupted (still running)`、`f` の `interrupted (not started)` (builder は tree の形に合わせて期待する列を受け取る)、(3)・(4)。stage (iii) の停止の待ちは `waitid(P_PID, driver, WSTOPPED \| WNOHANG)` (`WEXITED` も `WNOWAIT` も付けない: 停止の報告だけを受け取り、子は reap しない。受け取った停止は 2 度報告されないので、次の報告は新しい停止、probe (G7))。driver の終わりは別の `waitid(P_PID, driver, WEXITED \| WNOHANG \| WNOWAIT)` で見る (reap は `_launch`)。(s1)〜(s4) で driver が止まらずに終わったら red。callback は red で抜ける時も `finally` で印を消す (`_launch` の中断経路が再開した変異の driver がもう 1 度止まらないように)。event と順だけで、経過時間は assert しない。draft 4.9 の形 (印の後に SIGHUP を送り、「止まる」と「`b` の印」のどちらが先かを見る) は取れない: draft 4.10 の正しい driver は、止める signal が保留にあれば述語で止まらない |
| **Q29** (jobcontrol) | J5: loader は driver が継いだ mask で走る (draft 4.8、§4.3 の「loader の mask」) | 新しい scratch run を足さず、job control の member の経路 (i) の run に assert を 1 つ足す。経路 (i) の launcher は mask を `SIG_SETMASK` で `{SIGUSR1}` ちょうどにして scratch driver を起動する (§4.4、draft 4.9、MIN-5)。`b` と `c` は pid の file に自分の mask (`sorted(signal.pthread_sigmask(signal.SIG_BLOCK, []))`) も書く。pin は `_launch` の callback の中で、signal を 1 つも送る前に、`b` と `c` の mask が SIGUSR1 ちょうどであることを assert する: 8 つのどれも無い = driver の block が loader に継がれていない (SIGCONT を含む。draft 4.10)。SIGUSR1 が在る = 「空にする」ではなく「driver が継いだ mask に戻す」。外れた時の message は印 `(m1) loader mask is` で始める。SM38 (`_restore_mask` を渡さずに loader を起動する) は mask に 8 つが入るので red (経路 (i) の launcher は 8 つを SIG_DFL に戻すので `HELD` は 8 つすべてで、draft 4.10 の follow-up でも期待値は変わらない)。event だけで、経過時間は見ない |
| **Q31** (jobcontrol) | J5: 述語は、渡された fd が「背景かつ `TOSTOP`」の端末の時だけ真で、読んでも signal を生まない (draft 4.9、PM 1652。draft 4.10 で fd ごとの形、PM 1653。§4.3 の「端末への書き込み」) | scratch run は足さない (driver を走らせない)。pin は小さい helper の process を 1 つ起動する (`start_new_session` で session の leader にする)。helper は pty を 1 組開いて slave を自分の制御端末にし (`TIOCSCTTY`)、子を 1 つ fork して別の process group に置く (同時に 2 process、probe (E5) と同じ形)。子は 3 つの停止 signal を block し、scene の scratch repository の driver の写しを module として load して (mode が `run` でないので設定の 2 文は走らない)、**述語 `_background_tostop(fd)` を fd を渡して直接呼ぶ** (draft 4.10、MIN-4: 述語は fd を引数に取るので、pin は driver の stdout・stderr を差し替えずに slave の fd を渡せる)。helper は前景の group (`tcsetpgrp`) と `TOSTOP` (`tcsetattr`) を切り替え (自分の SIGTTOU は SIG_IGN)、子は結果と、その時の自分の保留の集合を pipe で返す。assert: slave の fd について {背景, 前景} × {`TOSTOP` あり, なし} の 4 通りで述語が真なのは「背景かつあり」だけ、4 回とも保留が空 (読みは signal を生まない)。**fd ごと (IMP-B)**: 「背景かつあり」の状態のまま、pipe の fd と、`/dev/null` を開いた fd に対しては偽 (`os.tcgetpgrp` の `OSError` で偽になり、例外が抜けない) — 同じ時刻に slave の fd は真なので、述語が見ているのは渡された fd であって process の制御端末ではない。外れた時の message は印 `(p1) predicate is` で始める。子は最後まで止まらない (helper は子の終了を待って結果を読むだけ)。SM44 (述語から `TOSTOP` の条件を落とす) は「背景・なし」が真になり red。**pty が無ければ red (draft 4.10、MIN-3)**: `pty.openpty()` か `TIOCSCTTY` が `OSError` の時、pin はその error を理由に名指して fail する (`skipTest` しない)。この suite では skip は red (driver は `addSkip` を red と数える、PR-a plan) なので、draft 4.9 の「理由を書いて skip」は pty の無い環境で理由の見えにくい red になるだけだった。pty の無い環境でこの pin は緑にならない — macOS と `ubuntu-24.04` の runner で pty が使えることは §12 の 19 が実装の最初に確かめる。event だけで、経過時間は見ない。**主張の範囲**: Q31 は本物の述語を、Q28 (iii) は述語を差し替えた driver の応じ方を見る。どの `attend` がどの fd を渡すか (§4.3 の「書く fd」の表) は pin せず、§12 の 16 が tree で確かめる。本物の端末の下で本物の述語が driver を止めることの end-to-end は pin せず、実装の時に 1 度手で確かめて PR に記録する (§12 の 19) |
| **Q32** (jobcontrol) | J5: 再開が来ない group (orphaned) では、driver が自分に SIGTTOU を送るのは背景の区間に 1 回 (draft 4.10、§4.3 の「なぜ状態が要るか」) | scratch run を 1 つ足す (Q28 (iii) と同じ 6 member の tree、同じ述語の差し替え、cap は H)。**この scene だけ scratch run を新しい session で起動する** (`_launch` の既定の形、§4.4): scratch driver の group は orphaned で、kernel は driver への停止を捨てる (probe (G6))。差し替えをもう 1 つ当てる: `_pend_tostop` の 1 文 `os.killpg(os.getpgrp(), signal.SIGTTOU)` の**直前**に、file `sent` に 1 行足す 1 文 (fault injection。find はその 1 文で、tree にちょうど 1 回、§4.3 の「tree の形」。SM の表には載せない)。pid の file ができた後: pin は `tostop-mark` を置く → `sent` に 1 行できるのを cap まで待つ (driver は述語を読んで自分に送った。group が orphaned なので止まらない) → `release-c` を置く → `e-started` を cap まで待つ (`d` の起動は `release-c` より後 = 最初の送信より後で、`e` の起動の前に `attend` がもう 1 回ある、§4.3 の「1 周の形」) → `sent` が **1 行ちょうど**であることを assert (外れた時の message は印 `(t4) the driver sent itself SIGTTOU again with no continue` で始める) → driver に停止の報告が無いこと (`waitid(…, WSTOPPED \| WNOHANG)` が空) → 印を消し、driver の PID に SIGTERM を送って、status が −15、scene の `TMPDIR` が空であることを見る。SM41 (状態を見ない) は、`e` の起動の前の `attend` でもう 1 度送るので、`e-started` の時点で `sent` は 2 行以上 — `sent` の行は driver 自身が送る文の直前に同期に書くので、時刻に依らない。pin は assert の前に signal を 1 つも送っていないので、SM41 の run は §4.4 の即時の片付けを通る。event だけで、経過時間は見ない |

### §6.3 の 11 個の変異

| Id | 変異 (振る舞い) | 殺す pin | File |
|---|---|---|---|
| SM29 | job control の停止で loader の group に SIGSTOP を送らず、driver だけが止まる | Q28 (i) (経路 (i) の scene、driver が止まっている間に `b`・`c` が `tick` を見て `ran-*` を書く。event で cap は H。`_launch` の中断経路の SIGINT → SIGCONT で driver は止める手順を走らせて終わる) | jobcontrol |
| SM30 | 再開で loader の group に SIGCONT を送らない | Q19 (3) (経路 (i) の scene、Q28 (i) の後。止まったままの `b` は SIGINT を処理できず、猶予の後の SIGKILL で終わるので印が無い。event で cap は H) | jobcontrol |
| SM31 | 止める手順の猶予の loop が `attend` を呼ばない (scheduler の loop だけが呼ぶ。draft 4.8 の形) | Q28 (ii) (経路 (ii) の scene。猶予の間に pin が送った SIGTTOU は保留のまま残り、応じるのは猶予の後の SIGKILL と reap の直後の `attend` (S2、draft 4.9) なので、driver が止まった時に SIGINT を無視する子はもう居ない → Q28 (ii) の「その子が居なければ即座に red」。draft 4.8 の本文の理由 (「段 3 で止まる」) は誤りだった (focused review of `4145d349` の MIN-2): 経路 (ii) は N = SIGTERM なので段 3 は N だけを unblock し、S2 の無い draft 4.8 の形では driver は止まらずに −15 で死んで、Q28 (ii) の「止まらずに終わったら red」で殺された。どちらの形でも Q28 (ii) で red。event で cap は H) | jobcontrol |
| SM33 | SIGSTOP を生きている loader の group にだけ送る (終わった loader の group を飛ばす。SM24 の job control 版) | Q28 (i) (経路 (i) の scene、`a` が残した子が `tick` を見て `ran-a-child` を書く。event で cap は H) | jobcontrol |
| SM34 | job control の停止 signal の集合 `JOB_SIGNALS` から SIGTTOU を外す (draft 4.6、driver の決定。draft 4.8: 外れた SIGTTOU は block されない) | Q28 (ii) (経路 (ii) の scene。SIGTTOU が既定の動作で driver だけを止め、SIGINT を無視する子が `tick` を見て `ran-*` を書く。event で cap は H) | jobcontrol |
| SM40 | `_settle` が述語を読まない (`_pend_tostop(fds)` の呼び出しを `pass` にする。`attend` の 4 と応じ方の 4 が通る 1 か所。draft 4.9、PM 1652。draft 4.10 で置き場が `_settle`) | Q28 (iii) の (s1) (経路 (iii) の scene。印を置いても driver は止まらず、`release-c` の後に loop が回って `e` が始まる。kill の判定は印 `(t1) the loop went round without stopping` を理由の引数で見る。hang ではなく event で、cap は H。signal を送る前の red なので `_launch` は猶予を待たずに SIGKILL する、§4.4) | jobcontrol |
| SM41 | `_pend_tostop` が「この背景の区間で送った」の状態を見ない (述語が真なら毎回 SIGTTOU を送る。draft 4.9) | Q32 (orphaned の group の run。driver は止まらず、再開も来ないので、次の `attend` でもう 1 度送り、`e-started` の時点で `sent` が 2 行以上。kill の判定は印 `(t4) the driver sent itself SIGTTOU again with no continue` を理由の引数で見る。event で cap は H。signal を送る前の red で、即時の SIGKILL。draft 4.9 の殺し方 (Q28 (iii) で「印を置いたままの SIGCONT の後にもう 1 度止まる」を red と見る) は取れない: draft 4.10 の正しい driver は SIGCONT で状態を戻してもう 1 度止まるので、再開のある group では SM41 は正しい driver と同じに振る舞う) | jobcontrol |
| SM43 | job control の応じ方の unblock と block が `JOB_HELD` (draft 4.10 の follow-up。それまでは `JOB_SIGNALS`) ではなく `HELD` のすべてを対象にする (draft 4.9、MIN-4) | Q19 (2) (job control の member の経路 (i) の scene、Q28 (i) の「SIGINT → SIGCONT」の再開。止まっている間に保留になった SIGINT が再開の時に既定の動作で driver を終わらせ、止める手順も報告も走らない。status は −2 で (1) は通り、`interrupted` の行が無い (2) で red。kill の判定は印 `(q2) no interrupted line` を理由の引数で見る。event で cap は H。止まったままの loader は §4.4 の後始末が止める) | jobcontrol |
| SM44 | 述語から `TOSTOP` の条件を落とす (背景なら真。draft 4.9) | Q31 (「背景・`TOSTOP` なし」が真になる。kill の判定は印 `(p1) predicate is` を理由の引数で見る。event) | jobcontrol |
| SM45 | `_settle` が保留の SIGCONT を読んでも状態「この背景の区間で送った」を戻さない (SIGCONT は取る。draft 4.10、PM 1653) | Q28 (iii) の (s2) (経路 (iii) の scene。印を置いたままの SIGCONT の後、driver はもう 1 度止まらずに loader を再開し、loop が回って `e` が始まる = draft 4.9 の (δ) の振る舞い。kill の判定は印 `(t2) driver ran on in the background after it was continued` を理由の引数で見る。event で cap は H。callback が印を消し、`_launch` の中断経路の SIGINT → SIGCONT が止める手順を走らせる) | jobcontrol |
| SM46 | `_settle` が、止める signal を取ったか保留にある時も `_pend_tostop` を呼ぶ (条件を落とす。draft 4.10、IMP-A、PM 1653 (a)) | Q28 (iii) の (s5) (経路 (iii) の scene。SIGHUP が保留のまま再開した driver が、応じ方の 4 でもう 1 度自分に SIGTTOU を送って止まる。kill の判定は印 `(t3) driver stopped with a stop signal pending` を理由の引数で見る。event で cap は H。callback が印を消し、`_launch` の中断経路の SIGINT → SIGCONT で driver は再開して止める手順を走らせる) | jobcontrol |

### §6.3 の「SM にしないもの」の job control の 5 項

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

### §12 の 16 (tree の確かめ、draft 4.10 の形)・19 (kernel の規則と本物の端末の end-to-end)・20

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

## §8 時間 — PR-b plan draft 4.10 の §8.1 の jobcontrol の列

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

---

## §14 Provenance

- 種 (2026-12-08、PM 1654・PM 1655): PR-b plan draft 4.10 の job control の部分を切り出した。PR-b plan の draft 4.11 が同じ commit の
  列で job control を外し、限界 (v) とこの memo を名指した。draft 4.6〜4.10 の経緯 (PM 1650 (2) の転送、PM 1651 の機構、PM 1652 の
  述語、PM 1653 の SIGCONT の読みと「止める signal が先」) は PR-b plan の §14 の Draft 4.6〜4.10 の項が正。
