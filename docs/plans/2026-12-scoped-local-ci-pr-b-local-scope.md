# PR-b plan — 案 4: local の `mise run ci` を ci.yml と同じ path filter で絞る (draft 10、2026-12-10)

## §0 Status

**Lane**: CI/tools。**Program**: 案 4、[umbrella](2026-12-scoped-local-ci-umbrella.md) (以下「umbrella」)。**Slice**: PR-b、umbrella §5.1 の 2 行目。**前の slice**: [PR-a plan](2026-12-scoped-local-ci-pr-a-filter-file-complement.md) (filter の file と complement。この PR はその終わりの状態の上に立つ — umbrella §2 の前提の 6 点)。

**Nature**: repo infrastructure — `scripts/ci_scope.py` (NEW) と launcher (NEW) と検査 (NEW)、`mise.toml` の `ci` の graph、`.github/ci-paths.yml` の entry 1 つ、complement の検査の拡張、pin layer の reader、手順の文 (skill・README・`CONTRIBUTING.md`・`CLAUDE.md`)。`crates/**` の diff は 0。

**Status**: draft 10 (2026-12-10。J6 の書き換えの focused re-check (Step 4.5) の MIN-1〜MIN-5 を当てた — §11 の 7 つ目の表。E1 (e3) (process group 全体への SIGHUP) を測り、J6 と R6 を測った場合だけの保証に直した。(e)・(e3) の結果を §4.4・§5.3・umbrella [C14] に。E1 の記録を `/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/an4/prb-e1/` に移した。R6 に構造の直し方 2 つ、R6・R10 に発火し得る trigger)。draft 9 (2026-12-10。pre-push の `/elidex-review` の指摘 F1〜F8 の処分を当てた — §11 の 6 つ目の表。E1 (e2) の結果で J6 の文を直した (§2 の J6・J4 × J6、§4.4 の「扱い」の結果、§8.2 の R6、umbrella §2 の J6 と [C14])、P5 の Python の残余を R10 に、`--parents` が親を刈らないことの段を [C11] と §3 で直した、pin の列に `scripts/test_ci_scope_graph.py`)。draft 8 (2026-12-10。pre-push の `/code-review` の指摘 A〜F を当てた — §11 の 5 つ目の表。`config` に `mise.toml`、`ci_scope.py` の 2 点 (行 1 の順・git の stderr)、P5 の述語の拡張、nested の job pool の測定、README / `CONTRIBUTING.md` の文言)。draft 7 (2026-12-10。実装の後の pre-push の `/simplify` で、集合 1 の commit と親の列を `git log` と `git rev-list` の 2 本から `git rev-list --parents --ancestry-path` の 1 本に替えた — §11 の 4 つ目の表。r1 の Step 4.5 round 2 (fef9465a..59d34dfd、新規 IMP 1 / MIN 11、同じ記録の「Step 4.5 round 2」の節) の driver の処分を当てた。行き先は §11 の 3 つ目の表。§7 の時間の A・B は #929 の着地の後に driver が測って入れる (§7 の「時間の名前」、§9 の 1)。draft 6 (2026-12-10、r1 の Step 4.5 の focused re-review (e07a0c4f..fef9465a、新規 IMP 3 / MIN 6、同じ記録の「Step 4.5」の節) の処分を当てた。行き先は §11 の 2 つ目の表。次は delta だけの focused re-review)。draft 5 (2026-12-10、この plan の `/elidex-plan-review` r1 (head e07a0c4f、CRIT 0 / IMP 6 / MIN 15 / FP 2、記録 `/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/an4/prb-planreview-r1.md`) の driver の処分を当てた。行き先は §11。次は focused の Step 4.5)。draft 4 (2026-12-10、PR-a の plan-review r1 の Step 4.5 の MIN-N1 (3.9 の run を record にする S11) と MIN-N4 (P3 の名前の境界、PR-a と同じ関数) を畳んだ。PR-a plan §11 の 2 つ目の表。同日、round 2 の N-1 (P3 の `$` の形の境界、同じ関数) を §4.7 の P3 (a) の 1 文に足した — PR-a plan §11 の 3 つ目の表)、実装前。draft 3 は architect の構造 review r1 の注と PM 1688 を畳んだ版 (umbrella §10)。`/elidex-plan-review` 必須。**加えて、plan-review の後・実装の前に user の確認を要る** (§7 と §6.1。PM が user に見せる)。**Base**: PR-a の着地の後の origin/main。下の行番号と件数は 8bba459a で読んだもので、PR-a が動かす所 (ci.yml、`scripts/` の file 数) は実装の時に引き直す。

**決まっていること (開き直さない)**: umbrella §0 (PM 1684 の (1)〜(5)、PM 1685、PM 1686、PM 1671、PM 1688) と umbrella §5 の切り方。§10 の Q-b1・Q-b2 は PM 1688 で決定済み、E3 の隔離は §5.3 (PM 1688)。`ci` の `run` 文字列と lock の機構は変えない。

**Tier**: tier (1) は「skip と判定する条件」— 変更集合が superset であること (§4.2 の辺の条件付きの和と、merge base の数の確かめを含む)、判定に使う filter の版 (§4.2 の 2 つの版の OR)、fail-safe (§4.3)、local の gate された task の分類 (§4.7 の P3 (a)、形の赤を含む)。control と mutant を付ける (§5.1)。それ以外 (起動の順・出力の文・sweep の時機・launcher・mise の版の下限・P5・文書) は tier (2) で、動く最も単純な形にとどめる (PM 1662 / 1665 の段)。

## §1 Goal

- **Goal**: local の `mise run ci` が、GitHub の `changes` job と同じ file (`.github/ci-paths.yml`) を同じ reader (`scripts/ci_paths.py`) で読み (どちらも PR-a の NEW。`scripts/test_ci_paths_complement.py` も同じ。読むのは作業ツリーの版と `refs/remotes/origin/main` の版の 2 つで、出力の OR を取る、§4.2)、cargo 系の task を絞る。Rust を含まない変更 (plan memo・skill の文・Python の test) で cargo を走らせない。
- **形**: `ci` の `run` 文字列は変えない (`bash scripts/ci-lock.sh mise run ci-run`)。`ci-run` の `depends` を「常に走る 2 つ (`trip-wires`、`tools-test`) + gate される半分の入口 1 つ (`ci-gated` (NEW))」にする。`ci-gated` は `scripts/ci-scope.sh` (NEW) を走らせ、それが filter と変更集合から `rust` / `config` を決め、当たった output の task だけを 1 つの `mise run` で起こす (`deny`、`ci-rust` (NEW))。ci-sweep は `ci-rust` 自身の `run` で、その `depends` (cargo の検査) がすべて緑の後にだけ走る。全部を走らせる入口は `mise run ci-full` (NEW)。
- **同時に閉じるもの**: ci.yml の `check` job の Fixture boundary の step (:121) に当たる local の task が無い。`[tasks.fixture-boundary]` (NEW) を `ci-rust` に入れる (PM 1684 (4))。
- **Non-goals**: `tools-test` の高速化 (元の設計の案 2、着地済み)。build の共有 (案 5)。Codex lane の `~/.codex/bin/ci-step` (global、PM 1685 Q2、§8.1 の 4)。`feature-profiles` の行を local の `ci` に入れること (PM 1671、§7)。lock の機構の変更 (`scripts/ci_lock.py` は関数を 1 つ import するだけで、中身は変えない)。

## §2 Coupled invariants

umbrella §2 の J1〜J7 のうち、この PR が成立させるのは J4・J5・J6 と J2 の変更集合の半分。J4・J5・J6 を含む 15 組と、この PR で中身が変わる 5 組をここに書く (J1・J2・J3・J7 の間の PR-a の時点の版は PR-a plan §2)。

- **J4 ungated の無条件性 (protected path)**: `ci` が緑 ⇒ `trip-wires` と `tools-test` が無条件に走って通った。経路 `ci` → `ci-run` → `tools-test` は TOML の `depends` だけで辿れ、間に script を挟まない。scope の判定はこの 2 つに届かない (判定の入力である環境変数が届くことは §4.6 で扱う)。
- **J5 fail-safe**: 判定できない時は full。tree の欠陥 (filter file が無い・文法外) は赤。黙った skip は無い (skip は必ず 1 行出す)。人が与えられる上書きは「広げる」だけ (`ELIDEX_CI_SCOPE=full`)。
- **J6 lock の被覆と sweep**: `ci` / `ci-full` が走らせるものは、入れ子の `mise run` と ci-sweep を含めて全部、lock を持つ wrapper の子の寿命の中で始まる。全部がその中で終わることを測ったのは次の 4 つの場合で、**保証はこの測った場合に限る**: run が緑で終わる時 (E1 (a))、兄弟の赤で終わる時 (E1 (f) — 赤の場合に lock と終わりの遅い leaf の前後を測ったのは (f) だけ。(b) は終わりの遅い leaf を持たず、外側の exit status と `ERROR task failed` の行だけを見る)、wrapper の PID に SIGTERM が来た時 (E1 (e))、process group 全体に SIGHUP が来た時 (E1 (e3))。**例外は process group 全体への SIGINT (端末の Ctrl-C の形、E1 (e2))**: wrapper と外側の mise は止めた task の終了を待たずに終わって lock が空き、SIGTERM を受けて終わりかけの cargo の leaf は親を失い、lock が空いた後まで残り得る。同じ group への signal でも SIGHUP (e3) では外側の mise が leaf の終わりを待ち、lock は leaf の終わりの後に空いた — 2 つの signal は振る舞いが違う。どちらも今の形 (基準) と同じで、この PR は窓を広げない (§4.4 の「扱い」の結果、§8.2 の R6)。どの場合も ci-sweep は始まらない。測っていない場合 (leaf 自身の赤で同じ入れ子の run の別の cargo の task が走っている時、ここに挙げていない signal) は保証しない。wrapper への SIGKILL は定義上すべてを孤児にする (wrapper が死ねば lock が空き、子は走り続ける)。ci-sweep は同じ run の cargo の検査と `deny` が緑で終わった後にだけ走り、**cargo の検査とは並ばない**。今の `depends_post` の形 (「どの検査とも並ばない」) より狭い: sweep は入れ子の run の中で走るので、外側の兄弟 (`trip-wires`・`tools-test`) とは並び得る。それが安全なのは ungated の task が cargo も `target/` も使わないからで、これは後から足される member への要求になる — **ungated の task (`trip-wires`・`tools-test` と、それらに足される member) は cargo を呼ばず、`target/` を読み書きしない**。測定 (§3.1) だけで成り立つ性質なので P5 (§4.7) が pin する (tier (2)、architect 構造 review r1 の注 3)。
- **J2 (変更集合の半分)**: local の変更集合は、同じ HEAD を push した時の PR の file 一覧の superset (local の `origin/main` の古さに依らない。前提は §4.2 の (P1) — local の `origin/main` から GitHub の main までに merge commit が無く、local の merge-base が 1 つ — と (P2) main が書き換えられないこと。merge-base が 1 つに決まらない時は (P1) の外なので full)。main を取り込んだ branch では、取り込んだ main の変更を集合に入れない (親が base か base の子孫である辺だけを数える、§4.2) ので、docs だけの branch が main を取り込んでも cargo を走らせない — ただし local の `origin/main` が取り込んだ main より古い時は、その差の分が入る (増える側)。判定に使う filter は、作業ツリーの版と local の `refs/remotes/origin/main` の版の出力の OR で、GitHub が読む版との差は最後の fetch の後に main が filter に足した entry だけ (§8.2 の R8)。

| 対 | 交点 (1 行) |
|---|---|
| J1 × J4 | filter file に書けるのは gate される output だけ。`trip-wires` / `tools` に当たる key (output) を足すと、PR-a の G2 / G3 が赤 (`GATES` に無い key)、この PR の S8b も赤 (`GATED` に無い key) |
| J1 × J5 | filter file が無い・文法外: dorny は throw して `changes` job が赤 (PR-a)、local は作業ツリーの版なら赤で何も起こさない (§4.3 の行 3)。作業ツリーの版の key の集合が `GATED` の output の集合と違う時も赤 (行 3。tree の欠陥で、S8b が `tools-test` でも赤にする)。`origin/main` の版が読めない・文法外・key の集合が `GATED` と違う時だけ full (行 3a。tree の欠陥ではなく、local の ref の状態)。どれも skip にならない |
| J1 × J6 | filter の読みが失敗すると (行 3) `ci-gated` は何も起こさずに赤で終わる: cargo も sweep も走らず、lock の中のまま。filter の中身は `rust` を決め、`rust` は sweep が走るかを決める (J2 × J6)。`ci` の `run` 文字列の pin は不変 |
| J2 × J4 | 交わらない (ungated は matcher の結果も変更集合も読まない) |
| J2 × J5 | 変更集合を作れない時 (ref が無い・merge-base が無い・merge-base が 2 つ以上 (§4.3 の行 6b、論証の前提の外)・shallow な repo・git が失敗) は matcher を呼ばずに full。古い `origin/main` の後に main が変えた path を branch が戻した状態 (2 点の diff から落ちる、§3.1) は commit ごとの和 (§4.2 の集合 1) が拾う — S4 の `stale-revert` の状態と、それを落とす mutant。main を取り込んだ branch の取り込んだ側の辺は数えない (§4.2 の辺の条件) — S4 の `sync` (C5) と `octopus` (C6) の状態と、条件を外す・強める mutant。commit と親の列は `git rev-list --parents --ancestry-path` の 1 本で読み、rev-list は user の `log.showSignature` が true でも署名の行を出さない (§3.1、measured)。行が混ざれば行の形の確かめ (§4.2) で行 4 (full) になる — S4 の署名の状態 (guard) と、rev-list を `--no-show-signature` の無い `git log --format='%H %P'` に替える mutant。空集合も full (GitHub の push run と同じ側)。変更集合に `irregular` な path があれば full (行 8。その path について matcher の答えを信用しない、umbrella §0.5 の [C6]) |
| J2 × J6 | matcher の結果 (`rust`) が `ci-rust` を起こすかを決め、sweep は `ci-rust` の中にしか無い。`rust` が false の run は sweep しない (cargo が何も書いていない)。`rust` が true の run は cargo が緑の後に sweep する。matcher が誤って false を出すと cargo も sweep も走らない — だから J2 の control (PR-a) と superset (S4) が前提 |
| J3 × J4 | complement の検査 (PR-a の member) と P3 (a) (この PR の別の member `scripts/test_ci_scope_graph.py`、§11 の「実装時の追記」) は、どちらも `tools-test` の member として無条件に走る (member は glob で見つかる)。この PR が `mise.toml` の graph を変えても、検査が gate の中に落ちない (`ci-run.depends ∋ tools-test` の pin) |
| J3 × J5 | 分類されていない新しい path は赤 (skip でも full でもない)。直すまで `tools` job と local の `tools-test` が赤 |
| J3 × J6 | `ci-rust` の `run` が名指す `scripts/ci-sweep.sh` は、gate された task が名指す path だが cargo の入力ではない。P3 (a) の allow (`LOCAL_GATED_NOT_INPUT` (NEW)) に理由付きで載せる (filter に足すと、sweep の script の変更で GitHub の `check` が走るだけで何も検査しない)。その結果、`scripts/ci-sweep.sh` だけを変える PR は local でも GitHub でも sweep を走らせない (§8.2 の R7)。P3 (a) (gate された閉包) と P5 (ungated の閉包) は `mise.toml` を同じ loader と閉包の関数で読み、形の赤も同じ所で出す (§4.7) |
| J4 × J5 | `ci_scope.py` が落ちても `trip-wires` / `tools-test` は兄弟の task として始まる。`ci-gated` が先に赤で終わると、mise は走っている兄弟を SIGTERM で止める ([C14]) — 兄弟は赤ではなく中断で終わる。今の graph で cargo の task が先に赤になった時と同じ。`ci-gated` の失敗は `ci` を赤にする |
| J4 × J6 | `ci-run` の `depends` の 3 つは 1 つの `mise run ci-run` の中で走り、その process が lock の wrapper の子。ungated の 2 つは cargo も `target/` も使わない (§3.1、P5 が pin。P5 は各 task の入口の script を `mise.toml` の `run` (`bash <tracked path>` の形) から導出し、literal も pin layer の import も持たない、§4.7) ので、sweep と並んでよい (J6 の「cargo の検査とは並ばない」はこの上に立つ)。**兄弟が先に赤になった時**: mise は走っている `ci-gated` を SIGTERM で止める ([C14])。`ci_scope.py` はそれを入れ子の mise に送り直して待つ (§4.4)。E1 (f) では両方の形で lock が leaf の終わりの後に空き、sweep は始まらなかった (§4.4 の「扱い」の結果)。lock が leaf より先に空くのは process group 全体への SIGINT (E1 (e2)) の時で、J6 の例外 (基準と同じ、§8.2 の R6)。group への SIGHUP (E1 (e3)) では空かない |
| J4 × J7 | reader (`mise_problems`) は `ci-run.depends` に `tools-test`・`trip-wires`・`ci-gated` があることを pin する。文は「`trip-wires` / `tools-test` は常に走る」と言う |
| J5 × J6 | full の時も同じ graph・同じ lock。`ci-full` は `ci` と同じ `run` 文字列に env を 1 つ足すだけで、2 つ目の graph を持たない |
| J5 × J7 | skip の 1 行は `mise run ci-full` を名指す。文も同じ名前を書く (§6) |
| J6 × J7 | `ci-run` / `ci-gated` / `ci-rust` の直打ちは lock の外 (`/drive` §8 の文で禁じる、§6.2)。slot `#11-local-ci-unlocked-cargo-sweep-race` の R1 の列に足す (§8.2)。J6 が頼る mise の振る舞い (入れ子の run・`depends`・`wait_for`・失敗の時の SIGTERM) は E1 が測った版で、`mise.toml` の `min_version` がその版を下限にし、`mise_problems` がその値を pin する (N9、tier (2)、§4.4)。新しい版は止めないので、版ごとに変わり得るという警告は `[tasks.ci-rust]` の comment に残し、`min_version` を上げる時が E1 の測り直しの trigger |
| J1 × J2 (この PR の版) | local は列を写さず、PR-a の reader (作業ツリーの版は `read_filters_file(path)`、`refs/remotes/origin/main` の版は blob の text を `read_filters(text)`。どちらも PR-a が置く入口で、文法は `read_filters` の 1 つ、PR-a plan §4.2) と `outputs` をそのまま呼ぶ (2 つ目の reader も matcher も書かず、`scripts/ci_paths.py` も変えない)。GitHub の dorny は merge ref の filter を読み、local の作業ツリーの filter とは、fork の後に main が足した entry の分だけ食い違い得る。だから local は 2 つの版 (作業ツリー、`refs/remotes/origin/main`) の各々で `outputs` を取り、key ごとに OR する (§4.2、S12)。branch が filter file を変えていれば、その path が変更集合に入り全 key が true になる (PR-a の S8a: filter file は自分の全 key に当たる)。残る食い違いは最後の fetch の後の main の変更だけ (R8)。変更集合の側は superset の向きにしかずれない (§4.2) |
| J1 × J3 (この PR の版) | `rust` の列に `scripts/doc-changed.sh` を足し、分類の表で `NOT_CARGO_INPUT` から `RUST_ONLY` に移す。理由は P3 (a) が導出する (local の gate された task が名指す)。P3 (a) が名指しを読めない形 (`run` が文字列でない・`file` / `run_windows` を持つ・`depends` の要素が文字列でない・`mise.toml` に無い task の名前) が閉包に入ったら黙って通さず赤 (§4.7、[C21])。`run` も `file` も持たない集約の task (今の `lint`) は名指しを持たない形として明示に通し、その `depends` は辿る (r1 Step 4.5 の R-MIN-2) |
| J1 × J7 (この PR の版) | output の名前は 3 箇所になる: filter file の key、ci.yml の `changes.outputs` と `if:`、`ci_scope.py` の `GATED` (NEW)。PR-a の G3 と、この PR の S8b が live の file を介して 3 つを結ぶ |
| J2 × J7 (この PR の版) | 文は「ci.yml と同じ filter」と言う。成り立つ条件 (変更集合は superset、判定できなければ full) は `mise.toml` の `[tasks.ci-gated]` の comment に書き、手順の文には結果 (何が走り、何が skip されるか) だけを書く |
| J3 × J7 (この PR の版) | 対応表 (§4.5) の `rust` 側の task が名指す script (`scripts/doc-changed.sh`、`scripts/check-fixture-boundary.sh`) は P3 (a) により filter に入る。表に task を足すと、その script の分類が同じ PR で要る |

## §3. Spec coverage map

web の spec は無い。下は tool の振る舞いで、出所の段 (tool-defined / measured / 未測定) と版は umbrella §0.5 の表が持つ。どれも仕様として引かない。

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| git §OPTIONS (git-diff(1)、`--no-renames` / `--name-only` / `-z`、[C9]) | rename の検出を切り、path だけを NUL 区切りで出す (tool-defined) | `<base> HEAD` / `--cached <base>` / `<base>` (作業ツリー) の 3 形 | `changed_paths` (NEW、§4.2) | ✓ + measured (§3.1、6 つの状態) | yes |
| git §OPTIONS (git-diff(1)、`--no-relative`、[C10]) | `diff.relative` を打ち消し、repo root からの path を出す (tool-defined + measured) | (i) root で実行 (ii) subdir で実行 + `diff.relative=true` → 外の変更が消え、中の path が相対になる | `git -C <root>` と `--no-relative` の両方を付ける | ✓ | no |
| git §OPTIONS (git-rev-list(1) の `--parents --ancestry-path` と、親ごとの git-diff(1) の `--name-only --no-renames --no-relative -z <P> <C>`、[C19]) | `<base>..HEAD` のうち `B` の子孫の各 commit `C` と親の列 `P…` を出す (`--parents` は「commit parent…」の形、tool-defined)。`--parents` は parent rewriting を有効にする。git-rev-list(1) の History Simplification は TREESAME を与えられた path についてだけ定め (「Suppose you specified foo as the <paths>」)、path を与えない時に親が書き換えられるかは言わない (`--ancestry-path` 自身もその節に載る)。集合 1 は path を与えないので、ここは tool-defined ではない。この使い方で親が 1 つも書き換えられないこと (`--ancestry-path` の外の親も書き換えられずに出ること) は measured (§3.1 の 1 本の形: S4 の 13 状態と、scratch の probe `prb-simplify/cmp.py`。git 2.56.1)。辺 `P`→`C` ごとに 2 点の diff を取る。git-log の `--diff-merges=separate` (merge を各々の親と diff する) は辺の条件 (親が `--ancestry-path` の集合 ∪ {`B`} に在ること) を掛けられないので使わない — 掛けないと main を取り込んだ merge の branch 側の親との diff が main の変更を全部出す (§3.1 の C5) | (i) 直線の履歴 (ii) `-s ours` の merge (iii) 結果が両方の親と違う merge (iv) main を取り込む merge (v) 3 つ以上の親 (octopus) | `changed_paths` の集合 1 (§4.2) | ✓ + measured (§3.1 の C1〜C6・C8。2 点の diff は (i)〜(iv) で、merge を出さない log は (iii) で、first-parent は (ii) で GitHub の一覧から path を落とす。辺の条件なしの親ごとの diff は (iv)・(v) で余分を出す) | yes |
| git §OPTIONS (git-log(1) の `--show-signature` と設定 `log.showSignature`) | 設定が true なら git-log は `--show-signature` を仮定し、署名の検証の出力を出す (tool-defined、git-config(1))。打ち消しの `--no-show-signature` は文書の option の一覧に無く、効くことは **measured** (git 2.56.1: 署名した commit 1 つの範囲で `-c log.showSignature=true` の下の `--format=` の出力の先頭に `No signature` の行が混ざり、`--no-show-signature` を足すと消えた、§3.1) | (i) 設定なし (ii) 設定 true で署名した commit (iii) 設定 true で署名の無い commit (出力は変わらない、measured) | 集合 1 は `git log` を呼ばず、`git rev-list --parents --ancestry-path` の 1 本で読む。rev-list と親ごとの `git diff` は設定 true でも署名の行を出さない (rev-list は measured、§3.1)。draft 7 は `git log` に `--no-show-signature` を付けていた (r1 Step 4.5 の R-MIN-6) が、log を呼ばなくなったので flag も無い (§11 の 4 つ目の表)。それでも行の形 (object 名だけ) を確かめ、外れた行は行 4 (full) にする (§4.2、r1 Step 4.5 round 2 の N-MIN-10) | ✓ + measured | no |
| git §OPTIONS (git-ls-files(1)、`--others --exclude-standard -z`、[C9]) | 未追跡で ignore されていない file を出す (tool-defined) | (i) 未追跡 (ii) ignore 済み | `changed_paths` の 4 つ目の集合 | ✓ + measured (§3.1) | yes |
| git §OPTIONS (git-rev-parse(1) の `--verify --quiet`・`--is-shallow-repository`、git-merge-base(1) の `--all`、git-rev-list(1) の `--ancestry-path`、[C11]) | `--quiet`: 正しい object 名でなければ黙って非 0 で終わる (tool-defined)。`--is-shallow-repository`: shallow なら `true`、でなければ `false` を出す (tool-defined)。merge-base の `--all`: 1 つでなく全部の merge base を出す (tool-defined)。rev-list の `--parents`: 各 commit の後に親の列を出す (tool-defined)。rev-list の `--ancestry-path` (commit を指定しない形): `<B>..HEAD` のうち `B` の子孫だけを出す (tool-defined: 「use <commit1> (the excluded part of the range) as <commit>」、git 2.56.1 の git-rev-list(1))。`B` 自身は範囲の外なので出ず、和に足す (§4.2)。merge-base の他の形には exit status の節が無く、その exit は **measured** ([C11]: ref が無い 128、祖先が無い 1、depth 1 の shallow clone で 1、depth 2 で 0) | (i) ある (ii) ref が無い (iii) 祖先が無い (iv) shallow (v) merge base が 2 つ以上 (criss-cross、§3.1 の C7) (vi) rev-list の 0 / 非 0 | §4.3 の行 4〜6b と §4.2 の辺の条件。(v) は full (行 6b)。(vi) の非 0 は行 4 (full)。値を見ず、非 0 を「判定できない」と読む。shallow は merge-base を呼ぶ前に full (shallow の merge-base は depth 2 で exit 0 を返し、その答えが正しいかは未測定。行 6a がその答えを使わない) | ✓ | no |
| git §OPTIONS (git-cat-file(1) の `blob <ref>:<path>`、[C11]) | 指した blob の中身を出す。path か ref が無ければ非 0 (measured: どちらも 128) | (i) 在る (ii) path が無い (iii) ref が無い | `refs/remotes/origin/main:.github/ci-paths.yml` を読む (§4.2 の filter の 2 つ目の版)。非 0 は行 3a (full)。読めた版の key の集合が `GATED` の output の集合と違う時も行 3a (full) で、作業ツリーの版の同じ違いは行 3 (赤、r1 Step 4.5 の R-MIN-3) | ✓ | no |
| paths-filter §CHANGES (rename、[C3]) | API の一覧は rename を新旧 2 つの名前に展開する (tool-defined、source だけ) | (i) rename (ii) それ以外 | local は `--no-renames` で両方の名前を持つ。dorny が片方しか見なかったとしても local は superset の側 | ✓ | yes |
| mise §TASKS (入れ子の `mise run`、[C12]) | 別の run で、今の graph に加わらない (tool-defined、mise 2026.12.5 の文書) | (i) 内側が緑 (ii) 赤 → 非 0 (iii) 兄弟の task と同時 | `ci-gated` → `mise run deny ::: ci-rust` (§4.4)。実物の 2 段の鎖は E1 (a)・(b) が測る (1 段目は lock の PR の E1 が測った) | ✓ + E1 | no |
| mise §TASKS (task の `env`、[C13]) | `depends` には渡らず、`run` から起こした `mise run` は子 process として継承する (tool-defined) | (i) `run` の子 (ii) `depends` の task | `[tasks.ci-full]` の `env` → 入れ子の `mise run ci-run` → その全 task (`ci-gated` も `tools-test` も)。§4.6 | ✓ + E1 (c) | yes (環境変数) |
| mise §TASKS (失敗した task が run を止める、[C14]) | 走っている task を SIGTERM で止め、失敗した task の status で終わる (tool-defined)。止めた task の終了を待つかは **未測定** | (i) `ci-gated` が先に赤 (ii) 兄弟が先に赤 | §4.4 の「兄弟の赤」。E1 (f) が測り、通らなければ実装を止めて PM に報告 | ✓ (待つかどうかは E1 (f)) | no |
| mise §TASKS (`depends`、[C17]) | `depends` が失敗すると、その task は始まらない (tool-defined) | (i) 全部緑 → `run` が走る (ii) どれかが赤 → 走らない | `ci-rust` の `run` = sweep (§4.4)。E1 (d) | ✓ + E1 (d) | no |
| mise §TASKS (`wait_for`、[C18]) | 名指した task が同じ run に在る時だけ、その終了を待つ (tool-defined) | (i) `deny` が run に在る (ii) 無い | `ci-rust` の `wait_for = ["deny"]` (§4.4)。E1 (d) | ✓ + E1 (d) | no |
| mise §TASKS (`depends_post`、[C15]) | task の `depends` が先に失敗すると skip される (tool-defined) | — | この PR で `[tasks.ci-run]` の `depends_post` を消す (§4.4)。今の comment の段落のうち `depends_post` の観測は消え、「release ごとに変わり得る」という警告は `[tasks.ci-rust]` の comment に移る (§4.4) | ✓ | no |
| mise §CONFIGURATION (`min_version`、[C20]) | 文字列なら hard の下限で、それより古い mise は error で止まる (tool-defined)。新しい版は止めない | (i) 古い版 → 止まる (ii) 同じか新しい版 → 走る | `mise.toml` の `min_version` = E1 が測った版、`mise_problems` が値を pin (§4.4・§4.8、N9) | ✓ | no |
| mise §TASKS (`run` の型・`run_windows`・`file`、[C21]) | `run` は文字列か配列で、配列の要素には `{ task = … }` の step が書け、それは `depends` の辺ではない。`run_windows` は Windows で `run` の代わりに走る。`file` は script file を走らせる (tool-defined) | (i) 文字列 (ii) 配列 (iii) `file` / `run_windows` (iv) `mise.toml` が TOML として読めない (v) `run` も `file` も無い (集約の task、`depends` だけ。live の `[tasks.lint]` の形) | P3 (a) と P5 の共有の loader (Python の `tomllib` で読む。(iv) は `TOMLDecodeError` で赤) と閉包の関数 (§4.7): (i) を読み、(v) は名指しなしとして明示に通して `depends` を辿り (r1 Step 4.5 の R-MIN-2)、(ii)・(iii) は赤。P5 は (i) を `bash <tracked path>` の形としてさらに読み、その形でなければ赤 (r1 Step 4.5 の R-IMP-1) | ✓ | no |
| mise §TASKS (`lock`、[C16]) | `mise.toml` は `lock` の key を持たない (measured) | — | 入れ子の run が mise 自身の lock で待たないこと。E1 (a) | ✓ + E1 (a) | no |

表の外:

- **PIN_FILES の閉包** (PR-a plan §3 の表の外と同じ): `scripts/ci_scope.py` は process を起こすので pin layer に入れない。`mise.toml` を読む pin (`mise_problems`) は `scripts/test_python_suites_ci.py` のまま、`ci_scope.py` を import する control は pin layer の外の `scripts/test_ci_scope.py` (NEW) に置く。

**Breadth**: K=3 (git、paths-filter、mise。どれも preflight に未登録の label)、M=17 (draft 6 で git-log の署名の行を足した)。
**Split decision**: 単一 PR (終端の単位、umbrella §5.4)。変更集合・判定・graph・sweep の移動は「local の実行の軸」の 1 つの変更で、graph だけを先に入れると判定の無い入口が、判定だけを先に入れると呼ばれない code が main に乗る。手順の文は同じ commit で実態に合わせる (J7)。

### §3.1 測定 (2026-12-10、8bba459a)

- **git (git 2.56.1、scratch の repo、global / system の設定を外して)**:

  | 状態 | `<base> HEAD` | `--cached <base>` | `<base>` (作業ツリー) | `ls-files --others` |
  |---|---|---|---|---|
  | 未追跡の file (ignore 済みの dir も置いた) | — | — | — | 未追跡だけ (ignore 済みは出ない) |
  | commit した rename (`docs/old.md` → `crates/a/moved.md`) | 両方の名前 | 両方 | 両方 | — |
  | commit した変更を作業ツリーで戻した (未 stage) | 出る | 出る | **出ない** | — |
  | stage した新規 file を作業ツリーから消した | — | 出る | **出ない** | — |
  | `git add -N` | — | — | 出る | — |
  | subdir で実行、`diff.relative=true` | (作業ツリー形で) subdir の外の変更が出ず、中の path は subdir からの相対になる。`--no-relative` か `git -C <root>` で root からの path が全部出る ([C10]) | | | |
  | `refs/remotes/origin/main` が無い | `rev-parse --verify --quiet` exit 1、`merge-base` exit 128 ([C11]) | | | |
  | 祖先を共有しない HEAD | `merge-base` exit 1 ([C11]) | | | |

  → 作業ツリー形 1 つでは commit 済みの変更を落とす状態がある (3 行目)。push されるのは HEAD なので、4 つの集合の和を取る (§4.2)。
- **古い base と merge (plan-review r1 の A2-IMP-1、r1 Step 4.5 の R-IMP-2 で測り直し。git 2.56.1、2026-12-10、scratch の repo `/private/tmp/claude-501/-Users-kazuaki-orca-workspaces-elidex-wt-aiii/48b8fce7-eadc-4f35-a0c6-64266e74139c/scratchpad/rr46/repos/` の `c1`〜`c7`、作る script は同じ dir の上の `meas.py`、出力は `meas.out`。global / system の設定を外して)**。どの状態も local の `refs/remotes/origin/main` (`L`) を表の commit に置き、`B` = `git merge-base HEAD refs/remotes/origin/main`。GitHub の PR の一覧に当たる `git diff --name-only main...HEAD` (今の main との 3 点の diff。merge base が 2 つ以上なら git がそのうち 1 つを選ぶ — C7) と比べた。列: 「2 点」= `git diff <B> HEAD`、「off」= `git log --format= --name-only <B>..HEAD` (merge の diff を出さない既定)、「first-parent」= 同じ log に `--first-parent`、「親ごと」= 同じ log に `--diff-merges=separate` (draft 5 の集合 1)、「辺の条件」= この版の集合 1 (§4.2: `<B>..HEAD` の各 commit `C` の各々の親 `P` のうち、`git rev-list --ancestry-path <B>..HEAD` の出力と `B` の和に在るものについて `git diff <P> <C>`。draft 6 の `git merge-base --is-ancestor <B> <P>` が 0 の親と同じ集合 — 下の再測定)。表の `p.rs`・`x.rs` は scratch の repo の `crates` の dir の下の Rust の file (`rust` の filter に当たる側)、`doc.md`・`other.rs` は root の file:

  | 状態 (`L`) | 2 点 | off | first-parent | 親ごと | 辺の条件 | git の 3 点の diff (`main...HEAD`、git が base を 1 つ選ぶ) |
  |---|---|---|---|---|---|---|
  | C1 `stale-revert`: 古い `L` の後に main が `p.rs` を変え、branch がそれを戻し、`doc.md` を変えた (直線) | `doc.md` (**落ちる**) | 両方 | 両方 | 両方 | 両方 | `p.rs`・`doc.md` |
  | C2 `ours-merge` (`L` = fork): fork の後に main が `p.rs` を変え、branch が `-s ours` で main を取り込んだ | `doc.md` (**落ちる**) | 両方 | `doc.md` (**落ちる**) | 両方 | 両方 | `p.rs`・`doc.md` |
  | C3 `sync-revert` (`L` = fork): branch が main を普通に取り込み、main の `p.rs` の変更を戻した (main は `other.rs` も変えた) | `doc.md`・`other.rs` (**`p.rs` が落ちる**) | 3 つ | 3 つ | 3 つ | 3 つ | `p.rs`・`doc.md` |
  | C4 `merge-content` (`L` = fork): merge の commit だけが `p.rs` を両方の親と違う中身にした | 3 つ | `doc.md`・`other.rs` (**落ちる**) | 3 つ | 3 つ | 3 つ | `p.rs`・`doc.md` |
  | C5 `sync` (`L` = 取り込んだ main の先端): docs だけの branch が、`p.rs` を変えた main を普通に取り込み、その後も `doc.md` を変えた | `doc.md` | `doc.md` | `p.rs`・`doc.md` | `p.rs`・`doc.md` (**余分**) | `doc.md` | `doc.md` |
  | C5 (`L` = 取り込んだ main より新しい main) | `doc.md` | `doc.md` | `p.rs`・`doc.md` | `p.rs`・`doc.md` (**余分**) | `doc.md` | `doc.md` |
  | C5 (`L` = fork、取り込んだ main より古い) | `p.rs`・`doc.md` | 同じ | 同じ | 同じ | `p.rs`・`doc.md` (余分、`L` が古い分) | `doc.md` |
  | C6 `octopus` (`L` = 取り込んだ main の先端): docs の branch が、`p.rs` を変えた main と、fork から `x.rs` を変えた別の branch を 1 つの merge (親 3 つ) で取り込んだ | `x.rs`・`doc.md` | 同じ | 3 つ | 3 つ (**余分**) | `x.rs`・`doc.md` | `x.rs`・`doc.md` |
  | C6 (`L` = fork) | 3 つ | 3 つ | 3 つ | 3 つ | 3 つ (余分、`L` が古い分) | `x.rs`・`doc.md` |
  | C7 `criss-cross`: `L` と HEAD が互いの側の commit を取り込み合い、`git merge-base --all` が 2 つの commit を返す (main が一直線でない形) | — | — | — | — | (行 6b で full) | `doc.md`・`other.rs` (git が選んだ 1 つの base との diff) |
  | C8 `in-branch-revert` (`L` = fork = main の先端、r1 Step 4.5 round 2 の N-MIN-6。同じ dir の `c8.sh`、出力は `c8.out`。`c8.out` が出すのは「辺の条件」と 3 点の diff の 2 列だけで、「両方 (導出)」の 3 列は直線の履歴から導いた値。`c8.sh` が `p.rs` に書く `echo 0>…` の形は fd 0 の redirect で中身は空と改行の行き来だが、変更して戻す状態としては成り立つ。S4 の fixture は `echo 0 > f` の形で書く — r3 MIN-2): branch が `p.rs` を変え、後の commit がそれを戻して `doc.md` を変えた (直線) | `doc.md` | 両方 (導出) | 両方 (導出) | 両方 (導出) | `p.rs`・`doc.md` (余分、branch の中で戻した分) | `doc.md` |

  → 辺の条件は C1〜C6・C8 のすべてで GitHub の一覧の superset で、`L` が取り込んだ main と同じか新しい時は C5・C6 で GitHub の一覧と等しい (親ごとの diff は同じ状態で `p.rs` を余分に出す — 取り込んだ merge の branch 側の親との diff が main の変更を全部含むため。r1 Step 4.5 の R-IMP-2 の指摘で、`rr45/m` の scratch でも同じ形で、親ごとの diff は `p.rs`・`doc.md`、GitHub の一覧は `doc.md` だった)。余分は 2 種類ある: (1) `L` が取り込んだ main より古い時の main の辺 (C5・C6 の `L` = fork の行、`<L>..` の main の commit の辺が条件を満たすため。C3・C4 の `other.rs` も同じ種類、`L` = fork)、(2) branch の中で変えて後の commit で戻した path (C8。集合 1 は辺ごとの和なので、差し引きで消えた変更も数える。`L` の新しさに依らない)。C7 は 2 つの merge base のどちらを `B` にしても集合が違い (一方は `p.rs`・`doc.md`、他方は `doc.md`・`other.rs`、同じ script)、片方だけを使うと他方の path を落とす — だから 2 つ以上なら full (§4.3 の行 6b)。条件を強めた形 (`P` = `B` を外し、`B` の真の子孫だけ) は C6 (`L` = 取り込んだ main の先端) で集合が空になる (残る辺が `B` → merge の 1 本だけのため。同じ script の `strict-mutant` の列。C1〜C5 では殺せない)。親ごとの diff は `git diff` なので `diff.relative` に従い、`--no-relative` か `git -C <root>` で root からの path に戻る ([C10]、1 つ目の表と同じ)。集合 1 の commit の列 (draft 7 の `git log --format='%H %P'`、この版の `git rev-list --parents`) は object 名だけを出し path を出さないので、`log.diffMerges` と `diff.relative` は効かない。
- **辺の条件の形の再測定 (r1 Step 4.5 round 2 の N-MIN-11、git 2.56.1、2026-12-10、同じ `c1`〜`c7`、script は同じ dir の `anc2.py`、出力は `anc2.out`)**: 親 `P` を数える条件を「`git rev-list --ancestry-path <B>..HEAD` の出力 ∪ {`B`} に `P` が在る」にした形は、C1〜C6 (C5 は `L` 3 通り、C6 は 2 通り) と C7 の 2 つの base の各々で、**すべての辺**で draft 6 の `git merge-base --is-ancestor <B> <P>` と同じ判定で、集合も同じ (上の表の「辺の条件」の列)。process は rev-list の 1 本で、親ごとの exit の分岐が無い。mutant: **∪ {`B`} を落とす** (`B` 自身を親に持つ辺を数えない、上の強めた形と同じ集合) — C6 (`L` = 取り込んだ main の先端) で空集合になり殺される (C1〜C5 では同じ集合)。**`--ancestry-path` を落とす** (`git rev-list <B>..HEAD` ∪ {`B`}) — 取り込んだ merge の branch 側の親が範囲に在るので条件を満たし、C5 (`L` = 取り込んだ main の先端 / それより新しい main) と C6 (`L` = 取り込んだ main の先端) で `p.rs` を余分に出して殺される (C1〜C4 では同じ集合)。
- **署名 (r1 Step 4.5 の R-MIN-6、git 2.56.1、同じ dir の `sig/`)**: ssh の鍵で署名した commit 1 つの範囲に `git -c log.showSignature=true log --format= --name-only -z` を当てると、stdout の先頭に `No signature` の行が混ざった (`gpg.ssh.allowedSignersFile` が無いので検証の結果がその文言)。`--no-show-signature` を足すと path だけになった。`--format='%H %P'` でも同じ行が先頭に混ざった。署名の無い commit では設定 true でも出力は変わらなかった (C5 の範囲で比べた)。同じ `sig/r` で `git -c log.showSignature=true rev-list --ancestry-path <base>..HEAD` は commit の名前だけを出し、署名の行を出さなかった (r1 Step 4.5 round 2、2026-12-10)。`--format='%H %P'` の log に混ざる行は `No signature` で、空白で割ると `C` = `No`・親 = `signature` の形になる — draft 6 の `--is-ancestor` の形ではその親で git が非 0 になり行 4 (full) に倒れたが、この版の「集合に在るか」の形では `signature` が集合に無いので黙って飛ばされ、結果が変わらない。だから行の形を確かめる (§4.2、N-MIN-10)。
- **1 本の形 (pre-push の `/simplify`、git 2.56.1、2026-12-10)**: 集合 1 の辺を `git rev-list --parents --ancestry-path <B>..HEAD` の 1 本から取る形 (§4.2) は、draft 7 の 2 本 (`git log --no-show-signature --format='%H %P' <B>..HEAD` と `git rev-list --ancestry-path <B>..HEAD`) と同じ辺を数える。論証: 親が `D` (= rev-list の集合 ∪ {`B`}) に在る commit は `B` の子孫なので ancestry path に在り、path の外の commit は `D` に親を持たない。`/simplify` の reviewer の報告では、main を取り込んだ merge と side の merge を持つ scratch の repo で、`L` = fork と `L` = 先端の両方で辺が同じだった (reviewer の scratch、未確認の claim)。この改訂で測った (script は `/private/tmp/claude-501/-Users-kazuaki-orca-workspaces-elidex-wt-aiii/48b8fce7-eadc-4f35-a0c6-64266e74139c/scratchpad/prb-simplify/cmp.py`、5062f74d の `ci_scope.py` を写しとして読み込み、`decide` と `committed_paths` の git の呼び出しを数える): S4 の 13 状態 (C1〜C4、C5 の `L` 3 通り、C5b の 2 通り、C6 の 2 通り、C8、C9) と、この PR の worktree そのもので、draft 7 の `committed_paths` (5062f74d) とこの版の集合と判定の行がすべて同じで、集合 1 の git の process が各 run で 1 本減った (C1: 4 → 3、C6 の `L` = fork: 8 → 7、worktree: 4 → 3。`decide` 全体では 11 → 10 等)。`-c log.showSignature=true` の下で、署名した commit の範囲の `git rev-list --parents --ancestry-path` は署名の行を出さず、`git log --format='%H %P'` は出す (S4 の署名の control が両方を assert する)。
- **shallow (A4-MIN-3)**: `c1` を `git clone --depth 1 --branch feat` し、`origin main` を `--depth 1` で fetch した repo で、`git rev-parse --is-shallow-repository` は `true` (shallow でない `c1` では `false`)、`git merge-base HEAD refs/remotes/origin/main` は exit 1。`--depth 2` と `--depth 3` で clone した repo では merge-base は exit 0 で commit を返した (どちらも `--is-shallow-repository` は `true`)。boundary の向こうに本当の merge-base が在る形で、返る commit が正しいかは測っていない — §4.3 の行 6a が shallow を merge-base の前に full にするので、その答えを使わない。
- **filter の 2 つ目の版 (A2-IMP-2)**: `git cat-file blob refs/remotes/origin/main:<path>` は path が在れば中身を出して exit 0、path が無ければ exit 128 (`fatal: path '…' does not exist in …`)、ref が無ければ exit 128。blob の bytes は `subprocess` の既定 (bytes) で受けて `.decode("utf-8")` する: `text=True` は universal newlines で `\r\n` を `\n` に変える (measured: `printf 'k:\r\n'` の出力を `text=True` で受けると 3.15.2 と 3.9.6 の両方で `'k:\n'`、bytes を `.decode("utf-8")` すると `'k:\r\n'`、2026-12-10) ので、文法の CRLF の拒否 (PR-a plan §4.2) がこの版の読みで効かなくなる (r1 Step 4.5 round 2 の N-MIN-9。PR-a の `read_filters_file` が `newline=""` で読むのと同じ理由)。
- **ungated の task は cargo を使わない**: `git grep -n -w cargo -- ':(glob)**/*trip-wire*.sh' scripts/trip-wires.sh` は 0 行 (対象は `scripts/trip-wires.sh` と `.claude/tools/` の下の `*trip-wire*.sh` 13 本 — wire の本体 5 本と、`webref-generic-core-trip-wire.<part>.sh` の helper 8 本。 (amended 2026-12-11 by PM 1668 (2): tooling review PR-4 deleted the 8 helpers, so the wires are 5; `scripts/test_ci_scope_graph.py` now checks each `REQUIRED_WIRES` entry is a member instead of a count.)同じ式の対照: `-- mise.toml` は 27 行)。`git grep -l -w cargo -- ':(glob)**/test_*.py'` は `scripts/test_python_suites_ci.py` だけ (中身は fixture の文字列 `cargo check`)。`target/` を名指す行は同じ範囲に 2 行あるが、どちらも `.claude/tools/webref-generic-core-trip-wire.fixtures.sh` の scratch の dir 名 `nltarget/` で、cargo の `target/` ではない。`tools-test` の member (`git ls-files ':(glob)**/test_*.py'`、24 本) では `-w cargo` が `scripts/test_python_suites_ci.py` の 2 行 (:37・:78、どちらも fixture の文字列)、`target/` は 0 行。P5 (§4.7) の述語を 39 本 (入口 2 + wire 13 + member 24) に当てると 0 件、対照の `scripts/ci-sweep.sh`・`scripts/doc-changed.sh` には当たる (c5a9e45f。この branch の diff は `docs/plans/` だけなので 8bba459a と同じ tree。scratch の写しの述語で)。
- **mise**: 2026.12.5 (`mise --version`、macos-arm64)。文書は同じ版の tag で読んだ (umbrella §0.5 の [C12]〜[C18]・[C20]・[C21]。[C20] の `min_version` は draft 5 で `gh api 'repos/jdx/mise/contents/docs/configuration.md?ref=v2026.12.5'` で読んだ)。この plan のために `mise run` は 1 度も打っていない。

### §3.2 User-input touch audit

- **変更された file の名前** (任意の byte 列になり得る): git からは `-z` で受け、shell を通さず (`subprocess` に argv の list、`shell=True` を使わない)、`os.fsdecode` で文字列にして matcher に渡す。matcher は文字列の一致と prefix だけ。`irregular` な名前は full に倒す (§4.3 の行 8)。出力の行に path を出す時は `repr` で出す (改行や制御文字で行の形を崩さない)。
- **環境変数 `ELIDEX_CI_SCOPE`** (NEW): 受け付ける値は `full` だけ。それ以外の空でない値は赤 (exit 2)。「狭める」値は無い (J5)。この変数は `ci-full` の `env` からも user の shell からも、`ci-gated` だけでなく兄弟の `tools-test` (とその member) に届く ([C13])。届いても test の結果が変わらないようにする (§4.6)。
- **`ci_scope.py` の引数**: `ci-gated` の `run` 文字列は引数なしで、reader がその文字列を完全一致で pin する。`--root` / `--print` は手と test のためで、`ci` の入口からは使えない (`ci_lock.py` の `--lock-file` と同じ扱い)。
- **`refs/remotes/origin/main` の filter file** (fetch した内容): `git cat-file blob` の bytes を `.decode("utf-8")` で text にし (`text=True` を使わない — 改行を変えない、§3.1 の filter の 2 つ目の版)、`read_filters` の同じ文法に通す。decode できない・文法外は `FilterError` と同じく「読めない」で、行 3a (full)。中身は matcher の列にしかならず、shell を通らない。
- 隣接する既存の code: `scripts/doc-changed.sh` は `git status --porcelain` を `awk '{print $NF}'` で読む (空白を含む path で崩れる)。この PR は触らない (露出の増減なし。崩れた時は full の doc に落ちる側)。

## §4 Design

### 4.1 変更する file

| file | 役割 |
|---|---|
| `scripts/ci_scope.py` (NEW) | 変更集合・判定・gate される task の起動 (§4.2–4.4)。reader と matcher は PR-a の `scripts/ci_paths.py` を import する。Python 3.9 以上の標準 library だけ (`scripts/ci_lock.py` と同じ条件) |
| `scripts/ci-scope.sh` (NEW) | launcher。`scripts/ci-lock.sh` と同じ形で root を解決し `exec python3 "$root/scripts/ci_scope.py" "$@"`。要る理由も同じ (`mise.toml` に interpreter の名前を書けない: `scripts/tracked_tool_config.py` の clause 4) |
| `scripts/test_ci_scope.py` (NEW) | S4〜S7・S8b・S9・S11・S12 (§5.1) と、S11 が比べる 3.9.6 の run の record `REAL_PY39_RUN` (NEW)。pin layer の外 |
| `mise.toml` | `min_version` (NEW、§4.4)、`[tasks.ci]` の `description`、`[tasks.ci-run]` の組み替え、`[tasks.ci-full]` / `[tasks.ci-gated]` / `[tasks.ci-rust]` / `[tasks.fixture-boundary]` (すべて NEW)、comment (§4.4) |
| `.github/ci-paths.yml` | `rust` に `scripts/doc-changed.sh` を、`config` に `mise.toml` を足す (§4.7)。先頭の comment に「local の `mise run ci` も読む」を足す |
| `.github/workflows/ci.yml` | `changes` job の comment に同じ 1 文を足す。`tools` job の Timeout の 1 行 |
| `scripts/test_ci_scope_graph.py` (NEW) | P3 (a)・P5 と、その 2 つが共有する `mise.toml` の loader と閉包の関数 (§4.7)。実装で `scripts/test_ci_paths_complement.py` に足すと 813 → 1318 行で 1000 行を超えたため、凝集の seam (local の mise graph と scope の検査 / PR-a の path filter の complement) で別 member に分けた。PR-a と共有する helper (`named_paths`・`_hit`・`_read_live`・tracked の listing) は complement から import する |
| `scripts/test_ci_paths_complement.py` | 分類の表に `scripts/test_ci_scope_graph.py` の行を足し、`RUST_ONLY` から `mise.toml` の行を外す (両方の key に当たる path は表に載せない、§4.7) |
| `scripts/python_suites_readers.py` / `scripts/test_python_suites_ci.py` | `mise_problems` の更新 (`min_version` の pin を含む) と N7 / N8 / N9 の fixture (§4.8) |
| `.claude/skills/pre-push/SKILL.md` / `.claude/skills/drive/SKILL.md` / `.claude/skills/drive/codex.md` / `.claude/skills/elidex-review/SKILL.md` / `README.md` / `CONTRIBUTING.md` / `.claude/skills/external-converge/project.md` / `.claude/skills/external-review/project.md` / `CLAUDE.md` | 文 (§6) |

`scripts/ci_lock.py` / `scripts/ci-lock.sh` / `scripts/ci-sweep.sh` / `scripts/doc-changed.sh` / `scripts/check-fixture-boundary.sh` は変えない。`scripts/ci_paths.py` も変えない — reader の入口は PR-a が `read_filters(text)` と `read_filters_file(path)` の 2 つで置く (PR-a plan §4.2、r1 Step 4.5 の R-MIN-4 で PR-a の側に決めた)。§4.2 の 2 つ目の版 (git の blob の text) は前者を、作業ツリーの版は後者を呼ぶ。

### 4.2 local の変更集合

`changed_paths(root)` (NEW)。すべて `git -C <root>` で、argv の list。

- 前提の確認: `git rev-parse --is-shallow-repository` が `true` なら、ここで止めて full (§4.3 の行 6a)。
- `base`: `git merge-base --all HEAD refs/remotes/origin/main` の出力が 1 行ちょうどの時、その commit (`B`)。2 行以上なら full (§4.3 の行 6b、下の論証の前提の外)。0 行・非 0 は行 5・6。
- 集合 = 次の 4 つの和:
  1. **辺の条件付きの commit ごとの和** — commit 済み。`git rev-list --parents --ancestry-path <B>..HEAD` の 1 本で、各 commit `C` と親の列を得る。辺の条件の集合 `D` = その各行の 1 語目 (`C`) ∪ {`B`} (`B` か `B` の子孫で HEAD の祖先の commit、r1 Step 4.5 round 2 の N-MIN-11)。`<B>..HEAD` の commit のうち rev-list が出さないもの (ancestry path の外) は `D` に親を持たない — 親が `D` に在れば、その commit は `B` の子孫で path の上に在る — ので、`<B>..HEAD` 全体の親の列を読まなくても数える辺は同じ (§3.1 の 1 本の形)。各々の親 `P` について、`P` ∈ `D` の時だけ `git diff --name-only --no-renames --no-relative -z <P> <C>` の path を足す (`P` は HEAD の祖先なので、`P` ∈ `D` ⇔ `B` が `P` か `P` の祖先 — draft 6 の `merge-base --is-ancestor <B> <P>` と同じ述語、§3.1 で全辺を比べた)。どの git の command も非 0 なら行 4 (full)。**行の形**: 出力を `splitlines()` で行に分け (末尾の改行は空の行を作らない)、各行を引数なしの `split()` で語に割る (親の無い commit の `%P` が空の時に付く行末の空白は空の語を作らない — r3 MIN-1)。各行は 1 語以上 (親の無い commit は 1 語) で、どの語も object 名 (`[0-9a-f]` の 40 か 64 文字) であること。外れた行が 1 つでもあれば行 4 (full、理由に行の `repr`)。`D` に無い語を黙って飛ばす形だと、出力に混ざった行 (署名の検証の `No signature` 等) が結果を変えずに通り、署名の行を出す読み方 (`--no-show-signature` の無い `git log`) に戻した誤りが見えない (§3.1 の署名の項、N-MIN-10)。rev-list は `log.showSignature` が true でも署名の行を出さない (§3.1 の署名の項と 1 本の形、measured) ので、flag は要らない。**push されるもの**で、GitHub の PR の file 一覧の superset (下の論証)。
  2. `git diff --cached --name-only --no-renames --no-relative -z <B>` — index。
  3. `git diff --name-only --no-renames --no-relative -z <B>` — 作業ツリー。
  4. `git ls-files --others --exclude-standard -z` — 未追跡 (ignore 済みを除く)。
- 2–4 は superset 側 (cargo を余分に走らせる方向) にしかずれない。1 だけでは未 commit の作業を見落とし、3 だけでは commit 済みを落とす状態がある (§3.1)。
- **集合 1 の形の経緯**: draft 4 は 2 点の diff (`git diff <B> HEAD`) で、local の `origin/main` が古いと「古い base の後に main が変えた path を branch が元に戻した」時にその path を落とした (§3.1 の C1。main を取り込んだ branch でも同じ: C2・C3。r1 の A2-IMP-1)。draft 5 は `git log --diff-merges=separate` (各 commit を各々の親と diff) で、superset にはなったが、main を取り込んだ merge の branch 側の親との diff が取り込んだ main の変更を全部出し、docs だけの branch でも cargo を走らせた (§3.1 の C5、r1 Step 4.5 の R-IMP-2。r1 Step 4.5 の記録によれば、未 merge の origin の branch 365 本のうち約 89 本が merge を含む)。この版は辺に条件を掛ける: `B` でも `B` の子孫でもない親からの辺 (main の側から見て、`B` より前で分かれた側の辺) は数えない。2 点の diff は集合 1 に含まれる (`B` から HEAD への道の辺はすべて条件を満たし集合 1 が覆う、下の論証の同じ形) ので、両方を持たず集合 1 だけを持つ。draft 7 は commit と親の列を `git log --no-show-signature --format='%H %P'` で読み、`D` を別の `git rev-list --ancestry-path` で取った (2 本)。実装の後の pre-push の `/simplify` で、`D` を作る rev-list に `--parents` を付けた 1 本に畳んだ: 辺の条件を満たす辺は ancestry path の上の commit にしか無いので数える辺は同じで、rev-list は署名の行を出さないので `--no-show-signature` も要らなくなった (§3.1 の 1 本の形、§11 の 4 つ目の表)。
- **superset の論証** (集合 1 ⊇ GitHub の PR の一覧): GitHub の一覧は `T..HEAD` の 3 点の diff で、`T` = GitHub の main `G` と HEAD の merge-base ([C2]: `pulls.listFiles`)。**前提** (r1 Step 4.5 round 2 の N-MIN-7 で、論証が使う形だけに絞った): (P1) `L..G` (local の `origin/main` `L` の後に GitHub の main に入った commit) に merge commit が無く、かつ local の `git merge-base --all HEAD L` が 1 行 (`B` が 1 つ)。(P2) `L` は `G` の祖先 (main は force-push されない)。(P1) の後半は local が毎回確かめる (§4.3 の行 6b)。前半は local からは fetch の前に見えず、手順 (`CLAUDE.md` Workflow の「squash merge」) と観測 (origin/main の最後の merge commit は a3d4904c、2026-04-02。`git rev-list --merges --count a3d4904c..origin/main` が 0 — §8.2 の R9 の trigger と同じ式) で成り立ち、構造では強制されていない (`main-protection` ruleset の `pull_request` の `allowed_merge_methods` は `merge`・`squash`・`rebase`。(P2) は同じ ruleset の `non_fast_forward` が強制する。どちらも 2026-12-10 に `gh api repos/<owner>/<repo>/rulesets/13294991` で読んだ)。破れた時の扱いは §8.2 の R9。
  1. **`B` ≤ `T`** (`T` が GitHub の選んだどの merge-base でも): (P1) の前半により `L..G` の commit は親を 1 つずつ持つ鎖 `c1` < … < `ck` = `G` で、`c1` の親は `L` ((P2) で `L` は `G` の祖先、`L` は `L..G` に無いので鎖の下にしか居られない)。`G` と HEAD の共通の祖先 `X` は、鎖の上か `L` の祖先 (か `L`) のどちらか。(a) 鎖のどれかが HEAD の祖先なら、`L` も HEAD の祖先で `B` = `L`。`T` は最良の共通の祖先なので鎖の上に在り (`L` の側に在ると、その子孫の鎖の commit が共通の祖先なので最良でない)、`B` = `L` < `T`。(b) 鎖のどれも HEAD の祖先でなければ、`G` と HEAD の共通の祖先は `L` と HEAD の共通の祖先と同じ集合で、(P1) の後半によりその最良は `B` 1 つ。よって `T` = `B`。
  2. `T` から HEAD への道の各辺 (親 `P` → 子 `C`) について: `T` ≤ `P` なので `B` ≤ `P` ≤ HEAD — **辺の条件を満たす** (`P` ∈ `D`)。`C` は `B` の祖先でも `B` 自身でもない (もしそうなら `C` ≤ `B` ≤ `T` < `C` で矛盾)。よって `C` ∈ `B..HEAD` で、辺は集合 1 に入る。
  3. path `p` が GitHub の一覧に在る ⇔ `p` の中身が `T` と HEAD で違う ⇒ その道のどこかの辺で `p` が変わる ⇒ その辺の `git diff <P> <C>` に `p` が出る (2 の条件で集合 1 に入っている)。
  - よってこの superset は **fetch の新しさに依らない**: `L` がどれだけ古くても成り立つ。`L` の古さが変えるのは余分の量だけで、`L` が branch の取り込んだ main と同じか新しければ、取り込んだ main の変更は集合に入らない (§3.1 の C5・C6 で GitHub の一覧と等しい)。`L` が取り込んだ main より古いと、`<L>..` の間の main の commit の辺が条件を満たし、その分が入る (増える側。C5・C6 の `L` = fork の行)。
  - **merge-base が 2 つ以上** (§3.1 の C7): (P1) の後半の外で、1 の (b) が `T` = `B` を言えない。どちらを `B` に選んでも他方の側の path を落とし得る (C7 で測った) ので、選ばずに full (§4.3 の行 6b)。
  - merge の扱いの他の選択: first-parent は 2 の辺のうち 2 つ目以降の親からの辺を見ず (§3.1 の C2 で落ちる)、merge を出さない既定は merge の辺を見ない (C4 で落ちる)、条件なしの親ごとの diff は余分を出す (C5・C6)。辺の条件を強めて `P` = `B` を外すと、`T` = `B` の時の `B` から出る辺を落とす (C6 で集合が空になる)。
- **判定に使う filter の版** (r1 の A2-IMP-2): GitHub の dorny は merge ref の `.github/ci-paths.yml` を読む。local は 2 つの版を読む — (a) 作業ツリーの file を `read_filters_file(path)` で、(b) `git cat-file blob refs/remotes/origin/main:.github/ci-paths.yml` を bytes で受け `.decode("utf-8")` した text (`subprocess` の `text=True` を使わない: universal newlines が CRLF を LF に変え、文法の CRLF の拒否が効かなくなる、§3.1。r1 Step 4.5 round 2 の N-MIN-9) を `read_filters(text)` で (どちらも PR-a が置く入口、PR-a plan §4.2)。各々で `outputs(filters, 集合)` を取り、key ごとに OR する。
  - 正しさ: branch が filter file を変えていれば (変更集合に filter file の path が在れば)、PR-a の S8a (filter file は自分の全 key に当たる) により (a) の全 key が true。変えていなければ、集合 1 の論証から filter file の中身は `T` と HEAD で同じで、merge ref の file は `G` の file になる。(b) は `L` の file で、`G` との差は最後の fetch の後に main が filter に足した entry だけ (§8.2 の R8)。
  - (a) が読めない・文法外、または (a) の key の集合が `GATED` の output の集合と違う時は赤 (§4.3 の行 3、tree の欠陥。r1 Step 4.5 の R-MIN-3)。(b) が読めない (ref が無い・path が無い・UTF-8 でない・文法外) か、(b) の key の集合が `GATED` の output の集合と違う時だけ full (行 3a)。
- **base の古さで残るもの**: 変更集合の superset は上の論証で fetch に依らない (前提は (P1)・(P2))。fetch に依るのは filter の (b) の版 (R8) と、main を取り込んだ branch での余分の量 (上の 3 の後の項) だけ。stack した branch (未 merge の branch の上) も、main を対象にした PR と同じく下の branch の変更を含む。

### 4.3 判定と fail-safe

`decide(root, env)` (NEW) の順と、各行の倒し方。`env` は引数で受け、`decide` の中で `os.environ` を読まない (§4.6)。

| # | 状況 | 扱い | 理由 |
|---|---|---|---|
| 1 | `ELIDEX_CI_SCOPE` が `full` | full | 逃げ道 (`ci-full`)。git は読まない。作業ツリーの filter file は `full` の判定の前に読む (行 3 の赤は `ci-full` でも赤。pre-push の `/code-review` の B) |
| 2 | `ELIDEX_CI_SCOPE` がそれ以外の空でない値 | **赤** (exit 2、値を名指す) | 綴りの誤りを「絞った run」として通さない。狭める値は無い |
| 3 | 作業ツリーの filter file が無い・読めない・文法外、またはその key の集合が `GATED` の output の集合と違う | **赤** (行か過不足の key を名指す)、何も起こさない | tree の欠陥 (key の過不足は filter file と `GATED` の片方だけを直した tree。S8b も `tools-test` で赤にする。r1 Step 4.5 の R-MIN-3)。同じ欠陥は `tools-test` (PR-a の S1 の live の control) も赤にするが、この run では `ci-gated` が先に赤で終わると mise が走っている `tools-test` を SIGTERM で止める ([C14]) ので、見えるのは `ci-gated` の赤 (`tools-test` は中断)。赤の run は直してから打ち直すので、cargo を先に走らせる分岐を持たない |
| 3a | `refs/remotes/origin/main` の filter file が読めない (ref が無い・path が無い・UTF-8 でない・文法外)、またはその key の集合が `GATED` の output の集合と違う | full + 理由の 1 行 | 2 つ目の版 (§4.2) で判定できない。tree の欠陥ではない (fetch した ref の状態) ので赤にしない |
| 4 | `git` が起動できない・repo でない・どれかの git の command が非 0・集合 1 の rev-list の行の形が外れる (§4.2) | full + 理由の 1 行 (git が非 0 の時は、その stderr の最初の空でない行を 200 字までで理由に足す: `` `git diff ...` exited 128: fatal: ... ``) | 判定できない |
| 5 | `refs/remotes/origin/main` が無い (remote の名前が違う clone) | full | 同上 ([C11]) |
| 6 | merge-base が無い (祖先を共有しない) | full | 同上 ([C11]) |
| 6a | shallow な repo (`git rev-parse --is-shallow-repository` が `true`) | full | merge-base は exit 0 で commit を返し得る (depth 2 で測った) が、その commit が正しいかは未測定で、集合 1 の `<base>..HEAD` も boundary で切れる。merge-base を呼ぶ前に倒す ([C11]、§3.1) |
| 6b | `git merge-base --all HEAD refs/remotes/origin/main` が 2 行以上 | full + 理由の 1 行 (merge base の数) | §4.2 の superset の論証の前提 (P1) の後半の外。どれを base に選んでも他方の側の path を落とし得る (§3.1 の C7)。行 6a (shallow) の後、集合 1 の前に倒す |
| 7 | 変更集合が空 (main の上、差分の無い branch) | full | GitHub は push で全部走らせる (`|| github.event_name == 'push'`) のと同じ側 |
| 8 | 変更集合に `irregular` な path がある | full + その path の `repr` | [C6]: その名前では matcher の答えが dorny と食い違い得る。答えを使わない |
| 9 | それ以外 | `outputs(filters, 集合)` | — |
| — | `ci_scope.py` が例外で落ちる | **赤** (`ci-gated` の失敗) | skip にならない |

出力 (stderr、固定の形。S6 が pin する):

- `ci-scope: rust=<true|false> config=<true|false> -- <N> changed path(s) against merge-base <sha 12 桁> (refs/remotes/origin/main)`
- full の時: `ci-scope: FULL (rust=true config=true) -- <理由>`
- gate ごとに skip の時: `ci-scope: skipping <task>: no changed path is under the '<output>' filter of .github/ci-paths.yml (mise run ci-full runs everything)`
- 起こす時: `ci-scope: running: mise run <task> [::: <task>]`

「気付かれていない」ことが元の問題なので、skip は必ず行に出す。`bash scripts/ci-scope.sh --print` は判定の行だけを出して何も走らせない (手で確かめる用)。

### 4.4 mise の graph と起動 (lock・sweep・兄弟の赤)

```toml
min_version = "2026.12.5"           # (NEW) E1 が測った版。mise_problems が値を pin (N9)

[tasks.fixture-boundary]            # (NEW) ci.yml の check job の Fixture boundary の step と同じ script
run = "bash scripts/check-fixture-boundary.sh"

[tasks.ci]                          # run は不変、description だけ直す
description = "Run the CI checks locally (cargo tasks only when the change hits .github/ci-paths.yml; ci-full runs all), one run per machine at a time"
run = "bash scripts/ci-lock.sh mise run ci-run"

[tasks.ci-full]                     # (NEW) 同じ graph を、判定を full に固定して
env = { ELIDEX_CI_SCOPE = "full" }
run = "bash scripts/ci-lock.sh mise run ci-run"

[tasks.ci-run]                      # hide。depends_post は無くなる
depends = ["ci-gated", "trip-wires", "tools-test"]

[tasks.ci-gated]                    # (NEW) hide。path filter で gate される半分
run = "bash scripts/ci-scope.sh"

[tasks.ci-rust]                     # (NEW) hide。rust の output の検査と、その後の sweep
depends = ["check-default", "lint", "test-all", "doc", "fixture-boundary"]
wait_for = ["deny"]
run = "bash scripts/ci-sweep.sh"
```

`ci_scope.py` の起動 (判定の後):

1. `GATED = (("config", "deny"), ("rust", "ci-rust"))` (NEW) のうち output が true の task を選ぶ。false のものは skip の行を出す。
2. 選んだ task が無ければ exit 0 (何も起こさない)。在れば **1 つの子** を起こす: `mise run <task>`、2 つなら `mise run deny ::: ci-rust`。
3. 子の起動は `scripts/ci_lock.py` の `run(argv, env)` を import して 1 回だけ呼ぶ (SIGINT / SIGTERM / SIGHUP を子の PID に送り直して待つ、既存の関数。2 つ目の実装を書かない)。exit status はその戻り値。

設計上の選択と根拠 (どの段で決まったか):

- **script を置く場所 = ungated の横 (`ci-run` の depends の 1 つ)、lock の子と mise の間ではない** — 設計原則 (J4: *Security by structure* を tooling に当てる)。`ci` → script → `mise run <選んだ aggregate>` の形だと、`tools-test` に届くかどうかが script の中身に依存し、TOML の reader から経路が見えなくなる (umbrella §1 の (F))。今の形は `ci.run` の pin も `ci-run.depends ∋ tools-test` の pin もそのまま残る。
- **sweep = `ci-rust` の `run`、順は TOML の `depends` と `wait_for`** — 設計原則 (設計優先: 既存の抽象で解く) + tool-defined ([C17]・[C18])。draft 1 は script が `mise run ci-rust` の後に `mise run ci-sweep` を起こす形だった。その形は script が子を 2 つ順に持つので、子と子の間に届いた stop の signal を script が自分で覚えて次を起こさない仕組みが要る (`ci_lock.py` の `run` は呼び出しの間の signal を扱わない)。順を mise に持たせれば子は 1 つで、その仕組みが要らない。「cargo の検査が全部緑の後にだけ」は `depends` ([C17])、「`deny` が同じ run に在ればその後に」は `wait_for` ([C18]) — 今の `mise.toml` の「ci-sweep は全ての check の後、どれとも並ばない」(:179) のうち、cargo の検査と `deny` に対する部分を保つ。ungated の兄弟とは並び得るようになり、その安全は ungated の側への要求 (J6、P5) が持つ。sweep の定義は `scripts/ci-sweep.sh` の 1 つで、`[tasks.ci-sweep]` (手で打つ入口) と `ci-rust` の 2 つがそれを呼ぶ。E1 (d) が実物で順を測る。
- **`deny` と `ci-rust` は 1 つの run の中で並ぶ、片方が赤なら他方は止まる** — 今の graph と同じ振る舞い (今も 1 つの run の中で並び、最初の赤が run を止める、[C14])。draft 1 の「片方が赤でも残りは走らせる」は採らない (今と違う振る舞いを足す理由が無い、tier (2))。
- **`ci-full` = env 1 つ** — *One issue, one way*。full 用の graph (`ci-run-full`) を別に持つと task の列が 2 箇所になる (umbrella §1 の (G))。E1 (c) で env が届かないと分かった時だけ、代替として `ci-run-full` に替える (その時は PM に報告してから)。
- **`rust` が false の run は sweep しない** — 元の設計 §3.4。cargo が何も書いていない run で `target/` を消す理由が無く、同じ worktree の lock の外の bare `cargo` と重なる機会 (slot `#11-local-ci-unlocked-cargo-sweep-race` の R1) も減る。
- **赤の run は sweep しない** — 今の振る舞いを保つ ([C15] のとおり、今も `depends` が赤なら `depends_post` は skip される)。赤の round の間の `target/` の伸びは今と同じく `bash scripts/ci-lock.sh mise run ci-sweep` を手で (撤回済みの facet (ii) (PM 1681) を再開しない)。`tools-test` が赤でも cargo と `deny` が先に緑で終わっていれば sweep は走る (今は走らない)。

**兄弟の赤 (plan-review round 1 の Axis 2 IMP-A)**: `tools-test` か `trip-wires` が、`ci-gated` の下で cargo が走っている間に赤になった時。

- tool-defined ([C14]): 外側の mise は走っている task を SIGTERM で止め、失敗した task の status で終わる。
- この設計がすること: SIGTERM が `ci_scope.py` に届けば、`ci_lock.py` の `run` がそれを入れ子の mise に送り直し、その終了を待ってから非 0 で終わる。入れ子の mise が自分の task (cargo) を止めれば `ci-rust` の `depends` は緑で終わらず、sweep は始まらない ([C17])。launcher は `exec` で Python に置き換わるので、bash が間に残らない。
- **文書が言わないこと (未測定)**: (i) mise が SIGTERM を送る相手 (task の shell の PID か process group か)、(ii) 入れ子の mise が SIGTERM を受けた時に自分の task を止めるか、(iii) 外側の mise が、止めた task の終了を待ってから終わるか。(iii) が「待たない」なら、lock の wrapper の子 (外側の mise) が先に終わって lock が空き、入れ子の mise と cargo が lock の外に残る (J6 が破れる)。
- **今の graph との比較**: 今も cargo の task は外側の mise の直接の子で、同じ SIGTERM を受ける。(iii) が「待たない」なら今も同じ窓がある。この PR が足すのは鎖が 2 段深くなること (Python と入れ子の mise) だけ。
- **扱い**: E1 (f) が (i)〜(iii) を今の形 (基準) と新しい形の両方で測る (§5.3)。新しい形が基準より悪ければ (基準では残らない process が残る・基準では起きない sweep が lock の外で起きる)、実装を止めて PM に報告する。基準と同じ窓が両方に在る時は、今から在る residual として測定値を PM に報告し (slot の R1 の隣に足す事実)、この PR は止めない。
- **結果 (E1、mise 2026.12.5、2026-12-10。記録は `/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/an4/prb-e1/e1.log` (harness は同じ dir の `e1.py`)、各形の出力は同じ dir の `<scenario>-new.out`・`<scenario>-baseline.out` (例: `e2-new.out`)。repo の外の handoff の dir に置き、repo には入れない。cargo の leaf の stub (`check-default`) は signal を受けてから (e)・(e2)・(e3) では 1.5 s 後、(f) では 2.0 s 後 (`term_delay: 2.0`) に終わる。時刻は run の開始からの秒、lock は外からの poll)**:
  - (f) 兄弟の赤: 両方の形で lock は leaf の終わりの後に空き (新しい形: `tools-test_end=1.12 leaf_end=3.15 lock_free=['3.20']`、基準: `leaf_end=3.16 lock_free=['3.20']`)、`sweep_started=False`、exit 1 と `ERROR task failed` の行。新しい形では SIGTERM が `ci_scope.py` に届き、入れ子の mise の下の leaf と `deny` も SIGTERM を受けた ((i)・(ii))。(iii) はこの形では lock を先に空けない。窓は無い。
  - (e) wrapper の PID に SIGTERM: 両方の形で lock は leaf の終わりの後に空いた。新しい形: `t_sent=0.44 leaf_end=1.97 lock_free_after_signal=['2.04'] sweep_started=False` (PASS)。基準: `t_sent=0.20 leaf_end=1.73 lock_free_after_signal=['1.77'] sweep_started=False` (PASS)。窓は無い。
  - (e2) process group 全体への SIGINT: 両方の形で同じ窓が在る。新しい形: `t_sent=0.47 leaf_end=1.99 lock_free_after_signal=['0.49'] sweep_started=False`、leaf の終わりの行は `check-default end 38612<-1` (親を失った孤児)、exit 130。基準: `t_sent=0.24 leaf_end=1.75 lock_free_after_signal=['0.26'] sweep_started=False`、`check-default end 39016<-1`。wrapper と外側の mise は SIGINT の後の最初の poll (0.02 s 後) までに終わって lock が空き、leaf はその後 1.5 s 残った。sweep はどちらの形でも始まらなかった。§5.3 の (e2) の「lock が leaf の終わりの後に空く」は両方の形で満たされない。
  - (e3) process group 全体への SIGHUP ((e2) と同じ形で signal だけを替えた。harness の変更は 2 つ: stub が SIGHUP も SIGINT・SIGTERM と同じく受けて遅れて終わる (既定の処理のままなら leaf はその場で死に、測る窓が無い)、group へ送る signal を引数にした。他の scenario は SIGHUP を送らないので変わらない): 両方の形で lock は leaf の終わりの後に空いた。新しい形: `t_sent=0.46 leaf_end=1.96 lock_free_after_signal=['2.05'] sweep_started=False` (PASS)、leaf の終わりの行は `check-default end 45087<-45085` (親は入れ子の mise のまま)、exit 143、`ERROR task failed` の行 3 つ。基準: `t_sent=0.15 leaf_end=1.69 lock_free_after_signal=['1.72'] sweep_started=False` (PASS)、`check-default end 45123<-45121`、exit 1。SIGINT (e2) と違い、外側の mise は leaf の終わりを待ってから終わった。窓は無い。
  - 判定: 新しい形は基準より悪くない (残る process は同じ cargo の leaf 1 つで、lock の外の sweep はどちらにも無い) ので、この項の後半 (今から在る residual、この PR は止めない) に当たる。lock の後に残った leaf と重なり得るのは別の session の run (その cargo と sweep) で、それは slot `#11-local-ci-unlocked-cargo-sweep-race` の R1 の隣の事実 (§8.2 の R6)。J6 の「全部が wrapper の子の寿命の中」はこの形で偽なので、§5.3 (f) のとおり同じ commit で §2 の J6・J4 × J6 と umbrella §2 の J6 を直した。

**mise の版の下限 (r1 の A3-MIN-1)** — tier (2)。J6 (sweep は cargo と並ばず、lock の中) は mise の振る舞い ([C12]・[C14]・[C17]・[C18]) に立ち、実物の鎖は E1 が 2026.12.5 で 1 回測るだけ。`min_version = "2026.12.5"` ([C20]: 文字列は hard の下限で、古い mise は error で止まる) で、測っていない古い版で走らせない。`mise_problems` がその値を `MISE_MIN_VERSION` と完全一致で pin する (N9)。E1 を走らせた版が 2026.12.5 でなければ、実装の時にその版に合わせる (E1 の記録と同じ値)。**残るもの**: `min_version` は新しい版を止めない。だから「mise の振る舞いは release ごとに変わり得る」という今の警告は消さず、`[tasks.ci-rust]` の comment に移す (下)。**測り直しの trigger**: `min_version` を上げる PR は E1 の (d)・(e)・(e2)・(e3)・(f) をその版で測り直し、PR body に書く (N9 の pin を変える時の comment にこの 1 文を置く)。

`mise.toml` の comment: `[tasks.ci]` の「ci-sweep is covered only when …」の文を「sweep は `ci-rust` の `run` なので、入れ子の run の中 = 常に lock の中」に直す。`[tasks.ci-run]` の `depends_post` の段落のうち、mise 2026.12.3 の観測と Trade-off は消し、「版の pin が無い」は `min_version` の 1 文に替える。赤の round の手動 sweep の 1 文、slot の 1 文、release ごとの振る舞いの変化の警告 (「この graph が頼る入れ子の run・`depends`・`wait_for`・失敗の時の SIGTERM は `min_version` の版で測った。新しい版は止めないので、振る舞いの変化に気づいたら E1 を測り直す」) は `[tasks.ci-rust]` の comment に移す。`[tasks.ci-gated]` の comment に判定の条件 (変更集合は superset、判定できなければ full、上書きは `ci-full` だけ) を書く。`[tasks.ci-rust]` の comment に §4.5 の対応 (どの member が ci.yml のどの step に当たるか) と `wait_for` の理由を書く。同じ comment に sweep の並びの範囲を書く: sweep は cargo の検査と `deny` の後にだけ走るが、外側の `trip-wires` / `tools-test` とは並び得る。だから ungated の task (`trip-wires`・`tools-test` と、それらに足す member) は cargo を呼ばず `target/` を読み書きしない、それを pin するのは `scripts/test_ci_paths_complement.py` の P5。`[tasks.check-profiles]` の `Not in [tasks.ci-run]` (:143) を `Not in the ci graph` に直す。comment にも interpreter の名前を書かない。

### 4.5 対応表 (ci.yml の job → filter の output → local の task)

| ci.yml の job (gate) | output | local の task (`mise run ci` の中) |
|---|---|---|
| `check` — fmt / clippy all-targets / nextest / doc-test | `rust` | `ci-rust` の `lint` (`lint-fmt` + `lint-clippy`)、`test-all` |
| `check` — Fixture boundary の step | `rust` | `ci-rust` の `fixture-boundary` (NEW。PM 1684 (4)) |
| `feature-profiles` | `rust` | 無し (`mise run check-profiles` を手で。PM 1671、§7) |
| (ci.yml に無い。local だけ) | `rust` | `ci-rust` の `check-default`、`doc` (`scripts/doc-changed.sh`)。PM 1672 が残した local の mirror |
| `deny` | `config` | `deny` |
| `trip-wires` (gate 無し) | — | `trip-wires` (常に) |
| `tools` (gate 無し) | — | `tools-test` (常に) |
| (無し) | `rust` | sweep (`ci-rust` の `run`。cargo の検査と `deny` が緑の後) |

**pin される向き** (J7): job → output は `GATES` と G2 (PR-a)。output → task は `GATED` と S8b、`ci-gated` の `run` 文字列と `ci-run.depends` は `mise_problems`。**pin されない向き**: `ci-rust` の `depends` の中身 (どの cargo の task が入っているか) は pin しない — member が減っても local の網が粗くなるだけで GitHub の gate は不変、tier (2) (lock の plan §4.3 が `check` に pin を置かなかったのと同じ判断)。よって「local の task が ci.yml のどの step に当たるか」は表と `mise.toml` の comment が言うだけで、検査は無い。

### 4.6 環境変数が検査に届くこと (plan-review round 1 の Axis 2 IMP-B)

`ELIDEX_CI_SCOPE` は `mise run ci-full` の時、`ci-gated` だけでなく `tools-test` とその member にも届くと読む。これは [C13] からの推論で、tool-defined ではない — [C13] が言うのは「`run` から起こした `mise run` は子 process として継承する」までで、その入れ子の run の `depends` の各 task (`ci-gated`・`tools-test`) の process の環境に在るかは書いていない。E1 (c) が `ci_scope.py` と `tools-test` の stub の両方で測る。届かない側に倒れても、下の隔離があるので control の結果は変わらない。user が shell で export していても同じ。`scripts/test_ci_scope.py` の control が、この変数を継いだまま `decide` を呼ぶか launcher を子 process として起こすと、`full` なら判定が全部 full に、他の値なら exit 2 に変わり、`tools-test` の結果が入口と shell の状態に依ることになる。

- **`ci_scope.py` の側**: `os.environ` を読むのは `main` の 1 か所だけで、そこから `decide(root, env)` に引数で渡す。`decide`・`changed_paths`・起動の関数は `os.environ` を読まない。
- **control の側**: すべての control は環境を明示して渡す。`decide` には test が作った dict を、子 process (S4 の git、S7 の launcher) には `ELIDEX_CI_SCOPE` を落とした環境に test が要る値だけを足したものを渡す。
- **S9 (それを pin する)**: test の process の `os.environ` に `ELIDEX_CI_SCOPE=full` を置いた状態と `=bogus` を置いた状態で、S5 の行 9 (計算値)・S6 の 1 件・S7 の 1 件を走らせ、置かない時と同じ結果になること。
- `ci_scope.py` が子 (`mise run deny ::: ci-rust`) に渡す環境からこの変数は落とさない: cargo の task は読まず、入れ子の mise の下に `ci_scope.py` を呼ぶ task は無い。

### 4.7 filter file と complement の差分

- `.github/ci-paths.yml` の `rust` に `scripts/doc-changed.sh` を足す (`[tasks.doc]` が走らせる script。今は filter に無く、この script だけを変えると local の `doc` が走らなくなる)。**GitHub の filter の変更なので PR body に書く** (この script だけを変える PR で `check` / `feature-profiles` が走るようになる。GitHub の job はこの script を読まないので、検査の中身は増えない)。
- `.github/ci-paths.yml` の `config` に `mise.toml` を足す (pre-push の `/code-review` の A)。local の `deny` task は `mise.toml` で定義されるので、`[tasks.deny]` の編集が local の `deny` を skip させてはならない。GitHub の `deny` も `mise.toml` の編集で走るようになる (安価)。**GitHub の filter の変更なので PR body に書く**。`mise.toml` は両方の key に当たるので `RUST_ONLY` から外す (表に載るのは片方の key だけが当たる path、PR-a の P2)。umbrella §5.1 の 2 点目の `doc-changed.sh` の先例と同じ置き場。
- `scripts/test_ci_scope_graph.py` (NEW。実装で complement から分けた。理由は変更する file の表の注と §11 の末尾):
  - **共有の loader と閉包の関数 (NEW、r1 の A1-MIN-2)**: `load_mise_tasks(text)` (`tomllib` で読み `tasks` の table を返す。文法外は赤) と `task_closure(tasks, roots)` (`depends` を辿った閉包と、各 task の `run` 文字列を返す) を 1 つずつ置き、P3 (a) と P5 の両方がそれを呼ぶ。**閉包の関数が赤にする形** (r1 の A3-MIN-3、[C21]): 閉包の中の task が (i) `run` を文字列以外 (配列。配列の `{ task = … }` の step は `depends` の辺でないので、閉包が見落とす) で持つ、(ii) `file` か `run_windows` を持つ、(iii) `depends` の要素に文字列以外を持つ、(iv) `depends_post` を持つ、(v) 名前が `mise.toml` の `tasks` に無い (file task 等)。どれも「名指しを読めない」ので、黙って通さず task の名前と形を名指して赤。**明示に通す形** (r1 Step 4.5 の R-MIN-2): `run` も `file` も (`run_windows` も) 持たない task は集約の task (`depends` だけが走る。live の `[tasks.lint]` = `depends = ["lint-clippy", "lint-fmt"]`、`ci-rust` の閉包に在る) で、名指しの文字列を持たないとして通し、その `depends` は辿る。「`run` が無い」を形の赤に数えると live の tree が赤になり、「`run` が無いなら辿らない」とすると集約の下の task の名指しを見落とす。`mise_problems` (pin layer) は 3 つ目の読み手として残る — pin layer の閉包 (PIN_FILES) は complement の member を import できず、`mise_problems` は caller が渡した text を読む関数なので、loader を共有する相手にならない (PR-a plan §3 の表の外と同じ境界)。
  - **P3 (a) (NEW、導出)**: `mise.toml` は gate された task を定義するので、各 gated task の key は `mise.toml` に当たらなければならない (当たらなければ task と key を名指して赤。mutant: `config` から `mise.toml` を外す)。共有の loader で `mise.toml` を読み、`GATED` の task (`ci-rust`、`deny`) について共有の閉包の関数を呼び、閉包の中の各 task の `run` 文字列を集める。tracked な path のうち、そこに文字列として現れるものは、その task の output の列に当たるか、`LOCAL_GATED_NOT_INPUT` (NEW、(path, 理由) の列) に載っていること。最初の中身は `scripts/ci-sweep.sh` の 1 件 (cargo の結果を変えない後始末)。`run` 文字列が名指す tracked な `.sh` / `.py` の text も、PR-a の P3 と同じ規則 (同じ関数) で推移的に辿る (comment だけの行を除く、訪れた file は 1 度だけ。PR-a plan §4.4 の P3、plan-review r1 の MIN-3)。名前の認識 (前後の境界、先頭の `./` と `.` か `}` の後の `/`、`$IDENT`・`${…}`・`$(…)` の後の `/` を境界にすること。PR-a plan §4.4 の P3 の「名指し」、r1 Step 4.5 MIN-N4 と round 2 N-1) も同じ関数で、`run = "bash ./scripts/x.sh"` と `"$root/scripts/x.sh"` の形も名指しに数える。local の閉包に入る `scripts/doc-changed.sh` の `"$crate_dir/Cargo.toml"` は root の `Cargo.toml` を名指したと読まれる (赤の側の読み違い) が、`Cargo.toml` は `rust` にあるので当たる (PR-a plan §3.1 の P3 の既知の hit)。`GATED` の task 名は test の中の定数で持ち、S8b が `ci_scope.py` の `GATED` と結ぶ (complement の member は `ci_scope.py` を import しない: process を起こす module を live の tree の検査に持ち込まない)。
  - **P5 (NEW、ungated の task は cargo も `target/` も使わない、tier (2))**: J6 の「cargo の検査とは並ばない」が成り立つための ungated の側への要求を pin する (architect 構造 review r1 の注 3)。
    - 母集団 (導出、§3.1 の測定と同じ集合): `mise.toml` を共有の loader で読み、`ci-run.depends` から `ci-gated` を除いた task (今は `trip-wires`・`tools-test`) の各々について、`run` 文字列と、それが起こす入口の script と、その script が member を見つける pathspec の tracked な file。**入口は `run` から導出する** (r1 Step 4.5 の R-IMP-1): 共有の loader が返す `run` 文字列を `bash <path>` の形 (空白で割って 2 語ちょうど、1 語目が `bash`、2 語目が tracked な path) として読み、2 語目を入口にする。その形でない `run` (語の数が違う・`bash` でない・path が tracked でない) は task の名前と `run` を名指して赤。P5 は入口の literal を持たず、pin layer の module (`scripts/python_suites_readers.py` の `TOOLS_TEST_RUN` 等) も import しない — import すると P5 の file が pin helper の importer になり、P6 の閉包の規則 (`scripts/test_python_suites_driver.py:657` の「imports a pin helper but is not a pin file」) が赤にし、`PIN_FILES` に足すと今度は P5 の file が import する `scripts/ci_paths.py` も pin file でなければならなくなる (同じ P6 の前半の規則)。`run` の値そのものは `mise_problems` (pin layer) が `TOOLS_TEST_RUN` と完全一致で pin しているので、P5 が値を持たなくても 2 つの文字列が別々に古くなることは無い。member の pathspec は test の中の表 `UNGATED_MEMBERS` (NEW、task 名 → pathspec): `trip-wires` → `:(glob)**/*trip-wire*.sh` (§3.1 の広げた式、13 本。`scripts/trip-wires.sh` 自身の glob `.claude/tools/*-trip-wire.sh` の superset で、source される helper を含む)、`tools-test` → `:(glob)**/test_*.py` (`scripts/python_suites_driver.py:38` の `MEMBER_PATHSPEC`。P5 は driver を import せず、driver の source にこの代入の行が字面どおり在ることを確かめる)。8bba459a で 39 本 (入口 2 + 13 + 24)。母集団の task は共有の loader と閉包の関数で取る (根 = `ci-run.depends` から `ci-gated` を除いたもの)。閉包が根と等しくない (`depends` を持つ ungated の task)・表に無い ungated の task は赤 (新しい ungated の task は、自分の member の集合を表に書くまで赤)。閉包の関数の形の赤 (上) も ungated の側に同じく効く。pathspec が 0 本なら赤。
    - 述語: shell の file と `run` 文字列は、comment だけの行を除いた行に、語としての `cargo` (前後が `[A-Za-z0-9_-]` でない)、`cargo-<sub>` の語 (例: `cargo-sweep`)、`$CARGO` / `${CARGO}`、`CARGO_TARGET_DIR`、`mise run` (語)、前が `[A-Za-z0-9_.-]` でない `target/` のどれかがあれば赤 (pre-push の `/code-review` の D。mutant は各パターンを外す)。**採用 (狭めた形)**: shell の `target` は、shell 変数の root の直後の path segment (`\$\{?[A-Za-z_][A-Za-z0-9_]*\}?/target(?![A-Za-z0-9_.-])`、例 `"$root/target"`・`${ROOT}/target`) だけを hit にする。語の末尾なら何でも、にはしない: live の `.claude/tools/webref-generic-core-trip-wire.fixtures.sh:518` (`ln -s 'harmless/target' entry`、symlink の中身で cargo の target ではない) は変数の root が無いので hit でなく、unit の negative に入れた。 (amended 2026-12-11 by PM 1668 (2): that file was deleted by tooling review PR-4; the unit negative stands on its own.)mutant は `_VAR_TARGET` を外す。Python の argv `"mise", "run"` は足さない: live の `scripts/test_ci_scope.py:699`・`:703`・`:707` は mocked runner の期待値で run ではなく、見分けは subprocess 呼び出しの AST 読みを要し nit に対して過大 (§11 の D の行に残余として記す)。Python の member は AST の文字列定数を見る: 値が `cargo` か `cargo ` で始まる (argv の先頭と shell の形)、または `target` か `target/` で始まる・`/target/` を含む・`/target` で終わる、なら赤。字面ではなく定数を見るのは、`scripts/test_python_suites_ci.py` の fixture の文字列 (:37 と :78。どちらも `cargo check` を埋めた ci.yml / TOML の断片で、`cargo` で始まらない) を当てないため — allow の表を持たない。
    - 範囲 (1 段): member が import する helper (`scripts/python_suites_*.py` 等) と、member が起こす script は追わない。P3 (と PR-a の P3) は script を推移的に辿るが、それは tier (1) の分類 (J3) だからで、P5 は tier (2) の要求なので 1 段に留める。f-string や連結で組んだ `cargo` も見えない。今は該当が無い (§3.1)。破れた時に壊れるのは sweep と並んだ ungated の cargo で、slot `#11-local-ci-unlocked-cargo-sweep-race` と同じ種類の重なり。
  - 表: `mise.toml` は `rust` と `config` の両方に当たるので `RUST_ONLY` に置かない。`scripts/doc-changed.sh` を `NOT_CARGO_INPUT` から `RUST_ONLY` に移す (理由: local の `doc` task の入口。deny が読む graph も license も変えない)。この PR の NEW 3 本 (`scripts/ci_scope.py`、`scripts/ci-scope.sh`、`scripts/test_ci_scope.py`) を `NOT_CARGO_INPUT` に足す (cargo の結果を変えず、control は ungated の `tools-test` で走る。`ci_scope.py` を filter に入れない理由もこれ)。

### 4.8 reader と pin (pin layer、`scripts/test_python_suites_ci.py`)

- **`mise_problems`** (N7 の fixture を更新):
  - top-level の `min_version` (NEW の検査、N9): 文字列で、`MISE_MIN_VERSION` (NEW、`"2026.12.5"` = E1 を測った版) と完全一致。無い・table の形 (`{ hard, soft }`)・別の値は赤。定数の comment: 「上げる PR は E1 の (d)・(e)・(e2)・(e3)・(f) をその版で測り直す」(§4.4)。
  - `tasks.ci` は `run` が不変 (`CI_TASK_KEYS`、`run == CI_RUN`)。`description` の文言は pin しない。
  - `tasks.ci-full` (NEW の検査): key は `{description, env, run}` の中、`run == CI_RUN`、`env` は `{"ELIDEX_CI_SCOPE": "full"}` と完全一致。
  - `tasks[CI_RUN_TASK]`: `CI_RUN_TASK_KEYS` から `depends_post` を外す (戻すと無条件の sweep が復活するので赤)。`depends` は `tools-test`・`trip-wires`・`ci-gated` を含む文字列の list。
  - `tasks.ci-gated` (NEW の検査): key は `{description, hide, run}` の中、`run` は `bash scripts/ci-scope.sh` と完全一致 (引数を足す形・launcher を通さない形は赤)。
  - `tasks.ci-rust` (NEW の検査): key は `{description, hide, depends, wait_for, run}` の中 (`depends_post` は赤)。`run` は `bash scripts/ci-sweep.sh` と完全一致、`wait_for` は `["deny"]` と完全一致、`depends` は空でない文字列の list (中身は pin しない、§4.5)。
  - `tasks.tools-test` は不変。
- pin layer の外 (`scripts/test_ci_scope.py` の **S8b**): `read_filters_file` で読んだ live の key の集合 == `GATED` の output の集合。`GATED` の task 名の集合 == complement の member の定数 (§4.7)。

## §5 Tests (Supported-surface: どの coverage が何を守るか)

### 5.1 control

注 (実装時): P3 (a)・P5 とその synthetic 試験 (`TestSharedMiseReader` / `TestP3a` / `TestP5`) と live の試験 (`TestLiveScope`) は `scripts/test_ci_scope_graph.py` にある (`scripts/test_ci_paths_complement.py` が 1000 行を超えるため。以下の表の file 名はこの注で読み替える)。

共通: process を起こす control は temp dir の中の scratch の repo だけを使い (`git init`、global / system の設定を外す)、同時に 2 process まで。環境は §4.6 のとおり明示して渡す。**wall-clock の待ち (`timeout=`・`time.sleep`・readiness loop) を持たない** ように書く (起こすのは scratch の git と、すぐ終わる偽の `mise` だけ)。実装で `timeout=` を置くことになったら、ci.yml の `tools` job の comment の Timeout の規則の第 2 節に従い、final head で driver を nextest と並べた 1 run と、その member の time 行を PR に記録する。

| # | control (`scripts/test_ci_scope.py`、断りが無ければ) | 殺す mutant |
|---|---|---|
| S4 変更集合 (tier (1)) | §3.1 の 1 つ目の表の 8 状態と、2 つ目の表の C1〜C6 の 9 行 (`stale-revert`・`ours-merge`・`sync-revert`・`merge-content`、`sync` の `L` 3 通り、`octopus` の `L` 2 通り) と C8 (`in-branch-revert`) を scratch の repo で再現し、和集合が表の「辺の条件」の列と等しい (どの行も GitHub の一覧に当たる `git diff main...HEAD` の superset であることも assert。`L` が取り込んだ main と同じか新しい `sync`・`octopus` の 3 行は等しいことも)。加えて空白・非 ASCII・改行を含む file 名 (`-z`)。**署名** (r1 Step 4.5 の R-MIN-6。集合 1 が `git log` を呼ばなくなった後も guard として残す): `-c log.showSignature=true` を git の環境 (`GIT_CONFIG_COUNT` 等、test が明示に渡す環境) に置き、署名した commit を範囲に持つ状態で判定が行 9 (計算値) で、集合 1 が設定なしの時と同じ。同じ環境で、`git log --format='%H %P'` の出力に `No signature` が在り、`git rev-list --parents --ancestry-path` の出力に無いこと (mutant が殺される前提と、この版の形の前提) も assert する (§3.1 の `sig/` の形。署名の鍵は test が temp dir に `ssh-keygen` で作り、`-c gpg.format=ssh` で署名する。`ssh-keygen` が無い環境では skip でなく赤 (suite の skip は赤の規則)。`tools` job の runner に在ることは実装の push の run で見る — 未測定)。**行の形** (N-MIN-10): rev-list の出力を読む関数に合成の text (object 名の行の前に `No signature` の行を持つもの) を渡すと形の誤り (行 4) になる | 4 つの集合のどれかを落とす (各々を 1 つの状態が殺す: `stale-revert` (と 3 行目) が集合 1、4 行目が集合 2、`add -N` が集合 3、未追跡が集合 4) / 集合 1 を 2 点の diff (`git diff <base> HEAD`、draft 4 の形) に戻す — `stale-revert` が殺す / 親の列を `--first-parent` で取る — `ours-merge` が殺す / merge の辺を飛ばす (親を 1 つしか見ない) — `merge-content` が殺す / **辺の条件を外す** (draft 5 の `--diff-merges=separate` と同じ集合) — `sync` (`L` = 取り込んだ main の先端) が `p.rs` を余分に出して殺す / **`--ancestry-path` を落とす** (`git rev-list --parents <B>..HEAD`、`D` = その 1 語目 ∪ {`B`}) — 同じ `sync` の状態と `octopus` (`L` = 取り込んだ main の先端) が `p.rs` を余分に出して殺す (§3.1 の再測定) / **`D` から `B` を落とす** (draft 6 の「辺の条件を強める」と同じ集合) — `octopus` (`L` = 取り込んだ main の先端) が空集合で殺す / **rev-list を `--no-show-signature` の無い `git log --format='%H %P' --ancestry-path` に替える** (draft 7 の `--no-show-signature` を外す mutant の置き換え。その flag を持つ呼び出しはもう無い) — 署名の状態で log の先頭に `No signature` の行が混ざり、行の形の確かめが行 4 (full) にするので、行 9 と集合を assert する署名の control が殺す (行の形の確かめが無いと、その行の語は `D` に無い親として黙って飛ばされ、結果が変わらず殺せない — §3.1 の署名の項) / **行の形の確かめを外す** — 行の形の合成の text が通って殺される / `--no-renames` を外す / `-z` を外す / `--no-relative` と `-C` を外す (親ごとの diff、subdir の状態が殺す) |
| S5 fail-safe (tier (1)) | §4.3 の表の各行: 1 → full、2 → exit 2、3 (無い / 文法外) → 赤で runner が 1 度も呼ばれない、3 の key (作業ツリーの filter file に key が 1 つ多い・1 つ少ない) → 赤で runner が呼ばれない、3a (`origin/main` に filter file が無い・文法外の版を commit した ref・key が 1 つ多い版・**改行を CRLF にした版** (他は live の file と同じ bytes、r1 Step 4.5 round 2 の N-MIN-9)) → full、4 (PATH に git が無い、repo でない) → full、5・6・7 → full、6a (`git clone --depth 2` した scratch の repo。merge-base は exit 0 を返す、§3.1) → FULL の行の理由が shallow で、merge-base を呼ばない、6b (§3.1 の C7 の criss-cross) → FULL の行の理由が merge base の数で、集合 1 を作らない、8 (改行を含む名前の変更) → full で理由に `repr`、9 → 計算値。例外 → 非 0 | 判定できない時に「変更なし = 全部 skip」に倒す / 未知の env の値を無視する / filter の error を握りつぶす / 行 8 を外す / 行 3a で 2 つ目の版が読めない時に作業ツリーの版だけで判定する / **blob を `text=True` で受ける** — universal newlines が CRLF を LF に変えて版が読め、CRLF の版の状態が full でなく計算値の行になり殺される / 行 6a を外す (depth 2 の状態で merge-base が exit 0 なので計算値の行になり、殺される。depth 1 では行 6 が拾うので殺せない — だから depth 2 を使う) / **行 6b を外す** (`--all` を付けず 1 つ目の base で続ける) — C7 で計算値の行になり殺される / **作業ツリーの版の key の過不足を full にする** (draft 5 の形、r1 Step 4.5 の R-MIN-3) — 3 の key の状態が赤でなく full で殺される |
| S12 filter の 2 つの版の OR (tier (1)、r1 の A2-IMP-2) | scratch の repo で、作業ツリーの filter に無く `refs/remotes/origin/main` の filter にだけ在る entry (`rust` の下の `newdir/**`) と、`newdir/x` だけの変更 → `rust=true`。逆 (作業ツリーにだけ在る) も true。どちらにも無い → false。branch が filter file を変えた状態 → 両 key true | 作業ツリーの版だけを読む (draft 4 の形) — 1 件目が殺す / OR でなく AND — 2 件目が殺す / `origin/main` の版だけを読む — 2 件目が殺す |
| S6 起動 (runner を差し替え) | 4 通りの判定で、呼ばれる argv: 両方 true → `mise run deny ::: ci-rust` の 1 回、`rust` だけ → `mise run ci-rust`、`config` だけ → `mise run deny`、両方 false → 呼ばれない で exit 0。runner の戻り値がそのまま exit status (0 / 7)。出力の 4 形 (§4.3) | skip の行を出さない / false の output の task を起こす・true のものを落とす / 赤を 0 にする / 子を 2 回起こす |
| S7 launcher (tier (2)) | PATH の先頭に偽の `mise` (引数を file に書いて exit 0 / 7 する shell script) を置き、`bash scripts/ci-scope.sh --root <scratch の repo>` が判定どおりの `mise run …` を呼び、status を返す。1 件ずつ | launcher が引数を落とす / status を畳む |
| S8b key と task の結び | §4.8 の末尾 | filter に key を足して local の対応を忘れる / `GATED` と complement の定数がずれる |
| S9 環境の隔離 | §4.6 | `decide` が `os.environ` を直接読む / 子 process が親の環境をそのまま継ぐ |
| S11 3.9 の run の record (NEW、PR-a の plan-review r1 Step 4.5 MIN-N1。N17 の形) | `REAL_PY39_RUN` (module の定数) の key は `sha256`・`date`・`interpreter` (`"<version> <sys.executable>"`、版は `3.9.` で始まる)・`argv` で過不足なし、`sha256` の key は `scripts/ci_paths.py` と `scripts/ci_scope.py` の 2 つちょうど。live の 2 file の bytes の sha256 が record と等しい — 違えば「<file> changed since its last run on <interpreter> (<date>, <digest>): record a new run」で赤にし、どちらの file かを名指す。比べる関数は record と file を読む関数を引数に取り、live でない入力でも呼べる形にする。**既知の hit (合成)**: live の record の `scripts/ci_paths.py` の digest を 1 桁変えた写しで赤 (`ci_paths.py` を名指す)、`scripts/ci_scope.py` の側も同じ。版が `3.15.2` の写しで赤。先例: `scripts/test_python_pin.py` の `REAL_OLD_RUN` (:54) と `control_N17` (:548) — 実物の run の記録をそれと比べる control と同じ file に置き、変わったら「record a new run」で赤 | **mutant 1**: `ci_scope.py` だけを hash する — `ci_paths.py` の側の合成が緑になる (PR-a の file が変わっても 3.9 で走らせ直さない)。**mutant 2**: digest の key が在ることだけを見て値を比べない — 両方の合成が緑になる。**mutant 3**: interpreter の版を見ない — `3.15.2` の合成が緑になる |
| P3 (a) (`scripts/test_ci_scope_graph.py`、tier (1)) | live の tree で緑。合成した `mise.toml` での赤: gate された task の `run` に現れる未 filter の script、`depends` の閉包の 2 段目に現れるもの、`run` が名指す script の text が名指す未 filter の script、`LOCAL_GATED_NOT_INPUT` の死んだ entry。**形の赤** (r1 の A3-MIN-3): 閉包の 2 段目の task の `run = ["bash scripts/x.sh"]` (配列)、`run = [{ task = "y" }]`、`file = "scripts/x.sh"`、`run_windows` を持つ task、`depends = [{ task = "y" }]`、`depends_post` を持つ task、`mise.toml` に無い task の名前 — どれも task 名と形を名指して赤。対照: allow に載った script、文字列の `run`。**集約の task (r1 Step 4.5 の R-MIN-2)**: live の `lint` (`run` も `file` も無く `depends` だけ) で緑 (既知の実在の形)。合成: `run` の無い集約の task の `depends` の下の task が未 filter の script を名指す → 赤 (集約を辿る) | 閉包を 1 段で止める / script を辿らない / `rust` と `config` を取り違える / 文字列でない `run` を黙って飛ばす (配列の合成が緑になる) / `file` を見ない / **`run` が無いことを形の赤に数える** — live の `lint` で live の tree が赤になる / **`run` の無い task の `depends` を辿らない** — 集約の下の合成が緑になる |
| 共有の loader と閉包 (tier は呼ぶ側に従う: P3 (a) は (1)、P5 は (2)) | P3 (a) と P5 が同じ `load_mise_tasks` と `task_closure` を呼ぶ。合成: ungated の側 (`trip-wires` の `run`) を配列にした `mise.toml` で P5 が同じ形の赤を出す。文法外の `mise.toml` で両方が同じ message で赤 | P5 が自分で `tomllib` を読み、配列の `run` を `str()` で文字列にする — ungated の配列の合成が緑になる |
| P5 (`scripts/test_ci_scope_graph.py`、tier (2)) | live の tree で緑 (39 本、hit 0)。**入口の導出 (r1 Step 4.5 の R-IMP-1)**: 入口は各 task の `run` から `bash <tracked path>` として読む。合成の `mise.toml` の赤: `tools-test` の `run = "python3 scripts/python-suites.sh"` (`bash` でない)、`run = "bash scripts/python-suites.sh --x"` (3 語)、`run = "bash scripts/no-such.sh"` (tracked でない)。**既知の hit (導出が効いていること)**: `tools-test` の `run` を合成の入口 `scripts/x-suites.sh` (中身に `cargo metadata` の行を持つ、合成の tracked の列に足す) に向けると、その入口の行で赤。**control (既知の hit を検出する)**: 同じ述語を `scripts/ci-sweep.sh` に当てると 4 行 (:17・:19・:23・:24)、`scripts/doc-changed.sh` に当てると 3 行 (:30・:43・:47) を名指す (2026-12-10、scratch の写しの述語で測定)。合成の赤: `.claude/tools/` の下の合成の wire に `cargo metadata --format-version 1` の行、`ls target/debug` の行、合成の `test_x.py` に `subprocess.run(["cargo", "metadata"])` と `subprocess.run("cargo test", shell=True)`、`ci-run.depends` に表に無い ungated の task。合成の緑 (対照): comment の行の `# cargo`、`nltarget/` (§3.1 の実在の形)、`scripts/test_python_suites_ci.py` の 2 つの fixture の文字列 (live) | **mutant 1**: 母集団を入口の 2 本だけにする (member の pathspec を外す) — 合成の wire と `test_x.py` の赤が緑になる。**mutant 2**: Python の member にも行の字面の述語を当てる — live の `scripts/test_python_suites_ci.py` の 2 行で live の tree が赤になる。**mutant 3**: 入口を literal (今の 2 本の path) で持ち、`run` から導出しない — 合成の入口 `scripts/x-suites.sh` の既知の hit が緑になる。**mutant 4**: `bash <path>` の形を確かめず 2 語目を取る — `python3 …` と 3 語の合成が緑になる。ほか: 表に無い ungated の task を黙って通す。**P6 の閉包 (pin layer の既存の control)**: P5 の file が pin helper を import すると、P6 (`scripts/test_python_suites_driver.py:657`) が live の tree で赤にする — draft 5 の `TOOLS_TEST_RUN` の import はこれで殺される形だった (r1 Step 4.5 の R-IMP-1) |
| N9 `min_version` (`scripts/test_python_suites_ci.py`、tier (2)、r1 の A3-MIN-1) | `mise_fixture` の `min_version = "2026.12.5"` で緑。赤: `min_version` が無い、`"2026.12.4"`、`{ hard = "2026.12.5" }` の table。live の `mise.toml` で緑 | `min_version` の値を見ない (別の値の fixture が緑になる) / key が在ることだけを見る |
| N7 / N8 (`scripts/test_python_suites_ci.py`) | `mise_fixture` を新しい形に更新。赤: `ci-run.depends` に `trip-wires` / `ci-gated` が無い、`ci-run` に `depends_post`、`ci-gated.run` に引数・launcher なし・別 script、`ci-full` の `env` が無い / 別の値 / 余分な key、`ci-full.run` が `CI_RUN` でない、`ci-rust.run` が別 script、`ci-rust` に `depends_post`、`ci-rust.wait_for` が無い / 別の値。緑: `hide` あり・なし | 各 fixture が対応する |

`ci_scope.py` の source の mutant (上の「殺す mutant」の列) は、tracked な runner を置かず、実装時に 1 つずつ手で当てて赤を確かめ、PR body に表で記録する (PM 1662 / 1665)。

### 5.2 test を足さないもの

- `[tasks.fixture-boundary]` の中身は既存の script (ci.yml の step が毎 PR で走らせている)。task の追加に test は足さない。
- `ci-rust` の `depends` の中身 (§4.5)。

### 5.3 実物の境界 (実装時に 1 回ずつ、手で。`tools` job に mise は無い)

隔離の作法は E1 / E2 と E3 で別で、混ぜない。

**E1 / E2 の隔離 (stub の graph、cargo を走らせない)**: scratch の project に §4.4 の形を置き、cargo の task と `tools-test` / `trip-wires` / `deny` / sweep を `exit N` / `sleep` / marker を書く stub に替える。`scripts/ci_scope.py`・`scripts/ci-scope.sh`・`scripts/ci_paths.py`・`scripts/ci_lock.py`・`scripts/ci-lock.sh`・`.github/ci-paths.yml` は実物の写し。scratch の project は git の repo にし、`refs/remotes/origin/main` を置く。mise の state は隔離する (`MISE_DATA_DIR` / `MISE_CACHE_DIR` / `MISE_STATE_DIR` / `MISE_CONFIG_DIR` を scratch に、`MISE_GLOBAL_CONFIG_FILE` を空 file に。`mise trust` はこの隔離した state の下でだけ打つ。後で `~/.local/state/mise/trusted-configs` / `tracked-configs` に scratch の entry が無いことを確かめる)。lock の file は `--lock-file` で scratch に向ける (実物の `LOCK_PATH` を取らない)。同時 2 process まで。

- **E1 (最初に測る。通らなければ実装を止めて PM に報告)**: 記録の先頭に `mise --version` を書く。その版が `mise.toml` の `min_version` と `MISE_MIN_VERSION` (N9) の値になる (§4.4)。
  - (a) `ci` → lock → `mise run ci-run` → `ci-gated` → `mise run deny ::: ci-rust` が、兄弟 (`tools-test` / `trip-wires` の stub) が走っている間に止まらず終わる (mise 自身の lock で待たない、[C16]。hang は外から時間の上限で見る)。
  - (b) 内側の leaf が exit 7 → 外側の `mise run ci` が非 0 で、log に `ERROR task failed` がある (`CLAUDE.md` Workflow の判定の式が効く)。
  - (c) `mise run ci-full` で `ELIDEX_CI_SCOPE=full` が `ci_scope.py` に届く ([C13] からの推論、§4.6) — FULL の行に理由が出る。同じ run で、`tools-test` の stub が自分の環境の `ELIDEX_CI_SCOPE` を marker に書き、届いたかを記録する (§4.6 の読みの確認。どちらでも判定は変えない)。
  - (d) 順と lock: sweep の stub (`ci-rust` の `run`) は、`ci-rust` の `depends` の stub 全部と `deny` の stub が終わった後にだけ始まる ([C17]・[C18])。`depends` の 1 つが非 0 なら始まらない ([C17])。`deny` が非 0 なら始まらない ([C14]: 失敗した task は run を止め、新しい task を始めない。`wait_for` ([C18]) は順だけを決め、`deny` の失敗で止まることは言わない)。`deny` が run に無い時 (`config` = false) は `depends` の後に始まる。sweep の stub が marker を書いて合図を待つ間、外の process の `LOCK_NB` が失敗する (lock の中)。
  - (e) wrapper の PID に SIGTERM → 内側の mise と task が終わってから lock が空く。**結果**: 両方の形で満たされた (新しい形 `t_sent=0.44 leaf_end=1.97 lock_free_after_signal=['2.04']` PASS、基準 `t_sent=0.20 leaf_end=1.73 lock_free_after_signal=['1.77']` PASS。§4.4 の「扱い」の結果)。
  - (e2) **Ctrl-C の形** (r1 の A2-MIN-1): `mise run ci` を自分の process group で起こし、cargo の leaf の stub が走っている間に、その process group 全体に SIGINT (`kill -INT -<pgid>`) → 記録: 各段 (wrapper・外側の mise・`ci_scope.py`・入れ子の mise・leaf) が SIGINT を直に受けた上で、`ci_lock.py` の `run` の送り直しと重なって 2 度受けても leaf が終わり、sweep の stub が始まらず、lock が leaf の終わりの後に空くこと。基準 (今の graph の形) でも同じ測定を取り、判定は (f) と同じ (§4.4 の「扱い」)。**結果**: leaf は終わり sweep は始まらなかったが、lock は両方の形で leaf の終わりの前に空いた (§4.4 の「扱い」の結果。基準と同じ窓で、§8.2 の R6)。
  - (e3) **group への SIGHUP** (J6 の re-check の MIN-1): (e2) と同じ形で、process group 全体に送る signal だけを SIGHUP (`kill -HUP -<pgid>`) にする。leaf の stub は SIGHUP を受けてから 1.5 s 後に終わる。記録と判定は (e2) と同じ。**結果**: 両方の形で leaf は終わり、sweep は始まらず、lock は leaf の終わりの後に空いた (新しい形 `t_sent=0.46 leaf_end=1.96 lock_free_after_signal=['2.05']` PASS、基準 `t_sent=0.15 leaf_end=1.69 lock_free_after_signal=['1.72']` PASS。§4.4 の「扱い」の結果)。SIGINT (e2) とは振る舞いが違う。
  - (f) **兄弟の赤** (§4.4): `tools-test` の stub が exit 1 する時、`ci-rust` の leaf の stub (SIGTERM を trap して marker を書き、2 秒後に終わりの marker を書く) が走っている。記録するもの: SIGTERM を受けた PID、`ci_scope.py` に届いたか、入れ子の mise と leaf が終わったか、leaf の終わりの marker と lock が空いた時刻の前後、sweep の stub が始まったか、外側の exit status と `ERROR task failed` の行。**基準**: 同じ測定を今の graph の形 (leaf が外側の mise の直接の子) でも取る。判定は §4.4 の「扱い」。測定の結果で J6 の文が変わる時 (例: 外側の mise が止めた task の終了を待たず、窓を residual として残す場合) は、この plan の §2 の J6 と J4 × J6 を直す同じ commit で umbrella §2 の J6 の行も直す (architect 構造 review r1 の注 4)。
  - (g) **docs だけの変更** (実物の判定と実物の mise、stub の task): scratch の repo に docs だけの commit を置いて `mise run ci` → `rust=false config=false`、skip の 2 行、gate された stub は 1 つも走らず、`tools-test` / `trip-wires` の stub は走り、exit 0。`crates/` の下だけの commit → `rust=true config=true` (PR-a の後は `crates/**` が両方に入る)。`deny.toml` だけの commit → `config` だけで、sweep の stub は始まらない。
- **E2 出力**: `ci-scope:` の行が `mise run ci` の log に読める形で出る (mise の prefix 付きでよい)。

**E3 の隔離 (実物の cargo の run。PM 1686)**: E1 / E2 の隔離を**使わない**。

- 走らせる場所はこの PR 自身の worktree。新しい clone を作らない。mise の state は普段のまま (隔離した `MISE_*` の下で走らせない — toolchain と tool の入れ直しになる)。`mise trust` を要る状態を作らない。
- **toolchain を動かさない** (2026-12-09 の incident: mise の shim 経由の cargo が rustup-init を走らせ、`~/.rustup` の stable を動かした。記録は `/Users/kazuaki/repos/send.sh/elidex-pm-trial/PORTFOLIO-2026-10-26.md:1284`)。その record は command も環境変数も残していないので、手段は 12-09 の lane への指示 (同 :1288「以後の測定 brief は RUSTUP_HOME の隔離と run 後の不変の確認を入れる」) に従い、PM 1688 が次の形に決めた:
  - `RUSTUP_HOME` を scratch に隔離して走らせる (toolchain の入れ直しに disk を使う — 下の線に照らす)。`RUSTUP_TOOLCHAIN` は cargo の前に unset する。cargo が shim を経由するか (`command -v cargo` と `mise which cargo` の解決先) も記録する。
  - **前後の記録と不変の確認**: run の前と後に、stable の rustc の版 (`~/.rustup/toolchains/stable-*/bin/rustc --version`) と `ls ~/.local/share/mise/installs/rust/` を取り、前後で同じことを確かめる。変わっていたら止めて PM に報告する。
- **disk**: run の前に `df -h` を記録する。この plan を書いた時点の空きは 69G (2026-12-10)。50G (PM 1620 の線) を下回っていたら走らせずに PM に伝える。
- 同時 2 process まで。review の fan-out や他の測定と並べない。

- **E3 (a)**: この PR の pre-push の `mise run ci` (`mise.toml` と `.github/` を触るので判定は `rust=true config=true`): 緑、`ci-scope:` の行、`ci-rust` の cargo の後の sweep、`tools-test` の verdict。この run は、`tasks.ci-run` の形を変えた PR が自分の final head で取る「driver を nextest と並べた 1 run」でもある (umbrella §6 の tools-test の行): `tools-test` の wall と最長の member の time 行を PR body に書く。この 1 run で R3 の回し直しを受ける (PM 1640 の J を上げた run は足さない、§10 の Q-b2 = PM 1688)。
- **E3 (c)**: 同じ worktree で `mise run ci-full`: FULL の行 (理由は `ELIDEX_CI_SCOPE=full`)、全部が走る。
- (draft 1 の E3 (b) — 新しい clone で docs だけの commit を足して `mise run ci` — は置かない。clone は `mise trust` と隔離した state を要り、上の条件と両立しない。docs だけの判定と skip の経路は E1 (g) が実物の判定と実物の mise で測り、実物の tree での観測は E5。§10 の Q-b1。)

- **E-py (3.9.6 での 1 run と、その record)**: この PR の worktree で `/usr/bin/python3 scripts/ci_scope.py --print` を 1 回 (`ci_lock.py` の時と同じ手動の確認。suite は pin の 3.15.2 でしか走らないため)。判定の行が出て何も起こさないこと。この run は `ci_scope.py` が import する `scripts/ci_paths.py` (`read_filters`・`outputs`) の 3.9 での実行時の確認を兼ねる — PR-a は 3.9 の文法だけを S10 で pin し、library と実行時の差はここに渡した (PR-a plan §5.3・§8 の R5)。**record**: run の日付・`"<version> <sys.executable>"`・argv と、run の時の 2 file の sha256 を `scripts/test_ci_scope.py` の `REAL_PY39_RUN` に書く (S11)。以後、どちらかの file を変える PR は S11 が赤にし、3.9.6 で走らせ直して record を置き換えるまで `tools` が赤 (1 回の手動の確認を、file が変わるたびに求める確認に替えた。r1 Step 4.5 MIN-N1)。**順序**: E-py は `ci_scope.py` と `ci_paths.py` の最終の形で走らせ、record の commit はその後。record の後にどちらかを直したら走らせ直す (PR-a plan §4.5 の G1 (b) の順序と同じ形)。
- **E5 着地後の観測** (driver が landing の報告に書く): 着地後の最初の docs だけの PR で GitHub の `check` が skip され、local の `ci-scope:` の行も `rust=false config=false` で、skip の 2 行と `trip-wires` / `tools-test` の verdict がある。最初の Rust の PR で両方 true。

## §6 文言の案

### 6.1 `CLAUDE.md` (user が plan-review の後に承認。PM 1684 (5)。両案をそのまま載せる)

- **(A) 推奨、2 行とも変える:**
  - :54 → `- **Push 前**: \`mise run ci\` (中身は \`mise.toml\` の \`[tasks.ci]\`。cargo 系の task は、\`origin/main\` との merge-base から作業ツリーまでの変更が \`ci.yml\` の Detect changes と同じ path filter のどれにも当たらないと判定できた時だけ skip され (判定できない時は走る)、\`trip-wires\` / \`tools-test\` は常に走る。全部を走らせるのは \`mise run ci-full\`)`
  - :65 → `mise run ci          # push 前必須 (cargo 系は ci.yml と同じ filter で絞る。全部は mise run ci-full)`
- **(B) 最小:** :54 は不変。:65 → `mise run ci          # CI (push 前必須、中身は [tasks.ci])`

この plan の task の名前は案と同じ (`ci-full`)。plan-review が名前を変えたら両案を合わせて直す。`CLAUDE.md` :97 (「CI」の節) は変えない: gate の正典は ci.yml のままで、列の置き場は ci.yml の `filters:` の行が指す。`CLAUDE.md` :58 の「`mise run ci` の pass/fail (`grep 'ERROR task failed'`)」も変えない (E1 (b) が確かめる)。

### 6.2 skill・README・CONTRIBUTING (push の go と一緒に PM へ)

| site | 置き換える文 |
|---|---|
| `.claude/skills/pre-push/SKILL.md:29` (Stage 2 の command の comment) | `mise run ci   # always: trip-wires + tools-test. Path-gated by the same filter as ci.yml's Detect changes (.github/ci-paths.yml): ci-rust (check-default + lint + test-all + doc + fixture-boundary, then the ci-sweep cleanup) and deny — CLAUDE.md "Push 前"` |
| `.claude/skills/pre-push/SKILL.md:31` | `` `mise run ci` takes a machine-wide exclusive lock itself and waits its turn, printing the holder (`/drive` §8). It prints `ci-scope:` lines saying which gated tasks run and why; a `ci-scope: skipping` line is not a failure. `mise run ci-full` runs every task whatever changed. Do not run `mise run ci-run`, `ci-gated` or `ci-rust` (the unlocked graph) directly. `` |
| `.claude/skills/drive/SKILL.md:176` (§8 の lock の行) | 行頭の太字「local の full CI は machine 全体で同時に 1 本」を「local の CI (`mise run ci` / `mise run ci-full`) は machine 全体で同時に 1 本」に替える (r1 の A5-IMP-4)。今の文の「`mise run ci-run` (lock 無しの graph) を直接打たない。」を「`mise run ci-run` / `ci-gated` / `ci-rust` (lock 無しの graph) を直接打たない。」に替え、末尾に足す: 「`mise run ci` は cargo 系の task を ci.yml と同じ path filter (`.github/ci-paths.yml`) で絞り、何を走らせ何を skip したかを `ci-scope:` の行に出す。全部を走らせる `mise run ci-full` も同じ lock を取る。」 |
| `.claude/skills/drive/codex.md:32` (この PR で偽になる 2 文と 1 句だけ。2 文は PM 1685、1 句は r1 の A5-IMP-4) | 「`mise run ci` (Claude lane の full run)」→「`mise run ci` (Claude lane の run)」。「受け付けるのは `[tasks.ci-run]` の task と `ci` だけ」→「受け付ける task の列は `ci-step` の許可表が正」。「ci-sweep は `[tasks.ci-run]` の `depends_post` にあり、1 task ずつ走らせる時も最後に走らせる (PM 1539)。他の task がすべて通った後にだけ走らせるのは、`mise run ci` での mise の挙動に合わせるため (`mise.toml` の `[tasks.ci-run]` のコメント)」→「ci-sweep は `mise run ci` では cargo の検査と `deny` が緑の後に走る (`mise.toml` の `[tasks.ci-rust]` のコメント)。1 task ずつ走らせる時も、他の task がすべて通った後にだけ最後に走らせる (PM 1539)」。残りは不変 (§8.1 の 4) |
| `README.md:86` | `mise run ci        # local CI, one run per machine at a time: trip-wires + tools-test always; the cargo tasks (check-default + lint + test-all + doc + fixture-boundary) when the change hits the path filter ci.yml uses (.github/ci-paths.yml), and deny only when it hits a path in that file's `config` list` と、次の行に `mise run ci-full   # the same, running every task whatever changed` |
| `CONTRIBUTING.md:16` (Getting Started の step 3、r1 の A5-IMP-4) | `3. Run \`mise run ci\` to verify everything works locally (it skips the Rust checks when nothing you changed is under \`.github/ci-paths.yml\`; \`mise run ci-full\` runs every check).` |
| `CONTRIBUTING.md:23`–`:26` (step 4) | `4. Ensure \`mise run ci\` passes. It always runs the layering trip-wires and the Python suites (these also run as their own ungated CI jobs, \`trip-wires\` and \`tools\`, so a drifted trip-wire allowlist or a failing suite reds the PR), and runs formatting, clippy, tests and docs when your change touches a path in \`.github/ci-paths.yml\`, and the license check (\`deny\`) only when it touches a path in that file's \`config\` list — the same filter CI uses. \`mise run ci-full\` runs everything.` |
| `.claude/skills/elidex-review/SKILL.md:35` (「The one non-obvious case」の段、r1 の A5-IMP-4) | 「`mise run ci` runs the cargo tasks, the trip-wires and the Python suites (`tools-test`), which check only what the gate code's own tests assert」→「`mise run ci` runs the trip-wires and the Python suites (`tools-test`), and the cargo tasks only when the change hits `.github/ci-paths.yml` (a `ci-scope:` line says which ran); these check only what the gate code's own tests assert」。段の結論 (skip できない、correctness/quality の stage が唯一の review) は不変 |
| `mise.toml:163` (`[tasks.ci]` の `description`、r1 の A5-IMP-4) | §4.4 の toml の `description` (「Run all CI checks locally」は偽になる) |
| `.claude/skills/external-converge/project.md:13`、`.claude/skills/external-review/project.md:17` (同じ文) | 文末に足す: 「cargo task が走るのは変更が `.github/ci-paths.yml` の filter に当たる時 (`ci-scope:` の行で分かる。review の修正が `crates/` に入っていれば走る)。」 |

## §7 PM 1671 の user の選択 (B) との関係

> この節は PM がそのまま user に見せられるように書いてある。PM の記録の文を引く時は「PM の記録の文」と書き、user が見た文・user の言葉と分ける。行番号は `/Users/kazuaki/repos/send.sh/elidex-pm-trial/PORTFOLIO-2026-10-26.md` のもの。**user に見せる前に**: 下の「時間の名前」の A・B・C は driver の測定値 (2026-12-10) で、§9 の 1 の確かめを通す。時間の数値はこの「時間の名前」の段にだけ書き、選択肢と推奨は名前 (A・B・C) だけで時間を言う。

**何を聞くか。** CI 高速化の「案 4」の 2 本目は、手元の `mise run ci` の中身を変えます。2026-12-09 に選んでいただいた B の本文と合わない点があるので、どう進めるかを選んでください。

**12-09 に選んでいただいた本文** (1269 行目、そのまま):

> B「手元はこれまでどおり、全ての組み合わせは GitHub の CI だけで走らせる。良い点: 手元の CI は速いまま、CI 高速化の方針に合う。悪い点: 組み合わせごとの失敗に push の後の CI で初めて気づく」

これは「feature の組み合わせごとの検査を手元でも全部走らせるか」という問いへの答えでした。記録にある「local は早い網、CI が gate」(1272 行目) は PM の記録の文 (決定の要約) で、選択肢の本文にあった言葉ではありません。

**12-06 に確かめていただいた順** (775・776 行目)。775 行目は、user の問い「mise run ci はまだ遅い、改善タスクは積んでいるか」に PM が答えた記録で、案 4 の項目は PM の記録の文で、そのまま「案 4 (scoped ci の path filter、CLAUDE.md の文言は user)」です。776 行目の user の言葉は「この進め方で良いです」で、続く「案 4 で CLAUDE.md の「Push 前: mise run ci」の文言を変える時は、その時に user に聞く。」は PM の記録の文です。

**2 本目で変わること。**

- Rust に関係しない変更 (文書、skill の文、Python の test だけ) の時、手元の `mise run ci` は Rust の検査 (format・clippy・test・doc・license と、2 本目で足す Fixture boundary の検査) と後始末 (build の成果物の掃除) を走らせなくなります。今は毎回全部走ります。
- 走らせるかどうかは、GitHub の CI が同じ検査を skip するかどうかと同じ表 (`.github/ci-paths.yml`) で決めます。手元は、自分の branch の表と、手元が最後に GitHub から取ってきた (`git fetch`) 時点の main の表の両方を見て、どちらかが「走らせる」と言えば走らせます。変更の一覧は、GitHub の PR が見る一覧を必ず含むように作ります (main を最後に取ってきたのがいつでも)。これには前提があり、手元が最後に取ってきた後に GitHub の main に merge commit が入っていないこと (main に入るのは squash merge だけ) と、main が書き換えられないことです。今の手順と 2026-04-02 以降の main はそのとおりですが、GitHub の設定は merge commit での merge も許しています。手元で前提が崩れているのが見えた時 (main と自分の branch の分かれ目が 1 つに決まらない時) は全部走らせます。main を自分の branch に取り込んだ場合: 手元が最後に取ってきた main が、取り込んだ main と同じか新しければ、取り込んだ main の変更は一覧に入らず、文書だけの branch なら Rust の検査は走りません。取ってきた main の方が古いと、その間の main の変更が一覧に入り、文書だけの branch でも Rust の検査が走ることがあります (多めに走る側で、`git fetch` すれば消えます)。だから、前提が成り立つ間は、GitHub の CI が Rust の検査を走らせる変更では手元も走らせます。その間の例外は 1 つで、最後に取ってきた後に main の表に足された行は手元に見えません (その場合は push の後の PR の CI が走らせます)。前提が崩れていて手元にそれが見えない場合 (main に merge commit が入り、手元の分かれ目は 1 つに見える場合) は、手元が Rust の検査を省き、push の後の PR の CI が走らせることがあり得ます。判定できない時は全部走らせます。
- 何を走らせ、何を省いたかは毎回 1 行ずつ表示します。全部走らせたい時は `mise run ci-full`。
- trip-wires と Python の suite は常に走ります。
- **分類の誤りに気づく時点が、push の前から merge の後に動きます。** どの file が Rust の検査に関係するかは表 (`.github/ci-paths.yml` と、関係しないとした file の一覧) が決めます。表に載っていない新しい file は、1 本目で入る検査が赤にします。一方、表の判断そのものが誤っていた場合 (例: 文書の置き場として外した `docs/` や `.claude/` の下に、実は Rust の build が読む file を置いた) は、今は push の前の手元の `mise run ci` が全部を走らせるので push の前に気づきます。2 本目の後は手元も GitHub の PR の CI もその検査を省くので、気づくのは merge の後の main の CI (main への push の run は常に全部を走らせます) になります。

**変わらないこと。**

- feature の組み合わせの検査は、これまでどおり GitHub の CI だけで走ります (B の中身そのもの)。
- Rust に関わる変更では、手元で走る検査は今と同じです。違いは 2 つだけで、Fixture boundary の検査が 1 つ増えることと、license の検査が、依存 (`Cargo.toml`・`Cargo.lock`)・license の検査の設定・`crates/` の下・toolchain・CI の設定に関わる変更の時だけ走ること (GitHub の CI と同じ表) です。
- merge を止めるのは GitHub の CI、という点は変わりません。
- 1 本目は手元の `mise run ci` を変えません。GitHub の側の表を 1 つの file に移し、表の抜けを検査するだけです。

**B の本文との関係。** 「手元はこれまでどおり」は、2 本目の後は文字どおりには成り立ちません。記録には読み方の違う先例が両側にあります。下の「保つもの / 覆すもの」は、推奨 (下の選択肢 1) を選んだ時のものです。

| 先例 (行) | PM の記録の文 (抜粋、そのまま) | 側 | 1 を選ぶと保つもの | 1 を選ぶと覆すもの |
|---|---|---|---|---|
| PM 1672 (12-09、1274〜1276 行目) | 「理由: user が PM 1671 で見た本文「手元はこれまでどおり」は、local の `mise run ci` を今の形で保つことを言っている。(b) は user が見ていない local の変更を足すので、その本文の範囲を越える。」(1276 行目) | 反対の側 (手元を変えるなら B の範囲の外) | 手元の検査の一部 (doc と check の手元だけの写し) を残すという 1672 の決定そのもの (Rust に関わる変更では今と同じく走る)。user が見ていない手元の変更を黙って足さないこと (いま聞いている) | 「手元はこれまでどおり = 今の形の `mise run ci` を保つ」という 1672 の読み。1 を選ぶと、Rust に関係しない変更では手元の形が変わる |
| PM 1684 (5) (12-10、1373 行目) | 「PM 1671 (user B「手元はこれまでどおり」) は M1 の feature の行についての選択で、案 4 (12-06 に user が順を確認) を覆さないが、聞く時に両方の本文を user に示す。」 | 賛成の側 (B は feature の行の話) | 全部 (B を feature の行の選択と読み、案 4 を進め、聞く時に両方の本文を示す) | 無し |
| PM 1686 (12-10、1378 行目) | 「§7 は PORTFOLIO-2026-10-26.md:1269 の B の本文を逐語で引き、先例を両側 (覆す側 PM 1672 :1276、保つ側 :776 の 12-06 の user の確認) 並べる (PM が読んで確かめた)。PR-b の CLAUDE.md と PM 1671 の問いは PR-b の plan が固まった後に user に聞く。」 | 賛成の側 (2 本目を予定に置いたまま、聞く時点と形を決めた。B の読みそのものは述べていない) | 全部 (2 本に分けたこと、2 本目の設計が固まった後に聞くこと) | 無し |
| 12-06 の記録 (776 行目、決定番号なし) | user の言葉「この進め方で良いです」。PM の記録の文「案 4 で CLAUDE.md の「Push 前: mise run ci」の文言を変える時は、その時に user に聞く。」 | 賛成の側 (案 4 を含む順を user が確かめた) | 全部 (案 4 を順どおり進め、文言を変えるいま聞く) | 無し |

**時間の名前。** 選択肢と推奨は、時間をここで決めた 3 つの名前だけで言います。

- **全部を走らせる時間 (A)**: 新しい worktree での最初の `mise run ci` の時間 (今の形 = 全部を走らせる形)。build の cache (target dir) は worktree ごとに在り、repo の手順は branch ごとに新しい worktree を作るので、branch の最初の run がこの時間になります。GitHub の main を取り込んだ直後の run は、main が変えた crate と、それに依存する crate を build し直すので、B から A の間のどこかになります (基盤の crate が変わっていれば A に近い)。main の取り込みの直後を測った値はありません。branch の中の小さな変更の直後なら B に近い (参考: 同じ日の 2 本、`/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/an4/full-ci-p521-cef266c2.log` が Cargo.toml のコメントだけを変えた直後で 319 s・compile 2 crate、`/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/an4/full-ci-p521-0f3832c8.log` が lock の 1 項目を戻した直後で 253 s・compile 3 crate)。値: **551 s** (`/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/an4/s7-timing-A.log`、head ce9553b8 = 案 4 の branch に main f771b4fc を取り込んだ commit、2026-12-10、EXIT=0、`ERROR task failed` 0 件、mise 2026.12.5、rustc 1.99.1、macOS。開始時の target dir は 183M でこの worktree では build が初めて、run の中の `Compiling` は 544 行 (重複を除いて 501 crate)。測る前に決めた条件「cache が main の変更の分だけ古い」ではなく、target 183M から走らせた値)
- **直前に走らせた後の時間 (B)**: A の run の直後に、何も変えずにもう 1 回走らせた `mise run ci` の時間 (cache が全部新しい状態)。値: **258 s** (`/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/an4/s7-timing-B.log`、同じ head・worktree・版、A の終わりの 1 s 後に開始、EXIT=0、`ERROR task failed` 0 件、compile 0 crate)
  - A と B を条件で分ける理由: 同じ形の `mise run ci` が、cache の状態によって 530 s・319 s・253 s と違った (2026-12-10、どれも EXIT=0。`/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/an4/` の `full-ci-timing-p521-7f0a4604.log` の最終行 `EXIT=0 elapsed=530s`、`full-ci-p521-cef266c2.log` の `elapsed=319s`、`full-ci-p521-0f3832c8.log` の `elapsed=253s`)。これまでの値 651.0 s (1270 行目、macOS、rustc 1.99.1) は commit 82253f8a で測ったもので、その時の `mise run ci` は `check` (clippy を workspace 全体に 1 回) も走らせていました (`git show 82253f8a:mise.toml` の `[tasks.ci]` の `depends` に `check` が在る)。2026-12-10 に入った #927 (6d0e8163) が `check` を外したので、今の形の時間ではありません。
  - Rust に関わる変更で絞った run は、A・B と同じ検査に Fixture boundary の検査を足したものです。その検査は単独で 0.9 s (`/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/tooling-review/inventory-2026-12-09.md` の 50 行目、macOS、636baede) なので、A・B で表します。
- **文書だけの時の時間 (C)**: 文書だけの変更で絞った run が走らせる 2 つ (Python の suite と trip-wires) を、同じ形で 1 本の run として走らせた時間 (`mise run trip-wires ::: tools-test`)。値: **88 s** (`/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/an4/s7-timing-C.log`、B の直後、同じ head・worktree・版、EXIT=0。log の中で Python の suite は `python-suites: wall 70.1`、trip-wires は `Finished in 88.52s` で、長い方の trip-wires が run の長さを決めた)。絞る仕組みそのもの (ci_scope.py の判定) の時間は入っていない (PR-b の実装の前なので測れない。git の呼び出し数本)。

**選択肢。** どれも、(a) Rust に影響する誤りに最初に気づく所、(b) 手元の CI の時間 (上の名前)、(c) 打つ command、の同じ 3 つで書きます。

1. **手元の `mise run ci` を絞り、`CLAUDE.md` にそのことを書く。** `CLAUDE.md` の 2 行を次に替えます:
   - 「Push 前」の行: `` - **Push 前**: `mise run ci` (中身は `mise.toml` の `[tasks.ci]`。cargo 系の task は、`origin/main` との merge-base から作業ツリーまでの変更が `ci.yml` の Detect changes と同じ path filter のどれにも当たらないと判定できた時だけ skip され (判定できない時は走る)、`trip-wires` / `tools-test` は常に走る。全部を走らせるのは `mise run ci-full`) ``
   - Commands の節の行: `mise run ci          # push 前必須 (cargo 系は ci.yml と同じ filter で絞る。全部は mise run ci-full)`
   - (a) 普通の Rust の誤り: push の前に手元で。分類の誤り (Rust の build が読む file を、関係しないと分類した場所に置いた): merge の後の main の CI で。
   - (b) 文書だけの変更: C。Rust に関わる変更: B から A の間 (直前に走らせた後の小さな変更なら B に近く、main を取り込んだ直後は main が変えた crate とそれに依存する crate の数による、新しい worktree の最初の run なら A)。
   - (c) `mise run ci`。全部を走らせたい時は `mise run ci-full`。
   - 良い点: 文書だけの変更の待ちが、B から A の間から C に縮む。`CLAUDE.md` を読む人に、手元の run が絞られることが見える。悪い点: 分類の誤りに気づくのが merge の後になる。
2. **手元の `mise run ci` を絞り、`CLAUDE.md` は 1 行だけ直す。** 「Push 前」の行は今のまま (`` - **Push 前**: `mise run ci` (中身は `mise.toml` の `[tasks.ci]`) ``) で、Commands の節の行だけを `mise run ci          # CI (push 前必須、中身は [tasks.ci])` に替えます (今の「全 CI」は偽になるため)。
   - (a) 普通の Rust の誤り: push の前に手元で。分類の誤り (Rust の build が読む file を、関係しないと分類した場所に置いた): merge の後の main の CI で。
   - (b) 文書だけの変更: C。Rust に関わる変更: B から A の間 (直前に走らせた後の小さな変更なら B に近く、main を取り込んだ直後は main が変えた crate とそれに依存する crate の数による、新しい worktree の最初の run なら A)。
   - (c) `mise run ci`。全部を走らせたい時は `mise run ci-full`。
   - 良い点: 文書だけの変更の待ちが、B から A の間から C に縮む。`CLAUDE.md` の変更が 1 行で済む。悪い点: 分類の誤りに気づくのが merge の後になる。「Push 前」の行からは手元の run が絞られることが読めず、「これまでどおり全部走る」と読んでいる人には変化が見えない (中身は `mise.toml` を辿れば分かる)。
3. **手元は今のまま (絞らない)。1 本目だけで止める。** `CLAUDE.md` は変えません。
   - (a) 普通の Rust の誤りも分類の誤りも、push の前に手元で (今と同じ)。
   - (b) どの変更でも B から A の間 (直前に走らせた後の小さな変更なら B に近く、main を取り込んだ直後は main が変えた crate とそれに依存する crate の数による、新しい worktree の最初の run なら A。今と同じ)。
   - (c) `mise run ci` (今と同じ)。
   - 良い点: B の本文「手元はこれまでどおり」を文字どおりに保つ。分類の誤りに push の前に気づく。悪い点: 文書だけの変更でも毎回、B から A の間を待つ。12-06 に確かめていただいた CI 高速化の順のうち、この段は速さを生まない (GitHub の側の表の抜けの検査だけが入る)。
4. **手元の `mise run ci` は全部を走らせたまま、絞る run を別の名前 (例 `mise run ci-fast`) で足す。** `CLAUDE.md` の文言の案はまだ作っていません (この選択肢を選ばれたら作ってお見せします)。
   - (a) `mise run ci` を使った時: 普通の Rust の誤りも分類の誤りも、push の前に手元で。`ci-fast` を使った時: 普通の Rust の誤りは push の前に手元で、分類の誤りは merge の後の main の CI で。
   - (b) `mise run ci`: どの変更でも B から A の間 (直前に走らせた後の小さな変更なら B に近く、main を取り込んだ直後は main が変えた crate とそれに依存する crate の数による、新しい worktree の最初の run なら A)。`ci-fast`: 文書だけの変更で C、Rust に関わる変更で B から A の間。
   - (c) 既定は `mise run ci`。速く済ませたい時は `mise run ci-fast` を選んで打つ。
   - 良い点: `mise run ci` の意味は今と同じで、B の本文を文字どおりに保つ。速さが要る時だけ選べる。悪い点: 速くなるのは誰かが `ci-fast` を選んだ時だけ。lane の push 前の手順が `mise run ci` と `ci-fast` のどちらを使うかを別に決める必要があり、手順が `ci-fast` を使うなら分類の誤りに気づくのは merge の後になる。今の設計 (既定が絞り、人が足せる上書きは「全部へ広げる」だけ) を逆向き (既定が全部、絞るのは名前で選ぶ) に書き直すので、設計の改訂と review が 1 回増える。

**driver の推奨: 1。** 理由と、それぞれが何に基づくか:

- **user の決定 (12-09、PM 1662、試行中。1133 行目)** — `CLAUDE.md` の設計原則ではありません: テスト・CI の道具の品質は「それが崩れた時に本体の不具合が見逃されるか」で段を分け、見逃しに直結する部分だけを本体と同じ厳密さで作る、という決定です。これに従い、「skip すると判定する条件」を厳密に作りました — 変更の一覧は GitHub の PR が見る一覧を必ず含み、判定できない時は全部を走らせ、表に無い新しい file は赤にします。それでも残るのは「表の判断の誤り」で、それは merge の後の main の CI が必ず全部を走らせて見つけます。手元の run は merge を止めるものではなく早い網なので、残りの部分 (起動の順・表示・文書) は簡素な形にしました。
- **user に確かめていただいた方針 (12-06、776 行目の「この進め方で良いです」)** — 設計の原則ではなく、確かめていただいた進め方です: その順は案 4 を CI の速度改善の 1 段として置いています。文書だけの変更で B から A の間を C に縮めるのがその段の中身で、3 と、既定のまま使う 4 はそれを生みません。
- **driver の判断 (どの原則・決定にも拠らない)** — 1 と 2 の比較: 差は `CLAUDE.md` の文言だけです。1 は「手元はこれまでどおり」と読んでいる人に変化を見せるので 1 を推します。
- **`CLAUDE.md` の設計原則が選ぶもの・退けるもの** (原則ごとに 1 行):
  - *One issue, one way* (「その種の処理は単一の正準形に一括収束 (full unification) させる」、共存は「決定 tax を消さず移すだけ」): 4 を退ける — push の前に打つ入口が `mise run ci` と `ci-fast` の 2 つ並び、lane の手順ごとに「どちらを使うか」の判断が残る。1・2・3 は push の前の入口が `mise run ci` の 1 つ (`ci-full` は全部へ広げる上書きで、使う場面が「疑う時」に決まっている)。
  - *Supported-surface testing* (「core supported surface の新規失敗は原則 block」): どれも選ばない — merge を止める GitHub の CI はどの選択肢でも同じ。
  - engine の設計を決める原則 (至上命題・*ECS-native first*・*Layering mandate* 等): 手元の CI の道具には効かない (PM 1662 の user の言葉「CLAUDE.md 等で再三強調してることは elidex 本体のこと」)。

## §8 Rollout・Residuals・slot

### 8.1 Rollout

1. barrier は要らない: lock (`LOCK_PATH`、`ci.run`) は不変で、lock を持つ base 同士は、古い `ci` と新しい `ci` が同じ lock で排他される。この PR より古い base の worktree は今までどおり全部を走らせる (superset)。
2. **lock より古い base の worktree** (ci-lock #927 を取り込んでいない) は、今も lock 無しで走る。これは lock の plan の R5 (`docs/plans/2026-12-local-ci-exclusive-lock.md` §8) で、全 lane が main を取り込んだ時に終わる。この PR は増やしも減らしもしない。受け側は slot `#11-local-ci-unlocked-cargo-sweep-race` (台帳に登録済み、PM 1682 Q2。#927 の landing で登録、`/Users/kazuaki/repos/send.sh/elidex-pm-trial/PORTFOLIO-2026-10-26.md:1364`)。
3. 各 lane は通常の流れで `origin/main` を取り込む。取り込んだ後の最初の `mise run ci` で `ci-scope:` の行を見る。着地の報告に E5 の観測を入れる。
4. **Codex lane (PM 1638 で停止中)**: `~/.codex/bin/ci-step` (global、この program は触らない、PM 1685 Q2) の許可表は今「`ci` + `[tasks.ci-run]` の task + `ci-sweep`」。この PR の後、`ci-run` の task は `ci-gated` / `trip-wires` / `tools-test` になり、`fixture-boundary` が増える。Codex lane の再開の時に、PM が「lane ごとに `ci` を 1 本」か「`ci-step` の更新 (global、user の再承認)」かを決める。`.claude/skills/drive/codex.md:32` は §6.2 のとおり、どちらの場合も偽にならない文に直す。
5. 互換の shim は置かない (`depends_post` の sweep と `ci-rust` の sweep の併存をしない)。

### 8.2 Residuals と slot

どれも範囲の明示で、新しい slot は開かない (umbrella §8)。

- **R4 diff に出ない local の状態**: ignore 済みの `.cargo/config.toml` (`.gitignore`)、toolchain の入れ替え、環境変数は変更集合に入らない。疑う時は `mise run ci-full`。受け側: GitHub の CI (clean な checkout で走る)。**Re-eval-date を持たない理由**: 欠陥の待ち行列ではなく変更集合の定義域の境界で、閉じるには「tracked でない状態を読む」別の設計が要る。毎 run の GitHub の CI が受けるので、時間で状態が変わらない。
- **R5 判定の後の変更**: 判定は `ci-gated` の開始時の 1 回。run の途中で tree を変えても追わない (今の `ci` も途中の変更を保証しない)。受け側: 次の run。**Re-eval-date を持たない理由**: R4 と同じく定義域の境界で、次の run が毎回受ける。
- **R6 process group 全体への SIGINT で lock の後に残る cargo の leaf (SIGHUP・wrapper への SIGTERM では残らない)** (§4.4): 条件は E1 で閉じた (mise 2026.12.5、2026-12-10、記録は §4.4 の「扱い」の結果と `/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/an4/prb-e1/`)。測った場合ごとの結果:
  - 兄弟の赤 (E1 (f)): 窓は無い。両方の形で lock は leaf の終わりの後に空いた (新しい形 `leaf_end=3.15 lock_free=['3.20']`、基準 `leaf_end=3.16 lock_free=['3.20']`)。
  - wrapper の PID への SIGTERM (E1 (e)): 窓は無い (新しい形 `t_sent=0.44 leaf_end=1.97 lock_free_after_signal=['2.04']`、基準 `t_sent=0.20 leaf_end=1.73 lock_free_after_signal=['1.77']`)。
  - process group 全体への SIGHUP (E1 (e3)): 窓は無い。外側の mise は leaf の終わりを待ってから終わった (新しい形 `t_sent=0.46 leaf_end=1.96 lock_free_after_signal=['2.05']`、基準 `t_sent=0.15 leaf_end=1.69 lock_free_after_signal=['1.72']`、どちらも leaf の親は 1 にならなかった)。
  - process group 全体への SIGINT (E1 (e2)、端末の Ctrl-C の形): 窓が在る。wrapper と外側の mise は SIGINT の 0.02 s 後の poll までに終わって lock が空き、SIGTERM の後の終わりに 1.5 s かかる leaf の stub は親を失って lock の後まで残った (新しい形 `t_sent=0.47 leaf_end=1.99 lock_free_after_signal=['0.49']`、基準 `t_sent=0.24 leaf_end=1.75 lock_free_after_signal=['0.26']`、どちらも leaf の親は 1)。
  - どの場合も sweep は始まらなかった (`sweep_started=False`)。窓は基準と同じで、この PR は広げも狭めもしない。lock の後に残った leaf と重なり得るのは別の session の run (その cargo と sweep) で、それは slot の R1 と同じ種類の重なり。J6 の文はこの例外を名指し、保証を測った場合に限る形に直した (§2)。測っていない場合 (leaf 自身の赤で別の cargo の task が走っている時、他の signal) は保証の外。wrapper への SIGKILL は定義上すべてを孤児にする (wrapper の死で lock が空き、子は走り続ける) — 測るまでもなく窓が在る。
  - **構造の直し方 (この PR の外)**: §0 が lock の機構を凍結している (「`ci` の `run` 文字列と lock の機構は変えない」、§1 の Non-goals の「lock の機構の変更」) ので、どちらもこの PR では取らない。(i) `ci_lock.py` が lock を放す前に自分の process group が空になるまで待つ — SIGINT の窓を閉じる見込み (未測定) だが、`ci_lock.py` の `run` の終わり方を変える (lock の機構の変更)。wrapper への SIGKILL は閉じない。(ii) lock の fd を子孫に継がせ、最後の子孫が終わるまで flock が残る形 — SIGKILL の場合も閉じるが、fd を継いだ daemon (例: sccache の server) が lock を永久に持つ危険がある。どちらを取るかは受け側が決める。
  - 受け側: slot `#11-local-ci-unlocked-cargo-sweep-race` (台帳に登録済み)。driver が landing の報告で、R1 の隣の事実 (上の測定値) と構造の直し方 (i)・(ii) を PM に渡す。**Trigger**: `mise.toml` の `min_version` を上げる時、または使う mise を上げる時 — §4.4 の「測り直しの trigger」のとおり E1 の (d)・(e)・(e2)・(e3)・(f) をその版で測り直し、(e2) の窓が消えたか・(e3) や (e) に窓が出たかを見る。slot 自身の trigger が先に発火すれば、そちらが受ける。**Re-eval-date**: 2027-01-15 (同 slot の値。slot の見るもの = 着地後の lock の外の重なりの件数に、この窓で起きた件を数える)。
- **R7 `scripts/ci-sweep.sh` だけを変える PR** (r1 の A2-MIN-2): `scripts/ci-sweep.sh` は filter に入れない (§4.7、`LOCAL_GATED_NOT_INPUT`) ので、その file だけを変える PR は local で `rust=false` (sweep を走らせない) で、GitHub には sweep の step が無い。どちらもその PR で sweep を動かさない。受け側: 着地の後の最初の local の `rust=true` の run が sweep を走らせ、失敗は `ci-rust` の赤 (sweep の行) として見える。tier (2) — sweep は cargo の結果を変えない後始末で、filter に移すと GitHub の `check` が何も検査しないまま走る (§2 の J3 × J6)。**Re-eval-date を持たない理由**: 次の `rust=true` の run が毎回受ける。
- **R8 最後の fetch の後に main が filter に足した entry** (r1 の A2-IMP-2): local は作業ツリーと `refs/remotes/origin/main` の 2 つの版の OR で判定する (§4.2) が、GitHub の main が local の最後の fetch の後に filter に entry を足していれば、その entry だけは local に見えない。変更集合の側は fetch の新しさに依らない (§4.2 の論証) ので、fetch に依る残りはこれだけ。base の古さと同じ類。受け側: その PR 自身の GitHub の CI (merge ref の filter を読む)。**Re-eval-date を持たない理由**: PR ごとに GitHub の CI が受け、fetch すれば消える。
- **slot `#11-local-ci-unlocked-cargo-sweep-race`** (ci-lock の plan が定めた。台帳に登録済み — `project_open-defer-slots.md` の行、PM 1682 Q2): R1 の「lock の外の入口」の列に `ci-gated` / `ci-rust` の直打ちが加わる (driver が landing の報告で PM に伝える)。着地の時、pmo がその行の comment の pointer を、移した先 (`mise.toml` の `[tasks.ci-rust]` の comment) に行番号なしで直す (r1 の A5-MIN-1)。sweep は `rust` が true で緑の run だけになるので、重なる機会は減る方向。

- **R9 main に merge commit が入った時** (§4.2 の前提 (P1) の前半の外。r1 Step 4.5 の R-IMP-2、round 2 の N-MIN-7 で前提を「`L..G` に merge commit が無い」に絞った): 変更集合の superset の論証は、local の `origin/main` (`L`) から GitHub の main (`G`) までに merge commit が無いことに立つ (後半の「merge-base が 1 つ」は local が毎回確かめる、行 6b)。手順は squash merge で、origin/main の最後の merge commit は a3d4904c (2026-04-02) だが、`main-protection` ruleset は merge commit での merge も許す (§4.2 の前提の項)。merge commit が `L..G` に入り、ある branch がその merge の 2 つ目の親の側の commit を先に取り込んでいた時、GitHub の `T` が local の `B` の子孫でなくなり得て、辺の条件が GitHub の一覧の辺を落とし得る。local に見えるのは、その merge を含む main を fetch した後に `L` と HEAD の merge-base が 2 つ以上になる場合だけで、その時は行 6b で full。受け側: その PR 自身の GitHub の CI (gate)。**Trigger**: main に merge commit が入ったこと (`git rev-list --merges --count a3d4904c..origin/main` が 0 でない。a3d4904c より新しい `L` の `L..G` を覆う)。**Re-eval-date を持たない理由**: 手順が変わらない限り起きない形で、起きた時は trigger が見える。

- **R10 P5 は Python の member が始める `mise run` を見ない** (pre-push の `/code-review` の D、§11 の 5 つ目の表): P5 (§4.7) は shell の text では `cargo`・`cargo-<sub>`・`$CARGO`・`CARGO_TARGET_DIR`・`target/`・`mise run` を捕まえるが、Python の text の読み (`scripts/test_ci_scope_graph.py` の `p5_python_hits`、cargo の呼び出しや `target` の dir に見える文字列の定数) は `mise run` を見ないので、`tools-test` の Python の member が subprocess 経由で `mise run` を始めることは捕まえない (live の `scripts/test_ci_scope.py:699`・`:703`・`:707` は mocked runner の期待値で、実際の起動との見分けは subprocess 呼び出しの AST 読みを要する)。受け側: `mise run` を始める Python の member を `tools-test` に足す PR の review (J6 の「ungated の task は cargo を呼ばない」への要求を、その PR の review が見る)。**Trigger**: `tools-test` の Python の member (`:(glob)**/test_*.py`、`UNGATED_MEMBERS` の pathspec) のうち、source に `subprocess` と `mise` の両方を含むものが増えるか変わる PR。機械的に見る式: `git grep -l --all-match -w -e subprocess -e mise -- ':(glob)**/test_*.py'` (e0f45543 で 5 件: `scripts/test_ci_paths_complement.py`・`scripts/test_ci_scope.py`・`scripts/test_ci_scope_graph.py`・`scripts/test_python_pin.py`・`scripts/test_tracked_tool_config.py`。対照: 同じ pathspec で `subprocess` だけは 11 件、`mise` だけは 8 件)。PR の後の出力に新しい path が在るか、出力の path を PR が変えていれば発火し、その PR の review がその member が `mise run` を実際に起こすかを読む。P5 を AST 読みに広げれば P5 自身が受け、この残余は消える。**Re-eval-date を持たない理由**: 今の member にその形は無く (`scripts/test_ci_scope.py` の 3 箇所は期待値)、時間では状態が変わらない。起きるのは member を足すか変える PR の時だけで、上の式がその PR を拾う。
- **R11 `scripts/doc-changed.sh` が `ci_scope.py` の変更集合を読まない** (pre-push の `/code-review` の pre_existing、§11 の 6 つ目の表の F7): `doc` の member は `git status --porcelain` だけで crate を選ぶので、commit 済みの変更だけの clean な tree では workspace 全体の `cargo doc` に倒れ、`ci_scope.py` の変更集合と「変わった」の定義が 2 つ並ぶ。この PR の境界の外。受け側: slot `#11-doc-changed-uses-ci-scope-change-set` (owner CI/tools、umbrella §8 に置く、PM 1692)。**Re-eval-date**: 2026-12-20 (PM 1692)。

(R1〜R3 は PR-a plan §8 の番号。この plan は続きの番号を使う。)

## §9 Exit criterion

1. user の確認 (§7) が PM 経由で返っていて、`CLAUDE.md` の文言がその答えのとおり。§7 を user に見せる前に (PM への引き渡しの時に driver が): §7 の「時間の名前」の A・B・C を測定値と出所で置き換え (2026-12-10 に済: #929 の着地の後、A = cache の無い worktree での最初の `mise run ci`、B = その直後の繰り返し、C = 文書だけの run の 2 つの task。測る前の A の条件「main の変更の分だけ古い」は満たせず、測った条件を A の段に書いた)、`awk '/^## §7 /{f=1} /^## §8 /{f=0} f' docs/plans/2026-12-scoped-local-ci-pr-b-local-scope.md | grep -c '未測定'` が `0` を出す (置き換え忘れの貼り付けを止める。r1 Step 4.5 round 2 の N-IMP-1)。
2. E1 の (a)〜(g) が通り、(e2) が §4.4 の「扱い」で基準と同じ窓と判定された記録 (PR body、先頭に `mise --version`)。(e)・(e2)・(e3)・(f) は基準との比較付き。
3. `tools` job と local の `tools-test` が緑: S4〜S7・S8b・S9・S11・S12、P3 (a) (形の赤を含む)、共有の loader と閉包、P5、N7 / N8 / N9 と、PR-a の control 全部。
4. E3 (a)・(c) が緑で、前後の記録 (stable の rustc の版と `ls ~/.local/share/mise/installs/rust/` が前後で同じこと、`df -h`、`RUSTUP_HOME` の隔離先) が PR body にある。E-py の 1 run と、それを書いた `REAL_PY39_RUN` (S11 が live で緑 = record の sha256 が最終 head の 2 file と一致)。
5. source の mutant がすべて赤になった記録。
6. `mise.toml` に `depends_post` が無い。`[tasks.ci]` の `run` が不変。`min_version` が E1 を測った版で、`[tasks.ci-rust]` の comment に release ごとの変化の警告と測り直しの trigger がある。
7. §6.2 の site がすべて置き換わっている (文言は push の go の時に PM が承認)。
8. PR body に、`rust` の filter に `scripts/doc-changed.sh` を足したこと (GitHub の filter の変更)、Timeout の再導出、E3 (a) の `tools-test` の時間。
9. landing の報告: E5、slot の R1 に足す入口、`ci-step` の許可表が実態とずれたこと。

## §10 PM への問い

- **Q-b1 docs だけの変更の実物の run を、着地の前に測らないこと — 決定済み (PM 1688、2026-12-10): 推奨のとおり、E1 (g) と E5 で受ける。** 以下は決定前の問いの記録。 draft 1 の E3 (b) は新しい clone で測る形だった。PM 1686 の E3 の条件 (clone を作らない・隔離した `MISE_*` の下で走らせない・`mise trust` を要らない) の下では、この PR の worktree で「変更集合が docs だけ」の状態を作れない (この PR の diff 自体が `mise.toml` を含む)。代わりに E1 (g) (実物の判定と実物の mise、task だけ stub) と E5 (着地後の最初の docs だけの PR) で受ける。lens: *Supported-surface testing* → 判定と起動は S4〜S6 と E1 (g) が覆い、覆われないのは「実物の `tools-test` と並んだ skip の run」だけ / PM 1686 の条件 → clone を作らない / tier → 起動の順と出力は (2)。割れなし。**推奨: この形で進める。** 着地後の最初の docs だけの run が赤なら `mise run ci-full` が逃げ道で、driver が直す。
- **Q-b2 tools-test の umbrella が求める「R3 の回し直し」を、既定の J の pre-push の run で受けること — 決定済み (PM 1688、2026-12-10): 推奨のとおり、E3 (a) の 1 run で受ける。PM 1640 と同じ条件の run は足さない。** 以下は決定前の問いの記録。 `docs/plans/2026-12-tools-test-parallel-members-umbrella.md` §6 は「案 4 が `tasks.ci` の形を変えるなら、その PR が自分の final head で R3 を回し直す」と書く。R3 は `PYSUITES_JOBS` を CPU 数に上げて nextest と並べる測定で、PM 1640 が 1 回だけ許したもの。この PR は `tools-test` と同時に走るものの集合も J も変えない (cargo の側が入れ子の `mise run` の下に移るだけ)。lens: 測定の作法 (`~/.claude/CLAUDE.md` の並列度の上限、PM 1640) → J を上げた run を足さない / *Supported-surface testing* → 形を変えた PR が自分の head で 1 run 取る、は E3 (a) が満たす。割れるのは「R3」を字義どおり (J = CPU 数) に読むかどうか。**推奨: E3 (a) (既定の J、nextest と同時) の 1 run で受ける。** 字義どおりに読むなら、PM 1640 と同じ条件 (他の測定・review と並べない、1 回) で R3 を 1 run 足す。

## §11 plan-review r1 と Step 4.5 の処分の行き先

記録: `/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/an4/prb-planreview-r1.md` (head e07a0c4f)。処分は driver が決めたもの (全 lens 一致、PM への問いなし)。

| 指摘 | 行き先 |
|---|---|
| A2-IMP-1 (古い base で 2 点の diff が path を落とす) | §4.2 の集合 1 を `--diff-merges=separate` の commit ごとの和に置き換え、superset の論証。§3 の git-log の行、§3.1 の 2 つ目の表 (C1〜C4)、S4 の 4 状態と 4 つの mutant、§2 の J2・J2 × J5。umbrella §0.5 の [C19] |
| A2-IMP-2 (filter の版の食い違い) | §4.2 の「判定に使う filter の版」、§4.3 の行 3a、§3 の git-cat-file の行、§3.2、S5 の 3a・S12、§2 の J1 × J2・J1 × J5、§8.2 の R8。umbrella §2 の J2 |
| A2-MIN-1 (SIGINT を process group に) | §5.3 の E1 (e2)、§9 の 2 |
| A2-MIN-2 (`ci-sweep.sh` だけの PR) | §8.2 の R7、§2 の J3 × J6 |
| A3-MIN-1 (mise の版) | §4.4 の `min_version` と警告の移し先、§4.8 と N9、§3 の min_version の行、§2 の J6 × J7、E1 の先頭、§9 の 6。umbrella §0.5 の [C20]。`min_version` の key は `jdx/mise` の tag `v2026.12.5` の `docs/configuration.md` に在る (`gh api` で読んだ) |
| A3-MIN-2 (Re-eval-date) | §8.2 の R4〜R6 (R6 に trigger と日付、R4・R5 に日付を持たない理由) |
| A3-MIN-3 (P3 (a) の形) | §4.7 の共有の閉包の関数の形の赤、§5.1 の P3 (a) の形の赤、§3 の mise `run` の型の行、§2 の J1 × J3。umbrella §0.5 の [C21] |
| A4-MIN-1 (兄弟は中断) | §4.3 の行 3、§2 の J4 × J5 |
| A4-MIN-2 (§4.6 は推論) | §4.6 の冒頭、E1 (c) |
| A4-MIN-3 (shallow) | §4.2 の前提の確認、§4.3 の行 6a、§3.1 の shallow の項 (depth 1 / 2 / 3 を測った)、S5 の 6a。umbrella §0.5 の [C11] |
| A4-MIN-4 (git §EXIT の cite) | §3 の git-rev-parse の行 (rev-parse の `--quiet` は文書、merge-base の exit は measured)。umbrella §0.5 の [C11] |
| A4-MIN-5 (`deny` の失敗は [C14]) | E1 (d) |
| A1-MIN-1 (`TOOLS_TEST_RUN`) | draft 5 は §4.7 の P5 で `scripts/python_suites_readers.py:537` を import した。Step 4.5 が over-corrected と判定 (R-IMP-1: P6 の閉包が赤にする) し、draft 6 で `run` からの導出に替えた (下の表) |
| A1-MIN-2 (loader の共有) | §4.7 の共有の loader と閉包の関数、§5.1 の行、§3 の mise `run` の型の行 (loader の (iv))、§2 の J3 × J6。`mise_problems` を 3 つ目として残す理由は §4.7 |
| A5-IMP-1 (先例の表) | §7 の表 (4 行、推奨を選んだ時に保つもの / 覆すもの) |
| A5-IMP-2 (偽の文) | §7 の「変わること」・「変わらないこと」、§4.2 の「base の古さで残るもの」(fetch に依るのは filter の版だけ、と限定) |
| A5-IMP-3 (選択肢) | §7 の選択肢 4 つ (同じ 3 つの単位、測った時間と出所)、推奨は別の段 |
| A5-IMP-4 (文の site) | §6.2 の 4 行 (`.claude/skills/elidex-review/SKILL.md:35`、`CONTRIBUTING.md:16`、`mise.toml:163` の description、`.claude/skills/drive/SKILL.md:176` の太字、`.claude/skills/drive/codex.md:32` の 1 句)、§4.1、§4.4。umbrella §4 の最後の行 |
| A5-MIN-1 (slot は登録済み) | §8.1 の 2、§8.2 の slot の項。umbrella §8 |
| A5-MIN-2 (:775 の逐語) | §7 の「12-06 に確かめていただいた順」 |
| A5-MIN-3 (「PR-a で入る検査」) | §7 の「変わること」(user 向けの文では「1 本目で入る検査」) |
| PM の追加の制約 (選択肢の形、2026-12-10) | §7: 選択肢に内部の label を書かない、(a) 気づく所・(b) 時間・(c) 打つ command の同じ単位、推奨は別の段で原則ごとの理由、B の逐語と両側の先例 |

**処分の当て方で 1 点だけ字面と違うもの**: A2-IMP-2 の処分は「どちらかの版が読めなければ full」。作業ツリーの版が読めない・文法外の時は、draft 4 からの行 3 (赤) のままにした — 決定済みの J5 の「tree の欠陥は赤」(umbrella §2) で、赤は skip ではなく cargo も走らせない。`origin/main` の版が読めない時だけ full (行 3a)。

**Step 4.5 (e07a0c4f..fef9465a) の行き先 (draft 6)**: 同じ記録の「Step 4.5 (e07a0c4f..fef9465a)」の節。r1 の処分 21 件は closed 18 / partial 2 (A5-IMP-2・A5-IMP-3) / over-corrected 1 (A1-MIN-1)。新規 IMP 3 / MIN 6 の処分は driver が決めたもの (全 lens 一致)。partial の 2 件は R-IMP-2 (§7 の論証の前提と main を取り込んだ branch の文) と R-IMP-3 (§7 の時間の出所) で閉じる。

| 指摘 | 行き先 |
|---|---|
| R-IMP-1 (P5 の `TOOLS_TEST_RUN` の import が P6 の閉包で赤) | §4.7 の P5 (入口を `run` から `bash <tracked path>` として導出、literal も import も無し。表は `UNGATED_MEMBERS` (task → pathspec) に)、§5.1 の P5 (形の赤 3 つ、導出の既知の hit、mutant 3・4、P6 の control)、§3 の mise `run` の型の行、§2 の J4 × J6、§11 の A1-MIN-1 の行 |
| R-IMP-2 (`--diff-merges=separate` が main を取り込んだ branch で広げすぎる) | §4.2 の集合 1 (辺の条件 `merge-base --is-ancestor <B> <P>`、`--all` が 2 つ以上なら full)、superset の論証 (前提 (P1) 一直線・squash だけ と (P2)、観測と ruleset)、§3.1 の 2 つ目の表 (C1〜C7 を scratch `rr46` で測り直し、辺の条件の列と mutant の列)、§3 の git-log と git-merge-base の行、§4.3 の行 6b、§5.1 の S4 (C5・C6 と 2 つの mutant) と S5 (6b と mutant)、§2 の J2・J2 × J5、§7 の「変わること」の 2 つ目の項、§8.2 の R9。umbrella §0.5 の [C11]・[C19] と §2 の J2 |
| R-IMP-3 (651.0 s は `check` を含む graph の値) | §7 の時間の出所 (651.0 s を 82253f8a の値と明記し出所を書いた。今の形の時間は未測定の置き場所 — 2026-12-10 の試みは `cargo deny` の新しい advisory で 16 s で止まり無効、log を名指した)。選択肢と推奨の 651 s を置き場所への参照に替えた |
| R-MIN-1 (選択肢の見出しの内部参照) | §7 の選択肢 1・2 に `CLAUDE.md` の文を埋めた。3 は「変えない」、4 は「案はまだ無い」を書いた |
| R-MIN-2 (`run` も `file` も無い集約の task) | §4.7 の閉包の関数の「明示に通す形」、§5.1 の P3 (a) (live の `lint` の緑、集約の下の合成の赤、mutant 2 つ)、§3 の mise `run` の型の行の (v)、§2 の J1 × J3 |
| R-MIN-3 (作業ツリーの版の key の過不足は赤) | §4.3 の行 3・3a、§4.2 の filter の版の項、§5.1 の S5 (3 の key と mutant)、§2 の J1 × J5 |
| R-MIN-4 (reader の入口を今決める) | PR-a plan (draft 7) の §2 の J1 × J2・§3 の python §open の行・§4.1・§4.2・§5.1 の S1 と §11。この plan は §4.1 (条件付きの設計を消し、`ci_paths.py` を触らない)、§4.2 の filter の版の項、§2 の J1 × J2。umbrella §2 の前提 2 |
| R-MIN-5 (CI 高速化の優先は user の確かめた方針) | §7 の推奨の 2 つ目の理由に「user に確かめていただいた方針 (12-06、776 行目)」と書き、設計の原則と分けた |
| R-MIN-6 (`--no-show-signature`) | §4.2 の集合 1、§3 の署名の行、§3.1 の署名の測定、§5.1 の S4 (署名の状態と mutant) |

**Step 4.5 round 2 (fef9465a..59d34dfd) の行き先 (draft 7)**: 同じ記録の「Step 4.5 round 2」の節。前の round の 9 件は closed 8 / partial 1 (R-IMP-3、N-IMP-1 で閉じる)。新規 IMP 1 / MIN 11 の処分は driver が決めたもの (全部適用、N-MIN-11 は簡単な形を採る — *One issue, one way*: process 1 本、exit の分岐なし)。

| 指摘 | 行き先 |
|---|---|
| N-IMP-1 (§7 の時間の置き場所が 1 つで、6 つの文がそれに依る。測る条件が無い) | §7 の「時間の名前」(A・B は【未測定】の置き場所 1 つずつ、測る条件付き。C は 3 本の log の Python の suite の wall の行と trip-wires の行の順、inventory の値、出所付き。651.0 s と 530 / 319 / 253 s は A・B の定義の段だけに)、選択肢と推奨は名前だけで時間を言う。§9 の 1 (A・B の置き換えと、§7 の中の `未測定` の数が 0 であることを user に見せる前に確かめる) |
| N-MIN-1 (「例外は 1 つ」は前提が崩れると偽) | §7 の「変わること」の 2 つ目の項 (「前提が成り立つ間は」と、前提が崩れて手元に見えない場合の 1 文) |
| N-MIN-2 (`CLAUDE.md` の (A) の「時だけ走り」は fail-safe の行で偽、§7 の cargo の検査の列に fmt と fixture-boundary が無い) | §6.1 の (A) と §7 の選択肢 1 の文 (「当たらないと判定できた時だけ skip され (判定できない時は走る)」)、§7 の「変わること」の 1 つ目の項 (format と Fixture boundary を足した) |
| N-MIN-3 (PM 1662 は user の試行の決定、理由 3 に根拠が無い、原則の lens が無い) | §7 の推奨 (user の決定 PM 1662 (1133 行目)・user が確かめた方針・driver の判断・`CLAUDE.md` の原則の lens 3 行に分けた。*One issue, one way* が 4 を退ける) |
| N-MIN-4 (選択肢が互いを参照する) | §7 の選択肢 1〜4 (各々が (a)〜(c) と良い点・悪い点を自分で書く) |
| N-MIN-5 (§2 の J2 の「base の子孫の側だけ」) | §2 の J2 (「親が base か base の子孫である辺だけ」)、§4.2 の集合 1 の形の経緯 |
| N-MIN-6 (余分は `L` が古い時だけ、は言い過ぎ。C7 の列の名前) | §3.1 の 2 つ目の表 (最後の列を「git の 3 点の diff (git が base を 1 つ選ぶ)」に、C8 `in-branch-revert` の行を足した — 測った: `rr46/c8.sh`)、その下の結論 (余分は 2 種類)、§3 の git-log の行、§5.1 の S4 (C8 を足した) |
| N-MIN-7 ((P1) は「`L..G` に merge commit が無く、`B` が 1 つ」) | §4.2 の superset の論証 (前提と 1 の論証を書き直し、a3d4904c より前の merge の副条件を消した)、§4.3 の行 6b、§2 の J2、§8.2 の R9。umbrella §2 の J2 |
| N-MIN-8 (PR-a の S1 の mutant 2) | PR-a plan (draft 8) の §5.1 の S1 と §11 |
| N-MIN-9 (blob は bytes で受けて `.decode("utf-8")`、CRLF の blob の fixture) | §4.2 の filter の版の項、§3.2、§3.1 の filter の 2 つ目の版 (`text=True` が CRLF を LF に変えることを 3.15.2 と 3.9.6 で測った)、§5.1 の S5 の 3a (CRLF の版と `text=True` の mutant) |
| N-MIN-10 (署名の mutant の仕組み) | §3.1 の署名の項 (rev-list は署名の行を出さない、混ざった行は `C` = `No`・親 = `signature` になる)、§4.2 の集合 1 の「行の形」(この版の形では確かめが無いと混ざった行が黙って飛ばされるので、形の確かめを足した)、§4.3 の行 4、§3 の署名の行、§5.1 の S4 (署名の mutant の仕組みと、行の形の合成と mutant)、§2 の J2 × J5 |
| N-MIN-11 (辺の条件を `rev-list --ancestry-path <B>..HEAD` ∪ {`B`} に) | §4.2 の集合 1、§3 の git-log と git-rev-parse / merge-base / rev-list の行、§3.1 の再測定 (C1〜C7 の全部の辺で draft 6 と同じ判定、`rr46/anc2.py`・`anc2.out`) と mutant 2 つ、§5.1 の S4 の mutant (`--ancestry-path` を落とす・`B` を落とす)、§4.2 の論証の 2。umbrella §0.5 の [C11]・[C19]。§11 の見出しから draft の番号を外した |

### 実装時の追記 (P3 (a)・P5 の置き場)

`scripts/test_ci_paths_complement.py` に PR-b の検査を足すと 813 → 1318 行で CLAUDE.md の 1000 行の規則を超えたため、P3 (a)・P5・共有の loader と閉包・その試験を `scripts/test_ci_scope_graph.py` に移した (挙動は変えない)。PR-a の P0〜P4 / P0b / P1c は complement に残り、共有の helper は complement から import する。mutant 表の P3a / LOADER / P5 の file は新しい file に読み替える。

### pre-push の `/simplify` (2026-12-10、head 5062f74d の後)

実装の後の `/simplify` の指摘のうち、plan の文を変えたもの。他の採用 (死んだ集合・`decision_line` の導出・reader の `run` の比較の畳み込み・test の helper) は code だけで、plan の述べる挙動を変えない。

| 指摘 | 行き先 |
|---|---|
| 集合 1 を 1 本の `git rev-list --parents --ancestry-path <B>..HEAD` から取る (draft 7 は `git log --no-show-signature --format='%H %P'` と `git rev-list --ancestry-path` の 2 本)。理由: 親が `D` に在る commit は ancestry path の上に在り、path の外の commit は `D` に親を持たないので数える辺は同じで、process が 1 本減る。rev-list は `log.showSignature` の下でも署名の行を出さないので `--no-show-signature` も要らない | §4.2 の集合 1 と集合 1 の形の経緯、§3 の集合 1・署名・rev-list の行、§3.1 の 1 本の形 (S4 の 13 状態とこの worktree で draft 7 と同じ集合と判定の行)、§4.3 の行 4、§5.1 の S4 (署名の control は guard として残し、rev-list の前提も assert。`--no-show-signature` を外す mutant を「rev-list を flag の無い `git log --format='%H %P'` に替える」mutant に置き換え。行の形の mutant は残す)、§2 の J2 × J5、§0。umbrella §0.5 の [C11]・[C19] |

### pre-push の `/code-review` (2026-12-10、head 36590299 の後)

| 指摘 | 行き先 |
|---|---|
| A: `mise.toml` を `config` の入力に (`[tasks.deny]` の編集が local の deny を skip させていた) | `.github/ci-paths.yml` の `config`、complement の `RUST_ONLY` から外す、P3 (a) が各 gated task の key に `mise.toml` を要求、mutant (`config` から外すと P3 (a) が赤)。§4.1・§4.7。umbrella §5.1 の 2 点目 |
| B: 作業ツリーの filter を `ELIDEX_CI_SCOPE=full` の前に読む | `scripts/ci_scope.py` の `decide`、S の test (欠陥のある filter は `full` でも赤) と、順を戻す mutant。§4.3 の行 1 |
| C: git が失敗した時の `Full` の理由に stderr の最初の空でない行 (200 字まで) | `scripts/ci_scope.py` の `git`、test (stderr が理由に入る・200 字で切る・空なら足さない)。§4.3 の行 4 |
| D: P5 の述語の拡張 | `cargo-<sub>`・`$CARGO`・`CARGO_TARGET_DIR`・shell の `mise run`・shell 変数の root の直後の `target` を実装 (positive / negative の unit と mutant)。**残余**: P5 の Python の読みは、Python の member が subprocess 経由で `mise run` を始めるのを捕まえない (live の `scripts/test_ci_scope.py:699`・`:703`・`:707` は mocked runner の期待値で、run との見分けは subprocess 呼び出しの AST 読みを要し、nit に対して過大。§4.7。受け側と trigger は §8.2 の R10) |
| E: nested の `mise run deny ::: ci-rust` は自分の job pool を持つ | `mise.toml` の `[tasks.ci-gated]` と `[tasks.ci-rust]` の comment。mise 2026.12.5 の測定: 外の `--jobs N` の flag は nested に渡らない・`MISE_JOBS` の環境変数は継承される。挙動は変えない |
| F: README・`CONTRIBUTING.md` は `deny` が走るのは `config` の列に当たる時だけと書く | `README.md:86`、`CONTRIBUTING.md:23` (§6.2 の案も同じ文に) |

### pre-push の `/elidex-review` (2026-12-10、head ea630e6d の後)

| 指摘 | 処分と行き先 |
|---|---|
| F1: E1 (e2) の結果が R6・§4.4 の「扱い」・J4 × J6 に無い | 適用。§4.4 の「扱い」の結果 (測定値と記録の path)、§5.3 の (e2) の結果、§8.2 の R6 (条件を測定値で閉じた)、§9 の 2。process group 全体への SIGINT で cargo の leaf が lock の後まで残る (基準と同じ) ので J6 の「全部が wrapper の子の寿命の中」は偽 — §5.3 (f) のとおり同じ commit で §2 の J6・J4 × J6 と umbrella §2 の J6 を直し、umbrella §0.5 の [C14] に測定値を足した。code と構造は変えない |
| F2: P5 の Python の残余が §8.2 に無い | 適用。§8.2 の R10、§11 の 5 つ目の表の D から R10 を指す |
| F3: `--parents` が親を刈るのは path を与えた時だけ、を tool-defined とした | 適用。§3 の git-rev-list の行と umbrella §0.5 の [C11]: History Simplification は TREESAME を与えた path についてだけ定め、path の無い時は言わない (`--ancestry-path` もその節に載る)。刈らないことは measured (§3.1 の 1 本の形: S4 と scratch の probe) |
| F4: `tools` の Timeout の行 | 処分: push の後、この PR 自身の run から埋める (§9 の 8) |
| F5: pin の列に `scripts/test_ci_scope_graph.py` が無い | 適用。`.github/ci-paths.yml` の THE PINS と `.github/workflows/ci.yml` の `changes` job の comment に、P3 (a) (local の gated task は自分の key が当たる path だけを読む、`mise.toml` を含む、または理由付きの allow) として足した |
| F6: J3 × J4 の P3 (a) の置き場と、表題の draft の番号 | 適用。J3 × J4 (P3 (a) は別の member `scripts/test_ci_scope_graph.py`、不変条件は `ci-run.depends ∋ tools-test` と glob)、表題を §0 と同じ draft 9 に |
| F7 (FP) | `scripts/doc-changed.sh` はこの PR の境界の外。PM へ follow-up として渡す |
| F8 (FP) | slot `#11-ci-actions-sha-pin` の登録は PM の #930 の landing の作業 |

### J6 の書き換えの focused re-check (Step 4.5、2026-12-10、head e0f45543 の後)

指摘 5 件はすべて MIN で、すべて適用。

| 指摘 | 処分と行き先 |
|---|---|
| MIN-1: group への SIGHUP を測っていない | 適用。E1 に (e3) を足して両方の形で測った (§5.3 の (e3)、§4.4 の「扱い」の結果)。SIGHUP は SIGINT と違い窓を作らないので、J6 (§2、umbrella §2) は signal ごとの振る舞いを書き、保証を測った場合に限り、wrapper への SIGKILL は定義上すべてを孤児にすると書いた。R6 の表題を結果に合わせた (§8.2)。測り直しの列 (§4.4・§4.8・`scripts/python_suites_readers.py` の `MISE_MIN_VERSION` の comment) に (e3) |
| MIN-2: (e) の SIGTERM の値が plan と umbrella に無い | 適用。§4.4 の「扱い」の結果、§5.3 の (e)、umbrella [C14] に (e) と (e3) の両方の形の値。E1 の記録 (`e1.py`・`e1.log`・`*.out`) を repo の外の `/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/an4/prb-e1/` に写し、plan と umbrella の参照をそこに向けた (repo には入れない) |
| MIN-3: R6 が構造の直し方を名指さない | 適用。§8.2 の R6 に (i) `ci_lock.py` が process group が空になるまで待つ・(ii) lock の fd を子孫に継がせる (daemon が lock を永久に持つ危険) を、§0 の lock の機構の凍結を理由にこの PR の外として。受け側は slot `#11-local-ci-unlocked-cargo-sweep-race` (driver が landing で PM に渡す) |
| MIN-4: R6・R10 の trigger が発火しない | 適用。R6: `min_version` を上げる時か mise を上げる時 (§4.4 の測り直し) と slot 自身の trigger、Re-eval-date は保つ。R10: `subprocess` と `mise` を両方含む `tools-test` の Python の member が増えるか変わる PR、`git grep` の式と今の 5 件と対照を R10 に |
| MIN-5: 止まる時刻と赤の場合の証拠 | 適用。§4.4 の結果の見出し: leaf の stub は (e)・(e2)・(e3) では 1.5 s、(f) では 2.0 s。J6 の赤の場合の証拠は (f) だけ ((b) は終わりの遅い leaf を持たず、lock と leaf の前後を見ない) |
