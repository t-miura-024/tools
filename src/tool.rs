use clap::Subcommand;

mod brew;
mod bun;
mod cask;
mod install;
mod mise;
pub(crate) mod shared;
mod skills;
pub mod verify;

#[derive(Subcommand)]
pub enum ToolCommands {
    /// リポジトリのマニフェストからツールをインストール
    Install,
    /// Homebrew / mise のツールマニフェストを検証
    Verify,
    /// Homebrew 操作
    #[command(subcommand)]
    Brew(ToolBrewCommands),
    /// mise ツール操作
    #[command(subcommand)]
    Mise(ToolMiseCommands),
    /// bun global パッケージ操作
    #[command(subcommand)]
    Bun(ToolBunCommands),
    /// Agent Skills 操作
    #[command(subcommand)]
    Skills(ToolSkillsCommands),
}

#[derive(Subcommand)]
pub enum ToolBrewCommands {
    /// インストール済み Homebrew パッケージを更新
    Upgrade,
}

#[derive(Subcommand)]
pub enum ToolMiseCommands {
    /// マニフェスト記載の mise ツールを更新
    Upgrade,
}

#[derive(Subcommand)]
pub enum ToolBunCommands {
    /// マニフェスト記載の bun global パッケージを更新
    Upgrade,
}

#[derive(Subcommand)]
pub enum ToolSkillsCommands {
    /// skills.yml にスキルを追加し、そのスキルだけを適用
    Add {
        /// 追加するスキル名
        skill: String,
    },
    /// skills.yml からスキルを削除し、そのスキルだけを削除
    Remove {
        /// 削除するスキル名
        skill: String,
    },
    /// skills.yml の宣言と導入状態を一覧表示
    List,
}

pub fn run(cmd: ToolCommands) -> anyhow::Result<()> {
    match cmd {
        ToolCommands::Install => install::install(),
        ToolCommands::Verify => verify::verify(),
        ToolCommands::Brew(sub) => match sub {
            ToolBrewCommands::Upgrade => brew::upgrade(),
        },
        ToolCommands::Mise(sub) => match sub {
            ToolMiseCommands::Upgrade => mise::upgrade(),
        },
        ToolCommands::Bun(sub) => match sub {
            ToolBunCommands::Upgrade => bun::upgrade(),
        },
        ToolCommands::Skills(sub) => skills::run(sub),
    }
}
