# repo の道具の見直し — 本体のテストと AI のミスへの備えを分ける (draft 1、2026-12-09)

**Tier (PM 1662・PM 1663)**: この plan の作業そのものは **tier (3)** (整理・時間・使い勝手)。単純さを優先し、穴は 1 行の限界として書く。plan-review・mutant の網羅・繰り返しの深い review は必須にしない。例外は **tier (1) の道具に触れる所** — F1 の whole-tree の検査、J の層の trip-wire、D の「member を黙って落とさない」pin、`CI result` の集約 — で、そこは「変えない」が既定、変える PR は engine と同じ厳密さで扱う (§5 の各 PR に書く)。

## §0 Status

**Lane**: CI/tools。**Base**: `origin/main` `636baede` (#918 の後)。**範囲**: repo の `.claude/tools`・`scripts`・`.github` (146 file、60,629 行)。global の `~/.claude/hooks` は範囲外 (PM 1665、repo の後に user と別枠で見直す)。

**測定の出所**: lane が手で測った inventory (`elidex-pm-trial/handoff/ci-tools/tooling-review/inventory-2026-12-09.md`、macOS は 3 回の中央値・J=5・head `2bdc3c48`、Linux は CI run 48129172001・J=2)。この plan の「推定」と書いた秒は測っていない (githooks の test ごとの内訳は `handoff/ci-tools/ci-speed/githooks-test-cost-proposal.md` の M1 の値を今の member の合計に比例させた)。designer が自分で確かめたのは: wrapper が `--self-test --mutants` を呼ぶこと (`test_plan_memo_umbrella_check.py:40`)、`pre-push` の header の規則 (II1〜II9、step 0)、`shim.sh` の最初の 5 行、`H_M = 20.0` (`python_suites_fixtures.py:279`)、member が 23 本であること (`git ls-files ':(glob)**/test_*.py'`)。

**user の決定 (PM が中継したもの)**:

- **PM 1662 / 1663** — test / CI の道具は 3 段: (1) 壊れると engine の欠陥の見逃しに直結 → engine と同じ厳密さ、(2) 偽の赤 → 中くらいに直す、(3) どちらでもない (後始末・使い勝手・signal) → 一番単純な形、穴は 1 行の限界、plan-review・mutant の網羅・繰り返しの深い review は必須にしない。道具の plan は最初の行に tier を書く。
- **PM 1663** — python-suites の全 member と githooks の test の行列の表: 時間、守っている段 (engine の test か道具の test か)、(3) だけを守る重いもの (mutant の網羅・hang を kill する pin・組み合わせの行列) の削り方と削れる秒。→ §3・§2。
- **PM 1664** — githooks の test は tier (2)/(3)。早めの網であって、最後に止めるのは main-protection と CI。**残す**: hook の規則ごとに「止めるべきものを止める」1 本と「通すべきものを通す」1 本、その環境の bash 1 つで。**やめる**: 継承した shell の状態の行列 (H12: BASH_ENV / SHELLOPTS / exported function …)、bash の版ごとの繰り返し、mutant を殺す test (HM の系列)、3 s の slow の run。これは PM 1648 / 1649 の P1〜P4 の順と中身を**置き換える**。always-run は保つ。python-pin PR-2a plan §6 の H12 も同じ方針に改める (この commit で改訂注記を入れた)。
- **PM 1665** — 範囲を repo の道具全部に広げる。原則 (user): 「テストは elidex 本体に対して行うもの。Claude や Codex のミスに対しては違う枠組み」。線引きの問い: **「人間が書いたコードでも、このチェックは要るか」**。要る → 本体のテスト、CI に残す。AI のためだけ → CI の外の軽い枠組み (操作の瞬間の hook / GitHub の保護設定 / skill・CLAUDE.md の手順 / PM のレビュー) に移すか、やめる。AI への備えには「生まれた事故」と「見直す日」を書き、備え自体の test は smoke 程度 (mutant の網羅なし)、備えは防ぎたいミスより重くしない。すり抜けても CI・保護設定・レビューが本体への影響を止める前提。PM 1662 の 3 段は本体のテスト側の中で使う。
- **手順** — 削除は user item。この plan は family ごとに案を出すだけで、PM が user に family ごとに確かめる。plan delta が 3 に達したら PM が user に相談する。hook 本体の単純化は別の PR で、その候補の範囲は §4 の表で PM が user に確かめる。

**この plan がしないこと**: code・test・道具の削除や編集 (この commit は plan 2 本だけ)。§1 の「線引き」の列は lane の**読み**で、決定ではない。

---

## §1 family ごとの表 (brief の 7 列)

列: (1) 何を確かめるか / (2) 生まれた事故 / (3) 線引き (**E** = 人間が書いても要る、**AI** = AI・手順のミスのためだけ) と E の中の tier / (4) 時間 mac・Linux / (5) 行 code・test・data / (6) 案 / (7) やめた・移した時に何が止めるか。行数と出所は inventory の値。

| # | family / 部品 | (1) 何を確かめるか | (2) 事故 | (3) 線引き | (4) 時間 mac / Linux | (5) 行 | (6) 案 | (7) backstop |
|---|---|---|---|---|---|---|---|---|
| A1 | plan-memo umbrella checker (`plan-memo-umbrella-check.py`、`plan_memo_*.py`) | umbrella の行が memo 本文の名前と合う (`plan-memo-umbrella-check.py:1-14`) | #506 の規則、#510、#601 | AI | CI では A2 経由だけ | ≈7.7k / – / – | **CI の外に置いたまま残す** (手と skill で使う今の形)。header に事故と見直す日 | plan-review、PM のレビュー |
| A2 | その self-test と mutant (`plan_memo_selftest_*`、`plan_memo_umbrella_selftest.py`、wrapper) | A1 の control と mutant の証明。全 `docs/plans/*.md` を control として読む | #510、#562 | AI | **85.3 / 89.8 s** | – / ≈17.7k (mutant ≈4.8k) / 6.3k | **縮める**。第 1 段: wrapper を `--self-test` だけにする (`--mutants` を外す。削れる秒は未測定 — PR の前に `--self-test` 単独を 1 回測る)。第 2 段 (user item): mutant の file ≈4.8k 行を消し、control を smoke (checker が動く、既知の赤 1 つ・緑 1 つ) まで縮める | A1 と同じ。memo の表のずれは本体に届かない (amended 2026-12-10 by PM 1668 (1): stage 1 and stage 2 were done together; the check became the smoke (2 tests; mac 61.7 s with mutants → 0.2 s).) |
| A3 | `docs/plans/test_vm_p4_family_layout.py` | VM-P4 family の memo の配置 (9 本、schema の表の場所) | #562 の後の seam split | AI | 1.3 / 1.1 s | – / 小 / – | **残す** (軽い。Q1 の答え次第で CI の外へ)。見直す日を書く | `/elidex-plan-review`、CLAUDE.md の VM-P4 の手順 |
| B | `plan-sweep.py`、`plan-xcheck.py` | memo の言い直しの sweep、routing の表の突き合わせ | #518、#523 | AI | CI では走らない | 808 / 0 / – | **そのまま** (もう CI の外)。skill が呼んでいなければやめる (S1) | skill のレビュー |
| C1 | webref CLI (`_webref/*`、`webref`) | 仕様の引用 (§・anchor・IDL・CSS) を引く | #236、#296、PM 896 / #666 | E (引くこと自体は人間にも要る。tier (2)) / agent-brief・agent-policy は AI | CI では C2 だけ | ≈3.1k / – / – | **残す** | CLAUDE.md の Spec citation、レビュー |
| C2 | webref の test (`_webref/test_*.py` 6 本) | C1 の test | 同上 | C1 と同じ | 計 ≈1 s | – / ≈1.6k / – | **残す** | – |
| C3 | webref-generic-core trip-wire (`webref-generic-core-trip-wire*.sh` 9 本) | generic な webref core が elidex 固有の spec label を持たない。control・mutation・harness を中に持つ | #501 | wire は E だが道具の層の規則で **tier (3)**。harness (control / mutation / mutgen / records / correspondence / ctlrun / fixtures) は AI 級の保証 | **51.6 s** / trip-wires job 29 s の大半 | 6,464 (wire 本体 1,411、他 8 本 5,053) | **縮める**: wire 本体 + smoke (赤 1 つ・緑 1 つ)。mutation・mutgen・records・correspondence はやめる。推定 −45 s mac / −20 s Linux、−4k 行前後 (wire と harness の境目は未確定、S2) | wire 本体が残る。webref は本体の build に入らない (amended 2026-12-11 by PM 1668 (2): done in PR-4 — wire 1,411 → 997 lines, 8 harness files deleted (5,053 lines), smoke 2 tests; plain run 85.7 → 1.9 s) |
| D1 | python-suites runner (`python-suites.sh`、`python_suites_*.py`) | tracked な `test_*.py` を全部 offline で回す。集めそこねた member は失敗 | #545、#917、#918 | member に従う。「member を黙って落とさない」は **tier (1)** | – | ≈2.4k / – / – | **残す** (残る family に Python の test がある限り要る) | – |
| D2 | python-suites の test (`test_python_suites_*.py` 6 本) | tier (1) の pin (落とさない・集約) と、(3) の pin (止める経路、#918 で縮小済み) | #545、#918 | D1 と同じ。member ごとは §3 | sched 45 / 42、member 34 / 15、driver 24 / 12、regime 17 / 11 s | – / ≈3.6k / – | **tier (1) は変えない**。(3) だけを守る重い部品は §3 (SM2 の hang の run ≈20 s) | – (amended 2026-12-10 by PM 1668 (3): done in PR-6 — SM2, its kill and `H_M` retired; sched mac alone 44.8 → 21.8 s) |
| E1 | githooks 本体 (`pre-push`、`pre-commit`、`shim.sh`、`install.sh`、`isolated_git.py`) | pre-push: main への直接 push (II1)・branch の不一致 (II2) を拒否、pushed sha ごとに ECS ratchet と python-pin の admission (`pre-push:1-39`)。pre-commit: index の `.rs` の fmt | #810 (P1a)、#883 (PR-2a) | AI (II1 だけは人間にも要るが、main-protection が既に止める) | local の hook。CI では走らない | 411 + 239 / – / – | **残す** — 「操作の瞬間の hook」は PM 1665 が挙げた置き場そのもの。本体の単純化は §4 (別 PR) | II1: main-protection、ratchet と fmt: CI。II2 (branch の不一致): なし (global の `git-push-branch-guard.sh` は範囲外) |
| E2 | githooks の test (`test_githooks*.py` 3 本、`githooks_testlib.py`) | hook・installer・admission の control、H12 の行列、bash の版ごとの繰り返し、HM の mutant、3 s の slow | #810、#883 | AI | **726 s** / 132 s (3 本の和) | – / 2,295 / – | **縮める (PM 1664)** — §2。推定 −640〜670 s mac / −114〜119 s Linux、test ≈2.3k → ≈0.7k 行 | main-protection と CI が最後に止める |
| F1 | ECS-mission ratchet (`ecs_mission_ratchet.py`、allowlist tsv) | tracked な全 file のブラウザ名のタグを、縮むだけの allowlist と照合 | #609、PM 433 / 499 / 855 / 857 | **E** (brief が本体のテストの例に挙げている。CLAUDE.md の規則は人間にも掛かる)。**tier (1) 相当** (至上命題の検査) | F2 経由 | 623 / – / tsv 283 + fixture 91 | **残す、変えない** | – |
| F2 | ratchet の test (`test_ecs_mission_ratchet.py`、`_rev.py`) | whole-tree の検査 (`WholeTree`、:71) + classifier・hook との同期・mutant。`_rev.py` は `--rev` (pre-push の呼び方) | #609、#810 | 本体の file は E・tier (1)。`_rev.py` は E1 のための経路で AI 側 | 28.5 + 31.0 / 8.2 + 8.8 s | – / 734 + 519 / – | 本体の file は**残す** (mutant も tier (1) として残す、Q3)。`_rev.py` は **smoke に縮める** (hook の呼び方で赤 1 つ・緑 1 つ)。推定 −28 s mac / −8 s Linux、−0.4k 行 | whole-tree の検査が CI に残る (amended 2026-12-10 by PM 1668 (4): done in PR-5 — `_rev.py` 519 → 115 lines, 2 tests (one red, one green), 17.4 → 0.5 s; `test_ecs_mission_ratchet.py` not touched) |
| G | review_watch (`review_watch.py` + test) | 外部 reviewer が答えたかもしれない時に呼び手を起こす。判断はしない (`review_watch.py:1-10`) | #880、#903、#515、PM 697、PM 1463 | AI | test 1.6 / 1.2 s | 734 / 935 / – | 道具は**そのまま** (もう CI の外)。test は smoke に縮める (≈ −0.7k 行、秒は誤差) | review skill を手で回す (amended 2026-12-10 by PM 1668 (4): done in PR-5 — `test_review_watch.py` 935 → 102 lines, 4 tests, 1.1 → 0.05 s) |
| H | python_pin (`python_pin.py`、`python_pin_testing.py`、test) | `.tool-versions` の pin の唯一の reader。受理か拒否か | #601、#883 | runner (D1) の一部として **tier (2)** (版のずれ = 偽の赤)。pre-push の admission 側は AI | 12.4 / 8.8 s | ≈0.4k / 298 + 812 / – | reader は**残す**。test は受理・拒否の control を残し NM の mutant をやめる。推定 −6 s mac / −4 s Linux、−0.3k 行 | tools job は interpreter が無ければ落ちる (amended 2026-12-10 by PM 1668 (4): done in PR-5 — `test_python_pin.py` 812 → 714 lines, NM mutants and `test_NM_I7` removed, 17 tests left, 9.0 → 4.0 s; `python_pin_testing.py` 298 lines, nothing in it was dead) |
| I | tracked_tool_config (+ test) | tracked な道具の設定が `python` を名指してよい場所 (T5) | #586、#601 | AI | 0.3 s | 293 / 839 / – | 検査は**残す** (軽い。Q1 次第で CI の外へ)。test は smoke に縮める (≈ −0.6k 行) | pin を迂回した設定は tools job の版のずれとして現れる (amended 2026-12-10 by PM 1668 (4): done in PR-5 — `test_tracked_tool_config.py` 839 → 140 lines, 3 tests, 0.36 → 0.08 s) |
| J1–J5 | 層の trip-wire (layout-box-reader + allowlist、native-ctor-guard、wasm-runtime、wasm-vm) と driver `trip-wires.sh` | `crates/` の crate / 層の境界 | #488、#496、#248 / #250 / #615、#239、#246 | **E、tier (1)** | 計 ≈3.5 s mac | ≈1.0k / 小 / tsv 134 | **残す、変えない** | レビューだけ |
| J6 | `check-fixture-boundary.sh` | `elidex-ecs` の `fixtures` feature は dev-dependencies からだけ | #608 | **E、tier (1)** | 0.9 s | 36 | **残す** | なし |
| K | `doc-changed.sh`、`ci-sweep.sh` | rustdoc の fast path、`target/` の掃除 | – | どちらでもない (開発の使い勝手) | mise だけ | 70 | **そのまま** | CI の `doc` job (改訂の注記: CI の `doc` job は PR-M1 で退役、local の `doc-changed.sh` は残す (PM 1672)) |
| L | `.github` (ci.yml の job、audit、codeql、dependabot、pin した action) | check / doc / deny / codeql / dependabot / pin。`tools` job と `CI result` は AI 側の family も運ぶ | Phase 0、#69 / #70 / #540、#435 / #682、#871 / #904 | E。`CI result` の集約は **tier (1)** | – | 608 | **残す**。`tools` と `trip-wires` の always-run は保つ (PM 1664)。AI 側の member が減っても job の形は変えない | main-protection が `CI result` を要求 (ruleset は今回読み直していない) (改訂の注記: ci.yml の `doc` job は PR-M1 で退役 (U0、PM 559)。後継は `feature-profiles`) |

**読みごとの行数 (概算)**: E ≈6〜9k、AI ≈45k、runner ≈6k。この plan の案を全部採ると、消える行は AI 側の test と harness で ≈12〜13k (A2 の mutant 4.8k + C3 ≈4k + E2 ≈1.6k + F2 / G / H / I ≈2k)、A2 の control を smoke まで縮めれば更に ≈10k 以上。

**tools job の時間への効き (推定)**: macOS の wall は今 370〜401 s (admission が決める)。§2 の後は一番遅い member が plan-memo の 85 s になり ≈90〜110 s、A2 の第 1 段の後は sched の ≈45 s が下限。Linux は 185.9 s (J=2、member の和 ≈330 s) → §2 の後 ≈110〜120 s、A2・C3・§3 の後は更に下がる。

---

## §2 githooks の test (PM 1664) — PR-1 の中身

### §2.1 残す形

- **規則ごとに 2 本**: 「止めるべきものを止める」1 本、「通すべきものを通す」1 本。その環境の bash 1 つ (`BASHES` と `SHIM_SHELLS` の繰り返しをやめ、`PATH` の bash だけ)。
- **規則の一覧** (これが残す test の一覧になる):
  - pre-push の ref: II1 main (止) / 自分の branch (通)、II2 別の branch (止) / detached (通)、II3 新しい ref (通)、II4 delete (止)、II5 ff (通) / non-ff (止)、II6 複数 ref のうち 1 つが悪い (止)、II8 空の push (通)。
  - pre-push の ratchet (II9): finding (止) / clean (通)。本物の ratchet を hook の呼び方で 1 回 (通)。
  - admission: 版が合う (O1、通)、版が拒否される (O2、警告して通)、python3 が無い (O3、警告して通)、pin file が壊れている (O4、止)。
  - pre-commit: VI1 index の blob が fmt 違反 (止) / 正しい (通)、VI3 opt-out (通)、VI5 conflict 中の merge (通)、rustfmt が起動しない (D10、定めた側 1 本)。
  - shim: origin/main の写しを使う (通 / 写しが拒否すれば止)、origin/main に hook が無い (通知して通)、ref が読めない (止)。
  - installer: install する (通)、他人の hook を上書きしない (止)、`--check` は書かない。
  - `Isolation.test_t4_isolation` はそのまま残す (0.6 s。test が本物の repo に触れないことの確認で、段の話ではない)。
- **限界 (1 行ずつ、test しない)**: 継承した shell の状態 (BASH_ENV・SHELLOPTS・BASHOPTS・exported function・TMOUT 等) で判定が変わる穴。bash 3.2 と 5.x・dash の差。`PATH` に cat / tail / head / rm が無い環境。replace ref・`info/grafts`・pathspec の環境変数で history や path を偽る環境。signal (TERM / INT) の後の tmp の残り。hook の text を 1 行変えた mutant が生き残ること。
- hook 本体は PR-1 では変えない (step 0 の restart 等は残る。残した test はどれも restart を通るので、restart が壊れれば全部赤になる)。本体の単純化は §4。
- file は 3 本のまま (名前を変えない。python-suites の member の集合と他の plan の参照を動かさない)。`githooks_testlib.py` の `row` の mutant の腕と `xtrace_problems` (:280-366) は呼び手が無くなれば消す。

### §2.2 test の group ごとの表

時間は M1 の test ごとの値 (macOS 単独 / Linux 直列、cost-proposal §1) で、member の今の合計 (381 / 218 / 127 s mac、99 / 20 / 13 s Linux) とは J と head が違う。「削れる秒」は今の合計に比例させた**推定**。

**`test_githooks_admission.py`** (23 test、883 行、今 **381.2 / 98.7 s**)

| group (test) | M1 の時間 | 案 | 理由 |
|---|---:|---|---|
| `test_h12_start_form` (H12 の 21 行 × bash × 起動の形 2、slow 8 本) | 90.2 / 31.5 | **やめる** | H12 の行列、slow |
| `test_hm13`・`hm14`・`hm15`・`hm16` (H12 の mutant) | 107.8 / 55.4 | **やめる** | HM の系列、slow |
| `test_h11_mutant_spellings` (`python3` を名前で起動する 14 通り × bash) | 35.5 / 3.5 | **やめる** | mutant を殺す test |
| `test_h11_one_path_search`、H1 の xtrace の検査 | (H1 と合わせ 11.8 / 2.1) | **やめる** (H1 の「admit されて ratchet が走る」1 本だけ残す) | bash ごとの繰り返し、PATH の類 |
| `test_class_b_no_tail_head_cat`、`test_o1_cleanup_without_rm_on_path` | 29.3 / 2.8 | **やめる** | PATH に道具が無い環境の行列、mutant 8 |
| `test_h6_end_mark`・`newline_in_tmpdir`・`o7_reads_of_admit_err`・`o3_o6` | 23.4 / 2.2 | **やめる** | bash ごと、読みの失敗の類 (gate の反例) |
| `test_h9_term`・`h9_int` (signal) | 5.0 / 1.6 | **やめる** | (3) の後始末、時刻に依存する |
| `test_h2`・`h3`・`h4` | (h2 / h7 / h8 17.8、h3 7.6、h4〜h6 22.9) | **各 1 case に縮める** (O2、O3、O4) | 規則ごとの 2 本 |
| `test_h5`・`h6_the_copy`・`h7_provenance`・`h8_bare_source` | 同上 | **やめる** | reader の矛盾・TOCTOU・bare は規則の端で、(3) |
| **member の推定** | 351 / 112 | **381 → ≈15〜25 s mac、99 → ≈4〜6 s Linux** (case ≈4〜5) | |

**`test_githooks_install.py`** (17 test、503 行、今 **218.2 / 20.3 s**)

| group (test) | M1 の時間 | 案 | 理由 |
|---|---:|---|---|
| `test_h12_shim_start` (state 11 × shell 2〜3 × run 3 + HM18 の mutant 5) | 119.7 / 19.1 | **やめる** | H12 の shim block、shell の版ごと、HM18 |
| `test_pathspec_env` (4 変数 × 3 run) | 13.9 / 3.2 | **やめる** | 継承した環境の行列 (PM 1151) |
| `test_replace_ref`・`graft_file`・`graft_file_hint` | (i3_ref_state と合わせ 11.1 / 2.3) | **やめる** | history を偽る環境 (PM 1202 Q1、PM 1240) |
| `test_shim_read_error`・`i3_ref_state` | 6.4 / 1.5 + 上 | **1 case に縮める** (ref が読めない → 止) | 規則ごとの 2 本 |
| `test_i2_which_script`・`i2_old_branch`・`i3_absent`・`shim_stdin`・`q3_commit_exported` | 11.8 / 2.3 | **2〜3 case に縮める** (origin/main の写しを使う、hook が無い時の通知) | 同上 |
| Installer (`d12`、`i4_check`、removed worktree、`mise_task_read`) | 11.0 / 3.4 | **3 case に縮める** (install、上書きしない、`--check`) | 同上 |
| `Isolation.test_t4_isolation` | 0.6 / 0.4 | **残す** | §2.1 |
| **member の推定** | 175 / 32 | **218 → ≈15〜25 s mac、20 → ≈4〜5 s Linux** (case ≈7〜8) | |

**`test_githooks.py`** (26 test、499 行、今 **127.0 / 13.0 s**)

| group (test) | M1 の時間 | 案 | 理由 |
|---|---:|---|---|
| `PrePushRefRules` (ii1〜ii8、head_unreadable、scratch 37) | 31.1 / 8.8 | **≈10 case に縮める** (§2.1 の ref の一覧)。zero の桁数・sha256 の形・同名 tag・HEAD が読めない、はやめる | 規則ごとの 2 本 |
| `PrePushRatchet` (ii9、exit_mapping、interpreter_and_read、scratch 17) | 15.2 / 3.4 | **2 case に縮める** (finding、clean) | 同上 |
| `ii9_real_ratchet_real_call_shape`、`q3_ratchet_read_from_the_pinned_commit` | 5.4 / 1.9 | **1 case に縮める** (本物の ratchet を 1 回)。module path の注入の反例はやめる | 環境を偽る類 |
| `PreCommit` (vi1〜vi5、d7、c9、d10、scratch 43) | 32.4 / 6.2 | **≈6 case に縮める** (§2.1 の pre-commit の一覧)。相対の index・`:1:x.rs`・symlink の mode・edition はやめる | 規則ごとの 2 本 |
| **member の推定** | 84 / 20 | **127 → ≈30〜40 s mac、13 → ≈5〜7 s Linux** (case ≈20) | |

**PR-1 の合計 (推定)**: 3 本の和 726 → ≈60〜90 s mac (**−640〜670 s**)、132 → ≈13〜18 s Linux (**−114〜119 s**)。scratch は ≈470 / 360 → ≈35。PR-1 の後に macOS 3 回の中央値と CI の Linux を測り、PR 本文に書く (推定との差が大きくても戻さない — 目的は規則ごとの 2 本という形で、秒は結果)。

### §2.3 PM 1648 / 1649 の P1〜P4 との関係

P1 (HM14 の run の絞り込み)・P2 (scratch の template の複製)・P3 (H12 の群を別 member に)・P4 (slow の base を待たない) は、どれも H12・HM・slow を**残したまま安くする**案だった。PM 1664 はそれらの test 自体をやめるので、P1・P3・P4 は対象が無くなり、P2 は scratch ≈35 では得が小さい (template と状態の漏れの確認の方が重い) ので採らない。P5〜P8 も同じく閉じる。

### §2.4 python-pin PR-2a plan §6 の H12 の改訂 (この commit)

`docs/plans/2026-12-python-pin-pr2a-prepush-ratchet-launch.md` に改訂注記 `(amended 2026-12-09 by PM 1664, …)` を入れた: §0 (改訂の記録)、§2 の「verdict × shell state」の行 (pin を持たない)、§6 の Files・H12 の行・*H12's controls*・*H12's shim block*・Mutants (HM1〜HM18 は退役)、§11 の DoD。hook の設計 (§4.2 step 0) と §13 の測定の記録は書き換えていない — 本体は §4 の PR が決める。

---

## §3 python-suites の member の表 (PM 1663)

「守る段」: **本体** = engine の欠陥か engine の規則の違反を直接見る。**道具 (1)** = 壊れると本体の test が黙って走らなくなる。**道具 (2)** = 偽の赤。**道具 (3)** = どちらでもない。**AI** = AI のミスへの備え (PM 1665)。秒は mac / Linux。

| member | 秒 | 守る段 | (3)・AI だけを守る重い部品 | 削り方と削れる秒 (推定) |
|---|---:|---|---|---|
| `githooks/test_githooks_admission.py` | 381.2 / 98.7 | AI | H12 の行列、HM13〜17、spellings、bash ごと、slow、signal | §2: −355〜365 / −93〜95 |
| `githooks/test_githooks_install.py` | 218.2 / 20.3 | AI | H12 の shim block、HM18、shell ごと、pathspec・graft | §2: −195〜205 / −15〜16 |
| `githooks/test_githooks.py` | 127.0 / 13.0 | AI | 規則ごとの端の case、module path の注入 | §2: −87〜97 / −6〜8 |
| `test_plan_memo_umbrella_check.py` | 85.3 / 89.8 | AI | mutant の証明の全部 (`--mutants`) | wrapper から `--mutants` を外す: 削れる秒は未測定 (大半とみる)。PR-3 (amended 2026-12-10 by PM 1668 (1): stage 1 and stage 2 were done together; the check became the smoke (2 tests; mac 61.7 s with mutants → 0.2 s).) |
| `scripts/test_python_suites_sched.py` | 44.8 / 41.5 | 道具 (1) (並列が member を落とさない・順)。SM2 は (3) | **SM2 の run**: mutant (`len(live) < 1` = 直列になる) を hang で見て `H_M` = 20 s 待つ。直列になっても member は落ちず、遅くなるだけ | SM2 の hang の run をやめる (SM2 を `SM_MUTANTS` から外す): ≈ −20 / −20。Q15 の「同時に J 本まで」の control は残す。PR-6 (amended 2026-12-10 by PM 1668 (3): done in PR-6 — SM2, its kill and `H_M` retired; sched mac alone 44.8 → 21.8 s) |
| `scripts/test_python_suites_member.py` | 33.7 / 15.4 | 道具 (1) (member ごとの interpreter、loader が死んでもその member だけの失敗、report の順)。Q17・Q23 (cache dir・proxy port の形) は (2) | 未確定 (S3) | 今は変えない |
| `test_ecs_mission_ratchet_rev.py` | 31.0 / 8.8 | AI (`--rev` は pre-push の呼び方) | scenario × mutant、signal の case | smoke 2 本に: ≈ −28 / −8。PR-5 (amended 2026-12-10 by PM 1668 (4): done in PR-5 — smoke, 519 → 115 lines) |
| `test_ecs_mission_ratchet.py` | 28.5 / 8.2 | **本体・tier (1)** (whole-tree の検査、classifier) | `HookParity` (global の hook との同期) は AI だが軽い | 変えない (Q3) |
| `scripts/test_python_suites_driver.py` | 24.4 / 11.6 | 道具 (1) (complement = 集めそこねた member は失敗、Step 1 の pin) | 未確定 (S3) | 今は変えない |
| `scripts/test_python_suites_regime.py` | 16.7 / 10.5 | 道具 (2) (offline の regime: 外の network・環境で結果が変わらない) | G1〜G14 の fixture の組み合わせ (S3) | 今は変えない。偽の赤が出た時に中くらいに直す |
| `scripts/test_python_pin.py` | 12.4 / 8.8 | 道具 (2) (版のずれ) | NM の mutant (`test_mutants_are_killed`、`test_NM_I7`) | mutant をやめる: ≈ −6 / −4。PR-5 (amended 2026-12-10 by PM 1668 (4): done in PR-5 — NM mutants removed, 812 → 714 lines) |
| `test_review_watch.py` | 1.6 / 1.2 | AI | 85 test | smoke に。秒は誤差、−0.7k 行。PR-5 (amended 2026-12-10 by PM 1668 (4): done in PR-5 — smoke, 935 → 102 lines) |
| `docs/plans/test_vm_p4_family_layout.py` | 1.3 / 1.1 | AI | – | 変えない (Q1) |
| `scripts/test_python_suites_interrupt.py` | 1.0 / 0.6 | 道具 (3) (止める経路、#918 で縮小済み) | – | 変えない |
| `scripts/test_python_suites_ci.py` | ≤ 0.3 | 道具 (1) (`CI result` が全 job を集約し、skip を緑と数え違えない。driver の step の配線) | – | 変えない |
| `_webref/test_*.py` 6 本 | ≤ 0.3 ずつ | 道具 (2) (引用を引く道具の正しさ)。`test_agent_brief.py` は AI | – | 変えない |
| `scripts/test_tracked_tool_config.py` | ≤ 0.3 | AI | 17 test・839 行 | smoke に。秒は 0、−0.6k 行。PR-5 (amended 2026-12-10 by PM 1668 (4): done in PR-5 — smoke, 839 → 140 lines) |
| `.claude/skills/elidex-plan-review/test_grep_pass.py` | ≤ 0.3 | AI (skill の grep の手順) | – | 変えない (軽い) |

合計 23 本。member の和は今 ≈1,010 s mac / ≈330 s Linux、この表の案の後 ≈250 s mac / ≈190 s Linux から、A2 の分 (未測定、最大 85 / 90 s) を引いた値 (推定)。

---

## §4 hook 本体の単純化 — 候補の範囲 (PR-2、PM が user に確かめる)

PR-1 が test をやめた類のために本体に足された code。**(a)** = 「継承した環境を scrub する」類 (PM 1664 が test をやめた類と同じ)、**(b)** = 規則そのものの形で、scrub ではないもの (PR-2 に入れない案)。行は `636baede`。

| # | 候補 | 場所 | 類 | 出所 | 外すとどうなるか | lane の案 |
|---|---|---|---|---|---|---|
| S-1 | step 0: `bash -p` での restart、`ELIDEX_PRE_PUSH_RESTARTED`、`export -n BASH_XTRACEFD`、失敗時の拒否、`else` の腕 | `pre-push:48-76` (comment 19 行 + code 10 行) と末尾の `fi` | (a) | gate-fa593e0b / PM 1488、gate-f893cac9 / PM 1495 | push する shell の BASH_ENV・option・function が hook の判定に効き得る | **外す** |
| S-2 | `unset … TMOUT FUNCNEST POSIXLY_CORRECT BASH_COMPAT EXECIGNORE` | `pre-push:77` | (a) | 同上 | 同上 | **外す** (S-1 と一緒) |
| S-3 | `admit.err` を builtin だけで読む loop、end mark、`command -p rm` | `pre-push` の step 2・3 (:159 の trap、`ends_marked`、`show_admit_err`。行数は未計数、S4) | (a) | gate-18fb7dc1 class B、PM 1485 (b) | PATH に tail / cat / rm が無い環境で失敗する (その時は拒否か警告になる) | **外して `tail -n 1`・`cat`・`rm -rf` に** |
| S-4 | 「hook の text」の制約 (複数行の text は変数に入れず file へ — xtrace の検査のため) と header の記述 | `pre-push:42-46`、本文の該当箇所 | (a) | PR-2a plan §4.2、draft 4〜6 | 検査 (`xtrace_problems`) が PR-1 で無くなるので制約の理由が消える | **制約を外す** (code は読みやすい方に) |
| S-5 | shim: `set +x +e +u +f +C`、`unset -f basename git sed printf echo`、test を `case` で書く形 | `shim.sh:3-6`、`:13-21` | (a) | gate-dbec68d7 / PM 1506 | SHELLOPTS・exported function が shim に効き得る | **外す** (`case` は `[ ]` に戻さなくてよい — 動いている形を触らない) |
| S-6 | shim: pathspec の 4 変数の `unset`、`GIT_NO_REPLACE_OBJECTS`、`GIT_GRAFT_FILE` | `shim.sh:7-9` | (a) | PM 1151、PM 1202 Q1、PM 1240 | 継承した `GIT_*` で path や history の読みが変わり得る | **外す** (3 行。残しても軽いので user の好みでよい) |
| S-7 | `command -v python3` を 1 回だけ引き、絶対 path で起動する。`-I` / `-I -S` | `pre-push` の step 3・4 | (b) | PM 1485 (b)、#1 / #11 / #14 | – | **残す** (単純で、費用が無い) |
| S-8 | admission の全体 (pin した commit から 3 つの blob を tmp に写す、O1〜O7 の対応) | `pre-push` の step 1〜3 | (b) | #883 (PR-2a) | 「版が違う python3 で ratchet を走らせない」が無くなる | **PR-2 に入れない**。やめるなら PR-2a の決定を覆すので別に問う (Q5) |
| S-9 | pre-commit: 相対の `GIT_INDEX_FILE`、symlink の mode、`:1:x.rs` の名前 | `pre-commit` | (b) | P1a、PM 1202 Q2 | 規則が git の実際の形で誤る | **残す** (scrub ではなく規則の正しさ。test は §2 でやめる) |
| S-10 | test 側の隔離 (`isolated_git.py` の `SHELL_STATE`・`clean_env`、T4) | `isolated_git.py:34-40` ほか | – | P1a T4 | 開発者の環境で test が偽の赤になる・本物の repo に触れる | **残す** (tier (2) と安全) |

PR-2 の後の `pre-push` は ≈211 → ≈150 行前後 (推定、S-3 の行数しだい)。PR-2 は hook の判定を変えない環境 (継承した状態が無い普通の push) で §2 の test が全部緑のままであることを確認にする。P1a plan と PR-2a plan の §4.2 には同じ形の改訂注記を入れる。

---

## §5 順と PR

どの PR も: plan-review は必須にしない / mutant の網羅を足さない / 確認は local の CI 1 回 + `/code-review` 1 回 (通常の tier) / 削除を含む PR は PM が user に family ごとに確かめた後に始める。plan delta が 3 に達したら PM が user に相談する。

| PR | 中身 | Tier 行 | 前提 | 確認 |
|---|---|---|---|---|
| PR-0 | この plan + PR-2a plan の H12 の改訂注記 (この commit) | (3) | – | checker の exit (§7) |
| **PR-1** | githooks の test を §2 の形に縮める。本体は変えない。P1a plan の mutation の行・§4.6 に改訂注記 (S5) | (2)/(3) (PM 1664) | PM 1664 (決定済み) | local CI、`/code-review` 1 回、mac 3 回の中央値と CI の Linux の秒を PR 本文に |
| PR-2 | hook 本体の単純化 (§4 で user が選んだ行) | (3) | PR-1、§4 の表の確認 | §2 の test が緑、local CI、`/code-review` 1 回。実際の push を 1 回 (clean) と main への push の拒否を 1 回、手で |
| PR-3 | A2: wrapper から `--mutants` を外す (第 1 段)。第 2 段 (mutant の file の削除、control の縮小) は user の確認の後に同じ PR か次の PR。CLAUDE.md の「control + mutant を同 commit で」の行は PM の文案 (user item) | (3) (AI への備え) | A の確認 | `--self-test` が緑、秒を測る、`/code-review` 1 回 (amended 2026-12-10 by PM 1668 (1): stage 1 and stage 2 were done together; the check became the smoke (2 tests; mac 61.7 s with mutants → 0.2 s).) |
| PR-4 | C3: wire 本体 + smoke に縮める | (3) | C3 の確認、S2 | `mise run trip-wires` 相当が緑、既知の違反 1 つで赤になることを手で 1 回 (amended 2026-12-11 by PM 1668 (2): done in PR-4 — wire 1,411 → 997 lines, 8 harness files deleted (5,053 lines), smoke 2 tests; plain run 85.7 → 1.9 s) |
| PR-5 | F2 の `_rev.py`、G・H・I の test を smoke に (小さいので 1 本にまとめてよい) | (3)。H の reader と F1 には触れない | 各 family の確認 | local CI、`/code-review` 1 回 (amended 2026-12-10 by PM 1668 (4): done in PR-5 — `_rev.py` 519 → 115, `test_review_watch.py` 935 → 102, `test_python_pin.py` 812 → 714, `test_tracked_tool_config.py` 839 → 140 lines; sum of the four files ≈ 17 → 4.6 s) |
| PR-6 | D2: SM2 の hang の run をやめる | **tier (1) の file に触れる** — SM2 だけを外し、他の pin・mutant・`SM_MUTANTS` の閉じた一覧の検査は変えない。PR-b plan に改訂注記 | D2 の確認 (Q4) | local CI、`/code-review` 1 回、sched の残りの SM が全部 kill されること (amended 2026-12-10 by PM 1668 (3): done in PR-6 — SM2, its kill and `H_M` retired; sched mac alone 44.8 → 21.8 s) |
| PR-M1 (この見直しの外。lane の順の中の位置) | slot `#11-private-intra-doc-links-unchecked` と `#11-module-doc-single-home-guard` の trigger | その PR の plan が書く | lane の順は PM 1637 の「M1 → 案 2 → ci-lock → 案 4 → rsa」。期日 (PM 1666): この 2 つの slot は **2027-01-15**、rand-core の bridge は **2026-12-23** | – |

**lane の順への挟み方 (designer の判断)**: **PR-1 → M1 → 案 2 → ci-lock → 案 4 → rsa** とし、PR-2〜PR-6 は user の family ごとの確認が届いた順に、この列の PR の合間へ 1 本ずつ入れる (列を止めない)。理由: PR-1 は決定済み (PM 1664) で、local の CI の wall を ≈390 s から ≈100 s に下げるので、後ろの全部の PR の確認が速くなる。PR-2 以降は user の確認待ちで、期日のある M1 (2027-01-15) と rand-core の bridge (2026-12-23) を待たせる理由にならない。

**AI への備えの記録 (PM 1665)**: 残す AI 側の道具 (A1、A3、B、E1、G、I、C1 の agent-*) には、それに触れる PR で header に 1 行 `AI-guard: origin <事故>; review <日付>` を足す (置き場と日付は Q2)。この行を検査する道具は作らない。

**CLAUDE.md**: 表が固まった後に PM が文案を出す (user item、brief の手順)。この plan が文案の材料として挙げるのは: Workflow の「Plan-memo umbrella checker」の行 (mutant を同 commit で、の扱い)、tier と線引きの問いの置き場。

---

## §6 PM / user への問い (lane の案つき)

- **Q1 — AI への備えの smoke は CI (tools job) で回してよいか、CI の外か。** 案: **tools job に残す** (smoke だけ、合計で数秒)。python-suites は tracked な `test_*.py` を全部集め、集めない member を失敗にするので、CI の外に置くには除外の仕組みが要り、その方が重い。回らない smoke は腐る。
- **Q2 — 「生まれた事故」と「見直す日」の置き場と日付。** 案: 各道具の header に 1 行。最初の見直す日は一律 **2027-03-09** (3 か月後)。一覧が要るなら `git grep 'AI-guard:'`。
- **Q3 — F1 / F2 (ECS-mission ratchet) の tier。** 案: whole-tree の検査と classifier は **tier (1)** として mutant ごと残す (至上命題の規則の検査で、60 s のうち本体側は 28.5 / 8.2 s)。`_rev.py` (pre-push の呼び方) だけ smoke に縮める。
- **Q4 — D2 の SM2 を外してよいか。** 案: **外す**。SM2 が見る欠陥は「直列に落ちる」= 遅くなるだけで member は落ちない ((3))。20 s の待ちは mac・Linux の両方で効く。
- **Q5 — pre-push の admission (S-8) 自体を残すか。** 案: **今は残す** (PR-2 に入れない)。local の python3 の版が違う時に警告するだけの備えにしては本体が重い (step 1〜3) ので、Q2 の見直す日に「やめて、ratchet を `python3 -I` で走らせ、走らなければ警告して通す」と比べる。
- **Q6 — A2 の第 2 段 (mutant ≈4.8k 行の削除と control の縮小) を第 1 段と同時に確かめるか。** 案: **同時に確かめる** (第 1 段だけだと、回らない mutant の file が残る = dead code)。
- **Q7 — C3 の wire 自体を CI に残すか。** 案: **残す** (webref を他の repo でも使える形に保つ規則で、人間にも要る。smoke と合わせて数秒になる見込み)。

### scout に回す事実の問い (PR の前、ドライバーへ)

- **S1** — `plan-sweep.py` / `plan-xcheck.py` を今も呼んでいる skill・手順はどれか (`git grep -n 'plan-sweep\|plan-xcheck' -- .claude docs CLAUDE.md`)。0 なら B は「やめる」。
- **S2** — C3 の 9 本のうち、wire の判定に要る file と、control / mutation の証明だけの file の境目 (`webref-generic-core-trip-wire.sh` がどれを source するか)。
- **S3** — `test_python_suites_member.py`・`driver.py`・`regime.py` の中で時間の大きい test の上位 3 つずつ (CI の log の `test ok` の時刻の差で足りる)。
- **S4** — `pre-push` の S-3 に当たる行の範囲と行数。
- **S5** — P1a plan (`docs/plans/2026-11-agent-neutral-git-guards-p1a.md`) で mutation の行・「per test, a scratch repository」・II × T を要求している節の一覧 (PR-1 で改訂注記を入れる場所)。
- **S6** — main-protection の ruleset の今の中身 (`CI result` を要求、直接 push の禁止)。II1 の backstop の根拠として 1 回読み直す。

---

## §7 この plan の検査

- `python3 .claude/tools/plan-memo-umbrella-check.py docs/plans/2026-12-tooling-review.md` と、改訂した PR-2a plan に対する同じ command の exit は commit の報告に書く (umbrella でない memo の exit 2 = 未走査は、そのままでよい)。
- VM-P4 family の memo には触れていないので、`docs/plans/test_vm_p4_family_layout.py` を手で回す条件には当たらない (tools job では member として回る)。
- 限界: この plan の秒の大半は推定。確定するのは各 PR の後の測定。
