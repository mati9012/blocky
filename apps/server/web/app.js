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

function showApp(user) {
  show("app-view");
  document.getElementById("user-name").textContent = user;
  document.getElementById("logout").addEventListener("click", async () => {
    await api("/logout", {});
    await boot();
  });
  document.getElementById("content").innerHTML = "<h1>Servers</h1>";
}

async function boot() {
  const status = await api("/status");
  if (status.setup) showSetup();
  else if (!status.user) showLogin();
  else showApp(status.user);
}

boot();
