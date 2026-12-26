mod config;
mod gui;
mod i18n;
mod richtext;
mod skills;
mod storage;

use std::borrow::Cow;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use pumpkin_plugin_api::{
    Context, Enchantment, EntityType, EventHandler, EventPriority, EventRef, Inventory, ItemStack,
    ItemStackExt, Plugin, PluginMetadata, Result, Screen, Server, TextComponent,
    command::{
        Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, CommandSuggestion,
        CommandSuggestions, ConsumedArgs, StringType, SuggestionRequest,
    },
    commands::{CommandHandler, CommandSuggestionHandler},
    common::{BlockPos, GameMode, RgbColor},
    events::{
        BlockBreakEvent, BlockPistonExtendEvent, BlockPistonRetractEvent, BlockPlaceEvent,
        EntityDamageByEntityEvent, EntityDeathEvent, InventoryClickEvent, InventoryCloseEvent,
        PlayerDropItemEvent, PlayerExpChangeEvent, PlayerFishEvent, PlayerHarvestBlockEvent,
        PlayerItemConsumeEvent, PlayerItemHeldEvent, PlayerJoinEvent, PlayerLeaveEvent,
        PlayerRespawnEvent, PlayerSwapHandsEvent,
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
    load_placed_blocks, save_leaderboard, save_placed_blocks, top_entries,
};
use crate::gui::{build_skill_slots, colored_bar, create_skill_gui};
use crate::i18n::{branch_label, skill_name, tr};
use crate::skills::{
    BlockDropKind, Branch, CONSUME_FIRST_CHECK_TICKS, CONSUME_MAX_POLLS,
    CONSUME_POLL_INTERVAL_TICKS, ConsumeEventOutcome, ConsumePollOutcome, PendingConsume,
    PlayerSkills, SLOT_BACK_TO_HUB, SLOT_CLOSE, SLOT_FELLER_TOGGLE, SLOT_JUMP_BACK,
    SLOT_JUMP_NEXT, SLOT_NEXT_PAGE, SLOT_POINTS, SLOT_PREV_PAGE, SLOT_RESET, SLOT_VEIN_TOGGLE,
    StatTotals, UpgradeError, XpSource, apply_consume_event, bonus_crop_drop, bonus_dig_drop,
    bonus_ore_drop, classify_block, evaluate_consume_poll, is_crop_mature, normalize_item_key,
    pick_from, reset_cooldown_remaining, should_proc_bonus_x10, skill_by_branch_page_slot,
    skill_def,
};
use crate::storage::{
    active_bonus_summary_totals, apply_attributes_totals, apply_axe_attributes_totals,
    load_player_skills, save_player_skills,
};

type UuidKey = (u64, u64);
type CompactBlockKey = (u16, i32, i32, i32);

const PLUGIN_AUTHOR: &str = "JustSEMI";
const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");
const PERM_ROOT: &str = "nxskills:command";
const PERM_MENU: &str = "nxskills:command.menu";
const PERM_INFO: &str = "nxskills:command.info";
const PERM_TOP: &str = "nxskills:command.top";
const PERM_RESET: &str = "nxskills:command.reset";
const PERM_RESET_OTHERS: &str = "nxskills:command.reset.others";
const PERM_BAR: &str = "nxskills:command.bar";
const PERM_VEIN: &str = "nxskills:command.vein";
const PERM_FELLER: &str = "nxskills:command.feller";
const PERM_HELP: &str = "nxskills:command.help";
const PERM_GRANT: &str = "nxskills:command.grant";
const PERM_ADDXP: &str = "nxskills:command.addxp";
const PERM_RELOAD: &str = "nxskills:command.reload";

async fn require_perm(sender: &CommandSender, node: &str) -> std::result::Result<(), CommandError> {
    if sender.is_console() || sender.has_permission(node.to_string()).await {
        Ok(())
    } else {
        Err(CommandError::PermissionDenied)
    }
}
const MAX_TRACKED_HITS: usize = 512;
const MAX_HIT_CONTRIBUTORS: usize = 4;
const HIT_TTL_SECS: u64 = 30;
const MAX_PLACED_BLOCKS: usize = 32_768;
const PLACED_FLUSH_INTERVAL_SECS: u64 = 60;
const PLAYER_FLUSH_INTERVAL_SECS: u64 = 30;
const LEADERBOARD_FLUSH_INTERVAL_SECS: u64 = 30;
const NXAUTH_CACHE_TTL_SECS: u64 = 15;
const FISH_ENTITY_COOLDOWN_SECS: u64 = 10;
// Skip at most 1 refresh cycle during flashes so vanilla's ~60-tick fade never leaves a blank gap.
const BAR_FLASH_SKIP_CYCLES: u8 = 1;

const COLOR_CREAM: RgbColor = RgbColor { r: 0xF4, g: 0xF2, b: 0xF8 };
const COLOR_ACCENT: RgbColor = RgbColor { r: 0xB7, g: 0x84, b: 0xF7 };
const COLOR_DONE: RgbColor = RgbColor { r: 0x86, g: 0xE0, b: 0xA3 };
const COLOR_MUTED: RgbColor = RgbColor { r: 0x9C, g: 0x94, b: 0xA8 };
const COLOR_WARN: RgbColor = RgbColor { r: 0xF2, g: 0x7D, b: 0x8F };
const LEVELUP_RULE: &str = "------------------------";

struct OpenMenuState {
    branch: Option<Branch>,
    page: u8,
    confirm_reset: bool,
    inv: Arc<Inventory>,
    seq: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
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
    unlocked: usize,
    total_skills: usize,
    skip_cycles: u8,
}

struct BarCacheEntry {
    snap: BarSnapshot,
    branch: Branch,
    json: String,
}

#[derive(Clone, PartialEq, Eq)]
struct PushedNxVar {
    name: String,
    level: u32,
    max_level: u32,
    cur_xp: u64,
    next_xp: u64,
    total_xp: u64,
    xp_pct: u32,
    available_points: u32,
    unlocked: usize,
    total_skills: usize,
}

struct CachedPlayerSkills {
    skills: PlayerSkills,
    totals: StatTotals,
    dirty: bool,
    version: u64,
}

struct HitEntry {
    last_attacker: Uuid,
    ts: u64,
    is_slime_like: bool,
    contributors: Vec<(Uuid, f32)>,
}

impl BarSnapshot {
    fn from_skills(skills: &PlayerSkills, cfg: &PluginConfig, skip_cycles: u8) -> Self {
        let (level, cur_xp, next_xp) =
            skills.xp_progress_with(cfg.max_level, cfg.base_xp_per_level, cfg.xp_step_per_level);
        let (unlocked, total_skills) = skills.total_unlocked_count();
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
            unlocked,
            total_skills,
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
    world_to_id: HashMap<String, u16>,
    id_to_world: Vec<String>,
    entries: HashMap<CompactBlockKey, u64>,
    // Sequence queue for O(1) FIFO eviction; stale removed keys are skipped lazily.
    order: VecDeque<(u64, CompactBlockKey)>,
    next_seq: u64,
    dirty: bool,
    mutation_seq: u64,
}

impl PlacedBlockCache {
    fn new() -> Self {
        Self {
            world_to_id: HashMap::new(),
            id_to_world: Vec::new(),
            entries: HashMap::new(),
            order: VecDeque::new(),
            next_seq: 1,
            dirty: false,
            mutation_seq: 0,
        }
    }

    fn world_id(&self, world_name: &str) -> Option<u16> {
        self.world_to_id.get(world_name).copied()
    }

    fn intern_world(&mut self, world_name: &str) -> Option<u16> {
        if let Some(&id) = self.world_to_id.get(world_name) {
            return Some(id);
        }
        let id = u16::try_from(self.id_to_world.len()).ok()?;
        self.id_to_world.push(world_name.to_string());
        self.world_to_id.insert(world_name.to_string(), id);
        Some(id)
    }

    fn mark_dirty(&mut self) {
        self.dirty = true;
        self.mutation_seq = self.mutation_seq.saturating_add(1);
    }

    fn maybe_compact(&mut self) {
        if self.order.len() > MAX_PLACED_BLOCKS.saturating_mul(2)
            || (self.order.len() > 2048 && self.order.len() > self.entries.len().saturating_mul(4))
        {
            self.order
                .retain(|(seq, key)| self.entries.get(key) == Some(seq));
        }
    }

    fn evict_for_insert(&mut self) {
        while self.entries.len() >= MAX_PLACED_BLOCKS {
            let Some((seq, key)) = self.order.pop_front() else {
                break;
            };
            if self.entries.get(&key) == Some(&seq) {
                self.entries.remove(&key);
            }
        }
    }

    fn record(&mut self, world_name: &str, x: i32, y: i32, z: i32) {
        let Some(wid) = self.intern_world(world_name) else {
            return;
        };
        let key = (wid, x, y, z);
        if self.entries.contains_key(&key) {
            return;
        }
        self.evict_for_insert();
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.entries.insert(key, seq);
        self.order.push_back((seq, key));
        self.maybe_compact();
        self.mark_dirty();
    }

    fn take(&mut self, world_name: &str, x: i32, y: i32, z: i32) -> bool {
        let Some(wid) = self.world_id(world_name) else {
            return false;
        };
        if self.entries.remove(&(wid, x, y, z)).is_some() {
            self.mark_dirty();
            true
        } else {
            false
        }
    }

    fn contains_id(&self, wid: u16, x: i32, y: i32, z: i32) -> bool {
        self.entries.contains_key(&(wid, x, y, z))
    }

    fn shift_blocks(&mut self, world_name: &str, blocks: &[BlockPos], dx: i32, dy: i32, dz: i32) {
        let Some(wid) = self.world_id(world_name) else {
            return;
        };
        let mut moved = Vec::new();
        for pos in blocks {
            let old_key = (wid, pos.x, pos.y, pos.z);
            if self.entries.remove(&old_key).is_some() {
                moved.push((
                    wid,
                    pos.x.saturating_add(dx),
                    pos.y.saturating_add(dy),
                    pos.z.saturating_add(dz),
                ));
            }
        }
        if moved.is_empty() {
            return;
        }
        // Remove all old positions before inserting destinations so pushed neighbors do not collide.
        for new_key in moved {
            if !self.entries.contains_key(&new_key) {
                self.evict_for_insert();
            }
            let seq = self.next_seq;
            self.next_seq = self.next_seq.saturating_add(1);
            self.entries.insert(new_key, seq);
            self.order.push_back((seq, new_key));
        }
        self.maybe_compact();
        self.mark_dirty();
    }

    fn load_from(&mut self, worlds: Vec<String>, blocks: Vec<CompactBlockKey>) {
        self.world_to_id.clear();
        self.id_to_world.clear();
        self.entries.clear();
        self.order.clear();
        self.next_seq = 1;
        for (idx, name) in worlds.into_iter().enumerate() {
            if !name.is_empty() && let Ok(id) = u16::try_from(idx) {
                self.world_to_id.insert(name.clone(), id);
            }
            self.id_to_world.push(name);
        }
        for (wid, x, y, z) in blocks {
            if !self
                .id_to_world
                .get(wid as usize)
                .is_some_and(|w| !w.is_empty())
            {
                continue;
            }
            let key = (wid, x, y, z);
            if self.entries.contains_key(&key) {
                continue;
            }
            self.evict_for_insert();
            let seq = self.next_seq;
            self.next_seq = self.next_seq.saturating_add(1);
            self.entries.insert(key, seq);
            self.order.push_back((seq, key));
        }
        self.dirty = false;
        self.mutation_seq = 0;
    }

    fn snapshot_if_dirty(&self) -> Option<(Vec<String>, Vec<CompactBlockKey>, u64)> {
        if !self.dirty {
            return None;
        }
        let mut live: Vec<(u64, CompactBlockKey)> =
            self.entries.iter().map(|(&k, &s)| (s, k)).collect();
        live.sort_unstable_by_key(|&(s, _)| s);
        let blocks = live.into_iter().map(|(_, k)| k).collect();
        Some((self.id_to_world.clone(), blocks, self.mutation_seq))
    }

    fn mark_saved(&mut self, saved_seq: u64) {
        if self.mutation_seq == saved_seq {
            self.dirty = false;
        }
    }
}

static CONFIG: LazyLock<Mutex<Arc<PluginConfig>>> =
    LazyLock::new(|| Mutex::new(Arc::new(PluginConfig::default())));

static DATA_DIR: LazyLock<Mutex<Option<PathBuf>>> = LazyLock::new(|| Mutex::new(None));

static LEADERBOARD: LazyLock<Mutex<HashMap<String, LeaderboardEntry>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

static PLAYER_CACHE: LazyLock<Mutex<HashMap<UuidKey, CachedPlayerSkills>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

static OPEN_MENUS: LazyLock<Mutex<HashMap<UuidKey, OpenMenuState>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static NEXT_MENU_SEQ: AtomicU64 = AtomicU64::new(1);

static LAST_BRANCH: LazyLock<Mutex<HashMap<UuidKey, Branch>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

static BAR_CACHE: LazyLock<Mutex<HashMap<UuidKey, BarCacheEntry>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

static LAST_PUSHED_NXVARS: LazyLock<Mutex<HashMap<UuidKey, PushedNxVar>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

static FISH_ENTITY_COOLDOWN: LazyLock<Mutex<HashMap<UuidKey, u64>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

static BAR_TASK_ID: LazyLock<Mutex<Option<u32>>> = LazyLock::new(|| Mutex::new(None));
static BAR_LOGGED_ONCE: AtomicBool = AtomicBool::new(false);
static DATA_DIR_RETRY_AT: AtomicU64 = AtomicU64::new(0);
static DATA_DIR_FAIL_COUNT: AtomicU32 = AtomicU32::new(0);
static LEADERBOARD_DIRTY: AtomicBool = AtomicBool::new(false);
static LAST_LEADERBOARD_SAVE: AtomicU64 = AtomicU64::new(0);
static LAST_PLACED_SAVE: AtomicU64 = AtomicU64::new(0);
static LAST_PLAYER_SAVE: AtomicU64 = AtomicU64::new(0);
static NXAUTH_LOADED: AtomicBool = AtomicBool::new(false);
static NXAUTH_CHECKED_AT: AtomicU64 = AtomicU64::new(0);

static HIT_WORLD_IDS: LazyLock<Mutex<HashMap<String, u16>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

// Tracks (world_id, entity_id) -> hit contributors because EntityDeathEvent carries no killer UUID or world.
static RECENT_HITS: LazyLock<Mutex<HashMap<(u16, i32), HitEntry>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

// Persisted bounded FIFO cache blocks place-and-break XP farming across restarts.
static PLACED_BLOCKS: LazyLock<Mutex<PlacedBlockCache>> =
    LazyLock::new(|| Mutex::new(PlacedBlockCache::new()));

// Re-entrancy guard while Vein Miner / Tree Feller breaks neighbor blocks via player.break_block.
static BREAK_CHAIN_GUARD: LazyLock<Mutex<HashSet<UuidKey>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));

// Pumpkin may emit PlayerItemConsumeEvent before a food stack actually shrinks; verify item loss.
static PENDING_CONSUMES: LazyLock<Mutex<HashMap<UuidKey, PendingConsume>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static NEXT_CONSUME_TOKEN: AtomicU64 = AtomicU64::new(1);

fn can_write_data_dir(now: u64) -> bool {
    let retry_at = DATA_DIR_RETRY_AT.load(Ordering::Relaxed);
    retry_at == 0 || now >= retry_at
}

fn record_data_write_ok() {
    DATA_DIR_FAIL_COUNT.store(0, Ordering::Relaxed);
    DATA_DIR_RETRY_AT.store(0, Ordering::Relaxed);
}

fn record_data_write_err(err: &str, label: &str, now: u64) {
    let fails = DATA_DIR_FAIL_COUNT.fetch_add(1, Ordering::Relaxed).saturating_add(1);
    let backoff = match fails {
        1 => 10,
        2 => 30,
        3 => 60,
        4 => 120,
        _ => 300,
    };
    DATA_DIR_RETRY_AT.store(now.saturating_add(backoff), Ordering::Relaxed);
    warn!("{err} ({label}); retrying disk writes in {backoff}s.");
}

fn is_nxauth_loaded(server: &Server, force_refresh: bool) -> bool {
    let now = now_unix_secs();
    let checked = NXAUTH_CHECKED_AT.load(Ordering::Relaxed);
    if !force_refresh && checked != 0 && now.saturating_sub(checked) < NXAUTH_CACHE_TTL_SECS {
        return NXAUTH_LOADED.load(Ordering::Relaxed);
    }
    let loaded = server
        .get_all_permissions()
        .iter()
        .any(|p| p.node.starts_with("nxauth:"));
    NXAUTH_LOADED.store(loaded, Ordering::Relaxed);
    NXAUTH_CHECKED_AT.store(now, Ordering::Relaxed);
    loaded
}

async fn is_player_unauth(server: &Server, key: UuidKey) -> bool {
    if !is_nxauth_loaded(server, false) {
        return false;
    }
    let query = format!("is_unauth:{:016x}:{:016x}", key.0, key.1).into_bytes();
    match pumpkin_plugin_api::host::ipc::send_ipc_message("nxauth".to_string(), query).await {
        Ok(Ok(reply)) => reply.first() == Some(&b'1'),
        // Fail closed on transient IPC errors while NXAuth is loaded.
        _ => true,
    }
}

async fn ensure_cached_skills(player: &Player, default_show_bar: bool) -> (PlayerSkills, StatTotals) {
    let key = uuid_key(player.get_id());
    if let Ok(cache) = PLAYER_CACHE.lock()
        && let Some(entry) = cache.get(&key)
    {
        return (entry.skills.clone(), entry.totals.clone());
    }
    let (loaded, needs_save) = load_player_skills(player, default_show_bar).await;
    let computed_totals = loaded.compute_totals();
    let (skills, totals, flush_migration) = {
        let Ok(mut cache) = PLAYER_CACHE.lock() else {
            return (loaded, computed_totals);
        };
        let mut inserted = false;
        let entry = cache.entry(key).or_insert_with(|| {
            inserted = true;
            CachedPlayerSkills {
                skills: loaded,
                totals: computed_totals,
                dirty: needs_save,
                version: u64::from(needs_save),
            }
        });
        (
            entry.skills.clone(),
            entry.totals.clone(),
            inserted && needs_save,
        )
    };
    if flush_migration {
        flush_player_skills(player).await;
    }
    (skills, totals)
}

async fn mutate_player_skills<R>(
    player: &Player,
    default_show_bar: bool,
    f: impl FnOnce(&mut PlayerSkills) -> (R, bool, bool),
) -> (R, PlayerSkills, StatTotals) {
    let key = uuid_key(player.get_id());
    let _ = ensure_cached_skills(player, default_show_bar).await;
    let Ok(mut cache) = PLAYER_CACHE.lock() else {
        let mut tmp = PlayerSkills {
            show_bar: default_show_bar,
            ..PlayerSkills::default()
        };
        let (res, _, _) = f(&mut tmp);
        let totals = tmp.compute_totals();
        return (res, tmp, totals);
    };
    let entry = cache.entry(key).or_insert_with(|| {
        let skills = PlayerSkills {
            show_bar: default_show_bar,
            ..PlayerSkills::default()
        };
        let totals = skills.compute_totals();
        CachedPlayerSkills {
            skills,
            totals,
            dirty: false,
            version: 0,
        }
    });
    let (res, recompute_totals, mark_dirty) = f(&mut entry.skills);
    if recompute_totals {
        entry.totals = entry.skills.compute_totals();
    }
    if mark_dirty {
        entry.dirty = true;
        entry.version = entry.version.saturating_add(1);
    }
    (res, entry.skills.clone(), entry.totals.clone())
}

async fn flush_player_skills(player: &Player) {
    let key = uuid_key(player.get_id());
    let snapshot = {
        let Ok(cache) = PLAYER_CACHE.lock() else {
            return;
        };
        let Some(entry) = cache.get(&key) else {
            return;
        };
        if !entry.dirty {
            return;
        }
        (entry.skills.clone(), entry.version)
    };
    save_player_skills(player, &snapshot.0).await;
    if let Ok(mut cache) = PLAYER_CACHE.lock()
        && let Some(entry) = cache.get_mut(&key)
        && entry.version == snapshot.1
    {
        entry.dirty = false;
    }
}

async fn flush_and_evict_player(player: &Player) {
    let key = uuid_key(player.get_id());
    for _ in 0..3 {
        let snapshot = {
            let Ok(mut cache) = PLAYER_CACHE.lock() else {
                return;
            };
            let Some(entry) = cache.get(&key) else {
                return;
            };
            if !entry.dirty {
                cache.remove(&key);
                return;
            }
            (entry.skills.clone(), entry.version)
        };
        save_player_skills(player, &snapshot.0).await;
        if let Ok(mut cache) = PLAYER_CACHE.lock() {
            if cache.get(&key).is_some_and(|e| e.version == snapshot.1) {
                cache.remove(&key);
                return;
            }
        }
    }
}

async fn flush_all_dirty_players(server: &Server) {
    let dirty_players: Vec<Player> = {
        let Ok(cache) = PLAYER_CACHE.lock() else {
            return;
        };
        if !cache.values().any(|e| e.dirty) {
            return;
        }
        server
            .get_all_players()
            .into_iter()
            .filter(|p| {
                let k = uuid_key(p.get_id());
                cache.get(&k).is_some_and(|e| e.dirty)
            })
            .collect()
    };
    for player in dirty_players {
        flush_player_skills(&player).await;
    }
}

fn flush_placed_blocks_if_dirty(force: bool) {
    let now = now_unix_secs();
    if !force && now.saturating_sub(LAST_PLACED_SAVE.load(Ordering::Relaxed)) < PLACED_FLUSH_INTERVAL_SECS {
        return;
    }
    if !can_write_data_dir(now) {
        return;
    }
    let Some(dir) = current_data_dir() else {
        return;
    };
    let snapshot = PLACED_BLOCKS
        .lock()
        .ok()
        .and_then(|c| c.snapshot_if_dirty());
    let Some((worlds, blocks, seq)) = snapshot else {
        return;
    };
    LAST_PLACED_SAVE.store(now, Ordering::Relaxed);
    match save_placed_blocks(&dir, &worlds, &blocks) {
        Ok(()) => {
            record_data_write_ok();
            if let Ok(mut cache) = PLACED_BLOCKS.lock() {
                cache.mark_saved(seq);
            }
        }
        Err(err) => record_data_write_err(&err, "placed_blocks.tsv", now),
    }
}

fn flush_leaderboard_if_dirty(cfg: &PluginConfig, force: bool) {
    if !cfg.leaderboard_enabled || !LEADERBOARD_DIRTY.load(Ordering::Relaxed) {
        return;
    }
    let now = now_unix_secs();
    if !force
        && now.saturating_sub(LAST_LEADERBOARD_SAVE.load(Ordering::Relaxed))
            < LEADERBOARD_FLUSH_INTERVAL_SECS
    {
        return;
    }
    if !can_write_data_dir(now) {
        return;
    }
    let Some(dir) = current_data_dir() else {
        return;
    };
    let snapshot = LEADERBOARD
        .lock()
        .ok()
        .map(|board| board.clone())
        .filter(|b| !b.is_empty());
    let Some(data) = snapshot else {
        LEADERBOARD_DIRTY.store(false, Ordering::Relaxed);
        return;
    };
    LAST_LEADERBOARD_SAVE.store(now, Ordering::Relaxed);
    match save_leaderboard(&dir, &data) {
        Ok(()) => {
            LEADERBOARD_DIRTY.store(false, Ordering::Relaxed);
            record_data_write_ok();
        }
        Err(err) => record_data_write_err(&err, "leaderboard.tsv", now),
    }
}

fn eq_item_key(raw: &str, target_lower: &str) -> bool {
    let trimmed = raw.trim();
    let stripped = if trimmed.len() >= 10 && trimmed[..10].eq_ignore_ascii_case("minecraft:") {
        &trimmed[10..]
    } else {
        trimmed
    };
    stripped.eq_ignore_ascii_case(target_lower)
}

fn clear_pending_consume(key: &UuidKey) {
    if let Ok(mut pending) = PENDING_CONSUMES.lock() {
        pending.remove(key);
    }
}

async fn count_player_item(player: &Player, target_key: &str) -> u32 {
    let inv = player.get_inventory();
    let mut total = 0u32;
    if let Some(offhand) = inv.get_off_hand()
        && eq_item_key(&offhand.get_registry_key().await, target_key)
    {
        total = total.saturating_add(u32::from(offhand.get_count().await));
    }
    let qualified = format!("minecraft:{target_key}");
    total.saturating_add(inv.as_inventory().count_item(&qualified))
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

fn current_config() -> Arc<PluginConfig> {
    CONFIG
        .lock()
        .map(|c| Arc::clone(&c))
        .unwrap_or_else(|_| Arc::new(PluginConfig::default()))
}

fn current_data_dir() -> Option<PathBuf> {
    DATA_DIR.lock().ok().and_then(|d| d.clone())
}

fn uuid_key(id: Uuid) -> UuidKey {
    (id.high, id.low)
}

fn rgb_text(text: &str, color: RgbColor) -> TextComponent {
    TextComponent::text(text).color_rgb(color).bold(false).italic(false)
}

fn styled_text(raw: &str, default_color: RgbColor, default_bold: bool) -> TextComponent {
    let base = crate::richtext::HexRgb {
        r: default_color.r,
        g: default_color.g,
        b: default_color.b,
    };
    let spans = crate::richtext::parse_styled_spans(raw, base);
    let mut root = TextComponent::text("").bold(false).italic(false);
    for span in spans {
        root = root.add_child(
            TextComponent::text(&span.text)
                .color_rgb(RgbColor {
                    r: span.color.r,
                    g: span.color.g,
                    b: span.color.b,
                })
                .bold(span.bold || default_bold)
                .italic(span.italic),
        );
    }
    root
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

fn sync_leaderboard_entry(player: &Player, skills: &PlayerSkills, cfg: &PluginConfig, force_persist: bool) {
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
    if let Ok(mut board) = LEADERBOARD.lock() {
        board.insert(uuid_str, entry);
        LEADERBOARD_DIRTY.store(true, Ordering::Relaxed);
    }
    flush_leaderboard_if_dirty(cfg, force_persist);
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

fn sanitize_ipc_field(raw: &str) -> Cow<'_, str> {
    if raw.contains(['\t', '\r', '\n', '=']) {
        Cow::Owned(
            raw.chars()
                .filter(|c| !matches!(c, '\t' | '\r' | '\n' | '='))
                .collect(),
        )
    } else {
        Cow::Borrowed(raw)
    }
}

fn bar_component_from_cache(json: &str, snap: &BarSnapshot, branch: Branch) -> TextComponent {
    if !json.is_empty()
        && let Ok(comp) = TextComponent::from_json(json)
    {
        return comp;
    }
    format_hotbar_bar(snap, branch)
}

async fn update_bar_cache(
    server: &Server,
    player: &Player,
    skills: &PlayerSkills,
    cfg: &PluginConfig,
    branch_hint: Option<Branch>,
    skip: u8,
) {
    let key = uuid_key(player.get_id());
    let unauth = is_player_unauth(server, key).await;
    update_bar_cache_with_auth(player, skills, cfg, branch_hint, skip, unauth);
}

fn update_bar_cache_with_auth(
    player: &Player,
    skills: &PlayerSkills,
    cfg: &PluginConfig,
    branch_hint: Option<Branch>,
    skip: u8,
    unauth: bool,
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
    let mut send_comp = None;
    if let Ok(mut cache) = BAR_CACHE.lock() {
        let reuse = cache
            .get(&key)
            .filter(|e| e.branch == branch && e.snap.show_bar == snap.show_bar && e.snap.lang == snap.lang && e.snap.level == snap.level && e.snap.max_level == snap.max_level && e.snap.cur_xp == snap.cur_xp && e.snap.next_xp == snap.next_xp && e.snap.total_xp == snap.total_xp && e.snap.xp_pct == snap.xp_pct && e.snap.available_points == snap.available_points)
            .map(|e| e.json.clone());
        let cached_json = match reuse {
            Some(j) => j,
            None => {
                if snap.show_bar {
                    format_hotbar_bar(&snap, branch).to_json()
                } else {
                    String::new()
                }
            }
        };
        if skip == 0 && !unauth && snap.show_bar {
            send_comp = Some(bar_component_from_cache(&cached_json, &snap, branch));
        }
        cache.insert(
            key,
            BarCacheEntry {
                snap,
                branch,
                json: cached_json,
            },
        );
    }
    if skip == 0 && !unauth {
        if let Some(comp) = send_comp {
            player.send_system_message(comp, true);
        } else {
            player.send_system_message(TextComponent::text(""), true);
        }
    }
}

async fn mark_flash(
    server: &Server,
    player: &Player,
    skills: &PlayerSkills,
    cfg: &PluginConfig,
    branch_hint: Option<Branch>,
    msg: TextComponent,
) {
    let key = uuid_key(player.get_id());
    if is_player_unauth(server, key).await {
        update_bar_cache_with_auth(player, skills, cfg, branch_hint, BAR_FLASH_SKIP_CYCLES, true);
        return;
    }
    update_bar_cache_with_auth(player, skills, cfg, branch_hint, BAR_FLASH_SKIP_CYCLES, false);
    player.send_system_message(msg, true);
}

static VARS_REGISTERED: AtomicBool = AtomicBool::new(false);

async fn push_nxvar_skills(key: UuidKey, raw_name: &str, snap: &BarSnapshot) {
    let clean_name = sanitize_ipc_field(raw_name);
    let next_state = PushedNxVar {
        name: clean_name.to_string(),
        level: snap.level,
        max_level: snap.max_level,
        cur_xp: snap.cur_xp,
        next_xp: snap.next_xp,
        total_xp: snap.total_xp,
        xp_pct: snap.xp_pct,
        available_points: snap.available_points,
        unlocked: snap.unlocked,
        total_skills: snap.total_skills,
    };
    if VARS_REGISTERED.load(Ordering::Relaxed)
        && LAST_PUSHED_NXVARS
            .lock()
            .ok()
            .is_some_and(|map| map.get(&key) == Some(&next_state))
    {
        return;
    }
    if !VARS_REGISTERED.load(Ordering::Relaxed) {
        let reg = b"nxvar:register\tnxskills\tlevel,max_level,xp,next_xp,total_xp,xp_pct,points,unlocked,total_skills\tNXSkills level, XP, and points".to_vec();
        if let Ok(Ok(_)) =
            pumpkin_plugin_api::host::ipc::send_ipc_message("nxcore".to_string(), reg).await
        {
            VARS_REGISTERED.store(true, Ordering::Relaxed);
        } else {
            return;
        }
    }
    let uid = format!("{:016x}{:016x}", key.0, key.1);
    let payload = format!(
        "nxvar:set_player\t{uid}\t{}\tnxskills\tlevel={}\tmax_level={}\txp={}\tnext_xp={}\ttotal_xp={}\txp_pct={}%\tpoints={}\tunlocked={}\ttotal_skills={}",
        clean_name,
        snap.level,
        snap.max_level,
        snap.cur_xp,
        snap.next_xp,
        snap.total_xp,
        snap.xp_pct,
        snap.available_points,
        snap.unlocked,
        snap.total_skills
    )
    .into_bytes();
    match pumpkin_plugin_api::host::ipc::send_ipc_message("nxcore".to_string(), payload).await {
        Ok(Ok(_)) => {
            if let Ok(mut pushed) = LAST_PUSHED_NXVARS.lock() {
                pushed.insert(key, next_state);
            }
        }
        _ => {
            VARS_REGISTERED.store(false, Ordering::Relaxed);
            if let Ok(mut pushed) = LAST_PUSHED_NXVARS.lock() {
                pushed.clear();
            }
        }
    }
}

async fn clear_nxvar_player(key: UuidKey) {
    if let Ok(mut pushed) = LAST_PUSHED_NXVARS.lock() {
        pushed.remove(&key);
    }
    let uid = format!("{:016x}{:016x}", key.0, key.1);
    let payload = format!("nxvar:clear_player\t{uid}").into_bytes();
    if !matches!(
        pumpkin_plugin_api::host::ipc::send_ipc_message("nxcore".to_string(), payload).await,
        Ok(Ok(_))
    ) {
        VARS_REGISTERED.store(false, Ordering::Relaxed);
    }
}

fn start_actionbar_task(refresh_ticks: u64) {
    let period = refresh_ticks.clamp(10, 100);
    let task_id =
        scheduler::schedule_repeating_task(20, period, |server| async move {
            let now = now_unix_secs();
            if now.saturating_sub(LAST_PLAYER_SAVE.load(Ordering::Relaxed)) >= PLAYER_FLUSH_INTERVAL_SECS {
                LAST_PLAYER_SAVE.store(now, Ordering::Relaxed);
                flush_all_dirty_players(&server).await;
            }
            let cfg = current_config();
            flush_placed_blocks_if_dirty(false);
            flush_leaderboard_if_dirty(&cfg, false);

            let players = server.get_all_players();
            if players.is_empty() {
                if let Ok(mut cache) = BAR_CACHE.lock() {
                    cache.clear();
                }
                if let Ok(mut pushed) = LAST_PUSHED_NXVARS.lock() {
                    pushed.clear();
                }
                return;
            }

            let mut online_keys = HashSet::with_capacity(players.len());
            let mut missing_indices = Vec::new();
            let mut entries: Vec<(usize, UuidKey, String, BarSnapshot, Branch, String, bool)> =
                Vec::with_capacity(players.len());

            if let Ok(mut cache) = BAR_CACHE.lock() {
                for (idx, player) in players.iter().enumerate() {
                    let key = uuid_key(player.get_id());
                    online_keys.insert(key);
                    match cache.get_mut(&key) {
                        Some(entry) => {
                            let should_draw = if !entry.snap.show_bar {
                                false
                            } else if entry.snap.skip_cycles > 0 {
                                entry.snap.skip_cycles -= 1;
                                false
                            } else {
                                true
                            };
                            entries.push((
                                idx,
                                key,
                                player.get_name(),
                                entry.snap,
                                entry.branch,
                                entry.json.clone(),
                                should_draw,
                            ));
                        }
                        None => missing_indices.push((idx, key)),
                    }
                }
                cache.retain(|k, _| online_keys.contains(k));
            }
            if let Ok(mut pushed) = LAST_PUSHED_NXVARS.lock() {
                pushed.retain(|k, _| online_keys.contains(k));
            }

            for (idx, key) in missing_indices {
                if is_player_unauth(&server, key).await {
                    continue;
                }
                let player = &players[idx];
                let (skills, _) = ensure_cached_skills(player, cfg.hotbar_bar_default).await;
                update_bar_cache_with_auth(player, &skills, &cfg, None, 0, false);
                let snap = BarSnapshot::from_skills(&skills, &cfg, 0);
                push_nxvar_skills(key, &player.get_name(), &snap).await;
            }

            for (idx, key, name, snap, branch, json, should_draw) in entries {
                if is_player_unauth(&server, key).await {
                    continue;
                }
                push_nxvar_skills(key, &name, &snap).await;
                if should_draw {
                    let player = &players[idx];
                    if !BAR_LOGGED_ONCE.swap(true, Ordering::Relaxed) {
                        info!("NXSkills hotbar overlay tick active (sending to {name}).");
                    }
                    player.send_system_message(bar_component_from_cache(&json, &snap, branch), true);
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
    let had_open = OPEN_MENUS
        .lock()
        .ok()
        .is_some_and(|mut menus| menus.remove(&key).is_some());
    if had_open {
        // Close any previous menu before registering the new handle so close events do not wipe it.
        player.close_inventory().await;
    }

    let safe_page = branch.map_or(0, |b| page.min(b.page_count() - 1));
    if let (Some(b), Ok(mut last)) = (branch, LAST_BRANCH.lock()) {
        last.insert(key, b);
    }

    let seq = NEXT_MENU_SEQ.fetch_add(1, Ordering::Relaxed);
    let (gui, inv) = create_skill_gui(skills, cfg, branch, safe_page, confirm_reset).await;
    if let Ok(mut menus) = OPEN_MENUS.lock() {
        menus.insert(
            key,
            OpenMenuState {
                branch,
                page: safe_page,
                confirm_reset,
                inv: Arc::new(inv),
                seq,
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
    let (inv, my_seq) = {
        let Ok(mut menus) = OPEN_MENUS.lock() else {
            return;
        };
        let Some(state) = menus.get_mut(&key) else {
            drop(menus);
            open_menu(player, skills, cfg, branch, safe_page, confirm_reset).await;
            return;
        };
        let next_seq = NEXT_MENU_SEQ.fetch_add(1, Ordering::Relaxed);
        state.branch = branch;
        state.page = safe_page;
        state.confirm_reset = confirm_reset;
        state.seq = next_seq;
        (Arc::clone(&state.inv), next_seq)
    };

    if let (Some(b), Ok(mut last)) = (branch, LAST_BRANCH.lock()) {
        last.insert(key, b);
    }

    // Update the existing container inventory instead of reopening the window so the cursor stays put.
    let slots = build_skill_slots(skills, cfg, branch, safe_page, confirm_reset).await;
    let still_current = OPEN_MENUS
        .lock()
        .ok()
        .is_some_and(|menus| menus.get(&key).is_some_and(|s| s.seq == my_seq));
    if !still_current {
        return;
    }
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
            styled_text(&sub, COLOR_CREAM, false)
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
        player.show_title(styled_text(&title_str, COLOR_ACCENT, true));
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
        let template_json = TextComponent::text(&name)
            .color_rgb(COLOR_ACCENT)
            .bold(true)
            .italic(false)
            .add_child(rgb_text(mid_text, COLOR_MUTED))
            .add_child(
                TextComponent::text(&format!("{new_level}!"))
                    .color_rgb(COLOR_CREAM)
                    .bold(true)
                    .italic(false),
            )
            .to_json();
        for other in server_ref.get_all_players() {
            if uuid_key(other.get_id()) != self_id
                && let Ok(notice) = TextComponent::from_json(&template_json)
            {
                other.send_system_message(notice, false);
            }
        }
    }
}

async fn grant_xp(
    server_ref: &Server,
    player: &Player,
    branch: Branch,
    base_xp: u64,
) -> (PlayerSkills, StatTotals, Arc<PluginConfig>) {
    let cfg = current_config();
    let xp_mult = cfg.combined_xp_percent(branch.command_name_en());
    let ((gained, old_level, leveled_up), skills, totals) =
        mutate_player_skills(player, cfg.hotbar_bar_default, |skills| {
            let gained = skills.scaled_xp_accum(branch, base_xp, xp_mult);
            let old_level =
                skills.level_with(cfg.max_level, cfg.base_xp_per_level, cfg.xp_step_per_level);
            let leveled_up = if gained > 0 {
                skills.add_xp_with(
                    gained,
                    cfg.max_level,
                    cfg.base_xp_per_level,
                    cfg.xp_step_per_level,
                )
            } else {
                None
            };
            ((gained, old_level, leveled_up), false, true)
        })
        .await;

    if gained == 0 {
        return (skills, totals, cfg);
    }

    if leveled_up.is_some() {
        flush_player_skills(player).await;
    }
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
            mark_flash(server_ref, player, &skills, &cfg, Some(branch), short).await;
        } else {
            update_bar_cache(server_ref, player, &skills, &cfg, Some(branch), 0).await;
        }
    } else if skills.show_bar {
        let popup = rgb_text(
            &format!("+{gained} XP {}  |  ", branch_label(branch, cfg.lang)),
            branch_color(branch),
        )
        .add_child(format_hotbar_bar(&snap, branch));
        mark_flash(server_ref, player, &skills, &cfg, Some(branch), popup).await;
    } else {
        update_bar_cache(server_ref, player, &skills, &cfg, Some(branch), 0).await;
    }

    (skills, totals, cfg)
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

async fn tool_has_silk_touch(player: &Player) -> bool {
    let Some(item) = player.get_inventory().get_main_hand() else {
        return false;
    };
    item.get_enchantments()
        .await
        .into_iter()
        .any(|e| e.enchantment == Enchantment::SilkTouch && e.level > 0)
}

async fn sync_player_attributes(player: &Player, totals: &StatTotals) {
    apply_attributes_totals(player, totals);
    apply_axe_attributes_totals(player, totals, is_holding_axe(player).await);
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

fn hit_world_id(world_name: &str) -> Option<u16> {
    let Ok(mut map) = HIT_WORLD_IDS.lock() else {
        return None;
    };
    if let Some(&id) = map.get(world_name) {
        return Some(id);
    }
    let next = u16::try_from(map.len()).ok()?;
    map.insert(world_name.to_string(), next);
    Some(next)
}

fn record_hit(world_name: &str, entity_id: i32, attacker: Uuid, damage: f32, is_slime_like: bool) {
    if !damage.is_finite() || damage <= 0.0 {
        return;
    }
    let Some(wid) = hit_world_id(world_name) else {
        return;
    };
    let key = (wid, entity_id);
    let now = now_unix_secs();
    let Ok(mut hits) = RECENT_HITS.lock() else {
        return;
    };
    hits.retain(|_, entry| now.saturating_sub(entry.ts) <= HIT_TTL_SECS);
    if hits.len() >= MAX_TRACKED_HITS
        && !hits.contains_key(&key)
        && let Some(oldest_key) = hits
            .iter()
            .min_by_key(|(_, entry)| entry.ts)
            .map(|(&k, _)| k)
    {
        hits.remove(&oldest_key);
    }
    let entry = hits.entry(key).or_insert_with(|| HitEntry {
        last_attacker: attacker,
        ts: now,
        is_slime_like,
        contributors: Vec::with_capacity(MAX_HIT_CONTRIBUTORS),
    });
    entry.last_attacker = attacker;
    entry.ts = now;
    entry.is_slime_like = is_slime_like;
    if let Some((_, dmg)) = entry
        .contributors
        .iter_mut()
        .find(|(id, _)| id.high == attacker.high && id.low == attacker.low)
    {
        *dmg += damage;
    } else if entry.contributors.len() < MAX_HIT_CONTRIBUTORS {
        entry.contributors.push((attacker, damage));
    } else if let Some(min_slot) = entry
        .contributors
        .iter_mut()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        && damage > min_slot.1
    {
        *min_slot = (attacker, damage);
    }
}

fn take_hit(entity_id: i32) -> Option<(Uuid, bool)> {
    let now = now_unix_secs();
    let Ok(mut hits) = RECENT_HITS.lock() else {
        return None;
    };
    // EntityDeathEvent lacks target_world in Pumpkin 0.3.0 WIT, so pick the freshest matching entity_id.
    let best_key = hits
        .iter()
        .filter(|((_, eid), entry)| *eid == entity_id && now.saturating_sub(entry.ts) <= HIT_TTL_SECS)
        .max_by_key(|(_, entry)| entry.ts)
        .map(|(&k, _)| k)?;
    let entry = hits.remove(&best_key)?;
    let winner = entry
        .contributors
        .iter()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(entry.last_attacker, |&(id, _)| id);
    Some((winner, entry.is_slime_like))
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

    // Lock PLACED_BLOCKS once outside the synchronous BFS loop.
    let placed_guard = PLACED_BLOCKS.lock().ok();
    let placed_wid = placed_guard.as_ref().and_then(|c| c.world_id(world_id));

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
            if let (Some(c), Some(wid)) = (placed_guard.as_ref(), placed_wid)
                && c.contains_id(wid, next.x, next.y, next.z)
            {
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

    let placed_guard = PLACED_BLOCKS.lock().ok();
    let placed_wid = placed_guard.as_ref().and_then(|c| c.world_id(world_id));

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
                    if let (Some(c), Some(wid)) = (placed_guard.as_ref(), placed_wid)
                        && c.contains_id(wid, next.x, next.y, next.z)
                    {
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
        server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        require_perm(&sender, PERM_MENU).await?;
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
        if is_player_unauth(&server, uuid_key(player.get_id())).await {
            return Ok(0);
        }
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
        let (skills, totals) = ensure_cached_skills(&player, cfg.hotbar_bar_default).await;
        sync_player_attributes(&player, &totals).await;
        update_bar_cache_with_auth(&player, &skills, &cfg, self.branch_override, 0, false);
        open_menu(&player, &skills, &cfg, self.branch_override, page, false).await;
        Ok(1)
    }
}

struct SkillsVersionCmd;

impl CommandHandler for SkillsVersionCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        require_perm(&sender, PERM_HELP).await?;
        if let Some(player) = sender.as_player()
            && is_player_unauth(&server, uuid_key(player.get_id())).await
        {
            return Ok(0);
        }
        let lang = current_config().lang;
        sender.send_message(
            TextComponent::text(&format!("NXSkills v{PLUGIN_VERSION}"))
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
        server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        require_perm(&sender, PERM_HELP).await?;
        if let Some(player) = sender.as_player()
            && is_player_unauth(&server, uuid_key(player.get_id())).await
        {
            return Ok(0);
        }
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
        if sender.is_console()
            || sender.has_permission(PERM_GRANT.to_string()).await
            || sender.has_permission(PERM_ADDXP.to_string()).await
            || sender.has_permission(PERM_RESET_OTHERS.to_string()).await
            || sender.has_permission(PERM_RELOAD.to_string()).await
        {
            let admin_lines = match lang {
                Lang::Id => [
                    "/nxskills grant <nama> <1-50> : tambah poin bonus (OP)",
                    "/nxskills addxp <nama> <1-50000> [cabang] : tambah XP (OP)",
                    "/nxskills reset <nama> : reset skill pemain (OP)",
                    "/nxskills reload : muat ulang config.toml (OP)",
                ],
                Lang::En => [
                    "/nxskills grant <player> <1-50> : grant bonus points (OP)",
                    "/nxskills addxp <player> <1-50000> [branch] : grant XP (OP)",
                    "/nxskills reset <player> : reset a player's skills (OP)",
                    "/nxskills reload : reload config.toml (OP)",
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
        server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        require_perm(&sender, PERM_TOP).await?;
        if let Some(player) = sender.as_player()
            && is_player_unauth(&server, uuid_key(player.get_id())).await
        {
            return Ok(0);
        }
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
        server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        require_perm(&sender, PERM_INFO).await?;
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
        if is_player_unauth(&server, uuid_key(player.get_id())).await {
            return Ok(0);
        }
        let (skills, totals) = ensure_cached_skills(&player, cfg.hotbar_bar_default).await;
        let branch = last_branch_for(uuid_key(player.get_id()));
        let snap = BarSnapshot::from_skills(&skills, &cfg, 0);
        sender.send_message(format_hotbar_bar(&snap, branch));
        for line in active_bonus_summary_totals(
            &skills,
            &totals,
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
        server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        require_perm(&sender, PERM_BAR).await?;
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
        if is_player_unauth(&server, uuid_key(player.get_id())).await {
            return Ok(0);
        }
        let (_, skills, _) = mutate_player_skills(&player, cfg.hotbar_bar_default, |s| {
            s.show_bar = !s.show_bar;
            ((), false, true)
        })
        .await;
        flush_player_skills(&player).await;
        update_bar_cache_with_auth(&player, &skills, &cfg, None, 0, false);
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

fn apply_active_toggle(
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
        server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let node = match self.kind {
            ActiveToggle::Vein => PERM_VEIN,
            ActiveToggle::Feller => PERM_FELLER,
        };
        require_perm(&sender, node).await?;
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
        if is_player_unauth(&server, uuid_key(player.get_id())).await {
            return Ok(0);
        }
        let kind = self.kind;
        let ((msg, color), skills, _) = mutate_player_skills(&player, cfg.hotbar_bar_default, |s| {
            let res = apply_active_toggle(s, &cfg, kind);
            (res, false, true)
        })
        .await;
        flush_player_skills(&player).await;
        mark_flash(&server, &player, &skills, &cfg, None, rgb_text(&msg, color)).await;
        sender.send_message(rgb_text(&msg, color));
        Ok(1)
    }
}

struct SkillsResetCmd {
    use_arg: bool,
}

impl CommandHandler for SkillsResetCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let cfg = current_config();
        if let Some(player) = sender.as_player()
            && is_player_unauth(&server, uuid_key(player.get_id())).await
        {
            return Ok(0);
        }

        let branch_opt = if self.use_arg {
            let raw = match args.get_value("target") {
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
                require_perm(&sender, PERM_RESET).await?;
                None
            } else if let Some(branch) = Branch::from_command_name(&lower) {
                require_perm(&sender, PERM_RESET).await?;
                Some(branch)
            } else {
                // Non-branch argument runs admin player reset under a single Brigadier node.
                if !sender.is_console() && !sender.has_permission(PERM_RESET_OTHERS.to_string()).await {
                    return Err(CommandError::PermissionDenied);
                }
                let Some(target) = find_online_player_by_name(&server, &raw) else {
                    return Err(CommandError::CommandFailed(rgb_text(
                        &match cfg.lang {
                            Lang::Id => format!("Pemain {raw} tidak sedang online."),
                            Lang::En => format!("Player {raw} is not online."),
                        },
                        COLOR_WARN,
                    )));
                };
                let (refunded, skills, totals) =
                    mutate_player_skills(&target, cfg.hotbar_bar_default, |s| {
                        let r = s.reset_ranks();
                        (r, r > 0, r > 0)
                    })
                    .await;
                if refunded > 0 {
                    flush_player_skills(&target).await;
                }
                sync_player_attributes(&target, &totals).await;
                sync_leaderboard_entry(&target, &skills, &cfg, true);
                update_bar_cache(&server, &target, &skills, &cfg, None, 0).await;
                refresh_open_menu_if_present(&target, &skills, &cfg).await;
                sender.send_message(rgb_text(
                    &match cfg.lang {
                        Lang::Id => {
                            format!("Skill milik {raw} direset ({refunded} poin dikembalikan).")
                        }
                        Lang::En => {
                            format!("Reset {raw}'s skills ({refunded} points refunded).")
                        }
                    },
                    COLOR_CREAM,
                ));
                return Ok(1);
            }
        } else {
            None
        };

        let Some(player) = sender.as_player() else {
            sender.send_error(rgb_text(
                tr(
                    cfg.lang,
                    "Gunakan /sk reset <pemain> dari konsol.",
                    "Usage from console: /sk reset <player>.",
                ),
                COLOR_WARN,
            ));
            return Ok(0);
        };

        let now = now_unix_secs();
        let (outcome, skills, totals) =
            mutate_player_skills(&player, cfg.hotbar_bar_default, |skills| {
                let wait_secs = reset_cooldown_remaining(
                    skills.last_reset_epoch,
                    now,
                    cfg.reset_cooldown_secs,
                );
                if wait_secs > 0 {
                    return (Err(wait_secs), false, false);
                }
                let (b_ref, m_ref) = match branch_opt {
                    Some(branch) => skills.reset_branch_with_mastery(
                        branch,
                        cfg.mastery_unlock_page1,
                        cfg.mastery_unlock_page2,
                    ),
                    None => (skills.reset_ranks(), 0),
                };
                let total_ref = b_ref.saturating_add(m_ref);
                if total_ref == 0 {
                    return (Ok((0, 0)), false, false);
                }
                skills.last_reset_epoch = now;
                (Ok((b_ref, m_ref)), true, true)
            })
            .await;

        let (branch_refunded, mastery_refunded) = match outcome {
            Err(wait_secs) => {
                let msg = match cfg.lang {
                    Lang::Id => format!("Tunggu {wait_secs} detik sebelum reset lagi."),
                    Lang::En => format!("Wait {wait_secs}s before resetting again."),
                };
                sender.send_message(rgb_text(&msg, COLOR_WARN));
                return Ok(0);
            }
            Ok(pair) => pair,
        };
        let refunded = branch_refunded.saturating_add(mastery_refunded);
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
        flush_player_skills(&player).await;
        sync_player_attributes(&player, &totals).await;
        sync_leaderboard_entry(&player, &skills, &cfg, true);
        update_bar_cache_with_auth(&player, &skills, &cfg, branch_opt, 0, false);
        refresh_open_menu_if_present(&player, &skills, &cfg).await;
        player.play_sound(Sound::BlockAnvilUse, SoundCategory::Ui, 0.7, 1.0);
        let available = skills.available_points_with_ppl(
            cfg.starting_points,
            cfg.points_per_level,
            cfg.max_level,
            cfg.base_xp_per_level,
            cfg.xp_step_per_level,
        );
        let mastery_note = if mastery_refunded > 0 {
            match cfg.lang {
                Lang::Id => format!(" (termasuk {mastery_refunded} poin Masteri)"),
                Lang::En => format!(" (including {mastery_refunded} Mastery pts)"),
            }
        } else {
            String::new()
        };
        let msg = match (cfg.lang, branch_opt) {
            (Lang::Id, Some(branch)) => format!(
                "Reset cabang {} selesai. {refunded} poin dikembalikan{mastery_note} (tersedia: {available}).",
                branch_label(branch, cfg.lang)
            ),
            (Lang::Id, None) => format!(
                "Reset selesai. {refunded} poin dikembalikan (total tersedia: {available})."
            ),
            (Lang::En, Some(branch)) => format!(
                "{} branch reset. Refunded {refunded} points{mastery_note} (available: {available}).",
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

async fn refresh_open_menu_if_present(player: &Player, skills: &PlayerSkills, cfg: &PluginConfig) {
    let key = uuid_key(player.get_id());
    let menu_pos = OPEN_MENUS
        .lock()
        .ok()
        .and_then(|menus| menus.get(&key).map(|s| (s.branch, s.page)));
    if let Some((branch, page)) = menu_pos {
        refresh_menu(player, skills, cfg, branch, page, false).await;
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
        if !sender.is_console() && !sender.has_permission(PERM_GRANT.to_string()).await {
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
        let (_, skills, _) = mutate_player_skills(&target, cfg.hotbar_bar_default, |s| {
            s.bonus_points = s.bonus_points.saturating_add(amount);
            ((), false, true)
        })
        .await;
        flush_player_skills(&target).await;
        sync_leaderboard_entry(&target, &skills, &cfg, true);
        update_bar_cache(&server, &target, &skills, &cfg, None, 0).await;
        refresh_open_menu_if_present(&target, &skills, &cfg).await;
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
        if !sender.is_console() && !sender.has_permission(PERM_ADDXP.to_string()).await {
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
                Arg::Simple(s) => match Branch::from_command_name(&s) {
                    Some(b) => b,
                    None => {
                        return Err(CommandError::CommandFailed(rgb_text(
                            tr(
                                lang,
                                "Cabang tidak dikenal. Contoh: mining, combat, survival.",
                                "Unknown branch. Try: mining, digger, combat, woodcutting, farming, fishing, survival, or mastery.",
                            ),
                            COLOR_WARN,
                        )));
                    }
                },
                _ => {
                    return Err(CommandError::CommandFailed(rgb_text(
                        tr(lang, "Cabang tidak valid.", "Invalid branch."),
                        COLOR_WARN,
                    )));
                }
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

struct SkillsAdminReloadCmd;

impl CommandHandler for SkillsAdminReloadCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        if !sender.is_console() && !sender.has_permission(PERM_RELOAD.to_string()).await {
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
                record_data_write_ok();
                let cfg_arc = Arc::new(cfg);
                if let Ok(mut slot) = CONFIG.lock() {
                    *slot = Arc::clone(&cfg_arc);
                }
                let _ = is_nxauth_loaded(&server, true);
                for player in server.get_all_players() {
                    let (skills, _) = ensure_cached_skills(&player, cfg_arc.hotbar_bar_default).await;
                    let unauth = is_player_unauth(&server, uuid_key(player.get_id())).await;
                    update_bar_cache_with_auth(&player, &skills, &cfg_arc, None, 0, unauth);
                    refresh_open_menu_if_present(&player, &skills, &cfg_arc).await;
                }
                let msg = if cfg_arc.lang != prev_lang {
                    tr(
                        cfg_arc.lang,
                        "config.toml dimuat ulang. Buka ulang /sk untuk memperbarui judul menu.",
                        "config.toml reloaded. Reopen /sk to update the menu title.",
                    )
                } else {
                    tr(
                        cfg_arc.lang,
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
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerJoinEvent>) {
        let Ok(ev) = event.get() else { return };
        let cfg = current_config();
        let key = uuid_key(ev.player.get_id());
        let (skills, totals) = ensure_cached_skills(&ev.player, cfg.hotbar_bar_default).await;
        sync_player_attributes(&ev.player, &totals).await;
        sync_leaderboard_entry(&ev.player, &skills, &cfg, false);
        if is_player_unauth(&server, key).await {
            return;
        }
        update_bar_cache_with_auth(&ev.player, &skills, &cfg, None, 0, false);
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
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerRespawnEvent>) {
        let Ok(ev) = event.get() else { return };
        let key = uuid_key(ev.player.get_id());
        clear_pending_consume(&key);
        let cfg = current_config();
        let (skills, totals) = ensure_cached_skills(&ev.player, cfg.hotbar_bar_default).await;
        sync_player_attributes(&ev.player, &totals).await;
        if is_player_unauth(&server, key).await {
            return;
        }
        update_bar_cache_with_auth(&ev.player, &skills, &cfg, None, 0, false);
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
        flush_and_evict_player(&ev.player).await;
        if let Ok(mut menus) = OPEN_MENUS.lock() {
            menus.remove(&key);
        }
        if let Ok(mut cache) = BAR_CACHE.lock() {
            cache.remove(&key);
        }
        if let Ok(mut guard) = BREAK_CHAIN_GUARD.lock() {
            guard.remove(&key);
        }
        if let Ok(mut cd) = FISH_ENTITY_COOLDOWN.lock() {
            cd.remove(&key);
        }
        clear_pending_consume(&key);
        clear_nxvar_player(key).await;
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
        let (_, totals) = ensure_cached_skills(&ev.player, cfg.hotbar_bar_default).await;
        let is_axe = match ev
            .player
            .get_inventory()
            .as_inventory()
            .get_item(u32::from(ev.new_slot))
        {
            Some(item) => is_axe_item(&item).await,
            None => false,
        };
        apply_axe_attributes_totals(&ev.player, &totals, is_axe);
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
            let (_, totals) = ensure_cached_skills(&player, cfg.hotbar_bar_default).await;
            apply_axe_attributes_totals(&player, &totals, is_holding_axe(&player).await);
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
        let (_, totals) = ensure_cached_skills(&ev.player, cfg.hotbar_bar_default).await;
        apply_axe_attributes_totals(&ev.player, &totals, is_holding_axe(&ev.player).await);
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

        if slot == SLOT_POINTS {
            let (_, skills, _) = mutate_player_skills(&player, cfg.hotbar_bar_default, |s| {
                s.show_bar = !s.show_bar;
                ((), false, true)
            })
            .await;
            flush_player_skills(&player).await;
            if skills.show_bar {
                let msg = tr(
                    cfg.lang,
                    "Bar level di atas hotbar ditampilkan.",
                    "Hotbar progress bar enabled.",
                );
                mark_flash(&server, &player, &skills, &cfg, active_branch, rgb_text(msg, COLOR_CREAM)).await;
                player.send_system_message(rgb_text(msg, COLOR_CREAM), false);
            } else {
                update_bar_cache(&server, &player, &skills, &cfg, active_branch, 0).await;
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
            let ((msg, color), skills, _) =
                mutate_player_skills(&player, cfg.hotbar_bar_default, |s| {
                    let res = apply_active_toggle(s, &cfg, ActiveToggle::Vein);
                    (res, false, true)
                })
                .await;
            flush_player_skills(&player).await;
            player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.55, 1.05);
            mark_flash(&server, &player, &skills, &cfg, active_branch, rgb_text(&msg, color)).await;
            refresh_menu(&player, &skills, &cfg, active_branch, active_page, false).await;
            return;
        }

        if slot == SLOT_FELLER_TOGGLE {
            let ((msg, color), skills, _) =
                mutate_player_skills(&player, cfg.hotbar_bar_default, |s| {
                    let res = apply_active_toggle(s, &cfg, ActiveToggle::Feller);
                    (res, false, true)
                })
                .await;
            flush_player_skills(&player).await;
            player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.55, 1.05);
            mark_flash(&server, &player, &skills, &cfg, active_branch, rgb_text(&msg, color)).await;
            refresh_menu(&player, &skills, &cfg, active_branch, active_page, false).await;
            return;
        }

        if slot == SLOT_RESET {
            let now = now_unix_secs();
            let (skills, _) = ensure_cached_skills(&player, cfg.hotbar_bar_default).await;
            if skills.spent_points() == 0 {
                player.play_sound(Sound::EntityVillagerNo, SoundCategory::Ui, 0.6, 1.0);
                mark_flash(
                    &server,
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
                )
                .await;
                return;
            }
            let wait_secs =
                reset_cooldown_remaining(skills.last_reset_epoch, now, cfg.reset_cooldown_secs);
            if wait_secs > 0 {
                player.play_sound(Sound::EntityVillagerNo, SoundCategory::Ui, 0.6, 1.0);
                let msg = match cfg.lang {
                    Lang::Id => format!("Tunggu {wait_secs} detik sebelum reset lagi."),
                    Lang::En => format!("Wait {wait_secs}s before resetting again."),
                };
                mark_flash(&server, &player, &skills, &cfg, active_branch, rgb_text(&msg, COLOR_WARN)).await;
                return;
            }
            if !confirm_reset {
                player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.6, 1.15);
                refresh_menu(&player, &skills, &cfg, active_branch, active_page, true).await;
                return;
            }
            let (res, skills, totals) =
                mutate_player_skills(&player, cfg.hotbar_bar_default, |s| {
                    let wait = reset_cooldown_remaining(s.last_reset_epoch, now, cfg.reset_cooldown_secs);
                    if wait > 0 {
                        return (Err(wait), false, false);
                    }
                    let refunded = s.reset_ranks();
                    if refunded > 0 {
                        s.last_reset_epoch = now;
                    }
                    (Ok(refunded), refunded > 0, refunded > 0)
                })
                .await;
            let refunded = match res {
                Err(wait) => {
                    player.play_sound(Sound::EntityVillagerNo, SoundCategory::Ui, 0.6, 1.0);
                    let msg = match cfg.lang {
                        Lang::Id => format!("Tunggu {wait} detik sebelum reset lagi."),
                        Lang::En => format!("Wait {wait}s before resetting again."),
                    };
                    mark_flash(&server, &player, &skills, &cfg, active_branch, rgb_text(&msg, COLOR_WARN)).await;
                    return;
                }
                Ok(r) => r,
            };
            if refunded > 0 {
                flush_player_skills(&player).await;
                sync_player_attributes(&player, &totals).await;
                sync_leaderboard_entry(&player, &skills, &cfg, true);
            }
            mark_flash(
                &server,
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
            )
            .await;
            player.play_sound(Sound::BlockAnvilUse, SoundCategory::Ui, 0.7, 1.0);
            refresh_menu(&player, &skills, &cfg, active_branch, active_page, false).await;
            return;
        }

        let Some(branch) = active_branch else {
            if let Some(target_branch) = Branch::from_hub_slot(slot) {
                let (skills, _) = ensure_cached_skills(&player, cfg.hotbar_bar_default).await;
                player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.6, 1.15);
                update_bar_cache(&server, &player, &skills, &cfg, Some(target_branch), 0).await;
                refresh_menu(&player, &skills, &cfg, Some(target_branch), 0, false).await;
            }
            return;
        };

        if slot == SLOT_BACK_TO_HUB {
            let (skills, _) = ensure_cached_skills(&player, cfg.hotbar_bar_default).await;
            player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.55, 0.95);
            refresh_menu(&player, &skills, &cfg, None, 0, false).await;
            return;
        }

        if slot == SLOT_PREV_PAGE {
            if active_page > 0 {
                let (skills, _) = ensure_cached_skills(&player, cfg.hotbar_bar_default).await;
                player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.55, 0.95);
                refresh_menu(&player, &skills, &cfg, Some(branch), active_page - 1, false).await;
            }
            return;
        }

        if slot == SLOT_NEXT_PAGE {
            if active_page + 1 < branch.page_count() {
                let (skills, _) = ensure_cached_skills(&player, cfg.hotbar_bar_default).await;
                player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.55, 1.15);
                refresh_menu(&player, &skills, &cfg, Some(branch), active_page + 1, false).await;
            }
            return;
        }

        if slot == SLOT_JUMP_BACK && branch.page_count() > 5 {
            if active_page > 0 {
                let (skills, _) = ensure_cached_skills(&player, cfg.hotbar_bar_default).await;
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
                let (skills, _) = ensure_cached_skills(&player, cfg.hotbar_bar_default).await;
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

        let (res, skills, totals) = mutate_player_skills(&player, cfg.hotbar_bar_default, |s| {
            let result = s.try_upgrade_with_cfg(
                def.idx,
                cfg.starting_points,
                cfg.points_per_level,
                cfg.max_level,
                cfg.base_xp_per_level,
                cfg.xp_step_per_level,
                cfg.mastery_unlock_page1,
                cfg.mastery_unlock_page2,
            );
            let ok = result.is_ok();
            (result, ok, ok)
        })
        .await;

        match res {
            Ok(new_rank) => {
                flush_player_skills(&player).await;
                sync_player_attributes(&player, &totals).await;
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
                    &server,
                    &player,
                    &skills,
                    &cfg,
                    Some(branch),
                    rgb_text(&msg, branch_color(def.branch)),
                )
                .await;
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
                        Lang::Id => {
                            format!("Butuh {min} poin cabang lain terpakai untuk membuka {name}.")
                        }
                        Lang::En => {
                            format!("Requires {min} points spent in other branches to unlock {name}.")
                        }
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
                    &server,
                    &player,
                    &skills,
                    &cfg,
                    Some(branch),
                    rgb_text(&msg, COLOR_WARN),
                )
                .await;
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

fn piston_dir_offset(raw: &str) -> Option<(i32, i32, i32)> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "north" => Some((0, 0, -1)),
        "south" => Some((0, 0, 1)),
        "east" => Some((1, 0, 0)),
        "west" => Some((-1, 0, 0)),
        "up" => Some((0, 1, 0)),
        "down" => Some((0, -1, 0)),
        _ => None,
    }
}

struct PistonExtendHandler;

impl EventHandler<BlockPistonExtendEvent> for PistonExtendHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockPistonExtendEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled || ev.blocks.is_empty() || !current_config().anti_exploit_placed_blocks {
            return;
        }
        let Some((dx, dy, dz)) = piston_dir_offset(&ev.direction) else {
            return;
        };
        let world_id = ev.target_world.get_id();
        if let Ok(mut cache) = PLACED_BLOCKS.lock() {
            cache.shift_blocks(&world_id, &ev.blocks, dx, dy, dz);
        }
    }
}

struct PistonRetractHandler;

impl EventHandler<BlockPistonRetractEvent> for PistonRetractHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockPistonRetractEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled || ev.blocks.is_empty() || !current_config().anti_exploit_placed_blocks {
            return;
        }
        let state_id = ev.target_world.get_block_state_id(ev.block_pos);
        let props = world::get_block_properties(state_id);
        let Some((_, facing)) = props.iter().find(|(k, _)| k == "facing") else {
            return;
        };
        let Some((fx, fy, fz)) = piston_dir_offset(facing) else {
            return;
        };
        let world_id = ev.target_world.get_id();
        if let Ok(mut cache) = PLACED_BLOCKS.lock() {
            cache.shift_blocks(&world_id, &ev.blocks, -fx, -fy, -fz);
        }
    }
}

struct BlockPlaceHandler;

impl EventHandler<BlockPlaceEvent> for BlockPlaceHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockPlaceEvent>) {
        let Ok(ev) = event.get() else { return };
        let cfg = current_config();
        if ev.cancelled || !cfg.anti_exploit_placed_blocks {
            return;
        }
        // Exclude Creative builders so they cannot flood or evict Survival anti-exploit entries.
        if cfg.disable_in_creative && ev.player.get_gamemode() == GameMode::Creative {
            return;
        }
        if classify_block(&ev.block_placed).is_none() {
            return;
        }
        let world_id = ev.player.get_world().get_id();
        if let Ok(mut cache) = PLACED_BLOCKS.lock() {
            cache.record(&world_id, ev.block_pos.x, ev.block_pos.y, ev.block_pos.z);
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
            let was_player_placed = PLACED_BLOCKS
                .lock()
                .ok()
                .is_some_and(|mut cache| cache.take(&world_id, x, y, z));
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

        let (pre_skills, pre_totals) = ensure_cached_skills(&player, cfg.hotbar_bar_default).await;
        let has_silk_touch = if kind == BlockDropKind::Ore
            && bonus_ore_drop(&ev.block).is_some()
            && pre_totals.extra_ore_x10 > 0
        {
            tool_has_silk_touch(&player).await
        } else {
            false
        };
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

        // Re-read and mutate the authoritative cache after awaiting break_chain_blocks.
        let total_base_xp = base_xp.saturating_mul(broken_positions.len() as u64);
        let (skills, totals, _) = grant_xp(&server_ref, &player, branch, total_base_xp).await;

        match kind {
            BlockDropKind::Ore => {
                if !has_silk_touch && let Some(drop_key) = bonus_ore_drop(&ev.block) {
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
                if should_proc_bonus_x10(x + 7, y, z - 3, skills.xp, totals.buried_nugget_x10)
                    && let Some(nugget) = pick_from(&["iron_nugget", "gold_nugget"], x, z, skills.xp)
                {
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
        let (skills, totals, _) = grant_xp(&server_ref, &ev.player, Branch::Farming, cfg.xp_crop).await;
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
            PlayerFishState::CaughtEntity => {
                let Some(caught_id) = ev.caught_uuid else {
                    return;
                };
                if server_ref.get_player_by_uuid(caught_id).is_some()
                    || eq_item_key(&ev.caught_type, "player")
                    || eq_item_key(&ev.caught_type, "armor_stand")
                {
                    return;
                }
                let is_living = ev
                    .player
                    .get_world()
                    .get_entity_by_uuid(caught_id)
                    .is_some_and(|e| e.as_living().is_some());
                if !is_living {
                    return;
                }
                let now = now_unix_secs();
                let pkey = uuid_key(ev.player.get_id());
                let on_cooldown = if let Ok(mut map) = FISH_ENTITY_COOLDOWN.lock() {
                    if map
                        .get(&pkey)
                        .is_some_and(|&ts| now.saturating_sub(ts) < FISH_ENTITY_COOLDOWN_SECS)
                    {
                        true
                    } else {
                        map.insert(pkey, now);
                        false
                    }
                } else {
                    true
                };
                if on_cooldown {
                    return;
                }
                cfg.xp_fish_entity
            }
            PlayerFishState::Bite => cfg.xp_fish_bite,
            _ => return,
        };
        if xp == 0 {
            return;
        }
        let (skills, totals, _) = grant_xp(&server_ref, &ev.player, Branch::Fishing, xp).await;
        if ev.state == PlayerFishState::CaughtFish {
            let pos = ev.player.get_position();
            let (sx, sz) = (pos.0 as i32, pos.2 as i32);
            if should_proc_bonus_x10(sx, pos.1 as i32, sz, skills.xp, totals.extra_fish_x10)
                && let Some(fish) = pick_from(&["cod", "salmon", "tropical_fish"], sx, sz, skills.xp)
            {
                give_bonus(&ev.player, fish).await;
            }
            if should_proc_bonus_x10(
                sx + 13,
                pos.1 as i32,
                sz - 9,
                skills.xp,
                totals.fish_treasure_x10,
            ) && let Some(gem) = pick_from(
                &["prismarine_crystals", "gold_nugget", "lapis_lazuli"],
                sz,
                sx,
                skills.xp,
            ) {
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
        if ev.cancelled || !ev.damage.is_finite() || ev.damage <= 0.0 {
            return;
        }

        let target = ev.target_world.get_entity_by_id(ev.entity_id);
        let target_type = target.as_ref().map(|e| e.get_type());
        let target_is_hostile = target_type.is_some_and(is_hostile_mob);
        let is_projectile = ev.shooter_uuid.is_some();

        // Projectiles cannot trigger melee axe bonuses or non-hostile wounded bonuses.
        if is_projectile && !target_is_hostile {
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
        if ev.entity_id == player.as_entity().get_id() as i32 {
            return;
        }
        let cfg = current_config();
        if cfg.disable_in_creative && player.get_gamemode() == GameMode::Creative {
            return;
        }

        if target_is_hostile {
            let is_slime_like = matches!(target_type, Some(EntityType::Slime | EntityType::MagmaCube));
            let world_id = ev.target_world.get_id();
            record_hit(&world_id, ev.entity_id, player.get_id(), ev.damage, is_slime_like);
        }

        let (_, totals) = ensure_cached_skills(&player, cfg.hotbar_bar_default).await;

        let mut mult = 1.0f32;
        if !is_projectile {
            let holding_axe = is_holding_axe(&player).await;
            apply_axe_attributes_totals(&player, &totals, holding_axe);
            if holding_axe && totals.axe_dmg_x10 > 0 {
                mult += totals.axe_dmg_x10 as f32 / 1000.0;
            }
        }
        let wounded_pct = totals.wounded_bonus_damage_pct();
        if target_is_hostile
            && wounded_pct > 0.0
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
        let Some((attacker_uuid, is_slime_like)) = take_hit(ev.entity_id) else {
            return;
        };
        if is_slime_like && ev.dropped_exp <= 0 {
            return;
        }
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
        let (_, totals, _) = grant_xp(&server, &player, Branch::Combat, base_xp).await;

        let heal = totals.heal_on_kill_hp();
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

fn build_suggestions(
    req: &SuggestionRequest,
    candidates: impl IntoIterator<Item = String>,
) -> CommandSuggestions {
    let end = (req.cursor as usize).min(req.input.len());
    let start = (req.start as usize).min(end);
    let typed = req
        .input
        .get(start..end)
        .unwrap_or(&req.remaining)
        .trim()
        .to_ascii_lowercase();
    let mut values: Vec<String> = Vec::new();
    for val in candidates {
        if (typed.is_empty() || val.to_ascii_lowercase().starts_with(&typed))
            && !values.iter().any(|existing| existing.eq_ignore_ascii_case(&val))
        {
            values.push(val);
        }
    }
    values.sort_by_key(|a| a.to_ascii_lowercase());
    values.truncate(64);
    CommandSuggestions {
        start: req.start,
        length: end.saturating_sub(start) as u32,
        values: values
            .into_iter()
            .map(|value| CommandSuggestion {
                value,
                tooltip: None,
            })
            .collect(),
    }
}

struct SkillsPlayerSuggest;
impl CommandSuggestionHandler for SkillsPlayerSuggest {
    async fn suggest(
        &self,
        sender: CommandSender,
        server_ref: Server,
        request: SuggestionRequest,
    ) -> CommandSuggestions {
        if !sender.is_console()
            && !sender.has_permission(PERM_GRANT.to_string()).await
            && !sender.has_permission(PERM_ADDXP.to_string()).await
        {
            return build_suggestions(&request, std::iter::empty());
        }
        let names = server_ref.get_all_players().into_iter().map(|p| p.get_name());
        build_suggestions(&request, names)
    }
}

struct SkillsBranchSuggest;
impl CommandSuggestionHandler for SkillsBranchSuggest {
    async fn suggest(
        &self,
        _sender: CommandSender,
        _server: Server,
        request: SuggestionRequest,
    ) -> CommandSuggestions {
        let lang = current_config().lang;
        let names = Branch::ALL.into_iter().map(|b| match lang {
            Lang::Id => b.command_name().to_string(),
            Lang::En => b.command_name_en().to_string(),
        });
        build_suggestions(&request, names)
    }
}

struct SkillsResetSuggest;
impl CommandSuggestionHandler for SkillsResetSuggest {
    async fn suggest(
        &self,
        sender: CommandSender,
        server_ref: Server,
        request: SuggestionRequest,
    ) -> CommandSuggestions {
        let lang = current_config().lang;
        let mut names: Vec<String> = Branch::ALL
            .into_iter()
            .map(|b| match lang {
                Lang::Id => b.command_name().to_string(),
                Lang::En => b.command_name_en().to_string(),
            })
            .collect();
        names.push("all".to_string());
        if sender.is_console() || sender.has_permission(PERM_RESET_OTHERS.to_string()).await {
            names.extend(server_ref.get_all_players().into_iter().map(|p| p.get_name()));
        }
        build_suggestions(&request, names)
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
        // Fallback runtime check if the loader does not reject missing metadata dependencies.
        if !context
            .get_server()
            .get_all_permissions()
            .iter()
            .any(|p| p.node.starts_with("nxcore:"))
        {
            return Err(
                "NXSkills requires NXCore (nxcore.wasm). Place nxcore.wasm in plugins/ and restart the server."
                    .to_string(),
            );
        }
        let data_dir = PathBuf::from(context.get_data_folder());
        if let Ok(mut slot) = DATA_DIR.lock() {
            *slot = Some(data_dir.clone());
        }
        match load_or_create_config(&data_dir) {
            Ok(cfg) => {
                record_data_write_ok();
                if let Ok(mut slot) = CONFIG.lock() {
                    *slot = Arc::new(cfg);
                }
            }
            Err(err) => {
                record_data_write_err(&err, "config.toml", now_unix_secs());
                warn!(
                    "Using default config (path: {}).",
                    data_dir.display()
                );
            }
        }
        let _ = is_nxauth_loaded(&context.get_server(), true);
        let (board, malformed_rows) = load_leaderboard(&data_dir);
        if malformed_rows > 0 {
            warn!("Skipped {malformed_rows} malformed row(s) in leaderboard.tsv (backed up to leaderboard.tsv.corrupt.bak).");
        }
        if let Ok(mut slot) = LEADERBOARD.lock() {
            *slot = board;
        }
        let (placed_worlds, placed_blocks) = load_placed_blocks(&data_dir);
        if !placed_blocks.is_empty()
            && let Ok(mut cache) = PLACED_BLOCKS.lock()
        {
            cache.load_from(placed_worlds, placed_blocks);
        }

        for (node, description, default) in [
            (PERM_ROOT, "Access /nxskills root command", PermissionDefault::Allow),
            (PERM_MENU, "Use /sk and /sk <branch> GUI", PermissionDefault::Allow),
            (PERM_INFO, "Use /sk info", PermissionDefault::Allow),
            (PERM_TOP, "Use /sk top", PermissionDefault::Allow),
            (PERM_RESET, "Use /sk reset [branch|all] for yourself", PermissionDefault::Allow),
            (PERM_RESET_OTHERS, "Use /sk reset <player>", PermissionDefault::Op(PermissionLevel::Two)),
            (PERM_BAR, "Use /sk bar", PermissionDefault::Allow),
            (PERM_VEIN, "Use /sk vein", PermissionDefault::Allow),
            (PERM_FELLER, "Use /sk feller", PermissionDefault::Allow),
            (PERM_HELP, "Use /sk help and /sk version", PermissionDefault::Allow),
            (PERM_GRANT, "Use /sk grant <player> <points>", PermissionDefault::Op(PermissionLevel::Two)),
            (PERM_ADDXP, "Use /sk addxp <player> <xp> [branch]", PermissionDefault::Op(PermissionLevel::Two)),
            (PERM_RELOAD, "Use /sk reload", PermissionDefault::Op(PermissionLevel::Two)),
        ] {
            context.register_permission(&Permission {
                node: node.to_string(),
                description: description.to_string(),
                default,
                children: Vec::new(),
            })?;
        }

        let names = vec![
            "nxskills".to_string(),
            "sk".to_string(),
            "skills".to_string(),
            "skill".to_string(),
            "skilltree".to_string(),
        ];
        let reset_target_arg =
            CommandNode::argument("target", &ArgumentType::String(StringType::SingleWord))
                .suggest(SkillsResetSuggest)
                .execute(SkillsResetCmd { use_arg: true });
        let mut cmd = Command::new(&names, "Open the NXSkills survival skill menu")
            .then(CommandNode::literal("info").execute(SkillsInfoCmd))
            .then(CommandNode::literal("top").execute(SkillsTopCmd))
            .then(
                CommandNode::literal("reset")
                    .then(reset_target_arg)
                    .execute(SkillsResetCmd { use_arg: false }),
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
                .suggest(SkillsPlayerSuggest)
                .then(grant_amount);
        let addxp_branch =
            CommandNode::argument("branch", &ArgumentType::String(StringType::SingleWord))
                .suggest(SkillsBranchSuggest)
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
                .suggest(SkillsPlayerSuggest)
                .then(addxp_amount);
        cmd = cmd
            .then(CommandNode::literal("grant").then(grant_target))
            .then(CommandNode::literal("addxp").then(addxp_target))
            .then(CommandNode::literal("reload").execute(SkillsAdminReloadCmd))
            .execute(SkillsOpenCmd {
                branch_override: None,
                use_page_arg: false,
            });
        context.register_command(cmd, PERM_ROOT.to_string()).await;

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
        context.register_event_handler::<BlockPistonExtendEvent, _>(
            PistonExtendHandler,
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<BlockPistonRetractEvent, _>(
            PistonRetractHandler,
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
            "NXSkills v{PLUGIN_VERSION} by {PLUGIN_AUTHOR} loaded (requires NXCore; 8 branches, 80 nodes). Run /sk in-game."
        );
        Ok(())
    }

    async fn on_unload(&self, context: Context) -> Result<()> {
        if let Ok(mut slot) = BAR_TASK_ID.lock()
            && let Some(task_id) = slot.take()
        {
            scheduler::cancel_task(task_id);
        }
        flush_all_dirty_players(&context.get_server()).await;
        flush_placed_blocks_if_dirty(true);
        let cfg = current_config();
        flush_leaderboard_if_dirty(&cfg, true);
        Ok(())
    }
}

register_plugin!(NxSkillsPlugin);
