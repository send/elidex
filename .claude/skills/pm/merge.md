# pm/merge.md — /pm §4・§5 の本文 (節番号は SKILL.md と同じ)

## 4. Merge 検証 → "merge at head <sha>"

driver の「CI green、review loop 終了、head `<sha>`」を受けたら、**PM 自身が** 確かめる。**最初に** merge report を走らせる (読み取りだけ。各行が何を見るかは script の docstring が正で、ここに写さない):

```sh
python3 -I /Users/kazuaki/repos/send.sh/elidex-pm-trial/tools/merge_report.py <N> --head <sha>   # converge-manual-ok
```

- **PASS** の行は、下の対応する確認 (head・mergeStateStatus・CI・threads・Codex の 3 channel と dry・ratchet・landing 条件と control・merge ref の鮮度) の代わりになる。手で重ねない
- **FAIL** は merge しない (go を出さない)。直させてから走らせ直す
- **NEEDS-PM** と末尾の **MANUAL** は PM の判断。例: single-pass の fix commit の後の codex 行 (dry の対象 commit が head でない)、lockfile / toolchain の行、landing 条件の hit の充足の証拠、main-moved の重なり
- **ERROR** は、その確認が走っていない。PM が下の手順で手でやる (pass と読まない)
- tool が見ない確認は下に全部残る: Codex driver の gate file の祖先と gate 後の commit (Codex driver が書いた PR の行)、gate 後の main の merge の `--remerge-diff`、review loop の終わり方、台帳に写す文面の用意

以下は report が使えない時、または ERROR / NEEDS-PM の行を手で確かめる時の手順:

```sh
gh pr view <N> -R send/elidex --json headRefOid,mergeStateStatus,baseRefName,isDraft,statusCheckRollup,body
gh pr checks <N> -R send/elidex
```

- [ ] `headRefOid` == 報告の sha (違えば止めて聞き直す)
- [ ] `mergeStateStatus` == `CLEAN`。`UNKNOWN` は CLEAN を見るまで待つ。`DIRTY` / `BEHIND` は lane に
      **main を merge で取り込ませる** (push 済み branch を rebase しない、force-push しない)。stacked PR は base を確認
- [ ] CI: 全 job が current head で pass、または path filter による skip。「N pass / M path-filter skip」と記録
- [ ] merge ref の鮮度: CI 後に main へ toolchain / lint / deny に効く変更が入ったら re-run か main 取り込み (PM 115)
- [ ] review 3 channel を `/external-review` Step 1 で読む (reviewThreads は改ページして `totalCount` == 取得数)。
      skill の手順内の読み取りには `# converge-manual-ok`。未解決 thread は 0 か、各々に返信と理由
- [ ] Codex の評価対象 commit == current head、かつ dry。silent 👍 は verdict でない
- [ ] Codex driver が書いた PR: 独立 Codex session の gate file (`/drive` の `codex.md` §1) の head が merge する head の祖先で、その後の commit は gate file の disposition にある fix か main の merge だけ (Skip-OK の PR は push の go の依頼にある skip の理由で代える、PM 927 / 934)
- [ ] gate の後に main の merge commit があれば `git show --remerge-diff <merge>` を読む。空 (clean) なら gate はやり直さない。空でない (conflict を解いた) なら、gate をやり直すかを PM が決める (PM 934)
- [ ] **その PR の plan の landing 条件を読み直す** (PM 425 → 437): 対象は PR body、PR が実装する plan memo、
      その umbrella plan。memo は PR head の版を読む (`git fetch -q origin pull/<N>/head` の後
      `git show <headRefOid>:<path>`)。条件の語は日英両方の regex で引く:
      ```sh
      RE='lands? only after|only after .*(land|merge)|before .*(lands?|merg)|prior to|precondition|landing 前|merge 前|先に'
      gh pr view <N> -R send/elidex --json body --jq .body | /usr/bin/grep -niE "$RE"
      git -C /Users/kazuaki/repos/send.sh/elidex show <headRefOid>:<plan>     | /usr/bin/grep -niE "$RE"
      git -C /Users/kazuaki/repos/send.sh/elidex show <headRefOid>:<umbrella> | /usr/bin/grep -niE "$RE"
      # 正の対照と負の対照 — 毎回。固定の fixture に、origin/main の本 skill の RE を当てる (PM 537)
      python3 -I /Users/kazuaki/repos/send.sh/elidex-pm-trial/tools/landing_condition_control.py
      ```
      control が exit 0 かつ `control: ok (…)` でなければ go を出さない。hit した条件ごとに充足の証拠 (PM 番号 / sha) を記録し、
      証拠が無ければ go を出さない
- [ ] PR body に `ratchet: ok (N allowlisted, 0 new, 0 stale)` の行がある（`python3 .claude/tools/ecs_mission_ratchet.py` を PR の head で走らせた結果。new が 1 以上 → push 前の gate へ戻す）。タグの使い方の妥当性は /elidex-review の Axis 2 authority-source sub-check (2d) が見る (PM 497)
- [ ] review loop がその PR の合意した終わり方で終わっている
- [ ] 着地時に台帳へ写す文面 (`<path>:<lines>`) か landing リストが用意されている

全部通ったら driver に **`merge at head <sha>`** (その PR・その head だけ)。driver 側の手順 (直前の再確認、
merge のコマンド、head が動いていた時) は `/drive` §6。

- driver の PR は driver が merge する (PM 110)。Dependabot の PR も CI/tools lane が実行する (PM 240)。
- Codex driver の PR (PM 996 / 1003、打ち方は `/drive` の `codex.md` の merge 行): L1 (plan memo の PR) は、同じ確認の後の `merge at head <sha>` を受けて driver が `~/.codex/bin/pr-merge` で merge する。CS の comment-only PR は CS が `codex.md` §3 の checklist で自分で merge する。
- PM が起こした PR も、同じ確認の後に PM が同じコマンドで merge する。

## 5. 着地 (merge commit の報告を受けたら)

1. `git fetch` して merge commit が origin/main にあるか確かめる (`git log -1 <sha>`)。
2. pmo に渡す: landing リストのパス (無ければ lane の `<path>:<lines>` と PM の決定)、landings ledger の 1 行の
   中身 (PR、type(scope)、lane、merge sha、PM が確認した head、gate / review の要約、defer delta)。
   slot の文面は **merge commit 上のファイルから** 写させる (報告文から写さない)。close / by-design も行を持つ。
3. pmo の報告で homing N/N と browser sweep NEW 0 を確かめる。
4. **stale-claim 照合**: 着地した PR 番号と閉じた・変えた slot ID が memory で open / pending / 次 と書かれて
   いないかの grep を、手順 2 の記録の pmo への依頼に含めて走らせる (書いた後に走らせ、hit と control を報告で返させる。§2 の (b))。条件: 後段なしの同じ grep が手順 2 で足した ledger 行を拾うこと
   (positive control)。hit が「着地を open と書いているか」の判定は PM がする。0 が判定を決める grep は
   `/usr/bin/grep` か `git grep -w` (ugrep と `git grep -E '\b'` は無言の 0)。
5. 影響する lane に通知 (lint の表、rebase の要否、deny が緑に戻った等)。
6. worktree / branch の削除は user item (hook が消すもの以外)。提案の前に §8 の grep。
