import http from "k6/http";
import { check, sleep } from "k6";
import crypto from "k6/crypto";
import encoding from "k6/encoding";

// Environment
const BASE_URL = __ENV.BASE_URL || "http://127.0.0.1:3000";
const USERS_PREFIX = __ENV.USERS_PREFIX || "student";
const USERS_COUNT = parseInt(__ENV.USERS_COUNT || "1", 10);
const PASSWORD = __ENV.PASSWORD || "student";
const EXAM_INDEX = parseInt(__ENV.EXAM_INDEX || "0", 10);

// Scenarios: warmup -> peak -> soak (sequential via startTime)
export const options = {
  scenarios: {
    warmup: {
      executor: "ramping-vus",
      startTime: "0s",
      stages: [{ duration: "1m", target: 100 }],
      gracefulRampDown: "10s",
    },
    peak: {
      executor: "ramping-vus",
      startTime: "1m",
      stages: [{ duration: "3m", target: 1000 }],
      gracefulRampDown: "10s",
    },
    soak: {
      executor: "constant-vus",
      startTime: "4m",
      vus: 600,
      duration: "5m",
      gracefulStop: "10s",
    },
  },
  thresholds: {
    // Global
    http_req_failed: ["rate<0.001"], // <0.1%
    checks: ["rate>0.99"],

    // Route SLO (tagged as route)
    "http_req_duration{route:/exam/heartbeat}": ["p(95)<30", "p(99)<80"],
    "http_req_duration{route:/exam/unlock_window}": ["p(95)<80", "p(99)<180"],
    "http_req_duration{route:/exam/item}": ["p(95)<50", "p(99)<120"],
    "http_req_duration{route:/exam/submit}": ["p(95)<100", "p(99)<220"],
  },
};

function uuidv4() {
  const b = new Uint8Array(crypto.randomBytes(16));
  // RFC 4122 v4
  b[6] = (b[6] & 0x0f) | 0x40;
  b[8] = (b[8] & 0x3f) | 0x80;
  const hex = encoding.hexEncode(b);
  return (
    hex.slice(0, 8) +
    "-" +
    hex.slice(8, 12) +
    "-" +
    hex.slice(12, 16) +
    "-" +
    hex.slice(16, 20) +
    "-" +
    hex.slice(20)
  );
}

function b64decodeToBytes(b64) {
  return new Uint8Array(encoding.b64decode(b64, "rawstd"));
}
function b64encodeBytes(bytes) {
  return encoding.b64encode(bytes, "rawstd");
}

function hmacSha256B64(keyBytes, msg) {
  const mac = crypto.hmac("sha256", keyBytes, msg, "binary"); // ArrayBuffer
  return b64encodeBytes(new Uint8Array(mac));
}
function sha256B64(msg) {
  const h = crypto.sha256(msg, "binary");
  return b64encodeBytes(new Uint8Array(h));
}

function postJson(url, body, headers, tags) {
  return http.post(url, JSON.stringify(body), {
    headers: Object.assign({ "Content-Type": "application/json" }, headers),
    tags,
  });
}

let inited = false;
let examVersionId = null;
let attemptId = null;
let writerToken = null;
let heartbeatSecretBytes = null;

let hbSeq = 0;
let clientSeq = 0;
let currentIdx = 0;
let lastHbAt = 0;

function usernameForVu() {
  if (USERS_COUNT <= 1) return USERS_PREFIX;
  const n = ((__VU - 1) % USERS_COUNT) + 1;
  return `${USERS_PREFIX}${n}`;
}

function bootstrap() {
  const user = usernameForVu();

  // 1) login
  const loginRes = postJson(
    `${BASE_URL}/login`,
    { username: user, password: PASSWORD },
    { "X-Request-Id": uuidv4() },
    { route: "/login" }
  );
  check(loginRes, { "login: 200": (r) => r.status === 200 });

  // 2) pick exam
  const examsRes = http.get(`${BASE_URL}/public/exams`, { tags: { route: "/public/exams" } });
  check(examsRes, { "public_exams: 200": (r) => r.status === 200 });
  const exams = examsRes.json();
  if (!Array.isArray(exams) || exams.length === 0) {
    throw new Error("no public exams");
  }
  examVersionId = exams[Math.min(EXAM_INDEX, exams.length - 1)].exam_version_id;

  // 3) preopen
  const preRes = postJson(
    `${BASE_URL}/exam/${examVersionId}/preopen`,
    { client_now_ms: Date.now() },
    { "X-Request-Id": uuidv4() },
    { route: "/exam/preopen" }
  );
  check(preRes, { "preopen: 200": (r) => r.status === 200 });
  const pre = preRes.json();
  attemptId = pre.attempt_id;

  // 4) download pack (optional but realistic)
  if (pre.pack_url) {
    const packRes = http.get(`${BASE_URL}${pre.pack_url}`, { tags: { route: "/packs/*" } });
    check(packRes, { "pack: 200": (r) => r.status === 200 });
  }

  // 5) ready -> writer_token + heartbeat_secret
  const readyRes = postJson(
    `${BASE_URL}/exam/${examVersionId}/ready`,
    { attempt_id: attemptId, client_now_ms: Date.now() },
    { "X-Request-Id": uuidv4() },
    { route: "/exam/ready" }
  );
  check(readyRes, { "ready: 200": (r) => r.status === 200 });
  const ready = readyRes.json();

  writerToken = ready.writer_token;
  heartbeatSecretBytes = b64decodeToBytes(ready.heartbeat_secret_b64);

  hbSeq = 0;
  clientSeq = 0;
  currentIdx = 0;
  lastHbAt = 0;

  // initial unlock (idx 0)
  unlockWindow(0);
  inited = true;
}

function heartbeat() {
  hbSeq += 1;
  const now = Date.now();
  const payloadHash = sha256B64(`hb:${attemptId}:${hbSeq}`);
  const msg = `${attemptId}|${hbSeq}|${now}|${currentIdx}|${Math.floor(currentIdx / 6)}|${payloadHash}`;
  const hmacB64 = hmacSha256B64(heartbeatSecretBytes, msg);

  const res = postJson(
    `${BASE_URL}/exam/${examVersionId}/heartbeat`,
    {
      attempt_id: attemptId,
      seq: hbSeq,
      client_now_ms: now,
      visible_q_index: currentIdx,
      window_index: Math.floor(currentIdx / 6),
      violations_local: 0,
      payload_hash_b64: payloadHash,
      hmac_b64: hmacB64,
    },
    {
      "X-Writer-Token": writerToken,
      "X-Request-Id": uuidv4(),
    },
    { route: "/exam/heartbeat" }
  );

  check(res, {
    "heartbeat: 200/409/423": (r) => r.status === 200 || r.status === 409 || r.status === 423,
  });

  lastHbAt = Date.now();
  return res;
}

function unlockWindow(wantIdx) {
  const res = postJson(
    `${BASE_URL}/exam/${examVersionId}/unlock_window`,
    { attempt_id: attemptId, want_idx: wantIdx },
    {
      "X-Writer-Token": writerToken,
      "X-Request-Id": uuidv4(),
    },
    { route: "/exam/unlock_window" }
  );
  check(res, {
    "unlock_window: 200/409/423": (r) => r.status === 200 || r.status === 409 || r.status === 423,
  });
  return res;
}

function getItem(idx) {
  const res = http.get(`${BASE_URL}/exam/${examVersionId}/item?attempt_id=${encodeURIComponent(attemptId)}&idx=${idx}`, {
    headers: { "X-Writer-Token": writerToken },
    tags: { route: "/exam/item" },
  });
  check(res, { "item: 200/403/423": (r) => r.status === 200 || r.status === 403 || r.status === 423 });
  return res;
}

function submitAnswer(idx) {
  clientSeq += 1;
  const now = Date.now();
  const answers = [{ question_index: idx, answer_json: JSON.stringify({ choice_id: "A" }) }];
  const msg = `${attemptId}|${clientSeq}|${now}|${answers.length}`;
  const hmacB64 = hmacSha256B64(heartbeatSecretBytes, msg);

  const res = postJson(
    `${BASE_URL}/exam/${examVersionId}/autosave`,
    {
      attempt_id: attemptId,
      client_seq: clientSeq,
      client_now_ms: now,
      answers,
      hmac_b64: hmacB64,
    },
    {
      "X-Writer-Token": writerToken,
      "X-Request-Id": uuidv4(),
    },
    { route: "/exam/submit" }
  );

  check(res, { "submit: 200/409/423": (r) => r.status === 200 || r.status === 409 || r.status === 423 });
  return res;
}

export default function () {
  if (!inited) bootstrap();

  const now = Date.now();
  if (now - lastHbAt > 3500) {
    heartbeat();
  }

  // Advance progress gradually
  const nextIdx = currentIdx + 1;
  if (nextIdx < 30) {
    const u = unlockWindow(nextIdx);
    if (u.status === 200) {
      currentIdx = nextIdx;
    }
  } else {
    currentIdx = 0;
  }

  getItem(currentIdx);

  // Submit sometimes
  if ((hbSeq + __ITER) % 5 === 0) {
    submitAnswer(currentIdx);
  }

  sleep(0.5);
}

// Persist k6 evidence (generated by k6) as repo artifact.
export function handleSummary(data) {
  return {
    "artifacts/perf/k6_summary.txt": textSummary(data, { indent: "  ", enableColors: false }),
  };
}

// Minimal embedded text summary (no external libs).
function textSummary(data, opts) {
  const ind = (opts && opts.indent) || "";
  let out = "";
  out += `k6 summary (generated)\n`;
  out += `time: ${new Date().toISOString()}\n`;
  out += `vus_max: ${data.state && data.state.vusMax ? data.state.vusMax : "?"}\n\n`;
  out += `metrics:\n`;
  for (const [k, v] of Object.entries(data.metrics)) {
    if (!v || !v.values) continue;
    if (k === "http_req_duration") {
      out += `${ind}${k}: p(95)=${v.values["p(95)"].toFixed(2)}ms p(99)=${v.values["p(99)"].toFixed(2)}ms\n`;
    }
    if (k === "http_req_failed") {
      out += `${ind}${k}: rate=${(v.values.rate * 100).toFixed(4)}%\n`;
    }
    if (k === "checks") {
      out += `${ind}${k}: rate=${(v.values.rate * 100).toFixed(2)}%\n`;
    }
  }
  out += `\nthresholds:\n`;
  for (const [k, t] of Object.entries(data.thresholds)) {
    out += `${ind}${k}: ${t.ok ? "OK" : "FAIL"}\n`;
  }
  return out;
}
