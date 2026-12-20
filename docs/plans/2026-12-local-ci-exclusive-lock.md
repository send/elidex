# Plan — `#11-local-ci-exclusive-lock`: `mise run ci` を machine 全体の排他 lock 1 本の下で走らせる

## §0 Status / supersedes

- **状態**: per-PR plan。実装は同じ PR に入っている (head 20098003 / 3c0bcdbd)。base `origin/main` fb178156、branch `ci-tools-ci-lock`。`/elidex-plan-review` を通してから実装した (edge-dense: §2)。
- **置き換えるもの**: 同じ path にあった旧 plan (head 38ab18dd、branch `ci-local-exclusive-lock-plan`、534 行、main には未 merge)。PM 994 の review が REVISE (CRIT 2 / IMP 10 / MIN 1 / FP 1、`/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/planreview-38ab18dd.md`)。PM 1681 (a) により、ticket の FIFO queue・evict・status・disk guard を持つ旧設計を捨て、本 plan の形に替える。旧 plan の指摘ごとの扱いは §6。
- **決定済み (PM 1681、PM 1662 / 1665)**: tier (2)、§1 の形、案 3 と prose の規則の削除を同じ PR に入れること、slot を着地で閉じること。本 plan はこれらを再決定しない。
- **改訂 (PM 1682)**: head 3d5c8ca8 の `/elidex-plan-review` の指摘を PM 1682 の決定 (Codex の `ci-step`、R1 の受け先、cut-over、repo の外の pgrep の文) と driver の判断で反映した。旧 §9 の問いは 3 つとも答えが出たので消した (行き先は §7 / §8)。

## §1 Goal と tier

- **Goal**: local の full CI (`mise run ci`) が machine の上で同時に 2 本走らないようにする。重なると起きるのは、待ち、負荷による false red (wall-clock の assertion)、ある run の `ci-sweep` が sibling の artifact を消すこと。
- **Tier (2)** (PM 1662 / 1665 の段): 上の 3 つはどれも engine の不具合を隠さない。よって機構は「動く最も単純な形」にとどめ、test も tier (2) に要るものだけ (§5)。**例外は 1 点**: wrapper が子の失敗を成功として返すと local CI の赤が緑に読まれる。exit status の素通しだけは不具合の見逃しに直結するので、I2 として pin する。
- **形**: 今の `[tasks.ci]` の graph を `ci-run` に改名し (中身は案 3 を除いて不変、`depends_post = ["ci-sweep"]` を含む)、新しい `ci` は固定 path の file に `fcntl.flock` の排他 lock を 1 つ取ってから `mise run ci-run` を走らせる薄い wrapper にする。lock は `mise run ci-run` が終わるまで保たれる。ci-sweep がその中に入るのは、mise が `depends_post` を走らせ、しかも内側の `mise run ci-run` が終わる前に走らせる時だけ — mise 2026.12.3 は check が赤の時に ci-sweep を始めなかった (`mise.toml` の今の comment)。この規則は release ごとに変わり、版の pin は無い。緑の時に lock の中で走ることは E1 (b) で測る (§5.3)。queue・FIFO・evict・status は無い: 待つ順は kernel 任せ、holder が死ねば kernel が外す、hung run は今までどおり PID で止める。
- **Non-goals**: `mise run ci` 以外の入口 (単独の task、bare の `cargo`) の排他 (§8 の residual)。red round の間の `target/` の自動掃除 (facet (ii)、撤回済み)。lock の下での incremental の cache の自動掃除 (PM 1620 が足した facet) も facet (ii) と一緒に撤回 (PM 1681) — 掃除は PM pass の行 3 が担う。global file (`~/.claude/**`、`~/.codex/**`) の変更 — 本 PR は 1 つもしない。Codex lane の再開の前に要る global の `~/.codex/bin/ci-step` の変更は本 PR と別の手順で、user の承認が要る (§7 の 6)。

## §2 Coupled invariants

- **I1 排他と寿命**: lock を持つのは wrapper の process だけで、その寿命 = 子 (`mise run ci-run`) の寿命を包む。lock の fd は子孫に継承されない。
- **I2 protected path**: `ci` が緑 ⇒ `ci` → wrapper → `ci-run` → `tools-test` → `scripts/python-suites.sh` が無条件に走って通った。wrapper の exit 0 ⇔ 子が走って exit 0。
- **I3 到達**: machine 上のどの clone・worktree・agent (Claude / Codex) も同じ 1 つの lock file に行き着く。lane の host (Darwin、`fcntl` がある) で行き着けない時は走らせない (fail closed)。`fcntl` の無い host (Windows の Git Bash の contributor) は設計どおり lock 無しで走る (§4.2 の 2)。2 つ目の lock path は無い。
- **I4 cut-over**: merge の時点で走っている run は、PM の barrier (新しい run を止める → merge → 解放) で lock 付きの run と重ねない。merge の後も古い base の worktree が打つ lock 無しの run は残り得る: 古い base の側は自分の skill の pgrep の規則で新しい run を待つが、逆向き (新しい base の run が古い base の lock 無しの run を見ない) は R5 として残り、全 lane が通常の流れで main を取り込んだ時に終わる (§7、§8)。
- **I5 fixture の隔離**: fixture は本物の lock file に触れず、Ubuntu の `tools` job でも macOS でも同じ結果になる。`fcntl` の無い host でも `mise run ci` は使える。

| 対 | 交点 (1 行) |
|---|---|
| I1 × I2 | wrapper は lock を取った同じ process で子を起動して待ち、子の status をそのまま返す。lock の失敗 (開けない / nested) は「子を走らせず非 0」で、緑に化けない |
| I1 × I3 | 寿命は fd 1 つ・path 1 つに付く。path は clone の外の固定値なので worktree をまたいで同じ inode を見る。開けない時の代替 path を持たない (持つと queue が 2 本になる) |
| I1 × I4 | lock は新しい `ci` 同士しか排他しない。古い `ci` は lock を見ない。merge の時点の run は PM の barrier が、その後の古い base の run は古い base の pgrep の規則が片方向だけ担い、逆向きは R5 (§7) |
| I1 × I5 | test は `--lock-file` で temp の file を使い、同時に起こす process は T8 が 3 本 (短命)、他の test は 2 本まで。寿命の test は wall-clock でなく、pipe と file の合図で進める |
| I2 × I3 | reader は `ci.run` の文字列を完全一致で pin するので、`ci` の入口から `--lock-file` で別の path に逃がす形は赤になる |
| I2 × I4 | reader の変更と `mise.toml` の変更は同じ commit。片方だけの中間状態は `test_Q4_live_mise_toml` が赤にする |
| I2 × I5 | reader の fixture は文字列の TOML だけで、process を起こさない。live file の 1 件だけが実物の `mise.toml` を読む (今と同じ) |
| I3 × I4 | Codex lane は今止まっている (PM 1638)。再開の前に、Codex の文脈の lock 付きの入口が Claude 側の holder と競合すること (`waiting` の行) を 1 回測る (§7 の 6)。測るまで Codex の Stage 2 は再開しない |
| I3 × I5 | `fcntl` の無い host の脚は `sys.modules` の差し替えで再現し、Windows の実機を要らない。lock file を開けない脚は存在しない dir の path で再現する |
| I4 × I5 | cut-over は fixture に入れない (lane の worktree の状態は tracked な test の対象でない)。PM の手順 (§7) が担う |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| macOS man §DESCRIPTION (flock(2)) | すでに lock された対象への要求は取れるまで block する。`LOCK_NB` なら `EWOULDBLOCK` | (i) 空き → 即取得 (ii) 保持中 → 待つ / `EWOULDBLOCK` | `scripts/ci_lock.py` (NEW) の acquire | ✓ + measured (§3.1) | no |
| macOS man §DESCRIPTION (flock(2)) | 解放は `LOCK_UN`。close や process の終了での解放は文書が書かない | (i) 通常終了 (ii) holder が SIGKILL された | wrapper は `LOCK_UN` を呼ばず、解放は process の終了に任せる | 文書は黙る。measured: SIGKILL の直後に他 process が取得 (§3.1) | no |
| macOS man §NOTES (flock(2)) | `fork` / `dup` の fd は同じ 1 つの lock を指し、子が明示的に unlock すると親が lock を失う | (i) fd を継承した子 (ii) 継承しない子 | fd を継承させないことで (i) を作らない (I1) | ✓ + measured: 子に lock の inode を指す fd が 0 本 (§3.1) | no |
| macOS man §NOTES (flock(2)) | lock を待つ process は signal で起こされ得る (OS) | 待機中の signal | 下の 3 行が signal ごとの帰結 | ✓ | no |
| Python docs §SIGNAL (General rules、https://docs.python.org/3/library/signal.html) | Python は親が SIGINT の扱いを変えていなければ、SIGINT を `KeyboardInterrupt` にする handler を既定で置く (Python-defined) | 待機中の SIGINT | wrapper は blocking の `flock` を `KeyboardInterrupt` で抜け、1 行出して exit 130 (traceback を出さない)。子は未起動、lock は未取得 | ✓ | no |
| Python docs §EXCEPTIONS (InterruptedError、PEP 475、https://docs.python.org/3/library/exceptions.html#InterruptedError) | handler が例外を投げずに返ると、signal で中断された system call を Python が再試行する (3.5 以降、Python-defined) | 待機中と子を待つ間に handler が返る signal | §4.2 step 6/7: 子は `run` の中の `os.waitpid` で回収する。子を待つ間に置く転送の handler (INT/TERM/HUP) は転送して返る。ただし system call に入る直前に届いた signal は call を中断せず、handler は call が返るまで走らない (2026-12-20 測定、約 7000 回に 1 回) ので、`run` は止まる待ち方をせず WNOHANG と短い sleep を繰り返す (T5)。handler 自身の WNOHANG の回収が子を回収した時は、次の `os.waitpid` が `ChildProcessError` の枝に入り、handler が保った status を使う。lock を待つ間は自前の handler を置かない (SIGINT は上の行) | ✓ | no |
| macOS man §DESCRIPTION (signal(3)) | SIGTERM / SIGHUP の既定の動作は terminate process (OS-defined)。ignore として継承された signal はそのまま (ignore の disposition は exec を越えて残る。例: nohup の下の SIGHUP) | 待機中の SIGTERM / SIGHUP | ignore として継承されていなければ、handler が無いので wrapper はその場で終わる (継承されていれば無視されて待ち続ける)。何も持っておらず、子も居ない | ✓ | no |
| Python docs §OS (Inheritance of File Descriptors、PEP 446) | Python 3.4 以降、Python が作る fd は既定で継承されない (Python-defined。https://docs.python.org/3/library/os.html#fd-inheritance) | `os.set_inheritable` を使わない | wrapper の lock の fd | ✓ + measured: `os.get_inheritable` が False (3.15.2 と 3.9.6、§3.1) | no |
| Python docs §SUBPROCESS (Popen、close_fds / pass_fds) | `close_fds` は既定で真 (0–2 以外を閉じる)、`pass_fds` に挙げた fd だけ残る (Python-defined。https://docs.python.org/3/library/subprocess.html#subprocess.Popen) | `pass_fds` / `close_fds=False` / `start_new_session` を使わない | wrapper の子の起動 | ✓ + measured: 既定の `Popen` の子に lock の inode を指す fd が 0 本 (§3.1) | no |
| Python docs §OS (`os.waitstatus_to_exitcode`、3.9 以降) | wait status が WIFSIGNALED なら -WTERMSIG を返す (Python-defined。https://docs.python.org/3/library/os.html#os.waitstatus_to_exitcode) | (i) ≥ 0 → そのまま (ii) < 0 → 128+N | wrapper の exit status (I2) | ✓ + 実装時に T2 が測る (SIGKILL → 137) | no |
| Python docs §FCNTL (https://docs.python.org/3/library/fcntl.html) | module は Unix の `fcntl` / `ioctl` の interface で、Availability は Unix (Python-defined) | (i) import できる (ii) `ImportError` | wrapper の platform の脚 (I5) | ✓ + measured: `sys.modules["fcntl"] = None` で `ImportError` の派生が出る | no |
| Python docs §TOMLLIB (tomllib.loads) | TOML の文字列を dict に parse する | `tasks.ci` / `tasks.ci-run` / `tasks.tools-test` | `mise_problems` (`scripts/python_suites_readers.py`) | ✓ (今の reader と同じ parser) | no |
| mise §ARGUMENTS / §OPTIONS (`mise run --help`、mise 2026.12.5) | `[TASK]` を走らせる。`depends_post` は `--affected-json` の説明に「`depends` と `depends_post` で走らせる task」として出るだけで、いつ走るかは書かない。`--lock-timeout` は「Fail a task that waits longer than this for a lock」(`task.lock_timeout` の上書き) と mise 自身の task の lock を文書化する。task の `run` の中からの `mise run <task>` と `hide` は書かない | (i) 内側の task が成功 (ii) 失敗 → `ERROR task failed` と非 0 (iii) mise 自身の lock で内側の run が待つ / 失敗する | `[tasks.ci]` の `run` → `[tasks.ci-run]` (NEW) | nested・`depends_post` の時機・mise 自身の lock は**未測定** → 実装の最初に E1 (§5.3)。赤の時の `depends_post` は `mise.toml` の今の comment が記録 (2026.12.3)、`hide` は旧 plan の測定 (mise 2026.11.15) | no |

節を持つ文書が無い事実 (表の外):

- **cargo (案 3)**: `[tasks.check]` と `[tasks.lint-clippy]` の flag は `--workspace --all-targets --all-features` で一致する (`mise.toml` の 2 行を突き合わせた)。clippy は check に lint を足したものなので、check の error は clippy が全部出す (`…/ci-speed/design-2026-12-05.md` §3.3)。
- **Codex**: `~/.codex/bin/ci-step` (2026-12-10 に読んだ) の許可表 (:10) は `ci|check|check-default|lint|test-all|doc|deny|trip-wires|tools-test|ci-sweep` で、`mise run <task>` を exec する。`ci-run` は許可表に無い。本 PR の後、この表の `check` と「`[tasks.ci]` set」の comment は古くなり、`ci-sweep` は lock の外で走る → 再開の前の変更 (§7 の 6)。Codex の文脈から lock に届くかは**未測定** → 同じく §7 の 6。

**Breadth**: K=3 (macOS man、Python docs、mise。どれも preflight に未登録の label)、M=13。web の spec は無い (tool と OS の事実だけ。先例は `docs/plans/2026-11-agent-neutral-git-guards-p1a.md` §3)。
**Split decision**: PM 1681 が、lock・案 3・prose の削除を 1 PR に入れると決めている。

### §3.1 測定 (2026-12-10、scratchpad の Python の probe、同時 2 process まで、mise は起動していない)

Darwin 25.6.0、Python 3.15.2 (pin) と `/usr/bin/python3` 3.9.6 の両方で同じ結果: `os.open(path, O_RDONLY | O_CREAT)` の fd に `LOCK_EX` が取れる。`os.get_inheritable(fd)` は False。既定の `subprocess.Popen` で起こした子が fd 3–255 を `fstat` しても lock の inode を指すものは 0 本。holder が生きている間、別 process の `LOCK_EX | LOCK_NB` は errno 35。holder だけを SIGKILL すると、子がまだ生きていても lock は直ちに取れる。この session から `/tmp` に file を作って `flock` できる (実体は `/private/tmp`)。

### §3.2 User-input touch audit

user (lane) が与える入力は wrapper の引数だけ。`ci` の入口では `mise.toml` の `run` が固定し、reader がその文字列を pin する (I2 × I3)。手で `bash scripts/ci-lock.sh <command…>` と打つ形は、打った command を lock の下で走らせるだけで、権限を広げない。

## §4 Design

### 4.1 変更する file

| file | 役割 |
|---|---|
| `scripts/ci_lock.py` (NEW) | wrapper の実体。lock を取り、引数の command を走らせ、status を返す。Python 3.9 以上の標準 library だけで書く (pin の検査は `tools-test` の Step 1 のままで、ここでは見ない) |
| `scripts/ci-lock.sh` (NEW) | launcher。`scripts/trip-wires.sh` と同じ形で repo root を解決し、`exec python3 "$root/scripts/ci_lock.py" "$@"`。**要る理由**: `mise.toml` に interpreter の名前を書くと T5 clause 4 (`scripts/tracked_tool_config.py` の `content_findings`: `mise.toml` 内のその綴りは tracked path の中だけ可) が赤になる。`[tasks.doc]` の comment の慣行 (明示の bash) とも揃う |
| `scripts/test_ci_lock.py` (NEW) | wrapper の control (§5.1)。set の member に名前で入る。pin layer の helper (`python_suites_fixtures`) を import しない (`PIN_FILES` の閉包の対象にしない) |
| `mise.toml` | `[tasks.ci]` を wrapper に、graph を `[tasks.ci-run]` (NEW) に、案 3、comment の更新 (4.3) |
| `scripts/python_suites_readers.py` / `scripts/test_python_suites_ci.py` | protected path を wrapper 越しに辿る (4.4) |
| `.claude/skills/drive/SKILL.md` / `.claude/skills/drive/codex.md` / `.claude/skills/pre-push/SKILL.md` / `README.md` | prose の規則の削除と置き換え、`ci` の中身の列挙の更新 (4.6) |

repo の `CLAUDE.md` は変えない: `Push 前` の行は「中身は `mise.toml` の `[tasks.ci]`」と指し、その table の comment が `[tasks.ci-run]` を指すので pointer は切れない。

### 4.2 wrapper の振る舞い (`scripts/ci_lock.py`)

呼び出し: `ci_lock.py [--lock-file PATH] COMMAND [ARG…]`。既定の path は定数 `LOCK_PATH = "/tmp/elidex-ci.lock"` (NEW)、holder の記録は `LOCK_PATH + ".holder"`。`/tmp` を選ぶ理由: clone の外で全 worktree が共有し、user の home の下でないので sandbox の書き込み先として最も開いている (§3.1、Codex は §7 の 6 で測る)。`--lock-file` は test 用で、`ci` の入口からは使えない (I2 × I3)。

1. COMMAND が無ければ usage を出して exit 2。
2. `import fcntl` が `ImportError` なら `ci-lock: no fcntl on this platform; running unlocked` を stderr に出し、lock なしで 6 へ (lane の host は Darwin で、この脚は lane では起きない。Windows の Git Bash の contributor に `mise run ci` を残すため)。
3. **Nested**: 子に渡す環境変数 `ELIDEX_CI_LOCK_HELD` (NEW、値は lock file の realpath) が自分の lock file の realpath と等しければ、`ci-lock: already under this lock; run the inner command directly` を出して exit 73、command は走らせない。環境変数だけで lock を省くことはしない (偽っても拒否になるだけ)。値を path にするのは、`ci` の下で走る `tools-test` の中の test (temp の lock file) を巻き込まないため。
4. **Open**: `os.open(path, O_RDONLY | O_CREAT, 0o644)`。`OSError` なら `ci-lock: cannot open <path>: <error>; not running` を出して exit 73。代替 path は無い (I3)。
5. **Acquire**: `LOCK_EX | LOCK_NB` を試す。取れなければ holder の記録を読んで `ci-lock: waiting for <path>; held by pid <pid>, worktree <cwd>, since <ISO 時刻>` (記録が読めなければ `holder record unavailable`) を 1 行出し、blocking の `LOCK_EX` で待つ。待つ間 wrapper は自前の handler を置かない (§3 の signal の 4 行)。SIGINT は Python の既定の handler で `KeyboardInterrupt` になる (Python-defined) — wrapper はそれを捕えて `ci-lock: interrupted while waiting` を出し exit 130 (traceback を出さない)。SIGTERM / SIGHUP は、ignore として継承されていなければ (ignore の disposition は exec を越えて残る。例: nohup の下)、OS の既定の動作で wrapper が終わる (OS-defined)。ignore として継承されていれば待ち続ける。どの場合も lock は未取得で子も居ないので、残るものは無い。取れたら (a) `os.utime(path)` (best-effort。OS の `/tmp` の定期掃除が古い file を消す設定の時に、保持中の file が unlink されて 2 つ目の inode が生まれるのを避ける。掃除の条件そのものは未確認で、備えとして置く)、(b) holder の記録 `{pid, cwd, started}` を同じ dir の temp file に書いて `os.replace` (失敗は 1 行出して続行)、(c) 待った時は `ci-lock: acquired after <N> s`。**記録は表示専用で、どの判定にも使わない** — 古い記録が残っていても次の holder が上書きするだけ。
6. **Run**: SIGINT / SIGTERM / SIGHUP の handler を置いてから、`subprocess.Popen(argv, env=<環境 + ELIDEX_CI_LOCK_HELD>)` で子を起こす。`pass_fds`・`close_fds=False`・`start_new_session` は使わない (fd は継承されず、子は wrapper の process group に残るので group 宛ての signal が届く)。handler は signal を子の PID に送り直し、wrapper は子の終わりを `os.waitpid` の WNOHANG で 0.1 秒ごとに確かめ続ける (wrapper の PID だけに TERM が来ても子を孤児にしない。group 宛てで子に 2 回届くのは許容)。子がまだ居ない時 (`Popen` が子を起こしている間) の signal は溜めておき、`Popen` が子を起こした後に子へ送る。wrapper が 128+N (溜めた最初の signal) で終わるのは `Popen` 自体が失敗した時だけ。command が見つからなければ `ci-lock: cannot run <command>` で exit 127。
7. **Release と status**: 子が終わったら holder の記録を消し (まだ lock を持っているので自分のもの)、終了する。fd の close は process の終了に任せ、`LOCK_UN` は呼ばない。exit status は `os.waitstatus_to_exitcode` の値、signal 死 (-N) は 128+N。

**docstring と comment の規則**: `scripts/ci_lock.py` の docstring と comment は、依って立つ事実を出所の段付きで書く — flock(2) の NOTES (fd の共有と子の unlock、signal での起床) は「OS-defined (macOS man flock(2))」、fd の非継承・`close_fds`・`os.waitstatus_to_exitcode` の -N・SIGINT の `KeyboardInterrupt`・EINTR の再試行は「Python-defined (Python docs の該当の節)」、SIGKILL の直後の解放と子の fd が 0 本は「measured (2026-12-10、§3.1 の条件)」。どれも仕様 (spec) として引かない。

**所有の契約 (review IMP 1)**: lock を持つ process は wrapper 1 つ。子孫は fd を持たないので、lock を保ち続けることも外すこともできない。lock が覆うのは「wrapper の子が終わるまで」で、子から切り離された daemon や、wrapper だけが SIGKILL された後の子孫は覆わない (§8 の R2)。

### 4.3 `mise.toml` (prose の diff)

- `[tasks.ci]`: `description` と `run = "bash scripts/ci-lock.sh mise run ci-run"` だけにする。comment: wrapper であること、lock は `mise run ci-run` が終わるまで保たれ、ci-sweep はその中で走る時だけ覆われること (§1 の条件。赤の時に mise が走らせないことがある)、graph は `[tasks.ci-run]`、この `run` の文字列と経路は `scripts/python_suites_readers.py` の `mise_problems` が pin すること。**comment にも interpreter の名前を書かない** (T5 clause 4)。
- `[tasks.ci-run]` (NEW): 今の `[tasks.ci]` の `depends` / `depends_post` と ci-sweep の comment をそのまま移し、`hide = true` と `description` (「lock 無しの graph。入口は `mise run ci`」) を付ける。
  - **案 3**: `depends` から `"check"` を外す (`["check-default", "lint", "test-all", "doc", "deny", "trip-wires", "tools-test"]`)。comment に理由を 1 文: `lint-clippy` が同じ `--workspace --all-targets --all-features` で clippy を走らせ、clippy は check を含む。`[tasks.check]` は単独用に残す。背景は `…/handoff/ci-tools/ci-speed/design-2026-12-05.md` §3.3 / §6 の 4 / §7 Q2。pin は置かない (戻っても時間が増えるだけで、tier (2))。
  - **ci-sweep の comment** (今の `mise.toml` の `[tasks.ci]` の comment) を移して 2 箇所を書き換える。(1) `` `depends_post` starts it once `ci` finishes. `` → `` `depends_post` starts it once `ci-run` finishes, inside the lock held by `ci`. `` (移したままでは「`ci` が終わった後」と読めて偽になる)。赤の時の mise 2026.12.3 の観測と「版の pin が無い」の 2 文は不変。(2) `Trade-off:` 以降の 2 文: red round の間に `target/` が伸びたら `bash scripts/ci-lock.sh mise run ci-sweep` を lock の下で打つ。覆わないもの: target dir を共有する sibling worktree で `mise run ci` の外の cargo が走ると、この sweep と重なり得る (`#11-local-ci-unlocked-cargo-sweep-race`)。slot `#11-local-ci-exclusive-lock` の名前と「growth during red rounds」の句は消す (slot は閉じ、facet (ii) は撤回)。
- `[tasks.check-profiles]` の comment の `Not in [tasks.ci]` を `[tasks.ci-run]` に直す。

### 4.4 reader (review CRIT 2)

`mise_problems` (`scripts/python_suites_readers.py`) は今、`tasks.ci` の key が `CI_TASK_KEYS` の中で `depends` が `"tools-test"` を含むことを見る。新しい形にそのまま当てると赤が 3 つ出る (review の実測)。2 つ目の parser は足さず、同じ `tomllib` の table の上で経路を 1 段伸ばす:

- 定数: `CI_RUN_TASK = "ci-run"` (NEW)、`CI_RUN = "bash scripts/ci-lock.sh mise run " + CI_RUN_TASK` (NEW)、`CI_TASK_KEYS = {"description", "run"}` (値を変える)、`CI_RUN_TASK_KEYS = {"description", "depends", "depends_post", "hide"}` (NEW)。
- `tasks.ci`: table で、key は `CI_TASK_KEYS` の中、`run` は文字列 `CI_RUN` と完全一致。よって `ci` に `depends` を残す形 (lock の外で走るもの、古い形) は「key が外」で赤。
- `tasks[CI_RUN_TASK]`: table で、key は `CI_RUN_TASK_KEYS` の中、`depends` は `"tools-test"` を含む文字列の list、`depends_post` はあれば文字列の list (今の `tasks.ci` の検査をそのまま移す)。`run` の文字列が名指す task と検査する table は同じ定数から出るので食い違わない。
- `tasks.tools-test`: 不変 (`TOOLS_TEST_TASK_KEYS`、`TOOLS_TEST_RUN`)。
- 経路の残りの 1 段 (launcher と wrapper が引数の command を実際に走らせ、status を返す) は TOML から見えないので、`scripts/test_ci_lock.py` の T2 / T7 が担う。docstring にこの分担を書く。
- fixture: `mise_fixture` に wrapper の table を足し (引数 `wrap=`、既定は `run = "<CI_RUN>"`)、既存の `ci=` は `[tasks.ci-run]` の中身に当てる。既存の call (`git grep -c -F 'mise_problems(' -- scripts/test_python_suites_ci.py` = 21、`git grep -n -F 'mise_fixture(' …` = 14 行、fb178156) の期待 message は `[tasks.ci]` → `[tasks.ci-run]` に機械的に替わる。N8 の dotted / inline の fixture も新しい形に書き直す。

### 4.5 入口の範囲: nested と単独

- **`ci-run` の直打ち**: lock 無しで走る。`hide = true` で一覧から外し、`/drive` §8 の文で禁じる (4.6)。Codex は `ci-step` の許可表に `ci-run` が無いので打てない。機械的には止めない (止めるには graph の各 task に lock の検査が要り、tier (2) を超える)。
- **`ci` の nested** (lock の下からもう一度 `mise run ci`): 4.2 の 3 で exit 73。黙って deadlock しない。
- **単独の task** (`mise run lint` / `test` / `tools-test` 等): lock の外。受け入れる理由: (a) 消す prose の規則は単独の task も覆っていたが、同じ重さの bare `cargo test -p <crate>` (repo `CLAUDE.md` Workflow が勧める形) は元から覆っておらず、境界は元から一貫していなかった。(b) 重なって害が大きいのは 10 分級の full run と sweep で、どちらも `ci` の中。(c) 静かな machine が要る測定は `bash scripts/ci-lock.sh <command…>` で同じ lock を取れる (機構は 1 つ)。全 task を wrapper で包むと、`ci-run` の下で走る同じ task が nested になり、task ごとの二重定義が要る — 単純でないので採らない。Codex の Stage 2 も task ごとの `ci-step <task>` のままで (PM 1682)、`ci-sweep` 以外は lock の外 (`#11-local-ci-unlocked-cargo-sweep-race`)。

### 4.6 prose の規則の削除と置き換え (文言は push の時に PM が承認)

対象の列挙: `git -C <wt> grep -n -E 'pgrep|machine 全体で|PM 968'` = 11 行 / 7 file (fb178156)。規則を**述べている**のは下の 3 行で、ここを変える。残り 8 行 (`docs/plans/2026-09-citation-hygiene-k2-fgit-hermetic-impl-cr2-d.md` 1、`…-pr527.md` 1、`2026-12-per-profile-build-matrix-pr-m1.md` 3、`2026-12-tools-test-parallel-members-pr-b-parallel-scheduler.md` 3) は他 PR の plan の記録 (当時の測定の手順、または無関係な `pgrep`) なので変えない。`.claude/skills/pm/` に hit は無い。

| site | 置き換える文 |
|---|---|
| `.claude/skills/drive/SKILL.md:176` (§8、`**local の mise run は machine 全体で同時に 1 本**` で始まる行) | `- **local の full CI は machine 全体で同時に 1 本**: `mise run ci` 自身が排他 lock を取る (lock file の path は `scripts/ci_lock.py` の `LOCK_PATH`)。前に確認の command を打たない。空いていなければ holder の pid・worktree・開始時刻を 1 行出して待つ。他の session の run を kill しない。30 分待っても空かなければ、その行を添えて PM に伝える。`mise run ci-run` (lock 無しの graph) を直接打たない。lock の外にあるもの: 単独の task (`mise run lint` 等) と bare の `cargo`。ほかの run と重ねたくない測定は `bash scripts/ci-lock.sh <command…>` で同じ lock の下で走らせる。` |
| `.claude/skills/pre-push/SKILL.md:31` (`Machine-wide, only one local …` の行) | `` `mise run ci` takes a machine-wide exclusive lock itself and waits its turn, printing the holder (`/drive` §8). Do not run `mise run ci-run`, the unlocked graph, directly. `` |
| `.claude/skills/pre-push/SKILL.md:29` (Stage 2 の command の comment、案 3) | 列挙から `check + ` を外す: `# check-default + lint + test-all + doc + deny + trip-wires + tools-test, then the ci-sweep cleanup after them (…)`。以降は不変 |
| `.claude/skills/drive/codex.md:32` (`mise run ci` の行の cell) | 冒頭を「machine 全体の排他 lock が覆うのは `mise run ci` (Claude lane の full run) と、`ci-step` 経由の ci-sweep だけ (`/drive` §8)。Codex の他の task ごとの step は lock の外で走る (`#11-local-ci-unlocked-cargo-sweep-race` の R1)。確認の command は打たない。」に替える (「排他の確認は `/drive` §8 (allow rule が前提、PM 920)。確認と CI は別々の単独コマンドで打つ。」を消す)。Stage 2 は 1 task ずつ `ci-step <task>` のまま (PM 1682)。その中の文を直す: 受け付ける task は「`[tasks.ci-run]` の task と `ci`」、ci-sweep は「`[tasks.ci-run]` の `depends_post` にあり、1 task ずつ走らせる時も最後に走らせる。`ci-step` は ci-sweep を lock の下で走らせ (`bash scripts/ci-lock.sh mise run ci-sweep`)、他の task は lock の外」、mise の挙動の参照先は `[tasks.ci-run]` のコメント。この文は §7 の 6 の `ci-step` の変更を前提にし、Codex lane はその変更まで再開しない。login=false・PATH・log の path の文は不変 |
| `README.md:86` (`mise run ci` の行の comment、案 3) | `# run all CI checks locally, one run per machine at a time (check-default + lint + test-all + doc + deny + trip-wires + tools-test)` |

## §5 Tests

### 5.1 `scripts/test_ci_lock.py` (NEW) — wrapper の control

共通: 実物の `scripts/ci_lock.py` を `sys.executable` で起動し、`--lock-file` は test の temp dir の中。test が起こす process は、T8 が 3 本 (wrapper A、A の子、wrapper B。どれも短命)、他の test は同時に 2 本まで (wrapper 1 本 + その子 1 本。holder の役は test の process 自身が fd で担う)。進行は stderr の行・pipe・marker file の合図で、`sleep` の長さに依存しない。子は `finally` / `addCleanup` で止める (`scripts/python-suites.sh` の header、INTERRUPTION の member の契約)。mutant は tracked な runner を置かず、実装時に 1 回ずつ手で当てて赤を確かめ、PR body に記録する (PM 1662 / 1665 の tier)。

| # | control | 殺す mutant |
|---|---|---|
| T1 排他と待ち | test が temp の lock を持つ → wrapper を起動 → stderr に `waiting` の行が出る (EOF なら失敗) → その時点で子の marker が無い → test が lock を放す → wrapper が exit 0、marker がある | `flock` を呼ばない / `LOCK_NB` だけで待たずに進む |
| T2 status の素通し (I2) | 子が exit 7 → wrapper が 7。子が自分に SIGKILL → 137。子が exit 0 → 0 で marker がある | 常に 0 を返す / 子を起動しない / signal 死を 0 にする |
| T3 holder の記録は表示専用 | test が lock を持ち、記録 file に既知の pid・cwd・時刻を書く → `waiting` の行にその 3 つが出る。記録が無い・壊れている時も `holder record unavailable` を出して待ち、放せば取得する | 記録が無いと「空き」と読む / parse の失敗で落ちる |
| T4 wrapper の死と継承 (I1) | wrapper の子が pipe で待つ間に、test の `LOCK_NB` が失敗する → wrapper を SIGKILL → 子が生きたまま test の `LOCK_NB` が成功する | fd を子に継承させる (`pass_fds` / `set_inheritable`) |
| T5 signal の送り直し | host にあるものについて SIGTERM・SIGINT・SIGHUP の各々で (subTest)、子がその signal を trap して marker を書き exit 0 する形で、wrapper の PID だけに SIGTERM → 子の marker がある、wrapper は子の終了後に終わる、その間 test の `LOCK_NB` は失敗 | handler を置かない (wrapper が先に死に、子が lock の外で残る) |
| T6 fail closed と platform (I3 / I5) | (a) 存在しない dir の `--lock-file` → exit 73、子の marker が無い。(b) `sys.modules["fcntl"] = None` を仕込んで wrapper を走らせる → `running unlocked` の行、子は走り、status は素通し。(c) `ELIDEX_CI_LOCK_HELD` が自分の lock の realpath → exit 73、子の marker が無い。別の path の値なら通常どおり走る | `OSError` で lock なしに落ちて走らせる / `ImportError` で落ちる / nested を待ちに入れる・環境変数だけで lock を省く |
| T7 launcher | `bash scripts/ci-lock.sh --lock-file <temp> <子>` で引数と exit status (7) が通る | launcher が引数を落とす / status を捨てる |
| T8 待ちの行が本物の holder を名指す (`/code-review` で追加) | temp の `--lock-file` に wrapper を 2 本: A が lock を持ち (子は stdin で待つ)、B の `ci-lock: waiting` の行に A の pid と worktree が出る。A を終わらせると B が exit 0 | `write_holder` が `{}` を書く |

### 5.2 reader (`scripts/test_python_suites_ci.py`)

- `test_Q4_live_mise_toml`: 実物の `mise.toml` に `mise_problems` が `[]` (reader と `mise.toml` を同じ commit で変える根拠、I2 × I4)。
- `test_N7_…` に足す赤の fixture (それぞれが「`mise.toml` の mutant」): (a) 古い形 (`[tasks.ci]` に `depends` があり `run` が無い)、(b) `ci.run` が別の task を指す (`… mise run lint`)・wrapper を通さない (`mise run ci-run`)・`--lock-file` を挟む・配列、(c) `[tasks.ci-run]` が無い、(d) `ci` に `run` と `depends` の両方、(e) `ci-run.depends` に `tools-test` が無い / `depends_post` にだけある (既存の case の移し替え)、(f) `ci-run` に許可外の key。緑: `hide` あり・なし、`depends_post` あり・なし。
- `test_N8_…`: dotted / inline / quoted の綴りを新しい形で通す (parser が reader であることの既存の pin を保つ)。

### 5.3 実物の境界 (実装時に 1 回ずつ、手で。tracked にしない — `tools` job に mise が無いため)

着地までは今の規則 (`/drive` §8 の確認) の下で打つ。scratch の probe は mise の state を隔離する (`MISE_DATA_DIR` / `MISE_CACHE_DIR` / `MISE_STATE_DIR` / `MISE_CONFIG_DIR` を scratch に、`MISE_GLOBAL_CONFIG_FILE` を空 file に。後で `~/.local/state/mise/trusted-configs` / `tracked-configs` に scratch の entry が無いことを確かめる)。同時 2 process まで。

- **E1 (最初に測る)**: scratch の project に `ci` = launcher → `mise run ci-run` を置く。**通らなければ実装を止めて PM に報告する** (決定済みの形が成り立たない)。
  - (a) `ci-run` = `exit 7` / `exit 0`: `mise run ci` が非 0 + `ERROR task failed` / 0 になること、task の中で `mise` と interpreter が解決できること。外側の `mise run ci` の task が走っている間に内側の `mise run ci-run` が mise 自身の lock (`--lock-timeout` / `task.lock_timeout` の対象) で止まらない・失敗しないこと (hang は外から時間の上限で見る)。
  - (b) `depends_post` の時機: `ci-run` に `depends_post = ["<marker>"]` を付け、marker の task は marker file を書いてから test の合図 (fifo) を待つ。marker file が出た時点で、外の process の `LOCK_NB` が失敗する (lock がまだ保たれている) こと、合図の後に `mise run ci` が終わることを測る。`ci-run` の depends が赤の時に marker が走るかも記録する (情報。`mise.toml` の comment と食い違えば comment を直す)。緑で marker が lock の外で走るなら、§1 の「ci-sweep は lock の中」が成り立たないので止めて PM に報告する。
- **E2 launcher → mise → task の境界での死** (review IMP 1): `ci-run` = 長い `sleep`。(a) task の中から lock の inode を指す fd が見えない。(b) wrapper の PID に SIGTERM → task が終わってから lock が空く。(c) wrapper を SIGKILL → lock は直ちに空き、task は残る (R2 の実測として PR body に書く)。
- **E3 実物の run**: この PR の pre-push の `mise run ci` が緑で、log に `tools-test` の verdict と、その後の ci-sweep がある。走っている間に別の worktree で `bash scripts/ci-lock.sh true` を打つと holder の行が出て、run の後に戻る。ci-sweep の行の間も同じ probe が待つこと (E1 (b) の実物版)。`tools` job の comment の Timeout の規則に従い、この run の `scripts/test_ci_lock.py` の time 行を PR body に書く (member を 1 本足すので)。

## §6 Review の指摘の扱い (PM 994 review、38ab18dd)

| 指摘 | 扱い | 内容 |
|---|---|---|
| CRIT 1 入場の公開より先に子が走る | 形が解消 | marker も re-entry の protocol も無い。子は `flock` が返った後に同じ process が起こす。記録 file は何も決めない。起動中に launcher が死ねば kernel が外すだけで、残る ticket が無い |
| CRIT 2 新しい graph が `tools` の gate を赤にする | 適用 | §4.4 と §5.2。reader の parse 済み TOML を使い、経路 `ci` → `ci-run` → `tools-test` を pin。2 つ目の parser は無い |
| IMP 1 継承 fd の寿命と所有 | 適用 | §4.2 の所有の契約: fd は継承させず、wrapper が持って子を待つ。「idle な helper が lock を保つ」「子の unlock」は起き得ない (§3.1 の測定、T4)。「最後の保持者の後に仕事が残る」は R2 として明記。実物の境界は E2 |
| IMP 2 scanner が自分の metadata を拾う | 形が解消 | ticket も scan も無い。file は lock 1 つと表示用の記録 1 つ |
| IMP 3 入口の閉包、単独 lint が ticket 2 枚 | 一部解消・一部適用 | ticket が無いので二重取得は無い。入口は `ci` の 1 つと決め、単独の task を lock の外に置く理由を §4.5 に書いた。残りは R1 |
| IMP 4 Codex の fallback と単一の queue | 適用 (単純化) | path は 1 つで fallback は無く、開けなければ exit 73 (§4.2 の 4、T6)。Codex は再開の前に競合の合図で測る (§7 の 6)。本 PR は global を変えないが、Codex の再開の前に `~/.codex/bin/ci-step` の変更 (user の承認付き) が要る (§7 の 6、PM 1682) |
| IMP 5 status の global allow rule | 形が解消 | status の command も allow rule も無い。待つ側が holder を自分で表示する |
| IMP 6 test が mutant を殺せない | 適用 (原則) | 指された Q4 / Q7 は無くなった。§5.1 は全 control が実物の wrapper を動かし、殺す mutant を名指す。解放は通常の経路で測る (T1) |
| IMP 7 FOREIGN が自分の mise を数える | 形が解消 | process の走査をしない。command line の文字列照合は repo から消える (§4.6) |
| IMP 8 group の evict と PID の同一性 | 形が解消 | evict が無い。止めるのは今までどおり人 / driver が PID で (`~/.claude/CLAUDE.md`「並行セッション」) |
| IMP 9 platform の境界 | 一部適用・一部は理由付きで不採用 | 適用: lane の host で lock file を開けない時は fail closed (§4.2 の 4、I3)。不採用: `fcntl` の無い host は fail closed にせず lock なしで走る (§4.2 の 2) — lane の host でなく、Windows の Git Bash の contributor に `mise run ci` を残すため。fixture は host の観測 (`lsof`、disk) を使わず、両方の脚を Ubuntu でも再現する (T6) |
| IMP 10 cut-over で既存の run と重なる | 適用 (残りは R5) | merge の時点の run は §7 の PM の barrier。その後の古い base の run の逆向きは R5 (`#11-local-ci-unlocked-cargo-sweep-race`) |
| MIN Q2 の同時数 | 形が解消 | FIFO の test が無い。同時の process の上限 (T8 は 3、他は 2) は §5.1 の共通の条件に引き継ぐ |
| FP kernel の公平性は不要 | 前提が変わった | 旧設計では ticket の再走査が順序を保った。新しい形では順序は kernel 任せで、PM 1681 が受け入れ済み。飢餓への歯止めは「30 分で PM に伝える」の 1 文 (§4.6) |

## §7 Rollout と cut-over

1. **Barrier** (PM が回す、1 回だけ。覆うのは merge の時点で走っている run だけ): PM が全 lane に「新しい `mise run` を始めない」と告げ (Codex lane は PM 1638 で停止中)、走っている run が終わるのを待つ。確認は今の規則の command の最後の 1 回。lane が仕掛け済みの自前の待ち loop (文字列照合で空きを見て run を始めるもの) も新しい run に数える: lane は barrier の間それを PID で止めるか、解放まで発火しないことを PM に伝える。
2. PR を merge する。
3. PM が lane を解放する。各 lane は通常の流れで `origin/main` を取り込む (gate に pin された head に取り込みを強いない)。取り込んだ worktree では確認の command を打たない。まだ取り込んでいない worktree は、その base の skill の pgrep の規則のまま走る — その規則 (`'^(/[^ ]*/)?mise run '`) は新しい `mise run ci` と `mise run ci-run` にも当たるので、古い側は新しい run を待つ。逆向きは R5 (§8)。
4. 解放の後、取り込んだ worktree の自前の待ち loop は捨てる (lock が待つ)。
5. **repo の外の pgrep の文** (PM 1682 Q4。本 PR は触らない):
   - Codex lane の kickoff 3 件 — `/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/codex-lanes/l1/kickoff-2026-11-22.md:24`、`…/cs/kickoff-2026-11-22.md:35`、`…/dom/kickoff-2026-12-02.md:23` — は PM の landing リストに載せ、pmo が直す。
   - L2 の lane memory `project_line-box-decorated-inline-content.md:243` は、着地の時に PM が L2 に伝え、L2 の driver が直す。
   - `~/.codex/rules/default.rules:17` の `pgrep` の allow は**残す**: PID で止める前の `pgrep -fl` に要る (global の規則「背景ジョブは PID で止める」)。これは排他の確認の規則ではない。
6. **Codex lane の再開の前** (PM 1638 が解けた時)。PM はこの条件を Codex lane の SSoT (`handoff/codex-lanes/{l1,cs,dom}/ssot.md`) に記録する (pmo が書く) — PM 1638 が解けた時に落ちないように。
   - (a) **`~/.codex/bin/ci-step` の変更** (global、owner CI/tools、user の承認が要る — PM が聞いている。PM 1682 Q1): 許可表 (:10) を `ci` + `[tasks.ci-run]` の task + `ci-sweep` にし (`check` を外す)、`ci-sweep` は `bash scripts/ci-lock.sh mise run ci-sweep` で lock の下で走らせ、「`[tasks.ci]` set」の comment を直す。Stage 2 は task ごとのまま。手順: backup を取る → diff を user に見せる → 適用する。
   - (b) **測定**: Claude 側が `bash scripts/ci-lock.sh <長い command>` で lock を持つ間に、Codex の文脈で lock 付きの入口 (`ci-step ci-sweep <log>`) を走らせる。(M-C1) Codex の log に `ci-lock: waiting` の行が出ること — この行は `LOCK_NB` が失敗した時だけ出るので、両側が同じ inode に届いた証拠になる (表示専用の holder の記録は判定に使わない)。`ci-lock: cannot open` が出れば否。(M-C2) その 1 回の command 呼び出しが待ち + run の間生き残ること。
   - どちらかが否なら Codex の Stage 2 は再開せず、PM が決める。
   - user が (a) を承認しない時: `codex.md:32` の Stage 2 の文 (§4.6) は存在しない許可表を書いていることになるので、CI/tools が `ci-step` の今の許可表に合わせて直す PR を出す (owner CI/tools、Codex lane の再開の前)。
7. 互換の shim (古い確認と lock の併用) は置かない。

## §8 Residuals と slot

- **slot `#11-local-ci-exclusive-lock`**: この PR の着地で閉じる (driver が landing を報告し、PM が閉じる)。facet (ii) (red round の間の `target/` の伸びと lock の下の自動掃除) と、PM 1620 が足した facet (lock の下での incremental の cache の自動掃除) は撤回済み (PM 1681) で、本 plan に含めない。掃除は PM pass の行 3 が担う。
- **新しい slot `#11-local-ci-unlocked-cargo-sweep-race`** (PM 1682 Q2。owner CI/tools、**Re-eval-date**: 2027-01-15、tier (2))。見るもの: 着地後に lock の外の重なりで起きた false red・artifact の消失の件数。facet は 2 つ:
  - **R1 (facet (i))**: lock が覆うのは `mise run ci` だけ。`mise run` の外の bare `cargo`、単独の mise task (Codex の task ごとの Stage 2 を含む)、`ci-run` の直打ちは lock の外で、target dir を共有する sibling worktree (Codex lane) では他の run の ci-sweep や build と重なり得る。
  - **R5 cut-over の逆向き**: main を取り込んだ worktree の run は、まだ取り込んでいない worktree の lock 無しの run を見ない (§7 の 3)。全 lane が通常の流れで main を取り込んだ時に終わる。
- **R2 wrapper だけの死**: wrapper が SIGKILL されると、子の tree が残ったまま lock が空く (E2 (c))。止める時は wrapper の PID に TERM を送る (子に送り直される) か、子の tree ごと止める。supervisor が group を KILL する場合 (TaskStop) は全部が死ぬ。別の group に移った子孫は残り得る。
- **R3 順序** — **解消 (PM 2064、2026-12-20)**: 待つ順は到着順。機構と限界は `scripts/ci_lock.py` の docstring の "Order"、control は `scripts/test_ci_lock.py` の T9〜T13。旧設計の ticket と違い、数えるのは ticket に掛かった flock だけなので、死んだ process の ticket は誰も止めない (evict・status は無い)。本節より前の「順序は kernel 任せ」「ticket は無い」は PM 1681 の時点の記述。
- **R4 記録の古さ**: holder が SIGKILL されると記録 file が残り、次の holder が書くまでのわずかな間、待つ側に古い holder が表示され得る (表示だけ)。
