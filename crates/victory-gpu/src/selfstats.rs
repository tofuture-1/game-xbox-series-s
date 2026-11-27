//! Frame statistics kept in the process, for judging a run without reading
//! anything from outside it: the interval of every presented frame (for the
//! percentiles the frame-rate line only averages), and the peaks of the
//! private memory and of the card's memory the run came to.
//!
//! Nothing here samples the desktop or another process: the frame times come
//! from this process's own presents, the memory from its own counters and
//! from the adapter it holds. `VICTORY_SELFSTATS=0` turns the lines off.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

/// Milliseconds of a frame, one bucket each; the last bucket is "4000 or
/// more".
const MOST: usize = 4000;
const BUCKETS: usize = MOST + 1;

fn bump(hist: &[AtomicU64; BUCKETS], ms: f64) {
    let at = ms.round().max(0.0) as usize;
    hist[at.min(MOST)].fetch_add(1, Relaxed);
}

fn count(hist: &[AtomicU64; BUCKETS]) -> u64 {
    hist.iter().map(|n| n.load(Relaxed)).sum()
}

/// The `p`th percentile (nearest rank) of a histogram, in milliseconds.
fn percentile(hist: &[AtomicU64; BUCKETS], p: f64) -> f64 {
    let total = count(hist);
    if total == 0 {
        return 0.0;
    }
    let rank = ((total as f64 * p / 100.0).ceil() as u64).max(1);
    let mut seen = 0u64;
    for (at, n) in hist.iter().enumerate() {
        seen += n.load(Relaxed);
        if seen >= rank {
            return at as f64;
        }
    }
    MOST as f64
}

fn max_of(hist: &[AtomicU64; BUCKETS]) -> f64 {
    hist.iter()
        .rposition(|n| n.load(Relaxed) > 0)
        .map_or(0.0, |at| at as f64)
}

static WINDOW: [AtomicU64; BUCKETS] = [const { AtomicU64::new(0) }; BUCKETS];
static ALL: [AtomicU64; BUCKETS] = [const { AtomicU64::new(0) }; BUCKETS];
static FRAMES: AtomicU64 = AtomicU64::new(0);

static PEAK_PRIVATE: AtomicU64 = AtomicU64::new(0);
static PEAK_WORKING: AtomicU64 = AtomicU64::new(0);
static PEAK_VRAM: AtomicU64 = AtomicU64::new(0);
static PEAK_SHARED: AtomicU64 = AtomicU64::new(0);

/// How many frames a window line covers (`VICTORY_SELFSTATS_WINDOW`, 64).
fn window_frames() -> u64 {
    static N: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *N.get_or_init(|| {
        std::env::var("VICTORY_SELFSTATS_WINDOW")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(64)
            .max(1)
    })
}

fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_SELFSTATS").is_none_or(|v| v != "0"))
}

static LAST: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);

/// A frame was presented: its interval since the one before goes into the
/// histograms, and every `window_frames` frames a line is printed.
pub(crate) fn presented() {
    if !on() {
        return;
    }
    let now = Instant::now();
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let Some(before) = *last else {
        *last = Some(now);
        return;
    };
    *last = Some(now);
    let ms = (now - before).as_secs_f64() * 1000.0;
    bump(&WINDOW, ms);
    bump(&ALL, ms);
    let frames = FRAMES.fetch_add(1, Relaxed) + 1;
    if frames % window_frames() != 0 {
        return;
    }
    let (working, private) = process_memory();
    PEAK_PRIVATE.fetch_max(private, Relaxed);
    PEAK_WORKING.fetch_max(working, Relaxed);
    let (vram, shared) = card_memory();
    PEAK_VRAM.fetch_max(vram, Relaxed);
    PEAK_SHARED.fetch_max(shared, Relaxed);
    tracing::info!(
        frames,
        window = format_args!(
            "p50={:.0}ms p95={:.0}ms p99={:.0}ms max={:.0}ms",
            percentile(&WINDOW, 50.0),
            percentile(&WINDOW, 95.0),
            percentile(&WINDOW, 99.0),
            max_of(&WINDOW)
        ),
        all = format_args!(
            "p50={:.0}ms p95={:.0}ms p99={:.0}ms",
            percentile(&ALL, 50.0),
            percentile(&ALL, 95.0),
            percentile(&ALL, 99.0)
        ),
        private = private >> 20,
        private_peak = PEAK_PRIVATE.load(Relaxed) >> 20,
        working = working >> 20,
        working_peak = PEAK_WORKING.load(Relaxed) >> 20,
        vram = vram >> 20,
        vram_peak = PEAK_VRAM.load(Relaxed) >> 20,
        shared_peak = PEAK_SHARED.load(Relaxed) >> 20,
        "SELFSTATS"
    );
    for n in WINDOW.iter() {
        n.store(0, Relaxed);
    }
}

/// This process's working set and private bytes.
fn process_memory() -> (u64, u64) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::ProcessStatus::{
            K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
        };
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        let mut c = PROCESS_MEMORY_COUNTERS {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..Default::default()
        };
        // SAFETY: our own process and a sized structure.
        unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
        (c.WorkingSetSize as u64, c.PagefileUsage as u64)
    }
    #[cfg(not(windows))]
    (0, 0)
}

/// The card's memory in use and the part of the PC's memory it uses.
fn card_memory() -> (u64, u64) {
    crate::host::host()
        .and_then(|h| h.video_memory())
        .map_or((0, 0), |m| (m[1], m[3]))
}
