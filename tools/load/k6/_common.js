import http from "k6/http";
import { check, fail, sleep } from "k6";
import crypto from "k6/crypto";
import encoding from "k6/encoding";

export const BASE_URL = __ENV.BASE_URL || "http://127.0.0.1:8080";
export const EXAM_INDEX = __ENV.EXAM_INDEX ? parseInt(__ENV.EXAM_INDEX) : 0;

export function newRequestId() {
  const b = new Uint8Array(crypto.randomBytes(16));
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

function parseUsersCsv(s) {
  return s.split(",").map((pair) => {
    const i = pair.indexOf(":");
    if (i <= 0) return null;
    return { username: pair.slice(0, i), password: pair.slice(i + 1) };
  }).filter(Boolean);
}

export function parseUsers() {
  // Provide unique accounts to avoid single-session-per-account conflicts (CDC invariant).
  // Option A: USERS_CSV="u1:p1,u2:p2,..."
  // Option B: USERS_JSON_B64 = base64(json array [{username,password},...])
  // Option C: USERS_PREFIX + USERS_COUNT + PASSWORD => prefix1..N
  if (__ENV.USERS_CSV) return parseUsersCsv(__ENV.USERS_CSV);
  if (__ENV.USERS_JSON_B64) {
    const raw = encoding.b64decode(__ENV.USERS_JSON_B64, "rawstd");
    const txt = String.fromCharCode(...new Uint8Array(raw));
    return JSON.parse(txt);
  }
  const prefix = __ENV.USERS_PREFIX || "student";
  const count = __ENV.USERS_COUNT ? parseInt(__ENV.USERS_COUNT) : 0;
  const pass = __ENV.PASSWORD || "student";
  if (!count) fail("Provide USERS_CSV or USERS_JSON_B64 or USERS_PREFIX+USERS_COUNT.");
  const arr = [];
  for (let i = 1; i <= count; i++) arr.push({ username: `${prefix}${i}`, password: pass });
  return arr;
}

export function hmacB64(keyBytes, msg) {
  const mac = crypto.hmac("sha256", keyBytes, msg, "binary");
  return encoding.b64encode(mac);
}

export function sha256B64(msg) {
  const h = crypto.sha256(msg, "binary");
  return encoding.b64encode(h);
}

export function login(user) {
  const res = http.post(`${BASE_URL}/login`, JSON.stringify({ username: user.username, password: user.password }), {
    headers: { "content-type": "application/json" },
  });
  check(res, { "login 200": (r) => r.status === 200 });
  const token = res.json("session_token");
  if (!token) fail("missing session_token");
  return token;
}

export function pickExam(token) {
  const res = http.get(`${BASE_URL}/public/exams`, { headers: { Authorization: `Bearer ${token}` } });
  check(res, { "public_exams 200": (r) => r.status === 200 });
  const ev = res.json(`[${EXAM_INDEX}].exam_version_id`);
  if (!ev) fail("missing exam_version_id");
  return ev;
}

export function preopen(token, ev) {
  const res = http.post(`${BASE_URL}/exam/${ev}/preopen`, "{}", {
    headers: { Authorization: `Bearer ${token}`, "content-type": "application/json", "X-Request-Id": newRequestId() },
  });
  check(res, { "preopen 200": (r) => r.status === 200 });
  const attempt = res.json("attempt_id");
  if (!attempt) fail("missing attempt_id");
  return attempt;
}

export function ready(token, ev, attempt) {
  const now = Date.now();
  const res = http.post(`${BASE_URL}/exam/${ev}/ready`, JSON.stringify({ attempt_id: attempt, client_now_ms: now }), {
    headers: { Authorization: `Bearer ${token}`, "content-type": "application/json", "X-Request-Id": newRequestId() },
  });
  check(res, { "ready 200": (r) => r.status === 200 });
  const writer = res.json("writer_token");
  const hbSecretB64 = res.json("heartbeat_secret_b64");
  if (!writer || !hbSecretB64) fail("missing writer_token or heartbeat_secret_b64");
  const hbKey = encoding.b64decode(hbSecretB64);
  return { writer, hbKey };
}

export function unlockWindow(token, ev, attempt, writer, hbKey, clientSeq, wantWindowIndex) {
  const msg = `${attempt}|${clientSeq}|${wantWindowIndex}`;
  const hmac = hmacB64(hbKey, msg);
  const res = http.post(`${BASE_URL}/exam/${ev}/unlock_window`, JSON.stringify({
    attempt_id: attempt,
    want_window_index: wantWindowIndex,
    client_seq: clientSeq,
    hmac_b64: hmac,
  }), {
    headers: {
      Authorization: `Bearer ${token}`,
      "content-type": "application/json",
      "X-Writer-Token": writer,
      "X-Request-Id": newRequestId(),
    },
    tags: { route: "/exam/unlock_window" },
  });
  check(res, { "unlock 200": (r) => r.status === 200 });
  return res;
}

export function heartbeat(token, ev, attempt, writer, hbKey, seq, visibleQ, windowIndex) {
  const now = Date.now();
  const payloadHash = sha256B64("");
  const msg = `${attempt}|${seq}|${now}|${visibleQ}|${windowIndex}|0|${payloadHash}`;
  const hmac = hmacB64(hbKey, msg);
  const res = http.post(`${BASE_URL}/exam/${ev}/heartbeat`, JSON.stringify({
    attempt_id: attempt,
    seq: seq,
    client_now_ms: now,
    visible_q_index: visibleQ,
    window_index: windowIndex,
    violations_local: 0,
    payload_hash_b64: payloadHash,
    hmac_b64: hmac,
  }), {
    headers: {
      Authorization: `Bearer ${token}`,
      "content-type": "application/json",
      "X-Writer-Token": writer,
      "X-Request-Id": newRequestId(),
    },
    tags: { route: "/exam/heartbeat" },
  });
  check(res, { "hb 200": (r) => r.status === 200 });
  return res;
}

export function autosaveMinimal(token, ev, attempt, writer, hbKey, seq) {
  const now = Date.now();
  // Delta minimal: n’encode aucune “bonne réponse”; juste un choix vide.
  const deltas = [{ question_index: 0, answer: {} }];
  const msg = `${attempt}|${seq}|${now}|${deltas.length}`;
  const hmac = hmacB64(hbKey, msg);
  const res = http.post(`${BASE_URL}/exam/${ev}/autosave`, JSON.stringify({
    attempt_id: attempt,
    client_seq: seq,
    client_now_ms: now,
    hmac_b64: hmac,
    answers: deltas,
  }), {
    headers: {
      Authorization: `Bearer ${token}`,
      "content-type": "application/json",
      "X-Writer-Token": writer,
      "X-Request-Id": newRequestId(),
    },
    tags: { route: "/exam/autosave" },
  });
  check(res, { "autosave 200": (r) => r.status === 200 });
  return res;
}

export function seal(token, ev, attempt, writer, hbKey, seq, reason) {
  const msg = `${attempt}|${seq}|${reason}`;
  const hmac = hmacB64(hbKey, msg);
  const res = http.post(`${BASE_URL}/exam/${ev}/seal`, JSON.stringify({
    attempt_id: attempt,
    client_seq: seq,
    hmac_b64: hmac,
    reason: reason,
  }), {
    headers: {
      Authorization: `Bearer ${token}`,
      "content-type": "application/json",
      "X-Writer-Token": writer,
      "X-Request-Id": newRequestId(),
    },
    tags: { route: "/exam/seal" },
  });
  check(res, { "seal 200": (r) => r.status === 200 });
  return res;
}
