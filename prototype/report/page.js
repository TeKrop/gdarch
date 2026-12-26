// PROTOTYPE for issue #34, never merged. Question: how should the report look and behave?
// Three layouts of the same facts, on teklondike's real data: A document, B workbench, C questions.
// The URL fragment holds the whole view, so Back works and a view is a link.
"use strict";
const D = JSON.parse(document.getElementById("data").textContent);
const F = D.files.map(([path, loc, layer], i) => ({ i, path, loc, layer, out: [], in: [], v: [] }));
const byPath = new Map(F.map(f => [f.path, f]));
const P = D.deps.map(([a, b, kinds]) => ({ a, b, kinds, key: a + ">" + b, inferred: kinds.every(k => k[3]) }));
const pairOf = new Map(P.map(p => [p.key, p]));
P.forEach(p => { F[p.a].out.push(p); F[p.b].in.push(p); });
D.violations.sort((x, y) => x.baselined - y.baselined || y.error - x.error || x.rule.localeCompare(y.rule) || x.path.localeCompare(y.path));
D.violations.forEach((v, i) => { v.i = i; byPath.get(v.path)?.v.push(v); });
const base = p => p.slice(p.lastIndexOf("/") + 1);
const dir = p => p.includes("/") ? p.slice(0, p.lastIndexOf("/")) : "";
const plural = (n, w) => `${n} ${w}${n === 1 ? "" : "s"}`;

// --- Folder groups -------------------------------------------------------
const folders = new Set();
F.forEach(f => { for (let d = dir(f.path); d; d = dir(d)) folders.add(d); });
const within = (path, folder) => !folder || path.startsWith(folder + "/");
const filesIn = folder => F.filter(f => within(f.path, folder));
const childFolders = folder => [...folders].filter(d => dir(d) === folder).sort();
// Opens below any folder that holds at least 80% of the files.
let START = "";
for (;;) { const big = childFolders(START).find(d => filesIn(d).length >= .8 * F.length); if (!big) break; START = big; }
const short = path => START && within(path, START) ? path.slice(START.length + 1) : path;
function groupsAtStart() {
  const g = childFolders(START).map(d => ({ id: d, files: filesIn(d) }));
  for (let d = START; ; d = dir(d)) {
    const own = F.filter(f => dir(f.path) === d);
    if (own.length) g.push({ id: d || ".", files: own, own: true });
    if (d) childFolders(dir(d)).filter(x => x !== d).forEach(x => g.push({ id: x, files: filesIn(x) }));
    if (!d) break;
  }
  return g;
}
const G = groupsAtStart();
const groupOf = []; G.forEach((g, i) => g.files.forEach(f => groupOf[f.i] = i));
G.forEach((g, i) => {
  const incoming = new Set(), outgoing = new Set();
  P.forEach(p => { const a = groupOf[p.a] === i, b = groupOf[p.b] === i; if (b && !a) incoming.add(p.a); if (a && !b) outgoing.add(p.a); });
  g.ca = incoming.size; g.ce = outgoing.size; g.inst = g.ca + g.ce ? g.ce / (g.ca + g.ce) : null;
});
const between = new Map();
P.forEach(p => { const a = groupOf[p.a], b = groupOf[p.b]; if (a !== b) { const k = a + ">" + b; (between.get(k) || between.set(k, []).get(k)).push(p); } });
// Compares each pair in the deepest folder that holds both files, as folder-cycle does.
const crossings = new Map();
P.forEach(p => {
  const a = F[p.a].path, b = F[p.b].path; let at = dir(a); while (at && !within(b, at)) at = dir(at);
  const group = x => { const rest = at ? x.slice(at.length + 1) : x; const s = rest.indexOf("/"); return s < 0 ? (at || ".") : (at ? at + "/" : "") + rest.slice(0, s); };
  const x = group(a), y = group(b); if (x === y) return;
  const m = crossings.get(at) || crossings.set(at, new Map()).get(at); const k = x + ">" + y;
  (m.get(k) || m.set(k, []).get(k)).push(p);
});
function components(keys) {
  const next = new Map(); keys.forEach(k => { const [a, b] = k.split(">"); (next.get(a) || next.set(a, []).get(a)).push(b); if (!next.has(b)) next.set(b, []); });
  const reach = s => { const seen = new Set(), q = [s]; while (q.length) for (const n of next.get(q.pop())) if (!seen.has(n)) { seen.add(n); q.push(n); } return seen; };
  const r = new Map([...next.keys()].map(k => [k, reach(k)])), done = new Set(), out = [];
  for (const k of [...next.keys()].sort()) if (!done.has(k) && r.get(k).has(k)) { const c = [...next.keys()].filter(o => r.get(k).has(o) && r.get(o).has(k)).sort(); c.forEach(o => done.add(o)); if (c.length > 1) out.push(c); }
  return out;
}
const TW = [], FT = [];
for (const [at, m] of crossings) {
  for (const [k, pairs] of m) { const [a, b] = k.split(">"); const back = m.get(b + ">" + a); if (back && (pairs.length < back.length || pairs.length === back.length && a < b)) TW.push({ at, a, b, small: pairs, big: back }); }
  for (const members of components([...m.keys()])) FT.push({ at, members, pairs: [...m].filter(([k]) => k.split(">").every(x => members.includes(x))).flatMap(([, p]) => p) });
}
TW.sort((x, y) => x.small.length - y.small.length || y.big.length - x.big.length);
FT.sort((x, y) => y.members.length - x.members.length);
function shortestCycle(start, keys) {
  const next = new Map(); keys.forEach(k => { const [a, b] = k.split(">"); (next.get(a) || next.set(a, []).get(a)).push(b); });
  const parent = new Map(), q = [start];
  while (q.length) { const n = q.shift(); for (const m of (next.get(n) || []).sort()) { if (m === start) { const c = [start]; for (let x = n; x !== start; x = parent.get(x)) c.unshift(x); return [start, ...c]; } if (!parent.has(m)) { parent.set(m, n); q.push(m); } } }
  return [];
}
const inside = files => { const s = new Set(files); return P.filter(p => s.has(p.a) && s.has(p.b)); };
const T = D.tangles.map(files => { const pairs = inside(files); return { files, pairs, cycle: shortestCycle(String(files[0]), pairs.map(p => p.key)).map(Number) }; }).sort((a, b) => b.files.length - a.files.length);
FT.forEach(t => { const m = crossings.get(t.at); t.cycle = shortestCycle(t.members[0], [...m.keys()].filter(k => k.split(">").every(x => t.members.includes(x)))); });

// --- Entry points and reach ---------------------------------------------
const entries = [{ name: "Main scene", path: D.main }, ...D.autoloads.map(([name, path]) => ({ name: `Autoload ${name}`, path, auto: true }))];
const isEntry = new Set(entries.map(e => e.path));
const parentOf = new Map(); { const q = []; entries.forEach(e => { const f = byPath.get(e.path); if (f) { parentOf.set(f.i, null); q.push(f.i); } }); while (q.length) { const n = q.shift(); for (const p of F[n].out) if (!parentOf.has(p.b)) { parentOf.set(p.b, p.key); q.push(p.b); } } }
function entryPath(i) { if (!parentOf.has(i)) return null; const c = [i]; for (let k = parentOf.get(i); k; k = parentOf.get(+k.split(">")[0])) c.unshift(+k.split(">")[0]); return c; }
function reach(i, way, via) {
  const seen = new Set([i]), keys = new Set();
  if (via === "signals") {
    const go = (flows) => flows.forEach(f => { const a = byPath.get(f.from).i, b = byPath.get(f.to).i; const k = a + ">" + b; if (keys.has(k + f.signal)) return; keys.add(k + f.signal); seen.add(a); seen.add(b);
      if (way === "down" && f.relay) go(D.flows.filter(g => g.from === f.to && g.signal === f.relay)); if (way === "up") go(D.flows.filter(g => g.to === f.from && g.relay === f.signal)); });
    go(D.flows.filter(f => (way === "down" ? f.from : f.to) === F[i].path)); return { files: seen, keys: new Set([...keys].map(k => k.match(/^\d+>\d+/)[0])) };
  }
  const q = [i]; while (q.length) for (const p of F[q.pop()][way === "down" ? "out" : "in"]) { keys.add(p.key); const n = way === "down" ? p.b : p.a; if (!seen.has(n)) { seen.add(n); q.push(n); } }
  return { files: seen, keys };
}

// --- View state, held by the fragment -----------------------------------
const VARIANTS = { A: "Document", B: "Workbench", C: "Questions" };
let S;
function read() { const q = new URLSearchParams(location.hash.slice(1)); const g = (k, d) => q.get(k) ?? d;
  S = { variant: VARIANTS[g("variant")] ? g("variant") : "B", form: g("form", ""), focus: g("focus", ""), reach: g("reach", ""), via: g("via", "deps"), open: new Set(), arrows: g("arrows", "focus"), layers: g("layers", ""), signals: g("signals", ""), tab: g("tab", ""), alone: g("alone", "") }; }
function go(change) { const n = { ...S, ...change }; if ("focus" in change && !("reach" in change)) n.reach = ""; const q = new URLSearchParams(); for (const [k, v] of Object.entries(n)) { if (k === "open") [...v].sort().forEach(o => q.append("open", o)); else if (v && !(k === "arrows" && v === "focus") && !(k === "via" && v === "deps")) q.set(k, v); } location.hash = q; read(); }

// What the focus covers: files, file pairs, and the core of both.
function selection(focus = S.focus) {
  if (!focus) return null; const [kind, ...r] = focus.split(":"), id = r.join(":");
  const s = { kind, id, files: new Set(), keys: new Set(), core: new Set(), coreKeys: new Set() };
  const add = (pairs, core) => pairs.forEach(p => { s.keys.add(p.key); s.files.add(p.a).add(p.b); if (core) s.coreKeys.add(p.key); });
  if (kind === "file") { const f = byPath.get(id); if (!f) return null; s.file = f; s.core.add(f.i); s.files.add(f.i); if (S.reach) { const x = reach(f.i, S.reach, S.via); s.files = x.files; s.keys = x.keys; } else add([...f.in, ...f.out]); }
  else if (kind === "folder") { const list = id === "." ? F.filter(f => !dir(f.path)) : filesIn(id); const set = new Set(list.map(f => f.i)); list.forEach(f => { s.core.add(f.i); s.files.add(f.i); }); add(P.filter(p => set.has(p.a) !== set.has(p.b))); s.folder = { id, list, set }; }
  else if (kind === "violation") { const v = s.v = D.violations[id]; if (!v) return null; const f = byPath.get(v.path); add(v.pairs.map(([a, b]) => pairOf.get(a + ">" + b)).filter(Boolean));
    if (v.members.length) v.members.forEach(m => byPath.get(m) ? s.core.add(byPath.get(m).i) : 0); else if (f) { s.core.add(f.i); s.files.add(f.i); }
    if (v.to && f) { const p = pairOf.get(f.i + ">" + byPath.get(v.to).i); if (p) add([p], true); } }
  else if (kind === "tangle") { const t = s.t = T[id]; add(t.pairs); for (let i = 1; i < t.cycle.length; i++) s.coreKeys.add(t.cycle[i - 1] + ">" + t.cycle[i]); t.cycle.forEach(i => s.core.add(i)); }
  else if (kind === "folders") { const t = s.ft = FT[id]; add(t.pairs); }
  else if (kind === "link") { const [a, b] = id.split(">"); const A = new Set(id && listOf(a)), B = new Set(listOf(b)); const ab = P.filter(p => A.has(p.a) && B.has(p.b)), ba = P.filter(p => B.has(p.a) && A.has(p.b)); s.link = { a, b, ab, ba }; add(ab); add(ba); (ab.length && ba.length ? (ab.length <= ba.length ? ab : ba) : []).forEach(p => s.coreKeys.add(p.key)); }
  else if (kind === "signal") { const f = s.flow = D.flows[id]; const a = byPath.get(f.from).i, b = byPath.get(f.to).i; s.files.add(a).add(b); s.core.add(a).add(b); s.keys.add(a + ">" + b); s.coreKeys.add(a + ">" + b); }
  return s;
}
// A folder that holds the other side of a link stands for its own files only.
function listOf(id) { const g = G.find(g => g.id === id); if (g) return g.files.map(f => f.i); return F.filter(f => id === "." ? !dir(f.path) : within(f.path, id)).map(f => f.i); }

// --- DOM helpers ---------------------------------------------------------
function h(tag, props = {}, ...kids) {
  const svg = ["svg", "path", "g", "text", "circle", "rect", "defs", "marker"].includes(tag);
  const e = svg ? document.createElementNS("http://www.w3.org/2000/svg", tag) : document.createElement(tag);
  for (const [k, v] of Object.entries(props)) { if (v == null || v === false) continue; if (k.startsWith("on")) e.addEventListener(k.slice(2), v); else if (k === "focus") { e.dataset.focus = v; } else e.setAttribute(k, v === true ? "" : v); }
  e.append(...kids.flat(9).filter(k => k != null && k !== false)); return e;
}
const focusOn = (focus, ...kids) => h("button", { class: "link", focus }, ...kids);
const fileLink = (path, text) => byPath.has(path) ? h("button", { class: "link path", focus: "file:" + path }, text || short(path)) : h("span", { class: "path" }, path);
const folderLink = id => h("button", { class: "link path", focus: "folder:" + id }, (short(id) || id) + "/");
const mark = v => h("span", { class: "mark " + (v.baselined ? "base" : "new") }, v.baselined ? "◇ baseline" : "▲ new");
const marks = vs => { const n = vs.filter(v => !v.baselined).length, b = vs.length - n; return [n ? h("span", { class: "mark new" }, "▲ " + n) : null, b ? h("span", { class: "mark base" }, "◇ " + b) : null]; };
const tip = document.getElementById("tip");
function showTip(e, text) { if (!text) { tip.hidden = true; return; } tip.textContent = text; tip.hidden = false; const x = Math.min(e.clientX + 14, innerWidth - tip.offsetWidth - 8), y = Math.min(e.clientY + 14, innerHeight - tip.offsetHeight - 8); tip.style.left = x + "px"; tip.style.top = y + "px"; }
document.addEventListener("pointermove", e => { const t = e.target.closest?.("[data-tip]"); if (t) showTip(e, t.dataset.tip); else if (!e.target.closest?.(".cy")) showTip(e, ""); });
document.addEventListener("click", e => { const t = e.target.closest?.("[data-focus]"); if (t && !e.target.closest("a")) { e.preventDefault(); go({ focus: S.focus === t.dataset.focus && t.tagName !== "BUTTON" ? "" : t.dataset.focus }); } });
document.addEventListener("keydown", e => { if (e.target.matches("input,select,textarea")) return; if (e.key === "Escape") go({ focus: "" }); if (e.key === "Enter" && e.target.matches("tr[data-focus],g[data-focus]")) go({ focus: e.target.dataset.focus }); if (e.key === "ArrowLeft" || e.key === "ArrowRight") cycle(e.key === "ArrowLeft" ? -1 : 1); });
const cycle = n => { const k = Object.keys(VARIANTS); go({ variant: k[(k.indexOf(S.variant) + n + k.length) % k.length], tab: "", form: "" }); };

// --- The map, in four forms ----------------------------------------------
const FORMS = { graph: "Graph", matrix: "Matrix", squares: "Squares", ring: "Ring" };
let map = null;
const USE = { graph: "How folders depend on each other. Zoom for more arrows, double-click a folder to open it.", matrix: "The same dependencies as a table. A row depends on a column.", squares: "Where the files with many users and the violations are.", ring: "Every link of a file at once. Click a file on the circle." };
function makeMap(defaultForm = "graph") {
  const bar = h("div", { class: "bar" }), stage = h("div", { class: "stage" }), legend = h("div", { class: "legend" });
  const root = h("div", { class: "panel map" }, bar, stage, legend);
  map = { root, bar, stage, legend, defaultForm, key: null, cy: null };
  return root;
}
function updateMap() {
  if (!map) return; const form = S.form || map.defaultForm;
  const btn = (label, on, change, title) => h("button", { "aria-pressed": String(!!on), title, onclick: () => go(change) }, label);
  map.bar.replaceChildren(...Object.entries(FORMS).map(([k, n]) => btn(n, form === k, { form: k })), h("span", { class: "gap" }),
    ...(form === "graph" ? [h("label", {}, "Arrows ", h("select", { onchange: e => go({ arrows: e.target.value }) }, ...[["focus", "follow the zoom"], ["all", "all"], ["two", "two-way only"]].map(([v, t]) => h("option", { value: v, selected: S.arrows === v }, t)))),
      !F.some(f => f.layer) ? null : btn("Layers", S.layers, { layers: S.layers ? "" : "1" }), btn("Signals", S.signals, { signals: S.signals ? "" : "1" }), S.alone ? btn("← All folders", false, { alone: "" }) : null, ...[["−", 1 / 1.3], ["+", 1.3]].map(([t, z]) => h("button", { "aria-label": z > 1 ? "Zoom in" : "Zoom out", onclick: () => map.cy.zoom({ level: map.cy.zoom() * z, renderedPosition: { x: map.cy.width() / 2, y: map.cy.height() / 2 } }) }, t)), h("button", { onclick: () => map.cy.fit(undefined, 14) }, "Fit")] : []).filter(Boolean),
    S.focus ? h("button", { onclick: () => go({ focus: "" }) }, "Clear (Esc)") : "");
  map.bar.append(h("div", { class: "use" }, USE[form]));
  const key = [form, form === "graph" && S.alone, ...(form === "graph" ? [...S.open].sort() : []), form === "graph" && S.signals].join("|");
  if (map.key !== key) { map.cy?.destroy(); map.cy = null; map.key = key; map.stage.replaceChildren(); map.legend.replaceChildren(); ({ graph: drawGraph, matrix: drawMatrix, squares: drawSquares, ring: drawRing })[form](); }
  map.light(selection());
  if (map.fresh) { map.fresh = false; const m = map; requestAnimationFrame(() => { m.cy?.resize(); m.cy?.fit(undefined, 14); }); }
}
const lineKey = (c, t, dash) => h("span", {}, h("i", { style: `color:${c};border-top-style:${dash || "solid"}` }), t);
const boxKey = (c, t) => h("span", {}, h("i", { class: "sq", style: `background:${c}` }), t);

function drawGraph() {
  const nodes = [], visible = new Map();
  const css = n => getComputedStyle(document.documentElement).getPropertyValue(n).trim();
  const boxFor = (id, files, parent, isFile) => {
    const vs = files.flatMap(f => f.v), n = vs.filter(v => !v.baselined).length, b = vs.length - n;
    const label = (isEntry.has(id) || !isFile && files.some(f => isEntry.has(f.path)) ? "▶ " : "") + (isFile ? base(id) : base(id) + "/");
    const sub = [isFile ? null : plural(files.length, "file"), n ? "▲" + n : null, b ? "◇" + b : null].filter(Boolean).join("  ");
    nodes.push({ data: { id, parent, name: label, files: files.length, label: sub ? label + "\n" + sub : label, w: Math.max(label.length, sub.length) * 9.6 + 18, h: sub ? 48 : 30, kind: isFile ? "file" : "folder", layer: new Set(files.map(f => f.layer)).size === 1 ? files[0].layer : null, mark: n ? "new" : b ? "base" : "" } });
    files.forEach(f => visible.set(f.i, id));
  };
  const place = (d, parent) => {
    if (!S.open.has(d)) return boxFor(d, filesIn(d), parent, false);
    nodes.push({ data: { id: d, parent, label: short(d) + "/", kind: "frame" } });
    childFolders(d).forEach(c => place(c, d)); F.filter(f => dir(f.path) === d).forEach(f => boxFor(f.path, [f], d, true));
  };
  if (S.alone) { childFolders(S.alone).forEach(c => place(c)); F.filter(f => dir(f.path) === S.alone).forEach(f => boxFor(f.path, [f], undefined, true)); } else G.forEach(g => g.own ? g.files.forEach(f => boxFor(f.path, [f], undefined, true)) : place(g.id));
  const edges = new Map();
  P.forEach(p => { const a = visible.get(p.a), b = visible.get(p.b); if (!a || !b || a === b) return; const k = a + ">" + b; (edges.get(k) || edges.set(k, []).get(k)).push(p); });
  const signals = new Map();
  if (S.signals) D.flows.forEach(f => { const a = visible.get(byPath.get(f.from).i), b = visible.get(byPath.get(f.to).i); if (a && b && a !== b) { const k = a + ">" + b; signals.set(k, (signals.get(k) || 0) + 1); } });
  const els = [...nodes, ...[...edges].map(([k, ps]) => { const [source, target] = k.split(">"); return { data: { id: k, source, target, n: ps.length, width: 1 + Math.log2(ps.length) * .7, two: edges.has(target + ">" + source) ? 1 : 0, inferred: ps.every(p => p.inferred) ? 1 : 0, kind: "dep" } }; }),
    ...[...signals].map(([k, n]) => { const [source, target] = k.split(">"); return { data: { id: "s" + k, source, target, n, width: 2, kind: "signal" } }; })];
  const box = h("div", { class: "cy", role: "img", "aria-label": "Folder map. The matrix shows the same dependencies as a table." }); if (S.alone) map.stage.append(h("div", { class: "crumb" }, `Inside ${S.alone}/ only. Its links to other folders are in the card.`)); map.stage.append(box);
  const style = () => [
    { selector: "node", style: { shape: "round-rectangle", label: "data(label)", "text-wrap": "wrap", "text-valign": "center", "font-size": 17, "font-family": "system-ui, sans-serif", color: css("--ink"), "background-color": css("--node"), "border-width": 1.5, "border-color": css("--edge") } },
    { selector: "node[w]", style: { width: "data(w)", height: "data(h)" } },
    { selector: "node[kind='file']", style: { "border-width": 1, "background-color": css("--soft") } },
    { selector: "node[mark='base']", style: { "border-color": css("--base"), "border-style": "dashed" } }, { selector: "node[mark='new']", style: { "border-color": css("--new"), "border-width": 3 } },
    { selector: "node[kind='frame']", style: { "text-valign": "top", "background-color": css("--frame"), "border-color": css("--line"), padding: 12, "font-weight": "bold" } },
    { selector: "edge", style: { width: "data(width)", "line-color": css("--edge"), "target-arrow-color": css("--edge"), "target-arrow-shape": "triangle", "arrow-scale": .9, "curve-style": "bezier", opacity: .55 } },
    { selector: "edge[two=1]", style: { "line-color": css("--two"), "target-arrow-color": css("--two") } },
    { selector: "edge[inferred=1]", style: { "line-style": "dashed" } }, { selector: "edge[kind='signal']", style: { "line-color": css("--l2"), "target-arrow-color": css("--l2"), "line-style": "dotted", "curve-style": "bezier", opacity: .9 } },
    { selector: ".l-0", style: { "background-color": css("--l1"), "background-opacity": .3 } }, { selector: ".l-1", style: { "background-color": css("--l2"), "background-opacity": .3 } },
    { selector: "node.noname", style: { label: "" } }, { selector: "node.far", style: { "text-background-color": css("--panel"), "text-background-opacity": .85, "text-background-padding": 2, "text-background-shape": "roundrectangle", label: "data(name)", "z-index": 9 } }, { selector: "edge.counted", style: { label: "data(n)", "font-size": 13, color: css("--ink2"), "text-background-color": css("--panel"), "text-background-opacity": .9 } },
    { selector: ".faint", style: { opacity: .13 } }, { selector: ".hide", style: { display: "none" } }, { selector: "node.dim", style: { opacity: .25 } }, { selector: "edge.dim", style: { opacity: .04 } },
    { selector: "edge.lit", style: { opacity: 1, display: "element", label: "data(n)", "font-size": 14, color: css("--ink"), "text-background-color": css("--panel"), "text-background-opacity": .9, "text-background-padding": 2 } }, { selector: "edge.lit[two=0][kind='dep']", style: { "line-color": css("--accent"), "target-arrow-color": css("--accent") } },
    { selector: "edge.core", style: { "line-color": css("--two"), "target-arrow-color": css("--two"), width: 4, opacity: 1, display: "element" } },
    { selector: "node.core", style: { "border-color": css("--accent"), "border-width": 4, "border-style": "solid" } } ];
  const t0 = performance.now();
  const cy = map.cy = cytoscape({ container: box, elements: els, style: style(), minZoom: .05, maxZoom: 2.5, layout: { name: "preset" } });
  // Only arrows of 3 file pairs or more place the boxes, plus the strongest arrow of any other box.
  const strong = cy.edges("[kind='dep'][n>=3]"); let used = cy.nodes().union(strong);
  cy.nodes("[w]").forEach(n => { const es = n.connectedEdges("[kind='dep']"); if (es.length && !es.some(e => e.data("n") >= 3)) used = used.union(es.max(e => e.data("n")).ele); });
  if (S.alone) used = cy.elements();
  used.layout({ name: "dagre", rankDir: S.alone ? "LR" : "TB", nodeSep: 14, rankSep: 44, edgeSep: 0, ranker: "network-simplex", fit: false }).run(); map.fresh = true; if (S.variant === "A") cy.userZoomingEnabled(false);
  console.log(`layout: ${nodes.length} boxes, ${edges.size} arrows, ${Math.round(performance.now() - t0)} ms`);
  window.cy = cy;
  const layerNames = [...new Set(F.map(f => f.layer).filter(Boolean))];
  map.restyle = () => cy.style(style());
  cy.on("tap", "node", e => { const d = e.target.data(); go({ focus: (d.kind === "file" ? "file:" : "folder:") + d.id }); });
  cy.on("dbltap", "node", e => { const d = e.target.data(); if (d.kind === "folder") go({ alone: d.id }); });
  cy.on("tap", "edge", e => { const a = e.target.source().id(), b = e.target.target().id(); go({ focus: `link:${a}>${b}` }); });
  cy.on("tap", e => { if (e.target === cy && S.focus) go({ focus: "" }); });
  cy.on("mouseover", "node", e => { if (e.target.data("kind") === "frame") return; if (!S.focus) { cy.elements().addClass("dim"); e.target.closedNeighborhood().removeClass("dim hide faint").addClass("lit"); e.target.ancestors().removeClass("dim"); } });
  cy.on("mouseout", "node", () => { showTip(null, ""); if (!S.focus) map.light(null); });
  cy.on("mousemove", "node", e => { const d = e.target.data(); showTip(e.originalEvent, d.kind === "frame" ? d.id + "/\nDouble-click to close" : `${d.id}\nUsed by ${plural(e.target.incomers("node").length, "box").replace("boxs", "boxes")}, uses ${e.target.outgoers("node").length}` + (d.kind === "folder" ? "\nDouble-click to open" : "")); });
  cy.on("mousemove", "edge", e => { const d = e.target.data(); showTip(e.originalEvent, `${d.source} → ${d.target}\n${plural(d.n, d.kind === "signal" ? "signal" : "file pair")}${d.two ? "\nTwo-way link" : ""}`); }); cy.on("mouseout", "edge", () => showTip(null, ""));
  map.legend.append(lineKey("var(--edge)", "depends on"), lineKey("var(--two)", "two-way link"), lineKey("var(--edge)", "inferred only", "dashed"), lineKey("var(--l2)", "signal (when on)", "dotted"), ...["▶ holds an entry point", "◇ in the baseline", "▲ new violation"].map(t => h("span", {}, t)), ...(S.layers ? layerNames.map((n, i) => boxKey(`var(--l${i + 1})`, `layer ${n}`)) : []));
  // Three levels, like a road map. Far: the strongest arrows, and the names that fit, biggest folders first.
  // Middle: arrows of 3 file pairs or more, and the two-way ones. Near: every arrow, with its count.
  const BUDGET = 60, level = h("b", {}); map.legend.prepend(level);
  const px = () => cy.zoom() * 17, levelNow = () => px() < 9 ? "far" : px() < 16 ? "middle" : "near";
  const ranked = cy.edges("[kind='dep']").sort((a, b) => b.data("n") - a.data("n") || (a.id() < b.id() ? -1 : 1));
  const byZoom = deps => {
    const l = levelNow(), shown = l === "far" ? ranked.slice(0, BUDGET) : l === "middle" ? deps.filter("[n>=3],[two=1]") : deps;
    deps.difference(shown).addClass("hide"); if (l === "middle") shown.filter("[two=0]").addClass("faint"); if (l === "near") shown.addClass("counted");
    level.textContent = shown.length < deps.length ? `${shown.length} of ${deps.length} arrows shown. Zoom in for more.` : `All ${deps.length} arrows shown.`;
  };
  const names = () => {
    const boxes = cy.nodes("[w]"); if (px() >= 9) { boxes.removeClass("far noname").removeStyle("font-size"); return; }
    const z = cy.zoom(), taken = [];
    boxes.sort((a, b) => b.hasClass("core") - a.hasClass("core") || b.data("files") - a.data("files") || (a.id() < b.id() ? -1 : 1)).forEach(n => {
      const c = n.renderedPosition(), w = n.data("name").length * 6.6 + 6, rect = [c.x - w / 2, c.y - 9, c.x + w / 2, c.y + 9]; const free = !taken.some(t => rect[0] < t[2] && rect[2] > t[0] && rect[1] < t[3] && rect[3] > t[1]);
      n.toggleClass("noname", !free).toggleClass("far", free); if (free) { taken.push(rect); n.style("font-size", 12 / z); } });
  };
  let last = "", due = 0; cy.on("zoom", () => { if (due) return; due = requestAnimationFrame(() => { due = 0; if (map?.cy !== cy) return; cy.batch(names); if (levelNow() !== last) { last = levelNow(); map.light(selection()); } }); });
  map.light = s => {
    cy.batch(() => {
      cy.elements().removeClass("dim lit core faint hide counted l-0 l-1");
      if (S.layers) cy.nodes().forEach(n => { const i = layerNames.indexOf(n.data("layer")); if (i >= 0) n.addClass("l-" + i); });
      const deps = cy.edges("[kind='dep']");
      if (S.arrows === "focus") byZoom(deps); else level.textContent = ""; if (S.arrows === "two") deps.filter("[two=0]").addClass("hide");
      if (!s) return;
      cy.elements().addClass("dim"); const show = n => { n.removeClass("dim"); n.ancestors().removeClass("dim"); };
      s.files.forEach(i => visible.has(i) && show(cy.getElementById(visible.get(i))));
      s.core.forEach(i => { if (!visible.has(i)) return; const n = cy.getElementById(visible.get(i)); show(n); if (s.kind !== "tangle") n.addClass("core"); });
      const lit = (set, cls) => set.forEach(k => { const [a, b] = k.split(">"); const e = cy.getElementById(visible.get(+a) + ">" + visible.get(+b)); e.removeClass("dim faint hide counted").addClass(cls); });
      lit(s.keys, "lit"); lit(s.coreKeys, "core"); if (s.kind === "signal") { const e = cy.getElementById("s" + [...s.keys].map(k => k.split(">").map(i => visible.get(+i)).join(">"))[0]); e.removeClass("dim").addClass("lit"); }
    });
  };
}

function drawMatrix() {
  // Users first, so a cell below the diagonal goes against the main direction.
  const order = G.map((g, i) => i).sort((a, b) => (G[b].inst ?? -1) - (G[a].inst ?? -1) || G[a].id.localeCompare(G[b].id));
  const t = h("table", { class: "matrix" }, h("thead", {}, h("tr", {}, h("th", {}), order.map(i => h("th", { class: "col", scope: "col" }, h("span", {}, short(G[i].id)))))),
    h("tbody", {}, order.map((r, y) => h("tr", {}, h("th", { class: "row", scope: "row" }, folderLink(G[r].id)), order.map((c, x) => { if (r === c) return h("td", { class: "self" }); const ps = between.get(r + ">" + c); if (!ps) return h("td", {}); const n = ps.length;
      return h("td", { class: `d${n > 9 ? 3 : n > 2 ? 2 : 1}` + (x < y ? " against" : ""), "data-key": r + ">" + c }, h("button", { focus: `link:${G[r].id}>${G[c].id}`, "data-tip": `${G[r].id} → ${G[c].id}\n${plural(n, "file pair")}` }, String(n))); })))));
  map.stage.append(t);
  map.legend.append("A row depends on a column. The number counts file pairs.", h("span", {}, h("i", { class: "sq", style: "box-shadow:inset 0 0 0 2px var(--two)" }), "below the diagonal: against the main direction"));
  map.light = s => t.querySelectorAll("td[data-key]").forEach(td => td.classList.toggle("dim", !!s && !between.get(td.dataset.key).some(p => s.keys.has(p.key))));
}

function drawSquares() {
  const step = n => n === 0 ? 0 : n < 3 ? 1 : n < 8 ? 2 : n < 20 ? 3 : 4; const cells = [];
  const wrap = h("div", { class: "squares" }, [...G].sort((a, b) => b.files.length - a.files.length).map(g => h("section", { style: `width:${Math.ceil(Math.sqrt(g.files.length * 1.6)) * 21 + 18}px;min-width:${short(g.id).length * 8 + 24}px` }, h("h4", {}, folderLink(g.id)), h("div", { class: "cells" }, g.files.map(f => { const n = f.v.filter(v => !v.baselined).length; return cells[f.i] = h("button", { class: `cell u${step(f.in.length)}${n ? " vn" : f.v.length ? " v" : ""}`, focus: "file:" + f.path, "aria-label": f.path, "data-tip": `${f.path}\n${plural(f.in.length, "user")}, ${f.out.length} dependencies${f.v.length ? "\n" + plural(f.v.length, "violation") : ""}` }); })))));
  map.stage.append(wrap); map.legend.append("One square per file. Users:", ...["0", "1-2", "3-7", "8-19", "20+"].map((t, i) => boxKey(`var(--ramp${i})`, t)), h("span", {}, h("i", { class: "sq", style: "box-shadow:0 0 0 2px var(--base)" }), "violation in the baseline"));
  map.light = s => cells.forEach((c, i) => { c.classList.toggle("dim", !!s && !s.files.has(i) && !s.core.has(i)); c.classList.toggle("core", !!s && s.core.has(i) && s.kind !== "folder"); });
}

function drawRing() {
  const R = 300, gapA = .018, total = Math.PI * 2 - gapA * G.length; let a = -Math.PI / 2; const at = [], mid = []; const pt = (r, t) => [r * Math.cos(t), r * Math.sin(t)].map(n => n.toFixed(1)); const arcs = [];
  G.forEach((g, i) => { const w = total * g.files.length / F.length; g.files.forEach((f, j) => at[f.i] = a + w * (j + .5) / g.files.length); mid[i] = a + w / 2; const [x, y] = pt(R + 8, a), [x2, y2] = pt(R + 8, a + w); arcs.push(h("path", { class: "g", d: `M${x} ${y}A${R + 8} ${R + 8} 0 ${w > Math.PI ? 1 : 0} 1 ${x2} ${y2}`, focus: "folder:" + g.id, "data-tip": `${g.id}/\n${plural(g.files.length, "file")}` })); if (g.files.length > 1) { const flip = Math.cos(mid[i]) < 0, d = mid[i] * 180 / Math.PI; arcs.push(h("text", { transform: `rotate(${d}) translate(${R + 18}) ${flip ? "rotate(180)" : ""}`, "text-anchor": flip ? "end" : "start", "dominant-baseline": "middle" }, short(g.id))); } a += w + gapA; });
  const paths = P.map(p => { const g = groupOf[p.a], k = groupOf[p.b], r = g === k ? R * .86 : R * .38; const [x, y] = pt(R, at[p.a]), [u, v] = pt(R, at[p.b]), [c, d] = pt(r, g === k ? at[p.a] : mid[g]), [e, f] = pt(r, g === k ? at[p.b] : mid[k]); return h("path", { class: "e", d: `M${x} ${y}C${c} ${d} ${e} ${f} ${u} ${v}` }); });
  const dots = F.map(f => { const [cx, cy] = pt(R, at[f.i]); return h("circle", { cx, cy, r: 2.6, focus: "file:" + f.path, "data-tip": f.path }); });
  const flow = h("path", { class: "e core", d: "" });
  const svg = h("svg", { class: "ring", viewBox: "-440 -420 880 840", role: "img", "aria-label": "Every file on a circle, with its dependencies as curves" }, paths, flow, dots, arcs); map.stage.append(svg);
  map.legend.append("Every file is on the circle. Curves are dependencies, bundled by folder.", lineKey("var(--accent)", "selected"), lineKey("var(--two)", "core of the selection"));
  map.light = s => { svg.classList.toggle("sel", !!s); if (s?.flow) { const a = byPath.get(s.flow.from).i, b = byPath.get(s.flow.to).i, [x, y] = pt(R, at[a]), [u, v] = pt(R, at[b]), [c, d] = pt(R * .38, mid[groupOf[a]]), [e, f] = pt(R * .38, mid[groupOf[b]]); flow.setAttribute("d", `M${x} ${y}C${c} ${d} ${e} ${f} ${u} ${v}`); } else flow.setAttribute("d", ""); paths.forEach((e, i) => { e.classList.toggle("lit", !!s && s.keys.has(P[i].key)); e.classList.toggle("core", !!s && s.coreKeys.has(P[i].key)); }); dots.forEach((c, i) => { c.classList.toggle("lit", !!s && s.files.has(i)); c.classList.toggle("core", !!s && s.core.has(i)); }); };
}

// --- Lists ----------------------------------------------------------------
function table(cols, rows, focusOf, sortCol) {
  let sort = sortCol ?? null, up = false; const body = h("tbody");
  const fill = () => { const list = sort == null ? rows : [...rows].sort((a, b) => { const x = cols[sort].v(a), y = cols[sort].v(b); return (x == null ? 1 : y == null ? -1 : typeof x === "string" ? x.localeCompare(y) : y - x) * (up ? -1 : 1); }); body.replaceChildren(...list.map(r => h("tr", { focus: focusOf?.(r), tabindex: focusOf ? 0 : null }, cols.map(c => h("td", { class: c.n ? "n" : null }, c.show ? c.show(r) : String(c.v(r) ?? "–")))))); lightLists(); };
  const t = h("table", {}, h("thead", {}, h("tr", {}, cols.map((c, i) => h("th", { class: c.n ? "n" : null, title: c.title }, c.v ? h("button", { onclick: () => { up = sort === i ? !up : false; sort = i; fill(); } }, c.name) : c.name)))), body); t.fill = q => { rows = q; fill(); }; fill(); return t;
}
const list = {
  violations() { const rules = [...new Set(D.violations.map(v => v.rule))]; const make = r => D.violations.filter(v => !r || v.rule === r);
    const t = table([{ name: "", show: v => mark(v) }, { name: "Violation", show: v => [h("div", {}, h("b", {}, v.rule), " ", h("span", { class: "tag" }, v.error ? "error" : "warning"), v.test ? h("span", { class: "tag" }, "test file") : null), h("div", { class: "path" }, short(v.path) + (v.line ? ":" + v.line : "")), h("div", { class: "small muted" }, v.message)] }], make(), v => "violation:" + v.i);
    return h("div", {}, h("p", {}, h("label", {}, "Rule ", h("select", { onchange: e => t.fill(make(e.target.value)) }, h("option", { value: "" }, `all (${D.violations.length})`), rules.map(r => h("option", { value: r }, `${r} (${make(r).length})`))))), t); },
  tangles() { return h("div", {}, h("h3", {}, `Tangles of files that remain without class-ref: ${D.tanglesNoClassRef.length}`), D.tanglesNoClassRef.length ? null : h("p", { class: "muted small" }, "None. No preload, scene or extends cycle ties two files together."),
    h("h3", {}, `Tangles of files only through class-ref: ${T.length}`), table([{ name: "Files", n: 1, v: t => t.files.length }, { name: "One shortest cycle", show: t => h("span", { class: "path" }, t.cycle.map(i => base(F[i].path)).join(" → ")) }], T, t => "tangle:" + T.indexOf(t)),
    h("h3", {}, `Tangles of folder groups: ${FT.length}`), table([{ name: "Groups", n: 1, v: t => t.members.length }, { name: "One shortest cycle", show: t => [h("div", { class: "path" }, t.cycle.map(x => short(x) || x).join(" → ")), h("div", { class: "small muted" }, `in ${t.at || "the root"}, ${plural(t.pairs.length, "file pair")}`)] }], FT, t => "folders:" + FT.indexOf(t))); },
  links() { return h("div", {}, h("p", { class: "muted small" }, "Two folder groups that depend on each other. The thinnest side comes first: it is the cheapest to cut."), table([{ name: "Small side", show: l => h("span", { class: "path" }, `${short(l.a) || l.a} → ${short(l.b) || l.b}`) }, { name: "Pairs", n: 1, v: l => l.small.length }, { name: "Way back", n: 1, v: l => l.big.length }], TW, l => `link:${l.a}>${l.b}`)); },
  files() { const all = F; const input = h("input", { type: "search", placeholder: "Filter by path", "aria-label": "Filter files by path", oninput: e => t.fill(all.filter(f => f.path.toLowerCase().includes(e.target.value.toLowerCase()))) });
    const t = table([{ name: "File", v: f => f.path, show: f => h("span", { class: "path" }, short(f.path)) }, { name: "Users", n: 1, v: f => f.in.length }, { name: "Uses", n: 1, v: f => f.out.length }, { name: "Lines", n: 1, v: f => f.loc }, { name: "Viol.", n: 1, v: f => f.v.length, show: f => f.v.length ? marks(f.v) : "" }], all, f => "file:" + f.path, 1); return h("div", {}, h("p", {}, input), t); },
  signals() { return h("div", {}, h("p", { class: "muted small" }, `${D.flows.length} connections. Event buses: ${Object.keys(D.buses).length || "none"}.`), table([{ name: "Signal", v: f => f.signal, show: f => [h("b", {}, f.signal), f.relay ? h("div", { class: "small muted" }, "re-emitted as " + f.relay) : null] }, { name: "From", v: f => f.from, show: f => h("span", { class: "path" }, short(f.from)) }, { name: "To", v: f => f.to, show: f => h("span", { class: "path" }, short(f.to)) }], D.flows, f => "signal:" + D.flows.indexOf(f))); },
  stability() { return h("div", {}, h("p", { class: "muted small" }, "Instability is Ce / (Ca + Ce), from Robert C. Martin. Near 0, many files outside depend on the folder, so a change there costs more."), table([{ name: "Folder", v: g => g.id, show: g => h("span", { class: "path" }, short(g.id) + "/") }, { name: "Files", n: 1, v: g => g.files.length }, { name: "Ca", n: 1, title: "Files outside that depend on it", v: g => g.ca }, { name: "Ce", n: 1, title: "Its files that depend on files outside", v: g => g.ce }, { name: "Instab.", n: 1, v: g => g.inst, show: g => g.inst == null ? "–" : g.inst.toFixed(2) }], G, g => "folder:" + g.id, 2)); },
  entries() { return h("div", {}, entries.map(e => { const auto = e.auto ? P.filter(p => p.kinds.some(k => k[0] === "autoload")) : []; const f = byPath.get(e.path); return h("div", {}, h("h3", {}, "▶ ", e.name), fileLink(e.path), f ? h("p", { class: "small muted" }, `Reaches ${reach(f.i, "down").files.size - 1} of ${F.length} files.`) : null, auto.length ? h("details", {}, h("summary", {}, plural(new Set(auto.map(p => p.a)).size, "user")), h("ul", {}, [...new Set(auto.map(p => p.a))].map(i => h("li", {}, fileLink(F[i].path))))) : null); }), h("p", { class: "small muted" }, `${F.length - parentOf.size} files are reached from no entry point.`)); },
  unresolved() { return h("div", {}, h("p", { class: "muted small" }, `gdarch couldn't follow these references, so the maps may miss dependencies. ${D.unresolvedInTests} more are in test files.`), table([{ name: "Where", v: u => u[0], show: u => h("span", { class: "path" }, `${short(u[0])}:${u[1]}`) }, { name: "Kind", v: u => u[2] }, { name: "Written as", v: u => u[3] || "", show: u => h("code", {}, u[3] || "not a literal") }], D.unresolved, u => "file:" + u[0])); },
};
const TITLES = { entries: "Entry points", files: "Files", stability: "Stability", signals: "Signals", links: "Two-way links", tangles: "Tangles", violations: "Violations", unresolved: "Unresolved" };
function lightLists() { const s = S.focus; document.querySelectorAll("tr[data-focus]").forEach(r => r.classList.toggle("on", r.dataset.focus === s)); }
const news = D.violations.filter(v => !v.baselined).length;
const NUMBERS = [[D.tanglesNoClassRef.length, "tangles without class-ref", "tangles"], [T.length, "tangles through class-ref", "tangles"], [TW.length, "two-way links", "links"], [news, "new violations", "violations"], [D.violations.length - news, "violations in the baseline", "violations"]];
const kinds = e => F.filter(f => f.path.endsWith(e)).length;
const identity = () => h("div", {}, h("h1", {}, D.name), h("div", { class: "muted small" }, `Godot ${D.godot} · ${kinds(".gd")} scripts, ${kinds(".tscn")} scenes, ${kinds(".tres")} resources · ${P.length} file pairs · ${D.tests} test files left out`));
const numbers = act => h("div", { class: "numbers" }, NUMBERS.map(([n, t, k]) => h("button", { class: "number", onclick: () => act(k) }, h("b", {}, String(n)), h("span", {}, t))));

// --- The card --------------------------------------------------------------
function ego(f) {
  const cap = 6, W = 340, L = f.in.slice(0, cap), Rr = f.out.slice(0, cap), rows = Math.max(L.length, Rr.length, 1), H = rows * 28 + 34, my = rows * 14 + 6; const cut = s => s.length > 15 ? s.slice(0, 14) + "…" : s;
  const box = (i, x, y, w, me) => h("g", { class: me ? "me" : "", focus: me ? null : "file:" + F[i].path, tabindex: me ? null : 0, "data-tip": F[i].path }, h("rect", { x, y, width: w, height: 22, rx: 4 }), h("text", { x: x + 5, y: y + 15 }, cut(base(F[i].path))));
  const side = (ps, get, x, left) => ps.map((p, j) => { const y = 6 + j * 28; return [h("path", { d: left ? `M108 ${y + 11}C120 ${y + 11} 108 ${my + 11} 116 ${my + 11}` : `M224 ${my + 11}C232 ${my + 11} 220 ${y + 11} 232 ${y + 11}`, "stroke-dasharray": p.inferred ? "3 3" : null }), box(get(p), x, y, 108)]; });
  const more = (n, x) => n > cap ? h("text", { x, y: H - 8 }, `+${n - cap} more`) : null;
  return h("svg", { class: "ego", viewBox: `0 0 ${W} ${H}`, role: "img", "aria-label": `${f.in.length} users on the left, ${f.out.length} dependencies on the right` }, side(L, p => p.a, 0, true), side(Rr, p => p.b, 232, false), box(f.i, 116, my, 108, true), more(f.in.length, 4), more(f.out.length, 236));
}
const pairList = (ps, get) => h("ul", {}, ps.map(p => h("li", {}, fileLink(F[get(p)].path), " ", h("span", { class: "small muted" }, p.kinds.map(k => k[0] + (k[3] ? " (inferred)" : "")).join(", ")))));
const vList = vs => h("ul", {}, vs.map(v => h("li", {}, mark(v), " ", focusOn("violation:" + v.i, v.rule), h("div", { class: "small muted" }, (v.line ? `line ${v.line}: ` : "") + v.message))));
const more = (t, n, body, open) => n ? h("details", { open }, h("summary", {}, `${t} (${n})`), body) : null;
const openIn = path => { if ((S.form || map?.defaultForm) !== "graph") return null; const d = dir(path); if (S.alone && !within(path, S.alone)) return h("button", { onclick: () => go({ alone: "" }) }, "Not in this folder. Show all folders"); return d && d !== S.alone && d !== START ? h("button", { onclick: () => go({ alone: d }) }, "Open its folder") : null; };
function card(s) {
  if (!s) return []; const head = (t, sub) => [h("header", {}, h("h2", {}, t), h("button", { onclick: () => go({ focus: "" }), "aria-label": "Close" }, "✕")), sub ? h("div", { class: "muted small" }, sub) : null];
  if (s.file) { const f = s.file, path = entryPath(f.i); const d = reach(f.i, "down", S.via), u = reach(f.i, "up", S.via); const on = w => S.reach === w; const decl = [...new Set(D.flows.filter(x => x.from === f.path).map(x => x.signal))], hand = D.flows.filter(x => x.to === f.path);
    return [...head(base(f.path), null), h("code", {}, f.path), h("div", { class: "reach" }, f.loc != null ? h("span", { class: "tag" }, `${f.loc} lines`) : null, f.layer ? h("span", { class: "tag" }, "layer " + f.layer) : null, D.ports.includes(f.path) ? h("span", { class: "tag" }, "port") : null, isEntry.has(f.path) ? h("span", { class: "tag" }, "▶ entry point") : null, marks(f.v)),
      f.in.length === 1 ? h("p", {}, "Used only by ", fileLink(F[f.in[0].a].path, base(F[f.in[0].a].path)), ".") : null, ego(f),
      h("div", { class: "reach" }, h("button", { "aria-pressed": String(on("up")), onclick: () => go({ focus: S.focus, reach: on("up") ? "" : "up" }) }, `Reached by ${u.files.size - 1}`), h("button", { "aria-pressed": String(on("down")), onclick: () => go({ focus: S.focus, reach: on("down") ? "" : "down" }) }, `Reaches ${d.files.size - 1}`), h("select", { "aria-label": "Follow", onchange: e => go({ focus: S.focus, reach: S.reach, via: e.target.value }) }, h("option", { value: "deps", selected: S.via === "deps" }, "by dependencies"), h("option", { value: "signals", selected: S.via === "signals" }, "by signals"))), openIn(f.path),
      h("h3", {}, "From an entry point"), path ? h("div", { class: "chain" }, path.flatMap((i, n) => [n ? "→" : null, i === f.i ? h("b", { class: "path" }, base(F[i].path)) : fileLink(F[i].path, base(F[i].path))])) : h("p", { class: "muted small" }, "No entry point reaches it."),
      more("Violations", f.v.length, vList(f.v), true), more("Users", f.in.length, pairList(f.in, p => p.a), f.in.length < 9), more("Dependencies", f.out.length, pairList(f.out, p => p.b), f.out.length < 9), more("Signals it declares, connected", decl.length, h("ul", {}, decl.map(n => h("li", {}, n)))), more("Signals it handles", hand.length, h("ul", {}, hand.map(x => h("li", {}, x.signal, " from ", fileLink(x.from, base(x.from))))))]; }
  if (s.folder) { const g = G.find(g => g.id === s.id), l = s.folder.list, vs = l.flatMap(f => f.v); const count = way => { const m = new Map(); s.keys.forEach(k => { const [a, b] = k.split(">").map(Number); const out = s.folder.set.has(a); if (out === (way === "out")) { const o = G[groupOf[out ? b : a]].id; m.set(o, (m.get(o) || 0) + 1); } }); return [...m].sort((a, b) => b[1] - a[1]); }; const ul = m => h("ul", {}, m.map(([o, n]) => h("li", {}, folderLink(o), " ", h("span", { class: "small muted" }, plural(n, "file pair")))));
    const o = count("out"), i = count("in");
    return [...head((short(s.id) || s.id) + "/", plural(l.length, "file") + (g?.inst != null ? `, instability ${g.inst.toFixed(2)} (Ca ${g.ca}, Ce ${g.ce})` : "")), h("div", { class: "reach" }, (S.form || map?.defaultForm) === "graph" && s.id !== "." && S.alone !== s.id ? h("button", { onclick: () => go({ focus: S.focus, alone: s.id }) }, "Open") : null, marks(vs)), more("Used by folders", i.length, ul(i), true), more("Uses folders", o.length, ul(o), true), more("Violations", vs.length, vList(vs)), more("Files", l.length, h("ul", {}, l.map(f => h("li", {}, fileLink(f.path)))))]; }
  if (s.v) { const v = s.v; return [...head(v.rule), h("div", { class: "reach" }, mark(v), h("span", { class: "tag" }, v.error ? "error" : "warning")), v.members.length ? null : h("p", {}, fileLink(v.path), v.line ? `:${v.line}` : ""), h("p", {}, v.message), h("p", {}, h("a", { href: `https://tekrop.github.io/gdarch/rules/${v.rule}`, target: "_blank", rel: "noreferrer" }, "What this rule checks")), v.members.length ? null : openIn(v.path), more("Members", v.members.length, h("ul", {}, v.members.map(m => h("li", {}, byPath.has(m) ? fileLink(m) : folderLink(m)))), true)]; }
  if (s.t) return [...head(`Tangle of ${s.t.files.length} files`, `${s.t.pairs.length} file pairs, only through class-ref`), h("h3", {}, "One shortest cycle"), h("div", { class: "chain" }, s.t.cycle.flatMap((i, n) => [n ? "→" : null, fileLink(F[i].path, base(F[i].path))])), openIn(F[s.t.files[0]].path), more("Files", s.t.files.length, h("ul", {}, s.t.files.map(i => h("li", {}, fileLink(F[i].path)))), true)];
  if (s.ft) return [...head(`Tangle of ${s.ft.members.length} folder groups`, `In ${s.ft.at || "the root"}, ${plural(s.ft.pairs.length, "file pair")}`), more("Groups", s.ft.members.length, h("ul", {}, s.ft.members.map(m => h("li", {}, folderLink(m)))), true)];
  if (s.link) { const { a, b, ab, ba } = s.link; const pl = ps => h("ul", {}, ps.map(p => h("li", {}, fileLink(F[p.a].path, base(F[p.a].path)), " → ", fileLink(F[p.b].path, base(F[p.b].path)), " ", h("span", { class: "small muted" }, p.kinds.map(k => `${k[0]} l.${k[2]}`).join(", "))))); const n = x => short(x) || x; return [...head(`${n(a)} ${ab.length && ba.length ? "⇄" : "→"} ${n(b)}`, ab.length && ba.length ? "Two-way link" : null), more(`${n(a)} → ${n(b)}`, ab.length, pl(ab), ab.length < 12), more(`${n(b)} → ${n(a)}`, ba.length, pl(ba), ba.length < 12)]; }
  if (s.flow) { const f = s.flow; return [...head(`Signal ${f.signal}`), h("p", {}, "Declared in ", fileLink(f.from)), h("p", {}, "Handled in ", fileLink(f.to)), h("p", {}, "Connected at ", h("code", {}, `${f.place}:${f.line}`))]; }
  return [];
}

// --- The three layouts ----------------------------------------------------
const app = document.getElementById("app"); let built = "", cardBox = null;
const newCard = tag => cardBox = h("aside", { class: "card " + (tag || ""), "aria-label": "Selection" });
const LAYOUTS = {
  // One page to scroll. The map is on the first screen, and the card slides over the right side.
  A() { const sections = ["violations", "tangles", "links", "files", "signals", "stability", "entries", "unresolved"]; const jump = k => document.getElementById(k).scrollIntoView({ behavior: "smooth" });
    return [h("nav", { class: "toc" }, h("button", { class: "link", onclick: () => jump("top") }, "Map"), sections.map(k => h("button", { class: "link", onclick: () => jump(k) }, TITLES[k]))), h("main", { id: "top" }, identity(), h("div", { style: "height:12px" }), numbers(jump), h("div", { style: "height:14px" }), makeMap(), sections.map(k => h("section", { id: k }, h("h2", {}, TITLES[k]), h("div", { class: "panel scroll", style: "padding:0 12px 12px" }, list[k]())))), newCard("panel")]; },
  // One screen, no page scroll. Lists on the left drive the map, the card is on the right.
  B() { const tab = S.tab || (news ? "violations" : "entries"); return [h("header", {}, identity(), numbers(k => go({ tab: k }))), h("div", { class: "panel left" }, h("div", { class: "tabs", role: "tablist" }, Object.entries(TITLES).map(([k, t]) => h("button", { role: "tab", "aria-selected": String(k === tab), onclick: () => go({ tab: k }) }, t))), h("div", { class: "scroll" }, list[tab]())), makeMap(), newCard("panel")]; },
  // The reader picks a question, and each question has its own view.
  C() { const Q = { parts: "What are the parts?", start: "Where does it start?", file: "What uses this file?", signals: "How do signals travel?", next: "What should I refactor next?" }; const tab = Q[S.tab] ? S.tab : "parts"; const pad = (...k) => h("div", { class: "panel pad" }, k), sc = k => h("div", { class: "panel scroll", style: "padding:0 12px 12px" }, k);
    const view = { parts: () => h("div", { class: "cols" }, makeMap("matrix"), h("div", { class: "stack" }, newCard("panel"), h("h2", {}, "Stability"), sc(list.stability()))), start: () => h("div", { class: "cols flip" }, h("div", { class: "stack" }, pad(list.entries()), h("h2", {}, "Pick a file to see its path"), sc(list.files())), h("div", { class: "stack" }, newCard("panel"), makeMap("squares"))), file: () => h("div", { class: "cols flip" }, sc(list.files()), h("div", { class: "stack" }, newCard("panel"), makeMap("ring"))), signals: () => h("div", { class: "cols" }, makeMap("ring"), h("div", { class: "stack" }, newCard("panel"), sc(list.signals()))), next: () => h("div", { class: "cols" }, makeMap("graph"), h("div", { class: "stack" }, newCard("panel"), h("h2", {}, "Two-way links"), sc(list.links()), h("h2", {}, "Tangles"), sc(list.tangles()), h("h2", {}, "Violations"), sc(list.violations()))) }[tab]();
    return [h("header", {}, identity(), h("div", { class: "qs", role: "tablist" }, Object.entries(Q).map(([k, t]) => h("button", { role: "tab", "aria-selected": String(k === tab), onclick: () => go({ tab: k, form: "", focus: "" }) }, t)))), h("main", {}, tab === "parts" || tab === "next" ? numbers(() => go({ tab: "next" })) : null, view)]; },
};
function render() {
  read(); const key = S.variant + (S.variant === "A" ? "" : S.tab);
  if (built !== key) { map?.cy?.destroy(); map = null; built = key; app.className = S.variant; app.replaceChildren(...LAYOUTS[S.variant]()); document.getElementById("switcher").replaceChildren(h("button", { onclick: () => cycle(-1), "aria-label": "Previous variant" }, "←"), `${S.variant} (${VARIANTS[S.variant]})`, h("button", { onclick: () => cycle(1), "aria-label": "Next variant" }, "→")); }
  const s = selection(); cardBox.replaceChildren(...card(s).flat(9).filter(Boolean)); cardBox.hidden = !s; updateMap(); lightLists(); map?.cy?.resize();
}
addEventListener("hashchange", render); matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => map?.restyle?.()); render();
