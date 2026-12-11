use super::*;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    thread,
};
fn j(raw: &str) -> Json {
    parse(raw).unwrap()
}
fn fixture() -> (TcpListener, u16) {
    let sock = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = sock.local_addr().unwrap().port();
    (sock, port)
}
fn http_in(listener: &TcpListener, expected: &str) -> (TcpStream, Json) {
    let (mut socket, _) = listener.accept().unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut reader = BufReader::new(&mut socket);
    let mut head = String::new();
    reader.read_line(&mut head).unwrap();
    assert_eq!(head, format!("{expected} HTTP/1.1\r\n"));
    let mut n = 0;
    let mut client = false;
    loop {
        let mut row = String::new();
        assert_ne!(reader.read_line(&mut row).unwrap(), 0);
        if row == "\r\n" {
            break;
        }
        if row.starts_with("X-Strata-Client: strata-sphere") {
            client = true
        }
        if let Some(len) = row.strip_prefix("Content-Length: ") {
            n = len.trim().parse().unwrap()
        }
    }
    assert!(client);
    let mut data = vec![0; n];
    reader.read_exact(&mut data).unwrap();
    (
        socket,
        if n == 0 {
            Null
        } else {
            j(std::str::from_utf8(&data).unwrap())
        },
    )
}
fn serve(listener: &TcpListener, route: &str, response: &str) -> Json {
    let (mut s, body) = http_in(listener, route);
    write!(
        s,
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}",
        response.len(),
        response
    )
    .unwrap();
    body
}
fn once(host: host::Host, key: [u8; 32]) -> (String, thread::JoinHandle<Result<()>>) {
    let (listener, port) = fixture();
    let code = format!("sphere1://127.0.0.1:{port}/{}", hex(&key));
    (
        code,
        thread::spawn(move || link::answer(listener.accept().unwrap().0, &key, |q| host.handle(q))),
    )
}
fn drive(
    state: Json,
    event: &str,
    inputs: Json,
    f: impl FnMut(&str, &Json) -> Result<Json>,
) -> Json {
    screen::drive(
        &obj(vec![
            ("state", state),
            ("action", j(event)),
            ("inputs", inputs),
        ]),
        f,
    )
}
#[test]
fn authenticated_encryption_interoperates_with_dotnet_gcm() {
    let blob =
        "000000000000000000000000cea7403d4d606b6e074ec5d3baf39d1861e610b9280d109dc9cbbacc64ec1fa4";
    let bytes: Vec<_> = (0..blob.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&blob[i..i + 2], 16).unwrap())
        .collect();
    assert_eq!(crypto::open(&bytes, &[0; 32]).unwrap(), vec![0; 16]);
    for n in [0, 7, 16, 83, 854] {
        let mut c = crypto::seal(&vec![42; n], &[3; 32]).unwrap();
        assert_eq!(crypto::open(&c, &[3; 32]).unwrap(), vec![42; n]);
        c[13] ^= 1;
        assert!(crypto::open(&c, &[3; 32]).is_err())
    }
}
#[test]
fn links_are_private() {
    for (ip, ok) in [
        ("192.168.2.5", true),
        ("10.0.0.1", true),
        ("100.64.0.1", true),
        ("100.127.255.254", true),
        ("100.128.0.1", false),
        ("0.0.0.0", false),
        ("8.8.8.8", false),
        ("host.example", false),
    ] {
        assert_eq!(
            link::decode(&format!("sphere1://{ip}:38472/{}", "01".repeat(32))).is_ok(),
            ok
        )
    }
}
#[test]
fn wrong_key_fails_before_dispatch() {
    let (code, h) = once(host::Host::new(1), [7; 32]);
    assert!(link::request(
        &code.replace(&"07".repeat(32), &"08".repeat(32)),
        &j(r#"{"op":"ping"}"#)
    )
    .is_err());
    assert!(h.join().unwrap().is_err())
}
#[test]
fn android_pairs_over_tcp_and_shows_strata_metrics() {
    let (api, port) = fixture();
    let (bridge, listen) = fixture();
    let code = format!("sphere1://127.0.0.1:{listen}/{}", hex(&[3; 32]));
    let api_thread = thread::spawn(move || {
        serve(
            &api,
            "GET /api/monitor",
            r#"{"phaseLabel":"Generating","outputTps":56.7,"telemetry":{"ttftMs":237},"hardware":{"gpuLoad":91},"apiKey":"private"}"#,
        )
    });
    let worker = thread::spawn(move || {
        let host = host::Host::new(port);
        for _ in 0..2 {
            link::answer(bridge.accept().unwrap().0, &[3; 32], |q| host.handle(q)).unwrap()
        }
    });
    let v = drive(
        Null,
        r#"{"op":"pair"}"#,
        obj(vec![("code", s(&code)), ("name", s("Laptop"))]),
        link::request,
    );
    let view = g(&v, "view");
    assert_eq!(t(view, "host"), "Laptop");
    assert_eq!(t(view, "page"), "monitor");
    let body = view.string();
    assert!(
        body.contains("56.7")
            && body.contains("237")
            && !body.contains("private")
            && !body.contains(&code)
    );
    assert!(yes(view, "clear"));
    worker.join().unwrap();
    api_thread.join().unwrap();
}
#[test]
fn operations_and_model_edit_preserve_parameters() {
    let (api, port) = fixture();
    let h = thread::spawn(move || {
        let p = serve(&api, "POST /api/native/operations", "{}");
        assert_eq!(
            p,
            j(r#"{"kind":"load","args":{"model":"q4","multiple":true}}"#)
        );
        let p = serve(&api, "PATCH /api/native/models/q4/settings", "{}");
        assert_eq!(p, j(r#"{"values":{"reasoning_budget_tokens":2048}}"#));
        serve(&api, "POST /api/native/instances/a-1/default", "{}");
        serve(&api, "POST /api/native/instances/a-1/unload", "{}");
    });
    let host = host::Host::new(port);
    for command in [
        r#"{"op":"load","model":"q4","multiple":true}"#,
        r#"{"op":"applyField","model":"q4","field":"reasoning_budget_tokens","value":2048}"#,
        r#"{"op":"default","id":"a-1"}"#,
        r#"{"op":"unload","id":"a-1"}"#,
    ] {
        host.handle(&j(command)).unwrap();
    }
    assert!(host.handle(&j(r#"{"op":"unload","id":"../a"}"#)).is_err());
    h.join().unwrap()
}
#[test]
fn mcp_view_and_changes_exclude_credentials() {
    let (api, port) = fixture();
    let h = thread::spawn(move || {
        serve(
            &api,
            "GET /api/agent/tools",
            r#"{"search":{"key":"secret"},"custom":[{"kind":"server","id":"a","name":"Blender","address":"http://secret","enabled":true}]}"#,
        );
        let p = serve(&api, "PUT /api/agent/tools", "{}");
        assert_eq!(p, j(r#"{"custom":{"a":false}}"#));
        let p = serve(&api, "POST /api/agent/tools/custom", "{}");
        assert_eq!(t(&p, "kind"), "server");
    });
    let host = host::Host::new(port);
    let v = host.handle(&j(r#"{"op":"tools"}"#)).unwrap().string();
    assert!(!v.contains("secret") && v.contains("Blender"));
    host.handle(&j(r#"{"op":"toggle","id":"a","enabled":false}"#))
        .unwrap();
    host.handle(&j(
        r#"{"op":"addMcp","name":"extra","address":"http://10.0.0.1/mcp"}"#,
    ))
    .unwrap();
    h.join().unwrap()
}

fn chunk(sock: &mut TcpStream, bytes: &[u8]) {
    write!(sock, "{:x}\r\n", bytes.len()).unwrap();
    sock.write_all(bytes).unwrap();
    sock.write_all(b"\r\n").unwrap()
}
#[test]
fn live_chat_split_utf8_steering_approvals_and_reconnection() {
    let (api, port) = fixture();
    let host = host::Host::new(port);
    let (tx, rx) = std::sync::mpsc::channel();
    let worker = thread::spawn(move || {
        let (mut wire, req) = http_in(&api, "POST /api/chat/stream");
        assert_eq!(t(&req, "nativeModelId"), "run-1");
        assert_eq!(t(&req, "workspaceId"), "ws_23");
        assert!(yes(&req, "agent"));
        write!(
            wire,
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n"
        )
        .unwrap();
        let frames=b"{\"type\":\"start\",\"requestId\":\"abc\"}\n{\"type\":\"delta\",\"text\":\"Hi \xf0\x9f\x8c\x90\"}\n{\"type\":\"agent-question\",\"callId\":\"q\",\"questions\":[{\"id\":\"a\",\"question\":\"Which?\"}]}\n";
        for bytes in frames.chunks(3) {
            chunk(&mut wire, bytes)
        }
        tx.send(()).unwrap();
        {
            let (mut sock, _) = http_in(&api, "GET /api/agent/pending?chatId=ss");
            let body = r#"{"pending":[{"callId":"p","tool":"write","reason":"change"}]}"#;
            write!(
                sock,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
        }
        for name in ["steer", "queue", "approval", "answer", "stop"] {
            let req = serve(&api, &format!("POST /api/chat/{name}"), "{}");
            assert_eq!(t(&req, "sessionId"), "ss");
            if name == "approval" {
                assert_eq!(t(&req, "toolId"), "p");
                assert_eq!(t(&req, "decision"), "approve")
            }
            if name == "answer" {
                assert_eq!(t(&list(&req, "answers")[0], "custom"), "blue")
            }
        }
        chunk(&mut wire,b"{\"type\":\"agent-question-end\",\"callId\":\"q\"}\n{\"type\":\"done\",\"cancelled\":true}\n");
        let _ = wire.write_all(b"0\r\n\r\n");
    });
    let req = j(
        r#"{"op":"send","message":"Hello","sessionId":"ss","nativeModelId":"run-1","workspaceId":"ws_23"}"#,
    );
    host.handle(&req).unwrap();
    rx.recv_timeout(Duration::from_secs(4)).unwrap();
    assert!(host.handle(&req).is_err());
    assert_eq!(
        t(
            &host
                .handle(&j(r#"{"op":"attach","sessionId":"ss"}"#))
                .unwrap(),
            "sessionId"
        ),
        "ss"
    );
    let inspect = j(r#"{"op":"history","sessionId":"ss"}"#);
    for _ in 0..100 {
        if !list(&host.handle(&inspect).unwrap(), "questions").is_empty() {
            break;
        }
        thread::sleep(Duration::from_millis(5))
    }
    let v = host
        .handle(&j(r#"{"op":"turn","sessionId":"ss"}"#))
        .unwrap();
    assert_eq!(list(&v, "questions").len(), 1);
    assert_eq!(list(&v, "pending").len(), 1);
    assert!(v.string().contains("Hi 🌐"));
    for command in [
        r#"{"op":"steer","message":"more","sessionId":"ss"}"#,
        r#"{"op":"queue","message":"later","sessionId":"ss"}"#,
        r#"{"op":"approval","toolId":"p","decision":"approve","sessionId":"ss"}"#,
        r#"{"op":"answer","callId":"q","sessionId":"ss","answers":[{"id":"a","custom":"blue"}]}"#,
        r#"{"op":"stop","sessionId":"ss"}"#,
    ] {
        host.handle(&j(command)).unwrap();
    }
    worker.join().unwrap();
    for _ in 0..100 {
        let v = host.handle(&inspect).unwrap();
        if !yes(&v, "live") {
            assert_eq!(t(&v, "status"), "Stopped");
            assert!(list(&v, "questions").is_empty());
            return;
        }
        thread::sleep(Duration::from_millis(5))
    }
    panic!("chat did not finish")
}
#[test]
fn saved_chat_is_included_in_next_request() {
    let (api, port) = fixture();
    let h = thread::spawn(move || {
        serve(
            &api,
            "GET /api/chats/old",
            r#"{"session":{"id":"old","messages":[{"role":"user","content":"hello"},{"role":"assistant","text":"welcome"}]}}"#,
        );
        serve(&api, "GET /api/agent/pending?chatId=old", "{}");
        let sent = serve(&api, "POST /api/chat/stream", r#"{"type":"done"}"#);
        assert_eq!(t(&list(&sent, "history")[1], "content"), "welcome");
    });
    let host = host::Host::new(port);
    let data = host
        .handle(&j(r#"{"op":"turn","sessionId":"old"}"#))
        .unwrap();
    assert_eq!(list(&data, "lines").len(), 2);
    host.handle(&j(
        r#"{"op":"send","sessionId":"old","message":"continue"}"#,
    ))
    .unwrap();
    h.join().unwrap()
}
#[test]
fn interrupted_request_retains_draft_and_does_not_offer_a_blind_resend() {
    let state = j(
        r#"{"peers":[{"name":"Main","uid":"pc","sessionId":"old"}],"page":"turn","selected":"pc"}"#,
    );
    let mut calls = 0;
    let reply = drive(
        state,
        r#"{"op":"send"}"#,
        j(r#"{"message":"test"}"#),
        |_, _| {
            calls += 1;
            Err("Disconnected".into())
        },
    );
    assert_eq!(calls, 2);
    let v = g(&reply, "view");
    assert!(!yes(v, "clear"));
    assert!(!v.string().contains("\"Send\""));
    assert!(v.string().contains("Disconnected"))
}
#[test]
fn two_hosts_keep_independent_choices() {
    let mut state = Null;
    for (n, name) in [(10, "First"), (11, "Second")] {
        let code = format!("sphere1://10.0.0.{n}:38472/{}", hex(&[n; 32]));
        let reply = drive(
            state,
            r#"{"op":"pair"}"#,
            obj(vec![("code", s(&code)), ("name", s(name))]),
            |_, _| Ok(j(r#"{"protocol":"sphere1"}"#)),
        );
        let reply = drive(
            g(&reply, "state").clone(),
            r#"{"op":"think","value":"high"}"#,
            Null,
            |_, _| Ok(Null),
        );
        state = g(&reply, "state").clone();
    }
    let peers = list(&state, "peers");
    assert_eq!(peers.len(), 2);
    let uid = t(&peers[0], "uid").to_owned();
    let reply = drive(
        state,
        &obj(vec![("op", s("choose")), ("uid", s(&uid))]).string(),
        Null,
        |code, _| {
            assert!(code.contains("10.0.0.10:"));
            Ok(Null)
        },
    );
    assert_eq!(t(g(&reply, "view"), "host"), "First")
}
#[test]
fn malformed_json_and_bad_http_fail_cleanly() {
    assert!(parse(r#"{"op":"a","op":"b"}"#).is_err());
    assert!(parse(&"[".repeat(128)).is_err());
    let (api, port) = fixture();
    let h = thread::spawn(move || {
        let (mut s, _) = http_in(&api, "GET /api/native");
        s.write_all(b"HTTP/1.1 503 Busy\r\nContent-Length: 16\r\n\r\n{\"error\":\"busy\"}")
            .unwrap()
    });
    assert!(host::Host::new(port)
        .handle(&j(r#"{"op":"models"}"#))
        .unwrap_err()
        .contains("503"));
    h.join().unwrap()
}

#[test]
fn opening_another_chat_restores_its_settings() {
    let mut state = j(
        r#"{"peers":[{"name":"Main","uid":"pc","sessionId":"first","mode":"manual"}],"page":"turn","selected":"pc"}"#,
    );
    for event in [
        r#"{"op":"think","value":"low"}"#,
        r#"{"op":"open","sessionId":"second"}"#,
        r#"{"op":"think","value":"high"}"#,
        r#"{"op":"open","sessionId":"first"}"#,
    ] {
        let result = drive(state, event, Null, |_, _| Ok(obj(vec![])));
        state = g(&result, "state").clone()
    }
    let peer = &list(&state, "peers")[0];
    assert_eq!(t(peer, "thinking"), "low");
    assert_eq!(list(peer, "chatChoices").len(), 2)
}
#[test]
fn load_needs_matching_instance_to_report_success() {
    let state = j(
        r#"{"peers":[{"name":"Main","uid":"pc","mode":"manual"}],"page":"models","selected":"pc"}"#,
    );
    let response = drive(state, r#"{"op":"load","model":"q8"}"#, Null, |_, _| {
        Ok(j(r#"{"instances":[{"id":"one","model":"q4"}]}"#))
    });
    assert!(g(&response, "view")
        .string()
        .contains("No matching instance"));
    let response = drive(
        g(&response, "state").clone(),
        r#"{"op":"refresh"}"#,
        Null,
        |_, _| Ok(j(r#"{"instances":[{"id":"two","model":"q8"}]}"#)),
    );
    assert!(g(&response, "view").string().contains("Instance found"));
}
#[test]
fn model_controls_map_to_single_field_patch() {
    let state = j(r#"{"peers":[{"name":"Main","uid":"pc"}],"page":"expert","selected":"pc"}"#);
    let result = drive(
        state,
        r#"{"op":"applyField","field":"ctx","model":"test","type":"number"}"#,
        j(r#"{"ctx":"4096"}"#),
        |_, q| {
            if t(q, "op") == "applyField" {
                assert_eq!(g(q, "value"), &Num("4096".into()))
            }
            Ok(j(
                r#"[{"id":"ctx","label":"Context","type":"number","current":4096},{"type":"enum","id":"logic","choices":["fast","slow"]}]"#,
            ))
        },
    );
    let view = g(&result, "view").string();
    assert!(view.contains("4096") && view.contains("fast") && view.contains("slow"))
}

#[test]
fn offline_approval_route_preserves_conversation() {
    let (listener, port) = fixture();
    let service = thread::spawn(move || {
        serve(
            &listener,
            "GET /api/chats/old",
            r#"{"session":{"messages":[{"role":"assistant","content":"Still here"}]}}"#,
        );
        let (mut wire, _) = http_in(&listener, "GET /api/agent/pending?chatId=old");
        write!(wire, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n").unwrap();
    });
    let host = host::Host::new(port);
    let data = host
        .handle(&j(r#"{"op":"turn","sessionId":"old"}"#))
        .unwrap();
    assert_eq!(t(&list(&data, "lines")[0], "text"), "Still here");
    assert!(t(&data, "pendingError").contains("404"));
    service.join().unwrap()
}
