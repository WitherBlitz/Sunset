// Sunset: performance mod for Horizon. This module is added to the game as
// `crate::game::sunset`, and is also the Cargo library so `cargo test` runs its
// logic without a game. Everything here is plain Rust: the hooks (frame.rs,
// framerate.rs, ...) read the game and call these functions.
//
// Three systems live here:
// - the worker governor: how many of the shared pool's chunk workers may take
//   new jobs while the player is in a world (the pool side is pool.rs);
// - background FPS: the frame-rate cap for an unfocused or minimised window;
// - the culling preset: Horizon's own leaf culling and block-entity caches,
//   which are off by default to match vanilla's look.

use std::cell::RefCell;
use std::time::Instant;

pub const ID: &str = "sunset";
pub const VERSION: &str = "0.3.0";

// ── Settings ─────────────────────────────────────────────────────────────────

pub const KEY_GOVERNOR: &str = "governor";
pub const KEY_BACKGROUND_FPS: &str = "background_fps";
pub const KEY_MINIMIZED_FPS: &str = "minimized_fps";
pub const KEY_CULLING: &str = "culling";
pub const KEY_LEAVES: &str = "leaves";
pub const KEY_GREEDY: &str = "greedy";

/// How many pool workers may take chunk jobs while the player is in a world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GovernorMode {
    /// Every worker, as Horizon runs without Sunset.
    Off,
    /// Start at half the workers, back off on a stutter, add workers back while
    /// frames stay smooth.
    Auto,
    /// At most this many workers.
    Fixed(usize),
}

impl GovernorMode {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" | "stock" => Some(Self::Off),
            "auto" | "adaptive" => Some(Self::Auto),
            n => n.parse::<usize>().ok().filter(|&n| n >= 1).map(Self::Fixed),
        }
    }
    pub fn as_setting(self) -> String {
        match self {
            Self::Off => "off".into(),
            Self::Auto => "auto".into(),
            Self::Fixed(n) => n.to_string(),
        }
    }
    pub fn label(self) -> String {
        match self {
            Self::Off => "Off (stock)".into(),
            Self::Auto => "Auto (adaptive)".into(),
            Self::Fixed(n) => format!("Fixed: {n} workers"),
        }
    }
    /// The settings page's next choice.
    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::Off,
            Self::Off => Self::Fixed(2),
            Self::Fixed(n) if n < 8 => Self::Fixed(n + 2),
            Self::Fixed(_) => Self::Auto,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub governor: GovernorMode,
    /// Frame-rate cap for an unfocused window with a world open; 0 is no cap.
    pub background_fps: u32,
    /// Frame-rate cap for a minimised window; 0 is no cap.
    pub minimized_fps: u32,
    /// Switch on Horizon's own block-entity caches.
    pub culling: bool,
    /// Hollow leaf culling, across section borders too: Horizon's `hollow` mode while
    /// the player's own leaf culling is off.
    pub leaves: bool,
    /// Greedy meshing (greedy.rs), chosen when the game starts.
    pub greedy: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            governor: GovernorMode::Auto,
            background_fps: 30,
            minimized_fps: 5,
            // Off: three interleaved benchmark rounds on the reference laptop measured no
            // gain from the caches in scenes without many block entities (docs/benchmarks.md).
            culling: false,
            // Off: it thins tree canopies visibly, and measured no faster.
            leaves: false,
            // Off: on Horizon builds with the compact quad layout (Sunset 0.3's base), that
            // layout already takes the GPU time greedy meshing saved, and greedy mode turns it
            // off; both measured the same (docs/benchmarks.md).
            greedy: false,
        }
    }
}

/// A frame-rate setting: a number, or "off"/"0" for no cap.
pub fn parse_fps(s: &str) -> Option<u32> {
    match s.trim().to_ascii_lowercase().as_str() {
        "off" | "none" | "0" => Some(0),
        n => n.parse::<u32>().ok().filter(|&n| (1..=260).contains(&n)),
    }
}

pub fn parse_bool(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "on" | "true" | "yes" => Some(true),
        "off" | "false" | "no" => Some(false),
        _ => None,
    }
}

pub fn fps_label(fps: u32) -> String {
    if fps == 0 {
        "Off".into()
    } else {
        format!("{fps} FPS")
    }
}

impl Settings {
    /// From the game's per-mod settings (`native_setting`); missing or bad
    /// values keep their defaults.
    pub fn read(get: impl Fn(&str) -> Option<String>) -> Self {
        let d = Self::default();
        Self {
            governor: get(KEY_GOVERNOR)
                .and_then(|v| GovernorMode::parse(&v))
                .unwrap_or(d.governor),
            background_fps: get(KEY_BACKGROUND_FPS)
                .and_then(|v| parse_fps(&v))
                .unwrap_or(d.background_fps),
            minimized_fps: get(KEY_MINIMIZED_FPS)
                .and_then(|v| parse_fps(&v))
                .unwrap_or(d.minimized_fps),
            culling: get(KEY_CULLING)
                .and_then(|v| parse_bool(&v))
                .unwrap_or(d.culling),
            leaves: get(KEY_LEAVES)
                .and_then(|v| parse_bool(&v))
                .unwrap_or(d.leaves),
            greedy: get(KEY_GREEDY)
                .and_then(|v| parse_bool(&v))
                .unwrap_or(d.greedy),
        }
    }
    /// Every setting as (key, value), to save.
    pub fn entries(&self) -> [(&'static str, String); 6] {
        let on = |b: bool| if b { "on" } else { "off" }.to_string();
        [
            (KEY_GOVERNOR, self.governor.as_setting()),
            (KEY_BACKGROUND_FPS, self.background_fps.to_string()),
            (KEY_MINIMIZED_FPS, self.minimized_fps.to_string()),
            (KEY_CULLING, on(self.culling)),
            (KEY_LEAVES, on(self.leaves)),
            (KEY_GREEDY, on(self.greedy)),
        ]
    }
}

pub fn on_off(b: bool) -> &'static str {
    if b { "On" } else { "Off" }
}

/// The settings page's next background-FPS choice.
pub fn next_background_fps(fps: u32) -> u32 {
    match fps {
        30 => 15,
        15 => 60,
        60 => 0,
        _ => 30,
    }
}

/// The settings page's next minimised-FPS choice.
pub fn next_minimized_fps(fps: u32) -> u32 {
    match fps {
        5 => 1,
        1 => 10,
        10 => 0,
        _ => 5,
    }
}

// ── Background FPS ───────────────────────────────────────────────────────────

/// The cap Sunset puts on the frame rate, if any: minimised windows draw
/// nothing anyone sees, and an unfocused window behind another program only
/// needs to keep up. Horizon keeps the lower of this and its own limit.
pub fn background_fps(s: &Settings, focused: bool, minimized: bool, in_world: bool) -> Option<i32> {
    if minimized && s.minimized_fps > 0 {
        return Some(s.minimized_fps as i32);
    }
    if !focused && in_world && s.background_fps > 0 {
        return Some(s.background_fps as i32);
    }
    None
}

// ── Worker governor ──────────────────────────────────────────────────────────

/// A frame this much slower than the running average is a stutter...
const STUTTER_RATIO: f32 = 2.0;
/// ...if it is also this many milliseconds slower...
const STUTTER_MARGIN_MS: f32 = 8.0;
/// ...and at least this slow (a 50 FPS frame).
const STUTTER_FLOOR_MS: f32 = 20.0;
/// After a cut, the next stutter may cut again only after this long (the
/// workers that were running finish their jobs first).
const CUT_COOLDOWN_S: f64 = 0.5;
/// Frames smooth for this long earn one more worker.
const RAISE_AFTER_S: f64 = 4.0;
/// The average's weight for a new frame.
const EMA_ALPHA: f32 = 0.05;

/// The adaptive cap: additive increase, multiplicative decrease.
#[derive(Clone, Debug)]
pub struct Governor {
    /// Workers allowed now (Auto); 0 until the pool size is known.
    pub cap: usize,
    /// Average frame time, stutters left out.
    pub ema_ms: f32,
    smooth_since: f64,
    last_cut: f64,
    pub cuts: u32,
    pub raises: u32,
    /// The last value handed to the pool (0: no cap).
    pub applied: usize,
}

impl Default for Governor {
    fn default() -> Self {
        Self::new()
    }
}

/// The fewest workers the governor leaves running: chunks keep loading.
pub fn min_workers(workers: usize) -> usize {
    workers.clamp(1, 2)
}

/// Where Auto starts: half the pool.
pub fn start_workers(workers: usize) -> usize {
    (workers / 2).max(min_workers(workers))
}

impl Governor {
    pub fn new() -> Self {
        Self {
            cap: 0,
            ema_ms: 0.0,
            smooth_since: 0.0,
            last_cut: f64::NEG_INFINITY,
            cuts: 0,
            raises: 0,
            applied: 0,
        }
    }

    /// Whether `frame_ms` is a stutter against the running average.
    pub fn is_stutter(&self, frame_ms: f32) -> bool {
        self.ema_ms > 0.0
            && frame_ms >= STUTTER_FLOOR_MS
            && frame_ms > self.ema_ms * STUTTER_RATIO
            && frame_ms > self.ema_ms + STUTTER_MARGIN_MS
    }

    /// One frame: the cap for the pool (0 lets every worker run). `workers` is
    /// the pool's size, `playing` whether the player is in a world with no
    /// screen over it, `now` seconds on any steady clock.
    pub fn frame(
        &mut self,
        mode: GovernorMode,
        workers: usize,
        playing: bool,
        now: f64,
        frame_ms: f32,
    ) -> usize {
        let workers = workers.max(1);
        let cap = match mode {
            GovernorMode::Off => 0,
            // Menus, pause and loading screens get every worker: nobody is
            // watching frames there, and the world should load fast.
            _ if !playing => 0,
            GovernorMode::Fixed(n) => n.clamp(1, workers),
            GovernorMode::Auto => self.adapt(workers, now, frame_ms),
        };
        // A cap at the pool's size is no cap.
        self.applied = if cap >= workers { 0 } else { cap };
        self.applied
    }

    fn adapt(&mut self, workers: usize, now: f64, frame_ms: f32) -> usize {
        let (min, max) = (min_workers(workers), workers);
        if self.cap == 0 {
            self.cap = start_workers(workers);
            self.smooth_since = now;
        }
        self.cap = self.cap.clamp(min, max);
        if !frame_ms.is_finite() || frame_ms <= 0.0 {
            return self.cap;
        }
        if self.is_stutter(frame_ms) {
            if now - self.last_cut >= CUT_COOLDOWN_S && self.cap > min {
                self.cap = (self.cap * 3 / 4).max(min);
                self.cuts += 1;
                self.last_cut = now;
            }
            self.smooth_since = now;
            // A stutter doesn't move the average: it is what we compare against.
            return self.cap;
        }
        self.ema_ms = if self.ema_ms == 0.0 {
            frame_ms
        } else {
            self.ema_ms + (frame_ms - self.ema_ms) * EMA_ALPHA
        };
        if now - self.smooth_since >= RAISE_AFTER_S {
            if self.cap < max {
                self.cap += 1;
                self.raises += 1;
            }
            self.smooth_since = now;
        }
        self.cap
    }
}

// ── The culling preset ───────────────────────────────────────────────────────

/// The block-entity caches as the player had them before the preset switched them on,
/// so turning it off gives the player's own values back. Opt-in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct CullingBefore {
    pub saved: bool,
    /// The seven block-entity caches, in the order frame.rs lists them.
    pub caches: [bool; 7],
}

// ── Per-window state ─────────────────────────────────────────────────────────

pub struct State {
    pub settings: Settings,
    pub loaded: bool,
    pub governor: Governor,
    pub clock: Instant,
    /// The preset as applied now.
    pub culling_applied: bool,
    pub culling_before: CullingBefore,
    /// Leaf culling as applied now, and whether Sunset switched Horizon's mode from
    /// off to hollow (to switch it back).
    pub leaves_applied: bool,
    pub leaves_switched: bool,
}

impl State {
    fn new() -> Self {
        Self {
            settings: Settings::default(),
            loaded: false,
            governor: Governor::new(),
            clock: Instant::now(),
            culling_applied: false,
            culling_before: CullingBefore::default(),
            leaves_applied: false,
            leaves_switched: false,
        }
    }
}

thread_local! {
    // The window's game runs on one thread; its hooks see the same state.
    static STATE: RefCell<State> = RefCell::new(State::new());
}

pub fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|s| f(&mut s.borrow_mut()))
}

pub fn settings() -> Settings {
    with(|s| s.settings)
}

/// Seconds since the window's first frame.
pub fn now() -> f64 {
    with(|s| s.clock.elapsed().as_secs_f64())
}

// ── /sunset ──────────────────────────────────────────────────────────────────

#[derive(Debug, PartialEq, Eq)]
pub enum Cmd {
    Status,
    Help,
    Governor(GovernorMode),
    BackgroundFps(u32),
    MinimizedFps(u32),
    Culling(bool),
    Leaves(bool),
    Greedy(bool),
    Reset,
    Error(String),
}

/// `rest` is what follows `sunset`.
pub fn parse_cmd(rest: &str) -> Cmd {
    let args: Vec<&str> = rest.split_whitespace().collect();
    match args.as_slice() {
        [] | ["status"] => Cmd::Status,
        ["help"] => Cmd::Help,
        ["reset"] => Cmd::Reset,
        ["governor", v] => GovernorMode::parse(v)
            .map(Cmd::Governor)
            .unwrap_or_else(|| Cmd::Error("governor takes auto, off or a worker count".into())),
        ["bgfps", v] => parse_fps(v)
            .map(Cmd::BackgroundFps)
            .unwrap_or_else(|| Cmd::Error("bgfps takes 1-260 or off".into())),
        ["minfps", v] => parse_fps(v)
            .map(Cmd::MinimizedFps)
            .unwrap_or_else(|| Cmd::Error("minfps takes 1-260 or off".into())),
        ["culling", v] => parse_bool(v)
            .map(Cmd::Culling)
            .unwrap_or_else(|| Cmd::Error("culling takes on or off".into())),
        ["leaves", v] => parse_bool(v)
            .map(Cmd::Leaves)
            .unwrap_or_else(|| Cmd::Error("leaves takes on or off".into())),
        ["greedy", v] => parse_bool(v)
            .map(Cmd::Greedy)
            .unwrap_or_else(|| Cmd::Error("greedy takes on or off".into())),
        _ => Cmd::Error("unknown command: /sunset help".into()),
    }
}

pub const HELP: [&str; 9] = [
    "Sunset commands:",
    "  /sunset                     status: workers, stutters, settings",
    "  /sunset governor <auto|off|N>  chunk workers while you play",
    "  /sunset bgfps <N|off>       FPS cap when the window is in the background",
    "  /sunset minfps <N|off>      FPS cap when the window is minimised",
    "  /sunset greedy <on|off>     greedy meshing (from the next start)",
    "  /sunset leaves <on|off>     hollow leaf culling, across section borders too",
    "  /sunset culling <on|off>    Horizon's block-entity caches",
    "  /sunset reset               defaults",
];

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 13;

    fn settle(g: &mut Governor, frames: usize, t: &mut f64, ms: f32) -> usize {
        let mut cap = 0;
        for _ in 0..frames {
            *t += ms as f64 / 1000.0;
            cap = g.frame(GovernorMode::Auto, W, true, *t, ms);
        }
        cap
    }

    #[test]
    fn auto_starts_at_half_the_pool() {
        let mut g = Governor::new();
        assert_eq!(g.frame(GovernorMode::Auto, W, true, 0.0, 7.0), 6);
        assert_eq!(start_workers(1), 1);
        assert_eq!(start_workers(3), 2);
    }

    #[test]
    fn menus_and_off_leave_every_worker() {
        let mut g = Governor::new();
        assert_eq!(g.frame(GovernorMode::Auto, W, false, 0.0, 7.0), 0);
        assert_eq!(g.frame(GovernorMode::Off, W, true, 0.1, 7.0), 0);
        assert_eq!(g.frame(GovernorMode::Fixed(4), W, false, 0.2, 7.0), 0);
        assert_eq!(g.frame(GovernorMode::Fixed(4), W, true, 0.3, 7.0), 4);
        // A fixed count at or above the pool is no cap.
        assert_eq!(g.frame(GovernorMode::Fixed(40), W, true, 0.4, 7.0), 0);
    }

    #[test]
    fn a_stutter_cuts_by_a_quarter_once_per_cooldown() {
        let mut g = Governor::new();
        let mut t = 0.0;
        settle(&mut g, 100, &mut t, 7.0);
        let before = g.cap;
        t += 0.06;
        let cut = g.frame(GovernorMode::Auto, W, true, t, 60.0);
        assert_eq!(cut, (before * 3 / 4).max(2));
        // Another stutter right after waits for the cooldown.
        t += 0.06;
        assert_eq!(g.frame(GovernorMode::Auto, W, true, t, 60.0), cut);
        t += 0.6;
        assert!(g.frame(GovernorMode::Auto, W, true, t, 60.0) < cut);
        assert_eq!(g.cuts, 2);
    }

    #[test]
    fn never_below_two_workers() {
        let mut g = Governor::new();
        let mut t = 0.0;
        settle(&mut g, 50, &mut t, 7.0);
        for _ in 0..40 {
            t += 1.0;
            g.frame(GovernorMode::Auto, W, true, t, 200.0);
        }
        assert_eq!(g.cap, 2);
    }

    #[test]
    fn smooth_frames_add_one_worker_every_few_seconds() {
        let mut g = Governor::new();
        let mut t = 0.0;
        let start = g.frame(GovernorMode::Auto, W, true, t, 7.0);
        // 8.5 s of steady 7 ms frames: two raises.
        settle(&mut g, 1215, &mut t, 7.0);
        assert_eq!(g.cap, start + 2);
        // It stops at the pool's size, which means no cap.
        settle(&mut g, 20_000, &mut t, 7.0);
        assert_eq!(g.cap, W);
        assert_eq!(g.applied, 0);
    }

    #[test]
    fn vsync_frames_are_not_stutters_but_dropped_frames_are() {
        let mut g = Governor::new();
        let mut t = 0.0;
        settle(&mut g, 300, &mut t, 16.7);
        assert!(!g.is_stutter(18.0));
        assert!(!g.is_stutter(25.0));
        assert!(g.is_stutter(34.0));
    }

    #[test]
    fn background_fps_caps() {
        let s = Settings::default();
        assert_eq!(background_fps(&s, true, false, true), None);
        assert_eq!(background_fps(&s, false, false, true), Some(30));
        // Unfocused on the title screen: vanilla's own menu limit applies.
        assert_eq!(background_fps(&s, false, false, false), None);
        assert_eq!(background_fps(&s, false, true, true), Some(5));
        let off = Settings { background_fps: 0, minimized_fps: 0, ..s };
        assert_eq!(background_fps(&off, false, true, true), None);
    }

    #[test]
    fn settings_round_trip_and_survive_bad_values() {
        let s = Settings {
            governor: GovernorMode::Fixed(6),
            background_fps: 15,
            minimized_fps: 0,
            culling: true,
            leaves: true,
            greedy: false,
        };
        let entries = s.entries();
        let read = Settings::read(|k| entries.iter().find(|(e, _)| *e == k).map(|(_, v)| v.clone()));
        assert_eq!(read, s);
        let bad = Settings::read(|_| Some("banana".into()));
        assert_eq!(bad, Settings::default());
    }

    #[test]
    fn commands_parse() {
        assert_eq!(parse_cmd(""), Cmd::Status);
        assert_eq!(parse_cmd(" governor auto"), Cmd::Governor(GovernorMode::Auto));
        assert_eq!(parse_cmd(" governor 4"), Cmd::Governor(GovernorMode::Fixed(4)));
        assert_eq!(parse_cmd(" bgfps off"), Cmd::BackgroundFps(0));
        assert_eq!(parse_cmd(" minfps 2"), Cmd::MinimizedFps(2));
        assert_eq!(parse_cmd(" culling off"), Cmd::Culling(false));
        assert_eq!(parse_cmd(" leaves on"), Cmd::Leaves(true));
        assert_eq!(parse_cmd(" greedy off"), Cmd::Greedy(false));
        assert!(matches!(parse_cmd(" governor 0"), Cmd::Error(_)));
        assert!(matches!(parse_cmd(" bgfps 999"), Cmd::Error(_)));
    }

    #[test]
    fn page_choices_cycle_back() {
        let mut m = GovernorMode::Auto;
        for _ in 0..6 {
            m = m.next();
        }
        assert_eq!(m, GovernorMode::Auto);
        assert_eq!(next_background_fps(next_background_fps(next_background_fps(next_background_fps(30)))), 30);
        assert_eq!(next_minimized_fps(next_minimized_fps(next_minimized_fps(next_minimized_fps(5)))), 5);
    }
}
