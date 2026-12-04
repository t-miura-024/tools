---
status: accepted
---

# skills.yml を mt tool の宣言的マニフェストとして扱う

`manifests/skills.yml` を Homebrew / mise / bun global と同じ「宣言 → 差分適用」の流れに統合する。`mt tool install` は宣言スキルのうち未導入または固定 commit が古いものだけを skills CLI で適用し、個別操作は `mt tool skills add` / `remove` / `list` で行う。

## Context

- pstack の 55 スキルは `~/.agents/skills/` に配置され、固定 commit は `~/.agents/.skill-lock.json` に記録される
- 従来は `skills.yml` の `commands.install` に手動手順を記録するだけで、`mt tool install` の適用対象ではなかった
- skills CLI には `add` / `remove` / `list` があり、削除は `skills remove <name> -g -y` で lock と配置実体の両方を更新できる
- `skills.yml` には `panel_models` などスキル適用に使わない節がある

## Decision

- `mt tool install` は `manifests/skills.yml` を読み、`~/.agents/.skill-lock.json` の commit と突合して、未導入または commit 不一致のスキルだけを `npx -y skills add <source> -g -a <agent> -y -s <skill...>` で適用する
- 個別操作は `mt tool skills` 配下に置く
  - `add <name>`: `skills.yml` の `install:` に追記してから、そのスキルだけを適用する
  - `remove <name>`: `skills.yml` から削除してから、そのスキルだけを `skills remove` で削除する
  - `list`: 宣言スキルと lock の導入状態を表示する（状態は変更しない）
- `skills.yml` の編集は行単位で行い、`panel_models` やコメントなど適用に使わない宣言を保持する
- 適用に使う source / commit / agent は `skills.yml` から読み、ハードコードしない

## Consequences

- 別 PC でも `mt tool install` でスキルまで再現できる
- 既に導入済みのスキルは再適用されず、固定 commit の変更時だけ差分適用される
- 削除は skills CLI に委譲するため、配置実体と lock の不整合を作らない
- `skills.yml` の手動編集と `mt tool skills` のどちらでもマニフェストが正本となる
