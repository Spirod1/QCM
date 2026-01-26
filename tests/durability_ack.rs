use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use rusqlite::OptionalExtension;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    // HMAC-SHA256 (RFC 2104), minimal impl for tests.
    let mut k = key.to_vec();
    if k.len() > 64 {
        let mut h = Sha256::new();
        h.update(&k);
        k = h.finalize().to_vec();
    }
    k.resize(64, 0u8);

    let mut o_key_pad = [0u8; 64];
    let mut i_key_pad = [0u8; 64];
    for i in 0..64 {
        o_key_pad[i] = k[i] ^ 0x5c;
        i_key_pad[i] = k[i] ^ 0x36;
    }

    let mut inner = Sha256::new();
    inner.update(&i_key_pad);
    inner.update(msg);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(&o_key_pad);
    outer.update(inner_hash);
    let out = outer.finalize();

    let mut res = [0u8; 32];
    res.copy_from_slice(&out[..]);
    res
}

fn hmac_b64(key: &[u8], msg: &str) -> String {
    let mac = hmac_sha256(key, msg.as_bytes());
    B64.encode(mac)
}

fn mk_temp_dir() -> PathBuf {
    let mut p = std::env::temp_dir();
    let suffix = format!("qcm_durability_{}", std::process::id());
    p.push(suffix);
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

fn write_config(tmp: &Path, port: u16, db_path: &Path) -> PathBuf {
    let cfg = format!(
        r#"
[server]
listen = "127.0.0.1:{port}"
public_dir = "public"
data_dir = "{data_dir}"
base_url = "http://127.0.0.1:{port}"
request_body_max_bytes = 65536
shutdown_grace_seconds = 1
freeze_file_path = "{freeze_path}"

[db]
path = "{db}"
busy_timeout_ms = 5000
journal_mode = "WAL"
synchronous = "FULL"
foreign_keys = true

[security]
auth_mode = "header"
cookie_name = "qcm_session"
cookie_secure = false
cookie_same_site = "Strict"
session_ttl_minutes = 720
csrf_header_name = "x-csrf-token"
require_origin = false
root_secret_b64 = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="
ed25519_seed_b64 = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="
ed25519_kid = "ed25519-demo-1"

[exam]
window_size = 6
heartbeat_interval_ms = 1000
hb_timeout_ms = 10000
server_offline_lock_ms = 10000
flap_window_ms = 60000
flap_budget_ms = 20000
unlock_token_ttl_ms = 30000
liveness_offline_continuous_ms = 12000
liveness_offline_budget_ms = 20000
liveness_budget_window_ms = 60000
autosave_max_risk_ms = 1500
warn_threshold_1 = 2
warn_threshold_2 = 4
autosell_threshold = 6
auto_seal_violations_max = 5
auto_seal_offline_continuous_ms = 0
randomize_questions_default = true
max_run_per_tag = 0
score_visible_to_student_default = false

[training]
public_decks_dir = "{training_dir}"
personal_decks_enabled = false
images_same_origin_only_default = true
image_allowlist_hosts = []

[tls]
enable = false
cert_path = "certs/server.crt.pem"
key_path = "certs/server.key.pem"
"#,
        port = port,
        db = db_path.display(),
        data_dir = dir.join("data").display(),
        freeze_path = dir.join("freeze").display(),
        training_dir = dir.join("training_public").display(),
    );
    let cfg_path = tmp.join("config.toml");
    fs::write(&cfg_path, cfg).unwrap();
    cfg_path
}

fn bin_path() -> PathBuf {
    // Provided by cargo for integration tests.
    let p = std::env::var("CARGO_BIN_EXE_qcm_server").expect("CARGO_BIN_EXE_qcm_server not set");
    PathBuf::from(p)
}

fn run_init(cfg_path: &Path) {
    let status = Command::new(bin_path())
        .arg("--config")
        .arg(cfg_path)
        .arg("init")
        .arg("--admin-user")
        .arg("admin")
        .arg("--admin-pass")
        .arg("admin123!")
        .arg("--grader-user")
        .arg("grader")
        .arg("--grader-pass")
        .arg("grader123!")
        .arg("--student-user")
        .arg("student")
        .arg("--student-pass")
        .arg("student123!")
        .arg("--with-examples")
        .arg("true")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .expect("run init");
    assert!(status.success(), "init failed");
}

fn spawn_server(cfg_path: &Path) -> Child {
    Command::new(bin_path())
        .arg("--config")
        .arg(cfg_path)
        .arg("serve")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn server")
}

fn wait_port(port: u16) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if Instant::now() > deadline {
            panic!("server did not become ready on port {}", port);
        }
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            // Confirm HTTP responds.
            if let Ok((status, _, _)) = http_request(
                port,
                "GET",
                "/metrics",
                None,
                &[("Accept", "text/plain")],
                None,
            ) {
                if status == 200 {
                    return;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn http_request(
    port: u16,
    method: &str,
    path: &str,
    cookie: Option<&str>,
    headers: &[(&str, &str)],
    body: Option<&str>,
) -> std::io::Result<(u16, HashMap<String, String>, String)> {
    let mut stream = TcpStream::connect(("127.0.0.1", port))?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;

    let body_bytes = body.unwrap_or("").as_bytes();
    let mut req = String::new();
    req.push_str(&format!("{} {} HTTP/1.1\r\n", method, path));
    req.push_str(&format!("Host: 127.0.0.1:{}\r\n", port));
    req.push_str("Connection: close\r\n");
    if let Some(c) = cookie {
        req.push_str(&format!("Cookie: {}\r\n", c));
    }
    let mut hdrs: Vec<(&str, String)> = Vec::new();
    let mut has_rid = false;
    for (k, v) in hdrs.iter() {
        if k.eq_ignore_ascii_case("X-Request-Id") {
            has_rid = true;
        }
        hdrs.push((k, v.to_string()));
    }
    if method == "POST" && !has_rid {
        hdrs.push(("X-Request-Id", uuid::Uuid::new_v4().to_string()));
    }
    for (k, v) in hdrs.iter() {
        req.push_str(&format!("{}: {}\r\n", k, v));
    }
    req.push_str(&format!("Content-Length: {}\r\n", body_bytes.len()));
    req.push_str("\r\n");

    stream.write_all(req.as_bytes())?;
    if !body_bytes.is_empty() {
        stream.write_all(body_bytes)?;
    }

    let mut resp = Vec::new();
    stream.read_to_end(&mut resp)?;
    let resp_str = String::from_utf8_lossy(&resp);

    let parts: Vec<&str> = resp_str.split("\r\n\r\n").collect();
    let head = parts.get(0).unwrap_or(&"");
    let body = parts.get(1).unwrap_or(&"").to_string();

    let mut lines = head.lines();
    let status_line = lines.next().unwrap_or("");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .unwrap_or("0")
        .parse()
        .unwrap_or(0);

    let mut hmap = HashMap::new();
    for l in lines {
        if let Some((k, v)) = l.split_once(':') {
            hmap.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    Ok((status, hmap, body))
}

fn first_exam_version_id(db_path: &Path) -> String {
    let conn = rusqlite::Connection::open(db_path).unwrap();
    conn.query_row(
        "SELECT exam_version_id FROM exam_versions WHERE state IN ('ARMED','RUNNING') ORDER BY created_at_ms LIMIT 1",
        [],
        |r| r.get::<_, String>(0),
    )
    .unwrap()
}

fn read_answer_row(db_path: &Path, attempt_id: &str) -> Option<String> {
    let conn = rusqlite::Connection::open(db_path).unwrap();
    conn.query_row(
        "SELECT answer_json FROM attempt_answers WHERE attempt_id=?1 AND question_index=0",
        [attempt_id],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .unwrap()
}

fn audit_has_action(db_path: &Path, action: &str, attempt_id: &str) -> bool {
    let conn = rusqlite::Connection::open(db_path).unwrap();
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(1) FROM audit_log WHERE action=?1 AND entity_type='attempt' AND entity_id=?2",
            rusqlite::params![action, attempt_id],
            |r| r.get(0),
        )
        .unwrap();
    n > 0
}

fn attempt_is_sealed(db_path: &Path, attempt_id: &str) -> bool {
    let conn = rusqlite::Connection::open(db_path).unwrap();
    let s: Option<String> = conn
        .query_row(
            "SELECT state FROM attempts WHERE attempt_id=?1",
            [attempt_id],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .unwrap();
    s.as_deref() == Some("SEALED")
}

fn has_seal_receipt(db_path: &Path, attempt_id: &str) -> bool {
    let conn = rusqlite::Connection::open(db_path).unwrap();
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(1) FROM attempt_seal_receipts WHERE attempt_id=?1",
            [attempt_id],
            |r| r.get(0),
        )
        .unwrap();
    n > 0
}

/// If we break durability (e.g. switch synchronous=NORMAL or ACK before COMMIT),
/// this test becomes flaky or fails deterministically after kill -9 + restart because rows may be missing.
#[test]
fn crash_after_ack_data_survives_restart() {
    let tmp = mk_temp_dir();
    let db_path = tmp.join("qcm.sqlite");
    fs::create_dir_all(tmp.join("public")).unwrap();
    fs::create_dir_all(tmp.join("data")).unwrap();

    // Port (avoid conflicts).
    let port: u16 = 18080 + (std::process::id() % 1000) as u16;

    let cfg_path = write_config(&tmp, port, &db_path);

    run_init(&cfg_path);

    // --- phase 1: autosave ACK then kill ---
    let mut child = spawn_server(&cfg_path);
    wait_port(port);

    let exam_version_id = first_exam_version_id(&db_path);

    // login
    let login_body = r#"{"username":"student","password":"student123!"}"#;
    let (st, headers, _body) = http_request(
        port,
        "POST",
        "/login",
        None,
        &[("Content-Type", "application/json")],
        Some(login_body),
    )
    .unwrap();
    assert_eq!(st, 200, "login failed: {}", st);
    let set_cookie = headers
        .get("Set-Cookie")
        .expect("missing Set-Cookie on login");
    let cookie = set_cookie.split(';').next().unwrap().to_string();

    // preopen
    let preopen_path = format!("/exam/{}/preopen", exam_version_id);
    let (st, _h, body) = http_request(
        port,
        "POST",
        &preopen_path,
        Some(&cookie),
        &[("Content-Type", "application/json")],
        Some(r#"{"username":null}"#),
    )
    .unwrap();
    assert_eq!(st, 200, "preopen failed: {}", st);
    let pre: serde_json::Value = serde_json::from_str(&body).unwrap();
    let attempt_id = pre["attempt_id"].as_str().unwrap().to_string();

    // ready
    let ready_path = format!("/exam/{}/ready", exam_version_id);
    let ready_body = format!(r#"{{"attempt_id":"{}","client_now_ms":123}}"#, attempt_id);
    let (st, _h, body) = http_request(
        port,
        "POST",
        &ready_path,
        Some(&cookie),
        &[("Content-Type", "application/json")],
        Some(&ready_body),
    )
    .unwrap();
    assert_eq!(st, 200, "ready failed: {}", st);
    let ready: serde_json::Value = serde_json::from_str(&body).unwrap();
    let writer_token = ready["writer_token"].as_str().unwrap().to_string();
    let hb_secret_b64 = ready["heartbeat_secret_b64"].as_str().unwrap().to_string();
    let hb_secret = B64.decode(hb_secret_b64).unwrap();

    // autosave (submit answer equivalent)
    let client_seq = 1u64;
    let client_now_ms = 456i64;
    let answers_len = 1usize;
    let msg = format!(
        "{}|{}|{}|{}",
        attempt_id, client_seq, client_now_ms, answers_len
    );
    let hmac_b64 = hmac_b64(&hb_secret, &msg);

    let autosave_path = format!("/exam/{}/autosave", exam_version_id);
    let autosave_body = format!(
        r#"{{
          "attempt_id":"{attempt_id}",
          "client_seq":{client_seq},
          "client_now_ms":{client_now_ms},
          "hmac_b64":"{hmac_b64}",
          "answers":[{{"question_index":0,"answer":{{"kind":"SCQ","choice_id":"x"}}}}]
        }}"#,
        attempt_id = attempt_id,
        client_seq = client_seq,
        client_now_ms = client_now_ms,
        hmac_b64 = hmac_b64
    );

    let (st, _h, _body) = http_request(
        port,
        "POST",
        &autosave_path,
        Some(&cookie),
        &[
            ("Content-Type", "application/json"),
            ("X-Writer-Token", &writer_token),
        ],
        Some(&autosave_body),
    )
    .unwrap();
    assert_eq!(st, 200, "autosave failed: {}", st);

    // Kill immediately after ACK (simulate power loss).
    let _ = child.kill();
    let _ = child.wait();

    // Restart server and verify durability.
    let mut child2 = spawn_server(&cfg_path);
    wait_port(port);

    let saved = read_answer_row(&db_path, &attempt_id).expect("answer missing after restart");
    assert!(
        saved.contains("\"choice_id\":\"x\""),
        "unexpected answer_json: {}",
        saved
    );
    assert!(
        audit_has_action(&db_path, "autosave", &attempt_id),
        "audit autosave missing after restart"
    );

    // --- phase 2: seal ACK then kill ---
    // (Re-login to obtain a fresh cookie; session may not persist across restarts in tests.)
    let (st, headers, _body) = http_request(
        port,
        "POST",
        "/login",
        None,
        &[("Content-Type", "application/json")],
        Some(login_body),
    )
    .unwrap();
    assert_eq!(st, 200);
    let set_cookie = headers.get("Set-Cookie").unwrap();
    let cookie2 = set_cookie.split(';').next().unwrap().to_string();

    // re-ready (idempotent) to get writer token and hb secret again
    let ready_body2 = format!(r#"{{"attempt_id":"{}","client_now_ms":789}}"#, attempt_id);
    let (_st, _h, body) = http_request(
        port,
        "POST",
        &ready_path,
        Some(&cookie2),
        &[("Content-Type", "application/json")],
        Some(&ready_body2),
    )
    .unwrap();
    let ready2: serde_json::Value = serde_json::from_str(&body).unwrap();
    let writer_token2 = ready2["writer_token"].as_str().unwrap().to_string();
    let hb_secret_b64_2 = ready2["heartbeat_secret_b64"].as_str().unwrap().to_string();
    let hb_secret_2 = B64.decode(hb_secret_b64_2).unwrap();

    let seal_seq = 2u64;
    let reason = "finish";
    let seal_msg = format!("{}|{}|{}", attempt_id, seal_seq, reason);
    let seal_hmac_b64 = hmac_b64(&hb_secret_2, &seal_msg);

    let seal_path = format!("/exam/{}/seal", exam_version_id);
    let seal_body = format!(
        r#"{{"attempt_id":"{attempt_id}","client_seq":{seq},"hmac_b64":"{h}","reason":"{reason}"}}"#,
        attempt_id = attempt_id,
        seq = seal_seq,
        h = seal_hmac_b64,
        reason = reason
    );

    let (st, _h, _body) = http_request(
        port,
        "POST",
        &seal_path,
        Some(&cookie2),
        &[
            ("Content-Type", "application/json"),
            ("X-Writer-Token", &writer_token2),
        ],
        Some(&seal_body),
    )
    .unwrap();
    assert_eq!(st, 200, "seal failed: {}", st);

    // kill immediately after seal ACK
    let _ = child2.kill();
    let _ = child2.wait();

    // restart and verify sealed + receipt + audit
    let mut child3 = spawn_server(&cfg_path);
    wait_port(port);

    assert!(
        attempt_is_sealed(&db_path, &attempt_id),
        "attempt not sealed after restart"
    );
    assert!(
        has_seal_receipt(&db_path, &attempt_id),
        "receipt missing after restart"
    );
    assert!(
        audit_has_action(&db_path, "seal", &attempt_id),
        "audit seal missing after restart"
    );

    let _ = child3.kill();
    let _ = child3.wait();

    // cleanup
    let _ = fs::remove_dir_all(&tmp);
}
