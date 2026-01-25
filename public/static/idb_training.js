// Local-first training decks (IndexedDB) - v2
// v2 adds SRS stores for server-decks training (spaced repetition), local-first.
// No server sync. Used ONLY for personal training mode.
(function(){
  "use strict";

  const DB_PREFIX = "qcm_training_";
  const ANON_DB = "qcm_training_anonymous";
  const DB_VERSION = 2; // v2 adds SRS stores for server-decks (CDC Step18)

  function nowMs(){ return Date.now(); }

  function dbName(userStorageNs){
    if(userStorageNs && typeof userStorageNs === "string" && userStorageNs.length > 0){
      return DB_PREFIX + userStorageNs;
    }
    return ANON_DB;
  }

  function promReq(req){
    return new Promise((resolve, reject)=>{
      req.onsuccess = ()=> resolve(req.result);
      req.onerror = ()=> reject(req.error || new Error("IndexedDB error"));
    });
  }

  function promTx(tx){
    return new Promise((resolve, reject)=>{
      tx.oncomplete = ()=> resolve();
      tx.onabort = ()=> reject(tx.error || new Error("IndexedDB tx aborted"));
      tx.onerror = ()=> reject(tx.error || new Error("IndexedDB tx error"));
    });
  }

  function openDb(name){
    return new Promise((resolve, reject)=>{
      const req = indexedDB.open(name, DB_VERSION);
      req.onupgradeneeded = (ev)=>{
        const db = req.result;
        // v1 schema
        if(!db.objectStoreNames.contains("decks")){
          db.createObjectStore("decks", { keyPath: "deck_id" });
        }
        if(!db.objectStoreNames.contains("cards")){
          const st = db.createObjectStore("cards", { keyPath: "card_id" });
          st.createIndex("deck_id", "deck_id", { unique: false });
          st.createIndex("due_at_ms", "due_at_ms", { unique: false });
        }else{
          const st = req.transaction.objectStore("cards");
          if(!st.indexNames.contains("deck_id")) st.createIndex("deck_id","deck_id",{unique:false});
          if(!st.indexNames.contains("due_at_ms")) st.createIndex("due_at_ms","due_at_ms",{unique:false});
        }

        // v2+ schema additions (CDC Step18): SRS state for server-decks training.
        // NOTE: stored only in qcm_training_* DBs; never touched by EXAM purge.
        if(!db.objectStoreNames.contains("srs_cards")){
          const st = db.createObjectStore("srs_cards", { keyPath: "card_id" });
          st.createIndex("deck_id", "deck_id", { unique: false });
          st.createIndex("due_at_ms", "due_at_ms", { unique: false });
          st.createIndex("deck_due", ["deck_id", "due_at_ms"], { unique: false });
        }else{
          const st = req.transaction.objectStore("srs_cards");
          if(!st.indexNames.contains("deck_id")) st.createIndex("deck_id","deck_id",{unique:false});
          if(!st.indexNames.contains("due_at_ms")) st.createIndex("due_at_ms","due_at_ms",{unique:false});
          if(!st.indexNames.contains("deck_due")) st.createIndex("deck_due", ["deck_id","due_at_ms"], { unique:false });
        }

        if(!db.objectStoreNames.contains("training_meta")){
          db.createObjectStore("training_meta", { keyPath: "k" });
        }

        if(!db.objectStoreNames.contains("training_events")){
          const evst = db.createObjectStore("training_events", { keyPath: "event_id", autoIncrement: true });
          evst.createIndex("deck_id", "deck_id", { unique: false });
          evst.createIndex("at_ms", "at_ms", { unique: false });
        }else{
          const evst = req.transaction.objectStore("training_events");
          if(!evst.indexNames.contains("deck_id")) evst.createIndex("deck_id","deck_id",{unique:false});
          if(!evst.indexNames.contains("at_ms")) evst.createIndex("at_ms","at_ms",{unique:false});
        }

      };
      req.onsuccess = ()=> resolve(req.result);
      req.onerror = ()=> reject(req.error || new Error("IndexedDB open error"));
    });
  }

  function deleteDb(name){
    return new Promise((resolve, reject)=>{
      const req = indexedDB.deleteDatabase(name);
      req.onsuccess = ()=> resolve();
      req.onerror = ()=> reject(req.error || new Error("IndexedDB delete error"));
      req.onblocked = ()=> resolve(); // best-effort
    });
  }

  async function readAll(db, storeName){
    const tx = db.transaction(storeName, "readonly");
    const st = tx.objectStore(storeName);
    const res = await promReq(st.getAll());
    await promTx(tx);
    return res || [];
  }

  async function bulkPut(db, storeName, items){
    if(!items || items.length === 0) return;
    const tx = db.transaction(storeName, "readwrite");
    const st = tx.objectStore(storeName);
    for(const it of items){
      st.put(it);
    }
    await promTx(tx);
  }

  let _current = { name: null, db: null };

  async function ensureDb(userStorageNs){
    const target = dbName(userStorageNs);

    if(_current.db && _current.name === target){
      return _current.db;
    }
    if(_current.db){
      try{ _current.db.close(); }catch(_e){}
      _current = { name: null, db: null };
    }

    // migrate from anonymous db to user-specific db after login (best-effort)
    if(target !== ANON_DB){
      try{
        const anon = await openDb(ANON_DB).catch(()=>null);
        if(anon){
          const decks = await readAll(anon, "decks");
          const cards = await readAll(anon, "cards");
          try{ anon.close(); }catch(_e){}
          if((decks && decks.length) || (cards && cards.length)){
            const dst = await openDb(target);
            await bulkPut(dst, "decks", decks);
            await bulkPut(dst, "cards", cards);
            try{ dst.close(); }catch(_e){}
            await deleteDb(ANON_DB);
          }
        }
      }catch(_e){
        // ignore migration issues
      }
    }

    const db = await openDb(target);
    db.onversionchange = ()=>{ try{ db.close(); }catch(_e){} };
    _current = { name: target, db };
    return db;
  }

  // ---- Helpers / validation ----
  function clampInt(n, lo, hi){
    if(!Number.isFinite(n)) return lo;
    return Math.max(lo, Math.min(hi, n|0));
  }

  function normalizeTags(tags){
    if(!tags) return [];
    if(Array.isArray(tags)){
      return tags.map(s=>String(s).trim()).filter(s=>s.length>0).slice(0, 32);
    }
    if(typeof tags === "string"){
      return tags.split(",").map(s=>s.trim()).filter(Boolean).slice(0, 32);
    }
    return [];
  }

  function srInit(now){
    return {
      reps: 0,
      lapses: 0,
      ease: 2.5,
      interval_days: 0,
      due_at_ms: now,
      last_review_ms: null,
      last_grade: null,
    };
  }

  function srApply(card, grade, now){
    // SM-2 simplified
    card.last_review_ms = now;
    card.last_grade = grade;

    const g = clampInt(grade, 0, 5);
    if(g < 3){
      card.lapses = (card.lapses|0) + 1;
      card.reps = 0;
      card.interval_days = 1;
      // quick relearn: 10 minutes
      card.due_at_ms = now + 10*60*1000;
      return;
    }

    const reps = card.reps|0;
    if(reps === 0) card.interval_days = 1;
    else if(reps === 1) card.interval_days = 6;
    else{
      const base = (card.interval_days|0) || 6;
      const ease = Number.isFinite(card.ease) ? card.ease : 2.5;
      card.interval_days = Math.max(1, Math.round(base * ease));
    }

    const prevEase = Number.isFinite(card.ease) ? card.ease : 2.5;
    const delta = (0.1 - (5-g) * (0.08 + (5-g) * 0.02));
    card.ease = Math.max(1.3, prevEase + delta);

    card.reps = reps + 1;
    card.due_at_ms = now + card.interval_days * 86400000;
  }

  
  // ---- SRS (server-decks) state ----
  // CDC Step18: local-first SRS stored in IndexedDB only (qcm_training_*). No server sync.
  const SRS_EASE_MIN_X1000 = 1300; // 1.3
  const SRS_EASE_MAX_X1000 = 3500; // 3.5
  const SRS_EASE_DEFAULT_X1000 = 2500; // 2.5
  const SRS_DAY_MS = 86400000;

  function srsCardId(deck_id, question_id){
    return String(deck_id) + ":" + String(question_id);
  }

  function endOfTodayMs(now){
    try{
      const d = new Date(now);
      d.setHours(23,59,59,999);
      return d.getTime();
    }catch(_){
      return now + SRS_DAY_MS;
    }
  }

  function srsInitCard(deck_id, question_id, now){
    return {
      card_id: srsCardId(deck_id, question_id),
      deck_id: String(deck_id),
      question_id: String(question_id),
      created_at_ms: now,
      updated_at_ms: now,
      due_at_ms: now, // scheduled on first grade; until then caller usually doesn't persist.
      interval_days: 0,
      ease_x1000: SRS_EASE_DEFAULT_X1000,
      lapses: 0,
      streak: 0,
      last_grade: null,
      last_seen_ms: null,
      seen_count: 0,
      correct_count: 0,
      tags: [],
    };
  }

  function srsClampEase(x){
    return clampInt(x, SRS_EASE_MIN_X1000, SRS_EASE_MAX_X1000);
  }

  function srsNormalizeGrade(grade){
    if(grade === "again" || grade === "hard" || grade === "good" || grade === "easy") return grade;
    return "good";
  }

  function srsApplyGrade(card, grade, now){
    const g = srsNormalizeGrade(grade);

    // ease update (x1000, integer)
    let ease = (card.ease_x1000|0) || SRS_EASE_DEFAULT_X1000;
    if(g === "again") ease -= 200;
    else if(g === "hard") ease -= 150;
    else if(g === "easy") ease += 150;
    ease = srsClampEase(ease);

    const prevInterval = Number.isFinite(card.interval_days) ? Number(card.interval_days) : 0;
    let interval = prevInterval;

    if(g === "again"){
      interval = 0;
      card.lapses = (card.lapses|0) + 1;
      card.streak = 0;
      card.due_at_ms = now + 10*60*1000; // 10 min
    }else if(g === "hard"){
      if(prevInterval <= 0) interval = 0.5; // 12h
      else interval = Math.max(1, Math.round(prevInterval * 1.2));
      card.streak = (card.streak|0) + 1;
      card.due_at_ms = now + Math.round(interval * SRS_DAY_MS);
    }else if(g === "good"){
      if(prevInterval <= 0) interval = 1;
      else{
        const ef = ease / 1000;
        interval = Math.max(1, Math.round(prevInterval * ef));
      }
      card.streak = (card.streak|0) + 1;
      card.due_at_ms = now + Math.round(interval * SRS_DAY_MS);
    }else{ // easy
      if(prevInterval <= 0) interval = 2;
      else{
        const ef = (ease / 1000) * 1.3;
        interval = Math.max(1, Math.round(prevInterval * ef));
      }
      card.streak = (card.streak|0) + 1;
      card.due_at_ms = now + Math.round(interval * SRS_DAY_MS);
    }

    card.ease_x1000 = ease;
    card.interval_days = interval;
    card.last_grade = g;
    card.last_seen_ms = now;
    card.updated_at_ms = now;
  }

  async function metaGet(userStorageNs, k){
    const db = await ensureDb(userStorageNs);
    const tx = db.transaction("training_meta", "readonly");
    const st = tx.objectStore("training_meta");
    const row = await promReq(st.get(String(k)));
    await promTx(tx);
    return row ? row.v : null;
  }

  async function metaSet(userStorageNs, k, v){
    const db = await ensureDb(userStorageNs);
    const tx = db.transaction("training_meta", "readwrite");
    const st = tx.objectStore("training_meta");
    st.put({ k: String(k), v, updated_at_ms: nowMs() });
    await promTx(tx);
  }

  async function ensureTrainingMetaDefaults(userStorageNs){
    const db = await ensureDb(userStorageNs);
    const tx = db.transaction("training_meta", "readwrite");
    const st = tx.objectStore("training_meta");
    const now = nowMs();

    const sv = await promReq(st.get("schema_version"));
    if(!sv) st.put({ k:"schema_version", v: 2, updated_at_ms: now });

    const dt = await promReq(st.get("daily_target"));
    if(!dt) st.put({ k:"daily_target", v: 20, updated_at_ms: now });

    await promTx(tx);
  }

  async function srsDeckStats(userStorageNs, deck_id, deck_total_count){
    await ensureTrainingMetaDefaults(userStorageNs);
    const db = await ensureDb(userStorageNs);
    const tx = db.transaction("srs_cards", "readonly");
    const st = tx.objectStore("srs_cards");
    const now = nowMs();
    const eod = endOfTodayMs(now);

    const idxDeck = st.index("deck_id");
    const known = await promReq(idxDeck.count(IDBKeyRange.only(String(deck_id))));

    const idxDeckDue = st.index("deck_due");
    const dueNow = await promReq(idxDeckDue.count(IDBKeyRange.bound([String(deck_id), 0], [String(deck_id), now])));
    const dueToday = await promReq(idxDeckDue.count(IDBKeyRange.bound([String(deck_id), 0], [String(deck_id), eod])));

    await promTx(tx);

    const total = clampInt(deck_total_count, 0, 1<<30);
    const newAvail = Math.max(0, total - (known|0));
    return { known_count: known|0, due_now_count: dueNow|0, due_today_count: dueToday|0, new_available: newAvail|0 };
  }

  async function srsListDueQuestionIds(userStorageNs, deck_id, dueBeforeMs, limit){
    const db = await ensureDb(userStorageNs);
    const tx = db.transaction("srs_cards", "readonly");
    const st = tx.objectStore("srs_cards");
    const idx = st.index("deck_due");
    const upper = Number.isFinite(dueBeforeMs) ? dueBeforeMs : nowMs();
    const maxN = clampInt(limit, 1, 5000);
    const range = IDBKeyRange.bound([String(deck_id), 0], [String(deck_id), upper]);

    const out = [];
    await new Promise((resolve, reject)=>{
      const req = idx.openCursor(range);
      req.onsuccess = ()=>{
        const cur = req.result;
        if(!cur){ resolve(); return; }
        const v = cur.value;
        if(v && v.question_id != null) out.push(String(v.question_id));
        if(out.length >= maxN){ resolve(); return; }
        cur.continue();
      };
      req.onerror = ()=> reject(req.error || new Error("IndexedDB cursor error"));
    });
    await promTx(tx);
    return out;
  }

  async function srsListSeenQuestionIds(userStorageNs, deck_id){
    const db = await ensureDb(userStorageNs);
    const tx = db.transaction("srs_cards", "readonly");
    const st = tx.objectStore("srs_cards");
    const idx = st.index("deck_id");
    const range = IDBKeyRange.only(String(deck_id));
    const seen = new Set();

    await new Promise((resolve, reject)=>{
      const req = idx.openCursor(range);
      req.onsuccess = ()=>{
        const cur = req.result;
        if(!cur){ resolve(); return; }
        const v = cur.value;
        if(v && v.question_id != null) seen.add(String(v.question_id));
        cur.continue();
      };
      req.onerror = ()=> reject(req.error || new Error("IndexedDB cursor error"));
    });
    await promTx(tx);
    return seen;
  }

  async function srsBuildQueue(userStorageNs, deck_id, all_question_ids, daily_target){
    await ensureTrainingMetaDefaults(userStorageNs);
    const now = nowMs();

    const due = await srsListDueQuestionIds(userStorageNs, deck_id, now, 5000);
    const seen = await srsListSeenQuestionIds(userStorageNs, deck_id);

    const all = Array.isArray(all_question_ids) ? all_question_ids.map(x=>String(x)) : [];
    const newAvail = all.filter(qid=> !seen.has(String(qid)));

    const target = clampInt(daily_target, 1, 5000);
    const needNew = Math.max(0, target - due.length);
    const newPick = newAvail.slice(0, needNew);

    return {
      queue: due.concat(newPick),
      due_now_count: due.length,
      new_available: newAvail.length,
      new_selected: newPick.length,
    };
  }

  async function srsApply(userStorageNs, deck_id, question_id, grade, is_correct, tags){
    await ensureTrainingMetaDefaults(userStorageNs);
    const db = await ensureDb(userStorageNs);
    const now = nowMs();

    const tx = db.transaction(["srs_cards","training_meta","training_events"], "readwrite");
    const st = tx.objectStore("srs_cards");
    const meta = tx.objectStore("training_meta");
    const evst = tx.objectStore("training_events");

    const cid = srsCardId(deck_id, question_id);
    let card = await promReq(st.get(cid));
    if(!card) card = srsInitCard(deck_id, question_id, now);

    // update stats
    card.seen_count = (card.seen_count|0) + 1;
    if(is_correct) card.correct_count = (card.correct_count|0) + 1;

    // update tags (best-effort)
    try{ card.tags = normalizeTags(tags); }catch(_){ card.tags = []; }

    srsApplyGrade(card, grade, now);
    st.put(card);

    meta.put({ k:"last_session_ms", v: now, updated_at_ms: now });

    // append-only lightweight journal (best-effort)
    try{
      evst.put({
        at_ms: now,
        type: "srs_grade",
        deck_id: String(deck_id),
        question_id: String(question_id),
        grade: srsNormalizeGrade(grade),
        is_correct: !!is_correct,
      });
    }catch(_){}

    await promTx(tx);
    return card;
  }

  async function srsDeckProgress(userStorageNs, deck_id){
    await ensureTrainingMetaDefaults(userStorageNs);
    const db = await ensureDb(userStorageNs);
    const tx = db.transaction("srs_cards", "readonly");
    const st = tx.objectStore("srs_cards");
    const idx = st.index("deck_id");
    const range = IDBKeyRange.only(String(deck_id));
    const now = nowMs();
    const eod = endOfTodayMs(now);

    let dueNow = 0, dueToday = 0, known = 0;
    let seenTotal = 0, correctTotal = 0;
    const tagMap = new Map(); // tag -> {seen, correct}

    await new Promise((resolve, reject)=>{
      const req = idx.openCursor(range);
      req.onsuccess = ()=>{
        const cur = req.result;
        if(!cur){ resolve(); return; }
        const c = cur.value || {};
        known += 1;
        const due = Number.isFinite(c.due_at_ms) ? c.due_at_ms : 0;
        if(due && due <= now) dueNow += 1;
        if(due && due <= eod) dueToday += 1;

        const sc = (c.seen_count|0) || 0;
        const cc = (c.correct_count|0) || 0;
        seenTotal += sc;
        correctTotal += cc;

        const tags = Array.isArray(c.tags) && c.tags.length ? c.tags : ["no_tag"];
        for(const t0 of tags){
          const t = String(t0).trim() || "no_tag";
          if(!tagMap.has(t)) tagMap.set(t, { seen: 0, correct: 0 });
          const s = tagMap.get(t);
          s.seen += sc;
          s.correct += cc;
        }

        cur.continue();
      };
      req.onerror = ()=> reject(req.error || new Error("IndexedDB cursor error"));
    });
    await promTx(tx);

    const weak = [];
    for(const [tag, s] of tagMap.entries()){
      const seen = s.seen|0;
      if(seen <= 0) continue;
      const correct = s.correct|0;
      const rate = correct / Math.max(1, seen);
      weak.push({ tag, seen, correct, rate });
    }
    weak.sort((a,b)=> (a.rate - b.rate) || (b.seen - a.seen) || String(a.tag).localeCompare(String(b.tag)));
    const weakTop = weak.slice(0, 5);

    return {
      known_count: known,
      due_now_count: dueNow,
      due_today_count: dueToday,
      seen_total: seenTotal,
      correct_total: correctTotal,
      weak_tags: weakTop,
    };
  }

  async function srsResetDeck(userStorageNs, deck_id){
    const db = await ensureDb(userStorageNs);
    const tx = db.transaction("srs_cards", "readwrite");
    const st = tx.objectStore("srs_cards");
    const idx = st.index("deck_id");
    const range = IDBKeyRange.only(String(deck_id));

    await new Promise((resolve, reject)=>{
      const req = idx.openCursor(range);
      req.onsuccess = ()=>{
        const cur = req.result;
        if(!cur){ resolve(); return; }
        cur.delete();
        cur.continue();
      };
      req.onerror = ()=> reject(req.error || new Error("IndexedDB cursor error"));
    });
    await promTx(tx);
  }
// ---- CRUD ----
  async function listDecksWithStats(userStorageNs){
    const db = await ensureDb(userStorageNs);
    const decks = await readAll(db, "decks");
    const cards = await readAll(db, "cards");
    const now = nowMs();

    const stats = new Map();
    for(const c of cards){
      const did = c.deck_id;
      if(!stats.has(did)) stats.set(did, { card_count: 0, due_count: 0 });
      const s = stats.get(did);
      s.card_count += 1;
      const due = (c.reps|0) === 0 || (Number.isFinite(c.due_at_ms) && c.due_at_ms <= now);
      if(due) s.due_count += 1;
    }

    decks.sort((a,b)=> String(a.title||"").localeCompare(String(b.title||""), "fr"));
    return decks.map(d=>{
      const s = stats.get(d.deck_id) || { card_count: 0, due_count: 0 };
      return { deck: d, card_count: s.card_count, due_count: s.due_count };
    });
  }

  async function getDeck(userStorageNs, deck_id){
    const db = await ensureDb(userStorageNs);
    const tx = db.transaction("decks", "readonly");
    const st = tx.objectStore("decks");
    const d = await promReq(st.get(deck_id));
    await promTx(tx);
    return d || null;
  }

  async function putDeck(userStorageNs, deck){
    const db = await ensureDb(userStorageNs);
    const tx = db.transaction("decks", "readwrite");
    tx.objectStore("decks").put(deck);
    await promTx(tx);
  }

  async function deleteDeck(userStorageNs, deck_id){
    const db = await ensureDb(userStorageNs);
    // delete cards for deck
    const tx1 = db.transaction("cards", "readwrite");
    const idx = tx1.objectStore("cards").index("deck_id");
    const req = idx.openCursor(IDBKeyRange.only(deck_id));
    await new Promise((resolve, reject)=>{
      req.onsuccess = ()=>{
        const cur = req.result;
        if(!cur){ resolve(); return; }
        cur.delete();
        cur.continue();
      };
      req.onerror = ()=> reject(req.error);
    });
    await promTx(tx1);

    const tx2 = db.transaction("decks", "readwrite");
    tx2.objectStore("decks").delete(deck_id);
    await promTx(tx2);
  }

  async function listCards(userStorageNs, deck_id){
    const db = await ensureDb(userStorageNs);
    const tx = db.transaction("cards", "readonly");
    const st = tx.objectStore("cards").index("deck_id");
    const cards = [];
    const req = st.openCursor(IDBKeyRange.only(deck_id));
    await new Promise((resolve, reject)=>{
      req.onsuccess = ()=>{
        const cur = req.result;
        if(!cur){ resolve(); return; }
        cards.push(cur.value);
        cur.continue();
      };
      req.onerror = ()=> reject(req.error);
    });
    await promTx(tx);
    cards.sort((a,b)=> String(a.stem||"").localeCompare(String(b.stem||""), "fr"));
    return cards;
  }

  async function getCard(userStorageNs, card_id){
    const db = await ensureDb(userStorageNs);
    const tx = db.transaction("cards", "readonly");
    const st = tx.objectStore("cards");
    const c = await promReq(st.get(card_id));
    await promTx(tx);
    return c || null;
  }

  async function putCard(userStorageNs, card){
    const db = await ensureDb(userStorageNs);
    const tx = db.transaction("cards", "readwrite");
    tx.objectStore("cards").put(card);
    await promTx(tx);
  }

  async function deleteCard(userStorageNs, card_id){
    const db = await ensureDb(userStorageNs);
    const tx = db.transaction("cards", "readwrite");
    tx.objectStore("cards").delete(card_id);
    await promTx(tx);
  }

  async function resetDeckScheduling(userStorageNs, deck_id){
    const db = await ensureDb(userStorageNs);
    const now = nowMs();
    const tx = db.transaction("cards", "readwrite");
    const idx = tx.objectStore("cards").index("deck_id");
    const req = idx.openCursor(IDBKeyRange.only(deck_id));
    await new Promise((resolve, reject)=>{
      req.onsuccess = ()=>{
        const cur = req.result;
        if(!cur){ resolve(); return; }
        const c = cur.value;
        const init = srInit(now);
        c.reps = init.reps;
        c.lapses = init.lapses;
        c.ease = init.ease;
        c.interval_days = init.interval_days;
        c.due_at_ms = init.due_at_ms;
        c.last_review_ms = init.last_review_ms;
        c.last_grade = init.last_grade;
        cur.update(c);
        cur.continue();
      };
      req.onerror = ()=> reject(req.error);
    });
    await promTx(tx);
  }

  async function buildStudyQueue(userStorageNs, deck_id, mode, maxCards){
    const cards = await listCards(userStorageNs, deck_id);
    const now = nowMs();
    const maxN = clampInt(maxCards, 1, 200);

    let pool = [];
    if(mode === "new"){
      pool = cards.filter(c => (c.reps|0) === 0);
      pool.sort((a,b)=> (a.created_at_ms||0) - (b.created_at_ms||0));
    }else if(mode === "errors"){
      const since = now - 48*3600*1000;
      pool = cards.filter(c => (c.last_grade != null && (c.last_grade|0) < 3 && (c.last_review_ms||0) >= since));
      pool.sort((a,b)=> (b.last_review_ms||0) - (a.last_review_ms||0));
      if(pool.length === 0){
        pool = cards.filter(c => (c.lapses|0) > 0);
        pool.sort((a,b)=> (b.last_review_ms||0) - (a.last_review_ms||0));
      }
    }else{
      // dues (default)
      pool = cards.filter(c => (c.reps|0) === 0 || (Number.isFinite(c.due_at_ms) && c.due_at_ms <= now));
      pool.sort((a,b)=> (a.due_at_ms||0) - (b.due_at_ms||0));
      if(pool.length < maxN){
        const news = cards.filter(c => (c.reps|0) === 0 && !pool.includes(c));
        pool = pool.concat(news);
      }
    }
    return pool.slice(0, maxN).map(c=>c.card_id);
  }

  function exportDeckPayload(deck, cards){
    return {
      format: "qcm-training-deck-v1",
      deck: {
        deck_id: deck.deck_id,
        title: deck.title,
        created_at_ms: deck.created_at_ms,
        updated_at_ms: deck.updated_at_ms,
      },
      cards: cards.map(c=>c),
    };
  }

  async function exportDeck(userStorageNs, deck_id){
    const deck = await getDeck(userStorageNs, deck_id);
    if(!deck) throw new Error("Deck introuvable");
    const cards = await listCards(userStorageNs, deck_id);
    return exportDeckPayload(deck, cards);
  }

  function validateImportPayload(payload){
    if(!payload || payload.format !== "qcm-training-deck-v1") throw new Error("Format JSON invalide (format attendu: qcm-training-deck-v1)");
    if(!payload.deck || typeof payload.deck.deck_id !== "string" || typeof payload.deck.title !== "string") throw new Error("Deck invalide");
    if(!Array.isArray(payload.cards)) throw new Error("cards doit être un tableau");
    if(payload.cards.length > 2000) throw new Error("Import refusé: trop de cartes (max 2000)");
  }

  async function importDeck(userStorageNs, payload, action){
    validateImportPayload(payload);
    const deck = payload.deck;
    const cards = payload.cards;
    const existing = await getDeck(userStorageNs, deck.deck_id);

    const act = action === "replace" ? "replace" : "merge";
    const now = nowMs();

    // ensure deck record
    const deckRec = {
      deck_id: deck.deck_id,
      title: String(deck.title).slice(0, 256),
      created_at_ms: Number.isFinite(deck.created_at_ms) ? deck.created_at_ms : now,
      updated_at_ms: now,
    };

    if(existing){
      // keep title from payload
      deckRec.created_at_ms = existing.created_at_ms;
    }

    await putDeck(userStorageNs, deckRec);

    if(existing && act === "replace"){
      // delete existing cards in that deck
      const oldCards = await listCards(userStorageNs, deck.deck_id);
      for(const c of oldCards){
        await deleteCard(userStorageNs, c.card_id);
      }
    }

    // insert cards
    const seen = new Set();
    for(const raw of cards){
      if(!raw || typeof raw !== "object") throw new Error("Carte invalide dans l'import");
      const c = Object.assign({}, raw);
      c.deck_id = deck.deck_id;

      // normalize minimal fields
      c.qtype = String(c.qtype||"");
      c.stem = String(c.stem||"").slice(0, 8000);
      c.explain = c.explain == null ? null : String(c.explain).slice(0, 8000);
      c.tags = normalizeTags(c.tags);

      // SR fields defaults
      if(!Number.isFinite(c.reps)) c.reps = 0;
      if(!Number.isFinite(c.lapses)) c.lapses = 0;
      if(!Number.isFinite(c.ease)) c.ease = 2.5;
      if(!Number.isFinite(c.interval_days)) c.interval_days = 0;
      if(!Number.isFinite(c.due_at_ms)) c.due_at_ms = now;
      if(c.last_review_ms != null && !Number.isFinite(c.last_review_ms)) c.last_review_ms = null;
      if(c.last_grade != null && !Number.isFinite(c.last_grade)) c.last_grade = null;

      if(!c.card_id || typeof c.card_id !== "string") throw new Error("Carte importée sans card_id");
      if(seen.has(c.card_id)) continue;
      seen.add(c.card_id);

      // avoid overwriting existing card_id on merge: generate new id if collision
      if(act === "merge"){
        const exists = await getCard(userStorageNs, c.card_id);
        if(exists){
          // shallow clone with new id
          c.card_id = (crypto && crypto.randomUUID) ? crypto.randomUUID() : ("" + Math.random()).slice(2) + "-" + now;
        }
      }

      await putCard(userStorageNs, c);
    }
  }

  window.TrainingIDB = {
    dbName,
    ensureDb,
    listDecksWithStats,
    getDeck,
    putDeck,
    deleteDeck,
    listCards,
    getCard,
    putCard,
    deleteCard,
    resetDeckScheduling,
    buildStudyQueue,
    srInit,
    srApply,

    // SRS (server-decks) state
    metaGet,
    metaSet,
    srsDeckStats,
    srsBuildQueue,
    srsApply,
    srsDeckProgress,
    srsResetDeck,

    exportDeck,
    importDeck,
  };
})();
