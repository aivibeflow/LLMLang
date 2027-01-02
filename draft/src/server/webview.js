"use strict";

const byId = (id) => document.getElementById(id);
const form = byId("inspection-form");
const token = byId("token");
const source = byId("source");
const publication = byId("publication");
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
const callRouting = byId("call-routing");
const viewStorageKey = "llmlang.spg.view.v1";
const resultTabs = ["record-graph", "records", "graph"];

let catalogLoaded = false;
let busy = false;
let inspection;
let shownSelection;
let selectedKey;
let nodes = new Map();
let recordGraph;
let activeTab = "record-graph";
let callZoom = 1;
let fitCallGraph = false;
let savedView = readSavedView();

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

function readSavedView() {
  try {
    const view = JSON.parse(sessionStorage.getItem(viewStorageKey));
    if (["workspace_id", "package_name", "snapshot_id"].includes(view?.source) &&
        typeof view.id === "string" && view.id.trim()) return view;
  } catch {
    // The inspector remains usable if tab storage is unavailable.
  }
}

function saveView() {
  if (!shownSelection || results.hidden) return;
  const [scope] = Object.keys(shownSelection);
  try {
    sessionStorage.setItem(viewStorageKey, JSON.stringify({
      source: scope,
      id: shownSelection[scope],
      tab: activeTab,
      prettify: prettify.checked,
      table: tableSelect.value,
      key: selectedKey,
      graphTable: byId("record-graph-table").value,
      graphRecord: recordGraph?.selected,
      callFocus: nodeSelect.value,
      callRouting: callRouting.value,
    }));
  } catch {
    // The current view still works when storage is full or disabled.
  }
}

function status(message, isError = false) {
  byId("status").textContent = message;
  byId("status").classList.toggle("error", isError);
}

function showSource() {
  const published = source.value === "published";
  byId("publication-label").hidden = !published;
  byId("workspace-label").hidden = published;
  publication.disabled = busy || !catalogLoaded;
  workspace.required = !published;
  submit.textContent = published && !catalogLoaded ? "Load packages" : "Inspect";
  submit.disabled = busy || (published && catalogLoaded && !publication.value);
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
  const source = typeof canonicalBody === "string" ? canonicalBody : canonicalBody?.source;
  if (typeof source === "string" && source.length) {
    const code = element("pre");
    code.append(element("code", source));
    body.append(code);
  } else if (canonicalBody?.foreign) {
    body.append(element("pre", jsonText(canonicalBody.foreign)));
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
  const published = source.value === "published";
  const loadingCatalog = published && !catalogLoaded;
  for (const control of [token, source, workspace]) control.disabled = true;
  status(loadingCatalog ? "Loading packages…" : "Loading SPG…");
  try {
    if (loadingCatalog) {
      const {packages} = await requestInspection({}, bearer);
      const choices = packages.map((entry) => {
        // A name can itself look like a historical digest. Keep both
        // selectors distinct in the dropdown and in saved views.
        const historical = entry.snapshot_id !== undefined;
        const scope = historical ? "snapshot_id" : "package_name";
        const id = historical ? entry.snapshot_id : entry.name;
        const detail = historical ? `snapshot ${id.slice(0, 12)}` : "current";
        return option(`${entry.name}${entry.version ? ` ${entry.version}` : ""} · ${detail}`, `${scope}:${id}`);
      });
      if (!choices.length) {
        status("No published packages. Enter a workspace ID to inspect a workspace.");
        return;
      }
      publication.replaceChildren(option("Select a package", ""), ...choices);
      catalogLoaded = true;
      if (savedView) publication.value = `${savedView.source}:${savedView.id}`;
      if (!publication.value) {
        status("Select a package to inspect.");
        return;
      }
      status("Loading SPG…");
    }
    const [scope, id] = published
      ? publication.value.split(":", 2)
      : ["workspace_id", workspace.value.trim()];
    const input = {[scope]: id};
    const restored = savedView?.source === scope && savedView.id === id ? savedView : undefined;
    inspection = await requestInspection({...input, include_record_graph: true}, bearer);
    shownSelection = input;
    renderInspection(restored);
    showTab(resultTabs.includes(restored?.tab) ? restored.tab : activeTab);
    savedView = undefined;
    saveView();
    status("");
  } catch (error) {
    status(error.message, true);
  } finally {
    busy = false;
    for (const control of [token, source, workspace]) control.disabled = false;
    showSource();
  }
}

function renderInspection(restored) {
  const previousTable = restored?.table ?? tableSelect.value;
  const previousNode = restored?.callFocus ?? nodeSelect.value;
  if (restored) {
    prettify.checked = restored.prettify === true;
    selectedKey = restored.key;
    recordFilter.value = "";
    if (restored.callRouting === "straight" || restored.callRouting === "orthogonal") {
      callRouting.value = restored.callRouting;
    }
  }
  nodes = new Map(inspection.call_graph.nodes.map((node) => [node.id, node]));
  byId("package-heading").textContent = inspection.name;
  const version = byId("binding-version");
  version.textContent = inspection.version ? `Binding version ${inspection.version}` : "";
  version.hidden = !inspection.version;
  byId("package-selection").textContent = shownSelection.workspace_id
    ? `Workspace ${shownSelection.workspace_id}${inspection.revision == null ? "" : ` · revision ${inspection.revision}`}`
    : shownSelection.package_name
      ? `VersionHash ${inspection.version_hash}`
      : `Snapshot ${shownSelection.snapshot_id}`;
  tableSelect.replaceChildren(option("Manifest", ""));
  for (const [table, rows] of Object.entries(inspection.tables)) {
    tableSelect.append(option(`${table} (${Object.keys(rows).length})`, table));
  }
  renderRecordGraph(restored);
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
  byId("graph-summary").textContent = `${nodeCount} ${nodeCount === 1 ? "function" : "functions"} · ${edgeCount} ${edgeCount === 1 ? "call" : "calls"} with stored obligations`;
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
  for (const name of resultTabs) {
    byId(name).hidden = name !== activeTab;
    byId(name + "-tab").setAttribute("aria-pressed", String(name === activeTab));
  }
  if (tab === "graph") refreshCallZoom();
}

function focusNode(id) {
  nodeSelect.value = id;
  renderGraphFocus();
  nodeSelect.focus();
}

const callNodeWidth = 208;
const callNodeHeight = 66;
const callNodeGap = 24;
const callLabelWidth = 176;
const callPortGap = 8;
const callTrackGap = 12;
const callZoomStep = 1.25;
const maxCallZoom = 4;

function centerCallDiagram(diagram) {
  const box = diagram.querySelector(".call-node.selected rect");
  const view = diagram.querySelector("svg").viewBox.baseVal;
  const x = (box.x.baseVal.value - view.x + box.width.baseVal.value / 2) * callZoom;
  const y = (box.y.baseVal.value - view.y + callNodeHeight / 2) * callZoom;
  diagram.scrollLeft = x - diagram.clientWidth / 2;
  diagram.scrollTop = y - diagram.clientHeight / 2;
}

function fitCallScale(diagram, view) {
  return Math.min(Math.max(1, diagram.clientWidth - 16) / view.width,
    Math.max(1, diagram.clientHeight - 16) / view.height, maxCallZoom);
}

function scaleCallSvg(svg) {
  const view = svg.viewBox.baseVal;
  svg.setAttribute("width", view.width * callZoom);
  svg.setAttribute("height", view.height * callZoom);
  byId("call-zoom-level").value = `${Number((callZoom * 100).toFixed(callZoom < .1 ? 2 : 0))}%`;
}

function refreshCallZoom() {
  const diagram = byId("call-diagram");
  if (!diagram?.clientWidth) return;
  const svg = diagram.querySelector("svg");
  if (fitCallGraph) callZoom = fitCallScale(diagram, svg.viewBox.baseVal);
  scaleCallSvg(svg);
  centerCallDiagram(diagram);
}

function callViewport(diagram) {
  const bounds = diagram.getBoundingClientRect();
  return {left: bounds.left + diagram.clientLeft, top: bounds.top + diagram.clientTop,
    width: diagram.clientWidth, height: diagram.clientHeight};
}

function zoomCallAt(requested, pointer, destination) {
  const diagram = byId("call-diagram");
  if (!diagram?.clientWidth || !Number.isFinite(requested)) return;
  const svg = diagram.querySelector("svg");
  const before = svg.getBoundingClientRect();
  const viewport = callViewport(diagram);
  const x = pointer?.x ?? viewport.left + viewport.width / 2;
  const y = pointer?.y ?? viewport.top + viewport.height / 2;
  const anchorX = (x - before.left) / before.width;
  const anchorY = (y - before.top) / before.height;
  fitCallGraph = false;
  const minimum = Math.min(.125, fitCallScale(diagram, svg.viewBox.baseVal));
  callZoom = Math.max(minimum, Math.min(maxCallZoom, requested));
  scaleCallSvg(svg);
  const after = svg.getBoundingClientRect();
  diagram.scrollLeft += after.left + anchorX * after.width - (destination?.x ?? x);
  diagram.scrollTop += after.top + anchorY * after.height - (destination?.y ?? y);
}

function setCallMagnifier(active) {
  byId("call-magnifier").setAttribute("aria-pressed", String(active));
  byId("call-diagram")?.classList.toggle("magnifying", active);
}

function bindCallSelection(diagram) {
  const svg = diagram.querySelector("svg");
  let selection;

  function pointInGraph(event) {
    const clip = callViewport(diagram);
    const chart = svg.getBoundingClientRect();
    return {
      x: Math.min(chart.right, clip.left + clip.width, Math.max(chart.left, clip.left, event.clientX)),
      y: Math.min(chart.bottom, clip.top + clip.height, Math.max(chart.top, clip.top, event.clientY)),
    };
  }

  function cancel() {
    if (!selection) return;
    const {id, frame} = selection;
    selection = undefined;
    frame.remove();
    if (diagram.hasPointerCapture(id)) diagram.releasePointerCapture(id);
  }

  diagram.addEventListener("pointerdown", (event) => {
    if (selection || event.button !== 0 || !diagram.classList.contains("magnifying") ||
        !event.target.closest("svg")) return;
    event.preventDefault();
    diagram.focus({preventScroll: true});
    const frame = svgElement("rect", {class: "call-zoom-selection", "aria-hidden": "true"});
    selection = {id: event.pointerId, start: pointInGraph(event), frame};
    svg.append(frame);
    diagram.setPointerCapture(event.pointerId);
  });
  diagram.addEventListener("pointermove", (event) => {
    if (selection?.id !== event.pointerId) return;
    const {start, frame} = selection;
    const end = pointInGraph(event);
    const chart = svg.getBoundingClientRect();
    const view = svg.viewBox.baseVal;
    const scaleX = view.width / chart.width;
    const scaleY = view.height / chart.height;
    frame.setAttribute("x", view.x + (Math.min(start.x, end.x) - chart.left) * scaleX);
    frame.setAttribute("y", view.y + (Math.min(start.y, end.y) - chart.top) * scaleY);
    frame.setAttribute("width", Math.abs(start.x - end.x) * scaleX);
    frame.setAttribute("height", Math.abs(start.y - end.y) * scaleY);
  });
  diagram.addEventListener("pointerup", (event) => {
    if (selection?.id !== event.pointerId) return;
    const {start} = selection;
    const end = pointInGraph(event);
    cancel();
    const width = Math.abs(start.x - end.x);
    const height = Math.abs(start.y - end.y);
    if (width >= 8 && height >= 8) {
      const clip = callViewport(diagram);
      const scale = Math.min((clip.width - 16) / width, (clip.height - 16) / height);
      zoomCallAt(callZoom * scale, {x: (start.x + end.x) / 2, y: (start.y + end.y) / 2},
        {x: clip.left + clip.width / 2, y: clip.top + clip.height / 2});
    } else if (width < 8 && height < 8) {
      zoomCallAt(callZoom * (event.altKey ? 1 / callZoomStep : callZoomStep), start);
    }
  });
  for (const type of ["pointercancel", "lostpointercapture"]) {
    diagram.addEventListener(type, (event) => {
      if (selection?.id === event.pointerId) cancel();
    });
  }
  diagram.addEventListener("click", (event) => {
    if (!diagram.classList.contains("magnifying")) return;
    event.preventDefault();
    event.stopPropagation();
  }, {capture: true});
  return cancel;
}

function bindCallGestures(diagram) {
  const cancelSelection = bindCallSelection(diagram);
  let gesture;
  const point = (event) => Number.isFinite(event.clientX) && Number.isFinite(event.clientY)
    ? {x: event.clientX, y: event.clientY} : undefined;
  diagram.addEventListener("wheel", (event) => {
    // Chromium and Firefox send a modified wheel event for a trackpad pinch.
    if (!event.ctrlKey && !event.metaKey) return;
    event.preventDefault();
    if (gesture) return;
    cancelSelection();
    const units = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? diagram.clientHeight : 1;
    const delta = Math.max(-100, Math.min(100, event.deltaY * units));
    zoomCallAt(callZoom * Math.exp(-delta / 100), point(event));
  }, {passive: false});
  // WebKit can deliver scale relative to the start of a native pinch.
  diagram.addEventListener("gesturestart", (event) => {
    event.preventDefault();
    cancelSelection();
    gesture = {scale: callZoom, anchor: point(event)};
  }, {passive: false});
  diagram.addEventListener("gesturechange", (event) => {
    if (!gesture) return;
    event.preventDefault();
    if (event.scale > 0) zoomCallAt(gesture.scale * event.scale, gesture.anchor);
  }, {passive: false});
  diagram.addEventListener("gestureend", (event) => {
    event.preventDefault();
    gesture = undefined;
  }, {passive: false});
  diagram.addEventListener("keydown", (event) => {
    if (event.altKey || event.ctrlKey || event.metaKey) return;
    if (event.key === "+" || event.key === "=" || event.key === "-") {
      event.preventDefault();
      zoomCallAt(callZoom * (event.key === "-" ? 1 / callZoomStep : callZoomStep));
    } else if (event.key === "Escape") {
      cancelSelection();
      setCallMagnifier(false);
    } else if (event.key === "0") {
      event.preventDefault();
      resetCallZoom();
    }
  });
}

function resetCallZoom() {
  fitCallGraph = false;
  callZoom = 1;
  refreshCallZoom();
}

function callDiagramNode(id, x, y, width, role) {
  const label = nodeLabel(id);
  const {package: owner, package_level: level} = nodes.get(id) ?? {};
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
    svgElement("rect", {x: x - width / 2, y, width, height: callNodeHeight, rx: 8}),
  );
  for (const [index, line] of lines.entries()) {
    node.append(svgElement("text", {
      x, y: y + (lines.length === 1 ? 29 : 23 + index * 16), class: "call-node-label",
    }, line));
  }
  if (owner) {
    const caption = level === undefined ? owner : `${owner} · level ${level}`;
    node.append(svgElement("text", {x, y: y + 55, class: "call-node-package"}, caption));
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

function callRows(points) {
  const bands = new Map();
  for (const point of points) {
    const packageLevel = nodes.get(point.id)?.package_level ?? 0;
    if (!bands.has(packageLevel)) bands.set(packageLevel, new Map());
    const rows = bands.get(packageLevel);
    if (!rows.has(point.level)) rows.set(point.level, []);
    rows.get(point.level).push(point);
  }
  return Array.from(bands).sort(([a], [b]) => b - a).flatMap(([packageLevel, rows]) =>
    Array.from(rows).sort(([a], [b]) => a - b).map(([depth, points], index) => {
      points.sort((a, b) => (nodes.get(a.id)?.package ?? "").localeCompare(nodes.get(b.id)?.package ?? "")
        || nodeLabel(a.id).localeCompare(nodeLabel(b.id)));
      return {packageLevel, startsBand: index === 0, depth, points};
    }),
  );
}

function placeCallNodes(rows, links) {
  const positions = new Map();
  let widest = 0;
  for (const [rank, row] of rows.entries()) {
    widest = Math.max(widest, row.points.length);
    for (const point of row.points) {
      positions.set(point, {x: 0, rank, top: [], bottom: [], neighbors: []});
    }
  }

  let nodeWidth = callNodeWidth;
  const routes = links.map((link) => {
    const source = positions.get(link.from);
    const target = positions.get(link.to);
    const fromSide = source.rank <= target.rank ? "bottom" : "top";
    const toSide = source.rank >= target.rank ? "bottom" : "top";
    const start = {node: source, peer: target, side: fromSide};
    const end = {node: target, peer: source, side: toSide};
    source.neighbors.push(target);
    target.neighbors.push(source);
    source[fromSide].push(start);
    target[toSide].push(end);
    nodeWidth = Math.max(nodeWidth, (Math.max(source[fromSide].length, target[toSide].length) + 3) * callPortGap);
    return {...link, start, end};
  });

  const spacing = nodeWidth + callNodeGap;
  const width = Math.max(620, callLabelWidth + widest * spacing + callNodeGap);
  const center = (width + callLabelWidth) / 2;
  const snap = (x) => Math.round(x / callPortGap) * callPortGap;
  for (const row of rows) {
    const start = snap(center - (row.points.length - 1) * spacing / 2);
    row.points.forEach((point, index) => { positions.get(point).x = start + index * spacing; });
  }

  // Move nodes toward connected rows while retaining the package and depth ranks.
  for (const direction of [1, -1]) {
    const sweep = direction > 0 ? rows : rows.slice().reverse();
    for (const row of sweep) {
      const preferred = new Map();
      for (const point of row.points) {
        const node = positions.get(point);
        const neighbors = node.neighbors.filter((peer) => (node.rank - peer.rank) * direction > 0);
        if (neighbors.length) {
          preferred.set(point, neighbors.reduce((sum, peer) => sum + peer.x, 0) / neighbors.length);
        }
      }
      if (!preferred.size) continue;
      row.points.sort((a, b) => (preferred.get(a) ?? positions.get(a).x) - (preferred.get(b) ?? positions.get(b).x));
      let start = 0;
      for (const [index, point] of row.points.entries()) {
        start += (preferred.get(point) ?? positions.get(point).x) - index * spacing;
      }
      const minX = Math.ceil((callLabelWidth + nodeWidth / 2) / callPortGap) * callPortGap;
      const maxX = Math.floor((width - callNodeGap - nodeWidth / 2 -
        (row.points.length - 1) * spacing) / callPortGap) * callPortGap;
      start = Math.max(minX, Math.min(maxX, snap(start / row.points.length)));
      row.points.forEach((point, index) => { positions.get(point).x = start + index * spacing; });
    }
  }
  return {positions, routes, width, nodeWidth};
}

function reserveCallTrack(tracks, min, max, clearance) {
  let index = tracks.findIndex((ranges) => ranges.every(([low, high]) =>
    max + clearance < low || min > high + clearance));
  if (index === -1) {
    index = tracks.length;
    tracks.push([]);
  }
  tracks[index].push([min, max]);
  return index;
}

function nearestCallColumn(minX, maxX, preferred, blocked) {
  let first = Math.ceil(minX / callPortGap) * callPortGap;
  const last = Math.floor(maxX / callPortGap) * callPortGap;
  const preferredColumn = Math.round(preferred / callPortGap) * callPortGap;
  let best;
  blocked.push([last + callPortGap, last + callPortGap]);
  for (const [left, right] of blocked.sort(([a], [b]) => a - b)) {
    if (first > last) break;
    if (right < first) continue;
    const end = Math.min(last, (Math.ceil(left / callPortGap) - 1) * callPortGap);
    if (first <= end) {
      const x = Math.max(first, Math.min(end, preferredColumn));
      if (best === undefined || Math.abs(x - preferred) < Math.abs(best - preferred)) best = x;
    }
    first = (Math.floor(right / callPortGap) + 1) * callPortGap;
  }
  return best;
}

function reserveVerticalCallColumn(start, end, [minX, maxX], rows, positions, nodeWidth, gaps, columns) {
  if (minX > maxX) return undefined;
  const low = Math.min(start.gap, end.gap);
  const high = Math.max(start.gap, end.gap);
  const blocked = rows.slice(low, high).flatMap((row) => row.points.flatMap((point) => {
    const x = positions.get(point).x;
    const radius = nodeWidth / 2 + 6;
    return x + radius < minX || x - radius > maxX ? [] : [[x - radius, x + radius]];
  }));
  for (let index = low; index <= high; index++) {
    for (const port of gaps[index].ports) {
      if (port !== start && port !== end && port.x + 5 >= minX && port.x - 5 <= maxX) {
        blocked.push([port.x - 5, port.x + 5]);
      }
    }
  }
  const preferred = (start.x + end.x) / 2;
  for (const [x, spans] of columns) {
    if (x >= minX && x <= maxX && spans.some(([first, last]) => low <= last && high >= first)) {
      blocked.push([x, x]);
    }
  }
  const best = nearestCallColumn(minX, maxX, preferred, blocked);
  if (best !== undefined) {
    if (!columns.has(best)) columns.set(best, []);
    columns.get(best).push([low, high]);
  }
  return best;
}

function routeCallEdges(rows, {positions, routes, width, nodeWidth}, straight) {
  const gaps = Array.from({length: rows.length + 1}, () => ({tracks: [], ports: [], y: 0}));
  for (const node of positions.values()) {
    for (const [ports, bottom] of [[node.top, false], [node.bottom, true]]) {
      ports.sort((a, b) => a.peer.x - b.peer.x || a.peer.rank - b.peer.rank);
      for (const [index, port] of ports.entries()) {
        // Offset facing ports so vertical leads in the same gap cannot overlap.
        port.x = node.x + (index - Math.floor(ports.length / 2)) * callPortGap + (bottom ? 2 : -2);
        port.gap = node.rank + Number(bottom);
        gaps[port.gap].ports.push(port);
      }
    }
  }

  const sides = [[], []];
  const verticalColumns = new Map();
  const reserveColumn = (start, end, bounds) =>
    reserveVerticalCallColumn(start, end, bounds, rows, positions, nodeWidth, gaps, verticalColumns);
  const slot = (port, toX) => reserveCallTrack(gaps[port.gap].tracks,
    Math.min(port.x, toX), Math.max(port.x, toX), 8);
  if (!straight) {
    // Reserve straight vertical links before routing links that need bends.
    for (const route of routes) {
      const {start, end} = route;
      if (start.node.rank === end.node.rank) continue;
      const min = Math.max(start.node.x, end.node.x) - nodeWidth / 2 + 12;
      const max = Math.min(start.node.x, end.node.x) + nodeWidth / 2 - 12;
      route.vertical = reserveColumn(start, end, [min, max]);
    }
  }
  for (const route of routes) {
    const {start, end} = route;
    if (straight && start.node !== end.node) continue;
    if (route.vertical !== undefined) continue;
    if (start.gap === end.gap) {
      start.track = end.track = slot(start, end.x);
      continue;
    }
    route.trunk = reserveColumn(start, end, [callLabelWidth, width - callPortGap]);
    if (route.trunk === undefined) {
      // Use an outer channel only when no column through the intervening rows is free.
      const side = start.x + end.x < width ? 0 : 1;
      const track = reserveCallTrack(sides[side], Math.min(start.gap, end.gap),
        Math.max(start.gap, end.gap), 0);
      const offset = 18 + track * callTrackGap;
      route.trunk = side === 0 ? -offset : width + offset;
    }
    start.track = slot(start, route.trunk);
    end.track = slot(end, route.trunk);
  }

  let height = 0;
  for (const [index, gap] of gaps.entries()) {
    gap.y = height + callTrackGap;
    height += callTrackGap * (gap.tracks.length + 1);
    if (index < rows.length) {
      rows[index].y = height + 10;
      height += callNodeHeight + 20;
    }
  }
  const left = sides[0].length ? 24 + sides[0].length * callTrackGap : 0;
  const right = sides[1].length ? 24 + sides[1].length * callTrackGap : 0;
  return {gaps, height, left, right};
}

function callDiagram({points, links}, straight) {
  const rows = callRows(points);
  const layout = placeCallNodes(rows, links);
  const {positions, routes, width, nodeWidth} = layout;
  const {gaps, height, left, right} = routeCallEdges(rows, layout, straight);
  const totalWidth = left + width + right;
  const svg = svgElement("svg", {
    width: totalWidth, height, viewBox: `${-left} 0 ${totalWidth} ${height}`,
    role: "group", "aria-label": "Directed call graph",
  });
  const marker = svgElement("marker", {
    id: "call-diagram-arrow", viewBox: "0 0 10 10", refX: 10, refY: 5,
    markerWidth: 8, markerHeight: 8, markerUnits: "userSpaceOnUse", orient: "auto",
  });
  marker.append(svgElement("path", {d: "M 0 0 L 10 5 L 0 10 z", fill: "context-stroke"}));
  const defs = svgElement("defs", {});
  defs.append(marker);
  svg.append(defs);

  const edges = svgElement("g", {class: "call-diagram-edges"});
  const incident = new Map(points.map((point) => [point, new Set()]));
  const portY = (port) => rows[port.node.rank].y + (port.side === "bottom" ? callNodeHeight : 0);
  const trackY = (port) => gaps[port.gap].y + port.track * callTrackGap;
  for (const {from, to, count, start, end, trunk, vertical} of routes) {
    let d;
    if (straight && start.node.rank !== end.node.rank) {
      d = `M ${start.x} ${portY(start)} L ${end.x} ${portY(end)}`;
    } else if (straight && start.node !== end.node) {
      const side = Math.sign(end.node.x - start.node.x) * nodeWidth / 2;
      const y = rows[start.node.rank].y + callNodeHeight / 2;
      d = `M ${start.node.x + side} ${y} L ${end.node.x - side} ${y}`;
    } else if (vertical !== undefined) {
      d = `M ${vertical} ${portY(start)} V ${portY(end)}`;
    } else {
      const middle = trunk === undefined ? "" : ` H ${trunk} V ${trackY(end)}`;
      d = `M ${start.x} ${portY(start)} V ${trackY(start)}${middle} H ${end.x} V ${portY(end)}`;
    }
    const edge = svgElement("g", {class: "call-edge"});
    edge.append(
      svgElement("title", {}, `${nodeLabel(from.id)} → ${nodeLabel(to.id)} · ${count} recorded ${count === 1 ? "relation" : "relations"}`),
      svgElement("path", {d, class: "call-edge-halo", "aria-hidden": "true"}),
      svgElement("path", {d, class: "call-edge-line", "marker-end": "url(#call-diagram-arrow)"}),
    );
    incident.get(from).add(edge);
    incident.get(to).add(edge);
    edges.append(edge);
  }
  svg.append(edges);

  let hovered;
  let focused;
  let previous;
  function highlightCalls() {
    const active = hovered ?? focused;
    if (previous === active) return;
    for (const edge of incident.get(previous) ?? []) edge.classList.remove("connected");
    for (const edge of incident.get(active) ?? []) edge.classList.add("connected");
    previous = active;
  }

  let band;
  for (const {packageLevel, startsBand, depth, points: row, y} of rows) {
    if (startsBand) {
      band = svgElement("g", {"aria-label": `Package level ${packageLevel}`, role: "group"});
      band.append(svgElement("text", {x: 20, y: y + 19, class: "call-package-level"}, `Package level ${packageLevel}`));
      svg.append(band);
    }
    const role = depth < 0 ? "Caller" : depth > 0 ? "Callee" : "Selected function";
    const heading = depth ? `${role}s · depth ${Math.abs(depth)} (${row.length})` : role;
    band.append(svgElement("text", {x: 20, y: y + (startsBand ? 39 : 23), class: "call-tier-title"}, heading));
    for (const point of row) {
      const node = callDiagramNode(point.id, positions.get(point).x, y, nodeWidth, role);
      node.addEventListener("pointerenter", () => {
        hovered = point;
        highlightCalls();
      });
      node.addEventListener("pointerleave", () => {
        if (hovered === point) hovered = undefined;
        highlightCalls();
      });
      node.addEventListener("focus", () => {
        focused = point;
        highlightCalls();
      });
      node.addEventListener("blur", () => {
        if (focused === point) focused = undefined;
        highlightCalls();
      });
      band.append(node);
    }
  }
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
  byId("call-zoom-tools").hidden = !id;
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
  const stage = element("div", undefined, "call-diagram-stage");
  stage.append(callDiagram(graph, callRouting.value === "straight"));
  flow.append(stage);
  flow.classList.toggle("magnifying", byId("call-magnifier").getAttribute("aria-pressed") === "true");
  bindCallGestures(flow);
  const focus = element("div", undefined, "call-selected");
  focus.append(
    element("p", id, "identifier"),
    button("Open function record", () => {
      const endpoint = {table: "functions", key: id};
      if (!graphRecord(endpoint).dependency) showTab("records");
      openContentsReference(endpoint);
    }, "table-reference"),
  );
  detail.append(flow, focus);
  refreshCallZoom();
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

function renderRecordGraph(restored) {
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
  const table = tables.has(restored?.graphTable) ? restored.graphTable : "";
  focusGraphTable(table, restored?.graphRecord);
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
publication.addEventListener("change", showSource);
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
callRouting.addEventListener("change", renderGraphFocus);
byId("call-zoom-in").addEventListener("click", () => zoomCallAt(callZoom * callZoomStep));
byId("call-zoom-out").addEventListener("click", () => zoomCallAt(callZoom / callZoomStep));
byId("call-magnifier").addEventListener("click", (event) => {
  setCallMagnifier(event.currentTarget.getAttribute("aria-pressed") !== "true");
});
byId("call-zoom-fit").addEventListener("click", () => {
  fitCallGraph = true;
  refreshCallZoom();
});
byId("call-zoom-reset").addEventListener("click", resetCallZoom);
window.addEventListener("resize", () => {
  if (fitCallGraph) refreshCallZoom();
});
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
window.addEventListener("pagehide", saveView);
if (savedView) {
  source.value = savedView.source === "workspace_id" ? "workspace_id" : "published";
  if (savedView.source === "workspace_id") workspace.value = savedView.id;
}
showSource();
if (savedView) loadInspection();
