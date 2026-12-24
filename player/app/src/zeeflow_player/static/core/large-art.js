// SPDX-License-Identifier: MIT
/* ============================================================
   ZeeFlow Player — the large album art of both pages. An <img>
   keeps its old picture until a new address has loaded, so the
   large one is loaded beside it and shown when it is there.
   ============================================================ */

import { PH } from './format.js';

function loadPicture(url) {
    const picture = new Image();
    picture.src = url;
    return picture.decode();
}

/** show(src, isLarge) puts a picture on the page. */
export function createLargeArt(show, load = loadPicture) {
    let turn = 0;   // a picture that arrives after the next open or a close is dropped
    return {
        /** `ready`: a cover of the same album that has loaded already, shown until `large` is there. */
        async open(large, ready) {
            const mine = ++turn;
            show(ready || PH, ready === large);
            if (ready === large) return;
            try { await load(large); } catch { return; }   // what is shown stays
            if (mine === turn) show(large, true);
        },
        close() {
            turn++;
            show(PH, false);
        },
    };
}

/** The address of the picture `img` shows, '' while it has none or still loads. */
export const loadedSrc = (img) => (img && img.complete && img.naturalWidth ? img.getAttribute('src') : '');
