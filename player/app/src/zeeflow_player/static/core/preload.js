// SPDX-License-Identifier: MIT
// An output whose target plays from its own memory (the control API's "preload"): while it plays
// nothing reaches it, not even a stop. What the pages then offer, and what they tell the user. DOM-free.

/** What reaches the host's target now, for `output` (an entry of /api/output, or undefined). */
export function reach(s, output) {
    const state = parseInt(s?.state) || 0;
    if (!output?.preload || state === 0) return { pause: true, seek: true, volume: true, dspNow: true };
    const waiting = !!s.loading || state === 1;   // the target has not begun
    return { pause: state === 1, seek: waiting, volume: false, dspNow: waiting };
}

/** "about 2 min": coarse, so that the text does not change every second. */
function about(seconds) {
    if (seconds >= 90) return `about ${Math.round(seconds / 60)} min`;
    return seconds > 10 ? `about ${Math.ceil(seconds / 10) * 10} s` : 'a few seconds';
}

/** What to tell the user, '' for nothing. label(name): the output's label. */
export function memoryNote(s, output, label) {
    const state = parseInt(s?.state) || 0, notes = [];
    for (const [name, seconds] of Object.entries(s?.plays_on || {})) {
        if (!(seconds > 0)) continue;
        const plays = name === s.active_output && state === 2 && !s.loading;   // as it should, not after a stop
        notes.push(plays
            ? `${label(name)} plays from its memory, ${about(seconds)} more. Its volume is set at the amplifier.`
            : `${label(name)} plays on from its memory for ${about(seconds)}. Turn it down at the amplifier.`);
    }
    if (!notes.length && output?.preload && state === 2) {
        notes.push(s.loading
            ? `${output.label} is loading the music into its memory and is silent until then. Once it plays, only the amplifier turns it down.`
            : `${output.label} plays from its memory. Its volume is set at the amplifier.`);
    }
    return notes.join(' ');
}

/** The banner for the status's host_fault, '' for none. While `plays_on` counts for that output,
 *  memoryNote says the same with the time left, so this stays quiet. label(name): the output's label. */
export function faultNote(s, label) {
    const fault = s?.host_fault;
    if (!fault?.reason) return '';
    if (fault.code === 'out_of_reach') {
        if (s.plays_on?.[fault.output] > 0) return '';
        if (fault.output && fault.output !== s.active_output) return `${label(fault.output)}: ${fault.reason}`;
    }
    return fault.reason;
}

/** Why a new play did not start, when faultNote stays quiet about it; '' for nothing. */
export function playRefused(s, label) {
    const fault = s?.host_fault;
    return fault?.reason && fault.code === 'out_of_reach' && !faultNote(s, label) ? fault.reason : '';
}
