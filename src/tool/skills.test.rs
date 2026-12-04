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
fn test_add_skill_to_manifest_appends_to_install_and_preserves_other_sections() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("skills.yml");
    fs::write(&path, SAMPLE_MANIFEST).unwrap();

    add_skill_to_manifest(&path, "pstack", "delta").unwrap();

    let content = fs::read_to_string(&path).unwrap();
    assert!(content.contains("      - beta\n      - delta\n"));
    assert!(content.contains("panel_models:"));
    assert!(content.contains("      - gamma"));
    assert!(content.contains("# 入口"));

    let manifest = parse_skills_manifest(&content, &path).unwrap();
    assert_eq!(
        manifest.skills["pstack"].install,
        vec!["alpha".to_string(), "beta".to_string(), "delta".to_string()]
    );
}

#[test]
fn test_remove_skill_from_manifest_removes_only_target_line() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("skills.yml");
    fs::write(&path, SAMPLE_MANIFEST).unwrap();

    remove_skill_from_manifest(&path, "pstack", "beta").unwrap();

    let content = fs::read_to_string(&path).unwrap();
    assert!(!content.contains("      - beta\n"));
    assert!(content.contains("      - alpha\n"));
    assert!(content.contains("panel_models:"));
    assert!(content.contains("      - gamma"));

    let manifest = parse_skills_manifest(&content, &path).unwrap();
    assert_eq!(manifest.skills["pstack"].install, vec!["alpha".to_string()]);
}

#[test]
fn test_remove_skill_from_manifest_rejects_missing_skill() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("skills.yml");
    fs::write(&path, SAMPLE_MANIFEST).unwrap();

    let error = remove_skill_from_manifest(&path, "pstack", "unknown").unwrap_err();

    assert!(format!("{error:#}").contains("見つかりません"));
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
    let lock = SkillLock {
        skills: BTreeMap::from([
            (
                "alpha".to_string(),
                LockedSkill {
                    commit: Some("abc123".to_string()),
                },
            ),
            (
                "beta".to_string(),
                LockedSkill {
                    commit: Some("old".to_string()),
                },
            ),
        ]),
    };

    assert_eq!(pending_skills(&group, &lock), vec!["beta".to_string()]);
}

#[test]
fn test_parse_skill_lock_reads_commits_and_tolerates_unknown_fields() {
    let lock = parse_skill_lock(
        r#"{
            "skills": {
                "alpha": {
                    "commit": "abc123",
                    "source": "cursor/plugins"
                }
            },
            "version": 3
        }"#,
        Path::new(".skill-lock.json"),
    )
    .unwrap();

    assert_eq!(lock.skills["alpha"].commit.as_deref(), Some("abc123"));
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
