# PR-a plan — 案 4: path filter を 1 つの file に移し、matcher の一致と全 path の分類を検査する (draft 8、2026-12-10)

## §0 Status

**Lane**: CI/tools。**Program**: 案 4、[umbrella](2026-12-scoped-local-ci-umbrella.md) (以下「umbrella」)。**Slice**: PR-a、umbrella §5.1 の 1 行目。**次の slice**: [PR-b plan](2026-12-scoped-local-ci-pr-b-local-scope.md) (local の scope。この PR の後)。

**Nature**: repo infrastructure — `.github/ci-paths.yml` (NEW)、`.github/workflows/ci.yml` の `changes` job と comment、`.github/actions/pinned-cargo-deny/action.yml` の comment、`scripts/ci_paths.py` (NEW) とその検査 2 本 (NEW)、replay の fixture (NEW)、pin layer の reader と pin と E4 の record。`crates/**` と `mise.toml` の diff は 0。

**Status**: draft 8 (2026-12-10、PR-b の plan-review r1 の Step 4.5 round 2 の N-MIN-8 を畳んだ: S1 の入口の mutant 2 (`errors="replace"`) を殺す合成を、`\xff` を comment の行に置く形と、message が path を名指す assert にした。行き先は §11 の 5 つ目の表)。draft 7 (2026-12-10、PR-b の plan-review r1 の Step 4.5 の R-MIN-4 を畳んだ: reader の入口を `read_filters(text)` と、file を開いてそれを呼ぶだけの `read_filters_file(path)` に今決める。行き先は §11 の 4 つ目の表)、実装前。draft 6 は r1 の Step 4.5 round 2 の新規 MIN 4 と clerical 1 を畳んだ版 (§11 の 3 つ目の表)。draft 5 は r1 の Step 4.5 の focused re-review の新規 IMP 2 / MIN 6 の処分と PM 1689 を畳んだ版 (§11 の 2 つ目の表)。draft 4 は `/elidex-plan-review` r1 の処分を畳んだ版 (§11 の 1 つ目の表)。draft 3 は architect の構造 review r1 の注と PM 1688 を畳んだ版 (umbrella §10)。**Base**: origin/main 8bba459a。file・行・件数はそこで読んだもので、command を横に書く。

**決まっていること (開き直さない)**: umbrella §0 (PM 1684 の (1)〜(5)、PM 1685、PM 1686、PM 1688) と umbrella §5 の切り方。dorny の step は commit の SHA で pin する (PM 1688 Q-a1、§4.5 の G1・§10)。この PR は local の `mise run ci` を変えない — 変更集合・判定・`mise.toml` の graph・`ci-full`・sweep・手順の文は PR-b のもの。plan-review r1 の処分 (§11) は driver が決めたもので、この版はそれを当てた。

**Tier**: この PR は全体が tier (1) (umbrella §0 の PM 1684 (1))。control・mutant・実 PR の fixture を付ける (§5)。r1 で足した検査 (P1c・P3 の job ごとの推移・P4 の base・G1 (a) (b)・S10) も tier (1)。

**元の設計から変わった前提** (8bba459a で確かめた): ci.yml に `doc` job は無い (PR-M1 が `feature-profiles` job に置き換えた)。gate を持つ job は `check` (`if:` は :80)・`feature-profiles` (:158)・`deny` (:178) の 3 つ。`.config/nextest.toml` は `rust` の列に入っている (:48)。

## §1 Goal

- **Goal**: `rust` / `config` の path の列を tracked な 1 file に置き、ci.yml の `changes` job がその file を読む。その file の文法を 2 形に制限し、local の matcher (Python) が dorny と同じ答えを出すことを、実 PR の記録と実物の probe で示す。tracked な全 path を「filter に当たる」か「理由付きで cargo の入力でない」に分類し、新しい path が分類されるまで `tools` job を赤にする。gate された job が読む path は、その job を gate する key に当たることを job ごとに導出して検査する。
- **同時に閉じるもの** (どちらも GitHub の CI の filter の変更なので PR body に書く):
  - `config` の列に `crates/**` を足す (PM 1685 Q1)。今は workspace member の `Cargo.toml` の `license` 欄だけを変える PR が `deny` を skip する (§3.1)。
  - `config` の列に `rust-toolchain.toml` と `rust-toolchain` を足す (r1 IMP-1 の帰結。PM 1685 Q1 の承認は `crates/**` だけだったので、範囲を広げることを PM 1689 (2) が承認した — `crates/**` と同じ類の穴: deny が読む file が deny の key に無い)。`deny` job は `.github/actions/pinned-rust-toolchain` で toolchain を入れ、その action は toolchain file を読む (同 action.yml:3)。今は toolchain file だけを変える PR が `deny` を skip する (§3.1 の P3 の測定)。
- **Non-goals**: local の scope (PR-b)。`scripts/doc-changed.sh` を `rust` に足すこと (PR-b、umbrella §5.5 の 2)。gate の `if:` の式・`trip-wires` / `tools` / `ci-result` の変更。dorny をやめること (umbrella §1 の (B))。

## §2 Coupled invariants

この PR が持つのは umbrella §2 の J1・J2 (matcher の半分)・J3・J7 (この PR の文) で、その間の 6 組をここに書く。J4〜J6 を含む組と、PR-b で中身が変わる組の PR-b の側の版は PR-b plan §2。

- **J1 単一定義**: `rust` / `config` の列は `.github/ci-paths.yml` (NEW) にだけあり、dorny はその file を読む。ci.yml に inline の列は残らない。この PR の後、local にこの列の読み手は検査 (`tools` の member) だけで、`mise run ci` は列を読まない。
- **J2 照合の一致 (matcher の半分)**: 同じ列と同じ file 名の集合に対して、`outputs` (NEW) の (`rust`, `config`) は dorny の output と同じ。成り立つ条件は umbrella §0.5 の [C6]: file 名が JS の line terminator を含まず、`.` / `..` だけの segment を持たない。条件の外の名前と、git が作れない空の segment を持つ名前を `irregular` (NEW) が名指す (§4.3)。
- **J3 分類の全域性 (complement)**: tracked な全 path は「filter に当たる」か「理由付きで cargo の入力でないと分類済み」のどちらかちょうど 1 つ。tracked な path に `irregular` なものは無い。cargo の入力 (workspace member、`*.rs`、`Cargo.toml`) は prefix で除外した dir の下に無い。GitHub の gate された job が名指す path (job の text・使う local action・そこから名指す script を推移的に) は、その job を gate する key の列に当たる。`crates/` の中の code は `crates/` の外を literal で読まない。
- **J7 この PR の文**: ci.yml の `changes` job と `tools` job の comment、filter file の comment、`.github/actions/pinned-cargo-deny/action.yml` の comment は、列の置き場・文法・pin の在りか・file を足す時の手順を実際のとおりに言う。

| 対 | 交点 (1 行) |
|---|---|
| J1 × J2 | file の文法 (2 形) が matcher の意味を決める。reader が 2 形の外を拒否するので、dorny (picomatch) と `matches` が食い違える書き方は file に入らない。文法を広げる変更は reader の変更になり、S1〜S3 の更新と E4 のやり直し (record の更新、G1 (b)) を伴う。文法を持つのは text を受ける `read_filters(text)` の 1 つだけで、file の入口 `read_filters_file(path)` は bytes を UTF-8 で decode して渡すだけ (改行を変換しない。変換すると CRLF の拒否が file の読みで効かなくなる、§3 の python §open の行)。PR-b は git の blob の text を同じ `read_filters` に渡す (2 つ目の reader を書かない)。S1 の入口の control が 2 つの入口の答えを結ぶ |
| J1 × J3 | complement の母集団 (tracked path) を割る列は、dorny が読むのと同じ file。filter file 自身が `rust` と `config` の両方に当たることを S8a が pin する (filter を変える PR は gate された job を全部走らせる)。P3 が job ごとの key を ci.yml の `if:` から導出し、G2 がその `if:` の形を `GATES` の 3 job について pin するので、G2 が緑の間、P3 の key は `GATES` と同じ。P1c は root の `Cargo.toml` の `members` を読む (列の外の cargo の入口を名指す) |
| J1 × J7 | output の名前 (`rust` / `config`) は 2 箇所に現れる: filter file の key と、ci.yml の `changes.outputs`・job の `if:`。G1〜G3 が live の file を介して結ぶ。comment は「列は `.github/ci-paths.yml`」と言い、ci.yml にも `pinned-cargo-deny/action.yml` にも列の写しを残さない (後者の「`config` の列を見直す」の文は filter file を指す) |
| J2 × J3 | complement の「filter に当たる」は `matches` で判定する。`matches` が dorny より広く当てると、分類は通るのに GitHub は skip する。だから J2 の control (S2 の境界、S3 の replay と mutant) が complement の前提で、`irregular` な tracked path は P0 が赤にする (その path について「当たる」と言わせない) |
| J2 × J7 | comment は「local の検査が同じ file を読む」と「文法は 2 形だけ」を言う。一致の証拠の在りかは tracked: S3 の fixture (`scripts/ci_paths_replay.json`) と E4 の record (`scripts/test_python_suites_ci.py` の `DORNY_E4_RUN`)。G1 (b) が ci.yml の SHA を record の SHA と結ぶので、comment が言う「SHA を変える PR は E4 をやり直す」は検査になる |
| J3 × J7 | complement の検査自身が `tools` job (ungated) の member として無条件に走る (gate すると、分類だけを変える PR が自分を読む job を skip する — ci.yml の `tools` job の comment と同じ理由)。赤の出力は、直す表の名前 (`NOT_CARGO_INPUT` 等) と file を名指す。file を足す人がそれを知る場所は 2 つ: filter file の先頭の comment と、`tools` job の comment の pointer (§4.2・§4.6) |

S10 (`scripts/ci_paths.py` の 3.9 の文法、§5.1) はこの 6 組のどれとも交わらない: PR-a の時点で 3.9 の読み手は無く、守るのは PR-b の「2 人目の読み手が同じ reader を読む」(umbrella §2 の J1 の「保つ」) の前提。

## §3. Spec coverage map

web の spec は無い。下は tool の振る舞いで、出所の段 (tool-defined / measured / 未測定) と版は umbrella §0.5 の表 (paths-filter・picomatch・git) と各行 (rust・cargo・python・github-actions) が持つ。どれも仕様として引かない。rust と cargo の文書は toolchain 1.99.1 (`rust-toolchain.toml` の channel) に同梱の版 (`~/.rustup/toolchains/1.99.1-aarch64-apple-darwin/share/doc/rust/html/`) を 2026-12-10 に読んだ。

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| paths-filter §INPUTS (`filters` の形、[C1]) | 改行も `:` も含まない入力は path として読む (tool-defined) | (i) path → file を読む (ii) それ以外 → inline の YAML | ci.yml の `filters: .github/ci-paths.yml` (§4.6)。pin G1 (c) が plain scalar の path だけを通し、G1 (a) が `changes` job の step の列を checkout と dorny の 2 つに pin する | ✓ (2 枝)。path の綴りは `:` も改行も含まない | no |
| paths-filter §INPUTS (file の状態、[C1]) | file が無ければ throw、regular file でなければ (`lstat`) throw (tool-defined) | (i) regular file (ii) 無い → action が失敗 (iii) dir・symlink 等 → action が失敗 | `changes` job が赤 → `ci-result` が赤 (`changes` は `ci-result` の `needs` にある)。skip にはならない | ✓ (3 枝) | no |
| paths-filter §CHANGES (一覧の出所、[C2]) | `pull_request` で `token` があれば REST API の一覧 (tool-defined) | (i) API (ii) `token` なし → git (iii) push event → git | ci.yml は `token` / `base` / `ref` を渡さない → (i)。G1 (c) が `with` の key を `filters` だけに pin する | ✓ | yes (PR の file 名) |
| paths-filter §CHANGES (rename、[C3]) | `renamed` を新旧 2 つの名前に展開 (tool-defined、source だけ) | (i) rename (ii) それ以外 | replay の fixture は同じ endpoint の一覧を同じ規則で展開して作る (§5.2)。record に rename があれば replay が測る | ✓ (測定は fixture に rename の record がある時だけ) | yes |
| paths-filter §MATCHING (quantifier、[C4]) | `picomatch(pattern, {dot: true})`、既定は `some` (tool-defined) | (i) `some` (ii) `every` / 除外つき (input で切り替え) | G1 (c) が `predicate-quantifier` を渡さないことを pin。`outputs` は any × any | ✓ | yes |
| picomatch §MATCHING (glob 記号の無い pattern、[C5]) | 同じ文字列にだけ当たる (tool-defined) | 完全一致 | `matches` の 1 形目。**未測定** → S3 の mutant「完全一致を外す」が replay で食い違うかを測る (食い違いが 0 件なら S2 の行で殺す) | ✓ | yes |
| picomatch §MATCHING (`<dir>/**`、[C5]・[C6]) | `<dir>/` で始まる path に当たる。当たらない条件 2 つ (line terminator、`.` / `..` の segment)。`<dir>` そのものと空の segment には当たる | (i) `<dir>/` の下で条件の中 (ii) 条件の外 (iii) `<dir>` そのもの (iv) 空の segment (`<dir>//x`) | `matches` の 2 形目 = `<dir>/` で始まるか `<dir>` そのもの。(ii) は `irregular` が名指し、P0 が tracked な path から締め出す。(iii) は `matches` も true で、dorny と構造で一致する (r1 Step 4.5 MIN-N2、§4.3。S2 の `crates` の行が pin)。(iv) は両者とも true で、`irregular` が名指す (git が作れない名前、§4.3) | ✓ + measured: M4 (40/40、prefix を外すと 18 不一致)。(ii)〜(iv) は umbrella §0.5 の [C6] の表 (picomatch 2.3.1 単体)。dorny の bundle の中で同じかは E4 の情報の行 | yes |
| paths-filter §OUTPUTS ([C8]) | key ごとに文字列 `'true'` / `'false'` (tool-defined) | key ごと | ci.yml の `if:` は `== 'true'` (不変)。key の集合は G1 (d) / G3 が pin | ✓ | no |
| paths-filter §VERSIONS (動く tag、[C7]) | `v4` は patch で動く (measured) | (i) major の bump (ii) patch の移動 (tag の文字列は変わらない) | ci.yml は tag でなく commit の SHA (`ceb8a2b8f2d89434be7ff52d3de7ec3738c5cc9d`、`v4.0.3`) を書く (PM 1688 Q-a1)。(i) も (ii) も `uses` の文字列を変える bump (Dependabot の PR) としてだけ入り、G1 (b) が「ci.yml の SHA == E4 の record の SHA」で赤にする → E4 をやり直して record を替えるまで赤 (§4.5)。tag の移動は ci.yml に届かない | ✓ | no |
| git §OPTIONS (git-ls-files(1)、`-z`、[C9]) | tracked な全 path を NUL 区切り・quote なしで出す (tool-defined) | (i) 成功 (ii) 失敗 / 0 本 | complement の母集団 (§4.4)。(ii) は赤 (0 本を「全部分類済み」と読まない)。同じ母集団で P0b が E4 の true の probe の前提 (その名前が tracked でない) を pin する | ✓ + measured: 8bba459a で 2122 本 (`git ls-files \| wc -l`)、改行を含む path は 0 本 (§3.1) | yes (tracked な path) |
| github-actions §USES (local action) | `uses: ./<dir>` は repo の中の action を走らせ、その metadata の file は `<dir>/action.yml` か `<dir>/action.yaml` (tool-defined、GitHub の文書。版は無い) | (i) `action.yml` (ii) `action.yaml` (iii) どちらも tracked でない | P3 の閉包 (§4.4): job の text の `uses: ./<dir>` を (i) か (ii) の file の text で広げ、composite の step の `uses: ./…` も推移的に辿る。(iii) は赤 (読めない action を「名指しなし」と読まない)。名前の読み違いは (iii) の赤の側に倒れる | ✓ + measured: 8bba459a の local action は 2 本で、どちらも `action.yml` (`git ls-files .github/actions`) | no |
| rust §MACROS / §MODULES (std の `include_bytes!`・`include_str!`・`include!`、Reference の modules の「The path attribute」) | 引数の path は「the current file」から、`#[path]` は「the directory the source file is located」から解く (tool-defined)。inline module の中の `#[path]` はそれより深い dir から解く | (i) 相対 path (ii) `concat!(env!("CARGO_MANIFEST_DIR"), …)` で組んだ絶対 path (iii) inline module の中の `#[path]` | P4 の base (§4.4): (i) は file の dir、(ii) は manifest の dir、(iii) は file の dir (本当の base より浅いので、段数の上限が小さく厳しい側に倒れる) | ✓ + measured: 8bba459a で (i) 27 件、(ii) 3 件 (§3.1) | no |
| cargo §TEST (「Working directory of tests」) / §BUILD-SCRIPTS | unit・integration test の working directory は「the root directory of the package the test belongs to」、build script の current directory は「the root directory of the build script's package」(tool-defined、cargo 1.99.1) | (i) unit / integration test (ii) build script (iii) doc-test (compile は workspace の root、実行は package の root) | P4 の base: 実行時に開く literal と `Cargo.toml` の `path =` は最も近い manifest の dir。(iii) の doc-test の code は doc comment の中にあり、P4 は comment を読まない → §8 の R1 | ✓ (iii) は R1 | no |
| cargo §WORKSPACES (`members`) | `members` は manifest を持つ dir の列で glob を許す。workspace の dir の中の path dependency は自動で member になる (tool-defined、cargo 1.99.1) | (i) `members` の entry (ii) 自動の member (path dependency) | P1c (§4.4): (i) の各 entry が `crates/` で始まる。(ii) は manifest を要るので、prefix で除外した dir の下に `Cargo.toml` が無いことで覆う | ✓ + measured: 8bba459a で 55 entry、すべて `crates/` で始まり glob は無い (§3.1) | no |
| python §AST (`ast.parse` の `feature_version`) | `feature_version=(3, 9)` は、parser が版で分ける文法だけを 3.9 として拒否する (measured、3.15.2) | (i) 3.10 以降の文法で parser が版を見るもの (`match` 文) → `SyntaxError` (ii) parser が版を見ないもの (括弧で囲んだ複数の `with`) と library・実行時の差 → 通る | S10 (§5.1): `scripts/ci_paths.py` の source を (3, 9) で parse する。(ii) は PR-b の E-py (3.9.6 で `ci_scope.py` が `ci_paths.py` を import して呼ぶ最初の run) と、その run を 2 file の sha256 に結ぶ S11 (PR-b plan §5.1) が受ける | ✓ + measured: 3.15.2 で `match` は拒否、括弧の `with` と `int \| None` の注釈は通る (§3.1) | no |
| python §BUILTINS (`open` の `encoding`・`newline`) | `newline=None` (既定) は読む時に `\r\n` と `\r` を `\n` に変換し、`newline=""` は変換しない。`encoding="utf-8"` は decode できない byte で `UnicodeDecodeError` (tool-defined + measured: 3.15.2 と 3.9.6 で、CRLF の file を既定で読むと `\n` に、`newline=""` では `\r\n` のまま。`\xff` を含む file は `UnicodeDecodeError`、2026-12-10) | (i) LF だけ (ii) CRLF (iii) UTF-8 でない byte (iv) file が無い | `read_filters_file(path)` (§4.1・§4.2): `open(path, encoding="utf-8", newline="")` で読み、`read_filters` に渡す。(iii)・(iv) は `FilterError` (path を名指す) に替える。(ii) は `read_filters` が行を名指して拒否する (S1) | ✓ | no |

表の外 (節を持つ文書が無い事実):

- **GitHub Actions の gate**: `check` / `feature-profiles` / `deny` の `if:` は `needs.changes.outputs.<output> == 'true' || github.event_name == 'push'`、`ci-result` は skipped を passed と数える (ci.yml の `ci-result` の comment)。この PR はこの 3 行を変えない。G2 が文字列を pin する。
- **PIN_FILES の閉包** (`scripts/python_suites_fixtures.py` の `PIN_FILES`、`scripts/test_python_suites_driver.py` の P6): pin layer の helper (`scripts/python_suites_readers.py`) を import する file は pin file でなければならず、pin file が import する `scripts/` の module も pin file でなければならない。この PR は `PIN_FILES` を広げない → ci.yml を読む pin (G1〜G3) と E4 の record は `scripts/test_python_suites_ci.py` に置き、filter file は既存の `_YamlSubset` で読む。`scripts/ci_paths.py` を import する control (S・P) は pin layer の外の 2 本に置く。P3 は `GATES` を import できないので、job の key を ci.yml の `if:` から導出する (§2 の J1 × J3)。

**Breadth**: K=7 (paths-filter、picomatch、git、github-actions、rust、cargo、python。どれも preflight に未登録の label)、M=16 (draft 7 で python §open の行を足した。label は増えない)。
**Split decision**: 単一 PR (終端の単位、umbrella §5.4)。filter の移設・reader・matcher の証拠・complement は「定義と分類の軸」の 1 つの変更で、reader だけ・file だけを先に入れると検査の無い定義か、読むものの無い検査が main に乗る。r1 で K が 3 から 7 に増えたのは、同じ軸の検査 (P1c・P3・P4・S10) が読む tool の事実を行にしたためで、軸は増えていない — label ごとに分けると、検査がそれの読む事実と別の PR に乗る。**K は道具の label の数で、不変の軸は J1 / J3 の 1 つ** (preflight の SPLIT-DEFAULT は PM 1689 (1) が 1 本のままと決めた、2026-12-10)。先例: PM 1583 (SPLIT 系の判定でも、分けると混ざった中間の状態が残るなら 1 本。`/Users/kazuaki/repos/send.sh/elidex-pm-trial/PORTFOLIO-2026-10-26.md:680`)。分けた先例の PM 509 (`/Users/kazuaki/repos/send.sh/elidex-pm-trial/PORTFOLIO-archive-2026-W45.md:393`) と PM 1019 (`/Users/kazuaki/repos/send.sh/elidex-pm-trial/PORTFOLIO-archive-2026-W48.md:234`) は不変の軸が本当に別だった場合で、ここは当たらない。

### §3.1 測定 (2026-12-10、8bba459a)

- **M4**: umbrella §0.5 の下の段。
- **tracked な path**: 2122 本。改行を含む path は 0 本 (`git ls-files -z | tr '\0' '\n' | wc -l` と `git ls-files | wc -l` が同じ)。filter に当たらない path は `.claude/` 103、`docs/` 319 (この branch の plan を除いた数)、`scripts/` 22、root 9、`.github/` 1 (`.github/dependabot.yml`) (§4.2 の列を当てた scratch の Python、`config` に `crates/**` を足した後の列で)。
- **gate された job が名指す tracked path (P3、job ごと・推移的)**: probe = `/private/tmp/claude-501/-Users-kazuaki-orca-workspaces-elidex-wt-aiii/48b8fce7-eadc-4f35-a0c6-64266e74139c/scratchpad/an4p3/p3.py` (`git show 8bba459a:<path>` で読み、§4.4 の P3 の定義を当てる。この PR の filter の列で)。`check` (`rust`) 3 本 = `.github/actions/pinned-rust-toolchain/action.yml`、`rust-toolchain.toml` (その action.yml:3 の `description`)、`scripts/check-fixture-boundary.sh` (この script の text は tracked path を名指さない)。`feature-profiles` (`rust`) 2 本 = 先の 2 本。`deny` (`config`) 3 本 = `.github/actions/pinned-cargo-deny/action.yml`、`.github/actions/pinned-rust-toolchain/action.yml`、`rust-toolchain.toml`。**既知の hit**: `config` に toolchain file を足す前の列では `deny` × `rust-toolchain.toml` の 1 件が当たらない (r1 IMP-1 の例)。足した後は 0 件。draft 3 の形 (ci.yml 全体と `.github/actions/` の 2 file、1 段) では 11 本で、当たらない 3 本 (`.tool-versions`、`scripts/python-suites.sh`、`scripts/trip-wires.sh`) は ungated の job の text から来ていた — job ごとに読むと ungated の job の text は読まないので、この 3 本は名指されない (同じ probe の末尾の行)。名前の認識を §4.4 の形 (先頭の `./` と、`.` か `}` の後の `/` を境界にする、r1 Step 4.5 MIN-N4) に広げて測り直しても、job ごとの 8 本は同じ (probe = 同じ dir の `p3n.py`、`python3 p3n.py 8bba459a --toolchain-in-config` — 第 1 引数が base)。**`$IDENT` / `${…}` / `$(…)` の後の `/` も境界にして** (r1 Step 4.5 round 2 N-1) 測り直しても、job ごとの 8 本は同じ (probe = 同じ dir の `p3d.py`、`python3 p3d.py 8bba459a --toolchain-in-config`、Python 3.15.2。`--no-dollar` を足した対照も同じ 8 本)。gate された閉包には `$…/` の形が無い (この repo の idiom `"$root/scripts/…"` は ungated の script にある)。**既知の hit** (式が当たることの対照、同じ dir の `p3dctl.py 8bba459a`): tree 全体の `.sh`・`.yml`・`.yaml`・`.toml` で、`$` の形の後の `/` で初めて名指しになる tracked path は 8 件 — `scripts/ci-lock.sh` → `scripts/ci_lock.py` (`exec python3 "$root/scripts/ci_lock.py" "$@"`、`scripts/ci-lock.sh:36`)、`scripts/python-suites.sh` → `scripts/python_pin.py`・`scripts/python_suites_driver.py`、`scripts/trip-wires.sh` → 2 件、`scripts/doc-changed.sh` → `Cargo.toml` (`"$crate_dir/Cargo.toml"`、root の `Cargo.toml` ではない — 赤の側に倒れる読み違いで、`Cargo.toml` は `rust` にあるので PR-b の P3 (a) でも当たる)、`.claude/tools/` の 2 件。どれも gate された job の閉包の外。`"$ROOT/crates/…"` の形は `.claude/tools/` の trip-wire に在る (`.claude/tools/native-ctor-guard-trip-wire.sh:35` 等。指すのは dir で、tracked path ではない)。
- **`crates/` は `crates/` の外を読まない (P4)**: probe = 同じ dir の `p4b.py` (`crates/` の下の tracked な `.rs` の string literal と `Cargo.toml` の値を、§4.4 の P4 の定義で分ける)。`../` を含む literal は 48 件: (i) file の dir を base にするもの (相対 path の `include_*!` と `#[path]`) 27 件、最大の段数 3 (`crates/core/elidex-render/src/builder/tests/basic.rs:489`、`paged.rs:304`・`:382` の `include_bytes!`、file の dir の深さ 5)、(ii) `env!("CARGO_MANIFEST_DIR")` の後に concat した `include_bytes!` 3 件 (`crates/layout/elidex-layout-block/src/block/tests/fragmentation_advanced.rs:762`、`…/inline/tests/inline_flow/fragment.rs:506`、`crates/layout/elidex-layout-multicol/src/tests/fill.rs:72`、どれも段数 2 = manifest の深さ 2 で、`crates/` に着く境界)、(iii) manifest の dir を base にするもの 18 件 (`Cargo.toml` の `path =` 15 件、`.rs` の 3 件は JS の regex `/../g` と prose で、段数 1)。深さを超えるものは 0 件。**k を正味の上り (§4.4 の P4、r1 Step 4.5 MIN-N5) で測り直すと** (probe = 同じ dir の `p4c.py`、2026-12-10、Python 3.15.2): 段数 1 以上の literal は 46 件。(i) 27 件と (ii) 3 件は段数も同じ。(iii) は 16 件 = `Cargo.toml` の `path =` 15 件と、`..` だけの文字列 1 件 (`crates/core/elidex-render/src/builder/tests/inline_flow/bidi.rs:505`、段数 1)。上の (iii) の `.rs` 3 件 (`crates/script/elidex-js/src/vm/tests/tests_crypto/aes.rs:13`・`…/tests_crypto/derive.rs:12`・`crates/shell/elidex-shell/src/app_history_phase_sep_tests.rs:337`) は `../` の前に降りる segment を持ち、正味の上りは 0。深さを超えるものは 0 件のまま。**`{`・`}`・`$` を含む segment を深さを動かさない placeholder として測り直すと** (r1 Step 4.5 round 2 N-2、probe = 同じ dir の `p4d.py`、`python3 p4d.py 8bba459a`、Python 3.15.2): 段数 1 以上の literal は 46 件のままで、内訳も同じ (`--placeholder-is-level` を足した旧の形と出力が一致)。`..` の segment と placeholder の segment を両方持つ literal は 0 件。深さを超えるものは 0 件。**全部を manifest から測ると** (i) の 3 件 (basic.rs:489、paged.rs:304・:382) が誤って赤になる。doc comment の中の `../` の連なりは 1 行 (`crates/dom/elidex-dom-api/src/range/live.rs:49`、`//!` の prose で段数 8、doc-test ではない。`git grep -n -P '^\s*//[/!].*\.\./' 8bba459a -- 'crates/**/*.rs'`。対照: 同じ式の前半 `'^\s*//[/!]'` は `crates/core/elidex-ecs/src/lib.rs` で 11 行) — P4 は comment を読まないので当たらない。`.github/`・`mise.toml`・`deny.toml`・`docs/`・`scripts/`・`.claude/` を path として読む literal は 0 行 (`CLAUDE.md` の語が doc comment に 1 行)。`CARGO_WORKSPACE_DIR` / `workspace_root` は 0 行。
- **cargo の入口の置き場 (P1c)**: root の `Cargo.toml` の `[workspace] members` は 55 entry で、すべて `crates/` で始まり glob は無い。`[patch]` は無く、`crates/` の外を指す `path =` も無い (`git show 8bba459a:Cargo.toml` を `tomllib` 相当の scratch の Python で読んだ)。`.claude/` と `docs/` の下の tracked な `*.rs` と `Cargo.toml` は 0 本 (`git ls-tree -r --name-only 8bba459a -- .claude docs | /usr/bin/grep -c -E '(\.rs|(^|/)Cargo\.toml)$'`。対照: 同じ式を `-- crates` に向けると 1624 本)。
- **3.9 の文法 (S10)**: pin の 3.15.2 で `ast.parse(src, feature_version=(3, 9))` は `match x:` の文を `SyntaxError` にし、`with (open(a) as f, open(b) as g):` と `x: int | None = None` は通す (`python3 -c` の 4 行、2026-12-10)。
- **`deny` と member の manifest**: `deny.toml` は `[licenses]` に private の除外を持たない (`/usr/bin/grep -n -E '^[[:space:]]*(private|\[licenses\.private)' deny.toml` は 0 行、同じ形の対照 `'^[[:space:]]*(allow|\[licenses\])'` は 4 行)。よって workspace member の `license` 欄は deny の入力で、今の `config` の列 (ci.yml :62–:75) に `crates/` の entry は無い。

### §3.2 User-input touch audit

- **PR の file 名** (GitHub の側、任意の byte 列になり得る): dorny が API から受ける。この PR は受け方を変えない (`with` に input を足さない)。
- **tracked な path** (complement の母集団): `git ls-files -z` を argv の list で起こし (`shell=True` を使わない)、NUL で割り、`os.fsdecode` で文字列にする。照合は文字列の一致と prefix だけ。`irregular` な名前は P0 が赤にする。
- **filter file の中身**: pattern として解釈されるのはここだけで、reader が文字集合を制限する (§4.2)。
- **replay の fixture** (`scripts/ci_paths_replay.json`) と **E4 の record** (`DORNY_E4_RUN`): tracked な固定の記録。実行時に network を使わない (suite は offline)。
- **tracked な file の中身** (P1c・P3・P4 が読む): 読むだけで実行しない。P3 は文字列の照合、P1c は `tomllib`、P4 は literal の字句だけ。

## §4 Design

### 4.1 変更する file

| file | 役割 |
|---|---|
| `.github/ci-paths.yml` (NEW) | filter の唯一の定義。ci.yml の inline の列を comment ごと移す (§4.2) |
| `.github/workflows/ci.yml` | `filters:` を file の path に替える。comment の更新 (§4.6) |
| `.github/actions/pinned-cargo-deny/action.yml` | comment だけ (:19–:21、「ci.yml's `config` path filter」を filter file に向ける、§4.6)。step は変えない |
| `scripts/ci_paths.py` (NEW) | reader と matcher: `FilterError`・`read_filters(text)`・`read_filters_file(path)`・`matches`・`outputs`・`irregular`。reader の入口は 2 つで、文法は `read_filters` だけが持つ (`read_filters_file` は §4.2 の末尾の薄い wrapper。PR-b の 2 つ目の版は file でなく git の blob の text なので、text の入口を今置く — PR-b の plan-review r1 Step 4.5 の R-MIN-4)。process を起こさない。Python 3.9 以上の標準 library だけ (PR-b の `scripts/ci_scope.py` (NEW、PR-b) が import し、それは `scripts/ci_lock.py` と同じ条件で走るため)。3.9 の文法は S10 が pin する |
| `scripts/test_ci_paths.py` (NEW) | S1・S2・S3・S8a・S10 (§5.1)。pin layer の外 |
| `scripts/test_ci_paths_complement.py` (NEW) | P0〜P4 と P0b・P1c と分類の表 (§4.4)。live の tree を読む。pin layer の外 |
| `scripts/ci_paths_replay.json` (NEW) | M4 の replay を固定した fixture (§5.2) |
| `scripts/python_suites_readers.py` / `scripts/test_python_suites_ci.py` | `gate_problems` (NEW)・`GATES` (NEW)・`UNGATED` (NEW) と G1〜G3 (§4.5)、E4 の record `DORNY_E4_RUN` (NEW) と `E4_EXPECTED`・`E4_PROBES`・`E4_INFO_PROBE` (NEW)。`mise_problems` は変えない。8bba459a で 605 行と 581 行 (`wc -l`) で、この PR の後も 1000 行に届かない見込み (届くなら G の pin と record を新しい pin file に置き、`PIN_FILES` に足す) |

`mise.toml`・`scripts/ci_lock.py`・`scripts/ci-lock.sh`・`scripts/ci-sweep.sh`・`scripts/doc-changed.sh`・`scripts/check-fixture-boundary.sh`・`.github/actions/pinned-rust-toolchain/action.yml`・手順の文 (skill・README・`CLAUDE.md`) は変えない。

### 4.2 filter file と文法

`.github/ci-paths.yml` の中身は、今の ci.yml :34–:75 の 2 つの key (`rust` / `config`) と entry と comment。足す entry:

- `rust` と `config` の両方に `.github/ci-paths.yml` (自分自身。`.github/workflows/**` が入っているのと同じ理由: gate を変える変更は全部を走らせる)。
- `config` に `crates/**` (PM 1685 Q1)。comment に理由を書く: workspace member の manifest の `license` 欄 (と `publish` 等、`Cargo.lock` に出ない欄) は deny の入力で、文法が 2 形なので `crates/**/Cargo.toml` とは書けない。費用は Rust の PR ごとに ubuntu の `deny` job 1 本。
- `config` に `rust-toolchain.toml` と `rust-toolchain` (r1 IMP-1、PM 1689 (2) が承認)。comment: `deny` job は `.github/actions/pinned-rust-toolchain` で toolchain を入れ、その action は rustup の読むどちらの綴りも読む (`rust` の列の同じ 2 entry の comment と同じ理由)。tracked なのは `rust-toolchain.toml` だけで、P3 がこれを `deny` について導出する (§3.1)。`rust-toolchain` は tracked でないが、足された時に `deny` が skip されないように同じ形で入れる (`rust` の列と揃える)。費用は toolchain の bump の PR ごとに `deny` job 1 本。

file の先頭の comment: この file が列の唯一の定義であること、読み手 (ci.yml の `changes` job。PR-b の後は local の `mise run ci` も)、文法が 2 形だけであること、pin の在りか (`scripts/test_ci_paths.py`・`scripts/test_ci_paths_complement.py`・`scripts/test_python_suites_ci.py` の G-pin)、entry を足す時は `scripts/test_ci_paths_complement.py` の表も同じ PR で直すこと。**file を足す時の 1 文** (r1 MIN-12): 「`scripts/`・`.config/`・`.github/`・repo の root に tracked な file を足す PR は、`scripts/test_ci_paths_complement.py` の表 (`NOT_CARGO_INPUT` / `RUST_ONLY` / `CONFIG_ONLY`) にその file の行を同じ PR で足す (足さなければ `tools` job が P1 で赤になり、直す表を名指す)」。

**文法** (`read_filters(text)` (NEW) が受け付ける全部。外は `FilterError` (NEW) で行番号を名指す):

- 行は 4 種だけ: 空行 / `#` で始まる comment (前に空白可) / key の行 `^[a-z][a-z0-9-]*:$` / entry の行 `^  - '<pattern>'$` (空白 2 つ、single quote)。tab・CRLF・double quote・quote 無し・flow の列・anchor・入れ子・行末の comment は拒否。
- `<pattern>` は 2 形だけ: **完全な path** `seg(/seg)*`、または **dir の prefix** `seg(/seg)*/**`。`seg` は `[A-Za-z0-9._-]+` で `.` と `..` は不可。よって `*`・`?`・`[]`・`{}`・`!`・`()`・`|`・`+`・`@`・`\`・空白・先頭 / 末尾の `/`・空の segment は書けない。
- key が 1 つも無い・key に entry が無い・key の重複・同じ key の中の entry の重複は拒否。

この文法の file は YAML として「key → single-quoted な文字列の列」に読める (dorny が読む形) ので、2 者が同じ file から同じ列を得る。実物の dorny がそう読むことは E4 が 1 回測る。

**file の入口** `read_filters_file(path)` (NEW): `open(path, encoding="utf-8", newline="")` で読んだ text を `read_filters` に渡すだけで、文法の判断を持たない。`newline=""` は改行を変換させないため (既定の `newline=None` は CRLF を LF に変えるので、file の読みで CRLF の拒否が効かなくなる、§3 の python §open の行)。file が無い・読めない (`OSError`)・UTF-8 でない (`UnicodeDecodeError`) は `FilterError` に替え、path を名指す (呼ぶ側が受ける例外を 1 種にする)。この PR で live の filter file を読む呼び手 (S1・S8a と complement の P1) は file の入口を使う (pin layer の `gate_problems` は `_YamlSubset` で読み、この module を import しない、§3 の表の外)。PR-b の `ci_scope.py` は作業ツリーの版に file の入口を、`refs/remotes/origin/main` の版に text の入口を使う。

### 4.3 matcher と一致の証拠

- `matches(pattern, path)` (NEW): pattern が `/**` で終われば、`path` が `<dir>/` で始まるか `path == <dir>` の時に真 (picomatch の `<dir>/**` と同じく `<dir>` そのものにも当たる、[C6] の (iii))。そうでなければ `path == pattern`。大文字小文字は区別する。
- `outputs(filters, paths)` (NEW): key ごとに「どれかの path がどれかの entry に当たる」。
- `irregular(path)` (NEW): path が JS の line terminator (U+000A・U+000D・U+2028・U+2029) を含むか、`.` / `..` だけの segment か空の segment を持つ時に真。名指す理由は 2 つで、どちらも「`matches` の答えを信用する範囲を、dorny と一致を確かめた名前の形に閉じる」:
  - line terminator と `.` / `..` の segment: `<dir>/**` について dorny は false、`matches` は true を返す (umbrella §0.5 の [C6] の (i)・(ii)、measured)。**食い違い**。
  - 空の segment (`crates//x`): dorny も true を返す (同じ表、measured) ので食い違いではない。名指すのは fail-safe のため — git は空の segment を持つ path を index にも tree にも作れない (同じ [C6] の行、measured、git 2.56.1) ので、tracked な path にも、PR-b の変更集合 (git から作る) にも現れず、名指しても判定は変わらない。
  - `matches` は prefix のまま変えず (local の側は「広く当てる」が安全な向き)、**「当たる」という答えを安全の根拠に使う所** がこの述語を先に見る: complement の P0 (tracked な path に在れば赤)、PR-b の判定 (変更集合に在れば full、PR-b plan §4.3)。
- **`<dir>` そのもの** ([C6] の (iii)、r1 Step 4.5 MIN-N2): dorny も `matches` も true。draft 4 までは `matches` が false で、それは local の側で「狭く当てる」= 危険な向きの差だった (PR-b の判定が `<dir>` という file だけの変更を skip し得る)。draft 4 は「base がその dir を持つ PR では `<dir>/` の下の削除も一覧に載る」という一覧の形の議論で差を消していたが、その議論は一覧の作り方 (GitHub の API と PR-b の git の変更集合) に依る。`matches` が `<dir>` を当てれば、一覧の形に依らず 2 者が同じ答えを出す (構造で一致)。complement では、tracked な file `<dir>` は P1 で「filter に当たる」側に入る (git は同じ commit に file `<dir>` と dir `<dir>/` を同時に持てないので、今の 3 entry (`crates/`・`.github/workflows/`・`.github/actions/`) では起きない)。

dorny との一致の証拠は 3 層 (`tools` job に node は無いので picomatch 自体は走らせない、umbrella §1 の (D)):

1. **文法の制限**で意味を自明にする (§3 の MATCHING の 3 行、[C5]・[C6])。
2. **実 PR の replay** (S3): dorny が実際に出した結果 40 件と一致し、matcher の mutant が区別される。
3. **PR 自身の run の probe** (E4): file path 形で、true と false の両方・`.` で始まる segment・prefix の境界を実物の dorny で 1 回測り、その結果を tracked な record (`DORNY_E4_RUN`) に残す。G1 (b) が ci.yml の SHA を record の SHA と結ぶ (§4.5)。

### 4.4 complement check (`scripts/test_ci_paths_complement.py`)

母集団は `git ls-files -z` (tracked な全 path)。分類の表は test の file の中の定数 (読むのはこの test だけ。entry は filter と同じ 2 形で、同じ `matches` で照合する)。

- **P0 名前**: tracked な path に `irregular` なものがあれば赤 (J2 × J3)。母集団が 0 本・`git ls-files` の失敗も赤。
- **P0b E4 の true の probe の前提 (NEW、r1 Step 4.5 round 2 N-4)**: tracked な path のどれも、E4 で true を期待する probe の pattern と情報の行の pattern (§5.3) に `matches` で当たらない。true の期待は「probe の commit 自身が足した path だけが当たる」ことに依る (§4.5 の G1 (b)) — 同じ名前が main に tracked になると、probe の commit を積まなくても true になり、E4 は pattern でなく main の中身を測る。P0b がこの前提を構造で持つ。probe の定義は `scripts/test_python_suites_ci.py` の定数 (`E4_EXPECTED`・`E4_PROBES`・`E4_INFO_PROBE`、§4.5) で、P0b はそれを import せず (pin layer の外、`PIN_FILES` の閉包を広げない、§3 の表の外) `ast` で file を parse し、3 つの代入の右辺を `ast.literal_eval` で読む。読めない・代入が無い・literal でない・`E4_PROBES` の key の集合が `E4_EXPECTED` のそれと違う、は赤 (定数が読めないことを「当たる probe が無い」と読まない)。false の probe の前提 (main に tracked でない) は P1 が持つ (§5.3 の「変更集合に依らない理由」)。今は 0 本 (§3.1 と同じ 8bba459a の tree)。
- **P1 分割**: 全 path が「`rust` か `config` の filter に当たる」か「`NOT_CARGO_INPUT` (NEW、(entry, 理由) の列) に当たる」のどちらか**ちょうど 1 つ**。どちらでもない path は赤 (新しい path は分類するまで赤)、両方に当たる path も赤。「ちょうど 1 つ」なので、filter に当たる path を含む dir (`scripts/`・`.config/`・`.github/`・root) には `<dir>/**` の除外を置けず、file ごとに書くことになる — 混ざった dir に足した file は必ず分類を通る。tracked な path に 1 つも当たらない `NOT_CARGO_INPUT` の entry も赤 (古い entry が将来の path を先取りしない)。
- **P1c cargo の入口は prefix の除外の下に無い (NEW、r1 IMP-3、tier (1))**: (a) root の `Cargo.toml` を `tomllib` で読み、`[workspace] members` の各 entry (glob を含む形のまま) が `crates/` で始まる。`members` が無い・list でない・root の `Cargo.toml` が読めない、は赤。(b) `NOT_CARGO_INPUT` の `<dir>/**` の形の entry の各々について、その下の tracked path に `*.rs` (`build.rs` を含む) も `Cargo.toml` も無い。(b) は cargo の自動の member (workspace の dir の中の path dependency、§3 の cargo §WORKSPACES の行) も覆う — member は manifest を要るので。P1 の「ちょうど 1 つ」は prefix で除外した dir の中身を見ないので、この検査が「prefix の除外は cargo の入力を飲み込まない」を構造で持つ。今は (a) 55 entry すべて緑、(b) 0 本 (§3.1)。
- **P2 cell の理由**: `rust` に当たり `config` に当たらない tracked path は `RUST_ONLY` (NEW) に、逆は `CONFIG_ONLY` (NEW) に、理由付きで載っている。tracked な path に当たらない entry は赤。
- **P3 GitHub の gate された job が名指す path は、その job の key に当たる (導出、列挙しない。r1 IMP-1・MIN-3 で job ごと・推移的に)**:
  - **job と key**: `.github/workflows/ci.yml` の `jobs:` の下の各 job (2 段の字下げの key の行で割る) のうち、`if:` の行が `needs.changes.outputs.<key> == 'true'` を含むものを gate された job とし、その `<key>` を job の key とする。G2 がこの `if:` の形を `GATES` の 3 job について pin し、未分類の job を赤にするので、G2 が緑の間、導出は `GATES` と一致する (P3 は pin layer の外なので `GATES` を import しない、§3 の表の外)。
  - **job の text の閉包**: workflow の top-level (`jobs:` より前) の行とその job の block の行から、comment だけの行を除いたもの。そこから推移的に足す: (i) `uses: ./<dir>` → `<dir>/action.yml` か `<dir>/action.yaml` の tracked な file の text (comment だけの行を除く)。どちらも無ければ赤。composite の step の `uses: ./…` も同じ。(ii) text に現れる tracked path のうち `.sh` か `.py` で終わるもの → その file の text (comment だけの行を除く)。訪れた file は 1 度だけ読む (循環しても終わる)。
  - **名指し**: 閉包の text に、前後が境界の文字列として現れる tracked path。後ろの境界は「次の文字が `[A-Za-z0-9._/-]` でない (か text の終わり)」。前の境界は「前の文字が `[A-Za-z0-9._/-]` でない (か text の始め)」、または「前の文字が `/` で、その前が `.` か `}` (r1 Step 4.5 MIN-N4)、または `/` の前の text が `$IDENT`・`${…}`・`$(…)` で終わる (`\$[A-Za-z_][A-Za-z0-9_]*`・`\$\{[^{}]*\}`・`\$\([^()]*\)`、r1 Step 4.5 round 2 N-1)」。後者で、先頭の `./` を畳んだ名前 (`bash ./scripts/x.sh`)、式の後に続く名前 (`${{ github.workspace }}/scripts/x.sh`)、shell の変数か command 置換の後に続く名前 (`"$root/scripts/x.sh"`・`"$ROOT/crates/…"`・`"$(git rev-parse --show-toplevel)/scripts/x.sh"`) も名指しに数える。`$IDENT` の形はこの repo の script の idiom で (`scripts/ci-lock.sh:36` の `exec python3 "$root/scripts/ci_lock.py" "$@"`、8bba459a)、識別子の文字は `[A-Za-z0-9._/-]` に入るので 1 つ目の条件だけでは名指しにならない。広げた境界が名指しでない字面 (`../scripts/x.sh`、repo の root でない変数の後の `"$crate_dir/Cargo.toml"` 等) を拾うのは赤の側 (当たらない path を名指して止める) に倒れる向きなので受け入れる。(i) で足した action の file 自身も名指しに数える。
  - **述語**: 名指された各 path は、その job の key の列の entry のどれかに `matches` で当たる。当たらなければ赤で、job・path・どの file の text から来たかを名指す。allow の表は持たない — ungated の job の text は読まないので、draft 3 の `UNGATED_JOB_INPUTS` (ungated の job が読む 3 本) は名指されない entry になり、消す (*One issue, one way*。残すと P1 の死んだ entry と同じ形の古い表になる)。gate された job の script の comment でない行が入力でない path を名指すことになったら、その言及を comment の行に移す (今は 0 件)。
  - 今は `check` 3 本・`feature-profiles` 2 本・`deny` 3 本がすべて当たる (§3.1。`deny` × `rust-toolchain.toml` は §4.2 の entry で当たる)。local の gate された task の側 (`mise.toml`) は PR-b が足し、同じ推移の規則を使う (PR-b plan §4.7 の P3 (a))。
- **P4 `crates/` の外を読む literal (r1 IMP-2 で base を呼び方で選ぶ)**:
  - **母集団**: `crates/` の下の tracked な `.rs` の string literal (通常と raw。comment と doc comment の中は読まない) と、`Cargo.toml` の値の string。
  - **段数 k (正味の上り、r1 Step 4.5 MIN-N5)**: literal を `/` で割り、左から正規化する — 深さ 0 から始め、`..` で 1 減らし、空の segment と `.` は変えず、`{`・`}`・`$` のどれかを含む segment も変えない (format の `{}`・`{name}`・shell の `$x` 等の placeholder は base を表すと読む、r1 Step 4.5 round 2 N-2。draft 5 の形はこれを 1 段降りる segment と数え、`"{}/../../../docs/x"` の k を 3 でなく 2 にしていた)、それ以外で 1 増やす。k は途中で届いた最も浅い深さの符号を反転したもの (負にならなければ 0)。最長の `../` の連なりでは `../../x/../../y` が k = 2 になるが、正味の上りは 3 (`..`・`..` で -2、`x` で -1、`..`・`..` で -3)。
  - **base** (§3 の rust と cargo の行): (i) `include_bytes!` / `include_str!` / `include!` の相対 path の引数と `#[path = …]` の値 → その file の dir。(ii) `env!("CARGO_MANIFEST_DIR")` の後に `concat!` された literal (`include_*!` の中を含む) → 最も近い manifest の dir。(iii) それ以外 (実行時に開く path、build script、`Cargo.toml` の `path =`) → 最も近い manifest の dir (test と build script の working directory は package の root)。
  - **述語**: base の dir の `crates/` からの深さ d (`crates/` 自身が 0) について、k > d なら赤。超える literal は読み先を filter に足したうえで、理由付きの allow に載せる。今は 0 件 (§3.1)。
  - (ii) は r1 の処分の文 (「`include_*!` と `#[path]` は file から」) を、Rust の解き方に合わせて精密にしたもの: `concat!(env!("CARGO_MANIFEST_DIR"), "/…")` の引数は絶対 path で、file からは解かれない。file から測ると深い test の file で段数の上限が緩み、r1 IMP-2 と同じ見逃しが `include_*!` の中に残る。今は 3 件で、どれも段数 2 = manifest の深さ 2 (§3.1)。
  - 字句の検査で、`.parent()` の連鎖・実行時に組む path・doc-test の code は見えない (§8 の R1)。

最初の `NOT_CARGO_INPUT` (plan-review で見る判断):

| entry | 理由 |
|---|---|
| `.claude/**` | skill と tool。読むのは ungated の `trip-wires` / `tools`。cargo の入口 (`*.rs`・`Cargo.toml`) がこの下に無いことは P1c が pin |
| `docs/**` | 文書と plan memo、`docs/plans/` の suite (`tools`)。P1c は同上 |
| `scripts/` の下の、`check-fixture-boundary.sh` 以外の各 file (8bba459a で 22 本 + この PR の NEW 4 本、file ごと) | `tools` / `trip-wires` の入口と suite、lock、sweep、この PR の reader と検査。cargo の結果を変えない。`scripts/doc-changed.sh` は local の `doc` task だけが読み、GitHub の gate された job は読まない (PR-b が local を絞る時に `rust` へ移す) |
| `.github/dependabot.yml` | Dependabot の設定。build に入らない |
| `.tool-versions` | Python の pin。読むのは `tools` |
| `.gitignore`、`.plan-z1b-consume-delta.md`、`AGENTS.md`、`CLAUDE.md`、`CONTRIBUTING.md`、`LICENSE`、`README.md`、`SECURITY.md` | 文書。`crates/` から読む literal は無い (§3.1、P4) |

`RUST_ONLY`: `.rustfmt.toml`、`.config/nextest.toml`、`mise.toml`、`scripts/check-fixture-boundary.sh` (どれも deny が読む graph も license も変えず、`deny` job の閉包に名指されない — P3)。`CONFIG_ONLY`: `deny.toml`。`crates/**` (PM 1685 Q1) と `rust-toolchain.toml` (§4.2) は両方の key に入るので、どちらの表にも載らない。

### 4.5 reader と pin (pin layer、`scripts/test_python_suites_ci.py`)

`gate_problems(text, filter_text)` (NEW、`scripts/python_suites_readers.py`。既存の `Workflow` / `_YamlSubset` を使い、2 つ目の parser を足さない) と G-pin:

- **G1 `changes` job** (G1 は umbrella §2 の J2 を「保つ」者、architect 構造 review r1 の注 2):
  - **(a) step の列 (r1 MIN-1)**: `steps` はちょうど 2 つ。1 つ目の key の集合は {`uses`} で、値は `actions/checkout@` で始まる (版は Dependabot が動かす tag のまま、§8 の slot)。2 つ目の key の集合は {`uses`, `id`, `with`} で、`id` は `filter`。E4 の probe の echo の step が残れば赤。
  - **(b) SHA と record (PM 1688 Q-a1、r1 IMP-4)**: 2 つ目の step の `uses` は `dorny/paths-filter@<sha>` の形で、`<sha>` は 40 桁の小文字の 16 進 (行末の comment `# v4.0.3` は `_YamlSubset` が読み捨てる — 行末の ` #` comment は同 class の文法の中、`scripts/python_suites_readers.py:61`)。`<sha>` は同じ file の E4 の record `DORNY_E4_RUN["sha"]` と等しい。record の形も G1 が見る: key は `sha`・`tag`・`run_id` (正の int)・`date` (ISO 8601 の日付)・`log_sha` (その run の log の「Download action repository 'dorny/paths-filter@…'」の行の SHA)・`observed` (probe の名前 → bool)・`info_newline` (§5.3 の情報の行の結果、`True` / `False` / `None` = 測れなかった。G1 は値を見ない) で過不足が無いこと、`log_sha == sha`、`observed == E4_EXPECTED` (同じ file の定数、§5.3 の 8 つの probe と期待値)。probe の pattern は同じ file の `E4_PROBES` (probe の名前 → pattern、key の集合は `E4_EXPECTED` と同じ — G1 が見る) と `E4_INFO_PROBE` (情報の行の名前・pattern・足す file の名前) に置く。P0b (§4.4) がそれを `ast` で読み、true の probe の前提を pin する。**`E4_EXPECTED` は変更集合に依らない** (r1 Step 4.5 IMP-N1): true を期待する probe は probe の commit 自身が足す path だけを指し、false を期待する probe は main に tracked でない path だけを指す (§5.3)。だから、SHA を替える Dependabot の PR (ci.yml だけを変える) に同じ probe の commit を積んで E4 をやり直しても、期待値は同じで、record の `sha`・`tag`・`run_id`・`date`・`log_sha`・`info_newline` だけが替わる。`E4_EXPECTED` を書き換える PR は probe の形を変える PR で、§5.3 の理由を同じ commit で書き直す。
  - **(c) `with`**: key は `filters` だけ (`predicate-quantifier`・`token`・`base`・`ref` は照合か変更集合の意味を変える、[C2]・[C4])、値は plain scalar の `.github/ci-paths.yml` (block scalar = inline の列は赤)。
  - **(d) `outputs`**: key は `GATES` の output の集合と一致し、値は `${{ steps.filter.outputs.<key> }}`。
  - **G1 が赤にするもの**: SHA を変える変更はすべて — major の bump も、bundle された picomatch の更新を含む patch の bump も (Dependabot の `github-actions` の更新は SHA と comment を書き換える PR として来る、`.github/dependabot.yml`)。その PR は E4 をやり直し、record を新しい run で置き換えて通す (直すまで `tools` が赤)。SHA は test の中に 1 度だけ現れる (record の中)。G1 は record と比べ、別の定数を持たない。tag の移動 ([C7]) は ci.yml に届かないので、何もしなければ何も変わらない。SHA の pin はこの action 1 つだけ: matcher の一致 (J2) の証拠が dorny の特定の実装に対するもので、この action だけが tier (1) の主張の一部だから。ci.yml の他の action は tag のまま (変換は slot `#11-ci-actions-sha-pin`、§8)。
  - **record の置き場と形 (r1 IMP-4 で designer に委ねられた選択)**: `scripts/test_python_suites_ci.py` の module の定数 `DORNY_E4_RUN` (dict) と `E4_EXPECTED` (dict)。理由: (1) 先例が同じ形 — `scripts/test_python_pin.py:54` の `REAL_OLD_RUN` は実物の run の記録を、それと比べる control (`control_N17`、:548) と同じ file の定数に置き、変わったら「record a new run」で赤にする。(2) 比べる側 (G1) と同じ file に置くと、SHA は 1 箇所にだけ在る (G1 の定数と record が 1 つになる)。(3) 別の file (JSON 等) にすると、reader と complement の表の行 (`scripts/` か `.github/` の新しい tracked file) が要り、record と比べる側が離れる。ci.yml の行末の comment に run id を書く形は、`_YamlSubset` が comment を読み捨てるので比べられない (読むには 2 つ目の parser が要る)。`DORNY_E4_RUN` の直前の comment に、probe の commit の作り方 (§5.3 の、足す file 4 本 — `ci-paths-probe/plain.txt`・`.ci-paths-probe/name.txt`・`scripts/.ci-paths-probe/.dot`・`e4-newline-probe/` の下の改行を含む名前の 1 本 — と、probe の key と pattern は `E4_PROBES`・`E4_INFO_PROBE` にあること) と「SHA を替える PR はこの commit を積んで E4 をやり直し、record を置き換える」を書く — やり直す人が plan を開かずに同じ probe を作れるように。
  - **順序**: E4 の run (probe の commit) → probe の commit を取り除く → record の commit (run id・log の SHA・結果を書く)。record の commit は E4 の run の後にしか書けない (run id がそれまで無い) ので、PR の途中の head では G1 (b) が赤で、record の commit で緑になる。final head はその後。
- **G2 全 job の分類**: `GATES = {"check": "rust", "feature-profiles": "rust", "deny": "config"}` (NEW) の各 job は `needs` が `changes`、`if` が `needs.changes.outputs.<output> == 'true' || github.event_name == 'push'` と完全一致。`UNGATED = ("trip-wires", "tools")` (NEW) は `needs` も `if` も持たない。`changes`・`ci-result`・`GATES`・`UNGATED` で全 job を尽くす (新しい job は分類するまで赤)。
- **G3 key の一致**: live の `.github/ci-paths.yml` を `_YamlSubset` で読んだ top-level の key の集合 == `GATES` の output の集合。

pin layer の外 (`scripts/test_ci_paths.py` の S8a): `read_filters_file` で読んだ live の file の全 key に、filter file 自身の path が当たる。

### 4.6 ci.yml と action の comment (prose の diff)

- `changes` job: `uses: dorny/paths-filter@v4` (:30) を `uses: dorny/paths-filter@ceb8a2b8f2d89434be7ff52d3de7ec3738c5cc9d # v4.0.3` に替える (SHA は `gh api repos/dorny/paths-filter/git/ref/tags/v4.0.3` の `object.sha`、`object.type` は `commit` = lightweight tag で dereference は要らない、2026-12-10 に読んだ。`…/tags/v4` も同じ SHA)。`filters: |` と inline の列 (:33–:75) を `filters: .github/ci-paths.yml` の 1 行に替える。前に comment: 列と entry ごとの理由は `.github/ci-paths.yml` にあること、file の文法は 2 形だけで pin は `tools` job (`scripts/test_ci_paths.py` / `scripts/test_ci_paths_complement.py` / `scripts/test_python_suites_ci.py` の G-pin) にあること、`with` に input を足す前・step を足す前・action の版を変える前にその pin を読むこと、この action だけが SHA で pin されている理由 (照合の一致の証拠がこの実装に対するもので、SHA を変える PR は E4 をやり直して `DORNY_E4_RUN` を置き換える — probe の作り方は `DORNY_E4_RUN` の comment にある。G1 が SHA を record と比べるので、やり直すまで `tools` が赤。他の action は tag のまま、slot `#11-ci-actions-sha-pin`)。「local の `mise run ci` が同じ file を読む」の 1 文は PR-b が足す (この PR の時点では偽)。
- `tools` job の comment:
  - Timeout の段に、この PR の run の測定と再導出の 1 行を足す (member を 2 本足すので。規則は同 comment)。この PR の member は wall-clock の待ち (`timeout=`・`time.sleep`・readiness loop) を持たない (起こす process は `git ls-files` の 1 回だけ) ので、同 comment の第 2 節 (待ちを持つ member の記録) は当たらない。
  - 「Members are found, not listed」の段の後に pointer を 1 つ足す (r1 MIN-12): `scripts/test_ci_paths_complement.py` (tracked な全 path の分類) の名前と、§4.2 の「file を足す時の 1 文」と同じ文。
- `.github/actions/pinned-cargo-deny/action.yml` の :19–:21 (r1 IMP-8): 「A bump also re-checks ci.yml's `config` path filter, which lists the paths this version searches for its config」を「A bump also re-checks the `config` list in .github/ci-paths.yml (the one definition of the path filter), which lists the paths this version searches for its config」に替え、続く「add them there, or a PR touching only such a file skips `deny`」は残す。step は変えない (この file は `.github/actions/**` で両方の key に当たり、変える PR は全部を走らせる)。
- gate の `if:`・`trip-wires` / `tools` / `ci-result` の step は変えない。

## §5 Tests (Supported-surface: どの coverage が何を守るか)

### 5.1 control

共通: process を起こすのは P0〜P4・P0b・P1c の `git ls-files -z` だけ。live の tree を読むのは S1 / S8a / S10 / P0〜P4 / P0b / P1c / G1〜G3 の live の 1 件ずつで、赤の側はすべて合成した入力。各行の「既知の hit」は、検査が実際に当たる入力 (実在のものがあれば実在) で、緑が「何も見ていない」でないことを示す。

| # | control (member) | 殺す mutant |
|---|---|---|
| S1 文法 (`scripts/test_ci_paths.py`) | live の file が読める。拒否の表: `*.rs`、`a/*`、`a/**/b`、`**`、`a?`、`[ab]`、`{a,b}`、`!a`、`/a`、`a/`、`./a`、`a/../b`、`a//b`、空白入り、double quote、quote 無し、flow の列、anchor、入れ子の key、tab、CRLF、行末の comment、key の重複、entry の重複、空の key、key 無し — それぞれ `FilterError` で行番号が合う。**2 つの入口 (R-MIN-4)**: live の file で `read_filters_file(path)` == `read_filters(同じ file の text)`。合成の file で: CRLF の行を持つ file → `read_filters_file` も `FilterError` で行番号が合う (text の入口と同じ答え)、`\xff` を **comment の行に** 持つ file (他の行は文法どおり) と無い path → `FilterError` で、その message が path を名指すことを assert する。**既知の hit**: 同じ CRLF の text を `read_filters` に直接渡すと赤 (文法の拒否が効いていることの対照) | reader が未知の行を読み飛ばす / glob 記号を通す / 重複を黙って畳む。**入口の mutant 1**: `read_filters_file` が既定の `open(path)` (`newline=None`) で読む — CRLF の合成の file が緑になる。**mutant 2**: decode を `errors="replace"` にする — `\xff` が comment の行の中で置換文字になって file が読めてしまい、`FilterError` が出ずに殺される (`\xff` を entry の行に置くと、置換文字が文法の拒否で `FilterError` になり、行番号を名指す message としてしか区別できない — comment の行に置き、path を名指す assert を足したのはそのため。PR-b の r1 Step 4.5 round 2 の N-MIN-8)。**mutant 3**: `read_filters_file` が文法の一部を自分で持つ (例: 行を `strip()` してから渡す) — CRLF と行末の空白の合成で 2 つの入口の答えが割れる |
| S2 境界の表 | `crates/**` × {`crates/a/b` ✓、`crates/.x/.y` ✓、`crates` ✓ ([C6] の (iii)、dorny も true、r1 Step 4.5 MIN-N2)、`crates-x/a` ✗、`cratesx` ✗、`crate` ✗、`a/crates/b` ✗}、`Cargo.toml` × {`Cargo.toml` ✓、`Cargo.toml.orig` ✗、`x/Cargo.toml` ✗、`cargo.toml` ✗}、`.github/workflows/**` × {`.github/workflows/ci.yml` ✓、`.github/dependabot.yml` ✗}、any × any (2 key × 複数 path)。**[C6] の名前**: `crates/a` と `b` の間に LF・CR・U+2028・U+2029 のどれかを置いた 4 つの名前と、`crates/./x`・`crates/../x` は `irregular` が真 (dorny は false、食い違いの側)。`crates//x` も `irregular` が真だが、dorny も true (食い違いではない。git が作れない名前を fail-safe に倒す側、§4.3)。対照: `crates/.x/y`・`crates/a..b/c`・`crates/...` は偽。`matches` はこれらに prefix のまま答える (その答えを使う側が `irregular` を先に見ることを P0 と PR-b の S5 が pin する) | prefix が `/` の境界を見ない / `<dir>/**` が `<dir>` そのものを落とす (`crates` が ✗ になる) / `<dir>` そのものを `<dir>` の文字列の前方一致で当てる (`cratesx` が ✓ になる) / 完全一致が prefix や basename で当たる / 大文字小文字を畳む / `irregular` が 4 つの line terminator のどれかを落とす・`.x` を `.` と混同する・空の segment を落とす |
| S3 replay (実 PR) | `scripts/ci_paths_replay.json` の全 record (PR 番号、file の列、その時の filter の列、観測された `rust` / `config`) で `outputs` が観測と一致。record の file 名に `irregular` なものが無いこと。**非空虚**: test の中の mutant matcher の各々が 1 件以上の record で食い違うこと — prefix を外す (M4 の対照で 18 件)、完全一致を外す、key を取り違える (`rust` の列で `config` を答える)、path の any を all にする、entry の any を all にする。食い違いが 0 件の mutant が出たら、その mutant を殺す行を S2 に足す (replay が殺せない mutant を緑のまま残さない) | 上の 5 つ。fixture が空・1 種類の結果だけ、も赤 (true と false の両方が各 key にあること) |
| S8a 自分自身 | §4.5 の末尾 | filter file の自分の entry をどちらかの key から外す |
| S10 3.9 の文法 (NEW、r1 IMP-5、tier (1)) | `ast.parse(scripts/ci_paths.py の source, feature_version=(3, 9))` が通る (先例 `scripts/test_python_pin.py` の `control_N16`、:542–:546)。**既知の hit**: 同じ呼び方で `match x:` の文を含む合成の source は `SyntaxError` (3.15.2 で測定、§3.1) | `feature_version` を外す (合成の `match` が通る) / 読む source を別の file にする (live の file の名前を test が assert する) |
| P0〜P2 (`scripts/test_ci_paths_complement.py`) | live の tree で緑。合成した列での赤: `irregular` な path (P0)、未分類の path・二重分類・死んだ entry (P1)、cell の理由の欠落と死んだ entry (P2) | 検査が母集団を空にする (`git ls-files` の失敗を「0 本」と読む — 0 本は赤) / `rust` と `config` を取り違える / P0 を外す |
| P0b E4 の true の probe の前提 (NEW、r1 Step 4.5 round 2 N-4) | live の tree で緑 (当たる tracked path は 0 本)。**既知の hit** (述語の対照): 合成の tracked の列に `ci-paths-probe/plain.txt` を 1 本足すと `probe-plain` で赤、`e4-newline-probe/x` を足すと情報の行で赤。合成の赤: `E4_EXPECTED` の代入を消した pin file の text、`E4_PROBES` の key が 1 つ欠けた text。対照の緑: false の probe の近い名前 `ci-paths-prob/x` (どの true の pattern にも当たらない) | **mutant 1**: P0b を外す — 合成の `ci-paths-probe/plain.txt` が緑になる。**mutant 2**: true と false を取り違える (false の probe の pattern だけを見る) — 同じ例が緑になる。**mutant 3**: 定数が読めない時に空の dict として続ける — 代入を消した text が緑になる |
| P1c cargo の入口 (NEW、r1 IMP-3、tier (1)) | live の tree で緑 (55 entry、0 本)。**既知の hit** (述語の対照): (b) の述語を `crates/` に向けると 1624 本を名指す (§3.1 と同じ式)。合成の赤: `members = ["crates/a", "tools/x"]`、`members` の欠落、`docs/x/build.rs`・`.claude/y/Cargo.toml`・`docs/a/b/c.rs` を足した tracked の列 | (a) を外す / (b) で `Cargo.toml` を見ない / (b) で `<dir>/` の直下だけを見る (入れ子の `docs/a/b/c.rs` が緑になる) / `members` の欠落を緑と読む |
| P3 job ごと・推移 (NEW の形、r1 IMP-1・MIN-3、tier (1)) | live の tree で緑 (`check` 3、`feature-profiles` 2、`deny` 3、§3.1)。**既知の hit (実在)**: 8bba459a の filter の列に PR-a の `crates/**` と自分自身だけを足した列 (toolchain file を `config` に足さない) では `deny` × `rust-toolchain.toml` (from `.github/actions/pinned-rust-toolchain/action.yml`) の 1 件が赤。合成の赤: `deny` の step が `rust` にだけある script を名指す (r1 IMP-1 の例)、`deny` が使う合成の local action の text が `rust` だけの path を名指す、gate された job が名指す script `scripts/a.sh` (filter にある) の text が filter に無い `scripts/b.sh` を名指す (2 段)、3 段の鎖、`uses: ./x` で `x/action.yml` も `x/action.yaml` も無い。**名前の境界 (r1 Step 4.5 MIN-N4)**: `deny` の step の `run: bash ./scripts/b.sh` と `run: ${{ github.workspace }}/scripts/b.sh` (`scripts/b.sh` は `rust` にだけある) がそれぞれ赤。**`$` の形 (r1 Step 4.5 round 2 N-1)**: `deny` の step の `run: bash "$root/scripts/b.sh"` が赤。対照の緑: `src/scripts/b.sh` (前が英字で、その前に `$` の形も無く境界でない) は `scripts/b.sh` を名指さない。合成の緑 (対照): `tools` job の text の `.tool-versions` (ungated の job は読まない)、comment の行だけの言及、循環する 2 本の script | **mutant 1**: どれかの key に当たれば通す (draft 3 の形) — 合成の deny の例と実在の既知の hit が緑になる。**mutant 2**: local action を辿らない — 合成の action の例と実在の既知の hit が緑になる。**mutant 3**: script を 1 段で止める — 2 段の例が緑になる。**mutant 4**: ungated の job の text も読む — live の tree が `.tool-versions` で赤になる。**mutant 5**: 前の境界を「前の文字が `[A-Za-z0-9._/-]` でない」だけにする (draft 4 の形) — `./` と `${{ … }}/` の 2 つの例が緑になる。**mutant 6**: `$IDENT` の場合を落とす (draft 5 の形。`${…}`・`$(…)` は残す) — `"$root/scripts/b.sh"` の例が緑になる。ほか: comment の行の除去が実行行まで消す / 解けない `uses: ./x` を黙って通す |
| P4 base を呼び方で (NEW の形、r1 IMP-2、tier (1)) | live の tree で緑 (正味の上りで 46 件、0 件超え、§3.1)。**既知の hit**: r1 IMP-2 の例 — manifest が `crates/a/b` で、その下の `tests/deep/` に置いた合成の file の実行時の literal `"../../../docs/x"` (d = 2、k = 3) が赤。合成の赤: 同じ file の `include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../x"))`、`Cargo.toml` の `path = "../../../x"`。**正味の上り (r1 Step 4.5 MIN-N5)**: 同じ manifest (d = 2) の実行時の literal `"../../x/../../y"` (最長の連なりは 2、正味の上りは 3) が赤。**placeholder (r1 Step 4.5 round 2 N-2)**: 同じ manifest (d = 2) の実行時の literal `"{}/../../../x"` (`{}` は深さを動かさず k = 3) が赤。合成と実在の緑 (対照): `basic.rs:489`・`paged.rs:304`・`:382` (file の base、k = 3 ≤ 5)、§3.1 の (ii) の 3 件 (k = d = 2、境界)、`live.rs:49` の doc comment (段数 8、comment は読まない) | **mutant 1**: 全部を file から測る (draft 3 の形に近い) — 既知の hit が緑になる。**mutant 2**: 全部を manifest から測る — live の 3 件で live の tree が赤になる。**mutant 3**: `CARGO_MANIFEST_DIR` の concat を file の base にする — 合成の `concat!` の例が緑になる。**mutant 4**: comment も読む — live の `live.rs:49` で赤になる。**mutant 5**: k を最長の `../` の連なりにする (draft 4 の形) — `"../../x/../../y"` の例が緑になる。**mutant 6**: placeholder の segment を 1 段と数える (draft 5 の形) — `"{}/../../../x"` の例が緑になる (k = 2) |
| G1〜G3 (`scripts/test_python_suites_ci.py`) | live の ci.yml と filter file と `DORNY_E4_RUN` で `[]`。赤の fixture: inline の列、別の path、`with` に `predicate-quantifier: every` / `token: ''` / `base: main`、`uses` の版違い (tag の形 `@v4`、SHA の短縮形、大文字の SHA)、dorny の step が 2 つ / 0、checkout が後、`outputs` の key の過不足、gate の式の改変 (`!=`、`&&`、push の節の欠落)、`GATES` に無い output で gate された新しい job、`UNGATED` の job に `if:`、未分類の job、filter file の key の過不足。**G1 (a) (NEW、r1 MIN-1)**: 3 つ目の step (`run: echo …`、E4 の probe の形)、checkout の step に `with`、dorny の step に `continue-on-error`。**G1 (b) (NEW、r1 IMP-4)**: 既知の hit = ci.yml の SHA を 1 桁変えた fixture (record は live のまま) が赤 (Dependabot の bump の形)。record の側: `log_sha` が `sha` と違う、`observed` の 1 つが期待と違う、probe を 1 つ欠く、`run_id` が 0、key の過不足 | 各 fixture が対応する。G1 (b) の **mutant**: record と比べずに SHA の形だけを見る — 1 桁違いの fixture が緑になる。record の形を見ない — record の側の fixture が緑になる。G1 (a) の **mutant**: dorny の step を探すだけで列の長さを見ない — 3 つ目の step の fixture が緑になる |

source の mutant (上の「殺す mutant」の列) は、tracked な runner を置かず、実装時に 1 つずつ手で当てて赤を確かめ、PR body に表で記録する (PM 1662 / 1665)。S3 の matcher の mutant だけは純粋な関数なので test の中に常設する — fixture が効いていることの証明を fixture の隣に置く。

### 5.2 replay の fixture の作り方 (S3 の docstring に書く)

PR ごとに、file の列は dorny と同じ endpoint (`gh api --paginate repos/<owner>/<repo>/pulls/<n>/files`) から取り、`renamed` の行は [C3] と同じ規則で新旧 2 つの名前に展開する。観測は `gh pr view <n> --json statusCheckRollup` の `Check, Test, Lint*` / `Licenses & Vulnerabilities` が SKIPPED か否か。filter は merge commit の ci.yml の列 (留保は umbrella §0.5 の M4 の段)。M4 の 40 件を最初の record にする (M4 は `gh pr view --json files` で取った。最大 55 本で上限に届いていないので同じ列になる見込みだが、fixture は上の endpoint で取り直し、M4 の log と差があれば PR body に書く)。record は固定の記録で、定期的には作り直さない (文法か matcher を変える PR が足す)。replay が使うのは record の中の列で、live の列ではない (この PR が `config` に足す `crates/**` と toolchain file は record の観測と無関係)。

### 5.3 実物の境界 (実装時に 1 回ずつ、手で)

- **E4 file path 形の probe (この PR 自身の CI)**: 最終 head の前に 1 度だけ、probe の commit を積んで push する — `.github/ci-paths.yml` に probe 用の key を足し、`changes` job に output を echo する step を足し、probe の file 4 本を置く: `ci-paths-probe/plain.txt` (どの segment も `.` で始まらない)、`.ci-paths-probe/name.txt` (先頭の segment が `.` で始まる dir)、`scripts/.ci-paths-probe/.dot` (途中の segment と leaf が `.` で始まる)、`e4-newline-probe/a<LF>b` (情報の行の 1 本、下の「情報の行」。dir の名前は固定で、false の 4 つの名前・境界の probe の近い名前のどれとも前方が重ならない)。key と pattern は `E4_PROBES`・`E4_INFO_PROBE` (§4.5) が持ち、`DORNY_E4_RUN` の comment が 4 本を列挙する。期待 (`E4_EXPECTED` の 8 つ):
  - true: `probe-plain: ['ci-paths-probe/**']`、`probe-dotdir: ['.ci-paths-probe/**']`、`probe-dotleaf: ['scripts/.ci-paths-probe/**']`、`probe-exact-hit: ['.ci-paths-probe/name.txt']`。
  - false: `probe-none: ['zz-no-such-path']`、`probe-none-dir: ['zz-no-such-path/**']`、`probe-boundary: ['ci-paths-prob/**']` (足した `ci-paths-probe/plain.txt` と文字列では前方が重なるが、`/` の境界で外れる)、`probe-exact-prefix: ['.ci-paths-probe/name.tx']` (足した file の名前の、文字列としての前方)。
  - **変更集合に依らない理由** (r1 Step 4.5 IMP-N1): draft 4 の `probe-docs: ['docs/**']` → true は PR-a が `docs/` を触るから、`probe-exact: ['mise.toml']` → false は PR-a が `mise.toml` を触らないから成り立っていた — ci.yml だけを変える Dependabot の PR で E4 をやり直すと前者は false になり、G1 (b) が正しいやり直しを赤にしていた。今の形では、true の 4 つが指すのは probe の commit が足す 3 本だけで (それらの名前が main に tracked でないことは P0b が pin する、r1 Step 4.5 round 2 N-4)、どの PR に積んでも dorny の一覧 ([C2]、PR の base からの差分) に `added` として載る。3 本は main に入らない: probe の commit は record の前に取り除き (§4.5 の順序)、どれも complement の表に無いので、main に入れば P1 が赤にする。false の 4 つが指す名前は main に tracked でなく (表に無い名前は P1 が赤にし、表は実在の path にしか当たれない — P1 の死んだ entry の規則)、probe の commit も足さないので、PR 自身がその名前を足さない限り一覧に載らない。境界の 2 つ (`probe-boundary`・`probe-exact-prefix`) は、近い名前を probe の commit 自身が足すので、どの PR でも「近い名前が一覧に在るのに当たらない」形で測る (draft 4 の `probe-boundary: ['script/**']` が境界を測ったのは、PR-a が `scripts/` を触ったからだった)。よって Dependabot の SHA の bump の PR でのやり直しも同じ 8 つの値を得る (§4.5 の G1 (b))。
  - probe の間は `tools` job の G1 (a)・G3・S8a・P1 が赤になり、`ci-result` も赤 (それ自体が pin の実物の確認)。
  - **record**: run id・各 probe の観測・log の「Download action repository 'dorny/paths-filter@ceb8a2b8f2d89434be7ff52d3de7ec3738c5cc9d' …」の行の SHA・日付・情報の行の結果を `DORNY_E4_RUN` に書く。順は §4.5 の「順序」(probe の commit を取り除いてから record の commit)。PR body にも run id と結果の表を書く。
  - **情報の行 ([C6] の (i))**: 同じ probe に、名前に改行を含む file 1 本 (`a<LF>b`) だけを置いた dir `e4-newline-probe/` の `e4-newline-probe/**` (key `probe-info-newline`) を足し、結果を記録する (picomatch 2.3.1 単体では false、umbrella §0.5 の [C6] の表)。local の hook か tool がその名前を拒否したら足さずに (probe の commit が足す file は 3 本になり、`DORNY_E4_RUN` の comment にもそう書く)、record の `info_newline` を `None` にし、[C6] の (i) は bundle の中では未測定と PR body に書く。どちらの結果でも設計は変わらない (P0 は残す)。
  - 最終 head の run では `rust` / `config` がともに true (この PR は `.github/` を触る) で、`check` / `feature-profiles` / `deny` が skip されないこと — file 形が「常に false」に壊れていれば、ここで見える。
- **3.9 の確認**: この PR では手で走らせない (r1 IMP-5)。文法は S10 が毎 run で pin し、library と実行時の差は 3.9 で `ci_paths.py` を呼ぶ最初の caller である PR-b が受ける: E-py (PR-b plan §5.3) の 3.9.6 の run を、`scripts/ci_paths.py` と `scripts/ci_scope.py` の sha256 と一緒に tracked な record に残し、どちらかの file が変わると「record a new run」で赤にする control S11 (PR-b plan §5.1、r1 Step 4.5 MIN-N1。先例 `scripts/test_python_pin.py` の `REAL_OLD_RUN` と `control_N17`)。PR-a の時点で 3.9 の caller は無い。
- **pre-push**: 通常の `mise run ci` (この PR は `mise.toml` を変えないので、今の形のまま全部が走る)。`tools-test` の log の、この PR の 2 member の time 行を PR body に書く。

## §6 PR body に書くもの

1. **`config` の filter に `crates/**` と `rust-toolchain.toml`・`rust-toolchain` を足した** (GitHub の CI の filter の変更。`crates/**` は PM 1685 Q1、toolchain file は r1 IMP-1 を受けた PM 1689 (2))。2 つは同じ類の穴 — deny が読む file (member の manifest の `license` 欄、`pinned-rust-toolchain` が読む toolchain file) が deny の key に無く、その file だけを変える PR が `deny` を skip していた。Rust の PR ごとと toolchain の bump の PR で `deny` job が走るようになる。理由 (§4.2)。
2. E4 の run id・結果の表・action の commit と、`DORNY_E4_RUN` の commit。
3. source の mutant の表 (§5.1)。
4. replay の fixture の出所 (§5.2) と、M4 の log との差。
5. `tools` job の Timeout の再導出 (§4.6)。
6. dorny の step を commit の SHA (`ceb8a2b8f2d89434be7ff52d3de7ec3738c5cc9d`、`v4.0.3`) で pin したこと (PM 1688 Q-a1)。dorny の Dependabot の PR は E4 のやり直しと `DORNY_E4_RUN` の置き換えを要り、それまで G1 が赤であること。他の action は tag のまま (slot `#11-ci-actions-sha-pin`)。
7. 着地の後、`scripts/`・`.config/`・`.github/`・root に file を足す PR は `scripts/test_ci_paths_complement.py` の表に 1 行要ること (§7)。

## §7 Rollout

1. barrier は要らない: local の `mise run ci` は変わらず、lock も不変。
2. 着地の後、混ざった dir (`scripts/`・`.config/`・`.github/`・root) に tracked な file を足す branch は、main を取り込むと `tools` job (と local の `tools-test`) が P1 で赤になる。直し方は赤の出力が名指す (表と file)。filter file の先頭と `tools` job の comment が同じ 1 文を持つ (§4.2・§4.6)。driver が landing の報告でこの 1 点を PM に伝え、PM が lane に回す。`.claude/**`・`docs/**`・`crates/**` の下に足す file は表を触らない (`.claude/**`・`docs/**` の下の `*.rs`・`Cargo.toml` は P1c が赤にする)。
3. `deny` job が Rust の PR ごとと toolchain の bump の PR で走るようになる (費用は umbrella §0 の PM 1685)。
4. 互換の shim は置かない (inline の列と file の併存をしない)。
5. **slot の台帳への登録 (r1 IMP-7)**: driver の landing の報告に「slot `#11-ci-actions-sha-pin` を台帳に登録する — 行は merge commit の umbrella §8 の行から写す (owner CI/tools、trigger と Re-eval-date はその行のまま)」の 1 項を入れ、PM の landing リストで pmo が写す。先例: #927 の landing で、新しい slot `#11-local-ci-unlocked-cargo-sweep-race` の行を merge commit 6d0e8163 の plan §8 から写した (`/Users/kazuaki/repos/send.sh/elidex-pm-trial/PORTFOLIO-2026-10-26.md:1364`)。

## §8 Residuals と slot

R1〜R5 は範囲の明示で、slot を開かない。受け側を各行に書く。この PR が開く slot は 1 つ: `#11-ci-actions-sha-pin` (umbrella §8、PM 1688。trigger は次の Dependabot の `github-actions` の PR か Re-eval-date の早い方、登録は §7 の 5)。

- **R1 字句の検査の限界 (P4)**: `.parent()` の連鎖・実行時に組む path・絶対 path で `crates/` の外を読む code は P4 に見えない。doc comment の中の doc-test の code も読まない (doc-test の compile は workspace の root、実行は package の root で、§3 の cargo の行の (iii))。今は無い (§3.1 の grep。doc comment の `../` の連なりは `live.rs:49` の prose の 1 行だけ)。受け側: main の push run (gate の `|| github.event_name == 'push'` で全 job が走る、不変)。
- **R2 分類は判断 (P1 / P3)**: `.claude/**` と `docs/**` は prefix で除外している。cargo の入口 (`*.rs`・`Cargo.toml`・workspace member) をそこに置くことは P1c が赤にする (r1 IMP-3)。残るのは、それ以外の種類の file (data の file・fixture) を cargo の build か test が、P4 に見えない形 (実行時に組む path) で読む場合。P3 は script を推移的に辿る (r1 MIN-3) が、名指しが字面に出ない読み (script の中で組む path、`cargo` が暗黙に読む file) は見えない。受け側: main の push run。加えて、表の最初の中身は plan-review が読む (§4.4)。
- **R3 dorny の側**: (a) action の実装の移動: PM 1688 Q-a1 で SHA の pin にしたので、patch の移動も `uses` の文字列を変える PR としてだけ入り、G1 (b) が record と比べて赤にする (r1 IMP-4)。tag の移動 ([C7]) は ci.yml に届かない。残るのは、SHA を替える PR が E4 を走らせずに record を書き換えること (偽の run id、または別の SHA を測った run の id) — suite は offline なので run id の中身を確かめられない。受け側: その PR の review (record の run id から run の log の action の行を開ける) と main の push run。(b) PR の file 一覧は API から取る ([C2])。一覧の上限を超える巨大な PR で dorny が落とす file があっても検査は関知しない。**受け入れる理由** (r1 MIN-4): その PR でも local の pre-push の `mise run ci` は API の一覧を使わない — PR-a の時点では全部を走らせ、PR-b の後は git から変更集合を作る (umbrella §1 の (H) で API の一覧を棄却した) ので、落ちた file も local の判定に入る。merge の後の main の push run は gate を通らず全 job を走らせる。上限そのものは GitHub の API の側の値で、この program は測っていない (M4 の 40 件の最大は 55 本)。受け側: local の pre-push の run と main の push run。ci.yml の他の action (tag のまま) の SHA への変換は slot `#11-ci-actions-sha-pin` (owner CI/tools、Re-eval 2027-01-15、PM 1688)。
- **R4 replay の留保**: filter を merge commit から読んだこと、rename を含む record が無ければ [C3] が source だけのままであること (umbrella §0.5)。受け側: E4 (実物の 1 回) と、文法か matcher を変える PR が record を足す規則 (§5.2)。
- **R5 3.9 の library と実行時の差 (S10 は文法だけ)**: PR-a の時点で `scripts/ci_paths.py` を 3.9 で呼ぶ者は無いので、この PR は文法 (S10) だけを pin する。受け側: PR-b の S11 (PR-b plan §5.1。3.9.6 の run の record を `ci_paths.py` と `ci_scope.py` の sha256 に結び、変わったら赤) と、その record を作る E-py (PR-b plan §5.3)。r1 Step 4.5 MIN-N1 で、受け側を 1 回の手動の run から、file が変わるたびに赤になる record に替えた。

## §9 Exit criterion

1. `tools` job と local の `tools-test` が緑: S1・S2・S3・S8a・S10、P0〜P4・P0b・P1c、G1〜G3 と既存の pin。
2. E4 の結果が期待どおりで、PR body に run id と action の commit がある。`DORNY_E4_RUN` がその run を記録し (`log_sha == sha`、`observed == E4_EXPECTED`)、G1 (b) が live で緑。最終 head の run で `check`・`feature-profiles`・`deny` が走っている。
3. ci.yml に `rust:` / `config:` の inline の列が無く、`changes` job の step は checkout と dorny の 2 つで、dorny の `uses` が `dorny/paths-filter@ceb8a2b8f2d89434be7ff52d3de7ec3738c5cc9d # v4.0.3` (どれも G1 が pin)。`.github/ci-paths.yml` の `config` に `crates/**`・`rust-toolchain.toml`・`rust-toolchain` がある。`.github/actions/pinned-cargo-deny/action.yml` の comment が filter file を指す。
4. source の mutant がすべて赤になった記録が PR body にある。S3 の 5 つの mutant がどれも 1 件以上の record か S2 の行で殺されている。
5. draft 3 の表 `UNGATED_JOB_INPUTS` が test に無い (P3 は ungated の job の text を読まない、§4.4)。
6. `mise.toml` の diff が 0 (`git diff --stat origin/main -- mise.toml` が空)。
7. umbrella §2 の「PR-b が PR-a の終わりの状態に置く前提」の 6 点が成り立つ。

## §10 PM への問い

- **Q-a1 dorny の pin を commit の SHA にするか — 決定済み (PM 1688、2026-12-10): SHA にする。** `uses: dorny/paths-filter@ceb8a2b8f2d89434be7ff52d3de7ec3738c5cc9d # v4.0.3` (§4.6)。G1 はその SHA を E4 の record `DORNY_E4_RUN` の SHA と比べる (§4.5、r1 IMP-4 で定数を record に寄せた)。ci.yml の他の action は tag のまま。それらを SHA に変換する作業は slot `#11-ci-actions-sha-pin` (owner CI/tools、**Re-eval-date**: 2027-01-15、PM 1688) が受ける。反映した所: §3 の VERSIONS の行、§4.5 の G1、§4.6、§5.1 の G の fixture、§5.3 の E4、§6 の 6、§8 の R3、§9 の 3。umbrella §2 の J2 の「保つ」の欄に G1 (architect 構造 review r1 の注 2)。
  - (決定前の問いの記録) 草稿は `uses: dorny/paths-filter@v4` を文字列で pin し、patch の移動を R3 (a) として受けていた。lens は *Security by structure* と tier (1) → SHA、*Ideal over pragmatic* → SHA、*One issue, one way* → tag (他の action はすべて tag。ただしこの action だけが tier (1) の主張の一部なので、形が違う理由が書ける)。費用は dorny の release ごとに probe 1 回 (`v4.0.0` 以降 3 回)。推奨は SHA で、PM 1688 がそれを採った。

- **SPLIT-DEFAULT (preflight、K=7) — 決定済み (PM 1689 (1)、2026-12-10): 1 本のまま。** draft 4 はこの節に「PM に上げる問いは無い」と書いたが、preflight の SPLIT-DEFAULT は `.claude/skills/elidex-plan-review/SKILL.md:151` が止まって聞く場合で、終端の単位 (umbrella §5.4) でも breadth の警告は免除されない (r1 Step 4.5 IMP-N2)。driver が §3 の分けない理由を添えて PM に上げ、PM 1689 (1) が 1 本と決めた。理由と先例は §3 の Split decision。preflight は今も SPLIT-DEFAULT を出すが、決定済みの警告として受ける。
- **`config` に toolchain file を足す範囲 — 決定済み (PM 1689 (2)、2026-12-10): 承認。** PM 1685 Q1 の承認は `crates/**` だけで、r1 IMP-1 の帰結の `rust-toolchain.toml`・`rust-toolchain` はその範囲を越えていた (r1 Step 4.5 MIN-N3)。`crates/**` と同じ類の穴 (deny が読む file が deny の key に無い) として承認された。反映した所: §1、§4.2、§6 の 1、umbrella §2・§5.1・§5.3・§10。
- PM 1688 の番号は PM が確定と確かめた (r1 MIN-11、Step 4.5 MIN-N6)。

この版 (draft 6) で PM に上げる問いは無い: Step 4.5 round 2 の 4 件と clerical 1 件の処分は driver が決め (同じ記録の「Step 4.5 round 2」の節。gate は round 2 で PASS、0 CRIT + 0 IMP)、draft 5 の Step 4.5 の残りの処分 (IMP-N1、MIN-N1・N2・N4・N5) も driver が決めた (`/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/an4/pra-planreview-r1.md` の「Step 4.5 re-review」の節)。PM 1689 の記録は `/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/pmo-queue.md` (PORTFOLIO への反映待ち、2026-12-10)。

## §11 plan-review r1 の処分の行き先

記録: `/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/an4/pra-planreview-r1.md` (head 4dc6b054 の review と driver の処分)。

| r1 | 処分 | 行き先 |
|---|---|---|
| IMP-1 P3 は job の key を見ない | 適用 (job ごと・local action を推移的に)。帰結として `rust-toolchain.toml` (と `rust-toolchain`) を `config` に足した (MIN-2 も閉じる) | §1、§2 の J3・J1 × J3、§3 の github-actions の行、§3.1、§4.2、§4.4 の P3 と `RUST_ONLY`、§5.1 の P3、§6 の 1、§7 の 3、§9 の 3・5、umbrella §2 の J3 |
| IMP-2 P4 の base | 適用 (呼び方で選ぶ)。`concat!(env!("CARGO_MANIFEST_DIR"), …)` の引数は manifest の base とした (Rust の解き方。処分の文の精密化、§4.4 の P4 の末尾) | §3 の rust と cargo の行、§3.1、§4.4 の P4、§5.1 の P4、§8 の R1 |
| IMP-3 prefix の除外の下の cargo の入力 | 適用 (P1c) | §2 の J3・J1 × J3、§3 の cargo §WORKSPACES の行、§3.1、§4.4 の P1c と `NOT_CARGO_INPUT` の表、§5.1 の P1c、§7 の 2、§8 の R2 |
| IMP-4 SHA の変更と E4 のやり直しの結び | 適用 (`DORNY_E4_RUN`、G1 (b))。置き場と形の選択と理由は §4.5 | §2 の J1 × J2・J2 × J7、§3 の VERSIONS の行、§4.3、§4.5、§4.6、§5.1 の G1、§5.3 の E4、§6 の 2・6、§8 の R3 (a)、§9 の 2、umbrella §2 の前提 4 |
| IMP-5 3.9 の確認が手動 | 適用 (S10)。E-py をこの PR から外し、受け側を PR-b の E-py にした (S10 は文法だけを見る、§3 の python の行) | §2 の末尾、§3 の python の行、§3.1、§4.1、§5.1 の S10、§5.3、§9 の 1 |
| IMP-6 → MIN-5 [C6] の文 | 適用 | §2 の J2、§3 の `<dir>/**` の行、§4.3、§5.1 の S1・S2、umbrella §0.5 の [C6] と測定の表 |
| IMP-7 slot の登録 | 適用 | §7 の 5、§8 の冒頭、umbrella §8 |
| IMP-8 `pinned-cargo-deny/action.yml` の comment | 適用 | §0、§2 の J7・J1 × J7、§4.1、§4.6、§9 の 3、umbrella §2 の J7 |
| MIN-1 `changes` の step の列 | 適用 (G1 (a)) | §3 の [C1] の行、§4.5、§5.1 の G1、§9 の 3 |
| MIN-2 toolchain と deny | IMP-1 で閉じた | §4.2 |
| MIN-3 P3 の段数 | 適用 (推移的。PR-b の P3 (a) も同じ規則に揃えた) | §4.4 の P3、§5.1 の P3、§8 の R2、PR-b plan §4.7 と §5.1 の P3 (a)・P5 の範囲の文 |
| MIN-4 巨大な PR | 受け入れ (理由付き) | §8 の R3 (b) |
| MIN-6 [C6] の (iii) | 適用 | §3 の `<dir>/**` の行、§4.3、umbrella §0.5 の [C6] |
| MIN-7 [C1] の regular file の枝 | 適用 | §3 の [C1] の 2 行目、umbrella §0.5 の [C1] |
| MIN-8 [C5] の bundle の版 | 適用 (pin した SHA の lock で 2.3.1) | umbrella §0.5 の [C5] |
| MIN-9 [C9] と git の行 | 適用 | §3 の git の行、umbrella §0.5 の [C9] |
| MIN-10 slot の trigger | 適用 | §8 の冒頭、umbrella §8 |
| MIN-11 PM 1688 の番号 | driver が PM に確かめる | §10 の末尾 |
| MIN-12 file を足す時の 1 文 | 適用 | §2 の J3 × J7、§4.2、§4.6、§7 の 2 |

**Step 4.5 の focused re-review** (同じ記録の「Step 4.5 re-review (4dc6b054..bd54d8f1)」の節。r1 の処分 20 件はすべて attest 済み) の新規の指摘と PM 1689 の行き先 (draft 5):

| Step 4.5 | 処分 | 行き先 |
|---|---|---|
| IMP-N1 `E4_EXPECTED` が PR-a の変更集合に依る | 適用 (true は probe の commit が足す path だけ、false は main に tracked でない path だけ。理由を書いた) | §4.5 の G1 (b) と record の comment、§4.6、§5.3 の E4 |
| IMP-N2 SPLIT-DEFAULT と §10 の「問いは無い」 | PM 1689 (1): 1 本のまま | §3 の Split decision、§10 |
| MIN-N1 3.9 の受け側が 1 回の手動の run | 適用 (PR-b に N17 形の record S11) | §3 の python の行、§5.3、§8 の R5、PR-b plan §4.1・§5.1 の S11・§5.3 の E-py・§9 |
| MIN-N2 `<dir>` そのもので `matches` が false | 適用 (`path == <dir>` も真) | §3 の `<dir>/**` の行、§4.3、§5.1 の S2 |
| MIN-N3 toolchain file は PM 1685 Q1 の範囲の外 | PM 1689 (2): 承認 | §1、§4.2、§6 の 1、§10、umbrella §2・§5.1・§5.3・§10 |
| MIN-N4 P3 の名前の境界 | 適用 (先頭の `./`、`.` か `}` の後の `/`) | §3.1、§4.4 の P3、§5.1 の P3、PR-b plan §4.7 の P3 (a) (同じ関数) |
| MIN-N5 P4 の k | 適用 (正味の上り) | §3.1 (測り直し)、§4.4 の P4、§5.1 の P4 |
| MIN-N6 (= MIN-11) | 閉じた (PM が 1688 を確定と確認) | §10 |

**Step 4.5 round 2** (同じ記録の「Step 4.5 round 2 (bd54d8f1..69632ca1)」の節。8/8 attest、新規 MIN 4、gate PASS) の行き先 (draft 6):

| round 2 | 処分 | 行き先 |
|---|---|---|
| N-1 P3 が `"$root/scripts/…"` の形を名指さない | 適用 (`$IDENT`・`${…}`・`$(…)` の後の `/` も境界。合成の赤と mutant 6。今の hit は gate された閉包で 0、tree 全体で 8) | §3.1、§4.4 の P3 の「名指し」、§5.1 の P3、PR-b plan §4.7 の P3 (a) (同じ関数) |
| N-2 P4 が placeholder の segment を 1 段と数える | 適用 (`{`・`}`・`$` を含む segment は深さを動かさない。合成の赤と mutant 6。測り直しは 46 件・超え 0 件) | §3.1、§4.4 の P4 の「段数 k」、§5.1 の P4 |
| N-3 E4 の改行の probe の dir に名前が無い | 適用 (`e4-newline-probe/`。足す file 4 本を列挙) | §4.5 の record の comment、§5.3 の E4 と情報の行 |
| N-4 true の probe の前提が構造で無い | 適用 (P0b。probe の pattern を `E4_PROBES`・`E4_INFO_PROBE` に置き、P0b が `ast` で読む) | §3 の git の行、§4.1、§4.4 の P0b、§4.5 の G1 (b)、§5.1 の共通と P0b、§5.3、§9 の 1 |
| clerical `p3n.py` の引数 | 適用 (第 1 引数の base を書いた) | §3.1 |

**PR-b の plan-review r1 の Step 4.5** (`/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/an4/prb-planreview-r1.md` の「Step 4.5 (e07a0c4f..fef9465a)」の節) のうち、この plan に来るもの (draft 7):

| Step 4.5 | 処分 | 行き先 |
|---|---|---|
| R-MIN-4 reader の入口を PR-b の条件付きの設計に残していた | 適用 (今決める: `read_filters(text)` + 薄い `read_filters_file(path)`。wrapper は `newline=""` で読む — 既定の読み方は CRLF を変換して文法の拒否をすり抜けさせる、と測った。PR-b は `ci_paths.py` を触らない) | §2 の J1 × J2、§3 の python §open の行、§4.1、§4.2 の「file の入口」、§5.1 の S1、umbrella §2 の前提 2、PR-b plan §4.1 |

**PR-b の plan-review r1 の Step 4.5 round 2** (`/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/ci-tools/an4/prb-planreview-r1.md` の「Step 4.5 round 2 (fef9465a..59d34dfd)」の節) のうち、この plan に来るもの (draft 8):

| round 2 | 処分 | 行き先 |
|---|---|---|
| N-MIN-8 S1 の mutant 2 (`errors="replace"`) が `\xff` の置き場所次第で殺せない | 適用 (`\xff` を comment の行に置き、message が path を名指すことを assert する) | §5.1 の S1 |
