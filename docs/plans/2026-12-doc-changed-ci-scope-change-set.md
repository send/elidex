# doc の crate の選択を `ci_scope.py` の変更集合に揃える + mise の版の検出 (draft 2、2026-12-10)

## §0 Status

**Lane**: CI/tools。**Slot**: `#11-doc-changed-uses-ci-scope-change-set` (出所は [PR-b plan](2026-12-scoped-local-ci-pr-b-local-scope.md) §8.2 の R11、owner CI/tools、Re-eval-date 2026-12-20、PM 1692)。この PR が着地したら slot は閉じる。2 つ目の軸 (§4.6) は slot `#11-local-ci-unlocked-cargo-sweep-race` の facet で、その slot は開いたまま (PM 1692 の後の補足)。

**Nature**: repo infrastructure。`scripts/` と `scripts/test_*.py` だけ。`crates/**` の diff は 0。**Base**: origin/main 1b263983 (#931 の後)。行番号はこの base で読んだ。

**Status**: draft 2、実装済み・未 push。heads: 実装 `d95d00bc` (S11 の再記録の後) → pre-push `/simplify` `0bba5c40` → S11 再記録 `422ea5df` → pre-push `/code-review` の指摘を当てた commit 群 (最後は S11 の再記録)。**Review**: `/elidex-plan-review` なし、umbrella なし (PM 1692)。push の前に `/pre-push` の全段 (gate の道具を触るので)。
- **local CI**: `d95d00bc` で `mise run ci` EXIT=0 (467 s、log `ci-d95d00bc.log`)、`422ea5df` で EXIT=0 (251 s、`ci-422ea5df.log`)。`/code-review` の後の head の再走は push 前の最終 head で取る。
- **E-doc** (§5.2 に詳細): 実装 head で最初に走らせた `e-doc-d95d00bc.log` は、この PR が `mise.toml` を変えるので workspace 全体 (88 s) になった — Q2 の決定どおりで正しい。隔離した run `e-doc2-d95d00bc.log` (origin/main + 新しい script + `elidex-crawler` の commit 1 つ) は `-p elidex-crawler` だけで 8 s。基準 (旧 script) は `--workspace`。E (b): FULL → workspace。
- **E-v** (`e-v-d95d00bc.log`): `mise --version` の中央値 12 ms (10 回)、`ci_scope.py --print` の中央値 200 ms、2026.12.5 で通知なし。

**実装で memo を変えた点 (implementation、PM 1693 の裁定の上)**:
- `change_set(root, env)` は paths だけでなく `(paths, base)` を返す (§4.1)。`ci_scope.decide` が decision の `base` と `n` に使うので、git を 2 度起こさないため。CLI は paths だけを出す。
- S16 (§5.1) は `scripts/test_ci_scope_mise_note.py` に置いた (`scripts/test_ci_scope.py` が 1000 行に近く、S16 の 110 行を足すと越えるため)。complement の `NOT_CARGO_INPUT` の行は 2 つでなく 3 つ (`ci_change_set.py`・`test_ci_change_set.py`・`test_ci_scope_mise_note.py`、§6)。
- S7 の fake `mise` は `--version` を答えて log に書かない (版の検出が毎回それを起こすので。実物の形 `<version> <os-arch> (<date>)` の出力)。
- `doc-changed.sh` は repo の root を自分の path から引く (`scripts/ci-scope.sh` と同じ作法) ので、S14 は script と 2 つの module を scratch の repo にコピーして走らせる。scratch の seed に `.gitignore` (`__pycache__/`) を置く (CLI の bytecode が変更集合に入るため)。
- `[tasks.ci-gated]` の comment も変更集合の置き場を指すよう直した (§6 の `[tasks.doc]` に加えて)。
- `scripts/test_ci_scope_graph.py` の P5 の既知の hit (`doc-changed.sh` の cargo の行) の pin は `scripts/test_ci_scope_graph.py` の `p5_shell_hits` の assertion が正 (行番号は memo に写さない。写すと古くなる)。
- `.github/workflows/ci.yml` の `tools-test` の timeout の導出 comment は実装の commit では触っていない (member が 3 つ増えた)。再導出は着地の run まで延ばさない: この PR の push の後、この PR 自身の GitHub の `tools` run から取り、comment だけの commit として足す (PR-a / PR-b と同じ順序。PM の push の go がこれを含む)。

**pre-push /simplify** (decisions fixed before the edit; applied in the commits after d95d00bc):

| # | Item | Disposition |
|---|------|-------------|
| 1 | `doc-changed.sh`: one command substitution for the change set + status; no temp files, trap, or reason re-parse; `[doc]` line on the full path is `[doc] running full workspace doc`; S14 and this memo updated | adopted |
| 2 | `doc-changed.sh`: no `case "$src"` absolutization; `root="$(cd -P "$(dirname "$0")/.." && pwd)"`; `--root` dropped (the CLI's default is the same directory) | adopted |
| 3 | `doc-changed.sh`: `full()` for the three full-workspace sites; P5's known-hit lines updated | adopted |
| 4 | `ci_scope.py`: `announce(d, note)` for `--print` and `run_decision` | adopted |
| 5 | `MISE_HIDE_UPDATE_WARNING` on the `mise --version` probe | skipped: E-v measured a 12 ms median over 10 runs, nothing to gain |
| 6 | `test_ci_change_set.py`: `Tmp` subclasses `test_ci_scope.Tmp` and reuses `repo()` | adopted |
| 7 | `Repo.seed_feat(files)` for the repeated seed / `set_local` / `checkout -b feat` block | adopted |
| 8 | `fake_tool(bindir, name, log, status, version)` for the three fake tools (plus a `version_status` argument for the failing-mise control) | adopted |
| 9 | S16 failing-mise control built with `version_status` instead of write-then-overwrite | adopted |
| 10 | `test_ci_change_set.py` docstring: S16 lives in `test_ci_scope_mise_note.py` | adopted |
| 11 | the duplicated `== 2` / `== EXIT_RED` check | skipped: it pins the plan's "same value" contract |

**pre-push /code-review** (decisions fixed before the edit; applied in the commits after `422ea5df`):

| # | Finding | Disposition |
|---|---------|-------------|
| 1 | `.cargo/config(.toml)` in the go-full list can never match: the tracked `.gitignore` ignores it, so the change set never lists it | adopted, then corrected by the pre-push /elidex-review (A3-1): `.cargo/config.toml` is ignored and therefore out of reach, so that entry is dropped; the legacy `.cargo/config` is not ignored and widens, so it is back on the list; the script header and §4.3 say so; the S14 scratch repo carries the real `.gitignore` lines (`.cargo/config.toml`, `__pycache__/`, copied from the tracked file; a lost line is an error); the test that committed `.cargo/config.toml` is replaced by an ignored-file control |
| 2 | The go-full list covers `mise.toml` only, not every mise config file | adopted: set measured with mise 2026.12.5 (§4.3); S14 cases for untracked `mise.local.toml` and `.config/mise/conf.d/x.toml`, a negative list, mutants M10 / M11; `.github/ci-paths.yml` unchanged (the list only widens a doc `ci-rust` already runs); `.tool-versions` goes to `LOCAL_GATED_NOT_INPUT` in P3 (a) because the `rust` list does not hit it |
| 3 | `mise --version` has no timeout | adopted: `MISE_VERSION_TIMEOUT = 5` (module constant), `TimeoutExpired` and `OSError` are unknown; S16 control with a slow fake `mise`; mutants M14 / M15 |
| 4 | Ambiguous "plan 4.6" citations | adopted: every plan citation in the two docstrings names its plan (PR-b plan §4.2 / §4.4 / §4.6 / R6, the doc-scope plan §4.1 / §4.6) |
| 5 | The `tools-test` timeout re-derivation is deferred to the landing run | adopted: it happens in this PR after push from its own `tools` run, as a comment-only commit (§0 and §7) |
| 6 | §0 Status is still "draft 1, before implementation" | adopted: this block |
| 7 | `doc-changed.sh` needs `python3` | adopted: `command -v python3` first, `[doc] python3 not found ...` and exit 1 (never a full doc); `[tasks.doc]` comment in `mise.toml` names the requirement (as "the interpreter that runs `scripts/ci_change_set.py`": the tracked-tool-config guard `scripts/test_tracked_tool_config.py` (T5 clause 4) forbids the word for the language in `mise.toml`); S14 control with a PATH lacking `python3`; mutant M13 |
| 8 | No /code-review table in the memo | adopted: this table |

- **wall-clock の記録** (A5-IMP): 上の `/elidex-review` の表のとおり、push 前の最終 head で §7 の項目 3 の記録を PR body に取る。

**pre-push /elidex-review** (decisions fixed before the edit; applied in the commits after `882c7666`):

| Axis | Findings | Item | Disposition |
|------|----------|------|-------------|
| 1 | 0 | | |
| 2 | 0 | | |
| 3 | MIN 2 + FP 3 | A3-1 (MIN): extension-less `.cargo/config` is not ignored and reaches the change set | adopted: entry back on the go-full list, header / §4.3 / code-review row 1 reworded, S14 case, mutant M16 |
| 3 | | A3-2 (MIN): the mise list is the default-env set at 2026.12.5, without `mise.<env>.toml`; nothing says what re-checks it | adopted: comment + §4.3 / §4.6 say it; re-measured on a `min_version` bump (R6's trigger, the per-run note is the reminder) |
| 3 | | 3 FP | no change |
| 4 | MIN 2 | A4-1 (MIN): bare "plan N" in `scripts/test_ci_scope.py` | adopted: every hit prefixed "PR-b plan" |
| 4 | | A4-2 (MIN): nicknames not resolvable to a file stem | adopted: the stems are named once in the `ci_change_set.py` and `ci_scope.py` docstrings (P3 (a) accepts them: a stem without a directory or `.md` is not a tracked path) |
| 5 | IMP 1 + MIN 4 | A5-IMP: the wall-clock record the `ci.yml` Timeout comment (part 2) requires | adopted: committed in §7 item 3, recorded in the PR body from the final pre-push head; sizing statement added |
| 5 | | MIN: title line said draft 1 | adopted: draft 2 |
| 5 | | MIN: §0 quoted stale P5 hit line numbers | adopted: numbers dropped, points to the pin in `scripts/test_ci_scope_graph.py` |
| 5 | | MIN: §5.1 put the version-note tests in `test_ci_scope.py` | adopted: `scripts/test_ci_scope_mise_note.py` |
| 5 | | MIN: "No control waits on a clock" in `scripts/test_ci_scope.py` | adopted: aside for `MISE_VERSION_TIMEOUT` |

**Lens** (PM 1692 と補足):
- *One issue, one way*: 「変わった」の定義を 1 か所 (§4.1 の `scripts/ci_change_set.py`) に置き、`ci_scope.py` と `doc-changed.sh` の両方がそれを使う。`git status --porcelain` の 2 つ目の定義を消す。
- *Security by structure*: R6 の trigger (mise の版が測った版と違う) を人の記憶でなく毎回の run の機構で知らせる (§4.6)。
- *簡素さ*: 2 つの軸は同じ file (`ci_scope.py`) への変更で、S11 の record の取り直しは両方の後に 1 回。
- *Edge-dense*: 小さい軸 2 つ (変更集合の共有、版の通知)。交わる invariant は 3 未満なので umbrella も plan-review も要らない。

## §1 Goal

1. `mise run doc` (`scripts/doc-changed.sh`) が crate を選ぶ元を `git status --porcelain` から `ci_scope.py` と同じ変更集合 (merge-base..HEAD の commit・index・作業ツリー・未追跡) に替える。commit 済みの変更だけの clean な tree でも、変わった crate だけを doc する (今は workspace 全体に倒れる、R11)。
2. `ci_scope.py` が毎回の run で `mise --version` と `mise.toml` の `min_version` を比べ、違えば通知の行を 1 つ出す。

## §2 Invariants

- **I1 一つの定義**: 変更集合と、それを信用しない条件 (FULL の行) は `ci_change_set.py` の 1 つの関数 `change_set(root, env)` だけが定める。`ci_scope.decide` も doc の CLI もそれを呼び、写しを持たない。
- **I2 doc の fail-safe**: 変更集合が信用できない時と空の時は、doc は workspace 全体を走らせる。狭くなる方向に倒れない。
- **I3 通知は判定を変えない**: 版の検出は行を 1 つ出すだけで、終了 status も FULL / scoped の判定も変えない。

## §3. Spec coverage map

web の spec は無い (PR-b plan §3 と同じ)。下は tool の振る舞いで、仕様として引かない。git の行は PR-b plan §3 の行をそのまま使う (同じ command を同じ関数が打つ。移すだけで変えない)。

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| git §OPTIONS (PR-b plan §3 の git の 6 行、[C9]〜[C11]・[C19]) | 変更集合の 4 つの集合と merge-base (tool-defined + measured、PR-b plan §3.1) | PR-b plan §3 の各行のとおり | `ci_change_set.change_set` (§4.1、`ci_scope.py` から移す) | ✓ (PR-b の S4 が引き続き pin) | yes |
| mise §CLI (`mise --version`) | 版の文字列を stdout の先頭の語に出す (measured、E-v で記録) | (i) `min_version` と同じ (ii) 違う (iii) mise が無い・非 0 | `ci_scope.mise_version_note` (NEW、§4.6) | ✓ | no |
| cargo §OPTIONS (cargo-doc(1) の `-p <spec>` と `--no-deps`) | 名指した package だけを doc し、依存の doc も dependents も作らない (tool-defined) | (i) `-p` を 1 つ以上 (ii) `--workspace` | `doc-changed.sh` の最後の `exec` (今の形のまま) | ✓ | no |

**Breadth**: K=3 (git、mise、cargo。どれも preflight に未登録の label)、M=3。
**Split decision**: 単一 PR。2 つの軸はどちらも `ci_scope.py` を触り、S11 の取り直しを共有する (§0 の lens)。

## §4 Design

### 4.1 変更集合の置き場 (interface、決定 1)

**決定**: 新しい module `scripts/ci_change_set.py` を作り、`ci_scope.py` から `Full`・`git`・`merge_base`・`committed_paths`・`changed_paths` と、設定 (`ELIDEX_CI_SCOPE`) と空と irregular の判定を移す。入口は `change_set(root, env)` 1 つで、paths の set を返すか `Full(reason)` を投げるか、設定の値が `full` 以外の非空なら `InvocationError` を投げる。`ci_scope.decide` は `tree_filters` (行 3、赤) → `change_set` → `main_filters` (行 3a) の順で呼び、行の順と FULL の理由の文言を今と同じに保つ。CLI は `python3 scripts/ci_change_set.py [--root PATH]`。

**`ci_scope.py --changed-paths` にしない理由 (測定)**: P3 (a) (`scripts/test_ci_scope_graph.py` の `p3a_closure`) は gated の task が名指す `.sh` / `.py` の本文を推移的に読む。1b263983 で `doc-changed.sh` に `scripts/ci_scope.py` を名指す 1 行を足して `p3a_problems` を回すと、`ci_scope.py` の docstring が名指す `scripts/python_suites_readers.py`・`scripts/ci_paths.py`・`docs/plans/…` から鎖が広がり、`rust` の list が hit しない path が 50 件を超えて赤になった (scratch の Python の 1 run、cargo なし)。変更集合を、何も名指さない小さい module に分ければ、P3 (a) が読む面は 1 file で済む。

- **`ci_change_set.py` の本文は tracked path を名指さない** (docstring の plan への参照は file 名の stem だけで書く)。名指せば P3 (a) が推移的に読む。P3 (a) 自身が赤で知らせる。
- **P3 (a) の分類**: `scripts/ci_change_set.py` を `LOCAL_GATED_NOT_INPUT` に足す。理由: どの crate を doc するかを選ぶだけで、cargo の結果の入力ではない (`ci_scope.py` の complement の分類と同じ理由)。`rust` の list には足さない (GitHub の `check` を走らせても何も検査しない)。complement の表 (`scripts/test_ci_paths_complement.py` の `NOT_CARGO_INPUT`) にも同じ理由で 1 行。
- **CLI の出力**: 変更集合 → stdout に NUL 区切り、exit 0。`Full` → stdout は空、stderr に `ci-change-set: FULL -- <reason>`、exit 3。`InvocationError` と usage の誤り → exit 2 (`ci_scope.EXIT_RED` と同じ値)。`os.environ` は CLI の `main` でだけ読む (PR-b plan §4.6 と同じ)。

### 4.2 fail-safe の対応 (決定 1 の続き)

| 状態 | `ci_scope` (今のまま) | doc (新) |
|---|---|---|
| `ELIDEX_CI_SCOPE=full` | FULL | workspace 全体 |
| それ以外の非空の値 | 赤 | 赤 (exit 2 → `doc-changed.sh` も非 0、cargo を起こさない) |
| shallow・merge-base が無い / 複数・git の失敗 | FULL | workspace 全体 |
| 空の変更集合 | FULL | workspace 全体 |
| irregular な path | FULL | workspace 全体 |
| 作業ツリーの filter の欠陥 (行 3) / origin/main の filter が読めない (行 3a) | 赤 / FULL | 関係しない (doc は filter を読まない) |

**`ci-full` の経路 (読んで確かめた、1b263983)**: `[tasks.ci-full]` の `env` → `mise run ci-run` → `ci-gated` → `scripts/ci-scope.sh` → `ci_scope.main(os.environ)` が `env = dict(environ)` → `run_decision` → `ci_lock.run(argv, env)` (`subprocess.Popen(argv, env=env)`) → 入れ子の `mise run ci-rust` → `doc` → `doc-changed.sh` → `ci_change_set.py`。mise の `env` の継承は PR-b の E1 (c) が `ci_scope.py` まで測った。doc までの 1 段は E (b) で測る (§5.2)。**振る舞いの変化**: 今の `ci-full` の doc は `git status` で狭まる。新しい形では workspace 全体 (`ci-full` は「全部を走らせる」なので、その意味に揃う)。`mise run doc` を単独で打った時も同じ表に従う。

### 4.3 path → crate (決定 2)

今の対応を保つ: path の先頭が `crates/<group>/<crate>/` で、その dir に `Cargo.toml` があれば、その `name` を `-p` に足す。dir が無い (削除された crate) path は数えない。一つも残らなければ workspace 全体。依存先の crate も dependents も doc しない (`--no-deps` と `-p`、`[tasks.doc]` の comment の trade-off のまま)。

**埋める穴**: 今は crate の変更と root の `Cargo.lock` の変更が並ぶと、その crate だけを doc する。workspace 全体の rustdoc の入力が変更集合にあれば workspace 全体に倒す: `Cargo.toml`・`Cargo.lock`・`rust-toolchain.toml`・`rust-toolchain`・mise が project で読む config file の全部 (`mise.toml` が `[tasks.doc]` の `RUSTDOCFLAGS` を持つ)。`rust` の list の側は `ci-paths.yml` を変えない: この list は、`ci-rust` が既に走る時に doc を広げるだけである。list は `doc-changed.sh` の 1 か所に置く (doc に固有の事実で、filter の写しではない)。

**mise の config file の集合 (測定、mise 2026.12.5)**: 隔離した state (`MISE_DATA_DIR` / `MISE_CACHE_DIR` / `MISE_STATE_DIR` / `MISE_CONFIG_DIR` を scratch に、`MISE_GLOBAL_CONFIG_FILE` を空の file に、信頼は `MISE_TRUSTED_CONFIG_PATHS` で scratch だけ。`mise trust` は走らせない) の scratch dir に候補を 1 つずつ置き、`mise config ls --json` が列挙するかを見た。読まれた: `mise.toml`・`mise.local.toml`・`.mise.toml`・`.mise.local.toml`・`.config/mise.toml`・`.config/mise.local.toml`・`.config/mise/config.toml`・`.config/mise/config.local.toml`・`.config/mise/mise.toml`・`.config/mise/mise.local.toml`・`mise/config.toml`・`mise/config.local.toml`・`.mise/config.toml`・`.mise/config.local.toml`・`.config/mise/conf.d/*.toml`・`mise/conf.d/*.toml`・`.mise/conf.d/*.toml`・`.tool-versions`。読まれない: `mise/mise.toml`・`.mise/mise.toml` (と `.local`)・`mise.dev.toml` と `mise.development.toml` (`MISE_ENV` の時だけ読む形で、既定では無い)・`mise.toml.bak`・`conf.d` の下の更に下の dir・`.toml` でない file。測定の前後で `~/.local/state/mise/{trusted,tracked}-configs` の一覧は同じ (差分 0)。`doc-changed.sh` の正規表現はこの集合で、comment に測った版を書く。測った集合は mise 2026.12.5 の既定 env の集合で、`MISE_ENV` を設定した時だけ読まれる `mise.<env>.toml` を含まない。list の再測定は `min_version` を上げる時にする (R6 と同じ trigger なので、`ci_scope.py` の run ごとの版の通知が reminder になる。comment と §4.6 に書く)。

**`.cargo/config.toml` は無視されて手の届かない所、`.cargo/config` は無視されず list に置く**: tracked の `.gitignore` (:25) が無視するのは `.cargo/config.toml` だけなので、変更集合 (commit・index・作業ツリー・未追跡で無視されないもの) に決して載らない。local のその cargo config は、どの ignored file とも同じに、この script の手の届かない所である (script の header の comment に書く)。拡張子の無い deprecated な `.cargo/config` は無視されず、cargo はまだ読むので変更集合に載る。だから go-full の list に `.cargo/config` (拡張子なしの exact) を置く (S14 に未追跡の `.cargo/config` + crate の編集 → workspace の case、mutant M16)。

### 4.4 `doc-changed.sh` の形

`set -e` の下で `CHANGED="$(python3 ci_change_set.py | tr '\0' '\n'; exit "${PIPESTATUS[0]}")" || status=$?` の 1 つの command substitution で変更集合と status を取る (pipe の status は subshell が `PIPESTATUS[0]` で出し直す。CLI の stderr の 1 行 `ci-change-set: FULL -- <reason>` はそのまま terminal に出る)。0 → 行にして §4.3 の対応、3 → `[doc] running full workspace doc` (理由は直上の CLI の stderr の行) で workspace 全体、それ以外 → その status で終わる。workspace 全体の 3 箇所は 1 つの `full()` に寄せる。irregular な名前 (行末の文字を含む) は 3 になるので、0 の時の path は改行を含まない。header の comment は R11 の経路 (commit 済みの変更も数える) と §4.2 の表への pointer に直す。

### 4.5 Python 3.9 (決定 3)

`ci_change_set.py` も 3.9 の文法と標準 library だけ (tomllib を使わない)。S11 の `REAL_PY39_RUN` の `sha256` の key を 3 つ (`scripts/ci_paths.py`・`scripts/ci_change_set.py`・`scripts/ci_scope.py`) にし、`real_py39_problems` の key の集合の検査を合わせる。record の取り直しは 2 つの軸の最終の形の後に 1 回 (E-py、§5.2)。argv は `ci_scope.py --print` のまま、加えて `ci_change_set.py` の CLI を 1 回走らせ、両方の日付と interpreter を同じ record に書く。

### 4.6 mise の版の検出 (2 つ目の軸、PM の補足)

- `ci_scope.main` が、判定の行の直後に `mise_version_note(root, env)` を呼ぶ (`--print` の時も)。`decide` には入れない (I3、`decide` は git だけを起こす今の形のまま)。
- **測った版**: run の `mise.toml` の top-level の `min_version` (唯一の正、2 つ目の定数を置かない)。`scripts/python_suites_readers.py` の `MISE_MIN_VERSION` は pin の値で、その module は `tomllib` (3.11+) を import する pin layer の code なので `ci_scope.py` (3.9) から import しない。最初の `[` の行より前の `min_version = "<x>"` の 1 行を正規表現で読む小さい関数を置く。読めなければ `unknown`。
- **今の版**: `mise --version` の stdout の先頭の語。mise が起こせない・非 0・出力が空なら `unknown`。
- **通知**: 2 つが等しくなければ、`ci-scope: note: mise <X> is not the release E1 was measured on (<min_version>); J6 is unmeasured on it -- re-run E1 per PR-b plan §4.4 / R6` を 1 行。等しければ何も出さない。status も判定も変えない。
- **費用**: run ごとに process が 1 つ増える。見込み 10〜20 ms。E-v で実測して PR body に書く。
- **list の再測定の trigger**: §4.3 の mise の config file の list (既定 env の集合、mise 2026.12.5) は、`min_version` を上げる時に測り直す。trigger は R6 と同じなので、この通知が list の reminder も兼ねる。
- **記録**: slot `#11-local-ci-unlocked-cargo-sweep-race` の facet (R6 の trigger の機構の側)。slot は開いたまま。

## §5 Tests (決定 4)

### 5.1 control

新しい control は新しい suite `scripts/test_ci_change_set.py` に置く (`scripts/test_ci_scope.py` は 896 行で、足すと 1000 行を越えるため。`Repo` / `clean_env` は `test_ci_scope` から import し、写さない)。版の検出の 2 つは `scripts/test_ci_scope_mise_note.py` に置く。fake の `cargo` / `mise` の名前は連結で作る (P5 は全 `test_*.py` の文字列定数を読む、`test_ci_scope_graph.py` の先例)。

- **S13 doc の CLI**: scratch の repo で (a) commit 済みの crate の変更だけ・clean な tree → exit 0、NUL 区切りにその path (b) `ELIDEX_CI_SCOPE=full` → exit 3、理由 (c) HEAD = origin/main で clean → exit 3 (空) (d) `ELIDEX_CI_SCOPE=x` → exit 2 (e) irregular な名前 → exit 3。
- **S14 `doc-changed.sh` の端から端**: fake の `cargo` が argv を記録する。(a) commit 済みの crate の変更だけ・clean な tree → `doc --no-deps --all-features -p <name>` (**今の script では `--workspace`。R11 の回帰の control**) (b) `ELIDEX_CI_SCOPE=full` → `--workspace` (c) crate と `Cargo.lock` → `--workspace` (d) docs だけ → `--workspace` (e) CLI の exit 2 → script は非 0、cargo は呼ばれない (f) 未追跡の `mise.local.toml` と `.config/mise/conf.d/x.toml` → `--workspace`、mise が読まない名前 (負の list) → crate だけ (g) ignored な `.cargo/config.toml` は手の届かない所 → crate だけ。未追跡の `.cargo/config` (拡張子なし) + crate の編集 → `--workspace`。scratch の repo の `.gitignore` は tracked の `.gitignore` の該当の行 (`.cargo/config.toml`・`__pycache__/`) の写し (h) PATH に `python3` が無い → `[doc] python3 not found`、非 0、cargo は呼ばれない (i) CLI が 0 / 3 以外 (7) で終わる → その status、cargo は呼ばれない。
- **S15 一つの定義**: `ci_scope.changed_paths is ci_change_set.changed_paths` と `ci_scope.Full is ci_change_set.Full`。`ci_scope.py` の AST に `git` の `diff` / `ls-files` / `rev-list` の argv の literal が無い。
- **S16 版の検出**: (a) fake の `mise` が `min_version` と同じ版 → 通知なし (b) 違う版 → 通知が 1 行、status と判定の行は (a) と同じ。(b) の中で mise が PATH に無い時 → `unknown` の通知。(c) `--version` が `MISE_VERSION_TIMEOUT` (module 定数、test が 0.3 s に下げる) を越えて答える fake → `unknown` の通知、status は 0 (5 s の timeout、`TimeoutExpired` と `OSError` は unknown)。
- **既存の更新**: S4・S5 の `mock.patch.object(ci_scope, "git", …)` を `ci_change_set` に向け直す。向け直さないと spy が入らず、`test_row_6a_shallow_does_not_call_merge_base` の `assertFalse(any(...))` は calls = [] で空に通る — spy の test には「calls が空でない」の assertion を足す。P3 (a) の live の test に「closure が `scripts/ci_change_set.py` を名指す」の known hit。S11 は §4.5。

**RED にならなければならない mutant** (各 1 回、PR body に記録):
- M1 `doc-changed.sh` を `git status --porcelain` に戻す → S14 (a)。
- M2 `change_set` から commit の集合 (集合 1) を外す → S13 (a)、S14 (a)。
- M3 CLI が `Full` を exit 0 の空出力にする → S13 (b)(c)、S14 (b)。
- M4 §4.3 の workspace 全体の入力の検査を外す → S14 (c)。
- M5 `doc-changed.sh` が 0 / 3 以外の status を workspace 全体として扱う → S14 (e)。
- M6 `ci_scope.py` に変更集合の写しを戻す → S15。
- M7 版の比較を外す (常に通知なし) → S16 (b)。M8 通知の出力を抑える → S16 (b)。
- M9 `LOCAL_GATED_NOT_INPUT` から `scripts/ci_change_set.py` を外す → P3 (a) の live の test。
- M10 go-full の list から mise の `.local` の形を外す → S14 (f)。M11 `conf.d` の glob を外す → S14 (f)。M12 scratch の `.gitignore` から `.cargo` の行を外す (fixture の形) → S14 (g)。M13 `python3` の存在の検査を外す → S14 (h)。M16 go-full の list から `.cargo/config` を外す → S14 (未追跡の `.cargo/config`)。
- M14 `mise --version` の `TimeoutExpired` の扱いを外す → S16 (遅い mise)。M15 `timeout=` の引数を外す → S16 (遅い mise。fake は測った版を遅れて答えるので、timeout だけが `unknown` にできる)。
- S11 は `ci_scope.py` / `ci_change_set.py` のどの mutant でも赤になる (sha256 の record) ので、mutant の kill は S11 以外の test で数える (§5.2 の表)。

### 5.2 実物の測定 (実装時に 1 回ずつ)

隔離は PR-b plan §5.3 の E3 の作法: この worktree で走らせ、新しい clone を作らない。`RUSTUP_HOME` を scratch に、cargo の前に `RUSTUP_TOOLCHAIN` を unset、`command -v cargo` と `mise which cargo` を記録。run の前後に `~/.rustup/toolchains/stable-*/bin/rustc --version` と `ls ~/.local/share/mise/installs/rust/` を取り、同じことを確かめる (違えば止めて PM へ)。run の前に `df -h` (50G を下回れば走らせずに PM へ)。同時 2 process まで、review の fan-out と並べない。log は `/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/doc-scope/` に置く。

- **E (a) 決定 5**: 実装の head から scratch の branch `scratch/doc-scope-e` を切り、leaf の crate 1 つの doc comment を 1 行変える commit を置く (clean な tree)。`mise run doc` → `[doc] documenting changed crates: -p <その crate>`、cargo の `Documenting` の行がその crate だけ。基準として同じ状態で 1b263983 の `doc-changed.sh` を fake の `cargo` (PATH の stub) で走らせ、`--workspace` を選ぶことを記録する (実物の全体の doc は走らせない)。終わったら元の branch に戻り、scratch の branch を消す。
- **E (b)**: 同じ scratch の状態で `ELIDEX_CI_SCOPE=full` を付けて `bash scripts/doc-changed.sh` を fake の `cargo` で → `--workspace` と FULL の理由の行 (§4.2 の doc までの 1 段は、実装後の pre-push の `mise run ci-full` を打つ場合にその log でも見る)。
- **E-v**: 実物の `mise --version` で `ci_scope.py --print` を 10 回、検出の有無で wall を比べて差を記録。版が `min_version` と同じなら通知が無いこと。
- **E の結果 (実装 head `d95d00bc`、log は `/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/doc-scope/`)**:
  - 最初の run (`e-doc-d95d00bc.log`): この PR が `mise.toml` を変えるので変更集合に `mise.toml` が入り、doc は workspace 全体 (88 s、`Finished` まで) になった。Q2 の決定どおりで正しい。
  - 隔離した run (`e-doc2-d95d00bc.log`): origin/main + 新しい script 2 つ + `elidex-crawler` の commit 1 つ (scratch の branch、後で消した)。`mise run doc` → `[doc] documenting changed crates: -p elidex-crawler`、cargo の `Documenting` はその crate だけ、8 s。基準 (1b263983 の旧 script + fake の `cargo`) は `--workspace`。**E (b)**: `ELIDEX_CI_SCOPE=full` → `--workspace` (FULL の行)。toolchain の前後は同じ (`rustc 1.100.1`、mise の rust の一覧も同じ)、`df` は 61G。
  - **E-v** (`e-v-d95d00bc.log`): `mise --version` の中央値 12 ms (10 回、最大 14 ms)、`ci_scope.py --print` の中央値 200 ms (最大 254 ms)、2026.12.5 で通知 0 行。5 s の timeout は通常の 12 ms の 400 倍で、止まった mise だけを unknown にする。
- **mutant の結果 (`/code-review` の指摘を当てた content head。S11 以外の test の kill 数。S11 の再記録の後の最終 head でも同じ数を取り直す)**: 18 件すべて赤。

| mutant | 内容 | S11 以外で赤の test 数 |
|---|---|---|
| M1 | doc-changed.sh back to git status --porcelain | 12 |
| M2 | change_set drops the commits' set (set 1) | 1 |
| M3 | CLI turns Full into exit 0 with empty output | 5 |
| M4 | doc-changed.sh drops the workspace-wide input check | 24 |
| M5 | doc-changed.sh treats other statuses as workspace | 3 |
| M6 | ci_scope.py gets a copy of changed_paths | 1 |
| M7 | version comparison removed (never a note) | 5 |
| M8 | note output suppressed | 5 |
| M9 | LOCAL_GATED_NOT_INPUT loses ci_change_set.py | 1 |
| M10 | mise `.local` forms dropped from the go-full list | 3 |
| M11 | mise conf.d globs dropped from the go-full list | 4 |
| M12 | scratch .gitignore loses the .cargo line (fixture shape) | 1 |
| M13 | python3 presence check removed | 1 |
| M14 | mise --version timeout handling dropped (TimeoutExpired uncaught) | 1 |
| M15 | mise --version timeout argument dropped | 1 |
| M16 | legacy .cargo/config dropped from the go-full list | 1 |
| SA | S4 6a spy does not intercept (patch on ci_scope) | 1 |
| SB | S5 6b spy does not intercept (patch on ci_scope) | 1 |

SA / SB は S4 / S5 の spy を `ci_scope` に向け直した対照で、`calls` が空でないことの assertion が赤にする。

- **E-py**: 両方の軸の最終の形で `/usr/bin/python3 scripts/ci_scope.py --print` と `/usr/bin/python3 scripts/ci_change_set.py` を 1 回ずつ、S11 の record を取り直す (§4.5)。record の後に 3 file のどれかを直したら取り直す。

## §6 File list

- `scripts/ci_change_set.py` (NEW、§4.1)
- `scripts/ci_scope.py` (変更集合を import に替える、§4.6 の検出)
- `scripts/doc-changed.sh` (§4.3・§4.4、`python3` の検査と mise の config の集合)
- `scripts/test_ci_change_set.py` (NEW、S13〜S15)
- `scripts/test_ci_scope.py` (patch の向け直しと spy の assertion、S7 の fake、S11)
- `scripts/test_ci_scope_graph.py` (`LOCAL_GATED_NOT_INPUT` の 1 行、known hit)
- `scripts/test_ci_scope_mise_note.py` (NEW、S16。実装で分けた)
- `scripts/test_ci_paths_complement.py` (`NOT_CARGO_INPUT` の 3 行: `ci_change_set.py`・`test_ci_change_set.py`・`test_ci_scope_mise_note.py`)
- `mise.toml` (`[tasks.doc]` の comment の「uncommitted changes (vs. HEAD)」を変更集合の言い方に。値は変えない)

`.github/ci-paths.yml` は変えない (§4.1)。手順の文 (skill・README・CONTRIBUTING) は `doc` の対象を「uncommitted」と書く site があれば同じ commit で直す — 実装の時に `git grep -n -e 'doc-changed' -e 'mise run doc' -- ':!docs/plans'` で引き直す。

## §7 Exit criterion (決定 6)

1. §5.1 の S13〜S16 と既存の suite が `mise run tools-test` で緑、M1〜M16 がそれぞれ S11 以外の test で赤 (PR body に mutant ごとの赤の test 名)。
2. E (a): scratch の commit 1 つの clean な tree で、`mise run doc` がその crate だけを doc した log。基準の `--workspace`。toolchain の前後が同じ。
3. E (b)・E-v・E-py の記録 (S11 の record が 3 file の live の sha256 と一致)。`tools-test` の Timeout の再導出は、この PR の push の後に、この PR 自身の GitHub の `tools` run から取って comment だけの commit に入れる (着地の run まで延ばさない、PR-a / PR-b と同じ順序)。加えて、`ci.yml` の Timeout comment の part 2 (PR-b plan の同じ規則) が要る wall-clock の記録を PR body に書く: recorded in the PR body from the final pre-push head: one `bash scripts/python-suites.sh` run started while `cargo nextest` (`mise run test`) runs, plus the `test_ci_scope_mise_note` member's time line from it (`scripts/test_ci_scope_mise_note.py` が wall-clock の wait を持つ `tools-test` の member を足すため)。file でなく PR body に置くのは、記録で head を動かさないため。J 個の member + nextest の sizing: 0.3 s / 3 s の case は load に依らない。5 s の既定の case は fake の mise が 5 s よりずっと早く答えると仮定する (その仮定をここに置く)。
4. `python3 .claude/tools/plan-memo-umbrella-check.py` と preflight がこの memo で exit 0。ratchet の新規 0。
5. `/pre-push` の全段 (`mise run ci` を含む) が緑。
6. 着地の報告: slot `#11-doc-changed-uses-ci-scope-change-set` を閉じる。`#11-local-ci-unlocked-cargo-sweep-race` に facet (版の通知) を記録し、開いたまま。

## §8 Residuals

- **R1 P3 (a) は Python の import を辿らない**: `ci_change_set.py` は `ci_paths.irregular` を module 名で import する。P3 (a) は path の文字列だけを見るので、`ci_paths.py` を doc の task の入力として数えない。`ci_scope.py` の今の import と同じ盲点で、この PR は広げない (`ci_paths.py` は doc の結果を変えない)。
- **R2 dependents を doc しない**: 中ほどの crate の変更で dependents の intra-doc link が壊れても local では見えない。今の trade-off のまま (`[tasks.doc]` の comment)。CI の `feature-profiles` が受ける。

## §9 PM への問い

- Q1 (§4.1): `scripts/ci_change_set.py` を `rust` の list に入れず `LOCAL_GATED_NOT_INPUT` に置く (`doc-changed.sh` は `rust` に在る)。この分け方でよいか。入れると、この file だけの PR でも local の `ci-rust` と GitHub の `check` が走る。
- Q2 (§4.3): workspace 全体に倒す list に `mise.toml` を含める。CI/tools の PR は `mise.toml` をよく触るので、その PR の local の doc は全体 (~220 s) になる。
