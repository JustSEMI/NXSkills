use std::fs;
use std::path::{Path, PathBuf};

pub const CONFIG_VERSION: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Id,
    En,
}

impl Lang {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Id => "id",
            Self::En => "en",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match strip_quotes(raw).to_ascii_lowercase().as_str() {
            "id" | "indonesian" => Some(Self::Id),
            "en" | "english" => Some(Self::En),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundPreset {
    Levelup,
    Challenge,
    Chime,
    Orb,
    None,
}

impl SoundPreset {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Levelup => "levelup",
            Self::Challenge => "challenge",
            Self::Chime => "chime",
            Self::Orb => "orb",
            Self::None => "none",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match strip_quotes(raw).to_ascii_lowercase().as_str() {
            "levelup" | "level_up" => Some(Self::Levelup),
            "challenge" | "toast" => Some(Self::Challenge),
            "chime" | "amethyst" => Some(Self::Chime),
            "orb" | "xp" => Some(Self::Orb),
            "none" | "off" | "false" => Some(Self::None),
            _ => None,
        }
    }
}

pub fn strip_quotes(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 2
        && ((trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('\'') && trimmed.ends_with('\'')))
    {
        trimmed[1..trimmed.len() - 1].to_string()
    } else {
        trimmed.to_string()
    }
}

fn strip_inline_comment(line: &str) -> &str {
    let mut in_double = false;
    let mut in_single = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if in_double && escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_double => escaped = true,
            '"' if !in_single => in_double = !in_double,
            '\'' if !in_double => in_single = !in_single,
            '#' if !in_double && !in_single => return &line[..idx],
            _ => {}
        }
    }
    line
}

fn unescape_toml_basic(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('"') => out.push('"'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn parse_toml_string(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        unescape_toml_basic(&trimmed[1..trimmed.len() - 1])
    } else if trimmed.len() >= 2 && trimmed.starts_with('\'') && trimmed.ends_with('\'') {
        trimmed[1..trimmed.len() - 1].to_string()
    } else {
        trimmed.to_string()
    }
}

fn atomic_write(path: &Path, tmp_name: &str, content: &str) -> Result<(), String> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let tmp = parent.join(tmp_name);
    fs::write(&tmp, content).map_err(|err| format!("failed to write temp file {tmp_name}: {err}"))?;
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("failed to replace {}: {err}", path.display()));
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct PluginConfig {
    pub config_version: u32,
    pub lang: Lang,
    pub starting_points: u32,
    pub points_per_level: u32,
    pub max_level: u32,
    pub base_xp_per_level: u64,
    pub xp_step_per_level: u64,
    pub reset_cooldown_secs: u64,
    pub mastery_unlock_page1: u32,
    pub mastery_unlock_page2: u32,

    pub vein_miner_enabled: bool,
    pub vein_miner_base_limit: usize,
    pub vein_miner_max_bonus: usize,
    pub vein_miner_max_chance_percent: u32,
    pub tree_feller_enabled: bool,
    pub tree_feller_base_limit: usize,
    pub tree_feller_max_bonus: usize,
    pub tree_feller_max_chance_percent: u32,
    pub anti_exploit_placed_blocks: bool,
    pub disable_in_creative: bool,
    pub leaderboard_enabled: bool,

    pub xp_multiplier_percent: u32,
    pub xp_mining_percent: u32,
    pub xp_digger_percent: u32,
    pub xp_combat_percent: u32,
    pub xp_woodcutting_percent: u32,
    pub xp_farming_percent: u32,
    pub xp_fishing_percent: u32,
    pub xp_survival_percent: u32,

    pub xp_ancient_debris: u64,
    pub xp_rare_ore: u64,
    pub xp_gold_ore: u64,
    pub xp_mid_ore: u64,
    pub xp_common_ore: u64,
    pub xp_stone: u64,
    pub xp_rich_earth: u64,
    pub xp_earth: u64,
    pub xp_log: u64,
    pub xp_leaves: u64,
    pub xp_crop: u64,
    pub xp_fish_caught: u64,
    pub xp_fish_entity: u64,
    pub xp_fish_bite: u64,
    pub xp_consume_food: u64,
    pub xp_vanilla_orb_cap: u64,
    pub xp_mob_kill_base: u64,
    pub xp_mob_kill_per_exp: u64,
    pub xp_mob_kill_cap: u64,

    pub hotbar_bar_default: bool,
    pub hotbar_bar_refresh_ticks: u64,
    pub levelup_chat: bool,
    pub levelup_title: bool,
    pub levelup_overlay: bool,
    pub levelup_broadcast_milestones: bool,
    pub levelup_milestone_every: u32,
    pub levelup_sound: SoundPreset,
    pub levelup_milestone_sound: SoundPreset,
    pub levelup_particles: bool,
    pub levelup_title_fade_in_ticks: i32,
    pub levelup_title_stay_ticks: i32,
    pub levelup_title_fade_out_ticks: i32,
    pub custom_levelup_title: String,
    pub custom_levelup_subtitle: String,
}

impl Default for PluginConfig {
    fn default() -> Self {
        Self {
            config_version: CONFIG_VERSION,
            lang: Lang::En,
            starting_points: 5,
            points_per_level: 1,
            max_level: 200,
            base_xp_per_level: 35,
            xp_step_per_level: 10,
            reset_cooldown_secs: 300,
            mastery_unlock_page1: 20,
            mastery_unlock_page2: 50,

            vein_miner_enabled: true,
            vein_miner_base_limit: 4,
            vein_miner_max_bonus: 12,
            vein_miner_max_chance_percent: 50,
            tree_feller_enabled: true,
            tree_feller_base_limit: 10,
            tree_feller_max_bonus: 24,
            tree_feller_max_chance_percent: 50,
            anti_exploit_placed_blocks: true,
            disable_in_creative: true,
            leaderboard_enabled: true,

            xp_multiplier_percent: 100,
            xp_mining_percent: 100,
            xp_digger_percent: 100,
            xp_combat_percent: 100,
            xp_woodcutting_percent: 100,
            xp_farming_percent: 100,
            xp_fishing_percent: 100,
            xp_survival_percent: 100,

            xp_ancient_debris: 30,
            xp_rare_ore: 16,
            xp_gold_ore: 12,
            xp_mid_ore: 9,
            xp_common_ore: 6,
            xp_stone: 2,
            xp_rich_earth: 4,
            xp_earth: 2,
            xp_log: 5,
            xp_leaves: 1,
            xp_crop: 5,
            xp_fish_caught: 16,
            xp_fish_entity: 10,
            xp_fish_bite: 0,
            xp_consume_food: 4,
            xp_vanilla_orb_cap: 40,
            xp_mob_kill_base: 10,
            xp_mob_kill_per_exp: 2,
            xp_mob_kill_cap: 120,

            hotbar_bar_default: true,
            hotbar_bar_refresh_ticks: 20,
            levelup_chat: true,
            levelup_title: true,
            levelup_overlay: true,
            levelup_broadcast_milestones: true,
            levelup_milestone_every: 10,
            levelup_sound: SoundPreset::Levelup,
            levelup_milestone_sound: SoundPreset::Challenge,
            levelup_particles: true,
            levelup_title_fade_in_ticks: 8,
            levelup_title_stay_ticks: 50,
            levelup_title_fade_out_ticks: 14,
            custom_levelup_title: String::new(),
            custom_levelup_subtitle: String::new(),
        }
    }
}

impl PluginConfig {
    pub fn combined_xp_percent(&self, branch_en_key: &str) -> u32 {
        let branch_pct = match branch_en_key {
            "mining" => self.xp_mining_percent,
            "digger" => self.xp_digger_percent,
            "combat" => self.xp_combat_percent,
            "woodcutting" => self.xp_woodcutting_percent,
            "farming" => self.xp_farming_percent,
            "fishing" => self.xp_fishing_percent,
            "survival" => self.xp_survival_percent,
            _ => 100,
        };
        let combined = u64::from(self.xp_multiplier_percent)
            .saturating_mul(u64::from(branch_pct))
            / 100;
        combined.clamp(1, 10_000) as u32
    }

    pub fn is_milestone_level(&self, old_level: u32, new_level: u32) -> bool {
        if self.levelup_milestone_every == 0 || new_level <= old_level {
            return false;
        }
        let step = self.levelup_milestone_every;
        (new_level / step) > (old_level / step)
    }

    pub fn to_toml(&self) -> String {
        const CONFIG_HEADER: &str = r#"#  _   ___  ______  _    _ _ _
# | \ | \ \/ / ___|| | _(_) | |___
# |  \| |\  /\___ \| |/ / | | / __|
# | |\  |/  \ ___) |   <| | | \__ \
# |_| \_/_/\_\____/|_|\_\_|_|_|___/
#
# Skill trees, passive perks, and XP progression for Pumpkin 0.3.0+ (requires NXCore)
# Author: JustSEMI
# Reload: /sk reload (hotbar_bar_refresh_ticks applies on restart)
"#;
        let esc = |s: &str| {
            s.replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\r', "\\r")
                .replace('\n', "\\n")
                .replace('\t', "\\t")
        };
        format!(
            "{CONFIG_HEADER}\n\
             config_version = {}\n\
             \n\
             [general]\n\
             # Output language: \"en\" or \"id\" (default: \"en\")\n\
             lang = \"{}\"\n\
             # Skill points given to a brand-new player (0-100)\n\
             starting_points = {}\n\
             # Skill points awarded per level gained (1-20)\n\
             points_per_level = {}\n\
             # Highest reachable player level (1-2000)\n\
             max_level = {}\n\
             # XP needed from Level 1 to Level 2 (10-100000)\n\
             base_xp_per_level = {}\n\
             # Extra XP required for each additional level (0-100000)\n\
             xp_step_per_level = {}\n\
             # Seconds players must wait between resets (0 disables cooldown, max 604800)\n\
             reset_cooldown_secs = {}\n\
             # Total spent points required to unlock Mastery page 1 and page 2 (0-700)\n\
             mastery_unlock_page1 = {}\n\
             mastery_unlock_page2 = {}\n\
             \n\
             [features]\n\
             vein_miner_enabled = {}\n\
             vein_miner_base_limit = {}\n\
             vein_miner_max_bonus = {}\n\
             # Max trigger chance for Vein Miner (1-100, default 50 = 50/50)\n\
             vein_miner_max_chance_percent = {}\n\
             tree_feller_enabled = {}\n\
             tree_feller_base_limit = {}\n\
             tree_feller_max_bonus = {}\n\
             # Max trigger chance for Tree Feller (1-100, default 50 = 50/50)\n\
             tree_feller_max_chance_percent = {}\n\
             # Ignore blocks placed by players to prevent place-and-break XP farming\n\
             anti_exploit_placed_blocks = {}\n\
             # Skip skill XP and bonus drops while in Creative mode\n\
             disable_in_creative = {}\n\
             # Save top player stats to leaderboard.tsv\n\
             leaderboard_enabled = {}\n\
             \n\
             [xp_multipliers]\n\
             # Percentage multipliers (10-1000). 100 = 1.0x, 200 = 2.0x, 50 = 0.5x.\n\
             xp_multiplier_percent = {}\n\
             xp_mining_percent = {}\n\
             xp_digger_percent = {}\n\
             xp_combat_percent = {}\n\
             xp_woodcutting_percent = {}\n\
             xp_farming_percent = {}\n\
             xp_fishing_percent = {}\n\
             xp_survival_percent = {}\n\
             \n\
             [xp_sources]\n\
             # Base XP awarded per action before multipliers (0-5000). Set 0 to disable a source.\n\
             xp_ancient_debris = {}\n\
             xp_rare_ore = {} # diamond, emerald ore\n\
             xp_gold_ore = {} # gold, nether gold ore\n\
             xp_mid_ore = {} # lapis, redstone, quartz ore\n\
             xp_common_ore = {} # coal, iron, copper ore\n\
             xp_stone = {} # stone, deepslate, netherrack, end stone, etc.\n\
             xp_rich_earth = {} # clay, gravel, soul sand/soil, mud\n\
             xp_earth = {} # dirt, grass, sand, snow\n\
             xp_log = {}\n\
             xp_leaves = {}\n\
             xp_crop = {} # mature crops and right-click berry harvest\n\
             xp_fish_caught = {}\n\
             xp_fish_entity = {}\n\
             xp_fish_bite = {}\n\
             xp_consume_food = {}\n\
             xp_vanilla_orb_cap = {} # max survival XP per vanilla XP pickup event\n\
             xp_mob_kill_base = {}\n\
             xp_mob_kill_per_exp = {} # extra skill XP per dropped mob XP point\n\
             xp_mob_kill_cap = {} # max combat XP per single mob kill\n\
             \n\
             [notifications]\n\
             # Default hotbar progress bar visibility for new players\n\
             hotbar_bar_default = {}\n\
             # Overlay refresh interval in server ticks (10-100; applied on server restart)\n\
             hotbar_bar_refresh_ticks = {}\n\
             # Level-up channels\n\
             levelup_chat = {}\n\
             levelup_title = {}\n\
             levelup_overlay = {}\n\
             # Broadcast milestone levels (e.g. Lv 10, 20, 30) to all online players\n\
             levelup_broadcast_milestones = {}\n\
             # Every N levels counts as a milestone (0 disables milestones, max 100)\n\
             levelup_milestone_every = {}\n\
             # Sound presets: \"levelup\", \"challenge\", \"chime\", \"orb\", \"none\"\n\
             levelup_sound = \"{}\"\n\
             levelup_milestone_sound = \"{}\"\n\
             levelup_particles = {}\n\
             # Screen title timing in ticks (20 ticks = 1 second)\n\
             levelup_title_fade_in_ticks = {}\n\
             levelup_title_stay_ticks = {}\n\
             levelup_title_fade_out_ticks = {}\n\
             # Optional custom title/subtitle text (empty uses built-in EN/ID message).\n\
             # Placeholders: {{level}}, {{old_level}}, {{gained_points}}, {{points}}, {{branch}}\n\
             custom_levelup_title = \"{}\"\n\
             custom_levelup_subtitle = \"{}\"\n",
            CONFIG_VERSION,
            self.lang.as_str(),
            self.starting_points,
            self.points_per_level,
            self.max_level,
            self.base_xp_per_level,
            self.xp_step_per_level,
            self.reset_cooldown_secs,
            self.mastery_unlock_page1,
            self.mastery_unlock_page2,
            self.vein_miner_enabled,
            self.vein_miner_base_limit,
            self.vein_miner_max_bonus,
            self.vein_miner_max_chance_percent,
            self.tree_feller_enabled,
            self.tree_feller_base_limit,
            self.tree_feller_max_bonus,
            self.tree_feller_max_chance_percent,
            self.anti_exploit_placed_blocks,
            self.disable_in_creative,
            self.leaderboard_enabled,
            self.xp_multiplier_percent,
            self.xp_mining_percent,
            self.xp_digger_percent,
            self.xp_combat_percent,
            self.xp_woodcutting_percent,
            self.xp_farming_percent,
            self.xp_fishing_percent,
            self.xp_survival_percent,
            self.xp_ancient_debris,
            self.xp_rare_ore,
            self.xp_gold_ore,
            self.xp_mid_ore,
            self.xp_common_ore,
            self.xp_stone,
            self.xp_rich_earth,
            self.xp_earth,
            self.xp_log,
            self.xp_leaves,
            self.xp_crop,
            self.xp_fish_caught,
            self.xp_fish_entity,
            self.xp_fish_bite,
            self.xp_consume_food,
            self.xp_vanilla_orb_cap,
            self.xp_mob_kill_base,
            self.xp_mob_kill_per_exp,
            self.xp_mob_kill_cap,
            self.hotbar_bar_default,
            self.hotbar_bar_refresh_ticks,
            self.levelup_chat,
            self.levelup_title,
            self.levelup_overlay,
            self.levelup_broadcast_milestones,
            self.levelup_milestone_every,
            self.levelup_sound.as_str(),
            self.levelup_milestone_sound.as_str(),
            self.levelup_particles,
            self.levelup_title_fade_in_ticks,
            self.levelup_title_stay_ticks,
            self.levelup_title_fade_out_ticks,
            esc(&self.custom_levelup_title),
            esc(&self.custom_levelup_subtitle),
        )
    }

    pub fn parse_into(&mut self, text: &str) {
        self.config_version = 1;
        for raw_line in text.lines() {
            let line = strip_inline_comment(raw_line).trim();
            if line.is_empty() || (line.starts_with('[') && line.ends_with(']')) {
                continue;
            }
            let Some((key, raw_val)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let val = raw_val.trim();
            match key {
                "config_version" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.config_version = v;
                    }
                }
                "lang" => {
                    if let Some(lang) = Lang::parse(val) {
                        self.lang = lang;
                    }
                }
                "starting_points" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.starting_points = v.min(100);
                    }
                }
                "points_per_level" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.points_per_level = v.clamp(1, 20);
                    }
                }
                "max_level" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.max_level = v.clamp(1, 2000);
                    }
                }
                "base_xp_per_level" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.base_xp_per_level = v.clamp(10, 100_000);
                    }
                }
                "xp_step_per_level" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.xp_step_per_level = v.min(100_000);
                    }
                }
                "reset_cooldown_secs" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.reset_cooldown_secs = v.min(604_800);
                    }
                }
                "mastery_unlock_page1" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.mastery_unlock_page1 = v.min(700);
                    }
                }
                "mastery_unlock_page2" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.mastery_unlock_page2 = v.min(700);
                    }
                }
                "vein_miner_enabled" => {
                    if let Ok(v) = val.parse::<bool>() {
                        self.vein_miner_enabled = v;
                    }
                }
                "vein_miner_base_limit" => {
                    if let Ok(v) = val.parse::<usize>() {
                        self.vein_miner_base_limit = v.clamp(1, 32);
                    }
                }
                "vein_miner_max_bonus" => {
                    if let Ok(v) = val.parse::<usize>() {
                        self.vein_miner_max_bonus = v.min(64);
                    }
                }
                "vein_miner_max_chance_percent" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.vein_miner_max_chance_percent = v.clamp(1, 100);
                    }
                }
                "tree_feller_enabled" => {
                    if let Ok(v) = val.parse::<bool>() {
                        self.tree_feller_enabled = v;
                    }
                }
                "tree_feller_base_limit" => {
                    if let Ok(v) = val.parse::<usize>() {
                        self.tree_feller_base_limit = v.clamp(1, 64);
                    }
                }
                "tree_feller_max_bonus" => {
                    if let Ok(v) = val.parse::<usize>() {
                        self.tree_feller_max_bonus = v.min(96);
                    }
                }
                "tree_feller_max_chance_percent" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.tree_feller_max_chance_percent = v.clamp(1, 100);
                    }
                }
                "anti_exploit_placed_blocks" => {
                    if let Ok(v) = val.parse::<bool>() {
                        self.anti_exploit_placed_blocks = v;
                    }
                }
                "disable_in_creative" => {
                    if let Ok(v) = val.parse::<bool>() {
                        self.disable_in_creative = v;
                    }
                }
                "leaderboard_enabled" => {
                    if let Ok(v) = val.parse::<bool>() {
                        self.leaderboard_enabled = v;
                    }
                }
                "xp_multiplier_percent" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.xp_multiplier_percent = v.clamp(10, 1000);
                    }
                }
                "xp_mining_percent" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.xp_mining_percent = v.clamp(10, 1000);
                    }
                }
                "xp_digger_percent" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.xp_digger_percent = v.clamp(10, 1000);
                    }
                }
                "xp_combat_percent" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.xp_combat_percent = v.clamp(10, 1000);
                    }
                }
                "xp_woodcutting_percent" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.xp_woodcutting_percent = v.clamp(10, 1000);
                    }
                }
                "xp_farming_percent" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.xp_farming_percent = v.clamp(10, 1000);
                    }
                }
                "xp_fishing_percent" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.xp_fishing_percent = v.clamp(10, 1000);
                    }
                }
                "xp_survival_percent" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.xp_survival_percent = v.clamp(10, 1000);
                    }
                }
                "xp_ancient_debris" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.xp_ancient_debris = v.min(5000);
                    }
                }
                "xp_rare_ore" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.xp_rare_ore = v.min(5000);
                    }
                }
                "xp_gold_ore" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.xp_gold_ore = v.min(5000);
                    }
                }
                "xp_mid_ore" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.xp_mid_ore = v.min(5000);
                    }
                }
                "xp_common_ore" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.xp_common_ore = v.min(5000);
                    }
                }
                "xp_stone" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.xp_stone = v.min(5000);
                    }
                }
                "xp_rich_earth" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.xp_rich_earth = v.min(5000);
                    }
                }
                "xp_earth" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.xp_earth = v.min(5000);
                    }
                }
                "xp_log" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.xp_log = v.min(5000);
                    }
                }
                "xp_leaves" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.xp_leaves = v.min(5000);
                    }
                }
                "xp_crop" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.xp_crop = v.min(5000);
                    }
                }
                "xp_fish_caught" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.xp_fish_caught = v.min(5000);
                    }
                }
                "xp_fish_entity" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.xp_fish_entity = v.min(5000);
                    }
                }
                "xp_fish_bite" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.xp_fish_bite = v.min(5000);
                    }
                }
                "xp_consume_food" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.xp_consume_food = v.min(5000);
                    }
                }
                "xp_vanilla_orb_cap" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.xp_vanilla_orb_cap = v.min(5000);
                    }
                }
                "xp_mob_kill_base" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.xp_mob_kill_base = v.min(5000);
                    }
                }
                "xp_mob_kill_per_exp" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.xp_mob_kill_per_exp = v.min(1000);
                    }
                }
                "xp_mob_kill_cap" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.xp_mob_kill_cap = v.min(10_000);
                    }
                }
                "hotbar_bar_default" => {
                    if let Ok(v) = val.parse::<bool>() {
                        self.hotbar_bar_default = v;
                    }
                }
                "hotbar_bar_refresh_ticks" => {
                    if let Ok(v) = val.parse::<u64>() {
                        self.hotbar_bar_refresh_ticks = v.clamp(10, 100);
                    }
                }
                "levelup_chat" => {
                    if let Ok(v) = val.parse::<bool>() {
                        self.levelup_chat = v;
                    }
                }
                "levelup_title" => {
                    if let Ok(v) = val.parse::<bool>() {
                        self.levelup_title = v;
                    }
                }
                "levelup_overlay" => {
                    if let Ok(v) = val.parse::<bool>() {
                        self.levelup_overlay = v;
                    }
                }
                "levelup_broadcast_milestones" => {
                    if let Ok(v) = val.parse::<bool>() {
                        self.levelup_broadcast_milestones = v;
                    }
                }
                "levelup_milestone_every" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.levelup_milestone_every = v.min(100);
                    }
                }
                "levelup_sound" => {
                    if let Some(s) = SoundPreset::parse(val) {
                        self.levelup_sound = s;
                    }
                }
                "levelup_milestone_sound" => {
                    if let Some(s) = SoundPreset::parse(val) {
                        self.levelup_milestone_sound = s;
                    }
                }
                "levelup_particles" => {
                    if let Ok(v) = val.parse::<bool>() {
                        self.levelup_particles = v;
                    }
                }
                "levelup_title_fade_in_ticks" => {
                    if let Ok(v) = val.parse::<i32>() {
                        self.levelup_title_fade_in_ticks = v.clamp(0, 40);
                    }
                }
                "levelup_title_stay_ticks" => {
                    if let Ok(v) = val.parse::<i32>() {
                        self.levelup_title_stay_ticks = v.clamp(10, 160);
                    }
                }
                "levelup_title_fade_out_ticks" => {
                    if let Ok(v) = val.parse::<i32>() {
                        self.levelup_title_fade_out_ticks = v.clamp(0, 40);
                    }
                }
                "custom_levelup_title" => {
                    self.custom_levelup_title = parse_toml_string(val);
                }
                "custom_levelup_subtitle" => {
                    self.custom_levelup_subtitle = parse_toml_string(val);
                }
                _ => {}
            }
        }
        if self.mastery_unlock_page2 < self.mastery_unlock_page1 {
            self.mastery_unlock_page2 = self.mastery_unlock_page1;
        }
    }

    #[cfg(test)]
    pub fn xp_for_next_level(&self, level: u32) -> u64 {
        self.base_xp_per_level
            .saturating_add((level.saturating_sub(1) as u64).saturating_mul(self.xp_step_per_level))
    }
}

pub fn config_path(data_dir: &Path) -> PathBuf {
    data_dir.join("config.toml")
}

pub fn leaderboard_path(data_dir: &Path) -> PathBuf {
    data_dir.join("leaderboard.tsv")
}

pub fn placed_blocks_path(data_dir: &Path) -> PathBuf {
    data_dir.join("placed_blocks.tsv")
}

pub fn load_or_create_config(data_dir: &Path) -> Result<PluginConfig, String> {
    if !data_dir.as_os_str().is_empty()
        && !data_dir.exists()
        && let Err(err) = fs::create_dir_all(data_dir)
    {
        return Err(format!("failed to create data folder: {err}"));
    }
    let path = config_path(data_dir);
    let mut cfg = PluginConfig::default();
    if path.exists() {
        let content = fs::read_to_string(&path)
            .map_err(|err| format!("failed to read config.toml: {err}"))?;
        cfg.parse_into(&content);
        if cfg.config_version < CONFIG_VERSION {
            // Back up older flat configs once before writing newly added options.
            let backup = data_dir.join("config.toml.bak");
            fs::write(&backup, &content)
                .map_err(|err| format!("failed to back up config.toml: {err}"))?;
            cfg.config_version = CONFIG_VERSION;
            atomic_write(&path, "config.toml.tmp", &cfg.to_toml())
                .map_err(|err| format!("failed to upgrade config.toml: {err}"))?;
        }
    } else {
        atomic_write(&path, "config.toml.tmp", &cfg.to_toml())
            .map_err(|err| format!("failed to write config.toml: {err}"))?;
    }
    Ok(cfg)
}

#[derive(Debug, Clone)]
pub struct LeaderboardEntry {
    pub uuid: String,
    pub name: String,
    pub level: u32,
    pub xp: u64,
    pub spent: u32,
}

fn sanitize_tsv_field(raw: &str) -> String {
    raw.replace(['\t', '\r', '\n'], "")
}

pub fn load_leaderboard(
    data_dir: &Path,
) -> (std::collections::HashMap<String, LeaderboardEntry>, usize) {
    let mut map = std::collections::HashMap::new();
    let Ok(text) = fs::read_to_string(leaderboard_path(data_dir)) else {
        return (map, 0);
    };
    let mut malformed = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let mut parts = line.split('\t');
        let (Some(uuid), Some(name), Some(level), Some(xp), Some(spent)) = (
            parts.next(),
            parts.next(),
            parts.next().and_then(|s| s.parse::<u32>().ok()),
            parts.next().and_then(|s| s.parse::<u64>().ok()),
            parts.next().and_then(|s| s.parse::<u32>().ok()),
        ) else {
            malformed.push(line);
            continue;
        };
        if uuid.is_empty() || name.is_empty() {
            malformed.push(line);
            continue;
        }
        map.insert(
            uuid.to_string(),
            LeaderboardEntry {
                uuid: uuid.to_string(),
                name: name.to_string(),
                level,
                xp,
                spent,
            },
        );
    }
    let malformed_count = malformed.len();
    if malformed_count > 0 {
        let backup = data_dir.join("leaderboard.tsv.corrupt.bak");
        let _ = fs::write(&backup, format!("{}\n", malformed.join("\n")));
    }
    (map, malformed_count)
}

pub fn save_leaderboard(
    data_dir: &Path,
    entries: &std::collections::HashMap<String, LeaderboardEntry>,
) -> Result<(), String> {
    if !data_dir.as_os_str().is_empty() && !data_dir.exists() {
        fs::create_dir_all(data_dir).map_err(|err| format!("failed to create data folder: {err}"))?;
    }
    let mut rows: Vec<&LeaderboardEntry> = entries.values().collect();
    rows.sort_by(|a, b| b.level.cmp(&a.level).then_with(|| b.xp.cmp(&a.xp)));

    let mut out = String::with_capacity(rows.len() * 64);
    for row in rows {
        let clean_uuid = sanitize_tsv_field(&row.uuid);
        let clean_name = sanitize_tsv_field(&row.name);
        if clean_uuid.is_empty() || clean_name.is_empty() {
            continue;
        }
        out.push_str(&format!(
            "{clean_uuid}\t{clean_name}\t{}\t{}\t{}\n",
            row.level, row.xp, row.spent
        ));
    }

    atomic_write(&leaderboard_path(data_dir), "leaderboard.tsv.tmp", &out)
        .map_err(|err| format!("failed to save leaderboard: {err}"))
}

pub fn load_placed_blocks(data_dir: &Path) -> (Vec<String>, Vec<(u16, i32, i32, i32)>) {
    let mut worlds = Vec::new();
    let mut blocks = Vec::new();
    let Ok(text) = fs::read_to_string(placed_blocks_path(data_dir)) else {
        return (worlds, blocks);
    };
    for line in text.lines() {
        let mut parts = line.split('\t');
        match parts.next() {
            Some("W") => {
                if let (Some(id_s), Some(name)) = (parts.next(), parts.next())
                    && let Ok(id) = id_s.parse::<usize>()
                    && !name.is_empty()
                {
                    if worlds.len() <= id {
                        worlds.resize(id + 1, String::new());
                    }
                    worlds[id] = name.to_string();
                }
            }
            Some("B") => {
                if let (Some(wid), Some(x), Some(y), Some(z)) = (
                    parts.next().and_then(|s| s.parse::<u16>().ok()),
                    parts.next().and_then(|s| s.parse::<i32>().ok()),
                    parts.next().and_then(|s| s.parse::<i32>().ok()),
                    parts.next().and_then(|s| s.parse::<i32>().ok()),
                ) && worlds.get(wid as usize).is_some_and(|w| !w.is_empty())
                {
                    blocks.push((wid, x, y, z));
                }
            }
            _ => {}
        }
    }
    (worlds, blocks)
}

pub fn save_placed_blocks(
    data_dir: &Path,
    worlds: &[String],
    blocks: &[(u16, i32, i32, i32)],
) -> Result<(), String> {
    if !data_dir.as_os_str().is_empty() && !data_dir.exists() {
        fs::create_dir_all(data_dir).map_err(|err| format!("failed to create data folder: {err}"))?;
    }
    let mut out = String::with_capacity(worlds.len() * 32 + blocks.len() * 20);
    for (id, name) in worlds.iter().enumerate() {
        let clean = sanitize_tsv_field(name);
        if !clean.is_empty() {
            out.push_str(&format!("W\t{id}\t{clean}\n"));
        }
    }
    for &(wid, x, y, z) in blocks {
        out.push_str(&format!("B\t{wid}\t{x}\t{y}\t{z}\n"));
    }
    atomic_write(&placed_blocks_path(data_dir), "placed_blocks.tsv.tmp", &out)
        .map_err(|err| format!("failed to save placed blocks: {err}"))
}

pub fn top_entries(
    entries: &std::collections::HashMap<String, LeaderboardEntry>,
    limit: usize,
) -> Vec<LeaderboardEntry> {
    let mut list: Vec<&LeaderboardEntry> = entries.values().collect();
    list.sort_by(|a, b| b.level.cmp(&a.level).then_with(|| b.xp.cmp(&a.xp)));
    list.into_iter().take(limit).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_roundtrip_and_clamps() {
        let mut cfg = PluginConfig::default();
        assert_eq!(cfg.lang, Lang::En);
        assert_eq!(cfg.points_per_level, 1);
        assert_eq!(cfg.reset_cooldown_secs, 300);
        assert_eq!(cfg.xp_fish_bite, 0);
        cfg.parse_into(
            "# old flat config\n\
             lang = \"id\"\n\
             starting_points = 3\n\
             points_per_level = 99\n\
             max_level = 80\n\
             base_xp_per_level = 100\n\
             xp_step_per_level = 50\n\
             xp_multiplier_percent = 150\n\
             xp_mining_percent = 200\n\
             xp_rare_ore = 42 # custom comment\n\
             reset_cooldown_secs = 999999\n\
             mastery_unlock_page1 = 60\n\
             mastery_unlock_page2 = 40\n\
             vein_miner_enabled = false\n\
             levelup_sound = \"challenge\"\n\
             custom_levelup_title = \"Lv \\\"{level}\\\" # kept\\nnext\\\\end\" # trailing\n\
             unknown_key = 999\n",
        );
        assert_eq!(cfg.config_version, 1);
        assert_eq!(cfg.lang, Lang::Id);
        assert_eq!(cfg.starting_points, 3);
        assert_eq!(cfg.points_per_level, 20);
        assert_eq!(cfg.max_level, 80);
        assert_eq!(cfg.xp_for_next_level(2), 150);
        assert_eq!(cfg.xp_multiplier_percent, 150);
        assert_eq!(cfg.combined_xp_percent("mining"), 300);
        assert_eq!(cfg.combined_xp_percent("combat"), 150);
        assert_eq!(cfg.xp_rare_ore, 42);
        assert_eq!(cfg.reset_cooldown_secs, 604_800);
        assert_eq!(cfg.mastery_unlock_page1, 60);
        assert_eq!(cfg.mastery_unlock_page2, 60);
        assert!(!cfg.vein_miner_enabled);
        assert!(cfg.tree_feller_enabled);
        assert_eq!(cfg.levelup_sound, SoundPreset::Challenge);
        assert_eq!(cfg.custom_levelup_title, "Lv \"{level}\" # kept\nnext\\end");
        assert!(cfg.is_milestone_level(9, 10));
        assert!(cfg.is_milestone_level(8, 12));
        assert!(!cfg.is_milestone_level(11, 14));

        let mut reparsed = PluginConfig::default();
        reparsed.parse_into(&cfg.to_toml());
        assert_eq!(reparsed.config_version, CONFIG_VERSION);
        assert_eq!(reparsed.lang, Lang::Id);
        assert_eq!(reparsed.points_per_level, 20);
        assert_eq!(reparsed.xp_mining_percent, 200);
        assert_eq!(reparsed.xp_rare_ore, 42);
        assert_eq!(reparsed.mastery_unlock_page2, 60);
        assert_eq!(reparsed.levelup_sound, SoundPreset::Challenge);
        assert_eq!(reparsed.custom_levelup_title, "Lv \"{level}\" # kept\nnext\\end");
    }

    #[test]
    fn placed_blocks_and_malformed_leaderboard_roundtrip() {
        let dir = std::env::temp_dir().join(format!("nxskills_cfg_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let worlds = vec!["minecraft:overworld".to_string(), "minecraft:the_nether".to_string()];
        let blocks = vec![(0u16, 1, 64, -2), (1u16, 10, 15, 20)];
        save_placed_blocks(&dir, &worlds, &blocks).unwrap();
        let (loaded_w, loaded_b) = load_placed_blocks(&dir);
        assert_eq!(loaded_w, worlds);
        assert_eq!(loaded_b, blocks);

        fs::write(
            leaderboard_path(&dir),
            "badline\nu1\tAlice\t3\t120\t4\nu2\tBob\tnotnum\t1\t1\n",
        )
        .unwrap();
        let (board, malformed) = load_leaderboard(&dir);
        assert_eq!(board.len(), 1);
        assert_eq!(malformed, 2);
        assert!(dir.join("leaderboard.tsv.corrupt.bak").exists());

        let mut dirty = std::collections::HashMap::new();
        dirty.insert(
            "u\t1".to_string(),
            LeaderboardEntry {
                uuid: "u\t1\n".to_string(),
                name: "Al\rice\tX".to_string(),
                level: 2,
                xp: 50,
                spent: 1,
            },
        );
        save_leaderboard(&dir, &dirty).unwrap();
        let saved = fs::read_to_string(leaderboard_path(&dir)).unwrap();
        assert_eq!(saved, "u1\tAliceX\t2\t50\t1\n");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn top_entries_orders_by_level_then_xp() {
        let mut map = std::collections::HashMap::new();
        map.insert(
            "a".to_string(),
            LeaderboardEntry {
                uuid: "a".to_string(),
                name: "Budi".to_string(),
                level: 2,
                xp: 90,
                spent: 1,
            },
        );
        map.insert(
            "b".to_string(),
            LeaderboardEntry {
                uuid: "b".to_string(),
                name: "Ani".to_string(),
                level: 3,
                xp: 170,
                spent: 2,
            },
        );
        map.insert(
            "c".to_string(),
            LeaderboardEntry {
                uuid: "c".to_string(),
                name: "Caca".to_string(),
                level: 2,
                xp: 110,
                spent: 1,
            },
        );
        let top = top_entries(&map, 2);
        assert_eq!(top.len(), 2);
        assert_eq!(top[0].name, "Ani");
        assert_eq!(top[1].name, "Caca");
    }
}
