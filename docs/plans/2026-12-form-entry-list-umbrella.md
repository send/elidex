# Form の entry list の構築と form 送信経路の一本化 — program umbrella

Status: **umbrella、draft 1** (実装前、plan-review 前)。Owner: L3 DOM/form。Base: origin/main `c6050081`
(code の参照はすべてこの commit の file + symbol + 行)。書いた日: 2026-12-12。
出発点は L3 の brief (PM 1715 の 3 slot を読んだ結果、edge-dense と判定) と PM 1739 の決定。
本 memo は PR の切り方・依存・受け入れ条件・設計の骨格を決める。各 PR の plan は別 file に書き、それぞれ
`/elidex-plan-review` を通す (CLAUDE.md「Edge-dense work」)。本 memo の構造を変える改訂は full re-review。

## §0. Charter

### §0.1 直す欠陥

仕様の正は HTML §4.10.22.4 *Constructing the entry list* (9 step)、HTML §4.10.22.3 *Form submission
algorithm*、XHR §4 *Interface FormData* の constructor (§9 の citation table)。base での欠陥:

| # | 欠陥 | 仕様 | 今の code | slot |
|---|---|---|---|---|
| D1 | hidden の `_charset_` が encoding 名でなく保存値を送る | §4.10.22.4 step 5.9 | `submit.rs` の `collect_control_entry` の既定の腕 (`:408-428`) | `#11-form-entry-hidden-charset` |
| D2 | `new FormData(form)` が `formdata` を発火しない | 同 step 7、XHR §4 ctor step 1.2 | `form_data.rs:181` `native_form_data_constructor` | `#11-formdata-constructor-formdata-event` |
| D3 | `requestSubmit(submitter)` の entry list に submitter が入らない | §4.10.22.3 step 7 | `html_form_proto.rs:498` → `form_data.rs:263` → `collect_form_data(dom, form)` | `#11-form-requestsubmit-submitter-entry` |
| D4 | dirname の entry が無い | §4.10.22.4 step 5.11 | 実装なし (§8 M7) | 台帳に無い (PM 1739 で本 umbrella の範囲) |
| D5 | datalist 祖先を持つ field を除外しない | 同 step 5.1 | 実装なし (§8 M7) | 同上 |
| D6 | controls が tree order でない。`form` 属性で関連づいた control が末尾に来る。子孫で `form` 属性が自分の form を指す control は 2 回入る。子孫で別の form に属する control も入る | 同 step 3 | `submit.rs:306` `collect_form_data` (子孫の walk + `:329-340` の文字列の逆引き query) | `#11-form-owner-ecs-component` の facet (§1.6 の結論) |
| D7 | shell の送信経路で `formdata` が発火しない | §4.10.22.3 step 7 | `form_input.rs:129` `handle_form_submit` | 台帳に無い (同上) |
| D8 | submitter の entry が末尾に付く (shell 経路) | §4.10.22.4 step 5 (tree order の中で「button は submitter の時だけ」) | `submit.rs:156-176` `build_form_submission` | D3 と同根 |
| D9 | `FormData` ctor が submitter 引数を無視し、null や form でない object を空の list として受ける | XHR §4 ctor step 1.1、Web IDL §3.2.15 *Interface types* | `form_data.rs:181-213` (comment が「VM-defined deviations」と書く) | D2 / D3 の slot の隣 (本 umbrella の `fe1`) |
| D10 | 再入の flag が 2 つとも無い | §4.10.22.3 step 2、step 5.1-5.2、§4.10.22.4 step 1-2、8 | 該当 state なし | `#11-form-requestsubmit-reentrancy-guard` |
| D11 | `form.submit()` が何もしない | §4.10.22.3 (submitted from submit() = true) | `html_form_proto.rs:462` `native_form_submit` | `#11-form-navigation` の一部 |
| D12 | 送信経路が 2 本あり、validation・submit event の submitter・formdata・sandbox・navigation がそれぞれ片方にしか無い | §4.10.22.3 は 1 つの algorithm | §1.4 の表 | 一部は各 slot、残りは台帳に無い |
| D13 | button の type の Auto 状態を常に submit button と分類する | HTML §4.10.6 *The button element* | `elidex-form-core` `lib.rs:250` `from_tag_and_type_attr`、`html_button_proto.rs:281` | `#11-button-type-auto-state` (PM 1725) |

D6 の「2 回入る」「別の form の control も入る」は code を読んだ結果で、実行して確かめていない (cargo は走らせて
いない)。`fe1` の最初の red cell がこれを確かめる (§5.3)。

### §0.2 なぜ program か

交わる軸が 5 つある (§2)。CLAUDE.md「Edge-dense work」の ≥3 に当たるので、umbrella + per-PR plan に分け、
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
  `(dom, form, submitter, encoding) -> Vec<FormDataEntry>`) に置く。`fe1` ではこれが公開の入口で、`fe2` で
  `construct_entry_list` が唯一の公開の入口になり、純関数は crate 内に閉じる。どの PR の後も公開の入口は 1 つ。
  **[原則: One issue, one way]**
- **決定 Q1-c**: 4 つの呼び出しの収束。 **[原則: One issue, one way / 後方互換性は維持しない]**

  | 今の呼び出し | 収束後 |
  |---|---|
  | `collect_form_data(dom, form)` (`submit.rs:306`、公開) | 削除。子孫の walk (`walk_form_descendants`、`collect_form_entities`) も削除 |
  | `build_form_submission` の末尾追加 (`submit.rs:156-176`) | 削除。関数は step 10-13 (method / dialog / action の解決) だけを残し、entry list は引数で受ける。`fe4` で driver (§1.4) の tail になる |
  | `requestSubmit` → `build_form_data_from_form` (`form_data.rs:263`) | `fe1`: submitter を渡す。`fe2`: `construct_entry_list`。`fe4`: driver 経由 |
  | `FormData` ctor → `populate_form_data_from_form` (`form_data.rs:227`) | `fe1`: submitter を検査して渡す。`fe2`: `construct_entry_list` を直接呼ぶ (XHR §4 ctor step 1.2) |

- **決定 Q1-d**: entry の値は `EntryValue` (NEW: `String(String)` / `File { name, type, bytes }`)。step 5.8.1 の
  「空の File」を文字列の空値で代用するのをやめる。選ばれた file の list は未実装 (`#11-input-file-shell-staging`)
  なので、今は常に step 5.8.1 の枝に入る。step 5.8.2 はその slot が同じ 1 か所に足す。 **[仕様: step 5.8]**
  **[原則: Ideal over pragmatic]**
- **決定 Q1-e**: step 3 の「form owner が form である submittable element を tree order で」は、elidex-form の
  `form_owned_controls` (NEW: `(dom, form) -> Vec<Entity>`) が唯一の列挙になる。中身は「form の root の子孫を
  tree order で歩き、`resolve_form_owner` (`radio.rs:15`) が form を返す control を残す」。reset
  (`reset_form`、`submit.rs:459`) も同じ列挙に替える (HTML §4.10.23 *Resetting a form* の reset step 2 は
  「form owner が form である resettable element」)。`fe3` の validation と `fe5` の default button も同じ列挙を
  読む。form owner の**前向きの解決** (control → form) は `#11-form-owner-ecs-component` のまま (§1.6)。
  **[仕様: step 3]** **[原則: One issue, one way]**
- **決定 Q1-f**: `encoding` 引数は `&'static encoding_rs::Encoding` (workspace の既存の依存、§8 M9)。ctor は
  UTF-8 (仕様の既定値)。送信経路も UTF-8 を渡す: tail の serializer が UTF-8 しか出さない間、`_charset_` の値と
  実際の byte 列を一致させるためである (§2 CONTENT × PATH)。§4.10.22.5 *Selecting a form submission encoding*
  (`accept-charset`、文書の encoding) は tail の serializer と同時にしか入れられないので
  `#11-form-navigation` に残す (§7.2 H3)。 **[仕様: step 5.9 は「encoding の名前」]** **[原則: 設計優先]**
- **決定 Q1-g**: step 5.1 の「disabled」は `fcs.disabled || is_fieldset_disabled(entity, dom)` で読む
  (`is_constraint_validation_candidate` (`validation/mod.rs:21`) と同じ組)。`propagate_fieldset_disabled` は
  init の時だけ走る push (`init.rs:56`) なので、それだけでは後から disabled にした fieldset を見落とす。
  **[仕様: HTML §4.10.19.5 の disabled の定義]**
- **決定 Q1-h**: step 5.6 (select) は single / multiple を分けず、同じ 1 つの枝で「selectedness が true で
  disabled でない option ごとに 1 entry」。今の single は `fcs.value` を送るので、option の無い select が空の
  entry を作る (code を読んだ結果)。selectedness の出所 (`fcs.options[].selected`) は
  `#11-select-value-split-sot` のまま (§7.2 H6)。 **[仕様: step 5.6]**

### §1.2 Q2 — 再入 flag は form の entity 上の marker component

- **決定 Q2-a**: 「constructing entry list」と「firing submission events」(どちらも HTML §4.10.22.3 の dfn) は、
  form の entity 上の marker component `ConstructingEntryList` (NEW) / `FiringSubmissionEvents` (NEW) にする。
  定義は elidex-form。値は per-entity の真偽で `Send + Sync`、VM の `ObjectId` を持たない。したがって
  Side-store→component 判定ルールの本則に当たり、例外 (a) (per-VM identity handle) にも (b) (cross-cutting な
  資源) にも当たらない。VM の HostData の表にはしない。 **[原則: Side-store→component 判定ルール / ECS-native
  first]**
- **決定 Q2-b**: 書くのは elidex-form の 2 つの関数 (`construct_entry_list` と §1.4 の `submit_form` (NEW)) だけ
  (single writer)。読むのも同じ 2 つと、ctor の InvalidStateError の判定 (`construct_entry_list` の戻り値
  `None`)。 **[原則: Concurrency by ownership and phases]**
- **決定 Q2-c**: flag を立てた関数は、sink が error を返した時も含めて、すべての出口で下ろしてから戻る
  (§2 FLAG × EVENT)。listener の例外は dispatch の中で report されて戻らない (今の
  `dispatch_script_event` の契約)。戻るのは infrastructure の `VmError` だけで、それが flag を立てたまま抜けると
  その form は二度と送信できなくなる。 **[仕様: step 8、§4.10.22.3 step 5.4.1 / 5.7]**
- **決定 Q2-d**: marker は clone-policy の component 集合に入れない (`clone.rs` の冒頭の説明のとおり、cloner は
  その集合だけを写す)。listener の中で clone した form は flag なしで生まれる。despawn は component を自動で
  片づける。 **[原則: ECS-native first]**

### §1.3 Q3 — step 7 で script が走ることの扱い

- **決定 Q3-a (相の分け方)**: `construct_entry_list` は 3 相。(1) step 1-2: flag を読んで立てる。(2) step 3-5:
  `collect_entry_list` (DOM を読むだけ)。(3) step 6-7 と 9: sink の 1 つの method `fire_formdata` (NEW)。step 8
  (flag を下ろす) は (3) が戻った後に関数が行う。step 8 と 9 の間に script は走らないので、順序の入れ替えは
  観測できない。 **[仕様: step 1-9]**
- **決定 Q3-b (発火の層)**: 「いつ発火するか」(順序) は elidex-form、「どう発火するか」(FormData object を作り、
  FormDataEvent を dispatch し、list を読み戻す) は engine 側の sink の実装。seam は `FormEventSink` (NEW) trait
  で、`FocusEventSink` (`elidex-dom-api` `focus/update_steps.rs:70`) と同じ形: engine-independent な正準の
  steps + 注入された dispatcher 1 つ。observer registry ではない。 **[原則: Layering mandate (host は marshalling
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
    に変換して tail に渡す。
  **[仕様: step 6、9、XHR §4 ctor step 1.4]** **[原則: Side-store→component 判定ルールの対象外であることの確認 —
  `form_data_states` (`vm/mod.rs:2142`) の key は `ObjectId` で entity を参照しない]**
- **決定 Q3-f (書き込みの経路)**: 構築が ECS に書くのは marker 2 つだけで、属性でも tree でもないので
  MutationRecord を生まない。「溜めて後で当てる書き込み」は無い。dialog を閉じる枝 (§1.4) は既存の
  `close_the_dialog` (`elidex-dom-api` `dialog.rs:51`) を通り、`open` 属性の削除はその chokepoint から
  MutationObserver に渡る。 **[原則: ScriptSession as the sole Script↔ECS boundary]**

### §1.4 Q4 — 送信経路は 1 本にする: elidex-form の driver + VM の sink + navigation intent

base での 2 本の差 (brief §1 (c) を code で確かめ直した。sandbox の行は §8 M4):

| | shell `handle_form_submit` (`form_input.rs:129`) | VM `native_form_request_submit` (`html_form_proto.rs:498`) |
|---|---|---|
| 入口 | submit button の click (`event_handlers.rs:150`)、Enter (`:573`) | script |
| form の決め方 | `find_form_ancestor` (祖先だけ。`form` 属性を見ない) | receiver |
| submitter の検査 | なし (Enter では text control を submitter として渡す) | `is_submit_button` / `is_form_owner` |
| cannot navigate (step 1、5.9、9) | なし | なし |
| constructing の flag (step 2) | なし | なし |
| sandbox の forms flag (step 4) | **あり** (`:132`、form を探す前) | **なし** (§8 M4: `forms_allowed` を呼ぶ production の読み手は shell のこの 1 か所) |
| firing の flag (step 5.1-5.2) | なし | なし |
| interactive validation (step 5.4) | なし | あり (`run_form_check_validity`、`:612`) |
| submit event (step 5.6) | `DispatchEvent::new("submit")` (`:140`)。SubmitEvent でなく submitter も無い | `dispatch_submit_event` (SubmitEvent、submitter あり) |
| entry list (step 7) | `build_form_submission` (submitter は末尾) | `collect_form_data` (submitter なし) |
| formdata event | **発火しない** | `dispatch_formdata_event` |
| method=dialog (step 11) | あり (`close_the_dialog` + `close` を自分で dispatch) | なし |
| navigation (step 12-26) | あり (`navigate_submission`、同期) | なし (`#11-form-navigation`) |
| `form.submit()` | — | 何もしない (`:462`) |

- **決定 Q4-a**: 1 本にする。同じ algorithm の 2 つの実装のずれであり、D7 (PM 1739 で範囲内) を shell 側だけで
  直すと event object を作る経路が 2 本になる (Q3-c)。 **[仕様: §4.10.22.3 は 1 つ]** **[原則: One issue, one way]**
- **決定 Q4-b (どう 1 本にするか)**: elidex-form に driver `submit_form` (NEW:
  `(sink, form, submitter, SubmitOptions)`、`SubmitOptions` (NEW) は submitted-from-submit() と
  userInvolvement) を置き、step 1-11 と「plan to navigate」までを持たせる。script を走らせる 3 か所
  (`invalid`、`submit`、`formdata`) と dialog を閉じる枝と navigation の予約は `FormEventSink` の method。
  入口はすべて driver を呼ぶ:

  | 入口 | 呼び方 |
  |---|---|
  | `form.requestSubmit(submitter?)` | host は引数の検査 (TypeError / NotFoundError、HTML §4.10.3 の method step 1) と marshalling だけ。その後 driver |
  | `form.submit()` | driver (submitted-from-submit() = true) |
  | submit button の activation (shell) | engine の入口 `HostDriver::submit_form` (NEW) を bracket (`with_bound`) の中で呼ぶ。`deliver_history_step_events` と同じ「shell が決めて engine が発火する」形 |
  | implicit submission (Enter、shell) | HTML §4.10.22.2 に従い、default button があれば `click` をその button に発火 (activation が上の行に入る)、submit button が無ければ form 自身から driver |
  | `new FormData(form, submitter?)` | driver を通らない。`construct_entry_list` を直接呼ぶ (XHR §4) |

  **[原則: Layering mandate / ScriptSession as the sole Script↔ECS boundary]** **[先例: `FocusEventSink`、
  `deliver_history_step_events`]**
- **決定 Q4-c (navigation)**: driver の出口は intent。`FormSubmission::Navigate` (既存の型、`submit.rs:17`) を
  sink の `plan_navigation` (NEW) に渡し、VM が保留し、shell が turn の後に drain して既存の tail
  (`navigate_submission`、`form_input.rs:186`) を走らせる。engine は自分で navigate できないという既存の契約
  (`elidex-script-session` `navigation.rs` の冒頭) と、仕様の「plan to navigate = element task を queue する」の
  両方に合う。drain の口を `NavigationRequest` の拡張にするか別の口にするかは `fe4` の plan が決める (§7.3 Q-e)。
  この結果、`requestSubmit` と `submit()` も navigation に届く。 **[仕様: plan to navigate]** **[原則: One issue,
  one way — 入口ごとに tail を止める分岐を作らない]**
- **決定 Q4-d (tail は動かすだけで変えない)**: step 12-26 の中身 (action の解決、urlencoded の serializer、POST
  の body) は今の shell の実装をそのまま tail にする。multipart / text/plain、target / noopener、scheme の表、
  historyHandling、planned navigation の厳密な task の扱い、encoding の選択 (step 6) は `#11-form-navigation` に
  残す (§1.6)。 **[原則: Edge-dense work — 軸を増やさない]**
- **決定 Q4-e (sandbox、step 4)**: driver の中の 1 か所で読む。flag の出所は base では engine の
  `forms_allowed` (VM の HostData)。IBP-sandbox の N5 (`docs/plans/2026-09-ibp-sandbox-input.md:69-70`) が
  「form の文書の flag (F10r)」に替える予定で、base では未実装 (§8 M5)。どちらが先に着地しても読む場所は driver の
  1 か所になるように調整する (§7.3 OQ-3)。shell の `:132` の読みは `fe5` で消える。 **[仕様: step 3-4]**
  **[原則: Security by structure — 入口ごとの読み忘れを構造で無くす]**
- **決定 Q4-f (validation の置き場所)**: step 5.4 の interactive validation は driver が呼ぶので、
  `run_form_check_validity` (VM host にある algorithm) を elidex-form の
  `statically_validate_constraints` (NEW) / `interactively_validate_constraints` (NEW) に移し、`invalid` の発火は
  sink の method にする。`checkValidity` / `reportValidity` も同じ関数を呼ぶ。仕様どおりに書くと、失敗する
  control を先に全部集めてから発火する形になり、`#11-form-validation-snapshot-before-invalid-events` が閉じる。
  controls は `form_owned_controls` を読む (PM 983 の追記の読み手が 1 つ消える)。「利用者への報告」(interactive の
  step 3) は shell の UI で、`#11-validation-ui` のまま。 **[仕様: HTML §4.10.21.2]** **[原則: Layering mandate
  (form validation は host に置かない) / One issue, one way]**

### §1.5 PR-0 — `#11-button-type-auto-state` は本 umbrella に取り込み、最初の slice (`fe0`) にする

- **決定 P0-a**: 取り込む。理由は 3 つ。
  1. submit button の判定 (`is_submit_button`、`submit.rs:279`) を、後続の 3 つの slice が読む:
     `fe1` (ctor と requestSubmit の TypeError、`submit_button_attr` の gate)、`fe4` (driver の step 10-19 の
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
  これを通る。`kind == FormControlKind::SubmitButton` を直接読んでよいのは、見た目・大きさ・a11y の role の
  ように「button の形か」を問う読み手だけ。`FormControlKind` に Auto の variant を足すか、今の variant の上に
  述語を重ねるかは `fe0` の plan が決める。 **[仕様: §4.10.6 の submit button の定義と type getter の step 1-5]**
  **[原則: ECS-native first (derived relation は query で導く)]** **[測定: M6 — `SubmitButton` の production の
  出現は 11 file に 23]**
- `command` / `commandfor` の機能そのもの (invoker commands) は実装が無い (§8 M6)。`fe0` が読むのは属性の
  有無だけで、機能は範囲外。

### §1.6 隣の slot: member か接点か

| slot | 扱い | 理由 |
|---|---|---|
| `#11-form-entry-hidden-charset` | **member** (`fe1` で閉じる) | PM 1739 |
| `#11-form-requestsubmit-submitter-entry` | **member** (`fe1` で閉じる) | PM 1739 |
| `#11-formdata-constructor-formdata-event` | **member** (`fe2` で閉じる) | PM 1739 |
| `#11-button-type-auto-state` | **member** (`fe0` で閉じる) | §1.5 |
| `#11-form-requestsubmit-reentrancy-guard` | **member** (`fe2` で constructing の半分、`fe4` で firing の半分。`fe4` で閉じる) | 2 つの flag は Q2 の決定そのもの。別にすると同じ component を 2 つの plan が定義する |
| `#11-form-validation-snapshot-before-invalid-events` | **member** (`fe3` で閉じる)。PM 1739 の列挙に無い slot なので §7.3 OQ-2 で確認を求める | Q4-f: driver が validation を呼ぶには algorithm が elidex-form に要る。移す時に仕様どおりに書けば閉じる |
| `#11-implicit-submission-default-button-and-field-count` (Owner: Layout) | **member** (`fe5` で閉じる)。同じく §7.3 OQ-2 | slot の trigger (「`handle_form_submit` か form-submission algorithm に触る PR」) が `fe5` で発火する。Enter が driver に渡す submitter を決めないと `fe5` は書けない (今は text control を submitter として渡しており、SubmitEvent.submitter に出てしまう) |
| `#11-form-navigation` | **一部 member、残りは接点** | member: `requestSubmit` / `submit()` が tail に届くこと (Q4-c)、step 1 / 5.9 / 9 の cannot navigate、`submit()` の step 4 (IBP-sandbox memo が A96 としてこの slot に付けた義務)。`fe4` で入る。接点 (slot に残る): multipart / text/plain の encoder、step 6 の encoding の選択、target / noopener / navigable の選択 (step 18-23)、scheme の表 (step 26 の http(s) 以外)、historyHandling、planned navigation の task の厳密な扱い。slot の本文の書き換えは §7.4 |
| `#11-form-owner-ecs-component` | **接点**。step 3 の tree order は**この slot の facet** | 下の「step 3 の結論」 |
| `#11-input-image-state` | **接点** | step 5.2 (image button の座標の entry) と step 11.4 は、Image Button の kind (`#11-input-type-keyword-state-mapping`: 今は `image` が TextInput に落ちる) と selected coordinate (描画と pointer の位置) が前提。entry list の軸ではなく input の状態の program。`fe1` は step 5.2 の位置に slot ID 付きの comment を置き、分岐は足さない。今の誤り (`type=image` が text として entry を作る) はその 2 slot が受ける |
| `#11-input-file-shell-staging` | **接点** | 選ばれた file の list が無い。`fe1` の `EntryValue::File` が step 5.8.2 の受け口になる (Q1-d) |
| `#11-element-internals` | **接点** | step 5.3 (form-associated custom element) は `ElementInternals` が無いので到達しない (§8 M7)。`collect_entry_list` の step 5.3 の位置に slot ID を書く |
| `#11-select-value-split-sot` | **接点** | step 5.6 の selectedness の出所 (Q1-h) |
| `#11-validation-ui` | **接点** | interactive validation の step 3 (利用者への報告)。`fe3` は「未処理の invalid control の list」を戻り値で渡すところまで |
| `#11-input-files-idl-applicability` | **触れない** | files の IDL getter の適用条件。entry list は読まない (brief §4 の確認どおり) |

**step 3 の tree order と `#11-form-owner-ecs-component` の関係 (PM 1739 の問い) — 結論: facet である。**
台帳の本文 (`project_open-defer-slots.md:1071`) は、form owner を持つ ECS の state が無く 3 つの resolver が
読むたびに計算し直すことを欠陥とし、その (3) を「`submit.rs:334-338` の文字列の逆引き query
(`fcs.form_owner == form id`)」と名指している。base ではこの query は `submit.rs:329-340` にあり、D6 の「末尾に
来る」「2 回入る」「別の form の control が入る」はすべて、子孫の walk とこの query を足し合わせる構造から出る。
つまり D6 の根は slot の読み手 (3) そのもの。

本 umbrella の扱い: **列挙と順序は本 umbrella が持ち、前向きの解決は slot に残す**。`fe1` は読み手 (3) を削除し、
`form_owned_controls` を resolver (2) (`resolve_form_owner`) の上に置く。これで resolver は 3 つから 2 つに減り、
新しい resolver は増えない。slot が form-owner component を入れる時は `form_owned_controls` の中身を component
の query に替えるだけで、`fe1` の cell (観測できる順序と所属) は変わらない。resolver (2) の既知の欠陥
(`find_form_by_id` が World 全体から ECS の順で最初の一致を返す、同じ tree に限らない、form でない要素の id を
考えない) は slot のまま。ただし `from_textarea_element` / `from_select_element`
(`elidex-form-core` `lib.rs:940-975`) が `form` 属性を `fcs.form_owner` に写していない 1 点は、`fe1` の cell
(form の外の select / textarea) が直接踏むので `fe1` で直す (input / button と同じ 1 行の初期化)。
component を先に入れる案との比較と PM への問いは §7.3 OQ-1。

## §2. Coupled invariants (edge-matrix)

軸は 5 つ。

- **CONTENT** — entry list の中身 (§4.10.22.4 step 3-5): 列挙と順序、除外の条件、kind ごとの値、charset、
  dirname、submitter の位置。
- **FLAG** — 2 つの marker (constructing entry list / firing submission events) の立て下ろし。
- **EVENT** — algorithm の途中で script が走ること (`invalid` / `submit` / `formdata`)、FormData の identity、
  step 9 の clone。
- **PATH** — 入口 (requestSubmit / submit() / ctor / click / Enter) と、driver・sink・tail の層。
- **PRED** — 読む時に導く 2 つの関係: submit button の述語 (§1.5) と form owner の列挙 (Q1-e)。

各軸が単独で守ること:

| 軸 | invariant |
|---|---|
| CONTENT | `collect_entry_list` は DOM を読むだけで、同じ DOM の状態に対して同じ list を返す。step 5 の各枝は仕様の順 (5.1 → 5.11) に 1 回ずつ判定する |
| FLAG | flag を立てた関数の呼び出しが戻った時、その flag は必ず下りている。書き手は elidex-form の 2 関数だけ |
| EVENT | UA が発火する `submit` / `formdata` / `invalid` の event object は VM の 1 つの経路で作る。`event.formData` は 1 構築に 1 object |
| PATH | 送信の algorithm の順序を持つ関数は `submit_form` だけ。host と shell は入口の検査と marshalling だけ |
| PRED | 「submit button か」「この form の control か」は保存せず、定義 1 つから導く |

交点 (10 組すべて)。cell の名前は §5.3。

| 交点 | 何が同時に成り立つ必要があるか (機構) | 守る slice / cell |
|---|---|---|
| CONTENT × FLAG | 再入した構築は step 1 で DOM を読む前に null を返す。途中まで作った list は存在しない。flag は form ごとなので、別の form の構築は妨げない | `fe2`: `fe2-ctor-reentrant-invalidstate`、`fe2-ctor-other-form-ok` |
| CONTENT × EVENT | list は step 5 で作り終える。listener の DOM の変更は入らず、`event.formData` への変更だけが step 9 の clone で入る。`EntryValue` ↔ VM の値の変換は往復で値を保ち、File は object を保つ | `fe2`: `fe2-listener-dom-mutation-not-reflected`、`fe2-ctor-listener-append-reflected`、`fe2-ctor-file-identity` |
| CONTENT × PATH | 5 つの入口はすべて同じ構築を通り、submitter の渡し方だけが違う (ctor: 検査した引数 / requestSubmit: 検査した引数、無ければ form 自身 = submitter なし / submit(): form 自身 / click: その button / Enter: default button への click、または form 自身)。`encoding` は tail の serializer が使うものと同じ値 (今は UTF-8)。File の entry を name-value の組にする変換 (§4.10.22.6) は tail が持つ | `fe1`: `fe1-requestsubmit-submitter-entry`、`fe1-ctor-submitter-entry`。`fe4`: `fe4-navigate-intent-entries`。`fe5`: `fe5-click-submitter-entry` |
| CONTENT × PRED | step 5.1 の「button だが submitter でない」は「button か」(submit / reset / button / Auto のどの状態でも) を問い、submit button の述語を使わない。submitter として渡せるかは述語が決める。step 3 と reset と validation と default button は同じ `form_owned_controls` を読む | `fe1`: `fe1-other-button-omitted`、`fe1-tree-order-external`、`fe1-reset-external-control`。`fe3`: `fe3-validate-external-control` |
| FLAG × EVENT | flag は script が走る前に立ち、走り終えた後に下りる。sink が error を返す出口でも下りる。listener からの再入: ctor は InvalidStateError、requestSubmit は黙って戻る (constructing なら step 2、firing なら step 5.1)、submit() は constructing の時だけ戻り firing では戻らない (step 5 全体を飛ばすため) | `fe2`: `fe2-flag-cleared-after-listener-throw`、elidex-form の unit `fe2-unit-flag-cleared-on-sink-error`。`fe4`: `fe4-reentrant-in-submit-listener`、`fe4-reentrant-in-invalid-listener`、`fe4-submit-method-in-submit-listener`、`fe4-flag-cleared-on-validation-failure`、`fe4-flag-cleared-on-cancel` |
| FLAG × PATH | flag は ECS の entity 上にあるので、script の入口と shell の入口が同じ state を見る。VM の表に置くと shell 側の code や unbind の後の読み手から見えない。marker は clone されず、despawn で消える | `fe2`: `fe2-clone-not-flagged`。`fe5`: `fe5-click-while-constructing` (formdata の listener の中で起きた click 由来の送信が step 2 で戻る。到達できる入口があるかは `fe5` の plan が確かめる) |
| FLAG × PRED | 交点なし。flag は form の事実で、2 つの述語はどちらも flag を読まない。form が別の文書に adopt されても marker は entity と一緒に動く | — |
| EVENT × PATH | script が stack にある入口 (API) と無い入口 (shell) で microtask checkpoint の位置が違う: shell の入口では listener の callback ごとに checkpoint が走り (HTML §8.1.4.4 の *clean up after running script*)、API の入口では外側の script が終わるまで走らない。shell の入口は 1 つの bracket の中で 3 種の event を発火する。listener の例外は report されて algorithm を止めない | `fe4`: `fe4-microtask-order-api`。`fe5`: `fe5-microtask-order-shell` |
| EVENT × PRED | `submit` の listener が submitter を変える (name を消す、disabled にする、type を変える、form の外へ動かす) と、その後の step は変えた後の状態を読む: step 5 (entry の有無) と step 10-19 (`formmethod` 等の gate) は live に述語を読む | `fe4`: `fe4-submitter-disabled-in-submit-listener`、`fe4-submitter-retyped-in-submit-listener` |
| PATH × PRED | shell の activation は「kind が SubmitButton で、祖先に form がある」ではなく「submit button の述語が真で、form owner がある」で決まる (HTML §4.10.6 の activation behavior step 3)。default button は `form_owned_controls` の中で tree order の最初の submit button | `fe0`: `fe0-click-commandfor-button-no-submit`。`fe5`: `fe5-click-external-button`、`fe5-enter-default-button` |

umbrella の外との交点:

| 相手 | 交点 | 扱い |
|---|---|---|
| IBP-sandbox N5 (`docs/plans/2026-09-ibp-sandbox-input.md:69-70`) | step 4 の flag の読みを、N5 は 2 つの経路それぞれに足す / 動かす計画。本 umbrella は読む場所を driver の 1 か所にする | §7.3 OQ-3。N5 が pin した C34 / C35 (listener が form を detach しても送信する = 今の挙動の記録) は、`fe4` が step 1 / 5.9 / 9 を入れると期待値が変わる (N5 の memo 自身が「step 5.9 は `#11-form-navigation` のもの」と書いている) |
| tree-model program (`docs/plans/2026-11-tree-model-shadow-root-is-a-root-umbrella.md`) | `form_owned_controls` の walk は shadow tree に入らない (form owner は同じ tree の関係)。どの walker を使うかは、その program の着地の状態で決まる | `fe1` の plan が base の walker (`elidex-ecs` `dom/tree/walkers.rs`) を確かめて名指す。深さの cap (`MAX_ANCESTOR_DEPTH`) で黙って打ち切る今の walk は使わない |
| `#11-form-owner-ecs-component` | 前向きの解決 | §1.6 |

## §3. Spec coverage map

umbrella なので全 slice の和を載せる。breadth は SPLIT-DEFAULT を超えるが、7 つの slice に分けてある (§5)。
各 per-PR plan は自分の行だけの §3 を持つ。

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 1-2, 8 | constructing の flag: 立っている → null / 立てる / 下ろす | `construct_entry_list` (NEW)、marker (`fe2`) | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 3 | form owner が form の submittable を tree order で | `form_owned_controls` (NEW) (`fe1`) | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 5.1 | datalist 祖先 / disabled (自分の属性・fieldset) / button で submitter でない / 未 check の checkbox・radio | `collect_entry_list` (NEW) (`fe1`) | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 5.2 | Image Button | 分岐を足さない (`#11-input-image-state`) | ✗ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 5.3 | form-associated custom element | 到達しない (`#11-element-internals`) | ✗ | no |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 5.4-5.5 | name が無い・空 → continue | `collect_entry_list` (`fe1`) | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 5.6 | select: selected で disabled でない option ごと | `collect_entry_list` (`fe1`) | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 5.7 | checkbox / radio: value 属性、無ければ "on" | `collect_entry_list` (既存の挙動を保つ) | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 5.8 | file: 5.8.1 空の File / 5.8.2 選ばれた file | 5.8.1 は `EntryValue::File` (NEW) (`fe1`)、5.8.2 は `#11-input-file-shell-staging` | ✗ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 5.9 | hidden で name が `_charset_` (ASCII case-insensitive) | `collect_entry_list` (`fe1`) | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 5.10 | それ以外: field の value | `collect_entry_list` (`fe1`) | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 5.11 | dirname あり・空でない・auto-directionality form-associated element | `collect_entry_list` + `directionality` (NEW) (`fe6`) | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 6-7, 9 | FormData を作る / `formdata` を発火 / clone を返す | `FormEventSink::fire_formdata` (NEW) (`fe2`) | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | create an entry | 文字列 / File / File でない Blob / filename あり | 既存の `form_data.rs` の `build_entry` (触らない) | ✓ | yes |
| WHATWG XHR §4 Interface FormData | ctor step 1.1 | submitter が submit button でない → TypeError / form owner が違う → NotFoundError | `native_form_data_constructor` (`fe1`) | ✓ | yes |
| WHATWG XHR §4 Interface FormData | ctor step 1.2-1.4 | list が null → InvalidStateError / list を this に置く | 同 (`fe2`) | ✓ | yes |
| Web IDL §3.2.15 Interface types | 引数の変換 | form: undefined = 省略 / null・form でない object → TypeError。submitter: null・undefined = null / HTMLElement でない → TypeError | 同 (`fe1`) | ✓ | yes |
| WHATWG HTML §4.10.3 The form element | requestSubmit step 1-3 | submitter の検査 / 無ければ form 自身 / submit | `native_form_request_submit` (`fe4` で driver へ) | ✓ | yes |
| WHATWG HTML §4.10.3 The form element | submit() | submitted from submit() = true | `native_form_submit` (`fe4`) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | step 1, 5.9, 9 | cannot navigate (§4.6.5: 文書が fully active でない / form が connected でない) | `submit_form` (NEW) + `cannot_navigate` (NEW) (`fe4`) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | step 2 | constructing の flag → return | `submit_form` (`fe4`。requestSubmit の分は `fe2`) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | step 3-4 | sandboxed forms flag → return | `submit_form` (`fe4`) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | step 5.1-5.2, 5.4.1, 5.7 | firing の flag | `submit_form` + marker (`fe4`) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | step 5.3 | user validity を true に | state が無い (§7.2 H5) | ✗ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | step 5.4 | no-validate state / interactive validation が negative | `submit_form` → `interactively_validate_constraints` (NEW) (`fe3`、`fe4`) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | step 5.5-5.8 | SubmitEvent (submitter は form 自身なら null) / cancel → return | `FormEventSink::fire_submit` (NEW) (`fe4`) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | step 6 | encoding を選ぶ | UTF-8 固定 (`#11-form-navigation`、Q1-f) | ✗ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | step 7-8 | entry list を構築 | `submit_form` → `construct_entry_list` (`fe4`) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | step 10-11 | method / dialog (祖先の dialog なし → return、result、close) | 既存の `build_form_submission` の前半を tail に (`fe4`)。step 11.4 の image は `#11-input-image-state` | ✗ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | step 12-26、plan to navigate | action / enctype / target / scheme の表 / navigate | 既存の shell の tail を intent の先に置く (`fe4`)。中身の gap は `#11-form-navigation` | ✗ | yes |
| WHATWG HTML §4.10.22.2 Implicit submission | default button / blocking field の数 | default button が disabled でない → click / submit button なし・blocking ≤1 → form 自身から / それ以外は何もしない | shell の Enter の腕 (`fe5`) | ✓ | yes |
| WHATWG HTML §4.10.6 The button element | submit button の定義、type getter step 1-5、activation behavior step 1-3 | Submit 状態 / Auto で command・commandfor なし・親が select でない / それ以外 | `is_submit_button`、`native_button_get_type` (`fe0`)、shell の activation (`fe5`) | ✓ | yes |
| WHATWG HTML §4.10.21.2 Constraint validation | statically validate step 1-7、interactively validate step 1-4 | 先に集めてから発火 / cancel された invalid は未処理 list に入らない | `statically_validate_constraints` (NEW) (`fe3`) | ✓ | yes |
| WHATWG HTML §4.10.23 Resetting a form | reset step 2 | form owner が form の resettable | `reset_form` の列挙 (`fe1`) | ✓ | yes |
| WHATWG HTML §4.10.19.5 Enabling and disabling form controls: the disabled attribute | disabled の定義 | 自分の属性 / disabled な fieldset の子孫 (最初の legend の中を除く) | `collect_entry_list` の step 5.1 (`fe1`) | ✓ | yes |
| WHATWG HTML §3.2.6.4 The dir attribute | directionality、auto directionality step 1 | LTR / RTL / Auto / Undefined (bdi、Telephone、親) | `directionality` (NEW) (`fe6`) | ✓ | yes |
| WHATWG HTML §4.10.19.2 Submitting element directionality: the dirname attribute | dirname | 属性あり・空でない | `collect_entry_list` (`fe6`) | ✓ | yes |
| WHATWG HTML §4.10.18.3 Association of controls and forms | form owner | 前向きの解決は触らない。列挙だけ | `form_owned_controls` が `resolve_form_owner` を読む (`fe1`) | ✗ | yes |
| WHATWG HTML §7.1.5 Sandboxing | sandboxed forms browsing context flag | 立っている / いない | `submit_form` の step 4 (`fe4`) | ✓ | no |
| WHATWG HTML §4.10.22.10 The SubmitEvent interface | submitter | button / null | `dispatch_submit_event` (既存) を sink から呼ぶ (`fe4`) | ✓ | yes |
| WHATWG HTML §4.10.22.11 The FormDataEvent interface | formData | 1 構築に 1 object | `dispatch_formdata_event` (既存) を sink から呼ぶ (`fe2`) | ✓ | yes |
| WHATWG DOM §2.10 Firing events | fire an event | bubbles / cancelable の初期化 | 既存の dispatch (触らない) | ✓ | no |

**Breadth**: K=4 specs (HTML、XHR、Web IDL、DOM)、M=42 entries (verified 2026-12-12、`python3 .claude/skills/elidex-plan-review/preflight.py` の出力)
**Split decision**: M≥30 → 分割 default。7 slice に分割済み (§5)。

### §3.1 User-input touch audit

page の script と利用者の操作が直接届く site:

- `new FormData(form, submitter)`: 2 つの引数は script の値。`fe1` が Web IDL の型の検査と submitter の検査を
  入れる。今は null・form でない object・任意の第 2 引数を黙って受ける (D9)。
- `form.requestSubmit(submitter)` / `form.submit()`: `fe4` から navigation に届く。sandbox の step 4 が入るまで
  navigation を出さないこと (`fe4` の中で step 4 と intent を同じ commit に入れる)。
- `formdata` の listener: `event.formData` への append で任意の name / value / Blob を送信内容に足せる (仕様の
  意図どおり)。Blob の bytes を tail に渡す変換 (`into_submission_entries`) は大きさの上限を持たない: 今の tail は
  urlencoded だけで File は名前しか送らないので、bytes を読むのは multipart が入る時 (`#11-form-navigation`)。
- listener からの再入 (同じ form の ctor / requestSubmit / submit()): `fe2` / `fe4` の flag が止める。今は
  `submit` / `invalid` / `formdata` の listener から requestSubmit を呼ぶと無限に再帰する
  (`#11-form-requestsubmit-reentrancy-guard` の記述)。
- 隣接する既存の code で露出が変わるもの:
  - `run_form_check_validity`: `fe3` で controls が form owner の列挙に替わり、form の外の control にも
    `invalid` が飛ぶようになる (仕様どおり)。
  - shell の click / Enter: `fe5` で validation が入り、今は送信できる invalid な form が送信されなくなる
    (仕様どおりの挙動の変化。§5.3 の `fe5-click-validation`)。
  - `form.reset()` の listener からの再帰 (「locked for reset」の flag が無い、§8 M8): 本 umbrella は触らない。
    露出は増えも減りもしない (§7.2 H7)。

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
| Edge-dense work | A を slice に割る (`fe3` → `fe4` → `fe5`)。`fe4` と `fe5` の間だけ shell の旧経路が残る (§5.1 の制約) |

全行が A。

**PR-0 の扱い**: 案 A = umbrella に取り込み最初の slice / 案 B = 先に別の単位で済ませる。

| 原則 | 選ぶ / 棄却 |
|---|---|
| One issue, one way | A。述語の持ち方 (P0-b) の決定を 1 つの plan 系列に置く |
| Edge-dense work | A。PRED の交点 3 つを同じ edge-matrix で扱う |
| 設計優先 | A。B だと `fe1` の cell が「今の分類」を前提に書かれる期間ができる |

全行が A。

**割れた問い** (§7.3 に open question として残す): form-owner component を先に入れるか (OQ-1)。Ideal over
pragmatic と ECS-native first は「先に component」、Edge-dense work と PM 1739 の範囲の決定は「列挙だけを
本 umbrella で」を指す。

## §5. The program

### §5.1 slice と依存

| slice | 範囲 | 閉じる slot / 欠陥 | 依存 | DOM-Codex に渡せるか |
|---|---|---|---|---|
| `fe0` (PR-0) | submit button の述語 (§1.5)。`is_submit_button` を唯一の定義にし、意味の読み手を収束。button の `type` getter | `#11-button-type-auto-state` (D13) | なし | **可** (per-PR plan が variant の形と読み手の一覧を確定した後) |
| `fe1` (PR-1) | entry list の中身: `form_owned_controls`、`collect_entry_list`、`EntryValue`、step 5.1 (datalist・disabled)、5.6、5.8.1、5.9、submitter の位置。4 つの呼び出しの置き換え。ctor の引数の検査。`reset_form` の列挙 | `#11-form-entry-hidden-charset` (D1)、`#11-form-requestsubmit-submitter-entry` (D3)、D5、D6、D8、D9 | `fe0` | **可** (brief の見込みどおり。Q3 に触れない) |
| `fe2` (PR-2) | `FormEventSink` と `construct_entry_list`、marker `ConstructingEntryList`、ctor の formdata と InvalidStateError、requestSubmit の構築を同じ関数へ、requestSubmit の step 2 | `#11-formdata-constructor-formdata-event` (D2)、D10 の constructing の半分 | `fe1` | **不可** (L3。GC の rooting、再入、identity) |
| `fe3` | validation を elidex-form へ: `statically_validate_constraints` / `interactively_validate_constraints`、sink の `fire_invalid` (NEW)。`checkValidity` / `reportValidity` / requestSubmit が同じ関数を呼ぶ。`run_form_check_validity` を削除 | `#11-form-validation-snapshot-before-invalid-events` | `fe2` (sink) | **可** (per-PR plan が sink の method と戻り値の型を確定した後。移設と順序の変更で、判断は plan に書ききれる) |
| `fe4` | driver `submit_form`、marker `FiringSubmissionEvents`、cannot navigate、step 4、`requestSubmit` と `submit()` を driver へ、sink の `fire_submit` / `close_dialog` (NEW) / `plan_navigation`、intent と shell の drain | `#11-form-requestsubmit-reentrancy-guard` (D10)、D11、`#11-form-navigation` の member の部分 | `fe2`、`fe3` | **不可** (L3) |
| `fe5` | shell の入口を driver へ: `HostDriver::submit_form`、click の activation (述語 + form owner)、Enter の implicit submission。`handle_form_submit` の中の algorithm と `DispatchEvent::new("submit")` を削除 | D7、D12、`#11-implicit-submission-default-button-and-field-count` | `fe4`、`fe0` | **不可** (L3。shell と engine の境界、bracket) |
| `fe6` | dirname: `directionality` (elidex-dom-api) と step 5.11 | D4 | `fe1` | **可** (per-PR plan が directionality の置き場所と §7.3 Q-g を確定した後) |

順序: `fe0` → `fe1` → `fe2` → `fe3` → `fe4` → `fe5`。`fe6` は `fe1` の後ならいつでもよい (他と file が重なるのは
`collect_entry_list` の 1 か所)。

制約:

- **`fe4` と `fe5` は続けて着地させる。** `fe4` の後、`fe5` の前は、shell の旧経路 (`handle_form_submit` の自前の
  algorithm) と driver が並ぶ。これは base の 2 本立てと同じ形で悪化はしないが、One issue, one way の中間状態
  なので、間に他の form の PR を挟まない。`fe5` の plan は `fe4` の plan-review と同じ pass で出す。
- **`fe4` の中で、navigation の intent と step 4 (sandbox) は同じ commit。** intent だけ先に入ると、sandbox で
  止まるはずの requestSubmit が navigate する。
- **1000 行の file**: `elidex-form-core` `lib.rs` は 978 行、shell の `event_handlers.rs` は 953 行、VM の
  `event_target_dispatch.rs` は 873 行 (§8 M11)。`fe0` (`lib.rs`) と `fe5` (`event_handlers.rs`) は、行を足す前に
  CLAUDE.md「1000-line debt」の判断 (cohesion seam があれば単独の prereq split) を per-PR plan に書く。
  `vm/mod.rs` (2142 行超) には触らない設計にする (`form_data_states` の型は変えない)。
- 新しい code は elidex-form の中で module を分ける (`submit.rs` は 543 行。entry list・validation・driver を
  足すと 1000 行を超える)。module の切り方は `fe1` の plan が決める。

### §5.2 各 slice の層の配置

| 層 | 置くもの |
|---|---|
| elidex-form-core | `FormControlKind` の分類 (`fe0`) |
| elidex-dom-api | `directionality` (`fe6`)。既存の `close_the_dialog` |
| elidex-form | `is_submit_button`、`form_owned_controls`、`collect_entry_list`、`EntryValue`、`construct_entry_list`、`FormEventSink`、marker 2 つ、validation 2 関数、`submit_form`、`cannot_navigate`、step 10-13 の解決 |
| elidex-script-session | `HostDriver::submit_form` と intent の drain の口 (trait の宣言だけ) |
| VM host | sink の実装 (FormData と event の object を作る、dispatch、読み戻し)、method の引数の検査、marshalling |
| shell | 入口 (click / Enter の判定)、intent の drain、tail の実行 (`navigate_submission`) |

### §5.3 受け入れ条件 (red cell を先に書く)

各 slice は、下の cell を先に red で書いてから実装する。期待値は仕様の step から導いたもので、既存の実装の
挙動から取っていない。cell の置き場所は per-PR plan が決める (elidex-form の unit / VM の test / shell の test)。
ここに無い既存の test は緑のまま保つ。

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

**`fe1`** (§4.10.22.4 step 3-5、XHR §4 ctor step 1.1、Web IDL §3.2.15)

| cell | fixture | 期待値 |
|---|---|---|
| `fe1-charset-mixed-case` | `<input type=hidden name="_ChArSeT_" value="x">`、encoding UTF-8 | entry は (`_ChArSeT_`, `UTF-8`)。name は属性の値のまま (step 5.5、5.9) |
| `fe1-charset-encoding-param` | 同じ fixture、encoding に windows-1252 を渡す (unit) | (`_ChArSeT_`, `windows-1252`) |
| `fe1-charset-not-hidden` | `<input type=text name=_charset_ value=x>` | (`_charset_`, `x`) (step 5.9 は Hidden 状態だけ) |
| `fe1-hidden-ordinary` | `<input type=hidden name=a value=v>` | (`a`, `v`) |
| `fe1-submitter-tree-position` | `<input name=a value=1><button name=s value=go><input name=b value=2>`、submitter = button | [(a,1), (s,go), (b,2)] |
| `fe1-other-button-omitted` | 名前付きの submit button が 2 つ。submitter = 1 つ目 / submitter なし | 前者は 2 つ目が無い。後者は両方無い |
| `fe1-submitter-unnamed` / `fe1-submitter-disabled` | submitter に name が無い / disabled | entry なし (step 5.4 / 5.1) |
| `fe1-tree-order-external` | 文書の順に `<input form=f name=a value=1>`、`<form id=f><input name=b value=2></form>`、`<input form=f name=c value=3>` | [(a,1), (b,2), (c,3)] |
| `fe1-descendant-own-form-attr-once` | `<form id=f><input form=f name=a value=1></form>` | entry は 1 つ |
| `fe1-descendant-owned-elsewhere` | `<form id=f><input form=g name=a value=1></form><form id=g></form>` | f の list に a が無く、g の list にある |
| `fe1-external-select-textarea` | form の外の `<select form=f name=s>` (選ばれた option あり) と `<textarea form=f name=t>` | 両方入る |
| `fe1-datalist-ancestor` | `<form><datalist><input name=a value=1></datalist></form>` | entry なし |
| `fe1-fieldset-disabled-dynamic` | init の後で fieldset に disabled を付ける。control は fieldset の直下と、最初の legend の中 | 直下は入らない。legend の中は入る |
| `fe1-select-no-options` | option の無い `<select name=s>` | entry なし (step 5.6) |
| `fe1-select-disabled-option` | selected で disabled な option | entry なし |
| `fe1-file-empty` | `<input type=file name=f>` | entry は 1 つで、値は File (name ""、type `application/octet-stream`、size 0)。VM では `fd.get("f") instanceof File` |
| `fe1-ctor-submitter-not-submit-button` | `new FormData(form, textInput)` | TypeError |
| `fe1-ctor-submitter-wrong-owner` | `new FormData(form, 別の form の submit button)` | NotFoundError の DOMException |
| `fe1-ctor-submitter-entry` | `new FormData(form, button)` | button の entry が tree order の位置にある |
| `fe1-ctor-form-null` / `fe1-ctor-form-not-a-form` | `new FormData(null)` / `new FormData(document.createElement("div"))` / `new FormData({})` | TypeError (non-nullable な interface 型) |
| `fe1-ctor-submitter-not-element` | `new FormData(undefined, {})` | TypeError (引数の変換は form の有無より先) |
| `fe1-ctor-submitter-without-form` | `new FormData(undefined, button)` | 空の list。throw しない (ctor の step 1 は「form が与えられたら」) |
| `fe1-requestsubmit-submitter-entry` | `form.requestSubmit(button)` | `formdata` の payload に button の entry が tree order の位置にあり、別の button は無い |
| `fe1-reset-external-control` | `form.reset()`。form の外に `<input form=f>`、form の中に別の form に属する control | 前者は reset される。後者はされない |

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
| `fe2-requestsubmit-reentrant-in-formdata` | requestSubmit の `formdata` の listener の中で `form.requestSubmit()` | 内側は何も発火せずに戻る (`submit` と `formdata` はそれぞれ 1 回) |

**`fe3`** (HTML §4.10.21.2)

| cell | fixture | 期待値 |
|---|---|---|
| `fe3-validate-snapshot-order` | invalid な control a、b (tree order)。a の `invalid` の listener が b を valid にする | b にも `invalid` が飛ぶ。`checkValidity()` は false (step 3 で集め終えてから step 6 で発火) |
| `fe3-validate-external-control` | form の外の `<input form=f required>` (空) | `f.checkValidity()` は false、その control に `invalid` |
| `fe3-validate-descendant-owned-elsewhere` | form の中の、別の form に属する invalid な control | `invalid` が飛ばず、結果に数えない |
| `fe3-validate-tree-order` | 外の control を含む invalid な control が 3 つ | `invalid` は tree order |
| `fe3-unit-unhandled-list` | unit: 2 つのうち 1 つの `invalid` を cancel する test sink | negative の結果の list は cancel しなかった 1 つだけ (step 6.2) |

**`fe4`** (HTML §4.10.22.3、§4.10.3)

| cell | fixture | 期待値 |
|---|---|---|
| `fe4-submit-method-constructs` | invalid な control を持つ form に `form.submit()` | `invalid` も `submit` も発火しない。`formdata` が 1 回 |
| `fe4-submit-event-submitter` | `requestSubmit(button)` / `requestSubmit()` | `event.submitter === button` / `null` |
| `fe4-reentrant-in-submit-listener` | `submit` の listener の中で `form.requestSubmit()` | 内側は戻る。`submit` は 1 回 (step 5.1) |
| `fe4-reentrant-in-invalid-listener` | requestSubmit 中の `invalid` の listener の中で `form.requestSubmit()` | 内側は戻る (flag は step 5.2 で validation の前に立つ) |
| `fe4-submit-method-in-submit-listener` | `submit` の listener の中で `form.submit()`。外側は cancel しない | `formdata` は 2 回 (内側は step 5 を飛ばし、constructing は false) |
| `fe4-flag-cleared-on-validation-failure` | validation に失敗する requestSubmit を 2 回 | 2 回目も `invalid` が飛ぶ (step 5.4.1) |
| `fe4-flag-cleared-on-cancel` | `preventDefault` する requestSubmit を 2 回 | 2 回目も `submit` が飛ぶ (step 5.7) |
| `fe4-cannot-navigate-disconnected` | 文書に付いていない form に `requestSubmit()` | 何も発火しない (step 1) |
| `fe4-cannot-navigate-detach-in-submit` | `submit` の listener が form を外す | `formdata` が発火しない (step 5.9) |
| `fe4-cannot-navigate-detach-in-formdata` | `formdata` の listener が form を外す | intent が出ない (step 9) |
| `fe4-sandbox-forms` | forms flag の立った文書で `requestSubmit()` と `submit()` | どちらも何も発火せず intent も出ない (step 4)。`requestSubmit(textInput)` の TypeError は先に出る (method の step 1) |
| `fe4-navigate-intent-entries` | `<form action=/x method=get><input name=a value=1>` に requestSubmit。`formdata` の listener が `append("k","v")` | intent が 1 つ。action `/x`、method get、entries は [(a,1), (k,v)] |
| `fe4-dialog-method` | open な dialog の中の `method=dialog` の form に `requestSubmit(value=ok の button)` | `formdata` が発火した後 (step 7 は step 11 の前)、dialog が閉じ `returnValue` は "ok"。intent は出ない |
| `fe4-dialog-method-no-dialog` | 祖先に dialog が無い `method=dialog` | `formdata` は発火する。その後は何も起きない (step 11.1) |
| `fe4-submitter-disabled-in-submit-listener` | `submit` の listener が submitter を disabled にする | entry list に submitter が無い |
| `fe4-submitter-retyped-in-submit-listener` | `submit` の listener が `formaction` 付きの submitter を `type=button` にする | intent の action は form の action (step 12 の「submitter の action」は submit button の時だけ `formaction` を読む) |
| `fe4-microtask-order-api` | script からの requestSubmit。`submit` の listener が microtask を queue | 記録の順は submit の listener → formdata の listener → microtask |

**`fe5`** (HTML §4.10.6 の activation behavior、§4.10.22.2、§4.10.22.3。shell の test)

| cell | fixture | 期待値 |
|---|---|---|
| `fe5-click-submit-event` | submit button を click | `submit` は SubmitEvent で `submitter === button`。`formdata` が 1 回 |
| `fe5-click-submitter-entry` | 名前付きの submit button の前後に control | navigation の entries に button の entry が tree order の位置にある |
| `fe5-click-validation` | required で空の control がある form | `invalid` が飛び、`submit` も navigation も無い |
| `fe5-click-external-button` | form の外の `<button form=f>` を click | f が送信される |
| `fe5-click-button-owned-elsewhere` | form A の中の `<button form=b>` を click | B が送信され、A はされない |
| `fe5-click-prevented` | click の listener が `preventDefault` | 何も送信されない |
| `fe5-enter-default-button` | text control で Enter。form に submit button が 2 つ | tree order の最初の submit button に `click` が発火し、その button が submitter |
| `fe5-enter-default-button-disabled` | default button が disabled | `click` も `submit` も発火しない |
| `fe5-enter-no-submit-button-one-field` | submit button なし、blocking field が 1 つ | 送信される。`event.submitter` は null |
| `fe5-enter-no-submit-button-two-fields` | submit button なし、blocking field が 2 つ | 送信されない |
| `fe5-sandbox` | forms flag の立った文書で click | 何も発火しない |
| `fe5-dialog` | `method=dialog` の submit button を click | dialog が閉じ、`close` が 1 回 |
| `fe5-microtask-order-shell` | click。`submit` の listener が microtask を queue | 記録の順は submit の listener → microtask → formdata の listener |
| `fe5-no-legacy-path` | — (構造) | `git grep -n 'DispatchEvent::new("submit"' -- crates/shell` が 0 件。`build_form_submission` を shell が直接呼ばない |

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

## §6. PR ごとの plan が確かめる事実 (本 memo では決めていない)

per-PR plan を書く前に scout に回す問い。umbrella の決定はこれらの答えに依らない。

| # | 問い | 要る slice |
|---|---|---|
| F1 | `SubmitButton` の production の出現 23 件 (§8 M6) のうち、意味として「submit button か」を問うのはどれか (候補: `submit.rs:160`、`:282`、`event_handlers.rs:150`、`validation/mod.rs:177`) | `fe0` |
| F2 | shadow tree に入らず、深さの cap の無い tree order の walker は `elidex-ecs` `dom/tree/walkers.rs` のどれか。tree-model program の着地の状態で名前が変わっていないか | `fe1` |
| F3 | VM に File object を bytes なしで作る host の関数があるか (`fe1-file-empty` の値を作る)。`form_data.rs` の `build_entry` が File を File のまま保つこと | `fe1`、`fe2` |
| F4 | `dispatch_script_event` は、script が stack に無い呼び出しで listener ごとに microtask checkpoint を走らせるか。`deliver_history_step_events` は発火の後に自分で `drain_microtasks` を呼んでいる (`history_events.rs`) | `fe4`、`fe5` |
| F5 | 「文書が fully active か」を engine-independent に読む述語があるか。VM host には window 用のものがある (`window.rs:748` 付近)。iframe の detach 後の文書をどう表すか | `fe4` |
| F6 | shell の content thread の event handler を test から駆動する fixture はあるか。`event_handlers_tests.rs` は 93 行で、submit に触れる test は shell に無い (§8 M12) | `fe5` |
| F7 | `elidex-dom-compat` `presentational.rs:402` の `dir` の読みは何をしているか (CSS の `direction` への hint か)。`directionality` を入れた時に読み手を揃える必要があるか | `fe6` |
| F8 | `HostDriver` と `ScriptEngine` のどちらに `submit_form` を置くか (`deliver_history_step_events` は `HostDriver` 側)。shell は `ElidexJsEngine` を具体型で持つ (`pipeline.rs:121`) | `fe5` |

## §7. Slots, hand-offs and open questions

### §7.1 Slot の一覧

member と接点の表は §1.6。台帳の 3 件 (PM 1715 の提案、
`handoff/codex-lanes/cs/form-entry-list-slot-proposals.md`) と `#11-button-type-auto-state` は base の台帳
(`project_open-defer-slots.md`) に行が無い (§8 M13)。code の comment には ID が書かれている。登録は PM。

### §7.2 Hand-offs (本 umbrella が直さず、受け側を名指すもの)

| # | 内容 | 受け側 |
|---|---|---|
| H1 | step 5.2 / step 11.4 (image button)。今は `type=image` が text として entry を作る | `#11-input-image-state`、`#11-input-type-keyword-state-mapping` |
| H2 | step 5.8.2 (選ばれた file) | `#11-input-file-shell-staging` |
| H3 | step 6 (encoding の選択、`accept-charset`)、multipart / text/plain、target、scheme の表、historyHandling、planned navigation の task の厳密な扱い | `#11-form-navigation` (本文の書き換えは §7.4) |
| H4 | step 5.3 (form-associated custom element) | `#11-element-internals` |
| H5 | §4.10.22.3 step 5.3 (user validity を true に)。user validity の state が無い (§8 M8) | `#11-focus-change-user-validity` が受け側かは台帳の本文が 1 行だけで判断できない。PM に確認 (§7.3 OQ-5) |
| H6 | select の selectedness の出所 | `#11-select-value-split-sot` |
| H7 | `form.reset()` の「locked for reset」の flag が無い (HTML §4.10.3 の reset() step 1-4)。`reset` の listener から `form.reset()` を呼ぶと再帰する。marker component にするなら Q2 と同じ形 | 台帳に無い。PM に報告 (§7.3 OQ-5) |
| H8 | form owner の前向きの解決の欠陥 (`find_form_by_id`)、`form.elements` (`CollectionFilter::FormControls`) の列挙 | `#11-form-owner-ecs-component` |
| H9 | interactive validation の step 3 (利用者への報告) | `#11-validation-ui` |
| H10 | VM の `well_known.rs` の古い「XHR §4.3」の label | CS lane (slot 提案の末尾に記載済み) |

### §7.3 Open questions

**PM 向け**

- **OQ-1 — form-owner component を本 umbrella の前に入れるか。**
  割れている原則: Ideal over pragmatic と ECS-native first は「form owner を component にしてから step 3 を
  その query で書く」を指す。Edge-dense work は「form owner の再設定 (挿入・削除・`form` 属性・id の変更・parser の
  関連づけ) は別の edge-dense な program」(PM 292 で focus-fixup の PR から外した経緯) を指し、PM 1739 は step 3 を
  本 umbrella の範囲に置いた。
  推奨: **先に入れない**。`fe1` は列挙の関数 1 つ (`form_owned_controls`) を作り、読み手 (3) を消す。cell は
  観測できる順序と所属で書くので、component が後から入っても変わらない。ただし slot の trigger (「form-owner
  association に触る次の PR、または L3 の form program の次の slice」) は `fe1` で発火したと読めるので、本
  umbrella の後に form-owner の program を置くかを PM が決めてほしい。
- **OQ-2 — PM 1739 の列挙に無い 2 slot を member にした。**
  `#11-form-validation-snapshot-before-invalid-events` (`fe3`) と
  `#11-implicit-submission-default-button-and-field-count` (`fe5`、Owner は Layout)。理由は §1.6。後者は owner の
  lane が違うので、L3 が持つことの確認が要る。
- **OQ-3 — IBP-sandbox N5 との順序。**
  N5 は step 4 の読みを shell と VM の 2 か所に置く計画。本 umbrella は `fe4` / `fe5` で読みを driver の 1 か所に
  する。推奨: N5 が先なら `fe4` が N5 の 2 つの読みを driver に移す。`fe4` が先なら N5 は driver の 1 か所の
  出所を F10r に替えるだけになる。N5 の owner に本 memo を知らせてほしい。N5 の C34 / C35 の期待値が `fe4` で
  変わることも併せて。
- **OQ-4 — `#11-form-navigation` を一部だけ member にすること。**
  slot の本文を §7.4 のとおり狭める案でよいか。
- **OQ-5 — 台帳に無い gap の登録の要否。**
  (a) H7 (locked for reset)。(b) H5 の受け側。(c) step 6 の encoding の選択を `#11-form-navigation` の本文に
  足すこと。D4 / D5 / D7 は PM 1739 で本 umbrella の範囲なので slot は要らない。

**per-PR plan が決める設計の問い** (PM の判断は要らない)

- **Q-e** (`fe4`): intent の口。`NavigationRequest` (`navigation.rs:51`、url と nav_type だけ) を広げるか、form
  送信用の口を足すか。あわせて、同じ task の中の `location` の navigation との前後を決める: 仕様では form の
  navigation は queue された task なので、同じ script の中で後から同期に始めた `location.assign` より後に走る。
  slot が 1 つで後勝ちの口だと逆になる。
- **Q-f** (`fe0`): `FormControlKind` に Auto の variant を足すか。
- **Q-g** (`fe6`): `directionality` を CSS の側 (`:dir()`、`dir` の hint) と共有する形にするか (§6 F7 の答え次第)。
- **Q-h** (`fe2`): `FormEventSink` の正確な signature (associated type か、error の型)。Q3-d / Q3-e の観測できる
  性質は固定。

### §7.4 Landing items (slice の着地の時に PM に渡す。「旧 → 新」)

- `fe0`: `#11-button-type-auto-state` を閉じる。
- `fe1`: `#11-form-entry-hidden-charset`、`#11-form-requestsubmit-submitter-entry` を閉じる (提案の文面は
  台帳に入っていれば閉じ、入っていなければ「登録せずに解消」)。`#11-form-owner-ecs-component` の本文: 読み手 (3)
  (`submit.rs:334-338` の逆引き query) を「`fe1` で削除。逆向きの列挙は `form_owned_controls` の 1 つ」に替え、
  読み手の一覧に `form_owned_controls` を足す。
- `fe2`: `#11-formdata-constructor-formdata-event` を閉じる。`#11-form-requestsubmit-reentrancy-guard` に
  「constructing の半分は `fe2` で済」を追記。
- `fe3`: `#11-form-validation-snapshot-before-invalid-events` を閉じる。`#11-form-owner-ecs-component` の PM 983
  の追記から `run_form_check_validity` を外す (`form.elements` は残る)。
- `fe4`: `#11-form-requestsubmit-reentrancy-guard` を閉じる。`#11-form-navigation` の本文を「requestSubmit /
  submit() は tail に届く。step 1 / 5.9 / 9 と submit() の step 4 は済。残り: step 6 の encoding、multipart /
  text/plain、target / noopener、scheme の表、historyHandling、planned navigation の task」に替える。
- `fe5`: `#11-implicit-submission-default-button-and-field-count` を閉じる。`#11-form-owner-ecs-component` の
  読み手 (1) の一覧から shell の `form_input.rs:135` を外す。

## §8. Measurements (base `c6050081`、2026-12-12 に測った)

grep は `git grep` (`-w` か `-P`)。0 件が判定を決めるものには対照を付けた。

| # | 主張 | コマンドと結果 |
|---|---|---|
| M1 | `collect_form_data` の参照は 5 file に 20。production は `submit.rs` (定義と `:156` の呼び出し)、`lib.rs` (re-export)、`form_data.rs` (`:237` の呼び出しと doc 2 行) | `git grep -n -w 'collect_form_data' -- crates` を file ごとに数えた: lib.rs 1、submit_tests.rs 13、submit.rs 2、form_data.rs 3、tests_form_submit.rs 1 |
| M2 | `build_form_submission` を呼ぶ production の code は shell の 1 か所 (`form_input.rs:154`) | `git grep -n -w 'build_form_submission' -- crates`: lib.rs 1、submit_tests.rs 11、submit.rs 1、form_input.rs 2 (comment 1 + 呼び出し 1) |
| M3 | `is_submit_button` の production の読み手は `submit.rs` (定義、`submit_button_attr`) と `html_form_proto.rs` (requestSubmit) | `git grep -n -w 'is_submit_button' -- crates`: lib.rs 1、submit_tests.rs 4、submit.rs 3、html_form_proto.rs 2、tests_form_submit.rs 1 |
| M4 | sandbox の forms flag を送信の前に読むのは shell の `form_input.rs:132` だけ。VM の requestSubmit は読まない (brief が「未確認」とした行) | `git grep -n -P 'forms_allowed|allow_forms|ALLOW_FORMS' -- crates` の test 以外の一致は、`elidex-plugin` の述語、`elidex-script-session` の trait の宣言、`elidex-js` の `engine.rs:675` と `context_config.rs:118` の実装、shell の `form_input.rs:132`。`html_form_proto.rs` に一致は無い (対照: 同じ式が `form_input.rs:132` に一致) |
| M5 | IBP-sandbox N5 の `EcsDom::active_sandboxing_flags` (planned) (N5 の surface) は未実装 | `git grep -n -w 'active_sandboxing_flags' -- crates` は 0 件 (対照: `git grep -n -w 'forms_allowed' -- crates` は 24 件) |
| M6 | `SubmitButton` の test 以外の出現は 11 file に 23。`commandfor` の production の出現は comment の 2 行だけ | `git grep -n 'SubmitButton' -- crates` から `_tests.rs`、`/tests/`、`tests_` を除いて数えた。`git grep -n -i -w 'commandfor' -- crates` の test 以外は `lib.rs:246` と `html_button_proto.rs:278` |
| M7 | dirname の entry、datalist 祖先の除外、FACE の実装は無い | `git grep -n -P 'dirname' -- crates` の test 以外は `html_input_proto.rs:483` と `html_textarea_proto.rs:333` (属性の reflect だけ)。`git grep -n -P 'setFormValue|ElementInternals|attachInternals' -- crates` の test 以外は comment の 2 行 |
| M8 | user validity と「locked for reset」の state は無い | `git grep -n -P 'user_validity|user-invalid|UserValidity' -- crates` と `git grep -n -P 'locked_for_reset|LockedForReset|locked for reset' -- crates` の test 以外はどちらも 0 件 (対照: 同じ loop の `git grep -n -P 'directionality'` は 2 件) |
| M9 | `encoding_rs` は workspace の依存 | `git grep -n 'encoding_rs' -- Cargo.toml` → `Cargo.toml:86` |
| M10 | `EventPayload` に Submit / FormData の variant は無い | `crates/core/elidex-plugin/src/event_types.rs:137` の enum を読んだ: Mouse、Keyboard、Transition、Animation、Input、Clipboard、Composition、Focus、Wheel、Scroll、Message、CloseEvent、HashChange、PageTransition、Storage、None |
| M11 | 行数: `elidex-form-core` `lib.rs` 978、`submit.rs` 543、`submit_tests.rs` 763、`html_form_proto.rs` 673、`form_data.rs` 598、`event_target_dispatch.rs` 873、shell `event_handlers.rs` 953、`form_input.rs` 321、`tests_form_submit.rs` 250、`tests_form_data.rs` 564 | `wc -l` |
| M12 | shell に submit を扱う test は無い | `/usr/bin/grep -rl -i 'submit' crates/shell/elidex-shell/src` は 4 file (`app/events.rs`、`app/render.rs`、`content/event_handlers.rs`、`content/form_input.rs`) で、test の file は無い。`/usr/bin/grep -c -i 'submit' crates/shell/elidex-shell/src/content/event_handlers_tests.rs` は 0 (対照: 同 file の `fn ` は 2) |
| M13 | 台帳に `#11-form-entry-hidden-charset`、`#11-formdata-constructor-formdata-event`、`#11-form-requestsubmit-submitter-entry`、`#11-button-type-auto-state` の行は無い | `/usr/bin/grep -n -E 'form-entry\|formdata-constructor\|requestsubmit-submitter\|button-type-auto' project_open-defer-slots.md` は 0 件 (対照: 同じ file で `#11-form-navigation` は `:1180`、`#11-form-owner-ecs-component` は `:1071` に一致) |
| M14 | `from_textarea_element` / `from_select_element` は `form_owner` を設定しない。`from_input_element` (`lib.rs:894`) と `from_button_element` (`:933`) は設定する | `git grep -n 'form_owner:' -- crates/dom/elidex-form-core/src/lib.rs` → `:477` (default)、`:894`、`:933` の 3 行 |

確かめていないこと: cargo は走らせていない。D6 の「2 回入る」「別の form の control が入る」、Q1-h の「option の
無い select が空の entry を作る」は code を読んだ結果。brief の事実のうち code で確かめ直したのは §1.4 の表の
全 14 行と brief §1 (a)(b)(d)。brief §4 の「触れない」11 slot は個別に確かめていない (brief の確認のまま)。

## §9. Citation table

すべて `.claude/tools/webref` で引いた (2026-12-12)。

| 引用 | webref の呼び出し | 結果 |
|---|---|---|
| HTML §4.10.22.4 Constructing the entry list | `heading html 4.10.22.4`、`body html constructing-the-form-data-set` | 見出しの anchor は `#constructing-form-data-set`。algorithm は step 1-9、step 5 は 5.1-5.11 |
| HTML §4.10.22.3 Form submission algorithm | `heading html 4.10.22.3`、`body html concept-form-submit` | step 1-26。「constructing entry list」「firing submission events」「planned navigation」の dfn もこの節 |
| XHR §4 Interface FormData | `heading xhr 4`、`body xhr dom-formdata`、`idl xhr FormData` | ctor は `constructor(optional HTMLFormElement form, optional HTMLElement? submitter = null)`、step 1.1-1.4 |
| HTML §4.10.3 The form element | `body html dom-form-requestsubmit`、`body html dom-form-submit` | requestSubmit は step 1-3。submit() は submitted from submit() = true。reset() は locked for reset の step 1-4 |
| HTML §4.10.6 The button element | `body html attr-button-type`、`body html dom-button-type`、`body html the-button-element` | missing / invalid value default は Auto。submit button の定義は 2 条件。type getter は step 1-5。activation behavior の step 3 は form owner を読む |
| HTML §4.10.22.2 Implicit submission | `body html implicit-submission` | default button、field that blocks implicit submission |
| HTML §4.10.21.2 Constraint validation | `body html statically-validate-the-constraints` | statically は step 1-7、interactively は step 1-4 |
| HTML §4.10.23 Resetting a form | `body html concept-form-reset` | step 2: form owner が form の resettable |
| HTML §4.10.19.5 Enabling and disabling form controls: the disabled attribute | `body html concept-fe-disabled` | 2 条件 |
| HTML §4.10.19.2 Submitting element directionality: the dirname attribute | `dfn html dirname`、`body html attr-fe-dirname` | — |
| HTML §3.2.6.4 The dir attribute | `body html the-directionality`、`body html auto-directionality-form-associated-elements` | LTR / RTL / Auto / Undefined。auto-directionality form-associated element は input の 10 状態と textarea |
| HTML §4.6.5 Following hyperlinks | `body html cannot-navigate` | 2 条件 (文書が fully active でない / a でなく connected でない) |
| HTML §4.10.22.5 Selecting a form submission encoding | `body html picking-an-encoding-for-the-form` | step 1-3 |
| HTML §4.10.22.6 Converting an entry list to a list of name-value pairs | `dfn html "convert to a list of name-value pairs"` | — |
| HTML §4.10.22.10 The SubmitEvent interface / §4.10.22.11 The FormDataEvent interface | `dfn html SubmitEvent`、`dfn html FormDataEvent` | — |
| HTML §4.10.2 Categories | `body html category-submit` | submittable は button、input、select、textarea、form-associated custom element |
| HTML §4.10.18.3 Association of controls and forms | `dfn html "form owner"` | — |
| HTML §7.1.5 Sandboxing | `dfn html "sandboxed forms browsing context flag"` | — |
| HTML §7.3.3 Fully active documents | `dfn html "fully active"` | — |
| HTML §8.1.4.4 Calling scripts | `dfn html "clean up after running script"` | — |
| HTML §4.13.8.3 Form-associated custom elements | `dfn html "entry construction algorithm"` | — |
| Web IDL §3.2.15 Interface types | `heading webidl 3.2.15` | — |
| DOM §2.10 Firing events / §1.1 Trees | `dfn dom "fire an event"`、`dfn dom "tree order"` | — |
