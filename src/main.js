// SFL Library Manager – Frontend (Vanilla JS, Tauri v2 mit withGlobalTauri)
const { invoke } = window.__TAURI__.core;
const dialog = window.__TAURI__.dialog;

const SEP = "\u001f";
const key = (m, f) => m + SEP + f;
const $ = (id) => document.getElementById(id);
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));

const state = {
  tree: null,
  attrs: [],
  excludedMfrs: new Set(),
  excludedFix: new Set(),
  expanded: new Set(),
  active: null, // {manufacturer, name}
  activeMode: 0,
  projectPath: null,
};

// ---------- Hilfen ----------
async function errorBox(e) {
  await dialog.message(String(e), { title: "Fehler", kind: "error" });
}
function fmtBytes(n) {
  return n > 1048576 ? (n / 1048576).toFixed(2) + " MB" : (n / 1024).toFixed(1) + " kB";
}
function exportOptions() {
  return {
    header_name: $("headerName").value,
    excluded_manufacturers: [...state.excludedMfrs],
    excluded_fixtures: [...state.excludedFix].map((k) => k.split(SEP)),
  };
}
function setTree(tree) {
  state.tree = tree;
  // Ausschlüsse für nicht mehr existierende Fixtures bereinigen
  const keys = new Set();
  for (const m of tree.manufacturers) for (const f of m.fixtures) keys.add(key(m.name, f.name));
  for (const k of [...state.excludedFix]) if (!keys.has(k)) state.excludedFix.delete(k);
  $("mfrList").innerHTML = tree.manufacturers.map((m) => `<option value="${esc(m.name)}">`).join("");
  $("baseInfo").textContent = tree.has_base
    ? `Basis: ${tree.source} (${tree.date}) – ${tree.base_path ?? ""}`
    : "Keine Basis-Library geladen";
  renderTree();
  scheduleStats();
}
function setAttrs(attrs) {
  state.attrs = attrs;
  $("attrList").innerHTML = attrs.filter((a) => a).map((a) => `<option value="${esc(a)}">`).join("");
}

// ---------- Auswahl ----------
function fixSelected(m, f) {
  return !state.excludedMfrs.has(m) && !state.excludedFix.has(key(m, f));
}
function mfrState(m) {
  if (state.excludedMfrs.has(m.name)) return "off";
  const anyOff = m.fixtures.some((f) => state.excludedFix.has(key(m.name, f.name)));
  return anyOff ? "mixed" : "on";
}
function toggleMfr(m) {
  const st = mfrState(m);
  for (const f of m.fixtures) state.excludedFix.delete(key(m.name, f.name));
  if (st === "off") state.excludedMfrs.delete(m.name);
  else state.excludedMfrs.add(m.name);
  renderTree();
  scheduleStats();
}
function toggleFix(m, f) {
  const k = key(m.name, f.name);
  if (state.excludedMfrs.has(m.name)) {
    // Hersteller war abgewählt → nur dieses Fixture aktivieren
    state.excludedMfrs.delete(m.name);
    for (const x of m.fixtures) if (x.name !== f.name) state.excludedFix.add(key(m.name, x.name));
  } else if (state.excludedFix.has(k)) {
    state.excludedFix.delete(k);
  } else {
    state.excludedFix.add(k);
    if (m.fixtures.every((x) => state.excludedFix.has(key(m.name, x.name)))) {
      for (const x of m.fixtures) state.excludedFix.delete(key(m.name, x.name));
      state.excludedMfrs.add(m.name);
    }
  }
  renderTree();
  scheduleStats();
}

// ---------- Baum ----------
function fixVisible(m, f, q, filter) {
  if (q && !(m.name.toLowerCase().includes(q) || f.name.toLowerCase().includes(q))) return false;
  const sel = fixSelected(m.name, f.name);
  if (filter === "selected" && !sel) return false;
  if (filter === "unselected" && sel) return false;
  if (filter === "extras" && f.origin === "base") return false;
  return true;
}
function renderTree() {
  const el = $("tree");
  const t = state.tree;
  if (!t || t.manufacturers.length === 0) {
    el.innerHTML = `<div class="empty">Noch keine Library geladen.<br>Lade die <b>LIBRARY.SFL</b> von Swisson als Basis<br>oder starte mit eigenen Fixtures.</div>`;
    return;
  }
  const q = $("search").value.trim().toLowerCase();
  const filter = $("filter").value;
  const parts = [];
  for (const m of t.manufacturers) {
    const vis = m.fixtures.filter((f) => fixVisible(m, f, q, filter));
    const mfrMatch = q && m.name.toLowerCase().includes(q);
    if (vis.length === 0 && !(mfrMatch && filter === "all")) continue;
    const st = mfrState(m);
    const open = state.expanded.has(m.name) || (q && !mfrMatch && vis.length > 0);
    const selCount = m.fixtures.filter((f) => fixSelected(m.name, f.name)).length;
    parts.push(`<div class="mfr ${st === "off" ? "excluded" : ""}" data-m="${esc(m.name)}">
      <div class="row">
        <span class="caret" data-act="caret">${open ? "▾" : "▸"}</span>
        <input type="checkbox" data-act="mfr" ${st !== "off" ? "checked" : ""} ${st === "mixed" ? 'data-mixed="1"' : ""}>
        <span class="name" data-act="caret">${esc(m.name)}</span>
        <span class="count">${selCount}/${m.fixtures.length}</span>
      </div>`);
    if (open) {
      for (const f of vis) {
        const sel = fixSelected(m.name, f.name);
        const act = state.active && state.active.manufacturer === m.name && state.active.name === f.name;
        let badges = "";
        if (f.origin === "gdtf") badges += `<span class="badge gdtf">GDTF</span>`;
        if (f.origin === "custom") badges += `<span class="badge custom">EIGEN</span>`;
        if (f.overrides_base) badges += `<span class="badge override" title="Ersetzt das Fixture aus der Basis-Library">ERSETZT</span>`;
        parts.push(`<div class="fix ${sel ? "" : "excluded"} ${act ? "active" : ""}" data-m="${esc(m.name)}" data-f="${esc(f.name)}">
          <input type="checkbox" data-act="fix" ${sel ? "checked" : ""}>
          <span class="name" data-act="show" title="${esc(f.name)}">${esc(f.name)}</span>${badges}
          <span class="modes">${f.modes} ${f.modes === 1 ? "Mode" : "Modes"}</span>
        </div>`);
      }
    }
    parts.push(`</div>`);
  }
  el.innerHTML = parts.join("") || `<div class="empty">Keine Treffer.</div>`;
  el.querySelectorAll('input[data-mixed="1"]').forEach((cb) => (cb.indeterminate = true));
}
function mfrByName(name) {
  return state.tree.manufacturers.find((m) => m.name === name);
}
$("tree").addEventListener("click", (ev) => {
  const act = ev.target.dataset.act;
  if (!act) return;
  if (act === "caret" || act === "mfr") {
    const name = ev.target.closest(".mfr").dataset.m;
    if (act === "caret") {
      state.expanded.has(name) ? state.expanded.delete(name) : state.expanded.add(name);
      renderTree();
    } else {
      toggleMfr(mfrByName(name));
    }
  } else {
    const row = ev.target.closest(".fix");
    const m = mfrByName(row.dataset.m);
    const f = m.fixtures.find((x) => x.name === row.dataset.f);
    if (act === "fix") toggleFix(m, f);
    else showFixture(m.name, f.name);
  }
});
$("search").addEventListener("input", renderTree);
$("filter").addEventListener("change", renderTree);
$("btnAll").onclick = () => {
  state.excludedMfrs.clear();
  state.excludedFix.clear();
  renderTree();
  scheduleStats();
};
$("btnNone").onclick = () => {
  if (!state.tree) return;
  state.excludedFix.clear();
  for (const m of state.tree.manufacturers) state.excludedMfrs.add(m.name);
  renderTree();
  scheduleStats();
};
$("btnCollapse").onclick = () => {
  state.expanded.clear();
  renderTree();
};

// ---------- Detail ----------
function rangesHtml(rs, limit = 12) {
  if (!rs) return "";
  const items = rs.map((r) => `<span><b>${r.from === r.to ? r.from : r.from + "–" + r.to}</b>${esc(r.name)}</span>`);
  if (items.length <= limit) return `<div class="ranges">${items.join("")}</div>`;
  return `<div class="ranges">${items.slice(0, limit).join("")}<span class="more" data-all="${esc(JSON.stringify(rs))}">+${items.length - limit} weitere</span></div>`;
}
async function showFixture(manufacturer, name, modeIdx = 0) {
  let fx;
  try {
    fx = await invoke("get_fixture", { manufacturer, name });
  } catch (e) {
    return errorBox(e);
  }
  state.active = { manufacturer, name };
  state.activeMode = Math.min(modeIdx, fx.modes.length - 1);
  renderTree();
  const mode = fx.modes[state.activeMode];
  const rdm = fx.rdm_manufacturer || fx.rdm_model
    ? `<span class="badge rdm">RDM ${fx.rdm_manufacturer.toString(16).toUpperCase().padStart(4, "0")}:${fx.rdm_model.toString(16).toUpperCase().padStart(4, "0")}</span>` : "";
  const origin = { base: "Swisson-Basis", gdtf: "GDTF-Import", custom: "Eigenes Fixture" }[fx.origin];
  const isExtra = fx.origin !== "base";
  const rows = mode.channels.map((c, i) => `<tr class="${c.byte > 0 ? "fine" : ""}">
      <td class="dmx">${i + 1}</td>
      <td>${c.attr ? esc(c.attr) : '<span style="color:var(--muted)">(leer)</span>'}</td>
      <td class="byte">${["Coarse", "Fine", "Ultra", "Uber"][c.byte] ?? c.byte}</td>
      <td>${rangesHtml(c.ranges)}</td></tr>`).join("");
  $("detail").innerHTML = `
    <div class="detail-head">
      <div>
        <h1>${esc(fx.name)}</h1>
        <div class="sub">${esc(manufacturer)} · ${origin} ${rdm}</div>
      </div>
      <div class="actions">
        <button id="dEdit">${isExtra ? "Bearbeiten" : "Als Vorlage kopieren"}</button>
        ${isExtra ? `<button id="dDelete" class="danger">Entfernen</button>` : ""}
      </div>
    </div>
    <div class="mode-tabs">${fx.modes.map((m, i) => `<button data-mi="${i}" class="${i === state.activeMode ? "active" : ""}">${esc(m.name)}<small>${m.channels.length}ch${m.personality ? " · P" + m.personality : ""}</small></button>`).join("")}</div>
    <table class="channels"><thead><tr><th>DMX</th><th>Attribut</th><th>Byte</th><th>Ranges</th></tr></thead><tbody>${rows}</tbody></table>`;
  $("detail").querySelectorAll(".mode-tabs button").forEach((b) => (b.onclick = () => showFixture(manufacturer, name, +b.dataset.mi)));
  $("detail").querySelectorAll(".ranges .more").forEach((s) => (s.onclick = () => (s.parentElement.outerHTML = rangesHtml(JSON.parse(s.dataset.all), 9999))));
  $("dEdit").onclick = () => openBuilder(fx, manufacturer, isExtra);
  if (isExtra) {
    $("dDelete").onclick = async () => {
      const ok = await dialog.ask(`"${fx.name}" aus dem Projekt entfernen?${fx.origin === "gdtf" ? "" : "\nDas eigene Fixture geht dabei verloren."}`, { title: "Entfernen", kind: "warning" });
      if (!ok) return;
      setTree(await invoke("delete_extra", { manufacturer, name: fx.name }));
      state.active = null;
      $("detail").innerHTML = `<div class="empty">Fixture entfernt.</div>`;
      renderTree();
    };
  }
}

// ---------- Statistik ----------
let statsTimer = null;
function scheduleStats() {
  clearTimeout(statsTimer);
  statsTimer = setTimeout(updateStats, 250);
}
let statsSeq = 0;
async function updateStats() {
  if (!state.tree) return;
  const seq = ++statsSeq;
  try {
    const s = await invoke("stats", { options: exportOptions() });
    if (seq !== statsSeq) return; // veraltete Antwort ignorieren
    let txt = `${s.manufacturers} Hersteller · ${s.fixtures} Fixtures · ${s.modes} Modes · ${fmtBytes(s.bytes)}`;
    if (s.new_attributes.length) txt += ` · <span class="warn" title="${esc(s.new_attributes.join(", "))}">${s.new_attributes.length} neue Attribute</span>`;
    $("stats").innerHTML = txt;
  } catch (e) {
    if (seq !== statsSeq) return;
    $("stats").innerHTML = `<span class="warn">${esc(e)}</span>`;
  }
}
$("headerName").addEventListener("input", () => {
  const n = new TextEncoder().encode($("headerName").value).length;
  $("headerCount").textContent = `${n}/31`;
  $("headerCount").style.color = n > 31 ? "var(--warn)" : "";
});

// ---------- Datei-Aktionen ----------
$("btnLoadBase").onclick = async () => {
  const path = await dialog.open({ multiple: false, filters: [{ name: "Swisson Library", extensions: ["SFL", "sfl"] }] });
  if (!path) return;
  try {
    const r = await invoke("load_base", { path });
    setAttrs(r.attrs);
    if (!$("headerName").value) $("headerName").value = r.tree.source;
    $("headerName").dispatchEvent(new Event("input"));
    setTree(r.tree);
  } catch (e) {
    errorBox(e);
  }
};

$("btnImport").onclick = async () => {
  const paths = await dialog.open({ multiple: true, filters: [{ name: "GDTF", extensions: ["gdtf", "GDTF"] }] });
  if (!paths || paths.length === 0) return;
  const reports = await invoke("import_gdtf", { paths: Array.isArray(paths) ? paths : [paths] });
  $("importList").innerHTML = reports.map((r) => r.ok
    ? `<div class="imp"><div class="t">${esc(r.manufacturer)} / ${esc(r.fixture)}</div>
        <div class="s">${esc(r.file)} · ${r.modes} Modes${r.gdtf_manufacturer !== r.manufacturer ? ` · Hersteller in GDTF: „${esc(r.gdtf_manufacturer)}“` : ""}${r.replaced ? " · ersetzt bestehendes Fixture" : ""}</div>
        ${r.messages.length ? `<ul>${r.messages.map((m) => `<li>${esc(m)}</li>`).join("")}</ul>` : ""}</div>`
    : `<div class="imp"><div class="t err">${esc(r.file)}</div><div class="s">${esc(r.messages.join("; "))}</div></div>`).join("");
  $("importReport").showModal();
  const tree = await invoke("get_tree");
  // Importierte Fixtures auswählen, ohne abgewählte Hersteller komplett zu aktivieren
  for (const r of reports) {
    if (!r.ok) continue;
    state.expanded.add(r.manufacturer);
    if (state.excludedMfrs.has(r.manufacturer)) {
      state.excludedMfrs.delete(r.manufacturer);
      const m = tree.manufacturers.find((x) => x.name === r.manufacturer);
      const imported = new Set(reports.filter((x) => x.ok && x.manufacturer === r.manufacturer).map((x) => x.fixture));
      for (const f of m ? m.fixtures : []) if (!imported.has(f.name)) state.excludedFix.add(key(r.manufacturer, f.name));
    }
    state.excludedFix.delete(key(r.manufacturer, r.fixture));
  }
  setAttrs(await invoke("get_attrs"));
  setTree(tree);
};
$("importClose").onclick = () => $("importReport").close();

$("btnExport").onclick = async () => {
  if (!state.tree || state.tree.manufacturers.length === 0) return errorBox("Nichts zu exportieren – zuerst Basis-Library laden oder Fixtures hinzufügen.");
  const n = new TextEncoder().encode($("headerName").value).length;
  if (n > 31) return errorBox("Der Library-Name ist zu lang (max. 31 Byte).");
  const path = await dialog.save({ defaultPath: "LIBRARY.SFL", filters: [{ name: "Swisson Library", extensions: ["SFL"] }] });
  if (!path) return;
  try {
    const s = await invoke("export_library", { path, options: exportOptions() });
    const fname = path.split(/[\\/]/).pop();
    let msg = `${s.fixtures} Fixtures in ${s.manufacturers} Herstellern exportiert (${fmtBytes(s.bytes)}).`;
    if (fname !== "LIBRARY.SFL") msg += `\n\nAchtung: Der XMT-500 lädt die Datei nur, wenn sie exakt "LIBRARY.SFL" heisst.`;
    if (s.new_attributes.length) msg += `\n\nNeue Attribute (nicht in der Swisson-Tabelle): ${s.new_attributes.join(", ")}`;
    dialog.message(msg, { title: "Export", kind: "info" });
  } catch (e) {
    errorBox(e);
  }
};

// ---------- Direkt auf den XMT ----------
let xmtTargets = [];
async function searchXmt() {
  $("xmtBody").innerHTML = `<p class="hint">Suche XMT …</p>`;
  $("xmtGo").disabled = true;
  try {
    xmtTargets = await invoke("find_xmt");
  } catch (e) {
    xmtTargets = [];
  }
  if (xmtTargets.length === 0) {
    $("xmtBody").innerHTML = `<p>Kein XMT gefunden.</p>
      <ol>
        <li>XMT per USB mit dem Computer verbinden</li>
        <li>Am XMT den Massenspeicher-Modus aktivieren</li>
        <li>Warten, bis das Laufwerk erscheint, dann „Erneut suchen“</li>
      </ol>
      <p class="hint">Erkannt wird ein Laufwerk mit einem Ordner <b>FIXTURES</b>.</p>`;
    return;
  }
  $("xmtBody").innerHTML = xmtTargets.map((t, i) => `<label class="target">
      <input type="radio" name="xmtTarget" value="${i}" ${i === 0 ? "checked" : ""}>
      <span><b>${esc(t.volume)}</b>
        <small>${esc(t.fixtures_dir)}</small>
        <small>${t.existing_bytes != null
          ? `Vorhandene Library: ${esc(t.existing_name || "ohne Namen")} (${fmtBytes(t.existing_bytes)}) – wird vorher auf dem Computer gesichert`
          : "Noch keine LIBRARY.SFL vorhanden"}</small></span>
    </label>`).join("") + `<p class="hint">Neue Library: „${esc($("headerName").value || "ohne Namen")}“ · ${$("stats").textContent}</p>`;
  $("xmtGo").disabled = false;
}
$("btnXmt").onclick = async () => {
  if (!state.tree || state.tree.manufacturers.length === 0) return errorBox("Nichts zu übertragen – zuerst Basis-Library laden oder Fixtures hinzufügen.");
  if (new TextEncoder().encode($("headerName").value).length > 31) return errorBox("Der Library-Name ist zu lang (max. 31 Byte).");
  $("xmtDialog").showModal();
  await searchXmt();
};
$("xmtRefresh").onclick = searchXmt;
$("xmtCancel").onclick = () => $("xmtDialog").close();
$("xmtGo").onclick = async () => {
  const sel = document.querySelector('input[name="xmtTarget"]:checked');
  if (!sel) return;
  const t = xmtTargets[+sel.value];
  $("xmtGo").disabled = true;
  $("xmtBody").innerHTML = `<p class="hint">Übertrage auf ${esc(t.volume)} …</p>`;
  try {
    const r = await invoke("export_to_xmt", { fixturesDir: t.fixtures_dir, options: exportOptions() });
    $("xmtDialog").close();
    let msg = `${r.stats.fixtures} Fixtures in ${r.stats.manufacturers} Herstellern auf „${t.volume}“ übertragen (${fmtBytes(r.stats.bytes)}).\n\nBitte das Laufwerk jetzt sicher auswerfen, bevor du den XMT trennst.`;
    if (r.backup) msg += `\n\nDie bisherige Library wurde gesichert:\n${r.backup}`;
    dialog.message(msg, { title: "Auf XMT übertragen", kind: "info" });
  } catch (e) {
    $("xmtDialog").close();
    errorBox(e);
  }
};

$("btnSaveProject").onclick = async () => {
  const path = await dialog.save({ defaultPath: state.projectPath ?? "Meine Library.sflproj", filters: [{ name: "SFL-Projekt", extensions: ["sflproj"] }] });
  if (!path) return;
  try {
    await invoke("save_project", {
      path,
      headerName: $("headerName").value,
      excludedManufacturers: [...state.excludedMfrs],
      excludedFixtures: [...state.excludedFix].map((k) => k.split(SEP)),
    });
    state.projectPath = path;
  } catch (e) {
    errorBox(e);
  }
};

$("btnOpenProject").onclick = async () => {
  const path = await dialog.open({ multiple: false, filters: [{ name: "SFL-Projekt", extensions: ["sflproj"] }] });
  if (!path) return;
  try {
    const r = await invoke("load_project", { path });
    state.projectPath = path;
    state.excludedMfrs = new Set(r.project.excluded_manufacturers);
    state.excludedFix = new Set(r.project.excluded_fixtures.map(([m, f]) => key(m, f)));
    $("headerName").value = r.project.header_name;
    $("headerName").dispatchEvent(new Event("input"));
    setAttrs(r.attrs);
    setTree(r.tree);
    if (r.base_message) dialog.message(r.base_message + "\n\nBitte Basis-Library manuell laden.", { title: "Projekt", kind: "warning" });
  } catch (e) {
    errorBox(e);
  }
};

// ---------- Fixture Builder ----------
const RES = { 1: "8 bit", 2: "16 bit", 3: "24 bit", 4: "32 bit" };
const builder = { modes: [], cur: 0, original: null };

// SFL-Channels (pro Byte) → logische Channels (Attribut + Auflösung)
function toLogical(channels) {
  const out = [];
  for (let i = 0; i < channels.length; i++) {
    const c = channels[i];
    if (c.byte === 0 || out.length === 0) {
      out.push({ attr: c.attr, bytes: 1, ranges: rangesToText(c.ranges) });
    } else if (out[out.length - 1].attr === c.attr && out[out.length - 1].bytes === c.byte) {
      out[out.length - 1].bytes++;
    } else {
      out.push({ attr: c.attr, bytes: 1, ranges: "" });
    }
  }
  return out;
}
function rangesToText(rs) {
  return rs ? rs.map((r) => `${r.from}-${r.to} ${r.name}`).join("\n") : "";
}
function parseRanges(txt) {
  const out = [];
  for (const line of txt.split("\n")) {
    const l = line.trim();
    if (!l) continue;
    const m = l.match(/^(\d{1,3})\s*(?:-\s*(\d{1,3}))?\s+(.+)$/);
    if (!m) throw new Error(`Range-Zeile nicht lesbar: "${l}" (Format: von-bis Name)`);
    const from = +m[1], to = m[2] !== undefined ? +m[2] : from;
    if (from > 255 || to > 255 || to < from) throw new Error(`Ungültiger Bereich: "${l}"`);
    out.push({ from, to, flags: 0, name: m[3] });
  }
  return out.length ? out : null;
}
function toSfl(logical) {
  const ch = [];
  for (const l of logical) {
    const ranges = parseRanges(l.ranges);
    for (let b = 0; b < l.bytes; b++) ch.push({ attr: l.attr.trim(), byte: b, ranges: b === 0 ? ranges : null });
  }
  return ch;
}

function openBuilder(fx, manufacturer, isEdit) {
  builder.original = isEdit ? { manufacturer, name: fx.name } : null;
  builder.origin = isEdit ? fx.origin : "custom";
  builder.modes = fx
    ? fx.modes.map((m) => ({ name: m.name, personality: m.personality, logical: toLogical(m.channels) }))
    : [{ name: "Mode 1", personality: 0, logical: [{ attr: "Dimmer", bytes: 1, ranges: "" }] }];
  builder.cur = 0;
  $("builderTitle").textContent = isEdit ? "Fixture bearbeiten" : fx ? "Neues Fixture (Vorlage)" : "Neues Fixture";
  $("bMfr").value = manufacturer ?? "";
  $("bName").value = fx ? (isEdit ? fx.name : fx.name + " (Kopie)") : "";
  $("bRdmM").value = fx && fx.rdm_manufacturer ? fx.rdm_manufacturer.toString(16).toUpperCase().padStart(4, "0") : "";
  $("bRdmD").value = fx && fx.rdm_model ? fx.rdm_model.toString(16).toUpperCase().padStart(4, "0") : "";
  $("builderMsg").textContent = "";
  renderBuilder();
  $("builder").showModal();
}
function curMode() {
  return builder.modes[builder.cur];
}
function renderBuilder() {
  $("bModes").innerHTML = builder.modes.map((m, i) => {
    const fp = m.logical.reduce((s, l) => s + l.bytes, 0);
    return `<li data-i="${i}" class="${i === builder.cur ? "active" : ""}"><span>${esc(m.name || "(ohne Name)")}</span><small>${fp}ch</small></li>`;
  }).join("");
  const m = curMode();
  $("bModeName").value = m.name;
  $("bPers").value = m.personality || "";
  let addr = 1;
  $("bChannels").innerHTML = m.logical.map((l, i) => {
    const a = addr;
    addr += l.bytes;
    const dmx = l.bytes > 1 ? `${a}–${a + l.bytes - 1}` : `${a}`;
    return `<tr data-i="${i}">
      <td class="dmx">${dmx}</td>
      <td><input class="attr" list="attrList" value="${esc(l.attr)}" data-f="attr" placeholder="Attribut"></td>
      <td><select data-f="bytes">${[1, 2, 3, 4].map((b) => `<option value="${b}" ${b === l.bytes ? "selected" : ""}>${RES[b]}</option>`).join("")}</select></td>
      <td><textarea data-f="ranges" rows="${Math.max(1, l.ranges.split("\n").length)}" placeholder="z.B. 0-127 Aus">${esc(l.ranges)}</textarea></td>
      <td class="ops"><button type="button" class="small" data-op="up" title="Nach oben">↑</button><button type="button" class="small" data-op="down" title="Nach unten">↓</button><button type="button" class="small danger" data-op="del" title="Löschen">✕</button></td>
    </tr>`;
  }).join("");
  $("bFootprint").textContent = `${addr - 1} Channels`;
  validateAttrInputs();
}
function validateAttrInputs() {
  const known = new Set(state.attrs);
  $("bChannels").querySelectorAll("input.attr").forEach((inp) => {
    inp.classList.toggle("invalid", !!inp.value && !known.has(inp.value.trim()));
    inp.title = inp.classList.contains("invalid") ? "Attribut nicht in der Swisson-Tabelle – wird beim Export angehängt" : "";
  });
}
$("bModes").addEventListener("click", (ev) => {
  const li = ev.target.closest("li");
  if (!li) return;
  builder.cur = +li.dataset.i;
  renderBuilder();
});
$("bModeName").addEventListener("input", (ev) => {
  curMode().name = ev.target.value;
  const li = $("bModes").children[builder.cur];
  if (li) li.firstElementChild.textContent = ev.target.value || "(ohne Name)";
});
$("bPers").addEventListener("input", (ev) => (curMode().personality = Math.max(0, Math.min(65535, +ev.target.value || 0))));
$("bChannels").addEventListener("input", (ev) => {
  const tr = ev.target.closest("tr");
  const l = curMode().logical[+tr.dataset.i];
  const f = ev.target.dataset.f;
  if (f === "attr") {
    l.attr = ev.target.value;
    validateAttrInputs();
  } else if (f === "ranges") {
    l.ranges = ev.target.value;
    ev.target.rows = Math.max(1, l.ranges.split("\n").length);
  }
});
$("bChannels").addEventListener("change", (ev) => {
  if (ev.target.dataset.f === "bytes") {
    const tr = ev.target.closest("tr");
    curMode().logical[+tr.dataset.i].bytes = +ev.target.value;
    renderBuilder();
  }
});
$("bChannels").addEventListener("click", (ev) => {
  const op = ev.target.dataset.op;
  if (!op) return;
  const i = +ev.target.closest("tr").dataset.i;
  const L = curMode().logical;
  if (op === "del") L.splice(i, 1);
  if (op === "up" && i > 0) [L[i - 1], L[i]] = [L[i], L[i - 1]];
  if (op === "down" && i < L.length - 1) [L[i + 1], L[i]] = [L[i], L[i + 1]];
  renderBuilder();
});
$("bChanAdd").onclick = () => {
  curMode().logical.push({ attr: "", bytes: 1, ranges: "" });
  renderBuilder();
  const inputs = $("bChannels").querySelectorAll("input.attr");
  inputs[inputs.length - 1]?.focus();
};
$("bModeAdd").onclick = () => {
  builder.modes.push({ name: `Mode ${builder.modes.length + 1}`, personality: 0, logical: [{ attr: "Dimmer", bytes: 1, ranges: "" }] });
  builder.cur = builder.modes.length - 1;
  renderBuilder();
};
$("bModeDup").onclick = () => {
  const m = curMode();
  builder.modes.splice(builder.cur + 1, 0, { name: m.name + " (Kopie)", personality: 0, logical: m.logical.map((l) => ({ ...l })) });
  builder.cur++;
  renderBuilder();
};
$("bModeDel").onclick = () => {
  if (builder.modes.length <= 1) return;
  builder.modes.splice(builder.cur, 1);
  builder.cur = Math.max(0, builder.cur - 1);
  renderBuilder();
};
const closeBuilder = () => $("builder").close();
$("builderClose").onclick = closeBuilder;
$("builderCancel").onclick = closeBuilder;

$("builderForm").addEventListener("submit", async (ev) => {
  ev.preventDefault();
  const msg = $("builderMsg");
  try {
    const hex = (v, label) => {
      v = v.trim();
      if (!v) return 0;
      if (!/^[0-9a-fA-F]{1,4}$/.test(v)) throw new Error(`${label}: nur Hex-Zeichen (0-9, A-F), max. 4 Stellen`);
      return parseInt(v, 16);
    };
    const names = new Set();
    const modes = builder.modes.map((m) => {
      const name = m.name.trim();
      if (!name) throw new Error("Jeder Mode braucht einen Namen");
      if (names.has(name)) throw new Error(`Mode-Name "${name}" kommt doppelt vor`);
      names.add(name);
      if (m.logical.length === 0) throw new Error(`Mode "${name}" hat keine Channels`);
      if (m.logical.some((l) => !l.attr.trim())) throw new Error(`Mode "${name}": jeder Channel braucht ein Attribut`);
      const channels = toSfl(m.logical);
      if (channels.length > 512) throw new Error(`Mode "${name}": mehr als 512 Channels`);
      return { name, personality: m.personality || 0, channels };
    });
    const fixture = {
      name: $("bName").value.trim(),
      rdm_manufacturer: hex($("bRdmM").value, "RDM Hersteller-ID"),
      rdm_model: hex($("bRdmD").value, "RDM Modell-ID"),
      modes,
      origin: builder.origin === "gdtf" ? "gdtf" : "custom",
    };
    const manufacturer = $("bMfr").value.trim();
    if (new TextEncoder().encode(manufacturer).length > 47) throw new Error("Herstellername zu lang (max. 47 Byte)");
    if (new TextEncoder().encode(fixture.name).length > 95) throw new Error("Fixture-Name zu lang (max. 95 Byte)");
    const tree = await invoke("save_fixture", { original: builder.original, manufacturer, fixture });
    setAttrs(await invoke("get_attrs"));
    state.expanded.add(manufacturer);
    // Gespeichertes Fixture auswählen, ohne andere Fixtures des Herstellers mitzuaktivieren
    if (state.excludedMfrs.has(manufacturer)) {
      state.excludedMfrs.delete(manufacturer);
      const m = tree.manufacturers.find((x) => x.name === manufacturer);
      for (const f of m ? m.fixtures : []) if (f.name !== fixture.name) state.excludedFix.add(key(manufacturer, f.name));
    }
    state.excludedFix.delete(key(manufacturer, fixture.name));
    setTree(tree);
    closeBuilder();
    showFixture(manufacturer, fixture.name);
  } catch (e) {
    msg.textContent = e.message ?? String(e);
  }
});

$("btnNewFixture").onclick = () => openBuilder(null, "", false);

// Start
(async () => {
  try {
    setAttrs(await invoke("get_attrs"));
    setTree(await invoke("get_tree"));
  } catch (e) {
    console.error(e);
  }
})();
