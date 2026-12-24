// SPDX-License-Identifier: MIT
/* ============================================================
   ZeeFlow Player — the mute's memory, per output.
   DOM-free; volume-slider.js feeds it what the slider shows.
   A level never crosses outputs: the restore level is kept per
   output, and the slider's level counts as an output's only once
   a status reading of that output (or the user's own move of the
   slider for it) put it there. Right after a switch the slider
   still shows the previous output's level, so a mute toggle then
   does nothing (null) until the new output's reading arrives.
   ============================================================ */

export const DEFAULT_RESTORE_DB = -40;   // the restore level for an output never muted here: quiet, the amplifier is unknown
export const MUTE_DB = -60;

export function createVolumeMemory(defaultRestore = DEFAULT_RESTORE_DB) {
    let source = null;      // the output the slider's level belongs to
    const saved = {};       // a mute's restore level, by output
    return {
        /* A status reading of `output` was put on the slider. */
        reading(output) { source = output ?? null; },
        /* The user moved the slider for `output`. */
        userSet(output) { source = output; },
        /* The output changed: the slider's level is the previous output's until a reading. */
        switched() { source = null; },
        /* The level a mute toggle writes on `active`, the slider showing `shown` dB and going
           down to `mute`; null when the shown level is not `active`'s (nothing is written). */
        toggle(active, shown, mute = MUTE_DB) {
            if (active == null || source !== active) return null;
            if (shown > mute) { saved[active] = shown; return mute; }
            return saved[active] ?? defaultRestore;
        },
    };
}
