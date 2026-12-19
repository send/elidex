# Form の entry list の構築と form 送信経路の一本化 — program umbrella

Status: **umbrella、draft 2 (R1.10)** (実装前。R0 `76c5f73b` に plan-review の Step 3.5 の決定 H1-H27、architect の
構造 review r1 (R-1、R-2、OQ-1 / OQ-3 の答え)、PM 1746 (OQ-2 / 4 / 5 の答え) を入れた。R1.1 は PM 1751 の
2 つの決定: locked for reset を slice `fe2r` として入れる、OQ-6 を閉じる。R1.2 は R1.1 (`68f7ea04`) の full
re-review の Step 3.5 の決定 J1-J27 と、PM 1754 (slot の文案の扱い: 登録する ID が決まった、§7.1)、PM 1755 (memo は
分けずに進める。§5.3 の cell は per-PR plan を書く時にその plan へ出る) を入れた。R1.3 は R1.2 (`acb900aa`) の
Step 4.5 (Axes 2 / 3 / 5) の決定 L1-L14 と、base の移動 (`c6050081` → `87e08848`、merge は `aaa0379d`) を入れた。
R1.4 は R1.3 (`85997af2`) に、PM 1767 の 2 つの決定 ((A) D15 は `fe1` のまま。(B) constraint validation の候補の判定の
切り替えを reconciliation の umbrella の Slice 1 に束ねる)、`fe1` が閉じる slot 3 つ (PM 1775 / 1807 / 1813)、base の移動
(`87e08848` → `5e9ec0d7`、merge は `5a7c2760`) を入れた。
R1.5 は R1.4 (`c072579a`) に、PM 1824 の 3 つの決定 (問1: D15 は `fe1` を出て自分の slice `fe7` になる。問2: D16 と
selectedness setting algorithm の step 5.1.1 は `fe1` を出て select の作業の単位に移る。H11 の数え方を 1 つにする)、R1.4 の
Step 4.5 (Axes 2 / 3 / 5) の指摘 A2-1 から A5-7、base の移動 (`5e9ec0d7` → `4e4fe923`、merge は `9879592a`) を入れた。
slice が 1 つ増え (9 → 10)、`fe1` の範囲が狭まった: 構造を変える改訂である。R1.5a は R1.5 (`ecc46843`) に、L3 の driver の
判断 (PM 1824 問2 の理由の当てはめ。新しい PM の決定番号は無い) を入れた: `fe1` は base の select の扱いを single と multiple の
両方とも写し、select の読みの変更 (multiple の option の disabled の読み) は select の作業の単位に移る。R1.6 は R1.5a (`1140817d`) の
5 軸の full re-review の Step 3.5 の決定 F1-F15、PM 1836 (reset の slot、select の slot の Re-eval、serializer の移設の書き方)、
PM 1837 (directionality の定義の置き場: architect の裁定 r1)、base の移動 (`4e4fe923` → `88507838`、merge は `e108ef0d`) を入れた:
serialize を送信の algorithm の中に入れ (Q4-d)、列挙を listed にして読み手が category で絞る (Q1-e)。slice、辺、軸は変わらない。
R1.7 は R1.6 (`666c46fc`) の Step 4.5 (5 軸。CRIT 0 / IMP 8 / MIN 21) の決定 G1-G9 と PM 1842 を入れた: step 12-17 を plan の段で
driver が仕様の順に行う (Q4-d の 4)。口の drain は 2 つ (app-mode、thread-mode) とも POST の
resource を運ぶ (Q4-d の 5)。予約の token は process で一意 (Q4-c の 3)。slice、辺、軸は変わらない。
R1.7a は PM 1847 の義務、R1.7b は base の移動 (`88507838` → `30ef1bfa`、merge は `0c0e43d0`) と cite の引き直しだけを入れ、
R1.7c は R1.7b が誤って動かした cite 5 つを戻した。
R1.8 は R1.7c (`901ac04a`) の focused re-check (CRIT 0 / IMP 4 / MIN 4) の決定 (driver の `step35-R17.md` の H1-H8。本 memo の §4 と
§7.2 の H の番号とは別のもの) を入れた: Q4-d を algorithm の step と入力の表から書き直し、script が変えられる入力は driver がその
step で読む。文書の URL は driver が step 13 で sink から読む。slice、辺、軸は変わらない。
R1.9 は R1.8 (`0da00100`) の re-check (CRIT 0 / IMP 2 / MIN 3) の決定 (driver の `step35-R18.md` の D-1 から D-5) と PM 1871 を
入れた: 「engine の `current_url` は文書の URL である」は 2 つの前提 (commit の所が load された文書の URL を使うこと、script の
fragment navigation が同期であること) の後でだけ成り立つので、その 2 つを `fe4b` の、umbrella の外からの前提の辺にした (§5.1)。
Q4-d の設計、slice、軸は変わらない。
R1.9a は R1.9 (`f26c52a2`) に PM 1871 の訂正、12-19 を入れた: `fe4a` の merge だけが `fe4b` の前提 2 つの着地を待つ (plan、review、実装は
待たない。§5.1)。Q4-c の 2 の順序の主張を、navigate の step 21 に届く `location.assign` に限った。
R1.10 は R1.9a (`67de6a4d`) の 1 回きりの re-check (CRIT 0 / IMP 1 / MIN 6。driver の `step35-R19.md` の E-1 から E-6) と PM 1879
(architect の裁定 r1 `handoff/architect/rulings/2026-12-19-fragment-navigation-decided-at-the-engine-navigate-entry.md` を採る) を入れた:
engine → shell の口に入るのは navigate の step 21 に届く navigation だけで、engine の navigate の入口 1 つが step 16 を口に書く前に
決めることでそれを保つ。form の task の本体も同じ入口を呼ぶ (Q4-c)。`fe4b` の前提の辺 (b) の範囲は口の書き手の全部になり、供給するのは
自分の umbrella を持つ別の program の slice 1 本である (§5.1)。slice、軸は変わらない。
改訂の履歴は §10)。
Owner: L3 DOM/form。Base: origin/main `30ef1bfa` (code の参照はすべてこの commit の file + symbol + 行。R1.3 で
`c6050081` から `87e08848` に、R1.4 で `5e9ec0d7` に、R1.5 で `4e4fe923` に、R1.6 で `88507838` に、R1.7b で `30ef1bfa` に移し、間の commit が触った
code の cite を引き直した: §8 M35、M41、M44、M50、M54)。
書いた日: 2026-12-12。
出発点は L3 の brief (PM 1715 の 3 slot を読んだ結果、edge-dense と判定) と PM 1739 の決定。
本 memo は PR の切り方・依存・受け入れ条件・設計の骨格を決める。各 PR の plan は別 file に書き、それぞれ
`/elidex-plan-review` を通す (CLAUDE.md「Edge-dense work」)。本 memo の構造を変える改訂は full re-review。

## §0. Charter

位置: paydown の終了条件 (c)「本番で黙って誤る slot を 0 に」に当たる欠陥の束である。D1・D3・D6・D8 は送信内容が
黙って違い、D12 の sandbox の行は VM の経路が forms flag を読まない (fail-open)。

### §0.1 直す欠陥

仕様の正は HTML §4.10.22.4 *Constructing the entry list* (9 step)、HTML §4.10.22.3 *Form submission
algorithm*、XHR §4 *Interface FormData* の constructor (§9 の citation table)。base での欠陥:

| # | 欠陥 | 仕様 | 今の code | slot |
|---|---|---|---|---|
| D1 | hidden の `_charset_` が encoding 名でなく保存値を送る | §4.10.22.4 step 5.9 | `submit.rs` の `collect_control_entry` の既定の腕 (`:445-473`) | `#11-form-entry-hidden-charset` |
| D2 | `new FormData(form)` が `formdata` を発火しない | 同 step 7、XHR §4 ctor step 1.2 | `form_data.rs:181` `native_form_data_constructor` | `#11-formdata-constructor-formdata-event` |
| D3 | `requestSubmit(submitter)` の entry list に submitter が入らない | §4.10.22.3 step 7 | `html_form_proto.rs:508` → `form_data.rs:264` → `collect_form_data(dom, form)` | `#11-form-requestsubmit-submitter-entry` |
| D4 | dirname の entry が無い | §4.10.22.4 step 5.11 | 実装なし (§8 M7)。#1019 が欠けの位置 2 つに slot ID の comment を置いた (`submit.rs:187-189` の末尾追加の中、`:374-378` の `collect_control_entry` の doc comment。§8 M50) | `#11-form-entry-dirname` (PM 1821。台帳に行が在る: §7.1)。`fe6` で閉じる。範囲に入っている根拠は PM 1739 (本 umbrella の範囲) と R1.6 の Step 3.5 の決定 F13 (member にする) で、受け側は `fe6` (PM 1842 (4))。R1.5a までは「台帳に無い、PM 1739 で範囲」と書いていた |
| D5 | datalist 祖先を持つ field を除外しない | 同 step 5.1 | 実装なし (§8 M7、M42: `collect_control_entry` の除外の条件は `:383` の 1 行で、祖先を見ない。#1017 が欠けの位置に slot ID の comment を置いた: §8 M44) | `#11-form-entry-datalist-ancestor` (PM 1813。R1.3 までは「台帳に無い、PM 1739 で範囲」と書いていた) |
| D6 | controls が tree order でない。`form` 属性で関連づいた control が末尾に来る。子孫で `form` 属性が自分の form を指す control は 2 回入る。子孫で別の form に属する control も入る | 同 step 3 | `submit.rs:330` `collect_form_data` (子孫の walk + `:347-364` の id の逆引き query) | `#11-form-owner-ecs-component` の facet (§1.6 の結論) |
| D7 | shell の送信経路で `formdata` が発火しない | §4.10.22.3 step 7 | `form_input.rs:132` `handle_form_submit` | 台帳に無い (PM 1739 で本 umbrella の範囲) |
| D8 | submitter の entry が末尾に付く (shell 経路) | §4.10.22.4 step 5 (tree order の中で「button は submitter の時だけ」) | `submit.rs:167-192` `build_form_submission` | D3 と同根 |
| D9 | `FormData` ctor が submitter 引数を無視し、null や form でない object を空の list として受ける | XHR §4 ctor step 1.1。引数の変換は Web IDL §3.6 *Overload resolution algorithm* + §3.2.20 *Nullable types — T?* + §3.2.15 *Interface types* | `form_data.rs:181-213` (comment が「VM-defined deviations」と書く) | D2 / D3 の slot の隣 (本 umbrella の `fe1`) |
| D10 | 再入の flag が 2 つとも無い | §4.10.22.3 step 2、step 5.1-5.2、§4.10.22.4 step 1-2、8 | 該当 state なし | `#11-form-requestsubmit-reentrancy-guard` |
| D11 | `form.submit()` が何もしない | HTML §4.10.3 *The form element* の `submit()` (`#dom-form-submit`: submitted from submit() = true で §4.10.22.3 を呼ぶ) | `html_form_proto.rs:468` `native_form_submit` | `#11-form-navigation` の一部 |
| D12 | 送信経路が 2 本あり、validation・submit event の submitter・formdata・sandbox・navigation がそれぞれ片方にしか無い | §4.10.22.3 は 1 つの algorithm | §1.4 の表 | 一部は各 slot、残りは台帳に無い |
| D13 | button の type の Auto 状態を常に submit button と分類する | HTML §4.10.6 *The button element* | `elidex-form-core` `lib.rs:255` `from_tag_and_type_attr`、`html_button_proto.rs:282` `native_button_get_type` | `#11-button-type-auto-state` (PM 1725) |
| D14 | `form.reset()` に「locked for reset」の flag が無い (`reset` の listener からの `form.reset()` が無限に再帰する)。reset の経路が 2 本 (VM と shell) あり、どちらも「form を reset する」algorithm を自分で組み立てる | HTML §4.10.3 の `reset()` の method steps 1-4、HTML §4.10.23 *Resetting a form* の reset step 1-2 | `html_form_proto.rs:590` `native_form_reset`、`form_input.rs:296` `handle_form_reset` (§8 M26) | script の経路の flag は `#11-form-reset-reentrancy-lock` (PM 1791、Owner L3、Re-eval 2027-01-15。`fe2r` で閉じる。PM 1836: PM 1751 の「slot は作らない」は、後から登録した PM 1791 が上書きした)。経路の 2 本立ては台帳に無い (PM 1751 で本 umbrella の範囲、`fe5`) |
| D15 | (R1.3) textarea の entry が API value を送り、`wrap` が Hard の時の textarea wrapping transformation を当てない | §4.10.22.4 step 5.10 の「value of the field element」。textarea の value は HTML §4.10.11 *The textarea element* が「API value に textarea wrapping transformation を当てたもの」と定める | `submit.rs` の `collect_control_entry` の既定の腕 (`:470` が `fcs.api_value()` を読む)。transformation の実装は無い (§8 M37) | 台帳に無い。R1.3 で base を移して step 5.10 の読みを引き直した時に見つけた。PM 1739 の範囲への追加として本 umbrella に残す (PM 1767 (A)。slot は作らない)。**置き場は自分の slice `fe7`** (R1.5、PM 1824 問1。R1.3 / R1.4 は `fe1` に入れていた: PM 1767 (A) の「`fe1` に」の部分は PM 1824 が置き換えた。§4 の lens) |
| D16 | (R1.4) single の select が step 5.6 を通らず、常に 1 つの entry (`fcs.value`) を作る。選択が無い select と、選ばれた option が disabled だけの select も entry を作る | §4.10.22.4 step 5.6 (selectedness が true で disabled でない option ごとに 1 entry) | `submit.rs` の `collect_control_entry`: step 5.6 の腕は `FormControlKind::Select if fcs.multiple` (`:411`) だけで、single は既定の腕 (`:445-473`) に落ちる (§8 M42) | `#11-select-single-entry-list` (PM 1807)。**本 umbrella では直さない** (R1.5、PM 1824 問2: select の作業の単位が、selectedness の書き手と同じ単位で直す。R1.4 は `fe1` で閉じるとしていた。`fe1` は single の読みを base のまま写す、Q1-h)。番号は他の節からの参照のために残す |
| D17 | (R1.4) navigation の経路が、名前のある disabled な submitter の entry を足す | §4.10.22.4 step 5.1 (disabled な field は飛ばす。submitter も field の 1 つ) | `submit.rs:167-192` `build_form_submission` の末尾追加は、保存した kind (`SubmitButton`) と name が空でないことだけを見る (`:173`。§8 M42) | `#11-form-disabled-submitter-entry` (PM 1775)。D8 と同じ末尾追加の別の欠け。D3 (VM の経路が submitter の entry を**落とす**) とは逆向きの別件 |

D6 の「2 回入る」「別の form の control も入る」は code を読んだ結果で、実行して確かめていない (cargo は走らせて
いない)。`fe1` の最初の red cell がこれを確かめる (§5.3)。

### §0.2 なぜ program か

交わる軸が 6 つある (§2。R0 は 5 つ、R1 で NAV を足した)。CLAUDE.md「Edge-dense work」の ≥3 に当たるので、umbrella + per-PR plan に分け、
各 PR を実装前に `/elidex-plan-review` にかける (PM 1739 で決定済み)。1 PR で「中身を直す」だけにすると、
step 7 で script が走ること (EVENT)、flag の置き場所 (FLAG)、発火の層 (PATH) の決定を実装者が場当たりで下す
ことになる。

## §1. 設計 (Q1-Q4 と PR-0、隣の slot)

各決定の行末に根拠の段を書く: **[仕様]** / **[原則: 名前]** / **[測定: §8 の番号]**。原則ごとの lens は §4。

### §1.1 Q1 — entry list を構築する正準の関数は 1 つ、elidex-form に置く

- **決定 Q1-a**: 正準の関数は elidex-form の `construct_entry_list` (NEW)。引数は仕様と同じ (form, submitter,
  encoding) に、script を走らせる seam (§1.3 の `FormEventSink` (NEW)) を足したもの。step 1-9 の順序はこの関数が
  持つ。 **[仕様: §4.10.22.4 は 1 つの algorithm]** **[原則: One issue, one way / Layering mandate]**
- **決定 Q1-b**: step 3-5 (script が走らない部分) は同じ module の純関数 `collect_entry_list` (NEW:
  `(dom, form, submitter, encoding) -> Vec<FormDataEntry>`) に置く。公開の入口の数は slice ごとに次のとおり
  (R1 で直した。R0 の「どの PR の後も公開の入口は 1 つ」は、`fe2` から `fe4b` の間に shell が entry list を作る道を
  無くしていた — §4 の H10 の lens、slice ごとの shell の経路は §5.1 の表):
  - `fe1`: `collect_entry_list` が唯一の公開の入口 (呼ぶのは VM の 2 か所と shell の `handle_form_submit`)。
  - `fe2` から `fe4b`: script の入口はすべて `construct_entry_list`。`collect_entry_list` は公開のまま残り、crate の
    外の呼び出しは **shell の `handle_form_submit` の 1 か所だけ** (base と同じ「`formdata` を発火しない shell の
    経路」。D7 は `fe5` まで残る)。VM host から `collect_entry_list` を呼ばないことは `fe2` の構造の cell が守る
    (`fe2-no-pure-collect-in-vm`)。
  - `fe5`: shell の呼び出しが消え、`collect_entry_list` を crate 内に閉じる。公開の入口は `construct_entry_list`
    1 つ (`fe5-no-legacy-path`)。
  中間のための新しい関数・shim は作らない: 残すのは最終形にも在る純関数の可視性だけである。
  **[原則: One issue, one way / 設計優先]**
- **決定 Q1-c**: 4 つの呼び出しの収束。 **[原則: One issue, one way / 後方互換性は維持しない]**

  | 今の呼び出し | 収束後 |
  |---|---|
  | `collect_form_data(dom, form)` (`submit.rs:330`、公開) | 削除。子孫の walk (`walk_form_descendants`、`collect_form_entities`) も削除 |
  | `build_form_submission` の末尾追加 (`submit.rs:167-192`) | 削除。関数は step 10-12 (method / dialog / action の読み) だけを残し、entry list は引数で受ける (`fe1`: shell は `collect_entry_list` の結果を渡す)。submitter の entry を作る場所は step 5 の中の 1 か所になり、step 5.1 の除外が submitter にも掛かる (D17、Q1-i)。`fe4a` で driver (§1.4) の step 10-11 に、`fe4b` で step 12-17 になる (R1.7: step 12 の空の `formaction` と step 17 の enctype を `fe4b` が直す、Q4-d の 4) |
  | `requestSubmit` → `build_form_data_from_form` (`form_data.rs:264`) | `fe1`: submitter を渡す。`fe2`: `construct_entry_list` (戻り値が `None` なら `formdata` を発火せずに戻る。Q2-b)。`fe4a`: driver 経由 |
  | `FormData` ctor → `populate_form_data_from_form` (`form_data.rs:228`) | `fe1`: submitter を検査して渡す。`fe2`: `construct_entry_list` を直接呼ぶ (XHR §4 ctor step 1.2) |

- **決定 Q1-d**: entry の値は `EntryValue` (NEW: `String(String)` / `File { name, type, bytes }`)。step 5.8.1 の
  「空の File」を文字列の空値で代用するのをやめる。選ばれた file の list は未実装 (`#11-input-file-shell-staging`)
  なので、今は常に step 5.8.1 の枝に入る。step 5.8.2 はその slot が同じ 1 か所に足す。
  `File` の `bytes` は共有の `Arc<[u8]>` にする (VM の Blob の格納 `BlobData.bytes` と同じ型、`vm/host/blob.rs`):
  VM の entry を engine-independent な値にする変換は storage を共有し、bytes を複写しない (§3.1)。
  `EntryValue::String` (NEW) が持つ型は `elidex_plugin::DomString` である: base の `FormControlState.value` と
  `FormDataEntry.value` が持つ DOMString の型 1 つ (#948 `87e08848` で着地した。R1.2 までは未 merge の branch の
  予定として書いていた、§8 M39)。entry list のための 2 本目の文字列型は作らない (§2 の外との交点)。
  entry の **name** も同じ型である (R1.4): X38 V (#996 `e4a347f6`) が `FormControlState.name` と `FormDataEntry.name` を
  `DomString` に、`form_owner` を `Option<DomString>` に替えた (§8 M41)。step 5.5 の name は属性の値の code unit の列の
  ままで、step 5.9 の `_charset_` との照合 (ASCII case-insensitive) はその列に対して行う: 照合の前に lossy な
  `to_scalar` を通さない (孤立した surrogate を含む name は `_charset_` に一致しない)。
  **[仕様: step 5.8]** **[原則: Ideal over pragmatic / One issue, one way]**
  **[契約: `dependency-order.md` §4「CharacterData の格納と境界の演算」— DOMString の型は 1 つ、持ち主は
  `#11-dom-text-code-unit-fidelity`]**
- **決定 Q1-e (列挙は listed、絞るのは読み手)**: form に属する control の列挙は、elidex-form の `form_owned_controls`
  (NEW: `(dom, form) -> Vec<Entity>`) が唯一である。返すのは **form owner が form である listed element の全部**を
  tree order で並べたもの (HTML §4.10.2 *Categories* の listed elements: button、fieldset、input、object、output、select、
  textarea、form-associated custom element)。中身は「form の root の子孫を tree order で歩き、listed で、
  `resolve_form_owner` (`radio.rs:15`) が form を返す要素を残す」。category の filter は列挙に入れず、**読み手が自分の
  category で絞る**:
  - entry list の step 3 (「form owner が form である submittable element を tree order で」)、validation (`fe3`)、
    default button と implicit submission (`fe5`): submittable (`is_submittable`、Q1-j)。
  - reset (`reset_form`、`submit.rs:509`。HTML §4.10.23 *Resetting a form* の reset step 2 は「form owner が form である
    resettable element」): resettable (HTML §4.10.2 の resettable elements: input、output、select、textarea、
    form-associated custom element)。**判定は要素の種類で行い、`FormControlKind` では行わない。** kind の `SubmitButton` /
    `ResetButton` / `Button` は `<button>` (resettable でない) と `<input type=submit|reset|button>` (input なので
    resettable) の両方を表すので、kind で絞ると後者の reset algorithm を落とす: `<input name=s>` に `s.value="d"` →
    `s.type="submit"` → `s.value="x"` → `form.reset()` の後の送信は、input の reset algorithm が走れば (s,"x")、落とせば
    (s,"d") になる。関数は `is_resettable` (NEW、`elidex-form-core`)。**判定の核は tag を取る関数**で (input / output /
    select / textarea を true にする)、`(dom, entity)` を取る形はその上の wrapper (tag を読んで核を呼ぶだけ) である
    (R1.7、G3。下の `is_listed` と同じ形)。base の `reset_form` は `FormControlState` を持つ子孫の全部に `reset_value` を
    当てていて、`<button>` も訪れる (doc comment `:501-502` が「non-resettable な kind も訪れる」と書いている)。
  - **「listed か」の判定も 1 つ** (`is_listed` (NEW、`elidex-form-core`)) で、form owner を
    書く所の全部と列挙がそれを通る: `fe1` の `from_element` の `form_owner` の初期化 (§1.6)、reconciler の `"form"` の腕
    (`reconciler.rs:243`。base は `FormControlState` を持つ kind の全部に書く)、`form_owned_controls`。
    **判定の核は tag (か、tag から決まる種類) を取る関数で、`(dom, entity)` を取る形はその上の wrapper** である (R1.7、G3。
    R1.6 は `(dom, entity) -> bool` だけを書いていた): `FormControlState::from_element(tag, attrs)` (`lib.rs:843`) は dom も
    entity も受けないので、`(dom, entity)` の形しか無いと初期化の所が判定を自分で書き、定義が 2 つになる。`from_element` は
    核を直接呼び、reconciler の腕と `form_owned_controls` は wrapper を呼ぶ。式は核の 1 つだけである。
    form owner を持てるのは form-associated element で (HTML §4.10.2)、そのうち `form` 属性で祖先でない form と関連づくのが
    listed element である (*reset the form owner* の step 3、HTML §4.10.18.3)。meter と progress は form-associated element で
    なく、form owner を持たない (R1.7、G5: R1.6 は「listed でないので持たない」と書いていた。結論は同じ):
    `<meter form=f>` の `form_owner` は init の後も `setAttribute` の後も `None` で、
    書いた経路で所属が変わらない (base は parse の時は `None`、`setAttribute` の後は `Some`)。listed だが
    `FormControlState` を持たない要素 (fieldset、object) の扱いは §1.6 の既知の差の表。
  form owner の**前向きの解決** (control → form) は `#11-form-owner-ecs-component` のまま (§1.6)。
  architect の r1 (OQ-1 の答え) が置いた契約 3 つを本 umbrella の全 slice が守る:
  (i) 逆向きの列挙 (form → controls) は `form_owned_controls` だけ。
  (ii) 本 umbrella が足す前向きの読み (`fe1` の ctor の検査、`fe4a` の driver、`fe5` の activation) は
  `resolve_form_owner` 1 つを通し、`find_form_ancestor` を新しく呼ばない。
  (iii) form-owner の program は、この 2 つの関数の中身を component の読みに替える。
  **[仕様: step 3、§4.10.23 reset step 2、§4.10.2 の listed / submittable / resettable]** **[原則: One issue, one way
  (列挙は 1 つ、「listed か」の判定は 1 つ)]** **[契約: architect r1 OQ-1]**
- **決定 Q1-f**: `encoding` 引数は `&'static encoding_rs::Encoding` (workspace の既存の依存、§8 M9)。ctor は
  UTF-8 (仕様の既定値)。送信経路も UTF-8 を渡す: serializer (Q4-d) が UTF-8 しか出さない間、`_charset_` の値と
  実際の byte 列を一致させるためである (§2 CONTENT × PATH)。§4.10.22.5 *Selecting a form submission encoding*
  (`accept-charset`、文書の encoding) は serializer の encoding の対応と同時にしか入れられないので
  `#11-form-navigation` に残す (§7.2 H3)。 **[仕様: step 5.9 は「encoding の名前」]** **[原則: 設計優先]**
- **決定 Q1-g**: step 5.1 の「disabled」は、form derived-state reconciliation の umbrella
  (`docs/plans/2026-07-form-derived-state-reconciliation.md` §3.1) が正準形と決めた pull の述語
  `is_effectively_disabled(entity, dom)` (planned: その umbrella の Slice 1 が `elidex-form-core` に作る。base の
  crates には無い、§8 M15) で読む。定義は「自分の `disabled` 属性が在る、または disabled な fieldset の子孫 (最初の
  legend の中を除く)」で、`Attributes` と tree だけを読み、**`fcs.disabled` を読まない**。
  **順序の辺を置く** (R1.3、L1。R1.2 までは「先に着地した方が述語を作る」と書いていた): その umbrella の
  **Slice 1 が `fe1` より先に着地する**。
  **Slice 1 の中身** (R1.4、PM 1767 (B))。Slice 1 は、disabled について次の 4 つを 1 つの PR で行う (その umbrella の
  Slice 1 は他の form の pseudo-class も同じ PR で pull にする。本 umbrella が依るのは disabled の分。Slice 1 は自分の
  `/elidex-plan-review` を通る):
  1. 述語 `is_effectively_disabled` の定義。
  2. `elidex-css` の `selector/matching.rs` の `:disabled` / `:enabled` を述語に替える。
  3. step 5.1 の読み手 (base の `collect_control_entry`、`submit.rs:383` の `fcs.disabled`) を述語に替える。
  4. constraint validation の候補の判定 (`is_constraint_validation_candidate`、`elidex-form-core`
     `validation/mod.rs:19`) の disabled の読みを述語に替える。base は保存した `state.disabled` を先に読み (`:27`)、
     その後で `is_fieldset_disabled` を読む (`:41`) 手書きの OR である。

  1-3 は、その umbrella の §6 の Slice 1 の行 (`:194`) と §4.1 の `collect_control_entry` の行 (`:159`) が既に書いて
  いる。4 は、その umbrella では §4.1 の `validation/mod.rs` の行 (`:158`) と §6 の Slice 2 の行 (`:195`) が Slice 2 に
  割り当てている collapse で、PM 1767 (B) がそれを Slice 1 に移した。本 memo はその umbrella の設計の持ち主ではなく、
  その本文を設計し直さない: **slice の切り方の変更は、本 umbrella が要る入力として書く**。Slice 1 の per-PR plan が 4 を
  範囲に入れ、その umbrella の本文 (§4.1 `:158`、§6 `:194`-`:195`、§8 の test plan `:229`) を同じ plan の中で直す
  (§7.4 の「reconciliation の Slice 1」の項)。
  **その memo に pointer を 3 行置いた** (R1.5、A3-2): PM 1767 (B) を引く 1 行を、§4.1 の表の後 (`:168`)、§6 の表の後
  (`:200`)、§8 の test plan の Slice 2 の行の次 (`:230`) に足した。表と本文は書き換えていない (pointer だけ)。R1.4 までは
  この決定が本 memo の §7.4 にしか無く、受け手 (Slice 1 の per-PR plan) がまだ無いので、その memo だけを読んで Slice 1 を
  書くと候補の判定が Slice 2 のまま残り得た。上の行番号は pointer を足した後のもの (§8 M45)。
  3 を 2 と束ねる理由は、その umbrella の §4.1 の spec-critical な束ね: step 5.1 の読み手は `:disabled` の切り替えと同じ
  PR で替え、「`:disabled` に match する (greyed) のに送信される」release を作らない。`fe1` が先に述語を作って
  step 5.1 だけを pull にすると、`:disabled` は `ElementState::DISABLED` (init の時の写し) を読んだままで、その束ねを
  本 umbrella が割ることになる。
  4 を 3 と束ねる理由 (PM 1767 (B)) は、**validation を通らずに送信される窓を作らない**ことである。3 だけを述語にして
  4 が手書きの OR のままだと、init の後で fieldset の disabled を外した control が「disabled でないので entry は入る /
  保存した `state.disabled` が true のままなので候補でなく、validation を通る」になり、`required` で空の control が
  script の `requestSubmit()` で validation なしに送信される (base では entry が入らず、候補でもない)。仕様の disabled は
  1 つの概念で、entry list の除外 (§4.10.22.4 step 5.1) も barred from constraint validation (HTML §4.10.19.5。
  statically validate の step 3.1 が候補でない field を飛ばす) もそれを引く。1 つの送信の中で disabled の答えが 2 つに
  割れる release を作らないために、3 と 4 を同じ PR で替える。R1.3 はこれを「Slice 1 と `fe3` の間に残る窓」として
  書き、束ねるかを Slice 1 の plan の問いにしていた: PM 1767 (B) が「束ねる」と決めたので、窓は無い。
  `fe1` の用意ができた時に Slice 1 が未着地なら、同じ持ち主 (L3) が Slice 1 を先に、その umbrella の PR として着地
  させる。step 5.1 の読み手と候補の判定の切り替えは Slice 1 のもので、`fe1` はその上に建つ: `collect_control_entry` を
  `collect_entry_list` に置き換える時に、同じ述語の読みを保つ。本 umbrella は述語を作らない。
  R0 の `fcs.disabled || is_fieldset_disabled(entity, dom)` は誤りだった: fieldset からの push
  (`fieldset.rs` の `disable_descendants`、`init.rs` の `create_form_control_state`) が `fcs.disabled = true` を
  書き、false に戻すのは自分の属性を見る reconciler の `"disabled"` の腕 (`reconciler.rs:249`) だけなので、
  fieldset の disabled を外した後と、control を fieldset の外へ動かした後に `fcs.disabled` が true のまま残る
  (§8 M16)。保存した派生値を読まず、読む時に導く (PRED と同じ考え方)。
  送信の algorithm が disabled を読む所の全部と、本 umbrella の slice の持ち分 (R1.4 で直した。R1.2 の J2 と R1.3 の
  L1 は、候補の判定の切り替えを `fe3` のものとしていた):
  - step 5.1 (`collect_entry_list`、`fe1`)。述語への切り替えは Slice 1 で、`fe1` は置き換えで読みを保つ。submitter の
    entry も同じ step 5.1 を通る (Q1-i) ので、自分の属性で disabled な submitter も、disabled な fieldset の中の
    submitter も entry を作らない。
  - constraint validation の候補の判定 (`fe3`)。述語への切り替えは Slice 1 で済んでいる。`fe3` は validation の
    algorithm (列挙、集めてから発火する順、発火の口) を elidex-form に移すだけで、`is_constraint_validation_candidate` の
    中身に触れない。form の validation (step 5.4、form の `checkValidity` / `reportValidity`) と要素単位の読み手
    (`validity`、`willValidate`、`validationMessage`、`checkValidity` / `reportValidity`) はすべてこの 1 つの関数を通る
    ので、Slice 1 の 1 回の切り替えで揃っている。`fe3` が持つのは、移設の前後で答えが変わらないことの pin の cell
    (`fe3-fieldset-undisabled-candidate`) である。その umbrella の Slice 2 に残るのは `radio.rs` と `init.rs`
    (§2 の外との交点)。
  - activation behavior の step 1 と default button (`fe5`)。

  述語は `fe1` の時点で必ず在る (Slice 1 が先に着地する) ので、`fe3` / `fe5` は条件なしにそれを読み、
  `fcs.disabled` を新しく読まない。push の削除、`ElementState::DISABLED` の writer、`fcs.disabled` の他の読み手
  (`radio.rs`、`init.rs`、shell) は reconciliation の umbrella の持ち分のまま動かさない (同 §4.1 の audit と §6 の
  Slice 2 / 5、shell の読み手は `#11-shell-effective-disabled-predicate-adoption`)。2 つ目の述語も 2 つ目の
  片づけの計画も作らない。
  **[仕様: HTML §4.10.19.5 の disabled の定義と barred、§4.10.21.2 statically validate step 3.1]**
  **[原則: ECS-native first (derived は query で導く) / One issue, one way (1 つの送信で disabled の読みは 1 つ。
  既存の umbrella の正準形に乗る。述語を作る PR も、読み手 2 つを替える PR も 1 つ: Slice 1)]** **[契約: reconciliation の
  umbrella §4.1 の spec-critical な束ね。順序の辺は Slice 1 → `fe1`]** **[決定: PM 1767 (B)]** **[測定: M15、M16、M40、M43]**
- **決定 Q1-h (R1.5 で狭め、R1.5a でさらに狭めた。PM 1824 問2 とその理由の当てはめ)**: step 5.6 (select) について `fe1` が
  行うのは置き換えだけである。**`fe1` は select の観測できる挙動を変えない** (single も multiple も)。
  - **置き換え**: `collect_entry_list` の select の所は、base の `collect_control_entry` の select の扱いを、single と
    multiple の両方の枝とも読みを変えずにそのまま写す。single の select は base の既定の腕 (`submit.rs:445-473`) と同じく
    `fcs.api_value()` を値とする entry を 1 つ作り、multiple の select は base の `Select if fcs.multiple` の腕 (`:411-422`) と
    同じく `fcs.options[]` の `selected` と `disabled` (init の時の写し) を読む (`:417` の `opt.selected && !opt.disabled`)。
    どちらの枝も base の slot ID の comment を運ぶ: single の枝は `#11-select-single-entry-list` (base の `:447`。#1017 の後、
    欠けの位置に ID が在る)、multiple の枝は `#11-select-value-split-sot` (base の `:412-415`。写しの selectedness と
    disabledness が古くなり得ることを書いている)。step 5.6 を single / multiple を分けない 1 つの枝にすること (D16) も、
    multiple の枝の option の disabled の読みを述語に替えることも、`fe1` では行わない。
  - **`fe1` が持たないもの** (R1.5、R1.5a): step 5.6 を 1 つの枝にすること、select の読みの変更の全部 (option の disabled を
    既存の述語 `is_option_disabled` (`elidex-dom-api` `element/option_disabled.rs`。HTML §4.10.10 の option の disabled の
    定義 `#concept-option-disabled`: 自分の `disabled` 属性と祖先の optgroup の `disabled`) で読むこと。PM 1805 の facet の
    うち送信の経路の分)、single の select の「selectedness が true の option は高々 1 つ」を立てる selectedness の書き手、
    selectedness の出所、display size の読み。受け手は select の作業の単位
    (`#11-select-value-split-sot` の単位。PM 1774: 本 umbrella と reconciliation の Slice 1 の後。`#11-select-single-entry-list`
    の受け手もこの単位になった: PM 1824 問2)。R1.4 は「`fe1` が step 5.6 を 1 つの枝にし、`init_select_options` に
    selectedness setting algorithm の step 5.1.1 を足す」としていた。その形は、1 つの枝が読む不変条件を立てる書き手のうち
    init の 1 つだけを直すので、残りの書き手の欠けを `fe1` が新しい誤りとして送信に出す (R1.4 の Step 4.5 の A2-1、A3-3):
    - reset: `reset_form` (`submit.rs:509`) → `reset_value` (`elidex-form-core` `lib.rs:694-704`) は option の selectedness を
      戻さない (`reset_form` の doc comment が `#11-select-value-split-sot` を引いて書いている)。`<select name=s><option value=a
      selected><option value=b>` で b を選び、reset して送信すると、仕様は (s,a)、base は (s,"") で、R1.4 の `fe1` は (s,b) に
      なる (HTML §4.10.7 の select の reset algorithm の step 2-3)。
    - `multiple` の付け外し: reconciler の `"multiple"` の腕 (`reconciler.rs:260`) は `fcs.multiple` を替えるだけである。option を
      2 つ選んだ後で `multiple` を外すと、base は 1 つの entry で、R1.4 の `fe1` は 2 つ作る (仕様は HTML §4.10.7 の select の
      attribute change steps の step 3: 最初の 1 つを残して false にする)。
    - 書き手の一覧 (R1.4 は `select_option` を落としていた、A2-5): `init_select_options` (`select/mod.rs:229`。selectedness
      setting algorithm の step 6 は在り、step 5.1.1 は無い)、`select_option` (`:434`。`navigate_select` (`:455`) が呼ぶ。
      `clear_all_selected` (`:424`) を通るので「高々 1 つ」を保つ)、reset (無い)、`size` / `multiple` の attribute change steps
      (無い)、display size の導出 (2 か所で規則が違う: 台帳の `#11-select-value-split-sot` の PM 1774 の facet)。

    1 つの枝の読みと、その不変条件を立てる書き手の全部は、同じ単位で入れる。本 umbrella がその単位に渡す入力 (上の 2 つの
    場合、R1.4 の `fe1` の cell のうち single の分、step 5.1.1 を書き手の側に置くという R1.4 の lens の結論、R1.5 が `fe1` に
    置いていた multiple の option の disabled の読みと cell `fe1-select-optgroup-disabled-dynamic`) は §7.4 の「select の作業の
    単位」の項に書く。
    - **multiple の option の disabled の読みも select の単位** (R1.5a。R1.5 は `fe1` に残していた: §4 の lens)。述語の読みは
      option の list が古くない時にだけ正しい。list は init の時の写しで (§7.2 H6)、述語の読みを `fe1` が先に入れると、
      disabled な optgroup の中で selected だった option を init の後に select から外した場合、base は写しの disabled で entry を
      作らないのに、`fe1` の後は entry を作る。`fe1` が select に新しい観測できる誤りを入れることになり、PM 1824 問2 の理由
      (base に無い誤った送信を `fe1` が出さない) に当たる。list の出所を直す単位が、同じ単位で読みを替える。
  **[仕様: step 5.6、§4.10.10 の option の disabled。§4.10.7 の selectedness setting algorithm / reset algorithm / attribute
  change steps は select の単位のもの]** **[原則: One issue, one way (select の entry の読みと書き手の持ち主を 1 つに) /
  本番で黙って誤る slot を 0 に (`fe1` が select に新しい誤りを入れない)]** **[決定: PM 1824 問2、R1.5a は L3 の driver の
  判断 (同じ理由の当てはめ)]** **[測定: M42、M48]**
- **決定 Q1-i (R1.4: submitter の entry と datalist 祖先 — step 5.1 は field ごとに 1 回、submitter にも同じく)**:
  - **submitter の entry を作る場所は step 5 の中の 1 か所**。base は 2 つの経路が step 5 の外で submitter を扱い、
    逆向きに誤る: VM の経路 (`requestSubmit` → `build_form_data_from_form` → `collect_form_data`) は submitter を
    渡さないので entry が常に無い (D3、`#11-form-requestsubmit-submitter-entry`)。navigation の経路
    (`build_form_submission` の末尾追加、`submit.rs:167-192`) は step 5.1 を通さないので、名前のある disabled な
    submitter の entry が入る (D17、`#11-form-disabled-submitter-entry`、PM 1775)。`fe1` で末尾追加を削除し
    (Q1-c)、submitter は `collect_entry_list` の引数として tree order の位置で step 5.1 → 5.4 → 5.10 を通る。
    これで D3、D8、D17 が同じ 1 つの変更で閉じる: D17 のための分岐は足さない。step 5.1 の disabled は Q1-g の述語
    なので、disabled な fieldset の中の submitter も入らない。`requestSubmit(disabled な button)` は TypeError に
    ならない (HTML §4.10.3 の method step 1 が見るのは submit button かと form owner だけ) ので、disabled な submitter は
    script から algorithm に届く: 除外するのは step 5.1 である。
  - **submitter の値の出所が変わる** (R1.6)。base の末尾追加は submitter の値に `value` 属性 (optional value、
    `submit.rs:180-182`) を使う。`fe1` の後は、他の field と同じ step 5.10 の「value of the field element」
    (`fcs.api_value()`) である。step 5.10 が使うのは要素の value で、optional value を使うのは `method=dialog` の result
    (§4.10.22.3 step 11.5) だけなので、仕様の向きの変更である。`<button>` の value は `value` 属性そのもの (dirtiness が
    無い) で、答えは変わらない。変わるのは、value mode で dirty にした後に type を submit に変えた input だけである:
    `<input name=s>` に `s.value="d"` → `s.type="submit"` (HTML §4.10.5 *The input element* の type の変更の手順の step 1 が
    `value` 属性を "d" にする。dirty value flag は立ったまま) → `s.value="x"` (default mode の setter は属性だけを書く) →
    `requestSubmit(s)` の entry は (s,"d") で、getter は "x"。base の既定の腕の comment (`submit.rs:459-467`) が同じ読みを
    書いている。`form.reset()` の後は (s,"x") (input の reset algorithm が value を `value` 属性に戻す。Q1-e)。`method=dialog`
    の result は optional value のまま "x" である。button の kind の `fcs.value` を送信が読むのはこれが初めてなので、書き手
    (init、reconciler の `"value"` の腕、IDL の反映) が `value` 属性の変更に追従することを cell で pin する
    (`fe1-submitter-value-source`)。
  - **datalist 祖先** (D5、`#11-form-entry-datalist-ancestor`、PM 1813)。step 5.1 の最初の条件。`fe1` は
    「field が datalist の祖先を持つか」を読む関数 `has_datalist_ancestor` (NEW: `(dom, entity) -> bool`) を
    `elidex-form-core` に 1 つ置き、`collect_entry_list` の step 5.1 がそれを読む。置き場を `elidex-form-core` にする
    のは、同じ事実を constraint validation の候補の判定が要るからである (HTML §4.10.8 *The datalist element*:
    datalist の祖先を持つ要素は barred from constraint validation。base の `is_constraint_validation_candidate` は
    この条件を持たない: 受け手は `#11-constraint-validation-candidate-coverage`、PM 1787、§1.6)。その slot が
    候補の判定を直す時に、同じ関数を読む。
    **climb の形** (R1.5、A2-3。R1.4 は「既存の `is_fieldset_disabled` に揃える」と書いていたが、その関数は深さの cap
    (`MAX_ANCESTOR_DEPTH`) で黙って打ち切り、shadow root をまたぎ、namespace を見ない: 同じ段落の「同じ tree の中だけ」と
    食い違っていた)。揃える先は `find_option_index_in_tree` (`elidex-form` `select/mod.rs:197`。climb は `:200-203`) の形で
    ある: 親を順にたどり、**shadow root で止まり** (同じ tree の中だけ)、**HTML namespace の `datalist`** だけを祖先と数える。
    cap で黙って打ち切らない。「HTML namespace の datalist か」の判定は、`list` 属性の解決が持つ
    `matches_datalist_with_id` (`elidex-form-core` `input.rs:762`) の中の tag + namespace の判定と同じ 1 つの関数にする
    (`is_html_datalist` (NEW: `(dom, entity) -> bool`)。`matches_datalist_with_id` はそれに id の照合を足すだけになる)。
    **見るのは field 自身の祖先だけ**: `list` 属性が datalist を指しているだけの input は除外しない (HTML §4.10.8 の `list` は
    提案の出所で、祖先の関係ではない)。**reset の列挙は刈らない**: `has_datalist_ancestor` を読むのは `collect_entry_list` の
    step 5.1 だけで、`form_owned_controls` (reset と共有する列挙、Q1-e) には条件を足さない。datalist の中の control も
    `form.reset()` で reset される (HTML §4.10.23 の reset step 2 は form owner が form である resettable element の全部)。
  **[仕様: §4.10.22.4 step 5、5.1、5.10。§4.10.8。§4.10.5.1.18 の optional value]** **[原則: One issue, one way]**
- **決定 Q1-j (R1.5、A2-2: submittable の category の判定は 1 つ)**: `FormControlKind` の `is_submittable`
  (`elidex-form-core` `lib.rs:208`) を、HTML §4.10.2 *Categories* の submittable elements (button、input、select、textarea、
  form-associated custom element) の**唯一の判定**にする。`fe1` が button の kind 3 つ (`SubmitButton`、`ResetButton`、
  `Button`) を true にする。base のこの関数は「entry の構築と constraint validation が共有する filter」で、button の kind を
  全部落とす (doc comment `:203-206` が `#11-constraint-validation-candidate-coverage` を引く)。読み手は production に
  2 つ: `collect_control_entry` (`submit.rs:383`) と `is_constraint_validation_candidate` (`validation/mod.rs:24`)。
  - `collect_entry_list` の step 3 は `is_submittable` を読む (category の判定)。step 5.1 の「button で submitter でない」は
    別の条件として `collect_entry_list` が持つ (§2 CONTENT × PRED)。R1.4 は「`collect_entry_list` が submittable を自分で
    判定し、`is_submittable` は候補の判定だけが読む」としていた: 1 つの category に定義が 2 つできる (A2-2)。
  - `is_constraint_validation_candidate` は、`is_submittable` の読みの次に **「button の kind は候補でない」を明示の条件として
    持つ** (slot ID `#11-constraint-validation-candidate-coverage` の comment 付き)。base が filter の中で暗黙に行っていた
    除外を、名前のある 1 行に出すだけで、**候補の判定の答えは `fe1` の前後で変わらない** (submit button を候補に戻すのは
    その slot。HTML §4.10.6 は「submit button でなければ barred」で、base も `fe1` の後も submit button を落としたまま)。
    その slot が直す時は、この 1 行を「submit button でない button」に狭めればよく、送信の側には触れない。
  - **button の kind ごとの根拠と pin** (R1.6)。明示の 1 行が落とすのは button の kind 3 つの全部である。`ResetButton` と
    `Button` は仕様でも候補でない: `<button>` なら HTML §4.10.6 の「submit button でなければ barred」、`<input>` なら
    Reset Button 状態 (HTML §4.10.5.1.20) と Button 状態 (§4.10.5.1.21) の「The element is barred from constraint
    validation」。`SubmitButton` は仕様では候補になり得る (Submit Button 状態 (§4.10.5.1.18) に barred の文は無い) が、base が
    落としていて、戻すのは slot である。この 1 行を「submit button だけ」に狭く書くと、reset / type=button の button が
    候補になり、`willValidate` が true になって custom validity が form の validity と `requestSubmit` を止める (仕様にも
    base にも無い誤り)。構造の検査では守れないので、`fe1` は挙動の pin を持つ (`fe1-button-kinds-not-candidates`)。
    `SubmitButton` は pin しない (期待値は slot のもの)。既存の unit `candidate_button_not_submittable`
    (`validation/tests.rs:744`) は、名前が `fe1` の後の事実 (button は submittable) と合わなくなるので、`fe1` の plan が
    改名する。
  - **reconciliation の Slice 1 との関係**: Slice 1 は同じ関数の disabled の読み 2 つ (`:27` の `state.disabled` と `:41` の
    `is_fieldset_disabled`) を述語に替える (Q1-g)。`fe1` が足すのは `:24` の次の 1 行で、別の行である。辺 Slice 1 → `fe1` が
    在るので、`fe1` は Slice 1 が替えた後の関数に足す。Slice 1 は `is_submittable` に触れない (Slice 1 の時点で step 5.1 の
    読み手は base の `collect_control_entry` で、button を落とす filter のまま)。`fe3` はこの関数をそのまま呼ぶ (Q4-f)。
  **[仕様: §4.10.2 の submittable elements、§4.10.6 の「submit button でなければ barred」、§4.10.5.1.20 / §4.10.5.1.21 の barred]**
  **[原則: One issue, one way (1 つの category に判定は 1 つ) / 設計優先 (新しい型を足さず既存の関数を仕様の定義に合わせる)]**
  **[測定: M49]**

### §1.2 Q2 — 再入 flag は form の entity 上の marker component

- **決定 Q2-a**: 「constructing entry list」と「firing submission events」(どちらも HTML §4.10.22.3 の dfn) は、
  form の entity 上の marker component `ConstructingEntryList` (NEW) / `FiringSubmissionEvents` (NEW) にする。
  定義は elidex-form。値は per-entity の真偽で `Send + Sync`、VM の `ObjectId` を持たない。したがって
  Side-store→component 判定ルールの本則に当たり、例外 (a) (per-VM identity handle) にも (b) (cross-cutting な
  資源) にも当たらない。VM の HostData の表にはしない。 **[原則: Side-store→component 判定ルール / ECS-native
  first]**
- **決定 Q2-b**: 書くのは elidex-form の 2 つの関数 (`construct_entry_list` と §1.4 の `submit_form` (NEW)) だけ
  (single writer)。読むのも同じ 2 つと、ctor の InvalidStateError の判定 (`construct_entry_list` の戻り値
  `None`)。`fe2` から `fe4a` の前まで、`ConstructingEntryList` を読むのは `construct_entry_list` だけである:
  requestSubmit の step 2 (§4.10.22.3) は driver の step なので `fe4a` で入り、その間 VM host は戻り値の `None`
  だけを見る (R1.2、J1。§5.1)。
  **可視性で閉じる** (R1.2、J21): 本 umbrella が足す 4 つの component (`ConstructingEntryList`、
  `FiringSubmissionEvents`、`LockedForReset`、Q4-c の `PlannedNavigation`) の型は elidex-form の外に公開しない
  (`pub(crate)`)。crate の外の code は型を名指せないので、`insert_one` / `remove_one` / `world()` の動的な borrow の
  どれでも読み書きできない。`#11-ecs-component-write-capability` の裁定 (PM 1407) の最終形を、新しい component では
  最初から満たす (検査は §5.3 の構造の cell、証明の形の受け手は §2 の外との交点)。
  **[原則: Concurrency by ownership and phases / One issue, one way]**
- **決定 Q2-c**: flag を立てた関数は、sink が error を返した時も含めて、すべての出口で下ろしてから戻る
  (§2 FLAG × EVENT)。listener の例外は dispatch の中で report されて戻らない (今の
  `dispatch_script_event` の契約)。戻るのは infrastructure の `VmError` だけで、それが flag を立てたまま抜けると
  その form は二度と送信できなくなる。 **[仕様: step 8、§4.10.22.3 step 5.4.1 / 5.7]**
- **決定 Q2-d**: marker は clone-policy の component 集合に入れない (`clone.rs` の冒頭の説明のとおり、cloner は
  その集合だけを写す)。listener の中で clone した form は flag なしで生まれる。despawn は component を自動で
  片づける。 **[原則: ECS-native first]**

R1.1 (PM 1751) で、3 つ目の再入 flag「locked for reset」を同じ形で足した (Q2-e から Q2-i。slice は `fe2r`、shell の
経路は `fe5`)。仕様は HTML §4.10.3 の `reset()` の method steps (1: form が locked for reset なら return / 2: locked
for reset を立てる / 3: form を reset する / 4: 下ろす) と、HTML §4.10.23 *Resetting a form* の reset (1: `reset` を
bubbles・cancelable で発火 / 2: 結果が true なら form owner が form である resettable element それぞれの reset
algorithm)。

- **決定 Q2-e (locked for reset も form の entity 上の marker)**: 「locked for reset」(HTML §4.10.3 の dfn) は、form の
  entity 上の marker component `LockedForReset` (NEW) にする。定義は elidex-form。判定は Q2-a と同じ: per-entity の
  真偽で `Send + Sync`、VM の `ObjectId` を持たないので本則に当たり、VM の HostData の表にはしない。
  **[原則: Side-store→component 判定ルール / ECS-native first / One issue, one way — 再入 flag の形を 3 つとも同じに
  する]**
- **決定 Q2-f (reset の関数は仕様と同じ 2 つ、marker の書き手は 1 つ)**: elidex-form に置く。
  - `run_form_reset` (NEW: `(sink, form)`) = HTML §4.10.23 の reset の step 1-2。sink の `fire_reset` (NEW、戻り値は
    cancel されなかったか) が `reset` を発火し、cancel されなければ既存の `reset_form` (resettable の reset
    algorithm を走らせる部分。列挙は `fe1` で `form_owned_controls` になる) を呼ぶ。marker は読まず、書かない。
  - `form_reset_method` (NEW: `(sink, form)`) = HTML §4.10.3 の `reset()` の method steps 1-4: marker があれば
    return / 立てる / `run_form_reset` / 下ろす。`LockedForReset` を書くのも読むのもこの 1 つの関数だけ
    (single writer)。
  - VM の `native_form_reset` は receiver の検査と `form_reset_method` の呼び出しだけになる。reset button の
    activation behavior (HTML §4.10.6 の step 3.2) は仕様で form owner を直接 reset し、locked for reset を見ない
    ので、その入口 (shell、`fe5`) は `run_form_reset` を呼ぶ。「flag は `reset()` の method だけのもの」という仕様の
    区別を、関数の区別で表す。
  - `fire_reset` は Q4-b の「engine が持つ object を作って script を走らせる効果」の method。VM の実装は、今の
    `native_form_reset` が呼んでいる `dispatch_simple_event` (`event_target_dispatch.rs`) の道を通す。`reset` の
    event を組み立てる新しい道は作らない。

  **[仕様: §4.10.3 reset() step 1-4、§4.10.23 reset step 1-2、§4.10.6 activation behavior step 3.2]**
  **[原則: Concurrency by ownership and phases / Layering mandate]**
- **決定 Q2-g (全ての出口で下ろす)**: Q2-c と同じ。`form_reset_method` は、`fire_reset` が error を返した時、
  `reset` が cancel された時、reset algorithm を走らせ終えた時のどの出口でも、marker を下ろしてから戻る。listener の
  例外は dispatch の中で report されて戻らない。marker が立ったまま抜けると、その form の `reset()` は二度と何も
  しなくなる。 **[仕様: reset() step 4]**
- **決定 Q2-h (clone しない)**: Q2-d と同じ。`LockedForReset` は clone-policy の component 集合に入れない。listener の
  中で clone した form は flag なしで生まれ、despawn は component を自動で片づける。 **[原則: ECS-native first]**
- **決定 Q2-i (3 つの marker は別の component で、互いに読まない)**: 仕様は 3 つの flag をそれぞれ自分の algorithm の
  step でだけ読む。`formdata` / `submit` の listener の中の `form.reset()` は走り、`reset` の listener の中の
  `new FormData(form)` / `requestSubmit()` は locked for reset では止まらない。1 つの enum や bitflags の component に
  まとめない: marker ごとに書き手の関数が 1 つ、という single writer が崩れる。 **[仕様: 3 つの dfn は独立]**
  **[原則: Concurrency by ownership and phases]**
- **shell の reset の経路 (`fe5`)**: base の `handle_form_reset` は祖先の form を探し、`DispatchEvent::new("reset", …)`
  を自分で組み立てて `reset_form` を呼ぶ。`fe5` で、`form_button_activation` の結果が `Reset { form }` の時に engine の
  入口 `HostDriver::reset_form` (NEW) を bracket の中で呼ぶ形に寄せ、shell の組み立てを削除する
  (`HostDriver::reset_form` は `run_form_reset` を呼ぶ)。`fe2r` から `fe5` の前まで shell の経路は base のまま: この間も
  shell の経路が flag を見ないことは仕様どおりで、残る差は `reset` の event を作る経路が 2 本あることだけである
  (送信の経路と同じく `fe5` が消す、§5.1)。 **[原則: One issue, one way]**

### §1.3 Q3 — step 7 で script が走ることの扱い

- **決定 Q3-a (相の分け方)**: `construct_entry_list` は 3 相。(1) step 1-2: flag を読んで立てる。(2) step 3-5:
  `collect_entry_list` (DOM を読むだけ)。(3) step 6-7 と 9: sink の 1 つの method `fire_formdata` (NEW)。step 8
  (flag を下ろす) は (3) が戻った後に関数が行う。step 8 と 9 の間に script は走らないので、順序の入れ替えは
  観測できない。 **[仕様: step 1-9]**
- **決定 Q3-b (発火の層)**: 「いつ発火するか」(順序) は elidex-form、「どう発火するか」(FormData object を作り、
  FormDataEvent を dispatch し、list を読み戻す) は engine 側の sink の実装。seam は `FormEventSink` (NEW) trait
  で、`FocusEventSink` (`elidex-dom-api` `focus/update_steps.rs:70`) と同じ形: engine-independent な正準の
  steps + 注入された dispatcher 1 つ。observer registry ではない。この形 (engine に依らない crate の steps が、VM が
  実装した sink を通して UA の event object を作り dispatch する) は `fe2` が最初の実装になり、canonical-focus の
  A2c (`#11-vm-host-synthetic-dom-event-dispatch`) が同じ道を要る。揃えるのは VM の中の dispatch の道で、sink の
  trait は steps ごとに別でよい (§2 の外との交点)。 **[原則: Layering mandate (host は marshalling
  と dispatch だけ) / ScriptSession as the sole Script↔ECS boundary (どの入口からも同じ操作) / 先例]**
- **決定 Q3-c (sink の実装は VM に 1 つ)**: `FormDataEvent.formData` は JS の FormData object で、listener の
  間で同じ object でなければならない。それを作れるのは VM だけなので、sink の実装は VM に 1 つ置く。shell は
  sink を実装しない。shell からの送信は engine の入口 1 つを呼ぶ (§1.4)。`DispatchEvent` の payload に
  Submit / FormData の variant を足す案は棄却: event object を作る経路が 2 本になり、`call_listener` ごとに
  FormData の identity を再構成する必要が出る (`EventPayload` に該当 variant は無い、§8 M10)。
  **[原則: One issue, one way]** **[測定: M10]**
- **決定 Q3-d (listener の変更の反映)**: `fire_formdata(form, entries)` は、(step 6) entries を持つ新しい
  FormData object を作って root し、(step 7) `formdata` を dispatch し、(step 9) dispatch の後の list の clone を
  返す。listener が `event.formData` に加えた append / set / delete は、この clone を通じて ctor の結果と送信内容に
  反映される。step 5 より後の DOM の変更 (listener が input の値を書き換える等) は反映されない: list は step 5 で
  作り終えている。 **[仕様: step 6 の「associated with entry list」、step 9 の「clone」]**
- **決定 Q3-e (identity)**:
  - `event.formData` は 1 回の構築につき 1 つの object で、全 listener が同じものを見る。
  - ctor の `this` は `event.formData` と**別の** object。`this` の list は step 9 の clone。ctor が戻った後に
    `event.formData` を変えても `this` は変わらない (逆も同じ)。
  - clone は浅い: entry の値が File object なら、`event.formData` と `this` は同じ File object を指す。
  - 戻り値の型は sink の associated type (`FormEventSink::EntryList` (NEW))。VM は自分の entry 型
    (`StringId` / Blob の `ObjectId`) をそのまま返すので、ctor は identity を失わない。送信経路は sink の
    `into_submission_entries` (NEW) で engine-independent な `Vec<FormDataEntry>` (File は name / type / bytes)
    に変換して driver に返す (serialize するのは driver、Q4-d)。
  **[仕様: step 6、9、XHR §4 ctor step 1.4]** **[原則: Side-store→component 判定ルールの対象外であることの確認 —
  `form_data_states` (`vm/mod.rs:2140`) の key は `ObjectId` で entity を参照しない]**
- **決定 Q3-f (書き込みの経路)**: 構築が ECS に書くのは marker 2 つだけで、属性でも tree でもないので
  MutationRecord を生まない。「溜めて後で当てる書き込み」は無い。dialog を閉じる枝 (§1.4) は既存の
  `close_the_dialog` (`elidex-dom-api` `dialog.rs:51`) を通り、`open` 属性の削除はその chokepoint から
  MutationObserver に渡る。 **[原則: ScriptSession as the sole Script↔ECS boundary]**

### §1.4 Q4 — 送信経路は 1 本にする: elidex-form の driver + VM の sink + navigation intent

base での 2 本の差 (brief §1 (c) を code で確かめ直した。sandbox の行は §8 M4):

| | shell `handle_form_submit` (`form_input.rs:132`) | VM `native_form_request_submit` (`html_form_proto.rs:508`) |
|---|---|---|
| 入口 | submit button の click (`event_handlers.rs:150`)、Enter (`:575`) | script |
| form の決め方 | `find_form_ancestor` (祖先だけ。`form` 属性を見ない) | receiver |
| submitter の検査 | なし (Enter では text control を submitter として渡す) | `is_submit_button` / `is_form_owner` |
| cannot navigate (§4.10.22.3 step 1、5.9、9) | なし | なし |
| constructing の flag (§4.10.22.3 step 2) | なし | なし |
| sandbox の forms flag (§4.10.22.3 step 4) | **あり** (`:135`、form を探す前) | **なし** (§8 M4: `forms_allowed` を呼ぶ production の読み手は shell のこの 1 か所) |
| firing の flag (§4.10.22.3 step 5.1-5.2) | なし | なし |
| interactive validation (§4.10.22.3 step 5.4) | なし | あり (`run_form_check_validity`、`:619`) |
| submit event (§4.10.22.3 step 5.6) | `DispatchEvent::new("submit")` (`:143`)。SubmitEvent でなく submitter も無い | `dispatch_submit_event` (SubmitEvent、submitter あり) |
| entry list (§4.10.22.3 step 7 → §4.10.22.4) | `build_form_submission` (submitter は末尾。disabled でも入る: D17) | `collect_form_data` (submitter なし: D3) |
| formdata event | **発火しない** | `dispatch_formdata_event` |
| method=dialog (§4.10.22.3 step 11) | あり (`close_the_dialog` + `close` を自分で dispatch) | なし |
| navigation (§4.10.22.3 step 12-26) | あり (`navigate_submission`、同期) | なし (`#11-form-navigation`) |
| `form.submit()` | — | 何もしない (`:468`) |

表に無い 3 つ目の入口が **script 由来の click** である。base には activation behavior の機構が無く
(`activation behavior` の production の一致は comment だけ、§8 M17)、submit の起点は shell の click の
handler の中の kind の分岐 (`event_handlers.rs:150`) 1 つなので、`button.dispatchEvent(new MouseEvent("click"))` は
送信に届かない。`HTMLElement.prototype.click` は VM に無い (§8 M17。`html_element_proto.rs` の comment が
`#11-vm-host-synthetic-dom-event-dispatch` 待ちと書く)。扱いは Q4-g。

- **決定 Q4-a**: 1 本にする。同じ algorithm の 2 つの実装のずれであり、D7 (PM 1739 で範囲内) を shell 側だけで
  直すと event object を作る経路が 2 本になる (Q3-c)。 **[仕様: §4.10.22.3 は 1 つ]** **[原則: One issue, one way]**
- **決定 Q4-b (どう 1 本にするか)**: elidex-form に driver `submit_form` (NEW: `(sink, form, submitter, SubmitOptions)`) を
  置き、§4.10.22.3 の step 1-26 と「plan to navigate」の step 3-5 を持たせる。**引数は、呼び出しで決まり algorithm の間に
  変わらないものだけ**である: form、submitter、`SubmitOptions` (NEW) の submitted-from-submit() と userInvolvement (仕様の
  algorithm の引数と同じ 4 つ)。途中で script が変えられる入力は引数にせず、driver がそれを名指す step で読む (Q4-d の表)。
  `FormEventSink` の method は次の 3 種類だけ (§4 の H2 の lens):
  - **engine が持つ object を作って script を走らせる効果**: `fire_invalid` (NEW)、`fire_submit` (NEW)、
    `fire_formdata`、`close_dialog` (NEW)、`queue_planned_navigation` (NEW、Q4-c)、reset の `fire_reset` (NEW、Q2-f、`fe2r`)。
  - **engine に束縛された状態の読み**: driver が step で読む入力のうち、base で document の entity の事実として読めず、engine が
    持っているもの。2 つ: `active_sandboxing_flags` (NEW、step 4、`fe4a`) と `document_url` (NEW、step 13-14、`fe4b`)。
    どちらも一時の口で、消す受け手が在る: 前者は IBP-sandbox の N5 (Q4-e、§7.2 H16)、後者は文書の URL の home が決まった時
    (Q4-d の 4、§7.2 H18)。method の doc comment に受け手の ID を書く。これ以外の「状態を読む」method は足さない。文書が
    fully active かは sink を通さない (Q4-h)。
  - **engine の値と engine-independent な値の変換 (marshalling)**: `into_submission_entries` (NEW、Q3-e) の 1 つだけ。
    sink の associated type `EntryList` (VM の entry 型) を `Vec<FormDataEntry>` に変える。script を走らせず、状態を
    読まない。これ以外の変換の method は足さない。

  入口はすべて driver を呼ぶ:

  | 入口 | 呼び方 |
  |---|---|
  | `form.requestSubmit(submitter?)` | host は引数の検査 (TypeError / NotFoundError、HTML §4.10.3 の method step 1) と marshalling だけ。その後 driver |
  | `form.submit()` | driver (submitted-from-submit() = true) |
  | submit button の activation (shell の pointer click) | shell の click の handler の 1 か所が `form_button_activation` (NEW、Q4-g) を呼び、結果が Submit なら engine の入口 `HostDriver::submit_form` (NEW) を bracket (`with_bound`) の中で呼ぶ。`deliver_history_step_events` と同じ「shell が決めて engine が発火する」形 |
  | implicit submission (Enter、shell) | `implicit_submission` (NEW、Q4-g) の結果に従う: default button があれば `click` をその button に発火し、cancel されなければ上の行と同じ 1 か所に入る。submit button が無く blocking field が 1 つ以下なら form 自身から driver |
  | script 由来の click | 本 umbrella の後も届かない。受け手は Q4-g |
  | `new FormData(form, submitter?)` | driver を通らない。`construct_entry_list` を直接呼ぶ (XHR §4) |

  `HostDriver::submit_form` / `HostDriver::reset_form` は `elidex-script-session` の trait の method なので、signature は
  elidex-form の型 (`SubmitOptions`、`ButtonActivation`) を名指さない: 引数は form と submitter の `Entity` で、
  `SubmitOptions` は VM の実装が中で組み立てる (依存は elidex-form → `elidex-script-session` の向きで、逆は循環になる。
  userInvolvement を trait にどう通すかは `fe5` の plan、§6 F8)。文書の URL は trait の引数にも driver の引数にも無い
  (driver が sink で読む、Q4-d の 4)。

  **[原則: Layering mandate / ScriptSession as the sole Script↔ECS boundary]** **[先例: `FocusEventSink`、
  `deliver_history_step_events`]**
- **決定 Q4-c (navigation: 口は 1 つ、予約は form ごとの component、走るのは文書ごとの task)**: architect r1 の
  R-1 と Step 3.5 の H6 への答え。機構の細部 (型の field) は `fe4b` の plan に残し、次の 4 点を
  umbrella が固定する (lens は §4 の H6)。
  1. **口は 1 つ。** engine が shell に navigation を渡す口は、既存の `NavigationState::pending_navigation` →
     `take_pending_navigation` (`vm/host/navigation.rs`、`elidex-script-session` `engine.rs`) だけである。form の送信 (navigate の step 21 に届くもの: 下) は
     `NavigationRequest` に form に依らない POST の body (bytes と content-type) を足して同じ口に載せる (Q4-d の 3。entry list と
     enctype は口に載せない: serialize は口に置く前に elidex-form で済んでいる)。form 専用の 2 本目の drain の口は作らない。理由: `location` / `history` / `window.open` と
     同じ drain の調停 (`DrainCoordinator` の suppress、traversal との前後) を 1 か所で受けるためで、2 本目の口は
     drain の順を shell の実装に委ねる。
     既存の口の意味 (1 枠で後勝ち) は**変えない**。仕様の navigate は step 21 で navigable の ongoing navigation を
     新しい navigation の id に置き換え、前の navigation を abort する (HTML §7.4.2.2 *Beginning navigation*)。
     同じ navigable 宛ての「後に始めた navigation が勝つ」を 1 枠の後勝ちが表すのは、**step 21 に届く navigation の間だけ**で
     ある (R1.9)。same-document の fragment navigation は step 16 で fragment への navigate を行って return する (step 21 より
     前。文書の URL と session history の entry は navigate to a fragment の step 13-14 で同期に変わる、HTML §7.4.2.3.3)。
     ongoing navigation にならず、進行中の navigation を置き換えもしない。
     **だから、口に入るのは navigate の step 21 に届く navigation だけである** (R1.10、PM 1879。architect の裁定 r1
     `handoff/architect/rulings/2026-12-19-fragment-navigation-decided-at-the-engine-navigate-entry.md` の不変条件 1)。
     これを起点の一覧でなく構造で保つ: 口に書くのは engine の navigate の入口 1 つで、その入口が step 16 の 4 条件
     (documentResource が null、response が null、URL が fragment を除いて active な session history entry の URL に等しい、
     fragment が non-null) を口に書く前に評価し、当たれば呼び出しの中で fragment navigation を適用して、口に何も入れない。
     step 16 は navigate の step で、呼び出し元を選ばない。form の GET は documentResource が null で (plan to navigate の
     task の step 2 は postResource を渡し、Mutate action URL は postResource なしで plan する)、Mutate action URL は query だけを
     置き換えて fragment を残すので、form の GET も step 16 に当たり得る (下の 3、cell `fe4b-form-get-fragment-navigation`)。
     base の VM は fragment navigation も口に置くだけで (`location.rs:120` の `set_location`。口に書く `enqueue_navigation` の
     production の呼び出しは 3 か所: `location.rs:121`、`:268`、`window_dialogs.rs:236`)、step 16 を決めるのは drain の時の
     shell である (`content/navigation.rs:77-85`、`app/navigation.rs:59`。§8 M61)。そのまま `fe4b` が form の task を口に
     届かせると、後から口に載る intent が先の intent を上書きする: script の fragment の intent を form の intent が消し、
     fragment navigation になる form の GET が、先に始まった cross-document の navigation を消す (仕様ではどちらも残る)。
     `fe4b` が作る後退なので、入口を `fe4b` の前提の辺にする (§5.1 の辺 (b)、PM 1871、PM 1879)。
     **分担**:
     - **前提の program が供給するもの** (`#11-script-fragment-navigation-synchronous-url` の単位。自分の umbrella を持つ別の
       program で、本 umbrella の slice ではない。不変条件 5 つの定義と lens は裁定が正で、ここに写さない): engine の navigate の
       入口と、その中の step 16 の判定と適用。本 umbrella が依るのは次の 4 つである。(i) 口に書くのはその入口だけで、入るのは
       step 21 に届く navigation だけ (不変条件 1)。(ii) script と送信の driver が読める全ての時点で、engine の文書の URL は
       active な session history entry の URL に等しい (不変条件 2。Q4-d の 4 の step 13 の読みが依る)。(iii) 入口が適用した
       fragment navigation は、`pushState` / `replaceState` と同じ順序つきの 1 本の道で shell の session history に届く
       (不変条件 3。cell が entry を観測する所はこの道の設計に従う)。(iv) step 16 の定義は 1 つで、その program の該当の slice の
       後、shell は口から drain した要求について step 16 を決め直さない (不変条件 4。Q4-d の 5)。
     - **`fe4b` が行うもの** (不変条件 5): form の task の本体がその入口を呼ぶこと (下の 3)、入口に渡す documentResource (予約の
       POST の body。GET は null)、口の型に POST の body を足すこと、form の cell (§5.3)。`fe4b` は step 16 の判定も、fragment
       navigation の適用も、shell の側の判定も書かない。
     本 umbrella の form の navigation は form の文書自身の navigable 宛てだけ (target の選択は `#11-form-navigation` に
     残す、Q4-d) なので、`location` / `history` の側の振る舞いを本 umbrella は変えず、その側の cell を持つ slice は要らない
     (入口を通ることでその側が変わる分は、前提の program のもの)。別の navigable 宛て (step 18-23) が入る時に 1 枠では
     足りなくなること (navigable ごとの枠が要る) は、`#11-form-navigation` の本文に書く (§7.4)。
  2. **順序の不変条件。** engine は、仕様が navigation を**始める**順で、step 21 に届く navigation の intent を口に置く。
     `location.assign` などは呼び出しの時点で始まる (同期)。form の navigation は「plan to navigate」が queue した task が
     走った時に始まる (下の 3)。したがって同じ script の中では、呼び出しの順に依らず form の navigation が後に始まる。
     **どちらも navigate の step 21 に届く (cross-document の) 時**、口に残るのは form の intent である (R1.9a)。
     step 16 に当たる側は口を争わない (上の 1。R1.10): fragment への `location.assign` は呼び出しの中で適用されて口に入らず、
     form の intent が口に残る。form の GET が fragment navigation になる時は、task の中で適用されて口に入らず、先に始まった
     cross-document の `location.assign` の intent が口に残る (cell `fe4b-location-assign-then-form-fragment`)。
     task の間の順は queue の FIFO。
  3. **予約と寿命。** 仕様の「planned navigation」は form ごとの状態 (null か task、§4.10.22.3) で、plan to navigate
     の step 3 が前の予約を queue から外し、step 4 が element task を queue し、step 5 が予約を置く。
     - 予約の置き場所は form の entity 上の component `PlannedNavigation` (NEW、定義は elidex-form)。値は送信の
       resource (driver が step 12-26 で解析と serialize を済ませた値: Q4-d の 2) と予約の token で、`Send + Sync`、VM の `ObjectId` を持たない。Side-store→component 判定ルールの
       本則に当たる。VM の HostData の 1 枠や `HashMap<form, intent>` にはしない (別の form の予約を落とす /
       ルールが名指す罠)。書くのは elidex-form の 2 つの操作だけ: driver の plan の段 (step 26 の枝の末尾。前の予約を
       上書き = plan to navigate の step 3 と 5。step 15 で return した送信はここに届かない) と、task の本体の最初の段 `take_planned_navigation` (NEW: token が合えば component を外して resource を返す
       = step 4.1)。
     - task は VM の既存の task queue `pending_tasks` の variant 1 つ (`PendingTask::FormNavigation` (NEW)、持つのは
       form の entity と token)。sink の `queue_planned_navigation` がこれを積む。task が走ると
       `take_planned_navigation` を呼び (step 4.1)、resource が返れば、**engine の navigate の入口** (上の 1) を、予約の URL と
       documentResource (POST の body。GET は null) で呼ぶ (step 4.2 の navigate の開始。R1.10、PM 1879)。step 16 を決めるのは
       入口である: GET が fragment navigation に当たれば、入口がその中で適用し、口に何も入らない。当たらなければ入口が intent を
       口に置く。POST は documentResource が null でないので、URL が文書の URL と fragment だけ違っても当たらない。どちらの
       枝でも予約は消費されている (component を外すのは入口を呼ぶ前)。task の本体は予約の値をそのまま渡し、何も読み直さず、
       URL の式も step 16 の判定も持たない (Q4-d の 2。文書の URL と比べるのは入口で、navigate 自身の入力である)。
       token が合わない / component が無い task は何もしない — 仕様の「queue から外す」と観測できる結果が同じで、
       queue の途中を書き換える操作を要らない。
     - **token は process の中で一意な、単調に増える値** (R1.7、G4)。出所は elidex-form の static な atomic counter で、
       plan の段が 1 つ取って component と task の両方に入れる。理由: World の側の値 (`EcsDom` が持つ counter、
       generation つきの `Entity`) は World ごとに同じ初期値から始まり、`Vm::unbind` (`vm/lifecycle.rs:15`) は
       `pending_tasks` を捨てない。World A で積んだ task が、rebind の後に World B の同じ index・generation・counter の値を
       持つ form の予約を取り得る (R1.6 の「World の側に置く」はこれを防がなかった)。VM ごとの counter も、別の VM が同じ
       World に書いた値と衝突し得る。process で一意なら、どの World のどの form の予約とも偶然には一致しない。値は
       比べるためだけのもので、順序や個数の意味を持たせない (cell は値を pin しない)。B1 (agent-scoped な World: VM と
       World が 1 対 1 になり、別の World への rebind が無くなる) の後は、process で一意である必要は無くなる。その時に
       出所を替えるかは B1 の実装の時の判断で、本 umbrella は義務を置かない (欠陥を先送りしていない)。
     - **寿命** (R1.2 で事実に直した、J3): 予約の component が despawn で片づくのは、**form の entity が消える
       場合だけ**である。文書の破棄はそれと別で、base の `Vm::teardown_document` (`vm/lifecycle.rs`) は entity を
       despawn せず、`pending_tasks` も捨てない (X35 umbrella の F7)。X35 の PR-2 の前は、文書の破棄は shell が
       pipeline (`EcsDom` と VM) を丸ごと置き換えることで起き、古い VM の queue は回らないので task は走らない。
       PR-2 の後は、「破棄でその document の task をすべて捨てる」処理がこの variant も捨てる (HTML §7.5.10 の
       destroy a document の step 5)。仕様では、文書が fully active でない task は runnable でなく (HTML §8.1.7.1)、
       捨てられずに保留される。保留された task が後で走る場合 (文書が fully active に戻る) は、文書ごとに pipeline が
       1 つで、破棄した pipeline を戻す道が無い今の model では起きない見込みで、`fe4b` の plan が確かめる (§6 F11 の
       (c))。別の World の entity と取り違えないことは、上の token の出所 (process で一意) が守る。
     - **adopt** (R1.2、J17): 予約のある form が別の文書に adopt されても、予約は entity と一緒に動き、task は積んだ
       VM の queue に残る。task の本体は走る時の form を読む (仕様の task の step 2 は「form の node document を
       使って navigate」で、node document を task が走る時に読む)。本 umbrella の navigation は文書自身の navigable
       宛てだけなので、source の文書が変わったことで宛先は変わらない。別の navigable 宛てが入る時の扱いは
       `#11-form-navigation` (Q4-d)。
  4. **X36 の slice 2 / X35 の PR-2 と同じ答え。** form の navigation の予約は「文書ごとの task」であり、task とは
     別の種類の intent ではない。X36 の slice 2 は visibility を `pending_tasks` の variant 1 つにし、2 本目の queue を
     作らない。X35 の PR-2 は task source ごとの queue を作らず、破棄で document の task を 1 つの処理で捨てる。
     本 umbrella も variant 1 つ・queue は増やさない・破棄は PR-2 の 1 つの処理、で揃える。engine → shell の intent は
     その task が走った結果として出るもので、3 つ目の持ち方ではない。順序の辺は置かない: この task は script の turn の
     中で積まれ、その turn の終わりの既存の drain (`drain_tasks`、`eval` でない turn は
     `settle_tasks_and_reactions`) で走るので、PR-2 の「loop を起こす合図」も、X36 の slice 2 の「owner に実行を
     渡す handoff」も要らない (task の本体は VM の中で完結する: 予約を外して engine の navigate の入口を呼ぶだけ)。PR-2 が先に着地
     すれば破棄の処理はこの variant を自動で含み、`fe4b` が先なら PR-2 は何も足さずに含む。

  engine は自分で navigate できないという既存の契約 (`elidex-script-session` `navigation.rs` の冒頭。pipeline を取り替える
  navigation の契約で、same-document の更新を engine が同期に行う形は `pushState` / `replaceState` が既に持つ: 裁定の lens) と、仕様の
  「plan to navigate = element task を queue する」の両方に合う。この結果、`requestSubmit` と `submit()` も
  navigation に届く。 **[仕様: §4.10.22.3 の plan to navigate step 3-5、§8.1.7.2 queue an element task、§7.4.2.2
  navigate step 16 / 21、§7.4.2.3.3 navigate to a fragment]** **[原則: Side-store→component 判定ルール / One issue, one way — 入口ごとに tail を止める分岐も、
  2 本目の口も作らない]** **[契約: architect r1 R-1、`dependency-order.md` X35 / X36、PM 1879 (architect の裁定 r1、2026-12-19)]**
- **決定 Q4-d (step 12-26 の入力は、driver がそれを名指す step で読む。shell の tail は navigate するだけ)**: 仕様の algorithm
  (§4.10.22.3) の step と入力を並べ、どこで読むかを先に決める。設計はこの表の帰結である。algorithm の中で script を走らせる
  step は 5.4 (`invalid`)、5.6 (`submit`)、7 (`formdata`) の 3 つで、step 9 より後には無い (step 11.6 の close は return する枝)。

  | step | 入力 | driver が読む所 | その step の前に script が変えられるか |
  |---|---|---|---|
  | 呼び出し | form、submitter、submitted from submit()、userInvolvement | 引数 (Q4-b) | 変えられない (仕様も呼び出しの時の値を使い続ける) |
  | 1 | form が connected か、form の node document が fully active か | `cannot_navigate` が DOM を読む (Q4-h) | script はまだ走っていない (step 5.4 まで同じ) |
  | 2 | constructing entry list | marker (Q2) | 同上 |
  | 3 | form の node document (form document) | DOM。entity を局所の値に持ち、step 4 と 13 が使う (仕様も読み直さない) | 同上 |
  | 4 | form document の active sandboxing flag set | sink の `active_sandboxing_flags` (Q4-e) | 同上 |
  | 5.1-5.3 | firing submission events、form の submittable element | marker (Q2)。5.3 の読みは無い (§7.2 H5) | 同上 |
  | 5.4 | submitter の no-validate state、validation の候補 | DOM、この step (Q4-f)。`invalid` を発火する | 同上。この step から script が走る |
  | 5.6 | submitter | 引数。`submit` を発火する | 引数は変わらない |
  | 5.9、9 | step 1 と同じ | `cannot_navigate` を呼び直す | 変えられる (5.4 / 5.6 / 7 の listener)。だから読み直す |
  | 6 | form の `accept-charset`、form document の encoding | 読みは無い: UTF-8 に固定 (`#11-form-navigation`、Q1-f) | 変えられる。読みが入る時はこの step で読む |
  | 7 | form の control と submitter の状態 (§4.10.22.4)。`formdata` を発火する | `construct_entry_list` がこの step の中で DOM を読む (Q1、Q3)。結果の entry list は局所の値 | 変えられる (5.4 / 5.6) |
  | 10 | submitter の method (`formmethod` / `method` の state) | DOM、この step | 変えられる (5.4 / 5.6 / 7。step 17 まで同じ) |
  | 11 | 祖先の dialog、submitter の selected coordinate / optional value | DOM、この step | 同上 |
  | 12 | submitter の action (`formaction` / `action` の値) | DOM、この step | 同上 |
  | 13 | form document の URL | **sink の `document_url`、この step** (下の 4) | 同上。`history.pushState` / `replaceState` が同期に書く (HTML §7.4.4 の URL and history update steps の step 9)。fragment navigation も仕様では同期に書く (navigate to a fragment の step 13)。base の VM は口に置くだけなので、`fe4b` の前提の辺 (b) が要る (engine の navigate の入口が呼び出しの中で適用する: Q4-c の 1、下の 4) |
  | 14 | submitter の node document の document base URL と character encoding | base は step 13 の読みの値。`<base>`、encoding、submitter が別の文書に在る場合は `#11-document-base-url` (下の 4) | 同上 |
  | 15-16 | parsed action | 局所の値 | — |
  | 17 | submitter の enctype (`formenctype` / `enctype` の state) | DOM、この step | 同上 |
  | 18-25 | `formtarget`、target、`rel`、navigable、form document が completely loaded か | 読みは無い: 宛先は form document の navigable に固定 (`#11-form-navigation`) | 変えられる。読みが入る時はその step で読む |
  | 26 | scheme、method、enctype、entry list、encoding | 前の step の局所の値 | 変えられない (step 9 の後に script は走らない) |
  | plan 1-5 | form の `rel` の noreferrer、form の planned navigation | 1-2 の読みは無い (`#11-form-navigation`)。3-5 は component `PlannedNavigation` (Q4-c の 3) | 変えられる (form の planned navigation。step 5.4 / 5.6 の listener の中の入れ子の `form.submit()` が予約を置く。step 7 の listener の中では step 2 で戻る)。だから plan の段はその時点の component を読み、step 3 が置き換える |
  | task (4.1-4.2) | planned navigation、url、postResource、form の node document | `take_planned_navigation` が返す予約の値。form は task が走る時に読む (Q4-c の 3 の adopt)。ほかは読み直さない | task の前に script は走るが、url と postResource は plan の時の値である (仕様の変数)。navigate 自身の入力のうち、step 16 のもの (active な session history entry の URL = engine の文書の URL、documentResource) は、engine の navigate の入口が task の走る時に読む (Q4-c の 1 / 3、R1.10)。ongoing navigation は shell が drain の時に読む |

  表から出る規則:
  - **引数は、呼び出しで決まり変わらないものだけ** (Q4-b)。
  - **それ以外の入力は、driver がそれを名指す step で読む。** 出所は DOM か sink の状態の読み (Q4-b)。入口 (host、shell) は
    入力を前もって読んで渡さない: 渡した値は step 5.4 / 5.6 / 7 の listener より前の写しになり、step の時点を決める場所が
    入口ごとに増える (Q4-a の「algorithm は 1 つ」に反する)。
  - **step の結果は driver の局所の値で、後の step は読み直さない。** plan の後に読むものは無く、予約は値を運ぶ (下の 2)。
  - step 10-26 の間に script は走らないので、この範囲の読みはどれも同じ状態を見る。step 12-17 と 26 を純関数にして文書の URL を
    値で渡してよいのは、読みと使う step がこの範囲に収まる時だけである (driver の中と、下の 5 の旧経路)。

  1. **serialize するのは elidex-form の driver** (step 26 の枝。plan の段の前)。form の送信の経路が呼ぶ urlencoded の serializer は
     `encode_form_urlencoded` (`submit.rs:49`) の 1 つで、base で既に elidex-form に在る。shell の tail に在るのは、それを呼ぶ
     2 か所 (`form_input.rs` の `build_submission_url` の `:226`、`execute_submission` の `:267`) と周りの step で、`fe4b` が
     これらを elidex-form に移す。**serializer の中身は変えず、移すだけ**で、送信の経路に 2 つ目を作らない (周りの step のうち
     仕様と違う 4 か所は直す: 下の 4)。
     - **engine の全体では urlencoded の serializer は 2 つ在る。** もう 1 つは VM host の `serialize_pairs`
       (`url_search_params.rs:725-731`。URL §5.2 の実装を呼ぶ)。multipart/form-data の encoder も VM host に 1 つ在る
       (`multipart.rs:56`)。本 umbrella はどちらにも触れず、3 つ目も作らない。一本化の受け手 (PM 1842 (5)): urlencoded は
       `#11-form-urlencoded-crlf` の単位、multipart は `#11-form-navigation` の facet (下の 6)。
     - **改行の正規化 (HTML §4.10.22.6 の step 2.1 / 2.3) は入れない。** `fe1` は `encode_form_urlencoded` の入力を `EntryValue` に
       替えて step 2.2 (File → name) を入れるだけである。理由: (i) 「移すだけ」は既存の serializer の test を書き換えずに緑の
       まま保つことで確かめる (`fe4b-no-serialize-in-shell`) ので、出力を変える直しを同じ区間に入れない (PM 1836 の末尾の文)。
       (ii) 正規化を入れる単位は手書きの percent-encode を URL §5.2 の実装に替える単位でもあり、今の式に足すと捨てる式に足す
       ことになる。受け手、Trigger、Re-eval、ID の comment は §1.6 の `#11-form-urlencoded-crlf` の行。
  2. **予約が運ぶのは、解析と serialize が済んだ resource。** `PlannedNavigation` (Q4-c の 3) の値は、絶対 URL (step 14 の parsed
     action。GET は query を差し替えた後)、POST の時の body の bytes と mimeType、token である。action の文字列、method、
     enctype、entry list、文書の URL は運ばない: task の本体は何も解き直さない。File の entry は §4.10.22.6 の step 2.2 で name に
     なるので、urlencoded の resource は Blob の bytes を持たない (§3.1)。
  3. **engine → shell の口の型は form を知らない。** `NavigationRequest` (`elidex-script-session` `navigation.rs:51`) に、
     form に依らない POST の body (bytes と content-type。型と field の名は `fe4b` の plan) を足す。`elidex-script-session` は
     elidex-form の型を名指さない (依存は elidex-form → `elidex-script-session` の向きで、逆は循環)。`location.*` の request は
     body なしのままで、struct literal で書いている base の 3 か所 (§5.1) が「body なし」を書く形に変わる (辺 (b) の後は、口に書くのは
     engine の navigate の入口の 1 か所である。その時の形は `fe4b` の plan が main で読む: §6 F19 の (e))。
  4. **step 12-17 と 26 は driver の step で、plan の段の前に、仕様の順で走る。** step 15 の return は「plan to navigate」より
     前なので、解析に失敗した送信は `PlannedNavigation` に何も書かず、前の予約とその task が残る (cell
     `fe4b-action-parse-failure-keeps-previous-plan`)。
     - **step 12 (action)**: submitter が submit button で `formaction` 属性を**持てば**その値 (空でも)。無ければ form の
       `action`、それも無ければ空文字列 (HTML §4.10.19.6)。base の `build_form_submission` は空の `formaction` を捨てて form の
       `action` に落ちる (`submit.rs:197-199`)。`fe4b` が直す (PM 1842 (6))。
     - **step 13-14 (文書の URL)**: driver は step 13 で sink の `document_url` (NEW) を呼び、その値を step 13 (action が空なら
       これが action) と step 14 (解析の base) に使う。2 つの step の間に script は走らないので、step ごとに呼ぶのと結果は同じで
       ある。VM の実装は `NavigationState` の `current_url` (`vm/host/navigation.rs:106`) を返す。`history.pushState` が同期に
       書く値 (`history.rs:239`) なので、`submit` / `formdata` の listener が `pushState` で文書の URL を変えた送信は、変えた後の
       URL で解かれる (cell `fe4b-document-url-read-at-step-13`)。値が指す文書は bound な文書である: step 9 を通った form の文書は
       fully active で、今の model で fully active なのは bound な文書だけ (Q4-h)。
     - **その値が form document の URL であるための前提 2 つ** (R1.9、PM 1871。R1.10、PM 1879。§5.1 の辺 (a) (b)): base の
       `current_url` は、次の 2 つの場合に文書の URL と違う (§8 M60)。(a) redirect した load の後: 文書を組み立てる所は load された
       文書の URL を書く (`pipeline.rs:243`) が、cross-document の commit の 2 か所 (`content/navigation.rs:354`、
       `app/navigation.rs:348`) が、その後に要求した URL で上書きする。(b) same-document の fragment navigation の後: 仕様は同期に
       文書の URL を変える (navigate to a fragment の step 13) が、VM は口に置くだけで、`current_url` は shell の drain まで
       変わらない。`fe4b` はどちらも直さず、2 つの辺の着地の後に着地する: (a) は redirect の PR、(b) は
       `#11-script-fragment-navigation-synchronous-url` の program の該当の slice (engine の navigate の入口、Q4-c の 1)。
       その後で成り立つ条件は 1 つである (裁定の不変条件 2): **script と送信の driver が読める全ての時点で、engine の文書の URL は
       active な session history entry の URL に等しい。** 書き手は 3 種類で、cross-document の commit (load された文書の URL)、
       `pushState` / `replaceState` (既存)、fragment navigation (入口) である。commit の後に値を変えるのは、script 自身の
       same-document の更新だけである。shell の写し (`pipeline.url`、shell の session history の entry) は、engine が同期に適用した
       更新を drain まで受けないので、この条件を shell の写しとの一致では言わない (R1.10、E-2)。sink の読みという設計は変わらない:
       直るのは `document_url` が返す値の書き手の側である。
     - **sink の読みにする理由と、消す受け手**: 文書の URL は、base で document の entity の事実として読めない (`document.URL` の
       handler は固定値を返す stub、§8 M51。どの Document にも URL を持たせていないことは `#11-document-base-url` の台帳の行が
       欠陥として持つ)。その home (document の entity の component か、B1 まで per-VM か) は **`#11-document-base-url` の plan が
       決める** (台帳 `:658`、`:665`、PM 339。「`current_url` は B1 まで per-VM」の裁定は 2026-06-11 のもので、2026-09-28 の (iv) は
       その再述)。本 umbrella は component も ECS の側の写しも足さない: home の決定を先取りし、書き手を 2 か所にする。
       `document_url` は一時の口で、home が決まった時に driver の読みをその home の読みに替え、method を trait から削る。受け手は
       `#11-document-base-url` (答えが B1 なら B1 の plan の §5 req 5)。method の doc comment にこの ID を書く (§7.2 H18、§7.4)。
       欠陥の先送りではない: 読みの時点と値は `fe4b` で仕様どおりになり、残るのは置き場の差し替えである。
     - **step 14 の base と encoding** (PM 1847): 仕様の step 14 は encoding-parse (HTML §2.4.2) で、base は submitter の node
       document の document base URL (HTML §2.4.3)、encoding はその文書の character encoding である。driver は文書の URL を base に
       して解析し、`<base>` を読まない (base の tail の `form_input.rs:225` と同じ)。bound な文書の `DocumentBaseUrl` を base に
       すると相対の action の送信が黙って消え、elidex-form の中で導けば document base URL の 2 つ目の導出になる (理由の全文は
       §7.2 H18)。受け手は **`#11-document-base-url`** で、`fe4b` は解析の位置にその ID の comment を書く。submitter が listener の
       中で別の文書に移された場合 (submitter の node document が form document と違う) も同じ値を使う: 文書ごとの URL と base
       URL が無いという同じ gap である。encoding は、base では文書がすべて UTF-8 (`document_props.rs:119`) なので今は一致する。
     - **step 16**: scheme で step 26 の表の行を選ぶ。http / https の行を実装する。表に在る他の行 (ftp、javascript、data、
       mailto) は `#11-form-navigation` に残り、driver はその腕に base の tail と同じ扱い (http(s) の行と同じ式。blocked な
       scheme は shell の `resolve_nav_url` が落とす: 下の 5) を slot ID の comment 付きで運ぶ。表に無い scheme (`file` など) は、
       仕様が「似た scheme に準じる」としているので http(s) の行に準じる。
     - **step 17 (enctype)**: submitter が submit button で `formenctype` 属性を持てばその state、無ければ form の `enctype` の
       state (同 §4.10.19.6)。state に正規化する: keyword の照合は ASCII case-insensitive、`enctype` の missing / invalid value
       default と `formenctype` の invalid value default はどれも urlencoded。base は form の `enctype` の生の文字列を読み
       (`submit.rs:118-122`)、submitter を見ない。`fe4b` が直す (PM 1842 (6))。multipart と text/plain の encoder は無いまま
       (下の 6) なので送る body は変わらず、代替の分岐に入る条件が仕様の state になる。
     - **step 18-25** は `#11-form-navigation` (本 umbrella の宛先は form の文書自身の navigable、Q4-c の 1)。
     - **step 26 の枝**: GET は parsed action の query を serialize の結果に**置き換える**。entry list が空なら query は空文字列で、
       URL は `?` で終わる (Mutate action URL の「Set parsed action's query component to query」)。fragment は残る。POST は
       parsed action をそのまま使う (Submit as entity body に fragment を落とす step は無い)。base の `build_submission_url` は
       空の時に `set_query(None)` を (`form_input.rs:231-235`)、POST の時に `set_fragment(None)` を呼ぶ (`:239-240`)。どちらの
       式も `fe4b` が移す時に落とす。
  5. **shell の tail は navigate するだけ。口を drain する所は 2 つ在り、どちらも POST の resource を運ぶ。**
     - **thread-mode**: `content/drain_host.rs` の `handle_navigation` (`:278-297`)。`resolve_nav_url` を通し、
       `handle_navigate(.., None)` を呼ぶ (`:296`)。`handle_navigate` (`content/navigation.rs:50`) は base で既に
       `Option<Request>` を受ける。`fe4b`: intent が body を持てば POST の request を作って渡す。suppress の時に request を
       捨てる扱い (`:281-283`) は form の intent にも同じに掛かる (口が 1 つなので、form 用の分岐は足さない)。
     - **app-mode**: `app/drain_host/host.rs` の `handle_navigation` (`:209-228`)。suppress なら `deferred_navigation`
       (`app/mod.rs:280`。型は `Option<(Url, NavigationType)>`) に置き、そうでなければ `navigate` (`app/navigation.rs:40`) を
       呼ぶ。`navigate` は GET だけで (`:47` の comment)、`reinstate_deferred_navigation` (`app/drain_host/mod.rs:490`、
       `:537-538`) も URL と種類だけで navigate し直す。**そのままだと、`fe4b` の後の app-mode の POST の送信は body を黙って
       落とす** (`fe4b` が作る新しい道)。`fe4b` が直す 2 点: (i) `navigate` と `load_url_into_pipeline` が POST の request を受けて
       loader に渡す (今は `load_document` に `None` を渡している、`app/navigation.rs:294`。`load_document` は
       `Option<Request>` を受ける、`elidex-navigation` `loader.rs:190-194`)。(ii) `deferred_navigation` は解決した request の
       全部を持ち、reinstate は body ごと navigate する (§6 F20)。
     - **navigate の step 16 の「documentResource is null」を、`fe4b` は shell の判定に足さない** (R1.10、PM 1879。R1.7 の
       (iii) 「app-mode の `navigate` の same-document の判定に条件を入れる」は取り下げた)。辺 (b) の slice の後、shell は口から
       drain した要求について step 16 を決め直さない (裁定の不変条件 4)。base で drain した要求が通る 2 つの枝 (thread-mode の
       `handle_navigate` の `content/navigation.rs:77-85`、app-mode の `navigate` の `app/navigation.rs:59`) のうち、drain の分は
       その slice が消す。**条件が在る所は step 16 の 1 つの定義の中で、drain した要求についてそれを評価するのは engine の
       navigate の入口である** (Q4-c の 1)。`fe4b` が行うのは、入口に予約の POST の body を documentResource として渡すこと
       (Q4-c の 3) だけで、POST は、文書の URL と fragment だけが違う URL でも step 16 に当たらず、口に入り、load される (cell
       `fe4b-post-fragment-not-same-document`)。shell が起点の navigation (下の旧経路の同期の `handle_navigate` を含む) は、
       今のとおり shell の navigate が始める時に、同じ定義で決める。slice の着地の後の main に drain の枝が残っていないことは
       `fe4b` の plan が確かめる (§6 F19 の (e))。
     - **口が drain されない文書**: drain するのは上の 2 か所で、どちらも top-level の pipeline の runtime である。in-process の
       iframe の文書の VM の口は drain されない (`content/iframe/` に `take_pending_navigation` の呼び出しが無い、§8 M57)。
       その文書の `location.assign` が base で届かないのと同じく、`fe4b` の後の form の intent も届かない。受け手は
       `#11-browsing-context-model-window-open-postmessage` (§1.6、§7.2 H19)。
     - **旧経路** (`fe4b` から `fe5` の間): `navigate_submission`、`build_submission_url`、`execute_submission` の式は `fe4b` で
       elidex-form に移り、shell に残らない。shell の `handle_form_submit` は、`submit` の dispatch → `collect_entry_list` →
       `build_form_submission` → 移した step 12-17 と 26 の純関数 → `resolve_nav_url` → 同期の `handle_navigate` になり、
       step 12-26 の式はどの時点でも 1 つである。旧経路の読みも表の規則に従う: 文書の URL は、純関数を
       呼ぶ直前 (旧経路で最後に script が走る `submit` の dispatch の後) に engine の `current_url()` (`elidex-script-session`
       `engine.rs:375`。sink の `document_url` と同じ VM の状態で、常に値が在る) を読んで渡す。shell の写し `pipeline.url` は
       読まない: listener の `pushState` は次の drain まで届かず、URL を持たない pipeline (`pipeline.rs:623`、`:708`) では
       `None` である。base では、redirect した load の後に正しいのは写しの側である (`pipeline.url` は load された文書の URL、
       engine の URL は要求した URL: 上の 4 の (a))。辺 (a) の無いまま読みを替えると、action が空か相対の click の送信が
       redirect の前の URL で解かれる (`fe4b` が作る後退)。辺 (a) の後は、engine の URL は commit の時に load された文書の URL で、
       その後に変えるのは script 自身の same-document の更新だけである (上の 4 の条件。listener の変更を含むのは engine の側だけ)。
       「2 つの値が commit のたびに同じ」とは言わない (R1.10、E-2): base の thread-mode の commit は、最初の script を走らせた後
       (`content/navigation.rs:300`) に engine の URL を要求した URL で上書きし (`:354`)、その後で iframe を scan する (`:364`) ので、
       最初の script の `pushState` も上書きで消える。この上書きを消すのは redirect の PR で、消えた後は engine の値が shell の写しと
       違う時点が正しく在る (cell `fe4b-legacy-path-document-url-after-redirect`、§6 F19 の (c))。
       URL を持たない pipeline の engine の URL は `about:blank` (DOM §4.5 の既定値) なので、絶対 URL の action は解析でき、
       送信される (cell `fe4b-legacy-path-about-blank-absolute-action`)。純関数は blocked な scheme を見ない (検査は shell の
       `resolve_nav_url` の持ち物) ので、旧経路は返った URL をそれに通してから navigate する (cell
       `fe4b-legacy-path-blocked-scheme`)。
  6. **`#11-form-navigation` に残すもの** (一覧と multipart の facet は §1.6 の行): 表で「読みは無い」とした step 6、18-25、
     plan 1-2 と、multipart / text/plain の encoder、scheme の表の http(s) 以外の行、navigate に渡す formDataEntryList。base の
     tail の multipart → urlencoded の黙った代替 (`form_input.rs:261-266`) は、slot の ID の comment を付けて elidex-form に移す。

  **[仕様: §4.10.22.3、§4.10.19.6、§4.10.22.6、§2.4.2、§7.4.4、§7.4.2.2 navigate step 16、§7.4.2.3.3 navigate to a fragment step 13、DOM §4.5]**
  **[原則: One issue, one way (step の時点を決めるのは driver だけ) / Layering mandate / ECS-native first (文書の URL の home は
  `#11-document-base-url` の plan の決定) / Security by structure (入口ごとの渡し忘れと古い写しを無くす) / Edge-dense work]**
  **[測定: M51、M53、M55-M61]** **[契約: PM 1871、PM 1879 (architect の裁定 r1)]** lens は §4。
- **決定 Q4-e (sandbox、step 4)**: architect r1 の OQ-3 の答え (順序の辺は置かず、契約にする) を写す。
  (i) step 4 の読みは driver の中の 1 か所。
  (ii) flag の出所の accessor は 1 つ。IBP-sandbox の N5 (`docs/plans/2026-09-ibp-sandbox-input.md:69-70`) が
  入れば「form の文書の flag (F10r)」= `EcsDom::active_sandboxing_flags` (planned) (N5 の surface、base に無い、§8 M5)。
  (iii) 後に着地する側が合わせる — N5 が先なら `fe4a` は N5 の 2 つの読みを driver に移し、driver は F10r を直接読む
  (sink の method を足さない)。`fe4a` が先なら N5 は driver の出所を替える。
  (iv) N5 が pin した cell の期待値を変える持ち主は本 umbrella の側。変わる slice は **`fe5`** である (R1.2、J20。
  R1 は `fe4a` と書いていた): C34 / C35 は shell の click の経路の cell で、その経路が driver を通るのは `fe5`。
  `fe4a` が変えるのは script の入口だけで、N5 が requestSubmit に pin した C33 (forms flag) とは期待値が同じ
  (§2 の外との交点)。
  **`fe4a` が先に着地する時の出所**: driver は sink の `active_sandboxing_flags` (NEW) を呼び、VM は HostData の
  `sandbox_flags` を返す (base の `forms_allowed` と同じ出所、`context_config.rs`)。これは N5 が消す一時の口で
  ある: N5 は driver の読みを F10r に替え、この method を trait から削る。N5 は着地の時期が決まっていない
  (IBP-sandbox の残りの node は driver 不在) ので、口を消す義務は slot で持つ (R1.2、J5): 文案は
  `handoff/l3/form-entry-list-slot-texts.md` の項 7 (ID の案 `#11-form-submit-sandbox-flags-sink-read`)。登録は
  `fe4a` の着地の時で、N5 が先に着地していれば口を作らないので登録しない。Re-eval の日付は登録の時に PM が、登録の
  日から数えて決める (R1.3、L4。§7.2 H16、§7.4 の `fe4a`)。method の
  doc comment には、消す持ち主が N5 であることと slot ID を書く。入口が flag を引数で渡す形 (`SubmitOptions` に入れる) は採らない — 入口ごとの渡し忘れが
  構造として残る。shell の `form_input.rs:135` の読みは `fe5` で消える。 **[仕様: step 3-4]**
  **[原則: Security by structure — 入口ごとの読み忘れを構造で無くす]** **[契約: architect r1 OQ-3]**
- **決定 Q4-f (validation の置き場所)**: step 5.4 の interactive validation は driver が呼ぶので、
  `run_form_check_validity` (VM host にある algorithm) を elidex-form の
  `statically_validate_constraints` (NEW) / `interactively_validate_constraints` (NEW) に移し、`invalid` の発火は
  sink の method にする。`checkValidity` / `reportValidity` も同じ関数を呼ぶ。仕様どおりに書くと、失敗する
  control を先に全部集めてから発火する形になり、`#11-form-validation-snapshot-before-invalid-events` が閉じる。
  controls は `form_owned_controls` を読む (PM 983 の追記の読み手が 1 つ消える)。「利用者への報告」(interactive の
  step 3) は shell の UI で、`#11-validation-ui` のまま。
  移す先は既存の engine-independent な判定をそのまま使う (R1.2、J14): 候補の判定は
  `elidex_form::is_constraint_validation_candidate`、制約の判定は `elidex_form::validate_control` (どちらも定義は
  `elidex-form-core` `validation/mod.rs`)。`fe3` が新しく書くのは列挙と順序 (集めてから発火) と発火の口だけで、
  2 つ目の判定は作らない。候補の判定の中の disabled の読みは、`fe3` の時点で既に `is_effectively_disabled` である
  (reconciliation の Slice 1 が替える。R1.4、PM 1767 (B)、Q1-g): `fe3` は関数の中身に触れない。候補の判定の残りの欠け
  (submit button を候補から落とす、datalist の祖先を見ない) は `#11-constraint-validation-candidate-coverage` のまま
  (§1.6)。
  `fe3` が触れる `validity_state.rs` には slot ID の無い stub が 1 つ在る: `validationMessage` の getter
  (`native_get_validation_message`) が、custom error でない失敗に固定の文字列を返し、comment は文言を UA の shell に
  先送りしている。`fe3` はその位置に `#11-validation-ui` の ID を書く (文言の出所はその slot の facet、§7.2 H9)。
  要素単位の `checkValidity()` / `reportValidity()` (HTML §4.10.21.3 *The constraint validation API* の check
  validity steps / report validity steps) も `fe3` の範囲に入れる: 今は host の `validity_state.rs` の
  `native_check_validity` / `native_report_validity` が自分で `invalid` の発火を組み立てている。`fe3` の後もこれを
  残すと `invalid` を発火する組み立てが 2 本になるので、elidex-form の `check_validity` (NEW) /
  `report_validity` (NEW) に移し、同じ sink の `fire_invalid` を通す。host に残るのは receiver の検査と
  marshalling だけ。 **[仕様: HTML §4.10.21.2、§4.10.21.3]** **[原則: Layering mandate
  (form validation は host に置かない) / One issue, one way]**
- **決定 Q4-g (activation behavior と implicit submission は名前のある関数、機構は hand-off)**: Step 3.5 の H1。
  - button の activation behavior の判断 (HTML §4.10.6 の activation behavior step 1-3: disabled なら何もしない /
    文書が fully active でなければ何もしない / form owner があれば submit button → submit、Reset Button → reset、
    Auto → 何もしない) を、elidex-form の純関数 `form_button_activation` (NEW: `(dom, element) ->
    ButtonActivation` (NEW)、`Submit { form }` / `Reset { form }` / `None`) にする。input の Submit Button / Reset
    Button の状態も同じ関数が答える。input の側の根拠は、HTML §4.10.5 *The input element* の activation behavior の
    step 1-2 (mutable でなければ return / input activation behavior を走らせる) と、Submit Button 状態 (§4.10.5.1.18) /
    Reset Button 状態 (§4.10.5.1.20) の input activation behavior の step 1-3 (form owner が無ければ return / 文書が fully
    active でなければ return / submit・reset) で、button の step 1-3 と答えが同じである。Button 状態 (§4.10.5.1.21) は
    input activation behavior を持たない。関数は判断を返すだけで、実行 (driver を呼ぶ / reset する) は呼び出し側。
  - implicit submission の判断 (HTML §4.10.22.2: default button、field that blocks implicit submission の数) を、
    elidex-form の `default_button` (NEW)、`blocks_implicit_submission` (NEW)、`implicit_submission` (NEW:
    `(dom, form) -> ImplicitSubmission` (NEW)、`ClickDefaultButton(Entity)` / `SubmitFromForm` / `Nothing`) にする。
    3 つとも `form_owned_controls` と `is_submit_button` を読む。
  - **「どの click からでも走る」機構 (DOM §2.9 *Dispatching events* の dispatch が activationTarget を決める: target は
    step 6.4-6.5、祖先は step 6.9.6.1 / 6.9.8.2。step 12.1 が activation behavior を走らせる) は本 umbrella に
    入れない。** base では全種類の activation
    behavior (checkbox / radio の toggle、link、label、select、submit / reset) が shell の click の handler の分岐に
    在り、form の分だけを dispatch の段に移すと「新しい seam + 残りの種類は shell」の共存になる。全種類を移すのは
    dispatch の algorithm (legacy-pre-activation、legacy-canceled-activation、isTrusted、`click()`) を束ねる別の
    edge-dense な program である。受け手は既に在る: **`#11-element-lifecycle-hooks` (P1、Owner L3。台帳の E26
    RE-SLICE の行)** — 「attribute-change / insertion steps と activation behaviour を、常に install され同期に走る
    hook にする。`content/event_handlers.rs` の checkbox / radio / label の activation を collapse し、4 つ目の seam を
    足さない」。slot の本文は submit / reset の button を列挙していないので、その分を facet として追記する文案を
    出した (§7.3 OQ-6、`handoff/l3/form-entry-list-slot-texts.md`)。`click()` の method は
    `#11-vm-host-synthetic-dom-event-dispatch` (A2c の slot、`html_element_proto.rs` の comment が名指す)。
    P1 の「4 つ目の seam を足さない」は本 umbrella にも掛かる: `fe5` は dispatch 用の hook も registry も足さず、
    下の 1 か所を置くだけである。
  - **差し替えられる形にする**: `fe5` の後、shell が click から送信に入る場所は 1 か所だけ (pointer の click と、
    Enter が default button に発火した `click` の両方が、「`click` を dispatch し、cancel されなければ
    `form_button_activation` の結果を実行する」同じ 1 つの shell の関数を通る)。dispatch の段が入る時は、その
    1 か所を消して dispatch が同じ `form_button_activation` を呼ぶ。engine-independent な関数は捨てない。
  **[仕様: HTML §4.10.6、§4.10.5 と §4.10.5.1.18 / §4.10.5.1.20 の input activation behavior、§4.10.22.2、DOM §2.9]** **[原則: Layering mandate (algorithm は shell にも host にも
  置かない) / One issue, one way (種類ごとに別の機構にしない) / Edge-dense work]**
- **決定 Q4-h (「文書が fully active か」の述語は engine-independent に 1 つ)**: Step 3.5 の H2。`cannot_navigate`
  (NEW、elidex-form) と `form_button_activation` の step 2 が読む。base の唯一の述語は VM host の
  `window_has_fully_active_document` (`window.rs`、`pub(super)`、本体は常に `true`: 単一文書の model。
  comment が引く `#11-browsing-context-state-ecs-components` は B1 の plan が req 5 で引き受けた slot、§7.2 H17) で、elidex-form からは呼べない。
  決定: 述語の定義を engine-independent な crate の `is_fully_active(dom, document)` (NEW) に移し、VM host の
  `window_has_fully_active_document` はそれを呼ぶだけにする。述語は 2 つに割らない (`window.rs` の doc の
  「single predicate」を保つ)。sink の method にはしない: 文書が fully active かは document の entity の事実で、
  engine に束縛された状態ではない (architect r1 の注 2: 新しく置くなら document の entity の事実で、HostData の
  flag にしない)。置く crate と本体が読む事実の第一候補は、X36 の slice 1 (#954 `08c066d8`、base に在る) が置いた
  ものである (R1.3、L3): `elidex-ecs` の `dom/iframe_connection.rs` の marker component `NavigableDocument` が、
  「この文書は navigable の文書である」を document の entity の上に engine-independent に持つ。型は非公開で、
  書くのは `EcsDom` の method `activate_iframe_containers` の 1 つ (shell が pipeline を作る時に `pipeline.rs` から呼ぶ)。
  DOMParser の文書、template の inert な文書、fragment の parse の throwaway の文書、clone された Document は
  `EcsDom::create_document_node` / clone の道で作られ、marker を持たない (§8 M36)。`fe4a` の plan が確かめるのは、
  この marker を `is_fully_active` が読む事実にできるか (公開の読みの口を 1 つ足す) である。書き手の一覧と、
  できない時の枝は §6 F5。
  本体が答える範囲 (R1.2、J11。R1.1 の「本体が `true` のままなのは base と同じ」は 2 つの場合を分けていなかった):
  - **browsing context の無い文書** (DOMParser が作る文書、template の inert な文書。`createHTMLDocument` は base に
    実装が無い: §8 M36) は navigable の active document でないので fully active でない (HTML §7.3.3)。その中の form は自分の文書に connected
    で、単一文書の model でも script から届く見込みである。本体が `true` だと、`fe4b` の後、その form の
    `requestSubmit()` が bound な文書の navigation を予約する — base の VM の経路は navigate しないので、本 umbrella が
    新しく作る誤りになる。したがって `fe4a` の `is_fully_active` は、この場合に false を返す形で着地させる
    (cell `fe4a-cannot-navigate-no-browsing-context`)。事実の読み方は `fe4a` の plan が確かめる (§6 F5)。
  - **navigable の active document だが fully active でない文書** (container が fully active でない child
    navigable、bfcache) は、文書ごとに pipeline が 1 つの今の model では表せない。この枝を本体が答えないまま着地する
    場合の受け手は `#11-browsing-context-state-ecs-components` (中身は B1 の plan の §5 req 1 と req 5、§7.2 H17)。
    `fe4a` は `is_fully_active` の docstring にこの slot ID を書く (base の `window_has_fully_active_document` の
    doc comment が引いている ID と同じ。R1.3、L3)。

  **[仕様: HTML §4.6.5 の cannot navigate、§7.3.3 fully active]**
  **[原則: Layering mandate / ECS-native first (文書の事実は entity の上)]**

### §1.5 PR-0 — `#11-button-type-auto-state` は本 umbrella に取り込み、最初の slice (`fe0`) にする

- **決定 P0-a**: 取り込む。理由は 3 つ。
  1. submit button の判定 (`is_submit_button`、`submit.rs:303`) を、後続の 3 つの slice が読む:
     `fe1` (ctor と requestSubmit の TypeError、`submit_button_attr` の gate)、`fe4a` / `fe4b` (driver の step 10-19 の
     submitter の属性)、`fe5` (shell の activation と default button)。判定の定義が決まる前にこれらの cell を
     書くと、今の誤った分類を期待値に固定することになる。
  2. 判定の持ち方 (下の P0-b) は、§2 の軸 PRED の決定そのもので、PRED × CONTENT、PRED × EVENT、PRED × PATH の
     交点を本 memo の edge-matrix に載せる必要がある。別に済ませると、同じ述語の決定が 2 つの plan に分かれる。
  3. code の上では `fe1` の関数と重ならないので、`fe0` の実装と `fe1` の plan は並行できる。順序の制約は
     「`fe1` の TypeError の cell を確定する前に `fe0` が着地している」ことだけ。
  **[原則: One issue, one way / Edge-dense work]**
- **決定 P0-b (umbrella が固定する制約)**: 「submit button である」は**読む時に導く述語**にし、保存した kind に
  しない。HTML §4.10.6 の定義は (type の状態、`command` 属性の有無、`commandfor` 属性の有無、親が select か) の
  関数で、保存すると属性 2 つの変更と親の付け替えのたびに書き直しが要る (無効化の trigger が 3 つある cache に
  なる)。`is_submit_button(dom, entity)` が唯一の定義で、意味として「submit button か」を問う読み手はすべて
  これを通る。**定義の置き場は `elidex-form-core`** (R1.6): `fe0` が定義を `elidex-form` の `submit.rs:303` から
  `elidex-form-core` に移し、`elidex-form` は re-export する (`lib.rs:64-66`)。述語が読むのは kind、`command` / `commandfor`
  属性の有無、親の tag で、`elidex-ecs` で足りる。`elidex-form` に置いたままだと、`elidex-form-core` の
  `is_constraint_validation_candidate` (`validation/mod.rs:19`) から届かず、`#11-constraint-validation-candidate-coverage`
  が明示の 1 行を「submit button でない button」に狭める時 (Q1-j) に 2 つ目の定義が要る (`has_datalist_ancestor` を
  `elidex-form-core` に置くのと同じ理由、Q1-i)。`kind == FormControlKind::SubmitButton` を直接読んでよいのは、見た目・大きさ・a11y の role の
  ように「button の形か」を問う読み手だけ。`FormControlKind` に Auto の variant を足すか、今の variant の上に
  述語を重ねるかは `fe0` の plan が決める。 **[仕様: §4.10.6 の submit button の定義と type getter の step 1-5]**
  **[原則: ECS-native first (derived relation は query で導く)]** **[測定: M6 — `SubmitButton` の production の
  出現は 11 file に 23]**
- `command` / `commandfor` の機能そのもの (invoker commands: HTML §4.10.6 の activation behavior step 4-5、
  §6.5.2 *The CommandEvent interface*) は実装が無い (§8 M6)。`fe0` が読むのは属性の有無だけで、機能は範囲外。
- **`fe0` が意図して起こす観測できる変化**: `fe0` の後、form の中の type なしの `<button commandfor=x>` /
  `<button command=…>` は送信しなくなる (submit button でなくなる)。command の機能が無いので、押しても何も
  起きない button になる。これは仕様どおりである (Auto 状態で form owner がある button は activation behavior の
  step 3.3 で return し、command の step に進まない。form owner が無い場合だけ step 4-5 に進む)。base の「送信する」は
  仕様に対する欠陥 (D13) で、互換のために残さない。form owner の無い button の command の機能 (step 4-5) の
  受け手は `#11-invoker-commands` (PM 1754 で登録済み。台帳の同じ ID の行)。

### §1.6 隣の slot: member か接点か

| slot | 扱い | 理由 |
|---|---|---|
| `#11-form-entry-hidden-charset` | **member** (`fe1` で閉じる) | PM 1739 |
| `#11-form-requestsubmit-submitter-entry` | **member** (`fe1` で閉じる) | PM 1739 |
| `#11-select-single-entry-list` (R1.4 は member。R1.5 で**接点**) | **接点** (本 umbrella では閉じない) | PM 1824 問2: 受け手は select の作業の単位。`fe1` は single の select の読みを base のまま写し、その枝に slot ID の comment を運ぶ (Q1-h)。D16 |
| `#11-form-entry-datalist-ancestor` (R1.4) | **member** (`fe1` で閉じる: step 5.1 の最初の条件、Q1-i) | PM 1813。D5 (PM 1739 で範囲に入っていた欠陥に slot が付いた) |
| `#11-form-disabled-submitter-entry` (R1.4) | **member** (`fe1` で閉じる: `build_form_submission` の末尾追加の削除、Q1-c / Q1-i。専用の分岐は足さない) | PM 1775。D17。台帳の行が「別件」と書く VM の経路の欠落は D3 (`#11-form-requestsubmit-submitter-entry`) で、どちらも `fe1` で閉じる |
| `#11-formdata-constructor-formdata-event` | **member** (`fe2` で閉じる) | PM 1739 |
| `#11-button-type-auto-state` | **member** (`fe0` で閉じる) | §1.5 |
| `#11-form-requestsubmit-reentrancy-guard` | **member** (`fe2` で constructing の marker と、構築の再入が null を返すこと。`fe4a` で requestSubmit の step 2 と firing の marker。`fe4a` で閉じる) | 2 つの flag は Q2 の決定そのもの。別にすると同じ component を 2 つの plan が定義する |
| `#11-form-validation-snapshot-before-invalid-events` | **member** (`fe3` で閉じる)。PM 1739 の列挙に無い slot だったが、PM 1746 が member を認めた (§7.3 OQ-2) | Q4-f: driver が validation を呼ぶには algorithm が elidex-form に要る。移す時に仕様どおりに書けば閉じる |
| `#11-implicit-submission-default-button-and-field-count` (Owner: Layout → **L3**、PM 1746。Layout への連絡は PM。Re-eval は台帳の見出しで 2027-01-15) | **member** (`fe5` で閉じる)。PM 1746 が認めた (§7.3 OQ-2) | slot の trigger (「`handle_form_submit` か form-submission algorithm に触る PR」) は **`fe0` で発火する** (R1.3、L10: `fe0` は `build_form_submission` の中の submit button の判定 (`submit.rs:173`) を `is_submit_button` に替える。これは form-submission algorithm に触る PR である。R1.2 は `fe1`、R1.1 は `fe5` と書いていた)。閉じるのは `fe5`: Enter が driver に渡す submitter を決めないと `fe5` は書けない (今は text control を submitter として渡しており、SubmitEvent.submitter に出てしまう) |
| `#11-form-navigation` | **一部 member、残りは接点** | member: `requestSubmit` / `submit()` が navigation に届くこと (Q4-c。口が drain される文書で: iframe の文書は下の `#11-browsing-context-model-window-open-postmessage` の行)、step 12-17 と urlencoded の serialize を送信の algorithm の中 (plan の段) で仕様の順に行うこと (Q4-d。R1.7: action の解析の時点はここで閉じる)、step 1 / 5.9 / 9 の cannot navigate、`submit()` 経由の §4.10.22.3 step 4 (IBP-sandbox memo が A96 としてこの slot に付けた義務)。script の入口の分は `fe4a` (cannot navigate、step 4) と `fe4b` (navigation に届くこと、serialize) で入る。shell の click の経路で cannot navigate が効くのは `fe5` (その経路が driver を通る時) で、A96 の義務が全部の入口で解けるのも `fe5` (R1.2、J20)。PM 1746 が slot を狭める案を認めた (§7.3 OQ-4)。接点 (slot に残る): multipart / text/plain の encoder (multipart は VM host の既存の encoder を engine に依らない crate に移して共有する facet、PM 1842 (5))、step 6 の encoding の選択、target / noopener / navigable の選択 (step 18-23)、scheme の表 (step 26 の http(s) 以外の行)、historyHandling、navigate の formDataEntryList (Q4-d の 6)。解析の base は `#11-document-base-url` (下の行)。base の shell の tail に在る multipart → urlencoded の黙った代替 (`form_input.rs:261-266`、slot ID が無い) は、`fe4b` が serialize と一緒に elidex-form に移し、この slot の ID の comment を付ける。slot の本文の書き換えは §7.4 |
| `#11-form-urlencoded-crlf` (PM 1832、Owner L3。台帳に行が在る。R1.6、PM 1836。R1.7、PM 1842) | **接点** | urlencoded の serializer が name と value の改行を CRLF に正規化しない (HTML §4.10.22.6 の step 2.1 / 2.3)。`fe4b` は serializer を呼ぶ場所を shell の tail から elidex-form の driver に移すが、**serializer の中身は変えない** (Q4-d の 1。入れない理由も同じ所: PM 1836 の末尾の文)。受け手はこの slot の単位で、Trigger は `fe4b` の着地、Re-eval は 2027-01-31 (PM 1842 (2)-(4))。その単位は、form の側の serializer を URLSearchParams と同じ URL §5.2 の実装に替えることも含む (PM 1842 (5): engine に 2 つ在る urlencoded の serializer の一本化)。ID の comment は CS の PR (#1021 `207d83d1`) が置いた。`fe1` と `fe4b` が運ぶ (§5.1、PM 1842 (7))。`fe4b` の cell は改行を含む値の serialize の結果を期待値に固定しない |
| `#11-document-base-url` (Owner Layout、Re-eval 2027-01-31) | **接点** | 2 つ。(1) §4.10.22.3 step 14 の解析の base (submitter の node document の document base URL) と encoding (その文書の character encoding)。`fe4b` の driver は base の tail と同じく文書の URL を base にして解析し、`<base>` を読まない (Q4-d の 4)。(2) step 13-14 の文書の URL を読む sink の一時の口 `document_url` を消すこと: 文書の URL の home はこの slot の plan が決め (台帳 `:658`、`:665`、PM 339)、決まった時に driver の読みを home の読みに替える。この slot は document base URL を全部の読み手が読む 1 つの事実にする program で、読み手を性質で定める (seed の grep に base の `form_input.rs:225` が当たる)。`fe4b` は解析の位置と `document_url` の doc comment にこの ID を書く。elidex-form の中に 2 つ目の導出を作らず、ECS の側に URL の写しも作らない |
| `#11-script-fragment-navigation-synchronous-url` (PM 1871、Owner L3、Re-eval 2027-01-15。R1.9。R1.10、PM 1879: 範囲は口の書き手の全部で、単位は自分の umbrella を持つ program) | **接点 + 順序の辺** (`fe4b` の前提。本 umbrella の slice では閉じない) | VM は same-document の fragment navigation を口に置くだけで、文書の URL と session history の entry が呼び出しの中で変わらず、step 16 を決めるのは drain の時の shell である (仕様は同期: navigate の step 16、navigate to a fragment の step 13-14)。PM 1879 が採った architect の裁定 r1 (`handoff/architect/rulings/2026-12-19-fragment-navigation-decided-at-the-engine-navigate-entry.md`) で、直す範囲は script の `location.*` ではなく **engine → shell の口の書き手の全部**になった: base では `location` の href / assign / replace (`location.rs:121`)、reload (`:268`。別の algorithm なので fragment の判定は通らないが、口に書く道は同じ入口)、`window.open` の自分宛て (`window_dialogs.rs:236`)、`fe4b` からは form の task。一覧ではなく「口に書くのは engine の navigate の入口 1 つ」で保つ。shell が起点の navigation (link の activation、address bar、traversal) は口の書き手でなく、範囲の外である。この単位は**自分の umbrella を持つ別の program** で (`dependency-order.md` の X43。Owner L3。umbrella は architect の構造 review、その後に plan-review)、本 umbrella の slice にはしない (不変条件が別)。辺 (b) が付くのは program の全体ではなく、engine の側の起点について不変条件を供給する **slice 1 本**である (§5.1)。`fe4b` の driver は step 13 で VM の `current_url` を読み (Q4-d の 4)、form の task は同じ入口を呼ぶ (Q4-c の 1 / 3) ので、その slice が先に着地していないと `fe4b` は誤る (§5.1 の辺 (b) の表)。PM 1871: 既知の差として残さず、前提の辺にする。待つのは `fe4b` と、`fe4a` の merge だけである (PM 1871 の訂正、12-19。`fe4a` の plan / review / 実装と、`fe0` から `fe3`、`fe2r`、`fe6`、`fe7` は待たない: §5.1)。slot の Trigger は「`fe4a` の merge の前」で、Re-eval は backstop。slot の本文 (範囲と「umbrella を持つ」) の書き換えと台帳の行は PM のもの (§7.1)。同じ値のもう 1 つの前提である redirect の PR は slot を持たない: §5.1 の辺 (a)、§7.2 H20 |
| `#11-browsing-context-model-window-open-postmessage` (S5 cohort の slot。台帳 `:686`、`:1094`) | **接点** | engine → shell の口を drain するのは top-level の pipeline の 2 か所だけで、iframe の文書 (in-process の child の pipeline) の VM の口は drain されない (§8 M57)。その文書の `location.*` が届かないのと同じ gap に、`fe4b` の後の form の `requestSubmit` / `submit()` の intent が加わる (予約と task は走り、口に置かれた intent が残る)。本 umbrella は drain を足さない: child の navigable の navigation は multi-document の model (この slot) の持ち物で、form だけの drain を足すと `location.*` と別の 2 本目になる。D11 を閉じる主張は「口が drain される文書で」と限る (§5.1)。`fe4b` の着地の時に APPEND (§7.4、§7.2 H19) |
| `#11-form-entry-dirname` (PM 1821。台帳に行が在る。R1.6) | **member** (`fe6` で閉じる。受け側は `fe6`: PM 1842 (4)) | D4。範囲の根拠は PM 1739 と R1.6 の決定 F13。#1019 `1c9054d9` が base の欠けの位置 2 つに ID の comment を置いた (`submit.rs:187-189`、`:374-378`)。`fe1` はその 2 か所を関数ごと消す (末尾追加の削除、`collect_control_entry` の置き換え) ので、comment を `collect_entry_list` の step 5.11 の位置に運ぶ (§7.4 の `fe1`)。`fe6` が step 5.11 を入れて閉じ、comment を消す |
| `#11-form-reset-reentrancy-lock` (PM 1791、Owner L3、Re-eval 2027-01-15。R1.6、PM 1836) | **member** (`fe2r` で閉じる) | D14 のうち script の経路の flag。R1.5a までは「slot は作らない (PM 1751)」と書いていた: PM 1791 の登録が後から上書きした (PM 1836)。code の comment に ID が在る (`html_form_proto.rs:585`): `fe2r` が閉じる時に消す |
| `#11-input-reset-preserve-indeterminate` (PM 1791、Owner L3。R1.6) | **触れない** | input の reset algorithm の中身 (`reset_value`)。`fe1` が替えるのは reset される要素の列挙と絞り方 (Q1-e) で、要素ごとの reset algorithm の中身には触れない |
| `#11-option-nearest-ancestor-select` (PM 1798、Owner L3。R1.6) | **触れない** | option → select の解決。select の作業の単位への入力 (§7.4 の (2) の option の側の書き手が同じ解決を読む)。`fe1` は select の書き手に触れない (Q1-h) |
| `#11-form-elements-image-exclusion` (PM 1793、Owner L3。R1.6) | **触れない** | `form.elements` / `form.length` の列挙 (`CollectionFilter::FormControls`)。本 umbrella の `form_owned_controls` は `form.elements` の列挙を替えない (§7.2 H8) |
| `#11-form-owner-ecs-component` | **接点**。step 3 の tree order は**この slot の facet** | 下の「step 3 の結論」。slot の trigger (「form-owner の関連づけに触る次の PR、または L3 の form の program の次の slice」) は、本 umbrella の最初の slice である `fe0` で発火する (R1.3、L10。R1.2 は `fe1` と書いていた。reconciliation の Slice 1 が `fe0` より先に着地すれば、それも L3 の form の program の slice なので、そちらの着地で発火する): 記録は最初に着地した方の landing、Re-eval の再設定は umbrella の承認の時 (§7.4) |
| `#11-input-image-state` | **接点** | step 5.2 (image button の座標の entry) と step 11.4 は、Image Button の kind (`#11-input-type-keyword-state-mapping`: 今は `image` が TextInput に落ちる) と selected coordinate (描画と pointer の位置) が前提。entry list の軸ではなく input の状態の program。`fe1` は step 5.2 の位置に slot ID 付きの comment を置き、分岐は足さない。今の誤り (`type=image` が text として entry を作る) はその 2 slot が受ける |
| `#11-input-file-shell-staging` | **接点** | 選ばれた file の list が無い。`fe1` の `EntryValue::File` が step 5.8.2 の受け口になる (Q1-d) |
| `#11-element-internals` | **接点** | step 5.3 (form-associated custom element) は `ElementInternals` が無いので到達しない (§8 M7)。`collect_entry_list` の step 5.3 の位置に slot ID を書く |
| `#11-select-value-split-sot` | **接点** | step 5.6 の selectedness の出所と書き手 (Q1-h)。`fe1` は select の書き手 (`select/mod.rs`) に触れない (R1.5、PM 1824 問2: R1.4 が `fe1` に入れていた selectedness setting algorithm の step 5.1.1 は、この slot の作業の単位が自分で入れる)。`fe1` は select の読みも変えない: single と multiple の 2 つの枝を base のまま写し、slot ID の comment を運ぶ (R1.5a。R1.5 は multiple の枝の option の disabled を `is_option_disabled` で読むとしていた。その読みと PM 1805 の facet のうち送信の経路の分は、この slot の作業の単位に移った、§7.4)。この slot の作業は本 umbrella と reconciliation の Slice 1 の後 (PM 1774) |
| `#11-select-required-placeholder-validity`、select の display size の facet (R1.4) | **触れない** | PM 1774: `#11-select-value-split-sot` の作業の単位に束ね、本 umbrella と reconciliation の Slice 1 の後に置く。`fe1` / `fe3` は select の missing の判定にも display size の解析にも触れない |
| `#11-input-type-change-value-attribute-record`、`#11-input-type-change-checkable-state-preservation` (R1.4) | **触れない** | PM 1778 / 1780。input の type の変更の手順で、entry list は読まない |
| `#11-constraint-validation-candidate-coverage` (PM 1787、Owner L3。R1.4) | **接点** | 3 つの点で触れる。(1) base の `FormControlKind` の `is_submittable` は entry の構築と候補の判定が共有する filter で、button の kind を全部落とす (`collect_control_entry` の `:383`、`is_constraint_validation_candidate` の `validation/mod.rs:24`)。`fe1` はこの関数を HTML §4.10.2 の submittable (button を含む) の唯一の判定にし、button の除外を候補の判定の中の明示の条件に出す (Q1-j。R1.5、A2-2: R1.4 は `collect_entry_list` が自分で判定するとしていた)。候補の判定の答えは変わらない。slot の本文が求める「直す時に送信側の挙動を分ける」は `fe1` で済む (§7.4 の `fe1` の APPEND)。(2) datalist の祖先の事実は `has_datalist_ancestor` (NEW) の 1 つ (Q1-i)。(3) 候補の判定の中身は、disabled の読み (reconciliation の Slice 1) のほかは本 umbrella では変えない: `fe3` の cell は、submit button と datalist の中の control の候補の判定に依らない形で書く (`fe1` の後、datalist の中の `required` で空の control は entry を作らないが候補のままで、`invalid` が飛んで送信は止まる。base と同じ向きの誤りで、validation を通らずに送信される向きではない: §2) |
| `#11-validation-ui` | **接点** | interactive validation の step 3 (利用者への報告)。`fe3` は「未処理の invalid control の list」を戻り値で渡すところまで。`validationMessage` の文言の stub も同じ slot の facet (Q4-f)。ID は roadmap の行 (`m4-12-platform-gap-roadmap.md` の Form validation popup UI の行) に在り、台帳の本文は PM 1754 で登録済み (§8 M38) |
| `#11-textarea-defaultvalue-textcontent-reconciliation` | **接点でなくなった** (R1.3、L8) | R1.2 までの前提 (textarea の値が子の text の変更に追従しない) は、#948 `87e08848` で無くなった: reconciler は Insert / Remove / TextChange / ReplaceData で `sync_child_text` (`reconciler.rs:71`) を呼び、dirty でない textarea の値と default value を子の text に合わせる (HTML §4.10.11 の children changed steps。§8 M39)。`fe1` の cell の制約 (textarea の子の text を script で変えない) は外し、追従を読む cell `fe1-textarea-child-text` を足した。台帳の行は open のまま (Re-eval 2026-12-16、Owner L3 + DOM-Codex、PM 1370) で、#948 の着地は反映されていない: 行の扱いは PM (§7.4 の承認の時の項) |
| `#11-fieldset-disabled-dynamic-insert`、`#11-shell-effective-disabled-predicate-adoption` (form derived-state reconciliation の umbrella) | **接点 + 順序の辺** (R1.3、L1。R1.4、PM 1767 (B)) | Q1-g。送信の algorithm が disabled を読む所 (step 5.1 = `fe1`、validation の候補の判定 = `fe3`、activation と default button = `fe5`) は pull の述語を読む。述語を作るのと、step 5.1 の読み手と候補の判定の切り替えは、その umbrella の Slice 1 の 1 つの PR で、`fe1` より先に着地する。push の削除と他の読み手もその umbrella |
| `#11-vm-call-depth-guard` (`docs/plans/2026-11-vm-stack-safety-guard.md`) | **接点** | listener からの再入が release build で abort に届く (§3.1)。flag が閉じる再入と、guard が受ける再入の区別は §3.1 |
| `#11-vm-host-synthetic-dom-event-dispatch` (A2c) | **接点** | VM の中で UA の event を作って dispatch する道 (§2 の外との交点)、`click()` の method (Q4-g) |
| `#11-dom-text-code-unit-fidelity` (DOM-Codex) | **接点** | `EntryValue::String` の型 (Q1-d、§2 の外との交点)。slot の PR 1 は #948 で着地済みで、型は base に在る。台帳の行は open のまま (text-characterdata の umbrella の残りの PR、Re-eval 2026-12-31) |
| `#11-form-state-script-write-no-redraw`、受け手の `#11-ecs-component-write-capability` (L3、PM 1403 / 1407) | **接点** (R1.2、J21) | 前者は `form.reset()` の VM の経路を、版を上げずに `FormControlState` を書く site に挙げる。`fe2r` / `fe5` は reset の入口を動かすが、書き手は elidex-form の `reset_form` のまま (PM 1407 の「`FormControlState` の書き込みは form の crate の操作」と同じ向き) で、版の合図は足さない。site の一覧の直しは §7.4、可視性は Q2-b、§2 の外との交点。**`fe6` との接点** (R1.7、G9): `fe6` の後、style の時の `push_dir_attr` の `auto` の枝が `FormControlState` の value を読む (`directionality`)。前者の slot が挙げるとおり `t.value` の setter は版を上げずに value を書くので、computed の `direction` が「次に restyle を起こしたもの」に依り得る。`fe6` の plan が確かめる (§6 F7 の (d))。直すのは前者の slot (Re-eval 2026-12-31) で、`fe6` は版の合図を足さない |
| `#11-invoker-commands` (PM 1754 で登録済み) | **接点** | `command` / `commandfor` の機能 (§1.5、§7.2 H11) |
| `#11-input-files-idl-applicability` | **触れない** | files の IDL getter の適用条件。entry list は読まない (brief §4 の確認どおり) |

**step 3 の tree order と `#11-form-owner-ecs-component` の関係 (PM 1739 の問い) — 結論: facet である。**
台帳の本文 (`project_open-defer-slots.md` の `#11-form-owner-ecs-component` の行) は、form owner を持つ ECS の state が無く 3 つの resolver が
読むたびに計算し直すことを欠陥とし、その (3) を「`submit.rs:334-338` の文字列の逆引き query
(`fcs.form_owner == form id`)」と名指している。base ではこの query は `submit.rs:347-364` にあり (X38 V の後は
`Option<DomString>` 同士の比較: `fcs.form_owner.as_ref() == Some(id)`、`:358`)、D6 の「末尾に
来る」「2 回入る」「別の form の control が入る」はすべて、子孫の walk とこの query を足し合わせる構造から出る。
つまり D6 の根は slot の読み手 (3) そのもの。

本 umbrella の扱い: **列挙と順序は本 umbrella が持ち、前向きの解決は slot に残す**。`fe1` は読み手 (3) を削除し、
`form_owned_controls` を resolver (2) (`resolve_form_owner`) の上に置く。これで resolver は 3 つから 2 つに減り、
新しい resolver は増えない。slot が form-owner component を入れる時は `form_owned_controls` と
`resolve_form_owner` の中身を component の読みに替える (Q1-e の契約 (iii))。tree order の列挙は component が
入った後も tree の walk が要る (component の query は順序を持たない) ので、変わるのは walk の中の filter だけで
ある。

**component を先に入れるか (R0 の OQ-1) は architect の r1 が答えた: 先に入れない。順序の辺は置かず、Q1-e の契約
3 つにする。** 最終形 (form owner は control の entity の component、逆向きの列挙は `form_owned_controls` 1 つ) は
どちらの順でも同じで、着地の順は設計の選択ではない。form owner の再設定 (挿入・削除・`form` 属性・id・parser の
関連づけ) は別の edge-dense な program (PM 292) のまま。

**`resolve_form_owner` が仕様と違う既知の場合** (form-owner slot の facet として slot に残す。仕様の form owner は
導出ではなく**状態**で、*reset the form owner* (HTML §4.10.18.3) が決まった契機に書き直す):

| 場合 | 仕様 | `resolve_form_owner` (読むたびに導く) |
|---|---|---|
| parser による関連づけ | HTML parser の規則で、祖先でない form と関連づけられ得る (control は parser inserted flag を持ち、*reset the form owner* の step 1 がそれを下ろす) | 祖先の form か `form` 属性だけを見る |
| connected の判定 | *reset the form owner* の step 3 は「listed で、`form` 属性があり、**connected**」の時だけ id を引く。connected でなければ step 4 の祖先の form | connected を見ずに `form` 属性を先に引く |
| `form` 属性つきの control を含む form を `cloneNode(true)` した場合 | clone は connected でないので step 4: clone の中の control の owner は clone の form | `form` 属性の id で元の文書の form を引き、元の form を返す |
| 同じ id の要素が複数 / form でない要素が先に在る | step 3.1: tree order で最初にその ID を持つ要素が form の時だけ | `find_form_by_id` が World 全体から ECS の順で最初の一致を返す (同じ tree に限らない、form でない要素の id を考えない) |
| listed だが `FormControlState` を持たない要素 (fieldset、object) の `form` 属性 (R1.7、G5) | listed element なので、`form` 属性で祖先でない form と関連づく (step 3) | `FormControlState::from_element` (`lib.rs:843-863`) がこの 2 つに `None` を返すので `form_owner` の書き手が無い。`resolve_form_owner` (`radio.rs:15-30`) は `FormControlState` の `form_owner` だけを読み、無ければ祖先の form に落ちる: 祖先の form f の中の `<fieldset form=g>` は f の下に列挙される。`fe1` から `fe7` の読み手は submittable か resettable で絞り、fieldset と object はどちらでもないので、本 umbrella の cell からは観測されない。`form.elements` (§7.2 H8) からは観測できる |

`fe1` の cell (観測できる順序と所属) が component の導入の前後で変わらない、という主張は、**cell がこの 5 つの
場合を避けて書かれているから**成り立つ。その場合の振る舞いを保証するものではない: たとえば
`fe2-clone-not-flagged` は `form` 属性つきの control を clone の中に置かない。この 5 つの場合の期待値は
form-owner の program の cell が持つ。

`fe1` で直す初期化の欠け: `FormControlState::from_element` の腕のうち、`form` 属性を `fcs.form_owner` に写すのは
`from_input_element` と `from_button_element` だけで、`from_textarea_element`、`from_select_element`、`"output"` の
腕は写さない (`elidex-form-core` `lib.rs`、§8 M14)。`fe1` の cell (form の外の select / textarea、reset される
form の外の output) が直接踏むので `fe1` で直す。直し方は腕ごとに 1 行ずつ足すのではなく、**listed な kind の
全部について 1 か所** (`from_element` が腕の結果に `form_owner` を入れる) にする: 腕を足すたびに写し忘れる形を
残さない。listed element は HTML §4.10.2 *Categories* の定義 (button、fieldset、input、object、output、select、
textarea、form-associated custom element) で、`FormControlState` を持つ kind のうち listed なものが対象。「listed か」の
判定は `is_listed` (NEW) の 1 つで、reconciler の `"form"` の腕も同じ判定を通す (Q1-e): listed でない kind (meter、progress) は
どの経路でも `form_owner` を持たない。`from_element` は tag しか受けないので、`is_listed` の核 (tag を取る関数) を呼ぶ
(R1.7、G3、Q1-e)。listed だが `FormControlState` を持たない fieldset と object は、この初期化の対象に入らない (上の表の
5 行目。form-owner の slot の facet)。

## §2. Coupled invariants (edge-matrix)

軸は 6 つ (R1 で NAV を足した: architect r1 の R-1 が navigation の予約の形を umbrella の決定にしたため)。
R1.1 で reset (`fe2r`) を入れたが軸は増やさない (15 組の表の後の「reset との交点」)。R1.5 で textarea の wrapping
transformation を slice `fe7` に出したが、これも軸にしない (reset の表の後の「`fe7` との交点」)。

- **CONTENT** — entry list の中身 (§4.10.22.4 step 3-5): 列挙と順序、除外の条件、kind ごとの値、charset、
  dirname、submitter の位置。
- **FLAG** — 2 つの marker (constructing entry list / firing submission events) の立て下ろし。
- **EVENT** — algorithm の途中で script が走ること (`invalid` / `submit` / `formdata`)、FormData の identity、
  §4.10.22.4 step 9 の clone。
- **PATH** — 入口 (requestSubmit / submit() / ctor / shell の click / Enter / script 由来の click) と、driver・sink・
  tail の層。
- **PRED** — 読む時に導く 2 つの関係: submit button の述語 (§1.5) と form owner の列挙 (Q1-e)。disabled の述語
  (Q1-g) は reconciliation の umbrella の持ち物で、本 umbrella は読み手として乗るだけなので軸に数えない (R1.3: 述語を
  作るのもその umbrella の Slice 1 で、`fe1` より先に着地する。R1.4: 読み手 2 つの切り替えも Slice 1。Slice 1 との
  交点は、外との交点の表の後の「reconciliation の Slice 1 との交点」)。
- **NAV** — navigation の予約 (Q4-c): form ごとの `PlannedNavigation`、文書ごとの task、engine → shell の口の順序、
  寿命。

各軸が単独で守ること:

| 軸 | invariant |
|---|---|
| CONTENT | `collect_entry_list` は DOM を読むだけで、同じ DOM の状態に対して同じ list を返す。step 5 の各枝は仕様の順 (5.1 → 5.11) に 1 回ずつ判定する |
| FLAG | flag を立てた関数の呼び出しが戻った時、その flag は必ず下りている。書き手は elidex-form の 2 関数だけ |
| EVENT | UA が発火する `submit` / `formdata` / `invalid` の event object は VM の 1 つの経路で作る。`event.formData` は 1 構築に 1 object |
| PATH | 送信の algorithm の順序を持つ関数は `submit_form` だけ。host と shell は入口の検査と marshalling だけで、algorithm の途中で script が変えられる入力を前もって読んで渡さない (driver がその step で読む、Q4-d の表)。activation と implicit submission の判断は elidex-form の関数 (Q4-g) で、shell が click から送信に入る場所は 1 か所。script 由来の click は本 umbrella の後も送信に届かない (機構は hand-off、Q4-g) |
| PRED | 「submit button か」は保存せず、定義 1 つ (`is_submit_button`) から導く。「この form の control か」は**列挙の定義が 1 つ** (`form_owned_controls`) で、前向きの読みは `resolve_form_owner` 1 つを通る。form owner そのものは仕様では状態であり (§1.6 の表)、ここで言うのは「導出が仕様上正しい」ではなく「読み手が通る関数が 1 つずつ」である |
| NAV | 予約は form ごとに高々 1 つで、書くのは elidex-form の 2 つの操作だけ。engine → shell の口は 1 つで、入るのは navigate の step 21 に届く navigation だけである (口に書くのは engine の navigate の入口 1 つ: 前提の program、Q4-c の 1)。intent は仕様が navigation を始める順に置かれる。予約は form の entity と一緒に消え、task は文書の破棄で走らなくなる (X35 の PR-2 の前は pipeline の置き換え、後は PR-2 の処理。Q4-c の 3) |

交点 (15 組すべて)。cell の名前は §5.3。

| 交点 | 何が同時に成り立つ必要があるか (機構) | 守る slice / cell |
|---|---|---|
| CONTENT × FLAG | 再入した構築は step 1 で DOM を読む前に null を返す。途中まで作った list は存在しない。flag は form ごとなので、別の form の構築は妨げない | `fe2`: `fe2-ctor-reentrant-invalidstate`、`fe2-ctor-other-form-ok` |
| CONTENT × EVENT | list は step 5 で作り終える。listener の DOM の変更は入らず、`event.formData` への変更だけが §4.10.22.4 step 9 の clone で入る。`EntryValue` ↔ VM の値の変換は往復で値を保ち、File は object を保つ | `fe2`: `fe2-listener-dom-mutation-not-reflected`、`fe2-ctor-listener-append-reflected`、`fe2-ctor-file-identity` |
| CONTENT × PATH | 5 つの入口はすべて同じ構築を通り、submitter の渡し方だけが違う (ctor: 検査した引数 / requestSubmit: 検査した引数、無ければ form 自身 = submitter なし / submit(): form 自身 / click: その button / Enter: default button への click、または form 自身)。`encoding` は driver の serialize (Q4-d) が使うものと同じ値 (今は UTF-8)。File の entry を name-value の組にする変換 (§4.10.22.6 の step 2.2) は serializer の側が持つ。submitter の entry を作るのは、どの入口でも構築の step 5 の中だけ: 入口の側 (shell、host) は submitter の entry を足さない (D3 / D8 / D17、Q1-i) | `fe1`: `fe1-requestsubmit-submitter-entry`、`fe1-ctor-submitter-entry`、`fe1-shell-click-submitter-entry` (shell の旧経路が `fe1` の時点で同じ純関数を通る)、`fe1-nav-disabled-submitter-no-entry`、`fe1-submitter-value-source`、構造の `fe1-no-submitter-append-outside-step5`。`fe4b`: `fe4b-navigate-intent-entries`、構造の `fe4b-no-serialize-in-shell`。`fe5`: `fe5-click-submitter-entry` |
| CONTENT × PRED | step 5.1 の「button だが submitter でない」は「button か」(submit / reset / button / Auto のどの状態でも) を問い、submit button の述語を使わない。submitter として渡せるかは述語が決める。step 3 と reset と validation と default button は同じ `form_owned_controls` を読む。列挙は listed の全部で、読み手が category で絞る: step 3 と validation と default button は submittable、reset は要素の種類で resettable (Q1-e)。reset の列挙には step 5.1 の条件 (datalist の祖先) を掛けない (Q1-i)。form owner を書く所は同じ「listed か」の判定を通る。step 3 の submittable は `is_submittable` の 1 つで、button を含む (Q1-j)。step 5.10 の textarea の値は、reconciler が子の text に合わせた値 (`fe1`) に wrapping transformation を当てたもの (D15、`fe7`)。step 5.1 の除外 (datalist の祖先、disabled) は submitter にも同じく掛かり、その後で「button で submitter でない」を見る。step 5.6 の select の読みは single も multiple も base の写しで、option の disabled は init の時の写しを読む (1 つの枝にすること、「高々 1 つ」の書き手、disabled を述語 `is_option_disabled` で読むことは select の単位、Q1-h) | `fe1`: `fe1-other-button-omitted`、`fe1-tree-order-external`、`fe1-reset-external-control`、`fe1-textarea-child-text`、`fe1-submitter-disabled`、`fe1-datalist-ancestor`、`fe1-submittable-is-category`、`fe1-button-kinds-not-candidates`、`fe1-reset-resettable-by-element`、`fe1-form-owner-init-all-listed`、`fe1-select-single-preserved`。`fe7`: `fe7-textarea-wrap-hard`。`fe3`: `fe3-validate-external-control` |
| FLAG × EVENT | flag は script が走る前に立ち、走り終えた後に下りる。sink が error を返す出口でも下りる。listener からの再入: ctor は InvalidStateError、requestSubmit は黙って戻る (constructing なら step 2、firing なら step 5.1)、submit() は constructing の時だけ戻り firing では戻らない (step 5 全体を飛ばすため) | `fe2`: `fe2-flag-cleared-after-listener-throw`、elidex-form の unit `fe2-unit-flag-cleared-on-sink-error`、`fe2-requestsubmit-in-formdata-terminates` (`fe2` から `fe4a` の前までは、内側の構築が null を返して止まる。step 2 どおり黙って戻るのは `fe4a`、§5.1)。`fe4a`: `fe4a-requestsubmit-reentrant-in-formdata`、`fe4a-reentrant-in-submit-listener`、`fe4a-reentrant-in-invalid-listener`、`fe4a-submit-method-in-submit-listener`、`fe4a-flag-cleared-on-validation-failure`、`fe4a-flag-cleared-on-cancel` |
| FLAG × PATH | flag は ECS の entity 上にあるので、script の入口と shell の入口が同じ state を見る。VM の表に置くと shell 側の code や unbind の後の読み手から見えない。marker は clone されず、despawn で消える | `fe2`: `fe2-clone-not-flagged`。`fe4a`: elidex-form の unit `fe4a-unit-submit-while-constructing` (driver の step 2 は入口に依らない: test sink の `fire_formdata` の中から同じ form に `submit_form` を呼ぶ)。shell の入口が marker の立っている間に走る道は、本 umbrella の後も無い見込みである (R1.2、J6): marker は立てた関数が戻る前に必ず下り (FLAG の invariant)、shell の入口は turn の境界でだけ走り、script 由来の click は activation に届かない (Q4-g)。だから shell の入口の integration の cell は置かず、「shell の入口は必ず driver を通る」を構造の `fe5-single-shell-activation-site` で守る。listener の実行中に shell の入口へ届く道 (入れ子の event loop) が在るかは `fe5` の plan が確かめ、在れば cell `fe5-click-while-constructing` をその plan が足す (§6 F13)。P1 が activation の機構を入れた後は `click()` で届くようになり、その cell は P1 の側。`fe2` から `fe5` の前まで、shell の旧経路は marker を読まない (base と同じ。§5.1 の経路の表) |
| FLAG × PRED | 交点なし。flag は form の事実で、2 つの述語はどちらも flag を読まない。form が別の文書に adopt されても marker は entity と一緒に動く | — |
| EVENT × PATH | script が stack にある入口 (API) と無い入口 (shell) で microtask checkpoint の位置が違う: shell の入口では listener の callback ごとに checkpoint が走り (HTML §8.1.4.4 の *clean up after running script*)、API の入口では外側の script が終わるまで走らない。shell の入口は 1 つの bracket の中で 3 種の event を発火する。listener の例外は report されて algorithm を止めない | `fe4a`: `fe4a-microtask-order-api`。`fe5`: `fe5-microtask-order-shell`。前提の事実 (§6 F4) が否定だった時の受け手は §6 の F4 の行 |
| EVENT × PRED | `submit` の listener が submitter を変える (name を消す、disabled にする、type を変える、form の外へ動かす) と、その後の step は変えた後の状態を読む: §4.10.22.4 (constructing the entry list) の step 5 (5.1 の entry の有無) と、§4.10.22.3 (form submission algorithm) の step 10-19 (`formmethod` 等の gate) は live に述語を読む | `fe4a`: `fe4a-submitter-disabled-in-submit-listener`。`fe4b`: `fe4b-submitter-retyped-in-submit-listener` |
| PATH × PRED | shell の activation は「kind が SubmitButton で、祖先に form がある」ではなく「submit button の述語が真で、form owner がある」で決まる (HTML §4.10.6 の activation behavior step 3)。default button は `form_owned_controls` の中で tree order の最初の submit button | `fe0`: `fe0-click-commandfor-button-no-submit`。`fe5`: `fe5-click-external-button`、`fe5-enter-default-button`、elidex-form の unit `fe5-unit-button-activation`、`fe5-unit-implicit-submission`、構造の `fe5-single-shell-activation-site` |
| NAV × CONTENT | 予約が運ぶのは、step 7-9 で確定した entry list (listener の `event.formData` への変更を含む) を step 26 の枝で serialize した resource である (Q4-d)。task が走るまでの間の DOM の変更は入らない。File の entry は `into_submission_entries` で engine-independent な値になってから driver に渡る (変換は Blob の bytes を複写せず、同じ `Arc` を共有する)。urlencoded の serialize は File の name だけを読むので、予約は Blob の bytes も VM の `ObjectId` も持たない。URL も plan の段で確定する (step 12-17 は plan の前。文書の URL は step 13 で読み、予約は絶対 URL を持つ。解析に失敗した送信は予約に触れない、Q4-d の 4) | `fe4b`: `fe4b-navigate-intent-entries`、`fe4b-dom-change-after-submit-not-in-intent`、`fe4b-post-body-urlencoded`、`fe4b-action-parse-failure-keeps-previous-plan`、`fe4b-document-url-read-at-step-13` の対照、構造の `fe4b-file-entry-shares-blob-bytes` (R1.3、L6) |
| NAV × FLAG | 交点なし。2 つの flag は plan to navigate の前に下りている (constructing は §4.10.22.4 step 8、firing は §4.10.22.3 step 5.7)。task は flag を読まない | — |
| NAV × EVENT | task は、積んだ script と、その microtask が終わった後に走る。`submit` / `formdata` の listener が form を外すと予約は作られない (§4.10.22.3 step 5.9 / 9)。予約の後、task の前に form が文書から外れても task は navigate する (cannot navigate の検査は §4.10.22.3 step 9 が最後で、plan to navigate の task の本体 (step 4.1-4.2) は再検査しない)。`submit` / `formdata` の listener が文書の URL を変える (`pushState`、fragment navigation) と、step 13-14 は変えた後の URL を読む (Q4-d の表)。listener の fragment navigation は form の navigation に置き換えられず、その entry は残る (Q4-c の 1。fragment の分は `fe4b` の前提の辺 (b) の後で成り立つ: engine の navigate の入口が呼び出しの中で適用し、口に入れない) | `fe4b`: `fe4b-intent-after-script-and-microtasks`、`fe4b-detach-after-plan-still-navigates`、`fe4b-document-url-read-at-step-13`、`fe4b-fragment-navigation-in-submit-listener`、旧経路の `fe4b-legacy-path-document-url-after-submit-listener`。`fe4a`: `fe4a-cannot-navigate-detach-in-submit`、`fe4a-cannot-navigate-detach-in-formdata` |
| NAV × PATH | どの入口 (requestSubmit / submit() / shell の入口) も同じ予約を通る。同じ form の 2 回目の送信は前の予約を置き換え、別の form の予約は残る。engine → shell の口は 1 つで、navigate の step 21 に届く (cross-document の) `location.assign` との前後は、呼び出しの順に依らず form の navigation が後に始まる (fragment への `location.assign` は辺 (b) の後は呼び出しの中で適用され、口に入らない: Q4-c の 1 / 2)。form の task の本体は engine の navigate の入口を呼ぶ (R1.10、Q4-c の 3): form の GET が fragment navigation に当たれば、入口が task の中で適用し、口に何も入らず、予約は消費され、先に始まった cross-document の navigation は口に残る。POST は documentResource を持つので当たらない。shell の入口 (`fe5`) は bracket の終わりで task を drain してから戻るので、intent は同じ turn の drain に載る。`fe4b` と `fe5` の間、shell の旧経路は予約を通らず同期に navigate する (§5.1)。その間も serialize と URL の式は elidex-form の同じ関数で、shell に 2 つ目は無い (Q4-d の 5)。driver と旧経路が読む文書の URL は同じ VM の値で、redirect した load の後も load された文書の URL である (`fe4b` の前提の辺 (a) の後で成り立つ) | `fe4b`: `fe4b-document-url-after-redirect`、旧経路の `fe4b-legacy-path-document-url-after-redirect`、`fe4b-same-form-twice-last-only`、`fe4b-two-forms-both-planned`、`fe4b-submit-then-location-assign`、`fe4b-location-assign-then-submit`、`fe4b-form-get-fragment-navigation`、`fe4b-location-assign-then-form-fragment`、`fe4b-two-forms-later-fragment`、`fe4b-post-fragment-not-same-document` (R1.10)、elidex-form の unit `fe4b-unit-planned-navigation-replace`、`fe4b-unit-submission-url`、構造の `fe4b-no-serialize-in-shell`。`fe5`: `fe5-click-intent-same-turn` |
| NAV × PRED | 交点なし。submitter の属性 (step 10-19) は予約を作る前に同期に読み終える (EVENT × PRED)。task は述語を読まない | — |

**reset との交点** (R1.1、PM 1751)。reset は 7 つ目の軸にしない: 送信の algorithm と状態を共有せず (entry list も
予約も読まない)、共有するのは機構だけである (marker の形、sink、列挙、shell の入口)。reset が単独で守ること:
「`reset()` の呼び出しが戻った時、`LockedForReset` は必ず下りている。書き手は `form_reset_method` だけ。`reset` を
発火する組み立ては sink の `fire_reset` の 1 つ」。6 つの軸それぞれとの交点:

| 交点 | 何が同時に成り立つ必要があるか (機構) | 守る slice / cell |
|---|---|---|
| RESET × CONTENT | reset は entry list を読まず、書かない。交わるのは control の値: `formdata` の listener の中の `form.reset()` は値を戻すが、list は step 5 で作り終えているので入らない (CONTENT × EVENT と同じ機構)。reset される control の列挙は、entry list の step 3 と同じ `form_owned_controls` | `fe2r`: `fe2r-reset-in-formdata-listener`。`fe1`: `fe1-reset-external-control`、`fe1-reset-external-output` |
| RESET × FLAG | 3 つの marker は別の component で、互いに読まない (Q2-i)。constructing / firing が立っている form の `reset()` は走り、locked for reset が立っている form の構築と送信は止まらない。locked for reset も form ごとなので、別の form の reset は妨げない。clone されず、despawn で消える | `fe2r`: `fe2r-reset-in-formdata-listener`、`fe2r-ctor-in-reset-listener`、`fe2r-other-form-ok`、`fe2r-clone-not-locked` |
| RESET × EVENT | marker は `reset` の listener が走る前に立ち、走り終えた後に下りる。cancel の出口でも、sink が error を返す出口でも下りる。listener の例外は report されて algorithm を止めない。listener からの `form.reset()` は step 1 で戻り、`reset` は 1 回だけ発火する | `fe2r`: `fe2r-reentrant-reset-returns`、`fe2r-flag-cleared-after-listener-throw`、`fe2r-flag-cleared-on-cancel`、`fe2r-reset-event-shape`、elidex-form の unit `fe2r-unit-flag-cleared-on-sink-error` |
| RESET × PATH | 入口は 2 つで、通る関数が違う: `reset()` の method は `form_reset_method` (flag を見る)、reset button の activation は `run_form_reset` (flag を見ない。仕様どおり)。`reset` の発火はどちらも同じ sink の `fire_reset`。`fe2r` から `fe5` の前まで、shell の経路は base のまま (自前の `DispatchEvent`、§5.1 の reset の経路の表)。`fe5` の後、shell の入口は `form_button_activation` の `Reset { form }` → `HostDriver::reset_form` の 1 か所 | `fe2r`: elidex-form の unit `fe2r-unit-run-form-reset-ignores-lock`、構造の `fe2r-single-marker-writer`。`fe5`: `fe5-click-reset-event`、`fe5-click-reset-listener-calls-reset`、構造の `fe5-no-legacy-reset-path` |
| RESET × PRED | reset する form は `form_button_activation` が form owner から決める (祖先の form を別に探さない)。reset される control は `form_owned_controls` のうち resettable なもの (要素の種類で絞る、Q1-e) | `fe1`: `fe1-reset-external-control`、`fe1-reset-resettable-by-element`。`fe5`: `fe5-click-external-reset-button`、elidex-form の unit `fe5-unit-button-activation` |
| RESET × NAV | 交点なし。仕様の reset は planned navigation に触れない: reset は予約を読まず、外さない。予約が運ぶ entry list は確定済みなので、予約の後の reset は送信内容を変えない (`fe4b-dom-change-after-submit-not-in-intent` と同じ機構) | — |

**`fe7` (textarea の wrapping transformation、D15) との交点** (R1.5、PM 1824 問1)。7 つ目の軸にしない: transformation は
「API value と `cols` と `wrap` から、step 5.10 が使う value を作る」1 つの algorithm で、flag も event も入口も予約も
持たない。単独で守ること: 「transformation の定義は `elidex-form-core` に 1 つ。当てるのは step 5.10 の読みだけで、API value
(`value` の getter、`textLength`、`maxlength` / `minlength` の判定) は変えない」。

| 交点 | 何が同時に成り立つ必要があるか (機構) | 守る slice / cell |
|---|---|---|
| WRAP × CONTENT | step 5.10 の textarea の枝は `collect_entry_list` の 1 か所で、`fe1` の後は API value を値とし、`fe7` がその 1 か所を transformation を当てた value に替える。`fe7` の前の値 (API value) は base と同じで、`fe1` は textarea の送信の値を変えない。dirty でない textarea の値は子の text に追従した後のもの (`fe1-textarea-child-text`) に transformation が掛かる | `fe7`: `fe7-textarea-wrap-hard`、`fe7-wrap-existing-linebreaks`、`fe7-wrap-child-text`、構造の `fe7-single-transformation-site` |
| WRAP × PATH | 入口ごとの分岐は無い: ctor、requestSubmit、shell の旧経路 (`fe5` まで) は同じ `collect_entry_list` を通るので、どの入口の送信にも同じ value が出る。`fe4b` の後、予約 (`PlannedNavigation`) が運ぶ resource も同じ値を serialize したもの | `fe7`: `fe7-textarea-wrap-hard` (ctor と requestSubmit の `formdata` の payload の両方で読む) |
| WRAP × EVENT | transformation は step 5 の中で当て終える。`formdata` の listener が `wrap` / `cols` を変えても、その構築の list は変わらない (CONTENT × EVENT と同じ機構) | 既存の `fe2-listener-dom-mutation-not-reflected` と同じ機構。`fe7` は cell を足さない |
| WRAP × 属性の変化 (reconciliation の umbrella) | `wrap` と `cols` を init の後に変えた時、次の送信は変えた後の状態で折る。`cols` は reconciler の腕が `fcs.cols` に写している (`reconciler.rs:316`。既定値 20)。`wrap` の状態を保存するか、読む時に属性から導くかは `fe7` の plan (§6 F15) が決めるが、どちらでも「init の時の写しが残る」ことは無い | `fe7`: `fe7-wrap-attr-dynamic`、`fe7-wrap-cols-default` |
| WRAP × `fe6` (dirname) | 交点なし。dirname の entry は textarea の entry の直後に付き、値 (directionality) は LF の挿入で変わらない (LF は方向を決める文字でない)。`fe6` と `fe7` はどちらが先でも cell の期待値が同じ。重なるのは `collect_entry_list` の隣り合う 2 か所 (step 5.10 と 5.11) | — (`fe6-dirname-textarea` は `wrap` 属性の無い textarea) |
| WRAP × DOMString の型 (`#11-dom-text-code-unit-fidelity`) | transformation の入出力は `DomString` (code unit の列) で、「1 行の文字数」を数える単位は `fe7` の plan が決める (§6 F15)。lossy な変換を transformation のために足さない (Q1-d の規則) | `fe7`: `fe7-wrap-non-bmp` (性質で書く: 孤立した surrogate を作らない) |
| WRAP × PRED | 交点なし (同じ機構)。form の外の textarea (`form` 属性) も `form_owned_controls` の列挙から同じ step 5.10 の枝に届き、同じ transformation が掛かる。transformation は submit button の述語も form owner も読まない | — (列挙は `fe1-external-select-textarea`、枝は `fe7-textarea-wrap-hard` が守る) |
| WRAP × FLAG / NAV / reset | 交点なし。marker も予約も読まない。reset は raw value を戻すだけで、transformation は保存した状態を持たない | — |

umbrella の外との交点。順序の辺は 3 つ置く: reconciliation の umbrella の Slice 1 → `fe1` (R1.3、L1) と、`fe4b` の前提の 2 つ
(R1.9、PM 1871。表の最後の 2 行)。ほかの行は辺を置かない (先に着地した方が作り、後の方が合わせる)。Slice 1 との組ごとの交点は、この表の後に分けて書く (R1.4):

| 相手 | 交点 | 扱い |
|---|---|---|
| IBP-sandbox N5 (`docs/plans/2026-09-ibp-sandbox-input.md:69-70`) | step 4 の flag の読みを、N5 は 2 つの経路それぞれに足す / 動かす計画。本 umbrella は読む場所を driver の 1 か所にする | Q4-e の契約 4 つ (architect r1 OQ-3)。N5 が pin した cell の期待値を変えるのは **`fe5`** である (R1.2、J20。R1 は `fe4a` と書いていた): C34 / C35 はどちらも shell の click から送信に入る経路の cell で、その経路は `fe5` まで base の `handle_form_submit` のまま (§5.1 の経路の表)。**C34** (parser が作った owner が `None` の form を `click` の listener が activation の前に外す → N5 の後は navigate しない。`createElement` の form を同じように外した場合は「まだ送信する」と pin している) は、`fe5` で shell の入口が driver を通ると、step 1 (form が connected でない → return) で後半の「まだ送信する」が「何も発火しない」に変わる (`fe5-click-detach-before-activation`)。**C35** (`submit` の listener が form を外しても送信する) は、同じく `fe5` で、step 5.9 により「`formdata` を発火せず、送信しない」に変わる (`fe5-click-detach-in-submit`)。`fe4a` / `fe4b` が変えるのは script の入口 (requestSubmit / `submit()`) だけで、N5 が requestSubmit に pin した C33 (forms flag で何も発火しない) とは期待値が同じ (`fe4a-sandbox-forms`)。N5 の memo 自身が step 1 / 5.9 / 9 を `#11-form-navigation` (A96) のものと書いている。N5 の持ち主への通知は `fe5` の landing (§7.4) |
| tree-model program の slice `tc` (`docs/plans/2026-11-tree-model-shadow-root-is-a-root-umbrella.md` §2 CHILD × FORM) | elidex-form の子の読み (base で 13 か所、§8 M18。`walk_form_descendants` と `collect_form_entities` を含む) が、host の shadow root を子として踏んで shadow tree に入る (下向き) | `fe1` は `walk_form_descendants` / `collect_form_entities` を削除し、`form_owned_controls` の walk を新しく書く。この walk は shadow tree に入らない (form owner は同じ tree の関係)。`fe1` が先なら `tc` の一覧から 2 つの関数の読みが消え、新しい walk は base の accessor のうち shadow root を踏まないものを使う (`fe1` の plan が名指す、§6 F2)。`tc` が先なら `fe1` は `tc` の accessor を使う。cell `fe1-shadow-tree-control-excluded` (host が form の子孫でも、その shadow tree の中の control は form の list に入らない) は `fe1` が持ち、`tc` の前後で期待値は同じ。深さの cap (`MAX_ANCESTOR_DEPTH`) で黙って打ち切る今の walk は使わない |
| tree-model program の slice `tf` (同 umbrella §2 UP-T × FORM、§5 の `tf` の行) | form association の climb を tree の climb にする (上向き): `find_form_ancestor`、`find_dialog_ancestor`、fieldset の disabled (`is_fieldset_disabled`)、option / optgroup (`is_option_disabled`)、select の祖先 | 本 umbrella はこれらの climb の中身に触れない: 前向きの読みは `resolve_form_owner` 経由だけ (Q1-e の契約 (ii)) で、`find_form_ancestor` の呼び出しを増やさない。**増える climb は 1 つ** (R1.4。R1.3 までは「`tf` の書き換えの対象は増えない」と書いていたが、D5 の datalist の祖先の読みを数えていなかった): `fe1` の `has_datalist_ancestor` (NEW、Q1-i)。この climb は最初から同じ tree の中だけをたどる形で書く (shadow root で止まる。`find_option_index_in_tree` の形、Q1-i。R1.5、A2-3): `tf` が直す対象 (shadow root をまたぐ climb) ではなく、`tf` の一覧に足すものは無い。`tf` が先に着地して tree の climb の accessor を置いていれば、`fe1` はそれで書く (§6 F18)。cell `fe1-datalist-ancestor` は shadow tree をまたがない形で書くので、`tf` の前後で期待値は同じ。step 11 の dialog (`fe4a`) は既存の `find_dialog_ancestor` を呼ぶ。本 umbrella の cell は、shadow tree をまたぐ上向きの climb に依らない形で書く (control を shadow tree の中に置くのは上の `fe1-shadow-tree-control-excluded` だけで、これは下向きの walk が決める) ので、`tf` の前後で期待値は同じ。form-owner slot の trigger の記録は `tf` の plan が行う (tree-model umbrella §7.1 の `#11-form-owner-ecs-component` の行)。本 umbrella は `fe1` の landing で slot の本文を直すだけ (§7.4) |
| `#11-form-owner-ecs-component` | 前向きの解決 | §1.6、Q1-e の契約 3 つ |
| canonical-focus の A2c (`#11-vm-host-synthetic-dom-event-dispatch`、`dependency-order.md` X23 の左端) | A2c は VM の `focus()` が `focusing_steps` を走らせるために、「engine に依らない steps + VM の中の dispatch」と「shell の入口から engine の steps を呼ぶ道」を要る。`fe2` はその最初の実装 (VM が実装した sink を通して UA の event object を作り dispatch する)、`fe5` は「shell の入口 → `HostDriver` の入口 + bracket → VM の sink」を作る | architect r1 R-2。VM の中で UA の event を作って dispatch する道と、shell の入口から engine の steps を呼ぶ道は、`fe2` / `fe5` が作るものを A2c が使う (A2c が先に着地した場合は逆)。sink の trait は steps ごとに別でよい (`FormEventSink` と `FocusEventSink`)。揃えるのは VM の中の dispatch の道と shell からの入口の形で、focus 専用・form 専用の 2 つ目の形を作らない |
| `#11-dom-text-code-unit-fidelity` の PR 1 (DOM-Codex。**#948 `87e08848` で着地済み**、R1.3 の L8。R1.2 までは未 merge の branch として書いていた) | その PR は `FormDataEntry.value` (`submit.rs:276`) と `FormControlState.value` (`elidex-form-core` `lib.rs:382`) を `elidex_plugin::DomString` に替えた。続く X38 V (#996 `e4a347f6`、base に在る。R1.4) が属性の値の共有 API を同じ型にした: `Attributes` の `get` は `Option<&DomString>`、`EcsDom::get_attribute` は `Option<DomString>`、`FormControlState.name` と `FormDataEntry.name` は `DomString`、`form_owner` と `FormSubmission::Dialog.result` は `Option<DomString>` (§8 M41)。`fe1` は同じ struct と同じ関数を書き換える | `EntryValue::String(elidex_plugin::DomString)` で書く (Q1-d)。step 5.10 の読みの出発点は base と同じ `fcs.api_value()` (`elidex-form-core` `text_value.rs`。textarea は `fe7` がそこに wrapping transformation を当てる、D15)。lossy な変換は base に在る名前の付いた 1 つ `DomString::to_scalar` だけを使い、新しい変換を作らない: base の `populate_form_data_from_form` は VM の文字列に intern する所で、name と value の両方にそれを呼んでいる (`form_data.rs:243-244`)。属性の値を読む所 (step 5.5 の name、step 5.7 の `value` 属性、step 5.9 の照合、`form` 属性と id の照合) は `DomString` のまま扱い、`to_scalar` を通した値を照合や書き戻しに使わない (X38 V の移行メモの規則)。`fe1` がこの関数を書き換える時に、code unit を保つ道 (textarea の `value` getter が使う `intern_utf16`) に替えられるかは `fe1` の plan が確かめる (§6 F16)。その PR は型のほかに 2 つを変えた (R1.2 の J25 を着地の事実に直した): reconciler が子の挿入・削除・text の変更で `sync_child_text` を呼び、textarea の値と default value を子の text に追従させる (§7.2 H14 の前提は無くなった)。option の値は `option_value_string` の 1 つから作り、option の表示の label を子の text / `label` 属性の変更で更新する (`refresh_ancestor_labels`)。step 5.6 / 5.10 が読む場所 (`fcs.options[]`、`fcs.value`) は変わっていないので、`fe1` の読み手の形は R1.2 と同じ |
| form derived-state reconciliation (`docs/plans/2026-07-form-derived-state-reconciliation.md`、L3。Slice 0a / 0b は着地済み、Slice 1 は未着地: §8 M40) | disabled の pull の述語 `is_effectively_disabled` (planned) と、push / `fcs.disabled` の片づけ | Q1-g。**順序の辺: Slice 1 → `fe1`** (R1.3、L1)。述語を作るのも、step 5.1 の読み手 (その umbrella の §4.1 の `collect_control_entry` の行) と constraint validation の候補の判定 (`is_constraint_validation_candidate` の手書きの OR。同じ audit の `validation/mod.rs` の行) を `:disabled` と同じ PR で述語に替えるのも Slice 1 である (R1.4、PM 1767 (B): 候補の判定は、その umbrella の本文では Slice 2 の collapse。R1.3 は `fe3` が行うと書いていた)。`fe1` は新しい `collect_entry_list` で同じ述語の読みを保ち、`fe3` は候補の判定の関数に触れない。組ごとの交点と cell は下の表。その umbrella の本文の直し (§4.1 / §6 / §8 の行) は、本 umbrella が要る入力として §7.4 に書く |
| `#11-ecs-component-write-capability` の program (L3。PM 1407 の裁定: 書き込みは component を定義する crate の意味のある操作を通し、最終形は可視性) と `#11-form-state-script-write-no-redraw` | 本 umbrella が足す 4 つの component (marker 3 つと `PlannedNavigation`) の single writer。`fe2r` / `fe5` が動かす reset の入口 (後者の slot が site に挙げる `form.reset()` の VM の経路) | R1.2、J21。4 つの型は elidex-form の外に公開しない (Q2-b): 裁定の最終形を最初から満たし、trip-wire の allowlist に行を足さない。検査は slice ごとの構造の cell (`fe2-marker-not-public`、`fe2r-single-marker-writer`、`fe4a-marker-not-public`、`fe4b-plan-not-public`) で、compile-fail で証明する形はその program が決めたものに後から合わせる (受け手は同 slot)。`FormControlState` の書き込みは本 umbrella では増えない: reset の書き手は `reset_form` (elidex-form) のままで、`fe2r` の後は VM host が、`fe5` の後は shell が、それを直接呼ばなくなる。版の合図 (`rev_version`) を足すのはその program で、本 umbrella は site の一覧を直す landing item を出す (§7.4 の `fe2r` / `fe5`) |
| X35 の PR-2 / X36 の slice 2 (`dependency-order.md`、`docs/plans/2026-12-webcrypto-in-parallel-umbrella.md`、`docs/plans/2026-12-nested-document-visibility-changes.md`) | 文書ごとの task の持ち方 (`pending_tasks` の variant、破棄で document の task を捨てる) | Q4-c の 4。`fe4b` は variant を 1 つ足すだけで、queue も破棄の処理も足さない。X36 の slice 1 は #954 で着地済み: 文書の entity の component (`DocumentVisibility`、`NavigableDocument`) は `fe4a` の `is_fully_active` の置き場の第一候補 (Q4-h、§6 F5) |
| `:dir()` (`elidex-css` の selector の照合。入れる単位はまだ無い。rendering、L1) と `dir` 属性の hint (`elidex-dom-compat` `presentational.rs:401` の `push_dir_attr`) | 要素の directionality の定義 (`fe6`)。読み手は 3 つ: step 5.11 (`elidex-form`)、`:dir()`、`dir` の hint | PM 1837 (architect の裁定 r1、`dependency-order.md` v58 の X42 の契約 (6))。**定義は 1 つ**で、置き場は 3 条件を満たす crate: (i) 3 つの読み手の全部から、依存の向きを逆にせずに届く (ii) algorithm の入力の型が見える (iii) engine に依らない。当てはめでは `elidex-form-core` (§7.3 Q-g)。`push_dir_attr` の `auto` の枝 (子孫の text を集めて最初の strong な文字を見る独自の実装) は、`fe6` の同じ PR で同じ定義を呼ぶ形に替える。`:dir()` を入れる単位は定義を持たず、これを呼ぶ。辺は無い (`:dir()` の単位がまだ無い) |
| VM stack safety guard (`#11-vm-call-depth-guard`、`docs/plans/2026-11-vm-stack-safety-guard.md`) | listener から同じ algorithm に再入する経路の深さ | §3.1。flag が閉じない再入は guard が受ける。sink 経由の新しい native → JS の入口が guard の check 点 CP-1 (`VmInner::with_call_mode`) を通ることは `fe2` / `fe2r` / `fe3` / `fe4a` の plan の確認事項 (§6 F9) |
| `#11-constraint-validation-candidate-coverage` (PM 1787、L3。R1.4) | `FormControlKind` の `is_submittable` (entry の構築と候補の判定が共有する filter)、datalist の祖先の事実 | §1.6 の行、Q1-j。`fe1` の後、`is_submittable` は §4.10.2 の category の判定 (button を含む) で、entry の構築の step 3 と候補の判定の両方が読む。button の除外は候補の判定の中の明示の 1 行 (slot ID 付き) になり、候補の判定の答えは変わらない。datalist の祖先の関数は 1 つ (`has_datalist_ancestor` (NEW))。候補の判定の中身 (submit button、datalist) を直すのはその slot |
| select の作業の単位 (`#11-select-value-split-sot` の単位。`#11-select-single-entry-list`、`#11-select-required-placeholder-validity` を束ねる。PM 1774、PM 1824 問2。plan はまだ無い) | step 5.6 の読み。`fe1` は `collect_entry_list` に select の枝を 2 つ置き、どちらも base の読みの写しである (slot ID の comment を運ぶ): single は `fcs.api_value()` の entry を 1 つ、multiple は `fcs.options[]` の `selected` と `disabled` (init の時の写し)。R1.5a: R1.5 は multiple の枝が `is_option_disabled` を読むとしていた | Q1-h。辺は足さない: その単位は PM 1774 で本 umbrella と reconciliation の Slice 1 の後に置かれている。その単位が step 5.6 を 1 つの枝にする時、書き換える場所は `collect_entry_list` の select の 1 か所で、selectedness の書き手 (init の step 5.1.1、reset algorithm、`size` / `multiple` の attribute change steps、`select_option`、display size の導出) を同じ単位で入れる。本 umbrella の cell は select について「仕様と base が一致する場合」だけを pin し (`fe1-select-single-preserved`、`fe1-select-multiple-entries`、`fe1-select-disabled-option`、`fe1-select-optgroup-disabled`)、base の欠陥 (D16、写しの古さ) を期待値に固定しない: その単位が 1 つの枝にし、option の disabled の読みを述語に替えた時に、本 umbrella の cell の期待値は変わらない。渡す入力は §7.4 |
| redirect の PR (branch `nav-redirect-document-url`、L3。slot は無い: PM 1871。plan はその PR のもの) | cross-document の commit の所が書く文書の URL。`fe4b` の driver (sink の `document_url`) と旧経路 (engine の `current_url()`) が読む値の書き手 | **順序の辺: redirect の PR → `fe4b`** (§5.1 の辺 (a))。`fe4a` の merge もこの着地を待つ (PM 1871 の訂正、12-19、§5.1)。(b) の slice もこの PR の着地を待つ (R1.10: 入口は step 16 を文書の URL と比べるので、URL が誤っていれば判定が誤る)。`fe4b` は commit の所に触れない。redirect の後の値そのものはその PR の test、送信がその値を読むことは `fe4b` の cell (`fe4b-document-url-after-redirect`、`fe4b-legacy-path-document-url-after-redirect`) |
| `#11-script-fragment-navigation-synchronous-url` の program (PM 1871、PM 1879。L3。自分の umbrella を持つ。`dependency-order.md` の X43) のうち、engine の側の起点について不変条件を供給する slice | engine の navigate の入口: 口の書き手の全部が通り、step 16 を口に書く前に決め、fragment navigation を呼び出しの中で適用する (文書の URL と entry が同期に変わる)。`fe4b` の側で依るもの: step 13 の読み、口の 1 枠の意味、form の task が呼ぶ入口、drain した要求を shell が決め直さないこと (Q4-c の 1、Q4-d の 4 / 5) | **順序の辺: redirect の PR → その slice → `fe4b`** (§5.1 の辺 (b))。`fe4a` の merge もその slice の着地を待つ (program の全体は待たない。PM 1871 の訂正、12-19。PM 1879、§5.1)。`fe4b` は `location.*` の経路にも、入口の中の判定にも、shell の step 16 の枝にも触れない: form の task の本体が入口を呼び、documentResource を渡すだけである。入口と同期の適用そのものはその program の test、form との組は `fe4b` の cell (`fe4b-fragment-navigation-in-submit-listener`、`fe4b-form-get-fragment-navigation`、`fe4b-location-assign-then-form-fragment`、`fe4b-two-forms-later-fragment`、`fe4b-post-fragment-not-same-document`) |

**reconciliation の Slice 1 との交点** (R1.4、PM 1767 (B)。R1.5 で 2 行足した)。Slice 1 が替えるもの 3 つ (`:disabled` / `:enabled`、step 5.1 の
読み手、候補の判定) と、本 umbrella の slice が置き換える / 移す / 足すものとの組。Slice 1 は本 umbrella の slice では
ないので、Slice 1 の側の red cell はその per-PR plan が持つ (本 umbrella が要る入力は §7.4)。

| 交点 | 何が同時に成り立つ必要があるか | 守る slice / cell |
|---|---|---|
| Slice 1 の step 5.1 の読み手 × `fe1` の置き換え | Slice 1 は base の `collect_control_entry` の中の読みを述語に替える。`fe1` はその関数を `collect_entry_list` に置き換え、step 5.1 の disabled を同じ述語で読む。置き換えの前後で、disabled を読む 6 つの cell の答えが変わらない | `fe1`: `fe1-fieldset-disabled-dynamic` から `fe1-disabled-pseudo-entry-agree` (pin。Slice 1 の後は既に緑、§5.3) |
| Slice 1 の step 5.1 × `fe1` の submitter (D17) | Slice 1 の後も、base の navigation の経路は submitter を step 5.1 の外で足す (`build_form_submission` の末尾追加は述語を読まない)。Slice 1 はこの末尾追加に触れない: 閉じるのは `fe1` で、submitter が step 5.1 を通るようになった時に、fieldset 由来の disabled も同じ述語で除かれる | `fe1`: `fe1-submitter-disabled`、`fe1-nav-disabled-submitter-no-entry` |
| Slice 1 の step 5.1 × Slice 1 の候補の判定 (1 つの送信の中の disabled) | 同じ control について「entry が入るか」と「候補か」が同じ disabled の答えを使う。片方だけが述語を読む release は無い (同じ PR)。fieldset の disabled を外した `required` で空の control は、候補に戻り、`invalid` が飛んで送信されない | Slice 1 の cell (本 umbrella が要る入力、§7.4 の (2))。`fe3`: `fe3-fieldset-undisabled-candidate` (pin) |
| Slice 1 の候補の判定 × `fe3` の移設 | `fe3` は列挙 (`form_owned_controls`) と順序と発火の口を elidex-form に移し、候補の判定は `is_constraint_validation_candidate` をそのまま呼ぶ。関数の中の disabled の読みを `fe3` は変えず、2 つ目の候補の判定も作らない。form の外の control (`form` 属性) が候補として数えられるようになるのは `fe3` の列挙の変更で、disabled の答えとは独立 | `fe3`: `fe3-fieldset-undisabled-candidate`、`fe3-element-not-candidate`、`fe3-validate-external-control` |
| Slice 1 の `:disabled` × `fe5` の activation | activation behavior の step 1 と default button は同じ述語を読む。`:disabled` に match する button は click で送信せず、default button にもならない | `fe5`: `fe5-click-fieldset-disabled-button`、`fe5-enter-default-button-disabled` |
| Slice 1 の `:disabled` × shell の click の入口 (Slice 1 の着地から `fe5` の前まで。R1.5、A2-6) | shell の click の handler は kind を読む前に保存した `fcs.disabled` で gate する (`event_handlers.rs:131` の `.filter(\|fcs\| !fcs.disabled)`)。Slice 1 の後、init の時に disabled だった fieldset の disabled を外すと、その中の submit button は `:disabled` に match せず (pull)、script の送信では entry も入るが、click では送信されない (保存した値が true のまま、§8 M16)。base は「greyed で、click しても送信しない」で揃っていた: 「greyed でないのに click が効かない」は Slice 1 が新しく作る割れである。向きは「送信されない」側で、validation を通らない送信や greyed なのに送信される release ではない。閉じるのは `fe5` (activation behavior の step 1 が述語を読む)。それまでの扱い (Slice 1 が shell のこの 1 つの読みを同じ PR で述語に替えるか、割れを名指して `#11-shell-effective-disabled-predicate-adoption` に書くか) は Slice 1 の plan が決める: 本 umbrella が要る入力として §7.4 の (6) に書く | Slice 1 の plan (§7.4 の (6))。`fe5`: `fe5-click-fieldset-disabled-button` (後半の「後から fieldset の disabled を外して click → 送信される」が `fe5` で閉じる) |
| Slice 1 の候補の判定 × `fe1` の button の条件 (R1.5、Q1-j) | Slice 1 は `is_constraint_validation_candidate` の disabled の読み 2 つを替え、`fe1` は同じ関数に「button の kind は候補でない」の明示の 1 行を足す。別の行で、順は辺のとおり Slice 1 が先。どちらも候補の判定の答えを button について変えない | `fe1`: `fe1-submittable-is-category`、`fe1-button-kinds-not-candidates` (R1.6: 挙動の pin) |
| Slice 1 の候補の判定 × `fe1` の datalist の除外 | step 5.1 の datalist の条件 (`fe1`) と、候補の判定の datalist の条件 (`#11-constraint-validation-candidate-coverage`。Slice 1 は足さない) は別の時期に入る。間の状態は「entry は作らない / 候補のまま」で、`invalid` が飛んで送信が止まる向き (base と同じ)。validation を通らずに送信される向きにはならない | 交点の cell は置かない (候補の側の期待値はその slot のもの)。`fe1-datalist-ancestor` は entry だけを見る |

## §3. Spec coverage map

umbrella なので全 slice の和を載せる。breadth は SPLIT-DEFAULT を超えるが、10 の slice に分けてある (§5)。
各 per-PR plan は自分の行だけの §3 を持つ。各 per-PR plan は、新しく作る関数 (本 memo で (NEW) を付けたもの) と
spec の step の対応を §3 の Touch の列に書き、同じ対応を関数の docstring に書く (step の適用条件まで。CLAUDE.md
「Spec citation」の code comment の項)。

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 1-2, 8 | constructing の flag: 立っている → null / 立てる / 下ろす | `construct_entry_list` (NEW)、marker (`fe2`) | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 3 | form owner が form の submittable を tree order で | `form_owned_controls` (NEW。列挙は listed で、step 3 は submittable で絞る: Q1-e)、submittable は `is_submittable` (下の §4.10.2 の行、Q1-j) (`fe1`) | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 5.1 | datalist 祖先 / disabled (自分の属性・fieldset、付ける向きと外す向き。submitter にも掛かる) / button で submitter でない / 未 check の checkbox・radio | `collect_entry_list` (NEW)、`has_datalist_ancestor` (NEW、Q1-i)、`is_effectively_disabled` (planned: reconciliation の Slice 1、Q1-g) (`fe1`) | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 5.2 | Image Button | 分岐を足さない (`#11-input-image-state`) | ✗ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 5.3 | form-associated custom element | 到達しない (`#11-element-internals`) | ✗ | no |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 5.4-5.5 | name が無い・空 → continue | `collect_entry_list` (`fe1`) | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 5.6 | select: selected で disabled でない option ごと (disabled は §4.10.10 の定義、下の行)。single / multiple を分けない | `collect_entry_list` (`fe1`): select の 2 つの枝は base の読みの写し。multiple の select は option ごと (disabled は init の時の写し `fcs.options[].disabled`。slot ID `#11-select-value-split-sot` の comment)。single の select は `fcs.api_value()` の entry を 1 つ (slot ID `#11-select-single-entry-list` の comment)。1 つの枝にすること、disabled を述語で読むことは select の作業の単位 (Q1-h、PM 1824 問2、R1.5a) | ✗ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 5.7 | checkbox / radio: value 属性、無ければ "on" | `collect_entry_list` (既存の挙動を保つ) | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 5.8 | file: 5.8.1 空の File / 5.8.2 選ばれた file | 5.8.1 は `EntryValue::File` (NEW) (`fe1`)、5.8.2 は `#11-input-file-shell-staging` | ✗ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 5.9 | hidden で name が `_charset_` (ASCII case-insensitive) | `collect_entry_list` (`fe1`) | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 5.10 | それ以外: field の value (textarea は下の §4.10.11 の行) | `collect_entry_list` (`fe1`) | ✓ | yes |
| WHATWG HTML §4.10.11 The textarea element | value、textarea wrapping transformation step 1 | `wrap` が Hard: 各行が cols 文字以下になるよう LF を入れる / それ以外: API value のまま | step 5.10 が読む textarea の value の関数 (名前と置き場は `fe7` の plan。`elidex-form-core` の `api_value` の隣) (`fe7`、D15。`fe1` の後 `fe7` の前は base と同じく API value) | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 5.11 | dirname あり・空でない・auto-directionality form-associated element | `collect_entry_list` + `directionality` (NEW) (`fe6`) | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 6-7, 9 | FormData を作る / `formdata` を発火 / clone を返す | `FormEventSink::fire_formdata` (NEW) (`fe2`) | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | create an entry | 文字列 / File / File でない Blob / filename あり | 既存の `form_data.rs` の `build_entry` (触らない) | ✓ | yes |
| WHATWG XHR §4 Interface FormData | ctor step 1.1 | submitter が submit button でない → TypeError / form owner が違う → NotFoundError | `native_form_data_constructor` (`fe1`) | ✓ | yes |
| WHATWG XHR §4 Interface FormData | ctor step 1.2-1.4 | list が null → InvalidStateError / list を this に置く | 同 (`fe2`) | ✓ | yes |
| Web IDL §3.6 Overload resolution algorithm | 引数の数と optional の扱い | form: undefined = 省略 (optional な引数の「missing」) / 引数の変換は form の有無の判定 (ctor の step 1) より先 | 同 (`fe1`) | ✓ | yes |
| Web IDL §3.2.15 Interface types | interface 型への変換 | form: null・form でない object → TypeError。submitter: HTMLElement でない object → TypeError | 同 (`fe1`) | ✓ | yes |
| Web IDL §3.2.20 Nullable types — T? | nullable な型への変換 | submitter (`HTMLElement?`): null・undefined → null | 同 (`fe1`) | ✓ | yes |
| WHATWG HTML §4.10.3 The form element | requestSubmit step 1-3 | submitter の検査 / 無ければ form 自身 / submit | `native_form_request_submit` (`fe4a` で driver へ) | ✓ | yes |
| WHATWG HTML §4.10.3 The form element | submit() | submitted from submit() = true | `native_form_submit` (`fe4a`) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | step 1, 5.9, 9 | cannot navigate (§4.6.5: 文書が fully active でない / form が connected でない) | `submit_form` (NEW) + `cannot_navigate` (NEW) + `is_fully_active` (NEW、Q4-h) (`fe4a`) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | step 2 | constructing の flag → return | `submit_form` (`fe4a`。requestSubmit の分も `fe4a`: R1.2、J1) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | step 3-4 | sandboxed forms flag → return | `submit_form`、出所は Q4-e (`fe4a`) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | step 5.1-5.2, 5.4.1, 5.7 | firing の flag | `submit_form` + marker (`fe4a`) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | step 5.3 | user validity を true に | state が無い (§7.2 H5) | ✗ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | step 5.4 | no-validate state / interactive validation が negative | `submit_form` → `interactively_validate_constraints` (NEW) (`fe3`、`fe4a`) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | step 5.5-5.8 | SubmitEvent (submitter は form 自身なら null) / cancel → return | `FormEventSink::fire_submit` (NEW) (`fe4a`) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | step 6 | encoding を選ぶ | UTF-8 固定 (`#11-form-navigation`、Q1-f) | ✗ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | step 7-8 | entry list を構築 | `submit_form` → `construct_entry_list` (`fe4a`) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | step 10-11 | method / dialog (祖先の dialog なし → return、result、close) | 既存の `build_form_submission` の前半 + `FormEventSink::close_dialog` (NEW) (`fe4a`)。step 11.4 の image は `#11-input-image-state` | ✗ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | step 12-26 | action / enctype / target / scheme の表: http(s) の GET → Mutate action URL / POST → Submit as entity body (enctype ごと) / 他の scheme | step 12-17 は elidex-form の driver が plan の段の前に仕様の順で行う (`fe4b`、Q4-d の 4。R1.7): step 12 は `formaction` 属性が在れば空でも使う、step 13-14 の文書の URL は driver が step 13 で sink の `document_url` から読む、step 15 の失敗は予約に触れずに return、step 16 の scheme が表の行を選ぶ、step 17 は submitter の `formenctype` を読み state に正規化する。base との差 4 つ (空の `formaction`、生の `enctype`、空の query の `?`、POST の fragment) は `fe4b` が直す。step 26 の http(s) の行の serialize (urlencoded) も driver (base の shell の tail から移す。serializer の中身は変えない)。step 14 の base と encoding は `#11-document-base-url`。step 18-25、multipart / text/plain、表の他の scheme の行は `#11-form-navigation` | ✗ | yes |
| WHATWG HTML §4.10.19.6 Form submission attributes | action、enctype (R1.7) | action: submit button で `formaction` 属性あり (空を含む) → その値 / form owner の `action` あり → その値 / 空文字列。enctype: submit button で `formenctype` 属性あり → その state (invalid → urlencoded) / form owner の `enctype` の state (missing・invalid → urlencoded) | driver の step 12 と step 17 (`fe4b`、Q4-d の 4。base の `build_form_submission` の step 12 の式と `read_form_attrs` の enctype の読みを直す) | ✓ | yes |
| WHATWG HTML §2.4.2 Parsing URLs | encoding-parse a URL (R1.7) | base は document の base URL、encoding は document の character encoding / 失敗を返す | driver の step 14 は、step 13 で読んだ文書の URL を base に、UTF-8 で解析する (`fe4b`)。document base URL と文書の encoding (submitter の node document が form の文書と違う場合を含む) は `#11-document-base-url` | ✗ | yes |
| WHATWG HTML §4.10.22.6 Converting an entry list to a list of name-value pairs | step 1-3 | step 2.1 / 2.3: name と value の改行を CRLF に / step 2.2: File → name | 既存の `encode_form_urlencoded` (`fe1`: `EntryValue` を受ける形になる時に File は name を読む。`fe4b`: 呼ぶ場所が driver に移る)。step 2.1 / 2.3 は `#11-form-urlencoded-crlf` (Trigger は `fe4b` の着地、PM 1842。入れない理由は Q4-d の 1) | ✗ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | plan to navigate step 1-5 | 前の予約あり → queue から外す / element task を queue / 予約を置く。task: 予約を null に → navigate | `PlannedNavigation` (NEW)、`take_planned_navigation` (NEW)、`FormEventSink::queue_planned_navigation` (NEW)、`PendingTask::FormNavigation` (NEW) (`fe4b`)。postResource は Q4-d の resource が運ぶ。step 1-2 の referrerPolicy (noreferrer) は `#11-form-navigation` | ✗ | yes |
| WHATWG HTML §8.1.7.2 Queuing tasks | queue an element task | form の relevant global の task | 既存の `pending_tasks` に variant 1 つ (`fe4b`)。task source ごとの queue は作らない (X35 と同じ) | ✓ | no |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate step 21 | 同じ navigable の ongoing navigation を置き換える (後に始めた方が勝つ) | 既存の 1 枠の口 `pending_navigation` (意味は変えない。入るのは step 21 に届く navigation だけ: engine の navigate の入口、前提の program、Q4-c の 1。`fe4b` は `NavigationRequest` に form に依らない POST の body を足す) | ✗ | yes |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate step 16 (R1.7) | documentResource が null・response が null・URL が fragment を除いて等しい・fragment が non-null の全部 → fragment への navigate / それ以外 → load | engine の navigate の入口が、口に書く前に 4 条件を評価する (前提の program `#11-script-fragment-navigation-synchronous-url` の slice、PM 1879。その後、shell は drain した要求について決め直さない)。`fe4b` は form の task の本体から入口を呼び、POST の body を documentResource として渡す (Q4-c の 3、Q4-d の 5: POST は same-document にならず、GET は当たり得る)。R1.7 の「app-mode の `navigate` に条件を入れる」は取り下げた (R1.10) | ✗ | yes |
| WHATWG HTML §7.5.10 Destroying documents | destroy a document step 5 | その document の task を走らせずに取り除く | X35 の PR-2 の破棄の処理 (本 umbrella は足さない)。それまでは pipeline の置き換えで queue ごと捨てられ、task は走らない (`fe4b`、Q4-c の 3。保留される task の定義は §8.1.7.1 の runnable) | ✗ | no |
| WHATWG HTML §4.10.22.2 Implicit submission | default button / blocking field の数 | default button が disabled でない → click / submit button なし・blocking ≤1 → form 自身から / それ以外は何もしない | `default_button` (NEW)、`blocks_implicit_submission` (NEW)、`implicit_submission` (NEW) (elidex-form)。shell の Enter の腕はその結果を実行する (`fe5`) | ✓ | yes |
| WHATWG HTML §4.10.6 The button element | submit button の定義、type getter step 1-5、activation behavior step 1-3 | Submit 状態 / Auto で command・commandfor なし・親が select でない / それ以外 | `is_submit_button`、`native_button_get_type` (`fe0`)、`form_button_activation` (NEW、step 1-3) を shell の 1 か所が呼ぶ (`fe5`)。step 4-6 (command、popover) は範囲外 (§1.5) | ✗ | yes |
| WHATWG HTML §4.10.5 The input element | activation behavior step 1-2 | mutable でない → return / input activation behavior を走らせる | `form_button_activation` (`fe5`、Q4-g)。step 3-4 (popover target) は範囲外 | ✗ | yes |
| WHATWG HTML §4.10.5.1.18 Submit Button state (type=submit) | input activation behavior step 1-3、optional value | form owner なし → return / fully active でない → return / submit。optional value は `value` 属性か null | `form_button_activation` (`fe5`)。optional value を読むのは step 11.5 の dialog の result だけ (既存の `submit_button_attr`)。entry の値は step 5.10 (`fe1`、Q1-i) | ✓ | yes |
| WHATWG HTML §4.10.5.1.20 Reset Button state (type=reset) | input activation behavior step 1-3、Constraint validation の文 | form owner なし → return / fully active でない → return / reset。barred | `form_button_activation` (`fe5`)。barred は `is_constraint_validation_candidate` の button の明示の条件 (`fe1`、Q1-j) | ✓ | yes |
| WHATWG HTML §4.10.5.1.21 Button state (type=button) | Constraint validation の文 | input activation behavior なし。barred | 同上 (`fe1`、`fe5`) | ✓ | yes |
| WHATWG DOM §2.9 Dispatching events | dispatch step 6.4-6.5 (target)、6.9.6.1 / 6.9.8.2 (祖先)、12.1 | click で activationTarget を決め、cancel されなければ activation behavior を走らせる | 触らない。機構は `#11-element-lifecycle-hooks` (P1) に hand-off (Q4-g)。`fe5` は shell の 1 か所から同じ関数を呼ぶ | ✗ | yes |
| WHATWG HTML §4.10.10 The option element | option の disabled | 自分の `disabled` 属性 / 祖先の optgroup の `disabled` | 既存の `is_option_disabled` (`elidex-dom-api`)。step 5.6 がこれを読むのは select の作業の単位 (R1.5a。`fe1` は base の写しの読みを保つ、Q1-h) | ✓ | yes |
| WHATWG HTML §4.10.21.3 The constraint validation API | check validity steps、report validity steps | 候補でない → true / 満たす → true / 満たさない → `invalid` を発火して false (report は cancel されなければ報告) | `check_validity` (NEW)、`report_validity` (NEW) (elidex-form、`fe3`)。報告は `#11-validation-ui` | ✗ | yes |
| WHATWG HTML §4.10.2 Categories | listed elements | `form` 属性を持てる kind (button、fieldset、input、object、output、select、textarea) / それ以外 (meter、progress 等) | `is_listed` (NEW。核は tag を取り、`(dom, entity)` の形は wrapper: R1.7) を、`from_element` の `form_owner` の初期化 1 か所 (核を呼ぶ)、reconciler の `"form"` の腕、`form_owned_controls` が読む (`fe1`、Q1-e)。fieldset と object は listed だが `FormControlState` を持たず、`form_owner` の書き手が無い (§1.6 の既知の差。form-owner の slot の facet)。form-associated custom element は `#11-element-internals` | ✗ | no |
| WHATWG HTML §4.10.2 Categories | resettable elements | input (全状態)、output、select、textarea → resettable。button、fieldset、object → 違う | `is_resettable` (NEW。核は tag を取る: R1.7)。要素の種類で判定し、kind では判定しない (`fe1`、Q1-e)。form-associated custom element は `#11-element-internals` | ✗ | no |
| WHATWG HTML §4.10.2 Categories | submittable elements | button / input / select / textarea → submittable。それ以外 (output、meter 等) → 違う | `FormControlKind` の `is_submittable` を唯一の判定にし、button の kind を含める (`fe1`、Q1-j)。form-associated custom element は `#11-element-internals` | ✗ | no |
| WHATWG HTML §4.10.6 The button element | Constraint validation の文 | submit button でない → barred / submit button → 候補になり得る | `is_constraint_validation_candidate` に「button の kind は候補でない」を明示の条件として出す (`fe1`、Q1-j。答えは base と同じで、submit button も落としたまま)。submit button を候補に戻すのは `#11-constraint-validation-candidate-coverage` | ✗ | yes |
| WHATWG HTML §4.10.21.2 Constraint validation | statically validate step 1-7、interactively validate step 1-4 | 先に集めてから発火 / cancel された invalid は未処理 list に入らない | `statically_validate_constraints` (NEW) (`fe3`) | ✓ | yes |
| WHATWG HTML §4.10.23 Resetting a form | reset step 2 | form owner が form の resettable | `reset_form` の列挙を `form_owned_controls` に替え、`is_resettable` で絞る (`fe1`、Q1-e) | ✓ | yes |
| WHATWG HTML §4.10.23 Resetting a form | reset step 1 | `reset` (bubbles、cancelable) を発火: cancel された → 何もしない / されない → step 2 | `run_form_reset` (NEW)、sink の `fire_reset` (NEW) (`fe2r`)。shell の reset button の入口は `HostDriver::reset_form` (NEW) (`fe5`) | ✓ | yes |
| WHATWG HTML §4.10.3 The form element | reset() step 1-4 | locked for reset: 立っている → return / 立てる / form を reset / 下ろす | `form_reset_method` (NEW)、marker `LockedForReset` (NEW)。`native_form_reset` はその呼び出しだけ (`fe2r`) | ✓ | yes |
| WHATWG HTML §4.10.19.5 Enabling and disabling form controls: the disabled attribute | disabled の定義 | 自分の属性 / disabled な fieldset の子孫 (最初の legend の中を除く) | `is_effectively_disabled` (planned: reconciliation の Slice 1 が作る) を step 5.1 (`fe1`)、constraint validation の候補の判定 (同じ節の「disabled なら barred from constraint validation」。読みの切り替えは Slice 1、PM 1767 (B)。`fe3` は関数をそのまま呼ぶ)、activation の step 1 と default button (`fe5`) が読む。他の読み手は reconciliation の umbrella | ✓ | yes |
| WHATWG HTML §3.2.6.4 The dir attribute | directionality、auto directionality step 1 | LTR / RTL / Auto / Undefined (bdi、Telephone、親) | `directionality` (NEW) (`fe6`)。定義は 1 つで、置き場は PM 1837 の 3 条件を満たす crate (当てはめでは `elidex-form-core`、§7.3 Q-g)。`elidex-dom-compat` の `push_dir_attr` の `auto` の枝も同じ PR で同じ定義を呼ぶ | ✓ | yes |
| WHATWG HTML §4.10.19.2 Submitting element directionality: the dirname attribute | dirname | 属性あり・空でない | `collect_entry_list` (`fe6`) | ✓ | yes |
| WHATWG HTML §4.10.18.3 Association of controls and forms | form owner | 前向きの解決は触らない。列挙だけ | `form_owned_controls` が `resolve_form_owner` を読む (`fe1`) | ✗ | yes |
| WHATWG HTML §7.1.5 Sandboxing | sandboxed forms browsing context flag | 立っている / いない | `submit_form` の step 4 (`fe4a`) | ✓ | no |
| WHATWG HTML §4.10.22.10 The SubmitEvent interface | submitter | button / null | `dispatch_submit_event` (既存) を sink から呼ぶ (`fe4a`) | ✓ | yes |
| WHATWG HTML §4.10.22.11 The FormDataEvent interface | formData | 1 構築に 1 object | `dispatch_formdata_event` (既存) を sink から呼ぶ (`fe2`) | ✓ | yes |
| WHATWG DOM §2.10 Firing events | fire an event | bubbles / cancelable の初期化 | 既存の dispatch (触らない) | ✓ | no |

**Breadth**: K=4 specs (HTML、XHR、Web IDL、DOM)、M=66 entries (verified 2026-12-13 の R1.7、`preflight.py` の出力。R1.6 の 63 に 3 行足した: §4.10.19.6 の action / enctype、§2.4.2 の encoding-parse、navigate の step 16。R1.6 は R1.5 / R1.5a の 57 に 6 行足した: §4.10.22.6、§4.10.5 の activation behavior、§4.10.5.1.18 / §4.10.5.1.20 / §4.10.5.1.21、§4.10.2 の resettable。その前の経緯: R1.5、`python3 .claude/skills/elidex-plan-review/preflight.py` の出力。R1.4 の 56 から §4.10.7 の selectedness setting algorithm の行を外し (select の作業の単位のもの、PM 1824 問2)、§4.10.2 の submittable の行と §4.10.6 の barred の行を足した: Q1-j)
**Split decision**: M≥30 → 分割 default。10 slice に分割済み (§5)。

### §3.1 User-input touch audit

page の script と利用者の操作が直接届く site:

- `new FormData(form, submitter)`: 2 つの引数は script の値。`fe1` が Web IDL の型の検査と submitter の検査を
  入れる。今は null・form でない object・任意の第 2 引数を黙って受ける (D9)。
- `form.requestSubmit(submitter)` / `form.submit()`: `fe4b` から navigation に届く。sandbox の step 4 は `fe4a` で
  先に入る (R0 の「step 4 と intent を同じ commit に」は、slice の順で構造として守られる)。
- `formdata` の listener: `event.formData` への append で任意の name / value / Blob を送信内容に足せる (仕様の
  意図どおり)。Blob の entry は `into_submission_entries` で `EntryValue::File` になる (`bytes` は Blob の storage を共有する
  `Arc<[u8]>` で、複写しない: Q1-d)。driver は step 26 の枝で serialize し、`fe4b` からは予約 (`PlannedNavigation`) が
  serialize した後の resource を task が走るまで持つ (Q4-d)。urlencoded の resource は File の name だけを含み、Blob の
  bytes を含まない (§4.10.22.6 の step 2.2)。したがって送信が新しく確保する量は、entry の name と value の文字列の長さに
  比例する分 (percent-encode で高々 3 倍) で、script が既に持っている文字列の量で抑えられる。予約は form ごとに高々 1 つで、
  置き換えられた予約と走り終えた task は resource を手放す。上限の受け手を新しく作る量は無い。bytes を読む (multipart) のは
  `#11-form-navigation`: その時は body が Blob の bytes の写しを持つので、上限の扱いはその slot が書く (§7.4 の `fe4b`)。
  「変換が複写しない」は構造の cell `fe4b-file-entry-shares-blob-bytes` で守る (R1.3、L6。R1.5a までは「予約が
  `EntryValue::File` を持つ」と書いていた: 予約が持つのは serialize の結果になった)。
- listener からの再入 (同じ form の ctor / requestSubmit / submit() / reset()): `fe2` / `fe4a` / `fe2r` の flag が
  止める。今は
  `submit` / `invalid` / `formdata` の listener から requestSubmit を呼ぶと無限に再帰する
  (`#11-form-requestsubmit-reentrancy-guard` の記述)。
  **この再帰は release build で process の abort に届く。** VM の stack の検査点 `check_entry`
  (`vm/resource_limit.rs`) は、probe が入るまで non-test build で常に `Ok(())` を返す (同 file の module doc)。
  native → JS の再入は Rust の stack を積むので、止める flag が無い再帰は RangeError にならず stack overflow で
  落ちる (`#11-vm-call-depth-guard` が確かめた class)。到達できる再入と、どこで閉じるか:

  | 再入 | base | 閉じる所 |
  |---|---|---|
  | `formdata` の listener の中で、同じ form に `new FormData(form)` | base の ctor は発火しないので再帰しない。`fe2` で発火が入ると同時に flag も入る | `fe2` (constructing の flag → InvalidStateError)。flag と発火は同じ commit |
  | `formdata` の listener の中で `requestSubmit()` | 無限に再帰 | 再帰は `fe2` で止まる: 内側の構築が null を返し、host は `formdata` を発火せずに戻る (`fe2-requestsubmit-in-formdata-terminates`)。内側の validation と `submit` は `fe4a` の前までもう 1 回走る (step 2 の欠け、base と同じ)。step 2 どおり何も発火せずに戻るのは **`fe4a`** (R1.2、J1) |
  | `submit` / `invalid` の listener の中で `requestSubmit()` | 無限に再帰 | **`fe4a`** (firing の flag、step 5.1)。`fe2` と `fe3` の後もまだ開いている |
  | `submit` の listener の中で `submit()` | base の `submit()` は何もしない | `fe4a` の後は内側が step 5 を飛ばして進み、内側の `formdata` の listener から先は constructing の flag が止める。深さは有限 |
  | `invalid` の listener の中で `checkValidity()` / `reportValidity()` (form または要素) | 無限に再帰 | **本 umbrella では閉じない。** 仕様に止める flag が無い (static validation は再入できる)。受け手は `#11-vm-call-depth-guard` (`docs/plans/2026-11-vm-stack-safety-guard.md`) |
  | `reset` の listener の中で `form.reset()` | 無限に再帰 (D14) | **`fe2r` で閉じる** (R1.1、PM 1751)。locked for reset の marker (Q2-e)。内側は `reset()` の step 1 で戻る。`fe2` の直後に着地する |

  flag が閉じない 1 行 (`invalid` の行) は、guard の probe (`ensure_stack`、同 plan の PR-1 / PR-1b) が入るまで abort の
  まま残る。reset button の activation は仕様で locked for reset を見ない (Q2-f) が、`reset` の listener の中から
  その activation に届く道は base にも `fe5` の後にも無い (script 由来の click は activation に届かない、Q4-g)。P1 が
  activation の機構を入れた後は、`reset` の listener の中の reset button への `click()` が、仕様に止める flag の無い
  再帰になる (受け手は `invalid` の行と同じ guard、§7.2 H15)。
  本 umbrella が足す native → JS の入口 (sink の `fire_invalid` / `fire_submit` / `fire_formdata` / `fire_reset`) が、
  guard の check 点 CP-1 (`VmInner::with_call_mode`) を通る呼び出しであることを `fe2` / `fe2r` / `fe3` / `fe4a` の plan が確かめる
  (§6 F9)。通らない入口を作ると、guard が入った後も abort が残る。
- 隣接する既存の code で露出が変わるもの:
  - `run_form_check_validity`: `fe3` で controls が form owner の列挙に替わり、form の外の control にも
    `invalid` が飛ぶようになる (仕様どおり)。
  - constraint validation の候補の判定: disabled の読みが述語に替わり、init の後で fieldset の disabled を
    外した control (と、disabled な fieldset の外へ動かした control) が候補に戻る。`invalid` が飛び、`validity` /
    `willValidate` / `validationMessage` の答えも変わる (仕様どおりの挙動の変化)。この露出の変化が起きるのは
    reconciliation の Slice 1 の着地である (R1.4、PM 1767 (B)。R1.3 までは `fe3` と書いていた): 本 umbrella の slice では
    なく、`fe3` は同じ答えを移設の後も保つ (`fe3-fieldset-undisabled-candidate`)。
  - navigation の経路の submitter (R1.4): `fe1` で `build_form_submission` の末尾追加が消え、名前のある disabled な
    submit button を submitter にした送信の entries から、その button の entry が消える (仕様どおりの挙動の変化、D17、
    `fe1-nav-disabled-submitter-no-entry`)。
  - select (R1.5 で書き直し、R1.5a で狭めた。PM 1824 問2): **select の送信は `fe1` で変わらない** (single も multiple も
    base の読みの写し、Q1-h)。R1.4 が書いていた「選択の無い select が entry を作らなくなる」「値が最初から最後に変わる」と、
    R1.5 が書いていた multiple の select の露出 (init の後で optgroup の disabled を付け外した時の entry の変化、
    `fe1-select-optgroup-disabled-dynamic`。list が古い時に答えが 1 つ変わる件) は、どちらも select の作業の単位の着地の
    露出に移った (§7.4 の「select の作業の単位」の項)。
  - textarea (R1.5): `wrap` が Hard の textarea の送信の値が、`fe7` で LF を含むものに変わる (仕様どおりの挙動の変化、D15、
    `fe7-textarea-wrap-hard`)。`value` の getter は変わらない。
  - shell の click / Enter: `fe5` で validation が入り、今は送信できる invalid な form が送信されなくなる
    (仕様どおりの挙動の変化。§5.3 の `fe5-click-validation`)。
  - `form.reset()` の listener からの再帰 (「locked for reset」の flag が無い、§8 M8・M26): `fe2r` で閉じる
    (R1.1。上の表)。shell の reset button の click は `fe5` で `form_button_activation` の結果に従うようになり、form の
    外の `<button type=reset form=f>` が f を reset する (仕様どおりの挙動の変化、`fe5-click-external-reset-button`)。

## §4. Lens block (根拠の段の順: 仕様 → 原則 → 測定)

仕様が決める問いには原則を当てない。下は仕様が沈黙する問い (置き場所・層・順序・範囲) だけ。

**Q1 (正準の関数の置き場所)**: 案 A = elidex-form に 1 つ / 案 B = VM host に置き elidex-form は helper。

| 原則 | 選ぶ / 棄却 |
|---|---|
| ECS-native first | A。DOM を読むだけの system で、engine を知る必要が無い |
| Layering mandate | A。B は algorithm を host に置く |
| One issue, one way | A。B だと shell の入口が別の実装を持つ |
| ScriptSession as the sole Script↔ECS boundary | A。どの入口 (JS、将来の Wasm、shell) からも同じ操作になる |
| Ideal over pragmatic | A |

全行が A。

**Q2 (flag の置き場所)**: 案 A = form の entity 上の marker component / 案 B = VM の HostData の
`HashSet<Entity>` / 案 C = `FormControlState` 風の 1 つの struct に 2 つの bool。

| 原則 | 選ぶ / 棄却 |
|---|---|
| Side-store→component 判定ルール | A か C。B は棄却 (Send + Sync で per-VM identity handle でない値を entity-keyed の side-store に置く、ルールが名指す罠) |
| ECS-native first | A。「状態の有無 = component の有無」が marker の idiom。C は「両方 false」の component が常駐する |
| Concurrency by ownership and phases | A / C どちらも single writer にできる |
| 設計優先 (新しい型を足す前に既存で) | 既存の component に form 単位の送信状態を持つものは無い (form は `FormControlState` を持たない) ので、新しい型は要る |

B は全行で棄却。A と C は ECS-native first で A。

**Q3 (formdata を発火する層と sink の実装の数)**: 案 A = elidex-form が順序を持ち、VM に sink を 1 つ / 案 B =
shell と VM に sink を 1 つずつ (shell は `DispatchEvent` の payload で運ぶ) / 案 C = 構築を 2 つの公開関数に
割り、間の発火を各呼び出し側が自分で書く (brief の案)。

| 原則 | 選ぶ / 棄却 |
|---|---|
| Layering mandate | A か B。C は「step 5 の後、step 8 の前に発火する」という順序を呼び出し側 (host と shell) に書かせる |
| One issue, one way | A。B は event object を作る経路が 2 本、C は発火の書き方が呼び出しの数だけある |
| ScriptSession as the sole Script↔ECS boundary | A。「効果の引き渡しまで完了」を 1 つの関数の中で言える。C は flag を下ろす責任が呼び出し側に漏れる |
| Side-store→component 判定ルール | 中立 (FormData の state は `ObjectId` が key で対象外) |
| 先例 (`FocusEventSink`) | A の形。ただし focus は shell が sink を実装した。form は FormData の identity が要るので VM が実装する (Q3-c) |

全行が A。

**Q4 (経路を 1 本にするか)**: 案 A = driver 1 本 + VM の sink + intent / 案 B = 2 本のまま、shell に formdata
を足す / 案 C = shell 側に driver を置き、VM の requestSubmit は shell に intent を出して後で走らせる。

| 原則 | 選ぶ / 棄却 |
|---|---|
| 仕様 | C は棄却: requestSubmit は同期に `submit` / `formdata` を発火する (method の step 3 が algorithm を呼ぶ)。後で走らせると観測できる順序が変わる |
| One issue, one way | A。B は「どちらの経路に足すか」の決定が PR ごとに再発する (base の表の 14 行の差がその結果) |
| Security by structure | A。step 4 の読みが 1 か所になる。B は今の fail-open (VM 側に読みが無い) の形を残す |
| Concurrency by ownership and phases | A。navigation は intent で shell の phase に渡す。script の turn の中で pipeline を作り替えない |
| Ideal over pragmatic | A |
| Edge-dense work | A を slice に割る (`fe3` → `fe4a` → `fe4b` → `fe5`)。shell の旧経路は `fe5` まで残る (§5.1 の経路の表と制約) |

全行が A。

**PR-0 の扱い**: 案 A = umbrella に取り込み最初の slice / 案 B = 先に別の単位で済ませる。

| 原則 | 選ぶ / 棄却 |
|---|---|
| One issue, one way | A。述語の持ち方 (P0-b) の決定を 1 つの plan 系列に置く |
| Edge-dense work | A。PRED の交点 3 つを同じ edge-matrix で扱う |
| 設計優先 | A。B だと `fe1` の cell が「今の分類」を前提に書かれる期間ができる |

全行が A。

**H1 (activation behavior を「どの click からでも走る」機構に載せるか)**: 案 (a) = DOM dispatch の activation の段を
本 umbrella の slice に入れる / 案 (b) = 判断を elidex-form の関数にし、機構は受け手を名指して hand-off。
根拠の段: 仕様は最終形 (dispatch の step 12 が activation behavior を走らせる) を決めており、(a) と (b) の最終形は
同じ。割れ得るのは着地の順と範囲だけなので、原則の段で決まる。

| 原則 | 選ぶ / 棄却 |
|---|---|
| ECS-native first | 中立。activation behavior は「要素の component から判断を導く関数」で、(a) でも (b) でも同じ関数 (`form_button_activation`) になる。virtual dispatch の直訳にはどちらもならない |
| One issue, one way | (b)。base では全種類の activation behavior が shell の handler の分岐に在る。(a) を form の分だけで行うと「dispatch の段 + 残りの種類は shell」の共存になる。(a) を全種類で行うなら 1 つの形になるが、それは本 umbrella の範囲ではない (下の行) |
| Edge-dense work | (b)。全種類の activation を dispatch に移すのは legacy-pre-activation・canceled-activation・isTrusted・`click()` を束ねる別の program (P1、`#11-element-lifecycle-hooks`。user が 10-24 に L3 の別の umbrella と決めたもの) で、本 umbrella に入れると軸が 2 つ以上増える |
| Layering mandate | (b) で足りる。algorithm (判断) は elidex-form、shell は判断の結果を実行する 1 か所 |
| TODO 先送り禁止 | (b) は受け手が要る。受け手は在る: activation の機構は `#11-element-lifecycle-hooks` (P1、L3)、`click()` は `#11-vm-host-synthetic-dom-event-dispatch`。P1 の slot の本文への facet の追記だけ PM に求める (§7.3 OQ-6。R1.1: PM 1751 で今 APPEND と決まった) |
| Ideal over pragmatic | 中立。最終形は同じで、(b) の関数は dispatch の段が入った後もそのまま呼ばれる (捨てるのは shell の 1 か所だけ) |

(a) を選ぶ行は無い。**(b)** (Q4-g)。

**H2 (driver が engine の状態を読む口)**: 読むものは `fe4a` の時点で 2 つ — (1) 文書が fully active か、(2) sandbox の forms flag (3 つ目の文書の URL は表の後)。
案 A = sink に「状態を読む」method を足す / 案 B = 述語を engine-independent な crate に移す。

| 原則 | (1) fully active | (2) forms flag |
|---|---|---|
| ECS-native first | B。文書の事実は document の entity の上 (architect r1 の注 2) | 最終形は B (N5 の F10r = 文書の flag)。ただしそれを作るのは N5 |
| Layering mandate | B。sink は engine に束縛された効果の口で、文書の事実の読みを通すと host に述語が残る | A は marshalling (HostData の値を返すだけ) として許せる |
| One issue, one way | B。述語を 2 つに割らない: 定義を移し、VM host の `window_has_fully_active_document` は委譲する | N5 と別の 2 つ目の「文書の flag」を `fe4a` が作らない → `fe4a` が先なら A (一時)、N5 が先なら B |
| Security by structure | — | 入口が引数で渡す形は棄却 (渡し忘れが構造に残る)。driver が自分で読む A か B |
| 後方互換性は維持しない / TODO 先送り禁止 | — | A を置く時は、消す持ち主 (N5) を同じ場所に書く (architect r1 OQ-3) |

(1) は全行が **B** (Q4-h)。(2) は最終形が B で、`fe4a` が N5 より先に着地する時だけ **A を一時の口として置く**
(Q4-e)。原則は割れていない: A / B の違いは着地の順で決まり、設計の選択ではない。
読むものの 3 つ目、文書の URL (step 13-14、`fe4b`) は、下の「step 12-26 の入力を誰がいつ読むか」の lens で (2) と同じ形になった:
最終形は文書の事実の読みで、その home を決めるのは別の program (`#11-document-base-url`) なので、sink の一時の口を置く。

**H6 / R-1 (navigation の予約の置き場所と口)**: 候補 1 = form の entity 上の component + 文書ごとの task + 既存の
口 / 候補 2 = 順序付きの ECS の event queue を新しく置き、shell が drain する / 候補 3 = VM の HostData の 1 枠
(今の `pending_navigation` に form の送信をそのまま上書きで置く) / 候補 4 = `HashMap<form, intent>` を VM に持つ /
候補 5 = form 専用の 2 本目の drain の口。

| 段 / 原則 | 選ぶ / 棄却 |
|---|---|
| 仕様 (planned navigation は form ごと、plan to navigate は element task を queue する、navigate は ongoing navigation を置き換える) | 候補 1。候補 3 は「plan の時点で口に置く」ので、後から同期に始まった (step 21 に届く) `location.assign` に上書きされ、仕様の順 (form の navigation が後に始まる) と逆になる。候補 3 と 5 は form ごとの予約を表せない |
| Side-store→component 判定ルール | 候補 1。予約の値は `Send + Sync` で `ObjectId` を持たない per-entity の状態なので component。候補 4 はルールが名指す罠 (entity-keyed の side-store)。候補 3 は per-entity でない 1 枠に per-entity の状態を押し込む |
| ECS-native first | 候補 1 か 2。ただし候補 2 は「task queue」を ECS の側にもう 1 本作る。task の順序 (他の task との FIFO、microtask checkpoint の位置) は VM の `pending_tasks` が既に持つ |
| One issue, one way | 候補 1。文書ごとの task の持ち方は X36 の slice 2 と X35 の PR-2 が「`pending_tasks` の variant、queue は増やさない、破棄は 1 つの処理」と決めている。候補 2 は 3 つ目の持ち方。候補 5 は navigation の intent の経路を 2 本にし、drain の順を shell の実装に委ねる |
| Concurrency by ownership and phases | 候補 1。navigate は intent で shell の phase に渡り、script の turn の中で pipeline を作り替えない (既存の口の契約のまま) |
| Ideal over pragmatic | 候補 1。別の navigable 宛ての枠が要るのは target の選択 (`#11-form-navigation`) が入る時で、その時に口を navigable ごとにする (受け手を §7.4 に書く) |

全行が候補 1 (Q4-c)。
R1.10 (PM 1879): 「fragment navigation かどうかを engine のどこで、どの起点について決めるか」(口に書く入口 1 つ / `location.*` だけに
留める / 口を複数の枠にする) の lens は、architect の裁定 r1 (`handoff/architect/rulings/2026-12-19-fragment-navigation-decided-at-the-engine-navigate-entry.md`) に在り、
全行が「engine の navigate の入口 1 つ」である。本 memo は写さず、結論を Q4-c の 1 に書いた。候補 1 の選択は変わらない: 予約、task、
口は同じで、task の本体が口に代入する代わりに入口を呼ぶ。

**H10 (`fe2` から `fe4b` まで、shell が entry list を作る道)**: 案 (i-早) = shell の入口を engine に移す slice を前に
出す (`fe2` の時点で shell が engine の入口を呼び、engine 側は当面 VM host の今の algorithm を走らせ、tail は戻り値で
shell に返す) / 案 (i-併) = `fe4` と `fe5` を 1 つの PR にする / 案 (ii) = slice の順は変えず、`collect_entry_list` を
`fe5` まで公開のまま残して、その間の shell の経路を名指す。

| 原則 | 選ぶ / 棄却 |
|---|---|
| 設計優先 / 後方互換性は維持しない (shim を作らない) | (ii)。(i-早) は「VM host の algorithm を `HostDriver` の裏で走らせ、tail を戻り値で返す」形を `fe2` で作り、`fe4a` / `fe4b` で捨てる。最終形に無い機構が 1 つ増える。(ii) が残すのは最終形にも在る純関数の可視性だけ |
| One issue, one way | 最終形はどの案も 1 本で、この原則は案を分けない。原則が禁じるのは共存を**残す**ことである。architect の r1 が認めたのは `fe4` と `fe5` の間の 2 本立て (「base より悪くならず、続けて着地の制約が書いてある」) だけで、(ii) の共存の区間はそれより広い (R1.2、J7): script の入口が `construct_entry_list` を通り shell の旧経路が `collect_entry_list` を直接呼ぶ状態は **`fe2` の着地から `fe5` の着地の前まで**続き、その間に `fe2r`、`fe3`、`fe4a`、`fe4b` (と、挟まれば `fe6` / `fe7`) が着地する。この区間のうち「続けて着地」の制約 (§5.1) が掛かるのは `fe4a` から `fe5` だけで、`fe2` から `fe4a` の前までには掛からない。その間の状態は base の 2 本立てに `fe1` の中身の修正を足したもの (新しい経路は増えず、shell の経路は base より悪くならない) だが、区間の広さは r1 が見ていないので、architect の再提出で見てもらう (§7.3)。(i-早) は 2 本立ての期間を縮める代わりに「host に在る algorithm」の利用者を増やす |
| Edge-dense work | (ii)。(i-早) は `fe2` (FLAG + EVENT) に PATH を混ぜる。(i-併) は交点 8 つを 1 つの PR に束ねる (H11 と逆向き) |
| Layering mandate | (ii)。(i-早) は shell から host の algorithm への新しい道を作る |
| Security by structure | 中立。どの案も shell の step 4 の読みは `fe5` まで残る |

(i-早) と (i-併) を選ぶ行は無い。**(ii)**。変えるのは Q1-b の不変条件の文言 (「どの PR の後も公開の入口は 1 つ」→
「`fe5` の後は 1 つ、それまでは名指した 2 つ」) で、slice の順は変えない。Step 3.5 の推奨 (shell の入口を前に出す)
と違う案を選んだので、architect の再提出で見てもらう。

**H11 (大きい slice を割るか)**: 判定の基準は plan-review SKILL の「承認済 umbrella 配下で plan-review を通った
narrowly-scoped な per-PR slice は terminal」。交点 (pair) の数そのものは基準にしない: slice が**新しい機構を
入れる軸**が 3 つ以上なら narrowly-scoped と言えないので割り、2 つ以下なら terminal とする。

**数え方の規則** (R1.3、L2。R1.2 までは規則を書かず、`fe2r` の行にだけ「`fe2` の形の写し」を当てていた。R1.5 で規則 2 と
規則 5 の境界を 1 つにした: PM 1824、R1.4 の Step 4.5 の A3-1)。全 slice に同じく当てる:

1. 数えるのは、その slice が **program の中で初めて入れる機構の形**である。機構の形とは、持ち方と書き手の決め方の
   こと (例: 「form の entity 上の marker、型は非公開、書き手の関数は 1 つ、全出口で下ろす、clone しない」で 1 つの形)。
2. 前の slice が入れた形の **instance** (同じ形の 2 つ目以降) は数えない。当たるのは: 2 つ目以降の marker
   (`FiringSubmissionEvents`、`LockedForReset`)、`fe2` が入れた「object を作って script を走らせる効果」の sink の
   method の 2 つ目以降 (`fire_reset`、`fire_invalid`、`fire_submit`、`close_dialog`、`queue_planned_navigation`)、
   `collect_entry_list` の中の枝の追加と差し替え (step 5.10 の textarea の枝、step 5.11、step 5.1 の datalist の条件)、
   `fe0` が入れた「保存せず、読む時に導く述語」の 2 つ目以降 (`has_datalist_ancestor`、`is_fully_active`、
   `cannot_navigate`: 下の境界)。
3. 既に在る機構を**読むだけ**の変更と、既存の入口が呼ぶ関数を付け替えるだけの変更は数えない (marker の読み、述語の
   読み、引数の検査)。reconciliation の umbrella が作る `is_effectively_disabled` を読むのもこれに当たる。既に在る述語の
   定義を仕様の定義に合わせる変更 (`is_submittable`、Q1-j) も数えない: 持ち方も読み手の形も変わらない。
4. 同じ軸の上で初めての形を 2 つ入れても、軸としては 1 と数える (基準が「軸の数」だから)。
5. 6 つの軸のどれにも載らない新しい **algorithm** (新設と、host から engine-independent な crate への移設) は、**軸の外の
   1 つ**として同じ重さで数える。軸に載らないことを、数えない理由にしない。
6. 検証だけの cell (機構を足さない) は数えない。§6 の事実が否定だった時にだけ足す機構は「条件つき」として列に書き、
   数に入れない (入った時は、その slice の plan が数え直す)。

**規則 2 の述語と規則 5 の algorithm の境界** (R1.5): **真偽を返し、既に在る事実 (属性、tree の中の位置、component の有無) を
読むだけで、新しい持ち方も書き手も持たない関数は「読む時に導く述語」で、`fe0` が入れた形の instance である (規則 2)。仕様が
step を持つ algorithm として定め、値・判断・順序を作る関数は algorithm で、軸に載らなければ軸の外の 1 つである (規則 5)。**
当てはめ: `has_datalist_ancestor` (祖先に datalist が在るか)、`is_fully_active` (文書の entity の事実を読む)、
`cannot_navigate` (fully active でない、または connected でない)、`is_listed` / `is_resettable` (要素の種類、Q1-e。R1.6) は述語。`directionality` (HTML §3.2.6.4 の step で ltr / rtl を
作る)、textarea wrapping transformation (文字列を作る)、validation の algorithm (集めて発火する順)、activation と implicit
submission の判断 (HTML §4.10.6 / §4.10.22.2 の step) は algorithm。`form_owned_controls` は真偽でなく列挙を返し、`fe0` の
述語と別の形 (逆向きの関係を walk で導く) なので、PRED の軸の上の形として `fe1` で数える (R1.3 から変えていない)。
R1.4 までは、この境界を書かずに `has_datalist_ancestor` を規則 2 で数えず、同じ形の `is_fully_active` / `cannot_navigate` を
規則 5 で数えていた。R1.4 が規則 3 に足していた「既に在る algorithm の実装に、同じ場所で欠けている step を足す変更も
数えない」(`init_select_options` の step 5.1.1) は取り下げた: その step は `fe1` から出た (PM 1824 問2) ので要らず、観測できる
selectedness を変える変更を「読むだけ」の規則に入れるのは規則の後付けだった (A3-1)。
**両方に当たる関数の決め方** (R1.6。architect の構造 review r1 (`1140817d`) の注 3): 上の 2 つの定義は排他でない。真偽を返し
既に在る事実を読むだけで、かつ仕様が step で定める関数が在る。決め方は「**真偽のほかに、呼び出し側が従う判断か順序を作るか**」で
ある。作らず、他の algorithm の条件として読まれるだけなら述語 (規則 2)。作るなら algorithm (規則 5)。`is_fully_active` は再帰の
定義を持つが、答えは文書の事実 1 つで、`cannot_navigate` と activation の step 2 の条件として読まれる: 述語。
`blocks_implicit_submission` は field ごとの真偽だが、単独では読まれず、`implicit_submission` が数えて判断を作る時の部品で
ある: `fe5` の「activation と implicit submission の判断」の algorithm に含めて 1 つと数え、別には数えない。どちらの読みを
採っても 3 に届く slice は無い。

| slice | 初めて入れる形 (軸) | 数えないもの (instance / 読むだけ / 条件つき) | 数 | 判定 |
|---|---|---|---|---|
| `fe0` | PRED: 「保存せず、定義 1 つから読む時に導く述語」(`is_submit_button`) | 意味の読み手の付け替え、button の `type` getter | 1 | 割らない。terminal |
| `fe1` | CONTENT: 正準の純関数 `collect_entry_list` と `EntryValue`。PRED: tree order の列挙 `form_owned_controls` (`fe0` の述語と別の形: 逆向きの関係を walk で導く) | 4 つの呼び出しの付け替えと ctor の引数の検査 (PATH の既存の入口で、入口も層も増えない)、`is_effectively_disabled` の読み、`form_owner` の初期化の直し、`is_submittable` を category の定義に合わせる直し (規則 3)、datalist の条件と `has_datalist_ancestor` (D5、規則 2 の述語の instance)、`is_listed` / `is_resettable` (R1.6、Q1-e。規則 2 の述語の instance) と reset の列挙の絞り方、末尾追加の削除 (D17、削除だけ)。R1.5 で出たもの: textarea の wrapping transformation (D15 → `fe7`。規則 5 の algorithm)、step 5.6 を 1 つの枝にすることと `init_select_options` の step 5.1.1 (D16 → select の単位)。R1.5a で出たもの: multiple の select の `is_option_disabled` の読み (→ select の単位。既存の述語の読みで、数には入っていなかった) | 2 | 割らない。terminal。R1.5: D15 を `fe1` に残すと、境界を 1 つにした規則では CONTENT + PRED + 軸の外 = 3 になり、本節の基準で割る対象だった (A3-1)。PM 1824 問1 が D15 を出し、2 に戻った |
| `fe2` | FLAG: marker の形 (`ConstructingEntryList`)。EVENT: sink の形 (`FormEventSink` と VM の実装、effect の method `fire_formdata`) | CONTENT は `fe1` が確定したものを読むだけ、PATH は変えない | 2 | 割らない。terminal |
| `fe2r` (R1.1) | なし | `LockedForReset` (marker の instance)、`fire_reset` (effect の method の instance)。`form_reset_method` / `run_form_reset` は「順序を持つ engine-independent な関数 + sink」で、`fe2` の `construct_entry_list` と同じ形 (§2 の reset との交点) | 0 | 割らない。terminal |
| `fe3` | 軸の外: validation の algorithm の移設 (form の 2 関数と要素の 2 関数を elidex-form へ。集めてから発火する順) | `fire_invalid` (effect の method の instance。R1.2 の表は EVENT と数えていた: 規則 2 で直した)。候補の判定の述語の読みは `fe3` のものでなくなった (R1.4、PM 1767 (B): reconciliation の Slice 1 が替える) | 1 | 割らない。terminal |
| `fe4a` | PATH: driver `submit_form` と `SubmitOptions`、script の入口の付け替え、sink の「状態を読む」種類の method (`active_sandboxing_flags`。同じ軸なので規則 4。N5 が先なら無い) | `FiringSubmissionEvents` (marker の instance)、`fire_submit` / `close_dialog` (effect の method の instance)、step 2 の marker の読み (J1)、engine-independent な述語 `is_fully_active` と `cannot_navigate` (規則 2 の述語の instance。R1.4 までは軸の外の 1 つと数えていた)。step 10-11 は既存の `build_form_submission` の前半と `close_the_dialog` を呼ぶだけ。条件つき: §6 F5 の (a) が否で、文書の entity に新しい事実 (書き手を持つ component) を足すことになった場合 | 1 | 割らない。terminal (表の後の段落) |
| `fe4b` | NAV: 予約の component (`PlannedNavigation`。値と token を持ち、書き手の操作が 2 つ: marker と別の形)、task の variant、口の型の拡張、shell の drain。PATH: step 12-26 のうち serialize と URL の式の層を shell の tail から elidex-form に移す (R1.6、Q4-d。PATH の定義は「driver・sink・tail の層」で、tail の層が動く) | `queue_planned_navigation` (effect の method の instance)。serializer の関数 `encode_form_urlencoded` は既に elidex-form に在り、新設も変更もしない (呼ぶ場所の付け替え、規則 3)。multipart の代替の分岐は comment を付けて運ぶだけ。R1.7 (G1、G2、G4、G7): step 12-17 を driver が plan の段で行うこと (driver の step の続きで、PATH の instance)、step 12 の空の `formaction`・step 17 の enctype の正規化・空の query・POST の fragment の直し (既存の step の直し、規則 3)、sink の `document_url` (状態を読む種類の method の instance: `fe4a` の `active_sandboxing_flags` と同じ種類。N5 が先に着地して `fe4a` がその種類を入れていない場合も、driver と engine の間の層で、`fe4b` が数える PATH の中: 規則 4)、旧経路が engine の `current_url()` を読み `resolve_nav_url` を通すこと (呼び出しの付け替え、規則 3)、app-mode の drain が POST の resource を運ぶこと (`navigate` の引数、`deferred_navigation` の型: NAV の「shell の drain」の instance。R1.10: navigate の step 16 の条件を shell に足すことは取り下げた、Q4-d の 5)、token の出所 (予約の component の中)。**条件つき**: 文書の URL を document の entity の component にする形は `fe4b` に入れない。入れると、新しい保持とその書き手 (commit、`pushState`、`replaceState`) が軸の外の 1 つになり、数が 3 で割る対象になる。文書の URL の home は `#11-document-base-url` の plan が決めるもので、`fe4b` の前提ではない (Q4-d の 4)。app-mode の load の道は `load_document` の既存の引数に request を通すだけで、prereq の PR は要らない (§6 F20)。R1.9: 前提の辺 2 つ (redirect の PR、`#11-script-fragment-navigation-synchronous-url`) が入れる変更 (commit の所の書き手、fragment navigation の同期の経路) は `fe4b` の PR の外で、`fe4b` が入れる形ではないので数えない (規則 1)。`fe4b` に入るのはそれを読む cell だけ (規則 6)。R1.10 (PM 1879): engine の navigate の入口と、step 16 の判定と適用は、前提の program が入れる形で、`fe4b` の形ではない (規則 1)。task の本体が口への代入の代わりにその入口を呼ぶことは、既に在る機構を呼ぶだけの付け替え (規則 3) で、入口に POST の body を documentResource として渡すことは、既に数えている「口の型の拡張」(NAV) の中である (規則 4)。足した cell 3 つは検証 (規則 6)。入口が `fe4b` の時点で main に無い場合、`fe4b` は入口を自分で書かず、merge しない (§6 F19 の (e)): 書けば前提の program の形を form の PR が持ち、数え直しになる | 2 | 割らない。terminal。R1.5a までは 1 (「tail は既存の shell の実装」)。R1.6 で serialize を送信の algorithm の中に入れたので、層の移設を PATH の上の 1 つとして数える: `fe4a` が script の入口の steps を host から driver に移したのを PATH で数えたのと同じ扱いである。「driver の step の続きで、`fe4a` が入れた driver の形の instance (規則 2)」と読めば 1 のままだが、移設を数えない読みを採らない (規則 5 が軸の外の移設を数えるのと揃える)。tail の層の移設を数える読みでも数えない読みでも 2 以下である (R1.9: 「どちらの読みでも」はこの 2 つの読みのことで、状態の読みの数え方で 3 になる場合は表の後に書いた) |
| `fe5` | PATH: shell の入口の形 (`HostDriver::submit_form` / `HostDriver::reset_form` と bracket、click と Enter が通る shell の 1 か所)。軸の外: activation と implicit submission の判断の関数 (Q4-g。§4.10.22.2 は新設) | reset の入口 (送信と同じ shell の 1 か所と同じ bracket の instance)、EVENT × PATH の microtask の cell (検証)。条件つき: §6 F10 が否定だった時の bracket の終わりの drain (`deliver_history_step_events` と同じ既存の形で、NAV の機構は `fe4b` のまま) | 2 | 割らない。terminal。click と Enter を別の PR にすると、その間 Enter だけが旧経路に残る。§6 F6 が否定で fixture を作る場合、それは `fe5` の中ではなく単独の prereq の PR (同 F6) |
| `fe6` | 軸の外: 要素の directionality の algorithm (`directionality`。置き場は PM 1837 の 3 条件を満たす crate、当てはめでは `elidex-form-core`) | step 5.11 (`collect_entry_list` の枝の instance)、`elidex-dom-compat` の `push_dir_attr` の `auto` の枝を同じ定義の呼び出しに替えること (読み手の付け替え、規則 3。PM 1837) | 1 | 割らない。terminal |
| `fe7` (R1.5) | 軸の外: textarea wrapping transformation の algorithm (`elidex-form-core`) | step 5.10 の textarea の枝の差し替え (`collect_entry_list` の枝の instance)。条件つき: §6 F15 で `wrap` の状態を `FormControlState` に持つと決めた場合の field と reconciler の腕 (reconciliation の umbrella の Slice 0b が `rows` / `cols` に入れた既存の形で、本 program が初めて入れる形ではない) | 1 | 割らない。terminal |
| (参考) R0 の `fe4` | PATH (driver)、NAV (予約、task、口) | marker と effect の method の instance、述語 `is_fully_active` (R1 の H2 で入った。R1.4 までは軸の外の 1 つと数え、この行の数を 3 としていた) | 2 | **割った** (R1): `fe4a` と `fe4b`。R1.5 の規則では数は 2 で、基準 (3 以上) だけでは割らない。割ったままにする理由は下の lens の表のとおりで、数ではない: step 4 (sandbox) が navigation より先に着地する順を slice の順で守る (Security by structure)、R-1 で NAV が umbrella の決定になり独立の機構と cell の組を持つ。割った後の 2 つを 1 つに戻す理由は無い |
| (参考) R1.4 の `fe1` | CONTENT、PRED、軸の外 (textarea wrapping transformation) | 上の `fe1` の行と同じ。加えて step 5.6 の 1 つの枝と `init_select_options` の step 5.1.1 (既存の algorithm の実装を変える) | 3 | **割った** (R1.5、PM 1824): D15 は `fe7`、D16 と step 5.1.1 は select の単位 |

`fe4a` は 1 で、割らない (R1.5。R1.3 / R1.4 は 2 と数えていた)。R1 の表は `fe4a` を「PATH + FLAG + EVENT」と書いていたが、FLAG
(`FiringSubmissionEvents`) と EVENT (`fire_submit`、`close_dialog`) は `fe2` が入れた形の instance で、`fe2r` に当てて
いた数え方と同じ規則 2 に当たる。R1.2 で `fe4a` に足した 2 つのうち、J1 (requestSubmit の step 2) は既に在る marker の
読みなので数えない。J11 (`is_fully_active` が browsing context の無い文書に false を返す) は、R1.3 / R1.4 では軸の外の 1 つと
数えていたが、上の境界で述語の instance になった: #954 が「navigable の文書」の事実を document の entity に置いたので
(Q4-h)、`fe4a` が足すのは読みの口と述語で、文書の状態の component そのものではない (新しい持ち方も書き手も無い)。§6 F5 の
(a) が否で、`fe4a` が文書の entity に書き手を持つ新しい事実を足すことになった場合は、条件つきの 1 つが入り、`fe4a` の plan が
数え直す (2 で、基準の内)。

読み方で数が変わる所を書いておく。sink の「状態を読む」種類の method を PATH と別の 1 つに数える読み方では `fe4a` は 2 に
なる。それを採らない理由: その method は driver と engine の間の層 (PATH の定義は「driver・sink・tail の層」) の一部で、
Q4-b が driver と同じ決定として定義している。N5 が先に着地すれば存在しない一時の口でもある。どの読み方でも `fe4a` は 2 以下で
ある。`fe4a` の cell は 20 個だが、基準は交点の数でも cell の数でもない (R1.10 で数え直した: cell が多いのは `fe1` 42 と `fe4b` 42、
次が `fe5` 26 で、`fe4a` は 4 番目)。`fe4a` の cell の大半は、instance である 2 つの marker の
立て下ろしと、driver の step の順の検証である。
同じ読み方を `fe4b` の `document_url` に当てても、その種類を初めて入れるのは `fe4a` なので `fe4b` は 2 のままである。N5 が先に着地して
`fe4a` がその種類を入れず、かつこの読み方を採った場合にだけ `fe4b` は 3 になる。採らない理由は `fe4a` と同じである (driver と engine の
間の層の一部で、受け手が消す一時の口)。
数え直しの結果 (R1.5、R1.6 で `fe4b` を直した。R1.9 で `fe4b` を数え直して同じ): `fe0` 1、`fe1` 2、`fe2` 2、`fe2r` 0、`fe3` 1、`fe4a` 1、`fe4b` 2、`fe5` 2、`fe6` 1、`fe7` 1。
3 以上の slice は無い。(参考) R0 の `fe4` は PATH と NAV で、`fe4b` の PATH を数えても 2 のまま (同じ軸は規則 4)。

| 原則 | 選ぶ / 棄却 |
|---|---|
| Edge-dense work | `fe4` を割る。`fe2` / `fe5` は割らない (terminal の基準)。R1.5: 境界を 1 つにした規則では R0 の `fe4` の数は 2 で、この行は数の基準では決まらない。割る理由は下の Security by structure の行と、NAV が独立の機構と cell の組を持つこと (§2 の NAV の 5 行、`fe4b` の cell 39 個: R1.9 で数え直した) である |
| One issue, one way | `fe4` を割っても中間は悪化しない: `fe4a` の後、script の入口は driver を通り、step 12 以降は base の VM と同じく何もしない。shell の旧経路は `fe5` まで base のまま |
| Security by structure | `fe4` を割る。step 4 (`fe4a`) が navigation (`fe4b`) より必ず先に着地する。R0 の「同じ commit に入れる」という約束が slice の順になる |
| 設計優先 (dead code) | 割ってよい。`fe4a` の driver は step 11 (dialog) までで閉じた意味を持ち、`fe4b` まで呼ばれない code を置かない |

全行が「`fe4` だけ割る」。割らない `fe2` / `fe5` の per-PR plan は、自分が守る §2 の交点ごとに cell を持つ (§5.3 の
対応を plan の §2 に写す)。slice の数が 7 から 8 になるので、architect の再提出で見てもらう (R1.1 で `fe2r` を足して 9、R1.5 で
`fe7` を足して 10)。

**form-owner component を先に入れるか (R0 の OQ-1)**: R0 は「Ideal over pragmatic と ECS-native first は先に
component、Edge-dense work は列挙だけ」と割れた問いにしていた。architect の r1 が答えた: この 2 つの原則が指すのは
最終形で、最終形はどちらの順でも同じ。着地の順は設計の選択ではないので lens は割れていない。**先に入れない**
(§1.6、Q1-e の契約 3 つ)。

**locked for reset を本 umbrella に入れるか (R1.1。PM 1751 が決めた)**: 案 (a) = slot を登録して hand-off (R1 の
書き方) / 案 (b) = slice `fe2r` として入れる。根拠の段: 仕様は最終形 (`reset()` の step 1-4) を決めていて、(a) と
(b) で同じ。割れ得るのは範囲だけなので、原則の段で決まる。

| 原則 | 選ぶ / 棄却 |
|---|---|
| TODO 先送り禁止 | (b)。script から届く release の abort (§3.1) で、直す形 (marker・single writer・sink) は Q2 で決まっている。実装できない理由が無い |
| One issue, one way | (b)。(a) だと、同じ形の再入 marker と sink の `fire_reset` を別の program が後から定義する。再入 flag の形は 3 つとも 1 つの program が決める |
| Side-store→component 判定ルール / ECS-native first | 中立。(a) でも (b) でも form の entity 上の marker |
| Edge-dense work | (b) で足りる。軸は増えない (§2 の reset との交点: 6 行のうち 1 行は交点なし、機構は FLAG と EVENT の形の写し)。slice は 8 から 9 で、`fe2r` は per-PR plan と plan-review を持つ |
| Ideal over pragmatic | (b) |

(a) を選ぶ行は無い。**(b)** (Q2-e から Q2-i)。R1 が (a) で書いたのは slice の追加を PM の決定に残したためで、lens が
割れていたのではない。

**disabled の述語を誰が作るか (R1.3、L1)**: 案 (a) = `fe1` か reconciliation の Slice 1 の、先に着地した方が作る
(R1.2 の書き方) / 案 (b) = Slice 1 が作り、`fe1` より先に着地させる (順序の辺)。

| 段 / 原則 | 選ぶ / 棄却 |
|---|---|
| 仕様 (HTML §4.10.19.5 の disabled は 1 つの概念で、`:disabled` も entry list の除外も barred もそれを引く) | (b)。(a) で `fe1` が先だと、step 5.1 だけが pull になり `:disabled` は init の時の写しを読む release ができる |
| 契約 (reconciliation の umbrella §4.1 の spec-critical な束ね) | (b)。束ねを決めたのはその umbrella で、(a) は別の umbrella の slice がそれを割る |
| One issue, one way | (b)。述語を作る PR が 1 つに決まる。(a) は「どちらが作ったか」を後続の全 slice が確かめることになる |
| Edge-dense work | (b) は辺を 1 つ足す。Slice 1 は自分の plan-review を持つ keystone で、`fe1` に束ねない |
| Ideal over pragmatic | (b)。`fe1` の着地が Slice 1 を待つことは、設計の選択の制約にしない |

全行が (b) (Q1-g)。

**候補の判定の切り替えをどの PR が行うか (R1.4。PM 1767 (B) が決めた)**: 案 (a) = `fe3` が行う (R1.3 の書き方。
Slice 1 の着地から `fe3` まで窓が残る) / 案 (b) = reconciliation の Slice 1 に束ねる (述語 + `:disabled` / `:enabled` +
step 5.1 の読み手 + 候補の判定を 1 つの PR)。R1.3 はこれを Slice 1 の plan の問いに残していた。

| 段 / 原則 | 選ぶ / 棄却 |
|---|---|
| 仕様 (HTML §4.10.19.5 の disabled は 1 つの概念で、step 5.1 の除外も barred もそれを引く) | (b)。(a) は、1 つの送信の中で「entry は入る / 候補でない」になる release を作る: `required` で空の control が validation を通らずに送信される |
| 本番で黙って誤る slot を 0 に (paydown の終了条件 (c)) | (b)。(a) の窓は、base に無い黙った誤りを期限つきで足す |
| One issue, one way | (b)。disabled の読み手のうち送信の正しさを決める 2 つ (step 5.1 と候補の判定) が同じ PR で替わる。(a) は同じ切り替えを 2 つの umbrella の slice に分ける |
| 契約 (reconciliation の umbrella §4.1 の spec-critical な束ね) | (b)。束ねの理由 (「greyed なのに送信される」を作らない) と同じ種類の理由で、束ねる読み手が 1 つ増える |
| Edge-dense work | (b) は Slice 1 の範囲を 1 つの関数の読みの分だけ広げる (`validation/mod.rs` の手書きの OR の collapse)。Slice 1 は自分の plan-review を持つ。本 umbrella の slice の数と軸は変わらず、`fe3` は 1 のまま |

全行が (b)。本 umbrella の側で変わるのは、`fe3` の範囲から読みの切り替えが外れること、cell `fe3-fieldset-undisabled-candidate` が
「先に red」から pin になること、Slice 1 の plan への入力 (§7.4) である。

**新しい 4 つの component の single writer をどう守るか (R1.2 の J21。lens の行は R1.3 で書いた、L12)**: Step 3.5 の決定は
「grep の構造 cell を第 1 段に置く」だった。R1.2 はそれより強い形を選んだので、根拠を書く。案 (a) = 型は公開のまま、
書き手が 1 つであることを slice ごとの grep の構造 cell で守る (Step 3.5 の決定のまま) / 案 (b) = 型を elidex-form の
外に公開せず (`pub(crate)`)、cell は「公開されていないこと」を見る。

| 原則 | 選ぶ / 棄却 |
|---|---|
| Concurrency by ownership and phases | (b)。single writer を型の可視性で閉じる。(a) は crate の外の code が `insert_one` / `remove_one` / `world()` の borrow で書ける状態を残し、「書いていない」ことを検査で見る |
| Security by structure, not review convention (構造で守る、という考え方) | (b)。(a) の grep は review の規約を機械にしたもので、破れたことが分かるのは cell が走った時 |
| One issue, one way | (b)。`#11-ecs-component-write-capability` の裁定 (PM 1407) の最終形が可視性である。(a) は trip-wire の allowlist に行を足し、後でその program が可視性に直す 2 段になる |
| Layering mandate | (b) で困る読み手は無い: VM host は戻り値 (`None`) だけを見て、shell は marker を読まない (Q2-b)。crate の外に読み手が要る場合が出たら、型ではなく elidex-form の関数を公開する |
| 設計優先 | 中立。型の数は同じ |

(a) を選ぶ行は無い。**(b)** (Q2-b)。Step 3.5 の決定 (grep の構造 cell) は (b) の検査として残る (`fe2-marker-not-public`
ほか)。

**textarea の wrapping transformation (D15) の扱い (R1.3 で見つけ、R1.5 で置き場を変えた。PM 1824 問1)**: 案 (a) = `fe1` の
範囲に入れる (R1.3 / R1.4、PM 1767 (A)) / 案 (b) = slot の文案を出して umbrella の外へ hand-off / 案 (c) = umbrella の中の
自分の slice にする (`fe6` と同じ形)。

| 段 / 原則 | 選ぶ / 棄却 |
|---|---|
| 仕様 (step 5.10 は「value of the field element」。textarea の value は wrapping transformation を当てたもの) | 欠陥であることは仕様で決まる。範囲と置き場は原則の段 |
| TODO 先送り禁止 | (a) か (c)。実装できない理由が無い: 入力は API value と `cols` (どちらも `FormControlState` に在る) と `wrap` 属性。(b) は受け手を新しく作る先送り |
| One issue, one way | (a) か (c)。step 5.10 の読みは `collect_entry_list` の 1 か所で、(c) は `fe7` がその 1 か所の textarea の枝を差し替える (`fe6` が step 5.11 を同じ関数に足すのと同じ)。`fe1` と `fe7` の間、その 1 か所は base と同じ API value を読む: 新しい誤りではなく、slot ID の無い既知の誤りを comment で残すこともしない (umbrella の中の次の slice が受け手で、cell `fe7-textarea-wrap-hard` が red で待つ) |
| Edge-dense work (H11 の基準) | **(c)**。transformation は新しい algorithm (LF を入れる位置、数える単位、`wrap` の状態の持ち方が開いた問い: §6 F15) で、規則 5 の軸の外の 1 つである。(a) は `fe1` を CONTENT + PRED + 軸の外 = 3 にし、本節の基準で割る対象にする。R1.3 / R1.4 はこれを「CONTENT の枝の 1 つ (規則 2)」と数えていた: 枝の差し替えは instance だが、枝が呼ぶ algorithm は instance でない (A3-1) |
| Supported-surface testing | (a) か (c)。cell は同じ (`fe7-textarea-wrap-hard`: value が変わり、API value は変わらない) |
| Ideal over pragmatic | (a) か (c)。最終形は同じ |

(b) を選ぶ行は無く、(a) は Edge-dense work の行で棄却。**(c)** (D15、slice `fe7`)。PM 1739 が範囲に入れた台帳に無い欠陥
(D4 / D5 / D7) と同じ種類 (§4.10.22.4 の step の中身の欠け) で、PM 1767 (A) が範囲への追加を認め、PM 1824 問1 が置き場を
自分の slice に決めた (PM 1739 の範囲は変わらない。PM 1767 (A) の「`fe1` に残す」は PM 1824 が置き換えた)。LF を入れる
位置は仕様が implementation-defined とするので、決めるのは `fe7` の plan (§6 F15)。
**slice の名前**: `fe7`。本 umbrella の名前は 3 種類ある。数字は chain の中の位置 (`fe0` から `fe5`)。英字の `a` / `b` は
1 つの slice を割ったもの (`fe4a` / `fe4b`)。`r` は chain の中に差し込んだ、前の slice の形の写し (`fe2r`: `fe2` の marker と
sink の形の写しで、`fe2` の直後に着地する)。chain の外で、`fe1` の後ならいつでも着地でき、step 5 の値の algorithm を 1 つ足して
`collect_entry_list` の 1 か所に繋ぐ slice は、chain の末尾より後の数字を取る: `fe6` (dirname) がその先例で、D15 は同じ形
なので次の数字にする。`fe1w` のような英字の名前は採らない: 英字は「割ったもの」か「形の写し」で、D15 は `fe1` の形の写しでも
`fe1` の直後に固定されるものでもない。

**single の select の entry (D16) をどの単位が直すか (R1.4 の lens を R1.5 で置き換えた。PM 1824 問2 が決めた)**: 案 (a) = `fe1` が
step 5.6 を 1 つの枝にし、`init_select_options` に selectedness setting algorithm の step 5.1.1 を足す (R1.4) / 案 (b) =
`fe1` が 1 つの枝にし、`collect_entry_list` が single の時だけ最後の 1 つを選ぶ / 案 (c) = `fe1` は single の読みを base の
まま写し、1 つの枝と selectedness の書き手の全部を select の作業の単位が同じ単位で入れる。

| 段 / 原則 | 選ぶ / 棄却 |
|---|---|
| 仕様 (§4.10.22.4 step 5.6 は selectedness を読むだけ。single の「高々 1 つ」は selectedness の書き手が保つ: §4.10.7 の selectedness setting algorithm、reset algorithm、attribute change steps、option の selectedness を true にする時の規則) | (b) は棄却: 読み手が algorithm の step を持つ。(a) と (c) は最終形が同じ |
| 本番で黙って誤る slot を 0 に (paydown の終了条件 (c)) | **(c)**。(a) は書き手のうち init の 1 つだけを直して読みを替えるので、reset と `multiple` の付け外しの欠けを、base に無い誤った送信として出す (Q1-h の 2 つの場合: A2-1、A3-3)。base の single の読みは `fcs.value` で、その 2 つの場合に 1 つの枝より外れ方が小さい |
| One issue, one way | (c)。1 つの枝の読みと、それが前提にする不変条件の書き手を、同じ単位で 1 回で替える。(a) は selectedness の書き手を 2 つの単位 (`fe1` が init の step、select の単位が残り) に分け、「この書き手はどちらが直すか」を PR ごとに問うことになる |
| ECS-native first | 中立。option ごとの selectedness は派生値ではなく、option の第一の状態である (属性 `selected` は既定値で、dirtiness が分ける: HTML §4.10.10)。R1.4 の lens はこの行で selectedness を「derived」と書いていた (A2-4: 誤り)。「高々 1 つ」は状態の書き手が保つ不変条件で、どの案でも読み手は component を読む |
| TODO 先送り禁止 | (c) は先送りだが、受け手が在る: `#11-select-single-entry-list` (PM 1807。受け手は select の単位に変わった)、`#11-select-value-split-sot`、PM 1774 の順 (本 umbrella と Slice 1 の後)。`fe1` は single の枝に slot ID の comment を運ぶ |
| Edge-dense work | (c)。(a) は `fe1` に、既存の algorithm の実装を変える step を 1 つ足す (H11 の数え方で R1.4 が規則を後付けした所、A3-1) |
| Ideal over pragmatic | (c)。最終形は (a) と同じで、(c) は途中に base より悪い release を作らない |

(a) / (b) を選ぶ行は無い。**(c)** (Q1-h)。R1.4 の lens の結論のうち「不変条件は読み手で補わず、書き手の側に置く」((b) の棄却) は
変わらず、select の単位への入力として渡す (§7.4)。

**multiple の select の option の disabled の読みを `fe1` に残すか (R1.5 で (a) とした。R1.5a で L3 の driver が (b) に
覆した: PM 1824 問2 の理由の当てはめで、新しい PM の決定番号は無い。R1.4 の Step 4.5 の A5-5 が、この読みで PM 1805 の facet
の送信の経路の分が閉じると指摘していた)**: 案 (a) = `fe1` の multiple の枝は `is_option_disabled` を読む (R1.5) / 案 (b) =
`fe1` は multiple の枝も base の読み (`opt.disabled` の写し) をそのまま写し、slot ID の comment を運ぶ。読みを述語に替えるのは
select の作業の単位。

| 原則 | 選ぶ / 棄却 |
|---|---|
| 本番で黙って誤る slot を 0 に (PM 1824 問2 の理由: `fe1` は select に新しい観測できる誤りを入れない) | **(b)**。(a) は、述語の読みが古い option の list (§7.2 H6) の上で、disabled な optgroup の中で selected だった option を init の後に select から外した場合に entry を作る。base は写しの disabled で entry を作らない。R1.5 の §3.1 自身がこの変化を書いていた。(a) は base に無い誤った送信を `fe1` が出す形で、PM 1824 問2 が single について棄却したものと同じ形 |
| One issue, one way | **(b)**。select の entry の読みと selectedness の書き手の持ち主を、select の作業の単位の 1 つにする。(a) は step 5.6 の読みの変更を 2 つの単位 (`fe1` が disabled の読み、select の単位が 1 つの枝と出所) に分け、「この select の読みはどちらが替えるか」を PR ごとに問うことになる。R1.5 の lens が書いていた「分かれるのは selectedness と disabled の読みで、後者は selectedness の model に依らない」は、list の出所 (H6) を見ていなかった: disabled の読みも同じ list を読む |
| 仕様 (§4.10.22.4 step 5.6、§4.10.10 の option の disabled) | (b)。述語の読みが仕様どおりになるのは、述語を当てる option の list が仕様の list (select の子孫の option) である時だけである。list を直すのは select の単位で、読みを替えるのも同じ単位でよい。最終形は (a) と同じ |
| ECS-native first (述語が在る派生値は読む時に導く) | 中立。最終形はどちらも述語を読む。(b) は `fe1` の中で写しの読みを新しく書くのではなく、base の読みを slot ID の comment ごと運ぶ (Q1-g の disabled の読みは、述語を作る reconciliation の Slice 1 が先に替える: 読みを替える単位が別に在る点で同じ形) |
| TODO 先送り禁止 | (b) は先送りだが、受け手が在る: `#11-select-value-split-sot` (PM 1805 の facet、PM 1774 の順: 本 umbrella と Slice 1 の後)。`fe1` は multiple の枝に slot ID の comment を運ぶ |
| Edge-dense work | 中立。どちらも既存の述語の読み (H11 の規則 3) で、`fe1` の数は 2 のまま |

(a) を選ぶ行は無い。**(b)** (Q1-h)。読みの変更と cell `fe1-select-optgroup-disabled-dynamic` と PM 1805 の facet の閉じは、
select の作業の単位への入力として §7.4 に書く。

**submittable の category の判定をいくつ持つか (R1.5、A2-2)**: 案 (a) = `collect_entry_list` が step 3 の submittable を自分で
判定し、`is_submittable` は候補の判定だけが読む (R1.4) / 案 (b) = `is_submittable` を HTML §4.10.2 の category の唯一の判定に
し (button を含む)、button の除外は候補の判定の中の明示の条件にする。

| 原則 | 選ぶ / 棄却 |
|---|---|
| One issue, one way | (b)。(a) は 1 つの category に定義を 2 つ作り、片方は名前が category で中身が「候補の filter」のまま残る |
| 設計優先 (新しい型を足す前に既存の抽象で) | (b)。既存の関数を仕様の定義に合わせる。(a) は 2 つ目の判定を `collect_entry_list` の中に書く |
| Layering mandate | 中立。どちらも判定は engine-independent な crate の中 |
| TODO 先送り禁止 | (b)。候補の判定の答えは変えない (submit button を候補に戻すのは `#11-constraint-validation-candidate-coverage`) が、その slot が直す場所が名前のある 1 行になる |
| Edge-dense work | (b) で軸は増えない (H11 の規則 3) |

(a) を選ぶ行は無い。**(b)** (Q1-j)。

**serialize をどこで行うか (R1.6。R1.5a の full re-review の A1-1)**: 案 (a) = 口 (`NavigationRequest`) が entry list を運び、
shell の tail が drain の時に serialize する (R1.5a) / 案 (b) = entry list の型を `elidex-script-session` より下の crate に
下ろして (a) を保つ / 案 (c) = elidex-form の driver が step 26 の枝で serialize し、口は form に依らない POST の body を運ぶ。

| 段 / 原則 | 選ぶ / 棄却 |
|---|---|
| 仕様 (§4.10.22.3 の step 26 の枝が serialize し、plan to navigate は URL と POST resource を受ける) | **(c)**。(a) と (b) は serialize を task の後 (drain) に置く。送信内容は同じだが、仕様の置き場ではない |
| Layering mandate | (c)。(a) は口の型が elidex-form の `EntryValue` / `FormDataEntry` を名指すことになり、`elidex-script-session` → elidex-form の依存が循環を作る (elidex-form は `elidex-script-session` に依存している)。(b) は循環を避けるためだけに送信の型を下の crate に動かす。algorithm (serialize、URL の式) を shell に置くのは (a) と (b) |
| One issue, one way | (c)。form の送信の経路の serializer は base で既に elidex-form に 1 つ在り、呼ぶ場所を driver の 1 か所にする。step 12-26 の式が shell と elidex-form に分かれない (engine の全体では urlencoded の serializer は 2 つ在る: 一本化の受け手は Q4-d の 1、PM 1842 (5)) |
| Edge-dense work | (c) で軸は増えない (NAV と PATH の中、§2)。`fe4b` の数は 1 から 2 になるが、基準 (3 以上) の内 (H11) |
| Concurrency by ownership and phases | 中立。どの案も navigate は intent で shell の phase に渡る |
| TODO 先送り禁止 | (c)。base の tail の「multipart は urlencoded で送る」は slot ID の無い先送りで、移す時に `#11-form-navigation` の ID を付ける |

(a) / (b) を選ぶ行は無い。**(c)** (Q4-d)。

**step 12-26 の入力を誰がいつ読むか (文書の URL をどこで読むか)**: 案 (a) = task の本体が解く / 案 (b) = 入口が読んで driver に
引数で渡す / 案 (c) = driver を 2 段 (step 1-11、step 12-26) に割り、入口が間で読んで渡す / 案 (d) = driver がその step で sink の
状態の読みを呼ぶ / 案 (e) = 文書の URL を document の entity の component にして driver が読む (component と書き手を本 umbrella が
足す)。

| 段 / 原則 | 選ぶ / 棄却 |
|---|---|
| 仕様 (§4.10.22.3: step 12-17 は plan to navigate の前。step 13 は script を走らせる step 5.6 / 7 の後) | (c) (d) (e)。(a) は、解析に失敗する 2 回目の送信が前の予約を消し (`fe4b-action-parse-failure-keeps-previous-plan`)、scheme を知らずに serialize する。(b) は、`submit` / `formdata` の listener が `pushState` した送信を listener の前の URL で解く (`fe4b-document-url-read-at-step-13`) |
| One issue, one way | (d)。(b) と (c) は step の時点を決める場所を入口ごとに持つ (script の入口 2 つ、`HostDriver` の実装、旧経路): Q4-a が消した「入口ごとの algorithm」が、入力の読みの形で戻る。(c) は step の順を入口が握る |
| Security by structure | (d) / (e)。入口が渡す形は、渡し忘れと古い写しが構造に残る (H2 の forms flag の行と同じ) |
| ECS-native first | 最終形は document の事実の読み。ただし文書の URL の home は `#11-document-base-url` の plan が決める (台帳 `:658`、`:665`、PM 339)。(e) はその決定を先取りし、書き手を 2 か所にする。(d) は読みを sink の method 1 つに閉じ、消す受け手を名指す |
| Layering mandate | (d)。VM の実装は値を返すだけで、式と順序は elidex-form。(a) は順序を host の task の本体が握る |
| Edge-dense work | (d) で軸は増えない (状態を読む種類の instance、H11)。(e) は新しい保持と書き手で軸の外の 1 つが増え、`fe4b` が 3 になる |
| TODO 先送り禁止 / 後方互換性は維持しない | (d) の一時の口は、消す受け手 (`#11-document-base-url`) を method の doc comment と §7.2 H18 に書く。残る差 (解析の base、encoding) も同じ slot の ID を解析の位置に書く |

(a) (b) (c) を選ぶ行は無い。(e) は最終形の候補だが、今入れることを ECS-native first (home は未決) と Edge-dense の行が棄却する。
**(d)** (Q4-b、Q4-d の 4)。割れた行は無い。
R1.9: (d) が読む値が form document の URL であることは、`fe4b` の前提の辺 2 つ (§5.1) に依る。案の選択には効かない: どの案も、
値の出所は同じ VM の `current_url` か、listener の変更を含まない shell の写しである ((e) は書き手を本 umbrella が足す案で、ECS-native first と
Edge-dense work の行が棄却している)。R1.10: 2 つの辺の後で成り立つ条件は、裁定の不変条件 2 の形で書く (Q4-d の 4)。

**form に属する control の列挙が何を返すか (R1.6。A2-1、A4-1)**: 案 (a) = `form_owned_controls` は `FormControlState` を持つ
ものの全部を返し、読み手は kind で絞る (R1.5a) / 案 (b) = listed element を返し、読み手が自分の category で絞る (reset は
要素の種類で resettable)。仕様の段で決まる: form owner を持てるのは form-associated element で (§4.10.2)、そのうち `form` 属性で祖先でない form と関連づくのが
listed element である (§4.10.18.3 の reset the form owner の step 3。R1.7、G5: R1.6 は「listed element だけ」と書いていた。
meter と progress は form-associated でないので結論は同じ)。reset step 2 は
resettable (input の全状態を含み、`<button>` を含まない)、step 3 は submittable。kind は `<button>` と
`<input type=submit|reset|button>` を区別しないので、(a) の「kind で絞る」は resettable を表せない。**(b)** (Q1-e)。One issue,
one way も (b): form owner を書く 2 つの所 (init と reconciler) が同じ「listed か」を通り、書いた経路で所属が変わらない。

**directionality の定義の置き場 (R1.6。A1-3)**: PM 1837 が architect の裁定 r1
(`handoff/architect/rulings/2026-12-13-directionality-definition-placement.md`) を採った。lens はその裁定に在り、全行が
「契約 (定義は 1 つ) を保ち、置き場を下げる」である。本 memo は結論を §7.3 の Q-g に写す。

**割れた問い**: 無い。PM に残すのは、知らせること (台帳の側の食い違い) と、登録・記録の依頼だけである
(§7.3。R1 の OQ-6 = 既存の slot の本文への facet の追記は PM 1751 で、D15 の範囲と候補の判定の束ねは PM 1767 で、D15 の
置き場・D16 の持ち主・H11 の数え方は PM 1824 で、reset の slot と select の slot の Re-eval は PM 1836 で、directionality の
置き場は PM 1837 で、crlf の slot の受け手と Trigger・serializer の一本化の受け手・step 12 / 17 の直しの置き場は PM 1842 で決着)。

## §5. The program

### §5.1 slice と依存

R1 で変えたのは 1 か所: R0 の `fe4` を `fe4a` と `fe4b` に割った (理由は §4 の H11。`fe0`-`fe3`、`fe5`、`fe6` の
切り方と持ち主は R0 のまま)。R1.1 で `fe2r` を足した (PM 1751。§4 の lens)。R1.5 で `fe7` を足し、`fe1` の範囲を狭めた
(PM 1824: D15 は `fe7` へ、D16 と selectedness setting algorithm の step 5.1.1 は select の作業の単位へ。§4 の lens)。

| slice | 範囲 | 閉じる slot / 欠陥 | 依存 | DOM-Codex に渡せるか |
|---|---|---|---|---|
| `fe0` (PR-0) | submit button の述語 (§1.5)。`is_submit_button` を唯一の定義にし (定義は `elidex-form-core` に移し、`elidex-form` は re-export: P0-b)、意味の読み手を収束。button の `type` getter | `#11-button-type-auto-state` (D13) | なし | **可** (per-PR plan が variant の形と読み手の一覧を確定した後) |
| `fe1` (PR-1) | entry list の中身: `form_owned_controls`、`collect_entry_list`、`EntryValue`、step 3 の submittable (`is_submittable` を §4.10.2 の唯一の判定に。button の除外は候補の判定の明示の条件に: Q1-j)、step 5.1 (datalist は `has_datalist_ancestor` (NEW)、disabled は `is_effectively_disabled`。submitter にも掛かる)、5.6 (single も multiple も base の select の扱いの写し + slot ID の comment。読みの変更は select の単位: Q1-h)、5.8.1、5.9、5.10 (textarea は base と同じ API value。transformation は `fe7`)、submitter の位置。4 つの呼び出しの置き換え (shell の `handle_form_submit` は `collect_entry_list` を呼ぶ。`build_form_submission` の末尾追加は削除)。ctor の引数の検査。`reset_form` の列挙 (`form_owned_controls` を要素の種類で resettable に絞る: `is_resettable` (NEW)、Q1-e)。`form_owner` の初期化を listed な kind の 1 か所に (select / textarea / output) し、reconciler の `"form"` の腕も同じ `is_listed` (NEW) を通す。`#11-form-entry-dirname` の comment を step 5.11 の位置に運ぶ (閉じるのは `fe6`) | `#11-form-entry-hidden-charset` (D1)、`#11-form-requestsubmit-submitter-entry` (D3)、`#11-form-entry-datalist-ancestor` (D5)、`#11-form-disabled-submitter-entry` (D17)、D6、D8、D9。R1.5 で外れたもの: `#11-select-single-entry-list` (D16 → select の単位)、D15 (→ `fe7`) | `fe0`、reconciliation の umbrella の Slice 1 (Q1-g。R1.3 の L1。R1.4: Slice 1 は候補の判定の切り替えを含む、PM 1767 (B)) | **可** (per-PR plan が §6 の F14 / F16 / F18 の形を確定した後。Q3 に触れない。R1.5、A3-4: R1.4 は条件なしの「可」だった) |
| `fe2` (PR-2) | `FormEventSink` と `construct_entry_list`、marker `ConstructingEntryList`、ctor の formdata と InvalidStateError、requestSubmit の構築を同じ関数へ (戻り値が `None` なら `formdata` を発火せずに戻る。requestSubmit の step 2 は `fe4a`: R1.2、J1) | `#11-formdata-constructor-formdata-event` (D2)、D10 のうち constructing の marker と構築の再入 | `fe1` | **不可** (L3。GC の rooting、再入、identity) |
| `fe2r` (R1.1) | `reset()` の locked for reset (Q2-e から Q2-i): marker `LockedForReset`、`form_reset_method` (`reset()` の step 1-4)、`run_form_reset` (§4.10.23 の reset step 1-2)、sink の `fire_reset` (NEW)。`native_form_reset` を `form_reset_method` の呼び出しだけにする。shell の `handle_form_reset` には触れない (`fe5`) | `#11-form-reset-reentrancy-lock` (D14 のうち flag: script の経路の再帰。PM 1791、PM 1836) | `fe2` (sink。`reset_form` の列挙を入れる `fe1` は `fe2` 経由) | **可** (`fe2` の着地の後。marker・全出口で下ろす・sink の method の形は `fe2` の写しで、per-PR plan が `fire_reset` の signature を確定した後) |
| `fe3` | validation を elidex-form へ: `statically_validate_constraints` / `interactively_validate_constraints`、要素単位の `check_validity` / `report_validity`、sink の `fire_invalid` (NEW)。form と要素の `checkValidity` / `reportValidity`、requestSubmit が同じ関数を呼ぶ。`run_form_check_validity` と host の要素単位の発火の組み立てを削除。候補の判定 (`is_constraint_validation_candidate`) はそのまま呼ぶ: disabled の読みの切り替えは `fe3` の範囲から外れた (R1.4、PM 1767 (B)。reconciliation の Slice 1 で済んでいる、Q1-g) | `#11-form-validation-snapshot-before-invalid-events` | `fe2` (sink) | **可** (per-PR plan が sink の method と戻り値の型を確定した後。移設と順序の変更で、判断は plan に書ききれる) |
| `fe4a` | driver `submit_form` の step 1-11: step 2 (constructing の marker の読み。requestSubmit の分を含む)、marker `FiringSubmissionEvents`、`cannot_navigate` と `is_fully_active` (Q4-h)、step 4 (Q4-e)、`requestSubmit` と `submit()` を driver へ、sink の `fire_submit` / `close_dialog` (NEW)。step 12 以降は base の VM と同じく何もしない | `#11-form-requestsubmit-reentrancy-guard` (D10)、D11 のうち「`submit()` が algorithm を走らせる」、`#11-form-navigation` の member のうち cannot navigate と step 4 | `fe2`、`fe3`。**merge だけ**が `fe4b` の前提 2 つの着地を待つ (R1.9a、PM 1871 の訂正、12-19。plan / review / 実装は待たない。R1.10、PM 1879: 待つ相手は redirect の PR と、fragment の program の該当の slice 1 本だけ。表の後) | **不可** (L3) |
| `fe4b` | plan to navigate (Q4-c): component `PlannedNavigation`、`take_planned_navigation`、sink の `queue_planned_navigation`、`PendingTask::FormNavigation`、`NavigationRequest` に form に依らない POST の body を足す (struct literal の 3 か所: `location.rs:121`、`:268`、`window_dialogs.rs:236`。base の数で、辺 (b) の後は口に書くのは engine の navigate の入口の 1 か所)。task の本体は口に代入せず、その入口を、予約の URL と documentResource で呼ぶ (R1.10、Q4-c の 3)。step 12-17 と step 26 の http(s) の行の serialize を driver が plan の段の前に仕様の順で行う: 式は shell の tail から elidex-form に移す (Q4-d。serializer の中身は変えない。multipart の代替の分岐は `#11-form-navigation` の、解析の位置は `#11-document-base-url` の ID の comment を付けて運ぶ)。文書の URL は driver が step 13 で sink の `document_url` (NEW。状態の読みの 2 つ目で、一時の口) から読む。仕様との差 4 つを直す (R1.7、G7、PM 1842 (6)): 空の `formaction`、`formenctype` と enctype の state の正規化、空の entry list の GET の `?`、POST の fragment。口の drain は 2 つ (thread-mode、app-mode) とも POST の resource を運ぶ: app-mode は `navigate` と load の道、`deferred_navigation` の型 (R1.7、G2。R1.10: navigate の step 16 の条件は shell に足さない、Q4-d の 5)。shell の drain は navigate するだけになり、shell の旧経路も同じ関数を呼ぶ (文書の URL は `submit` の dispatch の後に engine の `current_url()` を読み、返った URL を `resolve_nav_url` に通す)。token は process で一意 (G4) | D11 の残り (`submit()` / `requestSubmit` が navigation に届く。口が drain される文書で: iframe の文書は §7.2 H19)、`#11-form-navigation` の member のうち「navigation に届く」と「serialize を送信の algorithm の中で行う」 | `fe4a`。umbrella の外の前提 2 つ (R1.9、PM 1871。R1.10、PM 1879。表の後の辺 (a) (b)): redirect の PR、`#11-script-fragment-navigation-synchronous-url` の program の該当の slice | **不可** (L3。engine と shell の間の契約) |
| `fe5` | shell の入口を driver へ: `HostDriver::submit_form`、`form_button_activation` / `default_button` / `blocks_implicit_submission` / `implicit_submission` (Q4-g)、click と Enter が通る shell の 1 か所。`handle_form_submit` の中の algorithm と `DispatchEvent::new("submit")` を削除。`collect_entry_list` を crate 内に閉じる。R1.1: reset button の入口を `HostDriver::reset_form` (NEW) → `run_form_reset` に寄せ、`handle_form_reset` の中の `DispatchEvent::new("reset", …)` と `reset_form` の直接の呼び出しを削除 (Q2 の末尾) | D7、D12、D14 の残り (reset の経路の 2 本立て)、`#11-implicit-submission-default-button-and-field-count`、`#11-form-navigation` の member のうち shell の経路の cannot navigate と step 4 (A96 の義務の残り。IBP-sandbox の C34 / C35 の期待値はここで変わる) | `fe4b`、`fe0`、`fe2r` | **不可** (L3。shell と engine の境界、bracket) |
| `fe6` | dirname: `directionality` (定義は 1 つ。置き場は PM 1837 の 3 条件を満たす crate で、当てはめでは `elidex-form-core`) と step 5.11。`elidex-dom-compat` の `push_dir_attr` の `auto` の枝を同じ定義の呼び出しに替える (同じ PR、PM 1837) | `#11-form-entry-dirname` (D4、PM 1821) | `fe1` | **可** (per-PR plan が directionality の signature と置き場を確定した後。「定義は 1 つ」と置き場の条件は §7.3 Q-g で決まっている) |
| `fe7` (R1.5、PM 1824 問1) | textarea の value: textarea wrapping transformation (HTML §4.10.11。定義は `elidex-form-core` に 1 つ) と、step 5.10 の textarea の枝をその value の読みに替えること。API value は変えない | D15 (slot は無い: PM 1767 (A)) | `fe1` | **可** (per-PR plan が §6 F15 の形 — LF を入れる位置、数える単位、`wrap` の状態の持ち方 — を確定した後。`fe6` と同じ形) |

順序: `fe0` → `fe1` → `fe2` → `fe2r` → `fe3` → `fe4a` → `fe4b` → `fe5`。chain の外に `fe6` と `fe7` が在り、辺はそれぞれ
`fe1` → `fe6`、`fe1` → `fe7` (R1.5) の 1 つずつである。umbrella の外からの辺が 3 つ在る:
**reconciliation の umbrella の Slice 1 → `fe1`** (R1.3、L1、Q1-g) と、`fe4b` の前提の 2 つ (R1.9、下の表)。`fe4a` の merge も同じ 2 つの着地を待つ (R1.9a、下の段落)。`fe0` はこの辺に掛からないので、Slice 1 と並行に進められる。
`fe1` の用意ができた時に Slice 1 が未着地なら、L3 が Slice 1 を先に着地させる。
**この辺は architect の再提出の依存の順の入力である** (R1.4): `dependency-order.md` に載せる辺は「reconciliation の
umbrella の Slice 1 (述語 + `:disabled` / `:enabled` + step 5.1 の読み手 + constraint validation の候補の判定、PM 1767 (B))
→ `fe1`」の 1 つで、`fe3` の前提 (候補の判定が述語を読んでいる) は `fe1` → `fe2` → `fe3` の順を通じてこの辺が満たす。
Slice 1 の後ろに在るその umbrella の Slice 2 / 5 と本 umbrella の間に辺は無い。select の作業の単位 (Q1-h の受け手) との間にも
辺は足さない: その単位は PM 1774 で本 umbrella と Slice 1 の後に置かれている (§2 の外との交点)。技術の辺としては `fe1` → select の
単位が在る (その単位が書き換えるのは `fe1` が作る `collect_entry_list` の select の所)。`dependency-order.md` の X42 はその
技術の辺を書いている: 本 memo が足さないのは日程の辺 (umbrella 全体の後、PM 1774) で、技術の辺を否定していない。
**`fe4b` の前提の辺 2 つ** (R1.9、PM 1871。D-1、D-2。R1.10、PM 1879)。どちらも本 umbrella の slice ではなく、L3 が `fe4b` の前に着地させる。
(b) の供給元は、自分の umbrella を持つ別の program の slice 1 本である (R1.10)。2 つの前提の間にも辺が在り、全体は
**(a) redirect の PR → (b) の slice → `fe4b`** の 1 本の列になる (本 umbrella に入る辺の数は 2 のまま)。
辺は `fe4b` の前提である。それに加えて、**`fe4a` の merge だけが同じ 2 つの着地を待つ** (R1.9a、PM 1871 の訂正、12-19): `fe4a` の plan、
review、実装は待たず、`fe0` から `fe3`、`fe2r`、`fe6`、`fe7` は何も待たない。理由は下の制約の既存の規則である (3 つで待つ。
driver だけが在って shell の旧経路が残る状態を、期限の無いまま main に置かない): `fe4a` が merge された後に `fe4b` が前提を
待つと、その状態が前提の着地まで続く。辺を置く理由は 2 つである。(1) `fe4b` の driver と旧経路は文書の
URL を VM の `current_url` から読み (Q4-d の 4 / 5)、base ではその値が次の 2 つの場合に文書の URL でない (§8 M60)。
(2) (b) だけの理由: form の task が口に届くと、step 16 に当たる navigation と step 21 に届く navigation が 1 枠を争う (Q4-c の 1。
R1.10、E-1)。

| 辺 | 何が着地するか | 無いまま `fe4b` を着地させると誤ること |
|---|---|---|
| (a) redirect の PR → `fe4b` (branch `nav-redirect-document-url`。slot は無い) | cross-document の commit の所の全部が、load された文書の URL (`LoadedDocument` の `url`。redirect の後の response の URL) を文書の URL に使う: engine の `current_url`、session history の entry、chrome への通知。navigation の種類に依らない (traversal と reload を含む: HTML §7.4.5 の create navigation params by fetching の step 21 の中の 21-22)。redirect は要求の fragment を引き継ぐ (Fetch の location URL の step 4)。commit の所の一覧の home はこの PR の plan で、本 memo は写しを持たない (R1.10、E-3。§6 F19 の (c))。この PR は (b) の slice の前提でもある (入口は step 16 を文書の URL と比べる) | redirect した load の後の文書で、action が空か相対の送信が、redirect の前の URL に対して解かれる。旧経路では base から後退する (base は `pipeline.url` = load された文書の URL で解く)。driver の経路 (`requestSubmit` / `submit()`) は、初めて navigate する時から誤る |
| (b) `#11-script-fragment-navigation-synchronous-url` の program の slice → `fe4b` (Owner L3、Re-eval 2027-01-15。R1.10、PM 1879: architect の裁定 r1。program は `dependency-order.md` の X43 で、自分の umbrella を持つ。辺が付くのは program の全体ではなく、engine の側の起点について不変条件を供給する slice 1 本。その slice は (a) の後) | engine の navigate の入口。範囲は **engine → shell の口の書き手の全部** (base では `location` の href / assign / replace、reload、`window.open` の自分宛て。`fe4b` からは form の task) で、一覧ではなく「口に書く関数は 1 つ」で保つ。入口は step 16 の 4 条件を口に書く前に評価し、当たれば呼び出しの中で fragment navigation を適用して (文書の URL と session history の entry が同期に変わる)、口に入れない (HTML §7.4.2.2 の navigate の step 16、§7.4.2.3.3 の navigate to a fragment の step 13-14)。その slice の後、口を drain する 2 つの shell (thread-mode、app-mode) は、drain した要求について step 16 を決め直さない。shell が起点の navigation は範囲の外 | (1) `submit` / `formdata` の listener が `location.href = "#b"` をした、action が空の GET が、`…?a=1#b` でなく `…?a=1` に送られる (step 13 が古い URL を読む。この値の誤りは base の旧経路にも在る)。(2) form の intent が、口に残っている fragment の intent を上書きし、`#b` の entry が作られない。(3) (R1.10、E-1) fragment navigation になる form の GET の intent (`location.assign("/y"); form.submit()` で、form の宛先が文書の URL と fragment だけ違う) が、先に始まった `/y` の intent を上書きし、`/y` が load されない (仕様では `/y` の navigation は続く)。2 つの form (A が cross-document、後の B が fragment) でも同じ。(2) と (3) は、`requestSubmit` / `submit()` が口に届くのが `fe4b` からなので、`fe4b` が作る後退 (Q4-c の 1) |

2 つの前提は `fe4a` の merge より前に着地するので、`fe4a` から `fe5` の間に入らない (下の制約。R1.9 の「form の PR でないので
制約に当たらない」は取り下げた)。
**その slice が供給するものの範囲** (R1.10): 裁定は、`fe4a` の merge の前に要るものを「不変条件 1〜4 を engine の側の起点について、
口を drain する 2 つの shell の両方で成り立たせる slice」と書き (答え (1))、辺 (b) が付く slice を「不変条件 1 と 2 を engine の側の
起点について供給する slice」と書く (答え (2))。本 umbrella が `fe4b` の前に要るのは Q4-c の 1 の (i)-(iv) である (不変条件 1、2、4 と、
cell が entry を観測するための 3)。program の umbrella が 1 と 2 の slice と、3 と 4 の slice を別に切った場合に、辺と `fe4a` の merge の
待ちがどちらに付くかは、裁定の 2 つの文からは決まらない。本 memo は決めない: PM に戻す点として §7.3 に書いた。
**日程** (R1.9a、PM 1871 の訂正、12-19。R1.10、PM 1879): fragment の program の plan (自分の umbrella) は、`fe4a` の実装より前に
始める (裁定と PM 1879 は、始める時期を変えていない。変わったのは形である: slot の単位の plan 1 本ではなく、umbrella を architect の
構造 review に出し、その後に plan-review を通し、slice ごとに per-PR plan を書く)。slot の Trigger は「`fe4a` の merge の前」で、
Re-eval 2027-01-15 は backstop である。**`fe4a` の merge が待つのは、redirect の PR と、その program の該当の slice 1 本だけで、
program の全体ではない** (裁定の答え (3): 範囲が広がって変わるのは待ちの長さだけで、form の slice は切り直さない)。program の
umbrella が、その slice を他から切り離せないと分かった時は、PM に戻す (待ちを延ばすか、窓の規則を緩めるかは日程の判断で PM)。
engine が同期に適用した fragment navigation を、shell の `pipeline.url` と session history がいつ、どの道で受けるか (裁定の
不変条件 3: `pushState` / `replaceState` と同じ順序つきの 1 本の道) も、その program が設計する (本 memo は決めない。cell
`fe4b-fragment-navigation-in-submit-listener`、`fe4b-form-get-fragment-navigation`、`fe4b-location-assign-then-form-fragment`、
`fe4b-two-forms-later-fragment` の entry を観測する所はその設計に従う)。
2 つが main に在ることは `fe4b` の plan が確かめる (§6 F19 の (c) と (e))。前提の側の test と `fe4b` の cell の分担は、§5.3 の該当の cell の
「分担」に書いた。2 つの辺は、Slice 1 の辺と同じく architect の依存の順の入力である (`dependency-order.md` の v63 が、X43 と
辺 D-1 → X43 の該当の slice → `fe4b` を書いた: 裁定の処分の記録による。本 memo からは確かめていない)。
**DOM-Codex との着地の順** (R1.4。R1.5 で事実を直した、A5-3): R1.4 が重なりの相手として書いた X38 K は着地済みである
(#1003 `b8ae05a2`、base に在る。`reconciler.rs` の `AttributeChange` の腕を触った: §8 M41)。DOM-Codex の今の単位
(normalize-mutation-records) は `reconciler.rs` に触れない (PM が確かめた)。今の時点で着地の順を決める重なりは無い。規則は
残す: 本 umbrella の slice と辺の先の Slice 1 のうち `elidex-form` の `reconciler.rs` に触れ得るものの実装を始める時に、L3 の
driver が PM に知らせ、その時点の DOM-Codex の単位と重なれば PM が着地の順を決める。どの slice が触れるかは per-PR plan が
書く (umbrella の時点の候補: `fe1` — `"form"` の腕が `is_listed` を通る (Q1-e、R1.6)。`fe7` — §6 F15 で `wrap` の状態を `FormControlState` に持つと決めた場合の腕。Slice 1 / 2 —
`fcs.disabled` の書き手の片づけ)。`fe2r` は `fe2` の後、`fe4a` の前に着地
させる (`fe5` が依存し、`fe4a` から `fe5` の間には他の form の PR を挟まないため)。`fe3` との前後はどちらでもよい
(重なるのは sink の trait と VM の実装の file)。既定は `fe2` の直後で、release の abort を早く閉じる。`fe6` と `fe7` は `fe1` の
後ならいつでもよく、互いの前後もどちらでもよい (他と file が重なるのは `collect_entry_list` の隣り合う 2 か所: step 5.10 と
5.11。§2 の「`fe7` との交点」)。ただし `fe4a` から `fe5` の間には挟まない (下の制約)。
**CS (cite-sweep) の comment の PR** (R1.7、G6、PM 1842 (7)。R1.7b: **着地済み**、#1021 `207d83d1`): `elidex-form` の
`submit.rs` の `encode_form_urlencoded` の doc comment (`:42-47`) に `#11-form-urlencoded-crlf` の ID と欠けの説明が在る。
`fe1` は関数の入力の型を `EntryValue` に替える時にこの comment を保ち、`fe4b` は呼ぶ場所だけを動かす。`fe1` が自分で同じ
comment を書くことはしない (2 つになる)。着地で動いた `submit.rs` の行 (正味 +3) は、本 memo では引き直した (§8 M54)。

**slice ごとの shell の送信の経路** (R1 で足した。§4 の H10 で (ii) を選んだ結果。中間のための関数は作らない):

| この slice の後 | shell の click / Enter が通る経路 | entry list | `formdata` | validation / flag | navigation |
|---|---|---|---|---|---|
| base | `handle_form_submit` → `build_form_submission` | `build_form_submission` の中 (submitter は末尾、D8) | 発火しない (D7) | なし | shell が同期に `navigate_submission` |
| `fe0` | 同上。入口の判定が `is_submit_button` になる (`fe0-click-commandfor-button-no-submit`) | 同上 | 同上 | 同上 | 同上 |
| `fe1` | `handle_form_submit` → `collect_entry_list` → `build_form_submission` (entry list は引数) | 正準の純関数 (D8 は shell の経路でも直る、`fe1-shell-click-submitter-entry`) | 発火しない | なし | 同上 |
| `fe2`、`fe2r`、`fe3`、`fe4a` | `fe1` と同じ (`collect_entry_list` は公開のまま、crate の外の呼び出しは shell のこの 1 か所) | 同上 | 発火しない | なし (marker を読まない) | 同上 |
| `fe4b` | `fe1` と同じ。script の入口だけが予約 → task → intent を通る | 同上 | 発火しない | なし | shell の経路は同期のまま (予約を通らない)。serialize と URL の式は、driver と同じ elidex-form の関数を呼ぶ (Q4-d の 5) |
| `fe5` | `HostDriver::submit_form` → driver | `construct_entry_list` | 発火する | driver | 予約 → task → intent → drain |

`fe1` から `fe5` の前まで、shell の経路は「base の shell の経路 + `fe1` の中身の修正」で、base の 2 本立てより
悪くならない。`fe2` から `fe4a` の各 plan は shell の送信の経路に触れない。触れるのは `fe1`、`fe4b`、`fe5` である (R1.10、E-6。
R1.9a までは「`fe1` と `fe5` だけ」と書いていた): `fe4b` は、旧経路の step 12-26 の式を elidex-form の純関数の呼び出しに替え、
文書の URL の読みを engine の `current_url()` に替える (Q4-d の 5、上の表の `fe4b` の行)。経路の形 (同期に navigate する、
予約を通らない) は `fe5` まで変わらない。

**`fe2` から `fe4a` の前までの script の requestSubmit** (R1.2、J1): host の `native_form_request_submit` は base の順
(submitter の検査 → validation → `submit` → 構築) のままで、`fe2` で変わるのは構築が `construct_entry_list` になること
だけである。`formdata` の listener から同じ form に `requestSubmit()` を呼ぶと、内側は validation と `submit` を
もう 1 回走らせ (step 2 の欠け。base と同じ)、構築が `None` を返すので `formdata` を発火せずに戻る。base の無限の
再帰はここで止まる。host は `ConstructingEntryList` を読まない (Q2-b の読み手の集合のまま)。step 2 どおり内側が何も
発火せずに戻るのは `fe4a` で、`#11-form-requestsubmit-reentrancy-guard` はそこで閉じる。`fe2` で elidex-form に
step 2 の判定の関数を先に作る案は採らない: `fe4a` の driver と 2 つ目の入口になる。

**slice ごとの reset の経路** (R1.1。中間のための関数は作らない):

| この slice の後 | `form.reset()` (script) | reset button の click (shell) |
|---|---|---|
| base | `native_form_reset`: `dispatch_simple_event` で `reset` を発火 → `reset_form`。flag なし (D14) | `handle_form_reset`: `find_form_ancestor` → `DispatchEvent::new("reset", …)` → `reset_form` |
| `fe1` | 同上。`reset_form` の列挙が `form_owned_controls` になる | 同上 (列挙は同じく替わる。reset する form の決め方は祖先のまま) |
| `fe2r` | `form_reset_method` → `run_form_reset` → sink の `fire_reset` → `reset_form` | `fe1` と同じ (`fe2r` は shell に触れない。flag を見ないのは仕様どおり) |
| `fe5` | 同上 | `form_button_activation` の `Reset { form }` → `HostDriver::reset_form` → `run_form_reset` |

制約:

- **`fe4a`、`fe4b`、`fe5` は続けて着地させる。** この間、shell の旧経路 (`handle_form_submit` の自前の
  algorithm) と driver が並ぶ。base の 2 本立てと同じ形で悪化はしないが、One issue, one way の中間状態
  なので、間に他の form の PR を挟まない。`fe4b` と `fe5` の plan は `fe4a` の plan-review と同じ pass で出す。
  **§6 の F4 の答えは、`fe4a` を merge する前に出す** (R1.2、J4。R1.3 の L5 で測り方と F6 の扱いを直した)。測るのは
  `fe4a` の plan で、`fe5` に依らない probe を使う: shell の入口は `fe5` まで driver を通らないので、`fe5` の cell を
  red で走らせても `fe4a` の merge の前には証拠が出ない (§6 F4)。F4 が否定で `fe5` が止まる (microtask checkpoint の
  修正を待つ) なら、`fe4a` と `fe4b` も merge せず、3 つで待つ。driver だけが在って shell の旧経路が残る状態を、期限の
  無いまま main に置かない。待つ間の受け手 (直す側の slot) と再評価の日付は、その時点で PM に出す。
  **同じ規則で、`fe4a` の merge は `fe4b` の前提 2 つ (redirect の PR と、`#11-script-fragment-navigation-synchronous-url` の program の該当の slice 1 本) の
  着地を待つ** (R1.9a、PM 1871 の訂正、12-19。上の「`fe4b` の前提の辺 2 つ」)。待つのは merge だけで、`fe4a` の plan、review、実装は
  進める。前提が未着地の間は `fe4a`、`fe4b`、`fe5` の 3 つで待つ。受け手と日付は既に在る: fragment の slot (Trigger は
  「`fe4a` の merge の前」、Re-eval 2027-01-15 は backstop) と、redirect の PR。待つ相手は program の全体ではなく、
  その slice を切り離せない時は PM に戻す (R1.10、PM 1879。上の「日程」)。
  F6 はこの「3 つで待つ」規則から外した: F6 の答えは `fe1` の plan で出る (`fe1-shell-click-submitter-entry` が既に
  前提にしている)。否定なら fixture の PR は他の slice に依らない単独の PR なので、`fe4a` の merge の前に着地させれば
  足り、3 つを止める理由にならない (§6 F6)。
- **sandbox の step 4 は navigation より先に着地する。** `fe4a` が step 4 を入れ、`fe4b` が navigation を入れる
  (R0 の「同じ commit」の制約は slice の順になった)。`fe4b` を `fe4a` より先に着地させない。
- **1000 行の file** (R1.5 で `4e4fe923` で測り直し、test の file を足した: A5-6、§8 M46。R1.6: `88507838` までに行数が変わったのは
  `submit.rs` と `submit_tests.rs` だけ、§8 M50)。source: `elidex-form-core`
  `lib.rs` は 996 行、shell の `event_handlers.rs` は 953 行、VM の `event_target_dispatch.rs` は 874 行。`lib.rs` に触れるのは
  `fe0` (kind の分類) と **`fe1`** (`from_element` の `form_owner` の初期化、`is_submittable`) の両方で、`fe5` は
  `event_handlers.rs` に触れる。この 3 つの plan は、行を足す前に CLAUDE.md「1000-line debt」の判断 (cohesion seam があれば
  単独の prereq split) を書く。
  **`elidex-form-core` に足す関数の置き場** (R1.7、G9。R1.6 は `fe0` / `fe1` / `fe6` が `lib.rs` に関数を足す前提のまま、置き場を
  書いていなかった): `lib.rs` は残り 4 行なので、新しい関数は `lib.rs` に置かない。`is_submit_button` (`fe0`、P0-b)、
  `is_listed` / `is_resettable` の核と wrapper (`fe1`、Q1-e)、`directionality` (`fe6`) は、どれも `lib.rs` の外の module に置く
  (category の述語は 1 つの module、directionality は自分の module。名は各 plan)。`lib.rs` に入る変更は、既存の式の書き換え
  (`from_element` の `form_owner` の初期化、kind の分類) と re-export だけである。それでも `lib.rs` が 1000 行を超える場合は、
  **`fe0` の plan が、`fe0` の前に単独の prereq の split を置く** (`fe0` が最初に触れる。split を行う PR は 1 つ: §7.4 の (5))。
  `fe6` が触れる `elidex-dom-compat` の `presentational.rs` は 914 行 (`push_dir_attr` の `auto` の枝を定義の呼び出しに
  替えるので、行は減る見込み。増える場合は `fe6` の plan が同じ判断を書く)。`fe4b` が触れる shell の `app/mod.rs` は 898 行
  (`deferred_navigation` の field の型と doc comment が変わる、Q4-d の 5。型の定義を足す場合は `app/mod.rs` の外に置き、
  `fe4b` の plan が同じ判断を書く)。`app/navigation.rs` は 692 行、`app/drain_host/mod.rs` は 641 行、`content/navigation.rs` は
  766 行で、`fe4b` の変更で 1000 行に届かない見込みである (§8 M53、M54)。`lib.rs` は残り 4 行で、reconciliation の Slice 1 が述語をそこに置くなら先に超える: 述語の
  置き場 (`lib.rs` か、`is_fieldset_disabled` の在る `fieldset.rs` (117 行) の隣か) と prereq の split の判断は Slice 1 の plan の
  もので、本 umbrella が要る入力として §7.4 の (5) に書く。`fe0` と `fe1` は、ほぼ確実に prereq の split が要る前提で plan を
  書く (`has_datalist_ancestor` は `lib.rs` ではなく `fieldset.rs` の隣に置けば `lib.rs` を増やさない。`fe7` の transformation は
  `text_value.rs` の `api_value` の隣で、`lib.rs` に触れない)。既に 1000 行を
  超えている source は 1 つ: `vm/mod.rs` は 2758 行で、本 umbrella は触らない
  設計にする (`form_data_states` (`vm/mod.rs:2140`) の型は変えない)。`elidex-ecs` の `dom/mod.rs` は 949 行: `fe4a` が
  `is_fully_active` の読みの口をこの file に足すなら、同じ判断を `fe4a` の plan が書く (marker を
  定義する `dom/iframe_connection.rs` は 137 行で、口をそちらに置けば触れない)。shell の `pipeline.rs` は 969 行で、
  `fe5` が触れる場合は同じ。触れる必要が出た slice は、その plan で判断を書く。
  **test の file** (R1.5。「1000-line debt」は test にも掛かる。900 行前後より上で、slice の cell の置き場になり得るもの):
  `elidex-form-core` `lib_tests.rs` 923 行 (`fe0` の kind の分類と `fe1` の `is_submittable` / `form_owner` の unit。`:436-445` が
  button の kind を「submittable でない」と assert しており、`fe1` が書き換える)、`elidex-form` `reconciler_tests.rs` 966 行
  (`fe7` が `wrap` の腕を足す場合。Slice 1 / 2)、`elidex-css` `selector/tests/matching.rs` 950 行 (Slice 1)、VM の
  `tests_dom_parser.rs` 989 行 (`fe4a-cannot-navigate-no-browsing-context` の置き場の候補)、`tests_html_input_proto.rs` 975 行
  (`fe1-submitter-value-source` と `fe1-button-kinds-not-candidates` の input の分の置き場の候補。R1.6)、`tests_html_select_proto.rs` 953 行
  (select の単位。本 umbrella の slice は触れない)。既に 1000 行を超えている test は `tests_file_api.rs` (1761 行): `fe1-file-empty` と
  `fe2-ctor-file-identity` はここに足さず、form の test の file に置く。900 行より下で cell が多く入る file: `submit_tests.rs`
  777 行 (`fe1` の unit は entry list の module と一緒に新しい test の module に置く)、`select/tests.rs` 790 行、
  `validation/tests.rs` 753 行、VM の `tests_form_data.rs` 564 行。該当する plan は、cell を足す前に同じ判断 (既存の file に
  足して 1000 行を超えるなら、cohesion seam で単独の prereq split か、新しい test の module) を書く。
- 新しい code は elidex-form の中で module を分ける (`submit.rs` は 588 行。entry list・validation・driver を
  足すと 1000 行を超える)。module の切り方は `fe1` の plan が決める。

### §5.2 各 slice の層の配置

| 層 | 置くもの |
|---|---|
| elidex-form-core | `FormControlKind` の分類と `is_submit_button` (`fe0`。P0-b: 候補の判定から届く置き場。`elidex-form` は re-export)、`form_owner` の初期化と `is_listed` / `is_resettable` (Q1-e。核は tag を取る関数で、`from_element` は核を、他は `(dom, entity)` の wrapper を呼ぶ: R1.7。置き場は `lib.rs` の外の module、§5.1) と `is_submittable` (category の唯一の判定、Q1-j) と `has_datalist_ancestor` / `is_html_datalist` (`fe1`)、textarea の value (wrapping transformation、`fe7`)、`directionality` (`fe6`。PM 1837 の 3 条件の当てはめ: `elidex-form`・`elidex-css`・`elidex-dom-compat` の全部から依存を逆にせず届き、value を持つ `FormControlState` が見える。最初の strong な文字の判定のために `elidex-bidi` (依存なし) への依存を足す。別の置き方を選ぶ時は `fe6` の plan が 3 条件で理由を書く)。`is_effectively_disabled` は reconciliation の Slice 1 がここに作り、候補の判定 (`is_constraint_validation_candidate`) の disabled の読みも Slice 1 が替える: 本 umbrella は読むだけ (Q1-g)。候補の判定に `fe1` が足すのは button の明示の条件の 1 行だけ (Q1-j) |
| elidex-dom-api | 既存の `close_the_dialog` (`is_option_disabled` を step 5.6 が読むのは select の作業の単位、R1.5a)。`directionality` はここに置かない (R1.6、PM 1837: `elidex-dom-api` は `elidex-css` と `elidex-style` に依存していて、`:dir()` と `dir` の hint から届かない) |
| elidex-dom-compat | `push_dir_attr` の `auto` の枝が `directionality` を呼ぶ (`fe6`。`elidex-dom-compat` → 定義の crate の依存を足す。下向きで循環は無い) |
| engine-independent な crate (名指しは `fe4a` の plan、Q4-h。第一候補は #954 が文書の component を置いた `elidex-ecs` の `dom/`、§6 F5) | `is_fully_active` |
| elidex-form | `form_owned_controls`、`collect_entry_list`、`EntryValue`、`construct_entry_list`、`FormEventSink`、送信の marker 2 つ、`LockedForReset` と `form_reset_method` / `run_form_reset` (`fe2r`)、validation の 4 関数 (form 2 つ、要素 2 つ)、`submit_form`、`cannot_navigate`、step 10-11 の解決、step 12-17 (action、sink から読んだ文書の URL を base にする解析、scheme、enctype の state) と step 26 の serialize (`fe4b`、Q4-d。driver が plan の段の前に呼ぶ。serializer `encode_form_urlencoded` は base から在る)、`PlannedNavigation` と `take_planned_navigation` と token の counter (process で一意、Q4-c の 3)、`form_button_activation`、`default_button`、`blocks_implicit_submission`、`implicit_submission` |
| elidex-script-session | `HostDriver::submit_form`、`HostDriver::reset_form` (`fe5`。引数は `Entity` だけで、elidex-form の型を名指さない: Q4-b)、`NavigationRequest` に form に依らない POST の body を足す (`fe4b`。口は既存の `take_pending_navigation` のまま。elidex-form の型を名指さない: Q4-d の 3) |
| VM host | sink の実装 (FormData と event の object を作る、dispatch、読み戻し、entry の変換、task を積む、`active_sandboxing_flags` と `document_url` の一時の読み — 消す義務は §7.2 H16 / H18)、`PendingTask::FormNavigation` の本体 (予約を外し、返った URL と body をそのまま engine の navigate の入口に渡す。URL の式も step 16 の判定も持たない: R1.7、R1.10。入口そのものは前提の program のもの、Q4-c の 1)、`HostDriver` の実装 (`SubmitOptions` を組み立てて driver を呼ぶ。文書の URL は渡さない)、method の引数の検査、marshalling |
| shell | 入口 (click / Enter を受け、elidex-form の判断の結果を実行する 1 か所)、intent の drain と navigate。drain は 2 つ (thread-mode の `content/drain_host.rs`、app-mode の `app/drain_host/host.rs`) で、どちらも body が在れば POST の request にする。app-mode は `navigate` と load の道が POST の resource を受け、`deferred_navigation` が request の全部を持つ (`fe4b`、Q4-d の 5)。drain した要求について step 16 を決める枝は持たない (前提の program の slice が消す。`fe4b` は条件を足さない: R1.10)。serialize も URL を組み立てる式も持たない。`fe4b` から `fe5` の間の旧経路は、`submit` の dispatch の後に engine の `current_url()` を読んで elidex-form の純関数に渡し、返った URL を `resolve_nav_url` に通す (Q4-d の 5) |

### §5.3 受け入れ条件 (red cell を先に書く)

各 slice は、下の cell を先に red で書いてから実装する。期待値は仕様の step から導いたもので、既存の実装の
挙動から取っていない。cell の置き場所は per-PR plan が決める (elidex-form の unit / VM の test / shell の test)。
ここに無い既存の test は緑のまま保つ。cell は、前提の事実 (§6) が否定だった時も drop せず、`#[ignore]` もしない:
その時の受け手は §6 の各行に書いてある。
PM 1755: memo は分けずに進める。§5.3 の cell は、per-PR plan を書く時にその plan へ出る。

**`fe0`** (HTML §4.10.6 の submit button の定義、type getter)

| cell | fixture | 期待値 |
|---|---|---|
| `fe0-auto-plain` | `<button>` (type なし、command / commandfor なし、親は form) | submit button。`type` getter は "submit" |
| `fe0-auto-commandfor` | `<button commandfor=x>` | submit button でない。getter は "button"。`requestSubmit(b)` は TypeError |
| `fe0-auto-command` | `<button command=show-popover>` (commandfor なし) | submit button でない。getter は "button" |
| `fe0-auto-select-parent` | 親が select の `<button>` (DOM API で作る) | submit button でない |
| `fe0-invalid-type` | `<button type=bogus>` / `<button type=bogus commandfor=x>` | 前者は submit button、後者は違う (invalid value default も Auto) |
| `fe0-explicit-submit-commandfor` | `<button type=submit commandfor=x>` | submit button (Submit Button 状態は条件を見ない)。getter は "submit" |
| `fe0-dynamic-attr` | `fe0-auto-plain` に後から `setAttribute("commandfor","x")`、その後 remove | 述語が false → true に戻る (保存した kind を読まない) |
| `fe0-dynamic-parent` | button を select の子に動かし、戻す | 同上 |
| `fe0-click-commandfor-button-no-submit` | form の中の `<button commandfor=x>` を click (shell) | `submit` が発火しない |

**`fe1`** (§4.10.22.4 step 3-5、XHR §4 ctor step 1.1、Web IDL §3.6 / §3.2.15 / §3.2.20)

| cell | fixture | 期待値 |
|---|---|---|
| `fe1-charset-mixed-case` | `<input type=hidden name="_ChArSeT_" value="x">`、encoding UTF-8 | entry は (`_ChArSeT_`, `UTF-8`)。name は属性の値のまま (step 5.5、5.9) |
| `fe1-charset-encoding-param` | 同じ fixture、encoding に windows-1252 を渡す (unit) | (`_ChArSeT_`, `windows-1252`) |
| `fe1-charset-not-hidden` | `<input type=text name=_charset_ value=x>` | (`_charset_`, `x`) (step 5.9 は Hidden 状態だけ) |
| `fe1-hidden-ordinary` | `<input type=hidden name=a value=v>` | (`a`, `v`) |
| `fe1-submitter-tree-position` | `<input name=a value=1><button name=s value=go><input name=b value=2>`、submitter = button | [(a,1), (s,go), (b,2)] |
| `fe1-other-button-omitted` | 名前付きの submit button が 2 つ。submitter = 1 つ目 / submitter なし | 前者は 2 つ目が無い。後者は両方無い |
| `fe1-submitter-unnamed` / `fe1-submitter-disabled` | submitter に name が無い / 名前のある submitter が disabled (自分の `disabled` 属性 / disabled な fieldset の中。どちらも `new FormData(form, b)` と `requestSubmit(b)` の `formdata` の payload で読む)。対照: 同じ button から disabled を外す / fieldset の disabled を外す | entry なし (step 5.4 / 5.1)。対照は tree order の位置に entry が在る。disabled な submitter でも TypeError にはならない (HTML §4.10.3 の method step 1 は disabled を見ない)。R1.4: fieldset の場合と対照を足した |
| `fe1-nav-disabled-submitter-no-entry` | navigation の経路 (R1.4、D17、`#11-form-disabled-submitter-entry`): `<form><input name=a value=1><button name=s value=go disabled></form>`。elidex-form の unit で、`collect_entry_list` に button を submitter として渡した結果を `build_form_submission` に渡す。対照: 同じ fixture で disabled を外す | `FormSubmission::Navigate` の `data` は [(a,1)] で、s の entry が無い。対照は [(a,1), (s,go)]。base は `build_form_submission(dom, form, Some(button))` が [(a,1), (s,go)] を返す (red) |
| `fe1-no-submitter-append-outside-step5` | — (構造。R1.4) | `build_form_submission` の本体が `FormDataEntry` を作らない (entry list は引数で受けるだけ)。`git grep -n 'data.push' -- crates/dom/elidex-form/src/submit.rs` が 0 件 (対照: base では同じ式が `build_form_submission` の末尾追加の `:183` に一致する)。module を分けた後の path と式は `fe1` の plan が書く |
| `fe1-tree-order-external` | 文書の順に `<input form=f name=a value=1>`、`<form id=f><input name=b value=2></form>`、`<input form=f name=c value=3>` | [(a,1), (b,2), (c,3)] |
| `fe1-descendant-own-form-attr-once` | `<form id=f><input form=f name=a value=1></form>` | entry は 1 つ |
| `fe1-descendant-owned-elsewhere` | `<form id=f><input form=g name=a value=1></form><form id=g></form>` | f の list に a が無く、g の list にある |
| `fe1-external-select-textarea` | form の外の `<select form=f name=s>` (選ばれた option あり) と `<textarea form=f name=t>` | 両方入る |
| `fe1-datalist-ancestor` | (1) `<form><datalist><input name=a value=1></datalist></form>`。(2) datalist の孫 (`<datalist><div><input name=b value=1></div></datalist>`)。(3) form の外の `<datalist><input form=f name=c value=1></datalist>`。(4) datalist の中の名前付きの submit button を submitter に。対照 A: 同じ control を datalist の外に置く。対照 B (R1.5): datalist の外の `<input name=e value=1 list=dl>` で、`list` 属性が文書の中の `<datalist id=dl>` を指す。(5) (R1.5) (1) の input の値を script で変えた後に `form.reset()` | (1)-(4) は entry なし (step 5.1 の最初の条件: 祖先のどこかに datalist。form owner の決め方に依らず、submitter にも掛かる)。対照 A は entry あり。対照 B は entry あり (e,1): 見るのは field 自身の祖先で、`list` 属性が datalist を指すことは祖先の関係ではない (HTML §4.10.8)。(5) datalist の中の input も default の値に戻る: reset と共有する列挙は刈らない (除外は step 5.1 だけで、`form_owned_controls` には掛けない、Q1-i。HTML §4.10.23 の reset step 2)。`#11-form-entry-datalist-ancestor` (PM 1813)。R1.4: (2)-(4) と対照 A を足した。R1.5: 対照 B と (5) を足した (台帳の行が挙げる 2 つ) |
| `fe1-fieldset-disabled-dynamic` | init の後で fieldset に disabled を付ける。control は fieldset の直下と、最初の legend の中 | 直下は入らない。legend の中は入る |
| `fe1-fieldset-undisabled-dynamic` | init の時に disabled な fieldset の直下の control。その後 fieldset の disabled を外す | 入る (保存した `fcs.disabled` を読まない、Q1-g) |
| `fe1-control-moved-out-of-disabled-fieldset` | disabled な fieldset の中で init された control を、fieldset の外 (同じ form の中) へ動かす | 入る |
| `fe1-control-moved-into-disabled-fieldset` | fieldset の外で init された control を、disabled な fieldset の中へ動かす | 入らない |
| `fe1-own-disabled-attr-dynamic` | control 自身に disabled を付け、その後外す | 付けた後は入らず、外した後は入る |
| `fe1-disabled-pseudo-entry-agree` | (1) init の時に disabled な fieldset の直下の `<input name=a required>` (空)。その後 fieldset の disabled を外す。(2) init の後で fieldset に disabled を付ける。それぞれで `control.matches(":disabled")`、`new FormData(form)` の entry、`control.willValidate` を読み、(1) では続けて `form.requestSubmit()` を呼ぶ | (1) `:disabled` に match せず、entry が入り (a,"")、`willValidate === true`。`requestSubmit()` は `invalid` をその control に 1 回発火し、`submit` は発火しない。(2) `:disabled` に match し、entry が入らず、`willValidate === false`。`:disabled`・送信・候補の判定の 3 つの答えが割れない (reconciliation の umbrella §4.1 の束ねと PM 1767 (B)。HTML §4.10.19.5 の disabled は 1 つの概念)。R1.3、L1。R1.5 (A3-2): `willValidate` と `invalid` を足した — 候補の判定の collapse を含まない Slice 1 の上では (1) が red になり (`willValidate` が false、`invalid` が飛ばず `submit` が発火する)、`fe1` が「validation を通らずに送信される窓」の上に着地できない |
| `fe1-select-multiple-entries` | multiple の select (R1.5 で `fe1-select-no-options` を置き換えた)。(1) option の無い `<select multiple name=s>`。(2) `<select multiple name=s><option value=a selected><option value=b><option value=c selected></select>` | (1) entry なし。(2) [(s,a), (s,c)] (step 5.6: selected な option ごとに tree order で)。pin: base と同じ答えで、置き換えの前後で保つ |
| `fe1-select-disabled-option` | multiple の select の、selected で disabled な option | entry なし (pin。base と同じ答えで、置き換えの前後で保つ) |
| `fe1-select-optgroup-disabled` | multiple の select の `<optgroup disabled>` の中の selected な option (自分に disabled は無い。optgroup の disabled は parse の時から在る) | entry なし (§4.10.10 の option の disabled は祖先の optgroup を見る。pin: base の init が optgroup の disabled を写しに入れる (`select/mod.rs:260-265`) ので base と同じ答えで、置き換えの前後で保つ。init の後の付け外しの cell は select の作業の単位のもの (R1.5a、§7.4)) |
| `fe1-select-single-preserved` | single の select (R1.5、PM 1824 問2)。(1) `<select name=s><option value=a><option value=b selected></select>`。(2) `<select name=s><option value=a><option value=b></select>` (display size 1 の既定の選択) | (1) [(s,b)]。(2) [(s,a)]。pin: 仕様と base が一致する場合だけを書く。構造: `collect_entry_list` の single の select の枝が slot ID `#11-select-single-entry-list` の comment を持つ (`git grep -n '#11-select-single-entry-list' -- crates/dom/elidex-form/src` が entry list の module に一致する。対照: base では同じ式が `submit.rs:447` に一致する)。base の欠陥が出る場合 (選択の無い `size=4`、選ばれた option が disabled だけ、`selected` 属性が 2 つ、option が無い、reset の後、`multiple` を外した後) は `fe1` の cell にしない: 期待値を base の挙動から取らないためで、それらの cell は select の作業の単位が持つ (§7.4) |
| `fe1-file-empty` | `<input type=file name=f>` | entry は 1 つで、値は File (name ""、type `application/octet-stream`、size 0)。VM では `fd.get("f") instanceof File` |
| `fe1-ctor-submitter-not-submit-button` | `new FormData(form, textInput)` | TypeError |
| `fe1-ctor-submitter-wrong-owner` | `new FormData(form, 別の form の submit button)` | NotFoundError の DOMException |
| `fe1-ctor-submitter-entry` | `new FormData(form, button)` | button の entry が tree order の位置にある |
| `fe1-ctor-form-null` / `fe1-ctor-form-not-a-form` | `new FormData(null)` / `new FormData(document.createElement("div"))` / `new FormData({})` | TypeError (non-nullable な interface 型) |
| `fe1-ctor-submitter-not-element` | `new FormData(undefined, {})` | TypeError (引数の変換は form の有無より先) |
| `fe1-ctor-submitter-without-form` | `new FormData(undefined, button)` | 空の list。throw しない (ctor の step 1 は「form が与えられたら」) |
| `fe1-requestsubmit-submitter-entry` | `form.requestSubmit(button)` | `formdata` の payload に button の entry が tree order の位置にあり、別の button は無い |
| `fe1-reset-external-control` | `form.reset()`。form の外に `<input form=f>`、form の中に別の form に属する control | 前者は reset される。後者はされない |
| `fe1-reset-external-output` | `form.reset()`。form の外に `<output form=f>` (値を script で変えてある)、form の中に `<output form=g>` | 前者は default value に戻る。後者は戻らない (`form_owner` の初期化が output に届く、§1.6) |
| `fe1-submittable-is-category` | unit (R1.5、Q1-j): `FormControlKind` の各 kind に `is_submittable`。構造: production の読み手 | `SubmitButton` / `ResetButton` / `Button` は true (HTML §4.10.2 の submittable は button を含む)。input の各 kind、`Select`、textarea の kind は true。`Output` / `Meter` は false。先に red: base は button の 3 つが false (`lib_tests.rs:441-443` の assert を書き換える)。構造: `is_submittable` の production の読み手は `collect_entry_list` の step 3 と `is_constraint_validation_candidate` の 2 つで、後者は `is_submittable` の読みの次に button の kind を落とす明示の条件を持ち、その行に `#11-constraint-validation-candidate-coverage` の comment が在る (per-PR plan が grep の式と対照を書く)。候補の判定の答えは変わらない: 既存の validation の test は緑のまま保つ。button の `willValidate` の値を新しい cell の期待値に固定しない (直すのはその slot) |
| `fe1-form-owner-init-all-listed` | unit: `FormControlState::from_element` に `form=f` 付きの input / button / select / textarea / output を渡す。listed でない kind (R1.6、Q1-e): `<meter form=f>` / `<progress form=f>` を form の外に置き、parse の後と、`removeAttribute("form")` → `setAttribute("form","f")` の後に読む | listed なものは、どれも `form_owner` が `Some("f")`。meter / progress は init の後も `setAttribute` の後も `None` で、`form_owned_controls(f)` に入らない (listed でない要素は form owner を持たない、HTML §4.10.2。base は `setAttribute` の後に `Some` になる: 先に red) |
| `fe1-reset-resettable-by-element` | (R1.6、Q1-e。reset step 2 の resettable) (1) `<form><input name=s></form>` に `s.value="d"` → `s.type="submit"` → `s.value="x"` → `form.reset()` → `new FormData(form, s)`。(2) `<button name=b value=v>` を持つ form に `form.reset()`: `reset_form` が訪れる要素を unit で見る。(3) `<input type=reset>` / `<input type=button>` を持つ form に `form.reset()` (unit) | (1) entry は (s,"x") (input は全状態で resettable。reset algorithm が dirty value flag を下ろし、value を `value` 属性に戻す)。reset の前は (s,"d") (`fe1-submitter-value-source`)。(2) `<button>` は reset の対象に入らない (resettable でない)。観測できる値は変わらない見込みなので、unit で「`is_resettable` が false」と「`reset_form` の対象の列に無い」を見る。(3) `is_resettable` が true で、`reset_form` の対象の列に在る (input は状態に依らず resettable)。kind で絞った実装 (`SubmitButton` / `ResetButton` / `Button` を落とす) は (1) と (3) で落ちる |
| `fe1-submitter-value-source` | (R1.6、Q1-i。step 5.10) (1) `<input name=s>` に `s.value="d"` → `s.type="submit"` → `s.value="x"` → `requestSubmit(s)` の `formdata` の payload と `new FormData(form, s)`。(2) 同じ手順で最初の値を空のままにする (`s.type="submit"` → `s.value="x"`)。(3) `<button name=b value=v>` に `b.value="x"` (IDL) / `b.setAttribute("value","y")` の後で `requestSubmit(b)` | (1) entry は (s,"d")、`s.value` の getter は "x" (step 5.10 は要素の value。dirty value flag が立っているので `value` 属性の変更は value に届かない)。(2) (s,"x") (dirty でないので value は `value` 属性に追従する)。(3) (b,"x") / (b,"y") (`<button>` の value は `value` 属性。init の時の写しを読まない)。`method=dialog` の result が optional value ("x") のままであることは `fe4a-dialog-method` の側 |
| `fe1-button-kinds-not-candidates` | (R1.6、Q1-j。pin) `<button type=reset>`、`<button type=button>`、`<input type=reset>`、`<input type=button>` を持つ form。それぞれに `willValidate` を読み、`setCustomValidity("x")` の後で `form.checkValidity()` と `form.requestSubmit()` | どれも `willValidate === false`。custom validity は form の validity を止めない: `form.checkValidity()` は true、`invalid` は発火せず、`requestSubmit()` は `submit` を発火する (HTML §4.10.6 の「submit button でなければ barred」、§4.10.5.1.20 / §4.10.5.1.21 の barred)。base で既に緑の pin で、`fe1` が明示の 1 行を足した後も保つ。submit button (`<button>`、`<input type=submit>`) はこの cell に入れない (期待値は `#11-constraint-validation-candidate-coverage` のもの) |
| `fe1-shadow-tree-control-excluded` | form の子孫の host の shadow tree の中に `<input name=a value=1>` | form の entry list に a が無い (§2 の外との交点 `tc`) |
| `fe1-textarea-child-text` | `<textarea name=t>a</textarea>`。(1) script が `t.textContent = "b"` (dirty でない)。(2) `t.value = "x"` (dirty) の後で `t.textContent = "c"` | (1) entry は (t,b)。(2) entry は (t,x) (HTML §4.10.11 の children changed steps: dirty value flag が false の時だけ raw value を child text content にする)。R1.3、L8: R1.2 までの「子の text を script で変えない」制約を外した |
| `fe1-shell-click-submitter-entry` | shell の旧経路 (`handle_form_submit`): 名前付きの submit button の前後に control | navigation に渡る entries で、button の entry が tree order の位置にある。shell の handler を駆動する fixture が無い場合 (§6 F6) は、`build_form_submission` に `collect_entry_list` の結果を渡す elidex-form の unit と、「`handle_form_submit` が `collect_entry_list` を呼ぶ」構造の検査の組で守る |

`fe1` の cell のうち disabled を読む 6 つ (`fe1-fieldset-disabled-dynamic` から `fe1-disabled-pseudo-entry-agree`) と
`fe1-textarea-child-text` は、`fe1` の時点で既に緑の見込みである (R1.3): 前者は reconciliation の Slice 1 が step 5.1 と候補の
判定を述語に替えた後で (PM 1767 (B))、後者は #948 の後だから。これらは「先に red」の cell ではなく、`collect_control_entry` を
`collect_entry_list` に置き換えても保つことの pin として `fe1` が持つ。Slice 1 の test と fixture が重なる cell は、
`fe1` の plan が Slice 1 の test への参照に替えてよい (期待値は同じ)。select の pin (`fe1-select-multiple-entries`、
`fe1-select-disabled-option`、`fe1-select-optgroup-disabled`、`fe1-select-single-preserved`) も base で既に緑の見込みである (R1.5)。
`fe1` の select の cell は全部、置き換えの前後で保つことの pin で、「先に red」は無い (R1.5a: R1.5 の
`fe1-select-optgroup-disabled-dynamic` は select の作業の単位への入力に移した、§7.4)。
R1.4 で足した cell のうち `fe1` に残るもの (`fe1-nav-disabled-submitter-no-entry`、`fe1-no-submitter-append-outside-step5`、
`fe1-datalist-ancestor` の (2)-(4)) と、R1.5 で足した `fe1-submittable-is-category` は「先に red」である。R1.6 で足した cell の
うち、`fe1-submitter-value-source`、`fe1-reset-resettable-by-element` の (1)、`fe1-form-owner-init-all-listed` の meter / progress の
`setAttribute` の後は「先に red」(前の 2 つは VM の経路が submitter の entry を作らない)。`fe1-button-kinds-not-candidates` は pin。
`fe1-datalist-ancestor` の対照 B と (5) は base で既に緑の見込みの pin (除外を足す時に、`list` 属性の control を巻き込まない
こと、reset の列挙を刈らないこと)。`fe1-submitter-disabled` の
fieldset の場合は、Slice 1 の後でも `fe1` の前は red (VM の経路は submitter の entry を作らないので、対照の
「disabled でない submitter の entry が在る」が `fe1` まで成り立たない: 対照を同じ cell の中で読む)。
R1.4 の `fe1-select-single-entry`、`fe1-select-single-two-selected-attrs` は `fe1` から外し (PM 1824 問2: select の作業の単位への
入力、§7.4)、`fe1-textarea-wrap-hard` は `fe7` に移した (PM 1824 問1)。R1.5 の `fe1-select-optgroup-disabled-dynamic` も `fe1` から
外した (R1.5a: select の作業の単位への入力、§7.4)。

**`fe2`** (§4.10.22.4 step 1-2、6-9、XHR §4 ctor step 1.2-1.4)

| cell | fixture | 期待値 |
|---|---|---|
| `fe2-ctor-fires-formdata` | 空の form に `new FormData(form)` | `formdata` が form で 1 回。`bubbles` true、`cancelable` false、`event instanceof FormDataEvent`、`event.formData instanceof FormData`。document の listener にも届く |
| `fe2-ctor-listener-append-reflected` | listener が `event.formData.append("x","1")` | 構築された `fd.get("x") === "1"` |
| `fe2-ctor-identity` | listener が `event.formData` を保存 | `saved !== fd`。ctor が戻った後に `saved.append` しても `fd` は変わらず、逆も同じ |
| `fe2-ctor-same-formdata-across-listeners` | listener が 2 つ | 両方が同じ `event.formData` object を見る |
| `fe2-ctor-file-identity` | listener が File `f` を `append("k", f)` | `fd.get("k") === f` (clone は浅い。File を File のまま渡すと create an entry は包み直さない) |
| `fe2-listener-dom-mutation-not-reflected` | listener が `input.value` を書き換える | `fd.get("a")` は書き換える前の値 |
| `fe2-ctor-reentrant-invalidstate` | `formdata` の listener の中で同じ form に `new FormData(form)` | InvalidStateError の DOMException |
| `fe2-ctor-other-form-ok` | 同じ listener の中で別の form に `new FormData(other)` | 成功する |
| `fe2-flag-cleared-after-listener-throw` | listener が throw する。その後もう一度 `new FormData(form)` | 2 回目は成功する (例外は report され、flag は下りている) |
| `fe2-unit-flag-cleared-on-sink-error` | elidex-form の unit: `fire_formdata` が Err を返す test sink | 関数は Err を返し、form に marker が残らない。sink の呼び出しの間は marker がある |
| `fe2-clone-not-flagged` | listener の中で `form.cloneNode(true)` し、clone に `new FormData(clone)` | 成功する |
| `fe2-requestsubmit-in-formdata-terminates` | requestSubmit の `formdata` の listener の中で `form.requestSubmit()` | 再帰しない: 呼び出しは戻り、`formdata` は 1 回だけ発火する (内側の構築は null を返す)。`submit` の回数はこの cell では見ない: step 2 どおり内側が何も発火しないのは `fe4a` の `fe4a-requestsubmit-reentrant-in-formdata` (R1.2、J1) |
| `fe2-marker-not-public` | — (構造) | `ConstructingEntryList` の型が elidex-form の外に公開されていない (`pub(crate)`)。`git grep -n -w 'ConstructingEntryList' -- crates` の一致が `crates/dom/elidex-form` の中だけ (対照: 同じ式が elidex-form の定義に一致する)。Q2-b |
| `fe2-no-pure-collect-in-vm` | — (構造) | `git grep -n -w 'collect_entry_list' -- crates/script` が 0 件 (対照: 同じ式が `crates/shell` の `form_input.rs` と `crates/dom/elidex-form` に一致する)。VM の入口はすべて `construct_entry_list` を通る (Q1-b) |

**`fe2r`** (HTML §4.10.3 の `reset()` の method steps 1-4、HTML §4.10.23 の reset step 1-2。R1.1)

| cell | fixture | 期待値 |
|---|---|---|
| `fe2r-reentrant-reset-returns` | `reset` の listener の中で同じ form に `form.reset()`。control の値は default から変えてある | 再帰しない: `reset` は 1 回だけ発火する (内側は `reset()` の step 1 で戻る)。外側が戻った後、control は default の値 |
| `fe2r-flag-cleared-after-listener-throw` | listener が throw する。その後もう一度 `form.reset()` | 2 回目も `reset` が発火する (計 2 回。例外は report され、step 4 で flag は下りている)。1 回目も control は reset される (例外は cancel ではない) |
| `fe2r-flag-cleared-on-cancel` | listener が `preventDefault` する。その後、listener を外してもう一度 `form.reset()` | 1 回目は control の値が変わらない (reset step 2 は走らない)。2 回目は `reset` が発火し control が default に戻る |
| `fe2r-other-form-ok` | form A の `reset` の listener の中で `B.reset()` | 妨げない: B の `reset` が 1 回発火し、B の control が reset される (flag は form ごと) |
| `fe2r-clone-not-locked` | `reset` の listener の中で `c = form.cloneNode(true)` し、c に `reset` の listener を付けて `c.reset()` | c の `reset` が 1 回発火する (clone は flag 無しで生まれる) |
| `fe2r-reset-in-formdata-listener` | `new FormData(form)` の `formdata` の listener の中で `form.reset()`。control `a` の値は default から変えてある | `reset` が発火し、control は default に戻る (constructing の flag は reset を止めない)。構築された `fd.get("a")` は reset の前の値 (list は step 5 で作り終えている) |
| `fe2r-ctor-in-reset-listener` | `reset` の listener の中で同じ form に `new FormData(form)` | 成功する (locked for reset は構築を止めない)。`fd` の値は reset の前のもの (listener は reset step 1 の中で走り、reset algorithm は step 2) |
| `fe2r-reset-event-shape` | `form.reset()`。listener を form と document に | `reset` は form で 1 回。`bubbles` true、`cancelable` true。document の listener にも届く |
| `fe2r-unit-flag-cleared-on-sink-error` | elidex-form の unit: `fire_reset` が Err を返す test sink | `form_reset_method` は Err を返し、form に marker が残らず、control は reset されない。sink の呼び出しの間は marker がある |
| `fe2r-unit-run-form-reset-ignores-lock` | elidex-form の unit (crate の中): marker が付いた form に `run_form_reset` | `fire_reset` が呼ばれ、control は reset される (reset button の activation は locked for reset を見ない、§4.10.6 の step 3.2)。marker は付いたまま (書くのは `form_reset_method` だけ) |
| `fe2r-single-marker-writer` | — (構造) | `LockedForReset` の型が elidex-form の外に公開されていない (`pub(crate)`、Q2-b)。名指す production の code は elidex-form の定義と `form_reset_method` だけで、VM host と shell に一致が無い。`native_form_reset` の本体に `dispatch_simple_event` と `reset_form` の呼び出しが無い (per-PR plan が grep の式と対照を書く) |

**`fe3`** (HTML §4.10.21.2)

| cell | fixture | 期待値 |
|---|---|---|
| `fe3-validate-snapshot-order` | invalid な control a、b (tree order)。a の `invalid` の listener が b を valid にする | b にも `invalid` が飛ぶ。`checkValidity()` は false (step 3 で集め終えてから step 6 で発火) |
| `fe3-validate-external-control` | form の外の `<input form=f required>` (空) | `f.checkValidity()` は false、その control に `invalid` |
| `fe3-validate-descendant-owned-elsewhere` | form の中の、別の form に属する invalid な control | `invalid` が飛ばず、結果に数えない |
| `fe3-validate-tree-order` | 外の control を含む invalid な control が 3 つ | `invalid` は tree order |
| `fe3-unit-unhandled-list` | unit: 2 つのうち 1 つの `invalid` を cancel する test sink | negative の結果の list は cancel しなかった 1 つだけ (step 6.2) |
| `fe3-element-checkvalidity` | invalid な control に `control.checkValidity()`。listener が `preventDefault` する | `invalid` が 1 回 (`bubbles` false、`cancelable` true)。戻り値は false (cancel は結果を変えない、§4.10.21.3 check validity steps 1.1-1.2) |
| `fe3-element-not-candidate` | disabled な control (constraint validation の候補でない) に `checkValidity()` | true。`invalid` は発火しない |
| `fe3-fieldset-undisabled-candidate` | init の時に disabled な fieldset の直下の `<input required>` (空)。その後 fieldset の disabled を外し、`form.requestSubmit()` / `input.checkValidity()` / `input.willValidate` を読む。逆向き: init の後で fieldset に disabled を付ける | 外した後: `invalid` が 1 回で、`submit` も `formdata` も発火しない (送信されない) / false / true (保存した `fcs.disabled` を読まない、Q1-g)。同じ時点で `input.matches(":disabled")` は false: `:disabled` と候補の判定が同じ答え (R1.3、L1)。付けた後: `:disabled` に match し、候補でなくなり `invalid` は発火せず、`checkValidity()` は true。R1.2、J2。R1.4 (PM 1767 (B)): 候補の判定の切り替えは reconciliation の Slice 1 に移ったので、この cell は `fe3` の時点で既に緑の見込みの pin である (移設の前後で答えが変わらないこと)。「先に red」で書くのは Slice 1 の plan (§7.4 の (2)) |
| `fe3-no-host-invalid-assembly` | — (構造) | `crates/script/elidex-js/src/vm/host` の中で `invalid` の event を発火するのは sink の `fire_invalid` の実装の 1 か所だけ (per-PR plan が grep の式と対照を書く) |

**`fe4a`** (HTML §4.10.22.3 step 1-11、§4.10.3)

| cell | fixture | 期待値 |
|---|---|---|
| `fe4a-submit-method-constructs` | invalid な control を持つ form に `form.submit()` | `invalid` も `submit` も発火しない。`formdata` が 1 回 |
| `fe4a-submit-event-submitter` | `requestSubmit(button)` / `requestSubmit()` | `event.submitter === button` / `null` |
| `fe4a-reentrant-in-submit-listener` | `submit` の listener の中で `form.requestSubmit()` | 内側は戻る。`submit` は 1 回 (step 5.1) |
| `fe4a-reentrant-in-invalid-listener` | requestSubmit 中の `invalid` の listener の中で `form.requestSubmit()` | 内側は戻る (flag は step 5.2 で validation の前に立つ) |
| `fe4a-submit-method-in-submit-listener` | `submit` の listener の中で `form.submit()`。外側は cancel しない | `formdata` は 2 回 (内側は step 5 を飛ばし、constructing は false) |
| `fe4a-flag-cleared-on-validation-failure` | validation に失敗する requestSubmit を 2 回 | 2 回目も `invalid` が飛ぶ (step 5.4.1) |
| `fe4a-flag-cleared-on-cancel` | `preventDefault` する requestSubmit を 2 回 | 2 回目も `submit` が飛ぶ (step 5.7) |
| `fe4a-cannot-navigate-disconnected` | 文書に付いていない form (`createElement` で作って付けていない / 付けた後で外した) に `requestSubmit()` | 何も発火しない (step 1)。script の入口の cell: IBP-sandbox の C34 (shell の click) の期待値が変わるのは `fe5` (R1.2、J20) |
| `fe4a-cannot-navigate-no-browsing-context` | `new DOMParser().parseFromString("<form><input name=a></form>", "text/html")` の form に `submit` / `formdata` の listener を付け、`requestSubmit()` と `submit()` | どちらも何も発火しない (step 1: form は自分の文書に connected だが、その文書は navigable の active document でないので fully active でない、Q4-h)。`fe4b` の後も予約と intent は無い。R1.2、J11 |
| `fe4a-cannot-navigate-detach-in-submit` | `submit` の listener が form を外す (requestSubmit) | `formdata` が発火しない (step 5.9)。script の入口の cell: IBP-sandbox の C35 (shell の click) の期待値が変わるのは `fe5` (R1.2、J20) |
| `fe4a-cannot-navigate-detach-in-formdata` | `formdata` の listener が form を外す | §4.10.22.3 の step 10 以降に進まない (同 step 9): `method=dialog` の form なら dialog は閉じない |
| `fe4a-sandbox-forms` | forms flag の立った文書で `requestSubmit()` と `submit()` | どちらも何も発火しない (step 4)。`requestSubmit(textInput)` の TypeError は先に出る (method の step 1) |
| `fe4a-dialog-method` | open な dialog の中の `method=dialog` の form に `requestSubmit(value=ok の button)` | `formdata` が発火した後 (step 7 は step 11 の前)、dialog が閉じ `returnValue` は "ok" |
| `fe4a-dialog-method-no-dialog` | 祖先に dialog が無い `method=dialog` | `formdata` は発火する。その後は何も起きない (step 11.1) |
| `fe4a-submitter-disabled-in-submit-listener` | `submit` の listener が submitter を disabled にする | `formdata` の payload に submitter の entry が無い |
| `fe4a-microtask-order-api` | script からの requestSubmit。`submit` の listener が microtask を queue | 記録の順は submit の listener → formdata の listener → microtask |
| `fe4a-requestsubmit-reentrant-in-formdata` | requestSubmit の `formdata` の listener の中で `form.requestSubmit()` | 内側は何も発火せずに戻る (`invalid`・`submit`・`formdata` はそれぞれ外側の分だけ: `submit` と `formdata` は 1 回ずつ)。step 2。`fe2` から移した (R1.2、J1) |
| `fe4a-unit-submit-while-constructing` | elidex-form の unit: test sink の `fire_formdata` の中から、同じ form に `submit_form` を呼ぶ (submitted from submit() が true と false の両方) | 内側は sink の method を 1 つも呼ばずに戻る (step 2 は step 5 より前で、入口に依らない)。外側は続く。R1.2、J6 |
| `fe4a-marker-not-public` | — (構造) | `FiringSubmissionEvents` の型が elidex-form の外に公開されていない。`fe2-marker-not-public` と同じ式と対照 (Q2-b) |
| `fe4a-single-fully-active-predicate` | — (構造) | `window_has_fully_active_document` の本体が engine-independent な `is_fully_active` の呼び出しだけで、fully active を決める式が他に無い (Q4-h。per-PR plan が grep の式と対照を書く) |

**`fe4b`** (HTML §4.10.22.3 step 12-26 と plan to navigate、§4.10.19.6 の action / enctype、§4.10.22.6、§2.4.2、§7.4.4、§8.1.7.2、§7.4.2.2 navigate step 16 / 21、§7.4.2.3.3 navigate to a fragment、DOM §4.5)

| cell | fixture | 期待値 |
|---|---|---|
| `fe4b-navigate-intent-entries` | `<form action=/x method=get><input name=a value=1>` に requestSubmit。`formdata` の listener が `append("k","v")` | turn の後の口に intent が 1 つ。URL は文書の URL に対して解いた `/x` に query `a=1&k=v` を付けたもので、body は無い (GET は Mutate action URL。query は step 7-9 で確定した list を serialize したもの) |
| `fe4b-post-body-urlencoded` | (R1.6、Q4-d) 同じ form を `method=post` にして requestSubmit。Blob を `append("f", blob, "n.txt")` する listener を付けた場合も | intent の URL は query を持たない `/x`。body は `a=1&k=v` の bytes、content-type は `application/x-www-form-urlencoded` (Submit as entity body)。Blob を足した場合の body は末尾に `&f=n.txt` (File の entry は name になる、§4.10.22.6 の step 2.2)。改行を含む値はこの cell に入れない (`#11-form-urlencoded-crlf`) |
| `fe4b-submit-method-navigates` | 同じ form に `form.submit()` | intent が 1 つ (D11) |
| `fe4b-dialog-no-intent` | `method=dialog` の form に requestSubmit | intent は出ない。予約も作られない |
| `fe4b-detach-in-formdata-no-intent` | `formdata` の listener が form を外す | 予約も intent も無い (§4.10.22.3 step 9) |
| `fe4b-sandbox-no-intent` | forms flag の立った文書で `requestSubmit()` と `submit()` | 予約も intent も無い |
| `fe4b-intent-after-script-and-microtasks` | requestSubmit の後、同じ script が microtask を queue し、script の続きが記録を残す | 記録の順は script の続き → microtask → (task) intent が口に載る。test の計装で見て、script の実行中と microtask の中では口は空 |
| `fe4b-same-form-twice-last-only` | 同じ script の中で同じ form を 2 回送る (間に input の値を変える) | 走って intent を置く task は 1 つで、intent の URL の query は 2 回目の値 (plan to navigate step 3) |
| `fe4b-two-forms-both-planned` | 同じ script の中で form A (`action=/a`)、form B (`action=/b`) の順に送る (R1.10: どちらも cross-document で、navigate の step 21 に届く) | 予約は 2 つとも作られ、task は A、B の順に走る (別の form の予約は互いを消さない)。どちらも文書自身の navigable 宛てで step 21 に届くので、drain の時に口に残るのは B (navigate step 21)。後の form が fragment navigation になる場合は口に残る方が逆になる: `fe4b-two-forms-later-fragment` |
| `fe4b-submit-then-location-assign` | 同じ script の中で `form.submit()` (form は `action=/x`: cross-document) の後に `location.assign("/y")` | drain の時に口に残るのは form の intent (form の navigation は task で、同期に始まった `location.assign` より後に始まる。`/x` も `/y` も cross-document で、navigate の step 21 に届く。step 16 に当たる側が在る場合はこの cell の範囲の外: fragment への `location.assign` は Q4-c の 2 と `fe4b-fragment-navigation-in-submit-listener`、fragment navigation になる form は `fe4b-location-assign-then-form-fragment`。R1.10) |
| `fe4b-location-assign-then-submit` | 逆の順 (form は同じ `action=/x`) | 同じく form の intent (どちらも step 21 に届く。form が fragment navigation になる場合は `/y` が残る: `fe4b-location-assign-then-form-fragment`) |
| `fe4b-location-assign-twice` | `location.assign("/a"); location.assign("/b")` (form なし) | `/b` (口の意味が base から変わっていないことの対照) |
| `fe4b-form-get-fragment-navigation` | (R1.10、E-1、PM 1879。前提の辺 (b)。thread-mode と app-mode。文書の URL は `https://h/p?a=1` で、文書が completely loaded の後) `<form action="#b" method=get><input name=a value=1>` に `requestSubmit()`。POST の対は `fe4b-post-fragment-not-same-document` | turn の後の口は**空**で、load は起きない。form の予約 (`PlannedNavigation`) は消費されている。task の後の文書の URL は `https://h/p?a=1#b` で、session history にその entry が push で足されている。根拠: §4.10.22.3 の step 14 が `#b` を文書の URL に対して解いて `https://h/p?a=1#b`。step 26 の Mutate action URL は query を `a=1` に置き換え、fragment は残る。plan to navigate の task の step 2 は documentResource が null の navigate で、navigate の step 16 の 4 条件に当たる: navigate to a fragment をして return し、step 21 に届かない。url は文書の URL と違い、step 25 にも当たらないので、navigate の step 14 は push。**base の真の状態**: script の入口は navigate しない (`#11-form-navigation`) ので、予約も intent も無く、URL は変わらない: red。辺 (b) の無いまま `fe4b` を入れた場合は、form の intent が口に入り、shell が drain の時に same-document と分類する (`content/navigation.rs:77-85`、`app/navigation.rs:59`): 口が空でない。**分担**: step 16 の判定と、fragment navigation の適用 (文書の URL、entry、shell への道) は、前提の program の入口とその test (起点は `location.*`)。この cell が見るのは「form の task の本体がその入口を呼び、documentResource に null を渡し、当たった時に口に何も入らず、予約が消費される」ことで、`fe4b` のもの。entry を観測する所は前提の program の設計に従う (§5.1) |
| `fe4b-location-assign-then-form-fragment` | (R1.10、E-1。前提の辺 (b)。上と同じ文書と form) 同じ script の中で `location.assign("/y"); form.submit();` | drain の時に口に残るのは `/y` の intent で、`/y` が load される。form の予約は消費され、fragment navigation は task の中で適用されている (drain の前の engine の文書の URL は `https://h/p?a=1#b`。test の計装で見る)。根拠: `/y` は呼び出しの時に始まり、navigate の step 21 に届く。form の navigation は task で後に始まるが、step 16 で return して step 21 に届かないので、`/y` の ongoing navigation を置き換えない。**base の真の状態**: `submit()` は navigate しないので `/y` が load され、fragment navigation は起きない (「`/y` が load される」は base で緑。fragment の適用と予約の消費が red)。辺 (b) の無いまま `fe4b` を入れた場合は、form の intent が 1 枠の `/y` を上書きし、`/y` が失われる: `fe4b` が作る後退で、この cell が守るもの。**分担**: 入口が step 16 を決めて口に書かないこと、適用した fragment navigation と同じ turn の cross-document の navigation が shell に届く順は、前提の program (その test の起点は `location.*`)。この cell が見るのは form の task との組で、`fe4b` のもの |
| `fe4b-two-forms-later-fragment` | (R1.10、E-1。前提の辺 (b)。上と同じ文書) form A は `<form action=/x method=get><input name=k value=v>` (cross-document)、form B は上の fragment の form。同じ script の中で A、B の順に送る | 予約は 2 つとも作られ、task は A、B の順に走る。A の task では入口が intent を口に置き、B の task では step 16 に当たって口に何も入らない: drain の時に口に残るのは A の intent で、`/x?k=v` が load される。B の予約も消費され、B の fragment navigation は適用されている。`fe4b-two-forms-both-planned` (2 つとも step 21 に届く → B が残る) の対である。**base の真の状態**: どちらの form も navigate しない: red。辺 (b) の無いまま `fe4b` を入れた場合は、B の intent が A を上書きし、`/x?k=v` が load されない。**分担**: 上の 2 つと同じ (入口は前提の program、2 つの form の task の組は `fe4b`) |
| `fe4b-detach-after-plan-still-navigates` | requestSubmit の後、同じ script が form を文書から外す | intent が出る (cannot navigate の検査は §4.10.22.3 step 9 が最後で、task の本体は再検査しない)。intent の URL は plan の段で解いたもの |
| `fe4b-dom-change-after-submit-not-in-intent` | requestSubmit の後、同じ script が input の値を書き換える | intent の URL の query は書き換える前の値 |
| `fe4b-submitter-retyped-in-submit-listener` | `submit` の listener が `formaction` 付きの submitter を `type=button` にする | intent の URL は form の action から解いたもの (step 12 の「submitter の action」は submit button の時だけ `formaction` を読む) |
| `fe4b-unit-planned-navigation-replace` | elidex-form の unit: 同じ form に plan を 2 回。1 回目の token で `take_planned_navigation` | `None` (置き換えられた予約の task は何もしない)。2 回目の token では resource が返り、component が外れる。もう一度呼ぶと `None` |
| `fe4b-teardown-drops-plan` | requestSubmit の後、task が走る前に、production の破棄の道で文書を破棄する (X35 の PR-2 の前は shell が pipeline を置き換える) | 破棄の後の drain に、破棄した文書の form の intent が出ない (R1.2、J3: 理由は「予約が消えている」ではない — `teardown_document` は entity を despawn しない。古い VM の queue が回らず、口は pipeline と一緒に捨てられる)。PR-2 が先に着地している場合は、VM の test で「破棄の後に queue を回しても intent が出ない」も足す (PR-2 が後なら、PR-2 の破棄の cell がこの variant を含む) |
| `fe4b-file-entry-shares-blob-bytes` | — (構造 / unit)。`formdata` の listener が Blob を `append` した送信 | sink の `into_submission_entries` が返す `EntryValue::File` の `bytes` が、元の Blob の `BlobData.bytes` と同じ allocation を指す (`Arc::ptr_eq`)。変換の道に bytes の複写が無い (Q1-d、§3.1 の「slot を作らない」の前提)。予約の resource は File の name だけを含み、bytes を持たない (R1.6、Q4-d の 2: `fe4b-post-body-urlencoded`)。`into_submission_entries` を `fe4b` より前の slice が実装することになった場合は、その slice の plan がこの cell を持つ。R1.3、L6 |
| `fe4b-unit-submission-url` | elidex-form の unit (R1.6、Q4-d の 4。R1.7 で fragment と空の query を決めた、G7): step 12-17 と step 26 の関数に、文書の URL `https://h/d/p?q#f` と、action が空 / `x` / `/x?old=1#frag` / `/p?k=1#frag` / 解析できない文字列 (`http://[`)、method が get / post、entry list が [(a,1)] / 空 | 空の action → 文書の URL が出発点 (step 13)。`x` → `https://h/d/x` (base は文書の URL。`<base>` は fixture に置かない: `#11-document-base-url`)。GET は query を serialize の結果で**置き換え**、fragment は残る (`/x?old=1#frag` → `/x?a=1#frag`。Mutate action URL の「Set parsed action's query component to query」)。GET で entry list が空 → query は空文字列で URL は `?` で終わる (`/x?old=1` → `/x?`。base は `/x`: 先に red)。POST は action の query も fragment も変えない (`/p?k=1#frag` のまま、body は `a=1`。base は fragment を落とす: 先に red)。解析の失敗 → `None` (step 15: return) |
| `fe4b-action-parse-failure-keeps-previous-plan` | (R1.7、G1) `<form action="/a">` に、同じ script の中で `f.submit(); f.action = "http://["; f.submit();` | turn の後の口に intent が 1 つで、URL は `/a` を文書の URL に対して解いたもの。2 回目の送信は step 15 で return し、`PlannedNavigation` に触れない (1 回目の予約と token が残り、その task が navigate する)。解析を task の本体に置く形 (R1.6) では 2 回目が予約を上書きし、navigation が起きない: 先に red。elidex-form の unit でも: 予約のある form に解析できない action で plan の段まで進めると、component の値が変わらない |
| `fe4b-document-url-read-at-step-13` | (step 13 / 14。文書の URL は `https://h/d/p`) `<form action="x" method=get><input name=a value=1>` に `requestSubmit()`。(i) `submit` の listener が `history.pushState(null, "", "/d2/p")`。(ii) 同じことを `formdata` の listener で。(iii) (i) の form から `action` 属性を外す。(iv) (ii) の form から `action` 属性を外す。対照: listener なしで、`requestSubmit()` が戻った後に同じ script が `pushState` | (i) (ii) intent の URL は `https://h/d2/x?a=1` (step 14: base は step 5.6 / 7 の後に読んだ文書の URL)。(iii) (iv) `https://h/d2/p?a=1` (step 13: action が空なら form document の URL。query は step 26 の Mutate action URL)。対照は `https://h/d/x?a=1` (url は plan の時の値で、task は解き直さない: plan to navigate の step 4.2)。base は script の入口が navigate しないので全部 red。入口が URL を渡す形では (i)-(iv) が `/d/…` になる。**届くこと**: `requestSubmit()` → driver → sink の `fire_submit` / `fire_formdata` が listener を走らせ、`pushState` が `current_url` を同期に書き (`history.rs:239`)、driver が step 13 で sink の `document_url` からその値を読む |
| `fe4b-empty-formaction-document-url` | (R1.7、G7。step 12) `<form action=/a method=get><button id=b formaction="">` に `requestSubmit(b)`。対照: `formaction` 属性の無い button | 前者の intent の URL は文書の URL に query を付けたもの (action は空文字列 → step 13。base は `/a`: 先に red)。対照は `/a` |
| `fe4b-unit-enctype-state` | (R1.7、G7。step 17) elidex-form の unit: form の `enctype` と submitter の `formenctype` の組 | form `MULTIPART/FORM-DATA` → multipart (ASCII case-insensitive)。form `bogus` / 属性なし → urlencoded。submit button の `formenctype=text/plain` は form の `multipart/form-data` に勝つ。submit button の `formenctype=bogus` → urlencoded (invalid value default。form の値に落ちない)。submitter が submit button でない (`type=button`) → form の値。base は form の属性の生の文字列を返し、submitter を見ない: 先に red |
| `fe4b-thread-mode-drain-keeps-post-body` | (R1.7、G2) thread-mode で `method=post` の form に requestSubmit。drain の後の load に渡る request を記録する | method は POST、body は `a=1` の bytes、content-type は `application/x-www-form-urlencoded` |
| `fe4b-app-mode-drain-keeps-post-body` | (R1.7、G2) 同じことを app-mode で | 同じ (base の app-mode の `navigate` は URL と種類しか受けない。`fe4b` が直さないと GET になり body が消える: 先に red) |
| `fe4b-app-mode-suppress-reinstate-keeps-body` | app-mode で、session history を 2 文書 `[base, /a]` にする (`seed_cross_document_pair`: `history.back()` の cross-document の load が失敗し、cursor が動かない。先例は `app_history_drain_tests.rs` の `app_failed_traversal_reinstates_the_superseded_navigation`)。同じ script で `history.back(); f.requestSubmit();` (`f` は `method=post`、input は `a=1`) | reinstate された navigation が load の道に渡す request は POST で、body は `a=1` の bytes、content-type は `application/x-www-form-urlencoded` (step 26 の Submit as entity body の POST resource が、plan to navigate の step 4.2 の documentResource として navigate に届く)。`deferred_navigation` が URL と種類だけを持つ形では body の無い GET になる: 先に red。**届くこと**: task が script の turn の drain で走り、入口が intent を口に置き (POST は step 16 に当たらない)、Phase 1c が queued な traversal で suppress して `deferred_navigation` に置き、traversal は cursor を動かさず、`reinstate_deferred_navigation` が navigate する (先例の test と同じ道。R1.10、E-4: 先例の fixture は `history.back(); location.assign('#b')` で、辺 (b) の後は `location.assign('#b')` が口に入らないので、先例の test はその形では残らない。その書き換えは前提の program のもので、この cell が先例から借りるのは `seed_cross_document_pair` と「失敗した traversal の後に reinstate する」道だけである。この cell の送信は POST なので step 16 に当たらず、口に入る。request を観測する口は `fe4b` の plan が名指す: §6 F20) |
| `fe4b-app-mode-suppress-cursor-moved-no-navigation` | (上の対照) 同じ送信を、cursor を動かす traversal (same-document の entry への `history.back()`) と同じ script で行う | navigation は起きない: load の道に request が渡らず、body だけが欠けた GET にもならない。期待値の出所は仕様の step ではなく、drain の既存の契約 (`apply_traversal` が cursor を動かした時に held request を捨てる、`app/mod.rs` の `deferred_navigation` の doc comment。仕様との差は `#11-nav-supersede-window-vs-ongoing-navigation` の持ち物) の pin である |
| `fe4b-post-fragment-not-same-document` | (R1.7、G2。R1.10、E-4、PM 1879 で書き直した: R1.9a までの名は `fe4b-app-mode-post-fragment-not-same-document`。navigate step 16。thread-mode と app-mode。文書の URL は `https://h/p?a=1`) `<form action="#x" method=post><input name=a value=1>` に `requestSubmit()`。GET の対は `fe4b-form-get-fragment-navigation` | POST は口に入り、load される: drain の後の load に渡る request は POST で、body は `a=1` の bytes (documentResource が null でないので、navigate の step 16 の最初の条件に当たらない)。**base の真の状態**: `requestSubmit()` は navigate しない: red。**誰が何を守るか**: 条件「documentResource is null」は step 16 の 1 つの定義の中に在り、drain した要求についてそれを評価するのは前提の program の入口である (shell は決め直さない: 裁定の不変条件 4)。`fe4b` が守るのは、task の本体が予約の POST の body を documentResource として入口に渡すこと。R1.7 の形 (app-mode の `navigate` の判定に条件を足す) と、R1.9a までの対照 (`location.assign("#x")` が app-mode の step 16 の枝に届いて same-document のまま) は取り下げた: 辺 (b) の後、`location.assign("#x")` は口に入らず、drain した要求が通る shell の枝は無い (その分は前提の program の test) |
| `fe4b-legacy-path-document-url-after-submit-listener` | (shell の旧経路、thread-mode。文書の URL は `https://h/d/p`) (i) `<form action="x" method=get><input name=a value=1><button>` の button を click。`submit` の listener が `history.pushState(null, "", "/d2/p")`。(ii) (R1.9、D-3) (i) の form から `action` 属性を外す | (i) navigate の宛先は `https://h/d2/x?a=1` (step 14: base は step 5.6 の後の文書の URL)。(ii) `https://h/d2/p?a=1` (step 13: action が空なら文書の URL)。base は shell の写し `pipeline.url` で解く (空の action を埋めるのは `navigate_submission` の `form_input.rs:196-205`、解析は `:225`) ので `/d/x` と `/d/p` になる見込み (code を読んだ推定。red は `fe4b` の plan が実行で確かめる)。**届くこと**: `handle_form_submit` の `dispatch_event` (`form_input.rs:145`) が listener を走らせ、旧経路は純関数の直前に engine の `current_url()` を読む。`fe5` の後も同じ期待値で残る (click が driver を通る) |
| `fe4b-legacy-path-about-blank-absolute-action` | (旧経路) URL を持たない pipeline (`build_pipeline_interactive`: `pipeline.url` は `None`、engine の URL は `about:blank`) で、`<form action="https://h/x" method=get><input name=a value=1><button>` の button を click。対照: action が相対 (`x`) | 宛先は `https://h/x?a=1` (step 14: 絶対 URL の解析は base に依らない)。対照は navigation が起きない (step 14 が `about:blank` を base にして失敗し、step 15 で return)。どちらも base と同じ結果の pin (base は `resolve_nav_url(None, ..)`)。文書の URL を `pipeline.url` から必須の値で渡す形では、この pipeline の絶対 URL の送信が消える。**届くこと**: `event_handlers::handle_click` → `handle_form_submit` (`form_input.rs:132`) → 移した純関数。`ContentState` に click を当てる test は base に在る (`content_history_phase_sep_tests.rs:400`) |
| `fe4b-legacy-path-blocked-scheme` | (旧経路) `<form action="javascript:alert(1)"><button>` の button を click | navigation は起きず、script も走らない。期待値の出所は仕様の step ではなく、shell の navigation の chokepoint の契約 (`resolve_nav_url` の `BLOCKED_NAV_SCHEMES`、`app/navigation.rs:675`、`:681`) の pin である: base も同じ結果 (`build_submission_url` が `resolve_nav_url` を通す、`form_input.rs:225`) で、式を純関数に移した後に旧経路が通し忘れると red になる。仕様の javascript の行 (Get action URL) は `#11-form-navigation`。driver の経路の同じ検査は drain (`content/drain_host.rs:284`、`app/drain_host/host.rs:218`) |
| `fe4b-document-url-after-redirect` | (R1.9、D-1。前提の辺 (a)。driver の経路、thread-mode と app-mode) `https://h/old` が `https://h/d/new` へ redirect する load を navigate で行う。load された文書で、(i) `<form method=get><input name=a value=1>` (action なし)、(ii) 同じ form に `action="x"`、のそれぞれに `requestSubmit()` | (i) intent の URL は `https://h/d/new?a=1` (step 13: form document の URL は load された文書の URL)。(ii) `https://h/d/x?a=1` (step 14)。**base の真の状態** (R1.10、E-5): `requestSubmit()` は navigate しないので intent が無い: red。`/old?a=1` と `/x?a=1` は base の値ではなく、辺 (a) の無いまま `fe4b` を入れた場合の値である。**分担**: redirect した load の後に engine の `current_url` (`location.href`)、history の entry、chrome への通知が load された文書の URL であることは、redirect の PR の test が守る (両方の mode、その PR で先に red)。この cell が見るのは「driver の step 13 がその値を読んで送信に使う」ことで、`fe4b` のもの。**届くこと**: navigate → load → commit の所 → `requestSubmit()` → driver → sink の `document_url`。redirect する load を harness でどう作るかは、redirect の PR の test の fixture を `fe4b` の plan が名指す |
| `fe4b-legacy-path-document-url-after-redirect` | (R1.9、D-1。前提の辺 (a)。shell の旧経路) 上と同じ redirect の後の文書で、(i) action の無い form、(ii) `action="x"` の form の `<button>` を click | (i) navigate の宛先は `https://h/d/new?a=1`、(ii) `https://h/d/x?a=1`。**base で緑の pin** (base の旧経路は `pipeline.url` = load された文書の URL で解く。code を読んだ見込み)。`fe4b` が読みを engine の `current_url()` に替えた後も緑であること、つまり辺 (a) が先に着地していることを守る: 辺 (a) の無いまま替えると `/old?a=1` と `/x?a=1` で red。**分担**: `fe4b` のもの (読みを替えるのが `fe4b`)。`fe5` の後も同じ期待値で残る (click が driver を通る) |
| `fe4b-fragment-navigation-in-submit-listener` | (R1.9、D-2。前提の辺 (b)。文書の URL は `https://h/d/p`。R1.10、E-5: 文書が completely loaded の後。そうでないと §4.10.22.3 の step 25 で form の navigation が replace になり、`#b` の entry が置き換わる) `<form method=get><input name=a value=1>` (action なし) に `requestSubmit()`。`submit` の listener が `location.href = "#b"` | intent の URL は `https://h/d/p?a=1#b` (step 13: listener の後の文書の URL は `https://h/d/p#b`。step 26 の Mutate action URL は query だけを替え、fragment は残る)。session history に `https://h/d/p#b` の entry が在る (fragment navigation は navigate の step 16 で終わっていて、form の navigation に置き換えられない: engine の navigate の入口が呼び出しの中で適用し、口に入れない、Q4-c の 1)。form の navigation は load する (query が違うので step 16 の条件に当たらない)。**base の真の状態** (R1.10、E-5): `requestSubmit()` は navigate しないので form の intent が無く、口の `#b` の intent は上書きされずに drain でその entry が作られる。この cell が base で red なのは、form の intent が無いことによる。「URL が `https://h/d/p?a=1` で、口の `#b` の intent が form の intent に上書きされ、entry が作られない」は base の値ではなく、辺 (b) の無いまま `fe4b` を入れた場合の値である。**分担**: `location.href = "#b"` の直後に `location.href` が `…#b` を返し、entry が在ること (送信なし) は、前提の program の test が守る。この cell が見るのは送信との組 (step 13 の読みと、fragment の entry が消えないこと) で、`fe4b` のもの |
| `fe4b-unit-token-unique-across-worlds` | (R1.7、G4) elidex-form の unit: 2 つの別の `EcsDom` に同じ順で form を作り (entity の index と generation が一致する)、それぞれで plan の段を走らせる | 2 つの token は違う。World A の task の (entity, token) で World B に `take_planned_navigation` を呼ぶと `None` で、B の予約は残る。cell は token の値そのものを pin しない |
| `fe4b-no-serialize-in-shell` | — (構造。R1.6、Q4-d の 5) | shell の production の code が `encode_form_urlencoded` を呼ばない: `git grep -n 'encode_form_urlencoded' -- crates/shell` が 0 件 (対照: base では `form_input.rs:226` と `:267` に一致する)。`build_submission_url` と `execute_submission` の定義が shell に無い。elidex-form の enctype の分岐と scheme の表の他の行の腕に `#11-form-navigation` の ID の comment が、step 14 の解析の位置に `#11-document-base-url` の ID の comment が在る (対照: base の `form_input.rs` にはどちらの ID も無い)。`encode_form_urlencoded` の doc comment の `#11-form-urlencoded-crlf` の ID (CS の PR が置く、§5.1) が残っている。既存の `encode_form_urlencoded` の test は書き換えずに緑のまま (serializer の中身は変えない)。shell に `set_fragment(None)` と送信の query の `set_query` が無い (R1.7) |
| `fe4b-plan-not-public` | — (構造) | `PlannedNavigation` の型が elidex-form の外に公開されていない。書くのは driver の plan の段と `take_planned_navigation` だけ。`fe2-marker-not-public` と同じ式と対照 (Q2-b) |
| `fe4b-single-navigation-mouth` | — (構造) | engine から navigation の intent を取り出す trait の method は `take_pending_navigation` だけで、form の送信用の drain の method が `ScriptEngine` / `HostDriver` に無い。`PendingTask` の form 用の variant は 1 つ |
| `fe4b-driver-reads-inputs-at-steps` | — (構造。Q4-b、Q4-d の表) | `submit_form` の引数は sink、form、submitter、`SubmitOptions` だけで、URL の引数が無い。`FormEventSink` の「状態を読む」method は `active_sandboxing_flags` と `document_url` の 2 つだけ (N5 が先に着地していれば `document_url` の 1 つ) で、elidex-form の production の code が `document_url` を呼ぶのは driver の step 13 の 1 か所。shell の送信の経路に `pipeline.url` の読みが無い: `git grep -n 'pipeline\.url' -- crates/shell/elidex-shell/src/content/form_input.rs` が 0 件 (対照: base では `:225` に一致する)。この式は base の step 13 の読みに一致しない (`navigate_submission` の `:197-199`: `state` / `.pipeline` / `.url` が行に分かれている)。その読みは関数ごと消えることで見る (R1.9、D-3): `git grep -n 'navigate_submission' -- crates/shell` が 0 件 (対照: base では `form_input.rs:168` と `:188` に一致する)。per-PR plan が grep の式と対照を書く |

**`fe5`** (HTML §4.10.6 の activation behavior、§4.10.5 と §4.10.5.1.18 / §4.10.5.1.20 の input activation behavior、§4.10.22.2、§4.10.22.3。shell の test)

| cell | fixture | 期待値 |
|---|---|---|
| `fe5-click-submit-event` | submit button を click | `submit` は SubmitEvent で `submitter === button`。`formdata` が 1 回 |
| `fe5-click-submitter-entry` | 名前付きの submit button の前後に control | navigation の URL の query に button の entry が tree order の位置にある |
| `fe5-click-validation` | required で空の control がある form | `invalid` が飛び、`submit` も navigation も無い |
| `fe5-click-external-button` | form の外の `<button form=f>` を click | f が送信される |
| `fe5-click-external-reset-button` | form の外の `<button type=reset form=f>` を click | f が reset される (reset する form も `form_button_activation` の結果で決まり、祖先の form を別に探さない) |
| `fe5-click-reset-event` | reset button を click。listener を form に / その listener が `preventDefault` する | `reset` が 1 回 (`bubbles` true、`cancelable` true) で control は default に戻る / control の値は変わらない (R1.1) |
| `fe5-click-reset-listener-calls-reset` | reset button を click。`reset` の listener が `form.reset()` を呼ぶ | `reset` はちょうど 2 回発火する: activation は locked for reset を立てないので listener の `form.reset()` は走り (2 回目の発火)、その中の `form.reset()` は step 1 で戻る。再帰は止まる (R1.1) |
| `fe5-click-button-owned-elsewhere` | form A の中の `<button form=b>` を click | B が送信され、A はされない |
| `fe5-click-prevented` | click の listener が `preventDefault` | 何も送信されない |
| `fe5-click-detach-before-activation` | submit button の `click` の listener が、activation の前に form を文書から外す。form は parser が作ったもの / `createElement` で作って付けたもの | どちらも `submit` も `formdata` も発火せず、navigate しない (§4.10.22.3 step 1)。IBP-sandbox の C34 の後半 (「`createElement` の form は、外してもまだ送信する」) の期待値がこれに変わる (R1.2、J20) |
| `fe5-click-detach-in-submit` | submit button を click。`submit` の listener が form を外す | `formdata` が発火せず、navigate しない (§4.10.22.3 step 5.9)。IBP-sandbox の C35 (「まだ送信する」) の期待値がこれに変わる (R1.2、J20) |
| `fe5-enter-default-button` | text control で Enter。form に submit button が 2 つ | tree order の最初の submit button に `click` が発火し、その button が submitter |
| `fe5-enter-default-button-disabled` | default button が disabled | `click` も `submit` も発火しない |
| `fe5-enter-default-button-click-prevented` | default button の `click` の listener が `preventDefault` | `click` は発火し、`submit` は発火しない |
| `fe5-enter-no-submit-button-one-field` | submit button なし、blocking field が 1 つ | 送信される。`event.submitter` は null |
| `fe5-enter-no-submit-button-two-fields` | submit button なし、blocking field が 2 つ | 送信されない |
| `fe5-sandbox` | forms flag の立った文書で click | 何も発火しない |
| `fe5-dialog` | `method=dialog` の submit button を click | dialog が閉じ、`close` が 1 回 |
| `fe5-microtask-order-shell` | click。`submit` の listener が microtask を queue | 記録の順は submit の listener → microtask → formdata の listener |
| `fe5-click-intent-same-turn` | submit button を click (`action=/x`) | その click の turn の drain で navigation が始まる (bracket の終わりで task が走り、intent が口に載っている) |
| `fe5-click-fieldset-disabled-button` | disabled な fieldset の中の submit button を click / 後から fieldset の disabled を外して click | 前者は何も発火しない (activation behavior step 1)。後者は送信される |
| `fe5-unit-button-activation` | elidex-form の unit: `form_button_activation` に、disabled な submit button / form owner の無い submit button / submit button / Reset Button / Auto で `commandfor` 付き / `<input type=submit>` / `<input type=reset>` | `None` / `None` / `Submit { form }` / `Reset { form }` / `None` / `Submit { form }` / `Reset { form }` (HTML §4.10.6 の activation behavior step 1-3) |
| `fe5-unit-implicit-submission` | elidex-form の unit: `implicit_submission` に、default button あり / default button が disabled / submit button なしで blocking field が 0、1、2 個 / form の外の `<input form=f type=text>` を数える場合 | `ClickDefaultButton(b)` / `Nothing` / `SubmitFromForm`、`SubmitFromForm`、`Nothing` / form owner で数える (§4.10.22.2) |
| `fe5-single-shell-activation-site` | — (構造) | shell の中で `form_button_activation` を呼ぶのは 1 か所で、pointer の click と Enter の `click` の両方がそこを通る。`HostDriver::submit_form` を呼ぶのは、その 1 か所と `SubmitFromForm` の腕だけ (per-PR plan が grep の式と対照を書く) |
| `fe5-no-legacy-path` | — (構造) | `git grep -n 'DispatchEvent::new("submit"' -- crates/shell` が 0 件 (対照: base では `form_input.rs` に 1 件)。`build_form_submission` と `collect_entry_list` を shell が呼ばない。`collect_entry_list` が `pub` でない |
| `fe5-no-legacy-reset-path` | — (構造) | `git grep -n 'DispatchEvent::new("reset"' -- crates/shell` が 0 件 (対照: base では `form_input.rs` に 1 件)。shell の production の code が `reset_form` を直接呼ばない。`HostDriver::reset_form` を呼ぶのは `fe5-single-shell-activation-site` の 1 か所だけ (R1.1) |

**`fe6`** (§4.10.22.4 step 5.11、HTML §3.2.6.4)

| cell | fixture | 期待値 |
|---|---|---|
| `fe6-dirname-ltr` | `<input type=text name=c dirname=c.dir value=Hello>` | [(c,Hello), (c.dir,ltr)]。dirname の entry は control 自身の entry の直後 |
| `fe6-dirname-rtl-attr` | 同じ control に `dir=rtl` | (c.dir, rtl) |
| `fe6-dirname-auto-value` | `dir=auto`。value が R の文字で始まる / 空 | rtl / ltr (auto directionality が null なら ltr) |
| `fe6-dirname-inherit` | control に dir なし、親に `dir=rtl` | rtl (parent directionality) |
| `fe6-dirname-tel` | `<input type=tel name=t dirname=d>`、dir なし、親に `dir=rtl` | ltr (Undefined 状態の Telephone の枝) |
| `fe6-dirname-empty-attr` | `dirname=""` | dirname の entry なし |
| `fe6-dirname-non-auto-dir-kind` | `<input type=checkbox name=c dirname=d checked>`、`<select name=s dirname=d>` | dirname の entry なし (auto-directionality form-associated element でない) |
| `fe6-dirname-textarea` | `<textarea name=t dirname=d>x</textarea>` | [(t,x), (d,ltr)] |
| `fe6-dirname-unnamed-control` | name の無い control に dirname | entry なし (step 5.4 で continue するので 5.11 に届かない) |
| `fe6-dirname-submitter` | `<input type=submit name=s dirname=d>` を submitter に / 別の button を submitter に | 前者は (s,…) の直後に (d,ltr)。後者は両方無い |
| `fe6-dirname-hidden-charset` | `<input type=hidden name=_charset_ dirname=d>` | [(_charset_,UTF-8), (d,ltr)] (step 5.9 は continue しない) |
| `fe6-dir-hint-same-definition` | (R1.6、PM 1837) `<textarea name=t dirname=d dir=auto>` (子の text なし) に `t.value` で R の文字で始まる値を入れる。entry と、同じ要素の computed の `direction` を読む。構造: `elidex-dom-compat` の `push_dir_attr` | entry は (d,rtl) で、`direction` も rtl (auto-directionality form-associated element の auto directionality は value を見る、HTML §3.2.6.4。directionality が rtl の要素の `direction: rtl` は HTML §15.3.5 *Bidirectional text* の `[dir]:dir(rtl) { direction: rtl; }`。base の `push_dir_attr` の `auto` の枝は子孫の text だけを見るので ltr: 先に red)。構造: `push_dir_attr` の `auto` の枝が `directionality` の定義を呼び、子孫の text を集めて最初の strong な文字を読む独自の式を持たない (per-PR plan が grep の式と対照を書く)。替えられない事情が plan で見つかった場合は、cell を drop せず、受け手の slot を名指して PM に上げる (§7.3 Q-g) |

**`fe7`** (§4.10.22.4 step 5.10、HTML §4.10.11 の textarea wrapping transformation。R1.5、PM 1824 問1)

LF を入れる位置は仕様が implementation-defined とするので、期待値は位置ではなく性質で書く。entry の値は `new FormData(form)` と
`requestSubmit()` の `formdata` の payload で読む。

| cell | fixture | 期待値 |
|---|---|---|
| `fe7-textarea-wrap-hard` | `<textarea name=t cols=5 wrap=hard>` に `t.value = "aaaaaaaaaaaa"` (12 文字、改行なし)。対照: 同じ値で `wrap=soft` / `wrap` 属性なし / `wrap=bogus` | hard: entry の値は LF を含み、LF で区切った各行が 5 文字以下で、LF を取り除くと元の 12 文字に戻る。`t.value` (API value) と `t.textLength` は LF を含まないまま。soft / 属性なし / bogus: entry の値は元の 12 文字 (HTML §4.10.11 の textarea wrapping transformation の step 1。`wrap` の missing value default と invalid value default はどちらも Soft)。D15。R1.4 の `fe1-textarea-wrap-hard` を移し、`textLength` と bogus を足した |
| `fe7-wrap-existing-linebreaks` | `cols=5 wrap=hard` に `t.value = "aaaaaaaa\nbb"` | entry の値の各行は 5 文字以下。元の LF は行の区切りとして残る (行は文字列の始まり・終わり・LF で区切る、同 step 1): 元の 2 行それぞれを別に折った結果になり、`bb` の行は変わらない |
| `fe7-wrap-cols-default` | `<textarea name=t wrap=hard>` (`cols` 属性なし) / `cols=0` / `cols=abc`。値は 45 文字 | 各行は 20 文字以下 (character width は `cols` の解析の結果が 0 より大きければその値、そうでなければ 20) |
| `fe7-wrap-attr-dynamic` | init の後で `setAttribute("wrap","hard")` / `removeAttribute("wrap")`、`cols` を 5 から 3 に変える | 付けた後の送信は折られ、外した後は折られない。`cols` を変えた後の送信は各行 3 文字以下 (init の時の写しを読まない) |
| `fe7-wrap-child-text` | `<textarea name=t cols=5 wrap=hard>aaaaaaaaaaaa</textarea>` (dirty でない、値は子の text から) | entry の値は折られている (`fe1-textarea-child-text` の追従の後の値に transformation が掛かる) |
| `fe7-wrap-short-and-empty` | `cols=5 wrap=hard` に 5 文字ちょうどの値 / 空の値 | entry の値は元のまま (LF を足さない) / 空の値の entry が 1 つ |
| `fe7-wrap-non-bmp` | `cols=2 wrap=hard` に BMP の外の文字 (surrogate の対) を 4 つ並べた値 | entry の値から LF を取り除くと元の値に戻り、どの行も孤立した surrogate で始まらず、終わらない。1 行の文字数の上限を何の単位で数えるかは `fe7` の plan が決め (§6 F15)、この cell の「各行は上限以下」の式をその単位で書く |
| `fe7-wrap-validation-uses-api-value` | `cols=5 wrap=hard maxlength=12` に 12 文字の値を利用者の編集として入れた状態 (dirty value flag と last-interactive の条件は plan が fixture で作る) | `t.validity.tooLong` は false (maxlength / minlength の判定は API value を使う。HTML §4.10.11)。plan が fixture を作れない場合は、unit で「validation が読む長さは transformation を通らない」を見る |
| `fe7-single-transformation-site` | — (構造) | transformation の関数の production の呼び出しは `collect_entry_list` の step 5.10 の textarea の枝の 1 か所だけ (`value` の getter、`textLength`、validation、描画は呼ばない)。per-PR plan が grep の式と対照を書く |

## §6. PR ごとの plan が確かめる事実 (本 memo では決めていない)

per-PR plan を書く前に scout に回す問い。umbrella の決定はこれらの答えに依らない。答えが否定だった時の受け手を
各行に書く: cell を drop する道、`#[ignore]` にする道は無い。

| # | 問い | 要る slice | 否定だった時 |
|---|---|---|---|
| F1 | `SubmitButton` の production の出現 23 件 (§8 M6) のうち、意味として「submit button か」を問うのはどれか (候補: `submit.rs:173`、`:306`、`event_handlers.rs:150`、`validation/mod.rs:153`)。R1.3 (L10): `submit.rs:173` は `build_form_submission` の中に在る (R1.4: この行は D17 の末尾追加の判定で、`fe1` が末尾追加ごと削除する。`fe0` が先に `is_submit_button` に替えることは変わらない)。`fe0` がこれを `is_submit_button` に替えると form-submission algorithm に触る PR になり、2 つの slot の trigger が `fe0` で発火する (§1.6、§7.4 の `fe0`) | `fe0` | — (分類の問い。`submit.rs:173` を意味の読み手に数えない結果になった場合だけ、trigger の発火は `fe1` に移る) |
| F2 | shadow tree に入らず、深さの cap の無い tree order の walker は `elidex-ecs` `dom/tree/walkers.rs` のどれか。tree-model program の `tc` の着地の状態で名前が変わっていないか | `fe1` | 無ければ `fe1` が `form_owned_controls` の中に shadow root を踏まない walk を書く (cap なし)。`tc` が後からその読みを自分の accessor に替える (§2 の外との交点) |
| F3 | VM に File object を bytes なしで作る host の関数があるか (`fe1-file-empty` の値を作る)。`form_data.rs` の `build_entry` が File を File のまま保つこと | `fe1`、`fe2` | 無ければ `fe1` が host に足す (File の生成は engine-bound な marshalling) |
| F4 | `dispatch_script_event` は、script が stack に無い呼び出しで listener ごとに microtask checkpoint を走らせるか。`deliver_history_step_events` は発火の後に自分で `drain_microtasks` を呼んでいる (`history_events.rs`)。**測り方** (R1.3、L5): `fe4a` の plan が、`fe5` に依らない probe を書いて走らせる。VM の test から、script が stack に無い状態で `dispatch_script_event` (またはそれを同じ条件で通る既存の engine の入口) を直接呼び、2 つの listener のうち 1 つ目が microtask を queue して、2 つ目の listener との前後を記録する。shell の入口は `fe5` まで driver を通らないので、`fe5` の cell を red で走らせる測り方では `fe4a` の merge の前に答えが出ない | `fe4a` (probe)、`fe5` | 受け手は 2 段ある (R1.2、J4)。確かめる側は `#11-cs-routing-unverified-vm-p4` の「synchronous dispatch の間の listener ごとの microtask checkpoint」の項 (Owner VM P4。存在を確かめるための slot で、直す slot ではない)。直す側は、その確認で作られる `#11-microtask-checkpoint-stack-empty` (台帳の同じ行の Action: owner の probe で confirmed なら新 slot。まだ台帳に無い)。VM P4 の lane は停止中なので、その lane の probe を待たない: `fe4a` の plan の probe の結果を証拠として PM に渡し、直す側の slot の登録と持ち主を求める。`fe4a-microtask-order-api` / `fe5-microtask-order-shell` は red のまま残し、その修正が着地するまで `fe4a` / `fe4b` / `fe5` を merge しない (§5.1 の制約。辺が要ることを PM 経由で architect に上げる)。form 専用の checkpoint の呼び出しを sink に足して cell を通すことはしない |
| F5 | (R1.3、L3: #954 を読んで書き直した) **#954 (X36 の slice 1、`08c066d8`) で決まったこと**: 文書の状態は `elidex-ecs` の `dom/` に、document の entity 上の component として置く。型は非公開で、読み書きは `EcsDom` の method だけ: `DocumentVisibility` (`dom/mod.rs`。全ての Document node が持つ。`document_is_visible` / `set_document_visibility`) と marker `NavigableDocument` (`dom/iframe_connection.rs`。書き手は `activate_iframe_containers` の 1 つ)。VM host は `SessionCore` の `document_is_visible` 経由で読む。iframe の文書は自分の pipeline (自分の `EcsDom`) を持つ。**決まっていないこと**: `NavigableDocument` を外から読む口は無い (読むのは同 file の中の iframe の接続の判定だけ)。外す書き手も無い。VM host の `document_has_browsing_context` は HostData の bound な文書との比較のままで、同じ事実の読みが 2 つ在る。`window_has_fully_active_document` の本体は `true` のまま (§8 M36)。**「navigable の文書である」事実の書き手の一覧**: (1) pipeline を作る時 — shell の `pipeline.rs` が `activate_iframe_containers` を呼び、その pipeline の document root に marker を付ける (top-level も iframe も同じ道)。(2) browsing context の無い文書 — DOMParser (`elidex_form::parse_into_inert_document`)、template の inert な文書 (`dom/template_owner.rs`)、fragment の parse の throwaway の文書 (`dom/tree/teardown.rs`) は `create_document_node` で作られ、clone された Document は clone の道で作られる: どれも marker を持たない。`createHTMLDocument` は base に実装が無い。(3) 文書の破棄 (navigation、iframe の teardown、shutdown) — shell が `teardown_document` を呼んで pipeline を置き換えるか捨てる。marker は外されず、World ごと消える。**`fe4a` の plan が確かめる問い**: (a) `is_fully_active(dom, document)` を「document が `NavigableDocument` を持つ」の読みとして `elidex-ecs` に置けるか (読みの口を 1 つ足す。marker の意味を「iframe の container を有効にした文書」から「navigable の文書」へ広げてよいかを architect に確かめる)。(b) `document_has_browsing_context` を同じ marker の読みに寄せるか (寄せなければ同じ事実の読みが 2 つ残る。寄せる範囲が B1 の plan の §5 req 5 に掛かるなら、その関係も)。(c) (3) の破棄の後に、古い World の script か task が走る道が無いこと (F11 の (c) と同じ問い)。(d) browsing context の無い文書の中の form に script から `requestSubmit()` が届くこと (code を読んだ見込みで、未実行) | `fe4a` | (a) が否 (marker を fully active の事実に使えない) の場合: 述語は engine-independent に 1 つのまま (Q4-h は変えない)。sink の method にも HostData の flag にもしない。`fe4a` の plan が document の entity の事実の置き方を architect に上げ、決まるまで `fe4a` を merge しない (`fe4b` の後に、browsing context の無い文書の form が bound な文書の navigation を予約する誤りを作らないため)。B1 の前に文書の component をもう 1 つ足す形になるなら、B1 の plan の §5 req 5 との関係を同じ時に確かめる。(d) が否 (届かない) と分かった場合だけ、その証拠を plan に書いて `fe4a-cannot-navigate-no-browsing-context` を外す。それ以外で cell を drop しない |
| F6 | shell の content thread の event handler を test から駆動する fixture はあるか。`event_handlers_tests.rs` は 93 行で、submit に触れる test は shell に無い (§8 M12) | `fe1` (`fe1-shell-click-submitter-entry`。答えは `fe1` の plan で出す: R1.3、L5)、`fe5` | 無ければ fixture を作る。fixture は単独の prereq の PR で、他の slice に依らない: `fe1` の plan がその PR を起こし、遅くとも `fe4a` の merge の前に着地させる (§5.1 の制約。「3 つで待つ」規則には入れない)。fixture が着地するまで `fe1-shell-click-submitter-entry` は同 cell の欄の代わりの組で守り、着地したら shell の cell に替える。`fe5-*` の shell の cell を unit に置き換えて済ませない |
| F7 | (R1.6 で書き直した: PM 1837) `push_dir_attr` (`elidex-dom-compat` `presentational.rs:401`) は `dir` 属性を `direction` と `unicode-bidi` の宣言にする hint で、`auto` の枝は子孫の text を集めて最初の strong な文字を見る独自の実装である (value、bdi / script / style / textarea の除外、`dir` を持つ子孫の除外、slot を見ない: architect の裁定 r1)。`fe6` は同じ PR でこの枝を `directionality` の呼び出しに替える、は決まっている。plan が確かめるのは: (a) `elidex-form-core` が 3 条件を満たすこと (`elidex-bidi` への依存を足す。slot の割り当ての component の型が `elidex-form-core` から見えるか。裁定は「ecs と推定」で未確認)。(b) `elidex-dom-compat` → `elidex-form-core` と `elidex-css` → `elidex-form-core` の依存が循環を作らないこと。(c) 定義を呼ぶ他の読み手が base に無いこと (`git grep -n -i directionality` の一致は `elidex-plugin` の keyword の enum と `submit.rs` の欠けの comment だけ: 裁定の control)。(d) (R1.7、G9) `t.value` の setter の後に computed の `direction` を読む時、restyle が必ず走って新しい value が読まれるか (`#11-form-state-script-write-no-redraw`: setter は版を上げない。`fe6-dir-hint-same-definition` はこの順で読む)。(a) のうち slot の割り当ては `elidex-ecs` の `EcsDom::assigned_nodes` (`dom/slot/mod.rs:222`、`pub`) で読める (R1.7 で確かめた、§8 M53) | `fe6` | (d) が否 (restyle の契機に依る) なら、cell を drop せず、契機を fixture に明示して (style を無効にする既存の操作を挟む) directionality の値だけを pin し、契機に依ることは `#11-form-state-script-write-no-redraw` の site の一覧への追記として PM に渡す (`fe6` は版の合図を足さない)。(a) が否なら、`fe6` の plan が 3 条件を満たす別の置き方を選び、理由を 3 条件で書く (value の読みを注入する形と、value を見ない版を別に持つ形は採らない: PM 1837)。`auto` の枝を同じ PR で替えられない事情が在れば、受け手の slot を名指して PM に上げる (黙って 2 つ並べない)。定義が 1 つであることは変えない |
| F8 | `HostDriver` と `ScriptEngine` のどちらに `submit_form` (と R1.1 の `reset_form`。2 つは同じ側) を置くか (`deliver_history_step_events` は `HostDriver` 側)。shell は `ElidexJsEngine` を具体型で持つ (`pipeline.rs:122`)。R1.6: どちらに置いても trait は `elidex-script-session` のものなので、signature は `Entity` だけを取り elidex-form の型を名指さない (Q4-b)。shell の入口の userInvolvement を trait にどう通すか (`elidex-script-session` の側の form に依らない型か、VM の実装が入口から決めるか) も同じ plan | `fe5` | — (置き場所と signature の形の問い。elidex-form の型を trait に出さないことは umbrella が決めた) |
| F9 | sink の `fire_invalid` / `fire_submit` / `fire_formdata` / `fire_reset` が listener を呼ぶ経路は、stack safety guard の check 点 CP-1 (`VmInner::with_call_mode`、`docs/plans/2026-11-vm-stack-safety-guard-p0a1.md` の CP-1 の行) を通るか | `fe2`、`fe2r`、`fe3`、`fe4a` | 通らない経路を作らない: 既存の `dispatch_script_event` の呼び出しの道を使う。その道自体が CP-1 を通っていなければ、`#11-vm-call-depth-guard` の持ち主 (VM P4) に報告する |
| F10 | shell の入口の bracket (`HostDriver::submit_form`) は、戻る前に task を drain するか (`eval` でない turn は `settle_tasks_and_reactions` を通る、`engine.rs`)。drain しないと予約の task が次の turn まで残る | `fe5` | drain を bracket の終わりに置く (`deliver_history_step_events` と同じ)。`fe5-click-intent-same-turn` が守る |
| F11 | `PendingTask::FormNavigation` が持つ form の entity と token (と、(c) 文書の破棄の後に同じ VM の queue が回る経路が無いこと: X35 の PR-2 の前は shell が pipeline を置き換える。R1.2、J3): (a) (R1.7、G4 で設計が決めた: 問いではなくなった) token は process で一意 (Q4-c の 3)。plan が確かめるのは、`Vm::unbind` が `pending_tasks` を捨てないこと (`vm/lifecycle.rs` に `pending_tasks` の語が無い、§8 M53) が実装の時点でも成り立つかと、rebind の後に古い task が走る道が実際に在るか (在っても token が合わず何もしない: `fe4b-unit-token-unique-across-worlds`)。(b) 予約のある、文書から外れた form の entity が、task が走る前に回収されないこと (`fe4b-detach-after-plan-still-navigates`) | `fe4b` | (a) 否定の枝は無い (R1.7: R1.6 は「World の側に置く」としていた。World ごとの値は同じ初期値から始まるので、別の World の予約と一致し得た。process で一意な値に替えた)。(b) task が entity を生かす道が無ければ、予約の resource を task の側に持たせ component は token だけにする (Q4-c の 3 の「値は resource と token」を plan が狭める。観測できる性質は変わらない)。(c) (R1.2、J3) 破棄した文書の VM の queue が後で回る経路 (pipeline を戻す、bfcache) が見つかった場合は、PR-2 を待たず PM 経由で architect に上げる: 仕様は runnable でない task を保留するので、「走らない」と「戻った時に走る」の区別が要る |
| F12 | (R1.1) `reset_form` を「caller が event を発火する」先例として引く comment が 3 つ在る (`elidex-dom-api` `dialog.rs` の module doc、VM の `html_dialog_proto.rs`、shell `form_input.rs` の dialog の腕)。`fe2r` の後は `reset` の発火が elidex-form の `run_form_reset` (sink 経由) に入るので、先例の名指しが古くなる。また `reset_form` の crate の外の呼び出しは、`fe5` の後 production では 0 件になるが、`elidex-render` の test (`builder/tests/input_button.rs`) が直接呼んでいる | `fe2r` (comment)、`fe5` (`reset_form` の公開範囲) | comment は `fe2r` が直す。`reset_form` を `pub` から外せるかは `fe5` の plan が test の呼び出しを見て決める: 外せない時も、production の直接の呼び出しが無いことは `fe5-no-legacy-reset-path` が守る |
| F13 | (R1.2、J6) `formdata` / `submit` / `invalid` / `reset` の listener の実行中に、shell の click / Enter の入口が走る道は在るか (入れ子の event loop: 同期の dialog、同期の XHR が shell の event を汲む等) | `fe5` | 在れば、`fe5` の plan が cell `fe5-click-while-constructing` (`formdata` の listener の間の shell の click 由来の送信は、driver の step 2 で何も発火せずに戻る) と firing の同じ cell を足す。driver の側の性質は `fe4a-unit-submit-while-constructing` が入口に依らず守っているので、足すのは shell の経路の検証だけ |
| F14 | (R1.2、J15。確信の低い指摘なので umbrella では決めない) submitter の検査 (submit button か → TypeError、form owner が form か → NotFoundError) は ctor (`fe1`) と requestSubmit の host の 2 か所に同じ式で在る。elidex-form の関数 1 つ (結果を enum で返し、host が例外に対応づける) にするか。`resolve_form_owner` は `pub(crate)` で、host から読めるのは `is_form_owner` | `fe1` | — (形の問い。2 か所のままにする場合も、前向きの読みは `is_form_owner` → `resolve_form_owner` の 1 つを通る: Q1-e の契約 (ii)) |
| F15 | (R1.3、D15。R1.5 で `fe7` の問いになった: PM 1824 問1) textarea wrapping transformation の形。(a) LF を入れる位置: 仕様は implementation-defined とし、条件は「各行が character width (`cols`) 文字以下」だけである。語の境界で折るか、上限ちょうどで切るか。(b) 数える単位 (code unit / code point / grapheme)。入出力は `DomString` で、孤立した surrogate を作らない (`fe7-wrap-non-bmp`)。(c) `wrap` の状態 (Soft / Hard) を `FormControlState` に持つか、読む時に属性から導くか。持つなら reconciler の `AttributeChange` に腕が要る (`cols` は `reconciler.rs:316` の腕が既に写している)。umbrella の原則の向きは「読む時に導く」(ECS-native first、reconciliation の umbrella が保存した派生値を消している向き) だが、`collect_entry_list` が `FormControlState` だけでなく `Attributes` を読む形になるので、形は plan が決める。(d) 関数の名前と置き場 (`elidex-form-core` の `text_value.rs` の `api_value` の隣) | `fe7` | — (形の問い。umbrella が固定するのは 4 つ: transformation を当てるのは step 5.10 の読みだけで API value は変えない、定義は `elidex-form-core` に 1 つ、`wrap` / `cols` の init の後の変更が次の送信に効く、§5.3 の `fe7` の cell の性質)。(c) で保存する形を選び `reconciler.rs` に触れる場合は、実装を始める時に L3 の driver が PM に知らせる (§5.1 の DOM-Codex の段落) |
| F16 | (R1.3、L8) base の `populate_form_data_from_form` は、entry の値を VM の文字列にする所で `DomString::to_scalar` (lossy) を呼ぶ。VM の文字列は code unit を保てる (`intern_utf16`。textarea の `value` getter が使っている)。`fe1` がこの関数を書き換える時に、値を code unit のまま渡せるか。R1.4: X38 V (#996) の後、name (`FormDataEntry.name`) も `DomString` で、同じ関数が name にも `to_scalar` を呼ぶ (`form_data.rs:243-244`)。問いは name と value の両方に掛かる (R1.3 は「name は `String` で別の問い」と書いていた) | `fe1` (`fe2` の `fire_formdata` の入口と `into_submission_entries` も同じ道) | 保てない理由が見つかった場合は、lossy な点を `to_scalar` の 1 か所のままにし、`#11-dom-text-code-unit-fidelity` の持ち主 (DOM-Codex) に知らせる。新しい変換は作らない |
| F17 | **取り下げ (R1.5、PM 1824 問2)。** R1.4 の内容は「`init_select_options` に selectedness setting algorithm の step 5.1.1 を足した時の、`fcs.selected_index` / `fcs.value` / `fcs.options[].selected` の読み手への影響」。その step は `fe1` から出たので、`fe1` の plan の問いではなくなった。問いそのものは select の作業の単位への入力として §7.4 に書いた (読み手の候補: 描画の表示、shell の dropdown、a11y)。番号は他の節からの参照のために残す | — | — |
| F18 | (R1.4、Q1-i。R1.5 で書き直した: A2-2、A2-3) (a) 祖先の climb の accessor: `has_datalist_ancestor` (NEW) の climb は `find_option_index_in_tree` (`select/mod.rs:197`、`:200-203`) の形 (親をたどり、shadow root で止まり、HTML namespace の `datalist` を探す。cap で黙って打ち切らない) で書く、は umbrella が決めた (Q1-i)。plan が確かめるのは、tree-model program の `tf` の着地の状態で、同じ tree の親をたどる accessor の名前が変わっていないか。`is_html_datalist` (NEW) を `matches_datalist_with_id` (`input.rs:762`) と共有する時の置き場 (`input.rs` か `fieldset.rs` の隣か)。(b) `is_submittable` を category の唯一の判定にする (Q1-j) 時の、読み手と test の一覧: production の読み手は 2 つ (`submit.rs:383`、`validation/mod.rs:24`)、test は `lib_tests.rs:436-445`。`is_constraint_validation_candidate` を呼ぶ所 (VM host の `html_form_proto.rs` と `validity_state.rs`) の答えが button について変わらないこと。reconciliation の Slice 1 が同じ関数を先に書き換えた後の形に、明示の条件を足す位置 | `fe1` | (a) — (形の問い。関数は 1 つで `elidex-form-core` に置く、climb は同じ tree の中だけ、は umbrella が決めた)。(b) button の kind を true にすると答えが変わる読み手が (上の 2 つの他に) 見つかった場合は、その読み手に同じ明示の条件を足すのではなく、plan が読み手の問い (category か、候補か) を分類して書く。`#11-constraint-validation-candidate-coverage` への APPEND で知らせる (§7.4 の `fe1`) |
| F19 | step 12-26 を elidex-form に移す時に `fe4b` の plan が確かめること (設計は Q4-d が決めていて、答えに依らない)。(a) bound な文書の `DocumentBaseUrl` の値と、相対の `<base href>` の frozen URL の値を実行で確かめる (§7.2 H18 の理由は doc comment の記述に依っている: `document_base.rs:112-119`、`:41-47`、§8 M53)。(b) POST の request を送る層が、URL の fragment を request-target に載せないこと (`fe4b` の後、fragment を持つ URL が `elidex_net::Request` に渡る。base は shell が先に落としていた)。(c) (R1.9 で問いを替えた、D-1。R1.10、E-2 / E-3 で条件と一覧の置き場を替えた) **script と送信の driver が読める全ての時点で、engine の `current_url()` が active な session history entry の URL に等しいか** (裁定の不変条件 2): cross-document の commit の後は load された文書の URL (`LoadedDocument` の `url`。redirect した load の後を含む) で、その後に値を変えるのは script 自身の same-document の更新 (`pushState` / `replaceState`、fragment navigation) だけである。shell の写し (`pipeline.url`、shell の entry) との一致では問わない: 写しは engine が同期に適用した更新を drain まで受けないので、R1.9 の問い「2 つの値がどの commit の後も同じか」は、両方が誤っている時に通り、最初の script の `pushState` が正しく残っている時に落ちる。答えを出すのは前提の 2 つで (commit の書き手は辺 (a) の redirect の PR、fragment navigation の書き手は辺 (b) の slice。§5.1)、`fe4b` の plan は、それらが着地した main で確かめるだけである。**commit の所の一覧の home は redirect の PR の plan で、本 memo は写しを持たない** (R1.10、E-3)。R1.9 がここに並べていた base の所は、読んだ範囲の記録として §8 M60 に在り、欠けが在る (§8 M61)。(d) 文書の URL が `about:blank` で action が空の送信 (step 13 で action が `about:blank` になり、`about:blank?…` へ navigate する) を load の道がどう扱うか (base の旧経路は何もせず戻る、`form_input.rs:196-208`)。(e) (R1.10、PM 1879) 辺 (b) の slice が着地した main で: 口に書くのが engine の navigate の入口の 1 か所であること、入口が documentResource を受ける形か (task の本体が予約の POST の body を渡せる形)、口を drain する 2 つの shell に、drain した要求について step 16 を決める枝が残っていないこと (base の `content/navigation.rs:77-85`、`app/navigation.rs:59`) | `fe4b` | (a) 記述と違い frozen URL が文書の URL に対して作られていても、決定は変えない: elidex-form に document base URL の導出を作らず、受け手は `#11-document-base-url` のまま (その slot の landing が driver の base を替える)。(b) 載せる場合は、request を作る 1 か所 (drain の側) で request の URL から fragment を除く (navigation の URL には残す)。`elidex-net` の側の欠陥なら PM に上げる。(c) 条件を破る書き手が残っていれば、`fe4b` は merge せず、その書き手の持ち主の側で直す (commit の所は redirect の PR、fragment navigation は前提の program。`fe4b` は commit の所にも入口にも触れない: 辺 (a) (b))。旧経路を `pipeline.url` の読みに戻さない (Q4-d の 5)。(d) navigate を止める分岐は elidex-form に足さない (仕様の step 13 に条件は無い)。load が失敗して文書が変わらないなら base と同じ結果で、load の道の扱いを `fe4b` の plan に書く。(e) 入口が無い、または drain の枝が残っている場合は、`fe4b` は merge せず PM に戻す。`fe4b` は入口を自分で書かず、shell の枝に documentResource の条件を足すこともしない (2 つ目の決め方になる: 裁定の不変条件 4)。入口が documentResource を受けない形の場合、引数を通すのは口の型に POST の body を足すのと同じ変更の中で、`fe4b` の plan が書く (判定は入口のまま) |
| F20 | **app-mode の load の道が POST の request を受けられるかは答えが出た** (§8 M58): `load_document` は `request: Option<elidex_net::Request>` を受け (`elidex-navigation` `loader.rs:190-194`)、app-mode の `load_url_into_pipeline` は `None` を渡している (`app/navigation.rs:294`)。`fe4b` は `navigate` → `load_url_into_pipeline` → `load_document` に request を通す (prereq の PR は要らない)。**残る問いは `deferred_navigation` の境界の不変条件**: field の doc comment (`app/mod.rs` の field の上) が述べる「iteration の境界では必ず `None`」(held request は同じ iteration の中で apply されるか捨てられる) が、request の全部 (body を含む) を持つ形でも保たれるか。cursor を動かした traversal の clear と、iteration の tail の `take` (`app/drain_host/mod.rs:537`) の 2 か所が body ごと扱うこと。もう 1 つ: reinstate された POST の request を test が観測する口 (`fe4b-app-mode-suppress-reinstate-keeps-body`) | `fe4b` | 不変条件が崩れる道 (body を持つ held request が turn を越えて残る) が見つかった場合は、`fe4b` を merge せず PM に上げる。「app-mode は form の POST を扱わない」として body を落とす道は採らない (Q4-d の 5: 黙って GET になる)。観測する口が無ければ `fe4b` の plan が口を名指す (cell は drop しない) |
| F21 | iframe の文書の submit button の click が、base で送信に入る道が無いこと。shell は iframe の上の click を child に回す (`content/event_handlers.rs:780` の `try_route_click_to_iframe`)。in-process の腕は child の pipeline に mouse の event を dispatch するだけで (`:847-869`)、`content/iframe/` に `handle_form_submit` の呼び出しは無い (§8 M57)。`fe5` で click の経路が driver を通ると、送信は口の drain に依るようになる (iframe の文書の口は drain されない: §7.2 H19) | `fe5` | base で届く道が在った場合、`fe5` はその道を黙って消さない: `fe5` の plan が PM に上げる (受け手は `#11-browsing-context-model-window-open-postmessage` の持ち主との調整)。道が無ければ `fe5` は何も足さない |

## §7. Slots, hand-offs and open questions

### §7.1 Slot の一覧

member と接点の表は §1.6。台帳 (`project_open-defer-slots.md`) の状態 (R1.3 の時点は §8 M38。R1.1 の時点は M13、R1.2 は M34):

| slot | 状態 |
|---|---|
| `#11-form-entry-hidden-charset`、`#11-formdata-constructor-formdata-event`、`#11-form-requestsubmit-submitter-entry` | PM 1715 で登録済み。台帳に行が在る (R1.2 で確かめた: `/usr/bin/grep -c` が ID ごとに 1。R1.1 までは未反映で、§8 M13 はその時点の測定)。code の comment にも ID が書かれている |
| `#11-button-type-auto-state` | PM 1725 で登録済み。同上 |
| `#11-form-disabled-submitter-entry` (R1.4) | PM 1775 で登録済み。台帳に行が在る (Owner L3、Re-eval 2026-12-31。§8 M43)。code の comment に ID が在る (#1017: `submit.rs:169`)。`fe1` で閉じる (D17)。Re-eval は PM 1824 で 2027-01-15 に決着し、台帳に反映済み (`:2244`。R1.7、G9。§7.4 の承認の時の表) |
| `#11-select-single-entry-list` (R1.4) | PM 1807 で登録済み。台帳に行が在る (Owner L3、Re-eval 2027-01-15。R1.5、A5-1: R1.4 の時点では反映待ちだった、§8 M47)。code の comment に ID が在る (`submit.rs:447`、`select/mod.rs:95`、`select/tests.rs:646`)。**本 umbrella では閉じない** (R1.5、PM 1824 問2: 受け手は select の作業の単位)。受け手の記載は PM 1824 で、Re-eval (2027-01-31) と Trigger (select の単位の着手) は PM 1836 で決着し、台帳に反映済み (`:2262`: 受け側は select の単位、Re-eval 2027-01-31、Trigger つき。R1.7、G9) |
| `#11-form-entry-datalist-ancestor` (R1.4) | PM 1813 で登録済み。台帳に行が在る (Owner L3、Re-eval 2027-01-15。R1.5、A5-1)。code の comment にも ID が在る (#1017: `submit.rs:170` と `:371`、`submit_tests.rs:118`、VM の `form_data.rs:219`、`tests_form_submit.rs:184`。§8 M44)。`fe1` で閉じる (D5)。閉じる時に comment を消す |
| `#11-constraint-validation-candidate-coverage` (R1.4) | PM 1787 で登録済み (Owner L3、Re-eval 2027-01-15)。接点 (§1.6)。`fe1` の着地の時に APPEND |
| D15 (textarea の wrapping transformation) | **slot は作らない** (PM 1767 (A): PM 1739 の範囲への追加として本 umbrella に残す。R1.5、PM 1824 問1: 置き場は slice `fe7`) |
| `#11-input-files-idl-applicability` | PM 1727 で登録済み。同上。本 umbrella は触れない (§1.6) |
| `#11-validation-ui` | roadmap (`m4-12-platform-gap-roadmap.md`) の Form validation popup UI の行に ID が在る。台帳の本文は **PM 1754 で登録済み** (R1.3、L9: 台帳に同じ ID の行が在る、§8 M38。文案は file の項 5) |
| `#11-focus-change-user-validity` | ID だけの行に加えて、範囲を広げ Owner を L3 にした本文が **PM 1754 で登録済み** (同上。文案は項 2、§7.2 H5) |
| `#11-invoker-commands` | **PM 1754 で登録済み** (同上。文案は項 4。R1.1 までは ID の無い「invoker commands」と書いていた) |
| `#11-form-navigation` の step 6 の文 | 項 3。PM 1754: `fe4b` の着地の時に足す (§7.4 の `fe4b`) |
| `active_sandboxing_flags` の一時の口を消す義務 (R1.2、J5) | 台帳に行が無い。文案は項 7 (ID の案 `#11-form-submit-sandbox-flags-sink-read`)。登録は `fe4a` の着地の時で、N5 が先に着地していれば登録しない。Re-eval は登録の時に PM が決める (§7.2 H16) |
| `#11-browsing-context-state-ecs-components` (R1.3、L3) | 台帳に pointer の行が在る (deferred program。B1 の plan の §5 req 5 が引き受けた)。`is_fully_active` の残りの枝の受け手 (§7.2 H17)。`fe4a` の着地の時の APPEND の文案は項 9 |
| VM の `well_known.rs` の古い label (R1.2、J8) | 台帳に行が無い。文案は項 8 (ID の案 `#11-well-known-formdata-label-stale-xhr-cite`、Owner の案は CS)。登録を PM に求める (§7.2 H10) |
| `#11-form-reset-reentrancy-lock` (locked for reset。R1.6) | PM 1791 で登録済み (2026-12-12)。台帳に行が在る (`:2255`、Owner L3、Re-eval 2027-01-15)。code の comment に ID が在る (`html_form_proto.rs:585`)。**member で、`fe2r` で閉じる** (PM 1836: PM 1751 の「slot は作らない」は、後から登録した PM 1791 が上書きした)。R1.5a までは「slot は作らない」と書いていた。shell の経路の 2 本立て (`fe5`) は slot を持たない (PM 1751 の範囲のまま)。R1 が出した登録の文案 (file の項 1) は取り下げたまま |
| `#11-form-entry-dirname` (R1.6) | PM 1821 (2026-12-13) で登録済み。**台帳に行が在る** (`:2266`、Owner L3、Re-eval 2027-01-15。R1.7、G9: R1.6 の時点は反映待ちだった、§8 M53)。code の comment に ID が在る (#1019: `submit.rs:189`、`:378`)。member で、`fe6` で閉じる (D4)。受け側の記載 (`fe6`) は PM 1842 (4) で pmo が直す |
| `#11-form-urlencoded-crlf` (R1.6) | PM 1832 で登録済み (Owner L3)。**台帳に行が在る** (`:2270`、Re-eval 2027-01-15。R1.7、G9、§8 M53)。接点 (§1.6)。Trigger は `fe4b` の着地、Re-eval は 2027-01-31、根拠の記載は PM 1836 の末尾の文 (PM 1842 (2)-(4)。台帳の行は pmo が直す)。code の comment の ID は CS の PR (#1021 `207d83d1`) が置いた。`fe4b` の着地の時に APPEND |
| `#11-document-base-url` | 登録済み (2026-09-30、#526)。台帳に行が在る (`:664`、Owner Layout、Re-eval 2027-01-31。文書の URL の home をこの program の plan が決めること: `:658`、`:665`、PM 339)。接点 (§1.6): step 14 の解析の base と encoding の受け手で、sink の `document_url` を消す受け手 (§7.2 H18)。`fe4b` の着地の時に APPEND (§7.4) |
| `#11-script-fragment-navigation-synchronous-url` (R1.9、R1.10) | PM 1871 で決まった (Owner L3、Re-eval 2027-01-15)。PM 1879 で、範囲が口の書き手の全部になり、単位は自分の umbrella を持つ program になった (architect の裁定 r1。`dependency-order.md` の X43)。台帳の行は PM のもので、本 memo からは確かめていない (driver の `step35-R19.md` の E-7: 行はまだ無い。slot の本文の範囲と「umbrella を持つ」の書き換えも本 memo の外)。接点 + 順序の辺 (§1.6): `fe4b` の前提 (§5.1 の辺 (b)、§7.2 H20)。辺が付くのは program の該当の slice 1 本で、`fe4a` の merge もその着地を待ち (program の全体は待たない)、Trigger は「`fe4a` の merge の前」(PM 1871 の訂正、12-19)。本 umbrella の slice では閉じない。もう 1 つの前提である redirect の PR (branch `nav-redirect-document-url`) は slot を持たない (PM 1871): §5.1 の辺 (a) |
| `#11-browsing-context-model-window-open-postmessage` | 登録済み (S5 cohort。台帳の `:686` に APPEND の本文、`:1094` に pointer)。接点 (§1.6): iframe の文書の VM の口が drain されないこと (§7.2 H19)。`fe4b` の着地の時に APPEND (§7.4) |
| `#11-element-lifecycle-hooks` (P1) | 登録済み (2026-10-24、#541)。activation behaviour の受け手 (Q4-g)。submit / reset の button の facet の追記は **PM 1751 で今 APPEND と決まり、PM 1754 で台帳に APPEND 済み** (R1.3、L9: `#11-element-lifecycle-hooks` への APPEND の段落が台帳に在る、§8 M38。§7.3 OQ-6。文案は下の file の項 6) |

文案はすべて `/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/l3/form-entry-list-slot-texts.md` に在る。登録は PM
(前提を確かめてから)。§7.4 の landing item は、どの slot も「登録済みの行を閉じる / 直す」形で書く。

### §7.2 Hand-offs (本 umbrella が直さず、受け側を名指すもの)

| # | 内容 | 受け側 |
|---|---|---|
| H1 | step 5.2 / step 11.4 (image button)。今は `type=image` が text として entry を作る | `#11-input-image-state`、`#11-input-type-keyword-state-mapping` |
| H2 | step 5.8.2 (選ばれた file) | `#11-input-file-shell-staging` |
| H3 | step 6 (encoding の選択、`accept-charset`)、multipart / text/plain、target / noopener / navigable の選択と別の navigable 宛ての口の枠、scheme の表、historyHandling、plan to navigate の step 1-2 (referrerPolicy)、navigate の formDataEntryList (R1.6: serialize の時点は hand-off から外れた。`fe4b` が送信の algorithm の中に入れる、Q4-d。R1.7: action の解析の時点も外れた — `fe4b` が plan の段で行う。解析の base と encoding の受け手は `#11-document-base-url`)。multipart は、VM host の既存の encoder を engine に依らない crate に移して共有する facet (PM 1842 (5))。base の tail の multipart → urlencoded の代替は、`fe4b` がこの slot の ID の comment を付けて elidex-form に運ぶ | `#11-form-navigation` (本文の書き換えは §7.4。PM 1746 が狭める案と step 6 の追記を認めた) |
| H4 | step 5.3 (form-associated custom element) | `#11-element-internals` |
| H5 | §4.10.22.3 step 5.3 (user validity を true に)。user validity の state が無い (§8 M8)。**理由**: user validity は form control ごとの状態 (HTML §4.10.18.1) で、writer が複数ある (送信の step 5.3、利用者が変更を commit した時、focus の変化、reset algorithm)。`:user-invalid` / `:user-valid` の読み手と一緒に 1 つの状態として入れる必要があり、driver の 1 行だけ先に書くと writer の 1 つだけが在る状態になる。**trigger**: `:user-invalid` / `:user-valid` の実装、または form control の状態の component を足す次の PR。**再評価日**: 2027-01-15 | `#11-focus-change-user-validity` (PM 1746: 範囲を「user validity の state と、その writer の全部」に広げ、Owner を L3 にする。PM 1754 で本文が登録済み。文案は上の file の項 2)。`fe4a` は step 5.3 の位置に slot ID 付きの comment を置き、分岐は足さない |
| H6 | select の selectedness の出所。selectedness だけでなく **option の list そのもの**も init の時の写しである (R1.2、J16): `fcs.options[]` を作る `init_select_options` を production で呼ぶのは init の 1 か所で、init の後に挿入・削除した option は list に反映されない。step 5.6 はその list を読むので、同じ欠けを持つ。R1.5 (PM 1824 問2): single の select の entry (D16、`#11-select-single-entry-list`) と、selectedness の書き手の全部 (init の時の selectedness setting algorithm の step 5.1.1、reset algorithm、`size` / `multiple` の attribute change steps、`select_option`、display size の導出) も同じ受け手に渡す: `fe1` は single の読みを base のまま写し、select の書き手に触れない (Q1-h。R1.4 は step 5.1.1 だけを `fe1` に入れていた)。R1.5a: multiple の枝の option の disabled の読みを `is_option_disabled` に替えることも同じ受け手に渡す。述語の読みは list が古くない時にだけ正しいので、list の出所と同じ単位で替える (`fe1` は multiple の枝も base のまま写す)。select の required の missing の判定 (`#11-select-required-placeholder-validity`) と display size の facet も同じ作業の単位で、本 umbrella は触れない (PM 1774)。**理由**: 1 つの枝の読みは「single は高々 1 つ」の不変条件を前提にし、それを立てる書き手を一部だけ直すと base に無い誤った送信を作る (Q1-h の 2 つの場合)。option の側の書き手 (R1.6): 仕様は option の側にも selectedness の書き手を置く (HTML §4.10.10 の option の attribute change steps、insertion / removing / moving steps、`selected` の setter、`Option()` の step 6) と、select の `selectedIndex` / `value` の setter。どれも同じ受け手 (§7.4 の「select の作業の単位」の (2))。**trigger**: select の作業の単位の着手 (PM 1774: 本 umbrella と reconciliation の Slice 1 の後)。**再評価日**: 受け手の 2 つの slot とも 2027-01-31 (PM 1836。R1.5a の時点の台帳の日付は `#11-select-value-split-sot` が 2026-12-16、`#11-select-single-entry-list` が 2027-01-15 で、どちらも select の単位の着手より先に切れる見込みだった。Trigger も「select の単位の着手」に揃う。台帳に反映済み: `:337`、`:2262`。R1.7、G9) | select の作業の単位: `#11-select-value-split-sot`、`#11-select-single-entry-list` (§7.4 の `fe1` の APPEND と「select の作業の単位」の項に、list の件と入力を入れる) |
| H7 | **取り下げ (R1.1、PM 1751)。** `form.reset()` の「locked for reset」は hand-off にせず、本 umbrella に入れた: slice `fe2r` (Q2-e から Q2-i、§5.1)、shell の reset の経路は `fe5`。R1 の理由 (「6 つの軸のどれにも当たらない」) は軸の数え方としては今も成り立つ (§2: reset は軸にせず、交点を 6 行置いた) が、先送りの理由にはならない — script から届く release の abort で、直す形が Q2 と同じであり、新しい設計の決定が無い (TODO 先送り禁止、One issue, one way)。番号は他の節からの参照のために残す | — (hand-off しない。script の経路の flag には、後から登録された slot `#11-form-reset-reentrancy-lock` が在り、`fe2r` が閉じる: PM 1791、PM 1836) |
| H8 | form owner の前向きの解決の欠陥 (§1.6 の表の 4 つの場合)、`form.elements` (`CollectionFilter::FormControls`) の列挙。`form.length` の getter (`html_form_proto.rs:423-424`) は、同じ filter の一時の collection を作り直して数える: comment が「membership の欠けを繰り返す」と書くだけで slot ID が無い (R1.6)。`fe1` が同じ file の `native_form_request_submit` に触れる時に、その comment に受け手の ID を書く (分岐は足さない) | `#11-form-owner-ecs-component` (列挙の所属)。Image Button の除外は隣の `#11-form-elements-image-exclusion` (PM 1793。本 umbrella は触れない、§1.6) |
| H9 | interactive validation の step 3、report validity steps の 1.2 (利用者への報告) | `#11-validation-ui` (roadmap の行。台帳の本文は PM 1754 で登録済み、文案は上の file の項 5)。同じ slot の facet (R1.2、J13): `validationMessage` の getter が返す固定の文字列の stub (`validity_state.rs` の `native_get_validation_message`。slot ID が無かった)。`fe3` がその位置に slot ID を書き、landing で facet を追記する (§7.4) |
| H10 | VM の `well_known.rs` の古い「XHR §4.3」の label (正しくは XHR §4 Interface FormData。macro が捨てる節の label で、観測できる挙動ではない)。**理由**: Rust の文字列 token で、CS lane の comment だけの sweep の diff に入らなかった。本 umbrella の slice はその file に触れない。**trigger**: `well_known.rs` の URLSearchParams / FormData の group に触る次の PR、または CS の次の cite の sweep。**再評価日**: 2027-01-15 | CS lane。R1.1 までは受け手が「slot 提案の末尾に記載済み」だけで ID が無かった (R1.2、J8): 文案を上の file の項 8 に出した (ID の案 `#11-well-known-formdata-label-stale-xhr-cite`)。登録は PM |
| H11 | `command` / `commandfor` の機能 (HTML §4.10.6 の activation behavior step 4-5、§6.5.2)。`fe0` の後、form owner のある type なしの `commandfor` 付き button は送信をやめる (仕様どおり、§1.5) | `#11-invoker-commands` (PM 1754 で登録済み。文案は上の file の項 4) |
| H12 | script 由来の click が送信に届かない (activation behavior が dispatch の段に無い、Q4-g) | activation の機構は `#11-element-lifecycle-hooks` (P1、L3)。`click()` の method は `#11-vm-host-synthetic-dom-event-dispatch`。P1 の本文への facet の追記は §7.3 OQ-6 |
| H13 | fieldset の push の削除、`fcs.disabled` の他の読み手 (`radio.rs`、`init.rs`、shell)、`ElementState::DISABLED` の writer。`is_constraint_validation_candidate` の手書きの OR の collapse は、R1.2 (J2) で hand-off から外して `fe3` のものとしたが、R1.4 (PM 1767 (B)) で reconciliation の Slice 1 に束ねた: 本 umbrella の slice は行わず、辺 Slice 1 → `fe1` の先で済んでいる (Q1-g) | form derived-state reconciliation の umbrella の Slice 1 / 2 / 5、`#11-shell-effective-disabled-predicate-adoption`、`#11-fieldset-disabled-dynamic-insert` (Q1-g) |
| H14 | **前提が無くなった (R1.3、L8)。** R1.2 までの内容は「textarea の値が子の text の変更に追従しない」。#948 `87e08848` が reconciler に `sync_child_text` を足し、dirty でない textarea の値と default value は子の text に追従する (§1.6、§2 の外との交点、§8 M39)。`fe1` の cell の制約は外し、`fe1-textarea-child-text` を足した。番号は他の節からの参照のために残す | — (hand-off するものは無い)。`#11-textarea-defaultvalue-textcontent-reconciliation` は台帳で open のままなので、行の扱いを PM に知らせる (§7.4 の承認の時の項) |
| H15 | 仕様に止める flag が無い再入 (`invalid` の listener の中の `checkValidity()` など) の深さ | `#11-vm-call-depth-guard` (§3.1) |
| H16 | (R1.2、J5) sink の `active_sandboxing_flags` の一時の口 (Q4-e)。`fe4a` が IBP-sandbox の N5 より先に着地した場合だけ在る。**理由**: 文書の flag の accessor (F10r) を作るのは N5 で、`fe4a` が 2 つ目を作らないため。**trigger**: N5 の着地 (driver の読みを F10r に替え、method を trait から削る)。**再評価日**: 登録の時に PM が、登録の日から数えて決める (R1.3、L4。R1.2 は 2027-01-15 と固定していた: 登録は `fe4a` の着地の時なので、固定の日付は登録の前に切れ得る。目安は登録から 30 日)。その日に N5 の着地の見込みが無ければ、口を残す期限を PM が決め直す | 文案は上の file の項 7 (ID の案 `#11-form-submit-sandbox-flags-sink-read`)。登録は `fe4a` の着地の時 (§7.4)。N5 が先なら口を作らず、slot も要らない |
| H17 | (R1.2、J11。R1.3 の L3 で受け手の ID・trigger・日付を足した) `is_fully_active` が答えない枝: navigable の active document だが fully active でない文書 (container が fully active でない child navigable、bfcache)。文書ごとに pipeline が 1 つの model では表せない。browsing context の無い文書の枝は hand-off しない (`fe4a` が答える、Q4-h)。**理由**: 表すには、1 つの World が fully active でない文書を持ち続ける model (B1) が要る。**trigger**: B1 の実装の plan-memo の着手 (per-context の状態の分類)。または、1 つの World に fully active でない文書が残るようになる変更 (bfcache、同じ agent の iframe を 1 つの World に置く変更)。**再評価日**: 2027-01-15 | `#11-browsing-context-state-ecs-components` (台帳に pointer の行が在る。base の `window_has_fully_active_document` の doc comment も同じ ID を引いている)。中身の受け手は B1 の plan (`docs/plans/2026-06-agent-scoped-ecsdom-world.md`) の §5 の 2 つ: **req 1** の Dynamic membership (navigation で離れた文書は cached-or-despawned。bfcache は fully active でないまま保つ) と **req 5** (per-context の状態を、その事実の entity の component に。この slot を全部引き受けると書いている)。`fe4a` は `is_fully_active` の docstring にこの slot ID を書き、着地の時に slot へ APPEND する (文案は上の file の項 9、§7.4 の `fe4a`)。R1.2 は「memory が STALE なので plan の節を名指す」としていたが、docstring に書ける ID が無くなるので、ID と節の両方を書く形に直した |
| H18 | (1) §4.10.22.3 step 14 の解析の base (submitter の node document の document base URL。`<base>` を読む) と encoding (その文書の character encoding)。`fe4b` の driver は base の tail と同じく文書の URL を base にして解析する (Q4-d の 4)。submitter が form の文書と別の文書に在る場合も同じ値を使う。**理由**: bound な文書の `DocumentBaseUrl` は fallback に `about:blank` を渡して作られていて (`elidex-dom-api` `document_base.rs:112-119` の doc comment)、相対の `<base href>` の frozen URL は `about:blank` に落ちる (`compute_frozen_url`、`:41-47`)。それを form の解析に使うと相対の action が step 15 で失敗し、base では届いていた送信が黙って消える。elidex-form の中に 2 つ目の導出を作らない。(2) sink の `document_url` の一時の口 (Q4-b、Q4-d の 4)。**理由**: 文書の URL は document の entity の事実として読めず、その home はこの slot の plan が決める (台帳 `:658`、`:665`、PM 339)。本 umbrella は component も写しも足さない。`document_url` が返す値が form document の URL であることは、H20 の 2 つの前提に依る (R1.9。その後で成り立つ条件は裁定の不変条件 2: Q4-d の 4、R1.10)。**trigger**: (1) は slot の program が `DocumentBaseUrl` を正しく保つようになった時。(2) は home が決まった時 (driver の読みを home の読みに替え、method を trait から削る。home の答えが B1 なら B1 の plan の §5 req 5 が行う) | `#11-document-base-url` (既存。Owner Layout、Re-eval 2027-01-31。読み手を性質で定める program で、base の `form_input.rs:225` はその seed に当たる)。`fe4b` が解析の位置と `document_url` の doc comment に ID を書き、着地の時に APPEND (§7.4) |
| H19 | iframe の文書 (in-process の child の pipeline) の VM の口 (`take_pending_navigation`) は drain されない。`fe4b` の後、その文書の form の `requestSubmit` / `submit()` は予約と task まで進み、intent が口に残って navigate しない (その文書の `location.*` と同じ)。**理由**: 口を drain するのは top-level の pipeline の 2 か所だけで (§8 M57)、child の navigable の navigation は multi-document の model の持ち物である。form だけの drain を足すと `location.*` と別の 2 本目になる。**trigger**: slot の program が child の navigable の navigation を入れる時 (その drain が form の intent も運ぶ: 口は 1 つ) | `#11-browsing-context-model-window-open-postmessage` (既存、S5 cohort)。`fe4b` の着地の時に APPEND (§7.4) |
| H20 | (R1.9、PM 1871。R1.10、PM 1879) sink の `document_url` と旧経路の `current_url()` が読む値と、口の 1 枠の意味の、書き手の側の欠け 2 つ。(a) cross-document の commit の所が、redirect した load の後に、要求した URL で engine の URL を上書きする (history の entry と chrome への通知も要求した URL)。(b) engine の口の書き手 (`location.*`、reload、`window.open` の自分宛て。`fe4b` からは form の task) が、step 16 を決めずに口に置く: same-document の fragment navigation で文書の URL と entry が同期に変わらず、口に step 21 に届かない navigation が入る。**理由**: どちらも navigation の commit と、engine の navigate の入口の欠陥で、form の送信の algorithm の外に在る。`fe4b` が直すと、commit の所と、入口・step 16 の判定・2 つの shell の drain の枝を form の PR が持つ。(b) は軸が 3 つを超える単位で、自分の umbrella を持つ program である (裁定の答え (2))。先送りではない: 2 つとも `fe4b` の前提の辺で、`fe4b` はその後に着地する (§5.1。列は (a) → (b) の slice → `fe4b`)。**trigger**: `fe4a` の merge の前 (PM 1871 の訂正、12-19: 辺は `fe4b` の前提で、`fe4a` の merge も同じ着地を待つ。待つ相手は (a) と、(b) の program の該当の slice 1 本だけで、slice を切り離せない時は PM に戻す。(b) の program の umbrella は `fe4a` の実装より前に始め、architect の構造 review、その後に plan-review を通す: §5.1)。**再評価日**: (b) は 2027-01-15 (backstop)。(a) は slot を持たない PR で、日付は無い | (a) redirect の PR (branch `nav-redirect-document-url`、L3。slot は無い: PM 1871)。(b) `#11-script-fragment-navigation-synchronous-url` の program (Owner L3、Re-eval 2027-01-15。`dependency-order.md` の X43。裁定は `handoff/architect/rulings/2026-12-19-fragment-navigation-decided-at-the-engine-navigate-entry.md`) |

### §7.3 Open questions

**PM 向け — 決着したもの** (R0 の OQ-1 から OQ-5、R1 の OQ-6)

- **OQ-1 (form-owner component を先に入れるか)** — architect の r1 が答えた: **先に入れない**。順序の辺は置かず、
  契約 3 つにする (Q1-e、§1.6)。form-owner の program を本 umbrella の後に置くかは PM の日程 (architect の注:
  技術的には `fe5` の後だと、読み手 (1) の shell の分が消えていて移行が小さい)。
- **OQ-2 (PM 1739 の列挙に無い 2 slot を member にする)** — **PM 1746 で決着**: 2 つとも member でよい。
  `#11-implicit-submission-default-button-and-field-count` の Owner は Layout から L3 に移る (Layout への連絡は PM)。
- **OQ-3 (IBP-sandbox N5 との順序)** — architect の r1 が答えた: **順序の辺は置かない**。契約 4 つにする (Q4-e)。
  `fe4a` が先に着地する時の flag の出所も Q4-e に書いた。
- **OQ-4 (`#11-form-navigation` を一部だけ member にする)** — **PM 1746 で決着**: §7.4 の `fe4a` / `fe4b` の文の
  とおり slot を狭める案を認める。
- **OQ-5 (台帳に無い gap の登録)** — **PM 1746 で決着**。文案は
  `/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/l3/form-entry-list-slot-texts.md`:
  (a) locked for reset (H7) の slot の文案 (本 umbrella に入れる案を併記)。→ **R1.1: PM 1751 で「入れる」に決着。**
  slot は作らず、slice `fe2r` と `fe5` で閉じる (Q2-e から Q2-i)。文案の file の項 1 はその旨に書き換えた。R1.6: その後 PM 1791 が
  script の経路の flag に slot `#11-form-reset-reentrancy-lock` を登録し、PM 1836 がそちらを正とした (member、`fe2r` で閉じる)。
  (b) `#11-focus-change-user-validity` の範囲を広げ Owner を L3 にする本文の文案 (H5)。
  (c) step 6 の encoding の選択は `#11-form-navigation` の本文に足す (§7.4 の landing item)。
  あわせて invoker commands の slot の文案 (H11) と、`#11-validation-ui` の台帳の本文の文案 (H9)。
  → **R1.2: PM 1754 で扱いが決まった。** 文案の file の項 2 (`#11-focus-change-user-validity` の本文)、項 4
  (`#11-invoker-commands`)、項 5 (`#11-validation-ui` の本文)、項 6 (P1 への APPEND) は PM が登録する。項 3 (step 6 の
  文) は `fe4b` の着地の時に足す。項 1 は取り下げ済み。
  D4 / D5 / D7 は PM 1739 で本 umbrella の範囲なので slot は要らない。

- **OQ-6 (`#11-element-lifecycle-hooks` (P1) の本文に、submit / reset の button の activation の facet を足すこと)** —
  **PM 1751 で決着: 今 APPEND する** (`fe5` の着地を待たない)。文案は上の file の項 6 (着地の前の APPEND なので、
  `fe5` が作るものは「予定」の形で書いてある)。これは §7.4 の landing item ではなく、記録は「PM 1751 で今 APPEND」で
  ある。`fe5` の landing に残るのは、その「予定」を着地の事実に直す 1 行だけ (§7.4 の `fe5`)。
  P1 の slot の本文は、named risk の **P1-R3** に「form の activation の移行 (B13)」を既に挙げている。項 6 の APPEND は
  それと別の facet ではなく、P1-R3 のその項が指す中身 (submit / reset の button の分岐と、判断の関数の名前) を名指す
  もので、APPEND の文が P1-R3 を引く (R1.2、J26: 同じ facet を 2 か所に書かない)。
  問いの中身 (R1): Q4-g で、「どの click からでも activation behavior が走る」機構 (DOM §2.9 の dispatch の
  step 6.4-6.5、6.9.6.1 / 6.9.8.2、12.1) を本 umbrella に入れず P1 に hand-off した (§4 の H1 の lens は全行が hand-off)。受け手の slot は
  在るが、本文が列挙する collapse の対象は checkbox / radio / label で、submit / reset の button (同じ
  `content/event_handlers.rs` の click の handler の中) と「script 由来の click が送信に届かない」が書かれていなかった。

**PM 向け — 新しい問い**

- 判断を求める問いは無い (R1.6)。R1 の OQ-6 と「locked for reset を入れるか」は PM 1751 で、文案の扱いは PM 1754 で、
  memo を分けるかは PM 1755 で、D15 の範囲と候補の判定の束ねは PM 1767 で、D15 の置き場・D16 の持ち主・H11 の数え方は
  PM 1824 で決着した。R1.4 が PM に知らせた 3 つの今の状態:
  - **`fe1` が select の書き手に 1 step を足す** — **取り下げ** (PM 1824 問2)。step 5.1.1 は select の作業の単位が自分で
    入れる。`fe1` は `select/mod.rs` に触れない。
  - **台帳に行がまだ無い slot** — **解消** (A5-1)。`#11-select-single-entry-list` (PM 1807) と
    `#11-form-entry-datalist-ancestor` (PM 1813) は台帳に行が在る (§8 M47)。
  - **reconciliation の Slice 1 の範囲が広がったことの記録** — その umbrella の memo に PM 1767 (B) の pointer を 3 行置いた
    (R1.5、A3-2。Q1-g)。本文の書き換えは Slice 1 の per-PR plan のまま (§7.4)。

  台帳の側の状態 (memo は直さない。pmo への連絡は PM)。R1.5 が「PM に知らせる」とした 3 つは決着し、**台帳に反映済み**である
  (R1.7、G9。R1.6 は「pmo の反映待ち」と書いていた。台帳は `project_open-defer-slots.md`、行の番号は §8 M53):
  - `#11-select-single-entry-list` の受け手 (「umbrella の Q1-h / fe1」→ select の作業の単位) — PM 1824 で決着、反映済み
    (台帳の `:2262`)。
  - `#11-select-required-placeholder-validity` の Re-eval (2026-12-31 → 2027-01-15) — PM 1824 で決着、反映済み (`:2243`)。
  - `#11-form-disabled-submitter-entry` の Re-eval (2026-12-31 → 2027-01-15) — PM 1824 で決着、反映済み (`:2244`)。

  R1.6 の分:
  - `#11-select-value-split-sot` と `#11-select-single-entry-list` の Re-eval が select の単位の着手より先に切れる件 —
    PM 1836 で決着、反映済み (`:337`、`:2262`): どちらも Re-eval 2027-01-31、Trigger は select の単位の着手 (§7.2 H6)。
  - PM 1751 (「locked for reset の slot は作らない」) と PM 1791 (`#11-form-reset-reentrancy-lock` の登録) の並立 —
    **PM 1836 で決着**: PM 1791 が上書きした。slot は member で、`fe2r` で閉じる (§1.6、§7.1)。
  - `#11-form-entry-dirname` (PM 1821) と `#11-form-urlencoded-crlf` (PM 1832) は台帳に行が在る (`:2266`、`:2270`。§7.1)。
    R1.6 は「行がまだ無い」と書いていた。

  R1.7 の分 (PM 1842 で決着。台帳の行は pmo が直す):
  - `#11-form-urlencoded-crlf`: 根拠の記載は PM 1836 の末尾の文 (台帳の行は「PM 1836 (5)」と引いている)、Re-eval は
    2027-01-31、Trigger は `fe4b` の着地 (PM 1842 (2) (3))。serializer の一本化 (form の側も URLSearchParams と同じ
    URL §5.2 の実装を使う) はこの slot の単位に含める (PM 1842 (5))。
  - `#11-form-entry-dirname`: 受け側は `fe6` (PM 1842 (4)。台帳の行は「未着地の plan ではなくこの slot」と書いている)。
  - multipart の encoder の共有は `#11-form-navigation` の facet (PM 1842 (5)。本文は §7.4 の `fe4b`)。
  - navigate の同じ条件を「step 15」と引いていた code の comment は、CS が #1023 (`c756ffa1`) で step 16 に直した
    (PM 1842 (1)。済み)。
  - step 12 の空の `formaction` と step 17 の enctype は `fe4b` で cell 付きで直す (PM 1842 (6)。Q4-d の 4)。
  - CS の comment の PR は着地した (#1021 `207d83d1`)。`fe1` / `fe4b` が ID の comment を運ぶ (PM 1842 (7)。§5.1)。

  **PM に知らせる** (R1.7。判断は求めない): step 14 の解析の base と encoding の受け手を `#11-document-base-url` (Owner
  Layout) と書いた (Q4-d の 4、§7.2 H18)。R1.6 までは「action の解析の時点と base」を `#11-form-navigation` に残していた:
  時点は `fe4b` で閉じ、base は既存の slot の population に当たるのでそちらに寄せた。`#11-form-navigation` の本文の書き換え
  (§7.4 の `fe4b`) から「base」が外れ、`#11-document-base-url` に APPEND が 1 つ増える。**PM 1847 で認められた**: APPEND に
  「この slot が直った時に form の action の解析も `DocumentBaseUrl` を読む形に替える」義務を入れる (§7.4)。Layout への
  知らせは着地の時に PM が行う。

  **PM に知らせる** (R1.8。判断は求めない): (1) `fe4b` の着地の APPEND が変わった (§7.4)。`#11-browsing-context-state-ecs-components`
  への APPEND (R1.7 が `fe4b` の項に書いたもの) は取り下げ、`#11-document-base-url` への APPEND が義務を 2 つ持つ: step 14 の
  base と encoding、sink の `document_url` を消すこと。文書の URL の home はその slot の plan が決める (台帳 `:658`、`:665`、
  PM 339) ので、受け手をそこに寄せた。(2) `#11-browsing-context-model-window-open-postmessage` に APPEND が 1 つ増える
  (iframe の文書の口が drain されないことに form の intent が加わる、§7.2 H19)。どちらも既存の ID で、新しい slot は無い。

  その下の 1-3 は R1.3 で出したもの:
  1. **決着 (PM 1767 (A)、PM 1824 問1)**: D15 (textarea の wrapping transformation) は、PM 1739 の範囲への追加として本
     umbrella に残す。slot は作らない (R1.3 はこれを「範囲の追加を知らせる」として出していた)。置き場は slice `fe7`
     (PM 1767 (A) の「`fe1` に」は PM 1824 問1 が置き換えた)。
  2. **登録の依頼**: 文案の file の項 8 (H10)。項 7 (H16) は **`fe4a` の着地の時に登録し、IBP-sandbox の N5 が先に着地
     していれば登録しない** (R1.3、L4: R1.2 はこの条件を §7.3 に書いていなかった)。Re-eval は登録の時に決める。項 9
     (H17 の APPEND) も `fe4a` の着地の時。
  3. **記録の依頼**: §7.4 の「umbrella の承認の時」の項 (member の slot の Re-eval の再設定、textarea の slot の状態)。

**architect の再提出で見てもらう点** (PM の判断は要らない)

- R-1 の 4 点の答え (Q4-c) と、X36 の slice 2 / X35 の PR-2 との揃え方。
- R0 の `fe4` を `fe4a` / `fe4b` に割ったこと (§4 の H11、§5.1)。slice は 7 から 8。
- R1.1 で slice `fe2r` を足したこと (PM 1751。slice は 8 から 9、辺は `fe2` → `fe2r` → `fe5`)。§2 は軸を増やさず、
  reset との交点を 6 行置いた。
- Q1-b の不変条件の文言を変えたこと (§4 の H10)。slice の順は変えていない。
- disabled の述語を reconciliation の umbrella の `is_effectively_disabled` に乗せたこと (Q1-g)。R1.3 (L1) で、同じ
  L3 の in-flight の program との間に**辺を 1 つ置いた**: reconciliation の Slice 1 → `fe1` (R1.2 までは辺を置かず、
  先に着地した方が述語を作るとしていた)。`dependency-order.md` への反映は architect。R1.2 (J2): 乗せる読み手に
  constraint validation の候補の判定 (`fe3`) を足した — reconciliation の Slice 2 に割り当てられている collapse を
  `fe3` が行う、と R1.3 までは書いていた。**R1.4 (PM 1767 (B)): その collapse は Slice 1 に束ねる。** 依存の順の入力は
  辺 1 つのまま (「reconciliation の Slice 1 → `fe1`」) で、変わるのは辺の先の Slice 1 の中身である: 述語 + `:disabled` /
  `:enabled` + step 5.1 の読み手 + constraint validation の候補の判定。`fe3` は候補の判定の切り替えを行わず、Slice 1 と
  `fe3` の間の窓は無い (§5.1 の順序の段落)。
- R1.4 で変わった点: (1) 上の Slice 1 の中身 (PM 1767 (B))。(2) `fe1` が閉じる slot が 3 つ増えた (PM 1775 / 1807 /
  1813。R1.5: PM 1807 の slot は select の単位に移り、増えたのは 2 つ)。slice の数、軸、辺の数は変わらない (R1.5 で slice と
  辺が 1 つずつ増えた: 下)。(3) `fe1` が tree の上向きの climb を 1 つ足す (`has_datalist_ancestor`、§2 の `tf` の行)。
  (4) DOM-Codex の次の単位と `reconciler.rs` が重なる: 着地の順は PM (§5.1。R1.5: その単位は着地済みで、今は重なりが無い)。
- R1.5 で変わった点 (構造を変える改訂): (1) slice が 9 から 10 になった: `fe7` (textarea の wrapping transformation、D15)。
  辺は `fe1` → `fe7` の 1 つで、chain の外 (`fe6` と同じ形)。§2 は軸を増やさず、`fe7` との交点を 7 行置いた。(2) `fe1` の範囲が
  狭まった: D15 は `fe7` へ、D16 と selectedness setting algorithm の step 5.1.1 は select の作業の単位へ (PM 1824)。`fe1` は
  single の select の観測できる挙動を変えない。select の単位との間に辺は足さない (PM 1774 の順のまま)。(3) §4 の H11 の
  規則 2 と規則 5 の境界を 1 つにした: `fe4a` の数は 2 から 1 に、(参考) R0 の `fe4` の数は 3 から 2 になった。`fe4` を
  割ったままにする理由は数ではなく、Security by structure (step 4 が navigation より先) と NAV の独立である。(4) `fe1` が
  `is_submittable` を category の唯一の判定にする (Q1-j)。(5) `has_datalist_ancestor` の climb を「shadow root で止まる」形に
  した: tree-model の `tf` の一覧に足すものは無くなった (R1.4 は「1 つ足される」と書いていた)。(6) reconciliation の memo に
  pointer を 3 行置いた (本文は書き換えていない)。
- R1.5a で変わった点: `fe1` は multiple の select の枝も base の読みのまま写す (option の disabled は init の時の写し)。
  読みを `is_option_disabled` に替えること、cell `fe1-select-optgroup-disabled-dynamic`、PM 1805 の facet のうち送信の経路の
  分の閉じは select の作業の単位へ移った (L3 の driver の判断。PM 1824 問2 の理由の当てはめ: §4 の lens)。`fe1` は select の
  観測できる挙動を single も multiple も変えない。slice、辺、軸、`fe1` の数 (2) は変わらない。
- R1.6 で変わった点 (slice、辺、軸は変わらない。設計に触れる局所の改訂): (1) Q4-d: serialize を送信の algorithm の中 (elidex-form の
  driver、step 26 の枝) に入れ、口 (`NavigationRequest`) は form に依らない POST の body を運ぶ。shell の tail は navigate
  するだけになり、step 12-26 の式は `fe4b` で elidex-form に移る (R1.5a は「tail は動かすだけ」で、口が entry list を運ぶと
  していた: `elidex-script-session` が elidex-form の型を名指せず循環になる、A1-1)。`fe4b` の数は 1 から 2 (§4 の H11)。
  URL の解決は task の本体のままで、時点の差は `#11-form-navigation` に残る (R1.7 で閉じた)。(2) Q1-e: 列挙は listed element を
  返し、読み手が category で絞る (reset は要素の種類で resettable)。form owner を書く 2 つの所が同じ「listed か」を通る。
  (3) P0-b: `is_submit_button` の定義は `elidex-form-core`。(4) Q-g: directionality の定義の置き場 (PM 1837、裁定 r1)。
  `fe6` は `push_dir_attr` の `auto` の枝も同じ PR で替える。(5) §4 の H11 に、述語と algorithm の両方に当たる関数の決め方を
  1 文足した (r1 (`1140817d`) の注 3)。(6) member の slot が 2 つ増えた (`#11-form-reset-reentrancy-lock` → `fe2r`、
  `#11-form-entry-dirname` → `fe6`)。閉じる slice は変わらない。
- R1.7 で変わった点 (slice、辺、軸は変わらない。設計に触れる局所の改訂。R1.6 の Step 4.5 の決定 G1-G9 と PM 1842): (1) Q4-d の 4:
  step 12-17 は driver が plan の段の前に仕様の順で行う (R1.6 は task の本体で解いていた: step 15 の return が前の予約を
  消していた)。予約は絶対 URL を持つ。解析の base と encoding は `#11-document-base-url`。文書の URL の読み方は R1.8 が替えた
  (下)。(2) Q4-d の 5: 口の drain は 2 つで、app-mode の
  `navigate`・load・`deferred_navigation` が POST の resource を運び、navigate の step 16 の条件を見る。(3) Q4-c の 3: token は
  process で一意。(4) `fe4b` が仕様との差 4 つを直す (空の `formaction`、enctype の state、空の query の `?`、POST の fragment)。
  (5) Q1-e: `is_listed` / `is_resettable` の核は tag を取る。fieldset / object の既知の差の行。(6) serializer の主張を送信の
  経路に限り、一本化の受け手を書いた (PM 1842 (5))。`fe4b` の数は 2 のまま (§4 の H11)。
- R1.8 で変わった点 (slice、辺、軸は変わらない。Q4-d と、それが依る Q4-b / Q4-c の所を 1 回で書き直した: 同じ所に 3 回続けて
  IMP が出たので、patch ではなく algorithm の step と入力の表から書いた): (1) Q4-b / Q4-d: driver の引数は呼び出しで決まるもの
  だけで、script が変えられる入力は driver がその step で読む。文書の URL は sink の `document_url` (状態の読みの 2 つ目。
  一時の口で、消す受け手は `#11-document-base-url`)。(2) 旧経路は engine の `current_url()` を読み、返った URL を
  `resolve_nav_url` に通す。(3) iframe の文書の口が drain されないことを接点に書いた (§1.6、§7.2 H19、§6 F21)。(4) §6 F20 の
  load の道は答えが出て、残りは `deferred_navigation` の不変条件。`fe4b` の数は 2 のまま (§4 の H11)。
- R1.9 で変わった点 (Q4-d の設計、slice、軸は変わらない。umbrella の外からの辺が 2 つ増えた。R1.8 の re-check の決定 D-1 から D-5 と
  PM 1871): (1) 「engine の `current_url` は文書の URL である」という前提を、成り立つ条件つきに直した: redirect の PR と
  `#11-script-fragment-navigation-synchronous-url` の 2 つが `fe4b` の前提の辺 (§5.1、§7.2 H20)。(2) Q4-c の 1: 1 枠の後勝ちが
  仕様と合うのは navigate の step 21 に届く navigation の間で、fragment navigation は step 16 で終わる。(3) §6 F19 の (c) の問いを
  替えた (2 つの値がどの commit の後も同じか。答えを出すのは redirect の PR)。(4) cell 3 つを足し、2 つを直した。(5) §4 の H11 の
  cell の数と「どちらの読みでも」の範囲を直した。`fe4b` の数は 2 のまま (前提は PR の外)。
- R1.9a で変わった点 (PM 1871 の訂正、12-19。設計、slice、軸、辺は変わらない): (1) `fe4a` の merge だけが `fe4b` の前提 2 つの着地を
  待つ (§5.1 の辺の段落と制約)。fragment の slot の単位の日程と、その単位が設計するものを同じ所に書いた。(2) Q4-c の 2 の順序の
  主張を、navigate の step 21 に届く `location.assign` に限った (§2 の NAV × PATH、cell `fe4b-submit-then-location-assign` も)。
- R1.10 で変わった点 (PM 1879: architect の裁定 r1 を採る。slice、軸は変わらない。辺 (b) の範囲と供給元が変わり、2 つの前提の間に
  辺が 1 本在る。R1.9a の re-check の決定 E-1 から E-6): (1) Q4-c の 1 / 2 / 3: 口に入るのは navigate の step 21 に届く navigation
  だけ。engine の navigate の入口 1 つが step 16 を口に書く前に決め、form の task の本体も同じ入口を呼ぶ (GET が fragment
  navigation に当たれば、口に何も入らず、予約は消費される)。入口は前提の program のもので、入口を呼ぶことと documentResource を
  渡すことが `fe4b` である。(2) 辺 (b): 範囲は口の書き手の全部、供給元は自分の umbrella を持つ program の slice 1 本、列は
  redirect の PR → その slice → `fe4b`、`fe4a` の merge は redirect の PR とその slice だけを待つ (§5.1)。(3) R1.7 の「app-mode の
  `navigate` の step 16 の判定に documentResource の条件を足す」を取り下げた: その slice の後、shell は drain した要求について
  step 16 を決め直さない (Q4-d の 5)。(4) cell を 3 つ足し (form の GET が fragment navigation になる 3 つの形)、7 つを直した
  (1 つは名も替えた)。(5) §6 F19 の (c) を裁定の不変条件 2 の形にし、commit の所の一覧の home を redirect の PR にした。(e) を
  足した。`fe4b` の数は 2 のまま (入口は前提の program の形、§4 の H11)。
- **裁定が解いておらず、PM に戻す点** (R1.10。本 memo は決めていない): 辺 (b) が付く slice の中身。裁定の答え (1) は「不変条件
  1〜4 を engine の側の起点について、2 つの shell の両方で成り立たせる slice」、答え (2) は「不変条件 1 と 2 を engine の側の起点に
  ついて供給する slice」と書く。本 umbrella の `fe4b` は不変条件 4 に依る (drain した要求を shell が決め直さないこと。R1.7 が
  app-mode に足すとした documentResource の条件を取り下げた根拠) ので、program の umbrella が 1 と 2 の slice と、3 と 4 の slice を
  別に切ると、「1 と 2 の slice」だけの後では、fragment だけが違う URL への POST が app-mode の drain で same-document と分類される
  枝が残る。その場合に辺と `fe4a` の merge の待ちがどの slice に付くかを、program の umbrella の構造 review の時に決めてほしい
  (§5.1 の「その slice が供給するものの範囲」)。
- R1.3 で変わった、r1 の答えに触れる点: (1) 上の辺。(2) Q4-h と §6 F5: #954 の marker `NavigableDocument` を
  `is_fully_active` が読む事実の第一候補にした (注 2 の「document の entity の事実」に当たる。marker の意味を広げて
  よいかは `fe4a` の plan が確かめる)。(3) §4 の H11 の数え方の規則と、`fe4a` の数 (2、割らない)。

**次の review で見てもらう点** (R1.10。architect が裁定に照らして差分を 1 回見る: PM 1879。L3 の re-check は無い)

- 裁定の不変条件 1〜5 と答え (1)-(3) を入れた所: Q4-c の 1 (口の意味と分担)、2 (順序)、3 (task の本体が入口を呼ぶ)、Q4-d の表の
  step 13 と task の行、Q4-d の 4 (不変条件 2 の形) と 5 (shell に条件を足さない)、§1.6 / §7.1 の slot の行、§2 の NAV の行と外との
  交点、§5.1 の辺 (b) の表・「その slice が供給するものの範囲」・「日程」・制約、§7.2 H20。
- 分担の線: 入口と step 16 の判定と適用、shell の drain の枝は前提の program。`fe4b` は入口を呼び、documentResource を渡す
  (§4 の H11 の `fe4b` の行、§6 F19 の (e))。
- §5.3 の新しい cell 3 つと、直した 7 つ (期待値の根拠の step、base の真の状態、分担)。
- 上の「裁定が解いておらず、PM に戻す点」。

(R1.9、R1.8、R1.7、R1.6 の時点で書いた同じ見出しの一覧は、記録の file の §10 の R1.10、R1.9、R1.8 の項に逐語で在る。)

**R1.5 の時点で、次の review で見てもらう点として書いたもの** (architect の構造の review と、その後の 5 軸の full re-review)

- `fe7` を slice にしたこと: 名前 (§4 の lens の末尾)、`fe1` と `fe7` の間の step 5.10 の状態 (base と同じ API value)、§2 の
  「`fe7` との交点」の 7 行、§5.3 の `fe7` の cell (位置でなく性質で書いた期待値)、§6 F15 に残した形の問い。
- `fe1` と select の作業の単位の境界 (Q1-h): `fe1` が select の 2 つの枝を base のまま写すこと (R1.5a で multiple の枝の
  option の disabled の読みも写しに戻した: L3 の driver の判断、§4 の lens)、`fe1` の select の cell が仕様と base の一致する
  場合だけを pin すること、§7.4 の「select の作業の単位」の項に書いた入力の一覧に漏れが無いか。
- §4 の H11: 規則 2 と規則 5 の境界の文、全 slice の数え直し、R0 の `fe4` の数が 2 になった後も割ったままにする理由。
- Q1-j: `is_submittable` を category の唯一の判定にすること。reconciliation の Slice 1 が同じ関数 (`is_constraint_validation_candidate`)
  を先に書き換えることとの関係。
- Q1-i: climb の形と `is_html_datalist` の共有、`fe1-datalist-ancestor` の対照 B と (5)。
- §2 の「reconciliation の Slice 1 との交点」に足した 2 行 (shell の click の入口の窓、button の条件) と、§7.4 の Slice 1 への
  入力の (5) (6)。reconciliation の memo に置いた pointer の文面。
- base の移動で変えた cite (§8 M44) と、test の file の行数 (§8 M46)。

**R1.4 の時点で、次の review で見てもらう点として書いたもの**

- Q1-g: Slice 1 の中身の 4 つと、本 memo が持たない file への入力の書き方 (§7.4)。§2 の「reconciliation の Slice 1 との
  交点」の 6 行。`fe3-fieldset-undisabled-candidate` が pin になったこと。
- Q1-h: single の select の「高々 1 つ」を書き手 (`init_select_options`) に置いたこと (§4 の lens、§6 F17)。PM 1774 の
  範囲との境界 (R1.5: PM 1824 問2 で、この step ごと select の単位に移った)。
- Q1-i: submitter の entry を作る場所を step 5 の中の 1 か所にしたこと (D17 は専用の分岐なしで閉じる)。
  `has_datalist_ancestor` の置き場と、`#11-constraint-validation-candidate-coverage` との接点 (§1.6)。
- §4 の H11: R1.4 の補足 3 つを `fe1` の数に入れなかった理由 (規則 2 と 3 への追記。R1.5: 規則 3 への追記は取り下げた)。
- base の移動で変えた cite と型の記述 (§8 M41)。

**R1.3 の時点で、次の Step 4.5 (Axes 2 / 3 / 5) で見てもらう点として書いたもの**

- §4 の H11: 数え方の規則 6 つと全 slice の表。特に `fe4a` の数 (2) と、同じ段落に書いた別の読み方 (1 と 3)。
- Q1-g と §5.1: 辺 Slice 1 → `fe1` (R1.3 が挙げていた「`fe3` が候補の判定を替える時の束ねの条件」と「Slice 1 と `fe3` の
  間の窓」は、R1.4 で無くなった: 上)。
- Q4-h と §6 F5: #954 が決めたことと決めていないこと、事実の書き手の一覧、(a) が否の時の枝。§7.2 H17 の受け手。
- D15 (textarea の wrapping transformation) を `fe1` に入れたこと (§0.1、§4 の lens、§6 F15)。指示の外で足した
  (R1.4: PM 1767 (A) で承認。R1.5: PM 1824 問1 で slice `fe7` に移した)。
- base の移動で変えた cite と主張 (§8 M35-M40)。
- R1.2 で変わった、r1 の答えに触れる点 (architect の再提出は `68f7ea04` で行うと決まっている。R1.2 の差分の扱いは PM):
  (1) Q4-e の (iv): N5 が pin した C34 / C35 の期待値が変わる slice は `fe5` (R1 は `fe4a`)。契約 (持ち主は本
  umbrella の側、順序の辺は置かない) は変えていない (J20)。
  (2) §4 の H10: (ii) の共存の区間は `fe2` から `fe5` の前までで、r1 が認めた `fe4` と `fe5` の間より広い (J7)。
  (3) Q4-h: `is_fully_active` は browsing context の無い文書に false を返す形で `fe4a` に着地させる。その事実の
  engine-independent な読み方は `fe4a` の plan が確かめる (注 2 と B1 の §5 req 5 に触れる。J11、§6 F5)。
  (4) Q2-b: 本 umbrella が足す 4 つの component の型を elidex-form の外に公開しない (J21)。
  (5) requestSubmit の step 2 を `fe2` から `fe4a` に移した (J1。`fe2` の marker の読み手は `construct_entry_list`
  だけ)。

**per-PR plan が決める設計の問い** (PM の判断は要らない)

- **Q-e** — R1 で umbrella が決めた (Q4-c。R1.6 で Q4-d が resource の中身と口の型の形を決めた)。`fe4b` の plan に残るのは型と
  field の名、driver の中の純関数の切り方、`deferred_navigation` の型と不変条件 (§6 F20)、§6 F19 の 4 つの確認。token の出所と URL を解く
  時点は R1.7 で umbrella が決めた (Q4-c の 3、Q4-d の 4)。
- **Q-f** (`fe0`): `FormControlKind` に Auto の variant を足すか。
- **Q-g** (`fe6`): 要素の directionality は 1 つの定義で、`:dir()` と `dir` の hint が同じものを読む。**置き場は PM 1837 で
  決着した** (architect の裁定 r1、`handoff/architect/rulings/2026-12-13-directionality-definition-placement.md`。
  `dependency-order.md` v58 の X42 の契約 (6))。R1.5a は置き場を `elidex-dom-api` としていた: `elidex-dom-api` は
  `elidex-css` と `elidex-style` に依存していて、`:dir()` (selector の照合) と `dir` の hint (`elidex-dom-compat`) から
  届かない (A1-3)。決まったこと:
  - **定義は 1 つ。置き場は crate の名でなく 3 条件で決まる**: (i) 3 つの読み手 — step 5.11 (`elidex-form`)、selector の
    照合 (`elidex-css`)、`dir` の hint (`elidex-dom-compat`) — の全部から、依存の向きを逆にせずに届く。(ii) algorithm の
    入力 (value を持つ component、slot の割り当て、tree、Text、属性) の型が見える。(iii) engine に依らない。
  - **当てはめでは `elidex-form-core`** (依存は `elidex-plugin` と `elidex-ecs`。value を持つ `FormControlState` を定義する
    crate。最初の strong な文字の判定は、依存を持たない `elidex-bidi` への依存を足して使う: §8 M52)。`elidex-ecs` は (ii) を
    満たさない (`FormControlState` が見えない)。`fe6` の plan は別の置き方を選んでもよいが、その場合は 3 条件で理由を書く。
  - **採らない形**: value の読みを注入する形 (callback で渡す)、value を見ない版を別に並べる形、**directionality を
    component として保存する形** (R1.7、G5)。directionality は読む時に導く: 入力 (control の value、slot の割り当て、
    子孫の Text、祖先の `dir`) の書き手が多く、保存すると、そのどれかが変わるたびに書き直す書き手を全部に置くことになる。
    `fe0` の `is_submit_button` と同じ「保存せず、定義 1 つから読む時に導く」形である (§4 の H11 の PRED)。
  - **既に在る 2 つ目の実装を残さない**: `elidex-dom-compat` の `push_dir_attr` (`presentational.rs:401`) の `auto` の枝は、
    `fe6` の同じ PR で同じ定義を呼ぶ形に替える (`fe6-dir-hint-same-definition`)。替えられない事情が在れば、`fe6` の plan が
    受け手の slot を名指して PM に上げ、`fe6` の landing item に書く (§7.4)。黙って 2 つ並べない。
  - **持ち主**: 定義は L3 (`fe6`)。`:dir()` を入れる単位 (rendering、L1) は定義を持たず、これを呼ぶ。

  `fe6` の plan に残るのは signature と、3 条件の確認 (§6 F7)。
- **Q-h** (`fe2`): `FormEventSink` の正確な signature (associated type か、error の型)。Q3-d / Q3-e の観測できる
  性質と、Q4-b の「method は 3 種類だけ」は固定。

### §7.4 Landing items (slice の着地の時に PM に渡す。「旧 → 新」)

どの項も、台帳に登録済みの行を閉じる / 直す形で書く (§7.1)。着地の時点で行がまだ無ければ、PM に登録の反映を
先に求める。

- **umbrella の承認の時** (R1.2 の J12 を、R1.3 の L7 で member の slot の全部に広げた): 台帳の Re-eval-date を、閉じる
  slice の着地の見込みと突き合わせて設定し直す。表の「案」の列のうち、PM 1824 / PM 1836 / PM 1842 で決着したものはそう書いた (R1.6、R1.7)。決着していないのは上の 3 行の案 (2027-01-15) だけで、
  承認の時に PM が設定する (R1.5、A5-2: R1.4 で member になった slot を表に足した)。

  | slot | 台帳の Re-eval (§8 M38) | 閉じる / 引き継ぐ slice | 案 |
  |---|---|---|---|
  | `#11-form-requestsubmit-reentrancy-guard` | 2026-12-31 | `fe4a` で閉じる | 2027-01-15 |
  | `#11-form-validation-snapshot-before-invalid-events` | 2026-12-31 | `fe3` で閉じる | 2027-01-15 |
  | `#11-form-owner-ecs-component` | 2026-12-31 | 本 umbrella では閉じない (`fe1` で本文を直す) | 2027-01-15 |
  | `#11-implicit-submission-default-button-and-field-count` | 2027-01-15 (PM 1746。R1.6: R1.5a が書いていた行の末尾の古い記載は台帳で整理済み) | `fe5` で閉じる | 変えない |
  | `#11-form-entry-hidden-charset`、`#11-formdata-constructor-formdata-event`、`#11-form-requestsubmit-submitter-entry`、`#11-button-type-auto-state` | 2027-01-15 | `fe0` から `fe2` で閉じる | 変えない |
  | `#11-form-disabled-submitter-entry` (R1.5) | 2026-12-31 (PM 1775) | `fe1` で閉じる (`fe0` と reconciliation の Slice 1 の後) | 2027-01-15 — PM 1824 で決着、台帳に反映済み (R1.7) |
  | `#11-form-entry-datalist-ancestor` (R1.5) | 2027-01-15 (PM 1813) | `fe1` で閉じる | 変えない |
  | `#11-select-single-entry-list` (R1.5) | 2027-01-15 (PM 1807) | 本 umbrella では閉じない (PM 1824 問2: select の作業の単位) | 受け手の記載 (「umbrella の Q1-h / fe1」→ select の作業の単位) は PM 1824 で、Re-eval 2027-01-31 と Trigger (select の単位の着手) は PM 1836 で決着。台帳に反映済み (R1.7) |
  | `#11-select-value-split-sot` (R1.6) | 2027-01-31 (PM 1836 (3)。その前は 2026-12-16、PM 1119) | 本 umbrella では閉じない (`fe1` で APPEND。受け手は select の作業の単位) | 変えない。Trigger は select の単位の着手 (PM 1836、台帳に反映済み) |
  | `#11-form-reset-reentrancy-lock` (R1.6) | 2027-01-15 (PM 1791) | `fe2r` で閉じる | 変えない |
  | `#11-form-entry-dirname` (R1.6) | 2027-01-15 (PM 1821) | `fe6` で閉じる (`fe1` の後ならいつでも)。受け側の記載は `fe6` (PM 1842 (4)) | 変えない |
  | `#11-form-urlencoded-crlf` (R1.7) | 2027-01-15 (PM 1832) | 本 umbrella では閉じない (`fe4b` で APPEND)。Trigger は `fe4b` の着地 | 2027-01-31 — PM 1842 (3) で決着 (pmo が直す) |
  | `#11-constraint-validation-candidate-coverage` (R1.5) | 2027-01-15 (PM 1787) | 本 umbrella では閉じない (`fe1` で APPEND) | 変えない |

  案の日付に、閉じる slice がまだ着地していなければ、PM がその時点で再評価する (R1.2 は「`fe5` の着地の見込み」のように
  日付でない案を書いていた)。
  同じ時に PM に知らせる (台帳の側の状態。memo は直さない): `#11-textarea-defaultvalue-textcontent-reconciliation` は
  台帳で open (Re-eval 2026-12-16、Owner L3 + DOM-Codex) のままだが、#948 `87e08848` が reconciler に子の text の追従を
  入れた (§1.6、§8 M39)。行を閉じるか、残り (VM の test `textarea_default_value_via_retained_mirror_0b` が名前と comment で
  この slot を引いたまま) を書いて残すかは PM。
  `#11-select-required-placeholder-validity` の Re-eval (R1.5 が「日付が順より先に切れる」と知らせた件) は PM 1824 で 2027-01-15 に
  決着した (台帳に反映済み。本 umbrella の member ではない)。
- **reconciliation の Slice 1** (R1.3 の L1。R1.4 で PM 1767 (B) を入れた。本 umbrella の slice ではないが `fe1` の前に
  着地する。持ち主は同じ L3)。**本 umbrella が Slice 1 に要る入力**を書く: その umbrella の memo
  (`docs/plans/2026-07-form-derived-state-reconciliation.md`) は本 memo の持ち物ではないので、ここでは直さない。Slice 1 の
  per-PR plan を書く時に、その plan の中で次を行う。
  その memo には R1.5 で PM 1767 (B) を引く pointer を 3 行置いた (`:168`、`:200`、`:230`。A3-2、Q1-g): 下の (1) (2) の行を
  Slice 1 の plan が書き換える時に、pointer を消して本文に入れる。下の行番号は pointer を足した後のもの。
  (1) §8 の test plan の「Slice 2: `submit.rs` entry list excludes a fieldset-disabled control」の行 (`:229`) を Slice 1 に
  直す (同じ memo の §4.1 の `collect_control_entry` の行 `:159` と §6 の Slice 1 の行 `:194` は Slice 1 と書いていて、
  食い違っている)。
  (2) **slice の切り方の変更 (PM 1767 (B))**: constraint validation の候補の判定の collapse を Slice 2 から Slice 1 に
  移す。直す行は §4.1 の `validation/mod.rs` の行 (`:158` の Migration の列「Slice 2 → collapse the manual OR onto the
  predicate」)、§6 の Slice 1 の行 (`:194` に足す) と Slice 2 の行 (`:195` から外す。Slice 2 に残るのは `radio.rs` と
  `init.rs`)。Slice 1 の red cell に次を入れる: init の時に disabled な fieldset の直下の `<input name=a required>` (空) について、
  fieldset の disabled を外した後、`form.requestSubmit()` は `invalid` を 1 回発火し `submit` も `formdata` も発火しない
  (送信されない)、`input.willValidate` は true、`input.matches(":disabled")` は false、`new FormData(form)` に entry が在る。
  逆向き (init の後で fieldset に disabled を付ける) は、`:disabled` に match し、候補でなく、entry が無い。同じ期待値を
  本 umbrella は `fe1-disabled-pseudo-entry-agree` と `fe3-fieldset-undisabled-candidate` として pin で持つ (§5.3)。
  Slice 1 の後に `is_constraint_validation_candidate` の中に残る欠け (submit button、datalist の祖先) は
  `#11-constraint-validation-candidate-coverage` のもので、Slice 1 は足さない。
  (3) 本 umbrella との辺 (Slice 1 → `fe1`) と、`fe1` が `collect_control_entry` を `collect_entry_list` に置き換える
  ことを §6 に書く。
  (4) その memo の code の行番号は古い (§4.1 の `submit.rs:353` は base では `:383`、`validation/mod.rs:29,43` は
  `:27` / `:41`。§8 M43、M44): Slice 1 の plan が base で引き直す。
  (5) (R1.5、A5-6) 述語の置き場と 1000 行: `elidex-form-core` `lib.rs` は 996 行で、述語をそこに置くと超える。Slice 1 の plan
  が、述語を `lib.rs` の外 (`is_fieldset_disabled` の在る `fieldset.rs`、117 行) に置くか、`lib.rs` の単独の prereq split を
  先に行うかを書く (CLAUDE.md「1000-line debt」)。`fe0` と `fe1` も同じ file に触れる (§5.1): split を行う PR は 1 つにし、
  最初に `lib.rs` に行を足す slice の plan が起こす。
  (6) (R1.5、A2-6) **shell の click の入口の窓**: shell の click の handler は kind を読む前に保存した `fcs.disabled` で gate
  する (`event_handlers.rs:131`)。Slice 1 の後、init の時に disabled だった fieldset の disabled を外すと、中の submit button は
  `:disabled` に match しないのに click で送信されない (§2 の「reconciliation の Slice 1 との交点」の行)。Slice 1 が新しく作る
  割れなので、Slice 1 の plan が扱いを書く: (i) shell のこの 1 つの読みを同じ PR で述語に替える、または (ii) 割れを名指し、
  `#11-shell-effective-disabled-predicate-adoption` (その umbrella の §4.1 が shell の読み手の受け手にしている slot) に facet と
  して APPEND する。どちらの場合も、click の activation の gate は `fe5` で `form_button_activation` の step 1 (述語) に替わる:
  (i) を選んだ場合、`fe5` はその読みごと分岐を消す。
  Slice 1 の着地が `fe0` より先なら、`#11-form-owner-ecs-component` の trigger (「L3 の form の program の次の slice」) は
  そこで発火する: 記録は Slice 1 の landing (下の `fe0` の項と同じ内容)。
- `fe0`: `#11-button-type-auto-state` を閉じる。`#11-invoker-commands` (PM 1754 で登録済み) に「`fe0` の後、
  form owner のある Auto の button は送信しない」を追記。
  **trigger の記録** (R1.2 の J23 を、R1.3 の L10 で `fe1` から移した): `#11-implicit-submission-default-button-and-field-count`
  と `#11-form-owner-ecs-component` は、どちらも trigger が `fe0` で発火する (前者: form-submission algorithm に触る PR —
  `fe0` は `build_form_submission` の中の submit button の判定を替える。後者: L3 の form の program の次の slice。
  reconciliation の Slice 1 が先に着地していれば、後者はそちらで発火済み)。`fe0` の landing で、発火したことと、閉じる /
  引き継ぐ slice (前者は `fe5` で閉じる、Owner は Layout → L3 (PM 1746)。後者は本 umbrella では閉じず、`fe1` で本文を
  直す) を記録する。Re-eval は上の承認の時の項で設定する。§6 F1 の分類が `submit.rs:173` を意味の読み手に数えなかった
  場合だけ、前者の記録は `fe1` に移る。
- `fe1`: `#11-form-entry-hidden-charset`、`#11-form-requestsubmit-submitter-entry` を閉じる。
  R1.4: `#11-form-entry-datalist-ancestor` (PM 1813。step 5.1 の最初の条件)、
  `#11-form-disabled-submitter-entry` (PM 1775。`build_form_submission` の末尾追加を削除し、submitter は step 5.1 を通る)
  を閉じる。この 2 つは code の comment に ID が在る (#1017: `submit.rs`、`submit_tests.rs`、VM の `form_data.rs`、
  `tests_form_submit.rs`。§7.1): 閉じる時に消す。
  **`#11-select-single-entry-list` は閉じない** (R1.5、PM 1824 問2。R1.4 はここで閉じるとしていた)。**APPEND** 同 slot:
  「`fe1` の後、single の select の entry を作るのは `collect_entry_list` の single の select の枝の 1 か所で、base の読み
  (`fcs.api_value()` の entry を 1 つ) の写しである。slot ID の comment はその枝に移った (`submit.rs` の既定の腕の comment は
  関数ごと消えた)。step 5.6 を 1 つの枝にする時に書き換えるのはここ」。`select/mod.rs` と `select/tests.rs` の comment は
  そのまま残る。
  **APPEND** `#11-constraint-validation-candidate-coverage`: 「`fe1` の後、`FormControlKind` の `is_submittable` は HTML §4.10.2 の
  submittable の判定 (button を含む) で、entry の構築の step 3 と候補の判定が読む。button の kind の除外は
  `is_constraint_validation_candidate` の中の明示の 1 行になった (この slot の ID の comment 付き。答えは変わっていない)。
  submit button を候補に戻す直しは、その 1 行を『submit button でない button』に狭めることで、送信の側に影響しない。
  datalist の祖先の事実は `elidex-form-core` の `has_datalist_ancestor` の 1 つで、候補の判定が同じ関数を読む」(R1.5、Q1-j。
  R1.4 の文は「entry の構築は `is_submittable` を読まない」だった)。
  `#11-form-owner-ecs-component` の本文: 読み手 (3) (台帳の本文が引く `submit.rs:334-338` の逆引き query。base では `:347-364`) を「`fe1` で削除。
  逆向きの列挙は `form_owned_controls` の 1 つ」に替え、読み手の一覧に `form_owned_controls` を足し、Q1-e の契約
  3 つと §1.6 の「仕様と違う既知の場合」4 つを facet として追記。
  **APPEND** `#11-input-image-state`: 「step 5.2 の位置は `collect_entry_list` の 1 か所 (slot ID 付きの comment)。
  分岐はここに足す」。
  **APPEND** `#11-input-file-shell-staging`: 「step 5.8.2 の受け口は `EntryValue::File`。`collect_entry_list` の
  step 5.8 の 1 か所に足す」。
  **APPEND** `#11-select-value-split-sot` (R1.5 で書き直し、R1.5a で書き直した): 「`fe1` の後、送信が select を読むのは
  `collect_entry_list` の select の所の 1 か所で、枝は base と同じく 2 つ (single は `fcs.api_value()`、multiple は
  `fcs.options[]` の `selected` と `disabled`、どちらも init の時の写し)。base の `submit.rs:412-415` の comment (『cached
  selectedness and disabledness can lag』) は multiple の枝に移った。出所を替える時、1 つの枝にする時、option の disabled を
  `is_option_disabled` で読む時はここ。list そのもの (option の挿入・削除) も init の時の写しで、同じ 1 か所が読む
  (§7.2 H6)。PM 1805 の facet は `fe1` では閉じていない (送信の経路の分も含めて、この slot の作業の単位が閉じる)」。
  selectedness setting algorithm の step 5.1.1 は `fe1` では入れていない: この slot の作業の単位が自分で入れる (下の
  「select の作業の単位」の項。R1.4 の文は「`fe1` が `init_select_options` に足した」だった)。
  form derived-state reconciliation の umbrella (§4.1 の `collect_control_entry` の行): 「`fe1` で `collect_control_entry` は
  `collect_entry_list` に置き換わった。step 5.1 の述語の読みは同じ」を追記 (R1.3、L1: 述語を作るのと読み手の切り替えは
  Slice 1 で済んでいる。trigger の記録は `fe0` に移した: L10)。
  D15 (textarea の wrapping transformation) は `fe1` では閉じない (R1.5、PM 1824 問1: `fe7`)。
  **`#11-form-entry-dirname` は閉じない** (R1.6。閉じるのは `fe6`)。base の ID の comment 2 つ (`submit.rs:187-189` の末尾追加の
  中、`:374-378` の `collect_control_entry` の doc comment) は、`fe1` が関数ごと消す所に在る: `fe1` は comment を
  `collect_entry_list` の step 5.11 の位置 (1 か所) に運ぶ。**APPEND** (行は台帳に在る、R1.7): 「`fe1` の後、欠けの位置は
  `collect_entry_list` の step 5.11 の 1 か所。submitter も同じ step を通る (末尾追加は消えた)」。
  **`#11-form-urlencoded-crlf` の ID の comment を運ぶ** (R1.7、PM 1842 (7)): CS の PR (#1021 `207d83d1`、着地済み) が
  `encode_form_urlencoded` の doc comment に置いた ID を、`fe1` が関数の入力の型を替える時に保つ (§5.1)。`fe1` が自分で同じ comment を書くことはしない。
  `html_form_proto.rs` の `form.length` の getter の comment (`:423-424`) に `#11-form-owner-ecs-component` の ID を書く
  (R1.6、§7.2 H8。slot ID の無い先送りの comment だった)。
  `#11-form-owner-ecs-component` には、R1.6 の分として「form owner を書く 2 つの所 (`from_element` の初期化、reconciler の
  `"form"` の腕) は `is_listed` を通る。listed でない kind は `form_owner` を持たない」も追記する。R1.7 の分 (G5):
  「listed だが `FormControlState` を持たない要素 (fieldset、object) は `form_owner` の書き手が無く、`form` 属性を持っていても
  祖先の form に解決される (`resolve_form_owner` は `FormControlState` の `form_owner` だけを読む)。`form.elements` から
  観測できる」を、この slot の facet として追記する (§1.6 の既知の差の 5 行目)。
- **select の作業の単位** (R1.5、PM 1824 問2。本 umbrella の slice ではない。持ち主は同じ L3。`#11-select-value-split-sot` の
  単位で、PM 1774 が本 umbrella と reconciliation の Slice 1 の後に置いた。plan はまだ無い)。**本 umbrella がその単位に渡す
  入力**を書く。その単位の plan を書く時に、次を範囲に入れる。
  (1) **step 5.6 を 1 つの枝にする** (D16、`#11-select-single-entry-list`。受け手は PM 1807 の「umbrella の Q1-h / fe1」から
  この単位に変わった)。書き換える場所は `collect_entry_list` の select の所の 1 か所 (`fe1` の後)。
  (2) **selectedness の書き手の全部を同じ単位で入れる**。1 つの枝は「single は高々 1 つ」を読み手で補わない (R1.4 の lens の
  結論: 不変条件は書き手の側に置く。§4)。書き手: `init_select_options` の selectedness setting algorithm の step 5.1.1 (base に
  無い。step 6 は在る)、select の reset algorithm (HTML §4.10.7 の step 2-3。`reset_form` → `reset_value` は option の
  selectedness を戻さない)、`size` / `multiple` の attribute change steps (同 step 1-4。reconciler の `"multiple"` の腕は
  `fcs.multiple` を替えるだけ)、`select_option` (`clear_all_selected` で不変条件を保っている)、display size の導出を 1 か所に
  (PM 1774 の facet)。**option の側の書き手** (R1.6。仕様は selectedness の書き手を option の側にも置く、HTML §4.10.10):
  option の attribute change steps (`selected` / `disabled` の変更)、option の insertion steps / removing steps / moving steps
  (option の nearest ancestor select を更新し、その select の selectedness setting algorithm を走らせる。解決の欠けは
  `#11-option-nearest-ancestor-select`)、`selected` の setter、`Option()` の step 6。select の側の `selectedIndex` と `value` の
  setter も書き手である。reset algorithm の step 1 (user validity を false に) は `#11-focus-change-user-validity` (§7.2 H5)。
  (3) **cell の入力** (R1.4 の `fe1` の cell と、R1.4 の Step 4.5 の指摘から。期待値は仕様のもの):
  single の `<select name=s><option value=a><option value=b selected>` → [(s,b)]。`size=4` で選択なし → entry なし。
  `<option value="" selected>` → [(s,"")] (「entry なし」と区別される)。`size=4` で選ばれた option が disabled だけ → entry
  なし。option の無い single の select → entry なし。同じ `size=2` で「選択なし」と「selected な `value=""`」の対 →
  `FormData.has("s")` が false / true (A5-7。台帳の行が挙げる補足例: 既定の size では display size 1 の既定の選択が区別を
  隠す)。`selected` 属性を 2 つ持つ single → [(s,b)] (最後の 1 つ。step 5.1.1)、同じ option で `multiple` → [(s,a), (s,b)]。
  `<select name=s><option value=a selected><option value=b>` で b を選び `form.reset()` して送信 → [(s,a)] (A2-1。base は
  (s,""))。option を 2 つ選んだ multiple の select から `multiple` を外して送信 → 最初の 1 つだけ (A3-3。attribute change
  steps の step 3)。single の select (display size 1) で、選ばれている option に `disabled` を付ける → その option は選ばれた
  ままで、他の option は選ばれず、entry は 0 個 (R1.7、G8 で期待値を直した。R1.6 は「最初の disabled でない option が選ばれ、
  entry はその値」と書いていた: 仕様と違う。selectedness setting algorithm (HTML §4.10.7) の step 5.1 は option が disabled か
  どうかに依らず、selectedness が true の option を lastSelectedOption に取る。step 6 が最初の disabled でない option を選ぶのは
  lastSelectedOption が null の時だけなので、何もしない。entry list の step 5.6 は disabled な option を飛ばすので、この
  select の entry は無い)。
  (4) **読み手への影響** (R1.4 の §6 F17): step 5.1.1 を入れると、`selected` 属性を 2 つ以上持つ single の select で
  `fcs.selected_index` / `fcs.value` / `fcs.options[].selected` が「最初」から「最後」に変わる。読み手の候補は描画の表示、
  shell の dropdown、a11y (`select_get_value` は属性を読むので別)。
  (5) **multiple の枝の option の disabled の読み** (R1.5a で `fe1` から移した。R1.5 は「`fe1` が既に済ませた分」と書いていた):
  `collect_entry_list` の multiple の枝 (1 つの枝にした後はその枝) が、init の時の写し `fcs.options[].disabled` でなく既存の
  述語 `is_option_disabled` (HTML §4.10.10 の option の disabled: 自分の `disabled` 属性と祖先の optgroup の `disabled`) を読む。
  `SelectOption` は option の entity を持つ (`elidex-form-core` `lib.rs:344`) ので、述語は list の各 option に当てられる。
  読みを替えるのは option の list の出所 (H6) を直すのと同じ単位で: list が古いまま述語に替えると、disabled な optgroup の
  中で selected だった option を init の後に select から外した場合に entry が残る (base は写しの disabled で落とす)。これで
  PM 1805 の facet のうち送信の経路の分が閉じる (R1.4 の Step 4.5 の A5-5 が指摘した閉じ方。facet の残り: `navigate_select` が
  古い `disabled` を読む、`init_select_options` の tag の判定が namespace を見ない)。cell の入力 (R1.5 の
  `fe1-select-optgroup-disabled-dynamic`): multiple の select で、init の後で optgroup に disabled を付ける / 外す → 付けた後は
  entry なし、外した後は entry あり (base は写しを読むので先に red)。加えて、disabled な optgroup の中で selected だった
  option を init の後に select から外す → entry なし (list の出所を直した後の仕様の答え)。
  **露出** (R1.5 の §3.1 から移した): multiple の select で、init の後に optgroup の disabled を付け外した時の entry が変わる
  (仕様どおりの向き)。
- `fe7` (R1.5): D15 (textarea の wrapping transformation) を閉じる。台帳に行は無い (PM 1767 (A): slot は作らない)。閉じる行も
  APPEND も無い。§6 F15 の (c) で `wrap` の状態を保存する形を選び `reconciler.rs` に触れた場合だけ、その腕が在ることを
  reconciliation の umbrella の持ち主 (同じ L3) の記録に残す。
- `fe2`: `#11-formdata-constructor-formdata-event` を閉じる。`#11-form-requestsubmit-reentrancy-guard` に
  「constructing の marker と、構築の再入が null を返すこと (ctor は InvalidStateError、requestSubmit は `formdata` を
  発火せずに戻る) は `fe2` で済。requestSubmit が step 2 どおり何も発火せずに戻るのと firing の marker は `fe4a`」を
  追記。`#11-vm-host-synthetic-dom-event-dispatch` に「VM が実装した sink を
  通して UA の event を dispatch する道は `fe2` が作った。A2c はそれを使う」を追記。
- `fe2r`: `#11-form-reset-reentrancy-lock` を閉じる (R1.6。PM 1791、PM 1836)。code の ID の comment
  (`html_form_proto.rs:585` の `native_form_reset` の doc comment) を消す。
  直す行が 1 つ (R1.2、J21): `#11-form-state-script-write-no-redraw` の site の一覧の「`form.reset()` の VM 経路」を
  「`fe2r` の後、VM host は `FormControlState` を書く関数を直接呼ばない。書き手は elidex-form の `reset_form` で、
  `form_reset_method` → `run_form_reset` から届く。版の合図が無いことは変わらない」に直す。
- `fe3`: `#11-form-validation-snapshot-before-invalid-events` を閉じる。`#11-form-owner-ecs-component` の PM 983
  の追記から `run_form_check_validity` を外す (`form.elements` は残る)。
  form derived-state reconciliation の umbrella への追記は無い (R1.4、PM 1767 (B): 候補の判定の collapse は Slice 1 で
  済んでいる。R1.2 の J2 は、`fe3` が先に着地した場合の追記をここに書いていた)。
  **APPEND** `#11-validation-ui`: 「`validationMessage` の getter (`validity_state.rs` の
  `native_get_validation_message`) は、custom error でない失敗に固定の文字列を返す stub。文言の出所はこの slot」
  (R1.2、J13)。
- `fe4a`: `#11-form-requestsubmit-reentrancy-guard` を閉じる。`#11-form-navigation` の本文に「script の入口
  (requestSubmit / `submit()`) では step 1 / 5.9 / 9 と §4.10.22.3 step 4 は済。shell の click の経路は `fe5` まで
  base のまま」を入れる (R1.2、J20: R1.1 はここで「A96 の義務は解消」と書いていた。解けるのは `fe5`)。本文の場所は
  `m4-12-platform-gap-roadmap.md:1482` (台帳 `project_open-defer-slots.md` の `#11-form-navigation` の pointer の行は `:1479` を指していて
  3 行ずれている。pointer の補正も同じ landing で求める)。
  N5 が未着地なら、sink の一時の口の slot (文案の file の項 7、ID の案
  `#11-form-submit-sandbox-flags-sink-read`) の登録を求める (R1.2、J5、§7.2 H16)。N5 が先に着地していれば求めない。
  Re-eval は登録の日から数えて PM が決める (R1.3、L4)。
  **APPEND** `#11-browsing-context-state-ecs-components` (文案の file の項 9。R1.3、L3): `is_fully_active` が答えない枝と、
  読んでいる事実 (§7.2 H17)。
- `fe4b`: (PM 1754: 文案の file の項 3 はこの着地の時に足す。項 3 の文は `fe4b` の時点の事実で書いてある)
  `#11-form-navigation` の本文を「requestSubmit / submit() は navigation に届く (shell の click の経路は `fe5` まで base の
  同期の経路。口が drain されない iframe の文書では届かない: `#11-browsing-context-model-window-open-postmessage`)。urlencoded の serialize は送信の algorithm の中 (elidex-form の driver、step 26 の枝) で行い、engine → shell の
  口は URL と form に依らない POST の body を運ぶ。form の task の本体は engine の navigate の入口を呼び、GET が same-document の
  fragment navigation に当たれば入口がその中で適用して、口に入らない (入口は `#11-script-fragment-navigation-synchronous-url` の
  program のもの)。step 12-17 (action、解析、scheme、enctype) も driver が plan の段の前に
  仕様の順で行い、解析の失敗は予約に触れない。文書の URL は driver が step 13 で sink の `document_url` から読む (読みの
  置き場の差し替えは `#11-document-base-url`)。shell の drain は thread-mode も app-mode も
  POST の resource を運び、tail は navigate するだけ。残り: step 6 の encoding の選択
  (`accept-charset`、文書の encoding、§4.10.22.5。PM 1746 で本文に足すと決まった)、multipart / text/plain の encoder
  (elidex-form の enctype の分岐に、urlencoded で代替している所が ID の comment 付きで在る。**multipart を入れる時は、VM host の
  既存の encoder (`vm/host/multipart.rs` の `encode`。Fetch の FormData の body が使う) を engine に依らない crate に移し、
  その 1 つを form の送信と VM の FormData の body が共有する。host/ に encoder を残さず、2 つ目を書かない** (R1.7、
  PM 1842 (5))。multipart が入る時は body が Blob の bytes の写しを持つので、量の上限の扱いを同じ時に書く)、target / noopener / navigable の選択 (別の navigable 宛ての
  intent が入る時、engine → shell の口を navigable ごとの枠にする)、scheme の表の http(s) 以外の行 (ftp、javascript、data、
  mailto。driver の scheme の腕に ID の comment 付きで、http(s) の行と同じ扱いが在る)、historyHandling、plan to
  navigate の step 1-2 (referrerPolicy)、navigate の formDataEntryList」に替える (R1.6 で書き直し、R1.7 で「action の解析の
  時点と base」を外した: 時点は `fe4b` で閉じ、base は下の `#11-document-base-url`。文案の file の
  項 3 は R1.5a の時点の文なので、着地の時にこの文に合わせる)。
  **APPEND** `#11-document-base-url`: 「form の送信 (`elidex_form::submit_form`) は、`fe4b` の後、文書の URL を sink の
  `document_url` (VM の `navigation.current_url` を返す一時の口) で step 13 に読む。step 14 (action の解析) はその URL を base に
  し、`<base>` を読まず、encoding は UTF-8 で、submitter の node document が form の文書と違っても同じ値を使う (base の
  `form_input.rs` の `resolve_nav_url(pipeline.url, action)` が移ったもの)。解析の位置と `document_url` の doc comment に
  この slot の ID が在る。**この slot が直った時の義務** (PM 1847): (i) step 14 の base を submitter の node document の
  `DocumentBaseUrl` (canonical な document base URL の読み) に、encoding を文書の character encoding に替え、解析の位置の ID の
  comment を除く。(ii) step 13 の文書の URL の読みは残る。この program の plan が文書の URL の home を決めた時に、driver の
  読みを home の読みに替え、`document_url` を `FormEventSink` から削る (home の答えが B1 なら、B1 の plan の §5 req 5 が
  その時に行う)」。
  **APPEND** `#11-browsing-context-model-window-open-postmessage`: 「`fe4b` の後、form の `requestSubmit` / `submit()` の
  navigation は `location.*` と同じ口 (`take_pending_navigation`) に載る。口を drain するのは top-level の pipeline の 2 か所
  (`content/drain_host.rs`、`app/drain_host/host.rs`) だけなので、iframe の文書の form の送信は予約と task まで進み、navigate
  しない。child の navigable の navigation を入れる時は、その drain が form の intent (POST の body を含む) も運ぶ」。
  **APPEND** `#11-form-urlencoded-crlf` (R1.6、PM 1836。R1.7、PM 1842): 「`fe4b` の後、urlencoded の serializer
  (`encode_form_urlencoded`) を呼ぶのは elidex-form の driver の step 26 の枝の 1 か所 (と、`fe5` まで shell の旧経路が呼ぶ
  同じ関数)。`fe4b` は呼ぶ場所を移しただけで、serializer の中身は変えていない。**この着地が slot の Trigger である**
  (PM 1842 (3))。slot の単位は、HTML §4.10.22.6 の step 2.1 / 2.3 の改行の正規化を入れ、form の側の serializer を
  URLSearchParams (`vm/host/url_search_params.rs` の `serialize_pairs`) と同じ URL §5.2 の実装に替える (PM 1842 (5))」。
- `fe5`: `#11-implicit-submission-default-button-and-field-count` を閉じる。`#11-form-owner-ecs-component` の
  読み手 (1) の一覧から、shell の `form_input.rs` の 2 つの読み手 (`handle_form_submit` と `handle_form_reset` の
  `find_form_ancestor`) を外す (R1.2、J24: R1.1 は前者だけを行番号で書いていた)。
  `#11-form-navigation` の本文に「shell の入口も driver (`elidex_form::submit_form` (NEW)) を通る。step 1 / 5.9 / 9 と
  step 4 は全部の入口で済 (A96 の義務は解消)」を入れる (R1.2、J20)。
  **IBP-sandbox の N5 の持ち主に知らせる** (R1.2、J20): C34 の後半と C35 の期待値が `fe5` で変わった
  (`fe5-click-detach-before-activation`、`fe5-click-detach-in-submit`。N5 が未着地なら、N5 の memo の cell を直す
  側は N5) ことと、shell の `handle_form_submit` の forms flag の読みが `fe5` で消えたこと (Q4-e の契約 (iii))。
  `#11-form-state-script-write-no-redraw` に「`fe5` の後、shell も `reset_form` を直接呼ばない (reset button の入口は
  `HostDriver::reset_form` → `run_form_reset`)」を追記 (R1.2、J21)。`#11-element-lifecycle-hooks` (P1) の facet (PM 1751 で今
  APPEND と決まったもの。§7.3 OQ-6) の「`fe5` が … にする予定」を着地の事実に直す: 「form の button の activation の
  判断は `form_button_activation`、implicit submission の判断は `implicit_submission`、shell の入口は 1 か所 (submit は
  `HostDriver::submit_form`、reset は `HostDriver::reset_form`)。P1 はその 1 か所を消して hook から同じ関数を呼ぶ」。
  `#11-shell-effective-disabled-predicate-adoption` に「click の activation の gate は `fe5` で述語に移った」を追記
  (述語がその時点で在る場合)。
- `fe6`: `#11-form-entry-dirname` を閉じる (R1.6、PM 1821。D4)。`fe1` が step 5.11 の位置に運んだ ID の comment を消す。
  `push_dir_attr` の `auto` の枝を同じ PR で定義の呼び出しに替えたことを記録する (PM 1837)。替えられなかった場合は、受け手の
  slot の ID と理由をここで PM に渡す (§7.3 Q-g)。`dependency-order.md` の X42 の契約 (6) に対する着地の事実 (定義を置いた
  crate) を architect に知らせる。

## §8. Measurements → 記録の file

測定 (M1 以降) は `docs/plans/2026-12-form-entry-list-umbrella-record.md` の §8 に**逐語で**移した (touch-time split、PM 1751)。本 memo の「§8」「M<n>」はその file を指す。

## §9. Citation table

すべて `.claude/tools/webref` で引いた (2026-12-12)。Web IDL §3.6 / §3.2.20 の 2 行と、「plan to navigate」以降の
行は R1 で足した。R1.2 で引いたもの: runnable、DOM §2.9 の祖先の step、disabled と barred、fully active の本文、
destroy a document の step 5 (引き直し)、plan to navigate の task の step (引き直し)。R1.3 で引いたもの: textarea の
value と wrapping transformation と children changed steps、`:disabled` と actually disabled。R1.4 (2026-12-13) で引いた
もの: selectedness setting algorithm、datalist の barred、§4.10.22.4 step 5.1 の条件の並び (引き直し)。R1.5 (2026-12-13) で
引いたもの: select の reset algorithm と attribute change steps、option の selectedness と dirtiness、textarea の `wrap` の
既定の状態と character width の既定値、button の barred の文。R1.6 (2026-12-13) で引いたもの: step 26 の 2 つの枝と POST resource、
§4.10.22.6 の step、listed と resettable、input の activation behavior と Submit Button / Reset Button / Button 状態、input の type の
変更の手順、option の側の selectedness の書き手、select の reset algorithm の step 1。R1.7 (2026-12-13) で引いたもの: §4.10.22.3 の
step 12-17 と表の行、§4.10.19.6 の action と enctype、encoding-parse と document base URL、navigate の step 15 / 16、
selectedness setting algorithm の step 5-6 (引き直し)、form-associated elements、§15.3.5、URL §5.2。R1.8 (2026-12-19) で
引いたもの: §4.10.22.3 の全 step の入力 (引き直し)、§4.10.19.6 の method と no-validate state、§7.4.4 の URL and history update
steps、DOM §4.5 の document の URL、cannot navigate と encoding-parse (引き直し)。R1.9 (2026-12-19) で引いたもの: navigate の
step 16 の return と step 21、navigate to a fragment、create navigation params by fetching、Fetch の location URL。R1.10 (2026-12-19) で
引いたもの: navigate の step 14 (historyHandling の auto)、navigate to a fragment の step 5 と 18 (ongoing navigation に触れる所)、
plan to navigate の task の step 2 と Mutate action URL (引き直し)、§4.10.22.3 の step 24-25。

| 引用 | webref の呼び出し | 結果 |
|---|---|---|
| HTML §4.10.22.4 Constructing the entry list | `heading html 4.10.22.4`、`body html constructing-the-form-data-set` | 見出しの anchor は `#constructing-form-data-set`。algorithm は step 1-9、step 5 は 5.1-5.11 |
| HTML §4.10.22.3 Form submission algorithm | `heading html 4.10.22.3`、`body html concept-form-submit` | step 1-26。「constructing entry list」「firing submission events」「planned navigation」の dfn もこの節 |
| XHR §4 Interface FormData | `heading xhr 4`、`body xhr dom-formdata`、`idl xhr FormData` | ctor は `constructor(optional HTMLFormElement form, optional HTMLElement? submitter = null)`、step 1.1-1.4 |
| HTML §4.10.3 The form element | `body html dom-form-requestsubmit`、`body html dom-form-submit` | requestSubmit は step 1-3。submit() は submitted from submit() = true。reset() は locked for reset の step 1-4 |
| HTML §4.10.6 The button element | `body html attr-button-type`、`body html dom-button-type`、`body html the-button-element` | missing / invalid value default は Auto。submit button の定義は 2 条件。type getter は step 1-5。activation behavior の step 3 は form owner を読む |
| HTML §4.10.22.2 Implicit submission | `body html implicit-submission` | default button、field that blocks implicit submission |
| HTML §4.10.21.2 Constraint validation | `body html statically-validate-the-constraints` | statically は step 1-7、interactively は step 1-4 |
| HTML §4.10.23 Resetting a form | `body html concept-form-reset` | reset は step 1-2。step 1: `reset` を bubbles・cancelable で発火。step 2: 結果が true なら form owner が form である resettable element それぞれの reset algorithm (R1.1 で step 1 を足した) |
| HTML §4.10.19.5 Enabling and disabling form controls: the disabled attribute | `body html concept-fe-disabled`、`body html attr-fe-disabled` | 2 条件。同じ節の「Constraint validation: If an element is disabled, it is barred from constraint validation」(R1.2)。barred の dfn は §4.10.21.1 Definitions (`dfn html barred` → `#barred-from-constraint-validation`)。候補でない field を飛ばすのは §4.10.21.2 の statically validate の step 3.1 |
| HTML §4.10.19.2 Submitting element directionality: the dirname attribute | `dfn html dirname`、`body html attr-fe-dirname` | — |
| HTML §4.10.11 The textarea element | `heading html 4.10.11`、`dfn html "textarea wrapping transformation"`、`dfn html "character width"`、`body html the-textarea-element` | 「The element's value is defined to be the element's API value with the textarea wrapping transformation applied」。transformation の step 1: wrap 属性が Hard 状態なら、各行が character width (`cols`、anchor `#attr-textarea-cols-value`) 文字以下になるよう implementation-defined な algorithm で LF を入れる。children changed steps: dirty value flag が false なら raw value を child text content にする。§4.10.22.4 の step 5.10 は「the value of the field element」を使う (R1.3)。R1.5: `wrap` は enumerated attribute で、missing value default と invalid value default はどちらも Soft。character width は「`cols` に rules for parsing non-negative integers を当てた結果が 0 より大きければその値、そうでなければ 20」。API value は `value` の IDL 属性、`textLength`、`maxlength` / `minlength` が使う。行は「文字列の始まり・終わり・LF」で区切る |
| HTML §4.16.3 Pseudo-classes の `:disabled`、§4.15 Disabled elements | `heading html 4.16.3`、`body html selector-disabled`、`dfn html "actually disabled"`、`body html concept-element-disabled` | 「The :disabled pseudo-class must match any element that is actually disabled」。actually disabled は「disabled な button / input / select / textarea」ほかで、form control の disabled は §4.10.19.5 の定義を引く (R1.3: `fe1-disabled-pseudo-entry-agree` の根拠) |
| HTML §3.2.6.4 The dir attribute | `body html the-directionality`、`body html auto-directionality-form-associated-elements` | LTR / RTL / Auto / Undefined。auto-directionality form-associated element は input の 10 状態と textarea。auto directionality の入力 (value、slot の assigned nodes、子孫の Text、祖先と `dir` と要素の種類) は architect の裁定 r1 が `body html auto-directionality` で読んだもの (R1.6、PM 1837。本 memo では引き直していない) |
| HTML §4.6.5 Following hyperlinks | `body html cannot-navigate` | 2 条件 (文書が fully active でない / a でなく connected でない) |
| HTML §4.10.22.5 Selecting a form submission encoding | `body html picking-an-encoding-for-the-form` | step 1-3 |
| HTML §4.10.22.6 Converting an entry list to a list of name-value pairs | `heading html 4.10.22.6`、`dfn html "convert to a list of name-value pairs"`、`body html convert-to-a-list-of-name-value-pairs` | step 1-3。step 2.1: name の「LF が続かない CR」と「CR が前に無い LF」を CRLF に。2.2: value が File なら name、そうでなければ value。2.3: value に同じ正規化 (R1.6) |
| HTML §4.10.22.3 の step 26 の枝 | `body html concept-form-submit`、`body html submit-body` | Mutate action URL: pairs に変換 → urlencoded serializer → 「Set parsed action's query component to query」→ plan to navigate。Submit as entity body: enctype ごとに body と mimeType を作り、「Plan to navigate to parsed action given a POST resource whose request body is body and request content-type is mimeType」。plan to navigate は optional な postResource を取り、task の中の navigate に documentResource として渡す (formDataEntryList は entry list)。どちらも submit の中で、task を queue する前 (R1.6) |
| HTML §7.4.1.2 Document state の POST resource | `dfn html "POST resource"` | anchor `#post-resource` (R1.6) |
| HTML §4.10.2 Categories の resettable elements | `body html category-reset` | input、output、select、textarea、form-associated custom elements (button は入らない。R1.6) |
| HTML §4.10.5 The input element の activation behavior と type の変更 | `heading html 4.10.5`、`body html the-input-element` | activation behavior の step 1: mutable でなく Checkbox / Radio でもなければ return。step 2: input activation behavior を走らせる。type の変更の手順の step 1: 前の状態が value mode で value が空でなく、新しい状態が default か default/on mode なら `value` 属性を value にする。input の reset algorithm は user validity・dirty value flag・dirty checkedness flag を false に戻し、value を `value` 属性にする (R1.6) |
| HTML §4.10.5.1.18 Submit Button state (type=submit)、§4.10.5.1.20 Reset Button state (type=reset)、§4.10.5.1.21 Button state (type=button) | `heading html 4.10.5.1.18` / `.20` / `.21`、各 `body` | Submit Button: 「The element's optional value is the value of the element's value attribute, if there is one; otherwise null」、input activation behavior の step 1-3 (form owner なし → return / fully active でない → return / submit)。barred の文は無い。Reset Button: input activation behavior の step 1-3 (3: reset)、「Constraint validation: The element is barred from constraint validation」。Button: 「The element has no input activation behavior」、同じ barred の文 (R1.6) |
| HTML §4.10.22.10 The SubmitEvent interface / §4.10.22.11 The FormDataEvent interface | `dfn html SubmitEvent`、`dfn html FormDataEvent` | — |
| HTML §4.10.2 Categories | `body html category-submit` | submittable は button、input、select、textarea、form-associated custom element |
| HTML §4.10.18.3 Association of controls and forms | `dfn html "form owner"` | — |
| HTML §7.1.5 Sandboxing | `dfn html "sandboxed forms browsing context flag"` | — |
| HTML §7.3.3 Fully active documents | `dfn html "fully active"`、`body html fully-active` | 「d が navigable の active document で、その navigable が top-level traversable か、container document が fully active」(R1.2 で本文を引いた)。navigable の active document でない文書 (browsing context の無い文書) は fully active でない |
| HTML §8.1.7.1 Definitions の runnable | `dfn html runnable`、`body html concept-task-runnable` | task は「document が null か fully active」の時に runnable。event loop (§8.1.7.3 Processing model、`body html event-loop-processing-model` の step 2) は runnable な task だけを選ぶ (R1.2) |
| HTML §8.1.4.4 Calling scripts | `dfn html "clean up after running script"` | — |
| HTML §4.13.8.3 Form-associated custom elements | `dfn html "entry construction algorithm"` | — |
| Web IDL §3.2.15 Interface types | `heading webidl 3.2.15` | — |
| Web IDL §3.6 Overload resolution algorithm | `heading webidl 3.6`、`dfn webidl "overload resolution algorithm"` | anchor `#js-overloads` |
| Web IDL §3.2.20 Nullable types — T? | `heading webidl 3.2.20` | anchor `#js-nullable-type` |
| DOM §2.10 Firing events / §1.1 Trees | `dfn dom "fire an event"`、`dfn dom "tree order"` | — |
| HTML §4.10.22.3 の plan to navigate | `body html concept-form-submit` | 「Each form element has a planned navigation, which is either null or a task」。step 1-5: step 3 が前の予約を task queue から外し、step 4 が DOM manipulation task source に element task を queue し (task の step 1 で予約を null に、step 2 で navigate)、step 5 が予約を置く |
| HTML §8.1.7.2 Queuing tasks | `dfn html "queue an element task"`、`body html queue-an-element-task` | element の relevant global object に global task を queue する |
| HTML §7.4.2.2 Beginning navigation | `dfn html navigate`、`body html navigate` | step 21「Set the ongoing navigation for navigable to navigationId」(前の ongoing navigation を abort する効果を持つ、と同じ step の注) |
| HTML §7.4.2.5 Aborting navigation | `dfn html "ongoing navigation"`、`body html ongoing-navigation` | navigable ごとの ongoing navigation の dfn |
| HTML §7.5.10 Destroying documents | `heading html 7.5.10`、`body html destroying-documents` | destroy a Document の step 5「Remove any tasks whose document is document from any task queue (without running those tasks)」 |
| DOM §2.9 Dispatching events | `heading dom 2.9`、`body dom concept-event-dispatch` | step 3 activationTarget、step 6.4-6.5 (isActivationEvent、target の activation behavior)、step 6.9.6.1 / 6.9.8.2 (祖先: activationTarget が null で parent / 新しい target が activation behavior を持てばそれにする。6.9.6.1 は bubbles が true の時だけ)、step 12.1 (canceled でなければ activation behavior を走らせる)、12.2 (legacy-canceled-activation behavior)。R1.2 で祖先の step を足した |
| HTML §4.10.6 の Constraint validation の文 | `body html the-button-element` | 「Constraint validation: If the element is not a submit button, the element is barred from constraint validation」(R1.5、Q1-j) |
| HTML §4.10.6 の activation behavior | `body html the-button-element` | step 1 disabled、step 2 fully active、step 3.1 submit button → submit、3.2 Reset Button → reset、3.3 Auto → return、step 4-5 commandfor / command、step 6 popover target |
| HTML §6.5.2 The CommandEvent interface | `dfn html CommandEvent`、`heading html 6.5.2` | — |
| HTML §4.10.10 The option element | `heading html 4.10.10`、`body html concept-option-disabled`、`body html the-option-element` | option の disabled: 自分の属性 / 祖先を逆の tree order でたどり optgroup の属性 (select・hr・datalist・option に当たれば false)。R1.5: 「The selected attribute ... represents the default selectedness」「The selectedness of an option element is a boolean state」「The dirtiness ... controls whether adding or removing the selected content attribute has any effect」(selectedness は派生値でなく状態: §4 の lens)。R1.6: option の側の書き手 — option HTML element の insertion steps / removing steps / moving steps (update an option's nearest ancestor select)、attribute change steps、`selected` の setter steps、legacy factory function `Option()` の step 6 (「If selected is true, then set option's selectedness to true」)。どれも本 umbrella は実装しない (§7.4 の select の単位の (2)) |
| HTML §4.10.7 The select element の selectedness setting algorithm | `heading html 4.10.7`、`dfn html "selectedness setting algorithm"`、`body html selectedness-setting-algorithm` | anchor `#selectedness-setting-algorithm`。step 1: multiple 属性があれば false を返す。step 5.1.1: selectedness が true の option を見た時、前に見た lastSelectedOption があればその selectedness を false にする (最後の 1 つが残る)。step 6: lastSelectedOption が null で display size が 1 なら、最初の disabled でない option を選ぶ (R1.4)。R1.5 (`body html the-select-element`): reset algorithm は step 1-4 (2: 各 option の selectedness を `selected` 属性の有無にし、dirtiness を false に。3: selectedness setting algorithm)。select の attribute change steps は step 1-5 (1: `size` なら reset a select's selectedness。2: `multiple` でないか、付け外しでなければ return。3: 外された時は、selectedness が true の最初の option 以外を false に。4: reset a select's selectedness)。どれも本 umbrella は実装しない: select の作業の単位への入力 (§7.4)。R1.7 (G8): step 5.1 は option の disabled を見ずに selectedness が true の option を lastSelectedOption に取り、step 5.2 が disabled でない最初の option を firstEnabledOption に取る。step 6 が firstEnabledOption を選ぶのは lastSelectedOption が null の時だけ |
| HTML §4.10.8 The datalist element | `heading html 4.10.8`、`body html the-datalist-element` | 「Constraint validation: If an element has a datalist element ancestor, it is barred from constraint validation」。entry list の側は §4.10.22.4 step 5.1 の最初の条件「field has a datalist element ancestor」で、同じ step の条件の並びは datalist の祖先 / disabled / button で submitter でない / 未 check の checkbox / 未 check の radio (`body html constructing-the-form-data-set`。R1.4) |
| HTML §4.10.21.3 The constraint validation API | `dfn html "check validity steps"`、`dfn html "report validity steps"`、各 `body` | check: 候補で満たさなければ `invalid` (cancelable、cancel は効果なし) を発火して false。report: `invalid` が cancel されなければ利用者に報告 |
| HTML §4.10.2 Categories の listed elements | `body html category-listed` | button、fieldset、input、object、output、select、textarea、form-associated custom elements |
| HTML §4.10.2 Categories の form-associated elements (R1.7) | `dfn html "form-associated element"`、`body html form-associated-element` | 「form-associated elements, which means they can have a form owner」。listed はその部分集合 (Q1-e の理由の文言) |
| HTML §4.10.22.3 step 12-17 (R1.7) | `body html form-submission-algorithm` | step 12 action、step 13 空なら form document の URL、step 14 encoding-parse (submitter の node document に対して)、step 15 失敗なら return、step 16 scheme、step 17 enctype。step 26 の表の行: http / https / ftp / javascript / data / mailto。表に無い scheme は「not defined by this specification … act in a manner analogous」 |
| HTML §4.10.19.6 Form submission attributes (R1.7) | `heading html 4.10.19.6`、`dfn html action`、`dfn html enctype`、`body html concept-fs-action`、`body html attr-fs-enctype` | action: 「the value of the element's formaction attribute, if the element is a submit button and has such an attribute, or the value of its form owner's action attribute, if it has one, or else the empty string」。enctype / formenctype は enumerated で 3 つの state。`enctype` の missing value default と invalid value default、`formenctype` の invalid value default は urlencoded。`formenctype` に missing value default は無い |
| HTML §2.4.2 Parsing URLs の encoding-parse a URL (R1.7) | `dfn html "encoding-parse a URL"`、`body html encoding-parsing-a-url` | step 2 encoding は Document の character encoding、step 4 baseURL は Document の base URL、step 5 URL parser |
| HTML §2.4.3 Document base URLs (R1.7) | `dfn html "document base URL"`、`body html document-base-url` | 最初の `<base href>` の frozen base URL / base URL override / fallback base URL。fallback base URL は (about:blank と about:srcdoc の場合を除き) document の URL |
| HTML §7.4.2.2 の navigate の step 15 / 16 (R1.7) | `body html navigate` | step 15「If the navigation must be a replace given url and navigable's active document, then set historyHandling to "replace"」。step 16「If all of the following are true: documentResource is null; response is null; url equals … excluding fragments; url's fragment is non-null」→ fragment への navigate。base の code の comment はこの条件を step 16 と引く (#1023 `c756ffa1` が step 15 から直した) |
| HTML §4.10.22.3 の全 step の入力 (R1.8) | `body html concept-form-submit` | script を走らせる step は 5.4 (interactively validate の `invalid`)、5.6 (`submit`)、7 (constructing the entry list の `formdata`)。step 3 が form document を束縛し、step 13 は「the URL of the form document」、step 14 は「relative to submitter's node document」。plan to navigate の task の step 2 は「using the form element's node document」(Q4-d の表) |
| HTML §4.10.19.6 の method と no-validate state (R1.8) | `body html concept-fs-method`、`body html concept-fs-novalidate` | method: submit button で `formmethod` 属性あり → その state / form の `method` の state。no-validate state: form に `novalidate` が在るか、submit button に `formnovalidate` が在れば true (Q4-d の表の step 5.4 と 10) |
| HTML §7.4.4 Non-fragment synchronous "navigations" の URL and history update steps (R1.8) | `heading html 7.4.4`、`dfn html "URL and history update steps"`、`body html url-and-history-update-steps` | step 9「Set the URL given document to newURL」(同期。`pushState` / `replaceState` の後、文書の URL はすぐ変わる: Q4-d の表の step 13) |
| HTML §7.4.2.2 の navigate の step 16 の return と step 21 (R1.9) | `heading html 7.4.2.2`、`body html navigate` | step 16 の枝「1. Navigate to a fragment given navigable, url, historyHandling, userInvolvement, sourceElement, navigationAPIState, and navigationId. 2. Return.」。step 21「Set the ongoing navigation for navigable to navigationId」(その注: 他の ongoing navigation を abort する効果を持つ)。fragment navigation は step 21 に届かない (Q4-c の 1) |
| HTML §7.4.2.3.3 Fragment navigations の navigate to a fragment (R1.9) | `heading html 7.4.2.3.3`、`dfn html "navigate to a fragment"`、`body html navigate-fragid` | step 13「Set navigable's active document's URL to url」、step 14「Set navigable's active session history entry to historyEntry」(同期。Q4-d の表の step 13、§5.1 の辺 (b)) |
| HTML §7.4.5 Populating a session history entry の create navigation params by fetching (R1.9) | `heading html 7.4.5`、`dfn html "create navigation params by fetching"`、`body html create-navigation-params-by-fetching` | step 21 (While true) の中の 14「Set locationURL to response's location URL given currentURL's fragment」、21「Set currentURL to locationURL」、22「Set entry's URL to currentURL」(redirect の後、entry の URL は redirect の先。§5.1 の辺 (a)) |
| Fetch の response の location URL (R1.9) | `body fetch concept-response-location-url` | step 4「If location is a URL whose fragment is null, then set location's fragment to requestFragment」(redirect は要求の fragment を引き継ぐ。§5.1 の辺 (a)) |
| HTML §7.4.2.2 の navigate の step 14 (R1.10) | `body html navigate` | step 14「If historyHandling is "auto": 1. If url equals navigable's active document's URL, and either userInvolvement is "browser UI" or initiatorOriginSnapshot is same origin with navigable's active document's origin, then set historyHandling to "replace". 2. Otherwise, set historyHandling to "push".」(`fe4b-form-get-fragment-navigation` の entry が push である根拠: url は文書の URL と fragment が違う) |
| HTML §7.4.2.3.3 の navigate to a fragment の step 5 と 18 (R1.10) | `body html navigate-fragid`、`body html finalize-a-same-document-navigation` | ongoing navigation を置くのは step 5.1 だけ (「If navigation's ongoing navigate event is not null, then set the ongoing navigation of navigable to navigationId」: Navigation API の navigate event が止めた枝)。step 6-18 は ongoing navigation に触れず、step 18 は finalize a same-document navigation を session history の同期の navigation の steps に足す (`fe4b-location-assign-then-form-fragment` の「`/y` の navigation を置き換えない」の根拠) |
| HTML §4.10.22.3 の plan to navigate の task の step 2 と Mutate action URL (R1.10、引き直し) | `body html plan-to-navigate`、`body html submit-mutate-action` | task の step 2「Navigate targetNavigable to url using the form element's node document, with … documentResource set to postResource, and formDataEntryList set to entry list」。plan to navigate の postResource の既定は null。Mutate action URL「Set parsed action's query component to query. Plan to navigate to parsed action.」(postResource なし: form の GET は documentResource が null で、fragment は残る。Q4-c の 1) |
| HTML §4.10.22.3 の step 24-25 (R1.10) | `body html concept-form-submit` | step 24「Let historyHandling be "auto"」、step 25「If form document equals targetNavigable's active document, and form document has not yet completely loaded, then set historyHandling to "replace"」(fragment の cell の fixture の「completely loaded の後」の根拠) |
| DOM §4.5 Interface Document の document の URL (R1.8) | `heading dom 4.5`、`dfn dom URL`、`body dom concept-document-url` | 「Unless stated otherwise, a document’s … URL is "about:blank"」(`fe4b-legacy-path-about-blank-absolute-action` の engine の URL の出所) |
| HTML §15.3.5 Bidirectional text (R1.7) | `heading html 15.3.5`、`body html bidi-rendering` | 「[dir]:dir(rtl), bdi:dir(rtl) { direction: rtl; }」(`fe6-dir-hint-same-definition` の `direction` の期待値の出所) |
| URL §5.2 application/x-www-form-urlencoded serializing (R1.7) | `heading url 5.2` | anchor `#urlencoded-serializing`。VM host の `serialize_pairs` が呼ぶ `url::form_urlencoded` の実装の節。#1021 `207d83d1` が `percent_encode` の doc comment に引いた節 |
| HTML §4.10.18.3 の reset the form owner | `dfn html "reset the form owner"`、`body html reset-the-form-owner` | step 1 parser inserted flag を下ろす、step 3 listed・`form` 属性あり・connected の時だけ id、step 4 祖先の form |
| HTML §4.10.18.1 A form control's value の user validity | `dfn html "user validity"`、`body html the-input-element`、`the-textarea-element`、`the-select-element` | 初期値 false。input / textarea の reset algorithm が false に戻す。select は reset algorithm の step 1 で false に戻し (R1.6)、*send select update notifications* の step 1 で true にする。input の commit の規則は §4.10.5.5 Common event behaviors (`body html common-input-element-events`) |
| HTML §4.10.3 の reset() と locked for reset | `dfn html "locked for reset"`、`body html dom-form-reset` | dfn は §4.10.3 The form element の `#locked-for-reset`。reset() は step 1 locked なら return、step 2 mark、step 3 form を reset、step 4 unmark (R1.1 で引き直した)。reset button の activation (上の §4.10.6 の行の step 3.2) は locked for reset を引かない |

## §10. 改訂の履歴 → 記録の file

改訂の履歴 (R0 → R1 → R1.1 → R1.2) は `docs/plans/2026-12-form-entry-list-umbrella-record.md` の §10 に**逐語で**移した (PM 1751)。R1.3、R1.4、R1.5、R1.5a、R1.6、R1.7、R1.8 の履歴も同じ file の §10 に在る。
