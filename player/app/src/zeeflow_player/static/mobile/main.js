// SPDX-License-Identifier: MIT
/* ============================================================
   ZeeFlow Player — Mobile remote (ES module). The DOM
   shell is mobile-specific; API access, formatting, and player
   state come from the shared core. No polling — the store
   pushes SSE status events and queue updates.

   Invariant: this shell must NEVER write server-side UI state
   (/api/ui-state is desktop-only) — it would disturb the
   desktop's restored view.
   ============================================================ */

import * as api from '../core/api.js';
import { store } from '../core/player-store.js';
import * as yt from '../core/youtube.js';
import { esc, img, PH, fmtDuration, qualityBadge, albumVersionLabel,
         albumBadges, parseWimpLinks, parseTidalUrl, streamInfoText,
         isHires, savedToPlaylistText } from '../core/format.js';
import { bindActions, initToast, toast, initImageFallback, busyWhile } from '../core/dom.js';
import { createProgress } from '../core/progress.js';
import { createQuality } from '../core/quality.js';
import { initDspPanel } from '../core/dsp-panel.js';
import { initListeningTest } from '../core/listening-test.js';
import { initVolumeSlider } from '../core/volume-slider.js';
import { showBanner, hideBanner } from '../core/banner.js';
import { syncHostBanners, checkHost, createOutputs } from '../core/host.js';
import { reach } from '../core/preload.js';
import { initArtSwipe, initArtViewer, initSheetDrag } from './gestures.js';

const $ = (id) => document.getElementById(id);

const PRIMARY = ['search', 'library', 'discover', 'local', 'queue'];
const ALL_SCREENS = ['search', 'library', 'discover', 'local', 'queue', 'youtube', 'detail'];

let currentScreen = 'search';
let currentTrack = null;

api.setErrorHandler((err) => {
    const msg = err.name === 'TimeoutError' ? 'Request timed out'
        : err.name === 'ApiError' ? err.message
        : 'Server unreachable';
    toast(msg);
    console.error('API error:', err);
});

const qBadge = (t) => qualityBadge(t, 'q-badge');

// What the queue alone allows.
const queueAllows = { next: false, prev: false };

function applyPlayDisabled() {
    $('np-next').disabled = !queueAllows.next;
    $('np-prev').disabled = !queueAllows.prev;
}

// ---------- screen navigation ----------

function showScreen(name, keepStack) {
    currentScreen = name;
    ALL_SCREENS.forEach(s => { $('screen-' + s).hidden = (s !== name); });
    if (name !== 'detail') abandonDetailLoad();
    if (!keepStack && name !== 'detail') detailStack = [];

    // tab highlight: primary tabs only; detail/youtube highlight their origin
    let active = name;
    if (name === 'detail') active = detailOrigin;
    if (active === 'youtube') active = 'search';
    document.querySelectorAll('.tab').forEach(b => b.classList.toggle('active', b.dataset.screen === active));

    if (PRIMARY.includes(name)) localStorage.setItem('m_tab', name);

    // lazy loads
    if (name === 'library' && !libInit) { libInit = true; showLibrarySection('tracks'); }
    else if (name === 'library' && libSection === 'playlists' && !plLoaded) loadLibPlaylists();   // stale after a queue save
    if (name === 'discover' && !discInit) { discInit = true; showDiscoverSection('mixes'); }
    if (name === 'local' && !localLoaded) loadLocalFolder('');
    if (name === 'queue') renderQueue();
}

// ---------- detail (drill-down) stack ----------

let detailStack = [];   // [{type, data, title}]
let detailOrigin = 'search';
let navCtrl = null;
let detailLoading = false;   // the detail screen shows a load (or its failure), not the top of the stack

function newNavSignal() {
    if (navCtrl) navCtrl.abort();
    navCtrl = new AbortController();
    return navCtrl.signal;
}

/* Leaving the detail screen drops what it was still loading: its answer must not bring the
   user back. Returns whether there was a load. */
function abandonDetailLoad() {
    if (!detailLoading) return false;
    detailLoading = false;
    navCtrl.abort();
    return true;
}

/* The end of a load. One that was abandoned throws, into its caller's catch: a signal does not
   stop an answer that is already in. */
function pushDetail(entry, signal) {
    signal.throwIfAborted();
    detailLoading = false;
    if (currentScreen !== 'detail') detailOrigin = currentScreen;
    detailStack.push(entry);
    renderDetail(entry);
    showScreen('detail', true);
    $('screen-detail').scrollTop = 0;
}

function detailBack() {
    if (navCtrl) navCtrl.abort();   // the load, or a loaded album's review and similar albums
    if (!abandonDetailLoad()) detailStack.pop();   // a load is not on the stack yet
    if (detailStack.length) {
        renderDetail(detailStack[detailStack.length - 1]);
        $('screen-detail').scrollTop = 0;
    } else {
        showScreen(detailOrigin);
    }
}

function renderDetail(entry) {
    $('detail-title').textContent = entry.title || '';
    const c = $('detail-content');
    if (entry.type === 'album') renderAlbumDetail(entry.data, c);
    else if (entry.type === 'artist') renderArtistDetail(entry.data, c);
    else if (entry.type === 'tracklist') renderTrackCollection(entry.data, c);
    else if (entry.type === 'categories') renderCategories(entry.data, c);
}

function loadingDetail(title) {
    $('detail-title').textContent = title || 'Loading…';
    $('detail-content').innerHTML = '<div class="empty-state">Loading…</div>';
    if (currentScreen !== 'detail') detailOrigin = currentScreen;
    showScreen('detail', true);
    detailLoading = true;
    return newNavSignal();
}

function detailFail(msg) {
    $('detail-content').innerHTML = `<div class="empty-state no-spinner">${esc(msg)}</div>`;
}

// ---------- search ----------

async function doSearch() {
    const q = $('searchInput').value.trim();
    if (!q) return;
    const link = parseTidalUrl(q);
    if (link) {
        if (link.type === 'playlist') return openPlaylist(link.id, '');
        if (link.type === 'mix') return openMix(link.id, '');
        if (link.type === 'album') return openAlbum(link.id);
        if (link.type === 'artist') return openArtist(link.id);
        if (link.type === 'track') return api.playTrack(link.id).then(openNowPlaying).catch(() => {});
    }
    const view = $('search-results');
    view.innerHTML = '<div class="empty-state">Searching…</div>';
    const signal = newNavSignal();
    try {
        const data = await api.search(q, { signal });
        renderSearchResults(data);
    } catch (e) {
        if (signal.aborted) return;
        view.innerHTML = '<div class="empty-state no-spinner">Search failed</div>';
    }
}

function renderSearchResults(r) {
    const view = $('search-results');
    let html = '';
    if (r.artists && r.artists.length) {
        html += '<div class="section-title">Artists</div><div class="grid">';
        for (const a of r.artists) html += artistCard(a);
        html += '</div>';
    }
    if (r.albums && r.albums.length) {
        html += '<div class="section-title">Albums</div><div class="grid">';
        for (const a of r.albums) html += albumCard(a);
        html += '</div>';
    }
    if (r.playlists && r.playlists.length) {
        html += '<div class="section-title">Playlists</div><div class="grid">';
        for (const p of r.playlists) html += playlistCard(p);
        html += '</div>';
    }
    if (r.tracks && r.tracks.length) {
        html += '<div class="section-title">Tracks</div>' + renderTrackList(r.tracks);
    }
    view.innerHTML = html || '<div class="empty-state no-spinner">No results</div>';
}

// ---------- card builders ----------

function artistCard(a) {
    return `<div class="card card--circle" role="button" tabindex="0" data-action="open-artist" data-id="${a.id}">
        <img src="${img(a.image)}" loading="lazy" alt="">
        <div class="card-name">${esc(a.name)}</div></div>`;
}

function albumCard(a, subOverride) {
    const sub = subOverride !== undefined ? subOverride : esc(a.artist || '');
    const badges = albumBadges(a);
    return `<div class="card" role="button" tabindex="0" data-action="open-album" data-id="${a.id}">
        <div class="card-art">
            <img src="${img(a.album_art)}" loading="lazy" alt="">
            ${badges ? `<div class="art-badges">${badges}</div>` : ''}
        </div>
        <div class="card-name">${esc(a.name)}${albumVersionLabel(a.version)}</div>
        <div class="card-sub">${sub}</div></div>`;
}

function playlistCard(p) {
    return `<div class="card" role="button" tabindex="0" data-action="open-playlist" data-id="${esc(String(p.id))}" data-title="${esc(p.name)}">
        <img src="${img(p.image)}" loading="lazy" alt="">
        <div class="card-name">${esc(p.name)}</div>
        <div class="card-sub">${esc(p.creator || (p.num_tracks ? p.num_tracks + ' tracks' : ''))}</div></div>`;
}

function mixCard(m) {
    return `<div class="card" role="button" tabindex="0" data-action="open-mix" data-id="${esc(String(m.id))}" data-title="${esc(m.title)}">
        <img src="${img(m.image)}" loading="lazy" alt="">
        <div class="card-name">${esc(m.title)}</div>
        <div class="card-sub">${esc(m.sub_title || '')}</div></div>`;
}

function genreCard(g) {
    return `<div class="card" role="button" tabindex="0" data-action="open-genre" data-path="${esc(g.path || g.api_path)}" data-title="${esc(g.title)}">
        <img src="${img(g.image)}" loading="lazy" alt="">
        <div class="card-name">${esc(g.title)}</div></div>`;
}

function renderBrowseCard(item) {
    const im = item.album_art || item.image || '';
    const name = item.name || item.title || '';
    const sub = item.artist || item.creator || item.sub_title || item.description || '';
    if (item.type === 'artist') return artistCard({ id: item.id, name, image: im });
    if (item.type === 'album' || (item.type === 'track' && item.album_id))
        return albumCard({ id: item.type === 'track' ? item.album_id : item.id, name, album_art: im, version: item.version }, esc(sub));
    if (item.type === 'playlist') return playlistCard({ id: item.id, name, image: im, creator: sub });
    if (item.type === 'mix') return mixCard({ id: item.id, title: name, image: im, sub_title: sub });
    return `<div class="card"><img src="${img(im)}" loading="lazy" alt=""><div class="card-name">${esc(name)}</div><div class="card-sub">${esc(sub)}</div></div>`;
}

// ---------- track list (tap row = play, + = queue, heart = fav) ----------

function renderTrackList(tracks) {
    let html = '<div class="track-list">';
    for (const t of tracks) {
        const fav = store.isFav(t.id);
        html += `<div class="track-row${t.unavailable ? ' unavailable' : ''}"${t.unavailable ? ' aria-disabled="true"' : ''}>
            <div class="track-tap" role="button" tabindex="0" data-action="play-track" data-id="${t.id}"${t.unavailable ? ' aria-disabled="true"' : ''}>
                <img class="track-art" src="${img(t.album_art)}" loading="lazy" alt="">
                <div class="track-main">
                    <div class="track-name">${esc(t.name)}${albumVersionLabel(t.version)}${qBadge(t)}</div>
                    <div class="track-sub">${esc(t.artist)}${t.album ? ' · ' + esc(t.album) : ''}</div>
                </div>
            </div>
            <button class="row-btn fav${fav ? ' favorited' : ''}" data-action="toggle-fav" data-id="${t.id}" aria-label="Favorite"><span class="icon ${fav ? 'icon-heart-filled' : 'icon-heart'}"></span></button>
            <button class="row-btn" data-action="queue-track" data-id="${t.id}" aria-label="Add to queue"><span class="icon icon-plus"></span></button>
        </div>`;
    }
    return html + '</div>';
}

function syncHeartButtons(selector, isFav) {
    document.querySelectorAll(selector).forEach(btn => {
        const fav = isFav(parseInt(btn.dataset.id, 10));
        btn.classList.toggle('favorited', fav);
        const icon = btn.querySelector('.icon');
        if (icon) icon.className = `icon ${fav ? 'icon-heart-filled' : 'icon-heart'}`;
    });
}

function syncHearts() {
    syncHeartButtons('[data-action="toggle-fav"]', (id) => store.isFav(id));
    syncHeartButtons('[data-action="toggle-fav-album"]', (id) => store.isFavAlbum(id));
    syncNpHeart();
}

// ---------- album detail ----------

async function openAlbum(id) {
    const signal = loadingDetail('Album');
    try {
        const data = await api.album(id, { signal });
        pushDetail({ type: 'album', data, title: data.album.name }, signal);
        loadAlbumExtras(id, signal);
    } catch (e) {
        if (!signal.aborted) detailFail('Failed to load album');
    }
}

function renderAlbumDetail(data, c) {
    const a = data.album;
    const albFav = store.isFavAlbum(a.id);
    const meta = [];
    if (a.year) meta.push(a.year);
    if (a.num_tracks) meta.push(a.num_tracks + ' tracks');
    let html = `<div class="detail-hero">
        <img src="${img(a.album_art)}" alt="">
        <h2>${esc(a.name)}${albumVersionLabel(a.version)}</h2>
        <div class="detail-sub">${a.artist_id ? `<a class="link" href="#" data-action="open-artist" data-id="${a.artist_id}">${esc(a.artist)}</a>` : esc(a.artist)}</div>
        ${meta.length ? `<div class="detail-meta">${esc(meta.join(' · '))}</div>` : ''}
        ${albumBadges(a) ? `<div class="header-badges">${albumBadges(a)}</div>` : ''}
        <button class="btn-primary" data-action="play-album" data-id="${a.id}"><span class="icon icon-play"></span> Play Album</button>
        <div class="btn-row hero-actions">
            <button class="btn-secondary" data-action="album-queue-all"><span class="icon icon-plus"></span> Queue All</button>
            <button class="btn-secondary album-fav${albFav ? ' favorited' : ''}" data-action="toggle-fav-album" data-id="${a.id}"><span class="icon ${albFav ? 'icon-heart-filled' : 'icon-heart'}"></span> Favorite</button>
        </div>
    </div>`;
    html += renderTrackList(data.tracks);
    html += '<div id="album-extras"></div>';
    c.innerHTML = html;
}

async function loadAlbumExtras(id, signal) {
    const [rev, sim] = await Promise.allSettled([
        api.albumReview(id, { signal }), api.albumSimilar(id, { signal })]);
    if (signal.aborted) return;   // the box on the page is another album's now
    const box = $('album-extras');
    if (!box) return;
    const review = rev.status === 'fulfilled' ? rev.value.review : null;
    const albums = sim.status === 'fulfilled' ? sim.value.albums || [] : [];
    let html = '';
    if (review) html += `<div class="section-title">Review</div><div class="review">${parseWimpLinks(review, 'link')}</div>`;
    if (albums.length) {
        html += '<div class="section-title">Similar Albums</div><div class="grid">';
        for (const sa of albums) html += albumCard(sa);
        html += '</div>';
    }
    box.innerHTML = html;
}

// ---------- artist detail ----------

async function openArtist(id) {
    const signal = loadingDetail('Artist');
    try {
        const [info, tracks, albums, singles, similar] = await Promise.allSettled([
            api.artist(id, { signal }),
            api.artistTopTracks(id, 10, 0, { signal }),
            api.artistAlbums(id, 50, 0, { signal }),
            api.artistSingles(id, 50, 0, { signal }),
            api.artistSimilar(id, { signal }),
        ]);
        if (info.status === 'rejected') throw info.reason;
        const val = (r, key) => r.status === 'fulfilled' ? (r.value[key] || []) : [];
        const data = {
            info: info.value, tracks: val(tracks, 'tracks'),
            albums: val(albums, 'albums'), albumsMore: val(albums, 'albums').length >= 50,
            singles: val(singles, 'albums'), singlesMore: val(singles, 'albums').length >= 50,
            similar: val(similar, 'artists'),
        };
        pushDetail({ type: 'artist', data, title: info.value.name }, signal);
    } catch (e) {
        if (!signal.aborted) detailFail('Failed to load artist');
    }
}

function renderArtistDetail(data, c) {
    const a = data.info;
    let html = `<div class="detail-hero artist">
        <img src="${img(a.image)}" alt="">
        <h2>${esc(a.name)}</h2>`;
    if (data.tracks.length) html += `<button class="btn-primary" data-action="play-detail-tracks"><span class="icon icon-play"></span> Play Top Tracks</button>`;
    html += `</div>`;
    if (a.bio) html += `<p class="bio clamped" role="button" tabindex="0" data-action="toggle-clamp">${parseWimpLinks(a.bio, 'link')}</p>`;
    if (data.tracks.length) {
        const canExpand = data.topExpanded || data.tracks.length >= 10;
        html += `<div class="section-title">Top Tracks${data.topExpanded ? ` (${data.tracks.length})` : ''}</div>`;
        html += renderTrackList(data.tracks);
        html += `<div class="top-tracks-actions">
            <button class="btn-load-more" data-action="artist-top-add">+ Queue all</button>
            ${canExpand ? `<button class="btn-load-more" id="ar-top-toggle" data-action="artist-top-toggle">${data.topExpanded ? 'Show top 10' : 'Show all'}</button>` : ''}
        </div>`;
    }
    if (data.albums.length) {
        html += '<div class="section-title">Albums</div><div class="grid" id="ar-albums">';
        for (const al of data.albums) html += albumCard(al, al.year ? String(al.year) : '');
        html += '</div>';
        if (data.albumsMore) html += '<button class="btn-load-more" id="ar-albums-more" data-action="load-more-artist" data-kind="albums">Load more albums</button>';
    }
    if (data.singles.length) {
        html += '<div class="section-title">EPs &amp; Singles</div><div class="grid" id="ar-singles">';
        for (const al of data.singles) html += albumCard(al, al.year ? String(al.year) : '');
        html += '</div>';
        if (data.singlesMore) html += '<button class="btn-load-more" id="ar-singles-more" data-action="load-more-artist" data-kind="singles">Load more</button>';
    }
    if (data.similar.length) {
        html += '<div class="section-title">Similar Artists</div><div class="grid">';
        for (const sa of data.similar) html += artistCard(sa);
        html += '</div>';
    }
    c.innerHTML = html;
}

function currentDetailTracks() {
    const top = detailStack[detailStack.length - 1];
    return (top && top.data && top.data.tracks) || [];
}

/* Top Tracks expand/collapse — full list fetched once (paged + deduped in
   core/api.js), cached on the detail entry; d.tracks always holds what is
   displayed so Play Top Tracks / + Queue all act on what the user sees. */
async function toggleArtistTop() {
    const top = detailStack[detailStack.length - 1];
    if (!top || top.type !== 'artist') return;
    const d = top.data;
    if (d.topExpanded) {
        d.topExpanded = false;
        d.tracks = d.tracksAll.slice(0, 10);
        renderDetail(top);
        return;
    }
    if (!d.tracksAll) {
        const btn = $('ar-top-toggle');
        if (btn) { btn.textContent = 'Loading…'; btn.disabled = true; }
        try {
            d.tracksAll = await api.artistTopTracksAll(d.info.id);
        } catch {
            if (btn) { btn.textContent = 'Show all'; btn.disabled = false; }
            return;
        }
    }
    d.topExpanded = true;
    d.tracks = d.tracksAll;
    renderDetail(top);
}

async function loadMoreArtist(kind) {
    const top = detailStack[detailStack.length - 1];
    if (!top || top.type !== 'artist') return;
    const d = top.data;
    const btn = $(`ar-${kind}-more`);
    if (btn) btn.textContent = 'Loading…';
    try {
        const fetcher = kind === 'albums' ? api.artistAlbums : api.artistSingles;
        const data = await fetcher(d.info.id, 50, d[kind].length);
        const items = data.albums || [];
        d[kind] = d[kind].concat(items);
        d[kind + 'More'] = items.length >= 50;
        const grid = $(kind === 'albums' ? 'ar-albums' : 'ar-singles');
        if (grid) for (const al of items) grid.insertAdjacentHTML('beforeend', albumCard(al, al.year ? String(al.year) : ''));
        if (btn) {
            if (!d[kind + 'More']) btn.remove();
            else btn.textContent = kind === 'albums' ? 'Load more albums' : 'Load more';
        }
    } catch {
        if (btn) btn.textContent = 'Load more';
    }
}

// ---------- playlist / mix / genre ----------

async function openPlaylist(id, title) {
    const signal = loadingDetail(title || 'Playlist');
    try {
        const data = await api.playlistTracks(id, { signal });
        pushDetail({ type: 'tracklist', title: data.name || title, data: {
            name: data.name || title, sub: data.description || '',
            art: data.image || (data.tracks[0] && data.tracks[0].album_art), tracks: data.tracks } }, signal);
    } catch (e) {
        if (!signal.aborted) detailFail('Failed to load playlist');
    }
}

async function openMix(id, title) {
    const signal = loadingDetail(title || 'Mix');
    try {
        const data = await api.mixTracks(id, { signal });
        pushDetail({ type: 'tracklist', title: data.title || title, data: {
            name: data.title || title, sub: data.sub_title || '',
            art: data.image || (data.tracks[0] && data.tracks[0].album_art), tracks: data.tracks } }, signal);
    } catch (e) {
        if (!signal.aborted) detailFail('Failed to load mix');
    }
}

function renderTrackCollection(data, c) {
    let html = `<div class="detail-hero">
        ${data.art ? `<img src="${img(data.art)}" alt="">` : ''}
        <h2>${esc(data.name)}</h2>
        ${data.sub ? `<div class="detail-sub">${esc(data.sub)}</div>` : ''}
        <div class="detail-meta">${data.tracks.length} tracks</div>
        <button class="btn-primary" data-action="play-detail-tracks"><span class="icon icon-play"></span> Play All</button>
    </div>`;
    html += renderTrackList(data.tracks);
    c.innerHTML = html;
}

async function openGenre(path, title) {
    const signal = loadingDetail(title || 'Genre');
    try {
        const data = await api.genreContent(path, { signal });
        pushDetail({ type: 'categories', title: data.title || title, data }, signal);
    } catch (e) {
        if (!signal.aborted) detailFail('Failed to load genre');
    }
}

function renderCategories(data, c) {
    if (!data.categories || !data.categories.length) {
        c.innerHTML = '<div class="empty-state no-spinner">No content</div>';
        return;
    }
    let html = '';
    for (const cat of data.categories) {
        html += `<div class="section-title">${esc(cat.title)}</div><div class="grid">`;
        for (const item of cat.items) html += renderBrowseCard(item);
        html += '</div>';
    }
    c.innerHTML = html;
}

// ---------- library ----------

let libInit = false, libSection = 'tracks';
let favLoaded = false, favTracks = [], favOffset = 0, favMore = true, favLoading = false;
const favSeenIds = new Set();
let albLoaded = false, libAlbums = [], albOffset = 0, albMore = true, albLoading = false;
let artLoaded = false, libArtists = [], artOffset = 0, artMore = true, artLoading = false;
let plLoaded = false;
const PAGE = 50;

function showLibrarySection(section) {
    libSection = section;
    document.querySelectorAll('#library-seg .seg').forEach(b => b.classList.toggle('active', b.dataset.section === section));
    ['tracks', 'albums', 'artists', 'playlists'].forEach(s => { $('lib-' + s).hidden = (s !== section); });
    if (section === 'tracks' && !favLoaded) loadFavorites();
    if (section === 'albums' && !albLoaded) loadLibAlbums();
    if (section === 'artists' && !artLoaded) loadLibArtists();
    if (section === 'playlists' && !plLoaded) loadLibPlaylists();
}

async function loadFavorites() {
    if (favLoading || !favMore) return;
    favLoading = true;
    const view = $('lib-tracks');
    if (!favLoaded) view.innerHTML = '<div class="empty-state">Loading favorites…</div>';
    try {
        const data = await api.favorites(PAGE, favOffset);
        // Same dedup as desktop: offset indexes Tidal's unfiltered list, so
        // pages overlap after server-side availability filtering.
        const fresh = data.tracks.filter(t => !favSeenIds.has(t.id));
        for (const t of fresh) favSeenIds.add(t.id);
        favTracks = favTracks.concat(fresh);
        favOffset += data.tracks.length;
        favMore = data.tracks.length > 0;
        favLoaded = true;
        let html = `<div class="section-header"><div class="section-title">Favorite Tracks (${favTracks.length})</div></div>`;
        html += `<div class="btn-row" style="justify-content:flex-start;margin-bottom:14px"><button class="btn-secondary" data-action="fav-play-all"><span class="icon icon-play"></span> Play All</button><button class="btn-secondary" data-action="fav-add-all"><span class="icon icon-plus"></span> Add All</button></div>`;
        html += renderTrackList(favTracks);
        if (favMore) html += '<div class="empty-state" id="fav-sentinel" style="min-height:60px"></div>';
        view.innerHTML = html;
    } catch {
        view.innerHTML = '<div class="empty-state no-spinner">Failed to load favorites</div>';
    } finally {
        favLoading = false;
    }
}

async function favoritesAction(play) {
    try {
        const data = await api.favoritesAll();
        const tracks = data.tracks || [];
        if (!tracks.length) return;
        await playCollection(tracks, play);
        if (!play) toast(`Added ${tracks.length} tracks`);
    } catch { /* surfaced */ }
}

async function loadLibAlbums() {
    if (albLoading || !albMore) return;
    albLoading = true;
    const view = $('lib-albums');
    if (!albLoaded) view.innerHTML = '<div class="empty-state">Loading albums…</div>';
    try {
        const data = await api.favoriteAlbums(PAGE, albOffset);
        libAlbums = libAlbums.concat(data.albums);
        albOffset += data.albums.length;
        albMore = data.albums.length >= PAGE;
        albLoaded = true;
        let html = `<div class="section-title">Favorite Albums (${libAlbums.length})</div><div class="grid">`;
        for (const a of libAlbums) html += albumCard(a);
        html += '</div>';
        if (albMore) html += '<div class="empty-state" id="alb-sentinel" style="min-height:60px"></div>';
        view.innerHTML = html;
    } catch {
        view.innerHTML = '<div class="empty-state no-spinner">Failed to load albums</div>';
    } finally {
        albLoading = false;
    }
}

async function loadLibArtists() {
    if (artLoading || !artMore) return;
    artLoading = true;
    const view = $('lib-artists');
    if (!artLoaded) view.innerHTML = '<div class="empty-state">Loading artists…</div>';
    try {
        const data = await api.favoriteArtists(PAGE, artOffset);
        libArtists = libArtists.concat(data.artists);
        artOffset += data.artists.length;
        artMore = data.artists.length >= PAGE;
        artLoaded = true;
        let html = `<div class="section-title">Favorite Artists (${libArtists.length})</div><div class="grid">`;
        for (const a of libArtists) html += artistCard(a);
        html += '</div>';
        if (artMore) html += '<div class="empty-state" id="art-sentinel" style="min-height:60px"></div>';
        view.innerHTML = html;
    } catch {
        view.innerHTML = '<div class="empty-state no-spinner">Failed to load artists</div>';
    } finally {
        artLoading = false;
    }
}

async function loadLibPlaylists() {
    const view = $('lib-playlists');
    view.innerHTML = '<div class="empty-state">Loading playlists…</div>';
    const [own, foll] = await Promise.allSettled([api.playlists(), api.playlistsFollowed()]);
    if (own.status === 'rejected' && foll.status === 'rejected') {
        view.innerHTML = '<div class="empty-state no-spinner">Failed to load playlists</div>';
        return;
    }
    plLoaded = true;
    const o = own.status === 'fulfilled' ? own.value.playlists || [] : [];
    const f = foll.status === 'fulfilled' ? foll.value.playlists || [] : [];
    if (!o.length && !f.length) { view.innerHTML = '<div class="empty-state no-spinner">No playlists yet</div>'; return; }
    let html = '';
    if (o.length) { html += `<div class="section-title">Your Playlists (${o.length})</div><div class="grid">`; for (const p of o) html += playlistCard(p); html += '</div>'; }
    if (f.length) { html += `<div class="section-title">Followed (${f.length})</div><div class="grid">`; for (const p of f) html += playlistCard(p); html += '</div>'; }
    view.innerHTML = html;
}

function onLibraryScroll() {
    const near = id => { const s = $(id); return s && s.getBoundingClientRect().top < window.innerHeight + 300; };
    if (libSection === 'tracks' && favMore && !favLoading && favLoaded && near('fav-sentinel')) loadFavorites();
    if (libSection === 'albums' && albMore && !albLoading && albLoaded && near('alb-sentinel')) loadLibAlbums();
    if (libSection === 'artists' && artMore && !artLoading && artLoaded && near('art-sentinel')) loadLibArtists();
}

// ---------- discover ----------

let discInit = false;
let mixesLoaded = false, browseLoaded = false, genresLoaded = false;

function showDiscoverSection(section) {
    document.querySelectorAll('#discover-seg .seg').forEach(b => b.classList.toggle('active', b.dataset.section === section));
    ['mixes', 'browse', 'genres'].forEach(s => { $('disc-' + s).hidden = (s !== section); });
    if (section === 'mixes' && !mixesLoaded) loadMixes();
    if (section === 'browse' && !browseLoaded) loadBrowse();
    if (section === 'genres' && !genresLoaded) loadGenres();
}

async function loadMixes() {
    const view = $('disc-mixes');
    view.innerHTML = '<div class="empty-state">Loading mixes…</div>';
    try {
        const data = await api.mixes();
        mixesLoaded = true;
        let html = '<div class="section-title">Your Mixes</div><div class="grid">';
        for (const m of data.mixes) html += mixCard(m);
        view.innerHTML = html + '</div>';
    } catch { view.innerHTML = '<div class="empty-state no-spinner">Failed to load mixes</div>'; }
}

async function loadBrowse() {
    const view = $('disc-browse');
    view.innerHTML = '<div class="empty-state">Loading…</div>';
    try {
        const data = await api.browseHome();
        browseLoaded = true;
        if (!data.categories || !data.categories.length) { view.innerHTML = '<div class="empty-state no-spinner">Nothing to browse</div>'; return; }
        let html = '';
        for (const cat of data.categories) { html += `<div class="section-title">${esc(cat.title)}</div><div class="grid">`; for (const item of cat.items) html += renderBrowseCard(item); html += '</div>'; }
        view.innerHTML = html;
    } catch { view.innerHTML = '<div class="empty-state no-spinner">Failed to load browse</div>'; }
}

async function loadGenres() {
    const view = $('disc-genres');
    view.innerHTML = '<div class="empty-state">Loading genres…</div>';
    try {
        const data = await api.genres();
        genresLoaded = true;
        if (!data.genres || !data.genres.length) { view.innerHTML = '<div class="empty-state no-spinner">No genres</div>'; return; }
        let html = '<div class="grid">';
        for (const g of data.genres) html += genreCard(g);
        view.innerHTML = html + '</div>';
    } catch { view.innerHTML = '<div class="empty-state no-spinner">Failed to load genres</div>'; }
}

// ---------- local music ----------

let localLoaded = false, localTracks = [];

async function loadLocalFolder(path) {
    localLoaded = true;
    const c = $('local-content');
    c.innerHTML = '<div class="empty-state">Loading…</div>';
    renderBreadcrumb(path);
    try {
        const data = await api.localBrowse(path);
        localTracks = data.tracks || [];
        let html = '';
        if (localTracks.length) {
            html += `<div class="btn-row" style="justify-content:flex-start;margin-bottom:14px"><button class="btn-secondary" data-action="local-play-all"><span class="icon icon-play"></span> Play All</button><button class="btn-secondary" data-action="local-add-all"><span class="icon icon-plus"></span> Add All</button></div>`;
            html += '<div class="track-list">';
            for (let i = 0; i < localTracks.length; i++) {
                const t = localTracks[i];
                html += `<div class="track-row">
                    <div class="track-tap" role="button" tabindex="0" data-action="local-play" data-index="${i}">
                        <div class="track-art-icon"><span class="icon icon-lyrics"></span>${t.album_art ? `<img src="${esc(t.album_art)}" alt="" loading="lazy" data-fbk="hide">` : ''}</div>
                        <div class="track-main"><div class="track-name">${esc(t.name)}</div><div class="track-sub">${esc(t.artist)}${t.album ? ' · ' + esc(t.album) : ''}</div></div>
                    </div>
                    <button class="row-btn" data-action="local-add" data-index="${i}" aria-label="Add"><span class="icon icon-plus"></span></button>
                </div>`;
            }
            html += '</div>';
        }
        if (data.folders && data.folders.length) {
            if (localTracks.length) html += '<div class="section-title">Folders</div>';
            html += '<div class="grid">';
            for (const f of data.folders) {
                html += `<div class="card" role="button" tabindex="0" data-action="open-local" data-path="${esc(f.path)}">
                    <div class="card-ph"><span class="icon icon-folder"></span>${f.art ? `<img src="${esc(f.art)}" alt="" loading="lazy" data-fbk="hide">` : ''}</div>
                    <div class="card-name">${esc(f.name)}</div></div>`;
            }
            html += '</div>';
        }
        c.innerHTML = html || '<div class="empty-state no-spinner">Empty folder</div>';
        $('screen-local').scrollTop = 0;
    } catch {
        c.innerHTML = '<div class="empty-state no-spinner">Failed to load folder</div>';
    }
}

function renderBreadcrumb(path) {
    let html = `<span class="crumb" role="button" tabindex="0" data-action="open-local" data-path="">Music</span>`;
    if (path) {
        const parts = path.split('/');
        for (let i = 0; i < parts.length; i++) {
            const sub = parts.slice(0, i + 1).join('/');
            html += `<span class="crumb-sep">/</span><span class="crumb" role="button" tabindex="0" data-action="open-local" data-path="${esc(sub)}">${esc(parts[i])}</span>`;
        }
    }
    $('local-breadcrumb').innerHTML = html;
}

// ---------- youtube ----------

async function resolveYouTube() {
    const url = $('youtubeInput').value.trim();
    const c = $('youtube-content');
    if (!url) return;
    c.innerHTML = '<div class="empty-state">Matching tracks on Tidal…</div>';
    try {
        const status = await yt.resolve(url);
        if (status === 'stale') return;   // a newer lookup owns the view
        if (status === 'empty') {
            const note = yt.limitNote(yt.emptyResult());
            c.innerHTML = `<div class="empty-state no-spinner">No matches found${note ? '. ' + esc(note) : ''}</div>`;
            return;
        }
        renderYouTube();
    } catch (e) {
        c.innerHTML = `<div class="empty-state no-spinner">Lookup failed: ${esc(e.message || 'error')}</div>`;
    }
}

function ytPickerHtml(t, i) {
    return `<select class="yt-picker" data-action-change="yt-pick" data-track-idx="${i}" aria-label="Choose match">${t.matches.map((m, j) => `<option value="${j}"${j === t.picked ? ' selected' : ''}>${esc(m.artist + ' — ' + m.name)}</option>`).join('')}</select>`;
}

function ytRowHtml(t, i) {
    const p = t.matches[t.picked];
    const ctl = yt.rowControl(t);
    const altsBtn = ctl === 'button'
        ? `<button class="row-btn" data-action="yt-alts" data-track-idx="${i}" aria-label="Choose another match"${t.alts === 'loading' ? ' disabled' : ''}><span class="icon icon-chevron-down"></span></button>`
        : '';
    return `<div class="yt-row">
        <div class="yt-src"><b>YouTube</b> ${esc(t.youtube_title)}</div>
        <div class="yt-match">
            <img src="${img(p.album_art)}" alt="">
            <div class="yt-match-info"><div class="track-name">${esc(p.name)}</div><div class="track-sub">${esc(p.artist)} — ${esc(p.album)}</div></div>
            ${altsBtn}
            <button class="row-btn" data-action="play-track" data-id="${p.id}" aria-label="Play"><span class="icon icon-play"></span></button>
        </div>
        ${ctl === 'select' ? ytPickerHtml(t, i) : ''}
    </div>`;
}

function renderYouTube() {
    const c = $('youtube-content');
    const r = yt.result();
    if (!r) return;
    const note = yt.limitNote(r);
    let html = `<div class="section-header"><div class="section-title">${esc(r.title)} · ${r.tracks.length} matched${note ? ' · ' + esc(note) : ''}</div></div>`;
    html += `<div class="btn-row" style="justify-content:flex-start;margin-bottom:14px"><button class="btn-secondary" data-action="yt-play-all"><span class="icon icon-play"></span> Play All</button><button class="btn-secondary" data-action="yt-add-all"><span class="icon icon-plus"></span> Add All</button></div>`;
    for (let i = 0; i < r.tracks.length; i++) html += ytRowHtml(r.tracks[i], i);
    c.innerHTML = html;
}

/** Tap on a row's alternatives button: fetch on demand, then swap that row's
 *  button for the picker in place (no list re-render, so focus survives). */
async function ytLoadAlternatives(btn) {
    const i = num(btn.dataset.trackIdx);
    const r = yt.result();
    const t = r && r.tracks[i];
    if (!t || btn.disabled) return;
    btn.disabled = true;
    let status;
    try {
        status = await yt.loadAlternatives(i);
    } catch {
        btn.disabled = false;   // the API layer already toasted; the button stays for a retry
        return;
    }
    if (status === 'stale' || yt.result() !== r) return;
    if (!btn.isConnected) return;
    if (status === 'none') { toast('No other matches'); btn.remove(); return; }
    const row = btn.closest('.yt-row');
    btn.remove();
    row.insertAdjacentHTML('beforeend', ytPickerHtml(t, i));
    const sel = row.lastElementChild;
    sel.focus();
    try { sel.showPicker?.(); } catch { /* needs a user gesture on some browsers */ }
}

// ---------- queue ----------

function renderQueue() {
    const view = $('queue-content');
    const tracks = store.queue;
    if (!tracks.length) { view.innerHTML = '<div class="empty-state no-spinner">Queue is empty</div>'; return; }
    // Select a row by index only when these rows are the status's queue.
    const activeIdx = store.queueInSync ? (store.status.track_index ?? -1) : -1;
    let html = '<div class="track-list">';
    for (let i = 0; i < tracks.length; i++) {
        const t = tracks[i], active = i === activeIdx;
        html += `<div class="track-row${active ? ' playing' : ''}${t.unavailable ? ' unavailable' : ''}" id="q-${i}"${t.unavailable ? ' aria-disabled="true"' : ''}>
            <span class="track-num">${active ? '<span class="icon icon-play"></span>' : i + 1}</span>
            <div class="track-tap" role="button" tabindex="0" data-action="queue-play" data-entry="${t.entry_id}"${t.unavailable ? ' aria-disabled="true"' : ''}>
                <img class="track-art" src="${img(t.album_art)}" loading="lazy" alt="">
                <div class="track-main"><div class="track-name">${esc(t.name)}${qBadge(t)}</div><div class="track-sub">${esc(t.artist)}${t.album ? ' · ' + esc(t.album) : ''}</div></div>
            </div>
            <button class="row-btn" data-action="queue-remove" data-entry="${t.entry_id}" aria-label="Remove"><span class="icon icon-close"></span></button>
        </div>`;
    }
    view.innerHTML = html + '</div>';
    lastQueueIdx = activeIdx;
}

let lastQueueIdx = -1;

function updateQueueHighlight(idx) {
    if (idx === lastQueueIdx) return;
    const oldRow = $(`q-${lastQueueIdx}`);
    if (oldRow) {
        oldRow.classList.remove('playing');
        const num = oldRow.querySelector('.track-num');
        if (num) num.textContent = lastQueueIdx + 1;
    }
    lastQueueIdx = idx;
    const newRow = $(`q-${idx}`);
    if (newRow) {
        newRow.classList.add('playing');
        const num = newRow.querySelector('.track-num');
        if (num) num.innerHTML = '<span class="icon icon-play"></span>';
    }
}

// ---------- play actions ----------

async function playCollection(tracks, play) {
    if (!tracks || !tracks.length) return;
    try {
        await api.queueAddBulk(tracks, play);
        if (play) openNowPlaying();
    } catch { /* surfaced */ }
}

async function playRadio(id) {
    if (!id) return;
    try {
        const data = await api.trackRadio(id);
        if (!data.ok) { toast(data.error || 'No similar tracks'); return; }
        closeNowPlaying();
        showScreen('queue');
    } catch { /* surfaced */ }
}

// ---------- transport ----------

function setPlayIcons(playing) {
    const ic = !playing ? 'icon-play' : canPause ? 'icon-pause' : 'icon-stop';
    for (const id of ['np-pp', 'mini-pp']) {
        $(id).querySelector('.icon').className = 'icon ' + ic;
        $(id).setAttribute('aria-label', canPause ? 'Play/Pause' : 'Stop');
    }
}

// ---------- seek / volume ----------

let seekActive = false;

// Seek progress fill: a 0..1 custom property the track gradient reads (in place, heartbeat-safe).
function paintSeekFill() {
    const s = $('np-seek-slider');
    const max = parseFloat(s.max) || 1;
    s.style.setProperty('--p', String(Math.min(1, Math.max(0, (parseFloat(s.value) || 0) / max))));
}

function updateProgress(pos, len) {
    const s = $('np-seek-slider');
    s.max = len || 1;
    if (!seekActive) { s.value = pos || 0; $('np-pos').textContent = fmtDuration(pos || 0); }
    paintSeekFill();
    $('np-len').textContent = fmtDuration(len || 0);
    const pct = len ? Math.min(100, (pos || 0) / len * 100) : 0;
    $('mini-progress-fill').style.width = pct + '%';
}

const volume = initVolumeSlider({
    slider: $('np-vol-slider'),
    toast,
    show: (db, muted) => {
        $('np-vol-db').textContent = db === null ? '– dB' : Math.round(db) + ' dB';
        $('np-vol-icon').className = 'icon ' + (muted ? 'icon-volume-mute' : 'icon-volume');
    },
});

// ---------- now playing (mini + full) ----------

function artViewerUrl() { return (currentTrack && (currentTrack.album_art_hires || currentTrack.album_art)) || ''; }
const artViewer = initArtViewer({
    viewer: $('art-viewer'), stage: $('art-viewer-stage'), img: $('art-viewer-img'),
});
let artSwipe = null;   // set at init (bottom); arrive() brings the cover back after a swiped next/prev

function openNowPlaying() { $('nowplaying').classList.remove('np-exit-up', 'np-snap'); $('nowplaying').classList.add('open'); }
function closeNowPlaying() { $('nowplaying').classList.remove('open'); }

// Centre the playing row in the part of the queue the mini-player and tab bar
// leave visible. Reads the row renderQueue() just wrote (never a cached index);
// instant, and a no-op without a current row. Swipe-up path only, never per tick.
function scrollQueueToCurrent() {
    const sc = $('screen-queue');
    const row = sc.querySelector('.track-row.playing');
    if (!row) return;
    const mini = $('miniplayer');
    const covered = mini.hidden ? $('tabbar') : mini;
    const s = sc.getBoundingClientRect();
    const bottom = Math.min(s.bottom, covered.getBoundingClientRect().top);
    const r = row.getBoundingClientRect();
    const rowMid = r.top + r.height / 2;
    const viewMid = s.top + (bottom - s.top) / 2;
    sc.scrollTop = Math.max(0, sc.scrollTop + (rowMid - viewMid));
}

// Swipe up on the art: the queue swaps in underneath and the sheet slides up and
// away over it (the direction of the gesture), then parks closed below the screen
// without animating back through the view.
function closeNowPlayingToQueue() {
    const np = $('nowplaying');
    showScreen('queue');
    scrollQueueToCurrent();
    if (!np.classList.contains('open')) return;
    np.classList.add('np-exit-up');
    let timer = 0;
    const park = () => {
        np.removeEventListener('transitionend', onEnd);
        clearTimeout(timer);
        if (!np.classList.contains('np-exit-up')) return;   // reopened meanwhile
        np.classList.add('np-snap');
        np.classList.remove('open', 'np-exit-up');
        void np.offsetWidth;
        np.classList.remove('np-snap');
    };
    const onEnd = (e) => { if (e.target === np && e.propertyName === 'transform') park(); };
    np.addEventListener('transitionend', onEnd);
    timer = setTimeout(park, 500);
}

function updateNowPlaying(t) {
    if (!t) return;
    currentTrack = t;
    const hires = t.album_art_hires || t.album_art || '';
    $('np-title').textContent = t.name || 'Not playing';
    $('np-artist').textContent = t.artist || '';
    $('np-artist').classList.toggle('no-link', !t.artist_id);
    $('np-album').textContent = t.album || '';
    $('np-album').classList.toggle('no-link', !t.album_id);
    const npArt = $('np-art');
    npArt.src = hires || PH;
    npArt.classList.toggle('no-art', !hires);
    artViewer.sync(artViewerUrl());
    $('mini-title').textContent = t.name || 'Not playing';
    $('mini-artist').textContent = t.artist || '';
    $('mini-art').src = t.album_art || hires || PH;
    syncNpHeart();
    if (t.id !== cachedLyricsId) { cachedLyricsId = null; cachedLyricsText = null; }
}

function syncNpHeart() {
    const fav = currentTrack && store.isFav(currentTrack.id);
    const heart = $('np-heart');
    heart.classList.toggle('favorited', !!fav);
    heart.querySelector('.icon').className = 'icon ' + (fav ? 'icon-heart-filled' : 'icon-heart');
}

function updateQualityBadge(streamInfo, t) {
    const b = $('np-badge');
    const txt = streamInfoText(streamInfo);
    b.classList.toggle('detail', !!(txt && streamInfo.codec));
    if (txt) {
        b.textContent = txt;
        b.hidden = false;
        b.classList.toggle('hires', isHires(streamInfo));
    } else if (t && t.media_metadata_tags && t.media_metadata_tags.length) {
        const tags = t.media_metadata_tags;
        if (tags.includes('HIRES_LOSSLESS')) { b.textContent = 'Hi-Res'; b.hidden = false; b.classList.add('hires'); }
        else if (tags.includes('LOSSLESS')) { b.textContent = 'Lossless'; b.hidden = false; b.classList.remove('hires'); }
        else b.hidden = true;
    } else {
        b.hidden = true;
    }
}

function setMiniVisible(v) { $('miniplayer').hidden = !v; }

function setQueueBadge(n) {
    const el = $('tab-queue-badge');
    if (n > 0) { el.textContent = n; el.hidden = false; } else el.hidden = true;
}

// ---------- lyrics ----------

let cachedLyricsId = null, cachedLyricsText = null;

async function openLyrics() {
    const id = currentTrack && currentTrack.id;
    if (!id) return;
    const body = $('lyrics-body');
    $('lyrics-title').textContent = (currentTrack && currentTrack.name) || 'Lyrics';
    body.innerHTML = '<div class="empty-line">Loading…</div>';
    $('lyrics-overlay').hidden = false;
    if (cachedLyricsId === id && cachedLyricsText !== null) { showLyricsText(cachedLyricsText); return; }
    try {
        const data = await api.lyrics(id);
        cachedLyricsId = id;
        cachedLyricsText = data.lyrics || '';
        showLyricsText(cachedLyricsText);
    } catch {
        body.innerHTML = '<div class="empty-line">Failed to load lyrics</div>';
    }
}

function showLyricsText(text) {
    const body = $('lyrics-body');
    if (text) body.textContent = text;
    else body.innerHTML = '<div class="empty-line">No lyrics available</div>';
}

function closeLyrics() { $('lyrics-overlay').hidden = true; }

// ---------- quality ----------

const quality = createQuality({
    get: () => api.getQuality({ silent: true }),
    set: api.setQuality,
    show(q) {
        const btn = $('np-quality');
        btn.textContent = q === 'hi_res' ? 'HiRes' : 'FLAC';
        btn.classList.toggle('hires', q === 'hi_res');
    },
});

async function toggleQuality() {
    const q = await quality.toggle();   // a refusal is surfaced by the API layer
    if (q) toast(q === 'hi_res' ? 'Quality: Hi-Res' : 'Quality: FLAC');
}

// ---------- shuffle / repeat / output ----------

let shuffleEnabled = false, repeatMode = 'off';
let activeOutput = null;   // names and labels come from /api/output
let switching = false;          // to activeOutput; a status may still name the one before

function updateShuffleButton() {
    const b = $('np-shuffle');
    b.classList.toggle('active', shuffleEnabled);
    b.setAttribute('aria-pressed', String(shuffleEnabled));
    b.setAttribute('aria-label', shuffleEnabled ? 'Shuffle on: tap to restore the queue order' : 'Shuffle the queue');
}

function updateRepeatButton() {
    const b = $('np-repeat');
    b.classList.toggle('active', repeatMode !== 'off');
    b.querySelector('.icon').className = 'icon ' + (repeatMode === 'one' ? 'icon-repeat-one' : 'icon-repeat');
}

function updateOutput() {
    document.querySelectorAll('.np-out-seg').forEach(b => {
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
        $('sound-row').hidden = !h.features.includes('dsp');
        dspPanel.canCompare(h.features.includes('listening_test'));
    }).catch(() => {});
}

const outputs = createOutputs((list) => {
    syncHost();
    $('np-output').hidden = list.length < 2;   // nothing to choose
    $('np-output').innerHTML = list.map(o =>
        `<button class="np-out-seg" data-action="set-output" data-output="${esc(o.name)}">${esc(o.label)}</button>`
    ).join('');
    updateOutput();
});

// ---------- volume matching (ReplayGain) ----------

let volumeMatch = false, volumeMatchBaseline = 0;

function openVolSettings() { updateVolMatchUI(); $('volset-overlay').hidden = false; }
function closeVolSettings() { $('volset-overlay').hidden = true; }

// --- Save the queue to a playlist ---

let savePlBusy = false;   // one save at a time: a double submit would make two playlists

function setSavePlBusy(busy) {
    savePlBusy = busy;
    $('save-pl-overlay').querySelectorAll('[data-action="save-pl-new"], [data-action="save-pl-add"]')
        .forEach((b) => { b.disabled = busy; });
}

async function openSavePl() {
    $('save-pl-name').value = '';
    $('save-pl-overlay').hidden = false;
    const list = $('save-pl-list');
    list.innerHTML = '<div class="empty-line">Loading…</div>';
    try {
        const pls = (await api.playlists()).playlists || [];
        list.innerHTML = pls.length ? pls.map((p) => `<button class="save-pl-row" data-action="save-pl-add" data-id="${esc(String(p.id))}"${savePlBusy ? ' disabled' : ''}>
            <span class="save-pl-row-name">${esc(p.name)}</span>
            <span class="save-pl-row-count">${esc(String(p.num_tracks))} tracks</span></button>`).join('')
            : '<div class="empty-line">No playlists of your own yet</div>';
    } catch {
        list.innerHTML = '<div class="empty-line">Failed to load playlists</div>';
    }
    setSavePlBusy(savePlBusy);
}

function closeSavePl() { $('save-pl-overlay').hidden = true; }

async function saveQueueToPlaylist(target) {
    if (savePlBusy) return;
    if (target.name != null && !target.name) { toast('Type a name for the new playlist'); $('save-pl-name').focus(); return; }
    setSavePlBusy(true);
    try {
        const res = await api.queueSaveToPlaylist(target);
        closeSavePl();
        toast(savedToPlaylistText(res), 6000);
    } catch { /* toasted by the error handler */ } finally {
        plLoaded = false;   // written or partly written: Library -> Playlists reloads on its next open
        setSavePlBusy(false);
    }
}

/* Immediate POST + optimistic UI; the SSE event that follows carries the
   applied state. */
function toggleVolumeMatch() {
    volumeMatch = !volumeMatch;
    if (volumeMatch) volumeMatchBaseline = 0;   // enabling anchors at 0 dB (matches backend)
    updateVolMatchUI();
    toast(volumeMatch ? 'Volume matching: On' : 'Volume matching: Off');
    api.setVolumeMatch(volumeMatch).catch(() => onStatus(store.status));
}

function adjustBaseline(delta) {
    volumeMatchBaseline = Math.max(-60, Math.min(0, volumeMatchBaseline + delta));
    updateVolMatchUI();
    api.setVolumeMatch(true, volumeMatchBaseline).catch(() => onStatus(store.status));
}

function updateVolMatchUI() {
    const sw = $('volset-switch');
    sw.classList.toggle('on', volumeMatch);
    sw.setAttribute('aria-checked', volumeMatch ? 'true' : 'false');
    $('volset-base-row').hidden = !volumeMatch;
    $('volset-base-db').textContent = volumeMatchBaseline + ' dB';
    $('np-vol-gear').classList.toggle('active', volumeMatch);
}

// ---------- status wiring (replaces the 1 Hz poll) ----------

const progress = createProgress();
let canPause = true;            // no: the target plays from its memory, and the button is Stop

function syncReach(s) {
    const can = reach(s, outputs.get(s.active_output));
    canPause = can.pause;
    setPlayIcons(parseInt(s.state) === 2);
    if (!can.seek && !$('np-seek-slider').disabled) seekActive = false;
    $('np-seek-slider').disabled = !can.seek;
}

function onStatus(s) {
    const state = parseInt(s.state) || 0;
    syncHostBanners(s, outputs);
    syncReach(s);

    outputs.status(s);
    dspPanel.status(s);
    listeningTest.status(s);
    volume.status(s);
    const at = progress(s);
    updateProgress(at.position, at.length);

    const qlen = s.queue_length != null ? s.queue_length : store.queue.length;
    setQueueBadge(qlen);
    const idx = s.track_index != null ? s.track_index : -1;
    if (currentScreen === 'queue' && store.queueInSync) updateQueueHighlight(idx);

    let active = s.current_track;
    if (!active && store.queue.length) active = store.queue[idx >= 0 ? idx : 0];
    if (active) {
        const changed = !currentTrack || active.id !== currentTrack.id;
        if (changed || state >= 2) updateNowPlaying(active);
        if (changed && artSwipe) artSwipe.arrive();   // event-driven (track id moved), not per tick
        updateQualityBadge(s.stream_info, active);
        setMiniVisible(true);
    } else if (state === 0 && !store.queue.length) {
        setMiniVisible(false);
        $('np-title').textContent = 'Not playing';
        $('np-artist').textContent = '';
        $('np-album').textContent = '';
        $('np-artist').classList.add('no-link');
        $('np-album').classList.add('no-link');
        $('np-badge').hidden = true;
        currentTrack = null;
        artViewer.sync('');
    }

    queueAllows.next = !(idx < 0 || idx >= qlen - 1);
    queueAllows.prev = idx > 0;
    applyPlayDisabled();

    if (s.shuffle_enabled !== undefined && s.shuffle_enabled !== shuffleEnabled) { shuffleEnabled = s.shuffle_enabled; updateShuffleButton(); }
    if (s.repeat_mode !== undefined && s.repeat_mode !== repeatMode) { repeatMode = s.repeat_mode; updateRepeatButton(); }
    if (!switching && s.active_output !== undefined && s.active_output !== activeOutput) { activeOutput = s.active_output; updateOutput(); }
    if (s.volume_match !== undefined &&
        (s.volume_match !== volumeMatch || s.volume_match_baseline !== volumeMatchBaseline)) {
        volumeMatch = s.volume_match;
        volumeMatchBaseline = s.volume_match_baseline;
        updateVolMatchUI();
    }
}

// ---------- banners: Tidal degraded + connection ----------

let healthTimer = null;

async function checkHealth() {
    try {
        const h = await api.health();
        if (h.tidal || h.tidal_login === false) {   // false: no Tidal account here, local files work
            hideBanner('health-banner');
            if (healthTimer) { clearInterval(healthTimer); healthTimer = null; }
            return;
        }
        showBanner('health-banner', 'Tidal session is down — sign in again on the server (retrying automatically).');
        if (!healthTimer) healthTimer = setInterval(checkHealth, 60000);
    } catch { /* connection banner covers server-down */ }
}

function onConnection(live) {
    if (live) {
        hideBanner('offline-banner');
        syncHost();   // also after a restart of the server
    } else showBanner('offline-banner', 'Connection lost — reconnecting…');
}

// ---------- action dispatch table ----------

const num = (v) => parseInt(v, 10);

bindActions({
    'screen': (el) => showScreen(el.dataset.screen),
    'detail-back': () => detailBack(),
    'lib-section': (el) => showLibrarySection(el.dataset.section),
    'disc-section': (el) => showDiscoverSection(el.dataset.section),
    'open-album': (el) => openAlbum(num(el.dataset.id)),
    'open-artist': (el) => openArtist(num(el.dataset.id)),
    'open-playlist': (el) => openPlaylist(el.dataset.id, el.dataset.title || ''),
    'open-mix': (el) => openMix(el.dataset.id, el.dataset.title || ''),
    'open-genre': (el) => openGenre(el.dataset.path, el.dataset.title || ''),
    'open-local': (el) => loadLocalFolder(el.dataset.path),
    'toggle-clamp': (el) => el.classList.toggle('clamped'),
    'search-go': () => doSearch(),
    'youtube-resolve': () => resolveYouTube(),

    'play-track': (el) => api.playTrack(num(el.dataset.id)).then(() => { openNowPlaying(); }).catch(() => {}),
    'queue-track': (el) => api.queueAdd(num(el.dataset.id)).then(() => toast('Added to queue')).catch(() => {}),
    'toggle-fav': async (el) => { await store.toggleFavorite(num(el.dataset.id)); },
    'play-album': (el) => api.playAlbum(num(el.dataset.id)).then(openNowPlaying).catch(() => {}),
    'album-queue-all': async () => {
        const t = currentDetailTracks();
        if (t.length) { await playCollection(t, false); toast(`Added ${t.length} track${t.length === 1 ? '' : 's'}`); }
    },
    'toggle-fav-album': (el) => store.toggleFavoriteAlbum(num(el.dataset.id)),
    'play-detail-tracks': () => playCollection(currentDetailTracks(), true),
    'artist-top-add': async () => { const t = currentDetailTracks(); if (t.length) { await playCollection(t, false); toast(`Added ${t.length} tracks`); } },
    'artist-top-toggle': () => toggleArtistTop(),
    'load-more-artist': (el) => loadMoreArtist(el.dataset.kind),
    'fav-play-all': () => favoritesAction(true),
    'fav-add-all': () => favoritesAction(false),
    'local-play': (el) => { const t = localTracks[num(el.dataset.index)]; if (t) playCollection([t], true); },
    'local-add': async (el) => { const t = localTracks[num(el.dataset.index)]; if (t) { await playCollection([t], false); toast('Added to queue'); } },
    'local-play-all': () => playCollection(localTracks, true),
    'local-add-all': async () => { if (localTracks.length) { await playCollection(localTracks, false); toast(`Added ${localTracks.length} tracks`); } },
    'yt-play-all': () => { const tracks = yt.pickedTracks(); if (tracks.length) playCollection(tracks, true); },
    'yt-add-all': async () => {
        const tracks = yt.pickedTracks();
        if (!tracks.length) return;
        await playCollection(tracks, false);
        toast(`Added ${tracks.length} tracks`);
    },
    'yt-alts': (el) => ytLoadAlternatives(el),

    'queue-play': (el) => api.queuePlay(num(el.dataset.entry)).then(openNowPlaying).catch(() => {}),
    'queue-remove': (el) => api.queueRemove(num(el.dataset.entry)).catch(() => {}),
    'queue-clear': () => api.queueClear().then((res) => {
        if (res.can_undo) toast('Queue cleared', 6000,
            { actionLabel: 'Undo', onAction: () => api.queueUndoClear().catch(() => {}) });
    }).catch(() => {}),

    'play-pause': (el) => {
        if (canPause) store.togglePlay();
        else if (!el.hasAttribute('aria-busy')) busyWhile([$('np-pp'), $('mini-pp')], api.stop()).catch(() => {});
    },
    'next': () => api.next().catch(() => {}),
    'prev': () => api.prev().catch(() => {}),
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
    'sound': () => dspPanel.open(outputs.get(activeOutput)),
    'mute': () => volume.toggleMute(),
    'vol-gear': () => openVolSettings(),
    'volset-close': () => closeVolSettings(),
    'vol-match': () => toggleVolumeMatch(),
    'vol-base': (el) => adjustBaseline(num(el.dataset.delta)),

    'np-open': () => openNowPlaying(),
    'np-close': () => closeNowPlaying(),
    'np-open-artist': () => { const id = currentTrack && currentTrack.artist_id; if (!id) return; closeNowPlaying(); openArtist(id); },
    'np-open-album': () => { const id = currentTrack && currentTrack.album_id; if (!id) return; closeNowPlaying(); openAlbum(id); },
    'np-art-open': () => { const u = artViewerUrl(); if (u) artViewer.open(u, $('np-art')); },
    'art-viewer-close': () => artViewer.close(),
    'np-heart': () => { if (currentTrack) store.toggleFavorite(currentTrack.id); },
    'np-lyrics': () => openLyrics(),
    'np-radio': () => playRadio(currentTrack && currentTrack.id),
    'lyrics-close': () => closeLyrics(),
    'save-pl-open': () => openSavePl(),
    'save-pl-close': () => closeSavePl(),
    'save-pl-new': () => saveQueueToPlaylist({ name: $('save-pl-name').value.trim() }),
    'save-pl-add': (el) => saveQueueToPlaylist({ playlistId: el.dataset.id }),
}, {
    'yt-pick': (el) => {
        const r = yt.result(), i = num(el.dataset.trackIdx), row = el.closest('.yt-row');
        if (!r || !r.tracks[i]) return;
        yt.pick(i, num(el.value));
        // only this row: other rows keep live controls (and pending alternatives requests)
        if (row) row.outerHTML = ytRowHtml(r.tracks[i], i); else renderYouTube();
    },
});

// ---------- init ----------

initToast($('toast-host'));
initImageFallback(PH);

// Deliberate no-op, do not remove. iOS WebKit answers a tap as a hover (no click)
// while its content-change observer still holds a button that just went hidden ->
// visible. A swipe on the art ends without a tap, so the swipe-up's showScreen('queue')
// leaves that state stale and the next tap, outside every pointer region of this
// page, is eaten as a hover. A document-level touchstart listener sends every touch to
// the page, which resets the observer at each touchstart. Passive: scrolling stays async.
document.addEventListener('touchstart', () => {}, { passive: true });

store.on('status', onStatus);
store.on('queue', () => {
    if (currentScreen === 'queue') renderQueue();
    setQueueBadge(store.queue.length);
});
store.on('favorites', syncHearts);
store.on('connection', onConnection);
store.start();

$('searchInput').addEventListener('keydown', (e) => {
    if (e.key === 'Enter') { e.target.blur(); doSearch(); }
});
$('youtubeInput').addEventListener('keydown', (e) => {
    if (e.key === 'Enter') { e.target.blur(); resolveYouTube(); }
});
$('np-seek-slider').addEventListener('input', (e) => {
    seekActive = true;
    $('np-pos').textContent = fmtDuration(parseFloat(e.target.value));
    paintSeekFill();
});
$('np-seek-slider').addEventListener('change', (e) => {
    api.seek(parseFloat(e.target.value)).catch(() => {}).finally(() => { seekActive = false; });
});
{
    const seekBox = $('np-seek');
    const slider = $('np-seek-slider');
    let seekPointer = null;
    const seekValueAt = (clientX) => {
        const r = slider.getBoundingClientRect();
        const f = r.width > 0 ? Math.min(1, Math.max(0, (clientX - r.left) / r.width)) : 0;
        return Math.round(f * parseFloat(slider.max));
    };
    const preview = (clientX) => {
        const v = seekValueAt(clientX);
        slider.value = v;
        $('np-pos').textContent = fmtDuration(v);
        paintSeekFill();
    };
    seekBox.addEventListener('pointerdown', (e) => {
        if (seekPointer !== null || e.button !== 0 || slider.disabled || !(store.status.length > 0)) return;
        seekPointer = e.pointerId;
        try { seekBox.setPointerCapture(e.pointerId); } catch (_) {}
        seekActive = true;
        seekBox.classList.add('scrubbing');
        preview(e.clientX);
        e.preventDefault();
    });
    seekBox.addEventListener('pointermove', (e) => {
        if (e.pointerId !== seekPointer) return;
        preview(e.clientX);
    });
    seekBox.addEventListener('pointerup', (e) => {
        if (e.pointerId !== seekPointer) return;
        seekPointer = null;
        seekBox.classList.remove('scrubbing');
        api.seek(parseFloat(slider.value)).catch(() => {}).finally(() => { seekActive = false; });
    });
    seekBox.addEventListener('pointercancel', (e) => {
        if (e.pointerId !== seekPointer) return;
        seekPointer = null;
        seekBox.classList.remove('scrubbing');
        seekActive = false;
    });
}
artSwipe = initArtSwipe({
    surface: $('np-art-wrap'), art: $('np-art'), sheet: $('nowplaying'),
    canLeft: () => !$('np-next').disabled,
    canRight: () => !$('np-prev').disabled,
    actions: {
        left: () => api.next().catch(() => {}),
        right: () => api.prev().catch(() => {}),
        down: () => closeNowPlaying(),
        up: () => closeNowPlayingToQueue(),
    },
});
initSheetDrag({ handle: $('np-grabber-row'), sheet: $('nowplaying'), onClose: () => closeNowPlaying() });
$('screen-library').addEventListener('scroll', onLibraryScroll, { passive: true });
$('lyrics-overlay').addEventListener('click', (e) => { if (e.target === e.currentTarget) closeLyrics(); });
$('volset-overlay').addEventListener('click', (e) => { if (e.target === e.currentTarget) closeVolSettings(); });
$('save-pl-overlay').addEventListener('click', (e) => { if (e.target === e.currentTarget) closeSavePl(); });
$('save-pl-name').addEventListener('keydown', (e) => {
    if (e.key === 'Enter') { e.target.blur(); saveQueueToPlaylist({ name: e.target.value.trim() }); }
});
document.addEventListener('keydown', (e) => {
    if (document.querySelector('dialog[open]')) return;   // the dialog has the keys
    if (e.key === 'Escape') {
        if (artViewer.isOpen()) artViewer.close();
        else if (!$('volset-overlay').hidden) closeVolSettings();
        else if (!$('save-pl-overlay').hidden) closeSavePl();
        else if (!$('lyrics-overlay').hidden) closeLyrics();
        else closeNowPlaying();
    }
});

checkHealth();
quality.load();
outputs.load();

const start = localStorage.getItem('m_tab');
showScreen(PRIMARY.includes(start) ? start : 'search');
