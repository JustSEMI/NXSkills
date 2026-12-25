use pumpkin_plugin_api::{
    Inventory, ItemStack, ItemStackExt, Screen,
    common::RgbColor,
    gui::Gui,
    text::TextComponent,
};

use crate::config::{Lang, PluginConfig};
use crate::i18n::{branch_label, branch_xp_source, skill_effect, skill_name, tr};
use crate::skills::{
    Branch, NodeState, PlayerSkills, SLOT_BACK_TO_HUB, SLOT_BRANCH_INFO, SLOT_CLOSE,
    SLOT_FELLER_TOGGLE, SLOT_HUB_HEADER, SLOT_JUMP_BACK, SLOT_JUMP_NEXT, SLOT_NEXT_PAGE,
    SLOT_POINTS, SLOT_PREV_PAGE, SLOT_PROFILE, SLOT_RESET, SLOT_VEIN_TOGGLE, SkillDef,
    branch_page_skills, format_pct_x10, format_skill_effect_with, has_chain_stat, skill_def,
    skill_icon_for_rank,
};
use crate::storage::active_bonus_summary_totals;

const ACCENT_READY: RgbColor = RgbColor { r: 0xF2, g: 0xC9, b: 0x4C };
const TEXT_CREAM: RgbColor = RgbColor { r: 0xD9, g: 0xD2, b: 0xC5 };
const TEXT_MUTED: RgbColor = RgbColor { r: 0xA6, g: 0x9E, b: 0x92 };
const TEXT_LOCKED: RgbColor = RgbColor { r: 0x8C, g: 0x85, b: 0x7B };
const BAR_EMPTY: RgbColor = RgbColor { r: 0x6E, g: 0x67, b: 0x5E };
const TITLE_CHARCOAL: RgbColor = RgbColor { r: 0x35, g: 0x31, b: 0x2C };
const WARN_BRICK: RgbColor = RgbColor { r: 0xE0, g: 0x6C, b: 0x5A };

fn branch_rgb(branch: Branch) -> RgbColor {
    let (r, g, b) = branch.rgb();
    RgbColor { r, g, b }
}

fn plain_line(text: &str, color: RgbColor) -> TextComponent {
    TextComponent::text(text).color_rgb(color).italic(false)
}

const BAR_SEGMENTS: &str = "||||||||||||||||||||||||||||||||||||||||||||||||||||||||||||||||";

pub fn colored_bar(
    label: &str,
    current: u64,
    needed: u64,
    width: usize,
    fill_color: RgbColor,
    suffix: &str,
) -> TextComponent {
    let clamped_w = width.min(BAR_SEGMENTS.len());
    let filled = if needed == 0 {
        clamped_w
    } else {
        ((current.min(needed) as f64 / needed as f64) * clamped_w as f64)
            .round()
            .min(clamped_w as f64) as usize
    };
    let empty = clamped_w - filled;
    TextComponent::text(label)
        .color_rgb(TEXT_MUTED)
        .italic(false)
        .add_child(
            TextComponent::text(&BAR_SEGMENTS[..filled])
                .color_rgb(fill_color)
                .italic(false),
        )
        .add_child(
            TextComponent::text(&BAR_SEGMENTS[..empty])
                .color_rgb(BAR_EMPTY)
                .italic(false),
        )
        .add_child(TextComponent::text(suffix).color_rgb(TEXT_CREAM).italic(false))
}

fn localized_req_label(reqs: &[usize], lang: Lang) -> String {
    let sep = tr(lang, " atau ", " or ");
    let names: Vec<&str> = reqs.iter().map(|id| skill_name(skill_def(*id), lang)).collect();
    names.join(sep)
}

fn level_progress_line(skills: &PlayerSkills, cfg: &PluginConfig, width: usize) -> TextComponent {
    let (level, cur_xp, next_xp) =
        skills.xp_progress_with(cfg.max_level, cfg.base_xp_per_level, cfg.xp_step_per_level);
    let max_word = tr(cfg.lang, "Maks", "Max");
    if level >= cfg.max_level {
        colored_bar(
            &format!("Lv {level} [{max_word}]: "),
            1,
            1,
            width,
            ACCENT_READY,
            &format!(" {} XP", skills.xp),
        )
    } else {
        let pct =
            skills.xp_percent_with(cfg.max_level, cfg.base_xp_per_level, cfg.xp_step_per_level);
        colored_bar(
            &format!("Lv {level} -> {}: ", level + 1),
            cur_xp,
            next_xp,
            width,
            ACCENT_READY,
            &format!(" {cur_xp}/{next_xp} ({pct}%)"),
        )
    }
}

async fn make_item(
    item_key: &str,
    count: u8,
    name: TextComponent,
    lore: Vec<TextComponent>,
    glint: bool,
) -> ItemStack {
    let item = ItemStack::of(item_key, count.max(1));
    item.set_custom_name(Some(name)).await;
    if !lore.is_empty() {
        item.set_lore(lore).await;
    }
    if glint {
        item.set_enchantment_glint_override(Some(true)).await;
    }
    item
}

async fn pane(item_key: &str, label: &str) -> ItemStack {
    make_item(item_key, 1, plain_line(label, TEXT_LOCKED), Vec::new(), false).await
}

async fn branch_card_item(
    branch: Branch,
    skills: &PlayerSkills,
    cfg: &PluginConfig,
    is_header: bool,
) -> ItemStack {
    let lang = cfg.lang;
    let (spent, max) = skills.branch_points(branch);
    let (unlocked, total) = skills.branch_unlocked_count(branch);
    let pages = branch.page_count();
    let color = branch_rgb(branch);
    let label = branch_label(branch, lang);
    let cmd_name = match lang {
        Lang::Id => branch.command_name(),
        Lang::En => branch.command_name_en(),
    };
    let name = TextComponent::text(label)
        .color_rgb(color)
        .bold(true)
        .italic(false);
    let source_text = if branch == Branch::Mastery {
        match lang {
            Lang::Id => format!(
                "Terbuka setelah memakai {} poin di cabang lain",
                cfg.mastery_unlock_page1
            ),
            Lang::En => format!(
                "Unlocks after spending {} points across other branches",
                cfg.mastery_unlock_page1
            ),
        }
    } else {
        branch_xp_source(branch, lang).to_string()
    };
    let mut lore = vec![
        plain_line(&source_text, TEXT_CREAM),
        plain_line(
            &format!(
                "{}: {unlocked}/{total} | {}: {spent}/{max}",
                tr(lang, "Node terbuka", "Unlocked"),
                tr(lang, "Poin", "Pts"),
            ),
            TEXT_MUTED,
        ),
        colored_bar(
            tr(lang, "Progres: ", "Progress: "),
            spent as u64,
            max as u64,
            12,
            color,
            &format!(" {spent}/{max}"),
        ),
    ];
    if pages > 1 {
        lore.push(plain_line(
            &format!("{pages} {}", tr(lang, "halaman", "pages")),
            TEXT_LOCKED,
        ));
    }
    if !is_header {
        lore.push(plain_line(
            &match lang {
                Lang::Id => format!("Klik untuk membuka pohon (/sk {cmd_name})."),
                Lang::En => format!("Click to open tree (/sk {cmd_name})."),
            },
            ACCENT_READY,
        ));
    }
    make_item(branch.header_icon(), 1, name, lore, spent > 0 || is_header).await
}

async fn skill_item(
    def: &SkillDef,
    skills: &PlayerSkills,
    available: u32,
    qualifying_spent: u32,
    cfg: &PluginConfig,
) -> ItemStack {
    let lang = cfg.lang;
    let rank = skills.rank(def.idx);
    let state = skills.node_state_with(def.idx, cfg.mastery_unlock_page1, cfg.mastery_unlock_page2);
    let min_spent = PlayerSkills::effective_min_total_spent(
        def,
        cfg.mastery_unlock_page1,
        cfg.mastery_unlock_page2,
    );
    let branch_color = branch_rgb(def.branch);
    let name = skill_name(def, lang);
    let dynamic_effect = has_chain_stat(def).then(|| {
        format_skill_effect_with(
            def,
            lang == Lang::En,
            cfg.vein_miner_max_chance_percent,
            cfg.tree_feller_max_chance_percent,
        )
    });
    let effect = dynamic_effect.as_deref().unwrap_or_else(|| skill_effect(def, lang));

    let (title_text, title_color, bold) = match state {
        NodeState::Maxed => (format!("{name} [{}]", tr(lang, "Penuh", "Max")), branch_color, true),
        NodeState::Locked => (
            format!("[{}] {name}", tr(lang, "Terkunci", "Locked")),
            TEXT_LOCKED,
            false,
        ),
        NodeState::Invested | NodeState::Available if available > 0 => (
            format!("{name} ({rank}/{})", def.max_rank),
            ACCENT_READY,
            true,
        ),
        NodeState::Invested | NodeState::Available => (
            format!("{name} ({rank}/{})", def.max_rank),
            TEXT_CREAM,
            false,
        ),
    };

    let status_line = match state {
        NodeState::Maxed => plain_line(
            tr(lang, "Tingkat penuh tercapai.", "Maximum rank reached."),
            branch_color,
        ),
        NodeState::Locked => {
            if min_spent > 0 && qualifying_spent < min_spent {
                plain_line(
                    &match lang {
                        Lang::Id => format!(
                            "Syarat: {min_spent} poin cabang lain terpakai ({qualifying_spent}/{min_spent})."
                        ),
                        Lang::En => format!(
                            "Requires {min_spent} points spent in other branches ({qualifying_spent}/{min_spent})."
                        ),
                    },
                    TEXT_LOCKED,
                )
            } else {
                plain_line(
                    &format!(
                        "{}: {} ({})",
                        tr(lang, "Syarat", "Requires"),
                        localized_req_label(&def.requires, lang),
                        tr(lang, "Tingkat 1", "Rank 1"),
                    ),
                    TEXT_LOCKED,
                )
            }
        }
        NodeState::Invested | NodeState::Available if available > 0 => plain_line(
            tr(
                lang,
                "Klik untuk naik tingkat (biaya: 1 poin).",
                "Click to upgrade (cost: 1 point).",
            ),
            ACCENT_READY,
        ),
        NodeState::Invested | NodeState::Available => plain_line(
            tr(
                lang,
                "Poin skill kosong. Cari XP untuk naik level.",
                "No skill points left. Earn XP to level up.",
            ),
            TEXT_MUTED,
        ),
    };

    let tier_label = match def.tier % 3 {
        1 => tr(lang, "Akar", "Starter"),
        2 => tr(lang, "Tengah", "Core"),
        _ => tr(lang, "Puncak", "Capstone"),
    };

    let lore = vec![
        plain_line(
            &format!("{} ({tier_label})", branch_label(def.branch, lang)),
            branch_color,
        ),
        plain_line(effect, TEXT_CREAM),
        colored_bar(
            tr(lang, "Tingkat: ", "Rank: "),
            rank as u64,
            def.max_rank as u64,
            10,
            branch_color,
            &format!(" {rank}/{}", def.max_rank),
        ),
        status_line,
    ];

    let icon = skill_icon_for_rank(def, rank);
    let count = rank.max(1).min(64) as u8;
    let glint = rank > 0;
    make_item(
        icon,
        count,
        TextComponent::text(&title_text)
            .color_rgb(title_color)
            .bold(bold)
            .italic(false),
        lore,
        glint,
    )
    .await
}

async fn ability_toggle_item(
    name_id: &str,
    name_en: &str,
    cmd_hint: &str,
    req_skill_id: &str,
    req_skill_en: &str,
    active_icon: &str,
    off_icon: &str,
    locked_icon: &str,
    server_enabled: bool,
    unlocked_limit: usize,
    chance_x10: u32,
    max_chance_pct: u32,
    player_enabled: bool,
    lang: Lang,
) -> ItemStack {
    let title_base = tr(lang, name_id, name_en);
    if !server_enabled {
        return make_item(
            locked_icon,
            1,
            plain_line(
                &format!("{title_base}: {}", tr(lang, "Dimatikan Server", "Server Off")),
                TEXT_LOCKED,
            ),
            vec![plain_line(
                tr(lang, "Dinonaktifkan di config.toml.", "Disabled in config.toml."),
                TEXT_MUTED,
            )],
            false,
        )
        .await;
    }
    if unlocked_limit == 0 {
        return make_item(
            locked_icon,
            1,
            plain_line(
                &format!("{title_base} [{}]", tr(lang, "Terkunci", "Locked")),
                TEXT_LOCKED,
            ),
            vec![plain_line(
                &format!(
                    "{}: {}",
                    tr(lang, "Buka node", "Unlock"),
                    tr(lang, req_skill_id, req_skill_en)
                ),
                TEXT_MUTED,
            )],
            false,
        )
        .await;
    }
    let (icon, state_label, color, glint) = if player_enabled {
        (active_icon, tr(lang, "Aktif", "On"), ACCENT_READY, true)
    } else {
        (off_icon, tr(lang, "Mati", "Off"), TEXT_MUTED, false)
    };
    make_item(
        icon,
        1,
        TextComponent::text(&format!("{title_base}: {state_label}"))
            .color_rgb(color)
            .bold(player_enabled)
            .italic(false),
        vec![
            plain_line(
                &format!(
                    "{}: {}/{max_chance_pct}%",
                    tr(lang, "Peluang aktif", "Trigger chance"),
                    format_pct_x10(chance_x10)
                ),
                ACCENT_READY,
            ),
            plain_line(
                &format!(
                    "{}: +{unlocked_limit} {}",
                    tr(lang, "Batas rantai jongkok", "Crouch chain limit"),
                    tr(lang, "blok", "blocks")
                ),
                TEXT_CREAM,
            ),
            plain_line(
                &format!(
                    "{} ({cmd_hint})",
                    tr(lang, "Klik untuk ubah", "Click to toggle")
                ),
                TEXT_LOCKED,
            ),
        ],
        glint,
    )
    .await
}

async fn page_nav_item(
    target_page: u8,
    total_pages: u8,
    item_key: &str,
    label_id: &str,
    label_en: &str,
    enabled: bool,
    lang: Lang,
) -> ItemStack {
    if !enabled {
        return pane("black_stained_glass_pane", " ").await;
    }
    let title = format!(
        "{} ({}/{total_pages})",
        tr(lang, label_id, label_en),
        target_page + 1
    );
    make_item(
        item_key,
        (target_page + 1).clamp(1, 64),
        TextComponent::text(&title)
            .color_rgb(ACCENT_READY)
            .bold(true)
            .italic(false),
        vec![plain_line(
            tr(lang, "Klik untuk berpindah halaman.", "Click to jump to this page."),
            TEXT_CREAM,
        )],
        false,
    )
    .await
}

pub async fn build_skill_slots(
    skills: &PlayerSkills,
    cfg: &PluginConfig,
    active_branch: Option<Branch>,
    page: u8,
    confirm_reset: bool,
) -> Vec<Option<ItemStack>> {
    let lang = cfg.lang;
    let mut slots: Vec<Option<ItemStack>> = (0..54).map(|_| None).collect();

    let black_pane = pane("black_stained_glass_pane", " ").await;
    let gray_pane = pane("gray_stained_glass_pane", " ").await;
    for slot in [
        1usize, 2, 3, 5, 6, 7, 9, 17, 18, 26, 27, 35, 36, 44, 48, 50, 51, 52,
    ] {
        slots[slot] = Some(black_pane.clone().await);
    }
    for slot in 10usize..=43 {
        if slots[slot].is_none() {
            slots[slot] = Some(gray_pane.clone().await);
        }
    }

    let totals = skills.compute_totals();
    let available = skills.available_points_with_ppl(
        cfg.starting_points,
        cfg.points_per_level,
        cfg.max_level,
        cfg.base_xp_per_level,
        cfg.xp_step_per_level,
    );
    let (level, _, _) =
        skills.xp_progress_with(cfg.max_level, cfg.base_xp_per_level, cfg.xp_step_per_level);
    let spent = skills.spent_points();
    let non_mastery_spent = skills.non_mastery_spent_points();
    let max_pts = skills.max_possible_points();
    let (total_unlocked, total_nodes) = skills.total_unlocked_count();

    let mut profile_lore = vec![
        plain_line(&format!("Level {level} | Total XP: {}", skills.xp), TEXT_CREAM),
        level_progress_line(skills, cfg, 14),
        plain_line(
            &format!(
                "{}: {available} | {}: {spent}",
                tr(lang, "Poin tersedia", "Available"),
                tr(lang, "Terpakai", "Spent"),
            ),
            if available > 0 { ACCENT_READY } else { TEXT_MUTED },
        ),
        plain_line(tr(lang, "Bonus aktif:", "Active bonuses:"), TEXT_MUTED),
    ];
    profile_lore.extend(active_bonus_summary_totals(
        skills,
        &totals,
        lang,
        cfg.vein_miner_base_limit,
        cfg.vein_miner_max_bonus,
        cfg.vein_miner_max_chance_percent,
        cfg.tree_feller_base_limit,
        cfg.tree_feller_max_bonus,
        cfg.tree_feller_max_chance_percent,
    ));
    slots[SLOT_PROFILE as usize] = Some(
        make_item(
            "writable_book",
            1,
            TextComponent::text(tr(lang, "Ringkasan Pemain", "Player Summary"))
                .color_rgb(ACCENT_READY)
                .bold(true)
                .italic(false),
            profile_lore,
            false,
        )
        .await,
    );

    let bar_status = if skills.show_bar {
        tr(lang, "Aktif", "On")
    } else {
        tr(lang, "Mati", "Off")
    };
    let bar_toggle_hint = plain_line(
        &format!(
            "{}: {bar_status} ({})",
            tr(lang, "Bar di atas hotbar", "Hotbar progress bar"),
            tr(lang, "klik untuk ubah", "click to toggle")
        ),
        TEXT_LOCKED,
    );
    let points_item = if available > 0 {
        make_item(
            "experience_bottle",
            available.min(64) as u8,
            TextComponent::text(&format!("{}: {available}", tr(lang, "Poin Skill", "Skill Points")))
                .color_rgb(ACCENT_READY)
                .bold(true)
                .italic(false),
            vec![
                plain_line(
                    tr(
                        lang,
                        "Klik node yang menyala untuk memakai 1 poin.",
                        "Click a highlighted node to spend 1 point.",
                    ),
                    TEXT_CREAM,
                ),
                level_progress_line(skills, cfg, 12),
                plain_line(
                    &format!(
                        "Level {level} | {}: {spent}",
                        tr(lang, "Total terpakai", "Spent")
                    ),
                    TEXT_MUTED,
                ),
                bar_toggle_hint,
            ],
            true,
        )
        .await
    } else {
        make_item(
            "glass_bottle",
            1,
            plain_line(tr(lang, "Poin Skill: 0", "Skill Points: 0"), TEXT_MUTED),
            vec![
                plain_line(
                    tr(
                        lang,
                        "Cari XP untuk naik level dan dapat poin.",
                        "Earn XP to level up and get points.",
                    ),
                    TEXT_CREAM,
                ),
                level_progress_line(skills, cfg, 12),
                bar_toggle_hint,
            ],
            false,
        )
        .await
    };
    slots[SLOT_POINTS as usize] = Some(points_item);

    slots[SLOT_VEIN_TOGGLE as usize] = Some(
        ability_toggle_item(
            "Vein Miner",
            "Vein Miner",
            "/sk vein",
            "Hasil Ore / Bonus Vein",
            "Mining Yield / Vein Bonus",
            "iron_pickaxe",
            "wooden_pickaxe",
            "raw_copper",
            cfg.vein_miner_enabled,
            totals.vein_miner_limit_with(cfg.vein_miner_base_limit, cfg.vein_miner_max_bonus),
            totals.vein_miner_chance_x10(cfg.vein_miner_max_chance_percent),
            cfg.vein_miner_max_chance_percent,
            skills.vein_enabled,
            lang,
        )
        .await,
    );

    slots[SLOT_FELLER_TOGGLE as usize] = Some(
        ability_toggle_item(
            "Tebang Tuntas",
            "Tree Feller",
            "/sk feller",
            "Hasil Kayu / Bonus Log",
            "Wood Yield / Log Bonus",
            "iron_axe",
            "wooden_axe",
            "oak_log",
            cfg.tree_feller_enabled,
            totals.tree_feller_limit_with(cfg.tree_feller_base_limit, cfg.tree_feller_max_bonus),
            totals.tree_feller_chance_x10(cfg.tree_feller_max_chance_percent),
            cfg.tree_feller_max_chance_percent,
            skills.feller_enabled,
            lang,
        )
        .await,
    );

    let (reset_name, reset_lore, reset_glint) = if spent == 0 {
        (
            plain_line(
                tr(lang, "Reset Pohon (Kosong)", "Reset Tree (Empty)"),
                TEXT_LOCKED,
            ),
            vec![plain_line(
                tr(lang, "Belum ada poin yang dipakai.", "No points spent yet."),
                TEXT_MUTED,
            )],
            false,
        )
    } else if confirm_reset {
        (
            TextComponent::text(tr(lang, "Konfirmasi Reset Pohon", "Confirm Tree Reset"))
                .color_rgb(WARN_BRICK)
                .bold(true)
                .italic(false),
            vec![
                plain_line(
                    &match lang {
                        Lang::Id => format!("Klik lagi untuk mengembalikan {spent} poin."),
                        Lang::En => format!("Click again to refund {spent} points."),
                    },
                    TEXT_CREAM,
                ),
                plain_line(
                    tr(
                        lang,
                        "Seluruh tingkat skill kembali ke 0.",
                        "All skill ranks will return to 0.",
                    ),
                    TEXT_MUTED,
                ),
            ],
            true,
        )
    } else {
        (
            plain_line(tr(lang, "Reset Pohon Skill", "Reset Skill Tree"), TEXT_CREAM),
            vec![
                plain_line(
                    &match lang {
                        Lang::Id => format!("Mengembalikan {spent} poin terpakai."),
                        Lang::En => format!("Refunds {spent} spent points."),
                    },
                    TEXT_MUTED,
                ),
                plain_line(
                    tr(
                        lang,
                        "Klik dua kali untuk konfirmasi.",
                        "Click twice to confirm.",
                    ),
                    TEXT_MUTED,
                ),
                plain_line(
                    &format!(
                        "{}: /sk reset <{}>",
                        tr(lang, "Satu cabang", "One branch"),
                        tr(lang, "cabang", "branch")
                    ),
                    TEXT_LOCKED,
                ),
            ],
            false,
        )
    };
    slots[SLOT_RESET as usize] =
        Some(make_item("grindstone", 1, reset_name, reset_lore, reset_glint).await);

    slots[SLOT_CLOSE as usize] = Some(
        make_item(
            "oak_door",
            1,
            plain_line(tr(lang, "Tutup Menu", "Close Menu"), TEXT_CREAM),
            vec![plain_line(
                tr(lang, "Atau tekan tombol Esc.", "Or press Esc."),
                TEXT_MUTED,
            )],
            false,
        )
        .await,
    );

    match active_branch {
        None => {
            slots[SLOT_HUB_HEADER as usize] = Some(
                make_item(
                    "lantern",
                    1,
                    TextComponent::text(tr(lang, "Pilih Cabang Skill", "Choose a Skill Branch"))
                        .color_rgb(ACCENT_READY)
                        .bold(true)
                        .italic(false),
                    vec![
                        plain_line(
                            tr(
                                lang,
                                "Klik ikon cabang di tengah untuk membuka pohonnya.",
                                "Click a branch icon below to open its skill tree.",
                            ),
                            TEXT_CREAM,
                        ),
                        plain_line(
                            &format!(
                                "{}: {total_unlocked}/{total_nodes} | {}: {spent}/{max_pts}",
                                tr(lang, "Node terbuka", "Unlocked"),
                                tr(lang, "Total poin", "Total pts"),
                            ),
                            TEXT_MUTED,
                        ),
                    ],
                    false,
                )
                .await,
            );

            for branch in Branch::ALL {
                slots[branch.hub_slot() as usize] =
                    Some(branch_card_item(branch, skills, cfg, false).await);
            }

            slots[SLOT_BRANCH_INFO as usize] = Some(
                make_item(
                    "compass",
                    1,
                    TextComponent::text(tr(lang, "Total Progres", "Overall Progress"))
                        .color_rgb(ACCENT_READY)
                        .bold(true)
                        .italic(false),
                    vec![
                        plain_line(
                            &format!(
                                "8 {} | {total_nodes} {}",
                                tr(lang, "cabang", "branches"),
                                tr(lang, "node", "nodes")
                            ),
                            TEXT_CREAM,
                        ),
                        colored_bar(
                            "Total: ",
                            spent as u64,
                            max_pts as u64,
                            12,
                            ACCENT_READY,
                            &format!(" {spent}/{max_pts} {}", tr(lang, "poin", "pts")),
                        ),
                        plain_line("/sk help | /sk top | /sk version", TEXT_LOCKED),
                        plain_line(
                            &format!("NXSkills v{} by JustSEMI", env!("CARGO_PKG_VERSION")),
                            TEXT_LOCKED,
                        ),
                    ],
                    false,
                )
                .await,
            );
        }
        Some(branch) => {
            let total_pages = branch.page_count();
            let safe_page = page.min(total_pages - 1);

            slots[SLOT_BACK_TO_HUB as usize] = Some(
                make_item(
                    "oak_sign",
                    1,
                    TextComponent::text(tr(lang, "Daftar Cabang", "All Branches"))
                        .color_rgb(ACCENT_READY)
                        .bold(true)
                        .italic(false),
                    vec![plain_line(
                        tr(
                            lang,
                            "Klik untuk kembali ke daftar cabang.",
                            "Click to return to the branch list.",
                        ),
                        TEXT_CREAM,
                    )],
                    false,
                )
                .await,
            );
            slots[SLOT_HUB_HEADER as usize] =
                Some(branch_card_item(branch, skills, cfg, true).await);

            let qualifying_spent = if branch == Branch::Mastery {
                non_mastery_spent
            } else {
                spent
            };
            for def in branch_page_skills(branch, safe_page) {
                slots[def.slot as usize] =
                    Some(skill_item(def, skills, available, qualifying_spent, cfg).await);
            }

            if total_pages > 1 {
                slots[SLOT_PREV_PAGE as usize] = Some(
                    page_nav_item(
                        safe_page.saturating_sub(1),
                        total_pages,
                        "arrow",
                        "Halaman Sebelumnya",
                        "Previous Page",
                        safe_page > 0,
                        lang,
                    )
                    .await,
                );
                slots[SLOT_NEXT_PAGE as usize] = Some(
                    page_nav_item(
                        (safe_page + 1).min(total_pages - 1),
                        total_pages,
                        "arrow",
                        "Halaman Berikutnya",
                        "Next Page",
                        safe_page + 1 < total_pages,
                        lang,
                    )
                    .await,
                );
            }
            if total_pages > 5 {
                slots[SLOT_JUMP_BACK as usize] = Some(
                    page_nav_item(
                        safe_page.saturating_sub(5),
                        total_pages,
                        "spectral_arrow",
                        "Lompat -5 Hal",
                        "Jump -5 Pages",
                        safe_page > 0,
                        lang,
                    )
                    .await,
                );
                slots[SLOT_JUMP_NEXT as usize] = Some(
                    page_nav_item(
                        (safe_page + 5).min(total_pages - 1),
                        total_pages,
                        "spectral_arrow",
                        "Lompat +5 Hal",
                        "Jump +5 Pages",
                        safe_page + 1 < total_pages,
                        lang,
                    )
                    .await,
                );
            }

            let (branch_spent, branch_max) = skills.branch_points(branch);
            let (branch_unlocked, branch_total) = skills.branch_unlocked_count(branch);
            let branch_cmd = match lang {
                Lang::Id => branch.command_name(),
                Lang::En => branch.command_name_en(),
            };
            let title_str = if total_pages > 1 {
                format!(
                    "{} {} ({}/{total_pages})",
                    tr(lang, "Progres", "Progress"),
                    branch_label(branch, lang),
                    safe_page + 1
                )
            } else {
                format!(
                    "{} {}",
                    tr(lang, "Progres", "Progress"),
                    branch_label(branch, lang)
                )
            };
            let shortcut_line = if total_pages > 1 {
                format!(
                    "{}: /sk {branch_cmd} [1-{total_pages}] | /sk help",
                    tr(lang, "Pintasan", "Shortcuts")
                )
            } else {
                format!(
                    "{}: /sk {branch_cmd} | /sk help",
                    tr(lang, "Pintasan", "Shortcuts")
                )
            };
            let info_source = if branch == Branch::Mastery {
                match lang {
                    Lang::Id => format!(
                        "Baris atas {} poin | bawah {} poin cabang lain",
                        cfg.mastery_unlock_page1, cfg.mastery_unlock_page2
                    ),
                    Lang::En => format!(
                        "Top row {} pts | bottom row {} pts in other branches",
                        cfg.mastery_unlock_page1, cfg.mastery_unlock_page2
                    ),
                }
            } else {
                branch_xp_source(branch, lang).to_string()
            };
            slots[SLOT_BRANCH_INFO as usize] = Some(
                make_item(
                    "compass",
                    1,
                    TextComponent::text(&title_str)
                        .color_rgb(branch_rgb(branch))
                        .bold(true)
                        .italic(false),
                    vec![
                        plain_line(&info_source, TEXT_CREAM),
                        plain_line(
                            &format!(
                                "{}: {branch_unlocked}/{branch_total}",
                                tr(lang, "Node terbuka", "Unlocked nodes")
                            ),
                            TEXT_MUTED,
                        ),
                        colored_bar(
                            tr(lang, "Cabang: ", "Branch: "),
                            branch_spent as u64,
                            branch_max as u64,
                            12,
                            branch_rgb(branch),
                            &format!(" {branch_spent}/{branch_max} {}", tr(lang, "poin", "pts")),
                        ),
                        plain_line(&shortcut_line, TEXT_LOCKED),
                        plain_line(
                            &format!("NXSkills v{} by JustSEMI", env!("CARGO_PKG_VERSION")),
                            TEXT_LOCKED,
                        ),
                    ],
                    false,
                )
                .await,
            );
        }
    }

    slots
}

pub async fn create_skill_gui(
    skills: &PlayerSkills,
    cfg: &PluginConfig,
    active_branch: Option<Branch>,
    page: u8,
    confirm_reset: bool,
) -> (Gui, Inventory) {
    // Fixed title lets subsequent clicks update slots in place without sending OpenScreen.
    let title = TextComponent::text(tr(cfg.lang, "NXSkills", "NXSkills"))
        .color_rgb(TITLE_CHARCOAL)
        .bold(true);

    let gui = Gui::new(Screen::Generic9x6, title);
    gui.set_allow_grab_items(false).await;
    gui.set_allow_put_items(false).await;

    let inv = gui.get_inventory().await;
    let slots = build_skill_slots(skills, cfg, active_branch, page, confirm_reset).await;
    inv.set_all_items(slots).await;
    (gui, inv)
}
