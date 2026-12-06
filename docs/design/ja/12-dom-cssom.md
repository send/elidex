
# 12. DOM API & CSSOM

DOM と CSSOM はページの内容とスタイルをスクリプトに公開する。各 handler はその領域の操作を実装する。言語バインディングから操作を呼び、効果を呼び出し元の agent に渡す契約は ScriptSession が定める（第13章）。

## 12.1 DOM APIアーキテクチャ

JS と Wasm のバインディングは receiver と引数を変換し、共通の DOM 操作を通じて現在の ECS 状態を読むか、変更を同期に適用する。

### 12.1.1 DomApiHandlerプラグイントレイト

各DOM APIメソッドはDomApiHandlerトレイトに準拠するプラグインとして実装され、他のすべてのelidexプラグインと同じデュアルディスパッチパターンに従う：

```rust
#[elidex_plugin(dispatch = "static")]
pub trait DomApiHandler: Send + Sync {
    fn method_name(&self) -> &str;
    fn spec_level(&self) -> DomSpecLevel;
    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError>;
}

pub enum DomSpecLevel {
    Living,       // DOM Living Standard: querySelector, addEventListener等
    Legacy,       // レガシーAPI: getElementsByClassName (live), attachEvent等
    Deprecated,   // 危険: document.write, document.all等
}
```

これは各DOMメソッドが個別にトグル可能であることを意味する。elidex-appはレガシーDOM APIをコンパイル時に除外でき、elidex-browserは互換レイヤー経由でそれらを含む。

### 12.1.2 コア vs 互換 DOM API

| API | コア | 互換 | 備考 |
| --- | --- | --- | --- |
| querySelector / querySelectorAll | ✓ | — | 静的NodeList（スナップショット）を返す。主要クエリAPI。 |
| getElementById | ✓ | — | IDコンポーネントによる直接ECSルックアップ。ファストパス。 |
| addEventListener / removeEventListener | ✓ | — | ECS EventTargetコンポーネント。標準イベントフロー。 |
| createElement / createTextNode | ✓ | — | 適切なコンポーネントを持つ新しいECSエンティティを生成。 |
| appendChild / insertBefore / removeChild | ✓ | — | 木を同期に更新し、該当する childList レコードを操作順にキューに積む。 |
| getAttribute / setAttribute | ✓ | — | 現在の属性を読むか、値を同期に適用する。 |
| MutationObserver | ✓ | — | 変更時にレコードをキューに積み、microtask checkpoint でコールバックを配信する。 |
| classList / dataset | ✓ | — | ECS Attributesコンポーネントに裏打ちされた便利API。 |
| innerHTML / outerHTML | ✓ | — | シリアライゼーションとフラグメント解析。フレームワークで広く使用。 |
| getElementsByClassName (live HTMLCollection) | ✗ | ✓ | 読む時に root の版を照合し、古くなった結果を更新する。 |
| document.write / document.writeln | ✗ | ✓ | パーサーストリームを中断。パイプラインに対して極めて破壊的。compatシムはinnerHTMLにシリアライズ。 |
| document.all | ✗ | ✓ | 有名なquirk：typeof document.all === "undefined"なのに存在する。互換のみ。 |
| element.attachEvent / detachEvent | ✗ | ✓ | IEレガシー。addEventListenerにシム。 |

> **Phase 0 サーベイ結果（第29章 §29.4）:** document.all 0%（Deprecated分類検証済み、初回削除サイクル候補）、document.write JA 12.4% / EN 5.3%（compat-only 分類が適切であることを確認）。

### 12.1.3 ECS統合パターン

セレクターは現在の木を読む。属性の書き込みは呼び出しから戻る前にエンティティを更新するので、直後の検索は新しい値にマッチできる。操作が生んだレコードを agent が受け取り、§13.3 の手順で observer 通知を予約する。

### 12.1.4 Shadow DOMとWeb Components

Shadow DOMはWeb Componentsの基盤であり、モダンWebフレームワークで活発に使用されている。ECSはシャドウルートを別のツリースコープとしてモデル化できる：

```rust
pub struct ShadowRoot {
    mode: ShadowRootMode,  // OpenまたはClosed
    host: EntityId,         // このシャドウルートを所有する要素
}

pub struct TreeRelation {
    parent: EntityId,
    first_child: Option<EntityId>,
    next_sibling: Option<EntityId>,
    shadow_root: Option<EntityId>,  // このエンティティがシャドウツリーをホストする場合
    tree_scope: TreeScope,           // このノードが属するスコープ
}
```

Shadow DOMサポートはelidex-appにも重要。アプリケーションUIのコンポーネントカプセル化を提供する。実装はPhase 3に予定（第3章）。

## 12.2 CSSOM（CSS Object Model）

CSSOM handler も DOM と同じ操作・寿命の契約に従う。書き込みはスタイルシートやインライン宣言に同期に反映し、スタイル解決が参照する版や無効化状態を更新する。

### 12.2.1 CssomApiHandlerプラグイントレイト

```rust
#[elidex_plugin(dispatch = "static")]
pub trait CssomApiHandler: Send + Sync {
    fn method_name(&self) -> &str;
    fn spec_level(&self) -> CssomSpecLevel;
    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError>;
}

pub enum CssomSpecLevel {
    Living,       // CSSOM Living Standard（全現行API）
    // 将来: Legacy, Deprecated — 必要時のためにアーキテクチャ準備済み
}
```

### 12.2.2 CSSOM APIカバレッジ

| API | コア | 備考 |
| --- | --- | --- |
| element.style | ✓ | インライン宣言の CSSStyleDeclaration。ラッパーの一意化で SameObject を保ち、setter は宣言を同期に更新する。 |
| window.getComputedStyle() | ✓ | 算出スタイルを参照する読み取り専用のライブなビュー。必要な再計算を経て現在の値を返す。 |
| document.styleSheets | ✓ | スタイルシートの所有者に対応する安定したラッパーを公開する StyleSheetList。 |
| CSSStyleSheet.insertRule() / deleteRule() | ✓ | ルール一覧をその場で更新し、影響するスタイル入力を無効化する。 |
| CSS.supports() | ✓ | PluginRegistryへのクエリ。指定プロパティ/値のCssPropertyHandlerが存在するか確認。 |
| CSSStyleSheet()コンストラクタ | ✓ | Constructable Stylesheets。新規ECSエンティティを生成。Shadow DOMスタイリングの基盤。 |
| element.computedStyleMap() (CSS Typed OM) | ✓ | CSSNumericValueベースの型安全アクセス。文字列パースオーバーヘッドなし。P2優先度。 |
| element.style.cssText | ✓ | 1 回の CSSOM 操作としてインライン宣言ブロックを置き換える。 |
| getComputedStyle().getPropertyValue() | ✓ | 個別プロパティ読み取り。PluginRegistry経由でCssPropertyHandlerプラグインにディスパッチ。 |

CSSOMは現在すべてcoreでcompat APIがない。数十年にわたるレガシーAPI（document.all、attachEvent、ライブコレクション）を蓄積したDOMと異なり、CSSOMは比較的若くクリーンである。ただし、CssomSpecLevel enumはLegacy/Deprecated階層のアーキテクチャ的準備を含む——例えばIE時代の`element.currentStyle`や`element.runtimeStyle`がcompatに必要になった場合に対応可能。

> **Phase 0 サーベイ結果（第29章 §29.2, §29.5）:** width/height属性が60%以上のサイトで使用されており、presentational hints対応はP0要件。StyleSystemはスタイル解決時にこれらをCSS初期値として扱う必要がある。

### 12.2.3 スタイルシートのECSモデル

スタイルシートはECSにエンティティとして格納され、DOMノードと同じセッション仲介パターンが使える：

```rust
pub struct StyleSheetData {
    owner: StyleSheetOwner,       // <link>, <style>, またはconstructable
    rules: Vec<CssRuleEntity>,    // 各ルールもエンティティ
    disabled: bool,
    media: MediaList,
}

pub enum StyleSheetOwner {
    LinkElement(EntityId),        // <link rel="stylesheet">
    StyleElement(EntityId),       // <style>
    Constructed,                  // new CSSStyleSheet()
}
```

ルールの挿入に成功すると、同じ呼び出しスタック内で一覧から新しいルールを読める。スタイルシステムは影響するスタイルを解決する際に更新済みのスタイルシートを使う。
