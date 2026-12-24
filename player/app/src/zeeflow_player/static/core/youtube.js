// SPDX-License-Identifier: MIT
/* ============================================================
   ZeeFlow Player — YouTube lookup state (shared, DOM-free). The one
   owner of the lookup result for both shells: resolve with a
   stale-lookup guard, on-demand alternatives per row, the picked
   tracks. Shells render from `result()` and never keep their own copy.

   The server resolves one best match per entry; the other Tidal
   candidates are fetched only when the user asks for a row's
   alternatives (never preloaded).
   ============================================================ */

import * as api from './api.js';

let current = null;      // the rendered lookup: {title, tracks, capped, partial}
let lookupSeq = 0;       // bumped by every resolve(); older responses are dropped
let lookupCtrl = null;   // aborts the superseded lookup and its alternatives requests
let emptyLimits = null;  // {capped, partial} of the last lookup that matched nothing

export function result() { return current; }

/** The limit flags of the last lookup when it matched nothing (else null). */
export function emptyResult() { return emptyLimits; }

/**
 * Look up a YouTube URL. A newer call supersedes an older one: the older
 * request is aborted and, should its response still arrive, it is dropped.
 * Resolves to 'ok' | 'empty' | 'stale'; rejects with the ApiError (current
 * lookup only — a superseded lookup never reports anything).
 */
export async function resolve(url) {
    const seq = ++lookupSeq;
    if (lookupCtrl) lookupCtrl.abort();
    const ctrl = lookupCtrl = new AbortController();
    current = null;
    emptyLimits = null;
    let data;
    try {
        data = await api.youtubeResolve(url, { signal: ctrl.signal });
    } catch (e) {
        if (seq !== lookupSeq) return 'stale';
        throw e;
    }
    if (seq !== lookupSeq) return 'stale';
    const tracks = (data.tracks || []).map(t => ({
        youtube_title: t.youtube_title,
        youtube_id: t.youtube_id,
        matches: t.matches || [],
        picked: 0,
        alts: 'idle',    // idle | loading | loaded | none
        altsReq: null,
    })).filter(t => t.matches.length);
    const capped = !!data.capped, partial = !!data.partial;
    if (!tracks.length) { emptyLimits = { capped, partial }; return 'empty'; }
    current = { title: data.title, tracks, capped, partial, signal: ctrl.signal };
    return 'ok';
}

/**
 * What a row shows for choosing another match: 'select' (several matches
 * known), 'button' (one match, alternatives not fetched yet or loading),
 * 'none' (one match and nothing else exists).
 */
export function rowControl(t) {
    if (t.matches.length > 1) return 'select';
    return t.alts === 'none' ? 'none' : 'button';
}

/** Note for a capped or early-stopped lookup ('' when neither). The response
 *  does not say which cap applied, so no number is claimed. */
export function limitNote(r) {
    const notes = [];
    if (r && r.capped) notes.push('The entry list was limited.');
    if (r && r.partial) notes.push('Lookup stopped early, so later entries were not checked.');
    return notes.join(' ');
}

/**
 * Fetch row i's alternatives, once: a call while one is in flight reuses it.
 * The current best match stays first, the rest follow without duplicate ids.
 * Resolves to 'loaded' | 'none' | 'stale' (the lookup was replaced meanwhile);
 * rejects on a request failure (row returns to 'idle', so it can be retried).
 */
export function loadAlternatives(i) {
    const r = current;
    const t = r && r.tracks[i];
    if (!t) return Promise.resolve('stale');
    if (t.altsReq) return t.altsReq;
    if (t.alts === 'loaded' || t.alts === 'none') return Promise.resolve(t.alts);
    t.alts = 'loading';
    t.altsReq = api.youtubeAlternatives(t.youtube_title, { signal: r.signal }).then((data) => {
        if (current !== r) return 'stale';
        const seen = new Set(t.matches.map(m => m.id));
        const more = [];
        for (const m of (data && data.matches) || []) {
            if (seen.has(m.id)) continue;
            seen.add(m.id);
            more.push(m);
        }
        t.matches = t.matches.concat(more);
        t.alts = more.length ? 'loaded' : 'none';
        t.altsReq = null;
        return t.alts;
    }, (e) => {
        if (current !== r) return 'stale';   // superseded lookup: its failure is not the user's business
        t.alts = 'idle';
        t.altsReq = null;
        throw e;
    });
    return t.altsReq;
}

export function pick(i, j) {
    const t = current && current.tracks[i];
    if (!t) return;
    const n = Math.trunc(Number(j));
    if (n >= 0 && n < t.matches.length) t.picked = n;
}

export function pickedTracks() {
    return current ? current.tracks.map(t => t.matches[t.picked]) : [];
}
