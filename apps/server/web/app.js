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
        const server = await api(`/servers/${name}/${action}`, {});
        renderActions(name, server.status);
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
  await open(chosen ?? files[0]);
}

function tab(template) {
  document.getElementById("tab").replaceChildren(document.getElementById(template).content.cloneNode(true));
}

async function showServer(name, view = "console") {
  content("server-view");
  const server = await api(`/servers/${name}`);
  document.getElementById("server-name").textContent = server.name;
  document.getElementById("server-kind").textContent = `${KINDS[server.type]} ${server.version} · ${server.memory_mb} MB RAM · port ${server.port}`;
  for (const link of document.querySelectorAll("#server-tabs a")) {
    const target = link.dataset.tab;
    link.href = target === "console" ? `#/servers/${name}` : `#/servers/${name}/${target}`;
    link.classList.toggle("active", target === view);
  }
  if (view === "settings" || view === "logs") {
    renderActions(name, server.status);
    return view === "settings" ? showSettings(name) : showLogs(name);
  }
  tab("console-tab");
  renderActions(name, server.status);
  const scheme = location.protocol === "https:" ? "wss" : "ws";
  socket = new WebSocket(`${scheme}://${location.host}/ws/servers/${name}`);
  socket.addEventListener("message", (event) => {
    const data = JSON.parse(event.data);
    if (data.log !== undefined) logLine(data.log);
    if (data.status !== undefined) renderActions(name, data.status);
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
  const [, page, name, view] = location.hash.split("/");
  try {
    if (page === "create") showCreate();
    else if (page === "servers" && name) await showServer(decodeURIComponent(name), view);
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
