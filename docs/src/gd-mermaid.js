// Renders ```mermaid fences in the light DOM, so gdarch.css can style them.
// Zensical's own renderer uses a closed shadow root that page CSS can't reach.
const dark = document.body.getAttribute('data-md-color-scheme') === 'slate';
mermaid.initialize({ startOnLoad: false, theme: dark ? 'dark' : 'default' });
mermaid.run({ querySelector: 'div.gd-mermaid' });
// Mermaid draws a diagram once, so a palette switch reloads the page to redraw it.
new MutationObserver(() => location.reload()).observe(document.body, { attributeFilter: ['data-md-color-scheme'] });
