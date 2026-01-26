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
    async getJson(path){
      try{
        const res = await fetch(path, {headers: api.headers()});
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
    async getBytes(path){
      try{
        const res = await fetch(path, {headers: api.headers()});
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
    exams: [],
    trainingDecks: [],
    // exam runtime
    exam: null,
  };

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
  //   heartbeatTimer: interval id,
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

const saved = loadExamSession();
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
}
        const saved = loadExamSession();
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

  async 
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
    if(ex && ex.heartbeatTimer) clearInterval(ex.heartbeatTimer);
    try{ if(ex && ex._tab && ex._tab.ch){ ex._tab.ch.close(); } }catch(_){/* ignore */}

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


  function renderHome(){
    const app = $("#app");
    app.innerHTML = "";
    app.appendChild(el("div", {class:"card"},
      el("div", {class:"big", text:"Bienvenue"}),
      el("p", {class:"muted", text:"Cette plateforme propose un mode EXAMEN (anti-fuite des réponses) et un mode TRAINING (feedback immédiat, import/export JSON v1)."}),
      el("p", {class:"muted", text:"Astuce: utilisez HTTP en local (par défaut). TLS optionnel via gen_cert.ps1."})
    ));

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
      await loadMe();
      card.appendChild(el("div",{class:"alert ok", text:"Connecté."}));
      
      // Automatic redirection based on role
      const role = resp.role;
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
      await loadMe();
      card.appendChild(el("div",{class:"alert ok", text:"Connecté."}));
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
      const resp = await api.postJson("/exam/" + encodeURIComponent(exam_version_id) + "/preopen", {});
      const bytes = await api.getBytes(resp.pack_url);
      await cachePack(resp.attempt_id, resp.pack_url, bytes);
      container.appendChild(el("div",{class:"alert ok", text:"Pack téléchargé. Tentative: " + resp.attempt_id}));
      container.appendChild(el("button",{class:"btn", text:"Démarrer (READY)", onclick: async () => { await startExamReady(exam_version_id, resp.attempt_id, resp, container); }}));
    }catch(e){
      container.appendChild(el("div",{class:"alert danger", text:"Préopen échoué: " + e.message}));
    }
  }

  async function startExamReady(exam_version_id, attempt_id, preopenResp, container){
    try{
      // load pack from cache
      const bytes = await loadCachedPack(attempt_id, preopenResp.pack_url);
      if(!bytes) throw new Error("Pack introuvable en cache.");
      const parsed = parseExpk(bytes.buffer);

      // READY only when UI is ready: official T0 is server response
      const ready = await api.postJson("/exam/" + encodeURIComponent(exam_version_id) + "/ready", {attempt_id, client_now_ms: nowMs()});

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

      installExamMonitors();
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
        violations: status.violations || 0
      };

      installExamMonitors();
      startHeartbeat();

      // unlock window courante (sans élargir le clair au-delà de la fenêtre N)
      const currentWindow = Math.floor((Math.max(0, status.max_progress)) / ready.window_size);
      await ensureIdxUnlocked(Math.max(0, currentWindow));
      renderExamRuntime();
    }catch(e){
      alert("Reprise impossible: " + e.message);
    }
  }

  
  function installExamMonitors(){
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

    // Multi-onglet (UX) + violation côté serveur
    try{
      const ex = state.exam;
      if(ex){
        const ch = new BroadcastChannel("qcm_exam");
        const tabId = b64EncodeBytes(crypto.getRandomValues(new Uint8Array(12)));
        const ts = Date.now();
        ex._tab = {id: tabId, ts, ch, sent:false};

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
    if(ex.heartbeatTimer) clearInterval(ex.heartbeatTimer);

    // CDC liveness thresholds (figés)
    const HB_INTERVAL_MS = 1000;
    const HB_TIMEOUT_MS = 10000;
    const SERVER_OFFLINE_LOCK_MS = 10000;
    const FLAP_WINDOW_MS = 300000;
    const FLAP_BUDGET_MS = 30000;

    if(!ex.hb){
      const now = Date.now();
      ex.hb = { lastOkMs: now, offline: false, offlineStartMs: 0, segments: [], inFlight: false };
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
      if(!ex2) return;
      const now = Date.now();

      // pre-check thresholds even before a new request
      trimSegments(now);
      if(ex2.hb.offline){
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

      if(ex2.hb.inFlight) return;
      ex2.hb.inFlight = true;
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

        ex2.lastServerAckSeq = resp.last_server_ack_seq;
        resyncServerClock(ex2, resp.server_now_ms);
if(resp.server_lockdown){
  await purgeExamClientState("server_lockdown", {keepSession: true});
  lockUI(resp.reason || "server_lockdown");
  return;
}
saveExamSession(ex2);
saveExamSession(ex2);
        updateTimerUi();
      }catch(e){
        await enterOfflineLockdown("heartbeat_fail:" + (e && e.message ? e.message : String(e)));
      }}finally{
        ex2.hb.inFlight = false;
      }
    }

    // run immediately + schedule
    tick();
    ex.heartbeatTimer = setInterval(() => { tick(); }, HB_INTERVAL_MS);
  }

  function lockUI(reason){
  return enterOfflineLockdown("server_lockdown:" + (reason || "unknown"));
}

async 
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



  async function ensureIdxUnlocked(wantIdx){
    const ex = state.exam;
    if(!ex) return;

    // If already decrypted and present in the strict plaintext window, render can proceed.
    if(ex.plainWindow.has(wantIdx)) return;

    const resp = await api.postJson(
      "/exam/" + encodeURIComponent(ex.exam_version_id) + "/unlock_window",
      { attempt_id: ex.attempt_id, want_idx: wantIdx },
      {"x-writer-token": ex.writer_token}
    );

    // Response schema: {attempt_id,current_idx,max_progress_idx,window:{from,to,n},unlock:{grant_id,expires_at_ms,items:[{idx,key_material_b64}]}}
    const w = resp.window;
    const grant = resp.unlock;

    // Store keys only in RAM, only for indices in [from..to]
    const from = w.from;
    const to = w.to;

    // Insert/refresh keys for granted indices
    for(const it of grant.items){
      if(it.idx < from || it.idx > to) continue;
      ex.windowKeysByIdx.set(it.idx, b64DecodeBytes(it.key_material_b64));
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

    // Enforce invariant: never keep more than N plaintext items.
    if(ex.plainWindow.size > w.n){
      // Defensive: drop oldest outside [from..to] (should already be purged).
      for(const k of Array.from(ex.plainWindow.keys())){
        if(ex.plainWindow.size <= w.n) break;
        ex.plainWindow.delete(k);
      }
    }

    ex.current_idx = resp.current_idx;
    ex.max_progress_idx = resp.max_progress_idx;
    ex.current_window = {from, to, n: w.n, grant_id: grant.grant_id, expires_at_ms: grant.expires_at_ms};
}catch(e){
  await enterOfflineLockdown("autosave_fail:" + e.message);
}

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
          el("div",{class:"muted", text:"Chrono officiel serveur (estimé côté client)."})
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
    const content = el("div",{class:"qbox"});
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
        ex.answers.set(current, { choice_id: c.id });
        markAnswered(current);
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
    const app = $("#app");
    app.innerHTML = "";

    const card = el("div",{class:"card"},
      el("h3",{text:"Training (decks)"}),
      el("div",{class:"muted", text:"Feedback immédiat. Les decks publics sont servis par le serveur. Les decks personnels sont stockés localement (IndexedDB) – v1 minimal."})
    );
    app.appendChild(card);

    // public decks
    const listCard = el("div",{class:"card"}, el("h4",{text:"Decks publics"}));
    const list = el("div",{});
    listCard.appendChild(list);
    app.appendChild(listCard);

    try{
      const decks = await api.getJson("/training/public_decks");
      state.trainingDecks = decks;
      if(!decks.length){
        list.appendChild(el("div",{class:"muted", text:"Aucun deck public."}));
      } else {
        for(const d of decks){
          const row = el("div",{class:"card"},
            el("div",{text:d.title}),
            el("div",{class:"muted", text:"ID: " + d.deck_id + " · Questions: " + d.question_count}),
            el("button",{class:"btn", text:"Ouvrir", onclick: async () => { await openTrainingDeck(d.deck_id); }})
          );
          list.appendChild(row);
        }
      }
    }catch(e){
      list.appendChild(el("div",{class:"alert danger", text:"Erreur: " + e.message}));
    }

    // import/export
    const ioCard = el("div",{class:"card"},
      el("h4",{text:"Deck perso (local-first)"}),
      el("div",{class:"muted", text:"v1: stockage IndexedDB (namespace par user_storage_ns si authentifié)."}),
      el("div",{class:"row"},
        el("div",{class:"col"},
          el("label",{text:"Importer JSON deck v1"}), 
          el("input",{type:"file", id:"deckFile", accept:"application/json"}),
          el("button",{class:"btn", text:"Importer", onclick: async () => { await importDeckFromFile($("#deckFile").files[0]); }})
        ),
        el("div",{class:"col"},
          el("label",{text:"Exporter un deck (ID)"}),
          el("input",{id:"exportDeckId", placeholder:"deck_id"}),
          el("button",{class:"btn", text:"Exporter", onclick: async () => { await exportDeck($("#exportDeckId").value); }})
        )
      )
    );
    app.appendChild(ioCard);
  }

  // IndexedDB minimal for personal training decks
  function idbOpen(dbName){
    return new Promise((resolve, reject) => {
      const req = indexedDB.open(dbName, 1);
      req.onupgradeneeded = () => {
        const db = req.result;
        if(!db.objectStoreNames.contains("decks")){
          db.createObjectStore("decks", {keyPath:"deck_id"});
        }
      };
      req.onsuccess = () => resolve(req.result);
      req.onerror = () => reject(req.error);
    });
  }
  function idbTx(db, store, mode){
    return db.transaction(store, mode).objectStore(store);
  }
  function trainingDbName(){
    const ns = state.me && state.me.user_storage_ns ? state.me.user_storage_ns : "local_only";
    return "qcm_training_" + ns;
  }

  async function importDeckFromFile(file){
    if(!file){ alert("Choisir un fichier."); return; }
    const text = await file.text();
    let deck;
    try{ deck = JSON.parse(text); }catch(e){ alert("JSON invalide"); return; }
    const errs = validateTrainingDeck(deck);
    if(errs.length){
      alert("Deck invalide:\n" + errs.join("\n"));
      return;
    }
    const db = await idbOpen(trainingDbName());
    await new Promise((resolve,reject) => {
      const store = idbTx(db, "decks", "readwrite");
      const req = store.put(deck);
      req.onsuccess = () => resolve();
      req.onerror = () => reject(req.error);
    });
    alert("Deck importé: " + deck.deck_id);
  }

  async function exportDeck(deck_id){
    if(!deck_id){ alert("Deck id requis"); return; }
    const db = await idbOpen(trainingDbName());
    const deck = await new Promise((resolve,reject) => {
      const store = idbTx(db, "decks", "readonly");
      const req = store.get(deck_id);
      req.onsuccess = () => resolve(req.result || null);
      req.onerror = () => reject(req.error);
    });
    if(!deck){ alert("Deck introuvable (local)."); return; }
    // export one deck only (v1)
    const blob = new Blob([JSON.stringify(deck, null, 2)], {type:"application/json"});
    const url = URL.createObjectURL(blob);
    const a = el("a", {href:url, download: deck_id + ".json"});
    document.body.appendChild(a);
    a.click();
    a.remove();
    URL.revokeObjectURL(url);
  }

  function validateTrainingDeck(deck){
    const errs = [];
    if(!deck || deck.version !== "1.0") errs.push("version doit être '1.0'");
    if(!deck.deck_id || typeof deck.deck_id !== "string") errs.push("deck_id requis");
    if(!deck.title || typeof deck.title !== "string") errs.push("title requis");
    if(!Array.isArray(deck.questions) || !deck.questions.length) errs.push("questions requis");
    if(deck.questions && deck.questions.length > 2000) errs.push("trop de questions");
    for(const q of (deck.questions||[])){
      if(!q.id) errs.push("question.id requis");
      if(!["SCQ","MCQ","TF"].includes(q.type)) errs.push("question.type invalide");
      if(!q.prompt || q.prompt.length > 4000) errs.push("prompt invalide");
      if(!Array.isArray(q.choices) || q.choices.length<2 || q.choices.length>8) errs.push("choices invalides");
      if(q.explanation && q.explanation.length > 4000) errs.push("explanation trop long");
      if(q.weight_milli && (q.weight_milli<1000 || q.weight_milli>100000)) errs.push("weight_milli hors range");
      // images v1: same-origin only by default is enforced in UI on load (not here)
    }
    return errs;
  }

  async function openTrainingDeck(deck_id){
    const app = $("#app");
    app.innerHTML = "";
    let deck;
    // Try server public deck first
    try{
      deck = await api.getJson("/training/deck/" + encodeURIComponent(deck_id));
    }catch(_){
      // try local
      const db = await idbOpen(trainingDbName());
      deck = await new Promise((resolve,reject) => {
        const store = idbTx(db, "decks", "readonly");
        const req = store.get(deck_id);
        req.onsuccess = () => resolve(req.result || null);
        req.onerror = () => reject(req.error);
      });
    }
    if(!deck){
      app.appendChild(el("div",{class:"card"}, el("div",{class:"alert danger", text:"Deck introuvable."}), el("button",{class:"btn", text:"Retour", onclick:()=>setView("training")})));
      return;
    }

    const errs = validateTrainingDeck(deck);
    if(errs.length){
      app.appendChild(el("div",{class:"card"}, el("div",{class:"alert danger", text:"Deck invalide: " + errs.join(", ")})));
      return;
    }

    const cards = deck.questions.slice();
    let idx = 0;
    const wrong = new Set();

    function renderOne(){
      const q = cards[idx];
      app.innerHTML = "";
      app.appendChild(el("div",{class:"card"},
        el("h3",{text: deck.title}),
        el("div",{class:"muted", text:"Question " + (idx+1) + "/" + cards.length + " · deck_id: " + deck.deck_id}),
        el("button",{class:"btn", text:"Retour", onclick:()=>setView("training")})
      ));

      const box = el("div",{class:"card"});
      box.appendChild(el("h4",{text:q.prompt}));
      const feedback = el("div",{});
      box.appendChild(feedback);

      let selection = new Set();
      if(q.type === "MCQ"){
        for(const ch of q.choices){
          const id = ch.id;
          box.appendChild(el("div",{class:"choice"},
            el("input",{type:"checkbox", onchange: (ev)=>{ if(ev.target.checked) selection.add(id); else selection.delete(id);} }),
            el("div",{text:ch.text})
          ));
        }
        box.appendChild(el("button",{class:"btn", text:"Valider", onclick:()=>grade()}));
      } else {
        let selId = "";
        for(const ch of q.choices){
          const id = ch.id;
          box.appendChild(el("div",{class:"choice"},
            el("input",{type:"radio", name:"tq_"+idx, onchange:()=>{ selId=id; }}),
            el("div",{text:ch.text})
          ));
        }
        box.appendChild(el("button",{class:"btn", text:"Valider", onclick:()=>{ if(selId) selection=new Set([selId]); grade(); }}));
      }

      const nextRow = el("div",{class:"row"},
        el("button",{class:"btn", text:"←", onclick:()=>{ if(idx>0){ idx--; renderOne(); } }}),
        el("button",{class:"btn", text:"→", onclick:()=>{ if(idx<cards.length-1){ idx++; renderOne(); } }})
      );
      box.appendChild(nextRow);

      function grade(){
        const correct = q.answer;
        let ok = false;
        if(q.type === "MCQ"){
          const corr = new Set(correct.choice_ids || []);
          ok = (selection.size === corr.size) && Array.from(selection).every(x => corr.has(x));
        } else {
          ok = Array.from(selection)[0] === correct.choice_id;
        }
        if(!ok) wrong.add(q.id);
        feedback.innerHTML = "";
        feedback.appendChild(el("div",{class:"alert " + (ok ? "ok":"danger"), text: ok ? "✅ Correct" : "❌ Incorrect"}));
        if(q.explanation) feedback.appendChild(el("div",{class:"muted", text:q.explanation}));
      }

      app.appendChild(box);

      app.appendChild(el("div",{class:"card"},
        el("div",{class:"muted", text:"Erreurs: " + wrong.size}),
        el("button",{class:"btn", text:"Refaire uniquement erreurs", onclick:()=>{ if(!wrong.size){ alert("Aucune erreur"); return; } const filtered = deck.questions.filter(x=>wrong.has(x.id)); cards.splice(0,cards.length,...filtered); idx=0; wrong.clear(); renderOne(); }})
      ));
    }
    renderOne();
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

    // Draft editor
    const draftCard = el("div",{class:"card"},
      el("h4",{text:"Créer/mettre à jour un draft (JSON)"}),
      el("div",{class:"muted", text:"v1: éditeur JSON brut. Publier => exam_version immutable."})
    );
    const examId = el("input",{placeholder:"exam_id (laisser vide pour nouveau)", id:"adminExamId"});
    const area = el("textarea",{id:"adminDraftArea"});
    area.value = sampleExamDraft();
    const saveBtn = el("button",{class:"btn", text:"Sauver draft", onclick: async()=>{
      try{
        const draft = JSON.parse(area.value);
        const resp = await api.postJson("/admin/qcm", {exam_id: examId.value || null, draft});
        examId.value = resp.exam_id;
        alert("Draft sauvé: " + resp.exam_id);
      }catch(e){
        alert("Erreur: " + e.message);
      }
    }});
    const pubBtn = el("button",{class:"btn", text:"Publier", onclick: async()=>{
      try{
        if(!examId.value) throw new Error("exam_id requis");
        const resp = await api.postJson("/admin/qcm/" + encodeURIComponent(examId.value) + "/publish", {});
        alert("Publié: " + resp.exam_version_id + " (state=" + resp.state + ")");
      }catch(e){ alert("Erreur: " + e.message); }
    }});
    draftCard.appendChild(el("label",{text:"exam_id"}));
    draftCard.appendChild(examId);
    draftCard.appendChild(el("label",{text:"Draft JSON"}));
    draftCard.appendChild(area);
    draftCard.appendChild(el("div",{class:"row"}, saveBtn, pubBtn));
    app.appendChild(draftCard);

    // Gate controls
    const gateCard = el("div",{class:"card"},
      el("h4",{text:"Contrôle gate (PREOPEN→ARMED→RUNNING→CLOSED)"}),
      el("div",{class:"muted", text:"Utilisez l'exam_version_id publié."})
    );
    const evId = el("input",{placeholder:"exam_version_id", id:"adminEvId"});
    gateCard.appendChild(evId);
    gateCard.appendChild(el("div",{class:"row"},
      el("button",{class:"btn", text:"Arm", onclick:()=>adminGate(evId.value,"arm")}),
      el("button",{class:"btn", text:"Start", onclick:()=>adminGate(evId.value,"start")}),
      el("button",{class:"btn", text:"Close", onclick:()=>adminGate(evId.value,"close")}),
      el("button",{class:"btn", text:"Incident ON", onclick:()=>adminIncident(evId.value,true)}),
      el("button",{class:"btn", text:"Incident OFF", onclick:()=>adminIncident(evId.value,false)})
    ));
    app.appendChild(gateCard);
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
    const btnResults = el("button",{class:"btn", text:"Résultats", onclick: async()=>{
      try{
        const rows = await api.getJson("/grader/exam/" + encodeURIComponent(evId.value) + "/results");
        card.appendChild(el("pre",{text: JSON.stringify(rows,null,2)}));
      }catch(e){ alert("Erreur: " + e.message); }
    }});
    const btnAnalytics = el("button",{class:"btn", text:"Analytics", onclick: async()=>{
      try{
        const an = await api.getJson("/grader/exam/" + encodeURIComponent(evId.value) + "/analytics");
        card.appendChild(el("pre",{text: JSON.stringify(an,null,2)}));
      }catch(e){ alert("Erreur: " + e.message); }
    }});
    const btnRegrade = el("button",{class:"btn", text:"Regrade", onclick: async()=>{
      try{
        const rr = await api.postJson("/grader/exam/" + encodeURIComponent(evId.value) + "/regrade", {});
        alert("Regrade OK revision=" + rr.revision_id);
      }catch(e){ alert("Erreur: " + e.message); }
    }});
    card.appendChild(el("div",{class:"muted", text:"UI minimal. Utilisez aussi curl (README) pour workflows complets."}));
    card.appendChild(el("label",{text:"exam_version_id"}));
    card.appendChild(evId);
    card.appendChild(el("div",{class:"row"}, btnResults, btnAnalytics, btnRegrade));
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
  api.loadToken();
  (async()=>{
    await loadMe().catch(() => {});
    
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


