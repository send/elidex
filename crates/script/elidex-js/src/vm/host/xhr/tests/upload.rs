use super::{check, HostData, Vm};

fn window() -> Vm {
    let mut vm = Vm::new();
    vm.install_host_data(HostData::new());
    vm.inner.navigation.current_url = "http://example.com/".parse().unwrap();
    vm
}

#[test]
fn xhr_upload_identity_and_brand() {
    let mut vm = window();
    check(
        &mut vm,
        "var x=new XMLHttpRequest(); typeof x.upload === 'object' && x.upload !== null",
    );
    vm.eval("var u=x.upload, hits=0; u.onprogress=()=>hits++; x.open('POST','/');")
        .unwrap();
    vm.inner.collect_garbage();
    check(
        &mut vm,
        r#"
        u.dispatchEvent(new Event('progress'));
        x.open('GET','/');
        hits===1 && u===x.upload && u!==new XMLHttpRequest().upload &&
        u instanceof XMLHttpRequestUpload && u instanceof XMLHttpRequestEventTarget &&
        Object.prototype.toString.call(u)==='[object XMLHttpRequestUpload]' &&
        Object.getPrototypeOf(XMLHttpRequestUpload)===XMLHttpRequestEventTarget
    "#,
    );
    for expression in [
        "new XMLHttpRequestUpload()",
        "XMLHttpRequestUpload()",
        "XMLHttpRequest.prototype.abort.call(u)",
        "Object.getOwnPropertyDescriptor(XMLHttpRequest.prototype,'onreadystatechange').get.call(u)",
        "Object.getOwnPropertyDescriptor(XMLHttpRequest.prototype,'upload').get.call(u)",
        "Object.getOwnPropertyDescriptor(XMLHttpRequestEventTarget.prototype,'onload').get.call(Object.create(u))",
    ] {
        check(&mut vm,&format!("try {{ {expression}; false }} catch(e) {{ e instanceof TypeError }}"));
    }
    vm.eval("u=null; XMLHttpRequestUpload=null;").unwrap();
    vm.inner.collect_garbage();
    check(&mut vm,"x.upload.dispatchEvent(new Event('progress')); hits===2 && new XMLHttpRequest().upload instanceof EventTarget");
}

#[test]
fn xhr_upload_preflight_for_simple_post() {
    use elidex_net::{broker::spawn_network_process, NetClient, NetClientConfig, TransportConfig};
    use std::io::{BufRead, BufReader, Write};
    use std::time::{Duration, Instant};
    let broker = spawn_network_process(NetClient::with_config(NetClientConfig {
        transport: TransportConfig {
            allow_private_ips: true,
            ..Default::default()
        },
        ..Default::default()
    }));
    for (registration, expected, allow) in [
        (
            "x.upload.addEventListener('other',()=>{});",
            "OPTIONS",
            true,
        ),
        ("x.upload.onload=()=>{};", "OPTIONS", false),
        (
            "x.upload.onload=()=>{}; x.upload.onload=null;",
            "POST",
            true,
        ),
        ("x.onloadstart=()=>{x.upload.onload=()=>{}};", "POST", true),
    ] {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let mut vm = window();
        vm.install_network_handle(std::rc::Rc::new(broker.create_renderer_handle()));
        vm.eval(&format!("var x=new XMLHttpRequest(), events=[]; x.open('POST','{url}'); {registration} x.send('abc');")).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut methods = Vec::new();
        while !vm.inner.pending_fetches.is_empty() {
            assert!(Instant::now() < deadline);
            vm.inner.tick_network();
            match listener.accept() {
                Ok((mut peer, _)) => {
                    peer.set_nonblocking(false).unwrap();
                    peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                    let mut lines = BufReader::new(&peer).lines();
                    let line = lines.next().unwrap().unwrap();
                    let method = line.split_whitespace().next().unwrap();
                    if methods.is_empty() {
                        assert_eq!(method, expected);
                    }
                    methods.push(method.to_owned());
                    for line in lines {
                        if line.unwrap().is_empty() {
                            break;
                        }
                    }
                    let cors = if allow {
                        "Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: POST\r\n"
                    } else {
                        ""
                    };
                    write!(
                        peer,
                        "HTTP/1.1 204 No Content\r\n{cors}Connection: close\r\n\r\n"
                    )
                    .unwrap();
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::yield_now(),
                Err(e) => panic!("{e}"),
            }
        }
        if !allow {
            assert_eq!(methods, ["OPTIONS"]);
            check(&mut vm, "x.status===0");
        } else {
            if expected == "OPTIONS" {
                assert_eq!(methods, ["OPTIONS", "POST"]);
            } else {
                assert_eq!(methods, ["POST"]);
            }
            check(&mut vm, "x.status===204");
        }
    }
    broker.shutdown();
}
