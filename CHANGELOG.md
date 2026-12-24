# Changelog

## 0.5.1 (build 11) - 2026-12-24
- Fixed axe bonuses (`axe_damage`, `axe_knockback`, `axe_sweeping`) applying globally across all weapons; modifiers are now synced only while holding an axe (and legacy permanent modifiers are cleared). Split `Attack damage` and `Axe damage` in `/sk info`.
- Restricted Combat `KillMob` XP and `HealOnKill` hit tracking to hostile mobs only (including 26.4 mobs) with a 30-second TTL and oldest-entry eviction instead of clearing the full hit map.
- Added tool validation for Vein Miner (pickaxe with `is_correct_for_drops`) and Tree Feller (axe), reused loaded player skills in `BlockBreakHandler`, made admin player lookups case-insensitive, listed `/nxskills admin addxp` in OP help, and marked automated GitHub releases as full releases (`prerelease: false`, `make_latest: true`).

## 0.5.1 (build 10) - 2026-12-24
- Made `/nxskills` the primary command (`["nxskills", "sk", "skills", "skill", "skilltree"]`) to follow standard `/pluginname help` command patterns (Pumpkin Market Guideline 4.2.1), keeping all short aliases.
- Updated `/nxskills help` and unknown-command hint to display `/nxskills` commands and list aliases.
- Kept package version at `0.5.1` and tracked this update as `build 10`.

## 0.5.1 (build 9) - 2026-12-23
- Fixed back-to-back food eating skipping XP on every second item (1 and 3 rewarded, 2 dropped) when the next `PlayerItemConsumeEvent` arrived before the previous poll cleared.
- Added follow-up tracking (`apply_consume_event` + `AwardAndRearm`) and tightened polling (`1` tick first check, `2` tick interval, `24` polls / `47` ticks) so spam right-click without item loss still awards `0` XP while consecutive real consumes each award `1`.
- Kept package version at `0.5.1` and tracked this update as `build 9`.

## 0.5.1 (build 8) - 2026-12-23
- Fixed an exploit where spam right-clicking an Enchanted Golden Apple (or other food/drink) without finishing eating granted Survival XP on every `PlayerItemConsumeEvent`.
- Verified real consumption by checking that total matching item count (storage + offhand) actually decreases within 46 ticks, deduplicating repeat events per item, and cancelling pending checks on `PlayerDropItemEvent`, `InventoryClickEvent`, `PlayerRespawnEvent`, or `PlayerLeaveEvent`.
- Kept package version at `0.5.1` and tracked this update as `build 8`.

## 0.5.1 (build 7) - 2026-12-23
- Renamed plugin from `SkillsTree` to **`NXSkills`** (`nxskills.wasm`), part of the **NX** suite by JustSEMI.
- Declared required dependency `dependencies: ["nxcore"]` (`NXCore`).
- Switched permissions to `nxskills:use` and `nxskills:admin`, added `/nxskills` command alias (keeping `/sk`, `/skills`, `/skill`, `/skilltree`).
- Switched primary NBT namespace to `nxskills` with automatic one-time fallback read from legacy `skillstree` saves (plus `LEGACY_V03_KEYS`).
- Kept package version at `0.5.1` and tracked this update as `build 7`.

## 0.5.1 (build 6) - 2026-12-23
- Added trigger chance scaling (`+2.5%` per rank across Mining's `Mining Yield`/`Vein Bonus`, Woodcutting's `Wood Yield`/`Log Bonus`, and Mastery's `Chain Harvest`) capped at **`50%` (50/50)** by default for both Vein Miner and Tree Feller.
- Added `vein_miner_max_chance_percent` and `tree_feller_max_chance_percent` to `[features]` in `config.toml` (`config_version = 3`).
- Updated the bottom toggle buttons (`slots 46-47`) and `/sk info` summary to display current trigger chance and current node unlock names (`Mining Yield / Vein Bonus`, `Wood Yield / Log Bonus`).
- Kept package version at `0.5.1` and tracked this update as `build 6`.

## 0.5.1 (build 5) - 2026-12-23
- Merged every branch onto a single centered `2x5` page (`slots 20-24` and `29-33`), eliminating page arrows and giving exact vertical and horizontal symmetry inside the 9x6 menu.
- Gave all 80 skill nodes unique, stat-descriptive EN and ID names (e.g. `Mine Speed`, `Mining Yield`, `Mining Reach`, `Ore Luck`, `Dig Speed`, `Attack Damage`, `Lifesteal`, `Chop Speed`, `Crop Yield`, `Fish Yield`, `Max Health`, `Move Speed`, `Armor Boost`, `Global XP`, `Chain Harvest`) with zero `I/II` duplicates.
- Kept all existing NBT keys and Mastery unlock thresholds (`tier <= 3` at `mastery_unlock_page1`, `tier >= 4` at `mastery_unlock_page2`).
- Kept package version at `0.5.1` and tracked this update as `build 5`.

## 0.5.1 (build 4) - 2026-12-23
- Arranged each page's 5 skill nodes into a single horizontally centered row (`slots 20, 21, 22, 23, 24`) in left-to-right progression order (`Root -> 3 Mid -> Capstone`) with clean spacing on all sides.
- Kept package version at `0.5.1` and tracked this update as `build 4`.

## 0.5.1 (build 3) - 2026-12-23
- Removed colored stained-glass connector lines inside branch skill tree views so pages stay uncluttered and focus stays on the upgradeable nodes themselves.
- Centered the 5-node tree layout into a symmetrical `1-3-1` diamond (`SLOT_ROOT` moved from `13` to `22`, mid row `29, 31, 33`, capstone `40`), adding clean separation below the branch header icon.
- Kept package version at `0.5.1` and tracked this update as `build 3`.

## 0.5.1 (build 2) - 2026-12-23
- Upgraded the level-up notification into a framed multi-line chat card (old level to new level, gained skill points, triggering branch, remaining points, and `/sk` prompt), screen title/subtitle, milestone bursts every N levels (`levelup_milestone_every`, default `10`), and optional server-wide milestone chat broadcasts.
- Fixed multi-level jumps so the notification reports the exact `old_level -> new_level` range and total gained skill points.
- Expanded `config.toml` (`config_version = 2`) into `[general]`, `[features]`, `[xp_multipliers]`, `[xp_sources]`, and `[notifications]` covering points per level, Mastery unlock thresholds, Vein Miner/Tree Feller limits, per-source base XP (set `0` to disable), Creative toggle, leaderboard toggle, sound presets, particles, title timing, and custom title/subtitle placeholders.
- Added automatic backup (`config.toml.bak`) and one-time upgrade when loading older flat `config.toml` files without losing existing values.
- Kept package version at `0.5.1` and tracked this update as `build 2`.

## 0.5.1 - 2026-12-23
- Declared `fs.read.data` and `fs.write.data` in `PluginMetadata.permissions` so Pumpkin's WASI sandbox grants access to the plugin data folder.
- Guarded `save_leaderboard` with `DATA_DIR_WRITABLE` so a missing or denied data folder logs one warning instead of repeating `os error 44` on every level-up/save.

## 0.5.0 - 2026-12-23
- Trimmed every branch from 14 pages (`700` points) down to 2 pages (`10` nodes x `10` ranks = **`100` points per branch**, `80` nodes / `800` total across all 8 branches) so progress feels realistic.
- Lowered Mastery unlock gates proportionally (`20` total points for page 1, `50` for page 2).
- Switched hotbar progress bar delivery from `player.show_actionbar` to `player.send_system_message(text, true)` (`overlay = true`) and added a one-time startup tick log plus a join hint when `show_bar` is disabled.

## 0.4.5 - 2026-12-23
- Fixed action bar progress display disappearing by lowering refresh period to 20 ticks (1s) and flash skip count to 1 so redraws always happen before the vanilla ~60-tick fade-out.
- Reworked `start_actionbar_task` to iterate `server.get_all_players()` and auto-load online players missing from `BAR_CACHE` instead of silently evicting them.
- Added chat confirmation when toggling the bar from slot `8` in `/sk`.

## 0.4.4 - 2026-12-23
- Added `/sk admin addxp <player> <1-50000> [branch]` so companion plugins like QuestBoard can award branch XP and trigger level-ups cleanly.
- Explicitly allowed console senders on all `/sk admin` commands.

## 0.4.3 - 2026-12-23
- Rearranged the centered branch hub into a gapless 3-5 pyramid (`slots 21, 22, 23` and `29, 30, 31, 32, 33`).

## 0.4.2 - 2026-12-23
- Changed the Mining branch hub icon from `copper_block` to `iron_pickaxe` to match the other tool branches.

## 0.4.1 - 2026-12-23
- Tightened the centered hub layout into two symmetrical 2x2 clusters around the center column (`slots 20, 21, 23, 24` and `29, 30, 32, 33`).

## 0.4.0 - 2026-12-23
- Expanded SkillsTree to **500 nodes** across **8 branches** (`10` ranks per node, **5,000 total skill points**): 7 main branches (14 pages x 5 nodes = 490 nodes) plus a new **Mastery** branch (2 pages x 5 nodes = 10 nodes, unlocks after spending 50 total points).
- Replaced per-node async NBT reads/writes with a single packed string key (`ranks_v2`), cutting per-action NBT host calls down from 500+ to 1 while retaining automatic one-time migration for all 105 keys from `v0.1` to `v0.3`.
- Refactored `skills.rs` to a data-driven `StatKind` registry with `StatTotals` aggregation and safety clamps (`FallDamageMultiplier` reduction capped at 90%, `KnockbackResistance` and `SweepingDamageRatio` capped at 100%, drop odds capped at 100%).
- Updated the centered hub to a symmetric 4x2 grid (`slots 19, 21, 23, 25` and `37, 39, 41, 43`).
- Added `-5 / +5` page jump buttons at slots `51` and `52` and optional page argument `/sk <branch> [page]`.
- Updated default `config.toml` curve (`starting_points = 5`, `max_level = 500`, clamp `1..=5000`, `base_xp_per_level = 35`, `xp_step_per_level = 10`).

## 0.3.1 - 2026-12-23
- Changed `/sk` to open a centered branch hub first (7 branches arranged in slots `19`, `21`, `23`, `25` and `29`, `31`, `33`). Clicking a branch switches in-place to its 3-page skill tree.
- Added an **All Branches** back button at slot `1` inside branch tree views; `/sk <branch>` shortcuts still jump straight into a branch.

## 0.3.0 - 2026-12-23
- Changed default language to English (`lang = "en"`); Indonesian remains available via `lang = "id"` in `config.toml`.
- Switched permission descriptions, startup logs, config I/O error messages, and command argument names (`branch`, `player`, `amount`) to English.
- Expanded every branch from 5 nodes to 15 nodes across 3 paginated tiers (105 nodes total, 10 ranks each, 150 points per branch, 1,050 points overall).
- Kept all 35 original NBT keys intact on Page 1 of each branch for save compatibility.
- Switched percentage bonuses and drop odds to `0.5%` steps per rank using `should_proc_bonus_x10` (0.1% precision) and `multiply_base` / `multiply_total` modifiers; zero-base attributes (`Luck`, `OxygenBonus`, `Armor`, `MiningEfficiency`, etc.) use small `add` increments.
- Added in-place page navigation arrows at slots `48` and `50` plus page indicator `(1/3)` in slot `49`.
- Adjusted default progression curve in `config.toml` (`starting_points = 2`, `max_level = 250`, `base_xp_per_level = 40`, `xp_step_per_level = 15`, clamp up to `1500`).

## 0.2.0 - 2026-12-23
- Added `lang = "id" | "en"` support in `config.toml` covering the GUI, action bar, bonus summaries, and command responses.
- Added English branch aliases (`/sk mining`, `digger`, `combat`, `woodcutting`, `farming`, `fishing`, `survival`) alongside the Indonesian names.
- Added per-player toggles for Vein Miner (`/sk vein`) and Tree Feller (`/sk feller`), saved in player NBT and accessible from slots 46 and 47 in `/sk`.
- Added per-branch reset (`/sk reset <branch|all>`) and configurable `reset_cooldown_secs` in `config.toml`.
- Added per-branch XP percentage multipliers (`xp_mining_percent` through `xp_survival_percent`) in `config.toml`.
- Added package metadata (`authors`, `description`, `license`, `keywords`, `categories`), MIT `LICENSE`, `.gitignore`, and a public `README.md`.

## 0.1.0 - 2026-12-23
- Initial release with 7 branches (35 nodes), 9x6 tabbed Chest GUI with in-place slot updates, persistent action bar progress display, `config.toml`, `leaderboard.tsv`, Vein Miner, Tree Feller, lifesteal on kill, and anti-exploit checks for placed blocks and unripe crops.
- Applied contrast fixes (`TITLE_CHARCOAL` `#35312C`, `BAR_EMPTY` `#6E675E`), distinct connector glass panes per branch, rank-based item icons across all 35 nodes, `PlacedBlockCache::take` queue cleanup, `HarvestHandler` bonus crop rolls, `/sk admin grant` upper bound check (`1..=50`), and `/sk admin reload` action bar refresh.
