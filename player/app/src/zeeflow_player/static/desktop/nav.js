// SPDX-License-Identifier: MIT
/* ============================================================
   ZeeFlow Player desktop — navigation. Tabs, sub-sections,
   the deep-view stack (album/artist/playlist/mix/genre), search
   routing, and server-side UI-state persistence (desktop-only —
   the mobile shell must never write UI state).

   Every deep navigation gets a fresh AbortController:
   navigating again cancels the in-flight loads, so two clicks
   can't race each other's innerHTML.
   ============================================================ */

import * as api from '../core/api.js';
import { parseTidalUrl } from '../core/format.js';
import * as views from './views.js';
import { viewState } from './views.js';

const $ = (id) => document.getElementById(id);

const TABS = ['results', 'library', 'discover', 'local', 'youtube', 'queue'];

export let currentLibrarySection = 'tracks';
export let currentDiscoverSection = 'mixes';

let viewStack = [];
let currentUiView = null;   // {type, id/path, title/query} of the deep view
let restoringState = false;

// --- Navigation abort: one controller per deep navigation ---

let navCtrl = null;

function newNavSignal() {
    if (navCtrl) navCtrl.abort();
    navCtrl = new AbortController();
    return navCtrl.signal;
}

// --- Tabs ---

export function showTab(tab) {
    for (const t of TABS) {
        $(`tab-${t}`).classList.toggle('active', t === tab);
        $(`${t}-view`).style.display = t === tab ? '' : 'none';
    }
    if (tab === 'queue') views.renderQueue();
    if (tab === 'library' && !views.flags.favoritesLoaded && currentLibrarySection === 'tracks') views.loadFavorites();
    // a queue save made the list stale: reload it when the section is the one shown
    if (tab === 'library' && currentLibrarySection === 'playlists' && !views.libPlaylistsIsLoaded()) views.loadLibraryPlaylists();
    if (tab === 'discover' && !views.flags.mixesLoaded && currentDiscoverSection === 'mixes') views.loadMixes();
    if (tab === 'local' && !views.flags.localLoaded) views.loadLocalFolder('');
    // Only clear the deep view when the user directly clicks a tab (not while
    // navigating into a deep view or restoring saved state)
    if (!restoringState && tab !== 'results') currentUiView = null;
    saveUiState();
}

function activeTab() {
    for (const t of TABS) if ($(`tab-${t}`).classList.contains('active')) return t;
    return 'results';
}

export function showLibrarySection(section) {
    currentLibrarySection = section;
    for (const s of ['tracks', 'albums', 'artists', 'playlists']) {
        $(`lib-tab-${s}`).classList.toggle('active', s === section);
        $(`library-${s}`).style.display = s === section ? '' : 'none';
    }
    if (section === 'tracks' && !views.flags.favoritesLoaded) views.loadFavorites();
    if (section === 'albums' && !views.libAlbumsIsLoaded()) views.loadLibraryAlbums();
    if (section === 'artists' && !views.libArtistsIsLoaded()) views.loadLibraryArtists();
    if (section === 'playlists' && !views.libPlaylistsIsLoaded()) views.loadLibraryPlaylists();
    saveUiState();
}

export function showDiscoverSection(section) {
    currentDiscoverSection = section;
    for (const s of ['mixes', 'browse', 'genres']) {
        $(`disc-tab-${s}`).classList.toggle('active', s === section);
        $(`discover-${s}`).style.display = s === section ? '' : 'none';
    }
    if (section === 'mixes' && !views.flags.mixesLoaded) views.loadMixes();
    if (section === 'browse' && !views.flags.browseLoaded) views.loadBrowse();
    if (section === 'genres' && !views.flags.genresLoaded) views.loadGenres();
    saveUiState();
}

// --- Deep-view stack ---

function pushCurrentView() {
    const uiView = currentUiView;
    const fromTab = activeTab();
    if (viewState.artistView) {
        viewStack.push({ type: 'artist', data: viewState.artistView, uiView, fromTab });
    } else if (viewState.albumView) {
        viewStack.push({ type: 'album', data: viewState.albumView, uiView, fromTab });
    } else {
        viewStack.push({ type: 'origin', uiView, fromTab });
    }
    if (viewStack.length > 10) viewStack.shift();
}

function renderSearchOrEmpty() {
    if (viewState.searchResults) views.renderSearchResults();
    else $('results-view').innerHTML = '<div class="empty-state no-spinner">Search for music to get started</div>';
}

export function goBack() {
    if (navCtrl) navCtrl.abort();   // a view still loading must not come up over the one shown now
    viewState.albumView = null;
    viewState.artistView = null;
    if (viewStack.length > 0) {
        const prev = viewStack.pop();
        currentUiView = prev.uiView || null;
        if (prev.type === 'album') {
            viewState.albumView = prev.data;
            if (prev.data.album) views.renderAlbumView(prev.data);
            else views.renderCollectionView(prev.data);
        } else if (prev.type === 'artist') {
            viewState.artistView = prev.data;
            views.renderArtistView(prev.data);
        } else {
            if (prev.fromTab && prev.fromTab !== 'results') {
                showTab(prev.fromTab);
                saveUiState();
                return;
            }
            renderSearchOrEmpty();
        }
    } else {
        currentUiView = viewState.searchResults
            ? { type: 'search', query: viewState.searchQuery } : null;
        renderSearchOrEmpty();
    }
    saveUiState();
}

// --- Deep-view loaders ---

function beginDeepView(uiView, loadingText) {
    pushCurrentView();
    showTab('results');
    currentUiView = uiView;
    saveUiState();
    $('results-view').innerHTML = `${views.backLink}<div class="empty-state">${loadingText}</div>`;
    viewState.albumView = null;
    viewState.artistView = null;
    return newNavSignal();
}

function deepViewFail(msg) {
    $('results-view').innerHTML = `${views.backLink}<div class="empty-state no-spinner">${msg}</div>`;
}

export async function openAlbum(id) {
    const signal = beginDeepView({ type: 'album', id }, 'Loading album...');
    try {
        const data = await api.album(id, { signal });
        viewState.albumView = data;
        views.renderAlbumView(data);
        views.loadAlbumExtras(id, signal);   // background, non-blocking
    } catch (e) {
        if (signal.aborted) return;
        deepViewFail('Failed to load album');
    }
}

export async function openArtist(id) {
    const signal = beginDeepView({ type: 'artist', id }, 'Loading artist...');
    try {
        // allSettled: one failed sub-request degrades the section, it
        // doesn't blank the whole artist view. The artist info itself is the
        // only hard requirement.
        const [info, tracks, albums, singles, similar] = await Promise.allSettled([
            api.artist(id, { signal }),
            api.artistTopTracks(id, 10, 0, { signal }),
            api.artistAlbums(id, 50, 0, { signal }),
            api.artistSingles(id, 50, 0, { signal }),
            api.artistSimilar(id, { signal }),
        ]);
        if (info.status === 'rejected') throw info.reason;
        signal.throwIfAborted();   // allSettled hides an abort that came after the info
        const val = (r, key) => r.status === 'fulfilled' ? (r.value[key] || []) : [];
        const data = {
            info: info.value,
            tracks: val(tracks, 'tracks'),
            albums: val(albums, 'albums'),
            albumsHasMore: val(albums, 'albums').length >= 50,
            singles: val(singles, 'albums'),
            singlesHasMore: val(singles, 'albums').length >= 50,
            similar: val(similar, 'artists'),
        };
        viewState.artistView = data;
        views.renderArtistView(data);
    } catch (e) {
        if (signal.aborted) return;
        deepViewFail('Failed to load artist');
    }
}

export async function openPlaylist(id, title) {
    const signal = beginDeepView({ type: 'playlist', id, title }, 'Loading playlist...');
    try {
        const data = await api.playlistTracks(id, { signal });
        viewState.albumView = {
            title: data.name || title, subtitle: '', image: data.image || '',
            description: data.description || '', tracks: data.tracks,
        };
        views.renderCollectionView(viewState.albumView);
    } catch (e) {
        if (signal.aborted) return;
        deepViewFail('Failed to load playlist');
    }
}

export async function openMix(id, title) {
    const signal = beginDeepView({ type: 'mix', id, title }, 'Loading mix...');
    try {
        const data = await api.mixTracks(id, { signal });
        viewState.albumView = {
            title: data.title || title, subtitle: data.sub_title || '',
            image: '', description: '', tracks: data.tracks,
        };
        views.renderCollectionView(viewState.albumView);
    } catch (e) {
        if (signal.aborted) return;
        deepViewFail('Failed to load mix tracks');
    }
}

export async function openGenre(path, title) {
    const signal = beginDeepView({ type: 'genre', path, title }, 'Loading genre...');
    try {
        const data = await api.genreContent(path, { signal });
        views.renderGenreView(data, title);
    } catch (e) {
        if (signal.aborted) return;
        deepViewFail('Failed to load genre content');
    }
}

// --- Search ---

export async function doSearch() {
    const q = $('searchInput').value.trim();
    if (!q) return;

    // Direct Tidal URL or UUID — route straight to the right view
    const link = parseTidalUrl(q);
    if (link) {
        if (link.type === 'playlist') return openPlaylist(link.id, '');
        if (link.type === 'mix') return openMix(link.id, '');
        if (link.type === 'album') return openAlbum(link.id);
        if (link.type === 'artist') return openArtist(link.id);
        if (link.type === 'track') { api.playTrack(link.id).catch(() => {}); return; }
    }

    showTab('results');
    viewState.albumView = null;
    viewState.artistView = null;
    viewStack = [];
    $('results-view').innerHTML = '<div class="empty-state">Searching...</div>';
    const signal = newNavSignal();
    try {
        const data = await api.search(q, { signal });
        viewState.searchResults = data;
        viewState.searchQuery = q;
        views.resetSearchPaging();
        currentUiView = { type: 'search', query: q };
        saveUiState();
        views.renderSearchResults();
    } catch (e) {
        if (signal.aborted) return;
        $('results-view').innerHTML = '<div class="empty-state no-spinner">Search failed</div>';
    }
}

// --- Infinite scroll for the library tab ---

export function onMainScroll() {
    if ($('library-view').style.display === 'none') return;
    const near = (id) => {
        const s = $(id);
        return s && s.getBoundingClientRect().top < window.innerHeight + 200;
    };
    if (currentLibrarySection === 'tracks' && views.favoritesWantMore() && near('fav-sentinel')) views.loadFavorites();
    if (currentLibrarySection === 'albums' && views.libAlbumsWantsMore() && near('lib-albums-sentinel')) views.loadLibraryAlbums();
    if (currentLibrarySection === 'artists' && views.libArtistsWantsMore() && near('lib-artists-sentinel')) views.loadLibraryArtists();
}

// --- Server-side UI-state persistence (desktop-only invariant) ---

let uiSaveTimer = null;

export function saveUiState() {
    if (restoringState) return;
    clearTimeout(uiSaveTimer);
    uiSaveTimer = setTimeout(() => {
        api.uiStateSet({
            tab: activeTab(),
            library_section: currentLibrarySection,
            discover_section: currentDiscoverSection,
            local_path: views.localCurrentPath,
            view: currentUiView,
        }).catch(() => {});
    }, 300);
}

export async function restoreUiState() {
    try {
        const s = await api.uiStateGet();
        if (!s || !s.tab) return;
        restoringState = true;
        showTab(s.tab);
        if (s.tab === 'library' && s.library_section) showLibrarySection(s.library_section);
        if (s.tab === 'discover' && s.discover_section) showDiscoverSection(s.discover_section);
        if (s.tab === 'local' && s.local_path !== undefined) views.loadLocalFolder(s.local_path);
        if (s.view) {
            if (s.view.type === 'artist' && s.view.id) await openArtist(s.view.id);
            else if (s.view.type === 'album' && s.view.id) await openAlbum(s.view.id);
            else if (s.view.type === 'playlist' && s.view.id) await openPlaylist(s.view.id, s.view.title || '');
            else if (s.view.type === 'mix' && s.view.id) await openMix(s.view.id, s.view.title || '');
            else if (s.view.type === 'genre' && s.view.path) await openGenre(s.view.path, s.view.title || '');
            else if (s.view.type === 'search' && s.view.query) {
                $('searchInput').value = s.view.query;
                await doSearch();
            }
        }
        restoringState = false;
        currentUiView = s.view || null;
    } catch {
        restoringState = false;
    }
}
