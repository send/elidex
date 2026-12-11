# Form の entry list の構築と送信経路の一本化 — umbrella の記録 (測定、改訂の履歴)

`docs/plans/2026-12-form-entry-list-umbrella.md` の記録の部分を、R1.1 (`635935e7`) から**逐語で**移したもの (touch-time split、CLAUDE.md「1000-line debt」、PM 1751 / 先例 PM 1584)。設計の本文はあの memo に残る。§ の番号は memo のもの: memo の中の「§8」「M<n>」「§10」はこの file を指す。

## §8. Measurements (base `c6050081`、2026-12-12 に測った)

grep は `git grep` (`-w` か `-P`)。0 件が判定を決めるものには対照を付けた。M15 以降は R1 で足した。M26 は R1.1 で、M27-M34 は R1.2 で足した。台帳
(`project_open-defer-slots.md`) と roadmap は memory の file で、`/usr/bin/grep` で引いた。

| # | 主張 | コマンドと結果 |
|---|---|---|
| M1 | `collect_form_data` の参照は 5 file に 20。production は `submit.rs` (定義と `:156` の呼び出し)、`lib.rs` (re-export)、`form_data.rs` (`:237` の呼び出しと doc 2 行) | `git grep -n -w 'collect_form_data' -- crates` を file ごとに数えた: lib.rs 1、submit_tests.rs 13、submit.rs 2、form_data.rs 3、tests_form_submit.rs 1 |
| M2 | `build_form_submission` を呼ぶ production の code は shell の 1 か所 (`form_input.rs:154`) | `git grep -n -w 'build_form_submission' -- crates`: lib.rs 1、submit_tests.rs 11、submit.rs 1、form_input.rs 2 (comment 1 + 呼び出し 1) |
| M3 | `is_submit_button` の production の読み手は `submit.rs` (定義、`submit_button_attr`) と `html_form_proto.rs` (requestSubmit) | `git grep -n -w 'is_submit_button' -- crates`: lib.rs 1、submit_tests.rs 4、submit.rs 3、html_form_proto.rs 2、tests_form_submit.rs 1 |
| M4 | sandbox の forms flag を送信の前に読むのは shell の `form_input.rs:132` だけ。VM の requestSubmit は読まない (brief が「未確認」とした行) | `git grep -n -P 'forms_allowed|allow_forms|ALLOW_FORMS' -- crates` の test 以外の一致は、`elidex-plugin` の述語、`elidex-script-session` の trait の宣言、`elidex-js` の `engine.rs:675` と `context_config.rs:118` の実装、shell の `form_input.rs:132`。`html_form_proto.rs` に一致は無い (対照: 同じ式が `form_input.rs:132` に一致) |
| M5 | IBP-sandbox N5 の `EcsDom::active_sandboxing_flags` (planned) (N5 の surface) は未実装 | `git grep -n -w 'active_sandboxing_flags' -- crates` は 0 件 (対照: `git grep -n -w 'forms_allowed' -- crates` は 24 件) |
| M6 | `SubmitButton` の test 以外の出現は 11 file に 23。`commandfor` の production の出現は comment の 2 行だけ | `git grep -n 'SubmitButton' -- crates` から `_tests.rs`、`/tests/`、`tests_` を除いて数えた。`git grep -n -i -w 'commandfor' -- crates` の test 以外は `lib.rs:246` と `html_button_proto.rs:278` |
| M7 | dirname の entry、datalist 祖先の除外、FACE の実装は無い | `git grep -n -P 'dirname' -- crates` の test 以外は `html_input_proto.rs:483` と `html_textarea_proto.rs:333` (属性の reflect だけ)。`git grep -n -P 'setFormValue|ElementInternals|attachInternals' -- crates` の test 以外は comment の 2 行 |
| M8 | user validity と「locked for reset」の state は無い | `git grep -n -P 'user_validity|user-invalid|UserValidity' -- crates` と `git grep -n -P 'locked_for_reset|LockedForReset|locked for reset' -- crates` の test 以外はどちらも 0 件 (対照: 同じ loop の `git grep -n -P 'directionality'` は 2 件)。R1 の追記: 空白や hyphen の綴り (`git grep -n -i 'user.validity' -- crates`) では `elidex-dom-api` `focus/update_steps.rs:251-253` の comment が一致する (`#11-focus-change-user-validity` を引いて sub-step を飛ばしている)。state が無いという結論は変わらない |
| M9 | `encoding_rs` は workspace の依存 | `git grep -n 'encoding_rs' -- Cargo.toml` → `Cargo.toml:86` |
| M10 | `EventPayload` に Submit / FormData の variant は無い | `crates/core/elidex-plugin/src/event_types.rs:137` の enum を読んだ: Mouse、Keyboard、Transition、Animation、Input、Clipboard、Composition、Focus、Wheel、Scroll、Message、CloseEvent、HashChange、PageTransition、Storage、None |
| M11 | 行数: `elidex-form-core` `lib.rs` 978 (`origin/dom-text-characterdata` `fe9dcf1b` では 987)、`submit.rs` 543、`submit_tests.rs` 763、`html_form_proto.rs` 673、`form_data.rs` 598、`event_target_dispatch.rs` 873、shell `event_handlers.rs` 953、`form_input.rs` 321、`tests_form_submit.rs` 250、`tests_form_data.rs` 564、`vm/mod.rs` 2758 (R0 の「2142 行超」は `form_data_states` の行番号 `:2142` の取り違え) | `wc -l`。branch の分は `git show origin/dom-text-characterdata:crates/dom/elidex-form-core/src/lib.rs \| wc -l` |
| M12 | shell に submit を扱う test は無い | `/usr/bin/grep -rl -i 'submit' crates/shell/elidex-shell/src` は 4 file (`app/events.rs`、`app/render.rs`、`content/event_handlers.rs`、`content/form_input.rs`) で、test の file は無い。`/usr/bin/grep -c -i 'submit' crates/shell/elidex-shell/src/content/event_handlers_tests.rs` は 0 (対照: 同 file の `fn ` は 2) |
| M13 | 台帳に `#11-form-entry-hidden-charset`、`#11-formdata-constructor-formdata-event`、`#11-form-requestsubmit-submitter-entry`、`#11-button-type-auto-state` の行は無い (R1: 登録は決まっていて未反映、§7.1)。同じく `#11-input-files-idl-applicability`、`#11-validation-ui`、invoker commands (`commandfor` / `CommandEvent` / `popover`)、locked for reset の行も無い (`/usr/bin/grep -c -i -E` がそれぞれ 0。対照: 同じ式の形で `#11-form-navigation` は 1、`#11-focus-change-user-validity` は 1 = `:711` の ID だけの行)。`#11-validation-ui` は roadmap `m4-12-platform-gap-roadmap.md:507` に、`#11-form-navigation` の本文は同 `:1482` に在る (台帳 `:1180` の pointer は `:1479`)。隣の `#11-popover-api` は roadmap `:509` | `/usr/bin/grep -n -E 'form-entry\|formdata-constructor\|requestsubmit-submitter\|button-type-auto' project_open-defer-slots.md` は 0 件 (対照: 同じ file で `#11-form-navigation` は `:1180`、`#11-form-owner-ecs-component` は `:1071` に一致) |
| M14 | `from_textarea_element` / `from_select_element` と `from_element` の `"output"` の腕 (`lib.rs:848-852`) は `form_owner` を設定しない。`from_input_element` (`lib.rs:894`) と `from_button_element` (`:933`) は設定する | `git grep -n 'form_owner:' -- crates/dom/elidex-form-core/src/lib.rs` → `:477` (default)、`:894`、`:933` の 3 行。`"output"` の腕は `kind` と `name` だけを置き、残りは `..Self::default()` |
| M15 | pull の述語 `is_effectively_disabled` は base の crates に無い (reconciliation の umbrella の Slice 1 が未着地) | `git grep -c -w 'is_effectively_disabled' -- crates` は 0 file (対照: `git grep -l -w 'is_fieldset_disabled' -- crates` は 7 file)。docs/plans では 4 file が言及 |
| M16 | fieldset 由来の disabled を `fcs.disabled` に書くのは 2 か所で、false に戻すのは自分の属性を見る 1 か所だけ | `fieldset.rs:63` (`disable_descendants` の `fcs.disabled = true`)、`init.rs:90` (`create_form_control_state` の `state.disabled = true`)、`reconciler.rs:240` (`"disabled" => fcs.disabled = new_value.is_some()`)。`propagate_fieldset_disabled` の production の呼び出しは `init.rs:56` だけ |
| M17 | activation behavior の機構は base に無い。VM に `click()` の native は無い。台帳の受け手は `#11-element-lifecycle-hooks` (P1) | `git grep -n -i -P 'activation.behavior' -- crates ':!*tests*'` は 5 行ですべて comment (`focus_snapshot.rs` 3、`radio.rs` 1、`traversal_queue/step.rs` 1)。`git grep -n -P '"click"\|native_\w*click' -- crates/script/elidex-js/src/vm ':!*tests*'` は 0 行 (対照: 同じ形の `"requestSubmit"` は 2 行)。台帳は `activation behaviour` の綴りで `:854` (P1 の定義) に一致する — `behavior` の綴りだけで引くと受け手を見落とす |
| M18 | elidex-form の生の子の読みは base で 13 か所 (tree-model umbrella は `bfc63658` で 15 と書く) | `git grep -c -P '\b(get_first_child\|get_last_child\|get_next_sibling\|get_prev_sibling)\(' c6050081 -- crates/dom/elidex-form ':!*tests*'` → `fieldset.rs` 2、`init.rs` 1、`label.rs` 2、`select/mod.rs` 6、`submit.rs` 2 |
| M19 | engine → shell の navigation の口は 1 枠で後勝ち。VM の task queue の variant は 8 つで、form 用は無い。`eval` でない turn の終わりの drain は `settle_tasks_and_reactions` | `vm/host/navigation.rs:133` (`pending_navigation: Option<NavigationRequest>`)、`:214-215` (`enqueue_navigation` は上書き)。`pending_tasks.rs:67` の `enum PendingTask` (PostMessage、FileRead、IdbDeliver、IdbCommitDone、IdbAbortDone、IdbUpgrade、CacheDeliver、HashChange)。`engine.rs:169` |
| M20 | 「文書が fully active か」の唯一の述語は VM host に在り、本体は常に `true` | `window.rs` の `window_has_fully_active_document` (`pub(super)`、引数の ctx を使わない)。`git grep -n -w 'window_has_fully_active_document' -- crates` は 4 行 |
| M21 | VM の stack の検査点は non-test build で何もしない。native → JS の入口の check 点は `with_call_mode` | `vm/resource_limit.rs` の module doc (「a non-test build returns `Ok(())`」)、`check_entry` は `:64`。`interpreter.rs:186` `with_call_mode` |
| M22 | 未 merge の `origin/dom-text-characterdata` (`fe9dcf1b`) は `FormDataEntry.value` と `FormControlState.value` を `elidex_plugin::DomString` に替える | `git diff c6050081...origin/dom-text-characterdata -- crates/dom/elidex-form/src/submit.rs` (`pub value: elidex_plugin::DomString`、`fcs.api_value()`)、`git show origin/dom-text-characterdata:crates/dom/elidex-form-core/src/lib.rs` の `pub value: elidex_plugin::DomString` |
| M23 | option の disabled の述語は既に在る | `crates/dom/elidex-dom-api/src/element/option_disabled.rs:8` `is_option_disabled`。elidex-form の `select/mod.rs` が re-export して読む。init の時の写しは `select/mod.rs` の `opt.disabled = true` (optgroup が disabled の時) |
| M24 | 要素単位の `checkValidity` は host で `invalid` の発火を組み立てている | `validity_state.rs` の `native_check_validity` が `dispatch_simple_event` を直接呼ぶ (`:448-485` の範囲) |
| M25 | IBP-sandbox の C34 / C35 の文面 | `docs/plans/2026-09-ibp-sandbox-input.md:159-160` |
| M26 | (R1.1) reset の経路は 2 本で、どちらも locked for reset を持たない。`fe2r` の新しい名前は base に無い | `git grep -n -P 'locked_for_reset|LockedForReset|locked for reset' c6050081 -- crates` は 0 件、`git grep -n -P 'run_form_reset|form_reset_method|fire_reset' c6050081 -- crates` も 0 件 (対照: `git grep -n -w 'reset_form' c6050081 -- crates` は 15 件)。`native_form_reset` (`html_form_proto.rs:583-600`) は `dispatch_simple_event` で `reset` を発火して `reset_form` (`submit.rs:459`) を呼ぶ。`handle_form_reset` (`form_input.rs:293-305`) は `find_form_ancestor` → `DispatchEvent::new("reset", form_entity)` (`:298`) → `reset_form`。`reset_form` を先例として引く comment は `dialog.rs:12`、`html_dialog_proto.rs:332`、`form_input.rs:172`。test からの crate の外の呼び出しは `elidex-render` `builder/tests/input_button.rs:102` |
| M27 | (R1.2) `Vm::teardown_document` は entity を despawn せず、task の queue も捨てない | `git grep -n -w 'pending_tasks' c6050081 -- crates/script/elidex-js/src/vm/lifecycle.rs` は 0 件、同 file の `despawn` の一致は comment の 3 行だけ (対照: `git grep -n -P 'fn teardown_document' c6050081 -- …/vm/lifecycle.rs` は `:519`)。本体 (`:519-` ) は realtime の接続の close、worker の終了、wrapper と custom element の表の clear、`unbind` |
| M28 | (R1.2) constraint validation の候補の判定は 1 つの関数で、保存した `state.disabled` を先に読む | `crates/dom/elidex-form-core/src/validation/mod.rs:21` `is_constraint_validation_candidate` (`:29` `state.disabled`、`:43` `is_fieldset_disabled`)。production の読み手は `html_form_proto.rs:629` (form の validation) と `validity_state.rs:175`、`:404`、`:444`、`:466` (要素単位)。`git grep -n -c -w 'is_constraint_validation_candidate' c6050081 -- crates ':!*tests*'` は 5 file に 13 |
| M29 | (R1.2) base の requestSubmit の順は submitter の検査 → validation → `submit` → 構築 → `formdata` で、flag の読みは無い | `html_form_proto.rs:498-572` を読んだ (`run_form_check_validity` → `dispatch_submit_event` → `build_form_data_from_form` → `dispatch_formdata_event`) |
| M30 | (R1.2) select の option の list を作るのは init の 1 か所 | `git grep -n -w 'init_select_options' c6050081 -- crates ':!*tests*'` は 3 行: 定義 `select/mod.rs:227`、re-export `lib.rs:58`、呼び出し `init.rs:143` |
| M31 | (R1.2) VM の Blob の格納は `Arc<[u8]>`。Blob の構築に大きさの上限は無い | `vm/host/blob.rs:72-75` `BlobData { type_sid, bytes: Arc<[u8]> }`。`collect_blob_parts_bytes_with_endings` (`:459-`) は `webidl_sequence_to_vec` に `usize::MAX` を渡す |
| M32 | (R1.2) 「browsing context が在るか」を読むのは VM host の 1 つの関数で、engine-independent な読みは無い。fully active の述語は X36 の slice 1 (#954、`08c066d8`) の後も本体が `true` | `document_accessors.rs:52` `document_has_browsing_context` (HostData の bound な文書との比較。`git grep -n -w` は 8 行で、すべて同 file)。`git grep -n -P 'fn window_has_fully_active_document' origin/main -- …/vm/host/window.rs` は `:759` で本体は `true` のまま。#954 が足した文書の component は `elidex-ecs` `dom/mod.rs` の `DocumentVisibility` |
| M33 | (R1.2) 未 merge の `origin/dom-text-characterdata` の head は `e6f41f07` (M22 の `fe9dcf1b` から進んだ)。型のほかに reconciler と select を変える | `git diff c6050081...origin/dom-text-characterdata -- crates/dom/elidex-form/src/reconciler.rs` (`sync_child_text` を Insert / Remove / TextChange / ReplaceData で呼ぶ。textarea の `value` 属性の腕を外す)、同 `select/mod.rs` (`option_value_string` が `DomString` を返す、`refresh_ancestor_labels`) |
| M34 | (R1.2) 台帳の状態が R1.1 から変わった: PM 1715 / 1725 / 1727 の 5 つの slot は行が在る。`#11-invoker-commands`、`#11-validation-ui` はまだ無い。`well_known.rs` の label の slot は無い | `/usr/bin/grep -c -- '<ID>' project_open-defer-slots.md` が `#11-form-entry-hidden-charset`、`#11-formdata-constructor-formdata-event`、`#11-form-requestsubmit-submitter-entry`、`#11-button-type-auto-state`、`#11-input-files-idl-applicability` でそれぞれ 1。`invoker-commands`、`validation-ui`、`well-known-formdata-label`、`active_sandboxing` は 0。`XHR §4.3` は 1 (`#11-form-requestsubmit-submitter-entry` の行の「別件」の注記)。`#11-form-requestsubmit-reentrancy-guard` (`:1898`)、`#11-implicit-submission-default-button-and-field-count` (`:1792`)、`#11-form-owner-ecs-component` (`:1071`) の Re-eval は 2026-12-31。`#11-form-state-script-write-no-redraw` は `:2066`、`#11-ecs-component-write-capability` は `:1882`、`#11-cs-routing-unverified-vm-p4` は `:1960`、P1 (P1-R3 を含む) は `:693` |

確かめていないこと (R1.2 の追記): cargo は走らせていない。browsing context の無い文書の form に `requestSubmit()` が届くこと (Q4-h)
と、listener の実行中に shell の入口が走る道が無いこと (§2 FLAG × PATH) は code を読んだ見込みで、§6 F5 / F13 が確かめる。
PM 1754 / 1755 の文面は driver の brief の写しで、PM の記録を自分では読んでいない。Step 3.5 の IMP 7 件の根拠は driver が
確かめたもので、R1.2 で自分で確かめ直したのは M27-M34 と、IBP-sandbox の memo の `:69-70`、`:158-160`。

確かめていないこと: cargo は走らせていない (R1 も同じ)。PM 1715 / 1725 / 1727 の「登録が決まっていて未反映」は
driver の通知のままで、PM の記録を自分では読んでいない。X35 の PR-2 と X36 の slice 2 は未着地で、Q4-c の「同じ答え」は
2 つの plan の文面 (`2026-12-webcrypto-in-parallel-umbrella.md` の U-D4・L2・F7、
`2026-12-nested-document-visibility-changes.md` §2) と揃えたもの。D6 の「2 回入る」「別の form の control が入る」、Q1-h の「option の
無い select が空の entry を作る」は code を読んだ結果。brief の事実のうち code で確かめ直したのは §1.4 の表の
全 14 行と brief §1 (a)(b)(d)。brief §4 の「触れない」11 slot は個別に確かめていない (brief の確認のまま)。

## §10. 改訂の履歴

**R0 (`76c5f73b`) → R1** (2026-12-12)。入力: plan-review の Step 3.5 の決定 H1-H27、architect の構造 review r1
(verdict REVISE: R-1、R-2、OQ-1 / OQ-3 の答え、注 5 つ)、PM 1746 (OQ-2 / 4 / 5 の答え)。

| 入力 | 変えた § | 内容 |
|---|---|---|
| H1 (+H8) | §1.4 の表の後、Q4-b、Q4-g (新)、§2 PATH、§3、§4、§5.2、§5.3 `fe5`、§7.2 H12、§7.3 OQ-6 | activation behavior と implicit submission の判断を elidex-form の関数に。機構は `#11-element-lifecycle-hooks` (P1) に hand-off (案 (b))。script 由来の click の行 |
| H2 | Q4-b (sink の定義)、Q4-e、Q4-h (新)、§4 | fully active は engine-independent な述語 1 つ。forms flag は driver が読み、`fe4a` が先なら sink の一時の口 (消すのは N5) |
| H3 | Q4-f、§3、§5.1 `fe3`、§5.3 `fe3` | 要素単位の checkValidity / reportValidity を `fe3` に入れる |
| H4 | Q1-g、§1.6、§2 の外との交点、§3、§5.3 `fe1`、§7.2 H13、§8 M15・M16 | disabled は reconciliation の umbrella の `is_effectively_disabled`。両方向の cell |
| H5 | §1.6 (初期化の欠け)、§5.1 `fe1`、§5.3 `fe1`、§8 M14 | output を足し、`form_owner` の初期化を 1 か所に |
| H6 | Q4-c、§2 NAV (軸と交点 5 つ)、§3、§4、§5.3 `fe4b`、§6 F11 | 予約は form の entity の component、task は `pending_tasks` の variant、口は既存の 1 つ |
| H7 | §1.6 (表と段落)、§2 PRED の invariant、§7.2 H8 | form owner は仕様では状態。`resolve_form_owner` が違う 4 つの場合を facet に |
| H9 | §1.6、§7.2 H14 | textarea の slot を接点に |
| H10 | Q1-b、§4、§5.1 (経路の表)、§5.3 (`fe1-shell-click-submitter-entry`、`fe2-no-pure-collect-in-vm`) | 案 (ii): 順は変えず、`collect_entry_list` を `fe5` まで公開のまま |
| H11 | §4、§5.1 | `fe4` を `fe4a` / `fe4b` に割る。`fe2` / `fe5` は割らない |
| H12 | §1.5、§7.2 H11 | invoker commands の後退が意図どおりであること、slot の文案 |
| H13 | §1.6、§7.1、§7.2 H9 | `#11-validation-ui` は台帳に本文が無い |
| H14 | §3.1 (表)、§1.6、§2 の外との交点、§6 F9、§7.2 H15 | 再入が release で abort に届くこと、どの slice で閉じるか、CP-1 |
| H15 | §5.3 の前文、§6 (否定だった時の列) | microtask の cell の受け手。drop / ignore の道を消した |
| H16 | §7.4 `fe1` | 3 つの slot への APPEND |
| H17 | §7.2 H5、H7 | 理由・trigger・再評価日 |
| H18 | §0.1 D9・D11、§1.6、§2 EVENT × PRED、§3、§5.3 `fe1`、§7.4、§9 | 引用の修正 4 つ |
| H19 | Q1-h、§3、§5.3 `fe1`、§8 M23 | option の disabled は optgroup を見る。既存の `is_option_disabled` を読む |
| H20 | §3 の前文 | 新しい関数と step の対応を plan の §3 と docstring に |
| H21 | Q1-d、§1.6、§2 の外との交点、§8 M22 | `EntryValue::String` は DOMString の型 1 つ |
| H22 | §2 の外との交点、§6 F2、§8 M18 | tree-model の行を `tc` と `tf` に分けた |
| H23 | §7.1、§7.4 | 登録が決まっていて未反映の slot。landing は「登録済みの行を閉じる」に揃えた |
| H24 | §2 の外との交点、§5.3 `fe4a`、§7.4 `fe4a`、§8 M25 | C34 と C35 を別に書いた |
| H25 | §7.4 `fe4a`、§8 M13 | 本文の場所と pointer の補正 |
| H26 | §5.1 の制約、§8 M11 | `fe1` も `lib.rs` の判断の対象。`vm/mod.rs` は 2758 行 |
| H27 / R-2 | Q3-b、§1.6、§2 の外との交点、§7.4 `fe2` | A2c の行 |
| R-1 | Q4-c、§7.3 Q-e | 4 点の答え (H6 と同じ決定) |
| OQ-1 (architect) | Q1-e、§1.6、§4、§7.3 | 先に入れない。契約 3 つ |
| OQ-3 (architect) | Q4-e、§2 の外との交点、§7.3 | 辺は置かない。契約 4 つ。`fe4a` が先の時の出所 |
| architect の注 1・2・3 | §0、Q4-h、§7.3 Q-g | 位置の 1 行、fully active の置き場、directionality の定義は 1 つ |
| architect の注 4・5 | — | 注 4 は PM 1746 で決着。注 5 (D6 は未実行の読み、`EntryValue` と VM の型の往復、F8) は R0 に既に在る (§0.1 の末尾、§2 CONTENT × EVENT、§6 F8) |
| PM 1746 | §1.6、§7.1、§7.2、§7.3、§7.4 | OQ-2 / 4 / 5 を閉じた。文案は `handoff/l3/form-entry-list-slot-texts.md` |

**R1 (`d945a1cd`) → R1.1** (2026-12-12)。入力: PM 1751 の 2 つの決定。構造 (軸、既存の slice の切り方) は変えていない。

| 入力 | 変えた § | 内容 |
|---|---|---|
| PM 1751 の 1 (locked for reset を入れる) | Status、§0.1 D14 (新)、§1.2 Q2-e から Q2-i (新) と shell の reset の経路、Q4-b、§2 (reset との交点 6 行、外との交点の guard の行)、§3 (2 行。M は 52 から 54)、§3.1、§4 (lens)、§5.1 (`fe2r` の行、`fe5` の範囲と依存、順序、reset の経路の表)、§5.2、§5.3 (`fe2r` の 11 cell、`fe5` の 3 cell)、§6 F8・F9・F12 (新)、§7.1、§7.2 H7 (取り下げ)、§7.3 OQ-5 (a)、§7.4 `fe2r`、§8 M26 (新)、§9 | 「locked for reset」を form の entity 上の marker `LockedForReset` にし、slice `fe2r` (`fe2` の後) で `reset()` の method steps を elidex-form の `form_reset_method` に置く。shell の `handle_form_reset` は `fe5` で同じ `run_form_reset` に寄せる。slot は作らない。slice は 8 から 9 |
| PM 1751 の 2 (OQ-6) | §4 (H1 の lens の行、割れた問い)、§7.1、§7.3 (OQ-6 を決着の側へ)、§7.4 `fe5` | `#11-element-lifecycle-hooks` (P1) への facet は今 APPEND。§7.4 の landing item ではなく、`fe5` の landing に残るのは「予定」を事実に直す 1 行 |
| PM 1754 (文案の file の直し) | — (memo の外: `handoff/l3/form-entry-list-slot-texts.md` の項 1・3・6) | 項 1 は「umbrella に入れた、slot は作らない」。項 3 は base の事実と `fe1` から `fe4b` で作るものを分けた。項 6 は `event_handlers.rs` の分岐の形を base に合わせた |

**R1.1 (`635935e7`) の後の、設計を変えない commit** (R1.2 で記録した、J27)。

| commit | 内容 |
|---|---|
| `b0b6ec47` | §8 (測定) と §10 (改訂の履歴) をこの file に逐語で移した (touch-time split、PM 1751)。memo の本文は変えていない |
| `68f7ea04` | clerical: memo がまだ名指している N5 の accessor に `(planned)` を付けた (split の後)。full re-review と architect の再提出の対象の head |

**PM 1755** (2026-12-12): (A) を採る。memo は分けずに進める (行数は許容)。§5.3 の cell は、per-PR plan を書く時にその plan へ
出る。architect の再提出は `68f7ea04` で行う。

**R1.1 (`68f7ea04`) → R1.2** (2026-12-12)。入力: R1.1 の full re-review (5 軸、CRIT 0 / IMP 7 / MIN 22 / FP 1) の Step 3.5 の
決定 J1-J27、PM 1754、PM 1755。§ の見出しの構造、slice の骨格 (9 つ)、Q1-Q4 の決定、architect r1 の契約は変えていない。
design-affecting (localized) なのは J2 と J20、それに J1・J11・J21 の一部。

| 入力 | 変えた § | 内容 |
|---|---|---|
| J1 | Q1-c、Q2-b、§1.6、§2 FLAG × EVENT、§3、§3.1 (再入の表)、§5.1 (`fe2` / `fe4a` の行、段落)、§5.3 (`fe2` / `fe4a`)、§7.4 `fe2` | requestSubmit の step 2 を `fe4a` に移した。cell は `fe4a-requestsubmit-reentrant-in-formdata`。`fe2` から `fe4a` の前までは、内側の構築が null を返して再帰が止まる (`fe2-requestsubmit-in-formdata-terminates` を足した) |
| J2 | Q1-g、§1.6、§2 の外との交点、§3、§3.1、§5.1 `fe3`、§5.3 `fe3`、§7.2 H13、§7.3、§7.4 `fe3` | constraint validation の候補の判定の disabled の読みを `fe3` が `is_effectively_disabled` に替える。cell `fe3-fieldset-undisabled-candidate`。reconciliation の Slice 2 への landing item |
| J3 (+A4-2) | Q4-c の 3、§2 NAV の invariant、§3、§5.3 `fe4b-teardown-drops-plan`、§6 F11 (c)、§9 | 寿命を事実に直した (despawn は form が消える場合だけ。破棄は PR-2 の前は pipeline の置き換え)。runnable と destroy の step 5 |
| J4 (+A5-8) | §5.1 の制約、§6 F4 | F4 / F6 の答えは `fe4a` の merge の前。否定なら 3 つで待つ。直す側の slot と作り方 |
| J5 | Q4-b、Q4-e、§5.2、§7.1、§7.2 H16 (新)、§7.4 `fe4a` | 一時の口を消す義務の slot の文案 (file の項 7) |
| J6 | §2 FLAG × PATH、§5.3 `fe4a-unit-submit-while-constructing` (新)、§6 F13 (新) | `fe5-click-while-constructing` は定義せず、到達の問いを F13 に。driver の性質は unit で守る |
| J7 | §4 H10、§7.3 | (ii) の共存の区間は `fe2` から `fe5` の前まで |
| J8 | §7.1、§7.2 H10 | 受け手の slot の文案 (file の項 8) |
| J9 | Q1-d、§3.1 | `EntryValue::File` の `bytes` は Blob の storage と共有。slot は作らない |
| J10 | §4 H11 | 表を 9 slice の範囲に引き直した (`fe2r`、`fe3` の行、`fe5` の数え直し) |
| J11 | Q4-h、§5.3 `fe4a-cannot-navigate-no-browsing-context` (新)、§6 F5、§7.2 H17 (新)、§9 | browsing context の無い文書には `fe4a` が false を返す。答えない枝の受け手は B1 の plan の §5 req 5 |
| J12 | §7.4 (先頭) | `#11-form-requestsubmit-reentrancy-guard` の Re-eval の再設定 |
| J13 | Q4-f、§1.6、§7.2 H9、§7.4 `fe3` | `validationMessage` の stub は `#11-validation-ui` の facet |
| J14 | Q4-f | 移す先は既存の 2 つの判定を使う |
| J15 | §6 F14 (新) | submitter の検査を 1 つの関数にするかは `fe1` の plan |
| J16 | §7.2 H6、§7.4 `fe1` | option の list そのものも init の写し |
| J17 | Q4-c の 3 | adopt の扱い |
| J18 | Q4-g、§3、§7.3 OQ-6、§9 | DOM §2.9 の祖先の step |
| J19 | §1.4 の表、§2、§5.3 | 裸の step 番号に § を併記 |
| J20 | Q4-e (iv)、§1.6、§2 の外との交点、§5.3 (`fe4a` の 2 cell の注、`fe5` の 2 cell (新))、§7.4 `fe4a` / `fe4b` / `fe5` | C34 / C35 と A96 の義務が変わる slice は `fe5`。N5 への通知は `fe5` の landing。文案の file の項 3 を直した |
| J21 | Q2-b、§1.6、§2 の外との交点、§5.3 (構造の cell 3 つ (新)、`fe2r-single-marker-writer`)、§7.4 `fe2r` / `fe5` | 2 つの slot との接点。4 つの component の型は elidex-form の外に公開しない (Step 3.5 の「grep の構造 cell を第 1 段に」より強い形: 裁定の最終形を最初から満たす) |
| J22 | Status、§1.5、§1.6、§5.3 の前文、§7.1、§7.2 H5・H9・H11、§7.3、§7.4 | PM 1754 / 1755。登録の決まった ID で書いた |
| J23 | §1.6、§7.4 `fe1` | 2 つの slot の trigger は `fe1` で発火 |
| J24 | §7.4 `fe5` | `handle_form_reset` の読み手 |
| J25 | §2 の外との交点、§7.2 H14 | その branch の `sync_child_text` と option の値 |
| J26 | §7.3 OQ-6 | P1-R3 (B13) への参照 (文案の file の項 6 も) |
| J27 | この file の §8 (M27-M34)、§10 | split、clerical、PM 1755、R1.2 |
| 台帳の変化 (J の外) | §7.1 | PM 1715 / 1725 / 1727 の slot は R1.2 の時点で台帳に行が在る (M34) |

