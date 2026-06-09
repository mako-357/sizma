//! sizma — 園丁の道具 (CLI)。
//!
//! Phase 0 では `serve` (daemon) と `look` (snapshot 表示) の 2 動詞のみ。

use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use sizma_core::{
    Garden, Sizma, load_seeds_dir, read_garden, write_garden_atomic,
};
use tokio::signal;
use tokio::time::interval;
use tracing::{info, warn};

/// sizma — 生ける庭の園丁の道具
#[derive(Parser, Debug)]
#[command(name = "sizma", version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    cmd: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// daemon を起動する。Ctrl-C まで庭の時間を進め続ける。
    Serve {
        /// 種カタログのディレクトリ
        #[arg(long, default_value = "seeds")]
        seeds_dir: PathBuf,
        /// 庭のスナップショット書き出し先
        #[arg(long, default_value = "garden.kdl")]
        garden: PathBuf,
        /// 1 tick の間隔 (ms)。 1 秒 = 1 歳のペース。
        #[arg(long, default_value_t = 1000)]
        tick_ms: u64,
        /// 何 tick ごとに snapshot 書出すか
        #[arg(long, default_value_t = 5)]
        snapshot_every: u64,
    },
    /// 現在の庭を見る (garden.kdl を整形表示)。
    Look {
        #[arg(long, default_value = "garden.kdl")]
        garden: PathBuf,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();
    match cli.cmd {
        Command::Serve {
            seeds_dir,
            garden,
            tick_ms,
            snapshot_every,
        } => serve(&seeds_dir, &garden, tick_ms, snapshot_every).await,
        Command::Look { garden } => look(&garden),
    }
}

async fn serve(
    seeds_dir: &std::path::Path,
    garden_path: &std::path::Path,
    tick_ms: u64,
    snapshot_every: u64,
) -> Result<()> {
    let mut sizma = Sizma::new();

    // 既存の garden があれば復元 (age を引き継ぐ)、無ければ seeds から芽吹かせる。
    let restored = read_garden(garden_path).context("read existing garden")?;
    match restored {
        Some(garden) => {
            info!(
                count = garden.plants.len(),
                "既存の garden を復元 (age 引き継ぎ)"
            );
            for plant in &garden.plants {
                sizma.restore(plant);
            }
        }
        None => {
            let seeds = load_seeds_dir(seeds_dir).context("load seeds")?;
            info!(
                count = seeds.len(),
                dir = %seeds_dir.display(),
                "種カタログから芽吹かせる"
            );
            for seed in &seeds {
                info!(id = %seed.id, species = %seed.species, "plant");
                sizma.plant(seed);
            }
        }
    }

    if sizma.snapshot().plants.is_empty() {
        warn!(
            "庭が空のまま起動した (seeds/ に *.kdl が無い可能性)。 tick は走るが何も育たない。"
        );
    }

    // 初回 snapshot
    write_garden_atomic(&sizma.snapshot(), garden_path).context("initial snapshot")?;

    info!(
        tick_ms,
        snapshot_every,
        garden = %garden_path.display(),
        "sizma daemon 起動。 Ctrl-C で停止。"
    );

    let mut ticker = interval(Duration::from_millis(tick_ms));
    ticker.tick().await; // 1 回目は即時で消費される

    loop {
        tokio::select! {
            _ = ticker.tick() => {
                sizma.tick();
                if sizma.tick_count % snapshot_every == 0 {
                    let garden = sizma.snapshot();
                    if let Err(e) = write_garden_atomic(&garden, garden_path) {
                        warn!(error = %e, "snapshot 失敗");
                    }
                }
            }
            _ = signal::ctrl_c() => {
                info!(tick_count = sizma.tick_count, "停止 signal。 最後の snapshot を書き出します。");
                let garden = sizma.snapshot();
                write_garden_atomic(&garden, garden_path).context("final snapshot")?;
                return Ok(());
            }
        }
    }
}

fn look(garden_path: &std::path::Path) -> Result<()> {
    let garden = read_garden(garden_path)
        .with_context(|| format!("read {}", garden_path.display()))?;
    let Some(garden) = garden else {
        println!("garden.kdl はまだありません ({})。", garden_path.display());
        println!("`sizma serve` で daemon を起動してください。");
        return Ok(());
    };
    render_garden(&garden);
    Ok(())
}

fn render_garden(garden: &Garden) {
    if garden.plants.is_empty() {
        println!("庭は空です。");
        return;
    }
    println!("🌱 庭の住人: {} 体", garden.plants.len());
    println!();
    // species ごとに集計しつつ、 各 entity も列挙
    for (i, plant) in garden.plants.iter().enumerate() {
        println!("  [{i:>3}] {:<12} age={}", plant.species, plant.age);
    }
}
