//! Exercise the actual broker, including the service worker script fetch.
use super::*;
use elidex_net::coding_fixture::{gzip, serve_gzip};
use elidex_net::{broker::spawn_network_process, NetClient, NetClientConfig, TransportConfig};
use std::rc::Rc;

fn client() -> NetClient {
    NetClient::with_config(NetClientConfig {
        transport: TransportConfig {
            allow_private_ips: true,
            ..Default::default()
        },
        ..Default::default()
    })
}

const SCRIPT: &[u8] = b"self.onfetch=e=>e.respondWith(fetch(e.request.url).catch(err=>{
    self.skipWaiting(); throw err;
}));";
const JSON: &[u8] = br#"{"n":7}"#;

fn serve(paths: &[&'static str]) -> (url::Url, elidex_net::coding_fixture::Peer) {
    serve_gzip(
        paths
            .iter()
            .map(|&path| {
                let (mime, data) = match path {
                    "sw.js" => ("text/javascript", SCRIPT),
                    "empty" => ("text/plain", &[][..]),
                    _ => ("application/json", JSON),
                };
                let mut body = gzip(data);
                if path == "broken" {
                    let crc = body.len() - 8;
                    body[crc] ^= 1;
                }
                (path, mime, body)
            })
            .collect(),
    )
}

#[test]
fn service_worker_script_and_inner_fetch_decode_before_delivery() {
    let (base, peer) = serve(&["sw.js", "data", "broken"]);
    let broker = spawn_network_process(client());
    let network = broker.create_renderer_handle();
    let (sw, content) = channel_pair::<SwToContent, ContentToSw>();
    let closing = ClosingFlag::default();
    let stop = closing.clone();
    let scope = base.clone();
    let join = std::thread::spawn(move || {
        crate::vm::sw_thread::sw_thread_main(
            scope.join("sw.js").unwrap(),
            scope,
            sw,
            stop,
            network,
            shared_conn(),
            Vec::new(),
        );
    });
    let h = Harness {
        content,
        closing,
        join: Some(join),
    };
    h.send(fetch_event(base.join("data").unwrap().as_str(), "c1"));
    match h.recv() {
        SwToContent::FetchResponse { response, .. } => {
            assert_eq!(body_string(&response), r#"{"n":7}"#);
        }
        other => panic!("unexpected reply: {other:?}"),
    }
    h.send(fetch_event(base.join("broken").unwrap().as_str(), "c1"));
    // Only the rejection handler emits this message. Passthrough alone
    // would also be consistent with an idle timeout.
    assert!(matches!(h.recv(), SwToContent::SkipWaiting));
    assert!(matches!(h.recv(), SwToContent::FetchPassthrough { .. }));
    h.shutdown();
    broker.shutdown();
    peer.join().unwrap();
}

fn evaluate(vm: &mut Vm, script: &str) {
    vm.eval(script).unwrap();
    while !vm.inner.pending_fetches.is_empty() {
        vm.tick_network();
        std::thread::yield_now();
    }
    vm.inner.settle_tasks_and_reactions();
    vm.inner.drain_microtasks();
    assert_eq!(vm.eval("globalThis.done").unwrap(), JsValue::Boolean(true));
}

#[test]
fn fetch_guards_author_headers_and_reads_decoded_clones() {
    let (base, peer) = serve(&["data", "broken", "cors", "opaque"]);
    let broker = spawn_network_process(client());
    let mut vm = Vm::new();
    vm.inner.navigation.current_url = base.clone();
    vm.install_network_handle(Rc::new(broker.create_renderer_handle()));
    vm.eval(&format!(
        "globalThis.base='{base}'; globalThis.size='{}';",
        gzip(JSON).len()
    ))
    .unwrap();
    evaluate(
        &mut vm,
        r#"
        globalThis.done = false;
        const key = 'AcCePt-EnCoDiNg';
        const headers = new Headers([[key, 'br']]);
        const req = new Request(base+'data', {headers});
        if (headers.get(key) !== 'br' || req.headers.has(key)) throw Error('request init');
        req.headers.set(key, 'br');
        if (req.headers.has(key)) throw Error('request mutation');
        fetch(req, {headers}).then(r => {
            if (r.headers.get('content-length') !== size || r.headers.get('content-encoding') !== 'gzip') throw Error('headers');
            return Promise.all([r.clone().text(),r.clone().json(),r.arrayBuffer()]);
        }).then(a => { done = a[0] === '{"n":7}' && a[1].n === 7 && a[2].byteLength === 7; });
    "#,
    );
    evaluate(
        &mut vm,
        "done=false;fetch(base+'broken').catch(()=>{done=true;});",
    );
    vm.inner.navigation.current_url = url::Url::parse("http://example.com/").unwrap();
    evaluate(
        &mut vm,
        r"
        done=false; fetch(base+'cors').then(r=>{
            if (r.type !== 'cors' || r.headers.has('content-encoding') || r.headers.get('content-length') !== size) throw Error('cors');
            return r.json();
        }).then(v=>{done=v.n===7;});
    ",
    );
    evaluate(
        &mut vm,
        r"
        done=false; fetch(base+'opaque',{mode:'no-cors'}).then(r=>{
            done=r.type==='opaque' && r.body===null && !r.headers.has('content-encoding') && !r.headers.has('content-length');
        });
    ",
    );
    drop(vm);
    broker.shutdown();
    peer.join().unwrap();
}

#[test]
fn cache_restores_decoded_bytes_and_synthetic_responses_stay_raw() {
    let (base, peer) = serve(&["data", "empty"]);
    let broker = spawn_network_process(client());
    let mut vm = Vm::new();
    vm.install_host_data(HostData::new());
    vm.inner
        .host_data
        .as_deref_mut()
        .unwrap()
        .install_cache_storage(Arc::new(CacheBackend::new(shared_conn())));
    vm.inner.navigation.current_url = base.clone();
    vm.install_network_handle(Rc::new(broker.create_renderer_handle()));
    vm.eval(&format!(
        "globalThis.base='{base}'; globalThis.raw=new Uint8Array({:?});",
        gzip(JSON)
    ))
    .unwrap();
    evaluate(
        &mut vm,
        r#"
        globalThis.done=false;
        fetch(base+'data').then(r=>caches.open('test').then(c=>
            c.put(new Request(base+'data'),r).then(()=>c.match(base+'data'))
        )).then(r=>{
            if (r.headers.get('content-encoding') !== 'gzip') throw Error('encoding');
            return r.text();
        }).then(t=>{done=t==='{"n":7}';});
    "#,
    );
    // Cache Storage currently restores an empty byte vector as a null body.
    evaluate(
        &mut vm,
        r"
        done=false; fetch(base+'empty').then(r=>{
            if(r.body===null) throw Error('missing network body');
            return caches.open('test').then(c=>c.put(new Request(base+'empty'),r).then(()=>c.match(base+'empty')));
        }).then(r=>{done=r.body===null;});
    ",
    );
    evaluate(
        &mut vm,
        r"
        done=false; new Response(raw,{headers:{'Content-Encoding':'gzip'}}).arrayBuffer().then(b=>{
            const bytes=new Uint8Array(b);
            done=bytes.length===raw.length && bytes.every((v,i)=>v===raw[i]);
        });
    ",
    );
    drop(vm);
    broker.shutdown();
    peer.join().unwrap();
}
