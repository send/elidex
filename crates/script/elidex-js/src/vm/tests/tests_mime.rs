#![cfg(feature = "engine")]

use super::super::{host_data::HostData, value::JsValue, Vm};

fn fr_vm() -> Vm {
    let mut vm = Vm::new();
    vm.install_host_data(HostData::new());
    vm
}

#[test]
fn file_reader_mime_record() {
    for (mime, expected) in [
        (r#"text/plain;charset="shift_jis"iso-2022-jp"#, "あ"),
        (r#"text/plain;x="a;charset=shift_jis;b""#, "��"),
        ("broken;charset=shift_jis", "��"),
        ("text/plain;charset=;CHARSET=shift_jis", "あ"),
    ] {
        let mut vm = fr_vm();
        vm.eval(&format!(
            "let r = new FileReader();
             r.onload = () => {{ globalThis.got = r.result; }};
             let buf = new Uint8Array([0x82, 0xA0]).buffer;
             r.readAsText(new Blob([buf], {{type: '{mime}'}}));"
        ))
        .unwrap();
        let JsValue::String(id) = vm.eval("got").unwrap() else {
            panic!("expected text")
        };
        assert_eq!(vm.get_string(id), expected, "{mime}");
    }
}

#[test]
fn mime_record_response_blob_text() {
    let mut vm = fr_vm();
    vm.eval(r#"
        const response = new Response(new Uint8Array([0x82, 0xa0]).buffer, {
            headers: [['Content-Type', 'a/b'], ['Content-Type', 'text/plain;charset=shift_jis'], ['Content-Type', 'Text/Plain']]
        });
        response.blob().then(blob => {
            globalThis.kind = blob.type;
            const reader = new FileReader();
            reader.onload = () => { globalThis.text = reader.result; };
            reader.readAsText(blob);
        });
    "#).unwrap();
    for (key, expected) in [("kind", "text/plain;charset=shift_jis"), ("text", "あ")] {
        let Some(JsValue::String(id)) = vm.get_global(key) else {
            panic!("{key}")
        };
        assert_eq!(vm.get_string(id), expected);
    }
}

#[test]
fn mime_record_request_blob_type() {
    let mut vm = fr_vm();
    vm.eval(
        r#"
        const req = new Request("https://example.com/", {
            method: "POST", body: "ok", headers: [["Content-Type", "bad"], ["Content-Type", "*/*"]]
        });
        req.blob().then(blob => { globalThis.kind = blob.type; });
    "#,
    )
    .unwrap();
    let Some(JsValue::String(id)) = vm.get_global("kind") else {
        panic!("type")
    };
    assert_eq!(vm.get_string(id), "");
}

#[test]
fn mime_record_replacement_encoding() {
    for (kind, label) in [
        ("text/plain;charset=replacement", "undefined"),
        ("text/plain", "'replacement'"),
    ] {
        let mut vm = fr_vm();
        vm.eval(&format!(
            "let r = new FileReader();
            r.onload = () => {{ globalThis.got = r.result; }};
            r.readAsText(new Blob(['A'], {{type: '{kind}'}}), {label});"
        ))
        .unwrap();
        let Some(JsValue::String(id)) = vm.get_global("got") else {
            panic!("text")
        };
        assert_eq!(vm.get_string(id), "�");
    }
}
