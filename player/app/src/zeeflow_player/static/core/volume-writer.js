// SPDX-License-Identifier: MIT
/* ============================================================
   ZeeFlow Player — sends the slider's level to the server. DOM-free.

   Every write names its output and the level the slider showed
   before the user moved it (`from`), so a slider that was behind
   the truth is refused instead of making a jump in loudness.
   A raise waits until the write before it was answered; something
   quieter than everything still on its way goes out at once.
   ============================================================ */

/**
 * send(value, output, from, allowLargeStep) -> Promise; rejects with an ApiError (`code`).
 * reread() -> Promise<{active_output, volume}>: the level now.
 * putBack(reading | null): show this level, the user's one was not taken.
 * ask(from, value) -> Promise<bool>: may this large raise go out?
 * report(err): tell the user why it was refused.
 */
export function createVolumeWriter({ send, reread, putBack, ask, report, delay = 100, settle = 1000 }) {
    let output = null, base = null;   // the output, and the level the slider showed for it
    let wanted = null, timer = null;  // the user's newest level, not sent yet
    let onTheWay = [];                // levels sent and not answered
    let last = 0;                     // only the newest write decides what `base` becomes
    let quietUntil = 0;               // status right after a write may still carry the old level

    const busy = () => wanted !== null || onTheWay.length > 0 || Date.now() < quietUntil;

    function forget() {
        clearTimeout(timer);
        output = base = wanted = null;
        onTheWay = [];
        last++;
        quietUntil = 0;
    }

    function pump() {
        if (wanted === null || base === null) return;
        if (onTheWay.length && wanted >= Math.min(base, ...onTheWay)) return;   // write() pumps again
        const value = wanted;
        wanted = null;
        write(value);
    }

    async function write(value) {
        const mine = ++last;
        const out = output, from = base;
        const newest = () => mine === last;
        const mark = onTheWay;   // forget() starts a new list, so this one no longer counts
        mark.push(value);
        try {
            try {
                await send(value, out, from, false);
            } catch (e) {
                if (!newest() || e.code !== 'step_too_large') throw e;
                if (!await ask(from, value)) throw Object.assign(e, { declined: true });
                if (!newest()) return;
                await send(value, out, from, true);
            }
            if (newest()) { base = value; quietUntil = Date.now() + settle; }
        } catch (e) {
            if (!newest()) return;
            wanted = null;
            clearTimeout(timer);
            if (!e.declined) report(e);
            let now = null;
            try { now = await reread(); } catch { /* the next status brings it */ }
            if (newest()) { forget(); putBack(now); }
        } finally {
            const i = mark.indexOf(value);
            if (i >= 0) mark.splice(i, 1);
            pump();
        }
    }

    return {
        /* A status reading. True: show it. False: the user's own level is on its way, keep that. */
        reading(out, db) {
            if (out === output && busy()) return false;
            if (out !== output) forget();
            output = out;
            base = db;
            return true;
        },
        /* The output changed or its level is not known: nothing is sent until the next reading. */
        forget,
        /* The user chose `value`. False: the level now is not known, nothing is sent. */
        move(value) {
            if (base === null) return false;
            wanted = value;
            clearTimeout(timer);
            timer = setTimeout(pump, delay);
            return true;
        },
    };
}
