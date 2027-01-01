use super::*;
use crate::broker::{
    issuer::Scope,
    registry::ClientRegistry,
    requests::{Requests, Turn},
    NetworkProcessControl,
};
use crossbeam_channel::{unbounded, Receiver, Select};
use std::sync::Arc;

fn expire(attempt: &mut PendingSubscription) {
    let Some(Registration::Broker(issue)) = &mut attempt.state else {
        panic!("expected a pending broker reply");
    };
    attempt.deadline = Instant::now().checked_sub(Duration::from_secs(1)).unwrap();
    issue.registration.expire_at(attempt.deadline);
}

struct Broker {
    commands: Receiver<NetworkProcessControl>,
    requests: Requests,
}

fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(2)
}

impl Broker {
    fn parent() -> (Self, NetworkHandle) {
        let scope = Scope::new(ClientRegistry::default());
        let (tx, commands) = unbounded();
        let issue = scope
            .begin_issue(&Arc::new(tx), None, "parent", deadline())
            .unwrap();
        let mut broker = Self {
            commands,
            requests: Requests::new(),
        };
        broker.ack();
        (broker, issue.wait().unwrap())
    }

    fn ack(&mut self) -> u64 {
        let NetworkProcessControl::RegisterRenderer {
            client_id, ack_tx, ..
        } = self.commands.try_recv().unwrap()
        else {
            panic!("expected registration");
        };
        ack_tx.send(self.requests.register(client_id)).unwrap();
        client_id
    }

    fn withdrawn(&self, id: u64) -> usize {
        self.commands
            .try_iter()
            .filter(|message| {
                matches!(message,
            NetworkProcessControl::UnregisterRenderer {client_id} if *client_id == id)
            })
            .count()
    }

    fn next(&mut self) -> (u64, BrokerRequest) {
        let Some(Turn::Ready(inbox)) = self.requests.next() else {
            panic!("expected request")
        };
        inbox.receive()
    }
}

#[test]
fn selecting_or_waiting_installs_one_private_fifo_and_retires_once() {
    for select in [true, false] {
        let (mut broker, parent) = Broker::parent();
        let mut attempt = parent.begin_subscribe_fetches(deadline()).unwrap();
        assert!(attempt.try_finish().unwrap().is_none());
        let id = broker.ack();
        let sub = if select {
            let mut wait = Select::new();
            let index = attempt.register(&mut wait).unwrap();
            assert_eq!(wait.ready_deadline(attempt.deadline()).unwrap(), index);
            drop(wait);
            let sub = attempt.try_finish().unwrap().unwrap();
            assert!(attempt.register(&mut Select::new()).is_none());
            sub
        } else {
            attempt.wait().unwrap()
        };
        let (owner, BrokerRequest::Subscribe(events)) = broker.next() else {
            panic!("expected subscription")
        };
        assert_eq!(owner, id);
        let key = sub.submit(Request::default(), None).unwrap();
        assert!(
            matches!(broker.next(), (cid, BrokerRequest::Scheduled(k, ..)) if cid == id && k == key)
        );
        events
            .send(FetchEvent::Started(key, Instant::now()))
            .unwrap();
        events
            .send(FetchEvent::Response(
                key,
                Err(crate::broker::FetchFailure::Network("ended".into())),
            ))
            .unwrap();
        assert!(matches!(sub.try_recv(), Ok(FetchEvent::Started(k, _)) if k == key));
        assert!(matches!(sub.try_recv(), Ok(FetchEvent::Response(k, Err(_))) if k == key));
        drop(sub);
        assert_eq!(broker.withdrawn(id), 1);
    }
}

#[test]
fn unrelated_wakeups_do_not_renew_the_budget_or_publish_a_late_ack() {
    let (mut broker, parent) = Broker::parent();
    let mut attempt = parent.begin_subscribe_fetches(deadline()).unwrap();
    let end = attempt.deadline();
    let (tx, other) = unbounded();
    tx.send(()).unwrap();
    for _ in 0..8 {
        let mut wait = Select::new();
        attempt.register(&mut wait).unwrap();
        let index = wait.recv(&other);
        assert_eq!(wait.ready_deadline(end).unwrap(), index);
        drop(wait);
        assert!(attempt.try_finish().unwrap().is_none());
        assert_eq!(attempt.deadline(), end);
    }
    let id = broker.ack();
    let mut wait = Select::new();
    let index = attempt.register(&mut wait).unwrap();
    assert_eq!(wait.ready_deadline(deadline()).unwrap(), index);
    drop(wait);
    expire(&mut attempt);
    assert!(matches!(
        attempt.try_finish(),
        Err(RegistrationError::Timeout)
    ));
    assert_eq!(broker.withdrawn(id), 1);
    assert!(matches!(
        parent.begin_subscribe_fetches(attempt.deadline()),
        Err(RegistrationError::Timeout)
    ));
    assert!(broker.commands.is_empty());
}

#[test]
fn retiring_the_parent_on_either_side_of_the_reply_prevents_publication() {
    for before in [true, false] {
        let (mut broker, parent) = Broker::parent();
        let mut attempt = parent.begin_subscribe_fetches(deadline()).unwrap();
        let mut parent = Some(parent);
        if before {
            drop(parent.take());
        }
        let id = broker.ack();
        drop(parent);
        assert!(matches!(
            attempt.try_finish(),
            Err(RegistrationError::Disconnected)
        ));
        assert_eq!(broker.withdrawn(id), 1);
    }
}

#[test]
fn abandoning_a_buffered_reply_leaves_the_next_attempt_usable() {
    let (mut broker, parent) = Broker::parent();
    let end = deadline();
    let first = parent.begin_subscribe_fetches(end).unwrap();
    let id = broker.ack();
    drop(first);
    assert_eq!(broker.withdrawn(id), 1);
    let mut retry = parent.begin_subscribe_fetches(end).unwrap();
    assert_ne!(broker.ack(), id);
    assert!(retry.try_finish().unwrap().is_some());
}

#[test]
fn timeout_with_or_without_a_late_reply_withdraws_the_reserved_child() {
    for reply in [true, false] {
        let (mut broker, parent) = Broker::parent();
        let mut attempt = parent.begin_subscribe_fetches(deadline()).unwrap();
        let NetworkProcessControl::RegisterRenderer {
            client_id, ack_tx, ..
        } = broker.commands.try_recv().unwrap()
        else {
            panic!("expected registration")
        };
        expire(&mut attempt);
        if reply {
            ack_tx.send(broker.requests.register(client_id)).unwrap();
        }
        assert!(matches!(
            attempt.try_finish(),
            Err(RegistrationError::Timeout)
        ));
        assert_eq!(broker.withdrawn(client_id), 1);
        if !reply {
            assert!(ack_tx.send(broker.requests.register(client_id)).is_err());
        }
    }
}

#[test]
fn dropping_only_the_reply_sender_wakes_and_withdraws_once() {
    let (broker, parent) = Broker::parent();
    let mut attempt = parent.begin_subscribe_fetches(deadline()).unwrap();
    let NetworkProcessControl::RegisterRenderer {
        client_id, ack_tx, ..
    } = broker.commands.try_recv().unwrap()
    else {
        panic!("expected registration")
    };
    let mut wait = Select::new();
    let index = attempt.register(&mut wait).unwrap();
    drop(ack_tx);
    assert_eq!(wait.ready_deadline(attempt.deadline()).unwrap(), index);
    drop(wait);
    assert!(matches!(
        attempt.try_finish(),
        Err(RegistrationError::Disconnected)
    ));
    drop(attempt);
    assert_eq!(broker.withdrawn(client_id), 1);
}
