use super::*;

const SAMPLE_MANIFEST: &str = r#"skills:
  pstack:
    # テスト用のソース
    source: https://github.com/cursor/plugins/tree/abc123/pstack
    repo: cursor/plugins
    commit: abc123
    agent: opencode
    scope: global
    install:
      # 入口
      - alpha
      - beta
    excluded:
      - gamma

panel_models:
  config_dir: "~/.config/opencode/agents"
  agents:
    - name: panel-spark
      model: opencode-go/muse-spark
"#;

fn sample_group() -> SkillGroup {
    SkillGroup {
        source: "https://github.com/cursor/plugins/tree/abc123/pstack".to_string(),
        commit: "abc123".to_string(),
        agent: "opencode".to_string(),
        scope: "global".to_string(),
        install: vec!["alpha".to_string(), "beta".to_string()],
        excluded: vec!["gamma".to_string()],
    }
}

fn sample_manifest() -> SkillsManifest {
    SkillsManifest {
        skills: BTreeMap::from([("pstack".to_string(), sample_group())]),
    }
}

fn locked(commit: &str, source: &str, source_url: &str, skill_path: &str) -> LockedSkill {
    LockedSkill {
        commit: Some(commit.to_string()),
        source: Some(source.to_string()),
        source_url: Some(source_url.to_string()),
        skill_path: Some(skill_path.to_string()),
    }
}

fn lock_with(entries: &[(&str, LockedSkill)]) -> SkillLock {
    SkillLock {
        skills: entries
            .iter()
            .map(|(name, entry)| {
                (
                    (*name).to_string(),
                    LockedSkill {
                        commit: entry.commit.clone(),
                        source: entry.source.clone(),
                        source_url: entry.source_url.clone(),
                        skill_path: entry.skill_path.clone(),
                    },
                )
            })
            .collect(),
    }
}

#[test]
fn test_parse_skills_manifest_reads_install_list_and_ignores_other_sections() {
    let manifest = parse_skills_manifest(SAMPLE_MANIFEST, Path::new("skills.yml")).unwrap();
    let group = manifest.skills.get("pstack").expect("pstack");

    assert_eq!(group.source, sample_group().source);
    assert_eq!(group.commit, "abc123");
    assert_eq!(group.agent, "opencode");
    assert_eq!(group.scope, "global");
    assert_eq!(group.install, vec!["alpha".to_string(), "beta".to_string()]);
    assert_eq!(group.excluded, vec!["gamma".to_string()]);
}

#[test]
fn test_parse_skills_manifest_rejects_source_without_commit() {
    let manifest = SAMPLE_MANIFEST.replace("tree/abc123/pstack", "tree/other/pstack");
    let error = parse_skills_manifest(&manifest, Path::new("skills.yml")).unwrap_err();

    assert!(format!("{error:#}").contains("固定 commit"));
}

#[test]
fn test_parse_skills_manifest_rejects_duplicate_skills() {
    let manifest = SAMPLE_MANIFEST.replace("      - beta\n", "      - alpha\n");
    let error = parse_skills_manifest(&manifest, Path::new("skills.yml")).unwrap_err();

    assert!(format!("{error:#}").contains("重複"));
}

#[test]
fn test_skills_add_command_builds_npx_invocation_from_manifest() {
    let group = sample_group();

    assert_eq!(
        skills_add_command(&group, &["alpha".to_string(), "beta".to_string()]),
        ToolCommandSpec {
            program: "npx",
            args: vec![
                "-y".into(),
                "skills".into(),
                "add".into(),
                "https://github.com/cursor/plugins/tree/abc123/pstack".into(),
                "-g".into(),
                "-a".into(),
                "opencode".into(),
                "-y".into(),
                "-s".into(),
                "alpha".into(),
                "beta".into(),
            ],
            envs: vec![],
        }
    );
}

#[test]
fn test_skills_remove_command_builds_npx_invocation_from_manifest() {
    let group = sample_group();

    assert_eq!(
        skills_remove_command(&group, &["alpha".to_string()]),
        ToolCommandSpec {
            program: "npx",
            args: vec![
                "-y".into(),
                "skills".into(),
                "remove".into(),
                "alpha".into(),
                "-g".into(),
                "-a".into(),
                "opencode".into(),
                "-y".into(),
            ],
            envs: vec![],
        }
    );
}

#[test]
fn test_pending_skills_returns_missing_and_commit_mismatch() {
    let group = sample_group();
    let lock = lock_with(&[
        (
            "alpha",
            locked(
                "abc123",
                "cursor/plugins",
                "https://github.com/cursor/plugins.git",
                "pstack/skills/alpha/SKILL.md",
            ),
        ),
        (
            "beta",
            locked(
                "old",
                "cursor/plugins",
                "https://github.com/cursor/plugins.git",
                "pstack/skills/beta/SKILL.md",
            ),
        ),
    ]);

    assert_eq!(pending_skills(&group, &lock), vec!["beta".to_string()]);
}

#[test]
fn test_source_identity_parses_github_tree_with_subpath() {
    assert_eq!(
        SourceIdentity::parse("https://github.com/cursor/plugins/tree/abc123/pstack"),
        Some(SourceIdentity {
            repo: "cursor/plugins".to_string(),
            subpath: Some("pstack".to_string()),
        })
    );
    assert_eq!(
        SourceIdentity::parse("https://github.com/cursor/plugins.git"),
        Some(SourceIdentity {
            repo: "cursor/plugins".to_string(),
            subpath: None,
        })
    );
    assert_eq!(SourceIdentity::parse("file:///tmp/skills"), None);
}

#[test]
fn test_removable_skills_only_removes_undeclared_entries_from_declared_source() {
    let manifest = sample_manifest();
    let lock = lock_with(&[
        (
            "alpha",
            locked(
                "abc123",
                "cursor/plugins",
                "https://github.com/cursor/plugins.git",
                "pstack/skills/alpha/SKILL.md",
            ),
        ),
        (
            "gamma",
            locked(
                "abc123",
                "cursor/plugins",
                "https://github.com/cursor/plugins.git",
                "pstack/skills/gamma/SKILL.md",
            ),
        ),
        (
            "delta",
            locked(
                "abc123",
                "someone/else",
                "https://github.com/someone/else.git",
                "pstack/skills/delta/SKILL.md",
            ),
        ),
        (
            "epsilon",
            locked(
                "abc123",
                "cursor/plugins",
                "https://github.com/cursor/plugins.git",
                "other/skills/epsilon/SKILL.md",
            ),
        ),
    ]);

    let removals = removable_skills(&manifest, &lock);

    assert_eq!(removals.len(), 1);
    assert_eq!(removals[0].0, "pstack");
    assert_eq!(removals[0].2, vec!["gamma".to_string()]);
}

#[test]
fn test_removable_skills_skips_unparseable_source() {
    let mut manifest = sample_manifest();
    manifest.skills.get_mut("pstack").unwrap().source = "file:///tmp/pstack".to_string();
    let lock = lock_with(&[(
        "gamma",
        locked(
            "abc123",
            "cursor/plugins",
            "https://github.com/cursor/plugins.git",
            "pstack/skills/gamma/SKILL.md",
        ),
    )]);

    assert!(removable_skills(&manifest, &lock).is_empty());
}

#[test]
fn test_parse_skill_lock_reads_commits_and_tolerates_unknown_fields() {
    let lock = parse_skill_lock(
        r#"{
            "skills": {
                "alpha": {
                    "commit": "abc123",
                    "source": "cursor/plugins",
                    "sourceUrl": "https://github.com/cursor/plugins.git",
                    "skillPath": "pstack/skills/alpha/SKILL.md"
                }
            },
            "version": 3
        }"#,
        Path::new(".skill-lock.json"),
    )
    .unwrap();

    assert_eq!(lock.skills["alpha"].commit.as_deref(), Some("abc123"));
    assert_eq!(
        lock.skills["alpha"].source.as_deref(),
        Some("cursor/plugins")
    );
}

#[test]
fn test_validate_skill_name_accepts_safe_names_and_rejects_paths() {
    assert!(validate_skill_name("principle-fix-root-causes").is_ok());
    assert!(validate_skill_name("skill_v2.1").is_ok());
    assert!(validate_skill_name("../escape").is_err());
    assert!(validate_skill_name("").is_err());
}

#[test]
fn test_repo_skills_manifest_declares_55_skills_and_keeps_panel_models() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("manifests/skills.yml");
    let content = fs::read_to_string(&path).unwrap();
    let manifest = parse_skills_manifest(&content, &path).unwrap();
    let group = manifest.skills.get("pstack").expect("pstack");

    assert_eq!(group.install.len(), 55);
    assert_eq!(group.excluded.len(), 5);
    assert!(content.contains("panel_models:"));
}
