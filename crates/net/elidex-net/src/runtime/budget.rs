//! Fetch admission across brokers. A client's contribution is capped even
//! when the last accepted body carries it past the threshold.
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use crate::Request;
use elidex_plugin::SecurityOrigin;

const CLIENT_REQUEST_METADATA_BYTES: u64 = 128 * 1024 * 1024;
const DOCUMENT_BYTES: u64 = 1024 * 1024;

/// Process request body budget in bytes. Producers may bound a single
/// snapshot with this value. Admission still checks aggregate usage.
pub const REQUEST_BODY_BUDGET_BYTES: usize = 128 * 1024 * 1024;

pub(crate) static PROCESS: LazyLock<Budget> =
    LazyLock::new(|| Budget::new(1088, REQUEST_BODY_BUDGET_BYTES as u64));

pub(crate) struct Budget {
    limit: Usage,
    ledger: Mutex<Ledger>,
}

#[derive(Default)]
struct Ledger {
    clients: HashMap<u64, Usage>,
    trees: HashMap<u64, Usage>,
    total: Usage,
    document: Usage,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
struct Usage {
    requests: usize,
    bytes: u64,
    metadata: u64,
}

impl Usage {
    fn request(request: &Request) -> Option<Self> {
        let mut size = request
            .url
            .as_str()
            .len()
            .checked_add(request.method.len())?;
        if let Some(SecurityOrigin::Tuple { scheme, host, .. }) = &request.origin {
            size = size.checked_add(scheme.len())?.checked_add(host.len())?;
        }
        for (name, value) in &request.headers {
            size = size
                .checked_add(size_of::<(String, String)>())?
                .checked_add(name.len())?
                .checked_add(value.len())?;
        }
        Some(Self {
            requests: 1,
            bytes: request.body.len() as u64,
            metadata: size as u64,
        })
    }

    fn accepts(self, limit: Self, factor: u64, metadata: u64) -> bool {
        self.requests < limit.requests * usize::try_from(factor).expect("small budget factor")
            && self.bytes < limit.bytes * factor
            && metadata <= limit.metadata * factor - self.metadata
    }

    fn capped(self, limit: Self, factor: u64) -> Self {
        Self {
            bytes: self.bytes.min(limit.bytes * factor),
            ..self
        }
    }

    fn add(self, other: Self) -> Self {
        Self {
            requests: self.requests + other.requests,
            bytes: self.bytes + other.bytes,
            metadata: self.metadata + other.metadata,
        }
    }

    fn subtract(self, other: Self) -> Self {
        Self {
            requests: self.requests - other.requests,
            bytes: self.bytes - other.bytes,
            metadata: self.metadata - other.metadata,
        }
    }
}

#[derive(Clone, Copy)]
struct Account {
    client: u64,
    tree: u64,
    reserved: bool,
}

impl Ledger {
    fn replace(map: &mut HashMap<u64, Usage>, id: u64, usage: Usage) {
        if usage == Usage::default() {
            map.remove(&id);
        } else {
            map.insert(id, usage);
        }
    }

    // Recompute both contributions from remaining usage. Returning a small
    // body before a larger one need not change the parent's contribution.
    fn update(&mut self, account: Account, limit: Usage, change: impl FnOnce(Usage) -> Usage) {
        if account.reserved {
            self.document = change(self.document);
            return;
        }
        let old = self
            .clients
            .get(&account.client)
            .copied()
            .unwrap_or_default();
        let new = change(old);
        let tree = self.trees.get(&account.tree).copied().unwrap_or_default();
        let next = tree
            .subtract(old.capped(limit, 1))
            .add(new.capped(limit, 1));
        self.total = self
            .total
            .subtract(tree.capped(limit, 3))
            .add(next.capped(limit, 3));
        Self::replace(&mut self.clients, account.client, new);
        Self::replace(&mut self.trees, account.tree, next);
    }
}

impl Budget {
    #[cfg(test)]
    pub(crate) fn small() -> Self {
        Self::new(1, 1024)
    }

    fn new(requests: usize, bytes: u64) -> Self {
        Self {
            limit: Usage {
                requests,
                bytes,
                metadata: CLIENT_REQUEST_METADATA_BYTES,
            },
            ledger: Mutex::default(),
        }
    }

    #[cfg(test)]
    pub(crate) fn admit(&self, id: u64, bytes: u64) -> Option<(Count<'_>, Body<'_>)> {
        self.reserve(
            id,
            id,
            Usage {
                requests: 1,
                bytes,
                metadata: 0,
            },
            false,
            false,
        )
    }

    pub(crate) fn admit_request(
        &self,
        id: u64,
        tree: u64,
        request: &Request,
        waiting_full: bool,
        document: bool,
    ) -> Option<(Count<'_>, Body<'_>)> {
        if waiting_full && !document {
            return None;
        }
        self.reserve(id, tree, Usage::request(request)?, waiting_full, document)
    }

    fn reserve(
        &self,
        id: u64,
        tree: u64,
        usage: Usage,
        waiting_full: bool,
        document: bool,
    ) -> Option<(Count<'_>, Body<'_>)> {
        let mut ledger = self
            .ledger
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let client = ledger.clients.get(&id).copied().unwrap_or_default();
        let group = ledger.trees.get(&tree).copied().unwrap_or_default();
        let reserved = waiting_full
            || !client.accepts(self.limit, 1, usage.metadata)
            || !group.accepts(self.limit, 3, usage.metadata)
            || !ledger.total.accepts(self.limit, 4, usage.metadata);
        if reserved
            && (!document
                || ledger.document != Usage::default()
                || usage.bytes.checked_add(usage.metadata)? > DOCUMENT_BYTES)
        {
            return None;
        }
        client.bytes.checked_add(usage.bytes)?;
        let account = Account {
            client: id,
            tree,
            reserved,
        };
        ledger.update(account, self.limit, |prior| prior.add(usage));
        drop(ledger);
        Some((
            Count {
                budget: self,
                account,
            },
            Body {
                budget: self,
                account,
                usage: Usage {
                    requests: 0,
                    ..usage
                },
            },
        ))
    }

    fn release(&self, account: Account, usage: Usage) {
        self.ledger
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .update(account, self.limit, |prior| prior.subtract(usage));
    }
}

pub(crate) struct Count<'a> {
    budget: &'a Budget,
    account: Account,
}

impl Count<'_> {
    pub(crate) fn client(&self) -> u64 {
        self.account.client
    }

    pub(crate) fn reserved(&self) -> bool {
        self.account.reserved
    }
}

impl Drop for Count<'_> {
    fn drop(&mut self) {
        self.budget.release(
            self.account,
            Usage {
                requests: 1,
                ..Usage::default()
            },
        );
    }
}

pub(crate) struct Body<'a> {
    budget: &'a Budget,
    account: Account,
    usage: Usage,
}

impl Drop for Body<'_> {
    fn drop(&mut self) {
        if self.usage != Usage::default() {
            self.budget.release(self.account, self.usage);
        }
    }
}

#[cfg(any(test, feature = "test-hooks"))]
impl Budget {
    pub(crate) fn fill_metadata(&self, client: u64, tree: u64) -> (Count<'_>, Body<'_>) {
        self.reserve(
            client,
            tree,
            Usage {
                requests: 1,
                metadata: self.limit.metadata,
                bytes: 0,
            },
            false,
            false,
        )
        .expect("empty account")
    }
}

#[cfg(any(test, feature = "test-hooks"))]
impl Budget {
    pub(crate) fn client_usage(&self, id: u64) -> (usize, u64, u64) {
        let ledger = self.ledger.lock().unwrap();
        let usage = ledger.clients.get(&id).copied().unwrap_or_default();
        (usage.requests, usage.bytes, usage.metadata)
    }

    #[cfg(test)]
    pub(crate) fn usage(&self) -> (usize, u64) {
        let ledger = self.ledger.lock().unwrap();
        (ledger.total.requests, ledger.total.bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sibling_count_leaves_another_tree_admissible() {
        let budget = Budget::new(1, 128);
        let get = Request::default();
        let held: Vec<_> = (1..=3)
            .map(|id| budget.admit_request(id, 10, &get, false, false).unwrap())
            .collect();
        assert_eq!(budget.usage(), (3, 0));
        assert!(budget.admit_request(4, 10, &get, false, false).is_none());
        assert!(budget.admit_request(5, 11, &get, false, false).is_some());
        drop(held);
        assert_eq!(budget.usage(), (0, 0));
        assert!(budget.ledger.lock().unwrap().trees.is_empty());
    }

    #[test]
    fn sibling_bodies_contribute_only_up_to_the_tree_limit() {
        let budget = Budget::new(4, 128);
        let hold = |id, bytes| {
            let request = Request {
                body: bytes::Bytes::from(vec![0; bytes]),
                ..Request::default()
            };
            budget
                .admit_request(id, 10, &request, false, false)
                .unwrap()
        };
        let before = [hold(1, 128), hold(2, 128), hold(3, 127)];
        assert_eq!(budget.usage(), (3, 383));
        let last = hold(4, 513);
        assert_eq!(budget.usage(), (4, 384));
        let get = Request::default();
        assert!(budget.admit_request(5, 10, &get, false, false).is_none());
        assert!(budget.admit_request(6, 11, &get, false, false).is_some());
        drop(last);
        assert_eq!(budget.usage(), (3, 383));
        assert!(budget.admit_request(5, 10, &get, false, false).is_some());
        drop(before);
        assert_eq!(budget.usage(), (0, 0));
        assert!(budget.ledger.lock().unwrap().trees.is_empty());
    }

    #[test]
    fn empty_body_metadata_is_released_in_either_order() {
        let mut budget = Budget::new(2, 128);
        let mut request = Request::default();
        request.headers.push(("x".into(), String::new()));
        request.origin = Some(SecurityOrigin::Tuple {
            scheme: "https".into(),
            host: "example.org".into(),
            port: 443,
        });
        budget.limit.metadata = (request.url.as_str().len()
            + request.method.len()
            + "httpsexample.orgx".len()
            + size_of::<(String, String)>()) as u64;
        for count_first in [true, false] {
            let (count, body) = budget.admit_request(1, 10, &request, false, false).unwrap();
            assert!(budget
                .admit_request(1, 10, &request, false, false)
                .is_none());
            if count_first {
                drop(count);
                assert_eq!(
                    budget.ledger.lock().unwrap().total.metadata,
                    budget.limit.metadata
                );
                drop(body);
            } else {
                drop(body);
                assert_eq!(budget.ledger.lock().unwrap().total.metadata, 0);
                assert_eq!(budget.usage(), (1, 0));
                drop(count);
            }
            let ledger = budget.ledger.lock().unwrap();
            assert!(ledger.clients.is_empty() && ledger.trees.is_empty());
        }
        request.headers[0].1.push('x');
        assert!(budget
            .admit_request(1, 10, &request, false, false)
            .is_none());
    }

    #[test]
    fn metadata_is_checked_on_the_sum_before_publication() {
        let mut budget = Budget::new(4, 128);
        let get = Request::default();
        budget.limit.metadata = Usage::request(&get).unwrap().metadata;
        let held: Vec<_> = (1..=3)
            .map(|id| budget.admit_request(id, 10, &get, false, false).unwrap())
            .collect();
        assert!(budget.admit_request(4, 10, &get, false, false).is_none());
        let other = budget.admit_request(4, 11, &get, false, false).unwrap();
        assert!(budget.admit_request(5, 12, &get, false, false).is_none());
        assert_eq!(budget.usage(), (4, 0));
        drop(held);
        let ledger = budget.ledger.lock().unwrap();
        assert!(!ledger.trees.contains_key(&10));
        assert_eq!(ledger.trees[&11].metadata, budget.limit.metadata);
        drop(ledger);
        drop(other);
        assert!(budget.ledger.lock().unwrap().trees.is_empty());
    }

    #[test]
    fn late_count_release_only_removes_the_old_tree() {
        let budget = Budget::new(1, 128);
        let get = Request::default();
        let (count, body) = budget.admit_request(1, 10, &get, false, false).unwrap();
        drop(body);
        let current = budget.admit_request(2, 11, &get, false, false).unwrap();
        drop(count);
        let ledger = budget.ledger.lock().unwrap();
        assert!(!ledger.trees.contains_key(&10));
        assert_eq!(ledger.trees[&11].requests, 1);
        drop(ledger);
        drop(current);
        assert!(budget.ledger.lock().unwrap().clients.is_empty());
    }

    #[test]
    fn navigation_reserve_is_separate_and_bounded() {
        let budget = Budget::new(1, 128);
        let get = Request::default();
        let hold = budget.admit_request(1, 10, &get, true, true).unwrap();
        assert!(hold.0.reserved());
        assert!(budget.admit_request(2, 11, &get, true, true).is_none());
        let normal = budget.admit_request(1, 10, &get, false, false).unwrap();
        assert!(!normal.0.reserved());
        assert!(budget.admit_request(1, 10, &get, false, true).is_none());
        drop(hold);
        assert!(budget.admit_request(1, 10, &get, false, true).is_some());
        let huge = Request {
            body: bytes::Bytes::from(vec![0; 1024 * 1024]),
            ..get
        };
        assert!(budget.admit_request(1, 10, &huge, true, true).is_none());
    }

    #[test]
    fn contributions_follow_remaining_bytes_in_either_order() {
        for reverse in [true, false] {
            let budget = Budget::new(3, 128);
            let a = budget.admit(1, 80).unwrap();
            let b = budget.admit(1, 100).unwrap();
            assert!(budget.admit(1, 0).is_none());
            let (first, last, left) = if reverse { (b, a, 80) } else { (a, b, 100) };
            assert_eq!(budget.ledger.lock().unwrap().total.bytes, 128);
            drop(first);
            assert_eq!(budget.ledger.lock().unwrap().total.bytes, left);
            drop(last);
            assert!(budget.ledger.lock().unwrap().clients.is_empty());
        }
    }

    #[test]
    fn body_pressure_alone_blocks_new_clients_until_bytes_return() {
        let budget = Budget::new(3, 128);
        let mut held = Vec::new();
        for id in 1..=4 {
            held.push(budget.admit(id, 513).unwrap());
            assert!(budget.admit(id, 0).is_none());
            if id < 4 {
                assert!(budget.admit(5, 0).is_some());
                assert!(budget.admit(5, 1).is_some());
            }
        }
        assert_eq!(budget.usage(), (4, 512));
        assert!(budget.admit(5, 0).is_none());
        let (count, body) = held.pop().unwrap();
        drop(body);
        assert_eq!(budget.usage(), (4, 384));
        assert!(budget.admit(5, 1).is_some());
        drop(count);
        drop(held);
        assert_eq!(budget.usage(), (0, 0));
    }

    #[test]
    fn four_clients_share_the_budget_and_children_retain_only_counts() {
        let budget = Budget::new(1, 128);
        let mut held: Vec<_> = (0..4).map(|id| budget.admit(id, 513).unwrap()).collect();
        assert!(budget.admit(5, 0).is_none());
        let (count, body) = held.pop().unwrap();
        drop(body);
        assert_eq!(budget.ledger.lock().unwrap().total.bytes, 384);
        assert!(budget.admit(5, 0).is_none());
        drop(count);
        assert!(budget.admit(5, 0).is_some());
        drop(held);
        assert!(budget.ledger.lock().unwrap().clients.is_empty());
    }
}
