// SPDX-License-Identifier: MIT
/* ============================================================
   ZeeFlow Player desktop — renderers + tab-content loaders.
   This module renders HTML (with data-action attributes; no code
   in attributes) and loads the data behind each tab. It
   never navigates — navigation actions in the rendered HTML are
   dispatched by main.js to nav.js.
   ============================================================ */

import * as api from '../core/api.js';
import { store } from '../core/player-store.js';
import * as yt from '../core/youtube.js';
import { toast } from '../core/dom.js';
import { esc, img, PH, fmtDuration, qualityBadge, albumVersionLabel,
         albumBadges, parseWimpLinks } from '../core/format.js';

/* Deep-view state shared with nav.js (view stack / back / restore). */
export const viewState = {
    albumView: null,       // { album, tracks } — also playlist/mix track collections
    artistView: null,
    searchResults: null,
    searchQuery: '',
};

/* One-shot "has this tab loaded yet" flags, checked by nav.showTab. */
export const flags = {
    favoritesLoaded: false,
    mixesLoaded: false,
    browseLoaded: false,
    genresLoaded: false,
    localLoaded: false,
};

const $ = (id) => document.getElementById(id);

export function animateViewEntrance(el) {
    el.classList.remove('view-enter');
    void el.offsetWidth;
    el.classList.add('view-enter');
}

// --- Small builders ---

export function artistLink(name, id) {
    if (id) return `<a class="artist-link" href="#" data-action="open-artist" data-id="${id}">${esc(name)}</a>`;
    return esc(name);
}

export function albumLink(name, id) {
    if (id) return `<a class="artist-link" href="#" data-action="open-album" data-id="${id}">${esc(name)}</a>`;
    return esc(name);
}

function albumCard(a, sub) {
    const badges = albumBadges(a);
    return `<div class="album-card" role="button" tabindex="0" data-action="open-album" data-id="${a.id}">
        <div class="card-art">
            <img src="${img(a.album_art)}" alt="" loading="lazy" data-fbk="hide">
            ${badges ? `<div class="art-badges">${badges}</div>` : ''}
        </div>
        <div class="album-name">${esc(a.name)}${albumVersionLabel(a.version)}</div>
        <div class="album-artist">${sub}</div>
    </div>`;
}

export function renderBrowseCard(item) {
    const image = img(item.album_art || item.image);
    const name = item.name || item.title || '';
    const sub = item.artist || item.creator || item.sub_title || item.description || '';

    if (item.type === 'track' && item.album_id) {
        return albumCard({ id: item.album_id, name, album_art: item.album_art || item.image }, esc(sub));
    }
    if (item.type === 'album') {
        return albumCard({ id: item.id, name, album_art: item.album_art || item.image, version: item.version }, esc(sub));
    }
    if (item.type === 'playlist') {
        return `<div class="album-card" role="button" tabindex="0" data-action="open-playlist" data-id="${esc(String(item.id))}" data-title="${esc(name)}">
            <img src="${image}" alt="" loading="lazy" data-fbk="hide">
            <div class="album-name">${esc(name)}</div>
            <div class="album-artist">${esc(sub)}</div>
        </div>`;
    }
    if (item.type === 'mix') {
        return `<div class="album-card" role="button" tabindex="0" data-action="open-mix" data-id="${esc(String(item.id))}" data-title="${esc(name)}">
            <img src="${image}" alt="" loading="lazy" data-fbk="hide">
            <div class="album-name">${esc(name)}</div>
            <div class="album-artist">${esc(sub)}</div>
        </div>`;
    }
    if (item.type === 'artist') {
        return `<div class="artist-card" role="button" tabindex="0" data-action="open-artist" data-id="${item.id}">
            <img src="${image}" alt="" loading="lazy" data-fbk="hide">
            <div class="artist-name">${esc(name)}</div>
        </div>`;
    }
    return `<div class="album-card">
        <img src="${image}" alt="" loading="lazy" data-fbk="hide">
        <div class="album-name">${esc(name)}</div>
        <div class="album-artist">${esc(sub)}</div>
    </div>`;
}

// --- Track list ---

export function renderTrackList(tracks) {
    let html = '<div class="track-list">';
    for (const t of tracks) {
        const fav = store.isFav(t.id);
        html += `<div class="track-row">
            <img class="track-art" src="${img(t.album_art)}" alt="" loading="lazy">
            <div class="track-info">
                <div class="track-name">${esc(t.name)}${albumVersionLabel(t.version)}${qualityBadge(t)}</div>
                <div class="track-artist-album">${artistLink(t.artist, t.artist_id)} &middot; ${albumLink(t.album, t.album_id)}</div>
            </div>
            <div class="track-duration">${fmtDuration(t.duration)}</div>
            <button class="btn-heart${fav ? ' favorited' : ''}" data-action="toggle-fav" data-id="${t.id}" title="Favorite" aria-label="Favorite"><span class="icon ${fav ? 'icon-heart-filled' : 'icon-heart'}"></span></button>
            <div class="track-actions">
                <button class="btn-sm" data-action="play-track" data-id="${t.id}" title="Play now" aria-label="Play now"><span class="icon icon-play"></span></button>
                <button class="btn-sm" data-action="queue-track" data-id="${t.id}" title="Add to queue" aria-label="Add to queue"><span class="icon icon-plus"></span></button>
                <button class="btn-sm btn-radio" data-action="play-radio" data-id="${t.id}" title="Play similar" aria-label="Play similar"><span class="icon icon-radio"></span></button>
            </div>
        </div>`;
    }
    return html + '</div>';
}

/* Sync every rendered heart button (track + album) to the favorites sets
   (store event). */
function syncHeartButtons(selector, isFav) {
    document.querySelectorAll(selector).forEach(btn => {
        const fav = isFav(parseInt(btn.dataset.id, 10));
        btn.classList.toggle('favorited', fav);
        const icon = btn.querySelector('.icon');
        if (icon) icon.className = `icon ${fav ? 'icon-heart-filled' : 'icon-heart'}`;
    });
}

export function syncHearts() {
    syncHeartButtons('[data-action="toggle-fav"]', (id) => store.isFav(id));
    syncHeartButtons('[data-action="toggle-fav-album"]', (id) => store.isFavAlbum(id));
}

// --- Search results ---

const SEARCH_PAGE_SIZE = 10;
let searchPage = { artists: 0, albums: 0, playlists: 0, tracks: 0 };

export function resetSearchPaging() {
    searchPage = { artists: 0, albums: 0, playlists: 0, tracks: 0 };
}

function searchSectionHeader(label, key, total) {
    const page = searchPage[key];
    const maxPage = Math.ceil(total / SEARCH_PAGE_SIZE) - 1;
    let html = `<div class="section-header-paginated">`;
    if (maxPage > 0) {
        html += `<button class="btn-sm btn-xs" data-action="search-page" data-key="${key}" data-dir="-1" aria-label="Previous page"${page <= 0 ? ' disabled' : ''}>&lsaquo;</button>`;
    }
    html += `<span class="section-title section-title--inline">${label}</span>`;
    if (maxPage > 0) {
        html += `<button class="btn-sm btn-xs" data-action="search-page" data-key="${key}" data-dir="1" aria-label="Next page"${page >= maxPage ? ' disabled' : ''}>&rsaquo;</button>`;
        html += `<span class="pagination-info">${page * SEARCH_PAGE_SIZE + 1}-${Math.min((page + 1) * SEARCH_PAGE_SIZE, total)} of ${total}</span>`;
    }
    return html + `</div>`;
}

export function searchPageNav(key, dir) {
    const items = (viewState.searchResults && viewState.searchResults[key]) || [];
    const maxPage = Math.ceil(items.length / SEARCH_PAGE_SIZE) - 1;
    searchPage[key] = Math.max(0, Math.min(maxPage, searchPage[key] + dir));
    renderSearchResults();
}

export function renderSearchResults() {
    const r = viewState.searchResults;
    if (!r) return;
    const view = $('results-view');
    let html = '';

    if (r.artists && r.artists.length) {
        const start = searchPage.artists * SEARCH_PAGE_SIZE;
        html += searchSectionHeader('Artists', 'artists', r.artists.length);
        html += '<div class="artist-grid">';
        for (const a of r.artists.slice(start, start + SEARCH_PAGE_SIZE)) {
            html += `<div class="artist-card" role="button" tabindex="0" data-action="open-artist" data-id="${a.id}">
                <img src="${img(a.image)}" alt="" loading="lazy" data-fbk="hide">
                <div class="artist-name">${esc(a.name)}</div>
            </div>`;
        }
        html += '</div>';
    }
    if (r.albums && r.albums.length) {
        const start = searchPage.albums * SEARCH_PAGE_SIZE;
        html += searchSectionHeader('Albums', 'albums', r.albums.length);
        html += '<div class="album-grid">';
        for (const a of r.albums.slice(start, start + SEARCH_PAGE_SIZE)) {
            html += albumCard(a, artistLink(a.artist, a.artist_id));
        }
        html += '</div>';
    }
    if (r.playlists && r.playlists.length) {
        const start = searchPage.playlists * SEARCH_PAGE_SIZE;
        html += searchSectionHeader('Playlists', 'playlists', r.playlists.length);
        html += '<div class="album-grid">';
        for (const p of r.playlists.slice(start, start + SEARCH_PAGE_SIZE)) {
            html += `<div class="album-card" role="button" tabindex="0" data-action="open-playlist" data-id="${esc(String(p.id))}" data-title="${esc(p.name)}">
                <img src="${img(p.image)}" alt="" loading="lazy" data-fbk="hide">
                <div class="album-name">${esc(p.name)}</div>
                <div class="album-artist">${esc(p.creator || p.description || '')}</div>
            </div>`;
        }
        html += '</div>';
    }
    if (r.tracks && r.tracks.length) {
        const start = searchPage.tracks * SEARCH_PAGE_SIZE;
        html += searchSectionHeader('Tracks', 'tracks', r.tracks.length);
        html += renderTrackList(r.tracks.slice(start, start + SEARCH_PAGE_SIZE));
    }

    view.innerHTML = html || '<div class="empty-state no-spinner">No results</div>';
    animateViewEntrance(view);
}

// --- Album / collection views ---

export const backLink = `<a class="back-link" href="#" data-action="back">&larr; Back</a>`;

export function renderAlbumView(data) {
    const view = $('results-view');
    const a = data.album;
    const meta = [];
    if (a.year) meta.push(a.year);
    if (a.num_tracks) meta.push(a.num_tracks + ' tracks');
    const hiresArt = a.album_art ? a.album_art.replace('/320x320.jpg', '/1280x1280.jpg') : '';
    const albFav = store.isFavAlbum(a.id);
    let html = backLink;
    html += `<div class="album-header">
        <img src="${img(a.album_art)}" alt="" data-fbk="hide" style="cursor:pointer" role="button" tabindex="0"
             data-action="art-overlay" data-src="${esc(hiresArt)}" data-title="${esc(a.name)}" data-artist="${esc(a.artist)}"
             aria-label="Show full album art">
        <div class="album-header-info">
            <h2>${esc(a.name)}${albumVersionLabel(a.version)}</h2>
            <p>${artistLink(a.artist, a.artist_id)}</p>
            ${meta.length ? `<p class="album-meta">${esc(meta.join(' • '))}</p>` : ''}
            ${albumBadges(a) ? `<div class="header-badges">${albumBadges(a)}</div>` : ''}
            <div class="btn-group album-header-actions">
                <button class="btn-play-album" data-action="play-album" data-id="${a.id}">Play Album</button>
                <button class="btn-play-album btn-secondary" data-action="album-queue-all">+ Queue All</button>
                <button class="btn-heart${albFav ? ' favorited' : ''}" data-action="toggle-fav-album" data-id="${a.id}" title="Favorite album" aria-label="Favorite album"><span class="icon ${albFav ? 'icon-heart-filled' : 'icon-heart'}"></span></button>
            </div>
        </div>
    </div>`;
    html += renderTrackList(data.tracks);
    html += '<div id="album-review-section"></div>';
    html += '<div id="album-similar-section"></div>';
    view.innerHTML = html;
    animateViewEntrance(view);
}

/* Review + similar albums, loaded after the album view renders (non-blocking). */
export async function loadAlbumExtras(albumId, signal) {
    const [review, similar] = await Promise.allSettled([
        api.albumReview(albumId, { signal }),
        api.albumSimilar(albumId, { signal }),
    ]);
    if (signal.aborted) return;   // the sections on the page are another album's now
    const reviewSection = $('album-review-section');
    if (reviewSection && review.status === 'fulfilled' && review.value.review) {
        reviewSection.innerHTML = `<div class="section-title">Review</div>
            <div class="album-review">${parseWimpLinks(review.value.review)}</div>`;
    }
    const similarSection = $('album-similar-section');
    if (similarSection && similar.status === 'fulfilled' && (similar.value.albums || []).length) {
        let html = '<div class="section-title">Similar Albums</div><div class="album-grid">';
        for (const sa of similar.value.albums) html += albumCard(sa, esc(sa.artist));
        similarSection.innerHTML = html + '</div>';
    }
}

/* Mix/playlist track collections render through the album-view shape. */
export function renderCollectionView({ title, subtitle, image, description, tracks }) {
    const view = $('results-view');
    let html = backLink;
    html += `<div class="album-header">`;
    if (image) html += `<img src="${esc(image)}" alt="" data-fbk="hide">`;
    html += `<div class="album-header-info">
            <h2>${esc(title)}</h2>
            ${subtitle ? `<p>${esc(subtitle)}</p>` : ''}
            ${description ? `<p>${esc(description)}</p>` : ''}
            <button class="btn-play-album" data-action="play-view-tracks">Play All</button>
        </div>
    </div>`;
    html += renderTrackList(tracks);
    view.innerHTML = html;
    animateViewEntrance(view);
}

// --- Artist view ---

const ARTIST_PAGE = 50;

export function renderArtistView(data) {
    const view = $('results-view');
    const a = data.info;
    let html = backLink;
    html += `<div class="artist-header">
        <img src="${img(a.image)}" alt="" data-fbk="hide">
        <div class="artist-header-info">
            <h2>${esc(a.name)}</h2>
            ${a.bio ? `<p class="artist-bio" role="button" tabindex="0" data-action="toggle-bio">${parseWimpLinks(a.bio)}</p>` : ''}
        </div>
    </div>`;

    if (data.tracks && data.tracks.length) {
        const canExpand = data.topExpanded || data.tracks.length >= 10;
        html += `<div class="section-header"><div class="section-title section-title--inline">Top Tracks${data.topExpanded ? ` <span class="album-version">(${data.tracks.length})</span>` : ''}</div>
            <div class="btn-group">
                <button class="btn-play-album" data-action="play-artist-top">Play All</button>
                <button class="btn-play-album btn-secondary" data-action="artist-top-add">+ Queue All</button>
                ${canExpand ? `<button class="btn-play-album btn-secondary" id="btn-artist-top-toggle" data-action="artist-top-toggle">${data.topExpanded ? 'Show Top 10' : 'Show All'}</button>` : ''}
            </div>
        </div>`;
        html += renderTrackList(data.tracks);
    }
    if (data.albums && data.albums.length) {
        html += '<div class="section-title">Albums</div>';
        html += '<div class="album-grid" id="artist-albums-grid">';
        for (const alb of data.albums) html += albumCard(alb, alb.year || '');
        html += '</div>';
        if (data.albumsHasMore) {
            html += '<button class="btn-load-more" id="btn-load-more-albums" data-action="load-more-albums">Load More Albums</button>';
        }
    }
    if (data.singles && data.singles.length) {
        html += '<div class="section-title">EPs &amp; Singles</div>';
        html += '<div class="album-grid" id="artist-singles-grid">';
        for (const alb of data.singles) html += albumCard(alb, alb.year || '');
        html += '</div>';
        if (data.singlesHasMore) {
            html += '<button class="btn-load-more" id="btn-load-more-singles" data-action="load-more-singles">Load More EPs &amp; Singles</button>';
        }
    }
    if (data.similar && data.similar.length) {
        html += '<div class="section-title">Similar Artists</div>';
        html += '<div class="artist-grid">';
        for (const sa of data.similar) {
            html += `<div class="artist-card" role="button" tabindex="0" data-action="open-artist" data-id="${sa.id}">
                <img src="${img(sa.image)}" alt="" loading="lazy">
                <div class="artist-name">${esc(sa.name)}</div>
            </div>`;
        }
        html += '</div>';
    }
    view.innerHTML = html;
    animateViewEntrance(view);
}

async function loadMoreArtist(kind) {
    const d = viewState.artistView;
    if (!d) return;
    const btnId = kind === 'albums' ? 'btn-load-more-albums' : 'btn-load-more-singles';
    const gridId = kind === 'albums' ? 'artist-albums-grid' : 'artist-singles-grid';
    const label = kind === 'albums' ? 'Load More Albums' : 'Load More EPs & Singles';
    const btn = $(btnId);
    if (btn) btn.textContent = 'Loading...';
    try {
        const fetcher = kind === 'albums' ? api.artistAlbums : api.artistSingles;
        const data = await fetcher(d.info.id, ARTIST_PAGE, d[kind].length);
        const items = data.albums || [];
        d[kind] = d[kind].concat(items);
        d[kind + 'HasMore'] = items.length >= ARTIST_PAGE;
        const grid = $(gridId);
        if (grid) for (const alb of items) grid.insertAdjacentHTML('beforeend', albumCard(alb, alb.year || ''));
        if (btn) {
            if (!d[kind + 'HasMore']) btn.remove();
            else btn.textContent = label;
        }
    } catch {
        if (btn) btn.textContent = label;
    }
}

export const loadMoreArtistAlbums = () => loadMoreArtist('albums');
export const loadMoreArtistSingles = () => loadMoreArtist('singles');

/* Top Tracks expand/collapse. The full list is fetched once (paged, deduped
   in core/api.js) and cached on the view data; d.tracks always holds what is
   displayed, so Play All / + Queue All act on exactly what the user sees. */
export async function toggleArtistTop() {
    const d = viewState.artistView;
    if (!d) return;
    if (d.topExpanded) {
        d.topExpanded = false;
        d.tracks = d.tracksAll.slice(0, 10);
        renderArtistView(d);
        return;
    }
    if (!d.tracksAll) {
        const btn = $('btn-artist-top-toggle');
        if (btn) { btn.textContent = 'Loading...'; btn.disabled = true; }
        try {
            d.tracksAll = await api.artistTopTracksAll(d.info.id);
        } catch {
            if (btn) { btn.textContent = 'Show All'; btn.disabled = false; }
            return;
        }
    }
    d.topExpanded = true;
    d.tracks = d.tracksAll;
    renderArtistView(d);
}

// --- Library: favorite tracks ---

const FAVORITES_PAGE = 50;
let favoriteTracks = [];
let favoritesOffset = 0;
let favoritesHasMore = true;
let favoritesLoading = false;
const favoriteSeenIds = new Set();

export async function loadFavorites() {
    if (favoritesLoading || !favoritesHasMore) return;
    favoritesLoading = true;
    const view = $('library-tracks');
    if (!flags.favoritesLoaded) {
        view.innerHTML = '<div class="empty-state">Loading favorites...</div>';
        favoriteTracks = [];
        favoritesOffset = 0;
        favoritesHasMore = true;
        favoriteSeenIds.clear();
    }
    try {
        const data = await api.favorites(FAVORITES_PAGE, favoritesOffset);
        // Tidal filters unavailable/geo-locked tracks server-side, but `offset`
        // indexes the unfiltered list, so consecutive pages overlap. Advance by
        // the RAW page length; only append ids we haven't shown.
        const fresh = data.tracks.filter(t => !favoriteSeenIds.has(t.id));
        for (const t of fresh) favoriteSeenIds.add(t.id);
        favoriteTracks = favoriteTracks.concat(fresh);
        favoritesOffset += data.tracks.length;
        favoritesHasMore = data.tracks.length > 0;
        flags.favoritesLoaded = true;
        renderFavorites();
    } catch {
        view.innerHTML = '<div class="empty-state no-spinner">Failed to load favorites</div>';
    } finally {
        favoritesLoading = false;
    }
}

function renderFavorites() {
    const view = $('library-tracks');
    let html = `<div class="section-header">
        <div class="section-title section-title--inline">Favorite Tracks (${favoriteTracks.length})</div>
        <div class="btn-group">
            <button class="btn-play-album" id="fav-play-all" data-action="fav-play-all">Play All</button>
            <button class="btn-play-album" id="fav-add-all" data-action="fav-add-all">Add All to Queue</button>
        </div>
    </div>`;
    html += renderTrackList(favoriteTracks);
    if (favoritesHasMore) {
        html += '<div class="empty-state scroll-sentinel" id="fav-sentinel">Loading...</div>';
    }
    view.innerHTML = html;
}

export async function favoritesAction(play) {
    const playBtn = $('fav-play-all');
    const addBtn = $('fav-add-all');
    const target = play ? playBtn : addBtn;
    if (!target || target.disabled) return;
    const originalLabel = target.textContent;
    playBtn.disabled = addBtn.disabled = true;
    target.textContent = 'Loading...';
    try {
        // Always the full server-side list, not the in-memory paginated slice
        const data = await api.favoritesAll();
        const tracks = data.tracks || [];
        if (tracks.length) await api.queueAddBulk(tracks, play);
        return play && tracks.length > 0;   // caller switches to the queue tab
    } finally {
        target.textContent = originalLabel;
        playBtn.disabled = addBtn.disabled = false;
    }
}

// --- Library: albums / artists / playlists ---

const LIB_PAGE = 50;
let libAlbums = [], libAlbumsOffset = 0, libAlbumsHasMore = true, libAlbumsLoading = false, libAlbumsLoaded = false;
let libArtists = [], libArtistsOffset = 0, libArtistsHasMore = true, libArtistsLoading = false, libArtistsLoaded = false;
let libPlaylistsLoaded = false;

export async function loadLibraryAlbums() {
    if (libAlbumsLoading || !libAlbumsHasMore) return;
    libAlbumsLoading = true;
    const view = $('library-albums');
    if (!libAlbumsLoaded) view.innerHTML = '<div class="empty-state">Loading albums...</div>';
    try {
        const data = await api.favoriteAlbums(LIB_PAGE, libAlbumsOffset);
        libAlbums = libAlbums.concat(data.albums);
        libAlbumsOffset += data.albums.length;
        libAlbumsHasMore = data.albums.length >= LIB_PAGE;
        libAlbumsLoaded = true;
        let html = `<div class="section-title section-title--flush">Favorite Albums (${libAlbums.length})</div>`;
        html += '<div class="album-grid">';
        for (const a of libAlbums) html += albumCard(a, artistLink(a.artist, a.artist_id));
        html += '</div>';
        if (libAlbumsHasMore) html += '<div class="empty-state scroll-sentinel" id="lib-albums-sentinel">Loading...</div>';
        view.innerHTML = html;
    } catch {
        view.innerHTML = '<div class="empty-state no-spinner">Failed to load albums</div>';
    } finally {
        libAlbumsLoading = false;
    }
}

export function libAlbumsWantsMore() { return libAlbumsLoaded && libAlbumsHasMore && !libAlbumsLoading; }
export function libArtistsWantsMore() { return libArtistsLoaded && libArtistsHasMore && !libArtistsLoading; }
export function favoritesWantMore() { return flags.favoritesLoaded && favoritesHasMore && !favoritesLoading; }
export function libAlbumsIsLoaded() { return libAlbumsLoaded; }
export function libArtistsIsLoaded() { return libArtistsLoaded; }
export function libPlaylistsIsLoaded() { return libPlaylistsLoaded; }
/* A playlist was created or filled: Library -> Playlists reloads on its next open. */
export function playlistsChanged() { libPlaylistsLoaded = false; }

export async function loadLibraryArtists() {
    if (libArtistsLoading || !libArtistsHasMore) return;
    libArtistsLoading = true;
    const view = $('library-artists');
    if (!libArtistsLoaded) view.innerHTML = '<div class="empty-state">Loading artists...</div>';
    try {
        const data = await api.favoriteArtists(LIB_PAGE, libArtistsOffset);
        libArtists = libArtists.concat(data.artists);
        libArtistsOffset += data.artists.length;
        libArtistsHasMore = data.artists.length >= LIB_PAGE;
        libArtistsLoaded = true;
        let html = `<div class="section-title section-title--flush">Favorite Artists (${libArtists.length})</div>`;
        html += '<div class="artist-grid">';
        for (const a of libArtists) {
            html += `<div class="artist-card" role="button" tabindex="0" data-action="open-artist" data-id="${a.id}">
                <img src="${img(a.image)}" alt="" loading="lazy">
                <div class="artist-name">${esc(a.name)}</div>
            </div>`;
        }
        html += '</div>';
        if (libArtistsHasMore) html += '<div class="empty-state scroll-sentinel" id="lib-artists-sentinel">Loading...</div>';
        view.innerHTML = html;
    } catch {
        view.innerHTML = '<div class="empty-state no-spinner">Failed to load artists</div>';
    } finally {
        libArtistsLoading = false;
    }
}

export async function loadLibraryPlaylists() {
    if (libPlaylistsLoaded) return;
    const view = $('library-playlists');
    view.innerHTML = '<div class="empty-state">Loading playlists...</div>';
    const plCard = (pl, sub) => `<div class="album-card" role="button" tabindex="0" data-action="open-playlist" data-id="${esc(String(pl.id))}" data-title="${esc(pl.name)}">
        <img src="${img(pl.image)}" alt="" loading="lazy" data-fbk="hide">
        <div class="album-name">${esc(pl.name)}</div>
        <div class="album-artist">${sub}</div>
    </div>`;
    const [own, followed] = await Promise.allSettled([api.playlists(), api.playlistsFollowed()]);
    if (own.status === 'rejected' && followed.status === 'rejected') {
        view.innerHTML = '<div class="empty-state no-spinner">Failed to load playlists</div>';
        return;
    }
    libPlaylistsLoaded = true;
    const ownPls = own.status === 'fulfilled' ? own.value.playlists || [] : [];
    const followedPls = followed.status === 'fulfilled' ? followed.value.playlists || [] : [];
    if (!ownPls.length && !followedPls.length) {
        view.innerHTML = '<div class="empty-state no-spinner">No playlists yet</div>';
        return;
    }
    let html = '';
    if (ownPls.length) {
        html += `<div class="section-title section-title--flush">Your Playlists (${ownPls.length})</div><div class="album-grid">`;
        for (const pl of ownPls) html += plCard(pl, `${pl.num_tracks} tracks`);
        html += '</div>';
    }
    if (followedPls.length) {
        html += `<div class="section-title section-title--flush" style="margin-top:1.5rem">Followed Playlists (${followedPls.length})</div><div class="album-grid">`;
        for (const pl of followedPls) html += plCard(pl, `${pl.creator ? esc(pl.creator) + ' · ' : ''}${pl.num_tracks} tracks`);
        html += '</div>';
    }
    view.innerHTML = html;
}

// --- Discover ---

export async function loadMixes() {
    const view = $('discover-mixes');
    view.innerHTML = '<div class="empty-state">Loading mixes...</div>';
    try {
        const data = await api.mixes();
        flags.mixesLoaded = true;
        let html = '<div class="section-title section-title--flush">Your Mixes</div><div class="album-grid">';
        data.mixes.forEach((m, idx) => {
            html += `<div class="album-card${idx === 0 ? ' album-card--featured' : ''}" role="button" tabindex="0" data-action="open-mix" data-id="${esc(String(m.id))}" data-title="${esc(m.title)}">
                <img src="${img(m.image)}" alt="" loading="lazy" data-fbk="hide">
                <div class="album-name">${esc(m.title)}</div>
                <div class="album-artist">${esc(m.sub_title)}</div>
            </div>`;
        });
        view.innerHTML = html + '</div>';
    } catch {
        view.innerHTML = '<div class="empty-state no-spinner">Failed to load mixes</div>';
    }
}

export async function loadBrowse() {
    const view = $('discover-browse');
    view.innerHTML = '<div class="empty-state">Loading browse content...</div>';
    try {
        const data = await api.browseHome();
        flags.browseLoaded = true;
        if (!data.categories || !data.categories.length) {
            view.innerHTML = '<div class="empty-state no-spinner">No browse content available</div>';
            return;
        }
        let html = '';
        for (const cat of data.categories) {
            html += `<div class="section-title">${esc(cat.title)}</div><div class="album-grid">`;
            for (const item of cat.items) html += renderBrowseCard(item);
            html += '</div>';
        }
        view.innerHTML = html;
    } catch {
        view.innerHTML = '<div class="empty-state no-spinner">Failed to load browse content</div>';
    }
}

export async function loadGenres() {
    const view = $('discover-genres');
    view.innerHTML = '<div class="empty-state">Loading genres...</div>';
    try {
        const data = await api.genres();
        flags.genresLoaded = true;
        if (!data.genres || !data.genres.length) {
            view.innerHTML = '<div class="empty-state no-spinner">No genres available</div>';
            return;
        }
        let html = '<div class="album-grid">';
        for (const g of data.genres) {
            html += `<div class="album-card genre-card" role="button" tabindex="0" data-action="open-genre" data-path="${esc(g.path || g.api_path)}" data-title="${esc(g.title)}">
                <img src="${img(g.image)}" alt="" loading="lazy" data-fbk="hide">
                <div class="album-name">${esc(g.title)}</div>
            </div>`;
        }
        view.innerHTML = html + '</div>';
    } catch {
        view.innerHTML = '<div class="empty-state no-spinner">Failed to load genres</div>';
    }
}

export function renderGenreView(data, fallbackTitle) {
    const view = $('results-view');
    let html = backLink;
    html += `<h2 class="content-heading">${esc(data.title || fallbackTitle)}</h2>`;
    if (!data.categories || !data.categories.length) {
        html += '<div class="empty-state no-spinner">No content available for this genre</div>';
    } else {
        for (const cat of data.categories) {
            html += `<div class="section-title">${esc(cat.title)}</div><div class="album-grid">`;
            for (const item of cat.items) html += renderBrowseCard(item);
            html += '</div>';
        }
    }
    view.innerHTML = html;
    animateViewEntrance(view);
}

// --- Queue ---

export function renderQueue() {
    const view = $('queue-view');
    const tracks = store.queue;
    if (!tracks.length) {
        view.innerHTML = '<div class="empty-state no-spinner">Queue is empty</div>';
        return;
    }
    // Select a row by index only when these rows are the status's queue.
    const activeIdx = store.queueInSync ? (store.status.track_index ?? -1) : -1;
    let html = `<div class="section-header">
        <div class="section-title section-title--inline">Queue (${tracks.length})</div>
        <div class="btn-group">
            <button class="btn-play-album" data-action="queue-play-all">Play All</button>
            <button class="btn-sm btn-text" data-action="save-pl-open" title="Save the queue to a Tidal playlist">Save</button>
            <button class="btn-sm btn-text" data-action="queue-clear">Clear</button>
        </div>
    </div>`;
    html += '<div class="track-list">';
    for (let i = 0; i < tracks.length; i++) {
        const t = tracks[i];
        const fav = store.isFav(t.id);
        html += `<div class="track-row${i === activeIdx ? ' playing' : ''}${t.unavailable ? ' track-unavailable' : ''}" id="queue-row-${i}" data-entry-row="${t.entry_id}"${t.unavailable ? ' aria-disabled="true"' : ''}>
            <span class="queue-num">${i + 1}</span>
            <div class="track-art-wrapper"><img class="track-art" src="${img(t.album_art)}" alt="" loading="lazy"></div>
            <div class="track-info">
                <div class="track-name">${esc(t.name)}${qualityBadge(t)}</div>
                <div class="track-artist-album">${artistLink(t.artist, t.artist_id)} &middot; ${albumLink(t.album, t.album_id)}</div>
            </div>
            <div class="track-duration">${fmtDuration(t.duration)}</div>
            <button class="btn-heart${fav ? ' favorited' : ''}" data-action="toggle-fav" data-id="${t.id}" title="Favorite" aria-label="Favorite"><span class="icon ${fav ? 'icon-heart-filled' : 'icon-heart'}"></span></button>
            <div class="track-actions">
                <button class="btn-sm" data-action="queue-play" data-entry="${t.entry_id}" title="Play" aria-label="Play"><span class="icon icon-play"></span></button>
                <button class="btn-sm btn-radio" data-action="play-radio" data-id="${t.id}" title="Play similar" aria-label="Play similar"><span class="icon icon-radio"></span></button>
                <button class="btn-sm queue-remove" data-action="queue-remove" data-entry="${t.entry_id}" title="Remove" aria-label="Remove from queue"><span class="icon icon-close"></span></button>
            </div>
        </div>`;
    }
    view.innerHTML = html + '</div>';
    lastHighlightIdx = activeIdx;
    if (activeIdx >= 0) {
        const row = $(`queue-row-${activeIdx}`);
        if (row) row.scrollIntoView({ block: 'center', behavior: 'smooth' });
    }
}

/* Cheap highlight sync when only the active index moved (no re-render). */
let lastHighlightIdx = -1;
export function updateQueueHighlight(idx) {
    if (idx === lastHighlightIdx) return;
    const oldRow = $(`queue-row-${lastHighlightIdx}`);
    if (oldRow) oldRow.classList.remove('playing');
    lastHighlightIdx = idx;
    const newRow = $(`queue-row-${idx}`);
    if (newRow) newRow.classList.add('playing');
}

// --- Local music ---

let localTracks = [];
export let localCurrentPath = '';

export async function loadLocalFolder(path) {
    localCurrentPath = path;
    flags.localLoaded = true;
    const content = $('local-content');
    content.innerHTML = '<div class="empty-state">Loading...</div>';
    renderLocalBreadcrumb(path);
    try {
        const data = await api.localBrowse(path);
        let html = '';
        localTracks = data.tracks;
        if (data.tracks.length) {
            html += `<div class="section-header">
                <div class="section-title section-title--inline">Tracks (${data.tracks.length})</div>
                <div class="btn-group">
                    <button class="btn-play-album" data-action="local-play-all">Play All</button>
                    <button class="btn-play-album" data-action="local-add-all">Add All</button>
                </div>
            </div>`;
            html += renderLocalTrackList(data.tracks);
        }
        if (data.folders.length) {
            if (data.tracks.length) html += '<div class="section-title">Folders</div>';
            html += '<div class="album-grid">';
            for (const f of data.folders) {
                html += `<div class="album-card local-folder-card" role="button" tabindex="0" data-action="open-local" data-path="${esc(f.path)}">
                    <div class="local-folder-icon">
                        <span class="icon icon-folder"></span>
                        ${f.art ? `<img src="${esc(f.art)}" alt="" loading="lazy" data-fbk="hide">` : ''}
                    </div>
                    <div class="album-name">${esc(f.name)}</div>
                </div>`;
            }
            html += '</div>';
        }
        if (!data.folders.length && !data.tracks.length) {
            html = '<div class="empty-state no-spinner">Empty folder</div>';
        }
        content.innerHTML = html;
        animateViewEntrance(content);
    } catch {
        content.innerHTML = '<div class="empty-state no-spinner">Failed to load folder</div>';
    }
}

function renderLocalBreadcrumb(path) {
    let html = `<span class="breadcrumb-item" role="button" tabindex="0" data-action="open-local" data-path="">Music</span>`;
    if (path) {
        const parts = path.split('/');
        for (let i = 0; i < parts.length; i++) {
            const subpath = parts.slice(0, i + 1).join('/');
            html += ` <span class="breadcrumb-sep">/</span> `;
            html += `<span class="breadcrumb-item" role="button" tabindex="0" data-action="open-local" data-path="${esc(subpath)}">${esc(parts[i])}</span>`;
        }
    }
    $('local-breadcrumb').innerHTML = html;
}

function renderLocalTrackList(tracks) {
    let html = '<div class="track-list">';
    for (let i = 0; i < tracks.length; i++) {
        const t = tracks[i];
        const badge = t.media_metadata_tags && t.media_metadata_tags.includes('LOSSLESS')
            ? ' <span class="quality-badge quality-lossless">FLAC</span>' : '';
        html += `<div class="track-row">
            <div class="local-track-icon">
                <span class="icon icon-lyrics"></span>
                ${t.album_art ? `<img src="${esc(t.album_art)}" alt="" loading="lazy" data-fbk="hide">` : ''}
            </div>
            <div class="track-info">
                <div class="track-name">${esc(t.name)}${badge}</div>
                <div class="track-artist-album">${esc(t.artist)} &middot; ${esc(t.album)}</div>
            </div>
            <div class="track-duration">${fmtDuration(t.duration)}</div>
            <div class="track-actions">
                <button class="btn-sm" data-action="local-play" data-index="${i}" title="Play now" aria-label="Play now"><span class="icon icon-play"></span></button>
                <button class="btn-sm" data-action="local-add" data-index="${i}" title="Add to queue" aria-label="Add to queue"><span class="icon icon-plus"></span></button>
            </div>
        </div>`;
    }
    return html + '</div>';
}

export function localTrackAt(i) { return localTracks[i]; }
export function allLocalTracks() { return localTracks; }

// --- YouTube --- (lookup state lives in core/youtube.js, shared with mobile)

export async function resolveYouTube() {
    const url = $('youtubeInput').value.trim();
    const content = $('youtube-content');
    if (!url) return;
    content.innerHTML = '<div class="empty-state">Looking up and matching tracks on Tidal...</div>';
    try {
        const status = await yt.resolve(url);
        if (status === 'stale') return;   // a newer lookup owns the view
        if (status === 'empty') {
            const note = yt.limitNote(yt.emptyResult());
            content.innerHTML = `<div class="empty-state no-spinner">No matches found on Tidal${note ? '. ' + esc(note) : ''}</div>`;
            return;
        }
        renderYouTubeResult();
    } catch (e) {
        content.innerHTML = `<div class="empty-state no-spinner">Lookup failed: ${esc(e.message || 'unknown error')}</div>`;
    }
}

function youtubePickerHtml(t, i) {
    let html = `<select class="youtube-picker" data-action-change="yt-pick" data-track-idx="${i}" aria-label="Choose match">`;
    for (let j = 0; j < t.matches.length; j++) {
        const m = t.matches[j];
        const label = `${m.artist} — ${m.name}${m.album ? ' (' + m.album + ')' : ''}`;
        html += `<option value="${j}"${j === t.picked ? ' selected' : ''}>${esc(label)}</option>`;
    }
    return html + '</select>';
}

function youtubeAltsButtonHtml(t, i) {
    return `<button class="btn-sm youtube-alts" data-action="yt-alts" data-track-idx="${i}" title="Choose another match" aria-label="Choose another match"${t.alts === 'loading' ? ' disabled' : ''}><span class="icon icon-chevron-down"></span></button>`;
}

function youtubeRowHtml(t, i) {
    const picked = t.matches[t.picked];
    const ctl = yt.rowControl(t);
    let html = `<div class="youtube-row">
        <div class="youtube-yt">
            <div class="youtube-yt-label">YouTube</div>
            <div class="youtube-yt-title">${esc(t.youtube_title)}</div>
        </div>
        <div class="youtube-match">
            <img src="${img(picked.album_art)}" alt="" data-fbk="hide">
            <div class="youtube-match-info">
                <div class="youtube-match-title">${esc(picked.name)}${picked.explicit ? ' <span class="explicit">E</span>' : ''}</div>
                <div class="youtube-match-artist">${esc(picked.artist)} — ${esc(picked.album)}</div>
            </div>`;
    if (ctl === 'select') html += youtubePickerHtml(t, i);
    else if (ctl === 'button') html += youtubeAltsButtonHtml(t, i);
    return html + `<button class="btn-sm" data-action="play-track" data-id="${picked.id}" title="Play" aria-label="Play"><span class="icon icon-play"></span></button>
            <button class="btn-sm" data-action="queue-track" data-id="${picked.id}" title="Add to queue" aria-label="Add to queue"><span class="icon icon-plus"></span></button>
        </div>
    </div>`;
}

function renderYouTubeResult() {
    const r = yt.result();
    if (!r) return;
    const content = $('youtube-content');
    const note = yt.limitNote(r);
    let html = `<div class="youtube-header">
        <div class="youtube-title">${esc(r.title)}</div>
        <div class="youtube-subtitle">${r.tracks.length} track${r.tracks.length === 1 ? '' : 's'} matched on Tidal${note ? ' · ' + esc(note) : ''}</div>
        <div class="youtube-actions">
            <button class="btn-play-album" data-action="yt-play-all"><span class="icon icon-play"></span> Play All</button>
            <button class="btn-play-album" data-action="yt-add-all">+ Add All to Queue</button>
        </div></div>`;
    html += '<div class="youtube-tracks">';
    for (let i = 0; i < r.tracks.length; i++) html += youtubeRowHtml(r.tracks[i], i);
    content.innerHTML = html + '</div>';
}

/** Click on a row's alternatives button: fetch on demand, then swap that one
 *  control in place (no list re-render, so focus and clicks survive). */
export async function youtubeLoadAlternatives(btn) {
    const i = parseInt(btn.dataset.trackIdx, 10);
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
    if (status === 'none') {
        toast('No other matches');
        btn.remove();
        return;
    }
    btn.insertAdjacentHTML('afterend', youtubePickerHtml(t, i));
    const sel = btn.nextElementSibling;
    btn.remove();
    sel.focus();
    try { sel.showPicker?.(); } catch { /* needs a user gesture on some browsers */ }
}

/** A pick changes only its own row; other rows (and any alternatives request
 *  still pending in them) keep their live controls. */
export function youtubePickMatch(trackIdx, pickedIdx, el) {
    const r = yt.result();
    if (!r || !r.tracks[trackIdx]) return;
    yt.pick(trackIdx, pickedIdx);
    const row = el && el.closest('.youtube-row');
    if (!row) { renderYouTubeResult(); return; }
    row.outerHTML = youtubeRowHtml(r.tracks[trackIdx], trackIdx);
}

export function youtubePickedTracks() {
    return yt.pickedTracks();
}
