const data = JSON.parse(document.getElementById('sugomi-data').textContent);
const SVG = 'http://www.w3.org/2000/svg';
const $ = id => document.getElementById(id);
const root = document.documentElement;
root.dataset.theme = matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
$('theme').addEventListener('click', () => {
  root.dataset.theme = root.dataset.theme === 'dark' ? 'light' : 'dark';
  draw();
});

const all = data.nodes.map(n => ({ ...n, path: n.folder ? n.folder + '/' + n.name : n.name }))
  .concat(data.packages.map(p => ({ ...p, folder: '', path: p.name, red: false, package: true })));
const byId = new Map(all.map(n => [n.id, n]));
const files = all.filter(n => !n.package);

// The folders of the files, each with all its parents.
const folders = [...new Set(files.flatMap(n => {
  const parts = n.folder ? n.folder.split('/') : [];
  return parts.map((_, i) => parts.slice(0, i + 1).join('/'));
}))].sort();

// A file's group is its folder one level below the folder all files share: the group gives the
// color. The groups take the colors in their order, and past seven they share a gray.
const split = files.map(n => (n.folder ? n.folder.split('/') : []));
let shared = 0;
while (split.length && split.every(s => s.length > shared && s[shared] === split[0][shared])) shared++;
// A node drawn for a whole folder (with --depth) is its own group; a file at the top shares '.'.
const groupOf = n => {
  if (n.package) return 'packages';
  const parts = n.path.split('/');
  if (parts.length > shared + 1) return parts.slice(0, shared + 1).join('/');
  return n.name.includes('.') ? parts.slice(0, -1).join('/') || '.' : n.path;
};
const groups = [...new Set(files.map(groupOf))].sort();
const colorOf = group => {
  if (group === 'packages') return 'var(--other)';
  const slot = groups.indexOf(group);
  return slot >= 0 && slot < 7 ? `var(--s${slot + 1})` : 'var(--other)';
};

const findingsOf = new Map();
data.findings.forEach(f => findingsOf.set(f.node, (findingsOf.get(f.node) || []).concat(f)));

const folded = new Set();
let selected = null;
let view = { x: 0, y: 0, k: 1 };
let layout = null;

// The node a module is drawn as: itself, or the outermost folded folder that holds it.
function shown(n) {
  const outer = folders.find(f => folded.has(f) && (n.folder === f || n.folder.startsWith(f + '/')));
  return outer === undefined ? n.id : 'folder:' + outer;
}

function visible() {
  const nodes = new Map();
  for (const n of all) {
    const id = shown(n);
    if (!nodes.has(id)) {
      const folder = id.startsWith('folder:');
      const name = folder ? id.slice(7).split('/').pop() + '/' : n.name;
      const sub = folder ? '' : n.package ? 'package' : n.folder || '.';
      nodes.set(id, {
        id, name, sub, path: folder ? id.slice(7) + '/' : n.path, loop: false, files: 0,
        findings: 0, kind: folder ? 'folder' : n.package ? 'package' : 'file', group: groupOf(n),
      });
    }
    const node = nodes.get(id);
    node.loop ||= n.red;
    node.files += n.package ? 0 : 1;
    node.findings += (findingsOf.get(n.id) || []).length;
  }
  nodes.forEach(n => { if (n.kind === 'folder') n.sub = n.files + (n.files === 1 ? ' file' : ' files'); });
  const edges = new Map();
  for (const e of data.edges) {
    const from = shown(byId.get(e.from)), to = shown(byId.get(e.to));
    if (from === to) continue;
    const key = from + ' ' + to;
    const edge = edges.get(key) || { from, to, typeOnly: true, loop: false, rules: [] };
    edge.typeOnly &&= e.typeOnly;
    edge.loop ||= e.red;
    edge.rules = [...new Set(edge.rules.concat(e.rules))];
    edges.set(key, edge);
  }
  return { nodes: [...nodes.values()], edges: [...edges.values()] };
}

// The diagram is Mermaid's: the visible nodes and edges become a flowchart, folders become
// subgraphs, and the drawing is redrawn when a folder folds or the theme changes.
let drawn = 0;
const mermaidOf = new Map();

function source(nodes, edges) {
  const lines = ['flowchart LR'];
  const ids = new Map(nodes.map((n, i) => [n.id, 'n' + i]));
  mermaidOf.clear();
  nodes.forEach(n => mermaidOf.set(ids.get(n.id), n));
  const label = n => {
    const text = (n.loop ? '↻ ' : '') + n.name + (n.findings ? ' ⚠' + n.findings : '');
    return '"' + text.replace(/"/g, '#quot;') + (n.kind === 'folder' ? '<br/><small>' + n.sub + '</small>' : '') + '"';
  };
  const shape = n => (n.kind === 'package' ? `([${label(n)}])` : `(${label(n)})`);
  // Nodes by the folder that holds them, nested as the folders are.
  const holder = n => (n.kind === 'file' ? byId.get(n.id).folder : n.kind === 'folder' ? n.path.slice(0, -1).split('/').slice(0, -1).join('/') : '');
  const tree = new Map();
  nodes.forEach(n => { const f = holder(n); tree.set(f, (tree.get(f) || []).concat(n)); });
  const parentOf = f => {
    const parts = f.split('/');
    for (let i = parts.length - 1; i > 0; i--) {
      const p = parts.slice(0, i).join('/');
      if (tree.has(p)) return p;
    }
    return '';
  };
  let sub = 0;
  const emit = (f, indent) => {
    for (const n of tree.get(f) || []) lines.push(indent + ids.get(n.id) + shape(n));
    for (const o of [...tree.keys()].filter(o => o && parentOf(o) === f).sort()) {
      const name = f ? o.slice(f.length + 1) : o;
      lines.push(`${indent}subgraph s${sub++}["${name.replace(/"/g, '#quot;')}/"]`);
      emit(o, indent + '  ');
      lines.push(indent + 'end');
    }
  };
  emit('', '  ');
  edges.forEach(e => lines.push(`  ${ids.get(e.from)} ${e.typeOnly ? '-.->' : '-->'} ${ids.get(e.to)}`));
  edges.forEach((e, i) => {
    if (e.rules.length) lines.push(`  linkStyle ${i} stroke:${css('--serious')},stroke-width:3px`);
    else if (e.loop) lines.push(`  linkStyle ${i} stroke:${css('--critical')},stroke-width:2px`);
  });
  groups.concat('packages').forEach((g, i) => {
    const color = css(colorOf(g).slice(4, -1));
    lines.push(`  classDef g${i} fill:${css('--node')},stroke:${color},stroke-width:2px,color:${css('--text')}`);
  });
  lines.push(`  classDef loop fill:${css('--node')},stroke:${css('--critical')},stroke-width:3px,color:${css('--text')}`);
  nodes.forEach(n => {
    const i = n.group === 'packages' ? groups.length : groups.indexOf(n.group);
    lines.push(`  class ${ids.get(n.id)} ${n.loop ? 'loop' : 'g' + (i < 0 ? groups.length : i)}`);
  });
  return lines.join('\n');
}

function css(name) {
  return getComputedStyle(root).getPropertyValue(name).trim();
}

async function draw(refit) {
  const { nodes, edges } = visible();
  layout = { nodes, edges };
  const dark = root.dataset.theme === 'dark';
  mermaid.initialize({
    startOnLoad: false, securityLevel: 'strict', theme: 'base', maxEdges: 100000, maxTextSize: 10000000,
    flowchart: { curve: 'basis', nodeSpacing: 24, rankSpacing: 70, padding: 10, htmlLabels: true },
    themeVariables: {
      fontFamily: 'ui-sans-serif, system-ui, sans-serif', fontSize: '13px', darkMode: dark,
      background: css('--bg'), primaryColor: css('--node'), primaryTextColor: css('--text'),
      lineColor: css('--edge'), clusterBkg: dark ? '#1a1a1a' : '#fafafb', clusterBorder: css('--line'),
      titleColor: css('--muted'), edgeLabelBackground: css('--panel'),
    },
  });
  const { svg } = await mermaid.render('sugomi-' + drawn++, source(nodes, edges));
  const holder = $('viewport');
  holder.innerHTML = svg;
  const drawing = holder.querySelector('svg');
  drawing.removeAttribute('style');
  drawing.style.maxWidth = 'none';
  layout.width = drawing.viewBox.baseVal.width;
  layout.height = drawing.viewBox.baseVal.height;
  drawing.setAttribute('width', layout.width);
  drawing.setAttribute('height', layout.height);
  for (const g of drawing.querySelectorAll('g.node')) {
    const id = (g.id.match(/flowchart-(n\d+)-/) || [])[1];
    const n = mermaidOf.get(id);
    if (!n) continue;
    g.dataset.node = n.id;
    g.addEventListener('click', event => {
      event.stopPropagation();
      if (n.kind === 'folder') { folded.delete(n.id.slice(7)); select(null, true); }
      else select(selected === n.id ? null : n.id);
    });
    g.addEventListener('mousemove', event => tip(event, n));
    g.addEventListener('mouseleave', () => { $('tip').style.display = 'none'; });
  }
  for (const path of drawing.querySelectorAll('path.flowchart-link, .edgePaths path')) {
    const m = (path.dataset.id || path.id || '').match(/L_(n\d+)_(n\d+)_/);
    if (!m) continue;
    path.dataset.from = mermaidOf.get(m[1]).id;
    path.dataset.to = mermaidOf.get(m[2]).id;
    const edge = edges.find(e => e.from === path.dataset.from && e.to === path.dataset.to);
    if (edge && edge.rules.length) path.classList.add('broken');
    else if (edge && edge.loop) path.classList.add('loop');
  }
  highlight();
  if (refit) fit();
  tree();
}

// Dims what the selection and the search leave out.
function highlight() {
  const query = $('search').value.trim().toLowerCase();
  const near = new Set(selected === null ? [] : [selected]);
  layout.edges.forEach(e => {
    if (e.from === selected) near.add(e.to);
    if (e.to === selected) near.add(e.from);
  });
  for (const g of $('viewport').querySelectorAll('g.node[data-node]')) {
    const n = layout.nodes.find(node => node.id === g.dataset.node);
    const matches = !query || n.path.toLowerCase().includes(query);
    g.classList.toggle('selected', g.dataset.node === selected);
    g.classList.toggle('match', Boolean(query) && matches);
    g.classList.toggle('dim', selected !== null ? !near.has(n.id) : !matches);
  }
  for (const path of $('viewport').querySelectorAll('path[data-from]')) {
    const touches = path.dataset.from === selected || path.dataset.to === selected;
    path.classList.toggle('near', selected !== null && touches);
    path.classList.toggle('dim', (selected !== null && !touches) || Boolean(query));
  }
}

function transform() {
  $('viewport').style.transform = `translate(${view.x}px, ${view.y}px) scale(${view.k})`;
}

function fit() {
  const box = $('graph').getBoundingClientRect();
  const pad = 40;
  const k = Math.min(1.4, (box.width - pad * 2) / layout.width, (box.height - pad * 2) / layout.height);
  view = { k, x: (box.width - layout.width * k) / 2, y: (box.height - layout.height * k) / 2 };
  transform();
}

function center(id) {
  const g = $('viewport').querySelector(`g.node[data-node="${CSS.escape(id)}"]`);
  if (!g) return;
  const box = $('graph').getBoundingClientRect(), own = g.getBoundingClientRect();
  view.x += box.left + box.width / 2 - (own.left + own.width / 2);
  view.y += box.top + box.height / 2 - (own.top + own.height / 2);
  transform();
}

function counts(id) {
  const out = layout.edges.filter(e => e.from === id), into = layout.edges.filter(e => e.to === id);
  return { out, into };
}

function tip(event, n) {
  const { out, into } = counts(n.id);
  const box = $('tip');
  box.replaceChildren();
  const title = document.createElement('b');
  title.textContent = n.path;
  const line = document.createElement('span');
  const parts = [`imports ${out.length}`, `imported by ${into.length}`];
  if (n.loop) parts.push('↻ on a loop');
  if (n.findings) parts.push(`⚠ ${n.findings} finding${n.findings === 1 ? '' : 's'}`);
  line.textContent = parts.join(' · ');
  box.append(title, line);
  box.style.display = 'block';
  box.style.left = Math.min(event.clientX + 14, innerWidth - 370) + 'px';
  box.style.top = event.clientY + 14 + 'px';
}

function select(id, redraw) {
  selected = id;
  if (redraw) draw(true);
  else highlight();
  const panel = $('details');
  if (id === null) { panel.classList.remove('open'); return; }
  const n = layout.nodes.find(node => node.id === id);
  const { out, into } = counts(id);
  panel.replaceChildren();
  const title = document.createElement('div');
  title.className = 'title';
  const dot = document.createElement('span');
  dot.className = 'dot';
  dot.style.background = colorOf(n.group);
  dot.style.marginTop = '6px';
  const name = document.createElement('b');
  name.textContent = n.name;
  const close = document.createElement('button');
  close.textContent = '✕';
  close.title = 'Close';
  close.addEventListener('click', () => select(null));
  title.append(dot, name, close);
  const path = document.createElement('div');
  path.className = 'path';
  path.textContent = n.path + (n.loop ? '  ·  ↻ on an import loop' : '');
  panel.append(title, path);
  const own = data.findings.filter(f => f.node !== null && shown(byId.get(f.node)) === id);
  if (own.length) {
    const h = document.createElement('h3');
    h.textContent = `Findings (${own.length})`;
    panel.append(h, ...own.map(card));
  }
  const list = (label, links, end) => {
    const h = document.createElement('h3');
    h.textContent = `${label} (${links.length})`;
    const ul = document.createElement('ul');
    if (!links.length) {
      const none = document.createElement('li');
      none.className = 'note';
      none.textContent = 'nothing';
      ul.append(none);
    }
    for (const e of links) {
      const other = layout.nodes.find(node => node.id === e[end]);
      const li = document.createElement('li');
      const mark = document.createElement('span');
      mark.className = 'dot';
      mark.style.background = colorOf(other.group);
      const text = document.createElement('span');
      text.textContent = other.path + (e.typeOnly ? '  (types)' : '') + (e.rules.length ? '  ⚠ ' + e.rules.join(', ') : '');
      li.append(mark, text);
      li.addEventListener('click', () => { select(other.id); center(other.id); });
      ul.append(li);
    }
    panel.append(h, ul);
  };
  list('Imports', out, 'to');
  list('Imported by', into, 'from');
  panel.classList.add('open');
}

function card(f) {
  const div = document.createElement('div');
  div.className = 'card' + (f.level === 'warn' ? ' warn' : '');
  const head = document.createElement('div');
  head.className = 'head';
  const level = document.createElement('span');
  level.className = 'level ' + (f.level === 'warn' ? 'warn' : 'error');
  level.textContent = f.level === 'warn' ? '▲ warning' : '● error';
  const rule = document.createElement('span');
  rule.className = 'badge';
  rule.textContent = f.rule;
  head.append(level, rule);
  const file = document.createElement('div');
  file.className = 'file';
  file.textContent = f.file + (f.line ? ':' + f.line : '');
  const msg = document.createElement('div');
  msg.className = 'msg';
  msg.textContent = f.message;
  div.append(head, file, msg);
  if (f.why) {
    const why = document.createElement('div');
    why.className = 'why';
    why.textContent = f.why;
    div.append(why);
  }
  div.addEventListener('click', () => {
    const node = byId.get(f.node);
    if (!node) return;
    const id = shown(node);
    select(id);
    center(id);
  });
  return div;
}

function tree() {
  const list = $('folders');
  list.replaceChildren();
  for (const f of folders) {
    const depth = f.split('/').length - 1;
    const hidden = folders.some(o => o !== f && folded.has(o) && f.startsWith(o + '/'));
    if (hidden) continue;
    const li = document.createElement('li');
    li.style.paddingLeft = depth * 14 + 6 + 'px';
    const chev = document.createElement('span');
    chev.className = 'chev';
    chev.textContent = folded.has(f) ? '▸' : '▾';
    const dot = document.createElement('span');
    dot.className = 'dot';
    const inside = files.filter(n => n.folder === f || n.folder.startsWith(f + '/'));
    dot.style.background = colorOf(groupOf(inside[0]));
    const name = document.createElement('span');
    name.textContent = f.split('/').pop() + '/';
    const count = document.createElement('span');
    count.className = 'count';
    count.textContent = inside.length;
    li.append(chev, dot, name, count);
    li.title = f;
    li.addEventListener('click', () => {
      folded.has(f) ? folded.delete(f) : folded.add(f);
      select(null, true);
    });
    list.append(li);
  }
}

function stats() {
  const loops = data.nodes.filter(n => n.red).length;
  const errors = data.findings.filter(f => f.level !== 'warn').length;
  const tiles = [
    ['', files.length, files.length === 1 ? 'module' : 'modules'],
    ['', data.edges.length, data.edges.length === 1 ? 'import' : 'imports'],
    [loops ? 'critical' : 'good', loops ? '↻ ' + loops : '✓ 0', 'on import loops'],
    [errors ? 'serious' : 'good', data.findings.length ? '⚠ ' + data.findings.length : '✓ 0', 'findings of the layers'],
  ];
  $('stats').replaceChildren(...tiles.map(([kind, value, label]) => {
    const div = document.createElement('div');
    div.className = 'stat ' + kind;
    const b = document.createElement('b');
    b.textContent = value;
    const span = document.createElement('span');
    span.textContent = label;
    div.append(b, span);
    return div;
  }));
}

const findings = $('findings');
if (data.findings.length) findings.append(...data.findings.map(card));
else {
  const none = document.createElement('div');
  none.className = 'empty';
  none.textContent = '✓ None: the imports keep to the layers, or the project declares none.';
  findings.append(none);
}

// Pan by dragging the background, zoom with the wheel around the pointer.
const graph = $('graph');
let drag = null;
graph.addEventListener('pointerdown', event => {
  if (event.target.closest('g.node')) return;
  drag = { x: event.clientX - view.x, y: event.clientY - view.y, moved: false };
  graph.classList.add('panning');
});
addEventListener('pointermove', event => {
  if (!drag) return;
  drag.moved = true;
  view.x = event.clientX - drag.x;
  view.y = event.clientY - drag.y;
  transform();
});
addEventListener('pointerup', () => {
  if (drag && !drag.moved) select(null);
  drag = null;
  graph.classList.remove('panning');
});
function zoom(factor, cx, cy) {
  const k = Math.min(3, Math.max(0.1, view.k * factor));
  view.x = cx - ((cx - view.x) * k) / view.k;
  view.y = cy - ((cy - view.y) * k) / view.k;
  view.k = k;
  transform();
}
graph.addEventListener('wheel', event => {
  event.preventDefault();
  const box = graph.getBoundingClientRect();
  zoom(Math.exp(-event.deltaY * 0.0015), event.clientX - box.left, event.clientY - box.top);
}, { passive: false });
const middle = () => { const box = graph.getBoundingClientRect(); return [box.width / 2, box.height / 2]; };
$('zoom-in').addEventListener('click', () => zoom(1.25, ...middle()));
$('zoom-out').addEventListener('click', () => zoom(0.8, ...middle()));
$('zoom-fit').addEventListener('click', fit);
$('fold-all').addEventListener('click', () => {
  folders.filter(f => f.split('/').length === shared + 1).forEach(f => folded.add(f));
  select(null, true);
});
$('unfold-all').addEventListener('click', () => { folded.clear(); select(null, true); });

const search = $('search');
search.addEventListener('input', () => highlight());
search.addEventListener('keydown', event => {
  if (event.key !== 'Enter') return;
  const query = search.value.trim().toLowerCase();
  const found = layout.nodes.find(n => n.path.toLowerCase().includes(query));
  if (found) { select(found.id); center(found.id); }
});
addEventListener('keydown', event => {
  if (event.key === '/' && document.activeElement !== search) { event.preventDefault(); search.focus(); }
  if (event.key === 'Escape') { search.value = ''; select(null); }
});
addEventListener('resize', () => fit());

// A big project opens with its top folders folded: a diagram of hundreds of files says nothing.
if (files.length > 60) folders.filter(f => f.split('/').length === shared + 1).forEach(f => folded.add(f));
stats();
draw(true);
