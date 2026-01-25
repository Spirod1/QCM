import http from 'k6/http';
import { check, sleep } from 'k6';
import encoding from 'k6/encoding';
import crypto from 'k6/crypto';

export const options = {
  scenarios: {
    steady_heartbeats: {
      executor: 'constant-vus',
      vus: __ENV.VUS ? parseInt(__ENV.VUS) : 1000,
      duration: __ENV.DURATION || '2m',
    },
  },
};


function parseUsers() {
  // Provide unique accounts to avoid single-session-per-account conflicts.
  // Option A: USERS_CSV="u1:p1,u2:p2,..."
  // Option B: USERS_JSON_B64 = base64(json array [{username,password},...])
  if (__ENV.USERS_CSV) {
    return __ENV.USERS_CSV.split(',').map(s => {
      const [u, p] = s.split(':');
      return { username: u, password: p || '' };
    }).filter(x => x.username);
  }
  if (__ENV.USERS_JSON_B64) {
    const raw = encoding.b64decode(__ENV.USERS_JSON_B64, 'rawstd');
    return JSON.parse(raw);
  }
  // Fallback: single user (limits VUs to 1 in practice).
  return [{ username: __ENV.USERNAME || 'student', password: __ENV.PASSWORD || 'student123!' }];
}

const USERS = parseUsers();

function pickUser() {
  const i = (__VU - 1) % USERS.length;
  return USERS[i];
}

function postJson(url, headers, obj, tags) {
  return http.post(url, JSON.stringify(obj), {
    headers: Object.assign({ 'Content-Type': 'application/json' }, headers || {}),
    tags: tags || {},
    timeout: '20s',
  });
}

function getJson(url, headers, tags) {
  return http.get(url, { headers: headers || {}, tags: tags || {}, timeout: '20s' });
}

function b64(bytes) {
  return encoding.b64encode(bytes, 'std');
}

function hmacSha256B64(keyBytes, msg) {
  const mac = crypto.hmac('sha256', keyBytes, msg, 'binary');
  return b64(mac);
}

function login(baseUrl) {
  const u = pickUser();
  const r = postJson(`${baseUrl}/login`, {}, { username: u.username, password: u.password }, { name: 'login' });
  check(r, { 'login 200': (x) => x.status === 200 });
  const body = r.json();
  return body.session_token;
}

function bootstrapAttempt(baseUrl, token) {
  const headers = { 'Authorization': `Bearer ${token}` };
  const exams = getJson(`${baseUrl}/public/exams`, headers, { name: 'public_exams' });
  check(exams, { 'public_exams 200': (x) => x.status === 200 });
  const ev = exams.json()[0];
  const examVersionId = ev.exam_version_id;

  const pre = postJson(`${baseUrl}/exam/${examVersionId}/preopen`, headers, {}, { name: 'preopen' });
  check(pre, { 'preopen 200': (x) => x.status === 200 });

  const preBody = pre.json();
  const attempt_id = preBody.attempt_id;

  // Ready: official T0 fixed here (CDC chrono).
  const ready = postJson(`${baseUrl}/exam/${examVersionId}/ready`, headers, { attempt_id, client_now_ms: Date.now() }, { name: 'ready' });
  check(ready, { 'ready 200': (x) => x.status === 200 });
  const rb = ready.json();

  return {
    examVersionId,
    attempt_id,
    writer_token: rb.writer_token,
    hb_secret_b64: rb.heartbeat_secret_b64,
  };
}

function heartbeat(baseUrl, token, attempt) {
  const headers = {
    'Authorization': `Bearer ${token}`,
    'X-Writer-Token': attempt.writer_token,
  };
  const hb_secret = encoding.b64decode(attempt.hb_secret_b64, 'rawstd');

  const seq = 1;
  const now = Date.now();
  const payloadHash = b64(crypto.sha256('hb', 'binary'));
  const msg = `${attempt.attempt_id}|${seq}|${now}|0|0|${payloadHash}`;
  const hmac_b64 = hmacSha256B64(hb_secret, msg);

  const r = postJson(`${baseUrl}/exam/${attempt.examVersionId}/heartbeat`, headers, {
    attempt_id: attempt.attempt_id,
    seq,
    client_now_ms: now,
    visible_q_index: 0,
    window_index: 0,
    violations_local: 0,
    payload_hash_b64: payloadHash,
    hmac_b64,
  }, { name: 'heartbeat' });

  check(r, { 'heartbeat 200': (x) => x.status === 200 });
  return r;
}

export function handleSummary(data) {
  const lines = [];
  lines.push(`k6 summary @ ${new Date().toISOString()}`);
  const keys = Object.keys(data.metrics).filter(k => k.startsWith('http_req_duration'));
  // Print top-level + named sub-metrics (login/preopen/ready/heartbeat) if present.
  function addMetric(name) {
    const m = data.metrics[name];
    if (!m || !m.values) return;
    const p95 = m.values['p(95)'];
    const p99 = m.values['p(99)'];
    const avg = m.values['avg'];
    lines.push(`${name} avg=${avg.toFixed(2)}ms p95=${p95.toFixed(2)}ms p99=${p99.toFixed(2)}ms`);
  }
  addMetric('http_req_duration');
  keys.filter(k => k.includes('name:')).forEach(addMetric);
  return { 'report.txt': lines.join('\n') + '\n' };
}
let cached = null;

export default function () {
  const baseUrl = __ENV.BASE_URL || 'http://127.0.0.1:8080';
  if (!cached) {
    const token = login(baseUrl);
    const attempt = bootstrapAttempt(baseUrl, token);
    cached = { token, attempt, seq: 0 };
  }
  cached.seq += 1;
  const headers = {
    'Authorization': `Bearer ${cached.token}`,
    'X-Writer-Token': cached.attempt.writer_token,
  };
  const hb_secret = encoding.b64decode(cached.attempt.hb_secret_b64, 'rawstd');

  const now = Date.now();
  const payloadHash = b64(crypto.sha256(`hb_${cached.seq}`, 'binary'));
  const msg = `${cached.attempt.attempt_id}|${cached.seq}|${now}|0|0|${payloadHash}`;
  const hmac_b64 = hmacSha256B64(hb_secret, msg);

  const r = postJson(`${baseUrl}/exam/${cached.attempt.examVersionId}/heartbeat`, headers, {
    attempt_id: cached.attempt.attempt_id,
    seq: cached.seq,
    client_now_ms: now,
    visible_q_index: 0,
    window_index: 0,
    violations_local: 0,
    payload_hash_b64: payloadHash,
    hmac_b64,
  }, { name: 'heartbeat' });
  check(r, { 'heartbeat 200': (x) => x.status === 200 });
  sleep(1);
}
