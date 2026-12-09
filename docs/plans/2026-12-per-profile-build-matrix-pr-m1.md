**Tier (PM 1662 / 1663)**: **tier (1)**。この PR は engine の build 行 (member × feature profile) の gate を作る。壊れると engine の欠陥 (ある configuration だけで compile できない code、private item の壊れた doc link) を CI が見逃す。だから engine と同じ厳密さで扱う。`/elidex-plan-review` は必須 (U0 §6 の最後の段落、PM 498)。「人間が書いたコードでも要るか」(PM 1665) の答えは「要る」。

# PR-M1 — per-feature-profile build matrix (U0 PR-M1、per-PR plan、draft 3.1 で承認 (PM の go)、2026-12-09)

repo の置き場: `docs/plans/2026-12-per-profile-build-matrix-pr-m1.md` (NEW)。

## §0 Status

### §0.1 この memo は何か

- **Program**: U0 (`docs/plans/2026-11-per-profile-build-matrix-umbrella.md`、draft 10、PM 597 で承認、`4b723d4b` で erratum)。この PR は U0 §6 の PR-M1 の行。
- **Lane**: CI/tools。**Base**: `origin/main` **`b69c2313`** (#919)。この memo の path・行番号・件数は、断りのない限りこの commit で読んだ。
- **契約**: U0 の §2 (I1〜I8 と 28 組)、§4.1〜§4.4、§6 の PR-M1 の行。この memo はそれを言い直さない。ただし U0 の local の mirror の退役 (と、local も全行を走らせること) の部分は PM 1671 / 1672 が置き換えた (§4.9、§4.10)。U0 が「PR-M1 の plan が決める / 測る」と預けた項目を閉じ (§0.4)、実装の形を決める (§4)。
- **この draft がしないこと**: commit、push、code の編集。U0 の再設計。U0 の file の編集 (erratum 8 か所の文案は §4.14 に書き、U0 への適用は PR-M1 の実装で行う)。
- **draft 2**: draft 1 への PM の答え (PM 1669 の Q1〜Q4) と scout の事実 (§8 S1 / S2) を入れた。変更点は §0.5。
- **draft 3**: `/elidex-plan-review` の 1 巡目の処置 (F1〜F22、`planreview-r1-dispositions.md`) と、PM 1670〜1672 の答えを入れた。変更点は §0.5。
- **draft 3.1**: Step 4.5 の再レビューの指摘 (IMP-1、IMP-2、MIN-3〜MIN-8) と PM 1673 の答えを入れた。変更点は §0.5。

### §0.2 測り直した事実 (brief の stale な項目)

toolchain は `rustc 1.99.1 (58cf8f9c3 2026-10-13)` / `cargo 1.99.1 (5f94df478 2026-08-27)`、macOS、`env -u RUSTUP_TOOLCHAIN`。測定用の detached worktree (`git worktree add --detach <scratch> origin/main`、測定後に削除) で、`CARGO_TARGET_DIR` は scratch に分けた。

| 事実 | command | head | 値 | U0 の時の値 |
|---|---|---|---|---|
| PR-A1 | `git log --oneline origin/main \| grep -i 'PR-A1'` | `b69c2313` | **landed** #628 `c0578223` (2026-11-13) | 未着手 |
| default 行の rustdoc の PR (PM 650) | 同上、`default row rustdoc` | 同上 | **landed** #641 `bfc63658` (2026-11-18)、23 → 0 | 未定義 |
| PR-A2 (`parallel` の削除、PM 624) | 同上、`PR-A2` | 同上 | **landed** #623 `4b723d4b` (2026-11-11) | 未着手 |
| PR-D… | `git log --oneline origin/main \| grep 'PR-D'` と下の rustdoc 測定 | 同上 | CI/tools #618 (58)、Layout #617 (2)、L3 #622 (127) は landed。**VM P4 の分は未 landed** | 4 lane とも未着手 |
| private items の rustdoc 警告 (U0 の 277) | 下の (A) | 同上 | **96** (crate 3 個)。owner 別 **VM P4 94 / L3 2**。うち 76 は 277 から残ったもの (全部 VM P4)、**20 は 69fbe61f の後に増えたもの** (VM P4 18 / L3 2) | 277 (crate 20 個) |
| clippy の列 (全 56 行) | 下の (B) | 同上 | **全行 0 件** (警告も error も無し)。elidex-js の `default` 行を含む | elidex-js の 3 行だけ測定済み |
| I4 / I5 の手での読み (macOS。Linux と Windows は C0 で読む、§5.3) | 下の (C) | 同上 | I4 の未被覆 0。test-only の feature が行で有効 0。App の 2 つの不在 (`web-storage`) は有効でない | – |
| feature を宣言する member | `cargo metadata --no-deps --format-version 1` | 同上 | **7 / 54**: elidex-ecs {fixtures}、elidex-net {test-hooks}、elidex-storage-core {web-storage}、elidex-script-session {web-storage}、**elidex-style {fixtures}**、**elidex-shaping {fixtures}**、elidex-js (27 key + `default`) | 6 / 54 (elidex-style は {parallel, rayon}、elidex-shaping は無し) |
| python-pin PR-2 | `git log origin/main`、branch `ci-python-pin-pr2-plan` | 同上 | **未 landed**。plan は draft 9 (`375369ec`、未 push)。PR-2a は landed (#883 `93a7a523`) | 未着手 |
| `main-protection` の required check | lane 記録 (P-i-2、2026-12-03) と `ci.yml:330-356` | 同上 | **`CI result` が required** (ruleset 13294991)。`ci-result` job が他の全 job を `needs:` に持つ | required check 無し (U0 §10) |

**(A) rustdoc の列** (U0 §6 の PR-D… の数え方と同じ。PM 634 の「全 diagnostic、場所は JSON の primary span」で数える):

```sh
# 各 invocation で RUSTDOCFLAGS は空 (全警告を出させる)
cargo doc --no-deps --document-private-items --message-format=json --workspace --all-features   # ALL (比較用)
cargo doc --no-deps --document-private-items --message-format=json -p <member>                    # 54 の default 行
cargo doc ... -p elidex-js --no-default-features --features engine                               # app
cargo doc ... -p elidex-js --no-default-features --features engine,compat-webapi                 # browser
cargo doc ... -p elidex-ecs --features fixtures        # 以下 doc 行 (I2) 6 本
cargo doc ... -p elidex-net --features test-hooks
cargo doc ... -p elidex-storage-core --features web-storage
cargo doc ... -p elidex-script-session --features web-storage
cargo doc ... -p elidex-style --features fixtures
cargo doc ... -p elidex-shaping --features fixtures
```

集計は `compiler-message` の level warning / error を (file, line, level, message) の集合で数え、primary span の無いものは別に数える (0 件)。**control**: 同じ集計を U0 の `69fbe61f` の出力 (`elidex-pm-trial/handoff/ci-tools-u0/r2-run/r3/privdoc/out/`) に掛けると warning 277 が出る (U0 の値と一致。ほかに U0 が数えなかった error 1 = elidex-js の default 行の E0432)。verdict の control: `RUSTDOCFLAGS='-D warnings' cargo doc -q --no-deps --document-private-items -p elidex-dom-api` → rc 101、同じで `-p elidex-a11y` → rc 0、今の `doc` job と同じ `cargo doc --workspace --no-deps --all-features` (`-D warnings`) → rc 0。

赤い行: elidex-js の `default` (40) / `app` (92) / `browser` (92)、elidex-script-session の `default` と doc 行 (2)、elidex-dom-api の `default` (1)。ほかの 50 行と doc 行 5 本は 0 件。行の中で elidex-js の `default` にだけ出るのは 1 件 (`vm/natives_promise_reaction.rs`)。

file 別 (owner は PM 561 / PM 649 の規則: elidex-js の `vm/host/` は L3、それ以外の elidex-js と elidex-script-session は VM P4、elidex-dom-api は L3):

| 件数 | file | owner | 69fbe61f の後に増えた分 |
|---|---|---|---|
| 39 | `crates/script/elidex-js/src/vm/mod.rs` | VM P4 | 0 |
| 12 | `crates/script/elidex-js/src/vm/resource_limit.rs` | VM P4 | 12 |
| 6 | `crates/script/elidex-js/src/vm/shape_ops.rs` | VM P4 | 0 |
| 3 | `vm/natives_generator.rs`、`vm/host_data/mod.rs`、`vm/host_data/engine_feature/context_config.rs` (各 3) | VM P4 | 0 |
| 2 | `vm/well_known.rs`、`vm/natives_promise.rs`、`vm/init.rs`、`vm/dispatch_class.rs`、`compiler/expr_class.rs`、`vm/natives_promise_reaction.rs` (各 2) | VM P4 | `natives_promise.rs` 1、`natives_promise_reaction.rs` 2 |
| 1 | `vm/worker_thread.rs`、`vm/vm_api.rs`、`vm/ops_property.rs`、`vm/natives_symbol.rs`、`vm/natives_object/prototype.rs`、`vm/natives_date/mod.rs`、`vm/interpreter_call.rs`、`vm/host_data/engine_feature/bind.rs`、`vm/gc/mod.rs`、`vm/error.rs`、`vm/dispatch.rs`、`vm/dispatch_iter.rs`、`scope/mod.rs`、`engine.rs` (各 1、すべて elidex-js) | VM P4 | `interpreter_call.rs`、`error.rs`、`engine.rs` 各 1 |
| 2 | `crates/script/elidex-script-session/src/mutation/mod.rs`、`src/engine.rs` (各 1) | VM P4 | 0 |
| 1 | `crates/script/elidex-js/src/vm/host/data_view.rs` | L3 | 1 |
| 1 | `crates/dom/elidex-dom-api/src/range/live.rs` | L3 | 1 |

message の形: `unresolved link to …` 92、`redundant explicit link target` 4。「増えた」は (file, message) が 69fbe61f の一覧に無いものを数えた (行番号は動くので使わない)。一覧の正: scratch の `meas/out/doc-list.tsv` (§10)。

**(B) clippy の列**: 54 の default 行と app / browser で `cargo clippy --message-format=json -p <member> <row flags>` (lib + bin、`-D warnings` なし)。全行 rc 0、warning / error の diagnostic 0。

**(C) I4 / I5**: 56 行それぞれで `cargo tree -p <member> <row flags> -e normal,build -f '{p} {f}' --prefix none` を読み、member ごとの有効な feature を集めた。I4 の未被覆 0 (各 member の `[features]` から `default` と test-only を除いたもの全部が、どれかの行で有効)。test-only (ecs / style / shaping の `fixtures`、net の `test-hooks`) はどの行でも無効。App 行で `elidex-storage-core` と `elidex-script-session` の feature は空。読みで分かった reader の事実は §4.4。PM 1676 で 2 member に `web-storage` 行を足した後は、行は 58 本 + deriver の `default` 行 = 59 本、doc 行は 4 本走り 51 本が de-dup (§4.2、§4.6)。足した 2 行が有効にするのは各 member の `web-storage` だけで、上の読みの結論 (I4 の未被覆 0、test-only の無効) は変わらない。

**(C) は macOS だけの読み**。reader は脚ごとの host の platform で読む (§4.4、`--target` を付けない)。だから Linux か Windows にだけある違反 (`cfg(target_os)` の依存で有効になる feature など) は、この読みでは見えない。land の条件として、C0 は I4 / I5 を **三 OS で** 読む (§5.3)。手段は U0 の pre-matrix three-OS evidence (U0 `:632`、PM 558 (1)) と同じ一時的な三 OS の step。

**(D) 時間 (macOS、この machine、Q8 の参考値で CI の値ではない)**: 依存が cold の target dir で、`--workspace --all-features` の rustdoc が 67 s。その後の行ごとの rustdoc の合計 182 s (63 本)、clippy の合計 56 s (56 本)。一番重いのは elidex-shell の default 行 (rustdoc 32 s、clippy 9 s)。全行を 1 回走らせる分は、依存が cold で ≈ 305 s (67 + 182 + 56)、warm で ≈ 238 s (182 + 56)。CI の脚の値は PR-M1 の自分の run で測る (§5.3)。local の `mise run ci` への影響は §4.9。

### §0.3 U0 の前提の点検

**崩れた前提は無い。** U0 の契約は測った状態に合う。ただし U0 の一部 (local の mirror の退役) は PM 1671 / 1672 が置き換えた (下の表の「`mise run ci` も全行」の行)。これは測定ではなく決定による変更。U0 の数字は `69fbe61f` のものと U0 自身が書いているので、下の差は U0 の誤りではなく base の移動。数字と行番号の差のためには U0 を編集しない。編集するのは、PM 1671 / 1672 が置き換えた契約の文 8 か所だけで、PR-M1 の PR の中の erratum の commit で行う (PM 1673 とその訂正、#623 `4b723d4b` の先例、文案は §4.14)。理由: erratum を後に回すと、PR-M2a / PR-M2b / PR-T の plan が置き換わる前の契約 (local の mirror の退役) を U0 から読む窓が開く (PM 1673)。

| U0 の記述 | 今 | 契約への影響 |
|---|---|---|
| PR-D… の母集団 277 (§6) | 96。VM P4 の PR-D… が未 landed で、20 件が増えた | 無し。owner と順は PM 1669 Q1 が決めた: CI/tools が doc comment だけの PR-D 1 本で 96 件を直し、PR-M1 の前に land する (§6.1) |
| PR-A1 / PR-A2 / default 行 rustdoc は未着手 | 全部 landed。clippy の列は全行緑、`default` 行の rustdoc は 1 件 (増えた分) | 無し。row-fixing の段 (§4.4 step 3) は済み。ただし C0 の三 OS の run (2 列と I4 / I5 の読み) はまだ (§5.3) |
| `mise run ci` も全行を走らせる (U0 §4.3、§6 PR-M1 の行: local の mirror (mise の `check-default`・`doc`・`doc-full`、`scripts/doc-changed.sh`) を退役させる、PM 559) | **PM 1671 (user の選択) と PM 1672 で置き換え**。local は今の形のまま。全行は GitHub の CI だけで走る | U0 の local の mirror の退役の部分だけを置き換える。CI 側の退役 (#585 の step と `doc` job) は U0 の通り。§4.9、§4.10。U0 の該当の文 8 か所は PR-M1 の erratum で直す (§4.14、PM 1673) |
| base で宣言するのは elidex-js の 2 profile と test-only 2 つ (§4.1) | test-only の feature が 2 つ増えた: `elidex-style/fixtures` (#770 / #773、2026-11-24)、`elidex-shaping/fixtures`。どちらも `[dev-dependencies]` からだけ有効 (`git grep -n fixtures origin/main -- '*Cargo.toml'`) | 無し。I1×I4 と I8 の規則 (feature を足す PR が宣言を負う) の通り、PR-M1 が自分の base で宣言する。doc 行が 2 本増える (§4.6) |
| `elidex-style/parallel` の §10 の穴 | PR-A2 で削除済み。穴は閉じた | 無し (I4×I8 の base の赤も消えた) |
| `main-protection` に required check が無い (§10 最後の項) | `CI result` が required。`feature-profiles` の赤は merge を止める | 強まる方向。PR-M1 は `ci-result` の `needs:` に `feature-profiles` を足し `doc` を外す (C1 の pin、`scripts/test_python_suites_ci.py:494-497`)。§4.8 |
| ci.yml / mise.toml の行番号 | 移動 (step は `ci.yml:132-133`、`doc` job は `:141-157`、`check-default` は `mise.toml:14-19`、`[tasks.ci]` は `:144-156`) | 無し |
| 指示 file の一覧 (§6 PR-M1 の行) | `deny.toml:3` が増えた (`check-default` を名指す)。pre-push の行は `:29`、`:33` に移動 | 無し。U0 の通り PR-M1 の base で grep し直す (§4.10)。`deny.toml` と pre-push の行は local の task を言うので、PM 1672 の後は直さない site (§4.10) |
| python-pin PR-2 の後に landing (§4.4 step 4、decision 150 (3)) | PR-2 は未 landed | 契約は無傷。PM 1669 Q2 で PR-M1 は PR-2 と独立 (PM 1376 の先例)。§6 |

### §0.4 U0 が PR-M1 の plan に預けた項目

control: `git grep -n "PR-M1's plan" origin/main -- docs/plans/2026-11-per-profile-build-matrix-umbrella.md` → 5 行 (`:214`、`:311`、`:364`、`:468`、`:474`)。ほかに U0 が PR-M1 に預けた測定と問い (I3×I7、§7 Q6 / Q8) と、lane の記録 (PM 651 MIN-2、PM 763、PM 634) を足す。

| 預けた項目 | 出所 | 閉じ方 |
|---|---|---|
| reader の invocation と format | U0 `:214` (I3×I4 (2)) | §4.4 |
| TOML の schema | U0 `:311` (§4.1) | §4.1 |
| deriver の実装の置き場 | U0 `:364` (§4.1) | §4.3 (Rust の workspace member) |
| timeout の再導出で値を下げてよいか | U0 `:468` (§4.3) | §4.11 (上げも下げも、導いた値にする) |
| 行の cost を census で測る | U0 `:474` (§4.3)、§7 Q8 | §5.3 (C0 の draft run と最終 run で脚ごとに)。macOS の参考値は §0.2 (D) |
| 行の間で成果物が再利用されるか | U0 I3×I7 | §5.3 (最終 run の後の再実行で `Fresh` を数える) |
| 既製の runner は `package.metadata` を読めるか | U0 §7 Q6 | 答えを要しない形で閉じる: deriver は外の runner を使わない (§4.3 の lens)。doc 行・de-dup・reader はどの runner にも無い |
| `check-default` を PR-A1 → PR-M1 の間だけ広げるか | PM 651 (PR-A1 review MIN-2) | **広げない**。§4.12。`check-default` は PR-M1 の後も local に残る (PM 1672) |
| elidex-js の暫定の merge 条件 (`cargo clippy -p elidex-js -- -D warnings`) | PM 763 | PR-M1 の landing で外す (§9) |
| C0 の rustdoc の数え方 (全 diagnostic、JSON の span) | PM 634 | §0.2 (A) の集計と §5.3 の C0 の報告で使う。列の verdict は `-D warnings` の exit code が正 |
| `#11-module-doc-single-home-guard` | slot ledger (Re-eval は PR-M1 の着地時) | 引き継ぎだけ書く (§9 item 4)。閉じない |

### §0.5 変更の記録

#### draft 1 → draft 2

| PM 1669 / scout | 何が変わったか | 節 |
|---|---|---|
| Q1 = (c) | 96 件は CI/tools の doc comment だけの PR-D 1 本。PR-M1 の前に land する。PR-D の後に増えた分は PR-M1 の doc だけの commit で直してよい。doc 以外の直しは PM へ。landing の知らせは PM が VM P4 と L3 に送る | §1.2、§5.3、§6、§6.1、§7、§9 |
| Q2 = (b) | python-pin PR-2 を待たない。PR-M1 は PR-2 と独立 | §0.3、§6、§7 |
| Q3 | 2 つの slot の Re-eval-date は PMO が 2027-01-15 に揃える。lane は何もしない | §7、§9 |
| Q4 | U0 が正。PR-M1 の commit が見直し plan の K の行に 1 行の改訂の注記を足す。landing list の注記は使わない | §1.1、§1.2、§4.10、§7、§9 |
| scout S1 | `cargo run` は bin を起こす前に lock を離す。単一の `cargo run` の step のまま。代替 (build の step + path で bin) は待ちが出た時の計画として残す | §4.3、§8 |
| scout S2 | rust-cache の既定の key は job ごとに別。`feature-profiles` は OS だけの matrix なので `key:` は要らない | §4.8、§8 |


#### draft 2 → draft 3

処置の file (`planreview-r1-dispositions.md`) の F1〜F22 と、PM 1670〜1672 の答え。

| 項目 | 何が変わったか | 節 |
|---|---|---|
| F1 | C0 が I4 / I5 を三 OS で読む (一時的な三 OS の step、U0 `:632`) | §0.2 (C)、§0.3、§5.3、§6 |
| F2 | PR-D の範囲を U0 `:625` の文にそろえた。`#[allow(rustdoc::…)]` と `cfg_attr(doc = …)` を退けた。control は `#[doc` / `cfg_attr` の行を doc comment に数えない | §6.1 |
| F3 | local の cost を PM へ (PM 1670 P1 → PM 1671 / 1672 で決定)。3 つの記録、増分の表、baseline、実装の後の再測定 | §4.9、§5.3 |
| F4 | `.github/actions/pinned-rust-toolchain/action.yml:6` を書き換えの表に | §4.10 |
| F5 | §9 item 6 の受け側: (i)(iii) は `#11-test-only-feature-boundary-guard`、(ii) は U0 `:627` が書いていないので slot の文案 | §4.13、§9 |
| F6 | 「同じ OS の中に軸を足す PR は `key:` を足す」を job の comment の中身に | §4.8 |
| F7 | git の依存の `cargo tree` の行を scratch の crate で測った。文法と fixture をその行から | §4.4、§5.1、§8 S3、§10 |
| F8 | 行の順を決め、再利用の測定は elidex-js の `default` 行 (後の `app` / `browser` が違う feature で compile する) | §4.3、§5.3 |
| F9 | timeout は cold と warm の大きい方から | §4.11 |
| F10 | deriver 自身の行が、走っている deriver の exe を書かないこと | §2、§3 |
| F11 | ECS-native check: N/A | §2 |
| F12 | draft 2 の本文の既存ブラウザの名 0 と、数えた command | §10 |
| F13 | ` (*)` を Cargo Book の `--no-dedupe` の文で引いた | §4.4 |
| F14 | §3 に 2 行 (cargo tree `--target`、cargo doc #target-selection)。M=15 | §3 |
| F15 | `packages[].features` が暗黙の feature を含むことを測った | §4.1、§10 |
| F16 | rustdoc の列の子から `CARGO_ENCODED_RUSTDOCFLAGS` を消す。主張の範囲 | §4.3、§4.5 |
| F17 | §9 item 3 を確かめるだけに (PM 1368) | §9 |
| F18 | PR-D の landing の時の台帳と VM P4 の state の直し | §9 item 9 |
| F19 | PR-D の手順に 2 つ (link の行き先を 1 件ずつ、`mod X;` に外側の doc を足さない) | §6.1 |
| F20 | L の行にも注記 (PM 1670 P2)。中身は `doc` job の退役だけ (PM 1672) | §1.1、§1.2、§4.10、§7 |
| F21 | README.md と tools.md に crate を足す。CLAUDE.md は直さない (tools.md が正、PM 1670 P3) | §1.1、§1.2、§4.10、§7 |
| F22 | local の `mise run` は machine 全体で 1 つ (`/drive` §8、PM 968)、ほかの測定と並べない (PM 1669) | §5.3 |
| PM 1671 / 1672 | local の `mise run ci` は今の形のまま。全行は CI だけ。退役は CI 側だけ、local の mirror は残す。`check-profiles` は `ci` に入れない。U0 の local の mirror の退役の部分を置き換える | §0.2 (D)、§0.3、§0.4、§1.1、§1.2、§2 (M7、M4×I7、M7×I6)、§4.9、§4.10、§4.12、§5.3、§7、§9 item 8 |
| (ついで) | §1.1 item 6 の節の参照の誤り (§4.12 → §4.13) を直した | §1.1 |

#### draft 3.1 → 承認後の改訂 1 (PM 1676)

pre-push gate の `/code-review` の IMP: 退役した step が見ていた「`web-storage` が有効で dev-only の feature が無効」の lint が、どの行にも無かった。

| 項目 | 何が変わったか | 節 |
|---|---|---|
| PM 1676 | elidex-storage-core と elidex-script-session に `profiles.web-storage.features = ["web-storage"]` を宣言。doc 行は 4 本走り、2 member の doc 行は de-dup。案 (b) (doc 行に clippy の列) は §4.6 を覆すので退けた | §0.2 (C)、§4.2、§4.6、§5.2 |

#### draft 3 → draft 3.1

Step 4.5 の再レビューの指摘と PM 1673 の答え。

| 項目 | 何が変わったか | 節 |
|---|---|---|
| IMP-1 → PM 1673 | U0 の erratum を PR-M1 の PR の中の 1 commit で入れる (§9 の landing の項目にはしない)。対象は I6 (`:183-185`)、I6×I7 の行 (`:227`)、§4.1 の Implementation home (`:367`)、§4.2 の Decision と folds の文 (`:380-381`、`:387`)、§4.3 の `doc` job の項 (`:450-454`)、mise parity の行 (`:462-463`)、§4.4 の調整の一覧 (`:552-554`)、§6 の PR-M1 の行 (`:626`) の 8 か所 (PM 1673 の 3 か所に、P5 = (a) (PM 1673 の訂正) で 5 か所を足した)。文案を逐語で書いた。前例 #623 `4b723d4b` の形 (その場の言い換え + PM の引用、別の commit) を確かめた。§0.3 の「U0 は編集しない」を書き換えた | §0.1、§0.3、§1.1、§1.2、§4.10、§4.14、§5.3、§7 |
| P5 = (a) (PM 1673 の訂正) | U0 の erratum を 3 か所から 8 か所に (E1〜E8)。`:367` は Python-pin PR-0 の T5 の文脈を保って括弧の中だけを言い換えた | §0.1、§0.3、§0.5、§1.1、§1.2、§4.10、§4.14、§5.3、§7 |
| focused check の反映 | IMP-1: E8 に E8d (`:34` の「deleted tasks」の括弧を消す) と E8e (「each names `check-profiles` / `feature-profiles`」を退役した CI の step・job を名指す site に絞る) を足し、E8b を E8e に吸収して消した。MIN-2: E4b (`:387` の「folds the CI mechanisms」) を E4 に入れた (8 か所のまま)。MIN-3: E5b (「keep the `doc` job」)。MIN-4: E7 の除外の文を grep の結果の後ろへ。MIN-5: E2 / E6 を「runs as a gate only in CI」に。MIN-6: §4.2 Decision の範囲を全一覧で `:380-381` に。MIN-7: 前例の承認の commit は件名に書かれている、に直し、PR-M1 の件名にも入れた | §0.1、§0.3、§0.5、§1.1、§4.10、§4.14、§7 |
| IMP-2 | slot 文案 `#11-a2-absence-prose-pointer` から行番号を除き、file と comment の内容で指す (PM 648) | §9 item 6 |
| MIN-3 | elidex-js の optional dependency 23 → 25。`packages[].features` の key 28 (暗黙 25 + 3) で §0.2 の「27 key + `default`」と合うことを `meta.json` で確かめた。ほかの「23」は rustdoc の件数 (§0.2 の #641 の行) で別物 | §4.1 |
| MIN-4 | `mise.toml:66-67` の「CI parity」の文を書き換えの対象に (`:79`、`doc-changed.sh:7-8` と同じ扱い) | §4.10 |
| MIN-5 | PR-D の検査式: 先頭の空白を許す、`////` を除く、fence の検査に control | §6.1 |
| MIN-6 → PM 1673 | `mise run ci` の wall の再測定は報告だけで gate ではない。同じ machine・同じ one-at-a-time、baseline 651.0 s との差を記録 | §4.9、§5.3 |
| MIN-7 | user が見た選択肢の本文を PM 1671 の relay の日本語の逐語に | §4.9 |
| MIN-8 | §3 に 2 行 (Cargo Book §3.6 #buildrustdocflags、§4.2.3 cargo check #description)。M=17。§2 F10 の引用に § 番号 | §2、§3 |
| PM 1673 (ほか) | F11 は処置のとおり。F18 は PMO が landing の時に file を確かめる。F10 は三 OS の run。Re-eval-date 2027-01-15 で確定。`check-profiles` は README に足さない | §1.1、§7、§9 item 6、§9 item 9 |

## §1 範囲

### §1.1 この PR がすること

1. **宣言** (I1): 7 member のうち 5 つの `Cargo.toml` に `[package.metadata.elidex.feature-profiles]` (NEW) を書く (§4.2)。
2. **deriver** `crates/tools/elidex-feature-profiles` (NEW): 宣言を読み、行と doc 行を導き、行ごとに 2 つの compile 列を直列に走らせ、結果を報告する。行の resolve を読む **reader** を持つ (I3×I4、PR-M2a / PR-M2b が再利用)。
3. **CI**: job `feature-profiles` (NEW)、三 OS。`ci-result` の `needs:` を直す。
4. **mise**: `check-profiles` (NEW)。手で呼ぶ task で、`[tasks.ci]` には入れない (PM 1671 / 1672、§4.9)。`[tasks.ci]` は今の形のまま。
5. **退役** (I6、CI 側だけ): ci.yml の `Clippy (default features, no dev-only feature)` の step と comment、`doc` job。local の mirror (mise の `check-default`・`doc`・`doc-full`、`scripts/doc-changed.sh`) は残す (PM 1672、§4.10)。
6. **書き換え**: 退役した CI の step・job を名指す file (§4.10)。fixture の step の comment。3 つの `Cargo.toml` の profile の prose を宣言への pointer に (§4.13)。
7. **timeout**: 自分の run から導く (§4.11)。
8. **見直し plan の注記** (PM 1669 Q4、PM 1670 P2、PM 1672): `docs/plans/2026-12-tooling-review.md` の K の行と L の行に 1 行ずつ改訂の注記を足す (§4.10)。
9. **crate の一覧** (PM 1670 P3): `README.md:57-59` の tree と `docs/architecture/tools.md` に新しい crate を足す (§4.10)。`check-profiles` は README に足さない (PM 1673)。
10. **U0 の erratum** (PM 1673 とその訂正): U0 の I6 (`:183-185`)、I6×I7 の行 (`:227`)、§4.1 の Implementation home (`:367`)、§4.2 の Decision と folds の文 (`:380-381`、`:387`)、§4.3 の `doc` job の項 (`:450-454`)、mise parity の行 (`:462-463`)、§4.4 の調整の一覧 (`:552-554`)、§6 の PR-M1 の行 (`:626`) の 8 か所を、PM 1671 / 1672 の決定 (local の `mise run ci` は今の形のまま、退役は CI 側だけ) に合わせて書き換える。feature の commit と分けた 1 commit。文案は §4.14。

### §1.2 この PR がしないこと

- I5 (不在の宣言、forbidden / unknown の検査、`scripts/check-fixture-boundary.sh` の吸収) — PR-M2a。I4 (完全性) — PR-M2b。test の列 — PR-T。U0 の順のまま。
- private items の rustdoc 警告 96 件の修正 — PR-D (CI/tools、PR-M1 の前の別の PR、PM 1669 Q1、§6.1)。PR-D の後に増えた分だけは PR-M1 の doc だけの commit で直してよい (§5.3)。
- U0 の erratum 8 か所 (§4.14) 以外の U0 の編集。python-pin umbrella の編集。道具の見直し plan (`docs/plans/2026-12-tooling-review.md`) は K の行と L の行の 1 行ずつの注記 (§4.10) だけで、ほかは編集しない。
- local の `mise run ci` の形を変えること (PM 1671 / 1672)。local の mirror (`check-default`・`doc`・`doc-full`・`scripts/doc-changed.sh`) を消さない。`[tasks.ci]` の `depends` を変えない。
- CLAUDE.md の編集。Architecture の表は文書の索引で、crate の一覧の正は `docs/architecture/tools.md` (tools.md が正、PM 1670 P3)。
- `check` job の `--all-features` の step (test の configuration、I6)。`check` の `timeout-minutes: 20`。

## §2 Coupled invariants

U0 の I1〜I8 と 28 組が正 (U0 §2)。ここでは言い直さない。この PR だけが持つ不変条件を M1〜M7 として足し、U0 のどの I と交わるかを表にする。

- **M1 — 宣言を読むのは deriver だけ** (I1)。ci.yml・mise.toml・他の script は宣言を読まず、行も並べない。PR-M2a / PR-M2b も deriver の中に足す。
- **M2 — 誤りは赤、落とさない** (I2)。読めない宣言、未知の key、member に無い feature の名、`default` という名の profile、cargo の失敗、読めない reader の行、行の member が resolve に現れないこと、行が 0 本の member — どれも赤。黙って行を減らす経路は無い。
- **M3 — skip の mode が無い** (U0 PR-M1 の受け入れ)。deriver は引数を取らない。一部の member だけ、一部の列だけ、report-only の mode を持たない。C0 の report-only は merge しない scratch commit の `continue-on-error` だけ (U0 §7)。
- **M4 — job 境界** (`ci.yml:256-265`)。`feature-profiles` は Rust の toolchain だけを宣言する job。deriver は Rust で書き、ほかの言語の runtime を要しない。mise.toml に `python` を書かない (T5 clause 4、`scripts/tracked_tool_config.py:28-31`)。
- **M5 — 集約** (`ci.yml:330-356`)。`ci-result` の `needs:` は他の全 job。`feature-profiles` を足し、`doc` を外す。`tools` job の C1 の pin (`scripts/test_python_suites_ci.py:494-497`) がこれを確かめる。
- **M6 — path filter** (U0 §4.1 の entry-point の制約)。deriver は `crates/**` の下、宣言は `Cargo.toml`、job は ci.yml、task は mise.toml。全部 `rust` filter (`ci.yml:34-61`) の中。filter の行は足さない。
- **M7 — 退役と追加は同じ commit 列の同じ PR** (I6×I8)。`main` のどの commit にも、退役した CI の step / job と行の両方が有る、または両方が無い、ということが無い。退役は CI 側だけ (PM 1672)。local の mirror は退役しないので、この組に入らない。

**deriver 自身の行** (F10): deriver は workspace member なので、自分の `default` 行の clippy の列と rustdoc の列を、自分が走っている間に走らせる。Windows では `cargo run` が子を spawn して待つ (§8 S1) ので、その間 bin の exe は存在し続ける。それでも 2 つの列は bin の exe を書かない。根拠: clippy は check の mode で、code generation の最後の段をしない (Cargo Book §4.2.3 cargo check の #description、出力は metadata で、link した exe ではない)。rustdoc の列は `target/doc` に文書を書くだけ (Cargo Book §4.2.6 cargo doc の #target-selection は bin も文書にすると書くが、文書にすることは exe を作ることではない)。PR-M1 自身の三 OS の run がこれを確かめる (§5.3)。Windows で exe を書こうとすれば、使用中の file の書き込みの失敗として赤になるので、黙っては通らない。

**ECS-native check: N/A — no component / trait / marker / side-store / per-entity state is added.** この PR が足すのは CI の job、manifest の metadata の表、道具の crate (engine の外の bin)、文書だけ。

| 組 | 交わり |
|---|---|
| M1×I1 | 宣言の唯一の reader が deriver。U0 の I1×I2 (deriver は `cargo metadata --format-version 1` だけを読む) をそのまま実装する |
| M1×I3×I4 | resolve の reader も deriver の中に 1 つ (PM 583)。doc 行の導出が最初の利用者、PR-M2a / PR-M2b が再利用 |
| M2×I2 | 非空の保証 (member ごとに行 ≥ 1、doc 行 1 本) を deriver が最後に数える。足りなければ赤 |
| M2×I3×I4 (3) | reader の fail-closed は §4.4 の文法で定義する。文法に合わない行は赤 |
| M3×I8 | skip の mode が無いので、緑の run は全行が走って緑だったことだけを意味する |
| M4×I7 | 同じ entry point (`cargo run -p elidex-feature-profiles`) を CI と mise の `check-profiles` が呼ぶ。追加の install も runtime も無い。`check-profiles` は `ci` に入らない (PM 1671 / 1672) |
| M4×python-pin | deriver は Python の entry point ではないので、python-pin PR-2 の entry point の母集団 (E1) に入らない。PR-2 との重なりは ci.yml の文面だけ (§6) |
| M5×I6 | `doc` job を消すと `needs:` に無い名が残る → C1 が赤。`feature-profiles` を足して `needs:` に無い → C1 が赤。どちらも同じ PR で直す |
| M5×I8 | `feature-profiles` の赤は `CI result` を赤にし、merge を止める (required check)。だから land-green (I8) は今は慣習ではなく構造で守られる |
| M6×I7 | filter に行を足さないので、deriver だけを変える PR も job を走らせる (tamper path が無い) |
| M7×I6 | 退役 (CI の step・job) と追加 (job・task・宣言・deriver) を 1 PR にする。分けると、片方だけの commit が `main` にできる。local の mirror は残る (PM 1672) ので、退役の対象ではない |

## §3. Spec coverage map

web の仕様の algorithm には触れない (web spec の行は無い)。下の行は設計が頼る Cargo の挙動で、U0 §3 と同じく pin した toolchain 1.99.1 に付く Cargo Book (`~/.rustup/toolchains/1.99.1-aarch64-apple-darwin/share/doc/rust/html/cargo/`) を手で確かめた。§ 番号は U0 §3 と同じ数え方。U0 §3 の注 (a)〜(c) がここにも当てはまる (Cargo Book は preflight の label に無いので soft-warn)。

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| Cargo Book §3.3.3 Dependency Resolution | #features | `--workspace` や複数の `-p` は feature を統合する。別の invocation なら統合しない | 行ごとに `-p <member>` 1 つ (§4.5) | ✓ | no |
| Cargo Book §3.4 Features | #feature-resolver-version-2 | lib / bin の build は dev-dependency の feature を有効にしない | compile 列は lib + bin だけ (§4.5) | ✓ | no |
| Cargo Book §3.4 Features | #resolver-version-2-command-line-flags | `--features` / `--no-default-features` は `-p` で選んだ package に効く | 行と doc 行の flag の形 (§4.5、§4.6) | ✓ | no |
| Cargo Book §3.4 Features | #optional-dependencies | `dep:` の無い optional dependency は暗黙の feature になる | 宣言の検査で名を照合する集合 (§4.1) | ✓ | no |
| Cargo Book §3.1 The Manifest Format | #the-metadata-table | `package.metadata` は Cargo が無視し、道具が使う | 宣言の置き場 (§4.1) | ✓ | no |
| Cargo Book §4.3.5 cargo metadata | #json-format | `packages[].metadata`、`packages[].features`、`workspace_members`、`manifest_path` | deriver の入力 (§4.3) | ✓ | no |
| Cargo Book §4.3.5 cargo metadata | #description | `--format-version` を付けることを勧める | deriver の呼び方 (§4.3) | ✓ | no |
| Cargo Book §3.6 Configuration | #buildrustdocflags | 追加の flag の source は 4 つで互いに排他。`CARGO_ENCODED_RUSTDOCFLAGS`、`RUSTDOCFLAGS`、`target.<triple>` / `target.<cfg>` の `rustdocflags`、`build.rustdocflags` の順に見て、最初のものだけを使う | rustdoc の列の子の環境: `RUSTDOCFLAGS` を置き、`CARGO_ENCODED_RUSTDOCFLAGS` を消す (§4.3、F16) | ✓ | no |
| Cargo Book §4.2.3 cargo check | #description | code generation の最後の段をせず、metadata を disk に残す | clippy の列は exe を書かない。deriver 自身の行 (§2、F10) | ✓ | no |
| Cargo Book §4.2.6 cargo doc | #option-cargo-doc---document-private-items | 非公開の item も文書にする | rustdoc の列 (§4.5) | ✓ | no |
| Cargo Book §4.2.6 cargo doc | #option-cargo-doc---no-deps | 依存の文書は作らない | doc 行が要る理由 (§4.6) | ✓ | no |
| Cargo Book §4.2.6 cargo doc | #target-selection | target を選ばなければ、選んだ package の bin と lib の target を全部文書にする | rustdoc の列が bin も読むこと、deriver 自身の行 (§2) | ✓ | no |
| Cargo Book §4.3.8 cargo tree | #option-cargo-tree---format | `{f}` は有効な feature の comma 区切り | reader の format (§4.4) | ✓ | no |
| Cargo Book §4.3.8 cargo tree | #option-cargo-tree---prefix | `none` は平らな一覧 | reader の format (§4.4) | ✓ | no |
| Cargo Book §4.3.8 cargo tree | #option-cargo-tree---edges | 既定は `normal,build,dev` | reader は `-e normal,build` (§4.4) | ✓ | no |
| Cargo Book §4.3.8 cargo tree | #option-cargo-tree---target | 既定は host の platform | reader に `--target` を付けない。脚ごとに host で読む (§4.4、§0.2 (C)) | ✓ | no |
| Cargo Book §4.3.8 cargo tree | #feature-unification | cargo tree は build と厳密に同じとは保証しない | compile 列が正、reader は近似 (§4.4) | ✓ | no |

**Breadth**: K=1 (Cargo Book)、M=17。

**縛る repo の規則 (§ 番号なし)**: CLAUDE.md の Design discipline (One issue one way、dead code、Supported-surface testing、Edge-dense)、`## CI` (ci.yml の job の comment が正)。ci.yml の job 境界の規則 (`:256-265`)、`tools` job の timeout の規則 (`:270-301`)、`ci-result` の comment (`:330-343`)。PM 1662 / 1663 / 1665 (tier と線引き)。U0 が挙げる PM の決定 (U0 §3 の下の段落)。

### §3.1 User-input touch audit

無し。web content が届く行は無い。変えるのは CI、manifest の metadata の表、道具の crate、文書だけ。

## §4 設計

### §4.1 宣言の schema (U0 `:311` を閉じる)

```toml
[package.metadata.elidex.feature-profiles]
test-only = ["fixtures"]

[package.metadata.elidex.feature-profiles.profiles.app]
features = ["engine"]
```

- `feature-profiles` の表が持てる key は 2 つ: `profiles` (表) と `test-only` (文字列の配列)。ほかの key は赤。
- `profiles` の各 entry は profile 名 → 表。PR-M1 で持てる key は `features` (文字列の配列) だけ。PR-M2a が `absent` を足す。表にしておくのは、PR-M2a が形を変えずに key を足せるようにするため。
- profile 名 `default` は赤 (暗黙の `default` 行がある。I1)。
- `features` と `test-only` の各名は、その member の `cargo metadata` の `packages[].features` の key (暗黙の feature を含む) に有ること、`default` でないこと、配列の中で重ならないこと。違えば赤。
- **`packages[].features` が暗黙の feature を含むことの測定** (F15、`b69c2313`、rustc 1.99.1 / cargo 1.99.1、`cargo metadata --no-deps --format-version 1 --locked`): elidex-js の optional dependency 25 個は、manifest のどこにも `dep:` で書かれていない (`engine` は `"base64"` のように素の名で並べる)。25 個とも `packages[].features` に key として出る (`packages[].features` の key は 28 = 暗黙の 25 + `engine`・`compat-webapi`・`default`。§0.2 の「27 key + `default`」と合う。§10 の `meta.json` で数えた。対照: `git show origin/main:crates/script/elidex-js/Cargo.toml` の中で `optional = true` の行を `/usr/bin/grep -c` で数えると 25。U0 I5×I8 の「`engine` lists all 25 of `elidex-js`'s implicit features」とも合う)。値は cargo が足した `["dep:<名>"]` (例: `"base64": ["dep:base64"]`)。manifest にその key は無い (`crates/script/elidex-js/Cargo.toml` の `base64` は `:98` の依存の行だけ)。**対照**: elidex-script-session の optional dependency `elidex-storage-core` は `web-storage = ["dep:elidex-storage-core", …]` で `dep:` を使う。`packages[].features` に `elidex-storage-core` の key は無い (Cargo Book §3.4 #optional-dependencies の「`dep:` を使えば暗黙の feature は作られない」の通り)。だから deriver はこの集合をそのまま照合に使えて、暗黙の feature を自分で足さない。
- `features = []` は許す (`--no-default-features` の configuration。default が空でない member なら意味がある)。
- `package.metadata.elidex` の下の `feature-profiles` 以外の key は deriver の関知外 (別の道具の置き場)。
- 同じ feature を `features` と `test-only` の両方に書くのは I5 の宣言誤り (U0 I5) だが、分類は PR-M2a のもの。PR-M1 では検査しない (PR-M2a が足す)。

**flat な形を退けた理由**: profile 名と `test-only` が同じ表に並ぶと、`test-only` という名の profile が書けてしまい、key の意味が文脈で決まる。入れ子にすれば key の意味は場所だけで決まる。

### §4.2 base で宣言するもの

| member | 宣言 | 由来 |
|---|---|---|
| elidex-js | `profiles.app.features = ["engine"]`、`profiles.browser.features = ["engine", "compat-webapi"]` | U0 §4.1。名は `crates/script/elidex-js/Cargo.toml:15-17` |
| elidex-ecs | `test-only = ["fixtures"]` | U0 §4.1 (PM 573) |
| elidex-net | `test-only = ["test-hooks"]` | U0 §4.1 (PM 573) |
| elidex-style | `test-only = ["fixtures"]` | **base の移動** (§0.3)。有効にするのは `[dev-dependencies]` だけ (`crates/core/elidex-render/Cargo.toml:27`、`crates/layout/elidex-layout/Cargo.toml:26`) |
| elidex-shaping | `test-only = ["fixtures"]` | **base の移動**。有効にするのは `[dev-dependencies]` だけ (`elidex-render:28`、`elidex-layout-block:20`、`elidex-layout-multicol:20`) |
| elidex-storage-core | `profiles.web-storage.features = ["web-storage"]` | PM 1676 (下) |
| elidex-script-session | `profiles.web-storage.features = ["web-storage"]` | PM 1676 (下) |

elidex-storage-core と elidex-script-session の `web-storage` は product (browser 行が有効にする、U0 §4.1)。それでも 2 member は profile として宣言する (PM 1676)。browser 行の `cargo clippy -p elidex-js` は 2 member を compile するが lint の対象は `-p` の member だけなので、宣言しないと「`web-storage` が有効で dev-only の feature が無効」の 2 member を lint する列がどこにも無い (退役した `Clippy (default features, no dev-only feature)` の step はこれを workspace の和で見ていた)。2 member の doc 行はこの行と resolve が等しいので de-dup される (§4.6)。

### §4.3 deriver (U0 `:364` を閉じる)

**置き場**: workspace member `crates/tools/elidex-feature-profiles` (NEW)。bin 1 つ。依存は workspace の `serde_json` だけ (`Cargo.toml:101`)。`crates/tools/` には既に elidex-crawler と elidex-wpt がある。自分も member なので、自分の `default` 行を持つ (55 member)。

**流れ** (引数なし、M3):

1. `cargo metadata --no-deps --format-version 1 --locked` を読む。`workspace_members` から member を、各 package の `features`・`metadata`・`manifest_path` を得る。
2. 各 member の宣言を §4.1 で検査する。誤りは「宣言の誤り」の赤い行として記録し、その member の他の行も赤にする (落とさない、M2)。
3. 行を導く: member × ({`default`} ∪ 宣言した profile)。**順は決まっている**: member は `workspace_members` の順、member の中は `default` が先で、profile は名の順 (elidex-js なら `default` → `app` → `browser`)。§5.3 の再利用の測定がこの順に頼る。
4. 各行の resolve を reader (§4.4) で読む。
5. doc 行を導く (§4.6) と de-dup (§4.7)。
6. 行ごとに clippy の列と rustdoc の列を走らせる (§4.5)。de-dup された doc 行は走らせない。全行を最後まで走らせる (途中で止めない)。
7. 報告 (§4.3 の下) を出し、赤が 1 つでもあれば exit 1。

**cargo の子の呼び方**: 子は全部 `--locked` を付ける (行が `Cargo.lock` を書き換えない)。stdout / stderr は CI の log にそのまま流す。ただし reader の `cargo tree` は stdout を取り込む。rustdoc の列だけ、子の環境で `RUSTDOCFLAGS` を `-D warnings` に置き換え、**`CARGO_ENCODED_RUSTDOCFLAGS` を消す** (`env_remove`)。Cargo Book §3.6 #buildrustdocflags の通り、cargo は `CARGO_ENCODED_RUSTDOCFLAGS` を `RUSTDOCFLAGS` より先に見るので、`RUSTDOCFLAGS` を置くだけでは継いだ値が勝ちうる。この 2 つで、rustdoc の flag を決める場所はここ 1 つになる (U0 §4.3)。**主張の範囲**: 同じ節は、互いに排他の 4 つの source を順に見て最初の 1 つを使う、と書く (`CARGO_ENCODED_RUSTDOCFLAGS` → `RUSTDOCFLAGS` → config の `target.<triple>.rustdocflags` / `target.<cfg>.rustdocflags` → `build.rustdocflags`。最後のものは環境変数 `CARGO_BUILD_RUSTDOCFLAGS` でも置ける)。だから 1 つ目を消して 2 つ目を置けば、3 つ目と 4 つ目は使われない。主張はこの 4 つの source についてだけで、`cargo rustdoc` の追加の引数 (deriver は使わない) は含まない。ほかの環境変数は触らない。

**報告**: 行 × 列ごとに 1 行。`<verdict> <列> <member> <profile|doc> <秒>`。de-dup された行は `shared-with <行>` を付けて出す (I2×I3)。最後に、行の数・doc 行の数 (走らせた数と de-dup の数)・member の数・赤の数を出し、非空の保証 (I2) を数で示す。

**`cargo run` の lock**: 子は同じ target dir で cargo を呼ぶ。scout の読み (§8 S1) では、`cargo run` は build の lock と package cache の lock を離してから bin を起こす。だから子と lock を取り合わない。設計は単一の `cargo run` の step のまま (§4.8、§4.9)。確かめるのは PR-M1 自身の三 OS の CI run (§5.3)。そこで待ちが出たら、代替に切り替える: build と起動を 2 step に分け (`cargo build --locked -p elidex-feature-profiles` の後に bin を path で起こす)、bin の path は `cargo metadata` の `target_directory` から取る。CI と mise の entry point は同時に変え、同じ形に保つ (M4×I7)。

**決め方の lens** (U0 §4.1 の要件と CLAUDE.md の原則):

| 原則 | Rust の member | Python (tools job の流儀) | bash + jq | 既製の runner |
|---|---|---|---|---|
| job 境界 (`ci.yml:256-265`) | 選ぶ: Rust job は Rust だけ宣言 | 退ける: runtime の宣言が要り、pin の admission と python-pin PR-2 の entry point の母集団に入る | 退ける: jq は runner の image 次第 | 退ける: install の step が増える |
| One issue, one way | 選ぶ: reader・deriver・test が 1 つの crate | – | – | 退ける: doc 行・de-dup・reader は runner の外に第 2 の実装が要る |
| Ideal over pragmatic | 選ぶ: JSON を型で読む、fail-closed を test で固める | – | 退ける: shell の文字列処理で fail-closed を保つのは難しい | – |
| T5 clause 4 | 選ぶ: mise.toml に `python` を書かない | 退ける | – | – |
| tier (1) の厳密さ (PM 1662) | 選ぶ: test は `check` job の nextest で engine と同じに回る | – | – | – |

全行が Rust の member を選ぶので、PM に聞かずに決める。

### §4.4 reader (U0 `:214` を閉じる)

**invocation** (行ごと、doc 行の導出でも同じ):

```sh
cargo tree --locked -p <member> <row flags> -e normal,build --prefix none --format '{p}|{f}|'
```

- `-e normal,build`: dev の edge を読まない (U0 I3×I5)。
- `--target` は付けない: host の platform (U0 I2×I5、脚ごとに 3 つの host)。
- `--format '{p}|{f}|'`: U0 §4.1 は `'{p} {f}'` で測った。区切りを `|` にするのは、`{p}` が path を含み (空白を含みうる)、`{f}` が空のこともあるので、空白区切りでは境目が文脈で決まるため。feature の名に `|` は入らない。

**一行の文法** (b69c2313 で測った形。scratch の `meas/tree/` の 56 行分、0 件が文法から外れる):

```
<name> v<version>[ (proc-macro)][ (<source>)]|<features>|[ (*)]
```

- `<source>` は path の package (workspace member を含む) と git の package にだけ付く。crates.io の package には付かない。
- **git の package の `<source>`** (F7、scratch の crate で測った。§8 S3): `<repo の URL>[?<参照>]#<commit の先頭 8 桁>`。`git+` の接頭辞は付かない (`Cargo.lock` の `source = "git+file:///…#<40 桁>"` とは形が違う)。測った 2 行 (scratch の path は `…` に縮めた):
  - 参照なし: `gdep v0.3.1 (file:///…/f7/gdep#c4338c75)|extra,other|`
  - `branch = "main"`: `gdep v0.3.1 (file:///…/f7/gdep?branch=main#c4338c75)|extra,other|`
- **workspace の proc-macro の member は `(proc-macro)` と path の 2 つの括弧を持つ** (`elidex-plugin-macros v0.1.0 (proc-macro) (/…/crates/core/elidex-plugin-macros)|`)。空白区切りの素朴な正規表現はこの行を読めず、fail-closed で赤になった (測定)。文法はこの形を含める。
- `<features>` は comma 区切りで、空でもよい。
- ` (*)` は既に出た package の印。Cargo Book §4.3.8 cargo tree #option-cargo-tree---no-dedupe: 「Usually, when a package has already displayed its dependencies, further occurrences will not re-display its dependencies, and will include a (*) to indicate it has already been shown.」。reader は `--no-dedupe` を付けない。印の付いた行も key と feature を持つので、読み方は同じ (和集合)。

**読み方**:

- package の key は (name, version, source)。workspace member は source の path を `cargo metadata` の `manifest_path` の dir と照合して決める。
- **同じ key が違う feature の集合で出ることがある** (測定: browser 行で `hashbrown`・`phf_shared`・`pulley-interpreter`・`cranelift-bitset`・`wasmtime-internal-core` の 5 つ。host 向けと target 向けの build が分かれるもの。workspace member には 0)。reader は key ごとに和集合を取る。「その行のどこかで有効」が I4 / I5 の問いだから。
- **fail-closed** (U0 I3×I4 (3)): cargo の rc ≠ 0、文法に合わない行、行の member が出ないこと (proc-macro の member を含めて path で照合する)、出力が 0 行 — どれも赤。
- 出力 (行の resolve) は package の key → feature の集合。U0 の reader contract の (2) の「package ごとの解決済み feature の集合」そのもの。

### §4.5 2 つの compile 列 (U0 §4.3)

行ごとに次の 2 つ。`<row flags>` は `default` 行なら無し、profile なら `--no-default-features --features <list>`。

```sh
cargo clippy --locked -p <member> <row flags> -- -D warnings
RUSTDOCFLAGS='-D warnings' cargo doc --locked -p <member> --no-deps --document-private-items <row flags>
# 2 行目の子の環境からは CARGO_ENCODED_RUSTDOCFLAGS を消す (§4.3)
```

列の verdict は exit code。順は clippy → rustdoc。順は verdict に効かない (U0 I3×I8)。

### §4.6 doc 行 (U0 I2)

member ごとに 1 本。feature の集合は (a) その member の `[features]` の key のうち、どれかの行の resolve でその member に有効なもの、と (b) 宣言した `test-only`。flag は `--no-default-features --features <集合>`。rustdoc の列だけを走らせる。I4 / I5 はこの行の resolve を数えない (U0 I4、I5)。

base で走る doc 行 (測定、§0.2 (C) の resolve から導いた): elidex-ecs {fixtures}、elidex-net {test-hooks}、**elidex-style {fixtures}**、**elidex-shaping {fixtures}** の 4 本。elidex-storage-core と elidex-script-session の doc 行 {web-storage} は、§4.2 の `web-storage` 行と同じ resolve → de-dup (PM 1676。それまでは 6 本走っていた)。elidex-js の doc 行は 27 feature で browser 行と同じ resolve → de-dup。ほかの 48 member と deriver 自身は feature が無く、`default` 行と同じ → de-dup。

### §4.7 de-dup (U0 I2×I3)

同じ member の 2 つの行 (doc 行を含む) は、reader が返す resolve 全体 (全 package の key → feature の集合) が等しい時だけ 1 つにまとめる。まとめた行は走らせず、`shared-with` で報告する。base で de-dup される通常の行は無い (elidex-js の 3 行は resolve が全部違う、測定)。

**判定に resolve 全体を使う理由**: member の feature の集合だけを比べても今は同じ答えになるが、全体の比較なら「どこか 1 か所でも違う configuration は別に走る」が理由を要さずに成り立つ。

### §4.8 CI の job

```yaml
feature-profiles:
  name: Feature profiles
  needs: changes
  if: needs.changes.outputs.rust == 'true' || github.event_name == 'push'
  timeout-minutes: <§4.11>
  strategy:
    fail-fast: false
    matrix:
      os: [ubuntu-latest, macos-latest, windows-latest]
  runs-on: ${{ matrix.os }}
  steps:
    - uses: actions/checkout@v6
    - uses: ./.github/actions/pinned-rust-toolchain
    - uses: Swatinem/rust-cache@v2
    - name: Run every row (members x feature profiles, clippy + rustdoc)
      run: cargo run --locked -p elidex-feature-profiles
```

- 置き場は `check` の後、`doc` の跡。job の comment に: 何を確かめるか (§0 の cfg hygiene)、行は宣言から導くこと (行の一覧を ci.yml に書かない)、退役した step と `doc` job の後継であること、timeout の導き方 (§4.11)、**同じ OS の中に matrix の軸を足す PR は `Swatinem/rust-cache` に `key:` を足すこと** (§8 S2。足さないと同じ OS の脚が 1 つの cache を取り合う)。U0 の理由は U0 を指す (言い直さない)。
- fonts の install は要らない (test を走らせない)。nextest も要らない。
- `Swatinem/rust-cache@v2` は `with:` を書かない。今の `check` (`ci.yml:98`) と `doc` (`:152`) と同じ形。既定の key は job ごとに別なので (§8 S2)、`feature-profiles` の保存は `check` の cache を上書きしない。matrix の軸は `os` だけで、脚は OS で key が分かれる。同じ OS の中に別の軸を足す時は、その PR が `key:` を足す。
- `ci-result`: `needs:` を `[changes, check, feature-profiles, deny, trip-wires, tools]` にする。comment の「`check`, `doc` and `deny` are skipped only by the path filter」(`:336-338`) を `feature-profiles` に直す。
- `check` job: `:116-133` (退役する step とその comment) を消す。fixture の step の comment (`:135-137`) は「上の comment が名指す assertion」をやめ、自分で言い切る形にする (U0 §4.2。script の scope は script の header `:6-8`)。

### §4.9 mise と local (PM 1671 / 1672)

**決定 (PM 1671、user の選択 B)**: PR-M1 の後も、local の `mise run ci` は今の形のまま。全行 (clippy の列と rustdoc の列) は GitHub の CI だけで走る。user が見た選択肢の本文 (PM 1671 の relay の本文、逐語): 「手元はこれまでどおり、全ての組み合わせは GitHub の CI だけで走らせる。悪い点: 組み合わせごとの失敗に push の後の CI で初めて気づく」。U0 の「local も全行を走らせる」の部分 (U0 §4.3、§6 PR-M1 の行の local の mirror の退役、PM 559) はこの決定で置き換わる。

**local は早い網、CI が gate。**

**local の mirror は残す (PM 1672 = (a))**: mise の `check-default`・`doc`・`doc-full`、`scripts/doc-changed.sh` の fast path は消さない。`[tasks.ci]` の `depends` は変えない。理由: user が見たのは「手元はこれまでどおり」(PM 1671)。mirror を消すと、user が見ていない local の変化 (local の CI から doc の検査が消える) が増える。PR-M1 が退役させるのは CI 側だけ (§4.10)。

**deriver の mise の task** (`ci` には入れない):

```toml
[tasks.check-profiles]
description = "Run every feature-profile row (clippy + rustdoc, private items) on this host. Not part of ci."
run = "cargo run --locked -q -p elidex-feature-profiles"
```

comment に: CI の `feature-profiles` job と同じ entry point。host の OS の脚だけを走らせ、残り 2 脚は CI だけ。`ci` に入れない理由 (PM 1671 / 1672: local は早い網、CI が gate)。push の前に CI の行を手元で見たい時に手で呼ぶ。

**判断の材料として残す表 (増分)**: 下の値は PM 1671 の判断の材料。決定は上の通りで、この表は決定を変えない。

| 項目 | 値 | head と toolchain | 出所 |
|---|---|---|---|
| 今の `mise run ci` の wall (baseline) | 651.0 s。一番長い task は `test-all` の 648.8 s | `82253f8a`、rustc 1.99.1、macOS のこの machine、mise の task は並列、1 回 | ドライバーの測定 (PM 1670) |
| 全行を 1 回走らせる分 (依存が cold) | ≈ 305 s | `b69c2313`、rustc 1.99.1、macOS | §0.2 (D) |
| 全行を 1 回走らせる分 (依存が warm) | ≈ 238 s | 同上 | §0.2 (D) |

- 増分の 2 つの値は、行を直列に走らせた時の合計。`mise run ci` の並列の task の中で走らせた時の wall の増分ではない (測っていない)。
- 関わる記録: PM 1638 (Codex の lane は CI の高速化が終わるまで止める)。道具の見直し plan `:192` (lane の順は local の wall が ≈ 390 s から ≈ 100 s に下がる前提。**この値は python-suites (`tools-test`) の wall で、`mise run ci` の wall ではない**)。slot `#11-local-ci-exclusive-lock`。

**実装の後の再測定 (報告だけで gate ではない、PM 1673)**: PR-M1 の実装の後に `mise run ci` の wall を 1 回測り、PR body で報告する。比較の条件は baseline と同じ machine・同じ one-at-a-time の条件 (machine 全体で local の `mise run` は同時に 1 つ、ほかの測定と並べない)。記録するのは baseline 651.0 s (`82253f8a`、1 回) との差。`[tasks.ci]` を変えないので差は小さいと見込むが、差の大きさで merge を止めない。差が大きい時は PM に報告する (§5.3)。

### §4.10 退役と書き換え

**退役は CI 側だけ (PM 1671 / 1672)**。U0 §6 の PR-M1 の行は、CI の step・job と local の mirror (mise の `check-default`・`doc`・`doc-full`、`scripts/doc-changed.sh`) を一緒に退役させる。そのうち local の mirror の部分は PM 1671 / 1672 が置き換えた (§4.9)。PR-M1 が退役させるのは ci.yml の #585 の step (`Clippy (default features, no dev-only feature)`) と `doc` job だけで、後継は `feature-profiles`。

`b69c2313` で grep した (U0 §6 の PR-M1 の行の 3 つの command に、CI の 2 つを名指す文の grep を 1 つ足した。PR-M1 の base でもう一度回す):

```sh
git grep -n 'check-default'
git grep -n -e 'default-features clippy' -e 'clippy --workspace -- -D warnings' -- ':!docs/plans'
git grep -n -e 'doc-full' -e 'mise run doc' -e 'doc-changed' -e 'cargo doc --workspace' -e 'tasks\.doc' -e 'doc steps' -- ':!docs/plans' ':!crates'
git grep -n -i -e 'doc job' -e 'default-features step' -e 'workspace doc' -e 'matches GitHub Actions' -e 'doc / deny' -- ':!docs/plans' ':!crates'
```

4 つ目の grep の `b69c2313` の hit: `mise.toml:17`、`:62`、`:79`、`scripts/doc-changed.sh:8`、`:28`、`:41`、`.github/actions/pinned-rust-toolchain/action.yml:6`。`doc-changed.sh:28` と `:41` は local の fast path の log の文で、(2) に入る。

hit は 2 種類に分ける。(1) 退役する CI の step・job を、生きたものとして名指す site → 直す (下の表)。(2) local の `mise run ci` と local の task (`check-default`・`doc`・`doc-full`・`doc-changed.sh`) を名指す site → 残す。task は残るので、文は正しいまま (下の「直さない site」)。

| site | 何をする |
|---|---|
| `.github/workflows/ci.yml:116-133` | 消す (step と comment) |
| `.github/workflows/ci.yml:135-137` | fixture の step の comment を言い切る形に |
| `.github/workflows/ci.yml:141-157` | `doc` job を消す |
| `.github/workflows/ci.yml:330-347` | `ci-result` の comment と `needs:` (§4.8) |
| `.github/actions/pinned-rust-toolchain/action.yml:6` | comment の job の一覧「ci.yml check / doc / deny, audit.yml」の `doc` を `feature-profiles` に |
| `mise.toml:16-18` (`[tasks.check-default]` の comment) | 「`check` job の default-features の step と同じ。その comment が理由の正」→ step が消えるので、理由 (lib + bin、dev-only の feature を有効にしない、resolver 2 の統合で `--all-features` が隠すもの、`ci.yml:116-131` の今の文) を task の comment に自分で書く。CI で同じ性質を見るのは `feature-profiles` の各 member の `default` 行、と書く。task は残す |
| `mise.toml:62-67` (`[tasks.doc]` の comment) | 2 つの文を書き換える。(a) `:62-65`「GitHub Actions は raw の `cargo doc --workspace --no-deps --all-features` で workspace 全体の doc を走らせる」→ CI は `feature-profiles` の行ごとの rustdoc (private items を含む) で見る、に。(b) `:66-67`「Run `mise run doc-full` locally before push if you want CI parity on the same machine.」→ `doc-full` は CI と同じ command ではなくなる (`:79` と `doc-changed.sh:7-8` の「matches GitHub Actions」と同じ扱い)。手元で CI の行を見たい時は `mise run check-profiles` (§4.9)、と書き換える。local の fast path の trade-off (cross-crate の link の壊れは CI で捕まる) の文は保つ。task は残す |
| `mise.toml:79` (`[tasks.doc-full]` の description) | 「matches GitHub Actions」を外す。CI は行ごとの rustdoc で、もう同じ command ではない。task は残す |
| `mise.toml` (NEW `[tasks.check-profiles]`) | §4.9。`[tasks.ci]` には入れない |
| `scripts/doc-changed.sh:7-8` | header の「`mise run doc-full` … matches GitHub Actions」を同じく直す。script は残す |
| `CONTRIBUTING.md:43-50` | 「clippy / test / doc の step は `--all-features`、例外は default-features の clippy」→ rustdoc と default 構成の clippy は `feature-profiles` の行ごと、に (`## CI` は CI の一覧なので直す) |
| `CONTRIBUTING.md:56-57` | 一覧の 2 行を `cargo run -p elidex-feature-profiles` (`feature-profiles` job) の 1 行に |
| `README.md:57-59` | `tools/` の tree に `elidex-feature-profiles/` の 1 行を足す (PM 1670 P3) |
| `docs/architecture/tools.md` | `## elidex-feature-profiles` の節を足す: 宣言の置き場 (§4.1)、行と doc 行の導出、reader、entry point (CI と `mise run check-profiles`)。crate の一覧の正は tools.md (tools.md が正、PM 1670 P3) |
| `docs/plans/2026-12-tooling-review.md:47` (K の行) | 1 行の改訂の注記を足す (PM 1669 Q4、PM 1672): 「CI の `doc` job は PR-M1 で退役、local の `doc-changed.sh` は残す (PM 1672)」。`ci-sweep.sh` の「そのまま」は変えない |
| `docs/plans/2026-11-per-profile-build-matrix-umbrella.md` (U0) | erratum (PM 1673 とその訂正)。I6 (`:183-185`)、I6×I7 の行 (`:227`)、§4.1 の Implementation home (`:367`)、§4.2 の Decision と folds の文 (`:380-381`、`:387`)、§4.3 の `doc` job の項 (`:450-454`)、mise parity の行 (`:462-463`)、§4.4 の調整の一覧 (`:552-554`)、§6 の PR-M1 の行 (`:626`) の 8 か所を書き換える。文案は §4.14 の E1〜E8。別の commit |
| `docs/plans/2026-12-tooling-review.md:48` (L の行) | 1 行の改訂の注記を足す (PM 1670 P2): 「ci.yml の `doc` job は PR-M1 で退役 (U0、PM 559)。後継は `feature-profiles`」。`doc` job の退役だけを書き、ほかの「残す」は変えない |

**直さない site (local の mirror が残るので、文は正しいまま)**: `mise.toml:14-19`・`:52-81` の task 自体、`mise.toml:124-127` (`[tasks.trip-wires]` の comment が `[tasks.doc]` を先例に引く)、`:146` (`[tasks.ci]` の `depends`)、`scripts/doc-changed.sh` 本体、`scripts/trip-wires.sh:12-13` (同じ先例)、`.claude/skills/pre-push/SKILL.md:29`・`:33`、`.claude/skills/external-review/project.md:17`、`.claude/skills/external-converge/project.md:13`、`README.md:85`、`deny.toml:1-7`。どれも local の `mise run ci` か local の task を言う。draft 2 はこれらを直す site に入れていた。PM 1672 で外した。

CONTRIBUTING.md の `## CI` は CI が何を走らせるかの一覧なので、消すだけでは一覧が欠ける。`feature-profiles` で置き換える (#585 の先例、PM 262 / PM 265)。

**CLAUDE.md は直さない**。`## CI` は job を並べず、`check-default` を名指さない (U0 と同じ。`b69c2313` で `git grep -n -e check-default -e 'doc job' -- CLAUDE.md` → 0)。Architecture の表 (`CLAUDE.md:86`) にも crate を足さない。あの表は文書の索引で、crate の一覧の正は `docs/architecture/tools.md` (tools.md が正、PM 1670 P3)。

`docs/plans` の中の言及は記録なので直さない。例外は U0 の erratum 8 か所 (§4.14、PM 1673) と、上の K と L の行の注記 2 つ (PM 1669 Q4、PM 1670 P2、PM 1672。見直し plan は PR-M1 を範囲外として退役を知らないので、読む人が CI の `doc` job を生きたものと読まないように)。U0 §4.4 の調整の一覧 (L3 の range-contents memo など) は U0 の通り PM が lane に伝える。ただし退役したのは CI の step と job だけなので、local の task を名指す memo は調整の対象ではない。

### §4.11 timeout (U0 `:468` を閉じる)

- PR-M1 は **cold の脚と warm の脚の両方**を記録する。cold = 新しい job の最初の run の脚 (その job の cache がまだ無い。§8 S2 の通り、別の job の cache から restore することはありうるので、restore されたかを log の rust-cache の行で一緒に書く)。warm = 最終 head の run の脚 (2 回目以降)。どちらも一番遅い脚の end-to-end の分を取り、`timeout-minutes = ceil(4 × max(cold, warm))` にする。cache が消えた時の run は cold なので、warm だけから導くと cold の run が timeout で落ちうる。job の comment に 2 つの run id と脚の時間を書く (`tools` job の流儀、`ci.yml:270-301`)。
- **後の PR の再導出は、上げも下げもする** (導いた値をそのまま書く)。`tools` job の raise-only は python-pin の program だけの規則 (PM 353) で、ここには継がない。4 倍の余裕が速度の揺れを吸う。古い大きな値を残すと、遅くなったことが timeout に現れない。
- 再導出する PR: 行 (member・profile) を足す PR、行の仕事を足す PR (PR-M2a / PR-M2b の resolve の検査、PR-T の test の列)。U0 §4.3 の通り。

### §4.12 `check-default` を PR-A1 → PR-M1 の間だけ広げるか (PM 651 MIN-2)

**広げない。** なお `check-default` は PR-M1 の後も local の task として残る (PM 1672、§4.9)。ここで問うのは窓の間に中身を広げるかだけ。lens:

| 原則 | 広げる (`cargo clippy -p elidex-js -- -D warnings` を `check-default` に足す) | 広げない |
|---|---|---|
| One issue, one way | 退ける: 同じ性質 (default 行が緑) に第 2 の仕組みができる。PR-M1 の後は CI の `feature-profiles` が gate で、`check-default` は local に残る (PM 1672) ので、広げた中身はその後も重複として残る | 選ぶ |
| PR-A1 plan §5.4 | 退ける: PR-A1 は「仕組みは PR-M1 の job 1 つ」に頼る | 選ぶ |
| U0 §4.4 step 4 | – | 選ぶ: 間の窓は承認済み。窓の中の後退は PR-M1 の run で赤になり、C0 の規則で PM へ |
| 実際の守り | – | PM 763 の暫定の merge 条件 (elidex-js に触れる PR は `cargo clippy -p elidex-js -- -D warnings` の結果を PR body に) が窓を覆う。測定: `b69c2313` で clippy の列は elidex-js の `default` 行も含め全行 0 件 |

全行が「広げない」を選ぶ。PM 763 の条件は PR-M1 の landing で外す (§9)。

### §4.13 `Cargo.toml` の prose

- `crates/script/elidex-js/Cargo.toml:15-22`: profile の説明 (App / browser の名と組み合わせ) を宣言への pointer にする。`:20-22` の stale な文 (「No such embedder wires `elidex-js` yet」、U0 §9) は消す。
- `:24-34` (A2 の説明) と、`crates/script/elidex-script-session/Cargo.toml:15-23`、`crates/storage/elidex-storage-core/Cargo.toml:17-23` の **A2 の不在の保証の文は残す**。不在を機械で言うのは PR-M2a の `absent` (U0 I5)。PR-M1 で pointer にすると、PR-M2a までの間、その保証がどこにも書かれない。PR-M1 が直すのは「どの profile がある」の部分だけ。PR-M2a がこの 3 つを `absent` への pointer にする。U0 の PR-M2a の行 (`:627`) はこれを書いていないので、受け側の slot の文案を §9 item 6 (ii) に置く (PM が採るかを決める)。
- `crates/core/elidex-ecs/Cargo.toml:22-26` と elidex-net の `:35-38`: 「test fixtures only / not enabled in production」の分類の文を `test-only` の宣言への pointer にする。feature が何を gate するかの説明は残す。elidex-style と elidex-shaping は今 comment が無い。宣言だけを足す。

### §4.14 U0 の erratum (PM 1673)

**決定 (PM 1673 と、P5 = (a) の訂正)**: PR-M1 の PR の中で、U0 の文のうち PM 1671 / 1672 が置き換えた契約を erratum で直す。対象は 8 か所 (下の E1〜E8)。PM 1673 が名指した 3 か所 (E2、E6、E8) に、同じ契約を言う 5 か所 (E1、E3、E4、E5、E7) を P5 = (a) で足した。中身は「local の `mise run ci` は今の形のまま、退役は CI 側 (#585 の step と `doc` job) だけ (PM 1671 / 1672)」。U0 の本文は erratum 以外は変えない。理由: 後に回すと、PR-M2a / PR-M2b / PR-T の plan が古い契約 (local の mirror の退役) を U0 から読む窓が開く (PM 1673)。

**前例の形** (#623 `4b723d4b`、`git show 4b723d4b -- docs/plans/2026-11-per-profile-build-matrix-umbrella.md` で確かめた): 見出しや erratum の節を足さず、置き換わった文をその場で書き換え、決定の PM 番号を文の中に括弧で書く (例: 「(the shape PM rules, remove: PM 624)」)。変えるのは削除・言い換え・PM の引用だけ。PR の中の独立した 1 commit で、件名は `docs(plans): U0 erratum per PM 624 — PR-A2 applies remove itself; PR-A2′ closed (ratified at 0c9dff6c, PM 597)` で、承認の commit は件名の末尾の括弧に書いた。本文の最後は「Deletions, rewording and PM 624 / PM 614 citations only.」。PR-M1 もこの形に倣う。

**commit** (PR-M1 の feature の commit と分ける): 件名 `docs(plans): U0 erratum per PM 1671 / 1672 — local mise run ci unchanged; PR-M1 retires the CI step and doc job only (ratified at 0c9dff6c, PM 597)`。本文の最後に「Deletions, rewording and PM 1671 / 1672 / 1673 citations only.」(E8d は括弧の削除)。

行番号は `b69c2313` の U0。U0 の行の順に E1〜E8 と呼ぶ。実装の時に PR-M1 の base で読み直し、old の文が逐語で 1 回だけ現れることを確かめてから置き換える。8 か所は、U0 を `/usr/bin/grep -n -i -E 'retire|mirror|mise run ci|tasks\.ci|check-default'` で読んで選んだ (対照: 同じ式が E2 の `:227` と E6 の `:463` を返す)。同じ式の他の hit (`:61`、`:63`、`:108`、`:223`、`:386-387`、`:407`、`:496`、`:531`、`:540-546`、`:609`、`:743-758`、`:819-824`、`:908`、`:922`) は、CI の step・job の退役か、`check-default` を記録として名指すもので、local の task の退役を言わないので対象外 (`:386-387` の「run in CI and in `mise run ci`」は、`check-default` が local に残るので正しいまま。同じ段落の `:387` の「folds the mechanisms」は E4b で直す)。

**E1 — §2 の I6** (`:183-185`)

old:

> the matrix rows, and rustdoc runs in exactly one place, the matrix's rustdoc column (PM 559). #585's step and
>   `mise check-default` are retired in the same PR that adds the rows (PR-M1; PM 501 (ii), "#585 の step を matrix に
>   吸収して同じ PR で廃止"); the `doc` job and its local mirrors are retired in the same PR on the same line (PM 559);

new:

> the matrix rows, and rustdoc runs in CI in exactly one place, the matrix's rustdoc column (PM 559). #585's step is
>   retired in the same PR that adds the rows (PR-M1; PM 501 (ii), "#585 の step を matrix に
>   吸収して同じ PR で廃止"); the `doc` job is retired in the same PR on the same line (PM 559); the local mirrors
>   (mise `check-default`, `doc`, `doc-full`, `scripts/doc-changed.sh`) stay and local `mise run ci` stays as it is,
>   so this invariant is about CI (PM 1671 / 1672);

**E2 — §2 の pair 表の I6×I7 の行** (`:227`)

old:

> | I6×I7 | `[tasks.ci]` (`mise.toml:142`) replaces `check-default` and `doc` with `check-profiles` in the same PR. |

new:

> | I6×I7 | `[tasks.ci]` keeps its `depends` (`check-default` and `doc` stay): local `mise run ci` stays as it is, every row runs as a gate only in CI, and `check-profiles` runs the host's rows by hand, outside the gate, not as part of `[tasks.ci]` (PM 1671 / 1672). |

**E3 — §4.1 の Implementation home** (`:367`)。Python-pin PR-0 の T5 clause 4 の文脈 (PR-M1 が root の `mise.toml` に書くものが clause 4 を緑に保つ) は保ち、括弧の中だけを言い換える。PR-M1 が root の `mise.toml` に書くのは `check-profiles` の task と、`[tasks.doc]` などの comment の書き換え (§4.10) になる。

old:

>   what PR-M1 writes into the root `mise.toml` (its task, the retired tasks' removal) keeps Python-pin PR-0's T5

new:

>   what PR-M1 writes into the root `mise.toml` (its task and comment edits; the local tasks stay, PM 1671 / 1672) keeps Python-pin PR-0's T5

**E4 — §4.2 の Decision と folds の文** (`:380-381` と `:387` の 2 断片 E4a / E4b。見出し `:378` の「absorbed (retired), not kept」は #585 の step について正しいので変えない)

E4a old:

> **Decision**: PR-M1 deletes ci.yml's `Clippy (default features, no dev-only feature)` step and mise's
> `check-default`, in the same PR that adds the rows (I6×I8). There is no interval with both, and none with neither.

E4a new:

> **Decision**: PR-M1 deletes ci.yml's `Clippy (default features, no dev-only feature)` step, in the same PR that
> adds the rows (I6×I8). There is no interval with both in CI, and none with neither. mise's `check-default` stays as
> a local task and local `mise run ci` stays as it is (PM 1671 / 1672).

E4b old (`:387`、「The decisions this folds」の段落):

> folds the mechanisms that carried them

E4b new:

> folds the CI mechanisms that carried them

(同じ文の「a default-features check, run in CI and in `mise run ci`」は、`check-default` が local に残るので正しいまま。)

**E5 — §4.3 の `doc` job の項** (`:450-452` と `:453-454` の 2 断片 E5a / E5b)

E5a old:

> - **The `doc` job** (`ci.yml:120-136`, `--all-features`, Ubuntu) and its local mirrors (mise `doc`, `doc-full`,
>   `scripts/doc-changed.sh`; `mise.toml:52-81`) are absorbed into the rustdoc column and retired in PR-M1, on the
>   line PM 501 (ii) drew for #585's step ("#585 の step を matrix に吸収して同じ PR で廃止"; PM 559). Code gated

E5a new:

> - **The `doc` job** (`ci.yml:120-136`, `--all-features`, Ubuntu) is absorbed into the rustdoc column and retired in
>   PR-M1, on the line PM 501 (ii) drew for #585's step ("#585 の step を matrix に吸収して同じ PR で廃止"; PM 559);
>   its local mirrors (mise `doc`, `doc-full`, `scripts/doc-changed.sh`; `mise.toml:52-81`) stay, and local
>   `mise run ci` stays as it is (PM 1671 / 1672). Code gated

E5b old (`:453-454`、同じ項の続き):

> is not a reason to
>   keep it (PM 569, PM 573)

E5b new:

> is not a reason to
>   keep the `doc` job (PM 569, PM 573)

(E5b は、E5a で主語が「The `doc` job and its local mirrors」から「The `doc` job」だけになった後も、`it` が何を指すかを読み手に推させないため。)

**E6 — §4.3 の mise parity の項** (`:462-463`)

old:

> - **mise parity**: `mise run check-profiles` (NEW) runs the same entry point; `[tasks.ci]` depends on it instead of
>   `check-default` and `doc`. Local runs cover the host OS only; the other two legs are CI-only (stated in the task's comment).

new:

> - **mise parity**: `mise run check-profiles` (NEW) runs the same entry point, by hand; `[tasks.ci]` does not depend on
>   it and keeps `check-default` and `doc`, so local `mise run ci` stays as it is and every row runs as a gate only
>   in CI (PM 1671 / 1672). Local runs cover the host OS only; the other two legs are CI-only (stated in the task's comment).

**E7 — §4.4 の調整の一覧** (`:552-554`)

old:

> - The `doc` job and its local mirrors, retired by PR-M1 (§4.3), widen the population: `git grep -n -e 'doc-full'
>   -e 'doc-changed' -e 'mise run doc' -e '`doc` job' -e 'doc job' -e 'cargo doc --workspace' -e 'tasks\.doc'
>   69fbe61f -- docs/plans` → 9 lines in 6 memos (`git grep -c` with the same patterns).

new:

> - The `doc` job, retired by PR-M1 (§4.3; its local mirrors stay, PM 1671 / 1672), widens the population: `git grep -n -e 'doc-full'
>   -e 'doc-changed' -e 'mise run doc' -e '`doc` job' -e 'doc job' -e 'cargo doc --workspace' -e 'tasks\.doc'
>   69fbe61f -- docs/plans` → 9 lines in 6 memos (`git grep -c` with the same patterns). Of these, a memo that names
>   only a local task is not adjusted, since the local tasks are not retired (PM 1672).

(除外の文を grep の結果の後ろに置き、grep の式を除外の一覧と読めないようにした。old の最後の `.` の後の「The form-core memos …」は変えない。)

**E8 — §6 の PR-M1 の行** (`:626`)。4 つの断片 (E8a、E8c、E8d、E8e) を書き換える。E8b (draft 3.1 の前の版の挿入の文) は E8e に吸収して消した (欠番)。

E8a old (Scope の列):

> retire #585's step and `check-default`, and the `doc` job and its local mirrors (mise `doc` / `doc-full`, `scripts/doc-changed.sh`) (I6, §4.3; PM 559), and replace them at every instruction-file site that names them

E8a new:

> retire #585's step and the `doc` job (I6, §4.3; PM 559) — the local mirrors (mise `check-default`, `doc` / `doc-full`, `scripts/doc-changed.sh`) stay and local `mise run ci` stays as it is (PM 1671 / 1672) — and replace the retired step and job at every instruction-file site that names them as live

E8d old (Scope の列、site の一覧の中の括弧):

> `:34` (`:34`'s serial fallback would otherwise call deleted tasks and skip the rows),

E8d new:

> `:34`,

(local の task は消えないので、「deleted tasks」の前提が無くなる。`:34` は一覧に残る。)

E8e old (Scope の列、一覧の後の文):

> so deleting the entry would leave the list incomplete: each names `check-profiles` / `feature-profiles` in its place

E8e new:

> so deleting the entry would leave the list incomplete: each site that names the retired CI step or job names `feature-profiles` in its place, and a site that names only the local tasks stays correct and is not edited, since the tasks are not retired (PM 1672)

(E8a の「replace the retired step and job at every instruction-file site that names them as live」と E8e は同じ範囲 (退役した CI の step・job) を言う。続く「— the #585 precedent (PM 262 …; PM 265 fixed them in the same PR);」は変えない。)

E8c old (Acceptance の列):

> the greps above return no live instruction site naming a retired step, job or task;

E8c new:

> the greps above return no live instruction site naming the retired step or job (the local tasks are not retired, PM 1672);


## §5 Tests and measurements

### §5.1 crate の test (tier (1)、`check` job の nextest で回る)

fixture は実物の形を使う (§4.4 の測定の行をそのまま、path の空白、Windows の `C:\…`、git の source (§4.4 で測った 2 つの形: `(file:///…/gdep#c4338c75)` と `(file:///…/gdep?branch=main#c4338c75)`。`https://` の URL も同じ形の fixture を足す)、proc-macro の member、空の features、` (*)`)。

- **T1 宣言**: 正しい宣言。`feature-profiles` の未知の key。profile の中の未知の key。profile 名 `default`。member に無い feature の名 (暗黙の feature の名は通る)。`default` を `features` / `test-only` に書く。配列の中の重複。型の違い (文字列、表の代わりの配列)。`package.metadata` が無い member (`default` 行だけ)。
- **T2 行**: 母集団 = member × ({default} ∪ profile)。flag の形。宣言の誤りの member は赤い行として残る (落ちない)。
- **T3 reader**: 文法の全形を読む。文法外の行 → 赤。member が現れない → 赤。rc ≠ 0 → 赤。0 行 → 赤。同じ key の違う集合 → 和集合。
- **T4 doc 行**: (a) と (b) の和。de-dup (resolve 全体が等しい時だけ)。
- **T5 報告と exit**: 赤が 1 つで exit 1。de-dup の行は `shared-with` 付きで出る。非空の保証が欠けると赤。

mutant の網羅は求めない (tier (1) でも engine と同じ扱いで、engine の test に mutant の網羅は無い)。

### §5.2 control (scratch commit、merge しない、PR body に記録)

U0 §6 の 4 つに、宣言の誤りの control を 1 つ足す。

1. 1 つの profile だけを壊す (例: engine 専用の import を gate の外に置く) → その行の clippy の列だけ赤。`check` は緑。
2. private item の doc comment に、ある profile が compile しない item への intra-doc link を足す → その行の rustdoc の列だけ赤。他の行の rustdoc は緑。
3. test-only の feature で gate した item と、別 member の行だけが有効にする feature (`elidex-storage-core/web-storage`) で gate した item の doc comment に、どの configuration にも無い item への link を足す → test-only の側は その member の doc 行だけ赤、`elidex-storage-core/web-storage` の側は その member の `web-storage` 行の rustdoc が赤 (doc 行はその行に de-dup、PM 1676)。他は緑。
4. reader の control (U0 §4.1 の手順 4): `"elidex-storage-core?/web-storage"` を elidex-js の `engine` の最初の値に足す → reader は app 行で `elidex-storage-core` の `web-storage` を有効と報告する。前向きの graph の feature の node を辿る reader は報告しない (U0 PM 575 の区別)。
5. (NEW) elidex-js の宣言の `features` に存在しない feature の名を書く → その member の行が赤として報告され、他の member の行は走って緑。行は消えない (M2)。

### §5.3 PR の中の測定

- **C0 の三 OS** (U0 §7): PR-M1 の branch の scratch commit で、job の step に `continue-on-error: true` を付けた draft run。全行・全 doc 行の 2 列。赤い行と diagnostic を、owner の lane と、その lane に今 driver がいるかと一緒に PM に送る (C0 の規則、U0 §4.4 step 2)。macOS の分は §0.2 で先に読んだ。
- **C0 の I4 / I5 の読みも三 OS** (F1): deriver は PR-M1 では I4 / I5 を検査しない (PR-M2a / PR-M2b)。だから同じ scratch commit に、§0.2 (C) の `cargo tree` の command を全行について走らせる一時的な step を足す (U0 `:632` の pre-matrix three-OS evidence と同じ形、PM 558 (1))。脚ごとの log を §0.2 (C) と同じ手で読み、I4 の未被覆・test-only の feature が行で有効・App の不在が有効、の 3 つを脚ごとに数えて PM に送る。0 でない脚があれば C0 の規則で PM へ。land の条件は三 OS とも 0。この step は merge しない。
- **PR-D の後に増えた rustdoc の警告** (PM 1669 Q1): doc comment だけで直るものは、PR-M1 の中の doc だけの commit で直す (feature の commit と分ける)。PR body にその一覧 (file・message・owner の lane) を書く。doc comment 以外の直しが要るもの、clippy の列の赤は PM に返す (C0 の規則のまま)。
- **land-green と timeout** (I7×I8): 最終 head の三 OS の run。全行緑。run id と脚ごとの時間を PR body と job の comment に。
- **行の cost** (Q8): deriver の報告の秒を脚ごとに PR body の表に (行 × 列)。
- **成果物の再利用** (I3×I7): 最終 run の scratch commit で、全行の後に **elidex-js の `default` 行**の clippy を `-v` で もう一度走らせ、`Checking` / `Compiling` の行が 0 (全部 `Fresh`) であることを脚ごとに記録する。この行を選ぶ理由: §4.3 の順で elidex-js の `default` の後に `app` と `browser` が走り、elidex-js 自身とその依存を違う feature で compile する。だから後の行が前の行の成果物を壊していれば、ここで `Checking` が出る。後の行が同じ crate を違う feature で compile しない行を選ぶと、`Fresh` は何も確かめない。
- **指示 file の grep** (§4.10 の 4 つ): 退役した CI の step・job を生きたものとして名指す site が 0。local の task を名指す hit は残ってよい (§4.10 の (2)。PM 1672 が U0 の受け入れの「退役した task」の部分を置き換えた。U0 の文は erratum 8 か所で直す、§4.14)。
- **local** (PM 1671 / 1672、§4.9。**報告だけで gate ではない**、PM 1673): `mise run ci` を 1 回走らせ、wall と、baseline 651.0 s (`82253f8a`、1 回) との差を PR body に書く。baseline と同じ machine・同じ one-at-a-time の条件で測る。差の大きさは merge の条件にしない。`mise run check-profiles` も 1 回走らせ、macOS の脚が緑で、時間を書く。**走らせ方**: machine 全体で local の `mise run` は同時に 1 つだけ (`/drive` §8、PM 968)。ほかの測定と並べない (PM 1669 の条件)。

## §6 順と依存

U0 §4.4 step 4 の通り、PR-M1 は次の全部の後に、PM が持つ landing の窓で land する。

| 依存 | 今 | 扱い |
|---|---|---|
| row-fixing の PR (PR-A1、PR-A1′、C0 の裁定が名指す PR) | PR-A1 landed、PR-A1′ は無い。C0 の三 OS の run はまだ | §5.3 の C0 の後、PM の裁定が名指した PR |
| PR-D (PM 1669 Q1) | 未着手。base で 96 件 (VM P4 94 / L3 2、うち 20 件は 69fbe61f の後に増えた) | CI/tools の doc comment だけの 1 本。PR-M1 の前に land する (§6.1) |
| C0 の規則の land 条件 | 2 列と I4 / I5 の読み。macOS の分は §0.2 で読んだ。三 OS は未 | §5.3 (2 列も I4 / I5 も三 OS) |

**python-pin PR-2 とは独立** (PM 1669 Q2、PM 1376 の先例)。decision 150 (3) の「ci.yml を編集する PR は PR-2 の後」を、PR-M1 には掛けない。理由: PR-M1 は Python の file にも `tools` job にも触れない。deriver は Rust なので、PR-2 の entry point の母集団 (E1) にも入らない (§2 の M4×python-pin)。PR-2 との重なりは ci.yml の文面だけで、別の job にある (PR-2 は `tools` の timeout の comment、PR-2 plan `:768`)。PR-M1 は PR-2 を待たない。後から land する方が rebase して C1 の pin を回す。

PR-M1 は PR-A1 の前に review を終えておく、という U0 の条件 (step 4) は、PR-A1 が先に landed したので意味を失った。窓 (PR-A1 → PR-M1) は 2026-11-13 から開いている。PM 763 の条件が覆っている (§4.12)。

### §6.1 PR-D (PM 1669 Q1)

- **置き場**: PR-M1 の前の別の PR。理由: U0 §4.4 step 4 が PR-D… を PR-M1 の前に置き、PM 1669 の「PR-D の後に増えた分は PR-M1 の中で」もその順を前提にする。中に入れると U0 の順を変える (この plan は U0 を再設計しない、§0.1)。
- **範囲**: PR-D の base で §0.2 (A) の command を回し直した全件。U0 `:625` の文の通り: the diff touches doc comments only (`///`, `//!`) and changes no code fence's info string (so it adds no `ignore` / `no_run`, PR-T's rule)。ほかの直しが要る site は PR-D に入れず、PM に返す。
- **退けた形**: `#[allow(rustdoc::…)]` で警告を黙らせる形と、`cfg_attr(doc = …)` で doc の時だけ item を変える形。どちらも doc comment の編集ではなく、警告の原因を残したまま別の仕組みを足す (PM 787、One issue, one way)。
- **受け入れ**:
  - PR-D の head で §0.2 (A) の集計が全行・全 doc 行で 0 件 (macOS)。PR body に command・head・件数を書く。
  - 差分が doc comment だけであること。式 (変更行 = `git diff -U0 <base>...HEAD` の `+` / `-` で始まる行から、file の header の `+++` / `---` を除いたもの。先頭の 1 字 (`+` / `-`) を剥いだ本文で判定する):
    - doc comment の行 = 本文が `^\s*(///|//!)` に合い、かつ `^\s*////` に合わない行。先頭の空白は許す (item の中の doc comment は字下げされる)。`////` で始まる行は普通の comment なので doc comment に数えない。
    - **検査 1**: doc comment でない変更行の数が 0。`#[doc` と `cfg_attr` の行は doc comment に数えないので、そういう行が差分にあれば赤。
    - **検査 2**: code fence の行の変更が 0。fence の行 = 本文が `^\s*(///|//!)\s*```` に合う行 (info string を変えた行も、fence を足した・消した行も数える)。
    - **control** (scratch の差分、式は同じ): (a) doc comment でない code の行を 1 つ含む差分 → 検査 1 が 1 以上。(b) `#[doc = "…"]` の行を 1 つ含む差分 → 検査 1 が 1 以上。(c) `//// …` の行を 1 つ含む差分 → 検査 1 が 1 以上。(d) 字下げした `    /// …` の行だけの差分 → 検査 1 が 0 (先頭の空白を許すことの対照)。(e) 既知の fence の行 (例: `/// ```` を `/// ```ignore` に変える) を含む差分 → 検査 2 が 1 以上。(e) が 0 なら検査 2 の式が fence を見ていないので、検査 2 の 0 を緑と読まない。
  - **直した link の行き先を 1 件ずつ確かめる** (F19): 直した intra-doc link それぞれについて、解決した先の item が意図した item であることを、rustdoc の JSON の link の表 (または描画した文書の link の行き先) で確かめる。警告が消えたことだけでは、別の存在する item に解決した場合を区別できない (`#11-module-doc-single-home-guard` の欠陥と同じ形)。一覧 (file・link の文字列・解決先) を PR body に書く。
  - **`mod X;` に外側の doc を足さない** (F19、slot `#11-module-doc-single-home-guard`): module の doc は `//!` の 1 か所に置く。差分で `mod` の宣言の直前の行に `///` を足していないことを確かめる。
  - CI の `doc` job (この時点ではまだ有る) と `check` が緑。三 OS の確認は PR-M1 の C0 の run (§5.3) が持つ。
- **landing の知らせ**: PM が、止まっている VM P4 と L3 の lane に送る。この plan はそれ以上を書かない。

## §7 PM の答え (PM 1669〜1673)

draft 1 の 4 つの問いと、draft 3 の作業中の問い (P1〜P4) は閉じた。draft 3.1 の作業中の問い P5 も閉じた。

- **Q1 = (c)**: CI/tools が doc comment だけの 1 本 (PR-D) で 96 件を全部直す。doc 以外の直しが要る site は PM に返す。PR-D の後に増えた警告は PR-M1 の doc だけの commit で直してよい。順と受け入れは §6.1、PR-M1 の中の扱いは §5.3。landing の知らせは PM が VM P4 と L3 に送る。
- **Q2 = (b)**: python-pin PR-2 を待たない (§6)。
- **Q3**: PMO が 2 つの slot (`#11-private-intra-doc-links-unchecked`、`#11-module-doc-single-home-guard`) の Re-eval-date を 2027-01-15 に揃える (PM 1666)。lane は何もしない。
- **Q4**: U0 が正。PR-M1 の commit が見直し plan の K の行に 1 行の改訂の注記を足す (§4.10)。landing list の注記は使わない。
- **P1 (PM 1670 → PM 1671、user)**: local の `mise run ci` は今の形のまま。全行は GitHub の CI だけ。local は早い網、CI が gate (§4.9)。
- **P2 (PM 1670)**: 見直し plan の L の行 (`:48`) にも K と同じ形の 1 行の注記を足す。中身は `doc` job の退役だけ (§4.10)。
- **P3 (PM 1670)**: 新しい crate を `README.md` と `docs/architecture/tools.md` に足す。CLAUDE.md の Architecture の表には足さない (あの表は文書の索引、tools.md が正) (§4.10)。
- **P4 (PM 1672) = (a)**: local の mirror (`check-default`・`doc`・`doc-full`・`scripts/doc-changed.sh`) は残す。PR-M1 が退役させるのは CI 側だけ。deriver の mise の task は `ci` に入れない。理由: user が見たのは「手元はこれまでどおり」(PM 1671) で、(b) は user が見ていない local の変化を足す (§4.9、§4.10)。
- **PM 1673**: (1) U0 の erratum は §9 の landing の項目にせず、PR-M1 の PR の中の 1 commit で入れる。対象は I6×I7 の行、mise parity の行、§6 の PR-M1 の行 (P5 で 8 か所に広げた)。前例は #623 `4b723d4b` (§4.14、§0.3)。(2) 実装の後の `mise run ci` の wall の再測定は報告だけで gate ではない (§4.9、§5.3)。(3) F11 は処置の文のとおり (ECS-native check は N/A)。(4) F18 は PR-D の landing の時に PMO が file を確かめる (§9 item 9)。(5) F10 は三 OS の run で確かめる (§2、§5.3)。(6) slot `#11-a2-absence-prose-pointer` の Re-eval-date は 2027-01-15 で確定 (§9 item 6)。(7) `check-profiles` は README に足さない (§1.1、§4.10)。
- **P5 = (a) (決定済み、PM 1673 の訂正。新しい番号は無い)**: PM 1673 の 3 か所の外で local の mirror の退役を言う U0 の 5 か所 (`:183-185`、`:367`、`:380-381` (と、focused check で E4 に足した `:387`)、`:450-454`、`:552-554`) も同じ erratum に入れる。erratum の中身 (local は今の形、退役は CI 側だけ、PM 1671 / 1672) は変えず、場所だけを 8 か所に増やす (§4.14 の E1〜E8)。

## §8 scout の事実 (実装の前)

- **S1 — `cargo run` の lock** (scout の読み。出所は cargo の **master** の source で、1.99.1 の tag ではない):
  - `src/ops/cargo_run.rs`: compile が返ってから `process.exec_replace()` を呼ぶ。unix では bin に exec し、Windows では子を spawn して待つ。
  - `BuildRunner::compile(mut self)` は Layout を消費する。だから compile が返る時に lock が落ちる。
  - Layout は `.cargo-build-lock` を exclusive、`.cargo-lock` を shared で取る。
  - `cargo tree` は build dir の lock を取らない。取るのは `resolve_with_previous` の中の package cache の `DownloadExclusive` だけ。
  - **scout が確かめていないこと**: 1.99.1 の tag の行が master と合うか。exec した bin に lock の fd が残らないこと (CLOEXEC、一般的な知識で、source では読んでいない)。
  - **帰結**: 設計の単一の `cargo run` の step はそのまま (§4.3、§4.8、§4.9)。確かめるのは PR-M1 自身の三 OS の CI run。そこで待ちが出たら、代替 (build の step の後に bin を path で起こす、§4.3) に切り替える。待ちの判定は、どれかの脚の log に cargo の `Blocking waiting for file lock` が出ること。
- **S2 — rust-cache の key** (scout の読み。出所は `Swatinem/rust-cache@v2` の既定):
  - 既定の key は job ごとに別: prefix `v0-rust`、`GITHUB_JOB` (`add-job-id-key` の既定が true)、OS と arch、env の hash の順。だから `feature-profiles` の保存は `check` の cache を上書きしない (U0 I3×I7)。
  - matrix の脚は 1 つの `GITHUB_JOB` を共有する。`feature-profiles` の matrix は `os` だけなので、脚は OS で既に分かれる。**この設計に `key:` は要らない** (§4.8)。同じ OS の中に別の軸を足す PR は `key:` を足す。
  - 今の ci.yml は `Swatinem/rust-cache@v2` を `with:` なしで使う。ドライバーが `ci.yml:98` (`check`) と `:152` (`doc`) を確かめた。
  - **scout が確かめていないこと**: restore-keys の prefix の一致で、新しい job が最初の run で別の job の cache から restore するか。起きても読むだけで、`check` の cache は変わらない。効くのは最初の run の温かさだけで、§5.3 の時間の測定は 2 回目以降の run で読む。
- **S3 — git の package の `{p}` の形** (F7、scratch の crate で測った。repo の外):
  - 今の workspace に git の依存は無い (`git show origin/main:Cargo.lock | /usr/bin/grep -c 'source = "git+'` → 0、`b69c2313`。対照: 同じ式で `source = "registry+` は 1 以上)。だから scratch の crate で測った。
  - 作り: scratch の lib の crate `gdep` (v0.3.1、feature `extra` と `other`、依存なし) を local の git repo にし、scratch の bin の crate `app` が `gdep = { git = "file://…/gdep", features = ["extra", "other"] }` で依存する。`CARGO_HOME` は新しい scratch の dir、registry の依存は無いので何も download しない。`~/.cargo` には触れない。
  - command (§4.4 の reader の flag と同じ): `cargo generate-lockfile` の後に `cargo tree --locked -p app -e normal,build --prefix none --format '{p}|{f}|'`。toolchain は `rustc 1.99.1 (58cf8f9c3 2026-10-13)` / `cargo 1.99.1 (5f94df478 2026-08-27)` (同じ command の中で出した。pin した toolchain の bin を直に呼んだ)。rc 0。
  - 出た行 (scratch の path は `…` に縮めた):
    - `app v0.1.0 (/…/f7/app)||`
    - `gdep v0.3.1 (file:///…/f7/gdep#c4338c75)|extra,other|`
    - `branch = "main"` を足すと: `gdep v0.3.1 (file:///…/f7/gdep?branch=main#c4338c75)|extra,other|`
  - 読み: git の `<source>` は `<URL>[?<参照>]#<commit の先頭 8 桁>`。`Cargo.lock` の `git+` の接頭辞と 40 桁の commit は出ない。§4.4 の文法の `(<source>)` に入る。fixture (§5.1) はこの 2 行から作る。`deny.toml` が `unknown-git = deny` なので、git の依存が入る時は deny の側でも気づく。

## §9 Landing list (PMO、PM 経由)

1. `#11-private-intra-doc-links-unchecked` を閉じる (U0 §8、PM 559)。根拠: rustdoc の列が `--document-private-items` で全行・三 OS。
2. `#11-elidex-js-default-features-build-broken` を閉じる。条件: row-fixing の PR が全部 landed (PR-A1 #628 と、C0 の裁定が名指した PR)。
3. **確かめるだけ**: `#11-elidex-js-no-default-features-support` の「Cross-ref (2026-11-03, PM 265, at #585)」の付け替え (`:813` → `:1294`) は PM 1368 で済んでいる (U0 §8 が求めた直し)。PMO は済んでいることを確かめ、何も書かない。
4. `#11-module-doc-single-home-guard` を PM が再評価する (trigger = PR-M1 の着地)。引き継ぎの中身: PR-M1 の後、private item の doc link は全行・三 OS で解決を確かめられる。しかし slot の欠陥 (外側の doc と `//!` がつながり、link が別の**存在する** item に解決する) は壊れた link ではないので、rustdoc の列は赤にならない。PR-M1 はこの slot を閉じない。
5. PM 763 の暫定の merge 条件 (elidex-js に触れる PR の `cargo clippy -p elidex-js -- -D warnings`) を外す。
6. PR-M2a への引き継ぎ。受け側を項目ごとに書く:
   - (i) と (iii) → slot `#11-test-only-feature-boundary-guard` に記録する。(i) test-only の宣言は 4 つ (ecs・net・style・shaping)。fixture の script が今見るのは elidex-ecs だけ。(iii) reader は §4.4 のもの (PR-M2a は再利用する)。
   - (ii) A2 の不在の文 3 か所 (§4.13) を `absent` への pointer にすること → U0 の PR-M2a の行 (`:627`) は書いていない。だから受け側の slot の文案を PM に出す (PM が採るかを決める。slot の文面には行番号と sha を書かない、PM 648):
     > **`#11-a2-absence-prose-pointer`** — 欠陥: `crates/script/elidex-js/Cargo.toml`、`crates/script/elidex-script-session/Cargo.toml`、`crates/storage/elidex-storage-core/Cargo.toml` の、A2 の不在の保証を書いた comment (App の profile の build、つまり `engine` だけで `compat-webapi` の無い build が Web Storage の backend を compile しない、と言う文) が prose のまま。PR-M2a が `absent` を宣言した後は、同じことを宣言と prose の 2 か所で言う (U0 I1×I6)。直し: PR-M2a が 3 つの comment を `absent` への pointer にする。Owner: CI/tools。Trigger: PR-M2a の plan。Re-eval-date: 2027-01-15 (PM 1673)。
7. `#11-test-only-feature-boundary-guard`: 母集団に style / shaping の `fixtures` が加わった事実を記録 (閉じ方は U0 の通り PR-M2a / PR-M2b)。item 6 の (i) と (iii) と同じ記録にまとめてよい。
8. U0 §4.4 の調整の一覧 (退役した CI の step・job を名指す lane の memo) を PM が lane に伝える。local の task は退役しないので (PM 1672)、local の task だけを名指す memo は対象外。
9. **PR-D の landing の時** (F18、PM / PMO): 台帳 `:1303-1305` と VM P4 の state (`:3416` / `:3444` / `:3495`) は、まだ「PR-D は VM P4 の持ち、期日 12-04」と書いている。PM 1669 で PR-D は CI/tools の 1 本になった。PMO が CI/tools に直す。行番号は動きうるので、PMO が landing の時に file を開いて該当の文を確かめてから直す (PM 1673)。

## §10 この plan の検査と測定の置き場

- 測定の出力 (scratch、消えうる): `/private/tmp/claude-501/-Users-kazuaki-orca-workspaces-elidex-wt-aiii/48b8fce7-eadc-4f35-a0c6-64266e74139c/scratchpad/meas/` — `run.sh` (§0.2 (A)(B) の command)、`agg.py` (集計)、`out/doc-list.tsv` (96 件の一覧)、`out/status.tsv` (行ごとの rc と秒)、`tree/` (56 行の resolve)。消えても §0.2 の command で作り直せる。
- draft 1 の preflight (repo の外の file に対して、checkout `7936eafd` の `preflight.py` で): rc 0、hard-fail 0、M=13、K=1、malformed 0、unmapped-label 13 (Cargo Book、U0 §3 の注 (a) と同じ)、grep-pass 0 hard / 0 soft。既存ブラウザの名は本文に 0。
- draft 2 の preflight (同じく repo の外の file に対して、checkout `b69c2313` の `preflight.py` で): rc 0、hard-fail 0、M=13、K=1、malformed 0、unmapped-label 13 (Cargo Book、同上)、grep-pass 0 hard / 0 soft。既存ブラウザの名は本文に 0。数えた command: `/usr/bin/grep -c -i -E -f /private/tmp/claude-501/-Users-kazuaki-orca-workspaces-elidex-wt-aiii/48b8fce7-eadc-4f35-a0c6-64266e74139c/scratchpad/m1-r1/browser-names.re plan-draft2.md` → 0 (名の式は file に置いた。本文に名を書かないため)。対照: 同じ file の式に `cargo` を足すと 71。
- draft 3 の測定 (F7、F15) の置き場: `/private/tmp/claude-501/-Users-kazuaki-orca-workspaces-elidex-wt-aiii/48b8fce7-eadc-4f35-a0c6-64266e74139c/scratchpad/m1-r1/` — `meta.json` (F15 の `cargo metadata` の出力)、`f7/` (F7 の scratch の crate)。測定用の worktree は測定の後に消した。
- draft 3 の preflight (repo の外の file に対して、checkout `b69c2313` の `preflight.py` で): rc 0、hard-fail 0、M=15、K=1、malformed 0、unmapped-label 15 (Cargo Book、U0 §3 の注 (a) と同じ)、grep-pass 0 hard / 0 soft。既存ブラウザの名は本文に 0 (上の file の式で数えた)。
- draft 3.1 の preflight (repo の外の file に対して、checkout `7936eafd` の `preflight.py` で): rc 0、hard-fail 0、M=17、K=1、malformed 0、unmapped-label 17 (Cargo Book、U0 §3 の注 (a) と同じ)、grep-pass 0 hard / 0 soft。既存ブラウザの名は本文に 0 (上の file の式で数えた)。cargo・mise・rustup は走らせていない (文書の編集と読み取りだけ。Cargo Book は 1.99.1 の toolchain の `share/doc` の file を読んだ)。
- repo に置く時: `python3 .claude/skills/elidex-plan-review/preflight.py docs/plans/2026-12-per-profile-build-matrix-pr-m1.md` と `python3 .claude/tools/ecs_mission_ratchet.py` を回し、結果をこの節に書く。umbrella でないので plan-memo checker の exit 2 (未走査) はそのままでよい。VM-P4 family には触れない。
