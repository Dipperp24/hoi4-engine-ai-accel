//! hoi4-rust-accel v1.7.0: Native Rust Engine & AI Accelerator for Hearts of Iron IV (Linux x86_64 v1.20.x)
//!
//! Features (non-destructive LD_PRELOAD, configurable via `hoi4_accel.ini` or `HOI4_ACCEL_*` env vars):
//!   1. fast_sched / HOI4_ACCEL_FAST_SCHED=1       : Lock-free zero-bounce Rust worker scheduler (PopTaskOrWait @ 0x3666d70).
//!   2. fast_wait / HOI4_ACCEL_FAST_WAIT=1         : Lock-free CTask::Wait (0x3662b10) without tight sched_yield() traps.
//!   3. fast_yield / HOI4_ACCEL_FAST_YIELD=1       : Patches hoi4 sched_yield@plt (0x5140d0) — eliminates spin-wait syscall storms.
//!   4. smooth_fps / HOI4_ACCEL_SMOOTH_FPS=<fps>   : Mid-Tick Anti-Freeze Frame Pacer (ShouldRenderMidTick @ 0x20b07a0).
//!   5. target_fps / HOI4_ACCEL_TARGET_FPS=<fps>   : Render-Aware Multi-Tick Speed-5 Bursting (UpdateSession @ 0x203be20, auto-disabled in MP).
//!   6. affinity / HOI4_ACCEL_AFFINITY=1           : Topology-aware physical/SMT core pinning for main & worker threads.
//!   7. fast_event / HOI4_ACCEL_FAST_EVENT=1       : Lock-free atomic + Linux SYS_futex worker pool synchronization.
//!   8. no_job_clock / HOI4_ACCEL_NO_JOB_CLOCK=1   : Strips per-microjob system_clock::now() + atomic lock add in ExecuteTask.
//!   9. country_grain / HOI4_ACCEL_COUNTRY_GRAIN=1 : Adaptive chunk=1 for 17..=220 country-scale PdxParallelFor loops.
//!  10. fast_mod / HOI4_ACCEL_FAST_MOD=1           : Branchless CMOV binary search CModifier::GetValue (0x2241b00).
//!  11. fast_alloc / HOI4_ACCEL_FAST_ALLOC=1       : 128 MB lock-free ABA-safe slab + TLS magazine on CPdxNewDeleteAllocator (0x4349510).
//!  12. civil_war_fix / HOI4_ACCEL_CIVIL_WAR_FIX=1 : Coalesces 100+ per-state map/supply overlay rebuilds in CCivilWarSetup::Execute (0x1bdfa80).
//!  13. ai_smart_supply / HOI4_ACCEL_AI_SMART_SUPPLY=1 : Proactive AI railway, motorization & native wartime land `supply_node` auto-builder v3 (FixSupplyBottlenecks @ 0x742d40, 2-hop BFS, >=12 fac).
//!  14. ai_capture_empty / HOI4_ACCEL_AI_CAPTURE_EMPTY=1 : Native MP-safe `CMoveCommand` empty-tile capture v2 with Hub/Port/VP targeting & dynamic cap (0x253e000 + CSession::Post).
//!  15. ai_smart_airbase / HOI4_ACCEL_AI_SMART_AIRBASE=1 : Boosts needed frontline air_base queue prio (0x74f4d0) + coverage rebasing.
//!  16. ai_tactical_prudence / HOI4_ACCEL_AI_TACTICAL_PRUDENCE=1 : Non-cheating Sheep-AI tactical prudence, anti-frontline-shuffling, equipment conservation, AIFC spearheads & empty-tile patch.
//!  17. ai_smart_naval / HOI4_ACCEL_AI_SMART_NAVAL=1 : Stops 1-div portless suicide naval invasions & concentrates Strike Force battle fleets (15 NDefines::NAI).
//!  18. ai_smart_armor / HOI4_ACCEL_AI_SMART_ARMOR=1 : Dynamic industrial-scaled armor/mechanized strategy & tank template/upgrade AI (CAIStrategyStore::GetStrategyValue @ 0x434ea90+0x28).
//!  19. ai_smart_peace / HOI4_ACCEL_AI_SMART_PEACE=1 : Anti-bordergore peace conference scoring (CPeaceWinnerAi::CalcStateActionScore @ 0xeafef0).
//!  20. ai_smart_air / HOI4_ACCEL_AI_SMART_AIR=1   : Fighter/CAS concentration on active ground combats, faster air realloc & BBA air designer XP discipline (12 NDefines::NAI).
//!  21. ai_smart_economy / HOI4_ACCEL_AI_SMART_ECONOMY=1 : Train/truck buffers, faster repairs, fuel discipline, best-MIO pick & anti-ally-flooding (10 NDefines::NAI).
//!  22. ai_division_cap / HOI4_ACCEL_AI_DIVISION_CAP=1 : Factory/major/war-scaled native CalcWantedUnits (0x82d5e0) limiter + 7 anti-spam/template-hygiene NDefines::NAI.
//!  23. ai_anti_waterworld / HOI4_ACCEL_AI_ANTI_WATERWORLD=1 : Curbs ocean troop-shuffling, strengthens convoy defense/sea-zone avoidance & trims bloated garrisons/expeditionaries (17 NDefines::NAI).
//!  24. ai_smart_templates / HOI4_ACCEL_AI_SMART_TEMPLATES=1 : Year-, tech- & industry-scaled meta division templates via native PickTargetEntry hook (0x77f600) + fast XP/field-upgrade pipeline.
//!  25. ai_throttle_minors / HOI4_ACCEL_AI_THROTTLE_MINORS=1 : Staggered hourly AI fast-skip strictly for peaceful non-major AI minors.
//!  26. quiet_log / HOI4_ACCEL_QUIET_LOG=1         : Lock-free error.log spam deduplicator v2 (SetLogger @ 0x361bec0, line-number immune).
//!  27. fast_save / HOI4_ACCEL_FAST_SAVE=1         : FastSave v2 — eliminates blocking fsync() stalls (0x3672b60) & clamps zlib deflateInit2_ (0x359a670) to Z_BEST_SPEED (1).
//!  28. no_telemetry / HOI4_ACCEL_NO_TELEMETRY=1   : Disables Paradox SDK QueueAndSendTelemetry (0x315d2af) cleanly.
//!  + Patch-resilient runtime NDefines::NAI .text auto-resolver (all 130 defines) & automatic `hoi4_accel.log` live telemetry.

use std::cell::UnsafeCell;
use std::ffi::{CStr, c_char, c_int, c_long, c_void};
use std::fs;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering};

// ============================================================================
// Verified PIE offsets for Hearts of Iron IV v1.20.0.0 (BuildID 71806afa707a...)
// ============================================================================
const OFF_SCOPED_TIMER_CTOR: usize = 0x3630b40;
const OFF_SCOPED_TIMER_DTOR: usize = 0x3630cc0;
const OFF_THREAD_PROF_CTOR: usize = 0x362c8f0;
const OFF_THREAD_PROF_DTOR: usize = 0x362c9b0;
const OFF_HW_CONC_MIN4: usize = 0x36615a0;
const OFF_EXEC_TASK_NOW1: usize = 0x3666c39;
const OFF_EXEC_TASK_NOW2: usize = 0x3666cc9;

// CGameApplication::UpdateSession(void* app) called once per frame inside CInGameIdler::Idle
const OFF_SESSION_UPDATE: usize = 0x203be20;
const OFF_GAMESTATE_PTR: usize = 0x45a6a00;
const OFF_GAMESTATE_TICK_CLOCK: usize = 0x20ef870;
const OFF_GS_NUM_PLAYERS: usize = 0x104;
const OFF_GS_STATES_DATA: usize = 0x2c8;
const OFF_GS_STATES_LEN: usize = 0x2d4;
const OFF_GS_GAME_SPEED: usize = 0x4b4;
const OFF_GS_PAUSED: usize = 0x4b8;

// Mid-tick frame pacer: bool CInGameIdler::ShouldRenderMidTick(void* idler, int game_speed)
const OFF_SHOULD_RENDER_MIDTICK: usize = 0x20b07a0;
const OFF_TIMER_GET_SEC: usize = 0x2edf140;

// Error.log spam deduplicator, Fast Save v2 (skip blocking fsync + fast zlib level=1), and Telemetry blocker
const OFF_SET_LOGGER: usize = 0x361bec0;
const OFF_G_LOGGER_PTR: usize = 0x4807e10;
const OFF_FILE_FSYNC: usize = 0x3672b60;
const OFF_DEFLATE_INIT2: usize = 0x359a670;
const OFF_TELEMETRY_CALL: usize = 0x315d2af;

// CModifier::GetValue(const CSortedArray* this, uint32_t key) -> i64
const OFF_MODIFIER_GET_VAL: usize = 0x2241b00;
const OFF_G_MODIFIER_DEFS: usize = 0x453ca28;
const OFF_G_FEATURE_FN: usize = 0x45a7638;

// CPdxParallelForRange::Init(this, start, end, mode, max_threads, pool_pair)
const OFF_PARFOR_RANGE_INIT: usize = 0x366b4c0;

// Paradox CEvent / CWorkerWakePool synchronization engine & Worker PopTaskOrWait
const OFF_WAIT_AUTO1: usize = 0x3661b30;
const OFF_WAIT_AUTO2: usize = 0x3661bb0;
const OFF_WAKE_N: usize = 0x3661c50;
const OFF_WAKE_ONE: usize = 0x3661d00;
const OFF_SIGNAL: usize = 0x3661ea0;
const OFF_WAIT_MAN: usize = 0x3661ef0;
const OFF_IS_SIG: usize = 0x3661f70;
const OFF_RESET: usize = 0x3661fb0;
const OFF_TASK_WAIT: usize = 0x3662b10;
const OFF_TRY_RUN_JOB: usize = 0x36669c0;
const OFF_POP_TASK_OR_WAIT: usize = 0x3666d70;
const OFF_SCHED_YIELD_PLT: usize = 0x5140d0;

// v1.0: CPdxNewDeleteAllocator vtable & original virtual methods
const OFF_PDX_ALLOC_VT: usize = 0x4349510;
const OFF_PDX_ALLOC_SLOT: usize = 0x10;
const OFF_PDX_FREE_SLOT: usize = 0x18;
const OFF_PDX_ALLOC_FN: usize = 0x6d2c50;
const OFF_PDX_FREE_FN: usize = 0x6d2c70;

// v1.0: Civil War freeze fix (CCivilWarSetup::Execute + CInGameIdler map/coastal overlay rebuild)
const OFF_CW_SETUP_EXEC: usize = 0x1bdfa80;
const OFF_INGAME_IDLER_VT: usize = 0x4467770;
const OFF_IDLER_MAP_REBUILD_SLOT: usize = 0x240;
const OFF_IDLER_MAP_REBUILD_FN: usize = 0x21aa250;

// v1.0 -> v1.3: NDefines::NAI & NDefines::NAITheatre supply/railway/motorization globals (.bss)
// + Native Wartime Land `supply_node` Auto-Builder (FixSupplyBottlenecks @ 0x742d40)
const OFF_NDEF_PRIO_SUPPLY_BLDG: usize = 0x4594d68; // i64 CFixedPoint64 (x100,000), vanilla 1.10 = 110_000
const OFF_NDEF_PRIO_RAILWAY: usize = 0x4594d78;     // i64 CFixedPoint64 (x100,000), vanilla 4.00 = 400_000
const OFF_NDEF_SUPPLY_FREQ_HRS: usize = 0x4595788;  // i32 hours, vanilla 168 (1 week)
const OFF_NDEF_SUPPLY_SAT_THR: usize = 0x4595798;   // i64 CFixedPoint64 (x100,000), vanilla 0.85 = 85_000
const OFF_NDEF_SUPPLY_MOT_FREQ: usize = 0x45957a8;  // i32 hours, vanilla 52
const OFF_NDEF_DIV_SUPPLY_MOT: usize = 0x4595e48;   // i64 CFixedPoint64 (x100,000), vanilla 0.80 = 80_000
const OFF_NDEF_SUPPLY_MAX_DEPTH: usize = 0x4596458; // i64 CFixedPoint64 (x100,000), vanilla 5.00 = 500_000
const OFF_NDEF_SUPPLY_CRISIS_LIM: usize = 0x4596468;// i64 CFixedPoint64 (x100,000), vanilla 0.10 = 10_000
const OFF_FIX_SUPPLY_BOTTLENECKS: usize = 0x742d40;
const OFF_BASE_AI_GET_TAG: usize = 0x6f0a50;
const OFF_BASE_AI_GET_COUNTRY: usize = 0x6efd10;
const OFF_BLDG_DB_PTR: usize = 0x453d360;
const OFF_BLDG_PROD_LINE_VT: usize = 0x43a13d8;
const OFF_COUNTRY_UNITS_DATA: usize = 0x290;
const OFF_COUNTRY_UNITS_LEN: usize = 0x29c;
const OFF_COUNTRY_CONSTR_PTR: usize = 0xf40;
const OFF_PROV_ID: usize = 0xa4;
const OFF_PROV_STATIC_DATA: usize = 0xd8;
const OFF_PROV_BLDG_CONTAINER: usize = 0x1b0;
const OFF_BLDG_CONT_CTRL_TAG: usize = 0x898e60;
const OFF_BLDG_CONT_CAN_CONSTR: usize = 0x896af0;
const OFF_BLDG_LEVEL_INIT: usize = 0x8933c0;
const OFF_BLDG_LEVEL_GET: usize = 0x892ec0;
const OFF_SBLDG_LOC_CTOR: usize = 0x8963c0;
const OFF_OP_NEW_PLT: usize = 0x513950;
const OFF_ADD_CONSTR_CMD_CTOR: usize = 0x1ce1b20;
const OFF_SESSION_POST: usize = 0x20b14c0;
const ADD_CONSTR_CMD_SIZE: usize = 0x48;

// v1.3: Active-Battleplan Empty-Tile `too_weak` Fix (CUnitOrder @ 0x2569859)
// Unblocks empty-tile capture (`HasLandUnitsInProvince == 0`); CanMoveIntoProvince still runs right after!
const OFF_EMPTY_TILE_SIG: usize = 0x2569859;
const OFF_EMPTY_TILE_PATCH: usize = 0x2569860;

// v1.3: Smart Armored & Mechanized AI (CAIStrategyStore::GetStrategyValue vtable + tank/upgrade NDefines::NAI)
const OFF_STRATEGY_STORE_VT: usize = 0x434ea90;
const OFF_STRATEGY_GET_VAL_SLOT: usize = 0x28;
const OFF_STRATEGY_GET_VAL_FN: usize = 0x85b570;
const OFF_CTOKEN_FROM_STRING: usize = 0x35f9550;
const OFF_NDEF_UPG_DEFICIT_DAYS: usize = 0x4594938;   // i32  (60 -> 210)
const OFF_NDEF_UPG_PCT_FORCES: usize = 0x4593aa8;     // fp64 (20_000 -> 35_000)
const OFF_NDEF_UPG_DIV_RELUCT: usize = 0x4593a98;     // i32  (7 -> 4)
const OFF_NDEF_VAR_XP_MOD_LAND: usize = 0x4592d38;    // i32  (35 -> 20)
const OFF_NDEF_VAR_XP_LEG_LAND: usize = 0x4592d68;    // i32  (35 -> 20)
const OFF_NDEF_VAR_XP_RES_LAND: usize = 0x4592d98;    // i32  (50 -> 30)
const OFF_NDEF_XP_UPG_LAND_EQ: usize = 0x4592f58;     // fp64 (100_000 -> 200_000)
const OFF_NDEF_XP_UPD_LAND_TMPL: usize = 0x4592f48;   // fp64 (200_000 -> 250_000)
const OFF_NDEF_ASSIGN_TANKS_WAR: usize = 0x4594788;   // fp64 (600_000 -> 1_000_000)

// v1.4 -> v1.5: Native Empty-Tile Capture v2 (CMoveCommand @ 0x253e000 + CSession::Post + VP/Hub/Port targeting)
const OFF_PROV_VP: usize = 0x38;                          // i32 CProvince::m_VictoryPoints (verified @ 0x8617eb)
const OFF_PROV_UNITS_DATA: usize = 0x190;
const OFF_PROV_UNITS_LEN: usize = 0x19c;
const OFF_PROV_CTRL_TAG: usize = 0x1a8;
const OFF_PROV_HAS_UNITS_OF_TYPE: usize = 0xdac220;
const OFF_TAG_GET_INDEX: usize = 0xda62c0;
const OFF_COUNTRY_IS_AT_WAR_WITH: usize = 0xd51480;
const OFF_UNIT_IS_RETREATING: usize = 0x1b55d60;
const OFF_UNIT_CAN_MOVE_INTO: usize = 0x1b6b4d0;
const OFF_MOVE_CMD_CTOR: usize = 0x253e000;
const MOVE_CMD_SIZE: usize = 0x88;

// v1.4: Anti-Frontline-Shuffling, Smart Naval Invasions & Strike Force Concentration (NDefines::NAI)
const OFF_NDEF_REASSIGN_FRONT: usize = 0x45947a8;         // fp64 (50_000 -> 20_000)
const OFF_NDEF_REASSIGN_FRONT_COMBAT: usize = 0x45947b8;  // fp64 (20_000 -> 5_000)
const OFF_NDEF_REDEPLOY_DIST_VS_ORD: usize = 0x45935c8;   // fp64 (100_000 -> 50_000)
const OFF_NDEF_INV_NO_PORT_FAC: usize = 0x4595258;        // fp64 (30_000 -> 5_000)
const OFF_NDEF_INV_MIN_PLAN_VAL: usize = 0x45952f8;       // fp64 (30_000 -> 45_000)
const OFF_NDEF_INV_MIN_ORG_FAC: usize = 0x4595308;        // fp64 (40_000 -> 65_000)
const OFF_NDEF_INV_MIN_UNITS_RDY: usize = 0x4595318;      // fp64 (25_000 -> 60_000)
const OFF_NDEF_INV_UNITS_MIN_PLAN: usize = 0x4595328;     // fp64 (75_000 -> 85_000)
const OFF_NDEF_INV_CANCEL_DISADV: usize = 0x4593f68;      // fp64 (350_000 -> 180_000)
const OFF_NDEF_INV_CANCEL_MIN_HRS: usize = 0x4593f78;     // i32  (720 -> 120)
const OFF_NDEF_INV_FAILED_AVOID: usize = 0x4595288;       // i32  (60 -> 120)
const OFF_NDEF_INV_FAILED_PORT_FAC: usize = 0x45952a8;    // fp64 (66_000 -> 35_000)
const OFF_NDEF_INV_COASTAL_PER_ORD: usize = 0x4593b38;    // i32  (24 -> 40)
const OFF_NDEF_NAVY_PREF_MAX_SIZE: usize = 0x4593b28;     // i32  (25 -> 60)
const OFF_NDEF_CAP_TF_MAX_CAP: usize = 0x4594b08;         // i32  (12 -> 16)
const OFF_NDEF_SCR_TF_MAX_SHIP: usize = 0x4594b18;        // i32  (12 -> 24)
const OFF_NDEF_STRIKE_RECALC_DAYS: usize = 0x45962d8;     // i32  (5 -> 3)
const OFF_NDEF_MAX_PATROL_STRIKE_R: usize = 0x4594cd8;    // f32  (4.0 -> 2.0)

// v1.5: Smart Air Concentration & Modern Air Upgrades (12 NDefines::NAI, auto-resolved by name with v1.20.x fallbacks)
const OFF_NDEF_AIR_PRIO_UPD_DAYS: usize = 0x4594118;      // i32  (4 -> 2)
const OFF_NDEF_AIR_SUP_FACTOR: usize = 0x45929f8;         // fp64 (250_000 -> 400_000)
const OFF_NDEF_AIR_SUP_CAS_RATIO: usize = 0x4593898;      // fp64 (75_000 -> 115_000)
const OFF_NDEF_AIR_INTERCEPT_FRAC: usize = 0x4593888;     // fp64 (25_000 -> 15_000)
const OFF_NDEF_LAND_AIR_SUP_IMP: usize = 0x45943e8;       // fp64 (40_000 -> 120_000)
const OFF_NDEF_LAND_CAS_PER_CMB: usize = 0x45944b8;       // fp64 (6_000_000 -> 10_000_000)
const OFF_NDEF_LAND_CAS_PER_ARMY: usize = 0x4594498;      // fp64 (3_000_000 -> 4_500_000)
const OFF_NDEF_LAND_CAS_ARMY_LIM: usize = 0x4594488;      // i32  (200 -> 400)
const OFF_NDEF_XP_UPG_AIR_EQ: usize = 0x4592f78;          // fp64 (100_000 -> 200_000)
const OFF_NDEF_VAR_XP_MOD_AIR: usize = 0x4592d58;         // i32  (25 -> 15)
const OFF_NDEF_VAR_XP_LEG_AIR: usize = 0x4592d88;         // i32  (25 -> 15)
const OFF_NDEF_VAR_XP_RES_AIR: usize = 0x4592db8;         // i32  (50 -> 25)

// v1.5: Smart Economy, Logistics Buffers, Fuel Discipline & Anti-Ally-Flooding (10 NDefines::NAI)
const OFF_NDEF_SUPPLY_TRAIN_FAC: usize = 0x4595708;       // fp64 (120_000 -> 145_000)
const OFF_NDEF_SUPPLY_TRUCK_BUF: usize = 0x45956f8;       // fp64 (150_000 -> 200_000)
const OFF_NDEF_CONSTR_PRIO_REPAIR: usize = 0x4594dd8;     // fp64 (30_000 -> 55_000)
const OFF_NDEF_FUEL_SAVE_DAYS: usize = 0x4594f08;         // i32  (30 -> 45)
const OFF_NDEF_FUEL_EXIT_RATIO: usize = 0x4594f28;        // fp64 (60_000 -> 50_000)
const OFF_NDEF_STOP_TRAIN_COMBAT: usize = 0x4593a48;      // fp64 (10_000 -> 5_000)
const OFF_NDEF_MIO_ASSIGN_RAND: usize = 0x4595e88;        // i32  (3 -> 1)
const OFF_NDEF_MOD_EQ_UPG_PASS: usize = 0x4595738;        // i32  (4 -> 8)
const OFF_NDEF_MAX_SUPPLY_DIV: usize = 0x4593c48;         // fp64 (175_000 -> 200_000)
const OFF_NDEF_ALLY_ASSIST_PCT: usize = 0x45951f8;        // fp64 (50_000 -> 75_000, verified @ 0x800433)

// v1.6: Industrial-Scaled AI Division Cap (CCountryAI::CalcWantedUnits @ 0x82d5e0 + 7 NDefines::NAI)
const OFF_CALC_WANTED_UNITS: usize = 0x82d5e0;
const OFF_NDEF_MIN_SUPPLY_SANITY: usize = 0x4593c38;      // i32  (100 -> 20)
const OFF_NDEF_WANTED_MP_DIVISOR: usize = 0x4593938;      // i32  (21000 -> 30000)
const OFF_NDEF_WANTED_W_FACTORIES: usize = 0x4593958;     // fp64 (45_000 -> 55_000)
const OFF_NDEF_WANTED_W_MANPOWER: usize = 0x4593968;      // fp64 (30_000 -> 20_000)
const OFF_NDEF_WANTED_MAX_CAP: usize = 0x4593988;         // i32  (500 -> 320)
const OFF_NDEF_RM_OBSOLETE_TMPL_D: usize = 0x4593ab8;     // i32  (180 -> 60)
const OFF_NDEF_CHECK_BEST_TMPL_D: usize = 0x4592f98;      // i32  (7 -> 5)

// v1.6: Anti-Waterworld, Convoy Defense & Garrison/Expeditionary Hygiene (17 active v1.20.x NDefines::NAI)
const OFF_NDEF_CONVOY_SAFETY_BUF: usize = 0x4593b58;      // fp64 (130_000 -> 155_000)
const OFF_NDEF_CONVOY_DEFICIT_MAX: usize = 0x4593b68;     // i32  (150 -> 220)
const OFF_NDEF_THREAT_SUNK_CONVOY: usize = 0x4593b78;     // i32  (25 -> 45)
const OFF_NDEF_THREAT_AVOID_REG: usize = 0x4593b88;       // i32  (250 -> 150)
const OFF_NDEF_THREAT_BLOCK_REG: usize = 0x4593b98;       // i32  (2500 -> 1200)
const OFF_NDEF_CONVOY_DEF_FUEL: usize = 0x4594fd8;        // fp64 (15_000 -> 25_000)
const OFF_NDEF_CONVOY_DANGER_MAX: usize = 0x45962a8;      // fp64 (40_000_000 -> 25_000_000)
const OFF_NDEF_XFER_DANGER_SHIPS: usize = 0x4594828;      // fp64 (5_000_000 -> 9_000_000)
const OFF_NDEF_NAVAL_XFER_AIR_IMP: usize = 0x4594168;     // fp64 (0 -> 150_000, require_pos=false)
const OFF_NDEF_EST_CONVOYS_DIV: usize = 0x45934c8;        // i32  (6 -> 9)
const OFF_NDEF_MAX_DIST_NAVAL_INV: usize = 0x4593c18;     // fp64 (20_000_000 -> 14_000_000)
const OFF_NDEF_AREA_CAP_MAX: usize = 0x4595c18;           // i32  (100 -> 24)
const OFF_NDEF_AREA_HOME_MAX: usize = 0x4595c38;          // i32  (10 -> 6)
const OFF_NDEF_STATE_CTRL_AREA: usize = 0x4593cc8;        // fp64 (40_000 -> 65_000)
const OFF_NDEF_MAX_UNITS_AREA: usize = 0x4593f98;         // fp64 (75_000 -> 55_000)
const OFF_NDEF_EXPED_PULL_DAYS: usize = 0x4594ab8;        // i32  (14 -> 30)
const OFF_NDEF_EXPED_MAX_RATIO: usize = 0x4594a58;        // fp64 (30_000 -> 20_000)

// v1.7: Year-, Tech- & Industry-Scaled AI Division Templates (PickTargetEntry @ 0x77f600 + CAITemplateEntry ctor + CSubUnitDatabase)
const OFF_PICK_TARGET_ENTRY: usize = 0x77f600;
const OFF_CAITPL_CTOR: usize = 0x85eb30;
const CAITPL_SIZE: usize = 0x278;
const OFF_SUBUNIT_DB_PTR: usize = 0x453db38;
const OFF_SUBUNIT_DB_GET: usize = 0x24bf600;
const OFF_SUBUNIT_IS_VALID_SLOT: usize = 0x24b6de0;
const OFF_SUBUNIT_IS_UNLOCKED: usize = 0x24b52d0;
const OFF_SUBUNIT_IS_ACTIVE: usize = 0x0c;
const OFF_NDEF_UPDATE_ROLES_HRS: usize = 0x4595758;       // i32  (48 -> 24)
const OFF_NDEF_XP_ARMY_SPIRIT: usize = 0x4592f18;         // fp64 (35_000 -> 20_000)

// v1.1: Smart Airbase Expansion (CAIConstruction::GetBuildingQueuePrio + Air Coverage NDefines::NAI)
const OFF_GET_BLDG_QUEUE_PRIO: usize = 0x74f4d0;
const OFF_CONSTR_ITEM_INNER: usize = 0x78;
const OFF_CONSTR_BUILDING_PTR: usize = 0x1c0;
const OFF_BLDG_IS_AIR_BASE: usize = 0x33b;
const OFF_NDEF_WANTED_PLANES_FAC: usize = 0x45938c8; // fp64 (50_000 -> 75_000)
const OFF_NDEF_AIR_COV_STAY_PUT: usize = 0x45954f8;  // fp64 (50_000 -> 75_000)
const OFF_NDEF_OUR_COMBATS_AIR: usize = 0x4594408;   // fp64 (15_500_000 -> 45_000_000)
const OFF_NDEF_FIGHTERS_PER_PLN: usize = 0x4594478;  // fp64 (100_000 -> 200_000)
const OFF_NDEF_DEF_SUPPLY_AIR: usize = 0x4594318;    // fp64 (400_000 -> 900_000)

// v1.1 -> v1.2: Tactical Prudence, Equipment Conservation & AIFC Spearheads (Sheep AI non-cheating NDefines::NAI)
// NOTE: PLAN_ATTACK_MIN_STRENGTH_FACTOR_* are intentionally left untouched at vanilla because CUnitOrder (0x2569859)
// checks that flag even when stepping into undefended empty tiles. Anti-suicide & equipment preservation use
// ATTACK_HEAVILY_DEFENDED_LIMIT, PLAN_VALUE_TO_EXECUTE, STR/ORG_UNIT_WEAK, PLAN_FACTION_WEAK_TO_ABORT,
// CANCEL_COMBAT_* and unit-training/equipment reserve thresholds which never block empty-tile advances!
const OFF_NDEF_ATK_HEAVY_DEF_LIM: usize = 0x4593f38;   // fp64 (50_000 -> 95_000)
const OFF_NDEF_PLAN_VAL_EXECUTE: usize = 0x4593008;    // fp64 signed (-50_000 -> -10_000)
const OFF_NDEF_LOC_BAL_ADVANCE: usize = 0x4592bf8;     // fp64 (> 0 -> 0, Sheep AI: advance cleanly into open tiles)
const OFF_NDEF_STR_UNIT_WEAK: usize = 0x4593548;       // fp64 (30_000 -> 50_000)
const OFF_NDEF_ORG_UNIT_WEAK: usize = 0x4593558;       // fp64 (25_000 -> 35_000)
const OFF_NDEF_PLAN_WEAK_ABORT: usize = 0x45935a8;     // fp64 (65_000 -> 45_000)
const OFF_NDEF_CANCEL_DISADV_RAT: usize = 0x4593f48;   // fp64 (150_000 -> 115_000)
const OFF_NDEF_CANCEL_MIN_DUR_HR: usize = 0x4593f58;   // i32  (48 -> 12)
const OFF_NDEF_DESP_WEAK_STR_LIM: usize = 0x4594a18;   // fp64 (35_000 -> 65_000)
const OFF_NDEF_MIN_FIELD_STR_BLD: usize = 0x4594048;   // fp64 (70_000 -> 88_000: halt division spam during deficit)
const OFF_NDEF_START_TRAIN_EQ: usize = 0x45939f8;      // fp64 (40_000 -> 85_000)
const OFF_NDEF_STOP_TRAIN_EQ: usize = 0x4593a08;       // fp64 (25_000 -> 75_000: stop burning rifles in exercises)
const OFF_NDEF_DEPLOY_MIN_EQ_WAR: usize = 0x4592ab8;   // fp64 (85_000 -> 90_000)
const OFF_NDEF_PROD_EQ_SURPLUS: usize = 0x45929d8;     // fp64 (80_000 -> 100_000)
const OFF_NDEF_FRONT_EVAL_ACC: usize = 0x45951c8;      // fp64 (100_000 -> 150_000)
const OFF_NDEF_FRONT_EVAL_AIR: usize = 0x45951d8;      // fp64 (100_000 -> 200_000)
const OFF_NDEF_FRONT_EVAL_SUPLCK: usize = 0x45951e8;   // fp64 (100_000 -> 150_000)
const OFF_NDEF_TERRAIN_IMPORT: usize = 0x4594778;      // fp64 (1_000_000)
const OFF_NDEF_TANKS_MOUNTAINS: usize = 0x4594758;     // fp64 signed (-> -1_500_000)
const OFF_NDEF_TANKS_JUNGLE: usize = 0x4594768;        // fp64 signed (-> -2_000_000)
const OFF_NDEF_ENTRENCH_WEIGHT: usize = 0x45934d8;     // fp64 (200_000 -> 220_000: gentle, avoids freezing advances)
const OFF_NDEF_ENCIRCLE_DISC_HRS: usize = 0x4593af8;   // i32  (72 -> 24)
const OFF_NDEF_BULGE_LOW_CUTOFF: usize = 0x45940e8;    // fp64 (95_000 -> 120_000)
const OFF_NDEF_BULGE_HIGH_CUTOFF: usize = 0x45940d8;   // fp64 (150_000 -> 180_000)
const OFF_NDEF_CUTOFF_EDGE_PROX: usize = 0x45940f8;    // i32  (2 -> 1)
const OFF_NDEF_MAX_MICRO_ATKS: usize = 0x4593c78;      // i32  (3 -> 5)
const OFF_NDEF_MICRO_INACT_VAL: usize = 0x4593f88;     // fp64 (25_000 -> 15_000)
const OFF_NDEF_AIFC_UPD_DAYS: usize = 0x4595ec8;       // i32  (5 -> 4)
const OFF_NDEF_AIFC_UNIT_RATIO: usize = 0x4595f18;     // fp64 (15_000 -> 22_000)
const OFF_NDEF_AIFC_ACTIVATE_ORG: usize = 0x4595f48;   // fp64 (20_000 -> 30_000)
const OFF_NDEF_AIFC_NUDGE_DAYS: usize = 0x4595f78;     // i32  (15 -> 10)
const OFF_NDEF_AIFC_HARDNESS: usize = 0x4595fd8;       // fp64 (30_000_000 -> 80_000_000)
const OFF_NDEF_AIFC_ARMOR: usize = 0x4595fb8;          // fp64 (3_000_000 -> 8_000_000)
const OFF_NDEF_AIFC_SOFT_ATK: usize = 0x4595f98;       // fp64 (600_000 -> 1_200_000)
const OFF_NDEF_AIFC_HARD_ATK: usize = 0x4595fa8;       // fp64 (800_000 -> 1_600_000)
const OFF_NDEF_AIFC_EXPERIENCE: usize = 0x4596048;     // fp64 (30_000_000 -> 50_000_000)
const OFF_NDEF_AIFC_TGT_SUPPLY: usize = 0x4596068;     // fp64 (2_000_000 -> 3_000_000)
const OFF_NDEF_AIFC_TGT_PORT: usize = 0x4596078;       // fp64 (1_000_000 -> 1_500_000)
const OFF_NDEF_AIFC_TGT_PORT_LVL: usize = 0x4596088;   // fp64 (100_000 -> 200_000)
const OFF_NDEF_AIFC_COST_MTN: usize = 0x4596128;       // fp64 (300_000 -> 400_000)

// v1.2: Smart Peace Conference Anti-Bordergore (CPeaceWinnerAi::CalcStateActionScore + CPeaceConference::IsStateClaimedBy)
const OFF_PEACE_CALC_STATE_SCORE: usize = 0xeafef0;
const OFF_PEACE_IS_STATE_CLAIMED: usize = 0xe8af30;
const OFF_STATE_DATA_PTR: usize = 0x20;
const OFF_STATE_CORES_DATA: usize = 0xb0;
const OFF_STATE_CORES_LEN: usize = 0xbc;
const OFF_STATE_OWNER_TAG: usize = 0xc8;
const OFF_STATEDATA_NEIGHBORS_DATA: usize = 0x108;
const OFF_STATEDATA_NEIGHBORS_LEN: usize = 0x114;
const OFF_STATEDATA_IS_COASTAL: usize = 0x155;
const PEACE_ACT_TAKE_STATES: i32 = 0x30cf;
const PEACE_ACT_GIVE_STATES: i32 = 0x29e6;
const PEACE_ACT_PUPPET: i32 = 0x30d1;
const OFF_NDEF_PEACE_FOLD_TURNS: usize = 0x45957f8;    // i32  (2 -> 1)
const OFF_NDEF_PEACE_TIE_DIST: usize = 0x4595818;      // fp64 (100_000 -> 400_000)

// v1.0: Peaceful minor AI hourly throttling (CCountryAI vtable & CCountry field offsets)
const OFF_COUNTRY_AI_VT: usize = 0x434b3b8;
const OFF_COUNTRY_AI_PASS1_SLOT: usize = 0x18;
const OFF_COUNTRY_AI_PASS1_FN: usize = 0x6efbd0;
const OFF_COUNTRY_AI_PASS2_SLOT: usize = 0x20;
const OFF_COUNTRY_AI_PASS2_FN: usize = 0x6f0a40;
const OFF_COUNTRY_HAS_HUMAN: usize = 0xd3d620;
const OFF_DIPLO_IS_AT_WAR: usize = 0xa4f520;
const OFF_GS_CDATE_HOURS: usize = 0x460; // gs + 0x458 + 0x08
const OFF_COUNTRY_TAG_ID: usize = 0x08;
const OFF_COUNTRY_NUM_STATES: usize = 0x484;
const OFF_COUNTRY_DIPLO_PTR: usize = 0xf60;
const OFF_COUNTRY_IS_MAJOR: usize = 0x141a;

const HOI4_TEXT_START: usize = 0x5141c0;
const HOI4_TEXT_END: usize = 0x5141c0 + 0x316f52e;

const SIG_PUSH_RBP_4157_4156: [u8; 8] = [0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56];
const SIG_DTOR_5350_4883: [u8; 8] = [0x55, 0x48, 0x89, 0xe5, 0x53, 0x50, 0x48, 0x83];
const SIG_HW_CONC_MIN4: [u8; 8] = [0x55, 0x48, 0x89, 0xe5, 0xe8, 0xe7, 0x0e, 0xeb];
const SIG_EXEC_TASK_NOW1: [u8; 5] = [0xe8, 0x62, 0xc0, 0xea, 0xfc];
const SIG_EXEC_TASK_NOW2: [u8; 5] = [0xe8, 0xd2, 0xbf, 0xea, 0xfc];
const SIG_SIGNAL_ISSIG: [u8; 8] = [0x55, 0x48, 0x89, 0xe5, 0x41, 0x56, 0x53, 0x48];
const SIG_RESET: [u8; 8] = [0x55, 0x48, 0x89, 0xe5, 0x53, 0x50, 0x48, 0x89];
const SIG_SESSION_UPDATE: [u8; 14] = [
    0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x53, 0x50,
];
const SIG_TICK_CLOCK: [u8; 10] = [
    0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56, 0x53, 0x50,
];
const SIG_SHOULD_RENDER_MIDTICK: [u8; 17] = [
    0x55, 0x48, 0x89, 0xe5, 0x41, 0x56, 0x53, 0x48, 0x83, 0xec, 0x10, 0x41, 0x89, 0xf6, 0x48,
    0x89, 0xfb,
];
const SIG_SET_LOGGER: [u8; 10] = [0x55, 0x48, 0x89, 0xe5, 0x48, 0x89, 0xf8, 0x48, 0x8b, 0x3d];
const SIG_FILE_FSYNC: [u8; 14] = [
    0x55, 0x48, 0x89, 0xe5, 0x41, 0x56, 0x53, 0x8b, 0x1f, 0x89, 0xdf, 0xbe, 0x03, 0x00,
];
const SIG_TELEMETRY_CALL: [u8; 5] = [0xe8, 0xbc, 0x61, 0x3b, 0xfd];
const SIG_PARFOR_RANGE: [u8; 14] = [
    0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x53, 0x50,
];
const SIG_MODIFIER_GET_VAL: [u8; 17] = [
    0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56, 0x53, 0x50, 0x48, 0x8b, 0x1f, 0x48, 0x63,
    0x4f, 0x0c,
];
const SIG_POP_TASK_OR_WAIT: [u8; 20] = [
    0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x53, 0x50, 0x49,
    0x89, 0xf7, 0x49, 0x89, 0xfc,
];
const SIG_TASK_WAIT: [u8; 16] = [
    0x55, 0x48, 0x89, 0xe5, 0x53, 0x50, 0x48, 0x89, 0xfb, 0x48, 0x8b, 0x7f, 0x18, 0x48, 0x85,
    0xff,
];
const SIG_SCHED_YIELD_PLT: [u8; 16] = [
    0xff, 0x25, 0x92, 0x8f, 0xff, 0x03, 0x68, 0x0a, 0x02, 0x00, 0x00, 0xe9, 0x40, 0xdf, 0xff,
    0xff,
];
const SIG_CW_SETUP_EXEC: [u8; 20] = [
    0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x53, 0x48, 0x81,
    0xec, 0x78, 0x03, 0x00, 0x00,
];
const SIG_GET_BLDG_QUEUE_PRIO: [u8; 20] = [
    0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x53, 0x48, 0x81,
    0xec, 0xd8, 0x00, 0x00, 0x00,
];
const SIG_PEACE_CALC_STATE_SCORE: [u8; 20] = [
    0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x53, 0x48, 0x81,
    0xec, 0xf8, 0x00, 0x00, 0x00,
];
const SIG_PEACE_IS_STATE_CLAIMED: [u8; 8] = [0x55, 0x48, 0x89, 0xe5, 0x48, 0x8b, 0x8f, 0xf0];
const SIG_FIX_SUPPLY_BOTTLENECKS: [u8; 17] = [
    0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x53, 0x48, 0x83,
    0xec, 0x68,
];
const SIG_EMPTY_TILE_BRANCH: [u8; 12] = [
    0x80, 0xbd, 0x40, 0xff, 0xff, 0xff, 0x00, 0x75, 0xde, 0x49, 0x8b, 0x06,
];
const SIG_CALC_WANTED_UNITS: [u8; 20] = [
    0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x53, 0x48, 0x81,
    0xec, 0xd8, 0x00, 0x00, 0x00,
];
const SIG_DEFLATE_INIT2: [u8; 16] = [
    0x55, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x53, 0x50, 0x48, 0x8b, 0x44, 0x24,
    0x40,
];
const SIG_PICK_TARGET_ENTRY: [u8; 21] = [
    0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x53, 0x50, 0x83,
    0xbe, 0xa4, 0x01, 0x00, 0x00, 0x00,
];
const SIG_CAITPL_CTOR: [u8; 8] = [0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56];
const SIG_SUBUNIT_IS_UNLOCKED: [u8; 8] = [0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56];

// ============================================================================
// Raw Linux libc / syscalls (zero external crate dependencies)
// ============================================================================
const PROT_READ: c_int = 1;
const PROT_WRITE: c_int = 2;
const PROT_EXEC: c_int = 4;
const MAP_PRIVATE: c_int = 0x02;
const MAP_ANONYMOUS: c_int = 0x20;
const CLOCK_MONOTONIC: c_int = 1;
const CLOCK_PROCESS_CPUTIME_ID: c_int = 2;
const RTLD_NEXT: *mut c_void = (-1isize) as *mut c_void;

const SYS_GETTID: c_long = 186;
const SYS_FUTEX: c_long = 202;
const SYS_SCHED_SETAFFINITY: c_long = 203;
const FUTEX_WAIT_PRIVATE: c_long = 128;
const FUTEX_WAKE_PRIVATE: c_long = 129;

const SIGPROF: c_int = 27;
const SA_SIGINFO: c_int = 4;
const SA_RESTART: c_int = 0x1000_0000;
const ITIMER_PROF: c_int = 2;
const UCONTEXT_RIP_OFF: usize = 168;

#[repr(C)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}

#[repr(C)]
struct Timeval {
    tv_sec: i64,
    tv_usec: i64,
}

#[repr(C)]
struct Itimerval {
    it_interval: Timeval,
    it_value: Timeval,
}

#[repr(C)]
struct Sigaction {
    sa_sigaction: usize,
    sa_flags: usize,
    sa_restorer: usize,
    sa_mask: [u64; 16],
}

#[repr(C)]
struct Elf64Phdr {
    p_type: u32,
    p_flags: u32,
    p_offset: u64,
    p_vaddr: u64,
    p_paddr: u64,
    p_filesz: u64,
    p_memsz: u64,
    p_align: u64,
}

#[repr(C)]
struct DlPhdrInfo {
    dlpi_addr: usize,
    dlpi_name: *const c_char,
    dlpi_phdr: *const Elf64Phdr,
    dlpi_phnum: u16,
}

#[repr(C)]
struct DlInfo {
    dli_fname: *const c_char,
    dli_fbase: *mut c_void,
    dli_sname: *const c_char,
    dli_saddr: *mut c_void,
}

type DlIterateCb = unsafe extern "C" fn(*mut DlPhdrInfo, usize, *mut c_void) -> c_int;
type PthreadSetnameFn = unsafe extern "C" fn(usize, *const c_char) -> c_int;
type SessionUpdateFn = unsafe extern "C" fn(*mut u8);
type TickClockFn = unsafe extern "C" fn(*mut u8, f32);
type IdlerBoolMethodFn = unsafe extern "C" fn(*const u8) -> u8;
type TimerGetSecFn = unsafe extern "C" fn(*const u8) -> f64;
type LoggerDtorFn = unsafe extern "C" fn(*mut u8);
type LoggerWriteFn = unsafe extern "C" fn(*mut u8, c_int, *const StdString, c_int, *const StdString);

#[repr(C)]
struct StdString {
    ptr: *const u8,
    len: usize,
}
type ParforRangeInitFn =
    unsafe extern "C" fn(*mut u8, c_int, c_int, c_int, c_int, *const u8);
type ModifierGetValFn = unsafe extern "C" fn(*const u8, u32) -> i64;
type FeatureMaskFn = unsafe extern "C" fn() -> u32;
type PoolWakeFn = unsafe extern "C" fn(*const u8, c_int);
type EventWaitFn = unsafe extern "C" fn(*mut u8);
type TryRunJobFn = unsafe extern "C" fn(*mut u8) -> u8;
type PdxAllocFn = unsafe extern "C" fn(*mut u8, usize, usize) -> *mut u8;
type PdxFreeFn = unsafe extern "C" fn(*mut u8, *mut u8);
type CwSetupExecFn = unsafe extern "C" fn(*mut u8, *mut u8, u8);
type IdlerMapRebuildFn = unsafe extern "C" fn(*mut u8) -> u8;
type GetBldgQueuePrioFn = unsafe extern "C" fn(*mut u8, *const u8) -> i64;
type PeaceCalcStateScoreFn = unsafe extern "C" fn(
    *const u8,
    *const i32,
    *const i32,
    *const i32,
    i32,
    i32,
    usize,
    usize,
    usize,
) -> i64;
type PeaceIsStateClaimedFn = unsafe extern "C" fn(*const u8, i32, *const i32) -> u8;
type CountryAiPassFn = unsafe extern "C" fn(*mut u8, usize, usize);
type OwnerAccessCountryFn = unsafe extern "C" fn(*mut u8) -> *mut u8;
type CountryHasHumanFn = unsafe extern "C" fn(*mut u8) -> u8;
type DiploIsAtWarFn = unsafe extern "C" fn(*const u8, u8) -> u8;
type FixSupplyBottlenecksFn = unsafe extern "C" fn(*mut u8);
type BaseAiResolveFn = unsafe extern "C" fn(*mut u8) -> *mut u8;
type BaseAiGetTagFn = unsafe extern "C" fn(*mut u8) -> *const u32;
type GsGetProvinceFn = unsafe extern "C" fn(*const u8, i32) -> *const u8;
type BldgContCtrlTagFn = unsafe extern "C" fn(*const u8) -> *const u32;
type BldgContCanConstrFn = unsafe extern "C" fn(*const u8, *const u8, u8) -> u8;
type BldgLevelInitFn = unsafe extern "C" fn(*mut [u64; 4], *const u8, *const u8);
type BldgLevelGetFn = unsafe extern "C" fn(*mut [u64; 4]) -> i32;
type SBldgLocCtorFn = unsafe extern "C" fn(*mut [u64; 4], *const u8, *const u8);
type OpNewFn = unsafe extern "C" fn(usize) -> *mut u8;
type AddConstrCmdCtorFn = unsafe extern "C" fn(*mut u8, u8, *const u32, *const [u64; 4], i32);
type SessionPostFn = unsafe extern "C" fn(*mut u8, *const u32);
type GetStrategyValueFn = unsafe extern "C" fn(*const u8, i32, i32, i32) -> i32;

#[repr(C)]
struct LinStrView {
    len: u64,
    ptr: *const u8,
}
type CTokenFromStringFn = unsafe extern "C" fn(*const LinStrView) -> i32;
type ProvHasUnitsOfTypeFn = unsafe extern "C" fn(*const u8, i32) -> u8;
type TagGetIndexFn = unsafe extern "C" fn(*const i32) -> i32;
type CountryIsAtWarWithFn = unsafe extern "C" fn(*const u8, *const [i32; 2]) -> u8;
type UnitAsLandFn = unsafe extern "C" fn(*const u8) -> *const u8;
type UnitBoolFn = unsafe extern "C" fn(*const u8) -> u8;
type UnitGetOrgRatioFn = unsafe extern "C" fn(*const u8) -> i64;
type UnitCanMoveIntoFn = unsafe extern "C" fn(*const u8, *const u8) -> u8;
type MoveCmdCtorFn =
    unsafe extern "C" fn(*mut u8, *const u8, i32, u8, i32, u8, u8, u8, u8, u8);
type CmdCanExecFn = unsafe extern "C" fn(*mut u8, u8) -> u8;
type CmdDtorFn = unsafe extern "C" fn(*mut u8);
type CalcWantedUnitsFn = unsafe extern "C" fn(*mut u8, *mut u8) -> i32;
type DeflateInit2Fn = unsafe extern "C" fn(
    *mut c_void,
    c_int,
    c_int,
    c_int,
    c_int,
    c_int,
    *const c_char,
    c_int,
) -> c_int;
type PickTargetEntryFn = unsafe extern "C" fn(*mut u8, *const u8, *const u8, *const u8) -> *mut u8;
type CaiTplCtorFn = unsafe extern "C" fn(*mut u8, *const LinCString, i32);
type SubUnitDbGetFn = unsafe extern "C" fn(*const u8, i32) -> *const u8;
type SubUnitValidSlotFn = unsafe extern "C" fn(*const u8, i32) -> u8;
type SubUnitUnlockedFn = unsafe extern "C" fn(*const u8, *const u32) -> u8;

#[repr(C)]
struct LinCString {
    ptr: *const u8,
    len: usize,
    sso: [u8; 16],
    hash: u32,
    _pad: u32,
}

unsafe extern "C" {
    fn mmap(
        addr: *mut c_void,
        length: usize,
        prot: c_int,
        flags: c_int,
        fd: c_int,
        offset: isize,
    ) -> *mut c_void;
    fn mprotect(addr: *mut c_void, len: usize, prot: c_int) -> c_int;
    fn clock_gettime(clk_id: c_int, tp: *mut Timespec) -> c_int;
    fn dl_iterate_phdr(cb: DlIterateCb, data: *mut c_void) -> c_int;
    fn dladdr(addr: *const c_void, info: *mut DlInfo) -> c_int;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn syscall(num: c_long, ...) -> c_long;
    fn sched_yield() -> c_int;
    fn sigaction(signum: c_int, act: *const Sigaction, oldact: *mut Sigaction) -> c_int;
    fn setitimer(which: c_int, new_value: *const Itimerval, old_value: *mut Itimerval) -> c_int;
    fn pthread_self() -> usize;
    fn _exit(status: c_int) -> !;
}

#[inline(always)]
fn now_ns() -> u64 {
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe {
        clock_gettime(CLOCK_MONOTONIC, &mut ts);
    }
    (ts.tv_sec as u64)
        .wrapping_mul(1_000_000_000)
        .wrapping_add(ts.tv_nsec as u64)
}

#[inline(always)]
fn now_cpu_ns() -> u64 {
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe {
        clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &mut ts);
    }
    (ts.tv_sec as u64)
        .wrapping_mul(1_000_000_000)
        .wrapping_add(ts.tv_nsec as u64)
}

#[inline(always)]
fn rdtsc() -> u64 {
    unsafe { core::arch::x86_64::_rdtsc() }
}

#[inline(always)]
fn current_tid() -> i32 {
    unsafe { syscall(SYS_GETTID) as i32 }
}

fn pin_current_thread_to_cpu(cpu_id: usize) -> bool {
    if cpu_id >= 128 {
        return false;
    }
    let mut mask: [u64; 2] = [0, 0];
    mask[cpu_id / 64] = 1u64 << (cpu_id % 64);
    unsafe {
        syscall(
            SYS_SCHED_SETAFFINITY,
            0usize,
            std::mem::size_of_val(&mask),
            mask.as_ptr(),
        ) == 0
    }
}

#[inline(always)]
fn futex_wait(word: &AtomicU32, expected: u32) {
    unsafe {
        syscall(
            SYS_FUTEX,
            word as *const AtomicU32 as *const u32,
            FUTEX_WAIT_PRIVATE,
            expected as c_long,
            0usize,
            0usize,
            0usize,
        );
    }
}

#[inline(always)]
fn futex_wake_all(word: &AtomicU32) {
    unsafe {
        syscall(
            SYS_FUTEX,
            word as *const AtomicU32 as *const u32,
            FUTEX_WAKE_PRIVATE,
            i32::MAX as c_long,
            0usize,
            0usize,
            0usize,
        );
    }
}

// ============================================================================
// Global State, Zone Profiler, and SIGPROF RIP Sampler
// ============================================================================
const TABLE_CAP: usize = 2048;
const SAMPLE_BUCKETS: usize = 8192;

struct ZoneSlot {
    name_ptr: AtomicUsize,
    calls: AtomicU64,
    total_ns: AtomicU64,
    max_ns: AtomicU64,
    main_ns: AtomicU64,
    worker_ns: AtomicU64,
}

impl ZoneSlot {
    const fn new() -> Self {
        Self {
            name_ptr: AtomicUsize::new(0),
            calls: AtomicU64::new(0),
            total_ns: AtomicU64::new(0),
            max_ns: AtomicU64::new(0),
            main_ns: AtomicU64::new(0),
            worker_ns: AtomicU64::new(0),
        }
    }
}

struct SampleSlot {
    key: AtomicUsize,
    main_hits: AtomicU64,
    worker_hits: AtomicU64,
}

impl SampleSlot {
    const fn new() -> Self {
        Self {
            key: AtomicUsize::new(0),
            main_hits: AtomicU64::new(0),
            worker_hits: AtomicU64::new(0),
        }
    }
}

static ZONES: [ZoneSlot; TABLE_CAP] = [const { ZoneSlot::new() }; TABLE_CAP];
static SAMPLES: [SampleSlot; SAMPLE_BUCKETS] = [const { SampleSlot::new() }; SAMPLE_BUCKETS];

static PIE_BASE: AtomicUsize = AtomicUsize::new(0);
static MAIN_TID: AtomicI32 = AtomicI32::new(0);
static MAIN_PTHREAD: AtomicUsize = AtomicUsize::new(0);
static FAST_TASK_WAIT_ENABLED: AtomicBool = AtomicBool::new(false);
static FAST_YIELD_ENABLED: AtomicBool = AtomicBool::new(false);
static YIELD_ELIDED: AtomicU64 = AtomicU64::new(0);
static HOURLY_PTR: AtomicUsize = AtomicUsize::new(0);
static TOTAL_HOURS: AtomicU64 = AtomicU64::new(0);
static BENCH_WARMUP_HOURS: AtomicU64 = AtomicU64::new(24);
static BENCH_MAX_HOURS: AtomicU64 = AtomicU64::new(0);
static BENCH_START_NS: AtomicU64 = AtomicU64::new(0);
static BENCH_START_CPU_NS: AtomicU64 = AtomicU64::new(0);
static BENCH_RECORDING: AtomicBool = AtomicBool::new(false);
static BENCH_FINISHED: AtomicBool = AtomicBool::new(false);
static COLLECT_ZONES: AtomicBool = AtomicBool::new(false);
static PROFILE_STARTED_SIM: AtomicBool = AtomicBool::new(false);

static OVERRIDE_THREADS: AtomicI32 = AtomicI32::new(0);
static AFFINITY_ENABLED: AtomicBool = AtomicBool::new(false);
static WORKER_PIN_COUNTER: AtomicUsize = AtomicUsize::new(0);
static BG_PIN_COUNTER: AtomicUsize = AtomicUsize::new(0);
static TOPO_WORKER_CPUS: [AtomicU32; 64] = [const { AtomicU32::new(0) }; 64];
static TOPO_WORKER_LEN: AtomicUsize = AtomicUsize::new(0);
static TOPO_BG_CPUS: [AtomicU32; 64] = [const { AtomicU32::new(0) }; 64];
static TOPO_BG_LEN: AtomicUsize = AtomicUsize::new(0);
static ACTIVE_FOR_HOI4: AtomicBool = AtomicBool::new(false);
static SAMPLE_ENABLED: AtomicBool = AtomicBool::new(false);
static TOTAL_SAMPLES_MAIN: AtomicU64 = AtomicU64::new(0);
static TOTAL_SAMPLES_WORK: AtomicU64 = AtomicU64::new(0);

// Fast-event & Lock-free Worker Scheduler tuning
static FAST_EVENT_ENABLED: AtomicBool = AtomicBool::new(false);
static FAST_SCHED_ENABLED: AtomicBool = AtomicBool::new(false);
static SCHED_WATCHER_POLLS: AtomicU64 = AtomicU64::new(0);
static NO_JOB_CLOCK_ENABLED: AtomicBool = AtomicBool::new(false);
static SPIN_ITERS: AtomicU32 = AtomicU32::new(0);
static FAST_WAKE_SPUN: AtomicU64 = AtomicU64::new(0);
static FAST_WAKE_FUTEX: AtomicU64 = AtomicU64::new(0);

// Breakthrough 1: Render-Aware Multi-Tick Speed-5 Bursting (UpdateSession hook)
static ORIG_SESSION_UPDATE: AtomicUsize = AtomicUsize::new(0);
static TARGET_FRAME_NS: AtomicU64 = AtomicU64::new(0);
static MAX_BURST_TICKS: AtomicU64 = AtomicU64::new(16);
static FRAMES_RENDERED: AtomicU64 = AtomicU64::new(0);
static ACTIVE_SIM_FRAMES: AtomicU64 = AtomicU64::new(0);
static ACTIVE_SIM_NS: AtomicU64 = AtomicU64::new(0);
static BURST_EXTRA_TICKS: AtomicU64 = AtomicU64::new(0);
static PREV_SESSION_END_NS: AtomicU64 = AtomicU64::new(0);
static LAST_FRAME_START_NS: AtomicU64 = AtomicU64::new(0);
static EMA_RENDER_NS: AtomicU64 = AtomicU64::new(8_000_000);
static EMA_TICK_NS: AtomicU64 = AtomicU64::new(14_000_000);
static WORST_FRAME_NS: AtomicU64 = AtomicU64::new(0);
static IN_BURST: AtomicBool = AtomicBool::new(false);

// Breakthrough 4: Anti-Freeze Mid-Tick Frame Pacer (ShouldRenderMidTick @ 0x20b07a0)
static SMOOTH_FPS: AtomicU64 = AtomicU64::new(0);
static MID_TICK_CHECKS: AtomicU64 = AtomicU64::new(0);
static MID_TICK_FAST_SKIP: AtomicU64 = AtomicU64::new(0);
static MID_TICK_RENDERS: AtomicU64 = AtomicU64::new(0);
static LAST_MID_CHECK_TSC: AtomicU64 = AtomicU64::new(0);
static TSC_PER_MS: AtomicU64 = AtomicU64::new(0);
static TSC_CAL_NS: AtomicU64 = AtomicU64::new(0);
static TSC_CAL_TSC: AtomicU64 = AtomicU64::new(0);

// Breakthrough 5: Lock-Free error.log Spam Deduplicator v2 (SetLogger @ 0x361bec0)
const LOG_DEDUP_CAP: usize = 8192;
const LOG_VT_CAP: usize = 16;
struct LogDedupSlot {
    hash: AtomicU64,
    count: AtomicU32,
}
impl LogDedupSlot {
    const fn new() -> Self {
        Self {
            hash: AtomicU64::new(0),
            count: AtomicU32::new(0),
        }
    }
}
static LOG_DEDUP: [LogDedupSlot; LOG_DEDUP_CAP] = [const { LogDedupSlot::new() }; LOG_DEDUP_CAP];
static LOG_VT_KEYS: [AtomicUsize; LOG_VT_CAP] = [const { AtomicUsize::new(0) }; LOG_VT_CAP];
static LOG_VT_ORIG: [AtomicUsize; LOG_VT_CAP] = [const { AtomicUsize::new(0) }; LOG_VT_CAP];
static QUIET_LOG_ENABLED: AtomicBool = AtomicBool::new(false);
static LOG_ALLOWED: AtomicU64 = AtomicU64::new(0);
static LOG_SUPPRESSED: AtomicU64 = AtomicU64::new(0);

// Breakthrough 6 & 7: Fast Save v2 (skip blocking fsync + fast zlib level=1) & Telemetry Blocker
static FAST_SAVE_ENABLED: AtomicBool = AtomicBool::new(false);
static FSYNC_SKIPPED: AtomicU64 = AtomicU64::new(0);
static ORIG_DEFLATE_INIT2: AtomicUsize = AtomicUsize::new(0);
static ZLIB_FAST_CLAMPS: AtomicU64 = AtomicU64::new(0);
static NO_TELEMETRY_ENABLED: AtomicBool = AtomicBool::new(false);

// Breakthrough 2: Pure Rust Zen-3 Branchless CModifier::GetValue
static ORIG_MODIFIER_GET_VAL: AtomicUsize = AtomicUsize::new(0);
static VERIFY_MOD_REMAINING: AtomicU64 = AtomicU64::new(0);
static VERIFY_MOD_MISMATCHES: AtomicU64 = AtomicU64::new(0);
static FAST_MOD_ENABLED: AtomicBool = AtomicBool::new(false);

// Breakthrough 3: Adaptive Country-Loop Grain (chunk=1 only for 17..=220 country-scale loops)
static ORIG_PARFOR_RANGE_INIT: AtomicUsize = AtomicUsize::new(0);
static COUNTRY_GRAIN_ENABLED: AtomicBool = AtomicBool::new(false);
static PARFOR_REBALANCED: AtomicU64 = AtomicU64::new(0);
static PARFOR_TOTAL: AtomicU64 = AtomicU64::new(0);

// v1.0 Module 11: Lock-Free Slab + TLS Magazine Allocator (CPdxNewDeleteAllocator)
static FAST_ALLOC_ENABLED: AtomicBool = AtomicBool::new(false);
static ORIG_PDX_ALLOC: AtomicUsize = AtomicUsize::new(0);
static ORIG_PDX_FREE: AtomicUsize = AtomicUsize::new(0);
static SLAB_ARENA_BASE: AtomicUsize = AtomicUsize::new(0);
static SLAB_BUMP_OFF: AtomicUsize = AtomicUsize::new(0);
static SLAB_GLOBAL_FREE: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
static SLAB_ALLOC_HITS: AtomicU64 = AtomicU64::new(0);
static SLAB_FREE_HITS: AtomicU64 = AtomicU64::new(0);
static SLAB_FALLBACKS: AtomicU64 = AtomicU64::new(0);

// v1.0 Module 12: Civil War Freeze Fix (CCivilWarSetup::Execute + CInGameIdler map rebuild coalescer)
static CIVIL_WAR_FIX_ENABLED: AtomicBool = AtomicBool::new(false);
static ORIG_CW_SETUP_EXEC: AtomicUsize = AtomicUsize::new(0);
static ORIG_IDLER_MAP_REBUILD: AtomicUsize = AtomicUsize::new(0);
static IN_CIVIL_WAR_DEPTH: AtomicU32 = AtomicU32::new(0);
static DEFERRED_CW_IDLER: AtomicUsize = AtomicUsize::new(0);
static CW_REBUILDS_COALESCED: AtomicU64 = AtomicU64::new(0);

// v1.0 -> v1.3 Module 13: Smart AI Supply, Railway & Native Wartime `supply_node` Auto-Builder
static AI_SMART_SUPPLY_ENABLED: AtomicBool = AtomicBool::new(false);
static AI_SMART_SUPPLY_APPLIED: AtomicBool = AtomicBool::new(false);
static ORIG_FIX_SUPPLY_BOTTLENECKS: AtomicUsize = AtomicUsize::new(0);
static SUPPLY_NODE_BLDG_PTR: AtomicUsize = AtomicUsize::new(0);
static NAVAL_BASE_BLDG_PTR: AtomicUsize = AtomicUsize::new(0);
static BLDG_DB_RESOLVED: AtomicBool = AtomicBool::new(false);
static SUPPLY_HUB_LAST_HR: [AtomicU32; 512] = [const { AtomicU32::new(0) }; 512];
static AI_SUPPLY_HUBS_QUEUED: AtomicU64 = AtomicU64::new(0);

// v1.4 -> v1.5 Module 14: Native Empty-Tile Capture v2 (CMoveCommand + CSession::Post, Hub/Port/VP targeting)
static AI_CAPTURE_EMPTY_ENABLED: AtomicBool = AtomicBool::new(false);
static AI_EMPTY_TILES_CAPTURED: AtomicU64 = AtomicU64::new(0);
static AI_EMPTY_VIP_CAPTURES: AtomicU64 = AtomicU64::new(0);

// v1.4 Module 17: Smart Naval Invasions & Strike Force Concentration
static AI_SMART_NAVAL_ENABLED: AtomicBool = AtomicBool::new(false);
static AI_SMART_NAVAL_APPLIED: AtomicBool = AtomicBool::new(false);

// v1.5 Module 20: Smart Air Concentration & Modern Air Upgrades
static AI_SMART_AIR_ENABLED: AtomicBool = AtomicBool::new(false);
static AI_SMART_AIR_APPLIED: AtomicBool = AtomicBool::new(false);

// v1.5 Module 21: Smart Economy, Logistics Buffers, Fuel Discipline & Anti-Ally-Flooding
static AI_SMART_ECONOMY_ENABLED: AtomicBool = AtomicBool::new(false);
static AI_SMART_ECONOMY_APPLIED: AtomicBool = AtomicBool::new(false);

// v1.6 Module 22: Industrial-Scaled AI Division Cap (CalcWantedUnits hook + 7 NDefines::NAI)
static AI_DIVISION_CAP_ENABLED: AtomicBool = AtomicBool::new(false);
static AI_DIVISION_CAP_APPLIED: AtomicBool = AtomicBool::new(false);
static ORIG_CALC_WANTED_UNITS: AtomicUsize = AtomicUsize::new(0);
static AI_DIV_CAP_CLAMPS: AtomicU64 = AtomicU64::new(0);

// v1.6 Module 23: Anti-Waterworld, Convoy Defense & Garrison/Expeditionary Hygiene (17 NDefines::NAI)
static AI_ANTI_WATERWORLD_ENABLED: AtomicBool = AtomicBool::new(false);
static AI_ANTI_WATERWORLD_APPLIED: AtomicBool = AtomicBool::new(false);

// v1.7 Module 24: Year-, Tech- & Industry-Scaled AI Division Templates (PickTargetEntry hook)
const STPL_COUNT: usize = 19;
const STPL_INF_MINOR: usize = 0;
const STPL_INF_36: usize = 1;
const STPL_INF_39: usize = 2;
const STPL_INF_41: usize = 3;
const STPL_INF_43: usize = 4;
const STPL_ARM_LIGHT: usize = 5;
const STPL_ARM_MED39: usize = 6;
const STPL_ARM_MED41: usize = 7;
const STPL_ARM_MECH42: usize = 8;
const STPL_ARM_MOD45: usize = 9;
const STPL_MOT_BASIC: usize = 10;
const STPL_MOT_39: usize = 11;
const STPL_MECH_BASIC: usize = 12;
const STPL_MECH_42: usize = 13;
const STPL_MTN_18: usize = 14;
const STPL_MTN_25: usize = 15;
const STPL_MAR_18: usize = 16;
const STPL_MAR_30: usize = 17;
const STPL_GAR_12: usize = 18;

static AI_SMART_TEMPLATES_ENABLED: AtomicBool = AtomicBool::new(false);
static AI_SMART_TEMPLATES_APPLIED: AtomicBool = AtomicBool::new(false);
static SMART_TEMPLATES_READY: AtomicBool = AtomicBool::new(false);
static ORIG_PICK_TARGET_ENTRY: AtomicUsize = AtomicUsize::new(0);
static AI_SMART_TEMPLATES_SERVED: AtomicU64 = AtomicU64::new(0);
static STPL_PTRS: [AtomicUsize; STPL_COUNT] = [const { AtomicUsize::new(0) }; STPL_COUNT];
static mut STPL_PAIRS: [[[[i32; 2]; 8]; 3]; STPL_COUNT] = [[[[0; 2]; 8]; 3]; STPL_COUNT];

static TOK_STPL_ROLE_INF: AtomicI32 = AtomicI32::new(-1);
static TOK_STPL_ROLE_ARM: AtomicI32 = AtomicI32::new(-1);
static TOK_STPL_ROLE_MOT: AtomicI32 = AtomicI32::new(-1);
static TOK_STPL_ROLE_MOBILE: AtomicI32 = AtomicI32::new(-1);
static TOK_STPL_ROLE_MECH: AtomicI32 = AtomicI32::new(-1);
static TOK_STPL_ROLE_MECH_ASSAULT: AtomicI32 = AtomicI32::new(-1);
static TOK_STPL_ROLE_MTN: AtomicI32 = AtomicI32::new(-1);
static TOK_STPL_ROLE_MAR: AtomicI32 = AtomicI32::new(-1);
static TOK_STPL_ROLE_GAR: AtomicI32 = AtomicI32::new(-1);

static TOK_SUB_INF: AtomicI32 = AtomicI32::new(-1);
static TOK_SUB_LIGHT_ARM: AtomicI32 = AtomicI32::new(-1);
static TOK_SUB_MED_ARM: AtomicI32 = AtomicI32::new(-1);
static TOK_SUB_HEAVY_ARM: AtomicI32 = AtomicI32::new(-1);
static TOK_SUB_MOD_ARM: AtomicI32 = AtomicI32::new(-1);
static TOK_SUB_MOT: AtomicI32 = AtomicI32::new(-1);
static TOK_SUB_MECH: AtomicI32 = AtomicI32::new(-1);
static TOK_SUB_MTN: AtomicI32 = AtomicI32::new(-1);
static TOK_SUB_MAR: AtomicI32 = AtomicI32::new(-1);

static SUB_PTR_ART_BRIG: AtomicUsize = AtomicUsize::new(0);
static SUB_PTR_AT_BRIG: AtomicUsize = AtomicUsize::new(0);
static SUB_PTR_LIGHT_ARM: AtomicUsize = AtomicUsize::new(0);
static SUB_PTR_MED_ARM: AtomicUsize = AtomicUsize::new(0);
static SUB_PTR_MOD_ARM: AtomicUsize = AtomicUsize::new(0);
static SUB_PTR_MOT: AtomicUsize = AtomicUsize::new(0);
static SUB_PTR_MECH: AtomicUsize = AtomicUsize::new(0);
static SUB_PTR_MOT_ART: AtomicUsize = AtomicUsize::new(0);
static SUB_PTR_MTN: AtomicUsize = AtomicUsize::new(0);
static SUB_PTR_MAR: AtomicUsize = AtomicUsize::new(0);

// v1.5: Dynamic ELF PT_LOAD bounds & Patch-Resilient Runtime NDefines::NAI Auto-Resolver
static MOD_TEXT_START: AtomicUsize = AtomicUsize::new(0);
static MOD_TEXT_END: AtomicUsize = AtomicUsize::new(0);
static MOD_RO_START: AtomicUsize = AtomicUsize::new(0);
static MOD_RO_END: AtomicUsize = AtomicUsize::new(0);
static MOD_DATA_START: AtomicUsize = AtomicUsize::new(0);
static MOD_DATA_END: AtomicUsize = AtomicUsize::new(0);

const NDEF_TABLE_CAP: usize = 8192;
struct NDefEntry {
    hash: AtomicU64,
    glob: AtomicUsize,
    helper: AtomicUsize,
    is_nai: AtomicU8,
}
impl NDefEntry {
    const fn new() -> Self {
        Self {
            hash: AtomicU64::new(0),
            glob: AtomicUsize::new(0),
            helper: AtomicUsize::new(0),
            is_nai: AtomicU8::new(0),
        }
    }
}
static NDEF_TABLE: [NDefEntry; NDEF_TABLE_CAP] = [const { NDefEntry::new() }; NDEF_TABLE_CAP];
static NDEF_SCAN_DONE: AtomicBool = AtomicBool::new(false);
static NDEF_FN_FP64: AtomicUsize = AtomicUsize::new(0);
static NDEF_FN_I32: AtomicUsize = AtomicUsize::new(0);
static NDEF_FN_F32: AtomicUsize = AtomicUsize::new(0);
static NDEF_AUTO_RESOLVED: AtomicU64 = AtomicU64::new(0);
static NDEF_FALLBACK_USED: AtomicU64 = AtomicU64::new(0);
static NDEF_SCANNED_TOTAL: AtomicU64 = AtomicU64::new(0);

// v1.5: Unified Live Telemetry Log (`hoi4_accel.log` next to .so or $HOI4_ACCEL_LOG) + 30-day heartbeat
static LOG_FILE_PATH: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
static LOG_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
static SESSION_START_NS: AtomicU64 = AtomicU64::new(0);
static LAST_HB_GAME_HRS: AtomicU32 = AtomicU32::new(0);
static LAST_HB_WALL_NS: AtomicU64 = AtomicU64::new(0);
static LAST_HB_FRAMES: AtomicU64 = AtomicU64::new(0);
static LAST_HB_DAYS_TOTAL: AtomicU64 = AtomicU64::new(0);

fn log_line(msg: &str) {
    eprintln!("{}", msg);
    if let Some(path) = LOG_FILE_PATH.get() {
        let _guard = LOG_LOCK.lock().ok();
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = f.write_all(msg.as_bytes());
            let _ = f.write_all(b"\n");
        }
    }
}

fn log_block(block: &str) {
    eprint!("{}", block);
    if let Some(path) = LOG_FILE_PATH.get() {
        let _guard = LOG_LOCK.lock().ok();
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = f.write_all(block.as_bytes());
        }
    }
}

#[inline(always)]
fn fnv1a_bytes(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    if h == 0 { 1 } else { h }
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum NDefKind {
    Fp64,
    I32,
    F32,
}

unsafe fn init_ndef_resolver_once() {
    if NDEF_SCAN_DONE
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    let t_start = MOD_TEXT_START.load(Ordering::Acquire);
    let t_end = MOD_TEXT_END.load(Ordering::Acquire);
    let ro_start = MOD_RO_START.load(Ordering::Acquire);
    let ro_end = MOD_RO_END.load(Ordering::Acquire);
    let d_start = MOD_DATA_START.load(Ordering::Acquire);
    let d_end = MOD_DATA_END.load(Ordering::Acquire);
    if t_start == 0 || t_end <= t_start + 32 || ro_start == 0 || d_start == 0 {
        return;
    }

    let h_anchor_fp64 = fnv1a_bytes(b"REDEPLOY_DISTANCE_VS_ORDER_SIZE");
    let h_anchor_i32 = fnv1a_bytes(b"INVASION_COASTAL_PROVS_PER_ORDER");
    let h_anchor_f32 = fnv1a_bytes(b"MAX_PATROL_TO_STRIKE_FORCE_RATIO");

    let text = unsafe { std::slice::from_raw_parts(t_start as *const u8, t_end - t_start) };
    let limit = text.len().saturating_sub(24);
    let mut found = 0u64;
    let mut i = 0usize;
    while i < limit {
        // Match Linux hoi4 define loader:
        //   48 8d 35 <d1:i32>       lea str(%rip), %rsi
        //   48 8d 15 <d2:i32>       lea glob(%rip), %rdx
        //   48 8d 7d e0             lea -0x20(%rbp), %rdi
        //   e8 <d3:i32>             call NDefineReadHelper
        if text[i] == 0x48
            && text[i + 1] == 0x8d
            && text[i + 2] == 0x35
            && text[i + 7] == 0x48
            && text[i + 8] == 0x8d
            && text[i + 9] == 0x15
            && text[i + 14] == 0x48
            && text[i + 15] == 0x8d
            && text[i + 16] == 0x7d
            && text[i + 17] == 0xe0
            && text[i + 18] == 0xe8
        {
            let va = t_start + i;
            let d1 = i32::from_le_bytes([text[i + 3], text[i + 4], text[i + 5], text[i + 6]]) as isize;
            let d2 = i32::from_le_bytes([text[i + 10], text[i + 11], text[i + 12], text[i + 13]]) as isize;
            let d3 = i32::from_le_bytes([text[i + 19], text[i + 20], text[i + 21], text[i + 22]]) as isize;
            let str_addr = (va as isize).wrapping_add(7).wrapping_add(d1) as usize;
            let glob_addr = (va as isize).wrapping_add(14).wrapping_add(d2) as usize;
            let fn_addr = (va as isize).wrapping_add(23).wrapping_add(d3) as usize;

            if str_addr >= ro_start
                && str_addr + 80 <= ro_end
                && glob_addr >= d_start
                && glob_addr + 8 <= d_end
                && fn_addr >= t_start
                && fn_addr < t_end
            {
                let s_ptr = str_addr as *const u8;
                let mut slen = 0usize;
                let mut valid = true;
                while slen < 78 {
                    let b = unsafe { *s_ptr.add(slen) };
                    if b == 0 {
                        break;
                    }
                    if !(b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_') {
                        valid = false;
                        break;
                    }
                    slen += 1;
                }
                if valid && slen >= 5 && slen < 78 {
                    let name_bytes = unsafe { std::slice::from_raw_parts(s_ptr, slen) };
                    let h = fnv1a_bytes(name_bytes);
                    let is_nai = if str_addr >= ro_start + 5 {
                        let pfx = unsafe { std::slice::from_raw_parts((str_addr - 5) as *const u8, 5) };
                        u8::from(pfx == b"NAI::")
                    } else {
                        0
                    };

                    if h == h_anchor_fp64 {
                        NDEF_FN_FP64.store(fn_addr, Ordering::Release);
                    } else if h == h_anchor_i32 {
                        NDEF_FN_I32.store(fn_addr, Ordering::Release);
                    } else if h == h_anchor_f32 {
                        NDEF_FN_F32.store(fn_addr, Ordering::Release);
                    }

                    let mut idx = (h as usize) & (NDEF_TABLE_CAP - 1);
                    for _ in 0..32 {
                        let slot = &NDEF_TABLE[idx];
                        let cur = slot.hash.load(Ordering::Relaxed);
                        if cur == 0 {
                            slot.glob.store(glob_addr, Ordering::Relaxed);
                            slot.helper.store(fn_addr, Ordering::Relaxed);
                            slot.is_nai.store(is_nai, Ordering::Relaxed);
                            slot.hash.store(h, Ordering::Release);
                            found += 1;
                            break;
                        } else if cur == h {
                            // Prefer NAI:: namespace entry if a name ever appears in multiple namespaces
                            if is_nai != 0 && slot.is_nai.load(Ordering::Relaxed) == 0 {
                                slot.glob.store(glob_addr, Ordering::Relaxed);
                                slot.helper.store(fn_addr, Ordering::Relaxed);
                                slot.is_nai.store(1, Ordering::Relaxed);
                            }
                            break;
                        }
                        idx = (idx + 1) & (NDEF_TABLE_CAP - 1);
                    }
                }
            }
            i += 23;
            continue;
        }
        i += 1;
    }
    NDEF_SCANNED_TOTAL.store(found, Ordering::Release);
    log_line(&format!(
        "[hoi4-rust-accel] NDefines Auto-Resolver: scanned {} defines (fp64_fn={:#x}, i32_fn={:#x}, f32_fn={:#x})",
        found,
        NDEF_FN_FP64.load(Ordering::Relaxed),
        NDEF_FN_I32.load(Ordering::Relaxed),
        NDEF_FN_F32.load(Ordering::Relaxed),
    ));
}

unsafe fn resolve_ndef_addr(pie: usize, name: &str, kind: NDefKind, fallback_off: usize) -> usize {
    unsafe { init_ndef_resolver_once() };
    let expected_fn = match kind {
        NDefKind::Fp64 => NDEF_FN_FP64.load(Ordering::Acquire),
        NDefKind::I32 => NDEF_FN_I32.load(Ordering::Acquire),
        NDefKind::F32 => NDEF_FN_F32.load(Ordering::Acquire),
    };
    if expected_fn != 0 {
        let h = fnv1a_bytes(name.as_bytes());
        let mut idx = (h as usize) & (NDEF_TABLE_CAP - 1);
        for _ in 0..32 {
            let slot = &NDEF_TABLE[idx];
            let cur = slot.hash.load(Ordering::Acquire);
            if cur == 0 {
                break;
            }
            if cur == h {
                if slot.helper.load(Ordering::Relaxed) == expected_fn {
                    NDEF_AUTO_RESOLVED.fetch_add(1, Ordering::Relaxed);
                    return slot.glob.load(Ordering::Relaxed);
                }
                return 0; // Type changed in a newer patch — refuse unsafe write!
            }
            idx = (idx + 1) & (NDEF_TABLE_CAP - 1);
        }
    }
    let fb = pie + fallback_off;
    let d_start = MOD_DATA_START.load(Ordering::Acquire);
    let d_end = MOD_DATA_END.load(Ordering::Acquire);
    if d_start != 0 && (fb < d_start || fb + 8 > d_end) {
        return 0;
    }
    NDEF_FALLBACK_USED.fetch_add(1, Ordering::Relaxed);
    fb
}

#[inline(always)]
unsafe fn ndef_raise_fp64(pie: usize, name: &str, off: usize, target: i64, require_pos: bool) -> usize {
    let addr = unsafe { resolve_ndef_addr(pie, name, NDefKind::Fp64, off) };
    if addr == 0 {
        return 0;
    }
    let p = addr as *mut i64;
    let cur = unsafe { *p };
    if (!require_pos || cur > 0) && cur < target {
        unsafe { *p = target };
        1
    } else {
        0
    }
}

#[inline(always)]
unsafe fn ndef_lower_fp64(pie: usize, name: &str, off: usize, target: i64) -> usize {
    let addr = unsafe { resolve_ndef_addr(pie, name, NDefKind::Fp64, off) };
    if addr == 0 {
        return 0;
    }
    let p = addr as *mut i64;
    if unsafe { *p } > target {
        unsafe { *p = target };
        1
    } else {
        0
    }
}

#[inline(always)]
unsafe fn ndef_raise_i32(pie: usize, name: &str, off: usize, target: i32, require_pos: bool) -> usize {
    let addr = unsafe { resolve_ndef_addr(pie, name, NDefKind::I32, off) };
    if addr == 0 {
        return 0;
    }
    let p = addr as *mut i32;
    let cur = unsafe { *p };
    if (!require_pos || cur > 0) && cur < target {
        unsafe { *p = target };
        1
    } else {
        0
    }
}

#[inline(always)]
unsafe fn ndef_lower_i32(pie: usize, name: &str, off: usize, target: i32) -> usize {
    let addr = unsafe { resolve_ndef_addr(pie, name, NDefKind::I32, off) };
    if addr == 0 {
        return 0;
    }
    let p = addr as *mut i32;
    if unsafe { *p } > target {
        unsafe { *p = target };
        1
    } else {
        0
    }
}

unsafe fn maybe_log_live_heartbeat(gs: *const u8, now: u64) {
    let raw_date = unsafe { *(gs.add(OFF_GS_CDATE_HOURS) as *const i32) };
    let cur_hrs = raw_date.wrapping_sub(0x029c55c0) as u32;
    if cur_hrs < 10_000_000 {
        return; // before valid campaign date (~1936+)
    }
    let prev_hrs = LAST_HB_GAME_HRS.load(Ordering::Relaxed);
    if prev_hrs == 0 || cur_hrs < prev_hrs || cur_hrs.saturating_sub(prev_hrs) > 8760 {
        LAST_HB_GAME_HRS.store(cur_hrs, Ordering::Relaxed);
        LAST_HB_WALL_NS.store(now, Ordering::Relaxed);
        LAST_HB_FRAMES.store(FRAMES_RENDERED.load(Ordering::Relaxed), Ordering::Relaxed);
        return;
    }
    let delta_hrs = cur_hrs - prev_hrs;
    if delta_hrs < 720 {
        return;
    }
    if LAST_HB_GAME_HRS
        .compare_exchange(prev_hrs, cur_hrs, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    let prev_ns = LAST_HB_WALL_NS.swap(now, Ordering::Relaxed);
    let cur_frames = FRAMES_RENDERED.load(Ordering::Relaxed);
    let prev_frames = LAST_HB_FRAMES.swap(cur_frames, Ordering::Relaxed);
    let dt_s = (now.saturating_sub(prev_ns).max(1)) as f64 / 1e9;
    let days = delta_hrs as f64 / 24.0;
    LAST_HB_DAYS_TOTAL.fetch_add((delta_hrs / 24) as u64, Ordering::Relaxed);
    let ms_day = (dt_s * 1000.0) / days;
    let fps = cur_frames.saturating_sub(prev_frames) as f64 / dt_s;
    let year = cur_hrs / 8760;
    let doy = (cur_hrs % 8760) / 24 + 1;
    let skip = MINOR_AI_SKIPPED.load(Ordering::Relaxed);
    let exec = MINOR_AI_EXECUTED.load(Ordering::Relaxed);
    let skip_pct = if skip + exec > 0 {
        (skip as f64 * 100.0) / (skip + exec) as f64
    } else {
        0.0
    };
    log_line(&format!(
        "[hoi4-rust-accel] Live 30d (Y{} D{:03}): {:.1} ms/day ({:.1} FPS) | empty_cap={} (vip={}) | supply_hubs={} | airbase={} | armor={} | div_cap={} | tpl={} | peace={} | minor_skip={:.0}%",
        year,
        doy,
        ms_day,
        fps,
        AI_EMPTY_TILES_CAPTURED.load(Ordering::Relaxed),
        AI_EMPTY_VIP_CAPTURES.load(Ordering::Relaxed),
        AI_SUPPLY_HUBS_QUEUED.load(Ordering::Relaxed),
        AIRBASE_PRIO_BOOSTS.load(Ordering::Relaxed),
        AI_ARMOR_STRATEGY_BOOSTS.load(Ordering::Relaxed),
        AI_DIV_CAP_CLAMPS.load(Ordering::Relaxed),
        AI_SMART_TEMPLATES_SERVED.load(Ordering::Relaxed),
        PEACE_BORDERGORE_ADJUSTS.load(Ordering::Relaxed),
        skip_pct,
    ));
}

// v1.1 Module 14: Smart Airbase Expansion (CAIConstruction::GetBuildingQueuePrio + Air Coverage NDefines)
static AI_SMART_AIRBASE_ENABLED: AtomicBool = AtomicBool::new(false);
static AI_SMART_AIRBASE_DEFINES_APPLIED: AtomicBool = AtomicBool::new(false);
static ORIG_GET_BLDG_QUEUE_PRIO: AtomicUsize = AtomicUsize::new(0);
static AIRBASE_PRIO_BOOSTS: AtomicU64 = AtomicU64::new(0);

// v1.1 -> v1.3 Module 15: Tactical Prudence, Equipment Conservation, AIFC Spearheads & Empty-Tile Total Fix
static AI_TACTICAL_PRUDENCE_ENABLED: AtomicBool = AtomicBool::new(false);
static AI_TACTICAL_PRUDENCE_APPLIED: AtomicBool = AtomicBool::new(false);
static EMPTY_TILE_FIX_APPLIED: AtomicBool = AtomicBool::new(false);

// v1.3 Module 16: Smart Armored & Mechanized AI (CAIStrategyStore::GetStrategyValue + Tank NDefines)
static AI_SMART_ARMOR_ENABLED: AtomicBool = AtomicBool::new(false);
static AI_SMART_ARMOR_DEFINES_APPLIED: AtomicBool = AtomicBool::new(false);
static ORIG_GET_STRATEGY_VALUE: AtomicUsize = AtomicUsize::new(0);
static TOK_ARMOR: AtomicI32 = AtomicI32::new(-1);
static TOK_MECHANIZED: AtomicI32 = AtomicI32::new(-1);
static TOK_INFANTRY: AtomicI32 = AtomicI32::new(-1);
static AI_ARMOR_STRATEGY_BOOSTS: AtomicU64 = AtomicU64::new(0);

// v1.2 Module 17: Smart Peace Conference Anti-Bordergore (CPeaceWinnerAi::CalcStateActionScore)
static AI_SMART_PEACE_ENABLED: AtomicBool = AtomicBool::new(false);
static AI_SMART_PEACE_DEFINES_APPLIED: AtomicBool = AtomicBool::new(false);
static ORIG_PEACE_CALC_STATE_SCORE: AtomicUsize = AtomicUsize::new(0);
static PEACE_BORDERGORE_ADJUSTS: AtomicU64 = AtomicU64::new(0);

// v1.0 Module 14: Dormant Peaceful Minor AI Hourly Throttling
static AI_THROTTLE_MINORS_ENABLED: AtomicBool = AtomicBool::new(false);
static ORIG_COUNTRY_AI_PASS1: AtomicUsize = AtomicUsize::new(0);
static ORIG_COUNTRY_AI_PASS2: AtomicUsize = AtomicUsize::new(0);
static MINOR_SKIP_BITMAP: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];
static MINOR_AI_SKIPPED: AtomicU64 = AtomicU64::new(0);
static MINOR_AI_EXECUTED: AtomicU64 = AtomicU64::new(0);

#[inline(always)]
fn hash_usize(p: usize) -> usize {
    let mut x = p.wrapping_mul(0x9e3779b97f4a7c15usize);
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58476d1ce4e5b9usize);
    x ^ (x >> 27)
}

// ============================================================================
// Breakthrough 1: Render-Aware Multi-Tick Speed-5 Bursting (UpdateSession hook)
// ============================================================================
// Called once per rendered frame from CInGameIdler::Idle (0x2199fee).
// Tracks actual render duration (time spent outside UpdateSession) and EMA tick duration
// so Speed-5 bursting stays strictly within the requested FPS budget (e.g. >= 24-30 FPS
// in `smooth` mode, or maximum throughput in `balanced` / `turbo`).
unsafe extern "C" fn hook_session_update(app: *mut u8) {
    let orig_ptr = ORIG_SESSION_UPDATE.load(Ordering::Relaxed);
    let orig: SessionUpdateFn = unsafe { std::mem::transmute(orig_ptr) };

    let frame_start = now_ns();
    let pie_for_state = PIE_BASE.load(Ordering::Relaxed);
    let mut is_unpaused_sim = false;
    if pie_for_state != 0 {
        let gs = unsafe { *((pie_for_state + OFF_GAMESTATE_PTR) as *const *mut u8) };
        if !gs.is_null() {
            is_unpaused_sim = unsafe { *gs.add(OFF_GS_PAUSED) } == 0;
            if AI_SMART_SUPPLY_ENABLED.load(Ordering::Relaxed)
                && !AI_SMART_SUPPLY_APPLIED.load(Ordering::Relaxed)
            {
                unsafe { apply_ai_smart_supply_once(pie_for_state) };
            }
            if AI_SMART_AIRBASE_ENABLED.load(Ordering::Relaxed)
                && !AI_SMART_AIRBASE_DEFINES_APPLIED.load(Ordering::Relaxed)
            {
                unsafe { apply_ai_smart_airbase_once(pie_for_state) };
            }
            if AI_TACTICAL_PRUDENCE_ENABLED.load(Ordering::Relaxed)
                && !AI_TACTICAL_PRUDENCE_APPLIED.load(Ordering::Relaxed)
            {
                unsafe { apply_ai_tactical_prudence_once(pie_for_state) };
            }
            if AI_SMART_ARMOR_ENABLED.load(Ordering::Relaxed)
                && !AI_SMART_ARMOR_DEFINES_APPLIED.load(Ordering::Relaxed)
            {
                unsafe { apply_ai_smart_armor_once(pie_for_state) };
            }
            if AI_SMART_NAVAL_ENABLED.load(Ordering::Relaxed)
                && !AI_SMART_NAVAL_APPLIED.load(Ordering::Relaxed)
            {
                unsafe { apply_ai_smart_naval_once(pie_for_state) };
            }
            if AI_SMART_AIR_ENABLED.load(Ordering::Relaxed)
                && !AI_SMART_AIR_APPLIED.load(Ordering::Relaxed)
            {
                unsafe { apply_ai_smart_air_once(pie_for_state) };
            }
            if AI_SMART_ECONOMY_ENABLED.load(Ordering::Relaxed)
                && !AI_SMART_ECONOMY_APPLIED.load(Ordering::Relaxed)
            {
                unsafe { apply_ai_smart_economy_once(pie_for_state) };
            }
            if AI_DIVISION_CAP_ENABLED.load(Ordering::Relaxed)
                && !AI_DIVISION_CAP_APPLIED.load(Ordering::Relaxed)
            {
                unsafe { apply_ai_division_cap_once(pie_for_state) };
            }
            if AI_ANTI_WATERWORLD_ENABLED.load(Ordering::Relaxed)
                && !AI_ANTI_WATERWORLD_APPLIED.load(Ordering::Relaxed)
            {
                unsafe { apply_ai_anti_waterworld_once(pie_for_state) };
            }
            if AI_SMART_TEMPLATES_ENABLED.load(Ordering::Relaxed)
                && !AI_SMART_TEMPLATES_APPLIED.load(Ordering::Relaxed)
            {
                unsafe { apply_ai_smart_templates_once(pie_for_state) };
            }
            if AI_SMART_PEACE_ENABLED.load(Ordering::Relaxed)
                && !AI_SMART_PEACE_DEFINES_APPLIED.load(Ordering::Relaxed)
            {
                unsafe { apply_ai_smart_peace_once(pie_for_state) };
            }
            unsafe { maybe_log_live_heartbeat(gs, frame_start) };
        }
    }
    // Measure real frame-to-frame interval and real render duration (outside UpdateSession)
    let prev_start = LAST_FRAME_START_NS.swap(frame_start, Ordering::Relaxed);
    if prev_start > 0 && frame_start > prev_start {
        let fdt = frame_start - prev_start;
        if is_unpaused_sim && fdt < 2_000_000_000 {
            ACTIVE_SIM_FRAMES.fetch_add(1, Ordering::Relaxed);
            ACTIVE_SIM_NS.fetch_add(fdt, Ordering::Relaxed);
        }
        if fdt < 2_000_000_000 {
            let mut cur_w = WORST_FRAME_NS.load(Ordering::Relaxed);
            while fdt > cur_w {
                match WORST_FRAME_NS.compare_exchange_weak(
                    cur_w,
                    fdt,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                ) {
                    Ok(_) => break,
                    Err(v) => cur_w = v,
                }
            }
        }
    }
    let prev_end = PREV_SESSION_END_NS.load(Ordering::Relaxed);
    if prev_end > 0 && frame_start > prev_end {
        let rdt = (frame_start - prev_end).min(100_000_000);
        let old_r = EMA_RENDER_NS.load(Ordering::Relaxed);
        let new_r = (old_r * 3 + rdt) / 4;
        EMA_RENDER_NS.store(new_r, Ordering::Relaxed);
    }

    let budget_ns = TARGET_FRAME_NS.load(Ordering::Relaxed);
    if budget_ns == 0 || IN_BURST.swap(true, Ordering::AcqRel) {
        unsafe { orig(app) };
        FRAMES_RENDERED.fetch_add(1, Ordering::Relaxed);
        PREV_SESSION_END_NS.store(now_ns(), Ordering::Relaxed);
        return;
    }

    let h0 = TOTAL_HOURS.load(Ordering::Relaxed);
    let t0 = now_ns();
    unsafe { orig(app) };
    let t1 = now_ns();
    let mut h_prev = TOTAL_HOURS.load(Ordering::Relaxed);

    if h_prev > h0 {
        let tick_dt = t1.saturating_sub(t0).min(500_000_000);
        let old_t = EMA_TICK_NS.load(Ordering::Relaxed);
        let mut avg_tick = (old_t * 3 + tick_dt) / 4;
        EMA_TICK_NS.store(avg_tick, Ordering::Relaxed);

        // Reserve actual measured render time so total frame time (sim + render) honors target FPS!
        let render_est = EMA_RENDER_NS.load(Ordering::Relaxed);
        let sim_budget_ns = budget_ns.saturating_sub(render_est);

        let pie = PIE_BASE.load(Ordering::Relaxed);
        let tick_clock: TickClockFn =
            unsafe { std::mem::transmute(pie + OFF_GAMESTATE_TICK_CLOCK) };
        let max_burst = MAX_BURST_TICKS.load(Ordering::Relaxed);
        let mut extra = 0u64;

        while extra < max_burst {
            let elapsed = now_ns().saturating_sub(frame_start);
            // Predict whether another tick will keep us inside the target frame budget
            let predicted_end = if budget_ns <= 55_000_000 {
                // Smooth FPS mode (>= 18 FPS): be strict so we don't overshoot below target FPS
                elapsed.saturating_add((avg_tick * 3) / 4)
            } else {
                // Throughput mode (balanced / turbo): fill the budget aggressively
                elapsed
            };
            if predicted_end >= sim_budget_ns {
                break;
            }
            let gs = unsafe { *((pie + OFF_GAMESTATE_PTR) as *const *mut u8) };
            if gs.is_null() {
                break;
            }
            let speed = unsafe { *(gs.add(OFF_GS_GAME_SPEED) as *const i32) };
            let paused = unsafe { *gs.add(OFF_GS_PAUSED) };
            let num_players = unsafe { *(gs.add(OFF_GS_NUM_PLAYERS) as *const i32) };
            // Strictly Speed 5 (index 4), unpaused (0), and singleplayer (num_players <= 1)!
            if speed != 4 || paused != 0 || num_players > 1 {
                break;
            }
            let bt0 = now_ns();
            unsafe { tick_clock(gs, 0.0f32) };
            unsafe { orig(app) };
            let bt1 = now_ns();
            let h_now = TOTAL_HOURS.load(Ordering::Relaxed);
            if h_now <= h_prev {
                break;
            }
            avg_tick = (avg_tick * 3 + bt1.saturating_sub(bt0).min(500_000_000)) / 4;
            EMA_TICK_NS.store(avg_tick, Ordering::Relaxed);
            h_prev = h_now;
            extra += 1;
        }
        if extra > 0 {
            BURST_EXTRA_TICKS.fetch_add(extra, Ordering::Relaxed);
        }
    }

    FRAMES_RENDERED.fetch_add(1, Ordering::Relaxed);
    PREV_SESSION_END_NS.store(now_ns(), Ordering::Relaxed);
    IN_BURST.store(false, Ordering::Release);
}

// ============================================================================
// Breakthrough 4: Anti-Freeze Mid-Tick Frame Pacer (ShouldRenderMidTick @ 0x20b07a0)
// ============================================================================
// Paradox calls this at 63 checkpoints inside gamestate.hourly and gamestate.daily.
// Stock formula hardcodes 20 FPS on Speed 5 and multiplies frame interval by 1.5x-4.0x
// whenever render > 12-25ms, causing 5-13 FPS stutters in late game / heavy mods.
// Our Rust replacement removes the harsh degradation penalty and holds steady smooth_fps
// (and 60 FPS while panning the camera or on Speed 1-2).
unsafe extern "C" fn hook_should_render_mid_tick(idler: *const u8, game_speed: c_int) -> u8 {
    if IN_CIVIL_WAR_DEPTH.load(Ordering::Relaxed) > 0 {
        return 0;
    }
    let tsc = rdtsc();
    let tsc_per_ms = TSC_PER_MS.load(Ordering::Relaxed);
    if tsc_per_ms > 0 {
        let next_tsc = LAST_MID_CHECK_TSC.load(Ordering::Relaxed);
        if tsc < next_tsc {
            MID_TICK_FAST_SKIP.fetch_add(1, Ordering::Relaxed);
            return 0;
        }
        // Default cooldown: 2 ms between full checks (8x finer than 60 FPS, 16x finer than 30 FPS)
        LAST_MID_CHECK_TSC.store(tsc.wrapping_add(tsc_per_ms * 2), Ordering::Relaxed);
    } else {
        // One-time lazy calibration of invariant TSC frequency over >= 10 ms (zero startup delay)
        let cal_ns = TSC_CAL_NS.load(Ordering::Relaxed);
        let now = now_ns();
        if cal_ns == 0 {
            TSC_CAL_TSC.store(tsc, Ordering::Relaxed);
            TSC_CAL_NS.store(now, Ordering::Relaxed);
        } else {
            let dt_ns = now.saturating_sub(cal_ns);
            if dt_ns >= 10_000_000 {
                let dt_tsc = tsc.saturating_sub(TSC_CAL_TSC.load(Ordering::Relaxed));
                let per_ms = ((dt_tsc as u128 * 1_000_000) / dt_ns as u128) as u64;
                if per_ms >= 500_000 && per_ms <= 20_000_000 {
                    TSC_PER_MS.store(per_ms, Ordering::Relaxed);
                    LAST_MID_CHECK_TSC.store(tsc.wrapping_add(per_ms * 2), Ordering::Relaxed);
                }
            }
        }
    }

    MID_TICK_CHECKS.fetch_add(1, Ordering::Relaxed);
    if idler.is_null() {
        return 0;
    }
    let vtable = unsafe { *(idler as *const *const usize) };
    let is_async_ready: IdlerBoolMethodFn = unsafe { std::mem::transmute(*vtable.add(0x3c0 / 8)) };
    if unsafe { is_async_ready(idler) } == 0 {
        return 0;
    }

    let is_cam_moving: IdlerBoolMethodFn = unsafe { std::mem::transmute(*vtable.add(0x310 / 8)) };
    let cam_moving = unsafe { is_cam_moving(idler) } != 0;

    let smooth = SMOOTH_FPS.load(Ordering::Relaxed).max(1) as f64;
    let target_dt = if cam_moving || game_speed <= 1 {
        1.0 / 60.0
    } else {
        1.0 / smooth
    };

    // Gentle self-protection only if GPU render itself is very slow (never 2x-4x Paradox cliff!)
    let last_render_dur = unsafe { *(idler.add(0x1c) as *const f32) } as f64;
    let threshold = target_dt.max(last_render_dur * 1.15) - 0.001;

    let timer_obj = unsafe { *(idler.add(0x50) as *const *const u8) };
    if timer_obj.is_null() {
        return 0;
    }
    let pie = PIE_BASE.load(Ordering::Relaxed);
    let get_sec: TimerGetSecFn = unsafe { std::mem::transmute(pie + OFF_TIMER_GET_SEC) };
    let now_sec = unsafe { get_sec(timer_obj) };
    let last_render_sec = unsafe { *(idler.add(0x2c) as *const f32) } as f64;
    let elapsed = now_sec - last_render_sec;

    if elapsed > threshold {
        MID_TICK_RENDERS.fetch_add(1, Ordering::Relaxed);
        if tsc_per_ms > 0 {
            // After a mid-tick render, another frame cannot be needed for at least 8 ms
            LAST_MID_CHECK_TSC.store(rdtsc().wrapping_add(tsc_per_ms * 8), Ordering::Relaxed);
        }
        1
    } else {
        0
    }
}

// ============================================================================
// Breakthrough 5: Lock-Free error.log Spam Deduplicator v2 (SetLogger @ 0x361bec0)
// ============================================================================
// Collapses repeated script/localisation/mod errors (such as Paradox's 100 MB+
// RU_loc.txt Invalid Scope spam across 15,000+ script line numbers) while preserving
// the first 8 entries per unique error pattern so real startup/crash diagnostics remain intact.
fn fnv1a_log_sig(level: c_int, file: *const StdString, msg: *const StdString) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let mix = |h: &mut u64, b: u8| {
        *h ^= b as u64;
        *h = h.wrapping_mul(0x100000001b3);
    };
    for b in level.to_le_bytes() {
        mix(&mut h, b);
    }
    // NOTE: Do NOT hash `line` — HoI4 passes script file line numbers (e.g. 1..87000+ in RU_loc.txt)
    // in `line`, which would otherwise explode unique patterns and overflow the dedup table!
    if !file.is_null() {
        let f = unsafe { &*file };
        if !f.ptr.is_null() {
            let n = f.len.min(128);
            let slice = unsafe { std::slice::from_raw_parts(f.ptr, n) };
            let mut kept = 0usize;
            for &b in slice {
                if b.is_ascii_digit() {
                    continue;
                }
                mix(&mut h, b);
                kept += 1;
                if kept >= 64 {
                    break;
                }
            }
        }
    }
    if !msg.is_null() {
        let m = unsafe { &*msg };
        if !m.ptr.is_null() {
            let n = m.len.min(160);
            let slice = unsafe { std::slice::from_raw_parts(m.ptr, n) };
            let mut kept = 0usize;
            for &b in slice {
                // Skip ASCII digits so RU_loc.txt:87095 / :87103 / :87111 collapse cleanly!
                if b.is_ascii_digit() {
                    continue;
                }
                mix(&mut h, b);
                kept += 1;
                if kept >= 96 {
                    break;
                }
            }
        }
    }
    if h == 0 { 1 } else { h }
}

fn should_allow_log(sig: u64, level: c_int) -> bool {
    const MAX_PER_PATTERN: u32 = 8;
    let mut idx = (sig as usize) & (LOG_DEDUP_CAP - 1);
    for _ in 0..32 {
        let slot = &LOG_DEDUP[idx];
        let existing = slot.hash.load(Ordering::Relaxed);
        if existing == sig
            || (existing == 0
                && slot
                    .hash
                    .compare_exchange(0, sig, Ordering::Relaxed, Ordering::Relaxed)
                    .is_ok())
        {
            let prev = slot.count.fetch_add(1, Ordering::Relaxed);
            return prev < MAX_PER_PATTERN;
        }
        idx = (idx + 1) & (LOG_DEDUP_CAP - 1);
    }
    // If table probe window saturates, still allow low-level critical/info (< 3) but block warning/error floods
    level < 3
}

unsafe extern "C" fn hook_logger_write(
    this: *mut u8,
    level: c_int,
    file: *const StdString,
    line: c_int,
    msg: *const StdString,
) {
    if this.is_null() {
        return;
    }
    let vtable = unsafe { *(this as *const usize) };
    let mut orig_fn: usize = 0;
    for i in 0..LOG_VT_CAP {
        if LOG_VT_KEYS[i].load(Ordering::Acquire) == vtable {
            orig_fn = LOG_VT_ORIG[i].load(Ordering::Relaxed);
            break;
        }
    }
    if orig_fn == 0 {
        return;
    }

    // Suppress transient script/state warning spam while bulk Civil War transfers are mid-flight
    if IN_CIVIL_WAR_DEPTH.load(Ordering::Relaxed) > 0 && level >= 2 {
        LOG_SUPPRESSED.fetch_add(1, Ordering::Relaxed);
        return;
    }

    // Deduplicate repetitive error/warning spam (line-number immune across script files)
    let sig = fnv1a_log_sig(level, file, msg);
    if !should_allow_log(sig, level) {
        LOG_SUPPRESSED.fetch_add(1, Ordering::Relaxed);
        return;
    }

    LOG_ALLOWED.fetch_add(1, Ordering::Relaxed);
    let real_write: LoggerWriteFn = unsafe { std::mem::transmute(orig_fn) };
    unsafe { real_write(this, level, file, line, msg) };
}

unsafe fn patch_rodata_ptr(addr: usize, new_val: usize) -> bool {
    let page_size = 4096usize;
    let start_page = addr & !(page_size - 1);
    let end_page = (addr + std::mem::size_of::<usize>() + page_size - 1) & !(page_size - 1);
    let len = end_page - start_page;
    unsafe {
        if mprotect(start_page as *mut c_void, len, PROT_READ | PROT_WRITE) != 0 {
            return false;
        }
        std::ptr::write_unaligned(addr as *mut usize, new_val);
        let _ = mprotect(start_page as *mut c_void, len, PROT_READ);
    }
    true
}

unsafe fn wrap_logger_vtable(logger: *mut u8) {
    if logger.is_null() {
        return;
    }
    let vtable = unsafe { *(logger as *const usize) };
    if vtable == 0 {
        return;
    }
    let write_slot_addr = vtable + 0x10;
    let orig_write = unsafe { *(write_slot_addr as *const usize) };
    let hook_addr = hook_logger_write as *const () as usize;
    if orig_write == 0 || orig_write == hook_addr {
        return;
    }
    for i in 0..LOG_VT_CAP {
        let cur = LOG_VT_KEYS[i].load(Ordering::Acquire);
        if cur == vtable {
            return;
        }
        if cur == 0
            && LOG_VT_KEYS[i]
                .compare_exchange(0, vtable, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
        {
            LOG_VT_ORIG[i].store(orig_write, Ordering::Release);
            let _ = unsafe { patch_rodata_ptr(write_slot_addr, hook_addr) };
            return;
        }
    }
}

// Pure Rust replacement for Paradox SetLogger(CLogger* new_logger) @ 0x361bec0
unsafe extern "C" fn hook_set_logger(new_logger: *mut u8) {
    if !new_logger.is_null() {
        unsafe { wrap_logger_vtable(new_logger) };
    }
    let pie = PIE_BASE.load(Ordering::Relaxed);
    let slot = (pie + OFF_G_LOGGER_PTR) as *mut *mut u8;
    let old = unsafe { *slot };
    unsafe { *slot = new_logger };
    if !old.is_null() && old != new_logger {
        let vt = unsafe { *(old as *const *const usize) };
        if !vt.is_null() {
            let dtor_addr = unsafe { *vt.add(1) };
            if dtor_addr != 0 {
                let dtor: LoggerDtorFn = unsafe { std::mem::transmute(dtor_addr) };
                unsafe { dtor(old) };
            }
        }
    }
}

// ============================================================================
// Breakthrough 6: Fast Save v2 (Skip blocking fsync @ 0x3672b60 + zlib level=1 @ 0x359a670)
// ============================================================================
unsafe extern "C" fn hook_fast_fsync(_file_obj: *mut u8) -> u8 {
    FSYNC_SKIPPED.fetch_add(1, Ordering::Relaxed);
    1
}

unsafe extern "C" fn hook_deflate_init2(
    strm: *mut c_void,
    level: c_int,
    method: c_int,
    window_bits: c_int,
    mem_level: c_int,
    strategy: c_int,
    version: *const c_char,
    stream_size: c_int,
) -> c_int {
    let orig: DeflateInit2Fn =
        unsafe { std::mem::transmute(ORIG_DEFLATE_INIT2.load(Ordering::Relaxed)) };
    let fast_level = if level == -1 || level > 1 {
        ZLIB_FAST_CLAMPS.fetch_add(1, Ordering::Relaxed);
        1
    } else {
        level
    };
    unsafe {
        orig(
            strm,
            fast_level,
            method,
            window_bits,
            mem_level,
            strategy,
            version,
            stream_size,
        )
    }
}

// ============================================================================
// Breakthrough 2: Pure Rust Branchless Zen-3 CModifier::GetValue (0x2241b00)
// ============================================================================
#[repr(C)]
struct ModifierEntry {
    key: u32,
    _pad: u32,
    value: i64,
}

#[inline(always)]
unsafe fn fast_modifier_get_value_impl(arr: *const u8, key: u32) -> i64 {
    let len = unsafe { *(arr.add(0x0c) as *const i32) };
    if len <= 0 {
        return 0;
    }
    let data = unsafe { *(arr as *const *const ModifierEntry) };
    let mut n = len as usize;
    let mut base = data;

    // Pure branchless binary search: compiles to `cmp + cmov` on Zen 3 -> ZERO branch mispredictions!
    while n > 1 {
        let half = n >> 1;
        let mid = unsafe { base.add(half) };
        let mid_key = unsafe { (*mid).key };
        // Guaranteed CMOV on x86_64 Zen 3 -> zero branch mispredictions
        base = std::hint::select_unpredictable(mid_key <= key, mid, base);
        n -= half;
    }

    let found = unsafe { &*base };
    if found.key != key {
        return 0;
    }

    // Exact match to 0x2241b81..0x2241bdd
    let pie = PIE_BASE.load(Ordering::Relaxed);
    let defs = unsafe { *((pie + OFF_G_MODIFIER_DEFS) as *const *const u8) };
    let def_off = (key as i32 as isize) * 0x78;
    let def = unsafe { defs.offset(def_off) };
    let mask = unsafe { *(def.add(0x68) as *const u32) };
    if mask != 0 {
        let fn_ptr = unsafe { *((pie + OFF_G_FEATURE_FN) as *const usize) };
        if fn_ptr == 0 {
            return 0;
        }
        let feature_fn: FeatureMaskFn = unsafe { std::mem::transmute(fn_ptr) };
        if (unsafe { feature_fn() } & mask) == 0 {
            return 0;
        }
    }

    let val = found.value;
    let flags = unsafe { *def.add(0x60) };
    if (flags & 0x10) != 0 {
        val.clamp(0, 100_000)
    } else {
        val
    }
}

unsafe extern "C" fn hook_modifier_get_value_pure(arr: *const u8, key: u32) -> i64 {
    unsafe { fast_modifier_get_value_impl(arr, key) }
}

unsafe extern "C" fn hook_modifier_get_value_verify(arr: *const u8, key: u32) -> i64 {
    let res = unsafe { fast_modifier_get_value_impl(arr, key) };
    let rem = VERIFY_MOD_REMAINING.load(Ordering::Relaxed);
    if rem > 0 {
        if VERIFY_MOD_REMAINING
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |v| {
                if v > 0 { Some(v - 1) } else { None }
            })
            .is_ok()
        {
            let orig_ptr = ORIG_MODIFIER_GET_VAL.load(Ordering::Relaxed);
            let orig: ModifierGetValFn = unsafe { std::mem::transmute(orig_ptr) };
            let expected = unsafe { orig(arr, key) };
            if res != expected {
                let m = VERIFY_MOD_MISMATCHES.fetch_add(1, Ordering::Relaxed) + 1;
                if m <= 5 {
                    eprintln!(
                        "[hoi4-rust-accel] MODIFIER MISMATCH key={} rust={} orig={}",
                        key, res, expected
                    );
                }
            }
        }
    }
    res
}

// ============================================================================
// Breakthrough 3: Adaptive Country-Loop Grain (eliminate major-nation stragglers)
// ============================================================================
unsafe extern "C" fn hook_parfor_range_init(
    this: *mut u8,
    start: c_int,
    end: c_int,
    mode: c_int,
    max_threads: c_int,
    pool_pair: *const u8,
) {
    let orig_ptr = ORIG_PARFOR_RANGE_INIT.load(Ordering::Relaxed);
    let orig: ParforRangeInitFn = unsafe { std::mem::transmute(orig_ptr) };
    unsafe { orig(this, start, end, mode, max_threads, pool_pair) };

    PARFOR_TOTAL.fetch_add(1, Ordering::Relaxed);
    if COUNTRY_GRAIN_ENABLED.load(Ordering::Relaxed) && !this.is_null() {
        let n = end - start;
        // Strictly country-scale loops (17..=220 items, e.g. 75-200 nations where majors
        // like GER/SOV/USA take 10x longer than minors). Leave large province/unit loops alone!
        if (17..=220).contains(&n) {
            let chunk_ptr = unsafe { this.add(0x18) as *mut i32 };
            let orig_chunk = unsafe { *chunk_ptr };
            if orig_chunk > 1 {
                unsafe { *chunk_ptr = 1 };
                PARFOR_REBALANCED.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}

// ============================================================================
// v1.0 Module 11: Lock-Free ABA-Safe Slab + TLS Magazine Allocator
// Wraps CPdxNewDeleteAllocator (vtable @ 0x4349510) for <= 512B, align <= 16B
// ============================================================================
const SLAB_ARENA_SIZE: usize = 128 * 1024 * 1024; // 128 MB demand-paged virtual arena
const SLAB_PAGE_SIZE: usize = 65536;              // 64 KB aligned slab pages
const SLAB_MAGIC: u32 = 0x484f_4934;              // "HOI4"
const SLAB_OFF_MASK: u64 = 0x0fff_ffff;           // 28-bit byte offset in arena (< 256 MB)
const SLAB_GEN_INC: u64 = 1u64 << 28;             // 36-bit ABA generation counter
const SLAB_CLASS_BYTES: [usize; 4] = [64, 128, 256, 512];
const TLS_MAG_CAP: usize = 64;

#[repr(C, align(64))]
struct SlabPageHdr {
    magic: u32,
    class_idx: u32,
    _pad: [u64; 7],
}

struct TlsSlabMag {
    counts: [usize; 4],
    slots: [[*mut u8; TLS_MAG_CAP]; 4],
}

impl TlsSlabMag {
    const fn new() -> Self {
        Self {
            counts: [0; 4],
            slots: [[std::ptr::null_mut(); TLS_MAG_CAP]; 4],
        }
    }
}

impl Drop for TlsSlabMag {
    fn drop(&mut self) {
        let arena = SLAB_ARENA_BASE.load(Ordering::Acquire);
        if arena == 0 {
            return;
        }
        for cls in 0..4 {
            let n = self.counts[cls];
            for i in 0..n {
                let p = self.slots[cls][i];
                if !p.is_null() {
                    unsafe { slab_push_global(arena, cls, p) };
                }
            }
            self.counts[cls] = 0;
        }
    }
}

thread_local! {
    static TLS_SLAB: UnsafeCell<TlsSlabMag> = const { UnsafeCell::new(TlsSlabMag::new()) };
}

fn init_slab_arena() -> bool {
    let raw = unsafe {
        mmap(
            std::ptr::null_mut(),
            SLAB_ARENA_SIZE + SLAB_PAGE_SIZE,
            PROT_READ | PROT_WRITE,
            MAP_PRIVATE | MAP_ANONYMOUS,
            -1,
            0,
        )
    };
    if raw.is_null() || raw as isize == -1 {
        return false;
    }
    let aligned = ((raw as usize) + (SLAB_PAGE_SIZE - 1)) & !(SLAB_PAGE_SIZE - 1);
    SLAB_BUMP_OFF.store(0, Ordering::Release);
    SLAB_ARENA_BASE.store(aligned, Ordering::Release);
    true
}

#[inline(always)]
unsafe fn slab_push_global(arena: usize, cls: usize, ptr: *mut u8) {
    let off = (ptr as usize).wrapping_sub(arena) as u32;
    let list = &SLAB_GLOBAL_FREE[cls];
    let mut head = list.load(Ordering::Acquire);
    loop {
        unsafe { *(ptr as *mut u32) = (head & SLAB_OFF_MASK) as u32 };
        let next_head = ((head & !SLAB_OFF_MASK).wrapping_add(SLAB_GEN_INC)) | (off as u64);
        match list.compare_exchange_weak(head, next_head, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => break,
            Err(cur) => head = cur,
        }
    }
}

#[inline(always)]
unsafe fn slab_pop_global(arena: usize, cls: usize) -> *mut u8 {
    let list = &SLAB_GLOBAL_FREE[cls];
    let mut head = list.load(Ordering::Acquire);
    loop {
        let off = (head & SLAB_OFF_MASK) as usize;
        if off == 0 {
            return std::ptr::null_mut();
        }
        let ptr = (arena + off) as *mut u8;
        let next_off = unsafe { *(ptr as *const u32) } as u64;
        let next_head = ((head & !SLAB_OFF_MASK).wrapping_add(SLAB_GEN_INC)) | next_off;
        match list.compare_exchange_weak(head, next_head, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return ptr,
            Err(cur) => head = cur,
        }
    }
}

unsafe fn slab_carve_page(arena: usize, cls: usize, mag: Option<&mut TlsSlabMag>) -> *mut u8 {
    let mut cur = SLAB_BUMP_OFF.load(Ordering::Relaxed);
    let page_off = loop {
        if cur + SLAB_PAGE_SIZE > SLAB_ARENA_SIZE {
            return std::ptr::null_mut();
        }
        match SLAB_BUMP_OFF.compare_exchange_weak(
            cur,
            cur + SLAB_PAGE_SIZE,
            Ordering::AcqRel,
            Ordering::Relaxed,
        ) {
            Ok(v) => break v,
            Err(v) => cur = v,
        }
    };

    let page_ptr = (arena + page_off) as *mut u8;
    let hdr = page_ptr as *mut SlabPageHdr;
    unsafe {
        (*hdr).magic = SLAB_MAGIC;
        (*hdr).class_idx = cls as u32;
    }

    let bsize = SLAB_CLASS_BYTES[cls];
    let first_block = unsafe { page_ptr.add(64) };
    let mut off = 64 + bsize;
    if let Some(m) = mag {
        while off + bsize <= SLAB_PAGE_SIZE && m.counts[cls] < (TLS_MAG_CAP / 2) {
            let idx = m.counts[cls];
            m.slots[cls][idx] = unsafe { page_ptr.add(off) };
            m.counts[cls] = idx + 1;
            off += bsize;
        }
    }
    while off + bsize <= SLAB_PAGE_SIZE {
        unsafe { slab_push_global(arena, cls, page_ptr.add(off)) };
        off += bsize;
    }
    first_block
}

unsafe extern "C" fn hook_pdx_alloc(self_ptr: *mut u8, size: usize, align: usize) -> *mut u8 {
    if align <= 16 && size <= 512 {
        let arena = SLAB_ARENA_BASE.load(Ordering::Relaxed);
        if arena != 0 {
            let cls = if size <= 64 {
                0
            } else if size <= 128 {
                1
            } else if size <= 256 {
                2
            } else {
                3
            };
            let block = TLS_SLAB
                .try_with(|cell| {
                    let m = unsafe { &mut *cell.get() };
                    let n = m.counts[cls];
                    if n > 0 {
                        m.counts[cls] = n - 1;
                        return m.slots[cls][n - 1];
                    }
                    // Refill up to 16 blocks from global lock-free Treiber stack
                    let first = unsafe { slab_pop_global(arena, cls) };
                    if !first.is_null() {
                        for _ in 0..15 {
                            let extra = unsafe { slab_pop_global(arena, cls) };
                            if extra.is_null() {
                                break;
                            }
                            let idx = m.counts[cls];
                            m.slots[cls][idx] = extra;
                            m.counts[cls] = idx + 1;
                        }
                        return first;
                    }
                    unsafe { slab_carve_page(arena, cls, Some(m)) }
                })
                .unwrap_or_else(|_| {
                    let p = unsafe { slab_pop_global(arena, cls) };
                    if !p.is_null() {
                        p
                    } else {
                        unsafe { slab_carve_page(arena, cls, None) }
                    }
                });

            if !block.is_null() {
                SLAB_ALLOC_HITS.fetch_add(1, Ordering::Relaxed);
                return block;
            }
        }
    }

    SLAB_FALLBACKS.fetch_add(1, Ordering::Relaxed);
    let orig: PdxAllocFn = unsafe { std::mem::transmute(ORIG_PDX_ALLOC.load(Ordering::Relaxed)) };
    unsafe { orig(self_ptr, size, align) }
}

unsafe extern "C" fn hook_pdx_free(self_ptr: *mut u8, ptr: *mut u8) {
    if ptr.is_null() {
        return;
    }
    let arena = SLAB_ARENA_BASE.load(Ordering::Relaxed);
    let rel = (ptr as usize).wrapping_sub(arena);
    if arena != 0 && rel < SLAB_ARENA_SIZE {
        let hdr = ((ptr as usize) & !(SLAB_PAGE_SIZE - 1)) as *const SlabPageHdr;
        let magic = unsafe { (*hdr).magic };
        let cls = unsafe { (*hdr).class_idx } as usize;
        if magic == SLAB_MAGIC && cls < 4 {
            SLAB_FREE_HITS.fetch_add(1, Ordering::Relaxed);
            let handled = TLS_SLAB.try_with(|cell| {
                let m = unsafe { &mut *cell.get() };
                let mut n = m.counts[cls];
                if n >= TLS_MAG_CAP {
                    let keep = TLS_MAG_CAP / 2;
                    for i in keep..n {
                        unsafe { slab_push_global(arena, cls, m.slots[cls][i]) };
                    }
                    n = keep;
                }
                m.slots[cls][n] = ptr;
                m.counts[cls] = n + 1;
            });
            if handled.is_err() {
                unsafe { slab_push_global(arena, cls, ptr) };
            }
            return;
        }
    }

    let orig: PdxFreeFn = unsafe { std::mem::transmute(ORIG_PDX_FREE.load(Ordering::Relaxed)) };
    unsafe { orig(self_ptr, ptr) };
}

// ============================================================================
// v1.0 Module 12: Civil War Freeze Fix
// Coalesces 100+ redundant CInGameIdler map/coastal/supply overlay rebuilds
// during CCivilWarSetup::Execute (0x1bdfa80) into a single clean rebuild on exit
// ============================================================================
unsafe extern "C" fn hook_idler_map_rebuild(self_ptr: *mut u8) -> u8 {
    if IN_CIVIL_WAR_DEPTH.load(Ordering::Acquire) > 0 {
        if !self_ptr.is_null() {
            DEFERRED_CW_IDLER.store(self_ptr as usize, Ordering::Release);
        }
        CW_REBUILDS_COALESCED.fetch_add(1, Ordering::Relaxed);
        return 1;
    }
    let orig: IdlerMapRebuildFn =
        unsafe { std::mem::transmute(ORIG_IDLER_MAP_REBUILD.load(Ordering::Relaxed)) };
    unsafe { orig(self_ptr) }
}

unsafe extern "C" fn hook_cw_setup_exec(self_ptr: *mut u8, out_tag: *mut u8, flag: u8) {
    IN_CIVIL_WAR_DEPTH.fetch_add(1, Ordering::AcqRel);
    let orig: CwSetupExecFn =
        unsafe { std::mem::transmute(ORIG_CW_SETUP_EXEC.load(Ordering::Relaxed)) };
    unsafe { orig(self_ptr, out_tag, flag) };

    if IN_CIVIL_WAR_DEPTH.fetch_sub(1, Ordering::AcqRel) == 1 {
        let deferred_idler = DEFERRED_CW_IDLER.swap(0, Ordering::AcqRel);
        let orig_rebuild_ptr = ORIG_IDLER_MAP_REBUILD.load(Ordering::Relaxed);
        if deferred_idler != 0 && orig_rebuild_ptr != 0 {
            let rebuild: IdlerMapRebuildFn = unsafe { std::mem::transmute(orig_rebuild_ptr) };
            unsafe { rebuild(deferred_idler as *mut u8) };
        }
    }
}

// ============================================================================
// v1.0 -> v1.3 Module 13: Smart AI Supply, Railways & Native Wartime Land
// `supply_node` Auto-Builder (FixSupplyBottlenecks @ 0x742d40)
// Applied lazily once g_pGameState != null (after 00_defines.lua & mods load)
// ============================================================================
unsafe fn resolve_supply_buildings_once(pie: usize) {
    if BLDG_DB_RESOLVED
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    let db = unsafe { *((pie + OFF_BLDG_DB_PTR) as *const *const u8) };
    if db.is_null() {
        BLDG_DB_RESOLVED.store(false, Ordering::Release);
        return;
    }
    let names = unsafe { *(db.add(0x88) as *const *const u8) };
    let names_len = unsafe { *(db.add(0x94) as *const i32) };
    let bldgs = unsafe { *(db.add(0x70) as *const *const *const u8) };
    let bldgs_len = unsafe { *(db.add(0x7c) as *const i32) };
    if names.is_null() || bldgs.is_null() || names_len <= 0 || bldgs_len <= 1 {
        BLDG_DB_RESOLVED.store(false, Ordering::Release);
        return;
    }
    let cap = (names_len as usize).min(128);
    let bcap = bldgs_len as usize;
    for i in 0..cap {
        if i + 1 >= bcap {
            break;
        }
        let entry = unsafe { names.add(i * 0x28) };
        let sptr = unsafe { *(entry as *const *const u8) };
        let slen = unsafe { *(entry.add(0x08) as *const usize) };
        if sptr.is_null() || slen == 0 || slen > 64 {
            continue;
        }
        let bytes = unsafe { std::slice::from_raw_parts(sptr, slen) };
        let bptr = unsafe { *bldgs.add(i + 1) } as usize;
        if bptr == 0 {
            continue;
        }
        if bytes == b"supply_node" {
            SUPPLY_NODE_BLDG_PTR.store(bptr, Ordering::Release);
        } else if bytes == b"naval_base" {
            NAVAL_BASE_BLDG_PTR.store(bptr, Ordering::Release);
        }
    }
}

#[inline(always)]
unsafe fn get_bldg_level_in_prov(pie: usize, bldg: *const u8, container: *const u8) -> i32 {
    if bldg.is_null() || container.is_null() {
        return 0;
    }
    let init_fn: BldgLevelInitFn = unsafe { std::mem::transmute(pie + OFF_BLDG_LEVEL_INIT) };
    let get_fn: BldgLevelGetFn = unsafe { std::mem::transmute(pie + OFF_BLDG_LEVEL_GET) };
    let mut handle = [0u64; 4];
    unsafe { init_fn(&mut handle, bldg, container) };
    unsafe { get_fn(&mut handle) }
}

unsafe fn prov_borders_non_own_land(
    pie: usize,
    gs: *const u8,
    get_prov: GsGetProvinceFn,
    prov: *const u8,
    tag_id: u32,
) -> bool {
    let sp = unsafe { *(prov.add(OFF_PROV_STATIC_DATA) as *const *const u8) };
    if sp.is_null() {
        return false;
    }
    let adj_ptr = unsafe { *(sp.add(0x70) as *const *const u8) };
    let adj_len = unsafe { *(sp.add(0x7c) as *const i32) };
    if adj_ptr.is_null() || adj_len <= 0 {
        return false;
    }
    let get_ctrl: BldgContCtrlTagFn = unsafe { std::mem::transmute(pie + OFF_BLDG_CONT_CTRL_TAG) };
    let cap = (adj_len as usize).min(32);
    for j in 0..cap {
        let adj = unsafe { adj_ptr.add(j * 0x30) };
        if unsafe { *adj.add(0x10) } == 4 {
            continue; // impassable
        }
        let nb_id = unsafe { *(adj.add(0x08) as *const i32) };
        if nb_id <= 0 {
            continue;
        }
        let nb_p = unsafe { get_prov(gs, nb_id) };
        if nb_p.is_null() {
            continue;
        }
        let nb_sp = unsafe { *(nb_p.add(OFF_PROV_STATIC_DATA) as *const *const u8) };
        if nb_sp.is_null() || (unsafe { *nb_sp.add(0xd2) } & 1) == 0 {
            continue;
        }
        let nb_ctrl = unsafe { get_ctrl(nb_p.add(OFF_PROV_BLDG_CONTAINER)) };
        if !nb_ctrl.is_null() {
            let cid = unsafe { *nb_ctrl };
            if cid != 0 && cid != tag_id {
                return true;
            }
        }
    }
    false
}

unsafe fn has_hub_or_port_within_2_hops(
    pie: usize,
    gs: *const u8,
    get_prov: GsGetProvinceFn,
    start_prov: *const u8,
    supply_node: *const u8,
    naval_base: *const u8,
) -> bool {
    let mut visited = [0i32; 64];
    let mut vis_len = 0usize;
    let mut queue_p = [std::ptr::null::<u8>(); 64];
    let mut queue_d = [0u8; 64];
    let mut q_head = 0usize;
    let mut q_tail = 0usize;

    let start_id = unsafe { *(start_prov.add(OFF_PROV_ID) as *const i32) };
    visited[vis_len] = start_id;
    vis_len += 1;
    queue_p[q_tail] = start_prov;
    queue_d[q_tail] = 0;
    q_tail += 1;

    while q_head < q_tail {
        let cur_p = queue_p[q_head];
        let cur_d = queue_d[q_head];
        q_head += 1;

        let cont = unsafe { cur_p.add(OFF_PROV_BLDG_CONTAINER) };
        if unsafe { get_bldg_level_in_prov(pie, supply_node, cont) } > 0 {
            return true;
        }
        if !naval_base.is_null() && unsafe { get_bldg_level_in_prov(pie, naval_base, cont) } > 0 {
            return true;
        }
        if cur_d >= 2 {
            continue;
        }
        let sp = unsafe { *(cur_p.add(OFF_PROV_STATIC_DATA) as *const *const u8) };
        if sp.is_null() {
            continue;
        }
        let adj_ptr = unsafe { *(sp.add(0x70) as *const *const u8) };
        let adj_len = unsafe { *(sp.add(0x7c) as *const i32) };
        if adj_ptr.is_null() || adj_len <= 0 {
            continue;
        }
        let cap = (adj_len as usize).min(32);
        for j in 0..cap {
            let adj = unsafe { adj_ptr.add(j * 0x30) };
            if unsafe { *adj.add(0x10) } == 4 {
                continue;
            }
            let nb_id = unsafe { *(adj.add(0x08) as *const i32) };
            if nb_id <= 0 {
                continue;
            }
            let mut seen = false;
            for k in 0..vis_len {
                if visited[k] == nb_id {
                    seen = true;
                    break;
                }
            }
            if seen || vis_len >= 64 || q_tail >= 64 {
                continue;
            }
            let nb_p = unsafe { get_prov(gs, nb_id) };
            if nb_p.is_null() {
                continue;
            }
            let nb_sp = unsafe { *(nb_p.add(OFF_PROV_STATIC_DATA) as *const *const u8) };
            if nb_sp.is_null() || (unsafe { *nb_sp.add(0xd2) } & 1) == 0 {
                continue;
            }
            visited[vis_len] = nb_id;
            vis_len += 1;
            queue_p[q_tail] = nb_p;
            queue_d[q_tail] = cur_d + 1;
            q_tail += 1;
        }
    }
    false
}

unsafe fn try_queue_wartime_supply_hub(ai_constr: *mut u8) {
    let pie = PIE_BASE.load(Ordering::Relaxed);
    if pie == 0 || ai_constr.is_null() {
        return;
    }
    let supply_node = SUPPLY_NODE_BLDG_PTR.load(Ordering::Acquire) as *const u8;
    if supply_node.is_null() {
        return;
    }
    let naval_base = NAVAL_BASE_BLDG_PTR.load(Ordering::Acquire) as *const u8;

    let gs = unsafe { *((pie + OFF_GAMESTATE_PTR) as *const *const u8) };
    if gs.is_null() {
        return;
    }
    let gs_vt = unsafe { *(gs as *const *const usize) };
    if gs_vt.is_null() {
        return;
    }
    let get_prov_addr = unsafe { *gs_vt.add(0x50 / 8) };
    if get_prov_addr == 0 {
        return;
    }
    let get_prov: GsGetProvinceFn = unsafe { std::mem::transmute(get_prov_addr) };

    // Resolve base_ai, tag_ptr, and country from CAIConstruction*
    let obj = unsafe { *(ai_constr.add(0x08) as *const *mut u8) };
    if obj.is_null() {
        return;
    }
    let obj_vt = unsafe { *(obj as *const *const usize) };
    if obj_vt.is_null() {
        return;
    }
    let get_base_ai_addr = unsafe { *obj_vt.add(0x10 / 8) };
    if get_base_ai_addr == 0 {
        return;
    }
    let get_base_ai: BaseAiResolveFn = unsafe { std::mem::transmute(get_base_ai_addr) };
    let base_ai = unsafe { get_base_ai(obj) };
    if base_ai.is_null() {
        return;
    }
    let get_tag: BaseAiGetTagFn = unsafe { std::mem::transmute(pie + OFF_BASE_AI_GET_TAG) };
    let get_country: BaseAiResolveFn = unsafe { std::mem::transmute(pie + OFF_BASE_AI_GET_COUNTRY) };
    let tag_ptr = unsafe { get_tag(base_ai) };
    let country = unsafe { get_country(base_ai) };
    if tag_ptr.is_null() || country.is_null() {
        return;
    }
    let tag_id = unsafe { *tag_ptr };
    if tag_id == 0 {
        return;
    }

    // Never interfere with human-controlled nations; only build emergency hubs while at war
    let has_human: CountryHasHumanFn = unsafe { std::mem::transmute(pie + OFF_COUNTRY_HAS_HUMAN) };
    if unsafe { has_human(country) } != 0 {
        return;
    }
    let diplo = unsafe { *(country.add(OFF_COUNTRY_DIPLO_PTR) as *const *const u8) };
    if diplo.is_null() {
        return;
    }
    let is_at_war: DiploIsAtWarFn = unsafe { std::mem::transmute(pie + OFF_DIPLO_IS_AT_WAR) };
    if unsafe { is_at_war(diplo, 0) } == 0 {
        return;
    }

    // Require sufficient industrial base (>= 12 total factories) and ZERO active supply_node in queue
    let constr = unsafe { *(country.add(OFF_COUNTRY_CONSTR_PTR) as *const *const u8) };
    if constr.is_null() {
        return;
    }
    let total_fac = unsafe { *(constr.add(0x2d0) as *const i64) } / 100_000;
    if total_fac < 12 {
        return;
    }

    // Per-tag 21-day (504h) cooldown prevents double-posting before queue updates
    let raw_date = unsafe { *(gs.add(OFF_GS_CDATE_HOURS) as *const i32) };
    let cur_hours = raw_date.wrapping_sub(0x029c55c0) as u32;
    let cd_slot = &SUPPLY_HUB_LAST_HR[(tag_id as usize) & 511];
    let last_hr = cd_slot.load(Ordering::Relaxed);
    if last_hr != 0 && cur_hours.wrapping_sub(last_hr) < 504 {
        return;
    }

    // Strictly max 1 active supply_node in country's construction queue at a time
    let q_ptr = unsafe { *(constr.add(0x70) as *const *const *const u8) };
    let q_len = unsafe { *(constr.add(0x7c) as *const i32) };
    let prod_line_vt = pie + OFF_BLDG_PROD_LINE_VT;
    if !q_ptr.is_null() && q_len > 0 {
        let cap = (q_len as usize).min(256);
        for i in 0..cap {
            let item = unsafe { *q_ptr.add(i) };
            if item.is_null() {
                continue;
            }
            if unsafe { *(item as *const usize) } == prod_line_vt {
                let inner = unsafe { *(item.add(OFF_CONSTR_ITEM_INNER) as *const *const u8) };
                if !inner.is_null() {
                    let bldg = unsafe { *(inner.add(OFF_CONSTR_BUILDING_PTR) as *const *const u8) };
                    if bldg == supply_node {
                        return;
                    }
                }
            }
        }
    }

    // Scan country's own land divisions for genuinely starving frontline clusters (< 65% supply)
    let units_ptr = unsafe { *(country.add(OFF_COUNTRY_UNITS_DATA) as *const *const *const u8) };
    let units_len = unsafe { *(country.add(OFF_COUNTRY_UNITS_LEN) as *const i32) };
    if units_ptr.is_null() || units_len < 1 {
        return;
    }
    let get_ctrl: BldgContCtrlTagFn = unsafe { std::mem::transmute(pie + OFF_BLDG_CONT_CTRL_TAG) };
    let mut starv_ids = [0i32; 64];
    let mut starv_ptrs = [std::ptr::null::<u8>(); 64];
    let mut starv_cnts = [0u16; 64];
    let mut starv_min_ratio = [100_000i64; 64];
    let mut starv_len = 0usize;

    let ucap = (units_len as usize).min(2048);
    for i in 0..ucap {
        let unit = unsafe { *units_ptr.add(i) };
        if unit.is_null() {
            continue;
        }
        let supply_needed = unsafe { *(unit.add(0x38) as *const i64) };
        let supply_ratio = unsafe { *(unit.add(0x40) as *const i64) };
        if supply_needed <= 0 || supply_ratio >= 65_000 {
            continue;
        }
        let prov = unsafe { *(unit.add(0x1f0) as *const *const u8) };
        if prov.is_null() {
            continue;
        }
        let prov_id = unsafe { *(prov.add(OFF_PROV_ID) as *const i32) };
        if prov_id <= 0 {
            continue;
        }
        let sp = unsafe { *(prov.add(OFF_PROV_STATIC_DATA) as *const *const u8) };
        if sp.is_null() || (unsafe { *sp.add(0xd2) } & 1) == 0 {
            continue;
        }
        let ctrl = unsafe { get_ctrl(prov.add(OFF_PROV_BLDG_CONTAINER)) };
        if ctrl.is_null() || unsafe { *ctrl } != tag_id {
            continue;
        }
        let mut found = false;
        for k in 0..starv_len {
            if starv_ids[k] == prov_id {
                starv_cnts[k] = starv_cnts[k].saturating_add(1);
                if supply_ratio < starv_min_ratio[k] {
                    starv_min_ratio[k] = supply_ratio;
                }
                found = true;
                break;
            }
        }
        if !found && starv_len < 64 {
            starv_ids[starv_len] = prov_id;
            starv_ptrs[starv_len] = prov;
            starv_cnts[starv_len] = 1;
            starv_min_ratio[starv_len] = supply_ratio;
            starv_len += 1;
        }
    }
    if starv_len == 0 {
        return;
    }

    // Pick worst starving sector (>= 2 strained divisions, or >= 1 critically starving < 35% in sparse fronts)
    let mut best_idx = usize::MAX;
    let mut best_score = 0u32;
    for i in 0..starv_len {
        let mut score = starv_cnts[i] as u32;
        let sp = unsafe { *(starv_ptrs[i].add(OFF_PROV_STATIC_DATA) as *const *const u8) };
        if !sp.is_null() {
            let adj_ptr = unsafe { *(sp.add(0x70) as *const *const u8) };
            let adj_len = unsafe { *(sp.add(0x7c) as *const i32) };
            if !adj_ptr.is_null() && adj_len > 0 {
                let acap = (adj_len as usize).min(32);
                for j in 0..acap {
                    let adj = unsafe { adj_ptr.add(j * 0x30) };
                    if unsafe { *adj.add(0x10) } == 4 {
                        continue;
                    }
                    let nb_id = unsafe { *(adj.add(0x08) as *const i32) };
                    for k in 0..starv_len {
                        if starv_ids[k] == nb_id {
                            score += starv_cnts[k] as u32;
                            break;
                        }
                    }
                }
            }
        }
        if score > best_score {
            best_score = score;
            best_idx = i;
        }
    }
    if best_idx == usize::MAX || (best_score < 2 && starv_min_ratio[best_idx] >= 35_000) {
        return;
    }

    let worst_prov = starv_ptrs[best_idx];
    let can_constr: BldgContCanConstrFn =
        unsafe { std::mem::transmute(pie + OFF_BLDG_CONT_CAN_CONSTR) };

    // Prefer a safe 1-hop friendly rear province if the starving province sits on the active frontline
    let mut cands = [std::ptr::null::<u8>(); 2];
    let mut n_cands = 0usize;
    if unsafe { prov_borders_non_own_land(pie, gs, get_prov, worst_prov, tag_id) } {
        let sp = unsafe { *(worst_prov.add(OFF_PROV_STATIC_DATA) as *const *const u8) };
        if !sp.is_null() {
            let adj_ptr = unsafe { *(sp.add(0x70) as *const *const u8) };
            let adj_len = unsafe { *(sp.add(0x7c) as *const i32) };
            if !adj_ptr.is_null() && adj_len > 0 {
                let acap = (adj_len as usize).min(32);
                for j in 0..acap {
                    let adj = unsafe { adj_ptr.add(j * 0x30) };
                    if unsafe { *adj.add(0x10) } == 4 {
                        continue;
                    }
                    let nb_id = unsafe { *(adj.add(0x08) as *const i32) };
                    if nb_id <= 0 {
                        continue;
                    }
                    let nb_p = unsafe { get_prov(gs, nb_id) };
                    if nb_p.is_null() {
                        continue;
                    }
                    let nb_sp = unsafe { *(nb_p.add(OFF_PROV_STATIC_DATA) as *const *const u8) };
                    if nb_sp.is_null() || (unsafe { *nb_sp.add(0xd2) } & 1) == 0 {
                        continue;
                    }
                    let nb_cont = unsafe { nb_p.add(OFF_PROV_BLDG_CONTAINER) };
                    let nb_ctrl = unsafe { get_ctrl(nb_cont) };
                    if nb_ctrl.is_null() || unsafe { *nb_ctrl } != tag_id {
                        continue;
                    }
                    if !unsafe { prov_borders_non_own_land(pie, gs, get_prov, nb_p, tag_id) }
                        && unsafe { can_constr(nb_cont, supply_node, 0) } != 0
                    {
                        cands[n_cands] = nb_p;
                        n_cands += 1;
                        break;
                    }
                }
            }
        }
    }
    cands[n_cands] = worst_prov;
    n_cands += 1;

    let mut chosen = std::ptr::null::<u8>();
    for ci in 0..n_cands {
        let cand = cands[ci];
        let cont = unsafe { cand.add(OFF_PROV_BLDG_CONTAINER) };
        if unsafe { can_constr(cont, supply_node, 0) } == 0 {
            continue;
        }
        if unsafe { has_hub_or_port_within_2_hops(pie, gs, get_prov, cand, supply_node, naval_base) }
        {
            continue;
        }
        chosen = cand;
        break;
    }
    if chosen.is_null() {
        return;
    }

    // Claim 21-day cooldown atomically before emitting the native construction command
    if cd_slot
        .compare_exchange(last_hr, cur_hours.max(1), Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return;
    }

    // Emit native MP-sync-safe CAddConstructionCommand via HOI4's own operator new + CSession::Post
    let cont = unsafe { chosen.add(OFF_PROV_BLDG_CONTAINER) };
    let loc_ctor: SBldgLocCtorFn = unsafe { std::mem::transmute(pie + OFF_SBLDG_LOC_CTOR) };
    let op_new: OpNewFn = unsafe { std::mem::transmute(pie + OFF_OP_NEW_PLT) };
    let cmd_ctor: AddConstrCmdCtorFn = unsafe { std::mem::transmute(pie + OFF_ADD_CONSTR_CMD_CTOR) };
    let post_cmd: SessionPostFn = unsafe { std::mem::transmute(pie + OFF_SESSION_POST) };

    let mut loc_buf = [0u64; 4];
    unsafe { loc_ctor(&mut loc_buf, cont, supply_node) };
    let cmd = unsafe { op_new(ADD_CONSTR_CMD_SIZE) };
    if cmd.is_null() {
        return;
    }
    unsafe { cmd_ctor(cmd, 1, tag_ptr, &loc_buf, 1) };
    unsafe { post_cmd(cmd, tag_ptr) };

    let total_queued = AI_SUPPLY_HUBS_QUEUED.fetch_add(1, Ordering::Relaxed) + 1;
    if total_queued <= 16 {
        let chosen_id = unsafe { *(chosen.add(OFF_PROV_ID) as *const i32) };
        log_line(&format!(
            "[hoi4-rust-accel] AI queued wartime supply_node #{} (tag_id={}, prov={}, starving_sector={}, fac={})",
            total_queued, tag_id, chosen_id, best_score, total_fac
        ));
    }
}

// ============================================================================
// v1.4 -> v1.5 Module 14: Native Empty-Tile Capture v2 (CMoveCommand + CSession::Post)
// Fixes frontline-balancing stalls in civil wars, Siberia, and Africa by
// ordering idle, healthy (>= 35% org) land divisions into the HIGHEST-VALUE
// adjacent EMPTY enemy province (Supply Hub > Port > VP City > Flank/Encircle > Normal),
// strictly pocket-safe (>= 2 friendly divs in cur_prov OR zero enemy-occupied
// provinces bordering the empty target), with army-scaled daily cap (6/10/14).
// ============================================================================
#[inline(always)]
unsafe fn is_enemy_tag_lin(pie: usize, country: *const u8, other_tag: i32) -> bool {
    if other_tag <= 0 {
        return false;
    }
    let get_idx: TagGetIndexFn = unsafe { std::mem::transmute(pie + OFF_TAG_GET_INDEX) };
    let is_war: CountryIsAtWarWithFn =
        unsafe { std::mem::transmute(pie + OFF_COUNTRY_IS_AT_WAR_WITH) };
    let idx = unsafe { get_idx(&other_tag) };
    let pair = [other_tag, idx];
    unsafe { is_war(country, &pair) != 0 }
}

unsafe fn try_capture_empty_enemy_tiles(ai_constr: *mut u8) {
    let pie = PIE_BASE.load(Ordering::Relaxed);
    if pie == 0 || ai_constr.is_null() {
        return;
    }
    if !BLDG_DB_RESOLVED.load(Ordering::Acquire) {
        unsafe { resolve_supply_buildings_once(pie) };
    }
    let supply_node = SUPPLY_NODE_BLDG_PTR.load(Ordering::Acquire) as *const u8;
    let naval_base = NAVAL_BASE_BLDG_PTR.load(Ordering::Acquire) as *const u8;

    let gs = unsafe { *((pie + OFF_GAMESTATE_PTR) as *const *const u8) };
    if gs.is_null() {
        return;
    }
    let gs_vt = unsafe { *(gs as *const *const usize) };
    if gs_vt.is_null() {
        return;
    }
    let get_prov_addr = unsafe { *gs_vt.add(0x50 / 8) };
    if get_prov_addr == 0 {
        return;
    }
    let get_prov: GsGetProvinceFn = unsafe { std::mem::transmute(get_prov_addr) };

    let obj = unsafe { *(ai_constr.add(0x08) as *const *mut u8) };
    if obj.is_null() {
        return;
    }
    let obj_vt = unsafe { *(obj as *const *const usize) };
    if obj_vt.is_null() {
        return;
    }
    let get_base_ai_addr = unsafe { *obj_vt.add(0x10 / 8) };
    if get_base_ai_addr == 0 {
        return;
    }
    let base_ai = unsafe { (std::mem::transmute::<usize, BaseAiResolveFn>(get_base_ai_addr))(obj) };
    if base_ai.is_null() {
        return;
    }
    let tag_ptr =
        unsafe { (std::mem::transmute::<usize, BaseAiGetTagFn>(pie + OFF_BASE_AI_GET_TAG))(base_ai) };
    let country = unsafe {
        (std::mem::transmute::<usize, BaseAiResolveFn>(pie + OFF_BASE_AI_GET_COUNTRY))(base_ai)
    };
    if tag_ptr.is_null() || country.is_null() {
        return;
    }
    let tag_id = unsafe { *tag_ptr };
    if tag_id == 0 {
        return;
    }

    let has_human: CountryHasHumanFn = unsafe { std::mem::transmute(pie + OFF_COUNTRY_HAS_HUMAN) };
    if unsafe { has_human(country) } != 0 {
        return;
    }
    let diplo = unsafe { *(country.add(OFF_COUNTRY_DIPLO_PTR) as *const *const u8) };
    if diplo.is_null() {
        return;
    }
    let is_at_war: DiploIsAtWarFn = unsafe { std::mem::transmute(pie + OFF_DIPLO_IS_AT_WAR) };
    if unsafe { is_at_war(diplo, 0) } == 0 {
        return;
    }

    let units_ptr = unsafe { *(country.add(OFF_COUNTRY_UNITS_DATA) as *const *const *const u8) };
    let units_len = unsafe { *(country.add(OFF_COUNTRY_UNITS_LEN) as *const i32) };
    if units_ptr.is_null() || units_len <= 0 {
        return;
    }

    let has_units: ProvHasUnitsOfTypeFn =
        unsafe { std::mem::transmute(pie + OFF_PROV_HAS_UNITS_OF_TYPE) };
    let is_retreating: UnitBoolFn = unsafe { std::mem::transmute(pie + OFF_UNIT_IS_RETREATING) };
    let can_move_into: UnitCanMoveIntoFn =
        unsafe { std::mem::transmute(pie + OFF_UNIT_CAN_MOVE_INTO) };
    let op_new: OpNewFn = unsafe { std::mem::transmute(pie + OFF_OP_NEW_PLT) };
    let move_ctor: MoveCmdCtorFn = unsafe { std::mem::transmute(pie + OFF_MOVE_CMD_CTOR) };
    let post_cmd: SessionPostFn = unsafe { std::mem::transmute(pie + OFF_SESSION_POST) };

    const MAX_CAP_BUF: usize = 16;
    let max_captures: usize = if units_len >= 80 {
        14
    } else if units_len >= 40 {
        10
    } else {
        6
    };
    let mut targeted_provs = [0i32; MAX_CAP_BUF];
    let mut moved_from_provs = [0i32; MAX_CAP_BUF];
    let mut moved_cnt = 0usize;

    let ucap = (units_len as usize).min(1024);
    for i in 0..ucap {
        if moved_cnt >= max_captures {
            break;
        }
        let unit = unsafe { *units_ptr.add(i) };
        if unit.is_null() {
            continue;
        }
        // Skip units currently in combat or already moving
        if unsafe { *(unit.add(0x1e8) as *const usize) } != 0 {
            continue;
        }
        if unsafe { *(unit.add(0x1b4) as *const i32) } > 0 {
            continue;
        }
        let unit_vt = unsafe { *(unit as *const *const usize) };
        if unit_vt.is_null() {
            continue;
        }
        let as_land: UnitAsLandFn = unsafe { std::mem::transmute(*unit_vt.add(0x88 / 8)) };
        let land = unsafe { as_land(unit) };
        if land.is_null() || unsafe { is_retreating(land) } != 0 {
            continue;
        }
        let land_vt = unsafe { *(land as *const *const usize) };
        if land_vt.is_null() {
            continue;
        }
        let get_org: UnitGetOrgRatioFn = unsafe { std::mem::transmute(*land_vt.add(0x168 / 8)) };
        if unsafe { get_org(land) } < 35_000 {
            continue;
        }

        let cur_prov = unsafe { *(unit.add(0x1f0) as *const *const u8) };
        if cur_prov.is_null() {
            continue;
        }
        let cur_id = unsafe { *(cur_prov.add(OFF_PROV_ID) as *const i32) };
        let cur_sp = unsafe { *(cur_prov.add(OFF_PROV_STATIC_DATA) as *const *const u8) };
        if cur_id <= 0 || cur_sp.is_null() || (unsafe { *cur_sp.add(0xd2) } & 1) == 0 {
            continue;
        }

        // Count own units standing in cur_prov minus any already ordered away this tick
        let pu_ptr = unsafe { *(cur_prov.add(OFF_PROV_UNITS_DATA) as *const *const *const u8) };
        let pu_len = unsafe { *(cur_prov.add(OFF_PROV_UNITS_LEN) as *const i32) };
        let mut friendly_here: i32 = 0;
        if !pu_ptr.is_null() && pu_len > 0 {
            let pcap = (pu_len as usize).min(64);
            for k in 0..pcap {
                let u = unsafe { *pu_ptr.add(k) };
                if !u.is_null() && unsafe { *(u.add(0x1e0) as *const u32) } == tag_id {
                    friendly_here += 1;
                }
            }
        }
        for k in 0..moved_cnt {
            if moved_from_provs[k] == cur_id {
                friendly_here -= 1;
            }
        }

        let adj_ptr = unsafe { *(cur_sp.add(0x70) as *const *const u8) };
        let adj_len = unsafe { *(cur_sp.add(0x7c) as *const i32) };
        if adj_ptr.is_null() || adj_len <= 0 {
            continue;
        }

        // Score ALL safe adjacent empty enemy provinces and pick the highest-priority target
        let mut best_nb_id: i32 = 0;
        let mut best_score: i32 = -1;
        let mut best_kind: &'static str = "";
        let mut best_vp: i32 = 0;

        let acap = (adj_len as usize).min(32);
        for j in 0..acap {
            let adj = unsafe { adj_ptr.add(j * 0x30) };
            if unsafe { *adj.add(0x10) } == 4 {
                continue;
            }
            let nb_id = unsafe { *(adj.add(0x08) as *const i32) };
            if nb_id <= 0 {
                continue;
            }
            let mut already_tgt = false;
            for k in 0..moved_cnt {
                if targeted_provs[k] == nb_id {
                    already_tgt = true;
                    break;
                }
            }
            if already_tgt {
                continue;
            }
            let nb = unsafe { get_prov(gs, nb_id) };
            if nb.is_null() {
                continue;
            }
            let nb_sp = unsafe { *(nb.add(OFF_PROV_STATIC_DATA) as *const *const u8) };
            if nb_sp.is_null() || (unsafe { *nb_sp.add(0xd2) } & 1) == 0 {
                continue;
            }
            let nb_ctrl = unsafe { *(nb.add(OFF_PROV_CTRL_TAG) as *const i32) };
            if nb_ctrl <= 0 || nb_ctrl as u32 == tag_id {
                continue;
            }
            if !unsafe { is_enemy_tag_lin(pie, country, nb_ctrl) } {
                continue;
            }
            // Strictly EMPTY enemy province (zero land units!)
            if unsafe { has_units(nb, 1) } != 0 {
                continue;
            }
            if unsafe { can_move_into(land, nb) } == 0 {
                continue;
            }

            // Inspect neighbors of the empty target for pocket-safety & flank/encircle value
            let mut enemy_adj = false;
            let nb_adj_ptr = unsafe { *(nb_sp.add(0x70) as *const *const u8) };
            let nb_adj_len = unsafe { *(nb_sp.add(0x7c) as *const i32) };
            if !nb_adj_ptr.is_null() && nb_adj_len > 0 {
                let ncap = (nb_adj_len as usize).min(32);
                for m in 0..ncap {
                    let na = unsafe { nb_adj_ptr.add(m * 0x30) };
                    if unsafe { *na.add(0x10) } == 4 {
                        continue;
                    }
                    let nn_id = unsafe { *(na.add(0x08) as *const i32) };
                    if nn_id <= 0 || nn_id == cur_id {
                        continue;
                    }
                    let nn = unsafe { get_prov(gs, nn_id) };
                    if nn.is_null() {
                        continue;
                    }
                    let nn_sp = unsafe { *(nn.add(OFF_PROV_STATIC_DATA) as *const *const u8) };
                    if nn_sp.is_null() || (unsafe { *nn_sp.add(0xd2) } & 1) == 0 {
                        continue;
                    }
                    let nn_ctrl = unsafe { *(nn.add(OFF_PROV_CTRL_TAG) as *const i32) };
                    if nn_ctrl > 0
                        && nn_ctrl as u32 != tag_id
                        && unsafe { has_units(nn, 1) } != 0
                        && unsafe { is_enemy_tag_lin(pie, country, nn_ctrl) }
                    {
                        enemy_adj = true;
                        break;
                    }
                }
            }
            // Pocket-safety: lone division never steps next to occupied enemy provinces
            if friendly_here < 2 && enemy_adj {
                continue;
            }

            let mut score: i32 = 10;
            let mut kind: &'static str = "TILE";
            let cont = unsafe { nb.add(OFF_PROV_BLDG_CONTAINER) };
            let vp = unsafe { *(nb.add(OFF_PROV_VP) as *const i32) };
            if !supply_node.is_null() && unsafe { get_bldg_level_in_prov(pie, supply_node, cont) } > 0 {
                score += 1000;
                kind = "HUB";
            } else if !naval_base.is_null() && unsafe { get_bldg_level_in_prov(pie, naval_base, cont) } > 0 {
                score += 800;
                kind = "PORT";
            }
            if vp > 0 {
                score += 100 + (vp.saturating_mul(15)).min(500);
                if kind == "TILE" {
                    kind = "VP";
                }
            }
            if enemy_adj && friendly_here >= 2 {
                score += 50; // actively pinch/encircle enemy flank when covered
            }

            if score > best_score {
                best_score = score;
                best_nb_id = nb_id;
                best_kind = kind;
                best_vp = vp;
            }
        }

        if best_nb_id <= 0 {
            continue;
        }

        // Construct, validate via CanExecute(0), and post native MP-safe CMoveCommand
        let cmd = unsafe { op_new(MOVE_CMD_SIZE) };
        if cmd.is_null() {
            break;
        }
        unsafe { move_ctor(cmd, unit, best_nb_id, 1, 2, 0, 0, 0, 0, 0) };
        let cmd_vt = unsafe { *(cmd as *const *const usize) };
        let can_exec: CmdCanExecFn = unsafe { std::mem::transmute(*cmd_vt.add(0x50 / 8)) };
        if unsafe { can_exec(cmd, 0) } != 0 {
            unsafe { post_cmd(cmd, tag_ptr) };
            targeted_provs[moved_cnt] = best_nb_id;
            moved_from_provs[moved_cnt] = cur_id;
            moved_cnt += 1;
            let is_vip = best_score >= 100;
            if is_vip {
                AI_EMPTY_VIP_CAPTURES.fetch_add(1, Ordering::Relaxed);
            }
            let tot = AI_EMPTY_TILES_CAPTURED.fetch_add(1, Ordering::Relaxed) + 1;
            if tot <= 16 {
                log_line(&format!(
                    "[hoi4-rust-accel] AI captured empty enemy {} #{} (tag_id={}, {} -> {}, vp={}, friendly_here={})",
                    best_kind, tot, tag_id, cur_id, best_nb_id, best_vp, friendly_here
                ));
            }
        } else {
            let dtor: CmdDtorFn = unsafe { std::mem::transmute(*cmd_vt.add(0x08 / 8)) };
            unsafe { dtor(cmd) };
        }
    }
}

unsafe extern "C" fn hook_fix_supply_bottlenecks(ai_constr: *mut u8) {
    let orig: FixSupplyBottlenecksFn =
        unsafe { std::mem::transmute(ORIG_FIX_SUPPLY_BOTTLENECKS.load(Ordering::Relaxed)) };
    unsafe { orig(ai_constr) };
    if AI_SMART_SUPPLY_ENABLED.load(Ordering::Relaxed)
        && AI_SMART_SUPPLY_APPLIED.load(Ordering::Acquire)
    {
        unsafe { try_queue_wartime_supply_hub(ai_constr) };
    }
    if AI_CAPTURE_EMPTY_ENABLED.load(Ordering::Relaxed) {
        unsafe { try_capture_empty_enemy_tiles(ai_constr) };
    }
}

unsafe fn apply_ai_smart_supply_once(pie: usize) {
    if AI_SMART_SUPPLY_APPLIED
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    unsafe { resolve_supply_buildings_once(pie) };
    let mut changed = 0usize;
    unsafe {
        changed += ndef_lower_i32(pie, "UPDATE_SUPPLY_BOTTLENECKS_FREQUENCY_HOURS", OFF_NDEF_SUPPLY_FREQ_HRS, 24);
        changed += ndef_lower_fp64(pie, "FIX_SUPPLY_BOTTLENECK_SATURATION_THRESHOLD", OFF_NDEF_SUPPLY_SAT_THR, 65_000);
        changed += ndef_lower_i32(pie, "UPDATE_SUPPLY_MOTORIZATION_FREQUENCY_HOURS", OFF_NDEF_SUPPLY_MOT_FREQ, 24);
        changed += ndef_raise_fp64(pie, "DIVISION_SUPPLY_RATIO_TO_MOTORIZE", OFF_NDEF_DIV_SUPPLY_MOT, 95_000, true);
        changed += ndef_raise_fp64(pie, "CONSTRUCTION_PRIO_SUPPLY_BUILDING", OFF_NDEF_PRIO_SUPPLY_BLDG, 450_000, true);
        changed += ndef_raise_fp64(pie, "CONSTRUCTION_PRIO_RAILWAY", OFF_NDEF_PRIO_RAILWAY, 800_000, true);
        changed += ndef_raise_fp64(pie, "AI_THEATRE_SEARCH_SUPPLY_NODE_MAX_DEPTH", OFF_NDEF_SUPPLY_MAX_DEPTH, 900_000, true);
        changed += ndef_raise_fp64(pie, "AI_THEATRE_SUPPLY_CRISIS_LIMIT", OFF_NDEF_SUPPLY_CRISIS_LIM, 25_000, true);
    }
    log_line(&format!(
        "[hoi4-rust-accel] AI Smart Supply v3 active: {}/8 supply defines tuned | supply_node_ptr={:#x}, naval_base_ptr={:#x}",
        changed,
        SUPPLY_NODE_BLDG_PTR.load(Ordering::Relaxed),
        NAVAL_BASE_BLDG_PTR.load(Ordering::Relaxed),
    ));
}

// ============================================================================
// v1.1 Module 14: Smart Airbase Expansion
// Boosts queued `air_base` priority in CAIConstruction::GetBuildingQueuePrio (0x74f4d0)
// from UNSPECIFIED (0.50) by 3.2x (-> 1.60) so needed frontline airbases actually
// receive civilian factories ahead of mil/civ factories (0.70/0.80), without disturbing
// bunkers/silos/AA (0.50) or emergency supply hubs/railways (4.50/8.00).
// ============================================================================
unsafe extern "C" fn hook_get_bldg_queue_prio(self_ptr: *mut u8, item: *const u8) -> i64 {
    let orig: GetBldgQueuePrioFn =
        unsafe { std::mem::transmute(ORIG_GET_BLDG_QUEUE_PRIO.load(Ordering::Relaxed)) };
    let prio = unsafe { orig(self_ptr, item) };
    if prio > 0 && !item.is_null() {
        let constr = unsafe { *(item.add(OFF_CONSTR_ITEM_INNER) as *const *const u8) };
        if !constr.is_null() {
            let bldg = unsafe { *(constr.add(OFF_CONSTR_BUILDING_PTR) as *const *const u8) };
            if !bldg.is_null() && unsafe { *bldg.add(OFF_BLDG_IS_AIR_BASE) } != 0 {
                const MAX_SAFE_PRIO: i64 = 2_000_000_000_000_000;
                let boosted = if prio < (MAX_SAFE_PRIO / 16) {
                    (prio * 16) / 5
                } else {
                    MAX_SAFE_PRIO
                };
                AIRBASE_PRIO_BOOSTS.fetch_add(1, Ordering::Relaxed);
                return boosted;
            }
        }
    }
    prio
}

unsafe fn apply_ai_smart_airbase_once(pie: usize) {
    if AI_SMART_AIRBASE_DEFINES_APPLIED
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    let mut updated = 0usize;
    unsafe {
        updated += ndef_raise_fp64(pie, "AI_WANTED_LAND_BASED_PLANES_FACTOR", OFF_NDEF_WANTED_PLANES_FAC, 75_000, true);
        updated += ndef_raise_fp64(pie, "AI_AIR_MISSION_COVERAGE_TO_STAY_PUT", OFF_NDEF_AIR_COV_STAY_PUT, 75_000, true);
        updated += ndef_raise_fp64(pie, "LAND_COMBAT_OUR_COMBATS_AIR_IMPORTANCE", OFF_NDEF_OUR_COMBATS_AIR, 45_000_000, true);
        updated += ndef_raise_fp64(pie, "LAND_COMBAT_FIGHTERS_PER_PLANE", OFF_NDEF_FIGHTERS_PER_PLN, 200_000, true);
        updated += ndef_raise_fp64(pie, "LAND_DEFENSE_SUPPLY_HUB_IMPORTANCE", OFF_NDEF_DEF_SUPPLY_AIR, 900_000, true);
    }
    log_line(&format!(
        "[hoi4-rust-accel] AI Smart Airbase active: air_base queue prio 3.2x (0.50->1.60) + {}/5 air-coverage defines tuned",
        updated
    ));
}

// ============================================================================
// v1.1 -> v1.5 Module 15: Tactical Prudence, Equipment Conservation & AIFC Spearheads
// Strictly adjusts NDefines::NAI decision weights (zero player/combat cheats).
// Never raises PLAN_ATTACK_MIN_STRENGTH so empty-tile advances are never blocked!
// ============================================================================
unsafe fn apply_ai_tactical_prudence_once(pie: usize) {
    if AI_TACTICAL_PRUDENCE_APPLIED
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    let p_sdef = unsafe { resolve_ndef_addr(pie, "ATTACK_HEAVILY_DEFENDED_LIMIT", NDefKind::Fp64, OFF_NDEF_ATK_HEAVY_DEF_LIM) };
    let p_senc = unsafe { resolve_ndef_addr(pie, "HOURS_BETWEEN_ENCIRCLEMENT_DISCOVERY", NDefKind::I32, OFF_NDEF_ENCIRCLE_DISC_HRS) };
    if p_sdef == 0 || p_senc == 0 || unsafe { *(p_sdef as *const i64) } <= 0 || unsafe { *(p_senc as *const i32) } <= 0 {
        return;
    }

    let raise_fp64 = |name: &str, off: usize, target: i64| -> usize {
        unsafe { ndef_raise_fp64(pie, name, off, target, false) }
    };
    let lower_fp64 = |name: &str, off: usize, target: i64| -> usize {
        unsafe { ndef_lower_fp64(pie, name, off, target) }
    };
    let raise_i32 = |name: &str, off: usize, target: i32| -> usize {
        unsafe { ndef_raise_i32(pie, name, off, target, false) }
    };
    let lower_i32 = |name: &str, off: usize, target: i32| -> usize {
        unsafe { ndef_lower_i32(pie, name, off, target) }
    };

    let mut changed = 0usize;
    // 1. Stop suicidal attacks into defended stacks & abort losing meatgrinders in 12h (never blocks empty tiles!)
    changed += raise_fp64("ATTACK_HEAVILY_DEFENDED_LIMIT", OFF_NDEF_ATK_HEAVY_DEF_LIM, 95_000);
    changed += raise_fp64("PLAN_VALUE_TO_EXECUTE", OFF_NDEF_PLAN_VAL_EXECUTE, -15_000);
    changed += lower_fp64("LOCATION_BALANCE_TO_ADVANCE", OFF_NDEF_LOC_BAL_ADVANCE, 0);
    changed += raise_fp64("STR_UNIT_WEAK", OFF_NDEF_STR_UNIT_WEAK, 50_000);
    changed += raise_fp64("ORG_UNIT_WEAK", OFF_NDEF_ORG_UNIT_WEAK, 35_000);
    changed += lower_fp64("PLAN_FACTION_WEAK_TO_ABORT", OFF_NDEF_PLAN_WEAK_ABORT, 45_000);
    changed += lower_fp64("CANCEL_COMBAT_DISADVANTAGE_RATIO", OFF_NDEF_CANCEL_DISADV_RAT, 115_000);
    changed += lower_i32("CANCEL_COMBAT_MIN_DURATION_HOURS", OFF_NDEF_CANCEL_MIN_DUR_HR, 12);
    changed += raise_fp64("DESPERATE_AI_WEAK_UNIT_STR_LIMIT", OFF_NDEF_DESP_WEAK_STR_LIM, 65_000);

    // 2. Equipment Stockpile Discipline (prevent deep negative rifle/equipment death spiral without starving tank factories!)
    changed += raise_fp64("MIN_FIELD_STRENGTH_TO_BUILD_UNITS", OFF_NDEF_MIN_FIELD_STR_BLD, 78_000);
    changed += raise_fp64("START_TRAINING_EQUIPMENT_LEVEL", OFF_NDEF_START_TRAIN_EQ, 85_000);
    changed += raise_fp64("STOP_TRAINING_EQUIPMENT_LEVEL", OFF_NDEF_STOP_TRAIN_EQ, 75_000);
    changed += raise_fp64("DEPLOY_MIN_EQUIPMENT_WAR_FACTOR", OFF_NDEF_DEPLOY_MIN_EQ_WAR, 90_000);
    changed += lower_fp64("PRODUCTION_EQUIPMENT_SURPLUS_FACTOR", OFF_NDEF_PROD_EQ_SURPLUS, 55_000);

    // 3. Smarter front assessment & terrain discipline
    changed += raise_fp64("FRONT_EVAL_UNIT_ACCURACY", OFF_NDEF_FRONT_EVAL_ACC, 150_000);
    changed += raise_fp64("FRONT_EVAL_UNIT_AIR_SUP_IMPACT", OFF_NDEF_FRONT_EVAL_AIR, 200_000);
    changed += raise_fp64("FRONT_EVAL_UNIT_SUPPLY_AND_ORG_LACK_IMPACT", OFF_NDEF_FRONT_EVAL_SUPLCK, 150_000);
    changed += raise_fp64("UNIT_ASSIGNMENT_TERRAIN_IMPORTANCE", OFF_NDEF_TERRAIN_IMPORT, 1_000_000);
    changed += lower_fp64("ASSIGN_TANKS_TO_MOUNTAINS", OFF_NDEF_TANKS_MOUNTAINS, -1_500_000);
    changed += lower_fp64("ASSIGN_TANKS_TO_JUNGLE", OFF_NDEF_TANKS_JUNGLE, -2_000_000);
    changed += raise_fp64("ENTRENCHMENT_WEIGHT", OFF_NDEF_ENTRENCH_WEIGHT, 220_000);

    // 4. Daily pocket/bulge detection & UNBLOCKED empty-tile micro capture
    changed += lower_i32("HOURS_BETWEEN_ENCIRCLEMENT_DISCOVERY", OFF_NDEF_ENCIRCLE_DISC_HRS, 24);
    changed += raise_fp64("FRONT_BULGE_RATIO_LOWER_CUTOFF", OFF_NDEF_BULGE_LOW_CUTOFF, 120_000);
    changed += raise_fp64("FRONT_BULGE_RATIO_UPPER_CUTOFF", OFF_NDEF_BULGE_HIGH_CUTOFF, 180_000);
    changed += lower_i32("FRONT_CUTOFF_MIN_EDGE_PROXIMITY", OFF_NDEF_CUTOFF_EDGE_PROX, 1);
    changed += raise_i32("MAX_MICRO_ATTACKS_PER_ORDER", OFF_NDEF_MAX_MICRO_ATKS, 10);
    changed += lower_fp64("MIN_PLAN_VALUE_TO_MICRO_INACTIVE", OFF_NDEF_MICRO_INACT_VAL, -100_000);

    // 5. Armored/Shock Force Concentration (AIFC spearheads)
    changed += lower_i32("AIFC_UPDATE_FREQUENCY_DAYS", OFF_NDEF_AIFC_UPD_DAYS, 4);
    changed += raise_fp64("AIFC_UNIT_RATIO_BASE", OFF_NDEF_AIFC_UNIT_RATIO, 22_000);
    changed += raise_fp64("AIFC_ACTIVATE_AVG_ORG_RATIO_THRESHOLD", OFF_NDEF_AIFC_ACTIVATE_ORG, 30_000);
    changed += lower_i32("AIFC_UNIT_NUDGE_FREQUENCY_DAYS", OFF_NDEF_AIFC_NUDGE_DAYS, 10);
    changed += raise_fp64("AIFC_UNIT_OFFENSIVE_SCORE_FACTOR_HARDNESS", OFF_NDEF_AIFC_HARDNESS, 80_000_000);
    changed += raise_fp64("AIFC_UNIT_OFFENSIVE_SCORE_FACTOR_ARMOR", OFF_NDEF_AIFC_ARMOR, 8_000_000);
    changed += raise_fp64("AIFC_UNIT_OFFENSIVE_SCORE_FACTOR_SOFT_ATTACK", OFF_NDEF_AIFC_SOFT_ATK, 1_200_000);
    changed += raise_fp64("AIFC_UNIT_OFFENSIVE_SCORE_FACTOR_HARD_ATTACK", OFF_NDEF_AIFC_HARD_ATK, 1_600_000);
    changed += raise_fp64("AIFC_UNIT_OFFENSIVE_SCORE_FACTOR_EXPERIENCE", OFF_NDEF_AIFC_EXPERIENCE, 50_000_000);
    changed += raise_fp64("AIFC_TARGET_SUPPLY_HUB_BASE_SCORE", OFF_NDEF_AIFC_TGT_SUPPLY, 3_000_000);
    changed += raise_fp64("AIFC_TARGET_NAVAL_BASE_BASE_SCORE", OFF_NDEF_AIFC_TGT_PORT, 1_500_000);
    changed += raise_fp64("AIFC_TARGET_NAVAL_BASE_SCORE_PER_LEVEL", OFF_NDEF_AIFC_TGT_PORT_LVL, 200_000);
    changed += raise_fp64("AIFC_PATH_COST_TRN_MOUNTAINS", OFF_NDEF_AIFC_COST_MTN, 400_000);

    // 6. Anti-Frontline-Shuffling (v1.4.1: stop ripping divisions across fronts and zeroing org!)
    changed += lower_fp64("REASSIGN_TO_ANOTHER_FRONT_FACTOR", OFF_NDEF_REASSIGN_FRONT, 20_000);
    changed += lower_fp64("REASSIGN_TO_ANOTHER_FRONT_IF_IN_COMBAT_FACTOR", OFF_NDEF_REASSIGN_FRONT_COMBAT, 5_000);
    changed += lower_fp64("REDEPLOY_DISTANCE_VS_ORDER_SIZE", OFF_NDEF_REDEPLOY_DIST_VS_ORD, 50_000);

    log_line(&format!(
        "[hoi4-rust-accel] AI Tactical Prudence v4 active ({}/43 NAI defines tuned; empty_tile_patch={}, anti_shuffle=1)",
        changed,
        EMPTY_TILE_FIX_APPLIED.load(Ordering::Relaxed)
    ));
}

// ============================================================================
// v1.4 Module 17: Smart Naval Invasions & Strike Force Concentration
// Stops 1-2 div portless suicide landings and encourages concentrated battle fleets.
// ============================================================================
unsafe fn apply_ai_smart_naval_once(pie: usize) {
    if AI_SMART_NAVAL_APPLIED
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    let mut changed = 0usize;
    let raise_fp64 = |name: &str, off: usize, target: i64| -> usize {
        unsafe { ndef_raise_fp64(pie, name, off, target, true) }
    };
    let lower_fp64 = |name: &str, off: usize, target: i64| -> usize {
        unsafe { ndef_lower_fp64(pie, name, off, target) }
    };
    let raise_i32 = |name: &str, off: usize, target: i32| -> usize {
        unsafe { ndef_raise_i32(pie, name, off, target, true) }
    };
    let lower_i32 = |name: &str, off: usize, target: i32| -> usize {
        unsafe { ndef_lower_i32(pie, name, off, target) }
    };

    // 1. Smart Naval Invasions
    changed += lower_fp64("INVASION_TARGET_NO_PORT_FACTOR", OFF_NDEF_INV_NO_PORT_FAC, 5_000);
    changed += raise_fp64("MIN_INVASION_PLAN_VALUE_TO_EXECUTE", OFF_NDEF_INV_MIN_PLAN_VAL, 45_000);
    changed += raise_fp64("MIN_INVASION_ORG_FACTOR_TO_EXECUTE", OFF_NDEF_INV_MIN_ORG_FAC, 65_000);
    changed += raise_fp64("MIN_INVASION_UNITS_READY_TO_EXECUTE", OFF_NDEF_INV_MIN_UNITS_RDY, 60_000);
    changed += raise_fp64("INVASION_UNITS_READY_AT_MIN_PLAN", OFF_NDEF_INV_UNITS_MIN_PLAN, 85_000);
    changed += lower_fp64("CANCEL_INVASION_COMBAT_DISADVANTAGE_RATIO", OFF_NDEF_INV_CANCEL_DISADV, 180_000);
    changed += lower_i32("CANCEL_INVASION_COMBAT_MIN_DURATION_HOURS", OFF_NDEF_INV_CANCEL_MIN_HRS, 120);
    changed += raise_i32("FAILED_INVASION_AVOID_DURATION", OFF_NDEF_INV_FAILED_AVOID, 120);
    changed += lower_fp64("FAILED_INVASION_PORT_PRIO_FACTOR", OFF_NDEF_INV_FAILED_PORT_FAC, 35_000);
    changed += raise_i32("INVASION_COASTAL_PROVS_PER_ORDER", OFF_NDEF_INV_COASTAL_PER_ORD, 40);

    // 2. Strike Force & Battle Fleet Concentration
    changed += raise_i32("NAVY_PREFERED_MAX_SIZE", OFF_NDEF_NAVY_PREF_MAX_SIZE, 60);
    changed += raise_i32("CAPITAL_TASKFORCE_MAX_CAPITAL_COUNT", OFF_NDEF_CAP_TF_MAX_CAP, 16);
    changed += raise_i32("SCREEN_TASKFORCE_MAX_SHIP_COUNT", OFF_NDEF_SCR_TF_MAX_SHIP, 24);
    changed += lower_i32("STRIKE_FORCE_TARGET_RECALC_DAYS", OFF_NDEF_STRIKE_RECALC_DAYS, 3);
    let p_patrol_addr = unsafe {
        resolve_ndef_addr(pie, "MAX_PATROL_TO_STRIKE_FORCE_RATIO", NDefKind::F32, OFF_NDEF_MAX_PATROL_STRIKE_R)
    };
    if p_patrol_addr != 0 {
        let p_patrol = p_patrol_addr as *mut f32;
        if unsafe { *p_patrol } > 2.0f32 {
            unsafe { *p_patrol = 2.0f32 };
            changed += 1;
        }
    }

    log_line(&format!(
        "[hoi4-rust-accel] AI Smart Naval active: {}/15 invasion & strike-force defines tuned",
        changed
    ));
}

// ============================================================================
// v1.5 Module 20: Smart Air Concentration & Modern Air Upgrades (12 NDefines::NAI)
// Concentrates fighters + CAS over active ground battles, escorts friendly CAS,
// speeds air priority reallocation (4d->2d), and lowers BBA air designer XP gates.
// ============================================================================
unsafe fn apply_ai_smart_air_once(pie: usize) {
    if AI_SMART_AIR_APPLIED
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    let mut changed = 0usize;
    let raise_fp64 = |name: &str, off: usize, target: i64| -> usize {
        unsafe { ndef_raise_fp64(pie, name, off, target, true) }
    };
    let lower_fp64 = |name: &str, off: usize, target: i64| -> usize {
        unsafe { ndef_lower_fp64(pie, name, off, target) }
    };
    let raise_i32 = |name: &str, off: usize, target: i32| -> usize {
        unsafe { ndef_raise_i32(pie, name, off, target, true) }
    };
    let lower_i32 = |name: &str, off: usize, target: i32| -> usize {
        unsafe { ndef_lower_i32(pie, name, off, target) }
    };

    changed += lower_i32("DAYS_BETWEEN_AIR_PRIORITIES_UPDATE", OFF_NDEF_AIR_PRIO_UPD_DAYS, 2);              // 4d -> 2d
    changed += raise_fp64("AIR_SUPERIORITY_FACTOR", OFF_NDEF_AIR_SUP_FACTOR, 400_000);                      // 2.5 -> 4.0
    changed += raise_fp64("AIR_SUPERIORITY_FOR_FRIENDLY_CAS_RATIO", OFF_NDEF_AIR_SUP_CAS_RATIO, 115_000);   // 0.75 -> 1.15
    changed += lower_fp64("AI_FRACTION_OF_FIGHTERS_RESERVED_FOR_INTERCEPTION", OFF_NDEF_AIR_INTERCEPT_FRAC, 15_000); // 0.25 -> 0.15
    changed += raise_fp64("LAND_COMBAT_AIR_SUPERIORITY_IMPORTANCE", OFF_NDEF_LAND_AIR_SUP_IMP, 120_000);    // 0.40 -> 1.20
    changed += raise_fp64("LAND_COMBAT_CAS_PER_COMBAT", OFF_NDEF_LAND_CAS_PER_CMB, 10_000_000);             // 60 -> 100
    changed += raise_fp64("LAND_COMBAT_CAS_PER_ENEMY_ARMY", OFF_NDEF_LAND_CAS_PER_ARMY, 4_500_000);         // 30 -> 45
    changed += raise_i32("LAND_COMBAT_CAS_PLANES_PER_ENEMY_ARMY_LIMIT", OFF_NDEF_LAND_CAS_ARMY_LIM, 400);   // 200 -> 400
    changed += raise_fp64("DESIRE_USE_XP_TO_UPGRADE_AIR_EQUIPMENT", OFF_NDEF_XP_UPG_AIR_EQ, 200_000);       // 1.0 -> 2.0
    changed += lower_i32("DEFAULT_MODULE_VARIANT_CREATION_XP_CUTOFF_AIR", OFF_NDEF_VAR_XP_MOD_AIR, 15);     // 25 -> 15
    changed += lower_i32("DEFAULT_LEGACY_VARIANT_CREATION_XP_CUTOFF_AIR", OFF_NDEF_VAR_XP_LEG_AIR, 15);     // 25 -> 15
    changed += lower_i32("VARIANT_CREATION_XP_RESERVE_AIR", OFF_NDEF_VAR_XP_RES_AIR, 25);                   // 50 -> 25

    log_line(&format!(
        "[hoi4-rust-accel] AI Smart Air active: {}/12 air-concentration & plane-upgrade defines tuned",
        changed
    ));
}

// ============================================================================
// v1.5 Module 21: Smart Economy, Logistics Buffers, Fuel Discipline & Anti-Ally-Flooding
// Keeps healthy train/truck buffers for logistics, speeds repairs under bombing,
// picks #1 best MIO deterministically, curbs late-game overdeployment & ally front spam.
// ============================================================================
unsafe fn apply_ai_smart_economy_once(pie: usize) {
    if AI_SMART_ECONOMY_APPLIED
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    let mut changed = 0usize;
    let raise_fp64 = |name: &str, off: usize, target: i64| -> usize {
        unsafe { ndef_raise_fp64(pie, name, off, target, true) }
    };
    let lower_fp64 = |name: &str, off: usize, target: i64| -> usize {
        unsafe { ndef_lower_fp64(pie, name, off, target) }
    };
    let raise_i32 = |name: &str, off: usize, target: i32| -> usize {
        unsafe { ndef_raise_i32(pie, name, off, target, true) }
    };
    let lower_i32 = |name: &str, off: usize, target: i32| -> usize {
        unsafe { ndef_lower_i32(pie, name, off, target) }
    };

    changed += raise_fp64("DEFAULT_SUPPLY_TRAIN_NEED_FACTOR", OFF_NDEF_SUPPLY_TRAIN_FAC, 145_000);          // 1.20 -> 1.45
    changed += raise_fp64("DEFAULT_SUPPLY_TRUCK_BUFFER_RATIO", OFF_NDEF_SUPPLY_TRUCK_BUF, 200_000);         // 1.50 -> 2.00
    changed += raise_fp64("CONSTRUCTION_PRIO_FACTOR_REPAIRING", OFF_NDEF_CONSTR_PRIO_REPAIR, 55_000);       // 0.30 -> 0.55
    changed += raise_i32("DAYS_FUEL_REMAINING_TO_ENTER_FUEL_SAVING_MODE", OFF_NDEF_FUEL_SAVE_DAYS, 45);     // 30d -> 45d
    changed += lower_fp64("FUEL_RATIO_TO_EXIST_FUEL_SAVING_MODE", OFF_NDEF_FUEL_EXIT_RATIO, 50_000);        // 0.60 -> 0.50 (> 0.40 entry)
    changed += lower_fp64("STOP_TRAINING_ACTIVE_COMBAT_RATIO", OFF_NDEF_STOP_TRAIN_COMBAT, 5_000);          // 0.10 -> 0.05
    changed += lower_i32("INDUSTRIAL_ORG_PRODUCTION_ASSIGN_RANDOMNESS", OFF_NDEF_MIO_ASSIGN_RAND, 1);       // 3 -> 1 (#1 best MIO)
    changed += raise_i32("MAX_MODULAR_EQUIPMENT_EQUIPMENT_UPGRADE_COUNT_PER_PASS", OFF_NDEF_MOD_EQ_UPG_PASS, 8); // 4 -> 8
    changed += raise_fp64("MAX_SUPPLY_DIVISOR", OFF_NDEF_MAX_SUPPLY_DIV, 200_000);                          // 1.75 -> 2.00 (less late-game div spam)
    changed += raise_fp64("FRONT_EVAL_PERCENT_TO_ASSIST_ALLY_FRONT", OFF_NDEF_ALLY_ASSIST_PCT, 75_000);     // 0.50 -> 0.75 (stop minor ally supply flooding)

    log_line(&format!(
        "[hoi4-rust-accel] AI Smart Economy active: {}/10 logistics/fuel/MIO/ally-flood defines tuned (auto_resolved={}, fallback={})",
        changed,
        NDEF_AUTO_RESOLVED.load(Ordering::Relaxed),
        NDEF_FALLBACK_USED.load(Ordering::Relaxed),
    ));
}

// ============================================================================
// v1.6 Module 22: Industrial-Scaled AI Division Cap (Zero Cheats, Mod-Safe)
// 1. Tunes 7 anti-spam & template-hygiene NDefines::NAI.
// 2. Hooks CCountryAI::CalcWantedUnits (0x82d5e0) to clamp runaway AI division
//    targets strictly by factory capacity, major status, and war state, curing
//    late-game minor/puppet trash-division lag without nerfing real majors.
// ============================================================================
unsafe fn apply_ai_division_cap_once(pie: usize) {
    if AI_DIVISION_CAP_APPLIED
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    let mut changed = 0usize;
    let raise_fp64 = |name: &str, off: usize, target: i64| -> usize {
        unsafe { ndef_raise_fp64(pie, name, off, target, true) }
    };
    let lower_fp64 = |name: &str, off: usize, target: i64| -> usize {
        unsafe { ndef_lower_fp64(pie, name, off, target) }
    };
    let raise_i32 = |name: &str, off: usize, target: i32| -> usize {
        unsafe { ndef_raise_i32(pie, name, off, target, true) }
    };
    let lower_i32 = |name: &str, off: usize, target: i32| -> usize {
        unsafe { ndef_lower_i32(pie, name, off, target) }
    };

    changed += lower_i32("MIN_SUPPLY_USE_SANITY_CAP", OFF_NDEF_MIN_SUPPLY_SANITY, 20);              // 100 -> 20
    changed += raise_i32("WANTED_UNITS_MANPOWER_DIVISOR", OFF_NDEF_WANTED_MP_DIVISOR, 30_000);      // 21000 -> 30000
    changed += raise_fp64("WANTED_UNITS_WEIGHT_FACTORIES", OFF_NDEF_WANTED_W_FACTORIES, 55_000);    // 0.45 -> 0.55
    changed += lower_fp64("WANTED_UNITS_WEIGHT_MANPOWER", OFF_NDEF_WANTED_W_MANPOWER, 20_000);      // 0.30 -> 0.20
    changed += lower_i32("WANTED_UNITS_MAX_WANTED_CAP", OFF_NDEF_WANTED_MAX_CAP, 320);              // 500 -> 320
    changed += lower_i32("REMOVE_OBSOLETE_TEMPLATE_DAYS", OFF_NDEF_RM_OBSOLETE_TMPL_D, 60);         // 180 -> 60
    changed += lower_i32("DAYS_BETWEEN_CHECK_BEST_TEMPLATE", OFF_NDEF_CHECK_BEST_TMPL_D, 2);        // 7 -> 2

    log_line(&format!(
        "[hoi4-rust-accel] AI Division Cap active: {}/7 anti-spam/template defines tuned + CalcWantedUnits hook",
        changed
    ));
}

unsafe extern "C" fn hook_calc_wanted_units(ai_ptr: *mut u8, out_debug: *mut u8) -> i32 {
    let orig: CalcWantedUnitsFn =
        unsafe { std::mem::transmute(ORIG_CALC_WANTED_UNITS.load(Ordering::Relaxed)) };
    let wanted = unsafe { orig(ai_ptr, out_debug) };
    let pie = PIE_BASE.load(Ordering::Relaxed);
    if wanted <= 8 || ai_ptr.is_null() || pie == 0 {
        return wanted;
    }

    let country = unsafe { get_country_from_ai(ai_ptr) };
    if country.is_null() {
        return wanted;
    }
    let has_human: CountryHasHumanFn =
        unsafe { std::mem::transmute(pie + OFF_COUNTRY_HAS_HUMAN) };
    if unsafe { has_human(country) } != 0 {
        return wanted;
    }

    let constr = unsafe { *(country.add(OFF_COUNTRY_CONSTR_PTR) as *const *const u8) };
    if constr.is_null() {
        return wanted;
    }
    // Verified inside CalcWantedUnits @ 0x82d62f: total factories stored as CFixedPoint64 (x100,000)
    let raw_fac = unsafe { *(constr.add(0x2d0) as *const i64) };
    if !(0..=500_000_000).contains(&raw_fac) {
        return wanted;
    }
    let total_fac = (raw_fac / 100_000) as i32;
    let is_major = unsafe { *country.add(OFF_COUNTRY_IS_MAJOR) } != 0;
    let diplo = unsafe { *(country.add(OFF_COUNTRY_DIPLO_PTR) as *const *const u8) };
    let at_war = if !diplo.is_null() {
        let is_at_war: DiploIsAtWarFn = unsafe { std::mem::transmute(pie + OFF_DIPLO_IS_AT_WAR) };
        unsafe { is_at_war(diplo, 0) != 0 }
    } else {
        false
    };

    let cap = if is_major {
        if at_war {
            (total_fac.saturating_mul(2).saturating_add(24)).clamp(24, 320)
        } else {
            ((total_fac.saturating_mul(3) / 2).saturating_add(16)).clamp(18, 220)
        }
    } else if at_war {
        ((total_fac.saturating_mul(3) / 2).saturating_add(10)).clamp(10, 120)
    } else {
        (total_fac.saturating_add(6)).clamp(6, 70)
    };

    if wanted > cap {
        AI_DIV_CAP_CLAMPS.fetch_add(1, Ordering::Relaxed);
        return cap;
    }
    wanted
}

// ============================================================================
// v1.6 Module 23: Anti-Waterworld, Convoy Defense & Garrison/Expeditionary Hygiene
// Curbs suicidal ocean troop-shuffling through hostile fleets, strengthens convoy
// escort fuel/threat/avoidance thresholds, and trims bloated garrisons/expeditionaries.
// All 17 NDefines::NAI verified active in v1.20.x .text with assembly-checked polarity.
// ============================================================================
unsafe fn apply_ai_anti_waterworld_once(pie: usize) {
    if AI_ANTI_WATERWORLD_APPLIED
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    let mut changed = 0usize;
    let raise_fp64 = |name: &str, off: usize, target: i64| -> usize {
        unsafe { ndef_raise_fp64(pie, name, off, target, true) }
    };
    let lower_fp64 = |name: &str, off: usize, target: i64| -> usize {
        unsafe { ndef_lower_fp64(pie, name, off, target) }
    };
    let raise_i32 = |name: &str, off: usize, target: i32| -> usize {
        unsafe { ndef_raise_i32(pie, name, off, target, true) }
    };
    let lower_i32 = |name: &str, off: usize, target: i32| -> usize {
        unsafe { ndef_lower_i32(pie, name, off, target) }
    };

    changed += raise_fp64("CONVOY_NEED_SAFETY_BUFFER", OFF_NDEF_CONVOY_SAFETY_BUF, 155_000);          // 1.30 -> 1.55
    changed += raise_i32("CONVOY_DEFICIT_BUILD_BOOST_MAX", OFF_NDEF_CONVOY_DEFICIT_MAX, 220);         // 150 -> 220
    changed += raise_i32("REGION_THREAT_PER_SUNK_CONVOY", OFF_NDEF_THREAT_SUNK_CONVOY, 45);           // 25 -> 45
    changed += lower_i32("REGION_THREAT_LEVEL_TO_AVOID_REGION", OFF_NDEF_THREAT_AVOID_REG, 150);      // 250 -> 150
    changed += lower_i32("REGION_THREAT_LEVEL_TO_BLOCK_REGION", OFF_NDEF_THREAT_BLOCK_REG, 1200);     // 2500 -> 1200
    changed += raise_fp64("AI_CONVOY_DEFENSE_FUEL_RATIO", OFF_NDEF_CONVOY_DEF_FUEL, 25_000);          // 0.15 -> 0.25
    changed += lower_fp64("CONVOY_DANGER_FOR_MAX_IMPORTANCE", OFF_NDEF_CONVOY_DANGER_MAX, 25_000_000);// 400 -> 250
    changed += raise_fp64("TRANSFER_DANGER_HOSTILE_SHIPS", OFF_NDEF_XFER_DANGER_SHIPS, 9_000_000);    // 50 -> 90
    changed += unsafe {
        ndef_raise_fp64(pie, "NAVAL_TRANSFER_AIR_IMPORTANCE", OFF_NDEF_NAVAL_XFER_AIR_IMP, 150_000, false) // 0.0 -> 1.5
    };
    changed += raise_i32("ESTIMATED_CONVOYS_PER_DIVISION", OFF_NDEF_EST_CONVOYS_DIV, 9);              // 6 -> 9
    changed += lower_fp64("MAX_DISTANCE_NAVAL_INVASION", OFF_NDEF_MAX_DIST_NAVAL_INV, 14_000_000);    // 200 -> 140
    changed += lower_i32("AREA_DEFENSE_MINCAP_MAX_CAPITAL_DEFENSE", OFF_NDEF_AREA_CAP_MAX, 24);       // 100 -> 24
    changed += lower_i32("AREA_DEFENSE_MINCAP_MAX_HOME_AREA", OFF_NDEF_AREA_HOME_MAX, 6);             // 10 -> 6
    changed += raise_fp64("STATE_CONTROL_FOR_AREA_DEFENSE", OFF_NDEF_STATE_CTRL_AREA, 65_000);        // 0.40 -> 0.65
    changed += lower_fp64("MAX_UNITS_FACTOR_AREA_ORDER", OFF_NDEF_MAX_UNITS_AREA, 55_000);            // 0.75 -> 0.55
    changed += raise_i32("NUM_DAYS_TO_PULL_EXPEDITIONARIES_BACK", OFF_NDEF_EXPED_PULL_DAYS, 30);      // 14 -> 30
    changed += lower_fp64("MAX_REQUEST_EXPEDITIONARIES_ARMY_RATIO", OFF_NDEF_EXPED_MAX_RATIO, 20_000);// 0.30 -> 0.20

    log_line(&format!(
        "[hoi4-rust-accel] AI Anti-Waterworld active: {}/17 convoy/ASW/transfer/garrison defines tuned (auto_resolved={}, fallback={})",
        changed,
        NDEF_AUTO_RESOLVED.load(Ordering::Relaxed),
        NDEF_FALLBACK_USED.load(Ordering::Relaxed),
    ));
}

// ============================================================================
// v1.7 Module 24: Year-, Tech- & Industry-Scaled AI Division Templates (Zero Cheats)
// Hooks PickTargetEntry (0x77f600) — the single funnel used by the AI template
// designer, production demand, deployment/field upgrade & XP priority — and serves
// immutable pre-built CAITemplateEntry targets tailored to exact calendar year,
// factory capacity, and verified unlocked CSubUnits (100% mod-safe, MP-safe).
// ============================================================================
unsafe fn lookup_valid_subunit_lin(pie: usize, db: *const u8, name: &[u8], slot_kind: i32) -> (i32, *const u8) {
    let tok = unsafe { resolve_token_lin(pie, name) };
    if tok <= 0 || db.is_null() {
        return (-1, std::ptr::null());
    }
    let db_get: SubUnitDbGetFn = unsafe { std::mem::transmute(pie + OFF_SUBUNIT_DB_GET) };
    let valid_slot: SubUnitValidSlotFn = unsafe { std::mem::transmute(pie + OFF_SUBUNIT_IS_VALID_SLOT) };
    let sub = unsafe { db_get(db, tok) };
    if sub.is_null() || unsafe { *sub.add(OFF_SUBUNIT_IS_ACTIVE) } == 0 {
        return (-1, std::ptr::null());
    }
    if unsafe { valid_slot(sub, slot_kind) } == 0 {
        return (-1, std::ptr::null());
    }
    (tok, sub)
}

unsafe fn build_synth_template_lin(
    pie: usize,
    db: *const u8,
    slot_idx: usize,
    name: &[u8],
    reinforce_prio: i32,
    regs: &[(&[u8], i32)],
    sups: &[&[u8]],
    reg_sups: &[&[u8]],
) -> bool {
    let mut r_cnt = 0usize;
    let mut r_pairs = [[0i32; 2]; 8];
    for &(rname, count) in regs {
        if r_cnt >= 8 {
            break;
        }
        let (tok, _) = unsafe { lookup_valid_subunit_lin(pie, db, rname, 0) };
        if tok <= 0 {
            return false; // Required line battalion missing in this mod -> disable this tier cleanly
        }
        r_pairs[r_cnt] = [tok, count];
        r_cnt += 1;
    }
    if r_cnt == 0 {
        return false;
    }

    let mut s_cnt = 0usize;
    let mut s_pairs = [[0i32; 2]; 8];
    for &sname in sups {
        if s_cnt >= 5 {
            break;
        }
        let (tok, _) = unsafe { lookup_valid_subunit_lin(pie, db, sname, 1) };
        if tok > 0 {
            s_pairs[s_cnt] = [tok, 1];
            s_cnt += 1;
        }
    }

    let mut rs_cnt = 0usize;
    let mut rs_pairs = [[0i32; 2]; 8];
    for &rsname in reg_sups {
        if rs_cnt >= 4 {
            break;
        }
        let (tok, _) = unsafe { lookup_valid_subunit_lin(pie, db, rsname, 2) };
        if tok > 0 {
            rs_pairs[rs_cnt] = [tok, 1];
            rs_cnt += 1;
        }
    }

    let op_new: OpNewFn = unsafe { std::mem::transmute(pie + OFF_OP_NEW_PLT) };
    let ctor: CaiTplCtorFn = unsafe { std::mem::transmute(pie + OFF_CAITPL_CTOR) };
    let mem = unsafe { op_new(CAITPL_SIZE) };
    if mem.is_null() {
        return false;
    }
    unsafe { std::ptr::write_bytes(mem, 0, CAITPL_SIZE) };

    let mut cs = LinCString {
        ptr: std::ptr::null(),
        len: name.len().min(15),
        sso: [0u8; 16],
        hash: 0,
        _pad: 0,
    };
    cs.sso[..cs.len].copy_from_slice(&name[..cs.len]);
    cs.ptr = cs.sso.as_ptr();
    unsafe { ctor(mem, &cs, slot_idx as i32) };

    unsafe {
        let pairs_base = std::ptr::addr_of_mut!(STPL_PAIRS);
        (*pairs_base)[slot_idx][0] = r_pairs;
        (*pairs_base)[slot_idx][1] = s_pairs;
        (*pairs_base)[slot_idx][2] = rs_pairs;

        // Wire immutable read-only CVector<(i32, i32)> fields (+0x48 reg, +0x60 sup, +0x78 regsup)
        let r_ptr = (*pairs_base)[slot_idx][0].as_ptr();
        *(mem.add(0x48) as *mut *const [i32; 2]) = r_ptr;
        *(mem.add(0x50) as *mut i32) = r_cnt as i32;
        *(mem.add(0x54) as *mut i32) = r_cnt as i32;

        if s_cnt > 0 {
            let s_ptr = (*pairs_base)[slot_idx][1].as_ptr();
            *(mem.add(0x60) as *mut *const [i32; 2]) = s_ptr;
            *(mem.add(0x68) as *mut i32) = s_cnt as i32;
            *(mem.add(0x6c) as *mut i32) = s_cnt as i32;
        }
        if rs_cnt > 0 {
            let rs_ptr = (*pairs_base)[slot_idx][2].as_ptr();
            *(mem.add(0x78) as *mut *const [i32; 2]) = rs_ptr;
            *(mem.add(0x80) as *mut i32) = rs_cnt as i32;
            *(mem.add(0x84) as *mut i32) = rs_cnt as i32;
        }

        *(mem.add(0x90) as *mut i32) = reinforce_prio;
        *(mem.add(0x94) as *mut i32) = -1; // preserve country's own icon
        *(mem.add(0x98) as *mut usize) = 0; // preserve country's historical division names group
        *mem.add(0xa0) = 0; // no replace_with chain; year/tech selector switches automatically
    }

    STPL_PTRS[slot_idx].store(mem as usize, Ordering::Release);
    true
}

unsafe fn apply_ai_smart_templates_once(pie: usize) {
    let db = unsafe { *((pie + OFF_SUBUNIT_DB_PTR) as *const *const u8) };
    if db.is_null() || unsafe { *(db.add(0x4c) as *const i32) } <= 1 {
        return; // Wait until CSubUnitDatabase finishes loading
    }
    if AI_SMART_TEMPLATES_APPLIED
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return;
    }

    let mut def_changed = 0usize;
    def_changed += unsafe { ndef_lower_i32(pie, "AI_UPDATE_ROLES_FREQUENCY_HOURS", OFF_NDEF_UPDATE_ROLES_HRS, 24) };
    def_changed += unsafe { ndef_lower_fp64(pie, "DESIRE_USE_XP_TO_UNLOCK_ARMY_SPIRIT", OFF_NDEF_XP_ARMY_SPIRIT, 20_000) };

    if !unsafe { verify_sig(pie + OFF_CAITPL_CTOR, &SIG_CAITPL_CTOR) }
        || !unsafe { verify_sig(pie + OFF_SUBUNIT_IS_UNLOCKED, &SIG_SUBUNIT_IS_UNLOCKED) }
    {
        log_line(&format!(
            "[hoi4-rust-accel] AI Smart Templates: ctor/unlock sig mismatch (defines_tuned={}/2)",
            def_changed
        ));
        return;
    }

    TOK_STPL_ROLE_INF.store(unsafe { resolve_token_lin(pie, b"infantry") }, Ordering::Release);
    TOK_STPL_ROLE_ARM.store(unsafe { resolve_token_lin(pie, b"armor") }, Ordering::Release);
    TOK_STPL_ROLE_MOT.store(unsafe { resolve_token_lin(pie, b"motorized") }, Ordering::Release);
    TOK_STPL_ROLE_MOBILE.store(unsafe { resolve_token_lin(pie, b"mobile") }, Ordering::Release);
    TOK_STPL_ROLE_MECH.store(unsafe { resolve_token_lin(pie, b"mechanized") }, Ordering::Release);
    TOK_STPL_ROLE_MECH_ASSAULT.store(unsafe { resolve_token_lin(pie, b"mechanized_assault") }, Ordering::Release);
    TOK_STPL_ROLE_MTN.store(unsafe { resolve_token_lin(pie, b"mountaineers") }, Ordering::Release);
    TOK_STPL_ROLE_MAR.store(unsafe { resolve_token_lin(pie, b"marines") }, Ordering::Release);
    TOK_STPL_ROLE_GAR.store(unsafe { resolve_token_lin(pie, b"garrison") }, Ordering::Release);

    let (t_inf, _) = unsafe { lookup_valid_subunit_lin(pie, db, b"infantry", 0) };
    let (_, p_art) = unsafe { lookup_valid_subunit_lin(pie, db, b"artillery_brigade", 0) };
    let (_, p_at) = unsafe { lookup_valid_subunit_lin(pie, db, b"anti_tank_brigade", 0) };
    let (t_lt, p_lt) = unsafe { lookup_valid_subunit_lin(pie, db, b"light_armor", 0) };
    let (t_med, p_med) = unsafe { lookup_valid_subunit_lin(pie, db, b"medium_armor", 0) };
    let (t_hvy, _) = unsafe { lookup_valid_subunit_lin(pie, db, b"heavy_armor", 0) };
    let (t_mod, p_mod) = unsafe { lookup_valid_subunit_lin(pie, db, b"modern_armor", 0) };
    let (t_mot, p_mot) = unsafe { lookup_valid_subunit_lin(pie, db, b"motorized", 0) };
    let (t_mech, p_mech) = unsafe { lookup_valid_subunit_lin(pie, db, b"mechanized", 0) };
    let (_, p_mart) = unsafe { lookup_valid_subunit_lin(pie, db, b"mot_artillery_brigade", 0) };
    let (t_mtn, p_mtn) = unsafe { lookup_valid_subunit_lin(pie, db, b"mountaineers", 0) };
    let (t_mar, p_mar) = unsafe { lookup_valid_subunit_lin(pie, db, b"marine", 0) };

    TOK_SUB_INF.store(t_inf, Ordering::Release);
    TOK_SUB_LIGHT_ARM.store(t_lt, Ordering::Release);
    TOK_SUB_MED_ARM.store(t_med, Ordering::Release);
    TOK_SUB_HEAVY_ARM.store(t_hvy, Ordering::Release);
    TOK_SUB_MOD_ARM.store(t_mod, Ordering::Release);
    TOK_SUB_MOT.store(t_mot, Ordering::Release);
    TOK_SUB_MECH.store(t_mech, Ordering::Release);
    TOK_SUB_MTN.store(t_mtn, Ordering::Release);
    TOK_SUB_MAR.store(t_mar, Ordering::Release);

    SUB_PTR_ART_BRIG.store(p_art as usize, Ordering::Release);
    SUB_PTR_AT_BRIG.store(p_at as usize, Ordering::Release);
    SUB_PTR_LIGHT_ARM.store(p_lt as usize, Ordering::Release);
    SUB_PTR_MED_ARM.store(p_med as usize, Ordering::Release);
    SUB_PTR_MOD_ARM.store(p_mod as usize, Ordering::Release);
    SUB_PTR_MOT.store(p_mot as usize, Ordering::Release);
    SUB_PTR_MECH.store(p_mech as usize, Ordering::Release);
    SUB_PTR_MOT_ART.store(p_mart as usize, Ordering::Release);
    SUB_PTR_MTN.store(p_mtn as usize, Ordering::Release);
    SUB_PTR_MAR.store(p_mar as usize, Ordering::Release);

    let sup_inf_full: &[&[u8]] = &[b"engineer", b"artillery", b"anti_air", b"anti_tank", b"logistics_company"];
    let rsup_inf_full: &[&[u8]] = &[b"anti_air_battery", b"anti_tank_battery", b"fire_support"];
    let sup_arm_early: &[&[u8]] = &[b"engineer", b"logistics_company", b"artillery", b"anti_air", b"mot_recon"];
    let sup_arm_late: &[&[u8]] = &[b"engineer", b"logistics_company", b"anti_air", b"maintenance_company", b"signal_company"];
    let rsup_mob: &[&[u8]] = &[b"anti_air_battery", b"mot_fire_support"];
    let sup_spec: &[&[u8]] = &[b"engineer", b"artillery", b"anti_air", b"logistics_company", b"recon"];
    let rsup_spec: &[&[u8]] = &[b"anti_air_battery", b"fire_support"];

    let mut built = 0usize;
    unsafe {
        if build_synth_template_lin(pie, db, STPL_INF_MINOR, b"acc_inf_min", 1, &[(b"infantry", 9)], &[b"engineer", b"artillery", b"anti_air"], &[b"anti_air_battery"]) { built += 1; }
        if build_synth_template_lin(pie, db, STPL_INF_36, b"acc_inf_36", 1, &[(b"infantry", 9)], &[b"engineer", b"artillery", b"anti_air", b"recon"], &[b"fire_support"]) { built += 1; }
        if build_synth_template_lin(pie, db, STPL_INF_39, b"acc_inf_39", 1, &[(b"infantry", 9), (b"artillery_brigade", 1)], sup_inf_full, rsup_inf_full) { built += 1; }
        if build_synth_template_lin(pie, db, STPL_INF_41, b"acc_inf_41", 1, &[(b"infantry", 9), (b"artillery_brigade", 2)], sup_inf_full, rsup_inf_full) { built += 1; }
        if build_synth_template_lin(pie, db, STPL_INF_43, b"acc_inf_43", 1, &[(b"infantry", 9), (b"artillery_brigade", 2), (b"anti_tank_brigade", 1)], sup_inf_full, rsup_inf_full) { built += 1; }

        if build_synth_template_lin(pie, db, STPL_ARM_LIGHT, b"acc_arm_lt", 2, &[(b"light_armor", 5), (b"motorized", 5)], sup_arm_early, rsup_mob) { built += 1; }
        if build_synth_template_lin(pie, db, STPL_ARM_MED39, b"acc_arm_m39", 2, &[(b"medium_armor", 7), (b"motorized", 8)], sup_arm_early, rsup_mob) { built += 1; }
        if build_synth_template_lin(pie, db, STPL_ARM_MED41, b"acc_arm_m41", 2, &[(b"medium_armor", 9), (b"motorized", 8)], sup_arm_late, rsup_mob) { built += 1; }
        if build_synth_template_lin(pie, db, STPL_ARM_MECH42, b"acc_arm_mch", 2, &[(b"medium_armor", 9), (b"mechanized", 9)], sup_arm_late, rsup_mob) { built += 1; }
        if build_synth_template_lin(pie, db, STPL_ARM_MOD45, b"acc_arm_mod", 2, &[(b"modern_armor", 9), (b"mechanized", 9)], sup_arm_late, rsup_mob) { built += 1; }

        if build_synth_template_lin(pie, db, STPL_MOT_BASIC, b"acc_mot_bas", 1, &[(b"motorized", 10)], sup_arm_early, rsup_mob) { built += 1; }
        if build_synth_template_lin(pie, db, STPL_MOT_39, b"acc_mot_39", 1, &[(b"motorized", 9), (b"mot_artillery_brigade", 2)], sup_arm_early, rsup_mob) { built += 1; }
        if build_synth_template_lin(pie, db, STPL_MECH_BASIC, b"acc_mch_bas", 1, &[(b"mechanized", 12)], &[b"engineer", b"artillery", b"anti_air", b"logistics_company", b"signal_company"], rsup_mob) { built += 1; }
        if build_synth_template_lin(pie, db, STPL_MECH_42, b"acc_mch_42", 1, &[(b"mechanized", 12), (b"mot_artillery_brigade", 2)], &[b"engineer", b"artillery", b"anti_air", b"logistics_company", b"signal_company"], rsup_mob) { built += 1; }

        if build_synth_template_lin(pie, db, STPL_MTN_18, b"acc_mtn_18", 2, &[(b"mountaineers", 9)], sup_spec, rsup_spec) { built += 1; }
        if build_synth_template_lin(pie, db, STPL_MTN_25, b"acc_mtn_25", 2, &[(b"mountaineers", 8), (b"artillery_brigade", 3)], sup_spec, rsup_spec) { built += 1; }
        if build_synth_template_lin(pie, db, STPL_MAR_18, b"acc_mar_18", 2, &[(b"marine", 9)], sup_spec, rsup_spec) { built += 1; }
        if build_synth_template_lin(pie, db, STPL_MAR_30, b"acc_mar_30", 2, &[(b"marine", 12), (b"artillery_brigade", 2)], sup_spec, rsup_spec) { built += 1; }

        if build_synth_template_lin(pie, db, STPL_GAR_12, b"acc_gar_12", 0, &[(b"infantry", 6)], &[b"engineer", b"artillery"], &[]) { built += 1; }
    }

    if built > 0 {
        SMART_TEMPLATES_READY.store(true, Ordering::Release);
    }
    log_line(&format!(
        "[hoi4-rust-accel] AI Smart Templates active: {}/{} year/tech/industry meta templates built + {}/2 XP/role defines tuned",
        built, STPL_COUNT, def_changed
    ));
}

#[inline(always)]
unsafe fn orig_entry_has_any_reg(entry: *const u8, allowed: &[i32]) -> bool {
    let len = unsafe { *(entry.add(0x54) as *const i32) };
    let data = unsafe { *(entry.add(0x48) as *const *const [i32; 2]) };
    if data.is_null() || len <= 0 || len > 32 {
        return false;
    }
    for i in 0..(len as usize) {
        let tok = unsafe { (*data.add(i))[0] };
        if tok > 0 && allowed.contains(&tok) {
            return true;
        }
    }
    false
}

#[inline(always)]
unsafe fn is_sub_unlocked_lin(pie: usize, sub_atomic: &AtomicUsize, tag: *const u32) -> bool {
    let sub = sub_atomic.load(Ordering::Relaxed) as *const u8;
    if sub.is_null() {
        return false;
    }
    let check: SubUnitUnlockedFn = unsafe { std::mem::transmute(pie + OFF_SUBUNIT_IS_UNLOCKED) };
    unsafe { check(sub, tag) != 0 }
}

unsafe extern "C" fn hook_pick_target_entry(
    designer: *mut u8,
    role_entry: *const u8,
    country_templates: *const u8,
    flags: *const u8,
) -> *mut u8 {
    let orig: PickTargetEntryFn =
        unsafe { std::mem::transmute(ORIG_PICK_TARGET_ENTRY.load(Ordering::Relaxed)) };
    let orig_entry = unsafe { orig(designer, role_entry, country_templates, flags) };
    if orig_entry.is_null()
        || designer.is_null()
        || role_entry.is_null()
        || !SMART_TEMPLATES_READY.load(Ordering::Acquire)
    {
        return orig_entry;
    }
    let pie = PIE_BASE.load(Ordering::Relaxed);
    if pie == 0 {
        return orig_entry;
    }

    let owner = unsafe { *(designer.add(0x08) as *const *mut u8) };
    if owner.is_null() {
        return orig_entry;
    }
    let owner_vt = unsafe { *(owner as *const *const usize) };
    if owner_vt.is_null() {
        return orig_entry;
    }
    let get_base_ai: BaseAiResolveFn = unsafe { std::mem::transmute(*owner_vt.add(0x10 / 8)) };
    let base_ai = unsafe { get_base_ai(owner) };
    if base_ai.is_null() {
        return orig_entry;
    }
    let get_tag: BaseAiGetTagFn = unsafe { std::mem::transmute(pie + OFF_BASE_AI_GET_TAG) };
    let tag = unsafe { get_tag(base_ai) };
    if tag.is_null() || unsafe { *tag } == 0 {
        return orig_entry;
    }
    let get_country: BaseAiResolveFn = unsafe { std::mem::transmute(pie + OFF_BASE_AI_GET_COUNTRY) };
    let country = unsafe { get_country(base_ai) };
    if country.is_null() {
        return orig_entry;
    }
    let has_human: CountryHasHumanFn =
        unsafe { std::mem::transmute(pie + OFF_COUNTRY_HAS_HUMAN) };
    if unsafe { has_human(country) } != 0 {
        return orig_entry;
    }

    let gs = unsafe { *((pie + OFF_GAMESTATE_PTR) as *const *const u8) };
    if gs.is_null() {
        return orig_entry;
    }
    let raw_date = unsafe { *(gs.add(OFF_GS_CDATE_HOURS) as *const i32) };
    let year = (raw_date.wrapping_sub(0x029c55c0) as u32) / 8760;
    if !(1930..=1960).contains(&year) {
        return orig_entry;
    }

    let constr = unsafe { *(country.add(OFF_COUNTRY_CONSTR_PTR) as *const *const u8) };
    if constr.is_null() {
        return orig_entry;
    }
    let raw_fac = unsafe { *(constr.add(0x2d0) as *const i64) };
    if !(0..=500_000_000).contains(&raw_fac) {
        return orig_entry;
    }
    let total_fac = (raw_fac / 100_000) as i32;

    let role_tok = unsafe { *(role_entry.add(0x3c) as *const i32) };
    let tier: Option<usize> = if role_tok == TOK_STPL_ROLE_INF.load(Ordering::Relaxed) {
        let t_inf = TOK_SUB_INF.load(Ordering::Relaxed);
        if t_inf > 0 && unsafe { orig_entry_has_any_reg(orig_entry, &[t_inf]) } {
            let has_art = unsafe { is_sub_unlocked_lin(pie, &SUB_PTR_ART_BRIG, tag) };
            let has_at = unsafe { is_sub_unlocked_lin(pie, &SUB_PTR_AT_BRIG, tag) };
            if total_fac < 12 {
                Some(STPL_INF_MINOR)
            } else if year < 1939 || !has_art {
                Some(STPL_INF_36)
            } else if year >= 1943 && total_fac >= 70 && has_at {
                Some(STPL_INF_43)
            } else if (year >= 1941 && total_fac >= 30) || (year >= 1943 && total_fac >= 25) {
                Some(STPL_INF_41)
            } else {
                Some(STPL_INF_39)
            }
        } else {
            None
        }
    } else if role_tok == TOK_STPL_ROLE_ARM.load(Ordering::Relaxed) {
        let allowed = [
            TOK_SUB_LIGHT_ARM.load(Ordering::Relaxed),
            TOK_SUB_MED_ARM.load(Ordering::Relaxed),
            TOK_SUB_HEAVY_ARM.load(Ordering::Relaxed),
            TOK_SUB_MOD_ARM.load(Ordering::Relaxed),
        ];
        if unsafe { orig_entry_has_any_reg(orig_entry, &allowed) } {
            let has_mod = unsafe { is_sub_unlocked_lin(pie, &SUB_PTR_MOD_ARM, tag) };
            let has_med = unsafe { is_sub_unlocked_lin(pie, &SUB_PTR_MED_ARM, tag) };
            let has_lt = unsafe { is_sub_unlocked_lin(pie, &SUB_PTR_LIGHT_ARM, tag) };
            let has_mot = unsafe { is_sub_unlocked_lin(pie, &SUB_PTR_MOT, tag) };
            let has_mech = unsafe { is_sub_unlocked_lin(pie, &SUB_PTR_MECH, tag) };
            if has_mod && has_mech {
                Some(STPL_ARM_MOD45)
            } else if has_med && has_mech && year >= 1941 && total_fac >= 45 {
                Some(STPL_ARM_MECH42)
            } else if has_med && has_mot && year >= 1941 && total_fac >= 45 {
                Some(STPL_ARM_MED41)
            } else if has_med && has_mot {
                Some(STPL_ARM_MED39)
            } else if has_lt && has_mot {
                Some(STPL_ARM_LIGHT)
            } else {
                None
            }
        } else {
            None
        }
    } else if role_tok == TOK_STPL_ROLE_MOT.load(Ordering::Relaxed)
        || role_tok == TOK_STPL_ROLE_MOBILE.load(Ordering::Relaxed)
    {
        let allowed = [
            TOK_SUB_MOT.load(Ordering::Relaxed),
            TOK_SUB_MECH.load(Ordering::Relaxed),
        ];
        if unsafe { orig_entry_has_any_reg(orig_entry, &allowed) } {
            let has_mech = unsafe { is_sub_unlocked_lin(pie, &SUB_PTR_MECH, tag) };
            let has_mot = unsafe { is_sub_unlocked_lin(pie, &SUB_PTR_MOT, tag) };
            let has_mart = unsafe { is_sub_unlocked_lin(pie, &SUB_PTR_MOT_ART, tag) };
            if has_mech && year >= 1942 && total_fac >= 40 {
                Some(if has_mart { STPL_MECH_42 } else { STPL_MECH_BASIC })
            } else if has_mot {
                Some(if year >= 1939 && total_fac >= 20 && has_mart { STPL_MOT_39 } else { STPL_MOT_BASIC })
            } else {
                None
            }
        } else {
            None
        }
    } else if role_tok == TOK_STPL_ROLE_MECH.load(Ordering::Relaxed)
        || role_tok == TOK_STPL_ROLE_MECH_ASSAULT.load(Ordering::Relaxed)
    {
        let allowed = [
            TOK_SUB_MECH.load(Ordering::Relaxed),
            TOK_SUB_MOT.load(Ordering::Relaxed),
        ];
        if unsafe { orig_entry_has_any_reg(orig_entry, &allowed) } {
            let has_mech = unsafe { is_sub_unlocked_lin(pie, &SUB_PTR_MECH, tag) };
            let has_mot = unsafe { is_sub_unlocked_lin(pie, &SUB_PTR_MOT, tag) };
            let has_mart = unsafe { is_sub_unlocked_lin(pie, &SUB_PTR_MOT_ART, tag) };
            if has_mech {
                Some(if total_fac >= 30 && has_mart { STPL_MECH_42 } else { STPL_MECH_BASIC })
            } else if has_mot && year >= 1939 && total_fac >= 20 && has_mart {
                Some(STPL_MOT_39)
            } else {
                None
            }
        } else {
            None
        }
    } else if role_tok == TOK_STPL_ROLE_MTN.load(Ordering::Relaxed) {
        let t_mtn = TOK_SUB_MTN.load(Ordering::Relaxed);
        if t_mtn > 0
            && unsafe { orig_entry_has_any_reg(orig_entry, &[t_mtn]) }
            && unsafe { is_sub_unlocked_lin(pie, &SUB_PTR_MTN, tag) }
        {
            let has_art = unsafe { is_sub_unlocked_lin(pie, &SUB_PTR_ART_BRIG, tag) };
            Some(if year >= 1939 && total_fac >= 25 && has_art { STPL_MTN_25 } else { STPL_MTN_18 })
        } else {
            None
        }
    } else if role_tok == TOK_STPL_ROLE_MAR.load(Ordering::Relaxed) {
        let t_mar = TOK_SUB_MAR.load(Ordering::Relaxed);
        if t_mar > 0
            && unsafe { orig_entry_has_any_reg(orig_entry, &[t_mar]) }
            && unsafe { is_sub_unlocked_lin(pie, &SUB_PTR_MAR, tag) }
        {
            let has_art = unsafe { is_sub_unlocked_lin(pie, &SUB_PTR_ART_BRIG, tag) };
            Some(if year >= 1940 && total_fac >= 30 && has_art { STPL_MAR_30 } else { STPL_MAR_18 })
        } else {
            None
        }
    } else if role_tok == TOK_STPL_ROLE_GAR.load(Ordering::Relaxed) {
        let t_inf = TOK_SUB_INF.load(Ordering::Relaxed);
        if t_inf > 0 && unsafe { orig_entry_has_any_reg(orig_entry, &[t_inf]) } {
            Some(STPL_GAR_12)
        } else {
            None
        }
    } else {
        None
    };

    if let Some(idx) = tier {
        let synth = STPL_PTRS[idx].load(Ordering::Relaxed);
        if synth != 0 {
            AI_SMART_TEMPLATES_SERVED.fetch_add(1, Ordering::Relaxed);
            return synth as *mut u8;
        }
    }
    orig_entry
}

// ============================================================================
// v1.3 Module 16: Smart Armored & Mechanized AI (Zero Cheats, Industrial-Scaled)
// 1. Tunes 9 NDefines::NAI tank template/upgrade/XP weights so AI actually designs,
//    upgrades, and deploys modern armor instead of spamming 1945 pure infantry.
// 2. Hooks CAIStrategyStore::GetStrategyValue (vtable 0x434ea90+0x28) to scale
//    `role_ratio` (0x10) & `template_prio` (0x15) dynamically by military factory
//    count (>= 22 mils) and calendar year (>= 1938), mod-safely via CToken::FromString.
// ============================================================================
unsafe fn resolve_token_lin(pie: usize, name: &[u8]) -> i32 {
    let from_str: CTokenFromStringFn = unsafe { std::mem::transmute(pie + OFF_CTOKEN_FROM_STRING) };
    let sv = LinStrView {
        len: name.len() as u64,
        ptr: name.as_ptr(),
    };
    unsafe { from_str(&sv) }
}

unsafe fn apply_ai_smart_armor_once(pie: usize) {
    if AI_SMART_ARMOR_DEFINES_APPLIED
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    // Resolve mod-safe CToken IDs once on the main thread
    let t_arm = unsafe { resolve_token_lin(pie, b"armor") };
    let t_mech = unsafe { resolve_token_lin(pie, b"mechanized") };
    let t_inf = unsafe { resolve_token_lin(pie, b"infantry") };
    if t_arm > 0 {
        TOK_ARMOR.store(t_arm, Ordering::Release);
    }
    if t_mech > 0 {
        TOK_MECHANIZED.store(t_mech, Ordering::Release);
    }
    if t_inf > 0 {
        TOK_INFANTRY.store(t_inf, Ordering::Release);
    }

    let mut changed = 0usize;
    let raise_fp64 = |name: &str, off: usize, target: i64| -> usize {
        unsafe { ndef_raise_fp64(pie, name, off, target, true) }
    };
    let raise_i32 = |name: &str, off: usize, target: i32| -> usize {
        unsafe { ndef_raise_i32(pie, name, off, target, true) }
    };
    let lower_i32 = |name: &str, off: usize, target: i32| -> usize {
        unsafe { ndef_lower_i32(pie, name, off, target) }
    };

    changed += raise_i32("UPGRADES_DEFICIT_LIMIT_DAYS", OFF_NDEF_UPG_DEFICIT_DAYS, 210);
    changed += raise_fp64("UPGRADE_PERCENTAGE_OF_FORCES", OFF_NDEF_UPG_PCT_FORCES, 50_000);
    changed += lower_i32("UPGRADE_DIVISION_RELUCTANCE", OFF_NDEF_UPG_DIV_RELUCT, 2);
    changed += lower_i32("DEFAULT_MODULE_VARIANT_CREATION_XP_CUTOFF_LAND", OFF_NDEF_VAR_XP_MOD_LAND, 20);
    changed += lower_i32("DEFAULT_LEGACY_VARIANT_CREATION_XP_CUTOFF_LAND", OFF_NDEF_VAR_XP_LEG_LAND, 20);
    changed += lower_i32("VARIANT_CREATION_XP_RESERVE_LAND", OFF_NDEF_VAR_XP_RES_LAND, 30);
    changed += raise_fp64("DESIRE_USE_XP_TO_UPGRADE_LAND_EQUIPMENT", OFF_NDEF_XP_UPG_LAND_EQ, 200_000);
    changed += raise_fp64("DESIRE_USE_XP_TO_UPDATE_LAND_TEMPLATE", OFF_NDEF_XP_UPD_LAND_TMPL, 400_000);
    changed += raise_fp64("ASSIGN_TANKS_TO_WAR_FRONT", OFF_NDEF_ASSIGN_TANKS_WAR, 1_000_000);

    log_line(&format!(
        "[hoi4-rust-accel] AI Smart Armor active: {}/9 tank/upgrade defines tuned | tokens(armor={}, mech={}, inf={})",
        changed, t_arm, t_mech, t_inf
    ));
}

unsafe extern "C" fn hook_get_strategy_value(
    store: *const u8,
    stype: i32,
    id: i32,
    target: i32,
) -> i32 {
    let orig: GetStrategyValueFn =
        unsafe { std::mem::transmute(ORIG_GET_STRATEGY_VALUE.load(Ordering::Relaxed)) };
    let val = unsafe { orig(store, stype, id, target) };

    // Ultra-fast exit for all non-role_ratio / non-template_prio / targeted queries
    if (stype != 0x10 && stype != 0x15) || target != 0 || store.is_null() {
        return val;
    }
    let t_arm = TOK_ARMOR.load(Ordering::Acquire);
    let t_mech = TOK_MECHANIZED.load(Ordering::Acquire);
    let t_inf = TOK_INFANTRY.load(Ordering::Acquire);
    if id != t_arm && id != t_mech && id != t_inf {
        return val;
    }

    let pie = PIE_BASE.load(Ordering::Relaxed);
    if pie == 0 {
        return val;
    }
    // Verify store is embedded inside CCountryAI (+0x68) before casting
    let ai_ptr = unsafe { store.sub(0x68) as *mut u8 };
    if unsafe { *(ai_ptr as *const usize) } != pie + OFF_COUNTRY_AI_VT {
        return val;
    }

    let gs = unsafe { *((pie + OFF_GAMESTATE_PTR) as *const *const u8) };
    if gs.is_null() {
        return val;
    }
    let raw_date = unsafe { *(gs.add(OFF_GS_CDATE_HOURS) as *const i32) };
    let year = raw_date.wrapping_sub(0x029c55c0) / 8760;
    if year < 1938 {
        return val;
    }

    let country = unsafe { get_country_from_ai(ai_ptr) };
    if country.is_null() {
        return val;
    }
    let has_human: CountryHasHumanFn = unsafe { std::mem::transmute(pie + OFF_COUNTRY_HAS_HUMAN) };
    if unsafe { has_human(country) } != 0 {
        return val;
    }
    let constr = unsafe { *(country.add(OFF_COUNTRY_CONSTR_PTR) as *const *const u8) };
    if constr.is_null() {
        return val;
    }
    let total_fac = unsafe { *(constr.add(0x2d0) as *const i64) } / 100_000;
    let civ_fac = unsafe { *(constr.add(0x310) as *const i32) } as i64;
    let dock_fac = unsafe { *(constr.add(0x318) as *const i32) } as i64;
    let mil = total_fac - civ_fac - dock_fac;
    if mil < 22 {
        return val;
    }

    let mut delta: i32 = 0;
    if stype == 0x10 {
        // role_ratio
        if id == t_arm && val > -40 {
            delta = if mil >= 55 && year >= 1940 {
                30
            } else if mil >= 35 && year >= 1939 {
                22
            } else {
                14
            };
        } else if id == t_mech && mil >= 50 && year >= 1941 && val > -40 {
            delta = 12;
        } else if id == t_inf && mil >= 40 && year >= 1940 && val > 55 {
            delta = -15;
        }
    } else if stype == 0x15 {
        // template_prio
        if id == t_arm && val > -40 {
            delta = 40;
        } else if id == t_mech && mil >= 50 && year >= 1941 && val > -40 {
            delta = 25;
        }
    }

    if delta != 0 {
        AI_ARMOR_STRATEGY_BOOSTS.fetch_add(1, Ordering::Relaxed);
        val.saturating_add(delta)
    } else {
        val
    }
}

// ============================================================================
// v1.2 Module 16: Smart Peace Conference Anti-Bordergore
// Hooks CPeaceWinnerAi::CalcStateActionScore (0xeafef0) so AI strongly prefers
// contiguous states adjacent to its own territory or states already claimed
// earlier in the same peace conference (3x..5x), and avoids inland enclaves (-95%)
// and scattered coastal snipes (-75% until beachhead expands), while never
// penalizing a country's own cores!
// ============================================================================
unsafe fn adjust_peace_bordergore_score(
    pie: usize,
    conf: *const u8,
    taker: *const i32,
    negotiator: *const i32,
    state_id: i32,
    action_type: i32,
    score: i64,
) -> i64 {
    if score <= 0 || pie == 0 || conf.is_null() || taker.is_null() || state_id < 1 {
        return score;
    }
    let is_take = action_type == PEACE_ACT_TAKE_STATES || action_type == PEACE_ACT_GIVE_STATES;
    let is_puppet = action_type == PEACE_ACT_PUPPET;
    if !is_take && !is_puppet {
        return score;
    }
    let taker_tag = unsafe { *taker };
    if taker_tag <= 0 {
        return score;
    }
    let gs = unsafe { *((pie + OFF_GAMESTATE_PTR) as *const *const u8) };
    if gs.is_null() {
        return score;
    }
    let n_states = unsafe { *(gs.add(OFF_GS_STATES_LEN) as *const i32) };
    if state_id >= n_states {
        return score;
    }
    let states_arr = unsafe { *(gs.add(OFF_GS_STATES_DATA) as *const *const *const u8) };
    if states_arr.is_null() {
        return score;
    }
    let state = unsafe { *states_arr.add(state_id as usize) };
    if state.is_null() {
        return score;
    }

    // Never penalize a nation reclaiming its own core state (e.g. East Prussia / Alsace / Warsaw)
    let core_len = unsafe { *(state.add(OFF_STATE_CORES_LEN) as *const i32) };
    if core_len > 0 {
        let cores = unsafe { *(state.add(OFF_STATE_CORES_DATA) as *const *const i32) };
        if !cores.is_null() {
            let cap = (core_len as usize).min(64);
            for i in 0..cap {
                if unsafe { *cores.add(i) } == taker_tag {
                    return score;
                }
            }
        }
    }

    let state_data = unsafe { *(state.add(OFF_STATE_DATA_PTR) as *const *const u8) };
    if state_data.is_null() {
        return score;
    }
    let is_coastal = unsafe { *state_data.add(OFF_STATEDATA_IS_COASTAL) } != 0;
    let nb_len = unsafe { *(state_data.add(OFF_STATEDATA_NEIGHBORS_LEN) as *const i32) };
    let nb_ptr = unsafe { *(state_data.add(OFF_STATEDATA_NEIGHBORS_DATA) as *const *const i32) };
    let is_claimed: PeaceIsStateClaimedFn =
        unsafe { std::mem::transmute(pie + OFF_PEACE_IS_STATE_CLAIMED) };

    let neg_tag = if is_puppet && !negotiator.is_null() {
        let t = unsafe { *negotiator };
        if t > 0 && t != taker_tag { t } else { 0 }
    } else {
        0
    };

    let mut adj_taker: i32 = 0;
    let mut adj_overlord: i32 = 0;
    if nb_len > 0 && !nb_ptr.is_null() {
        let cap = (nb_len as usize).min(64);
        for i in 0..cap {
            let nb_id = unsafe { *nb_ptr.add(i) };
            if nb_id < 1 || nb_id >= n_states {
                continue;
            }
            let nb_state = unsafe { *states_arr.add(nb_id as usize) };
            if nb_state.is_null() {
                continue;
            }
            let nb_owner = unsafe { *(nb_state.add(OFF_STATE_OWNER_TAG) as *const i32) };
            if nb_owner == taker_tag || unsafe { is_claimed(conf, nb_id, taker) } != 0 {
                adj_taker += 1;
            } else if neg_tag > 0
                && (nb_owner == neg_tag || unsafe { is_claimed(conf, nb_id, negotiator) } != 0)
            {
                adj_overlord += 1;
            }
        }
    }

    const MAX_SAFE_SCORE: i64 = 1_000_000_000_000_000;
    let adjusted = if adj_taker >= 1 {
        // Contiguous to owned or already-claimed state: 3x (1 nb), 4x (2 nbs), 5x (3+ nbs)
        let mult = (2 + adj_taker.min(3)) as i64;
        if score < (MAX_SAFE_SCORE / mult) {
            score * mult
        } else {
            MAX_SAFE_SCORE
        }
    } else if is_puppet && adj_overlord >= 1 {
        // First puppet state next to its overlord: 2.5x
        if score < (MAX_SAFE_SCORE / 5) {
            (score * 5) / 2
        } else {
            MAX_SAFE_SCORE
        }
    } else if is_coastal {
        // Non-adjacent coastal foothold: 0.25x (strongly preferred over inland enclave on Turn 1,
        // then Turn 2+ contiguous beachhead expansion wins by 12x..20x!)
        (score / 4).max(1)
    } else {
        // Disconnected inland enclave: -95% penalty (still >= 1 as last-resort fallback)
        (score / 20).max(1)
    };

    PEACE_BORDERGORE_ADJUSTS.fetch_add(1, Ordering::Relaxed);
    adjusted
}

unsafe extern "C" fn hook_peace_calc_state_score(
    conf: *const u8,
    taker: *const i32,
    giver: *const i32,
    negotiator: *const i32,
    state_id: i32,
    action_type: i32,
    extra1: usize,
    extra2: usize,
    debug_str: usize,
) -> i64 {
    let orig: PeaceCalcStateScoreFn =
        unsafe { std::mem::transmute(ORIG_PEACE_CALC_STATE_SCORE.load(Ordering::Relaxed)) };
    let score = unsafe {
        orig(
            conf,
            taker,
            giver,
            negotiator,
            state_id,
            action_type,
            extra1,
            extra2,
            debug_str,
        )
    };
    let pie = PIE_BASE.load(Ordering::Relaxed);
    unsafe {
        adjust_peace_bordergore_score(pie, conf, taker, negotiator, state_id, action_type, score)
    }
}

unsafe fn apply_ai_smart_peace_once(pie: usize) {
    if AI_SMART_PEACE_DEFINES_APPLIED
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    let mut changed = 0usize;
    unsafe {
        changed += ndef_lower_i32(pie, "PEACE_BID_FOLD_TURNS_AGAINST_OTHER_AI", OFF_NDEF_PEACE_FOLD_TURNS, 1);
        changed += ndef_raise_fp64(pie, "PEACE_BID_CONTEST_TIE_BREAKER_INFLUENCE_DISTANCE", OFF_NDEF_PEACE_TIE_DIST, 400_000, true);
    }
    log_line(&format!(
        "[hoi4-rust-accel] AI Smart Peace active: contiguous border scoring (3x..5x / -95% inland enclaves) + {}/2 peace defines tuned",
        changed
    ));
}

// ============================================================================
// v1.0 Module 14: Dormant Peaceful Minor AI Hourly Throttling
// Staggers CCountryAI hourly passes (1 in 4 non-midnight hours) strictly for
// peaceful, <12-state, non-human, non-major AI minors while preserving exact
// CAICore countdown timers (+0x10, +0x14).
// ============================================================================
#[inline(always)]
unsafe fn get_country_from_ai(self_ptr: *mut u8) -> *mut u8 {
    if self_ptr.is_null() {
        return std::ptr::null_mut();
    }
    let owner = unsafe { *(self_ptr.add(0x08) as *const *mut u8) };
    if owner.is_null() {
        return std::ptr::null_mut();
    }
    let owner_vt = unsafe { *(owner as *const *const usize) };
    if owner_vt.is_null() {
        return std::ptr::null_mut();
    }
    let access_fn: OwnerAccessCountryFn = unsafe { std::mem::transmute(*owner_vt.add(0x58 / 8)) };
    unsafe { access_fn(owner) }
}

unsafe extern "C" fn hook_country_ai_pass1(self_ptr: *mut u8, arg1: usize, arg2: usize) {
    let orig: CountryAiPassFn =
        unsafe { std::mem::transmute(ORIG_COUNTRY_AI_PASS1.load(Ordering::Relaxed)) };
    let pie = PIE_BASE.load(Ordering::Relaxed);

    if pie != 0 && !self_ptr.is_null() && unsafe { *self_ptr.add(0x60) } != 0 {
        let country = unsafe { get_country_from_ai(self_ptr) };
        if !country.is_null() {
            let tag_id = unsafe { *(country.add(OFF_COUNTRY_TAG_ID) as *const u32) };
            let bit_idx = (tag_id as usize) & 511;
            let word_idx = bit_idx >> 6;
            let bit_mask = 1u64 << (bit_idx & 63);

            let num_states = unsafe { *(country.add(OFF_COUNTRY_NUM_STATES) as *const i32) };
            let is_major = unsafe { *country.add(OFF_COUNTRY_IS_MAJOR) };
            let gs = unsafe { *((pie + OFF_GAMESTATE_PTR) as *const *const u8) };

            let mut throttle = false;
            if (1..12).contains(&num_states) && is_major == 0 && !gs.is_null() {
                let raw_date = unsafe { *(gs.add(OFF_GS_CDATE_HOURS) as *const i32) };
                let total_hours = raw_date.wrapping_add(0xfd63aa40u32 as i32) as u32;
                // Never skip midnight (hour 0) or the country's staggered 4-hour slot
                if !total_hours.is_multiple_of(24)
                    && ((total_hours.wrapping_add(tag_id)) & 3) != 0
                {
                    let c10_ptr = unsafe { self_ptr.add(0x10) as *mut i32 };
                    let c14_ptr = unsafe { self_ptr.add(0x14) as *mut i32 };
                    let c10 = unsafe { *c10_ptr };
                    let c14 = unsafe { *c14_ptr };
                    // Never skip if CAICore daily/periodic countdown is due this hour
                    if c10 > 1 && c14 > 1 {
                        let has_human: CountryHasHumanFn =
                            unsafe { std::mem::transmute(pie + OFF_COUNTRY_HAS_HUMAN) };
                        if unsafe { has_human(country) } == 0 {
                            let diplo =
                                unsafe { *(country.add(OFF_COUNTRY_DIPLO_PTR) as *const *const u8) };
                            if !diplo.is_null() {
                                let is_at_war: DiploIsAtWarFn =
                                    unsafe { std::mem::transmute(pie + OFF_DIPLO_IS_AT_WAR) };
                                if unsafe { is_at_war(diplo, 0) } == 0 {
                                    unsafe {
                                        *c10_ptr = c10 - 1;
                                        *c14_ptr = c14 - 1;
                                    }
                                    throttle = true;
                                }
                            }
                        }
                    }
                }
            }

            if throttle {
                MINOR_SKIP_BITMAP[word_idx].fetch_or(bit_mask, Ordering::Relaxed);
                MINOR_AI_SKIPPED.fetch_add(1, Ordering::Relaxed);
                return;
            } else {
                MINOR_SKIP_BITMAP[word_idx].fetch_and(!bit_mask, Ordering::Relaxed);
            }
        }
    }

    MINOR_AI_EXECUTED.fetch_add(1, Ordering::Relaxed);
    unsafe { orig(self_ptr, arg1, arg2) };
}

unsafe extern "C" fn hook_country_ai_pass2(self_ptr: *mut u8, arg1: usize, arg2: usize) {
    if !self_ptr.is_null() && unsafe { *self_ptr.add(0x60) } != 0 {
        let country = unsafe { get_country_from_ai(self_ptr) };
        if !country.is_null() {
            let tag_id = unsafe { *(country.add(OFF_COUNTRY_TAG_ID) as *const u32) };
            let bit_idx = (tag_id as usize) & 511;
            let word = MINOR_SKIP_BITMAP[bit_idx >> 6].load(Ordering::Relaxed);
            if (word & (1u64 << (bit_idx & 63))) != 0 {
                MINOR_AI_SKIPPED.fetch_add(1, Ordering::Relaxed);
                return;
            }
        }
    }
    let orig: CountryAiPassFn =
        unsafe { std::mem::transmute(ORIG_COUNTRY_AI_PASS2.load(Ordering::Relaxed)) };
    unsafe { orig(self_ptr, arg1, arg2) };
}

// ============================================================================
// SIGPROF Sampling Profiler
// ============================================================================
unsafe extern "C" fn sigprof_handler(_sig: c_int, _info: *mut c_void, uctx: *mut c_void) {
    if !BENCH_RECORDING.load(Ordering::Relaxed) || uctx.is_null() {
        return;
    }
    let rip = unsafe { *((uctx as usize + UCONTEXT_RIP_OFF) as *const usize) };
    let base = PIE_BASE.load(Ordering::Relaxed);
    let key = if rip >= base + HOI4_TEXT_START && rip < base + HOI4_TEXT_END {
        (rip - base) & !0xff
    } else {
        (rip & !0xff) | 0x8000_0000_0000_0000
    };

    let is_main = unsafe { pthread_self() } == MAIN_PTHREAD.load(Ordering::Relaxed);
    if is_main {
        TOTAL_SAMPLES_MAIN.fetch_add(1, Ordering::Relaxed);
    } else {
        TOTAL_SAMPLES_WORK.fetch_add(1, Ordering::Relaxed);
    }

    let mut idx = hash_usize(key) & (SAMPLE_BUCKETS - 1);
    for _ in 0..32 {
        let slot = &SAMPLES[idx];
        let existing = slot.key.load(Ordering::Relaxed);
        if existing == key
            || (existing == 0
                && slot
                    .key
                    .compare_exchange(0, key, Ordering::Relaxed, Ordering::Relaxed)
                    .is_ok())
        {
            if is_main {
                slot.main_hits.fetch_add(1, Ordering::Relaxed);
            } else {
                slot.worker_hits.fetch_add(1, Ordering::Relaxed);
            }
            return;
        }
        idx = (idx + 1) & (SAMPLE_BUCKETS - 1);
    }
}

fn install_sigprof_sampler() {
    let sa = Sigaction {
        sa_sigaction: sigprof_handler as *const () as usize,
        sa_flags: (SA_SIGINFO | SA_RESTART) as usize,
        sa_restorer: 0,
        sa_mask: [0u64; 16],
    };
    let it = Itimerval {
        it_interval: Timeval {
            tv_sec: 0,
            tv_usec: 4000,
        },
        it_value: Timeval {
            tv_sec: 0,
            tv_usec: 4000,
        },
    };
    unsafe {
        sigaction(SIGPROF, &sa, std::ptr::null_mut());
        setitimer(ITIMER_PROF, &it, std::ptr::null_mut());
    }
}

// ============================================================================
// Lock-Free Rust Hybrid Spin-Then-Futex Worker Synchronization Engine
// ============================================================================
const EV_UNSIGNALED: u32 = 0;
const EV_SLEEPING: u32 = 1;
const EV_SIGNALED: u32 = 2;
const EV_SPINNING: u32 = 3;
const CEVENT_SIZE: usize = 0x60;

#[inline(always)]
unsafe fn ev_state<'a>(ev: *mut u8) -> &'a AtomicU32 {
    unsafe { &*((ev.add(0x58)) as *const AtomicU32) }
}

#[inline(always)]
unsafe fn fast_signal_event(ev: *mut u8) {
    let st = unsafe { ev_state(ev) };
    let prev = st.swap(EV_SIGNALED, Ordering::AcqRel);
    if prev == EV_SLEEPING {
        FAST_WAKE_FUTEX.fetch_add(1, Ordering::Relaxed);
        futex_wake_all(st);
    } else if prev == EV_SPINNING {
        FAST_WAKE_SPUN.fetch_add(1, Ordering::Relaxed);
    }
}

unsafe extern "C" fn hook_event_wait_auto(ev: *mut u8) {
    let st = unsafe { ev_state(ev) };
    if st
        .compare_exchange(
            EV_SIGNALED,
            EV_UNSIGNALED,
            Ordering::AcqRel,
            Ordering::Relaxed,
        )
        .is_ok()
    {
        return;
    }

    let spin_limit = SPIN_ITERS.load(Ordering::Relaxed);
    if spin_limit > 0 {
        let _ = st.compare_exchange(
            EV_UNSIGNALED,
            EV_SPINNING,
            Ordering::AcqRel,
            Ordering::Relaxed,
        );
        for _ in 0..spin_limit {
            if st.load(Ordering::Acquire) == EV_SIGNALED {
                if st
                    .compare_exchange(
                        EV_SIGNALED,
                        EV_UNSIGNALED,
                        Ordering::AcqRel,
                        Ordering::Relaxed,
                    )
                    .is_ok()
                {
                    return;
                }
            }
            std::hint::spin_loop();
        }
    }

    loop {
        let cur = st.load(Ordering::Acquire);
        if cur == EV_SIGNALED {
            if st
                .compare_exchange(
                    EV_SIGNALED,
                    EV_UNSIGNALED,
                    Ordering::AcqRel,
                    Ordering::Relaxed,
                )
                .is_ok()
            {
                return;
            }
            continue;
        }
        if cur != EV_SLEEPING {
            if st
                .compare_exchange(cur, EV_SLEEPING, Ordering::AcqRel, Ordering::Relaxed)
                .is_err()
            {
                continue;
            }
        }
        futex_wait(st, EV_SLEEPING);
    }
}

unsafe extern "C" fn hook_event_wait_manual(ev: *mut u8) {
    let st = unsafe { ev_state(ev) };
    if st.load(Ordering::Acquire) == EV_SIGNALED {
        return;
    }
    let spin_limit = SPIN_ITERS.load(Ordering::Relaxed);
    if spin_limit > 0 {
        let _ = st.compare_exchange(
            EV_UNSIGNALED,
            EV_SPINNING,
            Ordering::AcqRel,
            Ordering::Relaxed,
        );
        for _ in 0..spin_limit {
            if st.load(Ordering::Acquire) == EV_SIGNALED {
                return;
            }
            std::hint::spin_loop();
        }
    }
    loop {
        let cur = st.load(Ordering::Acquire);
        if cur == EV_SIGNALED {
            return;
        }
        if cur != EV_SLEEPING {
            if st
                .compare_exchange(cur, EV_SLEEPING, Ordering::AcqRel, Ordering::Relaxed)
                .is_err()
            {
                continue;
            }
        }
        futex_wait(st, EV_SLEEPING);
    }
}

unsafe extern "C" fn hook_event_signal(ev: *mut u8) {
    unsafe { fast_signal_event(ev) };
}

unsafe extern "C" fn hook_event_is_signaled(ev: *mut u8) -> u8 {
    let st = unsafe { ev_state(ev) };
    u8::from(st.load(Ordering::Acquire) == EV_SIGNALED)
}

unsafe extern "C" fn hook_event_reset(ev: *mut u8) {
    let st = unsafe { ev_state(ev) };
    let _ = st.compare_exchange(
        EV_SIGNALED,
        EV_UNSIGNALED,
        Ordering::AcqRel,
        Ordering::Relaxed,
    );
}

unsafe extern "C" fn hook_pool_wake_one_or_all(pool: *const u8, wake_all: c_int) {
    let count = unsafe { *((pool.add(0x18)) as *const i32) };
    if count <= 0 {
        return;
    }
    let slots = unsafe { *(pool as *const *mut u8) };
    if slots.is_null() {
        return;
    }

    if wake_all != 0 {
        for i in 0..(count as usize) {
            unsafe { fast_signal_event(slots.add(i * CEVENT_SIZE)) };
        }
        return;
    }

    for i in 0..(count as usize) {
        let ev = unsafe { slots.add(i * CEVENT_SIZE) };
        let st = unsafe { ev_state(ev) };
        if st.load(Ordering::Relaxed) == EV_SPINNING {
            if st
                .compare_exchange(
                    EV_SPINNING,
                    EV_SIGNALED,
                    Ordering::AcqRel,
                    Ordering::Relaxed,
                )
                .is_ok()
            {
                FAST_WAKE_SPUN.fetch_add(1, Ordering::Relaxed);
                return;
            }
        }
    }

    for i in 0..(count as usize) {
        let ev = unsafe { slots.add(i * CEVENT_SIZE) };
        let st = unsafe { ev_state(ev) };
        if st.load(Ordering::Relaxed) == EV_SLEEPING {
            unsafe { fast_signal_event(ev) };
            return;
        }
    }

    for i in 0..(count as usize) {
        unsafe { fast_signal_event(slots.add(i * CEVENT_SIZE)) };
    }
}

unsafe extern "C" fn hook_pool_wake_n(pool: *const u8, n: c_int) {
    if n <= 0 {
        return;
    }
    let count = unsafe { *((pool.add(0x18)) as *const i32) };
    if count <= 0 {
        return;
    }
    if n >= count {
        unsafe { hook_pool_wake_one_or_all(pool, 1) };
    } else {
        for _ in 0..n {
            unsafe { hook_pool_wake_one_or_all(pool, 0) };
        }
    }
}

// ============================================================================
// Breakthrough 8: Lock-Free Zero-Bounce Rust Worker Scheduler (0x3666d70)
// ============================================================================
// Paradox's stock PopTaskOrWait (0x3666d70) keeps 1 designated watcher awake while
// running_tasks > 0, but does so by decrementing searching_workers (lock sub),
// returning true with task=NULL, looping through ExecuteTask(NULL), and incrementing
// searching_workers (lock add) millions of times/sec without a single PAUSE!
// In late-game profiles that cache-line bounce storm burns ~31.7% of ALL worker CPU.
// Our Rust replacement preserves Paradox's exact SeqCst invariant and ring-buffer
// bit-swizzle while keeping the watcher in a zero-lock read-only PAUSE poll, skipping
// ExecuteTask(NULL) round-trips and WaitForTask's double system_clock::now() calls.
#[inline(always)]
fn swizzle_ring_idx(c: u32, mask: u32) -> usize {
    let mut d = c & mask;
    let a = ((c >> 3) ^ c) & 7;
    d ^= a;
    (d ^ (a << 3)) as usize
}

#[inline(always)]
unsafe fn try_pop_ring(
    head: &AtomicI32,
    tail: &AtomicI32,
    slots: *const AtomicUsize,
    mask: u32,
) -> Option<usize> {
    let mut t = tail.load(Ordering::Acquire);
    loop {
        let h = head.load(Ordering::Acquire);
        if h.wrapping_sub(t) <= 0 {
            return None;
        }
        match tail.compare_exchange_weak(
            t,
            t.wrapping_add(1),
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => {
                let idx = swizzle_ring_idx(t as u32, mask);
                let slot = unsafe { &*slots.add(idx) };
                loop {
                    let ptr = slot.swap(0, Ordering::AcqRel);
                    if ptr != 0 {
                        return Some(ptr);
                    }
                    while slot.load(Ordering::Acquire) == 0 {
                        core::arch::x86_64::_mm_pause();
                    }
                }
            }
            Err(actual) => {
                t = actual;
            }
        }
    }
}

unsafe extern "C" fn hook_pop_task_or_wait(worker: *mut u8, out_task: *mut usize) -> u8 {
    let manager = unsafe { *(worker as *const *mut u8) };
    let prio = unsafe { *(worker.add(0x3c) as *const u32) };
    let bucket: usize = if prio < 3 { (2 - prio) as usize } else { 1 };
    let bucket_off = bucket * 0x2c0;
    let pool = unsafe { manager.add(bucket_off + 0x100) };
    let running_tasks = unsafe { &*(manager.add(bucket_off + 0x140) as *const AtomicI32) };
    let searching_workers = unsafe { &*(pool.add(0x80) as *const AtomicI32) };
    let global_q = unsafe { *(manager.add(bucket_off + 0x398) as *const *mut u8) };

    let local_head = unsafe { &*(worker.add(0x100) as *const AtomicI32) };
    let local_tail = unsafe { &*(worker.add(0x140) as *const AtomicI32) };
    let local_slots = unsafe { worker.add(0x180) as *const AtomicUsize };

    let global_head = unsafe { &*(global_q.add(0x80) as *const AtomicI32) };
    let global_tail = unsafe { &*(global_q.add(0xc0) as *const AtomicI32) };
    let global_slots = unsafe { global_q.add(0x100) as *const AtomicUsize };

    let state_ptr = unsafe { &*(worker.add(0x13) as *const AtomicU8) };
    let pie = PIE_BASE.load(Ordering::Relaxed);
    let wake_fn: PoolWakeFn = unsafe { std::mem::transmute(pie + OFF_WAKE_ONE) };
    let wait_fn: EventWaitFn = unsafe { std::mem::transmute(pie + OFF_WAIT_AUTO1) };

    unsafe { *out_task = 0 };
    searching_workers.fetch_add(1, Ordering::SeqCst);

    let mut watcher_spins: u64 = 0;

    loop {
        if let Some(task) = unsafe { try_pop_ring(local_head, local_tail, local_slots, 0xfff) } {
            if watcher_spins > 0 {
                SCHED_WATCHER_POLLS.fetch_add(watcher_spins, Ordering::Relaxed);
            }
            unsafe { *out_task = task };
            if searching_workers.fetch_sub(1, Ordering::SeqCst) == 1 {
                unsafe { wake_fn(pool, 0) };
            }
            return 1;
        }
        if let Some(task) = unsafe { try_pop_ring(global_head, global_tail, global_slots, 0x7ffff) }
        {
            if watcher_spins > 0 {
                SCHED_WATCHER_POLLS.fetch_add(watcher_spins, Ordering::Relaxed);
            }
            unsafe { *out_task = task };
            if searching_workers.fetch_sub(1, Ordering::SeqCst) == 1 {
                unsafe { wake_fn(pool, 0) };
            }
            return 1;
        }
        if state_ptr.load(Ordering::Acquire) == 2 {
            if watcher_spins > 0 {
                SCHED_WATCHER_POLLS.fetch_add(watcher_spins, Ordering::Relaxed);
            }
            unsafe { wake_fn(pool, 1) };
            searching_workers.fetch_sub(1, Ordering::SeqCst);
            return 0;
        }

        // Designated watcher fast-poll: zero atomic RMWs while running_tasks > 0!
        if searching_workers.load(Ordering::Acquire) == 1 && running_tasks.load(Ordering::Acquire) > 0
        {
            watcher_spins = watcher_spins.saturating_add(1);
            let pauses = if watcher_spins < 64 {
                4
            } else if watcher_spins < 512 {
                16
            } else if watcher_spins < 4096 {
                64
            } else {
                128
            };
            for _ in 0..pauses {
                core::arch::x86_64::_mm_pause();
            }
            continue;
        }

        if watcher_spins > 0 {
            SCHED_WATCHER_POLLS.fetch_add(watcher_spins, Ordering::Relaxed);
            watcher_spins = 0;
        }

        let prev = searching_workers.fetch_sub(1, Ordering::SeqCst);
        if prev == 1 {
            let rt = running_tasks.load(Ordering::SeqCst);
            let g_avail = global_head
                .load(Ordering::SeqCst)
                .wrapping_sub(global_tail.load(Ordering::Acquire));
            let l_avail = local_head
                .load(Ordering::SeqCst)
                .wrapping_sub(local_tail.load(Ordering::Acquire));
            if rt > 0 || g_avail > 0 || l_avail > 0 {
                searching_workers.fetch_add(1, Ordering::SeqCst);
                core::arch::x86_64::_mm_pause();
                continue;
            }
        }

        // Sleep via CEvent::Wait (hits our lock-free futex hook when FAST_EVENT=1, zero clocks!)
        let sleep_flag = unsafe { worker.add(0x15) };
        let old_sleep = unsafe { *sleep_flag };
        unsafe { *sleep_flag = 1 };
        let worker_idx = unsafe { *(worker.add(0x38) as *const i32) } as isize;
        let events_base = unsafe { *(pool as *const *mut u8) };
        let ev = unsafe { events_base.offset(worker_idx * CEVENT_SIZE as isize) };
        unsafe { wait_fn(ev) };
        unsafe { *sleep_flag = old_sleep };

        searching_workers.fetch_add(1, Ordering::SeqCst);
    }
}

// ============================================================================
// Breakthrough 9: Lock-Free FastTaskWait (CTask::Wait @ 0x3662b10)
// ============================================================================
// Paradox's stock CTask::Wait loops sched_yield() into the Linux kernel on every
// iteration after 30 pause rounds (~10.8% kernel + 9.3% user = 20.1% of Main Thread CPU!).
// Replacing tight sched_yield() traps with low-power _mm_pause() (and yielding only
// once every 4096 cycles if contention drags on) eliminates 200k+ syscalls/sec while
// reacting to task completion in < 20 ns.
unsafe extern "C" fn hook_task_wait(task: *const u8) {
    if task.is_null() {
        return;
    }
    let job = unsafe { *(task.add(0x18) as *const *mut u8) };
    if job.is_null() {
        return;
    }
    let pie = PIE_BASE.load(Ordering::Relaxed);
    let try_run: TryRunJobFn = unsafe { std::mem::transmute(pie + OFF_TRY_RUN_JOB) };
    unsafe { try_run(job) };
    let job = unsafe { *(task.add(0x18) as *const *mut u8) };
    if job.is_null() {
        return;
    }
    let st = unsafe { &*(job.add(0x40) as *const AtomicU8) };
    let mut spins: u32 = 0;
    while (st.load(Ordering::Acquire) & 0xfe) != 2 {
        for _ in 0..8 {
            core::arch::x86_64::_mm_pause();
        }
        spins = spins.wrapping_add(1);
        if (spins & 0xfff) == 0 {
            unsafe { sched_yield() };
        }
    }
}

// Intercepts hoi4's internal 8 sched_yield@plt call sites (most notably 0x20ff554 inside
// gamestate.hourly parallel wait and 5 CTask::Wait clones), replacing repetitive kernel
// syscall traps with low-power _mm_pause() and yielding only once every 256 iterations.
unsafe extern "C" fn hook_hoi4_sched_yield() -> c_int {
    thread_local! {
        static CNT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }
    let n = CNT.with(|c| {
        let v = c.get().wrapping_add(1);
        c.set(v);
        v
    });
    if (n & 0xff) != 0 {
        for _ in 0..24 {
            core::arch::x86_64::_mm_pause();
        }
        YIELD_ELIDED.fetch_add(1, Ordering::Relaxed);
        return 0;
    }
    unsafe { sched_yield() }
}

// ============================================================================
// Zone Profiler & Tick Detector Hooks
// ============================================================================
#[inline(always)]
fn record_zone(name_ptr: usize, elapsed_ns: u64) {
    if name_ptr == 0 {
        return;
    }

    let mut hourly_ptr = HOURLY_PTR.load(Ordering::Relaxed);
    if hourly_ptr == 0 {
        let s = unsafe { CStr::from_ptr(name_ptr as *const c_char) }.to_bytes();
        if s == b"gamestate.hourly" {
            HOURLY_PTR.store(name_ptr, Ordering::Relaxed);
            hourly_ptr = name_ptr;
        }
    }

    if name_ptr == hourly_ptr {
        let h = TOTAL_HOURS.fetch_add(1, Ordering::Relaxed) + 1;
        let max_hours = BENCH_MAX_HOURS.load(Ordering::Relaxed);
        if max_hours > 0 {
            let warmup = BENCH_WARMUP_HOURS.load(Ordering::Relaxed);
            if h == warmup + 1 {
                reset_stats();
                BENCH_START_CPU_NS.store(now_cpu_ns(), Ordering::Relaxed);
                BENCH_START_NS.store(now_ns(), Ordering::Relaxed);
                BENCH_RECORDING.store(true, Ordering::Release);
            } else if h >= warmup + max_hours {
                if !BENCH_FINISHED.swap(true, Ordering::AcqRel) {
                    BENCH_RECORDING.store(false, Ordering::Release);
                    emit_report(max_hours);
                    unsafe { _exit(0) };
                }
            }
        } else if COLLECT_ZONES.load(Ordering::Relaxed)
            && !PROFILE_STARTED_SIM.swap(true, Ordering::AcqRel)
        {
            // Interactive HOI4_ACCEL_PROFILE=1: start clean measurement when actual gameplay begins!
            reset_stats();
            BENCH_START_CPU_NS.store(now_cpu_ns(), Ordering::Relaxed);
            BENCH_START_NS.store(now_ns(), Ordering::Relaxed);
            BENCH_RECORDING.store(true, Ordering::Release);
        }
    }

    if !COLLECT_ZONES.load(Ordering::Relaxed) {
        return;
    }
    if BENCH_MAX_HOURS.load(Ordering::Relaxed) > 0 && !BENCH_RECORDING.load(Ordering::Relaxed) {
        return;
    }

    let is_main = unsafe { pthread_self() } == MAIN_PTHREAD.load(Ordering::Relaxed);
    let mut idx = hash_usize(name_ptr) & (TABLE_CAP - 1);
    for _ in 0..64 {
        let slot = &ZONES[idx];
        let existing = slot.name_ptr.load(Ordering::Acquire);
        if existing == name_ptr
            || (existing == 0
                && slot
                    .name_ptr
                    .compare_exchange(0, name_ptr, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok())
        {
            slot.calls.fetch_add(1, Ordering::Relaxed);
            slot.total_ns.fetch_add(elapsed_ns, Ordering::Relaxed);
            if is_main {
                slot.main_ns.fetch_add(elapsed_ns, Ordering::Relaxed);
            } else {
                slot.worker_ns.fetch_add(elapsed_ns, Ordering::Relaxed);
            }
            let mut cur_max = slot.max_ns.load(Ordering::Relaxed);
            while elapsed_ns > cur_max {
                match slot.max_ns.compare_exchange_weak(
                    cur_max,
                    elapsed_ns,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                ) {
                    Ok(_) => break,
                    Err(v) => cur_max = v,
                }
            }
            return;
        }
        idx = (idx + 1) & (TABLE_CAP - 1);
    }
}

fn reset_stats() {
    for slot in &ZONES {
        if slot.name_ptr.load(Ordering::Relaxed) != 0 {
            slot.calls.store(0, Ordering::Relaxed);
            slot.total_ns.store(0, Ordering::Relaxed);
            slot.max_ns.store(0, Ordering::Relaxed);
            slot.main_ns.store(0, Ordering::Relaxed);
            slot.worker_ns.store(0, Ordering::Relaxed);
        }
    }
    for s in &SAMPLES {
        if s.key.load(Ordering::Relaxed) != 0 {
            s.main_hits.store(0, Ordering::Relaxed);
            s.worker_hits.store(0, Ordering::Relaxed);
        }
    }
    TOTAL_SAMPLES_MAIN.store(0, Ordering::Relaxed);
    TOTAL_SAMPLES_WORK.store(0, Ordering::Relaxed);
    FAST_WAKE_SPUN.store(0, Ordering::Relaxed);
    FAST_WAKE_FUTEX.store(0, Ordering::Relaxed);
    SCHED_WATCHER_POLLS.store(0, Ordering::Relaxed);
    YIELD_ELIDED.store(0, Ordering::Relaxed);
    FRAMES_RENDERED.store(0, Ordering::Relaxed);
    ACTIVE_SIM_FRAMES.store(0, Ordering::Relaxed);
    ACTIVE_SIM_NS.store(0, Ordering::Relaxed);
    BURST_EXTRA_TICKS.store(0, Ordering::Relaxed);
    WORST_FRAME_NS.store(0, Ordering::Relaxed);
    MID_TICK_CHECKS.store(0, Ordering::Relaxed);
    MID_TICK_FAST_SKIP.store(0, Ordering::Relaxed);
    MID_TICK_RENDERS.store(0, Ordering::Relaxed);
    PARFOR_REBALANCED.store(0, Ordering::Relaxed);
    PARFOR_TOTAL.store(0, Ordering::Relaxed);
    SLAB_ALLOC_HITS.store(0, Ordering::Relaxed);
    SLAB_FREE_HITS.store(0, Ordering::Relaxed);
    SLAB_FALLBACKS.store(0, Ordering::Relaxed);
    CW_REBUILDS_COALESCED.store(0, Ordering::Relaxed);
    AIRBASE_PRIO_BOOSTS.store(0, Ordering::Relaxed);
    PEACE_BORDERGORE_ADJUSTS.store(0, Ordering::Relaxed);
    MINOR_AI_SKIPPED.store(0, Ordering::Relaxed);
    MINOR_AI_EXECUTED.store(0, Ordering::Relaxed);
}

unsafe extern "C" fn hook_scoped_timer_ctor(this: *mut u64, name: *const c_char) {
    unsafe {
        *this.add(0) = name as usize as u64;
        *this.add(1) = 0;
        *this.add(2) = if COLLECT_ZONES.load(Ordering::Relaxed) {
            now_ns()
        } else {
            0
        };
        *this.add(3) = 0;
    }
}

unsafe extern "C" fn hook_scoped_timer_dtor(this: *mut u64) {
    let (name_ptr, start_ns) = unsafe { (*this.add(0) as usize, *this.add(2)) };
    if start_ns != u64::MAX && name_ptr != 0 {
        let elapsed = if COLLECT_ZONES.load(Ordering::Relaxed) {
            now_ns().saturating_sub(start_ns)
        } else {
            0
        };
        record_zone(name_ptr, elapsed);
    }
}

unsafe extern "C" fn hook_thread_prof_ctor(
    this: *mut u64,
    _parent: usize,
    name: *const c_char,
    _level: c_int,
) {
    unsafe {
        *this.add(0) = name as usize as u64;
        *this.add(1) = now_ns();
    }
}

unsafe extern "C" fn hook_thread_prof_dtor(this: *mut u64) {
    let (name_ptr, start_ns) = unsafe { (*this.add(0) as usize, *this.add(1)) };
    if start_ns != u64::MAX && name_ptr != 0 {
        let elapsed = now_ns().saturating_sub(start_ns);
        record_zone(name_ptr, elapsed);
    }
}

unsafe extern "C" fn hook_hw_conc_min4() -> u32 {
    let n = OVERRIDE_THREADS.load(Ordering::Relaxed);
    if n >= 2 { n as u32 } else { 8 }
}

// ============================================================================
// LD_PRELOAD interposition for pthread_setname_np -> Smart Affinity
// ============================================================================
fn init_cpu_topology() {
    let mut primaries: Vec<u32> = Vec::new();
    let mut siblings: Vec<u32> = Vec::new();
    let mut main_sibling: Option<u32> = None;
    let mut seen = [false; 128];

    for cpu in 0..128usize {
        let p = format!("/sys/devices/system/cpu/cpu{}/topology/thread_siblings_list", cpu);
        let Ok(txt) = fs::read_to_string(&p) else {
            break;
        };
        if seen[cpu] {
            continue;
        }
        let mut group: Vec<u32> = Vec::new();
        for part in txt.trim().split(',') {
            if let Some((a, b)) = part.split_once('-') {
                if let (Ok(s), Ok(e)) = (a.parse::<u32>(), b.parse::<u32>()) {
                    for x in s..=e {
                        group.push(x);
                    }
                }
            } else if let Ok(x) = part.parse::<u32>() {
                group.push(x);
            }
        }
        if group.is_empty() {
            group.push(cpu as u32);
        }
        group.sort_unstable();
        group.dedup();
        for &c in &group {
            if (c as usize) < seen.len() {
                seen[c as usize] = true;
            }
        }
        let primary = group[0];
        if primary != 0 {
            primaries.push(primary);
        }
        for &sib in group.iter().skip(1) {
            if primary == 0 {
                main_sibling = Some(sib);
            } else {
                siblings.push(sib);
            }
        }
    }

    // Order for Task_N workers: physical cores 1..N first, then non-main SMT siblings, then CPU 0's sibling last!
    let mut worker_order = Vec::new();
    worker_order.extend_from_slice(&primaries);
    worker_order.extend_from_slice(&siblings);
    if let Some(ms) = main_sibling {
        worker_order.push(ms);
    }
    if worker_order.is_empty() {
        worker_order.extend([1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13, 14, 15, 8]);
    }
    let wlen = worker_order.len().min(64);
    for (i, &c) in worker_order.iter().take(wlen).enumerate() {
        TOPO_WORKER_CPUS[i].store(c, Ordering::Relaxed);
    }
    TOPO_WORKER_LEN.store(wlen, Ordering::Release);

    // Order for Task_BN background workers: SMT siblings only (fallback to last primaries if no SMT)
    let mut bg_order = Vec::new();
    bg_order.extend_from_slice(&siblings);
    if let Some(ms) = main_sibling {
        bg_order.push(ms);
    }
    if bg_order.is_empty() {
        bg_order.extend(primaries.iter().rev().copied());
    }
    let blen = bg_order.len().min(64);
    for (i, &c) in bg_order.iter().take(blen).enumerate() {
        TOPO_BG_CPUS[i].store(c, Ordering::Relaxed);
    }
    TOPO_BG_LEN.store(blen, Ordering::Release);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_setname_np(thread: usize, name: *const c_char) -> c_int {
    let real_fn: Option<PthreadSetnameFn> = unsafe {
        let ptr = dlsym(RTLD_NEXT, c"pthread_setname_np".as_ptr());
        if ptr.is_null() {
            None
        } else {
            Some(std::mem::transmute(ptr))
        }
    };

    if ACTIVE_FOR_HOI4.load(Ordering::Relaxed)
        && AFFINITY_ENABLED.load(Ordering::Relaxed)
        && !name.is_null()
        && thread == unsafe { pthread_self() }
    {
        if let Ok(s) = unsafe { CStr::from_ptr(name) }.to_str() {
            if s.starts_with("Task_N") {
                let len = TOPO_WORKER_LEN.load(Ordering::Acquire);
                if len > 0 {
                    let slot = WORKER_PIN_COUNTER.fetch_add(1, Ordering::Relaxed);
                    let cpu = TOPO_WORKER_CPUS[slot % len].load(Ordering::Relaxed) as usize;
                    pin_current_thread_to_cpu(cpu);
                }
            } else if s.starts_with("Task_BN") {
                let len = TOPO_BG_LEN.load(Ordering::Acquire);
                if len > 0 {
                    let slot = BG_PIN_COUNTER.fetch_add(1, Ordering::Relaxed);
                    let cpu = TOPO_BG_CPUS[slot % len].load(Ordering::Relaxed) as usize;
                    pin_current_thread_to_cpu(cpu);
                }
            }
        }
    }

    match real_fn {
        Some(f) => unsafe { f(thread, name) },
        None => 0,
    }
}

// ============================================================================
// Telemetry & Report Emitter
// ============================================================================
fn read_per_thread_cpu() -> Vec<(String, i32, u64)> {
    let mut rows = Vec::new();
    if let Ok(entries) = fs::read_dir("/proc/self/task") {
        for entry in entries.flatten() {
            let tid: i32 = entry
                .file_name()
                .to_str()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            let comm = fs::read_to_string(entry.path().join("comm"))
                .unwrap_or_default()
                .trim()
                .to_string();
            if let Ok(stat) = fs::read_to_string(entry.path().join("stat")) {
                if let Some(rparen) = stat.rfind(')') {
                    let fields: Vec<&str> = stat[rparen + 2..].split_whitespace().collect();
                    if fields.len() >= 13 {
                        let utime: u64 = fields[11].parse().unwrap_or(0);
                        let stime: u64 = fields[12].parse().unwrap_or(0);
                        rows.push((comm, tid, utime + stime));
                    }
                }
            }
        }
    }
    rows.sort_by(|a, b| b.2.cmp(&a.2));
    rows
}

fn emit_report(measured_hours: u64) {
    let end_ns = now_ns();
    let start_ns = BENCH_START_NS.load(Ordering::Relaxed);
    let wall_ns = end_ns.saturating_sub(start_ns).max(1);
    let wall_s = wall_ns as f64 / 1e9;
    let hours_per_sec = measured_hours as f64 / wall_s;
    let days_per_sec = hours_per_sec / 24.0;
    let ms_per_day = (wall_s * 1000.0) / (measured_hours as f64 / 24.0);

    let cpu_ns = now_cpu_ns().saturating_sub(BENCH_START_CPU_NS.load(Ordering::Relaxed));
    let cpu_s = cpu_ns as f64 / 1e9;
    let avg_active_cores = cpu_s / wall_s;

    let mut zones: Vec<(String, u64, u64, u64, u64, u64)> = Vec::new();
    for slot in &ZONES {
        let p = slot.name_ptr.load(Ordering::Acquire);
        if p == 0 {
            continue;
        }
        let calls = slot.calls.load(Ordering::Relaxed);
        if calls == 0 {
            continue;
        }
        let total = slot.total_ns.load(Ordering::Relaxed);
        let max = slot.max_ns.load(Ordering::Relaxed);
        let main = slot.main_ns.load(Ordering::Relaxed);
        let worker = slot.worker_ns.load(Ordering::Relaxed);
        let name = unsafe { CStr::from_ptr(p as *const c_char) }
            .to_string_lossy()
            .into_owned();
        zones.push((name, calls, total, max, main, worker));
    }
    zones.sort_by(|a, b| b.2.cmp(&a.2));

    let mut out = String::new();
    out.push_str("\n================ HOI4 RUST ACCEL v1.7.0 REPORT ================\n");
    out.push_str(&format!(
        "Measured Hours : {} ({:.2} game days)\n",
        measured_hours,
        measured_hours as f64 / 24.0
    ));
    out.push_str(&format!("Wall Time      : {:.3} s\n", wall_s));
    out.push_str(&format!(
        "Throughput     : {:.2} hours/s  |  {:.2} days/s  |  {:.2} ms/day\n",
        hours_per_sec, days_per_sec, ms_per_day
    ));
    out.push_str(&format!(
        "CPU Utilization: {:.2}s CPU in {:.2}s wall  =>  {:.2} active cores (of 16 logical)\n",
        cpu_s, wall_s, avg_active_cores
    ));
    let tf_ns = TARGET_FRAME_NS.load(Ordering::Relaxed);
    let tf_fps = if tf_ns > 0 { 1_000_000_000 / tf_ns } else { 0 };
    let sf_fps = SMOOTH_FPS.load(Ordering::Relaxed);
    out.push_str(&format!(
        "Config         : target_fps={} smooth_fps={} fast_alloc={} fast_mod={} country_grain={} civil_war_fix={} ai_smart_supply={} ai_capture_empty={} ai_smart_airbase={} ai_tactical_prudence={} ai_smart_naval={} ai_smart_air={} ai_smart_economy={} ai_division_cap={} ai_anti_waterworld={} ai_smart_templates={} ai_smart_armor={} ai_smart_peace={} ai_throttle_minors={} fast_sched={} fast_wait={} fast_yield={} fast_event={} no_job_clock={} affinity={} quiet_log={} fast_save={} no_telemetry={}\n",
        tf_fps,
        sf_fps,
        FAST_ALLOC_ENABLED.load(Ordering::Relaxed),
        FAST_MOD_ENABLED.load(Ordering::Relaxed),
        COUNTRY_GRAIN_ENABLED.load(Ordering::Relaxed),
        CIVIL_WAR_FIX_ENABLED.load(Ordering::Relaxed),
        AI_SMART_SUPPLY_ENABLED.load(Ordering::Relaxed),
        AI_CAPTURE_EMPTY_ENABLED.load(Ordering::Relaxed),
        AI_SMART_AIRBASE_ENABLED.load(Ordering::Relaxed),
        AI_TACTICAL_PRUDENCE_ENABLED.load(Ordering::Relaxed),
        AI_SMART_NAVAL_ENABLED.load(Ordering::Relaxed),
        AI_SMART_AIR_ENABLED.load(Ordering::Relaxed),
        AI_SMART_ECONOMY_ENABLED.load(Ordering::Relaxed),
        AI_DIVISION_CAP_ENABLED.load(Ordering::Relaxed),
        AI_ANTI_WATERWORLD_ENABLED.load(Ordering::Relaxed),
        AI_SMART_TEMPLATES_ENABLED.load(Ordering::Relaxed),
        AI_SMART_ARMOR_ENABLED.load(Ordering::Relaxed),
        AI_SMART_PEACE_ENABLED.load(Ordering::Relaxed),
        AI_THROTTLE_MINORS_ENABLED.load(Ordering::Relaxed),
        FAST_SCHED_ENABLED.load(Ordering::Relaxed),
        FAST_TASK_WAIT_ENABLED.load(Ordering::Relaxed),
        FAST_YIELD_ENABLED.load(Ordering::Relaxed),
        FAST_EVENT_ENABLED.load(Ordering::Relaxed),
        NO_JOB_CLOCK_ENABLED.load(Ordering::Relaxed),
        AFFINITY_ENABLED.load(Ordering::Relaxed),
        QUIET_LOG_ENABLED.load(Ordering::Relaxed),
        FAST_SAVE_ENABLED.load(Ordering::Relaxed),
        NO_TELEMETRY_ENABLED.load(Ordering::Relaxed),
    ));
    if ORIG_SESSION_UPDATE.load(Ordering::Relaxed) != 0 {
        let r = FRAMES_RENDERED.load(Ordering::Relaxed);
        let extra = BURST_EXTRA_TICKS.load(Ordering::Relaxed);
        let worst_ms = WORST_FRAME_NS.load(Ordering::Relaxed) as f64 / 1e6;
        let ema_r_ms = EMA_RENDER_NS.load(Ordering::Relaxed) as f64 / 1e6;
        out.push_str(&format!(
            "Frame Pacing   : {} frames ({:.1} FPS) | worst_frame={:.1} ms | avg_render={:.1} ms | extra_ticks={}\n",
            r,
            r as f64 / wall_s,
            worst_ms,
            ema_r_ms,
            extra
        ));
        let act_f = ACTIVE_SIM_FRAMES.load(Ordering::Relaxed);
        let act_ns = ACTIVE_SIM_NS.load(Ordering::Relaxed);
        if act_f > 0 && act_ns > 0 {
            let act_s = act_ns as f64 / 1e9;
            out.push_str(&format!(
                "Unpaused Sim   : {} frames in {:.2}s => {:.1} FPS | {:.2} days/s active\n",
                act_f,
                act_s,
                act_f as f64 / act_s,
                (measured_hours as f64 / 24.0) / act_s,
            ));
        }
    }
    if sf_fps > 0 {
        out.push_str(&format!(
            "Anti-Freeze    : smooth_fps={} | mid_tick_checks={} (fast_skipped={}) | mid_tick_renders={}\n",
            sf_fps,
            MID_TICK_CHECKS.load(Ordering::Relaxed),
            MID_TICK_FAST_SKIP.load(Ordering::Relaxed),
            MID_TICK_RENDERS.load(Ordering::Relaxed),
        ));
    }
    if FAST_SCHED_ENABLED.load(Ordering::Relaxed) {
        out.push_str(&format!(
            "FastSched      : {} zero-lock watcher polls | {} sched_yield syscalls elided\n",
            SCHED_WATCHER_POLLS.load(Ordering::Relaxed),
            YIELD_ELIDED.load(Ordering::Relaxed),
        ));
    }
    if QUIET_LOG_ENABLED.load(Ordering::Relaxed) {
        out.push_str(&format!(
            "QuietLog       : {} allowed | {} spam lines suppressed\n",
            LOG_ALLOWED.load(Ordering::Relaxed),
            LOG_SUPPRESSED.load(Ordering::Relaxed),
        ));
    }
    if FAST_SAVE_ENABLED.load(Ordering::Relaxed) {
        out.push_str(&format!(
            "FastSave v2    : {} blocking fsync() stalls eliminated | {} zlib streams clamped to Z_BEST_SPEED (1)\n",
            FSYNC_SKIPPED.load(Ordering::Relaxed),
            ZLIB_FAST_CLAMPS.load(Ordering::Relaxed),
        ));
    }
    if FAST_EVENT_ENABLED.load(Ordering::Relaxed) {
        out.push_str(&format!(
            "FastEvent      : {} spin-wakes | {} futex-wakes\n",
            FAST_WAKE_SPUN.load(Ordering::Relaxed),
            FAST_WAKE_FUTEX.load(Ordering::Relaxed)
        ));
    }
    if FAST_MOD_ENABLED.load(Ordering::Relaxed) {
        out.push_str(&format!(
            "FastModifier   : Zen-3 branchless active (verify_mismatches={})\n",
            VERIFY_MOD_MISMATCHES.load(Ordering::Relaxed)
        ));
    }
    if COUNTRY_GRAIN_ENABLED.load(Ordering::Relaxed) {
        out.push_str(&format!(
            "Country Grain  : {}/{} dispatches rebalanced (17..=220 -> chunk=1)\n",
            PARFOR_REBALANCED.load(Ordering::Relaxed),
            PARFOR_TOTAL.load(Ordering::Relaxed)
        ));
    }
    if FAST_ALLOC_ENABLED.load(Ordering::Relaxed) {
        let used_mb = SLAB_BUMP_OFF.load(Ordering::Relaxed) as f64 / (1024.0 * 1024.0);
        out.push_str(&format!(
            "FastAlloc      : {} slab allocs | {} slab frees | {} >512B fallbacks | {:.1}/128.0 MB arena carved\n",
            SLAB_ALLOC_HITS.load(Ordering::Relaxed),
            SLAB_FREE_HITS.load(Ordering::Relaxed),
            SLAB_FALLBACKS.load(Ordering::Relaxed),
            used_mb
        ));
    }
    if CIVIL_WAR_FIX_ENABLED.load(Ordering::Relaxed) {
        out.push_str(&format!(
            "CivilWarFix    : {} redundant mid-split map/supply rebuilds coalesced\n",
            CW_REBUILDS_COALESCED.load(Ordering::Relaxed)
        ));
    }
    if AI_SMART_SUPPLY_ENABLED.load(Ordering::Relaxed) {
        out.push_str(&format!(
            "SmartSupply    : {} wartime land supply_node hubs auto-queued (max 1 active/country, 2-hop BFS, >=12 fac)\n",
            AI_SUPPLY_HUBS_QUEUED.load(Ordering::Relaxed)
        ));
    }
    if AI_CAPTURE_EMPTY_ENABLED.load(Ordering::Relaxed) {
        out.push_str(&format!(
            "CaptureEmpty   : {} empty enemy provinces captured ({} Hub/Port/VP priority) via native CMoveCommand\n",
            AI_EMPTY_TILES_CAPTURED.load(Ordering::Relaxed),
            AI_EMPTY_VIP_CAPTURES.load(Ordering::Relaxed)
        ));
    }
    if AI_SMART_AIRBASE_ENABLED.load(Ordering::Relaxed) {
        out.push_str(&format!(
            "SmartAirbase   : {} queued air_base priority evaluations boosted (3.2x)\n",
            AIRBASE_PRIO_BOOSTS.load(Ordering::Relaxed)
        ));
    }
    if AI_TACTICAL_PRUDENCE_ENABLED.load(Ordering::Relaxed) {
        out.push_str(&format!(
            "TacticalAI     : Sheep-AI v4 prudence, anti-shuffle & empty-tile patch active (applied={}, empty_tile_patch={})\n",
            AI_TACTICAL_PRUDENCE_APPLIED.load(Ordering::Relaxed),
            EMPTY_TILE_FIX_APPLIED.load(Ordering::Relaxed)
        ));
    }
    if AI_SMART_NAVAL_ENABLED.load(Ordering::Relaxed) {
        out.push_str(&format!(
            "SmartNaval     : Anti-suicide invasions & Strike Force concentration active (applied={})\n",
            AI_SMART_NAVAL_APPLIED.load(Ordering::Relaxed)
        ));
    }
    if AI_SMART_AIR_ENABLED.load(Ordering::Relaxed) {
        out.push_str(&format!(
            "SmartAir       : Fighter/CAS combat concentration & BBA plane upgrades active (applied={})\n",
            AI_SMART_AIR_APPLIED.load(Ordering::Relaxed)
        ));
    }
    if AI_SMART_ECONOMY_ENABLED.load(Ordering::Relaxed) {
        out.push_str(&format!(
            "SmartEconomy   : Train/truck buffers, repairs, fuel, best-MIO & anti-ally-flood active (applied={})\n",
            AI_SMART_ECONOMY_APPLIED.load(Ordering::Relaxed)
        ));
    }
    if AI_DIVISION_CAP_ENABLED.load(Ordering::Relaxed) {
        out.push_str(&format!(
            "DivisionCap    : {} runaway AI wanted-unit targets clamped by factory/major/war cap (defines_applied={})\n",
            AI_DIV_CAP_CLAMPS.load(Ordering::Relaxed),
            AI_DIVISION_CAP_APPLIED.load(Ordering::Relaxed)
        ));
    }
    if AI_ANTI_WATERWORLD_ENABLED.load(Ordering::Relaxed) {
        out.push_str(&format!(
            "AntiWaterworld : Convoy defense, sea-zone avoidance & garrison/expeditionary hygiene active (applied={})\n",
            AI_ANTI_WATERWORLD_APPLIED.load(Ordering::Relaxed)
        ));
    }
    if AI_SMART_TEMPLATES_ENABLED.load(Ordering::Relaxed) {
        out.push_str(&format!(
            "SmartTemplates : {} year/tech/industry meta template targets served (ready={}, defines_applied={})\n",
            AI_SMART_TEMPLATES_SERVED.load(Ordering::Relaxed),
            SMART_TEMPLATES_READY.load(Ordering::Relaxed),
            AI_SMART_TEMPLATES_APPLIED.load(Ordering::Relaxed)
        ));
    }
    out.push_str(&format!(
        "NDefResolver   : {} defines scanned in .text | {} auto-resolved by name+type | {} fallback\n",
        NDEF_SCANNED_TOTAL.load(Ordering::Relaxed),
        NDEF_AUTO_RESOLVED.load(Ordering::Relaxed),
        NDEF_FALLBACK_USED.load(Ordering::Relaxed)
    ));
    if AI_SMART_ARMOR_ENABLED.load(Ordering::Relaxed) {
        out.push_str(&format!(
            "SmartArmor     : {} industrial-scaled armor/mech strategy queries adjusted (defines_applied={})\n",
            AI_ARMOR_STRATEGY_BOOSTS.load(Ordering::Relaxed),
            AI_SMART_ARMOR_DEFINES_APPLIED.load(Ordering::Relaxed)
        ));
    }
    if AI_SMART_PEACE_ENABLED.load(Ordering::Relaxed) {
        out.push_str(&format!(
            "SmartPeace     : {} peace conference state scores adjusted for border contiguity\n",
            PEACE_BORDERGORE_ADJUSTS.load(Ordering::Relaxed)
        ));
    }
    if AI_THROTTLE_MINORS_ENABLED.load(Ordering::Relaxed) {
        out.push_str(&format!(
            "MinorAIThrot   : {} peaceful minor sub-passes skipped | {} active AI passes executed\n",
            MINOR_AI_SKIPPED.load(Ordering::Relaxed),
            MINOR_AI_EXECUTED.load(Ordering::Relaxed)
        ));
    }

    out.push_str("\n--- Top Profiler Zones ---\n");
    out.push_str(&format!(
        "{:<44} {:>8} {:>9} {:>8} {:>9} {:>9} {:>7}\n",
        "Zone", "Calls", "Total ms", "Avg us", "Main ms", "Work ms", "%Wall"
    ));
    for (name, calls, total, _max, main, worker) in zones.iter().take(20) {
        let total_ms = *total as f64 / 1e6;
        let avg_us = (*total as f64 / *calls as f64) / 1e3;
        let main_ms = *main as f64 / 1e6;
        let work_ms = *worker as f64 / 1e6;
        let pct_wall = (main_ms / (wall_s * 1000.0)) * 100.0;
        let short_name: String = name.chars().take(44).collect();
        out.push_str(&format!(
            "{:<44} {:>8} {:>9.2} {:>8.1} {:>9.2} {:>9.2} {:>6.1}%\n",
            short_name, calls, total_ms, avg_us, main_ms, work_ms, pct_wall
        ));
    }

    if SAMPLE_ENABLED.load(Ordering::Relaxed) {
        let tm = TOTAL_SAMPLES_MAIN.load(Ordering::Relaxed);
        let tw = TOTAL_SAMPLES_WORK.load(Ordering::Relaxed);
        let mut main_hot: Vec<(usize, u64)> = Vec::new();
        let mut work_hot: Vec<(usize, u64)> = Vec::new();
        for s in &SAMPLES {
            let k = s.key.load(Ordering::Relaxed);
            if k == 0 {
                continue;
            }
            let mh = s.main_hits.load(Ordering::Relaxed);
            let wh = s.worker_hits.load(Ordering::Relaxed);
            if mh > 0 {
                main_hot.push((k, mh));
            }
            if wh > 0 {
                work_hot.push((k, wh));
            }
        }
        main_hot.sort_by(|a, b| b.1.cmp(&a.1));
        work_hot.sort_by(|a, b| b.1.cmp(&a.1));
        let format_sample_key = |k: usize| -> String {
            if (k & 0x8000_0000_0000_0000) == 0 {
                return format!("hoi4+{:#010x}", k);
            }
            let raw_rip = k & 0x7fff_ffff_ffff_ffff;
            let mut info = DlInfo {
                dli_fname: std::ptr::null(),
                dli_fbase: std::ptr::null_mut(),
                dli_sname: std::ptr::null(),
                dli_saddr: std::ptr::null_mut(),
            };
            if unsafe { dladdr(raw_rip as *const c_void, &mut info) } != 0
                && !info.dli_fname.is_null()
            {
                let full = unsafe { CStr::from_ptr(info.dli_fname) }.to_string_lossy();
                let lib = full.rsplit('/').next().unwrap_or(&full);
                if !info.dli_sname.is_null() {
                    let sym = unsafe { CStr::from_ptr(info.dli_sname) }.to_string_lossy();
                    let short_sym: String = sym.chars().take(28).collect();
                    return format!("[{}:{}]", lib, short_sym);
                }
                let foff = raw_rip.saturating_sub(info.dli_fbase as usize);
                return format!("[{}+{:#x}]", lib, foff);
            }
            format!("[EXT+{:#x}]", raw_rip)
        };
        out.push_str(&format!(
            "\n--- SIGPROF 250Hz Main-Thread Hotspots (total={}) ---\n",
            tm
        ));
        for (k, h) in main_hot.iter().take(15) {
            let pct = (*h as f64 / tm.max(1) as f64) * 100.0;
            let label = format_sample_key(*k);
            out.push_str(&format!("  {:<36} {:>6} hits ({:>5.1}%)\n", label, h, pct));
        }
        out.push_str(&format!(
            "\n--- SIGPROF 250Hz Worker-Thread Hotspots (total={}) ---\n",
            tw
        ));
        for (k, h) in work_hot.iter().take(15) {
            let pct = (*h as f64 / tw.max(1) as f64) * 100.0;
            let label = format_sample_key(*k);
            out.push_str(&format!("  {:<36} {:>6} hits ({:>5.1}%)\n", label, h, pct));
        }
    }

    let threads = read_per_thread_cpu();
    out.push_str(&format!(
        "\n--- Top 10 Threads (cumulative CPU, total threads={}) ---\n",
        threads.len()
    ));
    for (comm, tid, ticks) in threads.iter().take(10) {
        out.push_str(&format!(
            "  tid={:<7} {:<20} {:.2} s CPU\n",
            tid,
            comm,
            *ticks as f64 / 100.0
        ));
    }
    out.push_str("=============================================================\n");

    log_block(&out);
}

// ============================================================================
// Safe In-Memory Patching & Executable Trampoline Builder
// ============================================================================
unsafe fn patch_bytes(addr: usize, bytes: &[u8]) -> bool {
    let page_size = 4096usize;
    let start_page = addr & !(page_size - 1);
    let end_page = (addr + bytes.len() + page_size - 1) & !(page_size - 1);
    let len = end_page - start_page;

    unsafe {
        if mprotect(
            start_page as *mut c_void,
            len,
            PROT_READ | PROT_WRITE | PROT_EXEC,
        ) != 0
        {
            return false;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), addr as *mut u8, bytes.len());
        let _ = mprotect(start_page as *mut c_void, len, PROT_READ | PROT_EXEC);
    }
    true
}

unsafe fn verify_sig(addr: usize, expected: &[u8]) -> bool {
    let slice = unsafe { std::slice::from_raw_parts(addr as *const u8, expected.len()) };
    slice == expected
}

unsafe fn install_abs_jmp(addr: usize, target: usize) -> bool {
    let mut patch = [0u8; 14];
    patch[0] = 0xff;
    patch[1] = 0x25;
    patch[2..6].copy_from_slice(&0u32.to_le_bytes());
    patch[6..14].copy_from_slice(&(target as u64).to_le_bytes());
    unsafe { patch_bytes(addr, &patch) }
}

unsafe fn install_trampoline_hook(
    func_addr: usize,
    expected_prologue: &[u8],
    hook_target: usize,
) -> Option<usize> {
    let plen = expected_prologue.len();
    assert!(plen >= 14);
    if !unsafe { verify_sig(func_addr, expected_prologue) } {
        return None;
    }

    let tramp = unsafe {
        mmap(
            std::ptr::null_mut(),
            4096,
            PROT_READ | PROT_WRITE | PROT_EXEC,
            MAP_PRIVATE | MAP_ANONYMOUS,
            -1,
            0,
        )
    };
    if tramp.is_null() || tramp as isize == -1 {
        return None;
    }

    let tramp_ptr = tramp as *mut u8;
    unsafe {
        std::ptr::copy_nonoverlapping(expected_prologue.as_ptr(), tramp_ptr, plen);
        let ret_addr = (func_addr + plen) as u64;
        let jmp = tramp_ptr.add(plen);
        *jmp.add(0) = 0xff;
        *jmp.add(1) = 0x25;
        std::ptr::copy_nonoverlapping(0u32.to_le_bytes().as_ptr(), jmp.add(2), 4);
        std::ptr::copy_nonoverlapping(ret_addr.to_le_bytes().as_ptr(), jmp.add(6), 8);
    }

    let mut patch = vec![0x90u8; plen];
    patch[0] = 0xff;
    patch[1] = 0x25;
    patch[2..6].copy_from_slice(&0u32.to_le_bytes());
    patch[6..14].copy_from_slice(&(hook_target as u64).to_le_bytes());

    if !unsafe { patch_bytes(func_addr, &patch) } {
        return None;
    }
    Some(tramp as usize)
}

unsafe extern "C" fn find_main_base_cb(
    info: *mut DlPhdrInfo,
    _size: usize,
    data: *mut c_void,
) -> c_int {
    let info = unsafe { &*info };
    if !info.dlpi_name.is_null() {
        let first = unsafe { *info.dlpi_name };
        if first == 0 {
            let base = info.dlpi_addr;
            let out = unsafe { &mut *(data as *mut usize) };
            *out = base;
            if !info.dlpi_phdr.is_null() {
                let n = info.dlpi_phnum as usize;
                for i in 0..n {
                    let ph = unsafe { &*info.dlpi_phdr.add(i) };
                    if ph.p_type != 1 {
                        // PT_LOAD = 1
                        continue;
                    }
                    let start = base.wrapping_add(ph.p_vaddr as usize);
                    let end = start.wrapping_add(ph.p_memsz as usize);
                    let pf_x = (ph.p_flags & 1) != 0;
                    let pf_w = (ph.p_flags & 2) != 0;
                    if pf_x && !pf_w {
                        MOD_TEXT_START.store(start, Ordering::Release);
                        MOD_TEXT_END.store(end, Ordering::Release);
                    } else if !pf_x && !pf_w && ph.p_vaddr > 0 {
                        // Main .rodata PT_LOAD (vaddr > 0 skips ELF header segment)
                        MOD_RO_START.store(start, Ordering::Release);
                        MOD_RO_END.store(end, Ordering::Release);
                    } else if pf_w {
                        MOD_DATA_START.store(start, Ordering::Release);
                        MOD_DATA_END.store(end, Ordering::Release);
                    }
                }
            }
            return 1;
        }
    }
    0
}

fn find_pie_base() -> usize {
    let mut base: usize = 0;
    unsafe {
        dl_iterate_phdr(find_main_base_cb, (&mut base as *mut usize) as *mut c_void);
    }
    base
}

// ============================================================================
// Configuration (.ini + Env Vars) & Library Constructor (.init_array)
// ============================================================================
fn load_ini_map() -> Vec<(String, String)> {
    let mut candidates: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(p) = std::env::var("HOI4_ACCEL_INI") {
        candidates.push(std::path::PathBuf::from(p));
    }
    candidates.push(std::path::PathBuf::from("hoi4_accel.ini"));

    let mut info = DlInfo {
        dli_fname: std::ptr::null(),
        dli_fbase: std::ptr::null_mut(),
        dli_sname: std::ptr::null(),
        dli_saddr: std::ptr::null_mut(),
    };
    if unsafe { dladdr(hoi4_accel_init as *const c_void, &mut info) } != 0
        && !info.dli_fname.is_null()
    {
        let so_str = unsafe { CStr::from_ptr(info.dli_fname) }.to_string_lossy();
        let so_path = std::path::Path::new(so_str.as_ref());
        if let Some(dir) = so_path.parent() {
            candidates.push(dir.join("hoi4_accel.ini"));
            if let Some(p1) = dir.parent() {
                if let Some(p2) = p1.parent() {
                    candidates.push(p2.join("hoi4_accel.ini"));
                }
            }
        }
    }

    for path in candidates {
        if let Ok(txt) = fs::read_to_string(&path) {
            let mut pairs = Vec::new();
            for raw_line in txt.lines() {
                let no_comment = raw_line
                    .split([';', '#'])
                    .next()
                    .unwrap_or("")
                    .trim();
                if no_comment.is_empty() || no_comment.starts_with('[') {
                    continue;
                }
                if let Some((k, v)) = no_comment.split_once('=') {
                    let key = k.trim().to_ascii_lowercase();
                    let val = v.trim().to_string();
                    if !key.is_empty() && !val.is_empty() {
                        pairs.push((key, val));
                    }
                }
            }
            return pairs;
        }
    }
    Vec::new()
}

unsafe extern "C" fn hoi4_accel_init() {
    let exe = match fs::read_link("/proc/self/exe") {
        Ok(p) => p,
        Err(_) => return,
    };
    if exe.file_name().and_then(|s| s.to_str()) != Some("hoi4") {
        return;
    }

    ACTIVE_FOR_HOI4.store(true, Ordering::Release);
    SESSION_START_NS.store(now_ns(), Ordering::Relaxed);
    MAIN_TID.store(current_tid(), Ordering::Relaxed);
    MAIN_PTHREAD.store(unsafe { pthread_self() }, Ordering::Relaxed);

    // Resolve automatic live log path ($HOI4_ACCEL_LOG or `hoi4_accel.log` next to .so)
    let resolved_log = if let Ok(p) = std::env::var("HOI4_ACCEL_LOG") {
        if !p.trim().is_empty() {
            Some(std::path::PathBuf::from(p.trim()))
        } else {
            None
        }
    } else {
        let mut info = DlInfo {
            dli_fname: std::ptr::null(),
            dli_fbase: std::ptr::null_mut(),
            dli_sname: std::ptr::null(),
            dli_saddr: std::ptr::null_mut(),
        };
        if unsafe { dladdr(hoi4_accel_init as *const c_void, &mut info) } != 0
            && !info.dli_fname.is_null()
        {
            let so_str = unsafe { CStr::from_ptr(info.dli_fname) }.to_string_lossy();
            std::path::Path::new(so_str.as_ref())
                .parent()
                .map(|d| d.join("hoi4_accel.log"))
        } else {
            None
        }
    };
    if let Some(lp) = resolved_log {
        let _ = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&lp);
        let _ = LOG_FILE_PATH.set(lp);
    }

    let base = find_pie_base();
    PIE_BASE.store(base, Ordering::Release);

    let ini_pairs = load_ini_map();
    let cfg_str = |env_k: &str, ini_k: &str| -> Option<String> {
        if let Ok(v) = std::env::var(env_k) {
            if !v.trim().is_empty() {
                return Some(v.trim().to_string());
            }
        }
        for (k, v) in &ini_pairs {
            if k == ini_k {
                return Some(v.clone());
            }
        }
        None
    };
    let cfg_bool = |env_k: &str, ini_k: &str, default: bool| -> bool {
        match cfg_str(env_k, ini_k)
            .map(|s| s.to_ascii_lowercase())
            .as_deref()
        {
            Some("1") | Some("true") | Some("on") => true,
            Some("0") | Some("false") | Some("off") => false,
            _ => default,
        }
    };
    let cfg_u64 = |env_k: &str, ini_k: &str, default: u64| -> u64 {
        cfg_str(env_k, ini_k)
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(default)
    };

    let mut need_scoped_timer = false;
    let light_mode = std::env::var("HOI4_BENCH_LIGHT").as_deref() == Ok("1");
    let noop_mode = cfg_bool("HOI4_ACCEL_NOOP", "noop", false);
    let raw_mode = std::env::var("HOI4_ACCEL_RAW").as_deref() == Ok("1");

    // Resolve preset defaults unless HOI4_ACCEL_NOOP=1 or HOI4_ACCEL_RAW=1
    let preset = cfg_str("HOI4_ACCEL_PRESET", "preset")
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_else(|| {
            if noop_mode || raw_mode {
                "none".into()
            } else {
                "smooth".into()
            }
        });

    log_line(&format!(
        "[hoi4-rust-accel v1.7.0] Attached to hoi4 (pid={}, pie_base={:#x}, preset={}, text={:#x}..{:#x})",
        std::process::id(),
        base,
        preset,
        MOD_TEXT_START.load(Ordering::Relaxed),
        MOD_TEXT_END.load(Ordering::Relaxed),
    ));

    // (target_fps_burst, smooth_midtick_fps, core_opts_enabled)
    let (def_fps, def_smooth, def_core): (u64, u64, bool) = match preset.as_str() {
        "smooth" => (26, 30, true),
        "balanced" => (14, 14, true),
        "turbo" => (6, 6, true),
        "pure" => (0, 30, true),
        _ => (0, 0, false),
    };
    let (def_fast_ev, def_fast_sched, def_no_clk, def_grain, def_aff, def_qlog, def_fsave, def_notel) = (
        def_core, def_core, def_core, def_core, def_core, def_core, def_core, def_core,
    );
    let want_ai_smart_supply = !noop_mode && cfg_bool("HOI4_ACCEL_AI_SMART_SUPPLY", "ai_smart_supply", def_core);
    let want_ai_capture_empty =
        !noop_mode && cfg_bool("HOI4_ACCEL_AI_CAPTURE_EMPTY", "ai_capture_empty", def_core);
    if want_ai_smart_supply {
        AI_SMART_SUPPLY_ENABLED.store(true, Ordering::Release);
    }
    if want_ai_capture_empty {
        AI_CAPTURE_EMPTY_ENABLED.store(true, Ordering::Release);
    }
    if want_ai_smart_supply || want_ai_capture_empty {
        if let Some(tramp_sb) = unsafe {
            install_trampoline_hook(
                base + OFF_FIX_SUPPLY_BOTTLENECKS,
                &SIG_FIX_SUPPLY_BOTTLENECKS,
                hook_fix_supply_bottlenecks as *const () as usize,
            )
        } {
            ORIG_FIX_SUPPLY_BOTTLENECKS.store(tramp_sb, Ordering::Release);
            eprintln!(
                "[hoi4-rust-accel] Enabled Daily AI Logistics & Empty-Tile Capture Hook (FixSupplyBottlenecks @ 0x742d40, supply_hub={}, capture_empty={})",
                want_ai_smart_supply, want_ai_capture_empty
            );
        }
    }
    let want_ai_smart_naval =
        !noop_mode && cfg_bool("HOI4_ACCEL_AI_SMART_NAVAL", "ai_smart_naval", def_core);
    if want_ai_smart_naval {
        AI_SMART_NAVAL_ENABLED.store(true, Ordering::Release);
    }
    let want_ai_smart_air =
        !noop_mode && cfg_bool("HOI4_ACCEL_AI_SMART_AIR", "ai_smart_air", def_core);
    if want_ai_smart_air {
        AI_SMART_AIR_ENABLED.store(true, Ordering::Release);
    }
    let want_ai_smart_economy =
        !noop_mode && cfg_bool("HOI4_ACCEL_AI_SMART_ECONOMY", "ai_smart_economy", def_core);
    if want_ai_smart_economy {
        AI_SMART_ECONOMY_ENABLED.store(true, Ordering::Release);
    }
    let want_ai_division_cap =
        !noop_mode && cfg_bool("HOI4_ACCEL_AI_DIVISION_CAP", "ai_division_cap", def_core);
    if want_ai_division_cap {
        AI_DIVISION_CAP_ENABLED.store(true, Ordering::Release);
        if let Some(tramp_wc) = unsafe {
            install_trampoline_hook(
                base + OFF_CALC_WANTED_UNITS,
                &SIG_CALC_WANTED_UNITS,
                hook_calc_wanted_units as *const () as usize,
            )
        } {
            ORIG_CALC_WANTED_UNITS.store(tramp_wc, Ordering::Release);
            eprintln!(
                "[hoi4-rust-accel] Enabled AiDivisionCap (CCountryAI::CalcWantedUnits @ 0x82d5e0 + 7 anti-spam defines)"
            );
        } else {
            eprintln!(
                "[hoi4-rust-accel] AiDivisionCap: CalcWantedUnits sig mismatch, keeping 7 anti-spam defines active"
            );
        }
    }
    let want_ai_anti_waterworld =
        !noop_mode && cfg_bool("HOI4_ACCEL_AI_ANTI_WATERWORLD", "ai_anti_waterworld", def_core);
    if want_ai_anti_waterworld {
        AI_ANTI_WATERWORLD_ENABLED.store(true, Ordering::Release);
    }
    let want_ai_smart_templates =
        !noop_mode && cfg_bool("HOI4_ACCEL_AI_SMART_TEMPLATES", "ai_smart_templates", def_core);
    if want_ai_smart_templates {
        AI_SMART_TEMPLATES_ENABLED.store(true, Ordering::Release);
        if let Some(tramp_tpl) = unsafe {
            install_trampoline_hook(
                base + OFF_PICK_TARGET_ENTRY,
                &SIG_PICK_TARGET_ENTRY,
                hook_pick_target_entry as *const () as usize,
            )
        } {
            ORIG_PICK_TARGET_ENTRY.store(tramp_tpl, Ordering::Release);
            eprintln!(
                "[hoi4-rust-accel] Enabled AiSmartTemplates (PickTargetEntry @ 0x77f600 + 19 year/tech/industry meta templates)"
            );
        } else {
            eprintln!(
                "[hoi4-rust-accel] AiSmartTemplates: PickTargetEntry sig mismatch, keeping XP/role defines active"
            );
        }
    }
    let mut want_ai_smart_airbase =
        !noop_mode && cfg_bool("HOI4_ACCEL_AI_SMART_AIRBASE", "ai_smart_airbase", def_core);
    if want_ai_smart_airbase {
        if let Some(tramp_ab) = unsafe {
            install_trampoline_hook(
                base + OFF_GET_BLDG_QUEUE_PRIO,
                &SIG_GET_BLDG_QUEUE_PRIO,
                hook_get_bldg_queue_prio as *const () as usize,
            )
        } {
            ORIG_GET_BLDG_QUEUE_PRIO.store(tramp_ab, Ordering::Release);
            AI_SMART_AIRBASE_ENABLED.store(true, Ordering::Release);
            eprintln!(
                "[hoi4-rust-accel] Enabled AiSmartAirbase (CAIConstruction::GetBuildingQueuePrio @ 0x74f4d0)"
            );
        } else {
            want_ai_smart_airbase = false;
        }
    }
    let want_ai_tactical_prudence = !noop_mode
        && cfg_bool(
            "HOI4_ACCEL_AI_TACTICAL_PRUDENCE",
            "ai_tactical_prudence",
            def_core,
        );
    if want_ai_tactical_prudence {
        AI_TACTICAL_PRUDENCE_ENABLED.store(true, Ordering::Release);
        unsafe {
            if verify_sig(base + OFF_EMPTY_TILE_SIG, &SIG_EMPTY_TILE_BRANCH)
                && patch_bytes(base + OFF_EMPTY_TILE_PATCH, &[0x90, 0x90])
            {
                EMPTY_TILE_FIX_APPLIED.store(true, Ordering::Release);
                eprintln!(
                    "[hoi4-rust-accel] Enabled Empty-Tile Stall Fix (CUnitOrder @ 0x2569860 -> NOP; CanMoveIntoProvince intact)"
                );
            }
        }
    }
    let mut want_ai_smart_armor =
        !noop_mode && cfg_bool("HOI4_ACCEL_AI_SMART_ARMOR", "ai_smart_armor", def_core);
    if want_ai_smart_armor {
        unsafe {
            let strat_slot = base + OFF_STRATEGY_STORE_VT + OFF_STRATEGY_GET_VAL_SLOT;
            let cur_strat = *(strat_slot as *const usize);
            if cur_strat == base + OFF_STRATEGY_GET_VAL_FN {
                ORIG_GET_STRATEGY_VALUE.store(cur_strat, Ordering::Release);
                if patch_rodata_ptr(strat_slot, hook_get_strategy_value as *const () as usize) {
                    AI_SMART_ARMOR_ENABLED.store(true, Ordering::Release);
                    eprintln!(
                        "[hoi4-rust-accel] Enabled AiSmartArmor (CAIStrategyStore::GetStrategyValue vtable @ 0x434ea90+0x28)"
                    );
                } else {
                    want_ai_smart_armor = false;
                }
            } else {
                want_ai_smart_armor = false;
            }
        }
    }
    let mut want_ai_smart_peace =
        !noop_mode && cfg_bool("HOI4_ACCEL_AI_SMART_PEACE", "ai_smart_peace", def_core);
    if want_ai_smart_peace {
        if unsafe { verify_sig(base + OFF_PEACE_IS_STATE_CLAIMED, &SIG_PEACE_IS_STATE_CLAIMED) } {
            if let Some(tramp_pc) = unsafe {
                install_trampoline_hook(
                    base + OFF_PEACE_CALC_STATE_SCORE,
                    &SIG_PEACE_CALC_STATE_SCORE,
                    hook_peace_calc_state_score as *const () as usize,
                )
            } {
                ORIG_PEACE_CALC_STATE_SCORE.store(tramp_pc, Ordering::Release);
                AI_SMART_PEACE_ENABLED.store(true, Ordering::Release);
                eprintln!(
                    "[hoi4-rust-accel] Enabled AiSmartPeace (anti-bordergore CPeaceWinnerAi::CalcStateActionScore @ 0xeafef0)"
                );
            } else {
                want_ai_smart_peace = false;
            }
        } else {
            want_ai_smart_peace = false;
        }
    }

    let bench_hrs = cfg_u64("HOI4_BENCH_HOURS", "bench_hours", 0);
    if bench_hrs > 0 {
        BENCH_MAX_HOURS.store(bench_hrs, Ordering::Relaxed);
        BENCH_WARMUP_HOURS.store(cfg_u64("HOI4_BENCH_WARMUP", "bench_warmup", 24), Ordering::Relaxed);
        COLLECT_ZONES.store(true, Ordering::Relaxed);
        need_scoped_timer = true;
    }
    if cfg_bool("HOI4_ACCEL_PROFILE", "profile", false) {
        COLLECT_ZONES.store(true, Ordering::Relaxed);
        BENCH_START_NS.store(now_ns(), Ordering::Relaxed);
        BENCH_START_CPU_NS.store(now_cpu_ns(), Ordering::Relaxed);
        BENCH_RECORDING.store(true, Ordering::Release);
        need_scoped_timer = true;
    }

    // Breakthrough 1: Render-Aware Multi-Tick Speed-5 Bursting (also drives lazy AI NDefines init)
    let target_fps = if noop_mode {
        0
    } else {
        cfg_u64("HOI4_ACCEL_TARGET_FPS", "target_fps", def_fps)
    };
    let need_session_hook = (target_fps >= 1 && target_fps <= 240)
        || BENCH_MAX_HOURS.load(Ordering::Relaxed) > 0
        || COLLECT_ZONES.load(Ordering::Relaxed)
        || want_ai_smart_supply
        || want_ai_capture_empty
        || want_ai_smart_airbase
        || want_ai_tactical_prudence
        || want_ai_smart_naval
        || want_ai_smart_air
        || want_ai_smart_economy
        || want_ai_division_cap
        || want_ai_anti_waterworld
        || want_ai_smart_templates
        || want_ai_smart_armor
        || want_ai_smart_peace;
    if need_session_hook {
        let frame_ns = if target_fps >= 1 && target_fps <= 240 {
            1_000_000_000 / target_fps
        } else {
            0
        };
        let max_burst = cfg_u64("HOI4_ACCEL_MAX_BURST", "max_burst", 16).clamp(1, 64);
        MAX_BURST_TICKS.store(max_burst, Ordering::Relaxed);
        if unsafe { verify_sig(base + OFF_GAMESTATE_TICK_CLOCK, &SIG_TICK_CLOCK) } {
            if let Some(tramp) = unsafe {
                install_trampoline_hook(
                    base + OFF_SESSION_UPDATE,
                    &SIG_SESSION_UPDATE,
                    hook_session_update as *const () as usize,
                )
            } {
                ORIG_SESSION_UPDATE.store(tramp, Ordering::Release);
                TARGET_FRAME_NS.store(frame_ns, Ordering::Release);
                if frame_ns > 0 {
                    need_scoped_timer = true;
                    eprintln!(
                        "[hoi4-rust-accel] Enabled Render-Aware Speed-5 Bursting (preset={}, target={} FPS, max_burst={})",
                        preset, target_fps, max_burst
                    );
                }
            }
        }
    }

    // Breakthrough 4: Anti-Freeze Mid-Tick Frame Pacer (ShouldRenderMidTick @ 0x20b07a0)
    let smooth_fps = if noop_mode {
        0
    } else {
        cfg_u64("HOI4_ACCEL_SMOOTH_FPS", "smooth_fps", def_smooth)
    };
    if smooth_fps >= 1 && smooth_fps <= 240 {
        unsafe {
            if verify_sig(base + OFF_SHOULD_RENDER_MIDTICK, &SIG_SHOULD_RENDER_MIDTICK)
                && install_abs_jmp(
                    base + OFF_SHOULD_RENDER_MIDTICK,
                    hook_should_render_mid_tick as *const () as usize,
                )
            {
                SMOOTH_FPS.store(smooth_fps, Ordering::Release);
                eprintln!(
                    "[hoi4-rust-accel] Enabled Mid-Tick Anti-Freeze Frame Pacer (smooth={} FPS, camera=60 FPS)",
                    smooth_fps
                );
            }
        }
    }

    // Breakthrough 2: Pure Rust Zen-3 Branchless CModifier::GetValue (enabled in core presets in v1.0)
    if !noop_mode && cfg_bool("HOI4_ACCEL_FAST_MOD", "fast_mod", def_core) {
        if let Ok(v) = std::env::var("HOI4_ACCEL_VERIFY_MOD") {
            if let Ok(n) = v.parse::<u64>() {
                VERIFY_MOD_REMAINING.store(n, Ordering::Relaxed);
            }
        }
        let mod_hook = if VERIFY_MOD_REMAINING.load(Ordering::Relaxed) > 0 {
            hook_modifier_get_value_verify as *const () as usize
        } else {
            hook_modifier_get_value_pure as *const () as usize
        };
        if let Some(tramp) = unsafe {
            install_trampoline_hook(
                base + OFF_MODIFIER_GET_VAL,
                &SIG_MODIFIER_GET_VAL,
                mod_hook,
            )
        } {
            ORIG_MODIFIER_GET_VAL.store(tramp, Ordering::Release);
            FAST_MOD_ENABLED.store(true, Ordering::Release);
            eprintln!(
                "[hoi4-rust-accel] Replaced CModifier::GetValue (0x2241b00) with Rust branchless CMOV binary search"
            );
        }
    }

    // Breakthrough 3: Adaptive Country-Loop Grain
    if !noop_mode && cfg_bool("HOI4_ACCEL_COUNTRY_GRAIN", "country_grain", def_grain) {
        if let Some(tramp) = unsafe {
            install_trampoline_hook(
                base + OFF_PARFOR_RANGE_INIT,
                &SIG_PARFOR_RANGE,
                hook_parfor_range_init as *const () as usize,
            )
        } {
            ORIG_PARFOR_RANGE_INIT.store(tramp, Ordering::Release);
            COUNTRY_GRAIN_ENABLED.store(true, Ordering::Release);
            eprintln!(
                "[hoi4-rust-accel] Enabled Adaptive Country-Loop Grain (17..=220 -> chunk=1)"
            );
        }
    }

    // v1.0 Module 11: Lock-Free Slab + TLS Magazine Allocator (CPdxNewDeleteAllocator @ 0x4349510)
    if !noop_mode && cfg_bool("HOI4_ACCEL_FAST_ALLOC", "fast_alloc", def_core) {
        unsafe {
            let alloc_slot = base + OFF_PDX_ALLOC_VT + OFF_PDX_ALLOC_SLOT;
            let free_slot = base + OFF_PDX_ALLOC_VT + OFF_PDX_FREE_SLOT;
            let cur_alloc = *(alloc_slot as *const usize);
            let cur_free = *(free_slot as *const usize);
            if cur_alloc == base + OFF_PDX_ALLOC_FN
                && cur_free == base + OFF_PDX_FREE_FN
                && init_slab_arena()
            {
                ORIG_PDX_ALLOC.store(cur_alloc, Ordering::Release);
                ORIG_PDX_FREE.store(cur_free, Ordering::Release);
                if patch_rodata_ptr(alloc_slot, hook_pdx_alloc as *const () as usize)
                    && patch_rodata_ptr(free_slot, hook_pdx_free as *const () as usize)
                {
                    FAST_ALLOC_ENABLED.store(true, Ordering::Release);
                    eprintln!(
                        "[hoi4-rust-accel] Enabled FastAlloc (128 MB lock-free slab + TLS magazine on CPdxNewDeleteAllocator)"
                    );
                }
            }
        }
    }

    // v1.0 Module 12: Civil War Freeze Fix (CCivilWarSetup::Execute + CInGameIdler map rebuild coalescer)
    if !noop_mode && cfg_bool("HOI4_ACCEL_CIVIL_WAR_FIX", "civil_war_fix", def_core) {
        unsafe {
            let idler_slot = base + OFF_INGAME_IDLER_VT + OFF_IDLER_MAP_REBUILD_SLOT;
            let cur_rebuild = *(idler_slot as *const usize);
            if cur_rebuild == base + OFF_IDLER_MAP_REBUILD_FN {
                if let Some(tramp_cw) = install_trampoline_hook(
                    base + OFF_CW_SETUP_EXEC,
                    &SIG_CW_SETUP_EXEC,
                    hook_cw_setup_exec as *const () as usize,
                ) {
                    ORIG_CW_SETUP_EXEC.store(tramp_cw, Ordering::Release);
                    ORIG_IDLER_MAP_REBUILD.store(cur_rebuild, Ordering::Release);
                    if patch_rodata_ptr(idler_slot, hook_idler_map_rebuild as *const () as usize) {
                        CIVIL_WAR_FIX_ENABLED.store(true, Ordering::Release);
                        eprintln!(
                            "[hoi4-rust-accel] Enabled CivilWarFix (coalesced per-state CInGameIdler map/supply rebuilds)"
                        );
                    }
                }
            }
        }
    }

    // v1.0 Module 14: Dormant Peaceful Minor AI Hourly Throttling (CCountryAI @ 0x434b3b8)
    if !noop_mode && cfg_bool("HOI4_ACCEL_AI_THROTTLE_MINORS", "ai_throttle_minors", def_core) {
        unsafe {
            let p1_slot = base + OFF_COUNTRY_AI_VT + OFF_COUNTRY_AI_PASS1_SLOT;
            let p2_slot = base + OFF_COUNTRY_AI_VT + OFF_COUNTRY_AI_PASS2_SLOT;
            let cur_p1 = *(p1_slot as *const usize);
            let cur_p2 = *(p2_slot as *const usize);
            if cur_p1 == base + OFF_COUNTRY_AI_PASS1_FN && cur_p2 == base + OFF_COUNTRY_AI_PASS2_FN {
                ORIG_COUNTRY_AI_PASS1.store(cur_p1, Ordering::Release);
                ORIG_COUNTRY_AI_PASS2.store(cur_p2, Ordering::Release);
                if patch_rodata_ptr(p1_slot, hook_country_ai_pass1 as *const () as usize)
                    && patch_rodata_ptr(p2_slot, hook_country_ai_pass2 as *const () as usize)
                {
                    AI_THROTTLE_MINORS_ENABLED.store(true, Ordering::Release);
                    eprintln!(
                        "[hoi4-rust-accel] Enabled AiThrottleMinors (staggered 4h cadence strictly for peaceful <12-state non-major AI minors)"
                    );
                }
            }
        }
    }

    let env_bool = |env_k: &str, ini_k: &str, default: bool| -> bool {
        cfg_bool(env_k, ini_k, default)
    };

    if !noop_mode {
        if let Some(v) = cfg_str("HOI4_ACCEL_THREADS", "threads") {
            if let Ok(n) = v.parse::<i32>() {
                if n >= 2 {
                    OVERRIDE_THREADS.store(n, Ordering::Relaxed);
                }
            }
        }
        if let Some(v) = cfg_str("HOI4_ACCEL_SPIN", "spin") {
            if let Ok(n) = v.parse::<u32>() {
                SPIN_ITERS.store(n, Ordering::Relaxed);
            }
        }
        if env_bool("HOI4_ACCEL_AFFINITY", "affinity", def_aff) {
            init_cpu_topology();
            AFFINITY_ENABLED.store(true, Ordering::Release);
            let _ = pin_current_thread_to_cpu(0);
            eprintln!(
                "[hoi4-rust-accel] Enabled topology-aware Zen-3 core pinning (main=CPU0, {} worker slots, {} bg slots)",
                TOPO_WORKER_LEN.load(Ordering::Relaxed),
                TOPO_BG_LEN.load(Ordering::Relaxed)
            );
        }
    }

    if need_scoped_timer {
        let mut ok_count = 0;
        unsafe {
            if verify_sig(base + OFF_SCOPED_TIMER_CTOR, &SIG_PUSH_RBP_4157_4156)
                && verify_sig(base + OFF_SCOPED_TIMER_DTOR, &SIG_DTOR_5350_4883)
            {
                if install_abs_jmp(
                    base + OFF_SCOPED_TIMER_CTOR,
                    hook_scoped_timer_ctor as *const () as usize,
                ) && install_abs_jmp(
                    base + OFF_SCOPED_TIMER_DTOR,
                    hook_scoped_timer_dtor as *const () as usize,
                ) {
                    ok_count += 2;
                }
            }
            if COLLECT_ZONES.load(Ordering::Relaxed)
                && !light_mode
                && verify_sig(base + OFF_THREAD_PROF_CTOR, &SIG_PUSH_RBP_4157_4156)
                && verify_sig(base + OFF_THREAD_PROF_DTOR, &SIG_DTOR_5350_4883)
            {
                if install_abs_jmp(
                    base + OFF_THREAD_PROF_CTOR,
                    hook_thread_prof_ctor as *const () as usize,
                ) && install_abs_jmp(
                    base + OFF_THREAD_PROF_DTOR,
                    hook_thread_prof_dtor as *const () as usize,
                ) {
                    ok_count += 2;
                }
            }
        }
        eprintln!(
            "[hoi4-rust-accel] Timer hooks: {} installed (light={})",
            ok_count, light_mode
        );
    }

    if std::env::var("HOI4_ACCEL_SAMPLE").as_deref() == Ok("1") {
        SAMPLE_ENABLED.store(true, Ordering::Relaxed);
        install_sigprof_sampler();
        eprintln!("[hoi4-rust-accel] Enabled 250Hz SIGPROF RIP sampler");
    }

    let req_threads = OVERRIDE_THREADS.load(Ordering::Relaxed);
    if req_threads >= 2 {
        unsafe {
            if verify_sig(base + OFF_HW_CONC_MIN4, &SIG_HW_CONC_MIN4)
                && install_abs_jmp(
                    base + OFF_HW_CONC_MIN4,
                    hook_hw_conc_min4 as *const () as usize,
                )
            {
                eprintln!(
                    "[hoi4-rust-accel] Overrode hw_conc_min4() -> {} (~{} workers)",
                    req_threads,
                    req_threads - 1
                );
            }
        }
    }

    if !noop_mode && env_bool("HOI4_ACCEL_FAST_EVENT", "fast_event", def_fast_ev) {
        let mut ok = 0;
        unsafe {
            let targets: [(usize, &[u8], usize); 8] = [
                (
                    OFF_WAIT_AUTO1,
                    &SIG_PUSH_RBP_4157_4156,
                    hook_event_wait_auto as *const () as usize,
                ),
                (
                    OFF_WAIT_AUTO2,
                    &SIG_PUSH_RBP_4157_4156,
                    hook_event_wait_auto as *const () as usize,
                ),
                (
                    OFF_WAKE_N,
                    &SIG_PUSH_RBP_4157_4156,
                    hook_pool_wake_n as *const () as usize,
                ),
                (
                    OFF_WAKE_ONE,
                    &SIG_PUSH_RBP_4157_4156,
                    hook_pool_wake_one_or_all as *const () as usize,
                ),
                (
                    OFF_SIGNAL,
                    &SIG_SIGNAL_ISSIG,
                    hook_event_signal as *const () as usize,
                ),
                (
                    OFF_WAIT_MAN,
                    &SIG_PUSH_RBP_4157_4156,
                    hook_event_wait_manual as *const () as usize,
                ),
                (
                    OFF_IS_SIG,
                    &SIG_SIGNAL_ISSIG,
                    hook_event_is_signaled as *const () as usize,
                ),
                (
                    OFF_RESET,
                    &SIG_RESET,
                    hook_event_reset as *const () as usize,
                ),
            ];
            for (off, sig, dst) in targets {
                if verify_sig(base + off, sig) && install_abs_jmp(base + off, dst) {
                    ok += 1;
                }
            }
        }
        if ok == 8 {
            FAST_EVENT_ENABLED.store(true, Ordering::Release);
            eprintln!(
                "[hoi4-rust-accel] Installed 8/8 lock-free Rust futex scheduler hooks (spin={})",
                SPIN_ITERS.load(Ordering::Relaxed)
            );
        }
    }

    // Breakthrough 8: Lock-Free Zero-Bounce Rust Worker Scheduler (PopTaskOrWait @ 0x3666d70)
    if !noop_mode && env_bool("HOI4_ACCEL_FAST_SCHED", "fast_sched", def_fast_sched) {
        unsafe {
            if verify_sig(base + OFF_POP_TASK_OR_WAIT, &SIG_POP_TASK_OR_WAIT)
                && install_abs_jmp(
                    base + OFF_POP_TASK_OR_WAIT,
                    hook_pop_task_or_wait as *const () as usize,
                )
            {
                FAST_SCHED_ENABLED.store(true, Ordering::Release);
                eprintln!(
                    "[hoi4-rust-accel] Replaced PopTaskOrWait (0x3666d70) with lock-free zero-bounce Rust scheduler"
                );
            }
        }
    }

    // Breakthrough 9: Lock-Free FastTaskWait (CTask::Wait @ 0x3662b10)
    if !noop_mode && env_bool("HOI4_ACCEL_FAST_WAIT", "fast_wait", def_fast_sched) {
        unsafe {
            if verify_sig(base + OFF_TASK_WAIT, &SIG_TASK_WAIT)
                && install_abs_jmp(
                    base + OFF_TASK_WAIT,
                    hook_task_wait as *const () as usize,
                )
            {
                FAST_TASK_WAIT_ENABLED.store(true, Ordering::Release);
                eprintln!(
                    "[hoi4-rust-accel] Replaced CTask::Wait (0x3662b10) — eliminated sched_yield() trap loop"
                );
            }
        }
    }

    // Breakthrough 10: Elide hoi4 internal sched_yield@plt spin-wait kernel traps (0x20ff554 + 5 clones)
    if !noop_mode && env_bool("HOI4_ACCEL_FAST_YIELD", "fast_yield", def_fast_sched) {
        unsafe {
            if verify_sig(base + OFF_SCHED_YIELD_PLT, &SIG_SCHED_YIELD_PLT)
                && install_abs_jmp(
                    base + OFF_SCHED_YIELD_PLT,
                    hook_hoi4_sched_yield as *const () as usize,
                )
            {
                FAST_YIELD_ENABLED.store(true, Ordering::Release);
                eprintln!(
                    "[hoi4-rust-accel] Patched hoi4 sched_yield@plt (0x5140d0) — eliminated 8 spin-wait syscall loops"
                );
            }
        }
    }

    if !noop_mode && env_bool("HOI4_ACCEL_NO_JOB_CLOCK", "no_job_clock", def_no_clk) {
        unsafe {
            if verify_sig(base + OFF_EXEC_TASK_NOW1, &SIG_EXEC_TASK_NOW1)
                && verify_sig(base + OFF_EXEC_TASK_NOW2, &SIG_EXEC_TASK_NOW2)
            {
                let nop5 = [0x90u8; 5];
                let nop41 = [0x90u8; 41];
                if patch_bytes(base + OFF_EXEC_TASK_NOW1, &nop5)
                    && patch_bytes(base + OFF_EXEC_TASK_NOW2, &nop41)
                {
                    NO_JOB_CLOCK_ENABLED.store(true, Ordering::Release);
                    eprintln!(
                        "[hoi4-rust-accel] Patched ExecuteTask per-job clock_gettime + lock add"
                    );
                }
            }
        }
    }

    // Breakthrough 5: Lock-Free error.log Spam Deduplicator
    if !noop_mode && env_bool("HOI4_ACCEL_QUIET_LOG", "quiet_log", def_qlog) {
        unsafe {
            if verify_sig(base + OFF_SET_LOGGER, &SIG_SET_LOGGER)
                && install_abs_jmp(base + OFF_SET_LOGGER, hook_set_logger as *const () as usize)
            {
                // Wrap any logger already installed before our constructor
                let cur_logger = *((base + OFF_G_LOGGER_PTR) as *const *mut u8);
                if !cur_logger.is_null() {
                    wrap_logger_vtable(cur_logger);
                }
                QUIET_LOG_ENABLED.store(true, Ordering::Release);
                eprintln!(
                    "[hoi4-rust-accel] Enabled lock-free error.log spam deduplicator (max 8 per error pattern)"
                );
            }
        }
    }

    // Breakthrough 6: Fast Save v2 (skip blocking fsync @ 0x3672b60 + fast zlib level=1 @ 0x359a670)
    if !noop_mode && env_bool("HOI4_ACCEL_FAST_SAVE", "fast_save", def_fsave) {
        unsafe {
            let fsync_ok = verify_sig(base + OFF_FILE_FSYNC, &SIG_FILE_FSYNC)
                && install_abs_jmp(base + OFF_FILE_FSYNC, hook_fast_fsync as *const () as usize);
            let zlib_ok = if let Some(tramp_z) = install_trampoline_hook(
                base + OFF_DEFLATE_INIT2,
                &SIG_DEFLATE_INIT2,
                hook_deflate_init2 as *const () as usize,
            ) {
                ORIG_DEFLATE_INIT2.store(tramp_z, Ordering::Release);
                true
            } else {
                false
            };
            if fsync_ok || zlib_ok {
                FAST_SAVE_ENABLED.store(true, Ordering::Release);
                eprintln!(
                    "[hoi4-rust-accel] Enabled FastSave v2 (skip_fsync={}, fast_zlib_level1={})",
                    fsync_ok, zlib_ok
                );
            }
        }
    }

    // Breakthrough 7: Disable Paradox SDK Telemetry cleanly
    if !noop_mode && env_bool("HOI4_ACCEL_NO_TELEMETRY", "no_telemetry", def_notel) {
        unsafe {
            if verify_sig(base + OFF_TELEMETRY_CALL, &SIG_TELEMETRY_CALL)
                && patch_bytes(base + OFF_TELEMETRY_CALL, &[0x90u8; 5])
            {
                NO_TELEMETRY_ENABLED.store(true, Ordering::Release);
                eprintln!("[hoi4-rust-accel] Disabled Paradox SDK telemetry dispatch");
            }
        }
    }
}

unsafe extern "C" fn hoi4_accel_fini() {
    if !ACTIVE_FOR_HOI4.load(Ordering::Relaxed) {
        return;
    }
    if BENCH_MAX_HOURS.load(Ordering::Relaxed) == 0 && COLLECT_ZONES.load(Ordering::Relaxed) {
        let h = TOTAL_HOURS.load(Ordering::Relaxed);
        if h > 0 && !BENCH_FINISHED.swap(true, Ordering::AcqRel) {
            BENCH_RECORDING.store(false, Ordering::Release);
            emit_report(h);
            return;
        }
    }
    if !BENCH_FINISHED.swap(true, Ordering::AcqRel) {
        let wall_s = (now_ns().saturating_sub(SESSION_START_NS.load(Ordering::Relaxed)).max(1)) as f64 / 1e9;
        let frames = FRAMES_RENDERED.load(Ordering::Relaxed);
        let act_f = ACTIVE_SIM_FRAMES.load(Ordering::Relaxed);
        let act_s = ACTIVE_SIM_NS.load(Ordering::Relaxed) as f64 / 1e9;
        let days = LAST_HB_DAYS_TOTAL.load(Ordering::Relaxed);
        let summary = format!(
            "\n================ HOI4 RUST ACCEL v1.7.0 SESSION SUMMARY ================\n\
             Wall Time      : {:.1} s | Frames: {} | Unpaused FPS: {:.1}\n\
             NDefResolver   : {} scanned | {} auto-resolved | {} fallback\n\
             CaptureEmpty   : {} captured ({} Hub/Port/VP priority)\n\
             SmartSupply    : {} wartime land supply_node hubs queued\n\
             SmartAirbase   : {} air_base boosts | SmartArmor: {} boosts | DivisionCap: {} clamps | SmartTemplates: {} | SmartPeace: {} adjusts\n\
             MinorAIThrot   : {} skipped / {} executed | QuietLog: {} spam suppressed | FastSave v2: {} fsyncs / {} zlib\n\
             Tracked 30d    : {} full game days logged (set profile=1 in hoi4_accel.ini for full zone+SIGPROF breakdown)\n\
             ========================================================================\n",
            wall_s,
            frames,
            if act_s > 0.1 { act_f as f64 / act_s } else { 0.0 },
            NDEF_SCANNED_TOTAL.load(Ordering::Relaxed),
            NDEF_AUTO_RESOLVED.load(Ordering::Relaxed),
            NDEF_FALLBACK_USED.load(Ordering::Relaxed),
            AI_EMPTY_TILES_CAPTURED.load(Ordering::Relaxed),
            AI_EMPTY_VIP_CAPTURES.load(Ordering::Relaxed),
            AI_SUPPLY_HUBS_QUEUED.load(Ordering::Relaxed),
            AIRBASE_PRIO_BOOSTS.load(Ordering::Relaxed),
            AI_ARMOR_STRATEGY_BOOSTS.load(Ordering::Relaxed),
            AI_DIV_CAP_CLAMPS.load(Ordering::Relaxed),
            AI_SMART_TEMPLATES_SERVED.load(Ordering::Relaxed),
            PEACE_BORDERGORE_ADJUSTS.load(Ordering::Relaxed),
            MINOR_AI_SKIPPED.load(Ordering::Relaxed),
            MINOR_AI_EXECUTED.load(Ordering::Relaxed),
            LOG_SUPPRESSED.load(Ordering::Relaxed),
            FSYNC_SKIPPED.load(Ordering::Relaxed),
            ZLIB_FAST_CLAMPS.load(Ordering::Relaxed),
            days,
        );
        log_block(&summary);
    }
}

#[used]
#[unsafe(link_section = ".init_array")]
static INIT_ARRAY: unsafe extern "C" fn() = hoi4_accel_init;

#[used]
#[unsafe(link_section = ".fini_array")]
static FINI_ARRAY: unsafe extern "C" fn() = hoi4_accel_fini;
