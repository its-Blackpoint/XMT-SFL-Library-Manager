// XMT SFL Library Manager – Frontend (Vanilla JS, Tauri v2 mit withGlobalTauri)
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
  patch: [],
  previewExpanded: new Set(),
};

// ---------- Hilfen ----------
async function errorBox(e) {
  await dialog.message(String(e), { title: t("Fehler"), kind: "error" });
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
    ? t("Basis: {source} ({date}) – {path}", { source: tree.source, date: tree.date, path: tree.base_path ?? "" })
    : t("Keine Basis-Library geladen");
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
  renderLibraryTree();
  renderPreview();
}
function renderLibraryTree() {
  const el = $("tree");
  const tree = state.tree;
  if (!tree || tree.manufacturers.length === 0) {
    el.innerHTML = `<div class="empty">${t("Noch keine Library geladen.<br>Lade die <b>LIBRARY.SFL</b> von Swisson als Basis<br>oder starte mit eigenen Fixtures.")}</div>`;
    return;
  }
  const q = $("search").value.trim().toLowerCase();
  const filter = $("filter").value;
  const parts = [];
  for (const m of tree.manufacturers) {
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
        badges += badgeHtml(f.origin);
        if (f.overrides_base) badges += `<span class="badge override" title="${t("Ersetzt das Fixture aus der Basis-Library")}">${t("ERSETZT")}</span>`;
        parts.push(`<div class="fix ${sel ? "" : "excluded"} ${act ? "active" : ""}" data-m="${esc(m.name)}" data-f="${esc(f.name)}">
          <input type="checkbox" data-act="fix" ${sel ? "checked" : ""}>
          <span class="name" data-act="show" title="${esc(f.name)}">${esc(f.name)}</span>${badges}
          <span class="modes">${f.modes} ${f.modes === 1 ? "Mode" : "Modes"}</span>
        </div>`);
      }
    }
    parts.push(`</div>`);
  }
  el.innerHTML = parts.join("") || `<div class="empty">${t("Keine Treffer.")}</div>`;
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
  return `<div class="ranges">${items.slice(0, limit).join("")}<span class="more" data-all="${esc(JSON.stringify(rs))}">${t("+{n} weitere", { n: items.length - limit })}</span></div>`;
}
const ORIGIN_LABEL_DE = {
  base: "Swisson-Basis",
  gdtf: "GDTF-Import",
  custom: "Eigenes Fixture",
  qlc: "QLC+ Library",
  ofl: "Open Fixture Library",
  ma2: "grandMA2-XML-Import",
  avo: "Avolites-Import",
  share: "GDTF Share",
};
const originLabel = (o) => (ORIGIN_LABEL_DE[o] ? t(ORIGIN_LABEL_DE[o]) : o);
// Titel des Import-Berichts je Quelle
const IMPORT_TITLE_DE = { gdtf: "GDTF-Import", share: "GDTF-Share-Import", ma2: "grandMA2-XML-Import", qlc: "QLC+-Import", ofl: "OFL-Import", avo: "Avolites-Import" };
const ORIGIN_BADGE = { gdtf: ["gdtf", "GDTF"], share: ["gdtf", "GDTF SHARE"], custom: ["custom", "EIGEN"], qlc: ["lib", "QLC+"], ofl: ["lib", "OFL"], ma2: ["ma2", "MA2"], avo: ["lib", "AVO"] };
const badgeHtml = (o) => (ORIGIN_BADGE[o] ? `<span class="badge ${ORIGIN_BADGE[o][0]}">${t(ORIGIN_BADGE[o][1])}</span>` : "");
function modeTabsHtml(fx, active) {
  return `<div class="mode-tabs">${fx.modes.map((m, i) => `<button data-mi="${i}" class="${i === active ? "active" : ""}">${esc(m.name)}<small>${m.channels.length}ch${m.personality ? " · P" + m.personality : ""}</small></button>`).join("")}</div>`;
}
function channelTableHtml(mode) {
  const rows = mode.channels.map((c, i) => `<tr class="${c.byte > 0 ? "fine" : ""}">
      <td class="dmx">${i + 1}</td>
      <td>${c.attr ? esc(c.attr) : `<span style="color:var(--muted)">${t("(leer)")}</span>`}</td>
      <td class="byte">${["Coarse", "Fine", "Ultra", "Uber"][c.byte] ?? c.byte}</td>
      <td>${rangesHtml(c.ranges)}</td></tr>`).join("");
  return `<table class="channels"><thead><tr><th>DMX</th><th>${t("Attribut")}</th><th>Byte</th><th>Ranges</th></tr></thead><tbody>${rows}</tbody></table>`;
}
function bindMoreRanges(root) {
  root.querySelectorAll(".ranges .more").forEach((s) => (s.onclick = () => (s.parentElement.outerHTML = rangesHtml(JSON.parse(s.dataset.all), 9999))));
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
  const origin = originLabel(fx.origin);
  const isExtra = fx.origin !== "base";
  $("detail").innerHTML = `
    <div class="detail-head">
      <div>
        <h1>${esc(fx.name)}</h1>
        <div class="sub">${esc(manufacturer)} · ${origin} ${rdm}</div>
      </div>
      <div class="actions">
        <button id="dEdit">${isExtra ? t("Bearbeiten") : t("Als Vorlage kopieren")}</button>
        ${isExtra ? `<button id="dDelete" class="danger">${t("Entfernen")}</button>` : ""}
      </div>
    </div>
    ${modeTabsHtml(fx, state.activeMode)}
    ${channelTableHtml(mode)}`;
  $("detail").querySelectorAll(".mode-tabs button").forEach((b) => (b.onclick = () => showFixture(manufacturer, name, +b.dataset.mi)));
  bindMoreRanges($("detail"));
  $("dEdit").onclick = () => openBuilder(fx, manufacturer, isExtra);
  if (isExtra) {
    $("dDelete").onclick = async () => {
      const ok = await dialog.ask(t("\"{name}\" aus dem Projekt entfernen?", { name: fx.name }) + (fx.origin === "custom" ? "\n" + t("Das eigene Fixture geht dabei verloren.") : ""), { title: t("Entfernen"), kind: "warning" });
      if (!ok) return;
      setTree(await invoke("delete_extra", { manufacturer, name: fx.name }));
      state.active = null;
      $("detail").innerHTML = `<div class="empty">${t("Fixture entfernt.")}</div>`;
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
    let txt = t("{m} Hersteller · {f} Fixtures · {mo} Modes · {size}", { m: s.manufacturers, f: s.fixtures, mo: s.modes, size: fmtBytes(s.bytes) });
    if (s.new_attributes.length) txt += ` · <span class="warn" title="${esc(s.new_attributes.join(", "))}">${t("{n} neue Attribute", { n: s.new_attributes.length })}</span>`;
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

// Import-Ergebnis anzeigen und importierte Fixtures auswählen
async function applyImport(reports) {
  if (!reports.length) return;
  // Titel nach Quelle: bei einer einzigen Quelle z.B. „grandMA2-XML-Import“, sonst „Import“
  const origins = [...new Set(reports.filter((r) => r.ok && r.origin).map((r) => r.origin))];
  $("importTitle").textContent = origins.length === 1 && IMPORT_TITLE_DE[origins[0]] ? t(IMPORT_TITLE_DE[origins[0]]) : t("Import");
  const multi = origins.length > 1;
  $("importList").innerHTML = reports.map((r) => r.ok
    ? `<div class="imp"><div class="t">${esc(r.manufacturer)} / ${esc(r.fixture)}${multi ? " " + badgeHtml(r.origin) : ""}</div>
        <div class="s">${esc(r.file)} · ${r.modes} ${r.modes === 1 ? "Mode" : "Modes"}${r.gdtf_manufacturer !== r.manufacturer ? " · " + t("Hersteller in der Quelle: „{m}“", { m: esc(r.gdtf_manufacturer) }) : ""}${r.replaced ? " · " + t("ersetzt bestehendes Fixture") : ""}</div>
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
}
$("importClose").onclick = () => $("importReport").close();

// ---------- Fixture Finder ----------
const finder = { hits: [], selected: new Set(), active: null, activeMode: 0, timer: null, seq: 0, info: null, preview: null };
const SOURCE_LABEL = { qlc: "QLC+", ofl: "OFL", share: "GDTF Share", avo: "Avolites" };

async function openFinder() {
  $("finder").showModal();
  switchFinderTab("search");
  await refreshFinderInfo();
  $("finderQuery").focus();
  $("finderQuery").select();
  runFinderSearch();
  // Gespeicherte GDTF-Share-Zugangsdaten automatisch verwenden
  if (finder.info && !finder.info.share.logged_in && finder.info.share.stored) {
    setShareBusy(t("Anmelden bei GDTF Share …"));
    try {
      await invoke("share_login_stored");
    } catch (e) {
      shareError(e);
    }
    await refreshFinderInfo();
    runFinderSearch();
  }
}
async function refreshFinderInfo() {
  try {
    finder.info = await invoke("finder_info");
  } catch (e) {
    return;
  }
  const i = finder.info;
  $("finderSources").innerHTML = t("Eingebaut:") + " " + i.catalog.sources
    .map((s) => `${esc(s.name)} (${s.count}, ${esc(s.license)}, ${t("Stand {d}", { d: esc(s.date) })})`).join(" · ");
  renderSourceBar();
}
function setShareBusy(text) {
  $("srcShare").innerHTML = `<span class="spin"></span> ${esc(text)}`;
}
function shareError(e) {
  dialog.message(String(e), { title: "GDTF Share", kind: "error" });
}
function renderSourceBar() {
  const i = finder.info;
  if (!i) return;
  const sh = i.share;
  $("srcShare").innerHTML = sh.logged_in
    ? `<b>GDTF Share</b> ${t("angemeldet als {u} · {n} Revisionen", { u: esc(sh.user ?? ""), n: sh.entries })}
       <button class="small" id="shareRefresh">${t("Aktualisieren")}</button>
       <button class="small" id="shareLogout">${t("Abmelden")}</button>`
    : `<b>GDTF Share</b> ${t("nicht angemeldet")} <button class="small accent" id="shareLoginBtn">${t("Anmelden")}</button>`;
  // Avolites: Titan-Installer (.exe) direkt wählen – die App entpackt ihn mit 7-Zip; alternativ entpackter Ordner
  const avoButtons = `<button class="small${i.avo ? "" : " accent"}" id="avoInstaller" title="${t("TitanFixtureLibrary….exe von personalities.avolites.com – die App entpackt nur die Personalities (.d4)")}">${i.avo ? t("Neue Version (.exe) …") : t("Titan-Installer (.exe) wählen …")}</button>
       <button class="small" id="avoPick" title="${t("Ordner mit bereits entpackten .d4-Dateien")}">${t("Ordner …")}</button>`;
  $("srcAvo").innerHTML = i.avo
    ? `<b>Avolites</b> ${i.avo.count} Fixtures <span class="muted" title="${esc(i.avo.folder)}">${t("(eingelesen {d})", { d: esc(i.avo.created) })}</span>
       ${avoButtons}
       <button class="small" id="avoClear">${t("Entfernen")}</button>`
    : `<b>Avolites</b> ${t("keine Library")} ${avoButtons}`;
  $("shareLoginBtn") && ($("shareLoginBtn").onclick = () => $("shareLogin").showModal());
  $("shareRefresh") && ($("shareRefresh").onclick = async () => {
    setShareBusy(t("Lade Liste …"));
    try { await invoke("share_refresh"); } catch (e) { shareError(e); }
    await refreshFinderInfo();
    runFinderSearch();
  });
  $("shareLogout") && ($("shareLogout").onclick = async () => {
    const forget = i.share.stored && (await dialog.ask(t("Gespeicherte Zugangsdaten auch aus dem Schlüsselbund löschen?"), { title: t("GDTF Share abmelden"), kind: "info" }));
    await invoke("share_logout", { forget: !!forget });
    await refreshFinderInfo();
    runFinderSearch();
  });
  // Einlesen (Ordner oder Installer) mit Wartehinweis und Ergebnis-/Fehlermeldung
  const avoLoad = async (busyText, cmd, args) => {
    $("srcAvo").innerHTML = `<span class="spin"></span> ${busyText}`;
    try {
      const r = await invoke(cmd, args);
      if (r.errors) dialog.message(t("{n} Fixtures eingelesen, {e} Dateien konnten nicht gelesen werden.", { n: r.count, e: r.errors }), { title: "Avolites", kind: "info" });
    } catch (e) {
      dialog.message(String(e), { title: "Avolites", kind: "error" });
    }
    await refreshFinderInfo();
    runFinderSearch();
  };
  $("avoInstaller").onclick = async () => {
    const exe = await dialog.open({ multiple: false, title: t("Installer der Titan Fixture Library wählen"), filters: [{ name: "Titan Fixture Library", extensions: ["exe"] }] });
    if (!exe) return;
    await avoLoad(t("Entpacke den Titan-Installer und lese die Personalities ein … (kann ein paar Minuten dauern)"), "avo_from_installer", { path: exe });
  };
  $("avoPick").onclick = async () => {
    const folder = await dialog.open({ directory: true, multiple: false, title: t("Ordner mit der entpackten Titan Fixture Library wählen") });
    if (!folder) return;
    await avoLoad(t("Lese Avolites-Library ein … (bei rund 20 000 Dateien kann das eine Weile dauern)"), "avo_set_folder", { path: folder });
  };
  $("avoClear") && ($("avoClear").onclick = async () => {
    await invoke("avo_clear");
    await refreshFinderInfo();
    runFinderSearch();
  });
}
$("shareLoginForm").addEventListener("submit", async (ev) => {
  ev.preventDefault();
  const user = $("shareUser").value.trim();
  const password = $("sharePass").value;
  if (!user || !password) return;
  $("shareLoginMsg").textContent = "";
  $("shareLoginGo").disabled = true;
  $("shareLoginGo").textContent = t("Anmelden …");
  try {
    await invoke("share_login", { user, password, remember: $("shareRemember").checked });
    $("sharePass").value = "";
    $("shareLogin").close();
    await refreshFinderInfo();
    runFinderSearch();
  } catch (e) {
    $("shareLoginMsg").textContent = String(e);
  } finally {
    $("shareLoginGo").disabled = false;
    $("shareLoginGo").textContent = t("Anmelden");
  }
});
$("shareLoginCancel").onclick = () => $("shareLogin").close();

function switchFinderTab(tab) {
  document.querySelectorAll("#finder .tabs button").forEach((b) => b.classList.toggle("active", b.dataset.tab === tab));
  $("finderSearchTab").hidden = tab !== "search";
  $("finderFileTab").hidden = tab !== "file";
  $("finderImport").hidden = tab !== "search";
  $("finderCount").hidden = tab !== "search";
}
document.querySelectorAll("#finder .tabs button").forEach((b) => (b.onclick = () => switchFinderTab(b.dataset.tab)));

function scheduleFinderSearch() {
  clearTimeout(finder.timer);
  finder.timer = setTimeout(runFinderSearch, 150);
}
async function runFinderSearch() {
  const q = $("finderQuery").value.trim();
  const source = $("finderSource").value || null;
  if (q.length < 2) {
    finder.hits = [];
    $("finderResults").innerHTML = `<div class="empty">${t("Mindestens 2 Zeichen eingeben, z.B. „MAC 250“ oder „Robin 600“.")}</div>`;
    updateFinderCount();
    return;
  }
  const seq = ++finder.seq;
  const hits = await invoke("finder_search", { query: q, source });
  if (seq !== finder.seq) return;
  finder.hits = hits;
  renderFinderResults();
}
function renderFinderResults() {
  if (finder.hits.length === 0) {
    const tips = [];
    if (finder.info && !finder.info.share.logged_in) tips.push(t("bei GDTF Share anmelden"));
    if (finder.info && !finder.info.avo) tips.push(t("eine Avolites-Library einlesen"));
    $("finderResults").innerHTML = `<div class="empty">${t("Keine Treffer.")}${tips.length ? "<br>" + t("Tipp: {tips} – siehe oben.", { tips: tips.join(t(" oder ")) }) : ""}</div>`;
    updateFinderCount();
    return;
  }
  $("finderResults").innerHTML = finder.hits.map((h) => {
    const modes = h.modes.map(([n, c]) => `${esc(n)} (${c})`).join(", ");
    const up = h.by_manufacturer == null ? "" : h.by_manufacturer
      ? `<span class="badge rdm" title="${t("Vom Hersteller auf GDTF Share hochgeladen")}">${t("HERSTELLER")}</span>`
      : `<span class="badge custom" title="${t("Von einem User auf GDTF Share hochgeladen")}">USER</span>`;
    return `<div class="hit ${finder.active === h.key ? "active" : ""}" data-key="${esc(h.key)}">
      <input type="checkbox" data-act="sel" ${finder.selected.has(h.key) ? "checked" : ""}>
      <div class="hit-main">
        <div class="hit-title"><b>${esc(h.manufacturer)}</b> ${esc(h.name)}
          <span class="badge lib">${SOURCE_LABEL[h.source] ?? h.source}</span>${up}
          ${h.in_base ? `<span class="badge override" title="${t("Ein Fixture mit diesem Namen ist bereits in der Swisson-Basis")}">${t("IN BASIS")}</span>` : ""}
          ${h.in_project ? `<span class="badge custom">${t("IM PROJEKT")}</span>` : ""}</div>
        ${h.info ? `<div class="hit-modes">${esc(h.info)}</div>` : ""}
        <div class="hit-modes">${h.modes.length} ${h.modes.length === 1 ? "Mode" : "Modes"}: ${modes}</div>
      </div>
    </div>`;
  }).join("") + (finder.hits.length >= 400 ? `<div class="empty">${t("Mehr als 400 Treffer – Suche verfeinern.")}</div>` : "");
  updateFinderCount();
}
function updateFinderCount() {
  const n = finder.selected.size;
  $("finderCount").textContent = n ? t("{n} ausgewählt", { n }) : "";
  $("finderImport").disabled = n === 0;
  $("finderImport").textContent = n > 1 ? t("{n} Fixtures importieren", { n }) : t("Importieren");
}
$("finderQuery").addEventListener("input", scheduleFinderSearch);
$("finderSource").addEventListener("change", runFinderSearch);
$("finderResults").addEventListener("click", async (ev) => {
  const row = ev.target.closest(".hit");
  if (!row) return;
  const key = row.dataset.key;
  if (ev.target.dataset.act === "sel") {
    ev.target.checked ? finder.selected.add(key) : finder.selected.delete(key);
    updateFinderCount();
    return;
  }
  finder.active = key;
  finder.activeMode = 0;
  finder.preview = null;
  document.querySelectorAll("#finderResults .hit").forEach((x) => x.classList.toggle("active", x.dataset.key === key));
  showFinderPreview();
});
$("finderResults").addEventListener("dblclick", (ev) => {
  const row = ev.target.closest(".hit");
  if (!row) return;
  finder.selected.add(row.dataset.key);
  importFinderSelection();
});
async function showFinderPreview() {
  const key = finder.active;
  if (!finder.preview) {
    $("finderPreview").innerHTML = `<div class="empty"><span class="spin"></span> ${key.startsWith("share:") ? t("Lade GDTF von GDTF Share …") : t("Lade Vorschau …")}</div>`;
    try {
      const p = await invoke("finder_preview", { key });
      if (finder.active !== key) return;
      finder.preview = p;
    } catch (e) {
      if (finder.active === key) $("finderPreview").innerHTML = `<div class="empty warn">${esc(e)}</div>`;
      return;
    }
  }
  const { manufacturer, fixture: fx, warnings } = finder.preview;
  const mode = fx.modes[finder.activeMode];
  $("finderPreview").innerHTML = `
    <div class="detail-head"><div><h1>${esc(fx.name)}</h1>
      <div class="sub">${esc(manufacturer)} · ${originLabel(fx.origin)}${fx.rdm_model ? ` <span class="badge rdm">RDM ${fx.rdm_manufacturer.toString(16).toUpperCase().padStart(4, "0")}:${fx.rdm_model.toString(16).toUpperCase().padStart(4, "0")}</span>` : ""}</div></div></div>
    ${warnings.length ? `<ul class="warnlist">${warnings.map((w) => `<li>${esc(w)}</li>`).join("")}</ul>` : ""}
    ${modeTabsHtml(fx, finder.activeMode)}
    ${channelTableHtml(mode)}`;
  $("finderPreview").querySelectorAll(".mode-tabs button").forEach((b) => (b.onclick = () => {
    finder.activeMode = +b.dataset.mi;
    showFinderPreview();
  }));
  bindMoreRanges($("finderPreview"));
}
async function importFinderSelection() {
  if (finder.selected.size === 0) return;
  $("finderImport").disabled = true;
  $("finderImport").textContent = t("Importiere …");
  let reports;
  try {
    reports = await invoke("finder_import", { keys: [...finder.selected] });
  } finally {
    updateFinderCount();
  }
  finder.selected.clear();
  $("finder").close();
  await applyImport(reports);
}
$("finderImport").onclick = importFinderSelection;
$("finderClose").onclick = () => $("finder").close();
$("btnImport").onclick = openFinder;

// Datei-Import (GDTF, grandMA2-XML, QLC+, OFL)
async function importPaths(paths) {
  if (!paths || paths.length === 0) return;
  const reports = await invoke("import_files", { paths: Array.isArray(paths) ? paths : [paths] });
  if ($("finder").open) $("finder").close();
  await applyImport(reports);
}
const FILE_FILTERS = {
  gdtf: [{ name: "GDTF", extensions: ["gdtf", "GDTF"] }],
  ma2: [{ name: "grandMA2 XML", extensions: ["xml", "XML"] }],
  qlc: [{ name: "QLC+ Fixture", extensions: ["qxf", "QXF", "xml"] }],
  ofl: [{ name: "Open Fixture Library JSON", extensions: ["json"] }],
  avo: [{ name: "Avolites Personality", extensions: ["d4", "D4"] }],
};
document.querySelectorAll("#finderFileTab [data-format]").forEach((b) => (b.onclick = async () => {
  const paths = await dialog.open({ multiple: true, filters: FILE_FILTERS[b.dataset.format] });
  await importPaths(paths);
}));
// Dateien auf das Fenster ziehen
try {
  window.__TAURI__.event.listen("tauri://drag-drop", (ev) => {
    const paths = (ev.payload?.paths ?? []).filter((p) => /\.(gdtf|xml|qxf|json|d4)$/i.test(p));
    if (paths.length) importPaths(paths);
  });
} catch (e) {
  /* im Browser-Test ohne Tauri-Events */
}

$("btnExport").onclick = async () => {
  if (!state.tree || state.tree.manufacturers.length === 0) return errorBox(t("Nichts zu exportieren – zuerst Basis-Library laden oder Fixtures hinzufügen."));
  const n = new TextEncoder().encode($("headerName").value).length;
  if (n > 31) return errorBox(t("Der Library-Name ist zu lang (max. 31 Byte)."));
  const path = await dialog.save({ defaultPath: "LIBRARY.SFL", filters: [{ name: "Swisson Library", extensions: ["SFL"] }] });
  if (!path) return;
  try {
    const s = await invoke("export_library", { path, options: exportOptions() });
    const fname = path.split(/[\\/]/).pop();
    let msg = t("{f} Fixtures in {m} Herstellern exportiert ({size}).", { f: s.fixtures, m: s.manufacturers, size: fmtBytes(s.bytes) });
    if (fname !== "LIBRARY.SFL") msg += "\n\n" + t("Achtung: Der XMT-500 lädt die Datei nur, wenn sie exakt \"LIBRARY.SFL\" heisst.");
    if (s.new_attributes.length) msg += "\n\n" + t("Neue Attribute (nicht in der Swisson-Tabelle): {list}", { list: s.new_attributes.join(", ") });
    dialog.message(msg, { title: "Export", kind: "info" });
  } catch (e) {
    errorBox(e);
  }
};

// ---------- Direkt auf den XMT ----------
let xmtTargets = [];
async function searchXmt() {
  $("xmtBody").innerHTML = `<p class="hint">${t("Suche XMT …")}</p>`;
  $("xmtGo").disabled = true;
  try {
    xmtTargets = await invoke("find_xmt");
  } catch (e) {
    xmtTargets = [];
  }
  if (xmtTargets.length === 0) {
    $("xmtBody").innerHTML = `<p>${t("Kein XMT gefunden.")}</p>
      <ol>
        <li>${t("XMT per USB mit dem Computer verbinden")}</li>
        <li>${t("Am XMT den Massenspeicher-Modus aktivieren")}</li>
        <li>${t("Warten, bis das Laufwerk erscheint, dann „Erneut suchen“")}</li>
      </ol>
      <p class="hint">${t("Erkannt wird ein Laufwerk mit einem Ordner <b>FIXTURES</b>.")}</p>`;
    return;
  }
  try {
    xmtSettings = await invoke("get_settings");
  } catch (e) {
    xmtSettings = { backup_enabled: true, backup_dir: null, default_backup_dir: "" };
  }
  $("xmtBody").innerHTML = xmtTargets.map((t, i) => `<label class="target">
      <input type="radio" name="xmtTarget" value="${i}" ${i === 0 ? "checked" : ""}>
      <span><b>${esc(t.volume)}</b>
        <small>${esc(t.fixtures_dir)}</small>
        <small>${t.existing_bytes != null
          ? tr("Vorhandene Library: {name} ({size})", { name: esc(t.existing_name || tr("ohne Namen")), size: fmtBytes(t.existing_bytes) })
          : tr("Noch keine LIBRARY.SFL vorhanden")}</small></span>
    </label>`).join("") + `<p class="hint">${tr("Neue Library: „{name}“", { name: esc($("headerName").value || tr("ohne Namen")) })} · ${$("stats").textContent}</p>`
    + (state.patch.length
      ? `<label class="check"><input type="checkbox" id="xmtWithPatch" checked> ${tr("Patch mitübertragen ({n} Fixtures → PATCH/PATCH.BIN)", { n: state.patch.length })}</label>`
      : "")
    + `<div class="backup-opt" id="xmtBackupBox"></div>`;
  renderXmtBackup();
  $("xmtGo").disabled = false;
}
// Backup-Einstellung im Übertragen-Dialog (wird sofort gespeichert)
let xmtSettings = null;
function renderXmtBackup() {
  const box = $("xmtBackupBox");
  if (!box || !xmtSettings) return;
  const on = xmtSettings.backup_enabled;
  const custom = xmtSettings.backup_dir;
  box.innerHTML = `<label class="check"><input type="checkbox" id="xmtBackup" ${on ? "checked" : ""}> ${t("Bisherige Library und Patch vom XMT vorher auf dem Computer sichern")}</label>
    ${on ? `<div class="backup-dir"><span class="path" title="${esc(custom || xmtSettings.default_backup_dir)}">${esc(custom || xmtSettings.default_backup_dir)}${custom ? "" : ` <small>(${t("Standard")})</small>`}</span>
      <button class="small" id="xmtBackupPick">${t("Ordner wählen …")}</button>
      ${custom ? `<button class="small" id="xmtBackupReset">${t("Standard")}</button>` : ""}</div>` : ""}`;
  $("xmtBackup").onchange = (ev) => saveXmtSettings({ backup_enabled: ev.target.checked });
  const pick = document.getElementById("xmtBackupPick");
  if (pick) pick.onclick = async () => {
    const dir = await dialog.open({ directory: true, multiple: false, defaultPath: custom || xmtSettings.default_backup_dir, title: t("Ordner für die Backups wählen") });
    if (dir) saveXmtSettings({ backup_dir: dir });
  };
  const reset = document.getElementById("xmtBackupReset");
  if (reset) reset.onclick = () => saveXmtSettings({ backup_dir: null });
}
async function saveXmtSettings(change) {
  const next = { backup_enabled: xmtSettings.backup_enabled, backup_dir: xmtSettings.backup_dir ?? null, ...change };
  try {
    xmtSettings = await invoke("set_settings", { settings: next });
  } catch (e) {
    errorBox(e);
  }
  renderXmtBackup();
}
$("btnXmt").onclick = async () => {
  if (!state.tree || state.tree.manufacturers.length === 0) return errorBox(t("Nichts zu übertragen – zuerst Basis-Library laden oder Fixtures hinzufügen."));
  if (new TextEncoder().encode($("headerName").value).length > 31) return errorBox(t("Der Library-Name ist zu lang (max. 31 Byte)."));
  $("xmtDialog").showModal();
  await searchXmt();
};
$("xmtRefresh").onclick = searchXmt;
$("xmtCancel").onclick = () => $("xmtDialog").close();
$("xmtGo").onclick = async () => {
  const sel = document.querySelector('input[name="xmtTarget"]:checked');
  if (!sel) return;
  const t = xmtTargets[+sel.value];
  const withPatch = !!document.getElementById("xmtWithPatch")?.checked; // vor dem Ersetzen des Dialoginhalts lesen
  $("xmtGo").disabled = true;
  $("xmtRefresh").disabled = true;
  $("xmtCancel").disabled = true;
  $("xmtBody").innerHTML = `<p>${tr("Übertrage auf <b>{v}</b> – XMT nicht trennen.", { v: esc(t.volume) })}</p>
    <div class="progress"><div class="progress-bar" id="xmtBar"></div></div>
    <p class="hint" id="xmtPhase">${tr("Starte …")}</p>`;
  // Fortschritt aus dem Rust-Teil (Tauri-Channel); im Browser-Test ohne Channel
  const Channel = window.__TAURI__.core.Channel;
  const onProgress = Channel ? new Channel() : null;
  if (onProgress) onProgress.onmessage = showXmtProgress;
  try {
    const r = await invoke("export_to_xmt", { fixturesDir: t.fixtures_dir, options: exportOptions(), withPatch, onProgress });
    $("xmtDialog").close();
    let msg = tr("{f} Fixtures in {m} Herstellern auf „{v}“ übertragen ({size}).", { f: r.stats.fixtures, m: r.stats.manufacturers, v: t.volume, size: fmtBytes(r.stats.bytes) })
      + "\n\n" + tr("Bitte das Laufwerk jetzt sicher auswerfen, bevor du den XMT trennst.");
    if (r.backup) msg += "\n\n" + tr("Die bisherige Library wurde gesichert:") + "\n" + r.backup;
    if (r.patch_written) msg += "\n\n" + tr("Patch übertragen ({n} Fixtures).", { n: state.patch.length }) + (r.patch_backup ? " " + tr("Bisheriger Patch gesichert:") + "\n" + r.patch_backup : "");
    dialog.message(msg, { title: tr("Auf XMT übertragen"), kind: "info" });
  } catch (e) {
    $("xmtDialog").close();
    errorBox(e);
  } finally {
    $("xmtRefresh").disabled = false;
    $("xmtCancel").disabled = false;
  }
};
function showXmtProgress(p) {
  const bar = $("xmtBar");
  if (!bar) return;
  if (p.total > 0) {
    const pct = Math.min(100, Math.round((p.done / p.total) * 100));
    bar.classList.remove("indeterminate");
    bar.style.width = pct + "%";
    $("xmtPhase").textContent = `${p.phase} … ${pct} % (${t("{a} von {b}", { a: fmtBytes(p.done), b: fmtBytes(p.total) })})`;
  } else {
    bar.classList.add("indeterminate");
    bar.style.width = "";
    $("xmtPhase").textContent = `${p.phase} …`;
  }
}

$("btnSaveProject").onclick = async () => {
  const path = await dialog.save({ defaultPath: state.projectPath ?? t("Meine Library") + ".sflproj", filters: [{ name: t("SFL-Projekt"), extensions: ["sflproj"] }] });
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
  const path = await dialog.open({ multiple: false, filters: [{ name: t("SFL-Projekt"), extensions: ["sflproj"] }] });
  if (!path) return;
  try {
    const r = await invoke("load_project", { path });
    state.projectPath = path;
    state.excludedMfrs = new Set(r.project.excluded_manufacturers);
    state.excludedFix = new Set(r.project.excluded_fixtures.map(([m, f]) => key(m, f)));
    state.patch = r.project.patch ?? [];
    updatePatchButton();
    $("headerName").value = r.project.header_name;
    $("headerName").dispatchEvent(new Event("input"));
    setAttrs(r.attrs);
    setTree(r.tree);
    if (r.base_message) dialog.message(r.base_message + "\n\n" + t("Bitte Basis-Library manuell laden."), { title: t("Projekt"), kind: "warning" });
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
    if (!m) throw new Error(t("Range-Zeile nicht lesbar: \"{l}\" (Format: von-bis Name)", { l }));
    const from = +m[1], to = m[2] !== undefined ? +m[2] : from;
    if (from > 255 || to > 255 || to < from) throw new Error(t("Ungültiger Bereich: \"{l}\"", { l }));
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
  $("builderTitle").textContent = isEdit ? t("Fixture bearbeiten") : fx ? t("Neues Fixture (Vorlage)") : t("Neues Fixture");
  $("bMfr").value = manufacturer ?? "";
  $("bName").value = fx ? (isEdit ? fx.name : fx.name + t(" (Kopie)")) : "";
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
    return `<li data-i="${i}" class="${i === builder.cur ? "active" : ""}"><span>${esc(m.name || t("(ohne Name)"))}</span><small>${fp}ch</small></li>`;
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
      <td><input class="attr" list="attrList" value="${esc(l.attr)}" data-f="attr" placeholder="${t("Attribut")}"></td>
      <td><select data-f="bytes">${[1, 2, 3, 4].map((b) => `<option value="${b}" ${b === l.bytes ? "selected" : ""}>${RES[b]}</option>`).join("")}</select></td>
      <td><textarea data-f="ranges" rows="${Math.max(1, l.ranges.split("\n").length)}" placeholder="${t("z.B. 0-127 Aus")}">${esc(l.ranges)}</textarea></td>
      <td class="ops"><button type="button" class="small" data-op="up" title="${t("Nach oben")}">↑</button><button type="button" class="small" data-op="down" title="${t("Nach unten")}">↓</button><button type="button" class="small danger" data-op="del" title="${t("Löschen")}">✕</button></td>
    </tr>`;
  }).join("");
  $("bFootprint").textContent = t("{n} Channels", { n: addr - 1 });
  validateAttrInputs();
}
function validateAttrInputs() {
  const known = new Set(state.attrs);
  $("bChannels").querySelectorAll("input.attr").forEach((inp) => {
    inp.classList.toggle("invalid", !!inp.value && !known.has(inp.value.trim()));
    inp.title = inp.classList.contains("invalid") ? t("Attribut nicht in der Swisson-Tabelle – wird beim Export angehängt") : "";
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
  if (li) li.firstElementChild.textContent = ev.target.value || t("(ohne Name)");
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
  builder.modes.splice(builder.cur + 1, 0, { name: m.name + t(" (Kopie)"), personality: 0, logical: m.logical.map((l) => ({ ...l })) });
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
      if (!/^[0-9a-fA-F]{1,4}$/.test(v)) throw new Error(t("{label}: nur Hex-Zeichen (0-9, A-F), max. 4 Stellen", { label }));
      return parseInt(v, 16);
    };
    const names = new Set();
    const modes = builder.modes.map((m) => {
      const name = m.name.trim();
      if (!name) throw new Error(t("Jeder Mode braucht einen Namen"));
      if (names.has(name)) throw new Error(t("Mode-Name \"{name}\" kommt doppelt vor", { name }));
      names.add(name);
      if (m.logical.length === 0) throw new Error(t("Mode \"{name}\" hat keine Channels", { name }));
      if (m.logical.some((l) => !l.attr.trim())) throw new Error(t("Mode \"{name}\": jeder Channel braucht ein Attribut", { name }));
      const channels = toSfl(m.logical);
      if (channels.length > 512) throw new Error(t("Mode \"{name}\": mehr als 512 Channels", { name }));
      return { name, personality: m.personality || 0, channels };
    });
    const fixture = {
      name: $("bName").value.trim(),
      rdm_manufacturer: hex($("bRdmM").value, t("RDM Hersteller-ID")),
      rdm_model: hex($("bRdmD").value, t("RDM Modell-ID")),
      modes,
      origin: builder.origin === "gdtf" ? "gdtf" : "custom",
    };
    const manufacturer = $("bMfr").value.trim();
    if (new TextEncoder().encode(manufacturer).length > 47) throw new Error(t("Herstellername zu lang (max. 47 Byte)"));
    if (new TextEncoder().encode(fixture.name).length > 95) throw new Error(t("Fixture-Name zu lang (max. 95 Byte)"));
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

// ---------- Sprache ----------
function showDetailEmpty() {
  $("detail").innerHTML = `<div class="empty">${t("Fixture im Baum anklicken, um die Modes und Channels zu sehen.")}</div>`;
}
// Alles neu zeichnen, was vom JS gerendert wird
function refreshLanguage() {
  if (state.tree) setTree(state.tree);
  else renderTree();
  if (state.active) showFixture(state.active.manufacturer, state.active.name, state.activeMode);
  else showDetailEmpty();
  updatePatchButton();
  if ($("patchDialog").open) renderPatch();
  if ($("finder").open) {
    refreshFinderInfo();
    if ($("finderQuery").value.trim().length < 2) runFinderSearch();
    else renderFinderResults();
    if (finder.preview) showFinderPreview();
  }
  updateFinderCount();
  if ($("builder").open) renderBuilder();
}
$("lang").value = LANG;
$("lang").addEventListener("change", async () => {
  setLanguage($("lang").value);
  try {
    await invoke("set_language", { lang: LANG });
  } catch (e) {
    /* ältere Kerne ohne Sprachumschaltung */
  }
  refreshLanguage();
});

// Start
(async () => {
  translateStatic();
  showDetailEmpty();
  try {
    await invoke("set_language", { lang: LANG });
  } catch (e) {
    /* ignorieren */
  }
  try {
    setAttrs(await invoke("get_attrs"));
    setTree(await invoke("get_tree"));
  } catch (e) {
    console.error(e);
  }
})();


// ---------- Vorschau: was auf den XMT kommt ----------
function renderPreview() {
  const el = $("preview");
  const tree = state.tree;
  if (!tree || tree.manufacturers.length === 0) {
    el.innerHTML = `<div class="empty">${t("Hier erscheint alles, was ausgewählt ist und auf den XMT übertragen wird.")}</div>`;
    $("previewCount").textContent = "";
    return;
  }
  const q = $("previewSearch").value.trim().toLowerCase();
  let nm = 0, nf = 0;
  const parts = [];
  for (const m of tree.manufacturers) {
    const sel = m.fixtures.filter((f) => fixSelected(m.name, f.name));
    if (!sel.length) continue;
    nm++;
    nf += sel.length;
    const vis = q ? sel.filter((f) => m.name.toLowerCase().includes(q) || f.name.toLowerCase().includes(q)) : sel;
    if (!vis.length) continue;
    // Bei einer Suche nach Fixture-Namen aufklappen, bei Treffer im Herstellernamen zugeklappt lassen
    const open = state.previewExpanded.has(m.name) || (q && !m.name.toLowerCase().includes(q));
    parts.push(`<div class="mfr" data-m="${esc(m.name)}">
      <div class="row"><span class="caret" data-act="caret">${open ? "▾" : "▸"}</span>
        <span class="name" data-act="caret">${esc(m.name)}</span><span class="count">${sel.length}</span></div>`);
    if (open) {
      for (const f of vis) {
        const act = state.active && state.active.manufacturer === m.name && state.active.name === f.name;
        const badge = badgeHtml(f.origin);
        parts.push(`<div class="fix ${act ? "active" : ""}" data-m="${esc(m.name)}" data-f="${esc(f.name)}">
          <span class="name" data-act="show" title="${esc(f.name)}">${esc(f.name)}</span>${badge}
          <span class="modes">${f.modes} ${f.modes === 1 ? "Mode" : "Modes"}</span>
          <button class="icon small-x" data-act="remove" title="${t("Nicht übertragen")}">✕</button>
        </div>`);
      }
    }
    parts.push(`</div>`);
  }
  $("previewCount").textContent = t("{m} Hersteller · {f} Fixtures", { m: nm, f: nf });
  el.innerHTML = parts.join("") || `<div class="empty">${q ? t("Keine Treffer.") : t("Nichts ausgewählt – links Hersteller oder Fixtures anhaken.")}</div>`;
}
$("previewSearch").addEventListener("input", renderPreview);
$("preview").addEventListener("click", (ev) => {
  const act = ev.target.dataset.act;
  if (!act) return;
  if (act === "caret") {
    const name = ev.target.closest(".mfr").dataset.m;
    state.previewExpanded.has(name) ? state.previewExpanded.delete(name) : state.previewExpanded.add(name);
    renderPreview();
    return;
  }
  const row = ev.target.closest(".fix");
  const m = mfrByName(row.dataset.m);
  const f = m.fixtures.find((x) => x.name === row.dataset.f);
  if (act === "remove") toggleFix(m, f);
  else showFixture(m.name, f.name);
});

// ---------- Patch ----------
const PSEP = " — ";
let patchFx = null; // gewähltes Fixture im Hinzufügen-Bereich
let patchTimer = null;
function updatePatchButton() {
  $("btnPatch").textContent = state.patch.length ? `Patch (${state.patch.length})` : "Patch";
}
function nextFreeAddress() {
  return state.patch.reduce((mx, e) => Math.max(mx, e.address + e.footprint), 1);
}
function nextNumber() {
  return state.patch.reduce((mx, e) => Math.max(mx, e.number), 0) + 1;
}
function openPatch() {
  if (!state.tree) return errorBox(t("Zuerst eine Library laden."));
  const opts = [];
  for (const m of state.tree.manufacturers) for (const f of m.fixtures) if (fixSelected(m.name, f.name)) opts.push(`<option value="${esc(m.name + PSEP + f.name)}">`);
  $("paFixtureList").innerHTML = opts.join("");
  setAddDefaults();
  $("patchDialog").showModal();
  renderPatch();
  $("paFixture").focus();
}
$("btnPatch").onclick = openPatch;
$("patchClose").onclick = $("patchDone").onclick = () => $("patchDialog").close();

$("paFixture").addEventListener("input", async () => {
  const v = $("paFixture").value;
  const i = v.indexOf(PSEP);
  patchFx = null;
  $("paMode").innerHTML = "";
  $("paMode").disabled = true;
  $("paAdd").disabled = true;
  if (i < 0) return;
  const manufacturer = v.slice(0, i), name = v.slice(i + PSEP.length);
  const m = state.tree.manufacturers.find((x) => x.name === manufacturer);
  if (!m || !m.fixtures.some((f) => f.name === name)) return;
  try {
    const fx = await invoke("get_fixture", { manufacturer, name });
    patchFx = { manufacturer, fx };
    $("paMode").innerHTML = fx.modes.map((mo, k) => `<option value="${k}">${esc(mo.name)} (${t("{n} Kanäle", { n: mo.channels.length })})</option>`).join("");
    $("paMode").disabled = false;
    $("paAdd").disabled = false;
  } catch (e) {
    /* Eingabe noch unvollständig */
  }
});
$("paAdd").onclick = () => {
  if (!patchFx) return;
  const mode = patchFx.fx.modes[+$("paMode").value];
  const count = Math.max(1, Math.min(512, +$("paCount").value || 1));
  let addr = Math.max(1, +$("paAddr").value || nextFreeAddress());
  let num = Math.max(1, +$("paNum").value || nextNumber());
  const fp = mode.channels.length;
  if (addr + fp * count - 1 > 512) {
    return dialog.message(t("{count} × {fp} Kanäle ab Adresse {addr} passen nicht in ein Universum (max. 512).", { count, fp, addr }), { title: "Patch", kind: "warning" });
  }
  for (let i = 0; i < count; i++) {
    state.patch.push({ number: num++, manufacturer: patchFx.manufacturer, fixture: patchFx.fx.name, mode: mode.name, address: addr, footprint: fp, unknown: 1, reserved: [] });
    addr += fp;
  }
  $("paAddr").value = Math.min(512, addr);
  $("paNum").value = num;
  patchChanged();
};
function setAddDefaults() {
  $("paAddr").value = Math.min(512, nextFreeAddress());
  $("paNum").value = nextNumber();
}
function patchChanged(resetDefaults = false) {
  state.patch.sort((a, b) => a.address - b.address || a.number - b.number);
  if (resetDefaults) setAddDefaults();
  updatePatchButton();
  renderPatch();
  invoke("patch_set", { entries: state.patch });
}
function renderPatch() {
  $("patchCount").textContent = state.patch.length ? t("{n} Fixtures", { n: state.patch.length }) : "";
  $("patchEmpty").hidden = state.patch.length > 0;
  $("patchRows").innerHTML = state.patch.map((e, i) => `<tr data-i="${i}">
      <td><input type="number" class="num" data-f="number" min="1" max="65535" value="${e.number}"></td>
      <td>${esc(e.manufacturer)}</td><td>${esc(e.fixture)}</td><td>${esc(e.mode)}</td>
      <td><input type="number" class="num" data-f="address" min="1" max="512" value="${e.address}"></td>
      <td class="dmx">${e.address + e.footprint - 1}</td><td class="dmx">${e.footprint}</td>
      <td><button class="icon small-x" data-act="del" title="${t("Entfernen")}">✕</button></td></tr>`).join("");
  clearTimeout(patchTimer);
  patchTimer = setTimeout(checkPatch, 150);
}
async function checkPatch() {
  if (!state.patch.length) {
    $("patchMsgs").innerHTML = "";
    return;
  }
  const r = await invoke("patch_check", { entries: state.patch, options: exportOptions() });
  $("patchRows").querySelectorAll("tr").forEach((tr) => tr.classList.toggle("missing", r.missing.includes(+tr.dataset.i)));
  $("patchMsgs").innerHTML = [...r.errors.map((m) => `<div class="err">✕ ${esc(m)}</div>`), ...r.warnings.map((m) => `<div class="warnline">! ${esc(m)}</div>`)].join("")
    || `<div class="okline">✓ ${t("Keine Konflikte, alle Fixtures sind in der Library.")}</div>`;
}
$("patchRows").addEventListener("change", (ev) => {
  const f = ev.target.dataset.f;
  if (!f) return;
  const e = state.patch[+ev.target.closest("tr").dataset.i];
  e[f] = Math.max(1, Math.min(f === "address" ? 512 : 65535, +ev.target.value || 1));
  patchChanged();
});
$("patchRows").addEventListener("click", (ev) => {
  if (ev.target.dataset.act !== "del") return;
  state.patch.splice(+ev.target.closest("tr").dataset.i, 1);
  patchChanged(true);
});
$("patchRenumber").onclick = () => {
  state.patch.forEach((e, i) => (e.number = i + 1));
  patchChanged();
};
$("patchClear").onclick = async () => {
  if (!state.patch.length) return;
  if (!(await dialog.ask(t("Alle {n} Patch-Einträge entfernen?", { n: state.patch.length }), { title: "Patch", kind: "warning" }))) return;
  state.patch = [];
  patchChanged(true);
};
$("patchOpen").onclick = async () => {
  const path = await dialog.open({ multiple: false, filters: [{ name: "XMT Patch", extensions: ["BIN", "bin"] }] });
  if (!path) return;
  try {
    const entries = await invoke("patch_import", { path });
    if (state.patch.length && !(await dialog.ask(t("Aktuellen Patch ({a} Einträge) durch {b} Einträge aus der Datei ersetzen?", { a: state.patch.length, b: entries.length }), { title: t("Patch öffnen"), kind: "warning" }))) return;
    state.patch = entries;
    patchChanged(true);
  } catch (e) {
    errorBox(e);
  }
};
$("patchSave").onclick = async () => {
  const path = await dialog.save({ defaultPath: "PATCH.BIN", filters: [{ name: "XMT Patch", extensions: ["BIN"] }] });
  if (!path) return;
  try {
    await invoke("patch_set", { entries: state.patch });
    await invoke("patch_export", { path });
    dialog.message(t("{n} Patch-Einträge gespeichert.", { n: state.patch.length }) + "\n\n" + t("Auf dem XMT gehört die Datei als PATCH.BIN in den Ordner PATCH."), { title: "Patch", kind: "info" });
  } catch (e) {
    errorBox(e);
  }
};
