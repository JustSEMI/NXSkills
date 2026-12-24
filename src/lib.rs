mod config;
mod gui;
mod i18n;
mod skills;
mod storage;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use pumpkin_plugin_api::{
    Context, EntityType, EventHandler, EventPriority, EventRef, Inventory, ItemStack, ItemStackExt,
    Plugin, PluginMetadata, Result, Screen, Server, TextComponent,
    command::{
        Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs,
        StringType,
    },
    commands::CommandHandler,
    common::{BlockPos, GameMode, RgbColor},
    events::{
        BlockBreakEvent, BlockPlaceEvent, EntityDamageByEntityEvent, EntityDeathEvent,
        InventoryClickEvent, InventoryCloseEvent, PlayerDropItemEvent, PlayerExpChangeEvent,
        PlayerFishEvent, PlayerHarvestBlockEvent, PlayerItemConsumeEvent, PlayerItemHeldEvent,
        PlayerJoinEvent, PlayerLeaveEvent, PlayerRespawnEvent, PlayerSwapHandsEvent,
    },
    host::{
        command::Number,
        event::PlayerFishState,
        sounds::{Sound, SoundCategory},
    },
    particles::Particle,
    permission::{Permission, PermissionDefault, PermissionLevel},
    player::Player,
    register_plugin, scheduler,
    uuid::{self, Uuid},
    world,
};
use tracing::{info, warn};

use crate::config::{
    Lang, LeaderboardEntry, PluginConfig, SoundPreset, load_leaderboard, load_or_create_config,
    save_leaderboard, top_entries,
};
use crate::gui::{build_skill_slots, colored_bar, create_skill_gui};
use crate::i18n::{branch_label, skill_name, tr};
use crate::skills::{
    BlockDropKind, Branch, CONSUME_FIRST_CHECK_TICKS, CONSUME_MAX_POLLS,
    CONSUME_POLL_INTERVAL_TICKS, ConsumeEventOutcome, ConsumePollOutcome, PendingConsume,
    PlayerSkills, SLOT_BACK_TO_HUB, SLOT_CLOSE, SLOT_FELLER_TOGGLE, SLOT_JUMP_BACK,
    SLOT_JUMP_NEXT, SLOT_NEXT_PAGE, SLOT_POINTS, SLOT_PREV_PAGE, SLOT_RESET, SLOT_VEIN_TOGGLE,
    UpgradeError, XpSource, apply_consume_event, bonus_crop_drop, bonus_dig_drop, bonus_ore_drop,
    classify_block, evaluate_consume_poll, is_crop_mature, normalize_item_key, pick_from,
    reset_cooldown_remaining, should_proc_bonus_x10, skill_by_branch_page_slot, skill_def,
};
use crate::storage::{
    active_bonus_summary, apply_attributes, apply_axe_attributes, load_player_skills,
    save_player_skills,
};

type UuidKey = (u64, u64);
type BlockKey = (String, i32, i32, i32);

const PLUGIN_AUTHOR: &str = "JustSEMI";
const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PLUGIN_BUILD: u32 = 11;
const PERM_USE: &str = "nxskills:use";
const PERM_ADMIN: &str = "nxskills:admin";
const MAX_TRACKED_HITS: usize = 512;
const HIT_TTL_SECS: u64 = 30;
const MAX_PLACED_BLOCKS: usize = 4096;
// Skip at most 1 refresh cycle during flashes so vanilla's ~60-tick fade never leaves a blank gap.
const BAR_FLASH_SKIP_CYCLES: u8 = 1;

const COLOR_CREAM: RgbColor = RgbColor { r: 0xD9, g: 0xD2, b: 0xC5 };
const COLOR_ACCENT: RgbColor = RgbColor { r: 0xF2, g: 0xC9, b: 0x4C };
const COLOR_DONE: RgbColor = RgbColor { r: 0x7A, g: 0xC2, b: 0x6F };
const COLOR_MUTED: RgbColor = RgbColor { r: 0xA6, g: 0x9E, b: 0x92 };
const COLOR_WARN: RgbColor = RgbColor { r: 0xE0, g: 0x6C, b: 0x5A };
const LEVELUP_RULE: &str = "------------------------";

struct OpenMenuState {
    branch: Option<Branch>,
    page: u8,
    confirm_reset: bool,
    inv: Arc<Inventory>,
}

#[derive(Clone, Copy)]
struct BarSnapshot {
    lang: Lang,
    show_bar: bool,
    level: u32,
    max_level: u32,
    cur_xp: u64,
    next_xp: u64,
    total_xp: u64,
    xp_pct: u32,
    available_points: u32,
    skip_cycles: u8,
}

impl BarSnapshot {
    fn from_skills(skills: &PlayerSkills, cfg: &PluginConfig, skip_cycles: u8) -> Self {
        let (level, cur_xp, next_xp) =
            skills.xp_progress_with(cfg.max_level, cfg.base_xp_per_level, cfg.xp_step_per_level);
        Self {
            lang: cfg.lang,
            show_bar: skills.show_bar,
            level,
            max_level: cfg.max_level,
            cur_xp,
            next_xp,
            total_xp: skills.xp,
            xp_pct: skills.xp_percent_with(
                cfg.max_level,
                cfg.base_xp_per_level,
                cfg.xp_step_per_level,
            ),
            available_points: skills.available_points_with_ppl(
                cfg.starting_points,
                cfg.points_per_level,
                cfg.max_level,
                cfg.base_xp_per_level,
                cfg.xp_step_per_level,
            ),
            skip_cycles,
        }
    }
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn localized_req_list(reqs: &[usize], lang: Lang) -> String {
    let sep = tr(lang, " atau ", " or ");
    let names: Vec<&str> = reqs.iter().map(|id| skill_name(skill_def(*id), lang)).collect();
    names.join(sep)
}

struct PlacedBlockCache {
    order: VecDeque<BlockKey>,
    set: HashSet<BlockKey>,
}

impl PlacedBlockCache {
    fn new() -> Self {
        Self {
            order: VecDeque::new(),
            set: HashSet::new(),
        }
    }

    fn record(&mut self, key: BlockKey) {
        if self.set.contains(&key) {
            return;
        }
        if self.order.len() >= MAX_PLACED_BLOCKS
            && let Some(oldest) = self.order.pop_front()
        {
            self.set.remove(&oldest);
        }
        self.set.insert(key.clone());
        self.order.push_back(key);
    }

    fn take(&mut self, key: &BlockKey) -> bool {
        if !self.set.remove(key) {
            return false;
        }
        if let Some(idx) = self.order.iter().rposition(|k| k == key) {
            self.order.remove(idx);
        }
        true
    }

    fn contains(&self, key: &BlockKey) -> bool {
        self.set.contains(key)
    }
}

static CONFIG: LazyLock<Mutex<PluginConfig>> =
    LazyLock::new(|| Mutex::new(PluginConfig::default()));

static DATA_DIR: LazyLock<Mutex<Option<PathBuf>>> = LazyLock::new(|| Mutex::new(None));

static LEADERBOARD: LazyLock<Mutex<HashMap<String, LeaderboardEntry>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

static OPEN_MENUS: LazyLock<Mutex<HashMap<UuidKey, OpenMenuState>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

static LAST_BRANCH: LazyLock<Mutex<HashMap<UuidKey, Branch>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

static BAR_CACHE: LazyLock<Mutex<HashMap<UuidKey, BarSnapshot>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

static BAR_TASK_ID: LazyLock<Mutex<Option<u32>>> = LazyLock::new(|| Mutex::new(None));
static BAR_LOGGED_ONCE: AtomicBool = AtomicBool::new(false);
static DATA_DIR_WRITABLE: AtomicBool = AtomicBool::new(false);

// Tracks entity_id -> (last attacking player UUID, unix timestamp) because EntityDeathEvent carries no killer UUID.
static RECENT_HITS: LazyLock<Mutex<HashMap<i32, (Uuid, u64)>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

// FIFO cache blocks place-and-break XP farming without persisting every placed block to disk.
static PLACED_BLOCKS: LazyLock<Mutex<PlacedBlockCache>> =
    LazyLock::new(|| Mutex::new(PlacedBlockCache::new()));

// Re-entrancy guard while Vein Miner / Tree Feller breaks neighbor blocks via player.break_block.
static BREAK_CHAIN_GUARD: LazyLock<Mutex<HashSet<UuidKey>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));

// Pumpkin may emit PlayerItemConsumeEvent before a food stack actually shrinks; verify item loss.
static PENDING_CONSUMES: LazyLock<Mutex<HashMap<UuidKey, PendingConsume>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static NEXT_CONSUME_TOKEN: AtomicU64 = AtomicU64::new(1);

fn clear_pending_consume(key: &UuidKey) {
    if let Ok(mut pending) = PENDING_CONSUMES.lock() {
        pending.remove(key);
    }
}

async fn count_player_item(player: &Player, target_key: &str) -> u32 {
    let inv = player.get_inventory();
    let mut total = 0u32;
    for slot in inv.get_storage_contents() {
        if let Some(item) = slot
            && normalize_item_key(&item.get_registry_key().await) == target_key
        {
            total = total.saturating_add(u32::from(item.get_count().await));
        }
    }
    if let Some(item) = inv.get_off_hand()
        && normalize_item_key(&item.get_registry_key().await) == target_key
    {
        total = total.saturating_add(u32::from(item.get_count().await));
    }
    total
}

fn schedule_consume_poll(player_id: Uuid, token: u64, item_key: String, polls_left: u8, delay: u64) {
    scheduler::schedule_delayed_task(delay, move |server_ref| async move {
        let key = uuid_key(player_id);
        let Some(player) = server_ref.get_player_by_uuid(player_id) else {
            clear_pending_consume(&key);
            return;
        };
        let cfg = current_config();
        if (cfg.disable_in_creative && player.get_gamemode() == GameMode::Creative)
            || cfg.xp_consume_food == 0
        {
            clear_pending_consume(&key);
            return;
        }
        let after_count = count_player_item(&player, &item_key).await;
        let (outcome, rearm_token) = {
            let Ok(mut pending) = PENDING_CONSUMES.lock() else {
                return;
            };
            let outcome = evaluate_consume_poll(pending.get(&key), token, after_count, polls_left);
            let mut rearm_token = None;
            match outcome {
                ConsumePollOutcome::AwardAndClear | ConsumePollOutcome::ExpireAndClear => {
                    pending.remove(&key);
                }
                ConsumePollOutcome::AwardAndRearm => {
                    let next = NEXT_CONSUME_TOKEN.fetch_add(1, Ordering::Relaxed);
                    pending.insert(
                        key,
                        PendingConsume {
                            token: next,
                            item_key: item_key.clone(),
                            before_count: after_count,
                            saw_follow_up: false,
                        },
                    );
                    rearm_token = Some(next);
                }
                ConsumePollOutcome::Retry | ConsumePollOutcome::Stale => {}
            }
            (outcome, rearm_token)
        };
        match outcome {
            ConsumePollOutcome::AwardAndClear => {
                let _ = grant_xp(&server_ref, &player, Branch::Survival, cfg.xp_consume_food).await;
            }
            ConsumePollOutcome::AwardAndRearm => {
                let _ = grant_xp(&server_ref, &player, Branch::Survival, cfg.xp_consume_food).await;
                if let Some(next_token) = rearm_token {
                    schedule_consume_poll(
                        player_id,
                        next_token,
                        item_key,
                        CONSUME_MAX_POLLS,
                        CONSUME_FIRST_CHECK_TICKS,
                    );
                }
            }
            ConsumePollOutcome::Retry => {
                schedule_consume_poll(
                    player_id,
                    token,
                    item_key,
                    polls_left - 1,
                    CONSUME_POLL_INTERVAL_TICKS,
                );
            }
            ConsumePollOutcome::ExpireAndClear | ConsumePollOutcome::Stale => {}
        }
    });
}

fn current_config() -> PluginConfig {
    CONFIG.lock().map(|c| c.clone()).unwrap_or_default()
}

fn current_data_dir() -> Option<PathBuf> {
    DATA_DIR.lock().ok().and_then(|d| d.clone())
}

fn uuid_key(id: Uuid) -> UuidKey {
    (id.high, id.low)
}

fn rgb_text(text: &str, color: RgbColor) -> TextComponent {
    TextComponent::text(text).color_rgb(color).italic(false)
}

fn branch_color(branch: Branch) -> RgbColor {
    let (r, g, b) = branch.rgb();
    RgbColor { r, g, b }
}

fn last_branch_for(key: UuidKey) -> Branch {
    LAST_BRANCH
        .lock()
        .ok()
        .and_then(|map| map.get(&key).copied())
        .unwrap_or(Branch::Mining)
}

fn xp_for_source(cfg: &PluginConfig, source: XpSource) -> u64 {
    match source {
        XpSource::AncientDebris => cfg.xp_ancient_debris,
        XpSource::RareOre => cfg.xp_rare_ore,
        XpSource::GoldOre => cfg.xp_gold_ore,
        XpSource::MidOre => cfg.xp_mid_ore,
        XpSource::CommonOre => cfg.xp_common_ore,
        XpSource::Stone => cfg.xp_stone,
        XpSource::RichEarth => cfg.xp_rich_earth,
        XpSource::Earth => cfg.xp_earth,
        XpSource::Log => cfg.xp_log,
        XpSource::Leaves => cfg.xp_leaves,
        XpSource::Crop => cfg.xp_crop,
    }
}

fn play_sound_preset(player: &Player, preset: SoundPreset, volume: f32, pitch: f32) {
    let sound = match preset {
        SoundPreset::Levelup => Sound::EntityPlayerLevelup,
        SoundPreset::Challenge => Sound::UiToastChallengeComplete,
        SoundPreset::Chime => Sound::BlockAmethystBlockChime,
        SoundPreset::Orb => Sound::EntityExperienceOrbPickup,
        SoundPreset::None => return,
    };
    player.play_sound(sound, SoundCategory::Players, volume, pitch);
}

fn format_levelup_template(
    template: &str,
    old_level: u32,
    new_level: u32,
    gained_points: u32,
    available: u32,
    branch_name: &str,
) -> String {
    template
        .replace("{old_level}", &old_level.to_string())
        .replace("{level}", &new_level.to_string())
        .replace("{gained_points}", &gained_points.to_string())
        .replace("{points}", &available.to_string())
        .replace("{branch}", branch_name)
}

fn sync_leaderboard_entry(player: &Player, skills: &PlayerSkills, cfg: &PluginConfig, persist: bool) {
    if !cfg.leaderboard_enabled {
        return;
    }
    let uuid_str = uuid::to_string(player.get_id());
    let entry = LeaderboardEntry {
        uuid: uuid_str.clone(),
        name: player.get_name(),
        level: skills.level_with(cfg.max_level, cfg.base_xp_per_level, cfg.xp_step_per_level),
        xp: skills.xp,
        spent: skills.spent_points(),
    };
    let snapshot = if let Ok(mut board) = LEADERBOARD.lock() {
        board.insert(uuid_str, entry);
        persist.then(|| board.clone())
    } else {
        None
    };
    if DATA_DIR_WRITABLE.load(Ordering::Relaxed)
        && let (Some(dir), Some(data)) = (current_data_dir(), snapshot)
        && let Err(err) = save_leaderboard(&dir, &data)
    {
        DATA_DIR_WRITABLE.store(false, Ordering::Relaxed);
        warn!("{err}; disabling further leaderboard disk writes until /sk admin reload.");
    }
}

fn format_hotbar_bar(snap: &BarSnapshot, branch: Branch) -> TextComponent {
    let fill = branch_color(branch);
    let points_color = if snap.available_points > 0 {
        COLOR_ACCENT
    } else {
        COLOR_MUTED
    };
    let bar = if snap.level >= snap.max_level {
        colored_bar(
            &format!("Lv {} [{}] ", snap.level, tr(snap.lang, "Maks", "Max")),
            1,
            1,
            10,
            fill,
            &format!(" {} XP", snap.total_xp),
        )
    } else {
        colored_bar(
            &format!("Lv {} ", snap.level),
            snap.cur_xp,
            snap.next_xp,
            10,
            fill,
            &format!(" {}/{} ({}%)", snap.cur_xp, snap.next_xp, snap.xp_pct),
        )
    };
    bar.add_child(rgb_text("  |  ", COLOR_MUTED)).add_child(
        TextComponent::text(&format!(
            "{}: {}",
            tr(snap.lang, "Poin", "Pts"),
            snap.available_points
        ))
        .color_rgb(points_color)
            .bold(snap.available_points > 0)
            .italic(false),
    )
}

fn update_bar_cache(
    player: &Player,
    skills: &PlayerSkills,
    cfg: &PluginConfig,
    branch_hint: Option<Branch>,
    skip: u8,
) {
    let key = uuid_key(player.get_id());
    let branch = if let Some(hint) = branch_hint {
        if let Ok(mut last) = LAST_BRANCH.lock() {
            last.insert(key, hint);
        }
        hint
    } else {
        last_branch_for(key)
    };
    let snap = BarSnapshot::from_skills(skills, cfg, skip);
    if let Ok(mut cache) = BAR_CACHE.lock() {
        cache.insert(key, snap);
    }
    if skip == 0 {
        if snap.show_bar {
            player.send_system_message(format_hotbar_bar(&snap, branch), true);
        } else {
            player.send_system_message(TextComponent::text(""), true);
        }
    }
}

fn mark_flash(
    player: &Player,
    skills: &PlayerSkills,
    cfg: &PluginConfig,
    branch_hint: Option<Branch>,
    msg: TextComponent,
) {
    update_bar_cache(player, skills, cfg, branch_hint, BAR_FLASH_SKIP_CYCLES);
    player.send_system_message(msg, true);
}

fn start_actionbar_task(refresh_ticks: u64) {
    let period = refresh_ticks.clamp(10, 100);
    let task_id =
        scheduler::schedule_repeating_task(20, period, |server| async move {
            let players = server.get_all_players();
            if players.is_empty() {
                if let Ok(mut cache) = BAR_CACHE.lock() {
                    cache.clear();
                }
                return;
            }

            let mut online_keys = HashSet::with_capacity(players.len());
            let mut missing = Vec::new();
            let mut to_draw = Vec::new();

            if let Ok(mut cache) = BAR_CACHE.lock() {
                for player in &players {
                    let key = uuid_key(player.get_id());
                    online_keys.insert(key);
                    match cache.get_mut(&key) {
                        Some(snap) => {
                            if !snap.show_bar {
                                continue;
                            }
                            if snap.skip_cycles > 0 {
                                snap.skip_cycles -= 1;
                                continue;
                            }
                            to_draw.push((key, *snap));
                        }
                        None => missing.push(player.get_id()),
                    }
                }
                cache.retain(|k, _| online_keys.contains(k));
            }

            // Re-hydrate online players if cache missed them (e.g. join timing or reload).
            for uuid in missing {
                if let Some(player) = server.get_player_by_uuid(uuid) {
                    let cfg = current_config();
                    let skills = load_player_skills(&player, cfg.hotbar_bar_default).await;
                    update_bar_cache(&player, &skills, &cfg, None, 0);
                }
            }

            for (key, snap) in to_draw {
                let uuid = Uuid {
                    high: key.0,
                    low: key.1,
                };
                if let Some(player) = server.get_player_by_uuid(uuid) {
                    if !BAR_LOGGED_ONCE.swap(true, Ordering::Relaxed) {
                        info!(
                            "NXSkills hotbar overlay tick active (sending to {}).",
                            player.get_name()
                        );
                    }
                    player.send_system_message(format_hotbar_bar(&snap, last_branch_for(key)), true);
                }
            }
        });
    if let Ok(mut slot) = BAR_TASK_ID.lock() {
        *slot = Some(task_id);
    }
}

async fn open_menu(
    player: &Player,
    skills: &PlayerSkills,
    cfg: &PluginConfig,
    branch: Option<Branch>,
    page: u8,
    confirm_reset: bool,
) {
    let key = uuid_key(player.get_id());
    let safe_page = branch.map_or(0, |b| page.min(b.page_count() - 1));
    if let (Some(b), Ok(mut last)) = (branch, LAST_BRANCH.lock()) {
        last.insert(key, b);
    }

    let (gui, inv) = create_skill_gui(skills, cfg, branch, safe_page, confirm_reset).await;
    if let Ok(mut menus) = OPEN_MENUS.lock() {
        menus.insert(
            key,
            OpenMenuState {
                branch,
                page: safe_page,
                confirm_reset,
                inv: Arc::new(inv),
            },
        );
    }

    player.open_gui(gui).await;
}

async fn refresh_menu(
    player: &Player,
    skills: &PlayerSkills,
    cfg: &PluginConfig,
    branch: Option<Branch>,
    page: u8,
    confirm_reset: bool,
) {
    let key = uuid_key(player.get_id());
    let safe_page = branch.map_or(0, |b| page.min(b.page_count() - 1));
    let inv = {
        let Ok(mut menus) = OPEN_MENUS.lock() else {
            return;
        };
        let Some(state) = menus.get_mut(&key) else {
            drop(menus);
            open_menu(player, skills, cfg, branch, safe_page, confirm_reset).await;
            return;
        };
        state.branch = branch;
        state.page = safe_page;
        state.confirm_reset = confirm_reset;
        Arc::clone(&state.inv)
    };

    if let (Some(b), Ok(mut last)) = (branch, LAST_BRANCH.lock()) {
        last.insert(key, b);
    }

    // Update the existing container inventory instead of reopening the window so the cursor stays put.
    let slots = build_skill_slots(skills, cfg, branch, safe_page, confirm_reset).await;
    inv.set_all_items(slots).await;
    player.get_inventory().sync();
}

fn send_levelup_notification(
    server_ref: &Server,
    player: &Player,
    cfg: &PluginConfig,
    branch: Branch,
    old_level: u32,
    new_level: u32,
    gained_pts: u32,
    available: u32,
) {
    let is_milestone = cfg.is_milestone_level(old_level, new_level);
    let b_label = branch_label(branch, cfg.lang);
    let b_color = branch_color(branch);
    let pt_word = if gained_pts == 1 {
        tr(cfg.lang, "poin skill", "skill point")
    } else {
        tr(cfg.lang, "poin skill", "skill points")
    };
    let pts_short = tr(cfg.lang, "poin", "pts");

    let sound = if is_milestone {
        cfg.levelup_milestone_sound
    } else {
        cfg.levelup_sound
    };
    play_sound_preset(player, sound, if is_milestone { 0.95 } else { 0.85 }, 1.0);

    if cfg.levelup_particles {
        let pos = player.get_position();
        let center = (pos.0, pos.1 + 1.0, pos.2);
        if is_milestone {
            player.spawn_particles(Particle::HappyVillager, center, 20, (0.6, 0.6, 0.6), 0.06);
            player.spawn_particles(Particle::Firework, center, 8, (0.4, 0.5, 0.4), 0.12);
            player.spawn_particles(Particle::TotemOfUndying, center, 8, (0.45, 0.5, 0.45), 0.1);
        } else {
            player.spawn_particles(Particle::HappyVillager, center, 14, (0.45, 0.5, 0.45), 0.05);
            player.spawn_particles(Particle::Enchant, (pos.0, pos.1 + 1.2, pos.2), 10, (0.45, 0.4, 0.45), 0.15);
        }
    }

    if cfg.levelup_title {
        let title_str = if !cfg.custom_levelup_title.is_empty() {
            format_levelup_template(
                &cfg.custom_levelup_title,
                old_level,
                new_level,
                gained_pts,
                available,
                b_label,
            )
        } else if is_milestone {
            format!("MILESTONE LV {new_level}!")
        } else {
            tr(cfg.lang, "NAIK LEVEL!", "LEVEL UP!").to_string()
        };

        let subtitle_comp = if !cfg.custom_levelup_subtitle.is_empty() {
            let sub = format_levelup_template(
                &cfg.custom_levelup_subtitle,
                old_level,
                new_level,
                gained_pts,
                available,
                b_label,
            );
            rgb_text(&sub, COLOR_CREAM)
        } else {
            rgb_text(&format!("Lv {old_level} -> {new_level}"), COLOR_CREAM)
                .add_child(rgb_text("  |  ", COLOR_MUTED))
                .add_child(
                    TextComponent::text(&format!("+{gained_pts} {pts_short}"))
                        .color_rgb(COLOR_DONE)
                        .bold(true)
                        .italic(false),
                )
                .add_child(rgb_text("  |  ", COLOR_MUTED))
                .add_child(rgb_text("/sk", COLOR_ACCENT))
        };

        player.send_title_animation(
            cfg.levelup_title_fade_in_ticks,
            cfg.levelup_title_stay_ticks,
            cfg.levelup_title_fade_out_ticks,
        );
        player.show_subtitle(subtitle_comp);
        player.show_title(
            TextComponent::text(&title_str)
                .color_rgb(COLOR_ACCENT)
                .bold(true)
                .italic(false),
        );
    }

    if cfg.levelup_chat {
        let header_word = if is_milestone {
            tr(cfg.lang, "MILESTONE!", "MILESTONE!")
        } else {
            tr(cfg.lang, "NAIK LEVEL!", "LEVEL UP!")
        };
        let line1 = TextComponent::text(&format!("{header_word} "))
            .color_rgb(COLOR_ACCENT)
            .bold(true)
            .italic(false)
            .add_child(rgb_text(&format!("Lv {old_level} -> {new_level}"), COLOR_CREAM))
            .add_child(
                TextComponent::text(&format!("  (+{gained_pts} {pt_word})"))
                    .color_rgb(COLOR_DONE)
                    .bold(true)
                    .italic(false),
            );
        let line2 = rgb_text(tr(cfg.lang, "Sumber: ", "Source: "), COLOR_MUTED)
            .add_child(rgb_text(b_label, b_color))
            .add_child(rgb_text(
                tr(cfg.lang, "  |  Tersedia: ", "  |  Available: "),
                COLOR_MUTED,
            ))
            .add_child(
                TextComponent::text(&format!("{available} {pts_short}"))
                    .color_rgb(COLOR_ACCENT)
                    .bold(true)
                    .italic(false),
            );
        let line3 = rgb_text(
            tr(
                cfg.lang,
                "Buka /sk untuk memakai poin skill.",
                "Open /sk to spend your skill points.",
            ),
            COLOR_CREAM,
        );
        player.send_system_message(rgb_text(LEVELUP_RULE, COLOR_MUTED), false);
        player.send_system_message(line1, false);
        player.send_system_message(line2, false);
        player.send_system_message(line3, false);
        player.send_system_message(rgb_text(LEVELUP_RULE, COLOR_MUTED), false);
    }

    if is_milestone && cfg.levelup_broadcast_milestones {
        let name = player.get_name();
        let self_id = uuid_key(player.get_id());
        let mid_text = tr(cfg.lang, " mencapai Level Skill ", " reached Skill Level ");
        for other in server_ref.get_all_players() {
            if uuid_key(other.get_id()) != self_id {
                let notice = TextComponent::text(&name)
                    .color_rgb(COLOR_ACCENT)
                    .bold(true)
                    .italic(false)
                    .add_child(rgb_text(mid_text, COLOR_MUTED))
                    .add_child(
                        TextComponent::text(&format!("{new_level}!"))
                            .color_rgb(COLOR_CREAM)
                            .bold(true)
                            .italic(false),
                    );
                other.send_system_message(notice, false);
            }
        }
    }
}

async fn grant_xp_loaded(
    server_ref: &Server,
    player: &Player,
    branch: Branch,
    base_xp: u64,
    mut skills: PlayerSkills,
    cfg: PluginConfig,
) -> (PlayerSkills, PluginConfig) {
    let xp_mult = cfg.combined_xp_percent(branch.command_name_en());
    let gained = skills.scaled_xp_with(branch, base_xp, xp_mult);
    let old_level = skills.level_with(cfg.max_level, cfg.base_xp_per_level, cfg.xp_step_per_level);
    let leveled_up = skills.add_xp_with(
        gained,
        cfg.max_level,
        cfg.base_xp_per_level,
        cfg.xp_step_per_level,
    );
    save_player_skills(player, &skills).await;
    sync_leaderboard_entry(player, &skills, &cfg, leveled_up.is_some());

    let snap = BarSnapshot::from_skills(&skills, &cfg, BAR_FLASH_SKIP_CYCLES);
    if let Some(new_level) = leveled_up {
        let levels_gained = new_level.saturating_sub(old_level);
        let gained_pts = levels_gained.saturating_mul(cfg.points_per_level);
        let available = skills.available_points_with_ppl(
            cfg.starting_points,
            cfg.points_per_level,
            cfg.max_level,
            cfg.base_xp_per_level,
            cfg.xp_step_per_level,
        );
        send_levelup_notification(
            server_ref,
            player,
            &cfg,
            branch,
            old_level,
            new_level,
            gained_pts,
            available,
        );
        if cfg.levelup_overlay {
            let short = TextComponent::text(&format!(
                "{} Lv {old_level} -> {new_level} (+{gained_pts}) | {available} {} (/sk)",
                tr(cfg.lang, "NAIK LEVEL!", "LEVEL UP!"),
                tr(cfg.lang, "poin", "pts")
            ))
            .color_rgb(COLOR_ACCENT)
            .bold(true)
            .italic(false);
            mark_flash(player, &skills, &cfg, Some(branch), short);
        } else {
            update_bar_cache(player, &skills, &cfg, Some(branch), 0);
        }
    } else if skills.show_bar {
        let popup = rgb_text(
            &format!("+{gained} XP {}  |  ", branch_label(branch, cfg.lang)),
            branch_color(branch),
        )
        .add_child(format_hotbar_bar(&snap, branch));
        mark_flash(player, &skills, &cfg, Some(branch), popup);
    } else {
        update_bar_cache(player, &skills, &cfg, Some(branch), 0);
    }

    (skills, cfg)
}

async fn grant_xp(
    server_ref: &Server,
    player: &Player,
    branch: Branch,
    base_xp: u64,
) -> (PlayerSkills, PluginConfig) {
    let cfg = current_config();
    let skills = load_player_skills(player, cfg.hotbar_bar_default).await;
    grant_xp_loaded(server_ref, player, branch, base_xp, skills, cfg).await
}

fn find_online_player_by_name(server: &Server, target_name: &str) -> Option<Player> {
    server
        .get_all_players()
        .into_iter()
        .find(|p| p.get_name().eq_ignore_ascii_case(target_name))
}

async fn is_axe_item(item: &ItemStack) -> bool {
    if item.has_tag("minecraft:axes".to_string()).await {
        return true;
    }
    normalize_item_key(&item.get_registry_key().await).ends_with("_axe")
}

async fn is_holding_axe(player: &Player) -> bool {
    match player.get_inventory().get_main_hand() {
        Some(item) => is_axe_item(&item).await,
        None => false,
    }
}

async fn is_pickaxe_for_block(player: &Player, block_name: &str) -> bool {
    let Some(item) = player.get_inventory().get_main_hand() else {
        return false;
    };
    let is_pickaxe = item.has_tag("minecraft:pickaxes".to_string()).await
        || normalize_item_key(&item.get_registry_key().await).ends_with("_pickaxe");
    if !is_pickaxe {
        return false;
    }
    let qualified = if block_name.contains(':') {
        block_name.to_string()
    } else {
        format!("minecraft:{block_name}")
    };
    item.is_correct_for_drops(qualified).await
}

async fn sync_player_attributes(player: &Player, skills: &PlayerSkills) {
    apply_attributes(player, skills);
    apply_axe_attributes(player, skills, is_holding_axe(player).await);
}

fn is_hostile_mob(entity_type: EntityType) -> bool {
    matches!(
        entity_type,
        EntityType::Blaze
            | EntityType::Bogged
            | EntityType::Breeze
            | EntityType::CaveSpider
            | EntityType::Creaking
            | EntityType::Creeper
            | EntityType::Drowned
            | EntityType::ElderGuardian
            | EntityType::EnderDragon
            | EntityType::Enderman
            | EntityType::Endermite
            | EntityType::Evoker
            | EntityType::Frostbite
            | EntityType::Ghast
            | EntityType::Giant
            | EntityType::Guardian
            | EntityType::Hoglin
            | EntityType::Husk
            | EntityType::Illusioner
            | EntityType::MagmaCube
            | EntityType::Parched
            | EntityType::Phantom
            | EntityType::Piglin
            | EntityType::PiglinBrute
            | EntityType::Pillager
            | EntityType::Ravager
            | EntityType::Shulker
            | EntityType::Silverfish
            | EntityType::Skeleton
            | EntityType::Slime
            | EntityType::Spider
            | EntityType::Stray
            | EntityType::SulfurCube
            | EntityType::Vex
            | EntityType::Vindicator
            | EntityType::Warden
            | EntityType::Witch
            | EntityType::Wither
            | EntityType::WitherSkeleton
            | EntityType::Zoglin
            | EntityType::Zombie
            | EntityType::ZombieVillager
            | EntityType::ZombifiedPiglin
    )
}

fn record_hit(entity_id: i32, attacker: Uuid) {
    let now = now_unix_secs();
    let Ok(mut hits) = RECENT_HITS.lock() else {
        return;
    };
    hits.retain(|_, (_, ts)| now.saturating_sub(*ts) <= HIT_TTL_SECS);
    if hits.len() >= MAX_TRACKED_HITS && !hits.contains_key(&entity_id) {
        if let Some(oldest_id) = hits
            .iter()
            .min_by_key(|(_, (_, ts))| *ts)
            .map(|(&id, _)| id)
        {
            hits.remove(&oldest_id);
        }
    }
    hits.insert(entity_id, (attacker, now));
}

fn take_hit(entity_id: i32) -> Option<Uuid> {
    let now = now_unix_secs();
    let (attacker, ts) = RECENT_HITS.lock().ok()?.remove(&entity_id)?;
    (now.saturating_sub(ts) <= HIT_TTL_SECS).then_some(attacker)
}

fn collect_vein_positions(
    world_ref: &world::World,
    world_id: &str,
    origin: BlockPos,
    target_block: &str,
    limit: usize,
) -> Vec<BlockPos> {
    let target_clean = target_block.strip_prefix("minecraft:").unwrap_or(target_block);
    let mut visited = HashSet::new();
    let mut queue = VecDeque::new();
    let mut result = Vec::new();
    visited.insert((origin.x, origin.y, origin.z));
    queue.push_back(origin);

    const DIRS: [(i32, i32, i32); 6] = [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ];

    while let Some(pos) = queue.pop_front() {
        if result.len() >= limit {
            break;
        }
        for (dx, dy, dz) in DIRS {
            let next = BlockPos {
                x: pos.x + dx,
                y: pos.y + dy,
                z: pos.z + dz,
            };
            if !visited.insert((next.x, next.y, next.z)) {
                continue;
            }
            let block_key = (world_id.to_string(), next.x, next.y, next.z);
            if PLACED_BLOCKS.lock().ok().is_some_and(|c| c.contains(&block_key)) {
                continue;
            }
            let name = world_ref.get_block(next).name;
            let clean = name.strip_prefix("minecraft:").unwrap_or(&name);
            if clean == target_clean {
                result.push(next);
                queue.push_back(next);
                if result.len() >= limit {
                    break;
                }
            }
        }
    }
    result
}

fn collect_tree_positions(
    world_ref: &world::World,
    world_id: &str,
    origin: BlockPos,
    target_block: &str,
    limit: usize,
) -> Vec<BlockPos> {
    let target_clean = target_block.strip_prefix("minecraft:").unwrap_or(target_block);
    let mut visited = HashSet::new();
    let mut queue = VecDeque::new();
    let mut result = Vec::new();
    visited.insert((origin.x, origin.y, origin.z));
    queue.push_back(origin);

    while let Some(pos) = queue.pop_front() {
        if result.len() >= limit {
            break;
        }
        for dy in 0..=1 {
            for dx in -1..=1 {
                for dz in -1..=1 {
                    if dx == 0 && dy == 0 && dz == 0 {
                        continue;
                    }
                    let next = BlockPos {
                        x: pos.x + dx,
                        y: pos.y + dy,
                        z: pos.z + dz,
                    };
                    if (next.y - origin.y) > 14
                        || (next.x - origin.x).abs() > 3
                        || (next.z - origin.z).abs() > 3
                    {
                        continue;
                    }
                    if !visited.insert((next.x, next.y, next.z)) {
                        continue;
                    }
                    let block_key = (world_id.to_string(), next.x, next.y, next.z);
                    if PLACED_BLOCKS.lock().ok().is_some_and(|c| c.contains(&block_key)) {
                        continue;
                    }
                    let name = world_ref.get_block(next).name;
                    let clean = name.strip_prefix("minecraft:").unwrap_or(&name);
                    if clean == target_clean {
                        result.push(next);
                        queue.push_back(next);
                        if result.len() >= limit {
                            return result;
                        }
                    }
                }
            }
        }
    }
    result
}

async fn break_chain_blocks(player: &Player, positions: Vec<BlockPos>) -> Vec<BlockPos> {
    if positions.is_empty() {
        return Vec::new();
    }
    let key = uuid_key(player.get_id());
    if let Ok(mut guard) = BREAK_CHAIN_GUARD.lock() {
        if !guard.insert(key) {
            return Vec::new();
        }
    } else {
        return Vec::new();
    }

    let mut broken = Vec::new();
    for pos in positions {
        if player.break_block(pos).await {
            broken.push(pos);
        }
    }

    if let Ok(mut guard) = BREAK_CHAIN_GUARD.lock() {
        guard.remove(&key);
    }
    broken
}

struct SkillsOpenCmd {
    branch_override: Option<Branch>,
    use_page_arg: bool,
}

impl CommandHandler for SkillsOpenCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            let lang = current_config().lang;
            sender.send_error(rgb_text(
                tr(
                    lang,
                    "Perintah /sk hanya bisa dibuka oleh pemain.",
                    "Only players can open /sk.",
                ),
                COLOR_WARN,
            ));
            return Ok(0);
        };
        let cfg = current_config();
        let page = if self.use_page_arg {
            match args.get_value("page") {
                Arg::Num(Ok(Number::Int32(n))) if n >= 1 => (n as u8).saturating_sub(1),
                Arg::Num(Ok(Number::Int64(n))) if n >= 1 => (n as u8).saturating_sub(1),
                _ => 0,
            }
        } else {
            0
        };
        let skills = load_player_skills(&player, cfg.hotbar_bar_default).await;
        sync_player_attributes(&player, &skills).await;
        update_bar_cache(&player, &skills, &cfg, self.branch_override, 0);
        open_menu(&player, &skills, &cfg, self.branch_override, page, false).await;
        Ok(1)
    }
}

struct SkillsVersionCmd;

impl CommandHandler for SkillsVersionCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let lang = current_config().lang;
        sender.send_message(
            TextComponent::text(&format!("NXSkills v{PLUGIN_VERSION} (build {PLUGIN_BUILD})"))
                .color_rgb(COLOR_ACCENT)
                .bold(true)
                .italic(false)
                .add_child(rgb_text(&format!(" by {PLUGIN_AUTHOR}"), COLOR_CREAM)),
        );
        sender.send_message(rgb_text(
            tr(
                lang,
                "8 cabang, 80 node (100 poin/cabang, 800 maks) | Pumpkin 0.3.0 (Minecraft 26.4-26.70)",
                "8 branches, 80 nodes (100 pts/branch, 800 max) | Pumpkin 0.3.0 (Minecraft 26.4-26.70)",
            ),
            COLOR_MUTED,
        ));
        sender.send_message(rgb_text(
            tr(
                lang,
                "Ketik /sk help untuk daftar perintah.",
                "Run /nxskills help for available commands.",
            ),
            COLOR_MUTED,
        ));
        Ok(1)
    }
}

struct SkillsHelpCmd;

impl CommandHandler for SkillsHelpCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let lang = current_config().lang;
        sender.send_message(
            TextComponent::text(&format!(
                "{} NXSkills v{PLUGIN_VERSION} by {PLUGIN_AUTHOR}",
                tr(lang, "Perintah", "Commands:")
            ))
            .color_rgb(COLOR_ACCENT)
            .bold(true)
            .italic(false),
        );
        let entries = match lang {
            Lang::Id => [
                "/nxskills : buka menu Pohon Skill",
                "/nxskills help : tampilkan bantuan perintah",
                "/nxskills <cabang> : buka cabang (ID atau EN, mis. tambang / mining)",
                "/nxskills bar : tampilkan/sembunyikan bar level di atas hotbar",
                "/nxskills vein : aktifkan/matikan Vein Miner saat jongkok",
                "/nxskills feller : aktifkan/matikan Tebang Tuntas saat jongkok",
                "/nxskills top : lihat 10 pemain level tertinggi",
                "/nxskills info : ringkasan level dan bonus aktif",
                "/nxskills reset [cabang|all] : kembalikan poin satu cabang atau semua",
                "/nxskills version : info versi dan pembuat plugin",
                "Alias: /sk, /skills, /skill, /skilltree",
            ],
            Lang::En => [
                "/nxskills : open the skill tree menu",
                "/nxskills help : show command help",
                "/nxskills <branch> : open a branch (EN or ID, e.g. mining / tambang)",
                "/nxskills bar : toggle the hotbar progress bar",
                "/nxskills vein : toggle crouch Vein Miner",
                "/nxskills feller : toggle crouch Tree Feller",
                "/nxskills top : show the top 10 players by level",
                "/nxskills info : show level progress and active bonuses",
                "/nxskills reset [branch|all] : refund one branch or all skill points",
                "/nxskills version : show plugin version and author",
                "Aliases: /sk, /skills, /skill, /skilltree",
            ],
        };
        for line in entries {
            sender.send_message(rgb_text(line, COLOR_CREAM));
        }
        if sender.is_console() || sender.has_permission(PERM_ADMIN.to_string()).await {
            let admin_lines = match lang {
                Lang::Id => [
                    "/nxskills admin grant <nama> <1-50> : tambah poin bonus (OP)",
                    "/nxskills admin addxp <nama> <1-50000> [cabang] : tambah XP (OP)",
                    "/nxskills admin reset <nama> : reset skill pemain (OP)",
                    "/nxskills admin reload : muat ulang config.toml (OP)",
                ],
                Lang::En => [
                    "/nxskills admin grant <player> <1-50> : grant bonus points (OP)",
                    "/nxskills admin addxp <player> <1-50000> [branch] : grant XP (OP)",
                    "/nxskills admin reset <player> : reset a player's skills (OP)",
                    "/nxskills admin reload : reload config.toml (OP)",
                ],
            };
            for line in admin_lines {
                sender.send_message(rgb_text(line, COLOR_MUTED));
            }
        }
        Ok(1)
    }
}

struct SkillsTopCmd;

impl CommandHandler for SkillsTopCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let lang = current_config().lang;
        let rows = LEADERBOARD
            .lock()
            .ok()
            .map(|board| top_entries(&board, 10))
            .unwrap_or_default();

        if rows.is_empty() {
            sender.send_message(rgb_text(
                tr(
                    lang,
                    "Belum ada data peringkat. Mulai bermain untuk masuk daftar.",
                    "No leaderboard entries yet. Start playing to appear here.",
                ),
                COLOR_MUTED,
            ));
            return Ok(0);
        }

        sender.send_message(
            TextComponent::text(tr(
                lang,
                "Peringkat Pohon Skill (Top 10)",
                "Skill Tree Leaderboard (Top 10)",
            ))
            .color_rgb(COLOR_ACCENT)
            .bold(true)
            .italic(false),
        );
        for (idx, row) in rows.iter().enumerate() {
            let line = format!(
                "#{} {} | Level {} | {} XP | {} {}",
                idx + 1,
                row.name,
                row.level,
                row.xp,
                row.spent,
                tr(lang, "poin terpakai", "pts spent"),
            );
            sender.send_message(rgb_text(
                &line,
                if idx == 0 { COLOR_ACCENT } else { COLOR_CREAM },
            ));
        }
        Ok(1)
    }
}

struct SkillsInfoCmd;

impl CommandHandler for SkillsInfoCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let cfg = current_config();
        let Some(player) = sender.as_player() else {
            sender.send_error(rgb_text(
                tr(
                    cfg.lang,
                    "Perintah /sk info hanya untuk pemain.",
                    "Only players can use /sk info.",
                ),
                COLOR_WARN,
            ));
            return Ok(0);
        };
        let skills = load_player_skills(&player, cfg.hotbar_bar_default).await;
        let branch = last_branch_for(uuid_key(player.get_id()));
        let snap = BarSnapshot::from_skills(&skills, &cfg, 0);
        sender.send_message(format_hotbar_bar(&snap, branch));
        for line in active_bonus_summary(
            &skills,
            cfg.lang,
            cfg.vein_miner_base_limit,
            cfg.vein_miner_max_bonus,
            cfg.vein_miner_max_chance_percent,
            cfg.tree_feller_base_limit,
            cfg.tree_feller_max_bonus,
            cfg.tree_feller_max_chance_percent,
        ) {
            sender.send_message(line);
        }
        Ok(1)
    }
}

struct SkillsBarToggleCmd;

impl CommandHandler for SkillsBarToggleCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let cfg = current_config();
        let Some(player) = sender.as_player() else {
            sender.send_error(rgb_text(
                tr(
                    cfg.lang,
                    "Perintah /sk bar hanya untuk pemain.",
                    "Only players can use /sk bar.",
                ),
                COLOR_WARN,
            ));
            return Ok(0);
        };
        let mut skills = load_player_skills(&player, cfg.hotbar_bar_default).await;
        skills.show_bar = !skills.show_bar;
        save_player_skills(&player, &skills).await;
        update_bar_cache(&player, &skills, &cfg, None, 0);
        let msg = match (cfg.lang, skills.show_bar) {
            (Lang::Id, true) => "Progress bar Pohon Skill ditampilkan di atas hotbar.",
            (Lang::Id, false) => "Progress bar Pohon Skill disembunyikan.",
            (Lang::En, true) => "Skill tree progress bar shown above hotbar.",
            (Lang::En, false) => "Skill tree progress bar hidden.",
        };
        sender.send_message(rgb_text(msg, COLOR_CREAM));
        Ok(1)
    }
}

#[derive(Clone, Copy)]
enum ActiveToggle {
    Vein,
    Feller,
}

async fn toggle_active_ability(
    player: &Player,
    skills: &mut PlayerSkills,
    cfg: &PluginConfig,
    kind: ActiveToggle,
) -> (String, RgbColor) {
    let (label, enabled) = match kind {
        ActiveToggle::Vein => {
            skills.vein_enabled = !skills.vein_enabled;
            ("Vein Miner", skills.vein_enabled)
        }
        ActiveToggle::Feller => {
            skills.feller_enabled = !skills.feller_enabled;
            (tr(cfg.lang, "Tebang Tuntas", "Tree Feller"), skills.feller_enabled)
        }
    };
    save_player_skills(player, skills).await;
    let state_word = if enabled {
        tr(cfg.lang, "aktif", "enabled")
    } else {
        tr(cfg.lang, "mati", "disabled")
    };
    let server_note = match (kind, cfg.vein_miner_enabled, cfg.tree_feller_enabled) {
        (ActiveToggle::Vein, false, _) | (ActiveToggle::Feller, _, false) => {
            tr(cfg.lang, " (sedang dimatikan server)", " (disabled by server)")
        }
        _ => "",
    };
    let text = format!("{label}: {state_word}{server_note}.");
    let color = if enabled { COLOR_ACCENT } else { COLOR_MUTED };
    (text, color)
}

struct SkillsToggleActiveCmd {
    kind: ActiveToggle,
}

impl CommandHandler for SkillsToggleActiveCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let cfg = current_config();
        let Some(player) = sender.as_player() else {
            sender.send_error(rgb_text(
                tr(
                    cfg.lang,
                    "Perintah ini hanya untuk pemain.",
                    "Only players can use this command.",
                ),
                COLOR_WARN,
            ));
            return Ok(0);
        };
        let mut skills = load_player_skills(&player, cfg.hotbar_bar_default).await;
        let (msg, color) = toggle_active_ability(&player, &mut skills, &cfg, self.kind).await;
        mark_flash(&player, &skills, &cfg, None, rgb_text(&msg, color));
        sender.send_message(rgb_text(&msg, color));
        Ok(1)
    }
}

struct SkillsResetCmd {
    target_branch: Option<Branch>,
    use_arg: bool,
}

impl CommandHandler for SkillsResetCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let cfg = current_config();
        let Some(player) = sender.as_player() else {
            sender.send_error(rgb_text(
                tr(
                    cfg.lang,
                    "Perintah /sk reset hanya untuk pemain.",
                    "Only players can use /sk reset.",
                ),
                COLOR_WARN,
            ));
            return Ok(0);
        };

        let branch_opt = if self.use_arg {
            let raw = match args.get_value("branch") {
                Arg::Simple(s) => s,
                _ => {
                    return Err(CommandError::CommandFailed(rgb_text(
                        tr(
                            cfg.lang,
                            "Gunakan /sk reset <cabang|all>.",
                            "Usage: /sk reset <branch|all>.",
                        ),
                        COLOR_WARN,
                    )));
                }
            };
            let lower = raw.trim().to_ascii_lowercase();
            if lower == "all" || lower == "semua" {
                None
            } else if let Some(branch) = Branch::from_command_name(&lower) {
                Some(branch)
            } else {
                return Err(CommandError::CommandFailed(rgb_text(
                    tr(
                        cfg.lang,
                        "Cabang tidak dikenal. Contoh: mining, tambang, combat, all.",
                        "Unknown branch. Try: mining, digger, combat, woodcutting, farming, fishing, survival, or all.",
                    ),
                    COLOR_WARN,
                )));
            }
        } else {
            self.target_branch
        };

        let mut skills = load_player_skills(&player, cfg.hotbar_bar_default).await;
        let now = now_unix_secs();
        let wait_secs =
            reset_cooldown_remaining(skills.last_reset_epoch, now, cfg.reset_cooldown_secs);
        if wait_secs > 0 {
            let msg = match cfg.lang {
                Lang::Id => format!("Tunggu {wait_secs} detik sebelum reset lagi."),
                Lang::En => format!("Wait {wait_secs}s before resetting again."),
            };
            sender.send_message(rgb_text(&msg, COLOR_WARN));
            return Ok(0);
        }

        let refunded = match branch_opt {
            Some(branch) => skills.reset_branch(branch),
            None => skills.reset_ranks(),
        };
        if refunded == 0 {
            sender.send_message(rgb_text(
                tr(
                    cfg.lang,
                    "Belum ada poin skill yang terpakai pada target itu.",
                    "No skill points spent on that target.",
                ),
                COLOR_MUTED,
            ));
            return Ok(0);
        }
        skills.last_reset_epoch = now;
        save_player_skills(&player, &skills).await;
        sync_player_attributes(&player, &skills).await;
        sync_leaderboard_entry(&player, &skills, &cfg, true);
        update_bar_cache(&player, &skills, &cfg, branch_opt, 0);
        player.play_sound(Sound::BlockAnvilUse, SoundCategory::Ui, 0.7, 1.0);
        let available = skills.available_points_with_ppl(
            cfg.starting_points,
            cfg.points_per_level,
            cfg.max_level,
            cfg.base_xp_per_level,
            cfg.xp_step_per_level,
        );
        let msg = match (cfg.lang, branch_opt) {
            (Lang::Id, Some(branch)) => format!(
                "Reset cabang {} selesai. {refunded} poin dikembalikan (tersedia: {available}).",
                branch_label(branch, cfg.lang)
            ),
            (Lang::Id, None) => format!(
                "Reset selesai. {refunded} poin dikembalikan (total tersedia: {available})."
            ),
            (Lang::En, Some(branch)) => format!(
                "{} branch reset. Refunded {refunded} points (available: {available}).",
                branch_label(branch, cfg.lang)
            ),
            (Lang::En, None) => {
                format!("Reset complete. Refunded {refunded} points (available: {available}).")
            }
        };
        sender.send_message(rgb_text(&msg, COLOR_CREAM));
        Ok(1)
    }
}

struct SkillsAdminGrantCmd;

impl CommandHandler for SkillsAdminGrantCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        if !sender.is_console() && !sender.has_permission(PERM_ADMIN.to_string()).await {
            return Err(CommandError::PermissionDenied);
        }
        let lang = current_config().lang;
        let target_name = match args.get_value("player") {
            Arg::Simple(s) => s,
            _ => {
                return Err(CommandError::CommandFailed(rgb_text(
                    tr(lang, "Nama pemain tidak valid.", "Invalid player name."),
                    COLOR_WARN,
                )));
            }
        };
        let amount = match args.get_value("amount") {
            Arg::Num(Ok(Number::Int32(n))) if (1..=50).contains(&n) => n as u32,
            Arg::Num(Ok(Number::Int64(n))) if (1..=50).contains(&n) => n as u32,
            _ => {
                return Err(CommandError::CommandFailed(rgb_text(
                    tr(
                        lang,
                        "Jumlah poin harus antara 1 sampai 50.",
                        "Point amount must be between 1 and 50.",
                    ),
                    COLOR_WARN,
                )));
            }
        };
        let Some(target) = find_online_player_by_name(&server, &target_name) else {
            return Err(CommandError::CommandFailed(rgb_text(
                &match lang {
                    Lang::Id => format!("Pemain {target_name} tidak sedang online."),
                    Lang::En => format!("Player {target_name} is not online."),
                },
                COLOR_WARN,
            )));
        };

        let cfg = current_config();
        let mut skills = load_player_skills(&target, cfg.hotbar_bar_default).await;
        skills.bonus_points = skills.bonus_points.saturating_add(amount);
        save_player_skills(&target, &skills).await;
        sync_leaderboard_entry(&target, &skills, &cfg, true);
        update_bar_cache(&target, &skills, &cfg, None, 0);
        let available = skills.available_points_with_ppl(
            cfg.starting_points,
            cfg.points_per_level,
            cfg.max_level,
            cfg.base_xp_per_level,
            cfg.xp_step_per_level,
        );
        sender.send_message(rgb_text(
            &match cfg.lang {
                Lang::Id => {
                    format!("Ditambahkan {amount} poin bonus ke {target_name} (tersedia: {available}).")
                }
                Lang::En => {
                    format!("Added {amount} bonus points to {target_name} (available: {available}).")
                }
            },
            COLOR_ACCENT,
        ));
        target.send_system_message(
            rgb_text(
                &match cfg.lang {
                    Lang::Id => {
                        format!("Kamu menerima {amount} poin skill bonus (tersedia: {available}).")
                    }
                    Lang::En => {
                        format!("You received {amount} bonus skill points (available: {available}).")
                    }
                },
                COLOR_ACCENT,
            ),
            false,
        );
        Ok(1)
    }
}

struct SkillsAdminAddXpCmd {
    use_branch_arg: bool,
}

impl CommandHandler for SkillsAdminAddXpCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        if !sender.is_console() && !sender.has_permission(PERM_ADMIN.to_string()).await {
            return Err(CommandError::PermissionDenied);
        }
        let lang = current_config().lang;
        let target_name = match args.get_value("player") {
            Arg::Simple(s) => s,
            _ => {
                return Err(CommandError::CommandFailed(rgb_text(
                    tr(lang, "Nama pemain tidak valid.", "Invalid player name."),
                    COLOR_WARN,
                )));
            }
        };
        let amount = match args.get_value("amount") {
            Arg::Num(Ok(Number::Int32(n))) if (1..=50_000).contains(&n) => n as u64,
            Arg::Num(Ok(Number::Int64(n))) if (1..=50_000).contains(&n) => n as u64,
            _ => {
                return Err(CommandError::CommandFailed(rgb_text(
                    tr(
                        lang,
                        "Jumlah XP harus antara 1 sampai 50000.",
                        "XP amount must be between 1 and 50000.",
                    ),
                    COLOR_WARN,
                )));
            }
        };
        let branch = if self.use_branch_arg {
            match args.get_value("branch") {
                Arg::Simple(s) => Branch::from_command_name(&s).unwrap_or(Branch::Survival),
                _ => Branch::Survival,
            }
        } else {
            Branch::Survival
        };
        let Some(target) = find_online_player_by_name(&server, &target_name) else {
            return Err(CommandError::CommandFailed(rgb_text(
                &match lang {
                    Lang::Id => format!("Pemain {target_name} tidak sedang online."),
                    Lang::En => format!("Player {target_name} is not online."),
                },
                COLOR_WARN,
            )));
        };

        let _ = grant_xp(&server, &target, branch, amount).await;
        let b_label = branch_label(branch, lang);
        sender.send_message(rgb_text(
            &match lang {
                Lang::Id => format!("Ditambahkan {amount} XP {b_label} ke {target_name}."),
                Lang::En => format!("Added {amount} {b_label} XP to {target_name}."),
            },
            COLOR_ACCENT,
        ));
        Ok(1)
    }
}

struct SkillsAdminResetCmd;

impl CommandHandler for SkillsAdminResetCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        if !sender.is_console() && !sender.has_permission(PERM_ADMIN.to_string()).await {
            return Err(CommandError::PermissionDenied);
        }
        let lang = current_config().lang;
        let target_name = match args.get_value("player") {
            Arg::Simple(s) => s,
            _ => {
                return Err(CommandError::CommandFailed(rgb_text(
                    tr(lang, "Nama pemain tidak valid.", "Invalid player name."),
                    COLOR_WARN,
                )));
            }
        };
        let Some(target) = find_online_player_by_name(&server, &target_name) else {
            return Err(CommandError::CommandFailed(rgb_text(
                &match lang {
                    Lang::Id => format!("Pemain {target_name} tidak sedang online."),
                    Lang::En => format!("Player {target_name} is not online."),
                },
                COLOR_WARN,
            )));
        };

        let cfg = current_config();
        let mut skills = load_player_skills(&target, cfg.hotbar_bar_default).await;
        let refunded = skills.reset_ranks();
        save_player_skills(&target, &skills).await;
        sync_player_attributes(&target, &skills).await;
        sync_leaderboard_entry(&target, &skills, &cfg, true);
        update_bar_cache(&target, &skills, &cfg, None, 0);
        sender.send_message(rgb_text(
            &match cfg.lang {
                Lang::Id => {
                    format!("Skill milik {target_name} direset ({refunded} poin dikembalikan).")
                }
                Lang::En => {
                    format!("Reset {target_name}'s skills ({refunded} points refunded).")
                }
            },
            COLOR_CREAM,
        ));
        Ok(1)
    }
}

struct SkillsAdminReloadCmd;

impl CommandHandler for SkillsAdminReloadCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        if !sender.is_console() && !sender.has_permission(PERM_ADMIN.to_string()).await {
            return Err(CommandError::PermissionDenied);
        }
        let prev_lang = current_config().lang;
        let Some(dir) = current_data_dir() else {
            return Err(CommandError::CommandFailed(rgb_text(
                tr(
                    prev_lang,
                    "Folder data plugin belum tersedia.",
                    "Plugin data folder is not available.",
                ),
                COLOR_WARN,
            )));
        };
        match load_or_create_config(&dir) {
            Ok(cfg) => {
                DATA_DIR_WRITABLE.store(true, Ordering::Relaxed);
                if let Ok(mut slot) = CONFIG.lock() {
                    *slot = cfg.clone();
                }
                let online_keys: Vec<UuidKey> = BAR_CACHE
                    .lock()
                    .map(|cache| cache.keys().copied().collect())
                    .unwrap_or_default();
                for key in online_keys {
                    let uuid = Uuid {
                        high: key.0,
                        low: key.1,
                    };
                    if let Some(player) = server.get_player_by_uuid(uuid) {
                        let skills = load_player_skills(&player, cfg.hotbar_bar_default).await;
                        update_bar_cache(&player, &skills, &cfg, None, 0);
                    }
                }
                let msg = if cfg.lang != prev_lang {
                    tr(
                        cfg.lang,
                        "config.toml dimuat ulang. Buka ulang /sk untuk memperbarui judul menu.",
                        "config.toml reloaded. Reopen /sk to update the menu title.",
                    )
                } else {
                    tr(
                        cfg.lang,
                        "config.toml berhasil dimuat ulang.",
                        "config.toml reloaded.",
                    )
                };
                sender.send_message(rgb_text(msg, COLOR_ACCENT));
                Ok(1)
            }
            Err(err) => Err(CommandError::CommandFailed(rgb_text(&err, COLOR_WARN))),
        }
    }
}

struct JoinHandler;

impl EventHandler<PlayerJoinEvent> for JoinHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerJoinEvent>) {
        let Ok(ev) = event.get() else { return };
        let cfg = current_config();
        let skills = load_player_skills(&ev.player, cfg.hotbar_bar_default).await;
        sync_player_attributes(&ev.player, &skills).await;
        sync_leaderboard_entry(&ev.player, &skills, &cfg, true);
        update_bar_cache(&ev.player, &skills, &cfg, None, 0);
        if !skills.show_bar {
            ev.player.send_system_message(
                rgb_text(
                    tr(
                        cfg.lang,
                        "Progress bar NXSkills sedang mati. Ketik /sk bar untuk mengaktifkan.",
                        "NXSkills progress bar is currently hidden. Run /sk bar to enable it.",
                    ),
                    COLOR_MUTED,
                ),
                false,
            );
        }
    }
}

struct RespawnHandler;

impl EventHandler<PlayerRespawnEvent> for RespawnHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerRespawnEvent>) {
        let Ok(ev) = event.get() else { return };
        clear_pending_consume(&uuid_key(ev.player.get_id()));
        let cfg = current_config();
        let skills = load_player_skills(&ev.player, cfg.hotbar_bar_default).await;
        sync_player_attributes(&ev.player, &skills).await;
        update_bar_cache(&ev.player, &skills, &cfg, None, 0);
        if !skills.show_bar {
            ev.player.send_system_message(
                rgb_text(
                    tr(
                        cfg.lang,
                        "Progress bar NXSkills sedang mati. Ketik /sk bar untuk mengaktifkan.",
                        "NXSkills progress bar is currently hidden. Run /sk bar to enable it.",
                    ),
                    COLOR_MUTED,
                ),
                false,
            );
        }
    }
}

struct LeaveHandler;

impl EventHandler<PlayerLeaveEvent> for LeaveHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerLeaveEvent>) {
        let Ok(ev) = event.get() else { return };
        let key = uuid_key(ev.player.get_id());
        if let Ok(mut menus) = OPEN_MENUS.lock() {
            menus.remove(&key);
        }
        if let Ok(mut cache) = BAR_CACHE.lock() {
            cache.remove(&key);
        }
        if let Ok(mut guard) = BREAK_CHAIN_GUARD.lock() {
            guard.remove(&key);
        }
        clear_pending_consume(&key);
    }
}

struct ItemHeldHandler;

impl EventHandler<PlayerItemHeldEvent> for ItemHeldHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerItemHeldEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        let cfg = current_config();
        let skills = load_player_skills(&ev.player, cfg.hotbar_bar_default).await;
        let is_axe = match ev
            .player
            .get_inventory()
            .as_inventory()
            .get_item(u32::from(ev.new_slot))
        {
            Some(item) => is_axe_item(&item).await,
            None => false,
        };
        apply_axe_attributes(&ev.player, &skills, is_axe);
    }
}

struct SwapHandsHandler;

impl EventHandler<PlayerSwapHandsEvent> for SwapHandsHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerSwapHandsEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        let player_id = ev.player.get_id();
        scheduler::schedule_delayed_task(1, move |server_ref| async move {
            let Some(player) = server_ref.get_player_by_uuid(player_id) else {
                return;
            };
            let cfg = current_config();
            let skills = load_player_skills(&player, cfg.hotbar_bar_default).await;
            apply_axe_attributes(&player, &skills, is_holding_axe(&player).await);
        });
    }
}

struct InventoryCloseHandler;

impl EventHandler<InventoryCloseEvent> for InventoryCloseHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryCloseEvent>) {
        let Ok(ev) = event.get() else { return };
        let key = uuid_key(ev.player.get_id());
        if let Ok(mut menus) = OPEN_MENUS.lock() {
            menus.remove(&key);
        }
        let cfg = current_config();
        let skills = load_player_skills(&ev.player, cfg.hotbar_bar_default).await;
        apply_axe_attributes(&ev.player, &skills, is_holding_axe(&ev.player).await);
    }
}

struct InventoryClickHandler;

impl EventHandler<InventoryClickEvent> for InventoryClickHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, InventoryClickEvent>) {
        let Ok(mut ev) = event.get() else { return };
        let player_id = ev.player.get_id();
        let key = uuid_key(player_id);
        clear_pending_consume(&key);

        let (active_branch, active_page, confirm_reset) = {
            let Ok(menus) = OPEN_MENUS.lock() else { return };
            let Some(state) = menus.get(&key) else { return };
            (state.branch, state.page, state.confirm_reset)
        };

        ev.cancelled = true;
        let raw_slot = ev.raw_slot;
        let window_ok = ev.window_type == Some(Screen::Generic9x6);
        let _ = event.set(ev);

        if !window_ok || !(0..54).contains(&raw_slot) {
            return;
        }
        let Some(player) = server.get_player_by_uuid(player_id) else {
            return;
        };
        let slot = raw_slot as u32;

        if slot == SLOT_CLOSE {
            if let Ok(mut menus) = OPEN_MENUS.lock() {
                menus.remove(&key);
            }
            player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.5, 1.0);
            player.close_inventory().await;
            return;
        }

        let cfg = current_config();
        let mut skills = load_player_skills(&player, cfg.hotbar_bar_default).await;

        if slot == SLOT_POINTS {
            skills.show_bar = !skills.show_bar;
            save_player_skills(&player, &skills).await;
            if skills.show_bar {
                let msg = tr(
                    cfg.lang,
                    "Bar level di atas hotbar ditampilkan.",
                    "Hotbar progress bar enabled.",
                );
                mark_flash(&player, &skills, &cfg, active_branch, rgb_text(msg, COLOR_CREAM));
                player.send_system_message(rgb_text(msg, COLOR_CREAM), false);
            } else {
                update_bar_cache(&player, &skills, &cfg, active_branch, 0);
                let msg = tr(
                    cfg.lang,
                    "Bar level di atas hotbar disembunyikan. Ketik /sk bar untuk menampilkan lagi.",
                    "Hotbar progress bar hidden. Run /sk bar to show it again.",
                );
                player.send_system_message(rgb_text(msg, COLOR_MUTED), false);
            }
            player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.55, 1.0);
            refresh_menu(&player, &skills, &cfg, active_branch, active_page, false).await;
            return;
        }

        if slot == SLOT_VEIN_TOGGLE {
            let (msg, color) =
                toggle_active_ability(&player, &mut skills, &cfg, ActiveToggle::Vein).await;
            player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.55, 1.05);
            mark_flash(&player, &skills, &cfg, active_branch, rgb_text(&msg, color));
            refresh_menu(&player, &skills, &cfg, active_branch, active_page, false).await;
            return;
        }

        if slot == SLOT_FELLER_TOGGLE {
            let (msg, color) =
                toggle_active_ability(&player, &mut skills, &cfg, ActiveToggle::Feller).await;
            player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.55, 1.05);
            mark_flash(&player, &skills, &cfg, active_branch, rgb_text(&msg, color));
            refresh_menu(&player, &skills, &cfg, active_branch, active_page, false).await;
            return;
        }

        if slot == SLOT_RESET {
            if skills.spent_points() == 0 {
                player.play_sound(Sound::EntityVillagerNo, SoundCategory::Ui, 0.6, 1.0);
                mark_flash(
                    &player,
                    &skills,
                    &cfg,
                    active_branch,
                    rgb_text(
                        tr(
                            cfg.lang,
                            "Belum ada poin untuk direset.",
                            "No spent points to reset.",
                        ),
                        COLOR_MUTED,
                    ),
                );
                return;
            }
            let now = now_unix_secs();
            let wait_secs =
                reset_cooldown_remaining(skills.last_reset_epoch, now, cfg.reset_cooldown_secs);
            if wait_secs > 0 {
                player.play_sound(Sound::EntityVillagerNo, SoundCategory::Ui, 0.6, 1.0);
                let msg = match cfg.lang {
                    Lang::Id => format!("Tunggu {wait_secs} detik sebelum reset lagi."),
                    Lang::En => format!("Wait {wait_secs}s before resetting again."),
                };
                mark_flash(&player, &skills, &cfg, active_branch, rgb_text(&msg, COLOR_WARN));
                return;
            }
            if !confirm_reset {
                player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.6, 1.15);
                refresh_menu(&player, &skills, &cfg, active_branch, active_page, true).await;
                return;
            }
            let refunded = skills.reset_ranks();
            skills.last_reset_epoch = now;
            save_player_skills(&player, &skills).await;
            sync_player_attributes(&player, &skills).await;
            sync_leaderboard_entry(&player, &skills, &cfg, true);
            mark_flash(
                &player,
                &skills,
                &cfg,
                active_branch,
                rgb_text(
                    &match cfg.lang {
                        Lang::Id => format!("Reset selesai. {refunded} poin dikembalikan."),
                        Lang::En => format!("Reset complete. Refunded {refunded} points."),
                    },
                    COLOR_CREAM,
                ),
            );
            player.play_sound(Sound::BlockAnvilUse, SoundCategory::Ui, 0.7, 1.0);
            refresh_menu(&player, &skills, &cfg, active_branch, active_page, false).await;
            return;
        }

        let Some(branch) = active_branch else {
            if let Some(target_branch) = Branch::from_hub_slot(slot) {
                player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.6, 1.15);
                update_bar_cache(&player, &skills, &cfg, Some(target_branch), 0);
                refresh_menu(&player, &skills, &cfg, Some(target_branch), 0, false).await;
            }
            return;
        };

        if slot == SLOT_BACK_TO_HUB {
            player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.55, 0.95);
            refresh_menu(&player, &skills, &cfg, None, 0, false).await;
            return;
        }

        if slot == SLOT_PREV_PAGE {
            if active_page > 0 {
                player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.55, 0.95);
                refresh_menu(&player, &skills, &cfg, Some(branch), active_page - 1, false).await;
            }
            return;
        }

        if slot == SLOT_NEXT_PAGE {
            if active_page + 1 < branch.page_count() {
                player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.55, 1.15);
                refresh_menu(&player, &skills, &cfg, Some(branch), active_page + 1, false).await;
            }
            return;
        }

        if slot == SLOT_JUMP_BACK && branch.page_count() > 5 {
            if active_page > 0 {
                player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.55, 0.9);
                refresh_menu(
                    &player,
                    &skills,
                    &cfg,
                    Some(branch),
                    active_page.saturating_sub(5),
                    false,
                )
                .await;
            }
            return;
        }

        if slot == SLOT_JUMP_NEXT && branch.page_count() > 5 {
            let max_idx = branch.page_count() - 1;
            if active_page < max_idx {
                player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.55, 1.2);
                refresh_menu(
                    &player,
                    &skills,
                    &cfg,
                    Some(branch),
                    (active_page + 5).min(max_idx),
                    false,
                )
                .await;
            }
            return;
        }

        let Some(def) = skill_by_branch_page_slot(branch, active_page, slot) else {
            return;
        };

        match skills.try_upgrade_with_cfg(
            def.idx,
            cfg.starting_points,
            cfg.points_per_level,
            cfg.max_level,
            cfg.base_xp_per_level,
            cfg.xp_step_per_level,
            cfg.mastery_unlock_page1,
            cfg.mastery_unlock_page2,
        ) {
            Ok(new_rank) => {
                save_player_skills(&player, &skills).await;
                sync_player_attributes(&player, &skills).await;
                sync_leaderboard_entry(&player, &skills, &cfg, true);
                let pitch = 0.95 + (new_rank as f32 * 0.05);
                player.play_sound(
                    Sound::BlockAmethystBlockChime,
                    SoundCategory::Ui,
                    0.9,
                    pitch,
                );
                let available = skills.available_points_with_ppl(
                    cfg.starting_points,
                    cfg.points_per_level,
                    cfg.max_level,
                    cfg.base_xp_per_level,
                    cfg.xp_step_per_level,
                );
                let name = skill_name(def, cfg.lang);
                let msg = match cfg.lang {
                    Lang::Id => format!(
                        "{name} naik ke tingkat {new_rank}/{} (sisa poin: {available}).",
                        def.max_rank
                    ),
                    Lang::En => format!(
                        "{name} upgraded to rank {new_rank}/{} ({available} pts left).",
                        def.max_rank
                    ),
                };
                mark_flash(
                    &player,
                    &skills,
                    &cfg,
                    Some(branch),
                    rgb_text(&msg, branch_color(def.branch)),
                );
                refresh_menu(&player, &skills, &cfg, Some(branch), active_page, false).await;
            }
            Err(err) => {
                player.play_sound(Sound::EntityVillagerNo, SoundCategory::Ui, 0.65, 1.0);
                let name = skill_name(def, cfg.lang);
                let msg = match err {
                    UpgradeError::MaxRank => match cfg.lang {
                        Lang::Id => format!("{name} sudah tingkat penuh."),
                        Lang::En => format!("{name} is already at max rank."),
                    },
                    UpgradeError::MinTotalSpent(min) => match cfg.lang {
                        Lang::Id => format!("Butuh total {min} poin terpakai untuk membuka {name}."),
                        Lang::En => format!("Requires {min} total points spent to unlock {name}."),
                    },
                    UpgradeError::Locked(locked_idx) => {
                        let reqs = &skill_def(locked_idx).requires;
                        match cfg.lang {
                            Lang::Id => format!(
                                "Buka {} (tingkat 1) lebih dulu.",
                                localized_req_list(reqs, cfg.lang)
                            ),
                            Lang::En => format!(
                                "Unlock {} (rank 1) first.",
                                localized_req_list(reqs, cfg.lang)
                            ),
                        }
                    }
                    UpgradeError::NoPoints => tr(
                        cfg.lang,
                        "Poin skill kosong. Naikkan level lewat aktivitas survival.",
                        "No skill points left. Level up through survival actions.",
                    )
                    .to_string(),
                };
                mark_flash(
                    &player,
                    &skills,
                    &cfg,
                    Some(branch),
                    rgb_text(&msg, COLOR_WARN),
                );
                if confirm_reset {
                    refresh_menu(&player, &skills, &cfg, Some(branch), active_page, false).await;
                }
            }
        }
    }
}

async fn give_bonus(player: &Player, item_key: &str) {
    let bonus = ItemStack::of(item_key, 1);
    player.get_inventory().give_item(bonus, true).await;
    player.play_sound(
        Sound::EntityExperienceOrbPickup,
        SoundCategory::Players,
        0.4,
        1.35,
    );
}

struct BlockPlaceHandler;

impl EventHandler<BlockPlaceEvent> for BlockPlaceHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockPlaceEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled || !current_config().anti_exploit_placed_blocks {
            return;
        }
        let key = (
            ev.player.get_world().get_id(),
            ev.block_pos.x,
            ev.block_pos.y,
            ev.block_pos.z,
        );
        if let Ok(mut cache) = PLACED_BLOCKS.lock() {
            cache.record(key);
        }
    }
}

struct BlockBreakHandler;

impl EventHandler<BlockBreakEvent> for BlockBreakHandler {
    async fn handle(&self, server_ref: Server, event: EventRef<'_, BlockBreakEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        let Some(player) = ev.player else { return };
        let cfg = current_config();
        if cfg.disable_in_creative && player.get_gamemode() == GameMode::Creative {
            return;
        }

        let pkey = uuid_key(player.get_id());
        if BREAK_CHAIN_GUARD.lock().ok().is_some_and(|g| g.contains(&pkey)) {
            return;
        }

        let (x, y, z) = (ev.block_pos.x, ev.block_pos.y, ev.block_pos.z);
        let world_id = ev.target_world.get_id();
        if cfg.anti_exploit_placed_blocks {
            let block_key = (world_id.clone(), x, y, z);
            let was_player_placed = PLACED_BLOCKS
                .lock()
                .ok()
                .is_some_and(|mut cache| cache.take(&block_key));
            if was_player_placed {
                return;
            }
        }

        let Some((branch, source, kind)) = classify_block(&ev.block) else {
            return;
        };
        let base_xp = xp_for_source(&cfg, source);
        if base_xp == 0 {
            return;
        }

        if kind == BlockDropKind::Crop {
            let state_id = ev.target_world.get_block_state_id(ev.block_pos);
            let props = world::get_block_properties(state_id);
            if !is_crop_mature(&ev.block, &props) {
                return;
            }
        }

        let pre_skills = load_player_skills(&player, cfg.hotbar_bar_default).await;
        let pre_totals = pre_skills.compute_totals();
        let mut broken_positions = vec![ev.block_pos];

        if player.is_sneaking() {
            match kind {
                BlockDropKind::Ore
                    if cfg.vein_miner_enabled
                        && pre_skills.vein_enabled
                        && bonus_ore_drop(&ev.block).is_some() =>
                {
                    let limit = pre_totals
                        .vein_miner_limit_with(cfg.vein_miner_base_limit, cfg.vein_miner_max_bonus);
                    let chance = pre_totals.vein_miner_chance_x10(cfg.vein_miner_max_chance_percent);
                    if limit > 0
                        && is_pickaxe_for_block(&player, &ev.block).await
                        && should_proc_bonus_x10(x + 19, y - 11, z + 5, pre_skills.xp, chance)
                    {
                        let vein = collect_vein_positions(
                            &ev.target_world,
                            &world_id,
                            ev.block_pos,
                            &ev.block,
                            limit,
                        );
                        broken_positions.extend(break_chain_blocks(&player, vein).await);
                    }
                }
                BlockDropKind::Log if cfg.tree_feller_enabled && pre_skills.feller_enabled => {
                    let limit = pre_totals
                        .tree_feller_limit_with(cfg.tree_feller_base_limit, cfg.tree_feller_max_bonus);
                    let chance =
                        pre_totals.tree_feller_chance_x10(cfg.tree_feller_max_chance_percent);
                    if limit > 0
                        && is_holding_axe(&player).await
                        && should_proc_bonus_x10(x - 17, y + 7, z - 13, pre_skills.xp, chance)
                    {
                        let tree = collect_tree_positions(
                            &ev.target_world,
                            &world_id,
                            ev.block_pos,
                            &ev.block,
                            limit,
                        );
                        broken_positions.extend(break_chain_blocks(&player, tree).await);
                    }
                }
                _ => {}
            }
        }

        let total_base_xp = base_xp.saturating_mul(broken_positions.len() as u64);
        let (skills, _) =
            grant_xp_loaded(&server_ref, &player, branch, total_base_xp, pre_skills, cfg).await;
        let totals = skills.compute_totals();

        match kind {
            BlockDropKind::Ore => {
                if let Some(drop_key) = bonus_ore_drop(&ev.block) {
                    let chance = totals.extra_ore_x10;
                    for pos in &broken_positions {
                        if should_proc_bonus_x10(pos.x, pos.y, pos.z, skills.xp, chance) {
                            give_bonus(&player, drop_key).await;
                        }
                    }
                }
            }
            BlockDropKind::Stone => {}
            BlockDropKind::SoftEarth => {
                if let Some(drop_key) = bonus_dig_drop(&ev.block)
                    && should_proc_bonus_x10(x, y, z, skills.xp, totals.extra_dig_x10)
                {
                    give_bonus(&player, drop_key).await;
                }
                if should_proc_bonus_x10(x + 7, y, z - 3, skills.xp, totals.buried_nugget_x10) {
                    let nugget = pick_from(&["iron_nugget", "gold_nugget"], x, z, skills.xp);
                    give_bonus(&player, nugget).await;
                }
            }
            BlockDropKind::Log => {
                let chance = totals.extra_log_x10;
                for pos in &broken_positions {
                    if should_proc_bonus_x10(pos.x, pos.y, pos.z, skills.xp, chance) {
                        give_bonus(&player, &ev.block).await;
                    }
                }
            }
            BlockDropKind::Leaves => {
                if should_proc_bonus_x10(x, y, z, skills.xp, totals.extra_apple_x10) {
                    give_bonus(&player, "apple").await;
                }
            }
            BlockDropKind::Crop => {
                if let Some(drop_key) = bonus_crop_drop(&ev.block)
                    && should_proc_bonus_x10(x, y, z, skills.xp, totals.extra_crop_x10)
                {
                    give_bonus(&player, drop_key).await;
                }
                if should_proc_bonus_x10(x - 5, y, z + 11, skills.xp, totals.harvest_food_x10) {
                    let food = player.get_food_level();
                    if food < 20 {
                        player.set_food_level((food + 1).min(20)).await;
                    }
                }
            }
        }
    }
}

struct HarvestHandler;

impl EventHandler<PlayerHarvestBlockEvent> for HarvestHandler {
    async fn handle(&self, server_ref: Server, event: EventRef<'_, PlayerHarvestBlockEvent>) {
        let Ok(ev) = event.get() else { return };
        let cfg = current_config();
        if ev.cancelled
            || (cfg.disable_in_creative && ev.player.get_gamemode() == GameMode::Creative)
            || cfg.xp_crop == 0
        {
            return;
        }
        let block_name = ev.player.get_world().get_block(ev.block_pos).name;
        let (skills, _) = grant_xp(&server_ref, &ev.player, Branch::Farming, cfg.xp_crop).await;
        let totals = skills.compute_totals();
        let (x, y, z) = (ev.block_pos.x, ev.block_pos.y, ev.block_pos.z);
        if let Some(drop_key) = bonus_crop_drop(&block_name)
            && should_proc_bonus_x10(x + 3, y, z - 7, skills.xp, totals.extra_crop_x10)
        {
            give_bonus(&ev.player, drop_key).await;
        }
        if should_proc_bonus_x10(x, y, z, skills.xp, totals.harvest_food_x10) {
            let food = ev.player.get_food_level();
            if food < 20 {
                ev.player.set_food_level((food + 1).min(20)).await;
            }
        }
    }
}

struct FishHandler;

impl EventHandler<PlayerFishEvent> for FishHandler {
    async fn handle(&self, server_ref: Server, event: EventRef<'_, PlayerFishEvent>) {
        let Ok(ev) = event.get() else { return };
        let cfg = current_config();
        if ev.cancelled
            || (cfg.disable_in_creative && ev.player.get_gamemode() == GameMode::Creative)
        {
            return;
        }
        let xp = match ev.state {
            PlayerFishState::CaughtFish => cfg.xp_fish_caught,
            PlayerFishState::CaughtEntity => cfg.xp_fish_entity,
            PlayerFishState::Bite => cfg.xp_fish_bite,
            _ => return,
        };
        if xp == 0 {
            return;
        }
        let (skills, _) = grant_xp(&server_ref, &ev.player, Branch::Fishing, xp).await;
        if ev.state == PlayerFishState::CaughtFish {
            let totals = skills.compute_totals();
            let pos = ev.player.get_position();
            let (sx, sz) = (pos.0 as i32, pos.2 as i32);
            if should_proc_bonus_x10(sx, pos.1 as i32, sz, skills.xp, totals.extra_fish_x10) {
                let fish = pick_from(&["cod", "salmon", "tropical_fish"], sx, sz, skills.xp);
                give_bonus(&ev.player, fish).await;
            }
            if should_proc_bonus_x10(
                sx + 13,
                pos.1 as i32,
                sz - 9,
                skills.xp,
                totals.fish_treasure_x10,
            ) {
                let gem = pick_from(
                    &["prismarine_crystals", "gold_nugget", "lapis_lazuli"],
                    sz,
                    sx,
                    skills.xp,
                );
                give_bonus(&ev.player, gem).await;
            }
        }
    }
}

struct DropItemHandler;

impl EventHandler<PlayerDropItemEvent> for DropItemHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerDropItemEvent>) {
        let Ok(ev) = event.get() else { return };
        if !ev.cancelled {
            clear_pending_consume(&uuid_key(ev.player.get_id()));
        }
    }
}

struct ConsumeHandler;

impl EventHandler<PlayerItemConsumeEvent> for ConsumeHandler {
    async fn handle(&self, server_ref: Server, event: EventRef<'_, PlayerItemConsumeEvent>) {
        let Ok(ev) = event.get() else { return };
        let cfg = current_config();
        if ev.cancelled
            || (cfg.disable_in_creative && ev.player.get_gamemode() == GameMode::Creative)
            || cfg.xp_consume_food == 0
        {
            return;
        }
        let item_key = normalize_item_key(&ev.item_name);
        if item_key.is_empty() {
            return;
        }
        let player_id = ev.player.get_id();
        let key = uuid_key(player_id);
        let current_count = count_player_item(&ev.player, &item_key).await;
        let token = NEXT_CONSUME_TOKEN.fetch_add(1, Ordering::Relaxed);
        let outcome = {
            let Ok(mut pending) = PENDING_CONSUMES.lock() else {
                return;
            };
            let mut slot = pending.remove(&key);
            let outcome = apply_consume_event(&mut slot, &item_key, current_count, token);
            if let Some(entry) = slot {
                pending.insert(key, entry);
            }
            outcome
        };
        match outcome {
            ConsumeEventOutcome::Started => {
                schedule_consume_poll(
                    player_id,
                    token,
                    item_key,
                    CONSUME_MAX_POLLS,
                    CONSUME_FIRST_CHECK_TICKS,
                );
            }
            ConsumeEventOutcome::AwardPreviousAndRestart => {
                let _ = grant_xp(&server_ref, &ev.player, Branch::Survival, cfg.xp_consume_food)
                    .await;
                schedule_consume_poll(
                    player_id,
                    token,
                    item_key,
                    CONSUME_MAX_POLLS,
                    CONSUME_FIRST_CHECK_TICKS,
                );
            }
            ConsumeEventOutcome::AwardPreviousAndClear => {
                let _ = grant_xp(&server_ref, &ev.player, Branch::Survival, cfg.xp_consume_food)
                    .await;
            }
            ConsumeEventOutcome::MarkedFollowUp | ConsumeEventOutcome::IgnoredEmpty => {}
        }
    }
}

struct ExpChangeHandler;

impl EventHandler<PlayerExpChangeEvent> for ExpChangeHandler {
    async fn handle(&self, server_ref: Server, event: EventRef<'_, PlayerExpChangeEvent>) {
        let Ok(ev) = event.get() else { return };
        let cfg = current_config();
        if ev.amount <= 0
            || (cfg.disable_in_creative && ev.player.get_gamemode() == GameMode::Creative)
            || cfg.xp_vanilla_orb_cap == 0
        {
            return;
        }
        let xp_bonus = (ev.amount as u64).min(cfg.xp_vanilla_orb_cap);
        let _ = grant_xp(&server_ref, &ev.player, Branch::Survival, xp_bonus).await;
    }
}

struct DamageHandler;

impl EventHandler<EntityDamageByEntityEvent> for DamageHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, EntityDamageByEntityEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }

        let attacker = if let Some(shooter) = ev.shooter_uuid {
            server.get_player_by_uuid(shooter)
        } else {
            let mut found = None;
            for p in server.get_all_players() {
                if p.as_entity().get_id() as i32 == ev.damager_id {
                    found = Some(p);
                    break;
                }
            }
            found
        };

        let Some(player) = attacker else { return };
        let target = ev.target_world.get_entity_by_id(ev.entity_id);
        if target
            .as_ref()
            .is_some_and(|e| is_hostile_mob(e.get_type()))
        {
            record_hit(ev.entity_id, player.get_id());
        }

        let skills = load_player_skills(&player, current_config().hotbar_bar_default).await;
        let totals = skills.compute_totals();
        let holding_axe = is_holding_axe(&player).await;
        apply_axe_attributes(&player, &skills, holding_axe);

        let mut mult = 1.0f32;
        if holding_axe && totals.axe_dmg_x10 > 0 {
            mult += totals.axe_dmg_x10 as f32 / 1000.0;
        }
        let wounded_pct = totals.wounded_bonus_damage_pct();
        if wounded_pct > 0.0
            && let Some(living) = target.as_ref().and_then(|e| e.as_living())
            && living.get_health() < living.get_max_health()
        {
            mult += wounded_pct;
        }
        if mult > 1.0 {
            ev.damage *= mult;
            let _ = event.set(ev);
        }
    }
}

struct DeathHandler;

impl EventHandler<EntityDeathEvent> for DeathHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, EntityDeathEvent>) {
        let Ok(ev) = event.get() else { return };
        let Some(attacker_uuid) = take_hit(ev.entity_id) else {
            return;
        };
        let Some(player) = server.get_player_by_uuid(attacker_uuid) else {
            return;
        };
        let cfg = current_config();
        if cfg.disable_in_creative && player.get_gamemode() == GameMode::Creative {
            return;
        }
        let dropped = ev.dropped_exp.max(0) as u64;
        let base_xp = cfg
            .xp_mob_kill_base
            .saturating_add(dropped.saturating_mul(cfg.xp_mob_kill_per_exp))
            .min(cfg.xp_mob_kill_cap);
        if base_xp == 0 {
            return;
        }
        let (skills, _) = grant_xp(&server, &player, Branch::Combat, base_xp).await;

        let heal = skills.compute_totals().heal_on_kill_hp();
        if heal > 0.0 {
            player.heal(heal).await;
            let pos = player.get_position();
            player.spawn_particles(
                Particle::Heart,
                (pos.0, pos.1 + 1.2, pos.2),
                3,
                (0.3, 0.2, 0.3),
                0.02,
            );
        }
    }
}

struct NxSkillsPlugin;

impl Plugin for NxSkillsPlugin {
    fn new() -> Self {
        Self
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "nxskills".into(),
            version: PLUGIN_VERSION.into(),
            authors: vec![PLUGIN_AUTHOR.into()],
            description: "Survival skill tree (requires NXCore): 8 branches, 80 uniquely named nodes, single-page 2x5 centered grids, Vein Miner & Tree Feller (50% max chance), and EN/ID support by JustSEMI.".into(),
            dependencies: vec!["nxcore".into()],
            permissions: vec!["fs.read.data".into(), "fs.write.data".into()],
        }
    }

    async fn on_load(&self, context: Context) -> Result<()> {
        let data_dir = PathBuf::from(context.get_data_folder());
        if let Ok(mut slot) = DATA_DIR.lock() {
            *slot = Some(data_dir.clone());
        }
        match load_or_create_config(&data_dir) {
            Ok(cfg) => {
                DATA_DIR_WRITABLE.store(true, Ordering::Relaxed);
                if let Ok(mut slot) = CONFIG.lock() {
                    *slot = cfg;
                }
            }
            Err(err) => {
                DATA_DIR_WRITABLE.store(false, Ordering::Relaxed);
                warn!(
                    "{err} (path: {}); using default config and skipping disk writes.",
                    data_dir.display()
                );
            }
        }
        let board = load_leaderboard(&data_dir);
        if let Ok(mut slot) = LEADERBOARD.lock() {
            *slot = board;
        }

        context.register_permission(&Permission {
            node: PERM_USE.to_string(),
            description: "Open and use the NXSkills menu".to_string(),
            default: PermissionDefault::Allow,
            children: Vec::new(),
        })?;
        context.register_permission(&Permission {
            node: PERM_ADMIN.to_string(),
            description: "Manage NXSkills points, resets, and config".to_string(),
            default: PermissionDefault::Op(PermissionLevel::Two),
            children: Vec::new(),
        })?;

        let names = vec![
            "nxskills".to_string(),
            "sk".to_string(),
            "skills".to_string(),
            "skill".to_string(),
            "skilltree".to_string(),
        ];
        let reset_branch_arg =
            CommandNode::argument("branch", &ArgumentType::String(StringType::SingleWord))
                .execute(SkillsResetCmd {
                    target_branch: None,
                    use_arg: true,
                });
        let mut cmd = Command::new(&names, "Open the NXSkills survival skill menu")
            .then(CommandNode::literal("info").execute(SkillsInfoCmd))
            .then(CommandNode::literal("top").execute(SkillsTopCmd))
            .then(
                CommandNode::literal("reset")
                    .then(reset_branch_arg)
                    .execute(SkillsResetCmd {
                        target_branch: None,
                        use_arg: false,
                    }),
            )
            .then(CommandNode::literal("bar").execute(SkillsBarToggleCmd))
            .then(CommandNode::literal("vein").execute(SkillsToggleActiveCmd {
                kind: ActiveToggle::Vein,
            }))
            .then(CommandNode::literal("feller").execute(SkillsToggleActiveCmd {
                kind: ActiveToggle::Feller,
            }))
            .then(CommandNode::literal("version").execute(SkillsVersionCmd))
            .then(CommandNode::literal("ver").execute(SkillsVersionCmd))
            .then(CommandNode::literal("help").execute(SkillsHelpCmd));

        for branch in Branch::ALL {
            let max_p = branch.page_count() as i32;
            let page_arg_id =
                CommandNode::argument("page", &ArgumentType::Integer((Some(1), Some(max_p))))
                    .execute(SkillsOpenCmd {
                        branch_override: Some(branch),
                        use_page_arg: true,
                    });
            let page_arg_en =
                CommandNode::argument("page", &ArgumentType::Integer((Some(1), Some(max_p))))
                    .execute(SkillsOpenCmd {
                        branch_override: Some(branch),
                        use_page_arg: true,
                    });
            cmd = cmd
                .then(
                    CommandNode::literal(branch.command_name())
                        .then(page_arg_id)
                        .execute(SkillsOpenCmd {
                            branch_override: Some(branch),
                            use_page_arg: false,
                        }),
                )
                .then(
                    CommandNode::literal(branch.command_name_en())
                        .then(page_arg_en)
                        .execute(SkillsOpenCmd {
                            branch_override: Some(branch),
                            use_page_arg: false,
                        }),
                );
        }

        let grant_amount =
            CommandNode::argument("amount", &ArgumentType::Integer((Some(1), Some(50))))
                .execute(SkillsAdminGrantCmd);
        let grant_target =
            CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                .then(grant_amount);
        let addxp_branch =
            CommandNode::argument("branch", &ArgumentType::String(StringType::SingleWord))
                .execute(SkillsAdminAddXpCmd {
                    use_branch_arg: true,
                });
        let addxp_amount =
            CommandNode::argument("amount", &ArgumentType::Integer((Some(1), Some(50_000))))
                .then(addxp_branch)
                .execute(SkillsAdminAddXpCmd {
                    use_branch_arg: false,
                });
        let addxp_target =
            CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                .then(addxp_amount);
        let reset_target =
            CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                .execute(SkillsAdminResetCmd);
        let admin_node = CommandNode::literal("admin")
            .then(CommandNode::literal("grant").then(grant_target))
            .then(CommandNode::literal("addxp").then(addxp_target))
            .then(CommandNode::literal("reset").then(reset_target))
            .then(CommandNode::literal("reload").execute(SkillsAdminReloadCmd));

        cmd = cmd.then(admin_node).execute(SkillsOpenCmd {
            branch_override: None,
            use_page_arg: false,
        });
        context.register_command(cmd, PERM_USE.to_string()).await;

        context.register_event_handler::<PlayerJoinEvent, _>(
            JoinHandler,
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<PlayerRespawnEvent, _>(
            RespawnHandler,
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<PlayerLeaveEvent, _>(
            LeaveHandler,
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<InventoryCloseEvent, _>(
            InventoryCloseHandler,
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<PlayerItemHeldEvent, _>(
            ItemHeldHandler,
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<PlayerSwapHandsEvent, _>(
            SwapHandsHandler,
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<InventoryClickEvent, _>(
            InventoryClickHandler,
            EventPriority::High,
            true,
        );
        context.register_event_handler::<BlockPlaceEvent, _>(
            BlockPlaceHandler,
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<BlockBreakEvent, _>(
            BlockBreakHandler,
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<PlayerHarvestBlockEvent, _>(
            HarvestHandler,
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<PlayerFishEvent, _>(
            FishHandler,
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<PlayerDropItemEvent, _>(
            DropItemHandler,
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<PlayerItemConsumeEvent, _>(
            ConsumeHandler,
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<PlayerExpChangeEvent, _>(
            ExpChangeHandler,
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<EntityDamageByEntityEvent, _>(
            DamageHandler,
            EventPriority::Normal,
            true,
        );
        context.register_event_handler::<EntityDeathEvent, _>(
            DeathHandler,
            EventPriority::Normal,
            false,
        );

        let refresh_ticks = current_config().hotbar_bar_refresh_ticks;
        start_actionbar_task(refresh_ticks);
        info!(
            "NXSkills v{PLUGIN_VERSION} (build {PLUGIN_BUILD}) by {PLUGIN_AUTHOR} loaded (requires NXCore; 8 branches, 80 nodes). Run /sk in-game."
        );
        Ok(())
    }

    async fn on_unload(&self, _context: Context) -> Result<()> {
        if let Ok(mut slot) = BAR_TASK_ID.lock()
            && let Some(task_id) = slot.take()
        {
            scheduler::cancel_task(task_id);
        }
        if DATA_DIR_WRITABLE.load(Ordering::Relaxed)
            && let (Some(dir), Ok(board)) = (current_data_dir(), LEADERBOARD.lock().map(|b| b.clone()))
            && !board.is_empty()
            && let Err(err) = save_leaderboard(&dir, &board)
        {
            warn!("{err}");
        }
        Ok(())
    }
}

register_plugin!(NxSkillsPlugin);
