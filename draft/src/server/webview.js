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

async function requestInspection(input) {
  const response = await fetch("spg/api", {
    method: "POST",
    headers: {
      "Authorization": "Bearer " + token.value,
      "Content-Type": "application/json",
    },
    body: JSON.stringify(input),
    credentials: "omit",
    cache: "no-store",
  });
  const body = await response.text();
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
  busy = true;
  showSource();
  const id = (source.value === "snapshot_id" ? snapshot.value : workspace.value).trim();
  const input = {[source.value]: id};
  const loadingCatalog = source.value === "snapshot_id" && !catalogLoaded;
  for (const control of [token, source, workspace]) control.disabled = true;
  status(loadingCatalog ? "Loading package snapshots…" : "Loading SPG…");
  try {
    if (loadingCatalog) {
      const {packages} = await requestInspection({});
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
      inspection = await requestInspection({...input, include_record_graph: true});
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
}

function focusNode(id) {
  nodeSelect.value = id;
  renderGraphFocus();
  nodeSelect.focus();
}

function graphNode(id, isFocused = false) {
  const node = element("div", undefined, "graph-node");
  const label = nodeLabel(id);
  const info = nodes.get(id);
  if (isFocused) {
    node.append(element("strong", label));
  } else {
    node.append(button(label, () => focusNode(id), "graph-link"));
  }
  if (info?.package) node.append(element("p", info.package, "empty"));
  if (isFocused) node.append(element("p", id, "identifier"));
  return node;
}

function graphColumn(heading, ids) {
  const column = element("section", undefined, "graph-column");
  column.append(element("h3", heading));
  for (const id of new Set(ids)) column.append(graphNode(id));
  if (!ids.length) column.append(element("p", "None", "empty"));
  return column;
}

function graphArrow() {
  const arrow = element("span", "→", "graph-arrow");
  arrow.setAttribute("aria-hidden", "true");
  return arrow;
}

function renderGraphFocus() {
  const detail = byId("graph-detail");
  detail.replaceChildren();
  nodeSelect.disabled = !nodes.size;
  const id = nodeSelect.value;
  if (!id) {
    detail.append(element("p", "This package has no functions.", "empty"));
    return;
  }
  const flow = element("div", undefined, "graph-flow");
  const focus = element("section", undefined, "graph-column graph-focus");
  focus.append(element("h3", "Selected function"), graphNode(id, true));
  if (Object.hasOwn(inspection.tables.functions ?? {}, id)) {
    focus.append(button("Open function record", () => {
      tableSelect.value = "functions";
      recordFilter.value = "";
      selectedKey = id;
      renderRows();
      showTab("records");
      byId("rows").querySelector('[aria-current="true"]')?.focus();
    }, "graph-link"));
  }
  const calls = inspection.call_graph.edges;
  flow.append(
    graphColumn("Called by", calls.filter((edge) => edge.callee === id).map((edge) => edge.caller)),
    graphArrow(),
    focus,
    graphArrow(),
    graphColumn("Calls", calls.filter((edge) => edge.caller === id).map((edge) => edge.callee)),
  );
  detail.append(flow);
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
byId("all-calls").addEventListener("toggle", (event) => {
  if (inspection && event.target.open) renderCallTable();
});
byId("records-tab").addEventListener("click", () => showTab("records"));
byId("graph-tab").addEventListener("click", () => showTab("graph"));
byId("record-graph-tab").addEventListener("click", () => showTab("record-graph"));
byId("record-graph-table").addEventListener("change", (event) => focusGraphTable(event.target.value));
byId("graph-record-filter").addEventListener("input", renderGraphRows);
showSource();
