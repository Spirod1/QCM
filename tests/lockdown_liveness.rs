use rusqlite::{params, OptionalExtension};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

fn mk_temp_dir() -> PathBuf {
    let mut d = std::env::temp_dir();
    let ns = format!("qcm_lockdown_test_{}", uuid::Uuid::new_v4());
    d.push(ns);
    fs::create_dir_all(&d).unwrap();
    // copy public dir into temp so server can serve UI assets if needed
    let src_public = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("public");
    let dst_public = d.join("public");
    fs::create_dir_all(&dst_public).unwrap();
    for e in fs::read_dir(&src_public).unwrap() {
        let e = e.unwrap();
        let p = e.path();
        if p.is_file() {
            fs::copy(&p, dst_public.join(p.file_name().unwrap())).unwrap();
        }
    }
    d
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
liveness_offline_continuous_ms = 50
liveness_offline_budget_ms = 50
liveness_budget_window_ms = 1000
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
        .status()
        .unwrap();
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
        .unwrap()
}

fn wait_port(port: u16) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if Instant::now() > deadline {
            panic!("server did not become ready on port {}", port);
        }
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            break;
        }
        sleep(Duration::from_millis(10));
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
    req.push_str(&format!("Content-Length: {}\r\n\r\n", body_bytes.len()));
    stream.write_all(req.as_bytes())?;
    if !body_bytes.is_empty() {
        stream.write_all(body_bytes)?;
    }
    stream.flush()?;

    let mut resp = String::new();
    stream.read_to_string(&mut resp)?;
    let mut parts = resp.split("\r\n\r\n");
    let head = parts.next().unwrap_or("");
    let body = parts.next().unwrap_or("").to_string();

    let mut lines = head.split("\r\n");
    let status_line = lines.next().unwrap_or("");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .unwrap_or("0")
        .parse()
        .unwrap_or(0);

    let mut hdrs = HashMap::new();
    for l in lines {
        if let Some((k, v)) = l.split_once(": ") {
            hdrs.insert(k.to_string(), v.to_string());
        }
    }
    Ok((status, hdrs, body))
}

fn first_exam_version_id(port: u16, cookie: &str) -> String {
    let (st, _hdrs, body) =
        http_request(port, "GET", "/public/exams", Some(cookie), &[], None).unwrap();
    assert_eq!(st, 200);
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    v["exams"][0]["versions"][0]["exam_version_id"]
        .as_str()
        .unwrap()
        .to_string()
}

fn attempt_is_lockdown(db_path: &Path, attempt_id: &str) -> (String, Option<String>, Option<i64>) {
    let conn = rusqlite::Connection::open(db_path).unwrap();
    conn.query_row(
        "SELECT state, lockdown_reason, lockdown_at_ms FROM attempts WHERE attempt_id=?1",
        params![attempt_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .unwrap()
}

fn audit_has_action(db_path: &Path, attempt_id: &str, action: &str) -> bool {
    let conn = rusqlite::Connection::open(db_path).unwrap();
    let found: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM audit_log WHERE action=?1 AND entity_type='attempt' AND entity_id=?2 LIMIT 1",
            params![action, attempt_id],
            |r| r.get(0),
        )
        .optional()
        .unwrap();
    found.is_some()
}

#[test]
fn lockdown_triggered_without_heartbeat() {
    let tmp = mk_temp_dir();
    let port: u16 = 18181;
    let db_path = tmp.join("test.sqlite");
    let cfg_path = write_config(&tmp, port, &db_path);

    run_init(&cfg_path);
    let mut child = spawn_server(&cfg_path);
    wait_port(port);

    // login student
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
    assert_eq!(st, 200);
    let set_cookie = headers.get("Set-Cookie").expect("Set-Cookie missing");
    let cookie = set_cookie.split(';').next().unwrap().to_string();

    // preopen + ready
    let exam_version_id = first_exam_version_id(port, &cookie);

    let (st2, _h2, body2) = http_request(
        port,
        "POST",
        &format!("/exam/{}/preopen", exam_version_id),
        Some(&cookie),
        &[("Content-Type", "application/json")],
        Some(r#"{}"#),
    )
    .unwrap();
    assert_eq!(st2, 200);
    let pre: serde_json::Value = serde_json::from_str(&body2).unwrap();
    let attempt_id = pre["attempt_id"].as_str().unwrap().to_string();

    let ready_body = format!(r#"{{"attempt_id":"{}","client_now_ms":{}}}"#, attempt_id, 1);
    let (st3, _h3, body3) = http_request(
        port,
        "POST",
        &format!("/exam/{}/ready", exam_version_id),
        Some(&cookie),
        &[("Content-Type", "application/json")],
        Some(&ready_body),
    )
    .unwrap();
    assert_eq!(st3, 200);
    let ready: serde_json::Value = serde_json::from_str(&body3).unwrap();
    let writer_token = ready["writer_token"].as_str().unwrap();

    // No heartbeat; wait past continuous threshold.
    sleep(Duration::from_millis(80));

    // Mutating request should trigger lockdown (423) before any ACK.
    let autosave_body = format!(
        r#"{{"attempt_id":"{}","client_seq":1,"client_now_ms":1,"hmac_b64":"AA==","answers":[]}}"#,
        attempt_id
    );
    let (st4, _h4, body4) = http_request(
        port,
        "POST",
        &format!("/exam/{}/autosave", exam_version_id),
        Some(&cookie),
        &[
            ("Content-Type", "application/json"),
            ("X-Writer-Token", writer_token),
        ],
        Some(&autosave_body),
    )
    .unwrap();
    assert_eq!(st4, 423);
    let err: serde_json::Value = serde_json::from_str(&body4).unwrap();
    assert_eq!(err["error"]["code"].as_str().unwrap(), "locked_down");

    // Heartbeat is also refused while locked.
    let hb_body = format!(
        r#"{{"attempt_id":"{}","seq":1,"client_now_ms":1,"visible_q_index":0,"window_index":0,"violations_local":0,"payload_hash_b64":"AA==","hmac_b64":"AA=="}}"#,
        attempt_id
    );
    let (st5, _h5, body5) = http_request(
        port,
        "POST",
        &format!("/exam/{}/heartbeat", exam_version_id),
        Some(&cookie),
        &[
            ("Content-Type", "application/json"),
            ("X-Writer-Token", writer_token),
        ],
        Some(&hb_body),
    )
    .unwrap();
    assert_eq!(st5, 423);
    let err2: serde_json::Value = serde_json::from_str(&body5).unwrap();
    assert_eq!(err2["error"]["code"].as_str().unwrap(), "locked_down");

    // DB assertions
    let (state, reason, at_ms) = attempt_is_lockdown(&db_path, &attempt_id);
    assert_eq!(state, "LOCKDOWN");
    assert!(reason.is_some());
    assert!(at_ms.is_some());

    assert!(audit_has_action(&db_path, &attempt_id, "attempt_lockdown"));

    // cleanup
    let _ = child.kill();
    let _ = child.wait();
    let _ = fs::remove_dir_all(&tmp);
}
