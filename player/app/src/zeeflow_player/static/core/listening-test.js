// SPDX-License-Identifier: MIT
/* ============================================================
   ZeeFlow Player — the blind listening test, for both shells.
   The host makes both versions, keeps the hidden order and
   counts; this page shows what the host says and sends what is
   pressed. It does not know what X is, and nothing on it looks
   different for the one or the other: every press locks the
   buttons for the same time.
   ============================================================ */

import * as api from './api.js';
import { askUser } from './ask.js';
import { esc, fmtDuration } from './format.js';

const PRESS_MS = 350;      // every press takes this long on the page, whatever the network does
const POLL_MS = 700;
const HEARD_MS = 200;
const CHECK_MS = 4000;
const ROUND_S = 25;        // for "about 10 minutes": three presses and a decision
const POWER = 0.8;

const pct = (x) => `${Math.round(x * 100)} %`;
const db = (x) => (Math.abs(x) >= 10 ? x.toFixed(0) : x.toFixed(1).replace(/\.0$/, ''));

/** "2 dB softer", "without the treble above 10 kHz", "with the noise of 10 bits". */
export function stepText(s) {
    return { level: `${s.size} dB softer`, 'low-pass': `without the treble above ${s.size / 1000} kHz`, noise: `with the noise of ${s.size} bits` }[s.kind];
}

/** What B is, from the lists the page has: "Filter: Short; without Room correction; 0.5 dB softer". */
export function changeText(b, names = {}) {
    const name = (id) => names[id] || id;
    const parts = [...Object.values(b.choose || {}).map(name), ...(b.leave_out || []).map((n) => `without ${name(n)}`)];
    if (b.limiter) parts.push(name(b.limiter));
    if (b.volume_db) parts.push(`${db(-b.volume_db)} dB softer`);
    return parts.join('; ') || 'the same as A (a test of the test itself)';
}

/** What the model expects, before anybody spends an evening: {level: 'none'|'edge'|'plain', head, text}. */
export function outlook(r) {
    if (r.same) {
        return { level: 'none', head: 'There is no difference: both are the same, bit for bit.',
            text: 'Every answer is a guess then. A test will most likely say "not heard"; in up to 5 of 100 such tests luck alone still says "heard". That is a good way to test the test.' };
    }
    if (r.worst_db == null) {
        return { level: 'edge', head: 'The hearing model has no figure for this pair.', text: 'The two are not the same bit for bit, but how much of that can be heard the model cannot say on this passage. Only the test can tell.' };
    }
    const at = [r.level, r.noise, r.burst].filter(Boolean).reduce((a, b) => (b.db > a.db ? b : a));
    const silence = at.at_s > r.to_s;
    let where = silence ? 'It is largest in the short silence before the passage begins again, where the noise of the player itself is heard.'
        : `It is largest at ${fmtDuration(at.at_s)}, near ${at.hz >= 1000 ? `${+(at.hz / 1000).toFixed(1)} kHz` : `${Math.round(at.hz)} Hz`}.`;
    if (!silence && at.hz >= 14000) where += ' Ears lose such high tones first: many adults no longer hear them.';
    if (r.worst_db < 0) {
        return { level: 'none', head: `Below the threshold of hearing everywhere, by ${db(-r.worst_db)} dB.`,
            text: `By a cautious model nobody should hear this on this passage: a test will most likely say "not heard". ${where}` };
    }
    if (silence && !(r.music_db > 0)) {
        return { level: 'edge', head: 'Only in silence, not in the music.',
            text: `${where} In the music itself the difference stays below the threshold${r.music_db == null ? '' : ` by ${db(-r.music_db)} dB`}: what you hear in this test is the noise floor.` };
    }
    if (r.best_share < 0.75) {
        return { level: 'edge', head: 'At the edge of what can be heard.',
            text: `By the model the best listener is right in ${pct(r.best_share)} of rounds; half is guessing. ${where}` };
    }
    // Loud beside the music, but no band gets louder or softer: a delay or a turn of phase.
    if (!r.level || r.level.db < 0) {
        return { level: 'edge', head: 'It may be heard.', text: `The two differ in their fine course, but hardly in how loud each part of the sound is. That is typical of phase, and such differences are often not heard. ${where}` };
    }
    return { level: 'plain', head: 'A practised listener should hear it.', text: where };
}

/** Requests to the host, one behind the other: none is dropped, and none begins before the one ahead of it is answered. `rest()` follows whatever is the
    last of them, also when that asks for nothing. */
export function oneByOne(rest = () => {}) {
    let last = Promise.resolve(), waiting = 0;
    return {
        run(job) {
            waiting += 1;
            const turn = last.then(job).finally(() => { waiting -= 1; if (!waiting) rest(); });
            last = turn.catch(() => {});
            return turn;
        },
        idle: () => waiting === 0,
    };
}

/** Lets the host clean up, `act` by `act`. True once it has acknowledged all of it; a test that ended by itself meanwhile needs no giving up. */
export async function letGo(act, running) {
    if (running() && !await act({ do: 'give_up' }) && running()) return false;
    return act({ do: 'close' });
}

/** Two rules for "equally loud" that do not agree: '' while they do. The versions are matched by the hearing model. */
export function unevenText(r) {
    const by = r.left_lu;
    if (by == null || Math.abs(by) < 0.2) return '';
    return `The match in loudness is by our hearing model. By the broadcast rule (ITU-R BS.1770) B comes out ${Math.abs(by).toFixed(2)} dB ${by > 0 ? 'louder' : 'softer'} than that. If you hear a difference, it may be this one.`;
}

/** A length for the list, and its odds. `finds`: for 60, 70, 80, 90 %. */
export function lengthText(l) {
    const minutes = Math.max(1, Math.round((l.rounds * ROUND_S) / 60));
    return `At most ${l.rounds} rounds, up to ${minutes} minutes`;
}

export function oddsText(l, task) {
    const who = task === 'abx' ? 'If you are right in 7 of 10 rounds' : 'If you like the same one better in 7 of 10 rounds';
    return `${who}, it is found in ${Math.round(l[task].finds[1] * 100)} of 100 tests of this length.`;
}

/** The shortest length that finds what the model expects of a good listener; else the longest. */
export function bestLength(lengths, share) {
    const at = [0.6, 0.7, 0.8, 0.9].findLastIndex((p) => p <= share + 0.001);
    const fits = at < 0 ? null : lengths.find((l) => l.abx.finds[at] >= POWER);
    return (fits || lengths.at(-1)).rounds;
}

const by = (luck) => {
    const n = luck * 100;
    return n >= 1 ? `in ${Math.round(n)} of 100 such tests` : `less than once in ${Math.floor(1 / luck).toLocaleString('en')} such tests`;
};

/** The result in plain words: {head, lines: [..]}. What it shows, and what it does not. */
export function resultText(t) {
    const r = t.result, steps = t.report?.steps || [], abx = t.session.task === 'abx';
    const passed = r.check_step != null ? steps[r.check_step] : null;
    const check = passed ? `In the check you heard the difference "${stepText(passed)}", so your ears and your system were awake.` : null;
    const lines = [];
    let head = '';
    if (r.verdict === 'unfinished' && t.left_alone) {
        head = 'The test ended by itself: this shows nothing.';
        lines.push('Nothing was pressed for 10 minutes. The music was paused, and the two versions were let go of.');
        return { head, lines };
    }
    if (r.verdict === 'unfinished') {
        head = 'Given up: this shows nothing.';
        lines.push('The end of a test is fixed before it begins. Who stops when it looks good, or bad, can get any result.');
        return { head, lines };
    }
    if (r.verdict === 'heard') {
        head = `You hear a difference: ${r.right} of ${r.rounds} right.`;
        lines.push(`Somebody who only guesses does as well ${by(r.luck)}.`);
        lines.push(`In rounds like these you are right ${pct(r.share.low)} of the time or more.`);
        lines.push('It shows that there is a difference on this passage, not which of the two is better.');
        if (check) lines.push(check);
    } else if (r.verdict === 'not_heard') {
        if (r.says_nothing) {
            head = `Not heard, but this shows nothing: ${r.right} of ${r.rounds} right.`;
            lines.push('The plain difference of the check was not heard either, or the check was left out. Is the volume high enough, the room quiet, the right output on?');
        } else {
            head = `Not heard: ${r.right} of ${r.rounds} right, as with guessing.`;
            lines.push(`What it shows: here and today you are right in no more than ${pct(r.share.high)} of rounds. That is hearing it in at most ${pct(r.heard_share.high)} of them and guessing in the rest.`);
            lines.push('What it does not show: that there is no difference, or that nobody can hear it.');
            lines.push(check);
        }
        if (r.swapped) lines.push('You were wrong more often than chance allows. Perhaps you heard it and mixed up the names: test again.');
    } else if (r.verdict === 'no_preference') {
        head = `No preference: ${r.right} of ${r.rounds} votes for A.`;
        lines.push(r.says_nothing ? 'The plain difference of the check was not heard either, or the check was left out: this shows nothing.'
            : `Between ${pct(r.share.low)} and ${pct(r.share.high)} of your votes would go to A in the long run. It does not show that the two sound the same: that is the other test.`);
        if (check) lines.push(check);
    } else {
        const a = r.verdict === 'prefers_a';
        head = `You like ${a ? 'A, the present setting,' : 'B'} better: ${a ? r.right : r.rounds - r.right} of ${r.rounds} votes.`;
        lines.push(`Somebody without a preference votes so one-sidedly ${by(r.luck)}.`);
        lines.push('It is your taste on this passage. Try another kind of music before you change the setting for good.');
    }
    if (!abx && r.verdict !== 'no_preference' && check) lines.push(check);
    return { head, lines };
}

/** The warning when this is one of several tests; '' for the first. */
export function togetherText(g) {
    if (!g || g.tests < 2) return '';
    const begun = `This is test ${g.tests} in 30 days${g.given_up ? `, ${g.given_up} of them given up` : ''}. `
        + `Among so many, luck alone gives at least one finding in ${Math.round(g.by_luck * 100)} of 100 cases.`;
    const again = g.same_two > 1 ? ` The ${g.same_two} tests of these same two were counted as one: luck does as well ${by(g.same_two_luck)}.` : '';
    if (g.stands === true) return `${begun}${again} Counted together with all the others this finding still stands.`;
    if (g.stands === false) return `${begun}${again} Counted together with the others this finding does not stand yet. Do the same test once more: if it was no luck, it comes again, and then it counts.`;
    return begun;
}

const LOUD = [['60', 'Softly, late at night (60 dB)'], ['75', 'As people talk (75 dB)'], ['85', 'Well up (85 dB)'], ['95', 'Loud (95 dB)'], ['105', 'As loud as it can be borne (105 dB)']];
const SOFTER = [0, 0.1, 0.2, 0.3, 0.5, 1, 2, 3];

/** toast(text): the shell's toast. Returns { open(output, choose, names), status(s) }. */
export function initListeningTest({ toast }) {
    let box = null, output = null, choose = {}, names = {}, test = null, lastStatus = null, passage = null, leaving = false, timer = null, drawn = '';
    const turns = oneByOne(atRest), locked = new Set();
    const part = (name) => box.querySelector(`[data-part="${name}"]`);
    const say = (text) => { if (box) part('error').textContent = text || ''; };
    const running = () => test && (test.stage === 'check' || test.stage === 'rounds');

    function show(html, buttons) {
        part('body').innerHTML = html;
        part('buttons').innerHTML = buttons.map(([act, label, main]) => `<button type="button" data-act="${act}"${main ? ' class="ask-yes"' : ''}>${label}</button>`).join('');
    }

    // ---- what is to be compared ----

    function setup() {
        const line = (l, kind) => `<label class="lt-line lt-pick"><input type="checkbox" data-${kind}="${esc(l.id)}"> B without: ${esc(l.name)}</label>`;
        const picks = Object.keys(choose).length ? `B has: ${esc(changeText({ choose }, names))}.` : 'Nothing else was picked in the sound settings. Choose below what B is to differ in, or pick options there first.';
        show(`<p>Compare two settings without knowing which one plays. <b>A</b> is what you hear now, <b>B</b> is the same with changes.</p>
            <p>${picks}</p>
            ${test.leave_out.map((l) => line(l, 'without')).join('')}
            ${test.limiters.length ? `<label class="lt-line">Limiter of B <select data-field="limiter"><option value="">the same</option>${test.limiters.map((l) => `<option value="${esc(l.id)}">${esc(l.name)}</option>`).join('')}</select></label>` : ''}
            <label class="lt-line">B softer by <select data-field="softer">${SOFTER.map((x) => `<option value="${x}">${x ? `${x} dB` : 'nothing'}</option>`).join('')}</select></label>
            <fieldset class="lt-set"><legend>Which passage</legend>
                <label class="lt-line lt-pick"><input type="radio" name="lt-passage" value="find" checked> Find the one in which the two differ most</label>
                <label class="lt-line"><input type="radio" name="lt-passage" value="own"> From <button type="button" data-act="from">here</button> to <button type="button" data-act="to">here</button> <span data-part="passage">Play the track and press at both places</span></label>
            </fieldset>
            <label class="lt-line">How loud do you listen? <select data-field="loud">${LOUD.map(([v, t]) => `<option value="${v}"${v === '95' ? ' selected' : ''}>${t}</option>`).join('')}</select></label>
            <p class="dsp-sub">Loud is the careful choice: more can be heard then. Both versions are first made equally loud, and never louder than now; then B is made softer, if you asked for it.</p>`,
        [['prepare', 'Make both versions', true]]);
    }

    function place(which) {
        const at = Math.max(0, (lastStatus?.position || 0));
        passage = { ...passage, [which]: at };
        box.querySelector('input[value="own"]').checked = true;
        const { from, to } = passage;
        part('passage').textContent = from == null || to == null ? `${fmtDuration(at)}; now the other end` : `${fmtDuration(Math.min(from, to))} to ${fmtDuration(Math.max(from, to))}`;
    }

    function wish() {
        const field = (n) => box.querySelector(`[data-field="${n}"]`)?.value || '';
        const b = { choose, leave_out: [...box.querySelectorAll('[data-without]:checked')].map((x) => x.dataset.without), volume_db: -Number(field('softer')) || 0 };
        if (field('limiter')) b.limiter = field('limiter');
        const body = { b, loud_db_spl: Number(field('loud')) };
        if (box.querySelector('input[name="lt-passage"]:checked').value === 'own') {
            if (passage?.from == null || passage?.to == null) throw new Error('Press "here" at the start and at the end of the passage, or let the best one be found');
            body.passage = { from_s: Math.min(passage.from, passage.to), to_s: Math.max(passage.from, passage.to) };
        }
        return body;
    }

    // ---- before the first round ----

    function preparing() {
        const p = test.progress || { share: 0, doing: '' };
        if (drawn !== 'preparing') {
            show(`<p>The music waits meanwhile. It takes seconds, and up to a minute for a long track.</p><progress max="1" data-part="bar"></progress><p data-part="doing" role="status"></p>`, [['close', 'Stop this']]);
        }
        part('bar').value = p.share;
        part('doing').textContent = `${p.doing[0]?.toUpperCase() || ''}${p.doing.slice(1)}…`;
    }

    function ready() {
        const r = test.report, o = outlook(r);
        const best = bestLength(test.lengths, r.best_share);
        const lengths = test.lengths.map((l) => `<option value="${l.rounds}"${l.rounds === best ? ' selected' : ''}>${esc(lengthText(l))}</option>`).join('');
        const uneven = unevenText(r);
        const spot = (name, s) => `<tr><td>${name}</td><td>${s ? `${db(s.db)} dB` : 'none'}</td><td>${s ? `${fmtDuration(s.at_s)}, ${Math.round(s.hz)} Hz` : ''}</td></tr>`;
        show(`<p class="lt-head" data-outlook="${o.level}">${esc(o.head)}</p><p>${esc(o.text)}</p>${uneven ? `<p class="lt-warn">${esc(uneven)}</p>` : ''}
            <p>B: ${esc(changeText(test.b, names))}. Passage: ${fmtDuration(r.from_s)} to ${fmtDuration(r.to_s)}${r.looked_at == null ? '' : r.looked_at >= 1 ? ', the best of the whole track' : `, the best of the ${pct(r.looked_at)} of the track there was time for`}.</p>
            <details><summary>What was measured</summary>
                <table class="lt-table"><tr><th>View</th><th>Against the threshold</th><th>Where</th></tr>
                ${spot('Level of any band', r.level)}${spot('As a sound beside the music', r.noise)}${spot('The same, within 6 ms', r.burst)}</table>
                <p class="dsp-sub">A was turned down by ${db(-r.down_db[0])} dB and B by ${db(-r.down_db[1])} dB; ${Math.abs(r.left_db).toFixed(3)} dB of difference in loudness are left by the hearing model${r.left_lu == null ? '' : `, ${Math.abs(r.left_lu).toFixed(2)} dB by the broadcast rule`}.
                ${r.late_us ? `B came ${r.late_us.toFixed(1)} µs ${r.late_us > 0 ? 'later' : 'earlier'}; that was taken off.` : ''}
                ${r.dips ? 'Every switch goes through a short silence, because a blend of the two would tell you that something changed.' : ''}</p></details>
            <fieldset class="lt-set"><legend>Which question</legend>
                <label class="lt-line lt-pick"><input type="radio" name="lt-task" value="abx" checked> Can I hear a difference? X is A or B: which one?</label>
                <label class="lt-line lt-pick"><input type="radio" name="lt-task" value="preference"> Which one do I like better? Both without a name</label>
                <select data-field="rounds" aria-label="Length">${lengths}</select> <p class="dsp-sub" data-part="odds"></p></fieldset>
            <p class="dsp-sub">First comes a short check with known differences (${r.steps.map((s) => esc(stepText(s))).join('; ')}): it shows whether you and your system can hear anything small at all. The order of the rounds is drawn when you begin, and then it is locked. The test ends by itself as soon as the answer is clear; how it goes is not shown before.</p>`,
        [['close', 'Leave it'], ['begin', o.level === 'none' ? 'Test all the same' : 'Begin', true]]);
        const rounds = box.querySelector('[data-field="rounds"]');
        const odds = () => { part('odds').textContent = oddsText(test.lengths.find((l) => l.rounds === Number(rounds.value)), box.querySelector('[name="lt-task"]:checked').value); };
        for (const x of [rounds, ...box.querySelectorAll('[name="lt-task"]')]) x.addEventListener('change', odds);
        odds();
    }

    // ---- the rounds ----

    function round() {
        const s = test.session, check = test.stage === 'check', named = check || s.task === 'abx';
        const step = check ? test.report.steps[s.step] : null;
        const listen = named ? [['a', 'A'], ['b', 'B'], ['x', 'X']] : [['one', '1'], ['two', '2']];
        const answers = named ? [['a', 'X is A'], ['b', 'X is B']] : [['one', 'I like 1 better'], ['two', 'I like 2 better']];
        // From the press to the ear it takes 0.6 s, and an answer is taken from then on.
        const waits = test.playing && !s.heard;
        const hint = s.may_answer ? '' : waits ? `${listen.find(([id]) => id === s.button)?.[1] || 'The sound'} is on its way…` : named ? 'Listen to X before you answer.' : 'Listen to both before you answer.';
        const last = check && s.last_right != null ? (s.last_right ? 'That was right.' : 'That was wrong.') : '';
        const head = check ? `Check ${s.step + 1} of ${test.report.steps.length}: B is ${stepText(step)}` : `Round ${s.round} of at most ${s.rounds}`;
        show(`<p class="lt-head">${esc(head)}</p>
            <p>${named ? 'Listen to A, B and X as often as you like. X is one of the two.' : 'Listen to both as often as you like.'} <span class="dsp-sub">A press is heard about half a second later, each time.</span></p>
            <div class="lt-pads" role="group" aria-label="Listen">${listen.map(([id, label]) => `<button type="button" data-act="listen" data-button="${id}" aria-pressed="${s.button === id}"${waits && s.button === id ? ' aria-busy="true"' : ''}${test.progress ? ' disabled' : ''}>${label}</button>`).join('')}</div>
            <div class="lt-pads lt-answers" role="group" aria-label="Answer">${answers.map(([id, label]) => `<button type="button" data-act="answer" data-button="${id}"${s.may_answer ? '' : ' disabled'}>${label}</button>`).join('')}</div>
            <p class="dsp-sub" role="status">${[last, hint].filter(Boolean).join(' ')}</p>
            <p class="dsp-sub" data-part="stopped" hidden>Something else was played. Press a button above to go on.</p>
            <details class="lt-seal"><summary>The lock on the order</summary><p class="dsp-sub">${esc(s.seal)}<br>This checksum was fixed before the first round. In the end you get the text it was made of.</p></details>`,
        [['give_up', 'End the test'], ...(check ? [['skip_check', 'On to the test']] : [])]);
        part('stopped').hidden = test.playing;
        if (test.progress) part('stopped').textContent = 'Something else was played, so both versions are being made again. That takes some seconds; then what you pressed last plays.';
        else if (test.why) part('stopped').textContent = `The versions could not be made again: ${test.why}. Press a button above to try once more.`;
    }

    function over() {
        const t = resultText(test), r = test.result, g = togetherText(test.together);
        const sides = (x) => x.toUpperCase();
        show(`<p class="lt-head">${esc(t.head)}</p>${t.lines.filter(Boolean).map((l) => `<p>${esc(l)}</p>`).join('')}
            ${g ? `<p class="lt-warn">${esc(g)}</p>` : ''}
            <details><summary>All rounds, and the lock</summary>
                <table class="lt-table"><tr><th>Round</th><th>${test.session.task === 'abx' ? 'X was' : '1 was'}</th><th>${test.session.task === 'abx' ? 'You said' : 'You liked'}</th></tr>
                ${r.opened.map((o, i) => `<tr><td>${i + 1}</td><td>${sides(o.hidden)}</td><td>${sides(o.said)}</td></tr>`).join('')}</table>
                <p class="dsp-sub lt-key">The order, as it was locked: <code>${esc(r.key)}</code><br>Its checksum was shown before the first round: <code>${esc(test.session.seal)}</code>. To check it: <code>printf '%s' "the order" | sha256sum</code></p></details>`,
        [test.left_alone ? ['redo', 'Set up another test'] : ['again', 'Another test with these two'], ['close', 'Done', true]]);
    }

    function render() {
        if (!box || !test) return;
        const key = test.stage === 'preparing' ? 'preparing' : JSON.stringify([test.stage, test.session, test.playing, !!test.progress, test.why]);
        if (key === drawn) { if (test.stage === 'preparing') preparing(); return; }
        const focus = document.activeElement?.dataset?.button && [document.activeElement.dataset.act, document.activeElement.dataset.button];
        if (test.stage === 'failed') show(`<p class="lt-head">This cannot be tested.</p><p>${esc(test.why)}.</p>`, [['close', 'Close'], ['redo', 'Change something', true]]);
        else ({ none: setup, preparing, ready, check: round, rounds: round, over })[test.stage]();
        drawn = key;
        if (focus) box.querySelector(`[data-act="${focus[0]}"][data-button="${focus[1]}"]`)?.focus();
    }

    // ---- talking to the host ----

    function poll() {
        clearTimeout(timer);
        if (!box || !test) return;
        // An answer is let through once the sound was heard, some 0.6 s behind the press.
        const every = test.progress ? POLL_MS : running() ? (test.playing && !test.session.heard ? HEARD_MS : CHECK_MS) : 0;
        if (every) timer = setTimeout(() => { if (turns.idle()) run(() => api.getTest(), 0); else poll(); }, every);
    }

    /* One thing at a time. A press waits for the request that is under way, and is never dropped. The buttons are locked from the press on, for at least
       `least` ms, the same for every press. */
    async function run(call, least = PRESS_MS) {
        if (!box) return false;
        const forBox = box;
        if (least) for (const b of box.querySelectorAll('button[data-act]:not(:disabled)')) { locked.add(b); b.disabled = true; }
        const good = await turns.run(async () => {
            if (box !== forBox) return false;
            try {
                const [answer] = await Promise.all([call(), new Promise((r) => { setTimeout(r, least); })]);
                take(answer);
                if (least && box === forBox) say('');
                return true;
            } catch (e) {
                if (box === forBox && !e.declined) say(e.message);
                // Part of what was asked for may have been done.
                if (least) await api.getTest().then(take, () => {});
                return false;
            }
        });
        return box === forBox && good;
    }
    /** Nothing is asked for any more: the buttons are free, the page shows what the host said last, and goes on asking. */
    function atRest() {
        if (!box) return;
        for (const b of locked) b.disabled = false;
        locked.clear();
        render();
        poll();
    }
    function take(answer) {
        test = answer;
        for (const l of [...test.leave_out, ...test.limiters]) names = { [l.id]: l.name, ...names };
    }
    const act = (body) => run(() => api.actInTest(body));

    /* The window closes when the host has let go of everything, or when the listener says so all the same. */
    async function leave() {
        if (leaving) return;
        leaving = true;
        const forBox = box;
        try {
            // What is under way may be the preparation: then there is something to let go of.
            if (test) await turns.run(() => {});
            if (box !== forBox) return;
            const was = running();
            if (was && !await askUser('End the test? It then shows nothing, and counts as given up.', 'End it', 'Go on')) return;
            if (test && test.stage !== 'none') {
                if (await letGo(act, running)) {
                    if (was) toast('The test was given up');
                } else if (!await askUser('The host has not confirmed the end. The passage may play on, for ten minutes at most. Close this window all the same?', 'Close it', 'Stay')) return;
            }
            if (box === forBox) box?.close();
        } finally { leaving = false; }
    }

    const acts = {
        prepare: () => {
            let body;
            try { body = wish(); } catch (e) { say(e.message); return; }
            run(() => api.prepareTest(body));
        },
        from: () => place('from'),
        to: () => place('to'),
        begin: () => act({ do: 'begin', task: box.querySelector('[name="lt-task"]:checked').value, rounds: Number(box.querySelector('[data-field="rounds"]').value) }),
        listen: (b) => act({ do: 'listen', button: b.dataset.button }),
        answer: (b) => act({ do: 'answer', button: b.dataset.button }),
        skip_check: () => act({ do: 'skip_check' }),
        give_up: async () => { if (await askUser('End the test? It then shows nothing, and counts as given up.', 'End it', 'Go on')) act({ do: 'give_up' }); },
        again: () => { test = { ...test, stage: 'ready' }; drawn = ''; render(); },
        redo: async () => { if (await act({ do: 'close' })) render(); },
        close: leave,
    };

    /** `picks`: {kind: id} chosen in the sound settings and not yet used; `labels`: id to name. */
    async function open(o, picks = {}, labels = {}) {
        if (box || !o) return;
        [output, choose, names, passage, drawn, test] = [o, picks, labels, null, '', null];
        locked.clear();
        box = document.createElement('dialog');
        box.className = 'dsp lt';
        box.setAttribute('aria-labelledby', 'lt-title');
        box.innerHTML = `<header><h2 id="lt-title">Blind test: ${esc(output.label)}</h2><button type="button" data-act="close" aria-label="Close"><span class="icon icon-close"></span></button></header>
            <div class="dsp-list" data-part="body"><p class="dsp-sub">Loading…</p></div>
            <footer><p class="dsp-error" data-part="error" role="alert"></p><div class="ask-buttons" data-part="buttons"></div></footer>`;
        box.addEventListener('click', (e) => { const b = e.target.closest('button[data-act]'); if (b) acts[b.dataset.act](b); });
        box.addEventListener('cancel', (e) => { e.preventDefault(); leave(); });
        box.addEventListener('keydown', (e) => {   // a, b, x (1, 2) listen
            const key = { 1: 'one', 2: 'two' }[e.key] || e.key.toLowerCase();
            const b = running() && !e.ctrlKey && !e.metaKey && !e.altKey && box.querySelector(`[data-act="listen"][data-button="${CSS.escape(key)}"]`);
            if (b && !b.disabled) { e.preventDefault(); b.focus(); acts.listen(b); }
        });
        box.addEventListener('close', () => { clearTimeout(timer); box.remove(); box = null; });
        document.body.append(box);
        box.showModal();
        await run(() => api.getTest(), 0);
    }

    return { open, status: (s) => { lastStatus = s || lastStatus; } };
}
