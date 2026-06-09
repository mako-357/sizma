//! sizma-core — 生ける庭の核
//!
//! KDL → ECS World → tick → KDL の最小ループ。Phase 0 ではこれが回りさえすればよい。

use std::path::Path;

use anyhow::{Context, Result};
use bevy_ecs::prelude::*;
use club_kdl::{KdlDeserialize, KdlDocument, KdlSerialize};

// ============================================================================
// KDL-facing types — user / daemon が読み書きする外側の形
// ============================================================================

/// 種カタログの 1 エントリ (`seeds/*.kdl`)。 user authoring。
///
/// ```kdl
/// seed "hello" species="rose"
/// ```
#[derive(Debug, Clone, KdlDeserialize, KdlSerialize)]
#[kdl(name = "seed")]
pub struct Seed {
    #[kdl(argument)]
    pub id: String,
    #[kdl(property)]
    pub species: String,
}

/// 庭に植わっている 1 体。snapshot されると `garden.kdl` に並ぶ。
///
/// ```kdl
/// plant species="rose" age=42
/// ```
#[derive(Debug, Clone, KdlDeserialize, KdlSerialize)]
#[kdl(name = "plant")]
pub struct Plant {
    #[kdl(property)]
    pub species: String,
    #[kdl(property)]
    pub age: u64,
}

/// 庭そのもの。daemon が周期的に `garden.kdl` に書き出す。
///
/// ```kdl
/// garden {
///     plant species="rose" age=42
/// }
/// ```
#[derive(Debug, Clone, KdlDeserialize, KdlSerialize)]
#[kdl(name = "garden")]
pub struct Garden {
    #[kdl(children)]
    pub plants: Vec<Plant>,
}

// ============================================================================
// ECS components — runtime の世界
// ============================================================================

#[derive(Component, Debug, Clone)]
pub struct Species(pub String);

#[derive(Component, Debug, Clone, Copy)]
pub struct Age(pub u64);

// ============================================================================
// Sizma — World + Schedule の薄い owner
// ============================================================================

pub struct Sizma {
    pub world: World,
    pub schedule: Schedule,
    pub tick_count: u64,
}

impl Default for Sizma {
    fn default() -> Self {
        Self::new()
    }
}

impl Sizma {
    pub fn new() -> Self {
        let world = World::new();
        let mut schedule = Schedule::default();
        schedule.add_systems(tick_age);
        Self {
            world,
            schedule,
            tick_count: 0,
        }
    }

    /// 種を 1 つ蒔く (= Entity を spawn する)。 Phase 0 では Age=0 から。
    pub fn plant(&mut self, seed: &Seed) {
        self.world.spawn((Species(seed.species.clone()), Age(0)));
    }

    /// 既存スナップショットから復元する (Age を引き継ぐ)。
    pub fn restore(&mut self, plant: &Plant) {
        self.world
            .spawn((Species(plant.species.clone()), Age(plant.age)));
    }

    /// 1 tick 進める。 systems が走る (= Age++)。
    pub fn tick(&mut self) {
        self.schedule.run(&mut self.world);
        self.tick_count += 1;
    }

    /// 現在の World 状態を Garden 構造に映す (snapshot)。
    pub fn snapshot(&mut self) -> Garden {
        let mut plants = Vec::new();
        let mut query = self.world.query::<(&Species, &Age)>();
        for (species, age) in query.iter(&self.world) {
            plants.push(Plant {
                species: species.0.clone(),
                age: age.0,
            });
        }
        Garden { plants }
    }
}

fn tick_age(mut q: Query<&mut Age>) {
    for mut age in &mut q {
        age.0 += 1;
    }
}

// ============================================================================
// 永続化 — seeds/*.kdl 読込 / garden.kdl 書出 (atomic)
// ============================================================================

/// `seeds_dir` 配下の `*.kdl` を全部読み、`seed` ノードを集めて返す。
pub fn load_seeds_dir(seeds_dir: &Path) -> Result<Vec<Seed>> {
    let mut seeds = Vec::new();
    if !seeds_dir.exists() {
        return Ok(seeds);
    }
    for entry in std::fs::read_dir(seeds_dir)
        .with_context(|| format!("read_dir({})", seeds_dir.display()))?
    {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("kdl") {
            continue;
        }
        let content =
            std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
        let doc: KdlDocument = content
            .parse()
            .with_context(|| format!("parse {}", path.display()))?;
        for node in doc.nodes() {
            if node.name().value() == "seed" {
                seeds.push(
                    Seed::from_kdl_node(node)
                        .with_context(|| format!("Seed::from_kdl_node in {}", path.display()))?,
                );
            }
        }
    }
    Ok(seeds)
}

/// Garden を KDL 文字列に整形する。
pub fn garden_to_kdl(garden: &Garden) -> Result<String> {
    let node = garden.to_kdl_node().context("Garden::to_kdl_node")?;
    let mut doc = KdlDocument::new();
    doc.nodes_mut().push(node);
    doc.autoformat();
    Ok(doc.to_string())
}

/// `garden.kdl` を atomic に書き出す (tmp + rename)。
pub fn write_garden_atomic(garden: &Garden, path: &Path) -> Result<()> {
    let content = garden_to_kdl(garden)?;
    let tmp = path.with_extension("kdl.tmp");
    std::fs::write(&tmp, content).with_context(|| format!("write {}", tmp.display()))?;
    std::fs::rename(&tmp, path)
        .with_context(|| format!("rename {} -> {}", tmp.display(), path.display()))?;
    Ok(())
}

/// 既存の `garden.kdl` を読んで復元 (Phase 0 stretch goal)。
pub fn read_garden(path: &Path) -> Result<Option<Garden>> {
    if !path.exists() {
        return Ok(None);
    }
    let content =
        std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    let doc: KdlDocument = content
        .parse()
        .with_context(|| format!("parse {}", path.display()))?;
    for node in doc.nodes() {
        if node.name().value() == "garden" {
            let garden = Garden::from_kdl_node(node).context("Garden::from_kdl_node")?;
            return Ok(Some(garden));
        }
    }
    Ok(None)
}

// ============================================================================
// Tests — KDL round-trip + tick の最小確認
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_roundtrip() {
        let kdl = r#"seed "hello" species="rose""#;
        let doc: KdlDocument = kdl.parse().unwrap();
        let node = doc.nodes().first().unwrap();
        let seed = Seed::from_kdl_node(node).unwrap();
        assert_eq!(seed.id, "hello");
        assert_eq!(seed.species, "rose");
    }

    #[test]
    fn garden_serializes() {
        let garden = Garden {
            plants: vec![
                Plant {
                    species: "rose".into(),
                    age: 3,
                },
                Plant {
                    species: "violet".into(),
                    age: 5,
                },
            ],
        };
        let text = garden_to_kdl(&garden).unwrap();
        assert!(text.contains("garden"));
        assert!(text.contains("rose"));
        assert!(text.contains("violet"));
        assert!(text.contains("age=3") || text.contains("age=5"));
    }

    #[test]
    fn ticking_advances_age() {
        let mut sizma = Sizma::new();
        let seed = Seed {
            id: "x".into(),
            species: "rose".into(),
        };
        sizma.plant(&seed);
        for _ in 0..10 {
            sizma.tick();
        }
        let garden = sizma.snapshot();
        assert_eq!(garden.plants.len(), 1);
        assert_eq!(garden.plants[0].age, 10);
        assert_eq!(garden.plants[0].species, "rose");
    }
}
