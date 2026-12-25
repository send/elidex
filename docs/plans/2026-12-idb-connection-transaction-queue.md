# prereq C — IndexedDB の transaction queue と connection queue (C-1 / C-2-upgrade / C-2-ops / C-2-queue / C-3)

Status: **draft 15** (2026-12-23)。C-1 は **着地済み** (#1061 `444c9f960`)。残りの PR: **C-2-upgrade** (§5.3.0、どれにも依らず先に出せる)、
**conv-root** (§5.1、この plan の外の小さな PR) → **C-2-ops** (§5.3.1) → **C-2-queue** (§5.3.2、C-2-upgrade の後でもある) → **C-3** (§5.4) — PM 2771 が C-2 を
C-2-ops と C-2-queue に分け、PM 2784 が C-2-queue から C-2-upgrade を切り出した。本文の「C-2」だけの語はその PR を合わせて言う時と、draft 12 までの記録 (下の変更の段落・§7 の答え済みの問い・
§9・§10) にだけ残る。C-2 の節 (§2.1 の交点、§2.3、§3 の C-2 の行、D2〜D5・
D8、§5.1・§5.3・§5.5、§6 の X) は base `8e4a8d1ab` (origin/main、2026-12-23) のコードに合わせた。それ以外の節の行番号は draft 11 までの base の
ままで、着手する PR が自分の base で引き直す。draft 11 までの base は `af1b0b1d` (origin/main `99dd500d` との間に IDB の file の変更なし、verified 2026-12-12 via
`git diff --stat af1b0b1d 99dd500d -- crates/script/elidex-js/src/vm/host/indexeddb crates/dom/elidex-indexeddb` = 空)。
PM 1737 の決定 (slot `#11-idb-connection-queue` から接続ごとの transaction の直列化を **prereq C** として切り出し、WebCrypto PR-0b より
前に着地させる) と **PM 1738** の決定 (Q1 → (C-i): 仕様の connection queue もこの plan で PR-0b の前に作る。Q2 → 分割 C: 3 PR) の per-PR
plan。消費者は `docs/plans/2026-12-webcrypto-pr0-document-lifetime-stores.md` (PR-0 plan、別 worktree の draft 3。この memo が引くのは
§4 D1「IDB の transaction の 3 層」、§5.3、§5.4、§8、§10 の U9 / U14)。umbrella は `docs/plans/2026-12-webcrypto-in-parallel-umbrella.md`。
C-2 の `/elidex-plan-review` は draft 13 (CRIT 0 / IMP 14 / MIN 29、D-i〜D-vii、PM 2774) と draft 14 の変わった所 (CRIT 0 / IMP 2 / MIN 4、E-i〜E-v、PM 2784) に対して
済んだ。draft 15 はその反映。次の gate: C-2-upgrade の実装と、conv-root → C-2-ops の実装。C-3 は着手前に自分の plan-review を通る。

draft 1 → draft 2 の変更: PM 1738 の決定を反映 (§2.0 の層の境界を新設、K8 と D8・D9、C-3 の節)。§5 を 3 PR の節に分けた。§10 の U-C1〜U-C7
に scout の答え (2026-12-12、driver が U-C1 と U-C5 を spot-check) を入れ、答えで変わる行を直した。prereq B の後の path を注記した。

draft 2 → draft 3 の変更: **PM 1741** の決定を反映 — (1) D9 は採用で、棄却した (A) ではない (D9・§9)。(2) U-C4 は仕様への適合の変更として
採用し、期待値が変わる test はすべて従う仕様の step を引く (§5.3 の DoD (3)・§6)。(3) Q3 → (a): IndexedDB の WPT subset は宣言せず、守る
test を名指した (§6、§7 は答え済み)。(4) PR-0b への入力 (v) は受領済み (§8)。**PM 1742**: prereq A (`structured_clone.rs` の split) は撤回
(`structured_clone.rs` を分けるのは VM-P4 Slice F `#11-vm-structured-clone-file-split` だけ)、順から外した (§2.3・§5.1)。prereq B は残る。
scout の答え (2026-12-12、driver が P1 を `list_databases` を読んで確認) を入れた: P1 (version 0 の database が `databases()` に出る — D5 の
記述を直し、filter を C-2 の crate に置いた)、P2 (C-3 の root は `GcRoots` の field と `collect.rs` の literal の 1 行も要る — §5.4・§5.5)、
U-C3 の残り・U-C8〜U-C13 (§10)。U-C11 の答えで D8 に段 `Notified` (NEW) を足した。

draft 3 → draft 4 の変更 (`/elidex-plan-review` @7e2b0b5f の IMP-1〜IMP-15・MIN-1〜MIN-16、PM 1743): (1) Layering — connection queue の
段の遷移・openConnections の集合・blocked の判定・close pending の skip と、backend の書き込みの列 (upgrade の開始、delete の step) を
`elidex-indexeddb` の名前つきの関数にし、段の型も crate に置いた。host の関数 → crate の API の表を D7 に置いた。(2) openConnections は
close pending の接続を含む (§5.1 step 10.1) — §2.0 に 1 つの定義、Y3 に blocked の期待値。(3) backend の差し替えで待ちの field を消す
(D8・X10・Y13)。(4) versionchange の listener を持つ `IDBDatabase` は GC で消えない (§4.4、keepalive の seam の arm — D8・Y14)。
(5) 同期の DataError は待っている transaction でも同期 (add or put step 11 の検査を呼び出しの場に — D4・X15)。(6) 待っている transaction
の `openCursor` は start の task で行を読む (D4・X14)。(7) 予約は finished で解ける・delete の予約は段 `StepQueued` (K1・D8)。(8) C-2 の
open は判定を占有の step の中で行う (`IdbOpenStep`、D5・X16)。(9) VM・agent をまたぐ接続の受け手を slot `#11-idb-cross-tab-versionchange-vm`
と B1 plan §8 に名指した (§1.3・§8)。(10) U9 は slot `#11-idb-transaction-turn-spanning` (PM 1743 で open に登録、閉じるのは PR-0b)。
(11) PR-0b への入力 (iii)(v)(vi) と X1 / Y2 の bracket 版は PR-0 plan に書いた (§8)。ほかに X0 の C-2 での反転、X9 の step、Y5 / Y6 の前提、
失敗の経路、step 10.2 の NOTE、file の表の comment 2 か所、大きさの見積もり、Slice F → PR-0b の辺。

draft 4 → draft 5 の変更 (`/elidex-plan-review` r2 @18c58f52 の R2-IMP-1〜6・R2-MIN-1〜17、PM 1747): (1) 層 1 の名前ごとの先頭の選択も
crate の関数 `scheduling::conn_queue_heads` (NEW) にし、host は事実を集めて crate の関数を呼ぶ loop だけ (D7・D8・§5.4 の DoD (4) を grep で
落ちる形に)。(2) put の key の検査を仕様の順で 2 つに分けた: clone の前の `ops::check_put_key_pre` (step 6・7) と clone の後の
`ops::check_put_key_post` (step 11) (D4・§3・X15)。(3) C-2 の `IdbOpenStep` の task の結果ごとに `open_step` が `None` になる点・予約が
移る点を列挙し、`pending_op` の reset も start と始まる前の abort について書いた (D3・D5・§3.1)。(4) task を 1 つずつ進める test の seam
`VmInner::run_next_task` (NEW: C-2、`#[cfg(test)]`) を決め、X0・X9・PR-0 plan の T-3 をそれで書ける形に直した (§6)。(5) 占有者の無い空の
transaction の start の task は `BEGIN` しない (D3 (1)、X6)。ほかに X10 / Y13 の queue 済みの task、X9 の commit の点 (§5.9 step 8.3)、X16 の
base、§2.0 の古い文、C-3 の file の表、§1.3 / §8 の slot の文言 (PM 1747 a・b と補正)、`IdbOpenStep` が (A) でない理由、open の判定の
step の範囲、base の `object_store.rs` の古い節番号の comment。

draft 5 → draft 6 の変更 (`/elidex-plan-review` r3 focused @6acb1593 の MIN-a〜MIN-i、PM 1752): (1) add or put step 11 の key path の評価を
JSON の形 (`value_to_json` の出力) ではなく step 10 の clone (JS の値) の上で行う — host が clone を保ったまま評価し、決定は crate
(D4・D7・§5.3・X15)。r3 が挙げた 3 つの値 (`{id: undefined}`・Date・binary) は step 11 に届かない (step 10 の保存形式の guard が
DataCloneError にする) ことを確かめて書いた。(2) 3 つの add or put の修正を C-2 に置く理由を PM 1752 として記録し、§5.3 の大きさと
DoD (3) の一覧 (修正の群を分けた) を直した。(3) post の検査は clone の後の `require_active` の検査し直しの後 (base と同じ)。
(4) `conn_queue_heads` の入力は `conn_queue` が `Some` の entry だけ (processed を表す段は無い)。(5) §5.4 の DoD (4) の grep を
`matches!` / `==` / `if let` / `.cmp` / `sort_by_key` まで広げた。ほかに §2.0 の「決めるのは crate」の列挙、X16 の base の version の
書き込み (autocommit)、§6 の seam を使う test に X18、§7 Q4 (cursor.update の同じ評価)、§8 の slot の提案。

draft 6 → draft 7 の変更 (`/elidex-plan-review` r4 focused @27cb3528 の R4-IMP-1・R4-MIN-1〜3、**PM 1756**): (1) key path の評価
(§7.1 evaluate / extract、§7.2 check、§7.4 convert) を crate `elidex-indexeddb` の 1 つの algorithm `key_path` (NEW) にし、値の読みの
trait `KeyPathValue` (NEW) に対して generic にした。host は step 10 の clone に、crate は `serde_json::Value` に trait を実装する。add or put
step 11・cursor.update step 9.2・index の key (`extract_index_keys` / `populate_index`、put の時の index の key) の 4 つの経路がこれを使い、
`ops::extract_key_from_value`・`util::resolve_path`・`util::json_to_idb_key` は消える (D10・D4・D7・§5.3・§6 X15 / X19 / X20)。draft 6 の
host の評価 (`evaluate_key_path_on_clone` / `could_inject_into_clone`) は撤回。(2) §7 Q4 は決定: cursor.update の照合は C-2 (同期の
DataError)。(3) §8 の slot の提案 `#11-idb-key-path-eval-on-json-clone` は撤回 (残る差は保存形式だけで、受け手は既存の
`#11-idb-structured-clone-storage`)。(4) 保存形式の guard (`reject_non_json_storable`) を step 11 の決定の後に動かす (R4-MIN-2、D4・X15 (v))。
(5) §5.4 の DoD (4) の grep の `Ordering::` を `queue_seq` と同じ行に絞った (R4-MIN-1。base で 0 件、対照つき)。(6) X15 (v) の受け手に
`#11-idb-binary-key` (R4-MIN-3)。key path の algorithm の置き場は C-2 (C-1 に乗せられない理由は D10 — base の JSON の評価と結果が違う)。
PM 1756 の問い (2 段に分けるか) への答えは D10 の「置き場」: C-2 の中の 2 つの commit の群。

draft 7 → draft 8 の変更 (`/elidex-plan-review` r5a @4315ebce の IMP-1・IMP-2・MIN-1〜6 と **PM 1758 補正** (12-12)): (1) `a.0` は
valid な key path ではない (§2.5 の identifier は IdentifierName — base の `createIndex` は SyntaxError) ので、D10 の「base の JSON の評価と
結果が違う」の根拠・X20・`key_path` の unit test から外した。C-1 に乗せない理由は (1) `length` と (3) 空の key path で保つ (IMP-1)。
(2) cursor.update の `Unsupported` は step 9.2 の不一致として DataError (IMP-2、D4・D10・X19)。(3) D10 の「host に評価・変換を残さない」は
clone と JSON の経路に限る (MIN-1)。(4) §7.4 の配列の変換で `Unsupported` と `Invalid` が混ざれば `Invalid` (MIN-2)。(5) String の wrapper
の own の `length` (§7.1 の Otherwise の枝、MIN-3)。(6) 群 KP-1 の範囲 (MIN-4)。(7) DoD (6) の 2 つ目の grep を import の呼び出しも拾う形に
(MIN-5)。(8) base `index.rs:567` の「§3.1.1」を「§2.5 Key path」に (MIN-6)。(9) **PM 1758 補正**: Q5 → (B) — 生きた値の §7.4
(`value::js_to_idb_key`) を crate の algorithm に寄せるのは C-2 の後の別の slice **C-2b** (着手前に自分の plan-review) (D10・§5.1・§7・§8)。
(10) **PM 1758 補正**: `createObjectStore` の key path の文法の検査 (§4.4 createObjectStore step 5、SyntaxError) を C-2 に足した (§3・D10・
§5.3・X21)。

draft 8 → draft 9 の変更 (`/elidex-plan-review` r5 focused @ad0f3f89 の R5-IMP-1・R5-MIN-1): (1) crate `index.rs` の `is_identifier` を
ECMAScript IdentifierName (ECMA-262 §12.7.1、`\` UnicodeEscapeSequence と §12.7.1.1 の Early Errors を含む) にする — base は ASCII に
近似しており、C-2 が `createObjectStore` に足す検査が `'café'` / `'名前'` を SyntaxError にして core の supported surface に新しい失敗を
生むため。`unicode-ident` を workspace の依存にして crate が使う (lock に新しい crate は無い)。`createIndex` の非 ASCII の受理も同時に
変わる (D10・§3・§5.3 の file の表と DoD (3)・X21)。(2) `createObjectStore` の step 6 (ConstraintError) を step 8 (InvalidAccessError) より
先に — step 8 の検査を crate の `create_object_store` (`backend.rs`) の重複の検査の後・書き込みの前に動かす (D10・§3・§5.3・X21)。

draft 9 → draft 10 の変更 (`/elidex-plan-review` r6 の IMP 1 件・MIN 2 件): (1) D10 の「XID と ID の差」は XID の述語を使う場を 3 つ
(elidex-js の lexer・regexp の parser・C-2 の IDB `is_identifier`) と名指し、受け手として §8 に slot の提案 `#11-xid-vs-id-identifier-predicate`
(PM 待ち) を足した。(2) D10 の `\u` の箇条で、key path に §12.7.1.1 の Early Errors を当てる根拠の段を (2) 設計原則と明示した (IDB §2.5 は
production との一致しか言わない)。(3) D10 の step 8 の検査の行番号を `database.rs:124-131` (本体) に揃えた。

draft 10 → draft 11 の変更 (**PM 1760**・**PM 1763**、12-12): (1) PM 1760: slot `#11-xid-vs-id-identifier-predicate` は登録済み
(open、Owner VM P4、Re-eval 2027-01-15) — §8 の提案の行を登録済みの slot の行にした (3 つの場と測った差は残す)。(2) PM 1763 の (B): crate の
`index::is_valid_key_path` は文法 (`.` で分け、各 segment が identifier か) だけを持ち、文字の分類は引数 (2 つの `fn(char) -> bool`) で
受ける。host の 2 つの呼び出しの場は elidex-js の lexer の `is_id_start` / `is_id_continue` を渡し、regexp の parser も同じ 2 つを呼ぶ
(D10・§5.3 の file の表と DoD (7)・§6 X21・§7・§9)。(3) その帰結: draft 9 の `unicode-ident` の workspace 化と 2 つの `Cargo.toml` の
変更は取り下げ (D10・§5.3)。crate の unit test は ASCII の分類で文法だけを確かめ、Unicode の振る舞いは X21 が持つ。

draft 11 → draft 12 の変更 (base を `8e4a8d1ab` に — C-1 = #1061、prereq B = #955、VM-P4 Slice F = #1018、listener ごとの checkpoint = #1070
`e90618763`、event handler の error の報告 = #1089 `8baffd51c` が着地した後のコード。PM 2034 / 2042・2057・2161 補正・2209 / 2250):
(1) **コードが D3 (1) と K2×K3 の文と食い違う所を直した**: `finalize_commit` は `backend_txn` が `None` なら何もせずに返る (#1070) ので、始まる前の
空の transaction は「今の形のまま」では complete に届かない。`start` の段で分ける (K2×K3、D3 (6))。(2) 新しい transaction は作った task の中では
必ず `Waiting` になるので、delete を呼び出しの場に残すと、同じ task の先の request が消えた database の上で走る (base では成功する)。
**delete の削除の step を C-2 で占有の順に入れる** (D9 の機構の前倒し — D5・§5.3、§7 Q6)。(3) cleanup の印は `cleanup_pending` で、立てるのは
`txn::create_transaction` だけ。upgrade の filter は無くなった (K5・K3×K5・§3)。(4) checkpoint は listener ごとに走る — 「未確認」を事実に替えた
(D8・§10 U-C11)。`idb_schedule` はすべての checkpoint の末尾で呼ぶ。(5) upgrade の transaction は `upgradeneeded` の task まで inactive で、
request から見えない (§5.7 step 5・10.2・10.4、D5)。(6) C-1 の review から受け取った R-1〜R-3 の期待値を仕様の step で決めた (D4・§5.3・X22〜X25)。
commit の途中の失敗は別の場合 (§5.6 step 5.3)。(7) request の実行を「記録・実行・配送の queue」に分け、start の task から呼べる形にした (D4)。
(8) §5.1 に push の前の検査 (default features の clippy・rustdoc、PM 2209 / 2250)、§8 に PR-0b の新しい辺 (PM 2034 / 2042) を足した。
(9) 保存の JSON を書く段が script を走らせる (継承した `toJSON` 等) — D4 の「user の code が走るのは clone だけ」に反するので、C-2 が
hook を呼ばない写しに替える (D4、X15 (viii))。clone の後の metadata の読み直しは経路が無くなるので消える (D4)。(10) 大きさの問いを §7 Q7 に
足した。(11) §10 に draft 12 の確かめた事実の一覧 (読んだだけで、何も走らせていない)。

draft 12 → draft 13 の変更 (**PM 2771**): (1) Q6 → はい: D9 の削除の step は C-3 から C-2-queue に移る。D9 の中身は変わらず、持つ PR だけが変わる。
(2) Q7 → (B): C-2 を **C-2-ops** (key path の評価 KP-1・KP-2、失敗した操作 R-1〜R-3、page の code を呼ばない JSON の写し、X29) と **C-2-queue** (D1〜D3・
D5・D9 の削除の step・記録・待ちの版の test) に分けた。§5.3 は 2 つの小節になり、file・commit の群・DoD・test・大きさ・前提をそれぞれ持つ。
(3) 値の変換が割り当ての間 JS の値を root する小さな PR (**conv-root**) が C-2-ops の前に着地するので、C の範囲から外した (D3・X27・§5.1)。
(4) 分けた結果変わったこと: clone の後の metadata の読み直しは C-2-ops では残り、C-2-queue が消す (D4)。

draft 13 → draft 14 の変更 (`/elidex-plan-review` @e06a1e47c の IMP 14 件・MIN 29 件、判断 D-i〜D-vii、**PM 2774**):
(1) **D-i** — cursor の反復の同期の検査は、仕様の step ごとに持ち主を 1 つにした: crate の新しい module `cursor_checks` の関数だけが判定し、操作の中と host に
あった写しは消える (D4 R-3・D7・§3・§5.3.1)。(2) **D-ii** — upgrade の要らない open は占有を待たない: C-2-queue の open は名前ごとの先頭で **判定だけの**
task を走らせ、占有を取るのは書くもの (upgrade の transaction と delete の削除) だけになった。upgrade の transaction は判定の後に `Waiting` で作られ、C-3 と同じ形で
start する (§2.0・K1・D3・D5・X16〜X18・X31)。(3) **D-iii** — `deleteDatabase` は bracket の終わりで失われない: `Vm::unbind` と backend の差し替えは、開いた
transaction の rollback の後・表の clear の前に、待っている削除を順に行う (D6・K4×K6・K4×K7・X33)。C-2-queue は `vm/lifecycle.rs` と `vm/vm_api.rs` に
呼び出しを 1 つずつ足す。順を test で見えるようにする (PM 2774 の追加)。(4) **D-iv** — open の step・`abort_transaction`・committing の配送の root の範囲と、それぞれが無い時に
赤くなる test を名指した (D3・D4・D5・X30・X34)。(5) **D-v** — 群 Q-3 を Q-2 に合わせた。(6) **D-vi** — 組み立て直す test は `tests_indexeddb.rs` から
`tests_indexeddb_microtasks.rs` に移す (§5.3.2・§5.5)。(7) **D-vii** — 新しい関数と test は書く時から新しい module に置く (§5.5)。(8) 引用と文: `tx.error` は §5.5 step 5、
X28 は接続を閉じる、committing の期待値に VM-defined の範囲を書いた (D4・X25)、§6.7 step 9.2、§5.10・§5.11 の行、C-2-ops の不変条件の表 (§2.1)、
DoD の grep と対照、§8 の slot の文言、PM の番号。大きさの見積もりは §5.3.1・§5.3.2。

draft 14 → draft 15 の変更 (2 回目の review @57cf982ab、判断 E-i〜E-v、**PM 2784**): (1) **E-i** — open の判定は task ではなく `idb_schedule` の中で行う (C-3 の D8 と同じ形)。
判定の task の段とその task は無くなり、残る task は削除の `IdbDeleteStep` だけで、C-3 がそのまま使う。前に何も並んでいない open は `open()` の呼び出しの中で判定される (base と同じ時点)。
待ちの順 `seq` は段 `AwaitingBackend` の中身になった (D2・D3・D5・D7・D8・K1・K1×K4・K4×K7・K5×K8)。(2) **E-ii** — upgrade の transaction を `upgradeneeded` まで見せないことを、
先に出せる PR **C-2-upgrade** (§5.3.0) に切り出した。(3) **E-iii** — 削除と upgrade は別の名前の transaction の終わりも待つ。main との差として §3.1・§5.3.2 の「後に残るもの」・DoD (11) に書き、
受け手は slot `#11-idb-writers-wait-across-databases`。(4) **E-iv** — X30 は 2 つの root を両方外した時に赤くなる。`abort_transaction` の root だけを固定するのは X34 (ii) の普通の版 (D4)。
(5) **E-v** — cursor の key の変換の後の検査し直しの位置 (D4 R-3、X36)、versionchange の origin は呼び出しの時に取る (D5)、K5×K8 を D7・D8 に合わせた、unbind されない worker (§2.0)。
(6) §3・§5.1・§5.4・§8 の古い文、§6.7 step 9.2.2。
(7) **draft 15 の再 review** (@9b0e0dcfe、CRIT 0 / IMP 0 / MIN 6) の反映、同じ draft の中: 無い database の delete は先頭で答え、占有を待たない (§5.3 step 4 — D3・D5・D6・D7・D9・§3.1・X32 (vii))。
delete も open と同じ所で判定するので、`open_step_heads` は先頭だけを返し、動作の型は要らなくなった。名前の間の event の順の差を §9 と DoD (11) に書いた。返す順は crate の表だけが固定する。
C-2-upgrade の DoD (1) の赤の範囲、§5.4 の書き直す test、§8 の文言。delete の `success` の event の型は §7 の問い Q8。

根拠の段の書き方は umbrella と同じ: 決定の行末に **[仕様]** / **[設計原則: <原則名>]** / **[測定]** / **[VM-defined]**。既存ブラウザの
振る舞い・構造はどの決定の根拠にもしていない。`file:行` は base `af1b0b1d` で自分で読んだもの、または §10 の scout の答え (出所を書いた)。draft 12 で
書いた参照は行番号でなく file と symbol で引く (base `8e4a8d1ab`)。

---

## §1. 問題と目的

### 1.1 欠陥

- **U9 (PM 1737) — bracket の終わりに backend の transaction が開いたまま残る経路が production にある。** shell の
  `animation_microtask_checkpoint` (`crates/shell/elidex-shell/src/lib.rs`、呼び出しは `animation/frame.rs` — Web Animations の
  checkpoint の経路) は `with_bound` の中で `run_microtasks` だけを走らせ (`crates/script/elidex-js/src/engine.rs` → `drain_microtasks`)、
  checkpoint の末尾の `idb_cleanup_transactions` (`crates/script/elidex-js/src/vm/natives_promise.rs` の `drain_microtasks`、本体
  `vm/host/indexeddb/mod.rs`) は、作ったばかりで request の残る transaction を inactive にするだけ (#1070 の後も同じ)。配送の `PendingTask::IdbDeliver` (`vm/host/pending_tasks.rs:100`) は
  `pending_tasks` に残り、SQLite の `BEGIN` (`crates/dom/elidex-indexeddb/src/transaction.rs:47` の `IdbTransaction::begin`、呼び出しは
  `crates/script/elidex-js/src/vm/host/indexeddb/database.rs:288-290`) は開いたまま bracket が閉じる。今は `Vm::unbind` の abort の
  loop (`vm/lifecycle.rs:183-189`) が rollback する (書いた内容が黙って消える)。PR-0b の後は transaction が bracket をまたいで生きる
  (仕様どおり。PR-0 plan §4 D1 の 3 層)。この欠陥は slot `#11-idb-transaction-turn-spanning` (出所
  `docs/plans/2026-07-s5-6b-2f-unbind-survivor-realtime-worker.md:425`、PM 1743 で open に登録 — Owner CI/tools、閉じるのは PR-0b、
  Re-eval 2027-01-15) そのもので、C はこの slot を前提として引く (閉じるのは per-turn の rollback を消す PR-0b — §8)。
- **U14 (PM 1737) — 共有の SQLite 接続の上で transaction を直列にするものが無い。** IDB の backend は VM ごとに 1 つの `IdbBackend` で
  (`vm/host/indexeddb/mod.rs:290` の `ensure_idb_backend`)、すべての database・すべての `IDBDatabase` の transaction が
  backend の `conn` (`crates/dom/elidex-indexeddb/src/backend.rs:151`) の **1 本の接続** に `BEGIN` する。1 つ目が開いている間の
  2 つ目の `BEGIN` は失敗する (SQLite の入れ子の transaction の禁止 — C-1 の X4 が crate の unit test で固定した)。
  症状: 同じ task の中で 2 つ目の `db.transaction()` が **例外になる** — `database.rs:288-290` が `create_transaction` より前に `BEGIN` の
  失敗を投げる (§10 U-C6 の答え。D-20a の probe の「event が来ない」の記述は採らない。C-1 の X1 が固定した)。PR-0b の後は、bracket を
  またいで開いている 1 つ目の commit より前に、後の bracket で `db.transaction()` を呼ぶと同じ失敗になる (PR-0 plan §4 D1 の 3 層)。
- **upgrade の version の書き込み** (§4 D5): `indexedDB.open()` の upgrade は `open_database` (`crates/dom/elidex-indexeddb/src/database.rs:54`)
  が version を **`BEGIN` の前に** 書き (`:70` の作成の枝と `:88` の Greater の枝。Equal の Success と Less の VersionError は書かない —
  §10 U-C7)、続けて `VersionChange` の `BEGIN` をする (`vm/host/indexeddb/factory.rs:154`)。他の transaction が接続を持っていると、version
  の書き込みはその transaction の中に入り (同じ接続)、`BEGIN` は失敗して `abort_upgrade` が version を戻す (`factory.rs:189-198`)。
- **connection queue が無い (§2.2、PM 1738 の Q1 の前提)**: `native_idb_open` と `native_idb_delete_database` (`factory.rs:241`) は呼び出しの
  場で backend を読み書きし、他の接続を待たない。`factory.rs:238-240` の doc は「single-VM scope = no other connections」と書くが、同じ VM が
  同じ database の `IDBDatabase` を複数持てる (`idb_database_states` は `IDBDatabase` ごと、`mod.rs:204-217`)。結果: (i) 同じ VM の他の接続
  に versionchange が出ず、blocked も無く、upgrade / delete は他の接続が閉じるのを待たない (Indexed Database API 3.0 §5.1 step 10.1〜10.5、
  §5.3 step 5〜9)。(ii) `deleteDatabase` の `DROP TABLE` / `DELETE` は共有の接続に直接走り (`elidex-indexeddb/src/database.rs:110-114` →
  `IdbBackend` の `delete_database`、`backend.rs:183`)、保持者の transaction が開いていればその中に入る (保持者が abort すれば黙って戻る)。PR-0b はこの (ii) の
  経路を bracket をまたいで広げる (§2.2)。

### 1.2 目的

1. 1 つの backend (= 1 本の SQLite 接続) の上で、`BEGIN` が開いた `BEGIN` に出会わない。2 つ目の transaction は例外にならず待ち、
   前の transaction が finished になった後に始まる。**[仕様: Indexed Database API 3.0 §2.7.2 (待つこと)。additional constraints の許可]**
2. 始まる順は作られた順。start は database task で行う。**[仕様: §2.7.1 step 2]**
3. 待っている transaction に置かれた request は記録され、start の時に置かれた順に実行される。**[仕様: §2.7.1 step 2、§5.6 step 5.1]**
4. 待ち行列の状態は bracket・GC・backend の差し替え・文書の解放のどれでも、**新しい後始末の場所を足さずに** 正しく消える (§4 D2・D8)。待っている
   削除は消える前に行われる (§4 D6)。
5. upgrade (versionchange) の transaction も同じ待ち行列に入り、version の書き込みはその transaction の中で行われる (§4 D5)。
   upgrade の要らない open は他の transaction を待たない (§5.1 step 3・8〜11。§4 D5)。
6. open と delete の request は (backend, database の名前) ごとの connection queue で 1 つずつ処理され、同じ VM の他の接続に
   versionchange を送り、閉じなければ blocked を送り、閉じるのを待つ。**[仕様: §2.8.2、§5.1 step 1〜3・10.1〜10.5、§5.3 step 1〜9]**
7. backend への書き込みは backend を占有している者だけが行う。`deleteDatabase` の削除 (§5.3 step 11) も占有の順に入る (§4 D9)。
8. 1 つの操作が仕様どおりの結果を出す: key path の評価は 1 つの algorithm (§4 D10)、同期の例外は仕様の step の順、失敗した操作は変更を残さず
   request の `error` で届く (§4 D4)。**[仕様: §4.5・§4.9・§5.6 step 5.3・5.4・§7.1]**

どの PR が持つか: 1〜5 と 7 は C-2-queue (5 のうち transaction の見え方は C-2-upgrade)、6 は C-3、8 は C-2-ops。

### 1.3 範囲の外 (受け手は §8)

- VM・agent をまたぐ接続 (§8 の (1a)(1b)。S5-6b は #457 `9cf7217e` で着地済みで、shell の配線は既にある — 送出の取り出し
  `crates/shell/elidex-shell/src/content/event_loop.rs:312`、他の tab への配送 `app/content_messages.rs:290-305` (送り手の tab は
  `:295-296` で飛ばす)、受け側 `content/message_dispatch.rs:386-397`)。残るのは 2 つで、受け手を分ける:
  - **(1a) 他の tab (別の content thread の VM) の接続が閉じるのを待つこと・blocked**: 既存の半分は `TODO(M4-10)`
    (`app/content_messages.rs:310-311`「Wait for IdbConnectionsClosed from all tabs or timeout, then send IdbUpgradeReady or
    IdbBlocked」、`crates/shell/elidex-shell/src/ipc.rs:537-539`)。受け手は slot `#11-idb-cross-tab-versionchange-vm` (出所
    `docs/plans/2026-07-s5-6-flip-boa-deletion.md:1179` の D2。台帳 `project_open-defer-slots.md` ≈:184・:1227)。PM 1747 (と同日の補正) で
    open — Owner CI/tools、Trigger「shell の broker が他の agent の `IdbConnectionsClosed` を集める PR の着手 (`TODO(M4-10)` の側)」、Re-eval
    2027-01-15、元の条件 (carve の条件) はこの plan の受け渡し (§8 (1a)) に置き換わった。C-3 の
    connection queue の段 `AwaitingClose` が、その受け手が作る「他の tab の接続の closed」の事実を同じ問い合わせに足せる形にする (§2.0)。
    同じ database を別の process が開く場合の `SQLITE_BUSY` も同じ受け手。
  - **(1b) 同じ agent の他の文書の接続**: B1 (agent-scoped World) の後、同じ agent の文書は 1 つの `Vm` を共有するので、その接続は
    C-3 の「同じ VM の接続」の問い合わせに載る見込み (今の backend は VM に 1 つ — 1 つの `Vm` の中で origin ごとに backend を分けるか、
    connection queue の単位 (backend, 名前) をどう引くかは B1 が決める)。受け手は B1 plan (`docs/plans/2026-06-agent-scoped-ecsdom-world.md`) §8 で、
    C-3 の PR がその §8 に 1 行足す (§8 の文言)。
  C は送出の半分 (S5-6a B6 の `enqueue_versionchange`、`factory.rs:66`) を connection queue の正しい step に置き直すだけ。
- readonly どうし・scope の重ならない readwrite どうしの並行 → slot `#11-idb-connection-queue` に残す (§8 (2)。backend の接続の形が
  変わるまで起きない。§4 D1)。
- 異常な close (forced flag、`close` event — storage の消去・I/O の失敗) → 同じ slot (§8 (3))。

---

## §2. 同時に満たす不変条件と交点 (edge-dense: 8 軸)

### 2.0 層の境界 (この plan の正はここだけ。他の節はここを指す)

| | 層 1: **connection queue** (C-3) | 層 2: **backend の占有の順** (transaction queue、C-2-queue) |
|---|---|---|
| 単位 | (backend, database の名前)。backend は VM ごと・origin ごとの storage なので、仕様の (storage key, name) に当たる | backend (= SQLite の接続 1 本)。database の名前を見ない |
| 並ぶもの | open と delete の request (`IDBOpenDBRequest`、`idb_request_states` の entry) | 占有者: transaction (普通の transaction と upgrade の transaction) と、delete の削除の step (§5.3 step 11) |
| 待つもの | 同じ queue の前の request が processed (§5.1 step 3、§5.3 step 3)。openConnections (下の定義) がすべて closed (§5.1 step 10.5、§5.3 step 9)。open の upgrade の transaction が finished (§5.1 step 10.6 = §5.7 step 11) | 占有者が 0 (started で finished でない transaction も、finished でない予約も無い — K1)。次は作成の順 (`seq`) の最小 |
| 待たないもの | backend の占有 (直接は見ない)。**upgrade の要らない open は層 2 に入らない** — 判定は読むだけで、書かない | connection・名前・open の request |
| 送るもの | 他の接続への versionchange (task)、request への blocked (task)、upgrade の transaction の作成 (層 2 へ)、delete の削除の step の占有の申し込み (層 2 へ) | start の task (`IdbStartTransaction`)、削除の step の task |

- **向き**: 層 1 は層 2 を待つ (「接続が closed」= close pending で、その接続の transaction がすべて finished — §5.2 step 3。open は
  upgrade の transaction の finished を待つ)。層 2 は層 1 を待たない。待ちの向きが一方なので、循環は起きない。
- **openConnections** (この plan の唯一の定義。D8・K8 はここを指す。single-VM scope): この VM の `idb_database_states` の entry の
  うち `db_name` が同じもの **すべて** — close pending (`closed` の flag、`mod.rs:210-211`) のものも含む。open では自分の接続 (まだ
  作っていない) を除き、delete ではすべて。**[仕様: §5.1 step 10.1「the set of all connections, except connection, associated with db」、
  §5.3 step 5]** この集合から 3 つの問いを引く (どれも crate の `scheduling::OpenConnections` (NEW) の method、入力は host が entry
  ごとに渡す事実 `ConnFact { close_pending, has_unfinished_txn }` (NEW) の列 — D7):
  - **versionchange の相手** = close pending でないもの (§5.1 step 10.2、§5.3 step 6。step 10.2 だけが close pending を飛ばす)。
  - **blocked の条件** = closed でないものが 1 つでもある (§5.1 step 10.4、§5.3 step 8) — close pending で transaction が残る接続を含む。
  - **待ちの終わり** = すべて closed (§5.1 step 10.5、§5.3 step 9)。
  **closed** = close pending で、その接続 (`db`) の transaction に `Finished` でないものが無い (§5.2 step 3)。entry が無い接続は
  openConnections に入らない — entry が消えるのは、GC の prune (下の keepalive の外にある接続だけ — §4.4「If an IDBDatabase object
  is garbage collected, the associated connection must be closed」)、`Vm::unbind` / 文書の解放 (execution context の破棄、§2.1.1)、
  backend の差し替え (D8) だけで、どれも仕様の上で closed。spec の openConnections は step 10.1 の時点の集合だが、層 1 は同じ名前の
  request を 1 つずつ処理する (K8) ので、待ちの間に同じ名前の接続が新しく開くことは無く、毎回の問い合わせと同じ集合になる。
  他の VM・agent の接続は待たない — この VM から見えず、受け手は §1.3 (1a)(1b)。
- **GC (§4.4)**: close pending でなく `abort` / `error` / `versionchange` の listener を持つ `IDBDatabase` は GC されない
  (**[仕様: §4.4 The IDBDatabase interface の GC の規則]**)。C-3 は keepalive の seam (`gc/keepalive.rs`) に arm を足し (D8)、この
  接続が prune されて「entry が無い = closed」と読まれる経路を消す。
- **versionchange / blocked の配送**: 層 1 だけが送る。同じ VM の接続には `PendingTask` (database task) で `fire_version_change_event`
  (`vm/host/indexeddb/dispatch.rs` の既存の seam) を通す。他の context への送出 (S5-6a B6 の `enqueue_versionchange`) は同じ step
  (§5.1 step 10.2、§5.3 step 6) で出す。「すべての event が送られた」(§5.1 step 10.3、§5.3 step 7) は request の段 `Notified`
  (NEW) — 最後に送り終えた versionchange の task が、同じ request の task が `pending_tasks` に残っていないのを見て書く (draft 3、§4 D8・
  §10 U-C11。取り出しの後・handler の途中で成り立つ問い合わせだけには頼らない)。
- **決めるのは crate、host は事実を集めて渡す** (draft 4、Layering mandate): 層 1 の名前ごとの先頭の選択 (`conn_queue_heads`、draft 6)・
  段の遷移・openConnections の 3 つの問い・close pending の skip・blocked の判定・次の占有者の選択、backend への書き込みの列 (upgrade の開始、delete の step) は `elidex-indexeddb` の名前つきの
  関数。host は entry から事実を集めて呼び、返った段を entry に書き、返った動作 (task の queue・wrapper の作成・event の送出) を行う。
  対応は D7 の表。
- **進める場所は 1 つ**: `VmInner::idb_schedule` (NEW) が層 1 → 層 2 の順に進める。呼ぶのは「作成の直後」(`db.transaction()`・
  `indexedDB.open()`・`indexedDB.deleteDatabase()`) と「毎回の microtask checkpoint の末尾」(`idb_cleanup_transactions` の末尾) の 2 種類だけ。
- **PR の境界**: 層 2 は C-2-queue が作り、層 1 は C-3 が作る。C-2-queue は層 1 のうち **名前ごとの順だけ** を、C-3 と同じ形で先に持つ (draft 14、D-ii):
  open request (open か delete。仕様の open request は両方 — §2.8.1「used when opening a connection or deleting a database」) は `open_step` (NEW) に
  作られた順 `queue_seq` を持ち、crate の `scheduling::open_step_heads` (NEW) が名前ごとの先頭を選ぶ。先頭の open は `idb_schedule` の中で **その場で判定され** (読むだけで、占有を
  見ない)、先頭の delete は、database が無ければ同じくその場で答え、あれば `seq` を取って層 2 に入る (D5)。C-3 は `open_step` を `conn_queue` に、`open_step_heads` を `conn_queue_heads` に置き換え、
  versionchange・blocked・「閉じるのを待つ」の段を足す (§5.4)。C-2-queue と C-3 の間に残る状態は §5.3.2 の「後に残るもの」。
- **backend の持ち主** (見ておく隣): K1・D1・D2 は「backend は VM ごとに 1 つ」という今の形に依る。`#11-idb-origin-backend-not-installed` (PM 2086、Owner VM P4) が
  その形を変える時は、直列化の単位は「SQLite の接続 1 本」のままで、`seq` の出し手 (`IdbBackend`) も同じだが、同じ backend を複数の VM が持つなら
  占有の問い合わせが 1 つの VM の entry では足りなくなる。C はその slot を前提にも範囲にもしない。同じ slot への注: dedicated worker の VM は
  unbind されずに終わり、`close()` の後は task も queue されないので、そこで待っている削除は行われない (D6 の関数は呼ばれない)。今は backend が in-memory で一緒に消えるので差は無いが、
  残る backend を worker に入れる時はその slot が worker の終わりにも同じ関数を呼ぶ (§8)。

### 2.1 不変条件

| # | 不変条件 |
|---|---|
| K1 | **backend の占有者は高々 1 つ、順は作成順**: backend ごとに、占有者は 0 か 1。K1 が数えるもの (crate の `next_occupant` の入力の「占有中」) は (a) `start` が `StartQueued` か `Started` で `state` が `Finished` でない transaction (upgrade の transaction を含む)、(b) 段が `StepQueued` の delete の request (C-2-queue では `open_step`、C-3 では `conn_queue` の段)。**open の request は占有しない** — 判定は読むだけで、占有するのは判定の後に作られる upgrade の transaction (D5)。次に占有するのは、待っているもののうち `seq` が最小のもの。transaction の占有と予約は finished (complete / abort の task が state を `Finished` にした時点) で解ける — start の task より前に finished になった予約 (始まる前の `abort()`、request の無い `commit()`) も同じ時点で解け、その start の task は何もしない (D3 (1))。削除の step は 1 つの task の中で始まり終わる (§2.0)。task の外で削除が走るのは、占有者を rollback した後の unbind と差し替えだけ (D6) |
| K2 | **start は task、request は記録して順に実行**: start は `PendingTask` の 1 つ。始まっていない transaction に置かれた request の操作は所有データとして記録され、start の task で置かれた順に実行され、配送 (`IdbDeliver`) はその時に queue される。started の transaction への request は今と同じくその場で実行される |
| K3 | **lifecycle の state と start は直交**: active / inactive / committing / finished (`IdbTxnState`、`mod.rs:81-87`) は start と別の軸。checkpoint の cleanup (inactive 化と auto-commit)、`commit()`、`abort()` は始まる前の transaction にも効く |
| K4 | **寿命と GC**: 待ちの状態は既存の entry (`idb_transaction_states`・`idb_request_states`) の中だけに置く (新しい表を作らない)。finished でない transaction は既に GC の root (`gc/roots.rs` の (j.2b))、その request は trace される (`gc/trace/host.rs` の `idb_transaction` の `request_list`)。待っている open / delete の request は root にする (C-2-queue が arm を足し、C-3 は条件だけを替える — D5・D8) |
| K5 | **upgrade と versionchange を壊さない**: upgrade の transaction も K1 の順に入る。version の書き込みは upgrade の transaction の中。versionchange の送出は upgrade の start の task の `BEGIN` の成功の後 (C-2-queue。今と同じ不変条件、`factory.rs:157-163` の comment)。C-3 で送出は connection queue の step に移り、upgrade の transaction の作成より前になる (§5.1 step 10.2 → 10.6 の順)。upgrade 中の接続での `transaction()` は InvalidStateError (`database.rs:248-255`)。checkpoint の cleanup は upgrade の transaction に触れない: 掃くのは `cleanup_pending` (§2.7.1 の cleanup event loop) の立った transaction だけで、立てるのは `txn::create_transaction` だけ (`db.transaction()` — §4.4 transaction() step 8)。upgrade の transaction は一度も立たないので filter は無い (#1070)。C-2-queue はこの印と、掃く時の `state == Active` の条件を変えない (外すと、作った task の中の `commit()` の Committing が Inactive に戻る — PM 2057) |
| K6 | **bracket と phase に依らない**: 待ちの進行は bracket の境界に依らない。進めるのは §2.0 の 1 か所 (作成の直後と毎回の checkpoint の末尾) だけで、どちらも bind の内側。「毎回」は文字どおりで、`cleanup_pending` の立った transaction が 1 つも無い checkpoint でも `idb_schedule` を呼ぶ (`idb_cleanup_transactions` に早い return を置かない — PM 2057)。start の task も versionchange / blocked の task も `IdbDeliver` と同じ `pending_tasks` に載る |
| K7 | **占有者の外で書かない**: backend への書き込みは backend を占有している者だけが行う (upgrade の作成と version の書き込み、delete の削除を含む)。例外は無い (draft 1 の `deleteDatabase` の例外は D9 で消える。unbind と差し替えの削除は、占有者を rollback した直後 = 占有者が 0 の点で走る — D6)。読むだけの open の判定は書き込みではない |
| K8 | **connection queue**: (backend, 名前) ごとに、open / delete の request は作られた順に 1 つずつ processed になる。先頭の request は openConnections (§2.0 の定義 — close pending を含む) がすべて closed になるまで進まない。versionchange は openConnections のうち close pending でないものだけに送り、blocked は closed でないものが残れば送る (§2.0 の 3 つの問い) |

**C-2-ops の不変条件** (draft 14)。C-2-ops は queue の軸 (K) を持たず、1 つの操作の中の 4 つの軸を同時に満たす。機構は D4・D10:

| # | 不変条件 |
|---|---|
| O1 | **step の順**: 同期の例外は仕様の step の順に、呼び出しの場で投げる。判定は crate の関数が 1 つずつ持つ |
| O2 | **page の code**: 走るのは仕様が走らせる所だけ (引数の key の変換、add or put step 10 / update step 8 の clone)。その後の評価・guard・JSON の写しは走らせない |
| O3 | **操作の単位**: 1 つの操作の書き込み (key generator の番号を含む) は 1 つの savepoint の中で、失敗したら全部戻る |
| O4 | **失敗の届け方**: 実行の失敗は request の `error` で届き、transaction が committing なら transaction を abort する。届けるまで request と transaction は生きている |

- **O1×O2**: clone の後に `require_active` を検査し直す (clone の中で page の code が transaction を abort し得る)。step 11 / step 9.2 の判定はその後、保存形式の guard は
  さらにその後 (D4 の 1〜5)。
- **O1×O3**: 同期の検査は savepoint を開く前に終わる。savepoint の中で決まるのは key の生成だけ。
- **O1×O4**: 呼び出しの場で投げるのは O1 の検査だけで、`RequestOperation::execute` の失敗は投げない (R-3)。判定が crate の 1 か所なので、同じ key が投げられたり
  `error` で届いたりしない。
- **O2×O3**: savepoint の中では page の code は走らない (操作は所有データだけを持つ)。
- **O2×O4**: clone の中で abort された transaction への操作は、検査し直しの TransactionInactiveError で終わり、実行されない。
- **O3×O4**: savepoint の rollback が先、`error` の配送が後。`error` を取り消した transaction は、失敗した操作の前の状態から続く (R-2)。committing の時は transaction 全体の
  rollback がそれを含む (X25)。

交点 (1 行 = 1 つの機構の決定。以下は C-2-queue と C-3 の K):

- **K1×K2**: start の task を queue した時点で backend は「予約済み」になる (`StartStage::StartQueued` (NEW) — crate の型、D2)。finished で
  ない予約か占有者があれば次を queue しない。予約が start の task より前に finished になれば (K1)、次の checkpoint の末尾の
  `idb_schedule` が次を選ぶ。その時 queue に残る古い start の task は entry が `Finished` なので何もしない — 効く start の task は常に
  高々 1 つ (並ぶことはあっても、2 つ目の `BEGIN` には届かない)。
- **K1×K3**: 保持が解けるのは state が `Finished` になった時。`finalize_commit` (`txn.rs`) の COMMIT の後も `IdbCommitDone` の
  task (`dispatch_commit_done`、`txn.rs`) が `Finished` にするまで保持は続く。`Finished` は `complete` の event より前に書かれるので、
  `complete` の listener の checkpoint (次の行) の時点で保持は解けている。仕様の「are not finished」(§2.7.2) と同じ点で解ける。
- **K1×K4**: 「占有者」と「待ち」は表ではなく、`idb_transaction_states` を `start` と `seq` (NEW) で、`idb_request_states` を delete の段 (`AwaitingBackend { seq }` /
  `StepQueued` — C-2-queue は `open_step`、C-3 は `conn_queue`) で引く問い合わせ。entry が消えれば待ちからも消える (observer registry → component query の対応。§4 D2)。
- **K1×K5**: upgrade の transaction は、判定が UpgradeNeeded になった時に作られ (§5.1 step 10.6 → §5.7 step 2)、その時に `seq` を取って同じ問い合わせに乗る。新しい version は `finalize_commit` の COMMIT で決まり、
  `finish_upgrade` は無い (C-2-queue の review で除いた) ので、次の占有者の `BEGIN` より後に残る upgrade の後始末は無い。
- **K1×K6**: 進める関数 `VmInner::idb_schedule` (NEW) は §2.0 の 2 種類の場所からだけ呼ぶ。finished になる経路 (`dispatch_commit_done`、
  `abort_transaction`、GC の prune、`Vm::unbind`、backend の差し替え) はどれも task か eval の中で起き、その後に checkpoint が来るので、
  finished の後に start が queue されない経路は無い。**checkpoint は dispatch の途中でも走る** (#1070 — `VmInner::invoke_callback`、
  `vm/interpreter.rs`): page の callback が返り、その下に何も走っていなければ (`saved_completion_stack` が空) `drain_microtasks` を呼ぶ。
  したがって次の start は、占有者の `complete` / `abort` の 1 つ目の listener の後に queue され得る。queue するだけで、`BEGIN` は後の task
  なので (`drain_tasks` は入れ子にならない)、残りの listener の後に始まる。順の期待値は「start の task は complete の dispatch の後」(X9)。
- **K1×K7**: 占有者が 1 つなので、占有者の外の書き込みが起き得るのは占有の順を通らない backend 呼び出しだけ。C-2-queue で upgrade の作成と
  version の書き込みを upgrade の transaction の start の task に入れ、delete の削除を占有の step に入れる (D5)。open の判定は占有を通らないが、読むだけ (`decide_open`)。
  C-2-queue の後、占有の順を通らない書き込みは無い (§5.3.2 の DoD (6)、C-3 の後は §5.4 の DoD (2))。
- **K1×K8**: 層 1 は層 2 を「接続が closed」(その接続の transaction が finished) と「upgrade の transaction が finished」を通して待つ。
  層 2 は層 1 を見ない (§2.0 の向き)。delete の削除の step は層 1 の先頭で他の接続がすべて closed になった後にだけ `seq` を取る。C-2-queue では
  「同じ名前の先頭になり、database があると分かった後」に `seq` を取る — closed を待つ段が無いだけで、取る点は同じ。
- **K2×K3**: 始まる前に `commit()` された (committing) transaction は、request があれば start の task で実行して配送を待つ。request の
  list が空なら start を待たない (§5.4 step 2.1 の「request list の全項目が processed」は空なら即座に成り立つ) — `finalize_commit` は
  **`start` が `Started` でなければ** COMMIT せずに `IdbCommitDone` を queue する (C-2-queue が足す枝)。今の `finalize_commit` は `backend_txn` が `None` なら
  「もう書いた」と読んで何もせずに返る (#1070 — 最後の request の event の listener が `commit()` した後、dispatch の終わりでもう一度呼ばれる
  場合のため)。その読みが正しいのは `Started` の時だけなので、`Started` の側に残す。2 つを分けるのは `backend_txn` ではなく `start` の段で、
  `backend_txn.is_some()` ⇒ `Started` (D2) と合わせて 3 つの場合 (始まっていない・書く前・書いた後) が一意に決まる。占有者が無く作成の
  直後に start の task が queue 済みでも、その task は `Committing` で `request_list` が空の entry に `BEGIN` しない (D3 (1)、X6)。始まる前の
  `abort()` は rollback するものが無く (`backend_txn` が `None`)、記録された request を AbortError で配送する (§5.5 step 6)。
- **K2×K4**: 記録された操作 (`RequestOperation`) は所有データ (key、clone 済みの値の文字列、range、store / index の名前、cursor の
  向き) だけを持ち、`JsValue` / `ObjectId` を持たない — cursor を開く操作も例外ではない。cursor の wrapper と host の cursor 状態は
  呼び出しの場で作り (位置はまだ読まない)、request の既存の staged の `DeferredOutcome::CursorIteration { cursor_id }` が今と同じく
  cursor を指して trace する (`gc/trace/host.rs` の `idb_request`、DR-3)。start の task はその `cursor_id` で cursor 状態を引いて操作に渡す (D4)。
  trace に新しい arm は要らない。request の wrapper は `request_list` の trace で生きる。
- **K2×K5**: upgrade の transaction への request は upgradeneeded の配送の後にしか置けない (それまで script は transaction に届かない —
  C-2-upgrade が `request.transaction` を `upgradeneeded` の task で書くことで成り立つ。base は作成の時に書く。D5)。
  upgrade の transaction の start の task (`IdbStartTransaction` — 普通の transaction と同じ task) がすることは、作成 (database が無い時、version 0) → `BEGIN` →
  version の書き込み → (C-2-queue のみ: versionchange の送出) → `IdbUpgrade` の queue (今 `factory.rs` の `native_idb_open` がその場でしていることを start に移す。D3・D5)。
- **K2×K6**: start の task と `IdbDeliver` は同じ `pending_tasks` を通る。animation の checkpoint の経路で queue された start の task は、
  次に `drain_tasks` が走る時に走る (`IdbDeliver` が今そうであるのと同じ)。`drain_tasks` を呼ぶのは `settle_tasks_and_reactions` (`host/pending_tasks.rs`)
  だけで (#1070)、その呼び出し元は `VmInner::eval`・engine の `drain_reactions`・timer の checkpoint・worker の turn・history の event。
  content thread の毎回の turn の step 5 (`content/event_loop.rs` — §10 U-C3 の答え) は `drain_reactions` を通る。埋め込まれた文書 (iframe) は
  turn ごとに `run_queued_tasks` (`elidex-shell/src/lib.rs`、#1070) が流す。animation の checkpoint そのものは今も task を流さず、次の turn の
  step 5 が流す。
- **K2×K7**: 記録された操作は start の task の中、`BEGIN` の後でだけ実行する。始まる前の transaction の request が呼び出しの場で
  backend に触れるのは、同期の検査のための store の metadata の読みだけ (§10 U-C2 の答え。読みは呼び出しの場に残す — §4 D4)。
  同期の例外の検査 (add or put step 6・7 と step 11 の DataError) は backend に触れない crate の 2 つの関数 (clone の前と後) で呼び出しの
  場に残し、待っている transaction でも同期に投げる (D4、X15)。検査の後、実行までに metadata が変わっていれば、操作の中の `resolve_key` の照合が
  request の error にする (C-1 の形のまま)。step 11 と cursor.update step 9.2 の key path の評価も backend に触れない
  crate の `key_path` (D10) で、同じく呼び出しの場。key の生成 (key generator) だけが backend に触れ、操作の中に入る。
- **K2×K8**: 層 1 の request (open / delete) は transaction を持たないので K2 の記録の対象ではない。open の結果 (connection) と delete の
  結果 (version) は今と同じく `DeferredOutcome` の staged + `IdbDeliver` で届く。
- **K3×K4**: 始まる前に committing / aborted になった transaction も `Finished` になるまで (j.2b) で root。始まる前に finished に
  なった transaction の start の task は、state を見て何もしない。
- **K3×K5**: cleanup は `cleanup_pending` の立った transaction だけを掃き、upgrade の transaction には立たない (K5) ので、`upgradeneeded` の
  listener の間の checkpoint も upgrade の transaction を inactive にしない。upgrade の transaction の active を始めるのは `dispatch_idb_upgrade`
  (§5.7 step 10.4)、終えるのは `run_post_dispatch` (step 10.6) だけ。それより前は inactive (§5.7 step 5)。base は作成の時から `Active`
  なので C-2-upgrade が直す (D5)。
- **K3×K6**: 始まる前の transaction も、作った callback の後の checkpoint で inactive になる (§2.7.1 の cleanup)。`success` / `error` の listener の中で
  作った transaction は、その listener の後の checkpoint で inactive になり、次の listener では使えない。配送中の transaction (印は既に消えている) は
  dispatch の終わりまで active のまま。待ちの進行は bracket と
  関係が無いので、bracket の終わりに始まる前の transaction が残ることは、PR-0b の後は正常な状態。
- **K3×K7**: abort の rollback は占有者 (started) にだけ起きる。始まる前の abort は backend に触れない。
- **K3×K8**: 接続の closed は「close pending で、その接続の transaction がすべて `Finished`」。始まる前に abort された transaction も
  `Finished` になった時点で closed の判定から外れる。`close()` の後に始まる前の transaction が残っていれば、それが finished になるまで
  connection queue の先頭は待つ (§5.2 step 3)。
- **K4×K5**: upgrade の transaction の entry は既存の `upgrade_request` / `upgrade_handle` の field を持つ (`mod.rs:168-173`)。
  始まる前の `upgrade_handle` は backend の handle だが `BEGIN` は持たない。
- **K4×K6** (draft 14、D-iii): PR-0b の前は、bracket の終わりの `Vm::unbind` が 3 つを **この順で** 行う: (1) 開いた transaction の rollback、(2) 待っている削除の
  実行 (`VmInner::idb_run_waiting_deletions` (NEW: C-2-queue)、D6)、(3) IDB の 7 つの表の clear。(2) が (1) より前なら `DROP` が占有者の `BEGIN` の中に入って
  rollback で戻り、(3) より後なら名前を持つ entry がもう無い。待っていた transaction と open は (3) で消える — 何も書いていないので durable な効果は失われず、event と
  結果が来ないことは今の started の transaction と同じ類で、PR-0b が直す。queue 済みの task は entry が無いので何もしない。PR-0b の後は entry が bracket を
  またぎ、待ちもそのまま続くので、(2) の呼び出しは `Vm::unbind` から消える (文書の解放には要る — §8)。C-2-queue が `vm/lifecycle.rs` に足すのはこの呼び出し 1 つだけ。
- **K4×K7**: backend の差し替え (`install_idb_backend`、`vm/vm_api.rs`) は占有者を古い接続で rollback し、transaction の
  entry を消すが、request の entry は残して `abort_pending_idb_requests` (`host/indexeddb/mod.rs`) でその場で Done + AbortError にする。C-2-queue は unbind と同じ理由で、
  **古い** backend を渡した `idb_run_waiting_deletions` の呼び出しを rollback の後・`abort_pending_idb_requests` の前に 1 つ足す (今の `deleteDatabase` は呼び出しの場で
  古い backend から消えるので、差し替えでも失われない)。新しい backend には触れない。request の結果は今と同じ AbortError。C は既存の `abort_pending_idb_requests` の中で、
  Pending の request の `pending_op`・`open_step` (C-2-queue) と、Pending に限らず全 request の `conn_queue` (C-3) も `None` にする (新しい後始末の場所ではなく、既存の 1 か所の reset)。不変条件:
  `conn_queue` / `open_step` / `pending_op` が `Some` の request は Pending。ただし `conn_queue` の段 `Upgrading` を除く (`upgradeneeded` で done になる — §5.4「実装の形」(2))。差し替えの外でこの不変条件を保つ点: `pending_op` は start の task が実行の前に取り出し、
  始まる前の abort が AbortError を staged にする前に取り出す (D3 (5)・(7))。`open_step` は、open では判定が、delete では
  `IdbDeleteStep` の task が、どの結果でも `None` にする (D5 の表)。`conn_queue` は processed の時に `None` (D8)。これで差し替えの後、古い待ちは root にも占有の問い合わせにも残らず (K4×K8 の root の arm は
  `open_step` / `conn_queue` を見る)、queue 済みの task (start・delete step・versionchange・blocked) は entry が無いか `open_step` / `conn_queue` が
  `None` なので何もしない。queue 済みの `IdbUpgrade` (C-2-upgrade の後は `txn_id` を持つ — D5) も、その transaction の entry が無ければ何もしない
  (差し替えの後に古い open request に `upgradeneeded` を出さない)。`seq` / `queue_seq` は backend が出すので、新しい backend の順は 0 から始まり、古い値と比べられる entry は
  残らない (X10、Y13)。
- **K4×K8**: connection queue の状態は open / delete の request の entry の field (`IdbRequestState` の `conn_queue` (NEW)) だけに置く。
  request は待っている間 task に載らないので、新しい root の arm を 1 つ足す (`gc/roots.rs` の arm と `GcRoots` の field、`gc/collect.rs`
  の `GcRoots` の literal に 1 行。足すのは C-2-queue (待っている open / delete の request の `open_step` — D5)、C-3 は arm の条件を `conn_queue` に替える
  — §5.3.2・§5.4)。prune・`Vm::unbind` は entry を消すだけで、queue からも消える (prune の側の変更は
  無い — root の request は prune されない)。差し替えは K4×K7 のとおり `conn_queue` を `None` にする。openConnections の側の
  `IDBDatabase` の生存は §4.4 の規則で keepalive の seam が持つ (§2.0、D8)。
- **K5×K6**: versionchange の送出の時点は、C-2-queue で open の呼び出しから upgrade の transaction の start の task (`BEGIN` の後) に
  動き、C-3 で connection queue の step (§5.1 step 10.2) に動く。どちらも task の phase。
- **K5×K7**: `open_database` を、読むだけの判定 `database::decide_open` (NEW: Success / UpgradeNeeded / VersionError と old / new の
  version) と、書く列 `database::begin_upgrade` (NEW: 作成 → `BEGIN` → version の書き込み) に分ける (D5)。作成 (version 0、§5.1 step 6)
  は `BEGIN` の前に、version の書き込みは `BEGIN` の後に走るので、abort (rollback) は version を戻し、作成は残る (§5.7 step 8、§5.8 step 3)。`abort_upgrade` の backend の
  書き戻しは消す (§4 D5、§10 U-C4)。
- **K5×K8**: open の判定 (§5.1 step 4・5・7 と step 10 の条件) は、同じ名前の先頭になった時に `idb_schedule` の中で行う (C-2-queue は `open_step`、C-3 は `conn_queue`。
  D7・D8)。
  先頭になれるのは、同じ名前のより古い request が無く、**その名前の finished でない upgrade の transaction (`Waiting` も `Started` も) が無い** 時だけ。同じ名前の upgrade が
  終わるまで次の open は判定しないので、判定が他人の未 commit の version を読むことは無い (§5.7 step 6 の NOTE「until this transaction
  is finished, no other connections can be opened to the same database」)。占有を待たない判定が、別の transaction の `BEGIN` の中で読んでも正しい理由は D5。
- **K6×K7**: 交点なし (K7 は backend の呼び出しの位置の規則で、どの phase で呼ぶかに依らない)。
- **K6×K8**: connection queue の段は `idb_schedule` の中でだけ進む。versionchange / blocked は `PendingTask` で送り、`idb_schedule` の
  中で script を走らせない。
- **K7×K8**: delete の削除は「他の接続がすべて closed」の後、さらに占有の順 (K1) を通る。closed の接続の transaction は finished なので、
  同じ名前の transaction の中に入ることは層 1 が、別の名前の保持者の transaction の中に入ることは層 2 が防ぐ。

### 2.2 PR-0b は「保持者の transaction が開いている間に `deleteDatabase` が届く経路」を増やすか (PM 1738 の Q1 の条件)

**増える。** 確かめた事実 (2026-12-12、自分で読んだ):
- `native_idb_delete_database` (`crates/script/elidex-js/src/vm/host/indexeddb/factory.rs:241`) は呼び出しの場で
  `elidex_indexeddb::database::delete_database` を呼び、`IdbBackend` の `delete_database` (`crates/dom/elidex-indexeddb/src/backend.rs:183`) が
  共有の `self.conn()` に `DROP TABLE` / `DELETE` を直接実行する。開いている SQLite の transaction があれば、その中に入る。
- 今: 保持者の backend の transaction が開いているのは、それを始めた bracket の中だけ (bracket の終わりの `Vm::unbind` が abort する —
  PR-0 plan §4 D1)。後の bracket の `deleteDatabase` は開いた transaction に出会わない。同じ bracket の中で delete が届く経路だけがある。
- PR-0b の後: 配送の task が後の bracket に残った transaction (U9 の経路) は、commit するまで bracket をまたいで開いている。
  その間の **どの bracket の** `deleteDatabase` も保持者の transaction の中に入り、保持者が abort すれば黙って戻り、commit すれば
  保持者の commit と一緒に確定する。transaction だけを並べる層 2 は、これを防がない。

**PM 1738 の決定: (C-i)** — 仕様の connection queue (§2.8.2、§5.1 step 1〜3・10、§5.3 step 1〜9) をこの plan で PR-0b の前に作る (C-3)。
delete の削除は層 1 (同じ名前の接続が閉じるのを待つ) と層 2 (占有の順) の両方を通る (§2.0、K7×K8)。棄却した (A)・(C-ii) は §9。

**draft 12 から**: 上の経路 (保持者の transaction の中に delete が入る) は、層 2 の側が C-2-queue で閉じる — 削除が占有の step に入るので、どの transaction の
`BEGIN` の中にも入らない (D5)。C-3 に残るのは「他の接続が閉じるのを待つ」(層 1) だけ。

### 2.3 PR ごとの `vm/lifecycle.rs` / GC の prune との関係、WebCrypto PR-0a との直列 / 並行 (PM 12-12 の追加条件、PM 1738 の条件 4)

PR-0a の範囲 (PR-0 plan §5.3 の PR-0a と D6) は `vm/lifecycle.rs` の `Vm::teardown_document` (本体を `Vm::release_document_state` (NEW: PR-0a)
に切り出す)、`engine.rs` の `teardown_document` (`:418-427`) と `Drop` の comment、`elidex-script-session/src/engine.rs` の
`HostDriver::teardown_document` の doc、`elidex-shell/src/lib.rs` の `teardown_document` の doc。GC の prune は `gc/prune.rs` の
`VmInner::prune_side_stores` (prereq B = #955 で着地)。

| PR | `vm/lifecycle.rs` | GC の prune (`gc/prune.rs`) | PR-0a の 4 file | 結論 |
|---|---|---|---|---|
| C-1 (着地済み、#1061) | 触らない | 触らない | 触らない | — |
| C-2-upgrade | 触らない | 触らない (`gc/roots.rs` の task の arm 1 つだけ) | 触らない | どの PR とも並行。C-2-queue の前 |
| C-2-ops | 触らない | 触らない | 触らない | PR-0a と file も意味も重ならない。conv-root の後 (§5.1) |
| C-2-queue | **`Vm::unbind` に呼び出し 1 つ** (`idb_run_waiting_deletions`、rollback の loop の後・7 つの表の clear の前 — K4×K6・D6) | 触らない (D3 — finished の経路ごとの hook を足さない)。ただし `gc/collect.rs` の `GcRoots` の literal (prune ではない、mark の root の組み立て) に 1 行足す (待っている open / delete の request の root — D5、§5.3.2) | 触る file は `lifecycle.rs` だけが重なる。関数は違う (PR-0a は `teardown_document`、C-2-queue は `unbind`) | 意味は重ならず、後から着地する側が rebase する。C-2-upgrade と C-2-ops の後 |
| C-3 | 触らない (C-2-queue の関数の中身だけが `conn_queue` を読む形になる — D6) | 触らない (K4×K8 — root の arm の条件の変更は `gc/roots.rs`、§4.4 の arm は `gc/keepalive.rs`、prune は entry を消すだけ) | 触らない | 同上。C-2-queue の後 |

unbind の経路を変えるのは C-2-queue の呼び出し 1 つだけ。待ちの状態は既存の entry の中にあり、今の `Vm::unbind` と PR-0b の後の
`release_document_state` が entry を消すだけで待ちも消える — 消す前に待っている削除を行う (D6)。C-2-queue は `vm/vm_api.rs` の `install_idb_backend` にも同じ呼び出しを 1 つ足す
(K4×K7)。C-1・C-2-upgrade・C-2-ops・C-3 は `gc/collect.rs` を触らない。C-2-queue は `gc/collect.rs` の `GcRoots` の
literal の IDB の field の隣に 1 行足すだけ。`structured_clone.rs` は C のどの PR も触らない。

**順** (PM 1738・1742・2771・2784。draft 15 の時点): prereq B (#955)・C-1 (#1061)・VM-P4 Slice F (#1018) は着地済み。残りは
conv-root → C-2-ops → C-2-queue → C-3 → PR-0b (PR-0a はどれとも並行) と、C-2-upgrade → C-2-queue (C-2-upgrade は conv-root・C-2-ops と並行)、C-2-ops → C-2b (§5.1)。C-2-ops / C-2-queue / C-3 が PR-0a を待つ file の理由は無い (表)。PR-0b は C と同じ IDB の host の file
(`database.rs`・`txn.rs`・`request.rs`・`object_store.rs`・`index.rs`・`cursor.rs` の brand check、`mod.rs` の `backend_txn` の doc) を触るので、
C-3 の後に rebase する。PR-0b にはもう 1 つ辺がある (PM 2034 / 2042 — §8)。C は PR-0b が動かす clear の数を変えない (新しい表を作らない — K4)。PR-0b が clear を動かす時、待っている削除の呼び出しも一緒に動く (§8)。

---

## §3. Spec coverage map

引用は 2026-12-12 に `.claude/tools/webref` で引いた (`heading IndexedDB-3 2`、`heading IndexedDB-3 5`、
`body IndexedDB-3 transaction-scheduling`、`body IndexedDB-3 transaction-lifecycle`、`body IndexedDB-3 async-execute-request`、
`body IndexedDB-3 commit-transaction`、`body IndexedDB-3 abort-transaction`、`body IndexedDB-3 upgrade-transaction-steps`、
`body IndexedDB-3 upgrade-transaction-construct`、`body IndexedDB-3 dom-idbdatabase-transaction`、
`body IndexedDB-3 cleanup-indexed-database-transactions`、`body IndexedDB-3 connection-queues`、`body IndexedDB-3 open-requests`、
`body IndexedDB-3 opening`、`body IndexedDB-3 closing-connection`、`body IndexedDB-3 deleting-a-database`、
`body IndexedDB-3 abort-upgrade-transaction`、`body IndexedDB-3 database-connection`、`body IndexedDB-3 dom-idbfactory-databases`、
`body html perform-a-microtask-checkpoint`、`dfn html 'perform a microtask checkpoint'` = §8.1.7.3、`dfn IndexedDB-3 'start'` = §2.7.1、
draft 3 で `dfn IndexedDB-3 'databases()'` = §4.3 The IDBFactory interface と `body IndexedDB-3 opening` の step 10.2 の NOTE を足した。
draft 4 で `heading IndexedDB-3 4` (§4.4 The IDBDatabase interface = `#database-interface`、§4.5 The IDBObjectStore interface)、
`body IndexedDB-3 database-interface` (GC の規則)、`dfn IndexedDB-3 'add or put'` = §4.5 と `body IndexedDB-3 add-or-put`、
`body IndexedDB-3 deleting-a-database` (step 11 の失敗) を足した。draft 6 で `dfn IndexedDB-3 'extract a key from a value using a key path'` /
`'evaluate a key path on a value'` = §7.1 Extract a key from a value、`dfn IndexedDB-3 'check that a key could be injected into a value'` =
§7.2 Inject a key into a value、`dfn IndexedDB-3 'convert a value to a key'` = §7.4、`dfn IndexedDB-3 'clone'` = §5.11、
`dfn IndexedDB-3 'store a record into an object store'` = §6.1 と、`body IndexedDB-3 evaluate-a-key-path-on-a-value` /
`extract-a-key-from-a-value-using-a-key-path` / `check-that-a-key-could-be-injected-into-a-value` / `store-a-record-into-an-object-store` を足した。draft 7 で `dfn IndexedDB-3 'update(value)'` = §4.9 The IDBCursor interface と `body IndexedDB-3 dom-idbcursor-update`、`dfn IndexedDB-3 'convert a value to a multiEntry key'` = §7.4 と `body IndexedDB-3 convert-a-value-to-a-key` / `convert-a-value-to-a-multientry-key`、`heading IndexedDB-3 2.6` = §2.6 Index と `body IndexedDB-3 index-construct`、`heading IndexedDB-3 7.1`・`7.2`・`7.4` を足した。draft 8 で `heading IndexedDB-3 2.5` = §2.5 Key path と `body IndexedDB-3 valid-key-path`、`dfn IndexedDB-3 'createObjectStore(name, options)'` = §4.4 The IDBDatabase interface と `body IndexedDB-3 dom-idbdatabase-createobjectstore`、`aoid ecma262 StringCreate` = §10.4.3.4 と `aoid ecma262 StringGetOwnProperty` = §10.4.3.5 (`body` で step を読んだ) を足した)。
draft 12 (2026-12-23) で C-2 の行の step を引き直した: §2.7.1 lifecycle・cleanup、§5.4、§5.5、§5.6、§5.7、§5.10 (`fire-error-event`)、§4.9 の
`continue`・`advance`・`continuePrimaryKey`・`update`・`delete`、§6.1、§6.4 (delete records)、§6.7 (iterate a cursor)、§2.11 (key generator)、
§2.8.1、§5.3、HTML §8.1.7.3・§8.1.4.4 (clean up after running script)。step の番号は draft 11 までの表と一致し、下に足した行だけが新しい。
draft 14 (2026-12-23) で `body IndexedDB-3 abort-transaction`・`fire-error-event`・`clone`・`cursor-iteration-operation`・`dom-idbcursor-continue`・
`dom-idbcursor-advance`・`dom-idbcursor-continueprimarykey`・`opening`・`deleting-a-database`・`upgrade-transaction-steps`、`dfn html StructuredSerializeInternal` =
HTML §2.7.4・`dfn html StructuredSerializeForStorage` = §2.7.6 を引き直した。
PR の列は「Touch」の先頭に書いた。

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| Indexed Database API 3.0 §2.7.2 Transaction scheduling | read-only の条件 | 前に作られ、scope が重なり、finished でない read/write が無い | C-2-queue: `elidex_indexeddb::scheduling::next_occupant` (NEW)。additional constraint (接続 1 本) で作成順の 1 つずつに強める | ✓ | yes |
| Indexed Database API 3.0 §2.7.2 Transaction scheduling | read/write の条件 | 前に作られ、scope が重なり、finished でない transaction が無い | 同上 | ✓ | yes |
| Indexed Database API 3.0 §2.7.2 Transaction scheduling | additional constraints | 「not required to start non-overlapping read/write transactions in parallel」 | 同上。並行させない根拠 (§4 D1) | ✓ | no |
| Indexed Database API 3.0 §2.7.1 Transaction lifecycle | step 1 | 作られた時の state は active (start と無関係) | C-2-queue: `txn::create_transaction` は `Active` のまま、`start` を `Waiting` で作る | ✓ | yes |
| Indexed Database API 3.0 §2.7.1 Transaction lifecycle | step 2 | 条件が満たせる時に「queue a database task to start」。start の後に request を置かれた順に実行 | C-2-queue: `PendingTask::IdbStartTransaction` (NEW) → `txn::dispatch_start_transaction` (NEW) | ✓ | no |
| Indexed Database API 3.0 §2.7.1 Transaction lifecycle | step 4 | 始まる前でも abort できる | C-2-queue: `txn::abort_transaction` (`backend_txn` が `None` の枝) | ✓ | yes |
| Indexed Database API 3.0 §2.7.1 Transaction lifecycle | step 5 | 作った task の終わりの cleanup (cleanup event loop が合うものだけを inactive にし、印を消す — cleanup steps 2.1・2.2)、inactive で request が全部終われば commit | `idb_cleanup_transactions` (`cleanup_pending` かつ `Active` のものだけ — #1070 で着地、C-2-queue は掃く条件を変えない)・`run_post_dispatch` (配送の後。`Active` の時だけ inactive に戻す、変えない)。C-2-queue は掃いた後の末尾に `idb_schedule` を無条件に足す | ✓ | no |
| Indexed Database API 3.0 §5.6 Asynchronously executing a request | step 4 / 5.1 / 5.6 | request list に足す / 先頭の未処理になるまで待つ / 実行後に database task | C-1 (着地): `request::async_execute` が操作を受ける入口。C-2-queue: started ならその場で実行、そうでなければ記録 | ✓ | yes |
| Indexed Database API 3.0 §5.6 Asynchronously executing a request | step 5.3 / 5.4 / 5.6 | 結果が error で transaction が **committing** → その error で transaction を abort して終わる / 結果が error (committing でない) → その操作が行った変更をすべて戻す / 成功・失敗の event | C-2-ops: `request::dispatch_idb_deliver` の先頭 (5.3、R-3)、crate の `with_savepoint` を cursor の update / delete と key generator の更新まで広げる (5.4、R-2) | ✓ | yes |
| Indexed Database API 3.0 §5.4 Committing a transaction | step 1 / 2.1 / 2.5 | committing / request list の全項目が processed まで待つ (空なら即座) / finished と complete は task | C-2-queue: `txn::commit_transaction`・`txn::finalize_commit`・`dispatch_commit_done`。始まる前の空の transaction は COMMIT なしで finished (`finalize_commit` を `start` で分ける — K2×K3) | ✓ | yes |
| Indexed Database API 3.0 §5.5 Aborting a transaction | step 1 / 2 / 5 / 6 / 7 | finished なら何もしない / rollback / transaction の error に原因を置く / request ごとに AbortError の task / abort の task | C-2-ops: request の error は step 6.3 の新しい AbortError で、transaction の error (step 5) とは別。関数の中で transaction と request を root する (D4)。C-2-queue: `txn::abort_transaction` が、記録された request (配送の task が未 queue) にも AbortError の配送を queue する | ✓ | yes |
| Indexed Database API 3.0 §5.7 Upgrading a database | step 5 / 6 / 8 / 10 / 11 | inactive / start / version の変更は transaction の一部 / upgradeneeded の task (10.1 result、10.2 request の transaction、10.3 done、10.4 active、10.5 fire、10.6 inactive) / finish を待つ | C-2-upgrade: transaction を **inactive** で作り、`dispatch_idb_upgrade` が 10.1〜10.6 を行う (base は作成の時に active で作り request に書く — D5)。C-2-queue: 判定が `Waiting` で entry を作り、upgrade の start の task が (作成) → `BEGIN` → version の書き込み → `IdbUpgrade` の queue。C-3: step 11 の待ちを connection queue の段 `Upgrading` (NEW) に | ✓ | yes |
| Indexed Database API 3.0 §5.8 Aborting an upgrade transaction | step 3 / 4 | connection の version を 0 (新規) か database の version に / store の集合を戻す | C-2-queue: `abort_upgrade` の backend の書き戻しを消す (rollback が戻す)。connection の側の戻しは host の state のまま (§4 D5) | ✓ | no |
| Indexed Database API 3.0 §4.3 The IDBFactory interface | databases() step 4.3.1 | db の version が 0 なら飛ばす | C-2-queue: `elidex_indexeddb::database::list_databases` が version 0 の行を返さない (§4 D5。C-2-queue で aborted な最初の upgrade が version 0 の database を残すようになるため) | ✓ | yes |
| Indexed Database API 3.0 §2.7.3 Upgrade transactions | — | upgrade 中の接続での `transaction()` は例外 | `native_db_transaction` の `upgrading` の検査 (変えない) | ✓ | yes |
| Indexed Database API 3.0 §4.4 The IDBDatabase interface | transaction() step 1–9 | step 7 で作るだけで、start は §2.7.1 | C-2-queue: `native_db_transaction` から eager な `BEGIN` を消す | ✓ | yes |
| Indexed Database API 3.0 §2.8.2 Connection queues | — | (storage key, name) ごとの open / delete の request を順に、前の request の完了まで次を処理しない | C-3: `IdbRequestState::conn_queue` (NEW) と `VmInner::idb_schedule` (NEW) の層 1 | ✓ | yes |
| Indexed Database API 3.0 §5.1 Opening a database connection | step 1–3 | queue に足す / 前の request の processed を待つ | C-2-queue: `native_idb_open` は `open_step` を置いて `idb_schedule` を呼ぶだけになり、step 3 の「前の request を待つ」を名前ごとの先頭で持つ (D5)。C-3: `open_step` を `conn_queue` に替える | ✓ | yes |
| Indexed Database API 3.0 §5.1 Opening a database connection | step 4–9 | database の有無 / version の既定 / 作成 / VersionError / connection の作成 | C-2-queue: 判定 `database::decide_open` (step 4・5・7 と step 10 の条件) と書く列 `database::begin_upgrade` (step 6 の作成を含む) の分割、判定は同じ名前の先頭になった時に `idb_schedule` の中で行い、**占有を取らない** (D5)。書く列は upgrade の transaction の start の task。C-3: 先頭の選択を connection queue に移す | ✓ | yes |
| Indexed Database API 3.0 §5.1 Opening a database connection | step 10.1–10.5 | openConnections (close pending を含む) / そのうち close pending でないものへの versionchange / 送られるまで待つ / closed でないものが残れば blocked / すべて closed まで待つ | C-3: crate の `scheduling::OpenConnections` (NEW) と段 `Notifying` / `Notified` / `AwaitingClose` (NEW、crate の `ConnQueueStage`)。同じ VM の接続だけ (§2.0)。step 10.2 の NOTE (先の handler が閉じた接続には送らない) は `IdbVersionChange` の dispatch が close pending を見て飛ばす | ✓ | yes |
| Indexed Database API 3.0 §5.1 Opening a database connection | step 10.6–10.8 / 11 | upgrade / connection が閉じたら AbortError / request の error で close / connection を返す | C-2-queue: upgrade の transaction の作成と結果 (今の `dispatch_idb_upgrade` の流れ)。C-3: 段 `Upgrading` の終わりで次の request へ。step 10.7 (接続が閉じた時の AbortError) と 10.8 (新しい AbortError) は C-3 の直後の PR が満たす (`txn::settle_open_request`、slot `#11-idb-upgrade-open-request-result` を閉じる) | ✓ | yes |
| Indexed Database API 3.0 §5.2 Closing a database connection | step 1 / 3 | close pending を立てる / 接続の transaction がすべて終わって closed | C-3: closed の判定の問い合わせ (`closed` の flag と transaction の `Finished`)。step 2 / 4 (forced) は触らない (slot、§8 (3)) | ✓ | yes |
| Indexed Database API 3.0 §5.3 Deleting a database | step 1–9 | queue / 前を待つ / 無ければ 0 / 他の接続への versionchange / blocked / 閉じるまで待つ | C-2-queue: `native_idb_delete_database` は `open_step` を置くだけになり、step 3 の待ちを名前ごとの先頭で、step 4 の「無ければ 0」を先頭の判定 (`database::database_version` (NEW: C-2-queue)) で持つ (D5)。C-3: 残り (step 5〜9) を足し、open と同じ段を通る | ✓ | yes |
| Indexed Database API 3.0 §5.3 Deleting a database | step 10–12 | version を取る / 削除 (失敗なら error を返す) / version を返す | C-2-queue: 削除は `PendingTask::IdbDeleteStep` (NEW: C-2-queue) として占有の順 (K1 (b)) を通り、crate の `database::delete_step` (NEW: C-2-queue) を呼ぶ (D5)。C-3: 待ちを層 1 に移す (task は同じ)。失敗は backend の error の DOMException を request の error に (D9) | ✓ | yes |
| Indexed Database API 3.0 §4.4 The IDBDatabase interface | GC の規則 | close pending でなく abort / error / versionchange の listener を持つものは GC しない。GC されたら connection は closed | C-3: `gc/keepalive.rs` の `KeepaliveClass::IdbDatabase` (NEW) の arm (D8) | ✓ | yes |
| Indexed Database API 3.0 §4.5 The IDBObjectStore interface | add or put step 6・7・11 | step 6・7 (clone の前): in-line key に key / out-of-line で generator も key も無い。step 11 (clone の後): 取り出した key が invalid (11.2) / key path から取れず generator が無い (11.4.1) / 注入できない (11.4.2)。どれも同期の DataError | C-1: crate の `ops::check_put_key_pre` (NEW、step 6・7、値を取らない) を step 10 の clone の前に、`ops::check_put_key_post` (NEW、step 11、clone 済みの値を取る) を clone の後に、呼び出しの場で呼ぶ (backend に触れない)。C-2-queue: 待っている transaction でも同期のまま (検査は動かさない)。C-2-ops: pre の呼び出しを step 8 の key の変換の前に動かし、step 11.1 の評価 (§7.1) と 11.4.2 の検査 (§7.2) を JSON の形ではなく step 10 の clone (JS の値) の上で、crate の `key_path` (D10) で行い、保存形式の guard を step 11 の判定の後に置く (D4、X15) | ✓ | yes |
| Indexed Database API 3.0 §7.1 Extract a key from a value | evaluate a key path on a value step 1–4、extract a key from a value using a key path step 1–5 | list の key path / 空の key path / String・Array の `length`・Blob・File の属性 / own の data property / undefined は failure / failure・invalid・key | C-2-ops: crate `key_path::evaluate` / `key_path::extract_key` (NEW)、trait `KeyPathValue` (NEW) に対して generic。実装は host の `value::JsCloneValue` (NEW) と crate の `key_path::JsonReader` (NEW) (D10) | ✓ | yes |
| Indexed Database API 3.0 §7.2 Inject a key into a value | check that a key could be injected into a value step 1–5 | 途中の identifier が Object / Array でない → false、own でない → true、最後の値が Object / Array か | C-2-ops: crate `key_path::could_inject` (NEW、D10)。注入そのもの (書く) は今の `inject_key_into_value` (操作の中、変えない) | ✓ | yes |
| Indexed Database API 3.0 §7.4 Convert a value to a key | convert a value to a key、convert a value to a multiEntry key | Number (NaN は invalid) / Date / String / buffer source / Array (hole は invalid、`seen`) / それ以外は invalid type。multiEntry は無効な要素を除き重複を除く | C-2-ops: crate `key_path::convert_to_key` (NEW、D10)。binary は `Unsupported`、UTF-8 に写せない String と深さの上限は `Invalid` (VM-defined、D10) | ✓ | yes |
| Indexed Database API 3.0 §4.9 The IDBCursor interface | update step 8・9 | clone の上で in-line key を取り出し、failure・invalid・effective key と不一致なら同期の DataError | C-2-ops: host の `native_cursor_update` が clone の上で `key_path::extract_key` → crate の `cursor_checks::check_cursor_update_key` (NEW)。crate の `update_current` から照合を消す (D4・D10、X19) | ✓ | yes |
| Indexed Database API 3.0 §4.9 The IDBCursor interface | continue step 2〜6 / continuePrimaryKey step 2〜17 / advance step 1・3〜6 | 同期の例外を step の順に: advance の count 0 は TypeError (step 1、transaction の検査より先) / transaction が active でない → TransactionInactiveError / source か store が削除済み → InvalidStateError / (continuePrimaryKey だけ) source が index でない → InvalidAccessError、方向が next / prev でない → InvalidAccessError / got value flag が偽 → InvalidStateError / key の変換 (例外はそのまま、invalid は DataError) / 方向に合わない key → DataError。最後に got value flag を偽にしてから §5.6 | C-2-ops: 仕様の step ごとの検査は crate の `cursor_checks` (NEW) の関数が 1 つずつ持ち、VM の状態を読む検査 (active・source の削除・got value flag) と key の変換は host (D4 R-3・D7)。`RequestOperation::throws_synchronously` を消す。host の `native_cursor_continue_primary_key` の step 3 と 4・5 の順を直す (base は 4・5 が先) | ✓ | yes |
| Indexed Database API 3.0 §4.9 The IDBCursor interface | update step 10・11、delete step 7・8 | 操作は store a record / delete records from an object store。cursor の指す record が既に無いことは検査しない (update の NOTE: 「a new record will be created」) | C-2-ops: crate の `cursor::update_current` / `delete_current` から `got_deleted` を消し、put / delete と同じ savepoint つきの操作を呼ぶ (R-1・R-2) | ✓ | yes |
| Indexed Database API 3.0 §6.4 Object store deletion operation | delete records step 1〜3 | range に入る record を消し undefined を返す (無くても成功) | C-2-ops: `cursor.delete()` の 2 回目 (R-1) | ✓ | yes |
| Indexed Database API 3.0 §6.7 Cursor iteration operation | step 9.2 / 10〜14 | record が見つからない → key を (key only flag が偽なら value も) undefined にして終わる。source が index なら object store position も undefined にする (step 9.2.2)。position は変えない / 見つかった → position・key・value を変える | C-2-ops: 範囲の終わりの扱いは変えない (今の `commit_iteration`)。反復の **失敗** はどちらの枝でもないので、cursor の観測できる値は変わらない (R-3、X24) | ✓ | no |
| Indexed Database API 3.0 §5.10 Firing an error event | step 6〜8 | inactive なら active にして dispatch / listener が投げた → 新しい AbortError で abort (8.2) / 取り消されない → request の error で abort (8.3) / 取り消された → 続き、request list が空なら commit (8.4)。transaction が finished なら 8 は何もしない | C-2-ops: `request::fire_error` から committing の枝を消す (その時の abort は配送の先頭で済んでいる — D4、X24・X25)。ほかの枝は変えない | ✓ | yes |
| Indexed Database API 3.0 §5.11 Clone a value | step 1〜6 | transaction を inactive にして HTML §2.7.6 StructuredSerializeForStorage (→ §2.7.4 StructuredSerializeInternal) と StructuredDeserialize を行い、active に戻す | C-2-ops: `value::clone_for_storage` (NEW) がこの clone だけを行い、JSON の写しは仕様の外の保存の段として別の関数に分ける (D4、X15 (viii)) | ✓ | yes |
| Indexed Database API 3.0 §2.11 Key generators | 失敗の時の現在の番号 | 操作が失敗して戻されたら、番号も操作の前に戻す | C-2-ops: crate の `put` / `add` の `resolve_key` を `with_savepoint` の中へ (R-2 と同じ規則) | ✓ | yes |
| Indexed Database API 3.0 §6.1 Object store storage operation | store a record step 5.1・5.2 (と §2.6 の index の record の定義) | index の key の取り出し (multiEntry つき)、exception・invalid・failure ならその index を飛ばす | C-2-ops: crate の `update_indexes_for_put` と `populate_index` (`createIndex` の既存の行) の `extract_index_keys` が `key_path::extract_key` を保存された JSON の上で呼ぶ (D10、X20) | ✓ | yes |
| Indexed Database API 3.0 §4.4 The IDBDatabase interface | createObjectStore step 5 | keyPath が null でなく valid key path (§2.5) でなければ SyntaxError (step 6 の ConstraintError・step 8 の InvalidAccessError より先) | C-2-ops: host `parse_create_store_options` が crate の `index::is_valid_key_path` (crate `index.rs`、`createIndex` が既に呼ぶ同じ関数) を呼ぶ (D10、X21。base は検査しない — host `database.rs` の `parse_create_store_options`)。identifier は ECMA-262 §12.7.1 IdentifierName (draft 9、R5-IMP-1 — base の `is_identifier` は ASCII の近似)。step 8 の InvalidAccessError は crate の `create_object_store` の重複の検査 (step 6) の後に動かす (draft 9、R5-MIN-1 — base は step 8 が先) | ✓ | yes |
| Indexed Database API 3.0 §2.1.1 Database connection | — | close pending の flag / execution context が破棄されたら closed | C-3: openConnections と closed の判定 (§2.0)。execution context の破棄は今の `Vm::unbind` / PR-0b の `release_document_state` が entry を消すこと (変えない) | ✓ | no |
| WHATWG HTML §8.1.7.3 Processing model | perform a microtask checkpoint step 5 | Cleanup Indexed Database transactions | C-2-queue: `idb_cleanup_transactions` の末尾で `idb_schedule` を無条件に呼ぶ (掃く相手が無くても)。checkpoint は page の callback ごとに走る (HTML §8.1.4.4 clean up after running script step 3、`VmInner::invoke_callback` — #1070) | ✓ | no |

**Breadth**: K=2 specs、M=41 entries (§3 の表の行。draft 12 で §5.6 step 5.3〜5.6、§4.9 の反復と update / delete、§6.4、§6.7、§2.11 の 6 行、draft 14 で §5.10・§5.11 の 2 行を足した、
verified 2026-12-23 via `python3 .claude/skills/elidex-plan-review/preflight.py` の total entries)。
**Split decision**: M≥20 で分割推奨 — PM 1738 の決定で 3 PR に、PM 2771 で C-2 を C-2-ops と C-2-queue に、PM 2784 で C-2-upgrade を切り出した (§5)。行ごとの PR は Touch の列の先頭。C-1 は spec の行を
1 つだけ (§5.6 の入口) 持つ振る舞いを変えない組み替え。**C-2-ops** は §5.6 step 5.3・5.4、§5.5 step 5・6.3、§5.10、§5.11、§4.5 add or put、§4.4 createObjectStore、
§4.9 の 5 つの method (continue・advance・continuePrimaryKey・update・delete)、§6.1・§6.4・§6.7、§7.1・§7.2・§7.4、§2.11 の行 (1 つの操作の結果)。
**C-2-upgrade** は §5.7 step 5・10.1〜10.6。**C-2-queue** は §2.7、§5.4、§5.5 (記録された request)、
§5.6 step 4・5.1、§5.7 の残り・§5.8、§5.1 step 1〜9 (step 1〜3 は同じ名前の順だけ)、§5.3 step 1〜3 (同じ)・step 4・step 10〜12、§4.3 の databases()、§4.4 の transaction()、HTML の行 (いつ、どの順で走るか)。
**C-3** は §2.8.2、§5.1〜§5.3 の残り (他の接続への versionchange・blocked・閉じるのを待つこと)、§2.1.1、§4.4 の GC の行。

### §3.1 User-input touch audit

- page が動かせる入力: transaction を作る数と順、scope と mode、始まる前に置く request の数と大きさ、`commit()` / `abort()` の時点、
  open / delete を呼ぶ数と順と名前、`close()` の時点、versionchange の handler で閉じるかどうか。
- **待ちを延ばす入力** (draft 14): page は request を置き続けて 1 つの transaction を長く保てる (仕様どおり)。その間に待つのは占有を取るもの — 他の transaction・
  upgrade・delete — だけで、upgrade の要らない open は進む (D5、X31)。したがって、upgrade が要らず、同じ名前の前に delete も upgrade も並んでいない open については、
  「その open が成功するまで transaction を保つ」page は止まらない。**それ以外は止まる** (E-iii): transaction を、ある database の `deleteDatabase('x')` の `success` まで保つ page (無い database の delete は待たない — D5)、upgrade の要る
  open の `success` まで保つ page、待っている delete の後ろの open を待つ page は、互いに待ち合って進まない。main では delete は呼び出しの場で走るので終わり、upgrade の要る open は
  `error` で終わる。§5.3 は delete を自分の queue と自分の database の接続だけに待たせ、§2.7.2 の additional constraints は transaction についての許可なので、別の名前の
  transaction を delete が待つことは仕様との差である。backend の接続が 1 本で書き手も 1 つであること (D1) の帰結で、受け手は slot `#11-idb-writers-wait-across-databases`
  (§8 (2))。request を置き続ける loop の間 `drain_tasks` が返らないことは main と同じで、違うのは loop を止める event が来ないこと。
- 待っている transaction に置いた request の値は記録の時点で clone 済みの文字列として保持される — 今は即座に backend に書かれて
  いたものが、接続が空くまで memory に残る。page が増やせる memory は「置いた request の値の合計」で、今の `IdbDeliver` が staged
  の結果を持つのと同じ桁 (新しい上限は置かない、§9)。connection queue の entry は名前と version だけを持つ。
- 永遠に待つ経路:
  - 層 2: 占有者は、自分の request の配送と checkpoint の auto-commit で必ず finished になる (request が残る限り配送の task が queue に
    ある)。占有者が finished にならない唯一の形は「配送の task が drain されない」ことで、これは今の `IdbDeliver` と同じ前提 (§10 U-C3)。
    transaction 以外の占有者は delete の削除の step (K1 (b)) だけで、1 つの task の中で終わる (D5 の表・D9)。予約のまま残るのは
    `IdbDeleteStep` の task が drain されない時だけで、前提は同じ。open の判定は占有も予約も取らない。
    始まる前に予約された transaction の start の task も、走れば `Started` にするか何もしない (D3 (1)) — 何もしない場合の予約は既に
    finished で解けているか、続く `IdbCommitDone` が解く。
  - 名前ごとの順 (C-2-queue): 先頭の open は `idb_schedule` の中で必ず `open_step` を抜け (判定の結果は配送か upgrade の transaction になり、どちらの後にも checkpoint が来る)、先頭の delete は、database が無ければ同じくその場で、あれば上の占有の順で抜ける。upgrade の transaction は finished に
    なる (上)。だから同じ名前の次の request は必ず先頭になる。
  - 層 1: page が開いた接続を閉じなければ、同じ名前の upgrade / delete は blocked のまま待つ — これは仕様の振る舞い (§5.1 step 10.5、
    §5.3 step 9) で、page 自身の接続だけが原因になる (他の VM の接続は待たない、§2.0)。
- 隣接する既存の面: (i) 始まる前の transaction の request が読む store の metadata (§10 U-C2 — 呼び出しの場の同期の検査に要る。
  `object_store.rs` の `add_or_put` ほか、`index.rs`、`cursor.rs`)。(ii) 同じ backend を別の VM・process が開く場合の
  `SQLITE_BUSY` (§1.3 (1a)、§8)。(iii) S5-6a B6 の他の context への送出 (`enqueue_versionchange`) — 送る step だけを C-3 が動かす。

---

## §4. 設計の決定

### D1. 直列化の単位は backend (= SQLite の接続 1 本)、規則は作成順の 1 つずつ (C-2-queue)

- 単位は `IDBDatabase` (仕様の connection) ではなく **`IdbBackend` の 1 本の SQLite 接続**。今の backend は VM ごとに 1 つで、すべての
  database と connection の transaction が同じ接続に `BEGIN` する (U14)。SQLite の接続は同時に 1 つの transaction しか持てないので、
  直列化の単位は接続そのもの。**[仕様: §2.7.2「Implementations may impose additional constraints … not required to start
  non-overlapping read/write transactions in parallel」。単位: backend の事実]**
- 規則: 占有者が無い時に、待っているものの作成順の最小を占有者にする。これで §2.7.2 の 2 つの条件は常に満たされる (始まる時点で、
  それより前に作られた transaction はすべて finished)。
- readonly どうしの並行は入れない。理由: 1 本の接続では readonly どうしも別の `BEGIN` を開けず、並べるには 1 つの `BEGIN DEFERRED`
  を複数の IDB の transaction で共有する参照数の層が要る。その層は「readonly の後に作られた readwrite」の待ちと、共有の
  `BEGIN` の commit の時点という 2 つ目の規則を足す。仕様はこの並行を許すが要求しない (§2.7.2 の NOTE「are allowed to」)。並行は
  backend の接続の形が変わる時 (接続の pool、storage の broker) に、その形と一緒に決める (§8 (2))。
  **[設計原則: One issue, one way (start の規則を 1 つに保つ)。仕様は並行を要求しない]**
- 規則の置き場: `elidex-indexeddb` の新しい module `scheduling` (NEW) の純関数 `next_occupant` (NEW)。入力は `OccupantDesc` (NEW) の列
  — 作成順 (`seq`)・種類 (transaction の mode と scope / 削除の step)・`StartStage` (D2)・finished か —
  出力は「次の占有者の index か、占有中なので無し」。K1 の数え方 (finished でない予約と占有) はこの関数の中だけにある。host は entry から記述を
  作って呼ぶだけ。§2.7.2 の条件と接続 1 本の制約を関数の中で別々に書き、後者は「backend の制約」と名指す (接続の形が変わる時の
  差し替えの点)。open の判定はこの入力に入らない (読むだけ — D5)。C-3 は削除の step の記述を `open_step` でなく `conn_queue` から作るだけで、関数と規則は変わらない。
  **[設計原則: Layering mandate (algorithm は engine-independent な crate)、Phase design is not a shortcut license]**

### D2. 待ちの状態の置き場 — 既存の entry の中、表を作らない

- `IdbTransactionState` (`vm/host/indexeddb/mod.rs`) に 2 つの field を足す (C-2-queue。作るのは `IdbTransactionState::new_active` と、
  `tests_indexeddb.rs` の `cleanup_takes_only_transactions_whose_cleanup_event_loop_is_set` の literal の 2 か所): `seq: u64` (NEW、作成順) と
  `start: elidex_indexeddb::scheduling::StartStage` (NEW: `Waiting` / `StartQueued` / `Started`)。「待ち」と「占有者」はこの 2 つと `state` を
  引く問い合わせで、VecDeque も registry も置かない。段の型は crate に置く (`next_occupant` の入力の型なので — Layering mandate)。
  connection queue の段 `ConnQueueStage` (C-3、D8) も同じ module。
- **3 つの state の軸の関係** (直交、どれも他を置き換えない。#1070 の `cleanup_pending: bool` は軸ではなく「作った task の cleanup がまだ」の印で、
  `create_transaction` が立て、checkpoint が消す — C-2-queue は読まない):
  - host の `IdbTxnState` (`mod.rs`: Active / Inactive / Committing / Finished) = 仕様の transaction の lifecycle (§2.7.1、K3)。
    script から見える状態で、start と無関係。
  - crate の `StartStage` (NEW) = backend の占有の段 (§2.7.2、K1)。backend の `IdbTransaction` (`backend_txn`) があり得るのは `Started` の間だけ。
  - crate の `TransactionState` (`elidex-indexeddb/src/transaction.rs:23`: Active / Finished / Aborted) = `BEGIN` した SQLite の transaction
    の handle の状態。`Started` になった時に作られ (`IdbTransaction::begin`)、COMMIT / ROLLBACK で Finished / Aborted になって手放される
    (`txn.rs` の `finalize_commit`・`abort_transaction`)。始まる前の transaction には存在しない。
  関係の不変条件: `backend_txn.is_some()` ⇒ `start == Started`。`state == Finished` ⇒ `backend_txn.is_none()`。逆は成り立たない — `Started` で
  `backend_txn` が `None` は「COMMIT を書いた後、`IdbCommitDone` の前」。`finalize_commit` はこれと「始まっていない」を `start` で見分ける (K2×K3)。
- `seq` は backend が出す: `IdbBackend::next_occupant_seq` (NEW) (`Cell<u64>`)。`open_step` / `conn_queue` の `queue_seq` も同じ counter から取る (比べるのは同じ種類どうしだけ)。作成順は直列化の単位 (backend) のもので、backend の
  差し替えで新しい列が始まる (K4×K7)。`VmInner` に待ちの表は足さない。足すのは目印 1 つだけ: `idb_conn_queue_bound: usize`
  (`conn_queue` を持つ entry の数の上限。0 なら無い。正は entry のまま。C-2-queue では真偽値 `idb_may_have_open_steps` — §5.4「実装の形」(6))。無いと checkpoint ごとに request の表を全部見るので、n 件の配送が n² になる
  (測定、release: put 1 万件の配送が 14 ms → 125 ms)。
  残る限界 (未測定): 待っている open / delete がある間は表を全部見る。また checkpoint ごとに、終わって GC を待つ transaction の entry も歩く
  (`idb_cleanup_transactions` と `reserve_backend`。前者は main にもある)。
- connection queue の状態は `IdbRequestState` (`mod.rs:113-131`。`IDBOpenDBRequest` もこの entry) の `conn_queue: Option<IdbConnQueueEntry>`
  (NEW、C-3) に置く (§4 D8)。C-2-queue は同じ場所に、その一部 (名前ごとの順と delete の占有) だけを持つ `open_step: Option<OpenStepEntry>` (NEW、D5) を置く。
  delete の占有の順 `seq` は別の field にせず、段 `AwaitingBackend { seq }` の中身にする (その段の間だけ意味を持つ)。
- **Side-store→component 判定ルールの当てはめ**: `idb_transaction_states` と `idb_request_states` は wrapper 自身の `ObjectId` を key にし、
  `Entity` を参照しない表。CLAUDE.md の文面 (「entity を参照しない `ObjectId` / 名前が key の表は本ルールの対象外で、本項を clear の理由に
  引かない (寿命は仕様と同じ taxonomy の class が決める)」) により判定ルールの対象外で、寿命は PR-0 plan §4 D2 の class (wrapper 自身の
  `ObjectId` が key の side-store、文書の寿命) に従う。足す field はこの entry の一部なので、class は変わらない。`seq` の counter は
  backend (per-origin の storage 資源、単一の entity の事実でない) に置く — 例外 (b) と同じ種類の場所。
  **[設計原則: ECS-native first (Side-store→component 判定ルール)]**
- 単一の writer: 待ちを読み書きするのは VM の thread だけ (`IdbBackend` は `Rc`、`!Send`)。lock を足さない。**[設計原則: Concurrency by
  ownership and phases]**

ECS-native check: OO の「scheduler object が待ち行列を持ち、終わった transaction・閉じた connection が scheduler に通知して次を起こす」
(observer + registry) を、「各 entry が自分の作成順と段を持ち、決まった phase (作成の直後と checkpoint の末尾) で問い合わせが次を選ぶ」
(marker + query、phase で読む) に置き換えている。通知の経路が無いので、finished になる 5 つの経路 (K1×K6) にも、接続が閉じる経路
(`close()`、prune、unbind) にも hook を足さない。

### D3. start の phase と task (C-2-queue)

- `VmInner::idb_schedule` (NEW、`vm/host/indexeddb/schedule.rs` (NEW: C-2-queue)) は 2 段で、どちらも「事実を集める → crate の関数が選ぶ → 返った段を書き、task を
  queue する」だけ:
  1. **名前ごとの先頭** (C-2-queue の `open_step`。C-3 が層 1 に置き換える): `open_step` が `Some` の request から `OpenStepDesc` の列を、
     `idb_transaction_states` から finished でない upgrade の transaction の名前の集合を作り、`scheduling::open_step_heads` を呼ぶ。返るのは先頭の列
     (`queue_seq` の順) で、`factory::decide_open_head` (NEW: C-2-queue) が 1 つずつ **その場で判定する** (D5): open は結果か upgrade の transaction になり、delete は、database が無ければ結果に、
     あれば `seq` を取って段 `AwaitingBackend { seq }` になる。
  2. **次の占有者** (層 2): `idb_transaction_states` と、段が `AwaitingBackend` / `StepQueued` の delete から `OccupantDesc` の列を作り、`scheduling::next_occupant` を
     呼ぶ。transaction が返れば `StartQueued` にして `PendingTask::IdbStartTransaction { txn_id }` (NEW) を、delete が返れば段 `StepQueued` にして
     `PendingTask::IdbDeleteStep { request_id }` (NEW: C-2-queue) を queue する。1 で作った upgrade の transaction は同じ呼び出しの 2 で選ばれ得る。
  C-3 は 1 を層 1 の全部 (§2.0、D8) に置き換え、2 は変えない。
  **再入と GC** (draft 15、E-i): `idb_schedule` の中で script は走らない (判定は読みと wrapper の割り当てだけで、event は task) ので、自分の中から呼ばれ直すことは無い。呼ばれる phase は 2 つで、
  作成の直後は native の呼び出しの中 (収集は止まっている)、checkpoint の末尾は収集が動く。後者のため: (a) 表を回すのは記述の列を作る時だけで、id と記述を先に `Vec` に取り、表の借用を終えてから
  1 件ずつ動く — 判定が `idb_request_states` / `idb_transaction_states` / `idb_database_states` に entry を足し、割り当てが収集 (prune) を起こしても、回している最中の表は無い。(b) まだ判定していない
  先頭の request は `open_step` が `Some` なので root の arm が保ち、判定中の request と wrapper は `decide_open_head` の stack scope が保つ (D5)。(c) 1 回の呼び出しで 1 回だけ通る (loop しない):
  判定した request は `IdbDeliver`・upgrade の transaction・占有を待つ段のどれかを必ず残し、その task の後の checkpoint が同じ名前の次の request を見る。
  呼ぶのは §2.0 の 2 種類の場所だけ: (1) 作成の直後 (`native_db_transaction`・`native_idb_open`・`native_idb_delete_database`)、(2)
  `idb_cleanup_transactions` の末尾 (掃いた数に依らず毎回。早い return を置かない — PM 2057)。
  **[仕様: §2.7.1 step 2「queue a database task to start」。HTML §8.1.7.3 perform a microtask checkpoint step 5 の seam]**
- **`Vm::unbind` と差し替えは「進める場所」ではない**: そこで走る待っている削除 (D6) は、次の占有者を選んで起こすのではなく、消える前の entry を最後に 1 回だけ
  片付ける。`idb_schedule` は呼ばない。
- 進める場所を checkpoint の末尾にする理由: finished になる経路は 5 つあり (`dispatch_commit_done`、`abort_transaction`、GC の prune
  — `gc/prune.rs` の `VmInner::prune_side_stores`、`Vm::unbind`、backend の
  差し替え)、そのうち 3 つは IDB の外の file (`gc/prune.rs`、`lifecycle.rs`、`vm_api.rs`) にある。経路ごとに「次を起こす」呼び出しを足すと、
  PR-0b が動かす場所に触る。checkpoint の末尾は全経路の後に必ず来る 1 点 (K1×K6)。仕様は start を「条件が満たせる時」に queue するとだけ言い、その時点の
  遅れ (同じ task の checkpoint まで) は観測できない — start そのものは event を持たず、request の結果は task で届く。
  **[設計原則: Concurrency by ownership and phases (phase の所有)、One issue, one way (起こす場所を 1 つに)]**
- `txn::dispatch_start_transaction` (NEW、`vm/host/indexeddb/txn.rs`): (1) 何もしない場合: entry が無い・`Finished` (K1 の予約は
  finished で既に解けている)・**`Committing` で `request_list` が空** (draft 5、r2 の R2-MIN-4)。最後のものは、占有者の無い時に作った空の
  transaction で起きる: 作成の直後の `idb_schedule` が start の task を queue し、同じ task の checkpoint の auto-commit が `backend_txn`
  の無いまま `finalize_commit` して `IdbCommitDone` を queue する (K2×K3) — その後に走る start の task が `BEGIN` すると、COMMIT だけの
  transaction と 2 つ目の `IdbCommitDone` が生まれる (`dispatch_commit_done` の guard で観測はされないが、backend に要らない `BEGIN`/COMMIT が出る)。
  `Committing` で list が空なら commit は既に start を待たずに済んでいる (§5.4 step 2.1) ので、start の task は finished と同じく何もしない
  (予約は続く `IdbCommitDone` が `Finished` にする時点で解ける — K1)。**[仕様: §5.4 step 2.1。設計原則: One issue, one way (commit の
  経路は 1 つ)]** (2) 普通の transaction: crate の `IdbTransaction::begin` (今のもの) で `BEGIN`。upgrade の transaction (`upgrade_handle` を持つ entry — C-2-queue から):
  crate の `database::begin_upgrade` (NEW、作成 → `BEGIN` → version の書き込みの列を 1 つの関数で)。(3) 失敗の経路: どちらの失敗も
  `abort_transaction` (error は backend の error の DOMException)。`begin_upgrade` の失敗は crate が段ごとに返す — 作成の失敗 (何も書いていない)、`BEGIN` の失敗
  (作成は version 0 で残る — §5.1 step 6 は作成を upgrade の外に置く)、version の書き込みの失敗 (crate が同じ関数の中で ROLLBACK してから返す)。upgrade の
  transaction の entry は判定の時に作ってある (D5) ので、host はどの段の失敗でもその transaction を abort し、今の `dispatch_abort_done` が open の request に
  `error` を配送する (upgradeneeded は出さない。transaction の `abort` event は出るが、script はまだその transaction に届いていないので観測されない)。
  (4) `Started` にする。(5) upgrade
  なら `enqueue_versionchange` (C-2-queue の間だけ。C-3 で §5.1 step 10.2 に動く) と `IdbUpgrade { txn_id }` の queue (D5)。そうでなければ `request_list` の順に、各 request の `pending_op` を **取り出して** (`take()`、`None` に
  なる) D4 の `request::run_recorded` (NEW) で実行し、結果を staged にして `IdbDeliver` を queue する
  (marshalling と dispatch)。transaction は inactive か committing でよい (`require_active` は置いた時に済んでいる)。`pending_op` が `None` の
  request (started の後に置かれ、その場で実行済み) は飛ばす。(6) `Committing` で list に request があれば、ここでは commit しない —
  最後の配送の後の `run_post_dispatch` が `finalize_commit` する (§5.4 step 2.1。list が空の `Committing` は (1) で返っているので、start の
  task が自分で `finalize_commit` を呼ぶ枝は無い — draft 11 までの (6) を消した)。(7) 始まる前の `abort()` (`abort_transaction` の `backend_txn` が `None` の枝): 記録された
  request ごとに `pending_op` を取り出して捨て、新しい AbortError を staged にして `IdbDeliver` を queue する (§5.5 step 6。base の `abort_transaction` は
  「配送は既に queue 済み」を前提にするので、`pending_op` が `Some` だった request だけ queue を足す)。(3) の `BEGIN` の
  失敗も同じ `abort_transaction` を通るので同じ。どの経路の後も `pending_op` が `Some` の request は残らない (K4×K7 の不変条件)。
- start の task は bind の内側の task の phase で走る (`drain_tasks`、`pending_tasks.rs`)。GC の root は既存の `IdbCommitDone` /
  `IdbAbortDone` と同じ arm に足す (`gc/roots.rs`、`IdbStartTransaction` と `IdbDeleteStep` で各 1 行)。
- **start の task が保つもの** (draft 14、D-iv): task は取り出された後なので、task の root の arm はもう効かない。`dispatch_start_transaction` 自身は transaction を
  `Finished` にしない限り (j.2b) の root に頼れる。失敗して `abort_transaction` を呼ぶ時の root は `abort_transaction` の中 (D4 — 呼び手に依らず効く)。X34 (ii) が固定する。
- **値の変換の root は conv-root の PR が持つ** (§5.1 — C-2-queue の前提): start の task は結果を JS の値に変える関数を task の phase で呼ぶ。C-2-queue が保つのは、自分の
  足すもの — 記録された request と、待ちの `openCursor` の cursor — が start の task の途中の収集で消えないこと (transaction は finished まで root、list の request は
  そこから trace される — K2×K4・K4)。X27 が固定する。

### D4. request の記録と実行 — 操作を所有データにする (C-1 が形を作り、C-2-ops が操作の結果を仕様に合わせ、C-2-queue が記録を足す)

- 今の request の native は、呼び出しの場で backend を呼び (`elidex_indexeddb::ops::*`)、結果を `DeferredOutcome` にして
  `request::async_execute` (`request.rs:64`) に渡す (`object_store.rs` の 9 か所 `:325`〜`:652`、`index.rs:449`、`cursor.rs:94`、
  cursor の反復 `cursor.rs:394` / `:633` / `:667`。verified 2026-12-12 via `git grep -n 'async_execute(' -- crates/script/elidex-js/src`:
  object_store.rs lines 325/380/417/483/514/543/567/592/652 (9)、index.rs 449 (1)、cursor.rs 94/394/633/667 (4)、factory.rs
  140/199/211/261/271 (5)、定義 request.rs 64)。
- C-1 の後: 同期の検査 (brand check、active、writable、key の変換、値の clone、store の metadata の読み — 例外を投げるもの) は今のまま
  呼び出しの場に残し、backend に触れる部分を `elidex_indexeddb::RequestOperation` (NEW) (put / add / get / getKey / getAll / getAllKeys /
  delete / clear / count / index の読み / cursor を開く / cursor の反復 (continue・advance・continuePrimaryKey) / cursor の update・delete、
  の所有データ) にする。実行は `RequestOperation::execute` (NEW: `&IdbBackend` と、cursor の variant だけ `&mut cursor::IdbCursorState`
  を取り、所有の結果を返す)、host は結果を `DeferredOutcome` に変える関数 (NEW) を 1 つ持つ。metadata の読みを呼び出しの場に残すのは、
  それが同期の例外 (DataError 等) の判定に使われるから (§10 U-C2 の答え)。**[仕様: 各 method の同期の step (例外は呼び出しの場)]**
- **同期の DataError は backend の外で判定する** (draft 4): 今の put / add は検査の一部 (in-line key に key、generator も key も無い —
  `object_store.rs:288-301`、host にある) を呼び出しの場で、残り (key path から key が取れない時の DataError — `resolve_key`、
  `elidex-indexeddb/src/ops.rs:57-107` の `:104-106`) を backend の操作の中で判定し、後者も同期に投げている (`object_store.rs:320-322` の
  `Err(DataError)` → throw)。操作を記録すると後者が配送の時点に動き、待っている transaction では非同期になる (仕様に対する欠陥)。
  そこで検査を backend に触れない crate の **2 つ** の関数にし、仕様の順 (step 6・7 → step 8 の key の変換 → step 10 の clone →
  step 11) のとおり clone の前と後で呼び出しの場で呼ぶ (draft 5、r2 の R2-IMP-2):
  - `ops::check_put_key_pre` (NEW: step 6・7。store の key path と generator の有無 (呼び出しの場で読んだ metadata) と key が与えられたか
    だけを取り、値を取らない)。step 10 の clone より前に呼ぶ — 失敗する put で値の `toJSON` / getter (clone の観測できる副作用) を走らせ
    ない。host の `:288-301` の 2 つの検査がここに移る。
  - `ops::check_put_key_post` (NEW: step 11。key path の評価の結果と generator の有無と注入の可否を取る — 11.2 取り出した key が invalid、
    11.4.1 取れず generator が無い、11.4.2 注入できない)。clone の後、clone の後の `require_active` の検査し直し (base の
    `add_or_put` の 2 回目 — clone の getter が transaction を abort し得るため) の **後** に、`async_execute` の前に呼ぶ (r3 の MIN-b。base と
    同じ順で、clone の getter が abort した時は TransactionInactiveError が DataError より先)。**[VM-defined: 検査し直しは仕様の step には
    無い base の防御で、順は base のまま]**
  **C-1 の呼び出し点と中身は base と同じ** (振る舞いを変えない): pre は base と同じく step 8 の key の変換 (`object_store.rs:275-278`) の
  後・clone の前 (`:288-301` の位置)、post は base の `resolve_key` が同期に投げていた枝 (11.4.1 — `ops.rs:104-106`) だけで、入力は base と
  同じ JSON の形 (`extract_key_from_value` の評価)。base には仕様に対する欠陥が 3 つあり、**C-2-ops が直す** (期待値が変わるので §5.3.1 の
  DoD (2) の add or put の群に入る): (a) pre が step 8 の変換の後にある — 仕様は step 6・7 が先で、in-line key の store に getter が throw
  する配列の key を渡すと仕様は step 6 の DataError、base は getter を走らせてその値を投げる。C-2-ops で pre を step 8 の前に動かす。
  (b) 11.2 — base の `extract_key_from_value` は `Option` を返し invalid と failure を区別せず、しかも step 10 の clone ではなく、clone を
  JSON にした文字列 (`value_to_json` の出力) の上で評価する。(c) 11.4.2 — base は注入の失敗を backend の `Internal` error として request で
  非同期に返す (`ops.rs:97-99` → `object_store.rs:323`)。
- **C-2-ops の step 11 は clone (JS の値) の上で評価する** (draft 6、r3 の MIN-a。draft 7 で評価の置き場を crate に — D10): host の clone は
  既に 2 段で、`value_to_json` (`vm/host/indexeddb/value.rs`) は先に structured clone で JS の値の clone を作り (
  `structured_clone::clone_value`)、保存形式の guard (`reject_non_json_storable`) を通してから、その clone を stack scope で root して JSON に
  する。C-2-ops はこの関数を「clone を作る」(`value::clone_for_storage` (NEW)) と「guard を通して clone を JSON にする」
  (`value::clone_to_json` (NEW)) に分け、clone を作った時点から JSON にし終えるまで stack scope で root する。間の順 (draft 7、R4-MIN-2):
  1. clone (step 10。user の getter が走るのはここだけ) → 2. `require_active` の検査し直し (C-2-ops では続けて C-1 の
  metadata の読み直し — C-2-queue が消す、下) →
  3. step 11.1 の評価 (§7.1 extract a key from a value using a key path) と 11.4.2 の検査 (§7.2 check that a key could be injected into a
  value) を crate の `key_path::extract_key` / `key_path::could_inject` (NEW — D10) で、host の trait の実装 `value::JsCloneValue` (NEW) を
  通して clone の上で行い、`check_put_key_post` が DataError か key かを決める → 4. 保存形式の guard (`reject_non_json_storable`、
  DataCloneError) → 5. JSON にする。
  **5 は script を走らせない写しにする** (draft 12): 今の `natives_json::stringify_to_string` は clone の上でも継承した `toJSON` と、primitive
  wrapper の `valueOf` / `toString` を呼ぶ (C-1 の pin `x15_ii_control_the_hook_runs_for_a_put_that_passes_the_checks` が記録)。5 が 2 の後に来る
  C-2-ops の並びでは、その script が transaction を abort した後に書き込みが続いてしまう。C-2-ops は `natives_json/stringify.rs` の serializer に
  「data graph」の mode (NEW: own の data property・配列の own の要素・wrapper の内部 slot だけを読む。今の `reject_date: bool` を mode の
  enum に広げる) を足し、`clone_to_json` がそれを使う。保存される値から継承した hook の影響が消えるのは仕様への適合。
  **[仕様: Indexed Database API 3.0 §5.11 Clone a value step 3 → HTML §2.7.6 StructuredSerializeForStorage → HTML §2.7.4 StructuredSerializeInternal — どの step にも `toJSON` は無い]**
  3 の検査には、仕様の step に無い保存形式の 1 つを足す: generator の key を書く先が JSON の形で Object にならない値 (key path の終わりや
  途中の Array、primitive wrapper の中やその下) は、`key_path::storage_can_inject` が偽になり、`CheckedPutKey::into_record` が `None` を返して
  呼び出しの場の DataCloneError になる。§7.2 の検査 (step 11.4.2) は仕様のまま。値に無い segment は素の Object を作るので保存できる。順は仕様の
  step の例外と clone の例外が先。**[VM-defined: 保存形式 (JSON) の制限で、仕様に対する欠陥 — `#11-idb-structured-clone-storage`]**
  4 と 5 は同じ clone を 2 回辿る。合わせない理由: 4 の guard は JSON の保存形式だけの制限で、`#11-idb-structured-clone-storage` が形式を替える時に丸ごと消える。serializer に
  入れると IndexedDB の制限が `natives_json` に残る。どちらも script を走らせないので、2 回辿ることは観測されない。
  結果は crate の型 `key_path::KeyPathEval` (NEW: `Failure` / `Invalid` / `Unsupported` / `Key(IdbKey)` — `Unsupported` は D10) と注入の
  可否 `bool` で、11.2 (invalid) と 11.4.2 (注入できない) も 11.4.1 と同じく同期の DataError (欠陥 (b)(c) の修正)。
  guard を step 11 の後に置く理由: 仕様では step 11 の DataError が先で、guard の DataCloneError は仕様の step に無い保存形式の制限
  (`#11-idb-structured-clone-storage`) — step 11 の決定より先に出すと `{id: {}, x: NaN}` が仕様の 11.2 の DataError ではなく
  DataCloneError になる (X15 (v))。guard も評価も user の code を走らせない (clone は accessor を持たず、guard は clone の data だけを辿る —
  `value.rs:238-240` の doc) ので、動かしても他の観測は変わらない。例外: getter が transaction を abort し、かつ値が guard に当たる場合、
  base は DataCloneError (guard は `value_to_json` の中で検査し直しの前)、C-2-ops は TransactionInactiveError (検査し直しが先)。
  **[VM-defined: 検査し直しも guard も仕様の step に無い。順は「仕様の step の throw (11) を VM の保存形式の制限より先に」]**
  保存形式 (JSON の TEXT) は変えない — JSON にするのは今と同じ clone で、変わるのは key path を読む相手だけ。取り出した key は
  `RequestOperation` の所有データ (`IdbKey`) として操作に渡し、`resolve_key` の JSON の上の取り出し (`ops.rs:83`) は消える。`resolve_key`
  に残るのは backend に触れる key の生成・counter の更新・生成した key の注入 (§6.1 store a record step 1.1.3、`inject_key_into_value` —
  §7.2 の注入そのもので、書く algorithm なので D10 の読みの trait の外) だけで、操作の中で走る。評価は clone の own の data property だけを
  読み (§7.1 の `HasOwnProperty` と `Get` — clone は accessor を持たない)、user の code を走らせない。DataError を投げる判定 (crate の
  `check_put_key_post`) は上の 3 で、検査し直しの後。**[仕様: Indexed Database API 3.0 §4.5 add or put step 10 (clone は ECMAScript の
  値)・step 11 (その clone で取り出す)、§7.1、§7.2、§7.4。step 10 の NOTE「implementations can optimize this if the difference in behavior
  is not observable」は JSON の形では成り立たない (下の例)。設計原則: Layering mandate (algorithm は crate、JS の値の読みは host の
  marshalling — D10)]**
  - JSON の形と clone で結果が変わる値 (C-2-ops で直るもの、X15 (vi)): primitive wrapper (`{id: new Number(5)}` — clone は wrapper のまま
    (`structured_clone.rs:137` の `NumberWrapper`) で §7.4 では invalid → 11.2 の DataError。JSON は 5 に開くので base は key 5)、String と
    Array の `length` (key path `s.length` に `{s: 'abc'}` — §7.1 は 3。base の JSON の `resolve_path` (`elidex-indexeddb/src/util.rs:6`) は
    string の `length` を引けず failure)。String / Array の `length` と空の key path は D10 の後は JSON の上でも仕様どおりになる
    (index の key — X20) ので、clone でしか直らないのは primitive wrapper。
  - r3 が挙げた 3 つの値 (X15 (v)) は guard を step 11 の後に動かした後 (draft 7): `{id: undefined}` は §7.1 で failure (「If value is
    undefined, return failure」) — generator の無い store では 11.4.1 の **DataError** (仕様どおり、guard より先。base は DataCloneError)、
    generator のある store では §7.2 の検査が真で step 11 を通り、guard が入れ子の `undefined` (`value.rs:266`) を DataCloneError にする
    (仕様は generator の key を注入して成功)。`{id: new Date(0)}` は §7.4 で valid な Date の key (`IdbKey::Date`) で step 11 を通り、guard が
    Date (reject の arm) を DataCloneError にする (仕様は成功)。`{id: new Uint8Array([1])}` は §7.4 で binary の key だが crate の `IdbKey` に
    binary が無いので `Unsupported` (D10) — step 11 は DataError を出さず (仕様では valid)、guard が typed array を DataCloneError にする
    (key path が binary を指す値は binary を含むので guard は必ず投げる。guard を通っても `CheckedPutKey::into_record` が `None` を返すので、
    保存できない key は書かれない)。DataCloneError が残る 3 つは
    仕様に対する既存の欠陥で、受け手は `#11-idb-structured-clone-storage` (保存形式 — `value.rs:17` ほか) と、Date と binary を key に使う
    ことについて `#11-idb-binary-key` (`value.rs:9-17` の doc が引く既存の slot)。C は guard の中身を変えず、位置だけを動かす。
  - clone の上の検査と JSON の上の注入の食い違い: 注入 (§6.1 step 1.1.3) は backend が JSON の上で行う。guard を通る値で、clone では
    Object だが JSON では Object でないもの (primitive wrapper) を key path の途中に持つ値 (`{a: new Number(1)}` に key path `a.b`) と、
    注入先が Array の値 (`[1, 2]` に `id`) は、§7.2 の検査は真になるので、上の保存形式の検査が呼び出しの場で DataCloneError にする。原因は
    保存形式で、受け手は `#11-idb-structured-clone-storage`。
  - **同じ algorithm を使う兄弟** (draft 7、PM 1756 — draft 6 の「JSON の形の評価が残る兄弟」と §7 Q4 は解消): `IDBCursor.update` の
    in-line key の照合 (§4.9 update step 9) は add or put と同じ並びで clone の上で行う — 1. clone (step 8) → 2. 検査し直し → 3.
    `key_path::extract_key` と crate の `cursor_checks::check_cursor_update_key` (NEW: `KeyPathEval` と cursor の effective key を取り、failure・invalid・
    不一致のどれも DataError — step 9.2。`Unsupported` は不一致として DataError — 下) → 4. guard → 5. JSON。base の照合 (crate `cursor.rs:347`、`update_current` の中) は failure と
    invalid を **黙って通し** (照合を飛ばして書く)、不一致だけを DataError にする (host `cursor.rs:617` が呼び出しの場で操作を走らせ、
    `:626` の arm で同期に投げる)。C-2-ops の後は 3 つとも呼び出しの場の同期の DataError で、`update_current` から照合は消える (X19)。
    `Unsupported` (binary) は step 9.2 の不一致として DataError にする (draft 8、r5a IMP-2): kpk は binary の key で、effective key は crate の
    `IdbKey` (binary の variant が無い) なので等しくなり得ない — 仕様でも kpk ≠ effective key で DataError (§4.9 update step 9.2「If kpk is
    failure, invalid, or not equal to this's effective key, throw a "DataError"」、verified 2026-12-12 via `body IndexedDB-3 dom-idbcursor-update`)。
    add or put step 11 の扱い (DataError にせず guard が DataCloneError) は変えない。store a record step 5.1 の
    index の key (put の時 `index.rs:331` の `update_indexes_for_put` と、`createIndex` の `populate_index` `:511` → `extract_index_keys`
    `:490`) は操作の中で、保存された JSON の上で同じ `key_path::extract_key` を `multiEntry` つきで呼ぶ (crate の JSON の実装 — D10)。
    clone の上でなく JSON の上なのは、`createIndex` の既存の行には clone が無く (保存形式しかない)、put の時の index の key は生成した key の
    注入の後の値から取る (操作の中 — `ops.rs:96-99`) から。algorithm は 1 つで、違うのは読む相手 (保存形式) だけ — 結果が違う値は
    primitive wrapper (保存形式で primitive) だけで、受け手は `#11-idb-structured-clone-storage`。
- **3 つの修正を C-2-ops に置く理由** (PM 1752、12-12。PR は PM 2771): 3 つの add or put の仕様の修正は C-2-ops に入れる — C-2-ops が既に
  書き直す同じ検査の列 (pre・post) の上の修正で、新しい crate も、新しい user の群も、新しい不変条件の軸も足さない。
  **[仕様: Indexed Database API 3.0 §4.5 add or put step 6・7 (clone の前)・step 8・step 10・step 11 (clone の後)、どれも同期の throw。
  設計原則: Layering mandate]**
- `request::async_execute` は操作を受け取る 1 つの入口になる。C-1: 常にその場で実行して今と同じく staged + `IdbDeliver` (すべての
  transaction が作成の場で started なので)。C-2-queue: 所属の transaction が `Started` ならその場で実行、そうでなければ request の state に操作を
  記録する (`IdbRequestState` に `pending_op` (NEW))。
- **C-2-queue の `async_execute` の形** (draft 12。C-1 の着地した形は「`require_active` → 実行 → staged → `request_list` に足して `IdbDeliver` を
  queue」の 1 本): 入口は active の検査と `request_list` への追加 (§5.6 step 2・4) を行い、`Started` なら `request::run_recorded` (NEW: 操作を
  実行して結果を staged にし `IdbDeliver` を queue する。active を見ず、list に足さない) を続けて呼び、そうでなければ記録だけをする。始まっているかは crate の `StartStage::has_begun` (NEW) が答える (D7)。start の
  task は同じ `run_recorded` を呼ぶ。操作は所有で受け取る (今は `&RequestOperation`)。
  - `pending_op` の型は `Option<RequestOperation>`。C-1 が足した「clone の後に metadata を読み直し、失敗を `request::failed_request` で配送する」
    枝は C-2-queue で消す: clone の中の script が metadata を変える経路は「その場で削除する `deleteDatabase`」だけだった (clone の間 transaction は
    inactive なので、store の削除は TransactionInactiveError)。delete が占有の順に入れば (D5) clone の間に metadata は変わらない。**C-2-ops では残す**:
    その時点では delete がまだ呼び出しの場で走り、clone の own の getter から呼べる。
  - 待っている transaction の `openCursor` は、記録の時に `deferred = CursorIteration { cursor_id }` を置く (C-1 の着地した形は実行の後に置く)。
    task を queue しないので配送はされず、trace の辺と start の task の引き手になる。
  - 不変条件: `pending_op` が `Some` ⇒ request は Pending で、その `IdbDeliver` は queue に無い。
  **[仕様: §5.6 step 2・4・5。設計原則: One issue, one way (実行の入口は `run_recorded` の 1 つ)]**
- **失敗した操作の扱い** (C-2-ops。draft 12、C-1 の review から受け取った R-1〜R-3、PM 1994・2161 補正):
  - **R-1 (削除済みの record の cursor)**: `cursor.update()` は成功し、effective key で **新しい record を作る**。2 回目の `cursor.delete()` は
    成功し、result は undefined。crate の `got_deleted` と、それを見る InvalidStateError を消す。
    **[仕様: §4.9 update step 1〜11 (record の有無の検査は無い) と NOTE「a new record will be created」、§6.1 store a record。§4.9 delete
    step 7・8、§6.4 delete records step 1〜3]**
  - **R-2 (失敗した操作が変更を残さない)**: `cursor.update()` / `cursor.delete()` を put / delete と同じ savepoint つきの操作にする。期待値:
    unique index に当たる `update()` の `error` を `preventDefault()` すると、record も index も元の値で、transaction は complete する。同じ規則で
    key generator の番号も戻す — `put` / `add` の `resolve_key` (番号の更新) を savepoint の中に移す。期待値: key 1 を入れた後の失敗した `add` を
    `preventDefault()` し、次の `add` の key は 2。
    **[仕様: §5.6 step 5.4「revert all changes made by operation」、§2.11 (操作が戻されたら現在の番号も戻す)]**
  - **R-3 (反復の失敗)**: 呼び出しの場で投げるのは仕様の step の例外だけにする。全部を step の順に並べる (draft 14):
    - `advance`: 1 (count 0 は TypeError) → 3 (active) → 4 (source の削除) → 5 (got value flag)。
    - `continue`: 2 (active) → 3 (source の削除) → 4 (got value flag) → 5.1・5.2 (key の変換) → 検査し直し → 5.4・5.5 (方向と key)。
    - `continuePrimaryKey`: 2 (active) → 3 (source の削除) → 4・5 (source と方向、InvalidAccessError) → 6 (got value flag) → 7・8・10・11 (2 つの key の変換) →
      検査し直し → 13〜16 (方向と key の比較)。
    - **検査し直し** (draft 15、E-v): 変換は page の getter を走らせ得て、その中で `cursor.continue()` や `abort()` が呼べる。変換の後、`cursor_checks` の前に、active・source の削除・got value flag を
      もう一度見る (base の `refire` の `require_iterable` の位置を前に動かす)。無いと位置が 2 回動いて record を 1 つ飛ばし、`cursor_checks` の後に置くと、動いた後の位置と比べてしまう。
      `advance` は count の変換が最初の検査より前なので要らない。仕様の step には無い **[VM-defined]** (add or put の検査し直しと同じ種類)。X36。
    **持ち主は step ごとに 1 つ** (D-i): 仕様の値だけで決まる検査は crate の module `cursor_checks` (NEW) の関数で、host が上の順に呼び、間に key を変換する —
    `advance_count_is_valid(count) -> bool` (NEW: advance step 1。`BackendError` に TypeError は無いので `bool` を返し、host が TypeError を投げる)、
    `check_continue_key` (NEW: continue step 5.4・5.5)、`check_continue_primary_key_source` (NEW: continuePrimaryKey step 4・5)、`check_continue_primary_key` (NEW:
    step 13〜16)。後の 2 つが別の関数なのは、間に step 6〜12 があるため。active・source の削除・got value flag は VM の状態で、key の変換は JS の値を読むので host に残る。
    同じ検査の写しは消す: crate の `cursor::advance` / `continue_cursor` / `continue_primary_key` の中のものと、host の `native_cursor_advance` /
    `native_cursor_continue_primary_key` のもの。操作の側に残してよいのは同じ関数を呼ぶ `debug_assert!` だけ。写しが残ると、R-3 の後は同じ誤った key が片方で投げられ、
    もう片方で `error` event になる。実行の
    失敗はすべて request の `error` event で届ける。`RequestOperation::throws_synchronously` は消える。期待値 (transaction が active / inactive):
    `error` が cursor の request に届き、`request.error` は backend の error、取り消さなければ transaction はその error で abort する。取り消せば
    transaction は続き、got value flag は偽のまま (continue step 6 が実行の前に偽にする) なので次の `continue()` は InvalidStateError、
    `cursor.key` は変わらない (失敗は §6.7 step 9.2 の「見つからなかった」ではない)。
    **[仕様: §4.9 continue step 2〜11・advance step 1〜11・continuePrimaryKey step 2〜22、§5.6 step 5.4・5.6.3、§5.10 step 8.3 (取り消されなければ abort)、§6.7。設計原則: Layering
    mandate、One issue, one way (1 つの検査に 1 つの持ち主)。どの DOMException に
    写すかは `backend_error_to_dom_exception` — VM-defined]**
  - **commit の途中の失敗は別の場合** (PM 2161 補正)。transaction が committing の時に操作が失敗したら、`error` を取り消せるかどうかに依らず
    transaction は **その error で abort** する。`request.error` は **AbortError** (§5.5 step 6.3 の新しい AbortError)、`tx.error` は元の error、event は
    `error` (request ごと) → `abort` で、`complete` は来ない。base は元の error で `error` を出し、その後で abort する (event の順は同じで、
    `request.error` の値が違う — 仕様に対する欠陥)。実装は 1 か所: `dispatch_idb_deliver` の先頭で、staged が `Error` かつ transaction が
    `Committing` なら `abort_transaction(その error)` を先に呼ぶ (request はまだ list にあるので AbortError に置き換わる) — その後いつもの配送を
    続ける。`fire_error` の committing の枝は消える。`dispatch_idb_deliver` の root (request と transaction の stack scope) は、この枝より前 — 関数の先頭 — に動かす (下の「root」)。C-2-ops の時点では操作は
    置かれた時に実行され、C-2-queue の後は start の task でも実行されるが、どちらの結果も同じ配送の枝を通るので、C-2-queue はここを変えない。
    **[仕様: §5.6 step 5.3「If result is an error and transaction's state is committing, then run abort a transaction … and terminate」、§5.5
    step 5・6・7。committing かどうかを **配送の時点** で見ることは VM-defined — 仕様は操作の終わりの時点で、並行に走るので script からは
    `commit()` との前後が決まらない。仕様が許す結果はこれだけではない (X25 に書く)]**
  - **`abort_transaction` の root** (draft 14、D-iv): base の `abort_transaction` は `Finished` を先に書き ((j.2b) の root が外れる)、list を local に取り出す。step 6.3 の新しい
    AbortError を作ると、その後に割り当てが入る。C-2-ops は関数の中に stack scope を 1 つ置き、**`Finished` を書く前** に transaction・その upgrade の open request・渡された
    `error`・list の全部の request を積み、`IdbAbortDone` を queue するまで保つ。関数の中なので、どの呼び手 (`abort()`、committing の配送、`BEGIN` の失敗、`fire_error`) にも効く。作った
    AbortError は、次の割り当ての前に request の `error` / `deferred` に入る (そこから trace される)。
  - **配送の root**: `dispatch_idb_deliver` の既存の stack scope (request と transaction) を関数の先頭に移す — committing の枝と `deferred` の取り出しより前。
    **[設計原則: ECS-native first (entry の trace と stack scope だけで、新しい root の表を足さない)]** どの test が固定するか (E-iv): C-2-ops では 2 つの root が互いを
    補う — list の request は queue 済みの `IdbDeliver` が、配送中の request は list に残っていれば `abort_transaction` の scope が保つ — ので、X30 は **2 つを両方外した時だけ** 赤くなる。
    `abort_transaction` の scope だけを固定するのは X34 (ii) の普通の transaction の版 (C-2-queue — 記録された request には task が無い)。
- **cursor を開く** (`openCursor` / `openKeyCursor`、store と index): 今は呼び出しの場で crate の `open_store_cursor` /
  `open_index_cursor` が最初の行を読み (`elidex-indexeddb/src/cursor.rs:132` から)、host の `create_cursor` (`host/indexeddb/cursor.rs:70`)
  が wrapper と host の cursor 状態を作る。C-1 で crate の 2 つを「位置を読まない作成」`IdbCursorState::new` (NEW) と「最初の位置を読む」
  `cursor::position_first` (NEW) に分け、後者を `RequestOperation::OpenCursor` の実行にする。呼び出しの場では wrapper・host の cursor 状態
  (位置なし)・request を作り、request の staged の `DeferredOutcome::CursorIteration { cursor_id }` を今と同じく置く (trace は
  `gc/trace/host.rs` の `idb_request` の既存の arm)。C-1 は続けてその場で実行し、C-2-queue で transaction が待っていれば操作だけを記録する。start の task は
  request の staged の `cursor_id` で host の cursor 状態を引き、`execute` に渡す — **行を読むのは start の task (`BEGIN` の後)** なので、
  前の占有者の commit の後の行を見る (X14)。記録された操作は `ObjectId` を持たない (K2×K4)。
- **cursor の反復と update / delete** (`continue` / `advance` / `continuePrimaryKey` / `cursor.update` / `cursor.delete`): cursor が配送
  された後にしか呼べない = transaction は必ず started なので、実行はいつも呼び出しの場 (`async_execute` の入口の「started ならその場で」
  の枝)。同じ `RequestOperation` の variant にし、host は `cursor_id` で cursor 状態を引いて渡す (`debug_assert!` で started を確かめる)。
  `got_value` を偽にするのは実行の前 (§4.9 continue step 6 / advance step 6 — base は成功の後。R-3)。
  これで host の `object_store.rs`・`index.rs`・`cursor.rs` から `elidex_indexeddb::ops::` と `elidex_indexeddb::cursor::` の関数の呼び出しが
  消える (§5.2 の DoD (1))。
- factory の request (transaction を持たない) は `RequestOperation` にしない。C-2-queue では `open_step` が名前ごとの順を持ち (D5)、C-3 で
  connection queue に載る (D8)。
  **[仕様: §5.6 step 5.1「Wait until request is the first item … not processed」。設計原則: Layering mandate (backend の操作の記述と
  実行は `elidex-indexeddb`)、One issue, one way (request の実行の入口は 1 つ)]**

### D5. upgrade (versionchange) の transaction も占有の順に入る (C-2-queue)

- `open_database` (`elidex-indexeddb/src/database.rs:54`) を crate の 2 つの関数に分ける: **判定** `database::decide_open` (NEW: backend を
  読むだけ。§5.1 step 4・5・7 と step 10 の条件 (db の version が要求より小さいか) から Success / UpgradeNeeded / VersionError と old / new の
  version。step 6 の作成は `begin_upgrade` の側) と、**upgrade の開始の書く列**
  `database::begin_upgrade` (NEW: **作成** (database が無い時、version 0 — 今の `:70` の枝の作成の部分) → `BEGIN` (VersionChange) →
  **version の書き込み** (今の `:70` と `:88` の `set_version`) を 1 つの関数で行い、`IdbTransaction` を返す。失敗は段ごと — D3 (3))。
  作成は `BEGIN` の前 (呼ぶ start の task が backend を占有しているので占有者の外ではない — K7)、version の書き込みは `BEGIN` の後。host は
  呼んで、返った transaction を entry に入れ、task を queue するだけ。
  **[仕様: §5.1 step 6 (作成は version 0、upgrade の transaction の外)・§5.7 step 6 (start)・step 8 (version の変更は transaction の一部)。
  K7。設計原則: Layering mandate]**
- **open は判定してから、書くものだけが占有を待つ** (draft 14、D-ii)。仕様の open が待つのは同じ名前の前の request (§5.1 step 3) と、upgrade が要る時の
  接続と transaction だけで、Success (step 8・9・11) と VersionError (step 7) は他の transaction を待たない。base も待たない。機構:
  - `native_idb_open` / `native_idb_delete_database` は request を作り、`open_step: Option<OpenStepEntry>` (NEW: C-2-queue、C-3 で `conn_queue` に置き換わる) を置いて
    `idb_schedule` を呼ぶだけになる。entry は `{ queue_seq, kind, stage }`: `kind` は `Open { name, version }` / `Delete { name }`、`queue_seq` は作られた順、
    `stage` は crate の `scheduling::OpenStepStage` (NEW: `Queued` / `AwaitingBackend { seq }` / `StepQueued`、後の 2 つは delete だけ)。
  - **先頭**: crate の `scheduling::open_step_heads(&[OpenStepDesc], upgrading) -> Vec<usize>` (NEW) が、名前ごとに `queue_seq` が最小の entry を選び、段が
    `Queued` のものだけを返す (C-3 の `conn_queue_heads` と同じ形)。**返す順は `queue_seq` の順** — host の表は順を持たない map なので、複数の名前が同時に先頭に
    なった時の配送の順はここで決まる (今の呼び出し方ではそうなる列は見つかっていない — 1 つの task で終わる占有者は 1 つ。だから固定するのは crate の表だけ)。`upgrading` は、**`Finished` でない upgrade の transaction** (`Waiting` でも `Started` でも) がある名前の集合で、その名前は先頭を出さない。
  - **open の判定** (`factory::decide_open_head` (NEW: C-2-queue)、`idb_schedule` の 1 の中。draft 15、E-i): `database::decide_open` を呼ぶ。読むだけで、占有を見ず、取らない。Success・VersionError・
    読みの失敗は結果を staged にして `IdbDeliver` を queue する。UpgradeNeeded なら connection の wrapper と upgrade の transaction をここで作る (§5.1 step 8・9・10.6 → §5.7 step 2〜5):
    entry は `Inactive`・`start: Waiting`、`seq` はこの時に取る。その後は普通の transaction と同じ — `next_occupant` → `IdbStartTransaction` → `begin_upgrade` (D3 (2)(3)(5)) →
    `IdbUpgrade { txn_id }`。upgrade を始める経路は 1 つで、C-3 の後も同じ。
  - **delete の判定** (同じ `decide_open_head`、kind が `Delete`。draft 15 の再 review): §5.3 step 4「Let db be the database named name in storageKey, if one exists. Otherwise, return 0 (zero)」を先頭で行う —
    `database::database_version(backend, name) -> Result<Option<u64>, BackendError>` (NEW: C-2-queue) が、`decide_open` と同じ行を読む。`None` (無い) なら `undefined` を staged にして `IdbDeliver` を queue し、
    占有を申し込まず、`enqueue_versionchange` もしない (step 6 より前に返る)。`Some` (version 0 を含む) なら `seq` を取って `AwaitingBackend { seq }`。待つのは書く delete だけになる。この読みが別の transaction の
    `BEGIN` の中でも正しい理由は open と同じ (下)。先頭でいる間、同じ名前の request はほかに進まないので、判定から削除の task までに有無は変わらない。
    **[仕様: §5.3 step 4。設計原則: One issue, one way (open と同じ所で判定し、C-3 の D8 と同じ形)]**
  - **判定が走る所は 2 つ** (open も delete も): (1) 前に何も並んでいない `open()` は、その native の呼び出しの中 (作成の直後の `idb_schedule`)。(2) 並んでいた open は、先頭になった後の checkpoint の末尾。
    どちらでも **結果は後の task で届く**: `open()` は `readyState` が `pending` の request を返し、`result` は配送の task まで InvalidStateError、listener は `open()` の後に付けられる。(1) の時点は base の
    `open()` の backend の読みと同じ。(1) で UpgradeNeeded になっても page からは見えない — transaction は `upgradeneeded` の task まで request に書かれない (C-2-upgrade)。
  - **削除の task** (`IdbDeleteStep { request_id }`、段が `StepQueued`): `factory::dispatch_idb_delete_step` (NEW: C-2-queue) が `database::delete_step` を 1 回呼ぶ。占有者は自分だけ (K1 (b))。
    C-3 は同じ task を使う。
  - **versionchange の origin は呼び出しの時に取る** (draft 15、E-v): `native_idb_open` / `native_idb_delete_database` が `storage_origin_key()` を読み、request の entry の
    `open_origin: Option<String>` (NEW: C-2-queue) に置く。`enqueue_versionchange` はそれを使い、送る時に読み直さない。base の `enqueue_versionchange` の comment が書く理由 (後で読むと、navigation や origin の
    設定の変更をまたいで場所を間違える) は、送る時点が呼び出しから離れる C-2-queue で実際に効く。`open_step` の中でなく request の entry に置くのは、upgrade の送出が `open_step` が
    `None` になった後の start の task だから。C-3 の後も field はそのままで、送る step が動くだけ。
  - **場所**: `decide_open_head` は `factory.rs` に置く (wrapper を作る marshalling は今もそこ)。`schedule.rs` は事実の収集と動作の振り分けだけ。

  結果ごとの `open_step`。どの行も、open は判定の中で、delete は同じ task の中で `None` になる:

  | 結果 | request への結果 | 占有 (K1) |
  |---|---|---|
  | delete の task が残っていて、entry が無いか `open_step` が `None` (差し替え・unbind の後) | なし (何もしない) | 無い |
  | open: Success (§5.1 step 8・9・11) | connection を作り staged、`IdbDeliver` | 取らない |
  | open: VersionError (§5.1 step 7) | VersionError を staged、`IdbDeliver` | 取らない |
  | open: 読みの失敗 (backend の error) | backend の error の DOMException を staged (写しは delete の step と同じ `backend_error_to_dom_exception`、**[VM-defined]**)、`IdbDeliver` | 取らない |
  | open: UpgradeNeeded (§5.1 step 10) | まだ何も書かない (result・transaction・done は `upgradeneeded` の task — 下)。upgrade の transaction の `upgrade_request` がこの request を指す | upgrade の transaction が (a) として並ぶ |
  | delete: 無い database (§5.3 step 4) | 先頭の判定で undefined を staged、`IdbDeliver`。送出はしない | 取らない |
  | delete: 有無の読みの失敗 | 先頭の判定で、open の読みの失敗と同じ | 取らない |
  | delete: 成功 | undefined を staged、`IdbDeliver`。old version が 0 より大きければ `enqueue_versionchange` (今と同じ判定) | この task で終わる |
  | delete: 失敗 (§5.3 step 11) | backend の error の DOMException を staged、`IdbDeliver` | この task で終わる |

  UpgradeNeeded の後の失敗 (`begin_upgrade` のどの段でも) は upgrade の transaction の abort で、open の request に `error` が届き、upgradeneeded は出ない (D3 (3))。
- **場合ごとの結果** (どれも X31・X16・X32 が固定する):
  - *delete の後の、同じ名前の open*: delete が先頭の間、open は `Queued` のまま。削除の task が `open_step` を `None` にした後の checkpoint で先頭になってその場で判定され、database が無いことを
    読んで `upgradeneeded` (old 0)。
  - *upgrade を待つ open が前にある時の、同じ名前の 2 つ目の open*: 1 つ目は `open()` の中で判定され、upgrade の transaction が `Waiting` (占有者が無ければ同じ呼び出しで `StartQueued`) でできるので、その名前は `upgrading` に入り、2 つ目は upgrade が
    finished になるまで判定されない。`open('n', 3); open('n', 2)` の 2 つ目は version 3 を読んで VersionError (§5.1 step 7、X16)。
  - *走っている upgrade の途中の、同じ名前の open*: 同じ理由で待つ (§5.7 step 6 の NOTE)。未 commit の version を読む経路は無い。
  - *upgrade が abort した時の順*: `abort_transaction` は `Finished` を書いてから `IdbAbortDone` を queue するまで script も `idb_schedule` も走らせないので、次の open の判定 (後の checkpoint か、
    handler の中の `open()`) が queue する `IdbDeliver` は必ずその後ろに並ぶ。1 つ目の `abort`・`error` が 2 つ目の結果より先に届く。
  - *upgrade が成功した時の順*: 1 つ目の `complete` の listener の後の checkpoint が 2 つ目を判定し得るが (`Finished` は event の前に書かれる)、その `IdbDeliver` は後の task で、1 つ目の `success` は今の task の
    中 (`dispatch_commit_done`) なので先に届く。
- **別の transaction の `BEGIN` が開いている間の判定が正しい理由**: SQLite の接続は 1 本なので、判定の読みはその `BEGIN` の未 commit の書き込みを見る。判定が読むのは
  `_idb_meta` のその名前の行だけで、それを書くのは作成と version の書き込み (upgrade) と削除だけ。占有者ごとに見ると: (1) 普通の transaction は record・index・key generator だけを書き、`_idb_meta` を
  書かない。(2) 別の名前の upgrade は自分の名前の行だけを書く。(3) 同じ名前の upgrade は `upgrading` が除く。(4) delete は占有者が 0 の時に autocommit で走り、`BEGIN` の中には
  無い。したがって読む値は commit 済みの version と同じで、その `BEGIN` が後で rollback されても変わらない。判定から upgrade の start までの間も、その名前の version を
  変え得るのは同じ名前の request だけで、それらは待っている。別の process が同じ database を開く場合は §1.3 (1a) の受け手 (C-3 でも同じ)。
  **[仕様: §5.1 step 3・4・5・7〜11、§2.7.2 (待つのは transaction どうし)。設計原則: Phase design is not a shortcut license (C-3 と同じ形で、`conn_queue` が受け手 — §5.4 の
  DoD)、One issue, one way (upgrade の start は 1 つ)]**
- **GC** (draft 14、D-iv): 待っている open / delete の request は task にも transaction の `request_list` にも載らないので、C-2-queue で `gc/roots.rs` に root の arm (`open_step` が
  `Some` の request) と `GcRoots` の field `idb_request_states` (NEW)、`gc/collect.rs` の `GcRoots` の literal の 1 行を足す (§10 U-C8 と同じ理由。C-3 は arm の条件を
  `conn_queue` に替える)。**判定と task の中** は別の話: `open_step` を `None` にすれば arm も外れる。
  `decide_open_head` は、`open_step` を取り出す前に stack scope を 1 つ開いて request を積み、作った wrapper (connection、upgrade の transaction) と DOMException を **作った順に、次の割り当ての前に** 積む
  (native の中では収集が止まっているが、checkpoint の末尾では動く — 同じ関数なので同じ scope)。scope を閉じるのは、それらを持つもの — request の staged の結果と queue した `IdbDeliver`、または upgrade の
  transaction の entry (`Finished` でないので (j.2b) が root にし、`db` と `upgrade_request` を trace する) — ができた後。`dispatch_idb_delete_step` も同じく request を積んでから `open_step` を
  取り出す (失敗の時に DOMException を割り当てる)。X34 (i) が、割り当てのある行ごとに固定する。
- **delete も同じ open request の step に入る** (draft 12、C-3 からの前倒し): 理由: C-2-queue では `db.transaction()` は必ず待ち、記録された request は後の task で走る。delete を
  呼び出しの場に残すと `tx.objectStore('s').put(…); indexedDB.deleteDatabase(name)` (同じ task) の削除が、先に置いた put より前に走り、put が
  NotFoundError になる — base では put も transaction も成功する。占有の順に入れれば、削除は先に作られた transaction が finished の後に走る。
  他の接続が閉じるのを待つこと (§5.3 step 5〜9) は C-3 のまま。C-2-queue の後も、**後から** 作った transaction は削除の後に走り得る (接続を閉じずに
  delete した場合)。同じ task の `deleteDatabase(n); db.transaction('s')` は、base では `transaction()` が同期の NotFoundError (呼び出しの場で store の一覧が空)、C-2-queue の後は
  作成が成功し、中の request が後で失敗する (`put` は NotFoundError、metadata を読まない `get` は backend の error)。仕様では delete はその接続が閉じるのを待ち、
  transaction は成功する。C-3 が閉じる (§5.3.2 の「後に残るもの」(ii)、X35)。
  **[仕様: §2.7.1 step 2 (request は置かれた順に、start した transaction の中で走る)、§2.8.1 (delete も open request)、§5.3 step 11。
  設計原則: K7 (backend への書き込みは占有者だけ)、One issue, one way]**
- **upgrade の transaction は `upgradeneeded` の task まで見えない** (draft 12。base の欠陥。**C-2-upgrade** — §5.3.0): base の `native_idb_open` と
  `create_upgrade_transaction` は、`open()` の中で request の `result`・`transaction` を書き、transaction を active で作る。そのため `open()` の直後に
  script が `req.transaction` から upgrade の transaction に届く。仕様は §5.7 step 5 で inactive、step 10.1〜10.4 (queue された database task の中)
  で初めて result・transaction・done・active を書く (§2.8.1「The transaction of an open request is null unless an upgradeneeded event has been
  fired」)。C-2-upgrade は `IdbUpgrade` の `request_id` を `txn_id` に替え (request は entry の `upgrade_request`)、`dispatch_idb_upgrade` が 10.1〜10.4 → fire → 10.6 を行う。その transaction の entry が
  無ければ (backend の差し替え) 何もしない。base の `dispatch_idb_upgrade` は entry が無くても `upgradeneeded` を出す。
  **[仕様: §5.7 step 5・10.1〜10.6、§2.8.1]** (X26、X10 (c))
- C-3 の後の open: 判定 (`decide_open`) は connection queue の先頭で行い (K5×K8)、UpgradeNeeded なら段 `AwaitingClose` の後に upgrade の
  transaction を `Waiting` で作って層 2 に入れる。作った後 — `next_occupant`・`IdbStartTransaction`・`begin_upgrade`・`IdbUpgrade` — は C-2-queue のまま変わらない。`open_step`・
  `open_step_heads` は消え、`IdbDeleteStep` は残る。
- **`abort_upgrade` の backend の書き戻しを消す** (§10 U-C4 の決定): 今の `abort_upgrade` (`elidex-indexeddb/src/database.rs:131-143`) は
  新規の database を丸ごと削除し、既存の database は `set_version` で old version に戻す。C-2-queue の後、version の書き込みは `BEGIN IMMEDIATE`
  の中 (`_idb_meta` と `set_version` は同じ `self.conn()` — §10 U-C4 の答え) なので rollback が戻し、作成は transaction の外で version 0 の
  まま残る。これは仕様どおり: 作成は §5.1 step 6 で upgrade の外、§5.7 step 8 の version だけが transaction の一部、§5.8 step 3 は新規なら
  connection の version を 0 にする。次の `open(name)` (version 省略) は §5.1 step 5 で version 0 の connection になり upgradeneeded を
  出さない (backend は version 0 を `Some(0)` で表せ、Equal の枝になる — §10 U-C12) — 丸ごと削除する今の形とは観測が違う。したがって
  backend の書き戻しは消し、`abort_upgrade` は connection の側 (version・store の集合、§5.8 step 3〜6) の host の state の戻しだけを残す
  (backend の関数としては消える)。`factory.rs:189-198` の Err の枝の `abort_upgrade` の呼び出しも要らなくなる (`BEGIN` の失敗は start の
  task の `abort_transaction` に入り、書いたものは無い)。PM 1741 で **仕様への適合の変更** として採用した: 期待値が変わる test はすべて、
  従う仕様の step を test の comment と PR の説明に引く (一覧は §5.3.2 の DoD (3))。
  **[仕様: §5.1 step 6、§5.7 step 8、§5.8 step 3。設計原則: One issue, one way (version を戻す機構は rollback の 1 つ)]**
- **`databases()` は version 0 の database を返さない** (§10 P1): 今の `list_databases` (`elidex-indexeddb/src/database.rs:146-153`) は
  名前ごとに `get_version(..).unwrap_or(0)` を返し、`native_idb_databases` (`factory.rs:292-296`) はそれを全部 `IDBDatabaseInfo` にする。
  今は version 0 の行が残らない (aborted な最初の upgrade が丸ごと削除する) ので表に出ないが、上の変更で残るようになる。仕様は
  §4.3 databases() step 4.3.1「If db's version is 0, then continue」で飛ばす。upgrade の途中は、version の書き込みが同じ接続の
  `BEGIN` の中にあるので読みは新しい version を見る — §5.7 step 8 が db の version をその時点で変える (transaction の一部として) のと
  同じで、途中に呼ばれても step 4.3.1 は飛ばさない。aborted の後は rollback で 0 に戻り、飛ばされる。filter の置き場は crate の
  `list_databases` (返り値の意味を「databases() の result」にし、doc を書き直す)。呼び出し元は host の 1 か所と crate の unit test だけ
  (verified 2026-12-12 via `git grep -n -w 'list_databases' -- crates`)。host の `native_idb_databases` は変えない。C-2-queue が持つ (version 0 の
  行が残り得るのは C-2-queue から)。**[仕様: §4.3 databases() step 4.3.1。設計原則: Layering mandate (仕様の algorithm の step は engine-independent
  な crate に置き、host/ は marshalling だけ)]**
- version 0 の database と delete: 今の `delete_database` (`database.rs:110-114`) は無い database を 0 で返し、`native_idb_delete_database`
  の送出の判定は `old_version > 0` (`factory.rs:251-258`)。version 0 の database が残り得るようになるので、有無と version を分ける
  (`Option<u64>`)。有無は C-2-queue の先頭の判定が既に分ける (上)。送出の判定を version から有無に替えるのは、送出の順を書き直す C-3 が持つ (§5.4)。C-2-queue の時点では version 0 の database の delete は送出をしない (今と同じ判定)
  — 送出の相手は version 0 の database への接続で、それは version 省略の open でしか作れない。C-3 までの間の差として §5.3.2 の「後に残るもの」(iii) に書く。
- versionchange の送出 (`enqueue_versionchange`) は C-2-queue では upgrade の start の task の `begin_upgrade` の成功の後 (今の不変条件「始まった
  upgrade についてだけ送る」を保つ、`factory.rs:157-163`)。C-3 で connection queue の step (§5.1 step 10.2) に移る (§2.0)。
- 壊さないもの (K5): `upgrading` の InvalidStateError、checkpoint の cleanup が upgrade の transaction に触れないこと (`cleanup_pending` を
  立てない — filter ではない)、`IdbUpgrade` → `dispatch_idb_upgrade` の流れ (書く時点は上のとおり変わる)、`abort_transaction` の abort の経路 (backend の書き戻しを除く)。既存の VM の upgrade の
  test はすべて緑 (aborted な upgrade の VM の test 3 本 — `tests_indexeddb.rs:238`・`:399`、`tests_indexeddb_events.rs:387` — は後の有無を
  観測しない)。期待値が変わるのは「aborted な最初の upgrade の後の database の有無」だけで、§6 X13 が仕様の行で固定し、crate の
  `abort_upgrade` の test 2 本は §5.3.2 の DoD (3) のとおり置き換える。
- **C-2-queue の後、判定が他人の未 commit の version を読むことは無い** (上の「正しい理由」と K5×K8)。C-3 の後も同じ。

### D6. bracket の終わりと unbind — PR-0b の前と後

- **PR-0b の前** (C-1〜C-3 の着地の時点): `Vm::unbind` が占有者を rollback し、7 つの表を消す。待っていた transaction と、待っていた open は消え、queue 済みの
  task は entry が無いので何もしない。どちらも backend に何も書いていないので、失われるのは event と結果だけで、今の started の transaction と同じ類 (PR-0b が直す)。
  C-3 の後の新しい形: 同じ bracket の中で開いた接続が閉じないまま blocked になった **open** は、bracket の終わりに event なしで消える (§8 の PR-0b への入力 (v)、
  PM 1741 で受領済み)。
- **待っている削除は消えない** (draft 14、D-iii、PM 2774)。base の `deleteDatabase` は呼び出しの場で durable になる。C-2-queue は削除を後の task に移すので、task の流れない
  bracket (microtask の checkpoint だけの bracket — §1.1 の U9 の経路) でも削除が行われることを、表を消す側で保つ:
  - `VmInner::idb_run_waiting_deletions(&IdbBackend)` (NEW: C-2-queue、`schedule.rs`): (実装: unbind と backend の差し替えは、rollback とこの呼び出しを順にする 1 つの関数 `VmInner::idb_roll_back_and_delete` を呼ぶ。本文と DoD がこの関数の呼び手と書く所はそう読む。) `open_step` の kind が `Delete` の entry を (段に依らず) 集めて `queue_seq` の順に並べ、
    それぞれに crate の `database::delete_step` を呼ぶ — 削除の task と同じ関数。old version が 0 より大きければ、他の context への `enqueue_versionchange` も同じ判定で行う (base で
    `deleteDatabase` がしていること)。origin は呼び出しの時に取ったもの (`open_origin`、D5) で、差し替えや unbind の時の origin ではない。`HostData` の FIFO は unbind をまたいで残る。
    `delete_step` の結果と送出をまとめる関数は、削除の task と共有する。
  - **順**: 開いた transaction の rollback → 待っている削除 → 表の clear (K4×K6)。rollback の後は占有者が 0 で接続は autocommit なので (`debug_assert!` で確かめる)、K7 は保たれ、削除は
    その場で確定する。
  - **script には何も届かない**: JS の値を作らず、結果を staged にせず、task を queue しない。request の entry はこの後の clear で消える。削除が失敗した時は、届ける相手が無いので
    `tracing` に書くだけ (rollback の失敗の今の扱いと同じ)。
  - **待っている open は落とす**: 判定の前 (同じ名前の後ろに並んでいる) か、upgrade の start の前なので、何も書いていない。同じ名前の open と delete が両方待っている時は、どの順でも終わりの状態は「database が
    無い」— delete の後の open の作成だけが失われ、それは script が結果を受け取っていない作成である。
  - **無い database の delete** は D-iii に影響しない: 先頭で答えた request は `open_step` が `None` なので集められず、失われるのは今と同じく配送の task だけ。先頭になる前に unbind が来た delete は集められ、
    `delete_step` は無い database に対して何も消さず 0 を返すので、送出もしない。
  - `install_idb_backend` にも同じ喪失があるので、同じ関数を **古い** backend で呼ぶ (K4×K7)。
  - PR-0b は、表を `Vm::unbind` で消さなくなるので、unbind からこの呼び出しを外す。文書の解放は表を消すので、`release_document_state` の中で同じ順を保つ (§8)。
  - C-3 は関数の中身を `conn_queue` の delete の entry (blocked で待っているものを含む) に替える。呼び出しの場は変えない。
  **[仕様: §5.3 step 11 (要求された削除は行われる)。execution context が続くのに bracket の終わりで行うことは VM-defined (bracket は仕様に無い)。設計原則: One issue, one way (削除の
  algorithm は `delete_step` の 1 つ)。棄却: 落とすこと、呼び出しの場に戻すこと — §9]**
- **PR-0b の後**: 表は文書の寿命。bracket の終わりに占有者が開いていても、待っている transaction と request は残り、占有者の配送が後の
  bracket で流れて finished になった後の checkpoint で次が始まる。PR-0 plan §4 D1 の 3 層の「2 つ目の `BEGIN`」は起きない (U14 の答え)。
- **文書の解放** (PR-0b の `release_document_state`): 占有者を abort し、待っている削除を行い (上の関数)、表を消すので、待ちも消える。文書の解放
  は execution context の破棄なので、その文書の接続は closed になる (§2.1.1) — 他の文書の connection queue (受け手は §1.3 (1a)(1b))
  から見て entry が無い = closed。
- **umbrella PR-2 の破棄**: その document の task をすべて捨てる処理 (umbrella §4 U-D6 の L2) は `IdbStartTransaction`・
  `IdbDeleteStep`・versionchange / blocked の task も捨てる (variant ごとの規則を持たない、PM 1711)。PR-2 の plan への入力として §8 に 1 行。
  **[設計原則: Concurrency by ownership and phases。仕様: Indexed Database API 3.0 §2.1.1 (connection の寿命は execution context)]**

### D7. ScriptSession・Layering との関係

C は ECS を読まず書かない (IDB の状態は VM の side-store と backend)。ScriptSession の操作の対象ではない (umbrella U-D5 と同じ線)。
**決めることはすべて `elidex-indexeddb`、host/ に残るのは事実を集めること (marshalling)・返った段を entry に書くこと・task の queue と
event の送出 (dispatch) だけ** (draft 4)。host の関数 → crate の API → host に残る役目:

| host の関数 (置き場、PR) | 呼ぶ crate の API (NEW は crate に足すもの) | host に残る役目 |
|---|---|---|
| `VmInner::idb_schedule` の層 2 (`host/indexeddb/schedule.rs` (NEW)、C-2-queue) | `scheduling::next_occupant(&[OccupantDesc]) -> Option<usize>` (NEW) | marshalling: entry から `OccupantDesc` を作る。dispatch: 返った entry を `StartQueued` (delete は `StepQueued`) にし、start / 削除の task を queue |
| `VmInner::idb_schedule` の名前ごとの先頭 (`schedule.rs`、C-2-queue だけ) | `scheduling::open_step_heads` (NEW: 先頭の選択 — D5) | marshalling: entry から `OpenStepDesc { name, queue_seq, kind, stage }` (NEW) の列と、upgrade の途中の名前の集合を作る。dispatch: 返った先頭ごとに `decide_open_head` を呼ぶ |
| `factory::decide_open_head` (`factory.rs`、C-2-queue。C-3 では層 1 の判定がこの役目を持つ) | open: `database::decide_open` (NEW)、delete: `database::database_version` (NEW: C-2-queue、§5.3 step 4) | marshalling: connection / upgrade の transaction の wrapper と entry、その間の root (D5)。dispatch: staged の結果と `IdbDeliver`、ある database の delete は `seq` を取って段を書く |
| `VmInner::idb_run_waiting_deletions` (`schedule.rs`、C-2-queue。C-3 で `conn_queue` を読む) | `database::delete_step` (NEW) | marshalling: 待っている delete の名前を `queue_seq` の順に集める。dispatch: `enqueue_versionchange` (D6) |
| `VmInner::idb_schedule` の層 1 (`host/indexeddb/conn_queue.rs` (NEW)、C-3) | `scheduling::conn_queue_heads(&[ConnQueueDesc]) -> Vec<usize>` (NEW: 入力は `conn_queue` が `Some` の entry (= processed でない request — processed になった request は `conn_queue` が `None` で入力に載らない、D8) ごとの事実 `ConnQueueDesc { name, queue_seq }` (NEW) の列、出力は名前ごとの先頭 — 同じ名前の中で `queue_seq` が最小のもの、§2.8.2・§5.1 step 3・§5.3 step 3。`next_occupant` と同じ形)、`ConnQueueStage::facts_needed(self, HeadCourse) -> FactsNeeded` (NEW: 段と判定ごとに要る事実)、`scheduling::ConnQueueStage::advance(self, &ConnQueueFacts, next_seq) -> ConnQueueStep { next, action }` と `ConnQueueStep::progressed` (NEW: 進んだかを返す)、`scheduling::OpenConnections::from_facts(&[ConnFact])` (NEW) と その 3 つの問い (§2.0) | marshalling: entry から `ConnQueueDesc` の列を作り、返った先頭ごとに判定 (`HeadDecision`) を取り、`facts_needed` が答えた事実 (`ConnFact` の列か、upgrade の transaction が残っているか) だけを集めて `advance` に渡す。dispatch: 返った `next` を entry に書き、`action` (versionchange / blocked の task の queue、connection と upgrade の transaction の wrapper の作成、`seq` の取得、結果の配送) を行う。loop: `progressed()` が真の間、事実を集め直して `conn_queue_heads` → `advance` を呼び直す (止まる条件も crate が返す)。先頭の選択・`queue_seq` の比較・段の比較を host に書かない (§5.4 の DoD (4) の grep) |
| `dispatch_idb_version_change` (`host/indexeddb/dispatch.rs`、C-3) | `scheduling::should_fire_versionchange(close_pending) -> bool` (NEW)、`ConnQueueStage::accepts(ConnQueueTask) -> bool` (NEW: task が期待した段か — D8)、`scheduling::ConnQueueStage::after_versionchange_task(self, remaining: bool) -> ConnQueueStage` (NEW) | marshalling: 相手の close pending と、同じ request の `IdbVersionChange` が `pending_tasks` に残るかを渡す。dispatch: `fire_version_change_event` で送り、返った段を書く |
| `txn::dispatch_start_transaction` (`txn.rs`、C-2-queue) | `IdbTransaction::begin` (既存)、`database::begin_upgrade` (NEW、upgrade の transaction)、`RequestOperation::execute` (NEW: C-1) | marshalling: 結果を `DeferredOutcome` に、cursor 状態を `cursor_id` で引いて渡す (どれも `request::run_recorded` の中)、backend の error を DOMException に写す (`backend_error_to_dom_exception`)。dispatch: `IdbDeliver` / `IdbUpgrade` の queue、失敗の時の `abort_transaction`、`request_list` を順に回して `pending_op` を取り出し `execute` を呼ぶ loop。entry の state を読む前提の判定 (D3 (1) の no-op — entry が無い・`Finished`・`Committing` で list が空) も host に残す: 読むのは host の lifecycle の state (`IdbTxnState`、仕様の §2.7.1 の state で script から見えるもの) と entry の有無で、backend の占有の規則 (K1) ではない — 占有の規則は `next_occupant` だけ (r2 の R2-MIN-2) |
| `dispatch_idb_delete_step` (`factory.rs`、C-2-queue。C-3 は読む field だけを替える) | `database::delete_step(backend, name) -> Result<u64, BackendError>` (NEW: C-2-queue。今の `delete_database` の名前を変えたもの: version を読む → 削除 → version を返す、§5.3 step 10〜12) | marshalling: 結果を staged に。dispatch: `IdbDeliver`、`enqueue_versionchange` (C-3 で §5.3 step 6 に動く) |
| `request::async_execute` (`request.rs`、C-2-queue) | `StartStage::has_begun(self) -> bool` (NEW)、`RequestOperation::execute` | 「その場で実行か記録か」の分岐は crate の述語の答えで決まる。段の variant を host で比べない。dispatch: `request_list` への追加、`pending_op` への記録 |
| `txn::finalize_commit` (`txn.rs`、C-2-queue) | `StartStage::has_begun`、`IdbTransaction::commit` (既存) | 3 つの場合 (始まっていない → COMMIT なしで `IdbCommitDone`、書く前 → COMMIT、書いた後 → 何もしない — K2×K3) のうち、最初は crate の述語、後の 2 つは handle の有無 (host の entry の事実) |
| `dispatch_idb_deliver` の committing の枝 (`request.rs`、C-2-ops) | なし | 読むのは host の lifecycle の state (`IdbTxnState::Committing`、§5.6 step 5.3) で、`abort_transaction` を呼ぶだけ。`dispatch_start_transaction` の no-op と同じ種類の判定 |
| `dispatch_idb_upgrade` (`factory.rs`、C-2-upgrade) | なし | §5.7 step 10.1〜10.6: request と transaction の entry に書き、event を出す (host の state と dispatch だけ) |
| `value::clone_to_json` と serializer の data graph の mode (`value.rs`・`natives_json/stringify.rs`、C-2-ops) | なし | VM の object を辿って JSON の文字列にする marshalling。仕様の algorithm の step ではない (保存形式 — D4) |
| 層 1 の先頭の判定 (`conn_queue.rs`、C-3) | `HeadDecision::for_open` (open)、`HeadDecision::for_deletion` (delete の step 4)、`HeadDecision::course` / `versions` (NEW) | 判定ごとの wrapper の作成 (§5.4「実装の形」(7)) |
| cursor の反復の native (`cursor.rs`、C-2-ops) | `cursor_checks::advance_count_is_valid` (NEW) (advance step 1)、`check_continue_key` (continue step 5.4・5.5)、`check_continue_primary_key_source` (continuePrimaryKey step 4・5)、`check_continue_primary_key` (step 13〜16) (どれも NEW) | brand check・active・source の削除 (`cursor_source_live`)・got value flag の検査と key の変換を、仕様の順に間に挟む (D4 R-3)。返った error を投げる (count 0 は TypeError を作る)。同じ検査を host に書かない |
| `cursor.update` / `cursor.delete` の native (`cursor.rs`、C-2-ops) | `cursor_checks::check_cursor_update_key` (NEW、update step 9.2)、savepoint つきの store a record / delete records (R-1・R-2) | brand check・active・writable・source の削除・got value flag・key only flag の検査、clone |
| request の native (`object_store.rs`・`index.rs`・`cursor.rs`、C-1。`value.rs`、C-2-ops) | `ops::check_put_key_pre` (NEW、add or put step 6・7、clone の前) と `ops::check_put_key_post` (NEW、step 11、clone と `require_active` の検査し直しの後。C-2-ops で入力が `key_path::KeyPathEval` (NEW) と注入の可否に) (同期の DataError — D4)、C-2-ops: `key_path::extract_key` / `key_path::could_inject` (NEW、§7.1・§7.2・§7.4 — D10)、`RequestOperation` の作成、`IdbCursorState::new` (NEW) | brand check・active・型変換・clone (marshalling)。C-2-ops: step 10 / step 8 の clone (値) と、読み手 `value::JsCloneValue` (NEW、trait `KeyPathValue` の host の実装 — 型の分類と own の data property の読みだけ) を crate の algorithm に渡す。評価・変換・判定は crate (D10)。保存形式の guard は step 11 / step 9.2 の判定の後 (D4)。`async_execute` に渡す |
| `abort_upgrade` の host の部分 (`txn.rs`、C-2-queue) | なし (backend の書き戻しは消える — D5) | connection の側の version・store の集合の戻し (host の state、marshalling — review で FP と判定済み) |

index の key (put の時の `update_indexes_for_put` と `createIndex` の `populate_index`) は host を通らない crate の中の経路で、同じ `key_path::extract_key` を保存された JSON の上で呼ぶ (D10 の表)。

crate の unit test は §6 の「crate」の箇条 (段の遷移の全部、U-C11 の判定を含む)。`next_occupant`・段の遷移・openConnections の 3 つの問いは
backend も VM も使わずに表で試せる。**[設計原則: Layering mandate]**

### D8. connection queue (層 1) の機構 (C-3)

- **entry**: `IdbRequestState::conn_queue: Option<IdbConnQueueEntry>` (NEW、host — request の state の field)。中身は `db_name`、種類
  (`Open { requested: Option<u64> }` / `Delete`)、queue の中の順 (`queue_seq: u64` (NEW) — backend の counter から取る。同じ名前の中の
  順だけに使う)、判定の結果 (先頭で一度だけ書く)、段 (`elidex_indexeddb::scheduling::ConnQueueStage` (NEW)
  — crate の型、D2。初期値は `ConnQueueStage::default()` (= `Queued`) で、host は段の variant を名指さない — §5.4 の DoD (4))。processed になった request は `conn_queue` を `None` にする (entry は request として残り、結果は `IdbDeliver` で届く)。
  不変条件: `conn_queue` が `Some` ⇒ request は Pending、ただし `Upgrading` を除く (`upgradeneeded` で done になる — §5.4「実装の形」(2)) (K4×K7)。C-2-queue の `open_step` はこの entry に、`open_step_heads` は `conn_queue_heads` に、`OpenStepStage` は `ConnQueueStage` に置き換わる
  (名前ごとの先頭・delete の `AwaitingBackend` / `StepQueued`・upgrade の transaction の作り方は同じ形なので、C-3 が足すのは段の間のもの)。
- **段** (§5.1 / §5.3 の step に 1 対 1。遷移はすべて crate の `ConnQueueStage::advance` (NEW) と `after_versionchange_task` — D7):
  - `Queued` — 同じ名前の、`queue_seq` がより小さい entry があれば待つ (§5.1 step 3、§5.3 step 3)。先頭かどうかは crate の
    `conn_queue_heads` が決める (host は比べない)。
  - 先頭になったら判定 (open: §5.1 step 4・5・7 と step 10 の条件を `HeadDecision::for_open` で (step 6 の作成は upgrade の start の task の `begin_upgrade`)。VersionError ならここで processed。delete: §5.3 step 4 を
    `HeadDecision::for_deletion` で、無ければ 0 で processed — C-2-queue の先頭の判定と同じ)。open で version が上がらない時 (Success) は `Notifying` から `AwaitingClose`
    までを飛ばして connection を作り processed。
  - `Notifying` — openConnections (§2.0 の定義) の「versionchange の相手」(close pending でないもの) ごとに versionchange の task
    (`PendingTask::IdbVersionChange` (NEW)) を queue し、S5-6a の `enqueue_versionchange` も呼ぶ (§5.1 step 10.1〜10.2、§5.3 step 5〜6)。
    相手が 0 なら `Notifying` を通らず `Notified` へ (§5.4「実装の形」(1))。
    `IdbVersionChange` の task の dispatch は、相手の接続が close pending になっていれば送らない (`should_fire_versionchange`。§5.1 step
    10.2 の NOTE「the versionchange event is not fired at those objects」— 先の handler が閉じた場合)。送った (または飛ばした) 後、同じ
    request の `IdbVersionChange` の task が `pending_tasks` に残るかを `after_versionchange_task` に渡し、残っていなければ段は `Notified`。
    **`advance` は `Notifying` から自分で `Notified` に進まない** — `Notified` を書けるのは送った task だけ (U-C11 の
    判定。crate の unit test が固定する — §6)。
  - `Notified` (NEW、§10 U-C11 の決定) — 「すべての event が送られた」(§5.1 step 10.3、§5.3 step 7) が成り立った段。openConnections の
    「blocked の条件」(closed でないものが 1 つでもある — close pending で transaction が残る接続を含む) が成り立てば blocked の task
    (`PendingTask::IdbBlocked` (NEW)) を 1 回 queue し (§5.1 step 10.4、§5.3 step 8)、`AwaitingClose` へ。
    **段にする理由**: `drain_tasks` は task を取り出してから実行する (`pending_tasks.rs:189-199`) ので、最後の `IdbVersionChange` の
    handler が走っている間、「`pending_tasks` に無い」はもう成り立つ。`idb_schedule` は handler の中からも呼ばれ得る (handler の中の
    `indexedDB.open()` 等の「作成の直後」)。**listener の間でも必ず呼ばれる** — listener ごとに `VmInner::invoke_callback` の checkpoint が走り、
    その末尾が `idb_schedule` だから (#1070。draft 11 までの「未確認」の答え) — ので、問い合わせだけでは handler が `close()` する前に blocked を決め得る。event が送られた
    (dispatch が返った) 事実を書けるのは送った task 自身なので、その task が段を進める。`drain_tasks` は入れ子にならない
    (`pending_tasks.rs:189-192` の reentrancy guard) ので、「残っていない」を見た task が最後に送り終えた task である。これで listener の間の checkpoint が何回
    走っても決まり方は変わらない。counter は使わない (§9)。
    **[仕様: §5.1 step 10.3「Wait for all of the events to be fired」・§5.3 step 7 (fire は dispatch の完了)。設計原則: Concurrency by
    ownership and phases (段を書くのはその phase の task)]** (draft 12: `Notified` は念のためではなく必要 — 1 つの versionchange に listener が
    2 つあり、2 つ目が `close()` する時、1 つ目の後の checkpoint が blocked を決め得る。Y11)
  - `AwaitingClose` — openConnections の「待ちの終わり」(すべて closed) が成り立ったら (§5.1 step 10.5、§5.3 step 9): open は connection と
    upgrade の transaction を `Waiting` で作り (層 2 に入る。その start の task が `begin_upgrade` — D3・D5) `Upgrading` へ。delete は `seq` を
    取って `AwaitingBackend { seq }` へ (D9)。
  - `Upgrading` — upgrade の transaction が finished になったら processed (§5.1 step 10.6 と step 11 は今の `dispatch_commit_done`
    / `abort_transaction` の結果の配送のまま。step 10.7・10.8 は base から仕様と違い、C-3 は変えない: 途中で閉じた接続でも `success` になり、
    abort では新しい `AbortError` でなく transaction の error が渡る — slot `#11-idb-upgrade-open-request-result`。C-3 の直後の PR が直した: `txn::settle_open_request` が `complete` / `abort` の後に結果を決めて別の task で届け、`upgrade_request` を外す。段 `Upgrading` はその時に終わる)。**upgrade の transaction の見つけ方**: request の `transaction` (commit-done の後に消える) では
    なく、`idb_transaction_states` を `upgrade_request == Some(この request)` で引く問い合わせ (`mod.rs:168` の field、commit / abort の
    経路は読むだけで消さない — `txn.rs:110`・`:194`)。entry が無い、または `Finished` = finished。entry が消えるのは finished の後の prune
    (finished でない transaction は (j.2b) の root)・`Vm::unbind`・差し替えだけで、後の 2 つは `conn_queue` も消す (K4×K7・K4×K6) ので、
    「entry が無い」を finished と読んでよい。
  - `AwaitingBackend` / `StepQueued` (NEW、delete だけ — D9) — 層 2 の順を待つ / 削除の step の task が queue 済み (予約、K1 (b))。
- **進める場所**: `idb_schedule` の層 1 の部分 (`host/indexeddb/conn_queue.rs` (NEW)) が、entry の事実 `ConnQueueDesc` の列を作って
  crate の `conn_queue_heads` を呼び (名前ごとの先頭の選択 — §2.8.2 — は crate、draft 5、r2 の R2-IMP-1)、返った先頭ごとに事実を集めて
  `advance` を呼び、返った段を書き、返った動作を行う — を `ConnQueueStep::progressed()` が偽になるまで繰り返す。host が持つのは事実の
  収集と crate の関数を呼ぶ loop だけ。wrapper を作る所 (connection、upgrade の transaction) は checkpoint の末尾でも走るので、C-2-queue の `decide_open_head` と同じ stack scope を持つ (D3「再入と GC」・D5)。event は task で送るので、`idb_schedule` の中で script は走らない
  (K6×K8)。layer 1 の task (versionchange・blocked・delete step) は、`conn_queue` が `Some` で期待した段にある時だけ動き、そうでなければ
  何もしない (差し替え・unbind の後に残った task のため — K4×K7)。「期待した段にあるか」も crate の `ConnQueueStage::accepts` (NEW:
  `(self, ConnQueueTask) -> bool`) が答え、host は段で分岐しない (§5.4 の DoD (4))。
- **GC (request の側)**: `conn_queue` が `Some` の request は root にする (C-2-queue が足した arm の条件を `open_step` から `conn_queue` に替える
  — D5)。待っている request は task にも transaction の `request_list` にも載らないため、arm が無ければ root でなく (trace は mark された
  request だけ — `gc/trace.rs:406`)、wrapper を page が捨てると prune が mark されない entry を落とす (`gc/collect.rs:1720`) — 黙って消える
  (§10 U-C8)。足すもの (§10 P2) は C-2-queue で入る: `gc/roots.rs` の arm と、それが読む `GcRoots` (`roots.rs:22`) の field `idb_request_states`、
  `gc/collect.rs` の `GcRoots` の literal (`:47`〜`:1145`、今の IDB の field は `:1142`) の 1 行。`Upgrading` の request は upgrade の
  transaction の `upgrade_request` からも届くが、arm は段に依らず同じにする。prune の側は変えない。
- **GC (接続の側、§4.4)**: close pending でなく `abort` / `error` / `versionchange` の listener を持つ `IDBDatabase` は GC されない。今は
  `idb_database_states` を root にする arm が無く、listener だけを持つ (変数に置かれない) 接続は prune され (`gc/collect.rs:1723`)、
  openConnections から黙って外れて versionchange を受けない (仕様に対する欠陥)。listener で決まる keepalive の置き場は既存の keepalive の
  seam (`gc/keepalive.rs`、`#11-eventtarget-listener-keepalive-rooting` — `gc/roots.rs:441-446` は「never a divergent root pass here」と
  書く) なので、C-3 は `KeepaliveClass::IdbDatabase` (NEW) の arm を 1 つ足す: predicate = `idb_database_states` の entry が `closed` で
  なく、`vm_path_has_listener` (`host/event_target_dispatch_vm.rs:79`) が `abort` / `error` / `versionchange` のどれかで真。
  `keepalive_survivors` (`keepalive.rs:251`) に列挙を 1 つ足す。`GcRoots` と `collect.rs` は触らない (seam は `&VmInner` を直接読む —
  `collect.rs:1223-1235`)。これで「entry が無い = closed」は、§4.4 が GC を許す接続 (listener が無いか close pending) と execution
  context の破棄・差し替えにしか起きない (§2.0)。**[仕様: Indexed Database API 3.0 §4.4 The IDBDatabase interface の GC の規則。
  設計原則: One issue, one way (listener で決まる keepalive は seam の 1 か所)]**
- **接続の closed の判定と `close()`**: `closed` の flag (`mod.rs:210-211`、「`close()` の後」) を close pending として読む。`close()` の
  native (`native_db_close`、`host/indexeddb/database.rs:346-352`) は `closed = true` だけを立て、`transaction()` は既に closed を拒む
  (`:242-247`) — §5.2 の NOTE の要求は満たされていて、C-3 で足すものは無い (§10 U-C9)。closed は flag と transaction の `Finished` の
  問い合わせで (host が `ConnFact` に入れ、crate が判定する)、通知の経路を足さない (D2 の ECS-native check)。
- **versionchange / blocked の送出の seam**: `fire_version_change_event` (`dispatch.rs:57-76`) は任意の target と type を取り、`blocked` の
  well-known は既にある (`well_known.rs:1459`)。caller はまだ無い (§10 U-C10)。`IdbVersionChange` は接続を、`IdbBlocked` は request を
  target にこの seam を呼ぶ。`dispatch.rs` は 208 行で split は要らない (§10 U-C13)。
- **versionchange の受け手の重複は起きない**: 同じ VM の接続には C-3 の task が送り、他の context には S5-6a の emit が送る。shell は emit を
  送り手の tab に返さない (`crates/shell/elidex-shell/src/app/content_messages.rs:295-296` が `source_tab_id` を飛ばす。S5-6b #457 で
  配線済み — §1.3)。受け側の `deliver_idb_versionchange` (`vm/host/indexeddb/dispatch.rs:94`) は VM の開いた接続すべてに送るので、
  この飛ばしが外れると 2 回になる — C-3 は X / Y の test ではなくこの事実に依る (shell の test は持たない。§10 に記録)。
  **[仕様: §2.8.2、§5.1 step 1〜3・10、§5.2 step 1・3、§5.3 step 1〜9、§4.4 の GC。設計原則: ECS-native first (marker + query)、
  One issue, one way (open と delete は同じ段を通る)]**

### D9. delete の削除の step は占有の順に入る (PM 1741 で採用。削除そのものは C-2-queue、層 1 の段は C-3)

**PM 2771 (Q6)**: 削除の step は C-3 から C-2-queue に移った。D9 の中身は変わらず、持つ PR だけが変わる。理由: C-2-queue の後の `db.transaction()` は
必ず待つので、削除を呼び出しの場に残すと、同じ task の `put` の後の `deleteDatabase` がその `put` を追い越し、C-2-queue と C-3 の間だけ今より
悪くなる (今は `put` も transaction も成功する)。

占有の順に入ること (層 2) と task `IdbDeleteStep`・crate の `database::delete_step` は C-2-queue が作る (D5)。段 `AwaitingBackend` / `StepQueued` は C-2-queue では `OpenStepStage`、C-3 では
`ConnQueueStage` の段で、意味は同じ。C-3 が替えるのは、task が読む field (`open_step` → `conn_queue`) だけ。

**別の名前の transaction も待つ** (E-iii): 占有は backend で 1 つなので、ある database の削除は、その database と関係の無い transaction の終わりも待つ (無い database の delete は待たない — D5)。仕様の §5.3 は自分の queue と接続だけを待つので仕様との差で、
C-3 の後も残る。受け手は `#11-idb-writers-wait-across-databases` (§3.1・§8 (2))。

**D9 は棄却した (A) ではない** (PM 1741)。(A) は connection queue の **代わり** の暫定の排他の機構だった。D9 は connection queue (層 1)
の後に、backend への書き込み (§5.3 step 11) を順に置くもので、それは層 2 (§2.0 — backend の占有の順) の本来の役目である。

- (C-3 の形。C-2-queue は `conn_queue` を `open_step` と読む) `AwaitingBackend { seq }` の delete の request は、層 2 の `next_occupant` の記述に「削除の step」として入る。選ばれたら段を
  `StepQueued` (NEW) にして `PendingTask::IdbDeleteStep { request_id }` (NEW) を queue する — これが予約 (K1 (b)。transaction の
  `StartQueued` と同じ扱いで、`next_occupant` は `StepQueued` を占有中と数える)。task は crate の `database::delete_step` (NEW: §5.3 step
  10〜12 — version を取る → 削除 → version を返す) を 1 回呼び、結果を staged にして `IdbDeliver` を queue し、`conn_queue` を `None` に
  する。占有と予約はその task の中で終わる (`conn_queue` が `None` になれば `next_occupant` の入力から消える)。予約が task の前に消える
  経路は差し替えと unbind だけで、どちらも削除を行ってから (D6) `conn_queue` ごと消す (K4×K7) ので、予約が残って queue が止まることは無い。
  削除の失敗 (§5.3 step 11「If this fails for any reason, return an appropriate error (e.g. … "UnknownError" DOMException)」): `delete_step`
  は backend の error を返し、host は backend の error の DOMException を request の error として配送する (`conn_queue` は同じく `None`)。
- これで delete の削除は (i) 同じ名前の接続 (とその transaction) がすべて closed の後 (層 1) と、(ii) 別の名前の占有者の transaction が
  finished の後 (層 2) にだけ走る。§2.2 の経路 (保持者の transaction の中に入る) は両方で閉じる。
- (A) との違い (詳細、§9): (A) は connection queue の代わりに delete を transaction の順に並べる案で、delete の順を「他の接続が閉じる」で
  決めない (仕様の §5.3 step 5〜9 を transaction の順で置き換える)。D9 は §5.3 step 1〜9 を層 1 で行った後の step 11 の backend の書き
  込みだけを、D1 の backend の制約 (接続 1 本) の下に置く。新しい表も後始末の場所も無い (entry は request の `conn_queue`)。
  **[仕様: §5.3 step 11。設計原則: One issue, one way (backend の占有の規則は D1 の 1 つ)]**

### D10. key path の評価は crate の 1 つの algorithm (C-2-ops。draft 7、R4-IMP-1、PM 1756)

draft 6 は step 11 の評価 (§7.1・§7.2) を host の `value.rs` に置いた。それは仕様の algorithm を host/ に書くこと (Layering mandate の違反)
で、`value.rs:4-7` の module doc (「key-path evaluation lives in the `elidex-indexeddb` backend」) と crate の `index.rs:568-571` の comment
(key path の文法を「`resolve_path` の resolver の隣」に置く) にも反し、評価の実装が host と crate の JSON の `resolve_path` の 2 つになっていた。

- **決定**: crate `elidex-indexeddb` に module `key_path` (NEW: `crates/dom/elidex-indexeddb/src/key_path.rs`) を置き、仕様の 4 つの
  algorithm をここに 1 つずつ書く。どれも値の読みの trait `KeyPathValue` (NEW) に対して generic で、clone と JSON の経路 (下の 4 つの
  経路) について host にも crate の別の場所にも評価・変換の実装を残さない (draft 8、r5a MIN-1 — 範囲はこの 2 つの読む相手に限る)。
  生きた JS の値の上の §7.4 (明示の key の変換 `value::js_to_idb_key`、`value.rs:116`) は C-2-ops の外: **PM 1758 補正** で C-2-ops の後の別の
  slice **C-2b** が crate の `convert_to_key` に寄せ、host の `js_to_idb_key` を消す (§5.1・§7 Q5)。C-2-ops と C-2b の間に §7.4 の実装が
  2 つ (crate と host の `js_to_idb_key`) ある状態は、消す slice を名指した 1 PR 分の中間で strangler ではない (§5.1):
  - `key_path::evaluate` (§7.1 evaluate a key path on a value) — 結果は `Failure`、trait の値、派生した値 (String / Array の `length`・Blob の
    `size`・File の `lastModified` の Number、Blob の `type`・File の `name` の String)、list の key path なら要素の列 (§7.1 step 1 の新しい
    Array は §7.4 の変換にしか渡らないので、列で表しても観測は同じ)。
  - `key_path::convert_to_key` (NEW: §7.4 convert a value to a key と convert a value to a multiEntry key) — 結果は `KeyPathEval`。
  - `key_path::extract_key(value, &KeyPath, multi_entry) -> KeyPathEval` (§7.1 extract a key from a value using a key path —
    evaluate → convert)。`KeyPathEval` (NEW、draft 6 で ops に置いた同じ名前の型を移した) は `Failure` / `Invalid` / `Unsupported` / `Key(IdbKey)`。
  - `key_path::could_inject(value, &str) -> bool` (§7.2 check that a key could be injected into a value)。
  - `KeyPath` (NEW) は string か string の list。algorithm は両方を扱う (§7.1 step 1)。今は list の key path を作れる経路が無い —
    `createObjectStore` / `createIndex` は sequence を NotSupportedError / InvalidAccessError で拒む (host `database.rs:107-113`、
    `object_store.rs:818-829`、slot `#11-idb-compound-index-keypath`)。list の arm は C では crate の unit test だけが通り、受け手はその slot
    (sequence の key path を保存できるようにする時、評価は既にある)。
- **trait `KeyPathValue`** (読むだけで、書かない・user の code を走らせない)。形 (draft 14): VM の既存の property の読み手 (`array_index::own_property`) は `&mut VmInner` を取るので、
  **読み手と値を分ける** — trait は読み手 (reader) に実装し、associated type `Value: Copy` を持ち、method は `(&mut self, v: Self::Value, ..)` を取る。host の読み手
  `value::JsCloneValue` (NEW) は `&mut VmInner` を持ち `Value = JsValue`、crate の JSON の読み手は `Value = &serde_json::Value`。host の own の data property は既存の
  `array_index::own_property` で読み (新しい読み手を host/ に作らない、`array_index.rs` は変えない)、String の wrapper の own の `length` だけは名前を `well_known.length` と
  比べて足す (下)。値は clone の一部で、clone は root されている (D4) ので、読みの間に root は要らない。
  下の method と 4 つの関数の署名は、読み手 (`&mut self`、関数では `&mut impl KeyPathValue`) と値 `v` の 2 つを取る形を略して書く。method:
  - 型の分類 `kind() -> ValueKind` (NEW): `Undefined` / `Number(f64)` / `String` / `Date(f64)` (`[[DateValue]]`) / `Binary` (buffer source) /
    `Array` / `Blob` / `File` / `Object` (それ以外の Object) / `Other` (null・boolean・BigInt 等)。§7.1 の「Type(value) is not Object」は
    `Date`・`Binary`・`Array`・`Blob`・`File`・`Object` を Object と数える。
  - own の data property の読み `own_property(&mut self, v, name) -> Option<Self::Value>` (§7.1 の `HasOwnProperty` が偽なら `None`、真なら `Get` の値。
    配列の index は正準の数字の文字列で引く)。accessor を持たない値だけが相手 (step 10 の clone と JSON) なので `Get` は user の code を
    走らせない — §7.1 末尾の NOTE「only applied to values that are the output of StructuredDeserialize」と同じ前提。
    String の wrapper (clone の `ObjectKind::StringWrapper` — `structured_clone.rs:152-155`) は String exotic object で、own の `length`
    (ECMA-262 §10.4.3.4 StringCreate step 8 — 値は UTF-16 の code unit の数) と index の property (§10.4.3.5 StringGetOwnProperty) を持つ。
    `JsCloneValue::own_property` (NEW) はこの 2 つを返す (draft 8、r5a MIN-3)。§7.1 step 4 では wrapper は Type が Object なので String の
    `length` の枝ではなく Otherwise の枝 (`HasOwnProperty` が真 → `Get`) を通り、`{t: new String('ab')}` に key path `t.length` は Number 2
    (verified 2026-12-12 via `body IndexedDB-3 evaluate-a-key-path-on-a-value`)。index の property は valid な key path から引けない (§2.5 の
    identifier は数字で始まらない) ので観測されない。JSON の実装では wrapper は `'ab'` に開いて String の `length` の枝で同じ 2。
  - Array の要素 `element(&mut self, v, index) -> Option<Self::Value>` (hole は `None`) と、§7.4 の `seen` に入れる同一性の印
    `identity(&mut self, v) -> Option<Self::Identity>` (`Identity: Eq + Hash`。host は `ObjectId`。JSON の読み手は印なし — 保存された JSON は
    共有や循環する配列を持てない)。
  - 保存形式の側の問い `stored_as_object(&mut self, v) -> bool` (JSON の形が Object か。`key_path::storage_can_inject` だけが使う — D4)。
  - String の長さ `string_utf16_len()` (§7.1「the number of elements in value」— String の element は UTF-16 の code unit)、Array の長さ
    `array_length()` (`ToLength(Get(value, "length"))`)。
  - String の key の値 `string_key() -> Option<String>`。`None` は UTF-8 に写せない (unpaired surrogate を含む) String で、`convert_to_key`
    は `Invalid` を返す — **[VM-defined]**、`js_to_idb_key` の同じ制限 (`value.rs:135-150`) と同じで、受け手は `#11-idb-binary-key`。
  - Blob / File の属性 (`blob_size`・`blob_type`・`file_name`・`file_last_modified`、§7.1 step 4 の 4 つの branch)。
- **`Unsupported`**: §7.4 で binary の key になる値。crate の `IdbKey` に binary の variant が無い (`key.rs`) ので key にできない —
  **[VM-defined]**、受け手 `#11-idb-binary-key`。呼び出し側の扱い: add or put step 11 は DataError にせず (仕様では valid な key)、
  続く保存形式の guard が DataCloneError にする (D4)。cursor.update step 9.2 は不一致として DataError (`cursor_checks::check_cursor_update_key`。
  binary の kpk は binary の無い effective key と等しくなり得ない — draft 8、r5a IMP-2、D4)。index の key では record を足さない (JSON は
  binary を持たないので C では起きない)。配列の変換 (§7.4 の Array の枝) で要素に `Unsupported` と `Invalid` が混ざる時は `Invalid` が勝つ:
  `Unsupported` の要素の後も走査を続け、`Invalid` の要素があれば全体は `Invalid`、無ければ `Unsupported` (draft 8、r5a MIN-2。
  `[new Uint8Array(1), {}]` は `{}` が invalid type で invalid → add or put では 11.2 の DataError)。配列の入れ子の深さの上限 (`key.rs:24` の `MAX_KEY_DEPTH` = 64) を越えた配列は `Invalid` — base の host
  (`value.rs:27`) と crate (`util.rs:20`) にある同じ制限を 1 つにしたもので **[VM-defined]**。循環する配列 (clone は循環を持ち得る) は
  §7.4 step 2 の `seen` で invalid で、深さの上限も同じ `Invalid` を返すので観測は同じ。
- **2 つの実装**:
  - crate: `key_path::JsonReader` (NEW: `impl KeyPathValue`、`Value = &serde_json::Value`、`key_path.rs` の中)。null・boolean は `Other`、Date・Binary・Blob・File は無い
    (保存形式は guard を通った値だけ)。
  - host: `value::JsCloneValue` (NEW: `&mut VmInner` を持つ読み手) — `ObjectKind` の読みと own の data property の読み。JS の値を
    engine-independent な view にするのは marshalling で、host/ の責務 (Layering mandate の「JsValue↔Entity marshalling」と同じ類、先例は
    同じ file の `js_to_idb_key`)。step 10 の clone (accessor を持たない) にだけ使う — doc に書く。
- **4 つの経路が同じ algorithm を使う**:

  | 経路 | 仕様 | 読む相手 | 呼ぶ場所 | 結果の扱い |
  |---|---|---|---|---|
  | add or put | §4.5 step 11 (11.1 extract、11.4.2 check) | step 10 の clone (`JsCloneValue`) | host の呼び出しの場 (D4 の 3) | crate の `check_put_key_post` — 同期の DataError か key |
  | cursor.update | §4.9 update step 9.1・9.2 | step 8 の clone (`JsCloneValue`) | host の呼び出しの場 (D4) | crate の `cursor_checks::check_cursor_update_key` (NEW) — failure・invalid・不一致は同期の DataError |
  | put の時の index の key | §6.1 store a record step 5.1・5.2 | 保存する JSON (生成した key の注入の後) | 操作の中 — crate `index.rs:331` の `update_indexes_for_put` | invalid・failure・`Unsupported` はその index を飛ばす |
  | `createIndex` の既存の行 | §2.6 (index の record は store の値に key path を評価した結果) | 保存された JSON | 操作の中 — crate `populate_index` (`index.rs:511`) | 同上 |

  index の 2 つの経路の `extract_index_keys` (`index.rs:490`) は `key_path::extract_key(.., multi_entry)` を呼ぶだけになる (multiEntry の
  重複の除去は §7.4 の multiEntry の変換の中 — base の `sort` + `dedup` は消える。index の record は key の集合なので順は観測されない)。
- **消すもの** (One issue, one way。§5.3.1 の file の表と DoD (3) の grep): `ops::extract_key_from_value` (`ops.rs:17`) とその unit test
  (`:666`・`:672` — `key_path` の test に移す)、`util::resolve_path` (`util.rs:6`)、`util::json_to_idb_key` / `json_to_idb_key_depth` と
  `MAX_JSON_KEY_DEPTH` (`util.rs:17-46`)、crate `update_current` の中の照合 (`cursor.rs:345-354`)。`resolve_key` (`ops.rs:57`) は取り出した key
  を引数で受け、`extract_key_from_value` を呼ばない。残す JSON の関数は書く側だけ: `inject_key_into_value` / `set_path` (§6.1 step 1.1.3 の
  注入、操作の中) と `idb_key_to_json`。
- **残る差は保存形式だけ**: index の 2 つの経路は JSON (保存形式) を読む。`createIndex` の既存の行には clone が無く、put の時の index の
  key は生成した key の注入 (操作の中) の後の値から取るので、読む相手は保存形式しかない。algorithm は 1 つなので、結果が clone と違う
  値は保存形式が値を変えるものだけ — primitive wrapper (保存形式で primitive に開く。`{t: new String('ab')}` に key path `t` の index は
  clone なら invalid で record なし、JSON では key `'ab'`) と、同じ配列を 2 か所に持つ値 (`const t=[1]; {k:[t,t]}` の `k` は clone なら
  `seen` で invalid、JSON では同一性が失われて key が作られる)。受け手は既存の `#11-idb-structured-clone-storage` (保存形式を clone に忠実に
  する slot — 着地すれば同じ algorithm が忠実な値を読む)。新しい slot は要らない (draft 6 の §8 の提案は撤回)。
- **base の JSON の評価と結果が違う** (C-1 に乗せられない理由、verified 2026-12-12 — §10): base の `resolve_path` (`util.rs:6-15`) は
  `serde_json::Value` の `get(segment)` だけで、(1) String と Array の `length` を引けない、(3) 空の key path `""` を「値そのもの」に
  しない (`"".split('.')` が `[""]` を返し、名前が空の property を引く — §7.1 step 2 は値そのもの)。(draft 7 の (2)「配列を index の
  segment (`a.0`) で引けない」は外した — `a.0` は valid な key path ではなく (§2.5 の identifier は IdentifierName、verified 2026-12-12 via
  `body IndexedDB-3 valid-key-path`)、base の `createIndex` は `is_valid_key_path` (`index.rs:577`、呼び出し `object_store.rs:832`) で
  SyntaxError を投げるので評価に届かない — r5a IMP-1。番号は draft 7 の引用と合わせて (1)・(3) のまま。) base のコードで確かめた例
  (`resolve_path` は `util.rs:6-15`、index の取り出しは `extract_index_keys` `index.rs:490-507`、add or put の取り出しは
  `extract_key_from_value` `ops.rs:17-21`): index の key path `s.length` に `{s: 'abc'}` → base は `"abc".get("length")` が `None` で record
  なし、仕様は key 3。index の key path `''` に値 `'v'` → base は `"v".get("")` が `None` で record なし、仕様は key `'v'`。store の key path
  `s.length` (generator なし) に `put({s: 'abc'})` → base は `None` で 11.4.1 の DataError、仕様は key 3 (どちらの key path も
  `is_valid_key_path` が真)。`KeyPathValue` の JSON の実装に仕様の algorithm を当てると、この 2 つで index の key と add or put の結果が
  変わる (X20・X15 (vi))。base と同じ結果を出すには仕様に無い分岐を algorithm に足すことになり、C-2-ops で消すための分岐を C-1 に足すことになる。
- **置き場: C-2-ops の中の 2 つの commit の群 (KP-1 → KP-2、その後に群 R — §5.3.1)** (PM 1756 の問い「2 段に分けると review しやすいか」への答え):
  - **群 KP-1 (crate と、JSON の実装の差し替えで期待値が変わる `elidex-js` の test)**: `key_path.rs` (algorithm・`KeyPath`・`KeyPathEval`・
    trait・JSON の実装・unit test)、`elidex-js` の X20 と X15 (vi) の `s.length` (draft 8、r5a MIN-4 — draft 7 の「crate だけ」は不正確)、index の 2 つの経路を
    `extract_key` に、`resolve_key`・`update_current`・C-1 の `check_put_key_post` の JSON の取り出しを `extract_key` に置き換えて (結果の `Failure` / `Invalid` /
    `Unsupported` を base の `None` と同じに扱う — この群の中だけの形)、消すものを消す。振る舞いの変化は上の (1)・(3) だけ (X20 と、
    add or put / cursor.update の JSON の上の同じ 2 つ)。
  - **群 KP-2 (host)**: `value::JsCloneValue` (とその `elidex-js` の unit test の表 — §6)、`value_to_json` の分割、add or put と cursor.update を clone の上の評価に (D4 の 1〜5 の
    順、guard の移動)、`cursor_checks::check_cursor_update_key`、`update_current` と `resolve_key` から取り出しを外す、`value.rs` の module doc。
  - 各群の終わりで build と test が通る (commit の境界)。PR の説明は 2 つの群を別に並べる (§5.3.1 の DoD (2) の群とそろえる)。
  - C-1 に置かない: C-1 は振る舞いを変えない組み替え (§5.2) で、群 KP-1 は上の (1)・(3) を変える。**[測定: base `util.rs:6-15` を読んだ]**
  - key path だけの PR にはしない (PM 2771 の分け方でも、検査の列の修正は C-2-ops に丸ごと入る): (i) 群 KP-2 は PM 1752 が C-2-ops に置いた add or put の修正の群と同じ検査の列 (clone → 検査し直し → step 11 →
    guard) の書き直しで、PR を分けるとその列の修正が 2 つの PR にまたがる。(ii) 群 KP-1 だけを先の PR にすると、add or put と
    cursor.update の期待値 (X15・X19) が JSON の上の評価と clone の上の評価で 2 回変わる。(iii) 2 つの群の分け目で PM 1756 の 2 段の
    読みは 1 つの review の中で得られる。**[設計原則: One issue, one way (1 つの検査の列の変更は 1 回)。PM 1752 (add or put の修正は C-2-ops)]**
- **key path の文法の検査も crate の 1 つ** (**PM 1758 補正**、draft 8): §4.4 createObjectStore step 5「If keyPath is not null and is not
  a valid key path, throw a "SyntaxError" DOMException」(verified 2026-12-12 via `body IndexedDB-3 dom-idbdatabase-createobjectstore`) を
  base は行わない — host の `parse_create_store_options` (`database.rs:92-133`) は keyPath を文字列にして検査せず、`{keyPath: 'a.0'}` の
  store を作る。C-2-ops は `createIndex` が既に呼ぶ crate の `index::is_valid_key_path` (crate `index.rs`、§2.5 valid key path の string の形) を
  `parse_create_store_options` の中で呼び、偽なら SyntaxError を投げる (呼び出しの場は 1 つ)。位置は step 5 の順: options の 2 つの
  member (keyPath・autoIncrement) を読んだ後 (dictionary の変換は method の step より先なので、検査で autoIncrement の読みを飛ばさない)、
  step 6 の ConstraintError と step 8 の InvalidAccessError (draft 9 でどちらも backend の `create_object_store` の中 — 下) の前。step 2・3
  (`upgrade_txn_for`) は今どおり先。sequence の keyPath (NotSupportedError、`#11-idb-compound-index-keypath`) は変えない。期待値が変わる (X21、
  §5.3.1 の DoD (2) の add or put の群)。**[仕様: §4.4 createObjectStore step 5、§2.5。設計原則: Layering mandate (文法は crate)、One issue,
  one way (`createIndex` と同じ関数)]**
- **identifier は ECMAScript IdentifierName そのもの** (draft 9、R5-IMP-1): §2.5「An identifier, which is a string matching the
  IdentifierName production from the ECMAScript Language Specification」(verified 2026-12-12 via `body IndexedDB-3 key-path-construct`)。
  base の `is_identifier` (`index.rs:584-591`) は `[A-Za-z_$][A-Za-z0-9_$]*` の ASCII の近似で (doc `:574-576`)、C-2-ops が `createObjectStore` に
  足す検査は、base が作る `{keyPath: 'café'}` / `{keyPath: '名前'}` の store を SyntaxError にする — core の supported surface の新しい失敗。
  C-2-ops は `is_identifier` を ECMA-262 §12.7.1 Identifier Names の production にする (verified 2026-12-12 via `body ecma262 prod-IdentifierName`・
  `heading ecma262 12.7.1`): IdentifierName = IdentifierStart IdentifierPart*、IdentifierStart = IdentifierStartChar | `\` UnicodeEscapeSequence、
  IdentifierPart = IdentifierPartChar | `\` UnicodeEscapeSequence、IdentifierStartChar = UnicodeIDStart | `$` | `_`、IdentifierPartChar =
  UnicodeIDContinue | `$` (今の版は ZWNJ / ZWJ を production に書かない — Unicode の ID_Continue が含む。crate は IdentifierStartChar /
  IdentifierPartChar の判定を引数で受け (下の「文字の分類は引数」)、host が渡す elidex-js の lexer の述語 (`lexer/ident.rs:11-18`) が
  `$`・`_`・U+200C / U+200D を明示して受ける — 表の版に依らない。draft 11、PM 1763)。**[仕様: IDB §2.5、ECMA-262 §12.7.1]**
  - **key path の中の `\uXXXX` / `\u{…}`**: 文字列の中の escape の列 (backslash・`u`・16 進) は production の `\` UnicodeEscapeSequence
    (`u` Hex4Digits | `u{` CodePoint `}`、CodePoint は MV ≤ 0x10FFFF — verified 2026-12-12 via `body ecma262 prod-UnicodeEscapeSequence`・
    `prod-CodePoint`) として受ける。ただし §12.7.1.1 Static Semantics: Early Errors (verified 2026-12-12 via `body ecma262
    sec-identifier-names-static-semantics-early-errors`) のとおり、escape の表す code point が先頭なら IdentifierStartChar、それ以外なら
    IdentifierPartChar に当たらなければ偽 (`'\u0061'` は真、`'\u0030'` は偽、`'a\u0030'` は真、surrogate を表す escape は偽)。
    escape の文法 (`u` Hex4Digits / `u{` CodePoint `}` の読みと MV) は crate が持ち、表す code point の判定は列の文字と同じ引数で行う:
    先頭なら `is_id_start`、それ以外なら `is_id_continue` に渡す (draft 11、PM 1763)。surrogate の MV (0xD800〜0xDFFF) は `char` に
    ならない (`char::from_u32` が `None`) ので、引数に渡す前に偽。lexer の identifier の中の `\u` の扱い (`lexer/ident.rs` の読み) は
    lexer のもので、C-2-ops は触らず、crate はそれを呼ばない — 共有するのは文字の分類の 2 つの述語だけ。
    **Early Errors を当てるのは解釈で、根拠の段は (2) 設計原則** (draft 10、r6): IDB §2.5 は「matching the IdentifierName production」としか
    言わず、ECMA-262 も production との一致と early error の検出を別の段に置く (§11.1.6 ParseText step 2「Attempt to parse … and analyse the
    parse result for any early error conditions」、step 4 は両方が通った時だけ Parse Node を返す — verified 2026-12-12 via `body ecma262
    ParseText`) — IDB は ParseText を呼ばないので、仕様の文は Early Errors を key path に当てるとも当てないとも言わない (沈黙)。ECMA-262 の
    文で支える案は取らない (上の分離があるので、支える文が無い)。設計原則で決める: ECMAScript が IdentifierName として受けない列
    (`'\u0030'` は ParseText で SyntaxError) を key path の identifier として受けない方が、§2.5 が ECMAScript の識別子の概念を借りる意図に
    忠実 (Ideal over pragmatic の spec-faithful)。escape は**検査だけ**で読み替えない: §7.1 の evaluate
    step 3・4 は strictly split した identifier をそのまま property の名前に使う (`HasOwnProperty(value, identifier)`、verified 2026-12-12 via
    `body IndexedDB-3 evaluate-a-key-path-on-a-value`) ので、key path `'\u0061'` は 6 文字の名前の property を引き、`a` を引かない。
    `key_path` の algorithm (D10) は escape を解かない。**[仕様: IDB §2.5・§7.1 step 3・4 (escape の受理と読み替えない事)。設計原則: Ideal
    over pragmatic (§12.7.1.1 の Early Errors を当てる事 — 仕様は沈黙)]**
  - **XID と ID の差 (仕様に対する欠陥として名指す)**: Unicode の判定は elidex-js の lexer の述語そのもの (host が渡す — 下の
    「文字の分類は引数」) で、それは `unicode-ident` (`Cargo.lock:6354`、1.0.27、Unicode 18.0) の `is_xid_start` / `is_xid_continue` を
    使う。ECMA-262 の UnicodeIDStart /
    UnicodeIDContinue は ID_Start / ID_Continue で、XID_* は NFKC の閉包のために少数の code point を外す (約 20 — 例と測り方は §8)。
    XID の述語を使う場は 3 つ: elidex-js の lexer (`crates/script/elidex-js/src/lexer/ident.rs:13`・`:18`)、regexp の parser
    (`crates/script/elidex-js/src/regexp/parser.rs:17`・`:550`)、C-2-ops が足す IDB の `is_identifier` (verified 2026-12-12 via
    `git grep -n -w 'is_xid_start\|is_xid_continue' af1b0b1d -- crates`)。この差は 3 つに共通の欠陥で、IDB だけで直さない (直すなら 3 つを
    同時に — One issue, one way)。C-2-ops の後は 3 つの場が lexer の 2 つの関数 (`is_id_start` / `is_id_continue`) を共有するので、直す
    場所はその 2 つだけになる (§5.3.1 の DoD (4))。受け手は登録済みの slot `#11-xid-vs-id-identifier-predicate` (**PM 1760**: open、Owner VM P4、
    Re-eval 2027-01-15 — §8)。**[設計原則: One issue, one way (lexer・regexp と同じ述語)]**
  - **文字の分類は引数、文法は crate** (draft 11、**PM 1763** の (B)): crate は `index::is_valid_key_path` に文法だけを持つ — 空の列は
    真、それ以外は `.` で分け、各 segment が IdentifierName か (`is_identifier`: IdentifierStart IdentifierPart*、`\` UnicodeEscapeSequence の
    読みと §12.7.1.1 の当て方 — 上)。IdentifierStartChar / IdentifierPartChar の判定は引数で受ける。形は 2 つの `fn(char) -> bool`:
    `is_valid_key_path(path: &str, is_id_start: fn(char) -> bool, is_id_continue: fn(char) -> bool) -> bool` (`is_identifier` も同じ 2 つを
    受ける)。trait にしない理由: 渡すものは状態の無い 2 つの関数で、lexer に既にある関数をそのまま渡せる — 新しい型 (trait と host の
    unit struct の impl) は要らない。2 つの引数を取り違える危険は unit test が拾う (start と continue が違う ASCII の分類で `'0a'` が偽・
    `'a0'` が真 — §5.3 の file の表)。host の 2 つの呼び出しの場 (`createIndex` の `object_store.rs:832` と C-2-ops で NEW の
    `createObjectStore` の `parse_create_store_options`) は elidex-js の lexer の `is_id_start` / `is_id_continue`
    (`crates/script/elidex-js/src/lexer/ident.rs:11-18`) を渡す。今の可視性は `is_id_start` が private (`:12`)、`is_id_continue` が
    `pub(super)` (`:17`)、module `ident` は private (`lexer/mod.rs:12`)、`lexer` は crate の中で private (`lib.rs:79`) — C-2-ops は 2 つの関数を
    `pub(crate)` にし、`lexer/mod.rs` で `pub(crate) use ident::{is_id_continue, is_id_start};` と出す (module `ident` は private のまま)。
    regexp の parser (`regexp/parser.rs:17` の private な `is_id_start` と `:550` の `unicode_ident::is_xid_continue`) も同じ 2 つを呼び、
    parser の `is_id_start` (`:15-18`) は消す。regexp の group name の振る舞いは変わらない: RegExpIdentifierPart は IdentifierPartChar を
    引き (verified 2026-12-12 via `body ecma262 prod-RegExpIdentifierPart`・`prod-IdentifierPartChar`)、`:550` は非 ASCII の枝
    (`:545`) の中で、その前の腕 (`:540`) が name が空でない時の U+200C / U+200D を先に取るので、`:550` には `$` (ASCII) も
    ZWNJ / ZWJ も届かない (r7 MINOR-1 で理由を差し替え)。これで lexer の 2 つの関数を直せば 3 つの場が
    同時に直る (上の「XID と ID の差」)。`elidex-indexeddb` は `unicode-ident` に依存しない — draft 9 の root `[workspace.dependencies]`
    への移動と 2 つの `Cargo.toml` の変更は取り下げ。**[設計原則: 新しい型を足す前に既存の抽象 (lexer の関数を渡す)、One issue, one way
    (分類の述語は 1 組)、Layering mandate (文法は crate、分類の受け渡しは host)]**
  - **呼び出しの場は 2 つ**: `createIndex` (既存、host `object_store.rs:832`) と `createObjectStore` (C-2-ops で NEW、`parse_create_store_options`)。
    どちらも同じ `is_valid_key_path` に同じ lexer の 2 つの述語を渡し、`createIndex` も非 ASCII の identifier を受けるようになる (base は SyntaxError — 期待値が変わる、
    §5.3.1 の DoD (2))。**[仕様: §4.5 createIndex step 7 と §4.4 createObjectStore step 5 は同じ「valid key path」を引く (verified 2026-12-12 via `body IndexedDB-3 dom-idbobjectstore-createindex`)。設計原則: Layering mandate]**
- **step 6 (ConstraintError) は step 8 (InvalidAccessError) より先** (draft 9、R5-MIN-1): §4.4 createObjectStore は step 6「If an object
  store named name already exists in database throw a "ConstraintError"」、step 8「If autoIncrement is true and keyPath is an empty string or
  any sequence …, throw an "InvalidAccessError"」の順 (verified 2026-12-12 via `body IndexedDB-3 dom-idbdatabase-createobjectstore`)。base は
  step 8 の検査を host の `parse_create_store_options` (`database.rs:124-131`) で、step 6 の検査を後の crate の
  `create_object_store` (`backend.rs:245-255` の重複の検査) で行い、`createObjectStore('existing', {keyPath: '', autoIncrement: true})` は
  仕様の ConstraintError でなく InvalidAccessError になる。C-2-ops は step 8 の検査を host から外し、crate の `create_object_store` の重複の検査
  (`:245-255`) の後・`INSERT` (`:257-260`) の前に `BackendError::InvalidAccessError` (既存の variant、`backend.rs:70`) として置く — backend の
  書き込みの位置は動かさない。step 5 (SyntaxError) は host の `parse_create_store_options` に残り、backend の呼び出しより前なので 5 → 6 → 8
  の順になる。上限の検査 (`MAX_STORES`、`:231-243`、VM-defined の ConstraintError) は今どおり重複の検査の前。**[仕様: §4.4
  createObjectStore step 6・8。設計原則: Layering mandate (method の step の順は crate)]**
- C-2-ops の大きさへの効き: §5.3.1。

**[仕様: Indexed Database API 3.0 §7.1、§7.2、§7.4、§4.5 add or put step 11、§4.9 update step 9、§6.1 store a record step 5、§2.6。
設計原則: Layering mandate (仕様の algorithm は engine-independent な crate、host/ は JS の値の読みの marshalling だけ)、One issue, one way
(評価と変換の実装を 1 つに)]**

---

## §5. 実装 — C-1・C-2-upgrade・C-2-ops・C-2-queue・C-3 (PM 1738 の分割 C、PM 2771・2784)

### 5.1 順と共通の約束

- **順** (PM 2771・2784): **conv-root** → **C-2-ops** → **C-2-queue** → **C-3** → PR-0b。**C-2-upgrade** は C-2-queue の前ならいつでもよく、conv-root・C-2-ops に依らない。PR-0a はどれとも並行 (§2.3)。prereq B・**C-1**・VM-P4 Slice F は
  着地済み、prereq A は PM 1742 で撤回。
  - **conv-root** (この plan の外の小さな PR、PM 2771、branch `idb-value-roots`): IndexedDB の値の変換の root の置き方を、既存の `push_stack_scope` / `push_temp_root` に
    揃える。C-2-queue の前提 (その start の task が変換を呼ぶ)。C-2-ops と同じ file (`request.rs`・`value.rs`・host の `cursor.rs` の `commit_iteration`) を触るので、C-2-ops より
    先に入れる。PM 2771 はその PR を赤い test での再現の後に置く。再現しなければ PR は無く、結果を PM に返して C-2-ops はそのまま始める — その時 X27 は、変換の中の割り当ても
    対象に含める。
  - **C-2-upgrade → C-2-queue の理由** (E-ii): upgrade の transaction の見え方は、`BEGIN` が呼び出しの場にある今の main でも単独で直せる欠陥で、C-2-queue は直った形 (`IdbUpgrade { txn_id }`、`Inactive` での
    作成) の上に start を動かすだけになる。
  - C-2-ops → C-2-queue の理由: C-2-ops は「1 つの操作が何をして何を返すか」、C-2-queue は「いつ、どの順で走るか」。C-2-ops は今の実行の時点
    (呼び出しの場) のまま正しく、C-2-queue は確定した操作を記録して後で走らせるだけになる。どちらも単独で `main` に載る (§5.3 の表)。
- **C-2-ops → C-2b** (**PM 1758 補正** — §7 Q5 の (B)。前提は crate の `convert_to_key` を持つ C-2-ops): C-2b は生きた JS の値の上の §7.4 (明示の key の変換
  `value::js_to_idb_key`、`get` / `delete` / key range / `continue` 等の引数) を crate の `key_path::convert_to_key` に寄せ、host の
  `js_to_idb_key` を消す slice で、着手前に自分の `/elidex-plan-review` を通る (入力は §7 Q5 の費用の分析)。C-2-queue / C-3 / PR-0b との前後は
  PM 1758 補正が決めていない (PR-0b の前提は C-3 だけ)。C-2b の DoD の 1 行: `git grep -n -w js_to_idb_key -- crates` が 0 件 (対照: 同じ式が
  C-2-ops の head で hit する — C-2-ops は `js_to_idb_key` を触らないので base と同じ hit の見込み。base `af1b0b1d` では定義を含め 16 行、
  verified 2026-12-12。base `8e4a8d1ab` でも 16 行、verified 2026-12-23 via 同じ式。0 件の判定は C-2-ops の head でこの hit を同じ式で確かめてから読む)。各 PR は着手前に `/elidex-plan-review` を通る (この plan の節
  §5.2〜§5.4 を対象に)。各 commit の前に `cargo fmt --all`。test は `cargo test -p elidex-js --all-features` と
  `cargo test -p elidex-indexeddb --all-features`。
- **CI の列に入れる前の検査** (PM 2209・2250 (1)、CLAUDE.md の Push 前): `elidex-js` を変える branch は、上の test に加えて、次を手元で緑にする:
  **default features の clippy** (`cargo clippy -p elidex-js -- -D warnings`)、**default features の rustdoc**
  (`RUSTDOCFLAGS="-D warnings" cargo doc --locked -p elidex-js --no-deps --document-private-items`)、`mise run ci`。`mise run doc` は `--all-features` なので、default features で
  だけ切れる doc link を見ない (CI の `feature-profiles` job がこの構成を持つ)。
- どの PR の後にも strangler は残らない: C-1 の後は全 request が 1 つの入口を通り実行の時点が 1 つ (作成の場)、C-2-ops の
  後は key path の評価と失敗した操作の届け方が 1 つずつ、C-2-queue の後は全 transaction が 1 つの占有の順を通り、C-3 の後は全 open / delete が 1 つの connection queue を通る。各 PR の後に残る仕様との差は
  各節の「後に残るもの」に受け手 (次の PR) と一緒に書いた。
- **C-2-queue の `open_step` は棄却した (A) ではない** (r2 の R2-MIN-13): (A) は connection queue の代わりに新しい表と後始末の場所
  (`lifecycle.rs` / prune / 差し替え) を持つ暫定の排他の機構だった (§9)。`open_step` は新しい表も後始末の場所も持たない — 状態は既存の
  request の entry の field、後始末は entry を消す既存の経路と差し替えの既存の reset (K4×K7) だけ (unbind と差し替えの削除の呼び出しは、消す前に要求された削除を行うもので、状態の後始末ではない — D6)、占有の規則も D1 の
  `next_occupant` の 1 つ。C-3 で `conn_queue` に替わることは §5.4 の file の表と DoD (3) の grep (0 件、対照は C-2-queue の head) が固定する。判定 (`decide_open`)・`IdbDeleteStep`・upgrade の start はそのまま残る。C-3 を分けることに
  なった場合、`open_step` の除去は connection queue を着地させる最初の slice に入れる (open の判定を受ける先が着地する
  slice — 受け手の無い間に消すと C-2-queue の範囲 (D5) が欠け、受け手の後に残すと strangler になる)。C-3 は省けない: PR-0b は C-3 の後の
  main から切る (PR-0 plan §5.1、§2.2 の経路の層 2 の側は C-2-queue が閉じ、「他の接続が閉じるのを待つ」を C-3 が足す)。PR-0b が進まない間も C-3 を後に回す理由にはならない — 順は §2.3。
  **[設計原則: One issue, one way (strangler を残さない)、Phase design is not a shortcut license]**
- **C-2-ops と C-2b の間の §7.4 の 2 つの実装は strangler ではない** (PM 1758 補正): C-2-ops の後、§7.4 の実装は crate の `convert_to_key`
  (clone と JSON) と host の `js_to_idb_key` (生きた値) の 2 つになる。`open_step` (上の箇条) と同じく、消す slice (C-2b) と
  消すことの検査 (C-2b の DoD の grep、対照は C-2-ops の head) を名指して 1 PR 分に区切った中間で、「どちらで書くか」の決定は残らない — 新しい
  §7.4 の呼び出しは C-2b までに足さず、足すなら crate の `convert_to_key`。C-2b を C-2-ops に入れない理由は §7 Q5 の費用 (getter を走らせる
  失敗し得る読みと、crate の algorithm の中で user の code と GC が走る新しい軸)。**[設計原則: One issue, one way、PM 1758 補正]**
- 行数 (今): §5.2 と §5.4 の表は verified 2026-12-12 via `wc -l` (base `af1b0b1d`)、§5.3 の表は verified 2026-12-23 via `wc -l` (base `8e4a8d1ab`)。

### 5.2 C-1 — request の実行の入口を 1 つにする (振る舞いを変えない組み替え) — **着地済み (#1061 `444c9f960`)**

(以下は着手の時の文のまま。着地した形との差は §5.3 の「C-1 の review から受け取る入力」。)

- **範囲**: `RequestOperation` (D4。cursor を開く・反復・update / delete の variant を含む) と、`request::async_execute` を操作の入口に
  すること。request の native の 13 か所を寄せる。crate の cursor の作成と位置の読みの分割 (`IdbCursorState::new`・`position_first`)、
  同期の DataError の検査の crate への移動 (`ops::check_put_key_pre` / `check_put_key_post`、呼び出し点と中身は base と同じ — D4)。pin の test (今の振る舞いの記録)。振る舞いの変更は無い。
- **file**:

  | file | 何をするか | 行数 (今) |
  |---|---|---|
  | `crates/dom/elidex-indexeddb/src/request_op.rs` (NEW) | `RequestOperation` と `execute`、unit test | — |
  | `crates/dom/elidex-indexeddb/src/ops.rs` | `check_put_key_pre` (NEW、step 6・7) と `check_put_key_post` (NEW、step 11 の base が同期に投げていた枝) (backend に触れない検査)、`resolve_key` から検査を外す、unit test | 722 |
  | `crates/dom/elidex-indexeddb/src/cursor.rs` | `open_store_cursor` / `open_index_cursor` を `IdbCursorState::new` と `position_first` に置き換え (2 つの open の行の取得の重複を 1 つにする)、unit test の置き換え | 980 |
  | `crates/dom/elidex-indexeddb/src/lib.rs` | module の公開 | 27 |
  | `crates/dom/elidex-indexeddb/src/transaction.rs` | `mod tests` に X4 (draft 3 で置き場を決めた) | 332 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/request.rs` | `async_execute` を操作の入口に、結果の変換 | 394 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/object_store.rs` | 9 か所を `RequestOperation` に、`:288-301` の検査を `check_put_key_pre` に (同じ位置 — clone の前)、clone の後に `check_put_key_post`。古い節番号の comment を直す: `:279` と `:315` の「§10.2.4」(Indexed Database API 3.0 の §10 は Accessibility considerations — add or put は §4.5、verified 2026-12-12 via `heading IndexedDB-3 10` と `dfn IndexedDB-3 'add or put'`) を「§4.5 add or put step 6・7」/「step 11」に、`:255` の「(§6.1)」(§6.1 は Object store storage operation = store a record — `heading IndexedDB-3 6`) を「§4.5 add or put (記録は §6.1 store a record)」に | 904 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/index.rs` | 1 か所と cursor を開く 1 か所 | 456 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/cursor.rs` | `create_cursor` が位置なしの cursor 状態を受ける、反復 3 か所と update / delete の 2 か所 | 694 |
  | `crates/script/elidex-js/src/vm/tests/tests_indexeddb_scheduling.rs` (NEW) | pin の X0・X1 (base)・X7 (base) | — |
  | `crates/script/elidex-js/src/vm/tests/mod.rs` | 1 行 | 221 |

- **DoD**: (1) host の request の native (`object_store.rs`・`index.rs`・`cursor.rs`) に crate の `ops` / `cursor` の **関数** の呼び出しが
  残らない (cursor の反復の実行の置き場は `RequestOperation::execute` — D4)。確かめ方:
  `git grep -n -P 'elidex_indexeddb::(ops|cursor)::[a-z_]+\(' -- crates/script/elidex-js/src/vm/host/indexeddb/object_store.rs crates/script/elidex-js/src/vm/host/indexeddb/index.rs crates/script/elidex-js/src/vm/host/indexeddb/cursor.rs`
  が 0 件、かつ `git grep -n -P 'use elidex_indexeddb::(ops|cursor)\b' -- <同じ 3 file>` が型だけの import (`cursor::{CursorDirection, CursorSource}`)
  と 2 つの検査の関数 (`ops::{check_put_key_pre, check_put_key_post}`) だけ。1 つ目の式は backend に触れない 2 つの検査の関数を除く —
  式の `[a-z_]+` を `(?!check_put_key_(pre|post)\b)[a-z_]+` にする (r2 の R2-MIN-1。検査の関数は D4・D7 で呼び出しの場に置くと決めたもの)。
  対照: 1 つ目の式は base `af1b0b1d` で 18 件 (`ops::` と、cursor の `open_store_cursor`・`open_index_cursor`・`continue_cursor`・
  `advance`・`continue_primary_key`・`update_current`・`delete_current` — verified 2026-12-12)。(2) 既存の `tests_indexeddb*.rs` (着手の時は 5 file、draft 14 の時点で 7 file) と
  upgrade の test が期待値を変えずに緑。(3) crate の `RequestOperation::execute` が今の `ops::*` / `cursor::*` と同じ結果を返す unit test、
  `check_put_key_pre` / `check_put_key_post` の表 (C-1 は base と同じ枝 — step 6・7 と 11.4.1)。(4) pin の X0・X1・X4・X7・X15 (呼び出しの場の版)・X16 (base) が base の振る舞いを
  記録して緑。
- **test**: X0、X1 (base の期待値: 2 つ目の `db.transaction()` が例外)、X4 (crate)、X7 (base の期待値: open が error)、X15 (呼び出しの場の
  版)、X16 (base の振る舞いの記録)、crate の `RequestOperation` と `check_put_key_pre` / `check_put_key_post` の表。
- **`vm/lifecycle.rs` / prune**: 触らない (§2.3)。PR-0a と並行。
- **大きさ**: 約 800〜850 行 (crate 約 300、host の寄せ替え約 300、pin の test 約 200〜250)。crate の `cursor.rs` (980) は実装の後の
  `wc -l` が 1000 を超えるなら、cursor の作成と反復の seam で standalone の split を先に出す (§5.5)。
- **後に残るもの**: 実行の時点は作成の場だけ (C-2-queue が記録を足す)。key path の評価は base の JSON の `extract_key_from_value` /
  `resolve_path` のまま — crate の `key_path` (D10) は base と結果が違う (String / Array の `length`・空の key path)
  ので C-1 に乗せず、C-2-ops の群 KP-1 が持つ。

### 5.3 C-2 — upgrade の見え方 (C-2-upgrade)、操作の結果 (C-2-ops)、backend の占有の順 (C-2-queue)

**2 つの PR に分ける** (**PM 2771**、§7 Q7 の (B)。理由: C-2 は軸の違う 2 つの仕事 — 1 つの操作の結果と、操作が走る順 — で、合わせると約 2050〜2350 行。
CLAUDE.md「Edge-dense work = multi-PR program」)。**各 PR は単独で `main` を正しく保つ**: 途中の形・次の PR だけが使う項目を残さない。

**さらに C-2-upgrade を切り出す** (E-ii、**PM 2784**): C-2-queue が 1200 行を越える見込みになったため (§5.3.0・§5.3.2 の「大きさ」)。

どちらが持つか (C-2-upgrade が持つのは X26 の 2 つの点と X10 (c) だけ — §5.3.0):

| 項目 | C-2-ops | C-2-queue |
|---|---|---|
| R-1 (X22) | 全部 | — |
| R-2 (X23) | 全部 | — |
| R-3、active / inactive (X24) | 機構・期待値 | test の組み立てだけ (期待値は同じ) — 操作が start の task で走るので、表を落とす時点を動かす |
| R-3、committing (X25) | 機構・(i)(ii) | (i) の組み立て、(iii) 待ちの版。機構は変えない (配送の枝が 1 つ) |
| X29・X15 (iv)〜(viii)・X19〜X21、crate `key_path` | 全部 | — |
| X15 (i)(ii) | (ii) の hook を own の getter に | そのまま緑 |
| X15 (iii) (待ちでも同期) | — (待ちが無い) | 全部 |
| X0・X1・X7・X16 | base の pin のまま緑 | 反転 |
| X30 (配送と abort の途中の収集)・X36 (変換の後の検査し直し) | 全部 | そのまま緑 |
| X2・X3・X5・X6・X8〜X14・X17・X18・X27・X28・X31〜X35 | — | 全部 (X10 (c) は C-2-upgrade の test に start の後の版を足す) |
| X26 | — | start の task の後の点を足す |
| X4 (C-1 の crate の pin) | そのまま緑 | そのまま緑 |
| `c1_put_…`・`c1_add_…` | hook を own の getter に。**期待値は同じ** (NotFoundError → abort): 削除はまだ呼び出しの場で走る | **期待値が変わる**: put は成功し、削除は transaction の後 (X28 (ii)) — 削除が占有の順に入るから |
| clone の後の metadata の読み直し・`failed_request` | 残す (上の経路がまだある) | 消す (経路が無くなる) |

C-2-ops の X19〜X25・X29・X36 は同時に生きる 2 つの transaction を使わず、C-2-queue の後は同じ test が記録 → start の経路を
通って同じ期待値を出す。

#### 5.3.0 C-2-upgrade — upgrade の transaction を `upgradeneeded` まで見せない

- **前提**: なし。今の main (base `8e4a8d1ab`) の上で単独で完結し、conv-root・C-2-ops に依らない。C-2-queue の前に着地する。
- **範囲** (D5 の「見えない」の箇条。`BEGIN`・version の書き込み・versionchange の送出の時点は変えない):
  - `create_upgrade_transaction` は entry を `Inactive` で作る (§5.7 step 5)。`native_idb_open` は request の `result`・`transaction` に書かない。
  - `PendingTask::IdbUpgrade` は `{ txn_id, old_version, new_version }` — `request_id` を **置き換える** (両方は持たない)。request は entry の `upgrade_request` から引く。
  - `dispatch_idb_upgrade` は、entry が無いか `Finished` なら何もしない。そうでなければ §5.7 step 10.1 (`result` = connection)・10.2 (`transaction`)・10.3 (done)・10.4 (active) を書いてから
    `upgradeneeded` を出し、今の `run_post_dispatch` が 10.6 (inactive と commit) を行う。
  - **途中の形が安全な理由**: `Inactive` の entry を checkpoint の cleanup は触らない (`cleanup_pending` が立たない — K5)。`Finished` でないので (j.2b) が root にし、`upgrade_request` と `db` を trace する —
    request が `result` を持たない間も connection は生きる。request は Pending なので `result` の getter は InvalidStateError を投げる。差し替えでは `abort_pending_idb_requests` が Done + AbortError にする。
- **file**:

  | file | 何をするか | 行数 (今) |
  |---|---|---|
  | `crates/script/elidex-js/src/vm/host/indexeddb/factory.rs` | `create_upgrade_transaction` の state と doc (「Active from creation」)、`native_idb_open` の request への書き込みの除去、`dispatch_idb_upgrade` の引数と step 10.1〜10.4 | 411 |
  | `crates/script/elidex-js/src/vm/host/pending_tasks.rs` | `IdbUpgrade` の field と doc、`execute_task` の arm | 642 |
  | `crates/script/elidex-js/src/vm/gc/roots.rs` | `IdbUpgrade` の arm を `txn_id` の側 (`IdbCommitDone` / `IdbAbortDone` と同じ arm) に移す | 580 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/mod.rs` | `IdbRequestState::transaction` の doc (書かれる時点) | 390 |
  | `crates/script/elidex-js/src/vm/tests/tests_indexeddb_upgrade.rs` (NEW) | X26 (2 つの点)・X10 (c) | — |
  | `crates/script/elidex-js/src/vm/tests/mod.rs` | 1 行 | 253 |

- **DoD**: (1) X26 の「`open()` の直後」と「handler の中」(listener 2 つの版を含む)、X10 (c) が緑。直しの前に新しい期待値で落ちることを見るのは「`open()` の直後」と X10 (c) の 2 つの版で、
  「handler の中」(listener 2 つの版を含む) は今も通る pin — 直した後も通ることを確かめる。(2) 既存の test が緑。期待値が変わる test があれば、
  従う仕様の step (§5.7 step 5・10.1〜10.6、§2.8.1) を comment と PR の説明に引く。(3) `IdbUpgrade` に `request_id` が残らない (review で variant の定義を見る)。C-2-queue だけが使う項目
  (`run_next_task`・`start`・`seq`) を足さない。(4) §5.1 の検査が緑。
- **`vm/lifecycle.rs` / prune**: 触らない。
- **大きさ**: 約 200〜250 行 (host 約 80、test 約 120〜170)。
- **review**: code の review gate は置かない — PM が差分を読み、その後 Codex の review を 1 回 (PM 2784)。
- **後に残るもの**: `BEGIN` は呼び出しの場のまま (X7 — C-2-queue)。open の `success` が `complete` と同じ task で出ること (`#11-vm-idb-upgrade-open-success-same-task`、§8) は変えない。
- **閉じる slot**: `#11-idb-upgrade-transaction-exposed-before-upgradeneeded` (Owner CI/tools — §8)。

#### 5.3.1 C-2-ops — 操作の結果を仕様に合わせる

- **前提**: conv-root (同じ file、§5.1)。C-1 は着地済み。
- **範囲**: D10 の全部 (crate の `key_path`・host の `JsCloneValue`・4 つの経路・JSON の評価の関数の除去・key path の文法と文字の分類・`createObjectStore`
  の step の順)、D4 の add or put の (a)〜(c) と clone の上の step 11・guard の移動・script を走らせない JSON の写し、D4 の R-1〜R-3、
  `continuePrimaryKey` の検査の順 (X29)。**実行の時点は変えない** — 操作は今と同じく呼び出しの場で走る。
- **commit の群** (各群の終わりで build と test が通る): **KP-1** (crate の algorithm と JSON の経路) → **KP-2** (host、clone の上の評価、JSON の写し) →
  **R** (R-1・R-2 → R-3 → X29)。R を後にするのは、`update_current` から照合が消えた形 (KP-2) に savepoint を入れるため。
- **file**:

  | file | 何をするか | 行数 (今) |
  |---|---|---|
  | `crates/dom/elidex-indexeddb/src/key_path.rs` (NEW、群 KP-1) | `KeyPath`・`KeyPathEval`・`ValueKind`・trait `KeyPathValue`、`evaluate` / `convert_to_key` / `extract_key` / `could_inject` (§7.1・§7.2・§7.4)、JSON の読み手 `JsonReader` (NEW)、unit test (§6 の crate) | — |
  | `crates/dom/elidex-indexeddb/src/ops.rs` | `check_put_key_post` の入力を `key_path::KeyPathEval` と注入の可否にし 11.2 (invalid な key) と 11.4.2 (注入できない) を足す (D4 の (b)(c))、`Unsupported` は DataError にしない、`extract_key_from_value` (`:17`) の除去 (KP-1)、`resolve_key` の JSON の上の取り出しを消して取り出した key を引数で受ける (KP-2)、`put` / `add` の `resolve_key` (番号の更新) を `with_savepoint` の中へ (R-2)、unit test (`extract_key_from_value` の 2 本は `key_path` の test に移す) | 942 |
  | `crates/dom/elidex-indexeddb/src/request_op.rs` | `throws_synchronously` とその表の test を消す (R-3)、cursor の update / delete の variant を savepoint つきの操作に (R-2) | 908 |
  | `crates/dom/elidex-indexeddb/src/util.rs` | `resolve_path` (`:6`)・`json_to_idb_key` / `json_to_idb_key_depth`・`MAX_JSON_KEY_DEPTH` (`:17-46`) の除去 (KP-1) | 80 |
  | `crates/dom/elidex-indexeddb/src/index.rs` | `extract_index_keys` (`:490`) を `key_path::extract_key(.., multi_entry)` の呼び出しに (KP-1。呼び出し元 `update_indexes_for_put` `:331` と `populate_index` `:538` は変えない)、`is_valid_key_path` の doc (`:568-571` の「beside the `resolve_path` resolver」と「unused by the JSON-path resolver」) を `key_path` に合わせて直す、同じ doc の `:567` の「§3.1.1 "valid key path"」を「§2.5 Key path」に直す (verified 2026-12-12 via `heading IndexedDB-3 2.5` と `dfn IndexedDB-3 'valid key path'` — r5a MIN-6)、`is_identifier` (`:584-591`) を ECMA-262 §12.7.1 IdentifierName (`\` UnicodeEscapeSequence・§12.7.1.1 — D10、R5-IMP-1) にし、`is_valid_key_path` と `is_identifier` に文字の分類の 2 つの引数 `is_id_start` / `is_id_continue: fn(char) -> bool` を足す (crate は `unicode_ident` を呼ばない — D10、PM 1763)、ASCII の近似を書いた doc (`:574-576`) をそれに合わせて直す、unit test は test の中の ASCII の分類 (start = `[A-Za-z_$]`、continue = `[A-Za-z0-9_$]`) で文法だけを確かめる (escape を含む case は Rust の raw 文字列で書く — 普通の文字列の `"\u{61}"` は compile 時に `"a"` になり escape の読みを通らない。r7 MINOR-2。`''`・`'a.$b'`・`'a0'`・`r"\u0061"`・`r"a\u0030"`・`r"\u{61}"` が真、`'a.0'`・`'0a'`・`'a..b'`・`'\u0030'`・`'\x41'`・`'\u{110000}'`・surrogate の escape・空白を含む列が偽。引数が判定を決めることの pin: `'#'` も受ける test の分類で `'#a'` (start の引数)・`'a#'` (continue の引数)・`r"\u0023"` (escape の経路も同じ引数) が真。r7 MINOR-3)。非 ASCII と ZWNJ の振る舞いは X21 (VM) が持つ | 876 |
  | `crates/dom/elidex-indexeddb/src/cursor.rs` | `update_current` の中の照合 (`:345-354`) を KP-1 で `extract_key` に、KP-2 で除去 (照合は host の呼び出しの場 — D4)、`got_deleted` の除去 (R-1)、`update_current` / `delete_current` を `ops` の savepoint つきの書き込みに (R-2)、`advance` の count の検査と `continue_cursor` / `continue_primary_key` の source・方向・key の検査を外す (R-3 — 持ち主は `cursor_checks`。残すなら `debug_assert!`)、unit test (`cursor_double_delete_is_error`・`cursor_update_after_delete_is_error` は成功の期待値に置き換え) | 929 |
  | `crates/dom/elidex-indexeddb/src/cursor_checks.rs` (NEW) (群 KP-2 と R) | `check_cursor_update_key` (KP-2)、`advance_count_is_valid`・`check_continue_key`・`check_continue_primary_key_source`・`check_continue_primary_key` (R) と、それぞれの表の unit test (`cursor.rs` の検査の test はここに移す) | — |
  | `crates/dom/elidex-indexeddb/src/lib.rs` | `key_path`・`cursor_checks` の公開 | 31 |
  | `crates/dom/elidex-indexeddb/src/backend.rs` | `create_object_store` に §4.4 createObjectStore step 8 の InvalidAccessError (重複の検査 `:245-255` の後・`INSERT` `:257-260` の前 — D10、R5-MIN-1) と unit test | 594 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/object_store.rs` | `check_put_key_pre` の呼び出しを step 8 の key の変換 (`:275-278`) の前に動かす (D4 の (a))、`clone_value_guarded` (`:134`) を clone だけを返す形に (guard と JSON は後 — D4 の 1〜5)、検査し直しと metadata の読み直しの後に `key_path::extract_key` / `could_inject` → `check_put_key_post` → `value::clone_to_json`、取り出した key を `RequestOperation` に渡す (KP-2)、`createIndex` の `is_valid_key_path` の呼び出し (`:832`) に lexer の `is_id_start` / `is_id_continue` を渡す (D10、PM 1763)。clone の後の metadata の読み直しは残す (D4) | 833 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/cursor.rs` | `native_cursor_update` (`:593`): clone (`:603`) → 検査し直し → `key_path::extract_key` → `cursor_checks::check_cursor_update_key` (effective key は cursor の状態の primary key) → `value::clone_to_json` (KP-2、D4)、反復の native: count・source・方向・key の検査を `cursor_checks` の呼び出しに替え、仕様の順に並べる (host の中の写しは消す)、got value flag の時点 (R-3)、`refire` の検査し直しを変換の後・`cursor_checks` の前に移す (D4、X36)、`continuePrimaryKey` の step 3 と 4・5 の順、module doc の `got_deleted` の行 | 644 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/value.rs` | `value_to_json` (`:373`) を `clone_for_storage` (NEW: clone だけ) と `clone_to_json` (NEW: guard → JSON) に分け、clone を作ってから JSON にし終えるまで root する、`JsCloneValue` (NEW: trait `KeyPathValue` の host の実装 — D10)、module doc の `:4-7` (key-path evaluation の置き場を `key_path.rs` に) と `:9-17` (Date の key の経路の列挙 — inline の取り出しと cursor.update の照合は C-2-ops の後 clone の上の crate の algorithm で、残る JSON の経路は index の key と注入) を直す (KP-2) | 480 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/database.rs` | `parse_create_store_options` (`:93`) で `elidex_indexeddb::index::is_valid_key_path` を lexer の `is_id_start` / `is_id_continue` を渡して呼び (PM 1763) SyntaxError (§4.4 createObjectStore step 5、PM 1758 補正 — D10)、同じ関数の step 8 の検査 (`:124-131`) を外す (crate の `create_object_store` へ — D10、R5-MIN-1) | 340 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/request.rs` | `async_execute` が実行の失敗を投げずに staged にする、`dispatch_idb_deliver` の stack scope を関数の先頭へ、その後に committing の枝、`fire_error` の同じ枝の除去 (どれも R-3、root は D4) | 532 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/txn.rs` | `abort_transaction` が list の request ごとに新しい AbortError を置く (§5.5 step 6.3、R-3)、関数の中の stack scope (D4) | 475 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/mod.rs` | `got_deleted` を引く doc 1 か所 | 390 |
  | `crates/script/elidex-js/src/vm/natives_json/stringify.rs` | data graph の mode (NEW、D4 — hook を呼ばない) | 581 |
  | `crates/script/elidex-js/src/lexer/ident.rs` | `is_id_start` (`:12`、private) と `is_id_continue` (`:17`、`pub(super)`) を `pub(crate)` に (本体は変えない — D10、PM 1763) | 396 |
  | `crates/script/elidex-js/src/lexer/mod.rs` | `pub(crate) use ident::{is_id_continue, is_id_start};` (module `ident` (`:12`) は private のまま — D10、PM 1763) | 575 |
  | `crates/script/elidex-js/src/regexp/parser.rs` | private な `is_id_start` (`:15-18`) を消して lexer の `is_id_start` を呼ぶ、`:550` の `unicode_ident::is_xid_continue` を lexer の `is_id_continue` に (group name の振る舞いは変わらない — D10、PM 1763) | 578 |
  | `crates/script/elidex-js/src/vm/tests/tests_indexeddb_value.rs` | `:42` の comment (Date の key が `json_to_idb_key` / `idb_key_to_json` を通る) を D10 の後の経路に合わせて直す (KP-2。DoD (3) の grep) | 314 |
  | `crates/script/elidex-js/src/vm/tests/tests_indexeddb_scheduling.rs` | C-1 の pin のうち期待値か組み立てが変わるもの: `x15_v_…`、`x15_ii_control_…` (反転)、`x15_ii_step_6_and_7_…` と `c1_…` の 2 本 (hook を継承した `toJSON` から own の getter に。期待値は同じ) | 498 |
  | `crates/script/elidex-js/src/vm/tests/tests_indexeddb_events.rs` | 「失敗する put は値を clone しない」の test の観測を own の `toJSON` から own の getter に (写しが hook を呼ばなくなり、今の観測は何も区別しなくなる) | 806 |
  | `crates/script/elidex-js/src/vm/tests/tests_indexeddb_microtasks.rs` | `a_failure_while_committing_aborts_though_the_event_is_cancelled` に `request.error` / `tx.error` の assert (X25) | 460 |
  | `crates/script/elidex-js/src/vm/tests/tests_indexeddb_key_path.rs` (NEW) | X15 (iv)〜(viii) の新しい例・X19〜X21 | — |
  | `crates/script/elidex-js/src/vm/tests/tests_indexeddb_failed_operations.rs` (NEW) | X22〜X25・X29・X30・X36 | — |
  | `crates/script/elidex-js/src/vm/tests/mod.rs` | 2 行 | 253 |

- **C-1 の review から受け取る入力** (PM 1994・2161 補正。draft 12 で期待値を決めた。どれも C-1 より前からある仕様に対する欠陥で、C-1 は振る舞いを
  変えなかった。機構と仕様の step は D4「失敗した操作の扱い」):

  | 入力 | base (`8e4a8d1ab`) | C-2-ops の期待値 | 仕様 | test |
  |---|---|---|---|---|
  | R-1 削除済みの record への `cursor.update()` / 2 回目の `cursor.delete()` | crate の `got_deleted` で同期の InvalidStateError | update は成功して新しい record ができる。delete は成功して undefined | §4.9 update step 1〜11 と NOTE、delete step 1〜8、§6.4 step 1〜3 | X22 |
  | R-2 unique index に当たる `cursor.update()` の `error` を取り消した時 | 書き込みが SAVEPOINT の外 — record だけが書き換わる見込み (読んだだけ) | record も index も元のまま、transaction は complete。失敗した `add` は key generator の番号も戻す | §5.6 step 5.4、§2.11 | X23 |
  | R-3 反復の間の backend の失敗 | 同期の throw | `error` event が cursor の request に届く。取り消さなければその error で abort、取り消せば続く | §5.6 step 5.4・5.6.3、§5.10 step 8.3・8.4 | X24 |
  | R-3 のうち transaction が committing の時 | 元の error で `error`、その後 abort | 取り消しても **その error で abort**。`request.error` は AbortError、`tx.error` が元の error、`complete` は無い。**[VM-defined: committing を配送の時点で見ること — 仕様はほかの結果も許す、X25]** | §5.6 step 5.3、§5.5 step 5・6・7 | X25 |

  **直しを書く前に赤い test で再現を確かめる** (X22〜X25・X29 のすべて。X30 は 2 つの root を両方外した形で赤を見る (片方では緑のまま — D4)。X36 は検査し直しを外した形で赤を見る。R-2 と key generator は再現していない)。
  - C-1 の実装で D4 と形が違う所: `check_put_key_post` (`put_key.rs`) は検査済みの key の決定 `CheckedPutKey` (key の決定・検査した metadata) を
    返し、`into_record` が保存する JSON と合わせて `ops::PutRecord` にする (保存できない key は `None`)。
    `RequestOperation::Put` / `Add` は `PutRecord` を持つ (値の JSON を 2 度解析しない。検査していない入力は公開の書き込みの入口に渡せない)。D4 の
    「取り出した key を所有データとして操作に渡す」はこの型の中で行う。index の読みの variant は store の variant と 1 つで、出所を
    `RecordSource` で持つ。clone の後の metadata の読み直しは C-2-queue で消える (D4)。
  - base では structured clone が own の getter を走らせ (#1142)、key の変換が配列の getter を走らせる (#1123) ので、X15 (ii) と X15 (iv) は
    getter で順序を区別できる。継承した `toJSON` は C-2-ops の後は走らないので、clone の順の観測に使わない。
- **DoD**: (1) X15 (i)(ii)(iv)〜(viii)・X19〜X25 (X25 は (i)(ii))・X29・X30・X36 と crate の表が緑。X0・X1・X7・X16 は base の pin のまま緑。
  (2) 既存の test が緑。期待値を変える test はすべて、従う仕様の step を test の comment と PR の説明に引く: `cursor_double_delete_is_error`・
  `cursor_update_after_delete_is_error` (R-1)、`throws_synchronously` の表 (R-3)、`x15_ii_control_…` (hook は走らない — D4) と下の 2 つの群。一覧に無い
  test の期待値が変わったら、同じく仕様の step を引いて PR の説明に足す。**`await` の後の `put` に TransactionInactiveError を期待する test は
  書かない** (#1070 より前の振る舞い。checkpoint は listener ごとに走り、配送中の transaction は active のまま) — C-2-queue も同じ。
  **add or put の仕様の修正の群** (PM 1752): X15 (iv) (§4.5
  add or put step 6・7 が step 8 より前 — D4 の (a)。step 11.2 の invalid は同期の DataError — (b)。step 11.4.2 は同期の DataError — (c))、
  X15 (vi) (step 11.1 は step 10 の clone の上で評価 — §7.1・§7.4、D4)、X15 (v) の `{id: undefined}` (generator の無い store) と
  `{id: {}, x: NaN}` (step 11 の DataError が保存形式の guard の DataCloneError より先 — D4、R4-MIN-2)、crate の `check_put_key_post` の表の
  11.2・11.4.2 の行と `resolve_key` の取り出しの case の置き換え、X21 (`createObjectStore` の不正な key path は SyntaxError — §4.4
  createObjectStore step 5。base は store を作る。PM 1758 補正)、X21 の非 ASCII の identifier (`'café'`・`'名前'`、ZWNJ を含む part — §2.5 と ECMA-262
  §12.7.1 IdentifierName。`createObjectStore` は C-2-ops で検査が入っても base と同じく作る、`createIndex` は base の SyntaxError から成功に
  反転 — §4.5 createIndex step 7。draft 9、R5-IMP-1)、X21 の `createObjectStore('existing', {keyPath: '', autoIncrement: true})` の
  ConstraintError (§4.4 createObjectStore step 6 が step 8 より先。base は InvalidAccessError。draft 9、R5-MIN-1) と crate の
  `create_object_store` の step 8 の unit test。X15 (v) の残り (generator ありの `{id: undefined}`・Date・binary) は base と
  同じ DataCloneError で、期待値は変わらない。
  **key path の群** (PM 1756、D10。commit の群 KP-1 → KP-2 の順に PR の説明に並べる): KP-1 — X20 (index の key: String / Array の
  `length`・空の key path が §7.1 どおりに。§2.6、§6.1 store a record step 5.1)、`ops.rs` の
  `extract_key_from_value` の test (`:666`・`:672`) の `key_path` の test への移動、crate の `update_current` の照合の test の書き換え。
  KP-2 — X19 (cursor.update の failure・invalid・`Unsupported` は同期の DataError — §4.9 update step 9.2。base は照合を飛ばして書く)、crate の
  `update_current` の照合の test の除去 (照合は `cursor_checks::check_cursor_update_key` の表に)。
  (3) key path の評価の実装が crate の `key_path` の 1 つだけ (D10、One issue, one way)。確かめ方:
  `git grep -n -w -e extract_key_from_value -e resolve_path -e json_to_idb_key -e json_to_idb_key_depth -e MAX_JSON_KEY_DEPTH -e evaluate_key_path_on_clone -e could_inject_into_clone -- crates`
  が 0 件 (対照: base `8e4a8d1ab` で 21 行、verified 2026-12-23。base `af1b0b1d` では 20 件 — `ops.rs`・`util.rs`・`index.rs`・`cursor.rs` と、host の `value.rs:13` の doc・
  `tests_indexeddb_value.rs:42` の comment。verified 2026-12-12。0 件の判定はこの hit を同じ式で確かめてから読む。draft 6 の 2 つの名前は base に無く、実装の途中で作られていないことの確認)。
  かつ `git grep -n -P '\b(extract_key|could_inject)\(' -- crates/script/elidex-js/src/vm/host/indexeddb` の hit が `object_store.rs` の
  add or put と `cursor.rs` の `native_cursor_update` だけで (修飾つきの呼び出しも `use` で import した名前の呼び出しも拾う — draft 7 の
  `key_path::` を前に付けた式は import の呼び出しを落とした、r5a MIN-5。base `af1b0b1d` では同じ式が 0 件で、名前は C-2-ops で生まれる)、host に §7.1 / §7.2 の step (identifier の分割) を書かない (`git grep -n -P "split\('\.'\)" -- crates/script/elidex-js/src/vm/host/indexeddb` が 0 件。
  対照: 同じ式は crate `key_path.rs` で hit)。`length` という名前は grep に入れない — String の wrapper の own の `length` を返すことは読み手の仕事 (D10)。
  (4) ECMAScript の識別子の文字の分類が lexer の 2 つの関数の 1 組だけ (D10、PM 1763、One issue, one way): `git grep -n -w 'unicode_ident' -- crates`
  の hit が `crates/script/elidex-js/src/lexer/ident.rs` の 2 件だけ (対照: base `af1b0b1d` で同じ式が 4 件・2 file — `lexer/ident.rs:13`・
  `:18`、`regexp/parser.rs:17`・`:550`。verified 2026-12-12、base `8e4a8d1ab` でも同じ 4 件)。
  (5) `git grep -n -w -e throws_synchronously -e got_deleted -- crates` が 0 件 (対照: base で hit)。(6) 反復の検査の持ち主が 1 つ (D-i): host の `cursor.rs` と crate の `cursor.rs` の
  `advance` / `continue_cursor` / `continue_primary_key` に、count・source の種類・方向・key の比較で error を返す文が残らない (D4 R-3 の一覧と突き合わせる)。確かめ方の補助:
  `git grep -n -P 'InvalidAccessError|DataError' -- crates/dom/elidex-indexeddb/src/cursor.rs` の hit に、この 3 つの関数の本体が無い (対照: base では本体に hit)。(7) §5.1 の
  検査が緑。
- **`vm/lifecycle.rs` / `gc/`**: 触らない (§2.3)。
- **大きさ**: 約 1300〜1450 行 (crate 約 480、host 約 240、test 約 580〜730)。draft 13 から増えたのは `cursor_checks` の表と X30・X36。内訳のうち key path は `key_path.rs` 約 230、消すもの
  −約 100、`JsCloneValue` 約 80、unit 約 150〜180。
- **後に残るもの** (受け手は C-2-queue): 2 つ目の `db.transaction()` の例外 (X1)、upgrade の `BEGIN` の失敗 (X7)、`deleteDatabase` が呼び出しの場で走ること。
  どれも base のままで、C-2-ops は広げも狭めもしない。

#### 5.3.2 C-2-queue — backend の占有の順 (層 2、transaction queue)

- **前提**: **C-2-upgrade** (upgrade の transaction の見え方が確定している)、**C-2-ops** (記録する操作の形と結果の届け方が確定している) と **conv-root** (start の task が値の変換を呼ぶ)。
- **範囲**: D1・D2 (transaction の側)・D3・D4 の記録・D5・D6・D9 の削除の step。`scheduling::next_occupant` と `StartStage` (NEW)、`seq` と `start`、
  `idb_schedule` (名前ごとの先頭と層 2)、`IdbStartTransaction` と `dispatch_start_transaction` (upgrade の start を含む)、`open_step`・`open_step_heads`、`idb_schedule` の中の open と delete の判定 `decide_open_head` (占有を取らない。無い database の delete はここで終わる)、占有を取る削除の task `IdbDeleteStep` (D5・D9)、
  versionchange の origin を呼び出しの時に取ること (D5)、unbind と差し替えの前の待っている削除 (D6)、eager な `BEGIN` の除去 (`native_db_transaction`、`create_upgrade_transaction`)、始まる前の
  commit / abort、`decide_open` / `begin_upgrade` の分割、`abort_upgrade` の backend の書き戻しの除去、待っている open request の root、差し替えでの
  `pending_op` / `open_step` の reset (K4×K7)、test の seam `VmInner::run_next_task` (§6)。直列化を書いた comment 2 か所 (`native_db_transaction`・
  `tests_indexeddb.rs`、どちらも `#11-idb-connection-queue` を引く) を書き直す (並行は §8 (2))。
- **delete の削除の step がここにある理由** (PM 2771): 無ければ、同じ task の `put` の後の `deleteDatabase` が、C-2-queue と C-3 の間だけ今より悪くなる (D9)。
- **commit の群** (各群の終わりで build と test が通る): **Q-1** (crate: `scheduling`、`decide_open` / `begin_upgrade` / `delete_step` を足す) → **Q-2** (host:
  transaction の記録と start、open の判定と delete の step、unbind / 差し替えの削除を **同時に** — 片方だけでは占有者の外の書き込みが残る (K7)。crate の
  使われなくなった `open_database`・`delete_database`・`abort_upgrade` を消す)。draft 13 の Q-3 (upgrade の transaction の見せ方) は C-2-upgrade が先に持つ (D-v・E-ii)。
- **file**:

  | file | 何をするか | 行数 (今) |
  |---|---|---|
  | `crates/dom/elidex-indexeddb/src/scheduling.rs` (NEW) | `next_occupant`・`OccupantDesc`・`StartStage` (`has_begun`)、`open_step_heads`・`OpenStepDesc`・`OpenStepStage` と unit test | — |
  | `crates/dom/elidex-indexeddb/src/database.rs` | `decide_open` / `begin_upgrade` (段ごとの失敗を返す) の分割、`abort_upgrade` の backend の書き戻しの除去、`list_databases` が version 0 を飛ばす (D5、databases() step 4.3.1)、`delete_database` を `delete_step` に (D5)、`database_version` (NEW、D5) と unit test | 325 |
  | `crates/dom/elidex-indexeddb/src/backend.rs` | `next_occupant_seq` と unit test | 594 |
  | `crates/dom/elidex-indexeddb/src/lib.rs` | `scheduling` の公開 | 31 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/schedule.rs` (NEW) | `idb_schedule` (名前ごとの先頭 → 層 2: 事実の収集 → crate の関数 → 段の書き込みと task の queue)、`idb_run_waiting_deletions` (D6) | — |
  | `crates/script/elidex-js/src/vm/mod.rs`・`vm/init.rs` | 目印の field `idb_may_have_open_steps` (NEW) とその初期値 | 2787・— |
  | `crates/script/elidex-js/src/vm/lifecycle.rs` | `Vm::unbind` の rollback の loop の後・7 つの表の clear の前に `idb_run_waiting_deletions` の呼び出し 1 つ (K4×K6) | 640 |
  | `crates/script/elidex-js/src/vm/vm_api.rs` | `install_idb_backend` の rollback の loop の後・`abort_pending_idb_requests` の前に、古い backend で同じ呼び出し 1 つ (K4×K7) | 776 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/mod.rs` | 2 field・`pending_op`・`open_step`・`open_origin`、cleanup の末尾の呼び出し、`abort_pending_idb_requests` の reset | 390 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/txn.rs` | `dispatch_start_transaction` (upgrade の枝と `enqueue_versionchange` を含む)、始まる前の commit / abort (`finalize_commit` を `start` で分ける — K2×K3)、`abort_transaction` が記録された request の配送を queue、`create_transaction` の引数 | 475 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/request.rs` | `async_execute` の記録の枝、`run_recorded` (NEW)、操作を所有で受ける、`failed_request` の除去 | 532 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/object_store.rs` | clone の後の metadata の読み直しと `failed_request` の呼び出しの除去 (D4) | 833 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/cursor.rs` | 待ちの `openCursor` (記録の時に `deferred` を置く — D4) | 644 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/database.rs` | eager な `BEGIN` の除去、その上の comment (`#11-idb-connection-queue` を引く) | 340 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/factory.rs` | `native_idb_open` と `native_idb_delete_database` を request の作成と `idb_schedule` に、`decide_open_head` (NEW、判定と wrapper、途中の root — D5)、`dispatch_idb_delete_step` (NEW)、`enqueue_versionchange` が origin を引数で受ける、Err の枝の `abort_upgrade` の除去 | 411 |
  | `crates/script/elidex-js/src/vm/host/pending_tasks.rs` | `IdbStartTransaction`・`IdbDeleteStep` の variant と dispatch、test の seam `VmInner::run_next_task` (NEW、`#[cfg(test)]` — §6) | 642 |
  | `crates/script/elidex-js/src/vm/gc/roots.rs` | 2 variant の root (各 1 行)、`open_step` が `Some` の request の arm、`GcRoots` の field `idb_request_states` (NEW) | 580 |
  | `crates/script/elidex-js/src/vm/gc/collect.rs` | `GcRoots` の literal の `idb_transaction_states` の隣に `idb_request_states` の 1 行。prune ではない (§2.3、§5.5) | 1433 |
  | `crates/script/elidex-js/src/vm/tests/tests_indexeddb.rs` | comment (「overlapping connections are out of v1 scope, #11-idb-connection-queue」) を「transaction は作成順に直列 (prereq C-2-queue)」に、`cleanup_takes_only_transactions_whose_cleanup_event_loop_is_set` の literal に `seq`・`start`、`commit_on_inactive_transaction_throws_invalid_state` (約 35 行) を出す (次の行) — file は縮む | 985 |
  | `crates/script/elidex-js/src/vm/tests/tests_indexeddb_microtasks.rs` | `tests_indexeddb.rs` から移した `commit_on_inactive_transaction_throws_invalid_state` (D-vi)。2 つ目の open の success が put の success より先に来る前提は、`open()` の中の判定が queue する `IdbDeliver` と start の task の順で決まるので、組み立て直して期待値 (InvalidStateError、complete) を保つ | 460 |
  | `crates/script/elidex-js/src/vm/tests/tests_indexeddb_failed_operations.rs` | X24・X25 (i) の組み立て (表を落とす時点を `run_next_task` で start の task の後に置く。期待値は同じ)、X25 (iii) の待ちの版 | (C-2-ops で NEW) |
  | `crates/script/elidex-js/src/vm/tests/tests_indexeddb_scheduling.rs` | X0・X1・X7・X16 の反転、X2・X3・X5・X6・X8〜X14・X15 (iii)・X17・X18・X27・X28 (X6・X10 は版を足す)、`c1_…` の 2 本の置き換え (X28 (ii)) | 498 |
  | `crates/script/elidex-js/src/vm/tests/tests_indexeddb_upgrade.rs` | X26 の start の後の点と、判定が checkpoint で行われる版、X10 (c) の start の後の版 | (C-2-upgrade で NEW) |
  | `crates/script/elidex-js/src/vm/tests/tests_indexeddb_open_step.rs` (NEW) | X31〜X35 (open の判定、同じ名前の順、unbind の削除、途中の収集) | — |
  | `crates/script/elidex-js/src/vm/tests/mod.rs` | 1 行 | 253 |

- **DoD**: (1) host に eager な `BEGIN` が無い (`git grep -n 'IdbTransaction::begin' -- crates/script/elidex-js/src/vm/host` が
  `dispatch_start_transaction` の 1 か所だけ — test は X10・X18 が直接呼ぶので数えない。upgrade の `BEGIN` は crate の `begin_upgrade` の中。base `8e4a8d1ab` の対照は 2 か所 — `database.rs`・`factory.rs`)。
  (2) X0・X1・X7・X16 の期待値を反転して緑、X2・X3・X5・X6・X8〜X14・X15 (iii)・X17・X18・X25 (iii)・X26〜X28・X31〜X35 が緑、C-2-ops の X15・X19〜X25・X29・X30・X36 が
  期待値を変えずに緑 (X24・X25 (i) は組み立てだけ変わる)。
  (3) 期待値を変える test はすべて、従う仕様の step を test の comment と PR の説明に引く (PM 1741 — U-C4 は仕様への適合の変更): X0 (start は task —
  §2.7.1 step 2。PR-0b への入力 (ii) は §8)、X1 (§2.7.2 の待ち・§2.7.1 step 2)、X7 (§5.7 step 6・8)、X16 (§5.1 step 3 の待ちの後に step 4・7 で読む —
  C-2-queue では名前ごとの先頭で、D5)、X13 (§5.1 step 5・6、§5.8 step 3、§4.3 databases() step 4.3.1)、`c1_…` の 2 本 (§2.7.1 step 2・§2.8.1 — X28 (ii))、
  crate の `abort_upgrade_new_db_deletes_it` (作成が version 0 で残る — §5.1 step 6・§5.8 step 3) と `abort_upgrade_existing_db_reverts_version`
  (rollback が戻す — §5.7 step 8) の置き換え (関数が消えるので、同じ観測を rollback で確かめる test に)。VM の既存の upgrade の test は変わらない見込み
  (D5)。crate の `list_databases_returns_all` は変えず、version 0 を飛ばす case を足す。一覧に無い test の扱いは C-2-ops の DoD (2) と同じ。
  (4) 待ちの状態を持つ field は `seq`・`start` (transaction)・`pending_op`・`open_step` (request) だけで、表が無い (review で D2 と突き合わせる。`open_origin` は待ちの状態ではなく、呼び出しの時の事実)。
  (5) `run_next_task` は test の build にだけある (`git grep -n -B1 'fn run_next_task' -- crates/script/elidex-js/src` の前の行が `#[cfg(test)]`)。
  (6) 占有の順を通らない backend の書き込みが無い: host から crate の `begin_upgrade` / `IdbTransaction::begin` を呼ぶのは `dispatch_start_transaction` だけ、`delete_step` を呼ぶのは
  `dispatch_idb_delete_step` と `idb_run_waiting_deletions` (とその共有の関数) だけ、`RequestOperation::execute` を呼ぶのは `request::run_recorded` だけ、`idb_run_waiting_deletions` を呼ぶのは
  `Vm::unbind` と `install_idb_backend` だけ (`git grep -n -w` で呼び出し元を列挙する)。
  (7) `idb_schedule` は `idb_cleanup_transactions` の末尾で無条件に呼ばれ、その関数に早い return が無い (X9 が固定する — 印の立った transaction の無い
  checkpoint で次が始まる)。(8) `git grep -n -w failed_request -- crates` が 0 件 (対照: C-2-ops の head で hit)。(9) §5.1 の検査が緑。
  (10) **赤を先に見る**: 反転する pin (X0・X1・X7・X16) と X13・X35 は、直しの前に新しい期待値で落ちることを確かめる。守りを足す test は、守りを外した形で 1 回走らせて赤を
  見る — X17 は root の arm を、X27 は `request_list` の追加か `deferred` の辺を、X34 (i) は `decide_open_head` の scope から request と connection を 1 つずつ (connection で赤になるのは
  UpgradeNeeded の行だけ — ほかの行は connection の後に割り当てが無い)、X34 (ii) の普通の transaction の版は `abort_transaction` の scope を、X33 は順を 2 通りに入れ替えて、X31 は判定を
  占有の順の後ろに置いて (base は判定を呼び出しの場で行うので、base では赤にならない)。結果は PR の説明に書く。
  (11) **PR の説明に main との差を書く** (PM 2784): 削除と upgrade は、別の名前の database の transaction の終わりも待つ。終わらなくなる page の例を 1 つ添える — ある database の transaction の `get` の `success` の中で次の
  `get` を置き続け、別の、ある database への `deleteDatabase('x')` の `success` が来たら止める page は、main では終わり、C-2-queue の後は終わらない。引く仕様の節 (着手の時に webref で引き直す): §5.3 (delete が待つのは自分の queue と
  接続 — step 3・9)、§2.7.2 (additional constraints は transaction の start についての許可)、§5.6 step 5.1。受け手の slot `#11-idb-writers-wait-across-databases` を書く。
  同じ所に、**名前の間の順と一覧の差** を 3 つ書く (仕様は違う名前の request の間の順を決めない — §2.8.2 の queue は名前ごと。どれも許される差): (a) `deleteDatabase('a'); open('b', 1)` (`a`・`b` はある) は、main では
  a → b、C-2-queue の後は b の `success` が先。(b) `open('new', 1); open('b', 1)` は、main では `new` の `upgradeneeded` が b の `success` より先、後は b が先。(c) 同じ task の `databases()` は、main では
  `deleteDatabase('a')` の後に `a` を含まず、`open('new', 1)` の後に `new` を含む。後は `a` を含み、`new` を含まない (削除と作成が task に移るため)。
- **`vm/lifecycle.rs` / prune**: `lifecycle.rs` は `Vm::unbind` の呼び出し 1 つ、prune は触らない (§2.3)。`gc/collect.rs` は `GcRoots` の literal の 1 行だけ。
- **大きさ**: 約 1050〜1200 行 (crate 約 270、host 約 350〜400、test 約 430〜530)。draft 14 の見積もり (1250〜1450) から C-2-upgrade (約 200〜250) が出て、判定の task と段が減った (E-i)。
  これ以上の線 (transaction だけ先・open だけ後・削除だけ後) は K7 か D-iii を途中で破るので切れない。
- **後に残るもの** ((i)〜(iii) の受け手は C-3): (i) open は同じ名前の順に 1 つずつ判定されるが、他の接続を待たず、同じ VM の他の接続に versionchange
  も blocked も送らない (§5.1 step 10.1〜10.5 が無い)。open の version の判定そのものは古くならない (D5、X16)。`transaction()` の名前の検査は、別の接続の commit 前の upgrade が書いた store も見る: その upgrade が abort すると、呼び出しの NotFoundError の代わりに後の request が失敗する。逆に、その upgrade が消した store は、abort で戻る場合でも呼び出しが NotFoundError になる (どちらも C-3 で消える)。(ii) delete は占有の順で
  削除するが、他の接続が閉じるのを待たず blocked も送らない (§5.3 step 5〜9 が無い)。そのため `deleteDatabase(n)` の後に同じ task で開いた接続から作った transaction は、削除の後に走る:
  base の同期の NotFoundError が、作成の成功と後の request の失敗に変わる (D5)。どちらも仕様に対する欠陥 (仕様では transaction が先に終わる) で、X35 が固定し C-3 が反転する。(iii)
  version 0 の database の delete は送出をしない (D5)。(iv) **ある database の削除と upgrade は別の名前の transaction の終わりも待つ** (E-iii、main との差。無い database の delete は待たない): transaction をその `success` まで保つ page は進まない (§3.1)。C-3 の後も
  残る — 受け手は C-3 ではなく slot `#11-idb-writers-wait-across-databases` (Owner CI/tools、Re-eval 2027-02-28、trigger は C-3 の connection queue の plan — PM 2784)。(v) delete の `success` は base と同じ普通の `Event` で、`oldVersion` を持たない (§7 Q8)。

### 5.4 C-3 — connection queue (層 1) と delete の削除の step

- **範囲**: D8・D9 と §2.0 の層 1。`IdbConnQueueEntry`、crate の `ConnQueueStage`・`OpenConnections`・`ConnFact`・`ConnQueueFacts`・
  `idb_schedule` の層 1、open / delete の native の `open_step` を `conn_queue` に、versionchange (同じ VM) / blocked の
  task、closed の判定、root の arm の条件の変更、§4.4 の keepalive の arm、`delete_step` の有無と version の分離、
  delete の `success` を `IDBVersionChangeEvent` (oldVersion、newVersion = null) で出すこと (**[仕様: §4.3 deleteDatabase step 4.3.2]**、Y4・Y5・Y6・Y10 が見る。§7 Q8)、
  `open_step`・`open_step_heads` の除去、`idb_run_waiting_deletions` を `conn_queue` から読む形に (D6)。`native_idb_delete_database` の doc (「single-VM scope = no other connections」) と
  `host_effects.rs` の doc を §2.0・§1.3 に合わせて書き直す。B1 plan §8 に 1 行足す (§8 (1b) の文言)。
- **新しい表は要らない**: entry は既存の `idb_request_states` の `IdbRequestState` に置き (open / delete の request は既にこの表 —
  `mod.rs:113-131` の doc「Per-`IDBRequest` / `IDBOpenDBRequest` state」)、connection の close pending は既存の `IdbDatabaseState` の `closed`。
  後始末は entry を消す既存の経路と、差し替えの既存の reset (K4×K7) だけ (K4×K8)。PM 1738 の条件 3 (新しい表と独自の後始末が要るなら
  切り出す) には当たらない。
- **file**:

  | file | 何をするか | 行数 (今) |
  |---|---|---|
  | `crates/dom/elidex-indexeddb/src/scheduling.rs` | `conn_queue_heads`・`ConnQueueDesc` (名前ごとの先頭の選択)、`ConnQueueStage` と `advance` / `ConnQueueStep::progressed` / `after_versionchange_task`、`should_fire_versionchange`、`OpenConnections` と `ConnFact`、`open_step_heads`・`OpenStepDesc`・`OpenStepStage` の除去、unit test | (C-2-queue で NEW) |
  | `crates/dom/elidex-indexeddb/src/database.rs` | `delete_step` (C-2-queue が足した) の有無と version の分離、unit test | 325 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/conn_queue.rs` (NEW) | `idb_schedule` の層 1 (事実の収集 → `advance` → 段の書き込みと動作)、closed の問い合わせ (`ConnFact` の作成) | — |
  | `crates/script/elidex-js/src/vm/host/indexeddb/mod.rs` | `IdbConnQueueEntry`・`conn_queue`、`open_step` の除去、`abort_pending_idb_requests` の reset を `conn_queue` に | 404 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/schedule.rs` | 名前ごとの先頭を層 1 の呼び出しに替える、削除の step の記述と `idb_run_waiting_deletions` を `conn_queue` から作る | (C-2-queue で NEW) |
  | `crates/script/elidex-js/src/vm/host/indexeddb/factory.rs` | open / delete の native が置く entry を `open_step` から `conn_queue` に、`decide_open_head` の分解 (判定は層 1 の先頭、wrapper の作成は `AwaitingClose` の後)、`dispatch_idb_delete_step` が読む field と送出の除去、doc (`:238-240`) | 411 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/txn.rs` | upgrade の start の枝から `enqueue_versionchange` を外す (§5.1 step 10.2 は connection queue の段が送る) | 470 |
  | `crates/script/elidex-js/src/vm/host/indexeddb/dispatch.rs` | versionchange / blocked の task の送出 (既存の `fire_version_change_event` を使う)、`IdbVersionChange` の dispatch の `should_fire_versionchange` と `after_versionchange_task` (D8) | 208 |
  | `crates/script/elidex-js/src/vm/host/pending_tasks.rs` | `IdbVersionChange`・`IdbBlocked` の variant と dispatch | 727 |
  | `crates/script/elidex-js/src/vm/gc/roots.rs` | request の arm の条件を `conn_queue` に、2 variant の root | 575 |
  | `crates/script/elidex-js/src/vm/gc/keepalive.rs` | `KeepaliveClass::IdbDatabase` (NEW) と `keepalive_survivors` の列挙 1 つ (D8、§4.4) | 441 |
  | `crates/script/elidex-script-session/src/host_effects.rs` | `:92` の doc (「the deferred `#11-idb-connection-queue` work」) を、同じ VM の待ちは C-3、他の tab の待ちは `TODO(M4-10)` と slot `#11-idb-cross-tab-versionchange-vm` (§1.3 (1a)) に | 158 |
  | `docs/plans/2026-06-agent-scoped-ecsdom-world.md` | §8 に 1 行 (§8 (1b) の文言) | — |
  | `crates/script/elidex-js/src/vm/tests/tests_indexeddb_scheduling.rs`・`tests_indexeddb_open_step.rs` | `open_step` を引く X10 の (b)(d)・X17・X18・X32 (iii)(vi)・X33・X34 の white-box を `conn_queue` に書き直し、X32 (v) の crate の表を `conn_queue_heads` の表に替える (DoD (3) の grep が 0 件になるため、r2 の R2-MIN-9)。X35 の期待値を反転する (transaction が先に終わり、delete はその接続の close の後 — §5.3 step 9) | (C-1 / C-2-queue で NEW) |
  | `crates/script/elidex-js/src/vm/tests/tests_indexeddb_connection_queue.rs` (NEW) | §6 の Y | — |
  | `crates/script/elidex-js/src/vm/tests/mod.rs` | 1 行 | 221 |

- **DoD**: (1) open と delete の native は backend を読み書きしない (判定・作成・削除は `idb_schedule` の段と task の中だけ。確かめ方:
  `git grep -n -P 'open_database|HeadDecision|delete_database|delete_step|database_version' -- crates/script/elidex-js/src/vm/host/indexeddb/factory.rs`
  の hit が native の関数の外だけ。対照: base で native の中に hit)。(2) 占有の順を通らない backend の書き込みが無い (K1×K7 — crate の
  `begin_upgrade` / `delete_step` / `IdbTransaction::begin` / `RequestOperation::execute` の host の呼び出し元を列挙して、start の task と
  削除の step の task と `idb_run_waiting_deletions` と started の transaction への request だけであること)。(3) `open_step` の一式が残らない
  (`git grep -n -w -e open_step -e open_step_heads -e OpenStepEntry -e OpenStepDesc -e OpenStepStage -e decide_open_head -- crates` が 0 件。対照: C-2-queue の head で hit)。(4) 層 1 の判定 (名前ごとの先頭の選択・段の遷移・openConnections の
  3 つの問い・close pending の skip) が host に無い。確かめ方 (draft 6 で広げた、r3 の MIN-d): `git grep -n -P 'ConnQueueStage::[A-Z]|queue_seq\s*(<|>|==|!=)|queue_seq\b[^;\n]*\.(cmp|partial_cmp)\(|\b(sort|sort_unstable|min|max)_by(_key)?\b|\.(min|max)\(|queue_seq\b[^;\n]*Ordering::|Ordering::[^;\n]*queue_seq\b|close_pending\s*(&&|\|\|)|(&&|\|\||!)\s*[\w.]*close_pending' -- crates/script/elidex-js/src/vm/host/indexeddb/conn_queue.rs crates/script/elidex-js/src/vm/host/indexeddb/schedule.rs crates/script/elidex-js/src/vm/host/indexeddb/dispatch.rs crates/script/elidex-js/src/vm/host/indexeddb/factory.rs crates/script/elidex-js/src/vm/host/indexeddb/mod.rs`
  の hit が次の 2 件だけ: `mod.rs` の `created.sort_unstable_by_key` (cleanup の transaction の作成順、層 1 ではない) と、`conn_queue.rs` の
  `ids.sort_unstable_by_key` (event の順、`ObjectId` で並べる。VM-defined)。1 つ目の alternative は段の variant を host が名指すことをすべて拾う (`match` の arm・`matches!`・`==`・`if let`・variant の
  作成) — そのため host は段の variant を名指さない: 初期の段は crate の `ConnQueueStage::default()` (`Queued`)、以後は crate が返した段を
  書くだけ (D8)。残りは `queue_seq` の比較 (`<`・`<=`・`>`・`>=`・`==`・`!=`・`.cmp` / `.partial_cmp`)、並べ替えと最小・最大の選択
  (`sort_by_key` / `sort_by` / `min_by_key` / `.min()` 等)、`queue_seq` と同じ行の `Ordering::` (draft 7、R4-MIN-1 — 行を問わない `Ordering::` は
  base の `factory.rs:231-233` の `indexedDB.cmp` の `std::cmp::Ordering::Less` 等 3 行に当たり、層 1 と関係の無い §4.3 cmp() の写しを
  拾っていた)、close pending の条件式。対照: 同じ式は crate の
  `elidex-indexeddb/src/scheduling.rs` で hit する (`conn_queue_heads` の最小の選択と `advance` の段の `match`) — ほかに無いという判定はこの hit を
  確かめてから読む。式の形は draft 6 で Python の `re` に fixture の行を当てて確かめた (`matches!(e.stage, ConnQueueStage::Notified)`・`a.queue_seq.cmp(&b.queue_seq)`・
  `v.sort_by_key(..)`・`if !c.close_pending` 等 14 行が hit、`entry.stage = step.next`・`ConnQueueStage::default()`・
  `ConnFact { close_pending: st.closed, .. }` 等 5 行が hit しない — `git grep -P` での実行は C-3 の実装の時)。draft 7 で `git grep -P` で
  確かめた (2026-12-12): 同じ式を base `af1b0b1d` の 5 file (今ある `dispatch.rs`・`factory.rs`・`mod.rs`) に当てて 0 件 (draft 6 の式は
  `factory.rs:231-233` の 3 件)。対照は `git grep --no-index -P` で scratch の fixture に当てた: `matches!(e.stage, ConnQueueStage::Notified)`・
  `a.queue_seq.cmp(&b.queue_seq)`・`v.sort_by_key(..)`・`if !c.close_pending`・`cmp_seq(a.queue_seq, b.queue_seq) == Ordering::Less`・
  `Ordering::Greater => pick(b.queue_seq),` が hit (後の 2 行は絞った `Ordering::` の alternative だけで hit)、`std::cmp::Ordering::Less => -1.0,`・
  `entry.stage = step.next`・`ConnQueueStage::default()`・`ConnFact { close_pending: st.closed, .. }` が hit しない。grep が拾わない形 (local の変数に写した seq の手書きの
  比較等) の backstop は review で D7 の表と突き合わせること。crate の
  unit test が `conn_queue_heads` の表 (名前が混ざる・同じ名前の中の最小の `queue_seq`・名前ごとに 1 つ。入力は processed でない entry だけ — D7) と段の遷移の全部を持つ。
  (5) Y1〜Y15 が緑、既存の test と X が緑。期待値を変える test は §5.3.2 の DoD (3) と同じく仕様の step を引く。
- **実装の形** (C-3 の実装で、上の記述と変わった所):
  (1) 相手が 0 の時は `Queued` から直接 `Notified` へ進み、`Notifying` は `advance` では決して終わらない。最後の event の listener が
  `close()` すると、次の listener の前の checkpoint で相手が 0 になるため (§5.1 step 10.3)。
  (2) `upgradeneeded` の後の request は done だが `Upgrading` で queue に残る。`abort_pending_idb_requests` は Pending に限らず全 request の
  `conn_queue` を消す。
  (3) `ConnQueueDesc` は名前と `queue_seq` だけ (processed の entry は無いので段は選択に要らない)。削除の順は crate の `request_order`。
  (4) delete の `success` は `DeferredOutcome::Deleted { old_version }` で配送する。
  (5) unbind・差し替えで走る削除は、まだ `versionchange` を送っていない時だけ他の context に送る (`ConnQueueStage::has_notified`)。
  (6) C-2-queue の `idb_may_have_open_steps` は `idb_conn_queue_bound` (`conn_queue` を持つ request の数の上限) になった。upgrade の間は
  その request が queue に残るので、真偽値では checkpoint のたびに全 request を探す。transaction から引けた数が上限に届けば探さない。
  blocked の request がある間は、checkpoint のたびに全 request を見る。
  (7) 判定は crate の平らな型 `HeadDecision` (`Opened` / `NoDatabase` / `Upgrade` / `Delete` / `Failed`) で、C-2-queue の `decide_open` と
  `IdbOpenResult` を置き換えた。open と delete は作る関数 (`for_open` / `for_deletion`) だけが違い、`course` と `versions` も crate が答える。
  (8) 段と判定ごとに要る事実は crate の `ConnQueueStage::facts_needed` が答え、host はそれだけを集める。要らない事実は空か偽で渡す。
  (9) 名前で接続を引く問い合わせは `connections_named` の 1 つで、`deliver_idb_versionchange` も使う。
- **`vm/lifecycle.rs` / prune**: 触らない (C-2-queue の呼び出しはそのまま — §2.3)。`gc/collect.rs` も触らない (keepalive の seam は `&VmInner` を読む)。
- **大きさ**: 約 950〜1050 行 (crate 約 250、host 約 350〜400、test 約 350〜400)。
- **後に残るもの** (受け手は §8): VM・agent をまたぐ接続 (§1.3 (1a)(1b))、並行 (§8 (2))、forced close (§8 (3))、bracket の終わりの blocked の
  open の消失 (PR-0b、D6)。

### 5.5 1000 行の規則 (touch-time split)

base `8e4a8d1ab`、verified 2026-12-23 via `wc -l`: **C-2-upgrade・C-2-ops・C-2-queue のどれの前にも、split が要る file は無い**。どの PR も自分の着手時に数え直す。

- **`gc/collect.rs` (1433)** — 触るのは C-2-queue だけ (literal に 1 行)。残りの大半は `GcRoots` の literal (field の初期化を並べた flat な表) なので
  split の対象外 (CLAUDE.md「flat な case table は対象外」)。
- **C-2-ops で 1000 に近い file** (draft 14、D-vii): crate の `ops.rs` (942)・`cursor.rs` (929)・`request_op.rs` (908)。**新しい関数とその test は書く時から新しい module に置く** —
  key path は `key_path.rs`、cursor の検査は `cursor_checks.rs`。`ops.rs` からは key path の評価とその test が、`cursor.rs` からは照合・`got_deleted`・反復の検査とその test が、
  `request_op.rs` からは `throws_synchronously` とその表が出て行くので、3 つとも縮むか横ばい。途中で 1000 を超えそうなら、着地の後ではなくその commit の前に standalone の split を
  出す — `ops.rs` の seam は「key の決定 (`check_put_key_*`・`resolve_key`)」と「record の読み書き」。
- **C-2-queue で 1000 に近い file**: `tests_indexeddb.rs` (985) — `commit_on_inactive_transaction_throws_invalid_state` が出て行き、field 2 行と comment が入る。増えない (D-vi)。
- **新しい test は file を分ける**: key path は `tests_indexeddb_key_path.rs`、失敗した操作は `tests_indexeddb_failed_operations.rs` (どちらも NEW:
  C-2-ops)、占有は `tests_indexeddb_scheduling.rs` (498、C-2-queue の後 約 850 の見込み)、
  open の判定と unbind は `tests_indexeddb_open_step.rs` (NEW: C-2-queue)、upgrade の見え方は `tests_indexeddb_upgrade.rs` (NEW: C-2-upgrade)。
- 1000 行超の file: `vm/mod.rs` (2787) に入るのは目印の field 1 つだけ (`idb_may_have_open_steps`。待ちの状態は entry と backend に置く — D2)。`gc/trace.rs` (890) も触らない (`request_list` と
  `CursorIteration` は `gc/trace/host.rs` で既に trace される — K4・K2×K4)。
- host の IDB の module: C-2-ops は `request.rs` 532・`txn.rs` 475 をほぼ変えず、`value.rs` 480 → 約 580、`object_store.rs` 833 と `cursor.rs` 644 は
  ±約 40。C-2-upgrade は `factory.rs`・`pending_tasks.rs` を ±約 40。C-2-queue は `mod.rs` 390 → 約 480、`factory.rs` 411 → 約 520、`txn.rs` → 約 610、`request.rs` → 約 610、`schedule.rs` (NEW) 約 200、`lifecycle.rs` と `vm_api.rs` は数行。C-3 は `conn_queue.rs` (NEW) に置く。
  どれも 1000 に届かない。

**[設計原則: 1000-line debt = touch-time split]**

## §6. Test

どの PR がどの test を持つかは §5.3 の冒頭の表。

置き場: C-1・C-2-queue は `crates/script/elidex-js/src/vm/tests/tests_indexeddb_scheduling.rs` (C-1)、C-2-ops は `tests_indexeddb_key_path.rs` と
`tests_indexeddb_failed_operations.rs` (どちらも NEW: C-2-ops)、C-2-upgrade は `tests_indexeddb_upgrade.rs` (NEW: C-2-upgrade)、C-2-queue の open の判定・unbind・収集は `tests_indexeddb_open_step.rs` (NEW: C-2-queue)、C-3 は
`tests_indexeddb_connection_queue.rs` (NEW: C-3)。crate の unit test は各 file の `mod tests`。backend は VM の in-memory。時刻に依る
assert を使わない (task と checkpoint を test が 1 つずつ進める)。checkpoint だけを走らせる形は VM の test で `vm.inner.drain_microtasks()`
を直接呼ぶ (§10 U-C1 の答え。既存の先例 `vm/tests/tests_promise.rs:824`)。

**#1070 の後の test の組み立て** (draft 12、VM P4 の訂正 — PM 2057): checkpoint は page の callback ごとに走るので、listener の中で作った
transaction は、その listener が返った時に inactive になる。test は次を守る。
- 2 つの transaction を並べる時は、**同じ関数の中** で作って request を置く (C-2-queue の後は 2 つ目の作成が例外にならない)。
- `await` の後・`then` の中の `put` は、配送中の transaction なら成功する。これを TransactionInactiveError として固定しない (§5.3.1 の DoD (2))。
- 「印の立った transaction が無い checkpoint」を必ず 1 つ通る (X9)。`idb_schedule` を掃いた時だけ呼ぶ実装はここで止まる。

**task を 1 つずつ進める seam** (draft 5、r2 の R2-IMP-4): 今の入口はどれも 1 つずつ止まれない — `execute_task` は private
(`vm/host/pending_tasks.rs`)、`drain_tasks` は queue が空になるまで回し、`Vm::eval` は最後に `settle_tasks_and_reactions` で両方を流す
(`vm/interpreter.rs`)。`Vm::call` は task を流さない。決定:
- **script を走らせて task を残す**: 関数を `eval` で定義し (この時の drain は関数の本体を走らせない)、本体は `vm.call` で走らせる。作られた
  task は `pending_tasks` に残り、checkpoint は test が `vm.inner.drain_microtasks()` で明示に走らせる。bracket の harness
  (`tests_engine_common.rs:15` の `with_bound_ctx`) の中でも同じで、`engine.vm()` (`engine.rs:115`、pub) から `Vm` に届く。
- **task を 1 つ進める**: C-2-queue が `VmInner::run_next_task(&mut self) -> bool` (NEW、`#[cfg(test)] pub(crate)`、`pending_tasks.rs`) を足す —
  `pending_tasks` の先頭を 1 つ取り出して `execute_task` し、`drain_tasks` の 1 回分と同じく続けて `drain_microtasks` を走らせる
  (HTML §8.1.7.3 の task の後の checkpoint)。`task_drain_depth` の guard を `drain_tasks` と同じく上げ下げし、queue が空なら `false`。
  production の入口は増やさない (`#[cfg(test)]` の先例は `vm/mod.rs:284` の `force_gc_before_next_alloc`)。
  **[設計原則: Supported-surface testing (task の進行を決定的に固定する)、Concurrency by ownership and phases (phase の境界を test が
  名指す)。seam の形は VM-defined]**
- 置き場は C-2-queue (`pending_tasks.rs` の行、§5.3)。C-1 の pin (X0・X1・X7・X15・X16 の base) は 1 つずつ進める必要が無い (X0 は `vm.call` と
  `drain_microtasks` だけ、残りは `eval` の drain で足りる)。1 つずつ進める test は X2 (white-box)・X6・X9・X10・X17・X18・X24・X25 (i)・X26 (start の後の点)・X27・X32 (iii)・X33・X34・Y13 と PR-0 plan の T-3。
- **収集を置く** (X27・X30・X34): 既存の `arm_gc_at_alloc(vm, k)` と `armed_gc_fired` (`vm/tests/helpers.rs`) で k 回目の割り当てに 1 回の収集を置き、`armed_gc_fired` が偽になるまで k を
  1 から増やす。wrapper はどれも変数に置かず、listener が数字や文字列だけを global に書く。C-2-ops の X30 は `run_next_task` を使わず、`vm.call` で task を積んでから
  収集を置いて `eval` の drain で流す。

**層 2 (C-1 が pin、C-2-queue が反転・追加)**

- **X0 (U9 の再現、C-1)**: animation の checkpoint の経路 (shell の `animation_microtask_checkpoint` が `run_microtasks` → `drain_microtasks`
  だけを走らせる形) を VM の test で再現 — bind → `eval` で定義した関数を `vm.call` で走らせて transaction を作り put (drain しない — §6 の
  seam) → `vm.inner.drain_microtasks()` だけ → bracket を閉じる直前に `backend_txn` が `Some`・`IdbDeliver` が `pending_tasks` に在る、を確かめる。PR-0b の前は続けて `unbind` で rollback される (今の
  振る舞いの記録)。**C-2-queue で反転**: `BEGIN` が start の task に移るので、同じ形では bracket を閉じる直前に `backend_txn` は `None`、
  `pending_tasks` に在るのは `IdbStartTransaction` (`IdbDeliver` ではない)。C-2-queue の期待値はこの形を記録する (仕様: §2.7.1 step 2 —
  start は task)。開いた `BEGIN` が bracket をまたぐ形は、start の task が `drain_tasks` で流れ、その配送が流れきらずに bracket が閉じる
  時にまだ起き得る — それを固定するのは PR-0b の test (PR-0 plan §6 T-3、§8 の入力 (ii))。
- **X1 (2 つ目は例外でなく待つ、scope が重なる readwrite)**: 同じ task で A (`s`, readwrite) に put、B (`s`, readwrite) を作って get。
  base (C-1 の pin): B の作成が例外 (`database.rs:288-290`、§10 U-C6)。C-2-queue の後: B の作成は例外にならず、B の get は A の put を見る。
  event の順は A の put の success → A の complete → B の get の success → B の complete。
- **X2 (scope が重ならない readwrite も直列、C-2-queue)**: A (`s1`)、B (`s2`)。両方 complete、B の最初の request の実行は A の complete の後
  (white-box: B の `start` が A の `Finished` まで `Waiting`)。D1 の additional constraint を固定する。
- **X3 (readonly どうしも直列、C-2-queue)**: A・B とも readonly で scope が重なる。両方の結果が正しく、B は A の後に始まる。並行させない理由は
  D1 (test の comment に書く)。
- **X4 (U14 の backend の事実の pin、crate の unit test、C-1)**: 同じ `IdbBackend` で `IdbTransaction::begin` を 2 回 → 2 回目が `Err`。
  C-2-queue の後も backend の事実として残る (C-2-queue は 2 回目に届かせない)。
- **X5 (始まる前の abort、C-2-queue)**: A が保持中に B を作って put → `B.abort()` → B の put は AbortError の error event、B に abort event、A は
  影響を受けず complete、その後に作った C が始まる。
- **X6 (始まる前の空の commit、C-2-queue)**: A が保持中に、request の無い B を作る → B は start を待たずに complete する (§5.4 step 2.1)、B の
  ために `BEGIN` は出ない (white-box)。**占有者の無い版** (r2 の R2-MIN-4、D3 (1)): 保持者の無い時に `vm.call` で request の無い B を作る →
  `pending_tasks` は [B の `IdbStartTransaction`] → `drain_microtasks` (auto-commit) の後は [start、B の `IdbCommitDone`] → `run_next_task`
  で start の task を 1 つ進めた後、B の `backend_txn` は `None`・`start` は `Started` でない・`pending_tasks` の B の `IdbCommitDone` は
  1 つだけ (start の task が `BEGIN` して `finalize_commit` し直すと 2 つになる) → 残りを進めて B は complete 1 回。
- **X7 (upgrade も待つ、version は transaction の中)**: db1 の A が保持中に `indexedDB.open('db2', 1)`。base (C-1 の pin): open が error。
  C-2-queue の後: 判定は `open()` の中で終わり (占有を待たない — D5)、upgrade の transaction が待って、A の complete の後に upgradeneeded。さらに A を abort させる版で、db2 の version が A の rollback で戻らないこと (K7)。
- **X8 (GC、C-2-queue)**: A が保持中に、wrapper をどこにも持たない B の put (`db.transaction('s','readwrite').objectStore('s').put(v)`) → GC →
  A が終わる → B が始まり書き込みが commit される (K4、root (j.2b))。
- **X9 (checkpoint の経路で次が queue される、C-2-queue)**: A が保持中に B を作る (`vm.call`)。`run_next_task` で 1 つずつ進める: A の最後の
  配送の task (`IdbDeliver`) — その dispatch の後の `run_post_dispatch` が request list の空を見て commit する (Indexed Database API 3.0 §5.9
  step 8.3「If transaction's request list is empty, then run commit a transaction」、`request.rs:259`。checkpoint の auto-commit ではない) →
  `finalize_commit` が COMMIT して `IdbCommitDone` を queue → その task の後の checkpoint では B の `IdbStartTransaction` は積まれない (A は
  まだ `Committing` — K1×K3) → `IdbCommitDone` の task (A が `Finished`) → その task の後の checkpoint の末尾の `idb_schedule` で
  `pending_tasks` に B の `IdbStartTransaction` が積まれる (white-box)。この checkpoint では `cleanup_pending` の立った transaction は 1 つも無い
  (B の印は作った時の checkpoint で消えている) — 無条件の呼び出しの pin。A に `complete` の listener を付けた版では、積まれるのは listener の
  後の checkpoint (`Finished` は event の前に書かれる) で、`BEGIN` はそれでも `complete` の dispatch の後の task (K1×K6)。
- **X10 (backend の差し替え、C-2-queue。(c) は C-2-upgrade)**: 差し替えの時点で queue 済みの task が残る形 (r2 の R2-MIN-5。K1 により予約は同時に 1 つ
  なので、start の task と delete の task は別の版):
  - (a) 保持者の無い時に `vm.call` で T を作って put し、続けて B を作って put → `pending_tasks` に T の `IdbStartTransaction` (T は
    `StartQueued`、B は `Waiting`) → drain せずに別の backend を install → T・B の entry は消え、T・B の put の request は Done +
    AbortError (`abort_pending_idb_requests`)、`pending_op` は `None` (white-box) → `run_next_task` で残った start の task を進める → 何も
    しない (新しい backend に `BEGIN` しない — 新しい backend で `IdbTransaction::begin` が成功する、X4 の逆)。
  - (b) 古い backend に version 1 の `m` (接続は閉じる)、新しい backend にも version 1 の `m`。`vm.call` で D = `deleteDatabase('m')` と O = `open('m', 1)` → `pending_tasks` に D の
    `IdbDeleteStep`、O は `Queued` (D の後ろ) → install → 古い `m` は無く (D6)、D と O は Done + AbortError、`open_step` は `None` → 残った delete の task を進める → 何もしない (新しい `m` は version 1 の
    まま、O は判定されない)。
  - (c) (**C-2-upgrade**) `vm.call` で `open('m', 1)` → `IdbUpgrade` が queue 済みの時に install → 残った task を `eval` の drain で流す → `upgradeneeded` は出ず、request は Done + AbortError。同じ形で
    install の代わりに unbind する版も `upgradeneeded` は出ない (D5。base は entry が無くても出す)。C-2-queue は「start の task を進めた後」の版を足す (`run_next_task`)。
  - (d) (draft 14、D-iii) 古い backend と新しい backend の両方に version 1 の `m` を作り、別の database の T が保持中に `deleteDatabase('m')` → install → **古い** backend の `m` は無く
    (`get_version` が `None`)、T の未 commit の `put` も無い。新しい backend の `m` は version 1 のまま。delete の request は Done + AbortError で、残った task は何もしない。
  どれも続けて新しい backend で C を作って put → C は待たずに始まり complete する (古い `seq` が占有の問い合わせに残らない — K4×K7)。
  GC を 1 回走らせても古い request の entry は root にならない (wrapper を持たなければ prune される)。C-3 は (b)・(d) を `conn_queue` の形に
  書き直す (§5.4 の file の表)。
- **X11 (始まる前の explicit commit、C-2-queue)**: A が保持中に B に put して `B.commit()` → B の put は start で実行され、B は complete。
- **X12 (roadmap の宿題、`m4-12-platform-gap-roadmap.md` の `#11-idb-connection-queue` の行「ADD cross-txn deactivation-timing test
  when delivered」、C-2-queue)**: 2 つ目の transaction が配送されるようになったので、「request の無い兄弟の transaction は、後の task が見る前に
  commit されている」を足す。
- **X13 (aborted な最初の upgrade、C-2-queue)**: 無い database を `open('n', 2)` → upgradeneeded で `abort()` → open は AbortError。続けて
  `open('n')` (version 省略) は upgradeneeded を出さず version 0 の connection、`databases()` に `n` は出ない (§5.1 step 5・6、§5.8 step 3、
  databases() step 4.3.1)。既存の test がこの場合に「database が無い」を期待していれば、それを仕様の行で直す (D5)。
- **X14 (待っている transaction の `openCursor` は start の後の行を読む、C-2-queue)**: 空の store `s`。A (`s`, readwrite) が `put(1, 'k')`、
  同じ task で B (`s`, readonly) を作って `openCursor()` → B の cursor の最初の位置は `k` (値 1)。A の commit の前の行 (空 = `null`) を
  読まない。white-box: B の `openCursor` の時点で host の cursor 状態は位置なし (D4)。
- **X15 (同期の DataError は待っていても同期、C-1 で pin、C-2-ops で仕様の順、C-2-queue で待ちの版 (iii))**: 例は step ごとに分ける (r2 の R2-MIN-15):
  - (i) step 11.4.1: key path `id` で key generator の無い store に、値に `id` が無い `put({})` → 呼び出しが DataError を投げる (request を
    返さない)。
  - (ii) step 6 (clone の前): in-line key の store に `put({ get x() { globalThis.ran = true; throw 1; } }, 5)` → DataError で、getter は
    走らない (`ran` が立たない — clone の前の検査、D4、r2 の R2-IMP-2)。C-1 の pin (base と同じ)。
  - (iii) C-2-queue で、A が保持中の B に (i)・(ii) と同じ呼び出し → 同じく同期の DataError (B は待ったまま、request は作られない)。
  - (iv) C-2-ops の仕様の順 (D4 の (a)〜(c)、期待値が変わる — §5.3.1 の DoD (2)): in-line key の store に `put({}, Object.defineProperty([], '0', { get() { throw 1; }, enumerable: true }))`
    (index 0 の getter が throw する配列の key) → step 6 の DataError で getter の throw ではない (base は step 8 の変換が先で 1 を投げる —
    #1123 の後は実際に getter が走る)。
    step 11.2: key path の値が invalid な key (例: generator ありの key path `id` の store に `put({ id: {} })`) → DataError (base は invalid と
    failure を区別しない — D4 の (b))。
    step 11.4.2: generator ありで key path `a.b` の store に `put({ a: 1 })` (注入できない) → 同期の DataError (base は request の error)。
  - (v) step 10 の保存形式の guard と step 11 の順 (C-1 で base を pin、C-2-ops で draft 7 の順 — D4、R4-MIN-2):
    - generator の無い key path `id` の store に `put({ id: undefined })` → base は DataCloneError (guard が step 11 より先)、C-2-ops は
      **DataError** (§7.1 の「If value is undefined, return failure」→ 11.4.1。仕様どおり)。
    - generator の無い key path `id` の store に `put({ id: {}, x: NaN })` → base は DataCloneError (guard の NaN)、C-2-ops は **DataError**
      (`{}` は §7.4 の invalid type → 11.2。仕様の step 11 の DataError は guard の DataCloneError より先 — R4-MIN-2)。
    - generator ありの key path `id` の store に `put({ id: undefined })`・`put({ id: new Date(0) })`・`put({ id: new Uint8Array([1]) })` → base も
      C-2-ops も呼び出しが DataCloneError (C-2-ops では step 11 を通った後の guard — `undefined` は failure で注入の検査が真、Date は valid な
      Date の key、binary は `Unsupported` — D10)。仕様の期待値は違う (3 つとも成功: generator の key の注入、Date の key、binary の key) —
      仕様に対する既存の欠陥で、受け手は `#11-idb-structured-clone-storage` (保存形式) と、Date と binary を key に使うことについて
      `#11-idb-binary-key` (R4-MIN-3)。test の comment にこの 2 つの受け手と仕様の期待値を書く (core の期待値として固定するのではなく、
      guard の位置の記録)。
  - (vi) step 11.1 は clone (JS の値) の上 (C-2-ops、期待値が変わる — §5.3.1 の DoD (2) の add or put の群): generator ありの key path `id` の
    store に `put({ id: new Number(5) })` → 11.2 の DataError (clone は Number の wrapper で §7.4 の invalid。base は JSON が 5 に開いて key 5)。
    generator の無い key path `s.length` の store に `put({ s: 'abc' })` → success で key は 3 (§7.1 の String の `length`。base は JSON の
    `resolve_path` が failure で 11.4.1 の DataError)。
    generator の無い key path `t.length` の store に `put({ t: new String('ab') })` → success で key は 2 (draft 8、r5a MIN-3。clone では
    String の wrapper の own の `length` — §7.1 step 4 の Otherwise の枝、ECMA-262 §10.4.3.4 StringCreate step 8。JSON では `'ab'` の String
    の `length`。base は 11.4.1 の DataError)。
  - (vii) 評価は crate の `key_path` で、host に §7.1 の step を書かない (D10)。X15 (vi) の `s.length` は群 KP-1 の後 (JSON の上でも
    仕様どおり) に緑になり、`new Number(5)` は群 KP-2 の後 (clone の上) に緑になる — 群ごとに PR の説明の key path の群に並べる。
  - (viii) JSON の写しは script を走らせない (C-2-ops、期待値が変わる — D4、draft 12): `Object.prototype.toJSON` に hook を置いて
    `put({ a: 1 }, 5)` → hook は走らず、読み戻した値は `{a: 1}`。`Number.prototype.valueOf` を書き換えて `put({ n: new Number(5) }, 5)` → 書き換えた
    関数は走らず、読み戻した値は 5 (仕様の結果は Number object — HTML §2.7.4 step 9 が `[[NumberData]]` を保つ。primitive に開くのは保存形式の差で、
    受け手は `#11-idb-structured-clone-storage`。test の comment に書く)。C-1 の pin `x15_ii_control_the_hook_runs_for_a_put_that_passes_the_checks` は反転し、「clone は走った」の対照は own の
    getter に替える (`x15_ii_step_6_and_7_throw_before_the_clone_runs_script` の観測も同じ)。
- **X19 (cursor.update の in-line key の照合は clone の上で同期、C-2-ops の群 KP-2 — D4・D10、PM 1756)**: key path `id` の store に
  `{id: 1}` を置き、cursor を開いて (i) `cursor.update({})` (failure) → 呼び出しが DataError を投げ、record は変わらない (base は照合を
  飛ばして `{}` を書く — `cursor.rs:347`)。(ii) `cursor.update({ id: {} })` (invalid) → 同じく DataError (base は書く)。(iii)
  `cursor.update({ id: 2 })` (不一致) → DataError (base も同期の DataError — 期待値は変わらない)。(iv) `cursor.update({ id: new Number(1) })`
  → DataError (clone は wrapper で invalid。base は JSON が 1 に開いて一致し、書く)。(v) key path `s.length` の store で `{s: 'ab'}` (key 2)
  の cursor に `cursor.update({ s: 'cd' })` → success (§7.1 の String の `length` で 2 と一致)。(vi) `cursor.update({ id: 1, x: NaN })` →
  DataCloneError (照合は通り、guard が後)、`cursor.update({ id: 9, x: NaN })` → DataError (step 9.2 が guard より先)。(vii)
  `cursor.update({ id: new Uint8Array([1]) })` → DataError (draft 8、r5a IMP-2: kpk は binary の key で `Unsupported`、binary の無い effective
  key と等しくなり得ないので step 9.2 の不一致。guard の DataCloneError ではない)。仕様: §4.9 update step 8・9。
- **X20 (index の key は §7.1 の algorithm、C-2-ops の群 KP-1 — D10)**: put の時と `createIndex` の既存の行の両方で (同じ値を、index を作って
  から put する版と、put してから `createIndex` する版): key path `s.length` の index に `{s: 'abc'}` → index の key 3 (base は record なし)、
  key path `''` の index に値 `'v'` (out-of-line の store) → key `'v'` (base は
  record なし)、multiEntry の `tags` に `{tags: [1, 1, {}, 2]}` → key 1 と 2 の 2 record (base と同じ — 重複と invalid の要素を除く)、
  `n` の index に `{n: null}` → record なし (base と同じ — invalid)。読むのは `index.get` / `index.getAll`。保存形式の差の記録として、`t` の
  index に `{t: new String('ab')}` → key `'ab'` の record (clone なら invalid で record なし — 受け手 `#11-idb-structured-clone-storage`、
  test の comment に書く)。仕様: §2.6、§6.1 store a record step 5.1・5.2、§7.1、§7.4。(draft 7 の `a.0` の case は外した — valid な key
  path ではなく `createIndex` が SyntaxError を投げる、r5a IMP-1。)
- **X21 (`createObjectStore` / `createIndex` の key path の文法と step の順、C-2-ops — D10、PM 1758 補正・draft 9)**: どの呼び出しも upgrade の
  中で `try` / `catch` で受け、例外の名前を記録して続ける (受けないと例外が upgradeneeded の listener から出て upgrade の transaction が
  abort し、`objectStoreNames` を確かめる前に終わる — r5)。確かめるのは upgradeneeded の中の `db.objectStoreNames` / `store.indexNames` と
  記録した名前。
  - (i) 負: `db.createObjectStore('s', {keyPath: 'a.0'})` → SyntaxError、store は作られない (`objectStoreNames` に `'s'` が無い)。base は検査
    せず store を作る (`database.rs:92-133`)。仕様: §4.4 createObjectStore step 5、§2.5 (`0` は IdentifierName ではない)。
  - (ii) 正 (draft 9、R5-IMP-1): `createObjectStore` の keyPath `'café'`・`'名前'`・`'a.$b'` の 3 つの store が作られ、例外は無い (base
    と同じ — C-2-ops の検査を足しても失敗が増えないことの pin)。同じ 3 つの key path の `createIndex` (out-of-line の store の上) も成功し
    `indexNames` に出る (`'café'`・`'名前'` は base の SyntaxError から反転、`'a.$b'` は base と同じ)。仕様: §2.5、ECMA-262 §12.7.1
    (`é`・`名`・`前` は ID_Start / ID_Continue、`$` は IdentifierStartChar / IdentifierPartChar)、§4.5 createIndex step 7。
    ZWNJ を含む part `'a\u200Cb'` (JS の文字列の escape で U+200C の 1 文字) も同じく `createObjectStore` と `createIndex` で成功する
    (`createIndex` は base の SyntaxError から反転)。crate の unit test は ASCII の分類で文法だけを見るので (§5.3)、host が渡す lexer の
    述語での Unicode の振る舞い (非 ASCII・ZWNJ) はこの (ii) が持つ (draft 11、PM 1763)。
  - (iii) step の順 (draft 9、R5-MIN-1): `db.createObjectStore('existing')` の後に `db.createObjectStore('existing', {keyPath: '',
    autoIncrement: true})` → ConstraintError (InvalidAccessError ではない)。対照としてまだ無い名前 (`'fresh'`) で同じ options → InvalidAccessError
    (step 8 は残る)。base は 1 つ目が InvalidAccessError。仕様: §4.4 createObjectStore step 6・step 8。
- **X16 (open の判定は古くならない、C-2-queue で反転)**: 2 つの形 (r2 の R2-MIN-3):
  - (i) 無い database に同じ task で `open('n', 3)` と `open('n', 2)`。C-2-queue の後: 1 つ目は upgradeneeded (old 0、new 3) → success (handler で接続を `close()` する — (ii) が C-3 の後も
    blocked にならないように)。2 つ目は
    1 つ目の upgrade が finished の後に判定され VersionError (§5.1 step 7)、その error は 1 つ目の success の後。database の version は 3。
    base (C-1 の pin): 1 つ目の `open_database` が version 3 を `BEGIN` の前に、transaction の外 (autocommit) で書く
    (`elidex-indexeddb/src/database.rs:70` の `set_version`、`BEGIN` は後の `factory.rs:154`) ので、2 つ目は呼び出しの場で、1 つ目の
    upgrade が終わる前に書かれたその 3 を読んで VersionError を決め、`BEGIN` には届かない — 最終の結果は同じで、違うのは判定の時点
    (1 つ目の upgrade の finished を待たない)。pin は 2 つ目の error が 1 つ目の success より前に届く event の順を記録する。
  - (ii) 続けて `open('n', 4)` と `open('n', 4)`。C-2-queue の後: 1 つ目だけが upgradeneeded、2 つ目は 1 つ目の upgrade の finished の後に
    version 4 を読み success (upgradeneeded なし) で、その success は 1 つ目の success の後。base: 2 つ目は呼び出しの場で、1 つ目が
    upgrade の終わる前に書いた 4 を読み (`:88` の `set_version`、同じく autocommit)、upgrade の途中で success の connection が作られる (§5.1 step 3 の待ちが無い)。pin はその event の順を記録する。
  C-2-queue の期待値の変化は §5.3.2 の DoD (3) の一覧。
- **X17 (待っている open / delete の request の GC、C-2-queue)**: database `n` (version 1、接続は閉じる) を作り、別の database の A が保持中に、wrapper を変数に置かない
  `indexedDB.deleteDatabase('n').onsuccess = cb1` と `indexedDB.open('n', 1).onsuccess = cb2` → GC → A が終わる → `cb1` → `cb2` (間に upgradeneeded、old 0)。delete は占有を、open は
  delete を待つので、どちらも task に載っていない — 支えるのは `open_step` の root の arm だけ (D5)。arm を外した形で赤になることを確かめる。
- **X18 (占有の予約が残らない、C-2-queue、r2 の R2-IMP-3)**: `IdbDeleteStep` と upgrade の start の task のどの結果の後も次が始まること。(i) delete の成功: `deleteDatabase('n')` (`n` はある) と同じ task で
  database `m` の T を作って put → delete の success の後に T が始まり complete する (white-box: 削除の task の後に `open_step` が `None`)。(ii) delete の失敗 (`IdbDeleteStep` が queue された後に、white-box で
  backend の metadata の表を落とす — 先に落とすと先頭の有無の読みが失敗し、占有に届かない) → request に `error`、その後 T は始まる (T の結果は問わない)。(iii) `begin_upgrade` の失敗 (white-box で
  backend の `BEGIN` を失敗させる — 先例は X4 の 2 回目の `begin`: 保持中の handle を entry の外で開いておく) → open の request に `error`、
  upgradeneeded は出ず、upgrade の transaction は `Finished`。外の handle を rollback した後、同じ名前の `open` は version 0 からの upgrade として進む (作成は残り得る — §5.1 step 6)。
- **X22 (R-1、C-2-ops)**: 値 `{v: 1}` の record の cursor で、`success` の handler の中で `cursor.delete()` の後に (i) `cursor.update({v: 2})` → `success`、
  result はその key、読み戻すと `{v: 2}` の record がある。(ii) 2 回目の `cursor.delete()` → `success` で result は undefined。(iii) `store.delete(key)` で
  消した後の `cursor.update` も (i) と同じ (base は `cursor.delete()` で消した時だけ例外)。仕様: §4.9 update の NOTE、§6.1、§6.4。
- **X23 (R-2、C-2-ops)**: unique index `u` を持つ store に `{u: 1}` と `{u: 2}`。(i) 1 件目の cursor で `update({u: 2})` → `error` (ConstraintError) を
  `preventDefault()` → transaction は complete、record は `{u: 1}` のまま、index `u` の 1 は 1 件目・2 は 2 件目を引く。(ii) `autoIncrement` の store に
  unique index: `add` が key 1、違反する `add` の `error` を取り消し、次の `add` の key は **2** (base は 3 の見込み)。仕様: §5.6 step 5.4、§2.11。
- **X24 (R-3、active / inactive、C-2-ops)**: cursor の配送の後に white-box で record の表を落とし、`cursor.continue()` → 呼び出しは投げない →
  cursor の request に `error`。(i) 取り消さない → `tx.error` は `request.error` と同じで abort。(ii) `preventDefault()` → abort しない。handler の中の
  `cursor.key` は前の位置のまま、もう一度 `continue()` は InvalidStateError (got value flag は偽)。`advance(2)`・`continuePrimaryKey` も同じ表。
  対照: `continue` の方向に合わない key は同期の DataError、`advance(0)` は TypeError のまま (表が落ちていても — 検査は実行の前)。仕様: §4.9 continue step 4〜11、§5.10 step 8.3・8.4、§6.7。
  **組み立て**: C-2-ops では `vm.call` で `openCursor` まで走らせ (その場で位置が決まる)、表を落としてから task を流す。C-2-queue の後は `openCursor` が start の
  task で走るので、`run_next_task` で start を 1 つ進めてから落とす。期待値は同じ。
- **X25 (R-3、committing)**: (i) (C-2-ops。組み立ては X24 と同じく C-2-queue で動く) `cursor.continue(); tx.commit()` → `error` を取り消しても abort し
  `complete` は来ない。`request.error.name` は `AbortError`、`tx.error` は backend の error。(ii) (C-2-ops) 1 つの transaction に、成功する `put`・失敗する
  `add` (同じ key 2 回目)・成功する `put` を置いて `tx.commit()` → 1 つ目は `success`、2 つ目と 3 つ目は AbortError の `error` (§5.5 step 6)、
  `tx.error.name` は `ConstraintError`、`abort` が 1 回。(iii) (C-2-queue) (ii) と同じ列を、A が保持中の B に置いて `B.commit()` → 結果は (ii) と同じ (start の
  task の中の失敗)。仕様: §5.6 step 5.3、§5.5 step 5・6・7。
  **この期待値のうち仕様が 1 つに決めない部分** (D4 の **[VM-defined]**: committing かどうかを配送の時点で見る。test の comment に書く): (i) 操作が `commit()` より前に終わっていれば step 5.3 は
  当たらず、元の error が届いて、取り消せば `complete` になる結果も仕様は許す。(ii)(iii) 1 つ目の `put` の `success` も決まっていない — list から外れるのは配送の task の中 (step 5.6.1) なので、
  その前に abort が走れば AbortError になり得る。(iii) では start が `commit()` より後なので committing であることは決まる。どの結果でも、abort した時の `request.error` と
  `tx.error` の値は仕様が決める。
- **X26 (upgrade の transaction は `upgradeneeded` まで見えない、C-2-upgrade)**: `vm.call` で `open('n', 1)` → `open()` の直後に
  `req.transaction === null`、`req.readyState === 'pending'`、`req.result` は InvalidStateError → `upgradeneeded` の中で `req.transaction` は versionchange の transaction で、
  `createObjectStore` が成功する。listener が 2 つある時、2 つ目の中でも成功する (listener の間の checkpoint が inactive にしない — K3×K5)。
  base は `open()` の直後に transaction が見える。**C-2-queue が足す点**: upgrade の start の task の後 (`run_next_task`) も `null` と `pending` のまま、delete の後ろで checkpoint に判定された open も同じ。
  仕様: §5.7 step 5・10.1〜10.6、§2.8.1。
- **X27 (start の task の途中の収集、C-2-queue)**: A が保持中の B に、wrapper を変数に置かずに `put`・`openCursor`・`getAll` を置く。B の start の task の間に
  収集を置く (k 回目の割り当てを 1 つずつ — 上の「収集を置く」) → 3 つの request はどれも配送され、cursor の `success` は位置を持つ。見るのは C-2-queue が
  足すもの — 実行を待つ request と、記録の時に置いた `deferred` の cursor への辺 — だけで、値の変換の root は conv-root の test が持つ。
- **X28 (delete は先の transaction の後、C-2-queue)**: (i) 同じ関数の中で A に `put` し、`db.close()` してから `deleteDatabase(name)` → A の `success` → `complete` →
  delete の `success`。その後の `open(name, 1)` は `upgradeneeded` (old 0)。(ii) C-1 の `c1_put_after_a_clone_that_deletes_the_database_…`・`c1_add_…`
  の置き換え: put する値の own の getter が `deleteDatabase` を呼び、`put` の後に `db.close()` → put は成功し、削除は transaction の後。(iii) delete の予約の間に backend を
  差し替えた時は X10 (d) と同じ。どちらも接続を閉じるので、期待値は C-3 の後も同じ (閉じなければ仕様は blocked で待つ — §5.3 step 9。C-3 の Y4)。
  仕様: §2.7.1 step 2、§2.8.1、§5.2 step 3、§5.3 step 9〜12。
- **X29 (`continuePrimaryKey` の検査の順、C-2-ops)**: upgrade の中で store を source にした cursor の `success` の handler が、その store を消してから
  `cursor.continuePrimaryKey(1, 1)` → InvalidStateError (step 3。base は step 4 の InvalidAccessError が先)。
- **X30 (配送と abort の途中の収集、C-2-ops — D4 の root)**: 変数に何も置かず、transaction に失敗する `add` (同じ key 2 回目) を置いて `commit()`。`add` の request の `onerror` と
  transaction の `onabort` が global に名前を書く。k 回目の割り当てに収集を置いて配送の task を流す → どの k でも `error` (`request.error.name` = AbortError) → `abort`
  (`tx.error.name` = ConstraintError)。失敗する `add` の後にもう 1 つ request がある版と、committing でない版 (取り消さない `error` からの abort) も同じ。赤になる形: `abort_transaction` の
  scope と、配送の scope の移動の **両方** を外す (片方だけでは緑 — もう片方と queue 済みの `IdbDeliver` が保つ。D4、E-iv)。仕様: §5.5 step 5〜7。
- **X31 (upgrade の要らない open は transaction を待たない、C-2-queue — D-ii)**: (i) database `m` の T を、`get` の `success` の中で次の `get` を置き続けて保ち、同じ task で `open('other', 1)`
  (既にある version 1 の database) → open の `success` が T の complete より前に届く。その handler が印を立て、`get` を置くのを止めると T は complete する。`get` の回数に上限
  (50) を置き、印の前に上限に達したら assert で落とす (待たされる実装で test が終わらなくならないように)。
  (ii) 同じ形で、version 2 の `other` に `open('other', 1)` → VersionError が T の complete より前。(iii) T が **同じ** database の (upgrade でない) transaction → (i) と同じ。(iv) T が `other` の
  record を書いた後に abort する版 → open の結果は変わらない。(v) T の途中の `open('other', 2)` (upgrade が要る) → upgradeneeded は T の complete の後 (X7 と同じ)。
  仕様: §5.1 step 3・7・8〜11。
- **X32 (同じ名前の open request の順、C-2-queue)**: 同じ関数の中で (i) version 1 の `n` (接続は閉じる) に `deleteDatabase('n')`・`open('n', 1)` (open は `Queued` のまま返り、削除の task の後の checkpoint で判定される) → delete の success → upgradeneeded
  (old 0) → success。(ii) 別の database の A が保持中に (i) → 順は同じで、どちらも A の complete の後。(iii) 保持中の A の後ろで `open('n', 2)`・`open('n', 2)` → 1 つ目は呼び出しの中で判定され、2 つ目は 1 つ目の upgrade が
  `Waiting` の間も判定されず (white-box: `open_step` が `Queued`)、1 つ目の success の後に success (upgradeneeded なし)。(iv) `upgradeneeded` の handler の中で `open('n')` → その upgrade の
  finished の後に判定される。handler が abort した版では、1 つ目の `error` の後に version 0 の connection (X13)。(v) crate の `open_step_heads` の表: 名前が混ざる列・同じ名前の最小・
  先頭が既に動いている名前は何も返さない・`upgrading` の名前は返さない・**返す順は `queue_seq` の順** (これを固定するのはこの表だけ — D5)。(vi) 前に何も並んでいない `open()` は呼び出しの中で判定され
  (white-box: `vm.call` の直後に `open_step` が `None`、`IdbDeliver` が queue 済み)、`success` は `open()` の後に付けた listener に届く。(vii) **無い database の delete は占有を
  待たない**: X31 (i) と同じ形 (`get` の回数の上限つき) で database `m` の T を保ち、`deleteDatabase('absent')`・`open('absent', 1)` → delete の `success` が T の complete より前に届き、その handler が loop を
  止める。`open('absent', 1)` の upgradeneeded (old 0) は delete の `success` と T の complete の後。white-box: `IdbDeleteStep` は一度も queue されず、versionchange の送出も無い。仕様: §5.1 step 3、§5.3 step 3・4、§5.7 step 6 の NOTE。
- **X33 (待っている削除は unbind で失われず、順が見える、C-2-queue — D-iii、PM 2774)**: backend は test が作って install した `Rc` で、unbind の後に直接読む。
  (i) version 1 の `b` (接続は閉じる)、開いた transaction は無い。bracket の中で microtask から `deleteDatabase('b')` → `drain_microtasks` だけ (task を流さない) → unbind → backend の
  `get_version("b")` は `None`。(ii) **順**: database `a` の T に `put` を置き、`run_next_task` で start だけを進める (`BEGIN` と、未 commit の書き込み) → 同じ bracket で `deleteDatabase('b')` →
  `drain_microtasks` → unbind → `b` は **無く**、T の record も **無く**、接続は autocommit。この 1 つの test が 3 つの順の間違いを区別する: 削除が rollback より前なら `DROP` が T の `BEGIN` の
  中に入って戻り `b` が残る。clear が削除より前なら entry が無く `b` が残る。rollback が抜ければ autocommit にならない。初めの 2 つは入れ替えた形で 1 回ずつ走らせて赤を見る
  (1 つ目は debug の build では D6 の `debug_assert!` が先に落ちるので、それを外した形で `b` が残ることも見る)。
  (iii) 削除する database が T と同じ `a` の版 → `a` は無い。rebind の後の `open('a', 1)` は upgradeneeded (old 0)。(iv) 待っている `open('c', 1)` (`deleteDatabase('c')` の後ろに並んで判定の前の版と、判定が済んで upgrade の start の前の版) →
  unbind の後、`c` は無い。(v) どの版でも、unbind の後に request の listener は 1 つも走らず、残った task を流しても何も起きない。(vi) (i) の版で
  `take_pending_idb_versionchange_requests` に `b` の削除の要求が 1 件ある (base と同じ)。(vii) (E-v) `deleteDatabase('b')` を呼んだ後、unbind の前に origin の設定を変える → その要求の origin は
  呼び出しの時のもの。仕様: §5.3 step 11。bracket の終わりで行うことは VM-defined (D6)。
- **X34 (判定・削除の task・失敗した `BEGIN` の途中の収集、C-2-queue — D-iv・E-i・E-iv)**: k 回目の割り当てに収集を置いて task を 1 つずつ進める。request は変数に置かない。(i) 割り当てのある
  行ごと。open の行は **checkpoint で判定される形** にする (同じ名前の delete の後ろに並べる — `open()` の中の判定では収集が止まっている): UpgradeNeeded → `upgradeneeded` の `result` が connection、その
  `transaction` の `db` が同じ connection で、`createObjectStore` が成功する。Success・VersionError は upgrade の後ろに並べる (`success` の `result` が使える connection、`error` に error の名前)。
  読みの失敗 (open と delete) と削除の失敗 (表を落とす時点は X18 (ii)) → `error` に error の名前。赤になる形: `decide_open_head` の scope から request を外す (割り当てのあるどの行でも)、connection を外す (UpgradeNeeded の行だけ)。
  (ii) `BEGIN` を失敗させる (X18 (iii) と同じ white-box) **普通の** transaction に、記録された request 2 つ → どの k でも `error` 2 回 (AbortError) → `abort` 1 回。赤になる形: `abort_transaction` の
  scope を外す (記録された request には task が無い)。upgrade の transaction の版 (open の request に `error` 1 回) は、list が空で割り当てが無いので scope の固定には数えない。
- **X35 (delete の後に作った transaction の記録、C-2-queue。C-3 で反転)**: 開いた接続 `db` で、同じ関数の中で `deleteDatabase(n)` の後に `db.transaction('s', 'readwrite')` を作って `put` →
  作成は例外にならず、`put` の request に NotFoundError、transaction は abort (base は `transaction()` が同期の NotFoundError)。test の comment に「仕様では transaction が先に終わり、delete は
  接続の close を待つ (§5.3 step 9)。C-3 が反転する」と書く — 途中の状態の記録で、core の期待値ではない。
- **X36 (変換の後の検査し直し、C-2-ops — E-v)**: record 3 件の cursor の `success` の中で、index 0 の getter が `cursor.continue()` を呼ぶ配列 `arr` を作り、(i) `cursor.continue(arr)` → 内側は受理され、外側は
  InvalidStateError (got value flag が偽)、次の位置は 2 件目で 1 件も飛ばない。(ii) getter が `tx.abort()` を呼ぶ版 → 外側は TransactionInactiveError。(iii) `continuePrimaryKey(arr, 1)` (index の cursor) も
  (i) と同じ。(iv) getter が `cursor.continue()` を呼び、かつ key が方向に合わない版 → InvalidStateError (`cursor_checks` の DataError より先)。(i)〜(iii) は base も同じで、
  R-3 の組み替えで失わないことの pin。検査し直しの位置は **[VM-defined]** (D4) — test の comment に書く。
- **crate `key_path` (C-2-ops、D10)**: 2 つの実装の両方で同じ表を回す (crate の JSON の実装の表は `key_path.rs` の `mod tests` で群 KP-1、
  host の `JsCloneValue` の表は `elidex-js` の unit test で群 KP-2 — r5a MIN-4。入力の値の形だけが違う同じ case の並び):
  - §7.1 evaluate: 入れ子の object の key path (`a.b.c`)、own でない (prototype の上だけの名前は clone / JSON に無いので、own の property が
    無い case)、途中の値が Object でない (`a.b` に `{a: 1}`) は failure、**値が undefined なら failure** (host の実装だけ — JSON は undefined を
    持たない。null は failure でなく値 → §7.4 で invalid)、空の key path は値そのもの。(draft 7 の配列の index の segment `a.0` の case は
    外した — valid な key path ではない、r5a IMP-1。)
  - **String と Array の `length`**: `'abc'` → 3、UTF-16 の code unit で数える (`'😀'` → 2、host の実装と JSON の実装の両方)、`[]` → 0、
    `[1, , 3]` の `length` → 3 (host の実装)、`length` の後に続く segment (`s.length.x`) は failure (Number は Object でない)。
    String の wrapper: `{t: new String('ab')}` に `t.length` → 2 (host の実装は own の `length` の Otherwise の枝、JSON の実装は `'ab'` の
    String の枝 — r5a MIN-3)。
  - list の key path: `['a', 'b']` → 配列の key `[a の key, b の key]`、要素の 1 つが failure なら全体が failure (§7.1 step 1.3.3)、要素が
    invalid なら全体が invalid (§7.4 の Array の変換)。
  - Blob / File の属性 (host の実装だけ): `size`・`type`・`name`・`lastModified`。
  - §7.4 convert: NaN は invalid、Date (NaN の Date は invalid)、String (UTF-8 に写せないものは invalid — VM-defined)、binary は
    `Unsupported`、hole を持つ配列は invalid、循環する配列と深さ 65 の配列は invalid、それ以外の型は invalid。`Unsupported` と `Invalid`
    の要素が混ざる配列は invalid (`[new Uint8Array(1), {}]`・`[{}, new Uint8Array(1)]` の両方の順、host の実装 — r5a MIN-2)。multiEntry: 無効な要素を除き、
    重複を除く、配列でない値は普通の変換。
  - §7.2 check: `a.b` に `{a: 1}` は false、`{}` は true (own でない途中で true)、`{a: {}}` は true、`a.b` に `{a: [ ]}` は true (Array)。
  - `extract_key` の 4 つの結果 (`Failure` / `Invalid` / `Unsupported` / `Key`) と、`check_put_key_post`・`cursor_checks::check_cursor_update_key` の表
    (failure・invalid・不一致・`Unsupported` の扱い — D10。`check_cursor_update_key` では `Unsupported` は不一致で DataError — r5a IMP-2)。
- **crate `cursor_checks` (C-2-ops、D-i)**: 4 つの方向 × key の大小 (`check_continue_key`)、source 2 種 × 4 つの方向 (`check_continue_primary_key_source`)、方向 2 つ × key の大小 × 等しい時の
  primary key の大小 (`check_continue_primary_key`)、0 と 1 (`advance_count_is_valid`)。
- **crate (C-1・C-2-queue)**: `RequestOperation::execute` の表 (今の `ops::*` / `cursor::*` と同じ結果)、`check_put_key_pre` の表 (add or put step 6・
  7 — 値を取らない) と `check_put_key_post` の表 (step 11 — C-1 は 11.4.1、C-2-ops で入力を `KeyPathEval` と注入の可否にし 11.2・11.4.2 を足す)、`IdbCursorState::new` が backend を読まないことと `position_first` が最初の行を読むこと。`next_occupant` の表 (mode ×
  scope の重なり × `StartStage` × finished。finished の予約は占有中に数えない — K1)、`decide_open` が書かないこと、`begin_upgrade` の
  作成が version 0 であることと段ごとの失敗 (作成の失敗・`BEGIN` の失敗で作成が残る・version の書き込みの失敗で ROLLBACK)、version の
  書き込みの後の rollback で version が戻ること (`abort_upgrade` の test 2 本の置き換え — §5.3.2 の DoD (3))、`list_databases` が version 0
  の行を返さないこと (databases() step 4.3.1、§10 P1)、`database_version` が無い database (`None`) と version 0 (`Some(0)`) を分けること。

**層 1 (C-3)**

- **Y1 (同じ VM の他の接続への versionchange)**: `c1 = open('n', 1)` の後 `open('n', 2)` → `c1` に versionchange (old 1、new 2)。`c1` が
  handler で `close()` → blocked は出ず、upgradeneeded → success。
- **Y2 (blocked と待ち)**: Y1 で `c1` が閉じない → versionchange の後に blocked (old 1、new 2)。後の task で `c1.close()` → その後の
  checkpoint で upgradeneeded。
- **Y3 (close pending の接続も openConnections に入る)**: `c1` に transaction A (request あり) が残る時に `c1.close()` → 同じ task で
  `open('n', 2)` → `c1` に versionchange は出ない (close pending — §5.1 step 10.2)、open の request に **blocked が出る** (old 1、new 2。
  `c1` は close pending だが A が残るので closed でない — §5.1 step 10.1・10.4)、upgradeneeded は A の complete の後 (§5.2 step 3、
  step 10.5)。draft 3 の定義 (close pending を除く) なら blocked は出ず、待ちも層 2 が隠すので、blocked の assert がその定義で落ちる。
- **Y4 (delete は他の接続を待つ)**: `c1` が開いている時に `deleteDatabase('n')` → `c1` に versionchange (new = null) → 閉じなければ
  blocked → 閉じたら success (oldVersion = 1)。
- **Y5 (§2.2 の経路: delete は別の名前の保持者の transaction に入らない)**: 前提として db `b` を作る (`open('b', 1)` で store を作り、
  success の後に `close()`)。db `a` の A が保持中に `deleteDatabase('b')` → 削除は A の finished の後 (white-box: `IdbDeleteStep` が A の
  `Finished` まで queue されない)、success の oldVersion は 1。A を abort させる版で、`b` の削除が戻らないこと (後の `databases()` に `b`
  が無い)。
- **Y6 (connection queue の順)**: 同じ名前に `open(2)`・`deleteDatabase`・`open(3)` を同じ task で。`open(2)` の success の handler で
  その接続を `close()` する (閉じないと delete は blocked で待つ — Y4 の形)。→ upgrade (2) が終わってから delete (oldVersion 2)、delete が
  終わってから open (3) が新規作成として upgradeneeded (old 0)。
- **Y7 (名前が違えば待たない)**: `open('a', 2)` が blocked の間に `open('b', 1)` は進む。
- **Y8 (GC)**: wrapper を持たない `indexedDB.deleteDatabase('n')` が blocked の間に GC → 閉じた後に削除が走る (root の arm)。
- **Y9 (open の判定は先頭で)**: `open('n', 2)` の upgrade の途中で `open('n')` (version 省略) → 判定は upgrade の finished の後で、
  version 2 の connection になる (K5×K8)。
- **Y10 (version 0 の database の delete)**: X13 の後に `deleteDatabase('n')` → 存在するので §5.3 step 4 を通り、version 0 の接続が
  開いていれば versionchange (old 0、new null)。success の oldVersion は 0。
- **Y11 (event は handler が返るまで「送られた」にならない、§10 U-C11)**: `c1 = open('n', 1)` の後 `open('n', 2)`。`c1` の versionchange
  の handler が、先に `indexedDB.open('other', 1)` (作成の直後の `idb_schedule`) を呼び、その後に `c1.close()` → blocked は出ず、
  upgradeneeded → success (§5.1 step 10.3・10.4)。**listener が 2 つの版**
  (draft 12): 1 つ目は何もせず、2 つ目が `c1.close()` → blocked は出ない (1 つ目の後の checkpoint が `idb_schedule` を呼ぶ — D8)。
- **Y12 (先の handler が閉じた接続には送らない)**: `c1`・`c2` を `open('n', 1)` で開き、`open('n', 2)`。`c1` の versionchange の handler
  が `c2.close()` → `c2` に versionchange は出ない (§5.1 step 10.2 の NOTE)。
- **Y13 (backend の差し替え、C-3)**: 差し替えの時点で層 1 の task が queue 済みで残る形を 3 つ (r2 の R2-MIN-5。どれも `vm.call` で作って
  drain せずに install し、`run_next_task` で残った task を進める):
  - (a) `c1` が開いたまま `vm.call` で `open('n', 2)` → `pending_tasks` に `c1` への `IdbVersionChange` → install → open の request は
    Done + AbortError、`conn_queue` は `None` (white-box) → 残った versionchange の task は何もしない (`c1` の handler が走らない)。
  - (b) (a) の versionchange を流して `Notified` → `IdbBlocked` が queue 済みの時に install → 残った blocked の task は何もしない (request
    に blocked が出ない)。
  - (c) 開いた接続の無い `n` に `vm.call` で `deleteDatabase('n')` → 層 1 を抜けて `StepQueued`、`IdbDeleteStep` が queue 済みの時に install
    → 残った delete step の task は何もしない (新しい backend に同じ名前で作った `n` が消えない)。
  続けて新しい backend で `open('m', 1)` → 待たずに upgradeneeded → success (古い `queue_seq` / `seq` が残らない — K4×K7)。GC を走らせても
  古い open の request は root にならない。
- **Y14 (listener だけを持つ接続は GC されず versionchange を受ける、§4.4)**: `indexedDB.open('n', 1).onsuccess = (e) => {
  e.target.result.onversionchange = (ev) => { globalThis.got = ev.newVersion; ev.target.close(); }; }` (接続を変数に置かない) → success の後
  に GC → `open('n', 2)` → `got === 2` で、blocked は出ず upgradeneeded → success。対照: listener を付けない版では GC の後に接続の entry が
  prune され、`open('n', 2)` は versionchange も blocked も無く進む (§4.4 の後半「GC されたら closed」)。
- **Y15 (blocked の削除と unbind、C-3)**: 開いた接続のある `n` への `deleteDatabase('n')` が blocked の時に unbind → `n` は無い (接続は表の clear で closed。D6)。X33 を
  `conn_queue` に書き直した版もここに並べる。
- **crate (C-3)**: `conn_queue_heads` の表 (名前が混ざる列・同じ名前の中の最小の `queue_seq`・名前ごとに 1 つ、r2 の
  R2-IMP-1)、`ConnQueueStage::accepts` の表、`ConnQueueStage::advance` の全遷移の表 (段 × 判定 × openConnections の事実 × upgrade の transaction が残るか)、`facts_needed` の表 (段 × 判定。要らない事実は `advance` の答えを変えず、要る事実は変える)、`OpenConnections`
  の 3 つの問い (close pending の接続を含む集合で、versionchange の相手・blocked の条件・待ちの終わり — Y3 と同じ事実で blocked が真)、
  `should_fire_versionchange`。**U-C11 の判定**: `advance` は `Notifying` から自分で `Notified` に進まない (相手が 0 になっていても)、
  `after_versionchange_task(remaining = true)` は `Notifying` のまま、`remaining = false` で `Notified`、`Queued` は相手が 0 なら `advance`
  が `Notified` へ。`HeadDecision` / `database_version` / `delete_step` (version 0 の database を含む、削除の失敗が error を返す)。

**共通**

- **既存の test**: `tests_indexeddb*.rs` (7 file、`_common` を含む) と upgrade の test はすべて緑のまま (C-2-queue の X13 の直しを除く)。
- **bracket をまたぐ版** (X1 の bracket 版: A が bracket の終わりに開いたまま → 次の bracket で B を作る → B は待ち、A の配送の後に
  始まる。Y2 の bracket 版: blocked の open が bracket をまたいで残り、後の bracket の `close()` で進む) は PR-0b の前は `unbind` の
  消去で成り立たないので、PR-0b の test。PR-0 plan §6 の T-4 (X1 の bracket 版)・T-5 (Y2 の bracket 版) に draft 4 で書いた (§8)。
- **supported surface の守り方** (CLAUDE.md「Supported-surface testing」、PM 1741 の Q3 → (a)): IndexedDB の WPT subset は宣言しない
  (`elidex-wpt` の suite は `cascade` だけ — §10 U-C5。C は subset を足さない)。C が変える面は次の test で守る:
  - engine-independent な unit (crate `elidex-indexeddb`): `key_path.rs` (NEW: C-2-ops) の §7.1・§7.2・§7.4 の表 (D10)、`cursor_checks.rs` (NEW: C-2-ops) の表 (D-i)、`scheduling.rs` (NEW: C-2-queue) の `next_occupant`・`open_step_heads` の表と、段の遷移・
    openConnections・U-C11 の判定 (C-3)、`request_op.rs` (NEW: C-1) の `RequestOperation::execute` の表、`ops.rs` の `check_put_key_pre` / `check_put_key_post` (C-1、C-2-ops で 11.2・11.4.2)、
    `cursor.rs` の作成と位置の分割 (C-1)、`database.rs` の `decide_open` / `begin_upgrade`・rollback・`list_databases` の version 0・`database_version` / `delete_step` (C-2-queue、送出の判定の分離は C-3)、`transaction.rs` の X4。
  - VM の integration (crate `elidex-js`): `vm/tests/tests_indexeddb_scheduling.rs` (C-1、C-2-queue) の X0〜X18・X27・X28、`tests_indexeddb_upgrade.rs` (NEW: C-2-upgrade) の X26・X10 (c)、`tests_indexeddb_open_step.rs` (NEW: C-2-queue) の X31〜X35、`tests_indexeddb_key_path.rs` (NEW: C-2-ops) の X15 の新しい例・
    X19〜X21、`tests_indexeddb_failed_operations.rs` (NEW: C-2-ops) の X22〜X25・X29・X30・X36、
    `vm/tests/tests_indexeddb_connection_queue.rs` (NEW: C-3) の Y1〜Y15、既存の `tests_indexeddb*.rs` (7 file)。
  - WPT: IndexedDB の subset は宣言しない (PM 1741、§7 Q3)。受け手も slot も立てない — 上の 2 つが C の変える面の守りのすべて。
  これらの新しい失敗は core supported surface の失敗として block する。

---

## §7. PM への問い

決まったこと (PM 1738、問いではない):
- Q1 → **(C-i)**: connection queue をこの plan で PR-0b の前に作る。(A)・(C-ii) は棄却 (§9)。
- Q2 → **分割 C**: C-1 / C-2 / C-3 の 3 PR (PM 2771 で C-2 は 2 つに — 下の Q7)、順は §2.3。
- (確認) U9 は production の経路で起き得る (PM 1737 の事実、経路は §10 U-C1 の答えで確定)。PR-0 plan §4 D1 の「U9 が起き得るなら実装の
  前に PM に返す」は PM 1737 が C の切り出しで答えた、と読んでいる。

- Q3 → **(a)** (PM 1741): IndexedDB の WPT subset は宣言しない。守る test は §6 の「supported surface の守り方」に名指した。
- D9 は採用で、棄却した (A) ではない (PM 1741、D9 の冒頭)。U-C4 は仕様への適合の変更として採用 (PM 1741、D5)。PR-0b への入力 (v) は
  受領済み (PM 1741)。prereq A は撤回 (PM 1742、§2.3)。

- **PM 1756** (12-12、draft 7 — r4 focused の R4-IMP-1・R4-MIN-1〜3): (1) key path の評価は crate の 1 つの algorithm を値の読みの
  trait に対して generic に書く (D10)。(2) slot の提案 `#11-idb-key-path-eval-on-json-clone` は撤回 (§8)。(3) Q4 → cursor.update の照合は
  C-2 に入れる (同期の DataError、D4・X19)。(4) 3 つの MIN (DoD (4) の `Ordering::`、guard を step 11 の後に、X15 (v) の受け手に
  `#11-idb-binary-key`) を直す。PM の問い「2 段に分けると review しやすいか」は plan が決める — 答えは D10 の「置き場」(C-2 の中の
  commit の群 KP-1 → KP-2)。

- **PM 1758 補正** (12-12、draft 8): (1) Q5 → **(B)**: 生きた値の §7.4 (`js_to_idb_key`) を crate の algorithm に寄せるのは C-2 の後の
  別の slice C-2b で、C-2b は着手前に自分の plan-review を通る (§5.1)。(2) `createObjectStore` の key path の文法の検査を C-2 に足す
  (D10・X21)。

- **PM 1760** (12-12、draft 11): slot `#11-xid-vs-id-identifier-predicate` を open で登録 (Owner VM P4、Re-eval 2027-01-15。PM が
  ECMA-262 §12.7.1 を webref で確かめた) — §8・D10。

- **PM 1763** (12-12、draft 11): **(B)** — crate の `index::is_valid_key_path` は文法だけを持ち、文字の分類を引数で受ける。host の 2 つの
  呼び出しの場は elidex-js の lexer の `is_id_start` / `is_id_continue` を渡し、regexp の parser も同じ 2 つを呼ぶ (D10・§5.3)。(A) 新しい
  crate は棄却 (§9)。

- **PM 2774** (12-23、draft 14): plan-review の判断 D-i〜D-vii を受けた。D-iii に 1 つ足した: unbind の順 (rollback → 待っている削除 → 表の clear) が、終わりの結果だけでなく順として
  test で見えること (X33 (ii))。

- **PM 2784** (12-23、draft 15): 2 回目の review の判断 E-i〜E-v を受けた。E-iii の受け手は slot `#11-idb-writers-wait-across-databases` (Owner CI/tools、Re-eval 2027-02-28、trigger は C-3 の connection queue の
  plan。登録は PM) で、C-2-queue の PR の説明に main との差と例を書く (§5.3.2 の DoD (11))。E-ii: C-2-upgrade が `#11-idb-upgrade-transaction-exposed-before-upgradeneeded` (Owner は CI/tools に
  なった) を閉じ、code の review gate は置かない (PM が差分を読み、Codex の review を 1 回)。draft 14 の問い (C-2-queue の大きさ) はこれで答え済み。

残る問い:
- **Q8 (決定: C-3 — §5.4 の範囲に入れた). delete の `success` を IDBVersionChangeEvent にするのはどの PR か** (draft 15 の再 review の反映中に、コードとの食い違いとして見つけた)。仕様 §4.3 deleteDatabase step 4.3.2 は「fire a version change event named success at
  request with result and null」。コードの `request::fire_success` は `fire_idb_event` で普通の `Event` を出し、`oldVersion` は無い (staged の結果にも version は載らない)。Y4・Y5・Y6・Y10 は success の `oldVersion` を見るが、
  どの PR の範囲にも入っていなかった。designer の推奨: C-3 (delete の送出と版の扱いを書き直し、上の test を持つ)。その場合 §5.4 の範囲に `fire_version_change_event` での配送を 1 つ足す。C-2-queue は base の
  ままで、X の test は delete の `oldVersion` を見ない。

下は記録として残す (答え済み)。
- **Q6 (答え済み — はい、PM 2771). delete の削除の step を C-3 から C-2 (queue の側) に移すか。** 移さないと、同じ task の `put` の後の `deleteDatabase` が 2 つの PR の間だけ今より悪くなる (D9)。
- **Q7 (答え済み — (B)、PM 2771). C-2 を 2 つの PR に分けるか。** 先に C-2-ops、次に C-2-queue (§5.3)。棄却した (A) は 1 つの PR に commit の群を 4 つ置く案 (約 2050〜2350 行)。
- **Q5 (答え済み — (B) C-2b、PM 1758 補正。draft 7 で PM へ). 明示の key の変換 (`value::js_to_idb_key`) も crate の `key_path::convert_to_key` に寄せるか。** 事実: D10 で
  §7.4 の変換は crate の 1 つになり、crate の `util::json_to_idb_key` は消える。§7.4 の実装で残るのは host の `js_to_idb_key`
  (`value.rs:116`。`git grep -n -w js_to_idb_key -- crates` は定義を含め 16 行 — `get` / `delete` / key range / `continue` 等の引数の key) で、これは step 10 の clone ではなく
  **生きた JS の値** を読む — 仕様の §7.4 の Array の枝の `? Get` は accessor の getter を走らせ得て abrupt になり得るので、D10 の trait
  (読むだけ・失敗しない・clone だけが相手) では表せない。寄せるには trait に失敗する読み (getter を走らせる `Get` と、その error の型) を
  足し、Date の key を explicit の経路で今どおり DataError にする VM-defined の制限 (`value.rs:181-187`、`#11-idb-binary-key`) を host の
  呼び出し側に置くことになる。原則ごと: *One issue, one way* と *Layering mandate* は寄せる (C-2 に入れる) 側。割れる理由は範囲: PM 1756 が
  承認したのは key path の評価の 4 つの経路で、明示の key の変換はその外 (key path を評価しない)。designer の推奨: C-2 の群 KP-2 に入れる
  (大きさ +約 80〜120、期待値の変わる test は無い見込み — 失敗しない今の読みと同じ結果)。入れない場合の受け手は `#11-idb-binary-key`
  (Date と binary の key を有効にする時に必ず §7.4 の explicit の経路を触る — `value.rs:181-187` の comment が既に引く)。
  draft 7 の推奨 (C-2 の群 KP-2) は r5a の費用の分析で取り下げた。**r5a の費用の分析** (C-2b の plan の入力):
  - 配列の index の `Get` は getter を走らせる (throw し得る・値を書き換え得る・allocate して GC を起こし得る)。
  - trait の読みが失敗し得る形になる: error の型と、`&mut` の context (VM) を取る読み。
  - 新しい軸: crate の algorithm の呼び出しの中で user の code と GC が走り、host は途中の値を root する。
  - abrupt completion は rethrow、DataError は invalid の時だけ (§7.4 の `?` と invalid の区別)。
  - base の `js_to_idb_key` は配列の要素を直接読む (getter を走らせない) ので、寄せると振る舞いが変わり得る。
    **(draft 12: 古くなった)** base `8e4a8d1ab` の `js_to_idb_key` は own の検査と `Get` を行い getter を走らせ、途中の値を root する (#1123)。
    寄せても getter の観測は変わらず、C-2b に残る費用は「crate の trait に失敗する読みと VM の context を通す形」だけ。
  - r5a は寄せること自体には賛成で、置き場は KP-3 か後の slice。
  PM に出した 2 つの案: **(A)** C-2 の中の群 KP-3、**(B)** C-2 の後の別の slice C-2b。答え: **(B)** (PM 1758 補正)。受け手は C-2b
  (`#11-idb-binary-key` ではない — 同 slot は Date と binary の key の有効化のまま)。中間の 2 つの実装の扱いは §5.1。
- **Q4 (答え済み — C-2 に入れる、PM 1756). `IDBCursor.update` の in-line key の照合も C-2 で clone の上の評価に寄せるか。** draft 6 の
  事実: crate `cursor.rs:347` の照合は `extract_key_from_value` が `None` (failure と invalid) なら照合を飛ばして書き、不一致だけを DataError
  にする (host `cursor.rs:617` が呼び出しの場で操作を走らせ、`:626` の arm で同期に投げる)。仕様 §4.9 update step 9.2 は failure・invalid・
  不一致のどれも同期の DataError。答え: C-2 に入れる — D10 の同じ algorithm を clone の上で呼び、判定は crate の
  `cursor_checks::check_cursor_update_key` (D4、X19)。draft 6 の (2) (index の key) は slot にせず、D10 の同じ algorithm を保存された JSON の上で
  呼ぶ (新しい軸は無い — 読む相手が保存形式なだけで、差の受け手は `#11-idb-structured-clone-storage`)。
- **Q3 (答え済み — (a)、PM 1741). IndexedDB の WPT subset を宣言するか、宣言するならどの PR か。** 事実: `elidex-wpt` の suite は `cascade` だけで、IndexedDB の
  test は非同期の event と task の進行を harness が回す必要がある。答え (a): **IndexedDB の subset は宣言しない**。先送りではないので受け手も
  slot も無い。C が変える面は §6「supported surface の守り方」の test で守る — crate `elidex-indexeddb` の unit (`scheduling.rs`・
  `request_op.rs`・`ops.rs`・`cursor.rs`・`database.rs`・`transaction.rs` の X4) と、`elidex-js` の integration (X0〜X36・Y1〜Y15・既存の
  `tests_indexeddb*.rs` 7 file)。棄却した (b) は C-3 に subset の宣言と harness の拡張を足す案 (C-3 の範囲と大きさが変わる)。

---

## §8. 着地時の台帳の反映 (pmo への文言)

PM が pmo に渡す文言。`#11-idb-connection-queue` の範囲は C-3 の着地で一度に変える。先に動くもの: **C-2-ops の着地** — `#11-idb-binary-key`・`#11-idb-structured-clone-storage`・
`#11-xid-vs-id-identifier-predicate` の本文。**C-2-upgrade の着地** — `#11-idb-upgrade-transaction-exposed-before-upgradeneeded` を閉じる。`<PR>` と `<sha>` は
着地の時に埋める。slot の登録・範囲の変更は PM の操作で、この節は文言だけを書く。

- **`#11-idb-binary-key` (C-2-ops の着地で本文を直す)**: 「prereq C-2-ops (<PR>、<sha>) の後、値からの key の取り出し (inline の key・index の key・`cursor.update()` の照合) は crate の
  `key_path` の 1 つの algorithm で、`json_to_idb_key` は無い。取り出しは Date の key を作れるが、値の側の保存形式の guard が Date を DataCloneError にするので、inline の Date の key はまだ届かない。
  binary は `KeyPathEval::Unsupported` (NEW: C-2-ops) になる (`IdbKey` に variant が無い)。この slot に残るもの: 明示の key の変換で Date と binary を受けること、`IdbKey` の binary の variant、保存 (`idb_key_to_json` と注入) と
  読み戻し、UTF-8 に写せない String (対の無い surrogate) の key。Trigger と Re-eval は変えない。」
- **`#11-idb-structured-clone-storage` (C-2-ops の着地で本文に足す)**: 「prereq C-2-ops (<PR>、<sha>) の後に、保存形式だけが原因で仕様と違うもの: (a) primitive wrapper は primitive に開いて保存される (読み戻した値と、
  その値の上の index の key)。同じ配列を 2 か所に持つ値 (`const t=[1]; {k:[t,t]}`) は、JSON が同一性を失うので、仕様は key を与えないのに
  index の key が作られる。有限でない値を持つ Number の wrapper は DataCloneError で断る、(b) key path が primitive wrapper を通るか、
  注入先が Array で終わる値への key の注入は、呼び出しの場で DataCloneError で断る (保存形式 (JSON) の制限で、仕様に対する欠陥)、(c) `undefined`・Date・binary を含む値は step 11 を通った後に DataCloneError。
  (d) Array の自分の enumerable な文字列 key のうち添字でない物を持つ値は DataCloneError で断る (仕様は保存して残す。例: `str.match()` の結果。保存形式 (JSON) の制限で、仕様に対する欠陥)。
  (e) crate の JSON の読み手が読めない値 (対の無い surrogate を含む文字列、128 段以上の入れ子) は、index のある store または自動の番号の注入では操作が UnknownError で失敗する (仕様は index に載せ、key を注入する)。
  形式を替える時に `reject_non_json_storable` と `clone_to_json` が一緒に消える。」
- `#11-idb-connection-queue` → **範囲を狭める (閉じない)**: 「同じ backend の上の transaction の直列化 (§2.7.2、作成順の 1 つずつ、start は
  database task、始まる前の request の記録、upgrade の transaction も同じ順) と、同じ VM の中の connection queue (§2.8.2、§5.1 step 1〜3・
  10、§5.3 step 1〜9、versionchange / blocked / 閉じるのを待つ、delete の削除の占有の順、§4.4 の listener を持つ接続の keepalive) は
  prereq C (C-1 <PR>・C-2-ops <PR>・C-2-queue <PR>・C-3 <PR>、<sha>) が受けた。旧要求 (a)『同じ VM の他の接続への versionchange』も C-3 が受け、
  `factory.rs` の「single-VM = no other connections」の comment は C-3 が書き直した。この slot に残るのは:
  (2) readonly どうし・重ならない readwrite どうしの並行 — trigger は backend の接続の形の変更 (接続の pool か storage の broker)。
  別の名前の database の削除と upgrade が互いの transaction を待つことは、この slot ではなく `#11-idb-writers-wait-across-databases` が持つ。
  (3) 異常な close (§5.2 の forced flag、`close` event) — trigger は storage の消去か I/O の失敗を engine が検出する経路を作る時。
  旧要求 (b)『`idb_database_states` が `Vm::unbind` をまたぐ』は webcrypto PR-0b が受ける (PR-0 plan §8)。VM・agent をまたぐ接続は下の
  2 つの受け手へ移した。」
  旧要求 (b) の文 (台帳の該当行 `project_open-defer-slots.md` ≈:182) は **消さない** (PM 1747 b): 文を取り消し線にして残し、直後に後継の
  注を足す:「PM 1719 (裁定 unbind-clear-scope r2、読み N) と PM 1720 (CLAUDE.md の文面、user の承認済み) が、entity を参照しない IDB の
  `ObjectId` の表を unbind-clear の外に置いた。PR-0b はそれらを unbind をまたいで保つ。」
- **`#11-idb-writers-wait-across-databases`** (E-iii、PM 2784 — 登録は PM。Owner CI/tools、Re-eval 2027-02-28、trigger: C-3 の connection queue の plan)。C-2-queue の着地で pmo が本文に足す文言:「C-2-queue (<PR>、<sha>) の後、
  ある database の `deleteDatabase` と upgrade は backend の占有 (origin ごとに SQLite の接続 1 本、書く transaction 1 つ) を取るので、別の名前の database の transaction の終わりも待つ。§5.3 は delete を自分の queue と自分の database の
  接続だけに待たせるので、delete が待つことは仕様との差。upgrade が待つことは §2.7.2 の additional constraints が許すが、main とは違う。transaction をその `success` まで保つ page は進まない (plan §3.1)。上の (2) の並行と同じ所 (接続の形) が決めるが、並行は仕様が許すだけで、こちらの delete は仕様との差。」
- **(1a) 他の tab の接続 → slot `#11-idb-cross-tab-versionchange-vm`** (出所 `docs/plans/2026-07-s5-6-flip-boa-deletion.md:1179`、
  台帳 ≈:184・:1227): **PM 1747 (と同日の補正) で既に open** — Owner CI/tools、Trigger「shell の broker が他の agent の
  `IdbConnectionsClosed` を集める PR の着手 (`TODO(M4-10)` の側)」、Re-eval 2027-01-15、元の条件 (carve の条件「impl contact」) はこの plan の
  受け渡しに置き換わった。C-3 の着地で台帳の状態は変えない (登録の操作は無い)。C-3 の着地の時に pmo が slot の本文に足す文言 (受け渡しの
  中身。PM が既に登録した本文と重なる部分は足さない):「他の tab (別の content thread の VM) の `IDBDatabase` が閉じるのを送り手の connection queue が待つこと・
  blocked。既存の半分: shell の `TODO(M4-10)` (`crates/shell/elidex-shell/src/app/content_messages.rs:310-311`、`ipc.rs:537-539` —
  `IdbConnectionsClosed` を集めずに `IdbUpgradeReady` を即時に返す)。受け側の配送は S5-6b (#457 `9cf7217e`) で配線済み
  (`content/message_dispatch.rs:386-397`)、送り手の tab は飛ばされる (`app/content_messages.rs:295-296`)。入口: prereq C-3 の段
  `AwaitingClose` の closed の問い合わせ (`docs/plans/2026-12-idb-connection-transaction-queue.md` §2.0) に他の tab の closed の事実を
  足す。同じ database を別の process が開く場合の `SQLITE_BUSY` も含む。同じ VM の半分は prereq C-3 (<PR>、<sha>) が持つ。」
- **(1b) 同じ agent の他の文書の接続 → B1 plan §8**: C-3 の PR が `docs/plans/2026-06-agent-scoped-ecsdom-world.md` §8 の末尾に次の
  1 行を足す (台帳の操作は無い。PR-0b が同じ §8 に自分の 1 行を足すのと同じ形 — PR-0 plan §4 D2):
  「- **IndexedDB connections of same-agent documents (prereq C-3).** Under B1 the documents of one agent share one `Vm`, so their
  `IDBDatabase` connections join C-3's same-VM openConnections query (`docs/plans/2026-12-idb-connection-transaction-queue.md` §2.0) with
  no new mechanism. The B1 plan decides how the per-VM `IdbBackend` and the connection-queue unit (backend, database name) map to the
  origins inside one agent's `Vm`. Cross-agent connections (other tabs) stay with `#11-idb-cross-tab-versionchange-vm`.」
- `#11-idb-transaction-turn-spanning` (PM 1743 で open に登録 — Owner CI/tools、Re-eval 2027-01-15) → C-3 の着地では **変えない**。
  U9 (§1.1) はこの slot そのもので、**閉じるのは per-turn の rollback を消す PR-0b** (PR-0 plan §8 の 1 行)。C は前提としてこの slot を
  引くだけ (C の後も `Vm::unbind` の rollback は残る — D6)。
- `m4-12-platform-gap-roadmap.md` の `#11-idb-connection-queue` の行 (≈:1493) → 行の中身を全部置き換える:「readonly / 重ならない
  readwrite の並行 (prereq C は作成順の 1 つずつに直列化し、同じ VM の connection queue と versionchange / blocked を持つ — <PR>)、
  異常な close。trigger=backend の接続の形の変更 (並行) / storage の消去か I/O の失敗の検出 (異常な close)。他の tab の versionchange の
  待ちは `#11-idb-cross-tab-versionchange-vm`。cross-txn deactivation-timing test は済 (X12)。」 (今の「multi-connection versionchange
  blocking」と「trigger=backend concurrent-txn support」の文言を残さない。「DON'T revert to drain-tail」の注は残す。)
- webcrypto PR-0 plan (PR-0b) への入力: **draft 4 で PR-0 plan に書いた** (C-3 の着地を待たない): §4 D1 の「(iii) backend の handle」の
  箇条 (U14 の答え = C-2-queue の後は 2 つ目は待つ、U9 の答え = X0、C-3 の後の blocked の消失 = 入力 (v)、§2.2 の経路は C-2-queue (占有の順) と C-3 (接続が閉じるのを待つ) が閉じる = 入力
  (vi)、C は 17 の clear の数を変えない = 入力 (iv)) と §6 の T-3〜T-5 (bracket をまたぐ transaction の commit、X1 の bracket 版、Y2 の
  bracket 版 = 入力 (iii))。PR-0b の plan-review はこの C plan の着地の前でも走れる。
- **PR-0b への入力 (PM 2034 / 2042)**: PR-0b の IndexedDB の部分 (`idb_database_states` を unbind で消すのをやめること) は、VM P4 が
  持つ `#11-tab-notice-without-document-identity` の修正の **後か、それと同じ PR** で着地する。C-2-ops・C-2-queue・C-3 はこの辺を持たない (unbind の clear を変えない)。PR-0 plan §5.1 に draft 14 で書いた。
- **PR-0b への入力 (draft 14、D-iii)**: C-2-queue の後、`Vm::unbind` には待っている削除の呼び出し (`idb_run_waiting_deletions`) が rollback の loop と表の clear の間にある。PR-0b が rollback の loop と
  clear を unbind から外す時、この呼び出しも一緒に外す (表が残るので、削除は後の bracket の task で走る)。`release_document_state` では、rollback → 待っている削除 → clear の **同じ順** で足す。X33 の
  (i)(ii) は文書の解放の版に書き直し、「bracket の終わりでは削除はまだ走らず、後の bracket で走る」を足す。同じく PR-0 plan §5.1 に書いた。
- **upgrade の transaction の見え方**: C-2-upgrade が D5・X26 で直す。slot `#11-idb-upgrade-transaction-exposed-before-upgradeneeded` (PM 2063・2067、Owner は PM 2784 で CI/tools、Re-eval 2027-01-15) は C-2-upgrade の着地の時に
  「C-2-upgrade (<PR>、<sha>) で閉じた」にする。台帳にまだ登録が無ければ、**登録と close を 1 回で行う** (登録しないままにすると、後の登録で直った欠陥が open になる)。
- **`#11-idb-origin-backend-not-installed` への 1 行** (C-2-queue の着地の時): 「dedicated worker の VM は unbind されずに終わるので、残る backend を worker に入れる時は、worker の終わりにも
  `VmInner::idb_run_waiting_deletions` を呼ぶ (`close()` の後は task が queue されず、待っている `deleteDatabase` が行われないため)。」
- `#11-vm-idb-upgrade-open-success-same-task` (open の `success` を `complete` と同じ task で出すこと — §4.3 open の step 5.3) は別の欠陥で、C-2-upgrade も C-2-queue も動かさない。この slot の trigger は C の connection queue の
  PR = C-3 の着地なので、C-3 の着地の時に pmo が Owner に知らせる。
- **slot の提案の撤回 (draft 7、PM 1756)**: draft 6 の提案 `#11-idb-key-path-eval-on-json-clone` は撤回 — 登録の操作は無い。key path の
  評価は C-2-ops で crate の 1 つの algorithm になり (D10)、cursor.update の照合は C-2-ops が clone の上に移し (§7 Q4)、index の key は同じ
  algorithm を保存された JSON の上で呼ぶ。残る差は保存形式 (primitive wrapper を primitive で保存すること等) だけで、受け手は既存の
  `#11-idb-structured-clone-storage`。C-3 の着地の時の pmo への文言に、この slot についての行は無い。
- **生きた値の §7.4 (`value::js_to_idb_key`) の受け手 = slice C-2b** (draft 8、**PM 1758 補正** — §7 Q5 の (B)): C-2-ops の後の別の slice で、
  着手前に自分の `/elidex-plan-review` を通り、host の `js_to_idb_key` を消す (§5.1 の C-2b の DoD の grep)。slot は立てない (受け手は
  名指した slice)。台帳に載せるかは PM の判断で、この節は文言を持たない。
- umbrella PR-2 の plan への入力: 破棄で捨てる task に `IdbStartTransaction`・`IdbDeleteStep`・
  `IdbVersionChange`・`IdbBlocked` が入ること (variant ごとの規則を足さない、D6)。
- **slot `#11-xid-vs-id-identifier-predicate`** (登録済み — **PM 1760**、12-12。**状態: open、Owner: VM P4、Re-eval 2027-01-15**。
  draft 10 で提案、PM が ECMA-262 §12.7.1 を webref で確かめて登録した。C の着地を待たない。下は登録の文言の記録): 「ECMAScript の識別子の Unicode の判定が ID_* でなく XID_* (仕様に対する欠陥: ECMA-262 §12.7.1
  の UnicodeIDStart / UnicodeIDContinue は ID_Start / ID_Continue。`unicode-ident` 1.0.27 は XID_* しか出さない)。差は約 20 code point
  (概数 — Python の `str.isidentifier` で測った): U+037A、U+309B / U+309C、U+FC5E〜U+FC63、U+FDFA / U+FDFB、U+FE70〜U+FE7E の偶数の
  code point、Start だけの差の U+0E33 / U+0EB3 / U+FF9E / U+FF9F。観測できるが稀 (例: keyPath `'a゛'` が SyntaxError)。場は 3 つで同時に
  直す (One issue, one way): `crates/script/elidex-js/src/lexer/ident.rs:13`・`:18`、`crates/script/elidex-js/src/regexp/parser.rs:17`・
  `:550`、`crates/dom/elidex-indexeddb/src/index.rs` の `is_identifier` (prereq C-2-ops)。Re-eval 2027-01-15。」C-2-ops の後は 3 つの場が lexer の
  2 つの関数を共有し (PM 1763、D10 と §5.3.1 の DoD (4))、直す場所は `lexer/ident.rs` の 2 つだけになる。**C-2-ops の着地の時に** pmo がこの slot の
  行に足す文言: 「prereq C-2-ops (PR #<n>) の後、場は `lexer/ident.rs` の `is_id_start` / `is_id_continue` の 1 組 (regexp の parser と IDB の
  key path はそれを呼ぶ)。」既存の lexer の slot は無い
  (台帳を xid / ID_Start / unicode-ident / identifier で探した。対照の「identifier」は他の slot に当たった)。D10 の「XID と ID の差」が
  この行を引く。

---

## §9. 棄却した案

- **(A) `deleteDatabase` を transaction の順の中の「排他の entry」にする** (PM 1738 で棄却): connection queue より前の暫定の機構で、
  delete の順を「他の接続が閉じる」(§5.3 step 5〜9) ではなく transaction の順で決め、connection queue が来た時に同じ役目の機構が 2 つ
  になる。transaction でない entry のための新しい表と後始末の場所 (`lifecycle.rs` / prune / 差し替え) も要る。D9 は §5.3 step 1〜9 を
  層 1 で行った後の step 11 の書き込みだけを占有の順に置くもので、(A) の代わりではない (D9 の 3 つ目の箇条)。PM 1741: **D9 は採用で、
  (A) ではない** — (A) は connection queue を置き換える暫定の排他の機構、D9 は connection queue の後に backend の書き込みを順に置く、
  層 2 の本来の役目 (§2.0)。C-2-queue の `open_step` も (A) ではない — 新しい表も後始末の場所も持たず、C-3 で `conn_queue` に替わる (§5.1)。
- **PM 1763 の (A): 識別子の文字の分類を新しい crate に置き、lexer・regexp・IDB の crate がそれに依存する** (PM 1763 で棄却): 今その述語を要る
  第三者がいない — 使う場は elidex-js の 2 つ (lexer・regexp) と、host を通して分類を受け取る IDB の crate だけで、host が lexer の関数を
  渡せば足りる。crate を足すと依存の辺と公開の面が増えるが、それで解ける問題が今は無い。PM 1763 の (B) は D10 の「文字の分類は引数、
  文法は crate」。
- **(C-ii) connection queue を別の plan にする** (PM 1738 で棄却): 層の境界 (§2.0 — どちらが何を待つか) が 2 つの plan で決まることに
  なる。境界はこの plan の §2.0 の 1 か所。
- **2 つ目の `BEGIN` の失敗を TransactionInactiveError 等に写して例外にする**: 仕様は待つことを求める (§2.7.2)。
- **transaction ごとに SQLite の接続を開く (接続の pool)**: VM の backend は in-memory で、接続をまたぐ共有には shared cache か file が
  要る。storage の置き場 (broker、*Security by structure*) と一緒に決める backend の形の変更で、C の範囲を越える (§8 (2))。
- **readonly を 1 つの `BEGIN DEFERRED` に相乗りさせる**: start の規則が 2 つになる (D1)。
- **VM の field に VecDeque の待ち行列を置く** (transaction 用・connection queue 用とも): 表が増え、`Vm::unbind`・prune・差し替え・PR-0b の
  `release_document_state` の 4 か所に後始末が要る (`lifecycle.rs` と今の `collect.rs` (prereq B の後は `gc/prune.rs` の
  `VmInner::prune_side_stores` (NEW: prereq B)) に触り、PR-0a / prereq B と file が重なる)。entry の問い合わせなら後始末が要らない。
- **backend (crate) が ticket と `Drop` で待ちを持つ**: `Rc<RefCell<…>>` の共有の可変状態と、`IdbTransaction` に `Drop` の意味を
  足すことになる (PR-0 plan J8 は `Drop` の rollback が無いことを前提に書いている)。
- **finished になる経路・接続が閉じる経路ごとに次を起こす**: 5 経路のうち 3 つが IDB の外の file で、経路が増えるたびに忘れ得る (D3)。
- **始まる前の request の本体を closure (`Box<dyn FnOnce>`) で記録する**: `JsValue` を捕まえないことを型で保てず、GC の trace が見えない
  値を持ち得る。所有データの enum は crate で test できる (D4)。
- **作成の場で始められる時は同期に `BEGIN` する (task を経ない)**: start の経路が 2 つになる。仕様は start を task にする (§2.7.1 step 2)。
- **始まる前の空の transaction も start を待って commit する**: §5.4 step 2.1 は start を待たない。待たせると保持者に依る遅れが生まれる。
- **待っている request の値に新しい memory の上限を置く**: 今の staged の結果と同じ桁で、上限の根拠 (資源の測定) が無い。
- **upgrade の transaction は今のまま作成の場で `BEGIN` する**: 保持者がいると今と同じく open が失敗し、version の書き込みが他人の
  transaction に入る (K7)。
- **database の作成も upgrade の transaction の中に入れる** (aborted な最初の upgrade で database が消える今の形を rollback で保つ):
  §5.1 step 6 は作成を upgrade の外に置き、§5.7 step 8 は version だけを transaction の一部とする。次の version 省略の open の観測が
  変わる (D5、X13)。
- **`abort_upgrade` の backend の書き戻しを残す**: rollback と同じ役目の機構が 2 つになり、新規の database を丸ごと消す枝は仕様と違う (D5)。
- **open の判定も占有の step の中で行う** (draft 4〜13 の形、D-ii で棄却): 書かない open が、関係の無い transaction の終わりまで待つ。仕様の open は同じ名前の前の request だけを待ち、base も
  待たない。
- **open の判定を専用の task にする** (draft 14 の形、E-i で棄却): 判定は読むだけで結果は `IdbDeliver` で届くので、同じ名前の中の順はどちらでも
  同じ。違う名前の間の event の順は変わるが (§5.3.2 の DoD (11))、仕様はその順を決めないので、task を挟む理由にはならない。挟めば段・task の variant・root・「残った task」の場合が 1 つずつ
  増える。C-3 は `idb_schedule` の中で判定する形 (D8) なので、消すための形を先に作ることにもなる。
- **占有を待たない open を `next_occupant` の 2 つ目の条件にする** (「open は、同じ名前の upgrade が無ければ占有中でも選ぶ」): 占有の関数が占有しないものを選ぶことになり、K1 の「高々 1 つ」が関数の
  外の但し書きになる。判定を占有の前の段に出せば、`next_occupant` は書くものだけを見て、C-3 の形にそのまま移る (D5)。
- **待っている削除を unbind で落とす** (draft 13 の形、D-iii で棄却): 呼び出しの場で durable だった削除が、task の流れない bracket で黙って失われる。
- **待っている削除のために unbind で task を流す**: bracket の終わりで script が走り、rollback した transaction の event も配送することになる。
- **delete の entry だけを unbind の clear から残す**: 表が bracket をまたぐ寿命の変更は PR-0b の仕事で、1 種類の entry だけ先に変えると、queue 済みの task と wrapper の寿命が 2 通りになる。
- **「すべての versionchange が送られた」を counter で数える**: 送出の task の dispatch ごとに減らす経路が要る。最後に送り終えた task が
  「残っていない」を見て段を `Notified` にすれば足りる (D8)。
- **「すべての versionchange が送られた」を `pending_tasks` の問い合わせだけで判定する** (draft 2 の形): `drain_tasks` は取り出してから
  実行するので、最後の handler の途中で成り立ち、handler の中から呼ばれた `idb_schedule` が `close()` の前に blocked を決め得る
  (D8、§10 U-C11)。
- **`databases()` の version 0 の filter を host の `native_idb_databases` に置く**: 仕様の algorithm の step が host/ に入り、crate の
  `list_databases` が仕様と違う集合を返し続ける (Layering mandate、D5)。
- **connection queue の段を `idb_schedule` の中で同期に進めて event もその場で送る**: checkpoint の中で script が走る。event は task で送る
  (仕様の「queue a database task」、K6×K8)。
- **delete の削除を層 1 の中で同期に行う (占有の順を通さない)**: 別の名前の保持者の transaction の中に入る (§2.2 の経路が残る、D9)。
- **openConnections から close pending の接続を除く** (draft 3 の定義): §5.1 step 10.1 は close pending を含む集合を作り、step 10.2 だけが
  close pending を飛ばす。除くと、close pending で transaction の残る接続について blocked (step 10.4) が出ず、待ち (step 10.5) も層 2 が
  偶然隠すだけになる (§2.0、Y3)。
- **C-2 で open を呼び出しの場で判定し、start の task で判定し直す**: 判定が変わった時 (UpgradeNeeded → VersionError / Success)、呼び出しの
  場で作った upgrade の transaction の entry と wrapper を取り消す経路が要り、判定の場所が 2 つになる。同じ名前の先頭になってから
  1 回だけ判定すれば、その後に変わらない (D5)。
- **C-2 で open を今の経路に残し、C-3 でまとめて移す**: C-2 の後も version の書き込みが占有者の外 (K7) に残り、保持者がいる時の open の
  失敗 (X7 の base) も残る。C-2 の範囲 (upgrade の transaction も同じ順、D5) が欠ける。
- **§4.4 の keepalive を `gc/roots.rs` の root の arm (`GcRoots` の field と `collect.rs` の literal) で持つ**: listener で決まる keepalive の
  置き場は keepalive の seam 1 つ (`gc/roots.rs:441-446`「never a divergent root pass here」)。root の arm にすると同じ種類の規則が 2 か所に
  なる (D8)。
- **待っている transaction の cursor の操作に `cursor_id` を持たせる**: 記録された操作が `ObjectId` を持ち、K2×K4 (trace の新しい arm が
  要らない) が崩れる。cursor の参照は既に trace される staged の `CursorIteration` が持つ (D4)。
- **key path の評価を host に置く** (draft 6 の `evaluate_key_path_on_clone` / `could_inject_into_clone`): 仕様の algorithm が host/ に入り
  (Layering mandate)、crate の JSON の `resolve_path` と評価が 2 つになる (D10、R4-IMP-1)。
- **index の key を clone の上で計算し直す (操作の前、呼び出しの場で)**: `createIndex` の既存の行には clone が無く、put の時の index の
  key は生成した key の注入の後の値から取るので、clone で計算するには注入を操作の外に出すことになり、保存形式と別の写しを持つ。読む
  相手が保存形式なことによる差は保存形式の slot が受ける (D10)。
- **key path の評価に新しい slot を立てる** (draft 6 の §8 の提案): algorithm が 1 つになれば、残る差は保存形式で、既存の slot が受ける (D10)。
- **key path の algorithm を C-1 に乗せる**: base の JSON の評価と結果が違う (String / Array の `length`・空の key path) —
  C-1 は振る舞いを変えない組み替え。base と同じ結果にするには C-2 で消す分岐を足すことになる (D10)。
- **key path の algorithm を別の PR (slice) にする** (PM 1756 の問いの 1 つの答え。PM 2771 の C-2-ops はこれとは違い、
  検査の列の修正と一緒に置く): add or put の修正の群 (PM 1752、C-2) と同じ検査の列の
  書き直しが 2 つの PR にまたがり、X15・X19 の期待値が 2 回変わる。C-2 の中の commit の群 KP-1 / KP-2 で同じ 2 段の読みが得られる (D10)。
- **保存形式の guard を step 11 の前に残す** (draft 6): 仕様の step 11 の DataError が、仕様に無い保存形式の DataCloneError に隠れる
  (`{id: {}, x: NaN}`、R4-MIN-2)。guard は user の code を走らせないので後に動かせる (D4)。
- **同期の DataError を記録された操作の実行の時点で request の error にする**: add or put step 11 は throw で、request を返す前に投げる
  (§4.5)。待ちの有無で例外の時点が変わる (D4、X15)。

---

## §10. 確かめた事実と、まだ確かめていない事実

### 自分で読んで確かめたもの (base `af1b0b1d`)

- eager な `BEGIN` は 2 か所だけ: `database.rs:288-290` と `factory.rs:154` (verified 2026-12-12 via
  `git grep -n 'IdbTransaction::begin' -- crates`: host は database.rs 289・factory.rs 154 の 2 行、残りは `elidex-indexeddb/src/transaction.rs`
  の unit test)。
- `backend_txn` を手放す経路: `txn.rs:63` (commit)、`:106` (abort)、`lifecycle.rs:185` (unbind)、今の `gc/collect.rs:1714` (prune。prereq B の
  後は `gc/prune.rs` の `VmInner::prune_side_stores` (NEW: prereq B))、`vm_api.rs:724` (差し替え) (verified 2026-12-12 via
  `git grep -n 'backend_txn' -- crates/script/elidex-js/src`)。
- finished でない transaction は GC の root (`gc/roots.rs:520-529`)、`request_list` は trace される (`gc/trace.rs:449-451`)。
- `idb_cleanup_transactions` は checkpoint の末尾 (`natives_promise.rs:353`) で、upgrade を除外する (`mod.rs:369` の本体)。
- `finalize_commit` は `backend_txn` が `None` でも `IdbCommitDone` を queue する (`txn.rs:55-85`)。`abort_transaction` は `backend_txn`
  が `None` でも動く (`txn.rs:91`〜、`:114` の `if let`)。
- 差し替えは表を全部消す (`vm_api.rs:736-744`)。
- (draft 2) `IdbRequestState` は `IDBRequest` と `IDBOpenDBRequest` の両方の entry (`mod.rs:113-131`)。`IdbDatabaseState` は `db_name`・
  `version`・`closed` (「`close()` の後」)・`upgrade_txn` を持つ (`mod.rs:204-217`)。
- (draft 2) `enqueue_versionchange` (`factory.rs:57-89`) は他の context への送出 (S5-6a B6) で、HostData の FIFO に積む。受け側
  `deliver_idb_versionchange` (`vm/host/indexeddb/dispatch.rs:94`) はその VM の開いた接続すべてに送る。shell の caller は S5-6b まで無い
  (`tests_engine_s6a.rs:8`)。
- (draft 2) `native_idb_delete_database` (`factory.rs:238-273`) は呼び出しの場で削除し、送出は `old_version > 0` のとき。
  `delete_database` (`elidex-indexeddb/src/database.rs:110-114`) は無い database を 0 で返す。`abort_upgrade` (`:131-143`) は old version 0
  なら database を削除、そうでなければ `set_version` で戻す。`finish_upgrade` (`:119-128`) は backend を読むだけ。
- (draft 2) 仕様: §5.1 step 6 は database を version 0 で作る (upgrade の外)、§5.7 step 8 は version の変更だけを transaction の一部とする、
  §5.8 step 3 は新規なら connection の version を 0 にする、`databases()` step 4.3.1 は version 0 の database を飛ばす (webref、§3 の引用の
  一覧)。

### scout の答え (2026-12-12。driver が U-C1 と U-C5 を spot-check。この memo の決定に使った行は本文に反映済み)

- **U-C1 (答え: ある)**: shell の `animation_microtask_checkpoint` (`crates/shell/elidex-shell/src/lib.rs:329-334`、呼び出し
  `animation/frame.rs:288`) は `run_microtasks` → `drain_microtasks` (`engine.rs:328-332`) だけを走らせる。VM の test は既に
  `vm.inner.drain_microtasks()` を直接呼ぶ (`vm/tests/tests_promise.rs:824`)。→ X0 は VM の test に置く (shell の test は要らない)。
  repo に `requestAnimationFrame` は無く、経路は Web Animations の checkpoint (draft 1 の「rAF」の記述を直した)。
- **U-C2 (答え)**: request の native は同期の検査のために呼び出しの場で backend の metadata を読む (`object_store.rs:307-309`・`:615`、
  `index.rs:138`・`:142`、`cursor.rs:226-240`)。→ 読みは呼び出しの場に残す (D4、K2×K7)。
- **U-C3 (答え: 流れる)**: `drain_tasks` が走るのは `engine.rs:170` (dispatch の後の `drain_reactions` 経由の settle_tasks_and_reactions)、
  `interpreter.rs:68` (eval)、`natives_timer.rs:306` (timer)、`worker_thread.rs:254` (worker の loop — #938 から)。animation の checkpoint
  は drain しない — そこで queue された task は次の drain を待つ。(draft 3) content thread の idle の経路も流す: 毎回の turn の step 5
  (`content/event_loop.rs:420-421`) が `pipeline.tick_network()` と `drain_worker_messages()` を呼び、どちらも `with_bound` の中で
  `engine.drain_reactions(ctx)` (`lib.rs:474-486`、`:511-520`) → `settle_tasks_and_reactions` → `drain_tasks` (`engine.rs:334-350`、
  `:169-171`)。待ちの上限は `idle_wait_timeout` (`event_loop.rs:39-67`)、`DEFAULT_POLL_INTERVAL` 100ms (`content/mod.rs:29`)。→ event も
  timer も eval も無い間も、遅くとも 1 turn の後に start の task は流れる (K2×K6、§3.1 の「永遠に待つ経路」の前提が成り立つ)。
- **U-C4 (答え: 同じ接続)**: `_idb_meta` と `set_version` は同じ `self.conn()`。VersionChange は `BEGIN IMMEDIATE`。version の書き込みを
  `BEGIN` の後に移すと rollback が戻し、`factory.rs:189-198` の Err の枝の `abort_upgrade` は要らなくなる。→ `abort_upgrade` の backend の
  書き戻しは消す (D5 の決定、**[仕様: §5.1 step 6、§5.7 step 8、§5.8 step 3]**)。
- **U-C5 (答え: 宣言していない)**: `crates/tools/elidex-wpt/src/suites/mod.rs` は `cascade` だけ。→ §6 の supported surface の守り方と §7 Q3。
- **U-C6 (答え: 例外)**: 同じ task の 2 つ目の `db.transaction()` は `create_transaction` より前に `BEGIN` の失敗を投げる
  (`host/indexeddb/database.rs:288-290`)。実行での固定は X1 (C-1 の pin)。
- **U-C7 (答え)**: 作成は UpgradeNeeded の枝: `elidex-indexeddb/src/database.rs` の None の枝が `:70` で `set_version`、Greater の枝が
  `:88`。Equal (Success) と Less (VersionError) は書かない。→ `:70` と `:88` はどちらも適用の側に移る (D5)。

### scout の答え (draft 3、2026-12-12。driver が P1 を `list_databases` を読んで確認。designer が P1・P2 の行を自分で読み直した — 下の verified)

- **P1 (答え: 出る — draft 2 の D5 の記述と矛盾)**: `list_databases` (`crates/dom/elidex-indexeddb/src/database.rs:146-153`) は名前ごとに
  `get_version(..).unwrap_or(0)` を返し、`native_idb_databases` (`host/indexeddb/factory.rs:292-296`) は全部を返す。→ C-2 で filter を crate の
  `list_databases` に置く (D5、仕様 §4.3 databases() step 4.3.1)。verified 2026-12-12 (designer) via `sed -n 140,160p` と
  `git grep -n -w 'list_databases' -- crates` (host 1 か所と crate の unit test 1 か所)。
- **P2 (答え)**: C-3 の root は `gc/roots.rs` の arm に加えて `GcRoots` の field と `gc/collect.rs` の literal の 1 行が要る。verified
  2026-12-12 (designer): `struct GcRoots` は `roots.rs:22`、literal は `collect.rs:47`〜`:1145`、IDB の field の行は `:1142`、
  `collect.rs` は 2065 行。prune でも `lifecycle.rs` でもないので §2.3 の結論は変わらない (§2.3・§5.4・§5.5 に反映)。
- **U-C8 (答え: root でない)**: 待っている open / delete の request は今 root でない (`gc/roots.rs` に arm が無い。trace は mark された
  request だけ — `gc/trace.rs:406`。prune は mark の無い entry を落とす — `gc/collect.rs:1720`)。→ D8 の結論 (root の arm を足す) は
  そのまま、file の一覧を P2 で直した。
- **U-C9 (答え: 足すもの無し)**: `native_db_close` は `closed = true` だけ (`host/indexeddb/database.rs:346-352`)、`transaction()` は既に
  closed を拒む (`:242-247`)。
- **U-C10 (答え: seam はある)**: `fire_version_change_event` (`dispatch.rs:57-76`) は任意の target と type を取る。`blocked` の well-known は
  `well_known.rs:1459`。caller はまだ無い。
- **U-C11 (答え → D8 の段 `Notified`)**: `drain_tasks` は `execute_task` の前に取り出し、その後に `drain_microtasks` を走らせる
  (`pending_tasks.rs:189-199`)。handler の間は versionchange の task はもう `pending_tasks` に無い。handler の中の入れ子の
  `drain_microtasks` (`event_target_dispatch.rs:493-495`、Node の経路だけ) は未確認。→ 決定: 段 `Notified` を最後に送り終えた
  `IdbVersionChange` の task が書く (D8)。入れ子の checkpoint があってもなくても判定は変わらないので、未確認の点は問いとして残さない。
  `drain_tasks` の reentrancy guard (`pending_tasks.rs:189-192`) は designer が読んで確認 (verified 2026-12-12 via `sed -n 175,205p`)。
  **[仕様: §5.1 step 10.3・§5.3 step 7。設計原則: Concurrency by ownership and phases]**
- **U-C12 (答え: 表せる)**: version 0 は表せる (`backend.rs:158-181`)。`Some(0)` の行で version 省略の `open` は Equal → version 0 の
  connection (X13 と一致)。
- **U-C13 (答え)**: `dispatch.rs` は 208 行 — split は要らない (verified 2026-12-12 via `wc -l`)。

### draft 4 で自分で読んで確かめたもの (base `af1b0b1d`、2026-12-12)

- 差し替え: `install_idb_backend` (`vm/vm_api.rs:701-746`) は transaction の entry と 5 つの表を消し (`:736-744`)、request の entry は
  `abort_pending_idb_requests` (`host/indexeddb/mod.rs:319`) で Done + AbortError にして残す (`:727-734`)。`abort_pending_idb_requests` は
  `ready_state`・`result`・`error`・`deferred`・`transaction` を書き換えるだけ (`mod.rs:319-342`)。
- crate の `TransactionState` は `elidex-indexeddb/src/transaction.rs:23` (Active / Finished / Aborted)、host の `IdbTxnState` は
  `mod.rs:81-87`。
- `resolve_key` (`elidex-indexeddb/src/ops.rs:57-107`) は metadata を読み (`:64`)、key path から取れず generator も無い時に
  DataError (`:104-106`)。host の put / add は `:288-301` で 2 つの検査をし、backend の DataError を同期に投げる (`object_store.rs:320-322`)。
  仕様の add or put step 6・7・11 は `body IndexedDB-3 add-or-put` (§4.5 — `dfn IndexedDB-3 'add or put'`)。
- cursor: crate の `open_store_cursor` (`elidex-indexeddb/src/cursor.rs:132`) は作成の時に最初の行を読む (`fetch_store_rows`)。host の
  `create_cursor` (`host/indexeddb/cursor.rs:70`) は staged の `DeferredOutcome::CursorIteration { cursor_id }` を置き、それが
  `gc/trace.rs:429` で trace される。host の 3 file の `elidex_indexeddb::(ops|cursor)::` の関数の呼び出しは 18 件
  (`git grep -n -P 'elidex_indexeddb::(ops|cursor)::[a-z_]+\(' -- <3 file> | wc -l`)。
- GC: listener で決まる keepalive は `gc/keepalive.rs` の seam (`KeepaliveClass`、`keepalive_survivors` は `:251`、`collect.rs:1223-1235` から
  呼ばれ `&VmInner` を読む)。`gc/roots.rs:441-446` はそこを唯一の置き場とする。`idb_database_states` の prune は `collect.rs:1723`。
  仕様 §4.4 の GC の規則は `body IndexedDB-3 database-interface`。
- `upgrade_request` は `mod.rs:168`。commit / abort の経路は読むだけ (`txn.rs:110`・`:194`)。
- S5-6b の shell の配線: `content/event_loop.rs:312` (送出の取り出し)、`app/content_messages.rs:290-305` (他の tab への配送、`:295-296` で
  送り手の tab を飛ばす)、`:309-311` の `TODO(M4-10)`、`ipc.rs:537-539`、`content/message_dispatch.rs:386-397` (受け側)。
- `#11-idb-connection-queue` を引く comment は crates に 4 か所 (`git grep -n 'idb-connection-queue' -- crates`):
  `host/indexeddb/database.rs:286`・`factory.rs:240`・`vm/tests/tests_indexeddb.rs:874`・`elidex-script-session/src/host_effects.rs:92`。
  C-2 が `database.rs:286` と `tests_indexeddb.rs:874`、C-3 が `factory.rs:240` と `host_effects.rs:92` を書き直す (§5.3・§5.4)。
- 仕様 §5.1 step 10.1〜10.5 と step 10.2 の NOTE、§5.3 step 5〜11 は `body IndexedDB-3 opening` / `deleting-a-database` で読み直した。

### draft 6 で自分で読んで確かめたもの (base `af1b0b1d`、2026-12-12。`git diff --stat af1b0b1d HEAD -- crates` は空)

- host の clone: `value_to_json` (`vm/host/indexeddb/value.rs:373`) は `structured_clone::clone_value` (`:382`) で JS の値の clone を作り、
  `reject_non_json_storable` (`:242`。入れ子の `undefined` は `:266`、Date・RegExp・ArrayBuffer・Blob・typed array・DataView は reject の arm)
  を通し、clone を stack scope で root して (`:404`) JSON にする。呼び出し元は `clone_value_guarded` (`object_store.rs:134`) だけで、その
  呼び出し元は add or put (`:304`) と cursor.update (`cursor.rs:603`)。clone は primitive wrapper を wrapper のまま写す
  (`structured_clone.rs:137`)。
- add or put の clone の後の `require_active` の検査し直しは `object_store.rs:307` (r3 の「:306」ではなく :307 — `git show af1b0b1d:` で確認)。
- JSON の上の取り出し: `extract_key_from_value` (`ops.rs:17`、`util::resolve_path` (`util.rs:6`) は JSON の `.get(segment)` だけで String の
  `length` を引かない) の呼び出し元は `resolve_key` (`ops.rs:83`)・cursor.update (`cursor.rs:347`)・unit test (`:666`・`:672`)。index の
  key は `index.rs:494` で `resolve_path` を直接呼ぶ (verified via `git grep -n -w -e extract_key_from_value -e inject_key_into_value -- crates`)。
- base の version の書き込み: `open_database` の `:70` と `:88` の `set_version` (`backend.rs:173` — `self.conn().execute` の 1 文で、
  開いた `BEGIN` が無ければ autocommit)。`BEGIN` は後の `factory.rs:154`。
- 仕様: §7.1 evaluate a key path on a value の「If value is undefined, return failure」、§7.2 の注入の検査、add or put step 10 の NOTE
  (`body IndexedDB-3 evaluate-a-key-path-on-a-value` / `check-that-a-key-could-be-injected-into-a-value` / `add-or-put`)。

### draft 7 で自分で読んで確かめたもの (base `af1b0b1d`、2026-12-12。`git diff --stat af1b0b1d HEAD -- crates` は空)

- JSON の評価: `util::resolve_path` (`util.rs:6-15`) は `path.split('.')` の各 segment を `serde_json::Value` の `get` で引くだけ (object だけを
  引き、String / Array の `length`・配列の index・空の key path を扱わない)。`json_to_idb_key` (`:17-46`) は Number (有限)・String・Array
  (深さ `MAX_JSON_KEY_DEPTH` = 64、`:20`) だけ。`extract_index_keys` (`index.rs:490-508`) は `resolve_path` → multiEntry なら配列の要素を
  `filter_map(json_to_idb_key)` して `sort` + `dedup`。呼び出し元は `update_indexes_for_put` (`index.rs:309`、`:331`) と `populate_index`
  (`:511`、`:538`)。
- 呼び出し元の全部: `git grep -n -w -e resolve_path -e json_to_idb_key -e extract_key_from_value -e extract_index_keys -e json_to_idb_key_depth -- crates`
  (crate の `cursor.rs:347`・`index.rs:331/490/494/500/507/538/570`・`ops.rs:17/19/20/83/666/672`・`util.rs:6/23/24/27/40`、host の
  `value.rs:13` の doc、`tests_indexeddb_value.rs:42` の comment)。
- cursor.update: host `native_cursor_update` (`cursor.rs:593`) は clone (`:603`) → `require_active` → crate の `update_current` (`:617`、
  crate `cursor.rs:328`) を呼び出しの場で走らせ、DataError と InvalidStateError を `:626` の arm で同期に投げる。crate の照合
  (`cursor.rs:345-354`) は `extract_key_from_value` が `None` なら照合を飛ばす。
- sequence の key path: host は `createObjectStore` (`database.rs:107-113`) と `createIndex` (`object_store.rs:818-829`、`IndexKeyPath::Sequence`)
  で拒む (`#11-idb-compound-index-keypath`)。
- §7.4 の host の実装 `js_to_idb_key` (`value.rs:116-189`): NaN・unpaired surrogate (`:135-150`)・深さ (`MAX_KEY_DEPTH` `:27`) は DataError、
  Array は `ObjectKind::Array { elements }` を読む、Date と buffer source は DataError (`:181-187`)。crate の `key.rs:24` に同じ値の
  `MAX_KEY_DEPTH`。`ObjectKind::Blob` と `ObjectKind::File` は VM にある (`object_kind.rs:432`・`:1161`)。guard の reject の arm に Blob は
  ある (`value.rs:307`)。
- 仕様: `body IndexedDB-3 evaluate-a-key-path-on-a-value` (step 1〜4、Blob / File の branch、末尾の NOTE)、`extract-a-key-from-a-value-using-a-key-path`
  (step 1〜5)、`check-that-a-key-could-be-injected-into-a-value` (step 1〜5)、`convert-a-value-to-a-key` / `convert-a-value-to-a-multientry-key`、
  `dom-idbcursor-update` (step 8・9)、`store-a-record-into-an-object-store` (step 5)、`index-construct` (§2.6)。
- §5.4 の DoD (4) の式: draft 6 の式は base の `factory.rs:231-233` に 3 件、draft 7 の式は 0 件 (`git grep -n -P` を base の 5 file に。
  対照の fixture は §5.4)。

### draft 9 で自分で読んで確かめたもの (base `af1b0b1d`、2026-12-12。`git diff --stat af1b0b1d HEAD -- crates` は空)

- crate `index.rs:567-576` (doc、ASCII の近似は `:574-576`)・`:577-582` (`is_valid_key_path`)・`:584-591` (`is_identifier`)。
- host `database.rs:93-133` (`parse_create_store_options`、step 8 の検査 `:124-131`)・`:137-155` (`native_db_create_object_store`)。
- crate `backend.rs:223-272` (`create_object_store`: 上限 `:231-243`、重複 `:245-255`、`INSERT` `:257-260`)、`BackendError::InvalidAccessError` `:70`。
- `unicode-ident`: `Cargo.lock:6354` (1.0.27)、elidex-js `Cargo.toml:71` の直接の依存、root `Cargo.toml` の `[workspace.dependencies]` に無い
  (`git grep -n -w 'unicode-ident' -- '*.toml'` は elidex-js の 1 件)、license `(MIT OR Apache-2.0) AND Unicode-3.0` (registry の
  `Cargo.toml:36`)、`deny.toml:47` の `Unicode-3.0`。lexer の述語 `lexer/ident.rs:11-18`。
- 仕様: `body IndexedDB-3 key-path-construct` (§2.5)・`dom-idbdatabase-createobjectstore` (§4.4 step 5・6・8)・`dom-idbobjectstore-createindex`
  (step 7)・`evaluate-a-key-path-on-a-value` (§7.1 step 3・4)、`body ecma262 prod-IdentifierName`・`sec-identifier-names-static-semantics-early-errors`
  (§12.7.1.1)・`prod-UnicodeEscapeSequence`・`prod-CodePoint`、`heading ecma262 12.7.1`。

### draft 12 で自分で読んで確かめたもの (base `8e4a8d1ab`、2026-12-23。**読んだだけで、build・test・`cargo` は何も走らせていない**)

- **読んだ file**: host の `indexeddb/` の `mod.rs`・`txn.rs`・`request.rs`・`factory.rs`・`database.rs`・`object_store.rs`・`cursor.rs`・`value.rs`、
  `pending_tasks.rs`、`vm/interpreter.rs`、`natives_promise.rs` (checkpoint)、`event_target_dispatch.rs`、`gc/roots.rs`・`gc/trace/host.rs`・`gc/prune.rs`、
  `lifecycle.rs` の unbind、`vm_api.rs` の `install_idb_backend`、crate の `ops.rs`・`cursor.rs`・`request_op.rs`・`database.rs`・`index.rs`・`transaction.rs`、
  shell の `animation_microtask_checkpoint` と `run_queued_tasks`、IDB の test の file。どれも C-2 が触る関数とその呼び出し元に限る。
- **checkpoint**: `VmInner::invoke_callback` は callback の後、`saved_completion_stack` が空なら `drain_microtasks` を呼ぶ。`drain_microtasks` の末尾が
  `idb_cleanup_transactions`。IDB の event は task から出るので、listener ごとに走る (U-C11 の残りの答え)。`idb_cleanup_transactions` は早く返らず、
  `cleanup_pending` の印を集め、`Active` のものだけを inactive にし、list が空なら commit する。印を立てるのは `txn::create_transaction` だけ。
- **`finalize_commit`**: `backend_txn` が `None` なら何もせず返る。`Started` でない transaction には使えない (K2×K3 を直した理由)。
- **失敗した操作**: put / add の書き込みと delete / clear は savepoint の中、key の決定 (generator の更新を含む) は外。cursor の update / delete は
  savepoint を使わない。`fire_error` は committing の時、元の error で event を出した後に abort する。
- **upgrade**: `native_idb_open` は request の `result` と `transaction` を `open()` の中で書き、transaction は `Active`。`dispatch_idb_upgrade` は
  transaction の entry が無くても event を出す。
- **clone**: own の getter を走らせる (#1142)。JSON の写し (`stringify_to_string`) は clone の上でも継承した `toJSON` と wrapper の変換の関数を呼ぶ。
  `js_to_idb_key` は配列の getter を走らせる (#1123)。
- **U-C14 の答え**: `structured_clone::clone_value` は `ObjectKind::File` を clone できないものに分類し、DataCloneError (step 10) になる。File は
  step 11 に届かないので、X15・X20 に File の case は足さない。trait の File の分類は残す (§7.1 step 4 の algorithm の一部)。
- **件数** (同日、`git grep` / `wc -l`): host の `IdbTransaction::begin` 2 か所、§5.3.1 の DoD (3) の古い名前 21 行、`js_to_idb_key` 16 行、`unicode_ident` 4 行、
  `got_deleted` 9 行。行数は §5.3・§5.5。
- **確かめていない** (実装の最初に赤い test で決める): X23 (i)(ii)・X24・X25 の base の観測、
  `commit_on_inactive_transaction_throws_invalid_state` の C-2-queue の後の順。

### draft 14 で自分で読んで確かめたもの (base `8e4a8d1ab`、2026-12-23。**読んだだけで、build・test・`cargo` は何も走らせていない**)

- **unbind の順**: `Vm::unbind` は `HostData::unbind` (session と dom の pointer・document を外すだけ) の後に IDB の rollback の loop → 7 つの表の clear。`idb_backend` は残る。`enqueue_versionchange` が読む
  `storage_origin_key` は `navigation` と `HostData` の設定だけを引き、送出の FIFO (`host_data/effect_queues.rs`) は `HostData::unbind` が触らない。
- **差し替え**: `install_idb_backend` は同じ `Rc` なら何もしない。違えば古い backend を取り出し、rollback → `abort_pending_idb_requests` → 6 つの表の clear。
- **`_idb_meta` を書く所**: `backend.rs` の `set_version` と `delete_database` だけ。`set_version` の呼び出し元は `database.rs` の `open_database`・`abort_upgrade` (`git grep -n '_idb_meta' -- crates/dom/elidex-indexeddb/src`)。
- **`abort_transaction`** は `Finished` を先に書き、list を local に取る。`dispatch_abort_done` は upgrade の open request に `error` を出す。`dispatch_idb_deliver` の stack scope は `deferred` の取り出しと list からの除去の後。
- **cursor の検査**: host の `native_cursor_advance` と crate の `advance` の両方に count の検査、host の `native_cursor_continue_primary_key` と crate の `continue_primary_key` の両方に source と方向の検査がある。
  `BackendError` に TypeError の variant は無い。
- **property の読み手**: `array_index::own_property` は `&mut VmInner` を取り、String の wrapper の own の `length` を返さない (`ops_property.rs` の `string_own_key` は private)。
- **test**: `commit_on_inactive_transaction_throws_invalid_state` は `tests_indexeddb.rs` だけにある。`tests_indexeddb*.rs` は 7 file。収集を置く helper は `vm/tests/helpers.rs` の `arm_gc_at_alloc`。
- **行数**: `gc/collect.rs` 1433、`lifecycle.rs` 640、`vm_api.rs` 776 (`wc -l`)。
- **確かめていない** (実装の最初の赤い test で決める): X30 (両方外した時)・X34 の赤。metadata を読まない `get` が落ちた表に対して返す error の種類 (X35 は `put` だけで固定する)。

### draft 15 で自分で読んで確かめたもの (base `8e4a8d1ab`、2026-12-23。読んだだけ)

- **`idb_schedule` の呼び出し元の phase**: `drain_microtasks` は `microtask_drain_depth` で入れ子を断ち、末尾 (step 5) で `idb_cleanup_transactions` を呼ぶ — page の code はその後に走らない。native の呼び出しの中は
  `gc_enabled = false` (`interpreter_call.rs`)、`drain_tasks` と checkpoint は `true`。`arm_gc_at_alloc` の k = 1 は `force_gc_before_next_alloc` で、収集の止まった窓では次の動く窓まで残る。
- **C-2-upgrade が触る所**: `PendingTask::IdbUpgrade` を作る所は `native_idb_open` の 1 か所、読む所は `execute_task` と `gc/roots.rs` の 2 か所 (`IdbUpgrade` で `crates/script/elidex-js/src` を探した)。
  `dispatch_idb_upgrade` は `request_id` から transaction を引く。`run_post_dispatch` は変えない。
- **versionchange の origin**: `enqueue_versionchange` は `storage_origin_key()` を中で読み、呼び出し元は open の upgrade の枝と `deleteDatabase` の 2 か所。
- **検査し直し**: host の `cursor.rs` の `refire` が、変換の後に `require_iterable` をもう一度呼ぶ。`advance` は count の変換が最初の `require_iterable` より前。
- **delete の `success`**: `dispatch_idb_deliver` → `fire_success` → `fire_idb_event` で、`IDBVersionChangeEvent` ではない (§7 Q8)。`IdbBackend` の `get_version` は `_idb_meta` の行の有無を `Option` で返す。
- **`IdbAbortDone` の順**: `abort_transaction` は `Finished` を書いてから `IdbAbortDone` を queue するまで script を走らせない。`dispatch_commit_done` は `complete` と open の `success` を同じ task で出す。

### まだ確かめていないもの

- (U-C14 は答え済み — 上の draft 12 の一覧。)
- ほかは無し (U-C1〜U-C13 と P1・P2 はすべて上で答え済み)。U-C11 の入れ子の checkpoint は走ると分かった (draft 12)。D8 の段 `Notified` が受ける。
