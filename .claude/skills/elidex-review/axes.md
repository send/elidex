# elidex review axes — SSoT

5 axis 定義、`elidex-review` (post-impl diff) + `elidex-plan-review` (pre-impl plan-memo) 共有。

Lifecycle (Step 1.5 / 2 agent prompt template / 3 / 3.5 / 4 / 4.5 + anti-patterns) は `./workflow.md`。SKILL.md は axes.md + workflow.md を参照する thin wrapper。

Agent prompt は「Read axes.md Axis N → apply `Detect` の `[diff]`/`[plan]`/`[both]` context tag に該当する entry を input に適用 → output format で結果」。Section-header tag (e.g. `Sub-check 2b [both]`) は section 内 entry の **default**、per-entry tag (e.g. `- [plan] ...`) が付いている entry はそちらが override する。Axis 番号は安定 (renumbering NG、SKILL.md が参照)。 In plan-drift mode (`SKILL.md`) a `[both]` entry is read as a drift check against the memo, and a `[diff]` entry runs in full.

**Fix 提案禁止 (Step 3.5 で行う) — output format の `Suggested fix` field の意味**: 各 axis の Output format には `Suggested fix` / `ECS-native alternative` / `Recommended action` 等の field が含まれるが、これらは **agent が input を読んで発見した raw suggestion** であって philosophy-aligned な user-facing 推奨 fix ではない。User-facing 推奨 fix は Step 3.5 (philosophy alignment re-evaluation) で構築される。Agent は raw suggestion を input として記録するに留め、「これが推奨 fix です」と endorse しない (smallest-patch bias 防止)。

**`memory/...` reference convention**: 本 file で `memory/X.md` と書かれている path は **CLAUDE Code per-user memory dir** (`~/.claude/projects/<encoded-repo-path>/memory/X.md`) を指し、git tracked な repo file ではない。Project member は CLAUDE memory dir で該当 file を read 可能、cross-dev reader (memory dir なし) は inline context summary に依拠する形。

## Common: severity calibration

- **CRIT** — merging で immediate damage / spec contract 違反 / Layering mandate 違反 (incident-derived) / build break。push gate / plan gate で mandatory fix
- **IMP** — fix-or-something-tangible-breaks: design 原則違反 (ECS-native lens / ideal-over-pragmatic) で observable consequence、single-pass external review (Codex) で flag される候補
- **MIN** — preferable but no concrete consequence: 軽微 style / 雑然
- **FP** — agent 過剰反応 / context 不足 / 既 design 決定 / user 既明示意図あり (Step 3.5 では skip)

## MECE 整理ルール (axis 重複の所有権)

- **lesson #276 ObjectKind variant overuse** → Axis 2 専属 (Axis 5 では検出しない)
- **Test data-flow gap (test が依拠する state が実 mutation path で populate されない)** → Axis 2 sub-check 2b 専属 (the underlying problem)
- **Test drop / workaround を pragmatic shortcut として選択** → Axis 3 専属 (the response choice — broken assumption 自体は Axis 2 が catch)
- **Symptom-level patch when root fix is in-context** → Axis 3 専属 (Axis 2 で data-flow gap 検出 → Axis 3 が対応方法を評価)
- **Past lesson 違反** (lesson #235 trait cascade 等) → Axis 5 (lesson #276 を除く)
- **Host-side OO inheritance** → Axis 1 sub-check 1a + Axis 2 sub-check 2a 両 flag (genuine overlap、Step 3.5 で subsumption)
- **ブラウザへの言及の根拠 (spec / ECS 原則 / 実測) と等級** → Axis 2 sub-check 2d 専属 (Axis 4 は citation の正しさだけを見る、Axis 3 は扱わない)
- **page content (script / markup / CSS / network の応答) から作れる条件での release abort (PM 584 (5) / PM 976)** → **Axis 3 専属** (`/code-review` の一般の panic 指摘とは別に、「page content から到達できる + ideal-over-pragmatic」の角度を Axis 3 が持つ)
- **docstring-stated 契約 ↔ body 違反** (promise-returning native の `Result` swallow 等) → **Axis 3 専属** (generic "wrong value on error" は /code-review、「自 file 契約違反 + ideal-over-pragmatic」design 角度が Axis 3 領分)

---

## Axis 1 — Layering mandate

**Purpose**: 2 つの layering 軸を扱う (Sub-check 1a + 1b、独立判定)。Axis 2 の 2a/2b と同じ shape。

**Reference**: `CLAUDE.md` § "Layering mandate" / `memory/m4-12-architectural-drift-incident.md` (PR #151: 4 R-loop × 17 IMP findings before drift detected) / `memory/reference_elidex-js-core-strict-only.md` (D-17b-r2 由来、core/compat split judgment axis)

### Sub-check 1a: Engine vs Host `[both]`

Rule: CLAUDE.md § "Layering mandate" — "VM host/ は engine-bound 責務のみ" 段落 (DOM algorithm は engine-indep crate 経由)。

- `[both]` `vm/host/*.rs` に 10+ LoC の loop / walker / state machine / coercion algorithm を新規追加または拡張 (diff: 該当行、plan: §Body/§Implementation 記述)
- `[both]` `EcsDom::traverse_descendants` / `find_by_id` / `with_attribute` 等の direct call が marshalling 用途 (entity 取得 / 単純 attribute read / wrapper 生成) を超える
- `[both]` 新規 fn が DOM mutation / selector matching / form validation / live-collection walker / label association / constraint validation 等を `vm/host/` で実装
- `[both]` 既存 engine-indep crate に類似 API があるかの確認・経由明示の有無
- `[plan]` plan §"Layering check" / §"Architecture" に既存 crate API への mapping 表が欠落 (MIN)

**Acceptable exceptions (1a)**: engine 自体 (boa_engine / hecs 等 low-level) / legacy code 変更無し

### Sub-check 1b: Core vs Compat `[both]` (design doc §14.1)

Rule: CLAUDE.md § "Layering mandate" — "Core vs compat split" 段落 (elidex-js core = ES2020+ strict-only baseline、LegacySemantics は compat plugin 領域 = core の経路への実装は NG、許される形は下の Acceptable exceptions (1b))。

- `[both]` core VM (`crates/script/elidex-js/src/vm/` 内、`host/` 除く) と、`compat-webapi` の後ろに無い compiler / parser / scope / lexer で LegacySemantics 機能 (`this` の変換 / 宣言の無い名前への代入 / Annex B / sloppy direct-eval scope injection / ブロック内の関数宣言の hoisting / `arguments.callee` / `with` 文 / `__proto__` accessor / RegExp legacy / 文字列HTMLメソッド 等、一覧は `docs/design/ja/14-script-engines-webapi.md` §14.1、挙動の違いの全表は `docs/plans/2026-12-vm-legacy-semantics.md` §5) を実装 → **CRIT/IMP** (compat plugin 領域に移管 OR drop)。core の命令の本体・inline cache・frame に legacy のための strictness の実行時の判定があれば、置き場所によらず **CRIT/IMP** (PerformEval の strictness の導出は次の bullet のとおり対象外)
- `[plan]` plan-memo で **sloppy direct-eval の caller-env scope injection / sloppy mode flag / Annex B 専用 dispatch path / ブロック内の関数宣言の hoisting 専用 opcode** 等の legacy motivation で defer slot 立てる案 → **IMP** (core では不要、compat plugin 着手まで slot 不要)。direct/indirect eval 区別そのものは対象外: spec が strictness を経路ごとに別導出する (ECMA-262 PerformEval: 直接のみ `strictCaller` を継ぐ) ことを motivation とする区別は core が持つ (CLAUDE.md「Core vs compat split」の motivation test) → finding にしない
- `[plan]` plan-memo の `FrameKind` / opcode / dispatch path 拡張案が "sloppy direct-eval の caller-env scope injection" "`this` の変換" "ブロック内の関数宣言の hoisting" 等 LegacySemantics 機能を motivation にしている → **IMP** (core scope 外、`memory/reference_elidex-js-core-strict-only.md` 参照)。同じ拡張でも motivation が PerformEval の strictness 導出 (direct は `strictCaller` を継ぎ indirect は source directive のみ) に従う direct/indirect eval 区別なら core の責務 → finding にしない (CLAUDE.md「Core vs compat split」)

**Acceptable exceptions (1b)**: motivation が "compat plugin 設計時の hand-off note" として明示されている (= "本 slot は LegacySemantics plugin 着手時に再評価" と書かれている) → FP-allowed。LegacySemantics の code が `vm/legacy/` にあり、`compat-webapi` の後ろで、compile 時に選んだ名前付きの命令 (core の最後の命令の後ろに足す) だけで core に繋がる形、AnnexB の builtin を feature と policy の後ろで install する形、および LegacySemantics / AnnexB の計画が持つ、compat 層の中で直す違いの slot → finding にしない。legacy 用の `FrameKind`、何でも運ぶ汎用の escape 命令、core の命令の本体の中の legacy の枝は、feature の後ろでもこの例外に入らない

### Output format

```
[CRIT|IMP|MIN|FP] <file:line | plan-memo §section> — <sub-check 1a/1b short label> in <context>
  Suggested fix: <which engine-indep crate API OR new helper, OR compat-plugin hand-off>
```

---

## Axis 2 — ECS-native lens

**Purpose**: OO browser engine pattern (inheritance + virtual dispatch + observer registry) を直訳しない。ECS first principles で設計。**component data-flow integrity (read/write balance) と、既存ブラウザを根拠にする判断の等級 (sub-check 2d) もこの axis 所属**。

**Reference**: `CLAUDE.md` § "Design philosophy: ECS-native first" / `memory/feedback_ideal-over-pragmatic.md` / `memory/feedback_objectkind-resolution-uniformity.md` (lesson #276)

### Sub-check 2a: OO pattern direct translation `[both]`

- 新規 trait に OO observer pattern marker (`*Observer` / `*Listener` / `*Subscriber` + `Vec<Box<dyn>>` registry shape)
- Inheritance hierarchy 風 trait + single concrete impl (over-abstracted; ECS では component pattern が natural)
- `ObjectKind` variant 追加で state shape が unique でないもの (ECS component + brand-check 統一が原則、**lesson #276 専属**)
- Class-owned mutable state を struct member field で保持 (ECS では Component-on-Entity が natural)
- **per-entity 状態を entity-keyed side-store/registry (HostData `*_cache` / `*Registry` / `HashMap<entity, _>`) に持たせる** で `Send + Sync` かつ per-VM identity handle でない → ECS component が正 (CLAUDE.md § "Side-store→component 判定ルール")。boa `HostBridge` side-store の VM 直訳が典型罠 (D-21 R3 CRIT)。**例外 (FP-allowed)**: (a) per-VM identity handle (VM `ObjectId` 保持の wrapper-cache 群 ~25 — `world_id` discriminator 解禁まで HostData が正 ⚠ **SUPERSEDED 2026-06-30 PR #434 `docs/plans/2026-06-agent-scoped-ecsdom-world.md`**: world_id 撤回 → 解禁条件は agent-scoped `EcsDom` World、component は既存 `WrapperKey {owner,kind,subkey}` + `realm` keying。HostData が interim 正は不変、解禁は B1 実装時) / (b) shared cross-cutting state (cookie jar / `NetworkHandle` 等 per-entity でない session 資源)。詳細 = CLAUDE.md 参照
- OO → ECS idiom 翻訳が抜け (subscriber registry → marker component + system query、observer fan-out → version counter + lazy detection、virtual dispatch → typed entity ECS query)

### Sub-check 2b: Component data-flow integrity `[both]`

変更が ECS component field を read する場合、その field の write-path (全 mutation source) が新規/変更 path で reconcile されることを確認。**Step 1.5 mental dry-run の出力 (`<dry-run-file>`) を必ず incorporate**。

各新規 read (`fcs.X` / `Attributes.Y` / `ElementState.Z` 等) に対して以下 procedure を実行:

1. SoT (source-of-truth) 候補を列挙 (例: `FormControlState.name` の SoT は content attribute `name`)
2. SoT を変更する全 path を列挙 — typical mutation sources:
   - IDL property setter (`input.name = 'q'`)
   - `setAttribute` direct call
   - HTML parser path (`innerHTML` / `outerHTML` / `DOMParser` / initial document parse)
   - `MutationDispatcher` consumer callbacks
   - Bulk init (`init_form_controls` 等の attach-time hook)
3. 各 path で field が正しく reconcile されるか確認 — 該当変更が SoT 側を patch しているなら derived field の reconciliation hook 必要
4. 1 path でも抜けがあれば **IMP** (read 側が現実に存在しない state を仮定する形)
5. 「全 path 単一 reconciler 経由 (MutationDispatcher 等)」OR「全 path 個別 update」のいずれかに揃えば OK

**例 (D-29 ケース)**: `[IMP] plan §E-8 — fcs.name read depends on input.name IDL setter sync which does not exist; root fix = mutation-driven FCS reconciliation, symptom fix = 個別 IDL setter patch (regression risk)`

### Sub-check 2d: Authority source `[both]` (= CLAUDE.md の「authority-source sub-check」)

`CLAUDE.md` 至上命題 (ECS ベースのブラウザの価値の検証) の review 側。**IMP/CRIT の等級はここが唯一の正** (CLAUDE.md・hook・ratchet は等級を持たない)。根拠の順位は (1) 仕様 → (2) 仕様が沈黙なら ECS ベースのブラウザとしてどうあるべきか (CLAUDE.md Design philosophy) → (3) それでも決まらない時だけ既存ブラウザの実測を「証拠」として記録。

既存ブラウザへの言及 (エンジン名、または「全ブラウザがそうする」型の一般句。検出語彙は hook と `.claude/tools/ecs_mission_ratchet.py` が正) を 1 件ずつ次の class に分類し、class で等級を決める。tag は書き手の自己申告であって分類ではない — tag と中身が食い違えば中身の class で等級付けする:

| class | 中身 | 等級 |
|---|---|---|
| S | 仕様が決めている点に、ブラウザ名が冗長に添えてある | MIN (名前を外す) |
| E | 仕様が沈黙している点の実測を、証拠として label 付きで記録 | OK (`[evidence]`) |
| C | 非標準の互換挙動を compat 層に置いている | OK (`[compat]`)。core crate / core の要件に置いていれば T |
| T | ブラウザの「振る舞い」を core の要件・受け入れ条件・テスト期待値・defer slot の目標にしている。仕様が決める点でブラウザの実測を gate にする (「先に測ってから直す」) のも T | **CRIT** |
| D | ブラウザの「構造」(パイプライン順・状態の置き場所・registry・プロセスモデル・定数) を設計の根拠にしている | **CRIT** |
| X | `[contrast]` / `[history]`: elidex の設計を既存ブラウザと対比する、または来歴を記す (根拠にはしていない) | OK (tag 付きで)。中身が根拠になっていれば T / D |
| N | ブラウザでない (UI の chrome、caret blink、UA 文字列、survey data 等) | — |

1 件の等級 = max(下の bullet が付ける等級, その class の等級)。

- 追加行のブラウザ言及に tag が無い → **IMP**。新規の tag 無し行は Write/Edit なら hook が止め、それ以外 (Bash 経由等) も `tools` job の ratchet が PR を赤にする (seed 済みの既存行は allowlist で通る。赤は merge を止めない — CLAUDE.md「買えるものの範囲」)。review でしか捕まらないのは、中身と食い違う tag、tracked でない plan 本文の引用、次の bullet の編集
- ratchet の **捕捉範囲を縮める編集** → **IMP** (T/D 行に関わるなら CRIT)。ratchet 自身には見えない。例: `.claude/tools/ecs-mission-allowlist.tsv` への行の追加 (例外 2 つ (`--add-new` / `--relabel`) の定義は `ecs_mission_ratchet.py` の docstring が正)、既存行の class を軽い側へ書き換える (T/D → S/E/C/N) か T/D 行の slot を外す・閉じた / 無関係の slot へ移す (重い側への訂正と、より具体的な open slot への移動は等級を付けない)、`ecs_mission_ratchet.py` の `SELF_FILES` (scan しない file の列) への path の追加、分類器の語彙を狭める・例外 (`TOOL_NAMES` / `UA_STRIP` / N の分岐) を足す。allowlist は縮むだけ — 直し方は tag を付けるか名前を外すこと。分類器は hook と同時にしか変えない (parity test)
- 語彙の分類器は「床」であって母集団ではない。母集団の定義と定期 sweep は `ecs_mission_ratchet.py` の docstring が正 (ここに sweep の周期を書き写さない)。語彙に無い言い回しでも、既存ブラウザの振る舞いを根拠にしていれば上の class で等級付けする
- **再キーは追加ではない**: 行のキーは (path, 行全文) なので、同じ diff で消えた行と、ブラウザ名を含む文 (節) が同じで path か行の他の部分だけが変わった行の組 (分割・rename・同じ行の別の箇所の編集) は、新しい行を中身で分類し直して引き継いだ class と一致し、slot も引き継いでいれば、追加としての等級を付けない (class が変わるなら上の bullet、中身の class の等級は常に付く)。ratchet を入れた PR の seed も追加として等級付けしない (分類は sweep と PM の決定による)。seed では tag の無い X の行を N として記録している (allowlist の class は S/E/C/T/D/N)
- `[plan]` 仕様が沈黙している判断で、(1)→(2)→(3) の順に何を引いたか (仕様の節 / ECS 原則 / 実測の label) が書かれていない → **IMP**

### Detect (top-level)

- `[plan]` plan に ECS-native check (ECS first principles からの導出: state shape、OO → ECS mapping、既存ブラウザ構造を根拠にしていないこと — 最後の点の等級は 2d) が無い → **IMP**。節の名前でなく中身で判定する (見出しが「ECS-native lens」等でも中身があれば足りる)

**Acceptable exceptions**: engine 内部 (boa_engine 等 self-implementation) / legacy code 変更無し

### Output format

```
[CRIT|IMP|MIN|FP] <file:line | plan-memo §section> — <sub-check 2a/2b/2d short label> in <context>
  ECS-native alternative: <component / system / query / marker / reconciliation infra>
  Reference: <lesson # or feedback memory>
```

---

## Axis 3 — Pragmatic shortcut detection

**Purpose**: `// stub` / `// for now` / `// minimal v1` / `// session 短縮` / `// scope cut` 等の pragmatic shortcut marker を検出。CLAUDE.md "TODO 先送り禁止" + "後方互換性は維持しない"。

**Reference**: `CLAUDE.md` § "Design philosophy: Ideal over pragmatic" / "Design discipline" / `memory/feedback_ideal-over-pragmatic.md`

### Detect

- `[both]` `// stub:` / `// minimal v1` / `// for now` / `// quick fix` / `// temporary` / `// placeholder` 等 marker (diff: code、plan: 文中 phrase)
- `[diff]` `unimplemented!()` / `todo!()` macro 追加 (existing 除外)
- `[both]` page content (script / markup / CSS / network の応答。PM 976 が PM 584 (5) の「script」を広げた) から作れる条件で engine を abort させる release の経路 (`[diff]`: コード、`[plan]`: memo の設計に page content から到達できる release の abort がある)。例: `assert!` / `panic!` / `unreachable!` / `expect` / test の外の `.unwrap()` / 添字の境界外 / `RefCell` の二重借用 / `process::abort` (語の一覧は例で、母集団は性質で決める)。「到達不能」の証拠は、assert のそばの comment に書いた command (gate が読む diff の中。plan では memo)。示した内部不変条件は assert 可。既定の severity は IMP。ただし到達が test か repro で実証された abort は CRIT (こちらが優先)。それ以外で「到達不能」の証拠を満たさない経路は driver が architect に上げ (`/drive` §2)、裁定が返るまで IMP のまま (PM 584 (5) / PM 973 / PM 976 / PM 4386)
- `[both]` An added `TODO` / `FIXME` names no receiver (a slot ID or the receiving memo's `file:line`, `CLAUDE.md:30`), or names one that does not carry the deferral. Diff: `context-check.md` (Step 1) lists two groups. Plan (no `context-check.md`): find the added markers and judge each receiver by hand. Every group-(a) line (no receiver) is a finding. Judge every group-(b) receiver: MISSING / SHORT ones are findings; for OK ones judge that the receiver really carries the deferral; slot-ID receivers are judged with the slot section.
- `[both]` "later" / "future PR" / "M4-13" 等の deferral 言及で defer slot 引用無し
- `[both]` Shim / fallback / backwards-compat wrapper 追加
- `[diff]` Test 内 `.unwrap()` で適切 error context 無く placeholder 風
- `[diff]` 既存 test を delete / `#[ignore]` する diff で削除理由が「broken assumption の root fix が別 PR」OR「duplicate coverage 確認済」のいずれかに帰着していない
- `[diff]` 既存 TODO 痕跡があるのに引き取らず個別 patch (元 TODO が dead code 残存 + SSoT 違反、**Axis 3 専属**)
- `[plan]` plan §scope / §body に "no-op" / "stub" / "session 短縮" / "minimal v1" / "for now" / "scope cut" 等
- `[plan]` plan が「test 簡略化のため scope 削る」/「失敗 test drop」/「IDL gap workaround 経由 test」 — broken assumption の root fix が plan 内 OR 別 PR slot で明示されているか確認
- `[plan]` plan が既存 TODO を引き取らない (該当 area で `grep TODO` 痕跡があるのに plan 内 close 予定無し)
- `[plan]` plan §Defer の新規 slot に why deferred・trigger・再評価日の 3 要素が揃っていない (1 つでも欠落で MIN)。列は `.claude/tools/plan_memo_tables.py` の slot 表の schema、日付の書式は `/drive` §7
- `[both]` **edge-dense work** (≥3 intersecting invariant axes を束ねる / 正準アルゴリズムが無い subsystem を触る) を **単一 PR** に束ねている → **IMP** (CLAUDE.md "Edge-dense work = multi-PR program" rule、judgment でなく rule、#339 incident 由来)。`[plan]`: plan が umbrella plan + per-PR plan 分割を宣言していない (Required action = 分割し plan-review をかけ直す)。`[diff]`: PR diff が edge-dense なのに分割 (umbrella program の per-PR slice) の痕跡が無い — **#339 の失敗 mode が「plan-review skip」ゆえ diff gate が最後の砦** (plan gate を skip した bundled PR が final design gate を素通りするのを止める。Required action = umbrella + stacked per-PR に再構成、不可なら retro plan-review + lesson 記録)。**Base case 除外 (両 context で fire しない)**: 承認済 umbrella program の per-PR slice であることが明示され scope が単一 invariant-axis 交点に絞られている場合 (terminal 単位 = 許容される単一 PR)
- `[plan]` **edge-dense plan-memo の §2 coupled-invariant enumeration 欠落** (`feedback_coupled-invariant-design-corner.md`、D-19): plan が edge-dense (= MANDATORY trigger (a) ≥3 intersecting invariant axes **OR** (b) canonical algorithm の無い subsystem を触る — 直上 entry / plan-review SKILL.md "When to invoke" で判定済、**両 trigger 対象**) なのに §2 が「設計が同時に満たす invariant + 各 pair の交点」を bullet/matrix で列挙せず prose 一筆書き ("既存 seam 再利用") のまま → **IMP** (reviewer-surfaced authoring finding = fix-or-justify; MIN だと deferable で見送られるため IMP。これは hard block ではない — true blocking には preflight §2-parser が要るが未実装 [deferred ideal]。本 detect が現状の enforcement path)。authoring 要件の home + 詳細は `elidex-plan-review/SKILL.md` Pre-condition #3 (single home); 本 entry はその **detect pointer** (= enforcement path、agent が axes.md を読むので surface される)。直上 entry が edge-dense の *split* 判定を所有するのに対し本 entry は同 axis 内の *enumeration* facet (ownership split なし、second edge-dense detector ではない)
- `[diff]` **docstring-contract ↔ body 違反** — `Result`-返す host native (特に promise-returning `*_outcome` family) の body が backend/IO `Result` を `unwrap_or(_)` / `unwrap_or_default()` / `.ok().flatten()` で握り潰すが、file/fn docstring か同 file の sibling op (`open`/`put` 等) が「failure → reject/propagate」契約を明示 → silent-wrong-on-error + self-inconsistency。**Required action**: 契約通り `?`-propagate + `map_err`。(#275 R1 = cache read 8 op; bar = generalizable[promise-returning native family 横断] かつ grep-detectable[`*_outcome` 終端の `Result` swallow] ゆえ axis 化)

### Output format

```
[CRIT|IMP|MIN|FP] <file:line | plan-memo §section> — <marker>: "<excerpt>"
  Required action: (a) 該当 spec gap に defer slot 立てて引用 OR (b) 本 PR / plan 内で proper 実装 OR (c) inline TODO 削除 + accept-as-is justify
  (release abort の finding は上と別: (a) error の経路に直す OR (b) 到達不能を comment の command で示す OR (c) architect の裁定)
```

---

## Axis 4 — Spec citation discipline

**Purpose**: 新規 VM accessor / DomApiHandler / native fn / engine-indep algorithm の docstring に WHATWG / HTML / DOM / URL / CSS / ECMAScript / WebIDL / Fetch / Streams / IndexedDB 等の section/step citation。Spec-faithful 実装の trace 可能性。

**Reference**: CLAUDE.md § "Design philosophy" (spec-faithful, html5ever 非依存) / 各 spec docs

### Verification tool

Citation 整合 (§number ↔ title)・WebIDL fragment・dfn anchor・AO 名 → 正規 §number・algorithm prose の確認は `.claude/tools/webref` を使う (subcommand 一覧 + cache + WebFetch との使い分けは `.claude/tools/webref --help`、CLAUDE.md § "Spec citation" も同 tool を mandate)。

要点だけ:
- **ECMA-262** は section 番号が版間で不安定 → `aoid <spec> <name>` で AO 名から正規 §number を引き直す。`heading` は従。
- **WHATWG/W3C** は `heading <spec> <number>` で §number ↔ title 確認、term 引きは `dfn <spec> <term>`。
- **Algorithm prose** 一致確認は `body <spec> <anchor-or-AO>` (multipage chapter cache、truncate なし)。
- WebFetch は spec HTML truncate するので citation/prose 確認には不向き — webref 一択。

### Detect

- `[both]` Spec citation が docstring (diff) / plan の新規 fn 説明 (plan) に無い
- `[both]` 既 citation あっても section/step syntax (`§4.2.6 step 3.1`) が不正 / 一貫性無し
- `[both]` Citation で section number ↔ title pair が並記される箇所 (例: `§4.13.4 upgrade queue` / `§4.12.5.1.7 OffscreenCanvas` / `ECMA-262 §14.7.5.9 .return()`) で、agent は **webref `heading <spec> <number>` を実行して number ↔ title 一致を確認**。不一致は **IMP**:
  - **WHATWG/W3C 例**: D-17 で `§4.13.4 upgrade queue` は誤、§4.13.4 = "The CustomElementRegistry interface" / §4.13.5 = "Upgrades" — `consumer_dispatcher.rs:75` の `reaction queue (HTML §4.13.3)` も §4.13.3 = "Core concepts" であって reaction queue 定義は §4.13.6 が候補 → suspect として flag
  - **ECMA-262 例**: `tests_symbol_iter.rs:283` の `Per ECMA-262 §14.7.5.9, .return() is only called for abrupt completions` は誤、§14.7.5.9 = "EnumerateObjectProperties ( obj )" (ES 改版で section shift)。**ECMA-262 cite を見たら必ず `aoid <spec> <name>` で AO 名から番号を引き直す** (AO 名は版間で安定、番号は不安定)
  - **section number だけが書かれていて title が無い citation は対象外** (title-less cite は drift verifier がない、ただし ECMA-262 で AO 名が文中にあれば aoid lookup で逆引き可能 — その場合は AO 名 → 期待番号 → 実 cite 番号で照合)
- `[both]` "per WHATWG" / "per HTML" の prose だけで section 番号無し
- `[both]` Algorithm 実装 (diff) / 実装計画 (plan) に WHATWG step-by-step reference 無く独自実装 (spec drift risk)
- `[plan]` plan §"Docstring requirement" / §"Spec citation table" 欠落 (新規 fn × spec citation 対応表が plan 内に無いと implementation で抜け落ちる)
- `[plan]` **citation-drift sweep PR の initial-audit method 文書化** (citation-sweep authoring discipline、`feedback_citation-sweep-audit-comprehensive.md` #229): plan-memo が *citation drift sweep* (§-number / AO 名 / spec-name の一括修正) を扱うのに initial audit が narrow single-pattern grep のみだと、R-loop で audit-incompleteness が連続発覚し scope が 2x-4x に膨張 + R 数が伸びる。plan-memo §audit に以下が揃っていなければ **MIN**: (1) **真値先確定** = 修正対象 concept を webref で逆引きして正規 anchor + 包含 §heading を取得 — **TC39 (ECMA-262/402) の AO target は `aoid <spec> <name>`** (AO 名 → 正規 §、版間安定; 例 `aoid ecma262 IteratorClose`)、**WHATWG/W3C concept は `dfn <spec> <term>`** (例 `dfn html 'reaction queue'` → §4.13.6)、(2) **≥4 grep pattern** = spec-name 接頭辞付き / 接頭辞無し (`Observer §X.Y`) / synonym・文脈付き / non-existent-section probe (`heading <spec> X` で存否確認)、(3) **engine-indep crate も対象** (`dom/` `api/` `core/` `tests/`、`vm/host/` だけでない)、(4) 各 pattern の件数明記。これは本 axis の "Verification tool" *machinery* (`dfn`/`aoid`、個別 cite の §↔title 検証) の **authoring-discipline twin** = 同軸・別 facet (sweep audit の網羅性)、phase は *initial discovery* (rename 後の propagation = workflow.md Step 1.6、別物)

### Output format

```
[CRIT|IMP|MIN|FP] <file:line | plan-memo §section> — <function/handler name> missing/incorrect spec citation
  Expected: "WHATWG <spec> §<section> <step>" or equivalent
  Suggested wording: <one-line citation>
  webref lookup (if applicable): <output line from `.claude/tools/webref heading ...`>
```

---

## Axis 5 — Project-context integrity

**Purpose**: `MEMORY.md` `Active state` / `m4-12-platform-gap-roadmap.md` / active plan-memos / 過去 lesson 整合性。Defer slot reference 整合、resolved anti-pattern 再導入検出、1000-line file growth awareness。

**Reference**: `memory/MEMORY.md` § "Active state" / `memory/m4-12-platform-gap-roadmap.md` § "D-tier3" / recent landing memos (`memory/m4-12-pr-*-landing.md`) の "Lessons" section

### Detect

- `[diff]` Read the slot section of `context-check.md` (Step 1) first; look up by hand only IDs it marks unchecked (exit 2, never clean). 引用 defer slot 番号 (`#11-*`) が memory ledger で actually open 中か (旧名 slot ref 引用なし、recent landing memo で renamed/closed されていないか)
- `[plan]` (plan review has no `context-check.md`; look up by hand) 引用 defer slot 番号 (`#11-*`) が memory ledger で actually open 中か (旧名 slot ref 引用なし、recent landing memo で renamed/closed されていないか)
  - **Acceptable exception (FP, not IMP)**: 引用 slot が未登録でも、PR の plan-memo 内に "**D-N ship 時に登録**" / "**at landing memo time register**" 等の **pre-agreed ship-time registration commitment** が明示されている場合 (例: `m4-12-pr-d29-form-submission-plan.md:169` "NEW slot `#11-form-navigation` — D-29 ship 時に登録、+1")。Plan-memo の該当行を citation として finding に添えること。Agent はこの場合 **FP-defer** で record、landing memo §"Defer ledger" で slot definition 必須 reminder を Step 3.5 で fold。Diff review (`elidex-review`) でも同 ledger を読んで同一 exception を適用 (plan-stage 合意の admin debt を ship-stage で重複 flag しない)
- `[both]` §D-tier3 phase plan / `MEMORY.md` `Active state` との整合 (scope creep / batch 違反検出)
- `[plan]` **roadmap slot の前提がコード実態で検証されているか** (premise-correction): plan-memo が roadmap/MEMORY の slot framing (scope / blocker / 「未実装」「未着工」前提) を **現状コードに照合せず**そのまま採っていないか。slot は (a) 既に VM 実装済 (D-23 `document.cookie` 既実装で close-as-done)、(b) 記載 blocker が stale (D-21 「paint pipeline 未着工」誤 — 実は構築済)、(c) 記載依存が不要 (D-17 「after_attribute_change hook 必要」誤 — 既存 `AttributeChange` で足る) のことがある。plan-memo に "現状コード照合済 (file:line)" の痕跡が無く、roadmap one-liner を premise にしているなら **IMP** (着手後に scope が崩れる)。Acceptable = plan が premise-correction を明記 or 既存 surface を file:line で確認済
- `[plan]` **"complete existing infra" premise の production-completeness 検証** (`feedback_existing-infra-production-completeness-premise.md`, #383; roadmap slot の有無に依らず適用 — 上の premise-correction とは独立の top-level detect): plan が work を「**trivial producer / thin wiring on complete existing infra**」と framing する時、"complete existing infra" は existence でなく **PRODUCTION-completeness** の検証を要する premise。infra の caller/test を grep し (a) multi-consumer fan-out (b) paint/refresh trigger (c) coordinate-system / unit consistency (d) full lifecycle を覆うか確認 — 唯一の exercise が **single-instance synthetic-driver test** なら、その "trivial producer" は実は **edge-dense subsystem** に乗っており diff-local + plan review では density が不可視 (両者は producer の局所正当性 + engine-side data-flow を見て shell/integration coordinate-system を見ない)。premise が existence-only 検証なら **IMP**。Canary (mid-loop で reactive fix が invariant を壊したら corner-fix 継続でなく STOP + re-plan) は external-converge overlay の generator-layer check が既に enforce — そちら参照
- `[both]` 過去 lesson 違反: lesson #235 trait extension cascade 等 (**lesson #276 は Axis 2 専属、ここでは検出しない**)
- `[both]` 同時並行で他 PR が変更している file での convention drift (`git branch -r` で active branches 確認). Diff: the branch list is in `context-check.md` (Step 1). Plan: no `context-check.md`; run `git branch -r` by hand.
- `[both]` 過去 PR R-loop で flagged & resolved した anti-pattern の再導入 (recent landing memos "Lessons" section 参照)
- `[diff]` 1000-line file growth: read the file list in `context-check.md` (Step 1; it covers every touched tracked text file, source and test alike, `CLAUDE.md` "1000-line debt"; thresholds are in the tool's docstring). For each listed file judge whether a real cohesion seam exists; a seam that exists and was not split first is a **MIN** finding (gate NOT, author decides split / sweep). `[plan]` (plan review has no `context-check.md`; measure by hand): the memo touches a file over the limit without saying whether a prereq split comes first → MIN.

### Output format

```
[CRIT|IMP|MIN|FP] <file:line | plan-memo §section> — <project-context violation>
  Reference: <memory/<file>:<line> citation>
  Recommended action: <fix or scope adjustment>
```

---

## Maintenance

Axis 番号は安定 (SKILL.md / 5-agent split が依拠)。新 sub-check 追加時はインライン引用 (例: Sub-check 2b は 2026-05-19 D-29 trial 由来)。

### Future expansion candidates (field-test 待ち、premature な追加は避ける)

- **Sub-check 2c — New ECS component data-flow (read/write balance)**: 新規追加 ECS component の read site / write site 両側存在確認。D-29 trial で必要性未確認、実需 PR 発生時に flesh out (具体 detect 手段 + plan-memo `§Components added` template 要件)。
- **Test coverage discipline axis (Axis 6 candidate)**: engine-indep test と JS-level test の covering matrix 検証。`/elidex-review` 運用後 false positive 率を見て要判断。
