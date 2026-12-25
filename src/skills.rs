use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

#[cfg(test)]
pub const STARTING_POINTS: u32 = 5;
#[cfg(test)]
pub const MAX_LEVEL: u32 = 500;
#[cfg(test)]
pub const GUI_SLOTS: usize = 54;

pub const MAIN_BRANCH_PAGES: u8 = 1;
pub const MASTERY_PAGES: u8 = 1;

pub const SLOT_PROFILE: u32 = 0;
pub const SLOT_BACK_TO_HUB: u32 = 1;
pub const SLOT_HUB_HEADER: u32 = 4;
pub const SLOT_POINTS: u32 = 8;

pub const SLOT_HUB_MINING: u32 = 21;
pub const SLOT_HUB_DIGGER: u32 = 22;
pub const SLOT_HUB_COMBAT: u32 = 23;
pub const SLOT_HUB_WOODCUTTING: u32 = 29;
pub const SLOT_HUB_FARMING: u32 = 30;
pub const SLOT_HUB_FISHING: u32 = 31;
pub const SLOT_HUB_SURVIVAL: u32 = 32;
pub const SLOT_HUB_MASTERY: u32 = 33;

// Two horizontally and vertically centered 5-node rows inside a 9x6 chest.
pub const TREE_NODE_SLOTS: [u32; 10] = [20, 21, 22, 23, 24, 29, 30, 31, 32, 33];

pub const SLOT_RESET: u32 = 45;
pub const SLOT_VEIN_TOGGLE: u32 = 46;
pub const SLOT_FELLER_TOGGLE: u32 = 47;
pub const SLOT_PREV_PAGE: u32 = 48;
pub const SLOT_BRANCH_INFO: u32 = 49;
pub const SLOT_NEXT_PAGE: u32 = 50;
pub const SLOT_JUMP_BACK: u32 = 51;
pub const SLOT_JUMP_NEXT: u32 = 52;
pub const SLOT_CLOSE: u32 = 53;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Branch {
    Mining,
    Digger,
    Combat,
    Woodcutting,
    Farming,
    Fishing,
    Survival,
    Mastery,
}

impl Branch {
    pub const ALL: [Self; 8] = [
        Self::Mining,
        Self::Digger,
        Self::Combat,
        Self::Woodcutting,
        Self::Farming,
        Self::Fishing,
        Self::Survival,
        Self::Mastery,
    ];

    pub const fn page_count(self) -> u8 {
        match self {
            Self::Mastery => MASTERY_PAGES,
            _ => MAIN_BRANCH_PAGES,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Mining => "Tambang",
            Self::Digger => "Penggali",
            Self::Combat => "Tempur",
            Self::Woodcutting => "Penebang",
            Self::Farming => "Tani",
            Self::Fishing => "Pancing",
            Self::Survival => "Bertahan",
            Self::Mastery => "Masteri",
        }
    }

    pub const fn command_name(self) -> &'static str {
        match self {
            Self::Mining => "tambang",
            Self::Digger => "penggali",
            Self::Combat => "tempur",
            Self::Woodcutting => "penebang",
            Self::Farming => "tani",
            Self::Fishing => "pancing",
            Self::Survival => "bertahan",
            Self::Mastery => "masteri",
        }
    }

    pub const fn command_name_en(self) -> &'static str {
        match self {
            Self::Mining => "mining",
            Self::Digger => "digger",
            Self::Combat => "combat",
            Self::Woodcutting => "woodcutting",
            Self::Farming => "farming",
            Self::Fishing => "fishing",
            Self::Survival => "survival",
            Self::Mastery => "mastery",
        }
    }

    pub fn from_command_name(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "tambang" | "mining" => Some(Self::Mining),
            "penggali" | "digger" => Some(Self::Digger),
            "tempur" | "combat" => Some(Self::Combat),
            "penebang" | "woodcutting" => Some(Self::Woodcutting),
            "tani" | "farming" => Some(Self::Farming),
            "pancing" | "fishing" => Some(Self::Fishing),
            "bertahan" | "survival" => Some(Self::Survival),
            "masteri" | "mastery" => Some(Self::Mastery),
            _ => None,
        }
    }

    pub const fn hub_slot(self) -> u32 {
        match self {
            Self::Mining => SLOT_HUB_MINING,
            Self::Digger => SLOT_HUB_DIGGER,
            Self::Combat => SLOT_HUB_COMBAT,
            Self::Woodcutting => SLOT_HUB_WOODCUTTING,
            Self::Farming => SLOT_HUB_FARMING,
            Self::Fishing => SLOT_HUB_FISHING,
            Self::Survival => SLOT_HUB_SURVIVAL,
            Self::Mastery => SLOT_HUB_MASTERY,
        }
    }

    pub const fn from_hub_slot(slot: u32) -> Option<Self> {
        match slot {
            SLOT_HUB_MINING => Some(Self::Mining),
            SLOT_HUB_DIGGER => Some(Self::Digger),
            SLOT_HUB_COMBAT => Some(Self::Combat),
            SLOT_HUB_WOODCUTTING => Some(Self::Woodcutting),
            SLOT_HUB_FARMING => Some(Self::Farming),
            SLOT_HUB_FISHING => Some(Self::Fishing),
            SLOT_HUB_SURVIVAL => Some(Self::Survival),
            SLOT_HUB_MASTERY => Some(Self::Mastery),
            _ => None,
        }
    }

    pub const fn header_icon(self) -> &'static str {
        match self {
            Self::Mining => "iron_pickaxe",
            Self::Digger => "iron_shovel",
            Self::Combat => "iron_sword",
            Self::Woodcutting => "iron_axe",
            Self::Farming => "iron_hoe",
            Self::Fishing => "fishing_rod",
            Self::Survival => "oak_sapling",
            Self::Mastery => "nether_star",
        }
    }

    pub const fn xp_source(self) -> &'static str {
        match self {
            Self::Mining => "XP dari batu, ore, dan ancient debris",
            Self::Digger => "XP dari tanah, pasir, gravel, tanah liat, dan salju",
            Self::Combat => "XP dari mengalahkan mob",
            Self::Woodcutting => "XP dari menebang kayu dan daun",
            Self::Farming => "XP dari memanen tanaman dan ladang",
            Self::Fishing => "XP dari memancing ikan dan tangkapan air",
            Self::Survival => "XP dari makan dan menyerap XP vanilla",
            Self::Mastery => "Terbuka setelah memakai 20 poin di cabang lain",
        }
    }

    pub const fn rgb(self) -> (u8, u8, u8) {
        // Earthy survival tones tuned for WCAG AA contrast on dark tooltips and action bars.
        match self {
            Self::Mining => (0xE3, 0x9A, 0x4B),
            Self::Digger => (0xD1, 0xAE, 0x73),
            Self::Combat => (0xE0, 0x6C, 0x5A),
            Self::Woodcutting => (0xC9, 0x95, 0x62),
            Self::Farming => (0xD8, 0xBE, 0x60),
            Self::Fishing => (0x78, 0xB7, 0xC7),
            Self::Survival => (0x7A, 0xC2, 0x6F),
            Self::Mastery => (0xE6, 0xB9, 0x6A),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatKind {
    BreakSpeedPct,
    MiningEff,
    OxygenBonus,
    UnderwaterMinePct,
    BlockReachPct,
    Luck,
    ExtraOrePct,
    ExtraDigPct,
    TerrainEffPct,
    BuriedNuggetPct,
    AttackDamagePct,
    AttackSpeedPct,
    AttackReachPct,
    KnockbackResPct,
    WoundedDmgPct,
    HealOnKill,
    AxeDamagePct,
    ExtraLogPct,
    ExtraApplePct,
    AttackKnockback,
    SweepingPct,
    ExtraCropPct,
    HarvestFoodPct,
    ExtraFishPct,
    WaterMovePct,
    FishTreasurePct,
    MaxHealthPct,
    WalkSpeedPct,
    StepHeight,
    SneakSpeedPct,
    FallDamageRedPct,
    SafeFallDist,
    Armor,
    BranchXpPct(Branch),
    AllXpPct,
    VeinChainBonus,
    FellerChainBonus,
}

#[derive(Debug, Clone)]
pub struct SkillDef {
    pub idx: usize,
    pub key: String,
    pub name_id: String,
    pub name_en: String,
    pub branch: Branch,
    pub page: u8,
    pub slot: u32,
    pub max_rank: u32,
    pub tier: u8,
    pub requires: Vec<usize>,
    pub min_total_spent: u32,
    pub primary: (StatKind, u32),
    pub secondary: Option<(StatKind, u32)>,
    pub icon_base: &'static str,
    pub icon_mid: &'static str,
    pub icon_max: &'static str,
    pub effect_id: String,
    pub effect_en: String,
}

#[derive(Debug, Default, Clone)]
pub struct StatTotals {
    pub break_speed_x10: u32,
    pub mining_eff_x100: u32,
    pub oxygen_x100: u32,
    pub underwater_mine_x10: u32,
    pub block_reach_x10: u32,
    pub luck_x100: u32,
    pub extra_ore_x10: u32,
    pub extra_dig_x10: u32,
    pub terrain_eff_x10: u32,
    pub buried_nugget_x10: u32,
    pub attack_dmg_x10: u32,
    pub attack_spd_x10: u32,
    pub attack_reach_x10: u32,
    pub kb_res_x10: u32,
    pub wounded_dmg_x10: u32,
    pub heal_on_kill_x10: u32,
    pub axe_dmg_x10: u32,
    pub extra_log_x10: u32,
    pub extra_apple_x10: u32,
    pub attack_kb_x100: u32,
    pub sweeping_x10: u32,
    pub extra_crop_x10: u32,
    pub harvest_food_x10: u32,
    pub extra_fish_x10: u32,
    pub water_move_x10: u32,
    pub fish_treasure_x10: u32,
    pub max_health_x10: u32,
    pub walk_spd_x10: u32,
    pub step_height_x100: u32,
    pub sneak_spd_x10: u32,
    pub fall_dmg_red_x10: u32,
    pub safe_fall_x100: u32,
    pub armor_x100: u32,
    pub all_xp_x10: u32,
    pub branch_xp_x10: [u32; 8],
    pub vein_rank_pts: u32,
    pub feller_rank_pts: u32,
    pub has_vein_unlock: bool,
    pub has_feller_unlock: bool,
}

impl StatTotals {
    fn add_stat(&mut self, kind: StatKind, amount: u32, ranks: u32) {
        let total = amount.saturating_mul(ranks);
        match kind {
            StatKind::BreakSpeedPct => self.break_speed_x10 = self.break_speed_x10.saturating_add(total),
            StatKind::MiningEff => self.mining_eff_x100 = self.mining_eff_x100.saturating_add(total),
            StatKind::OxygenBonus => self.oxygen_x100 = self.oxygen_x100.saturating_add(total),
            StatKind::UnderwaterMinePct => {
                self.underwater_mine_x10 = self.underwater_mine_x10.saturating_add(total)
            }
            StatKind::BlockReachPct => self.block_reach_x10 = self.block_reach_x10.saturating_add(total),
            StatKind::Luck => self.luck_x100 = self.luck_x100.saturating_add(total),
            StatKind::ExtraOrePct => self.extra_ore_x10 = (self.extra_ore_x10.saturating_add(total)).min(1000),
            StatKind::ExtraDigPct => self.extra_dig_x10 = (self.extra_dig_x10.saturating_add(total)).min(1000),
            StatKind::TerrainEffPct => self.terrain_eff_x10 = self.terrain_eff_x10.saturating_add(total),
            StatKind::BuriedNuggetPct => {
                self.buried_nugget_x10 = (self.buried_nugget_x10.saturating_add(total)).min(1000)
            }
            StatKind::AttackDamagePct => self.attack_dmg_x10 = self.attack_dmg_x10.saturating_add(total),
            StatKind::AttackSpeedPct => self.attack_spd_x10 = self.attack_spd_x10.saturating_add(total),
            StatKind::AttackReachPct => self.attack_reach_x10 = self.attack_reach_x10.saturating_add(total),
            StatKind::KnockbackResPct => self.kb_res_x10 = (self.kb_res_x10.saturating_add(total)).min(1000),
            StatKind::WoundedDmgPct => self.wounded_dmg_x10 = self.wounded_dmg_x10.saturating_add(total),
            StatKind::HealOnKill => self.heal_on_kill_x10 = self.heal_on_kill_x10.saturating_add(total),
            StatKind::AxeDamagePct => self.axe_dmg_x10 = self.axe_dmg_x10.saturating_add(total),
            StatKind::ExtraLogPct => self.extra_log_x10 = (self.extra_log_x10.saturating_add(total)).min(1000),
            StatKind::ExtraApplePct => {
                self.extra_apple_x10 = (self.extra_apple_x10.saturating_add(total)).min(1000)
            }
            StatKind::AttackKnockback => self.attack_kb_x100 = self.attack_kb_x100.saturating_add(total),
            StatKind::SweepingPct => self.sweeping_x10 = (self.sweeping_x10.saturating_add(total)).min(1000),
            StatKind::ExtraCropPct => {
                self.extra_crop_x10 = (self.extra_crop_x10.saturating_add(total)).min(1000)
            }
            StatKind::HarvestFoodPct => {
                self.harvest_food_x10 = (self.harvest_food_x10.saturating_add(total)).min(1000)
            }
            StatKind::ExtraFishPct => {
                self.extra_fish_x10 = (self.extra_fish_x10.saturating_add(total)).min(1000)
            }
            StatKind::WaterMovePct => self.water_move_x10 = self.water_move_x10.saturating_add(total),
            StatKind::FishTreasurePct => {
                self.fish_treasure_x10 = (self.fish_treasure_x10.saturating_add(total)).min(1000)
            }
            StatKind::MaxHealthPct => self.max_health_x10 = self.max_health_x10.saturating_add(total),
            StatKind::WalkSpeedPct => self.walk_spd_x10 = self.walk_spd_x10.saturating_add(total),
            StatKind::StepHeight => self.step_height_x100 = self.step_height_x100.saturating_add(total),
            StatKind::SneakSpeedPct => self.sneak_spd_x10 = self.sneak_spd_x10.saturating_add(total),
            StatKind::FallDamageRedPct => {
                self.fall_dmg_red_x10 = (self.fall_dmg_red_x10.saturating_add(total)).min(900)
            }
            StatKind::SafeFallDist => self.safe_fall_x100 = self.safe_fall_x100.saturating_add(total),
            StatKind::Armor => self.armor_x100 = self.armor_x100.saturating_add(total),
            StatKind::BranchXpPct(branch) => {
                let b = branch as usize;
                self.branch_xp_x10[b] = self.branch_xp_x10[b].saturating_add(total);
            }
            StatKind::AllXpPct => self.all_xp_x10 = self.all_xp_x10.saturating_add(total),
            StatKind::VeinChainBonus => {
                if ranks > 0 {
                    self.has_vein_unlock = true;
                    self.vein_rank_pts = self.vein_rank_pts.saturating_add(ranks);
                }
            }
            StatKind::FellerChainBonus => {
                if ranks > 0 {
                    self.has_feller_unlock = true;
                    self.feller_rank_pts = self.feller_rank_pts.saturating_add(ranks);
                }
            }
        }
    }

    #[cfg(test)]
    pub fn vein_miner_limit(&self) -> usize {
        self.vein_miner_limit_with(4, 12)
    }

    pub fn vein_miner_limit_with(&self, base_limit: usize, max_bonus: usize) -> usize {
        if !self.has_vein_unlock {
            return 0;
        }
        base_limit.saturating_add(((self.vein_rank_pts / 5) as usize).min(max_bonus))
    }

    pub fn tree_feller_limit_with(&self, base_limit: usize, max_bonus: usize) -> usize {
        if !self.has_feller_unlock {
            return 0;
        }
        base_limit.saturating_add(((self.feller_rank_pts / 4) as usize).min(max_bonus))
    }

    /// Trigger chance per 1000 (`25` = 2.5% per rank), capped at `max_chance_pct` (default 50%).
    pub fn vein_miner_chance_x10(&self, max_chance_pct: u32) -> u32 {
        if !self.has_vein_unlock {
            return 0;
        }
        self.vein_rank_pts
            .saturating_mul(25)
            .min(max_chance_pct.saturating_mul(10).min(1000))
    }

    /// Trigger chance per 1000 (`25` = 2.5% per rank), capped at `max_chance_pct` (default 50%).
    pub fn tree_feller_chance_x10(&self, max_chance_pct: u32) -> u32 {
        if !self.has_feller_unlock {
            return 0;
        }
        self.feller_rank_pts
            .saturating_mul(25)
            .min(max_chance_pct.saturating_mul(10).min(1000))
    }

    pub fn branch_xp_bonus_x10(&self, branch: Branch) -> u32 {
        self.branch_xp_x10[branch as usize].saturating_add(self.all_xp_x10)
    }

    pub fn heal_on_kill_hp(&self) -> f32 {
        self.heal_on_kill_x10 as f32 / 10.0
    }

    pub fn wounded_bonus_damage_pct(&self) -> f32 {
        self.wounded_dmg_x10 as f32 / 1000.0
    }
}

struct Registry {
    skills: Vec<SkillDef>,
    by_key: HashMap<String, usize>,
    branch_ranges: [(usize, usize); 8],
}

fn format_effect_part(
    kind: StatKind,
    val: u32,
    en: bool,
    vein_max_pct: u32,
    feller_max_pct: u32,
) -> String {
    let pct = format_pct_x10(val);
    let f2 = format!("{:.2}", val as f32 / 100.0);
    let f1 = format!("{:.1}", val as f32 / 10.0);
    match (kind, en) {
        (StatKind::BreakSpeedPct, false) => format!("+{pct} kecepatan gali"),
        (StatKind::BreakSpeedPct, true) => format!("+{pct} break speed"),
        (StatKind::MiningEff, false) => format!("+{f2} efisiensi alat"),
        (StatKind::MiningEff, true) => format!("+{f2} tool efficiency"),
        (StatKind::OxygenBonus, false) => format!("+{f2} oksigen"),
        (StatKind::OxygenBonus, true) => format!("+{f2} oxygen"),
        (StatKind::UnderwaterMinePct, false) => format!("+{pct} gali bawah air"),
        (StatKind::UnderwaterMinePct, true) => format!("+{pct} underwater mining"),
        (StatKind::BlockReachPct, false) => format!("+{pct} jangkauan blok"),
        (StatKind::BlockReachPct, true) => format!("+{pct} block reach"),
        (StatKind::Luck, _) => format!("+{f2} Luck"),
        (StatKind::ExtraOrePct, false) => format!("+{pct} drop ore"),
        (StatKind::ExtraOrePct, true) => format!("+{pct} bonus ore drop"),
        (StatKind::ExtraDigPct, false) => format!("+{pct} drop gali"),
        (StatKind::ExtraDigPct, true) => format!("+{pct} bonus dig drop"),
        (StatKind::TerrainEffPct, false) => format!("+{pct} efisiensi medan"),
        (StatKind::TerrainEffPct, true) => format!("+{pct} terrain efficiency"),
        (StatKind::BuriedNuggetPct, false) => format!("+{pct} nugget"),
        (StatKind::BuriedNuggetPct, true) => format!("+{pct} nugget chance"),
        (StatKind::AttackDamagePct, false) => format!("+{pct} damage"),
        (StatKind::AttackDamagePct, true) => format!("+{pct} attack damage"),
        (StatKind::AttackSpeedPct, false) => format!("+{pct} kecepatan serang"),
        (StatKind::AttackSpeedPct, true) => format!("+{pct} attack speed"),
        (StatKind::AttackReachPct, false) => format!("+{pct} jangkauan serang"),
        (StatKind::AttackReachPct, true) => format!("+{pct} attack reach"),
        (StatKind::KnockbackResPct, false) => format!("+{pct} tahan knockback"),
        (StatKind::KnockbackResPct, true) => format!("+{pct} knockback res."),
        (StatKind::WoundedDmgPct, false) => format!("+{pct} dmg mob terluka"),
        (StatKind::WoundedDmgPct, true) => format!("+{pct} wounded mob dmg"),
        (StatKind::HealOnKill, false) => format!("+{f1} HP saat kill"),
        (StatKind::HealOnKill, true) => format!("+{f1} HP on kill"),
        (StatKind::AxeDamagePct, false) => format!("+{pct} damage kapak"),
        (StatKind::AxeDamagePct, true) => format!("+{pct} axe damage"),
        (StatKind::ExtraLogPct, false) => format!("+{pct} log ekstra"),
        (StatKind::ExtraLogPct, true) => format!("+{pct} bonus log"),
        (StatKind::ExtraApplePct, false) => format!("+{pct} apel dari daun"),
        (StatKind::ExtraApplePct, true) => format!("+{pct} leaf apple"),
        (StatKind::AttackKnockback, false) => format!("+{f2} knockback"),
        (StatKind::AttackKnockback, true) => format!("+{f2} knockback"),
        (StatKind::SweepingPct, false) => format!("+{pct} sapuan"),
        (StatKind::SweepingPct, true) => format!("+{pct} sweeping dmg"),
        (StatKind::ExtraCropPct, false) => format!("+{pct} panen ekstra"),
        (StatKind::ExtraCropPct, true) => format!("+{pct} bonus crop"),
        (StatKind::HarvestFoodPct, false) => format!("+{pct} +1 kenyang"),
        (StatKind::HarvestFoodPct, true) => format!("+{pct} hunger chance"),
        (StatKind::ExtraFishPct, false) => format!("+{pct} ikan ekstra"),
        (StatKind::ExtraFishPct, true) => format!("+{pct} bonus fish"),
        (StatKind::WaterMovePct, false) => format!("+{pct} gerak di air"),
        (StatKind::WaterMovePct, true) => format!("+{pct} water movement"),
        (StatKind::FishTreasurePct, false) => format!("+{pct} harta laut"),
        (StatKind::FishTreasurePct, true) => format!("+{pct} sea treasure"),
        (StatKind::MaxHealthPct, false) => format!("+{pct} maks nyawa"),
        (StatKind::MaxHealthPct, true) => format!("+{pct} max health"),
        (StatKind::WalkSpeedPct, false) => format!("+{pct} kecepatan jalan"),
        (StatKind::WalkSpeedPct, true) => format!("+{pct} walk speed"),
        (StatKind::StepHeight, false) => format!("+{f2} tinggi langkah"),
        (StatKind::StepHeight, true) => format!("+{f2} step height"),
        (StatKind::SneakSpeedPct, false) => format!("+{pct} kecepatan jongkok"),
        (StatKind::SneakSpeedPct, true) => format!("+{pct} sneak speed"),
        (StatKind::FallDamageRedPct, false) => format!("-{pct} damage jatuh"),
        (StatKind::FallDamageRedPct, true) => format!("-{pct} fall damage"),
        (StatKind::SafeFallDist, false) => format!("+{f2} jarak aman jatuh"),
        (StatKind::SafeFallDist, true) => format!("+{f2} safe fall"),
        (StatKind::Armor, _) => format!("+{f2} Armor"),
        (StatKind::BranchXpPct(b), false) => format!("+{pct} XP {}", b.label()),
        (StatKind::BranchXpPct(b), true) => format!("+{pct} {} XP", branch_en_name(b)),
        (StatKind::AllXpPct, false) => format!("+{pct} semua XP"),
        (StatKind::AllXpPct, true) => format!("+{pct} all XP"),
        (StatKind::VeinChainBonus, false) => {
            format!("+2.5% peluang Vein Miner (maks {vein_max_pct}%)")
        }
        (StatKind::VeinChainBonus, true) => {
            format!("+2.5% Vein Miner chance (max {vein_max_pct}%)")
        }
        (StatKind::FellerChainBonus, false) => {
            format!("+2.5% peluang Tebang Tuntas (maks {feller_max_pct}%)")
        }
        (StatKind::FellerChainBonus, true) => {
            format!("+2.5% Tree Feller chance (max {feller_max_pct}%)")
        }
    }
}

fn format_effect_pair_with(
    primary: (StatKind, u32),
    secondary: Option<(StatKind, u32)>,
    vein_max_pct: u32,
    feller_max_pct: u32,
) -> (String, String) {
    let mut id = format_effect_part(primary.0, primary.1, false, vein_max_pct, feller_max_pct);
    let mut en = format_effect_part(primary.0, primary.1, true, vein_max_pct, feller_max_pct);
    if let Some((sk, sv)) = secondary {
        id.push_str(", ");
        id.push_str(&format_effect_part(sk, sv, false, vein_max_pct, feller_max_pct));
        en.push_str(", ");
        en.push_str(&format_effect_part(sk, sv, true, vein_max_pct, feller_max_pct));
    }
    id.push_str(" / tingkat");
    en.push_str(" / rank");
    (id, en)
}

fn format_effect_pair(
    primary: (StatKind, u32),
    secondary: Option<(StatKind, u32)>,
) -> (String, String) {
    format_effect_pair_with(primary, secondary, 50, 50)
}

pub fn has_chain_stat(def: &SkillDef) -> bool {
    matches!(def.primary.0, StatKind::VeinChainBonus | StatKind::FellerChainBonus)
        || matches!(
            def.secondary.map(|s| s.0),
            Some(StatKind::VeinChainBonus | StatKind::FellerChainBonus)
        )
}

pub fn format_skill_effect_with(
    def: &SkillDef,
    en: bool,
    vein_max_pct: u32,
    feller_max_pct: u32,
) -> String {
    let (id_str, en_str) =
        format_effect_pair_with(def.primary, def.secondary, vein_max_pct, feller_max_pct);
    if en { en_str } else { id_str }
}

fn branch_en_name(branch: Branch) -> &'static str {
    match branch {
        Branch::Mining => "Mining",
        Branch::Digger => "Digger",
        Branch::Combat => "Combat",
        Branch::Woodcutting => "Woodcutting",
        Branch::Farming => "Farming",
        Branch::Fishing => "Fishing",
        Branch::Survival => "Survival",
        Branch::Mastery => "Mastery",
    }
}

struct BranchTemplate {
    branch: Branch,
    keys: [&'static str; 10],
    names_id: [&'static str; 10],
    names_en: [&'static str; 10],
    stats: [((StatKind, u32), Option<(StatKind, u32)>); 10],
    icons: [(&'static str, &'static str, &'static str); 5],
}

fn branch_templates() -> [BranchTemplate; 7] {
    use Branch::*;
    use StatKind::*;
    [
        BranchTemplate {
            branch: Mining,
            keys: [
                "tangan_gali", "mata_batu", "napas_dalam", "langkah_terowongan", "urat_emas",
                "gali_dalam", "pencari_vein", "paru_baja", "jangkau_gua", "jalur_besi",
            ],
            names_id: [
                "Cepat Gali", "Hasil Ore", "Napas Dalam", "Jangkau Blok", "Hoki Tambang",
                "Laju Gali", "Bonus Vein", "Gali Air", "Efisiensi Beliung", "Ahli Tambang",
            ],
            names_en: [
                "Mine Speed", "Mining Yield", "Deep Breath", "Mining Reach", "Ore Luck",
                "Tunnel Pace", "Vein Bonus", "Aqua Mining", "Pick Efficiency", "Prospector",
            ],
            stats: [
                ((BreakSpeedPct, 5), None),
                ((ExtraOrePct, 5), Some((VeinChainBonus, 1))),
                ((UnderwaterMinePct, 5), Some((OxygenBonus, 2))),
                ((BlockReachPct, 5), Some((MiningEff, 2))),
                ((BranchXpPct(Mining), 5), Some((Luck, 3))),
                ((BreakSpeedPct, 5), None),
                ((ExtraOrePct, 5), Some((VeinChainBonus, 1))),
                ((UnderwaterMinePct, 5), Some((OxygenBonus, 2))),
                ((BlockReachPct, 5), Some((MiningEff, 2))),
                ((BranchXpPct(Mining), 5), Some((Luck, 3))),
            ],
            icons: [
                ("wooden_pickaxe", "iron_pickaxe", "diamond_pickaxe"),
                ("raw_copper", "raw_iron", "raw_gold"),
                ("prismarine_shard", "prismarine_crystals", "sea_lantern"),
                ("torch", "lantern", "soul_lantern"),
                ("gold_nugget", "gold_ingot", "ancient_debris"),
            ],
        },
        BranchTemplate {
            branch: Digger,
            keys: [
                "sekop_ringan", "jari_liat", "langkah_pasir", "gali_cepat", "harta_terpendam",
                "sekop_seimbang", "ayak_kerikil", "jejak_rawa", "kikisan_halus", "pundi_tanah",
            ],
            names_id: [
                "Cepat Sekop", "Hasil Galian", "Langkah Pasir", "Efisiensi Sekop", "Nugget Terpendam",
                "Tempo Gali", "Ayak Kerikil", "Langkah Lumpur", "Keruk Halus", "Hoki Tanah",
            ],
            names_en: [
                "Dig Speed", "Dig Yield", "Sand Stride", "Shovel Efficiency", "Relic Find",
                "Excavation Flow", "Gravel Sifter", "Mud Footing", "Clean Scoop", "Soil Fortune",
            ],
            stats: [
                ((BreakSpeedPct, 5), Some((BranchXpPct(Digger), 5))),
                ((ExtraDigPct, 5), None),
                ((TerrainEffPct, 5), None),
                ((MiningEff, 3), None),
                ((BuriedNuggetPct, 5), Some((Luck, 3))),
                ((BreakSpeedPct, 5), Some((BranchXpPct(Digger), 5))),
                ((ExtraDigPct, 5), None),
                ((TerrainEffPct, 5), None),
                ((MiningEff, 3), None),
                ((BuriedNuggetPct, 5), Some((Luck, 3))),
            ],
            icons: [
                ("wooden_shovel", "iron_shovel", "diamond_shovel"),
                ("clay_ball", "brick", "terracotta"),
                ("sand", "sandstone", "mud_bricks"),
                ("gravel", "flint", "iron_shovel"),
                ("gold_nugget", "raw_gold", "gold_block"),
            ],
        },
        BranchTemplate {
            branch: Combat,
            keys: [
                "genggam_kuat", "ayunan_ringan", "jangkau_bilah", "kuda_kuda", "tebasan_balik",
                "ujung_tajam", "tempo_cepat", "tebas_jauh", "pijak_kokoh", "haus_laga",
            ],
            names_id: [
                "Daya Serang", "Cepat Ayun", "Jangkau Serang", "Tahan Dorong", "Serap Darah",
                "Tajam Bilah", "Tempo Tebas", "Tebas Jauh", "Pijak Kokoh", "Pemburu Laga",
            ],
            names_en: [
                "Attack Damage", "Attack Speed", "Attack Reach", "Knockback Guard", "Lifesteal",
                "Blade Power", "Strike Tempo", "Long Strike", "Iron Stance", "Executioner",
            ],
            stats: [
                ((AttackDamagePct, 5), None),
                ((AttackSpeedPct, 5), None),
                ((AttackReachPct, 5), None),
                ((KnockbackResPct, 5), None),
                ((WoundedDmgPct, 5), Some((HealOnKill, 1))),
                ((AttackDamagePct, 5), None),
                ((AttackSpeedPct, 5), None),
                ((AttackReachPct, 5), None),
                ((KnockbackResPct, 5), None),
                ((WoundedDmgPct, 5), Some((HealOnKill, 1))),
            ],
            icons: [
                ("wooden_sword", "iron_sword", "diamond_sword"),
                ("stone_sword", "iron_sword", "mace"),
                ("arrow", "spectral_arrow", "trident"),
                ("leather_chestplate", "iron_chestplate", "shield"),
                ("iron_ingot", "netherite_scrap", "netherite_sword"),
            ],
        },
        BranchTemplate {
            branch: Woodcutting,
            keys: [
                "kapak_tajam", "tebang_rapi", "getah_manis", "dorong_kuat", "hutan_rimbun",
                "bilah_berat", "potong_ranting", "buah_rimba", "hentak_kayu", "jejak_hutan",
            ],
            names_id: [
                "Cepat Tebang", "Hasil Kayu", "Drop Apel", "Tebas Sapu", "Bonus Tebang",
                "Daya Kapak", "Bonus Log", "Buah Rimba", "Hentak Kapak", "Ahli Hutan",
            ],
            names_en: [
                "Chop Speed", "Wood Yield", "Apple Drop", "Cleave Strike", "Timber XP",
                "Axe Power", "Log Bonus", "Orchard Luck", "Heavy Knockback", "Forester",
            ],
            stats: [
                ((AxeDamagePct, 5), Some((BreakSpeedPct, 5))),
                ((ExtraLogPct, 5), Some((FellerChainBonus, 1))),
                ((ExtraApplePct, 5), None),
                ((AttackKnockback, 1), Some((SweepingPct, 5))),
                ((BranchXpPct(Woodcutting), 5), Some((SweepingPct, 5))),
                ((AxeDamagePct, 5), Some((BreakSpeedPct, 5))),
                ((ExtraLogPct, 5), Some((FellerChainBonus, 1))),
                ((ExtraApplePct, 5), None),
                ((AttackKnockback, 1), Some((SweepingPct, 5))),
                ((BranchXpPct(Woodcutting), 5), Some((SweepingPct, 5))),
            ],
            icons: [
                ("wooden_axe", "iron_axe", "diamond_axe"),
                ("oak_log", "spruce_log", "cherry_log"),
                ("apple", "apple", "golden_apple"),
                ("stone_axe", "iron_axe", "golden_axe"),
                ("oak_sapling", "dark_oak_sapling", "mangrove_propagule"),
            ],
        },
        BranchTemplate {
            branch: Farming,
            keys: [
                "tangan_subur", "panen_ganda", "ransum_hangat", "lahan_luas", "berkah_musim",
                "benih_pilihan", "sabit_cepat", "bekal_ladang", "pematang_lebar", "hujan_subur",
            ],
            names_id: [
                "Hasil Panen", "Panen Ganda", "Ransum Ladang", "Jangkau Panen", "Hoki Tani",
                "Benih Unggul", "Sabit Cepat", "Bekal Tani", "Pematang Lebar", "Berkah Panen",
            ],
            names_en: [
                "Crop Yield", "Harvest Bonus", "Field Ration", "Harvest Reach", "Farm Luck",
                "Seed Bounty", "Reaper Gain", "Warm Meal", "Wide Row", "Green Harvest",
            ],
            stats: [
                ((ExtraCropPct, 5), None),
                ((ExtraCropPct, 5), Some((BranchXpPct(Farming), 5))),
                ((HarvestFoodPct, 5), None),
                ((BlockReachPct, 5), None),
                ((BranchXpPct(Farming), 5), Some((Luck, 3))),
                ((ExtraCropPct, 5), None),
                ((ExtraCropPct, 5), Some((BranchXpPct(Farming), 5))),
                ((HarvestFoodPct, 5), None),
                ((BlockReachPct, 5), None),
                ((BranchXpPct(Farming), 5), Some((Luck, 3))),
            ],
            icons: [
                ("wooden_hoe", "iron_hoe", "diamond_hoe"),
                ("wheat_seeds", "wheat", "hay_block"),
                ("potato", "baked_potato", "golden_carrot"),
                ("stone_hoe", "golden_hoe", "diamond_hoe"),
                ("wheat", "pumpkin", "melon"),
            ],
        },
        BranchTemplate {
            branch: Fishing,
            keys: [
                "tali_tenang", "jaring_bonus", "napas_sungai", "kail_berkilau", "nelayan_tua",
                "senar_halus", "tebar_jala", "arus_tenang", "kilau_laut", "pelaut_lama",
            ],
            names_id: [
                "Hoki Pancing", "Hasil Ikan", "Cepat Renang", "Peluang Harta", "Berkah Laut",
                "Senar Halus", "Jala Bonus", "Laju Arus", "Harta Laut", "Paru Laut",
            ],
            names_en: [
                "Angler Luck", "Fish Yield", "Swim Speed", "Treasure Odds", "Sea Blessing",
                "Line Mastery", "Net Bonus", "Current Glide", "Sunken Loot", "Deep Lung",
            ],
            stats: [
                ((Luck, 2), Some((BranchXpPct(Fishing), 5))),
                ((ExtraFishPct, 5), None),
                ((WaterMovePct, 5), None),
                ((FishTreasurePct, 5), None),
                ((Luck, 3), Some((OxygenBonus, 2))),
                ((Luck, 2), Some((BranchXpPct(Fishing), 5))),
                ((ExtraFishPct, 5), None),
                ((WaterMovePct, 5), None),
                ((FishTreasurePct, 5), None),
                ((Luck, 3), Some((OxygenBonus, 2))),
            ],
            icons: [
                ("string", "fishing_rod", "fishing_rod"),
                ("cod", "salmon", "tropical_fish"),
                ("kelp", "pufferfish", "prismarine_shard"),
                ("iron_nugget", "nautilus_shell", "emerald"),
                ("nautilus_shell", "heart_of_the_sea", "conduit"),
            ],
        },
        BranchTemplate {
            branch: Survival,
            keys: [
                "napas_panjang", "kaki_ringan", "langkah_gesit", "bulu_jatuh", "kulit_tebal",
                "jantung_kuat", "lari_kencang", "merunduk_cepat", "pendaratan_lunak", "perisai_kulit",
            ],
            names_id: [
                "Maks Nyawa", "Cepat Jalan", "Langkah Gesit", "Tahan Jatuh", "Kulit Tebal",
                "Vitalitas", "Lari Cepat", "Tinggi Langkah", "Jatuh Aman", "Perisai Kulit",
            ],
            names_en: [
                "Max Health", "Move Speed", "Sneak Agility", "Fall Resist", "Armor Boost",
                "Vitality", "Swift Sprint", "Step Height", "Soft Landing", "Tough Hide",
            ],
            stats: [
                ((MaxHealthPct, 5), None),
                ((WalkSpeedPct, 5), None),
                ((SneakSpeedPct, 5), Some((StepHeight, 1))),
                ((FallDamageRedPct, 5), Some((SafeFallDist, 4))),
                ((Armor, 3), Some((BranchXpPct(Survival), 5))),
                ((MaxHealthPct, 5), None),
                ((WalkSpeedPct, 5), None),
                ((SneakSpeedPct, 5), Some((StepHeight, 1))),
                ((FallDamageRedPct, 5), Some((SafeFallDist, 4))),
                ((Armor, 3), Some((BranchXpPct(Survival), 5))),
            ],
            icons: [
                ("bread", "cooked_beef", "golden_apple"),
                ("leather_boots", "iron_boots", "diamond_boots"),
                ("rabbit_hide", "rabbit_foot", "sugar"),
                ("feather", "phantom_membrane", "wind_charge"),
                ("leather", "turtle_scute", "turtle_helmet"),
            ],
        },
    ]
}

fn push_node(
    skills: &mut Vec<SkillDef>,
    by_key: &mut HashMap<String, usize>,
    key: String,
    name_id: String,
    name_en: String,
    branch: Branch,
    page: u8,
    slot: u32,
    tier: u8,
    requires: Vec<usize>,
    min_total_spent: u32,
    primary: (StatKind, u32),
    secondary: Option<(StatKind, u32)>,
    icons: (&'static str, &'static str, &'static str),
) -> usize {
    let idx = skills.len();
    let (effect_id, effect_en) = format_effect_pair(primary, secondary);
    by_key.insert(key.clone(), idx);
    skills.push(SkillDef {
        idx,
        key,
        name_id,
        name_en,
        branch,
        page,
        slot,
        max_rank: 10,
        tier,
        requires,
        min_total_spent,
        primary,
        secondary,
        icon_base: icons.0,
        icon_mid: icons.1,
        icon_max: icons.2,
        effect_id,
        effect_en,
    });
    idx
}

fn build_registry() -> Registry {
    let mut skills = Vec::with_capacity(80);
    let mut by_key = HashMap::with_capacity(80);
    let mut branch_ranges = [(0usize, 0usize); 8];

    for tmpl in branch_templates() {
        let start = skills.len();
        let mut nodes = [0usize; 10];
        for i in 0..10 {
            let tier = match i {
                0 => 1,
                1..=3 => 2,
                4 => 3,
                5 => 4,
                6..=8 => 5,
                _ => 6,
            };
            let reqs = match i {
                0 => vec![],
                1..=3 => vec![nodes[0]],
                4 => vec![nodes[1], nodes[2], nodes[3]],
                5 => vec![nodes[4]],
                6..=8 => vec![nodes[5]],
                _ => vec![nodes[6], nodes[7], nodes[8]],
            };
            nodes[i] = push_node(
                &mut skills,
                &mut by_key,
                tmpl.keys[i].to_string(),
                tmpl.names_id[i].to_string(),
                tmpl.names_en[i].to_string(),
                tmpl.branch,
                0,
                TREE_NODE_SLOTS[i],
                tier,
                reqs,
                0,
                tmpl.stats[i].0,
                tmpl.stats[i].1,
                tmpl.icons[i % 5],
            );
        }
        branch_ranges[tmpl.branch as usize] = (start, skills.len());
    }

    // Branch 8: Mastery (single 2x5 page; top row unlocks at mastery_p1, bottom row at mastery_p2).
    use Branch::Mastery;
    use StatKind::*;
    let m_start = skills.len();

    let m0 = push_node(
        &mut skills, &mut by_key, "mastery_p1_n0".into(), "Bonus Semua XP".into(), "Global XP".into(),
        Mastery, 0, TREE_NODE_SLOTS[0], 1, vec![], 20, (AllXpPct, 5), None, ("book", "enchanted_book", "nether_star"),
    );
    let m1 = push_node(
        &mut skills, &mut by_key, "mastery_p1_n1".into(), "Cepat Universal".into(), "Omni Speed".into(),
        Mastery, 0, TREE_NODE_SLOTS[1], 2, vec![m0], 20, (BreakSpeedPct, 5), None, ("iron_pickaxe", "diamond_pickaxe", "netherite_pickaxe"),
    );
    let m2 = push_node(
        &mut skills, &mut by_key, "mastery_p1_n2".into(), "Jiwa Tempur".into(), "War Spirit".into(),
        Mastery, 0, TREE_NODE_SLOTS[2], 2, vec![m0], 20, (AttackDamagePct, 5), None, ("iron_sword", "diamond_sword", "netherite_sword"),
    );
    let m3 = push_node(
        &mut skills, &mut by_key, "mastery_p1_n3".into(), "Raga Kuat".into(), "Core Health".into(),
        Mastery, 0, TREE_NODE_SLOTS[3], 2, vec![m0], 20, (MaxHealthPct, 5), None, ("golden_carrot", "golden_apple", "enchanted_golden_apple"),
    );
    let m4 = push_node(
        &mut skills, &mut by_key, "mastery_p1_n4".into(), "Hoki Armor".into(), "Fortune Guard".into(),
        Mastery, 0, TREE_NODE_SLOTS[4], 3, vec![m1, m2, m3], 20, (Luck, 4), Some((Armor, 4)), ("emerald", "diamond", "beacon"),
    );

    let m5 = push_node(
        &mut skills, &mut by_key, "mastery_p2_n0".into(), "Arus XP".into(), "XP Surge".into(),
        Mastery, 0, TREE_NODE_SLOTS[5], 4, vec![m4], 50, (AllXpPct, 5), None, ("enchanted_book", "beacon", "nether_star"),
    );
    let m6 = push_node(
        &mut skills, &mut by_key, "mastery_p2_n1".into(), "Panen Rantai".into(), "Chain Harvest".into(),
        Mastery, 0, TREE_NODE_SLOTS[6], 5, vec![m5], 50, (VeinChainBonus, 1), Some((FellerChainBonus, 1)), ("diamond_pickaxe", "netherite_pickaxe", "netherite_axe"),
    );
    let m7 = push_node(
        &mut skills, &mut by_key, "mastery_p2_n2".into(), "Darah Pemburu".into(), "Hunter Blood".into(),
        Mastery, 0, TREE_NODE_SLOTS[7], 5, vec![m5], 50, (HealOnKill, 1), None, ("ghast_tear", "glistering_melon_slice", "totem_of_undying"),
    );
    let m8 = push_node(
        &mut skills, &mut by_key, "mastery_p2_n3".into(), "Langkah Jauh".into(), "Fleet Reach".into(),
        Mastery, 0, TREE_NODE_SLOTS[8], 5, vec![m5], 50, (WalkSpeedPct, 5), Some((BlockReachPct, 5)), ("diamond_boots", "netherite_boots", "elytra"),
    );
    push_node(
        &mut skills, &mut by_key, "mastery_p2_n4".into(), "Puncak Hoki".into(), "Mastery Luck".into(),
        Mastery, 0, TREE_NODE_SLOTS[9], 6, vec![m6, m7, m8], 50, (AllXpPct, 5), Some((Luck, 5)), ("diamond_block", "netherite_block", "nether_star"),
    );

    branch_ranges[Mastery as usize] = (m_start, skills.len());

    Registry {
        skills,
        by_key,
        branch_ranges,
    }
}

static REGISTRY: LazyLock<Registry> = LazyLock::new(build_registry);

pub fn all_skills() -> &'static [SkillDef] {
    &REGISTRY.skills
}

pub fn skill_def(idx: usize) -> &'static SkillDef {
    REGISTRY.skills.get(idx).unwrap_or(&REGISTRY.skills[0])
}

pub fn skill_idx_by_key(key: &str) -> Option<usize> {
    REGISTRY.by_key.get(key).copied()
}

pub fn branch_skills(branch: Branch) -> &'static [SkillDef] {
    let (start, end) = REGISTRY.branch_ranges[branch as usize];
    &REGISTRY.skills[start..end]
}

pub fn branch_page_skills(branch: Branch, page: u8) -> impl Iterator<Item = &'static SkillDef> {
    branch_skills(branch).iter().filter(move |def| def.page == page)
}

pub fn skill_by_branch_page_slot(branch: Branch, page: u8, slot: u32) -> Option<&'static SkillDef> {
    branch_page_skills(branch, page).find(|def| def.slot == slot)
}

pub fn skill_icon_for_rank(def: &SkillDef, rank: u32) -> &'static str {
    if rank >= def.max_rank {
        def.icon_max
    } else if rank >= 4 {
        def.icon_mid
    } else {
        def.icon_base
    }
}

/// Keys from v0.1..v0.3 for one-time NBT migration when `ranks_v2` is absent.
pub const LEGACY_V03_KEYS: &[&str] = &[
    "tangan_gali", "mata_batu", "napas_dalam", "langkah_terowongan", "urat_emas",
    "gali_dalam", "pencari_vein", "paru_baja", "jangkau_gua", "jalur_besi",
    "otot_penambang", "inti_vein", "selam_gelap", "sentuhan_batu", "mahkota_tambang",
    "sekop_ringan", "jari_liat", "langkah_pasir", "gali_cepat", "harta_terpendam",
    "sekop_seimbang", "ayak_kerikil", "jejak_rawa", "kikisan_halus", "pundi_tanah",
    "tangan_bumi", "kilau_pasir", "lari_lumpur", "gali_lapis", "raja_penggali",
    "genggam_kuat", "ayunan_ringan", "jangkau_bilah", "kuda_kuda", "tebasan_balik",
    "ujung_tajam", "tempo_cepat", "tebas_jauh", "pijak_kokoh", "haus_laga",
    "hantaman_keras", "badai_bilah", "tusuk_panjang", "tembok_hidup", "mahkota_tempur",
    "kapak_tajam", "tebang_rapi", "getah_manis", "dorong_kuat", "hutan_rimbun",
    "bilah_berat", "potong_ranting", "buah_rimba", "hentak_kayu", "jejak_hutan",
    "lengan_kayu", "rimbun_tua", "panen_apel", "sapuan_besar", "penguasa_rimba",
    "tangan_subur", "panen_ganda", "ransum_hangat", "lahan_luas", "berkah_musim",
    "benih_pilihan", "sabit_cepat", "bekal_ladang", "pematang_lebar", "hujan_subur",
    "akar_kuat", "lumbung_penuh", "dapur_tani", "tangan_panjang", "berkah_bumi",
    "tali_tenang", "jaring_bonus", "napas_sungai", "kail_berkilau", "nelayan_tua",
    "senar_halus", "tebar_jala", "arus_tenang", "kilau_laut", "pelaut_lama",
    "sabar_samudra", "tangkapan_raya", "laju_ombak", "harta_karang", "mahkota_laut",
    "napas_panjang", "kaki_ringan", "langkah_gesit", "bulu_jatuh", "kulit_tebal",
    "jantung_kuat", "lari_kencang", "merunduk_cepat", "pendaratan_lunak", "perisai_kulit",
    "vitalitas_tua", "langkah_angin", "bayangan_gesit", "sayap_bulu", "tubuh_besi",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeState {
    Locked,
    Available,
    Invested,
    Maxed,
}

pub const XP_FRAC_SCALE: u32 = 100_000;

#[derive(Debug, Clone)]
pub struct PlayerSkills {
    pub xp: u64,
    pub xp_frac: u32,
    pub bonus_points: u32,
    pub show_bar: bool,
    pub vein_enabled: bool,
    pub feller_enabled: bool,
    pub last_reset_epoch: u64,
    pub ranks: BTreeMap<usize, u32>,
}

impl Default for PlayerSkills {
    fn default() -> Self {
        Self {
            xp: 0,
            xp_frac: 0,
            bonus_points: 0,
            show_bar: true,
            vein_enabled: true,
            feller_enabled: true,
            last_reset_epoch: 0,
            ranks: BTreeMap::new(),
        }
    }
}

impl PlayerSkills {
    pub fn rank(&self, idx: usize) -> u32 {
        let Some(def) = all_skills().get(idx) else {
            return 0;
        };
        self.ranks.get(&idx).copied().unwrap_or(0).min(def.max_rank)
    }

    pub fn set_rank(&mut self, idx: usize, rank: u32) {
        let Some(def) = all_skills().get(idx) else {
            return;
        };
        let clamped = rank.min(def.max_rank);
        if clamped == 0 {
            self.ranks.remove(&idx);
        } else {
            self.ranks.insert(idx, clamped);
        }
    }

    pub fn pack_ranks(&self) -> String {
        let mut out = String::new();
        for (&idx, &rank) in &self.ranks {
            if rank == 0 {
                continue;
            }
            if let Some(def) = all_skills().get(idx) {
                if !out.is_empty() {
                    out.push(',');
                }
                out.push_str(&def.key);
                out.push(':');
                out.push_str(&rank.min(def.max_rank).to_string());
            }
        }
        out
    }

    pub fn unpack_ranks(&mut self, raw: &str) {
        self.ranks.clear();
        for entry in raw.split(',') {
            let trimmed = entry.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Some((key, rank_str)) = trimmed.split_once(':') else {
                continue;
            };
            if let (Some(idx), Ok(rank)) = (skill_idx_by_key(key.trim()), rank_str.trim().parse::<u32>())
                && rank > 0
            {
                self.set_rank(idx, rank);
            }
        }
    }

    pub fn compute_totals(&self) -> StatTotals {
        let mut totals = StatTotals::default();
        for (&idx, &rank) in &self.ranks {
            if rank == 0 {
                continue;
            }
            if let Some(def) = all_skills().get(idx) {
                let r = rank.min(def.max_rank);
                totals.add_stat(def.primary.0, def.primary.1, r);
                if let Some((sk, sv)) = def.secondary {
                    totals.add_stat(sk, sv, r);
                }
            }
        }
        totals
    }

    pub fn level_with(&self, max_level: u32, base_xp: u64, step_xp: u64) -> u32 {
        level_from_xp_cfg(self.xp, max_level, base_xp, step_xp).0
    }

    pub fn xp_progress_with(&self, max_level: u32, base_xp: u64, step_xp: u64) -> (u32, u64, u64) {
        level_from_xp_cfg(self.xp, max_level, base_xp, step_xp)
    }

    pub fn xp_ratio_with(&self, max_level: u32, base_xp: u64, step_xp: u64) -> f32 {
        let (lvl, cur, needed) = self.xp_progress_with(max_level, base_xp, step_xp);
        if lvl >= max_level || needed == 0 {
            return 1.0;
        }
        (cur as f32 / needed as f32).clamp(0.0, 1.0)
    }

    pub fn xp_percent_with(&self, max_level: u32, base_xp: u64, step_xp: u64) -> u32 {
        (self.xp_ratio_with(max_level, base_xp, step_xp) * 100.0).round() as u32
    }

    pub fn total_points_with_ppl(
        &self,
        starting_points: u32,
        points_per_level: u32,
        max_level: u32,
        base_xp: u64,
        step_xp: u64,
    ) -> u32 {
        starting_points
            .saturating_add(
                self.level_with(max_level, base_xp, step_xp)
                    .saturating_sub(1)
                    .saturating_mul(points_per_level),
            )
            .saturating_add(self.bonus_points)
    }

    pub fn available_points_with_ppl(
        &self,
        starting_points: u32,
        points_per_level: u32,
        max_level: u32,
        base_xp: u64,
        step_xp: u64,
    ) -> u32 {
        self.total_points_with_ppl(starting_points, points_per_level, max_level, base_xp, step_xp)
            .saturating_sub(self.spent_points())
    }

    pub fn spent_points(&self) -> u32 {
        self.ranks.values().copied().sum()
    }

    pub fn non_mastery_spent_points(&self) -> u32 {
        self.spent_points()
            .saturating_sub(self.branch_points(Branch::Mastery).0)
    }

    pub fn max_possible_points(&self) -> u32 {
        all_skills().iter().map(|def| def.max_rank).sum()
    }

    pub fn branch_points(&self, branch: Branch) -> (u32, u32) {
        let mut spent = 0u32;
        let mut max = 0u32;
        for def in branch_skills(branch) {
            spent = spent.saturating_add(self.rank(def.idx));
            max = max.saturating_add(def.max_rank);
        }
        (spent, max)
    }

    pub fn branch_unlocked_count(&self, branch: Branch) -> (usize, usize) {
        let slice = branch_skills(branch);
        let unlocked = slice.iter().filter(|def| self.rank(def.idx) >= 1).count();
        (unlocked, slice.len())
    }

    pub fn total_unlocked_count(&self) -> (usize, usize) {
        let unlocked = self.ranks.values().filter(|&&r| r >= 1).count();
        (unlocked, all_skills().len())
    }

    pub fn effective_min_total_spent(
        def: &SkillDef,
        mastery_p1: u32,
        mastery_p2: u32,
    ) -> u32 {
        if def.branch == Branch::Mastery {
            if def.tier <= 3 {
                mastery_p1
            } else {
                mastery_p2
            }
        } else {
            def.min_total_spent
        }
    }

    pub fn is_unlocked_with(&self, idx: usize, mastery_p1: u32, mastery_p2: u32) -> bool {
        let Some(def) = all_skills().get(idx) else {
            return false;
        };
        let min_spent = Self::effective_min_total_spent(def, mastery_p1, mastery_p2);
        let qualifying = if def.branch == Branch::Mastery {
            self.non_mastery_spent_points()
        } else {
            self.spent_points()
        };
        if min_spent > 0 && qualifying < min_spent {
            return false;
        }
        if def.requires.is_empty() {
            return true;
        }
        def.requires.iter().any(|req| self.rank(*req) >= 1)
    }

    #[cfg(test)]
    pub fn is_unlocked(&self, idx: usize) -> bool {
        self.is_unlocked_with(idx, 20, 50)
    }

    pub fn node_state_with(&self, idx: usize, mastery_p1: u32, mastery_p2: u32) -> NodeState {
        let Some(def) = all_skills().get(idx) else {
            return NodeState::Locked;
        };
        let rank = self.rank(idx);
        if rank >= def.max_rank {
            NodeState::Maxed
        } else if !self.is_unlocked_with(idx, mastery_p1, mastery_p2) {
            NodeState::Locked
        } else if rank > 0 {
            NodeState::Invested
        } else {
            NodeState::Available
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn try_upgrade_with_cfg(
        &mut self,
        idx: usize,
        starting_points: u32,
        points_per_level: u32,
        max_level: u32,
        base_xp: u64,
        step_xp: u64,
        mastery_p1: u32,
        mastery_p2: u32,
    ) -> Result<u32, UpgradeError> {
        let def = skill_def(idx);
        let current = self.rank(idx);
        if current >= def.max_rank {
            return Err(UpgradeError::MaxRank);
        }
        if !self.is_unlocked_with(idx, mastery_p1, mastery_p2) {
            let min_spent = Self::effective_min_total_spent(def, mastery_p1, mastery_p2);
            let qualifying = if def.branch == Branch::Mastery {
                self.non_mastery_spent_points()
            } else {
                self.spent_points()
            };
            if min_spent > 0 && qualifying < min_spent {
                return Err(UpgradeError::MinTotalSpent(min_spent));
            }
            return Err(UpgradeError::Locked(idx));
        }
        if self.available_points_with_ppl(
            starting_points,
            points_per_level,
            max_level,
            base_xp,
            step_xp,
        ) == 0
        {
            return Err(UpgradeError::NoPoints);
        }
        let next = current + 1;
        self.set_rank(idx, next);
        Ok(next)
    }

    #[cfg(test)]
    pub fn try_upgrade_with(
        &mut self,
        idx: usize,
        starting_points: u32,
        max_level: u32,
        base_xp: u64,
        step_xp: u64,
    ) -> Result<u32, UpgradeError> {
        self.try_upgrade_with_cfg(idx, starting_points, 1, max_level, base_xp, step_xp, 20, 50)
    }

    #[cfg(test)]
    pub fn scaled_xp_with(&self, branch: Branch, base_xp: u64, global_mult_pct: u32) -> u64 {
        if base_xp == 0 {
            return 0;
        }
        let bonus_x10 = u128::from(self.compute_totals().branch_xp_bonus_x10(branch));
        let num = u128::from(base_xp)
            .saturating_mul(1000 + bonus_x10)
            .saturating_mul(u128::from(global_mult_pct));
        (num / u128::from(XP_FRAC_SCALE)).min(u128::from(u64::MAX)) as u64
    }

    pub fn scaled_xp_accum(&mut self, branch: Branch, base_xp: u64, global_mult_pct: u32) -> u64 {
        if base_xp == 0 {
            return 0;
        }
        let bonus_x10 = u128::from(self.compute_totals().branch_xp_bonus_x10(branch));
        let scale = u128::from(XP_FRAC_SCALE);
        let num = u128::from(base_xp)
            .saturating_mul(1000 + bonus_x10)
            .saturating_mul(u128::from(global_mult_pct))
            .saturating_add(u128::from(self.xp_frac.min(XP_FRAC_SCALE - 1)));
        self.xp_frac = (num % scale) as u32;
        (num / scale).min(u128::from(u64::MAX)) as u64
    }

    pub fn add_xp_with(
        &mut self,
        amount: u64,
        max_level: u32,
        base_xp: u64,
        step_xp: u64,
    ) -> Option<u32> {
        let old_level = self.level_with(max_level, base_xp, step_xp);
        self.xp = self.xp.saturating_add(amount);
        let new_level = self.level_with(max_level, base_xp, step_xp);
        (new_level > old_level).then_some(new_level)
    }

    pub fn reset_ranks(&mut self) -> u32 {
        let refunded = self.spent_points();
        self.ranks.clear();
        refunded
    }

    pub fn reset_branch_with_mastery(
        &mut self,
        branch: Branch,
        mastery_p1: u32,
        mastery_p2: u32,
    ) -> (u32, u32) {
        let mut branch_refunded = 0u32;
        for def in branch_skills(branch) {
            if let Some(rank) = self.ranks.remove(&def.idx) {
                branch_refunded = branch_refunded.saturating_add(rank);
            }
        }
        let mut mastery_refunded = 0u32;
        if branch != Branch::Mastery {
            let nm = self.non_mastery_spent_points();
            if nm < mastery_p1 {
                for def in branch_skills(Branch::Mastery) {
                    if let Some(rank) = self.ranks.remove(&def.idx) {
                        mastery_refunded = mastery_refunded.saturating_add(rank);
                    }
                }
            } else if nm < mastery_p2 {
                for def in branch_skills(Branch::Mastery) {
                    if def.tier > 3
                        && let Some(rank) = self.ranks.remove(&def.idx)
                    {
                        mastery_refunded = mastery_refunded.saturating_add(rank);
                    }
                }
            }
        }
        (branch_refunded, mastery_refunded)
    }

    #[cfg(test)]
    pub fn reset_branch(&mut self, branch: Branch) -> u32 {
        let (b, m) = self.reset_branch_with_mastery(branch, 20, 50);
        b.saturating_add(m)
    }
}

pub fn format_pct_x10(x10: u32) -> String {
    if x10 % 10 == 0 {
        format!("{}%", x10 / 10)
    } else {
        format!("{}.{}%", x10 / 10, x10 % 10)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpgradeError {
    MaxRank,
    MinTotalSpent(u32),
    Locked(usize),
    NoPoints,
}

pub const fn xp_for_next_level_cfg(level: u32, base_xp: u64, step_xp: u64) -> u64 {
    base_xp.saturating_add((level.saturating_sub(1) as u64).saturating_mul(step_xp))
}

fn cumulative_xp_for_steps(n: u128, base_xp: u128, step_xp: u128) -> u128 {
    let base_term = n.saturating_mul(base_xp);
    let tri = n.saturating_mul(n.saturating_sub(1)) / 2;
    base_term.saturating_add(tri.saturating_mul(step_xp))
}

pub fn level_from_xp_cfg(total_xp: u64, max_level: u32, base_xp: u64, step_xp: u64) -> (u32, u64, u64) {
    let max_lv = max_level.max(1);
    let max_n = (max_lv - 1) as u128;
    if max_n == 0 {
        let cap = xp_for_next_level_cfg(1, base_xp, step_xp);
        return (1, total_xp.min(cap), cap);
    }
    let b = u128::from(base_xp);
    let s = u128::from(step_xp);
    let xp = u128::from(total_xp);
    let max_cost = cumulative_xp_for_steps(max_n, b, s);
    if xp >= max_cost {
        let cap = xp_for_next_level_cfg(max_lv, base_xp, step_xp);
        let rem = (xp - max_cost).min(u128::from(cap)) as u64;
        return (max_lv, rem, cap);
    }
    let mut n = if s == 0 {
        if b == 0 { max_n } else { (xp / b).min(max_n) }
    } else {
        let bf = base_xp as f64;
        let sf = step_xp as f64;
        let term = 2.0 * bf - sf;
        let disc = (term * term + 8.0 * sf * (total_xp as f64)).max(0.0);
        let est = ((-term + disc.sqrt()) / (2.0 * sf)).max(0.0);
        if est.is_finite() {
            (est as u128).min(max_n)
        } else {
            max_n
        }
    };
    while n < max_n && cumulative_xp_for_steps(n + 1, b, s) <= xp {
        n += 1;
    }
    while n > 0 && cumulative_xp_for_steps(n, b, s) > xp {
        n -= 1;
    }
    let level = 1 + n as u32;
    let remaining = (xp - cumulative_xp_for_steps(n, b, s)) as u64;
    let needed = xp_for_next_level_cfg(level, base_xp, step_xp);
    (level, remaining, needed)
}

pub const fn reset_cooldown_remaining(
    last_reset_epoch: u64,
    now_epoch: u64,
    cooldown_secs: u64,
) -> u64 {
    if cooldown_secs == 0 || last_reset_epoch == 0 {
        return 0;
    }
    let elapsed = now_epoch.saturating_sub(last_reset_epoch);
    cooldown_secs.saturating_sub(elapsed)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockDropKind {
    Ore,
    Stone,
    SoftEarth,
    Log,
    Leaves,
    Crop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XpSource {
    AncientDebris,
    RareOre,
    GoldOre,
    MidOre,
    CommonOre,
    Stone,
    RichEarth,
    Earth,
    Log,
    Leaves,
    Crop,
}

pub fn classify_block(block_key: &str) -> Option<(Branch, XpSource, BlockDropKind)> {
    let name = block_key.strip_prefix("minecraft:").unwrap_or(block_key);
    match name {
        "ancient_debris" => Some((Branch::Mining, XpSource::AncientDebris, BlockDropKind::Ore)),
        "diamond_ore" | "deepslate_diamond_ore" | "emerald_ore" | "deepslate_emerald_ore" => {
            Some((Branch::Mining, XpSource::RareOre, BlockDropKind::Ore))
        }
        "gold_ore" | "deepslate_gold_ore" | "nether_gold_ore" => {
            Some((Branch::Mining, XpSource::GoldOre, BlockDropKind::Ore))
        }
        "lapis_ore" | "deepslate_lapis_ore" | "redstone_ore" | "deepslate_redstone_ore"
        | "nether_quartz_ore" => Some((Branch::Mining, XpSource::MidOre, BlockDropKind::Ore)),
        "coal_ore" | "deepslate_coal_ore" | "iron_ore" | "deepslate_iron_ore" | "copper_ore"
        | "deepslate_copper_ore" => Some((Branch::Mining, XpSource::CommonOre, BlockDropKind::Ore)),
        "stone" | "deepslate" | "granite" | "diorite" | "andesite" | "tuff" | "calcite"
        | "netherrack" | "blackstone" | "basalt" | "end_stone" => {
            Some((Branch::Mining, XpSource::Stone, BlockDropKind::Stone))
        }
        "clay" | "gravel" | "soul_sand" | "soul_soil" | "mud" | "packed_mud" => {
            Some((Branch::Digger, XpSource::RichEarth, BlockDropKind::SoftEarth))
        }
        "dirt" | "grass_block" | "coarse_dirt" | "rooted_dirt" | "podzol" | "mycelium"
        | "sand" | "red_sand" | "snow" | "snow_block" | "powder_snow" => {
            Some((Branch::Digger, XpSource::Earth, BlockDropKind::SoftEarth))
        }
        n if n.ends_with("_log") || n.ends_with("_wood") || n.ends_with("_stem")
            || n.ends_with("_hyphae") =>
        {
            Some((Branch::Woodcutting, XpSource::Log, BlockDropKind::Log))
        }
        n if n.ends_with("_leaves") => {
            Some((Branch::Woodcutting, XpSource::Leaves, BlockDropKind::Leaves))
        }
        "wheat" | "carrots" | "potatoes" | "beetroots" | "nether_wart" | "sweet_berry_bush"
        | "melon" | "pumpkin" | "sugar_cane" | "cocoa" | "bamboo" | "cactus" | "kelp" => {
            Some((Branch::Farming, XpSource::Crop, BlockDropKind::Crop))
        }
        _ => None,
    }
}

#[cfg(test)]
pub fn block_xp(block_key: &str) -> Option<(Branch, u64, BlockDropKind)> {
    let (branch, source, kind) = classify_block(block_key)?;
    let xp = match source {
        XpSource::AncientDebris => 30,
        XpSource::RareOre => 16,
        XpSource::GoldOre => 12,
        XpSource::MidOre => 9,
        XpSource::CommonOre => 6,
        XpSource::Stone => 2,
        XpSource::RichEarth => 4,
        XpSource::Earth => 2,
        XpSource::Log => 5,
        XpSource::Leaves => 1,
        XpSource::Crop => 5,
    };
    Some((branch, xp, kind))
}

pub fn bonus_ore_drop(block_key: &str) -> Option<&'static str> {
    let name = block_key.strip_prefix("minecraft:").unwrap_or(block_key);
    match name {
        "coal_ore" | "deepslate_coal_ore" => Some("coal"),
        "copper_ore" | "deepslate_copper_ore" => Some("raw_copper"),
        "iron_ore" | "deepslate_iron_ore" => Some("raw_iron"),
        "gold_ore" | "deepslate_gold_ore" => Some("raw_gold"),
        "nether_gold_ore" => Some("gold_nugget"),
        "lapis_ore" | "deepslate_lapis_ore" => Some("lapis_lazuli"),
        "redstone_ore" | "deepslate_redstone_ore" => Some("redstone"),
        "nether_quartz_ore" => Some("quartz"),
        "diamond_ore" | "deepslate_diamond_ore" => Some("diamond"),
        "emerald_ore" | "deepslate_emerald_ore" => Some("emerald"),
        _ => None,
    }
}

pub fn bonus_dig_drop(block_key: &str) -> Option<&'static str> {
    let name = block_key.strip_prefix("minecraft:").unwrap_or(block_key);
    match name {
        "clay" => Some("clay_ball"),
        "gravel" => Some("flint"),
        "sand" => Some("sand"),
        "red_sand" => Some("red_sand"),
        "snow" | "snow_block" => Some("snowball"),
        "mud" => Some("clay_ball"),
        "soul_sand" | "soul_soil" => Some("bone_meal"),
        _ => None,
    }
}

fn required_crop_age(block_key: &str) -> Option<u32> {
    let name = block_key.strip_prefix("minecraft:").unwrap_or(block_key);
    match name {
        "wheat" | "carrots" | "potatoes" => Some(7),
        "beetroots" | "nether_wart" | "sweet_berry_bush" => Some(3),
        "cocoa" => Some(2),
        _ => None,
    }
}

pub fn is_crop_mature(block_key: &str, properties: &[(String, String)]) -> bool {
    let Some(required) = required_crop_age(block_key) else {
        return true;
    };
    let Some((_, value)) = properties.iter().find(|(k, _)| k == "age") else {
        // Fail closed when age metadata is missing so immature crops cannot grant XP.
        return false;
    };
    value.parse::<u32>().is_ok_and(|age| age >= required)
}

pub fn bonus_crop_drop(block_key: &str) -> Option<&'static str> {
    let name = block_key.strip_prefix("minecraft:").unwrap_or(block_key);
    match name {
        "wheat" => Some("wheat"),
        "carrots" => Some("carrot"),
        "potatoes" => Some("potato"),
        "beetroots" => Some("beetroot"),
        "nether_wart" => Some("nether_wart"),
        "sweet_berry_bush" => Some("sweet_berries"),
        "melon" => Some("melon_slice"),
        "pumpkin" => Some("pumpkin"),
        "sugar_cane" => Some("sugar_cane"),
        "cocoa" => Some("cocoa_beans"),
        "bamboo" => Some("bamboo"),
        "cactus" => Some("cactus"),
        "kelp" => Some("kelp"),
        _ => None,
    }
}

/// Evaluates drop odds with 0.1% precision (`chance_x10 = 5` means `0.5%`).
pub fn should_proc_bonus_x10(seed_a: i32, seed_b: i32, seed_c: i32, xp: u64, chance_x10: u32) -> bool {
    if chance_x10 == 0 {
        return false;
    }
    if chance_x10 >= 1000 {
        return true;
    }
    let mut x = (seed_a as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (seed_b as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ (seed_c as u64).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ xp.wrapping_mul(0x517C_C1B7_2722_0A95);
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    (x % 1000) < u64::from(chance_x10)
}

pub fn pick_from<'a>(items: &[&'a str], seed_a: i32, seed_b: i32, xp: u64) -> Option<&'a str> {
    if items.is_empty() {
        return None;
    }
    let idx = (seed_a.unsigned_abs() as u64)
        .wrapping_mul(31)
        .wrapping_add(seed_b.unsigned_abs() as u64 * 17)
        .wrapping_add(xp) as usize
        % items.len();
    Some(items[idx])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn registry_has_80_unique_nodes_and_unique_names() {
        let mut keys = BTreeSet::new();
        let mut names_en = BTreeSet::new();
        let mut names_id = BTreeSet::new();
        let mut positions = BTreeSet::new();
        let skills = all_skills();
        assert_eq!(skills.len(), 80);
        for (i, def) in skills.iter().enumerate() {
            assert_eq!(def.idx, i);
            assert!(keys.insert(def.key.as_str()), "duplicate key: {}", def.key);
            assert!(names_en.insert(def.name_en.as_str()), "duplicate EN name: {}", def.name_en);
            assert!(names_id.insert(def.name_id.as_str()), "duplicate ID name: {}", def.name_id);
            assert_eq!(def.page, 0);
            assert!((def.slot as usize) < GUI_SLOTS);
            assert!(positions.insert((def.branch as u8, def.page, def.slot)));
            assert_eq!(def.max_rank, 10);
        }
        for b in Branch::ALL {
            assert_eq!(b.page_count(), 1);
            assert_eq!(PlayerSkills::default().branch_points(b).1, 100);
            let b_slots: Vec<u32> = branch_skills(b).iter().map(|d| d.slot).collect();
            assert_eq!(b_slots, TREE_NODE_SLOTS.to_vec());
        }
        assert_eq!(PlayerSkills::default().max_possible_points(), 800);
    }

    #[test]
    fn packed_nbt_roundtrip_and_mastery_gate_work() {
        let mut skills = PlayerSkills::default();
        let t_gali = skill_idx_by_key("tangan_gali").unwrap_or(0);
        let mata = skill_idx_by_key("mata_batu").unwrap_or(0);
        let m_root = skill_idx_by_key("mastery_p1_n0").unwrap_or(0);
        let m_p2 = skill_idx_by_key("mastery_p2_n0").unwrap_or(0);

        assert!(!skills.is_unlocked(m_root));
        skills.set_rank(t_gali, 10);
        skills.set_rank(mata, 10);
        let packed = skills.pack_ranks();
        assert_eq!(packed, "tangan_gali:10,mata_batu:10");

        let mut restored = PlayerSkills::default();
        restored.unpack_ranks(&format!("{packed},mining_p14_n4:10"));
        assert_eq!(restored.rank(t_gali), 10);
        assert_eq!(restored.rank(mata), 10);
        assert_eq!(restored.spent_points(), 20);

        let totals = restored.compute_totals();
        assert_eq!(totals.break_speed_x10, 50);
        assert_eq!(totals.extra_ore_x10, 50);
        assert_eq!(totals.vein_miner_limit(), 6);
        assert_eq!(totals.vein_miner_chance_x10(50), 250);
        let mut capped = totals.clone();
        capped.vein_rank_pts = 30;
        assert_eq!(capped.vein_miner_chance_x10(50), 500);
        capped.has_feller_unlock = true;
        capped.feller_rank_pts = 25;
        assert_eq!(capped.tree_feller_chance_x10(50), 500);

        // Mastery page 1 unlocks at 20 total spent; page 2 requires page 1 cap + 50 total spent.
        restored.bonus_points = 100;
        assert!(restored.is_unlocked(m_root));
        assert!(!restored.is_unlocked(m_p2));
        assert_eq!(
            restored.try_upgrade_with(m_root, STARTING_POINTS, MAX_LEVEL, 35, 10),
            Ok(1)
        );
    }

    #[test]
    fn branch_hub_slots_and_row_layout_are_unique() {
        let hub_slots: BTreeSet<u32> = Branch::ALL.iter().map(|b| b.hub_slot()).collect();
        assert_eq!(hub_slots.len(), Branch::ALL.len());
        for slot in hub_slots {
            assert_eq!(Branch::from_hub_slot(slot).map(Branch::hub_slot), Some(slot));
        }
        let tree_slots: BTreeSet<u32> = TREE_NODE_SLOTS.into_iter().collect();
        assert_eq!(tree_slots.len(), 10);
    }

    #[test]
    fn xp_bonus_and_block_routing_work() {
        assert_eq!(block_xp("minecraft:dirt").map(|x| x.0), Some(Branch::Digger));
        assert_eq!(block_xp("minecraft:oak_log").map(|x| x.0), Some(Branch::Woodcutting));
        assert_eq!(block_xp("minecraft:wheat").map(|x| x.0), Some(Branch::Farming));
        assert_eq!(block_xp("minecraft:iron_ore"), Some((Branch::Mining, 6, BlockDropKind::Ore)));
        assert_eq!(block_xp("minecraft:stone"), Some((Branch::Mining, 2, BlockDropKind::Stone)));

        let mut skills = PlayerSkills::default();
        if let Some(s) = skill_idx_by_key("sekop_ringan") {
            skills.set_rank(s, 1);
        }
        assert_eq!(skills.scaled_xp_with(Branch::Digger, 200, 100), 201);
        assert_eq!(skills.scaled_xp_with(Branch::Digger, 1, 100), 1);

        let mut total = 0u64;
        for _ in 0..200 {
            total += skills.scaled_xp_accum(Branch::Digger, 1, 100);
        }
        assert_eq!(total, 201);
        assert_eq!(skills.xp_frac, 0);

        let mut half = PlayerSkills::default();
        assert_eq!(half.scaled_xp_accum(Branch::Mining, 1, 50), 0);
        assert_eq!(half.scaled_xp_accum(Branch::Mining, 1, 50), 1);
        assert_eq!(half.xp_frac, 0);
        assert_eq!(pick_from(&[], 1, 2, 3), None);

        assert_eq!(format_pct_x10(5), "0.5%");
        assert_eq!(format_pct_x10(20), "2%");
    }

    #[test]
    fn closed_form_level_matches_linear_loop() {
        let linear = |total_xp: u64, max_level: u32, base_xp: u64, step_xp: u64| {
            let mut level = 1u32;
            let mut remaining = total_xp;
            while level < max_level {
                let needed = xp_for_next_level_cfg(level, base_xp, step_xp);
                if remaining < needed {
                    return (level, remaining, needed);
                }
                remaining -= needed;
                level += 1;
            }
            let cap = xp_for_next_level_cfg(max_level, base_xp, step_xp);
            (max_level, remaining.min(cap), cap)
        };
        for &(max_lv, base, step) in &[(200, 35, 10), (500, 100, 0), (2000, 10, 100_000), (1, 35, 10)] {
            for xp in [0u64, 1, 34, 35, 36, 79, 80, 1000, 50_000, 9_999_999, u64::MAX / 4] {
                assert_eq!(
                    level_from_xp_cfg(xp, max_lv, base, step),
                    linear(xp, max_lv, base, step),
                    "mismatch for max={max_lv} base={base} step={step} xp={xp}"
                );
            }
        }
    }

    #[test]
    fn crop_maturity_and_branch_reset_work() {
        assert!(!is_crop_mature("minecraft:wheat", &[("age".into(), "3".into())]));
        assert!(!is_crop_mature("minecraft:wheat", &[]));
        assert!(is_crop_mature("minecraft:wheat", &[("age".into(), "7".into())]));
        assert!(is_crop_mature("minecraft:melon", &[]));

        let mut skills = PlayerSkills::default();
        if let Some(id) = skill_idx_by_key("tangan_gali") {
            skills.set_rank(id, 4);
        }
        if let Some(id) = skill_idx_by_key("gali_dalam") {
            skills.set_rank(id, 3);
        }
        assert_eq!(skills.branch_points(Branch::Mining), (7, 100));
        assert_eq!(skills.reset_branch(Branch::Mining), 7);
        assert_eq!(skills.spent_points(), 0);

        // Mastery gating uses non-Mastery spent points and refunds orphaned Mastery nodes on reset.
        let t_gali = skill_idx_by_key("tangan_gali").unwrap();
        let mata = skill_idx_by_key("mata_batu").unwrap();
        let m0 = skill_idx_by_key("mastery_p1_n0").unwrap();
        skills.set_rank(t_gali, 10);
        skills.set_rank(mata, 10);
        assert!(skills.is_unlocked_with(m0, 20, 50));
        skills.set_rank(m0, 5);
        assert_eq!(skills.non_mastery_spent_points(), 20);
        let (b_ref, m_ref) = skills.reset_branch_with_mastery(Branch::Mining, 20, 50);
        assert_eq!(b_ref, 20);
        assert_eq!(m_ref, 5);
        assert_eq!(skills.rank(m0), 0);

        assert_eq!(reset_cooldown_remaining(900, 1000, 300), 200);
        assert_eq!(Branch::from_command_name("mastery"), Some(Branch::Mastery));
    }

    #[test]
    fn consume_verification_blocks_spam_and_tracks_back_to_back_eats() {
        assert_eq!(
            normalize_item_key("Minecraft:Enchanted_Golden_Apple"),
            "enchanted_golden_apple"
        );
        let mut active: Option<PendingConsume> = None;
        let mut awards = 0u32;

        // Spam right-click with count stuck at 10 awards nothing and expires.
        assert_eq!(
            apply_consume_event(&mut active, "enchanted_golden_apple", 10, 1),
            ConsumeEventOutcome::Started
        );
        assert_eq!(
            apply_consume_event(&mut active, "enchanted_golden_apple", 10, 2),
            ConsumeEventOutcome::MarkedFollowUp
        );
        assert_eq!(
            evaluate_consume_poll(active.as_ref(), 1, 10, 5),
            ConsumePollOutcome::Retry
        );
        assert_eq!(
            evaluate_consume_poll(active.as_ref(), 1, 10, 1),
            ConsumePollOutcome::ExpireAndClear
        );

        // Back-to-back eats 1 -> 2 -> 3 with follow-up arriving before stack decrement.
        active = Some(PendingConsume {
            token: 10,
            item_key: "enchanted_golden_apple".to_string(),
            before_count: 10,
            saw_follow_up: false,
        });
        assert_eq!(
            apply_consume_event(&mut active, "enchanted_golden_apple", 10, 11),
            ConsumeEventOutcome::MarkedFollowUp
        );
        assert_eq!(
            evaluate_consume_poll(active.as_ref(), 10, 9, 8),
            ConsumePollOutcome::AwardAndRearm
        );
        awards += 1;
        active = Some(PendingConsume {
            token: 11,
            item_key: "enchanted_golden_apple".to_string(),
            before_count: 9,
            saw_follow_up: false,
        });
        // Eat 2 already decremented by the time eat 3 starts.
        assert_eq!(
            apply_consume_event(&mut active, "enchanted_golden_apple", 8, 12),
            ConsumeEventOutcome::AwardPreviousAndRestart
        );
        awards += 1;
        assert_eq!(active.as_ref().map(|e| (e.token, e.before_count)), Some((12, 8)));
        assert_eq!(
            evaluate_consume_poll(active.as_ref(), 12, 7, 8),
            ConsumePollOutcome::AwardAndClear
        );
        awards += 1;
        assert_eq!(awards, 3);

        // Last item (1 -> 0) never re-arms even if follow-up was seen.
        let last = PendingConsume {
            token: 20,
            item_key: "enchanted_golden_apple".to_string(),
            before_count: 1,
            saw_follow_up: true,
        };
        assert_eq!(
            evaluate_consume_poll(Some(&last), 20, 0, 8),
            ConsumePollOutcome::AwardAndClear
        );
        assert_eq!(
            evaluate_consume_poll(Some(&last), 19, 0, 8),
            ConsumePollOutcome::Stale
        );
        assert_eq!(
            evaluate_consume_poll(None, 20, 0, 8),
            ConsumePollOutcome::Stale
        );
    }
}

pub const CONSUME_FIRST_CHECK_TICKS: u64 = 1;
pub const CONSUME_POLL_INTERVAL_TICKS: u64 = 2;
// Covers the 32-tick vanilla eat duration (1 + 23 * 2 = 47 ticks) with fast back-to-back detection.
pub const CONSUME_MAX_POLLS: u8 = 24;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingConsume {
    pub token: u64,
    pub item_key: String,
    pub before_count: u32,
    pub saw_follow_up: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsumeEventOutcome {
    Started,
    MarkedFollowUp,
    AwardPreviousAndRestart,
    AwardPreviousAndClear,
    IgnoredEmpty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsumePollOutcome {
    AwardAndClear,
    AwardAndRearm,
    Retry,
    ExpireAndClear,
    Stale,
}

pub fn normalize_item_key(raw: &str) -> String {
    let trimmed = raw.trim();
    trimmed
        .strip_prefix("minecraft:")
        .or_else(|| trimmed.strip_prefix("Minecraft:"))
        .unwrap_or(trimmed)
        .to_ascii_lowercase()
}

pub fn apply_consume_event(
    slot: &mut Option<PendingConsume>,
    item_key: &str,
    current_count: u32,
    next_token: u64,
) -> ConsumeEventOutcome {
    if let Some(entry) = slot.as_mut()
        && entry.item_key == item_key
    {
        if current_count < entry.before_count {
            if current_count == 0 {
                *slot = None;
                return ConsumeEventOutcome::AwardPreviousAndClear;
            }
            *slot = Some(PendingConsume {
                token: next_token,
                item_key: item_key.to_string(),
                before_count: current_count,
                saw_follow_up: false,
            });
            return ConsumeEventOutcome::AwardPreviousAndRestart;
        }
        entry.saw_follow_up = true;
        return ConsumeEventOutcome::MarkedFollowUp;
    }
    if current_count == 0 {
        return ConsumeEventOutcome::IgnoredEmpty;
    }
    *slot = Some(PendingConsume {
        token: next_token,
        item_key: item_key.to_string(),
        before_count: current_count,
        saw_follow_up: false,
    });
    ConsumeEventOutcome::Started
}

pub fn evaluate_consume_poll(
    active: Option<&PendingConsume>,
    token: u64,
    after_count: u32,
    polls_left: u8,
) -> ConsumePollOutcome {
    let Some(entry) = active else {
        return ConsumePollOutcome::Stale;
    };
    if entry.token != token {
        return ConsumePollOutcome::Stale;
    }
    if after_count < entry.before_count {
        if entry.saw_follow_up && after_count > 0 {
            return ConsumePollOutcome::AwardAndRearm;
        }
        return ConsumePollOutcome::AwardAndClear;
    }
    if polls_left <= 1 {
        ConsumePollOutcome::ExpireAndClear
    } else {
        ConsumePollOutcome::Retry
    }
}
