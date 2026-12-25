// SPDX-License-Identifier: MIT
/* ============================================================
   ZeeFlow Player desktop — entry module. Wires the player
   chrome (transport, volume, now-playing, overlays), the
   data-action dispatch table, and the shared player store's SSE
   events into the DOM. No polling: state arrives when it changes
  , the queue re-renders when queue_version moves.
   ============================================================ */

import * as api from '../core/api.js';
import { store } from '../core/player-store.js';
import { esc, PH, fmtDuration, streamInfoText, isHires, formatKey,
         localAudioParts, savedToPlaylistText } from '../core/format.js';
import { bindActions, initToast, toast, initImageFallback, busyWhile } from '../core/dom.js';
import { createLargeArt, loadedSrc } from '../core/large-art.js';
import { createProgress } from '../core/progress.js';
import { createQuality } from '../core/quality.js';
import { initDspPanel } from '../core/dsp-panel.js';
import { initListeningTest } from '../core/listening-test.js';
import { initVolumeSlider } from '../core/volume-slider.js';
import { showBanner, hideBanner } from '../core/banner.js';
import { syncHostBanners, checkHost, createOutputs } from '../core/host.js';
import { reach } from '../core/preload.js';
import * as views from './views.js';
import * as nav from './nav.js';
import { artistLink } from './views.js';

const $ = (id) => document.getElementById(id);

// --- Error surfacing: one policy for every API failure ---

api.setErrorHandler((err) => {
    const msg = err.name === 'TimeoutError' ? 'Request timed out'
        : err.name === 'ApiError' ? err.message
        : 'Server unreachable';
    toast(msg);
    console.error('API error:', err);
});

// What the queue alone allows.
const queueAllows = { pp: true, next: false, prev: false };
let canPause = true;            // no: the target plays from its memory

function applyPlayDisabled() {
    $('btn-pp').disabled = !queueAllows.pp || !canPause;
    $('btn-next').disabled = !queueAllows.next;
    $('btn-prev').disabled = !queueAllows.prev;
}

// --- Transport / chrome state (mirrors of the last status event) ---

let currentState = 0;           // 0 stopped, 1 paused, 2 playing
let currentTrack = null;
let currentStreamInfo = null;
let seekActive = false;

function updatePlayButton(state) {
    // Mutate the persistent span instead of replacing it: an innerHTML swap
    // here runs on every ~1 Hz SSE tick, and destroying the node mid-press
    // makes the browser swallow the click (mousedown target detached).
    $('btn-pp').firstElementChild.className =
        'icon ' + (state === 2 ? 'icon-pause' : 'icon-play');
}

function togglePlay() {
    if (!$('btn-pp').disabled) store.togglePlay();
}

function updateProgress(position, length) {
    const slider = $('progress-slider');
    slider.max = length || 1;
    if (!seekActive) {
        slider.value = position || 0;
        $('progress-pos').textContent = fmtDuration(position || 0);
    }
    $('progress-len').textContent = fmtDuration(length || 0);
}

// Keyboard seek: step the slider immediately, debounce the POST so a held
// arrow key scrubs smoothly instead of firing a request per key repeat.
let keySeekTimer = null;

function keySeek(delta) {
    if (currentState === 0 || $('progress-slider').disabled) return;
    const slider = $('progress-slider');
    const max = parseFloat(slider.max) || 0;
    if (max <= 1) return;
    const pos = Math.max(0, Math.min(max, (parseFloat(slider.value) || 0) + delta));
    seekActive = true;   // keep SSE ticks off the slider mid-scrub
    slider.value = pos;
    $('progress-pos').textContent = fmtDuration(pos);
    clearTimeout(keySeekTimer);
    keySeekTimer = setTimeout(() => {
        api.seek(pos).catch(() => {}).finally(() => { seekActive = false; });
    }, 250);
}

const volume = initVolumeSlider({
    slider: $('volume-slider'),
    toast,
    show: (db, muted) => {
        $('volume-db').textContent = db === null ? '– dB' : db.toFixed(1) + ' dB';
        $('volume-icon').firstElementChild.className = 'icon ' + (muted ? 'icon-volume-mute' : 'icon-volume');
    },
});

// --- Now playing ---

let cachedLyricsTrackId = null;
let cachedLyricsText = null;

function updateNowPlaying(track) {
    $('np-title').textContent = track.name || 'Not playing';
    $('np-artist').innerHTML = artistLink(track.artist || '', track.artist_id);
    currentTrack = track;
    const art = $('np-art');
    if (track.album_art) {
        art.src = track.album_art;
        art.style.display = '';
    } else {
        art.style.display = 'none';
    }
    const npHeart = $('np-heart');
    npHeart.style.display = track.id ? '' : 'none';
    if (track.id) syncNpHeart();
    const npLyrics = $('np-lyrics');
    npLyrics.style.display = track.id ? '' : 'none';
    if (track.id && cachedLyricsTrackId !== track.id) {
        cachedLyricsTrackId = null;
        cachedLyricsText = null;
    }
    $('np-radio').style.display = track.id ? '' : 'none';
}

function clearNowPlaying() {
    $('np-title').textContent = 'Not playing';
    $('np-artist').textContent = '';
    $('np-quality-badge').style.display = 'none';
    $('np-heart').style.display = 'none';
    currentTrack = null;
    updateProgress(0, 0);
}

function syncNpHeart() {
    const npHeart = $('np-heart');
    const fav = currentTrack && store.isFav(currentTrack.id);
    npHeart.innerHTML = `<span class="icon ${fav ? 'icon-heart-filled' : 'icon-heart'}"></span>`;
    npHeart.classList.toggle('favorited', !!fav);
}

function updateQualityBadge(streamInfo, track) {
    const badge = $('np-quality-badge');
    currentStreamInfo = streamInfo;
    const text = streamInfoText(streamInfo);
    badge.classList.toggle('detail', !!(text && streamInfo.codec));
    badge.title = text;
    if (text) {
        badge.textContent = text;
        badge.style.display = '';
        badge.classList.toggle('hires', isHires(streamInfo));
    } else if (track && track.media_metadata_tags && track.media_metadata_tags.length) {
        const tags = track.media_metadata_tags;
        if (tags.includes('HIRES_LOSSLESS')) {
            badge.textContent = 'Hi-Res';
            badge.style.display = '';
            badge.classList.add('hires');
        } else if (tags.includes('LOSSLESS')) {
            badge.textContent = 'Lossless';
            badge.style.display = '';
            badge.classList.remove('hires');
        } else {
            badge.style.display = 'none';
        }
    } else {
        badge.style.display = 'none';
    }
}

// --- Art overlay ---

const largeArt = createLargeArt((src, isLarge) => {
    $('art-overlay-img').src = src;
    $('art-overlay-img').classList.toggle('waiting', !isLarge);
});

/* `cover`: the small picture that was clicked. */
function openArtOverlay(cover, src, title, artist) {
    const hires = currentTrack ? (currentTrack.album_art_hires || currentTrack.album_art || '') : '';
    const url = src || hires;
    if (!url) return;
    largeArt.open(url, loadedSrc(cover));
    $('art-overlay-title').textContent = title || (currentTrack && currentTrack.name) || '';
    $('art-overlay-artist').textContent = artist || (currentTrack && currentTrack.artist) || '';
    const details = $('art-overlay-details');
    if (!src) {   // now-playing overlay gets the stream/track metadata line
        const parts = [];
        if (currentStreamInfo && currentStreamInfo.codec) {
            parts.push(...localAudioParts(currentStreamInfo));   // local file
        } else if (currentStreamInfo) {
            if (currentStreamInfo.bit_depth) parts.push(`${currentStreamInfo.bit_depth}-bit`);
            if (currentStreamInfo.sample_rate) {
                const sr = currentStreamInfo.sample_rate;
                parts.push(sr >= 1000 ? (sr / 1000).toFixed(1) + ' kHz' : sr + ' Hz');
            }
        }
        if (currentTrack) {
            if (currentTrack.bpm) parts.push(`${currentTrack.bpm} BPM`);
            if (currentTrack.key) parts.push(`Key: ${formatKey(currentTrack.key)}`);
            if (currentTrack.replay_gain) parts.push(`RG: ${parseFloat(currentTrack.replay_gain).toFixed(1)} dB`);
        }
        details.innerHTML = parts.map(p => `<span>${esc(p)}</span>`).join('');
    } else {
        details.innerHTML = '';
    }
    $('art-overlay').classList.add('visible');
}

function closeArtOverlay() {
    $('art-overlay').classList.remove('visible');
    largeArt.close();
}

// --- Lyrics ---

async function openLyrics() {
    const trackId = currentTrack && currentTrack.id;
    if (!trackId) return;
    const body = $('lyrics-body');
    $('lyrics-title').textContent = (currentTrack && currentTrack.name) || 'Lyrics';
    body.innerHTML = '<div class="lyrics-empty">Loading…</div>';
    $('lyrics-overlay').style.display = '';
    if (cachedLyricsTrackId === trackId && cachedLyricsText !== null) {
        showLyricsText(cachedLyricsText);
        return;
    }
    try {
        const data = await api.lyrics(trackId);
        cachedLyricsTrackId = trackId;
        cachedLyricsText = data.lyrics || '';
        showLyricsText(cachedLyricsText);
    } catch {
        body.innerHTML = '<div class="lyrics-empty">Failed to load lyrics</div>';
    }
}

function showLyricsText(text) {
    const body = $('lyrics-body');
    if (text) body.textContent = text;
    else body.innerHTML = '<div class="lyrics-empty">No lyrics available</div>';
}

function closeLyrics() { $('lyrics-overlay').style.display = 'none'; }

// --- Save the queue to a playlist ---

let savePlBusy = false;   // one save at a time: a double submit would make two playlists

function setSavePlBusy(busy) {
    savePlBusy = busy;
    $('save-pl-overlay').querySelectorAll('[data-action="save-pl-new"], [data-action="save-pl-add"]')
        .forEach((b) => { b.disabled = busy; });
}

async function openSavePl() {
    $('save-pl-name').value = '';
    $('save-pl-overlay').style.display = '';
    $('save-pl-name').focus();
    const list = $('save-pl-list');
    list.innerHTML = '<div class="lyrics-empty">Loading…</div>';
    try {
        const pls = (await api.playlists()).playlists || [];
        list.innerHTML = pls.length ? pls.map((pl) => `<button class="save-pl-row" data-action="save-pl-add" data-id="${esc(String(pl.id))}"${savePlBusy ? ' disabled' : ''}>
            <span class="save-pl-row-name">${esc(pl.name)}</span>
            <span class="save-pl-row-count">${esc(String(pl.num_tracks))} tracks</span>
        </button>`).join('') : '<div class="lyrics-empty">No playlists of your own yet</div>';
    } catch {
        list.innerHTML = '<div class="lyrics-empty">Failed to load playlists</div>';
    }
    setSavePlBusy(savePlBusy);
}

function closeSavePl() { $('save-pl-overlay').style.display = 'none'; }

async function saveQueueToPlaylist(target) {
    if (savePlBusy) return;
    if (target.name != null && !target.name) { toast('Type a name for the new playlist'); $('save-pl-name').focus(); return; }
    setSavePlBusy(true);
    try {
        const res = await api.queueSaveToPlaylist(target);
        closeSavePl();
        toast(savedToPlaylistText(res), 6000);
    } catch { /* toasted by the error handler */ } finally {
        views.playlistsChanged();   // written or partly written: reload on the next open
        setSavePlBusy(false);
    }
}

// --- Quality / shuffle / repeat / output / volume match ---

let shuffleEnabled = false;
let repeatMode = 'off';
let activeOutput = null;        // a name from /api/output, null until the server says
let switching = false;          // to activeOutput; a status may still name the one before
let volumeMatch = false;
let volumeMatchBaseline = 0;

const quality = createQuality({
    get: () => api.getQuality({ silent: true }),
    set: api.setQuality,
    show(q) {
        const btn = $('quality-toggle');
        btn.textContent = q === 'hi_res' ? 'HiRes' : 'FLAC';
        btn.classList.toggle('hires', q === 'hi_res');
    },
});

async function toggleQuality() {
    const q = await quality.toggle();   // a refusal is surfaced by the API layer
    if (q) toast(q === 'hi_res' ? 'Quality: Hi-Res' : 'Quality: FLAC');
}

function updateShuffleButton() {
    const btn = $('btn-shuffle');
    btn.classList.toggle('active', shuffleEnabled);
    btn.title = shuffleEnabled ? 'Shuffle on: click to restore the queue order' : 'Shuffle the queue';
    btn.setAttribute('aria-label', btn.title);
    btn.setAttribute('aria-pressed', String(shuffleEnabled));
}

function updateRepeatButton() {
    const btn = $('btn-repeat');
    btn.classList.toggle('active', repeatMode !== 'off');
    btn.innerHTML = repeatMode === 'one'
        ? '<span class="icon icon-repeat-one"></span>'
        : '<span class="icon icon-repeat"></span>';
    btn.title = repeatMode === 'one' ? 'Repeat: One' : repeatMode === 'all' ? 'Repeat: All' : 'Repeat';
}

function updateOutput() {
    document.querySelectorAll('.out-seg').forEach(b => {
        b.classList.toggle('active', b.dataset.output === activeOutput);
    });
    volume.limits(outputs.get(activeOutput));
    if (store.status.state != null) { syncReach(store.status); syncHostBanners(store.status, outputs); }
}

const listeningTest = initListeningTest({ toast });
const dspPanel = initDspPanel({ toast, compare: listeningTest.open });

/* The host's features are known once it answered, as its outputs are. */
function syncHost() {
    checkHost().then((h) => {
        $('sound-btn').hidden = !h.features.includes('dsp');
        dspPanel.canCompare(h.features.includes('listening_test'));
    }).catch(() => {});
}

/* One button per output the server lists; no switch when there is nothing to choose.
   Built when the list changes, never per tick. */
const outputs = createOutputs((list) => {
    syncHost();
    $('output-switch').hidden = list.length < 2;
    $('output-switch').innerHTML = list.map(o =>
        `<button class="out-seg" data-action="set-output" data-output="${esc(o.name)}">${esc(o.label)}</button>`
    ).join('');
    updateOutput();
});

function updateVolumeMatchUI() {
    const btn = $('vol-match');
    btn.classList.toggle('active', volumeMatch);
    btn.title = volumeMatch
        ? 'ReplayGain matching: On — each track gets its own trim, from the next track on (reference ' + volumeMatchBaseline + ' dB)'
        : 'ReplayGain volume matching — even out loudness across tracks';
    $('vol-base').hidden = !volumeMatch;
    $('vol-base-db').textContent = volumeMatchBaseline + ' dB';
}

/* The POST goes out immediately and the SSE event that follows carries the applied state. */
function toggleVolumeMatch() {
    volumeMatch = !volumeMatch;
    if (volumeMatch) volumeMatchBaseline = 0;   // enabling anchors at 0 dB (matches backend)
    updateVolumeMatchUI();
    api.setVolumeMatch(volumeMatch).catch(() => onStatus(store.status));
}

function adjustBaseline(delta) {
    volumeMatchBaseline = Math.max(-60, Math.min(0, volumeMatchBaseline + delta));
    updateVolumeMatchUI();
    api.setVolumeMatch(true, volumeMatchBaseline).catch(() => onStatus(store.status));
}

// --- Player actions used by the dispatch table ---

async function playRadio(trackId) {
    if (!trackId) return;
    try {
        const data = await api.trackRadio(trackId);
        if (!data.ok) { toast(data.error || 'No similar tracks found'); return; }
        nav.showTab('queue');
    } catch { /* surfaced */ }
}

function heartPop(btn) {
    btn.classList.remove('heart-pop');
    void btn.offsetWidth;
    btn.classList.add('heart-pop');
    btn.addEventListener('animationend', () => btn.classList.remove('heart-pop'), { once: true });
}

async function onToggleFav(el) {
    heartPop(el);
    await store.toggleFavorite(parseInt(el.dataset.id, 10));
    // the store's 'favorites' event re-syncs every heart, including this one
}

async function bulkPlay(tracks, play, goQueue) {
    if (!tracks || !tracks.length) return;
    try {
        await api.queueAddBulk(tracks, play);
        if (!play) toast(`Added ${tracks.length} track${tracks.length === 1 ? '' : 's'} to queue`);
        if (goQueue) nav.showTab('queue');
    } catch { /* surfaced */ }
}

// --- Status wiring (replaces pollStatus) ---

const progress = createProgress();

function syncReach(s) {
    const can = reach(s, outputs.get(s.active_output));
    canPause = can.pause;
    $('btn-pp').style.visibility = canPause ? '' : 'hidden';   // Stop is beside it
    applyPlayDisabled();
    if (!can.seek && !$('progress-slider').disabled) { clearTimeout(keySeekTimer); seekActive = false; }
    $('progress-slider').disabled = !can.seek;
}

function onStatus(s) {
    const state = parseInt(s.state) || 0;
    currentState = state;
    updatePlayButton(state);
    syncHostBanners(s, outputs);
    syncReach(s);

    outputs.status(s);
    dspPanel.status(s);
    listeningTest.status(s);
    volume.status(s);
    const at = progress(s);
    updateProgress(at.position, at.length);

    if (s.current_track && state >= 2) {
        updateNowPlaying(s.current_track);
        updateQualityBadge(s.stream_info, s.current_track);
    } else if (state === 0) {
        clearNowPlaying();
    }

    if (s.shuffle_enabled !== undefined && s.shuffle_enabled !== shuffleEnabled) {
        shuffleEnabled = s.shuffle_enabled;
        updateShuffleButton();
    }
    if (s.repeat_mode !== undefined && s.repeat_mode !== repeatMode) {
        repeatMode = s.repeat_mode;
        updateRepeatButton();
    }
    if (!switching && s.active_output !== undefined && s.active_output !== activeOutput) {
        activeOutput = s.active_output;
        updateOutput();
    }
    if (s.volume_match !== undefined &&
        (s.volume_match !== volumeMatch || s.volume_match_baseline !== volumeMatchBaseline)) {
        volumeMatch = s.volume_match;
        volumeMatchBaseline = s.volume_match_baseline;
        updateVolumeMatchUI();
    }

    if (s.queue_length !== undefined) {
        $('queue-count').textContent = s.queue_length ? `(${s.queue_length})` : '';
        const idx = s.track_index ?? -1;
        queueAllows.next = !(idx < 0 || idx >= s.queue_length - 1);
        queueAllows.prev = !(idx <= 0);
        queueAllows.pp = s.queue_length !== 0;
        applyPlayDisabled();
        if ($('queue-view').style.display !== 'none' && store.queueInSync) views.updateQueueHighlight(idx);
    }
}

// --- Banners: Tidal degraded mode + server connection ---

let healthTimer = null;

async function checkHealth() {
    try {
        const h = await api.health();
        if (h.tidal || h.tidal_login === false) {   // false: no Tidal account here, local files work
            hideBanner('health-banner');
            if (healthTimer) { clearInterval(healthTimer); healthTimer = null; }
            return;
        }
        showBanner('health-banner', 'Tidal session is down — browse/search and new downloads unavailable. Sign in again on the server (see its README); retrying automatically.');
        if (!healthTimer) healthTimer = setInterval(checkHealth, 60000);
    } catch { /* server unreachable — the connection banner covers this */ }
}

function onConnection(live) {
    if (live) {
        hideBanner('offline-banner');
        syncHost();   // also after a restart of the server
    } else showBanner('offline-banner', 'Connection to server lost — reconnecting…');
}

// --- Action dispatch table ---

const num = (v) => parseInt(v, 10);

bindActions({
    // navigation
    'tab': (el) => nav.showTab(el.dataset.tab),
    'lib-section': (el) => nav.showLibrarySection(el.dataset.section),
    'disc-section': (el) => nav.showDiscoverSection(el.dataset.section),
    'open-album': (el) => nav.openAlbum(num(el.dataset.id)),
    'open-artist': (el) => nav.openArtist(num(el.dataset.id)),
    'open-playlist': (el) => nav.openPlaylist(el.dataset.id, el.dataset.title || ''),
    'open-mix': (el) => nav.openMix(el.dataset.id, el.dataset.title || ''),
    'open-genre': (el) => nav.openGenre(el.dataset.path, el.dataset.title || ''),
    'open-local': (el) => views.loadLocalFolder(el.dataset.path),
    'back': () => nav.goBack(),
    'toggle-bio': (el) => el.classList.toggle('expanded'),
    'search-page': (el) => views.searchPageNav(el.dataset.key, num(el.dataset.dir)),
    'search-go': () => nav.doSearch(),
    'youtube-resolve': () => views.resolveYouTube(),

    // per-track actions
    'play-track': (el) => api.playTrack(num(el.dataset.id)).catch(() => {}),
    'queue-track': (el) => api.queueAdd(num(el.dataset.id)).catch(() => {}),
    'play-radio': (el) => playRadio(num(el.dataset.id)),
    'toggle-fav': (el) => onToggleFav(el),

    // collections
    'play-album': (el) => api.playAlbum(num(el.dataset.id)).then(() => nav.showTab('queue')).catch(() => {}),
    'album-queue-all': () => bulkPlay(views.viewState.albumView && views.viewState.albumView.tracks, false, false),
    'toggle-fav-album': (el) => { heartPop(el); store.toggleFavoriteAlbum(num(el.dataset.id)); },
    'play-view-tracks': () => bulkPlay(views.viewState.albumView && views.viewState.albumView.tracks, true, true),
    'play-artist-top': () => bulkPlay(views.viewState.artistView && views.viewState.artistView.tracks, true, true),
    'artist-top-add': () => bulkPlay(views.viewState.artistView && views.viewState.artistView.tracks, false, false),
    'artist-top-toggle': () => views.toggleArtistTop(),
    'load-more-albums': () => views.loadMoreArtistAlbums(),
    'load-more-singles': () => views.loadMoreArtistSingles(),
    'fav-play-all': () => views.favoritesAction(true).then(go => { if (go) nav.showTab('queue'); }).catch(() => {}),
    'fav-add-all': () => views.favoritesAction(false).catch(() => {}),
    'local-play': (el) => bulkPlay([views.localTrackAt(num(el.dataset.index))].filter(Boolean), true, false),
    'local-add': (el) => bulkPlay([views.localTrackAt(num(el.dataset.index))].filter(Boolean), false, false),
    'local-play-all': () => bulkPlay(views.allLocalTracks(), true, true),
    'local-add-all': () => bulkPlay(views.allLocalTracks(), false, false),
    'yt-play-all': () => bulkPlay(views.youtubePickedTracks(), true, true),
    'yt-add-all': () => bulkPlay(views.youtubePickedTracks(), false, false),
    'yt-alts': (el) => views.youtubeLoadAlternatives(el),

    // queue (entry_id-addressed)
    // Header button restarts the queue from the top (row 0 as displayed) —
    // resume-current already lives on the transport play button.
    'queue-play-all': () => {
        const first = store.queue[0];
        if (first) api.queuePlay(first.entry_id).catch(() => {});
    },
    'queue-play': (el) => api.queuePlay(num(el.dataset.entry)).catch(() => {}),
    'queue-remove': (el) => api.queueRemove(num(el.dataset.entry)).catch(() => {}),
    'queue-clear': () => api.queueClear().then((res) => {
        if (res.can_undo) toast('Queue cleared', 6000,
            { actionLabel: 'Undo', onAction: () => api.queueUndoClear().catch(() => {}) });
    }).catch(() => {}),

    // transport / chrome
    'skip-to-player': () => $('btn-pp').focus(),
    'play-pause': () => togglePlay(),
    'next': () => api.next().catch(() => {}),
    'prev': () => api.prev().catch(() => {}),
    'stop': (el) => { if (!el.hasAttribute('aria-busy')) busyWhile([el], api.stop()).catch(() => {}); },
    'shuffle': () => store.toggleShuffle().then((msg) => toast(msg)).catch(() => {}),
    'repeat': () => api.setRepeat(['off', 'all', 'one'][(['off', 'all', 'one'].indexOf(repeatMode) + 1) % 3]).catch(() => {}),
    'quality-toggle': () => toggleQuality(),
    // Explicit completion feedback: the listener often can't hear the target
    // output, so the response (not silence) is the confirmation. `responding`
    // comes from the server's own contact with the new output.
    'set-output': (el) => {
        const prev = activeOutput;
        const next = el.dataset.output;
        if (next === prev || switching) return;
        switching = true;
        const label = el.textContent;
        activeOutput = next;   // optimistic
        volume.switched(next);   // the slider still shows the previous output's level
        updateOutput();
        busyWhile([el], api.setOutput(next)).then((res) => {
            switching = false;
            volume.settled();
            toast(res.responding === false
                ? `Output: ${label} — device not responding`
                : `Output: ${label}`);
        }).catch(() => {
            switching = false;
            activeOutput = prev;
            updateOutput();
            volume.restore();
        });
    },
    'vol-match': () => toggleVolumeMatch(),
    'vol-base': (el) => adjustBaseline(num(el.dataset.delta)),
    'sound': () => dspPanel.open(outputs.get(activeOutput)),
    'mute': () => volume.toggleMute(),

    // overlays / now playing
    'art-overlay': (el) => openArtOverlay(el, el.dataset.src, el.dataset.title, el.dataset.artist),
    'np-art': (el) => openArtOverlay(el),
    'art-overlay-close': () => closeArtOverlay(),
    'np-heart': (el) => { if (currentTrack) { heartPop(el); store.toggleFavorite(currentTrack.id); } },
    'np-lyrics': () => openLyrics(),
    'np-radio': () => playRadio(currentTrack && currentTrack.id),
    'lyrics-close': () => closeLyrics(),
    'save-pl-open': () => openSavePl(),
    'save-pl-close': () => closeSavePl(),
    'save-pl-new': () => saveQueueToPlaylist({ name: $('save-pl-name').value.trim() }),
    'save-pl-add': (el) => saveQueueToPlaylist({ playlistId: el.dataset.id }),
}, {
    'yt-pick': (el) => views.youtubePickMatch(num(el.dataset.trackIdx), el.value, el),
});

// --- Init ---

initToast(document.body);
initImageFallback(PH);

store.on('status', onStatus);
store.on('queue', () => {
    if ($('queue-view').style.display !== 'none') views.renderQueue();
});
store.on('favorites', () => { views.syncHearts(); syncNpHeart(); });
store.on('connection', onConnection);
store.start();

// static control wiring (elements that need input/change events, not clicks)
$('searchInput').addEventListener('keydown', (e) => { if (e.key === 'Enter') nav.doSearch(); });
$('youtubeInput').addEventListener('keydown', (e) => { if (e.key === 'Enter') views.resolveYouTube(); });
$('progress-slider').addEventListener('input', (e) => {
    seekActive = true;
    $('progress-pos').textContent = fmtDuration(parseFloat(e.target.value));
});
$('progress-slider').addEventListener('change', (e) => {
    api.seek(parseFloat(e.target.value)).catch(() => {}).finally(() => { seekActive = false; });
});
$('lyrics-overlay').addEventListener('click', (e) => { if (e.target === e.currentTarget) closeLyrics(); });
$('save-pl-overlay').addEventListener('click', (e) => { if (e.target === e.currentTarget) closeSavePl(); });
$('save-pl-name').addEventListener('keydown', (e) => {
    if (e.key === 'Enter') saveQueueToPlaylist({ name: e.target.value.trim() });
});
document.querySelector('main').addEventListener('scroll', nav.onMainScroll);
document.addEventListener('keydown', (e) => {
    if (document.querySelector('dialog[open]')) return;   // the dialog has the keys
    if (e.key === 'Escape') { closeLyrics(); closeArtOverlay(); closeSavePl(); return; }

    // Global transport shortcuts: Space play/pause, ←/→ seek ±10 s,
    // Shift+←/→ previous/next track. Never while typing in an input, and
    // never when a focused control consumes the key natively (sliders take
    // plain arrows; buttons and role=button elements take Space/Enter).
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const t = e.target instanceof Element ? e.target : null;
    if (t && t.closest('input, textarea, select, [contenteditable]')) return;

    if (e.key === ' ') {
        if (t && t.closest('button, a, [role="button"]')) return;
        e.preventDefault();
        togglePlay();
    } else if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
        const fwd = e.key === 'ArrowRight';
        e.preventDefault();
        if (e.shiftKey) {
            const btn = $(fwd ? 'btn-next' : 'btn-prev');
            if (!btn.disabled) (fwd ? api.next() : api.prev()).catch(() => {});
        } else {
            keySeek(fwd ? 10 : -10);
        }
    }
});

checkHealth();
quality.load();
outputs.load();
nav.restoreUiState();
