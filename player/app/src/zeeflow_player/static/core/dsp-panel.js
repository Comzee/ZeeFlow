// SPDX-License-Identifier: MIT
/* ============================================================
   ZeeFlow Player — choosing the host's DSP, for both shells.
   Everything in the lists comes from the host: names, what an
   option gains and costs, and why this output cannot use one.
   Only the kinds the user changed are sent, together, because
   the host judges a combination as a whole.
   ============================================================ */

import * as api from './api.js';
import { busyWhile } from './dom.js';
import { esc } from './format.js';
import { reach } from './preload.js';

const KINDS = {
    filter_1x: ['Filter for 44.1 and 48 kHz', 'CD and most streams'],
    filter_hires: ['Filter for higher rates', 'Hi-res music'],
    shaper: ['Dither and noise shaping', 'For PCM'],
    modulator: ['Modulator', 'For DSD'],
    format: ['Output format', 'What is sent to the DAC'],
    rate: ['Which rate goes out', 'Family of the file, highest of either, or one for all music'],
    loudness: ['Loudness', 'Bass and treble at low volume'],
};

const DSD_FROM_HZ = 2822400;

/** Changed kinds only: {kind: id}. */
export function changes(kinds, picked) {
    return Object.fromEntries(kinds.filter((k) => picked[k.kind] !== undefined && picked[k.kind] !== k.chosen)
        .map((k) => [k.kind, picked[k.kind]]));
}

/** When these changes are heard if they are sent for the next track: 'now', 'next', or 'both', some now and some then.
 *  Loudness is like the volume: at once, unless the target plays from its memory (`reaches` false). */
export function heard(choose, playing, reaches) {
    const kinds = Object.keys(choose), loudness = kinds.includes('loudness');
    if (!playing || (reaches && loudness && kinds.length === 1)) return 'now';
    return reaches && loudness ? 'both' : 'next';
}

const TOAST = {
    now: 'New sound settings in use',
    next: 'New sound settings from the next track on',
    both: 'Loudness changed, the rest from the next track on',
};

const byAuthor = (o) => o.cpu_share != null && o.cpu_share_from !== 'host';

/** "Medium cost, 40 % of one core" when this host measured it. A figure from the author's machine reads
 *  "about 40 % of one core*": the star leads to the note under the list. Not measured is said, never 0. */
export function costText(o) {
    const share = o.cpu_share;
    const cpu = share == null ? 'processor use not measured'
        : share < 0.01 ? 'under 1 % of one core' : `${byAuthor(o) ? 'about ' : ''}${Math.round(share * 100)} % of one core`;
    return `${o.cost[0].toUpperCase()}${o.cost.slice(1)} cost, ${cpu}${byAuthor(o) ? '*' : ''}`;
}

/** "Sends 705.6 or 768 kHz", "Sends 44.1 to 768 kHz"; '' when the host does not know. */
export function ratesText(rates) {
    if (!rates || !rates.length) return '';
    const one = (hz) => (hz >= 1e6 ? [+(hz / 1e6).toFixed(4), 'MHz'] : [+(hz / 1e3).toFixed(4), 'kHz']);
    const shown = rates.length > 3 ? [rates[0], rates.at(-1)] : rates;
    const same = one(shown[0])[1] === one(shown.at(-1))[1];
    const parts = shown.map((hz, i) => one(hz)[0] + (same && i < shown.length - 1 ? '' : ' ' + one(hz)[1]));
    const last = parts.pop();
    return 'Sends ' + (parts.length ? `${parts.join(', ')} ${rates.length > 3 ? 'to' : 'or'} ${last}` : last);
}

/** The kind that has no effect with the chosen output format, or null: a shaper works on PCM only,
 *  a modulator on DSD only. The control API's rule: a format is DSD exactly when its rates are 2822400 or more.
 *  With 'follow' the music decides between the two, so both count. */
export function idleKind(kinds, picked) {
    const format = kinds.find((k) => k.kind === 'format');
    const option = format?.options.find((o) => o.id === (picked.format ?? format.chosen));
    if (!option || option.id === 'follow') return null;
    return option.rates_hz?.[0] >= DSD_FROM_HZ ? 'shaper' : 'modulator';   // DSD always gives its rates
}

const CHEVRON = '<span class="icon icon-chevron-down"></span>';
const FOLD_FROM = 12;   // a longer list folds its groups

/** The host's list cut where `group` changes: [{name, options}]. It is in the order to show. */
export function groups(options) {
    const out = [];
    for (const o of options) {
        const name = o.group || '';
        if (!out.length || out.at(-1).name !== name) out.push({ name, options: [] });
        out.at(-1).options.push(o);
    }
    return out;
}

/* A short list has headings. A long one folds its groups, open where the chosen option is. */
function optionsHtml(k, picked) {
    const all = groups(k.options);
    const html = (g) => g.options.map((o) => optionHtml(k, o, picked)).join('');
    if (all.length < 2 || k.options.length < FOLD_FROM) {
        return all.map((g) => (g.name && all.length > 1 ? `<h3>${esc(g.name)}</h3>` : '') + html(g)).join('');
    }
    return all.map((g) => {
        const mine = g.options.find((o) => o.id === picked);
        return `<details class="dsp-group" data-group="${esc(g.name)}"${mine ? ' open' : ''}>
            <summary><span>${esc(g.name || 'Other')} <span class="dsp-count">${g.options.length}</span></span>
                <span class="dsp-now">${mine ? esc(mine.name) : ''}</span>${CHEVRON}</summary>
            ${html(g)}
        </details>`;
    }).join('');
}

function optionHtml(k, o, picked) {
    return `<label class="dsp-option${o.refused ? ' refused' : ''}">
        <input type="radio" name="dsp-${esc(k.kind)}" data-kind="${esc(k.kind)}" value="${esc(o.id)}"${o.id === picked ? ' checked' : ''}${o.refused ? ' disabled' : ''}>
        <span class="dsp-text">
            <span class="dsp-name">${esc(o.name)}${o.recommended ? ' <span class="dsp-tag">Recommended</span>' : ''}</span>
            <span class="dsp-summary">${esc(o.summary)}</span>
            ${(o.refused ? [`Not possible here: ${o.refused}`] : [costText(o), ratesText(o.rates_hz)])
                .filter(Boolean).map((line) => `<span class="dsp-sub">${esc(line)}</span>`).join('')}
        </span>
    </label>`;
}

export function kindHtml(k, picked, open) {
    const [title, sub] = KINDS[k.kind] || [k.kind, ''];
    const now = k.options.find((o) => o.id === picked);
    return `<details data-kind="${esc(k.kind)}"${open ? ' open' : ''}>
        <summary><span class="dsp-kind">${esc(title)}<span class="dsp-sub">${esc(sub)}</span></span>
            <span class="dsp-now">${esc(now ? now.name : picked)}</span>${CHEVRON}</summary>
        <div role="radiogroup" aria-label="${esc(title)}">${optionsHtml(k, picked)}</div>
    </details>`;
}

/** toast(text): the shell's toast. compare(output, choose, names): opens the blind test of the picks (core/listening-test.js).
 *  Returns { open(output), status(s), canCompare(yes) }. */
export function initDspPanel({ toast, compare }) {
    let comparable = false;
    let box = null, output = null, data = null, picked = {}, playing = false, nowReaches = false, offered = false, seen = '', loadSeq = 0;
    const part = (name) => box.querySelector(`[data-part="${name}"]`);

    function say(text) { part('error').textContent = text; }

    function buttons(busy = false) {
        const choose = data ? changes(data.kinds, picked) : {};
        const atOnce = heard(choose, playing, nowReaches) === 'now';
        offered = playing && nowReaches;
        part('next').disabled = part('now').disabled = busy || !Object.keys(choose).length;
        part('now').hidden = !offered || atOnce;
        part('next').textContent = atOnce ? 'Use' : 'Use from the next track';
    }

    /* Dimmed, not locked: it can be chosen now for the day the format changes. */
    function markIdle() {
        const idle = idleKind(data.kinds, picked);
        for (const d of box.querySelectorAll('details[data-kind]')) {
            const off = d.dataset.kind === idle;
            d.classList.toggle('idle', off);
            d.querySelector('.dsp-kind .dsp-sub').textContent = off
                ? `No effect while the output format is ${idle === 'shaper' ? 'DSD' : 'PCM'}` : KINDS[d.dataset.kind]?.[1] || '';
        }
    }

    /* The user picked another option: the lines above the list name it. */
    function markPicked(details, name, input) {
        for (const now of details.querySelectorAll('.dsp-group .dsp-now')) now.textContent = '';
        for (const s of [details, input.closest('.dsp-group')]) if (s) s.querySelector('.dsp-now').textContent = name;
    }

    function render() {
        const focus = document.activeElement?.dataset.kind;
        const open = new Set([...box.querySelectorAll('details[data-kind][open]')].map((d) => d.dataset.kind));
        const groupsOf = (kind) => [...box.querySelectorAll(`details[data-kind="${CSS.escape(kind)}"] .dsp-group`)];
        const folds = new Map(data.kinds.map((k) => [k.kind, new Map(groupsOf(k.kind).map((g) => [g.dataset.group, g.open]))]));
        const scroll = part('list').scrollTop;
        part('list').innerHTML = data.kinds.length
            ? data.kinds.map((k) => kindHtml(k, picked[k.kind] ?? k.chosen, open.has(k.kind))).join('')
            : '<p class="dsp-sub">This host has nothing to choose here.</p>';
        for (const [kind, was] of folds) {   // what the user folded or opened stays so
            for (const g of groupsOf(kind)) g.open = was.get(g.dataset.group) ?? g.open;
        }
        part('list').scrollTop = scroll;
        markIdle();
        if (focus) box.querySelector(`input[data-kind="${CSS.escape(focus)}"]:checked`)?.focus({ preventScroll: true });   // the list is new
        part('measured').hidden = !data.kinds.some((k) => k.options.some((o) => byAuthor(o) && !o.refused));
        part('kept').hidden = data.kept;
        buttons();
    }

    async function load() {
        const mine = ++loadSeq, forBox = box;
        try {
            const answer = await api.getDsp(output.name, { silent: true });
            if (mine !== loadSeq || box !== forBox) return;
            data = answer;
            render();
        } catch (e) {
            if (mine === loadSeq && box === forBox) say(e.message || 'The host does not answer');
        }
    }

    async function apply(button) {
        const choose = changes(data.kinds, picked), forBox = box;
        // What is heard at once is asked for at once: a target that loads the music has to load it again.
        const when = button === 'now' || (playing && heard(choose, playing, nowReaches) === 'now') ? 'now' : 'next_track';
        say('');
        buttons(true);
        try {
            await busyWhile([part(button)], api.setDsp(output.name, choose, when, { silent: true }));
            toast(TOAST[when === 'now' ? 'now' : heard(choose, playing, nowReaches)]);
            if (box !== forBox) return;
            picked = {};
            await load();
        } catch (e) {
            if (box !== forBox) return;
            if (!e.declined) say(e.message);
            if (e.code === 'no_such_option') { picked = {}; await load(); }   // the host's list has changed
            buttons();
        }
    }

    function open(o) {
        if (box || !o) return;
        output = o;
        data = null;
        picked = {};
        box = document.createElement('dialog');
        box.className = 'dsp';
        box.setAttribute('aria-labelledby', 'dsp-title');
        box.innerHTML = `<header><h2 id="dsp-title">Sound: ${esc(o.label)}</h2>
                <button type="button" data-part="close" aria-label="Close"><span class="icon icon-close"></span></button></header>
            <div class="dsp-list" data-part="list"><p class="dsp-sub">Loading…</p></div>
            <footer>
                <p class="dsp-sub" data-part="measured" hidden>* Scaled from a measurement on the author's computer (for ZeeFlow's own parts an Intel i9-12900K), not measured on this host.</p>
                <p class="dsp-sub" data-part="pending" hidden>Your choice is heard from the next track on.</p>
                <p class="dsp-sub" data-part="kept" hidden>This host forgets the choice when it starts again.</p>
                <p class="dsp-error" data-part="error" role="alert"></p>
                <div class="ask-buttons"><button type="button" data-part="compare"${comparable && compare ? '' : ' hidden'}>Compare blind</button><button type="button" data-part="now">Use now</button>
                    <button type="button" class="ask-yes" data-part="next">Use</button></div>
            </footer>`;
        part('now').title = 'Heard at once. The track starts again at its place if the output rate or the modulator changes';
        box.addEventListener('change', (e) => {
            if (!e.target.dataset.kind) return;
            picked[e.target.dataset.kind] = e.target.value;
            const k = data.kinds.find((x) => x.kind === e.target.dataset.kind);
            markPicked(e.target.closest('details[data-kind]'), k.options.find((x) => x.id === e.target.value).name, e.target);
            markIdle();
            say('');
            buttons();
        });
        box.addEventListener('toggle', (e) => {   // a long list opens at the chosen one
            if (e.target.open && e.target.dataset.kind) e.target.querySelector('input:checked')?.closest('label').scrollIntoView({ block: 'nearest' });
        }, true);
        part('close').addEventListener('click', () => box.close());
        part('compare').title = 'Hear what is used now and your picks without knowing which one plays';
        part('compare').addEventListener('click', () => {
            const picks = data ? changes(data.kinds, picked) : {}, o = output;
            const names = Object.fromEntries((data?.kinds || []).flatMap((k) => k.options.map((x) => [x.id, x.name])));
            box.close();
            compare(o, picks, names);
        });
        part('now').addEventListener('click', () => apply('now'));
        part('next').addEventListener('click', () => apply('next'));
        box.addEventListener('click', (e) => { if (e.target === box) box.close(); });   // the backdrop
        box.addEventListener('close', () => { box.remove(); box = null; });
        document.body.append(box);
        box.showModal();
        buttons();
        seen = JSON.stringify(lastDsp?.chosen);
        status(lastStatus);
        load();
    }

    let lastStatus = null, lastDsp = null;

    function status(s) {
        if (!s) return;
        lastStatus = s;
        lastDsp = s.dsp || null;
        playing = (parseInt(s.state) || 0) !== 0;
        nowReaches = !output || reach(s, output).dspNow;   // a target that plays from its memory
        if (!box || s.active_output !== output.name) return;
        part('pending').hidden = !(lastDsp && lastDsp.pending);
        const chosen = JSON.stringify(lastDsp?.chosen);
        if (chosen !== seen) { seen = chosen; load(); }   // changed elsewhere; the user's own picks stay
        else if (offered !== (playing && nowReaches)) buttons();
    }

    return { open, status, canCompare: (yes) => { comparable = yes; } };
}
