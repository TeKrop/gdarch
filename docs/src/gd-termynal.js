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
        if (output.length) lines.push({ value: output.join('\n') });
        output = [];
    };
    for (const line of text.replace(/\n$/, '').split('\n')) {
        if (line.startsWith(PROMPT)) {
            flush();
            lines.push({ type: 'input', value: escape(line.slice(PROMPT.length)) });
        } else {
            output.push(paint(escape(line)));
        }
    }
    flush();
    return lines;
}

// gdarch's text styles (src/output/style.rs) as the `ty-` classes of gdarch.css, each found
// by its place in an escaped line of a `check` report, so `->` reads `-&gt;`. In order:
// the colons of a position, then the header's bold path and its level and rule ID.
// shortcut: knows the regular `check` report only; add a pattern when a block shows another command.
const STYLES = [
    [/:(?=\d|\s(?:error|warning)\[)/g, '<span class="ty-colon">:</span>'],
    [/^(\S+?)(<span class="ty-colon">.*?) (error|warning)(\[[\w-]+\])/, '<b>$1</b>$2 <span class="ty-$3">$3$4</span>'],
    // A related line's arrow and kind, and the line counting the rest.
    [/ -&gt; /g, ' <span class="ty-dim">-&gt;</span> '],
    [/^(\s.* )(\([^)]*\))$/, '$1<span class="ty-dim">$2</span>'],
    [/^\s+\.\.\. .*$/, '<span class="ty-dim">$&</span>'],
    // The summary lines and the closing hint.
    [/^Checked|^All checks passed/, '<span class="ty-verb">$&</span>'],
    [/\d+ (?:unparsed|unresolved)/g, '<span class="ty-caution">$&</span>'],
    [/^(Found )(\d+ errors?)/, '$1<span class="ty-error">$2</span>'],
    [/^(Found .*?)(\d+ warnings?)/, '$1<span class="ty-warning">$2</span>'],
    [/\(\d+ baselined\)$/, '<span class="ty-dim">$&</span>'],
    [/^Read .* rule .*$/, '<span class="ty-dim">$&</span>'],
];

// An escaped output line with gdarch's styles.
function paint(line) {
    return STYLES.reduce((painted, [pattern, styled]) => painted.replace(pattern, styled), line);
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
