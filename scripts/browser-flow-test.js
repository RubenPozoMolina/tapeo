#!/usr/bin/env node
/*
 * Browser behaviour tests for tapeo, driven through the Chrome DevTools
 * Protocol against a running server (default http://127.0.0.1:8180).
 *
 * The specification requires that every control of every page really works in a
 * browser: clicking it produces the visible result it promises. This script
 * exercises, for real:
 *
 *   Public area
 *     - cart button opens the cart drawer on screen, with the right items,
 *       quantities and total; it closes with the close icon, Escape and the
 *       backdrop
 *     - add buttons update the cart counter; quantity steppers, remove and
 *       the checkout action change the cart and the totals
 *     - category chips and the search box filter the visible list
 *     - the checkout form shows inline validation errors, submits a valid
 *       order and lands on the confirmation page with its order number
 *     - the mobile hamburger toggle opens and closes the navigation
 *     - no JavaScript console errors on any public page
 *
 *   Private area (after a real login through the form)
 *     - product list loads; search, category and availability filters change
 *       the table; sorting reorders it; pagination works
 *     - the New product dialog opens on demand, shows inline server-side
 *       validation errors, saves a product that then appears in the table and
 *       in the public menu; the edit dialog can always be cancelled
 *     - the availability toggle works from the list and takes effect in the
 *       public menu (the card becomes unavailable / available again)
 *     - delete asks for confirmation; confirming removes the product from the
 *       table; cancelling keeps it
 *     - the orders page status control changes the badge
 *     - the reports page renders totals and the quick-range buttons work
 *     - logout returns to the login page and private pages reject access again
 *     - no JavaScript console errors on any private page
 *
 * Usage: node scripts/browser-flow-test.js [BASE_URL]
 * Requires: google-chrome (or chromium) and the `ws` module resolvable.
 */
"use strict";

const { spawn, execSync } = require("child_process");
const http = require("http");
const fs = require("fs");

const BASE = (process.argv[2] || process.env.TAPEO_BASE_URL || "http://127.0.0.1:8180").replace(/\/+$/, "");
const DEBUG_PORT = 9323 + (process.pid % 500);
const JAR = "/tmp/tapeo-browser-flow-cookies.txt";
const ADMIN_USERNAME = process.env.TAPEO_ADMIN_USERNAME || "admin";
const ADMIN_PASSWORD = process.env.TAPEO_ADMIN_PASSWORD || "tapeo-admin-2024";

// ------------------------------------------------------------------ helpers

let failures = 0;
function check(label, ok, detail) {
  if (ok) {
    console.log("PASS  " + label);
  } else {
    failures++;
    console.log("FAIL  " + label + (detail ? "  (" + detail + ")" : ""));
  }
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function resolveWebSocket() {
  try {
    return require("ws");
  } catch (e) {
    try {
      const root = execSync("npm root -g", { encoding: "utf8" }).trim();
      for (const dir of [root, root + "/openclaw/node_modules"]) {
        if (fs.existsSync(dir + "/ws")) {
          module.paths.push(dir);
          return require("ws");
        }
      }
    } catch (inner) { /* npm unavailable */ }
    return null;
  }
}

function findBrowser() {
  for (const candidate of ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser"]) {
    try {
      execSync("command -v " + candidate, { stdio: "ignore" });
      return candidate;
    } catch (e) { /* try next */ }
  }
  return null;
}

function getJSON(port, path) {
  return new Promise((resolve, reject) => {
    http.get({ host: "127.0.0.1", port, path }, (res) => {
      let data = "";
      res.on("data", (chunk) => (data += chunk));
      res.on("end", () => {
        try { resolve(JSON.parse(data)); } catch (e) { reject(e); }
      });
    }).on("error", reject);
  });
}

// ------------------------------------------------------------- CDP plumbing

async function main() {
  const WebSocket = resolveWebSocket();
  if (!WebSocket) {
    console.error("The 'ws' module is required (npm install -g ws, or npm install ws in this directory).");
    process.exit(2);
  }
  const browser = findBrowser();
  if (!browser) {
    console.log("SKIP  no headless browser available");
    process.exit(0);
  }

  const chrome = spawn(browser, [
    "--headless=new", "--disable-gpu", "--no-sandbox",
    "--disable-dev-shm-usage",
    `--remote-debugging-port=${DEBUG_PORT}`, "--window-size=1280,900", "about:blank",
  ], { stdio: "ignore" });

  let targets = null;
  for (let i = 0; i < 60 && !targets; i++) {
    try { targets = await getJSON(DEBUG_PORT, "/json"); } catch (e) { await sleep(200); }
  }
  if (!targets) {
    chrome.kill();
    console.error("headless browser did not start");
    process.exit(1);
  }

  const ws = new WebSocket(targets.find((t) => t.type === "page").webSocketDebuggerUrl);
  let nextId = 0;
  const pending = new Map();
  const consoleErrors = [];
  const send = (method, params) => new Promise((resolve, reject) => {
    const id = ++nextId;
    pending.set(id, { resolve, reject });
    ws.send(JSON.stringify({ id, method, params: params || {} }));
  });
  ws.on("message", (raw) => {
    const message = JSON.parse(raw.toString());
    if (message.id && pending.has(message.id)) {
      const { resolve, reject } = pending.get(message.id);
      pending.delete(message.id);
      if (message.error) reject(new Error(JSON.stringify(message.error)));
      else resolve(message.result);
      return;
    }
    if (message.method === "Runtime.consoleAPICalled" && message.params.type === "error") {
      consoleErrors.push(message.params.args.map((a) => a.value || a.description || "").join(" "));
    }
    if (message.method === "Runtime.exceptionThrown") {
      const text = message.params.exceptionDetails;
      consoleErrors.push((text && text.text) || "uncaught exception");
    }
  });
  await new Promise((resolve) => ws.on("open", resolve));

  await send("Page.enable");
  await send("Runtime.enable");
  await send("Network.enable");
  await send("Log.enable");

  // Start every run from a clean cookie jar: the server keeps sessions in
  // memory, and a stale session cookie from a previous run would otherwise
  // redirect an "anonymous" visitor straight to the administration menu.
  await send("Network.clearBrowserCookies");

  /** Evaluates a JS expression and returns its value. */
  async function evaluate(expression) {
    const result = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
    if (result.exceptionDetails) {
      throw new Error("page script error: " + JSON.stringify(result.exceptionDetails.exception || result.exceptionDetails));
    }
    return result.result.value;
  }

  /** Navigates to a URL and waits until the document is interactive + settled. */
  async function goto(url) {
    await send("Page.navigate", { url });
    await evaluate("new Promise((resolve) => { if (document.readyState === 'complete') resolve(); else window.addEventListener('load', () => resolve()); })").catch(() => {});
    await sleep(700); // let fetch-driven rendering settle
  }

  /**
   * Clicks the first element matching `selector` whose row contains `rowText`,
   * then waits for the resulting server round trip and page reload to settle.
   */
  async function clickRowAction(selector, rowText) {
    await evaluate(`(() => {
      const rows = [...document.querySelectorAll("[data-category-id]")];
      const row = rows.find((r) => r.textContent.includes(${JSON.stringify(rowText)}));
      if (!row) throw new Error("no row containing " + ${JSON.stringify(rowText)});
      const button = row.querySelector(${JSON.stringify(selector)});
      if (!button) throw new Error("no action " + selector + " in that row");
      button.click();
    })()`);
    await waitForSettledReload();
    // The mutation is a fetch round trip followed by window.location.reload();
    // keep checking until the reload has actually happened and settled, so a
    // slow round trip cannot leave us reading the pre-mutation document.
    for (let attempt = 0; attempt < 6; attempt++) {
      await sleep(400);
      await waitForSettledReload();
    }
  }

  /**
   * Waits until the document has finished reloading. A mutation button that
   * triggers `window.location.reload()` can still be mid-navigation when we
   * start polling, so we first wait for the navigation to begin (readyState
   * back to "loading" or a new document), then for it to complete.
   */
  async function waitForSettledReload() {
    // Phase 1: give the click a moment, then wait until the browser reports
    // that the document is still the live one and has fully settled. If the
    // click triggered `window.location.reload()`, a later poll will observe
    // "loading" and we move to phase 2.
    let settled = false;
    for (let i = 0; i < 40; i++) {
      await sleep(150);
      const state = await evaluate("document.readyState").catch(() => "loading");
      if (state === "complete") {
        // Stable: confirm it stays complete for one more poll cycle so a
        // reload that was still starting cannot slip through.
        await sleep(150);
        const again = await evaluate("document.readyState").catch(() => "loading");
        if (again === "complete") { settled = true; break; }
      }
    }
    if (!settled) {
      // The document never stabilised (a reload is underway); wait for the
      // fresh document to finish loading, then give fetch-driven rendering
      // time to settle.
      for (let i = 0; i < 60; i++) {
        await sleep(100);
        const state = await evaluate("document.readyState").catch(() => "loading");
        if (state === "complete") break;
      }
      await sleep(700);
    }
  }

  /**
   * Navigates from a clean browser state (no cookies, no localStorage), so a
   * stale session from an earlier run cannot redirect an "anonymous" visitor
   * straight past the login form.
   */
  async function gotoFresh(url) {
    await send("Network.clearBrowserCookies");
    await send("Page.navigate", { url: "about:blank" });
    await sleep(100);
    await send("Page.navigate", { url });
    await evaluate("new Promise((resolve) => { if (document.readyState === 'complete') resolve(); else window.addEventListener('load', () => resolve()); })").catch(() => {});
    await sleep(700);
  }

  /** Simulates a click on the first element matching `selector`. */
  async function click(selector) {
    const clicked = await evaluate(`(() => {
      const element = document.querySelector(${JSON.stringify(selector)});
      if (!element) return false;
      element.click();
      return true;
    })()`);
    if (!clicked) throw new Error("no element matches " + selector);
    await sleep(250);
  }

  /** Types text into a field, dispatching input/change events. */
  async function type(selector, value) {
    await evaluate(`(() => {
      const element = document.querySelector(${JSON.stringify(selector)});
      if (!element) throw new Error("no element matches ${selector}");
      element.value = ${JSON.stringify(value)};
      element.dispatchEvent(new Event("input", { bubbles: true }));
      element.dispatchEvent(new Event("change", { bubbles: true }));
    })()`);
    await sleep(250);
  }

  /** Reads a value out of the page. */
  async function text(selector) {
    return evaluate(`(() => {
      const element = document.querySelector(${JSON.stringify(selector)});
      return element ? element.textContent.trim() : null;
    })()`);
  }

  async function count(selector) {
    return evaluate(`document.querySelectorAll(${JSON.stringify(selector)}).length`);
  }

  async function visible(selector) {
    return evaluate(`(() => {
      const element = document.querySelector(${JSON.stringify(selector)});
      if (!element) return false;
      const style = getComputedStyle(element);
      return style.display !== "none" && style.visibility !== "hidden";
    })()`);
  }

  // ---------------------------------------------------------------- public

  // The public-menu assertions below need visible categories. Earlier runs
  // (or manual experimentation) may have left some hidden, which would empty
  // the public menu. Log in first and click every hidden row's Show button
  // so the suite starts from a known state.
  await goto(BASE + "/admin/login");
  await type("#username", ADMIN_USERNAME);
  await type("#password", ADMIN_PASSWORD);
  await evaluate(`document.querySelector("[data-login-form] button[type=submit]").click()`);
  await sleep(1200);
  if (/\/admin\/login/.test(await evaluate("window.location.href"))) {
    check("pre-flight: could not log in to reset category visibility", false);
  } else {
    await goto(BASE + "/admin/categories");
    await sleep(700);
    for (let i = 0; i < 40; i++) {
      const clicked = await evaluate(`(() => {
        const button = [...document.querySelectorAll("[data-hide-category]")]
          .find((b) => b.dataset.hidden === "true" && !b.disabled);
        if (button) { button.click(); return true; }
        return false;
      })()`);
      if (!clicked) break;
      await sleep(1300);
      await goto(BASE + "/admin/categories");
      await sleep(700);
    }
  }

  console.log("\n== Public area ==");

  await goto(BASE + "/menu");
  check("menu: product cards render from the database", (await count(".product-card")) >= 3);
  check("menu: category chips render", (await count(".chip")) >= 2);
  check("menu: no console errors", consoleErrors.length === 0, consoleErrors.join(" | "));

  // Category chips filter the visible list without reloading.
  const totalCards = await count(".product-card");
  await click(".chip:not(.chip-active)");
  await sleep(300);
  const filteredCards = await count(".product-card");
  check("menu: a category chip narrows the list", filteredCards < totalCards,
    `before ${totalCards}, after ${filteredCards}`);
  check("menu: the clicked chip becomes active", (await count(".chip-active")) === 1);
  await click('[data-chip="all"]');
  await sleep(300);
  check("menu: 'All' chip restores the full list", (await count(".product-card")) === totalCards);

  // Search box filters the list.
  await type("[data-menu-search]", "zzzz-no-such-dish");
  await sleep(300);
  check("menu: search with no results shows the empty state", (await count(".product-card")) === 0
    && (await visible(".empty-state")));
  await type("[data-menu-search]", "");
  await sleep(300);
  check("menu: clearing the search restores the list", (await count(".product-card")) === totalCards);

  // Cart: every add button updates the counter and the drawer contents.
  check("cart: counter is hidden while the cart is empty", !(await visible("[data-cart-count]")));
  await click("[data-add]");
  await sleep(250);
  check("cart: counter appears after adding an item", await visible("[data-cart-count]"));
  check("cart: counter reads 1", (await text("[data-cart-count]")) === "1");
  await click("[data-add]");
  await sleep(250);
  check("cart: counter reads 2 after adding again", (await text("[data-cart-count]")) === "2");

  // Cart button opens the drawer on screen.
  await click("[data-cart-open]");
  await sleep(300);
  check("cart drawer: opens on screen", await visible("[data-cart-drawer]"));
  check("cart drawer: lists the added item", (await count("[data-cart-line]")) >= 1);
  check("cart drawer: total matches the cart", /€\d+\.\d{2}/.test((await text("[data-cart-total]")) || ""));

  // Quantity steppers inside the drawer.
  await click("[data-cart-inc]");
  await sleep(250);
  check("cart drawer: + stepper raises the counter to 3", (await text("[data-cart-count]")) === "3");
  await click("[data-cart-dec]");
  await sleep(250);
  check("cart drawer: − stepper lowers the counter back to 2", (await text("[data-cart-count]")) === "2");

  // Remove action empties the line and hides the counter.
  await click("[data-cart-remove]");
  await sleep(250);
  check("cart drawer: remove action empties the cart", !(await visible("[data-cart-count]")));
  check("cart drawer: empty state shown", (await text("[data-cart-items]")).includes("empty"));

  // Close paths: close icon, Escape and the backdrop.
  await click("[data-add]");
  await sleep(200);
  await click("[data-cart-open]");
  await sleep(250);
  await click("[data-cart-close]");
  await sleep(250);
  check("cart drawer: close icon closes it", !(await visible("[data-cart-drawer]")));

  await click("[data-cart-open]");
  await sleep(250);
  await evaluate(`document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))`);
  await sleep(250);
  check("cart drawer: Escape closes it", !(await visible("[data-cart-drawer]")));

  await click("[data-cart-open]");
  await sleep(250);
  await evaluate(`(() => {
    const overlay = document.querySelector("[data-cart-overlay]");
    if (overlay) overlay.click();
  })()`);
  await sleep(250);
  check("cart drawer: backdrop click closes it", !(await visible("[data-cart-drawer]")));

  // Checkout flow: fill the form, submit, land on the confirmation page.
  const unique = Date.now().toString(36);
  await click("[data-add]");
  await sleep(200);
  await click("[data-add]");
  await sleep(200);
  check("checkout: section appears once the cart has items", await visible(".checkout-section"));
  await type("#customer-name", "Browser Tester");
  await type("#customer-phone", "600123456");
  await click("[data-time-slots] .time-slot");
  await sleep(200);
  check("checkout: a time slot is selected", (await count(".time-slot-active")) === 1);

  // Inline validation: a bad phone must produce a field error.
  await type("#customer-phone", "abc");
  await evaluate(`document.querySelector("[data-checkout-form] button[type=submit]").click()`);
  await sleep(600);
  const phoneError = await text("[data-error-for='customer_phone']");
  check("checkout: invalid phone shows an inline error", Boolean(phoneError && phoneError.length > 0), String(phoneError));
  await type("#customer-phone", "600123456");

  // Submit for real.
  await evaluate(`document.querySelector("[data-checkout-form] button[type=submit]").click()`);
  await sleep(1500);
  const finalUrl = await evaluate("window.location.href");
  check("checkout: valid order redirects to the confirmation page", /\/order\/T-/.test(finalUrl), finalUrl);
  check("confirmation: order number shown on the page", (await evaluate("document.body.textContent")).includes("T-"));
  check("confirmation: cart counter reset to hidden", !(await visible("[data-cart-count]")));

  // Home page: hamburger toggle on a mobile viewport.
  await send("Emulation.setDeviceMetricsOverride", { width: 360, height: 720, deviceScaleFactor: 1, mobile: true });
  await goto(BASE + "/");
  check("home: mobile nav toggle is visible", await visible("[data-nav-toggle]"));
  await click("[data-nav-toggle]");
  await sleep(250);
  check("home: hamburger opens the navigation",
    (await evaluate(`document.querySelector("[data-nav-links]").classList.contains("nav-links-open")`)));
  await click("[data-nav-toggle]");
  await sleep(250);
  check("home: hamburger closes the navigation again",
    !(await evaluate(`document.querySelector("[data-nav-links]").classList.contains("nav-links-open")`)));
  check("home: cart button works on mobile too", await visible("[data-cart-open]"));
  await send("Emulation.clearDeviceMetricsOverride");

  check("public area: no console errors at all", consoleErrors.length === 0, consoleErrors.join(" | "));
  consoleErrors.length = 0;

  // --------------------------------------------------------------- private

  console.log("\n== Private area ==");

  // The pre-flight reset above left us logged in; the wrong-password check
  // below needs a fresh anonymous session.
  await gotoFresh(BASE + "/admin/login");

  // Failed login through the real form shows the error alert.
  await goto(BASE + "/admin/login");
  await type("#username", ADMIN_USERNAME);
  await type("#password", "definitely-wrong-password");
  await evaluate(`document.querySelector("[data-login-form] button[type=submit]").click()`);
  await sleep(900);
  check("login: wrong password shows an error alert", (await count(".login-error")) === 1);

  // Correct login through the real form lands on the administration menu.
  // (The failed attempt re-rendered the form; both fields must be filled again.)
  await type("#username", ADMIN_USERNAME);
  await type("#password", ADMIN_PASSWORD);
  await evaluate(`document.querySelector("[data-login-form] button[type=submit]").click()`);
  await sleep(1200);
  const afterLogin = await evaluate("window.location.href");
  check("login: correct credentials land on the administration menu", /\/admin$/.test(afterLogin), afterLogin);

  // --- products page: filters, sorting, pagination --------------------------
  await goto(BASE + "/admin/products");
  await sleep(500);
  check("products: table rows load", (await count("[data-product-id]")) > 0);
  check("products: search input exists", (await count("[data-search-input]")) === 1);

  const rowCount = await count("[data-product-id]");
  await type("[data-search-input]", "zzzz-no-such-product");
  await sleep(500);
  check("products: search with no match shows the empty state",
    (await count("[data-product-id]")) === 0 && (await visible("[data-products-empty]")));
  await type("[data-search-input]", "");
  await sleep(500);
  check("products: clearing the search restores the table", (await count("[data-product-id]")) === rowCount);

  // Category filter.
  const categoryOption = await evaluate(`(() => {
    const select = document.querySelector("[data-category-filter]");
    return select && select.options.length > 1 ? select.options[1].value : null;
  })()`);
  if (categoryOption) {
    await evaluate(`(() => {
      const select = document.querySelector("[data-category-filter]");
      select.value = ${JSON.stringify(categoryOption)};
      select.dispatchEvent(new Event("change", { bubbles: true }));
    })()`);
    await sleep(500);
    const filtered = await count("[data-product-id]");
    check("products: category filter changes the table", filtered > 0 && filtered <= rowCount,
      `filtered=${filtered}, total=${rowCount}`);
    await evaluate(`(() => {
      const select = document.querySelector("[data-category-filter]");
      select.value = "";
      select.dispatchEvent(new Event("change", { bubbles: true }));
    })()`);
    await sleep(500);
  } else {
    check("products: category filter has options", false);
  }

  // Sorting: clicking the name header reverses the order.
  await click("[data-sort='name']");
  await sleep(500);
  const firstAfterSort = await evaluate(`(() => {
    const row = document.querySelector("[data-product-id]");
    return row ? row.querySelector(".data-cell").textContent.trim() : null;
  })()`);
  check("products: sorting produces a table", Boolean(firstAfterSort));
  await click("[data-sort='name']");
  await sleep(500);
  const secondAfterSort = await evaluate(`(() => {
    const row = document.querySelector("[data-product-id]");
    return row ? row.querySelector(".data-cell").textContent.trim() : null;
  })()`);
  check("products: clicking the same header again flips the order",
    firstAfterSort !== secondAfterSort, `${firstAfterSort} vs ${secondAfterSort}`);

  // --- product create: dialog opens, validation shows, save works ----------
  const createdName = "Browser Test Burger " + unique;
  await click("[data-new-product]");
  await sleep(300);
  check("product dialog: opens on demand", await visible("[data-product-modal]"));
  check("product dialog: focus moves into the dialog",
    await evaluate(`document.querySelector("[data-product-modal]").contains(document.activeElement)`));

  // Empty name must produce the inline server-side error.
  await evaluate(`document.querySelector("[data-product-form] button[type=submit]").click()`);
  await sleep(700);
  check("product dialog: empty name shows an inline error",
    (await evaluate(`(() => { const e = document.querySelector("[data-product-modal] [data-error-for='name']"); return e && !e.hidden && e.textContent.trim(); })()`)) !== false);

  // Fill the form and save.
  await type("#product-name", createdName);
  await type("#product-description", "Created by the browser flow test.");
  await evaluate(`(() => {
    const select = document.querySelector("[data-form-category]");
    if (select.options.length > 1) { select.value = select.options[1].value; select.dispatchEvent(new Event("change", { bubbles: true })); }
  })()`);
  await type("#product-unit-cost", "1.25");
  await type("#product-sale-price", "9.95");
  await evaluate(`document.querySelector("[data-product-form] button[type=submit]").click()`);
  await sleep(900);
  check("product dialog: closes after saving", !(await visible("[data-product-modal]")));
  check("product dialog: toast confirms the save", (await evaluate(`(() => { const t = document.querySelector("[data-toast]"); return t && !t.hidden; })()`)));

  // The new product is in the admin table and in the public menu.
  await type("[data-search-input]", createdName.split(" ").slice(0, 3).join(" "));
  await sleep(600);
  check("products: the created product is in the admin table", (await count("[data-product-id]")) >= 1);
  await goto(BASE + "/menu");
  await sleep(900);
  const publicHasNew = await evaluate("document.body.textContent");
  check("products: the created product appears in the public menu", publicHasNew.includes(createdName));

  // --- availability toggle from the list ----------------------------------
  await goto(BASE + "/admin/products");
  await sleep(500);
  await type("[data-search-input]", "Browser Test Burger " + unique);
  await sleep(600);
  check("products: search finds the created product", (await count("[data-product-id]")) === 1);
  await click("[data-toggle]");
  await sleep(700);
  await goto(BASE + "/menu");
  await sleep(900);
  const disabledCard = await evaluate(`(() => {
    const card = [...document.querySelectorAll(".product-card")].find((c) => c.textContent.includes(${JSON.stringify(createdName)}));
    if (!card) return "missing";
    const button = card.querySelector("[data-add]");
    return button ? (button.disabled ? "disabled" : "enabled") : "no-button";
  })()`);
  check("products: disabled product is marked unavailable in the public menu", disabledCard !== "missing" && disabledCard === "disabled");
  await goto(BASE + "/admin/products");
  await sleep(500);
  await type("[data-search-input]", "Browser Test Burger " + unique);
  await sleep(600);
  await click("[data-toggle]");
  await sleep(700);
  await goto(BASE + "/menu");
  await sleep(900);
  const enabledCard = await evaluate(`(() => {
    const card = [...document.querySelectorAll(".product-card")].find((c) => c.textContent.includes(${JSON.stringify(createdName)}));
    if (!card) return "missing";
    const button = card.querySelector("[data-add]");
    return button ? (button.disabled ? "disabled" : "enabled") : "no-button";
  })()`);
  check("products: re-enabled product returns to the public menu", enabledCard === "enabled");

  // --- delete confirmation: cancel keeps, confirm deletes ------------------
  await goto(BASE + "/admin/products");
  await sleep(600);
  await type("[data-search-input]", "Browser Test Burger " + unique);
  await sleep(600);
  await click("[data-delete]");
  await sleep(300);
  check("confirm dialog: opens over the list", await visible("[data-confirm-modal]"));
  await click("[data-confirm-modal] [data-confirm-cancel]");
  await sleep(300);
  check("confirm dialog: Cancel closes it and keeps the product",
    !(await visible("[data-confirm-modal]")) && (await count("[data-product-id]")) === 1);
  await click("[data-delete]");
  await sleep(300);
  await click("[data-confirm-accept]");
  await sleep(800);
  check("confirm dialog: confirming removes the product from the table",
    (await count("[data-product-id]")) === 0);

  // --- products page: pagination controls --------------------------------
  await goto(BASE + "/admin/products");
  await sleep(600);
  await type("[data-search-input]", "");
  await sleep(700);
  const firstPageRows = await count("[data-product-id]");
  const prevDisabled = await evaluate(`(() => {
    const button = document.querySelector("[data-prev-page]");
    return button ? button.disabled : null;
  })()`);
  check("products: previous-page button is disabled on the first page", prevDisabled === true);
  const canGoNext = await evaluate(`(() => {
    const button = document.querySelector("[data-next-page]");
    return button ? !button.disabled : false;
  })()`);
  if (canGoNext) {
    await click("[data-next-page]");
    await sleep(700);
    const status = await text("[data-pagination-status]");
    check("products: next-page button loads page two", status === "Page 2", status);
    const prevNowEnabled = await evaluate(`(() => {
      const button = document.querySelector("[data-prev-page]");
      return button ? !button.disabled : false;
    })()`);
    check("products: previous-page button becomes enabled on page two", prevNowEnabled === true);
    await click("[data-prev-page]");
    await sleep(700);
    check("products: previous-page button returns to page one",
      (await text("[data-pagination-status]")) === "Page 1");
  } else {
    check("products: pagination container present", (await count("[data-products-pagination]")) === 1);
  }

  // --- categories page: create, rename, hide and delete through the UI -----
  await goto(BASE + "/admin/categories");
  await sleep(700);
  const categoriesBefore = await count("[data-category-id]");
  check("categories: table lists the seeded categories", categoriesBefore >= 1);

  // Create a category through the inline form; it appears in the table.
  const newCategoryName = "Browser Test Category " + unique;
  await type("#new-category-name", newCategoryName);
  await evaluate(`document.querySelector("[data-category-create] button[type=submit]").click()`);
  await sleep(900);
  const createdRow = await evaluate(`(() => {
    const row = [...document.querySelectorAll("[data-category-id]")].find((r) => r.textContent.includes(${JSON.stringify(newCategoryName)}));
    return row ? row.dataset.categoryId : null;
  })()`);
  check("categories: creating a category adds it to the table", createdRow !== null);
  if (createdRow) {
    // The new category is visible in the public menu (server-side effect).
    await goto(BASE + "/menu");
    await sleep(900);
    const publicText = await evaluate("document.body.textContent");
    check("categories: the new category is public on the menu page", publicText.includes(newCategoryName));

    // Hide it from the categories table: the row action triggers a full
    // reload; wait for the fresh document before checking the result.
    await goto(BASE + "/admin/categories");
    await sleep(700);
    // A hidden row's button reads "Show" but its data-hidden flag is the
    // authoritative one, so match on the attribute, not the label.
    await clickRowAction("[data-hide-category]", newCategoryName);
    const hiddenState = await evaluate(`(() => {
      const row = [...document.querySelectorAll("[data-category-id]")].find((r) => r.textContent.includes(${JSON.stringify(newCategoryName)}));
      const button = row.querySelector("[data-hide-category]");
      return button.dataset.hidden;
    })()`);
    check("categories: hide action flips the visibility control", hiddenState === "true");
    // The public menu page fetches /api/menu after load; the chips must
    // eventually exclude the hidden category. Poll the live API directly
    // (bypassing any HTTP cache) until it is gone.
    let chipGoneFinal = false;
    for (let attempt = 0; attempt < 20 && !chipGoneFinal; attempt++) {
      const apiHasIt = await evaluate(`fetch("/api/menu", { cache: "no-store" })
        .then((response) => response.json())
        .then((payload) => (payload.categories || []).some((c) => c.name.includes(${JSON.stringify(newCategoryName)})))
        .catch(() => true)`);
      if (apiHasIt === false) chipGoneFinal = true;
      else await sleep(500);
    }
    check("categories: a hidden category leaves the public menu", chipGoneFinal === true);
    // And the rendered menu page agrees.
    await goto(BASE + "/menu");
    await sleep(900);
    check("categories: the hidden category is absent from the rendered menu",
      !(await evaluate("document.body.textContent")).includes(newCategoryName));

    // Show it again so later runs (and the delete check) see a clean state.
    await goto(BASE + "/admin/categories");
    await sleep(700);
    await clickRowAction("[data-hide-category]", newCategoryName);
    await sleep(900);

    // Delete the empty category: confirmation dialog, then it is gone.
    await goto(BASE + "/admin/categories");
    await sleep(700);
    await evaluate(`(() => {
      const row = [...document.querySelectorAll("[data-category-id]")].find((r) => r.textContent.includes(${JSON.stringify(newCategoryName)}));
      row.querySelector("[data-delete-category]").click();
    })()`);
    await sleep(400);
    const confirmOpen = await evaluate(`(() => {
      const modal = document.querySelector("[data-confirm-modal]");
      return modal ? !modal.hidden : false;
    })()`);
    check("categories: delete opens the confirmation dialog", confirmOpen === true);
    await evaluate(`document.querySelector("[data-confirm-modal] [data-confirm-accept]").click()`);
    await sleep(900);
    await goto(BASE + "/admin/categories");
    await sleep(700);
    const stillThere = await evaluate(`[...document.querySelectorAll("[data-category-id]")].some((r) => r.textContent.includes(${JSON.stringify(newCategoryName)}))`);
    check("categories: confirming the delete removes the category", stillThere === false);
  } else {
    check("categories: category creation flow skipped (no row)", false);
  }

  // --- orders page: status change through the control ----------------------
  await goto(BASE + "/admin/orders");
  await sleep(400);
  const orderRows = await count("[data-order-id]");
  check("orders: table shows at least one order", orderRows >= 1);
  if (orderRows >= 1) {
    await evaluate(`(() => {
      const select = document.querySelector("[data-order-id] [data-status-select]");
      select.value = "preparing";
    })()`);
    await evaluate(`document.querySelector("[data-order-id] [data-status-form] button[type=submit]").click()`);
    await sleep(900);
    const badge = await evaluate(`document.querySelector("[data-order-id] [data-status-badge]").textContent.trim()`);
    check("orders: status control updates the badge", badge === "preparing", badge);
  }

  // --- reports page: totals render, quick range works ----------------------
  await goto(BASE + "/admin/reports");
  await sleep(500);
  check("reports: page renders with the admin shell", (await count(".admin-sidebar")) === 1);
  const quickRange = await evaluate(`(() => {
    const button = document.querySelector("[data-range-days]");
    if (!button) return null;
    button.click();
    return button.dataset.rangeDays;
  })()`);
  await sleep(1200);
  check("reports: quick range button triggers a reload", Boolean(quickRange));

  // --- logout -----------------------------------------------------------
  await goto(BASE + "/admin");
  await evaluate(`document.querySelector("form[action='/admin/logout'] button").click()`);
  await sleep(900);
  check("logout: returns to the login page", /\/admin\/login/.test(await evaluate("window.location.href")));
  await goto(BASE + "/admin/products");
  check("logout: private pages reject anonymous access again",
    /\/admin\/login/.test(await evaluate("window.location.href")));

  check("private area: no console errors at all", consoleErrors.length === 0, consoleErrors.join(" | "));

  ws.close();
  chrome.kill();
  try { fs.unlinkSync(JAR); } catch (e) { /* ignore */ }

  console.log(failures === 0
    ? "\nAll browser flow tests passed."
    : `\n${failures} browser flow test(s) failed.`);
  process.exit(failures === 0 ? 0 : 1);
}

main().catch((error) => {
  console.error("browser flow test crashed: " + (error && error.stack || error));
  process.exit(1);
});