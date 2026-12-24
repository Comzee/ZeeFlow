// SPDX-License-Identifier: MIT
// App-level banners: Tidal degraded mode, server connection lost, and the host's (core/host.js).
// They sit in normal flow at the top of <body> (both shells' bodies are flex
// columns; the CSS gives .app-banner order -1), so they push the header and
// screens down instead of covering them, and two banners stack instead of
// overlapping. --banner-h on <html> holds their total height for the few
// fixed-position layers (mobile now-playing sheet) that must clear them.

const ro = typeof ResizeObserver === 'function' ? new ResizeObserver(syncHeight) : null;

function syncHeight() {
    let h = 0;
    for (const el of document.querySelectorAll('body > .app-banner')) h += el.offsetHeight;
    document.documentElement.style.setProperty('--banner-h', `${h}px`);
}

export function showBanner(id, text) {
    let el = document.getElementById(id);
    if (!el) {
        el = document.createElement('div');
        el.id = id;
        el.className = 'app-banner';
        el.setAttribute('role', 'status');
        document.body.appendChild(el);
        if (ro) ro.observe(el);
    }
    if (el.textContent !== text) el.textContent = text;
    syncHeight();
}

export function hideBanner(id) {
    const el = document.getElementById(id);
    if (!el) return;
    if (ro) ro.unobserve(el);
    el.remove();
    syncHeight();
}
