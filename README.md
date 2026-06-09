# sizma

> あなたの内にあるものが滲み出て、根づき、育っていく**生ける庭**。

`sizma` 〔トルコ語: 浸透・滲み出る／一番搾り〕 は、ソロ表現活動のコアとして育てる **生ける system × 楽器** プロジェクト。
あなたは園丁、 主体は sizma。 種を蒔き、 環境を整え、 剪定し、 育ち方を見守る。

## 4 つの媒体

3D / 空間・音・ジェネラティブコード・テキスト/言語哲学 — すべて「同じ庭の異なる現れ方」 として共存する。
種は KDL grammar で書かれ、 ECS World で生き、 複数の renderer に projection される。

## アーキテクチャ概要

```
seeds/*.kdl  ─[club-kdl]→  ECS World (bevy_ecs)  ─tick→  garden.kdl
   (種カタログ)                  (生きた庭)              (snapshot)
   user 整備                    daemon 所有             daemon が書く
```

- **core 言語**: Rust + `bevy_ecs` (headless)
- **KDL 中枢**: 種・庭・protocol を 1 grammar で表現
- **時間モデル**: 本物の常駐 daemon。 留守中も実時間で育つ
- **編集の所在**: library × world (genome 派) — 植えた瞬間に種は独立した命を持つ

詳細 → creo-memories Atlas `sizma`。

## Phase 0 — Hello sizma (今ここ)

「庭が生きている」 最初の証明。 KDL → ECS → tick → KDL の最小ループが回ることを示す。

### 動かす

```bash
# daemon 起動 (1 秒 = 1 歳のペースで時間が進む)
cargo run -p sizma-cli -- serve

# 別 terminal で庭を見る
cargo run -p sizma-cli -- look
```

10 秒待ってもう一度 `look` すると、 age が増えているはず。 それが「生きている」 証拠。

```
🌱 庭の住人: 1 体

  [  0] rose         age=12
```

### 構成

| | |
|---|---|
| `seeds/hello.kdl` | 最初の種 (rose 1 体)。 user authoring。 編集しても既存植物は不変 |
| `garden.kdl` | daemon が書き出す snapshot。 復元の真実源。 gitignore |
| `crates/sizma-core` | World + tick + KDL round-trip (lib) |
| `crates/sizma-cli` | `sizma serve` / `sizma look` (bin) |

### 既知の制約 (Phase 1+ で解消)

- 種は 1 種類 (`rose`) のみ。 multi-species は Phase 1。
- 介入 CLI (`sizma plant <species>`) は未実装。 Phase 1。
- protocol / MCP / web UI は無し。 Phase 2/3。
- 拡張 KDL の `lifecycle` / `bracket` (= club-nostos Driver) は無し。 Phase 2+。
- 3D / 音 (`fundsp`) は無し。 Phase 3+。

## 依存 (現状 + 段階導入予定)

| crate | 用途 | 状態 |
|---|---|---|
| [`club-kdl`](https://github.com/chronista-club/club-kdl) | KDL ↔ Rust 派生層 | Phase 0 で採用済 |
| `bevy_ecs` | headless ECS | Phase 0 で採用済 |
| [`club-kdl-compose`](https://github.com/chronista-club/club-kdl) | multi-file KDL `(<)file`/`(<)glob` | Phase 1 で seeds 分割 |
| [`club-unison`](https://github.com/chronista-club/club-unison) v1.1 (Hailing α) | QUIC protocol + AI-native MCP synthesis | Phase 2 で protocol 化 |
| `unison-mcp` | AI が typed tool で sizma を耕す bridge | Phase 2 |
| [`creoui`](https://github.com/chronista-club/creoui) | SolidJS + Kobalte design system | Phase 3 で web UI |
| `fundsp` | Rust DSP (生成音) | Phase 3+ |

## ライセンス

MIT (`LICENSE` 参照)。
