use crate::config::Lang;
use crate::skills::{Branch, SkillDef};

/// Note: parameter order in NXSkills is `(lang, id, en)`.
pub const fn tr<'a>(lang: Lang, id: &'a str, en: &'a str) -> &'a str {
    match lang {
        Lang::Id => id,
        Lang::En => en,
    }
}

pub fn branch_label(branch: Branch, lang: Lang) -> &'static str {
    match lang {
        Lang::Id => branch.label(),
        Lang::En => match branch {
            Branch::Mining => "Mining",
            Branch::Digger => "Digger",
            Branch::Combat => "Combat",
            Branch::Woodcutting => "Woodcutting",
            Branch::Farming => "Farming",
            Branch::Fishing => "Fishing",
            Branch::Survival => "Survival",
            Branch::Mastery => "Mastery",
        },
    }
}

pub fn branch_xp_source(branch: Branch, lang: Lang) -> &'static str {
    match lang {
        Lang::Id => branch.xp_source(),
        Lang::En => match branch {
            Branch::Mining => "XP from stone, ores, and ancient debris",
            Branch::Digger => "XP from dirt, sand, gravel, clay, and snow",
            Branch::Combat => "XP from defeating mobs",
            Branch::Woodcutting => "XP from chopping logs and leaves",
            Branch::Farming => "XP from harvesting crops and berries",
            Branch::Fishing => "XP from fishing catches",
            Branch::Survival => "XP from eating and collecting vanilla XP orbs",
            Branch::Mastery => "Unlocks after spending 20 points across other branches",
        },
    }
}

pub fn skill_name(def: &SkillDef, lang: Lang) -> &str {
    match lang {
        Lang::Id => &def.name_id,
        Lang::En => &def.name_en,
    }
}

pub fn skill_effect(def: &SkillDef, lang: Lang) -> &str {
    match lang {
        Lang::Id => &def.effect_id,
        Lang::En => &def.effect_en,
    }
}
