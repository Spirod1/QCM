use rusqlite::params;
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
    PathBuf::from(env!("CARGO_BIN_EXE_qcm_server"))
}

fn mk_temp_dir() -> PathBuf {
    let mut d = std::env::temp_dir();
    let ns = format!("qcm_preview_test_{}", uuid::Uuid::new_v4());
    d.push(ns);
    fs::create_dir_all(&d).unwrap();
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
        .env(
            "MFA_ENC_KEY",
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
        )
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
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
    let mut req =
        format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n");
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

fn login_admin(port: u16) -> String {
    let (status, _h, body) = http_json(
        "POST",
        port,
        "/login",
        &[("X-Request-Id", &uuid::Uuid::new_v4().to_string())],
        Some(r#"{"username":"admin","password":"admin123!"}"#),
    );
    assert_eq!(status, 200, "admin login failed: {}", body);
    let v: Value = serde_json::from_str(&body).unwrap();
    v["token"].as_str().unwrap().to_string()
}

fn login_student(port: u16) -> String {
    let (status, _h, body) = http_json(
        "POST",
        port,
        "/login",
        &[("X-Request-Id", &uuid::Uuid::new_v4().to_string())],
        Some(r#"{"username":"student","password":"student123!"}"#),
    );
    assert_eq!(status, 200, "student login failed: {}", body);
    let v: Value = serde_json::from_str(&body).unwrap();
    v["token"].as_str().unwrap().to_string()
}

fn create_exam_version_with_questions(db_path: &Path) -> String {
    let conn = rusqlite::Connection::open(db_path).unwrap();
    let now = 1_700_000_000_000i64;

    // Get admin user ID
    let admin_user_id: i64 = conn
        .query_row(
            "SELECT user_id FROM users WHERE role='admin' LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();

    // Create the exam first (required by foreign key)
    let exam_id = "exam_test_1";
    conn.execute(
        "INSERT INTO exams(exam_id, title, duration_ms, question_order_random, draft_json, created_at_ms, updated_at_ms) 
         VALUES(?1, 'Test Exam', 3600000, 1, '{}', ?2, ?2)",
        params![exam_id, now],
    )
    .unwrap();

    let exam_version_id = format!("ev_test_{}", uuid::Uuid::new_v4());

    conn.execute(
        r#"INSERT INTO exam_versions(exam_version_id, exam_id, version_num, state, incident_mode, 
           title, duration_ms, question_order_random, window_size, score_visible_to_student, 
           created_at_ms, published_by_user_id)
           VALUES(?1, ?2, 1, 'PREOPEN', 0, 'Test Exam for Preview', 3600000, 1, 6, 0, ?3, ?4)"#,
        params![exam_version_id, exam_id, now, admin_user_id],
    )
    .unwrap();

    // Insert SCQ question
    let scq_choices = r#"[{"id":"scq_a","label":"Choice A"},{"id":"scq_b","label":"Choice B"},{"id":"scq_c","label":"Choice C"}]"#;
    let scq_answer = r#"{"scq_choice_id":"scq_b"}"#;
    let scq_tags = r#"["tag1","tag2"]"#;
    conn.execute(
        r#"INSERT INTO questions(question_id, exam_version_id, qtype, stem, choices_json, 
           answer_json, explanation, tags_json, weight_milli, position)
           VALUES(?1, ?2, 'SCQ', 'What is the correct answer?', ?3, ?4, 'Choice B is correct because...', ?5, 10000, 0)"#,
        params!["q_scq_1", &exam_version_id, scq_choices, scq_answer, scq_tags],
    )
    .unwrap();

    // Insert MCQ question
    let mcq_choices = r#"[{"id":"mcq_a","label":"Option A"},{"id":"mcq_b","label":"Option B"},{"id":"mcq_c","label":"Option C"},{"id":"mcq_d","label":"Option D"}]"#;
    let mcq_answer = r#"{"mcq_choice_ids":["mcq_a","mcq_c"]}"#;
    let mcq_tags = r#"["tag2","tag3"]"#;
    conn.execute(
        r#"INSERT INTO questions(question_id, exam_version_id, qtype, stem, choices_json, 
           answer_json, explanation, tags_json, weight_milli, position)
           VALUES(?1, ?2, 'MCQ', 'Select all that apply:', ?3, ?4, 'Options A and C are correct.', ?5, 15000, 1)"#,
        params!["q_mcq_1", &exam_version_id, mcq_choices, mcq_answer, mcq_tags],
    )
    .unwrap();

    // Insert TF question (without explanation)
    let tf_choices = r#"[{"id":"tf_true","label":"True"},{"id":"tf_false","label":"False"}]"#;
    let tf_answer = r#"{"tf_choice_id":"tf_true"}"#;
    let tf_tags = r#"["tag1"]"#;
    conn.execute(
        r#"INSERT INTO questions(question_id, exam_version_id, qtype, stem, choices_json, 
           answer_json, explanation, tags_json, weight_milli, position)
           VALUES(?1, ?2, 'TF', 'This statement is true.', ?3, ?4, NULL, ?5, 5000, 2)"#,
        params!["q_tf_1", &exam_version_id, tf_choices, tf_answer, tf_tags],
    )
    .unwrap();

    exam_version_id
}

#[test]
fn admin_preview_endpoint_returns_correct_data() {
    let dir = mk_temp_dir();
    let db_path = dir.join("db.sqlite");
    let port = 32100u16;

    let cfg_path = write_cfg(&dir, &db_path, port);
    init_db(&cfg_path);

    let exam_version_id = create_exam_version_with_questions(&db_path);

    let mut child = spawn_server(&cfg_path);
    wait_port(port);

    let admin_token = login_admin(port);

    // Test 1: Admin can access preview endpoint
    let (status, _h, body) = http_json(
        "GET",
        port,
        &format!("/admin/qcm/{}/preview", exam_version_id),
        &[
            ("Authorization", &format!("Bearer {}", admin_token)),
            ("X-Request-Id", &uuid::Uuid::new_v4().to_string()),
        ],
        None,
    );

    assert_eq!(status, 200, "preview request failed: {}", body);

    let preview: Value = serde_json::from_str(&body).expect("Failed to parse preview response");

    // Test 2: Verify basic metadata
    assert_eq!(preview["exam_version_id"], exam_version_id);
    assert_eq!(preview["title"], "Test Exam for Preview");
    assert_eq!(preview["duration_ms"], 3600000);
    assert_eq!(preview["preview_mode"], true);
    assert_eq!(preview["total_questions"], 3);

    // Test 3: Verify questions array exists and has correct count
    let questions = preview["questions"]
        .as_array()
        .expect("questions should be an array");
    assert_eq!(questions.len(), 3, "Should have 3 questions");

    // Test 4: Verify SCQ question structure
    let scq = &questions[0];
    assert_eq!(scq["qtype"], "SCQ");
    assert_eq!(scq["stem"], "What is the correct answer?");
    assert_eq!(scq["weight_milli"], 10000);

    let scq_choices = scq["choices"].as_array().expect("SCQ should have choices");
    assert_eq!(scq_choices.len(), 3);

    // Test 5: Verify correct answers are included (is_correct field)
    let correct_choice = scq_choices.iter().find(|c| c["is_correct"] == true);
    assert!(
        correct_choice.is_some(),
        "SCQ should have a correct choice marked"
    );
    assert_eq!(correct_choice.unwrap()["id"], "scq_b");
    assert_eq!(correct_choice.unwrap()["label"], "Choice B");

    // Verify incorrect choices are marked as false
    let incorrect_count = scq_choices
        .iter()
        .filter(|c| c["is_correct"] == false)
        .count();
    assert_eq!(incorrect_count, 2, "Should have 2 incorrect choices");

    // Test 6: Verify correct_answer field exists
    assert!(scq["correct_answer"]["choice_id"].is_string());
    assert_eq!(scq["correct_answer"]["choice_id"], "scq_b");

    // Test 7: Verify explanation is included
    assert_eq!(scq["explanation"], "Choice B is correct because...");

    // Test 8: Verify MCQ question with multiple correct answers
    let mcq = &questions[1];
    assert_eq!(mcq["qtype"], "MCQ");
    assert_eq!(mcq["stem"], "Select all that apply:");

    let mcq_choices = mcq["choices"].as_array().expect("MCQ should have choices");
    assert_eq!(mcq_choices.len(), 4);

    let mcq_correct_choices: Vec<_> = mcq_choices
        .iter()
        .filter(|c| c["is_correct"] == true)
        .collect();
    assert_eq!(
        mcq_correct_choices.len(),
        2,
        "MCQ should have 2 correct choices"
    );

    let correct_ids: Vec<String> = mcq_correct_choices
        .iter()
        .map(|c| c["id"].as_str().unwrap().to_string())
        .collect();
    assert!(correct_ids.contains(&"mcq_a".to_string()));
    assert!(correct_ids.contains(&"mcq_c".to_string()));

    // Test 9: Verify TF question
    let tf = &questions[2];
    assert_eq!(tf["qtype"], "TF");
    assert_eq!(tf["stem"], "This statement is true.");

    let tf_choices = tf["choices"].as_array().expect("TF should have choices");
    assert_eq!(tf_choices.len(), 2);

    let tf_correct = tf_choices.iter().find(|c| c["is_correct"] == true);
    assert!(tf_correct.is_some());
    assert_eq!(tf_correct.unwrap()["id"], "tf_true");

    // Test 10: Verify explanation can be null
    assert!(
        tf["explanation"].is_null(),
        "TF question should have null explanation"
    );

    // Test 11: Verify tags are included
    let scq_tags = scq["tags"].as_array().expect("Should have tags");
    assert_eq!(scq_tags.len(), 2);
    assert!(scq_tags.contains(&Value::String("tag1".to_string())));
    assert!(scq_tags.contains(&Value::String("tag2".to_string())));

    child.kill().unwrap();
}

#[test]
fn admin_preview_enforces_admin_access() {
    let dir = mk_temp_dir();
    let db_path = dir.join("db.sqlite");
    let port = 32101u16;

    let cfg_path = write_cfg(&dir, &db_path, port);
    init_db(&cfg_path);

    let exam_version_id = create_exam_version_with_questions(&db_path);

    let mut child = spawn_server(&cfg_path);
    wait_port(port);

    let student_token = login_student(port);

    // Test: Non-admin user gets 403
    let (status, _h, body) = http_json(
        "GET",
        port,
        &format!("/admin/qcm/{}/preview", exam_version_id),
        &[
            ("Authorization", &format!("Bearer {}", student_token)),
            ("X-Request-Id", &uuid::Uuid::new_v4().to_string()),
        ],
        None,
    );

    assert_eq!(
        status, 403,
        "Student should get 403 Forbidden, got: {}",
        body
    );

    child.kill().unwrap();
}

#[test]
fn admin_preview_returns_404_for_nonexistent_exam() {
    let dir = mk_temp_dir();
    let db_path = dir.join("db.sqlite");
    let port = 32102u16;

    let cfg_path = write_cfg(&dir, &db_path, port);
    init_db(&cfg_path);

    let mut child = spawn_server(&cfg_path);
    wait_port(port);

    let admin_token = login_admin(port);

    let nonexistent_id = "ev_nonexistent_12345";

    // Test: Non-existent exam version returns 404
    let (status, _h, _body) = http_json(
        "GET",
        port,
        &format!("/admin/qcm/{}/preview", nonexistent_id),
        &[
            ("Authorization", &format!("Bearer {}", admin_token)),
            ("X-Request-Id", &uuid::Uuid::new_v4().to_string()),
        ],
        None,
    );

    assert_eq!(
        status, 404,
        "Should return 404 for non-existent exam version"
    );

    child.kill().unwrap();
}
