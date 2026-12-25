<!-- SPDX-License-Identifier: MIT -->
# The player's web pages

Plain HTML, CSS and JavaScript modules. No build step, no framework. The player's server hands them out under `/static`.

| Path | What |
| --- | --- |
| `index.html`, `style.css`, `desktop/` | the page for a computer |
| `mobile.html`, `mobile.css`, `mobile/` | the page for a phone |
| `core/` | what both share: API calls, the player's state, text formatting, volume, quality, large covers, questions, banners |
| `tokens.css`, `icons.css`, `dialogs.css` | colours and fonts; icons; dialogs. Written once, used by both pages |

How they work:

- State comes over one stream, `/api/player/events`. The pages do not poll. The queue is fetched again when its version number moves.
- Output names and labels come from `/api/output`. With fewer than two outputs, no switch is shown.
- A volume command names its output and the level the slider showed before. If either is no longer true the server refuses, and the slider goes
  back to the real level. A large raise is sent only after the user said yes. While the level is unknown the slider is off.
- Unmuting an output that was not muted from this page goes to -40 dB (`DEFAULT_RESTORE_DB` in `core/volume.js`).
- When another player controls the host, a command asks the user before it takes over.
- The sound panel (`core/dsp-panel.js`: filter, dither, modulator, format) shows what the host lists and nothing else. It is there only when the host
  has the feature `dsp` ([control API](../../../../control-api.md#choosing-the-dsp)).
- The blind test (`core/listening-test.js`, [what it is](../../../../../docs/dsp/listening-test.md)) opens from the sound panel when the host has the feature `listening_test`. The host
  keeps the hidden order; the page never learns it before the end, and every press locks the buttons for the same time. Its sentences are pure functions with tests of their own.
- An output whose target plays from its memory ([control API](../../../../control-api.md#an-output-that-plays-from-memory)) cannot be paused, and
  its level and place are locked while it plays (`core/preload.js`). A banner says how long it plays on after a stop.
- With a password set, an answer "log in first" leads to `/login`, a page the server makes itself.
- A large cover is shown once it has loaded; until then the small one of the same album, or nothing (`core/large-art.js`).
- The pages call only the player's server. Cover pictures come from the addresses it gives.

Tests: `tests/test_palette.py`, `tests/test_volume_memory.py`, `tests/test_dsp_panel.py`, `tests/test_listening_page.py`, `tests/test_progress.py`, `tests/test_preload.py`, `tests/test_quality.py`, `tests/test_large_art.py` and `tests/test_bulk_batches.py` in `player/app` (all but the first need `node`).

## Taken from others

- Font: [Plus Jakarta Sans](https://github.com/tokotype/PlusJakartaSans), SIL OFL 1.1, `LICENSES/PlusJakartaSans-OFL.txt`; the two files are the
  latin and latin-ext subsets, version 2.071.
- Icons: most are from [Feather](https://github.com/feathericons/feather) 4.29.2, MIT, `LICENSES/feather-MIT.txt`, a few with a small change.
  Each file in `icons/svg/` says where it is from. The rest and the logo were drawn for this project.
