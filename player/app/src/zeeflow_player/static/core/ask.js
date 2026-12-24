// SPDX-License-Identifier: MIT
// One yes/no question to the user, as a modal dialog. The safe answer has the focus; Escape means no.

export function askUser(question, yes, no = 'Cancel') {
    return new Promise((resolve) => {
        const box = document.createElement('dialog');
        box.className = 'ask';
        const text = document.createElement('p');
        text.id = 'ask-text';
        text.textContent = question;
        box.setAttribute('aria-labelledby', text.id);
        const row = document.createElement('div');
        row.className = 'ask-buttons';
        for (const [label, value] of [[no, ''], [yes, 'yes']]) {
            const b = document.createElement('button');
            b.type = 'button';
            b.textContent = label;
            b.autofocus = !value;
            if (value) b.className = 'ask-yes';
            b.addEventListener('click', () => box.close(value));
            row.append(b);
        }
        box.append(text, row);
        box.addEventListener('close', () => { box.remove(); resolve(box.returnValue === 'yes'); });
        document.body.append(box);
        box.showModal();
    });
}
