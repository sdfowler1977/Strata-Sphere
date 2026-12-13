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
fn app_settings_routes_to_phone_verification_without_contacting_a_server() {
    let st = j(r#"{"peers":[{"name":"Main","uid":"pc"}],"page":"turn","selected":"pc"}"#);
    let rendered = drive(st, r#"{"op":"nav","page":"app"}"#, Null, |_, _| {
        panic!("local settings")
    });
    assert!(rendered.string().contains("webSettings"));
    assert!(rendered.string().contains("Web & browser"));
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

#[test]
fn restart_restores_mobile_history_without_plaintext_or_resubmitting() {
    let dir = std::env::temp_dir().join(format!("sphere-test-{}", nonce().unwrap()));
    let (api, port) = fixture();
    let h = thread::spawn(move || {
        serve(
            &api,
            "POST /api/chat/stream",
            "{\"type\":\"delta\",\"text\":\"private reply\"}\n{\"type\":\"done\"}\n",
        )
    });
    let host = host::Host::persistent(port, dir.clone(), [88; 32]).unwrap();
    let result = host
        .handle(&j(r#"{"op":"send","message":"private message"}"#))
        .unwrap();
    let id = t(&result, "sessionId");
    let read = obj(vec![("op", s("history")), ("sessionId", s(id))]);
    h.join().unwrap();
    for _ in 0..200 {
        if !yes(&host.handle(&read).unwrap(), "live") {
            let saved = std::fs::read(dir.join(id)).unwrap();
            assert!(!String::from_utf8_lossy(&saved).contains("private"));
            if String::from_utf8(crypto::open(&saved, &[88; 32]).unwrap())
                .unwrap()
                .contains("private reply")
            {
                break;
            }
        }
        thread::sleep(Duration::from_millis(10));
    }
    let reopened = host::Host::persistent(1, dir.clone(), [88; 32]).unwrap();
    let v = reopened.handle(&read).unwrap();
    assert_eq!(t(&v, "status"), "Complete");
    assert_eq!(t(&list(&v, "lines")[0], "text"), "private message");
    assert_eq!(t(&list(&v, "lines")[1], "text"), "private reply");
    assert!(host::Host::persistent(1, dir.clone(), [89; 32])
        .unwrap()
        .handle(&read)
        .is_err());
    std::fs::remove_file(dir.join(id)).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
#[test]
fn provider_is_saved_by_host_without_returning_secrets() {
    let (api, port) = fixture();
    let h = thread::spawn(move || {
        let payload = serve(
            &api,
            "POST /api/model-providers",
            r#"{"apiKey":"sensitive"}"#,
        );
        assert_eq!(t(&payload, "protocol"), "openai-chat");
        assert_eq!(t(&payload, "kind"), "custom");
        assert_eq!(t(&payload, "apiKey"), "sensitive");
        assert_eq!(t(&list(&payload, "models")[0], "id"), "primary");
        serve(
            &api,
            "GET /api/model-providers",
            r#"{"connections":[{"apiKey":"sensitive","name":"work","models":[{"id":"primary"}]}]}"#,
        );
    });
    let state = j(r#"{"peers":[{"uid":"pc","name":"Host"}],"selected":"pc","page":"provider"}"#);
    let host = host::Host::new(port);
    let v = drive(
        state,
        r#"{"op":"saveProvider"}"#,
        j(
            r#"{"name":"work","apiKey":"sensitive","modelIds":"primary","baseUrl":"http://127.0.0.1:8080/v1"}"#,
        ),
        |_, q| host.handle(q),
    );
    assert!(v.string().contains("primary") && !v.string().contains("sensitive"));
    h.join().unwrap()
}
#[test]
fn catalog_planning_and_install_use_strata_family_and_quant() {
    let (api, port) = fixture();
    let data = r#"{"catalog":{"families":[{"family":"qwen","title":"Qwen","sizes":[{"id":"q2_0","model":"Q2_0","download_gb":66.4}]}]}}"#;
    let h = thread::spawn(move || {
        serve(&api, "GET /api/native", data);
        serve(&api, "GET /api/native", data);
        let plan = serve(
            &api,
            "POST /api/native/plan",
            r#"{"plan":{"disk_short":false}}"#,
        );
        assert_eq!(t(&plan, "family"), "qwen");
        assert_eq!(t(&plan, "model"), "Q2_0");
        serve(&api, "GET /api/native", data);
        let request = serve(
            &api,
            "POST /api/native/operations",
            r#"{"state":"running"}"#,
        );
        assert_eq!(t(&request, "kind"), "install");
        assert!(yes(g(&request, "args"), "loadAfter"));
    });
    let host = host::Host::new(port);
    let v = host.handle(&j(r#"{"op":"catalog"}"#)).unwrap();
    assert!(v.string().contains("66.4"));
    host.handle(&j(r#"{"op":"planInstall","family":"qwen","model":"Q2_0"}"#))
        .unwrap();
    host.handle(&j(
        r#"{"op":"install","family":"qwen","model":"Q2_0","loadAfter":true}"#,
    ))
    .unwrap();
    h.join().unwrap()
}
#[test]
fn rate_source_is_host_telemetry_only() {
    assert_eq!(
        monitor::badge(&j(
            r#"{"outputTps":55.8,"telemetry":{"throughput":"none"}}"#
        )),
        "— tok/s"
    );
    assert_eq!(
        monitor::badge(&j(
            r#"{"outputTps":55.8,"telemetry":{"throughput":"estimated"}}"#
        )),
        "≈55.8 tok/s"
    );
    assert_eq!(
        monitor::badge(&j(
            r#"{"outputTps":55.8,"telemetry":{"throughput":"measured"}}"#
        )),
        "55.8 tok/s"
    );
}

#[test]
fn discovery_matches_identity_and_verifies_a_new_route_before_use() {
    let (bad, port) = fixture();
    let (good, saved) = fixture();
    let code = format!("sphere1://127.0.0.1:{saved}/{}", hex(&[7; 32]));
    let tag = crypto::identity(&[7; 32]);
    let announce = |p: u16, route: &str, tag: &str| {
        obj(vec![
            ("address", s(&format!("127.0.0.1:{p}"))),
            ("identity", s(tag)),
            ("route", s(route)),
            ("name", s("Lab")),
        ])
    };
    let devices = [
        announce(port, "LAN", &tag),
        announce(saved, "Tailscale", &tag),
        announce(1099, "LAN", &crypto::identity(&[2; 32])),
    ];
    assert_eq!(discovery::routes(&[], &devices).len(), 2);
    assert_eq!(
        discovery::routes(&[obj(vec![("code", s(&code))])], &devices).len(),
        1
    );
    let wrong = thread::spawn(move || {
        assert!(link::answer(bad.accept().unwrap().0, &[4; 32], |_| panic!(
            "query sent to unverified host"
        ))
        .is_err())
    });
    let right = thread::spawn(move || {
        assert!(link::answer(good.accept().unwrap().0, &[7; 32], |_| panic!(
            "unexpected request"
        ))
        .is_err())
    });
    let (sock, _) = link::connect(&code, &devices).unwrap();
    assert_eq!(sock.peer_addr().unwrap().port(), saved);
    drop(sock);
    wrong.join().unwrap();
    right.join().unwrap()
}
#[test]
fn hardware_and_load_route_use_host_roles_and_preferences() {
    let (api, port) = fixture();
    let h = thread::spawn(move || {
        serve(
            &api,
            "GET /api/native",
            r#"{"hardware":{"gpus":[{"index":0,"name":"GPU A"},{"index":1,"name":"GPU B"}]},"installed":{"models":[{"model":"abc","ready":true,"gpuRoles":{"0":"main","1":"helper"},"resourceProfile":"work","visionDevice":"cpu"}]}}"#,
        );
        serve(
            &api,
            "GET /api/native/models/abc/settings",
            r#"{"values":{"layer_split":"16","env":{"SECRET":"hidden"}}}"#,
        );
        let job = serve(&api, "POST /api/native/operations", "{}");
        assert_eq!(
            job,
            j(
                r#"{"kind":"load","args":{"model":"abc","multiple":true,"vision":"gpu","layerSplit":"18","gpuRoles":{"0":"helper","1":"main"},"resourceProfile":"performance"}}"#
            )
        )
    });
    let host = host::Host::new(port);
    let response = drive(
        j(r#"{"peers":[{"name":"Lab","uid":"a"}],"selected":"a"}"#),
        r#"{"op":"tuning","model":"abc"}"#,
        Null,
        |_, q| host.handle(q),
    );
    let view = g(&response, "view").string();
    for value in ["GPU A", "GPU B", "work", "cpu", "16", "Main", "Helper"] {
        assert!(view.contains(value), "{value}")
    }
    assert!(!view.contains("hidden"));
    host.handle(&j(r#"{"op":"load","model":"abc","multiple":true,"vision":"gpu","layerSplit":"18","gpuRoles":{"0":"helper","1":"main"},"resourceProfile":"performance","sessionId":"not-an-argument"}"#)).unwrap();
    h.join().unwrap()
}
#[test]
fn saved_sampling_preserves_unrelated_settings() {
    let (api, port) = fixture();
    let h = thread::spawn(move || {
        serve(
            &api,
            "GET /api/native/models/q/settings",
            r#"{"values":{"sampling":{"seed":11,"top_p":0.95}}}"#,
        );
        let patch = serve(&api, "PATCH /api/native/models/q/settings", "{}");
        assert_eq!(
            patch,
            j(r#"{"values":{"sampling":{"seed":11,"temperature":0.5,"top_p":0.95}}}"#)
        );
    });
    host::Host::new(port)
        .handle(&j(
            r#"{"op":"applyField","model":"q","field":"temperature","value":0.5}"#,
        ))
        .unwrap();
    h.join().unwrap()
}
#[test]
fn stock_sharing_uses_actual_port_without_exposing_keys() {
    let (api, port) = fixture();
    let h = thread::spawn(move || {
        serve(
            &api,
            "GET /api/serving",
            r#"{"sharing":{"active":true,"url":"http://10.1.1.1:48002/v1"},"access":{"apiKeySet":true,"apiKeyHint":"hidden"},"requests":["hidden"]}"#,
        );
        assert_eq!(
            serve(&api, "POST /api/serving/share", "{}"),
            j(r#"{"enabled":false}"#)
        );
        assert_eq!(
            serve(&api, "PATCH /api/serving", "{}"),
            j(r#"{"pauseServing":true}"#)
        );
    });
    let host = host::Host::new(port);
    let v = host.handle(&j(r#"{"op":"network"}"#)).unwrap();
    assert!(yes(&v, "keySet") && v.string().contains("48002") && !v.string().contains("hidden"));
    host.handle(&j(r#"{"op":"share","enabled":false}"#))
        .unwrap();
    host.handle(&j(r#"{"op":"pauseServing","enabled":true}"#))
        .unwrap();
    h.join().unwrap()
}
#[test]
fn external_engine_is_matched_by_both_address_and_model() {
    let (api, port) = fixture();
    let h = thread::spawn(move || {
        serve(&api, "GET /api/agent/status", "{}");
        serve(&api, "GET /api/native", r#"{"instances":[]}"#);
        serve(
            &api,
            "GET /api/health",
            r#"{"backend":{"baseUrl":"http://127.0.0.1:8095/v1","modelId":"test123","loaded":true}}"#,
        );
        serve(
            &api,
            "GET /api/model-providers",
            r#"{"connections":[{"id":"wrong","baseUrl":"http://127.0.0.1:8096/v1","models":[{"id":"test123"}]},{"id":"right","baseUrl":"http://127.0.0.1:8095/v1","models":[{"id":"test123"}]}]}"#,
        );
    });
    let host = host::Host::new(port);
    let state = host.handle(&j(r#"{"op":"status"}"#)).unwrap();
    assert_eq!(t(g(&state, "backend"), "connectionId"), "right");
    h.join().unwrap()
}

#[test]
fn completed_speed_is_labeled_and_never_substituted_for_an_active_sample() {
    let mut v = j(
        r#"{"telemetry":{"throughput":"none"},"requests":[{"state":"done","durationMs":1134,"tokensOut":28,"tps":24.8},{"state":"done","tokensOut":28,"tps":10}]}"#,
    );
    assert_eq!(monitor::badge(&v), "Last 24.8 tok/s");
    assert!(monitor::overview(&v, 10)
        .string()
        .contains("LAST COMPLETED REQUEST"));
    put(&mut v, "telemetry", j(r#"{"throughput":"measured"}"#));
    put(&mut v, "outputTps", Num("37".into()));
    assert_eq!(monitor::badge(&v), "37.0 tok/s")
}

#[test]
fn host_without_download_source_keeps_reported_controls() {
    let (api, port) = fixture();
    let h = thread::spawn(move || {
        serve(&api, "GET /api/native/auto-load", r#"{"enabled":false}"#);
        serve(
            &api,
            "GET /api/native/prompt-cache-spread",
            r#"{"enabled":true}"#,
        );
        serve(&api, "GET /api/native/ram-reserve", r#"{"gib":null}"#);
        serve(
            &api,
            "GET /api/native/model-port",
            r#"{"port":null,"defaultPort":18500}"#,
        );
        let (mut stream, _) = http_in(&api, "GET /api/native/download-source");
        stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 2\r\n\r\n{}")
            .unwrap();
    });
    let host = host::Host::new(port);
    let r = drive(
        j(r#"{"page":"hostSettings","selected":"a","peers":[{"uid":"a"}]}"#),
        r#"{"op":"refresh"}"#,
        Null,
        |_, q| host.handle(q),
    );
    let s = g(&r, "view").string();
    assert!(
        s.contains("18500")
            && s.contains("Turn off")
            && s.contains("Turn on")
            && !s.contains("Download source")
            && !s.contains("404")
    );
    h.join().unwrap()
}

#[test]
fn tune_from_model_card_persists_plan_and_routes_to_stock_operations() {
    let initial =
        j(r#"{"page":"models","selected":"pc","peers":[{"uid":"pc","name":"Computer"}]}"#);
    let cards = drive(initial, r#"{"op":"refresh"}"#, Null, |_, _| {
        Ok(j(r#"{"models":[{"model":"a.b","ready":true}]}"#))
    });
    let button = list(g(&cards, "view"), "cards")
        .iter()
        .flat_map(|v| list(v, "actions"))
        .find(|x| t(x, "label") == "Tune model")
        .unwrap();
    let mut state = g(&cards, "state").clone();
    let mut start = Null;
    for event in [
        g(button, "action").string(),
        r#"{"op":"tuneChoice","mode":"thorough"}"#.into(),
        r#"{"op":"tuneChoice","use":"coding"}"#.into(),
        r#"{"op":"tuneChoice","resourceProfile":"work"}"#.into(),
    ] {
        let out = drive(state, &event, Null, |_, q| {
            assert_eq!(t(q, "op"), "autoTune");
            Ok(j(r#"{"tune":{"active":{"id":"abcdef12","name":"Best"}}}"#))
        });
        state = g(&out, "state").clone();
        start = list(g(&out, "view"), "cards")
            .iter()
            .flat_map(|v| list(v, "actions"))
            .find(|x| t(x, "label") == "Start tuning")
            .unwrap()
            .get("action")
            .unwrap()
            .clone()
    }
    let (api, port) = fixture();
    let h = thread::spawn(move || {
        let body = serve(&api, "POST /api/native/operations", r#"{"id":"run"}"#);
        assert_eq!(t(&body, "kind"), "autotune");
        let args = g(&body, "args");
        for (key, val) in [
            ("mode", "thorough"),
            ("use", "coding"),
            ("resourceProfile", "work"),
            ("model", "a.b"),
            ("presetId", "abcdef12"),
        ] {
            assert_eq!(t(args, key), val)
        }
        serve(
            &api,
            "GET /api/native",
            r#"{"jobs":[{"kind":"autotune","model":"a.b","id":"run","state":"running","progress":{"runsDone":4,"runsPlanned":10}}]}"#,
        );
    });
    let host = host::Host::new(port);
    let out = drive(state, &start.string(), Null, |_, q| host.handle(q));
    h.join().unwrap();
    assert!(out.string().contains("4 / 10 runs") && out.string().contains("Stop tuning"))
}

#[test]
fn tuner_status_and_preset_are_scoped_to_model() {
    let (api, port) = fixture();
    let h = thread::spawn(move || {
        serve(&api, "GET /api/native", "{}");
        serve(
            &api,
            "GET /api/native/tune/status?model=q&vision=no",
            r#"{"active":{"name":"Fast","id":"12345678"},"state":"fresh"}"#,
        );
        serve(
            &api,
            "GET /api/native/tune/effective?model=q&vision=no",
            r#"{"changed":[{"flag":"batch","now":"32"}]}"#,
        );
        let rename = serve(&api, "POST /api/native/tune/presets/12345678/rename", "{}");
        assert_eq!(t(&rename, "name"), "Quiet");
        let undo = serve(&api, "POST /api/native/tune/undo", "{}");
        assert_eq!(t(&undo, "model"), "q")
    });
    let host = host::Host::new(port);
    let data = host
        .handle(&j(r#"{"op":"autoTune","model":"q","vision":"no"}"#))
        .unwrap();
    assert!(data.string().contains("batch") && data.string().contains("Fast"));
    host.handle(&j(r#"{"op":"presetAction","model":"q","presetId":"12345678","action":"rename","name":"Quiet"}"#)).unwrap();
    host.handle(&j(r#"{"op":"presetAction","model":"q","action":"undo"}"#))
        .unwrap();
    h.join().unwrap()
}

#[test]
fn folders_use_stock_picker_preserve_cancellation_and_review_storage() {
    let (api, port) = fixture();
    let h = thread::spawn(move || {
        serve(&api, "POST /api/workspaces/pick", r#"{"cancelled":true}"#);
        serve(&api, "POST /api/workspaces/pick", r#"{"path":"/Example"}"#);
        serve(&api, "GET /api/workspaces", r#"{"workspaces":[]}"#);
        let body = serve(
            &api,
            "POST /api/workspaces",
            r#"{"id":"ws_1","name":"Example"}"#,
        );
        assert_eq!(t(&body, "path"), "/Example");
        serve(
            &api,
            "POST /api/native/models-folder/plan",
            r#"{"plan":{"folder":"/models","choices":{"keep":{"possible":true}}}}"#,
        );
    });
    let host = host::Host::new(port);
    let pick = j(r#"{"op":"pickFolder","purpose":"workspace"}"#);
    assert!(yes(&host.handle(&pick).unwrap(), "cancelled"));
    assert_eq!(t(&host.handle(&pick).unwrap(), "id"), "ws_1");
    assert_eq!(
        t(
            &host
                .handle(&j(r#"{"op":"pickFolder","purpose":"models"}"#))
                .unwrap(),
            "folder"
        ),
        "/models"
    );
    h.join().unwrap()
}
#[test]
fn full_transcript_paging_and_remote_edits() {
    let (api, port) = fixture();
    let large = "🍏".repeat(35000);
    let mut lines = (0..132)
        .map(|i| obj(vec![("role", s("user")), ("content", s(&i.to_string()))]))
        .collect::<Vec<_>>();
    lines.push(obj(vec![("role", s("assistant")), ("content", s(&large))]));
    let wrap = obj(vec![(
        "session",
        obj(vec![("id", s("test")), ("messages", Arr(lines))]),
    )])
    .string();
    let h = thread::spawn(move || {
        for _ in 0..3 {
            serve(&api, "GET /api/chats/test", &wrap);
        }
        serve(
            &api,
            "GET /api/chats/test",
            r#"{"session":{"id":"test","messages":[{"role":"user","content":"edited"}]}}"#,
        );
    });
    let host = host::Host::new(port);
    let mut q = j(r#"{"op":"history","sessionId":"test","sync":true}"#);
    let mut joined = String::new();
    let mut count = 0;
    for page in 0..3 {
        put(&mut q, "cursor", s(&page.to_string()));
        let out = host.handle(&q).unwrap();
        for row in list(&out, "lines") {
            if t(row, "role") == "user" {
                count += 1
            } else {
                joined.push_str(t(row, "text"))
            }
        }
    }
    assert_eq!(count, 132);
    assert_eq!(joined, large);
    assert_eq!(
        t(&list(&host.handle(&q).unwrap(), "lines")[0], "text"),
        "edited"
    );
    h.join().unwrap()
}
#[test]
fn phone_response_updates_desktop_without_stripping_original_fields() {
    let (api, port) = fixture();
    let snapshot = r#"{"rev":9,"session":{"id":"older","title":"Research","workspace":"ws_3","pinned":true,"messages":[{"role":"user","content":"One","photos":[{"id":"file"}]}]}}"#;
    let h = thread::spawn(move || {
        serve(&api, "GET /api/chats/older", snapshot);
        let body = serve(
            &api,
            "POST /api/chat/stream",
            "{\"type\":\"delta\",\"text\":\"Three\"}\n{\"type\":\"done\"}\n",
        );
        assert_eq!(t(&list(&body, "history")[0], "content"), "One");
        serve(&api, "GET /api/chats/older", snapshot);
        let saved = serve(
            &api,
            "PUT /api/chats/older",
            r#"{"rev":10,"conflict":false}"#,
        );
        assert!(yes(&saved, "pinned"));
        assert_eq!(t(&saved, "workspace"), "ws_3");
        assert_eq!(list(&saved, "messages").len(), 3);
        assert_eq!(list(&list(&saved, "messages")[0], "photos").len(), 1);
        assert_eq!(t(&list(&saved, "messages")[2], "content"), "Three");
    });
    let host = host::Host::new(port);
    host.handle(&j(
        r#"{"op":"send","sync":true,"sessionId":"older","message":"Two"}"#,
    ))
    .unwrap();
    h.join().unwrap()
}
#[test]
fn independent_android_updates_reject_foreign_releases_and_signers() {
    let sha = "a".repeat(64);
    let url =
        "https://github.com/sdfowler1977/Strata-Sphere/releases/download/stable/Strata-Sphere.apk";
    let feed = obj(vec![
        ("tag_name", s("stable")),
        ("draft", Bool(false)),
        ("prerelease", Bool(false)),
        (
            "assets",
            Arr(vec![obj(vec![
                ("name", s("Strata-Sphere.apk")),
                ("size", Num("123".into())),
                ("browser_download_url", s(url)),
                ("digest", s(&format!("sha256:{sha}"))),
            ])]),
        ),
    ]);
    assert_eq!(t(&updates::asset(&feed).unwrap(), "sha"), sha);
    assert!(updates::asset(&j(&feed.string().replace("/Strata-Sphere/", "/RLLM/"))).is_err());
    let mut v = obj(vec![
        ("package", s("io.stratasphere.mobile")),
        ("installedSigner", s(&sha)),
        ("apkSigner", s(&sha)),
        ("installed", Num("12".into())),
        ("proposed", Num("13".into())),
    ]);
    assert!(yes(&updates::validate(&v).unwrap(), "newer"));
    put(&mut v, "proposed", Num("12".into()));
    assert!(!yes(&updates::validate(&v).unwrap(), "newer"));
    put(&mut v, "apkSigner", s(&"b".repeat(64)));
    assert!(updates::validate(&v).is_err());
    put(&mut v, "apkSigner", s(&sha));
    put(&mut v, "package", s("com.local.client.lab"));
    assert!(updates::validate(&v).is_err());
}

#[test]
fn divergent_desktop_edit_never_sends_a_replacement() {
    let (api, port) = fixture();
    let h = thread::spawn(move || {
        serve(
            &api,
            "GET /api/chats/work",
            r#"{"session":{"id":"work","messages":[{"role":"user","content":"initial"}]}}"#,
        );
        serve(
            &api,
            "POST /api/chat/stream",
            "{\"type\":\"delta\",\"text\":\"result\"}\n{\"type\":\"done\"}\n",
        );
        for _ in 0..2 {
            serve(
                &api,
                "GET /api/chats/work",
                r#"{"session":{"id":"work","messages":[{"role":"user","content":"edited elsewhere"}]}}"#,
            );
        }
    });
    let host = host::Host::new(port);
    host.handle(&j(
        r#"{"op":"send","sync":true,"sessionId":"work","message":"followup"}"#,
    ))
    .unwrap();
    for _ in 0..200 {
        let v = host
            .handle(&j(r#"{"op":"history","sessionId":"work","sync":true}"#))
            .unwrap();
        if !yes(&v, "live") {
            assert!(t(&v, "syncError").contains("both changed"));
            assert_eq!(t(list(&v, "lines").last().unwrap(), "text"), "result");
            h.join().unwrap();
            return;
        }
        thread::sleep(Duration::from_millis(5))
    }
    panic!("no reply")
}

#[test]
fn cached_history_page_survives_refresh() {
    let state = j(r#"{"page":"history","selected":"pc","peers":[{"uid":"pc","sessionId":"old"}]}"#);
    let read = |_: &str, q: &Json| {
        assert_eq!(t(q, "cursor"), "2");
        assert!(yes(q, "sync"));
        Ok(Null)
    };
    let a = drive(state, r#"{"op":"chatPage","cursor":"2"}"#, Null, read);
    drive(g(&a, "state").clone(), r#"{"op":"refresh"}"#, Null, read);
}
