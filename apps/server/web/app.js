const root = document.getElementById("root");

async function api(path, body, method = "POST") {
  const options = body === undefined ? {} : {
    method,
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  };
  const response = await fetch(`/api/v1${path}`, options);
  const data = await response.json().catch(() => ({}));
  if (!response.ok) throw new Error(data.error || response.statusText);
  return data;
}

function show(template) {
  root.replaceChildren(document.getElementById(template).content.cloneNode(true));
}

function form(id, submit) {
  const element = document.getElementById(id);
  element.addEventListener("submit", async (event) => {
    event.preventDefault();
    const button = element.querySelector("button[type=submit]");
    button.disabled = true;
    document.getElementById("form-error").textContent = "";
    try {
      await submit();
      await boot();
    } catch (error) {
      document.getElementById("form-error").textContent = error.message;
      button.disabled = false;
    }
  });
}

const value = (id) => document.getElementById(id).value;

function showSetup() {
  show("setup-view");
  form("setup-form", () => api("/setup", {
    code: value("setup-code"),
    username: value("setup-username"),
    password: value("setup-password"),
  }));
}

function showLogin() {
  show("login-view");
  form("login-form", () => api("/login", {
    username: value("login-username"),
    password: value("login-password"),
  }));
}

const LABELS = {
  running: "Online",
  starting: "Starting...",
  stopping: "Stopping...",
  stopped: "Offline",
  crashed: "Crashed",
  creating: "Creating...",
  error: "Error",
};
const KINDS = { paper: "Paper", vanilla: "Vanilla", purpur: "Purpur", fabric: "Fabric", forge: "Forge", neoforge: "NeoForge" };
let socket = null;
let refresh = null;
let statusUpdates = 0;

function element(tag, properties = {}, children = []) {
  const node = Object.assign(document.createElement(tag), properties);
  node.append(...children);
  return node;
}

function pill(node, status) {
  node.className = `pill ${status}`;
  node.textContent = LABELS[status] || status;
  node.dataset.status = status;
}

function content(template) {
  const target = document.getElementById("content");
  target.replaceChildren(document.getElementById(template).content.cloneNode(true));
}

async function showServers() {
  content("servers-view");
  const servers = await api("/servers");
  const list = document.getElementById("server-list");
  if (servers.length === 0) {
    list.append(element("p", { className: "empty", textContent: "No servers yet" }));
  }
  for (const server of servers) {
    const status = element("span");
    pill(status, server.status);
    const detail = server.error
      ? element("span", { className: "error-text", textContent: server.error })
      : element("span", { className: "muted", textContent: server.type ? `${KINDS[server.type]} · ${server.version}` : "" });
    const ready = !["creating", "error"].includes(server.status) || server.type;
    list.append(element(ready ? "a" : "div", { className: "row", href: `#/servers/${server.name}`, id: `server-${server.name}` }, [
      element("span", { className: "name", textContent: server.name }),
      detail,
      status,
    ]));
  }
  if (servers.some((server) => server.status === "creating")) {
    refresh = setTimeout(route, 1000);
  }
  const summary = document.getElementById("resources");
  const resources = await api("/resources");
  summary.textContent =
    `Free memory: ${gigabytes(resources.free_memory_mb)} of ${gigabytes(resources.total_memory_mb)} · Free disk: ${gigabytes(resources.free_disk_mb)} of ${gigabytes(resources.total_disk_mb)}`;
}

function gigabytes(megabytes) {
  return `${(megabytes / 1024).toFixed(1)} GB`;
}

function duration(seconds) {
  if (seconds < 60) return `${seconds}s`;
  if (seconds < 3600) return `${Math.floor(seconds / 60)}m`;
  if (seconds < 86400) return `${Math.floor(seconds / 3600)}h ${Math.floor((seconds % 3600) / 60)}m`;
  return `${Math.floor(seconds / 86400)}d ${Math.floor((seconds % 86400) / 3600)}h`;
}

function chart(svg, values) {
  const top = Math.max(1, ...values);
  const points = values.map((value, index) =>
    `${values.length === 1 ? 60 : (index / (values.length - 1)) * 120},${31 - (value / top) * 30}`);
  svg.replaceChildren();
  if (points.length) {
    const line = document.createElementNS("http://www.w3.org/2000/svg", "polyline");
    line.setAttribute("points", points.join(" "));
    svg.append(line);
  }
}

let statsHours = 1;

async function showStats(name) {
  const shown = document.getElementById("stat-cpu");
  if (!shown) return;
  const stats = await api(`/servers/${name}/stats?hours=${statsHours}`);
  if (!shown.isConnected) return;
  const live = stats.live;
  const players = live?.players;
  shown.textContent = live ? `${live.cpu.toFixed(1)}%` : "Offline";
  document.getElementById("stat-memory").textContent = live ? `${live.memory_mb} MB` : "Offline";
  document.getElementById("stat-players").textContent = live ? (players ? `${players.online} / ${players.max}` : "Not answering") : "Offline";
  document.getElementById("stat-uptime").textContent = live ? duration(live.uptime) : "Offline";
  chart(document.getElementById("chart-cpu"), stats.history.map((sample) => sample.cpu));
  chart(document.getElementById("chart-memory"), stats.history.map((sample) => sample.memory_mb));
  chart(document.getElementById("chart-players"), stats.history.map((sample) => sample.players ?? 0));
  for (const button of document.querySelectorAll("#ranges button")) {
    button.classList.toggle("active", Number(button.dataset.hours) === statsHours);
  }
  refresh = setTimeout(() => showStats(name), 2000);
}

async function showPlayers(name) {
  tab("players-tab");
  const message = document.getElementById("players-message");
  const say = (text, failed = false) => {
    message.className = failed ? "message failed" : "message";
    message.textContent = text;
  };
  const send = async (player, action) => {
    try {
      say((await api(`/servers/${name}/players/${encodeURIComponent(player)}/${action}`, {})).message);
    } catch (error) {
      say(error.message, true);
    }
    clearTimeout(refresh);
    refresh = setTimeout(load, 1000);
  };
  const button = (label, id, work) => {
    const node = element("button", { type: "button", className: "small", textContent: label, id });
    node.addEventListener("click", work);
    return node;
  };
  const load = async () => {
    const state = await api(`/servers/${name}/players`);
    const list = document.getElementById("player-list");
    if (!list) return;
    const online = state.players;
    document.getElementById("players-heading").textContent = online ? `Online ${online.online} / ${online.max}` : "Online";
    const empty = !state.running ? "Start the server to see who is online" : online ? "Nobody is online" : "The server is not answering yet";
    list.replaceChildren(...(online?.names.length ? [] : [element("p", { className: "empty", textContent: empty })]));
    (online?.names ?? []).forEach((player, index) => {
      list.append(element("div", { className: "entry", id: `player-${index}` }, [
        element("span", { className: "name", textContent: player }),
        ...["kick", "ban", "op", "deop"].map((action) =>
          button(action[0].toUpperCase() + action.slice(1), `player-${index}-${action}`, () => send(player, action))),
      ]));
    });
    const whitelist = document.getElementById("whitelist-list");
    whitelist.replaceChildren(...(state.whitelist.length ? [] : [element("p", { className: "empty", textContent: "Nobody is whitelisted" })]));
    state.whitelist.forEach((player, index) => {
      whitelist.append(element("div", { className: "entry", id: `whitelisted-${index}` }, [
        element("span", { className: "name", textContent: player }),
        button("Remove", `whitelisted-${index}-remove`, () => send(player, "whitelist-remove")),
      ]));
    });
    refresh = setTimeout(load, 2000);
  };
  document.getElementById("whitelist-form").addEventListener("submit", (event) => {
    event.preventDefault();
    const input = document.getElementById("whitelist-input");
    if (input.value.trim()) send(input.value.trim(), "whitelist-add");
    input.value = "";
  });
  await load();
}

async function loadVersions() {
  const select = document.getElementById("create-version");
  const type = document.querySelector("input[name=type]:checked").value;
  select.replaceChildren(element("option", { value: "", textContent: "Loading versions..." }));
  select.disabled = true;
  try {
    const versions = await api(`/versions?type=${type}`);
    select.replaceChildren(...versions.map((version) => element("option", { value: version, textContent: version })));
    select.disabled = false;
    await checkJava();
  } catch (error) {
    select.replaceChildren(element("option", { value: "", textContent: error.message }));
  }
}

async function checkJava() {
  const version = value("create-version");
  const line = document.getElementById("create-java");
  if (!version) return;
  const java = await api(`/java?minecraft=${encodeURIComponent(version)}`);
  line.textContent = java.found === null
    ? `Java ${java.needed} needed, Java not found`
    : java.found >= java.needed
      ? `Java ${java.found} found, Minecraft ${version} needs Java ${java.needed}`
      : `Java ${java.found} found, but Minecraft ${version} needs Java ${java.needed}`;
}

function showCreate() {
  content("create-view");
  for (const radio of document.querySelectorAll("input[name=type]")) {
    radio.addEventListener("change", loadVersions);
  }
  document.getElementById("create-version").addEventListener("change", checkJava);
  const checked = (id) => document.getElementById(id).checked;
  document.getElementById("create-form").addEventListener("submit", async (event) => {
    event.preventDefault();
    const error = document.getElementById("create-error");
    error.textContent = "";
    try {
      await api("/servers", {
        name: value("create-name"),
        type: document.querySelector("input[name=type]:checked").value,
        version: value("create-version"),
        memory_mb: Number(value("create-memory")),
        eula: checked("create-eula"),
        settings: {
          gamemode: value("create-gamemode"),
          difficulty: value("create-difficulty"),
          pvp: checked("create-pvp"),
          whitelist: checked("create-whitelist"),
          online_mode: checked("create-online-mode"),
          view_distance: Number(value("create-view-distance")),
          simulation_distance: Number(value("create-simulation-distance")),
        },
      });
      location.hash = "#/servers";
    } catch (failure) {
      error.textContent = failure.message;
    }
  });
  loadVersions();
}

function actionsFor(status) {
  if (status === "running" || status === "starting") return ["stop", "restart"];
  if (status === "stopping") return ["kill"];
  return ["start"];
}

function renderActions(name, status) {
  const box = document.getElementById("server-actions");
  if (!box) return;
  pill(document.getElementById("server-status"), status);
  box.replaceChildren(...actionsFor(status).map((action) => {
    const button = element("button", {
      id: `action-${action}`,
      textContent: action[0].toUpperCase() + action.slice(1),
      className: action === "start" ? "" : "ghost",
    });
    button.addEventListener("click", async () => {
      document.getElementById("action-error").textContent = "";
      try {
        const before = statusUpdates;
        const server = await api(`/servers/${name}/${action}`, {});
        if (statusUpdates === before) renderActions(name, server.status);
      } catch (error) {
        document.getElementById("action-error").textContent = error.message;
      }
    });
    return button;
  }));
}

function logLine(line) {
  const log = document.getElementById("console-log");
  if (!log) return;
  const kind = line.startsWith(">") ? "sent" : line.startsWith("!") ? "warn" : "";
  log.append(element("div", { className: kind, textContent: line }));
  while (log.childElementCount > 1000) log.firstChild.remove();
  log.scrollTop = log.scrollHeight;
}

const GAME = ["gamemode", "difficulty", "pvp", "white-list", "online-mode", "view-distance", "simulation-distance"];
const GENERAL = ["motd", "max-players", "server-port"];
const DEFAULTS = { motd: "A Minecraft Server", "max-players": "20", "server-port": "25565" };
const OPTIONS = {
  gamemode: ["survival", "creative", "adventure", "spectator"],
  difficulty: ["peaceful", "easy", "normal", "hard"],
};

function field(key, current) {
  let input;
  if (OPTIONS[key]) {
    input = element("select", {}, OPTIONS[key].map((option) => element("option", { value: option, textContent: option })));
    input.value = current;
  } else if (current === "true" || current === "false") {
    input = element("input", { type: "checkbox", checked: current === "true" });
  } else {
    input = element("input", { value: current });
  }
  input.id = `prop-${key}`;
  input.dataset.key = key;
  return element("label", { className: "pair" }, [key, input]);
}

async function showSettings(name) {
  tab("settings-tab");
  const pairs = await api(`/servers/${name}/properties`);
  const values = new Map(pairs);
  const fill = (target, keys) => document.getElementById(target).append(...keys.map((key) => field(key, values.get(key) ?? DEFAULTS[key] ?? "")));
  fill("settings-game", GAME.filter((key) => values.has(key)));
  fill("settings-general", GENERAL);
  fill("settings-other", pairs.map(([key]) => key).filter((key) => !GAME.includes(key) && !GENERAL.includes(key)));
  document.getElementById("settings-form").addEventListener("submit", async (event) => {
    event.preventDefault();
    const message = document.getElementById("settings-message");
    const changes = [...document.querySelectorAll("[data-key]")].map((input) => [
      input.dataset.key,
      input.type === "checkbox" ? String(input.checked) : input.value,
    ]);
    try {
      const result = await api(`/servers/${name}/properties`, { changes }, "PUT");
      message.className = "message";
      message.textContent = result.message;
    } catch (error) {
      message.className = "message failed";
      message.textContent = error.message;
    }
  });
}

async function showLogs(name, chosen) {
  tab("logs-tab");
  const files = await api(`/servers/${name}/logs`);
  const empty = document.getElementById("log-empty");
  if (files.length === 0) {
    empty.textContent = "No logs yet. Start the server to create latest.log";
    return;
  }
  const open = async (file) => {
    for (const button of document.querySelectorAll("#log-files button")) {
      button.classList.toggle("active", button.dataset.file === file);
    }
    const response = await fetch(`/api/v1/servers/${name}/logs/${encodeURIComponent(file)}`);
    document.getElementById("log-text").textContent = await response.text();
  };
  document.getElementById("log-files").append(...files.map((file, index) => {
    const button = element("button", { id: `log-file-${index}`, type: "button", textContent: file });
    button.dataset.file = file;
    button.addEventListener("click", () => open(file));
    return button;
  }));
  await open(chosen || files[0]);
}

function ask(message, value, label) {
  const form = document.getElementById("ask");
  const input = document.getElementById("ask-input");
  document.getElementById("ask-message").textContent = message;
  document.getElementById("ask-submit").textContent = label;
  input.hidden = value === null;
  input.value = value ?? "";
  form.hidden = false;
  if (value !== null) input.focus();
  return new Promise((resolve) => {
    const finish = (answer) => {
      form.hidden = true;
      form.onsubmit = null;
      document.getElementById("ask-cancel").onclick = null;
      resolve(answer);
    };
    form.onsubmit = (event) => {
      event.preventDefault();
      finish(value === null ? true : input.value.trim());
    };
    document.getElementById("ask-cancel").onclick = () => finish(null);
  });
}

async function overwriting(attempt) {
  try {
    return await attempt(false);
  } catch (error) {
    if (!error.message.endsWith("already exists")) throw error;
    const replace = await ask(`${error.message.replace(/ already exists$/, "")} already exists. Replace it?`, null, "Replace");
    return replace ? attempt(true) : null;
  }
}

function size(bytes) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 ** 3) return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
  return `${(bytes / 1024 ** 3).toFixed(1)} GB`;
}

const joinPath = (folder, file) => (folder ? `${folder}/${file}` : file);
const filesLink = (name, path) => `#/servers/${name}/files?path=${encodeURIComponent(path)}`;

function crumbs(target, name, path) {
  const nav = document.getElementById(target);
  nav.append(element("a", { href: filesLink(name, ""), textContent: "server" }));
  let current = "";
  for (const part of path.split("/").filter(Boolean)) {
    current = joinPath(current, part);
    nav.append(element("span", { textContent: "/" }), element("a", { href: filesLink(name, current), textContent: part }));
  }
}

async function showFiles(name, folder) {
  tab("files-tab");
  crumbs("files-path", name, folder);
  const base = `/servers/${name}/files`;
  const error = document.getElementById("files-error");
  const entries = await api(`${base}?path=${encodeURIComponent(folder)}`);
  const reload = () => showFiles(name, folder);
  const run = async (work) => {
    error.textContent = "";
    try {
      if ((await work()) !== null) await reload();
    } catch (failure) {
      error.textContent = failure.message;
    }
  };
  const list = document.getElementById("file-list");
  if (entries.length === 0) list.append(element("p", { className: "empty", textContent: "This folder is empty" }));
  entries.forEach((entry, index) => {
    const path = joinPath(folder, entry.name);
    const open = element("span", { className: `name${entry.folder ? " folder" : ""}`, textContent: entry.name });
    open.addEventListener("click", () => {
      location.hash = entry.folder ? filesLink(name, path) : `#/servers/${name}/edit?path=${encodeURIComponent(path)}`;
    });
    const action = (label, work) => {
      const button = element("button", { type: "button", className: "small", textContent: label, id: `entry-${index}-${label.toLowerCase()}` });
      button.addEventListener("click", () => run(work));
      return button;
    };
    const transfer = (mode, label) => action(label, async () => {
      const target = await ask(`${label} ${entry.name} to folder`, folder, label);
      if (target === null) return null;
      return overwriting((overwrite) => api(`${base}/transfer`, { from: path, folder: target, mode, overwrite }));
    });
    list.append(element("div", { className: "entry", id: `entry-${index}` }, [
      open,
      element("span", { className: "muted size", textContent: entry.folder ? "" : size(entry.size) }),
      action("Rename", async () => {
        const to = await ask(`Rename ${entry.name} to`, entry.name, "Rename");
        if (to === null || to === entry.name) return null;
        return overwriting((overwrite) => api(`${base}/rename`, { from: path, to, overwrite }));
      }),
      transfer("move", "Move"),
      transfer("copy", "Copy"),
      element("a", { className: "small", id: `entry-${index}-download`, textContent: "Download", href: `/api/v1${base}/download?path=${encodeURIComponent(path)}`, download: "" }),
      action("Delete", async () => {
        const sure = await ask(`Delete ${entry.name}${entry.folder ? " and everything in it" : ""}? This cannot be undone.`, null, "Delete");
        return sure ? api(`${base}?path=${encodeURIComponent(path)}`, {}, "DELETE") : null;
      }),
    ]));
  });
  document.getElementById("files-new-folder").addEventListener("click", () => run(async () => {
    const folderName = await ask("New folder name", "", "Create");
    return folderName ? api(`${base}/folder`, { path: joinPath(folder, folderName) }) : null;
  }));
  const upload = (files) => run(async () => {
    for (const file of files) {
      const send = async (overwrite) => {
        const query = new URLSearchParams({ folder, file: file.name, overwrite });
        const response = await fetch(`/api/v1${base}/upload?${query}`, { method: "POST", body: file });
        const data = await response.json().catch(() => ({}));
        if (!response.ok) throw new Error(data.error || response.statusText);
        return data;
      };
      await overwriting(send);
    }
  });
  const input = document.getElementById("files-input");
  document.getElementById("files-upload").addEventListener("click", () => input.click());
  input.addEventListener("change", () => upload([...input.files]));
  list.addEventListener("dragover", (event) => {
    event.preventDefault();
    list.classList.add("over");
  });
  list.addEventListener("dragleave", () => list.classList.remove("over"));
  list.addEventListener("drop", (event) => {
    event.preventDefault();
    list.classList.remove("over");
    upload([...event.dataTransfer.files]);
  });
}

async function showEditor(name, path) {
  tab("editor-tab");
  const parts = path.split("/");
  const file = parts.pop();
  crumbs("editor-path", name, parts.join("/"));
  document.getElementById("editor-path").append(element("span", { textContent: "/" }), element("strong", { textContent: file }));
  const url = `/api/v1/servers/${name}/files/text?path=${encodeURIComponent(path)}`;
  const text = document.getElementById("editor-text");
  const message = document.getElementById("editor-message");
  const save = document.getElementById("editor-save");
  const response = await fetch(url);
  if (!response.ok) {
    const data = await response.json().catch(() => ({}));
    text.hidden = true;
    save.replaceWith(element("a", { className: "button", id: "editor-download", textContent: "Download", href: `/api/v1/servers/${name}/files/download?path=${encodeURIComponent(path)}`, download: "" }));
    message.className = "message failed";
    message.textContent = data.error || response.statusText;
    return;
  }
  text.value = await response.text();
  save.addEventListener("click", async () => {
    const result = await fetch(url, { method: "PUT", body: text.value });
    const data = await result.json().catch(() => ({}));
    message.className = result.ok ? "message" : "message failed";
    message.textContent = result.ok ? data.message : data.error || result.statusText;
  });
}

async function showBackups(name) {
  tab("backups-tab");
  const base = `/servers/${name}/backups`;
  const message = document.getElementById("backups-message");
  const list = document.getElementById("backup-list");
  const say = (text, failed = false) => {
    message.className = failed ? "message failed" : "message";
    message.textContent = text;
  };
  const refresh = async () => {
    const backups = await api(base);
    list.replaceChildren();
    if (backups.length === 0) list.append(element("p", { className: "empty", textContent: "No backups yet" }));
    backups.forEach((backup, index) => {
      const action = (label, work) => {
        const button = element("button", { type: "button", className: "small", textContent: label, id: `backup-${index}-${label.toLowerCase()}` });
        button.addEventListener("click", work);
        return button;
      };
      list.append(element("div", { className: "entry", id: `backup-${index}` }, [
        element("span", { className: "name", textContent: backup.name }),
        element("span", { className: "muted size", textContent: size(backup.size) }),
        action("Restore", async () => {
          const sure = await ask(`Restore ${backup.name}? The current state is saved as a new backup first.`, null, "Restore");
          if (!sure) return;
          say("Restoring...");
          try {
            const result = await api(`${base}/${encodeURIComponent(backup.name)}/restore`, {});
            say(`Restored ${backup.name}. The previous state is backup ${result.safety}`);
          } catch (error) {
            say(error.message, true);
          }
          await refresh();
        }),
        action("Delete", async () => {
          const sure = await ask(`Delete backup ${backup.name}? This cannot be undone.`, null, "Delete");
          if (!sure) return;
          try {
            await api(`${base}/${encodeURIComponent(backup.name)}`, {}, "DELETE");
            say(`Deleted ${backup.name}`);
          } catch (error) {
            say(error.message, true);
          }
          await refresh();
        }),
      ]));
    });
  };
  document.getElementById("backup-create").addEventListener("click", async () => {
    say("Creating backup...");
    try {
      const backup = await api(base, {});
      say(`Created backup ${backup.name}`);
    } catch (error) {
      say(error.message, true);
    }
    await refresh();
  });
  await refresh();
}

async function showPlugins(name) {
  tab("plugins-tab");
  const base = `/servers/${name}/plugins`;
  const message = document.getElementById("plugins-message");
  const list = document.getElementById("plugin-list");
  const say = (text, failed = false) => {
    message.className = failed ? "message failed" : "message";
    message.textContent = text;
  };
  const run = async (work) => {
    try {
      const result = await work();
      if (result?.message) say(result.message);
    } catch (error) {
      say(error.message, true);
    }
    await refresh();
  };
  const refresh = async () => {
    const plugins = await api(base);
    list.replaceChildren();
    if (plugins.length === 0) list.append(element("p", { className: "empty", textContent: "No plugins yet" }));
    plugins.forEach((plugin, index) => {
      const action = (label, work) => {
        const button = element("button", { type: "button", className: "small", textContent: label, id: `plugin-${index}-${label.toLowerCase()}` });
        button.addEventListener("click", () => run(work));
        return button;
      };
      const path = `${base}/${encodeURIComponent(plugin.name)}`;
      list.append(element("div", { className: plugin.enabled ? "entry" : "entry off", id: `plugin-${index}` }, [
        element("span", { className: "name", textContent: plugin.name }),
        element("span", { className: "muted", textContent: plugin.enabled ? "Enabled" : "Disabled" }),
        element("span", { className: "muted size", textContent: size(plugin.size) }),
        plugin.enabled
          ? action("Disable", () => api(`${path}/disable`, {}))
          : action("Enable", () => api(`${path}/enable`, {})),
        action("Delete", async () => {
          const sure = await ask(`Delete plugin ${plugin.name}? This cannot be undone.`, null, "Delete");
          return sure ? api(path, {}, "DELETE") : null;
        }),
      ]));
    });
  };
  const input = document.getElementById("plugin-input");
  document.getElementById("plugin-upload").addEventListener("click", () => input.click());
  input.addEventListener("change", () => run(async () => {
    let last = null;
    for (const file of input.files) {
      const send = async (overwrite) => {
        const query = new URLSearchParams({ file: file.name, overwrite });
        const response = await fetch(`/api/v1${base}?${query}`, { method: "POST", body: file });
        const data = await response.json().catch(() => ({}));
        if (!response.ok) throw new Error(data.error || response.statusText);
        return data;
      };
      last = (await overwriting(send)) ?? last;
    }
    input.value = "";
    return last;
  }));
  await refresh();
}

function tab(template) {
  document.getElementById("tab").replaceChildren(document.getElementById(template).content.cloneNode(true));
}

async function showServer(name, view = "console", path = "") {
  content("server-view");
  const server = await api(`/servers/${name}`);
  document.getElementById("server-name").textContent = server.name;
  document.getElementById("server-kind").textContent = `${KINDS[server.type]} ${server.version} · ${server.memory_mb} MB RAM · port ${server.port}`;
  document.getElementById("tab-plugins").hidden = !["paper", "purpur"].includes(server.type);
  for (const link of document.querySelectorAll("#server-tabs a")) {
    const target = link.dataset.tab;
    link.href = target === "console" ? `#/servers/${name}` : `#/servers/${name}/${target}`;
    link.classList.toggle("active", target === view || (target === "files" && view === "edit"));
  }
  const pages = { settings: showSettings, logs: showLogs, files: showFiles, edit: showEditor, backups: showBackups, players: showPlayers, plugins: showPlugins };
  if (pages[view]) {
    renderActions(name, server.status);
    return pages[view](name, path);
  }
  tab("console-tab");
  renderActions(name, server.status);
  for (const button of document.querySelectorAll("#ranges button")) {
    button.addEventListener("click", () => {
      statsHours = Number(button.dataset.hours);
      clearTimeout(refresh);
      showStats(name);
    });
  }
  showStats(name);
  const scheme = location.protocol === "https:" ? "wss" : "ws";
  socket = new WebSocket(`${scheme}://${location.host}/ws/servers/${name}`);
  socket.addEventListener("message", (event) => {
    const data = JSON.parse(event.data);
    if (data.log !== undefined) logLine(data.log);
    if (data.status !== undefined) {
      statusUpdates += 1;
      renderActions(name, data.status);
    }
  });
  const open = socket;
  document.getElementById("console-form").addEventListener("submit", (event) => {
    event.preventDefault();
    const input = document.getElementById("console-input");
    if (input.value.trim() && open.readyState === WebSocket.OPEN) {
      open.send(JSON.stringify({ command: input.value }));
    }
    input.value = "";
  });
}

async function route() {
  if (socket) {
    socket.close();
    socket = null;
  }
  clearTimeout(refresh);
  const [address, query] = location.hash.split("?");
  const [, page, name, view] = address.split("/");
  const path = new URLSearchParams(query).get("path") ?? "";
  try {
    if (page === "create") showCreate();
    else if (page === "servers" && name) await showServer(decodeURIComponent(name), view, path);
    else await showServers();
  } catch (error) {
    if (error.message === "Sign in first") return boot();
    document.getElementById("content").replaceChildren(element("p", { className: "error", textContent: error.message }));
  }
}

function showApp(user) {
  show("app-view");
  document.getElementById("user-name").textContent = user;
  document.getElementById("logout").addEventListener("click", async () => {
    await api("/logout", {});
    await boot();
  });
  route();
}

window.addEventListener("hashchange", () => {
  if (document.getElementById("content")) route();
});

async function boot() {
  const status = await api("/status");
  if (status.setup) showSetup();
  else if (!status.user) showLogin();
  else showApp(status.user);
}

boot();
