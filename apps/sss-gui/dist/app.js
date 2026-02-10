const $ = (id) => document.getElementById(id);

const state = {
  items: [],
  selectedId: null,
  running: false,
};

const invoke = window.__TAURI__?.tauri?.invoke ?? mockInvoke;

const elements = {
  list: $("snapshot-list"),
  empty: $("empty-state"),
  statusText: $("status-text"),
  statusDot: $("status-dot"),
  newName: $("new-name"),
  newNote: $("new-note"),
  filterInput: $("filter-input"),
  sortSelect: $("sort-select"),
  orderSelect: $("order-select"),
  pinnedOnly: $("pinned-only"),
  detailTitle: $("detail-title"),
  detailSubtitle: $("detail-subtitle"),
  detailCreated: $("detail-created"),
  detailSize: $("detail-size"),
  detailSession: $("detail-session"),
  detailAutosave: $("detail-autosave"),
  detailName: $("detail-name"),
  detailNote: $("detail-note"),
  detailPinned: $("detail-pinned"),
  btnSnapshot: $("btn-snapshot"),
  btnSnapshotReset: $("btn-snapshot-reset"),
  btnRefresh: $("btn-refresh"),
  btnRestore: $("btn-restore"),
  btnOpen: $("btn-open"),
  btnSaveMeta: $("btn-save-meta"),
  btnReset: $("btn-reset"),
  btnClose: $("btn-close"),
  btnDelete: $("btn-delete"),
};

function formatSize(bytes) {
  if (bytes >= 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024 / 1024).toFixed(1)} GB`;
  if (bytes >= 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${bytes} B`;
}

function formatDate(iso) {
  if (!iso) return "-";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString();
}

function setStatus(running) {
  state.running = running;
  elements.statusText.textContent = running ? "Sublime running" : "Sublime stopped";
  elements.statusDot.style.background = running ? "#ff9f43" : "#6cc04a";
  elements.statusDot.style.boxShadow = running
    ? "0 0 0 4px rgba(255, 159, 67, 0.2)"
    : "0 0 0 4px rgba(108, 192, 74, 0.2)";
  elements.btnRestore.disabled = running;
  elements.btnReset.disabled = running;
}

async function refreshAll() {
  await Promise.all([loadStatus(), loadList()]);
  renderList();
  renderDetail();
}

async function loadStatus() {
  try {
    const status = await invoke("get_status");
    setStatus(status.running);
  } catch (err) {
    console.error(err);
    elements.statusText.textContent = "Status error";
  }
}

async function loadList() {
  try {
    state.items = await invoke("list_snapshots");
  } catch (err) {
    console.error(err);
    state.items = [];
  }
}

function currentSelection() {
  return state.items.find((item) => item.id === state.selectedId) ?? null;
}

function renderList() {
  const filter = elements.filterInput.value.trim().toLowerCase();
  const pinnedOnly = elements.pinnedOnly.checked;
  const sort = elements.sortSelect.value;
  const order = elements.orderSelect.value;

  let items = [...state.items];
  if (pinnedOnly) {
    items = items.filter((item) => item.pinned);
  }
  if (filter) {
    items = items.filter((item) => {
      const name = (item.name ?? "").toLowerCase();
      const dir = (item.dir ?? "").toLowerCase();
      return name.includes(filter) || dir.includes(filter);
    });
  }

  items.sort((a, b) => {
    let result = 0;
    if (sort === "name") {
      result = (a.name ?? "").localeCompare(b.name ?? "");
    } else if (sort === "size") {
      const sizeA = a.session_size + a.autosave_size;
      const sizeB = b.session_size + b.autosave_size;
      result = sizeA - sizeB;
    } else {
      result = new Date(a.created_at).getTime() - new Date(b.created_at).getTime();
    }
    return order === "asc" ? result : -result;
  });

  elements.list.innerHTML = "";
  items.forEach((item, index) => {
    const node = document.createElement("div");
    node.className = "list-item" + (item.id === state.selectedId ? " selected" : "");
    node.style.setProperty("--i", index);
    node.innerHTML = `
      <div>
        <div class="title">${item.name ?? "(unnamed)"}</div>
        <div class="subtitle">${formatDate(item.created_at)}</div>
      </div>
      <div class="badge">${item.pinned ? "Pinned" : ""}</div>
    `;
    node.addEventListener("click", () => {
      state.selectedId = item.id;
      renderList();
      renderDetail();
    });
    elements.list.appendChild(node);
  });

  elements.empty.style.display = items.length ? "none" : "block";
}

function renderDetail() {
  const item = currentSelection();
  if (!item) {
    elements.detailTitle.textContent = "Select a snapshot";
    elements.detailSubtitle.textContent = "Choose from the list to view details.";
    elements.detailCreated.textContent = "-";
    elements.detailSize.textContent = "-";
    elements.detailSession.textContent = "-";
    elements.detailAutosave.textContent = "-";
    elements.detailName.value = "";
    elements.detailNote.value = "";
    elements.detailPinned.checked = false;
    elements.btnRestore.disabled = true;
    elements.btnOpen.disabled = true;
    elements.btnSaveMeta.disabled = true;
    elements.btnDelete.disabled = true;
    return;
  }

  elements.detailTitle.textContent = item.name ?? "(unnamed)";
  elements.detailSubtitle.textContent = item.dir;
  elements.detailCreated.textContent = formatDate(item.created_at);
  elements.detailSize.textContent = formatSize(item.session_size + item.autosave_size);
  elements.detailSession.textContent = item.session_exists ? "Present" : "Missing";
  elements.detailAutosave.textContent = item.autosave_exists ? "Present" : "Missing";
  elements.detailName.value = item.name ?? "";
  elements.detailNote.value = item.note ?? "";
  elements.detailPinned.checked = item.pinned;
  elements.btnRestore.disabled = state.running;
  elements.btnOpen.disabled = false;
  elements.btnSaveMeta.disabled = false;
  elements.btnDelete.disabled = false;
}

async function runAction(action) {
  try {
    await action();
    await refreshAll();
  } catch (err) {
    console.error(err);
    alert(err?.toString?.() ?? "Action failed");
  }
}

function bindEvents() {
  elements.btnRefresh.addEventListener("click", () => refreshAll());
  elements.filterInput.addEventListener("input", () => renderList());
  elements.sortSelect.addEventListener("change", () => renderList());
  elements.orderSelect.addEventListener("change", () => renderList());
  elements.pinnedOnly.addEventListener("change", () => renderList());

  elements.btnSnapshot.addEventListener("click", () => {
    runAction(() =>
      invoke("snapshot_now", {
        name: elements.newName.value || null,
        note: elements.newNote.value || null,
        reset: false,
        restart: false,
      })
    );
  });

  elements.btnSnapshotReset.addEventListener("click", () => {
    runAction(() =>
      invoke("snapshot_now", {
        name: elements.newName.value || null,
        note: elements.newNote.value || null,
        reset: true,
        restart: false,
      })
    );
  });

  elements.btnRestore.addEventListener("click", () => {
    const item = currentSelection();
    if (!item) return;
    runAction(() =>
      invoke("restore_snapshot_cmd", {
        snapshotIdOrName: item.id,
        restart: false,
        force: false,
        timeoutMs: null,
      })
    );
  });

  elements.btnReset.addEventListener("click", () => {
    if (state.running) return;
    runAction(() => invoke("reset_cmd", { restart: false, force: false, timeoutMs: null }));
  });

  elements.btnOpen.addEventListener("click", () => {
    const item = currentSelection();
    if (!item) return;
    runAction(() => invoke("open_snapshot_dir", { snapshotIdOrName: item.id }));
  });

  elements.btnSaveMeta.addEventListener("click", () => {
    const item = currentSelection();
    if (!item) return;
    runAction(async () => {
      await invoke("update_name", { snapshotIdOrName: item.id, name: elements.detailName.value });
      await invoke("update_note", { snapshotIdOrName: item.id, note: elements.detailNote.value });
      await invoke("update_pin", { snapshotIdOrName: item.id, pinned: elements.detailPinned.checked });
    });
  });

  elements.btnDelete.addEventListener("click", () => {
    const item = currentSelection();
    if (!item) return;
    const ok = confirm("Delete this snapshot? This cannot be undone.");
    if (!ok) return;
    runAction(() => invoke("delete_snapshot", { snapshotIdOrName: item.id, force: item.pinned }));
  });

  elements.btnClose.addEventListener("click", () => {
    runAction(() => invoke("close_cmd", { force: false, timeoutMs: 5000 }));
  });
}

async function init() {
  bindEvents();
  await refreshAll();
}

init();

async function mockInvoke(command) {
  if (command === "get_status") return { running: false };
  if (command === "list_snapshots") {
    return [
      {
        id: "demo-1",
        name: "before_cleanup",
        note: "work in progress",
        created_at: new Date().toISOString(),
        pinned: true,
        session_size: 234567,
        autosave_size: 12345,
        session_exists: true,
        autosave_exists: true,
        dir: "C:/Snapshots/2026-02-10_121500__before_cleanup",
        created_while_sublime_running: false,
      },
      {
        id: "demo-2",
        name: "after_release",
        note: "",
        created_at: new Date(Date.now() - 3600 * 1000).toISOString(),
        pinned: false,
        session_size: 34567,
        autosave_size: 4567,
        session_exists: true,
        autosave_exists: true,
        dir: "C:/Snapshots/2026-02-10_101500__after_release",
        created_while_sublime_running: true,
      },
    ];
  }
  return null;
}
