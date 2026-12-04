use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use anyhow::{Context, bail};
use serde::Deserialize;

use crate::cli::style;
use crate::config;
use crate::tool::shared::{Manifests, ToolCommandSpec, ensure_command, run_tool_command};

/// `mt tool skills install` の入口。単独実行用に intro/outro を出す。
pub(super) fn install() -> anyhow::Result<()> {
    style::intro("スキルインストール");

    let manifests = Manifests::discover()?;
    manifests.ensure_skills()?;
    sync(&manifests)?;

    style::outro("✅ スキルのインストールが完了しました");
    Ok(())
}

/// `mt tool install` から呼び出す入口。intro/outro は本流に任せる。
pub(super) fn apply_with_tool_install(manifests: &Manifests) -> anyhow::Result<()> {
    sync(manifests)
}

/// `manifests/skills.yml` を正としてフル同期する。宣言から消えたスキルは lock の
/// source が宣言 source と一致するものだけを削除し、別 source のスキルは残す。
fn sync(manifests: &Manifests) -> anyhow::Result<()> {
    style::info("スキルを manifest に同期します");
    let manifest = read_skills_manifest(&manifests.skills)?;
    let lock = read_skill_lock()?;

    let removals = removable_skills(&manifest, &lock);
    let mut removed = 0;
    for (group_name, group, skills) in &removals {
        ensure_command("npx")?;
        style::info(&format!(
            "{group_name}: 宣言から消えた {} 件のスキルを削除します: {}",
            skills.len(),
            skills.join(", ")
        ));
        run_tool_command(&skills_remove_command(group, skills), &manifests.root)?;
        removed += skills.len();
    }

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

    if applied == 0 && removed == 0 {
        style::success("スキルは manifest と一致しています");
    } else {
        style::success(&format!(
            "{applied} 件のスキルを適用し、{removed} 件のスキルを削除しました"
        ));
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

/// lock のエントリのうち、宣言から消えていて、かつ source が宣言 source と
/// 一致するスキルだけをグループ単位で返す。
fn removable_skills<'a>(
    manifest: &'a SkillsManifest,
    lock: &SkillLock,
) -> Vec<(&'a str, &'a SkillGroup, Vec<String>)> {
    let declared: BTreeSet<&str> = manifest
        .skills
        .values()
        .flat_map(|group| group.install.iter().map(String::as_str))
        .collect();
    let mut claimed = BTreeSet::new();
    let mut removals = Vec::new();

    for (group_name, group) in &manifest.skills {
        let identity = SourceIdentity::parse(&group.source);
        let skills: Vec<String> = lock
            .skills
            .iter()
            .filter(|(skill, entry)| {
                !declared.contains(skill.as_str())
                    && !claimed.contains(skill.as_str())
                    && identity
                        .as_ref()
                        .is_some_and(|identity| identity.matches(entry))
            })
            .map(|(skill, _)| skill.clone())
            .collect();

        if !skills.is_empty() {
            claimed.extend(skills.iter().cloned());
            removals.push((group_name.as_str(), group, skills));
        }
    }

    removals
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

// ── source identity ─────────────────────────────────────────

/// skills.yml の source URL から「どのリポジトリのどのサブツリーか」を取り出す。
/// lock の `source` / `sourceUrl` / `skillPath` と突き合わせるための安全ガード。
#[derive(Debug, PartialEq, Eq)]
struct SourceIdentity {
    repo: String,
    subpath: Option<String>,
}

impl SourceIdentity {
    /// `https://github.com/<owner>/<repo>[/tree/<ref>[/<subpath>]]` を解釈する。
    /// 解釈できない形式は `None` を返し、削除対象にはしない。
    fn parse(source: &str) -> Option<Self> {
        let rest = source.strip_prefix("https://github.com/")?;
        let mut segments = rest.split('/');
        let owner = segments.next().filter(|segment| !segment.is_empty())?;
        let repo = segments
            .next()
            .map(|segment| segment.trim_end_matches(".git"))
            .filter(|segment| !segment.is_empty())?;
        let repo = format!("{owner}/{repo}");

        let subpath = match segments.next() {
            None => None,
            Some("tree") => {
                segments.next()?;
                let subpath: Vec<&str> = segments.filter(|segment| !segment.is_empty()).collect();
                (!subpath.is_empty()).then(|| subpath.join("/"))
            }
            Some(_) => None,
        };

        Some(Self { repo, subpath })
    }

    fn matches(&self, entry: &LockedSkill) -> bool {
        let repo_url = format!("https://github.com/{}", self.repo);
        let repo_matches = entry.source.as_deref() == Some(self.repo.as_str())
            || entry
                .source_url
                .as_deref()
                .is_some_and(|url| url.trim_end_matches(".git") == repo_url);
        if !repo_matches {
            return false;
        }

        match &self.subpath {
            None => true,
            Some(subpath) => entry
                .skill_path
                .as_deref()
                .is_some_and(|path| path.starts_with(&format!("{subpath}/"))),
        }
    }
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

        let mut excluded = BTreeSet::new();
        for skill in &group.excluded {
            validate_skill_name(skill)?;
            if group.install.iter().any(|installed| installed == skill) {
                bail!(
                    "skills.yml の {group_name} で {skill} が install と excluded の両方にあります"
                );
            }
            if !excluded.insert(skill.as_str()) {
                bail!("skills.yml の {group_name}.excluded に {skill} が重複しています");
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

// ── skill lock ──────────────────────────────────────────────

#[derive(Debug, Default, Deserialize)]
struct SkillLock {
    #[serde(default)]
    skills: BTreeMap<String, LockedSkill>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LockedSkill {
    #[serde(default)]
    commit: Option<String>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    source_url: Option<String>,
    #[serde(default)]
    skill_path: Option<String>,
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
