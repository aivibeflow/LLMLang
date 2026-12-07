"use strict";

const byId = (id) => document.getElementById(id);
const form = byId("inspection-form");
const token = byId("token");
const source = byId("source");
const snapshot = byId("snapshot");
const workspace = byId("workspace");
const mode = byId("mode");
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

function pre(value, isText = false) {
  return element("pre", isText ? value : jsonText(value));
}

function selection() {
  const id = (source.value === "snapshot_id" ? snapshot.value : workspace.value).trim();
  return {[source.value]: id, mode: mode.value};
}

async function loadInspection() {
  if (busy) return;
  busy = true;
  showSource();
  const input = selection();
  const loadingCatalog = source.value === "snapshot_id" && !catalogLoaded;
  for (const control of [token, source, workspace, mode]) control.disabled = true;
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
      inspection = await requestInspection(input);
      shownSelection = input;
      renderInspection();
      status("");
    }
  } catch (error) {
    status(error.message, true);
  } finally {
    busy = false;
    for (const control of [token, source, workspace, mode]) control.disabled = false;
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
  if (shownSelection.mode === "inline" && table === "functions") {
    renderInlineFunction(body, row);
  } else {
    body.append(pre(row));
  }
}

function renderInlineFunction(container, row) {
  const {function_signature: signature, provided_contract: contract, verifications, ...fields} = row;
  container.append(element("h4", "Signature"));
  const text = signature?.text ?? signature;
  container.append(text == null
    ? element("p", "No signature in this package.", "empty")
    : pre(text, typeof text === "string")
  );
  if (signature?.typed) {
    const details = element("details");
    details.append(element("summary", "Typed signature"), pre(signature.typed));
    container.append(details);
  }
  container.append(element("h4", "Provided contract"));
  container.append(contract
    ? pre(contract)
    : element("p", "No provided contract.", "empty")
  );
  container.append(element("h4", "Verification"));
  if (verifications?.length) {
    container.append(verificationTable(verifications));
  } else {
    container.append(element("p", "No recorded obligations.", "empty"));
  }
  const details = element("details");
  details.append(element("summary", "Function fields"), pre(fields));
  container.append(details);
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

function verificationTable(verifications) {
  const {wrapper, body} = dataTable(["Obligation", "Status", "Checked at", "Run ID", "Toolchain"]);
  for (const {obligation, runs} of verifications) {
    const reference = element("details");
    reference.append(
      element("summary", obligation.kind || "Obligation"),
      pre(obligation),
    );
    if (!runs.length) tableRow(body, [reference, "No run", "—", "—", "—"]);
    for (const [index, run] of runs.entries()) {
      tableRow(body, [
        index === 0 ? reference : "",
        run.status ?? "—",
        run.checked_at ?? "—",
        element("code", run.run_id ?? "—"),
        element("code", run.toolchain_digest ?? "—"),
      ]);
    }
  }
  return wrapper;
}

function showTab(tab) {
  for (const name of ["records", "graph"]) {
    byId(name).hidden = name !== tab;
    byId(name + "-tab").setAttribute("aria-pressed", String(name === tab));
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

form.addEventListener("submit", (event) => {
  event.preventDefault();
  loadInspection();
});
source.addEventListener("change", showSource);
snapshot.addEventListener("change", showSource);
mode.addEventListener("change", () => {
  const id = selection()[source.value];
  if (shownSelection?.[source.value] === id) loadInspection();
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
showSource();
