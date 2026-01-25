
use rusqlite::{params, OptionalExtension};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

fn bin_path() -> PathBuf {
    PathBuf::from(std::env::var("CARGO_BIN_EXE_qcm_server").expect("CARGO_BIN_EXE_qcm_server not set"))
}

fn mk_temp_dir() -> PathBuf {
    let mut d = std::env::temp_dir();
    let ns = format!("qcm_unlock_test_{}", uuid::Uuid::new_v4());
    d.push(ns);
    fs::create_dir_all(&d).unwrap();
    // copy public dir into temp so server can serve static if needed
    let src_public = Path::new("public");
    let dst_public = d.join("public");
    let _ = fs::create_dir_all(&dst_public);
    for entry in fs::read_dir(src_public).unwrap() {
        let e = entry.unwrap();
        let p = e.path();
        if p.is_file() {
            fs::copy(&p, dst_public.join(p.file_name().unwrap())).unwrap();
        }
    }
    d
}

fn write_cfg(dir: &Path, db_path: &Path, port: u16, window_size: u32) -> PathBuf {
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
window_size = {window_size}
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
        window_size = window_size,
        data_dir = dir.join("data").display(),
        freeze_path = dir.join("freeze").display(),
        training_dir = dir.join("training_public").display(),
    );
    let cfg_path = dir.join("config.toml");
    fs::write(&cfg_path, cfg).unwrap();
    cfg_path
}

fn init_db(cfg_path: &Path) {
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

fn http_json(
    method: &str,
    port: u16,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<&str>,
) -> (u16, HashMap<String, String>, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let body_s = body.unwrap_or("");
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n",
        method = method,
        path = path,
        port = port
    );
        let mut hdrs: Vec<(&str, String)> = Vec::new();
    let mut has_rid = false;
    for (k, v) in hdrs.iter() {
        if k.eq_ignore_ascii_case("X-Request-Id") { has_rid = true; }
        hdrs.push((k, v.to_string()));
    }
    if method == "POST" && !has_rid {
        hdrs.push(("X-Request-Id", uuid::Uuid::new_v4().to_string()));
    }
for (k, v) in hdrs.iter() {
        req.push_str(&format!("{}: {}\r\n", k, v));
    }
    if method == "POST" {
        req.push_str("Content-Type: application/json\r\n");
        req.push_str(&format!("Content-Length: {}\r\n", body_s.len()));
    }
    req.push_str("\r\n");
    req.push_str(body_s);
    stream.write_all(req.as_bytes()).unwrap();

    let mut resp = String::new();
    stream.read_to_string(&mut resp).unwrap();

    let mut parts = resp.split("\r\n\r\n");
    let head = parts.next().unwrap_or("");
    let body = parts.next().unwrap_or("").to_string();
    let mut head_lines = head.lines();
    let status_line = head_lines.next().unwrap_or("HTTP/1.1 000");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .unwrap_or("000")
        .parse()
        .unwrap_or(0);

    let mut hmap = HashMap::new();
    for l in head_lines {
        if let Some((k, v)) = l.split_once(":") {
            hmap.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    (status, hmap, body)
}

fn login_student(port: u16) -> String {
    let (status, _h, body) = http_json(
        "POST",
        port,
        "/login",
        &[],
        Some(r#"{"username":"student","password":"student123!"}"#),
    );
    assert_eq!(status, 200, "login failed: {}", body);
    let v: Value = serde_json::from_str(&body).unwrap();
    v["token"].as_str().unwrap().to_string()
}

fn ensure_30_questions(db_path: &Path) -> String {
    let conn = rusqlite::Connection::open(db_path).unwrap();
    let ev_id: String = conn
        .query_row(
            "SELECT exam_version_id FROM exam_versions ORDER BY created_at_ms DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();

    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM questions WHERE exam_version_id=?1",
            params![&ev_id],
            |r| r.get(0),
        )
        .unwrap();

    if count >= 30 {
        return ev_id;
    }

    // Insert dummy questions up to 30.
    for i in count..30 {
        let qid = format!("q_test_{}", i);
        let choices = r#"[{"id":"a","label":"A"},{"id":"b","label":"B"},{"id":"c","label":"C"}]"#;
        let ans = r#"{"correct_ids":["a"]}"#;
        let tags = r#"["t1"]"#;
        conn.execute(
            "INSERT INTO questions(question_id,exam_version_id,qtype,stem,choices_json,answer_json,explanation,tags_json,weight_milli,position)
             VALUES(?1,?2,'SCQ',?3,?4,?5,NULL,?6,1000,?7)",
            params![qid, &ev_id, format!("Question {}", i + 1), choices, ans, tags, i],
        )
        .unwrap();
    }
    ev_id
}

#[test]
fn unlock_window_invariants_and_item_gate_and_audit() {
    let dir = mk_temp_dir();
    let db_path = dir.join("db.sqlite");
    let port = 31850u16;

    let cfg_path = write_cfg(&dir, &db_path, port, 6);
    init_db(&cfg_path);

    // Ensure total_questions=30 for deterministic window math
    let ev_id = ensure_30_questions(&db_path);

    let mut child = spawn_server(&cfg_path);
    wait_port(port);

    let token = login_student(port);

    // preopen
    let (st_pre, _h_pre, b_pre) = http_json(
        "POST",
        port,
        &format!("/exam/{}/preopen", ev_id),
        &[("Authorization", &format!("Bearer {}", token))],
        Some(r#"{"device_id":"dev1"}"#),
    );
    assert_eq!(st_pre, 200, "preopen failed: {}", b_pre);
    let v_pre: Value = serde_json::from_str(&b_pre).unwrap();
    let attempt_id = v_pre["attempt_id"].as_str().unwrap().to_string();

    // ready
    let (st_ready, _h_ready, b_ready) = http_json(
        "POST",
        port,
        &format!("/exam/{}/ready", ev_id),
        &[("Authorization", &format!("Bearer {}", token))],
        Some(r#"{"attempt_id":"dummy","client_now_ms":0}"#.replace("dummy", &attempt_id).as_str()),
    );
    assert_eq!(st_ready, 200, "ready failed: {}", b_ready);
    let v_ready: Value = serde_json::from_str(&b_ready).unwrap();
    let writer = v_ready["writer_token"].as_str().unwrap().to_string();

    // Test A progression + window bound check at idx=12 => [7..12] with N=6
    for i in 0..=3 {
        let (st, _h, b) = http_json(
            "POST",
            port,
            &format!("/exam/{}/unlock_window", ev_id),
            &[
                ("Authorization", &format!("Bearer {}", token)),
                ("X-Writer-Token", &writer),
            ],
            Some(
                serde_json::json!({"attempt_id": attempt_id, "want_idx": i})
                    .to_string()
                    .as_str(),
            ),
        );
        assert_eq!(st, 200, "unlock {} failed: {}", i, b);
    }

    // Test B: no skip (max_progress=3, want=10) => 409 state_conflict
    let (st_skip, _h_skip, b_skip) = http_json(
        "POST",
        port,
        &format!("/exam/{}/unlock_window", ev_id),
        &[
            ("Authorization", &format!("Bearer {}", token)),
            ("X-Writer-Token", &writer),
        ],
        Some(serde_json::json!({"attempt_id": attempt_id, "want_idx": 10}).to_string().as_str()),
    );
    assert_eq!(st_skip, 409, "skip must be rejected: {}", b_skip);
    let v_skip: Value = serde_json::from_str(&b_skip).unwrap();
    assert_eq!(v_skip["error"]["code"].as_str().unwrap(), "state_conflict");

    // Continue sequentially to 12
    let mut last_unlock: Value = Value::Null;
    for i in 4..=12 {
        let (st, _h, b) = http_json(
            "POST",
            port,
            &format!("/exam/{}/unlock_window", ev_id),
            &[
                ("Authorization", &format!("Bearer {}", token)),
                ("X-Writer-Token", &writer),
            ],
            Some(
                serde_json::json!({"attempt_id": attempt_id, "want_idx": i})
                    .to_string()
                    .as_str(),
            ),
        );
        assert_eq!(st, 200, "unlock {} failed: {}", i, b);
        last_unlock = serde_json::from_str(&b).unwrap();
    }

    assert_eq!(last_unlock["window"]["from"].as_i64().unwrap(), 7);
    assert_eq!(last_unlock["window"]["to"].as_i64().unwrap(), 12);
    assert_eq!(last_unlock["window"]["n"].as_i64().unwrap(), 6);

    // DB fields verify
    let conn = rusqlite::Connection::open(&db_path).unwrap();
    let (from_db, to_db, max_db): (i64, i64, i64) = conn
        .query_row(
            "SELECT unlocked_from_idx, unlocked_to_idx, max_progress_idx FROM attempts WHERE attempt_id=?1",
            params![&attempt_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(from_db, 7);
    assert_eq!(to_db, 12);
    assert_eq!(max_db, 12);

    // Test C: item endpoint forbidden outside window
    let (st_item6, _h_item6, _b_item6) = http_json(
        "GET",
        port,
        &format!("/exam/{}/item?idx=6", ev_id),
        &[
            ("Authorization", &format!("Bearer {}", token)),
            ("X-Writer-Token", &writer),
        ],
        None,
    );
    assert_eq!(st_item6, 403);

    let (st_item7, _h_item7, b_item7) = http_json(
        "GET",
        port,
        &format!("/exam/{}/item?idx=7", ev_id),
        &[
            ("Authorization", &format!("Bearer {}", token)),
            ("X-Writer-Token", &writer),
        ],
        None,
    );
    assert_eq!(st_item7, 200, "item 7 must be allowed: {}", b_item7);

    // Test D: audit event present with grant_id
    let grant_id = last_unlock["unlock"]["grant_id"].as_str().unwrap();
    let audit_found: Option<i64> = conn
        .query_row(
            "SELECT seq FROM audit_log WHERE action='unlock_window_granted' AND entity_id=?1 AND data_json LIKE ?2 ORDER BY seq DESC LIMIT 1",
            params![&attempt_id, format!("%{}%", grant_id)],
            |r| r.get(0),
        )
        .optional()
        .unwrap();
    assert!(audit_found.is_some(), "unlock_window_granted audit not found");

    // cleanup
    let _ = child.kill();
    let _ = child.wait();
    let _ = fs::remove_dir_all(&dir);
}
