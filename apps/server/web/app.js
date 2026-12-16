const root = document.getElementById("root");

async function api(path, body) {
  const options = body === undefined ? {} : {
    method: "POST",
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
    list.append(element("a", { className: "row", href: `#/servers/${server.name}`, id: `server-${server.name}` }, [
      element("span", { className: "name", textContent: server.name }),
      element("span", { className: "muted", textContent: `${KINDS[server.type]} · ${server.version}` }),
      status,
    ]));
  }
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

async function showServer(name) {
  content("server-view");
  const server = await api(`/servers/${name}`);
  document.getElementById("server-name").textContent = server.name;
  document.getElementById("server-kind").textContent = `${KINDS[server.type]} ${server.version} · ${server.memory_mb} MB RAM · port ${server.port}`;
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
  const [, page, name] = location.hash.split("/");
  try {
    if (page === "servers" && name) await showServer(decodeURIComponent(name));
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
