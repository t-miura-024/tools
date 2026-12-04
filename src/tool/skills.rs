use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use anyhow::{Context, bail};
use serde::Deserialize;

use crate::cli::style;
use crate::config;
use crate::tool::ToolSkillsCommands;
use crate::tool::shared::{Manifests, ToolCommandSpec, ensure_command, run_tool_command};

pub(super) fn run(cmd: ToolSkillsCommands) -> anyhow::Result<()> {
    match cmd {
        ToolSkillsCommands::Add { skill } => add(&skill),
        ToolSkillsCommands::Remove { skill } => remove(&skill),
        ToolSkillsCommands::List => list(),
    }
}

fn add(skill: &str) -> anyhow::Result<()> {
    style::intro("スキル追加");

    let manifests = Manifests::discover()?;
    manifests.ensure_skills()?;
    validate_skill_name(skill)?;

    let manifest = read_skills_manifest(&manifests.skills)?;
    let (group_name, group) = sole_group(&manifest)?;

    if group.install.iter().any(|declared| declared == skill) {
        bail!(
            "{skill} は既に {} の install に宣言されています",
            group_name
        );
    }
    if group.excluded.iter().any(|excluded| excluded == skill) {
        bail!("{skill} は {} の excluded に宣言されています", group_name);
    }

    add_skill_to_manifest(&manifests.skills, group_name, skill)?;
    style::success(&format!(
        "{} に {skill} を追加しました",
        manifests.skills.display()
    ));

    ensure_command("npx")?;
    run_tool_command(
        &skills_add_command(group, &[skill.to_string()]),
        &manifests.root,
    )?;

    style::outro("✅ スキルの追加が完了しました");
    Ok(())
}

fn remove(skill: &str) -> anyhow::Result<()> {
    style::intro("スキル削除");

    let manifests = Manifests::discover()?;
    manifests.ensure_skills()?;
    validate_skill_name(skill)?;

    let manifest = read_skills_manifest(&manifests.skills)?;
    let (group_name, group) = group_containing(&manifest, skill)?;

    remove_skill_from_manifest(&manifests.skills, group_name, skill)?;
    style::success(&format!(
        "{} から {skill} を削除しました",
        manifests.skills.display()
    ));

    let lock = read_skill_lock()?;
    if lock.skills.contains_key(skill) {
        ensure_command("npx")?;
        run_tool_command(
            &skills_remove_command(group, &[skill.to_string()]),
            &manifests.root,
        )?;
    } else {
        style::info(&format!(
            "{skill} は導入されていないため削除コマンドは実行しません"
        ));
    }

    style::outro("✅ スキルの削除が完了しました");
    Ok(())
}

fn list() -> anyhow::Result<()> {
    style::intro("スキル一覧");

    let manifests = Manifests::discover()?;
    manifests.ensure_skills()?;
    let manifest = read_skills_manifest(&manifests.skills)?;
    let lock = read_skill_lock()?;

    let mut declared = BTreeSet::new();
    let mut declared_count = 0;
    let mut installed_count = 0;

    for (group_name, group) in &manifest.skills {
        style::info(&format!(
            "{group_name}: {} 件 ({})",
            group.install.len(),
            group.source
        ));
        let mut group_installed = 0;

        for skill in &group.install {
            declared.insert(skill.as_str());
            declared_count += 1;

            if is_installed_at(&lock, skill, &group.commit) {
                group_installed += 1;
                installed_count += 1;
                style::success(skill);
            } else if lock.skills.contains_key(skill) {
                style::warn(&format!("{skill} (固定 commit と不一致)"));
            } else {
                style::warn(&format!("{skill} (未インストール)"));
            }
        }

        style::outro(&format!(
            "導入済み: {group_installed}/{}",
            group.install.len()
        ));
    }

    let extras: Vec<&str> = lock
        .skills
        .keys()
        .filter(|name| !declared.contains(name.as_str()))
        .map(String::as_str)
        .collect();
    if !extras.is_empty() {
        style::info(&format!("宣言外の導入済みスキル: {}", extras.join(", ")));
    }

    style::outro(&format!(
        "宣言スキル: {declared_count} 件 / 導入済み: {installed_count} 件"
    ));
    Ok(())
}

/// `mt tool install` から呼び出す入口。intro/outro は本流に任せる。
pub(super) fn apply_with_tool_install(manifests: &Manifests) -> anyhow::Result<()> {
    style::info("スキルを manifest に同期します");
    let manifest = read_skills_manifest(&manifests.skills)?;
    let lock = read_skill_lock()?;

    let mut applied = 0;
    for (group_name, group) in &manifest.skills {
        let pending = pending_skills(group, &lock);
        if pending.is_empty() {
            style::success(&format!("{group_name}: すべて導入済みです"));
            continue;
        }

        ensure_command("npx")?;
        style::info(&format!(
            "{group_name}: {} 件のスキルを適用します",
            pending.len()
        ));
        run_tool_command(&skills_add_command(group, &pending), &manifests.root)?;
        applied += pending.len();
    }

    if applied == 0 {
        style::success("スキルは manifest と一致しています");
    } else {
        style::success(&format!("{applied} 件のスキルを適用しました"));
    }
    Ok(())
}

fn pending_skills(group: &SkillGroup, lock: &SkillLock) -> Vec<String> {
    group
        .install
        .iter()
        .filter(|skill| !is_installed_at(lock, skill, &group.commit))
        .cloned()
        .collect()
}

fn is_installed_at(lock: &SkillLock, skill: &str, commit: &str) -> bool {
    lock.skills
        .get(skill)
        .is_some_and(|entry| entry.commit.as_deref() == Some(commit))
}

fn skills_add_command(group: &SkillGroup, skills: &[String]) -> ToolCommandSpec {
    let mut args = vec![
        "-y".to_string(),
        "skills".to_string(),
        "add".to_string(),
        group.source.clone(),
        "-g".to_string(),
        "-a".to_string(),
        group.agent.clone(),
        "-y".to_string(),
        "-s".to_string(),
    ];
    args.extend(skills.iter().cloned());
    ToolCommandSpec::new("npx", args)
}

fn skills_remove_command(group: &SkillGroup, skills: &[String]) -> ToolCommandSpec {
    let mut args = vec!["-y".to_string(), "skills".to_string(), "remove".to_string()];
    args.extend(skills.iter().cloned());
    args.extend([
        "-g".to_string(),
        "-a".to_string(),
        group.agent.clone(),
        "-y".to_string(),
    ]);
    ToolCommandSpec::new("npx", args)
}

fn sole_group(manifest: &SkillsManifest) -> anyhow::Result<(&str, &SkillGroup)> {
    if manifest.skills.len() != 1 {
        bail!(
            "個別追加は skills.yml のソースが1つだけのときに使えます（現在 {} 件）",
            manifest.skills.len()
        );
    }

    let (name, group) = manifest.skills.iter().next().expect("len == 1");
    Ok((name.as_str(), group))
}

fn group_containing<'a>(
    manifest: &'a SkillsManifest,
    skill: &str,
) -> anyhow::Result<(&'a str, &'a SkillGroup)> {
    let mut groups = manifest
        .skills
        .iter()
        .filter(|(_, group)| group.install.iter().any(|declared| declared == skill));

    let first = groups
        .next()
        .with_context(|| format!("{skill} は skills.yml の install に宣言されていません"))?;
    if groups.next().is_some() {
        bail!("{skill} が複数のソースに宣言されています");
    }
    Ok((first.0.as_str(), first.1))
}

// ── manifest ────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
struct SkillsManifest {
    #[serde(default)]
    skills: BTreeMap<String, SkillGroup>,
}

#[derive(Debug, Deserialize)]
struct SkillGroup {
    source: String,
    commit: String,
    #[serde(default = "default_agent")]
    agent: String,
    #[serde(default = "default_scope")]
    scope: String,
    #[serde(default)]
    install: Vec<String>,
    #[serde(default)]
    excluded: Vec<String>,
}

fn default_agent() -> String {
    "opencode".to_string()
}

fn default_scope() -> String {
    "global".to_string()
}

fn read_skills_manifest(path: &Path) -> anyhow::Result<SkillsManifest> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("skills.yml の読み込みに失敗しました: {}", path.display()))?;
    parse_skills_manifest(&content, path)
}

fn parse_skills_manifest(content: &str, path: &Path) -> anyhow::Result<SkillsManifest> {
    let manifest: SkillsManifest = yaml_serde::from_str(content)
        .with_context(|| format!("skills.yml の YAML 解析に失敗しました: {}", path.display()))?;

    for (group_name, group) in &manifest.skills {
        if group.source.trim().is_empty() {
            bail!("skills.yml の {group_name}.source が空です");
        }
        if group.commit.trim().is_empty() {
            bail!("skills.yml の {group_name}.commit が空です");
        }
        if !group.source.contains(&group.commit) {
            bail!(
                "skills.yml の {group_name}.source に固定 commit {} が含まれていません",
                group.commit
            );
        }
        if group.scope != "global" {
            bail!(
                "skills.yml の {group_name}.scope は global のみ対応しています: {}",
                group.scope
            );
        }

        let mut seen = BTreeSet::new();
        for skill in &group.install {
            validate_skill_name(skill)?;
            if !seen.insert(skill.as_str()) {
                bail!("skills.yml の {group_name}.install に {skill} が重複しています");
            }
        }
    }

    Ok(manifest)
}

fn validate_skill_name(skill: &str) -> anyhow::Result<()> {
    let mut chars = skill.chars();
    let valid_start = chars
        .next()
        .is_some_and(|first| first.is_ascii_alphanumeric());
    let valid_rest = chars
        .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.'));

    if !valid_start || !valid_rest {
        bail!("スキル名として不正です: {skill}");
    }
    Ok(())
}

fn add_skill_to_manifest(path: &Path, group: &str, skill: &str) -> anyhow::Result<()> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("skills.yml の読み込みに失敗しました: {}", path.display()))?;
    let trailing_newline = content.ends_with('\n');
    let mut lines: Vec<String> = content.lines().map(str::to_string).collect();
    let (install_line, block_end) = locate_install_block(&lines, group)?;

    let last_item = (install_line + 1..block_end)
        .rev()
        .find(|&index| is_list_item(&lines[index]));
    let item_indent = last_item
        .map(|index| indent_of(&lines[index]))
        .unwrap_or_else(|| indent_of(&lines[install_line]) + 2);
    let insert_at = last_item.map(|index| index + 1).unwrap_or(install_line + 1);

    lines.insert(insert_at, format!("{}- {skill}", " ".repeat(item_indent)));
    write_manifest(path, &lines, trailing_newline)
}

fn remove_skill_from_manifest(path: &Path, group: &str, skill: &str) -> anyhow::Result<()> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("skills.yml の読み込みに失敗しました: {}", path.display()))?;
    let trailing_newline = content.ends_with('\n');
    let mut lines: Vec<String> = content.lines().map(str::to_string).collect();
    let (install_line, block_end) = locate_install_block(&lines, group)?;

    let target = (install_line + 1..block_end)
        .find(|&index| list_item_name(&lines[index]) == Some(skill))
        .with_context(|| format!("{group}.install に {skill} が見つかりません"))?;
    lines.remove(target);

    write_manifest(path, &lines, trailing_newline)
}

fn write_manifest(path: &Path, lines: &[String], trailing_newline: bool) -> anyhow::Result<()> {
    let mut output = lines.join("\n");
    if trailing_newline {
        output.push('\n');
    }
    parse_skills_manifest(&output, path)?;
    fs::write(path, output)
        .with_context(|| format!("skills.yml の書き込みに失敗しました: {}", path.display()))
}

fn locate_install_block(lines: &[String], group: &str) -> anyhow::Result<(usize, usize)> {
    let group_header = format!("{group}:");
    let group_start = lines
        .iter()
        .position(|line| indent_of(line) == 2 && line.trim() == group_header)
        .with_context(|| format!("skills.yml に {group} が見つかりません"))?;

    let group_end = lines
        .iter()
        .enumerate()
        .skip(group_start + 1)
        .find(|(_, line)| !line.trim().is_empty() && indent_of(line) <= 2)
        .map(|(index, _)| index)
        .unwrap_or(lines.len());

    let install_line = (group_start + 1..group_end)
        .find(|&index| indent_of(&lines[index]) > 2 && lines[index].trim() == "install:")
        .with_context(|| format!("{group}.install が見つかりません"))?;
    let install_indent = indent_of(&lines[install_line]);

    let mut block_end = install_line + 1;
    while block_end < group_end {
        let line = &lines[block_end];
        if line.trim().is_empty() {
            block_end += 1;
            continue;
        }
        if indent_of(line) <= install_indent {
            break;
        }
        block_end += 1;
    }

    Ok((install_line, block_end))
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn is_list_item(line: &str) -> bool {
    line.trim_start().starts_with("- ")
}

fn list_item_name(line: &str) -> Option<&str> {
    let item = line.trim_start().strip_prefix("- ")?;
    Some(item.trim().trim_matches('"').trim_matches('\''))
}

// ── skill lock ──────────────────────────────────────────────

#[derive(Debug, Default, Deserialize)]
struct SkillLock {
    #[serde(default)]
    skills: BTreeMap<String, LockedSkill>,
}

#[derive(Debug, Deserialize)]
struct LockedSkill {
    #[serde(default)]
    commit: Option<String>,
}

fn read_skill_lock() -> anyhow::Result<SkillLock> {
    let path = config::home_dir().join(".agents/.skill-lock.json");
    if !path.is_file() {
        return Ok(SkillLock::default());
    }

    let content = fs::read_to_string(&path)
        .with_context(|| format!("skill lock の読み込みに失敗しました: {}", path.display()))?;
    parse_skill_lock(&content, &path)
}

fn parse_skill_lock(content: &str, path: &Path) -> anyhow::Result<SkillLock> {
    serde_json::from_str(content)
        .with_context(|| format!("skill lock の JSON 解析に失敗しました: {}", path.display()))
}

#[cfg(test)]
#[path = "skills.test.rs"]
mod tests;
