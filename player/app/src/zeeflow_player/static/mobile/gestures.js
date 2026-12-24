// SPDX-License-Identifier: MIT
/* ============================================================
   ZeeFlow Player mobile — album-art gestures + full-screen art viewer.
   Shell-specific DOM code (mobile only), kept out of static/core/.

   initArtSwipe(): pointer-driven swipe recognition on the now-playing art
   surface (left/right/up/down). Taps are NOT handled here: they stay a
   data-action click dispatched by core/dom.js bindActions. A swipe that
   was recognised swallows the click that mouse input would still fire.
   Motion per direction:
     left/right  art follows 1:1 (fading a little); a commit flies it off
                 that side, and arrive() — called by main.js when the track
                 really changes — brings the new cover in from the far side.
                 A refused direction (end of queue) rubber-bands and
                 bounces back.
     down        the whole sheet follows the finger; a commit lets it carry
                 on down (closeNowPlaying), otherwise it springs back.
     up          the art lifts against resistance; a commit hands off to
                 actions.up (main.js slides the sheet up, off to the queue).

   initSheetDrag(): the header row (grabber) drags the sheet down the same way.

   initArtViewer(): in-app image viewer with its own two-pointer
   pinch-zoom + drag-pan (the viewport meta disables native page zoom).
   Opens by growing out of the now-playing art, drag down/up at fit size to
   dismiss, double-tap toggles 2.5x.

   Heartbeat note: nothing here is called on the ~1 Hz status tick except
   viewer.sync(url), which only writes src when the URL really changed, and
   swipe.arrive(), which main.js calls only when the track id changed.
   No setInterval; requestAnimationFrame only while a drag is in flight;
   one-shot setTimeouts only as fallbacks for transitionend.
   ============================================================ */

import { createLargeArt, loadedSrc } from '../core/large-art.js';

const SLOP = 10;            // px before a press becomes a swipe candidate
const DISTANCE = 64;        // px of travel that commits a swipe
const FLICK_MIN = 28;       // px: shorter flicks commit if fast enough
const FLICK_SPEED = 0.5;    // px/ms
const RUBBER = 44;          // px: max travel of a refused (end-of-queue) drag

// Rubber band: ~1:4 near the start, saturating at RUBBER px.
const rubber = (m) => RUBBER * Math.tanh(m / (RUBBER * 4));
const reflow = (el) => void el.offsetWidth;

/* Sheet drag-follow, shared by the art swipe (down) and the header grabber.
   The inline transform is always cleared in the same frame the `open` class
   is toggled, so the class transition starts from the dragged position. */
function sheetFollower(sheet) {
    return {
        move(y) {
            sheet.classList.add('np-sheet-drag');
            sheet.style.transform = y > 0 ? `translateY(${y}px)` : '';
        },
        release() {
            if (!sheet.classList.contains('np-sheet-drag')) return;
            sheet.classList.remove('np-sheet-drag');
            sheet.style.transform = '';          // springs back via .nowplaying's transition
        },
    };
}

/**
 * surface: element receiving pointer events (touch-action: none in CSS)
 * art: element that follows the finger (inline transform/opacity only)
 * sheet: the now-playing sheet (follows a downward drag)
 * actions: { left, right, up, down } -> fn; a missing/refused direction
 *   (canLeft()/canRight() false) just springs back.
 * Returns { arrive() }: call when the playing track changed.
 */
export function initArtSwipe({ surface, art, sheet, actions, canLeft = () => true, canRight = () => true }) {
    let pid = null;           // active pointer
    let cancelled = false;    // a 2nd pointer landed: ignore until all are up
    let down = 0;             // pointers currently down on the surface
    let sx = 0, sy = 0, t0 = 0;
    let axis = null;          // 'x' | 'y' once past the slop
    let mx = 0, my = 0;       // raw finger travel
    let raf = 0;
    let swipedAt = -1e9;
    let away = null;          // { side, t, timer } while the art is off-screen after a next/prev
    const follow = sheetFollower(sheet);

    const setArt = (cls, transform, opacity) => {
        art.classList.remove('np-art-settle', 'np-art-bounce', 'np-art-fly', 'np-art-snap');
        if (cls) art.classList.add(cls);
        art.style.transform = transform;
        art.style.opacity = opacity;
    };
    const paint = () => {
        raf = 0;
        if (axis === 'x') {
            const ok = mx < 0 ? canLeft() : canRight();
            if (ok) {
                const w = art.offsetWidth || 320;
                setArt('', `translateX(${mx}px)`, String(1 - 0.35 * Math.min(1, Math.abs(mx) / w)));
            } else {
                setArt('', `translateX(${rubber(mx)}px)`, '');
            }
        } else if (axis === 'y') {
            if (my > 0) { setArt('', '', ''); follow.move(my); }
            else {
                follow.release();
                const lift = -rubber(-my * 1.6);
                setArt('', `translateY(${lift}px) scale(${1 - 0.04 * Math.min(1, -my / DISTANCE)})`, '');
            }
        }
    };
    const restore = (refused) => {
        if (raf) { cancelAnimationFrame(raf); raf = 0; }
        follow.release();
        setArt(refused ? 'np-art-bounce' : 'np-art-settle', '', '');
    };

    // next/prev: fly the cover out, bring the new one in once the track changes
    const enter = () => {
        if (!away) return;
        const { side, timer } = away;
        away = null;
        clearTimeout(timer);
        const from = side === 'left' ? 1 : -1;            // swiped left -> new cover comes from the right
        setArt('np-art-snap', `translateX(${from * Math.round(window.innerWidth * 0.35)}px)`, '0');
        reflow(art);
        setArt('np-art-settle', '', '');
    };
    const flyOut = (side) => {
        const to = side === 'left' ? -1 : 1;
        setArt('np-art-fly', `translateX(${to * (window.innerWidth + 40)}px)`, '0');
        // Fallback: the track never changed (error, same id) -> bring the cover back anyway.
        away = { side, t: performance.now(), timer: setTimeout(enter, 1800) };
    };
    function arrive() {
        if (!away) return;
        // Let the fly-out finish, then wait (briefly) for the new cover to decode.
        const wait = Math.max(0, 190 - (performance.now() - away.t));
        clearTimeout(away.timer);
        away.timer = setTimeout(() => {
            let done = false;
            const go = () => { if (!done) { done = true; enter(); } };
            if (art.decode) art.decode().then(go, go);
            away && (away.timer = setTimeout(go, 600));
        }, wait);
    }
    const land = () => {           // a new press while the cover is away: show it now
        if (!away) return;
        clearTimeout(away.timer);
        away = null;
        setArt('np-art-snap', '', '');
    };

    // Mouse drags still fire `click` on the element they end on; touch does not.
    surface.addEventListener('click', (e) => {
        if (performance.now() - swipedAt < 400) { e.stopPropagation(); e.preventDefault(); }
    }, true);

    surface.addEventListener('pointerdown', (e) => {
        down++;
        if (down > 1) {                       // second finger: not a swipe
            if (axis) restore(false);
            cancelled = true;
            pid = null; axis = null;
            return;
        }
        if (e.button !== 0) { cancelled = true; return; }
        cancelled = false;
        land();
        pid = e.pointerId; sx = e.clientX; sy = e.clientY; t0 = e.timeStamp;
        axis = null; mx = my = 0;
    });

    surface.addEventListener('pointermove', (e) => {
        if (cancelled || e.pointerId !== pid) return;
        mx = e.clientX - sx; my = e.clientY - sy;
        if (!axis) {
            if (Math.hypot(mx, my) < SLOP) return;
            axis = Math.abs(mx) > Math.abs(my) ? 'x' : 'y';
            // Capture only once it is a swipe, so a plain tap keeps its natural click target.
            try { surface.setPointerCapture(e.pointerId); } catch (_) {}
        }
        if (!raf) raf = requestAnimationFrame(paint);
    });

    const finish = (e, commit) => {
        down = Math.max(0, down - 1);
        if (cancelled) { if (down === 0) cancelled = false; return; }
        if (e.pointerId !== pid) return;
        const fx = e.clientX - sx, fy = e.clientY - sy;
        const wasAxis = axis;
        const dt = Math.max(1, e.timeStamp - t0);
        pid = null; axis = null;
        if (raf) { cancelAnimationFrame(raf); raf = 0; }
        if (!wasAxis) return;                  // never left the slop: a tap
        swipedAt = performance.now();
        const d = wasAxis === 'x' ? fx : fy;
        const fast = Math.abs(d) >= FLICK_MIN && Math.abs(d) / dt >= FLICK_SPEED;
        let dir = null;
        if (commit && (Math.abs(d) >= DISTANCE || fast)) {
            dir = wasAxis === 'x' ? (d < 0 ? 'left' : 'right') : (d < 0 ? 'up' : 'down');
        }
        if (dir === 'left' || dir === 'right') {
            if (!(dir === 'left' ? canLeft() : canRight())) { restore(true); return; }
            follow.release();
            flyOut(dir);
            actions[dir]();
            return;
        }
        if (!dir) {
            const refused = wasAxis === 'x' && !(fx < 0 ? canLeft() : canRight());
            restore(refused);
            return;
        }
        // up / down: clear the sheet's inline transform in the same frame the action toggles `open`
        restore(false);
        actions[dir]();
    };
    surface.addEventListener('pointerup', (e) => finish(e, true));
    surface.addEventListener('pointercancel', (e) => finish(e, false));
    art.addEventListener('transitionend', (e) => {
        if (e.target !== art || e.propertyName !== 'transform') return;
        art.classList.remove('np-art-settle', 'np-art-bounce');
    });
    art.addEventListener('dragstart', (e) => e.preventDefault());

    return { arrive };
}

/**
 * handle: the sheet header row; dragging it down follows and can close the sheet.
 * A press that never moves stays a click (the grabber button's data-action).
 */
export function initSheetDrag({ handle, sheet, onClose }) {
    const follow = sheetFollower(sheet);
    let pid = null, sy = 0, t0 = 0, dragging = false, my = 0, raf = 0, draggedAt = -1e9;
    const paint = () => { raf = 0; follow.move(Math.max(0, my)); };

    handle.addEventListener('click', (e) => {
        if (performance.now() - draggedAt < 400) { e.stopPropagation(); e.preventDefault(); }
    }, true);
    handle.addEventListener('pointerdown', (e) => {
        if (pid !== null || e.button !== 0) return;
        pid = e.pointerId; sy = e.clientY; t0 = e.timeStamp; dragging = false; my = 0;
    });
    handle.addEventListener('pointermove', (e) => {
        if (e.pointerId !== pid) return;
        my = e.clientY - sy;
        if (!dragging) {
            if (my < SLOP) return;
            dragging = true;
            try { handle.setPointerCapture(e.pointerId); } catch (_) {}
        }
        if (!raf) raf = requestAnimationFrame(paint);
    });
    const end = (e, commit) => {
        if (e.pointerId !== pid) return;
        pid = null;
        if (raf) { cancelAnimationFrame(raf); raf = 0; }
        if (!dragging) return;
        dragging = false;
        draggedAt = performance.now();
        const d = e.clientY - sy;
        const fast = d >= FLICK_MIN && d / Math.max(1, e.timeStamp - t0) >= FLICK_SPEED;
        follow.release();
        if (commit && (d >= DISTANCE * 1.5 || fast)) onClose();
    };
    handle.addEventListener('pointerup', (e) => end(e, true));
    handle.addEventListener('pointercancel', (e) => end(e, false));
}

/**
 * viewer: the #art-viewer overlay; stage: pointer surface; img: the image.
 * Returns { open(url, fromEl), close(), isOpen(), sync(url) }.
 */
export function initArtViewer({ viewer, stage, img, onClose }) {
    const MAX_SCALE = 5;
    const DISMISS = 110;                       // px of vertical drag at fit size that closes
    let url = '';
    let s = 1, tx = 0, ty = 0;                 // scale + translation from stage centre
    const ptrs = new Map();                    // pointerId -> {x, y}
    let base = null;                           // gesture baseline (re-taken whenever the pointer set changes)
    let tapStart = null;                       // {x, y, t, onImg} for a single-pointer tap
    let lastTap = null;                        // {x, y, t} for double-tap zoom
    let backdropTap = false;                   // a backdrop tap awaiting its click (close happens on click, not pointerup)
    let dismiss = null;                        // {t} while a fit-size vertical drag-to-dismiss is live
    let closing = 0;                           // fallback timer while the close fade runs
    let raf = 0;

    const isOpen = () => !viewer.hidden && !closing;
    const paint = () => {
        raf = 0;
        let k = 1;
        if (dismiss) {
            const p = Math.min(1, Math.abs(ty) / (DISMISS * 2.5));
            k = 1 - 0.12 * p;
            viewer.style.setProperty('--av-dim', String(1 - 0.75 * p));
        }
        img.style.transform = `translate(${tx}px, ${ty}px) scale(${s * k})`;
    };
    const schedule = () => { if (!raf) raf = requestAnimationFrame(paint); };
    const animate = () => { img.classList.add('av-spring'); viewer.classList.add('av-spring'); };

    const clampT = () => {
        const maxX = Math.max(0, (img.offsetWidth * s - stage.clientWidth) / 2);
        const maxY = Math.max(0, (img.offsetHeight * s - stage.clientHeight) / 2);
        tx = Math.min(maxX, Math.max(-maxX, tx));
        ty = Math.min(maxY, Math.max(-maxY, ty));
    };
    const resetView = () => {
        s = 1; tx = 0; ty = 0; base = null; ptrs.clear(); tapStart = null; lastTap = null; dismiss = null;
        if (raf) { cancelAnimationFrame(raf); raf = 0; }
        img.classList.remove('av-spring');
        viewer.classList.remove('av-spring');
        img.style.transform = '';
        viewer.style.removeProperty('--av-dim');
    };
    const stageCentre = () => {
        const r = stage.getBoundingClientRect();
        return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
    };
    const metrics = () => {
        const pts = [...ptrs.values()];
        const mid = { x: pts.reduce((a, p) => a + p.x, 0) / pts.length, y: pts.reduce((a, p) => a + p.y, 0) / pts.length };
        const dist = pts.length > 1 ? Math.hypot(pts[0].x - pts[1].x, pts[0].y - pts[1].y) : 0;
        return { mid, dist };
    };
    const rebase = () => {
        if (!ptrs.size) { base = null; return; }
        const { mid, dist } = metrics();
        const c = stageCentre();
        // content-space point under the gesture midpoint (relative to stage centre)
        base = { s, dist, px: (mid.x - c.x - tx) / s, py: (mid.y - c.y - ty) / s };
    };
    const apply = () => {
        if (!base) return;
        const { mid, dist } = metrics();
        const c = stageCentre();
        if (ptrs.size > 1 && base.dist > 0) s = Math.min(MAX_SCALE, Math.max(1, base.s * dist / base.dist));
        tx = mid.x - c.x - s * base.px;
        ty = mid.y - c.y - s * base.py;
        if (s <= 1) {
            s = 1;
            // One finger at fit size: vertical drag-to-dismiss (the image follows, the veil thins).
            if (ptrs.size === 1 && (dismiss || Math.abs(ty) > 8)) {
                if (!dismiss) dismiss = { t: performance.now() };
                tx = 0;
            } else { tx = 0; ty = 0; dismiss = null; }
        } else {
            if (dismiss) { dismiss = null; viewer.style.removeProperty('--av-dim'); }
            clampT();
        }
        schedule();
    };

    const art = createLargeArt((src) => { img.src = src; });
    function setSrc(next, ready) {
        url = next;
        art.open(next, ready);
    }
    // Grow out of the now-playing art (FLIP on the stage, so the image's own
    // transform stays free for pinch/pan).
    function growFrom(el) {
        if (!el) return;
        const from = el.getBoundingClientRect();
        const to = img.getBoundingClientRect();
        if (!from.width || !to.width) return;
        const k = from.width / to.width;
        const dx = (from.left + from.width / 2) - (to.left + to.width / 2);
        const dy = (from.top + from.height / 2) - (to.top + to.height / 2);
        // Start with the cover's rounded corners (pre-divided by the scale), end square.
        const radius = parseFloat(getComputedStyle(el).borderTopLeftRadius) || 0;
        stage.classList.remove('av-grow');
        stage.style.transform = `translate(${dx}px, ${dy}px) scale(${k})`;
        img.style.borderRadius = radius ? `${radius / k}px` : '';
        reflow(stage);
        stage.classList.add('av-grow');
        stage.style.transform = '';
        img.style.borderRadius = '';
    }
    function finishClose() {
        if (viewer.hidden) return;
        clearTimeout(closing); closing = 0;
        viewer.hidden = true;
        viewer.classList.remove('av-closing');
        stage.classList.remove('av-grow');
        stage.style.transform = '';
        backdropTap = false;
        resetView();
        url = '';
        art.close();
    }
    function open(next, fromEl) {
        if (!next) return;
        if (closing) finishClose();
        resetView();
        setSrc(next, loadedSrc(fromEl));
        viewer.hidden = false;
        growFrom(fromEl);
    }
    function close() {
        if (!isOpen()) return;
        backdropTap = false;
        viewer.classList.add('av-closing');   // fade out; pointer-events off so taps go straight through
        closing = setTimeout(finishClose, 260);
        if (onClose) onClose();
    }
    // Heartbeat-safe: writes only when the URL actually changed.
    function sync(next) {
        if (!isOpen()) return;
        if (!next) { close(); return; }
        if (next !== url) { resetView(); setSrc(next); }
    }

    viewer.addEventListener('animationend', (e) => {
        if (e.target === viewer && viewer.classList.contains('av-closing')) finishClose();
    });
    stage.addEventListener('transitionend', (e) => { if (e.target === stage) stage.classList.remove('av-grow'); });
    img.addEventListener('transitionend', (e) => {
        if (e.target === img && !ptrs.size) { img.classList.remove('av-spring'); viewer.classList.remove('av-spring'); }
    });

    stage.addEventListener('pointerdown', (e) => {
        if (e.pointerType === 'mouse' && e.button !== 0) return;
        backdropTap = false;
        img.classList.remove('av-spring');
        viewer.classList.remove('av-spring');
        ptrs.set(e.pointerId, { x: e.clientX, y: e.clientY });
        try { stage.setPointerCapture(e.pointerId); } catch (_) {}
        tapStart = ptrs.size === 1
            ? { x: e.clientX, y: e.clientY, t: e.timeStamp, onImg: e.target === img }
            : null;
        if (ptrs.size > 1 && dismiss) {        // a second finger turns a dismiss drag into a pinch
            dismiss = null; ty = 0; tx = 0;
            viewer.style.removeProperty('--av-dim');
        }
        rebase();
        e.preventDefault();
    });
    stage.addEventListener('pointermove', (e) => {
        const p = ptrs.get(e.pointerId);
        if (!p) return;
        p.x = e.clientX; p.y = e.clientY;
        if (tapStart && Math.hypot(p.x - tapStart.x, p.y - tapStart.y) > 8) tapStart = null;
        apply();
    });
    const up = (e, canceled) => {
        if (!ptrs.delete(e.pointerId)) return;
        const tap = tapStart;
        tapStart = null;
        if (dismiss && !ptrs.size) {
            const d = ty;
            const fast = Math.abs(d) >= FLICK_MIN && Math.abs(d) / Math.max(1, performance.now() - dismiss.t) >= FLICK_SPEED;
            dismiss = null;
            if (raf) { cancelAnimationFrame(raf); raf = 0; }
            if (!canceled && (Math.abs(d) >= DISMISS || fast)) {
                animate();                         // carry on in the drag direction while the veil fades
                ty = d + Math.sign(d) * 160;
                img.style.transform = `translate(0px, ${ty}px) scale(0.88)`;
                close();
            } else {
                animate();
                tx = 0; ty = 0;
                viewer.style.removeProperty('--av-dim');
                img.style.transform = 'translate(0px, 0px) scale(1)';
            }
            base = null;
            return;
        }
        rebase();
        if (canceled || !tap || e.timeStamp - tap.t > 500) return;
        // Backdrop tap: close on the follow-up click, not here. Hiding the overlay in pointerup
        // would let that click hit-test onto the now-playing sheet underneath (ghost click).
        if (!tap.onImg) { backdropTap = true; return; }
        // double-tap: toggle fit <-> 2.5x around the tap point
        if (lastTap && e.timeStamp - lastTap.t < 320 && Math.hypot(e.clientX - lastTap.x, e.clientY - lastTap.y) < 30) {
            lastTap = null;
            const c = stageCentre();
            if (s > 1) { s = 1; tx = 0; ty = 0; }
            else {
                const ns = 2.5;
                tx = (e.clientX - c.x) - ns * (e.clientX - c.x - tx) / s;
                ty = (e.clientY - c.y) - ns * (e.clientY - c.y - ty) / s;
                s = ns; clampT();
            }
            animate();
            schedule();
        } else {
            lastTap = { x: e.clientX, y: e.clientY, t: e.timeStamp };
        }
    };
    stage.addEventListener('pointerup', (e) => up(e, false));
    stage.addEventListener('pointercancel', (e) => up(e, true));
    stage.addEventListener('click', (e) => {
        if (!backdropTap) return;
        backdropTap = false;
        e.preventDefault(); e.stopPropagation();
        close();
    });
    stage.addEventListener('lostpointercapture', (e) => { ptrs.delete(e.pointerId); });
    // desktop: wheel zoom, keeps the point under the cursor fixed
    stage.addEventListener('wheel', (e) => {
        e.preventDefault();
        img.classList.remove('av-spring');
        const c = stageCentre();
        const ns = Math.min(MAX_SCALE, Math.max(1, s * Math.exp(-e.deltaY * 0.0015)));
        tx = (e.clientX - c.x) - ns * (e.clientX - c.x - tx) / s;
        ty = (e.clientY - c.y) - ns * (e.clientY - c.y - ty) / s;
        s = ns;
        if (s <= 1) { tx = 0; ty = 0; } else clampT();
        schedule();
    }, { passive: false });
    img.addEventListener('dragstart', (e) => e.preventDefault());

    return { open, close, isOpen, sync };
}
