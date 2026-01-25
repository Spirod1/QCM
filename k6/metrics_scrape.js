import http from "k6/http";
import { check } from "k6";

const BASE_URL = __ENV.BASE_URL || "http://127.0.0.1:3000";

export default function () {
  const res = http.get(`${BASE_URL}/metrics`);

  check(res, {
    "metrics: status 200": (r) => r.status === 200,
    "metrics: content-type has text/plain": (r) =>
      (r.headers["Content-Type"] || "").includes("text/plain"),
    "metrics: content-type has version=0.0.4": (r) =>
      (r.headers["Content-Type"] || "").includes("version=0.0.4"),
    "metrics: body has TYPE or prefix": (r) =>
      r.body.includes("# TYPE") || r.body.includes("qcm_"),
  });
}
