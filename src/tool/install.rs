use std::collections::BTreeSet;
use std::fs;
use std::io::IsTerminal;
use std::path::Path;

use anyhow::Context;
use dialoguer::Confirm;
use regex::Regex;

use crate::cli::style;
use crate::tool::cask::broken_brewfile_casks;
use crate::tool::shared::{
    BunGlobalPackage, Manifests, ToolCommandSpec, command_output_spec, ensure_command,
    ensure_mise_trusted, mise_exec_prefix, parse_bun_pm_ls_output, read_bun_global_packages,
    run_tool_command, run_tool_command_status,
};

pub(super) fn install() -> anyhow::Result<()> {
    style::intro("ツールインストール");

    let manifests = Manifests::discover()?;
    manifests.ensure_files()?;
    ensure_command("brew")?;
    ensure_command("mise")?;
    ensure_mise_trusted(&manifests.manifest_dir, &manifests.mise_toml)?;
    let bun_packages = read_bun_global_packages(&manifests.bun_global)?;

    ensure_brew_taps_trusted(&manifests.brewfile, &manifests.root)?;
    repair_broken_casks(&manifests)?;
    run_tool_command(
        &brew_bundle_install_command(&manifests.brewfile),
        &manifests.root,
    )?;
    run_tool_command(
        &mise_install_command(&manifests.manifest_dir),
        &manifests.root,
    )?;
    if !bun_packages.is_empty() {
        run_tool_command(
            &bun_global_install_command(&manifests.manifest_dir, &bun_packages),
            &manifests.root,
        )?;
        run_tool_command(
            &mise_reshim_command(&manifests.manifest_dir),
            &manifests.root,
        )?;
    }
    crate::tool::skills::apply_with_tool_install(&manifests)?;
    cleanup_after_install(&manifests, &bun_packages)?;
    crate::herdr::plugin::sync_with_tool_install(&manifests)?;

    style::outro("✅ ツールのインストールが完了しました");
    Ok(())
}

/// Brewfile の cask のうち実体が欠けているものを再インストールする。
///
/// `brew bundle install` は Caskroom のメタデータだけを見て「インストール済み」と
/// 判定するため、アプリ本体が Homebrew を経由せずに消えると何もしない。
fn repair_broken_casks(manifests: &Manifests) -> anyhow::Result<()> {
    style::info("Brewfile の cask の実体を確認します");
    let broken = broken_brewfile_casks(&manifests.brewfile)?;

    if broken.is_empty() {
        style::success("実体が欠けている cask はありません");
        return Ok(());
    }

    for cask in &broken {
        style::warn(&format!(
            "{} の実体が欠けています: {}",
            cask.spec,
            cask.dangling_display()
        ));
    }

    let specs: Vec<String> = broken.into_iter().map(|cask| cask.spec).collect();
    run_tool_command(&brew_reinstall_casks_command(&specs), &manifests.root)
}

fn brew_reinstall_casks_command(casks: &[String]) -> ToolCommandSpec {
    let mut args = vec!["reinstall".to_string(), "--cask".to_string()];
    args.extend(casks.iter().cloned());
    ToolCommandSpec::new("brew", args)
}

fn cleanup_after_install(
    manifests: &Manifests,
    bun_packages: &[BunGlobalPackage],
) -> anyhow::Result<()> {
    run_cleanup_preview(
        "Brewfile 管理対象外の依存",
        &brew_bundle_cleanup_preview_command(&manifests.brewfile),
        &brew_bundle_cleanup_force_command(&manifests.brewfile),
        &manifests.root,
    )?;
    run_cleanup_preview(
        "mise",
        &mise_prune_preview_command(&manifests.manifest_dir),
        &mise_prune_tools_command(&manifests.manifest_dir),
        &manifests.root,
    )?;
    cleanup_bun_globals(manifests, bun_packages)?;

    Ok(())
}

fn run_cleanup_preview(
    label: &str,
    preview_command: &ToolCommandSpec,
    force_command: &ToolCommandSpec,
    current_dir: &Path,
) -> anyhow::Result<()> {
    style::info(&format!("{label} の削除候補を確認します"));
    let status = run_tool_command_status(preview_command, current_dir)?;

    if status.success() {
        style::success(&format!("{label} の削除候補はありません"));
        return Ok(());
    }

    if status.code() != Some(1) {
        anyhow::bail!("{label} の削除候補確認に失敗しました");
    }

    match confirm_cleanup(&format!("{label} の削除候補があります。削除しますか？"))?
    {
        Some(true) => run_tool_command(force_command, current_dir)?,
        Some(false) => style::info(&format!("{label} の削除はスキップしました")),
        None => style::info(&format!(
            "{label} の削除はスキップしました（非対話環境のため確認できません）"
        )),
    }

    Ok(())
}

/// 削除確認を行う。非 TTY（ログへのリダイレクト等）では確認できないため `None` を返す。
fn confirm_cleanup(prompt: &str) -> anyhow::Result<Option<bool>> {
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        return Ok(None);
    }

    Ok(Some(
        Confirm::new()
            .with_prompt(prompt)
            .default(false)
            .interact()?,
    ))
}

fn cleanup_bun_globals(
    manifests: &Manifests,
    desired_packages: &[BunGlobalPackage],
) -> anyhow::Result<()> {
    style::info("bun global の削除候補を確認します");
    let installed_packages =
        installed_bun_global_packages(&manifests.manifest_dir, &manifests.root)?;
    let desired_names: Vec<String> = desired_packages
        .iter()
        .map(|package| package.name.clone())
        .collect();
    let removable = removable_bun_global_packages(&installed_packages, &desired_names);

    if removable.is_empty() {
        style::success("bun global の削除候補はありません");
        return Ok(());
    }

    for package in &removable {
        style::info(&format!("削除候補: bun global {}", package));
    }

    match confirm_cleanup("bun global の削除候補があります。削除しますか？")? {
        Some(true) => {
            run_tool_command(
                &bun_global_uninstall_command(&manifests.manifest_dir, &removable),
                &manifests.root,
            )?;
            run_tool_command(
                &mise_reshim_command(&manifests.manifest_dir),
                &manifests.root,
            )?;
        }
        Some(false) => style::info("bun global の削除はスキップしました"),
        None => {
            style::info("bun global の削除はスキップしました（非対話環境のため確認できません）")
        }
    }

    Ok(())
}

fn installed_bun_global_packages(
    manifest_dir: &Path,
    current_dir: &Path,
) -> anyhow::Result<Vec<String>> {
    let output = command_output_spec(&bun_global_list_command(manifest_dir), current_dir)?;
    let packages = parse_bun_pm_ls_output(&output);
    Ok(packages)
}

fn removable_bun_global_packages(installed: &[String], desired: &[String]) -> Vec<String> {
    let desired: BTreeSet<&str> = desired.iter().map(String::as_str).collect();

    installed
        .iter()
        .filter(|package| !desired.contains(package.as_str()))
        .cloned()
        .collect()
}

fn brew_bundle_install_command(brewfile: &Path) -> ToolCommandSpec {
    ToolCommandSpec::new(
        "brew",
        [
            "bundle".to_string(),
            "install".to_string(),
            "--file".to_string(),
            brewfile.to_string_lossy().to_string(),
        ],
    )
}

fn ensure_brew_taps_trusted(brewfile: &Path, current_dir: &Path) -> anyhow::Result<()> {
    style::info("Brewfile の tap を trust します");
    let content = fs::read_to_string(brewfile)
        .with_context(|| format!("Brewfile を読み込めません: {}", brewfile.display()))?;
    let re = Regex::new(r#"^tap\s+"([^"]+)""#).unwrap();
    let taps: Vec<String> = content
        .lines()
        .filter_map(|line| {
            re.captures(line)
                .and_then(|caps| caps.get(1))
                .map(|m| m.as_str().to_string())
        })
        .collect();

    if taps.is_empty() {
        style::success("trust 対象の tap はありません");
        return Ok(());
    }

    for tap in &taps {
        run_tool_command(&brew_trust_command(tap), current_dir)?;
    }
    Ok(())
}

fn brew_trust_command(tap: &str) -> ToolCommandSpec {
    ToolCommandSpec::new("brew", ["trust".to_string(), tap.to_string()])
}

fn brew_bundle_cleanup_preview_command(brewfile: &Path) -> ToolCommandSpec {
    ToolCommandSpec::new(
        "brew",
        [
            "bundle".to_string(),
            "cleanup".to_string(),
            "--file".to_string(),
            brewfile.to_string_lossy().to_string(),
        ],
    )
}

fn brew_bundle_cleanup_force_command(brewfile: &Path) -> ToolCommandSpec {
    ToolCommandSpec::new(
        "brew",
        [
            "bundle".to_string(),
            "cleanup".to_string(),
            "--force".to_string(),
            "--file".to_string(),
            brewfile.to_string_lossy().to_string(),
        ],
    )
}

fn mise_install_command(manifest_dir: &Path) -> ToolCommandSpec {
    ToolCommandSpec::new(
        "mise",
        [
            "install".to_string(),
            "-C".to_string(),
            manifest_dir.to_string_lossy().to_string(),
        ],
    )
}

fn mise_prune_preview_command(manifest_dir: &Path) -> ToolCommandSpec {
    ToolCommandSpec::new(
        "mise",
        [
            "prune".to_string(),
            "--dry-run-code".to_string(),
            "--tools".to_string(),
            "-C".to_string(),
            manifest_dir.to_string_lossy().to_string(),
        ],
    )
}

fn mise_prune_tools_command(manifest_dir: &Path) -> ToolCommandSpec {
    ToolCommandSpec::new(
        "mise",
        [
            "prune".to_string(),
            "--tools".to_string(),
            "--yes".to_string(),
            "-C".to_string(),
            manifest_dir.to_string_lossy().to_string(),
        ],
    )
}

fn mise_reshim_command(manifest_dir: &Path) -> ToolCommandSpec {
    ToolCommandSpec::new(
        "mise",
        [
            "reshim".to_string(),
            "-C".to_string(),
            manifest_dir.to_string_lossy().to_string(),
        ],
    )
}

fn bun_global_install_command(
    manifest_dir: &Path,
    packages: &[BunGlobalPackage],
) -> ToolCommandSpec {
    let mut args = mise_exec_prefix(manifest_dir);
    args.extend(["bun".to_string(), "install".to_string(), "-g".to_string()]);
    args.extend(packages.iter().map(bun_global_install_spec));
    ToolCommandSpec::new("mise", args)
}

/// `bun install -g` に渡す install spec を生成する。
/// repo エントリは `<name>@github:<repo>` 形式にし、インストール後のパッケージ名が
/// マニフェストキーと一致することを保証する（verify / cleanup の名前突合の前提）。
fn bun_global_install_spec(package: &BunGlobalPackage) -> String {
    match &package.repo {
        Some(repo) => format!("{}@github:{}", package.name, repo),
        None => format!(
            "{}@{}",
            package.name,
            package
                .version
                .as_deref()
                .expect("マニフェスト検証で version または repo のいずれかが保証される")
        ),
    }
}

fn bun_global_list_command(manifest_dir: &Path) -> ToolCommandSpec {
    let mut args = mise_exec_prefix(manifest_dir);
    args.extend([
        "bun".to_string(),
        "pm".to_string(),
        "ls".to_string(),
        "-g".to_string(),
    ]);
    ToolCommandSpec::new("mise", args)
}

fn bun_global_uninstall_command(manifest_dir: &Path, packages: &[String]) -> ToolCommandSpec {
    let mut args = mise_exec_prefix(manifest_dir);
    args.extend(["bun".to_string(), "remove".to_string(), "-g".to_string()]);
    args.extend(packages.iter().cloned());
    ToolCommandSpec::new("mise", args)
}

#[cfg(test)]
#[path = "install.test.rs"]
mod tests;
