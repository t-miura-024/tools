mod support;

use std::fs;
use std::path::Path;

use predicates::prelude::predicate;

const SKILLS_MANIFEST: &str = r#"skills:
  pstack:
    source: https://github.com/cursor/plugins/tree/abc123/pstack
    commit: abc123
    agent: opencode
    scope: global
    install:
      - alpha
      - beta
"#;

const SKILL_LOCK: &str = r#"{
  "skills": {
    "alpha": { "commit": "abc123", "source": "cursor/plugins", "sourceUrl": "https://github.com/cursor/plugins.git", "skillPath": "pstack/skills/alpha/SKILL.md" },
    "beta": { "commit": "abc123", "source": "cursor/plugins", "sourceUrl": "https://github.com/cursor/plugins.git", "skillPath": "pstack/skills/beta/SKILL.md" }
  },
  "version": 3
}"#;

const SKILL_LOCK_WITH_EXTRAS: &str = r#"{
  "skills": {
    "alpha": { "commit": "abc123", "source": "cursor/plugins", "sourceUrl": "https://github.com/cursor/plugins.git", "skillPath": "pstack/skills/alpha/SKILL.md" },
    "beta": { "commit": "abc123", "source": "cursor/plugins", "sourceUrl": "https://github.com/cursor/plugins.git", "skillPath": "pstack/skills/beta/SKILL.md" },
    "gamma": { "commit": "abc123", "source": "cursor/plugins", "sourceUrl": "https://github.com/cursor/plugins.git", "skillPath": "pstack/skills/gamma/SKILL.md" },
    "delta": { "commit": "abc123", "source": "someone/else", "sourceUrl": "https://github.com/someone/else.git", "skillPath": "pstack/skills/delta/SKILL.md" }
  },
  "version": 3
}"#;

const SKILL_LOCK_STALE: &str = r#"{
  "skills": {
    "alpha": { "commit": "old", "source": "cursor/plugins", "sourceUrl": "https://github.com/cursor/plugins.git", "skillPath": "pstack/skills/alpha/SKILL.md" },
    "beta": { "commit": "abc123", "source": "cursor/plugins", "sourceUrl": "https://github.com/cursor/plugins.git", "skillPath": "pstack/skills/beta/SKILL.md" }
  },
  "version": 3
}"#;

fn write_executable(path: &Path, content: &str) {
    use std::os::unix::fs::PermissionsExt;

    fs::write(path, content).expect("fake バイナリの書き込み");
    let mut permissions = fs::metadata(path).expect("metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).expect("実行権限の付与");
}

struct FakeTools {
    _dir: tempfile::TempDir,
    bin_dir: std::path::PathBuf,
    home: std::path::PathBuf,
    repo: std::path::PathBuf,
    npx_log: std::path::PathBuf,
}

impl FakeTools {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let bin_dir = dir.path().join("bin");
        let home = dir.path().join("home");
        let repo = dir.path().join("repo");
        let caskroom = dir.path().join("caskroom");
        fs::create_dir_all(&bin_dir).unwrap();
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(repo.join("src")).unwrap();
        fs::create_dir_all(repo.join("manifests")).unwrap();
        fs::create_dir_all(&caskroom).unwrap();

        fs::write(repo.join("Cargo.toml"), "[package]\nname = \"fake\"\n").unwrap();
        fs::write(repo.join("src/main.rs"), "fn main() {}\n").unwrap();
        fs::write(repo.join("manifests/Brewfile"), "").unwrap();
        fs::write(repo.join("manifests/mise.toml"), "[tools]\n").unwrap();
        fs::write(repo.join("manifests/bun-global.yml"), "packages: {}\n").unwrap();
        fs::write(repo.join("manifests/herdr-plugins.toml"), "").unwrap();
        fs::write(repo.join("manifests/skills.yml"), SKILLS_MANIFEST).unwrap();

        write_executable(
            &bin_dir.join("brew"),
            &format!(
                r#"#!/bin/sh
if [ "$1" = "--version" ]; then echo "Homebrew 4.0.0"; exit 0; fi
if [ "$1" = "--caskroom" ]; then echo "{}"; exit 0; fi
exit 0
"#,
                caskroom.display()
            ),
        );
        write_executable(
            &bin_dir.join("mise"),
            r#"#!/bin/sh
if [ "$1" = "--version" ]; then echo "mise 2025.0.0"; exit 0; fi
if [ "$1" = "trust" ]; then echo "trusted"; exit 0; fi
exit 0
"#,
        );
        write_executable(
            &bin_dir.join("herdr"),
            r#"#!/bin/sh
if [ "$1 $2" = "plugin list" ]; then echo '{"result":{"plugins":[]}}'; exit 0; fi
exit 0
"#,
        );

        let npx_log = dir.path().join("npx.log");
        write_executable(
            &bin_dir.join("npx"),
            r#"#!/bin/sh
if [ "$1 $2" = "-y skills" ]; then printf '%s\n' "$*" >> "$FAKE_NPX_LOG"; fi
exit 0
"#,
        );

        Self {
            _dir: dir,
            bin_dir,
            home,
            repo,
            npx_log,
        }
    }

    fn write_lock(&self, content: &str) {
        let lock_dir = self.home.join(".agents");
        fs::create_dir_all(&lock_dir).unwrap();
        fs::write(lock_dir.join(".skill-lock.json"), content).unwrap();
    }

    fn path_value(&self) -> String {
        format!(
            "{}:{}",
            self.bin_dir.display(),
            std::env::var("PATH").unwrap_or_default()
        )
    }

    fn npx_calls(&self) -> Vec<String> {
        fs::read_to_string(&self.npx_log)
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn run_install(&self) -> assert_cmd::assert::Assert {
        self.run(&["tool", "install"])
    }

    fn run_skills_install(&self) -> assert_cmd::assert::Assert {
        self.run(&["tool", "skills", "install"])
    }

    fn run(&self, args: &[&str]) -> assert_cmd::assert::Assert {
        let mut cmd = support::Command::cargo_bin("mt").unwrap();
        cmd.args(args)
            .current_dir(&self.repo)
            .env("HOME", &self.home)
            .env("PATH", self.path_value())
            .env("NO_COLOR", "1")
            .env("FAKE_NPX_LOG", &self.npx_log)
            .assert()
    }
}

#[test]
fn test_tool_install_applies_declared_skills_via_skills_cli() {
    let tools = FakeTools::new();
    tools
        .run_install()
        .success()
        .stdout(predicate::str::contains("スキルを manifest に同期"));

    assert_eq!(
        tools.npx_calls(),
        vec![
            "-y skills add https://github.com/cursor/plugins/tree/abc123/pstack -g -a opencode -y -s alpha beta"
                .to_string()
        ]
    );
}

#[test]
fn test_tool_install_does_not_reapply_skills_already_at_fixed_commit() {
    let tools = FakeTools::new();
    tools.write_lock(SKILL_LOCK);

    tools
        .run_install()
        .success()
        .stdout(predicate::str::contains("スキルは manifest と一致"));

    assert!(tools.npx_calls().is_empty());
}

#[test]
fn test_tool_install_removes_only_undeclared_skills_from_declared_source() {
    let tools = FakeTools::new();
    tools.write_lock(SKILL_LOCK_WITH_EXTRAS);

    tools.run_install().success();

    assert_eq!(
        tools.npx_calls(),
        vec!["-y skills remove gamma -g -a opencode -y".to_string()]
    );
}

#[test]
fn test_tool_install_reapplies_only_stale_skills() {
    let tools = FakeTools::new();
    tools.write_lock(SKILL_LOCK_STALE);

    tools.run_install().success();

    assert_eq!(
        tools.npx_calls(),
        vec![
            "-y skills add https://github.com/cursor/plugins/tree/abc123/pstack -g -a opencode -y -s alpha"
                .to_string()
        ]
    );
}

#[test]
fn test_skills_install_applies_declared_skills_via_skills_cli() {
    let tools = FakeTools::new();
    tools
        .run_skills_install()
        .success()
        .stdout(predicate::str::contains("スキルを manifest に同期"));

    assert_eq!(
        tools.npx_calls(),
        vec![
            "-y skills add https://github.com/cursor/plugins/tree/abc123/pstack -g -a opencode -y -s alpha beta"
                .to_string()
        ]
    );
}

#[test]
fn test_skills_install_does_not_reapply_skills_already_at_fixed_commit() {
    let tools = FakeTools::new();
    tools.write_lock(SKILL_LOCK);

    tools
        .run_skills_install()
        .success()
        .stdout(predicate::str::contains("スキルは manifest と一致"));

    assert!(tools.npx_calls().is_empty());
}

#[test]
fn test_skills_install_removes_only_undeclared_skills_from_declared_source() {
    let tools = FakeTools::new();
    tools.write_lock(SKILL_LOCK_WITH_EXTRAS);

    tools.run_skills_install().success();

    assert_eq!(
        tools.npx_calls(),
        vec!["-y skills remove gamma -g -a opencode -y".to_string()]
    );
}

#[test]
fn test_skills_install_reapplies_only_stale_skills() {
    let tools = FakeTools::new();
    tools.write_lock(SKILL_LOCK_STALE);

    tools.run_skills_install().success();

    assert_eq!(
        tools.npx_calls(),
        vec![
            "-y skills add https://github.com/cursor/plugins/tree/abc123/pstack -g -a opencode -y -s alpha"
                .to_string()
        ]
    );
}
