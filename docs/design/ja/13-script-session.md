
# 13. ScriptSession：統一的なScript ↔ ECS境界

スクリプティングレイヤーはブラウザエンジンで最も複雑な部分であり、elidexの「レガシーを切る」哲学が最も大きなインパクトを持つ領域である。設計はエンジン全体で使われる同じ三層パターンを適用する：モダンな標準のためのクリーンなコア、レガシーのためのプラガブル互換レイヤー、そして両方を統合するデュアルディスパッチプラグインシステム。

| レイヤー | コア（モダン） | 互換（レガシー） | 切断境界 |
| --- | --- | --- | --- |
| HTML | HTML5 Living Standard | 非推奨タグ → HTML5 | HTML5仕様 |
| DOM API | DOM Living Standard | ライブコレクション、document.write、レガシーイベント | DOM Living Standard vs レガシーquirks |
| CSSOM | CSSOM Living Standard | （現在なし。将来のcompat用にアーキテクチャ準備済み） | CSSOM仕様 |
| ECMAScript | ES2020+（let/const、arrow、async/await、modules、class） | Annex Bセマンティクス、未宣言の名前への代入、thisの変換、mapped arguments、with、arguments.callee | ES2020ベースライン + Annex B境界 |

標準Web APIはスクリプトにオブジェクト指向のビューを提示する（Node → Element → HTMLElement継承、CSSStyleDeclaration、CSSStyleSheet階層）が、elidexの内部はデータ指向（ECSエンティティID + 型付きコンポーネント配列）である。このインピーダンスミスマッチはすべてのObject Model APIに現れる：DOM、CSSOM、および将来のOM（Selection、Range、Performance等）。

ScriptSession は DOM、CSSOM、将来の OM に共通する、言語バインディングとエンジン非依存の操作の境界である。スクリプトで属性を設定し、直後に読むと新しい値が返る。対象を監視する observer はコールバックの実行前でも `takeRecords()` でレコードを取り出せる。

## 13.1 アーキテクチャ

```text
JS バインディング ─┐
                   ├── ScriptSession ── 共通の DOM / CSSOM 操作 ── ECS
Wasm インポート   ─┘                            │
呼び出し元の agent ◀── 適用済みの操作が生んだ効果を順に渡す ──┘
```

| 責務 | 契約 |
| --- | --- |
| 書き込みとその効果 | 操作を同期に適用する。影響する版を更新し、レコードや寿命の変化を操作順に呼び出し元の agent に渡す。スクリプトは直後の読みで変更を観測できる。描画は自身の phase で ECS を読む。 |
| エンティティの受け渡し | session はエンティティとコンポーネント種別を、handler の引数・戻り値に使う不透明な番号に対応付ける。Wasm のインポートはこの境界で ABI のハンドルを変換する。 |
| JS ラッパーの同一性 | 同じ realm で `element.style` などの SameObject 属性を再取得すると同じ JS オブジェクトが返る。VM は owner、kind、subkey でラッパーを一意にする。ECS コンポーネントへの移行には agent-scoped World が必要で、移行後も realm を区別する。 |
| ライブなビュー | 読むときに参照元の版を前回構築時の版と比較し、異なれば再構築する。要素の集合や順序を変え得る操作は、ビューが照合する版を進める。スナップショットは問い合わせ時の集合を保つ。 |
| 寿命 | VM は JS ラッパーの到達可能性と登録の種別に従ってトレース・回収する。エンティティの番号と解析済みスタイルシートのキャッシュは session が持つ。エンティティの解放処理は対応する session の項目を消す。両者の寿命は独立している。 |

## 13.2 操作の契約

バインディングは receiver と引数をエンジン非依存の値に変換する。例えば `appendChild` の DOM handler は番号からエンティティを引き、木の操作を実行し、その効果を順に記録する。子の移動では、元の親からの削除に続いて新しい親への挿入のレコードが生じ得る。JS ブリッジはスクリプトに戻る前に適用済みの操作のレコードを引き取り、対応する observer のキューに積む。

`SessionCore::get_or_create_wrapper` が返す `JsObjectRef` は handler 呼び出しでエンティティを渡すための番号である。JS バインディングは戻り値の番号をエンティティに解決し、その realm の wrapper を取得する。VM の unbind は登録種別に応じて key を破棄し、GC は wrapper の到達可能性を扱う。session 側の `release(entity)` はそのエンティティの番号とスタイルシートのキャッシュをまとめて解放する。本番での解放経路は `#11-session-identity-map-entry-never-released` が扱う。

JS と Wasm のどちらも同じ操作を通り、呼び出した agent への効果の引き渡しまで完了することが条件となる。session を引数に取ることや dispatch 関数を通ることだけでは、引き渡しは保証されない。実装では `SessionCore` の `push_notify_record` と `take_notify_records` で適用済みの操作のレコードを受け渡す。Wasm 呼び出しでの引き渡しの欠落は `#11-wasm-dom-op-mutation-records-not-delivered`、共通操作を迂回する書き込みは X32（`#11-ecs-component-write-capability`）、残存する遅延書き込みバッファの削除は `#11-session-mutation-buffer-no-producer` が扱う。

## 13.3 イベントループとの統合

1. レンダラーは各 task source から仕事を集める。イベントループはスケジューリング方針に従って実行可能な task を選び、ECS を所有するスレッドで実行する。DOM・CSSOM の操作は microtask からの呼び出しも含め、スクリプトの実行中に同期に適用する。
2. 変更に関心のある observer がいなければ、レコードを積む処理は通知を予約せずに戻る。該当する observer がいれば、その各キューにレコードを積む。agent で通知 microtask が予約済みなら、後のレコードもその配信の対象に加わる。未予約ならその場で予約する。microtask checkpoint では途中で追加されたものも含め、キューが空になるまで先頭から実行する。通知の予約がまだない場合、監視対象の変更より前に積まれた Promise reaction は通知より先に、変更の後に積まれた reaction は通知より後に走る。[DOM のレコードのキューイング](https://dom.spec.whatwg.org/#queue-a-mutation-record)・[DOM の通知 microtask の予約](https://dom.spec.whatwg.org/#queue-a-mutation-observer-compound-microtask)・[HTML の microtask checkpoint](https://html.spec.whatwg.org/multipage/webappapis.html#perform-a-microtask-checkpoint)
3. 描画の機会には、設計上、style・layout・paint の前に animation frame のコールバックを走らせる。その中の書き込みも同期に適用する。レンダラーは document の版と、アニメーション・スクロール・canvas などの明示的な描画入力を確認して再描画を判断し、できた DisplayList を compositor に渡す。時間が残れば idle callback を実行できる。frame と idle のコールバックの phase は設計上の目標で、`M4-13:#raf-tick` が扱う。

スクリプトと checkpoint が終わった状態をレンダラーが一貫して観測できるのは、各 phase の所有者が決まっているためである。IPC・I/O の収集と次のイベントまでの待機を含む全体の位置付けは第5章 §5.4.2 に示す。
