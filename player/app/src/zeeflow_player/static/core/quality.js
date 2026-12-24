// SPDX-License-Identifier: MIT
/* ============================================================
   ZeeFlow Player — the audio quality, shared by both pages.
   A read that began before a toggle tells the choice before it:
   its answer is dropped.
   ============================================================ */

/** get() and set(quality) answer {quality}; show(quality) puts it on the page. */
export function createQuality({ get, set, show }) {
    let current = null;   // not known yet
    let turn = 0;

    async function load() {
        const mine = ++turn;
        try {
            const { quality } = await get();
            if (mine === turn) show(current = quality);
        } catch { /* no TIDAL login */ }
    }

    return {
        load,
        /** The new quality, null when it was refused. */
        async toggle() {
            turn++;
            try {
                current = (await set(current === 'hi_res' ? 'lossless' : 'hi_res')).quality;
            } catch {
                load();   // in place of the one that was dropped
                return null;
            }
            show(current);
            return current;
        },
    };
}
