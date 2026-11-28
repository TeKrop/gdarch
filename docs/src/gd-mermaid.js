// Renders ```mermaid fences in the light DOM, so gdarch.css can style them.
// Zensical's own renderer uses a closed shadow root that page CSS can't reach.
const dark = document.body.getAttribute('data-md-color-scheme') === 'slate';
mermaid.initialize({ startOnLoad: false, theme: dark ? 'dark' : 'default' });
// A diagram fills the content's width, but grows to at most this many times its drawn size,
// so a small diagram's text doesn't dwarf the page's. Mermaid writes the drawn width as max-width.
const MAX_SCALE = 1.5;
mermaid.run({ querySelector: 'div.gd-mermaid' }).then(() => {
    for (const svg of document.querySelectorAll('div.gd-mermaid svg')) {
        svg.style.maxWidth = `${parseFloat(svg.style.maxWidth) * MAX_SCALE}px`;
    }
});
// Mermaid draws a diagram once, so a palette switch reloads the page to redraw it.
new MutationObserver(() => location.reload()).observe(document.body, { attributeFilter: ['data-md-color-scheme'] });
