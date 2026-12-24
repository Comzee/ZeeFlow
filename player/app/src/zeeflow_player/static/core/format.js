// SPDX-License-Identifier: MIT
/* ============================================================
   ZeeFlow Player — shared formatting helpers. DOM-free:
   pure string in, string out. Used by both shells.

   Escaping contract: esc() escapes &<>"' so it is safe in
   BOTH text content and double-quoted attribute values. There is
   no "escape for JS inside an attribute" helper, because code
   never goes in attributes; interactive elements carry
   data-action/data-* and are handled by event delegation.
   ============================================================ */

export function esc(s) {
    if (s == null) return '';
    return String(s)
        .replaceAll('&', '&amp;')
        .replaceAll('<', '&lt;')
        .replaceAll('>', '&gt;')
        .replaceAll('"', '&quot;')
        .replaceAll("'", '&#39;');
}

/* Escape HTML but keep literal <br> tags from upstream text (bios/reviews). */
export function escPreserveBr(s) {
    return esc(s).replace(/&lt;br\s*\/?\s*&gt;/gi, '<br>');
}

export function fmtDuration(s) {
    s = s || 0;
    const m = Math.floor(s / 60);
    const sec = Math.floor(s % 60);
    return m + ':' + String(sec).padStart(2, '0');
}

/* 1x1 transparent placeholder for missing artwork: carries no colour of its
   own, so the empty sleeve is the shell's surface token (each shell styles
   img[src^="data:image/svg+xml"]). */
export const PH = "data:image/svg+xml,%3Csvg%20xmlns=%22http://www.w3.org/2000/svg%22%20viewBox=%220%200%201%201%22/%3E";

export function img(src) { return src ? esc(src) : PH; }

/* Track quality badge from Tidal metadata tags; cls is the shell's badge class. */
export function qualityBadge(t, cls = 'track-quality') {
    const tags = (t && t.media_metadata_tags) || [];
    if (tags.includes('HIRES_LOSSLESS')) return `<span class="${cls} hires">Hi-Res</span>`;
    if (tags.includes('LOSSLESS')) return `<span class="${cls}">FLAC</span>`;
    return '';
}

export function albumVersionLabel(v) {
    return v ? ` <span class="album-version">(${esc(v)})</span>` : '';
}

/* Variant chips that disambiguate Tidal's duplicate album listings
   (explicit/clean x hi-res/lossless/atmos). Returns '' when nothing is
   known; shells style .art-badge and place the row (cover overlay or
   header). */
export function albumBadges(a) {
    const tags = (a && a.media_metadata_tags) || [];
    const chips = [];
    if (tags.includes('HIRES_LOSSLESS')) chips.push('<span class="art-badge hires">Hi-Res</span>');
    else if (tags.includes('LOSSLESS')) chips.push('<span class="art-badge">FLAC</span>');
    if (tags.includes('DOLBY_ATMOS')) chips.push('<span class="art-badge">Atmos</span>');
    if (a && a.explicit) chips.push('<span class="art-badge explicit" title="Explicit">E</span>');
    return chips.join('');
}

/* "48 kHz" / "44.1 kHz" / "176.4 kHz" — no trailing ".0". */
export function fmtSampleRate(sr) {
    return sr >= 1000 ? `${+(sr / 1000).toFixed(1)} kHz` : `${sr} Hz`;
}

/* The badge text for a stream_info, or '' when unknown.
   Tidal streams: "24-bit / 96.0kHz" (unchanged).
   Local files carry codec + bitrate too: "FLAC · 24-bit · 48 kHz · 1,841 kbps",
   "MP3 · 48 kHz · 198 kbps" (lossy formats have no bit depth of their own). */
export function streamInfoText(si) {
    if (!si) return '';
    if (si.codec) return localAudioParts(si).join(' · ');
    if (!si.bit_depth && !si.sample_rate) return '';
    const parts = [];
    if (si.bit_depth) parts.push(`${si.bit_depth}-bit`);
    if (si.sample_rate) {
        const sr = si.sample_rate;
        parts.push(sr >= 1000 ? (sr / 1000).toFixed(1) + 'kHz' : sr + 'Hz');
    }
    return parts.join(' / ');
}

/* [codec, "24-bit", "48 kHz", "1,841 kbps"] for a local file's stream_info
   (any missing value is skipped). */
export function localAudioParts(si) {
    const parts = [];
    if (si.codec) parts.push(si.codec);
    if (si.bit_depth) parts.push(`${si.bit_depth}-bit`);
    if (si.sample_rate) parts.push(fmtSampleRate(si.sample_rate));
    if (si.bitrate) parts.push(`${Number(si.bitrate).toLocaleString('en-US')} kbps`);
    return parts;
}

export function isHires(si) {
    if (!si || si.lossless === false) return false;   // lossy local file
    return !!((si.bit_depth && si.bit_depth > 16) ||
              (si.sample_rate && si.sample_rate > 44100));
}

/* Tidal musical-key values ("Eb", "C#", "CSharp") → notation ("E♭", "C♯"). */
export function formatKey(key) {
    if (!key) return '';
    return String(key)
        .replace(/Sharp/g, '♯')
        .replace(/Flat/g, '♭')
        .replace(/#/g, '♯')
        .replace(/^([A-G])b/, '$1♭');
}

/* Tidal URLs / raw UUIDs pasted into the search box. */
export function parseTidalUrl(q) {
    let m;
    m = q.match(/tidal\.com\/(?:browse\/)?(playlist|mix)\/([0-9a-f-]{36})/i);
    if (m) return { type: m[1], id: m[2] };
    m = q.match(/tidal\.com\/(?:browse\/)?(album|artist|track)\/(\d+)/i);
    if (m) return { type: m[1], id: parseInt(m[2]) };
    if (/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(q))
        return { type: 'playlist', id: q };
    return null;
}

/* Tidal [wimpLink ...] markup in bios/reviews -> escaped HTML with
   data-action navigation links (handled by the shell's delegation table). */
export function parseWimpLinks(text, linkClass = 'artist-link') {
    if (!text) return '';
    const parts = [];
    const re = /\[wimpLink\s+(artistId|albumId|trackId)="(\d+)"\](.*?)\[\/wimpLink\]/g;
    let match, lastIdx = 0;
    while ((match = re.exec(text)) !== null) {
        if (match.index > lastIdx) parts.push(escPreserveBr(text.slice(lastIdx, match.index)));
        const [, type, id, name] = match;
        if (type === 'artistId') {
            parts.push(`<a class="${linkClass}" href="#" data-action="open-artist" data-id="${id}">${esc(name)}</a>`);
        } else if (type === 'albumId') {
            parts.push(`<a class="${linkClass}" href="#" data-action="open-album" data-id="${id}">${esc(name)}</a>`);
        } else {
            parts.push(esc(name));
        }
        lastIdx = re.lastIndex;
    }
    if (lastIdx < text.length) parts.push(escPreserveBr(text.slice(lastIdx)));
    return parts.join('')
        .replace(/\[wimpLink[^\]]*\]/g, '')
        .replace(/\[\/wimpLink\]/g, '')
        .replace(/\n/g, '<br>');
}

/* The toast after a queue save (POST /api/queue/save-to-playlist's answer), plain text:
   `Saved 42 tracks to "Name"` (or `Added … to` for an existing playlist), then the local
   tracks skipped and the tracks not added, each only when there are any. */
export function savedToPlaylistText(res) {
    const n = (k, one, many) => `${k} ${k === 1 ? one : many}`;
    const name = (res.playlist && res.playlist.name) || 'playlist';
    let msg = `${res.created ? 'Saved' : 'Added'} ${n(res.added, 'track', 'tracks')} to "${name}"`;
    const extra = [];
    if (res.skipped_local) extra.push(`${n(res.skipped_local, 'local track', 'local tracks')} skipped`);
    if (res.not_added) extra.push(`${res.not_added} not added (already there or unavailable)`);
    return extra.length ? `${msg}; ${extra.join(', ')}` : msg;
}
