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
        addExpand(svg.parentElement);
    }
});

// An Expand button opens the diagram in a dialog that fills the window. The dialog sits
// inside the diagram's div, so gdarch.css still colors it, and it moves the SVG rather
// than copying it, since Mermaid's styles and arrowheads hang on the SVG's ids.
function addExpand(diagram) {
    const svg = diagram.querySelector('svg');
    const dialog = document.createElement('dialog');
    dialog.className = 'gd-mermaid-dialog';
    dialog.addEventListener('close', () => diagram.prepend(svg));
    // A click on the backdrop or the diagram closes it, as does Esc.
    dialog.addEventListener('click', () => dialog.close());
    const button = document.createElement('button');
    button.className = 'gd-mermaid-expand md-icon';
    button.type = 'button';
    button.title = 'Expand the diagram';
    button.setAttribute('aria-label', 'Expand the diagram');
    button.addEventListener('click', () => {
        dialog.append(svg);
        dialog.showModal();
    });
    diagram.append(button, dialog);
}
// Mermaid draws a diagram once, so a palette switch reloads the page to redraw it.
new MutationObserver(() => location.reload()).observe(document.body, { attributeFilter: ['data-md-color-scheme'] });
