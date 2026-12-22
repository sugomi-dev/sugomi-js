//! `sugomi map --print --format html`: the module graph as one page to explore in a browser. It
//! fetches nothing: the data is in the page as JSON, and a short script draws it.

use serde_json::{Value, json};

use crate::diagram::Drawing;

/// The HTML page of a drawing.
pub(crate) fn page(drawing: &Drawing) -> String {
    let nodes: Vec<Value> = (drawing.folders.iter())
        .flat_map(|(folder, nodes)| {
            nodes.iter().map(move |node| {
                json!({
                    "id": node.id,
                    "name": node.name,
                    "folder": folder,
                    "red": drawing.red.contains(&node.id),
                })
            })
        })
        .collect();
    let packages: Vec<Value> = (drawing.packages.iter())
        .map(|node| json!({ "id": node.id, "name": node.name }))
        .collect();
    let edges: Vec<Value> = (drawing.arrows.iter())
        .map(|arrow| {
            json!({
                "from": arrow.from,
                "to": arrow.to,
                "typeOnly": arrow.type_only,
                "red": arrow.red,
                "rules": arrow.rules,
            })
        })
        .collect();
    let findings: Vec<Value> = (drawing.findings.iter())
        .map(|located| {
            let finding = located.finding;
            json!({
                "file": finding.file,
                "line": finding.line,
                "rule": finding.rule,
                "level": finding.level,
                "message": finding.message,
                "why": finding.why,
                "node": located.node,
            })
        })
        .collect();
    let data = json!({
        "nodes": nodes,
        "packages": packages,
        "edges": edges,
        "findings": findings,
    });
    // Inside a script, `</` could close it: JSON reads `<\/` as the same text.
    let data = data.to_string().replace("</", "<\\/");
    format!(
        "{HEAD}<script type=\"application/json\" id=\"sugomi-data\">{data}</script>\n<script>\n{SCRIPT}</script>\n</body>\n</html>\n"
    )
}

const HEAD: &str = r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>sugomi map</title>
<style>
  body { margin: 0; font: 13px/1.4 system-ui, sans-serif; display: flex; height: 100vh; color: #1f2328; }
  aside { width: 320px; overflow: auto; border-right: 1px solid #d0d7de; padding: 12px; box-sizing: border-box; }
  main { flex: 1; overflow: auto; }
  input[type=search] { width: 100%; box-sizing: border-box; padding: 6px; margin-bottom: 8px; }
  h2 { font-size: 13px; margin: 14px 0 6px; }
  ul { list-style: none; margin: 0; padding: 0; }
  li { padding: 2px 4px; cursor: pointer; border-radius: 4px; }
  li:hover { background: #f6f8fa; }
  li.folded::before { content: "▸ "; }
  li.open::before { content: "▾ "; }
  li .why { color: #59636e; }
  .node rect { fill: #f6f8fa; stroke: #8c959f; rx: 4; }
  .node.folder rect { fill: #ddf4ff; }
  .node.package rect { fill: #fff8c5; }
  .node.red rect { stroke: #cf222e; stroke-width: 2; }
  .node.match rect { fill: #fff1e5; }
  .node.selected rect { stroke: #0969da; stroke-width: 3; }
  .node text { font-size: 12px; pointer-events: none; }
  .node { cursor: pointer; }
  .edge { fill: none; stroke: #8c959f; }
  .edge.types { stroke-dasharray: 4 3; }
  .edge.red { stroke: #cf222e; stroke-width: 2; }
  .edge.broken { stroke: #bc4c00; stroke-width: 3; }
  .edge.out { stroke: #0969da; stroke-width: 2.5; }
  .edge.in { stroke: #8250df; stroke-width: 2.5; }
  .dim { opacity: 0.2; }
</style>
</head>
<body>
<aside>
  <input type="search" id="search" placeholder="Search a file or folder">
  <p>Click a node: its imports turn blue, its importers purple. Click a folder below to fold
  it into one node.</p>
  <h2>Findings of the layers</h2>
  <ul id="findings"></ul>
  <h2>Folders</h2>
  <ul id="folders"></ul>
</aside>
<main><svg id="graph" xmlns="http://www.w3.org/2000/svg"></svg></main>
"##;

const SCRIPT: &str = r#"const data = JSON.parse(document.getElementById('sugomi-data').textContent);
const SVG = 'http://www.w3.org/2000/svg';
const all = data.nodes.map(n => ({ ...n, path: n.folder ? n.folder + '/' + n.name : n.name }))
  .concat(data.packages.map(p => ({ ...p, folder: '', path: p.name, red: false, package: true })));
const folders = [...new Set(all.flatMap(n => {
  const parts = n.folder ? n.folder.split('/') : [];
  return parts.map((_, i) => parts.slice(0, i + 1).join('/'));
}))].sort();
const folded = new Set();
let selected = null;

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
      nodes.set(id, { id, label: folder ? id.slice(7) + '/' : n.path, red: false,
        kind: folder ? 'folder' : n.package ? 'package' : 'file' });
    }
    nodes.get(id).red ||= n.red;
  }
  const byId = Object.fromEntries(all.map(n => [n.id, n]));
  const edges = new Map();
  for (const e of data.edges) {
    const from = shown(byId[e.from]), to = shown(byId[e.to]);
    if (from === to) continue;
    const key = from + ' ' + to;
    const edge = edges.get(key) || { from, to, typeOnly: true, red: false, rules: [] };
    edge.typeOnly &&= e.typeOnly;
    edge.red ||= e.red;
    edge.rules = [...new Set(edge.rules.concat(e.rules))];
    edges.set(key, edge);
  }
  return { nodes: [...nodes.values()], edges: [...edges.values()] };
}

// Columns by the longest chain of imports into each node, loops broken where they close.
function ranks(nodes, edges) {
  const out = new Map(nodes.map(n => [n.id, []]));
  edges.forEach(e => out.get(e.from).push(e.to));
  const state = new Map(), back = new Set(), order = [];
  function visit(id) {
    state.set(id, 1);
    for (const to of out.get(id)) {
      if (state.get(to) === 1) back.add(id + ' ' + to);
      else if (!state.has(to)) visit(to);
    }
    state.set(id, 2);
    order.push(id);
  }
  nodes.forEach(n => state.has(n.id) || visit(n.id));
  const rank = new Map(nodes.map(n => [n.id, 0]));
  for (const id of order.reverse()) {
    for (const to of out.get(id)) {
      if (!back.has(id + ' ' + to)) rank.set(to, Math.max(rank.get(to), rank.get(id) + 1));
    }
  }
  return rank;
}

function el(name, attributes, parent) {
  const node = document.createElementNS(SVG, name);
  for (const [key, value] of Object.entries(attributes)) node.setAttribute(key, value);
  parent.appendChild(node);
  return node;
}

function draw() {
  const { nodes, edges } = visible();
  const rank = ranks(nodes, edges);
  const columns = new Map();
  [...nodes].sort((a, b) => a.label.localeCompare(b.label)).forEach(n => {
    const r = rank.get(n.id);
    columns.set(r, (columns.get(r) || []).concat(n));
  });
  const place = new Map();
  let height = 0, x = 20;
  for (const r of [...columns.keys()].sort((a, b) => a - b)) {
    const column = columns.get(r);
    const width = Math.max(...column.map(n => n.label.length)) * 7 + 20;
    column.forEach((n, i) => place.set(n.id, { x, y: 20 + i * 40, w: width }));
    height = Math.max(height, 20 + column.length * 40);
    x += width + 80;
  }
  const svg = document.getElementById('graph');
  svg.replaceChildren();
  svg.setAttribute('width', x);
  svg.setAttribute('height', height + 20);
  const query = document.getElementById('search').value.toLowerCase();
  const near = new Set(selected === null ? [] : [selected]);
  for (const e of edges) {
    if (e.from === selected) near.add(e.to);
    if (e.to === selected) near.add(e.from);
    const a = place.get(e.from), b = place.get(e.to);
    const x1 = a.x + a.w, y1 = a.y + 14, x2 = b.x, y2 = b.y + 14;
    const classes = ['edge'];
    if (e.typeOnly) classes.push('types');
    if (e.red) classes.push('red');
    if (e.rules.length) classes.push('broken');
    if (selected !== null) {
      if (e.from === selected) classes.push('out');
      else if (e.to === selected) classes.push('in');
      else classes.push('dim');
    }
    const path = el('path', { d: `M${x1},${y1} C${x1 + 40},${y1} ${x2 - 40},${y2} ${x2},${y2}`,
      class: classes.join(' ') }, svg);
    if (e.rules.length) el('title', {}, path).textContent = 'breaks ' + e.rules.join(', ');
  }
  for (const n of nodes) {
    const p = place.get(n.id);
    const classes = ['node', n.kind];
    if (n.red) classes.push('red');
    if (query && n.label.toLowerCase().includes(query)) classes.push('match');
    if (n.id === selected) classes.push('selected');
    else if (selected !== null && !near.has(n.id)) classes.push('dim');
    const g = el('g', { class: classes.join(' ') }, svg);
    el('rect', { x: p.x, y: p.y, width: p.w, height: 28 }, g);
    el('text', { x: p.x + 8, y: p.y + 18 }, g).textContent = n.label;
    g.addEventListener('click', () => {
      if (n.kind === 'folder') { folded.delete(n.id.slice(7)); selected = null; }
      else selected = selected === n.id ? null : n.id;
      draw();
    });
  }
  const list = document.getElementById('folders');
  list.replaceChildren();
  for (const f of folders) {
    const li = document.createElement('li');
    li.textContent = f + '/';
    li.className = folded.has(f) ? 'folded' : 'open';
    li.style.paddingLeft = (f.split('/').length - 1) * 12 + 4 + 'px';
    li.addEventListener('click', () => {
      folded.has(f) ? folded.delete(f) : folded.add(f);
      selected = null;
      draw();
    });
    list.appendChild(li);
  }
}

const findings = document.getElementById('findings');
if (!data.findings.length) findings.textContent = 'None.';
for (const f of data.findings) {
  const li = document.createElement('li');
  li.textContent = `${f.file}${f.line ? ':' + f.line : ''} ${f.message} (${f.rule})`;
  if (f.why) {
    const why = document.createElement('div');
    why.className = 'why';
    why.textContent = f.why;
    li.appendChild(why);
  }
  li.addEventListener('click', () => {
    const node = all.find(n => n.id === f.node);
    if (node) { selected = shown(node); draw(); }
  });
  findings.appendChild(li);
}
document.getElementById('search').addEventListener('input', draw);
draw();
"#;
