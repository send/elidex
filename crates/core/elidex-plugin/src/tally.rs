//! Counts by name, written to standard error every five seconds. For measurement.

use std::collections::BTreeMap;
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
