#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

/// NOTE: No high-cardinality labels are allowed. All labels here are low-cardinality and stable.
const HTTP_BUCKETS: [f64; 11] = [
    0.005, 0.01, 0.02, 0.03, 0.05, 0.08, 0.12, 0.18, 0.22, 0.5, 1.0,
];
const DB_BUCKETS: [f64; 10] = [0.001, 0.002, 0.005, 0.01, 0.02, 0.03, 0.05, 0.08, 0.12, 0.2];

const LOCKDOWN_REASONS: [&'static str; 2] = ["offline_continuous", "offline_budget"];
const IDEMPOTENCY_ROUTES: [&'static str; 5] = [
    "/exam/heartbeat",
    "/exam/unlock_window",
    "/exam/autosave",
    "/exam/submit",
    "/exam/seal",
];
const SUBMIT_RESULTS: [&'static str; 3] = ["ok", "replayed", "rejected"];
const DB_KINDS: [&'static str; 7] = [
    "autosave",
    "submit",
    "unlock",
    "heartbeat",
    "seal",
    "audit",
    "idempotency",
];
const DB_OUTCOMES: [&'static str; 2] = ["ok", "err"];

// ---------------- Autosave group-commit metrics (Step26c) ----------------
//
// NOTE: No high-cardinality labels. These are global series.

const AUTOSAVE_GC_BATCH_SIZE_BUCKETS: [f64; 9] =
    [1.0, 2.0, 5.0, 10.0, 25.0, 50.0, 100.0, 150.0, 200.0];
// Milliseconds buckets for the group-commit transaction.
const AUTOSAVE_GC_BATCH_TX_MS_BUCKETS: [f64; 10] =
    [1.0, 2.0, 5.0, 10.0, 15.0, 25.0, 50.0, 100.0, 200.0, 500.0];

static AUTOSAVE_GC_ENQUEUED_TOTAL: AtomicU64 = AtomicU64::new(0);
static AUTOSAVE_GC_REJECTED_FULL_TOTAL: AtomicU64 = AtomicU64::new(0);
static AUTOSAVE_GC_BATCHES_TOTAL: AtomicU64 = AtomicU64::new(0);

static AUTOSAVE_GC_BATCH_SIZE: OnceLock<Mutex<Histogram>> = OnceLock::new();
static AUTOSAVE_GC_BATCH_TX_MS: OnceLock<Mutex<Histogram>> = OnceLock::new();

static AUTOSAVE_GC_QUEUE_DEPTH: OnceLock<std::sync::atomic::AtomicI64> = OnceLock::new();

// ---------------- Overload / degraded-mode metrics (Step29) ----------------

static OVERLOAD_DEGRADED_STATE: AtomicU64 = AtomicU64::new(0);
static OVERLOAD_REJECTED_NONCRITICAL_TOTAL: AtomicU64 = AtomicU64::new(0);

fn autosave_gc_batch_size() -> &'static Mutex<Histogram> {
    AUTOSAVE_GC_BATCH_SIZE
        .get_or_init(|| Mutex::new(Histogram::new(AUTOSAVE_GC_BATCH_SIZE_BUCKETS.len())))
}
fn autosave_gc_batch_tx_ms() -> &'static Mutex<Histogram> {
    AUTOSAVE_GC_BATCH_TX_MS
        .get_or_init(|| Mutex::new(Histogram::new(AUTOSAVE_GC_BATCH_TX_MS_BUCKETS.len())))
}
fn autosave_gc_queue_depth() -> &'static std::sync::atomic::AtomicI64 {
    AUTOSAVE_GC_QUEUE_DEPTH.get_or_init(|| std::sync::atomic::AtomicI64::new(0))
}

/// Increment an autosave group-commit counter by name.
/// Supported names:
/// - "enqueued_total"
/// - "rejected_full_total"
/// - "batches_total"
pub fn inc_autosave_gc(name: &str) {
    match name {
        "enqueued_total" => {
            AUTOSAVE_GC_ENQUEUED_TOTAL.fetch_add(1, Ordering::Relaxed);
        }
        "rejected_full_total" => {
            AUTOSAVE_GC_REJECTED_FULL_TOTAL.fetch_add(1, Ordering::Relaxed);
        }
        "batches_total" => {
            AUTOSAVE_GC_BATCHES_TOTAL.fetch_add(1, Ordering::Relaxed);
        }
        _ => {}
    }
}

/// Observe an autosave group-commit histogram by name.
/// Supported names:
/// - "batch_size" (count)
/// - "batch_tx_ms" (milliseconds)
pub fn observe_autosave_gc(name: &str, value: u64) {
    match name {
        "batch_size" => {
            let mut g = autosave_gc_batch_size().lock().unwrap();
            g.observe(&AUTOSAVE_GC_BATCH_SIZE_BUCKETS, value as f64);
        }
        "batch_tx_ms" => {
            let mut g = autosave_gc_batch_tx_ms().lock().unwrap();
            g.observe(&AUTOSAVE_GC_BATCH_TX_MS_BUCKETS, value as f64);
        }
        _ => {}
    }
}

/// Set an autosave group-commit gauge by name.
/// Supported names:
/// - "queue_depth"
pub fn set_autosave_gc_gauge(name: &str, v: i64) {
    if name == "queue_depth" {
        autosave_gc_queue_depth().store(v, std::sync::atomic::Ordering::Relaxed);
    }
}

#[derive(Default, Clone)]
struct Histogram {
    /// counts per bucket boundary (<= bucket[i])
    buckets: Vec<u64>,
    sum: f64,
    count: u64,
}

impl Histogram {
    fn new(n: usize) -> Self {
        Self {
            buckets: vec![0u64; n],
            sum: 0.0,
            count: 0,
        }
    }

    fn observe(&mut self, bounds: &[f64], v: f64) {
        self.sum += v;
        self.count += 1;
        for (i, b) in bounds.iter().enumerate() {
            if v <= *b {
                self.buckets[i] += 1;
            }
        }
    }
}

// ---------------- HTTP middleware metrics ----------------

static HTTP_REQS_TOTAL: OnceLock<Mutex<HashMap<(&'static str, &'static str, &'static str), u64>>> =
    OnceLock::new();
static HTTP_REQ_DUR: OnceLock<Mutex<HashMap<(&'static str, &'static str), Histogram>>> =
    OnceLock::new();

fn http_reqs_total() -> &'static Mutex<HashMap<(&'static str, &'static str, &'static str), u64>> {
    HTTP_REQS_TOTAL.get_or_init(|| Mutex::new(HashMap::new()))
}
fn http_req_dur() -> &'static Mutex<HashMap<(&'static str, &'static str), Histogram>> {
    HTTP_REQ_DUR.get_or_init(|| Mutex::new(HashMap::new()))
}

// Overload metrics (Step29)
pub fn set_overload_degraded_state(on: bool) {
    OVERLOAD_DEGRADED_STATE.store(if on { 1 } else { 0 }, Ordering::Relaxed);
}

pub fn inc_overload_rejected_noncritical_total() {
    OVERLOAD_REJECTED_NONCRITICAL_TOTAL.fetch_add(1, Ordering::Relaxed);
}

pub fn inc_http_request(method: &'static str, route: &'static str, status_class: &'static str) {
    let mut g = http_reqs_total().lock().unwrap();
    *g.entry((method, route, status_class)).or_insert(0) += 1;
}

pub fn observe_http_request_duration(method: &'static str, route: &'static str, seconds: f64) {
    let mut g = http_req_dur().lock().unwrap();
    let h = g
        .entry((method, route))
        .or_insert_with(|| Histogram::new(HTTP_BUCKETS.len()));
    h.observe(&HTTP_BUCKETS, seconds);
}

// ---------------- Exam / core metrics ----------------

static EXAM_LOCKDOWN_TOTAL: OnceLock<Mutex<HashMap<&'static str, u64>>> = OnceLock::new();
static IDEMPOTENCY_HITS_TOTAL: OnceLock<Mutex<HashMap<&'static str, u64>>> = OnceLock::new();
static SUBMIT_TOTAL: OnceLock<Mutex<HashMap<&'static str, u64>>> = OnceLock::new();
static DB_TX_TOTAL: OnceLock<Mutex<HashMap<(&'static str, &'static str), u64>>> = OnceLock::new();
static DB_TX_DUR: OnceLock<Mutex<HashMap<&'static str, Histogram>>> = OnceLock::new();

static UNLOCK_GRANTS_TOTAL: AtomicU64 = AtomicU64::new(0);

fn lockdown_total() -> &'static Mutex<HashMap<&'static str, u64>> {
    EXAM_LOCKDOWN_TOTAL.get_or_init(|| Mutex::new(HashMap::new()))
}
fn idempo_hits_total() -> &'static Mutex<HashMap<&'static str, u64>> {
    IDEMPOTENCY_HITS_TOTAL.get_or_init(|| Mutex::new(HashMap::new()))
}
fn submit_total() -> &'static Mutex<HashMap<&'static str, u64>> {
    SUBMIT_TOTAL.get_or_init(|| Mutex::new(HashMap::new()))
}
fn db_tx_total() -> &'static Mutex<HashMap<(&'static str, &'static str), u64>> {
    DB_TX_TOTAL.get_or_init(|| Mutex::new(HashMap::new()))
}
fn db_tx_dur() -> &'static Mutex<HashMap<&'static str, Histogram>> {
    DB_TX_DUR.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn inc_exam_lockdown(reason: &'static str) {
    let mut g = lockdown_total().lock().unwrap();
    *g.entry(reason).or_insert(0) += 1;
}

pub fn inc_exam_idempotency_hit(route: &'static str) {
    let mut g = idempo_hits_total().lock().unwrap();
    *g.entry(route).or_insert(0) += 1;
}

pub fn inc_exam_unlock_grant() {
    UNLOCK_GRANTS_TOTAL.fetch_add(1, Ordering::Relaxed);
}

pub fn inc_exam_submit(result: &'static str) {
    let mut g = submit_total().lock().unwrap();
    *g.entry(result).or_insert(0) += 1;
}

pub fn inc_db_tx_total(kind: &'static str, outcome: &'static str) {
    let mut g = db_tx_total().lock().unwrap();
    *g.entry((kind, outcome)).or_insert(0) += 1;
}

pub fn observe_db_tx_duration(kind: &'static str, seconds: f64) {
    let mut g = db_tx_dur().lock().unwrap();
    let h = g
        .entry(kind)
        .or_insert_with(|| Histogram::new(DB_BUCKETS.len()));
    h.observe(&DB_BUCKETS, seconds);
}

// ---------------- Legacy simple aggregations (kept low-card) ----------------

#[derive(Default, Clone, Copy)]
struct Agg {
    count: u64,
    sum_ms: u64,
    max_ms: u64,
}
static ENDPOINT_MS: OnceLock<Mutex<HashMap<&'static str, Agg>>> = OnceLock::new();
fn map_endpoint() -> &'static Mutex<HashMap<&'static str, Agg>> {
    ENDPOINT_MS.get_or_init(|| Mutex::new(HashMap::new()))
}
fn observe_agg(map: &Mutex<HashMap<&'static str, Agg>>, key: &'static str, ms: u64) {
    let mut g = map.lock().unwrap();
    let e = g.entry(key).or_insert_with(Agg::default);
    e.count += 1;
    e.sum_ms = e.sum_ms.saturating_add(ms);
    if ms > e.max_ms {
        e.max_ms = ms;
    }
}
pub fn observe_endpoint_ms(endpoint: &'static str, ms: u64) {
    observe_agg(map_endpoint(), endpoint, ms);
}

// ---------------- Prometheus exposition ----------------

fn esc(s: &str) -> String {
    s.replace('\\', r"\\")
        .replace('"', r#"\""#)
        .replace('\n', r"\n")
}

fn write_counter_labeled(out: &mut String, name: &str, labels: &[(&str, &str)], value: u64) {
    out.push_str(name);
    if !labels.is_empty() {
        out.push('{');
        for (i, (k, v)) in labels.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(k);
            out.push_str("=\"");
            out.push_str(&esc(v));
            out.push('"');
        }
        out.push('}');
    }
    out.push(' ');
    out.push_str(&value.to_string());
    out.push('\n');
}

fn write_histogram(
    out: &mut String,
    name: &str,
    bounds: &[f64],
    labels: &[(&str, &str)],
    h: &Histogram,
) {
    for (i, le) in bounds.iter().enumerate() {
        out.push_str(name);
        out.push_str("_bucket{");
        let mut first = true;
        for (k, v) in labels.iter() {
            if !first {
                out.push(',');
            }
            first = false;
            out.push_str(k);
            out.push_str("=\"");
            out.push_str(&esc(v));
            out.push('"');
        }
        if !first {
            out.push(',');
        }
        out.push_str("le=\"");
        out.push_str(&le.to_string());
        out.push_str("\"} ");
        out.push_str(&h.buckets[i].to_string());
        out.push('\n');
    }

    // +Inf bucket equals count
    out.push_str(name);
    out.push_str("_bucket{");
    let mut first = true;
    for (k, v) in labels.iter() {
        if !first {
            out.push(',');
        }
        first = false;
        out.push_str(k);
        out.push_str("=\"");
        out.push_str(&esc(v));
        out.push('"');
    }
    if !first {
        out.push(',');
    }
    out.push_str("le=\"+Inf\"} ");
    out.push_str(&h.count.to_string());
    out.push('\n');

    out.push_str(name);
    out.push_str("_sum{");
    let mut first = true;
    for (k, v) in labels.iter() {
        if !first {
            out.push(',');
        }
        first = false;
        out.push_str(k);
        out.push_str("=\"");
        out.push_str(&esc(v));
        out.push('"');
    }
    out.push_str("} ");
    out.push_str(&format!("{:.6}", h.sum));
    out.push('\n');

    out.push_str(name);
    out.push_str("_count{");
    let mut first = true;
    for (k, v) in labels.iter() {
        if !first {
            out.push(',');
        }
        first = false;
        out.push_str(k);
        out.push_str("=\"");
        out.push_str(&esc(v));
        out.push('"');
    }
    out.push_str("} ");
    out.push_str(&h.count.to_string());
    out.push('\n');
}

pub fn render_prometheus_text() -> String {
    let mut out = String::new();

    // HTTP metrics
    out.push_str("# TYPE qcm_http_requests_total counter\n");
    {
        let g = http_reqs_total().lock().unwrap();
        for ((method, route, status_class), v) in g.iter() {
            write_counter_labeled(
                &mut out,
                "qcm_http_requests_total",
                &[
                    ("method", method),
                    ("route", route),
                    ("status_class", status_class),
                ],
                *v,
            );
        }
    }

    out.push_str("# TYPE qcm_http_request_duration_seconds histogram\n");
    {
        let g = http_req_dur().lock().unwrap();
        for ((method, route), h) in g.iter() {
            write_histogram(
                &mut out,
                "qcm_http_request_duration_seconds",
                &HTTP_BUCKETS,
                &[("method", method), ("route", route)],
                h,
            );
        }
    }

    // Exam metrics
    out.push_str("# TYPE qcm_exam_lockdown_total counter\n");
    {
        let g = lockdown_total().lock().unwrap();
        for reason in LOCKDOWN_REASONS {
            let v = g.get(reason).copied().unwrap_or(0);
            write_counter_labeled(
                &mut out,
                "qcm_exam_lockdown_total",
                &[("reason", reason)],
                v,
            );
        }
    }

    out.push_str("# TYPE qcm_exam_idempotency_hits_total counter\n");
    {
        let g = idempo_hits_total().lock().unwrap();
        for route in IDEMPOTENCY_ROUTES {
            let v = g.get(route).copied().unwrap_or(0);
            write_counter_labeled(
                &mut out,
                "qcm_exam_idempotency_hits_total",
                &[("route", route)],
                v,
            );
        }
    }

    out.push_str("# TYPE qcm_exam_unlock_grants_total counter\n");
    write_counter_labeled(
        &mut out,
        "qcm_exam_unlock_grants_total",
        &[],
        UNLOCK_GRANTS_TOTAL.load(Ordering::Relaxed),
    );

    out.push_str("# TYPE qcm_exam_submit_total counter\n");
    {
        let g = submit_total().lock().unwrap();
        for result in SUBMIT_RESULTS {
            let v = g.get(result).copied().unwrap_or(0);
            write_counter_labeled(&mut out, "qcm_exam_submit_total", &[("result", result)], v);
        }
    }

    // DB tx metrics
    out.push_str("# TYPE qcm_db_tx_total counter\n");
    {
        let g = db_tx_total().lock().unwrap();
        for kind in DB_KINDS {
            for outcome in DB_OUTCOMES {
                let v = g.get(&(kind, outcome)).copied().unwrap_or(0);
                write_counter_labeled(
                    &mut out,
                    "qcm_db_tx_total",
                    &[("kind", kind), ("outcome", outcome)],
                    v,
                );
            }
        }
    }

    out.push_str("# TYPE qcm_db_tx_duration_seconds histogram\n");
    {
        let g = db_tx_dur().lock().unwrap();
        for kind in DB_KINDS {
            if let Some(h) = g.get(kind) {
                write_histogram(
                    &mut out,
                    "qcm_db_tx_duration_seconds",
                    &DB_BUCKETS,
                    &[("kind", kind)],
                    h,
                );
            } else {
                // zero-initialized histogram (still exposes the series)
                let h = Histogram::new(DB_BUCKETS.len());
                write_histogram(
                    &mut out,
                    "qcm_db_tx_duration_seconds",
                    &DB_BUCKETS,
                    &[("kind", kind)],
                    &h,
                );
            }
        }
    }

    // Autosave group-commit metrics
    out.push_str("# TYPE qcm_autosave_gc_enqueued_total counter\n");
    write_counter_labeled(
        &mut out,
        "qcm_autosave_gc_enqueued_total",
        &[],
        AUTOSAVE_GC_ENQUEUED_TOTAL.load(Ordering::Relaxed),
    );

    out.push_str("# TYPE qcm_autosave_gc_rejected_full_total counter\n");
    write_counter_labeled(
        &mut out,
        "qcm_autosave_gc_rejected_full_total",
        &[],
        AUTOSAVE_GC_REJECTED_FULL_TOTAL.load(Ordering::Relaxed),
    );

    out.push_str("# TYPE qcm_autosave_gc_batches_total counter\n");
    write_counter_labeled(
        &mut out,
        "qcm_autosave_gc_batches_total",
        &[],
        AUTOSAVE_GC_BATCHES_TOTAL.load(Ordering::Relaxed),
    );

    out.push_str("# TYPE qcm_autosave_gc_batch_size histogram\n");
    {
        let g = autosave_gc_batch_size().lock().unwrap();
        write_histogram(
            &mut out,
            "qcm_autosave_gc_batch_size",
            &AUTOSAVE_GC_BATCH_SIZE_BUCKETS,
            &[],
            &*g,
        );
    }

    out.push_str("# TYPE qcm_autosave_gc_batch_tx_ms histogram\n");
    {
        let g = autosave_gc_batch_tx_ms().lock().unwrap();
        write_histogram(
            &mut out,
            "qcm_autosave_gc_batch_tx_ms",
            &AUTOSAVE_GC_BATCH_TX_MS_BUCKETS,
            &[],
            &*g,
        );
    }

    out.push_str("# TYPE qcm_autosave_gc_queue_depth gauge\n");
    // expose as gauge (value is non-negative, approximate, updated by enqueuer/writer)
    out.push_str(&format!(
        "qcm_autosave_gc_queue_depth {}\n",
        autosave_gc_queue_depth().load(std::sync::atomic::Ordering::Relaxed)
    ));

    // Overload / degraded-mode
    out.push_str("# TYPE qcm_overload_degraded_state gauge\n");
    out.push_str(&format!(
        "qcm_overload_degraded_state {}\n",
        OVERLOAD_DEGRADED_STATE.load(Ordering::Relaxed)
    ));

    out.push_str("# TYPE qcm_overload_rejected_noncritical_total counter\n");
    out.push_str(&format!(
        "qcm_overload_rejected_noncritical_total {}\n",
        OVERLOAD_REJECTED_NONCRITICAL_TOTAL.load(Ordering::Relaxed)
    ));

    // Legacy
    out.push_str("# TYPE qcm_endpoint_count counter\n");
    out.push_str("# TYPE qcm_endpoint_sum_ms counter\n");
    out.push_str("# TYPE qcm_endpoint_max_ms gauge\n");
    {
        let g = map_endpoint().lock().unwrap();
        for (k, a) in g.iter() {
            write_counter_labeled(&mut out, "qcm_endpoint_count", &[("endpoint", k)], a.count);
            write_counter_labeled(
                &mut out,
                "qcm_endpoint_sum_ms",
                &[("endpoint", k)],
                a.sum_ms,
            );
            write_counter_labeled(
                &mut out,
                "qcm_endpoint_max_ms",
                &[("endpoint", k)],
                a.max_ms,
            );
        }
    }

    // Native primitives usage proof (low-cardinality, stable labels).
    out.push_str("# TYPE qcm_native_ct_eq_32_calls_total counter\n");
    let native_c = if cfg!(feature = "native_c") {
        "on"
    } else {
        "off"
    };
    let native_asm = if cfg!(all(feature = "native_asm", target_arch = "x86_64")) {
        "on"
    } else {
        "off"
    };
    let calls = crate::native::ct_eq_32_calls_total();
    out.push_str(&format!(
        "qcm_native_ct_eq_32_calls_total{{native_c=\"{}\",native_asm=\"{}\"}} {}\n",
        native_c, native_asm, calls
    ));

    // EXPK native extraction usage proof.
    out.push_str("# TYPE qcm_native_expk_extract_calls_total counter\n");
    let native_c2 = if cfg!(feature = "native_c") {
        "on"
    } else {
        "off"
    };
    let expk_calls = crate::native::expk_extract_calls_total();
    out.push_str(&format!(
        "qcm_native_expk_extract_calls_total{{native_c=\"{}\"}} {}\n",
        native_c2, expk_calls
    ));

    out
}

use axum::http::{header, HeaderValue, StatusCode};
use axum::response::IntoResponse;

pub async fn get_metrics() -> impl IntoResponse {
    let body = render_prometheus_text();
    (
        StatusCode::OK,
        [(
            header::CONTENT_TYPE,
            HeaderValue::from_static("text/plain; version=0.0.4; charset=utf-8"),
        )],
        body,
    )
}
