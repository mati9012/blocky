const root = document.getElementById("root");

const ICONS = {
  "activity": '<path d="M22 12h-2.48a2 2 0 0 0-1.93 1.46l-2.35 8.36a.25.25 0 0 1-.48 0L9.24 2.18a.25.25 0 0 0-.48 0l-2.35 8.36A2 2 0 0 1 4.49 12H2"/>',
  "bell": '<path d="M10.268 21a2 2 0 0 0 3.464 0"/><path d="M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326"/>',
  "triangle-alert": '<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"/><path d="M12 9v4"/><path d="M12 17h.01"/>',
  "house": '<path d="M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8"/><path d="M3 10a2 2 0 0 1 .709-1.528l7-6a2 2 0 0 1 2.582 0l7 6A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  "settings": '<path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915"/><circle cx="12" cy="12" r="3"/>',
  "plus": '<path d="M5 12h14"/><path d="M12 5v14"/>',
  "layout-dashboard": '<rect width="7" height="9" x="3" y="3" rx="1"/><rect width="7" height="5" x="14" y="3" rx="1"/><rect width="7" height="9" x="14" y="12" rx="1"/><rect width="7" height="5" x="3" y="16" rx="1"/>',
  "square-terminal": '<path d="m7 11 2-2-2-2"/><path d="M11 13h4"/><rect width="18" height="18" x="3" y="3" rx="2" ry="2"/>',
  "users": '<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><path d="M16 3.128a4 4 0 0 1 0 7.744"/><path d="M22 21v-2a4 4 0 0 0-3-3.87"/><circle cx="9" cy="7" r="4"/>',
  "puzzle": '<path d="M15.39 4.39a1 1 0 0 0 1.68-.474 2.5 2.5 0 1 1 3.014 3.015 1 1 0 0 0-.474 1.68l1.683 1.682a2.414 2.414 0 0 1 0 3.414L19.61 15.39a1 1 0 0 1-1.68-.474 2.5 2.5 0 1 0-3.014 3.015 1 1 0 0 1 .474 1.68l-1.683 1.682a2.414 2.414 0 0 1-3.414 0L8.61 19.61a1 1 0 0 0-1.68.474 2.5 2.5 0 1 1-3.014-3.015 1 1 0 0 0 .474-1.68l-1.683-1.682a2.414 2.414 0 0 1 0-3.414L4.39 8.61a1 1 0 0 1 1.68.474 2.5 2.5 0 1 0 3.014-3.015 1 1 0 0 1-.474-1.68l1.683-1.682a2.414 2.414 0 0 1 3.414 0z"/>',
  "folder": '<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>',
  "scroll-text": '<path d="M15 12h-5"/><path d="M15 8h-5"/><path d="M19 17V5a2 2 0 0 0-2-2H4"/><path d="M8 21h12a2 2 0 0 0 2-2v-1a1 1 0 0 0-1-1H11a1 1 0 0 0-1 1v1a2 2 0 1 1-4 0V5a2 2 0 1 0-4 0v2a1 1 0 0 0 1 1h3"/>',
  "database-backup": '<ellipse cx="12" cy="5" rx="9" ry="3"/><path d="M3 12a9 3 0 0 0 5 2.69"/><path d="M21 9.3V5"/><path d="M3 5v14a9 3 0 0 0 6.47 2.88"/><path d="M12 12v4h4"/><path d="M13 20a5 5 0 0 0 9-3 4.5 4.5 0 0 0-4.5-4.5c-1.33 0-2.54.54-3.41 1.41L12 16"/>',
  "server": '<rect width="20" height="8" x="2" y="2" rx="2" ry="2"/><rect width="20" height="8" x="2" y="14" rx="2" ry="2"/><line x1="6" x2="6.01" y1="6" y2="6"/><line x1="6" x2="6.01" y1="18" y2="18"/>',
  "play": '<path d="M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z"/>',
  "square": '<rect width="18" height="18" x="3" y="3" rx="2"/>',
  "memory-stick": '<path d="M12 12v-2"/><path d="M12 18v-2"/><path d="M16 12v-2"/><path d="M16 18v-2"/><path d="M2 11h1.5"/><path d="M20 18v-2"/><path d="M20.5 11H22"/><path d="M4 18v-2"/><path d="M8 12v-2"/><path d="M8 18v-2"/><rect x="2" y="6" width="20" height="10" rx="2"/>',
  "rotate-cw": '<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/>',
  "octagon-x": '<path d="m15 9-6 6"/><path d="M2.586 16.726A2 2 0 0 1 2 15.312V8.688a2 2 0 0 1 .586-1.414l4.688-4.688A2 2 0 0 1 8.688 2h6.624a2 2 0 0 1 1.414.586l4.688 4.688A2 2 0 0 1 22 8.688v6.624a2 2 0 0 1-.586 1.414l-4.688 4.688a2 2 0 0 1-1.414.586H8.688a2 2 0 0 1-1.414-.586z"/><path d="m9 9 6 6"/>',
  "copy": '<rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>',
  "arrow-left": '<path d="m12 19-7-7 7-7"/><path d="M19 12H5"/>',
  "message-circle": '<path d="M2.992 16.342a2 2 0 0 1 .094 1.167l-1.065 3.29a1 1 0 0 0 1.236 1.168l3.413-.998a2 2 0 0 1 1.099.092 10 10 0 1 0-4.777-4.719"/>',
  "sun": '<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>',
  "moon": '<path d="M20.985 12.486a9 9 0 1 1-9.473-9.472c.405-.022.617.46.402.803a6 6 0 0 0 8.268 8.268c.344-.215.825-.004.803.401"/>',
  "log-out": '<path d="m16 17 5-5-5-5"/><path d="M21 12H9"/><path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4"/>',
  "cpu": '<path d="M12 20v2"/><path d="M12 2v2"/><path d="M17 20v2"/><path d="M17 2v2"/><path d="M2 12h2"/><path d="M2 17h2"/><path d="M2 7h2"/><path d="M20 12h2"/><path d="M20 17h2"/><path d="M20 7h2"/><path d="M7 20v2"/><path d="M7 2v2"/><rect x="4" y="4" width="16" height="16" rx="2"/><rect x="8" y="8" width="8" height="8" rx="1"/>',
  "search": '<path d="m21 21-4.34-4.34"/><circle cx="11" cy="11" r="8"/>',
  "file": '<path d="M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z"/><path d="M14 2v5a1 1 0 0 0 1 1h5"/>',
  "network": '<rect x="16" y="16" width="6" height="6" rx="1"/><rect x="2" y="16" width="6" height="6" rx="1"/><rect x="9" y="2" width="6" height="6" rx="1"/><path d="M5 16v-3a1 1 0 0 1 1-1h12a1 1 0 0 1 1 1v3"/><path d="M12 12V8"/>',
  "clock": '<circle cx="12" cy="12" r="10"/><path d="M12 6v6l4 2"/>',
};

function icon(name) {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("class", "icon");
  svg.setAttribute("aria-hidden", "true");
  svg.innerHTML = ICONS[name];
  return svg;
}

function icons(scope) {
  for (const slot of scope.querySelectorAll("i[data-icon]")) slot.replaceWith(icon(slot.dataset.icon));
  return scope;
}

function applyTheme() {
  document.documentElement.dataset.theme = localStorage.getItem("theme") ?? "dark";
}

applyTheme();

async function api(path, body, method = "POST") {
  const options = body === undefined ? {} : {
    method,
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  };
  const response = await fetch(`/api/v1${path}`, options);
  const data = await response.json().catch(() => ({}));
  if (!response.ok) throw Object.assign(new Error(data.error || response.statusText), { data });
  return data;
}

function show(template) {
  root.replaceChildren(icons(document.getElementById(template).content.cloneNode(true)));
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
  form("login-form", async () => {
    try {
      await api("/login", { username: value("login-username"), password: value("login-password"), code: value("login-code") });
    } catch (error) {
      if (error.data?.two_factor) {
        document.getElementById("login-code-row").hidden = false;
        document.getElementById("login-code").focus();
      }
      throw error;
    }
  });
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
  node.className = "pill";
  node.textContent = LABELS[status] || status;
  node.dataset.status = status;
}

function content(template) {
  const target = document.getElementById("content");
  target.replaceChildren(icons(document.getElementById(template).content.cloneNode(true)));
}

const PAGES = [
  ["overview", "Overview", "layout-dashboard"],
  ["console", "Console", "square-terminal"],
  ["players", "Players", "users"],
  ["plugins", "Plugins", "puzzle"],
  ["files", "Files", "folder"],
  ["logs", "Logs", "scroll-text"],
  ["backups", "Backups", "database-backup"],
  ["network", "Network", "network"],
  ["settings", "Settings", "settings"],
];
const THUMBS = { paper: "survival", purpur: "survival", fabric: "modded", forge: "modded", neoforge: "modded", vanilla: "creative" };
const hasPlugins = (server) => server.type !== "vanilla";
const modded = (server) => ["fabric", "forge", "neoforge"].includes(server.type);
const pageLabel = (server, page, label) => (page === "plugins" && modded(server) ? "Mods" : label);
const kind = (server) => `${KINDS[server.type]} · ${server.version}`;

function link(id, href, label, glyph, active, extra = []) {
  return element("a", { id, href, className: active ? "active" : "" }, [icon(glyph), element("span", { textContent: label }), ...extra]);
}

let role = "viewer";
const VIEWER_HIDDEN = ["files", "settings"];
const ROLES = { viewer: "Viewer", operator: "Operator", admin: "Admin" };

async function showUsers() {
  content("users-view");
  renderNav(null, "users");
  const message = document.getElementById("users-message");
  const say = (text, failed = false) => {
    message.className = failed ? "message failed" : "message";
    message.textContent = text;
  };
  const attempt = async (work) => {
    try {
      say((await work()).message);
      await fill();
    } catch (error) {
      say(error.message, true);
    }
  };
  const list = document.getElementById("user-list");
  const fill = async () => {
    const users = await api("/users");
    list.replaceChildren(...users.map((user) => {
      const select = element("select", { id: `role-${user.name}`, ariaLabel: `Role of ${user.name}` },
        Object.entries(ROLES).map(([value, label]) => element("option", { value, textContent: label, selected: value === user.role })));
      select.addEventListener("change", () => attempt(() => api(`/users/${user.id}`, { role: select.value }, "PUT")));
      const reset = element("button", { type: "button", className: "small", id: `reset-${user.name}`, textContent: "Reset password" });
      reset.addEventListener("click", async () => {
        const password = await ask(`New password for ${user.name}`, "", "Set password");
        if (password) attempt(() => api(`/users/${user.id}`, { password }, "PUT"));
      });
      const twoFactor = element("button", { type: "button", className: "small", id: `two-factor-${user.name}`, textContent: "Turn off 2FA", hidden: !user.two_factor });
      twoFactor.addEventListener("click", async () => {
        if (await ask(`Turn off two-factor sign-in for ${user.name}?`, null, "Turn off")) attempt(() => api(`/users/${user.id}`, { two_factor: false }, "PUT"));
      });
      const remove = element("button", { type: "button", className: "small", id: `remove-${user.name}`, textContent: "Delete" });
      remove.addEventListener("click", async () => {
        if (await ask(`Delete ${user.name}? They are signed out at once.`, null, "Delete")) attempt(() => api(`/users/${user.id}`, {}, "DELETE"));
      });
      return element("div", { className: "entry", id: `user-${user.name}` }, [
        icon("users"),
        element("span", { className: "name", textContent: user.name }),
        select, reset, twoFactor, remove,
      ]);
    }));
  };
  document.getElementById("user-form").addEventListener("submit", (event) => {
    event.preventDefault();
    attempt(async () => {
      const result = await api("/users", { username: value("new-username"), password: value("new-password"), role: value("new-role") });
      document.getElementById("user-form").reset();
      return result;
    });
  });
  await fill();
}

async function showTwoFactor() {
  const message = document.getElementById("two-factor-message");
  const setup = document.getElementById("two-factor-setup");
  const off = document.getElementById("two-factor-off");
  const start = document.getElementById("two-factor-start");
  const say = (text, failed = false) => {
    message.className = failed ? "message failed" : "message";
    message.textContent = text;
  };
  const refresh = async () => {
    const on = (await api("/status")).two_factor;
    document.getElementById("two-factor-state").textContent = on
      ? "On: signing in asks for a code from your authenticator app."
      : "Off: signing in needs only your password.";
    start.hidden = on;
    off.hidden = !on;
    setup.hidden = true;
  };
  start.addEventListener("click", async () => {
    try {
      const pending = await api("/account/two-factor", {});
      document.getElementById("two-factor-qr").innerHTML = pending.qr;
      document.getElementById("two-factor-secret").textContent = pending.secret;
      setup.hidden = false;
      start.hidden = true;
      say("");
    } catch (error) {
      say(error.message, true);
    }
  });
  const submit = (form, work) => form.addEventListener("submit", async (event) => {
    event.preventDefault();
    try {
      say((await work()).message);
      form.reset();
      await refresh();
    } catch (error) {
      say(error.message, true);
    }
  });
  submit(setup, () => api("/account/two-factor", { code: value("two-factor-code") }, "PUT"));
  submit(off, () => api("/account/two-factor", { password: value("two-factor-password") }, "DELETE"));
  await refresh();
}

function showAccount() {
  content("account-view");
  renderNav(null, "account");
  showTwoFactor();
  document.getElementById("password-form").addEventListener("submit", async (event) => {
    event.preventDefault();
    const message = document.getElementById("password-message");
    try {
      message.className = "message";
      message.textContent = (await api("/account/password", { current: value("current-password"), password: value("new-own-password") }, "PUT")).message;
      document.getElementById("password-form").reset();
    } catch (error) {
      message.className = "message failed";
      message.textContent = error.message;
    }
  });
}

function renderNav(server, view, count) {
  const nav = document.getElementById("nav");
  if (!server) {
    const badge = count ? [element("span", { className: "count", id: "servers-count", textContent: count })] : [];
    nav.replaceChildren(
      link("nav-home", "#/servers", "Home", "house", view === "home", badge),
      link("nav-activity", "#/activity", "Activity", "activity", view === "activity"),
      ...(role === "admin" ? [link("nav-users", "#/users", "Users", "users", view === "users")] : []),
    );
    return;
  }
  const dot = element("span", { className: "dot", id: "sidebar-dot" });
  dot.dataset.status = server.status;
  nav.replaceChildren(
    link("nav-back", "#/servers", "All servers", "arrow-left", false),
    element("div", { className: "identity", id: "sidebar-server" }, [
      element("strong", {}, [dot, server.name]),
      element("span", { className: "muted", id: "sidebar-kind", textContent: `${kind(server)} · ${LABELS[server.status] || server.status}` }),
    ]),
    ...PAGES.filter(([page]) => (page !== "plugins" || hasPlugins(server)) && (role !== "viewer" || !VIEWER_HIDDEN.includes(page))).map(([page, label, glyph]) =>
      link(`nav-${page}`, page === "overview" ? `#/servers/${server.name}` : `#/servers/${server.name}/${page}`, pageLabel(server, page, label), glyph,
        page === view || (page === "files" && view === "edit"))),
  );
}

function event(entry, index, prefix) {
  const node = element("div", { className: entry.important ? "event important" : "event", id: `${prefix}-${index}` }, [
    icon(entry.important ? "triangle-alert" : "activity"),
    element("span", { className: "text" }, [element("span", { className: "server", textContent: entry.server }), entry.message]),
    element("time", { textContent: new Date(entry.at * 1000).toLocaleString() }),
  ]);
  node.dataset.kind = entry.kind;
  return node;
}

async function showActivity() {
  content("activity-view");
  renderNav(null, "activity");
  const list = document.getElementById("activity-list");
  const filter = document.getElementById("activity-server");
  const servers = await api("/servers");
  filter.append(...servers.map((server) => element("option", { value: server.name, textContent: server.name })));
  const load = async () => {
    const entries = await api(`/activity?server=${encodeURIComponent(filter.value)}`);
    list.replaceChildren(...(entries.length ? entries.map((entry, index) => event(entry, index, "event"))
      : [element("p", { className: "empty", textContent: "Nothing happened yet" })]));
  };
  filter.addEventListener("change", load);
  await load();
}

let bellTimer = null;
const seenKey = () => `seen-${document.getElementById("user-name")?.textContent}`;

async function updateBell() {
  const bell = document.getElementById("bell");
  if (!bell) return;
  const entries = await api("/activity?important=true&limit=10").catch(() => null);
  if (!entries || !bell.isConnected) return;
  const seen = Number(localStorage.getItem(seenKey()) ?? 0);
  const unread = entries.filter((entry) => entry.id > seen).length;
  const count = document.getElementById("bell-count");
  count.hidden = unread === 0;
  count.textContent = unread;
  document.getElementById("bell-list").replaceChildren(...(entries.length ? entries.map((entry, index) => event(entry, index, "notification"))
    : [element("p", { className: "empty", textContent: "No crashes or errors" })]));
  bell.dataset.latest = entries[0]?.id ?? 0;
}

function powerFor(status) {
  if (status === "running" || status === "starting") return ["stop", "Stop", "square"];
  if (status === "stopping") return ["kill", "Kill", "octagon-x"];
  return ["start", "Start", "play"];
}

async function showServers() {
  content("servers-view");
  const list = document.getElementById("server-list");
  const servers = await api("/servers");
  renderNav(null, "home", servers.length);
  if (servers.length === 0) {
    list.append(element("p", { className: "empty", textContent: "No servers yet" }));
  }
  for (const server of servers) {
    const status = element("span");
    pill(status, server.status);
    const ready = !["creating", "error"].includes(server.status) || server.type;
    const detail = server.error
      ? element("span", { className: "error-text", textContent: server.error })
      : element("span", { className: "muted", textContent: server.type ? `${kind(server)} · ${gigabytes(server.memory_mb)} · port ${server.port}` : "" });
    const row = element("div", { className: "row", id: `server-${server.name}` }, [
      element("img", { className: "thumb", src: `/images/${THUMBS[server.type] ?? "survival"}.jpg`, alt: "" }),
      element("div", { className: "text" }, [
        element(ready ? "a" : "span", { className: "name", href: `#/servers/${server.name}`, textContent: server.name }),
        detail,
      ]),
      status,
    ]);
    row.dataset.status = server.status;
    if (ready) {
      const [action, label, glyph] = powerFor(server.status);
      const power = element("button", { type: "button", id: `power-${server.name}`, title: label, ariaLabel: `${label} ${server.name}` }, [icon(glyph)]);
      power.addEventListener("click", async () => {
        power.disabled = true;
        await api(`/servers/${server.name}/${action}`, {}).catch(() => {});
        route();
      });
      row.append(power);
    }
    list.append(row);
  }
  const running = servers.filter((server) => ["running", "starting", "stopping"].includes(server.status));
  const players = await Promise.all(running.map((server) =>
    api(`/servers/${server.name}/stats?hours=1`).then((stats) => stats.live?.players?.online ?? 0, () => 0)));
  const resources = await api("/resources");
  if (!list.isConnected) return;
  document.getElementById("summary-servers").textContent = servers.length;
  document.getElementById("summary-online").textContent = servers.filter((server) => server.status === "running").length;
  document.getElementById("summary-players").textContent = players.reduce((sum, online) => sum + online, 0);
  document.getElementById("summary-memory").textContent = gigabytes(running.reduce((sum, server) => sum + server.memory_mb, 0));
  const meter = (label, bar, free, total) => {
    document.getElementById(label).textContent = `${gigabytes(free)} free of ${gigabytes(total)}`;
    document.getElementById(bar).style.width = `${total ? (1 - free / total) * 100 : 0}%`;
  };
  meter("free-memory", "memory-bar", resources.free_memory_mb, resources.total_memory_mb);
  meter("free-disk", "disk-bar", resources.free_disk_mb, resources.total_disk_mb);
  refresh = setTimeout(route, servers.some((server) => server.status === "creating") ? 1000 : 5000);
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
  renderNav(null, "create");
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

const ACTIONS = { start: ["Start", "play"], stop: ["Stop", "square"], restart: ["Restart", "rotate-cw"], kill: ["Kill", "octagon-x"] };

function actionsFor(status) {
  if (status === "running" || status === "starting") return ["stop", "restart"];
  if (status === "stopping") return ["kill"];
  return ["start"];
}

function renderActions(name, status) {
  const box = document.getElementById("server-actions");
  if (!box) return;
  pill(document.getElementById("server-status"), status);
  const dot = document.getElementById("sidebar-dot");
  if (dot) dot.dataset.status = status;
  box.replaceChildren(...actionsFor(status).map((action, index) => {
    const [label, glyph] = ACTIONS[action];
    const button = element("button", { id: `action-${action}`, type: "button", className: index === 0 ? "" : "ghost" }, [icon(glyph), label]);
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
  const following = log.scrollHeight - log.scrollTop - log.clientHeight < 40;
  log.append(element("div", { className: kind, textContent: line }));
  while (log.childElementCount > 1000) log.firstChild.remove();
  if (following) log.scrollTop = log.scrollHeight;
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
  const typed = document.getElementById("delete-name");
  const submit = document.getElementById("delete-submit");
  typed.placeholder = `Type ${name} to confirm`;
  typed.addEventListener("input", () => {
    submit.disabled = typed.value !== name;
  });
  document.getElementById("delete-form").addEventListener("submit", async (event) => {
    event.preventDefault();
    try {
      await api(`/servers/${name}`, {}, "DELETE");
      location.hash = "#/servers";
    } catch (error) {
      document.getElementById("delete-message").textContent = error.message;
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
        element("span", { className: "muted", textContent: backup.automatic ? "Automatic" : "" }),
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
  const every = document.getElementById("auto-every");
  const keep = document.getElementById("auto-keep");
  const schedule = await api(`/servers/${name}/backup-schedule`);
  every.value = schedule ? String(schedule.every_hours) : "";
  if (schedule) keep.value = schedule.keep;
  document.getElementById("auto-form").addEventListener("submit", async (event) => {
    event.preventDefault();
    const chosen = every.value ? { every_hours: Number(every.value), keep: Number(keep.value) } : null;
    try {
      await api(`/servers/${name}/backup-schedule`, chosen, "PUT");
      say(chosen ? `Automatic backups every ${chosen.every_hours} h, keeping ${chosen.keep}` : "Automatic backups off");
    } catch (error) {
      say(error.message, true);
    }
  });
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

async function showPlugins(name, _path, server) {
  tab("plugins-tab");
  const noun = modded(server) ? "mod" : "plugin";
  if (noun === "mod") {
    document.getElementById("plugins-hint").textContent = "The mod loader loads every .jar in the mods folder. Disabled mods stay on disk as .jar.disabled.";
    document.getElementById("plugin-upload").textContent = "Upload mod";
    document.getElementById("modrinth-title").textContent = "Find mods on Modrinth";
    document.getElementById("modrinth-query").placeholder = "Search mods";
  }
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
  const icon = (url, title) => url
    ? element("img", { className: "icon", src: url, alt: "", loading: "lazy" })
    : element("span", { className: "icon", textContent: title.charAt(0).toUpperCase(), ariaHidden: "true" });
  const tile = (id, off, url, title, lines, buttons) => element("div", { className: off ? "addon off" : "addon", id }, [
    icon(url, title),
    element("div", { className: "body" }, [
      element("span", { className: "name", textContent: title, title }),
      ...lines,
      element("div", { className: "actions" }, buttons),
    ]),
  ]);
  const refresh = async () => {
    const plugins = await api(base);
    list.replaceChildren();
    if (plugins.length === 0) list.append(element("p", { className: "empty", textContent: `No ${noun}s yet` }));
    plugins.forEach((plugin, index) => {
      const action = (label, work) => {
        const button = element("button", { type: "button", className: "small", textContent: label, id: `plugin-${index}-${label.toLowerCase()}` });
        button.addEventListener("click", () => run(work));
        return button;
      };
      const path = `${base}/${encodeURIComponent(plugin.name)}`;
      list.append(tile(`plugin-${index}`, !plugin.enabled, plugin.icon, plugin.name, [
        element("span", { className: "muted", textContent: `${plugin.enabled ? "Enabled" : "Disabled"} · ${size(plugin.size)}` }),
      ], [
        plugin.enabled
          ? action("Disable", () => api(`${path}/disable`, {}))
          : action("Enable", () => api(`${path}/enable`, {})),
        action("Delete", async () => {
          const sure = await ask(`Delete ${noun} ${plugin.name}? This cannot be undone.`, null, "Delete");
          return sure ? api(path, {}, "DELETE") : null;
        }),
      ]));
    });
    const updates = await api(`/servers/${name}/modrinth-updates`).catch(() => []);
    updates.forEach((update) => {
      const index = plugins.findIndex((plugin) => plugin.name === update.file);
      const actions = document.querySelector(`#plugin-${index} .actions`);
      if (!actions) return;
      const button = element("button", { type: "button", className: "small", textContent: `Update to ${update.version}`, id: `plugin-${index}-update` });
      button.addEventListener("click", () => run(() => api(`${base}/${encodeURIComponent(update.file)}/update`, {})));
      actions.append(button);
    });
  };
  const results = document.getElementById("modrinth-results");
  const pages = document.getElementById("modrinth-pages");
  const heading = document.getElementById("modrinth-heading");
  const query = document.getElementById("modrinth-query");
  let searched = 0;
  const search = async (page) => {
    const typed = query.value.trim();
    const asked = ++searched;
    heading.textContent = typed ? `Results for ${typed}` : "Most popular";
    try {
      const found = await api(`/servers/${name}/modrinth?${new URLSearchParams({ query: typed, page })}`);
      if (asked !== searched) return;
      results.replaceChildren(...found.projects.map((project, index) => {
        const install = element("button", {
          type: "button",
          className: "small",
          id: `found-${index}-install`,
          textContent: project.compatible ? "Install" : "Not for this version",
          disabled: !project.compatible,
        });
        install.addEventListener("click", () => {
          say(`Installing ${project.title}...`);
          run(() => api(`/servers/${name}/modrinth/${encodeURIComponent(project.slug)}`, {}));
        });
        return tile(`found-${index}`, !project.compatible, project.icon, project.title, [
          element("span", { className: "muted about", textContent: project.description }),
          element("span", { className: "muted", textContent: `${project.downloads.toLocaleString("en")} downloads` }),
        ], [install]);
      }));
      if (found.projects.length === 0) results.append(element("p", { className: "empty", textContent: `Nothing found for ${typed}` }));
      const go = (label, target, id) => {
        const button = element("button", { type: "button", className: "small", textContent: label, id });
        if (target === page) button.setAttribute("aria-current", "page");
        button.addEventListener("click", () => search(target));
        return button;
      };
      const first = Math.max(1, Math.min(page - 2, found.pages - 4));
      const numbers = [];
      for (let number = first; number <= Math.min(found.pages, first + 4); number += 1) numbers.push(go(String(number), number, `page-${number}`));
      pages.replaceChildren(...(found.pages > 1 ? [
        ...(page > 1 ? [go("Previous", page - 1, "page-previous")] : []),
        ...numbers,
        ...(page < found.pages ? [go("Next", page + 1, "page-next")] : []),
      ] : []));
    } catch (error) {
      if (asked !== searched) return;
      results.replaceChildren(element("p", { className: "empty failed", textContent: error.message }));
      pages.replaceChildren();
    }
  };
  let waiting;
  query.addEventListener("input", () => {
    clearTimeout(waiting);
    waiting = setTimeout(() => search(1), 1000);
  });
  document.getElementById("modrinth-form").addEventListener("submit", (event) => {
    event.preventDefault();
    clearTimeout(waiting);
    search(1);
  });
  search(1);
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

async function showNetwork(name) {
  tab("network-tab");
  const base = `/servers/${name}/network`;
  const message = document.getElementById("network-message");
  const say = (text, failed = false) => {
    message.className = failed ? "message failed" : "message";
    message.textContent = text;
  };
  const copying = (button, address) => {
    button.hidden = !address;
    button.onclick = async () => {
      const copied = await navigator.clipboard?.writeText(address).then(() => true, () => false);
      button.textContent = copied ? "Copied" : "Copy failed";
    };
  };
  const refresh = async () => {
    const addresses = await api(base);
    document.getElementById("address-local").textContent = addresses.local;
    document.getElementById("address-lan").textContent = addresses.lan || "Not connected to a network";
    document.getElementById("port-input").value = addresses.port;
    document.getElementById("forward-port").textContent = addresses.port;
    copying(document.getElementById("copy-local"), addresses.local);
    copying(document.getElementById("copy-lan"), addresses.lan);
  };
  const show = document.getElementById("public-show");
  copying(document.getElementById("copy-public"), null);
  show.addEventListener("click", async () => {
    try {
      const result = await api(`${base}/public`);
      document.getElementById("address-public").textContent = result.address;
      show.hidden = true;
      copying(document.getElementById("copy-public"), result.address);
    } catch (error) {
      say(error.message, true);
    }
  });
  document.getElementById("port-form").addEventListener("submit", async (event) => {
    event.preventDefault();
    try {
      const result = await api(base, { port: Number(document.getElementById("port-input").value) }, "PUT");
      say(result.message);
      document.getElementById("address-public").textContent = "";
      show.hidden = false;
      copying(document.getElementById("copy-public"), null);
    } catch (error) {
      say(error.message, true);
    }
    await refresh();
  });
  await refresh();
}

function tab(template) {
  document.getElementById("tab").replaceChildren(icons(document.getElementById(template).content.cloneNode(true)));
}

async function showOverview(server) {
  const name = server.name;
  document.getElementById("server-name").textContent = name;
  document.getElementById("server-kind").textContent = `${kind(server)} · ${gigabytes(server.memory_mb)}`;
  document.getElementById("hero-console").href = `#/servers/${name}/console`;
  document.getElementById("hero-settings").href = `#/servers/${name}/settings`;
  const address = `${location.hostname}:${server.port}`;
  document.getElementById("server-address").textContent = address;
  const copy = document.getElementById("copy-address");
  copy.addEventListener("click", async () => {
    const copied = await navigator.clipboard?.writeText(address).then(() => true, () => false);
    copy.querySelector("span").textContent = copied ? "Copied" : "Copy failed";
  });
  document.getElementById("server-details").append(...[
    ["Software", KINDS[server.type]],
    ["Minecraft", server.version],
    ["Memory", gigabytes(server.memory_mb)],
    ["Port", server.port],
  ].flatMap(([label, text]) => [element("dt", { textContent: label }), element("dd", { textContent: text })]));
  for (const button of document.querySelectorAll("#ranges button")) {
    button.addEventListener("click", () => {
      statsHours = Number(button.dataset.hours);
      clearTimeout(refresh);
      showStats(name);
    });
  }
  showStats(name);
}

function showConsole(name) {
  tab("console-tab");
  document.getElementById("console-form").addEventListener("submit", (event) => {
    event.preventDefault();
    const input = document.getElementById("console-input");
    if (input.value.trim() && socket?.readyState === WebSocket.OPEN) {
      socket.send(JSON.stringify({ command: input.value }));
    }
    input.value = "";
  });
}

function connect(name) {
  const scheme = location.protocol === "https:" ? "wss" : "ws";
  const opened = new WebSocket(`${scheme}://${location.host}/ws/servers/${name}`);
  opened.addEventListener("open", () => document.getElementById("console-log")?.replaceChildren());
  opened.addEventListener("message", (event) => {
    const data = JSON.parse(event.data);
    if (data.log !== undefined) logLine(data.log);
    if (data.status !== undefined) {
      statusUpdates += 1;
      renderActions(name, data.status);
    }
  });
  opened.addEventListener("close", () => setTimeout(() => {
    if (socket === opened) socket = connect(name);
  }, 2000));
  return opened;
}

async function showServer(name, view = "overview", path = "") {
  const server = await api(`/servers/${name}`);
  renderNav(server, view);
  content(view === "overview" ? "overview-view" : "server-view");
  renderActions(name, server.status);
  socket = connect(name);
  if (view === "overview") return showOverview(server);
  const page = PAGES.find(([page]) => page === (view === "edit" ? "files" : view));
  document.getElementById("page-title").textContent = page ? pageLabel(server, page[0], page[1]) : name;
  const pages = { console: showConsole, settings: showSettings, logs: showLogs, files: showFiles, edit: showEditor, backups: showBackups, network: showNetwork, players: showPlayers, plugins: showPlugins };
  return pages[view]?.(name, path, server);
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
    else if (page === "activity") await showActivity();
    else if (page === "users") await showUsers();
    else if (page === "account") showAccount();
    else if (page === "servers" && name) await showServer(decodeURIComponent(name), view, path);
    else await showServers();
  } catch (error) {
    if (error.message === "Sign in first") return boot();
    document.getElementById("content").replaceChildren(element("p", { className: "error", textContent: error.message }));
  }
}

const HITS = {
  server: ["server", "Server", (hit) => `#/servers/${hit.server}`],
  plugin: ["puzzle", "Plugin", (hit) => `#/servers/${hit.server}/plugins`],
  folder: ["folder", "Folder", (hit) => filesLink(hit.server, hit.path)],
  file: ["file", "File", (hit) => `#/servers/${hit.server}/edit?path=${encodeURIComponent(hit.path)}`],
};

function setUpSearch() {
  const dialog = document.getElementById("search");
  const input = document.getElementById("search-input");
  const results = document.getElementById("search-results");
  let asked = 0;
  const open = () => {
    if (dialog.open) return;
    input.value = "";
    results.replaceChildren();
    dialog.showModal();
  };
  document.getElementById("search-open").addEventListener("click", open);
  document.getElementById("search-open").querySelector("kbd").textContent = navigator.platform.startsWith("Mac") ? "⌘ K" : "Ctrl K";
  document.onkeydown = (event) => {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
      event.preventDefault();
      open();
    }
  };
  dialog.addEventListener("click", (event) => {
    if (event.target === dialog || event.target.closest(".hit")) dialog.close();
  });
  input.addEventListener("keydown", (event) => {
    if (event.key !== "Enter") return;
    const first = results.querySelector(".hit");
    if (first) {
      location.hash = first.getAttribute("href");
      dialog.close();
    }
  });
  input.addEventListener("input", async () => {
    const query = input.value.trim();
    const ask = ++asked;
    const hits = query ? await api(`/search?q=${encodeURIComponent(query)}`) : [];
    if (ask !== asked) return;
    const empty = query && !hits.length ? [element("p", { className: "muted", textContent: "Nothing found" })] : [];
    results.replaceChildren(...empty, ...hits.map((hit, index) => {
      const [glyph, kind, link] = HITS[hit.kind];
      return element("a", { className: "hit", id: `hit-${index}`, href: link(hit) }, [
        icon(glyph),
        element("span", { className: "text", textContent: hit.path || hit.server }),
        element("small", { textContent: hit.path ? `${kind} · ${hit.server}` : kind }),
      ]);
    }));
  });
}

function showApp(user, given) {
  role = given ?? "viewer";
  document.documentElement.dataset.role = role;
  show("app-view");
  document.getElementById("user-name").textContent = user;
  const theme = document.getElementById("theme");
  const paintTheme = () => theme.replaceChildren(icon(document.documentElement.dataset.theme === "light" ? "moon" : "sun"));
  paintTheme();
  theme.addEventListener("click", () => {
    localStorage.setItem("theme", document.documentElement.dataset.theme === "light" ? "dark" : "light");
    applyTheme();
    paintTheme();
  });
  const bell = document.getElementById("bell");
  const menu = document.getElementById("bell-menu");
  const close = () => {
    menu.hidden = true;
    bell.setAttribute("aria-expanded", "false");
  };
  bell.addEventListener("click", () => {
    if (!menu.hidden) return close();
    menu.hidden = false;
    bell.setAttribute("aria-expanded", "true");
    localStorage.setItem(seenKey(), Math.max(Number(localStorage.getItem(seenKey()) ?? 0), Number(bell.dataset.latest ?? 0)));
    document.getElementById("bell-count").hidden = true;
  });
  document.getElementById("bell-all").addEventListener("click", close);
  setUpSearch();
  updateBell();
  clearInterval(bellTimer);
  bellTimer = setInterval(updateBell, 5000);
  document.getElementById("logout").addEventListener("click", async () => {
    await api("/logout", {});
    history.replaceState(null, "", "#/servers");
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
  else showApp(status.user, status.role);
}

boot();
