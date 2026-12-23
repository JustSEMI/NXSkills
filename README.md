# NXSkills

English | [Bahasa Indonesia](README.id.md)

Survival skill tree plugin for Pumpkin `0.3.0+`, by **JustSEMI**. Requires **`NXCore`**.

- Version: `v0.5.1` (build `9`) | License: MIT | Target: `wasm32-wasip3`
- Permissions: `nxskills:use` (allow), `nxskills:admin` (OP level 2)
- Features: 8 branches x 10 nodes (80 total, 1 page per branch, 800 points max), hotbar progress bar, crouch Vein Miner and Tree Feller (50% default max chance), Lifesteal, leaderboard, and anti-exploit checks.

## Commands

Aliases: `/sk`, `/nxskills`, `/skills`, `/skill`, `/skilltree`

- `/sk [branch]`: open the branch hub or jump directly to a branch (EN/ID names)
- `/sk bar`: toggle the hotbar progress bar
- `/sk vein` / `/sk feller`: toggle crouch Vein Miner or Tree Feller
- `/sk top`: view top 10 players
- `/sk info`: show progress and active bonuses
- `/sk reset [branch|all]`: refund points (uses reset cooldown)
- `/sk version` (`/sk ver`) / `/sk help`: show version or help
- `/sk admin grant <player> <1-50>`: add bonus points (OP or console)
- `/sk admin addxp <player> <1-50000> [branch]`: add XP (OP or console)
- `/sk admin reset <player>` / `/sk admin reload`: reset a player or reload config

## Config

Generated at `plugins/data/nxskills/config.toml` (`config_version = 3`). Defaults to `lang = "en"` (set `"id"` for Indonesian). Tune XP multipliers, base XP values, Vein Miner/Tree Feller caps, Creative toggle, and level-up notifications, then run `/sk admin reload`.

## Install

```sh
cargo build --release
```

Copy `nxskills.wasm` and `nxcore.wasm` into `<server>/plugins/`, then restart Pumpkin. Existing `skillstree` player data migrates automatically on read.

## Contributing

Contributions, bug reports, and forks are welcome. Open an issue or pull request if you want to improve or extend this plugin.
