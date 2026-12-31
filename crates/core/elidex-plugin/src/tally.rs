//! Counts by name, written to standard error every five seconds. For measurement.

use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

type Counts = BTreeMap<(&'static str, String), u64>;

static COUNTS: Mutex<Counts> = Mutex::new(BTreeMap::new());
static WRITER: OnceLock<()> = OnceLock::new();

/// Add one to `kind`, `name`.
pub fn count(kind: &'static str, name: &str) {
    let name: String = name
        .chars()
        .take(48)
        .map(|c| if c.is_ascii_graphic() { c } else { '?' })
        .collect();
    *COUNTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .entry((kind, name))
        .or_default() += 1;
    WRITER.get_or_init(|| {
        std::thread::spawn(write);
    });
}

fn write() {
    let begun = Instant::now();
    let mut written = Counts::new();
    loop {
        std::thread::sleep(Duration::from_secs(5));
        let now = COUNTS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        for (key, count) in &now {
            if written.get(key) != Some(count) {
                eprintln!(
                    "TALLY {} {} {} {count}",
                    begun.elapsed().as_secs(),
                    key.0,
                    key.1
                );
            }
        }
        written = now;
    }
}

/// One line: what happens, and the seconds since the program first asked.
pub fn stage(text: &str) {
    static BEGUN: OnceLock<Instant> = OnceLock::new();
    let at = BEGUN.get_or_init(Instant::now).elapsed().as_secs_f32();
    eprintln!("STAGE {at:.2} {text}");
}

/// What one layout pass did, on its own thread. Texts are kept as hashes only.
#[derive(Default)]
struct Pass {
    measuring: u32,
    laid_out: HashMap<u64, [u32; 2]>,
    asked: HashMap<u64, u32>,
    shaped: [u64; 2],
    shape_time: Duration,
    texts: HashSet<u64>,
    families: u64,
    sites: BTreeMap<(&'static str, u32), Site>,
}

/// The layouts one place in the code asked for.
#[derive(Default)]
struct Site {
    active: u32,
    began: Option<Instant>,
    /// Calls for the final layout, and to measure.
    calls: [u32; 2],
    /// The boxes laid out while a call was running, the called ones included.
    under: [u32; 2],
    time: Duration,
}

/// While it lives, the work belongs to `site`: a file and a line, or a name and 0.
pub struct At((&'static str, u32));

#[must_use]
pub fn at(site: (&'static str, u32), is_probe: bool) -> At {
    PASS.with_borrow_mut(|pass| {
        let entry = pass.sites.entry(site).or_default();
        entry.calls[usize::from(is_probe)] += 1;
        entry.active += 1;
        if entry.active == 1 {
            entry.began = Some(Instant::now());
        }
    });
    At(site)
}

impl Drop for At {
    fn drop(&mut self) {
        PASS.with_borrow_mut(|pass| {
            let Some(entry) = pass.sites.get_mut(&self.0) else {
                return;
            };
            entry.active = entry.active.saturating_sub(1);
            if entry.active == 0 {
                if let Some(began) = entry.began.take() {
                    entry.time += began.elapsed();
                }
            }
        });
    }
}

thread_local! {
    static PASS: RefCell<Pass> = RefCell::default();
    static SHAPER: RefCell<Shaper> = RefCell::default();
}

/// Runs `work` and leaves the counts of the thread as they were before it.
pub fn apart<T>(work: impl FnOnce() -> T) -> T {
    let pass = PASS.take();
    let shaper = SHAPER.take();
    let result = work();
    PASS.set(pass);
    SHAPER.set(shaper);
    result
}

/// While it lives, the work belongs to a measurement and not to the final layout.
pub struct Measuring(bool);

#[must_use]
pub fn measuring(is: bool) -> Measuring {
    if is {
        PASS.with_borrow_mut(|pass| pass.measuring += 1);
    }
    Measuring(is)
}

impl Drop for Measuring {
    fn drop(&mut self) {
        if self.0 {
            PASS.with_borrow_mut(|pass| pass.measuring = pass.measuring.saturating_sub(1));
        }
    }
}

pub fn laid_out(entity: u64) {
    PASS.with_borrow_mut(|pass| {
        let measuring = usize::from(pass.measuring > 0);
        pass.laid_out.entry(entity).or_default()[measuring] += 1;
        for site in pass.sites.values_mut().filter(|site| site.active > 0) {
            site.under[measuring] += 1;
        }
    });
}

pub fn asked(entity: u64) {
    PASS.with_borrow_mut(|pass| *pass.asked.entry(entity).or_default() += 1);
}

pub fn family() {
    PASS.with_borrow_mut(|pass| pass.families += 1);
}

pub fn shaped(text: impl Hash, took: Duration) {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    PASS.with_borrow_mut(|pass| {
        pass.shaped[usize::from(pass.measuring > 0)] += 1;
        pass.shape_time += took;
        pass.texts.insert(hasher.finish());
    });
}

/// What the thread has given the shaper so far. Texts are kept as hashes only.
#[derive(Default)]
struct Shaper {
    calls: u64,
    runs: u64,
    inputs: HashSet<u64>,
    text_bytes: u64,
    glyphs: u64,
    longest_text: usize,
    most_glyphs: usize,
    /// Runs for a span that no table may hold.
    without_table: u64,
    most_held: usize,
    replaced: u64,
    cleared: u64,
    said: [u64; 2],
}

/// A table took a result and holds `bytes` now.
pub fn shaper_held(bytes: usize, replaced: bool, cleared: bool) {
    SHAPER.with_borrow_mut(|shaper| {
        shaper.most_held = shaper.most_held.max(bytes);
        shaper.replaced += u64::from(replaced);
        shaper.cleared += u64::from(cleared);
    });
}

pub fn shaper_without_table() {
    SHAPER.with_borrow_mut(|shaper| shaper.without_table += 1);
}

/// The shaper ran, because the document had no such glyphs yet.
pub fn shaper_ran() {
    SHAPER.with_borrow_mut(|shaper| shaper.runs += 1);
}

/// One question for the glyphs of a span. `text_bytes` counts the text and both contexts.
pub fn shaper_asked(input: impl Hash, text_bytes: usize, glyphs: usize) {
    let mut hasher = DefaultHasher::new();
    input.hash(&mut hasher);
    SHAPER.with_borrow_mut(|shaper| {
        shaper.calls += 1;
        if shaper.inputs.insert(hasher.finish()) {
            shaper.text_bytes += text_bytes as u64;
            shaper.glyphs += glyphs as u64;
            shaper.longest_text = shaper.longest_text.max(text_bytes);
            shaper.most_glyphs = shaper.most_glyphs.max(glyphs);
        }
    });
}

/// Says the sums since the thread began, when the shaper ran since the last time.
pub fn shaper_sums() {
    SHAPER.with_borrow_mut(|shaper| {
        let sums = [shaper.inputs.len() as u64, shaper.runs];
        if shaper.said == sums {
            return;
        }
        shaper.said = sums;
        stage(&format!(
            "shaper so far: {} asked, {} runs, {} distinct inputs of {} bytes and {} glyphs, \
             the largest {} bytes, {} glyphs; {} runs without a table, the fullest table {} \
             bytes, {} replaced, {} cleared",
            shaper.calls,
            shaper.runs,
            shaper.inputs.len(),
            shaper.text_bytes,
            shaper.glyphs,
            shaper.longest_text,
            shaper.most_glyphs,
            shaper.without_table,
            shaper.most_held,
            shaper.replaced,
            shaper.cleared
        ));
    });
}

fn spread(counts: impl Iterator<Item = u32>) -> String {
    let (mut all, mut most, mut elements) = (0_u64, 0, 0_u64);
    let mut bins = [0_u64; 12];
    for n in counts {
        all += u64::from(n);
        most = most.max(n);
        elements += 1;
        bins[(n.max(1).ilog2() as usize).min(11)] += 1;
    }
    format!("{all} on {elements} elements, most {most}, by power of two {bins:?}")
}

/// Ends the count of a pass and starts the next. `kind` names an element for the few that
/// were laid out the most.
pub fn layout_pass(kind: impl Fn(u64) -> String) {
    let pass = PASS.take();
    let sum = |[last, measured]: &[u32; 2]| last + measured;
    stage(&format!(
        "layout in place: {}",
        spread(pass.laid_out.values().map(|n| n[0]).filter(|n| *n > 0))
    ));
    stage(&format!(
        "layout to measure: {}",
        spread(pass.laid_out.values().map(|n| n[1]).filter(|n| *n > 0))
    ));
    stage(&format!(
        "min and max asked: {}",
        spread(pass.asked.values().copied())
    ));
    stage(&format!(
        "shaped: {} in place, {} to measure, {} distinct, {:.2} seconds, {} family look-ups",
        pass.shaped[0],
        pass.shaped[1],
        pass.texts.len(),
        pass.shape_time.as_secs_f32(),
        pass.families
    ));
    shaper_sums();
    for ((file, line), site) in &pass.sites {
        stage(&format!(
            "asked by {}:{line}: {} in place, {} to measure; under it {} in place, {} to measure, {:.3} seconds",
            file.trim_start_matches("crates/layout/"),
            site.calls[0],
            site.calls[1],
            site.under[0],
            site.under[1],
            site.time.as_secs_f32()
        ));
    }
    let mut most: Vec<_> = pass.laid_out.iter().collect();
    most.sort_by_key(|(entity, n)| (std::cmp::Reverse(sum(n)), **entity));
    for (entity, n) in most.into_iter().take(12) {
        stage(&format!(
            "most: {} in place, {} to measure, {}",
            n[0],
            n[1],
            kind(*entity)
        ));
    }
}

/// Lines of text that are much higher than the font: tag, left, top, height, font size.
#[derive(Default)]
struct HighLines {
    now: Vec<(String, [i64; 4])>,
    written: Vec<(String, [i64; 4])>,
}

thread_local!(static HIGH: RefCell<HighLines> = RefCell::default());

pub fn text_line(tag: impl FnOnce() -> String, place: [f32; 4]) {
    let [.., height, font] = place;
    if height - 1.2 * font < 6.0 {
        return;
    }
    #[allow(clippy::cast_possible_truncation)]
    let place = place.map(|n| n.round() as i64);
    HIGH.with_borrow_mut(|high| high.now.push((tag(), place)));
}

/// Write the first high lines of a display list, if they differ from the last ones written.
pub fn high_lines() {
    HIGH.with_borrow_mut(|high| {
        let now = std::mem::take(&mut high.now);
        if now == high.written {
            return;
        }
        stage(&format!("high lines: {}", now.len()));
        for (tag, [left, top, height, font]) in now.iter().take(60) {
            stage(&format!(
                "high line: {tag} at {left} {top}, {height} high, font {font}"
            ));
        }
        high.written = now;
    });
}

/// What the rule index did for a sample of the collections of a pass.
#[derive(Default)]
struct Index {
    calls: u64,
    samples: u64,
    /// Every rule tried, and the index asked.
    times: [Duration; 2],
    /// Samples of a sheet by the share of its rules that are candidates, in tenths.
    shares: [u64; 10],
    most: f64,
}

thread_local!(static INDEX: RefCell<Index> = RefCell::default());

/// Whether to time this collection: one of 32.
#[must_use]
pub fn index_sample() -> bool {
    INDEX.with_borrow_mut(|index| {
        index.calls += 1;
        index.calls % 32 == 1
    })
}

pub fn index_share(candidates: usize, rules: usize) {
    INDEX.with_borrow_mut(|index| {
        index.shares[(candidates * 10 / rules.max(1)).min(9)] += 1;
        #[allow(clippy::cast_precision_loss)]
        let share = candidates as f64 / rules.max(1) as f64;
        index.most = index.most.max(share);
    });
}

/// Times both ways, the first of them in turn.
pub fn index_times(time: impl Fn(bool) -> Duration) {
    let first = INDEX.with_borrow(|index| index.samples % 2 == 1);
    let (a, b) = (time(first), time(!first));
    INDEX.with_borrow_mut(|index| {
        index.samples += 1;
        index.times[usize::from(first)] += a;
        index.times[usize::from(!first)] += b;
    });
}

pub fn index_sums() {
    let index = INDEX.take();
    stage(&format!(
        "rule index: {} collections, {} timed, every rule {:.3} ms, index {:.3} ms; \
         candidates by tenths of a sheet {:?}, most {:.1}%",
        index.calls,
        index.samples,
        index.times[0].as_secs_f64() * 1e3,
        index.times[1].as_secs_f64() * 1e3,
        index.shares,
        index.most * 100.0
    ));
}
