//! Mandy's ReLove 1.4.0, GitHub issue #6, for Andrea: the relief of the game's exercise shows on her skin
//! as it does on Lucia's, at her level of now. Her volume is left to the muscle piece's own settings, put
//! on by the game. No data of the game's is written: only what the game reads is answered otherwise.
//!
//! The hooks run on whatever thread makes an outfit ready: no lock, no allocation, no log in them. Each
//! knows its list by a mark of its own thread, kept in a fixed table (`Marks`) and not in thread locals,
//! which may allocate here. `step` writes to the log on the mod's thread.

use std::ptr::{read_volatile, write_volatile};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Threading::GetCurrentThreadId;

use crate::hook::{self, Patch, Regs};
use crate::{mem, settings};

/// The muscle pieces of the game's exercise, by level.
const MUSCLE: [u32; 7] = [0xe321_3548, 0xd3dd_051d, 0x595d_fcfc, 0x7a9c_f563, 0x4f23_a9d1, 0x4eec_8703, 0x60b2_aa8f];
/// Their skin relief names, in the same order.
const MUSCLE_RELIEF: [u32; 7] = [0x16e8_4506, 0x5b2c_9644, 0xad22_b2c5, 0x68fc_27fb, 0xb81f_a1e0, 0x0b4d_677a, 0x88b3_7d85];
/// The weight pieces of the exercise, and the plain one (`LUCIA_PLAIN`).
const WEIGHT: [u32; 3] = [0x0493_f95d, 0x22a1_5897, 0x29a6_278b];
const LUCIA_PLAIN: u32 = 0x9d40_f390;

/// Andrea's skins: the same models and places as Mandy's. Three outfits of Lucia's use them too.
const ANDREA_TORSO: u32 = 0x6675_a3a8;
const ANDREA_LEGS: u32 = 0x06be_d6f8;
const LUCIA_TORSO: u32 = 0x492e_ee75;
const LUCIA_LEGS: u32 = 0x07d2_7af3;

/// The bytes the hooked entry starts with.
const ENTRY: [u8; 7] = [0x55, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55];
/// The routine that makes an outfit ready.
const READY: usize = 0x0279_1fa0;
/// The hooked calls for the relief's name and for its maps.
const NAME_SITE: usize = 0x0279_2cef;
const NAME_OF: usize = 0x0087_4560;
const NAME_SITE_BYTES: [u8; 5] = [0xe8, 0x6c, 0x18, 0x0e, 0xfe];
const MAPS_SITE: usize = 0x0279_0733;
const MAPS_OF: usize = 0x03e4_95e0;
const MAPS_SITE_BYTES: [u8; 5] = [0xe8, 0xa8, 0x8e, 0x6b, 0x01];

/// The list of an outfit made ready.
const LIST_COUNT: usize = 0x114;
const LIST_PIECES: usize = 0x118;
const LIST_EACH: usize = 24;
/// The most pieces a list has.
const MOST: usize = 128;

/// The mark of a thread, set at the entry of G1 for G2 and G3 inside it.
const READY_TRAINED: u8 = 1;

/// Written on the mod's thread only.
static ACTIVE: AtomicBool = AtomicBool::new(false);
static PLACED: AtomicBool = AtomicBool::new(false);
/// What the hooks did, said by `step`.
static READIED: AtomicU64 = AtomicU64::new(0);
static NAMES_SKIPPED: AtomicU64 = AtomicU64::new(0);
static MAPS_LENT: AtomicU64 = AtomicU64::new(0);
/// The last muscle piece seen on Andrea's skin and on another body (0: none).
static MUSCLE_ON_ANDREA: AtomicU32 = AtomicU32::new(0);
static MUSCLE_ELSEWHERE: AtomicU32 = AtomicU32::new(0);
/// Lucia's exercise stats (`frame`); `i64::MIN`: not read.
static STAT_MUSCLE: AtomicI64 = AtomicI64::new(i64::MIN);
static STAT_WEIGHT: AtomicI64 = AtomicI64::new(i64::MIN);

/// A piece of the game's exercise: never another skin of Lucia's to learn.
pub fn is_piece(c: u32) -> bool {
    MUSCLE.contains(&c) || WEIGHT.contains(&c) || c == LUCIA_PLAIN
}

/// A piece of the game's exercise that is to stay on the character (never the plain one).
pub fn kept(c: u32) -> bool {
    MUSCLE.contains(&c) || WEIGHT.contains(&c)
}

fn plausible(a: u64) -> bool {
    (0x1_0000..0x8000_0000_0000).contains(&a)
}

/// The marks of the threads that run the hooks, by their id: a fixed table, never freed, no lock. A thread
/// only writes its own slot; a slot once taken stays that id's. Past `THREADS` threads a new one gets no
/// slot and its lists are taken as untrained (`FULL` counts it).
const THREADS: usize = 256;
static TIDS: [AtomicU32; THREADS] = [const { AtomicU32::new(0) }; THREADS];
static MARKS: [AtomicU8; THREADS] = [const { AtomicU8::new(0) }; THREADS];
static USED: AtomicUsize = AtomicUsize::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);

struct Marks;

impl Marks {
    fn me() -> u32 {
        // SAFETY: reads the calling thread's id, nothing else.
        unsafe { GetCurrentThreadId() }
    }

    fn slot(me: u32, make: bool) -> Option<usize> {
        let n = USED.load(Relaxed).min(THREADS);
        if let Some(i) = (0..n).find(|i| TIDS[*i].load(Relaxed) == me) {
            return Some(i);
        }
        if !make {
            return None;
        }
        let i = USED.fetch_add(1, Relaxed);
        if i >= THREADS {
            FULL.fetch_add(1, Relaxed);
            return None;
        }
        TIDS[i].store(me, Relaxed);
        Some(i)
    }

    fn set(mark: u8, on: bool) {
        let me = Self::me();
        if let Some(i) = Self::slot(me, on) {
            if on {
                MARKS[i].fetch_or(mark, Relaxed);
            } else {
                MARKS[i].fetch_and(!mark, Relaxed);
            }
        }
    }

    fn get(mark: u8) -> bool {
        Self::slot(Self::me(), false).is_some_and(|i| MARKS[i].load(Relaxed) & mark != 0)
    }
}

#[derive(Default)]
struct Held {
    muscle: u32,
    skin: bool,
}

impl Held {
    fn add(&mut self, piece: u32) {
        if MUSCLE.contains(&piece) {
            self.muscle = piece;
        }
        self.skin |= piece == ANDREA_TORSO || piece == ANDREA_LEGS;
    }
    /// The rule of the mark: a muscle piece and Andrea's torso or legs, in the same list.
    fn trained(&self) -> bool {
        self.muscle != 0 && self.skin
    }
}

/// What the list of an outfit about to be made ready holds.
unsafe fn list_held(list: u64) -> Held {
    let mut held = Held::default();
    if !plausible(list) {
        return held;
    }
    let list = list as usize;
    // SAFETY: the list the routine reads next, under the outfit's own lock.
    let (n, pieces) = unsafe { (read_volatile((list + LIST_COUNT) as *const u32) as usize, read_volatile((list + LIST_PIECES) as *const u64)) };
    if n == 0 || n > MOST || !plausible(pieces) {
        return held;
    }
    for i in 0..n {
        // SAFETY: as above, below its count.
        held.add(unsafe { read_volatile((pieces as usize + i * LIST_EACH) as *const u32) });
    }
    held
}

/// G1, an outfit made ready: whether this outfit is Andrea's skin with a muscle piece.
unsafe extern "C" fn ready_entered(regs: *mut Regs) {
    // SAFETY: the registers the thunk saved; rcx is the outfit's list.
    let list = unsafe { (*regs).rcx };
    let trained = ACTIVE.load(Relaxed) && {
        // SAFETY: as above.
        let held = unsafe { list_held(list) };
        if held.muscle != 0 {
            if held.skin { &MUSCLE_ON_ANDREA } else { &MUSCLE_ELSEWHERE }.store(held.muscle, Relaxed);
        }
        held.trained()
    };
    if trained {
        READIED.fetch_add(1, Relaxed);
    }
    Marks::set(READY_TRAINED, trained);
}

/// G2: on such an outfit Andrea's skins and Lucia's plain piece name no relief, so the muscle piece's is taken.
unsafe extern "C" fn name_asked(regs: *mut Regs) {
    // SAFETY: as above.
    let r = unsafe { &mut *regs };
    r.rax = 0;
    let piece = r.r8 as u32;
    if (piece == ANDREA_TORSO || piece == ANDREA_LEGS || piece == LUCIA_PLAIN) && Marks::get(READY_TRAINED) {
        // SAFETY: where the routine writes the name it finds: a u32 of its caller's.
        unsafe { write_volatile(r.rcx as *mut u32, 0) };
        r.rax = 1;
        NAMES_SKIPPED.fetch_add(1, Relaxed);
    }
}

/// G3: the maps of a muscle relief on Andrea's torso or legs are looked for from Lucia's.
unsafe extern "C" fn maps_asked(regs: *mut Regs) {
    // SAFETY: as above.
    let r = unsafe { &mut *regs };
    let lucias = match r.rdx as u32 {
        ANDREA_TORSO => LUCIA_TORSO,
        ANDREA_LEGS => LUCIA_LEGS,
        _ => return,
    };
    if MUSCLE_RELIEF.contains(&(r.r8 as u32)) && Marks::get(READY_TRAINED) {
        r.rdx = (r.rdx & !0xffff_ffff) | u64::from(lucias);
        MAPS_LENT.fetch_add(1, Relaxed);
    }
}

/// The three, each checked against its bytes; none at all if one is not as this build has it.
fn patches(base: usize) -> Result<Vec<Patch>, String> {
    let site = |p: Patch, bytes: [u8; 5]| if p.expected == bytes { Ok(p) } else { Err(format!("{}: the call is {:02x?}", p.what, p.expected)) };
    Ok(vec![
        hook::hook_entry(base + READY, &ENTRY, ready_entered, "fitness: an outfit made ready (G1)")?,
        site(hook::redirect_call(base + NAME_SITE, base + NAME_OF, name_asked, true, "fitness: the relief's name (G2)")?, NAME_SITE_BYTES)?,
        site(hook::redirect_call(base + MAPS_SITE, base + MAPS_OF, maps_asked, false, "fitness: the relief's maps (G3)")?, MAPS_SITE_BYTES)?,
    ])
}

/// Right after `wears::install`, before a save is loaded.
pub fn install(base: usize) {
    BASE.store(base, Relaxed);
    STATS.store(stats_as_read(base), Relaxed);
    match patches(base).and_then(|p| hook::write_live(&p)) {
        Ok(()) => {
            PLACED.store(true, Relaxed);
            crate::log("fitness: hooks placed: 3 of 3 (G1 to G3): the relief of the game's exercise shows on Andrea's skin");
        }
        Err(e) => crate::log(&format!("fitness: the hooks were NOT placed (none of the 3), no relief is added on Andrea: {e}")),
    }
    crate::log(&format!(
        "fitness: Lucia's stats of exercise {}",
        if STATS.load(Relaxed) { "read every 2 s with the game's natives" } else { "NOT read (the game's natives are not as this build has them)" }
    ));
}

/// What `step` said last, and when.
struct Said {
    counts: (u64, u64, u64, u64),
    seen: (u32, u32, i64, i64),
    at: Option<Instant>,
}
static SAID: Mutex<Said> = Mutex::new(Said { counts: (0, 0, 0, 0), seen: (0, 0, i64::MIN, i64::MIN), at: None });

fn piece_said(p: u32) -> String {
    match MUSCLE.iter().position(|m| *m == p) {
        None => "none seen".into(),
        Some(i) => format!("{p:08x} ({})", ["level 1", "level 1 or 2 with weight", "level 2", "level 2 with weight", "level 3", "level 4", "level 4 with steroids"][i]),
    }
}

fn stat_said(v: i64) -> String {
    if v == i64::MIN { "not read".into() } else { v.to_string() }
}

/// Ten times a second, on the mod's thread.
pub fn step() {
    // Only as Andrea: her torso and legs are also in three outfits of Lucia's own.
    let on = PLACED.load(Relaxed) && !settings::restore() && settings::fitness() && settings::character(0).key == crate::roster::ANDREA;
    // The switch turned: seen on what she wears too.
    if ACTIVE.swap(on, Relaxed) != on && LEVEL.load(Relaxed) != 0 {
        CHANGED.store(true, Relaxed);
    }
    let Ok(mut said) = SAID.lock() else { return };
    if said.at.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
        return;
    }
    said.at = Some(Instant::now());
    let counts = (READIED.load(Relaxed), NAMES_SKIPPED.load(Relaxed), MAPS_LENT.load(Relaxed), FULL.load(Relaxed));
    let seen = (MUSCLE_ON_ANDREA.load(Relaxed), MUSCLE_ELSEWHERE.load(Relaxed), STAT_MUSCLE.load(Relaxed), STAT_WEIGHT.load(Relaxed));
    if counts != said.counts {
        crate::log(&format!(
            "fitness: outfits with a muscle piece on Andrea's skin made ready {} (+{}); skin names skipped {}; maps from Lucia's skins {}{}",
            counts.0,
            counts.0 - said.counts.0,
            counts.1,
            counts.2,
            if counts.3 != 0 { format!("; threads without a mark: {}", counts.3) } else { String::new() }
        ));
        said.counts = counts;
    }
    if seen != said.seen {
        crate::log(&format!(
            "fitness: muscle piece on Andrea's skin {}; on another body {}; Lucia's stats: muscle (29) {}, weight (14) {}",
            piece_said(seen.0),
            piece_said(seen.1),
            stat_said(seen.2),
            stat_said(seen.3)
        ));
        said.seen = seen;
    }
}

// Lucia's exercise stats: read only, with the game's own natives, on its script thread.

static BASE: AtomicUsize = AtomicUsize::new(0);
/// The natives and what they call are as this build has them.
static STATS: AtomicBool = AtomicBool::new(false);
static READ_AT: Mutex<Option<Instant>> = Mutex::new(None);

/// The native that gives a character's id, and its bytes.
const PLAYER_ID: usize = 0x450_11f0;
#[rustfmt::skip]
const PLAYER_ID_CODE: [u8; 101] = [
    0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x30, 0x83, 0x79, 0x10, 0x00, 0x48, 0x89, 0xce, 0x78, 0x43, 0x48, 0x8d, 0x3d, 0xd9,
    0x32, 0x5d, 0x06, 0x48, 0x89, 0xf9, 0xe8, 0x31, 0x39, 0xb0, 0xfb, 0x48, 0x8b, 0x06, 0x48, 0x8d, 0x5c, 0x24, 0x2c, 0x48,
    0x89, 0xd9, 0x8b, 0x10, 0xe8, 0x4f, 0x5b, 0x01, 0x00, 0x48, 0x8b, 0x4e, 0x08, 0x8b, 0x03, 0x48, 0xc7, 0x01, 0x00, 0x00,
    0x00, 0x00, 0x48, 0x8b, 0x4e, 0x08, 0x89, 0x01, 0x48, 0x89, 0xf9, 0x48, 0x83, 0xc4, 0x30, 0x5b, 0x5f, 0x5e, 0xe9, 0x6d,
    0xc8, 0x89, 0x00, 0x48, 0x8b, 0x06, 0x48, 0xb9, 0x6d, 0x73, 0x22, 0x5d, 0xcb, 0x8a, 0xde, 0x0c, 0x48, 0x89, 0x08, 0xeb,
    0xab,
];
/// The native that reads a stat, and its bytes.
const STAT: usize = 0x4bf_3c60;
#[rustfmt::skip]
const STAT_CODE: [u8; 84] = [
    0x56, 0x57, 0x48, 0x83, 0xec, 0x28, 0x83, 0x79, 0x10, 0x00, 0x48, 0x89, 0xce, 0x78, 0x33, 0x48, 0x8d, 0x3d, 0x6a, 0x08,
    0xee, 0x05, 0x48, 0x89, 0xf9, 0xe8, 0xc2, 0x0e, 0x41, 0xfb, 0x48, 0x8b, 0x06, 0x8b, 0x08, 0x8b, 0x50, 0x08, 0xe8, 0x35,
    0x53, 0x01, 0x00, 0x48, 0x8b, 0x4e, 0x08, 0x48, 0x98, 0x48, 0x89, 0x01, 0x48, 0x89, 0xf9, 0x48, 0x83, 0xc4, 0x28, 0x5f,
    0x5e, 0xe9, 0x0e, 0x9e, 0x1a, 0x00, 0x48, 0x8b, 0x06, 0x48, 0xb9, 0x5a, 0x1f, 0x57, 0x99, 0x0b, 0x2e, 0xea, 0x5b, 0x48,
    0x89, 0x08, 0xeb, 0xbb,
];
/// What they call, checked too before they are used.
#[rustfmt::skip]
const CALLED: [(usize, &[u8]); 5] = [
    (0x451_6d70, &[0x56, 0x48, 0x83, 0xec, 0x20, 0x48, 0x89, 0xce, 0x89, 0xd1, 0xe8, 0xd1, 0x15, 0x70, 0xfc, 0x48, 0x85, 0xc0, 0x74, 0x0b,
        0x8b, 0x40, 0x04, 0x89, 0x06, 0x48, 0x83, 0xc4, 0x20, 0x5e, 0xc3, 0x31, 0xc0, 0xeb, 0xf4]),
    (0x4c0_8fc0, &[0x56, 0x48, 0x83, 0xec, 0x20, 0x89, 0xd6, 0xe8, 0x54, 0xdc, 0xf2, 0xfc, 0x48, 0x85, 0xc0, 0x74, 0x15, 0x48, 0x05, 0xa8,
        0x00, 0x00, 0x00, 0x89, 0xf2, 0x48, 0x89, 0xc1, 0x48, 0x83, 0xc4, 0x20, 0x5e, 0xe9, 0xda, 0x44, 0x2b, 0x01, 0x31, 0xc0, 0x48, 0x83,
        0xc4, 0x20, 0x5e, 0xc3]),
    (0x5eb_d4c0, &[0x83, 0xfa, 0x24, 0x7f, 0x07, 0x48, 0x63, 0xc2, 0x8b, 0x04, 0x81, 0xc3, 0x31, 0xc0, 0xc3]),
    (0x0c1_8350, &[0x56, 0x48, 0x8b, 0x15, 0x50, 0x34, 0xd3, 0x09, 0x8b, 0x82, 0x48, 0x01, 0x00, 0x00, 0x48, 0x8b, 0x92, 0x50, 0x01, 0x00, 0x00]),
    (0x1b3_6c20, &[0x56, 0x57, 0x48, 0x8b, 0x15, 0x7f, 0x4b, 0xe1, 0x08, 0x8b, 0x82, 0x48, 0x01, 0x00, 0x00, 0x48, 0x85, 0xc0, 0x0f, 0x84, 0xb5]),
];
/// The game's table of characters: must be there before the natives are called.
const CHARACTERS: usize = 0xa94_b7a8;
/// Lucia, and her two exercise stats.
const LUCIA: u32 = 0xd058_819f;
const MUSCLE_STAT: u64 = 29;
const WEIGHT_STAT: u64 = 14;
const EVERY: Duration = Duration::from_secs(2);

fn stats_as_read(base: usize) -> bool {
    let same = |at: usize, code: &[u8]| {
        let mut b = vec![0u8; code.len()];
        mem::bytes(base + at, &mut b) && b == code
    };
    same(PLAYER_ID, &PLAYER_ID_CODE) && same(STAT, &STAT_CODE) && CALLED.iter().all(|(at, code)| same(*at, code))
}

// The level of now, and what an outfit put together for her is to hold of it.

/// The game's exercise table: muscle, weight and the piece of each row.
#[rustfmt::skip]
const TABLE: [(u32, u32, u32); 17] = [
    (40, 40, LUCIA_PLAIN), (40, 60, 0x0493_f95d), (40, 80, 0x22a1_5897), (40, 100, 0x29a6_278b),
    (60, 40, 0xe321_3548), (60, 60, 0xd3dd_051d), (60, 80, 0xd3dd_051d), (60, 100, 0xd3dd_051d),
    (80, 40, 0x595d_fcfc), (80, 60, 0x7a9c_f563), (80, 80, 0xd3dd_051d), (80, 100, 0xd3dd_051d),
    (90, 40, 0x4f23_a9d1), (90, 60, 0x7a9c_f563), (90, 80, 0x7a9c_f563), (90, 100, 0x7a9c_f563),
    (100, 40, LEVEL_4),
];
/// Level 4's piece, and the one in its place with steroids: the same stats.
const LEVEL_4: u32 = 0x4eec_8703;
const LEVEL_4_STEROIDS: u32 = 0x60b2_aa8f;

/// The layout of the table of characters.
const GROUPS_N: usize = 0x148;
const GROUPS: usize = 0x150;
const GROUP_EACH: usize = 0x1710;
const PLACE_EACH: usize = 0x170;
const PLACE_STATS: usize = 0xb0;
/// Lucia's place in it and her id, once what is read there is what the natives say (0: not so).
static PLACE: AtomicUsize = AtomicUsize::new(0);
static PLACE_ID: AtomicU32 = AtomicU32::new(0);
/// The piece of her level now (the game's last, or her stats' since), and the one before it, which an outfit the game kept from then
/// may still bring (0: none known since the load).
static LEVEL: AtomicU32 = AtomicU32::new(0);
static LEVEL_BEFORE: AtomicU32 = AtomicU32::new(0);
/// The piece her stats gave at the last read, not yet followed (0: none).
static SEEN: AtomicU32 = AtomicU32::new(0);
/// Her level or the switch changed: what she wears is to be made again (`wears`).
static CHANGED: AtomicBool = AtomicBool::new(false);
static OFF_TABLE: Mutex<Vec<(u32, u32)>> = Mutex::new(Vec::new());

/// The piece the game's table gives these two stats. `None`: not a row of it.
fn piece_of(muscle: u32, weight: u32) -> Option<u32> {
    TABLE.iter().find(|t| (t.0, t.1) == (muscle, weight)).map(|t| t.2)
}

/// Whether `piece` is the one of the row that gives `row`.
fn same_level(row: u32, piece: u32) -> bool {
    row == piece || (row == LEVEL_4 && piece == LEVEL_4_STEROIDS)
}

/// The game puts her level's piece on her only at a load and at some events (seen 2026-12-29: none in 23 minutes
/// after her stats reached level 4). So once a piece is known, two reads of her stats in a row that give another
/// one make it her level. `read`: her two stats, `None` when they could not be read.
fn follow(read: Option<(u32, u32)>) {
    let piece = read.and_then(|(m, w)| piece_of(m, w));
    if let (Some(stats), None, Ok(mut said)) = (read, piece, OFF_TABLE.lock()) {
        if !said.contains(&stats) && said.len() < 64 {
            said.push(stats);
            crate::log(&format!("fitness: muscle {}, weight {} are no row of the game's table: her level stays", stats.0, stats.1));
        }
    }
    let level = LEVEL.load(Relaxed);
    let Some(now) = piece.filter(|p| level != 0 && ACTIVE.load(Relaxed) && !same_level(*p, level)) else {
        SEEN.store(0, Relaxed);
        return;
    };
    if SEEN.swap(now, Relaxed) != now {
        return;
    }
    SEEN.store(0, Relaxed);
    LEVEL_BEFORE.store(level, Relaxed);
    LEVEL.store(now, Relaxed);
    CHANGED.store(true, Relaxed);
    crate::log(&format!("fitness: her stats give another level: {}", level_said(now)));
}

/// Whether what she wears is to be made again, once for each change.
pub fn take_changed() -> bool {
    CHANGED.swap(false, Relaxed)
}

/// Whether her exercise is shown.
pub fn on() -> bool {
    ACTIVE.load(Relaxed)
}

/// The place of the character `id`. Reads only.
fn place_of(table: usize, id: u32) -> Option<usize> {
    let (groups, n) = (mem::u64(table + GROUPS)? as usize, mem::u32(table + GROUPS_N)? as usize);
    (0..n.min(64)).map(|g| groups + g * GROUP_EACH).find_map(|group| {
        let mut marks = [0x80u8; 16];
        mem::bytes(group, &mut marks);
        (0..16).filter(|i| marks[*i] < 0x80).map(|i| group + 16 + i * PLACE_EACH).find(|p| mem::u32(*p) == Some(id))
    })
}

/// Her two stats as they are at this moment. Reads only, any thread.
fn stats_at(place: usize, id: u32) -> Option<(u32, u32)> {
    let stat = |which: u64| mem::u32(place + PLACE_STATS + 4 * which as usize);
    let now = (stat(MUSCLE_STAT)?, stat(WEIGHT_STAT)?);
    (place >= 0x1_0000 && mem::u32(place) == Some(id)).then_some(now)
}

/// Whether the game's two stats are those of `piece`, if they can be told.
fn stats_of(piece: u32) -> Option<bool> {
    let place = PLACE.load(Relaxed);
    if place == 0 {
        return None;
    }
    let now = stats_at(place, PLACE_ID.load(Relaxed))?;
    Some(same_level(piece_of(now.0, now.1)?, piece))
}

/// A session starts: the game puts her level's piece on her again, so what was known is dropped.
pub fn session_starts() {
    LEVEL.store(0, Relaxed);
    LEVEL_BEFORE.store(0, Relaxed);
    SEEN.store(0, Relaxed);
    CHANGED.store(false, Relaxed);
}

/// The level and the one before after an outfit that brings `brought` (its exercise pieces, in order) is asked
/// for her. An outfit with none tells nothing.
fn after((level, before): (u32, u32), brought: &[u32], stats_of: impl Fn(u32) -> Option<bool>) -> (u32, u32) {
    let Some((&last, others)) = brought.split_last() else { return (level, before) };
    let old = others.iter().rev().copied().find(|p| *p != last);
    if last == level {
        return (level, old.unwrap_or(before));
    }
    // A piece her stats deny does not take the place of the one before, nor of one they bear out.
    if level != 0 && stats_of(last) == Some(false) && (last == before || stats_of(level) == Some(true)) {
        return (level, before);
    }
    (last, old.unwrap_or(level))
}

/// An outfit the game put together is asked for her (`wears`). `hers`: on Andrea's body; one on Lucia's that
/// brings the plain piece tells nothing.
pub fn asked(pieces: &[(u32, u32)], hers: bool) {
    let brought: Vec<u32> = pieces.iter().map(|p| p.0).filter(|p| kept(*p) || *p == LUCIA_PLAIN).collect();
    if !hers && brought.contains(&LUCIA_PLAIN) {
        return;
    }
    let was = (LEVEL.load(Relaxed), LEVEL_BEFORE.load(Relaxed));
    let now = after(was, &brought, stats_of);
    if now != was {
        LEVEL.store(now.0, Relaxed);
        LEVEL_BEFORE.store(now.1, Relaxed);
    }
    if now.0 != was.0 {
        crate::log(&format!("fitness: the game puts her level's piece on her: {}", level_said(now.0)));
    }
}

/// Her level's piece (`LUCIA_PLAIN`: none for Andrea). `None`: not known, or her exercise is off: outfits keep
/// what they bring.
fn level_now() -> Option<u32> {
    Some(LEVEL.load(Relaxed)).filter(|p| *p != 0 && ACTIVE.load(Relaxed))
}

/// The exercise piece of a list that counts: the last (0: none, as Andrea is at the plain level).
fn exercise_of(pieces: &[(u32, u32)]) -> u32 {
    pieces.iter().rev().find(|p| kept(p.0)).map_or(0, |p| p.0)
}

/// Whether `held` is the piece of the level `now`.
fn of_level(now: u32, held: u32) -> bool {
    held == if now == LUCIA_PLAIN { 0 } else { now }
}

/// What a list is to hold in place of what it does (`LUCIA_PLAIN`: none). `None`: it stays as it is.
/// `ruled`: the outfit was put together by the game for her on Andrea's body (`wears`), not one of the story's.
fn due(held: u32, ruled: bool) -> Option<u32> {
    if !ruled {
        return None;
    }
    // A piece the stats bear out is never taken away, even if its coming was missed.
    level_now().filter(|now| !of_level(*now, held) && !(held != 0 && stats_of(held) == Some(true)))
}

/// A list with the exercise piece `now` where the game puts it, right after her torso, and no other.
fn with_level(all: Vec<(u32, u32)>, now: u32) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = all.into_iter().filter(|p| !kept(p.0)).collect();
    if now != LUCIA_PLAIN {
        let at = out.iter().position(|p| p.0 == ANDREA_TORSO).map_or(out.len(), |i| i + 1);
        out.insert(at, (now, 0x44e2_1c90));
    }
    out
}

/// The pieces made of an outfit asked for, for Andrea, at her level of now.
pub fn levelled(all: Vec<(u32, u32)>, ruled: bool) -> Vec<(u32, u32)> {
    let held = exercise_of(&all);
    let Some(now) = due(held, ruled) else { return all };
    if let Ok(mut said) = LEVELLED.lock() {
        if *said != (held, now) {
            *said = (held, now);
            crate::log(&format!("fitness: an outfit asked for her has {}, her level is {}: made with it (said once for each)", level_said(held), level_said(now)));
        }
    }
    with_level(all, now)
}
static LEVELLED: Mutex<(u32, u32)> = Mutex::new((0, 0));

/// Whether a look made here, asked for again, is at the game's level of now.
pub fn holds_level(made: &[(u32, u32)], ruled: bool) -> bool {
    due(exercise_of(made), ruled).is_none()
}

/// The part of a look's key for the level (0: the plain one, or not told): as `states::signature`.
pub fn level_key() -> u64 {
    level_now().filter(|p| *p != LUCIA_PLAIN).map_or(0, |p| u64::from(p).wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

fn level_said(p: u32) -> String {
    if kept(p) { format!("the piece {p:08x}") } else { "no exercise piece".into() }
}

/// Whether what she has on is at her level: told when it is not for two reads in a row, and once it is again.
static LOST: AtomicU8 = AtomicU8::new(0);
fn watch() {
    let Some(worn) = crate::wears::worn_now() else { return };
    let held = exercise_of(&worn);
    match (due(held, true), LOST.load(Relaxed)) {
        (Some(now), n @ 0..=1) => {
            LOST.store(n + 1, Relaxed);
            if n == 1 {
                crate::log(&format!("fitness: NOT at her level: what she has on has {}, her level is {}", level_said(held), level_said(now)));
            }
        }
        (None, n) if n != 0 => {
            LOST.store(0, Relaxed);
            if n == 2 {
                crate::log(&format!("fitness: what she has on is at her level again: {}", level_said(held)));
            }
        }
        _ => {}
    }
}

/// Every frame, on the game's script thread (VISE): Lucia's stats of exercise, every 2 s. Reads only.
pub fn frame() {
    let base = BASE.load(Relaxed);
    if base == 0 || !STATS.load(Relaxed) || crate::wears::player() < 0x1_0000 || crate::wears::busy() {
        return;
    }
    let Ok(mut at) = READ_AT.try_lock() else { return };
    if at.is_some_and(|t| t.elapsed() < EVERY) {
        return;
    }
    *at = Some(Instant::now());
    let Some(table) = mem::u64(base + CHARACTERS).filter(|t| *t >= 0x1_0000) else { return follow(None) };
    // SAFETY: the natives were checked whole with what they call (`install`); on the game's script
    // thread, with the arguments the scripts give them.
    unsafe {
        let id = crate::states::native(base, PLAYER_ID, &[u64::from(LUCIA)]) as u32;
        let stat = |which: u64| crate::states::native(base, STAT, &[u64::from(id), which]) as i64;
        let (muscle, weight) = (stat(MUSCLE_STAT), stat(WEIGHT_STAT));
        STAT_MUSCLE.store(muscle, Relaxed);
        STAT_WEIGHT.store(weight, Relaxed);
        // Her place, for `stats_of`: only while it says what the natives do.
        let place = place_of(table as usize, id).filter(|p| stats_at(*p, id).is_some_and(|s| (i64::from(s.0), i64::from(s.1)) == (muscle, weight)));
        PLACE_ID.store(id, Relaxed);
        if PLACE.swap(place.unwrap_or(0), Relaxed) == 0 && place.is_some() {
            crate::log(&format!("fitness: her stats are found in the game's own table too: muscle {muscle}, weight {weight}"));
        }
        follow(place.map(|_| (muscle as u32, weight as u32)));
    }
    watch();
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Held by each test that turns switches (they run at once).
    static SWITCHES: Mutex<()> = Mutex::new(());

    /// `levelled` as after the game put the piece `level` on her, the switch on.
    pub(crate) fn at_level(level: u32, all: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
        let _held = SWITCHES.lock().unwrap_or_else(|e| e.into_inner());
        LEVEL.store(level, Relaxed);
        ACTIVE.store(true, Relaxed);
        let out = levelled(all, true);
        ACTIVE.store(false, Relaxed);
        LEVEL.store(0, Relaxed);
        out
    }

    /// Her stats make her level once a piece is known, in two reads; the game's older piece does not undo it.
    #[test]
    fn the_level_follows_her_stats() {
        let _held = SWITCHES.lock().unwrap_or_else(|e| e.into_inner());
        let level = || LEVEL.load(Relaxed);
        let read = |m, w| {
            follow(Some((m, w)));
            (level(), take_changed())
        };
        let plain = LUCIA_PLAIN;
        session_starts();
        ACTIVE.store(true, Relaxed);
        // Nothing known of the game's: nothing followed.
        assert_eq!((read(100, 40), read(100, 40)), ((0, false), (0, false)));
        LEVEL.store(plain, Relaxed);
        // One read is not enough, nor two with one missing or off the table between.
        assert_eq!(read(100, 40), (plain, false));
        follow(None);
        assert_eq!((read(100, 40), read(50, 40), read(100, 40)), ((plain, false), (plain, false), (plain, false)));
        assert_eq!((read(100, 40), read(100, 40), read(100, 40)), ((LEVEL_4, true), (LEVEL_4, false), (LEVEL_4, false)));
        // The game asks for the plain piece again, for no piece, or for another old one.
        let stats = |p: u32| Some(p == LEVEL_4);
        for brought in [&[plain][..], &[], &[0xe321_3548]] {
            assert_eq!(after((level(), LEVEL_BEFORE.load(Relaxed)), brought, stats).0, LEVEL_4);
        }
        // Steroids give the same stats.
        LEVEL.store(LEVEL_4_STEROIDS, Relaxed);
        assert_eq!((read(100, 40), read(100, 40)), ((LEVEL_4_STEROIDS, false), (LEVEL_4_STEROIDS, false)));
        assert_eq!((read(40, 40), read(40, 40)), ((LEVEL_4_STEROIDS, false), (plain, true)));
        // Switched off: nothing followed.
        ACTIVE.store(false, Relaxed);
        assert_eq!((read(100, 40), read(100, 40)), ((plain, false), (plain, false)));
        session_starts();
    }

    /// The exercise table gives each pair of stats one piece, all of them known here.
    #[test]
    fn the_levels_table() {
        for (i, a) in TABLE.iter().enumerate() {
            assert!(a.2 == LUCIA_PLAIN || kept(a.2), "{:08x}", a.2);
            assert!(!TABLE[..i].iter().any(|b| (b.0, b.1) == (a.0, a.1)));
        }
        assert!(MUSCLE.contains(&LEVEL_4) && MUSCLE.contains(&LEVEL_4_STEROIDS));
        assert!(MUSCLE.iter().chain(&WEIGHT).all(|p| *p == LEVEL_4_STEROIDS || TABLE.iter().any(|t| t.2 == *p)));
    }

    /// The level is that of the piece the game last put on her, whatever the outfits it kept bring.
    #[test]
    fn the_level_the_game_put() {
        let (one, two, thin) = (0xe321_3548, 0x595d_fcfc, LUCIA_PLAIN);
        let stats = |now: u32| move |p: u32| Some(p == now);
        // A load: the plain piece, or the level's; then nothing new in what she is asked to wear.
        assert_eq!(after((0, 0), &[thin], stats(thin)), (thin, 0));
        assert_eq!(after((0, 0), &[one, one], stats(one)), (one, 0));
        assert_eq!(after((thin, 0), &[], stats(thin)), (thin, 0));
        // A level reached: its stats come before its piece, and do not count alone.
        assert_eq!(after((thin, 0), &[], stats(one)), (thin, 0));
        assert_eq!(after((thin, 0), &[one], stats(one)), (one, thin));
        // The dress was refused and her outfit was kept without it: she still has it.
        assert_eq!(after((one, thin), &[], stats(one)), (one, thin));
        assert_eq!(after((one, thin), &[one, two], stats(two)), (two, one));
        // Refused with the old one kept: not hers any more; nor at the plain level.
        assert_eq!(after((two, one), &[one], stats(two)), (two, one));
        assert_eq!(after((two, one), &[two, thin], stats(thin)), (thin, two));
        assert_eq!(after((thin, two), &[two], stats(thin)), (thin, two));
        // Back at it for real, by its stats.
        assert_eq!(after((thin, two), &[two], stats(two)), (two, thin));
        // A save that kept one of a level gone: known by the plain piece put after it at the load.
        let kept_one = after((0, 0), &[LEVEL_4, thin], stats(thin));
        assert_eq!(after(kept_one, &[LEVEL_4], stats(thin)), (thin, LEVEL_4));
        // The stats not to be read: as the outfit says, as before.
        assert_eq!(after((thin, two), &[two], |_| None), (two, thin));
        assert!(of_level(thin, 0) && of_level(one, one) && !of_level(one, 0) && !of_level(thin, one));
    }

    /// The level's piece goes right after her torso, one alone; at the plain level none.
    #[test]
    fn the_levels_piece_in_its_place() {
        let of = |l: &[u32]| l.iter().map(|c| (*c, 0x44e2_1c90)).collect::<Vec<_>>();
        let worn = of(&[0x9ab7_ebb0, ANDREA_TORSO, ANDREA_LEGS, 0x5d85_91e7]);
        assert_eq!(with_level(worn.clone(), 0xe321_3548), of(&[0x9ab7_ebb0, ANDREA_TORSO, 0xe321_3548, ANDREA_LEGS, 0x5d85_91e7]));
        assert_eq!(with_level(with_level(worn.clone(), 0xe321_3548), 0x595d_fcfc), of(&[0x9ab7_ebb0, ANDREA_TORSO, 0x595d_fcfc, ANDREA_LEGS, 0x5d85_91e7]));
        assert_eq!(with_level(with_level(worn.clone(), 0xe321_3548), LUCIA_PLAIN), worn);
        assert_eq!(exercise_of(&of(&[0xe321_3548, ANDREA_TORSO, 0x595d_fcfc])), 0x595d_fcfc);
        assert_eq!(exercise_of(&worn), 0);
    }

    /// Her place in the table of characters is found by her id.
    #[test]
    fn her_place_among_the_characters() {
        let mut groups = vec![0u8; 2 * GROUP_EACH];
        let mut put = |at: usize, v: u32| groups[at..at + 4].copy_from_slice(&v.to_le_bytes());
        for m in 0..4 {
            put(4 * m, 0x8080_8080);
            put(GROUP_EACH + 4 * m, 0x8080_8080);
        }
        let her = GROUP_EACH + 16 + 5 * PLACE_EACH;
        // The same id in an empty place.
        put(16 + 2 * PLACE_EACH, 77);
        put(her, 77);
        put(her + PLACE_STATS + 4 * MUSCLE_STAT as usize, 60);
        put(her + PLACE_STATS + 4 * WEIGHT_STAT as usize, 40);
        groups[GROUP_EACH + 5] = 0x11;
        let mut table = vec![0u8; GROUPS + 8];
        table[GROUPS_N..][..4].copy_from_slice(&2u32.to_le_bytes());
        table[GROUPS..][..8].copy_from_slice(&(groups.as_ptr() as u64).to_le_bytes());
        let place = place_of(table.as_ptr() as usize, 77).unwrap();
        assert_eq!(place, groups.as_ptr() as usize + her);
        assert_eq!(stats_at(place, 77), Some((60, 40)));
        assert_eq!(stats_at(place, 78), None);
        assert_eq!(place_of(table.as_ptr() as usize, 78), None);
    }

    fn list_of(pieces: &[u32]) -> (Vec<u8>, Vec<u8>) {
        let mut items = vec![0u8; pieces.len() * LIST_EACH];
        for (i, p) in pieces.iter().enumerate() {
            items[i * LIST_EACH..][..4].copy_from_slice(&p.to_le_bytes());
        }
        let mut list = vec![0u8; LIST_PIECES + 8];
        list[LIST_COUNT..][..4].copy_from_slice(&(pieces.len() as u32).to_le_bytes());
        list[LIST_PIECES..][..8].copy_from_slice(&(items.as_ptr() as u64).to_le_bytes());
        (list, items)
    }

    fn regs() -> Regs {
        Regs { r11: 0, r10: 0, r9: 0, r8: 0, rdx: 0, rcx: 0, rax: 0x77, flags: 0, ret: 0 }
    }

    /// The hooks answer otherwise only for a marked list, and none with the switch off.
    #[test]
    fn the_rule_of_the_mark() {
        let _held = SWITCHES.lock().unwrap_or_else(|e| e.into_inner());
        let held = |pieces: &[u32]| {
            let mut h = Held::default();
            pieces.iter().for_each(|p| h.add(*p));
            h.trained()
        };
        assert!(held(&[0x1111_1111, ANDREA_TORSO, 0x4f23_a9d1]));
        assert!(held(&[ANDREA_LEGS, 0x60b2_aa8f]));
        assert!(!held(&[ANDREA_TORSO, ANDREA_LEGS, LUCIA_PLAIN]));
        assert!(!held(&[LUCIA_TORSO, LUCIA_LEGS, 0x4f23_a9d1]));
        // Lucia's torso or Andrea's without a muscle piece: never.
        assert!(!held(&[LUCIA_TORSO]) && !held(&[ANDREA_TORSO]));
        assert!(!held(&[0x0493_f95d, ANDREA_TORSO]));
        for m in MUSCLE {
            assert!(held(&[ANDREA_TORSO, m]));
        }

        // The lists as the hooks read them.
        let (list, _items) = list_of(&[0x9ab7_ebb0, ANDREA_TORSO, 0x4eec_8703, ANDREA_LEGS]);
        let h = unsafe { list_held(list.as_ptr() as u64) };
        assert!(h.trained() && h.muscle == 0x4eec_8703);
        let (plain, _p) = list_of(&[ANDREA_TORSO, ANDREA_LEGS]);
        assert!(!unsafe { list_held(plain.as_ptr() as u64) }.trained());
        assert!(!unsafe { list_held(0) }.trained());
        // G1 with the switch on: marks of this thread only.
        ACTIVE.store(true, Relaxed);
        let mut r = Regs { rcx: list.as_ptr() as u64, ..regs() };
        unsafe { ready_entered(&mut r) };
        assert_eq!(MUSCLE_ON_ANDREA.load(Relaxed), 0x4eec_8703);
        let other = std::thread::spawn(|| Marks::get(READY_TRAINED)).join().unwrap();
        assert!(Marks::get(READY_TRAINED) && !other);

        // G2: her skins and the plain piece name nothing, and the call is left out; others go on.
        for piece in [ANDREA_TORSO, ANDREA_LEGS, LUCIA_PLAIN] {
            let mut name = 0xfa71_3808u32;
            let mut r = Regs { rcx: &mut name as *mut u32 as u64, r8: u64::from(piece), ..regs() };
            unsafe { name_asked(&mut r) };
            assert_eq!((name, r.rax), (0, 1), "{piece:08x}");
        }
        for piece in [0x4eec_8703, LUCIA_TORSO, 0x9ab7_ebb0] {
            let mut name = 7u32;
            let mut r = Regs { rcx: &mut name as *mut u32 as u64, r8: u64::from(piece), ..regs() };
            unsafe { name_asked(&mut r) };
            assert_eq!((name, r.rax), (7, 0), "{piece:08x}");
        }
        // G3: her torso and legs to Lucia's for a muscle relief; the plain relief stays hers.
        for (mine, lucias) in [(ANDREA_TORSO, LUCIA_TORSO), (ANDREA_LEGS, LUCIA_LEGS)] {
            for relief in MUSCLE_RELIEF {
                let mut r = Regs { rdx: u64::from(mine), r8: u64::from(relief), ..regs() };
                unsafe { maps_asked(&mut r) };
                assert_eq!(r.rdx, u64::from(lucias));
            }
            let mut r = Regs { rdx: u64::from(mine), r8: 0xfa71_3808, ..regs() };
            unsafe { maps_asked(&mut r) };
            assert_eq!(r.rdx, u64::from(mine));
        }
        let mut r = Regs { rdx: 0x9ab7_ebb0, r8: u64::from(MUSCLE_RELIEF[0]), ..regs() };
        unsafe { maps_asked(&mut r) };
        assert_eq!(r.rdx, 0x9ab7_ebb0);

        // An untrained list after it: nothing more.
        let mut r = Regs { rcx: plain.as_ptr() as u64, ..regs() };
        unsafe { ready_entered(&mut r) };
        assert!(!Marks::get(READY_TRAINED));
        let mut name = 5u32;
        let mut r = Regs { rcx: &mut name as *mut u32 as u64, r8: u64::from(ANDREA_TORSO), ..regs() };
        unsafe { name_asked(&mut r) };
        assert_eq!((name, r.rax), (5, 0));
        let mut r = Regs { rdx: u64::from(ANDREA_TORSO), r8: u64::from(MUSCLE_RELIEF[3]), ..regs() };
        unsafe { maps_asked(&mut r) };
        assert_eq!(r.rdx, u64::from(ANDREA_TORSO));

        // The switch off: no mark even for a trained list.
        ACTIVE.store(false, Relaxed);
        let mut r = Regs { rcx: list.as_ptr() as u64, ..regs() };
        unsafe { ready_entered(&mut r) };
        assert!(!Marks::get(READY_TRAINED));
    }

    /// The three sites and the stats' natives against the game's file: `GAME_EXE=... cargo test`.
    #[test]
    fn the_game_is_as_read() {
        let Ok(path) = std::env::var("GAME_EXE") else { return };
        let exe = std::fs::read(path).unwrap();
        let u32_at = |o: usize| u32::from_le_bytes(exe[o..o + 4].try_into().unwrap()) as usize;
        let pe = u32_at(0x3c);
        let sections = pe + 24 + (u32_at(pe + 20) & 0xffff);
        let at = |rva: usize, n: usize| {
            let s = (0..u32_at(pe + 6) & 0xffff).map(|i| sections + 40 * i).find(|s| (u32_at(s + 12)..u32_at(s + 12) + u32_at(s + 16)).contains(&rva)).unwrap();
            let o = rva - u32_at(s + 12) + u32_at(s + 20);
            &exe[o..o + n]
        };
        assert_eq!(at(READY, ENTRY.len()), ENTRY);
        for (site, of, bytes) in [(NAME_SITE, NAME_OF, NAME_SITE_BYTES), (MAPS_SITE, MAPS_OF, MAPS_SITE_BYTES)] {
            assert_eq!(at(site, 5), bytes, "{site:#x}");
            assert!(hook::is_call_to(at(site, 5), site, of), "{site:#x}");
        }
        for (rva, code) in CALLED.iter().copied().chain([(PLAYER_ID, &PLAYER_ID_CODE[..]), (STAT, &STAT_CODE[..])]) {
            assert_eq!(at(rva, code.len()), code, "{rva:#x}");
        }
    }

    /// The marks' table: each thread its own slot, kept, and none shared.
    #[test]
    fn the_marks_by_thread() {
        let all: Vec<_> = (0..8)
            .map(|i| {
                std::thread::spawn(move || {
                    let on = i % 2 == 0;
                    Marks::set(READY_TRAINED, on);
                    std::thread::yield_now();
                    let mine = Marks::get(READY_TRAINED);
                    Marks::set(READY_TRAINED, false);
                    (on, mine, Marks::get(READY_TRAINED))
                })
            })
            .collect();
        for t in all {
            let (on, mine, after) = t.join().unwrap();
            assert_eq!(mine, on);
            assert!(!after);
        }
        // Clearing a mark never takes a slot.
        let slot = std::thread::spawn(|| {
            Marks::set(READY_TRAINED, false);
            Marks::slot(Marks::me(), false)
        });
        assert_eq!(slot.join().unwrap(), None);
    }
}
