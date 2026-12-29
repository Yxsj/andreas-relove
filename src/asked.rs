//! 1.2.0 ("affection", on at first): the couple's gestures (hug, kiss: the heart) for Lucia as Andrea.
//!
//! The game's data gives them on the condition "character N has Lucia's model". The engine tests it
//! itself (`+0x5598370`, a virtual function only its table points to), not the scripts. The whole
//! function is replaced: the same answer, and where that is no, yes for Lucia's model asked about Lucia
//! herself.
//!
//! Lucia herself: a ped on Andrea's model that is not one of the story's (`anim::stood_in`), and is the
//! player's or the one the game gives for its persistent character Lucia (`frame`). The story's Andrea has
//! the same model and is neither. In doubt, the game's answer stays.
//!
//! The function may run on any of the engine's threads: no lock, no allocation, no log, nothing that
//! panics. `step` writes to the log on the mod's thread.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::hook;
use crate::{mem, settings};

const LUCIA: u64 = settings::LEAD_KEYS[0];
/// Lucia's persistent character.
const PERSON: u32 = 0xd058_819f;

/// The condition "character N has the model K": `(condition, context) -> bool`. N is at the condition's
/// `+0x10`, K at its `+0x18`.
const EVAL: usize = 0x559_8370;
#[rustfmt::skip]
const EVAL_CODE: [u8; 55] = [
    0x56, 0x48, 0x83, 0xec, 0x20, 0x48, 0x89, 0xd0, 0x8b, 0x51, 0x10, 0x48, 0x8b, 0x71, 0x18, 0x48, 0x89, 0xc1, 0xe8, 0x99, 0x66, 0x8d, 0xff, 0x48,
    0x85, 0xc0, 0x74, 0x0f, 0x48, 0x8b, 0x40, 0x20, 0x48, 0x85, 0xc0, 0x74, 0x06, 0x48, 0x39, 0x70, 0x60, 0x74, 0x08, 0x31, 0xc0, 0x48, 0x83, 0xc4,
    0x20, 0x5e, 0xc3, 0xb0, 0x01, 0xeb, 0xf6,
];
/// The ped of a context's character N (null: none), which the condition calls.
const PED_OF_CONTEXT: usize = 0x4e6_ea20;
#[rustfmt::skip]
const PED_OF_CONTEXT_CODE: [u8; 30] = [
    0x83, 0xfa, 0xff, 0x74, 0x11, 0x8d, 0x42, 0xfd, 0x83, 0xf8, 0x01, 0x76, 0x0c, 0x48, 0x63, 0xc2, 0x48, 0x8b, 0x44, 0xc1, 0x20, 0xc3, 0x31, 0xc0,
    0xc3, 0xe9, 0xe2, 0xf1, 0x1d, 0xfb,
];

/// A persistent character's record from its hash (null: none), and the ped of a record's `+0x38`: what the
/// natives `VI_GET_PERSISTENT_CHARACTER` and `_GET_PERSCHAR_PED_INDEX` read through. Both are leaves that only
/// read; the natives themselves are not called, the first can make the character a resource of our script.
const RECORD_OF: usize = 0x516_8730;
#[rustfmt::skip]
const RECORD_OF_CODE: [u8; 62] = [
    0x48, 0x8b, 0x05, 0xb1, 0x41, 0x88, 0x05, 0x44, 0x8b, 0x40, 0x20, 0x45, 0x85, 0xc0, 0x74, 0x2b, 0x4c, 0x8b, 0x48, 0x18, 0x89, 0xc8, 0x31, 0xd2,
    0x41, 0xf7, 0xf0, 0x49, 0x8b, 0x14, 0xd1, 0x31, 0xc0, 0x48, 0x85, 0xd2, 0x74, 0x0f, 0x31, 0xc0, 0x39, 0x0a, 0x74, 0x0a, 0x48, 0x8b, 0x52, 0x10,
    0x48, 0x85, 0xd2, 0x75, 0xf3, 0xc3, 0x48, 0x8b, 0x42, 0x08, 0xc3, 0x31, 0xc0, 0xc3,
];
const PED_OF: usize = 0x4fd_ec90;
#[rustfmt::skip]
const PED_OF_CODE: [u8; 103] = [
    0x48, 0x85, 0xc9, 0x74, 0x5f, 0x8b, 0x91, 0xb0, 0x01, 0x00, 0x00, 0x48, 0x81, 0xfa, 0xff, 0xff, 0x01, 0x00, 0x75, 0x03, 0x31, 0xc0, 0xc3, 0x48,
    0x8b, 0x0d, 0x6a, 0x7c, 0xbd, 0x05, 0x89, 0xd0, 0x81, 0xe2, 0x00, 0x00, 0xfe, 0xff, 0x25, 0xff, 0xff, 0x01, 0x00, 0x4c, 0x8b, 0x41, 0x28, 0x45,
    0x8b, 0x04, 0x80, 0xc4, 0x62, 0x38, 0xf2, 0x49, 0x30, 0x41, 0x81, 0xe0, 0x00, 0x00, 0xfe, 0x07, 0x41, 0x39, 0xd0, 0x0f, 0x94, 0xc2, 0x45, 0x85,
    0xc9, 0x41, 0x0f, 0x94, 0xc0, 0x75, 0x0c, 0x84, 0xd2, 0x74, 0x08, 0x0f, 0xaf, 0x41, 0x08, 0x48, 0x03, 0x01, 0xc3, 0x41, 0x20, 0xd0, 0x41, 0x80,
    0xf8, 0x01, 0x74, 0xef, 0x31, 0xc0, 0xc3,
];
/// The table of the records and the pool of the peds, which they go through.
const RECORDS: usize = 0xa9e_c8e8;
const PEDS: usize = 0xabb_6918;

/// Andrea's model record while Lucia is built from it (0: not now), and the ped of the persistent Lucia.
static RECORD: AtomicU64 = AtomicU64::new(0);
static HER: AtomicU64 = AtomicU64::new(0);
/// `PED_OF_CONTEXT`'s address, set before the condition is replaced.
static OF_CONTEXT: AtomicUsize = AtomicUsize::new(0);
/// The game's image.
static BASE: AtomicUsize = AtomicUsize::new(0);
/// The routines for the persistent character are as this build has them.
static FINDS: AtomicBool = AtomicBool::new(false);
/// "Is she Lucia?" asked of her and answered no by the game; how many of those were answered yes.
static COUNTS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
const ASKED: usize = 0;
const CHANGED: usize = 1;

fn count(which: usize) {
    COUNTS[which].fetch_add(1, Relaxed);
}

/// Whether `ped`, whose model record is `its`, is Lucia herself.
fn is_her(ped: u64, its: u64, record: u64, player: u64, persona: u64, stood_in: bool) -> bool {
    ped != 0 && record != 0 && its == record && !stood_in && (ped == player || ped == persona)
}

fn hers(ped: u64) -> bool {
    let record = RECORD.load(Relaxed);
    if ped < 0x1_0000 || record == 0 {
        return false;
    }
    // Any other model: out, before the rest is read.
    let its = mem::u64(ped as usize + 0x20).unwrap_or(0);
    if its != record {
        return false;
    }
    let base = BASE.load(Relaxed);
    let player = if base == 0 { 0 } else { crate::wears::player() };
    is_her(ped, its, record, player, HER.load(Relaxed), crate::anim::stood_in(ped))
}

/// In the condition's place: the game's own answer, and yes for Lucia's model asked about her.
///
/// # Safety
/// `condition` and `context` as the engine gives them to the function replaced; read as it reads them.
unsafe extern "C" fn has_model(condition: *const u8, context: *const u8) -> u32 {
    // SAFETY: the caller's; `OF_CONTEXT` holds the checked routine.
    unsafe {
        let of: unsafe extern "C" fn(*const u8, i32) -> u64 = std::mem::transmute(OF_CONTEXT.load(Relaxed));
        let key = *(condition.add(0x18) as *const u64);
        let ped = of(context, *(condition.add(0x10) as *const i32));
        if ped == 0 {
            return 0;
        }
        let record = *((ped + 0x20) as *const u64);
        if record == 0 {
            return 0;
        }
        if *((record + 0x60) as *const u64) == key {
            return 1;
        }
        // The record first: any other model is out without a call to Windows.
        if key != LUCIA || record != RECORD.load(Relaxed) || !hers(ped) {
            return 0;
        }
        count(ASKED);
        if !settings::affection() {
            return 0;
        }
        count(CHANGED);
        1
    }
}

fn holds(at: usize, code: &[u8]) -> bool {
    let mut b = vec![0u8; code.len()];
    mem::bytes(at, &mut b) && b == code
}

/// Apart from the mod's other hooks: when it cannot be placed, the rest works as before.
pub fn install(base: usize) {
    BASE.store(base, Relaxed);
    FINDS.store(holds(base + RECORD_OF, &RECORD_OF_CODE) && holds(base + PED_OF, &PED_OF_CODE), Relaxed);
    let placed = if holds(base + EVAL, &EVAL_CODE) && holds(base + PED_OF_CONTEXT, &PED_OF_CONTEXT_CODE) {
        OF_CONTEXT.store(base + PED_OF_CONTEXT, Relaxed);
        // mov rax, has_model; jmp rax
        let mut code = vec![0x48, 0xb8];
        code.extend((has_model as *const () as u64).to_le_bytes());
        code.extend([0xff, 0xe0]);
        hook::replace_entry(base + EVAL, &EVAL_CODE, &code, "affection: is a character of a model").and_then(|p| hook::write_live(&[p]))
    } else {
        Err("the condition's routines are not the ones expected".into())
    };
    match placed {
        Ok(()) => crate::log(&format!(
            "affection: the game's condition is replaced; Lucia is told by the player's ped{}",
            if FINDS.load(Relaxed) { " and by the persistent character" } else { " only: the routines for the persistent character are not as expected" }
        )),
        Err(e) => crate::log(&format!("affection: NOT placed, the game's answers are its own: {e}")),
    }
}

/// Every frame, on the game's script thread (VISE): the persistent Lucia's ped, every 2 s. Reads only.
pub fn frame() {
    static AT: Mutex<Option<Instant>> = Mutex::new(None);
    let base = BASE.load(Relaxed);
    if base == 0 || !FINDS.load(Relaxed) {
        return;
    }
    // A load, or no player: the ped kept is no longer to be trusted.
    if crate::wears::player() < 0x1_0000 || crate::wears::busy() {
        HER.store(0, Relaxed);
        return;
    }
    let Ok(mut at) = AT.try_lock() else { return };
    if at.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) {
        return;
    }
    *at = Some(Instant::now());
    if RECORD.load(Relaxed) == 0 {
        HER.store(0, Relaxed);
        return;
    }
    HER.store(persona(base), Relaxed);
}

/// The persistent Lucia's ped (0: none). Reads only.
fn persona(base: usize) -> u64 {
    let set = |at: usize| mem::u64(base + at).unwrap_or(0) != 0;
    if !set(RECORDS) || !set(PEDS) {
        return 0;
    }
    // SAFETY: both routines were checked whole (`install`); the game's script thread.
    unsafe {
        let record_of: unsafe extern "C" fn(u32) -> u64 = std::mem::transmute(base + RECORD_OF);
        let ped_of_record: unsafe extern "C" fn(u64) -> u64 = std::mem::transmute(base + PED_OF);
        let who = record_of(PERSON);
        if who == 0 {
            return 0;
        }
        match mem::u64(who as usize + 0x38) {
            Some(of) if of != 0 => ped_of_record(of),
            _ => 0,
        }
    }
}

/// What `step` said last.
struct Said {
    on: bool,
    found: u8,
    counts: [u64; 2],
    at: Option<Instant>,
}
static SAID: Mutex<Said> = Mutex::new(Said { on: false, found: 0, counts: [0; 2], at: None });

/// Ten times a second, on the mod's thread.
pub fn step() {
    RECORD.store(crate::wears::andrea_record() as u64, Relaxed);
    let Ok(mut said) = SAID.lock() else { return };
    let on = settings::affection();
    if on != said.on {
        said.on = on;
        crate::log(&format!("affection: switched {}: {}", if on { "ON" } else { "OFF" }, if on { "Lucia-Andrea has Lucia's model for the game's gestures" } else { "the game's own answers" }));
    }
    let (her, player) = (HER.load(Relaxed), crate::wears::player());
    let found = match her {
        0 => 1,
        p if p == player => 2,
        _ => 3,
    };
    if RECORD.load(Relaxed) != 0 && found != said.found {
        said.found = found;
        crate::log(&format!(
            "affection: the persistent Lucia's ped {}",
            ["", "is not found", "is the player's", "is another than the player's"][usize::from(found)]
        ));
    }
    let counts: [u64; 2] = std::array::from_fn(|i| COUNTS[i].load(Relaxed));
    // Said at once when something is asked for the first time, else once a minute.
    let new = (0..2).any(|i| counts[i] != 0 && said.counts[i] == 0);
    if counts != said.counts && (new || said.at.is_none_or(|t| t.elapsed() >= Duration::from_secs(60))) {
        said.at = Some(Instant::now());
        said.counts = counts;
        crate::log(&format!("affection: the game asked {} times whether Lucia-Andrea is Lucia; answered yes {}", counts[ASKED], counts[CHANGED]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lucia_herself_only() {
        const HERS: u64 = 0x5000_0000;
        const JASONS: u64 = 0x6000_0000;
        let (lucia, jason, story) = (0x10_0000, 0x20_0000, 0x30_0000);
        // Played, and beside Jason.
        assert!(is_her(lucia, HERS, HERS, lucia, 0, false));
        assert!(is_her(lucia, HERS, HERS, jason, lucia, false));
        // The story's Andrea; Jason; no ped; Lucia not on that model; a stand-in of the story.
        assert!(!is_her(story, HERS, HERS, jason, lucia, false));
        assert!(!is_her(jason, JASONS, HERS, jason, lucia, false));
        assert!(!is_her(0, 0, HERS, 0, 0, false));
        assert!(!is_her(lucia, HERS, 0, lucia, lucia, false));
        assert!(!is_her(story, HERS, HERS, jason, story, true));
    }

    /// The fake of `PED_OF_CONTEXT`: the context is a list of peds.
    unsafe extern "C" fn of_list(context: *const u8, index: i32) -> u64 {
        if index < 0 { 0 } else { unsafe { *(context as *const u64).add(index as usize) } }
    }

    /// The game's answer everywhere, and yes for her alone, with the switch on.
    #[test]
    fn the_answers() {
        let _held = settings::tests::AFFECTION_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        let was = settings::affection();
        OF_CONTEXT.store(of_list as *const () as usize, Relaxed);
        const OTHER: u64 = 0x1234;
        let model = |key: u64| {
            let mut r = vec![0u64; 16];
            r[0x60 / 8] = key;
            r
        };
        let (andrea, other) = (model(OTHER), model(LUCIA));
        let on = |record: u64| {
            let mut p = vec![0u64; 8];
            p[4] = record;
            p
        };
        let (her, story, real, bare) = (on(andrea.as_ptr() as u64), on(andrea.as_ptr() as u64), on(other.as_ptr() as u64), on(0));
        let peds = [her.as_ptr() as u64, story.as_ptr() as u64, real.as_ptr() as u64, bare.as_ptr() as u64, 0];
        let ask = |who: i32, key: u64| {
            let condition = [0u64, 0, who as u32 as u64, key];
            unsafe { has_model(condition.as_ptr().cast(), peds.as_ptr().cast()) }
        };
        RECORD.store(andrea.as_ptr() as u64, Relaxed);
        HER.store(peds[0], Relaxed);
        for switch in [false, true] {
            settings::affection_set(switch);
            assert_eq!(ask(0, LUCIA), u32::from(switch), "her");
            // The game's own yes, whatever the switch: her model, and a ped on Lucia's.
            assert_eq!((ask(0, OTHER), ask(1, OTHER), ask(2, LUCIA)), (1, 1, 1));
            // Its own no: the story's Andrea, another model asked, no model, no ped, no character.
            assert_eq!((ask(1, LUCIA), ask(0, 0x99), ask(2, OTHER), ask(3, LUCIA), ask(4, LUCIA), ask(-1, LUCIA)), (0, 0, 0, 0, 0, 0));
        }
        // She is not known: the game's answer.
        HER.store(0, Relaxed);
        assert_eq!(ask(0, LUCIA), 0);
        RECORD.store(0, Relaxed);
        settings::affection_set(was);
    }

    /// The routines against the game's file: `GAME_EXE=... cargo test`.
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
        for (rva, code) in [(EVAL, &EVAL_CODE[..]), (PED_OF_CONTEXT, &PED_OF_CONTEXT_CODE[..]), (RECORD_OF, &RECORD_OF_CODE[..]), (PED_OF, &PED_OF_CODE[..])] {
            assert_eq!(at(rva, code.len()), code, "{rva:#x}");
        }
    }
}
