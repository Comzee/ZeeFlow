// SPDX-License-Identifier: MIT
/* ============================================================
   ZeeFlow Player — what both shells show about the host: its
   outputs, its faults, and who controls it.
   ============================================================ */

import * as api from './api.js';
import { askUser } from './ask.js';
import { showBanner, hideBanner } from './banner.js';
import { toast } from './dom.js';
import { faultNote, memoryNote, playRefused } from './preload.js';

/* Another player holds the host: the server refuses our command, and only the user may take over. */
api.setTakeoverQuestion(() => askUser(
    'Another player controls the host. Take over from it?', 'Take over'));

let refused = null;   // the last status's playRefused, null before the first one

/** Banners from a status payload; `outputs` from createOutputs. Runs on every tick: showing and hiding are idempotent. */
export function syncHostBanners(s, outputs) {
    const label = (name) => outputs.get(name)?.label || name;
    const why = playRefused(s, label);
    if (why && refused !== null && why !== refused) toast(why, 8000);   // once: the banner below stays
    refused = why;
    const fault = faultNote(s, label);
    if (fault) showBanner('host-banner', fault);
    else hideBanner('host-banner');
    if (s && s.host_session === 'other') {
        showBanner('session-banner', `${s.host_client || 'Another player'} controls the host. A command here asks before it takes over.`);
    } else hideBanner('session-banner');
    const note = memoryNote(s, outputs.get(s && s.active_output), label);
    if (note) showBanner('memory-banner', note);
    else hideBanner('memory-banner');
}

/** A new installation has no host yet; say what to do. Answers GET /api/host. */
export async function checkHost() {
    const h = await api.getHost({ silent: true });
    if (h.configured) hideBanner('nohost-banner');
    else showBanner('nohost-banner', 'No host is set. Put its address in HOST_URL and start the player again.');
    return h;
}

const RELOAD_MS = 5000;

/** The outputs, from the host through the server. The list is empty and the limits are null until
 *  the host answered once, so it is loaded again while the active output is not fully known. */
export function createOutputs(onChange) {
    let list = [], loadedAt = 0, loading = false, timer = null;
    const get = (name) => list.find((o) => o.name === name);

    async function load() {
        if (loading) return;
        loading = true;
        loadedAt = Date.now();
        try {
            list = (await api.getOutputs({ silent: true })).outputs || [];
            onChange(list);
        } catch { /* asked again on a later status */ } finally { loading = false; }
    }

    return {
        load,
        get,
        status(s) {
            if (s.active_output == null) return;
            const o = get(s.active_output);
            const known = o && (s.volume == null || o.max_db != null);
            clearTimeout(timer);
            if (!known) timer = setTimeout(load, Math.max(0, loadedAt + RELOAD_MS - Date.now()));
        },
    };
}
