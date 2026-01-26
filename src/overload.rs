use crate::config::OverloadConfig;
use crate::metrics;
use crate::util::now_ms;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::Arc;
use tracing::{info, warn};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteClass {
    Critical,
    NonCritical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DegradedReason {
    None = 0,
    InflightTotal = 1,
    AutosaveBacklog = 2,
}

impl DegradedReason {
    pub fn as_str(self) -> &'static str {
        match self {
            DegradedReason::None => "none",
            DegradedReason::InflightTotal => "inflight_total",
            DegradedReason::AutosaveBacklog => "autosave_backlog",
        }
    }
}

#[derive(Debug)]
pub struct OverloadDecision {
    pub degraded: bool,
    pub reason: DegradedReason,
    pub retry_after_seconds: u64,
}

#[derive(Debug)]
pub struct OverloadController {
    pub enabled: bool,
    max_inflight_total: u64,
    max_inflight_non_critical: u64,
    retry_after_seconds: u64,
    hysteresis_ms: i64,
    autosave_gc_queue_depth_degraded: i64,

    inflight_total: AtomicU64,
    inflight_non_critical: AtomicU64,

    degraded: AtomicBool,
    degraded_reason: AtomicU64,
    degraded_until_ms: AtomicI64,
}

#[derive(Debug)]
pub struct InflightGuard {
    ctrl: Arc<OverloadController>,
    class: RouteClass,
    counted: bool,
}

impl Drop for InflightGuard {
    fn drop(&mut self) {
        if !self.counted {
            return;
        }
        self.ctrl.inflight_total.fetch_sub(1, Ordering::Relaxed);
        if self.class == RouteClass::NonCritical {
            self.ctrl
                .inflight_non_critical
                .fetch_sub(1, Ordering::Relaxed);
        }
        self.ctrl.maybe_exit_degraded();
    }
}

impl OverloadController {
    pub fn new(cfg: &OverloadConfig) -> Self {
        Self {
            enabled: cfg.enabled,
            max_inflight_total: cfg.max_inflight_total as u64,
            max_inflight_non_critical: cfg.max_inflight_non_critical as u64,
            retry_after_seconds: cfg.degraded_retry_after_seconds,
            hysteresis_ms: cfg.hysteresis_ms as i64,
            autosave_gc_queue_depth_degraded: cfg.autosave_gc_queue_depth_degraded,

            inflight_total: AtomicU64::new(0),
            inflight_non_critical: AtomicU64::new(0),

            degraded: AtomicBool::new(false),
            degraded_reason: AtomicU64::new(DegradedReason::None as u64),
            degraded_until_ms: AtomicI64::new(0),
        }
    }

    pub fn classify_path(path: &str) -> RouteClass {
        // Stable product choice: protect EXAM continuity first.
        // Critical: EXAM flows + essentials for reconnect/reload.
        if path == "/" || path == "/index.html" || path == "/app.js" || path == "/styles.css" {
            return RouteClass::Critical;
        }
        if path.starts_with("/static/") {
            return RouteClass::Critical;
        }
        if path == "/healthz" || path == "/readyz" || path == "/metrics" {
            return RouteClass::Critical;
        }
        if path == "/login" || path == "/logout" || path == "/me" {
            return RouteClass::Critical;
        }
        if path.starts_with("/public/") {
            return RouteClass::Critical;
        }
        if path.starts_with("/packs/") {
            return RouteClass::Critical;
        }
        if path.starts_with("/exam/") {
            return RouteClass::Critical;
        }
        if path.starts_with("/join/") || path.starts_with("/code/") {
            return RouteClass::Critical;
        }

        // Non-critical first to degrade.
        if path.starts_with("/admin/")
            || path.starts_with("/grader/")
            || path.starts_with("/training/")
            || path.starts_with("/mfa/")
        {
            return RouteClass::NonCritical;
        }

        // Conservative default: treat unknown paths as non-critical to avoid opening a large surface
        // during overload. Static assets are already whitelisted above.
        RouteClass::NonCritical
    }

    pub fn decision_snapshot(&self) -> OverloadDecision {
        let degraded = self.degraded.load(Ordering::Relaxed);
        let reason_u = self.degraded_reason.load(Ordering::Relaxed);
        let reason = match reason_u {
            1 => DegradedReason::InflightTotal,
            2 => DegradedReason::AutosaveBacklog,
            _ => DegradedReason::None,
        };
        OverloadDecision {
            degraded,
            reason,
            retry_after_seconds: self.retry_after_seconds,
        }
    }

    pub fn try_enter(
        self: &Arc<Self>,
        class: RouteClass,
        autosave_qdepth: i64,
    ) -> Result<InflightGuard, OverloadDecision> {
        if !self.enabled {
            return Ok(InflightGuard {
                ctrl: self.clone(),
                class,
                counted: false,
            });
        }

        self.maybe_enter_degraded(autosave_qdepth);

        if class == RouteClass::NonCritical {
            // During degraded mode, shed non-critical immediately.
            if self.degraded.load(Ordering::Relaxed) {
                metrics::inc_overload_rejected_noncritical_total();
                return Err(self.decision_snapshot());
            }

            // Outside degraded mode, apply a strict non-critical inflight cap.
            let nc = self.inflight_non_critical.fetch_add(1, Ordering::Relaxed) + 1;
            let total = self.inflight_total.fetch_add(1, Ordering::Relaxed) + 1;

            // Fail-safe: never allow non-critical to blow up memory.
            if nc > self.max_inflight_non_critical || total > self.max_inflight_total {
                self.inflight_non_critical.fetch_sub(1, Ordering::Relaxed);
                self.inflight_total.fetch_sub(1, Ordering::Relaxed);
                self.force_degraded(DegradedReason::InflightTotal);
                metrics::inc_overload_rejected_noncritical_total();
                return Err(self.decision_snapshot());
            }

            return Ok(InflightGuard {
                ctrl: self.clone(),
                class,
                counted: true,
            });
        }

        // Critical: allow as long as we can, but protect the process with a hard total inflight cap.
        let total = self.inflight_total.fetch_add(1, Ordering::Relaxed) + 1;
        if total > self.max_inflight_total {
            self.inflight_total.fetch_sub(1, Ordering::Relaxed);
            self.force_degraded(DegradedReason::InflightTotal);
            // Critical rejection should be extremely rare; still return 503 rather than OOM.
            return Err(self.decision_snapshot());
        }

        Ok(InflightGuard {
            ctrl: self.clone(),
            class,
            counted: true,
        })
    }

    fn maybe_enter_degraded(&self, autosave_qdepth: i64) {
        let now = now_ms();
        let until = self.degraded_until_ms.load(Ordering::Relaxed);
        if until > now {
            self.set_degraded(true, self.current_reason());
            return;
        }

        let total = self.inflight_total.load(Ordering::Relaxed) as i64;

        if total >= self.max_inflight_total as i64 {
            self.force_degraded(DegradedReason::InflightTotal);
            return;
        }

        if self.autosave_gc_queue_depth_degraded > 0
            && autosave_qdepth >= self.autosave_gc_queue_depth_degraded
        {
            self.force_degraded(DegradedReason::AutosaveBacklog);
            return;
        }
    }

    fn maybe_exit_degraded(&self) {
        if !self.degraded.load(Ordering::Relaxed) {
            return;
        }
        let now = now_ms();
        let until = self.degraded_until_ms.load(Ordering::Relaxed);
        if until > now {
            return;
        }

        // Exit when pressure is clearly reduced.
        let total = self.inflight_total.load(Ordering::Relaxed);
        let nc = self.inflight_non_critical.load(Ordering::Relaxed);

        let total_ok = total < (self.max_inflight_total.saturating_mul(8) / 10).max(1);
        let nc_ok = nc < (self.max_inflight_non_critical.saturating_mul(8) / 10).max(1);

        if total_ok && nc_ok {
            self.set_degraded(false, DegradedReason::None);
        } else {
            // Extend hysteresis while still pressured.
            self.degraded_until_ms
                .store(now + self.hysteresis_ms, Ordering::Relaxed);
        }
    }

    fn force_degraded(&self, reason: DegradedReason) {
        let now = now_ms();
        self.degraded_until_ms
            .store(now + self.hysteresis_ms, Ordering::Relaxed);
        self.set_degraded(true, reason);
    }

    fn current_reason(&self) -> DegradedReason {
        match self.degraded_reason.load(Ordering::Relaxed) {
            1 => DegradedReason::InflightTotal,
            2 => DegradedReason::AutosaveBacklog,
            _ => DegradedReason::None,
        }
    }

    fn set_degraded(&self, on: bool, reason: DegradedReason) {
        let prev = self.degraded.swap(on, Ordering::Relaxed);
        self.degraded_reason.store(reason as u64, Ordering::Relaxed);
        metrics::set_overload_degraded_state(on);

        if prev != on {
            if on {
                warn!(reason = reason.as_str(), "overload: entering degraded mode");
            } else {
                info!("overload: leaving degraded mode");
            }
        }
    }
}
