// SPDX-License-Identifier: MIT
// What the progress bar shows. DOM-free; both shells keep one.

/** Returns status => {position, length}. While a track is loaded again (another filter, a slow start)
 *  a status may come without a position, or with length 0 and position 0, which say "not known yet":
 *  the bar then stays where it was, and a new track shows its length from the library. */
export function createProgress() {
    let entry = null, position = 0, length = 0;
    return (s) => {
        const track = s.current_track;
        if (!(parseInt(s.state) > 0) || !track) {
            entry = null;
            position = length = 0;
        } else {
            const now = track.entry_id ?? track.id;
            if (now !== entry) { entry = now; position = 0; length = track.duration || 0; }
            if (s.length > 0) length = s.length;
            if (s.position > 0 || (s.position === 0 && s.length > 0)) position = s.position;
        }
        return { position, length };
    };
}
