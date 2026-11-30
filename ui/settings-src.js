import { invoke } from "@tauri-apps/api/core";

const $ = (id) => document.getElementById(id);
let settings;

function setStatus(message, isError = false) {
  const status = $("status");
  status.textContent = message;
  status.classList.toggle("is-error", isError);
}

function setApproval(needsApproval) {
  $("approval").classList.toggle("is-hidden", !needsApproval);
}

async function run(action, success) {
  try {
    await action();
    if (success) setStatus(success);
  } catch (error) {
    setStatus(String(error), true);
  }
}

async function load() {
  settings = await invoke("get_settings");
  $("version").textContent = `v${settings.version}`;
  $("autostart").checked = settings.autostart;
  setApproval(settings.autostartNeedsApproval);
}

$("autostart").addEventListener("change", async (event) => {
  const desired = event.target.checked;
  try {
    const state = await invoke("set_autostart", { enabled: desired });
    event.target.checked = state.enabled;
    setApproval(state.needsApproval);
    setStatus(
      state.needsApproval
        ? "Approve signal. in System Settings."
        : state.enabled
          ? "signal. will open on startup."
          : "signal. will not open on startup.",
    );
  } catch (error) {
    event.target.checked = !desired;
    setStatus(String(error), true);
  }
});

$("open-login-items").addEventListener("click", () =>
  run(() => invoke("open_login_items")),
);

$("open-feed").addEventListener("click", () =>
  run(() => invoke("open_url", { url: settings.feedUrl })),
);

$("quit").addEventListener("click", () => invoke("quit_app"));

document.querySelectorAll("[data-url]").forEach((element) => {
  element.addEventListener("click", () =>
    run(() => invoke("open_url", { url: element.dataset.url })),
  );
});

window.addEventListener("keydown", (event) => {
  if (event.key === "Escape") invoke("hide_settings");
});

load().catch((error) => setStatus(String(error), true));
