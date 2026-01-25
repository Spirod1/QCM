import { parseUsers, login, pickExam, preopen, ready, unlockWindow, seal } from "./_common.js";
import { sleep } from "k6";

export const options = {
  scenarios: {
    seal_finish: {
      executor: "per-vu-iterations",
      vus: __ENV.VUS ? parseInt(__ENV.VUS) : 1000,
      iterations: 1,
      maxDuration: __ENV.DURATION || "2m",
    },
  },
  thresholds: {
    http_req_failed: [`rate<${__ENV.MAX_FAIL_RATE || "0.001"}`],
    "http_req_duration{route:/exam/seal}": [
      `p(95)<${__ENV.SLO_P95_SEAL || "150"}`,
      `p(99)<${__ENV.SLO_P99_ANY || "220"}`,
    ],
  },
};

const users = parseUsers();

export default function () {
  const i = (__VU - 1) % users.length;
  const user = users[i];

  const token = login(user);
  const ev = pickExam(token);
  const attempt = preopen(token, ev);
  const { writer, hbKey } = ready(token, ev, attempt);

  // (Optionnel) unlock une fois pour simuler un examen commencé.
  let seq = 1;
  unlockWindow(token, ev, attempt, writer, hbKey, seq, 0);

  // Seal simultané
  seq += 1;
  seal(token, ev, attempt, writer, hbKey, seq, "end_of_exam");
  sleep(0.05);
}
