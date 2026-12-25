// SPDX-License-Identifier: MIT
/* ============================================================
   ZeeFlow Player — shared API layer. One function per
   endpoint, all through apiFetch: timeout, JSON handling, error
   surfacing, AbortController support. DOM-free — error display
   is a handler the shell registers (a toast, typically).
   ============================================================ */

const DEFAULT_TIMEOUT = 15000;

export class ApiError extends Error {
    constructor(message, status = 0, url = '', data = null) {
        super(message);
        this.name = 'ApiError';
        this.status = status;
        this.url = url;
        this.data = data;   // the parsed JSON body of the failed response, when it had one
        this.code = (data && data.code) || null;   // the server's word for programs
    }
}

let errorHandler = null;

/* Shell registers fn(err, path) — called once per surfaced failure. */
export function setErrorHandler(fn) { errorHandler = fn; }

export function reportError(err, path) { if (errorHandler) errorHandler(err, path); }

let takeoverQuestion = null;   // fn() -> Promise<bool>, asks the user
let takeover = null;           // the question on screen: commands refused meanwhile share its answer

/* Shell registers how to ask "take control of the host from another player?". */
export function setTakeoverQuestion(fn) { takeoverQuestion = fn; }

const HELD = ['session_held', 'superseded'];
const isHeld = (e) => e instanceof ApiError && e.status === 409 && HELD.includes(e.code);

function askTakeover() {
    takeover ??= takeoverQuestion().then(async (yes) => {
        if (yes) await request('/api/host/session', { method: 'POST', body: { takeover: true } });
        return yes;
    }).finally(() => { takeover = null; });
    return takeover;
}

/**
 * request() plus: a command refused because another player controls the host asks the user, and
 * after a yes takes over and sends the command once more. After a no the error is thrown with
 * `declined` set and is not shown: the user knows. Failures are surfaced here, once.
 */
export async function apiFetch(path, opts = {}) {
    try {
        try {
            return await request(path, opts);
        } catch (e) {
            if (!isHeld(e) || !takeoverQuestion) throw e;
            if (!await askTakeover()) throw Object.assign(e, { declined: true });
            return await request(path, opts);
        }
    } catch (e) {
        if (!opts.signal?.aborted && !opts.silent && !e.declined) reportError(e, path);
        throw e;
    }
}

/**
 * fetch with a real policy: default 15 s timeout, JSON in/out,
 * non-2xx -> ApiError with the server's `detail` and `code`. Not logged in
 * -> the login page. apiFetch's callers may pass {signal} (e.g. a navigation
 * AbortController) to cancel: caller-initiated aborts are rethrown silently;
 * and {silent: true} for background calls that shouldn't toast.
 */
async function request(path, { method = 'GET', body, timeout = DEFAULT_TIMEOUT, signal } = {}) {
    const ctrl = new AbortController();
    const timer = setTimeout(
        () => ctrl.abort(new DOMException(`Timeout after ${timeout}ms: ${path}`, 'TimeoutError')),
        timeout);
    const onAbort = () => ctrl.abort(signal.reason);
    if (signal) {
        if (signal.aborted) ctrl.abort(signal.reason);
        else signal.addEventListener('abort', onAbort, { once: true });
    }
    try {
        const resp = await fetch(path, {
            method,
            // The server's route guard wants application/json on every write, body or not.
            headers: body !== undefined || method !== 'GET' ? { 'Content-Type': 'application/json' } : undefined,
            body: body !== undefined ? JSON.stringify(body) : undefined,
            signal: ctrl.signal,
        });
        if (!resp.ok) {
            let detail = '';
            let data = null;
            try { data = await resp.json(); detail = (data && data.detail) || ''; } catch { /* non-JSON error body */ }
            if (resp.status === 401 && data && data.code === 'login_required') location.assign('/login');
            throw new ApiError(detail || `HTTP ${resp.status}`, resp.status, path, data);
        }
        if (resp.status === 204) return null;
        return await resp.json();
    } finally {
        clearTimeout(timer);
        if (signal) signal.removeEventListener('abort', onAbort);
    }
}

// --- Player / transport ---

export const health = (o) => apiFetch('/api/status', { silent: true, ...o });
export const getStatus = (o) => apiFetch('/api/player/status', { silent: true, ...o });
export const resume = () => apiFetch('/api/player/play', { method: 'POST' });
export const playTrack = (id) => apiFetch('/api/player/play', { method: 'POST', body: { track_id: id } });
export const pause = () => apiFetch('/api/player/pause', { method: 'POST' });
export const stop = () => apiFetch('/api/player/stop', { method: 'POST' });
export const next = () => apiFetch('/api/player/next', { method: 'POST' });
export const prev = () => apiFetch('/api/player/prev', { method: 'POST' });
export const seek = (position) => apiFetch('/api/player/seek', { method: 'POST', body: { position } });
/* `expectOutput`: the output the level was chosen for; the server refuses it (409) when another output
   is active by the time it runs, so a delayed write never lands on another output. `from`: the level
   the user saw before; a raise from a level that is no longer true is refused. Silent: core/volume-slider.js
   deals with the refusals. */
export const setVolume = (value, expectOutput, from, allowLargeStep) => apiFetch('/api/player/volume',
    { method: 'POST', silent: true, body: {
        value,
        ...(expectOutput ? { expect_output: expectOutput } : {}),
        ...(from != null ? { from_value: from } : {}),
        ...(allowLargeStep ? { allow_large_step: true } : {}),
    } });
export const getQuality = (o) => apiFetch('/api/quality', o);
export const setQuality = (quality) => apiFetch('/api/quality', { method: 'POST', body: { quality } });
export const setShuffle = (enabled) => apiFetch('/api/player/shuffle', { method: 'POST', body: { enabled } });
export const setRepeat = (mode) => apiFetch('/api/player/repeat', { method: 'POST', body: { mode } });
export const setVolumeMatch = (enabled, baseline) =>
    apiFetch('/api/player/volume-match', { method: 'POST',
        body: baseline === undefined ? { enabled } : { enabled, baseline } });
export const getHost = (o) => apiFetch('/api/host', o);
/* The host's DSP choice for one output. `choose`: {kind: option id}; `when`: 'next_track' or 'now'. */
export const getDsp = (output, o) => apiFetch('/api/host/dsp?output=' + encodeURIComponent(output), o);
export const setDsp = (output, choose, when, o) =>
    apiFetch('/api/host/dsp', { method: 'POST', body: { output, choose, when }, ...o });
/* The host's blind listening test: see it, make the two versions, take it (core/listening-test.js). */
export const getTest = (o) => apiFetch('/api/host/listening-test', { silent: true, ...o });
export const prepareTest = (body) => apiFetch('/api/host/listening-test', { method: 'PUT', silent: true, body });
export const actInTest = (body) => apiFetch('/api/host/listening-test', { method: 'POST', silent: true, body });
export const getOutputs = (o) => apiFetch('/api/output', o);
export const setOutput = (output) => apiFetch('/api/output', { method: 'POST', body: { output } });

// --- Queue (entry_id-addressed) ---

export const getQueue = (o) => apiFetch('/api/queue', { silent: true, ...o });
export const queueAdd = (id) => apiFetch('/api/queue/add', { method: 'POST', body: { track_id: id } });
/* The server's route guard caps a request body at 64 KiB. A big
 * collection (Play All / Add All of a long playlist or the favorites) goes as several
 * requests, in order, each under BULK_BATCH_BYTES: the first carries `play` (the queue
 * is replaced and the first track starts once), the rest append. Returns the last
 * answer with `added` summed. */
export const BULK_BATCH_BYTES = 56 * 1024;

export function bulkBatches(tracks, limit = BULK_BATCH_BYTES) {
    const enc = new TextEncoder();
    const batches = [];
    let cur = [];
    let size = 0;
    for (const t of tracks) {
        const n = enc.encode(JSON.stringify(t)).length + 1;   // + the comma
        if (cur.length && size + n > limit) { batches.push(cur); cur = []; size = 0; }
        cur.push(t);
        size += n;
    }
    if (cur.length) batches.push(cur);
    return batches;
}

export async function queueAddBulk(tracks, play) {
    let last = null;
    let added = 0;
    let bulk = null;
    const batches = bulkBatches(tracks);
    for (let i = 0; i < batches.length; i++) {
        // Later batches name the first one's `bulk`: the server refuses them (409) once a newer
        // Play All / Add All, a clear or a Play has replaced that queue.
        const body = i === 0 ? { tracks: batches[i], play }
                             : { tracks: batches[i], play: false, continues: bulk };
        try {
            last = await apiFetch('/api/queue/add-bulk',
                { method: 'POST', body, timeout: 30000, silent: i > 0 });
        } catch (e) {
            if (i > 0 && e.status === 409 && !isHeld(e)) break;   // superseded: stop quietly
            if (i > 0 && !e.declined) reportError(e, '/api/queue/add-bulk');
            throw e;
        }
        if (i === 0) bulk = last && last.bulk;
        added += (last && last.added) || 0;
    }
    return last ? { ...last, added } : last;
}
export const queuePlay = (entryId) => apiFetch('/api/queue/play',
    { method: 'POST', body: entryId != null ? { entry_id: entryId } : {} });
export const queueRemove = (entryId) => apiFetch('/api/queue/remove',
    { method: 'POST', body: { entry_id: entryId } });
export const queueClear = () => apiFetch('/api/queue/clear', { method: 'POST' });
export const queueUndoClear = () => apiFetch('/api/queue/undo-clear', { method: 'POST' });
/* Save the queue to Tidal (the server reads its own queue): `{ name }` makes a new playlist,
   `{ playlistId }` adds to one of the user's own. Several round trips on a long queue: 60 s. */
export const queueSaveToPlaylist = ({ name, playlistId }) => apiFetch('/api/queue/save-to-playlist',
    { method: 'POST', body: name != null ? { name } : { playlist_id: playlistId }, timeout: 60000 });
export const playAlbum = (id) => apiFetch(`/api/play/album/${id}`, { method: 'POST', timeout: 30000 });
export const trackRadio = (id) => apiFetch(`/api/track/${id}/radio`, { method: 'POST', timeout: 30000 });

// --- Browse / search ---

export const search = (q, o) => apiFetch('/api/search?q=' + encodeURIComponent(q), o);
export const album = (id, o) => apiFetch(`/api/album/${id}/tracks`, o);
export const albumReview = (id, o) => apiFetch(`/api/album/${id}/review`, { silent: true, ...o });
export const albumSimilar = (id, o) => apiFetch(`/api/album/${id}/similar`, { silent: true, ...o });
export const artist = (id, o) => apiFetch(`/api/artist/${id}`, o);
export const artistTopTracks = (id, limit, offset, o) =>
    apiFetch(`/api/artist/${id}/top-tracks?limit=${limit || 10}&offset=${offset || 0}`, o);

/* Full popular-tracks list: pages of 50 until a short page (capped at 200).
   Tidal filters unavailable tracks server-side while `offset` indexes the
   unfiltered list, so pages can overlap — dedup by track id, advance by the
   RAW page length (same hazard as favorites pagination). */
export async function artistTopTracksAll(id, o) {
    const seen = new Set();
    const out = [];
    let offset = 0;
    while (offset < 200) {
        const page = (await artistTopTracks(id, 50, offset, o)).tracks || [];
        for (const t of page) {
            if (!seen.has(t.id)) { seen.add(t.id); out.push(t); }
        }
        if (page.length < 50) break;
        offset += page.length;
    }
    return out;
}
export const artistAlbums = (id, limit, offset, o) =>
    apiFetch(`/api/artist/${id}/albums?limit=${limit}&offset=${offset || 0}`, o);
export const artistSingles = (id, limit, offset, o) =>
    apiFetch(`/api/artist/${id}/singles?limit=${limit}&offset=${offset || 0}`, o);
export const artistSimilar = (id, o) => apiFetch(`/api/artist/${id}/similar`, o);
export const mixes = (o) => apiFetch('/api/mixes', o);
export const mixTracks = (id, o) => apiFetch(`/api/mixes/${encodeURIComponent(id)}/tracks`, o);
export const playlists = (o) => apiFetch('/api/playlists', o);
export const playlistsFollowed = (o) => apiFetch('/api/playlists/followed', o);
export const playlistTracks = (id, o) => apiFetch(`/api/playlists/${encodeURIComponent(id)}/tracks`, o);
export const genres = (o) => apiFetch('/api/genres', o);
export const genreContent = (path, o) => apiFetch(`/api/genres/${encodeURIComponent(path)}`, o);
export const browseHome = (o) => apiFetch('/api/browse/home', o);
export const lyrics = (id, o) => apiFetch(`/api/track/${id}/lyrics`, { silent: true, ...o });

// --- Favorites ---

export const favorites = (limit, offset, o) =>
    apiFetch(`/api/favorites?limit=${limit}&offset=${offset}`, o);
export const favoritesAll = (o) => apiFetch('/api/favorites/all', { timeout: 60000, ...o });
export const favoriteAlbums = (limit, offset, o) =>
    apiFetch(`/api/favorites/albums?limit=${limit}&offset=${offset}`, o);
export const favoriteArtists = (limit, offset, o) =>
    apiFetch(`/api/favorites/artists?limit=${limit}&offset=${offset}`, o);
export const favoriteTrackIds = (o) => apiFetch('/api/favorites/track-ids', { silent: true, ...o });
export const setFavorite = (id, on) =>
    apiFetch(`/api/favorites/track/${id}`, { method: on ? 'POST' : 'DELETE' });
export const favoriteAlbumIds = (o) => apiFetch('/api/favorites/album-ids', { silent: true, ...o });
export const setFavoriteAlbum = (id, on) =>
    apiFetch(`/api/favorites/album/${id}`, { method: on ? 'POST' : 'DELETE' });

// --- Local music / YouTube ---

export const localBrowse = (path, o) =>
    apiFetch('/api/local/browse?path=' + encodeURIComponent(path), o);
export const youtubeResolve = (url, o) =>
    apiFetch('/api/youtube/resolve', { method: 'POST', body: { url }, timeout: 60000, ...o });
export const youtubeAlternatives = (title, o) =>
    apiFetch('/api/youtube/alternatives?title=' + encodeURIComponent(title), { timeout: 30000, ...o });

// --- Desktop UI-state persistence (mobile must never call these) ---

export const uiStateGet = (o) => apiFetch('/api/ui-state', { silent: true, ...o });
export const uiStateSet = (state) =>
    apiFetch('/api/ui-state', { method: 'POST', body: state, silent: true });
