// SPDX-License-Identifier: MIT
/* ============================================================
   ZeeFlow Player — shared DOM glue. Event delegation over
   data-action attributes replaces inline onclick strings: no
   handler code in generated HTML, no window-global functions.
   ============================================================ */

/**
 * Wire a data-action dispatch table. One document-level listener per event
 * type; the innermost [data-action] ancestor of the click wins (so an
 * artist link inside a track row doesn't also trigger the row).
 *
 * table: { actionName: (el, event) => ... }
 * changeTable: { actionName: ... } for data-action-change on <select>/<input>.
 *
 * Keyboard: Enter/Space activates non-native elements that carry
 * data-action + role="button"; native buttons/links/inputs keep their
 * built-in behavior (click fires anyway).
 */
export function bindActions(table, changeTable = {}) {
    document.addEventListener('click', (e) => {
        const el = e.target.closest('[data-action]');
        if (!el) return;
        const fn = table[el.dataset.action];
        if (!fn) return;
        if (el.tagName === 'A') e.preventDefault();
        fn(el, e);
    });
    document.addEventListener('keydown', (e) => {
        if (e.key !== 'Enter' && e.key !== ' ') return;
        const el = e.target.closest('[data-action]');
        if (!el || ['BUTTON', 'A', 'INPUT', 'SELECT', 'TEXTAREA'].includes(el.tagName)) return;
        const fn = table[el.dataset.action];
        if (!fn) return;
        e.preventDefault();
        fn(el, e);
    });
    document.addEventListener('change', (e) => {
        const el = e.target.closest('[data-action-change]');
        if (!el) return;
        changeTable[el.dataset.actionChange]?.(el, e);
    });
}

// --- Toast ---

let toastHost = null;

export function initToast(host) { toastHost = host; }

/**
 * Show a toast. Optional action button: toast('Queue cleared', 6000,
 * { actionLabel: 'Undo', onAction: fn }) — activating it dismisses the toast
 * and runs fn. Plain toasts stay pointer-transparent; only .has-action ones
 * accept input (the mobile toast host is pointer-events: none).
 */
export function toast(msg, ms = 3000, { actionLabel, onAction } = {}) {
    const el = document.createElement('div');
    el.className = 'toast';
    const text = document.createElement('span');
    text.className = 'toast-msg';
    text.textContent = msg;
    el.appendChild(text);
    let timer;
    const dismiss = () => {
        clearTimeout(timer);
        el.classList.remove('show');
        setTimeout(() => el.remove(), 300);
    };
    if (actionLabel && onAction) {
        el.classList.add('has-action');
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.className = 'toast-action';
        btn.textContent = actionLabel;
        btn.addEventListener('click', () => { dismiss(); onAction(); });
        el.appendChild(btn);
    }
    (toastHost || document.body).appendChild(el);
    requestAnimationFrame(() => el.classList.add('show'));
    timer = setTimeout(dismiss, ms);
}

// --- Image fallback (replaces inline onerror handlers) ---

/**
 * One capture-phase error listener for every <img>. Default: swap to the
 * placeholder once. data-fbk="hide" hides the image instead (cards whose
 * layout expects the img gone when artwork is missing).
 */
export function initImageFallback(placeholder) {
    document.addEventListener('error', (e) => {
        const img = e.target;
        if (!(img instanceof HTMLImageElement) || img.dataset.fbkDone) return;
        img.dataset.fbkDone = '1';
        if (img.dataset.fbk === 'hide') img.style.display = 'none';
        else img.src = placeholder;
    }, true);
}

/** Marks the pressed button(s) until the promise ends: a host may take seconds to answer. */
export function busyWhile(els, promise) {
    for (const el of els) el.setAttribute('aria-busy', 'true');
    return promise.finally(() => { for (const el of els) el.removeAttribute('aria-busy'); });
}
