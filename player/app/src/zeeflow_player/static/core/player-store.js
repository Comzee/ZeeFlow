// SPDX-License-Identifier: MIT
/* ============================================================
   ZeeFlow Player — shared player state store. The single
   place client-side playback state lives, for both shells.

   Server truth arrives over SSE (/api/player/events): slim
   status payloads pushed on actual change. The store watches
   queue_version and refetches /api/queue only when it moves —
   no polling, no full-queue-per-second, no reconcile-suppression
   guard windows. EventSource handles reconnection itself; the
   store closes the stream while the tab is hidden and
   reopens on visibility.

   Shells subscribe:
     store.on('status', s => ...)     every pushed status payload
     store.on('queue', tracks => ...) after a queue_version refetch
     store.on('favorites', () => ...) favorite-ids set changed
     store.on('connection', live => ...) SSE up/down (offline banner)
   ============================================================ */

import { getQueue, getStatus, pause, resume, favoriteTrackIds, setFavorite, setShuffle,
         favoriteAlbumIds, setFavoriteAlbum } from './api.js';

const OFFLINE_GRACE_MS = 4000;  // SSE flaps briefly on reconnect — don't flash the banner
const RETRY_MS = 5000;

class PlayerStore {
    constructor() {
        this.status = {};        // last slim status payload from the server
        this._serverState = undefined;  // its play state, without the optimistic patches
        this.queue = [];
        this.queueVersion = -1;
        this.favorites = new Set();
        this.albumFavorites = new Set();
        this.live = false;
        this._es = null;
        this._handlers = {};
        this._offlineTimer = null;
        this._retryTimer = null;
        this._queueFetching = false;
        this._queueAgain = false;
    }

    on(evt, fn) {
        (this._handlers[evt] ??= []).push(fn);
        return this;
    }

    _emit(evt, arg) {
        for (const fn of this._handlers[evt] || []) {
            try { fn(arg); } catch (e) { console.error(`store '${evt}' handler failed:`, e); }
        }
    }

    start() {
        this._connect();
        this.refreshFavorites();
        document.addEventListener('visibilitychange', () => {
            if (document.hidden) this._disconnect();
            else this._connect();
        });
    }

    _connect() {
        if (this._es) return;
        const es = new EventSource('/api/player/events');
        this._es = es;
        es.onmessage = (e) => {
            this._markLive();
            this._applyStatus(JSON.parse(e.data));
        };
        es.onerror = () => {
            // EventSource retries a lost connection by itself, but gives up on an error answer.
            // Then ask once by the ordinary way (which goes to the login page when that is why).
            if (es.readyState === EventSource.CLOSED && !this._retryTimer) {
                getStatus().catch(() => {});
                this._retryTimer = setTimeout(() => {
                    this._retryTimer = null;
                    if (this._es !== es) return;
                    this._es = null;
                    if (!document.hidden) this._connect();
                }, RETRY_MS);
            }
            // Only flag offline if it stays down.
            if (this.live && !this._offlineTimer) {
                this._offlineTimer = setTimeout(() => {
                    this._offlineTimer = null;
                    this.live = false;
                    this._emit('connection', false);
                }, OFFLINE_GRACE_MS);
            }
        };
    }

    _disconnect() {
        if (this._es) { this._es.close(); this._es = null; }
        clearTimeout(this._retryTimer);   // else a retry for this stream blocks the next one's
        this._retryTimer = null;
        clearTimeout(this._offlineTimer);
        this._offlineTimer = null;
    }

    _markLive() {
        clearTimeout(this._offlineTimer);
        this._offlineTimer = null;
        if (!this.live) {
            this.live = true;
            this._emit('connection', true);
        }
    }

    _applyStatus(s) {
        this.status = s;
        this._serverState = s.state;
        this._emit('status', s);
        if (s.queue_version !== this.queueVersion) this.refreshQueue();
    }

    /* Fetch the queue; coalesces overlapping calls and re-fetches if the
       version moved again mid-flight, so the last emit is always current. */
    async refreshQueue() {
        if (this._queueFetching) { this._queueAgain = true; return; }
        this._queueFetching = true;
        try {
            let d;
            do {
                this._queueAgain = false;
                d = await getQueue();
                // Fetch again only while the latest status names a newer version
                // than the one just fetched; ticks that arrive during a slow
                // fetch set _queueAgain but must not keep the loop alive.
            } while (this._queueAgain && this.status.queue_version != null
                     && d.queue_version !== this.status.queue_version);
            // Publish rows and version together, right before the event, so
            // queueInSync is never true for rows the shells have not rendered
            // and a failed follow-up request leaves the old pair untouched.
            this.queue = d.tracks || [];
            this.queueVersion = d.queue_version;
            this._emit('queue', this.queue);
        } catch (e) {
            console.error('queue refresh failed:', e);
        } finally {
            this._queueFetching = false;
        }
    }

    /* Optimistic local patch (e.g. play/pause button flip). The next server
       event overwrites it with truth — no guard window needed, because SSE
       pushes state *after* it changed rather than a poll racing the write. */
    optimistic(patch) {
        this.status = { ...this.status, ...patch };
        this._emit('status', this.status);
    }

    /* Play/pause with the button flipped at once. After a failure nothing changed on the server,
       so no event comes to put the button back: the last state the server sent is shown again. */
    async togglePlay() {
        const playing = String(this.status.state) === '2';
        this.optimistic({ state: playing ? '1' : '2' });
        try {
            await (playing ? pause() : resume());
        } catch {   // already shown by the error handler
            this.optimistic({ state: this._serverState });
        }
    }

    // The rendered queue is the one the status's track_index refers to.
    get queueInSync() { return this.status.queue_version === this.queueVersion; }

    // Shuffle toggle for both shells. The new state arrives over SSE (no optimistic
    // flip: ON on an empty queue is answered enabled:false). Returns the toast text.
    async toggleShuffle() {
        const want = !this.status.shuffle_enabled;
        const res = await setShuffle(want);
        if (want && !res.enabled) return 'Queue is empty: nothing to shuffle';
        return res.enabled ? 'Queue shuffled' : 'Queue order restored';
    }

    // --- Favorites (shared mirror + optimistic toggle with revert) ---

    async refreshFavorites() {
        // Failures are non-fatal: hearts render unfilled until the next refresh.
        const [tracks, albums] = await Promise.allSettled([favoriteTrackIds(), favoriteAlbumIds()]);
        if (tracks.status === 'fulfilled') this.favorites = new Set(tracks.value.ids);
        if (albums.status === 'fulfilled') this.albumFavorites = new Set(albums.value.ids);
        if (tracks.status === 'fulfilled' || albums.status === 'fulfilled') this._emit('favorites');
    }

    isFav(id) { return this.favorites.has(id); }
    isFavAlbum(id) { return this.albumFavorites.has(id); }

    async toggleFavorite(id) {
        const was = this.favorites.has(id);
        if (was) this.favorites.delete(id); else this.favorites.add(id);
        this._emit('favorites');
        try {
            await setFavorite(id, !was);
        } catch {
            if (was) this.favorites.add(id); else this.favorites.delete(id);
            this._emit('favorites');
        }
        return this.favorites.has(id);
    }

    async toggleFavoriteAlbum(id) {
        const was = this.albumFavorites.has(id);
        if (was) this.albumFavorites.delete(id); else this.albumFavorites.add(id);
        this._emit('favorites');
        try {
            await setFavoriteAlbum(id, !was);
        } catch {
            if (was) this.albumFavorites.add(id); else this.albumFavorites.delete(id);
            this._emit('favorites');
        }
        return this.albumFavorites.has(id);
    }
}

/* Both shells import this singleton. */
export const store = new PlayerStore();
