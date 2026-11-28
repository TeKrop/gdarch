// Replays each ```console block inside a `<div class="termy" markdown>` as an animated
// terminal: a line that starts with `$ ` is typed, and the lines after it print at once.
// The block stays static for a reader who asks for reduced motion. Adapted from FastAPI's
// docs/en/docs/js/custom.js (MIT).
const PROMPT = '$ ';

// The block's lines as Termynal line data: each command, then the output after it in one line.
function lineData(text) {
    const lines = [];
    let output = [];
    const flush = () => {
        if (output.length) lines.push({ value: escape(output.join('\n')) });
        output = [];
    };
    for (const line of text.replace(/\n$/, '').split('\n')) {
        if (line.startsWith(PROMPT)) {
            flush();
            lines.push({ type: 'input', value: escape(line.slice(PROMPT.length)) });
        } else {
            output.push(line);
        }
    }
    flush();
    return lines;
}

// Termynal writes a line's value as HTML, and the output may hold `<` or `&`.
function escape(text) {
    const span = document.createElement('span');
    span.textContent = text;
    return span.innerHTML;
}

if (!matchMedia('(prefers-reduced-motion: reduce)').matches) {
    const pending = [];
    for (const block of document.querySelectorAll('.termy .highlight')) {
        const terminal = document.createElement('div');
        block.after(terminal);
        block.hidden = true;
        const data = lineData(block.querySelector('code').textContent);
        pending.push(new Termynal(terminal, { lineData: data, noInit: true, lineDelay: 500 }));
    }
    // A terminal starts once it scrolls into view.
    const observer = new IntersectionObserver((entries) => {
        for (const entry of entries.filter((entry) => entry.isIntersecting)) {
            observer.unobserve(entry.target);
            pending.find((termynal) => termynal.container === entry.target).init();
        }
    });
    for (const termynal of pending) observer.observe(termynal.container);
}
