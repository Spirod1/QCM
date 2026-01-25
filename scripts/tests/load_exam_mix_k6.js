import http from 'k6/http';
import { check, sleep } from 'k6';
import encoding from 'k6/encoding';
import crypto from 'k6/crypto';

export const options = {
  scenarios: {
    mix: {
      executor: 'constant-vus',
      vus: __ENV.VUS ? parseInt(__ENV.VUS) : 50,
      duration: __ENV.DURATION || '30s',
    },
  },
};

const BASE = __ENV.BASE_URL || 'http://127.0.0.1:8080';
const USER = __ENV.USER || 'student';
const PASS = __ENV.PASS || 'student123!';

function hmacB64(keyBytes, msg) {
  const mac = crypto.hmac('sha256', keyBytes, msg, 'binary');
  return encoding.b64encode(mac);
}

function sha256B64(msg) {
  const h = crypto.sha256(msg, 'binary');
  return encoding.b64encode(h);
}

export default function () {
  // login
  let res = http.post(`${BASE}/login`, JSON.stringify({ username: USER, password: PASS }), {
    headers: { 'content-type': 'application/json' },
  });
  check(res, { 'login 200': (r) => r.status === 200 });
  const token = res.json('session_token');
  if (!token) return;

  // pick first public exam
  res = http.get(`${BASE}/public/exams`, { headers: { Authorization: `Bearer ${token}` } });
  check(res, { 'public_exams 200': (r) => r.status === 200 });
  const ev = res.json('[0].exam_version_id');
  if (!ev) return;

  // preopen
  res = http.post(`${BASE}/exam/${ev}/preopen`, "{}", {
    headers: { Authorization: `Bearer ${token}`, 'content-type': 'application/json' },
  });
  check(res, { 'preopen 200': (r) => r.status === 200 });
  const attempt = res.json('attempt_id');
  if (!attempt) return;

  // ready (client_now_ms)
  const clientNow0 = Date.now();
  res = http.post(`${BASE}/exam/${ev}/ready`, JSON.stringify({ attempt_id: attempt, client_now_ms: clientNow0 }), {
    headers: { Authorization: `Bearer ${token}`, 'content-type': 'application/json' },
  });
  check(res, { 'ready 200': (r) => r.status === 200 });
  const writer = res.json('writer_token');
  const hbSecretB64 = res.json('heartbeat_secret_b64');
  if (!writer || !hbSecretB64) return;
  const hbKey = encoding.b64decode(hbSecretB64);

  let seq = 1;
  const payloadHash = sha256B64("");

  // heartbeat
  let hbNow = Date.now();
  let hbMsg = `${attempt}|${seq}|${hbNow}|0|0|0|${payloadHash}`;
  let hbHmac = hmacB64(hbKey, hbMsg);
  res = http.post(`${BASE}/exam/${ev}/heartbeat`, JSON.stringify({
    attempt_id: attempt,
    seq: seq,
    client_now_ms: hbNow,
    visible_q_index: 0,
    window_index: 0,
    violations_local: 0,
    payload_hash_b64: payloadHash,
    hmac_b64: hbHmac
  }), {
    headers: { Authorization: `Bearer ${token}`, 'content-type': 'application/json', 'x-writer-token': writer },
  });
  check(res, { 'hb 200': (r) => r.status === 200 });

  // unlock window 0
  seq += 1;
  let uMsg = `${attempt}|${seq}|0`;
  let uHmac = hmacB64(hbKey, uMsg);
  res = http.post(`${BASE}/exam/${ev}/unlock_window`, JSON.stringify({
    attempt_id: attempt,
    want_window_index: 0,
    client_seq: seq,
    hmac_b64: uHmac
  }), {
    headers: { Authorization: `Bearer ${token}`, 'content-type': 'application/json', 'x-writer-token': writer },
  });
  check(res, { 'unlock 200': (r) => r.status === 200 });

  // autosave (1 delta)
  seq += 1;
  const asNow = Date.now();
  const deltas = [{ question_index: 0, answer: {} }];
  const aMsg = `${attempt}|${seq}|${asNow}|${deltas.length}`;
  const aHmac = hmacB64(hbKey, aMsg);
  res = http.post(`${BASE}/exam/${ev}/autosave`, JSON.stringify({
    attempt_id: attempt,
    client_seq: seq,
    client_now_ms: asNow,
    hmac_b64: aHmac,
    answers: deltas
  }), {
    headers: { Authorization: `Bearer ${token}`, 'content-type': 'application/json', 'x-writer-token': writer },
  });
  check(res, { 'autosave 200': (r) => r.status === 200 });

  sleep(0.2);
}
