// QCM Platform v1 - Vanilla JS
// NOTE: CSP forbids inline scripts; keep everything here.

(function(){
  "use strict";

  // ---- small helpers ----
  const $ = (sel, root=document) => root.querySelector(sel);
  const $$ = (sel, root=document) => Array.from(root.querySelectorAll(sel));
  function el(tag, attrs={}, ...children){
    const n = document.createElement(tag);
    for(const [k,v] of Object.entries(attrs)){
      if(k === "class") n.className = v;
      else if(k === "text") n.textContent = v;
      else if(k.startsWith("on") && typeof v === "function") n.addEventListener(k.slice(2).toLowerCase(), v);
      else n.setAttribute(k, String(v));
    }
    for(const c of children){
      if(c === null || c === undefined) continue;
      if(typeof c === "string") n.appendChild(document.createTextNode(c));
      else n.appendChild(c);
    }
    return n;
  }
  function sleep(ms){ return new Promise(r => setTimeout(r, ms)); }

  // ---- CDC Step23: runtime capability detection (browser compat gating) ----
  function detectMobile(){
    const ua = navigator.userAgent || "";
    const isMobileUA = /Android|webOS|iPhone|iPad|iPod|BlackBerry|IEMobile|Opera Mini/i.test(ua);
    const isSmallScreen = window.innerWidth < 768;
    return isMobileUA || isSmallScreen;
  }

  function detectClientCapabilities(){
    const cap = {
      userAgent: (navigator && navigator.userAgent) ? navigator.userAgent : "",
      platformHint: (navigator && (navigator.platform || (navigator.userAgentData && navigator.userAgentData.platform))) ? (navigator.platform || navigator.userAgentData.platform) : "",
      hasFetch: { ok: (typeof fetch === "function"), reason: "fetch() manquant" },
      hasWebCrypto: { ok: !!(globalThis.crypto && crypto.subtle && typeof crypto.subtle.digest === "function"), reason: "WebCrypto/SubtleCrypto manquant" },
      hasTextEncoder: { ok: (typeof TextEncoder === "function"), reason: "TextEncoder manquant" },
      hasIndexedDB: { ok: (typeof indexedDB !== "undefined"), reason: "IndexedDB manquant" },
      hasCacheStorage: { ok: !!(typeof caches !== "undefined" && caches && typeof caches.open === "function"), reason: "CacheStorage (Cache API) manquant" },
      hasBroadcastChannel: { ok: (typeof BroadcastChannel === "function"), reason: "BroadcastChannel manquant" },
      hasVisibilityApi: { ok: (typeof document !== "undefined" && ("visibilityState" in document)), reason: "Page Visibility API manquante" },
      hasLocalStorage: { ok: false, reason: "localStorage indisponible" },
      isMobile: detectMobile(),
      screenWidth: window.innerWidth || 0,
    };
    try{
      const k = "__qcm_ls_test__";
      localStorage.setItem(k, "1");
      localStorage.removeItem(k);
      cap.hasLocalStorage.ok = true;
      cap.hasLocalStorage.reason = "";
    }catch(_){
      cap.hasLocalStorage.ok = false;
      cap.hasLocalStorage.reason = "localStorage bloqué/indisponible";
    }
    return cap;
  }

  const REQ_GLOBAL = ["hasFetch","hasWebCrypto","hasTextEncoder"];
  const REQ_EXAM_STRICT = ["hasFetch","hasWebCrypto","hasTextEncoder","hasVisibilityApi","hasLocalStorage","hasCacheStorage"];

  function missingCaps(cap, reqKeys){
    return reqKeys.filter(k => !cap[k] || cap[k].ok !== true).map(k => ({ key: k, reason: (cap[k] && cap[k].reason) ? cap[k].reason : "manquant" }));
  }

  function announcePolite(text){
    const n = document.getElementById("ariaLivePolite");
    if(!n) return;
    n.textContent = "";
    setTimeout(()=>{ n.textContent = text; }, 0);
  }
  function announceAssertive(text){
    const n = document.getElementById("ariaLiveAssert");
    if(!n) return;
    n.textContent = "";
    setTimeout(()=>{ n.textContent = text; }, 0);
  }

  function renderUnsupportedScreen(opts){
    const app = document.getElementById("app");
    if(!app) return;
    const title = opts && opts.title ? opts.title : "Navigateur non supporté";
    const subtitle = opts && opts.subtitle ? opts.subtitle : "Certaines APIs Web requises ne sont pas disponibles.";
    const missing = (opts && opts.missing) ? opts.missing : [];
    const cap = opts && opts.cap ? opts.cap : null;
    app.innerHTML = "";
    app.appendChild(el("div",{class:"card unsupported", role:"alert"},
      el("h3",{text:title}),
      el("div",{class:"alert danger", text:subtitle}),
      el("div",{class:"muted", text:"APIs manquantes :"}),
      el("ul",{}, ...missing.map(m => el("li",{text: `${m.key}: ${m.reason}`}))),
      cap ? el("div",{class:"muted", text:`UA: ${cap.userAgent}`}) : null,
      el("div",{class:"row"},
        el("button",{class:"btn", text:"Retour", onclick: ()=>{ try{ history.back(); }catch(_){ location.href="/"; } }})
      ),
    ));
    announceAssertive(title + ". " + subtitle);
  }

  function ensureGlobalCapabilitiesOrBlock(){
    const cap = detectClientCapabilities();
    const missing = missingCaps(cap, REQ_GLOBAL);
    if(missing.length){
      renderUnsupportedScreen({
        title: "Navigateur non supporté",
        subtitle: "Votre navigateur ne supporte pas le minimum requis pour exécuter l'application.",
        missing,
        cap,
      });
      return { ok:false, cap };
    }
    return { ok:true, cap };
  }

  function ensureExamStrictCapabilitiesOrBlock(containerEl){
    const cap = state.capabilities || detectClientCapabilities();
    const missing = missingCaps(cap, REQ_EXAM_STRICT);
    if(missing.length){
      const target = containerEl || document.getElementById("app");
      if(target) target.innerHTML = "";
      renderUnsupportedScreen({
        title: "Navigateur incompatible avec le mode examen",
        subtitle: "Le mode examen exige des APIs anti-triche et de stockage local. Utilisez un navigateur récent (Chrome/Edge/Firefox/Safari).",
        missing,
        cap,
      });
      return false;
    }
    return true;
  }

  function blockMobileIfExamMode(mode){
    const cap = state.capabilities || detectClientCapabilities();
    if(mode === "EXAM" && cap.isMobile){
      const app = document.getElementById("app");
      if(!app) return true;
      app.innerHTML = "";
      app.appendChild(el("div",{class:"card unsupported", role:"alert"},
        el("h3",{text:"Appareil non supporté"}),
        el("div",{class:"alert danger", text:"Les examens doivent être passés sur un ordinateur avec un écran d'au moins 768px de large."}),
        el("div",{class:"muted", text:`Votre appareil : largeur d'écran = ${cap.screenWidth}px`}),
        cap.userAgent ? el("div",{class:"muted", style:"word-break:break-all;", text:`UA: ${cap.userAgent}`}) : null,
        el("div",{class:"row"},
          el("button",{class:"btn", text:"Réessayer", onclick:()=>location.reload()}),
          el("button",{class:"btn", text:"Retour", onclick:()=>{ try{ history.back(); }catch(_){ location.href="/"; } }})
        ),
      ));
      announceAssertive("Appareil non supporté. Les examens doivent être passés sur un ordinateur.");
      return true;
    }
    return false;
  }


  // Base64 helpers (standard)
  function b64EncodeBytes(bytes){
    let bin = "";
    const chunk = 0x8000;
    for(let i=0;i<bytes.length;i+=chunk){
      bin += String.fromCharCode(...bytes.slice(i,i+chunk));
    }
    return btoa(bin);
  }
  function b64DecodeToBytes(b64){
    const bin = atob(b64);
    const out = new Uint8Array(bin.length);
    for(let i=0;i<bin.length;i++) out[i] = bin.charCodeAt(i);
    return out;
  }

  async function sha256B64(bytes){
    const digest = await crypto.subtle.digest("SHA-256", bytes);
    return b64EncodeBytes(new Uint8Array(digest));
  }

  function nowMs(){ return Date.now(); }

  // ---- API client ----
  const api = {
    sessionToken: null, // header mode
    authMode: "header",
    setToken(t){
      api.sessionToken = t;
      if(t) sessionStorage.setItem("qcm_session_token", t);
      else sessionStorage.removeItem("qcm_session_token");
    },
    loadToken(){
      const t = sessionStorage.getItem("qcm_session_token");
      if(t) api.sessionToken = t;
    },
    headers(extra={}){
      const h = Object.assign({}, extra);
      if(api.authMode === "header" && api.sessionToken){
        h["authorization"] = "Bearer " + api.sessionToken;
      }
      return h;
    },
    async getJson(path, extraHeaders={}){
      try{
        const res = await fetch(path, {headers: api.headers(extraHeaders)});
        if(!res.ok) throw await httpError(res);
        return await res.json();
      }catch(e){
        if(e && e.api && e.api.error && e.api.error.code === "locked_down"){
          await enterServerLockdown(e.api.error.details || {});
        }
        if(state.exam && (!navigator.onLine || e.name === "AbortError" || e instanceof TypeError)){
          await enterOfflineLockdown("fetch_failed:" + (e && e.message ? e.message : String(e)));
        }
        throw e;
      }
    },

async postJson(path, body, extraHeaders={}, timeoutMs=null){
      const ctrl = timeoutMs ? new AbortController() : null;
      const timer = timeoutMs ? setTimeout(() => ctrl.abort(), timeoutMs) : null;
      try{
        const res = await fetch(path, {
          method:"POST",
          headers: api.headers(Object.assign({"content-type":"application/json","x-request-id": (extraHeaders["x-request-id"]||extraHeaders["X-Request-Id"]||newRequestId())}, extraHeaders)),
          body: JSON.stringify(body),
          signal: ctrl ? ctrl.signal : undefined
        });
        if(!res.ok) throw await httpError(res);
        return await res.json();
      }catch(e){
        if(e && e.api && e.api.error && e.api.error.code === "locked_down"){
          await enterServerLockdown(e.api.error.details || {});
        }
        if(state.exam && (!navigator.onLine || e.name === "AbortError" || e instanceof TypeError)){
          await enterOfflineLockdown("fetch_failed:" + (e && e.message ? e.message : String(e)));
        }
        throw e;
      }finally{
        if(timer) clearTimeout(timer);
      }
    },
    async getBytes(path, extraHeaders={}){
      try{
        const res = await fetch(path, {headers: api.headers(extraHeaders)});
        if(!res.ok) throw await httpError(res);
        return new Uint8Array(await res.arrayBuffer());
      }catch(e){
        if(e && e.api && e.api.error && e.api.error.code === "locked_down"){
          await enterServerLockdown(e.api.error.details || {});
        }
        if(state.exam && (!navigator.onLine || e.name === "AbortError" || e instanceof TypeError)){
          await enterOfflineLockdown("fetch_failed:" + (e && e.message ? e.message : String(e)));
        }
        throw e;
      }
    }
  };

  
async function httpError(res){
  let j = null;
  let detail = "";
  try{
    j = await res.json();
    if(j && j.error && typeof j.error === "object"){
      detail = j.error.message || JSON.stringify(j.error);
    } else if(j && typeof j === "object"){
      detail = j.message ? String(j.message) : JSON.stringify(j);
    } else {
      detail = String(j);
    }
  }catch(_){
    detail = await res.text();
  }
  const e = new Error("HTTP " + res.status + " " + detail);
  e.status = res.status;
  e.detail = detail;
  e.api = j;
  return e;
}

  // ---- Global state ----
  const state = {
    me: null,
    lockdown_mode: false,
 // {user_id, username, role, user_storage_ns}
    view: "home",
    pendingMfa: null, // {next:"setup"|"verify", role}
    mfaSetup: null,
    exams: [],
    trainingDecks: [],
    // access link (join) context
    access: null, // {audience, exam_version_id, exam_title, state, message, constraints, kind:'token'|'code', secret}
    accessError: null,
    // exam runtime
    exam: null,

    // CDC: server-driven runtime config (heartbeat/offline budgets). Do not hardcode.
    // Fallbacks must preserve existing behavior when the server does not provide client_runtime.
    client_runtime: {
      heartbeat_interval_ms: 1000,
      offline_grace_ms: 10000,
      max_request_body_bytes: null,
      environment: null
    },
  };


  // ---- CDC runtime config helpers (Step16) ----
  function parsePositiveInt(value, fallback){
    const n = Number(value);
    if(!Number.isFinite(n) || n <= 0) return fallback;
    return Math.floor(n);
  }

  function applyClientRuntimeFromReady(ready){
    // CDC: server-driven runtime config (heartbeat/offline budgets). Do not hardcode.
    if(!ready || !ready.client_runtime) return;
    const rt = ready.client_runtime;
    state.client_runtime.heartbeat_interval_ms = parsePositiveInt(rt.heartbeat_interval_ms, 1000);
    state.client_runtime.offline_grace_ms = parsePositiveInt(rt.offline_grace_ms, 10000);
    if(rt.max_request_body_bytes != null){
      const n = Number(rt.max_request_body_bytes);
      state.client_runtime.max_request_body_bytes = Number.isFinite(n) && n > 0 ? Math.floor(n) : null;
    }
    if(typeof rt.environment === "string"){
      state.client_runtime.environment = rt.environment;
    }
  }

  // ---- Blocking overlay (offline / multi-tab) ----
  function showBlockingOverlay(title, message, reason, showRetry){
    const ov = document.getElementById("blockingOverlay");
    if(!ov) return;
    document.getElementById("overlayTitle").textContent = title;
    document.getElementById("overlayMsg").textContent = message;
    const r = document.getElementById("overlayReason");
    r.textContent = reason ? ("Raison: " + reason) : "";
    const btn = document.getElementById("overlayRetryBtn");
    btn.classList.toggle("hidden", !showRetry);
    ov.classList.remove("hidden");
    // Accessibility: focus dialog and announce.
    try{ announceAssertive(title + ". " + message); }catch(_){ }
    try{
      const card = ov.querySelector('.overlay-card');
      if(showRetry) btn.focus();
      else if(card) card.focus();
    }catch(_){/* ignore */}
    // Disable navigation to avoid accidental DOM re-render.
    $$(".navbtn").forEach(b => { b.disabled = true; });
  }

  function hideBlockingOverlay(){
    const ov = document.getElementById("blockingOverlay");
    if(!ov) return;
    ov.classList.add("hidden");
    $$(".navbtn").forEach(b => { b.disabled = false; });
  }

  function lockUI(reason){
    // Must be blocking: no questions in DOM.
    const app = $("#app");
    if(app) app.innerHTML = "";
    showBlockingOverlay("Hors ligne", "Hors ligne — reconnexion…", reason || "", true);
  }

  function lockSecondaryTab(reason){
    const app = $("#app");
    if(app) app.innerHTML = "";
    showBlockingOverlay("Onglet secondaire", "Un autre onglet est déjà actif pour cet examen.", reason || "multi_tab", false);
  }

  // exam structure:
  // exam = {
  //   exam_version_id, attempt_id, writer_token,
  //   window_size, duration_ms, started_at_ms, serverNowAtReadyMs, clientNowAtReadyMs,
  //   max_progress, seq, lastServerAckSeq,
  //   packBytes, manifest, blocks,
  //   windowKeysByIdx: Map<idx, Uint8Array(window_key_raw)>,
  //   plainWindow: Map<idx, object>,
  //   answers: Map<question_index, {choice_id? , choice_ids?}>,
  //   autosaveQueue: Set<question_index>,
  //   heartbeatTimer: timer id,
  //   lockOverlay: boolean,
  //   violations: number
  // }

  // ---- Routing/UI ----
  function setView(v){ state.view = v; render(); }

  // nav buttons
  $("#navHome").addEventListener("click", () => setView("home"));
  $("#navExam").addEventListener("click", () => setView("exam"));
  $("#navTraining").addEventListener("click", () => setView("training"));
  $("#navAdmin").addEventListener("click", () => setView("admin"));
  $("#navGrader").addEventListener("click", () => setView("grader"));
  $("#logoutBtn").addEventListener("click", async () => { await doLogout(); });

  const retryBtn = document.getElementById("overlayRetryBtn");
  if(retryBtn){
    retryBtn.addEventListener("click", async () => {
      try{

        let saved = loadExamSession();
        if(state.lockdown_mode && saved){
          // Revalidation gate (server-authoritative). UI stays blocked until server allows.
          try{
            const resp = await api.postJson(
              "/exam/" + encodeURIComponent(saved.exam_version_id) + "/resume",
              { attempt_id: saved.attempt_id }
            );
            if(resp && resp.ok){
              state.lockdown_mode = false;
              const btn = document.getElementById("overlayRetryBtn");
              if(btn) btn.textContent = "Réessayer";
              hideBlockingOverlay();
              await resumeExamFromSession(saved);
              return;
            }
          }catch(e){
            // enterServerLockdown() already keeps us blocked
            return;
          }
          return; // keep blocked if not revalidated
        }

        if(saved){
          hideBlockingOverlay();
          await resumeExamFromSession(saved);
        } else {
          window.location.reload();
        }
      }catch(e){
        // still blocked
        showBlockingOverlay("Hors ligne", "Hors ligne — reconnexion…", String(e && e.message ? e.message : e), true);
      }
    });
  }

  function setMeBadge(){
    const b = $("#meBadge");
    const lo = $("#logoutBtn");
    if(state.me){
      b.textContent = state.me.username + " · " + state.me.role;
      b.classList.remove("hidden");
      lo.classList.remove("hidden");
    } else {
      b.classList.add("hidden");
      lo.classList.add("hidden");
    }
  }

  async function doLogout(){
    // header mode: just forget token and wipe client-only stores for training
    api.setToken(null);
    state.me = null;
    state.pendingMfa = null;
    state.mfaSetup = null;
    await purgeExamClientState("logout");
    setMeBadge();
    setView("home");
  }

  async function loadMe(){
    try{
      const me = await api.getJson("/me");
      state.me = me;
    }catch(_){
      state.me = null;
    }
    setMeBadge();
  }

  // ---- Exam pack format parse ----
  
  function parseExpk(packBuf){
    // EXPK v1 binary format (server pack.rs):
    // magic[8]="EXPKv1\0\0" + version(u16 LE)=1 + reserved(u16 LE)=0
    // + manifest_len(u32 LE) + blocks_count(u32 LE) + manifest_bytes
    // then blocks: nonce[12] + ct_len(u32 LE) + ct[ct_len]
    if(!(packBuf instanceof ArrayBuffer)) throw new Error("parseExpk: ArrayBuffer attendu");
    const u8 = new Uint8Array(packBuf);
    if(u8.byteLength < 20) throw new Error("Pack trop court");
    const MAGIC = [0x45,0x58,0x50,0x4b,0x76,0x31,0x00,0x00]; // 'EXPKv1\0\0'
    for(let i=0;i<MAGIC.length;i++){
      if(u8[i] !== MAGIC[i]) throw new Error("Pack invalide (magic)");
    }
    const dv = new DataView(packBuf);
    const version = dv.getUint16(8, true);
    if(version !== 1) throw new Error("Pack version non supportée");
    // reserved u16 at 10
    const manifestLen = dv.getUint32(12, true);
    const blocksCount = dv.getUint32(16, true);
    const manifestStart = 20;
    const manifestEnd = manifestStart + manifestLen;
    if(manifestEnd > u8.byteLength) throw new Error("Pack invalide (manifest dépasse)");
    const manifestJson = new TextDecoder().decode(u8.subarray(manifestStart, manifestEnd));
    const manifest = JSON.parse(manifestJson);

    const blocks = [];
    let off = manifestEnd;
    for(let i=0;i<blocksCount;i++){
      if(off + 12 + 4 > u8.byteLength) throw new Error("Pack invalide (blocks tronqués)");
      const nonce = u8.subarray(off, off+12);
      off += 12;
      const ctLen = dv.getUint32(off, true);
      off += 4;
      const ctOff = off;
      off += ctLen;
      if(off > u8.byteLength) throw new Error("Pack invalide (ciphertext dépasse)");
      blocks.push({ nonce, ct_offset: ctOff, ct_len: ctLen });
    }

    return { manifest, blocks, packBuf };
  }

  function i64ToLeBytes(n){
    const b = new ArrayBuffer(8);
    const dv = new DataView(b);
    dv.setBigInt64(0, BigInt(n), true);
    return new Uint8Array(b);
  }

  function aadBytes(exam_version_id, attempt_id, blockIndex){
    // MUST match pack.rs exactly.
    const s = "EXPK|v=1|exam_version_id=" + exam_version_id
      + "|attempt_id=" + attempt_id
      + "|block_index=" + blockIndex
      + "|schema_hash=question_block_v1";
    return new TextEncoder().encode(s);
  }

  async function deriveBlockKeyBytes(windowKeyBytes, blockIndex){
    const baseKey = await crypto.subtle.importKey(
      "raw",
      windowKeyBytes,
      "HKDF",
      false,
      ["deriveBits"]
    );
    const salt = i64ToLeBytes(blockIndex);
    const info = new TextEncoder().encode("block_key_v1");
    const bits = await crypto.subtle.deriveBits(
      {name:"HKDF", hash:"SHA-256", salt, info},
      baseKey,
      256
    );
    return new Uint8Array(bits);
  }

  async function decryptBlock(blockIndex, windowKeyBytes){
    const ex = state.exam;
    if(!ex) throw new Error("no exam");
    const block = ex.blocks[blockIndex];
    if(!block) throw new Error("block missing");
    // CDC: per-item key delivery. Caller must provide key for this blockIndex.
const blockKeyBytes = await deriveBlockKeyBytes(windowKeyBytes, blockIndex);
    const aesKey = await crypto.subtle.importKey(
      "raw",
      blockKeyBytes,
      {name:"AES-GCM"},
      false,
      ["decrypt"]
    );
    const ct = new Uint8Array(ex.packBuf, block.ct_offset, block.ct_len);
    const aad = aadBytes(ex.exam_version_id, ex.attempt_id, blockIndex);
    const ptBuf = await crypto.subtle.decrypt(
      {name:"AES-GCM", iv: block.nonce, additionalData: aad, tagLength: 128},
      aesKey,
      ct
    );
    return JSON.parse(new TextDecoder().decode(new Uint8Array(ptBuf)));
  }

function getQuestion(idx){
  const ex = state.exam;
  if(!ex) return null;
  return ex.plainWindow.get(idx) || null;
}


  function trimDecryptedSurface(){
    const ex = state.exam;
    if(!ex) return;
    const w = ex.current_window;
    if(!w) return;
    const from = w.from, to = w.to;
    // Purge keys and plaintext strictly outside [from..to]
    if(ex.windowKeysByIdx){
      for(const k of Array.from(ex.windowKeysByIdx.keys())){
        if(k < from || k > to) ex.windowKeysByIdx.delete(k);
      }
    }
    if(ex.plainWindow){
      for(const k of Array.from(ex.plainWindow.keys())){
        if(k < from || k > to) ex.plainWindow.delete(k);
      }
    }
}



  async function hkdfAesKey(rawKeyBytes, infoStr){
    // rawKeyBytes: Uint8Array (32)
    const baseKey = await crypto.subtle.importKey(
      "raw",
      rawKeyBytes,
      "HKDF",
      false,
      ["deriveKey"]
    );
    const info = new TextEncoder().encode(infoStr);
    const salt = new Uint8Array([]);
    return await crypto.subtle.deriveKey(
      {name:"HKDF", hash:"SHA-256", salt, info},
      baseKey,
      {name:"AES-GCM", length:256},
      false,
      ["decrypt"]
    );
  }

  async function decryptQuestionBlock(exam_version_id, attempt_id, windowKeyBytes, blockIndex, block){
    const aadStr = "EXPK|v=1|exam_version_id=" + exam_version_id + "|attempt_id=" + attempt_id + "|block_index=" + blockIndex;
    const aad = new TextEncoder().encode(aadStr);
    const aesKey = await hkdfAesKey(windowKeyBytes, "block_key_v1|block_index=" + blockIndex);
    const ptBuf = await crypto.subtle.decrypt(
      {name:"AES-GCM", iv: block.nonce, additionalData: aad, tagLength: 128},
      aesKey,
      block.ct
    );
    const pt = new TextDecoder().decode(new Uint8Array(ptBuf));
    return JSON.parse(pt);
  }

  function qTypeCode(qtype){
    if(qtype === "SCQ") return 1;
    if(qtype === "MCQ") return 2;
    if(qtype === "TF") return 3;
    return 0;
  }

  function encodeU16LE(n){
    const b = new Uint8Array(2);
    const dv = new DataView(b.buffer);
    dv.setUint16(0, n, true);
    return b;
  }
  function encodeU32LE(n){
    const b = new Uint8Array(4);
    const dv = new DataView(b.buffer);
    dv.setUint32(0, n, true);
    return b;
  }

  async function answersCommitmentB64(exam){
    const enc = new TextEncoder();
    const parts = [];
    const order = exam.manifest.blocks; // meta blocks array in order
    for(let i=0;i<order.length;i++){
      const meta = order[i];
      const qid = meta.question_id;
      const qtype = meta.qtype;
      const qidBytes = enc.encode(qid);
      parts.push(encodeU16LE(qidBytes.length));
      parts.push(qidBytes);
      parts.push(new Uint8Array([qTypeCode(qtype)]));
      const ans = exam.answers.get(i);
      if(qtype === "MCQ"){
        let ids = [];
        if(ans && Array.isArray(ans.choice_ids)) ids = ans.choice_ids.slice();
        ids.sort();
        parts.push(encodeU16LE(ids.length));
        for(const cid of ids){
          const b = enc.encode(cid);
          parts.push(encodeU16LE(b.length));
          parts.push(b);
        }
      } else {
        const cid = ans && ans.choice_id ? ans.choice_id : "";
        const b = enc.encode(cid);
        parts.push(encodeU16LE(b.length));
        parts.push(b);
      }
    }
    // concat
    let totalLen = 0;
    for(const p of parts) totalLen += p.length;
    const out = new Uint8Array(totalLen);
    let off = 0;
    for(const p of parts){ out.set(p, off); off += p.length; }
    return await sha256B64(out);
  }

  // ---- Exam workflow ----

  function examStorageKey(){
    return "qcm_exam_active";
  }

  function pendingPreopenKey(exam_version_id){
    return "qcm_preopen_pending:" + String(exam_version_id||"");
  }
  function savePendingPreopen(p){
    try{
      const evId = p && p.exam_version_id ? String(p.exam_version_id) : "";
      if(!evId) return;
      const safe = {attempt_id: p.attempt_id, pack_url: p.pack_url, saved_at_ms: nowMs()};
      sessionStorage.setItem(pendingPreopenKey(evId), JSON.stringify(safe));
    }catch(_){}
  }
  function loadPendingPreopen(exam_version_id){
    try{
      const raw = sessionStorage.getItem(pendingPreopenKey(exam_version_id));
      if(!raw) return null;
      const j = JSON.parse(raw);
      if(!j || !j.attempt_id || !j.pack_url) return null;
      return j;
    }catch(_){ return null; }
  }
  function clearPendingPreopen(exam_version_id){
    try{ sessionStorage.removeItem(pendingPreopenKey(exam_version_id)); }catch(_){}
  }


  function saveExamSession(exam){
    const safe = {
      exam_version_id: exam.exam_version_id,
      attempt_id: exam.attempt_id,
      pack_url: exam.pack_url,
      window_size: exam.window_size,
      duration_ms: exam.duration_ms,
      started_at_ms: exam.started_at_ms,
      max_progress: exam.max_progress,
      seq: exam.seq,
      lastServerAckSeq: exam.lastServerAckSeq,
      violations: exam.violations || 0
    };
    sessionStorage.setItem(examStorageKey(), JSON.stringify(safe));
  }

  function loadExamSession(){
    try{
      const raw = sessionStorage.getItem(examStorageKey());
      if(!raw) return null;
      return JSON.parse(raw);
    }catch(_){ return null; }
  }

  async function cachePack(attempt_id, pack_url, bytes){
    const cacheName = "qcm_exam_pack_" + attempt_id;
    const cache = await caches.open(cacheName);
    // store as Response
    await cache.put(pack_url, new Response(bytes, {headers: {"content-type":"application/octet-stream"}}));
  }
  async function loadCachedPack(attempt_id, pack_url){
    const cacheName = "qcm_exam_pack_" + attempt_id;
    const cache = await caches.open(cacheName);
    const res = await cache.match(pack_url);
    if(!res) return null;
    return new Uint8Array(await res.arrayBuffer());
  }

  async function deleteAllIdbBestEffort(){
    try{
      if(indexedDB && typeof indexedDB.databases === "function"){
        const dbs = await indexedDB.databases();
        for(const db of (dbs || [])){
          if(db && db.name) indexedDB.deleteDatabase(db.name);
        }
      }else{
        // Best-effort: known names (none by design in EXAMEN)
      }
    }catch(_){ /* ignore */ }
  }

  function wipeBytesBestEffort(u8){
    try{
      if(u8 && u8.byteLength) u8.fill(0);
    }catch(_){/* ignore */}
  }

  async function purgeExamClientState(reason, opts={}){
    // opts:
    // - keepSession: keep the non-sensitive resume pointer (attempt_id, exam_version_id)
    // - keepToken: keep session token (auth)
    const keepSession = !!opts.keepSession;

    const ex = state.exam;
    if(ex && ex.heartbeatTimer){ clearTimeout(ex.heartbeatTimer); clearInterval(ex.heartbeatTimer); ex.heartbeatTimer = null; }
    try{
      if(ex && ex._tab){
        if(ex._tab.ch) ex._tab.ch.close();
        if(ex._tab.lockTimer) clearInterval(ex._tab.lockTimer);
        if(ex._tab.onStorage) window.removeEventListener("storage", ex._tab.onStorage);
        if(ex._tab.lockKey && ex._tab.mode === "ls"){
          try{
            const cur = JSON.parse(localStorage.getItem(ex._tab.lockKey) || "null");
            if(cur && cur.tabId === ex._tab.id) localStorage.removeItem(ex._tab.lockKey);
          }catch(_){/* ignore */}
        }
      }
    }catch(_){/* ignore */}

    // Purge sensitive in-memory (RAM)
    try{
      if(ex){
        if(ex.windowKeysByIdx){
          for(const v of ex.windowKeysByIdx.values()) wipeBytesBestEffort(v);
          ex.windowKeysByIdx.clear();
        }
        if(ex.plainWindow) ex.plainWindow.clear();
        if(ex.windowKeys) ex.windowKeys.clear();
        if(ex.heartbeatKey) ex.heartbeatKey = null;
        if(ex.heartbeat_secret_b64) ex.heartbeat_secret_b64 = null;

        // Best effort wipe pack buffer
        if(ex.packBuf instanceof ArrayBuffer){
          wipeBytesBestEffort(new Uint8Array(ex.packBuf));
          ex.packBuf = new ArrayBuffer(0);
        }
      }
    }catch(_){/* ignore */}

    // Remove questions DOM
    const appEl = $("#app");
    if(appEl) appEl.innerHTML = "";

    // Purge caches (encrypted pack included) - required on offline purge
    try{
      const keys = await caches.keys();
      for(const k of keys){
        if(k.startsWith("qcm_exam_pack_") || k.startsWith("qcm_exam_temp_")){
          await caches.delete(k);
        }
      }
    }catch(_){/* ignore */}

    await deleteAllIdbBestEffort();

    // Keep or drop resume pointer
    if(!keepSession){
      sessionStorage.removeItem(examStorageKey());
    }

    // Drop runtime
    state.exam = null;

    console.warn("purgeExamClientState:", reason);
  }



  function parseJoinFromUrl(){
    try{
      const u = new URL(window.location.href);
      const join = u.searchParams.get("join");
      const code = u.searchParams.get("code");
      // support hash form: #join=... or #code=...
      const h = (u.hash || "").replace(/^#/, "");
      const hp = new URLSearchParams(h);
      const joinH = hp.get("join");
      const codeH = hp.get("code");
      return {token: join || joinH || null, code: code || codeH || null};
    }catch(_){
      return {token:null, code:null};
    }
  }

  function clearJoinFromUrl(){
    try{
      const u = new URL(window.location.href);
      u.searchParams.delete("join");
      u.searchParams.delete("code");
      // if hash carries join/code, drop hash entirely to avoid leaks
      if(u.hash && (u.hash.includes("join=") || u.hash.includes("code="))){
        u.hash = "";
      }
      const qs = u.searchParams.toString();
      history.replaceState({}, "", u.pathname + (qs ? ("?" + qs) : "") + u.hash);
    }catch(_){}
  }

  function normalizeAccessCode(code){
    const s = (code||"").toUpperCase().replace(/[^A-Z0-9]/g, "");
    if(s.length === 8) return s.slice(0,4) + "-" + s.slice(4);
    return s;
  }

  async function resolveAccess(input){
    state.accessError = null;
    try{
      const resp = await api.postJson("/public/resolve_access", input, {}, 8000);
      if(resp && resp.ok){
        state.access = {
          audience: resp.audience,
          exam_version_id: resp.exam_version_id,
          exam_title: resp.exam_title,
          state: resp.state,
          message: resp.message,
          constraints: resp.constraints,
          kind: input.token ? "token" : "code",
          secret: input.token ? input.token : input.code,
        };
        return true;
      }else{
        state.access = null;
        state.accessError = (resp && resp.message) ? resp.message : "Accès invalide ou expiré.";
        return false;
      }
    }catch(e){
      state.access = null;
      state.accessError = "Impossible de valider l'accès (réseau).";
      return false;
    }
  }

  function accessHeadersFor(audience, exam_version_id){
    const a = state.access;
    if(!a) return {};
    if(!a.secret) return {};
    if(a.audience !== audience) return {};
    if(a.exam_version_id !== exam_version_id) return {};
    if(a.kind === "token") return {"X-Access-Token": a.secret};
    if(a.kind === "code") return {"X-Access-Code": a.secret};
    return {};
  }

  function renderHome(){
    const app = $("#app");
    app.innerHTML = "";
    app.appendChild(el("div", {class:"card"},
      el("div", {class:"big", text:"Bienvenue"}),
      el("p", {class:"muted", text:"Cette plateforme propose un mode EXAMEN (anti-fuite des réponses) et un mode TRAINING (feedback immédiat, import/export JSON v1)."}),
      el("p", {class:"muted", text:"Astuce: utilisez HTTP en local (par défaut). TLS optionnel via gen_cert.ps1."})
    ));

    // Code d'accès manuel
    const codeCard = el("div",{class:"card"},
      el("h3",{text:"J’ai un code d’accès"}),
      el("div",{class:"muted", text:"Entrez votre code (ex: K7Q9-2MFD) ou utilisez un lien /join/..."}),
    );
    const codeRow = el("div",{class:"row"});
    const codeInput = el("input",{placeholder:"K7Q9-2MFD"});
    const codeBtn = el("button",{class:"btn", text:"Accéder", onclick: async()=>{
      const c = normalizeAccessCode(codeInput.value);
      if(!c){ alert("Code requis."); return; }
      const ok = await resolveAccess({code: c});
      render();
      if(ok){
        // Reste sur Home, l'utilisateur choisit "Se connecter".
      }
    }});
    codeRow.appendChild(codeInput);
    codeRow.appendChild(codeBtn);
    codeCard.appendChild(codeRow);
    app.appendChild(codeCard);

    // Accès détecté (join ou code validé)
    if(state.access || state.accessError){
      const a = state.access;
      const card = el("div",{class:"card"},
        el("h3",{text:"Accès examen détecté"}),
      );
      if(state.accessError){
        card.appendChild(el("div",{class:"alert danger", text: state.accessError}));
      }
      if(a){
        card.appendChild(el("div",{class:"muted", text:`Audience: ${a.audience} · Examen: ${a.exam_title || a.exam_version_id} · État: ${a.state || "?"}`}));
        if(a.message) card.appendChild(el("div",{class:"alert warn", text: a.message}));
        if(a.constraints){
          const rem = (a.constraints.remaining_uses==null) ? "illimité" : (""+a.constraints.remaining_uses);
          card.appendChild(el("div",{class:"muted", text:`Usages restants: ${rem}`}));
        }
        const wantRole = (a.audience === "grader") ? "grader" : "student";
        const btn = el("button",{class:"btn", text:"Se connecter", onclick: ()=>{
          // Pré-sélection du rôle sur le formulaire
          const sel = document.getElementById("loginRole");
          if(sel){ sel.value = wantRole; }
          setView("home");
        }});
        card.appendChild(el("div",{class:"spacer"}));
        card.appendChild(btn);
      }
      app.appendChild(card);
    }

    app.appendChild(renderLoginCard());
  }

  function renderLoginCard(){
    const card = el("div", {class:"card"});
    card.appendChild(el("h3", {text:"Connexion"}));
    const row = el("div", {class:"row"});
    const col = el("div", {class:"col"});
    const form = el("div", {});
    
    // Unified login - no role selector
    const user = el("input", {id:"loginUser", placeholder:"Email, username ou n° étudiant"});
    const pass = el("input", {id:"loginPass", placeholder:"Mot de passe", type:"password"});
    const btn = el("button", {class:"btn", text:"Se connecter", onclick: async () => {
      await doUnifiedLogin(user.value, pass.value, card);
    }});
    
    form.appendChild(el("label",{text:"Identifiant"})); form.appendChild(user);
    form.appendChild(el("label",{text:"Mot de passe"})); form.appendChild(pass);
    form.appendChild(el("div", {class:"spacer"}));
    form.appendChild(btn);
    col.appendChild(form);
    row.appendChild(col);
    card.appendChild(row);

    const hint = el("div",{class:"alert warn"},
      el("div",{text:"Mode header (token) par défaut: le token reste en sessionStorage."}),
      el("div",{class:"muted", text:"En production: activer TLS + cookies Secure/HttpOnly, et MFA hors v1."})
    );
    card.appendChild(hint);
    return card;
  }

  async function doUnifiedLogin(identifier, password, card){
    try{
      // Unified endpoint for all roles
      const resp = await api.postJson("/login", {identifier, password});
      if(resp && resp.session_token){
        api.setToken(resp.session_token);
      }
      // MFA flow for admin/grader: login is not complete yet.
      if(resp && resp.mfa_next){
        state.pendingMfa = {next: resp.mfa_next, role: resp.role};
        state.me = null;
        setMeBadge();
        if(resp.mfa_next === "setup") setView("mfa_setup");
        else setView("mfa_verify");
        return;
      }
      await loadMe();
      card.appendChild(el("div",{class:"alert ok", text:"Connecté."}));
      
      // Automatic redirection based on role returned from backend
      const role = resp.role;
      
      // Si un accès (join/code) est présent, on force la vue correspondante (sans autostart).
      if(state.access && state.access.audience === "student" && role === "student") { setView("exam"); return; }
      if(state.access && state.access.audience === "grader" && role === "grader") { setView("grader"); return; }
      
      if(role === "admin") setView("admin");
      else if(role === "grader") setView("grader");
      else setView("exam"); // student by default
    }catch(e){
      card.appendChild(el("div",{class:"alert danger", text:"Erreur: " + e.message}));
    }
  }

  // Legacy function kept for backward compatibility (deprecated)
  async function doLogin(role, username, password, card){
    try{
      const path = role === "admin" ? "/admin/login" : (role === "grader" ? "/grader/login" : "/login");
      const resp = await api.postJson(path, {username, password});
      if(resp && resp.session_token){
        api.setToken(resp.session_token);
      }
      // MFA flow for admin/grader: login is not complete yet.
      if(resp && resp.mfa_next){
        state.pendingMfa = {next: resp.mfa_next, role};
        state.me = null;
        setMeBadge();
        if(resp.mfa_next === "setup") setView("mfa_setup");
        else setView("mfa_verify");
        return;
      }
      await loadMe();
      card.appendChild(el("div",{class:"alert ok", text:"Connecté."}));
      // Si un accès (join/code) est présent, on force la vue correspondante (sans autostart).
      if(state.access && state.access.audience === "student" && role === "student") { setView("exam"); return; }
      if(state.access && state.access.audience === "grader" && role === "grader") { setView("grader"); return; }
      if(role === "student") setView("exam");
      if(role === "admin") setView("admin");
      if(role === "grader") setView("grader");
    }catch(e){
      card.appendChild(el("div",{class:"alert danger", text:"Erreur: " + e.message}));
    }
  }

  // ---- EXAM view ----
  async function renderExam(){
    const app = $("#app");
    app.innerHTML = "";

    // CDC Step23: EXAM strict browser gating
    if(!ensureExamStrictCapabilitiesOrBlock(app)) return;
    
    // CDC: Mobile device blocking for EXAM mode
    if(blockMobileIfExamMode("EXAM")) return;

    const me = state.me;
    if(!me || me.role !== "student"){
      app.appendChild(el("div",{class:"card"},
        el("h3",{text:"Examen"}),
        el("div",{class:"alert warn", text:"Connectez-vous en tant qu'étudiant."})
      ));
      app.appendChild(renderLoginCard());
      return;
    }

    // If we have a running exam session, offer resume
    const saved = loadExamSession();
    if(saved && !state.exam){
      const resumeCard = el("div",{class:"card"},
        el("h3",{text:"Reprendre une tentative"}),
        el("div",{class:"muted", text:"Tentative détectée en sessionStorage."}),
        el("button",{class:"btn", text:"Reprendre", onclick: async () => { await resumeExamFromSession(saved); }})
      );
      app.appendChild(resumeCard);
    }

    
    // Access link mode — verrouillage sur l'examen ciblé (étudiant)
    if(state.access && state.access.audience === "student"){
      const a = state.access;
      const accessCard = el("div",{class:"card"});
      accessCard.appendChild(el("h3",{text:"Accès dédié actif"}));

      // Robustesse: accès partiel
      if(!a || !a.exam_version_id){
        accessCard.appendChild(el("div",{class:"alert danger", text:"Accès incomplet (exam_version_id manquant)."}));
        accessCard.appendChild(el("button",{class:"btn", text:"Retirer l’accès dédié", onclick: ()=>{ state.access=null; state.accessError=null; render(); }}));
        app.appendChild(accessCard);
        return;
      }

      const evId = a.exam_version_id;
      accessCard.appendChild(el("div",{text:(a.exam_title || "Examen") + " · " + evId}));

      if(a.constraints){
        if(a.constraints.expires_at_ms){
          accessCard.appendChild(el("div",{class:"muted", text:"Expire: " + new Date(a.constraints.expires_at_ms).toISOString()}));
        }
        if(a.constraints.remaining_uses != null){
          accessCard.appendChild(el("div",{class:"muted", text:"Usages restants: " + String(a.constraints.remaining_uses)}));
        } else if(a.constraints.max_uses === 0){
          accessCard.appendChild(el("div",{class:"muted", text:"Usages: illimité"}));
        }
      }
      if(a.message) accessCard.appendChild(el("div",{class:"alert warn", text: a.message}));

      const box = el("div",{});
      accessCard.appendChild(el("div",{class:"spacer"}));
      accessCard.appendChild(box);

      // Si le secret a déjà été effacé côté client, on bloque un nouveau PREOPEN depuis ce navigateur.
      // Exception UX: si un PREOPEN est déjà en attente (pack en cache + attempt_id), autoriser READY.
      if(!a.secret){
        const pending = loadPendingPreopen(evId);
        if(pending){
          accessCard.appendChild(el("div",{class:"alert ok", text:"Pack déjà pré-téléchargé sur ce navigateur."}));
          const btnReady = el("button",{class:"btn", text:"Démarrer (READY)", onclick: async()=>{
            box.innerHTML = "";
            await startExamReady(evId, pending.attempt_id, {pack_url: pending.pack_url}, box);
          }});
          accessCard.appendChild(btnReady);
        } else {
          accessCard.appendChild(el("div",{class:"alert warn", text:"Accès déjà utilisé sur ce navigateur / recharger un nouveau lien."}));
        }
        accessCard.appendChild(el("div",{class:"spacer"}));
        accessCard.appendChild(el("button",{class:"btn", text:"Retirer l’accès dédié", onclick: ()=>{ state.access=null; state.accessError=null; render(); }}));
        app.appendChild(accessCard);
        return;
      }

      const btnPreopen = el("button",{class:"btn", text:"Pré-télécharger (PREOPEN)", onclick: async()=>{
        box.innerHTML = "";
        await preopenExam(evId, box);
      }});
      accessCard.appendChild(btnPreopen);
      accessCard.appendChild(el("div",{class:"muted", text:"Mode accès dédié: la liste complète des examens est masquée."}));
      app.appendChild(accessCard);
      return;
    }

    // Accès détecté mais mauvais rôle (ex: lien correcteur alors qu'on est connecté étudiant)
    if(state.access && state.access.audience === "grader"){
      const a = state.access;
      const warn = el("div",{class:"card"},
        el("h3",{text:"Accès dédié détecté"}),
        el("div",{class:"alert warn", text:"Cet accès est destiné à un correcteur. Déconnectez-vous et connectez-vous en tant que correcteur."}),
        el("div",{class:"muted", text:"Examen: " + ((a && (a.exam_title||a.exam_version_id)) ? (a.exam_title||a.exam_version_id) : "?")})
      );
      app.appendChild(warn);
    }

const card = el("div",{class:"card"});
    card.appendChild(el("h3",{text:"Examens disponibles"}));
    const list = el("div",{});
    card.appendChild(list);
    app.appendChild(card);

    try{
      const exams = await api.getJson("/public/exams");
      state.exams = exams;
      if(!exams.length){
        list.appendChild(el("div",{class:"muted", text:"Aucun examen publié."}));
      } else {
        for(const ev of exams){
          const row = el("div",{class:"card"},
            el("div",{text: ev.title + " (" + ev.state + ")"}),
            el("div",{class:"muted", text: "Questions: " + ev.question_count + " · durée(ms): " + ev.duration_ms}),
            el("button",{class:"btn", text:"Pré-télécharger (PREOPEN)", onclick: async () => { await preopenExam(ev.exam_version_id, row); }})
          );
          list.appendChild(row);
        }
      }
    }catch(e){
      list.appendChild(el("div",{class:"alert danger", text:"Erreur chargement: " + e.message}));
    }
  }

  async function preopenExam(exam_version_id, container){
    try{
      const extra = accessHeadersFor("student", exam_version_id);
      const resp = await api.postJson("/exam/" + encodeURIComponent(exam_version_id) + "/preopen", {}, extra);
      // Minimiser l’exposition du token/code en mémoire après consommation.
      if(state.access && state.access.audience==="student" && state.access.exam_version_id===exam_version_id) state.access.secret = null;
      const bytes = await api.getBytes(resp.pack_url);
      await cachePack(resp.attempt_id, resp.pack_url, bytes);
      savePendingPreopen({exam_version_id, attempt_id: resp.attempt_id, pack_url: resp.pack_url});
      container.appendChild(el("div",{class:"alert ok", text:"Pack téléchargé. Tentative: " + resp.attempt_id}));
      container.appendChild(el("button",{class:"btn", text:"Démarrer (READY)", onclick: async () => { await startExamReady(exam_version_id, resp.attempt_id, resp, container); }}));
    }catch(e){
      container.appendChild(el("div",{class:"alert danger", text:"Préopen échoué: " + e.message}));
    }
  }

  async function startExamReady(exam_version_id, attempt_id, preopenResp, container){
    // CDC Step23: EXAM strict browser gating (start/resume/refresh)
    if(!ensureExamStrictCapabilitiesOrBlock(container)) return;
    
    // CDC: Mobile device blocking for EXAM mode
    if(blockMobileIfExamMode("EXAM")) return;

    try{
      // load pack from cache
      const bytes = await loadCachedPack(attempt_id, preopenResp.pack_url);
      if(!bytes) throw new Error("Pack introuvable en cache.");
      const parsed = parseExpk(bytes.buffer);

      // READY only when UI is ready: official T0 is server response
      const ready = await api.postJson("/exam/" + encodeURIComponent(exam_version_id) + "/ready", {attempt_id, client_now_ms: nowMs()});

      // CDC Step16: apply server-driven client_runtime on every /ready response
      applyClientRuntimeFromReady(ready);

      state.exam = {
        exam_version_id,
        attempt_id,
        writer_token: ready.writer_token,
        heartbeat_secret_b64: ready.heartbeat_secret_b64,
        heartbeatSeq: 1,
        heartbeatKey: null,
        window_size: ready.window_size,
        duration_ms: ready.duration_ms,
        started_at_ms: ready.started_at_ms,
        serverNowSyncMs: ready.server_now_ms,
        perfNowSyncMs: performance.now(),
        server_time_offset_ms: ready.server_time_offset_ms,
        max_progress: ready.max_progress,
        seq: 1,
        lastServerAckSeq: 0,
        pack_url: preopenResp.pack_url,
        packBuf: parsed.packBuf,
        manifest: parsed.manifest,
        blocks: parsed.blocks,
        windowKeysByIdx: new Map(),
        plainWindow: new Map(),
        answers: new Map(),
        autosaveQueue: new Set(),
        autosave_inflight: null, // {requestId, client_seq, client_now_ms, answers, hmac_b64, attempts, createdAtMs}
        unlock_inflight: null, // {requestId, windowIdOrIdx, payloadHash, createdAtMs, tries}
        autosave_pending: new Map(), // question_index -> answer_json
        autosave_worker_running: false,
        violations: 0
      };

// Import heartbeat secret into an in-memory HMAC key (never persisted).
      try{
        const secretBytes = b64DecodeToBytes(ready.heartbeat_secret_b64);
        state.exam.heartbeatKey = await crypto.subtle.importKey(
          "raw",
          secretBytes,
          {name:"HMAC", hash:"SHA-256"},
          false,
          ["sign"]
        );
      }catch(e){
        throw new Error("Import heartbeat secret échoué: " + e.message);
      }
      saveExamSession(state.exam);

      await installExamMonitors();
      startHeartbeat();
      await ensureIdxUnlocked(0);
      renderExamRuntime();
    }catch(e){
      container.appendChild(el("div",{class:"alert danger", text:"READY échoué: " + e.message}));
    }
  }

  async function resumeExamFromSession(saved){
    try{
      // Vérifie l'état serveur + recharge le pack depuis le cache local
      const status = await api.getJson(
        "/exam/" + encodeURIComponent(saved.exam_version_id) + "/status?attempt_id=" + encodeURIComponent(saved.attempt_id)
      );
      if(status.state === "SEALED" || status.state === "AUTO_SEALED"){
        await purgeExamClientState("sealed");
        alert("Tentative scellée. Consultez le reçu côté serveur.");
        return;
      }

      const pack_url = saved.pack_url || ("/packs/" + saved.attempt_id);
      let bytes = await loadCachedPack(saved.attempt_id, pack_url);
      if(!bytes){
        // Après une purge offline, on re-télécharge le pack chiffré.
        bytes = await api.getBytes(pack_url);
        await cachePack(saved.attempt_id, pack_url, bytes);
      }
      const parsed = parseExpk(bytes.buffer);

      // Writer-token = mémoire uniquement. Après refresh: on ré-appelle /ready (idempotent sur le timer).
      const ready = await api.postJson(
        "/exam/" + encodeURIComponent(saved.exam_version_id) + "/ready",
        {attempt_id: saved.attempt_id, client_now_ms: nowMs()}
      );

      // CDC Step16: apply server-driven client_runtime on every /ready response
      applyClientRuntimeFromReady(ready);

      const now = nowMs();
      const nextSeq = Math.max((saved.seq || 1), (status.last_server_ack_seq || 0) + 1);

      state.exam = {
        exam_version_id: saved.exam_version_id,
        attempt_id: saved.attempt_id,
        writer_token: ready.writer_token,
        heartbeat_secret_b64: ready.heartbeat_secret_b64,
        heartbeatSeq: 1,
        heartbeatKey: null,
        window_size: ready.window_size,
        duration_ms: ready.duration_ms,
        started_at_ms: ready.started_at_ms,
        serverNowSyncMs: ready.server_now_ms,
        perfNowSyncMs: performance.now(),
        server_time_offset_ms: ready.server_time_offset_ms,
        max_progress_idx: (status.max_progress_idx ?? status.max_progress ?? 0),
        current_idx: (status.current_idx ?? 0),
        current_window: null,
        seq: nextSeq,
        lastServerAckSeq: status.last_server_ack_seq,
        pack_url: pack_url,
        packBuf: parsed.packBuf,
        manifest: parsed.manifest,
        blocks: parsed.blocks,
        windowKeysByIdx: new Map(),
        plainWindow: new Map(),
        answers: new Map(),
        autosaveQueue: new Set(),
        autosave_inflight: null, // {requestId, client_seq, client_now_ms, answers, hmac_b64, attempts, createdAtMs}
        unlock_inflight: null, // {requestId, windowIdOrIdx, payloadHash, createdAtMs, tries}
        autosave_pending: new Map(), // question_index -> answer_json
        autosave_worker_running: false,
        violations: status.violations || 0
      };

      await installExamMonitors();
      startHeartbeat();

      // unlock window courante (sans élargir le clair au-delà de la fenêtre N)
      const currentWindow = Math.floor((Math.max(0, status.max_progress)) / ready.window_size);
      await ensureIdxUnlocked(Math.max(0, currentWindow));
      renderExamRuntime();
    }catch(e){
      alert("Reprise impossible: " + e.message);
    }
  }

  
  async function installExamMonitors(){
    // CDC anti-triche: capteurs client + enforcement serveur (warnings/sanctions côté serveur)
    let audioCtx = null;
    function beep(){
      try{
        if(!audioCtx) audioCtx = new (window.AudioContext || window.webkitAudioContext)();
        const o = audioCtx.createOscillator();
        const g = audioCtx.createGain();
        o.type = "sine";
        o.frequency.value = 880;
        g.gain.value = 0.02;
        o.connect(g); g.connect(audioCtx.destination);
        o.start();
        o.stop(audioCtx.currentTime + 0.12);
      }catch(_){/* ignore */}
    }
    function showWarn(text){
      const b = $("#warnBanner");
      if(!b) return;
      b.textContent = text;
      b.classList.remove("hidden");
      announcePolite(text);
      // auto-hide after a short delay (does not reduce enforcement)
      setTimeout(() => { try{ b.classList.add("hidden"); }catch(_){ } }, 3500);
    }
    async function renderSealed(reason){
      await purgeExamClientState("sealed:" + reason, {keepSession:true});
      const app = $("#app");
      app.innerHTML = "";
      app.appendChild(el("div", {class:"card"},
        el("h2", {text:"Examen scellé"}),
        el("div", {class:"alert"}, "Votre tentative a été scellée par le serveur."),
        el("div", {class:"muted", text: reason || ""})
      ));
    }

    const sendEvent = async (event_type, meta={}) => {
      const ex = state.exam;
      if(!ex) return;
      if(!ex.heartbeatKey) return; // no persistence; RAM only
      try{
        const seq = ex.seq++;
        const event_ts_ms = Date.now();
        const msg = ex.attempt_id + "|" + seq + "|" + event_type + "|" + event_ts_ms;
        const sig = await crypto.subtle.sign("HMAC", ex.heartbeatKey, new TextEncoder().encode(msg));
        const hmac_b64 = b64std(new Uint8Array(sig));

        const resp = await api.postJson(
          "/exam/" + encodeURIComponent(ex.exam_version_id) + "/event",
          {attempt_id: ex.attempt_id, seq, hmac_b64, event_type, event_ts_ms, meta},
          {"x-writer-token": ex.writer_token}
        );
        saveExamSession(ex);

        beep();
        if(resp && resp.warning){
          if(resp.warning === "warn_threshold_2") showWarn("⚠️ Avertissement (niveau 2) — comportement interdit détecté.");
          else showWarn("⚠️ Avertissement — comportement interdit détecté.");
        }else{
          showWarn("⚠️ Comportement interdit détecté.");
        }

        if(resp && resp.sealed){
          await renderSealed("auto_violation_threshold");
        }
      }catch(_){
        // ignore (enforcement reste serveur-side)
      }
    };
      clearPendingPreopen(exam_version_id);

    // Multi-onglet (UX) + violation côté serveur
    try{
      const ex = state.exam;
      if(ex){
        const cap = state.capabilities || detectClientCapabilities();
        const tabId = b64EncodeBytes(crypto.getRandomValues(new Uint8Array(12)));
        const ts = Date.now();

        if(cap.hasBroadcastChannel && cap.hasBroadcastChannel.ok){
          const ch = new BroadcastChannel("qcm_exam");
          ex._tab = {id: tabId, ts, ch, sent:false, mode:"bc"};

          ch.onmessage = async (ev) => {
            const msg = ev && ev.data ? ev.data : null;
            if(!msg || msg.attempt_id !== ex.attempt_id || msg.tab === tabId) return;
            if(msg.t === "claim"){
              if(typeof msg.ts === "number" && msg.ts < ts){
                if(!ex._tab.sent){
                  ex._tab.sent = true;
                  await sendEvent("multi_tab", {tab_instance_id: tabId, other_tab_id: msg.tab});
                }
                await purgeExamClientState("multi_tab", {keepSession:true});
                lockSecondaryTab("multi_tab");
              }
            }else if(msg.t === "block" && msg.to === tabId){
              await purgeExamClientState("multi_tab", {keepSession:true});
              lockSecondaryTab("multi_tab");
            }
          };

          ch.postMessage({t:"claim", attempt_id: ex.attempt_id, tab: tabId, ts});
        }else if(cap.hasLocalStorage && cap.hasLocalStorage.ok){
          // CDC Step23: fallback multi-tab detection via localStorage + storage event (EXAM only)
          const key = "qcm_exam_tab_lock:" + ex.attempt_id;
          const writeLock = (extra={}) => {
            const payload = JSON.stringify(Object.assign({tabId, ts, hb: Date.now()}, extra));
            localStorage.setItem(key, payload);
          };

          const handleViolation = async (otherTabId) => {
            if(ex._tab && !ex._tab.sent){
              ex._tab.sent = true;
              await sendEvent("multi_tab", {tab_instance_id: tabId, other_tab_id: otherTabId || "unknown", mode:"localStorage"});
            }
            await purgeExamClientState("multi_tab", {keepSession:true});
            lockSecondaryTab("multi_tab");
          };

          const onStorage = async (ev) => {
            try{
              if(!ev || ev.key !== key || !ev.newValue) return;
              const msg = JSON.parse(ev.newValue);
              if(!msg || msg.tabId === tabId) return;
              const hb = (typeof msg.hb === "number") ? msg.hb : (typeof msg.ts === "number" ? msg.ts : 0);
              if(!hb || (Date.now() - hb) > 5000) return; // ignore stale locks
              if(msg.block_to === tabId){
                await handleViolation(msg.tabId);
                return;
              }
              if(typeof msg.ts === "number" && msg.ts < ts){
                // another (older) tab exists: we are secondary
                await handleViolation(msg.tabId);
              }else{
                // we are primary: request other tab to self-lock
                try{ writeLock({block_to: msg.tabId, block_ts: Date.now()}); }catch(_){}
              }
            }catch(_){/* ignore */}
          };

          ex._tab = {id: tabId, ts, lockKey: key, onStorage, sent:false, mode:"ls", lockTimer:null};
          window.addEventListener("storage", onStorage);
          writeLock();
          ex._tab.lockTimer = setInterval(() => { try{ writeLock(); }catch(_){/* ignore */} }, 1500);
        }else{
          // Fail-closed in EXAM (storage local requis pour le fallback)
          await purgeExamClientState("localStorage_missing", {keepSession:true});
          showBlockingOverlay("Navigateur incompatible", "Stockage local requis pour le mode examen.", "localStorage_missing", false);
        }
      }
    }catch(_){/* ignore */}
document.addEventListener("visibilitychange", () => {
      if(document.visibilityState !== "visible"){
        sendEvent("focus_lost", {visibility: document.visibilityState});
      }
    });
    window.addEventListener("blur", () => sendEvent("focus_lost", {src:"blur"}));

    document.addEventListener("copy", (e) => { try{ e.preventDefault(); }catch(_){} sendEvent("copy_attempt", {}); });
    document.addEventListener("paste", (e) => { try{ e.preventDefault(); }catch(_){} sendEvent("paste_attempt", {}); });
    document.addEventListener("contextmenu", (e) => { try{ e.preventDefault(); }catch(_){} sendEvent("context_menu", {}); });

    document.addEventListener("fullscreenchange", () => {
      if(state.exam && !document.fullscreenElement){
        sendEvent("fullscreen_exit", {});
      }
    });

    // Heuristique devtools (best-effort): envoi une seule fois
    let devtoolsSent = false;
    setInterval(() => {
      try{
        if(devtoolsSent) return;
        if(!state.exam) return;
        const dw = Math.abs(window.outerWidth - window.innerWidth);
        const dh = Math.abs(window.outerHeight - window.innerHeight);
        if(dw > 160 || dh > 160){
          devtoolsSent = true;
          sendEvent("devtools_suspected", {dw, dh});
        }
      }catch(_){}
    }, 2000);
  }

  function startHeartbeat(){
    const ex = state.exam;
    if(!ex) return;

    // Step24b: heartbeat scheduling uses setTimeout to allow jitter/backoff (avoid thundering herd).
    // Clear both timeout/interval ids for safety (browsers accept either).
    if(ex.heartbeatTimer){
      clearTimeout(ex.heartbeatTimer);
      clearInterval(ex.heartbeatTimer);
      ex.heartbeatTimer = null;
    }

    // CDC liveness thresholds (figés)
    const HB_INTERVAL_MS = parsePositiveInt(state.client_runtime && state.client_runtime.heartbeat_interval_ms, 1000);
    const HB_TIMEOUT_MS = parsePositiveInt(state.client_runtime && state.client_runtime.offline_grace_ms, 10000);
    const SERVER_OFFLINE_LOCK_MS = 10000;
    const FLAP_WINDOW_MS = 300000;
    const FLAP_BUDGET_MS = 30000;

    function randInt(min, max){
      if(typeof min !== "number" || typeof max !== "number") return 0;
      if(max <= min) return Math.floor(min);
      return Math.floor(Math.random() * (max - min + 1)) + min;
    }

    const initialDelay = randInt(0, Math.min(500, HB_INTERVAL_MS));
    const microJitter = Math.min(200, Math.floor(HB_INTERVAL_MS * 0.1));

    function nextDelayNormal(){
      if(microJitter <= 0) return HB_INTERVAL_MS;
      const delta = randInt(-microJitter, microJitter);
      const d = HB_INTERVAL_MS + delta;
      return d > 0 ? d : 0;
    }

    function nextDelayBackoff(errCount){
      const k = Math.max(0, (errCount|0) - 1);
      const base = 250 * Math.pow(2, k); // 250ms, 500ms, 1s, 2s, 4s...
      return Math.min(5000, base);
    }

    if(!ex.hb){
      const now = Date.now();
      ex.hb = { lastOkMs: now, offline: false, offlineStartMs: 0, segments: [], inFlight: false, consecutiveErrors: 0 };
    }else if(typeof ex.hb.consecutiveErrors !== "number"){
      ex.hb.consecutiveErrors = 0;
    }

    function scheduleNext(ms){
      const ex3 = state.exam;
      if(!ex3 || ex3 !== ex) return;
      if(state.lockdown_mode) return;

      if(ex.heartbeatTimer){
        clearTimeout(ex.heartbeatTimer);
        clearInterval(ex.heartbeatTimer);
        ex.heartbeatTimer = null;
      }
      ex.heartbeatTimer = setTimeout(() => { tick(); }, Math.max(0, ms|0));
    }

    function trimSegments(now){
      const cutoff = now - FLAP_WINDOW_MS;
      ex.hb.segments = (ex.hb.segments || []).filter(s => (s.end_ms || 0) >= cutoff);
    }

    function cumulativeOfflineMs(now){
      const windowStart = now - FLAP_WINDOW_MS;
      let sum = 0;
      const segs = ex.hb.segments || [];
      for(const s of segs){
        const a = Math.max(s.start_ms, windowStart);
        const b = Math.min(s.end_ms, now);
        if(b > a) sum += (b - a);
      }
      if(ex.hb.offline && ex.hb.offlineStartMs){
        const a = Math.max(ex.hb.offlineStartMs, windowStart);
        const b = now;
        if(b > a) sum += (b - a);
      }
      return sum;
    }

    async function tick(){
      const ex2 = state.exam;
      if(!ex2 || ex2 !== ex) return;
      const now = Date.now();

      // pre-check thresholds even before a new request
      trimSegments(now);
      if(ex2.hb.offline){
        if(!ex2.hb.offlineStartMs) ex2.hb.offlineStartMs = now;
        const cont = now - ex2.hb.offlineStartMs;
        if(cont >= SERVER_OFFLINE_LOCK_MS){
          await enterOfflineLockdown("offline_continuous:" + cont);
          return;
        }
      }
      const cum = cumulativeOfflineMs(now);
      if(cum >= FLAP_BUDGET_MS){
        await enterOfflineLockdown("offline_flap_budget:" + cum);
        return;
      }

      if(ex2.hb.inFlight){
        scheduleNext(nextDelayNormal());
        return;
      }

      ex2.hb.inFlight = true;
      let stop = false;
      let nextDelayMs = null;

      try{
        const client_now_ms = nowMs();
const visible_q_index = (typeof ex2.visible_q_index === "number") ? ex2.visible_q_index : 0;
const window_index = Math.floor(visible_q_index / ex2.window_size);
const violations_local = (typeof ex2.violations_local === "number") ? ex2.violations_local : 0;

const payloadStr = JSON.stringify({v:1, visible_q_index, window_index, violations_local});
const payload_hash_b64 = await sha256B64(new TextEncoder().encode(payloadStr));

const seq = ex2.heartbeatSeq++;
const signStr = ex2.attempt_id + "|" + seq + "|" + client_now_ms + "|" + visible_q_index + "|" + window_index + "|" + payload_hash_b64;

if(!ex2.heartbeatKey) throw new Error("heartbeatKey manquant");
const sig = await crypto.subtle.sign("HMAC", ex2.heartbeatKey, new TextEncoder().encode(signStr));
const hmac_b64 = b64EncodeBytes(new Uint8Array(sig));

const resp = await api.postJson(
  "/exam/" + encodeURIComponent(ex2.exam_version_id) + "/heartbeat",
  {
    attempt_id: ex2.attempt_id,
    seq,
    client_now_ms,
    visible_q_index,
    window_index,
    violations_local,
    payload_hash_b64,
    hmac_b64
  },
  {"x-writer-token": ex2.writer_token},
  HB_TIMEOUT_MS
);


        ex2.hb.lastOkMs = now;
        if(ex2.hb.offline){
          ex2.hb.offline = false;
          ex2.hb.segments.push({start_ms: ex2.hb.offlineStartMs, end_ms: now});
          ex2.hb.offlineStartMs = 0;
          trimSegments(now);
        }

        ex2.hb.consecutiveErrors = 0;
        ex2.lastServerAckSeq = resp.last_server_ack_seq;
        resyncServerClock(ex2, resp.server_now_ms);
        if(resp.server_lockdown){
          const details = { lockdown_reason: resp.reason || "server_lockdown", lockdown_at_ms: resp.server_now_ms };
          await enterServerLockdown(details);
          stop = true;
          return;
        }
saveExamSession(ex2);
        updateTimerUi();

        nextDelayMs = nextDelayNormal();
      }catch(e){
        // Mark offline segment; lockdown is still enforced by continuous/flap thresholds above.
        if(!ex2.hb.offline){
          ex2.hb.offline = true;
          ex2.hb.offlineStartMs = now;
        }
        ex2.hb.consecutiveErrors = (typeof ex2.hb.consecutiveErrors === "number" ? ex2.hb.consecutiveErrors : 0) + 1;
        nextDelayMs = nextDelayBackoff(ex2.hb.consecutiveErrors);
      }finally{
        ex2.hb.inFlight = false;
        if(!stop && state.exam === ex2 && !state.lockdown_mode){
          scheduleNext(nextDelayMs == null ? nextDelayNormal() : nextDelayMs);
        }
      }
    }

    // start after a randomized initial jitter to avoid herd on /ready
    scheduleNext(initialDelay);
  }


  function lockUI(reason){
    state.lockdown_mode = true;
    const title = "Connexion perdue";
    const msg = "Connexion perdue — reconnexion requise."; 
    showBlockingOverlay(title, msg, String(reason || ""), true);
    const btn = document.getElementById("overlayRetryBtn");
    if(btn) btn.textContent = "Revalider";
  }

  async function enterOfflineLockdown(reason){
    console.warn("offline lockdown:", reason);
    await purgeExamClientState(reason, {keepSession: true});
    lockUI(reason);
  }

async function enterServerLockdown(details){
  const reason = (details && details.lockdown_reason) ? details.lockdown_reason : "locked_down";
  await purgeExamClientState("lockdown", { keepSession: true });
  state.lockdown_mode = true;

  const at = details && typeof details.lockdown_at_ms === "number" ? ("@"+details.lockdown_at_ms) : "";
  const msg = "Session verrouillée — Reconnexion requise.";
  showBlockingOverlay("Session verrouillée", msg, reason + (at?(" "+at):""), true);
  const btn = document.getElementById("overlayRetryBtn");
  if(btn) btn.textContent = "Revalider";
}




  // ---- Autosave (Step27): stable request-id + retry/backoff (vanilla) ----
  // Design: at most 1 inflight autosave at a time. While inflight, we coalesce latest changes into autosave_pending.
  // Inflight payload (seq + client_now_ms + answers + hmac) is immutable until success, enabling true idempotency with x-request-id.
  let _autosaveUiLast = "";
  let _autosaveUiClearT = null;

  function setAutosaveUi(msg){
    const n = document.getElementById("examAutosaveStatus");
    if(!n) return;
    if(msg === _autosaveUiLast) return;
    _autosaveUiLast = msg;
    n.textContent = msg;
    if(_autosaveUiClearT){ clearTimeout(_autosaveUiClearT); _autosaveUiClearT = null; }
    if(msg === "Sauvegardé"){
      _autosaveUiClearT = setTimeout(() => {
        const nn = document.getElementById("examAutosaveStatus");
        if(nn) nn.textContent = "";
        _autosaveUiLast = "";
        _autosaveUiClearT = null;
      }, 1500);
    }
  }

  function markAnswered(qIdx){
    try{
      const body = document.getElementById("app");
      if(!body) return;
      const btns = $$(".qnav button", body);
      const b = btns[qIdx];
      if(b) b.classList.add("answered");
    }catch(_){}
  }

  function isAutosaveTransientError(e){
    if(!e) return false;
    // HTTP transient
    if(e.status === 503 || e.status === 502 || e.status === 504) return true;
    // Network transient
    if(e.name === "AbortError") return true;
    if(e instanceof TypeError) return true;
    return false;
  }

  function autosaveBackoffMs(k){
    // k = consecutive failures (1..)
    const pow = Math.min(6, Math.max(0, k)); // cap exponent
    let base = 250 * (2 ** pow);
    if(base > 10000) base = 10000;
    const jitter = base * 0.2;
    const delta = (Math.random() * 2 - 1) * jitter;
    const v = Math.max(0, Math.floor(base + delta));
    return v;
  }

  
  // ---- unlock_window retry (Step30) ----
  // CDC: unlock_window est critique EXAM; sous surcharge, on retry uniquement sur erreurs transitoires
  // en réutilisant le même x-request-id pour une idempotency réelle.
  let _unlockUiLast = "";
  let _unlockUiClearT = null;

  function setUnlockUi(msg){
    const n = document.getElementById("examUnlockStatus");
    if(!n) return;
    if(msg === _unlockUiLast) return;
    _unlockUiLast = msg;
    n.textContent = msg;
    if(_unlockUiClearT){ clearTimeout(_unlockUiClearT); _unlockUiClearT = null; }
    // Auto-efface les messages "OK" pour éviter le bruit visuel.
    if(msg === "Déverrouillé"){
      _unlockUiClearT = setTimeout(() => {
        const nn = document.getElementById("examUnlockStatus");
        if(nn) nn.textContent = "";
        _unlockUiLast = "";
        _unlockUiClearT = null;
      }, 1500);
    }
  }

  function isUnlockTransientError(e){
    if(!e) return false;
    // HTTP transient / overload / gateway
    if(e.status === 503 || e.status === 502 || e.status === 504 || e.status === 429) return true;
    // Network transient
    if(e.name === "AbortError") return true;
    if(e instanceof TypeError) return true;
    return false;
  }

  function unlockBackoffMs(k){
    // k = consecutive failures (1..)
    const pow = Math.min(6, Math.max(0, k)); // cap exponent
    let base = 250 * (2 ** pow);
    if(base > 5000) base = 5000;
    const jitter = base * 0.2;
    const delta = (Math.random() * 2 - 1) * jitter;
    return Math.max(0, Math.floor(base + delta));
  }

  async function postExamUnlockOnce(exam, wantIdx, requestId, timeoutMs=5000){
    const ctrl = timeoutMs ? new AbortController() : null;
    const timer = timeoutMs ? setTimeout(() => ctrl.abort(), timeoutMs) : null;
    try{
      const res = await fetch(
        "/exam/" + encodeURIComponent(exam.exam_version_id) + "/unlock_window",
        {
          method:"POST",
          headers: api.headers({
            "content-type":"application/json",
            "x-request-id": requestId,
            "x-writer-token": exam.writer_token
          }),
          body: JSON.stringify({ attempt_id: exam.attempt_id, want_idx: wantIdx }),
          signal: ctrl ? ctrl.signal : undefined
        }
      );
      if(!res.ok) throw await httpError(res);
      return await res.json();
    }catch(e){
      if(e && e.api && e.api.error && e.api.error.code === "locked_down"){
        await enterServerLockdown(e.api.error.details || {});
      }
      // CDC offline purge: uniquement si le navigateur déclare vraiment offline ici.
      if(state.exam && !navigator.onLine){
        await enterOfflineLockdown("unlock_offline");
      }
      throw e;
    }finally{
      if(timer) clearTimeout(timer);
    }
  }

async function postExamAutosaveOnce(exam, body, requestId, timeoutMs=5000){
    const ctrl = timeoutMs ? new AbortController() : null;
    const timer = timeoutMs ? setTimeout(() => ctrl.abort(), timeoutMs) : null;
    try{
      const res = await fetch(
        "/exam/" + encodeURIComponent(exam.exam_version_id) + "/autosave",
        {
          method:"POST",
          headers: api.headers({
            "content-type":"application/json",
            "x-request-id": requestId,
            "x-writer-token": exam.writer_token
          }),
          body: JSON.stringify(body),
          signal: ctrl ? ctrl.signal : undefined
        }
      );
      if(!res.ok) throw await httpError(res);
      return await res.json();
    }catch(e){
      if(e && e.api && e.api.error && e.api.error.code === "locked_down"){
        await enterServerLockdown(e.api.error.details || {});
      }
      // Keep CDC offline purge logic for true offline; transient errors are retried for autosave.
      if(state.exam && !navigator.onLine){
        await enterOfflineLockdown("autosave_offline");
      }
      throw e;
    }finally{
      if(timer) clearTimeout(timer);
    }
  }

  function enqueueAutosaveForQuestion(qIdx){
    const ex = state.exam;
    if(!ex) return;
    if(!ex.autosave_pending) ex.autosave_pending = new Map();
    const ans = ex.answers ? ex.answers.get(qIdx) : null;
    if(!ans) return;

    // Server expects {"kind": "...", ...}. Best-effort normalize if older local shape.
    let answerJson = ans;
    if(typeof ans === "object" && ans && !("kind" in ans)){
      // Default to SCQ if unknown.
      if("choice_id" in ans) answerJson = {kind:"SCQ", choice_id: ans.choice_id};
      else if("choice_ids" in ans) answerJson = {kind:"MCQ", choice_ids: ans.choice_ids};
      else if("value" in ans) answerJson = {kind:"TF", value: ans.value};
    }

    ex.autosave_pending.set(qIdx, answerJson);
    kickAutosaveWorker();
  }

  function takePendingAutosaveBatch(ex, maxItems){
    const out = [];
    if(!ex.autosave_pending) return out;
    for(const [qIdx, answerJson] of ex.autosave_pending.entries()){
      out.push({question_index: qIdx, answer: answerJson});
      if(out.length >= maxItems) break;
    }
    return out;
  }

  function sameAnswer(a, b){
    try{ return JSON.stringify(a) === JSON.stringify(b); }
    catch(_){ return false; }
  }


  function kickAutosaveWorker(){
    const ex = state.exam;
    if(!ex) return;
    if(ex.autosave_worker_running) return;
    ex.autosave_worker_running = true;
    const attemptId = ex.attempt_id;

    (async () => {
      try{
        while(state.exam && state.exam.attempt_id === attemptId){
          const cur = state.exam;
          if(!cur) break;
          if(cur.autosave_inflight){
            // Another loop is handling it; wait a bit.
            await sleep(25);
            continue;
          }
          if(!cur.autosave_pending || cur.autosave_pending.size === 0) break;

          const answers = takePendingAutosaveBatch(cur, 10); // server-side cap
          if(answers.length === 0) break;
          await runAutosaveJob(cur, answers);
        }
      }finally{
        const cur = state.exam;
        if(cur && cur.attempt_id === attemptId){
          cur.autosave_worker_running = false;
          // If something came in while finishing, restart quickly.
          if(cur.autosave_pending && cur.autosave_pending.size > 0){
            kickAutosaveWorker();
          }
        }
      }
    })().catch(() => {
      const cur = state.exam;
      if(cur && cur.attempt_id === attemptId){
        cur.autosave_worker_running = false;
      }
    });
  }

  async function runAutosaveJob(ex, answers){
    if(!ex || !ex.heartbeatKey) return;

    const inflight = {
      requestId: newRequestId(),
      client_seq: ex.seq++, // monotone for signed mutations (CDC anti-replay)
      client_now_ms: nowMs(),
      answers,
      hmac_b64: "",
      attempts: 0,
      createdAtMs: nowMs()
    };

    // Signature: attempt_id|client_seq|client_now_ms|answers_len
    const msg = ex.attempt_id + "|" + inflight.client_seq + "|" + inflight.client_now_ms + "|" + inflight.answers.length;
    const sig = await crypto.subtle.sign("HMAC", ex.heartbeatKey, utf8(msg));
    inflight.hmac_b64 = b64std(new Uint8Array(sig));

    ex.autosave_inflight = inflight;

    const body = {
      attempt_id: ex.attempt_id,
      client_seq: inflight.client_seq,
      client_now_ms: inflight.client_now_ms,
      hmac_b64: inflight.hmac_b64,
      answers: inflight.answers
    };

    const maxElapsedMs = 30000;
    const started = nowMs();

    while(state.exam && state.exam.attempt_id === ex.attempt_id){
      try{
        if(inflight.attempts === 0) setAutosaveUi("Sauvegarde…");
        const resp = await postExamAutosaveOnce(ex, body, inflight.requestId, 5000);
        ex.lastServerAckSeq = resp.last_server_ack_seq || ex.lastServerAckSeq || 0;
        if(typeof resp.server_now_ms === "number") resyncServerClock(ex, resp.server_now_ms);
        saveExamSession(ex);

        // Pending is non-destructive: delete only after ACK, and only if unchanged since sent (safe coalescing).
        if(ex.autosave_pending && inflight.answers && inflight.answers.length){
          for(const it of inflight.answers){
            const qIdx = it.question_index;
            const sent = it.answer;
            const cur = ex.autosave_pending.get(qIdx);
            if(cur !== undefined && sameAnswer(cur, sent)){
              ex.autosave_pending.delete(qIdx);
            }
          }
        }

        ex.autosave_inflight = null;
        setAutosaveUi("Sauvegardé");
        return;
      }catch(e){
        // Fatal errors: clear inflight and rethrow.
        if(!isAutosaveTransientError(e)){
          ex.autosave_inflight = null;
          throw e;
        }

        inflight.attempts++;
        const elapsed = nowMs() - started;
        if(elapsed > maxElapsedMs || inflight.attempts >= 8){
          ex.autosave_inflight = null;
          throw e;
        }

        setAutosaveUi("Serveur occupé, nouvelle tentative…");
        await sleep(autosaveBackoffMs(inflight.attempts));
        // retry with the SAME requestId + SAME body (idempotency contract)
        continue;
      }
    }

    // Exam session ended/purged while saving.
    ex.autosave_inflight = null;
  }

  async function flushAutosave(){
    const ex = state.exam;
    if(!ex) return;
    const attemptId = ex.attempt_id;
    // Ensure pending changes are sent before seal.
    if(ex.autosave_pending && ex.autosave_pending.size > 0) kickAutosaveWorker();

    const deadline = nowMs() + 30000;
    while(state.exam && state.exam.attempt_id === attemptId){
      const cur = state.exam;
      const pending = cur.autosave_pending && cur.autosave_pending.size > 0;
      const inflight = !!cur.autosave_inflight;
      const running = !!cur.autosave_worker_running;
      if(!pending && !inflight && !running) return;
      if(nowMs() > deadline) return; // best effort; seal still enforces durability on ACK
      await sleep(25);
    }
  }


  async function ensureIdxUnlocked(wantIdx){
    const ex = state.exam;
    if(!ex) return;

    // If already decrypted and present in the strict plaintext window, render can proceed.
    if(ex.plainWindow.has(wantIdx)) return;

    // Stable idempotency key for this unlock request (payload must stay immutable on retries).
    const payloadHash = ex.attempt_id + "|" + String(wantIdx);

    // Reuse inflight requestId ONLY for the same unlock payload.
    if(!ex.unlock_inflight ||
       ex.unlock_inflight.windowIdOrIdx !== wantIdx ||
       ex.unlock_inflight.payloadHash !== payloadHash){
      ex.unlock_inflight = {
        requestId: newRequestId(),
        windowIdOrIdx: wantIdx,
        payloadHash,
        createdAtMs: nowMs(),
        tries: 0
      };
    }

    const inflight = ex.unlock_inflight;
    const started = inflight.createdAtMs;
    const maxElapsedMs = 30000;
    const maxTries = 8;

    while(state.exam && state.exam === ex && ex.unlock_inflight === inflight){
      try{
        const resp = await postExamUnlockOnce(ex, wantIdx, inflight.requestId, 5000);

        // Response schema: {attempt_id,current_idx,max_progress_idx,window:{from,to,n},unlock:{grant_id,expires_at_ms,items:[{idx,key_material_b64}]}}
        const w = resp.window;
        const grant = resp.unlock;

        // Store keys only in RAM, only for indices in [from..to]
        const from = w.from;
        const to = w.to;

        // Insert/refresh keys for granted indices
        for(const it of grant.items){
          if(it.idx < from || it.idx > to) continue;
          ex.windowKeysByIdx.set(it.idx, b64DecodeToBytes(it.key_material_b64));
        }

        // Decrypt only allowed indices and populate plainWindow.
        for(let idx=from; idx<=to; idx++){
          const keyBytes = ex.windowKeysByIdx.get(idx);
          if(!keyBytes) continue; // should not happen, but do not widen
          if(!ex.plainWindow.has(idx)){
            const obj = await decryptBlock(idx, keyBytes);
            ex.plainWindow.set(idx, obj);
          }
        }

        // Purge immediately anything outside the window (keys + plaintext).
        for(const k of Array.from(ex.windowKeysByIdx.keys())){
          if(k < from || k > to) ex.windowKeysByIdx.delete(k);
        }
        for(const k of Array.from(ex.plainWindow.keys())){
          if(k < from || k > to) ex.plainWindow.delete(k);
        }

        // Success: clear inflight + UI
        ex.unlock_inflight = null;
        setUnlockUi("Déverrouillé");
        return;
      }catch(e){
        // Fatal errors: clear inflight and rethrow.
        if(!isUnlockTransientError(e)){
          ex.unlock_inflight = null;
          setUnlockUi("");
          throw e;
        }

        inflight.tries++;
        const elapsed = nowMs() - started;
        if(elapsed > maxElapsedMs || inflight.tries >= maxTries){
          ex.unlock_inflight = null;
          setUnlockUi("Impossible de débloquer (serveur surchargé). Prévenez le surveillant.");
          const err = new Error("unlock_window indisponible (serveur surchargé)");
          err.cause = e;
          throw err;
        }

        setUnlockUi("Serveur occupé, nouvelle tentative…");
        await sleep(unlockBackoffMs(inflight.tries));
        // retry with the SAME requestId + SAME body (idempotency contract)
        continue;
      }
    }

    // Exam session ended/purged while unlocking.
    if(ex.unlock_inflight === inflight) ex.unlock_inflight = null;
  }
  function serverNowEstimateMs(exam){
    if(!exam || typeof exam.serverNowSyncMs !== "number" || typeof exam.perfNowSyncMs !== "number"){
      // fallback
      return nowMs();
    }
    const delta = performance.now() - exam.perfNowSyncMs;
    return exam.serverNowSyncMs + Math.floor(delta);
  }

  function resyncServerClock(exam, server_now_ms){
    if(!exam) return;
    const est = serverNowEstimateMs(exam);
    const drift = server_now_ms - est;
    if(Math.abs(drift) > 250){
      exam.serverNowSyncMs = server_now_ms;
      exam.perfNowSyncMs = performance.now();
    }
  }

  function remainingMs(exam){
    const serverNow = serverNowEstimateMs(exam);
    const elapsed = serverNow - exam.started_at_ms;
    const remain = exam.duration_ms - elapsed;
    return Math.max(0, Math.floor(remain));
  }

  function fmtMs(ms){
    const s = Math.floor(ms/1000);
    const m = Math.floor(s/60);
    const ss = String(s%60).padStart(2,"0");
    return m + ":" + ss;
  }

  function updateTimerUi(){
    const ex = state.exam;
    const t = $("#examTimer");
    if(!ex || !t) return;
    const rem = remainingMs(ex);
    t.textContent = fmtMs(rem);
    if(rem === 0){
      // attempt seal
      // best effort
      doSeal("timer_expired");
    }
  }

  async function doSeal(reason){
    const ex = state.exam;
    if(!ex) return;
    (async () => {
      try{
        await flushAutosave();

        if(!ex.heartbeatKey) throw new Error("heartbeatKey manquant");
        const client_seq = ex.seq++;
        const signStr = ex.attempt_id + "|" + client_seq + "|" + reason;
        const sig = await crypto.subtle.sign("HMAC", ex.heartbeatKey, utf8(signStr));
        const hmac_b64 = b64std(new Uint8Array(sig));

        const resp = await api.postJson(
          "/exam/" + encodeURIComponent(ex.exam_version_id) + "/seal",
          {attempt_id: ex.attempt_id, client_seq, hmac_b64, reason},
          {"x-writer-token": ex.writer_token}
        );

        await purgeExamClientState("sealed:" + reason);

        const app = $("#app");
        app.innerHTML = "";
        const card = el("div",{class:"card"},
          el("h3",{text:"Examen scellé"}),
          el("div",{class:"alert ok", text:"Scellage confirmé par le serveur."}),
          resp.score_visible && resp.score_milli != null
            ? el("div",{class:"alert warn", text:"Score global: " + (resp.score_milli/1000).toFixed(3)})
            : el("div",{class:"muted", text:"Score non visible (mode examen)."}),
          el("div",{class:"muted", text:"Un reçu signé a été généré côté serveur (vérifiable offline via /public/keys)."})
        );
        app.appendChild(card);
      }catch(e){
        alert("Seal échoué: " + e.message);
      }
    })();
  }


  function renderExamRuntime(){
    const ex = state.exam;
    const app = $("#app");
    app.innerHTML = "";
    if(!ex){
      app.appendChild(el("div",{class:"card", text:"Aucune tentative active."}));
      return;
    }

    const top = el("div",{class:"card"},
      el("div",{class:"row"},
        el("div",{class:"col"},
          el("div",{class:"muted", text:"Tentative: " + ex.attempt_id}),
          el("div",{class:"muted", text:"Examen: " + ex.exam_version_id})
        ),
        el("div",{class:"col"},
          el("div",{class:"timer", id:"examTimer", text:"--:--"}),
          el("div",{class:"muted", text:"Chrono officiel serveur (estimé côté client)."}),
          el("div",{class:"muted", id:"examAutosaveStatus", text:""}),
          el("div",{class:"muted", id:"examUnlockStatus", text:""})
        ),
        el("div",{class:"col"},
          el("button",{class:"btn danger", text:"Sceller maintenant", onclick: () => doSeal("manual")}),
          el("button",{class:"btn", text:"Quitter (purge)", onclick: async () => { await purgeExamClientState("user_exit"); setView("exam"); }})
        )
      ),
      el("div",{class:"alert warn", text:"Rappel: si la connexion est perdue, l'UI est purgée automatiquement."})
    );
    app.appendChild(top);

    const body = el("div",{class:"grid"});
    const nav = el("div",{class:"qnav"});
    const content = el("div",{class:"qbox", id:"question"});
    body.appendChild(nav);
    body.appendChild(content);
    app.appendChild(body);

    // render nav buttons
    const qCount = ex.manifest.blocks.length;
    let current = 0;

    function navBtn(i){
      const btn = el("button",{text:"Question " + (i+1), onclick: async () => { ex.current_idx = i; await renderQuestion(); }});
      return btn;
    }
    for(let i=0;i<qCount;i++){
      nav.appendChild(navBtn(i));
    }

    async function renderQuestion(){
    const ex = state.exam;
    if(!ex) return;
    const body = $("#app");
    const content = $("#question");
    const current = ex.current_idx || 0;

    ex.visible_q_index = current;

    // highlight
    $$(".qnav button", body).forEach((b, i) => {
      if(i === current) b.classList.add("active"); else b.classList.remove("active");
    });

    // Hard rule: renderer must never display an idx if not present in plainWindow.
    if(!ex.plainWindow.has(current)){
      content.innerHTML = "";
      content.appendChild(el("div",{class:"alert warn", text:"Déverrouillage en cours..."}));
      try{
        await ensureIdxUnlocked(current);
      }catch(e){
        content.appendChild(el("div",{class:"alert danger", text:"Unlock échoué: " + (e?.message || e)}));
        return;
      }
    }

    const q = ex.plainWindow.get(current);
    if(!q){
      content.innerHTML = "";
      content.appendChild(el("div",{class:"alert danger", text:"Contenu non disponible (purge / fenêtre)."}));
      return;
    }

    content.innerHTML = "";
    content.appendChild(el("h3",{text:"Question " + (current+1)}));
    content.appendChild(el("div",{class:"stem", text:q.stem}));

    const choices = el("div",{class:"choices"});
    (q.choices || []).forEach((c) => {
      const b = el("button",{class:"choice", text:c.label});
      b.addEventListener("click", () => {
        ex.answers.set(current, { kind:"SCQ", choice_id: c.id });
        markAnswered(current);
        enqueueAutosaveForQuestion(current);
      });
      choices.appendChild(b);
    });
    content.appendChild(choices);

    content.appendChild(el("div",{class:"muted", text:"Type: " + q.qtype}));
}

    renderQuestion();
    updateTimerUi();
    // timer update loop
    const timerId = setInterval(() => {
      if(!state.exam){ clearInterval(timerId); return; }
      updateTimerUi();
    }, 1000);
  }

  
// ---- TRAINING view ----
async function renderTraining(){
  const root = $("#app");
  root.innerHTML = "";

  const header = el("div",{class:"card"},
    el("h3",{text:"Entraînement"}),
    el("div",{class:"muted", text:"Feedback immédiat + explications. Deux modes: decks serveur (existant) et decks locaux (IndexedDB, sans synch)."})
  );
  root.appendChild(header);

  if(!state.me || state.me.role !== "Student"){
    root.appendChild(el("div",{class:"card"},
      el("div",{class:"alert danger", text:"Connecte-toi en tant qu’étudiant pour utiliser l’entraînement."})
    ));
    return;
  }

  const tabs = el("div",{class:"tabs"});
  const btnServer = el("button",{class:"tabbtn", text:"Decks serveur"});
  const btnLocal = el("button",{class:"tabbtn", text:"Mes decks (local)"});
  tabs.appendChild(btnServer);
  tabs.appendChild(btnLocal);
  root.appendChild(tabs);
  const panel = el("div",{class:"tabpanel"});
  root.appendChild(panel);

  async function show(which){
    btnServer.classList.toggle("active", which==="server");
    btnLocal.classList.toggle("active", which==="local");
    panel.innerHTML = "";
    try{
      if(which === "local") await renderTrainingLocalTab(panel);
      else await renderTrainingServerTab(panel);
    }catch(e){
      panel.appendChild(el("div",{class:"card"}, el("div",{class:"alert danger", text:`Erreur UI training: ${e.message||e}`}) ));
    }
  }

  btnServer.onclick = ()=>{ show("server"); };
  btnLocal.onclick = ()=>{ show("local"); };

  await show("server");
}

async function renderTrainingServerTab(root){
  root.innerHTML = "";
  // Session state
  if(!state.training) state.training = { session: null, current: null, feedback: null };
  if(!("srs" in state.training)) state.training.srs = null;
  const ns = (state.me && state.me.user_storage_ns) ? state.me.user_storage_ns : null;

  const decksCard = el("div",{class:"card"}, el("h4",{text:"Decks"}));
  const decksList = el("div",{});
  decksCard.appendChild(decksList);
  root.appendChild(decksCard);

  const qaCard = el("div",{class:"card"});
  root.appendChild(qaCard);

  async function loadDecks(){
    decksList.innerHTML = "";
    try{
      const res = await api.getJson("/training/decks");
      const decks = res.decks || [];
      if(!decks.length){
        decksList.appendChild(el("div",{class:"muted", text:"Aucun deck disponible."}));
        return;
      }
      for(const d of decks){
        // CDC Step18: show SRS stats (local-first, IndexedDB) + entrypoint "Réviser maintenant"
        const srsAvailable = (typeof indexedDB !== "undefined" && window.TrainingIDB);
        let srsStats = null;
        if(srsAvailable){
          try{
            srsStats = await TrainingIDB.srsDeckStats(ns, d.deck_id, d.count);
          }catch(_e){
            srsStats = null; // best-effort
          }
        }

        const srsLine = srsAvailable
          ? (srsStats ? `SRS: dues ${srsStats.due_now_count} • nouvelles ${srsStats.new_available}` : "SRS: stats indisponibles")
          : "SRS: IndexedDB indisponible (fallback: sessions classiques uniquement)";

        const srsBtnText = srsStats ? `Réviser maintenant (${srsStats.due_now_count} dues)` : "Réviser maintenant";

        const row = el("div",{class:"row"},
          el("div",{class:"col"},
            el("div",{class:"strong", text:d.title}),
            el("div",{class:"muted", text:`${d.count} questions`}),
            el("div",{class:"muted", text:srsLine}),
          ),
          el("div",{class:"col right"},
            el("button",{class:"btn", text:"Commencer", onclick:()=>startSession(d.deck_id,"all")}),
            el("button",{class:"btn", text:"Refaire mes erreurs", onclick:()=>startSession(d.deck_id,"mistakes")}),
            el("button",{class:"btn", text:srsBtnText, disabled: !srsAvailable, onclick:()=>startSrsReview(d.deck_id, d.count, d.title)}),
          )
        );
        decksList.appendChild(el("div",{class:"card"}, row));
      }
    }catch(e){
      decksList.appendChild(el("div",{class:"alert danger", text:`Erreur chargement decks: ${e.message||e}`}));
    }
  }

  async function startSession(deck_id, mode){
    qaCard.innerHTML = "";
    state.training.session = null;
    state.training.current = null;
    state.training.feedback = null;

    try{
      const res = await api.postJson("/training/start", { deck_id, mode });
      if(res.message === "no_mistakes"){
        qaCard.appendChild(el("div",{class:"alert", text:"Aucune erreur à refaire sur ce deck."}));
        return;
      }
      state.training.session = { session_id: res.session_id, deck_id, mode, order: res.order||[], pos: 0 };
      await showCurrentQuestion();
    }catch(e){
      qaCard.appendChild(el("div",{class:"alert danger", text:`Start échoué: ${e.message||e}`}));
    }
  }

  // ---- TRAINING SRS (server-decks, local-first) ----
  // CDC Step18: SRS state in IndexedDB only. Uses existing /training/* endpoints for question + correction.
  function coerceInt(n, def, lo, hi){
    const x = parseInt(String(n ?? ""), 10);
    if(!Number.isFinite(x)) return def;
    return Math.max(lo, Math.min(hi, x));
  }

  function extractTagsFromTrainingQuestion(q){
    if(!q) return [];
    if(Array.isArray(q.tags)) return q.tags;
    if(typeof q.tags === "string") return q.tags.split(",").map(s=>s.trim()).filter(Boolean);
    if(q.meta && Array.isArray(q.meta.tags)) return q.meta.tags;
    if(q.meta && typeof q.meta.tags === "string") return q.meta.tags.split(",").map(s=>s.trim()).filter(Boolean);
    return [];
  }

  async function startSrsReview(deck_id, deck_total_count, deck_title){
    qaCard.innerHTML = "";
    state.training.session = null;
    state.training.current = null;
    state.training.feedback = null;

    const srsAvailable = (typeof indexedDB !== "undefined" && window.TrainingIDB);
    if(!srsAvailable){
      qaCard.appendChild(el("div",{class:"alert danger", text:"SRS indisponible : IndexedDB n’est pas disponible sur ce navigateur."}));
      return;
    }

    qaCard.appendChild(el("div",{class:"muted", text:"Préparation de la révision SRS…"}));

    try{
      const dailyTargetRaw = await TrainingIDB.metaGet(ns, "daily_target");
      const dailyTarget = coerceInt(dailyTargetRaw ?? 20, 20, 1, 5000);

      // We reuse the existing server session mechanism to fetch questions & get correction.
      const res = await api.postJson("/training/start", { deck_id, mode: "all" });
      const allIds = Array.isArray(res.order) ? res.order.map(x=>String(x)) : [];
      if(allIds.length === 0){
        qaCard.innerHTML = "";
        qaCard.appendChild(el("div",{class:"alert", text:"Aucune question disponible dans ce deck."}));
        return;
      }

      const build = await TrainingIDB.srsBuildQueue(ns, deck_id, allIds, dailyTarget);
      const queue = Array.isArray(build.queue) ? build.queue.map(x=>String(x)) : [];
      if(queue.length === 0){
        qaCard.innerHTML = "";
        qaCard.appendChild(el("div",{class:"alert", text:"Aucune carte due et aucune nouvelle carte sélectionnée."}));
        return;
      }

      state.training.srs = {
        deck_id,
        deck_title: deck_title || String(deck_id),
        deck_total_count: deck_total_count|0,
        session_id: res.session_id,
        all_ids: allIds,
        queue,
        pos: 0,
        daily_target: dailyTarget,
        build,
        current_q: null,
        last_feedback: null,
      };

      await showSrsQuestion();
    }catch(e){
      qaCard.innerHTML = "";
      qaCard.appendChild(el("div",{class:"alert danger", text:`SRS start échoué: ${e.message||e}`}));
    }
  }

  async function renderSrsHeader(s){
    const b = (s && s.build) ? s.build : {};
    const due = (b.due_now_count != null) ? b.due_now_count : "?";
    const newSel = (b.new_selected != null) ? b.new_selected : "?";
    const newAvail = (b.new_available != null) ? b.new_available : "?";
    return el("div",{class:"row"},
      el("div",{class:"col"},
        el("div",{class:"strong", text:`Réviser maintenant — ${s.deck_title}`}),
        el("div",{class:"muted", text:
          `File: ${Math.min(s.pos+1, s.queue.length)}/${s.queue.length} • dues: ${due} • nouvelles: ${newSel}/${newAvail} • objectif/jour: ${s.daily_target}`
        })
      ),
      el("div",{class:"col right"},
        el("button",{class:"btn", text:"Quitter", onclick: async()=>{
          state.training.srs = null;
          qaCard.innerHTML = "";
          await loadDecks();
        }})
      )
    );
  // CDC Step18: fix syntax — renderSrsHeader must close with a single '}'
  }

  async function renderSrsStats(s){
    const prog = await TrainingIDB.srsDeckProgress(ns, s.deck_id);
    const seen = prog.seen_total|0;
    const corr = prog.correct_total|0;
    const rate = seen > 0 ? Math.round((corr / seen) * 100) : 0;

    const stats = el("div",{class:"card"},
      el("div",{class:"row"},
        el("div",{class:"badges"},
          el("span",{class:"badge warn", text:`Dues maintenant: ${prog.due_now_count|0}`}),
          el("span",{class:"badge", text:`Dues aujourd’hui: ${prog.due_today_count|0}`}),
          el("span",{class:"badge", text:`Vues: ${seen}`}),
          el("span",{class:"badge", text:`Taux: ${rate}%`}),
        ),
        el("div",{class:"col right"},
          el("button",{class:"btn", text:"Réinitialiser SRS", onclick: async()=>{
            if(!confirm("Réinitialiser la progression SRS de ce deck ? (suppression locale uniquement)")) return;
            await TrainingIDB.srsResetDeck(ns, s.deck_id);
            await loadDecks();
            await startSrsReview(s.deck_id, s.deck_total_count, s.deck_title);
          }})
        )
      )
    );

    if(Array.isArray(prog.weak_tags) && prog.weak_tags.length){
      const box = el("div",{class:"muted"});
      box.appendChild(el("div",{class:"strong", text:"Tags les plus faibles (approx.)"}));
      const ul = el("ul",{});
      for(const t of prog.weak_tags){
        const p = Math.round((Number(t.rate)||0) * 100);
        ul.appendChild(el("li",{text:`${t.tag} — ${p}% (${t.correct}/${t.seen})`}));
      }
      box.appendChild(ul);
      stats.appendChild(box);
    }

    return stats;
  }

  async function showSrsQuestion(){
    const s = state.training.srs;
    if(!s) return;

    qaCard.innerHTML = "";
    qaCard.appendChild(await renderSrsHeader(s));

    try{
      qaCard.appendChild(await renderSrsStats(s));
    }catch(_e){
      // stats best-effort
    }

    if(s.pos >= s.queue.length){
      qaCard.appendChild(el("div",{class:"alert", text:"Session SRS terminée."}));
      return;
    }

    const qid = s.queue[s.pos];
    const q = await api.getJson(`/training/question?session_id=${encodeURIComponent(s.session_id)}&question_id=${encodeURIComponent(qid)}`);
    s.current_q = q;
    s.last_feedback = null;

    qaCard.appendChild(el("div",{class:"muted", text:`Question ${s.pos+1}/${s.queue.length}`}));    
    qaCard.appendChild(el("h4",{text:q.prompt}));

    const choices = el("div",{class:"choices"});
    (q.choices||[]).forEach((c, idx)=>{
      const b = el("button",{class:"choice", text:c});
      b.addEventListener("click", ()=>submitSrsAnswer(idx));
      choices.appendChild(b);
    });
    qaCard.appendChild(choices);

    qaCard.appendChild(el("div",{class:"muted", text:"Clique une réponse pour valider."}));
  }

  async function submitSrsAnswer(idx){
    const s = state.training.srs;
    const q = s && s.current_q;
    if(!s || !q) return;

    // Disable choices
    qaCard.querySelectorAll("button.choice").forEach(b=>b.disabled=true);

    try{
      const res = await api.postJson("/training/answer", {
        session_id: s.session_id,
        question_id: q.question_id,
        answer: { type: "single", idx }
      });

      s.last_feedback = res;
      const ok = !!res.is_correct;

      qaCard.appendChild(el("div",{class: ok ? "alert ok" : "alert danger",
        text: ok ? "✅ Bonne réponse" : "❌ Mauvaise réponse"
      }));

      // correction (training only; server-truth)
      const correct = res.correct || {};
      if(correct.type === "single" && Number.isInteger(correct.idx)){
        const ci = correct.idx;
        qaCard.appendChild(el("div",{class:"muted", text:`Réponse correcte : ${q.choices[ci] ?? ("#" + ci)}`}));
      } else if(correct.type === "multi" && Array.isArray(correct.idx)){
        const labels = correct.idx.map(i=>q.choices[i] ?? ("#" + i)).join(", ");
        qaCard.appendChild(el("div",{class:"muted", text:`Réponses correctes : ${labels}`}));
      }

      qaCard.appendChild(el("div",{class:"card"},
        el("div",{class:"strong", text:"Explication"}),
        el("div",{text: res.explanation || ""})
      ));

      // CDC Step18: grade after answer, to schedule next review (Again/Hard/Good/Easy).
      qaCard.appendChild(el("div",{class:"muted", text:"Qualité de rappel (SRS) :"}));

      const gradeRow = el("div",{class:"row"});
      const mk = (grade, label)=> el("button",{class:"btn", text: label, onclick: ()=>applySrsGrade(grade, ok)});
      gradeRow.appendChild(mk("again","Again"));
      gradeRow.appendChild(mk("hard","Hard"));
      gradeRow.appendChild(mk("good","Good"));
      gradeRow.appendChild(mk("easy","Easy"));
      qaCard.appendChild(gradeRow);
    }catch(e){
      qaCard.appendChild(el("div",{class:"alert danger", text:`Answer échoué: ${e.message||e}`}));
    }
  }

  async function applySrsGrade(grade, isCorrect){
    const s = state.training.srs;
    const q = s && s.current_q;
    if(!s || !q) return;

    // Disable grade buttons to avoid double-click
    qaCard.querySelectorAll("button.btn").forEach(b=>{
      if(["Again","Hard","Good","Easy"].includes(String(b.textContent||"").trim())) b.disabled = true;
    });

    try{
      const tags = extractTagsFromTrainingQuestion(q);
      await TrainingIDB.srsApply(ns, s.deck_id, q.question_id, grade, isCorrect, tags);
    }catch(e){
      qaCard.appendChild(el("div",{class:"alert danger", text:`SRS update échoué: ${e.message||e}`}));
      return;
    }

    s.pos = Math.min(s.pos + 1, s.queue.length);
    await showSrsQuestion();
  }


  async function showCurrentQuestion(){
    qaCard.innerHTML = "";
    const s = state.training.session;
    if(!s || !s.order || s.order.length===0){
      qaCard.appendChild(el("div",{class:"muted", text:"Aucune question dans cette session."}));
      return;
    }
    const qid = s.order[s.pos];
    const q = await api.getJson(`/training/question?session_id=${encodeURIComponent(s.session_id)}&question_id=${encodeURIComponent(qid)}`);
    state.training.current = q;
    state.training.feedback = null;

    qaCard.appendChild(el("div",{class:"muted", text:`Mode: ${s.mode} • ${s.pos+1}/${s.order.length}`}));
    qaCard.appendChild(el("h4",{text:q.prompt}));

    const choices = el("div",{class:"choices"});
    (q.choices||[]).forEach((c, idx)=>{
      const b = el("button",{class:"choice", text:c});
      b.addEventListener("click", ()=>submitAnswer(idx));
      choices.appendChild(b);
    });
    qaCard.appendChild(choices);

    qaCard.appendChild(el("div",{class:"muted", text:"Clique une réponse pour valider."}));
  }

  async function submitAnswer(idx){
    const s = state.training.session;
    const q = state.training.current;
    if(!s || !q) return;

    // Disable buttons
    qaCard.querySelectorAll("button.choice").forEach(b=>b.disabled=true);

    try{
      const res = await api.postJson("/training/answer", {
        session_id: s.session_id,
        question_id: q.question_id,
        answer: { type: "single", idx }
      });

      state.training.feedback = res;

      const ok = !!res.is_correct;
      const fb = el("div",{class: ok ? "alert ok" : "alert danger",
        text: ok ? "✅ Bonne réponse" : "❌ Mauvaise réponse"
      });
      qaCard.appendChild(fb);

      // Show correct answer indices (server-truth)
      const correct = res.correct || {};
      if(correct.type === "single" && Number.isInteger(correct.idx)){
        const ci = correct.idx;
        qaCard.appendChild(el("div",{class:"muted", text:`Réponse correcte : ${q.choices[ci] ?? ("#" + ci)}`}));
      } else if(correct.type === "multi" && Array.isArray(correct.idx)){
        const labels = correct.idx.map(i=>q.choices[i] ?? ("#" + i)).join(", ");
        qaCard.appendChild(el("div",{class:"muted", text:`Réponses correctes : ${labels}`}));
      }

      qaCard.appendChild(el("div",{class:"card"},
        el("div",{class:"strong", text:"Explication"}),
        el("div",{text: res.explanation || ""})
      ));

      qaCard.appendChild(el("div",{class:"muted", text:`Erreurs restantes : ${res.mistakes_remaining}`}));

      const nextBtn = el("button",{class:"btn", text:"Question suivante"});
      nextBtn.addEventListener("click", async ()=>{
        // advance
        s.pos = Math.min(s.pos + 1, s.order.length);
        if(s.pos >= s.order.length){
          qaCard.innerHTML = "";
          qaCard.appendChild(el("div",{class:"alert", text:"Session terminée."}));
          return;
        }
        await showCurrentQuestion();
      });
      qaCard.appendChild(nextBtn);
    }catch(e){
      qaCard.appendChild(el("div",{class:"alert danger", text:`Answer échoué: ${e.message||e}`}));
    }
  }

  await loadDecks();
}

async function renderTrainingLocalTab(root){
  root.innerHTML = "";

  if(typeof indexedDB === "undefined" || !window.TrainingIDB){
    root.appendChild(el("div",{class:"card"},
      el("div",{class:"alert danger", text:"IndexedDB indisponible : les decks locaux ne peuvent pas être utilisés sur ce navigateur."})
    ));
    return;
  }

  const ns = (state.me && state.me.user_storage_ns) ? state.me.user_storage_ns : null;

  if(!state.local_training) state.local_training = { view: "list", deck_id: null, study: null };

  const topBar = el("div",{class:"card"},
    el("div",{class:"row"},
      el("h4",{text:"Mes decks (local-first)"}),
      el("div",{class:"muted", text:"Stockés uniquement dans IndexedDB sur cet appareil (aucune synch serveur)."})
    )
  );
  root.appendChild(topBar);

  const panel = el("div",{});
  root.appendChild(panel);

  function downloadJson(filename, obj){
    const blob = new Blob([JSON.stringify(obj, null, 2)], { type: "application/json" });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(()=> URL.revokeObjectURL(a.href), 2000);
  }

  function parseTags(s){
    if(!s) return [];
    return s.split(",").map(x=>x.trim()).filter(Boolean).slice(0, 32);
  }

  function choiceId(){
    try{
      const u = uuidv4();
      return u.replace(/-/g,"").slice(0, 8);
    }catch(_e){
      return String(Math.random()).slice(2,10);
    }
  }

  function validateCardDraft(d){
    if(!d) return "Carte invalide";
    const stem = String(d.stem||"").trim();
    if(!stem) return "Énoncé (stem) obligatoire.";
    if(stem.length > 8000) return "Énoncé trop long (max 8000).";
    const qtype = d.qtype;
    if(qtype !== "SCQ" && qtype !== "MCQ" && qtype !== "TF") return "Type invalide.";

    if(qtype === "TF"){
      if(!d.correct || typeof d.correct.value !== "boolean") return "TF: valeur true/false obligatoire.";
      return null;
    }

    const choices = Array.isArray(d.choices) ? d.choices : [];
    if(choices.length < 2) return `${qtype}: au moins 2 choix.`;
    if(choices.length > 12) return `${qtype}: trop de choix (max 12).`;
    for(const c of choices){
      const t = String(c.text||"").trim();
      if(!t) return "Un choix ne peut pas être vide.";
      if(t.length > 2000) return "Texte de choix trop long (max 2000).";
    }

    if(qtype === "SCQ"){
      if(!d.correct || !d.correct.choice_id) return "SCQ: choisir exactement 1 réponse correcte.";
      const ok = choices.some(c=>c.id === d.correct.choice_id);
      if(!ok) return "SCQ: réponse correcte invalide.";
    }else{
      const ids = (d.correct && Array.isArray(d.correct.choice_ids)) ? d.correct.choice_ids : [];
      if(ids.length < 1) return "MCQ: au moins 1 réponse correcte.";
      const set = new Set(choices.map(c=>c.id));
      for(const id of ids){
        if(!set.has(id)) return "MCQ: réponse correcte invalide.";
      }
    }

    const explain = d.explain == null ? "" : String(d.explain);
    if(explain.length > 8000) return "Explication trop longue (max 8000).";
    return null;
  }

  function normalizeCardForSave(d, deck_id){
    const now = Date.now();
    const card = {
      card_id: d.card_id || uuidv4(),
      deck_id,
      qtype: d.qtype,
      stem: String(d.stem||"").trim(),
      choices: (d.qtype === "TF") ? [] : (d.choices||[]).map(c=>({ id: c.id, text: String(c.text||"").trim() })),
      correct: d.correct,
      explain: d.explain ? String(d.explain).trim() : "",
      tags: Array.isArray(d.tags) ? d.tags : [],
      reps: Number.isFinite(d.reps) ? d.reps : 0,
      lapses: Number.isFinite(d.lapses) ? d.lapses : 0,
      ease: Number.isFinite(d.ease) ? d.ease : 2.5,
      interval_days: Number.isFinite(d.interval_days) ? d.interval_days : 0,
      due_at_ms: Number.isFinite(d.due_at_ms) ? d.due_at_ms : now,
      last_review_ms: (d.last_review_ms == null || Number.isFinite(d.last_review_ms)) ? d.last_review_ms : null,
      last_grade: (d.last_grade == null || Number.isFinite(d.last_grade)) ? d.last_grade : null,
      created_at_ms: Number.isFinite(d.created_at_ms) ? d.created_at_ms : now,
      updated_at_ms: now,
    };
    return card;
  }

  async function ensure(){
    try{
      await TrainingIDB.ensureDb(ns);
      return true;
    }catch(e){
      panel.innerHTML = "";
      panel.appendChild(el("div",{class:"card"},
        el("div",{class:"alert danger", text:"IndexedDB indisponible ou bloquée — impossible d’utiliser les decks locaux sur cet appareil."}),
        el("div",{class:"muted", text:String(e && e.message ? e.message : e)})
      ));
      return false;
    }
  }

  async function renderList(){
    panel.innerHTML = "";
    if(!(await ensure())) return;

    const card = el("div",{class:"card"});
    const header = el("div",{class:"row"},
      el("div",{class:"strong", text:"Decks locaux"}),
      el("div",{},
        el("button",{class:"btn", text:"+ Nouveau deck", onclick: ()=> renderCreateDeck()}),
      )
    );
    card.appendChild(header);

    const importBox = el("div",{class:"row"},
      el("div",{class:"muted", text:"Import JSON (deck) :"}),
      el("button",{class:"btn", text:"Importer un deck JSON…", onclick: ()=> renderImportDeck()})
    );
    card.appendChild(importBox);

    const list = el("div",{});
    card.appendChild(list);
    panel.appendChild(card);

    const rows = await TrainingIDB.listDecksWithStats(ns);
    if(!rows.length){
      list.appendChild(el("div",{class:"muted", text:"Aucun deck local pour l’instant."}));
      return;
    }

    for(const r of rows){
      const d = r.deck;
      const row = el("div",{class:"deckRow"});
      const meta = el("div",{class:"deckMeta"},
        el("div",{class:"strong", text:d.title}),
        el("div",{class:"badges"},
          el("span",{class:"badge", text:`Cartes: ${r.card_count}`}),
          el("span",{class:"badge warn", text:`Dues: ${r.due_count}`})
        )
      );
      const actions = el("div",{class:"row"},
        el("button",{class:"btn", text:"Étudier", onclick: ()=> renderStudy(d.deck_id)}),
        el("button",{class:"btn", text:"Éditer", onclick: ()=> renderEditor(d.deck_id)}),
        el("button",{class:"btn", text:"Exporter", onclick: async()=>{
          try{
            const payload = await TrainingIDB.exportDeck(ns, d.deck_id);
            downloadJson(`${d.title||"deck"}.json`, payload);
          }catch(e){ alert("Export échoué: " + (e.message||e)); }
        }}),
        el("button",{class:"btn danger", text:"Supprimer", onclick: async()=>{
          if(!confirm("Supprimer ce deck et toutes ses cartes ?")) return;
          await TrainingIDB.deleteDeck(ns, d.deck_id);
          await renderList();
        }})
      );
      row.appendChild(meta);
      row.appendChild(actions);
      list.appendChild(row);
    }
  }

  async function renderCreateDeck(){
    panel.innerHTML = "";
    if(!(await ensure())) return;

    const card = el("div",{class:"card"},
      el("h4",{text:"Nouveau deck"}),
      el("label",{text:"Titre"}),
      (function(){
        const inp = el("input",{type:"text", placeholder:"Ex: Cardiologie - QCM persos"});
        inp.maxLength = 64;
        return inp;
      })()
    );
    const inp = card.querySelector("input");
    const btn = el("button",{class:"btn", text:"Créer", onclick: async()=>{
      const title = String(inp.value||"").trim();
      if(!title){ alert("Titre obligatoire"); return; }
      if(title.length > 64){ alert("Titre trop long (max 64)"); return; }
      const now = Date.now();
      const deck = { deck_id: uuidv4(), title, created_at_ms: now, updated_at_ms: now };
      await TrainingIDB.putDeck(ns, deck);
      state.local_training.deck_id = deck.deck_id;
      state.local_training.view = "edit";
      await renderEditor(deck.deck_id);
    }});
    const back = el("button",{class:"btn", text:"Retour", onclick: ()=> renderList()});
    card.appendChild(el("div",{class:"spacer"}));
    card.appendChild(el("div",{class:"row"}, btn, back));
    panel.appendChild(card);
    inp.focus();
  }

  async function renderImportDeck(){
    panel.innerHTML = "";
    if(!(await ensure())) return;

    const card = el("div",{class:"card"},
      el("h4",{text:"Importer un deck JSON"}),
      el("div",{class:"muted", text:"Colle ici le JSON exporté (format qcm-training-deck-v1)."}),
      el("textarea",{rows:12, placeholder:'{ "format":"qcm-training-deck-v1", ... }'}),
    );
    const ta = card.querySelector("textarea");
    const actionRow = el("div",{class:"row"});
    const btnImport = el("button",{class:"btn", text:"Importer", onclick: async()=>{
      let payload;
      try{ payload = JSON.parse(ta.value); }catch(e){ alert("JSON invalide"); return; }
      const deckId = payload && payload.deck && payload.deck.deck_id;
      const exists = deckId ? await TrainingIDB.getDeck(ns, deckId) : null;
      let action = "merge";
      if(exists){
        action = confirm("Deck existant détecté. OK = Fusionner, Annuler = Remplacer") ? "merge" : "replace";
      }
      try{
        await TrainingIDB.importDeck(ns, payload, action);
        alert("Import OK.");
        await renderList();
      }catch(e){
        alert("Import échoué: " + (e.message||e));
      }
    }});
    const back = el("button",{class:"btn", text:"Retour", onclick: ()=> renderList()});
    actionRow.appendChild(btnImport);
    actionRow.appendChild(back);
    card.appendChild(el("div",{class:"spacer"}));
    card.appendChild(actionRow);
    panel.appendChild(card);
  }

  async function renderEditor(deck_id){
    panel.innerHTML = "";
    if(!(await ensure())) return;

    const deck = await TrainingIDB.getDeck(ns, deck_id);
    if(!deck){ panel.appendChild(el("div",{class:"alert danger", text:"Deck introuvable."})); return; }

    const cards = await TrainingIDB.listCards(ns, deck_id);

    const card = el("div",{class:"card"},
      el("div",{class:"row"},
        el("h4",{text:"Édition deck"}),
        el("button",{class:"btn", text:"Retour", onclick: ()=> renderList()})
      ),
      el("label",{text:"Titre"}),
      el("input",{type:"text", value: deck.title, maxLength:64})
    );
    const titleInp = card.querySelector("input");
    const btnSaveTitle = el("button",{class:"btn", text:"Enregistrer titre", onclick: async()=>{
      const t = String(titleInp.value||"").trim();
      if(!t){ alert("Titre obligatoire"); return; }
      if(t.length>64){ alert("Titre trop long (max 64)"); return; }
      deck.title = t;
      deck.updated_at_ms = Date.now();
      await TrainingIDB.putDeck(ns, deck);
      alert("Titre enregistré.");
    }});

    const btnAdd = el("button",{class:"btn", text:"+ Ajouter carte", onclick: ()=> renderCardEditor(deck_id, null)});
    const btnReset = el("button",{class:"btn", text:"Réinitialiser planning", onclick: async()=>{
      if(!confirm("Réinitialiser le planning SR de toutes les cartes ?")) return;
      await TrainingIDB.resetDeckScheduling(ns, deck_id);
      await renderEditor(deck_id);
    }});
    const btnImport = el("button",{class:"btn", text:"Importer JSON", onclick: ()=> renderImportIntoDeck(deck_id)});
    const btnExport = el("button",{class:"btn", text:"Exporter deck", onclick: async()=>{
      try{
        const payload = await TrainingIDB.exportDeck(ns, deck_id);
        downloadJson(`${deck.title||"deck"}.json`, payload);
      }catch(e){ alert("Export échoué: " + (e.message||e)); }
    }});

    card.appendChild(el("div",{class:"row"}, btnSaveTitle, btnAdd, btnImport, btnExport, btnReset));
    card.appendChild(el("div",{class:"spacer"}));

    if(!cards.length){
      card.appendChild(el("div",{class:"muted", text:"Aucune carte. Ajoute ta première carte."}));
    }else{
      const list = el("div",{class:"cardList"});
      for(const c of cards){
        const stem = String(c.stem||"").replace(/\s+/g," ").slice(0, 120);
        const due = (c.reps|0)===0 ? "nouvelle" : (c.due_at_ms ? new Date(c.due_at_ms).toLocaleDateString() : "");
        const row = el("div",{class:"cardRow"});
        const left = el("div",{},
          el("div",{class:"cardStem", text: stem}),
          el("div",{class:"muted small", text:`${c.qtype} • due: ${due} • reps:${c.reps||0} • lapses:${c.lapses||0}`}),
          (c.tags && c.tags.length) ? el("div",{class:"badges"}, ...c.tags.slice(0,8).map(t=>el("span",{class:"badge", text:t}))) : el("span",{})
        );
        const actions = el("div",{class:"row"},
          el("button",{class:"btn", text:"Éditer", onclick: ()=> renderCardEditor(deck_id, c)}),
          el("button",{class:"btn danger", text:"Supprimer", onclick: async()=>{
            if(!confirm("Supprimer cette carte ?")) return;
            await TrainingIDB.deleteCard(ns, c.card_id);
            await renderEditor(deck_id);
          }})
        );
        row.appendChild(left);
        row.appendChild(actions);
        list.appendChild(row);
      }
      card.appendChild(list);
    }

    panel.appendChild(card);
  }

  async function renderImportIntoDeck(deck_id){
    panel.innerHTML = "";
    if(!(await ensure())) return;

    const deck = await TrainingIDB.getDeck(ns, deck_id);
    if(!deck){ alert("Deck introuvable"); await renderList(); return; }

    const card = el("div",{class:"card"},
      el("div",{class:"row"},
        el("h4",{text:`Importer JSON dans “${deck.title}”`}),
        el("button",{class:"btn", text:"Retour", onclick: ()=> renderEditor(deck_id)})
      ),
      el("div",{class:"muted", text:"Colle un JSON exporté (format qcm-training-deck-v1). Si le deck_id est identique, tu peux fusionner ou remplacer."}),
      el("textarea",{rows:12})
    );
    const ta = card.querySelector("textarea");

    const btnMerge = el("button",{class:"btn", text:"Fusionner", onclick: async()=> doImport("merge")});
    const btnReplace = el("button",{class:"btn danger", text:"Remplacer", onclick: async()=> doImport("replace")});

    async function doImport(action){
      let payload;
      try{ payload = JSON.parse(ta.value); }catch(e){ alert("JSON invalide"); return; }
      const deckId = payload && payload.deck && payload.deck.deck_id;
      if(deckId !== deck_id){
        if(!confirm("Le deck_id du JSON est différent. Importer quand même (crée/maj un autre deck) ?")) return;
      }
      try{
        await TrainingIDB.importDeck(ns, payload, action);
        alert("Import OK.");
        if(deckId === deck_id) await renderEditor(deck_id);
        else await renderList();
      }catch(e){
        alert("Import échoué: " + (e.message||e));
      }
    }

    card.appendChild(el("div",{class:"row"}, btnMerge, btnReplace));
    panel.appendChild(card);
  }

  function renderCardEditor(deck_id, existing){
    panel.innerHTML = "";

    const deckTitle = "(deck)";
    const draft = existing ? JSON.parse(JSON.stringify(existing)) : {
      card_id: null,
      qtype: "SCQ",
      stem: "",
      choices: [{id:choiceId(), text:""}, {id:choiceId(), text:""}],
      correct: { choice_id: null },
      explain: "",
      tags: [],
      reps: 0, lapses: 0, ease: 2.5, interval_days: 0, due_at_ms: Date.now(),
      last_review_ms: null, last_grade: null,
      created_at_ms: Date.now(),
    };

    function rebuildCorrectDefaults(){
      if(draft.qtype === "TF"){
        draft.choices = [];
        draft.correct = (draft.correct && typeof draft.correct.value === "boolean") ? draft.correct : { value: true };
      }else if(draft.qtype === "SCQ"){
        if(!Array.isArray(draft.choices) || draft.choices.length < 2){
          draft.choices = [{id:choiceId(), text:""}, {id:choiceId(), text:""}];
        }
        const cid = draft.correct && draft.correct.choice_id;
        draft.correct = { choice_id: cid || draft.choices[0].id };
      }else{
        if(!Array.isArray(draft.choices) || draft.choices.length < 2){
          draft.choices = [{id:choiceId(), text:""}, {id:choiceId(), text:""}];
        }
        const ids = (draft.correct && Array.isArray(draft.correct.choice_ids)) ? draft.correct.choice_ids : [];
        draft.correct = { choice_ids: ids.length ? ids : [draft.choices[0].id] };
      }
    }
    rebuildCorrectDefaults();

    const card = el("div",{class:"card"},
      el("div",{class:"row"},
        el("h4",{text: existing ? "Éditer carte" : "Ajouter carte"}),
        el("button",{class:"btn", text:"Retour", onclick: ()=> renderEditor(deck_id)})
      ),
      el("label",{text:"Type"}),
      (function(){
        const sel = el("select",{});
        ["SCQ","MCQ","TF"].forEach(t=> sel.appendChild(el("option",{value:t, text:t})));
        sel.value = draft.qtype;
        sel.onchange = ()=>{
          draft.qtype = sel.value;
          rebuildCorrectDefaults();
          renderCardEditor(deck_id, draft); // re-render
        };
        return sel;
      })(),
      el("label",{text:"Énoncé (stem)"}),
      el("textarea",{rows:5, value: draft.stem || ""}),
      el("label",{text:"Choix / Correct"})
    );
    const stemTa = card.querySelector("textarea");
    stemTa.oninput = ()=> draft.stem = stemTa.value;

    const choiceBox = el("div",{});
    card.appendChild(choiceBox);

    function renderChoices(){
      choiceBox.innerHTML = "";
      if(draft.qtype === "TF"){
        const sel = el("select",{});
        sel.appendChild(el("option",{value:"true", text:"Vrai"}));
        sel.appendChild(el("option",{value:"false", text:"Faux"}));
        sel.value = (draft.correct && draft.correct.value) ? "true" : "false";
        sel.onchange = ()=>{ draft.correct = { value: sel.value === "true" }; };
        choiceBox.appendChild(el("div",{class:"row"}, el("div",{text:"Réponse correcte:"}), sel));
        return;
      }

      for(let i=0;i<draft.choices.length;i++){
        const c = draft.choices[i];
        const row = el("div",{class:"choiceEditorRow"});
        const inp = el("input",{type:"text", value: c.text || "", placeholder:`Choix ${i+1}`});
        inp.maxLength = 2000;
        inp.oninput = ()=>{ c.text = inp.value; };

        let correctEl;
        if(draft.qtype === "SCQ"){
          correctEl = el("input",{type:"radio", name:"correct_scq"});
          correctEl.checked = (draft.correct && draft.correct.choice_id === c.id);
          correctEl.onchange = ()=>{ draft.correct = { choice_id: c.id }; };
        }else{
          correctEl = el("input",{type:"checkbox"});
          correctEl.checked = draft.correct && Array.isArray(draft.correct.choice_ids) && draft.correct.choice_ids.includes(c.id);
          correctEl.onchange = ()=>{
            const ids = (draft.correct && Array.isArray(draft.correct.choice_ids)) ? draft.correct.choice_ids.slice() : [];
            if(correctEl.checked){ if(!ids.includes(c.id)) ids.push(c.id); }
            else{ const j = ids.indexOf(c.id); if(j>=0) ids.splice(j,1); }
            draft.correct = { choice_ids: ids };
          };
        }

        const btnDel = el("button",{class:"btn", text:"–", onclick: ()=>{
          if(draft.choices.length <= 2){ alert("Minimum 2 choix."); return; }
          draft.choices.splice(i,1);
          rebuildCorrectDefaults();
          renderChoices();
        }});
        row.appendChild(correctEl);
        row.appendChild(inp);
        row.appendChild(btnDel);
        choiceBox.appendChild(row);
      }

      const btnAddChoice = el("button",{class:"btn", text:"+ Ajouter choix", onclick: ()=>{
        if(draft.choices.length >= 12){ alert("Max 12 choix."); return; }
        draft.choices.push({ id: choiceId(), text:"" });
        renderChoices();
      }});
      choiceBox.appendChild(btnAddChoice);
    }
    renderChoices();

    card.appendChild(el("label",{text:"Explication (optionnel)"}));
    const explainTa = el("textarea",{rows:4, value: draft.explain || ""});
    explainTa.maxLength = 8000;
    explainTa.oninput = ()=> draft.explain = explainTa.value;
    card.appendChild(explainTa);

    card.appendChild(el("label",{text:"Tags (optionnel)"}));
    const tagsInp = el("input",{type:"text", value: (draft.tags||[]).join(", "), placeholder:"tag1, tag2"});
    tagsInp.oninput = ()=> draft.tags = parseTags(tagsInp.value);
    card.appendChild(tagsInp);

    const btnSave = el("button",{class:"btn", text:"Enregistrer", onclick: async()=>{
      draft.stem = stemTa.value;
      draft.tags = parseTags(tagsInp.value);
      const err = validateCardDraft(draft);
      if(err){ alert(err); return; }
      const saved = normalizeCardForSave(draft, deck_id);
      // init SR for truly new cards (reps==0 and no last_review)
      if(existing == null){
        const init = TrainingIDB.srInit(Date.now());
        saved.reps = init.reps;
        saved.lapses = init.lapses;
        saved.ease = init.ease;
        saved.interval_days = init.interval_days;
        saved.due_at_ms = init.due_at_ms;
        saved.last_review_ms = init.last_review_ms;
        saved.last_grade = init.last_grade;
      }
      await TrainingIDB.putCard(ns, saved);
      await renderEditor(deck_id);
    }});

    card.appendChild(el("div",{class:"spacer"}));
    card.appendChild(el("div",{class:"row"}, btnSave, el("button",{class:"btn", text:"Annuler", onclick: ()=> renderEditor(deck_id)})));

    panel.appendChild(card);
  }

  async function renderStudy(deck_id){
    panel.innerHTML = "";
    if(!(await ensure())) return;

    const deck = await TrainingIDB.getDeck(ns, deck_id);
    if(!deck){ panel.appendChild(el("div",{class:"alert danger", text:"Deck introuvable."})); return; }

    const card = el("div",{class:"card"},
      el("div",{class:"row"},
        el("h4",{text:`Étudier — ${deck.title}`}),
        el("button",{class:"btn", text:"Retour", onclick: ()=> renderList()})
      )
    );

    const modeSel = el("select",{});
    modeSel.appendChild(el("option",{value:"dues", text:"Aujourd’hui (dues)"}));
    modeSel.appendChild(el("option",{value:"new", text:"Nouvelles"}));
    modeSel.appendChild(el("option",{value:"errors", text:"Erreurs récentes"}));

    const maxInp = el("input",{type:"number", value:"20", min:"1", max:"200"});
    const btnStart = el("button",{class:"btn", text:"Démarrer", onclick: async()=>{
      const mode = modeSel.value;
      const maxN = parseInt(maxInp.value||"20",10);
      const queue = await TrainingIDB.buildStudyQueue(ns, deck_id, mode, maxN);
      if(queue.length === 0){ alert("Aucune carte disponible dans ce mode."); return; }
      await runStudy(deck_id, queue);
    }});

    card.appendChild(el("div",{class:"row"},
      el("div",{text:"Mode:"}), modeSel,
      el("div",{text:"Max:"}), maxInp,
      btnStart
    ));

    card.appendChild(el("div",{class:"muted", text:"Après chaque réponse : feedback immédiat, puis choisis une qualité (Encore/Difficile/OK/Facile) pour planifier la prochaine révision."}));
    panel.appendChild(card);
  }

  function isCorrect(card, answer){
    if(card.qtype === "TF"){
      return !!answer.value === !!card.correct.value;
    }
    if(card.qtype === "SCQ"){
      return answer.choice_id && card.correct && answer.choice_id === card.correct.choice_id;
    }
    // MCQ
    const a = Array.isArray(answer.choice_ids) ? answer.choice_ids.slice().sort() : [];
    const c = (card.correct && Array.isArray(card.correct.choice_ids)) ? card.correct.choice_ids.slice().sort() : [];
    if(a.length !== c.length) return false;
    for(let i=0;i<a.length;i++){ if(a[i] !== c[i]) return false; }
    return true;
  }

  async function runStudy(deck_id, queue){
    panel.innerHTML = "";
    const deck = await TrainingIDB.getDeck(ns, deck_id);
    const wrap = el("div",{class:"card"});
    panel.appendChild(wrap);

    let pos = 0;

    async function renderCurrent(){
      wrap.innerHTML = "";
      if(pos >= queue.length){
        wrap.appendChild(el("div",{class:"alert ok", text:"Session terminée ✅"}));
        wrap.appendChild(el("button",{class:"btn", text:"Retour au deck", onclick: ()=> renderEditor(deck_id)}));
        return;
      }

      const card = await TrainingIDB.getCard(ns, queue[pos]);
      if(!card){
        pos += 1;
        await renderCurrent();
        return;
      }

      wrap.appendChild(el("div",{class:"row"},
        el("div",{class:"strong", text:`Carte ${pos+1}/${queue.length}`}),
        el("div",{class:"muted", text:`reps:${card.reps||0} • lapses:${card.lapses||0}`})
      ));
      wrap.appendChild(el("div",{class:"spacer"}));
      wrap.appendChild(el("div",{class:"strong", text: card.stem}));

      const answer = {};
      const answerBox = el("div",{class:"card"});

      if(card.qtype === "TF"){
        const sel = el("select",{});
        sel.appendChild(el("option",{value:"true", text:"Vrai"}));
        sel.appendChild(el("option",{value:"false", text:"Faux"}));
        sel.value = "true";
        answerBox.appendChild(sel);
        answer.value = true;
        sel.onchange = ()=>{ answer.value = sel.value === "true"; };
      }else if(card.qtype === "SCQ"){
        const grp = "a_" + card.card_id;
        answer.choice_id = null;
        for(const ch of (card.choices||[])){
          const row = el("div",{class:"choiceEditorRow"});
          const r = el("input",{type:"radio", name: grp});
          r.onchange = ()=>{ answer.choice_id = ch.id; };
          row.appendChild(r);
          row.appendChild(el("div",{text: ch.text}));
          answerBox.appendChild(row);
        }
      }else{
        answer.choice_ids = [];
        for(const ch of (card.choices||[])){
          const row = el("div",{class:"choiceEditorRow"});
          const cb = el("input",{type:"checkbox"});
          cb.onchange = ()=>{
            if(cb.checked){
              if(!answer.choice_ids.includes(ch.id)) answer.choice_ids.push(ch.id);
            }else{
              const i = answer.choice_ids.indexOf(ch.id);
              if(i>=0) answer.choice_ids.splice(i,1);
            }
          };
          row.appendChild(cb);
          row.appendChild(el("div",{text: ch.text}));
          answerBox.appendChild(row);
        }
      }

      wrap.appendChild(answerBox);

      const btnValidate = el("button",{class:"btn", text:"Valider", onclick: async()=>{
        const ok = isCorrect(card, answer);
        // lock UI
        btnValidate.disabled = true;
        // feedback
        wrap.appendChild(el("div",{class: ok ? "alert ok" : "alert danger", text: ok ? "✅ Correct" : "❌ Incorrect"}));
        if(card.explain){
          wrap.appendChild(el("div",{class:"card"},
            el("div",{class:"strong", text:"Explication"}),
            el("div",{text: card.explain})
          ));
        }

        // quality buttons -> grades
        const qrow = el("div",{class:"row"},
          el("button",{class:"btn", text:"Encore", onclick: ()=> gradeAndNext(1)}),
          el("button",{class:"btn", text:"Difficile", onclick: ()=> gradeAndNext(3)}),
          el("button",{class:"btn", text:"OK", onclick: ()=> gradeAndNext(4)}),
          el("button",{class:"btn", text:"Facile", onclick: ()=> gradeAndNext(5)}),
        );
        wrap.appendChild(el("div",{class:"muted", text:"Qualité (pour planifier la prochaine révision) :"}));
        wrap.appendChild(qrow);

        async function gradeAndNext(grade){
          try{
            const now = Date.now();
            TrainingIDB.srApply(card, grade, now);
            card.updated_at_ms = now;
            await TrainingIDB.putCard(ns, card);
          }catch(_e){
            // best-effort: do not block session
          }
          pos += 1;
          await renderCurrent();
        }
      }});

      wrap.appendChild(el("div",{class:"spacer"}));
      wrap.appendChild(btnValidate);
    }

    await renderCurrent();
  }

  // initial
  await renderList();
}

// ---- Admin view (minimal) ----
async function renderAdmin(){
    const app = $("#app");
    app.innerHTML = "";
    if(!state.me || state.me.role !== "admin"){
      app.appendChild(el("div",{class:"card"},
        el("h3",{text:"Admin"}),
        el("div",{class:"alert warn", text:"Connectez-vous en tant qu'admin."})
      ));
      app.appendChild(renderLoginCard());
      return;
    }

    // Stats
    const statsCard = el("div",{class:"card"}, el("h3",{text:"Admin"}));
    app.appendChild(statsCard);
    try{
      const stats = await api.getJson("/admin/stats");
      statsCard.appendChild(el("pre",{text: JSON.stringify(stats,null,2)}));
    }catch(e){
      statsCard.appendChild(el("div",{class:"alert danger", text:"Stats error: " + e.message}));
    }

    
    // Accès examen (liens dédiés)
    const accessCard = el("div",{class:"card"},
      el("h4",{text:"Accès examen (liens dédiés)"}),
      el("div",{class:"muted", text:"Générer un lien /join/<token> + un code court (usage: distribution contrôlée)."})
    );
    const accessEvId = el("input",{placeholder:"exam_version_id"});
    if(state.access && state.access.audience==="grader" && state.access.exam_version_id){
      accessEvId.value = state.access.exam_version_id;
      accessCard.appendChild(el("div",{class:"muted", text:"Accès dédié détecté (correcteur): " + (state.access.exam_title||state.access.exam_version_id)}));
      if(state.access.message) accessCard.appendChild(el("div",{class:"alert warn", text: state.access.message}));
    }
    const audSel = el("select",{},
      el("option",{value:"student", text:"Étudiant"}),
      el("option",{value:"grader", text:"Correcteur"})
    );
    const expMin = el("input",{placeholder:"expires_in_minutes (optionnel)", type:"number"});
    const maxUses = el("input",{placeholder:"max_uses (0=illimité)", type:"number"});
    const out = el("pre",{text:""});
    const listBox = el("div",{});
    const btnCreate = el("button",{class:"btn", text:"Créer lien", onclick: async()=>{
      try{
        const body = {audience: audSel.value};
        const e = parseInt(expMin.value||"",10);
        const m = parseInt(maxUses.value||"",10);
        if(!accessEvId.value){ alert("exam_version_id requis"); return; }
        if(!Number.isNaN(e)) body.expires_in_minutes = e;
        if(!Number.isNaN(m)) body.max_uses = m;
        const resp = await api.postJson("/admin/exam/" + encodeURIComponent(accessEvId.value) + "/access_link", body);
        out.textContent = JSON.stringify(resp,null,2);
        await refresh();
      }catch(e){ alert("Erreur: " + e.message); }
    }});
    const btnRefresh = el("button",{class:"btn", text:"Lister", onclick: async()=>{ await refresh(); }});

    accessCard.appendChild(el("label",{text:"exam_version_id"})); accessCard.appendChild(accessEvId);
    accessCard.appendChild(el("label",{text:"Audience"})); accessCard.appendChild(audSel);
    accessCard.appendChild(el("label",{text:"Expiration"})); accessCard.appendChild(expMin);
    accessCard.appendChild(el("label",{text:"Max uses"})); accessCard.appendChild(maxUses);
    accessCard.appendChild(el("div",{class:"spacer"}));
    accessCard.appendChild(btnCreate);
    accessCard.appendChild(btnRefresh);
    accessCard.appendChild(el("div",{class:"spacer"}));
    accessCard.appendChild(out);
    accessCard.appendChild(listBox);
    app.appendChild(accessCard);

    async function refresh(){
      listBox.innerHTML = "";
      if(!accessEvId.value) return;
      const rows = await api.getJson("/admin/exam/" + encodeURIComponent(accessEvId.value) + "/access_links");
      if(!rows || rows.length===0){ listBox.appendChild(el("div",{class:"muted", text:"Aucun lien."})); return; }
      const tbl = el("table",{class:"tbl"});
      const thead = el("tr",{}, el("th",{text:"code"}), el("th",{text:"audience"}), el("th",{text:"active"}), el("th",{text:"uses"}), el("th",{text:"expires"}), el("th",{text:""}));
      tbl.appendChild(thead);
      for(const r of rows){
        const tr = el("tr",{});
        tr.appendChild(el("td",{text:r.code}));
        tr.appendChild(el("td",{text:r.audience}));
        tr.appendChild(el("td",{text:r.active ? "1":"0"}));
        tr.appendChild(el("td",{text:`${r.use_count}/${r.max_uses===0?"∞":r.max_uses}`}));
        tr.appendChild(el("td",{text:r.expires_at_ms? new Date(r.expires_at_ms).toISOString():""}));
        const btn = el("button",{class:"btn", text:"Révoquer", onclick: async()=>{
          await api.postJson("/admin/access_link/" + encodeURIComponent(r.link_id) + "/revoke", {});
          await refresh();
        }});
        if(!r.active) btn.disabled = true;
        tr.appendChild(el("td",{}, btn));
        tbl.appendChild(tr);
      }
      listBox.appendChild(tbl);
    }
// Draft editor (guided + preview)
  const draftCard = el("div",{class:"card"});
  draftCard.appendChild(el("h3",{text:"Éditeur de draft (guidé)"}));
  const examsMsg = el("div",{class:"muted", text:""});
  const btnRefreshExams = el("button",{class:"btn", text:"Rafraîchir"});
  const btnNewDraft = el("button",{class:"btn", text:"+ Nouveau draft"});
  const examsBox = el("div",{});
  const importTitle = el("h4",{text:"Importer un draft JSON"});
  const importTa = el("textarea",{placeholder:"Coller ici un export qcm-exam-draft-v1 (ou un draft brut).", style:"width:100%;min-height:160px;"});
  const btnImportDraft = el("button",{class:"btn", text:"Importer (nouveau draft)"});
  const importOut = el("pre",{text:""});

  const editorBox = el("div",{});
  let editor = null; // {exam_id, draft, selected, dirty, showPreview, showSolution}

  function setDirty(v){
    if(!editor) return;
    editor.dirty = v;
    dirtyBadge.textContent = v ? "Unsaved changes" : "";
    window.onbeforeunload = (editor && editor.dirty) ? (()=>"Unsaved changes") : null;
  }

  function mkDefaultDraft(){
    return {
      title: "Nouveau examen",
      duration_ms: 30*60*1000,
      settings: {question_order_random:true, score_visible_to_student:false},
      items: [{
        qtype:"SCQ",
        stem:"",
        choices:[{id:uuidv4(), text:"Choix A"},{id:uuidv4(), text:"Choix B"}],
        correct:{choice_id:null},
        explanation:"",
        tags:[],
        weight_milli:10000
      }]
    };
  }

  async function downloadFromServer(path, filenameFallback){
    const res = await fetch(path, {headers: api.headers()});
    if(!res.ok) throw await httpError(res);
    const blob = await res.blob();
    const cd = res.headers.get("content-disposition");
    let filename = filenameFallback;
    if(cd){
      const m = /filename="([^"]+)"/.exec(cd);
      if(m) filename = m[1];
    }
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    setTimeout(()=>{ URL.revokeObjectURL(a.href); a.remove(); }, 0);
  }

  function renderPreviewItem(item, box, showSolution){
    box.innerHTML = "";
    const wrap = el("div",{class:"previewItem"});
    wrap.appendChild(el("div",{class:"qtype", text:item.qtype}));
    wrap.appendChild(el("div",{class:"stem", text:item.stem || "(énoncé vide)"}));

    const choiceWrap = el("div",{class:"choices"});
    let sel = new Set();
    function isCorrectChoiceId(cid){
      if(!showSolution) return false;
      if(item.qtype === "SCQ" && item.correct && item.correct.choice_id) return item.correct.choice_id === cid;
      if(item.qtype === "MCQ" && item.correct && Array.isArray(item.correct.choice_ids)) return item.correct.choice_ids.includes(cid);
      if(item.qtype === "TF" && item.correct && typeof item.correct.value === "boolean"){
        // convention: choices[0]=true, choices[1]=false
        const idx = item.choices.findIndex(c=>c.id===cid);
        return item.correct.value ? idx===0 : idx===1;
      }
      return false;
    }

    for(const ch of (item.choices||[])){
      const b = el("button",{class:"choiceBtn", text: ch.text, onclick: ()=>{
        if(item.qtype === "MCQ"){
          if(sel.has(ch.id)) sel.delete(ch.id); else sel.add(ch.id);
        }else{
          sel = new Set([ch.id]);
        }
        // purely local UI feedback
        for(const child of choiceWrap.children){
          child.classList.toggle("selected", sel.has(child.dataset.cid));
        }
      }});
      b.dataset.cid = ch.id;
      if(isCorrectChoiceId(ch.id)) b.classList.add("correct");
      choiceWrap.appendChild(b);
    }
    wrap.appendChild(choiceWrap);

    if(showSolution){
      const expl = (item.explanation || "").trim();
      if(expl) wrap.appendChild(el("div",{class:"explain", text: expl}));
    }
    box.appendChild(wrap);
  }

  function ensureCorrectShape(it){
    if(it.qtype === "SCQ"){
      if(!it.correct || typeof it.correct.choice_id !== "string") it.correct = {choice_id: it.choices[0]?.id || ""};
      if(!it.correct.choice_id && it.choices[0]) it.correct.choice_id = it.choices[0].id;
    }else if(it.qtype === "MCQ"){
      if(!it.correct || !Array.isArray(it.correct.choice_ids)) it.correct = {choice_ids: []};
      if(it.correct.choice_ids.length===0 && it.choices[0]) it.correct.choice_ids = [it.choices[0].id];
    }else if(it.qtype === "TF"){
      if(!it.choices || it.choices.length!==2){
        it.choices = [{id:uuidv4(), text:"Vrai"},{id:uuidv4(), text:"Faux"}];
      }
      if(!it.correct || typeof it.correct.value !== "boolean") it.correct = {value:true};
    }
  }

  const editorHeader = el("div",{class:"row"});
  const dirtyBadge = el("span",{class:"badgeWarn", text:""});
  editorHeader.appendChild(el("div",{style:"flex:1;"}, el("strong",{text:"Édition"}), el("span",{text:" "}), dirtyBadge));
  const btnCloseEditor = el("button",{class:"btn", text:"Fermer"});
  editorHeader.appendChild(btnCloseEditor);

  function renderEditor(){
    editorBox.innerHTML = "";
    if(!editor) return;

    const draft = editor.draft;
    const top = el("div",{class:"row"});
    const titleIn = el("input",{value:draft.title||"", placeholder:"Titre"});
    const durIn = el("input",{type:"number", value:String(draft.duration_ms||0), placeholder:"Durée (ms)"});
    const chkRand = el("input",{type:"checkbox"});
    chkRand.checked = !!(draft.settings && draft.settings.question_order_random);
    const chkScore = el("input",{type:"checkbox"});
    chkScore.checked = !!(draft.settings && draft.settings.score_visible_to_student);
    titleIn.oninput = ()=>{ draft.title = titleIn.value; setDirty(true); };
    durIn.oninput = ()=>{ draft.duration_ms = parseInt(durIn.value||"0",10)||0; setDirty(true); };
    chkRand.onchange = ()=>{ draft.settings.question_order_random = chkRand.checked; setDirty(true); };
    chkScore.onchange = ()=>{ draft.settings.score_visible_to_student = chkScore.checked; setDirty(true); };
    top.appendChild(el("div",{style:"flex:2;"}, el("label",{text:"Titre"}), titleIn));
    top.appendChild(el("div",{style:"flex:1;"}, el("label",{text:"Durée (ms)"}), durIn));
    top.appendChild(el("label",{class:"chk"}, chkRand, el("span",{text:"ordre aléatoire"})));
    top.appendChild(el("label",{class:"chk"}, chkScore, el("span",{text:"score visible"})));

    const btnRow = el("div",{class:"row"});
    const btnAdd = el("button",{class:"btn", text:"+ Ajouter question", onclick: ()=>{
      draft.items.push({
        qtype:"SCQ",
        stem:"",
        choices:[{id:uuidv4(), text:"Choix A"},{id:uuidv4(), text:"Choix B"}],
        correct:{choice_id:""},
        explanation:"",
        tags:[],
        weight_milli:10000
      });
      editor.selected = draft.items.length-1;
      ensureCorrectShape(draft.items[editor.selected]);
      setDirty(true);
      renderEditor();
    }});
    const btnDup = el("button",{class:"btn", text:"Dupliquer", onclick: ()=>{
      const src = draft.items[editor.selected];
      if(!src) return;
      const cloned = JSON.parse(JSON.stringify(src));
      // refresh choice ids to avoid collisions
      if(cloned.choices) cloned.choices = cloned.choices.map(c=>({id:uuidv4(), text:c.text}));
      // remap correct
      if(src.qtype==="SCQ"){
        const idx = src.choices.findIndex(c=>c.id===src.correct.choice_id);
        cloned.correct = {choice_id: cloned.choices[idx]?.id || cloned.choices[0]?.id || ""};
      }else if(src.qtype==="MCQ"){
        const idxs = (src.correct.choice_ids||[]).map(cid=>src.choices.findIndex(c=>c.id===cid)).filter(i=>i>=0);
        cloned.correct = {choice_ids: idxs.map(i=>cloned.choices[i]?.id).filter(Boolean)};
        if(cloned.correct.choice_ids.length===0 && cloned.choices[0]) cloned.correct.choice_ids=[cloned.choices[0].id];
      }else if(src.qtype==="TF"){
        cloned.correct = {value: !!src.correct.value};
      }
      draft.items.splice(editor.selected+1,0,cloned);
      editor.selected = editor.selected+1;
      setDirty(true);
      renderEditor();
    }});
    const btnDel = el("button",{class:"btn danger", text:"Supprimer", onclick: ()=>{
      if(draft.items.length<=1){ alert("Au moins une question est requise."); return; }
      draft.items.splice(editor.selected,1);
      editor.selected = Math.max(0, editor.selected-1);
      setDirty(true);
      renderEditor();
    }});
    const btnSave = el("button",{class:"btn primary", text:"Sauvegarder draft", onclick: async()=>{
      try{
        // ensure shapes
        for(const it of draft.items) ensureCorrectShape(it);
        await api.postJson("/admin/exam/" + encodeURIComponent(editor.exam_id) + "/draft", draft);
        setDirty(false);
        await refreshExams();
        alert("Draft sauvegardé.");
      }catch(e){ alert("Erreur: " + e.message); }
    }});
    const btnValidate = el("button",{class:"btn", text:"Valider", onclick: async()=>{
      try{
        if(editor.dirty){
          // save first so validate reflects current draft (server-side)
          for(const it of draft.items) ensureCorrectShape(it);
          await api.postJson("/admin/exam/" + encodeURIComponent(editor.exam_id) + "/draft", draft);
          setDirty(false);
          await refreshExams();
        }
        const resp = await api.postJson("/admin/exam/" + encodeURIComponent(editor.exam_id) + "/draft/validate", {});
        if(resp.ok) alert("OK");
        else{
          errorsPre.textContent = JSON.stringify(resp.errors,null,2);
          alert("Erreurs: " + resp.errors.length);
        }
      }catch(e){
        const details = (e.details && e.details.errors) ? e.details.errors : null;
        if(details) errorsPre.textContent = JSON.stringify(details,null,2);
        alert("Erreur: " + e.message);
      }
    }});
    const btnExport = el("button",{class:"btn", text:"Exporter draft", onclick: async()=>{
      try{
        await downloadFromServer("/admin/exam/" + encodeURIComponent(editor.exam_id) + "/export_draft.json", editor.exam_id + "_draft.json");
      }catch(e){ alert("Erreur: " + e.message); }
    }});
    const btnPreview = el("button",{class:"btn", text:"Prévisualiser", onclick: ()=>{
      editor.showPreview = !editor.showPreview;
      renderEditor();
    }});
    const btnSolution = el("button",{class:"btn", text:"Voir solution (admin)", onclick: ()=>{
      editor.showSolution = !editor.showSolution;
      renderEditor();
    }});
    btnRow.appendChild(btnAdd);
    btnRow.appendChild(btnDup);
    btnRow.appendChild(btnDel);
    btnRow.appendChild(btnSave);
    btnRow.appendChild(btnValidate);
    btnRow.appendChild(btnExport);
    btnRow.appendChild(btnPreview);
    btnRow.appendChild(btnSolution);

    const layout = el("div",{class:"draftLayout"});
    const left = el("div",{class:"draftLeft"});
    const mid = el("div",{class:"draftMid"});
    const right = el("div",{class:"draftRight"});

    // left: list
    for(let i=0;i<draft.items.length;i++){
      const it = draft.items[i];
      const snippet = (it.stem||"").replace(/\s+/g," ").slice(0,60);
      const b = el("button",{class:"itemBtn", text:`${i+1}. ${it.qtype} — ${snippet}`, onclick: ()=>{
        editor.selected = i;
        renderEditor();
      }});
      if(i===editor.selected) b.classList.add("active");
      left.appendChild(b);
    }

    // mid: form
    const it = draft.items[editor.selected];
    if(!it){ mid.appendChild(el("div",{text:"(aucune question)"})); }
    else{
      ensureCorrectShape(it);
      const qtypeSel = el("select",{}, el("option",{value:"SCQ", text:"SCQ"}), el("option",{value:"MCQ", text:"MCQ"}), el("option",{value:"TF", text:"TF"}));
      qtypeSel.value = it.qtype;
      qtypeSel.onchange = ()=>{
        it.qtype = qtypeSel.value;
        if(it.qtype==="TF"){
          it.choices = [{id:uuidv4(), text:"Vrai"},{id:uuidv4(), text:"Faux"}];
          it.correct = {value:true};
        }else{
          if(!it.choices || it.choices.length<2){
            it.choices = [{id:uuidv4(), text:"Choix A"},{id:uuidv4(), text:"Choix B"}];
          }
          if(it.qtype==="SCQ") it.correct = {choice_id: it.choices[0].id};
          if(it.qtype==="MCQ") it.correct = {choice_ids:[it.choices[0].id]};
        }
        setDirty(true);
        renderEditor();
      };
      const stemTa = el("textarea",{value:it.stem||"", style:"width:100%;min-height:120px;"});
      stemTa.oninput = ()=>{ it.stem = stemTa.value; setDirty(true); if(editor.showPreview) renderPreviewItem(it, previewBox, editor.showSolution); };

      mid.appendChild(el("label",{text:"Type"}));
      mid.appendChild(qtypeSel);
      mid.appendChild(el("label",{text:"Énoncé"}));
      mid.appendChild(stemTa);

      // choices editor
      const choicesBox = el("div",{class:"choicesEdit"});
      function rerenderChoices(){
        choicesBox.innerHTML = "";
        for(let ci=0; ci<it.choices.length; ci++){
          const ch = it.choices[ci];
          const inTxt = el("input",{value:ch.text||"", placeholder:`Choix ${ci+1}`});
          inTxt.oninput = ()=>{ ch.text = inTxt.value; setDirty(true); if(editor.showPreview) renderPreviewItem(it, previewBox, editor.showSolution); };
          const btnDelCh = el("button",{class:"btn small", text:"✕", onclick: ()=>{
            if(it.choices.length<=2){ alert("Au moins 2 choix."); return; }
            const removed = it.choices.splice(ci,1)[0];
            // adjust correct
            if(it.qtype==="SCQ" && it.correct.choice_id===removed.id){
              it.correct.choice_id = it.choices[0]?.id || "";
            }
            if(it.qtype==="MCQ"){
              it.correct.choice_ids = (it.correct.choice_ids||[]).filter(x=>x!==removed.id);
              if(it.correct.choice_ids.length===0 && it.choices[0]) it.correct.choice_ids=[it.choices[0].id];
            }
            setDirty(true);
            rerenderChoices();
            if(editor.showPreview) renderPreviewItem(it, previewBox, editor.showSolution);
          }});
          choicesBox.appendChild(el("div",{class:"row"}, inTxt, btnDelCh));
        }
        // correct selector
        const corrBox = el("div",{class:"correctPick"});
        if(it.qtype==="SCQ"){
          for(const ch of it.choices){
            const r = el("input",{type:"radio", name:"scq_correct"});
            r.checked = (it.correct.choice_id === ch.id);
            r.onchange = ()=>{ it.correct.choice_id = ch.id; setDirty(true); if(editor.showPreview) renderPreviewItem(it, previewBox, editor.showSolution); };
            corrBox.appendChild(el("label",{class:"chk"}, r, el("span",{text:" " + ch.text})));
          }
        }else if(it.qtype==="MCQ"){
          const set = new Set(it.correct.choice_ids||[]);
          for(const ch of it.choices){
            const c = el("input",{type:"checkbox"});
            c.checked = set.has(ch.id);
            c.onchange = ()=>{
              if(c.checked) set.add(ch.id); else set.delete(ch.id);
              it.correct.choice_ids = Array.from(set);
              if(it.correct.choice_ids.length===0 && it.choices[0]) it.correct.choice_ids=[it.choices[0].id];
              setDirty(true);
              if(editor.showPreview) renderPreviewItem(it, previewBox, editor.showSolution);
            };
            corrBox.appendChild(el("label",{class:"chk"}, c, el("span",{text:" " + ch.text})));
          }
        }else if(it.qtype==="TF"){
          const t = el("input",{type:"checkbox"});
          t.checked = !!it.correct.value;
          t.onchange = ()=>{ it.correct.value = t.checked; setDirty(true); if(editor.showPreview) renderPreviewItem(it, previewBox, editor.showSolution); };
          corrBox.appendChild(el("label",{class:"chk"}, t, el("span",{text:" Vrai"})));
          corrBox.appendChild(el("div",{class:"muted", text:"(désactivé = Faux)"}));
        }
        choicesBox.appendChild(el("div",{class:"spacer"}));
        choicesBox.appendChild(el("div",{text:"Réponse correcte"}));
        choicesBox.appendChild(corrBox);
      }
      rerenderChoices();

      const btnAddChoice = el("button",{class:"btn small", text:"+ Ajouter choix", onclick: ()=>{
        if(it.qtype==="TF"){ alert("TF = 2 choix fixes."); return; }
        if(it.choices.length>=12){ alert("Max 12 choix."); return; }
        it.choices.push({id:uuidv4(), text:""});
        setDirty(true);
        rerenderChoices();
        if(editor.showPreview) renderPreviewItem(it, previewBox, editor.showSolution);
      }});

      mid.appendChild(el("div",{class:"row"}, el("strong",{text:"Choix"}), btnAddChoice));
      mid.appendChild(choicesBox);

      const explTa = el("textarea",{value:it.explanation||"", placeholder:"Explication (optionnel)", style:"width:100%;min-height:80px;"});
      explTa.oninput = ()=>{ it.explanation = explTa.value; setDirty(true); if(editor.showPreview) renderPreviewItem(it, previewBox, editor.showSolution); };
      const tagsIn = el("input",{value:(it.tags||[]).join(", "), placeholder:"tags (comma-separated)"});
      tagsIn.oninput = ()=>{ it.tags = tagsIn.value.split(",").map(s=>s.trim()).filter(Boolean); setDirty(true); };
      const weightIn = el("input",{type:"number", value:String(it.weight_milli||10000), placeholder:"weight_milli"});
      weightIn.oninput = ()=>{ it.weight_milli = parseInt(weightIn.value||"0",10)||10000; setDirty(true); };

      mid.appendChild(el("label",{text:"Explication"}));
      mid.appendChild(explTa);
      mid.appendChild(el("label",{text:"Tags"}));
      mid.appendChild(tagsIn);
      mid.appendChild(el("label",{text:"Poids (milli)"}));
      mid.appendChild(weightIn);
    }

    // right: preview
    const previewBox = el("div",{});
    const errorsPre = el("pre",{text:""});
    if(editor.showPreview && it){
      renderPreviewItem(it, previewBox, editor.showSolution);
      right.appendChild(el("div",{class:"muted", text:"Preview (même DOM côté étudiant, sans envoi serveur)"}));
      right.appendChild(previewBox);
    }else{
      right.appendChild(el("div",{class:"muted", text:"(preview masquée)"}));
    }
    right.appendChild(el("div",{class:"muted", text:"Validation (retour serveur)"}));
    right.appendChild(errorsPre);

    layout.appendChild(left);
    layout.appendChild(mid);
    layout.appendChild(right);

    btnCloseEditor.onclick = ()=>{
      if(editor && editor.dirty && !confirm("Quitter sans sauvegarder ?")) return;
      editor = null;
      setDirty(false);
      renderEditor();
    };

    editorBox.appendChild(editorHeader);
    editorBox.appendChild(top);
    editorBox.appendChild(btnRow);
    editorBox.appendChild(layout);
  }

  async function openEditor(exam_id){
    try{
      const resp = await api.getJson("/admin/exam/" + encodeURIComponent(exam_id) + "/draft");
      const draft = {
        title: resp.title,
        duration_ms: resp.duration_ms,
        settings: resp.settings || {question_order_random:true, score_visible_to_student:false},
        items: resp.items || []
      };
      if(!draft.items.length) draft.items = mkDefaultDraft().items;
      editor = {exam_id: resp.exam_id || exam_id, draft, selected:0, dirty:false, showPreview:true, showSolution:false};
      setDirty(false);
      renderEditor();
    }catch(e){
      const details = (e.details && e.details.errors) ? e.details.errors : null;
      if(details) importOut.textContent = JSON.stringify(details,null,2);
      alert("Erreur: " + e.message);
    }
  }

  async function refreshExams(){
    try{
      const rows = await api.getJson("/admin/exams");
      examsBox.innerHTML = "";
      const tbl = el("table",{class:"tbl"});
      tbl.appendChild(el("tr",{}, el("th",{text:"title"}), el("th",{text:"updated"}), el("th",{text:"versions"}), el("th",{text:"latest exam_version_id"}), el("th",{text:""})));
      for(const r of rows){
        const tr = el("tr",{});
        tr.appendChild(el("td",{text:r.title}));
        tr.appendChild(el("td",{text:new Date(r.updated_at_ms).toISOString()}));
        tr.appendChild(el("td",{text:String(r.version_count)}));
        tr.appendChild(el("td",{text:r.latest_exam_version_id || ""}));
        const act = el("td",{});
        act.appendChild(el("button",{class:"btn small", text:"Éditer", onclick: ()=>openEditor(r.exam_id)}));
        act.appendChild(el("button",{class:"btn small", text:"Exporter", onclick: ()=>{ if(typeof QcmExport !== 'undefined') QcmExport.showExportModal(r.exam_id); else alert("Module d'export non chargé"); }}));
        act.appendChild(el("button",{class:"btn small", text:"Publier", onclick: async()=>{ try{ const resp = await api.postJson("/admin/qcm/" + encodeURIComponent(r.exam_id) + "/publish", {}); alert("Publié: " + resp.exam_version_id); }catch(e){ alert("Erreur: " + e.message);} }}));
        tr.appendChild(act);
        tbl.appendChild(tr);
      }
      examsBox.appendChild(tbl);
      examsMsg.textContent = rows.length ? "" : "(Aucun draft)";
    }catch(e){
      examsMsg.textContent = "Erreur chargement drafts: " + e.message;
    }
  }

  btnRefreshExams.onclick = refreshExams;

  btnNewDraft.onclick = async()=>{
    try{
      const d = mkDefaultDraft();
      // backend expects legacy exam_draft_v1 (stored in exams.draft_json)
      const legacy = {
        schema:"exam_draft_v1",
        title:d.title,
        duration_ms:d.duration_ms,
        question_order_random:d.settings.question_order_random,
        score_visible_to_student:d.settings.score_visible_to_student,
        questions: d.items.map(it=>{
          if(it.qtype==="TF" && (!it.choices || it.choices.length!==2)) it.choices=[{id:uuidv4(), text:"Vrai"},{id:uuidv4(), text:"Faux"}];
          const choices = (it.choices||[]).map(c=>({text:c.text}));
          let answer = {scq_index:0};
          if(it.qtype==="SCQ") answer = {scq_index:0};
          else if(it.qtype==="MCQ") answer = {mcq_indices:[0]};
          else if(it.qtype==="TF") answer = {tf_value:true};
          return {qtype:it.qtype, stem:it.stem, choices, answer, explanation:it.explanation||null, tags:it.tags||[], weight_milli:it.weight_milli||10000};
        })
      };
      const resp = await api.postJson("/admin/qcm", {exam_id:null, draft: legacy});
      await refreshExams();
      await openEditor(resp.exam_id);
    }catch(e){ alert("Erreur: " + e.message); }
  };

  btnImportDraft.onclick = async()=>{
    try{
      importOut.textContent = "";
      const txt = importTa.value;
      const resp = await api.postJson("/admin/exam/import_draft", {json: txt});
      importOut.textContent = "OK: " + resp.exam_id;
      importTa.value = "";
      await refreshExams();
      await openEditor(resp.exam_id);
    }catch(e){
      const details = (e.details && e.details.errors) ? e.details.errors : null;
      if(details) importOut.textContent = JSON.stringify(details,null,2);
      alert("Erreur: " + e.message);
    }
  };

  draftCard.appendChild(el("div",{class:"row"}, btnRefreshExams, btnNewDraft, examsMsg));
  draftCard.appendChild(examsBox);
  draftCard.appendChild(importTitle);
  draftCard.appendChild(importTa);
  draftCard.appendChild(el("div",{class:"row"}, btnImportDraft));
  draftCard.appendChild(importOut);
  draftCard.appendChild(editorBox);
  app.appendChild(draftCard);

  await refreshExams();

// Gate controls
    const gateCard = el("div",{class:"card"},
      el("h4",{text:"Contrôle gate (PREOPEN→ARMED→RUNNING→CLOSED)"}),
      el("div",{class:"muted", text:"Utilisez l'exam_version_id publié."})
    );
    const gateEvId = el("input",{placeholder:"exam_version_id", id:"adminEvId"});
    gateCard.appendChild(gateEvId);
    gateCard.appendChild(el("div",{class:"row"},
      el("button",{class:"btn", text:"Arm", onclick:()=>adminGate(gateEvId.value,"arm")}),
      el("button",{class:"btn", text:"Start", onclick:()=>adminGate(gateEvId.value,"start")}),
      el("button",{class:"btn", text:"Close", onclick:()=>adminGate(gateEvId.value,"close")}),
      el("button",{class:"btn", text:"Incident ON", onclick:()=>adminIncident(gateEvId.value,true)}),
      el("button",{class:"btn", text:"Incident OFF", onclick:()=>adminIncident(gateEvId.value,false)})
    ));
    app.appendChild(gateCard);
    // Cohortes & provisioning
    const cohortsCard = el("div",{class:"card"},
      el("h4",{text:"Cohortes"}),
      el("div",{class:"muted", text:"Provisioning par cohorte (import CSV) + gestion membres."})
    );

    const cohortName = el("input",{placeholder:"Nom cohorte (ex: TD1-2026)"});
    const btnCreateCohort = el("button",{class:"btn", text:"Créer cohorte", onclick: async()=>{
      try{
        const name = (cohortName.value||"").trim();
        if(!name) return alert("Nom cohorte requis");
        await api.postJson("/admin/cohorts", {name});
        cohortName.value = "";
        await loadCohorts();
      }catch(e){ showCohortMsg("Erreur création cohorte: " + e.message, true); }
    }});

    const cohortSel = el("select",{});
    const btnReloadCohorts = el("button",{class:"btn", text:"Rafraîchir", onclick: async()=>{
      await loadCohorts();
    }});
    const btnLoadMembers = el("button",{class:"btn", text:"Charger membres", onclick: async()=>{
      await loadMembers();
    }});

    const cohortMsg = el("div",{class:"muted", text:""});
    const membersBox = el("div",{});

    cohortsCard.appendChild(el("div",{class:"row"}, cohortName, btnCreateCohort));
    cohortsCard.appendChild(el("div",{class:"row"}, cohortSel, btnReloadCohorts, btnLoadMembers));
    cohortsCard.appendChild(cohortMsg);
    cohortsCard.appendChild(membersBox);
    app.appendChild(cohortsCard);

    const importCard = el("div",{class:"card"},
      el("h4",{text:"Import CSV étudiants"}),
      el("div",{class:"muted", text:"Le CSV doit commencer par l'en-tête: username,email,full_name"})
    );

    const modeSel = el("select",{},
      el("option",{value:"create_only", text:"create_only"}),
      el("option",{value:"upsert", text:"upsert"})
    );
    const csvArea = el("textarea",{rows:10, placeholder:"username,email,full_name\nstudent01,student01@example.com,Student 01\n..."});
    const importMsg = el("div",{class:"muted", text:""});
    const createdBox = el("div",{});
    let lastCreated = [];

    const btnImportCsv = el("button",{class:"btn", text:"Importer", onclick: async()=>{
      try{
        const cid = cohortSel.value;
        if(!cid) return alert("Sélectionnez une cohorte");
        const csv = csvArea.value || "";
        if(!csv.trim()) return alert("CSV requis");
        const resp = await api.postJson("/admin/cohorts/" + encodeURIComponent(cid) + "/import_csv", {csv, mode: modeSel.value});
        lastCreated = Array.isArray(resp.created) ? resp.created : [];
        renderCreated();
        const addedExisting = Array.isArray(resp.added_existing) ? resp.added_existing : [];
        const skippedExisting = Array.isArray(resp.skipped_existing) ? resp.skipped_existing : [];
        const rt = (typeof resp.rows_total === "number") ? resp.rows_total : null;
                const msg = `Import OK. Créés: ${lastCreated.length}` +
                  (addedExisting.length ? ` | Ajoutés: ${addedExisting.length}` : "") +
                  (skippedExisting.length ? ` | Skippés: ${skippedExisting.length}` : "") +
                  (rt !== null ? ` | Rows: ${rt}` : "");
                showImportMsg(msg, false);
      }catch(e){ showImportMsg("Erreur import: " + e.message, true); }
    }});

    const btnDlCreds = el("button",{class:"btn", text:"Télécharger CSV credentials", onclick: ()=>{
      if(!lastCreated.length){ return alert("Aucun compte créé"); }
      const rows = ["username,temp_password"];
      for(const c of lastCreated){
        rows.push(String(c.username) + "," + String(c.temp_password));
      }
      const blob = new Blob([rows.join("\n") + "\n"], {type:"text/csv;charset=utf-8"});
      const url = URL.createObjectURL(blob);
      const a = el("a",{});
      a.href = url;
      a.download = "credentials.csv";
      document.body.appendChild(a);
      a.click();
      a.remove();
      setTimeout(()=>URL.revokeObjectURL(url), 1000);
    }});

    importCard.appendChild(el("div",{class:"row"}, el("label",{text:"Mode"}), modeSel));
    importCard.appendChild(csvArea);
    importCard.appendChild(el("div",{class:"row"}, btnImportCsv, btnDlCreds));
    importCard.appendChild(importMsg);
    importCard.appendChild(createdBox);
    app.appendChild(importCard);

    function showCohortMsg(msg, isErr){
      cohortMsg.className = isErr ? "alert danger" : "alert ok";
      cohortMsg.textContent = msg;
    }
    function showImportMsg(msg, isErr){
      importMsg.className = isErr ? "alert danger" : "alert ok";
      importMsg.textContent = msg;
    }

    async function loadCohorts(){
      try{
        const rows = await api.getJson("/admin/cohorts");
        cohortSel.innerHTML = "";
        if(!rows || !rows.length){
          cohortSel.appendChild(el("option",{value:"", text:"(aucune cohorte)"}));
          return;
        }
        for(const r of rows){
          cohortSel.appendChild(el("option",{value:r.cohort_id, text:`${r.name} (${r.count||0})`}));
        }
      }catch(e){
        showCohortMsg("Erreur chargement cohortes: " + e.message, true);
      }
    }

    async function loadMembers(){
      membersBox.innerHTML = "";
      const cid = cohortSel.value;
      if(!cid) return;
      try{
        const rows = await api.getJson("/admin/cohorts/" + encodeURIComponent(cid) + "/members");
        if(!rows || !rows.length){
          membersBox.appendChild(el("div",{class:"muted", text:"Aucun membre."}));
          return;
        }
        const t = el("table",{class:"tbl"});
        t.appendChild(el("tr",{}, el("th",{text:"user_id"}), el("th",{text:"username"}), el("th",{text:"disabled"}), el("th",{text:""})));
        for(const r of rows){
          const tr = el("tr",{});
          tr.appendChild(el("td",{text:String(r.user_id)}));
          tr.appendChild(el("td",{text:String(r.username)}));
          tr.appendChild(el("td",{text:r.disabled ? "1":"0"}));
          const btn = el("button",{class:"btn", text:r.disabled ? "Activer":"Désactiver", onclick: async()=>{
            try{
              await api.postJson("/admin/users/" + encodeURIComponent(r.user_id) + "/disable", {disabled: !r.disabled});
              await loadMembers();
            }catch(e){ showCohortMsg("Erreur update user: " + e.message, true); }
          }});
          tr.appendChild(el("td",{}, btn));
          t.appendChild(tr);
        }
        membersBox.appendChild(t);
      }catch(e){
        showCohortMsg("Erreur chargement membres: " + e.message, true);
      }
    }

    function renderCreated(){
      createdBox.innerHTML = "";
      if(!lastCreated.length){
        createdBox.appendChild(el("div",{class:"muted", text:"Aucun compte créé."}));
        return;
      }
      const t = el("table",{class:"tbl"});
      t.appendChild(el("tr",{}, el("th",{text:"username"}), el("th",{text:"temp_password"})));
      for(const c of lastCreated){
        const tr = el("tr",{});
        tr.appendChild(el("td",{text:String(c.username)}));
        tr.appendChild(el("td",{text:String(c.temp_password)}));
        t.appendChild(tr);
      }
      createdBox.appendChild(t);
    }

    await loadCohorts();
  }

  function sampleExamDraft(){
    return JSON.stringify({
      schema:"exam_draft_v1",
      title:"Examen Démo v1",
      duration_ms: 10*60*1000,
      question_order_random: true,
      score_visible_to_student: false,
      questions:[
        {qtype:"SCQ", stem:"Rust: quel mot-clé déclare une variable immuable ?", choices:[{text:"let"},{text:"mut"},{text:"const"}], answer:{scq_index:0}, tags:["rust"], weight_milli:10000},
        {qtype:"TF", stem:"TLS protège contre l'écoute passive sur le réseau.", choices:[{text:"Vrai"},{text:"Faux"}], answer:{tf_value:true}, tags:["secu"], weight_milli:10000},
        {qtype:"MCQ", stem:"Sélectionnez des propriétés de l'AES-GCM", choices:[{text:"Chiffrement authentifié"},{text:"Mode bloc CBC"},{text:"Nonce requis"},{text:"Basé sur RSA"}], answer:{mcq_indices:[0,2]}, tags:["crypto"], weight_milli:12000}
      ]
    }, null, 2);
  }

  async function adminGate(exam_version_id, action){
    if(!exam_version_id) return alert("exam_version_id requis");
    try{
      const resp = await api.postJson("/admin/exam/" + encodeURIComponent(exam_version_id) + "/" + action, {});
      alert("OK: " + resp.state);
    }catch(e){ alert("Erreur: " + e.message); }
  }
  async function adminIncident(exam_version_id, enable){
    if(!exam_version_id) return alert("exam_version_id requis");
    try{
      const resp = await api.postJson("/admin/exam/" + encodeURIComponent(exam_version_id) + "/incident", {enable});
      alert("OK");
    }catch(e){ alert("Erreur: " + e.message); }
  }

  // ---- Grader view (minimal) ----
  async function renderGrader(){
    const app = $("#app");
    app.innerHTML = "";
    if(!state.me || state.me.role !== "grader"){
      app.appendChild(el("div",{class:"card"},
        el("h3",{text:"Correcteur"}),
        el("div",{class:"alert warn", text:"Connectez-vous en tant que correcteur."})
      ));
      app.appendChild(renderLoginCard());
      return;
    }
    const card = el("div",{class:"card"}, el("h3",{text:"Correcteur"}));
    const evId = el("input",{placeholder:"exam_version_id"});
    if(state.access && state.access.audience === "student"){
      card.appendChild(el("div",{class:"alert warn", text:"Cet accès est destiné à un étudiant. Vous êtes connecté en tant que correcteur."}));
    }

    if(state.access && state.access.audience==="grader"){
      evId.value = state.access.exam_version_id;
      card.appendChild(el("div",{class:"muted", text:"Accès dédié actif: " + (state.access.exam_title||state.access.exam_version_id)}));
      if(state.access.message) card.appendChild(el("div",{class:"alert warn", text: state.access.message}));
    }
    const btnResults = el("button",{class:"btn", text:"Résultats", onclick: async()=>{
      try{
        const ev = evId.value;
        if(!ev){ alert("exam_version_id requis."); return; }
        const extra = accessHeadersFor("grader", ev);
        const rows = await api.getJson("/grader/exam/" + encodeURIComponent(ev) + "/results", extra);

        // Affichage minimal + boutons Evidence ZIP (endpoint sensible).
        const box = el("div",{});
        box.appendChild(el("pre",{text: JSON.stringify(rows,null,2)}));

        if(Array.isArray(rows) && rows.length){
          const t = el("table",{class:"table"});
          t.appendChild(el("tr",{}, el("th",{text:"attempt_id"}), el("th",{text:"evidence.zip"})));
          for(const r of rows){
            const attemptId = r.attempt_id;
            const btnEv = el("button",{class:"btn", text:"Télécharger", onclick: async()=>{
              try{
                const extra2 = accessHeadersFor("grader", ev);
                const bytes = await api.getBytes("/grader/attempt/" + encodeURIComponent(attemptId) + "/evidence.zip", extra2);
                const blob = new Blob([bytes], {type:"application/zip"});
                const url = URL.createObjectURL(blob);
                const a = document.createElement("a");
                a.href = url;
                a.download = "evidence_" + attemptId + ".zip";
                document.body.appendChild(a);
                a.click();
                a.remove();
                setTimeout(()=>URL.revokeObjectURL(url), 2000);
              }catch(e){ alert("Erreur evidence: " + e.message); }
            }});
            t.appendChild(el("tr",{}, el("td",{text: attemptId}), el("td",{}, btnEv)));
          }
          box.appendChild(el("div",{class:"spacer"}));
          box.appendChild(t);
        }

        card.appendChild(box);
      }catch(e){ alert("Erreur: " + e.message); }
    }});
// Filtres analytics
    const cohortId = el("input",{placeholder:"cohort_id (optionnel)", style:"width:260px"});
    const runSel = el("select",{});
    runSel.appendChild(el("option",{value:"", text:"(toutes sessions)"}));
    const btnLoadSessions = el("button",{class:"btn", text:"Charger sessions", onclick: async()=>{
      const ev = evId.value.trim();
      if(!ev){ alert("Renseignez exam_version_id"); return; }
      try{
        const extra = accessHeadersFor("grader", ev);
        const runs = await api.getJson("/grader/exam/" + encodeURIComponent(ev) + "/sessions", extra);
        runSel.innerHTML = "";
        runSel.appendChild(el("option",{value:"", text:"(toutes sessions)"}));
        for(const r of (runs||[])){
          const label = new Date(r.started_at_ms).toLocaleString() + (r.closed_at_ms ? " (close)" : " (open)") + " — sealed=" + r.count_sealed;
          runSel.appendChild(el("option",{value:r.run_id, text: label}));
        }
      }catch(e){ alert("Erreur sessions: " + e.message); }
    }});

    const analyticsOut = el("div",{class:"analytics"});
    function fmtMs(ms){
      if(ms===null || ms===undefined) return "—";
      const n = Number(ms);
      if(!Number.isFinite(n)) return "—";
      if(n < 1000) return n + " ms";
      return (n/1000).toFixed(2) + " s";
    }
    function renderAnalyticsUI(an){
      analyticsOut.innerHTML = "";
      if(!an || !Array.isArray(an.questions)){
        analyticsOut.appendChild(el("div",{class:"alert warn", text:"Réponse analytics inattendue."}));
        return;
      }

      const sealedN = (an.sealed_count ?? an.timing_total?.count ?? 0);

      const summary = el("div",{class:"card"});
      summary.appendChild(el("h4",{text:"Résumé"}));
      summary.appendChild(el("div",{class:"muted", text:"sealed=" + sealedN}));
      summary.appendChild(el("div",{text:"Temps total (p50/p95/p99): " + fmtMs(an.timing_total?.p50_ms) + " / " + fmtMs(an.timing_total?.p95_ms) + " / " + fmtMs(an.timing_total?.p99_ms)}));
      analyticsOut.appendChild(summary);

      // Top 5 rapides (p50) & lentes (p95)
      const qs = (an.questions||[]).map(q=>({ idx: q.question_index, p50: q.timing?.p50_ms, p95: q.timing?.p95_ms }));
      const fastest = qs.filter(x=>x.p50!==null && x.p50!==undefined).sort((a,b)=>a.p50-b.p50).slice(0,5);
      const slowest = qs.filter(x=>x.p95!==null && x.p95!==undefined).sort((a,b)=>b.p95-a.p95).slice(0,5);

      const nav = el("div",{class:"card"});
      nav.appendChild(el("h4",{text:"Questions trop rapides / trop lentes"}));
      const row = el("div",{class:"row"});

      const fastCol = el("div",{style:"flex:1"});
      fastCol.appendChild(el("div",{class:"muted", text:"Top 5 rapides (p50)"}));
      const ulFast = el("ul",{});
      for(const x of fastest){
        const a = el("a",{href:"#", text:"#"+(x.idx+1)+" — "+fmtMs(x.p50), onclick:(ev)=>{ev.preventDefault(); const r=$("#qrow-"+x.idx); if(r) r.scrollIntoView({behavior:"smooth", block:"start"}); }});
        ulFast.appendChild(el("li",{}, a));
      }
      fastCol.appendChild(ulFast);

      const slowCol = el("div",{style:"flex:1"});
      slowCol.appendChild(el("div",{class:"muted", text:"Top 5 lentes (p95)"}));
      const ulSlow = el("ul",{});
      for(const x of slowest){
        const a = el("a",{href:"#", text:"#"+(x.idx+1)+" — "+fmtMs(x.p95), onclick:(ev)=>{ev.preventDefault(); const r=$("#qrow-"+x.idx); if(r) r.scrollIntoView({behavior:"smooth", block:"start"}); }});
        ulSlow.appendChild(el("li",{}, a));
      }
      slowCol.appendChild(ulSlow);

      row.appendChild(fastCol);
      row.appendChild(slowCol);
      nav.appendChild(row);
      analyticsOut.appendChild(nav);

      const table = el("table",{class:"tbl"});
      const head = el("tr",{});
      head.appendChild(el("th",{text:"#"}));
      head.appendChild(el("th",{text:"Temps (p50/p95/p99)"}));
      head.appendChild(el("th",{text:"Erreurs (wrong/total)"}));
      head.appendChild(el("th",{text:"Distracteur principal"}));
      head.appendChild(el("th",{text:"Heatmap choix"}));
      table.appendChild(head);

      for(const q of an.questions){
        const qidx = q.question_index;
        const tr = el("tr",{id:"qrow-"+qidx});

        tr.appendChild(el("td",{text:String(qidx+1)}));
        tr.appendChild(el("td",{text: fmtMs(q.timing?.p50_ms) + " / " + fmtMs(q.timing?.p95_ms) + " / " + fmtMs(q.timing?.p99_ms)}));

        const wrongTxt = (q.wrong_count ?? 0) + "/" + (q.total_count ?? 0) + " (" + ((q.wrong_rate_x10 ?? 0)/10).toFixed(1) + "%)";
        tr.appendChild(el("td",{text: wrongTxt}));

        let distLabel = "—";
        if(q.most_common_wrong_choice_id){
          const ch = (q.choices||[]).find(c=>c.id===q.most_common_wrong_choice_id);
          distLabel = (ch ? ch.label : q.most_common_wrong_choice_id);
        }
        tr.appendChild(el("td",{text: distLabel}));

        const heat = el("div",{class:"heatrow"});
        const choices = q.choices || [];
        const maxSel = Math.max(1, ...choices.map(c=>c.selected||0));
        let correctIds = [];
        if(q.qtype==="SCQ") correctIds = [q.correct?.scq_choice_id].filter(Boolean);
        else if(q.qtype==="TF") correctIds = [q.correct?.tf_choice_id].filter(Boolean);
        else if(q.qtype==="MCQ") correctIds = Array.isArray(q.correct?.mcq_choice_ids) ? q.correct.mcq_choice_ids : [];

        for(const c of choices){
          const cell = el("div",{class:"heatcell", title:(c.label||c.id) + " — " + (c.selected||0)});
          cell.style.opacity = String(0.25 + 0.75*((c.selected||0)/maxSel));
          cell.textContent = String(c.selected||0);
          if(correctIds.includes(c.id)) cell.classList.add("correct");
          heat.appendChild(cell);
        }
        tr.appendChild(el("td",{}, heat));

        table.appendChild(tr);
      }

      const byQ = el("div",{class:"card"});
      byQ.appendChild(el("h4",{text:"Par question"}));
      byQ.appendChild(table);
      analyticsOut.appendChild(byQ);
    }


    const btnAnalytics = el("button",{class:"btn", text:"Analytics", onclick: async()=>{
      const ev = evId.value.trim();
      if(!ev){ alert("Renseignez exam_version_id"); return; }
      try{
        const extra = accessHeadersFor("grader", ev);
        const params = [];
        const cid = cohortId.value.trim();
        if(cid) params.push("cohort_id=" + encodeURIComponent(cid));
        const rid = runSel.value;
        if(rid) params.push("run_id=" + encodeURIComponent(rid));
        let url = "/grader/exam/" + encodeURIComponent(ev) + "/analytics";
        if(params.length) url += "?" + params.join("&");
        const an = await api.getJson(url, extra);
        renderAnalyticsUI(an);
      }catch(e){ alert("Erreur analytics: " + e.message); }
    }});
    const btnRegrade = el("button",{class:"btn", text:"Regrade", onclick: async()=>{
      try{
        const extra = accessHeadersFor("grader", evId.value);
        const rr = await api.postJson("/grader/exam/" + encodeURIComponent(evId.value) + "/regrade", {}, extra);
        alert("Regrade OK revision=" + rr.revision_id);
      }catch(e){ alert("Erreur: " + e.message); }
    }});
    card.appendChild(el("div",{class:"muted", text:"UI minimal. Utilisez aussi curl (README) pour workflows complets."}));
    card.appendChild(el("label",{text:"exam_version_id"}));
    card.appendChild(evId);
    card.appendChild(el("div",{class:"row"}, btnResults, btnLoadSessions, cohortId, runSel, btnAnalytics, btnRegrade));
    card.appendChild(analyticsOut);
    app.appendChild(card);

    // ---- New Admin UI Tabs ----
    const adminTabsCard = el("div",{class:"card"});
    adminTabsCard.appendChild(el("h3",{text:"Administration avancée"}));
    
    // Tab buttons
    const tabsContainer = el("div",{class:"admin-tabs"});
    const tabs = [
      { id: 'import', label: '📥 Import/Export', icon: '📥' },
      { id: 'cohorts', label: '👥 Cohortes', icon: '👥' },
      { id: 'runs', label: '📅 Sessions', icon: '📅' }
    ];
    
    let activeTab = 'import';
    
    function switchTab(tabId) {
      activeTab = tabId;
      // Update tab buttons
      tabs.forEach(t => {
        const btn = document.getElementById('admin-tab-' + t.id);
        if (btn) {
          btn.classList.toggle('active', t.id === tabId);
        }
      });
      // Update panels
      tabs.forEach(t => {
        const panel = document.getElementById('admin-panel-' + t.id);
        if (panel) {
          panel.classList.toggle('hidden', t.id !== tabId);
        }
      });
    }
    
    tabs.forEach(t => {
      const tabBtn = el("button",{
        id: 'admin-tab-' + t.id,
        class: 'admin-tab' + (t.id === activeTab ? ' active' : ''),
        text: t.label,
        onclick: () => switchTab(t.id)
      });
      tabsContainer.appendChild(tabBtn);
    });
    
    adminTabsCard.appendChild(tabsContainer);
    
    // Import/Export Panel
    const importPanel = el("div",{id:"admin-panel-import", class:"admin-panel"});
    importPanel.innerHTML = '<div id="import-container"></div>';
    adminTabsCard.appendChild(importPanel);
    
    // Cohorts Panel
    const cohortsPanel = el("div",{id:"admin-panel-cohorts", class:"admin-panel hidden"});
    cohortsPanel.innerHTML = '<div id="cohorts-list"></div>';
    adminTabsCard.appendChild(cohortsPanel);
    
    // Runs Panel
    const runsPanel = el("div",{id:"admin-panel-runs", class:"admin-panel hidden"});
    runsPanel.innerHTML = '<div id="runs-list"></div>';
    adminTabsCard.appendChild(runsPanel);
    
    app.appendChild(adminTabsCard);
    
    // Initialize the new admin UI modules
    setTimeout(() => {
      if (typeof QcmImport !== 'undefined' && QcmImport.init) {
        QcmImport.init();
      }
      if (typeof CohortsManager !== 'undefined' && CohortsManager.init) {
        CohortsManager.init();
      }
      if (typeof RunsManager !== 'undefined' && RunsManager.init) {
        RunsManager.init();
      }
    }, 100);
  }


  async function renderMfaSetup(){
    const app = $("#app");
    app.innerHTML = "";
    const card = el("div",{class:"card"});
    card.appendChild(el("h3",{text:"MFA — enrôlement obligatoire"}));
    card.appendChild(el("div",{class:"muted", text:"Scannez le QR Code avec votre application d’authentification, puis saisissez le code à 6 chiffres (TOTP)."}));

    let data;
    try{
      data = await api.getJson("/mfa/setup");
      state.mfaSetup = data;
    }catch(e){
      card.appendChild(el("div",{class:"alert danger", text:"Impossible de charger la configuration MFA: " + e.message}));
      card.appendChild(el("button",{class:"navbtn", onClick:()=>setView("home"), text:"Retour"}));
      app.appendChild(card);
      return;
    }

    const qrBox = el("div",{class:"card", style:"padding:12px; display:flex; justify-content:center; align-items:center;"});
    // qr_svg is generated server-side
    qrBox.innerHTML = data.qr_svg;
    card.appendChild(qrBox);

    card.appendChild(el("div",{class:"muted", text:"Secret (à conserver si votre app ne supporte pas le scan)"}));
    const secretRow = el("div",{class:"row"});
    const secret = el("code",{text:data.secret});
    const copyBtn = el("button",{class:"navbtn", text:"Copier", onClick: async () => {
      try{ await navigator.clipboard.writeText(data.secret); }catch(_){}
    }});
    secretRow.appendChild(secret);
    secretRow.appendChild(copyBtn);
    card.appendChild(secretRow);

    card.appendChild(el("label",{text:"Code TOTP (6 chiffres)"}));
    const otp = el("input",{type:"text", inputmode:"numeric", autocomplete:"one-time-code", placeholder:"123456"});
    card.appendChild(otp);

    const out = el("div",{});
    card.appendChild(out);

    const btn = el("button",{class:"navbtn", text:"Activer la MFA", onClick: async () => {
      out.textContent = "";
      try{
        const resp = await api.postJson("/mfa/confirm", {otp: otp.value});
        if(resp && resp.session_token){
          api.setToken(resp.session_token);
        }
        state.pendingMfa = null;
        // Backup codes shown once
        if(resp && resp.mfa_backup_codes && resp.mfa_backup_codes.length){
          out.appendChild(el("div",{class:"alert ok", text:"MFA activée. Sauvegardez ces codes de secours (usage unique) :"}));
          const list = el("pre",{});
          list.textContent = resp.mfa_backup_codes.join("\n");
          out.appendChild(list);
          const cont = el("button",{class:"navbtn", text:"J’ai sauvegardé — continuer", onClick: async () => {
            await loadMe();
            if(state.me && state.me.role === "admin") setView("admin");
            else if(state.me && state.me.role === "grader") setView("grader");
            else setView("home");
          }});
          out.appendChild(cont);
        } else {
          await loadMe();
          if(state.me && state.me.role === "admin") setView("admin");
          else if(state.me && state.me.role === "grader") setView("grader");
          else setView("home");
        }
      }catch(e){
        out.appendChild(el("div",{class:"alert danger", text:"Erreur: " + e.message}));
      }
    }});
    card.appendChild(btn);

    app.appendChild(card);
  }

  async function renderMfaVerify(){
    const app = $("#app");
    app.innerHTML = "";
    const card = el("div",{class:"card"});
    card.appendChild(el("h3",{text:"MFA — vérification"}));
    card.appendChild(el("div",{class:"muted", text:"Saisissez un code TOTP (6 chiffres) ou un code de secours."}));

    const modeRow = el("div",{class:"row"});
    const modeSel = el("select",{});
    modeSel.appendChild(el("option",{value:"otp", text:"Code TOTP"}));
    modeSel.appendChild(el("option",{value:"backup", text:"Code secours"}));
    modeRow.appendChild(modeSel);
    card.appendChild(modeRow);

    const otp = el("input",{type:"text", inputmode:"numeric", autocomplete:"one-time-code", placeholder:"123456"});
    const backup = el("input",{type:"text", placeholder:"ABCD-EFGH"});
    backup.classList.add("hidden");
    card.appendChild(otp);
    card.appendChild(backup);

    modeSel.addEventListener("change", () => {
      const m = modeSel.value;
      if(m === "otp"){
        otp.classList.remove("hidden");
        backup.classList.add("hidden");
      } else {
        backup.classList.remove("hidden");
        otp.classList.add("hidden");
      }
    });

    const out = el("div",{});
    card.appendChild(out);

    const btn = el("button",{class:"navbtn", text:"Vérifier", onClick: async () => {
      out.textContent = "";
      try{
        const payload = modeSel.value === "otp"
          ? {otp: otp.value, backup_code: null}
          : {otp: null, backup_code: backup.value};
        const resp = await api.postJson("/mfa/verify", payload);
        if(resp && resp.session_token){
          api.setToken(resp.session_token);
        }
        state.pendingMfa = null;
        await loadMe();
        out.appendChild(el("div",{class:"alert ok", text:"Vérifié."}));
        if(state.me && state.me.role === "admin") setView("admin");
        else if(state.me && state.me.role === "grader") setView("grader");
        else setView("home");
      }catch(e){
        out.appendChild(el("div",{class:"alert danger", text:"Erreur: " + e.message}));
      }
    }});
    card.appendChild(btn);

    app.appendChild(card);
  }

  // ---- Main render ----
  async function render(){
    setMeBadge();
    if(state.view === "home") renderHome();
    else if(state.view === "exam") await renderExam();
    else if(state.view === "training") await renderTraining();
    else if(state.view === "admin") await renderAdmin();
    else if(state.view === "grader") await renderGrader();
    else if(state.view === "mfa_setup") await renderMfaSetup();
    else if(state.view === "mfa_verify") await renderMfaVerify();
  }

  // ---- First-time setup ----
  async function checkFirstLaunch(){
    try {
      const resp = await api.getJson("/setup/status");
      if(resp && resp.needs_setup){
        renderFirstAdminSetup();
        return true;
      }
      return false;
    } catch(e) {
      console.error("Error checking setup status:", e);
      return false;
    }
  }

  function renderFirstAdminSetup(){
    const app = $("#app");
    app.innerHTML = "";
    
    const card = el("div", {class:"card"});
    card.appendChild(el("h2", {text:"Bienvenue ! 🎓"}));
    card.appendChild(el("p", {text:"Aucun utilisateur n'existe dans la base de données."}));
    card.appendChild(el("p", {text:"Créez votre compte administrateur pour commencer :"}));
    
    const form = el("div", {});
    const username = el("input", {id:"setupUsername", type:"text", placeholder:"Pseudo (ex: admin)"});
    const password = el("input", {id:"setupPassword", type:"password", placeholder:"Mot de passe (min. 8 caractères)"});
    const confirmPassword = el("input", {id:"setupConfirmPassword", type:"password", placeholder:"Confirmer le mot de passe"});
    
    const output = el("div", {});
    
    const btn = el("button", {class:"btn", text:"Créer le compte administrateur", onclick: async () => {
      output.innerHTML = "";
      
      // Validation username
      const usernameVal = (username.value || "").trim();
      if(!usernameVal || usernameVal.length < 3){
        output.appendChild(el("div", {class:"alert danger", text:"Le pseudo doit contenir au moins 3 caractères."}));
        return;
      }
      if(usernameVal.length > 32){
        output.appendChild(el("div", {class:"alert danger", text:"Le pseudo ne doit pas dépasser 32 caractères."}));
        return;
      }
      if(!/^[a-zA-Z0-9_-]+$/.test(usernameVal)){
        output.appendChild(el("div", {class:"alert danger", text:"Le pseudo ne peut contenir que des lettres, chiffres, tirets et underscores."}));
        return;
      }
      
      // Validation password
      if(password.value.length < 8){
        output.appendChild(el("div", {class:"alert danger", text:"Le mot de passe doit contenir au moins 8 caractères."}));
        return;
      }
      if(password.value !== confirmPassword.value){
        output.appendChild(el("div", {class:"alert danger", text:"Les mots de passe ne correspondent pas."}));
        return;
      }
      
      try {
        const resp = await api.postJson("/setup/admin", {
          username: usernameVal,
          password: password.value
        });
        
        if(resp && resp.session_token){
          api.setToken(resp.session_token);
        }
        
        await loadMe();
        output.appendChild(el("div", {class:"alert ok", text:"Compte administrateur créé avec succès !"}));
        
        await sleep(1000);
        setView("admin");
      } catch(e) {
        output.appendChild(el("div", {class:"alert danger", text:"Erreur: " + e.message}));
      }
    }});
    
    form.appendChild(el("label", {text:"Pseudo"})); form.appendChild(username);
    form.appendChild(el("label", {text:"Mot de passe"})); form.appendChild(password);
    form.appendChild(el("label", {text:"Confirmer le mot de passe"})); form.appendChild(confirmPassword);
    form.appendChild(el("div", {class:"spacer"}));
    form.appendChild(btn);
    
    card.appendChild(form);
    card.appendChild(output);
    
    app.appendChild(card);
  }

  // boot
  const gcap = ensureGlobalCapabilitiesOrBlock();
  if(!gcap.ok) return;
  state.capabilities = gcap.cap;

  api.loadToken();
  // Resolve access token/code from URL (join) before first render.
  (async()=>{
    const p = parseJoinFromUrl();
    if(p.token){ await resolveAccess({token: p.token}); clearJoinFromUrl(); }
    else if(p.code){ await resolveAccess({code: normalizeAccessCode(p.code)}); clearJoinFromUrl(); }
    await loadMe().catch(()=>{});
    
    // Check if first-time setup is needed
    const needsSetup = await checkFirstLaunch().catch(() => false);
    if(!needsSetup) {
      render();
    }
  })();
})();

function newRequestId(){
  // UUID v4 via crypto.getRandomValues (no deps)
  const b = new Uint8Array(16);
  crypto.getRandomValues(b);
  b[6] = (b[6] & 0x0f) | 0x40; // version 4
  b[8] = (b[8] & 0x3f) | 0x80; // variant
  const hex = [...b].map(x => x.toString(16).padStart(2,"0")).join("");
  return (
    hex.slice(0,8) + "-" +
    hex.slice(8,12) + "-" +
    hex.slice(12,16) + "-" +
    hex.slice(16,20) + "-" +
    hex.slice(20)
  );
}


