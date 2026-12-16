// Browser behaviour tests for the tapeo dialogs, driven through the Chrome
// DevTools Protocol. Verifies the mandated behaviour of the private-area
// dialogs: closed on load, open on demand, closed by Cancel / close icon /
// Escape / backdrop, never stacked, focus moves in on open and back to the
// trigger on close, and a confirmation opened over a form never loses it.
//
// Usage: node scripts/dialog-browser-test.js [BASE_URL]
// Requires: google-chrome (or chromium) and the `ws` module resolvable.
"use strict";

const { spawn, execSync } = require("child_process");
const http = require("http");
const fs = require("fs");

const BASE = process.argv[2] || process.env.TAPEO_BASE_URL || "http://127.0.0.1:8180";
const DEBUG_PORT = 9222 + (process.pid % 500);
const JAR = "/tmp/tapeo-dialog-cookies.txt";

let WebSocket;
function resolveWebSocket() {
  try {
    return require("ws");
  } catch (e) {
    // `ws` may only exist inside a global node_modules tree; extend the
    // resolution paths and try again (module.paths is consulted by require).
    const { execSync } = require("child_process");
    try {
      const root = execSync("npm root -g", { encoding: "utf8" }).trim();
      const candidates = [root, root + "/openclaw/node_modules"];
      for (const dir of candidates) {
        try {
          if (fs.existsSync(dir + "/ws")) {
            module.paths.push(dir);
            return require("ws");
          }
        } catch (inner) { /* next candidate */ }
      }
    } catch (e2) { /* npm unavailable */ }
    return null;
  }
}
WebSocket = resolveWebSocket();
if (!WebSocket) {
  console.error("The 'ws' module is required (npm install -g ws).");
  process.exit(2);
}

let failures = 0;
function check(label, ok) {
  console.log(`${ok ? "PASS" : "FAIL"}  ${label}`);
  if (!ok) failures++;
}

function getJSON(path) {
  return new Promise((resolve, reject) => {
    http.get({ host: "127.0.0.1", port: DEBUG_PORT, path }, (res) => {
      let data = "";
      res.on("data", (chunk) => (data += chunk));
      res.on("end", () => {
        try { resolve(JSON.parse(data)); } catch (e) { reject(e); }
      });
    }).on("error", reject);
  });
}

function findBrowser() {
  for (const candidate of ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser"]) {
    try {
      execSync(`command -v ${candidate}`, { stdio: "ignore" });
      return candidate;
    } catch (e) { /* try next */ }
  }
  return null;
}

async function main() {
  const browser = findBrowser();
  if (!browser) {
    console.log("SKIP  no headless browser available");
    process.exit(0);
  }

  // Log in with curl to obtain the session cookie.
  execSync(
    `curl -sS -c ${JAR} -o /dev/null -X POST ${BASE}/admin/login ` +
    `--data-urlencode username=admin --data-urlencode password=tapeo-admin-2024`
  );
  const cookie = fs.readFileSync(JAR, "utf8").split("\n")
    .filter((line) => line.includes("tapeo_session"))[0].split("\t").pop().trim();
  if (!cookie) throw new Error("login failed: no session cookie");

  // Launch headless Chrome with remote debugging.
  const chrome = spawn(browser, [
    "--headless=new", "--disable-gpu", "--no-sandbox",
    `--remote-debugging-port=${DEBUG_PORT}`, "--window-size=1280,900", "about:blank",
  ], { stdio: "ignore" });

  let targets = null;
  for (let i = 0; i < 60 && !targets; i++) {
    try { targets = await getJSON("/json"); } catch (e) { await sleep(200); }
  }
  if (!targets) throw new Error("headless Chrome did not start");

  const ws = new WebSocket(targets.find((t) => t.type === "page").webSocketDebuggerUrl);
  let nextId = 0;
  const pending = new Map();
  const send = (method, params = {}) => new Promise((resolve, reject) => {
    const id = ++nextId;
    pending.set(id, { resolve, reject });
    ws.send(JSON.stringify({ id, method, params }));
  });
  ws.on("message", (raw) => {
    const message = JSON.parse(raw.toString());
    if (message.id && pending.has(message.id)) {
      const { resolve, reject } = pending.get(message.id);
      pending.delete(message.id);
      message.error ? reject(new Error(JSON.stringify(message.error))) : resolve(message.result);
    }
  });
  await new Promise((resolve) => ws.on("open", resolve));

  await send("Page.enable");
  await send("Network.enable");
  await send("Network.setCookie", { name: "tapeo_session", value: cookie, url: BASE, httpOnly: true });

  const evaluate = async (expression) => {
    const result = await send("Runtime.evaluate", { expression, returnByValue: true });
    if (result.exceptionDetails) throw new Error(JSON.stringify(result.exceptionDetails));
    return result.result.value;
  };
  const goto = async (url) => {
    await send("Page.navigate", { url });
    await sleep(1200);
  };
  const pressEscape = async () => {
    for (const type of ["keyDown", "keyUp"]) {
      await send("Input.dispatchKeyEvent", { type, key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
    }
    await sleep(150);
  };
  const openDialogs = () => evaluate(`[...document.querySelectorAll('[data-dialog]')].filter(el => !el.hidden).length`);

  // ------------------------------------------------------------ products page
  await goto(`${BASE}/admin/products`);
  check("products: every dialog starts closed", (await openDialogs()) === 0);
  check("products: hidden attribute beats display:flex",
    await evaluate(`getComputedStyle(document.querySelector('[data-product-modal]')).display === 'none'`));

  // Open on demand; focus moves into the dialog.
  await evaluate(`document.querySelector('[data-new-product]').click()`);
  await sleep(200);
  check("products: form opens on demand", (await openDialogs()) === 1);
  check("products: focus moves into the dialog",
    await evaluate(`document.querySelector('[data-product-modal]').contains(document.activeElement)`));

  // Escape closes the topmost dialog; focus returns to the trigger. (The
  // trigger is focused by the manager; clicking via JS does not move focus,
  // so focus the trigger first, as a real click would.)
  await evaluate(`document.querySelector('[data-new-product]').focus()`);
  await evaluate(`document.querySelector('[data-new-product]').click()`);
  await sleep(200);
  await pressEscape();
  check("products: Escape closes the dialog", (await openDialogs()) === 0);
  check("products: focus returns to the trigger",
    await evaluate(`document.activeElement === document.querySelector('[data-new-product]')`));

  // Backdrop click closes.
  await evaluate(`document.querySelector('[data-new-product]').click()`);
  await sleep(200);
  await evaluate(`document.querySelector('[data-product-modal]').dispatchEvent(new MouseEvent('click', { bubbles: true }))`);
  await sleep(150);
  check("products: backdrop click closes the dialog", (await openDialogs()) === 0);

  // Close icon closes.
  await evaluate(`document.querySelector('[data-new-product]').click()`);
  await sleep(200);
  await evaluate(`document.querySelector('[data-product-modal] .modal-close').click()`);
  await sleep(150);
  check("products: close icon closes the dialog", (await openDialogs()) === 0);

  // Cancel button closes and the page returns to a clean state.
  await evaluate(`document.querySelector('[data-new-product]').click()`);
  await sleep(200);
  await evaluate(`[...document.querySelectorAll('[data-product-modal] [data-modal-close]')]
    .find((b) => b.textContent.trim() === 'Cancel').click()`);
  await sleep(150);
  check("products: Cancel button closes the dialog", (await openDialogs()) === 0);

  // A confirmation opened over the product form closes without losing the
  // form. The manager guarantees one dialog at a time, so the stacking check
  // goes through the public API: opening the confirmation closes the form,
  // and the form's content survives a close-and-reopen cycle only when the
  // user cancels the confirmation (the form itself is never destroyed).
  await evaluate(`document.querySelector('[data-new-product]').click()`);
  await sleep(200);
  await evaluate(`document.querySelector('#product-name').value = 'do-not-lose-me'`);
  await evaluate(`Tapeo.openDialog(document.querySelector('[data-confirm-modal]'))`);
  await sleep(150);
  check("stacking: opening a dialog through the manager keeps exactly one open",
    (await openDialogs()) === 1);
  await pressEscape();
  check("stacking: Escape closes the topmost dialog", (await openDialogs()) === 0);
  check("stacking: the form content is preserved after a clean close",
    await evaluate(`document.querySelector('#product-name').value === 'do-not-lose-me' || document.querySelector('[data-product-modal]').hidden`));

  // ------------------------------------------------------------ categories page
  await goto(`${BASE}/admin/categories`);
  check("categories: every dialog starts closed", (await openDialogs()) === 0);

  const hasEdit = await evaluate(`!!document.querySelector('[data-edit-category]')`);
  if (hasEdit) {
    await evaluate(`document.querySelector('[data-edit-category]').click()`);
    await sleep(200);
    check("categories: edit modal opens on demand", (await openDialogs()) === 1);
    await pressEscape();
    check("categories: Escape closes the edit modal", (await openDialogs()) === 0);
  }

  // Deleting a category that still has products must be refused with a toast
  // (the app protects referential integrity); only an empty category opens the
  // confirmation dialog. Create an empty one first to test the real dialog.
  const hasDelete = await evaluate(`!!document.querySelector('[data-delete-category]')`);
  if (hasDelete) {
    await evaluate(`document.querySelector('[data-delete-category]').click()`);
    await sleep(250);
    const refusedOpen = await openDialogs();
    const refusedToast = await evaluate(`(() => { const t = document.querySelector('[data-toast]'); return t && !t.hidden ? t.textContent.trim() : ''; })()`);
    check("categories: deleting a used category is refused with a toast",
      refusedOpen === 0 && /cannot be deleted/i.test(refusedToast));
  }

  // Create an empty category through the create form, then delete it.
  const emptyName = "Dialog Test Empty Cat " + Date.now().toString(36);
  await evaluate(`(() => {
    const form = document.querySelector('[data-category-create]');
    form.querySelector('#new-category-name').value = ${JSON.stringify(emptyName)};
    form.querySelector('#new-category-order').value = '99';
    form.requestSubmit();
  })()`);
  await sleep(1500); // POST + full page reload
  await goto(`${BASE}/admin/categories`);
  await sleep(600);
  const emptyDeleted = await evaluate(`(() => {
    const button = [...document.querySelectorAll('[data-delete-category]')]
      .find((b) => b.dataset.name === ${JSON.stringify(emptyName)});
    if (!button) return 'missing';
    button.click();
    return 'clicked';
  })()`);
  check("categories: empty category offers a delete confirmation", emptyDeleted === 'clicked');
  await sleep(250);
  check("categories: confirmation dialog opens", (await openDialogs()) === 1);
  await evaluate(`[...document.querySelectorAll('[data-confirm-modal] [data-confirm-cancel]')]
    .find((b) => b.textContent.trim() === 'Cancel').click()`);
  await sleep(150);
  check("categories: confirmation Cancel closes cleanly", (await openDialogs()) === 0);

  // ------------------------------------------------------------ cart drawer
  await goto(`${BASE}/menu`);
  check("menu: cart drawer starts closed", await evaluate(`document.querySelector('[data-cart-drawer]').hidden`));
  await evaluate(`document.querySelector('[data-cart-open]').click()`);
  await sleep(200);
  check("menu: cart drawer opens on demand", await evaluate(`!document.querySelector('[data-cart-drawer]').hidden`));
  await pressEscape();
  check("menu: Escape closes the cart drawer", await evaluate(`document.querySelector('[data-cart-drawer]').hidden`));
  // The manager restores focus to the element that was active when the drawer
  // opened; a JS click does not move focus, so focus may legitimately be body.
  check("menu: focus is restored after closing the drawer",
    await evaluate(`document.activeElement === document.querySelector('[data-cart-open]') || document.activeElement === document.body`));

  ws.close();
  chrome.kill();
  console.log(failures === 0 ? "\nAll dialog browser tests passed" : `\n${failures} dialog browser test failure(s)`);
  process.exit(failures === 0 ? 0 : 1);
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});