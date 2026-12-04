mod support;
use predicates::prelude::predicate;
use support::Command;

#[test]
fn test_mt_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("個人用 CLI ツール群"));
}

#[test]
fn test_mt_git_repo_create_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["git", "repo", "create", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("GitHub リポジトリ"));
}

#[test]
fn test_mt_git_worktree_select_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["git", "worktree", "select", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Git worktree"));
}

#[test]
fn test_mt_git_worktree_create_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["git", "worktree", "create", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Git worktree と新規ブランチを対話的に作成",
        ));
}

#[test]
fn test_mt_git_worktree_delete_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["git", "worktree", "delete", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Git worktree を対話的に削除"));
}

#[test]
fn test_mt_git_sync_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["git", "sync", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("現在のブランチを upstream と同期"));
}

#[test]
fn test_mt_git_ship_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["git", "ship", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("ステージ・コミット・プッシュ"));
}

#[test]
fn test_mt_opencode_oauth_setup_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["opencode", "oauth", "setup", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Google OAuth"));
}

#[test]
fn test_mt_opencode_web_expose_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["opencode", "web", "expose", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("OpenCode Web"));
}

#[test]
fn test_mt_opencode_web_stop_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["opencode", "web", "stop", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("ngrok セッション"));
}

#[test]
fn test_mt_tool_install_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["tool", "install", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("マニフェスト"));
}

#[test]
fn test_mt_tool_verify_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["tool", "verify", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Homebrew / mise"));
}

#[test]
fn test_mt_tool_brew_upgrade_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["tool", "brew", "upgrade", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Homebrew パッケージ"));
}

#[test]
fn test_mt_tool_bun_upgrade_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["tool", "bun", "upgrade", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("bun global パッケージ"));
}

#[test]
fn test_mt_tool_skills_add_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["tool", "skills", "add", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("skills.yml"))
        .stdout(predicate::str::contains("スキル名"));
}

#[test]
fn test_mt_tool_skills_remove_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["tool", "skills", "remove", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("skills.yml"));
}

#[test]
fn test_mt_tool_skills_list_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["tool", "skills", "list", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("一覧"));
}

#[test]
fn test_mt_tool_mise_upgrade_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["tool", "mise", "upgrade", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("mise ツール"));
}

#[test]
fn test_mt_self_install_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["self", "install", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("ビルド"));
}

#[test]
fn test_mt_plan_draft_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["plan", "draft", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("draft で作成"));
}

#[test]
fn test_mt_plan_draft_help_non_interactive_args() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["plan", "draft", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--title"))
        .stdout(predicate::str::contains("--body-file"))
        .stdout(predicate::str::contains("--repo"));
}

#[test]
fn test_mt_plan_draft_partial_args_title_only() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["plan", "draft", "--title", "some title"])
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "--title, --body-file, --repo を同時に指定",
        ))
        .stderr(predicate::str::contains("--body-file"))
        .stderr(predicate::str::contains("--repo"));
}

#[test]
fn test_mt_plan_draft_partial_args_missing_repo() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args([
        "plan",
        "draft",
        "--title",
        "t",
        "--body-file",
        "/tmp/body.md",
    ])
    .assert()
    .failure()
    .stderr(predicate::str::contains("--repo"));
}

#[test]
fn test_mt_plan_draft_partial_args_missing_title_and_body_file() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["plan", "draft", "--repo", "/tmp"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("--title"))
        .stderr(predicate::str::contains("--body-file"));
}

#[test]
fn test_mt_plan_draft_missing_body_file() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args([
        "plan",
        "draft",
        "--title",
        "t",
        "--body-file",
        "/nonexistent/mt-plan-draft-body.md",
        "--repo",
        "/tmp",
    ])
    .assert()
    .failure()
    .stderr(predicate::str::contains("body ファイルが見つかりません"));
}

#[test]
fn test_mt_doctor_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.arg("doctor")
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("健全性"));
}

#[test]
fn test_mt_herdr_workspace_template_create_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["herdr", "workspace", "template", "create", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("名前付きテンプレートとして保存"));
}

#[test]
fn test_mt_herdr_workspace_template_apply_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["herdr", "workspace", "template", "apply", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("既存タブを置換"));
}

#[test]
fn test_mt_herdr_workspace_template_delete_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["herdr", "workspace", "template", "delete", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("一覧から選択して削除"));
}

#[test]
fn test_mt_herdr_workspace_template_requires_workspace_id() {
    // HERDR_WORKSPACE_ID 未設定では推測せずエラーになる
    for sub in ["create", "apply", "delete"] {
        let mut cmd = Command::cargo_bin("mt").unwrap();
        cmd.args(["herdr", "workspace", "template", sub])
            .env_remove("HERDR_WORKSPACE_ID")
            .assert()
            .failure()
            .stderr(predicate::str::contains("HERDR_WORKSPACE_ID"))
            .stderr(predicate::str::contains("推測"));
    }
}

#[test]
fn test_mt_herdr_workspace_template_requires_tty() {
    // HERDR_WORKSPACE_ID が設定されていても非 TTY（パイプ）では対話不能エラーになる
    for sub in ["create", "apply", "delete"] {
        let mut cmd = Command::cargo_bin("mt").unwrap();
        cmd.args(["herdr", "workspace", "template", sub])
            .env("HERDR_WORKSPACE_ID", "w-test")
            .assert()
            .failure()
            .stderr(predicate::str::contains("TTY"));
    }
}

#[test]
fn test_mt_herdr_tab_duplicate_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["herdr", "tab", "duplicate", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("同一ワークスペース内"));
}

#[test]
fn test_mt_herdr_tab_template_create_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["herdr", "tab", "template", "create", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("タブテンプレートとして保存"));
}

#[test]
fn test_mt_herdr_tab_template_apply_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["herdr", "tab", "template", "apply", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("実行中タブに反映"));
}

#[test]
fn test_mt_herdr_tab_template_delete_help() {
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["herdr", "tab", "template", "delete", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("一覧から選択して削除"));
}

#[test]
fn test_mt_herdr_tab_requires_ids() {
    // HERDR_WORKSPACE_ID / HERDR_TAB_ID 未設定では推測せずエラーになる
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["herdr", "tab", "duplicate"])
        .env_remove("HERDR_WORKSPACE_ID")
        .env_remove("HERDR_TAB_ID")
        .assert()
        .failure()
        .stderr(predicate::str::contains("HERDR_"))
        .stderr(predicate::str::contains("推測"));
    for sub in ["create", "apply", "delete"] {
        let mut cmd = Command::cargo_bin("mt").unwrap();
        cmd.args(["herdr", "tab", "template", sub])
            .env_remove("HERDR_WORKSPACE_ID")
            .env_remove("HERDR_TAB_ID")
            .assert()
            .failure()
            .stderr(predicate::str::contains("HERDR_"))
            .stderr(predicate::str::contains("推測"));
    }
}

#[test]
fn test_mt_herdr_tab_requires_tty() {
    // ID が設定されていても非 TTY（パイプ）では対話不能エラーになる
    let mut cmd = Command::cargo_bin("mt").unwrap();
    cmd.args(["herdr", "tab", "duplicate"])
        .env("HERDR_WORKSPACE_ID", "w-test")
        .env("HERDR_TAB_ID", "w-test:t1")
        .assert()
        .failure()
        .stderr(predicate::str::contains("TTY"));
    for sub in ["create", "apply", "delete"] {
        let mut cmd = Command::cargo_bin("mt").unwrap();
        cmd.args(["herdr", "tab", "template", sub])
            .env("HERDR_WORKSPACE_ID", "w-test")
            .env("HERDR_TAB_ID", "w-test:t1")
            .assert()
            .failure()
            .stderr(predicate::str::contains("TTY"));
    }
}
