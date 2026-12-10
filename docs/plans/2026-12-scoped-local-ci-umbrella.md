# Umbrella — 案 4: path filter の単一定義と complement check、その上の scoped な local CI (draft 10、2026-12-10)

## §0 Status

**Lane**: CI/tools。**Nature**: repo infrastructure — `.github/workflows/ci.yml` の `changes` job、filter の file (NEW)、`scripts/` の reader・matcher・検査・launcher (NEW)、`mise.toml` の `ci` の graph、手順の文 (skill・README・`CLAUDE.md`)。`crates/**` の diff は 0。

**この memo は何か**: program の umbrella。slice の順、slice をまたぐ不変条件、各 slice の終わりの状態、外部の事実の表 (§0.5) を持つ。設計の中身 (文法、検査、graph、test、測定) は per-PR plan が持つ:

- [PR-a plan](2026-12-scoped-local-ci-pr-a-filter-file-complement.md) — filter を 1 つの file に移し、ci.yml がそれを読む。matcher と dorny の一致の証拠、complement check。local の `mise run ci` は全部を走らせたまま。
- [PR-b plan](2026-12-scoped-local-ci-pr-b-local-scope.md) — local の `mise run ci` が同じ file で cargo 系の task を絞る。`ci-full`、sweep の移動、`fixture-boundary` の task、手順の文。

**Status**: draft 10 (2026-12-10、PR-b の J6 の書き換えの focused re-check (Step 4.5) の MIN-1・MIN-2・MIN-5 を §2 の J6 (E1 (e3) の SIGHUP、保証は測った場合に限る、赤の場合の証拠は (f)) と §0.5 の [C14] ((e)・(e3) の値、記録の置き場) に畳んだ。行き先の表は PR-b plan §11 の 7 つ目の表)。draft 9 (2026-12-10、PR-b の pre-push の `/elidex-review` の F1・F3 を §2 の J6 (E1 (e2) の Ctrl-C の例外) と §0.5 の [C14] (待つかの測定値)・[C11] (`--parents` の段) に畳んだ。行き先の表は PR-b plan §11 の 6 つ目の表)。draft 8 (2026-12-10、PR-b plan-review r1 の Step 4.5 round 2 の処分を §0.5 の [C11]・[C19] と §2 の J2 に畳んだ。行き先の表は PR-b plan §11 の 3 つ目の表)。draft 7 (2026-12-10、PR-b plan-review r1 の Step 4.5 の処分を §0.5 の [C11]・[C19]、§2 の J2 と前提 2 に畳んだ。行き先の表は PR-b plan §11 の 2 つ目の表)。draft 6 (2026-12-10、PR-b plan-review r1 の処分を §0.5 の [C11]・[C19]〜[C21]、§2 の J2、§4 の最後の行、§8 の slot の行に畳んだ。行き先の表は PR-b plan §11)。draft 5 (2026-12-10、PR-a plan-review r1 の Step 4.5 の focused re-review と PM 1689 を §0・§2・§5.1・§5.3・§9・§10 に畳んだ)。draft 4 は PR-a plan-review r1 の処置を [C]・§2・§4・§5.1・§8 に畳んだ版。どちらの slice も実装前。architect の構造 review r1 (c5a9e45f) は PASS で、その注 4 つと PM 1688 をこの版に畳んだ (§10)。base `origin/main` 8bba459a、branch `ci-tools-scoped-local-ci`。draft 1 は 1 本の per-PR plan (`docs/plans/2026-12-scoped-local-ci.md`、commit 4cf5f590) で、この commit で 3 本に置き換えた (§10)。

**決まっていること (この family では開き直さない)**:

- **PM 1684** (2026-12-10) の 5 項:
  - (1) per-PR plan 1 本 + `/elidex-plan-review` 1 回 — **PM 1686 が覆した** (下)。同じ項の tier の割り当ては生きている: filter の単一定義・local の matcher と dorny の一致・complement check は **tier (1)** (filter の抜けは GitHub と local の両方で cargo を skip させ、engine の不具合を直接隠す)。それ以外は tier (2) (PM 1662 / 1665 の段)。
  - (2) 書き手は designer (fable)。元の設計 §4 が撤回済みの ci-lock 設計を前提にしていたため。
  - (3) plan の前に M4 を測る (済、§0.5 の下)。
  - (4) 元の設計 §7 の Q3 (`scripts/check-fixture-boundary.sh` の local の task) は対応表の `rust` 側に入れ、同じ program で閉じる (PR-b)。
  - (5) `CLAUDE.md` の文言の案は plan に残し、plan-review の後に user に聞く (PR-b plan §6.1)。
- **PM 1685** (2026-12-10): Q1 = `config` の filter に `crates/**` を足す (PR-a。GitHub の filter の変更なので PR body に書く)。Q2 = Codex lane の `~/.codex/bin/ci-step` はこの program では触らない。Codex lane の再開の時に PM が「lane ごとに `ci` 1 本」か「`ci-step` の更新 (global、user の再承認)」かを決める (§6、§9)。`.claude/skills/drive/codex.md:32` の `depends_post` の文は PR-b で直し、文言は push の go と一緒に PM へ。PM 1671 との関係の節は PM がそのまま引ける形にする (PR-b plan §7)。
- **PM 1686** (2026-12-10): 2 本に分ける (PM 1684 (1) を覆す。*Edge-dense work* は判断ではなく規則。形の先例は PM 1639 = `docs/plans/2026-12-tools-test-parallel-members-umbrella.md`)。PR-a = tier (1) の半分、PR-b = local の scope。E3 (実物の cargo の run) の隔離の条件 (PR-b plan §5.3)。slot `#11-local-ci-unlocked-cargo-sweep-race` の台帳の行は PM が書く (§8)。
- **PM 1688** (2026-12-10): Q-a1 = dorny の step を commit の SHA で pin する (`dorny/paths-filter@ceb8a2b8f2d89434be7ff52d3de7ec3738c5cc9d # v4.0.3`)。他の action は tag のまま、変換は新しい slot `#11-ci-actions-sha-pin` (§8)。Q-b1 = 推奨のとおり (E1 (g) と E5)。Q-b2 = 推奨のとおり (E3 (a)、PM 1640 の run は足さない)。E3 の隔離 = `RUSTUP_HOME` の隔離と、stable の rustc と mise の `installs/rust/` の前後の不変の確認、`df -h` (PR-b plan §5.3)。
- **PM 1689** (2026-12-10): PR-a の Step 4.5 の問い 2 つ。(1) preflight の SPLIT-DEFAULT (K=7) → PR-a は 1 本のまま (K は道具の label の数で、不変の軸は J1 / J3 の 1 つ。先例 PM 1583。PR-a plan §3・§10)。(2) `config` に `rust-toolchain.toml` と `rust-toolchain` を足すことを承認 (PM 1685 Q1 の `crates/**` の承認の範囲を広げる。同じ類の穴 = deny が読む file が deny の key に無い。PR-a plan §4.2・§6 の 1)。記録は `/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/pmo-queue.md` (PORTFOLIO への反映待ち)。
- **PM 1671** (2026-12-09、user の決定): PR-M1 の feature の行は local の `ci` に入れない。この program はそれを変えない。PR-b が local の `ci` の中身を変える点と、この決定の本文との関係は PR-b plan §7。

**gate の順**: この umbrella は `/elidex-plan-review` の前に PM に出す (path と head)。PM が architect の構造 review に回し、PASS と PM の go の後に per-PR plan の plan-review を回す (`/drive` §2 の umbrella の入口、`/architect` §4)。PR-a と PR-b はそれぞれ実装前に自分の `/elidex-plan-review` を通る (終端の単位、§5.4)。PR-b はそれに加えて、plan-review の後に user の確認 (PR-b plan §7 と §6.1) を要る。

**数字の扱い**: 測定値は出所 (日付・版・手順) を横に書く。出所の段は 3 つ: **tool-defined** (その tool の文書か source。版を書く)、**measured** (この program が測った)、**未測定** (実装の最初に測る。どの E が測るかを書く)。どれも web の仕様としては引かない (先例: `docs/plans/2026-12-local-ci-exclusive-lock.md` §3)。

## §0.5 外部の事実の表

spec の節番号を持つ参照は無い (`webref` の範囲外)。設計が前提にする外部の事実と、その確かめ方を 1 行ずつ置く。読んだ日は 2026-12-10。

| ID | Citation | Anchor | Used by |
|---|---|---|---|
| [C1] | paths-filter: `filters` の入力は、改行も `:` も含まなければ file の path として読み、そうでなければ inline の YAML として読む。path の file が無ければ `Configuration file '<path>' not found` を、在っても regular file でなければ (`lstat` で見る。dir・symlink) `'<path>' is not a file.` を throw し、action が失敗する (どちらも fail-safe: `changes` が赤) | tool-defined。`dorny/paths-filter` の tag `v4` (= commit ceb8a2b8 = `v4.0.3`) の `src/main.ts` (`isPathInput`、`getConfigFileContent` の :68–:78。pin した SHA の file を `gh api 'repos/dorny/paths-filter/contents/src/main.ts?ref=ceb8a2b8f2d89434be7ff52d3de7ec3738c5cc9d'` で 2026-12-10 に読んだ) と `action.yml`・`README.md` | PR-a plan §3 (2 行)・§4.6、pin G1 |
| [C2] | paths-filter: `pull_request` event で `token` があれば、変更された file の一覧は GitHub の REST API (`pulls.listFiles`、100 件ずつ全 page) から取る。`token` の既定は `github.token`。`token` が無い時と push event は `git diff` (`--no-renames` 付き) | tool-defined。同じ tag の `src/main.ts` (`getChangedFiles`、`getChangedFilesFromApi`) と `src/git.ts` | PR-a plan §3 (G1 が `with` を `filters` だけに pin)、replay の fixture の作り方 |
| [C3] | paths-filter: API の一覧の `renamed` の行は「新しい名前の Added + `previous_filename` の Deleted」に展開する | tool-defined (同じ source)。**実物の run では測っていない** (M4 の 40 件に rename を含む PR があったかは記録していない) | PR-b plan §4.2 (local は `--no-renames` で両方の名前を持つ = superset の側) |
| [C4] | paths-filter: 各 pattern を `picomatch(pattern, {dot: true})` の matcher にする。既定の `predicate-quantifier` は `some` で、どれかの file がどれかの pattern に当たれば output は `true` | tool-defined。同じ tag の `src/filter.ts` (`MatchOptions`、`patterns.some`) | PR-a plan §4.3、pin G1 (`predicate-quantifier` を渡さない) |
| [C5] | picomatch (paths-filter の `package.json` が `^2.3.1` を要求): glob 記号の無い pattern は同じ文字列にだけ当たる。`<dir>/**` の `**` は regex `(?:(?!(?:^\|\/)\.{1,2}(?:\/\|$)).)*?` になり、flag なしで compile される | tool-defined。`micromatch/picomatch` の tag `2.3.1` の `lib/parse.js` (`globstar`)、`lib/constants.js` (`START_ANCHOR`、`DOTS_SLASH`)、`lib/picomatch.js` (`new RegExp(source, opts.flags \|\| …)`)。dorny が bundle する版: pin した SHA の `package-lock.json` の `node_modules/picomatch` は `2.3.1` (`gh api 'repos/dorny/paths-filter/contents/package-lock.json?ref=ceb8a2b8f2d89434be7ff52d3de7ec3738c5cc9d'`、2026-12-10 に読んだ。[C6] の測定はこの版) | PR-a plan §4.3 |
| [C6] | [C5] の帰結: `<dir>/**` は「`<dir>/` で始まる path」に当たるが、当たらない条件が 2 つある — (i) 残りの部分に JS の line terminator (U+000A・U+000D・U+2028・U+2029) があると当たらない (regex の `.` がそれらに当たらない)、(ii) 残りの部分に `.` か `..` だけの segment があると当たらない。一方 (iii) `<dir>` そのもの (`crates`) には当たり、空の segment (`crates//x`) にも当たる。`dot: true` なので `.` で始まる segment (`.x`) には当たる | tool-defined ([C5] の regex から) + **measured** (下の「[C6] の測定」。(i) は LF の 1 件、(ii)・(iii)・空の segment)。git の側も measured (git 2.56.1、scratch の repo、2026-12-10): `git update-index --add --cacheinfo` は `a//b`・`a/./b`・`a/../b` を `Invalid path` で拒否し、LF を含む `a/x<LF>y` は受け入れる。`git mktree` は entry の名前の `/` を `contains slash` で拒否する — よって (ii) と空の segment は git の index にも tree にも (= tracked な path にも PR の一覧にも) 現れず、(i) は現れ得る | PR-a plan §3 の `<dir>/**` の行、§4.3 の `irregular` と `<dir>` そのもの、P0、S2。PR-b plan §4.3 の行 8 |
| [C7] | paths-filter の `v4` は動く tag: 今は ceb8a2b8 = `v4.0.3`、その前は `v4.0.2` (7b450fff)、`v4.0.1` (fbd0ab8f)、`v4.0.0` (9d7afb8d)。patch の移動 (bundle された picomatch の更新を含む) は `uses: dorny/paths-filter@v4` の文字列を変えない | measured (`gh api repos/dorny/paths-filter/git/ref/tags/v4`、`…/tags`) | PR-a plan §4.5 (G1 は tag でなく SHA を pin する、PM 1688)、§8 の R3、§10 の Q-a1 |
| [C8] | paths-filter: output は filter の key ごとに文字列 `'true'` / `'false'` | tool-defined (同じ tag の `README.md` の Outputs) | ci.yml の `if:` (不変)、pin G1・G3 |
| [C9] | git: `git diff` の `--no-renames` (rename の検出を切る)、`--name-only`、`-z` (NUL 区切り、quote なし)、`--no-relative` (`diff.relative` を打ち消す)。`git ls-files --others --exclude-standard -z` (未追跡で ignore されていない file)。`git ls-files -z` (tracked な全 path、NUL 区切り、quote なし) | tool-defined (git-diff(1)、git-ls-files(1)。git 2.56.1 の文書) | PR-a plan §3 の git の行・§4.4 (complement の母集団)、PR-b plan §4.2 |
| [C10] | git: `diff.relative=true` の下で subdir から `git diff` を打つと、その subdir の外の変更は出ず、中の変更は subdir からの相対 path で出る (`crates/x/src/a.rs` → `src/a.rs`)。`--no-relative` か `git -C <root>` で root からの path に戻る | tool-defined (git-config(1) の `diff.relative`) + measured (git 2.56.1、scratch の repo、global / system の設定を外して: subdir `crates/x` で `src/a.rs` の 1 行だけ、`--no-relative` と `-C <root>` はどちらも `crates/x/src/a.rs` と `docs/d.md` の 2 行) | PR-b plan §4.2 |
| [C11] | git: `refs/remotes/origin/main` が無い時、`git rev-parse --verify --quiet` は exit 1、`git merge-base` は exit 128。祖先を共有しない時、`git merge-base` は exit 1。shallow な clone では `git rev-parse --is-shallow-repository` が `true` を出し、merge-base は depth 1 で exit 1、depth 2・3 で exit 0 (commit を返す)。`git cat-file blob <ref>:<path>` は path か ref が無ければ exit 128。`git merge-base --all` は merge base を全部出し、criss-cross の履歴では 2 つを出す。`git rev-list --ancestry-path <B>..HEAD` は `<B>..HEAD` のうち `B` の子孫だけを出す (`B` 自身は出ない)。`--parents` を付けると各 commit の後に親の列を出す | merge-base の `--all` は tool-defined (git-merge-base(1) の OPTIONS、git 2.56.1)、rev-list の `--ancestry-path` と `--parents` は tool-defined (git-rev-list(1)、git 2.56.1: commit を指定しない時は範囲の除外の側の commit を使う)。`--parents` の parent rewriting で親が刈られるかは tool-defined ではない: 同じ man の History Simplification は TREESAME を与えた path についてだけ定め、path を与えない時は言わない (`--ancestry-path` 自身もその節に載る)。path を与えない集合 1 の使い方で親が 1 つも書き換えられないことは measured (PR-b plan §3.1 の 1 本の形: S4 の 13 状態と scratch の probe)、criss-cross は measured (PR-b plan §3.1 の C7)。draft 7 までの `merge-base --is-ancestor` の形と全部の辺で同じ判定であることは measured (PR-b plan §3.1 の再測定、C1〜C7)。rev-parse の `--quiet` (「exit with non-zero status silently」) と `--is-shallow-repository` は tool-defined (git-rev-parse(1)、git 2.56.1)。git-merge-base(1) には exit status の節が無く、merge-base と cat-file の値は **measured** (git 2.56.1、scratch の repo、2026-12-10)。設計は値に依らず「非 0 なら判定できない」と読み、shallow は merge-base の前に full | PR-b plan §4.2・§4.3 の行 3a・4〜6b |
| [C12] | mise: task の `run` の中から打った `mise run` は別の run で、今の graph に加わらない | tool-defined。`jdx/mise` の tag `v2026.12.5` の `docs/tasks/architecture.md` (「The nested `mise run` is a separate run. It does not join the current graph …」) | PR-b plan §4.4、E1 |
| [C13] | mise: task の `env` はその task の command の環境変数で、`depends` の task には渡らない。`run` から起こした task (`mise run other-task`) は、子 process として継承する | tool-defined。同じ tag の `docs/tasks/task-configuration.md` の `env` (「They are not passed to its `depends` tasks. A task started from `run`, as `mise run other-task` is here, inherits them like any child process.」) | PR-b plan §4.4 (`ci-full`)、§4.6 (test の環境の隔離) |
| [C14] | mise: 既定では、失敗した task が run を止める。まだ走っている task を SIGTERM で止め、新しい task を始めない (その run が負っている `depends_post` を除く)。run は失敗した task の status で終わる。**止めた task の終了を待ってから終わるかは書いていない** | tool-defined。同じ tag の `docs/tasks/running-tasks.md` の「When a task fails」。待つかどうかは measured (mise 2026.12.5、PR-b plan §4.4 の「扱い」の結果、記録は `/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/an4/prb-e1/`): 兄弟の赤 (E1 (f)) では lock が leaf の終わりの後に空き、wrapper の PID への SIGTERM (E1 (e)) でも同じ (新しい形 `t_sent=0.44 leaf_end=1.97 lock_free_after_signal=['2.04']`、基準 `t_sent=0.20 leaf_end=1.73 lock_free_after_signal=['1.77']`)、process group 全体への SIGHUP (E1 (e3)) でも同じ (新しい形 `t_sent=0.46 leaf_end=1.96 lock_free_after_signal=['2.05']`、基準 `t_sent=0.15 leaf_end=1.69 lock_free_after_signal=['1.72']`)。process group 全体への SIGINT (E1 (e2)) では外側の mise が待たずに終わり、leaf が lock の後まで残った (新しい形 `t_sent=0.47 leaf_end=1.99 lock_free_after_signal=['0.49']`、基準 `t_sent=0.24 leaf_end=1.75 lock_free_after_signal=['0.26']`)。どれも今の形 (基準) と同じ | PR-b plan §4.4 (兄弟の赤)、J6 |
| [C15] | mise: `depends_post` は、その task が始まっていれば成否に依らず走る。その task の `depends` が先に失敗すると skip される | tool-defined。同じ tag の `docs/tasks/task-configuration.md` の `depends_post`。今の `mise.toml` の comment の観測 (2026-12-06、赤の `tools-test` の run で ci-sweep の行が無い) と合う | PR-b plan §4.4 (PR-b は `depends_post` を使わなくなる) |
| [C16] | mise: task の `lock` は `$MISE_STATE_DIR/task-locks` の file lock で、`run` が起こした task の間も保たれる。`mise.toml` は `lock` の key を持たない | tool-defined (同じ file の `lock`) + measured (`/usr/bin/grep -c '^lock' mise.toml` は 0、同じ形の対照 `'^run'` は 20) | PR-b plan の E1 (a) (入れ子の run が mise の lock で待たない) |
| [C17] | mise: `depends` の task が失敗すると、それに依る task は始まらない (`--continue-on-error` を渡さない限り) | tool-defined。同じ tag の `docs/tasks/architecture.md` の「Choose a dependency type」の表 (「Before this task; this task does not start if it fails」) | PR-b plan §4.4 (`ci-rust` の `run` = sweep)、E1 (d) |
| [C18] | mise: `wait_for` は、名指した task が同じ run に在る時だけその終了を待ち、無ければ足さない。複数の task は `:::` で 1 つの run に並べる (`mise run start-services ::: integration-test` は `start-services` を先に走らせる) | tool-defined。同じ file の `wait_for` と、`docs/tasks/running-tasks.md` の `:::` | PR-b plan §4.4 (`ci-rust` の `wait_for = ["deny"]`、`mise run deny ::: ci-rust`)、E1 (d) |
| [C19] | git: 集合 1 は `git rev-list --parents --ancestry-path <B>..HEAD` の 1 本で、範囲のうち `B` の子孫の各 commit と親の列を読む (draft 7 は `git log --format='%H %P' <B>..HEAD` と別の rev-list の 2 本。辺の条件を満たす辺は ancestry path の上の commit にしか無いので数える辺は同じ — PR-b plan §3.1 の 1 本の形)。`log.showSignature` が true なら git-log は `--show-signature` を仮定し、署名の検証の行を出力に混ぜる (集合 1 は git-log を呼ばない)。`--diff-merges=separate` (merge を各々の親と別々に diff する) は親ごとに条件を掛けられない | 親の列と `log.showSignature` は tool-defined (git-log(1)・git-config(1)、git 2.56.1)。**measured** (PR-b plan §3.1 の C1〜C7、2026-12-10): 2 点の diff・既定 (`off`)・first-parent はそれぞれ GitHub の一覧の path を落とす状態があり、条件なしの親ごとの diff は main を取り込んだ branch (C5・octopus の C6) で取り込んだ main の変更を余分に出し、「親が base か base の子孫の辺だけ」(親が `rev-list --ancestry-path <B>..HEAD` ∪ {`B`} に在る) は C1〜C6・C8 で superset で、`L` が取り込んだ main と同じか新しい時は C5・C6 で GitHub の一覧と等しい (余分は `L` が古い時の main の辺と、branch の中で戻した path の 2 種類)。署名した commit で git-log には `No signature` の行が混ざり、`--no-show-signature` で消える (この否定の flag は文書の一覧に無く measured)。`git rev-list` (`--parents` 付きも) は設定 true でも署名の行を出さない (measured)。`diff.relative` は親ごとの `git diff` に効き、`--no-relative` で戻る | PR-b plan §4.2 の集合 1、S4 |
| [C20] | mise: top-level の `min_version` は、文字列なら hard の下限で、それより古い mise は error で止まり upgrade の案内を出す。`{ hard, soft }` の table も書ける。新しい版は止めない | tool-defined。`jdx/mise` の tag `v2026.12.5` の `docs/configuration.md` の「`min_version`」(`gh api 'repos/jdx/mise/contents/docs/configuration.md?ref=v2026.12.5'` で 2026-12-10 に読んだ) | PR-b plan §4.4・§4.8 の N9 |
| [C21] | mise: task の `run` は文字列か配列で、配列の要素には `{ task = … }` / `{ tasks = […] }` / `{ parallel = […] }` の step が書け、step は `depends` の辺ではない。`run_windows` は Windows で `run` の代わりに走る。`file` は script file を走らせる | tool-defined。同じ tag の `docs/tasks/task-configuration.md` の `run`・`run_windows`・`file` | PR-b plan §4.7 (共有の閉包の関数の形の赤) |

**M4 (PM 1684 (3)、2026-12-10)**: `/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/an4/` の `m4_replay.py` / `m4-replay.log` / `m4-control.log`。直近の merge 済み PR 40 件 (log の番号は #887..#928 で、#902 と #908 は一覧に無い) について、merge commit の ci.yml の filter に「完全一致 / `<dir>/**` の prefix 一致」の matcher を当てた結果が、その PR の run の gate された job (skipped か否か) と 40/40 で一致。内訳は `rust` true 24 / false 16、`config` true 8。prefix を外した対照は 18 件不一致。全 entry が 2 形のどちらか (`badpat=[]`)。file の一覧は `gh pr view --json files` (最大は 55 本で、100 件の上限に届いた PR は無い)。**留保**: filter は PR head でなく merge commit から読んだ (run と merge の間に main の filter が変わっていれば別物。40 件では差が出なかった)。完全一致を外した対照と rename を含む PR は測っていない (PR-a の S3 の mutant が前者を測る)。

**[C6] の測定** (measured、driver、2026-12-10。picomatch 2.3.1 を `npm pack` で取り、`pm('crates/**', {dot: true})` で呼んだ。probe: `/private/tmp/claude-501/-Users-kazuaki-orca-workspaces-elidex-wt-aiii/48b8fce7-eadc-4f35-a0c6-64266e74139c/scratchpad/pm_probe.js`。plan-review r1 の Axis 4 が regex を手で読んで「dot の segment は当たる」とした読みを、この測定が退けた):

| path | 結果 | [C6] の枝 |
|---|---|---|
| `crates/x` | true | 条件の中 |
| `crates/./x` | false | (ii) |
| `crates/../x` | false | (ii) |
| `crates//x` | true | 空の segment |
| `crates/.` | false | (ii) |
| `crates` | true | (iii) |
| `crates/a/./x` | false | (ii) |
| `crates/a/../x` | false | (ii) |
| `crates/a//x` | true | 空の segment |
| `crates/a<LF>b` | false | (i) |

---

## §1 位置と最終形

**位置。** この program は至上命題の検証そのものではなく、その検証を運ぶ gate を扱う。2 つのことをする。(1) GitHub の path filter の抜けは、gate された job (`check`・`feature-profiles`・`deny`) を黙って skip させ、engine の不具合を merge まで通す。今それを拾っているのは「local の `mise run ci` が毎回全部を走らせる」という、誰も設計していない backstop だけ。これを構造 (tracked な全 path の分類の検査) に置き換える。(2) そのうえで、Rust を含まない変更 (plan memo・skill の文・Python の test) で local の cargo を走らせない。paydown の終了条件 (PM 118) のうち CI を緑に保つ項は gate が回る速さに依り、全 lane が push の前に `mise run ci` を払う。順は PM 1680 (CI/tools の列の「案 4」)。

**PR-b の後に弱くなるもの。** (1) が構造に置き換えるのは「分類されていない新しい path」を見つけることまで。分類の判断そのものの誤り (PR-a plan §8 の R1〜R3: prefix で除外した `.claude/**`・`docs/**` に cargo の入力を置く、字面に出ない path の読み、filter の action の側) は、今は push の前の local の full run が拾う。PR-b の後は local もその検査を skip するので、拾うのは merge の後の main の push run (gate の `|| github.event_name == 'push'` で全 job が走る) になる。受け手は在るので欠陥ではないが、気づく時点が push の前から merge の後に動く。user が PR-b を選ぶ材料として PR-b plan §7 の「変わること」に同じ 1 点を書き、§8 にも残す (architect 構造 review r1 の注 1)。

**選択肢。** 出し切った一覧 (元の設計 `/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/ci-speed/design-2026-12-05.md` §1 と draft 1 から):

| 案 | 中身 | 処分 |
|---|---|---|
| (A) | filter を tracked な 1 file に置き、文法を 2 形 (完全な path / `<dir>/**`) に制限して、dorny と local の両方がその file を読む | **採用** |
| (B) | ci.yml の `changes` job が script で filter を計算する (dorny をやめる) | 棄却。`changes` job に interpreter を持ち込み、ci.yml の `tools` job の comment の job 境界を崩す。fork PR の変更 file の取得も自前になる |
| (C) | local 用の列を別に書き、一致を検査する | 棄却。定義が 2 つになる (*One issue, one way*) |
| (D) | local の matcher として実物の picomatch を node で走らせる | 棄却。`tools` job は node を宣言していない (同じ job 境界)。文法を 2 形に制限すれば意味は自明で、実 PR の replay と実物の probe で確かめられる |
| (E) | complement check だけを入れ、local は絞らない (PR-a で止める) | PR-a の終わりの状態としてはそれだけで成り立つ (§5.3)。program の終わりとしては採らない — 目的の (2) が残る。ただし PR-b は user の確認を要るので、確認が得られなければここで止まる (PR-b plan §7) |
| (F) | local の scope の script を lock と mise の間に置き、script が走らせる aggregate を選ぶ | 棄却。`tools-test` に届くかどうかが script の中身に依り、TOML の reader から保護の経路が見えなくなる (J4) |
| (G) | 全部を走らせる入口を 2 つ目の graph (`ci-run-full`) として持つ | 棄却。task の列と sweep の置き方が 2 箇所になる。E1 で env が届かないと分かった時だけの代替 (PR-b plan §4.4) |
| (H) | local の変更集合を GitHub の PR の file 一覧から取る | 棄却。PR を作る前の push 前の検査に使えず、network に依る |

**最終形。** filter の定義は 1 file、読み手は 2 つ (dorny と local) で、食い違える書き方は文法が受け付けない。tracked な全 path は「filter に当たる」か「理由付きで cargo の入力でない」のどちらかちょうど 1 つに分類され、新しい path は分類するまで赤 (*Security by structure* を tooling に当てた形)。local の `ci` は 1 つの graph で、常に走る半分 (`trip-wires`・`tools-test`) は TOML の `depends` だけで辿れ、gate される半分だけが判定を通る。判定できない時は全部を走らせ、人が与えられる上書きは「広げる」だけ。

---

## §2 slice をまたぐ不変条件

J1〜J7 は 1 つの観測 (gate された cargo の検査が、走るべき変更で必ず走るか) の 7 つの不変条件で、21 組が交わる。組の交点は per-PR plan の §2 が 1 行ずつ持つ。ここは「どの slice が成立させ、どの slice が保つか」と「組がどこに書かれているか」だけを持つ。

| 不変条件 | 中身 (1 行) | 成立させる | 保つ |
|---|---|---|---|
| **J1** 単一定義 | `rust` / `config` の path の列は tracked な 1 file (`.github/ci-paths.yml` (NEW)) にだけあり、読み手はすべてその file を読む。ci.yml に inline の列は残らない | PR-a (file と dorny の読み) | PR-b (2 人目の読み手 = local が同じ file を同じ reader で読む。列を写さない) |
| **J2** 照合の一致 | 同じ file と同じ変更集合に対して、local の matcher の (`rust`, `config`) は dorny の output と同じ ([C6] の条件の下で)。local の変更集合は PR の変更集合の superset にしかならない (local の `origin/main` の古さに依らない: 親が base か base の子孫である辺ごとの和、[C19]。前提は (P1) local の `origin/main` から GitHub の main までに merge commit が無く、local の merge-base が 1 つであることと、(P2) main が書き換えられないこと — (P1) の前半は手順 (squash merge だけ) と 2026-04-02 以降の観測で成り立ち、ruleset は merge commit を禁じない。後半は local が毎回確かめ、merge-base が 2 つ以上なら前提の外として full、PR-b plan §4.2・§8.2 の R9)。local が判定に使う filter は作業ツリーと `refs/remotes/origin/main` の 2 つの版の OR で、merge ref の版との差は最後の fetch の後の main の変更だけ (PR-b plan §8.2 の R8) | PR-a (matcher の半分: 文法・`matches`・replay・probe) | PR-b (変更集合の半分: superset と、条件の外の path の扱い、filter の 2 つの版)。PR-a の G1 (dorny の step を commit の SHA で pin。action の実装を変える bump は G1 を赤にし、E4 のやり直しを伴う。PM 1688、architect 構造 review r1 の注 2) |
| **J3** 分類の全域性 (complement) | tracked な全 path は「filter に当たる」か「理由付きで cargo の入力でないと分類済み」のどちらかちょうど 1 つで、cargo の入口は prefix で除外した dir の下に無い。gate された run が名指す path (その text から推移的に名指す action と script を含む) は、その run を gate する key の列に当たる。`crates/` の中の code は `crates/` の外を literal で読まない | PR-a (GitHub の gate された job が名指す path まで、job ごと。PR-a plan §4.4 の P1c・P3) | PR-b (local の gate された task が名指す path に広げる) |
| **J4** ungated の無条件性 | `ci` が緑 ⇒ `trip-wires` と `tools-test` が無条件に走って通った。経路 `ci` → `ci-run` → `tools-test` は TOML の `depends` だけで辿れ、間に script を挟まない | PR-b (PR-a は `mise.toml` に触れないので、今の pin のまま成り立っている) | — |
| **J5** fail-safe | 判定できない時は full。tree の欠陥 (filter file が無い・文法外) は赤。黙った skip は無い。人が与えられる上書きは「広げる」だけ | PR-b (local の判定)。GitHub の側 (file が無ければ `changes` が赤) は PR-a | — |
| **J6** lock の被覆と sweep | `ci` / `ci-full` が走らせるものは、入れ子の `mise run` と ci-sweep を含めて全部、lock を持つ wrapper の子の寿命の中で始まり、次の測った場合はその中で終わる (保証は測った場合に限る): 緑 (E1 (a))、兄弟の赤 (E1 (f)、赤の場合に lock と leaf の前後を測ったのはこれだけ)、wrapper の PID への SIGTERM (E1 (e))、process group 全体への SIGHUP (E1 (e3))。例外は process group 全体への SIGINT (端末の Ctrl-C の形、E1 (e2)): wrapper と外側の mise は止めた task の終了を待たずに終わって lock が空き、終わりかけの cargo の leaf が lock の後まで残り得る。同じ group への SIGHUP では外側の mise が leaf を待ち、窓は無い (どちらも今の形と同じ。PR-b plan §8.2 の R6、測定は [C14])。どの場合も ci-sweep は始まらない。測っていない場合は保証せず、wrapper への SIGKILL は定義上すべてを孤児にする。ci-sweep は同じ run の cargo の検査と `deny` が緑で終わった後にだけ走り、cargo の検査とは並ばない。ungated の兄弟 (`trip-wires`・`tools-test`) とは並び得るので、ungated の task (と後から足す member) は cargo を呼ばず `target/` を読み書きしない (PR-b の P5 が pin、tier (2)) | PR-b | PR-b の P5 (ungated の側への要求) |
| **J7** 対応表と手順の文 | 「ci.yml の job → filter の output → local の task」は 1 つの表で、job → output と output → task の向きが pin される (task の集まりの中身は pin しない、tier (2))。comment・skill・README・`CLAUDE.md` の文は実際に走るものを言う | 両方 (各 PR が自分の変更の文を同じ commit で。PR-a = ci.yml・filter file・`.github/actions/pinned-cargo-deny/action.yml` の comment、PR-b = 対応表と手順の文) | — |

**組の置き場** (21 組すべてがどちらかの plan の §2 に 1 行ある):

- PR-a plan §2: J1・J2・J3・J7 の間の 6 組 (PR-a の時点の版)。
- PR-b plan §2: J4・J5・J6 を含む 15 組 (相手が J1・J2・J3 の組を含む — slice をまたぐ組はすべて PR-b の側に書く。PR-b が PR-a の終わりの状態の上に立つので)、および PR-b で中身が変わる 5 組 (J1 × J2、J1 × J3、J1 × J7、J2 × J7、J3 × J7) の PR-b の側の版。

**PR-b が PR-a の終わりの状態に置く前提** (PR-a の exit criterion がこれを満たす。PR-b の plan-review はこれを与件として読む):

1. `.github/ci-paths.yml` が在り、`rust` / `config` の列はそこにだけ在る。ci.yml の `filters:` はその path で、pin G1〜G3 が live の tree で緑。
2. `scripts/ci_paths.py` が `read_filters(text)`・`read_filters_file(path)` (file を `newline=""` で開いて前者を呼ぶだけ、PR-a plan §4.2)・`matches`・`outputs`・`irregular`・`FilterError` を持つ (process を起こさない、標準 library だけ)。文法は 2 形で、S1〜S3 が緑。
3. complement の P0〜P4 が live の tree で緑で、分類の表は `scripts/test_ci_paths_complement.py` に在る。
4. 実物の dorny が file path 形の `filters` を読み、true と false の両方を返すことが、PR-a の PR body に run id 付きで記録され、同じ run が `scripts/test_python_suites_ci.py` の `DORNY_E4_RUN` に在って、ci.yml の dorny の SHA がその record の SHA と等しい (E4、pin G1)。
5. `config` の列は `crates/**` (PM 1685 Q1) と `rust-toolchain.toml`・`rust-toolchain` (PM 1689 (2)) を持つ。
6. `mise.toml` は PR-a で変わっていない: `mise run ci` は全部を走らせ、`mise_problems` の pin は今のまま。

---

## §3. Spec coverage map

**No spec surface** — CI の workflow・shell と Python の tooling・その pin・手順の文だけで、web の spec が定める振る舞いに触れない。外部の事実は §0.5 の表。行ごとの対応は per-PR plan の §3 が持つ (preflight の対象はその 2 本)。

| Spec section | Step | Branch | Touch | Full enum | User-input flow |
|---|---|---|---|---|---|
| none (this family) PR-a plan §3 | `filters` の入力の形 / 変更 file の出所 / 照合 / output / 動く tag / tracked path の母集団 | PR-a plan §3 の各行 | ci.yml の `changes` job、`read_filters`・`matches`・`outputs` (NEW)、complement の検査 (NEW) | ✓ (PR-a plan) | yes (PR の file 名、tracked な path) |
| none (this family) PR-b plan §3 | local の変更集合 / 判定できない時 / 入れ子の `mise run` / task の `env` / 兄弟の赤 / `depends_post` | PR-b plan §3 の各行 | `changed_paths`・`decide` (NEW)、`mise.toml` の `ci` の graph | ✓ (PR-b plan) | yes (変更された file 名、環境変数) |

---

## §4 今の現状の表

`origin/main` (8bba459a) のうち、この program が置き換える箇所。行番号は 8bba459a のもの (`sed -n '<a>,<b>p' <file>` で引ける)。Tier は (1) = filter の抜けに直結、(2) = それ以外。

| Site | Syntax | Emits | Observable | Tier | Slice |
|---|---|---|---|---|---|
| `.github/workflows/ci.yml` :33–:75 (`filters: \|` と inline の列) | PR の変更 file | `rust` / `config` | 列の定義が ci.yml の中にだけあり、local は読めない | (1) | PR-a |
| 同 :62–:75 (`config` の列) | workspace member の `Cargo.toml` の `license` 欄だけを変える PR | `config` = false | `deny` job が skip される (`deny.toml` は private の除外を持たないので member の `license` 欄は deny の入力) | (1) | PR-a |
| (無い) | filter のどれにも当たらない新しい tracked path | 何も出ない | cargo の入力を filter の外に足しても、GitHub は gate された job を skip する。拾うのは local の full run だけ | (1) | PR-a |
| `.github/actions/pinned-cargo-deny/action.yml` :19–:21 (comment) | `cargo-deny` の版上げ | 「ci.yml の `config` の path filter に足す」 | PR-a の後は列が `.github/ci-paths.yml` に在るので、comment が古い場所を指す (PR-a plan-review r1 IMP-8) | (2) | PR-a |
| `mise.toml` :173–:189 (`[tasks.ci-run]` の `depends`) | 任意の変更での `mise run ci` | cargo 系の task 全部 | docs だけの変更でも cargo が走る | (2) | PR-b |
| 同 (`depends_post = ["ci-sweep"]`) | 緑の run / 赤の run | sweep が走る / 走らない ([C15]) | lock の被覆が「mise が内側の run の終了前に走らせた時だけ」(同 :162–:171 の comment) | (2) | PR-b |
| (無い) | ci.yml :121 の Fixture boundary の step に当たる local の task | 何も走らない | local の `ci` が緑でも GitHub の `check` がこの step で赤になり得る | (2) | PR-b |
| `.claude/skills/pre-push/SKILL.md:29`・`:31`、`.claude/skills/drive/SKILL.md:176` (太字の「local の full CI」と本文)、`.claude/skills/drive/codex.md:32` (「Claude lane の full run」と 2 文)、`.claude/skills/elidex-review/SKILL.md:35`、`README.md:86`、`CONTRIBUTING.md:16`・`:23`、`.claude/skills/external-converge/project.md:13`、`.claude/skills/external-review/project.md:17`、`mise.toml:163` (`[tasks.ci]` の `description`「Run all CI checks locally」)、`CLAUDE.md:54`・`:65` | 手順の文 | 「`mise run ci` は全部を走らせる」という読み | PR-b の後は偽になる文と、そのままで真の文が混ざる (PR-b plan §6 が 1 行ずつ分ける) | (2) | PR-b |

---

## §5 Slice plan

### §5.1 表

| # | Slice | Primary module(s) | Slot | Tier | Deps |
|---|---|---|---|---|---|
| 1 | **PR-a — filter を 1 つの file に、matcher の一致の証拠、complement check。** J1 を成立させ、J2 の matcher の半分と J3 を成立させる。`config` に `crates/**` (PM 1685 Q1) と `rust-toolchain.toml`・`rust-toolchain` (PM 1689 (2)) を足す。local の `mise run ci` は変えない。plan = [PR-a plan](2026-12-scoped-local-ci-pr-a-filter-file-complement.md)。Acceptance: その §9 (exit criterion) | `.github/ci-paths.yml` (NEW)、`.github/workflows/ci.yml`、`scripts/ci_paths.py` (NEW)、`scripts/test_ci_paths.py` (NEW)、`scripts/test_ci_paths_complement.py` (NEW)、`scripts/ci_paths_replay.json` (NEW)、`scripts/python_suites_readers.py`、`scripts/test_python_suites_ci.py`、`.github/actions/pinned-cargo-deny/action.yml` (comment) | `#11-ci-actions-sha-pin` (開く、§8、PM 1688) | (1) | — |
| 2 | **PR-b — local の `mise run ci` を同じ file で絞る。** J4・J5・J6 を成立させ、J2 の変更集合の半分を成立させ、J3 を local の gate された task に広げる。`ci-full`、sweep の移動、`fixture-boundary` の task、手順の文と `CLAUDE.md` の案。plan = [PR-b plan](2026-12-scoped-local-ci-pr-b-local-scope.md)。Acceptance: その §9 (exit criterion) | `scripts/ci_scope.py` (NEW)、`scripts/ci-scope.sh` (NEW)、`scripts/test_ci_scope.py` (NEW)、`mise.toml`、`.github/ci-paths.yml`、`scripts/test_ci_paths_complement.py`、`scripts/python_suites_readers.py`、`scripts/test_python_suites_ci.py`、skill・README・`CONTRIBUTING.md`・`CLAUDE.md` の文 | — | (1) と (2) | 1 |

### §5.2 切り方の根拠

境界は不変条件の軸に沿う。PR-a は **定義と分類の軸** (列がどこに在り、誰がどう読み、tracked な path がどう分けられるか — J1・J3 と、J2 のうち path 1 本と pattern 1 本の照合)。PR-b は **local の実行の軸** (何を変更とみなし、判定できない時にどう倒し、何をどの順で lock の中で走らせるか — J4・J5・J6 と、J2 のうち変更集合)。2 つの軸は観測が別である: PR-a の検査は変更集合も `mise.toml` の graph も知らず (process を起こすのは `git ls-files` の 1 つだけ)、PR-b の検査は filter の列の中身を見ない (scratch の filter file と scratch の repo で判定と起動を見る)。持ち主はどちらも CI/tools lane で、分野の境界をまたがない。

draft 1 が分けない理由にした「分けると『ci.yml は file を読むが local は読まない』中間状態が main に乗る」は成り立たない (plan-review round 1 の Axis 3、PM 1686): PR-a の後、定義は 1 つで読み手も 1 人 (dorny) であり、local は filter を持たない (全部を走らせる)。2 つ目の定義も、古い経路と新しい経路の並存も無い。

tier の境界とも合う: PR-a は全体が tier (1) で、engine と同じ厳密さの control を付ける。PR-b の tier (1) は「skip と判定する条件」(変更集合の superset と fail-safe) だけで、残りは tier (2)。

### §5.3 各 slice の終わりの状態

- **PR-a の後**: filter の列は `.github/ci-paths.yml` にだけ在り、ci.yml はその path を渡す。`tools` job (ungated) が、文法・照合 (実 PR 40 件の replay と mutant)・全 path の分類・ci.yml の `changes` job と gate の式を毎 PR で検査する。`deny` は `crates/` の下の変更と toolchain file の変更でも走る (PM 1685 Q1、PM 1689 (2))。local の `mise run ci` は今と同じく全部を走らせる。これは **1 つの機構** で、strangler の中間状態ではない。この状態はそれだけで landing に値する: 「気付かれていない backstop」が構造の検査に置き換わり、PR-b が来なくても残る。
- **PR-b の後**: local の `mise run ci` は同じ file を同じ reader で読み、`rust` / `config` に当たる変更がある時だけ対応する cargo 系の task を走らせ、何を走らせ何を skip したかを 1 行ずつ出す。`trip-wires` と `tools-test` は常に走る。ci-sweep は cargo の検査と `deny` が緑で終わった後に、lock の中で走る (`ci-rust` の `run`。順は mise の `depends` と `wait_for`)。ungated の兄弟とは並び得て、ungated の task が cargo も `target/` も使わないことを P5 が pin する。分類の判断の誤りに気づく時点は merge の後の main の run に動く (§1、§8)。`mise run ci-full` が全部を走らせる。Fixture boundary の検査が local にも在る。

### §5.4 終端の単位

PR-a と PR-b は、承認済みの umbrella の下で plan-review を通った per-PR slice = 終端の単位 (`.claude/skills/elidex-plan-review/SKILL.md`「When to invoke」の base case)。どちらも `.github/ci-paths.yml` と pin の file を触るが、同じ file を触ること自体は再分割の理由にしない (同じ節)。

### §5.5 PM 1686 の分け方からの調整

PM 1686 の分け方 (PR-a = filter file・`config` += `crates/**`・complement・M4 の replay と mutant・dorny の probe・J1 / J3 と J2 の matcher の半分。PR-b = `ci_scope.py` / `ci-scope.sh`・mise の graph・`ci-full`・sweep・`fixture-boundary`・文書と `CLAUDE.md`・J2 の local の側・J4〜J6・J7) を、中身が求める 4 点で調整した。境界は動かしていない。

1. **reader と matcher は PR-a の module (`scripts/ci_paths.py`) に置く。** draft 1 は `scripts/ci_scope.py` の中に置いていた。complement check と replay は PR-a で matcher を使うので、process を起こさない純粋な半分を別の module にし、PR-b の `ci_scope.py` がそれを import する。matcher の定義は 1 つのまま。
2. **`rust` への `scripts/doc-changed.sh` の追加は PR-b。** この script を読むのは local の `doc` task だけで、GitHub の gate された job は読まない。filter に入れる理由 (local の gate された task が名指す path は filter に当たる = complement の P3 (a)) が PR-b で生まれるので、entry も検査も PR-b に置く。PR-b は filter file を触るので、その PR の CI は全 job を走らせる (file 自身が両方の key に入っている)。 同じ PR-b が `config` に `mise.toml` も足す (local の `deny` task は `mise.toml` で定義されるので、その編集が local の `deny` を skip させない。GitHub の `deny` も `mise.toml` の編集で走る。PR-b plan §4.7、pre-push の `/code-review` の A)。
3. **key の結び (draft 1 の S8) を 2 つに割る。** 「filter file 自身が全 key に当たる」と「live の key の集合 == ci.yml の gate の output の集合」は PR-a (S8a、G3)。「live の key の集合 == local の `GATED` の output の集合」は PR-b (S8b)。
4. **J7 は両方の PR に掛かる。** 各 PR が自分の変更の文を同じ commit で書く。ci.yml の `tools` job の Timeout の再導出も各 PR (どちらも member を足す)。

---

## §6 他の program との面

| 相手 | 面 | 決め方 |
|---|---|---|
| **ci-lock** (`docs/plans/2026-12-local-ci-exclusive-lock.md`、#927 で着地、6d0e8163) | `mise.toml` の `[tasks.ci]` の `run` 文字列、`scripts/ci_lock.py`、`mise_problems` の pin、R1 / R5 と slot | `ci` の `run` 文字列と lock の機構は変えない。PR-b は `ci_lock.py` の `run(argv, env)` を import して使うだけ (2 つ目の実装を書かない)。`[tasks.ci-run]` の形は変わるので `mise_problems` は PR-b が同じ commit で更新する。lock の plan の R5 (lock より古い base の worktree が打つ lock 無しの run) は続いていて、この program は増やしも減らしもしない (PR-b plan §8.1 の 2) |
| **tools-test の並列** (`docs/plans/2026-12-tools-test-parallel-members-umbrella.md`、#915 / #918 で着地) | `tools` の member の数と時間、既定の J。同 umbrella §6 の行: 「案 4 が `tasks.ci` の形を変えるなら、その PR が自分の final head で R3 を回し直す」 | PR-b が `tasks.ci-run` の形を変える (`tools-test` は cargo の task と同時に走るまま — cargo の側が入れ子の `mise run` の下に移るだけ)。PR-b の final head の pre-push の `mise run ci` を、その回し直しの 1 run として記録する (PR-b plan §5.3 の E3 (a)。J を CPU 数に上げた run は足さない — PR-b plan §10 の Q-b2、PM 1688。PR-b は member の同時数も、`tools-test` と並ぶ cargo の集合も変えない)。Timeout の再導出は各 PR |
| **PR-M1** (#923 で着地、67712b1c。`feature-profiles` job と `[tasks.check-profiles]`) | 対応表の `feature-profiles` の行、PM 1671 / PM 1672 | `feature-profiles` は `rust` で gate される job として分類する (G2)。local の `ci` には入れない (PM 1671)。PM 1672 が残した local の mirror (`doc` と `scripts/doc-changed.sh`、`check-default`) は `ci-rust` の中に残る |
| **Codex lane の `~/.codex/bin/ci-step`** (global、repo の外) | 許可表 (今は `ci` + `[tasks.ci-run]` の task + `ci-sweep`) | この program は触らない (PM 1685 Q2)。PR-b の後、`ci-run` の task は `ci-gated` / `trip-wires` / `tools-test` になり `fixture-boundary` が増えるので、許可表は実態とずれる。Codex lane は PM 1638 で停止中で、再開の時に PM が形を決める。`.claude/skills/drive/codex.md:32` は PR-b が、どちらの形でも偽にならない文に直す |
| **python-pin program** (`docs/plans/2026-10-python-pin-umbrella.md`) | `tools` の Timeout の行 | 後に入る PR が自分の run から足す (raise-only)。文面は重ならない |
| **ADR / docs/design / docs/architecture** | 無い (`git grep -l -i 'paths-filter\|ci-paths\|Detect changes' -- docs/design docs/architecture` は 0 件、2026-12-10。対照: 同じ式を `-- .github` に向けると `.github/workflows/ci.yml` が出る) | — |

---

## §7 順序

PR-a → PR-b。未着地の前提は無い (base は origin/main 8bba459a。ci-lock #927 と PR-M1 #923 は着地済み)。PR-b の実装は、自分の plan-review に加えて user の確認 (PR-b plan §7) の後。CI/tools lane の中の順は PM 1680。`dependency-order.md` (architect の state) への記入は architect の構造 review が決める — この program は engine の component を持たないので、技術的な依存は「ci-lock の後」だけ。

---

## §8 Defer slots

| Slot | Why deferred | Trigger | Re-eval |
|---|---|---|---|
| `#11-local-ci-unlocked-cargo-sweep-race` | この program が開く slot ではない。ci-lock の plan (`docs/plans/2026-12-local-ci-exclusive-lock.md` §8) が定めた slot で、台帳に登録済み (PM 1682 Q2。#927 の landing、`/Users/kazuaki/repos/send.sh/elidex-pm-trial/PORTFOLIO-2026-10-26.md:1364`)。PR-b の着地の時、pmo が行の comment の pointer を `mise.toml` の `[tasks.ci-rust]` の comment に行番号なしで直す。PR-b は R1 の「lock の外の入口」の列に `ci-gated` / `ci-rust` の直打ちを足す (driver が landing の報告で PM に伝える)。sweep は `rust` が true で緑の run だけになるので、重なる機会は減る方向 | ci-lock の plan §8 のまま | 2027-01-15 (同 slot の値) |
| `#11-ci-actions-sha-pin` (NEW、owner CI/tools、PM 1688) | PR-a は dorny の step だけを commit の SHA で pin する (J2 の証拠がその実装に対するもので、tier (1) の主張の一部だから)。ci.yml と `.github/actions/` の他の action は tag のまま。それらを SHA に変換するのは tier (1) の主張に入らず、この program の範囲の外。**台帳への登録**: PR-a の landing で pmo がこの行を merge commit の本 §8 から写す (PR-a plan §7 の 5。先例は #927 の landing、`/Users/kazuaki/repos/send.sh/elidex-pm-trial/PORTFOLIO-2026-10-26.md:1364`) | 次の Dependabot の `github-actions` の PR (`.github/dependabot.yml` の weekly の更新) か Re-eval-date の、早い方。PR-a の着地は trigger にしない (着地の時点で成り立つので、実際には日付だけの slot になる。plan-review r1 の MIN-10) | **Re-eval-date**: 2027-01-15 (PM 1688) |
| — | 上の 2 件のほかに 0 件。per-PR plan の residual は範囲の明示で、受け側は各 plan の §8 に書く | — | — |

**PR-b の後に受け手が動くもの (slot ではない)**: 分類の判断の誤り (PR-a plan §8 の R1〜R3) に気づくのは、今は push の前の local の full run、PR-b の後は merge の後の main の push run (§1)。受け手は在るので slot を開かない。PR-b plan §7 が user への文として同じ 1 点を書く。

---

## §9 Open questions

**PM への問い**: 無し (draft 2 の 3 つは PM 1688 で閉じた。下)。

**閉じた問い (記録)**: draft 1 §10 の Q1 (`config` に `crates/**`) = 足す (PM 1685 Q1)。Q2 (`ci-step`) = この program は触らず、再開の時に PM が決める (PM 1685 Q2)。Q3 (`.claude/skills/drive/codex.md:32`) = PR-b で直す (PM 1685)。1 本か分割か = 分割 (PM 1686)。draft 2 の Q-a1 (dorny の pin) = commit の SHA (PM 1688、PR-a plan §10)。Q-b1 (docs だけの実物の run) = E1 (g) と E5 で受ける (PM 1688)。Q-b2 (R3 の回し直し) = E3 (a) の 1 run で受ける (PM 1688)。PR-a の SPLIT-DEFAULT = 1 本のまま、`config` += toolchain file = 承認 (PM 1689)。

**事実の確認**: 無し。draft 2 が残した E3 の隔離の手段の材料 (2026-12-09 の incident の command と環境変数の記録の場所) は、記録 (`/Users/kazuaki/repos/send.sh/elidex-pm-trial/PORTFOLIO-2026-10-26.md:1284`) が command を残していないので確かめようがなく、手段は 12-09 の lane への指示 (同 :1288) と PM 1688 で決まった (PR-b plan §5.3)。

---

## §10 Landing steps (umbrella-level) と provenance

1. この umbrella と 2 本の per-PR plan を PM に出す (path と head) → architect の構造 review → PASS と PM の go。
2. PR-a plan の `/elidex-plan-review` → 実装 → PR-a の landing (PR-a plan §9)。PR body に `config` += `crates/**`・`rust-toolchain.toml`・`rust-toolchain` (GitHub の filter の変更。PM 1685 Q1 と PM 1689 (2)、同じ類の穴として並べる) を書く。
3. PR-b plan の `/elidex-plan-review` → PM が PR-b plan §7 と §6.1 を user に見せる → user の確認の後に実装 → PR-b の landing (PR-b plan §9)。
4. PR-b の landing を PM に報告する: E5 の観測、slot の R1 に足す入口、`ci-step` の許可表が実態とずれたこと。

**Provenance.**

- 出発点: ci-speed の design (`design-2026-12-05.md` §1・§7、repo の外)。その §4 は撤回済みの ci-lock 設計 (ci-slot.sh・ticket・re-enter) を前提にしていて無効なので、着地した lock の上に組み直した。
- Draft 1 (2026-12-10、4cf5f590): 1 本の per-PR plan、384 行。J1〜J7、M4、文法の 2 形、complement の P1〜P4、graph、S / P / G / E の control。
- Draft 2 (2026-12-10): PM 1686 で umbrella + PR-a + PR-b に分けた。設計の中身で draft 1 から変えたのは 4 点: reader と matcher を `scripts/ci_paths.py` に分けた (§5.5 の 1)、`irregular` と P0 を足した ([C6])、sweep の順を mise の `depends` / `wait_for` に移し `deny` と `ci-rust` を 1 つの入れ子の run にした (PR-b plan §4.4)、新しい clone での実物の run (draft 1 の E3 (b)) をやめた (PR-b plan §5.3、§10 の Q-b1)。draft 1 の file はこの umbrella に改名した (接尾辞の無い名前を残すと「program 全体」と「その 1 片」のどちらを指すか曖昧になる)。同じ改訂で plan-review round 1 の指摘 (`/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/an4/round1-findings-4cf5f590.md`) と PM 1685 を畳んだ。行き先:

| round 1 の指摘 | 扱い | 行き先 |
|---|---|---|
| Axis 1: 0 件 (FP 1: 対応表は要らない) | — | — |
| Axis 2 IMP-A: 兄弟 (`tools-test`) が赤になった時、入れ子の cargo と lock | 適用 | §0.5 [C14]。PR-b plan §4.4 (兄弟の赤)、E1 (f)、J4 × J6、§8.2 の R6。同じ指摘から、sweep の順を script から mise の `depends` / `wait_for` に移した (script の子を 1 つにする。[C17]・[C18]、PR-b plan §4.4 の 2 つ目の選択) |
| Axis 2 IMP-B: `ELIDEX_CI_SCOPE` が `tools-test` と control に届く | 適用 | PR-b plan §4.6、S9、§3.2 |
| Axis 2 MIN: 「`origin/main` は fork point より古くならない」は偽 | 適用 | PR-b plan §4.2 (「merge-base は fork point か、それより古い」) |
| Axis 3 IMP: edge-dense なのに 1 PR | 適用 (PM 1686) | この umbrella §5 |
| Axis 3 MIN: J7 の「両方向に検査」 | 適用 | §2 の J7 (pin される向きを名指し)、PR-b plan §4.5 |
| Axis 3 MIN: J1 × J6・J2 × J6 の「交わらない」 | 適用 | PR-b plan §2 の 2 行 |
| Axis 3 MIN: R2 / R3 に受け側が無い | 適用 | PR-a plan §8 (各行に受け側) |
| Axis 4 IMP: mise の文書は 2 点とも書いている | 適用 | §0.5 [C12]〜[C18]。PR-b plan §3 の mise の行 (tool-defined + 版。E1 は実物の鎖の測定として残す) |
| Axis 4 MIN: picomatch の `**` の条件 | 適用 | §0.5 [C5]・[C6]。PR-a plan §4.3 (`irregular`)、P0、S2。PR-b plan §4.3 の行 8 |
| Axis 4 MIN: 「glob 記号なし」の行と rename の label | 適用 | §0.5 [C3] (source だけ)、M4 の留保。PR-a plan §3 |
| Axis 4 MIN: git の exit code は measured | 適用 | §0.5 [C11] |
| Axis 4 MIN: `diff.relative` の文 | 適用 (測り直した) | §0.5 [C10] |
| Axis 4 MIN: `v4` は動く tag | 適用 | §0.5 [C7]。PR-a plan §4.5・§8 の R3・§10 の Q-a1 |
| Axis 4 MIN: ungated の測定が `*trip-wire*.sh` の helper を見ていない | 適用 (広げて測り直した、0 行のまま) | PR-b plan §3.1 |
| Axis 5 IMP: §7 は user が見た本文を逐語で | 適用 | PR-b plan §7 |
| Axis 5 IMP: E3 の隔離 | 適用 | PR-b plan §5.3 の E3 |
| Axis 5 MIN: slot の台帳の行が未登録 | 適用 | §8 |
| Axis 5 MIN: 古い base の worktree (lock の plan の R5) が続くこと | 適用 | §6 の ci-lock の行、PR-b plan §8.1 の 2・§8.2 |
| Axis 5 MIN: `CONTRIBUTING.md:23` と `external-{converge,review}/project.md` | 適用 | §4 の最後の行、PR-b plan §4.1・§6.2 |
| Axis 5 MIN: Timeout の規則の第 2 節 | 適用 | PR-b plan §5.1 の共通の段 (待ちを持たない設計。持つことになったら記録) |
| Axis 5 MIN: 3.9.6 での手動の 1 run | 適用 | PR-a plan §5.3 の E-py (PR-a の plan-review r1 で S10 に置き換え、PR-a plan §11)、PR-b plan §5.3 の E-py |
| Axis 5 MIN: PM 1684 の引用は (1)〜(5) | 適用 | §0。draft 1 の「PM 1684 の 6 / 7」は PM 1671・PM 1685・PM 1686 の引用に替えた |

- Draft 3 (2026-12-10): architect の構造 review r1 (c5a9e45f、PASS、`/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/architect/reviews/2026-12-scoped-local-ci-umbrella.md-c5a9e45f.md`) の注 4 つと PM 1688 を畳んだ。設計の中身で変えたのは 2 点: dorny を SHA で pin した (PR-a plan §4.5・§4.6) と、ungated の task が cargo も `target/` も使わないことの pin P5 を足した (PR-b plan §4.7)。r1 が plan-review に回した 3 点 (PR-b plan §4.3 の行 7 と §4.2 の stack した branch、PR-a の最初の `NOT_CARGO_INPUT` の表、§4 の最後の行の一覧が尽きているか) はこの版では扱わず、plan-review に残す。行き先:

| r1 の注 / PM 1688 | 行き先 |
|---|---|
| 注 1: PR-b の後、分類の誤りに気づく時点が merge の後に動く | §1 の「PR-b の後に弱くなるもの」、§5.3、§8 の末尾、PR-b plan §7 の「変わること」 |
| 注 2: J2 を保つ者 = dorny の pin | §2 の J2 の「保つ」の欄に G1 |
| 注 3: sweep は「cargo の検査とは並ばない」に狭まる | §2 の J6、PR-b plan §2 の J6・J4 × J6、§4.4 (`mise.toml` の comment の案)、§4.7 の P5、§5.1 |
| 注 4: E1 (f) の結果で J6 の文が変わる時 | PR-b plan §5.3 の E1 (f) (umbrella §2 の J6 の行を同じ commit で直す) |
| PM 1688 Q-a1 | §0、§0.5 の [C7]、§8 の slot `#11-ci-actions-sha-pin`、PR-a plan §3・§4.5・§4.6・§5.1・§5.3・§6・§8 の R3・§9・§10 |
| PM 1688 Q-b1 / Q-b2 | §9、§6 の tools-test の行、PR-b plan §5.3 の E3 (a)・§10 |
| PM 1688 E3 | §9 の事実の確認、PR-b plan §5.3・§9 の 4 |

- Draft 4 (2026-12-10、b42f56f1・bd54d8f1): PR-a の `/elidex-plan-review` r1 (head 4dc6b054) の処分を [C1]・[C5]・[C6]・[C9] の行と [C6] の測定の表、§2 の J3・J7 と前提 4、§4・§5.1、§8 の slot の trigger と登録に畳んだ。行き先の表は PR-a plan §11 の 1 つ目の表。
- Draft 5 (2026-12-10): r1 の Step 4.5 の focused re-review (4dc6b054..bd54d8f1、20/20 attest、新規 IMP 2 / MIN 6、`/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/an4/pra-planreview-r1.md` の「Step 4.5 re-review」の節) と PM 1689 を畳んだ。umbrella の変更は PM 1689 の 2 項だけで、設計の中身は per-PR plan にある (PR-a plan §11 の 2 つ目の表)。行き先:

| Step 4.5 / PM 1689 | 行き先 (umbrella) |
|---|---|
| PM 1689 (1) (IMP-N2、PR-a は 1 本のまま) | §0 の PM 1689、§9 の閉じた問い |
| PM 1689 (2) (MIN-N3、`config` += toolchain file) | §0 の PM 1689、§2 の前提 5、§5.1 の 1 行目、§5.3 の PR-a の後、§9 の閉じた問い、§10 の 2 |
| IMP-N1・MIN-N1・N2・N4・N5 | umbrella の変更なし (PR-a plan §4.3〜§5.3・§8、PR-b plan §4.1・§4.7・§5.1・§5.3・§9) |

- Draft 6 (2026-12-10): PR-b の `/elidex-plan-review` r1 (head e07a0c4f、CRIT 0 / IMP 6 / MIN 15 / FP 2、`/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/an4/prb-planreview-r1.md`) の処分を畳んだ。umbrella の変更は §0.5 の [C11] (shallow・rev-parse の文書・cat-file) と [C19]〜[C21] (git log の merge の扱い、mise の `min_version`、task の `run` の型)、§2 の J2 (commit ごとの和と filter の 2 つの版)、§4 の最後の行 (文の site を 4 つ足した、A5-IMP-4)、§8 の slot の登録済み。行き先の表は PR-b plan §11。

- Draft 7 (2026-12-10): PR-b plan-review r1 の Step 4.5 (e07a0c4f..fef9465a、新規 IMP 3 / MIN 6、同じ記録の「Step 4.5」の節) の処分を畳んだ。umbrella の変更は §0.5 の [C11] (merge-base の `--all`・`--is-ancestor`) と [C19] (辺の条件付きの和と `--no-show-signature`)、§2 の J2 (superset の前提) と前提 2 (reader の 2 つの入口、R-MIN-4)。設計の中身は PR-b plan §4.2・§4.3・§4.7・§5.1・§7 と PR-a plan §4.2・§5.1。

- Draft 8 (2026-12-10): PR-b plan-review r1 の Step 4.5 round 2 (fef9465a..59d34dfd、新規 IMP 1 / MIN 11、同じ記録の「Step 4.5 round 2」の節) の処分を畳んだ。umbrella の変更は §0.5 の [C11] (`merge-base --is-ancestor` を `rev-list --ancestry-path` に、N-MIN-11) と [C19] (辺の条件の形、C8 の余分、rev-list と署名)、§2 の J2 (前提 (P1) を「`L..G` に merge commit が無く merge-base が 1 つ」に、N-MIN-7)。設計の中身は PR-b plan §3.1・§4.2・§5.1・§7 と PR-a plan §5.1 の S1。

- Draft 9 (2026-12-10): PR-b の pre-push の `/elidex-review` (head ea630e6d の後) の F1・F3 を畳んだ。umbrella の変更は §2 の J6 (process group 全体への SIGINT では cargo の leaf が lock の後まで残り得る、基準と同じ。architect 構造 review r1 の注 4 の場合)、§0.5 の [C14] (止めた task を待つかの測定値) と [C11] (`--parents` が親を刈らないことは tool-defined でなく measured)。設計の中身は PR-b plan §2・§3・§4.4・§8.2。

- Draft 10 (2026-12-10): PR-b の J6 の書き換えの focused re-check (Step 4.5、head e0f45543 の後、MIN 5 件) を畳んだ。umbrella の変更は §2 の J6 (SIGHUP (E1 (e3)) は SIGINT と違い窓を作らない、保証は測った場合に限る、wrapper への SIGKILL は定義上すべてを孤児にする) と §0.5 の [C14] ((e)・(e3) の値と、repo の外に移した E1 の記録の置き場)。R6 の構造の直し方と trigger は PR-b plan §8.2。
