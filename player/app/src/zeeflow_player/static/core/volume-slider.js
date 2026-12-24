// SPDX-License-Identifier: MIT
/* ============================================================
   ZeeFlow Player — the volume slider and mute, for both shells.
   Joins the <input> with the mute's memory (volume.js) and the
   writer (volume-writer.js). While the active output's level is
   not known, or the target plays from its memory, the slider is
   disabled.
   ============================================================ */

import * as api from './api.js';
import { createVolumeMemory, MUTE_DB } from './volume.js';
import { createVolumeWriter } from './volume-writer.js';
import { askUser } from './ask.js';
import { reach } from './preload.js';

const TOP_DB = 0;
const LOCKED = 'This output plays from its memory: stop first, then set the level. Until then use the amplifier.';

/** show(db | null, muted): the shell's readout and icon. toast(text): the shell's toast. */
export function initVolumeSlider({ slider, show, toast }) {
    const memory = createVolumeMemory();
    let shownOutput = null;     // the output of the reading on the slider
    let lastStatus = null, again = null, output = null;
    let target = null;          // a switch to this output is under way: a status still names the one before
    const locked = () => !reach(lastStatus, output).volume;

    const min = () => parseFloat(slider.min);
    const display = (db) => show(db, db !== null && db <= min());

    function unknown() {
        writer.forget();
        memory.switched();
        shownOutput = null;
        slider.disabled = true;
        display(null);
    }

    function status(s) {
        if (!s) return;
        lastStatus = s;
        clearTimeout(again);
        if (target !== null && s.active_output !== target) return;
        target = null;
        const db = s.volume == null ? NaN : Number(s.volume);
        if (s.active_output == null || Number.isNaN(db)) { unknown(); return; }
        if (!writer.reading(s.active_output, db)) {
            // Status comes on change only: look at this one again when the user's write is done.
            again = setTimeout(() => status(lastStatus), 1100);
            return;
        }
        shownOutput = s.active_output;
        memory.reading(shownOutput);
        slider.disabled = locked();
        slider.title = slider.disabled ? LOCKED : '';
        slider.value = db;
        display(db);
    }

    const writer = createVolumeWriter({
        send: api.setVolume,
        reread: () => api.getStatus(),
        putBack: (now) => status(now || lastStatus),
        ask: (from, to) => askUser(`Much louder: from ${from.toFixed(0)} dB to ${to.toFixed(0)} dB?`, 'Make it louder'),
        report: (e) => {
            if (e.code === 'level_moved') toast('The level was changed elsewhere. The slider shows it now.');
            else api.reportError(e, '/api/player/volume');
        },
    });

    function choose(value) {
        if (!writer.move(value)) return false;
        display(value);
        return true;
    }

    slider.addEventListener('input', () => {
        memory.userSet(shownOutput);
        choose(parseFloat(slider.value));
    });
    unknown();

    return {
        status,
        /* The user picked another output: its level is not known until its first status. */
        switched(to) { target = to; unknown(); },
        /* The switch was answered: from here on every status counts again. */
        settled() { target = null; },
        /* Undo a switch that failed. */
        restore() { target = null; status(lastStatus); },
        /* The limits the server gives for the active output (null: not known yet). */
        limits(o) {
            output = o;
            slider.min = o?.min_db ?? MUTE_DB;
            slider.max = o?.max_db ?? TOP_DB;
            status(lastStatus);              // a level outside the old limits can now be shown
        },
        toggleMute() {
            if (locked()) { toast(LOCKED); return; }
            const level = memory.toggle(shownOutput, parseFloat(slider.value), min());
            if (level === null) { toast("This output's level is not known yet: try again in a moment"); return; }
            slider.value = level;            // the slider keeps it inside its limits
            choose(parseFloat(slider.value));
        },
    };
}
