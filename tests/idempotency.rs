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
    PathBuf::from(
        std::env::var("CARGO_BIN_EXE_qcm_server").expect("CARGO_BIN_EXE_qcm_server not set"),
    )
}

fn mk_temp_dir() -> PathBuf {
    let mut d = std::env::temp_dir();
    let ns = format!("qcm_idemp_test_{}", uuid::Uuid::new_v4());
    d.push(ns);
    fs::create_dir_all(&d).unwrap();
    // copy public dir into temp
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

fn write_cfg(dir: &Path, db_path: &Path, port: u16) -> PathBuf {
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
    for (k, v) in headers {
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
        &[("X-Request-Id", &uuid::Uuid::new_v4().to_string())],
        Some(r#"{"username":"student","password":"student123!"}"#),
    );
    assert_eq!(status, 200, "login failed: {}", body);
    let v: Value = serde_json::from_str(&body).unwrap();
    v["token"].as_str().unwrap().to_string()
}

fn ensure_one_question(db_path: &Path) -> String {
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

    if count >= 1 {
        return ev_id;
    }
    let qid = "q_idemp_0";
    let choices = r#"[{"id":"a","label":"A"},{"id":"b","label":"B"}]"#;
    let ans = r#"{"correct_ids":["a"]}"#;
    let tags = r#"["t1"]"#;
    conn.execute(
        "INSERT INTO questions(question_id,exam_version_id,qtype,stem,choices_json,answer_json,explanation,tags_json,weight_milli,position)
         VALUES(?1,?2,'SCQ',?3,?4,?5,NULL,?6,1000,0)",
        params![qid, &ev_id, "Question 1", choices, ans, tags],
    )
    .unwrap();
    ev_id
}

fn b64_decode(s: &str) -> Vec<u8> {
    base64::Engine::decode(&base64::engine::general_purpose::STANDARD, s).unwrap()
}

fn b64_encode(b: &[u8]) -> String {
    base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b)
}

fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    const BLOCK: usize = 64;

    let mut k0 = [0u8; BLOCK];
    if key.len() > BLOCK {
        let mut h = Sha256::new();
        h.update(key);
        let d = h.finalize();
        k0[..32].copy_from_slice(&d[..32]);
    } else {
        k0[..key.len()].copy_from_slice(key);
    }

    let mut o_key_pad = [0u8; BLOCK];
    let mut i_key_pad = [0u8; BLOCK];
    for i in 0..BLOCK {
        o_key_pad[i] = k0[i] ^ 0x5c;
        i_key_pad[i] = k0[i] ^ 0x36;
    }

    let mut inner = Sha256::new();
    inner.update(&i_key_pad);
    inner.update(msg);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(&o_key_pad);
    outer.update(&inner_hash);

    let out = outer.finalize();
    let mut r = [0u8; 32];
    r.copy_from_slice(&out[..32]);
    r
}

#[test]
fn idempotency_submit_exactly_once_after_ack() {
    let dir = mk_temp_dir();
    let db_path = dir.join("db.sqlite");
    let port = 31910u16;

    let cfg_path = write_cfg(&dir, &db_path, port);
    init_db(&cfg_path);

    let ev_id = ensure_one_question(&db_path);

    let mut child = spawn_server(&cfg_path);
    wait_port(port);

    let token = login_student(port);

    // preopen
    let (st_pre, _h_pre, b_pre) = http_json(
        "POST",
        port,
        &format!("/exam/{}/preopen", ev_id),
        &[
            ("Authorization", &format!("Bearer {}", token)),
            ("X-Request-Id", &uuid::Uuid::new_v4().to_string()),
        ],
        Some(r#"{"device_id":"dev1"}"#),
    );
    assert_eq!(st_pre, 200, "preopen failed: {}", b_pre);
    let v_pre: Value = serde_json::from_str(&b_pre).unwrap();
    let attempt_id = v_pre["attempt_id"].as_str().unwrap().to_string();

    // ready
    let body_ready = serde_json::json!({"attempt_id": attempt_id, "client_now_ms": 0}).to_string();
    let (st_ready, _h_ready, b_ready) = http_json(
        "POST",
        port,
        &format!("/exam/{}/ready", ev_id),
        &[
            ("Authorization", &format!("Bearer {}", token)),
            ("X-Request-Id", &uuid::Uuid::new_v4().to_string()),
        ],
        {
            let body_ready =
                serde_json::json!({"attempt_id": attempt_id, "client_now_ms": 0}).to_string();
            Some(body_ready.as_str())
        },
    );
    assert_eq!(st_ready, 200, "ready failed: {}", b_ready);
    let v_ready: Value = serde_json::from_str(&b_ready).unwrap();
    let writer = v_ready["writer_token"].as_str().unwrap().to_string();
    let hb_secret_b64 = v_ready["heartbeat_secret_b64"]
        .as_str()
        .unwrap()
        .to_string();
    let hb_secret = b64_decode(&hb_secret_b64);

    // Build autosave A
    let rid = uuid::Uuid::new_v4().to_string();
    let client_seq = 1u64;
    let client_now_ms = 1i64;
    let answers = serde_json::json!([{"question_index":0,"answer":{"kind":"SCQ","choice_id":"a"}}]);
    let msg = format!("{}|{}|{}|{}", attempt_id, client_seq, client_now_ms, 1);
    let sig = hmac_sha256(&hb_secret, msg.as_bytes());
    let hmac_b64 = b64_encode(&sig);

    let body_a = serde_json::json!({
        "attempt_id": attempt_id,
        "client_seq": client_seq,
        "client_now_ms": client_now_ms,
        "hmac_b64": hmac_b64,
        "answers": answers
    })
    .to_string();

    // A1
    let (st1, _h1, b1) = http_json(
        "POST",
        port,
        &format!("/exam/{}/autosave", ev_id),
        &[
            ("Authorization", &format!("Bearer {}", token)),
            ("X-Writer-Token", &writer),
            ("X-Request-Id", &rid),
        ],
        Some(&body_a),
    );
    assert_eq!(st1, 200, "autosave A1 failed: {}", b1);

    // DB snapshot after first
    let conn = rusqlite::Connection::open(&db_path).unwrap();
    let (ans_json_1, updated_ms_1): (String, i64) = conn
        .query_row(
            "SELECT answer_json, updated_at_ms FROM attempt_answers WHERE attempt_id=?1 AND question_index=0",
            params![&attempt_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();

    // A2 same request_id should return same response and NOT rewrite
    let (st2, _h2, b2) = http_json(
        "POST",
        port,
        &format!("/exam/{}/autosave", ev_id),
        &[
            ("Authorization", &format!("Bearer {}", token)),
            ("X-Writer-Token", &writer),
            ("X-Request-Id", &rid),
        ],
        Some(&body_a),
    );
    assert_eq!(st2, 200, "autosave A2 failed: {}", b2);
    assert_eq!(b1, b2, "idempotent response must be identical");

    let (ans_json_2, updated_ms_2): (String, i64) = conn
        .query_row(
            "SELECT answer_json, updated_at_ms FROM attempt_answers WHERE attempt_id=?1 AND question_index=0",
            params![&attempt_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(ans_json_1, ans_json_2);
    assert_eq!(updated_ms_1, updated_ms_2, "second call must not rewrite");

    // idempotency row present
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM idempotency WHERE attempt_id=?1 AND request_id=?2",
            params![&attempt_id, &rid],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 1);

    // Test B: same request_id but different payload (B) returns cached A, DB unchanged
    let body_b = body_a.replace("\"choice_id\":\"a\"", "\"choice_id\":\"b\"");
    let (st3, _h3, b3) = http_json(
        "POST",
        port,
        &format!("/exam/{}/autosave", ev_id),
        &[
            ("Authorization", &format!("Bearer {}", token)),
            ("X-Writer-Token", &writer),
            ("X-Request-Id", &rid),
        ],
        Some(&body_b),
    );
    assert_eq!(st3, 200);
    assert_eq!(
        b1, b3,
        "cached response must be returned even with different payload"
    );

    let (ans_json_3, updated_ms_3): (String, i64) = conn
        .query_row(
            "SELECT answer_json, updated_at_ms FROM attempt_answers WHERE attempt_id=?1 AND question_index=0",
            params![&attempt_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(ans_json_1, ans_json_3);
    assert_eq!(updated_ms_1, updated_ms_3);

    // Test C: missing X-Request-Id => 400 bad_request
    let rid2 = uuid::Uuid::new_v4().to_string();
    let msg2 = format!("{}|{}|{}|{}", attempt_id, 2u64, client_now_ms, 1);
    let sig2 = hmac_sha256(&hb_secret, msg2.as_bytes());
    let body_c = serde_json::json!({
        "attempt_id": attempt_id,
        "client_seq": 2,
        "client_now_ms": client_now_ms,
        "hmac_b64": b64_encode(&sig2),
        "answers": answers
    })
    .to_string();

    let (st4, _h4, b4) = http_json(
        "POST",
        port,
        &format!("/exam/{}/autosave", ev_id),
        &[
            ("Authorization", &format!("Bearer {}", token)),
            ("X-Writer-Token", &writer),
            // intentionally missing X-Request-Id
            ("X-Dummy", &rid2),
        ],
        Some(&body_c),
    );
    assert_eq!(st4, 400, "missing request id must be 400: {}", b4);

    // cleanup
    let _ = child.kill();
    let _ = child.wait();
    let _ = fs::remove_dir_all(&dir);
}
