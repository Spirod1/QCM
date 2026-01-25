import { parseUsers, login, pickExam, preopen, ready, heartbeat, autosaveMinimal, unlockWindow } from "./_common.js";
import { sleep } from "k6";

export const options = {
  scenarios: {
    steady: {
      executor: "constant-vus",
      vus: __ENV.VUS ? parseInt(__ENV.VUS) : 1000,
      duration: __ENV.DURATION || "2m",
    },
  },
  thresholds: {
    http_req_failed: [`rate<${__ENV.MAX_FAIL_RATE || "0.001"}`],
    "http_req_duration{route:/exam/heartbeat}": [
      `p(95)<${__ENV.SLO_P95_HB || "30"}`,
      `p(99)<${__ENV.SLO_P99_ANY || "220"}`,
    ],
    "http_req_duration{route:/exam/autosave}": [
      `p(95)<${__ENV.SLO_P95_AUTOSAVE || "100"}`,
      `p(99)<${__ENV.SLO_P99_ANY || "220"}`,
    ],
  },
};

const users = parseUsers();
const HB_EVERY_MS = __ENV.HB_EVERY_MS ? parseInt(__ENV.HB_EVERY_MS) : 3000;
const AUTOSAVE_EVERY_MS = __ENV.AUTOSAVE_EVERY_MS ? parseInt(__ENV.AUTOSAVE_EVERY_MS) : 6000;

// Setup per-VU session (k6 keeps VU state across iterations).
let state = null;

export default function () {
  if (!state) {
    const i = (__VU - 1) % users.length;
    const user = users[i];
    const token = login(user);
    const ev = pickExam(token);
    const attempt = preopen(token, ev);
    const { writer, hbKey } = ready(token, ev, attempt);
    let seq = 1;
    unlockWindow(token, ev, attempt, writer, hbKey, seq, 0);
    state = { token, ev, attempt, writer, hbKey, seq, lastHb: 0, lastAs: 0 };
  }

  const now = Date.now();
  if (now - state.lastHb >= HB_EVERY_MS) {
    state.seq += 1;
    heartbeat(state.token, state.ev, state.attempt, state.writer, state.hbKey, state.seq, 0, 0);
    state.lastHb = now;
  }
  if (now - state.lastAs >= AUTOSAVE_EVERY_MS) {
    state.seq += 1;
    autosaveMinimal(state.token, state.ev, state.attempt, state.writer, state.hbKey, state.seq);
    state.lastAs = now;
  }

  sleep(0.2);
}
