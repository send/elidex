//! Process-wide start limits. A returned permit goes directly to the
//! oldest pending registration, even if the releasing broker runs first.

use crossbeam_channel::{Receiver, Sender, TrySendError};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex, Weak};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Class {
    Ordinary,
    Navigation,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct Candidate {
    pub tree: u64,
    pub class: Class,
}

impl Candidate {
    fn lane(self) -> Option<u64> {
        match self.class {
            Class::Ordinary => Some(self.tree),
            Class::Navigation => None,
        }
    }
}

type Signal = Sender<()>;
type Generation = u64;

#[derive(Default)]
struct Lane {
    // Includes grants not yet collected by a broker.
    used: usize,
    waiting: BTreeMap<Generation, Weak<Signal>>,
    granted: HashSet<Generation>,
}

impl Lane {
    fn release(&mut self) -> Option<(Generation, Weak<Signal>)> {
        if let Some((id, wake)) = self.waiting.pop_first() {
            self.granted.insert(id);
            Some((id, wake))
        } else {
            self.used -= 1;
            None
        }
    }
}

#[derive(Default)]
struct State {
    next: Generation,
    lanes: HashMap<Option<u64>, Lane>,
}

pub(crate) struct Pool {
    limit: usize,
    state: Mutex<State>,
}

impl Pool {
    pub(crate) fn new(limit: usize) -> Arc<Self> {
        Arc::new(Self {
            limit,
            state: Mutex::default(),
        })
    }

    #[cfg(any(test, feature = "test-hooks"))]
    pub(crate) fn counts(&self, tree: Option<u64>) -> (usize, usize, usize) {
        self.lock().lanes.get(&tree).map_or((0, 0, 0), |lane| {
            (lane.used, lane.granted.len(), lane.waiting.len())
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    // None returns a running permit. Some withdraws only that generation.
    fn release(&self, key: Candidate, generation: Option<Generation>) {
        self.release_with(key, generation, || {});
    }

    fn release_with(
        &self,
        key: Candidate,
        generation: Option<Generation>,
        before_signal: impl Fn(),
    ) {
        let notice = self.lock().release(key, generation);
        self.notify(key, notice, before_signal);
    }

    fn notify(
        &self,
        key: Candidate,
        mut notice: Option<(Generation, Weak<Signal>)>,
        before_signal: impl Fn(),
    ) {
        loop {
            let Some((id, wake)) = notice else { return };
            before_signal();
            // Full means the receiver already owes us a scan. A failed
            // signal can only reclaim a grant that hasn't been collected.
            if let Some(tx) = wake.upgrade() {
                if !matches!(tx.try_send(()), Err(TrySendError::Disconnected(()))) {
                    return;
                }
            }
            notice = self.lock().release(key, Some(id));
        }
    }
}

impl State {
    fn release(
        &mut self,
        key: Candidate,
        generation: Option<Generation>,
    ) -> Option<(Generation, Weak<Signal>)> {
        let lane = self.lanes.get_mut(&key.lane())?;
        if let Some(id) = generation {
            if !lane.granted.remove(&id) {
                lane.waiting.remove(&id);
                return None;
            }
        }
        let next = lane.release();
        if lane.used == 0 {
            self.lanes.remove(&key.lane());
        }
        next
    }
}

static PROCESS: LazyLock<Arc<Pool>> =
    LazyLock::new(|| Pool::new(crate::transport::DEFAULT_CONNECTION_LIMIT));

pub(crate) struct Permit {
    pool: Arc<Pool>,
    key: Candidate,
}

impl Permit {
    pub(crate) fn candidate(&self) -> Candidate {
        self.key
    }

    pub(crate) fn class(&self) -> Class {
        self.key.class
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        self.pool.release(self.key, None);
    }
}

/// One owner per broker. All registrations share a coalescing doorbell.
pub(crate) struct Starts {
    pool: Arc<Pool>,
    #[cfg(test)]
    pub queries: HashMap<u64, usize>,
    pending: HashMap<Candidate, Generation>,
    signal: Arc<Signal>,
    pub wake: Receiver<()>,
}

impl Default for Starts {
    fn default() -> Self {
        Self::new(Arc::clone(&PROCESS))
    }
}

impl Starts {
    #[cfg(feature = "test-hooks")]
    pub(crate) fn hold_tree(tree: u64) -> impl Fn() -> usize {
        let mut starts = Self::default();
        let held: Vec<_> = (0..starts.pool.limit)
            .map(|_| {
                starts
                    .acquire(Candidate {
                        tree,
                        class: Class::Ordinary,
                    })
                    .expect("idle test tree")
            })
            .collect();
        move || {
            let (used, grants, waiting) = starts.pool.counts(Some(tree));
            assert_eq!((used, grants), (held.len(), 0));
            waiting
        }
    }

    pub(crate) fn new(pool: Arc<Pool>) -> Self {
        let (signal, wake) = crossbeam_channel::bounded(1);
        Self {
            pool,
            #[cfg(test)]
            queries: HashMap::new(),
            pending: HashMap::new(),
            signal: Arc::new(signal),
            wake,
        }
    }

    #[cfg(any(test, feature = "test-hooks"))]
    pub(crate) fn acquire(&mut self, key: Candidate) -> Option<Permit> {
        let pool = Arc::clone(&self.pool);
        let claimed = self.claim(&mut pool.lock(), key);
        if claimed {
            Some(Permit { pool, key })
        } else {
            None
        }
    }

    // The broker owns both orders. Consult the ordinary order first,
    // then the independent navigation order, in a single critical section.
    pub(crate) fn choose(
        &mut self,
        ordinary: Option<&BTreeMap<u64, u64>>,
        roots: &BTreeMap<u64, u64>,
        blocked: &mut HashSet<Candidate>,
    ) -> Option<Permit> {
        let pool = Arc::clone(&self.pool);
        let mut state = pool.lock();
        for (class, order) in [
            (Class::Ordinary, ordinary),
            (Class::Navigation, Some(roots)),
        ] {
            let Some(order) = order else { continue };
            for &tree in order.values() {
                let key = Candidate { tree, class };
                if blocked.contains(&key) {
                    // Skip only a still-pending generation. A simultaneous
                    // root grant returned on an earlier step has no entry.
                    if self
                        .pending
                        .get(&key)
                        .is_some_and(|id| !state.lanes[&key.lane()].granted.contains(id))
                    {
                        continue;
                    }
                    blocked.remove(&key);
                }
                #[cfg(test)]
                {
                    *self.queries.entry(tree).or_default() += 1;
                }
                if !self.claim(&mut state, key) {
                    blocked.insert(key);
                    continue;
                }
                let root = Candidate {
                    tree,
                    class: Class::Navigation,
                };
                let notice = if class == Class::Ordinary {
                    self.return_root(&mut state, root)
                } else {
                    None
                };
                drop(state);
                pool.notify(root, notice, || {});
                return Some(Permit { pool, key });
            }
        }
        None
    }

    fn return_root(
        &mut self,
        state: &mut State,
        root: Candidate,
    ) -> Option<(Generation, Weak<Signal>)> {
        let id = *self.pending.get(&root)?;
        if !state.lanes.get(&None)?.granted.contains(&id) {
            return None;
        }
        self.pending.remove(&root);
        state.release(root, Some(id))
    }

    fn claim(&mut self, state: &mut State, key: Candidate) -> bool {
        let State { next, lanes } = state;
        let lane = lanes.entry(key.lane()).or_default();
        let limit = if key.class == Class::Navigation {
            1
        } else {
            self.pool.limit
        };
        if let Some(&id) = self.pending.get(&key) {
            if !lane.granted.remove(&id) {
                return false;
            }
            self.pending.remove(&key);
        } else if lane.used < limit {
            lane.used += 1;
        } else {
            let id = *next;
            *next = next.checked_add(1).expect("start generation exhausted");
            lane.waiting.insert(id, Arc::downgrade(&self.signal));
            self.pending.insert(key, id);
            return false;
        }
        true
    }

    pub(crate) fn retain(&mut self, eligible: impl Fn(Candidate) -> bool) {
        self.pending.retain(|&key, id| {
            if eligible(key) {
                return true;
            }
            self.pool.release(key, Some(*id));
            false
        });
    }

    #[cfg(test)]
    pub(crate) fn registrations(&self) -> usize {
        self.pending.len()
    }

    pub(crate) fn has_grant(&self) -> bool {
        if self.pending.is_empty() {
            return false;
        }
        let state = self.pool.lock();
        self.pending.iter().any(|(key, id)| {
            state
                .lanes
                .get(&key.lane())
                .is_some_and(|lane| lane.granted.contains(id))
        })
    }
}

impl Drop for Starts {
    fn drop(&mut self) {
        self.retain(|_| false);
    }
}

#[cfg(test)]
mod tests;
