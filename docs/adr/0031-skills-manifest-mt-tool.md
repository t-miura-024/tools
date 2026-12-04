---
status: accepted
---

# skills.yml を mt tool の宣言的マニフェストとして扱う

`manifests/skills.yml` を Homebrew / mise / bun global と同じ「宣言 → 差分適用」の流れに統合する。スキル同期は単一の処理として実装し、`mt tool skills install` でスキルだけを単独実行でき、`mt tool install` の一連の処理にも同じ同期を組み込む。未導入または固定 commit が古いものを add、宣言から消えたものを remove する。個別の add / remove / list コマンドは持たない。

## Context

- pstack の 55 スキルは `~/.agents/skills/` に配置され、固定 commit は `~/.agents/.skill-lock.json` に記録される
- 従来は `skills.yml` の `commands.install` に手動手順を記録するだけで、`mt tool install` の適用対象ではなかった
- skills CLI には `add` / `remove` / `list` があり、削除は `skills remove <name> -g -y` で lock と配置実体の両方を更新できる
- `skills.yml` には `panel_models` などスキル適用に使わない節がある
- lock には source の異なるスキル（herdr 系など）も記録されうる

## Decision

- スキル同期は単一の処理（`skills.yml` と lock の突合・add / remove）として実装し、`mt tool skills install` と `mt tool install` の両方から呼ぶ
  - `mt tool skills install` はスキルだけを単独でフル同期する
  - `mt tool install` は Homebrew / mise / bun global に続く一連の処理として同じ同期を実行する
  - 未導入または commit 不一致のスキルを `npx -y skills add <source> -g -a <agent> -y -s <skill...>` で適用する
  - `install:` から消えたスキルを `npx -y skills remove <skill...> -g -a <agent> -y` で削除する
- 削除の安全ガード: remove 対象は lock エントリのうち、source が `skills.yml` の宣言 source と一致するものだけに限定する
  - 一致判定は GitHub URL から取り出したリポジトリ（例: `cursor/plugins`）とサブツリー（例: `pstack`）で行い、lock の `source` / `sourceUrl` / `skillPath` と照合する
  - 解釈できない source 形式や別 source のスキルは削除しない
- `mt tool skills` のサブコマンドは `install` のみとする。個別操作の `add` / `remove` / `list` は持たない。マニフェスト編集は `skills.yml` を直接行う
- `skills.yml` の適用に使わない宣言（`panel_models` やコメント）は変更しない
- 適用に使う source / commit / agent は `skills.yml` から読み、ハードコードしない

## Consequences

- 別 PC でも `mt tool install` でスキルまで再現できる
- スキルだけを更新・確認したいときは `mt tool skills install` を単独実行できる
- 既に導入済みのスキルは再適用されず、固定 commit の変更時だけ差分適用される
- 宣言から外したスキルは同期で自動的に削除され、宣言がそのまま実環境に反映される
- 別 source のスキルを誤って削除しない
- マニフェストが唯一の正本となり、個別コマンドと手動編集の二重経路がなくなる
