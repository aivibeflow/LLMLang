"use strict";

const byId = (id) => document.getElementById(id);
const form = byId("inspection-form");
const token = byId("token");
const source = byId("source");
const snapshot = byId("snapshot");
const workspace = byId("workspace");
const prettify = byId("prettify");
const submit = byId("submit");
const results = byId("results");
const tableSelect = byId("table");
const recordFilter = byId("record-filter");
const nodeSelect = byId("graph-node");
const callExpand = byId("call-expand");
const callDepth = byId("call-depth");
const callLimit = byId("call-limit");

let catalogLoaded = false;
let busy = false;
let inspection;
let shownSelection;
let selectedKey;
let nodes = new Map();
let recordGraph;
let activeTab = "record-graph";

function element(tag, text, className) {
  const node = document.createElement(tag);
  if (text !== undefined) node.textContent = text;
  if (className) node.className = className;
  return node;
}

function button(text, onClick, className) {
  const control = element("button", text, className);
  control.type = "button";
  control.addEventListener("click", onClick);
  return control;
}

function option(text, value) {
  const node = element("option", text);
  node.value = value;
  return node;
}

function status(message, isError = false) {
  byId("status").textContent = message;
  byId("status").classList.toggle("error", isError);
}

function showSource() {
  const snapshots = source.value === "snapshot_id";
  byId("snapshot-label").hidden = !snapshots;
  byId("workspace-label").hidden = snapshots;
  snapshot.disabled = busy || !catalogLoaded;
  workspace.required = !snapshots;
  submit.textContent = snapshots && !catalogLoaded ? "Load packages" : "Inspect";
  submit.disabled = busy || (snapshots && catalogLoaded && !snapshot.value);
}

async function requestInspection(input, bearer) {
  const headers = {"Content-Type": "application/json"};
  if (bearer) headers.Authorization = "Bearer " + bearer;
  const response = await fetch("spg/api", {
    method: "POST",
    headers,
    body: JSON.stringify(input),
    credentials: "same-origin",
    cache: "no-store",
  });
  const body = await response.text();
  if (response.status === 401) {
    throw new Error(bearer
      ? "The server rejected the token. Paste the current Server token and try again."
      : "Enter the Server token to sign in.");
  }
  if (!response.ok) {
    const error = response.headers.get("content-type")?.includes("application/json")
      ? JSON.parse(body)
      : null;
    throw new Error(error?.message ?? (body || `Request failed (${response.status})`));
  }
  return JSON.parse(body, preserveInteger);
}

function preserveInteger(_key, value, context) {
  // Proto 64-bit integers can exceed JavaScript's safe integer range.
  if (typeof value === "number" && !Number.isSafeInteger(value) &&
      context?.source && /^-?\d+$/.test(context.source)) {
    return BigInt(context.source);
  }
  return value;
}

function jsonText(value) {
  return JSON.stringify(value, (_key, item) => {
    if (typeof item !== "bigint") return item;
    return JSON.rawJSON ? JSON.rawJSON(item.toString()) : item.toString();
  }, 2);
}

function pre(value) {
  return element("pre", jsonText(value));
}

function recordData(endpoint, row) {
  if (!prettify.checked) return row;
  const targets = new Map();
  for (const {target} of recordGraph.outgoing.get(endpointId(endpoint)) ?? []) {
    if (target.table === endpoint.table && target.key === endpoint.key) continue;
    if (!targets.has(target.key)) {
      targets.set(target.key, target);
    } else if (targets.get(target.key)?.table !== target.table) {
      // A value shared by distinct destination tables has no unique replacement.
      targets.set(target.key, null);
    }
  }
  if (!targets.size) return row;
  function replace(value) {
    if (typeof value === "string") {
      const target = targets.get(value);
      // Embed the raw destination without following its references.
      return target ? graphRecord(target).row : value;
    }
    if (Array.isArray(value)) return value.map(replace);
    if (value && typeof value === "object") {
      return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, replace(item)]));
    }
    return value;
  }
  return replace(row);
}

function recordOutput(endpoint, row) {
  if (endpoint.table !== "functions") {
    let data = recordData(endpoint, row);
    if (prettify.checked && endpoint.table === "contracts" && inspection.record_graph) {
      const rules = (recordGraph.incoming.get(endpointId(endpoint)) ?? [])
        .filter(({source, relation}) => source.table === "contract_rules" && relation === "OwningContract")
        .map(({source}) => graphRecord(source).row);
      data = {...data, rules};
    }
    return element("pre", jsonText(data), "record-output");
  }
  const {canonicalBody} = row;
  const body = element("section", undefined, "record-output function-body");
  body.append(element("h4", "Canonical body"));
  if (typeof canonicalBody === "string" && canonicalBody.length) {
    const source = element("pre");
    source.append(element("code", canonicalBody));
    body.append(source);
  } else {
    body.append(element("p", "No canonical body.", "empty"));
  }
  return body;
}

async function loadInspection() {
  if (busy) return;
  const bearer = token.value.trim().replace(/^Bearer[ \t]+/i, "");
  if (bearer && !/^[\x21-\x7e]+$/.test(bearer)) {
    token.setAttribute("aria-invalid", "true");
    status("Paste the Server token. It must contain only printable ASCII characters with no spaces.", true);
    token.focus();
    return;
  }
  busy = true;
  showSource();
  const id = (source.value === "snapshot_id" ? snapshot.value : workspace.value).trim();
  const input = {[source.value]: id};
  const loadingCatalog = source.value === "snapshot_id" && !catalogLoaded;
  for (const control of [token, source, workspace]) control.disabled = true;
  status(loadingCatalog ? "Loading package snapshots…" : "Loading SPG…");
  try {
    if (loadingCatalog) {
      const {packages} = await requestInspection({}, bearer);
      const choices = packages.map((entry) => option(
        `${entry.name} ${entry.version} · ${entry.snapshot_id.slice(0, 12)}`,
        entry.snapshot_id,
      ));
      if (!choices.length) {
        status("This server has no registered snapshots. Enter a workspace ID to inspect a workspace.");
        return;
      }
      snapshot.replaceChildren(option("Select a package snapshot", ""), ...choices);
      catalogLoaded = true;
      status("Select a package snapshot to inspect.");
    } else {
      inspection = await requestInspection({...input, include_record_graph: true}, bearer);
      shownSelection = input;
      renderInspection();
      showTab(activeTab);
      status("");
    }
  } catch (error) {
    status(error.message, true);
  } finally {
    busy = false;
    for (const control of [token, source, workspace]) control.disabled = false;
    showSource();
  }
}

function renderInspection() {
  const previousTable = tableSelect.value;
  const previousNode = nodeSelect.value;
  nodes = new Map(inspection.call_graph.nodes.map((node) => [node.id, node]));
  byId("package-heading").textContent = inspection.name;
  const version = byId("package-version");
  version.textContent = inspection.version;
  version.hidden = !inspection.version;
  byId("package-selection").textContent = shownSelection.workspace_id
    ? `Workspace ${shownSelection.workspace_id}${inspection.revision == null ? "" : ` · revision ${inspection.revision}`}`
    : `Snapshot ${shownSelection.snapshot_id}`;
  tableSelect.replaceChildren(option("Manifest", ""));
  for (const [table, rows] of Object.entries(inspection.tables)) {
    tableSelect.append(option(`${table} (${Object.keys(rows).length})`, table));
  }
  renderRecordGraph();
  tableSelect.value = Object.hasOwn(inspection.tables, previousTable) ? previousTable : "";
  renderRows();

  nodeSelect.replaceChildren(...Array.from(nodes, ([id, node]) =>
    option(`${nodeLabel(id)} · ${node.package} · ${id.slice(0, 12)}`, id),
  ));
  if (nodes.has(previousNode)) {
    nodeSelect.value = previousNode;
  } else {
    const firstCall = inspection.call_graph.edges[0];
    if (firstCall) nodeSelect.value = firstCall.caller;
  }
  const nodeCount = nodes.size;
  const edgeCount = inspection.call_graph.edges.length;
  byId("graph-summary").textContent = `${nodeCount} ${nodeCount === 1 ? "function" : "functions"} · ${edgeCount} ${edgeCount === 1 ? "call" : "calls"}`;
  byId("all-calls").hidden = edgeCount === 0;
  renderGraphFocus();
  if (byId("all-calls").open) renderCallTable();
  results.hidden = false;
}

function nodeLabel(id) {
  return nodes.get(id)?.name || id;
}

function recordLabel(table, key, row) {
  if (table === "functions") return nodeLabel(key);
  if (table === "bindings") {
    const hash = row.interfaceHash ?? row.interface_hash;
    const name = inspection.tables.interfaces[hash]?.name ?? hash;
    const target = [row.arch, row.os].filter(Boolean).join(" / ") || "Any target";
    const version = inspection.tables.versions[row.versionHash ?? row.version_hash]?.version;
    if (name) return [name, version, target].filter(Boolean).join(" · ");
  }
  return row.name || row.run_id || row.runId || row.kind || key;
}

function renderRows() {
  const list = byId("rows");
  const table = tableSelect.value;
  recordFilter.disabled = !table;
  list.replaceChildren();
  if (!table) {
    renderRecord();
    return;
  }
  const filter = recordFilter.value.toLowerCase();
  const entries = Object.entries(inspection.tables[table]).filter(([key, row]) =>
    key.toLowerCase().includes(filter) || recordLabel(table, key, row).toLowerCase().includes(filter),
  );
  if (!entries.some(([key]) => key === selectedKey)) selectedKey = entries[0]?.[0];
  for (const [key, row] of entries) {
    const label = recordLabel(table, key, row);
    const item = button(label === key && key.length > 32 ? key.slice(0, 20) + "…" : label, () => {
      selectedKey = key;
      list.querySelector('[aria-current="true"]')?.removeAttribute("aria-current");
      item.setAttribute("aria-current", "true");
      renderRecord();
    });
    item.title = key;
    if (label !== key) item.append(element("small", key.length > 32 ? key.slice(0, 20) + "…" : key));
    if (key === selectedKey) item.setAttribute("aria-current", "true");
    const entry = element("li");
    entry.append(item);
    list.append(entry);
  }
  if (!entries.length) list.append(element("li", "No records found.", "empty"));
  renderRecord();
}

function renderRecord() {
  const table = tableSelect.value;
  const body = byId("record-body");
  const heading = byId("record-heading");
  const key = byId("record-key");
  key.textContent = "";
  key.hidden = true;
  body.replaceChildren();
  if (!table) {
    heading.textContent = "Manifest";
    body.append(pre(inspection.manifest));
    return;
  }
  if (selectedKey === undefined) {
    heading.textContent = table;
    body.append(element("p", "No record selected.", "empty"));
    return;
  }
  const row = inspection.tables[table][selectedKey];
  heading.textContent = recordLabel(table, selectedKey, row);
  if (heading.textContent !== selectedKey) {
    key.textContent = selectedKey;
    key.hidden = false;
  }
  const endpoint = {table, key: selectedKey};
  body.append(
    recordDetails(endpoint, row, openContentsReference),
    recordOutput(endpoint, row),
  );
}

function dataTable(headers) {
  const wrapper = element("div", undefined, "calls-table");
  const table = element("table");
  const head = element("thead");
  const row = element("tr");
  for (const header of headers) {
    const cell = element("th", header);
    cell.scope = "col";
    row.append(cell);
  }
  head.append(row);
  const body = element("tbody");
  table.append(head, body);
  wrapper.append(table);
  return {wrapper, body};
}

function tableRow(body, cells) {
  const row = element("tr");
  for (const content of cells) {
    const cell = element("td");
    cell.append(content);
    row.append(cell);
  }
  body.append(row);
}

function showTab(tab) {
  activeTab = tab;
  for (const name of ["record-graph", "records", "graph"]) {
    byId(name).hidden = name !== activeTab;
    byId(name + "-tab").setAttribute("aria-pressed", String(name === activeTab));
  }
  if (tab === "graph") centerCallDiagram();
}

function focusNode(id) {
  nodeSelect.value = id;
  renderGraphFocus();
  nodeSelect.focus();
}

const callNodeWidth = 208;
const callNodeHeight = 66;
const callNodeGap = 24;

function centerCallDiagram() {
  const diagram = byId("call-diagram");
  if (!diagram) return;
  diagram.scrollLeft = (diagram.scrollWidth - diagram.clientWidth) / 2;
  const focusY = Number(diagram.querySelector(".call-node.selected rect").getAttribute("y"));
  diagram.scrollTop = focusY + (callNodeHeight - diagram.clientHeight) / 2;
}

function callDiagramNode(id, x, y, role) {
  const label = nodeLabel(id);
  const owner = nodes.get(id)?.package;
  const focused = role === "Selected function";
  const external = owner && owner !== inspection.name;
  const node = svgElement("g", {
    class: focused ? "call-node selected" : external ? "call-node dependency" : "call-node",
    role: focused ? "group" : "button",
    "aria-label": `${role}: ${label}${owner ? ` (${owner})` : ""}`,
  });
  if (!focused) {
    node.setAttribute("tabindex", "0");
    node.addEventListener("click", () => focusNode(id));
    node.addEventListener("keydown", (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        focusNode(id);
      }
    });
  }
  const chars = Array.from(label);
  const lines = [chars.slice(0, 26).join("")];
  if (chars.length > 26) {
    lines.push(chars.slice(26, chars.length > 52 ? 51 : 52).join("") + (chars.length > 52 ? "…" : ""));
  }
  node.append(
    svgElement("title", {}, `${label}\n${owner ?? ""}\n${id}`),
    svgElement("rect", {x: x - callNodeWidth / 2, y, width: callNodeWidth, height: callNodeHeight, rx: 8}),
  );
  for (const [index, line] of lines.entries()) {
    node.append(svgElement("text", {
      x, y: y + (lines.length === 1 ? 29 : 23 + index * 16), class: "call-node-label",
    }, line));
  }
  if (owner) {
    node.append(svgElement("text", {x, y: y + 55, class: "call-node-package"}, owner));
  }
  return node;
}

function expandedCallGraph(id, sourceEdges, expand, maxDepth, maxElements) {
  const sides = [-1, 1].map((direction) => ({
    direction, adjacency: new Map(), seen: new Map(),
  }));
  for (const {caller, callee} of sourceEdges) {
    for (const [side, from, to] of [[sides[0], callee, caller], [sides[1], caller, callee]]) {
      if (!side.adjacency.has(from)) side.adjacency.set(from, new Map());
      const neighbors = side.adjacency.get(from);
      neighbors.set(to, (neighbors.get(to) ?? 0) + 1);
    }
  }

  const root = {id, level: 0, index: 0};
  const points = [root];
  const links = [];
  const linked = new Set();
  let depthLimited = false;
  let elementLimited = false;
  const queue = sides.map((side) => {
    side.seen.set(id, root);
    return {side, point: root};
  });
  for (let cursor = 0; cursor < queue.length; cursor++) {
    const {side, point} = queue[cursor];
    for (const [peer, count] of side.adjacency.get(point.id) ?? []) {
      let neighbor = side.seen.get(peer);
      if (!neighbor && Math.abs(point.level) >= maxDepth) {
        depthLimited = true;
        continue;
      }
      const index = neighbor?.index ?? points.length;
      const fromIndex = side.direction < 0 ? index : point.index;
      const toIndex = side.direction < 0 ? point.index : index;
      const key = `${fromIndex}:${toIndex}`;
      if (linked.has(key)) continue;
      if (points.length + links.length + (neighbor ? 1 : 2) > maxElements) {
        elementLimited = true;
        continue;
      }
      if (!neighbor) {
        neighbor = {id: peer, level: point.level + side.direction, index};
        side.seen.set(peer, neighbor);
        points.push(neighbor);
        if (expand) queue.push({side, point: neighbor});
      }
      const [from, to] = side.direction < 0 ? [neighbor, point] : [point, neighbor];
      links.push({from, to, count});
      linked.add(key);
    }
  }
  return {points, links, depthLimited, elementLimited};
}

function callEdgePath(from, to, width, lane) {
  if (from.y === to.y) {
    const y = from.y + callNodeHeight;
    const start = from === to ? from.x - 26 : from.x;
    const end = from === to ? to.x + 26 : to.x;
    const bend = y + 30 + (lane % 3) * 5;
    return `M ${start} ${y} C ${start} ${bend}, ${end} ${bend}, ${end} ${y}`;
  }
  if (to.level - from.level === 1) {
    const port = Math.max(-84, Math.min(84, (to.x - from.x) * .16));
    const start = from.x + port;
    const end = to.x - port;
    const y = from.y + callNodeHeight;
    const mid = (y + to.y) / 2;
    return `M ${start} ${y} C ${start} ${mid}, ${end} ${mid}, ${end} ${to.y}`;
  }
  // Route long and backward edges past the intervening ranks.
  const side = from.x + to.x < width ? -1 : 1;
  const outside = side < 0 ? 18 + (lane % 4) * 8 : width - 18 - (lane % 4) * 8;
  const start = from.x + side * callNodeWidth / 2;
  const end = to.x + side * callNodeWidth / 2;
  const y = from.y + callNodeHeight / 2;
  const endY = to.y + callNodeHeight / 2;
  return `M ${start} ${y} C ${outside} ${y}, ${outside} ${endY}, ${end} ${endY}`;
}

function callDiagram({points, links}) {
  const tiers = new Map([[-1, []], [0, []], [1, []]]);
  for (const point of points) {
    if (!tiers.has(point.level)) tiers.set(point.level, []);
    tiers.get(point.level).push(point);
  }
  const spacing = callNodeWidth + callNodeGap;
  let widest = 0;
  for (const tier of tiers.values()) widest = Math.max(widest, tier.length);
  const width = Math.max(620, widest * spacing + 96);
  const center = width / 2;
  const height = tiers.size * 130 + 30;
  const svg = svgElement("svg", {
    width, height, viewBox: `0 0 ${width} ${height}`, role: "group", "aria-label": "Directed call graph",
  });
  const marker = svgElement("marker", {
    id: "call-diagram-arrow", viewBox: "0 0 10 10", refX: 9, refY: 5,
    markerWidth: 7, markerHeight: 7, orient: "auto",
  });
  marker.append(svgElement("path", {d: "M 0 0 L 10 5 L 0 10 z"}));
  const defs = svgElement("defs", {});
  defs.append(marker);
  svg.append(defs);

  const edges = svgElement("g", {class: "call-diagram-edges"});
  const cards = svgElement("g", {});
  const positions = new Map();
  const levels = Array.from(tiers.keys()).sort((a, b) => a - b);
  for (const [index, level] of levels.entries()) {
    const tier = tiers.get(level);
    const y = 45 + index * 130;
    const role = level < 0 ? "Caller" : level > 0 ? "Callee" : "Selected function";
    const heading = level ? `${role}s · depth ${Math.abs(level)} (${tier.length})` : role;
    cards.append(svgElement("text", {x: center, y: y - 17, class: "call-tier-title"}, heading));
    if (!tier.length) cards.append(svgElement("text", {x: center, y: y + 34, class: "call-tier-empty"}, "None"));
    for (const [column, point] of tier.entries()) {
      const x = center + (column - (tier.length - 1) / 2) * spacing;
      positions.set(point, {x, y, level});
      cards.append(callDiagramNode(point.id, x, y, role));
    }
  }
  for (const [lane, {from, to, count}] of links.entries()) {
    const d = callEdgePath(positions.get(from), positions.get(to), width, lane);
    const path = svgElement("path", {d, "marker-end": "url(#call-diagram-arrow)"});
    path.append(svgElement("title", {}, `${nodeLabel(from.id)} → ${nodeLabel(to.id)} · ${count} recorded ${count === 1 ? "relation" : "relations"}`));
    edges.append(path);
  }
  svg.append(edges, cards);
  return svg;
}

function callSetting(input) {
  const value = input.valueAsNumber;
  if (Number.isSafeInteger(value) && value >= 1) return value;
  input.value = input.defaultValue;
  return input.valueAsNumber;
}

function renderGraphFocus() {
  const detail = byId("graph-detail");
  const extent = byId("call-graph-extent");
  detail.replaceChildren();
  nodeSelect.disabled = !nodes.size;
  callDepth.disabled = !callExpand.checked;
  const id = nodeSelect.value;
  if (!id) {
    extent.textContent = "";
    detail.append(element("p", "This package has no functions.", "empty"));
    return;
  }
  const depth = callExpand.checked ? callSetting(callDepth) : 1;
  const graph = expandedCallGraph(id, inspection.call_graph.edges, callExpand.checked, depth, callSetting(callLimit));
  const summary = [`${graph.points.length} nodes`, `${graph.links.length} arrows`];
  if (graph.depthLimited) summary.push("Depth limit reached");
  if (graph.elementLimited) summary.push("Element limit reached");
  extent.textContent = summary.join(" · ");
  const flow = element("div", undefined, "call-diagram");
  flow.id = "call-diagram";
  flow.tabIndex = 0;
  flow.setAttribute("role", "region");
  flow.setAttribute("aria-label", "Call graph diagram");
  flow.append(callDiagram(graph));
  const focus = element("div", undefined, "call-selected");
  focus.append(element("p", id, "identifier"));
  if (Object.hasOwn(inspection.tables.functions ?? {}, id)) {
    focus.append(button("Open function record", () => {
      tableSelect.value = "functions";
      recordFilter.value = "";
      selectedKey = id;
      renderRows();
      showTab("records");
      byId("rows").querySelector('[aria-current="true"]')?.focus();
    }, "table-reference"));
  }
  detail.append(flow, focus);
  centerCallDiagram();
}

function renderCallTable() {
  const {wrapper, body} = dataTable(["Caller", "Callee", "Required contract"]);
  for (const edge of inspection.call_graph.edges) {
    tableRow(body, [
      button(nodeLabel(edge.caller), () => focusNode(edge.caller), "graph-link"),
      button(nodeLabel(edge.callee), () => focusNode(edge.callee), "graph-link"),
      element("code", edge.required_contract_hash || "—"),
    ]);
  }
  byId("graph-edges").replaceChildren(wrapper);
}

const dependencyTable = "Pinned dependencies";

function endpointId({table, key}) {
  return JSON.stringify([table, key]);
}

function graphRecord({table, key}) {
  const dependency = inspection.record_graph?.dependency_records[table]?.[key];
  return {row: dependency?.row ?? inspection.tables[table][key], dependency};
}

function renderRecordGraph() {
  const local = Object.entries(inspection.tables);
  const tables = new Map(local.map(([table, rows]) => [
    table, Object.keys(rows).map((key) => ({table, key})),
  ]));
  const graph = inspection.record_graph;
  const dependencies = Object.entries(graph?.dependency_records ?? {}).flatMap(([table, rows]) =>
    Object.keys(rows).map((key) => ({table, key})),
  );
  if (dependencies.length) tables.set(dependencyTable, dependencies);
  const outgoing = new Map();
  const incoming = new Map();
  const groups = new Map();
  for (const edge of graph?.edges ?? []) {
    for (const [index, endpoint] of [[outgoing, edge.source], [incoming, edge.target]]) {
      const id = endpointId(endpoint);
      if (!index.has(id)) index.set(id, []);
      index.get(id).push(edge);
    }
    const from = edge.source.table;
    const to = graphRecord(edge.target).dependency ? dependencyTable : edge.target.table;
    const id = JSON.stringify([from, to]);
    if (!groups.has(id)) groups.set(id, {from, to, count: 0});
    groups.get(id).count++;
  }
  recordGraph = {tables, outgoing, incoming, groups, selected: null};
  const count = local.reduce((total, [, rows]) => total + Object.keys(rows).length, 0);
  byId("record-graph-summary").textContent = inspection.record_graph_error
    ? `References unavailable: ${inspection.record_graph_error}`
    : `${local.length} tables · ${count} records · ${graph.edges.length} references`;
  byId("record-graph-table").replaceChildren(
    option("All tables", ""),
    ...Array.from(tables, ([table, rows]) => option(`${table} (${rows.length})`, table)),
  );
  focusGraphTable("");
}

function svgElement(tag, attributes, label) {
  const node = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const [name, value] of Object.entries(attributes)) node.setAttribute(name, value);
  if (label !== undefined) node.textContent = label;
  return node;
}

function renderGraphMap(table) {
  const {tables, groups} = recordGraph;
  const columns = 4;
  const rowGap = 112;
  const width = 202;
  const height = 54;
  const coordinates = new Map(Array.from(tables.keys(), (name, index) => [
    name, [24 + (index % columns) * 250, 27 + Math.floor(index / columns) * rowGap],
  ]));
  const viewHeight = Math.ceil(tables.size / columns) * rowGap;
  const svg = svgElement("svg", {viewBox: `0 0 1000 ${viewHeight}`, "aria-label": "SPG table relationships"});
  const defs = svgElement("defs", {});
  const marker = svgElement("marker", {
    id: "record-graph-arrow", viewBox: "0 0 10 10", refX: 9, refY: 5,
    markerWidth: 6, markerHeight: 6, orient: "auto",
  });
  marker.append(svgElement("path", {d: "M 0 0 L 10 5 L 0 10 z", fill: "context-stroke"}));
  defs.append(marker);
  svg.append(defs);
  for (const {from, to, count} of groups.values()) {
    const [x, y] = coordinates.get(from);
    const [tx, ty] = coordinates.get(to);
    const sameRow = y === ty;
    const start = x + width / 2;
    const end = tx + width / 2;
    const direction = ty > y ? 1 : -1;
    const exit = sameRow || direction > 0 ? y + height : y;
    const entry = sameRow || direction < 0 ? ty + height : ty;
    const bend = sameRow ? exit + (from === to ? 34 : 42) : (exit + entry) / 2;
    const d = from === to
      ? `M ${start - 24} ${exit} C ${start - 42} ${bend}, ${start + 42} ${bend}, ${start + 24} ${entry}`
      : `M ${start} ${exit} C ${start} ${bend}, ${end} ${bend}, ${end} ${entry}`;
    const path = svgElement("path", {
      d, class: table ? (table === from || table === to ? "highlight" : "dim") : "",
      "marker-end": "url(#record-graph-arrow)",
    });
    path.append(svgElement("title", {}, `${from} → ${to} · ${count} references`));
    svg.append(path);
  }
  for (const [name, rows] of tables) {
    const [x, y] = coordinates.get(name);
    const group = svgElement("g", {
      role: "button", tabindex: "0", "aria-pressed": String(table === name),
      "aria-label": `${name} · ${rows.length} records`,
    });
    const activate = () => {
      focusGraphTable(name);
      byId("record-graph-table").focus();
    };
    group.addEventListener("click", activate);
    group.addEventListener("keydown", (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        activate();
      }
    });
    group.append(
      svgElement("rect", {x, y, width, height, rx: 7}),
      svgElement("text", {x: x + 12, y: y + 22}, name),
      svgElement("text", {x: x + 12, y: y + 41, class: "graph-count"}, `${rows.length} records`),
    );
    svg.append(group);
  }
  byId("record-graph-map").replaceChildren(svg);
}

function focusGraphTable(table, endpoint = null) {
  byId("record-graph-table").value = table;
  byId("graph-record-filter").value = "";
  recordGraph.selected = endpoint;
  renderGraphMap(table);
  const links = byId("record-graph-table-links");
  links.replaceChildren();
  for (const {from, to, count} of recordGraph.groups.values()) {
    if (table && (from === table || to === table)) {
      const other = from === table ? to : from;
      const label = from === to ? "Within" : to === table ? "Referenced by" : "References";
      const control = button(`${label} ${other} · ${count}`, () => {
        focusGraphTable(other);
        byId("record-graph-table").focus();
      }, "table-reference");
      control.title = `${from} → ${to}`;
      links.append(control);
    }
  }
  renderGraphRows();
}

function graphRecordLabel(endpoint) {
  const {row} = graphRecord(endpoint);
  return recordLabel(endpoint.table, endpoint.key, row) || endpoint.key;
}

function renderGraphRows() {
  const table = byId("record-graph-table").value;
  const filter = byId("graph-record-filter");
  const list = byId("graph-record-rows");
  const heading = byId("graph-record-list-title");
  const detail = byId("graph-record-detail");
  list.replaceChildren();
  detail.replaceChildren();
  filter.parentElement.hidden = !table;
  heading.textContent = table || "All tables";
  if (!table) {
    for (const [name, rows] of recordGraph.tables) {
      const item = element("li");
      item.append(button(`${name} (${rows.length})`, () => {
        focusGraphTable(name);
        filter.focus();
      }));
      list.append(item);
    }
    detail.append(element("h3", "Manifest"), pre(inspection.manifest));
    return;
  }
  const needle = filter.value.toLowerCase();
  const rows = recordGraph.tables.get(table).filter((endpoint) =>
    endpoint.key.toLowerCase().includes(needle) || graphRecordLabel(endpoint).toLowerCase().includes(needle),
  );
  const selectedId = recordGraph.selected && endpointId(recordGraph.selected);
  recordGraph.selected = rows.find((row) => endpointId(row) === selectedId) ?? rows[0];
  for (const endpoint of rows) {
    const label = graphRecordLabel(endpoint);
    const item = element("li");
    const control = button(label === endpoint.key && label.length > 32
      ? label.slice(0, 20) + "…" : label, () => {
      recordGraph.selected = endpoint;
      list.querySelector('[aria-current="true"]')?.removeAttribute("aria-current");
      control.setAttribute("aria-current", "true");
      renderGraphRecord();
    });
    if (endpoint === recordGraph.selected) control.setAttribute("aria-current", "true");
    control.title = endpoint.key;
    if (table === dependencyTable) {
      control.append(element("small", `${graphRecord(endpoint).dependency.package} · ${endpoint.table}`));
    }
    item.append(control);
    list.append(item);
  }
  if (!rows.length) list.append(element("li", "No records found.", "empty"));
  renderGraphRecord();
}

function renderGraphRecord() {
  const detail = byId("graph-record-detail");
  const endpoint = recordGraph.selected;
  detail.replaceChildren();
  if (!endpoint) return;
  const {row, dependency} = graphRecord(endpoint);
  detail.append(
    element("h3", graphRecordLabel(endpoint)),
    element("p", `${dependency ? `${dependency.package} ${dependency.version} · ` : ""}${endpoint.table}/${endpoint.key}`, "identifier"),
    recordDetails(endpoint, row, openGraphReference),
    recordOutput(endpoint, row),
  );
}

function recordDetails(endpoint, row, open) {
  const panel = element("section", undefined, "record-details");
  panel.append(element("h4", "Record details"));
  const list = element("dl");
  const id = endpointId(endpoint);
  const incoming = (recordGraph.incoming.get(id) ?? []).map(({source, relation}) => ({peer: source, relation}));
  const outgoing = (recordGraph.outgoing.get(id) ?? []).map(({target, relation}) => ({peer: target, relation}));
  const displayed = new Set();
  if (endpoint.table === "functions") {
    const {canonicalBody, ...fields} = row;
    const values = recordData(endpoint, fields);
    for (const [name, raw] of Object.entries(fields)) {
      const field = element("dd");
      const matches = outgoing.filter(({peer}) => peer.key === raw && endpointId(peer) !== id);
      const value = values[name];
      if (matches.length === 1) {
        const entry = matches[0];
        field.append(recordLink(entry, open, typeof value === "string" ? value : undefined));
        displayed.add(entry);
      }
      if (matches.length !== 1 || typeof value !== "string") {
        field.append(element("code", jsonText(value)));
      }
      list.append(element("dt", name), field);
    }
  }
  if (inspection.record_graph_error) {
    panel.append(element("p", `References unavailable: ${inspection.record_graph_error}`, "empty"));
  } else {
    const remaining = outgoing.filter((entry) => !displayed.has(entry));
    if (remaining.length || !outgoing.length) {
      appendReferenceRow(list, "References", remaining, open);
    }
    appendReferenceRow(list, "Referenced by", incoming, open);
  }
  panel.append(list);
  return panel;
}

function recordLink({peer, relation}, open, label) {
  const name = label ?? graphRecordLabel(peer);
  const text = label === undefined && name === peer.key && name.length > 32
    ? name.slice(0, 28) + "…" : name;
  const control = button(text, () => open(peer), "graph-link");
  control.title = peer.key;
  control.append(element("small", relation));
  return control;
}

function appendReferenceRow(list, label, entries, open) {
  const field = element("dd");
  list.append(element("dt", `${label} (${entries.length})`), field);
  if (!entries.length) {
    field.append(element("p", "None", "empty"));
    return;
  }
  const groups = new Map();
  for (const entry of entries) {
    const {peer} = entry;
    const owner = graphRecord(peer).dependency;
    const group = owner ? `${peer.table} · ${owner.package}` : peer.table;
    if (!groups.has(group)) groups.set(group, []);
    groups.get(group).push(entry);
  }
  field.classList.add("reference-groups");
  for (const [group, peers] of groups) {
    const details = element("details");
    details.open = true;
    details.append(element("summary", `${group} (${peers.length})`));
    for (const entry of peers) details.append(recordLink(entry, open));
    field.append(details);
  }
}

function openGraphReference(peer) {
  const {dependency} = graphRecord(peer);
  showTab("record-graph");
  focusGraphTable(dependency ? dependencyTable : peer.table, peer);
  byId("graph-record-rows").querySelector('[aria-current="true"]')?.focus();
}

function openContentsReference(peer) {
  if (graphRecord(peer).dependency) {
    openGraphReference(peer);
    return;
  }
  tableSelect.value = peer.table;
  recordFilter.value = "";
  selectedKey = peer.key;
  renderRows();
  byId("rows").querySelector('[aria-current="true"]')?.focus();
}

form.addEventListener("submit", (event) => {
  event.preventDefault();
  loadInspection();
});
source.addEventListener("change", showSource);
token.addEventListener("input", () => token.removeAttribute("aria-invalid"));
snapshot.addEventListener("change", showSource);
prettify.addEventListener("change", () => {
  if (!inspection) return;
  const contents = selectedKey === undefined || !tableSelect.value
    ? null : {table: tableSelect.value, key: selectedKey};
  for (const [id, endpoint, open] of [
    ["record-body", contents, openContentsReference],
    ["graph-record-detail", recordGraph.selected, openGraphReference],
  ]) {
    if (!endpoint) continue;
    const {row} = graphRecord(endpoint);
    if (endpoint.table === "functions") {
      byId(id).querySelector(".record-details").replaceWith(recordDetails(endpoint, row, open));
    } else {
      byId(id).querySelector(".record-output").replaceWith(recordOutput(endpoint, row));
    }
  }
});
tableSelect.addEventListener("change", () => {
  recordFilter.value = "";
  selectedKey = undefined;
  renderRows();
});
recordFilter.addEventListener("input", renderRows);
nodeSelect.addEventListener("change", renderGraphFocus);
callExpand.addEventListener("change", renderGraphFocus);
for (const control of [callDepth, callLimit]) {
  control.addEventListener("input", () => {
    if (control.value && control.validity.valid) renderGraphFocus();
  });
  control.addEventListener("change", () => {
    if (!control.value || !control.validity.valid) renderGraphFocus();
  });
}
byId("all-calls").addEventListener("toggle", (event) => {
  if (inspection && event.target.open) renderCallTable();
});
byId("records-tab").addEventListener("click", () => showTab("records"));
byId("graph-tab").addEventListener("click", () => showTab("graph"));
byId("record-graph-tab").addEventListener("click", () => showTab("record-graph"));
byId("record-graph-table").addEventListener("change", (event) => focusGraphTable(event.target.value));
byId("graph-record-filter").addEventListener("input", renderGraphRows);
showSource();
