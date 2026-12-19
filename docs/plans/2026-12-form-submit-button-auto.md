# fe0 — button の Auto と submit button の判定

2026-12-19、DOM-Codex、L3 下読み用。基点 `3504ad0aa65e76c9abdb3e0540ad1619e5e2e6c7`。
[entry list umbrella](2026-12-form-entry-list-umbrella.md) §1.5 P0-a/b、§6 F1、§7.4 の PR-0。
対象は D13 / `#11-button-type-auto-state`。この文書は実装前の per-PR plan。

## §0. 観測できる差

form 内の `<button commandfor=x>` は現在、type を読むと submit、クリックすると form を送る。
修正後は button を返し、submit を発火しない。明示の `type=submit` なら同じ属性があっても
submit を返す。command の実行機能は追加しない。form owner のある Auto で送信しない場合、
activation は step 3.3 で終わる。owner の無い場合の step 4 以降は `#11-invoker-commands`。

### §0.5 仕様を引いた位置

2026-12-19 に `.claude/tools/webref body html <anchor>` で確認。

| HTML | anchor | 採用する規則 |
|---|---|---|
| §2.3.3 | keywords-and-enumerated-attributes | 欠落、ASCII 大小無視の完全一致、空、無効の順 |
| §4.10.6 | the-button-element / dom-button-type | 3 keyword と Auto、submit button の二条件、activation 3.1–3.3、getter 1–5 |
| §4.10.3 | dom-form-requestsubmit | step 1.1 の TypeError が 1.2 の NotFoundError に先行 |
| §4.10.22.3 | form-submission-algorithm | step 10、11.3–5、12 で method、dialog の結果、action を読む |
| §4.10.22.4 | constructing-form-data-set | step 5.1 の button 除外と submitter の例外。全体の順序修正は fe1 |

## §1. 保存するものと導くもの

**FormControlKind の variant は増やさない。** button の SubmitButton は表示・値モード上の分類。
既存の Auto と明示 submit は同じ分類を保つ。command、commandfor、親の変更で kind を書き直さない。
Auto を保存してもこの三つを読む必要があり、描画や値モードの全 match に枝が増えるためである。
同じ kind のまま `type=submit` から無効値へ変わる例が、この区別を検証する。

1. `elidex-form-core` の button 専用モジュールに private な 4 状態の型と parser を置く。
   `Option<&str>` を受け、submit/reset/button の ASCII 大小無視の完全一致だけが各明示状態。
   前後空白を除かない。空、欠落、未知の文字列、孤立 surrogate を含み
   `DomString::as_scalar` が失敗する値は Auto。文字列への lossy 変換を挟まない。
   `FormControlKind::from_tag_and_type_attr` の button 枝と読取時の判定は同じ parser を呼ぶ。
   Auto / Submit は SubmitButton、Reset は ResetButton、Button は Button に写す。
   input の keyword 対応はそのまま。作成と type 再分類に別々の parser を持たせない。
2. `is_submit_button(dom: &EcsDom, entity: Entity) -> bool` を core へ移す。
   HTML namespace と実際の tag を確認する。input は従来の FormControlState の SubmitButton だけを受け入れる。
   image の誤分類は H1 (`#11-input-image-state`、`#11-input-type-keyword-state-mapping`) に残す。
   button は現在の属性を読む。明示 Submit は true、Reset / Button は false。
   Auto だけは command と commandfor が双方とも無く、直親が HTML select でなければ true。
   親無しも true。祖先、slot の割当先、form owner、disabled、select 内の子の順番に依存しない。
   `EcsDom::has_tag` と `EcsDom::is_html_namespace` を併用し、`get_parent` の一辺だけを見る。
   非要素、消滅した entity、別 namespace は false。button には FCS の付与前でも同じ答えを返す。
   実際の送信処理の disabled / FCS / owner の検査は各呼出側に残す。
3. `EcsDom::with_attribute` と `has_attribute` の既存キー経路を使う。command の内容を解釈しない。
   空文字・無効な command・解決できない ID も存在すれば Auto を抑止する。
   DOM 読取前に属性の可変借用を解放し、JS 実行を挟まない。状態の複製、親変更通知、cache は不要。
4. core の `button_type_keyword` (NEW) は getter 手順どおりまず `is_submit_button` を呼ぶ。
   true なら submit、残りは同じ parser の Reset だけ reset、他は button。明示 Submit が残るのは
   正常な HTML button では到達不能。VM 側は receiver 検査、未 bind 時の既存 fallback、文字列の intern のみ。
   type setter は属性を書く経路を維持する。両関数を elidex-form から再公開する。

### §1.1 読み手と変更点

以下は各 crate の src 相対。基点で `git grep -n SubmitButton -- crates` から
`_tests.rs`、`/tests/`、`tests_` を除くと 22 行、11 ファイル。M6 の旧件数を固定値にしない。
inline test と comment を下表で分離し、別に `git grep -n -E 'is_submit_button|submit_button_attr|native_button_get_type|input_button_label|kind\.as_str' -- crates` を照合した。

| 場所 | 何を問うか / 作業 |
|---|---|
| elidex-form-core lib.rs:65,239,253–265,283,314,941 | variant、input のラベル、分類、型名、作成。button 枝だけ parser 共有。kind の型名を IDL getter として扱わないよう doc を更新 |
| 同 sanitize.rs:275、value_mode.rs:135、validation/mod.rs:153 | 文字処理、値モード、値別検査なしの枝。最後は custom error 処理へ続く。いずれも送信可否を問わない |
| elidex-form focus_snapshot.rs:175、sizing.rs:46、elidex-render builder/form.rs:129、elidex-a11y roles.rs:144 | blur 対象、寸法、描画、role。全 button の共通処理を維持 |
| roles.rs:275、core value_mode.rs:198、form focus_snapshot.rs:393,427、form value_mode.rs:286 | inline test。kind の期待値は維持 |
| elidex-form submit.rs:303–306、lib.rs:66 | 定義を移し、submit モジュールとそのテストは core の定義を import。旧定義と古い欠陥 comment は削除 |
| submit.rs:171–181 | 選ばれた submitter の entry。§4.10.22.4 step 5.1 は button と submitter の同一性を問う。ここは現在の submit 資格を再判定せず、kind と name の既存判定を維持。末尾追加の撤去、disabled / datalist の既存差は fe1 |
| submit.rs:163,197,213–219,236 | dialog の値、action、method の override は既に述語経由。呼ぶたび再判定 |
| elidex-js vm/host/html_form_proto.rs:518–542 | requestSubmit の明示引数。現行の述語 → owner の順を維持。null / undefined の経路は独立 |
| 同 html_button_proto.rs:282–315 | getter の固定既定値付き属性反映を core 問合せへ。setter を経由する更新も試験 |
| elidex-shell content/event_handlers.rs:123–156 | click listener が戻った後の enabled な control に対して submit 枝を述語で選ぶ。例は `Some(_) if is_submit_button(...)`。radio、select、reset、キャンセル済み、非主ボタンの制御を維持 |
| 同 content/form_input.rs:132–157 | submit の発火後に build_form_submission が改めて読む。暗黙送信の入口は触らない |

### §1.2 ファイルの大きさ (親 §5.1)

基点の `wc -l` と編集見込み。今回の構成なら先行 split は不要。実装直前に main と
rustfmt 後の見込みを再確認し、1000 行を超える既存ファイルがあれば、凝集した単位を先に単独 PR で分ける。

| 対象 | 基点 → 見込み | 分け方 |
|---|---|---|
| elidex-form-core lib.rs | 996 → 992 前後 | 262–268 の 7 行を 1 行の分類呼出しにし、module 宣言と re-export で 2 行追加。doc は置換。parser、分類本体と述語は新規 button.rs (約 100 行) |
| 同 lib_tests.rs | 923 → 923 | parser と述語の試験は新規 button_tests.rs (約 180 行) |
| shell content/event_handlers.rs | 953 → 958 以下 | click の guard だけ。テスト本体を入れない |
| shell content_tests.rs | 929 → 932 以下 | 子 module 宣言のみ。click の cell は新規 content_submit_button_tests.rs (約 180 行) |
| elidex-form submit.rs / submit_tests.rs / lib.rs | 591 → 約 580 / 777 → 約 875 / 69 → 約 70 | 定義を移し、override と entry の対照を追加 |
| VM html_button_proto.rs / tests_html_button_proto.rs / tests_form_submit.rs | 401 → 約 400 / 194 → 約 310 / 251 → 約 330 | getter と呼出別の試験 |

## §2. 結合する条件と順序

軸は PRED 一つ。CONTENT / EVENT / PATH は既存の述語の読み出し地点である。
判定の結果は caller 間で持ち回らない。

| 交点 | 壊れ方 | 判別する試験 |
|---|---|---|
| PRED × CONTENT | submit 後の再判定で選ばれた submitter の entry を落とす | submit listener で commandfor を追加。entry は残り、override だけが失効する |
| PRED × EVENT | click の前の答えで送信する | listener が commandfor を付ける場合と外す場合を両方走らせる |
| PRED × PATH | VM getter と shell が異なる型判定を使う | 同じ fixture で getter、requestSubmit、実クリックを別々に観測 |
| PRED × 親・属性 | 再分類が走らないときだけ古い答えを読む | 同じ kind の明示 submit ↔ Auto、再親化、属性の付け外し |

architect 裁定 r2 (2026-12-19)、PM 1896 の順は fe0 → button の候補判定と submittable category
→ reconciliation Slice 1 → fe1。次の単位は core のこの述語を直接使える。
core lib.rs:208 の category と validation/mod.rs:19 の候補判定は今回変更しない。
datalist の除外を先行させない。fe1 の TypeError の期待値は fe0 着地後に確定する。

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §2.3.3 | 1 | missing → Auto | core parser | ✓ | yes |
| WHATWG HTML §2.3.3 | 2 | ASCII case-insensitive submit, reset, button | core parser | ✓ | yes |
| WHATWG HTML §2.3.3 | 3–5 | empty or invalid → Auto, default exists | core parser | ✓ | yes |
| WHATWG HTML §4.10.6 | submit button | explicit submit | is_submit_button | ✓ | yes |
| WHATWG HTML §4.10.6 | submit button | Auto without either attribute and without select parent | is_submit_button | ✓ | yes |
| WHATWG HTML §4.10.6 | submit button | Auto with either or both attributes or select parent | is_submit_button | ✓ | yes |
| WHATWG HTML §4.10.6 | submit button | reset or button | is_submit_button | ✓ | yes |
| WHATWG HTML §4.10.6 | getter 1 | submit | native_button_get_type | ✓ | yes |
| WHATWG HTML §4.10.6 | getter 2–4 | remaining Auto returns button | native_button_get_type | ✓ | yes |
| WHATWG HTML §4.10.6 | getter 5 | reset or button keyword | native_button_get_type | ✓ | yes |
| WHATWG HTML §4.10.6 | activation 3.1 | submit | handle_click | ✓ | yes |
| WHATWG HTML §4.10.6 | activation 3.2–3.3 | reset or return for Auto | handle_click | ✓ | yes |
| WHATWG HTML §4.10.3 | requestSubmit 1.1 | reject non-submit before owner check | html_form_proto | ✓ | yes |
| WHATWG HTML §4.10.3 | requestSubmit 1.2 | submit button with matching or different owner | html_form_proto | ✓ | yes |
| WHATWG HTML §4.10.22.3 | 10, 12 | submitter override or form fallback | submit_button_attr | ✓ | yes |
| WHATWG HTML §4.10.22.3 | 11.3–5 | optional value or null, image deferred H1 | build_form_submission | H1 | yes |
| WHATWG HTML §4.10.22.4 | 5.1 | preserve selected button identity across submit listeners | build_form_submission | fe1 | yes |

**Breadth** K=1, M=17。単一 PR。Full enum の H1 と fe1 は親計画の既存境界。

### §3.1 User-input touch audit

markup、setAttribute、IDL setter、removeAttribute、親の変更、click / submit listener の書き換えが
すべて入力。属性値に JS の再変換をかけない。属性の有無を ID 解決で代用しない。
判定中のイベント発火、木の走査、可変借用、追加の JS callback はゼロ。
button が select の最初の要素の子かどうかで決まる inert と submit button 判定は別の規則。
別 namespace の同名 tag は HTML select として扱わない。

## §4. 受入試験

以下は基点を読んで導いた期待値で、実行結果は未取得。先に試験を足して失敗と対照を記録する。
親計画の cell 名は fe0- を省略。属性なしの同一 button を作り直さずに変化を観測する。

| cell | 操作 | 期待値 |
|---|---|---|
| auto-plain | form 直下、親なし、select 内の div 直下 | true / submit。disabled でも分類は同じ |
| auto-commandfor / auto-command | commandfor=x のみ、command=show-popover のみ、空の各属性、両方 | false / button。requestSubmit は TypeError |
| auto-select-parent | DOM API で HTML select の最初と二番目の子にする | 双方 false / button。SVG select 直下は true / submit |
| invalid-type | bogus、空、空白付き submit、孤立 surrogate | commandfor なしで true、ありで false。内容属性を読み返すと元の値 |
| explicit-submit-commandfor | type=SuBmIt と両属性、親は select | true / submit。reset と button は常に false で各 keyword |
| dynamic-attr | commandfor を追加・削除。command でも反復。両方から片方だけ削除 | true → false → true。片方残れば false |
| dynamic-parent | form → select → form → detach | true → false → true → true。form owner の変化だけでは変わらない |
| same-kind | command あり、IDL type を submit → bogus → submit、属性を削除 | submit → button → submit → button。各時点で述語と一致 |
| request-order | 別 form の Auto に command を付けて requestSubmit、外して再試行 | TypeError → NotFoundError。どちらも submit なし。正しい owner の submit は listener が一度受けて cancel |
| click-commandfor-button-no-submit | form の中の named button を主ボタンでクリック | commandfor ありは submit 0、なしは 1。listener で属性を付けると 0、外すと 1。click の cancel は 0 |
| disabled-at-hit | 最初から disabled の button を同じ座標で hit test | 対象の entity が button と一致し、submit 0。click 回数は問わない |
| disabled-on-click | 有効な button を click listener 内で disabled にする | click 1、submit 0 |
| tail / override | form は GET /base、button は POST /override、name=b、value=v | 素の Auto は b=v が一度、POST /override。submit listener で command または commandfor 追加後も b=v が一度、GET /base。明示 submit で POST /override に復帰 |
| dialog | dialog 内 form の method=dialog、button の value=v | 同じ button に commandfor を追加し、次に type=submit を設定。Some(v) → None → Some(v)。値なしは None |
| input guard | input type=submit に command と commandfor、type=text/reset/button、div | submit だけ true。既存 input 型の表示と値を保つ |

- core の単体試験で parser と predicate を検査。elidex-form の submit_tests.rs の
  `navigate` で tail と override を検査。tail と dialog の両方で type のない HTML button を作り、
  同じ属性から `FormControlState::from_element("button", &attrs)` を構築する。raw attribute と
  親だけが変わる条件を含める。既存の `dialog_form` と `make_submit_button` は
  input type=submit の対照として残す。
- VM の tests_html_button_proto.rs と tests_form_submit.rs。Document に接続し、例外の型と
  DOMException.name を区別する。成功時の listener は preventDefault で外部送信を避ける。
- shell は content_tests.rs:180 の MouseClickEvent 経路と実レイアウトを使い、子要素のない固定位置の
  button を hit させる。初期状態が有効な場合だけ click 1 回を確認する。最初から disabled なら
  同じ座標の hit test で対象を確認する。submit listener がキャンセルし回数を記録する。
  VM の click() だけで shell の分岐を通ったことにはしない。
- tail / override の shell 試験は `build_test_content_state_with_url` にローカルの受信側を基準とする
  文書 URL を渡す。クリックの前に `test_network()` が返す NetworkHandle を Rc に包んで
  `state.pipeline.network_handle` の切断済みハンドルと差し替え、受信確認まで NetworkProcessHandle を保持する。
  同じ MouseClickEvent を通す。submit をキャンセルせず、受信側で method と
  path/query を記録する。submit listener 内で command または commandfor を追加した場合は、
  修正前の POST /override が GET /base?b=v に変わることを確認する。
  command を click 中に付けたときは activation の前なので submit 自体が 0 回になる。

## §5. 実装と着地条件

1. 赤と対照を取得し、parser と core の述語、re-export をまとめる。既存の input 既定値は変えない。
2. getter と click を切り替え、末尾追加は維持し、動的更新の試験を通す。requestSubmit は caller を増やさず既存経路で観測。
3. §1.1 の grep を再実行。意味の読み手による kind 直接比較、VM に残る type の独自列挙、
   command / 親変更に連動する書き手が無いことを diff で確認する。対象 crate の試験、Stage 1–2、独立 gate を通す。
4. 親 §7.4 に従い、D13 を上の試験とともに閉じる。invoker-commands には form owner がある
   **非 submit の Auto** が step 3.3 で停止することを追記する。`#11-form-owner-ecs-component` の発火を fe0 で記録し fe1 へ引き継ぐ。この program では閉じない。
   submit.rs:173 は変更しないため `#11-implicit-submission-default-button-and-field-count` の trigger 記録は fe1、閉じるのは fe5。
   candidate、image、entry の残件は閉じない。
