//! One unread position per observed fetch, shared across attempts.
use super::{outbox, FetchId, Notice, Output, Pending, Row, Value};
use crate::{upload::Observer, CancelHandle};
use std::sync::Arc;

/// Furthest consumed prefix of one request body, excluding replayed bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UploadProgress {
    /// Bytes consumed from the original body.
    pub sent: usize,
    /// The entire body has been consumed, including an explicit empty body.
    pub complete: bool,
}

/// Ordered updates for an asynchronous fetch.
#[derive(Debug)]
#[allow(clippy::large_enum_variant)] // Move the response straight to the visitor without allocating.
pub enum FetchUpdate {
    /// Latest position since the previous visit.
    Upload(UploadProgress),
    /// Final result, including cancellation.
    Response(Value),
}

#[derive(Debug, Default)]
pub(super) struct Progress {
    total: usize,
    sent: Option<usize>,
    unread: bool,
    token: Option<CancelHandle>,
}

impl Output {
    pub(in crate::broker) fn observe(&self, id: FetchId, token: &CancelHandle) -> Option<Observer> {
        let (rows, tx) = match self {
            Self::Renderer { rows, tx } => (rows, tx),
            #[cfg(test)]
            Self::Probe(_) => return None,
        };
        rows.upgrade()?
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .rows
            .fetch
            .get_mut(&id.0)?
            .upload
            .as_mut()?
            .token = Some(token.clone());
        let (rows, tx) = (rows.clone(), tx.clone());
        Some(Arc::new(move |left| {
            let batch = outbox::stage(&rows, &tx, |slots, queue| {
                let row = slots
                    .fetch
                    .get_mut(&id.0)
                    .filter(|r| r.result.is_none())
                    .ok_or(())?;
                let p = row.upload.as_mut().ok_or(())?;
                let sent = p.total.checked_sub(left).ok_or(())?;
                if p.token.as_ref().ok_or(())?.is_cancelled() || p.sent.is_some_and(|n| n >= sent) {
                    return Err(());
                }
                p.sent = Some(sent);
                if !p.unread {
                    p.unread = true;
                    queue.push_back(Notice::Upload(id));
                }
                Ok(())
            })
            .ok()??;
            Some(Box::new(move || {
                let _ = outbox::flush(Some(batch));
            }))
        }))
    }
}

impl Pending {
    pub(in crate::broker) fn reserve_upload(&self, id: FetchId, total: usize) {
        self.lock().rows.fetch.insert(
            id.0,
            Row {
                upload: Some(Box::new(Progress {
                    total,
                    ..Progress::default()
                })),
                result: None,
            },
        );
    }

    pub(super) fn take_upload(&self, id: FetchId) -> Option<UploadProgress> {
        self.lock().rows.fetch.get_mut(&id.0)?.take_upload()
    }
}

impl Row {
    pub(super) fn take_upload(&mut self) -> Option<UploadProgress> {
        let p = self.upload.as_mut()?;
        if !std::mem::take(&mut p.unread) || p.token.as_ref()?.is_cancelled() {
            return None;
        }
        let sent = p.sent?;
        Some(UploadProgress {
            sent,
            complete: sent == p.total,
        })
    }
}
