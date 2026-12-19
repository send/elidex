# Form の entry list の構築と送信経路の一本化 — umbrella の記録 (測定、改訂の履歴)

`docs/plans/2026-12-form-entry-list-umbrella.md` の記録の部分を、R1.1 (`635935e7`) から**逐語で**移したもの (touch-time split、CLAUDE.md「1000-line debt」、PM 1751 / 先例 PM 1584)。設計の本文はあの memo に残る。§ の番号は memo のもの: memo の中の「§8」「M<n>」「§10」はこの file を指す。

## §8. Measurements (M1-M34 は base `c6050081`、M35-M40 は base `87e08848` で 2026-12-12 に、M41-M43 は base `5e9ec0d7` で、M44-M49 は base `4e4fe923` で、M50-M53 は base `88507838` で 2026-12-13 に、M55-M61 は base `30ef1bfa` で 2026-12-19 に測った)

R1.3 で base を `87e08848` に移した。M1-M34 の行は測った時点 (`c6050081`) のまま残してある: 今の base での値は M35 (行番号と
件数の差分)、M36-M40 (新しい測定) が正で、M11 / M13 / M22 / M33 / M34 は M35 / M38 / M39 が置き換える。
R1.4 で base を `5e9ec0d7` に移した。M1-M40 の行は測った時点のまま残してある: 今の base での行番号と型は M41 が正。
R1.5 で base を `4e4fe923` に移した。M1-M43 の行は測った時点のまま残してある: `submit.rs` と VM の `form_data.rs` の行番号は
M44 が正で、M42 の主張のうち 2 つは M48 が直す。

grep は `git grep` (`-w` か `-P`)。0 件が判定を決めるものには対照を付けた。M15 以降は R1 で足した。M26 は R1.1 で、M27-M34 は R1.2 で、M35-M40 は R1.3 で、M41-M43 は R1.4 で、M44-M49 は R1.5 で、M50-M52 は R1.6 で、M53 は R1.7 で、M54 は R1.7b で、M55-M59 は R1.8 で足した。台帳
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
| M35 | (R1.3) base を `c6050081` から `87e08848` に移した。間は 7 commit (#951、#953、#954、#955、#952、#956、#948) で、branch へは merge commit `aaa0379d` で取り込んだ (conflict なし)。7 commit が触った code の cite を引き直した結果。**行が動いたもの**: `from_tag_and_type_attr` は `lib.rs:251` (M6 の `commandfor` の comment は `:247`)。`form_owner:` は `lib.rs:480` (default) / `:903` / `:942`、`"output"` の腕は `:857-861` (M14)。reconciler の `"disabled"` の腕は `reconciler.rs:269` (M16)。`init_select_options` は定義 `select/mod.rs:228`、呼び出し `init.rs:134` (M30)。`opt.disabled = true` は `select/mod.rs:253` (M23)。**数が動いたもの**: elidex-form の生の子の読みは 10 (`fieldset.rs` 2、`label.rs` 2、`select/mod.rs` 4、`submit.rs` 2。M18 は 13)。`is_effectively_disabled` に言及する docs/plans は 6 file (M15 は 4。crates は 0 file のまま)。`document_has_browsing_context` の `-w` の一致は 7 行 (M32 は 8)。行数は `elidex-form-core` `lib.rs` 987、`submit_tests.rs` 767、`elidex-ecs` `dom/mod.rs` 1001、`dom/iframe_connection.rs` 137、shell `pipeline.rs` 969 (M11 のほかの file は同じ: `submit.rs` 543、`html_form_proto.rs` 673、`form_data.rs` 598、`event_target_dispatch.rs` 873、`event_handlers.rs` 953、`form_input.rs` 321、`tests_form_submit.rs` 250、`tests_form_data.rs` 564、`vm/mod.rs` 2758)。**`c6050081` でも合っていなかった cite を直したもの**: Enter の `handle_form_submit` の呼び出しは `event_handlers.rs:575` (memo は `:573`)、`ElidexJsEngine` の具体型は `pipeline.rs:122` (`:121`)、`push_dir_attr` は `presentational.rs:401` (`:402`)。**動いていないことを確かめたもの**: M1-M5、M7-M10、M12、M17、M19-M21、M24-M29、M31 の行番号と件数。memo が引く `submit.rs` の `:136` `:156-176` `:160` `:279` `:282` `:306` `:329-340` `:408-428` `:459`、`form_data.rs:181` `:227` `:263`、`html_form_proto.rs:462` `:498` `:583` `:612`、`form_input.rs:129` `:132` `:140` `:293` `:298`、`event_handlers.rs:150`、`radio.rs:15`、`update_steps.rs:70`、`dialog.rs:51`、`vm/mod.rs:2142`、`validation/mod.rs:21` `:29` `:43` `:177`、IBP-sandbox の memo の `:69-70` `:159-160` | `git fetch -q origin` → `git merge --no-ff origin/main`。`git log --stat c6050081..87e08848`。cite は merge の後の worktree で測った (`git diff --stat origin/main HEAD -- crates` は空 = crates は `87e08848` と同じ): `git grep -n -P 'fn <name>'`、`grep -n`、`wc -l`、M1-M30 と同じ式の `git grep -c`。`c6050081` の値は `git show c6050081:<path> \| grep -n` |
| M36 | (R1.3) #954 (`08c066d8`) が置いた文書の component と、fully active / browsing context の読みの今の形 | `elidex-ecs` `dom/mod.rs:1001` `struct DocumentVisibility(bool)` (非公開。`:536` `create_document_node` が全ての Document node に付ける。読みは `:547` `document_is_visible`、書きは `:554` `set_document_visibility` で、呼ぶのは shell の `pipeline.rs:191`、`content/navigation.rs:461`、`content/message_dispatch.rs:325` / `:334`、`content/iframe/thread.rs:78`)。`dom/iframe_connection.rs:11` `struct NavigableDocument` (非公開の marker。doc comment は「Installed by the browsing-context owner. Parser and cloned Documents stay inert」。`:16` `activate_iframe_containers` が `document_root()` の文書にだけ付ける)。`git grep -n -w -e NavigableDocument -e activate_iframe_containers -- crates ':!*tests*'` の一致は同 file と shell の `pipeline.rs:190` だけで、marker を外す code と、file の外から読む口は無い。`create_document_node` の production の呼び出しは `dom/mod.rs:517` (`create_document_root`)、`dom/template_owner.rs:112`、`dom/tree/teardown.rs:366`、`elidex-form` `inert_document.rs:119` (`parse_into_inert_document`。VM の `dom_parser.rs:296` が呼ぶ)。clone は `dom/tree_clone.rs:255` (`DocumentVisibility` だけを足す)。`createHTMLDocument` は 0 件 (`git grep -n -w 'createHTMLDocument' -- crates`。対照: 同じ式で `parseFromString` は 79 件)。VM host の `document_has_browsing_context` は `document_accessors.rs:52` で HostData の bound な文書との比較のまま、`window_has_fully_active_document` は `window.rs:759` で本体は `true` のまま (doc comment `:754` が `#11-browsing-context-state-ecs-components` を引く)。shell の文書の破棄は `teardown_document` (`elidex-shell` `lib.rs:498`。呼び出しは `content/navigation.rs:225`、`content/iframe/lifecycle.rs:152` ほか) の後に pipeline を置き換える (`content/navigation.rs:295`) | 各 `git grep -n`。`git show 08c066d8 -- crates/core/elidex-ecs/src/dom/` と `crates/shell/elidex-shell/src/document_activation.rs` を読んだ |
| M37 | (R1.3) textarea wrapping transformation の実装は無い。step 5.10 に当たる読みは API value | `git grep -n -i -P 'wrapping transformation\|"hard"\|wrap.*hard\|Wrap::Hard' -- crates ':!*tests*'` は 0 件 (対照: `git grep -n -w 'api_value' -- crates ':!*tests*'` は 13 件)。`submit.rs:426` `value: fcs.api_value()` (`collect_control_entry` の既定の腕 `:408-428`)。`wrap` は `html_textarea_proto.rs:327-328` で属性を reflect するだけ。`cols` は `FormControlState` の field (`lib.rs:390`。既定の 20 は `:956`)。台帳に行は無い: `/usr/bin/grep -c -i 'wrapping transformation\|wrap=hard\|textarea-wrap' project_open-defer-slots.md` は 0 (対照: `#11-form-navigation` は 1) |
| M38 | (R1.3) 台帳の状態。M34 から変わった所と、Re-eval の日付 | PM 1754 の登録が在る: `#11-focus-change-user-validity` の本文は `:2155` (ID だけの行 `:711` は残り、`/usr/bin/grep -c` は 2)、`#11-invoker-commands` は `:2183` (1)、`#11-validation-ui` は `:2204` (1)、`#11-element-lifecycle-hooks` への APPEND の段落は `:2220-2234` (段落の先頭に slot ID が無い)。Re-eval: `#11-form-requestsubmit-reentrancy-guard` (`:1898`)、`#11-form-validation-snapshot-before-invalid-events` (`:1899`)、`#11-form-owner-ecs-component` (`:1071`) は 2026-12-31。`#11-implicit-submission-default-button-and-field-count` (`:1792`) は見出しが「Owner を Layout → L3 に移管 (PM 1746 OQ-2 …); Re-eval-date 2027-01-15」で、行の末尾は「**Owner**: Layout. **Re-eval-date**: 2026-12-31」のまま。PM 1715 / 1725 / 1727 の 5 つ (`:2129`-`:2131`、`:2138`、`:2140`) は 2027-01-15。`#11-textarea-defaultvalue-textcontent-reconciliation` (`:344`) は open、Re-eval-date 2026-12-16 (PM 1370)、Owner DOM/ECS (L3 + DOM-Codex) で、#948 の記載は無い。`#11-dom-text-code-unit-fidelity` (`:2053`) は open、Owner DOM-Codex (PM 1630)、Re-eval 2026-12-31 で、#948 の記載は無い。`#11-browsing-context-state-ecs-components` は pointer の行 `:1155`。`well-known-formdata-label`、`active_sandboxing` は 0 のまま。`#11-microtask-checkpoint-stack-empty` は `#11-cs-routing-unverified-vm-p4` (`:1960`) の Action の中の名前だけ | `/usr/bin/grep -n -- '<ID>' project_open-defer-slots.md` と `sed -n '<行>p'` (台帳は 2236 行)。台帳は読んだだけで、書いていない |
| M39 | (R1.3) #948 (`87e08848`) の後の form の文字列の型と textarea の追従 (M22 / M33 を着地の事実で置き換える) | `FormDataEntry { name: String, value: elidex_plugin::DomString }` (`submit.rs:250-255`)、`FormControlState.value: elidex_plugin::DomString` (`elidex-form-core` `lib.rs:376`)、`SelectOption.value` も同じ型 (`:344`)。`api_value` は `elidex-form-core` `text_value.rs:15`。lossy な変換は `DomString::to_scalar` (`elidex-plugin` `dom_string.rs:104`) で、`populate_form_data_from_form` (`form_data.rs:227`) と `encode_form_urlencoded` (`submit.rs:44`) が呼ぶ。VM の code unit を保つ intern は `intern_utf16` (`vm/native_context.rs:24`。textarea の `value` getter が使う)。reconciler は `MutationEvent::Insert` / `Remove` / `TextChange` / `ReplaceData` で `sync_child_text` (`reconciler.rs:67`) を呼び、textarea は dirty なら `default_value` だけ、dirty でなければ `set_dom_value_initial` で値も子の text に合わせる。`value` 属性の腕は textarea では何もしない (`reconciler.rs:191-194`)。VM の `native_textarea_set_default_value` (`html_textarea_proto.rs:654`) は `textContent.set` を呼ぶだけになった。option の値は `option_value_string` (`select/mod.rs:78`)、label の更新は `refresh_ancestor_labels` | `reconciler.rs:1-80` と `:185-200`、`submit.rs:136-200` と `:300-433`、`form_data.rs:225-262` を読んだ。各 `git grep -n -w` |
| M40 | (R1.3) reconciliation の umbrella の着地の状態: Slice 0a / 0b は着地済み、Slice 1 は未着地 | 0a: crate `crates/dom/elidex-form-core` が在る。0b: `reconciler.rs:279` (`"checked"`)、`:330-331` (`"rows"`、`"cols"`) の腕が在る。Slice 1 は未着地: `git grep -l -w 'is_effectively_disabled' -- crates` は 0 file (対照: `is_fieldset_disabled` は 7 file)、`elidex-css` `selector/matching.rs:121` `form_element_state` が残り、`:229` で `ElementState::DISABLED` を読む。その umbrella の本文の食い違い: `docs/plans/2026-07-form-derived-state-reconciliation.md:159` (§4.1) と `:192` (§6) は `submit.rs` の読み手を Slice 1 と書き、`:225` (§8) は Slice 2 と書く。同 memo の `reconciler.rs` の行番号は古い (file は 340 行) |
| M41 | (R1.4) base を `87e08848` から `5e9ec0d7` に移した。間は 59 commit で、branch へは merge commit `5a7c2760` で取り込んだ (driver が行った)。`crates/dom/elidex-form`、`crates/dom/elidex-form-core`、`crates/core/elidex-ecs` は 43 file が変わった。**型が変わったもの** (X38 V、#996 `e4a347f6`。移行メモ `handoff/codex-lanes/dom/x38-v-shared-api-e4a347f6.md`): `Attributes::get` は `Option<&DomString>` (`elidex-ecs` `components.rs:63`)、`EcsDom::get_attribute` は `Option<DomString>`、`FormControlState.name` は `DomString` (`elidex-form-core` `lib.rs:398`)、`form_owner` は `Option<DomString>` (`:414`)、`FormDataEntry { name: DomString, value: DomString }` (`submit.rs:264-269`)、`FormSubmission::Dialog.result` は `Option<DomString>` (`submit.rs:38`)、`close_the_dialog` の result は `Option<&DomString>` (`dialog.rs:51-55`)、`find_form_by_id` の id は `&DomString` (`radio.rs:42`)。X38 K (#1003 `b8ae05a2`) も base に在る: 属性の name の key が `AttributeKey` になり (`Attributes::iter` は `(&DomString, &DomString)`、`components.rs:88`)、`reconciler.rs` の `AttributeChange` の腕は `name.as_scalar()` が `Some` の時だけ `handle_attribute_change` を呼ぶ (`:53-61`)。`populate_form_data_from_form` は name と value の両方に `to_scalar` を呼ぶ (`form_data.rs:242-243`)、`encode_form_urlencoded` も同じ (`submit.rs:49-50`)。**memo が引く行で動いたもの** (旧 → 新): `submit.rs` の `:136` → `:144` (`build_form_submission`)、`:156-176` → `:164-184` (末尾追加)、`:160` → `:168`、`:254` → `:268`、`:279` → `:295`、`:282` → `:298`、`:306` → `:322`、`:329-340` → `:339-356` (逆引き query。比較は `:350` の `fcs.form_owner.as_ref() == Some(id)`)、`:408-428` → `:427-455`、`:426` → `:452`、`:459` → `:491`。`html_form_proto.rs` の `:462` → `:468`、`:498` → `:508`、`:583` → `:590`、`:612` → `:619`、`:629` → `:636`。shell `form_input.rs` の `:129` → `:132`、`:132` → `:135`、`:140` → `:143`、`:154` → `:157`、`:172` → `:175`、`:293` → `:296`、`:298` → `:301`。`elidex-form-core` `lib.rs` の `:247` → `:251` (commandfor の comment)、`:251` → `:255` (`from_tag_and_type_attr`)、`:344` → `:348`、`:376` → `:382`、`:390` → `:396` (`cols`。既定の 20 は `:964`)、`form_owner:` は `:486` (default) / `:902` / `:947`、`"output"` の腕は `:849-853`。`html_button_proto.rs` の `:278` → `:279`、`:281` → `:282`。`reconciler.rs` の `:67` → `:71` (`sync_child_text`)、`:191-194` → `:169-172` (textarea の `value` の腕)、`:269` → `:249` (`"disabled"`)、`:279` → `:259` (`"checked"`)、`:330-331` → `:315-316` (`"rows"` / `"cols"`)。`validation/mod.rs` の `:21` → `:19`、`:29` → `:27`、`:43` → `:41`、`:177` → `:153`。`validity_state.rs` の `:175` → `:168`、`:404` → `:397`、`:444` → `:436`、`:466` → `:458`。`select/mod.rs` の `:78` → `:81`、`:228` → `:229`、`:253` → `:265`。`option_disabled.rs:8` → `:11`。`elidex-ecs` `dom/mod.rs` の `:517` → `:518`、`:536` → `:537`、`:547` → `:548`、`:554` → `:555`、`:1001` → `:949` (`DocumentVisibility`)。`inert_document.rs:119` → `:123`。`window.rs` の `:754` → `:751`、`:759` → `:756` (本体は `true` のまま)。`elidex-css` `selector/matching.rs` の `:121` → `:256` (`form_element_state`)、`:229` → `:364`。`dom_string.rs:104` → `:261` (`to_scalar`)。`html_textarea_proto.rs` の `:327-328` → `:328-329`、`:654` → `:661`。`html_dialog_proto.rs:332` → `:336`。**行数**: `elidex-form-core` `lib.rs` 996 (987)、`submit.rs` 573 (543)、`submit_tests.rs` 771 (767)、`reconciler.rs` 365 (340)、`html_form_proto.rs` 686 (673)、`event_target_dispatch.rs` 874 (873)、`form_input.rs` 324 (321)、`elidex-ecs` `dom/mod.rs` 949 (1001。#988 `18396940` が属性の生成を `dom/attribute.rs` に移した)。同じもの: `form_data.rs` 598、`event_handlers.rs` 953、`event_handlers_tests.rs` 93、`vm/mod.rs` 2758、`dom/iframe_connection.rs` 137、`pipeline.rs` 969。**動いていないことを確かめたもの**: `form_data.rs:181` `:227` `:237` `:263`、`event_handlers.rs:150` `:575`、`radio.rs:15`、`update_steps.rs:70`、`dialog.rs:12` `:51`、`vm/mod.rs:2142`、`presentational.rs:401`、`pipeline.rs:122` `:190`、`init.rs:56` `:90` `:134`、`fieldset.rs:63`、`text_value.rs:15`、`native_context.rs:24`、`dom/iframe_connection.rs:11` `:16`、`tree_clone.rs:255`、`template_owner.rs:112`、`teardown.rs:366`。`docs/plans` の IBP-sandbox、tree-model、reconciliation、B1、stack-safety-guard、webcrypto、nested-document の memo は 2 つの base の間で変わっていない。**件数** (M1-M3、M6、M15、M18、M20、M28、M32、M35 と同じ式): `collect_form_data` 19 (M1 は 20。`tests_form_submit.rs` の 1 件が無くなった)、`build_form_submission` 15、`is_submit_button` 11、`SubmitButton` の test 以外は 11 file に 22 (M6 は 23)、`is_effectively_disabled` は crates 0 file / docs/plans 6 file、`is_fieldset_disabled` は 7 file、elidex-form の生の子の読みは 10、`window_has_fully_active_document` は 4 行、`is_constraint_validation_candidate` の test 以外は 5 file に 13、`document_has_browsing_context` は 7 行、`forms_allowed` は 24、`createHTMLDocument` は 0 件、`api_value` の test 以外は 13、`reset_form` は 15。`create_document_node` の production の呼び出しは M36 の 4 つのまま (test の呼び出しが `iframe_connection.rs:101`、`document_base.rs:491`、`scripting.rs:100` に在る)。新しい名前 (`collect_entry_list`、`construct_entry_list`、`form_owned_controls`、`has_datalist_ancestor`、`EntryValue`、`LockedForReset` ほか) は crates に無い (`git grep -n -P` の一致は `form_data.rs:157` の comment の `FormDataEntryValue` だけ) | `git diff --stat 87e08848 5e9ec0d7 -- crates/dom/elidex-form crates/dom/elidex-form-core crates/core/elidex-ecs`、`git log --oneline 87e08848..5e9ec0d7`。行の対応は、`git show 87e08848:<path>` の旧い行の本文を、今の file で `/usr/bin/grep -n -F -x` して引いた (本文が変わった行は `git grep -n -P 'fn <name>'` と目視)。`git diff --stat origin/main HEAD -- crates` は空 (crates は `5e9ec0d7` と同じ)。`wc -l`。件数は M1-M35 と同じ式 |
| M42 | (R1.4) `fe1` に入れた 3 つの slot の欠陥を `5e9ec0d7` の code で確かめた | **`#11-select-single-entry-list`**: `submit.rs` の `collect_control_entry` (`:361-456`) の step 5.6 の腕は `FormControlKind::Select if fcs.multiple` (`:393`) だけで、single の select は既定の腕 (`:427-455`) に落ち、`fcs.api_value()` (`:452`) の entry を常に 1 つ作る。同じ腕の comment (`:428-433`、#1014 `a7f76416`) が slot ID と期待値を書いている。`init_select_options` (`select/mod.rs:229-307`): `parse_option` (`:309-322`) が `selected` 属性を option ごとに `opt.selected` に写し、`try_mark_selected` (`:219-226`) は最初の selected を `selected_index` にするだけで、ほかの `opt.selected` を下ろさない。`:285-295` が selectedness setting algorithm の step 6 (選択が無く `state.size <= 1` で single なら最初の disabled でない option) を行い、`:297-303` が `state.value` をその option の値にする。step 5.1.1 に当たる code は無い (同 file の `selected = false` の一致は 0 件、対照: `opt.selected = true` は `:300` に 1 件)。**`#11-form-entry-datalist-ancestor`**: `collect_control_entry` の除外の条件は `:365` の `fcs.disabled \|\| fcs.name.is_empty() \|\| !fcs.kind.is_submittable()` だけで、祖先を読まない。`git grep -n -i 'datalist' -- crates/dom/elidex-form crates/dom/elidex-form-core ':!*tests*'` の一致は `input.rs` の `list` 属性の解決 (`:721-775`)、`validation/mod.rs:14` の comment (候補の判定が datalist の祖先の規則を持たない、`#11-constraint-validation-candidate-coverage`)、`select/mod.rs:175` の comment だけで、`submit.rs` に一致は無い (対照: 同じ式が `input.rs` に一致する)。**`#11-form-disabled-submitter-entry`**: `build_form_submission` (`submit.rs:144-199`) は `:164` で `collect_form_data` を呼んだ後、`:166-184` で submitter の `FormControlState` を読み、`fcs.kind == FormControlKind::SubmitButton && !fcs.name.is_empty()` (`:168`) だけで `data.push` (`:178`) する。`fcs.disabled` も fieldset も読まない。関数の doc comment (`:139-142`、#972 `13d6de13`) が同じことを書いている。production の呼び出しは shell の `form_input.rs:157` の 1 つ。VM の経路の欠落 (D3) は別: `html_form_proto.rs:577` → `form_data.rs:263` `build_form_data_from_form` → `:237` `collect_form_data(dom, form_entity)` は submitter を引数に取らない。**共有の filter**: `FormControlKind::is_submittable` (`elidex-form-core` `lib.rs` の doc comment「Filter shared by entry construction and constraint validation」) は button の kind を含まず、`collect_control_entry` (`:365`) と `is_constraint_validation_candidate` (`validation/mod.rs:24`) が読む | `submit.rs:120-200` と `:316-456`、`select/mod.rs:215-316`、`validation/mod.rs:1-45` を読んだ。各 `git grep -n`。実行はしていない (cargo は走らせていない) |
| M43 | (R1.4) reconciliation の umbrella の memo の行と、台帳の状態 | `docs/plans/2026-07-form-derived-state-reconciliation.md` (256 行。2 つの base の間で変わっていない): §4.1 の `validation/mod.rs:29,43` の行は `:158` (Migration は「Slice 2 → collapse the manual OR onto the predicate」)、`submit.rs:353` (`collect_control_entry`) の行は `:159` (Slice 1、spec-critical)、§6 の Slice 1 の行は `:192`、Slice 2 の行は `:193` (`validation/mod.rs` の collapse を含む)、§8 の test plan の「Slice 2: `submit.rs` entry list …」は `:225`。Slice 1 は未着地のまま (`is_effectively_disabled` は crates 0 file、M41)。その memo の code の行は古い: `submit.rs:353` は base では `:365`、`validation/mod.rs:29,43` は `:27` / `:41`。**台帳** (`project_open-defer-slots.md`、2251 行。読んだだけ): `#11-form-disabled-submitter-entry` は行が在る (PM 1775、Owner L3、Re-eval 2026-12-31。`1e2db590` の行番号で書いてあり、「VM の formdata イベントで submitter が抜ける既知の欠落とは別件」と書く)。`#11-select-single-entry-list` と `#11-form-entry-datalist-ancestor` は 0 件 (対照: 同じ式で `#11-form-disabled-submitter-entry` は 1 件)。`#11-constraint-validation-candidate-coverage` は行が在る (PM 1787、Owner L3、Re-eval 2027-01-15)。`#11-select-required-placeholder-validity` は行が在る (PM 1774。「form-entry-list umbrella と reconciliation Slice 1 (PM 1767) の後に置く」)。`#11-form-owner-ecs-component` の行は `:1073`、`#11-form-navigation` の pointer の行は `:1182` に動いた (台帳は追記で行が動くので、memo は ID で引く形に直した)。roadmap の `#11-form-navigation` は `:1482` のまま | `/usr/bin/grep -n -e '<pattern>' <memo>`、`/usr/bin/grep -c -- '<ID>' project_open-defer-slots.md` |
| M44 | (R1.5) base を `5e9ec0d7` から `4e4fe923` に移した。間は 2 commit (#1016 `3f6b6b0f`、#1017 `4e4fe923`) で、branch へは merge commit `9879592a` で取り込んだ (driver が行った。`crates` は `4e4fe923` と同じ)。memo が cite する file のうち変わったのは `elidex-form` の `submit.rs` と `submit_tests.rs`、VM の `form_data.rs` と `tests_form_submit.rs`、`elidex-css` の `selector/matching.rs`。**#1017 は comment だけを変えた** (slot ID を欠けの位置に置いた): `#11-form-disabled-submitter-entry` は `submit.rs:166`、`#11-form-entry-datalist-ancestor` は `submit.rs:167` と `:365`、`submit_tests.rs:116`、`form_data.rs:219`、`tests_form_submit.rs:184`。`#11-select-single-entry-list` の comment は `submit.rs:429` から `:435` に動いた (`select/mod.rs:95`、`select/tests.rs:646` は同じ)。**memo の cite の引き直し (旧 → 新、19 個)**: `submit.rs` — `build_form_submission` の末尾追加 `:164-184` → `:164-186`、その kind の判定 `:168` → `:170`、`data.push` `:178` → `:180`、`FormDataEntry.value` `:268` → `:270`、`is_submit_button` `:295` → `:297` (本体の kind の読み `:298` → `:300`)、`collect_form_data` `:322` → `:324`、逆引き query `:339-356` → `:341-358` (比較の行 `:350` → `:352`)、`collect_control_entry` の除外の行 `:365` → `:371`、`Select if fcs.multiple` `:393` → `:399`、既定の腕 `:427-455` → `:433-461`、single の slot の comment `:429` → `:435`、`fcs.api_value()` `:452` → `:458`、`reset_form` `:491` → `:497`、file は 573 行 → 579 行。`form_data.rs` — `populate_form_data_from_form` `:227` → `:228`、`to_scalar` の 2 行 `:242-243` → `:243-244`、`build_form_data_from_form` `:263` → `:264` (`native_form_data_constructor` `:181` は同じ)。`matching.rs` (#1016) — `form_element_state` は `:256` → `:299`、`:disabled` の `ElementState::DISABLED` の読みは `:364` → `:407`、file は 814 行 (memo は行番号を引かず file 名だけを引く: Q1-g、§5.1)。M42 / M43 の中の `submit.rs` の行番号 (`:361-456`、`:365` ほか) は `5e9ec0d7` のもの | `git log --oneline 5e9ec0d7..4e4fe923`、`git diff --stat 5e9ec0d7 4e4fe923`、`git diff --quiet 4e4fe923 HEAD -- crates` (exit 0)、`git diff 5e9ec0d7 4e4fe923 -- crates/dom/elidex-form/src/submit.rs crates/script/elidex-js/src/vm/host/form_data.rs`、symbol ごとの `grep -n` (`pub fn build_form_submission`、`data.push`、`fn collect_control_entry`、`is_submittable`、`fcs.form_owner.as_ref`、`Select if`、`api_value`、`pub fn reset_form`、`#11-`)、`git show 5e9ec0d7:crates/css/elidex-css/src/selector/matching.rs \| grep -n 'fn form_element_state'` → 256 (今は 299) |
| M45 | (R1.5、A3-2) reconciliation の umbrella の memo に PM 1767 (B) の pointer を 3 行置いた。memo は 256 行 → 261 行。pointer は `:168` (§4.1 の表と `init.rs:156` の注の後)、`:200` (§6 の表の後)、`:230` (§8 の test plan の「Slice 2: `submit.rs` entry list …」の行の次の bullet)。表と本文の行は書き換えていない。pointer を足した後の行番号: §4.1 の `validation/mod.rs` の行 `:158` と `collect_control_entry` の行 `:159` は同じ、§6 の Slice 1 の行は `:192` → `:194`、Slice 2 の行は `:193` → `:195`、§8 の test plan の行は `:225` → `:229`。M43 の中のその memo の行番号は pointer を足す前のもの | `git diff --stat -- docs/plans/2026-07-form-derived-state-reconciliation.md` (5 insertions)、`grep -n 'Pointer (PM 1767' <memo>` → 168、200、230 |
| M46 | (R1.5、A5-6) 行数 (`4e4fe923`)。**source**: `elidex-form-core` `lib.rs` 996、`fieldset.rs` 117、`input.rs` 824、`validation/mod.rs` 401、`text_value.rs` (`api_value` は `:15`)。`elidex-form` `submit.rs` 579、`reconciler.rs` 365、`select/mod.rs` (`init_select_options` `:229`)。shell の `event_handlers.rs` 953、`form_input.rs` 324、`pipeline.rs` 969。VM の `event_target_dispatch.rs` 874、`html_form_proto.rs` 686、`form_data.rs` 599、`validity_state.rs` 510、`vm/mod.rs` 2758。`elidex-ecs` `dom/mod.rs` 949、`dom/iframe_connection.rs` 137。**test** (slice の cell の置き場になり得るもの): `elidex-form-core` `lib_tests.rs` 923、`validation/tests.rs` 753。`elidex-form` `reconciler_tests.rs` 966、`submit_tests.rs` 775、`select/tests.rs` 790。`elidex-css` `selector/tests/matching.rs` 950。VM の `tests_file_api.rs` 1761、`tests_dom_parser.rs` 989、`tests_html_input_proto.rs` 975、`tests_html_select_proto.rs` 953、`tests_form_data.rs` 564、`tests_validity_state.rs` 497、`tests_html_textarea_proto.rs` 493、`tests_html_form_proto.rs` 367、`tests_form_submit.rs` 251 | `wc -l` (file ごと)。880 行以上の一覧は `find crates/dom/elidex-form crates/dom/elidex-form-core crates/script/elidex-js/src/vm/tests crates/script/elidex-js/src/vm/host crates/shell/elidex-shell/src/content crates/dom/elidex-dom-api/src crates/css/elidex-css/src/selector crates/core/elidex-ecs/src/dom crates/script/elidex-script-session/src -name '*.rs' \| xargs wc -l` から取った |
| M47 | (R1.5、A5-1 / A5-2) 台帳 (`project_open-defer-slots.md`、2264 行。読んだだけ) の状態。M43 から変わった所: `#11-select-single-entry-list` は行が在る (`:2262`。PM 1807、Owner L3、Re-eval 2027-01-15。受け側を「CS の comment と L3 の form の entry-list の単位 (umbrella の Q1-h / fe1)」と書き、fe1 の補足案として「size=2、未選択 / 選択済みの value="" で FormData.has が false / true」を挙げる)。`#11-form-entry-datalist-ancestor` は行が在る (`:2263`。PM 1813、Owner L3、Re-eval 2027-01-15。対照として「datalist 外で list 属性だけが datalist を指す入力」、「共有の reset 用走査を刈り込まない」を書く)。変わっていない所: `#11-form-disabled-submitter-entry` は Re-eval 2026-12-31、`#11-select-required-placeholder-validity` は Re-eval 2026-12-31 で「form-entry-list umbrella と reconciliation Slice 1 (PM 1767) の後に置く」、`#11-constraint-validation-candidate-coverage` は Re-eval 2027-01-15。`#11-select-value-split-sot` の行に PM 1805 の facet と補正 (送信の経路: `c3b845af` の `submit.rs:393–396` の multiple の分岐が保存した `opt.disabled` を読む) が在る。PM 1822 / PM 1824 の番号は台帳にまだ出ていない (0 件。対照: 同じ式で `PM 1813` は一致する): 受け手の書き換えは pmo の反映待ち | `/usr/bin/grep -c -- '<ID>' project_open-defer-slots.md`、`/usr/bin/grep -n -- '<ID>' …`、`sed -n '<行>p'` で行を読んだ。`/usr/bin/grep -c 'PM 1824\|PM 1822' …` → 0 |
| M48 | (R1.5、A2-1 / A2-5 / A3-3) select の selectedness の書き手を `4e4fe923` で読んだ。**M42 の直し 2 つ**: (1) M42 の「`selected = false` は 0 件」は誤りで、`select/mod.rs:426` (`clear_all_selected` の中の `opt.selected = false;`) に 1 件在る。正しい主張は「`init_select_options` (`:229-306`) の中には無い」。(2) M42 の書き手の一覧は `select_option` (`:434`。`navigate_select` (`:455`) の中の `:482` が呼ぶ) を落としていた: `select_option` は `clear_all_selected` (`:424`) を通るので「高々 1 つ」を保つ。**reset**: `reset_form` (`submit.rs:497`) の doc comment (`:492-493`) が「Resetting the shared state leaves out the option selectedness and dirtiness updates for select (HTML §4.10.7, `#11-select-value-split-sot`)」と書く。`FormControlState::reset_value` (`elidex-form-core` `lib.rs:694-704`) は `value` を `default_value` に、`checked` を `default_checked` に戻すだけで、`options[]` に触れない。select の `default_value` は `from_select_element` (`lib.rs:974-991`) が設定せず、既定の空のまま。**`multiple` の付け外し**: reconciler の `"multiple"` の腕 (`reconciler.rs:260-`) は `fcs.multiple = new_value.is_some()` と Email の sanitize だけで、`options[]` に触れない。**option の entity**: `SelectOption` は `entity` を持つ (`lib.rs:344`)。base の multiple の腕は `opt.selected && !opt.disabled` (`submit.rs:405`) で、comment `:400-403` が `#11-select-value-split-sot` を引く。A2-1 の 3 つの答え (仕様 (s,a)、base (s,"")、R1.4 の `fe1` (s,b)) と A3-3 の「base 1 つ / R1.4 の `fe1` 2 つ」は code を読んだ結果で、実行していない | `grep -n 'fn \|selected = false' crates/dom/elidex-form/src/select/mod.rs`、`sed -n '229,306p'` (同)、`sed -n '486,500p' crates/dom/elidex-form/src/submit.rs`、`sed -n '686,706p;974,991p' crates/dom/elidex-form-core/src/lib.rs`、`grep -n '"multiple"' -A8 crates/dom/elidex-form/src/reconciler.rs`、`grep -n 'pub struct SelectOption' -A15 crates/dom/elidex-form-core/src/lib.rs` |
| M49 | (R1.5、A2-2 / A2-3 / A2-6) **`is_submittable`** の読み手: production は 2 つ (`validation/mod.rs:24` の `is_constraint_validation_candidate` の最初の条件、`submit.rs:371` の `collect_control_entry`)。定義は `elidex-form-core` `lib.rs:208` で、doc comment (`:203-206`) が「Filter shared by entry construction and constraint validation」と `#11-constraint-validation-candidate-coverage` を書く。test は `lib_tests.rs:436-445` (`:441-443` が button の 3 つの kind を「submittable でない」と assert する)。`is_constraint_validation_candidate` (`validation/mod.rs:19-42`) の条件の並びは `is_submittable` (`:24`) → `state.disabled` (`:27`) → Hidden → readonly → `is_fieldset_disabled` (`:41`)。それを呼ぶ production の code は VM host の `html_form_proto.rs:636` と `validity_state.rs:168`、`:397`、`:436`、`:458`。**climb の 2 つの形**: `is_fieldset_disabled` (`elidex-form-core` `fieldset.rs:46-75`) は `for _ in 0..MAX_ANCESTOR_DEPTH` で `dom.get_parent` をたどり、shadow root を見ず、tag は `t.0 == "fieldset"` で namespace を見ない。`find_option_index_in_tree` (`elidex-form` `select/mod.rs:197`) の climb (`:200-203`) は `successors(dom.get_parent(option), …)` に `.take_while(\|&node\| !dom.is_shadow_root(node))` と `.find(\|&node\| dom.is_html_namespace(node) && dom.has_tag(node, "select"))` を掛ける。`matches_datalist_with_id` (`elidex-form-core` `input.rs:762`) は tag (`eq_ignore_ascii_case("datalist")`) と `dom.is_html_namespace` を見てから id を照合する。**shell の click の gate**: `event_handlers.rs:131` の `.filter(\|fcs\| !fcs.disabled)` が kind の分岐 (`:150` の `SubmitButton` → `handle_form_submit`) の前に在る。shell の `fcs.disabled` の読みはほかに `event_handlers.rs:329`、`focus.rs:219`、`form_input.rs:23`、`ime.rs:19` / `:45`、`content/mod.rs:487` (受け手は `#11-shell-effective-disabled-predicate-adoption`) | `git grep -n -w 'is_submittable' -- crates`、`git grep -n -w 'is_constraint_validation_candidate' -- crates ':!*test*'`、`sed -n '15,50p' crates/dom/elidex-form-core/src/validation/mod.rs`、`sed -n '40,80p' crates/dom/elidex-form-core/src/fieldset.rs`、`sed -n '195,205p' crates/dom/elidex-form/src/select/mod.rs`、`git grep -n 'fcs.disabled' -- crates/shell` |
| M50 | (R1.6、A5-2 / A5-5) base を `4e4fe923` から `88507838` に移した。branch へは merge commit `e108ef0d` で取り込んだ (driver が行った)。`git diff --stat 4e4fe923 88507838 -- crates` が挙げる file は 8 つ (R1.7、B5-11 で直した: R1.6 は 7 つと書いていた。新しい `structured_clone_binding.rs` を数えていなかった): `elidex-form` の `submit.rs` (+9) と `submit_tests.rs` (+2)、VM host の `html_input_proto.rs` (+3)、`html_textarea_proto.rs` (+3)、`mod.rs` (+2)、`pending_tasks.rs`、`structured_clone.rs` (+ 新しい `structured_clone_binding.rs`)。memo が行番号で引いているのは前の 2 つだけ (後の 5 つは memo に行番号の cite が無い: `html_input_proto` / `html_textarea_proto` / `pending_tasks.rs` / `structured_clone` / `host/mod.rs` を memo で grep して 0 件。対照: 同じ式が `html_form_proto.rs` に一致する)。**`submit.rs` のずれ** (#1019 `1c9054d9` が `#11-form-entry-dirname` の comment を 2 つ足した: `:184-186` に 3 行、`:371-375` を含む 6 行): 旧 `:183` までは同じ、旧 `:184` から旧 `:366` までは +3、旧 `:367` から後は +9。引き直した cite: 末尾追加 `:164-186` → `:164-189`、`FormDataEntry.value` `:270` → `:273`、`is_submit_button` `:297` → `:300` (本体の kind の比較は `:300` → `:303`)、`collect_form_data` `:324` → `:327`、逆引き query `:341-358` → `:344-361` (比較の行 `:352` → `:355`)、datalist の ID の comment `:365` → `:368`、除外の条件 `:371` → `:380`、multiple の腕 `:399` → `:408` (`:399-410` → `:408-419`、comment `:400-403` → `:409-412`、`:405` → `:414`)、既定の腕 `:433-461` → `:442-470` (single の ID `:435` → `:444`、`api_value` `:458` → `:467`)、`reset_form` `:497` → `:506`。変わらないもの: `:166`、`:167`、`:170`、`:180` (どれも `:183` より前)。`submit_tests.rs:116` → `:118`。行数: `submit.rs` 579 → 588、`submit_tests.rs` 775 → 777。memo の中で直した所は 37 (`submit.rs` の行番号 34 と行数 1、`submit_tests.rs` の行番号 1 と行数 1)。M1-M49 の行は測った時点のまま残してある。**slot の ID の comment** (`/usr/bin/grep -rn` を `crates` に): `#11-form-entry-dirname` は `submit.rs:186` と `:375`、`#11-form-disabled-submitter-entry` は `:166`、`#11-form-entry-datalist-ancestor` は `:167`・`:368`・`submit_tests.rs:118`・VM の `form_data.rs:219`・`tests_form_submit.rs:184`、`#11-form-reset-reentrancy-lock` は `html_form_proto.rs:585`。**台帳** (読んだだけ): `#11-form-reset-reentrancy-lock` は `:2255` (PM 1791、Owner L3、Re-eval 2027-01-15)、`#11-input-reset-preserve-indeterminate` `:2256` (PM 1791)、`#11-form-elements-image-exclusion` `:2257` (PM 1793)、`#11-option-nearest-ancestor-select` `:2259` (PM 1798)、`#11-select-single-entry-list` `:2262` (受け手の記載は「umbrella の Q1-h / fe1」のまま)。`#11-form-entry-dirname` と `#11-form-urlencoded-crlf` は 0 件 (対照: 同じ式が上の ID に一致する)。`tests_html_input_proto.rs` は 975 行 |
| M51 | (R1.6、A1-1。Q4-d の根拠) **serializer と tail** (`88507838`): `encode_form_urlencoded` の定義は `elidex-form` の `submit.rs:44` (`&[FormDataEntry]` を受け、name と value に `to_scalar` → `percent_encode`。改行の正規化は無い)。shell の `form_input.rs` でそれを呼ぶのは 2 か所: `build_submission_url` の `:226` (GET は `set_query` で query を置き換える。POST は `set_fragment(None)`) と `execute_submission` の `:267` (POST の body。content-type は固定の文字列 `:278`)。`:261-266` が enctype `multipart/form-data` の時に `tracing::warn!` を出して urlencoded に落ちる (slot ID の comment は無い。text/plain の分岐は無く、同じ道)。`navigate_submission` (`:188`) が action の空を `state.pipeline.url` で埋め、`resolve_nav_url(state.pipeline.url, action)` (`app/navigation.rs:682`: `Url::join` と blocked な scheme の検査) で解く。**口**: `NavigationRequest` は `elidex-script-session` `navigation.rs:51` で、field は `url: String` と `nav_type` の 2 つ。doc が「VM は enqueue の時に文書の URL に対して解き、絶対 URL を置く」と書く。drain は shell の `app/drain_host/host.rs:211` (`take_pending_navigation` → `resolve_nav_url` → `navigate`)。**依存**: `elidex-form` の `Cargo.toml` の `[dependencies]` は plugin、ecs、form-core、dom-api、script-session、url。`elidex-script-session` の `Cargo.toml` に `elidex-form` は無い (grep 0 件。対照: 同じ file に `elidex-` の依存の行が在る)。**文書の URL**: VM の `NavigationState` の `current_url` (`vm/host/navigation.rs:106`。`set_current_url` `:206`)。`elidex-dom-api` の `GetDocumentUrl` (`char_data/document_props.rs:14`) は `"about:blank"` を返す stub。document の entity の上に在るのは `DocumentBaseUrl` (`elidex-ecs` `components.rs:133`。`create_document_root` が `about:blank` で作り、`initialize_base_url_for_document` の doc は「bind の道は fallback に `about_blank_url` を渡す」と書く)。bound な文書の `DocumentBaseUrl` が実際に何を持つかは実行して確かめていない (§6 F19 の (a))。Navigation API: `git grep -n -i 'NavigateEvent'` は `crates` で 0 件 (対照: `navigation_api` は `elidex-navigation` の session history の field に一致する) |
| M52 | (R1.6、A1-3 / PM 1837。Q-g の根拠) `Cargo.toml` の `[dependencies]` (`88507838`): `elidex-form-core` は plugin、ecs、regex、tracing、url。`elidex-css` は plugin、ecs、cssparser、custom-elements。`elidex-dom-compat` は bidi、css、ecs、plugin (`elidex-form-core` への依存は無い: `fe6` が足す)。`elidex-bidi` を依存に持つのは `elidex-dom-compat` と `elidex-text` (`git grep -n 'elidex-bidi' -- '*/Cargo.toml'`)。`push_dir_attr` は `elidex-dom-compat` `presentational.rs:401` で、`auto` の枝 (`:405-413`) は `collect_descendant_text` と `first_strong_direction` を呼ぶ。architect の裁定 r1 の本文 (`handoff/architect/rulings/2026-12-13-directionality-definition-placement.md`) を読んだ。裁定が「確かめていない」と書く 2 点 (slot の割り当ての component の crate、`elidex-css` → `elidex-form-core` が循環を作らないこと) は本 memo でも確かめていない (§6 F7)。**他の事実** (R1.6 で引いたもの): reconciler の `"form"` の腕は `reconciler.rs:243` (`fcs.form_owner = new_value.cloned()`、kind を見ない)。`candidate_button_not_submittable` は `validation/tests.rs:744`。`is_submit_button` の re-export は `elidex-form` `lib.rs:64-66`。`form.length` の getter の comment は `html_form_proto.rs:423-424`。`reset_form` の doc comment (`submit.rs:494-505`) は「buttons のような non-resettable な kind も訪れる」と書く |
| M53 | (R1.7。G1-G9 の根拠。`88507838`、2026-12-13。code は `git show 88507838:<path>` で、仕様は `.claude/tools/webref` で読んだ) **(1) 口の drain は 2 つ**: thread-mode は shell の `content/drain_host.rs:278-297` (`take_pending_navigation` → suppress なら `:281-283` で捨てる → `resolve_nav_url` `:284` → `handle_navigate(self, &target_url, cursor_op, None)` `:296`)。`handle_navigate` は `content/navigation.rs:50` で `request: Option<elidex_net::Request>` を受け、`:77` の `request.is_none()` が same-document の道の条件 (comment `:68-69` は「navigate step 15」と引く)。app-mode は `app/drain_host/host.rs:209-228` (`resolve_nav_url` `:218` → suppress なら `deferred_navigation = Some((target_url, nav_req.nav_type))` `:223` → `self.navigate(&target_url, nav_req.nav_type)` `:226`)。`deferred_navigation` の型は `app/mod.rs:280` の `Option<(url::Url, NavigationType)>`。`navigate` は `app/navigation.rs:40` (`(&mut self, url, nav_type)`。comment `:46-48` が「step 15」「App-mode is GET-only (no documentResource — that step-15 conjunct is vacuous)」と書く)、load は `load_url_into_pipeline(url)` (`:68`、定義 `:285`)。reinstate は `app/drain_host/mod.rs:496` の `reinstate_deferred_navigation` で、`:543-544` が `(url, nav_type)` を取り出して `navigate` する。`elidex-navigation` `navigation.rs:527-542` の `classify_navigation` の doc も「step 15」。**仕様**: `body html navigate` の step 15 は「navigation must be a replace → historyHandling を replace に」、step 16 が「documentResource is null / response is null / URL が fragment を除いて等しい / fragment が non-null」の 4 条件、step 21 は ongoing navigation の設定のまま。**(2) step 12 / 17 と URL の式**: `elidex-form` `submit.rs:194-196` は `submit_button_attr(dom, submitter, "formaction").filter(|fa| !fa.is_empty()).map_or(attrs.action, …)` (空の `formaction` を捨てる)。`read_form_attrs` の enctype は `:115-119` で form の属性の生の文字列 (既定 `"application/x-www-form-urlencoded"`)、submitter の `formenctype` の読みは無い。shell の `form_input.rs`: `navigate_submission` `:188-212` (空の action を `pipeline.url` で埋め、なお空なら return `:206-208`)、`build_submission_url` `:219-243` (`resolve_nav_url(state.pipeline.url.as_ref(), action)` `:225`、GET は `set_query(if encoded.is_empty() { None } else { Some(&encoded) })` `:231-235`、POST は `set_fragment(None)` `:239-240`)、`execute_submission` `:246-290` (multipart の warn `:261-266`、POST の `elidex_net::Request` `:273-282`、`handle_navigate(.., Some(request))` `:283-288`)。**仕様**: `body html form-submission-algorithm` の step 12-17 と step 26 の表 (行は http / https / ftp / javascript / data / mailto)、Mutate action URL (「Set parsed action's query component to query」)、Submit as entity body (fragment を落とす step は無い)。`body html concept-fs-action`、`body html attr-fs-enctype` (§4.10.19.6)。`body html encoding-parsing-a-url` (§2.4.2)、`body html document-base-url` (§2.4.3)。**(3) 文書の URL と base URL**: VM の `current_url` は `vm/host/navigation.rs:106` (`pub(crate) current_url: Url`。R1.6 の Step 4.5 の Axis 2 が引いた `engine.rs:571-572` は window の entity の doc comment で、この field ではない)。`DocumentBaseUrl` は `elidex-ecs` `components.rs:133`。`elidex-dom-api` `element/document_base.rs`: `compute_frozen_url` `:41-47` (`fallback.join(href)` が失敗すれば fallback)、`document_base_url` `:58-63`、`recompute_document_base` `:134-163`、doc comment `:112-119` (「The live-page BaseUrlMaintainer arms pass about_blank_url (the page document's URL is tracked elsewhere)」)。`GetDocumentUrl` は `char_data/document_props.rs:13-30` (固定の `about:blank`)、`document.characterSet` は `:119` (固定の `UTF-8`)。相対の `<base href>` の frozen URL が `about:blank` になることは式を読んだ結果で、実行していない (§6 F19 の (a))。**台帳の `#11-document-base-url`** (`:664`、Owner Layout、Re-eval 2027-01-31) の本文を読んだ: gap に「§2.4.3's document base URL is not one fact every reader reads: its fallback is about:blank」「without the document encoding」と在り、読み手の seed の grep に `resolve_nav_url(` が入っている (base の `form_input.rs:225` が当たる)。**(4) serializer**: VM host の `url_search_params.rs:725-731` の `serialize_pairs` は `url::form_urlencoded::Serializer` を呼び、呼ぶのは `:545` と `:748`。`multipart.rs:56` の `pub(super) fn encode(vm, entries) -> (Vec<u8>, String)`、呼ぶのは `request_response/body_init.rs:122`。`heading url 5.2` = application/x-www-form-urlencoded serializing。**(5) CS の commit**: `git show --stat 75d0db85` は `submit.rs` (13 行の変更) と `submit_tests.rs` (2 行の変更) で、2 file の合計が +9 / -6。`submit.rs` の正味は +3 行 (doc comment に 5 行足し、5 行を 3 行に替える)。`submit.rs` の hunk は `:40-66` の範囲 (`encode_form_urlencoded` の doc comment に 5 行足し、`percent_encode` の doc comment 5 行を 3 行に替える)。含む branch は `cs-urlencoded-crlf-cites` だけ (`git branch -a --contains`)。**(6) token**: `git grep -c pending_tasks 88507838 -- crates/script/elidex-js/src/vm/lifecycle.rs` は 0 (対照: 同じ式が `vm/mod.rs` で 3)。`Vm::unbind` は `vm/lifecycle.rs:15`。「unbind が `pending_tasks` を捨てない」は、この 0 件と Axis 2 の指摘によるもので、`HostData::unbind` の本体は読んでいない (§6 F11)。**(7) `is_listed` の核**: `FormControlState::from_element(tag: &str, attrs: &Attributes)` は `elidex-form-core` `lib.rs:843-864` (input / button / textarea / select / output / meter / progress の腕。fieldset と object は `_ => None`)。`resolve_form_owner` は `elidex-form` `radio.rs:15-30` (`FormControlState` の `form_owner` が `Some` なら `find_form_by_id`、そうでなければ `find_form_ancestor`)。**(8) `NavigationRequest` の struct literal**: VM host の `location.rs:121-124`、`:268-271`、`window_dialogs.rs:236-239` の 3 つ。**(9) 行数**: `elidex-form-core` `lib.rs` 996、`elidex-dom-compat` `presentational.rs` 914、shell の `app/mod.rs` 898、`app/navigation.rs` 693、`app/drain_host/mod.rs` 647、`app/drain_host/host.rs` 358、`content/drain_host.rs` 355、`content/navigation.rs` 768、`content/form_input.rs` 324、VM host の `url_search_params.rs` 790、`multipart.rs` 316。**(10) 台帳の行** (`project_open-defer-slots.md`、mtime 2026-12-13 04:18。`/usr/bin/grep -n` で ID ごとに確かめた): `#11-form-entry-dirname` `:2266` (PM 1821、Re-eval 2027-01-15。「受け先: 未着地の form-entry-list plan ではなくこの slot (PM 1807 の先例)」)、`#11-form-urlencoded-crlf` `:2270` (PM 1832、Re-eval 2027-01-15。「受け手は umbrella の後の L3 の単位 (serializer を移した先、PM 1836 (5))」)、`#11-select-single-entry-list` `:2262` (Re-eval 2027-01-31 (PM 1836 (3))、Trigger つき、受け側は select の単位)、`#11-select-value-split-sot` `:337` (Re-eval 2027-01-31 (PM 1836 (3)))、その facet の行 `:339` (「PM 1822 を PM 1824 で書き換え・PM 1836 (4) で除去した形」)、`#11-select-required-placeholder-validity` `:2243` と `#11-form-disabled-submitter-entry` `:2244` (どちらも Re-eval 2027-01-15 (PM 1824))、`#11-form-reset-reentrancy-lock` `:2255`、`#11-form-state-script-write-no-redraw` `:2068` (Re-eval 2026-12-31)。**(11) その他**: `EcsDom::assigned_nodes` は `elidex-ecs` `dom/slot/mod.rs:222` (`pub fn`)。`push_dir_attr` は `presentational.rs:401`。`body html selectedness-setting-algorithm` の step 5.1 / 5.2 / 6、`body html bidi-rendering` (§15.3.5) の `[dir]:dir(rtl), bdi:dir(rtl) { direction: rtl; }`、`body html form-associated-element`、`body html reset-the-form-owner` の step 3。**PM 1842 は PM の記録で確かめられていない**: `PORTFOLIO-2026-10-26.md` の末尾は「Next decision: 1837」で、`/usr/bin/grep -c 1842` は 0 (対照: 同じ式の `1836` は 2)。本 memo の PM 1842 の 7 項は、R1.7 の作業中に driver から届いた message の写しである |
| M54 | (R1.7b、2026-12-19) base を `88507838` から `30ef1bfa` に移した (merge `0c0e43d0`)。`git diff 88507838 30ef1bfa -- crates` の行の対応を difflib で作り、memo の cite のうち対応が動いたものを引き直した: `elidex-form` の `submit.rs` (#1021 `207d83d1`、正味 +3。`encode_form_urlencoded` は `:49`)、VM の `vm/mod.rs:2140`、shell の `app/drain_host/mod.rs` (`:490`、`:537-538`) と `app/navigation.rs` (`:284`)。送信の経路に触れた差分は comment だけ (#1021、#1023 `c756ffa1`: navigate の同じ条件の cite を step 16 に直した)。台帳や他の memo の本文からの引用と、`.rs` 以外の file の行番号は対象外。M1-M53 の行番号はそれぞれの base のもので、書き換えていない |
| M55 | (R1.8。Q4-d の表の根拠。仕様は `.claude/tools/webref`、2026-12-19) **§4.10.22.3 の step と入力** | `body html concept-form-submit` で step 1-26 と plan to navigate を読み、入力を step ごとに並べた。script を走らせる step は 5.4 (interactively validate)、5.6 (`submit` の発火)、7 (constructing the entry list)。step 3「Let form document be form's node document」、step 13「let action be the URL of the form document」、step 14「encoding-parsing a URL given action, relative to submitter's node document」、plan to navigate の task の step 2「Navigate targetNavigable to url using the form element's node document」。合わせて引いたもの: `body html cannot-navigate` (2 条件)、`body html concept-fs-method` / `concept-fs-action` / `concept-fs-enctype` / `concept-fs-novalidate`、`body html encoding-parsing-a-url` (step 2 encoding、step 4 baseURL)、`dfn html "URL and history update steps"` → §7.4.4、`body html url-and-history-update-steps` (step 9「Set the URL given document to newURL」)、`heading dom 4.5` と `body dom concept-document-url` (URL の既定値は "about:blank")、`body html navigate` (step 15 / 16 / 20 / 21 の番号)、`heading html 4.10.19.6` / `7.4.4` / `2.4.2` / `7.4.2.2`。**R1.7c の設計が表の規則を破っていた行**: step 13 と step 14 (文書の URL を入口が呼び出しの前に読んで引数で渡していた。step 5.6 / 7 の listener の `pushState` が入らない) と、旧経路の同じ読み (M56)。ほかの行 (step 1-12、15-17、26、plan、task) は R1.7c の設計でもその step で読んでいた。step 14 の「submitter の node document」は時点ではなく文書の同一性の差で、`#11-document-base-url` の gap に含めた |
| M56 | (R1.8) **文書の URL の持ち主と、旧経路の読み** (`git show 30ef1bfa:<path>`) | VM の `history.rs:239` `ctx.vm.navigation.current_url = new_url;` (`pushState` / `replaceState` が同期に書く。comment は §7.4.4 を引く)。`vm/host/navigation.rs:106` の field `current_url: Url`、`:188-190` の `new()` は `parse_about_blank()`、`:206-207` の `set_current_url(None)` は about:blank。trait の `current_url()` は `elidex-script-session` `engine.rs:375` (doc comment: always `Some`)。shell の `form_input.rs`: `:135` sandbox、`:143-145` `submit` の dispatch、`:156-157` `build_form_submission`、`:196-208` 空の action を `state.pipeline.url` で埋める、`:225` `resolve_nav_url(state.pipeline.url.as_ref(), action)`。どちらの読みも dispatch の後だが、読むのは shell の写しである。`pipeline.rs:242-243` は `current_url` が `Some` の時だけ engine の URL を書き、`:623` / `:708` の pipeline は `url: None`。`pipeline.url` と engine の URL を書く所 (`git grep -n -E 'set_current_url\(\|pipeline\.url = ' 30ef1bfa -- crates/shell/elidex-shell/src ':!*test*'`): `app/navigation.rs:135` / `:139`、`:348`、`:637` / `:664`、`content/navigation.rs:354`、`:432` / `:433`、`:725` / `:740`、`pipeline.rs:243`。組になっているかは行の並びで見ただけで、各関数は読んでいない (§6 F19 の (c))。**R1.9 の訂正**: 組になっているのは same-document の 4 組だけで、`app/navigation.rs:348` と `content/navigation.rs:354` は組でなく、cross-document の commit の後に要求した URL で engine の URL を上書きする所だった (M60)。`resolve_nav_url` は `app/navigation.rs:681` (`BLOCKED_NAV_SCHEMES` は `:675`: javascript、vbscript)。`dispatch_event` が `pipeline.url` を更新しないことは読んでいない (cell `fe4b-legacy-path-document-url-after-submit-listener` の「base は red の見込み」) |
| M57 | (R1.8) **口を drain する所** (`30ef1bfa`) | `git grep -n 'take_pending_navigation' 30ef1bfa -- crates ':!*test*'`: shell の呼び出しは `app/drain_host/host.rs:211` (`interactive.pipeline.runtime`) と `content/drain_host.rs:278` (`self.pipeline.runtime`) の 2 つ (ほかは定義と doc comment)。`git grep -n -E 'take_pending_\|drain_host\|DrainHost\|pending_navigation' 30ef1bfa -- crates/shell/elidex-shell/src/content/iframe` は `take_pending_parent_messages` の 3 行 (`mod.rs:120` の doc comment、`mod.rs:176`、`thread.rs:164`) だけ: iframe の child の pipeline の口は drain されない (対照: 同じ式が `take_pending_parent_messages` に一致している)。`git grep -n -E 'handle_form_submit\|handle_click\(' 30ef1bfa -- crates/shell/elidex-shell/src` に `content/iframe/` の行は無い (対照: `content/event_handlers.rs:151`、`:575`)。`try_route_click_to_iframe` (`event_handlers.rs:780`) の in-process の腕 (`:847-869`) は child の pipeline に mouse の event を dispatch する (読んだのはこの範囲まで。その後の行と OOP の腕は読んでいない)。台帳の `#11-browsing-context-model-window-open-postmessage`: `:686` (APPEND の本文)、`:1094` (pointer)、`:206` (RE-TAG → OOP-iframe / multi-doc) |
| M58 | (R1.8) **app-mode の load の道と reinstate** (`30ef1bfa`) | `elidex-navigation` `loader.rs:190-194` `pub fn load_document(url, network_handle, request: Option<elidex_net::Request>)` (doc comment: 「When `request` is `Some`, that request is sent instead of a default GET. This enables POST form submissions.」)。呼び出し (`git grep -n 'load_document(' 30ef1bfa -- crates/shell ':!*test*'`): `app/navigation.rs:294` (`None`)、`content/navigation.rs:216` (`request`)、`content/iframe/load.rs:136`、`content/mod.rs:658`、`document_activation.rs:67` (どれも `None`)。`app/navigation.rs:40` `navigate(&mut self, url, nav_type)`、`:47` の comment「App-mode is GET-only」。`app/mod.rs:280` `deferred_navigation: Option<(url::Url, NavigationType)>` と、その上の doc comment (「provably `None` at every iteration boundary」)。`app/drain_host/host.rs:209-228`、`app/drain_host/mod.rs:490` / `:537`。先例の test `app_failed_traversal_reinstates_the_superseded_navigation` は `app_history_drain_tests.rs:225` (`seed_cross_document_pair` と `history.back(); location.assign('#b');`)。直後の `app_failed_traversal_load_leaves_cursor_unmoved` が「cross-document の load は disconnected な harness で失敗し、cursor が動かない」を pin している |
| M59 | (R1.8) **文書の URL の home と裁定の日付** (台帳 `project_open-defer-slots.md`、2274 行。`sed -n '656,666p'` で読んだ) | `:658` (閉じた `#11-document-url-real-navigation` の rev-61 の本文): 「the slot's own plan decides the URL's home (document component vs the 2026-06-11 ruling "current_url per-VM until B1")」。`:664` は `#11-document-base-url` の OPENED 2026-09-30 の行。`:665`: 「PM 339: the user chose (A), so the document URL's home is this program's plan」。`:666` (C1-pre の append): 「a Document's URL … is stored for no Document」(clone した文書や DOMParser の文書の URL が page の URL になる欠陥)。「2026-09-28 の (iv) は 2026-06-11 の裁定の再述」は driver の `step35-R17.md` の H2 の記述で、裁定の原文は読んでいない |
| M60 | (R1.9。D-1 / D-2 の根拠。`30ef1bfa`、2026-12-19。`git show 30ef1bfa:<path>` と `git grep` で読んだ。実行はしていない) **`current_url` が文書の URL と違う 2 つの場合と、commit の所** | **(1) load された文書の URL**: `elidex-navigation` `loader.rs:315` `url: response.url` (`LoadedDocument`)。shell の `pipeline.rs:243` `runtime.set_current_url(Some(url.clone()))`、`:906` `url: Some(url)` (`pipeline.url`)。**(2) cross-document の commit の上書き**: `content/navigation.rs:354` `state.pipeline.runtime.set_current_url(Some(url.clone()))` (`handle_navigate` の load の `Ok` の枝。`url` は要求した URL。同じ枝の `HistoryCursorOp::Push => state.nav_controller.push(url.clone())` と `:370` の `state.notify_navigation(url)` も同じ値)。`app/navigation.rs:348` (`load_url_into_pipeline` の `Ok` の枝。`:354` `interactive.chrome.set_url(url)`)。どちらの所も `pipeline.url` は書かない: `git grep -n -E 'set_current_url\(\|pipeline\.url = \|url: Some\(' 30ef1bfa -- crates/shell ':!*test*'` は 12 行で、`pipeline.url = ` は same-document の 4 行 (`app/navigation.rs:135`、`:637`、`content/navigation.rs:432`、`:725`) だけ。**(3) load を呼ぶ所** (`git grep -n 'load_document(' 30ef1bfa -- crates/shell ':!*test*'`): `app/navigation.rs:294`、`content/navigation.rs:216`、`content/mod.rs:658` (thread-mode の最初の load。`:680` `build_pipeline_from_loaded`、`:720` `state.notify_navigation(url)`。この道に `set_current_url` の上書きは無い)、`content/iframe/load.rs:136`、`document_activation.rs:67` (`build_url_with_handle`)。`load_url_into_pipeline` (`app/navigation.rs:284`) を呼ぶのは `:68` と `:264`。**(4) same-document の書き手**: `same_document_step` (`app/navigation.rs:135` と `:139`、`content/navigation.rs:432-433`) と `pushState` の適用 (`app/navigation.rs:637` と `:664`、`content/navigation.rs:725` と `:740`) は、2 つの値を同じ URL で書く。**(5) script の fragment navigation**: VM の `location.rs:120` の `set_location` は `enqueue_navigation` を呼ぶだけで、doc comment (`:115-119`) が「Enqueue-only … leaving `current_url` unchanged until the shell commits it via `set_current_url`」と書く。**(6) redirect と fragment**: `elidex-net` `redirect.rs:166` `resolve_next_url`。`git grep -n -E 'fn resolve_next_url\|fragment' 30ef1bfa -- crates/net/elidex-net/src/redirect.rs` は定義の 1 行だけを返す (同じ式の中の対照が当たり、`fragment` は 0 件)。**(7) 旧経路の step 13 の読み**: `form_input.rs:188` `fn navigate_submission`、`:196-205` が空の action を `state` / `.pipeline` / `.url` (`:197-199`、行が分かれている) で埋める。`git grep -n 'navigate_submission' 30ef1bfa -- crates/shell` は `:168` と `:188`。**(8) 仕様** (`.claude/tools/webref`): `body html navigate` の step 16 と 21、`body html navigate-fragid` の step 13-14、`body html create-navigation-params-by-fetching` の step 21 の中の 14 / 21 / 22、`body fetch concept-response-location-url` の step 4 (memo の §9 の R1.9 の 4 行)。**(9) cell の数** (R1.9 の編集の後。§5.3 の表の行を slice の接頭辞で数えた): `fe0` 9、`fe1` 42、`fe2` 14、`fe2r` 11、`fe3` 9、`fe4a` 20、`fe4b` 39 (R1.8 は 36)、`fe5` 26、`fe6` 12、`fe7` 9。**読んでいないもの**: thread-mode の最初の load と app-mode の `navigate` / traversal が history の entry に書く URL、`build_url_with_handle` と iframe の load の後の書き手、click の経路が redirect の後に実際に load された文書の URL で解くこと (行を読んだだけ)、D-1 の「origin は影響を受けない」(`pipeline.rs:248`)。commit の所の正の一覧は redirect の PR の plan が持つ |
| M61 | (R1.10。E-1 から E-6 と PM 1879 の根拠。`30ef1bfa`、2026-12-19。`git grep` と `git show 30ef1bfa:<path>` で読んだ。実行はしていない) **口の書き手、shell が step 16 を決める所、thread-mode の commit の順** | **(1) 口の書き手**: `git grep -n 'enqueue_navigation(' 30ef1bfa -- crates ':!*test*'` は 4 行: 定義 `vm/host/navigation.rs:214` と、呼び出し `vm/host/location.rs:121`、`:268`、`vm/host/window_dialogs.rs:236` (裁定の「production の呼び出しは 3 か所」と同じ)。**(2) shell が step 16 を決める所**: `git grep -n -E 'fn classify_navigation\|classify_navigation\(' 30ef1bfa -- crates ':!*test*'` は 4 行: 定義 `elidex-navigation` `navigation.rs:546`、`app/navigation.rs:59` (`navigate` (`:40`) の中、`nav_type != Reload` の時。`:47` の comment「App-mode is GET-only (no `documentResource` — that step-16 conjunct is vacuous)」)、`content/navigation.rs:81` (`handle_navigate` の `:77` `if request.is_none()` の中の `HistoryCursorOp::Push` の腕。`:69` の comment が `request.is_none()` = documentResource is null と書く)、`content/message_dispatch.rs:117` (`BrowserToContent::Navigate` = address bar。unload を発火するかの判定で、shell が起点)。app-mode の `navigate` と thread-mode の `handle_navigate` は、drain した要求と shell が起点の navigation の両方が通る関数である (どの呼び出しが drain の分かは、drain の 2 か所 (M57) のほかは読んでいない)。**(3) thread-mode の commit の順** (`content/navigation.rs`、`git show … \| grep -n`): `:300` `state.pipeline.run_initial_scripts()`、`:354` `state.pipeline.runtime.set_current_url(Some(url.clone()))` (要求した URL)、`:364` `super::iframe::scan_initial_iframes(state)` (E-2 の行番号と一致)。**(4) 仕様** (`.claude/tools/webref`): `body html navigate` の step 14 / 16 / 21、`body html navigate-fragid` の step 1-18 と `body html finalize-a-same-document-navigation`、`body html plan-to-navigate`、`body html submit-mutate-action`、`body html concept-form-submit` の step 12-14 と 22-26、`heading html 7.4.2.2` / `7.4.2.3.3` / `4.10.22.3` (memo の §9 の R1.10 の 4 行)。**(5) cell の数** (R1.10 の編集の後。§5.3 の表の行を slice の接頭辞で数えた): `fe0` 9、`fe1` 42、`fe2` 14、`fe2r` 11、`fe3` 9、`fe4a` 20、`fe4b` 42 (R1.9 は 39)、`fe5` 26、`fe6` 12、`fe7` 9。合計 194。**読んでいないもの / 伝聞**: E-3 が挙げる欠けた commit の所 (`app/navigation.rs:77-78` の push / replace、`:84` と `traverse_to`、`content/mod.rs:695`、`content/navigation.rs:342-352` の traversal / reload の entry の URL、`pipeline.rs:806` と `iframe/load.rs:97`、`iframe/thread.rs:303`) は driver の `step35-R19.md` の記述で、自分では読んでいない (一覧の home は redirect の PR の plan)。「redirect の branch が `:354` の上書きを消す」も同じ file による (branch は読んでいない)。裁定が「確かめたもの」に挙げる `elidex-script-session/src/navigation.rs:1-75`、`vm/host/navigation.rs:190-222`、`vm/host/location.rs:96-132`、`elidex-navigation/src/navigation.rs:512-556` の本体は読んでいない (裁定による)。先例の test `app_history_drain_tests.rs:229` の fixture (E-4) は M58 の記録と `step35-R19.md` による。`dependency-order.md` の v63 / X43、台帳、PM 1879 の記録そのものは読んでいない (裁定の「処分の記録」と `step35-R19.md` による) |

確かめていないこと (R1.5 の追記): cargo は走らせていない。PM 1824 (問1、問2、H11 の数え方) と PM 1822 の文面は driver の brief の
写しで、PM の記録そのものは読んでいない (台帳にもまだ出ていない: M47)。Step 4.5 の 3 軸の指摘は driver が書き写した file
(`s45-R14-axis-{2,3,5}.md`) で読み、reviewer の生の報告は読んでいない。指摘の根拠のうち自分で code で確かめ直したのは M44、
M48、M49 に書いたもの。A2-1 と A3-3 の「R1.4 の `fe1` ならこうなる」は code を読んだ推定で、実行していない。X38 K が着地済みで
DOM-Codex の今の単位が `reconciler.rs` に触れないこと (§5.1) は、前半は M41 (#1003 が base に在る)、後半は driver の brief
(PM が確かめた) のまま。select の作業の単位の plan は repo に無い。textarea の `tooLong` を test で作れるか
(`fe7-wrap-validation-uses-api-value`) は確かめていない。multiple の select で、init の後に select から外した option の entry が
`fe1` の後に残る場合 (§3.1) は code を読んだ推定。merge commit `9879592a` は driver が作ったもので、crates が `4e4fe923` と同じで
あることだけを確かめた。

確かめていないこと (R1.4 の追記): cargo は走らせていない。D16 / D17 と Q1-h の「`selected` 属性を 2 つ持つ single の select が
base で最初の値を送る」は code を読んだ結果で、実行していない。PM 1767 / 1774 / 1775 / 1787 / 1807 / 1813 の文面は driver の
brief と台帳の行 (在るもの) で読み、PM の記録そのものは読んでいない: `#11-select-single-entry-list` (PM 1807) と
`#11-form-entry-datalist-ancestor` (PM 1813) は台帳に行が無く、slot の完了条件の文面を確かめていない (前者は code の comment、
後者は driver の brief の 1 文に依った)。DOM-Codex の次の単位が X38 K であること (§5.1) は driver の brief のままで、#1003 が
base に在ることとの関係 (続きの単位が在るか) は確かめていない。`fcs.selected_index` / `fcs.value` の読み手 (§6 F17) は
数えていない。reconciliation の Slice 1 の plan は repo に無い。merge commit `5a7c2760` は driver が作ったもので、crates が
`5e9ec0d7` と同じであることだけを確かめた。

確かめていないこと (R1.3 の追記): cargo は走らせていない。D15 (textarea の wrapping transformation が無い) と、Q1-g の
「Slice 1 と `fe3` の間の窓」は code と仕様を読んだ結果で、実行していない。#954 の `NavigableDocument` を fully active の
事実に使えるか (§6 F5 の (a)) は読んだ見込みで、architect に確かめていない。L1-L14 の決定の文面 (`step45-R12.md`) と 3 軸の
生の指摘は自分で読んだ。PM 1754 で登録された台帳の行は自分で読んだ (M38)。reconciliation の Slice 1 の plan は repo に
無く、その着地の見込みは確かめていない。§7.4 の Re-eval の案の日付 (2027-01-15) は、slice の着地の日程から導いたものでは
ない (日程は memo に無い): 台帳の同じ時期の行の日付に揃えた。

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

**R1.2 (`acb900aa`) → R1.3** (2026-12-12)。入力: R1.2 の Step 4.5 (focused、Axes 2 / 3 / 5。前の指摘は A2 4/4、A3 10/10、A5 10/10 が
closed、新しい指摘は IMP 2 / MIN 17) の決定 L1-L14 (`step45-R12.md`) と、base の移動。§ の見出しの構造、slice の骨格 (9 つ)、
Q1-Q4 の決定、architect r1 の契約、PM 1739 / 1746 / 1751 / 1754 / 1755 の決定は変えていない。design-affecting なのは
L1 (順序の辺) と base の移動 (Q1-d、Q4-h / F5、H14)。

| 入力 | 変えた § | 内容 |
|---|---|---|
| L8 (base の移動) | Status、§0.1 D13、Q1-d、Q1-g、§1.4 の表、Q4-h、§1.6 (textarea、code-unit-fidelity の行)、§2 の外との交点、§5.1 の制約 (1000 行)、§6 F7・F8・F16 (新)、§7.2 H14、この file の §8 M35・M36・M39・M40 | merge commit `aaa0379d` で `87e08848` を取り込み、base を移した。DomString は base に在る型として書いた。H14 の前提 (textarea が子の text に追従しない) は無くなった。cite の引き直しは M35 |
| L1 | Q1-g、§1.6、§2 PRED と外との交点、§3 (2 行)、§4 (lens)、§5.1 (`fe1` の依存、順序)、§5.2、§5.3 (`fe1-disabled-pseudo-entry-agree` (新)、`fe3-fieldset-undisabled-candidate`、`fe1` の表の後の段落)、§7.3、§7.4 (「reconciliation の Slice 1」の項 (新)、`fe1`) | 「先に着地した方が述語を作る」を削り、辺 reconciliation の Slice 1 → `fe1` を置いた。候補の判定は `fe3` が替える (束ねの条件は Slice 1 が着地済み)。Slice 1 と `fe3` の間の窓を書いた。reconciliation の memo の食い違い (M-7) は Slice 1 の plan の landing item |
| L2 | §4 H11 | 数え方の規則 6 つと、全 slice (9 つ + 参考の R0 `fe4`) の表。`fe4a` は 2 (PATH と軸の外の `is_fully_active`) で割らない。`fe3` の EVENT は instance に直した |
| L3 | Q4-h、§5.2、§6 F5、§7.1、§7.2 H17、§7.4 `fe4a`、この file の M36 | #954 が決めたこと (文書の component の置き場と `NavigableDocument`) と決めていないこと、事実の書き手の一覧、(a) が否の時の枝。H17 に受け手の ID (`#11-browsing-context-state-ecs-components`)・B1 の req 1 と req 5・trigger・日付 |
| L4 | Q4-e、§7.1、§7.2 H16、§7.3、§7.4 `fe4a` | 項 7 の Re-eval は登録の日から数えて PM が決める。登録の条件を §7.3 に書いた |
| L5 | §5.1 の制約、§6 F4・F6 | F4 は `fe4a` の plan が `fe5` に依らない probe で測る。F6 は `fe1` の plan で答え、「3 つで待つ」規則から外した |
| L6 | §2 NAV × CONTENT、§3.1、§5.3 `fe4b-file-entry-shares-blob-bytes` (新) | 「bytes を複写しない」を守る構造の cell |
| L7 | §7.3、§7.4 (承認の時の項) | member の slot の Re-eval の表。implicit-submission は見出しの 2027-01-15 (PM 1746) を引き、末尾の古い記載を pmo への連絡に。日付でない案を無くした |
| L9 | §1.5、§1.6、§7.1、§7.2 H5・H9・H11、§7.4 `fe0`、この file の M38 | PM 1754 の 4 つは「登録済み」(台帳の行を ID で引く) |
| L10 | §1.6、§6 F1、§7.4 `fe0` / `fe1` | 2 つの slot の trigger は `fe0` で発火する (`fe0` は `build_form_submission` の中の判定を替える)。記録を `fe1` から `fe0` に移した |
| L11 | — | memo の外 (台帳の側: P1 への APPEND の段落に slot ID が無い)。driver が PM に伝える。memo は §7.1 で ID を引くだけ |
| L12 | §4 (lens) | J21 の強い形 (`pub(crate)`) の lens の行 |
| L13 | §5.3 の前文 | PM 1755 の文言に切り詰めた |
| L14 | この file の §10 | この表 |
| 指示の外 (base を移して見つけた) | §0.1 D15 (新)、§2 CONTENT × PRED、§3 (1 行。M は 54 から 55)、§4 (lens)、§5.1 `fe1`、§5.2、§5.3 (`fe1-textarea-wrap-hard`、`fe1-textarea-child-text`)、§6 F15 (新)、§7.3、§7.4 `fe1`、§9、この file の M37 | step 5.10 の textarea は value (API value に textarea wrapping transformation を当てたもの) で、base は API value を送る。`fe1` の範囲に入れた (lens は全行一致)。範囲の追加なので PM に知らせる |
| 文案の file | — (memo の外: `handoff/l3/form-entry-list-slot-texts.md`) | 冒頭の base と登録の状態、項 7 の Re-eval、項 9 (新: `#11-browsing-context-state-ecs-components` への APPEND)。写し: `/private/tmp/claude-501/s/924450710969/scratchpad/form-entry-list-slot-texts.md.bak-r13` |

**R1.3 (`85997af2`) → R1.4** (2026-12-13)。入力: PM 1767 の (A) と (B)、PM 1775 / 1807 / 1813 (`fe1` に入れる slot 3 つ)、PM 1774 /
1778 / 1780 (範囲の外の確認)、base の移動 (`87e08848` → `5e9ec0d7`。merge commit `5a7c2760` は driver が作った)。§ の見出しの
構造、slice の骨格 (9 つ)、軸 (6 つ)、Q2-Q4 の決定、architect r1 の契約、辺の数 (1 つ) は変えていない。design-affecting
(localized) なのは PM 1767 (B) (`fe3` の範囲から読みの切り替えが外れる) と、Q1-h / Q1-i (`fe1` の補足 3 つ)。

| 入力 | 変えた § | 内容 |
|---|---|---|
| PM 1767 (A) | §0.1 D15、§4 (D15 の lens の結論、割れた問い)、§5.1 `fe1`、§7.1、§7.3、§7.4 `fe1` | D15 (textarea wrapping transformation) は PM 1739 の範囲への追加として `fe1` に残す。slot は作らない |
| PM 1767 (B) | Q1-g (書き直し)、Q4-f、§1.6 (reconciliation の行)、§2 (PRED、外との交点の reconciliation の行、「reconciliation の Slice 1 との交点」の表 (新、6 行))、§3 (§4.10.19.5 の行)、§3.1、§4 (H11 の `fe3` の行、lens (新))、§5.1 (`fe1` の依存、`fe3` の範囲、順序の段落)、§5.2、§5.3 (`fe3-fieldset-undisabled-candidate` は pin)、§7.2 H13、§7.3 (architect の再提出)、§7.4 (「reconciliation の Slice 1」の項、`fe3`) | 候補の判定の切り替えを reconciliation の Slice 1 に束ねる (Slice 1 = 述語 + `:disabled` / `:enabled` + step 5.1 の読み手 + 候補の判定)。R1.3 の「Slice 1 と `fe3` の間の窓」は無くなった。その umbrella の memo は直さず、slice の切り方の変更を本 umbrella が要る入力として §7.4 に書いた。辺 Slice 1 → `fe1` を architect の再提出の依存の順の入力として §5.1 と §7.3 に書いた |
| PM 1807 (`#11-select-single-entry-list`) | §0.1 D16 (新)、Q1-h、§1.6、§2 CONTENT × PRED、§3 (step 5.6 の行、§4.10.7 の行 (新。M は 55 から 56))、§3.1、§4 (lens (新)、H11 の規則 3 と `fe1` の行)、§5.1 `fe1`、§5.2、§5.3 (`fe1-select-single-entry`、`fe1-select-single-two-selected-attrs` (新))、§6 F17 (新)、§7.1、§7.2 H6、§7.3、§7.4 `fe1`、§9、この file の M42 | `fe1` の step 5.6 (single / multiple を分けない 1 つの枝) で閉じる。single の select の「高々 1 つ」は書き手 (`init_select_options`) に selectedness setting algorithm の step 5.1.1 を足して立てる (lens は全行一致)。PM 1774 の範囲との境界を PM に知らせる |
| PM 1813 (`#11-form-entry-datalist-ancestor`) | §0.1 D5、Q1-i (新)、§1.6、§2 (CONTENT × PRED、`tf` の行)、§3 (step 5.1 の行)、§4 (H11 の規則 2)、§5.1 `fe1`、§5.2、§5.3 (`fe1-datalist-ancestor`)、§6 F18 (新)、§7.1、§7.4 `fe1`、§9、この file の M42 | D5 に slot が付いた。`fe1` の step 5.1 の最初の条件で閉じる。祖先の事実は `elidex-form-core` の `has_datalist_ancestor` (NEW) の 1 つ。`tf` の行の「climb は増えない」を「1 つ増える」に直した |
| PM 1775 (`#11-form-disabled-submitter-entry`) | §0.1 D17 (新)、Q1-c、Q1-i (新)、§1.4 の表、§1.6、§2 (CONTENT × PATH、Slice 1 との交点)、§3.1、§5.1 `fe1`、§5.3 (`fe1-submitter-disabled`、`fe1-nav-disabled-submitter-no-entry`、`fe1-no-submitter-append-outside-step5` (新))、§6 F1、§7.1、§7.4 `fe1`、この file の M42 | `fe1` の正準の構築が閉じる: `build_form_submission` の末尾追加を削除し、submitter は step 5.1 を通る。専用の分岐は足さない。D3 (VM の経路が submitter の entry を落とす) とは逆向きの別件で、どちらも `fe1` |
| PM 1774 / 1778 / 1780 (範囲の外) | §1.6、§7.2 H6 | `#11-select-required-placeholder-validity` と select の display size の facet、`#11-input-type-change-*` は触れない |
| `#11-constraint-validation-candidate-coverage` (PM 1787。base を移して code の comment で見つけた接点) | Q1-i、Q4-f、§1.6、§2 の外との交点、§6 F18、§7.1、§7.4 `fe1` | `is_submittable` は entry の構築と候補の判定が共有する filter。`fe1` の後、entry の構築はそれを読まない。datalist の祖先の関数を共有する。候補の判定の中身はその slot のまま |
| base の移動 (`5e9ec0d7`) | Status、§0.1 (cite)、Q1-c、Q1-d、Q1-e、Q1-g、§1.4 の表、Q4-e、§1.5、§1.6、§2 の外との交点 (DomString の行)、§5.1 (1000 行、DOM-Codex との着地の順)、§6 F1・F16、§7.4、この file の M41 | cite を引き直した (M41 の一覧)。X38 V: name と `form_owner` が `DomString` になったことを Q1-d と F16 に入れた (R1.3 は「name は `String`」と書いていた)。`elidex-form-core` `lib.rs` は残り 4 行、`dom/mod.rs` は 949 行 |
| driver の指示 5 | §5.1、§7.3 | DOM-Codex の次の単位と `reconciler.rs` が重なる。実装を始める時に L3 の driver が PM に知らせ、PM が着地の順を決める |

memo の行数は 1716 から 1921 になった (目安の 1800 を超えた)。分割はしていない (PM 1755): driver に知らせる。
写し (改訂の前): `/private/tmp/claude-501/s/924450710969/scratchpad/memo.bak-r13`、同 `record.bak-r13`。

**R1.4 (`c072579a`) → R1.5** (2026-12-13)。入力: PM 1824 の 3 つの決定 (問1 (a): D15 は `fe1` を出て自分の slice。問2 (a): D16 と
selectedness setting algorithm の step 5.1.1 は select の作業の単位へ。H11 の数え方を 1 つにする)、R1.4 の Step 4.5 (focused、
Axes 2 / 3 / 5。CRIT 0 / IMP 4 / MIN 13 / FP 0) の指摘 A2-1 から A5-7、driver が知っていた `fe1-datalist-ancestor` の補足 2 つ
(PM 1822 で合意)、base の移動 (`5e9ec0d7` → `4e4fe923`、merge は `9879592a`)。**構造を変える改訂である**: slice が 9 から 10 に
なり (`fe7`)、`fe1` の範囲が狭まった。architect の構造の review と 5 軸の full re-review に出す。

| 入力 | 変えた § | 内容 |
|---|---|---|
| PM 1824 問1 (D15 は自分の slice) | Status、§0.1 D15、§2 (CONTENT × PRED、「`fe7` との交点」の表 (新、7 行)、DomString の行)、§3 (§4.10.11 の行、slice の数)、§3.1、§4 (D15 の lens を 3 案に書き直し、slice の名前の理由、H11 の `fe7` の行)、§5.1 (`fe7` の行 (新)、順序の段落、辺 `fe1` → `fe7`)、§5.2、§5.3 (`fe7` の cell 9 つ (新)。`fe1-textarea-wrap-hard` は `fe7-textarea-wrap-hard` に)、§6 F15、§7.1、§7.3、§7.4 (`fe1`、`fe7` (新))、§9 | slice `fe7`: textarea wrapping transformation と step 5.10 の textarea の枝の差し替え。`fe6` と同じ形 (chain の外、辺は `fe1` → `fe7`、DOM-Codex に渡せる)。`fe1` と `fe7` の間、step 5.10 は base と同じ API value。PM 1739 の範囲は変わらず、PM 1767 (A) の「`fe1` に」を PM 1824 が置き換えた。F15 の開いた問い (LF の位置、数える単位、`wrap` の状態の持ち方、reconciler の腕) は `fe7` の plan のもの |
| PM 1824 問2 (D16 と step 5.1.1 は select の単位) | Status、§0.1 D16、Q1-h (書き直し)、§1.6 (`#11-select-single-entry-list` は接点に、`#11-select-value-split-sot` の行)、§2 (CONTENT × PRED、外との交点に select の単位の行 (新))、§3 (step 5.6 の行。§4.10.7 の行を外した)、§3.1、§4 (lens を置き換え、multiple の disabled の読みの lens (新)、H11)、§5.1 `fe1`、§5.2、§5.3 (`fe1-select-single-entry` と `fe1-select-single-two-selected-attrs` を外し、`fe1-select-single-preserved`、`fe1-select-multiple-entries` (新)。select の残りの cell は multiple の fixture に)、§6 F17 (取り下げ)、§7.1、§7.2 H6、§7.3、§7.4 (`fe1` の APPEND の書き直し、「select の作業の単位」の項 (新))、§9 | `fe1` は single の select の読みを base のまま写し (slot ID の comment を運ぶ)、select の書き手 (`select/mod.rs`) に触れない。`fe1` は single の select の観測できる挙動を変えない。1 つの枝と selectedness の書き手の全部 (init の step 5.1.1、reset algorithm、`size` / `multiple` の attribute change steps、`select_option`、display size) は select の単位が同じ単位で入れる。`fe1` に残したのは multiple の枝の option の disabled の読み (`is_option_disabled`) だけで、残す理由は §4 の lens に書いた (構造の review で見てもらう点) |
| PM 1824 (H11 の数え方) | §4 H11 (規則 2 / 3 / 5、境界の文 (新)、表の全行、表の後の段落、lens の Edge-dense の行) | 境界: 真偽を返し、既に在る事実を読むだけで、持ち方も書き手も持たない関数は述語 (規則 2 の instance)。仕様が step を持つ algorithm として定め、値・判断・順序を作る関数は algorithm (規則 5 の軸の外)。数え直し: `fe0` 1、`fe1` 2、`fe2` 2、`fe2r` 0、`fe3` 1、`fe4a` 1 (R1.4 は 2)、`fe4b` 1、`fe5` 2、`fe6` 1、`fe7` 1。(参考) R0 の `fe4` は 3 から 2 になった: 割ったままにする理由は数ではなく Security by structure と NAV の独立、と書いた。規則 3 の R1.4 の追記 (step 5.1.1) は取り下げた |
| A2-1 [IMP] (reset の後の single の select) | Q1-h、§7.4 の select の単位の項 (3)、この file の M48 | PM 1824 問2 で解消: `fe1` は single の読みを変えないので、R1.4 の `fe1` が作る誤り ((s,b)) は起きない。reset の場合は select の単位への入力に書いた |
| A2-2 [IMP] (`is_submittable` の定義が 2 つ) | Q1-j (新)、§1.6、§2 (CONTENT × PRED、外との交点、Slice 1 との交点に 1 行)、§3 (§4.10.2 の submittable の行と §4.10.6 の barred の行 (新)。M は 56 → 57)、§4 (lens (新))、§5.1 `fe1`、§5.2、§5.3 (`fe1-submittable-is-category` (新))、§6 F18 (b)、§7.4 `fe1` の APPEND、§9、M49 | `fe1` が `is_submittable` を HTML §4.10.2 の唯一の判定にし (button を含む)、button の除外を `is_constraint_validation_candidate` の明示の条件 (slot ID `#11-constraint-validation-candidate-coverage` 付き) に出す。候補の判定の答えは変わらない。reconciliation の Slice 1 は同じ関数の別の行 (disabled の読み 2 つ) を先に替える: `fe1` は辺のとおりその後に 1 行足す |
| A2-3 [MIN] (climb の形の食い違い) | Q1-i、§2 `tf` の行、§6 F18 (a)、M49 | `has_datalist_ancestor` の climb は `find_option_index_in_tree` (`select/mod.rs:197`、`:200-203`) の形 (shadow root で止まる、HTML namespace)。namespace の判定は `matches_datalist_with_id` と共有 (`is_html_datalist` (NEW))。`tf` の行は「`tf` の一覧に足すものは無い」に直した |
| A2-4 [MIN] (selectedness を derived と書いた) | §4 の select の lens の ECS-native の行、§9 (§4.10.10 の行) | selectedness は option の第一の状態 (属性は既定値、dirtiness が分ける) と書き直した。結論は PM 1824 問2 が置き換えた |
| A2-5 [MIN] (書き手の一覧、M42 の 0 件) | Q1-h (書き手の一覧)、§7.4 の select の単位の項 (2)、M48 | `select_option` を一覧に足した。M42 の「`selected = false` は 0 件」を M48 で「`init_select_options` の中には無い」に直した |
| A2-6 [MIN] (Slice 1 → `fe5` の間の shell の click) | §2 (Slice 1 との交点に 1 行)、§7.4 の Slice 1 の項 (6)、M49 | Slice 1 が作る「greyed でないのに click が効かない」を名指し、Slice 1 の plan への入力にした (同じ PR で shell の読みを替えるか、`#11-shell-effective-disabled-predicate-adoption` に APPEND)。閉じるのは `fe5` |
| A3-1 [IMP] (H11 の規則の不整合、`fe1` = 3) | 上の PM 1824 の 2 行 | PM 1824 で決着: 境界を 1 つにし、D15 は `fe7`、step 5.1.1 は select の単位。`fe1` は 2 |
| A3-2 [IMP] (PM 1767 (B) が本 memo にしか無い) | Q1-g、§5.3 (`fe1-disabled-pseudo-entry-agree`)、§7.3、§7.4 の Slice 1 の項、reconciliation の memo (`:168`、`:200`、`:230`)、M45 | (a) reconciliation の memo に PM 1767 (B) の pointer を 3 行置いた (本文は書き換えていない)。(b) `fe1-disabled-pseudo-entry-agree` の (1) に `willValidate === true` と `requestSubmit()` の `invalid` 1 回を足した: collapse を含まない Slice 1 の上では red になる |
| A3-3 [MIN] (`multiple` を外した後) | Q1-h、§7.4 の select の単位の項 (3)、§9、M48 | PM 1824 問2 で解消 (`fe1` は 1 つの枝にしない)。仕様の契機を webref で引いた (select の attribute change steps の step 3) うえで、select の単位への入力に書いた |
| A3-4 [MIN] (`fe1` の「可」が無条件) | §5.1 `fe1` | 「可 (per-PR plan が F14 / F16 / F18 の形を確定した後)」。F15 は `fe7`、F17 は取り下げ |
| A5-1 [MIN] (台帳に行が在る) | §7.1、§7.3、M47 | 2 つの slot の行を「登録済み」に直し、登録の反映の依頼を外した |
| A5-2 [MIN] (Re-eval の表) | §7.3、§7.4 の承認の時の項 | 表に R1.4 の slot 4 つを足した。`#11-form-disabled-submitter-entry` は 2027-01-15 の案。`#11-select-required-placeholder-validity` の行の中の食い違いを PM に知らせる項を足した |
| A5-3 [MIN] (X38 K は着地済み) | §5.1 の DOM-Codex の段落、§6 F15 | 事実を直した (#1003 は base に在る。今の単位 normalize-mutation-records は `reconciler.rs` に触れない)。知らせる規則は残し、候補を `fe7` (F15) と Slice 1 / 2 に直した |
| A5-4 [MIN] (base は `4e4fe923`) | Status、§0.1、Q1-c、Q1-e、Q1-g、§1.5、§1.6、§2 (DomString の行)、§5.1、§5.3、§6 F1・F16、§7.1、§7.4、M44 | cite を 19 個引き直した (M44 の一覧)。#1017 が置いた slot ID の comment の位置を §7.1 に書いた |
| A5-5 [MIN] (PM 1805 の facet の送信の経路) | Q1-h、§1.6、§3.1、§7.4 `fe1` の `#11-select-value-split-sot` の APPEND | multiple の枝の `is_option_disabled` の読みで送信の経路の分が閉じる、と APPEND の文に書いた。base の comment (`submit.rs:400-403`) は関数ごと消える。list が古い時に変わる露出 1 つを §3.1 に書いた |
| A5-6 [MIN] (test の file の行数) | §5.1 の 1000 行の項、§7.4 の Slice 1 の項 (5)、M46 | test の file を測って足した。`lib.rs` 996 行の述語の置き場 / prereq split を Slice 1 への入力にした |
| A5-7 [MIN] (size=2 の対) | §7.4 の select の単位の項 (3) | PM 1824 問2 で解消 (single の cell は `fe1` から出た)。対は select の単位への入力に書いた |
| driver が知っていた 2 つ (PM 1822) | Q1-i、§5.3 `fe1-datalist-ancestor` | 対照 B (`list` 属性が datalist を指すだけの、datalist の外の input は entry あり) と (5) (datalist の中の control も `form.reset()` で reset される: 共有の列挙を刈らない) |

R1.5 で決めたが、指示に無かった点 (構造の review で見てもらう、memo の §7.3): (1) multiple の select の option の disabled の読みを
`fe1` に残した。(2) (参考) R0 の `fe4` の数が 2 になった後も `fe4a` / `fe4b` の分割を保つ理由を書いた。(3) `fe1` の select の pin の
cell は、仕様と base が一致する場合だけを期待値にした (base の欠陥を pin しない)。

memo の行数は 1921 から 2198 になった (目安の 1800 を超えたまま。分割はしていない: PM 1755)。record は 223 行から 279 行。
reconciliation の memo は 256 行から 261 行 (pointer 3 行と空行 2 行)。
写し (改訂の前): `/private/tmp/claude-501/s/924450710969/scratchpad/memo.bak-r14`、同 `record.bak-r14`、同 `recon.bak-r14`。

**R1.5 (`ecc46843`) → R1.5a** (2026-12-13)。入力: L3 の driver の判断 (PM 1824 問2 の理由の当てはめ。新しい PM の決定番号は
無い。driver の lens は全行が同じ案)。R1.5 が「指示に無かった点 (1)」として `fe1` に残し、構造の review で見てもらう点に挙げた
multiple の select の option の disabled の読みを覆す。**driver の判断**: `fe1` の `collect_entry_list` は base の select の扱い
(single と multiple の両方の枝) を読みを変えずに写し、slot ID の comment を運ぶ。select の読みの変更 (option の disabled を
述語で読む、PM 1805 の facet のうち送信の経路の分) と selectedness の書き手の全部は select の作業の単位
(`#11-select-value-split-sot`) のもの。理由 (lens の行): (1) PM 1824 問2 の原則 — `fe1` は select に新しい観測できる誤りを
入れない。R1.5 の §3.1 自身が、古い option の list の上で述語を読むと、disabled な optgroup から外した option の entry が残る
(base は entry なし) と書いていた。(2) One issue, one way — select の entry の読みと書き手の持ち主を 1 つに。(3) 述語の読みが
正しくなるのは、select の単位が古い list を直した後だけである。

| 入力 | 変えた § | 内容 |
|---|---|---|
| driver の判断 (multiple の disabled の読みは select の単位) | Status、Q1-h (置き換えを 2 つの枝の写しに、「option の disabled の読み」の項を外し「`fe1` が持たないもの」に移した、理由の段落 (新)、根拠の段)、§1.6 (`#11-select-value-split-sot` の行)、§2 (外との交点の select の単位の行)、§3 (step 5.6 の行、§4.10.10 の行)、§3.1 (select の項)、§4 (H11 の `fe1` の行の「数えないもの」から `is_option_disabled` を外した。数は 2 のまま。multiple の disabled の読みの lens を (b) に書き直した)、§5.1 `fe1`、§5.2 (elidex-dom-api の行)、§5.3 (`fe1-select-optgroup-disabled-dynamic` を外した。`fe1-select-disabled-option` / `fe1-select-optgroup-disabled` は base == 仕様の pin として残し、そう書いた。表の後の段落 2 か所)、§7.2 H6、§7.3 (「判断を仰ぐ点」の項を外し、境界の項と R1.5a の変わった点 (新) を書いた)、§7.4 (`fe1` の `#11-select-value-split-sot` の APPEND を書き直し、「select の作業の単位」の項 (5) を書き直した: 読みの変更、PM 1805 の facet の閉じ、cell の入力、露出) | `fe1` は select の観測できる挙動を single も multiple も変えない。`fe1` の select の cell は全部 pin (先に red は無い)。移した cell: `fe1-select-optgroup-disabled-dynamic` (select の単位の項 (5) に入力として。list の出所を直した後の「外した option は entry なし」の cell を足した)。移した文: A5-5 / PM 1805 の facet の閉じ (`fe1` の APPEND → select の単位の項 (5))、§3.1 の露出の行 (→ 同 (5) の「露出」)。slice、辺、軸、§3 の M (57) は変わらない |

R1.5 の「指示に無かった点」(1) はこの判断で閉じた (2) と (3) はそのまま。R1.5 の表の A5-5 の行 (「送信の経路の分が閉じる」)
は R1.5a で select の単位に移った: 閉じるのはその単位の着地である。
写し (改訂の前): `/private/tmp/claude-501/s/924450710969/scratchpad/memo.bak-r15`、同 `record.bak-r15`。

**R1.5a (`1140817d`) → R1.6** (2026-12-13)。入力: R1.5a の 5 軸の full re-review (CRIT 0 / IMP 7 / MIN 24 / FP 0) の Step 3.5 の
決定 F1-F15 (driver の file `step35-R15a.md`)、architect の構造 review r1 (`1140817d`、PASS) の注 3 と注 5、PM 1836 (5 項と、番号の無い末尾の文。R1.7、B5-4: R1.6 は「4 点」と書いていた)、PM 1837
(architect の裁定 r1)、base の移動 (`4e4fe923` → `88507838`、merge は `e108ef0d`)。改訂の種類は「設計に触れる、局所」で、slice・
辺・軸・節の構成は変えていない。

| 決定 | memo の所 | 変えたこと |
|---|---|---|
| F1 (A1-1、IMP)。PM 1836 の末尾の文 (R1.7、B5-4 で直した: R1.6 は「PM 1836 (4)」と書いていた。(4) は PM 1822 の facet の文案の項で、serializer の移設は番号の無い末尾の文) | Q4-d (書き直し)、Q4-b、Q4-c の 1 / 3、Q1-c、Q1-f、Q3-e、§1.6 (`#11-form-navigation` の行、`#11-form-urlencoded-crlf` の行 (新))、§2 (CONTENT × PATH、NAV × CONTENT、NAV × PATH、WRAP × PATH)、§3 (step 12-26 の行、§4.10.22.6 の行 (新)、plan to navigate と navigate の行)、§3.1 の `formdata` の項、§4 (lens (新)、H11 の `fe4b` の行と数え直し)、§5.1 (`fe4b` の行、経路の表)、§5.2、§5.3 (`fe4b` の cell 5 つの文言、新しい cell 3 つ、`fe5-click-submitter-entry`)、§6 F19 (新)、§7.2 H3、§7.3、§7.4 の `fe4b`、§9 | serialize は elidex-form の driver が step 26 の枝で行う。予約は serialize した後の resource を運び、口 (`NavigationRequest`) は form に依らない POST の body を運ぶ (循環を作らない)。shell の tail は navigate するだけ。serializer の関数は base で既に elidex-form に在る (M51): 移るのは呼ぶ場所と周りの式で、中身は変えない。multipart → urlencoded の代替は `#11-form-navigation` の ID を付けて運ぶ。**指示に無かった判断**: URL の解決 (step 13-15) を elidex-form の関数にしつつ、走る時点は task の本体のままにした — 文書の URL が document の entity の事実として読めない (M51) ため。時点の差は R1.5a と同じく `#11-form-navigation` に残る。`fe4b` の数は 1 → 2 |
| F2 (A1-2、IMP) | P0-b、§5.1 の `fe0` の行、§5.2 | `is_submit_button` の定義は `elidex-form-core` (`fe0`)。`elidex-form` は re-export |
| F3 (A1-3、IMP)。PM 1836 (1) → PM 1837 | §7.3 Q-g (書き直し)、§2 の外との交点 (行を新設)、§3 の §3.2.6.4 の行、§4 (lens の段落、H11 の `fe6` の行)、§5.1 の `fe6` の行、§5.2、§5.3 (`fe6-dir-hint-same-definition` (新))、§6 F7 (書き直し)、§7.4 の `fe6`、§9 | 未決の問いとして書く予定だったが、作業中に PM 1837 が決着させた。裁定 r1 を読んで写した: 定義は 1 つ、置き場は 3 条件、当てはめは `elidex-form-core`、採らない形 2 つ、`push_dir_attr` の `auto` の枝は同じ PR で替える |
| F4 (A1-4 / A1-5 / A1-6、MIN) | Q4-b (sink の 3 種類目、`HostDriver` の signature)、§7.3 Q-h、§2 CONTENT × PRED、§5.2、§6 F8 | 「2 種類だけ」→「3 種類だけ」(marshalling の変換 1 つ)。CONTENT × PRED の select の文と cell を R1.5a に合わせた。`HostDriver` の method は `Entity` だけを取る |
| F5 (A2-1 + A4-1、IMP) | Q1-e (書き直し)、§1.6 の末尾の段落、§2 (CONTENT × PRED、RESET × PRED)、§3 (step 3、listed、resettable (新)、reset step 2 の行)、§4 (lens の段落、H11 の `fe1` の行と境界の当てはめ)、§5.1 (`fe1` の行、DOM-Codex の段落)、§5.2、§5.3 (`fe1-form-owner-init-all-listed`、`fe1-reset-resettable-by-element` (新))、§7.4 の `fe1`、§9 | 列挙は listed element。読み手が category で絞り、reset は要素の種類で resettable (`is_resettable`)。「listed か」(`is_listed`) を form owner の書き手 2 つと列挙が通る。`fe1` が reconciler の `"form"` の腕に触れる |
| F6 (A2-2 + A4 の答え) | Q1-i (段落を新設)、§5.3 `fe1-submitter-value-source` (新)、§2 CONTENT × PATH、§3、§9 | submitter の値の出所が `value` 属性から要素の value に変わることを書き、cell を足した |
| F7 (A2-3) | Q4-c の 3、§6 F11 の (a) | token の出所は World の側 (VM ごとの counter にしない) |
| F8 (A3-1 IMP + A4-3) | Q1-j (段落を新設)、§2 (Slice 1 × `fe1` の button の行)、§3 (§4.10.5.1.20 / .21 の行 (新))、§5.3 `fe1-button-kinds-not-candidates` (新)、§9 | `ResetButton` / `Button` の挙動の pin。`candidate_button_not_submittable` の改名を `fe1` の plan に |
| F9 (A3-2、A5-3)。PM 1836 (3) | §7.1、§7.2 H6、§7.3 (PM 向けの項を書き直し)、§7.4 の承認の時の表 | select の 2 slot の Re-eval 2027-01-31 と Trigger。「PM に知らせる」としていた 3 つは「PM 1824 で決着、pmo の反映待ち」。PM 1822 の facet の文面の件は PM に知らせる項として残した |
| F10 (A3-3、A3-4) | Q4-d の 6、§1.6、§7.2 H3 / H8、§7.4 の `fe1` / `fe4b`、§2 の `fe7` の表 (WRAP × PRED の行) | slot ID の無い先送りの comment 2 つに受け手を書いた。`form.length` の comment を書く slice は `fe1` にした (同じ file に最初に触れる slice) |
| F11 (A4-2、A4-4、A4-5) | Q4-g、§3 (§4.10.5 と §4.10.5.1.18 の行 (新))、§5.3 の `fe5` の見出し、§7.2 H6、§7.4 の select の単位の (2) (3)、§9 | input の activation behavior の cite。option の側の書き手と cell の入力。select の reset の step 1 |
| F12 (A5-1、IMP)。PM 1836 (2) | §0.1 D14、§1.6 (行を新設)、§5.1 の `fe2r` の行、§7.1、§7.2 H7、§7.3、§7.4 の承認の時の表と `fe2r` | `#11-form-reset-reentrancy-lock` は member で、`fe2r` で閉じる。ID の comment を消す |
| F13 (A5-2 IMP + A5-5) | 冒頭、§0.1 D4、§1.6 (行を新設)、§5.1、§7.1、§7.4 の `fe1` / `fe6` と表、cite の全部 | `#11-form-entry-dirname` は member で、`fe6` で閉じる。`fe1` が comment を step 5.11 の位置に運ぶ。base は `88507838` (M50) |
| F14 (A5-4、A5-6、A5-7、A5-8) | §7.3 (項 4 を削除)、§7.4 の表の implicit-submission の行、§5.1 (select の単位との技術の辺の 1 文、test の file の一覧)、§1.6 (行 3 つを新設) | — |
| F15 (architect の注 3) | §4 の H11 (段落を新設) | 述語と algorithm の両方に当たる関数の決め方 |

architect の注 5 (決定の本文に改訂の履歴の注記が混ざる) への対応: R1.6 で書き直した決定 (Q4-d、Q1-e、Q-g) は今の形で書き、経緯は
1 文に留めた。既存の決定の中の履歴の注記は動かしていない (per-PR plan を切り出す時に今の形だけを写す、という注のとおり)。

§3 の M は 57 から 63 (preflight: exit 0、hard 0 / soft 0、citation verify ok 32)。memo は 2216 行から 2473 行、record は 297 行から 339 行
(目安の 1800 を超えたまま。分割はしていない: PM 1755)。

確かめていないこと (R1.6 の追記): cargo は走らせていない。5 軸の指摘は driver が書き写した file (`axis-{1..5}.md`) で読み、
reviewer の生の報告は読んでいない。PM 1836 と PM 1821 / 1832 / 1824 の文面は driver の message の写しで、PM の記録は読んでいない
(PM 1837 は裁定の file の「処分の記録」で読んだ)。`dependency-order.md` の v56 / v58 の X42 は読んでいない (Axis 5 の指摘と裁定の
記述による)。A4 の答え (dirty な input の type の変更の後の entry) のうち、自分で仕様を引き直したのは type の変更の手順の
step 1、step 5.10 の文、Submit Button 状態の optional value、input の reset algorithm の文で、「default mode の setter が属性
だけを書く」は `body html dom-input-value` の該当の 1 文を読んだだけである。bound な文書の `DocumentBaseUrl` の値 (M51) と、
base の tail の POST の fragment の除去が仕様に無いこと (§6 F19 の (b)) は読んだ範囲の見込み。
写し (改訂の前): `/private/tmp/claude-501/s/924450710969/scratchpad/2026-12-form-entry-list-umbrella.md.bak-r15a`、同
`2026-12-form-entry-list-umbrella-record.md.bak-r15a`。

**R1.6 (`666c46fc`) → R1.7** (2026-12-13)。入力: R1.6 の Step 4.5 (5 軸。CRIT 0 / IMP 8 / MIN 21 / FP 0。指摘は B1-1 から B5-11) の
Step 3.5 の決定 G1-G9 (driver の file `step35-R16.md`)、5 軸の指摘の写し (`s45-R16-axis-{1..5}.md`)、PM 1842 (7 項。作業中に
driver から届いた)。base は `88507838` のまま。改訂の種類は「設計に触れる、局所」で、slice・辺・軸・節の構成は変えていない。

| 決定 | memo の所 | 変えたこと |
|---|---|---|
| G1 (B2-1、B5-1、B3-1 と B4 の答え) | Q4-d (書き直し。特に 2 と 4)、Q4-b (driver の引数)、Q4-c の 3 (task の本体)、§1.6 (`#11-form-navigation` の行、`#11-document-base-url` の行 (新))、§3 (step 12-26 の行、§4.10.19.6 と §2.4.2 の行 (新))、§4 (lens (新)、H11 の `fe4b` の行)、§5.1 / §5.2、§5.3 (`fe4b-action-parse-failure-keeps-previous-plan`、`fe4b-document-url-at-submit-time` (新)、`fe4b-unit-submission-url`)、§6 F19 (書き直し)、§7.1、§7.2 H3 と H18 (新)、§7.3、§7.4 の `fe4b`、§9 | step 12-17 は driver が plan の段の前に仕様の順で行う。step 15 の失敗は `PlannedNavigation` に書く前に return し、前の予約が残る。step 16 の scheme が表の行を選ぶ。文書の URL は入口が必須の引数で渡す (VM は `current_url`、shell の旧経路は `pipeline.url`)。component は足さない (user の裁定 (iv))。引数を component の読みに替える受け手は B1 の req 5 / `#11-browsing-context-state-ecs-components` (欠陥の受け手ではない)。F19 の誤った文 (「差は文書の URL を変えた時だけ」) を直し、(a) は設計で閉じた。`fe4b` の数は 2 のまま。**driver の指示と違う点**: 解析の base を「`<base>` と渡された文書の URL から導く」とはせず、base の tail と同じく文書の URL のままにし、受け手を既存の `#11-document-base-url` にした (encoding も同じ slot。指示は「encoding は `#11-form-navigation` に」だった)。理由は M53 (3): bound な文書の document base URL は fallback が `about:blank` で、相対の `<base href>` の frozen URL が `about:blank` に落ちる。それを使うと base で届いていた送信が消える。elidex-form に 2 つ目の導出を作るのは One issue, one way に反し、その slot の本文が読み手を性質で定めていて base の tail の解析の所が seed に当たる |
| G2 (B1-1、B4-5) | Q4-d の 5 (書き直し)、§3 (navigate step 16 の行 (新))、§4 の H11、§5.1 / §5.2、§5.3 (cell 4 つ (新))、§6 F20 (新)、§9 | 口の drain を 2 つとも名指した。app-mode: `navigate` と load の道が POST の resource を受ける、`deferred_navigation` が request の全部を持つ、same-document の判定に navigate の step 16 の documentResource の条件。NAV の drain の instance として数える。code の comment の「step 15」は PM 1842 (1) で CS の cite-sweep へ |
| G3 (B1-2) | Q1-e、§1.6 の末尾の段落、§3 の listed / resettable の行、§5.2 | `is_listed` / `is_resettable` の核は tag を取り、`(dom, entity)` の形は wrapper。`from_element` は核を呼ぶ |
| G4 (B2-2) | Q4-c の 3 (token の項 (新))、§5.2、§5.3 (`fe4b-unit-token-unique-across-worlds` (新))、§6 F11 | token は process で一意な単調増加の値 (elidex-form の static な atomic)。理由と、B1 の後は不要になることを書いた |
| G5 (B2-3、B2-4、B4-2 と Axis 4 の注) | §1.6 (既知の差の 5 行目 (新))、Q1-e と §4 の lens の文言、§7.3 Q-g (採らない形に 1 つ足した)、§5.3 の `fe6-dir-hint-same-definition`、§7.4 の `fe1`、§9 | fieldset / object は listed だが `FormControlState` が無く `form_owner` の書き手が無い (form-owner の slot の facet)。directionality を component として保存する形を採らない。form owner は form-associated element、`form` 属性は listed。`direction: rtl` の出所は §15.3.5 |
| G6 (B3-2、B3-3、B5-2、B5-5) と PM 1842 (2)-(5) (7) | Q4-d の 1 と 6、§1.6 の crlf の行、§3 の §4.10.22.6 の行、§4 の lens の One issue の行、§5.1 (CS との着地の順 (新))、§7.1、§7.3、§7.4 の `fe1` / `fe4b` | 「serializer は 1 つ」を form の送信の経路に限り、VM host の `serialize_pairs` と multipart の encoder を名指した。一本化の受け手: urlencoded は `#11-form-urlencoded-crlf` の単位 (form の側も URL §5.2 の実装を使う)、multipart は `#11-form-navigation` の facet (encoder を engine に依らない crate に移して共有)。crlf を入れない理由、Trigger (`fe4b` の着地)、Re-eval (2027-01-31)。ID の comment は CS の `75d0db85` が置き、`fe1` / `fe4b` が運ぶ |
| G7 (B3-4、B4-3、B4-4) と PM 1842 (6) | Q4-d の 4、§3、§4 の H11、§5.1、§5.3 (`fe4b-unit-submission-url` の期待値、`fe4b-empty-formaction-document-url`、`fe4b-unit-enctype-state` (新))、§6 F19 の (b) | `fe4b` が仕様との差 4 つを直す: POST の `set_fragment(None)` を落とす、空の entry list の GET の `set_query(None)` を落とす (URL は `?` で終わる)、step 12 の空の `formaction`、step 17 の `formenctype` と state の正規化。**B4-4 は `fe4b` で直す方を選んだ** (known-diff の行 + slot にしなかった): step 12 と 17 は `fe4b` が移す既存の driver の step で、直しは規則 3 (既存の step の直し) に当たり、数える軸を増やさない |
| G8 (B4-1) | §7.4 の select の作業の単位の cell、§9 | 選ばれている option に `disabled` を付けた single の select: option は選ばれたままで、entry は 0 個 (selectedness setting algorithm の step 5.1 と 6) |
| G9 (B5-3、B5-4、B5-6 から B5-11) | §0.1 D4、§1.6 (dirname の行、no-redraw の行)、§5.1 (1000 行の段落)、Q4-d の 3、§6 F7、§7.1、§7.2 H6、§7.3 (台帳の状態の項、Re-eval の表)、record の M50 と R1.6 の表 | 「pmo の反映待ち / 台帳に無い」を「台帳に反映済み (行の番号)」に直した (M53 (10))。§7.3 の PM 1822 の facet の項を消した (PM 1836 (4) で済)。PM 1836 の番号 (末尾の文、5 項)。dirname の範囲の根拠は PM 1739 と F13。`elidex-form-core` の関数の置き場 (`lib.rs` の外。超えるなら `fe0` の plan が先に split)、`presentational.rs` 914、`app/mod.rs` 898。`NavigationRequest` の struct literal の 3 か所。`fe6` × `#11-form-state-script-write-no-redraw` の接点 (§6 F7 の (d))。Re-eval の表の 3 行の字下げ。M50 は 8 file |

**指示に無かった点 / 指示と違う点** (R1.7): (1) 解析の base と encoding の受け手を `#11-document-base-url` にした (G1 の行)。§7.3 に
「PM に知らせる」として書いた。(2) §7.2 に H18 を、§7.1 と §1.6 に `#11-document-base-url` の行を足した (新しい slot ID は作って
いない: 既存の ID)。(3) §6 に F20 (app-mode の load の道) を足した。(4) §3 に 3 行足した (M は 63 から 66)。(5) `fe4b` の cell に
`fe4b-document-url-at-submit-time` と thread-mode の drain の cell を足した (G1 / G2 の決定を pin するため)。(6) §6 F7 に
`EcsDom::assigned_nodes` が `pub` であること (B2-4 の注) を 1 文で書いた。

§3 の M は 63 から 66 (preflight: exit 0、hard 0 / soft 0、citation verify ok 34)。memo は 2473 行から 2723 行、record は 339 行から 372 行
(目安の 1800 を超えたまま。分割はしていない: PM 1755)。

確かめていないこと (R1.7): cargo は走らせていない。**PM 1842 は PM の記録 (PORTFOLIO) に無く、driver の message の写しである**
(M53 の末尾)。5 軸の指摘は driver の写しで読んだ。相対の `<base href>` の frozen URL の値、`Vm::unbind` が `pending_tasks` を
保つこと、app-mode の load の道が POST を受けられるか、POST の URL の fragment を送る層が落とすか、は式か記述を読んだ範囲の
見込みで、`fe4b` の plan が確かめる (§6 F11、F19、F20)。B1 の plan の §5 req 5 の本文と user の裁定 (iv) の原文は読んでいない
(Axis 5 の指摘と driver の決定の記述による)。`#11-document-base-url` の台帳の行は自分で読んだ (M53 (3))。
写し (改訂の前): `/private/tmp/claude-501/s/924450710969/scratchpad/memo/umbrella.bak-r16`、同 `record.bak-r16`。

**R1.7b** (2026-12-19、driver): base を `30ef1bfa` に移し、cite を引き直し (M54)、CS の 2 つの PR (#1021、#1023) の着地を §5.1、
§1.6、§7、Q4-d に反映した。設計の変更は無い。

**R1.7c** (`901ac04a`、2026-12-19、driver): R1.7b の script が誤って動かした cite 5 つを戻した (commit の件名による)。設計の変更は無い。

**R1.7c (`901ac04a`) → R1.8** (2026-12-19)。入力: R1.7 (`47b109ff`) の focused re-check (CRIT 0 / IMP 4 / MIN 4。指摘は C-1 から C-8) の
driver の決定 (`plan-review-fe-R17/step35-R17.md` の H1-H8。memo の §4 の lens の H 番号、§7.2 の hand-off の H 番号とは別のもの
なので、この項では「決定 H<n>」と書く)。reviewer の指摘の本文は読んでいない (決定の file だけ)。base は `30ef1bfa` のまま。

**書き直しにした理由** (`.claude/skills/elidex-review/workflow.md` の Loop end)。Q4-d (と、それが依る Q4-b の driver の引数、Q4-c の
plan の段、§6 F19) に 3 回続けて IMP が出た: R1.5a の A1-1 (serialize が shell の tail で、algorithm の後に走る)、R1.6 の B2-1
(URL を task の本体で解く: plan の段の後)、R1.7 の C-1 (URL を入口で読む: listener の前)。driver の generator-layer の答え: 根は
1 つで、§4.10.22.3 の step 12-26 の入力か step を、その step でない所 (tail / task / 入口) で評価していた。取り除く層は「script が
変えられる入力を、呼び出し側が渡すこと」。書き直しの規則: script が変えられる入力は driver がそれを名指す step で読み、引数は
呼び出しで決まるもの (form、submitter、submitted from submit()、userInvolvement) だけ。Q4-d は patch せず、step と入力の表から
1 回で書いた。

**step と入力の表の結果** (M55): R1.7c の設計が規則を破っていた行は step 13 と step 14 (文書の URL) と、旧経路の同じ読みだけ
だった。文書の URL のほかに、script が変えられる入力を step の外で読んでいた行は見つからなかった (step 10 / 11 / 12 / 17 の
属性の読みは R1.7c でも driver の step、entry list と parsed action は局所の値)。表から新しく書いたことは 2 つ: (a) 旧経路の
読みを shell の写し `pipeline.url` から engine の `current_url()` に替えた (同じ規則の当てはめ。決定 H4 の文面とは違う: 下)。
(b) step 14 の「submitter の node document」が form document と違う場合を `#11-document-base-url` の gap に含めた。

| 指摘 → 決定 | memo の所 | 変えたこと |
|---|---|---|
| C-1 → 決定 H1 | Q4-b (driver の引数、sink の種類)、Q4-c の 3 (plan の段と task の文言)、Q4-d (表と 4)、§2 (PATH の invariant、NAV × EVENT、NAV × CONTENT)、§3 (step 12-26 と §2.4.2 の行)、§4 (H2 の後の 1 文、lens の書き直し、H11 の `fe4b` の行と追記)、§5.1 / §5.2、§5.3 (`fe4b-document-url-read-at-step-13` (旧 `fe4b-document-url-at-submit-time` を置き換え)、`fe4b-driver-reads-inputs-at-steps` (新))、§9 | sink に状態の読みの 2 つ目 `document_url` を足し、driver が step 13 で呼ぶ (値を step 13 と step 14 の base に使う)。driver を 2 段に割る形は棄却 (step の順が入口に戻る)。component も ECS の側の写しも足さない。cell は `submit` と `formdata` の listener の `pushState` × action が `x` と空の 4 つと対照 |
| C-2 → 決定 H2 | Q4-d の 4、§1.6 の `#11-document-base-url` の行、§7.1、§7.2 H18、§7.3 (PM に知らせる)、§7.4 の `fe4b` の APPEND | `document_url` を消す受け手は、`#11-document-base-url` の plan が決める文書の URL の home (台帳 `:658` / `:665`、PM 339。答えが B1 なら B1 の §5 req 5)。APPEND を直した: step 14 の base と encoding は document base URL の読みに替わり、step 13 の文書の URL の読みは残って home に移る。裁定の日付と引き方を直した (2026-06-11。2026-09-28 の (iv) はその再述)。R1.7 が `fe4b` の項に書いた `#11-browsing-context-state-ecs-components` への APPEND は取り下げた |
| C-3 → 決定 H3 | §5.3 の `fe4b-app-mode-suppress-reinstate-keeps-body`、`fe4b-app-mode-suppress-cursor-moved-no-navigation` (新) | fixture を「traversal が cursor を動かさない」(先例 `app_failed_traversal_reinstates_the_superseded_navigation`) にし、期待値を 1 つ (body と content-type を持つ POST) にした。cursor が動く場合は別の対照の cell |
| C-4 → 決定 H4 | Q4-d の 5 (旧経路)、§5.3 の `fe4b-legacy-path-about-blank-absolute-action` (新)、§6 F19 の (c) (d) | URL を持たない pipeline の旧経路でも絶対 URL の action は送信される。**決定の文面 (「`pipeline.url` が `None` なら `about:blank` を渡す」) とは違う形にした**: 旧経路は engine の `current_url()` を読む (下の「指示と違う点」の 1) |
| C-5 → 決定 H5 | Q4-d の 5 (旧経路)、§5.3 の `fe4b-legacy-path-blocked-scheme` (新) | 旧経路は純関数が返した URL を `resolve_nav_url` に通してから `handle_navigate` を呼ぶ。click での blocked な scheme の cell |
| C-6 → 決定 H6 | — | R1.7c (`901ac04a`) で済み |
| C-7 → 決定 H7 | Q4-d の 5 (口が drain されない文書)、§1.6 の `#11-browsing-context-model-window-open-postmessage` の行 (新)、§5.1 の `fe4b` の「閉じる」、§7.1、§7.2 H19 (新)、§7.4 の `fe4b` (本文の文と APPEND (新))、§6 F21 (新) | iframe の文書 (in-process の child の pipeline) の VM の口は drain されない。D11 を閉じる主張を「口が drain される文書で」と限った |
| C-8 → 決定 H8 | §6 F20、Q4-d の 5 の app-mode の (i)、§4 の H11 の `fe4b` の行 | load の道の問いは答えが出た (`load_document` は `Option<Request>` を受ける、M58)。残る問いは `deferred_navigation` の境界の不変条件 |

**指示に無かった点 / 指示と違う点** (R1.8): (1) **決定 H4**: 旧経路の文書の URL を `pipeline.url` (無ければ `about:blank`) ではなく
engine の `current_url()` から読む形にした。理由: `pipeline.url` は shell の写しで、`submit` の listener の `pushState` は次の drain
まで届かない (M56)。旧経路でだけ「script が変えられる入力を step の前の写しから読む」が残ると、書き直しの規則を同じ region の中で
破る。engine の URL は `pipeline.url` が `None` の pipeline で `about:blank` なので、決定 H4 が求めた結果 (絶対 URL の action は
送信される) は同じである。写しと engine の URL がずれる所が無いことは確かめていない (§6 F19 の (c))。cell
`fe4b-legacy-path-document-url-after-submit-listener` を足した。(2) 決定 H1 は「step 13 と step 14 で呼ぶ」。memo は「step 13 で
1 回呼び、値を両方に使う」と書いた (2 つの step の間に script は走らないので結果は同じ)。(3) 決定 H7 は §1.6 の行と D11 の主張
だけを求めた。§7.1 の行、§7.2 H19、§7.4 の APPEND、§6 F21 (`fe5` で click が driver を通る時に、iframe の文書の click の送信が
base で届いていないことの確認) を足した。新しい slot ID は作っていない。(4) 構造の cell `fe4b-driver-reads-inputs-at-steps` を
足した (規則を pin する)。(5) Q4-d を短く保つために、Q4-d に在った記述の一部を既に同じことを書いている所への pointer にした:
crlf の受け手 / Trigger / Re-eval (§1.6 の行)、`NavigationRequest` の struct literal の 3 か所 (§5.1)、step 14 の base の理由の
cite (§7.2 H18 に移した)、`#11-form-navigation` に残すものの一覧と multipart の facet (§1.6 の行、§7.4)。落とした記述は無い。
(6) memo の §7.3 に在った「次の review で見てもらう点」の R1.7 と R1.6 の一覧を、この項の末尾に逐語で移した (置き換えた設計を
述べているため)。(7) 範囲の外の直し 2 つ: Q1 の表の `build_form_submission` の「step 10-13」を「step 10-12」に (step 13 は base で
shell の `navigate_submission` に在る)、§9 の navigate の step 15 / 16 の行の「code の comment は step 15 と引いている」を #1023 の
後の事実に。(8) §3 の行は足していない (M は 66 のまま)。§7.4.4 と DOM §4.5 は本 umbrella が実装する節ではないので §9 にだけ
書いた。

`fe4b` の数 (§4 の H11) は 2 のまま: `document_url` は `fe4a` が入れる「状態を読む」種類の instance で、PATH の層の一部。H11 が
採らない読み方 (状態の読みを PATH と別に数える) を採り、かつ N5 が先に着地した場合にだけ 3 になる、と H11 に書いた。

Q4-d は 143 行 / 19,212 bytes から 140 行 / 19,198 bytes (step と入力の表を含む)。memo の全体は 2716 行から 2742 行、record は 376 行から
475 行 (cell、§6 / §7 の行、lens が増えた。目安の 1800 を超えたまま。分割はしていない: PM 1755)。preflight: exit 0、
§3 の M は 66、hard 0 / soft 0、citation verify ok 34。

確かめていないこと (R1.8): cargo は走らせていない。reviewer の指摘 C-1 から C-8 の本文は読んでいない (driver の決定の file だけ)。
決定 H1-H8 の根拠のうち自分で確かめたのは M55-M59 に書いたもの。`pipeline.url` を書く所が engine の URL も書いていること、
`dispatch_event` が `pipeline.url` を更新しないこと、`try_route_click_to_iframe` の OOP の腕、app-mode の harness で POST の
request を観測する口、`about:blank` で action が空の送信を load の道がどう扱うか、は読んでいないか行の並びを見ただけで、`fe4b` /
`fe5` の plan が確かめる (§6 F19、F20、F21)。`Url::join` が cannot-be-a-base な `about:blank` に対して絶対 URL を解析し、相対 URL で
失敗することは URL の仕様と `url` crate の挙動の知識で、実行していない。2026-06-11 の裁定の原文と PM 339 の記録は読んでいない
(台帳の行による、M59)。B1 の plan の §5 req 5 の本文は読んでいない。台帳の `#11-document-base-url` の Re-eval の日付は memo の
R1.7 の記述のままで、引き直していない。
写し (改訂の前): `/private/tmp/claude-501/s/924450710969/scratchpad/memo/umbrella.bak-r17c`、同 `record.bak-r17c`。

memo の §7.3 から移した一覧 (逐語):

**次の review で見てもらう点** (R1.7。Step 4.5 の delta の re-review: Axes 1 / 2 / 4 / 5、数え方は Axis 3)

- Q4-d の 4: step 12-17 の順と、step 15 の return が予約に触れないこと。文書の URL の必須の引数 (入口の一覧: script の 2 つ、
  `HostDriver::submit_form` の VM の実装、`fe4b` から `fe5` の間の shell の旧経路) と、B1 の req 5 を「差し替えの受け手」と
  書いたこと。解析の base を文書の URL のままにし、受け手を `#11-document-base-url` にしたこと (driver の指示は「`<base>` と
  文書の URL から導く」だった。そうしなかった理由は Q4-d の 4 の「解析の base と encoding」)。
- Q4-d の 5: 2 つの drain と、app-mode の 3 点 (cell 4 つ、§6 F20)。navigate の step 16 の cite。
- Q4-c の 3 の token (process で一意) と `fe4b-unit-token-unique-across-worlds`。
- `fe4b` の新しい cell 10 個と、`fe4b-unit-submission-url` の期待値 (空の query の `?`、POST の fragment)。§4 の H11 の
  `fe4b` の行の「数えないもの」と条件つきの文。
- Q1-e の核と wrapper、§1.6 の既知の差の 5 行目。§5.1 の CS との着地の順と、`elidex-form-core` の関数の置き場。
- §3 に足した 3 行 (M は 66) と §9 の R1.7 の行。

**R1.6 の時点で、次の review で見てもらう点として書いたもの** (Step 4.5 の focused re-review)

- Q4-d の 6 点と、それに合わせた所 (Q4-b、Q4-c の 1 と 3、§1.6 の `#11-form-navigation` と `#11-form-urlencoded-crlf` の行、
  §2 の CONTENT × PATH / NAV × CONTENT / NAV × PATH、§3 の step 12-26 と §4.10.22.6 の行、§3.1 の `formdata` の項、§4 の lens と
  H11 の `fe4b` の行、§5.1 / §5.2、§5.3 の `fe4b` の cell、§6 F19、§7.2 H3、§7.4 の `fe4b`)。特に、URL の解決を task の本体に
  置いたこと (文書の URL が document の entity の事実でない、§8 M51) と、`fe4b` から `fe5` の間の shell の旧経路が同じ関数を
  呼ぶこと。
- Q1-e: listed の列挙と、reset を要素の種類で絞ること。`is_listed` を reconciler の `"form"` の腕が通ること (`fe1` が
  `reconciler.rs` に触れる)。cell `fe1-reset-resettable-by-element`、`fe1-form-owner-init-all-listed` の meter / progress。
- Q1-i の submitter の値の出所と `fe1-submitter-value-source`。Q1-j の button の kind の pin (`fe1-button-kinds-not-candidates`)。
- Q-g と §5.2: PM 1837 の 3 条件の当てはめ。
- base の移動で変えた cite (§8 M50)。

**R1.8 (`0da00100`) → R1.9** (2026-12-19)。入力: R1.8 の re-check (CRIT 0 / IMP 2 / MIN 3。driver の
`plan-review-fe-R18/step35-R18.md` の D-1 から D-5) と、同じ file の末尾の PM 1871 (D-1 と D-2 の推奨を上書きする)。reviewer の指摘の
本文は読んでいない (決定の file だけ)。base は `30ef1bfa` のまま。

**直した前提は 1 つ**: 「engine の `current_url` は常に文書の URL である」。R1.8 は Q4-d の 4 / 5、step の表の step 13 の行、
Q4-c の 1 (1 枠の後勝ち)、§6 F19 の (c)、§7.2 H18 でこれを述べるか、これに依っていた。成り立つのは 2 つの前提の後である (M60):
(a) cross-document の commit の所が load された文書の URL を使うこと (redirect の PR、branch `nav-redirect-document-url`)、(b) script の
fragment navigation が同期であること (`#11-script-fragment-navigation-synchronous-url`)。PM 1871 が 2 つとも `fe4b` の前提の辺に
した。Q4-d の設計 (driver が step 13 で sink から読む) は変えていない。

| 決定 | 内容 | 入れた所 |
|---|---|---|
| D-1 (IMP) + PM 1871 | redirect した load の後、engine の `current_url` は要求した URL。L3 の単独の PR が `fe4b` の前に直す (slot なし) | §5.1 の `fe4b` の行の依存と辺 (a) の表、Q4-d の 4 の「前提 2 つ」と 5 の旧経路、§2 の NAV × PATH と外との交点の行、§4 の lens の追記と H11 の `fe4b` の行、§6 F19 の (c) (問いと答えの扱いを替え、commit の所を並べた)、§7.2 H18 と H20、§5.3 の cell `fe4b-document-url-after-redirect` と `fe4b-legacy-path-document-url-after-redirect`、§9 の 2 行、M60 |
| D-2 (IMP) + PM 1871 | script の fragment navigation が VM で同期でない。slot `#11-script-fragment-navigation-synchronous-url` は既知の差ではなく `fe4b` の前提の辺 | Q4-c の 1 (step 16 で return、step 21 に届かない)、Q4-d の表の step 13 の行と 4 の「前提 2 つ」、§1.6 の行、§2 の NAV × EVENT と外との交点の行、§5.1 の辺 (b)、§7.1 の行、§7.2 H20、§5.3 の cell `fe4b-fragment-navigation-in-submit-listener`、§9 の 2 行、M60 |
| D-3 (MIN) | 旧経路の cell に空の action を足す。構造の cell で `navigate_submission` が無いことも見る | §5.3 の `fe4b-legacy-path-document-url-after-submit-listener` の (ii)、`fe4b-driver-reads-inputs-at-steps` の 2 つ目の grep と対照 |
| D-4 (MIN) | §4 H11 の cell の数が違う。「どちらの読みでも」は tail の移設の読みに限る | §4 H11: 表の後の段落 (`fe4a` 20 は最多でない: `fe1` 42、`fe4b` 39、`fe5` 26)、lens の表の「`fe4b` の cell 19 個」→ 39、`fe4b` の行の判定の末尾。数は編集の後に自分で数えた (M60 の (9)) |
| D-5 (MIN) | step の表の plan 1-5 の行: planned navigation は変わり得る | Q4-d の表の plan 1-5 の行の 4 列目 (step 5.4 / 5.6 の listener の中の入れ子の `form.submit()`。step 7 の listener の中では step 2 で戻る) |

**`fe4b` の数 (§4 の H11)**: 規則を書かれたとおりに当て直して 2 のまま (NAV と PATH)。前提の辺 2 つが入れる変更は `fe4b` の PR の
外で、規則 1 の「その slice が入れる形」に当たらない。R1.9 が `fe4b` に足したのは cell 3 つだけ (規則 6)。R1.8 が書いた条件 (状態の
読みを PATH と別に数える読みを採り、かつ N5 が先に着地した場合にだけ 3) は変わらない。

**決定の文面と違う所、足した所** (R1.9): (1) D-2 の cell は driver の経路 (`requestSubmit`) だけに置いた。旧経路の同じ fixture は
足していない (D-2 が「`fe4b` で新しく起きる」としたのは `requestSubmit` の entry の消失で、旧経路の値の誤りは base に在る)。
(2) D-1 の cell は driver の経路と旧経路の 2 つに分けた (旧経路の方は base で緑の pin)。(3) §6 F19 の (c) の答えの扱いを
「書いていない所が在れば `fe4b` が書く」から「`fe4b` は merge せず redirect の PR の側で直す」に替えた (PM 1871 が直す場所を
単独の PR にしたことの帰結)。(4) §5.1 に「2 つの辺は architect の依存の順の入力である」と 1 文書いた (Slice 1 の辺と同じ扱い。
PM 1871 の文面には無い)。(5) §7.2 に H20 を足した (slot を §7.2 の形で書くため。redirect の PR も同じ行に入れた)。(6) §7.4 の
landing item は足していない (前提は `fe4b` の前に閉じるので、`fe4b` の着地の時に APPEND するものが無い。台帳の行は PM)。
(7) §3 の行は足していない (M は 66 のまま)。§9 に 4 行足した。(8) memo の §7.3 の「次の review で見てもらう点」の R1.8 の一覧を、
この項の末尾に逐語で移した。

**設計の問題として見つけ、直していないもの** (driver / PM に報告): (i) §5.1 の制約「`fe4a`、`fe4b`、`fe5` は続けて着地させる」と、
PM 1871 の「`fe4b` より前の slice は待たない」の組: `fe4a` が merge された後に前提の辺が未着地だと、driver だけが在って script の
入口が navigate しない状態が、前提の着地まで続く。memo は「前提は form の PR でないので制約の『他の form の PR』に当たらない」と
だけ書き、`fe4a` の merge を前提の着地に掛けるかは決めていない。(ii) 辺 (b) の後、shell の写し `pipeline.url` と session history を
誰がいつ書くか (VM が同期に書いた fragment を shell がどう受けるか) は slot の単位の設計で、本 memo は触れていない。`fe4b` の
cell の「entry が在る」をどこで観測するかはそれに依る。(iii) Q4-c の 2 の「同じ script の中では form の navigation が
`location.assign` より後に始まり、口に残るのは form の intent」は、`location.assign` が fragment の場合には辺 (b) の後は口に
入らないので、文は cross-document の `location.assign` についてだけ成り立つ。文は直していない (Q4-c の 1 の追記が同じことを
述べている)。
(R1.9a の追記: (i) と (ii) は PM 1871 の訂正 (12-19) で、(iii) は同じ指示で決着した。下の R1.9a の項。この段落の「PM 1871 の
『`fe4b` より前の slice は待たない』」は訂正の前の文面である。)

Q4-d は 140 行 / 19,198 bytes から 153 行 / 21,471 bytes。memo の全体は 2742 行から 2800 行、record は 475 行から 541 行。preflight:
exit 0、§3 の M は 66、hard 0 / soft 0、citation verify ok 34。

確かめていないこと (R1.9): cargo は走らせていない。code は `30ef1bfa` を読んだだけで、redirect する load も fragment navigation も
実行していない (M60 の「読んでいないもの」)。reviewer の D-1 から D-5 の本文と PM 1871 の記録そのものは読んでいない (driver の
`step35-R18.md` による)。`#11-script-fragment-navigation-synchronous-url` の台帳の行、redirect の PR の branch と plan は見ていない。
新しい cell 3 つが base で red / 緑であることは code を読んだ見込みである。
写し (改訂の前): `/private/tmp/claude-501/s/924450710969/scratchpad/memo/umbrella.bak-r18`、同 `record.bak-r18`。

memo の §7.3 から移した一覧 (逐語):

**次の review で見てもらう点** (R1.8。書き直した所の全体の re-check)

- Q4-d の表: 各行の「読む所」と「script が変えられるか」が仕様の step と合うか。表から出る 4 つの規則。
- 文書の URL の sink の読み: Q4-b の状態の読みの 2 つ目、消す受け手、§4 の lens が (b) と (c) を棄却する行。
- 旧経路が engine の `current_url()` を読むこと (driver の決定は「`pipeline.url` が `None` なら `about:blank` を渡す」だった。
  そうしなかった理由は Q4-d の 5: shell の写しは listener の `pushState` より古い) と、§6 F19 の (c)。
- §5.3 の新しい cell 5 つと書き直した 2 つ (`fe4b-document-url-read-at-step-13`、`fe4b-app-mode-suppress-reinstate-keeps-body`)。
  §6 F21 (`fe5` と iframe の文書の click)。
- §4 の H11 の `fe4b` の行と、「読み方で数が変わる所」の追記。

(R1.7 と R1.6 の時点で書いた同じ見出しの一覧は、記録の file の §10 の R1.8 の項に逐語で移した。)

**R1.9 (`f26c52a2`) → R1.9a** (2026-12-19)。入力: driver の指示 2 点 (PM 1871 の訂正、12-19。新しい PM の決定番号は無い)。設計、
slice、軸、辺は変わらない。M は足していない (code も仕様も新しく読んでいない。M60 は待つ / 待たないを述べていないので変えていない)。

| 点 | 内容 | 入れた所 |
|---|---|---|
| 1 | `fe4a` の **merge だけ**が `fe4b` の前提 2 つの着地を待つ。plan / review / 実装は待たない。`fe0` から `fe3`、`fe2r`、`fe6`、`fe7` は何も待たない。理由は §5.1 の既存の規則 (3 つで待つ)。fragment の slot の単位の日程 (plan は `fe4a` の実装より前、Trigger は「`fe4a` の merge の前」、Re-eval は backstop、独自の plan-review、shell の側の受け方はその単位が設計) | header、§1.6 の slot の行、§2 の外との交点の 2 行、§5.1 (`fe4a` の行の依存の列、順序の段落、辺の段落と「日程」、制約の F4 の規則の隣)、§7.1 の行、§7.2 H20 の trigger、§7.3 |
| 2 | Q4-c の 2 の順序の主張を、navigate の step 21 に届く (cross-document の) `location.assign` に限る | Q4-c の 2、§2 の NAV × PATH、§4 の H6 の lens の仕様の行 (語を足しただけ)、cell `fe4b-submit-then-location-assign` の期待値の注 |

取り下げた文: R1.9 の「`fe4b` より前の slice (`fe0` から `fe4a`、`fe6`、`fe7`) は待たない」と「2 つの前提は form の PR ではないので
制約の『他の form の PR』に当たらない」。R1.9 の項の (i) (ii) (iii) はこの改訂で決着した。
変えなかった所: `fe4b-location-assign-then-submit` (「逆の順」で、上の cell の fixture を引く)、`fe4b-location-assign-twice` と
`fe4b-app-mode-post-fragment-not-same-document` の対照 (form との順序を述べていない)、Q4-d の 5 の iframe の `location.assign`。
確かめていないこと (R1.9a): PM 1871 の訂正の記録そのものは読んでいない (driver の指示による)。cargo は走らせていない。

**R1.9a (`67de6a4d`) → R1.10** (2026-12-19)。入力: R1.9a の 1 回きりの re-check (CRIT 0 / IMP 1 / MIN 6。driver の
`plan-review-fe-R19/step35-R19.md` の E-1 から E-7) と、同じ file が引く PM 1879 (architect の裁定 r1
`handoff/architect/rulings/2026-12-19-fragment-navigation-decided-at-the-engine-navigate-entry.md` を採る)。裁定と `step35-R19.md` は
全文を読んだ。reviewer の指摘の本文は読んでいない。base は `30ef1bfa` のまま。PM 1879 が許した 1 回の改訂で、この後は architect が
裁定に照らして差分を見る (L3 の re-check は無い)。

**直した前提は 1 つ**: 「口に step 16 で終わる navigation が入らないことは、script の `location.*` を直せば足りる」。R1.9a は辺 (b) を
script の fragment navigation に限っていたが、form 自身の GET も step 16 に当たり得る (documentResource は null、Mutate action URL は
fragment を残す)。裁定は、口の意味 (入るのは step 21 に届く navigation だけ) を、口に書く engine の navigate の入口 1 つが step 16 を
先に決めることで保つとした。form の task の本体も同じ入口を呼ぶ。本 memo は不変条件 5 つを写さず、依るものだけを Q4-c の 1 に書いた。

| 決定 | 内容 | 入れた所 |
|---|---|---|
| E-1 (IMP) + PM 1879 | form の GET が fragment navigation になる時、`fe4b` の後は form の intent が 1 枠の先の cross-document の intent を上書きする。engine の navigate の入口 1 つが step 16 を決める (O1) | header。Q4-c の 1 (口の意味、分担)、2 (順序)、3 (task の本体が入口を呼ぶ。documentResource)、4 と末尾の根拠の行。Q4-d の表の step 13 と task の行、3、4 の「前提 2 つ」、5 (shell に条件を足さない)。§1.6 の slot の行。§2 の NAV の invariant、NAV × EVENT、NAV × PATH、外との交点の 2 行。§3 の navigate の step 16 / 21 の 2 行。§4 の H6 の lens の追記、「step 12-26 の入力」の lens の追記、H11 の `fe4b` の行。§5.1 の `fe4a` / `fe4b` の行、辺の段落、辺 (a) (b) の表、「その slice が供給するものの範囲」、「日程」、制約。§5.2 の VM host と shell の行。§5.3 の新しい cell 3 つ (`fe4b-form-get-fragment-navigation`、`fe4b-location-assign-then-form-fragment`、`fe4b-two-forms-later-fragment`) と、`fe4b-two-forms-both-planned`、`fe4b-submit-then-location-assign`、`fe4b-location-assign-then-submit` の fixture と範囲。§6 F19 の (e)。§7.1 の行、§7.2 H18 / H20、§7.3、§7.4 の `fe4b` の `#11-form-navigation` の文。§9 の 4 行。M61 |
| E-2 (MIN) | 「2 つの値が同じ」は、両方が誤っている時に通り、最初の script の `pushState` が正しく残る時に落ちる。条件は裁定の不変条件 2 | Q4-d の 4 の「前提 2 つ」(条件を不変条件 2 の形に)、Q4-d の 5 の旧経路 (base の commit の順 `:300` → `:354` → `:364`)、§6 F19 の (c) (問いと、否定の時の扱い)、§5.1 の辺 (a) の行、§4 の lens の追記、§7.2 H18 |
| E-3 (MIN) | commit の所の一覧に欠けが在る。一覧の home は redirect の PR | §6 F19 の (c) から base の所の列挙を外し、home を redirect の PR の plan にした (読んだ範囲の記録は M60 に残る。欠けの指摘は M61)。§5.1 の辺 (a) の行 |
| E-4 (MIN) | 2 つの cell が `location.assign('#b')` / `('#x')` に依る。辺 (b) の後は口に入らない | `fe4b-app-mode-suppress-reinstate-keeps-body` の「届くこと」(先例から借りるものを限った)。`fe4b-app-mode-post-fragment-not-same-document` を `fe4b-post-fragment-not-same-document` に書き直した (両方の mode、対照を取り下げ、条件の在る所と分担を書いた) |
| E-5 (MIN) | 2 つの cell が「辺の無い `fe4b`」の値を base の値として書く。fragment の cell は completely loaded が要る | `fe4b-document-url-after-redirect` と `fe4b-fragment-navigation-in-submit-listener` の「base の真の状態」、後者の fixture の completely loaded (§4.10.22.3 の step 25) |
| E-6 (MIN) | §5.1 が「`fe4b` は shell の経路に触れない」と書く | §5.1 の経路の表の後の段落 (触れるのは `fe1`、`fe4b`、`fe5`) |
| E-7 | fragment の slot に台帳の行がまだ無い | PM の台帳の行 (本 memo は直さない)。§7.1 の行に、行がまだ無いことと、slot の本文の書き換えが memo の外であることを書いた |

**R1.7 から取り下げたもの**: Q4-d の 5 の (iii) 「app-mode の `navigate` の same-document の判定に、navigate の step 16 の documentResource の
条件を入れる」(G2 の一部)。裁定の不変条件 4 で、辺 (b) の slice の後は shell が drain した要求について step 16 を決め直さない。条件は
step 16 の 1 つの定義の中に在り、drain した要求について評価するのは engine の navigate の入口である。取り下げた所: Q4-d の 5、§3 の
navigate step 16 の行、§4 H11 の `fe4b` の行、§5.1 の `fe4b` の行、§5.2 の shell の行、cell (上の E-4)。memo の §7.3 の「R1.7 で変わった点」の
文は履歴として残した。

**`fe4b` の数 (§4 の H11)**: 規則を書かれたとおりに当て直して 2 のまま (NAV と PATH)。入口と step 16 の判定・適用は前提の program が
入れる形 (規則 1)、task の本体が入口を呼ぶことは付け替え (規則 3)、documentResource を渡すことは既に数えた「口の型の拡張」の中
(規則 4)、足した cell 3 つは検証 (規則 6)。shell の step 16 の条件を取り下げたので、NAV の「shell の drain」の instance は 1 つ減った
(数は変わらない)。cell の数は M61 の (5): `fe4b` は 39 から 42、合計 194。

**着地の前の文言の直し** (architect の明確化と適合の確認、裁定の file の同名の節、2026-12-19): (1) 下の点の答えは不変条件 1〜4 で、
答え (2) の「1 と 2」は裁定の書き誤り。別の slice に切るなら、辺と `fe4a` の merge の待ちは 4 つが揃う最後の slice に付く
(§5.1、§7.3)。(2) §6 F19 の (e): `fe4b` の plan が引数を通してよいのは、step 16 の 1 つの定義が documentResource の条件を既に
評価している時だけ。

**裁定と memo の間で、裁定が解いておらず、決めずに残した点** (R1.10 の時点。答えは上): 辺 (b) が付く slice の中身。裁定の答え (1) は「不変条件 1〜4 を
engine の側の起点について、2 つの shell の両方で成り立たせる slice」、答え (2) は「不変条件 1 と 2 を engine の側の起点について供給する
slice」。`fe4b` は不変条件 4 に依る (取り下げた (iii) の代わり) ので、program が 1 と 2 の slice と、3 と 4 の slice を別に切った場合、どちらに
辺と `fe4a` の merge の待ちが付くかで `fe4b` の正しさが変わる。memo は Q4-c の 1 の (i)-(iv) を「依るもの」として書き、§5.1 と §7.3 に
この点を書いた。

**決定の文面と違う所、足した所** (R1.10): (1) 新しい cell の fixture は、E-1 の例 (文書 `https://h/p?a=1#b`、action なし) ではなく、文書
`https://h/p?a=1` と `action="#b"` にした: E-1 の例は宛先が文書の URL と等しく、navigate の step 14 で replace になるので、entry の
期待値が「push で足される」と書けない。(2) `fe4b-location-assign-then-submit` にも fixture の限定を足した (E-1 は名指していないが、
同じ「どちらも step 21 に届く」前提に依る)。(3) §6 F19 に (e) を足した (辺 (b) の slice の着地の後の main で `fe4b` の plan が確かめる
こと、無い時は merge せず PM に戻すこと)。入口が documentResource を受けない形で着地していた場合、引数を通すのは `fe4b` の plan が書く、
とした (裁定は入口の signature を決めていない)。(4) §7.4 の `fe4b` の `#11-form-navigation` の文に 1 文足した。(5) Q4-d の 3 と §5.1 の
`fe4b` の行の「struct literal の 3 か所」に、辺 (b) の後は 1 か所になることを足した。(6) 「日程」: 始める時期は変えていない (裁定と
PM 1879 は変えていない)。形 (umbrella → 構造 review → plan-review → per-PR plan) だけを書き替えた。(7) §3 の行は足していない (M は
66 のまま。2 行の本文を書き替えた)。

memo の全体は 2821 行から 2923 行、record は 557 行から 631 行 (この項と M61)。preflight: exit 0、§3 の M は 66、hard 0 / soft 0、
citation verify ok 34。

確かめていないこと (R1.10): cargo は走らせていない。code は `30ef1bfa` を `git grep` / `git show` で読んだだけで、fragment navigation も
form の送信も実行していない (M61 の「読んでいないもの / 伝聞」)。新しい cell 3 つと直した cell の「base の真の状態」は code と memo の
既存の記述 (script の入口は navigate しない) を読んだ見込みである。PM 1879 の記録、`dependency-order.md` の v63、台帳の行、redirect の PR の
branch と plan、fragment の program の umbrella (まだ無い) は見ていない。navigate to a fragment の step 4 (Navigation API の navigate
event) が elidex に在るかは見ていない (cell は navigate event が止めない場合で書いた)。
写し (改訂の前): `/private/tmp/claude-501/s/924450710969/scratchpad/memo/2026-12-form-entry-list-umbrella.md.bak-r19a`、同
`2026-12-form-entry-list-umbrella-record.md.bak-r19a`。

memo の §7.3 から移した一覧 (逐語):

**次の review で見てもらう点** (R1.9。R1.8 の re-check の後の 1 回の re-check、PM 1871)

- 前提を直した所の全部: Q4-c の 1、Q4-d の表の step 13 と plan 1-5 の行、Q4-d の 4 の「前提 2 つ」と 5 の旧経路、§1.6 / §7.1 の
  slot の行、§7.2 の H18 と H20、§2 の NAV × EVENT / NAV × PATH と外との交点、§4 の lens の追記。
- §5.1 の辺 (a) (b) の表: それぞれが無い時に `fe4b` が誤ることと、`fe4a` の merge だけが前提の着地を待つこと (R1.9a)。
  Q4-c の 2 の範囲 (step 21 に届く `location.assign`)。
- §6 F19 の (c) の commit の所の一覧 (§8 M60)。
- §5.3 の新しい cell 3 つ、直した 2 つ、前提の側の test との分担。
- §4 の H11: cell の数と `fe4b` の行。

(R1.8、R1.7、R1.6 の時点で書いた同じ見出しの一覧は、記録の file の §10 の R1.9 と R1.8 の項に逐語で在る。)
