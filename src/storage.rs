use pumpkin_plugin_api::{
    Attribute, AttributeModifier, PersistentDataHolder, Player,
    common::RgbColor,
    text::TextComponent,
};

use crate::config::Lang;
use crate::i18n::tr;
use crate::skills::{
    LEGACY_V03_KEYS, PlayerSkills, StatTotals, XP_FRAC_SCALE, format_pct_x10, skill_idx_by_key,
};

const NAMESPACE: &str = "nxskills";
const LEGACY_NAMESPACE: &str = "skillstree";
const KEY_XP: &str = "xp";
const KEY_XP_FRAC: &str = "xp_frac";
const KEY_BONUS_POINTS: &str = "bonus_points";
const KEY_SHOW_BAR: &str = "show_bar";
const KEY_VEIN_ENABLED: &str = "vein_enabled";
const KEY_FELLER_ENABLED: &str = "feller_enabled";
const KEY_LAST_RESET: &str = "last_reset";
const KEY_RANKS_PACKED: &str = "ranks_v2";

const MANAGED_ATTRS: &[(Attribute, &str)] = &[
    (Attribute::BlockBreakSpeed, "skillstree:block_break_speed"),
    (Attribute::MiningEfficiency, "skillstree:mining_efficiency"),
    (Attribute::OxygenBonus, "skillstree:oxygen_bonus"),
    (Attribute::SubmergedMiningSpeed, "skillstree:submerged_mining"),
    (Attribute::BlockInteractionRange, "skillstree:block_range"),
    (Attribute::Luck, "skillstree:luck"),
    (Attribute::MovementEfficiency, "skillstree:digger_move_eff"),
    (Attribute::AttackDamage, "skillstree:attack_damage"),
    (Attribute::AttackSpeed, "skillstree:attack_speed"),
    (Attribute::EntityInteractionRange, "skillstree:entity_range"),
    (Attribute::KnockbackResistance, "skillstree:knockback_res"),
    (Attribute::AttackDamage, "skillstree:axe_damage"),
    (Attribute::AttackKnockback, "skillstree:axe_knockback"),
    (Attribute::SweepingDamageRatio, "skillstree:axe_sweeping"),
    (Attribute::WaterMovementEfficiency, "skillstree:water_move_eff"),
    (Attribute::MaxHealth, "skillstree:max_health"),
    (Attribute::MovementSpeed, "skillstree:movement_speed"),
    (Attribute::StepHeight, "skillstree:step_height"),
    (Attribute::SneakingSpeed, "skillstree:sneaking_speed"),
    (Attribute::FallDamageMultiplier, "skillstree:fall_damage"),
    (Attribute::SafeFallDistance, "skillstree:safe_fall"),
    (Attribute::Armor, "skillstree:armor"),
    // Clear obsolete split IDs left by v0.1-v0.3 saves.
    (Attribute::BlockBreakSpeed, "skillstree:digger_speed"),
    (Attribute::MiningEfficiency, "skillstree:digger_eff"),
    (Attribute::Luck, "skillstree:digger_luck"),
    (Attribute::BlockBreakSpeed, "skillstree:axe_speed"),
    (Attribute::BlockInteractionRange, "skillstree:farm_range"),
    (Attribute::Luck, "skillstree:farm_luck"),
    (Attribute::Luck, "skillstree:fish_luck"),
    (Attribute::Luck, "skillstree:elder_fisher_luck"),
    (Attribute::OxygenBonus, "skillstree:fish_oxygen"),
];

/// Loads player skills and returns `(skills, needs_save)` when migrating legacy data.
pub async fn load_player_skills(player: &Player, default_show_bar: bool) -> (PlayerSkills, bool) {
    let mut skills = PlayerSkills {
        show_bar: default_show_bar,
        ..PlayerSkills::default()
    };

    let mut xp_opt = player.get_long(NAMESPACE, KEY_XP).await;
    let mut packed_opt = player.get_string(NAMESPACE, KEY_RANKS_PACKED).await;
    let (ns, mut needs_save) = if xp_opt.is_some() || packed_opt.is_some() {
        (NAMESPACE, false)
    } else {
        let legacy_xp = player.get_long(LEGACY_NAMESPACE, KEY_XP).await;
        let legacy_packed = player.get_string(LEGACY_NAMESPACE, KEY_RANKS_PACKED).await;
        if legacy_xp.is_some() || legacy_packed.is_some() {
            xp_opt = legacy_xp;
            packed_opt = legacy_packed;
            (LEGACY_NAMESPACE, true)
        } else {
            // New player with no stored data skips the 105-key legacy migration scan.
            return (skills, false);
        }
    };

    if let Some(xp) = xp_opt {
        skills.xp = xp.max(0) as u64;
    }
    if let Some(frac) = player.get_int(ns, KEY_XP_FRAC).await {
        skills.xp_frac = (frac.max(0) as u32).min(XP_FRAC_SCALE - 1);
    }
    if let Some(bonus) = player.get_int(ns, KEY_BONUS_POINTS).await {
        skills.bonus_points = bonus.max(0) as u32;
    }
    if let Some(show_bar) = player.get_bool(ns, KEY_SHOW_BAR).await {
        skills.show_bar = show_bar;
    }
    if let Some(vein_enabled) = player.get_bool(ns, KEY_VEIN_ENABLED).await {
        skills.vein_enabled = vein_enabled;
    }
    if let Some(feller_enabled) = player.get_bool(ns, KEY_FELLER_ENABLED).await {
        skills.feller_enabled = feller_enabled;
    }
    if let Some(last_reset) = player.get_long(ns, KEY_LAST_RESET).await {
        skills.last_reset_epoch = last_reset.max(0) as u64;
    }

    if let Some(packed) = packed_opt {
        skills.unpack_ranks(&packed);
        return (skills, needs_save);
    }

    // One-time fallback migration for pre-v0.4.0 saves that lack `ranks_v2`.
    for key in LEGACY_V03_KEYS {
        if let (Some(idx), Some(rank)) = (
            skill_idx_by_key(key),
            player.get_int(ns, key).await,
        ) && rank > 0
        {
            skills.set_rank(idx, rank as u32);
        }
    }
    needs_save = true;
    (skills, needs_save)
}

pub async fn save_player_skills(player: &Player, skills: &PlayerSkills) {
    player
        .set_long(NAMESPACE, KEY_XP, skills.xp.min(i64::MAX as u64) as i64)
        .await;
    player
        .set_int(
            NAMESPACE,
            KEY_XP_FRAC,
            skills.xp_frac.min(XP_FRAC_SCALE - 1) as i32,
        )
        .await;
    player
        .set_int(
            NAMESPACE,
            KEY_BONUS_POINTS,
            skills.bonus_points.min(i32::MAX as u32) as i32,
        )
        .await;
    player
        .set_bool(NAMESPACE, KEY_SHOW_BAR, skills.show_bar)
        .await;
    player
        .set_bool(NAMESPACE, KEY_VEIN_ENABLED, skills.vein_enabled)
        .await;
    player
        .set_bool(NAMESPACE, KEY_FELLER_ENABLED, skills.feller_enabled)
        .await;
    player
        .set_long(
            NAMESPACE,
            KEY_LAST_RESET,
            skills.last_reset_epoch.min(i64::MAX as u64) as i64,
        )
        .await;
    player
        .set_string(NAMESPACE, KEY_RANKS_PACKED, &skills.pack_ranks())
        .await;
}

/// Applies all passive attribute modifiers idempotently by clearing existing `skillstree:` IDs first.
pub fn apply_attributes_totals(player: &Player, totals: &StatTotals) {
    let Some(living) = player.as_entity().as_living() else {
        return;
    };

    for (attr, id) in MANAGED_ATTRS {
        living.remove_attribute_modifier(*attr, id);
    }

    let add_if = |attr: Attribute, id: &str, amount: f64| {
        if amount != 0.0 {
            living.add_attribute_modifier(attr, &AttributeModifier::add(id, amount));
        }
    };
    let mul_base_if = |attr: Attribute, id: &str, amount: f64| {
        if amount != 0.0 {
            living.add_attribute_modifier(attr, &AttributeModifier::multiply_base(id, amount));
        }
    };
    let mul_total_if = |attr: Attribute, id: &str, amount: f64| {
        if amount != 0.0 {
            living.add_attribute_modifier(attr, &AttributeModifier::multiply_total(id, amount));
        }
    };

    // Zero-base attributes use `add` because `multiply_base` on 0.0 produces 0.0.
    mul_base_if(
        Attribute::BlockBreakSpeed,
        "skillstree:block_break_speed",
        totals.break_speed_x10 as f64 / 1000.0,
    );
    add_if(
        Attribute::MiningEfficiency,
        "skillstree:mining_efficiency",
        totals.mining_eff_x100 as f64 / 100.0,
    );
    add_if(
        Attribute::OxygenBonus,
        "skillstree:oxygen_bonus",
        totals.oxygen_x100 as f64 / 100.0,
    );
    mul_base_if(
        Attribute::SubmergedMiningSpeed,
        "skillstree:submerged_mining",
        totals.underwater_mine_x10 as f64 / 1000.0,
    );
    mul_base_if(
        Attribute::BlockInteractionRange,
        "skillstree:block_range",
        (totals.block_reach_x10 as f64 / 1000.0).min(1.5),
    );
    add_if(
        Attribute::Luck,
        "skillstree:luck",
        totals.luck_x100 as f64 / 100.0,
    );
    add_if(
        Attribute::MovementEfficiency,
        "skillstree:digger_move_eff",
        (totals.terrain_eff_x10 as f64 / 1000.0).min(1.0),
    );
    mul_base_if(
        Attribute::AttackDamage,
        "skillstree:attack_damage",
        totals.attack_dmg_x10 as f64 / 1000.0,
    );
    mul_base_if(
        Attribute::AttackSpeed,
        "skillstree:attack_speed",
        totals.attack_spd_x10 as f64 / 1000.0,
    );
    mul_base_if(
        Attribute::EntityInteractionRange,
        "skillstree:entity_range",
        (totals.attack_reach_x10 as f64 / 1000.0).min(1.5),
    );
    add_if(
        Attribute::KnockbackResistance,
        "skillstree:knockback_res",
        (totals.kb_res_x10 as f64 / 1000.0).min(1.0),
    );
    add_if(
        Attribute::WaterMovementEfficiency,
        "skillstree:water_move_eff",
        (totals.water_move_x10 as f64 / 1000.0).min(1.0),
    );
    mul_base_if(
        Attribute::MaxHealth,
        "skillstree:max_health",
        totals.max_health_x10 as f64 / 1000.0,
    );
    mul_base_if(
        Attribute::MovementSpeed,
        "skillstree:movement_speed",
        (totals.walk_spd_x10 as f64 / 1000.0).min(1.5),
    );
    add_if(
        Attribute::StepHeight,
        "skillstree:step_height",
        (totals.step_height_x100 as f64 / 100.0).min(1.5),
    );
    mul_base_if(
        Attribute::SneakingSpeed,
        "skillstree:sneaking_speed",
        (totals.sneak_spd_x10 as f64 / 1000.0).min(1.5),
    );
    mul_total_if(
        Attribute::FallDamageMultiplier,
        "skillstree:fall_damage",
        -(totals.fall_dmg_red_x10 as f64 / 1000.0).min(0.9),
    );
    add_if(
        Attribute::SafeFallDistance,
        "skillstree:safe_fall",
        totals.safe_fall_x100 as f64 / 100.0,
    );
    add_if(
        Attribute::Armor,
        "skillstree:armor",
        totals.armor_x100 as f64 / 100.0,
    );

    let updated_max = living.get_max_health();
    if updated_max.is_finite() && updated_max > 0.0 && living.get_health() > updated_max {
        living.set_health(updated_max);
    }
}

/// Applies axe-specific knockback and sweeping modifiers only while an axe is equipped in the main hand.
pub fn apply_axe_attributes_totals(player: &Player, totals: &StatTotals, holding_axe: bool) {
    let Some(living) = player.as_entity().as_living() else {
        return;
    };
    living.remove_attribute_modifier(Attribute::AttackDamage, "skillstree:axe_damage");
    living.remove_attribute_modifier(Attribute::AttackKnockback, "skillstree:axe_knockback");
    living.remove_attribute_modifier(Attribute::SweepingDamageRatio, "skillstree:axe_sweeping");
    if !holding_axe {
        return;
    }
    if totals.attack_kb_x100 > 0 {
        living.add_attribute_modifier(
            Attribute::AttackKnockback,
            &AttributeModifier::add("skillstree:axe_knockback", totals.attack_kb_x100 as f64 / 100.0),
        );
    }
    if totals.sweeping_x10 > 0 {
        living.add_attribute_modifier(
            Attribute::SweepingDamageRatio,
            &AttributeModifier::add(
                "skillstree:axe_sweeping",
                (totals.sweeping_x10 as f64 / 1000.0).min(1.0),
            ),
        );
    }
}

pub fn active_bonus_summary_totals(
    skills: &PlayerSkills,
    totals: &StatTotals,
    lang: Lang,
    vein_base: usize,
    vein_max_bonus: usize,
    vein_max_chance_pct: u32,
    feller_base: usize,
    feller_max_bonus: usize,
    feller_max_chance_pct: u32,
) -> Vec<TextComponent> {
    let mut lines = Vec::new();
    let cream = RgbColor { r: 0xD9, g: 0xD2, b: 0xC5 };
    let muted = RgbColor { r: 0xA6, g: 0x9E, b: 0x92 };

    let push_if = |out: &mut Vec<TextComponent>, active: bool, text: String| {
        if active {
            out.push(TextComponent::text(&text).color_rgb(cream).italic(false));
        }
    };

    for (val, id_lbl, en_lbl, prefix) in [
        (totals.break_speed_x10, "Kecepatan gali", "Break speed", "+"),
        (totals.underwater_mine_x10, "Gali bawah air", "Underwater mining", "+"),
        (totals.block_reach_x10, "Jangkauan blok", "Block reach", "+"),
        (totals.attack_dmg_x10, "Damage serangan", "Attack damage", "+"),
        (totals.axe_dmg_x10, "Damage kapak", "Axe damage", "+"),
        (totals.attack_spd_x10, "Kecepatan serang", "Attack speed", "+"),
        (totals.attack_reach_x10, "Jangkauan serang", "Attack reach", "+"),
        (totals.sweeping_x10, "Damage sapuan (kapak)", "Sweeping damage (axe)", "+"),
        (totals.kb_res_x10, "Tahan knockback", "Knockback resistance", "+"),
        (totals.wounded_dmg_x10, "Damage mob terluka", "Wounded mob damage", "+"),
        (totals.extra_ore_x10, "Drop ore ekstra", "Bonus ore drop", ""),
        (totals.extra_dig_x10, "Drop gali ekstra", "Bonus dig drop", ""),
        (totals.buried_nugget_x10, "Nugget saat menggali", "Dig nugget chance", ""),
        (totals.extra_log_x10, "Drop kayu ekstra", "Bonus log drop", ""),
        (totals.extra_apple_x10, "Drop apel dari daun", "Leaf apple chance", ""),
        (totals.extra_crop_x10, "Panen ekstra", "Bonus crop drop", ""),
        (totals.harvest_food_x10, "Kenyang saat panen", "Harvest hunger chance", ""),
        (totals.extra_fish_x10, "Ikan ekstra", "Bonus fish drop", ""),
        (totals.fish_treasure_x10, "Harta laut pancing", "Sea treasure chance", ""),
        (totals.max_health_x10, "Maks nyawa", "Max health", "+"),
        (totals.walk_spd_x10, "Kecepatan jalan", "Walk speed", "+"),
        (totals.terrain_eff_x10, "Efisiensi medan berat", "Rough terrain efficiency", "+"),
        (totals.water_move_x10, "Kecepatan di air", "Water movement", "+"),
        (totals.sneak_spd_x10, "Kecepatan jongkok", "Sneak speed", "+"),
        (totals.fall_dmg_red_x10, "Damage jatuh", "Fall damage", "-"),
        (totals.all_xp_x10, "Bonus semua XP", "All XP bonus", "+"),
    ] {
        push_if(
            &mut lines,
            val > 0,
            format!("{}: {prefix}{}", tr(lang, id_lbl, en_lbl), format_pct_x10(val)),
        );
    }

    for (val, id_lbl, en_lbl) in [
        (totals.mining_eff_x100, "Efisiensi alat", "Tool efficiency"),
        (totals.oxygen_x100, "Oksigen", "Oxygen"),
        (totals.luck_x100, "Luck", "Luck"),
        (totals.attack_kb_x100, "Knockback (kapak)", "Knockback (axe)"),
        (totals.step_height_x100, "Tinggi langkah", "Step height"),
        (totals.safe_fall_x100, "Jarak aman jatuh", "Safe fall distance"),
        (totals.armor_x100, "Armor", "Armor"),
    ] {
        push_if(
            &mut lines,
            val > 0,
            format!("{}: +{:.2}", tr(lang, id_lbl, en_lbl), val as f32 / 100.0),
        );
    }

    let heal = totals.heal_on_kill_hp();
    push_if(
        &mut lines,
        heal > 0.0,
        format!("{}: +{heal:.1} HP", tr(lang, "Pulih saat kill", "Heal on kill")),
    );

    let vein = totals.vein_miner_limit_with(vein_base, vein_max_bonus);
    let vein_chance = format_pct_x10(totals.vein_miner_chance_x10(vein_max_chance_pct));
    push_if(
        &mut lines,
        vein > 0,
        format!(
            "Vein Miner ({}): {vein_chance}/{vein_max_chance_pct}% | +{vein} {}",
            if skills.vein_enabled { tr(lang, "Aktif", "On") } else { tr(lang, "Mati", "Off") },
            tr(lang, "ore", "ores")
        ),
    );

    let feller = totals.tree_feller_limit_with(feller_base, feller_max_bonus);
    let feller_chance = format_pct_x10(totals.tree_feller_chance_x10(feller_max_chance_pct));
    push_if(
        &mut lines,
        feller > 0,
        format!(
            "{} ({}): {feller_chance}/{feller_max_chance_pct}% | +{feller} {}",
            tr(lang, "Tebang Tuntas", "Tree Feller"),
            if skills.feller_enabled { tr(lang, "Aktif", "On") } else { tr(lang, "Mati", "Off") },
            tr(lang, "log", "logs")
        ),
    );

    if lines.is_empty() {
        lines.push(
            TextComponent::text(tr(
                lang,
                "Belum ada node terbuka. Mulai dari akar cabang.",
                "No unlocked nodes yet. Start from a branch root.",
            ))
            .color_rgb(muted)
            .italic(false),
        );
    }

    lines
}
