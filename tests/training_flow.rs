
use rusqlite::params;
use serde_json::Value;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::fs;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

fn bin_path() -> PathBuf {
    // Cargo sets this env var for integration tests
    PathBuf::from(env!("CARGO_BIN_EXE_qcm_server"))
}

fn http_json(
    method: &str,
    port: u16,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<&str>,
) -> (u16, HashMap<String, String>, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();

    let body_bytes = body.unwrap_or("").as_bytes();
    let mut req = String::new();
    req.push_str(&format!("{method} {path} HTTP/1.1\r\n"));
    req.push_str(&format!("Host: 127.0.0.1:{port}\r\n"));
    req.push_str("Connection: close\r\n");
    req.push_str("Content-Type: application/json\r\n");
    req.push_str(&format!("Content-Length: {}\r\n", body_bytes.len()));
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str("\r\n");

    stream.write_all(req.as_bytes()).unwrap();
    if !body_bytes.is_empty() {
        stream.write_all(body_bytes).unwrap();
    }

    let mut resp = String::new();
    stream.read_to_string(&mut resp).unwrap();

    let (head, body) = resp.split_once("\r\n\r\n").unwrap_or((&resp, ""));
    let mut lines = head.lines();
    let status_line = lines.next().unwrap_or("");
    let status: u16 = status_line.split_whitespace().nth(1).unwrap_or("0").parse().unwrap_or(0);

    let mut hmap = HashMap::new();
    for l in lines {
        if let Some((k, v)) = l.split_once(":") {
            hmap.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    (status, hmap, body.to_string())
}

fn wait_ready(port: u16) {
    let start = Instant::now();
    loop {
        let (status, _h, _b) = http_json("GET", port, "/readyz", &[], None);
        if status == 200 {
            return;
        }
        if start.elapsed() > Duration::from_secs(5) {
            panic!("server not ready");
        }
        sleep(Duration::from_millis(20));
    }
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
        .arg(\"--config\")
        .arg(cfg_path)
        .arg(\"serve\")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}


fn login_student(port: u16) -> String {
    let rid = uuid::Uuid::new_v4().to_string();
    let (status, _h, body) = http_json(
        "POST",
        port,
        "/login",
        &[("X-Request-Id", &rid)],
        Some(r#"{"username":"student","password":"student123!"}"#),
    );
    assert_eq!(status, 200, "login failed: {}", body);
    let v: Value = serde_json::from_str(&body).unwrap();
    v["token"].as_str().unwrap().to_string()
}

#[test]
fn training_flow_end_to_end() {
    let dir_path = std::env::temp_dir().join(format!("qcm_training_flow_{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&dir_path).unwrap();
    let db_path = dir_path.join("qcm.sqlite");
    let port = 31111u16;

    let cfg_path = write_cfg(&dir_path, &db_path, port);
    init_db(&cfg_path);

    let mut child = spawn_server(&cfg_path);
    wait_ready(port);

    // Seed deck + questions via DB
    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        let now = 1_700_000_000_000i64;
        conn.execute(
            "INSERT INTO training_decks(deck_id,title,created_at_ms) VALUES (?1,?2,?3)",
            params!["deck1", "Deck 1", now],
        )
        .unwrap();

        let q1_choices = serde_json::to_string(&vec!["A", "B", "C"]).unwrap();
        let q2_choices = serde_json::to_string(&vec!["D", "E", "F"]).unwrap();
        let q3_choices = serde_json::to_string(&vec!["G", "H", "I"]).unwrap();

        conn.execute(
            "INSERT INTO training_questions(question_id,deck_id,prompt,choices_json,correct_json,explanation) VALUES (?1,?2,?3,?4,?5,?6)",
            params!["q1", "deck1", "Q1?", q1_choices, r#"{"type":"single","idx":1}"#, "Explication Q1"],
        ).unwrap();
        conn.execute(
            "INSERT INTO training_questions(question_id,deck_id,prompt,choices_json,correct_json,explanation) VALUES (?1,?2,?3,?4,?5,?6)",
            params!["q2", "deck1", "Q2?", q2_choices, r#"{"type":"single","idx":0}"#, "Explication Q2"],
        ).unwrap();
        conn.execute(
            "INSERT INTO training_questions(question_id,deck_id,prompt,choices_json,correct_json,explanation) VALUES (?1,?2,?3,?4,?5,?6)",
            params!["q3", "deck1", "Q3?", q3_choices, r#"{"type":"single","idx":2}"#, "Explication Q3"],
        ).unwrap();
    }

    let token = login_student(port);
    let auth = format!("Bearer {}", token);

    // start session all
    let rid = uuid::Uuid::new_v4().to_string();
    let (status, _h, body) = http_json(
        "POST",
        port,
        "/training/start",
        &[("Authorization", &auth), ("X-Request-Id", &rid)],
        Some(r#"{"deck_id":"deck1","mode":"all"}"#),
    );
    assert_eq!(status, 200, body);
    let v: Value = serde_json::from_str(&body).unwrap();
    let session_id = v["session_id"].as_str().unwrap().to_string();
    let order = v["order"].as_array().unwrap();
    assert_eq!(order.len(), 3);

    let qid0 = order[0].as_str().unwrap();

    // get question: must not include correct/explanation
    let (status, _h, body) = http_json(
        "GET",
        port,
        &format!(
            "/training/question?session_id={}&question_id={}",
            session_id.clone(),
            qid0.to_string()
        ),
        &[("Authorization", &auth)],
        None,
    );
    assert_eq!(status, 200, body);
    let q: Value = serde_json::from_str(&body).unwrap();
    assert!(q.get("correct").is_none(), "must not leak correct");
    assert!(q.get("explanation").is_none(), "must not leak explanation");

    // answer wrong => must return explanation
    let rid = uuid::Uuid::new_v4().to_string();
    let (status, _h, body) = http_json(
        "POST",
        port,
        "/training/answer",
        &[("Authorization", &auth), ("X-Request-Id", &rid)],
        Some(&format!(
            r#"{{"session_id":"{sid}","question_id":"{qid}","answer":{{"type":"single","idx":0}}}}"#,
            sid = session_id,
            qid = qid0
        )),
    );
    assert_eq!(status, 200, body);
    let a: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(a["is_correct"].as_bool().unwrap(), false);
    assert!(a["explanation"].as_str().unwrap().len() >= 1);

    // start session mistakes => should contain the wrong question
    let rid = uuid::Uuid::new_v4().to_string();
    let (status, _h, body) = http_json(
        "POST",
        port,
        "/training/start",
        &[("Authorization", &auth), ("X-Request-Id", &rid)],
        Some(r#"{"deck_id":"deck1","mode":"mistakes"}"#),
    );
    assert_eq!(status, 200, body);
    let v2: Value = serde_json::from_str(&body).unwrap();
    let session2 = v2["session_id"].as_str().unwrap().to_string();
    let order2 = v2["order"].as_array().unwrap();
    assert!(order2.iter().any(|x| x.as_str().unwrap() == qid0));

    // answer correct in mistakes => mistakes_remaining decreases (removal rule)
    let rid = uuid::Uuid::new_v4().to_string();
    let (status, _h, body) = http_json(
        "POST",
        port,
        "/training/answer",
        &[("Authorization", &auth), ("X-Request-Id", &rid)],
        Some(&format!(
            r#"{{"session_id":"{sid}","question_id":"{qid}","answer":{{"type":"single","idx":1}}}}"#,
            sid = session2,
            qid = qid0
        )),
    );
    assert_eq!(status, 200, body);
    let a2: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(a2["is_correct"].as_bool().unwrap(), true);
    assert_eq!(a2["mistakes_remaining"].as_i64().unwrap(), 0);

    let _ = child.kill();
    let _ = fs::remove_dir_all(&dir_path);
}
