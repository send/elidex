//! XHR §3.5.6. Each route refers weakly to a single registration and send.
use super::super::{
    event_target_dispatch_vm::{dispatch_vm_simple_event, fire_vm_progress_event},
    fetch::{self, FetchDestination, FilteredResponse},
    pending_tasks::PendingTask,
};
use super::{
    Action, Event, Failure, JsValue, NativeContext, ObjectId, Progress, Step, Timer, Transfer,
    VmError, VmInner,
};
use crate::vm::natives_timer::{TimerEntry, TimerOperation};
use std::time::Duration;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Route {
    pub(super) target: ObjectId,
    serial: u64,
    pub(super) send: u64,
    pub(super) head: bool,
}

#[derive(Debug, Clone)]
pub(crate) enum Task {
    Done(Route),
    Chunk(Route, bytes::Bytes),
    Close(Route),
    BodyError(Route),
    StandaloneFailure(Route),
}

impl VmInner {
    // XHR §3.5.6 steps 11.7–8. An update may contain both the final
    // increment and the end of transmission. Each can dispatch script.
    pub(in crate::vm::host) fn receive_upload(
        &mut self,
        route: Route,
        key: elidex_net::broker::FetchId,
        progress: elidex_net::broker::UploadProgress,
    ) {
        use elidex_api_xhr::{UploadInput, UploadNext};
        let Some(handle) = self.realtime_handle().cloned() else {
            return;
        };
        let same_route = |vm: &Self| {
            vm.realtime_handle()
                .is_some_and(|h| std::rc::Rc::ptr_eq(h, &handle))
                && vm.owns_xhr(route)
                && vm.xhr.rows[&route.target].routes[&route.send].key == Some(key)
        };
        let retirement = handle.retirement();
        let can_progress = |vm: &Self| {
            same_route(vm)
                && !vm.worker_closing.is_set()
                && !vm.window_is_unbound()
                && !retirement.retired()
        };
        let mut input = UploadInput {
            sent: progress.sent as u64,
            complete: progress.complete,
            now: self.xhr.now(),
        };
        let id = route.target;
        if !can_progress(self) {
            return;
        }
        loop {
            let Some(step) = self.xhr.get(id).machine.begin_upload(route.send, input) else {
                return;
            };
            let _ = self.drive_xhr(id, step, None);
            if input.complete && can_progress(self) {
                let end = self.xhr.get(id).machine.end_upload(route.send);
                let _ = self.drive_xhr(id, end, None);
            }
            if !self.owns_xhr(route) {
                return;
            }
            // A nested visit can have removed the pending fetch already.
            // Drain its reply even if the final upload event was suppressed.
            let accept_progress = can_progress(self);
            match self
                .xhr
                .get(id)
                .machine
                .finish_upload_input(route.send, accept_progress)
            {
                UploadNext::Progress(next) => input = next,
                UploadNext::Response => {
                    let reply = self
                        .xhr
                        .get(id)
                        .routes
                        .get_mut(&route.send)
                        .expect("live transfer")
                        .reply
                        .take();
                    if same_route(self) {
                        if retirement.retired()
                            || self.worker_closing.is_set()
                            || self.window_is_unbound()
                        {
                            self.discard_xhr_route(route);
                        } else {
                            self.receive_xhr(route, reply.map(|r| *r));
                        }
                    }
                    return;
                }
                UploadNext::Idle => return,
            }
        }
    }

    fn owns_xhr(&self, route: Route) -> bool {
        self.xhr
            .rows
            .get(&route.target)
            .is_some_and(|row| row.serial == route.serial && row.routes.contains_key(&route.send))
    }
    fn cancel_xhr_timer(&mut self, id: ObjectId, send: Option<u64>) {
        let registry = &mut self.xhr;
        let row = registry.rows.get_mut(&id).expect("live XHR");
        if let Some(send) = send {
            let Some(order) = row.routes.get_mut(&send).and_then(|t| t.order.take()) else {
                return;
            };
            registry.cancelled.insert(order);
        } else {
            registry
                .cancelled
                .extend(row.routes.values_mut().filter_map(|t| t.order.take()));
        }
        // Charge compaction to the cancelled entries. No heap walk per completion.
        if !registry.cancelled.is_empty()
            && registry.cancelled.len() >= self.timer_queue.len().div_ceil(2)
        {
            self.timer_queue
                .retain(|entry| !registry.cancelled.contains(&entry.order));
            registry.cancelled.clear();
        }
    }
    fn schedule_xhr(&mut self, route: Route, timer: Timer) {
        let deadline = self.xhr.epoch.expect("start clock") + Duration::from_millis(timer.deadline);
        let order = self.timer_order();
        self.xhr
            .get(route.target)
            .routes
            .get_mut(&route.send)
            .expect("scheduled flight")
            .order = Some(order);
        // Public IDs are positive. Internal deadlines use only the sequence key.
        self.timer_queue.push(TimerEntry {
            id: 0,
            order,
            deadline,
            operation: TimerOperation::Xhr(route, timer),
        });
    }
    pub(in crate::vm) fn fire_xhr_timer(&mut self, route: Route, timer: Timer) {
        if self.owns_xhr(route) {
            let row = self.xhr.get(route.target);
            if !row.machine.timers().any(|current| current == timer) {
                return;
            }
            row.routes.get_mut(&route.send).expect("timer owner").order = None;
            let step = row.machine.fire_timer(timer);
            let _ = self.drive_xhr(route.target, step, None);
        }
    }
    fn stop_xhr(&mut self, id: ObjectId, send: u64) {
        self.cancel_xhr_timer(id, Some(send));
        if let Some(Transfer { key: Some(key), .. }) = self.xhr.get(id).routes.remove(&send) {
            if self.pending_fetches.remove(&key).is_some() {
                self.pending_fetch_cors.remove(&key);
                if let Some(client) = self.realtime_handle() {
                    let _ = client.cancel_fetch(key);
                }
            }
        }
    }
    pub(in crate::vm) fn retire_xhr(&mut self, id: ObjectId) {
        let machine = std::mem::take(&mut self.xhr.get(id).machine);
        for send in machine.retire() {
            self.stop_xhr(id, send);
        }
        self.xhr.rows.remove(&id);
    }
    // Handle installation may be unbound. Invalidate queued reader work now
    // and deliver XHR §3.5.6 request error steps in a normal VM task. Keep
    // the route until then so open(), abort() or teardown can supersede it.
    pub(in crate::vm::host) fn retire_xhr_transfers(&mut self, notify: bool) {
        let mut scheduled = !self.xhr.cancelled.is_empty();
        let mut failures = Vec::new();
        for (&target, row) in &mut self.xhr.rows {
            let active = row.machine.active_controller();
            row.routes.retain(|&send, transfer| {
                scheduled |= transfer.order.take().is_some();
                if notify && active == Some(send) {
                    if transfer.key.take().is_some() {
                        row.machine.fetch_done(send);
                        failures.push(Route {
                            target,
                            serial: row.serial,
                            send,
                            head: false,
                        });
                    }
                    return true;
                }
                row.machine.release(send);
                false
            });
        }
        for route in failures {
            self.queue_task(PendingTask::Xhr(Task::StandaloneFailure(route)));
        }
        if scheduled {
            self.timer_queue
                .retain(|entry| !matches!(entry.operation, TimerOperation::Xhr(..)));
            self.xhr.cancelled.clear();
        }
    }
    pub(in crate::vm::host) fn discard_xhr_route(&mut self, route: Route) {
        if self.owns_xhr(route) {
            self.cancel_xhr_timer(route.target, Some(route.send));
            let row = self.xhr.get(route.target);
            row.machine.release(route.send);
            row.routes.remove(&route.send);
        }
    }
    fn start_xhr(
        &mut self,
        id: ObjectId,
        send: u64,
        request: elidex_api_xhr::Request,
    ) -> Result<(), VmError> {
        use elidex_net::{CredentialsMode, RedirectMode, RequestMode};
        let route = Route {
            target: id,
            serial: self.xhr.rows[&id].serial,
            send,
            head: request.method == "HEAD",
        };
        // Fetch §4.7, transmit step 1: even a null body has an end notification.
        let observe_upload = true;
        let net = elidex_net::Request {
            method: request.method,
            url: request.url,
            // #11-fetch-header-values-not-kept-as-bytes: the transport takes strings.
            headers: request
                .headers
                .into_iter()
                .map(|(name, value)| (name, value.into_iter().map(char::from).collect()))
                .collect(),
            body: request.body.unwrap_or_default().into(),
            origin: None,
            mode: RequestMode::Cors,
            redirect: RedirectMode::Follow,
            use_cors_preflight: request.use_cors_preflight,
            cache: elidex_net::RequestCache::Default,
            credentials: if request.with_credentials {
                CredentialsMode::Include
            } else {
                CredentialsMode::SameOrigin
            },
        };
        let (req, meta) = fetch::prepare_delivery(&NativeContext::new_call(self), net)?;
        let key = fetch::submit(
            self,
            req,
            meta,
            FetchDestination::Xhr(route),
            observe_upload,
        );
        let now = self.xhr.now();
        let timer = self.xhr.get(id).machine.submitted(send, now);
        self.xhr.get(id).routes.insert(
            send,
            Transfer {
                reply: None,
                key: Some(key),
                order: None,
                reading: false,
                done: false,
            },
        );
        if let Some(timer) = timer {
            self.schedule_xhr(route, timer);
        }
        Ok(())
    }

    // XHR §3.5.6 step 11.9. Run in the Fetch reply task. Queue independent
    // fetch completion even when a state change prevents starting the reader.
    pub(in crate::vm::host) fn receive_xhr(
        &mut self,
        route: Route,
        reply: Option<FilteredResponse>,
    ) {
        if !self.owns_xhr(route) {
            return;
        }
        let id = route.target;
        let row = self.xhr.get(id);
        if row.machine.defer_response(route.send) {
            // Do not schedule Done until the reply actually enters the machine.
            row.routes
                .get_mut(&route.send)
                .expect("live transfer")
                .reply = reply.map(Box::new);
            return;
        }
        let mut body = None;
        let response = reply.and_then(|r| {
            let url = url::Url::parse(r.url.as_deref()?).ok()?;
            let length = elidex_api_fetch::extract_length(&r.headers).ok().flatten();
            if !route.head {
                body = r.body;
            }
            Some(elidex_api_xhr::Response {
                url,
                length,
                status: r.status,
                reason: r.status_message.into_owned(),
                headers: r
                    .headers
                    .into_iter()
                    .map(|(k, v)| (k, v.into_bytes()))
                    .collect(),
            })
        });
        let machine = &mut self.xhr.get(id).machine;
        let step = if let Some(r) = response {
            machine.receive(route.send, r, body.is_none())
        } else {
            machine.fail(route.send, false)
        };
        #[cfg(test)]
        if self.xhr.done_first {
            self.queue_task(PendingTask::Xhr(Task::Done(route)));
            let _ = self.drive_xhr(id, step, Some((route, body)));
            return;
        }
        let _ = self.drive_xhr(id, step, Some((route, body)));
        self.queue_task(PendingTask::Xhr(Task::Done(route)));
    }
    pub(in crate::vm::host) fn run_xhr_task(&mut self, task: Task) {
        let (Task::Done(route)
        | Task::Chunk(route, _)
        | Task::Close(route)
        | Task::BodyError(route)
        | Task::StandaloneFailure(route)) = task;
        if !self.owns_xhr(route) {
            return;
        }
        let now = self.xhr.now();
        let row = self.xhr.get(route.target);
        let transfer = row.routes.get_mut(&route.send).expect("live transfer");
        if transfer.key.is_none() != matches!(task, Task::StandaloneFailure(_)) {
            return;
        }
        let m = &mut row.machine;
        if matches!(task, Task::Close(_) | Task::BodyError(_)) {
            transfer.reading = false;
        }
        let release = transfer.key.is_none() || (transfer.done && !transfer.reading);
        let step = match task {
            Task::Done(_) => {
                m.fetch_done(route.send);
                transfer.done = true;
                let release = !transfer.reading;
                self.cancel_xhr_timer(route.target, Some(route.send));
                if release {
                    self.discard_xhr_route(route);
                }
                return;
            }
            Task::Chunk(_, bytes) => m.chunk(route.send, bytes.to_vec(), now),
            Task::Close(_) => m.end_body(route.send),
            Task::BodyError(_) => m.body_error(route.send),
            Task::StandaloneFailure(_) => m.fail(route.send, false),
        };
        let _ = self.drive_xhr(route.target, step, None);
        if release {
            self.discard_xhr_route(route);
        }
    }

    /// Reentrant listeners can open or send before a continuation resumes.
    /// Retain the wrapper and release each registry borrow before dispatch.
    pub(in crate::vm::host) fn drive_xhr(
        &mut self,
        id: ObjectId,
        mut step: Step,
        mut reply: Option<(Route, Option<bytes::Bytes>)>,
    ) -> Result<(), VmError> {
        // Host input may change the bytes or response metadata without a state transition.
        let row = self.xhr.get(id);
        row.text = None;
        let serial = row.serial;
        let mut vm = self.push_temp_root(JsValue::Object(id));
        while let Some((action, next)) = step.take() {
            match action {
                Action::Dispatch(event, p) => fire(&mut vm, id, event, p)?,
                Action::DispatchUpload(event, p) => {
                    let upload = super::upload_id(&vm, id);
                    fire(&mut vm, upload, event, p)?;
                }
                Action::Start { id: send, request } => vm.start_xhr(id, send, request)?,
                Action::Stop(send) => vm.stop_xhr(id, send),
                Action::Terminate(send) => {
                    if let Some(&Transfer { key: Some(key), .. }) =
                        vm.xhr.rows[&id].routes.get(&send)
                    {
                        if let Some(client) = vm.realtime_handle() {
                            let _ = client.cancel_fetch(key);
                        }
                    }
                }
                Action::ReadBody(send) => {
                    if let Some((route, body)) = reply.take() {
                        debug_assert_eq!(route.send, send);
                        vm.xhr
                            .get(id)
                            .routes
                            .get_mut(&send)
                            .expect("live reader")
                            .reading = true;
                        #[cfg(test)]
                        let body = body.filter(|_| !vm.xhr.reader_failure);
                        if let Some(bytes) = body {
                            if !bytes.is_empty() {
                                vm.queue_task(PendingTask::Xhr(Task::Chunk(route, bytes)));
                            }
                            vm.queue_task(PendingTask::Xhr(Task::Close(route)));
                        } else {
                            vm.queue_task(PendingTask::Xhr(Task::BodyError(route)));
                        }
                    }
                }
                Action::Reschedule => {
                    vm.cancel_xhr_timer(id, None);
                    let row = &vm.xhr.rows[&id];
                    let timers: Vec<_> = row.machine.timers().collect();
                    for timer in timers {
                        vm.schedule_xhr(
                            Route {
                                target: id,
                                serial,
                                send: timer.id,
                                head: false,
                            },
                            timer,
                        );
                    }
                }
                Action::Capacity => vm.write_to_console("XMLHttpRequest capacity exceeded"),
            }
            // A listener can retire the wrapper before dispatch returns.
            let Some(row) = vm.xhr.rows.get_mut(&id).filter(|row| row.serial == serial) else {
                break;
            };
            step = row.machine.resume(next);
        }
        Ok(())
    }
}

#[allow(clippy::cast_precision_loss)] // Web IDL converts unsigned long long to Number.
fn fire(vm: &mut VmInner, id: ObjectId, event: Event, p: Progress) -> Result<(), VmError> {
    let name = match event {
        Event::ReadyStateChange => "readystatechange",
        Event::LoadStart => "loadstart",
        Event::Progress => "progress",
        Event::Load => "load",
        Event::LoadEnd => "loadend",
        Event::Failed(Failure::Network) => "error",
        Event::Failed(Failure::Timeout) => "timeout",
        Event::Failed(Failure::Abort) => "abort",
    };
    let sid = vm.strings.intern(name);
    let mut ctx = NativeContext::new_call(vm);
    if event == Event::ReadyStateChange {
        dispatch_vm_simple_event(&mut ctx, id, sid, false, false)?;
    } else {
        fire_vm_progress_event(
            &mut ctx,
            id,
            sid,
            p.length_computable(),
            p.loaded as f64,
            p.total as f64,
        )?;
    }
    Ok(())
}
