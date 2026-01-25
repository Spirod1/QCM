import http from "k6/http";
import { check, fail } from "k6";
import crypto from "k6/crypto";
import encoding from "k6/encoding";

const BASE_URL = __ENV.BASE_URL || "http://127.0.0.1:3000";
const USERNAME = __ENV.STUDENT_USER || "student";
const PASSWORD = __ENV.STUDENT_PASS || "student123!";

function h(res, name) {
  return res.headers[name] || res.headers[name.toLowerCase()] || "";
}

function newRequestId() {
  const b = new Uint8Array(crypto.randomBytes(16));
  b[6] = (b[6] & 0x0f) | 0x40;
  b[8] = (b[8] & 0x3f) | 0x80;
  const hex = Array.from(b).map((x) => x.toString(16).padStart(2, "0")).join("");
  return `${hex.slice(0,8)}-${hex.slice(8,12)}-${hex.slice(12,16)}-${hex.slice(16,20)}-${hex.slice(20)}`;
}

export default function () {
  // 1) HTML /
  const resRoot = http.get(`${BASE_URL}/`);
  check(resRoot, {
    "root: status 200": (r) => r.status === 200,
    "root: CSP present": (r) => h(r, "Content-Security-Policy").length > 0,
    "root: CSP default-src none": (r) => h(r, "Content-Security-Policy").includes("default-src 'none'"),
    "root: X-CTO nosniff": (r) => h(r, "X-Content-Type-Options") === "nosniff",
    "root: XFO DENY": (r) => h(r, "X-Frame-Options") === "DENY",
    "root: Referrer-Policy no-referrer": (r) => h(r, "Referrer-Policy") === "no-referrer",
    "root: Cache-Control no-store": (r) => h(r, "Cache-Control").includes("no-store"),
  });

  // 2) static JS
  const resJs = http.get(`${BASE_URL}/static/app.js`);
  check(resJs, {
    "static js: status 200": (r) => r.status === 200,
    "static js: X-CTO nosniff": (r) => h(r, "X-Content-Type-Options") === "nosniff",
    "static js: Cache-Control no-store": (r) => h(r, "Cache-Control").includes("no-store"),
  });

  // 3) /metrics (must have nosniff; CSP not required)
  const resMetrics = http.get(`${BASE_URL}/metrics`);
  check(resMetrics, {
    "metrics: status 200": (r) => r.status === 200,
    "metrics: X-CTO nosniff": (r) => h(r, "X-Content-Type-Options") === "nosniff",
  });

  // 4) Mutator: /exam/.../heartbeat (requires attempt bootstrap)
  const resExams = http.get(`${BASE_URL}/public/exams`);
  if (resExams.status !== 200) {
    fail(`/public/exams not reachable: ${resExams.status}`);
  }
  const exams = resExams.json();
  if (!exams || exams.length < 1) {
    fail("No public exam available for heartbeat test. Create one or init with examples.");
  }
  const examVersionId = exams[0].exam_version_id;

  const resLogin = http.post(
    `${BASE_URL}/login`,
    JSON.stringify({ username: USERNAME, password: PASSWORD }),
    { headers: { "Content-Type": "application/json", "X-Request-Id": newRequestId() } }
  );
  check(resLogin, {
    "login: status 200": (r) => r.status === 200,
    "login: X-CTO nosniff": (r) => h(r, "X-Content-Type-Options") === "nosniff",
  });
  const token = resLogin.json().token;
  if (!token) {
    fail("Login response missing token");
  }

  const resPre = http.post(
    `${BASE_URL}/exam/${examVersionId}/preopen`,
    JSON.stringify({ device_id: "k6" }),
    {
      headers: {
        "Content-Type": "application/json",
        "Authorization": `Bearer ${token}`,
        "X-Request-Id": newRequestId(),
      },
    }
  );
  check(resPre, { "preopen: status 200": (r) => r.status === 200 });
  const attemptId = resPre.json().attempt_id;
  if (!attemptId) {
    fail("preopen missing attempt_id");
  }

  const resReady = http.post(
    `${BASE_URL}/exam/${examVersionId}/ready`,
    JSON.stringify({ attempt_id: attemptId, client_now_ms: Date.now() }),
    {
      headers: {
        "Content-Type": "application/json",
        "Authorization": `Bearer ${token}`,
        "X-Request-Id": newRequestId(),
      },
    }
  );
  check(resReady, { "ready: status 200": (r) => r.status === 200 });
  const writer = resReady.json().writer_token;
  const hbSecretB64 = resReady.json().heartbeat_secret_b64;
  if (!writer || !hbSecretB64) {
    fail("ready missing writer_token or heartbeat_secret_b64");
  }

  const payloadHashB64 = crypto.sha256("k6", "base64");
  const seq = 1;
  const clientNow = Date.now();
  const msg = `${attemptId}|${seq}|${clientNow}|0|0|${payloadHashB64}`;
  const keyBytes = encoding.b64decode(hbSecretB64, "std");
  const sigB64 = crypto.hmac("sha256", keyBytes, msg, "base64");

  const resHb = http.post(
    `${BASE_URL}/exam/${examVersionId}/heartbeat`,
    JSON.stringify({
      attempt_id: attemptId,
      seq: seq,
      client_now_ms: clientNow,
      visible_q_index: 0,
      window_index: 0,
      violations_local: 0,
      payload_hash_b64: payloadHashB64,
      hmac_b64: sigB64,
    }),
    {
      headers: {
        "Content-Type": "application/json",
        "Authorization": `Bearer ${token}`,
        "X-Writer-Token": writer,
        "X-Request-Id": newRequestId(),
      },
    }
  );

  check(resHb, {
    "heartbeat: has security headers": (r) =>
      h(r, "X-Content-Type-Options") === "nosniff" &&
      h(r, "Content-Security-Policy").includes("default-src 'none'"),
    "heartbeat: cache-control no-store": (r) => h(r, "Cache-Control").includes("no-store"),
  });
}
