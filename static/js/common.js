/* Tapeo shared frontend helpers: toasts, navigation, formatting, fetch. */
"use strict";

const Tapeo = (() => {
  /** Formats a number as euros with two decimals. */
  function formatMoney(value) {
    const amount = Number(value);
    if (!Number.isFinite(amount)) return "€0.00";
    return "€" + amount.toFixed(2);
  }

  /** Escapes a string for safe insertion into HTML. */
  function escapeHtml(value) {
    return String(value)
      .replaceAll("&", "&amp;")
      .replaceAll("<", "&lt;")
      .replaceAll(">", "&gt;")
      .replaceAll('"', "&quot;")
      .replaceAll("'", "&#x27;");
  }

  /** Shows a toast message. Reuses the single [data-toast] element. */
  let toastTimer = null;
  function toast(message, isError) {
    const element = document.querySelector("[data-toast]");
    if (!element) return;
    element.textContent = message;
    element.classList.toggle("toast-error", Boolean(isError));
    element.hidden = false;
    requestAnimationFrame(() => element.classList.add("toast-visible"));
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      element.classList.remove("toast-visible");
      setTimeout(() => { element.hidden = true; }, 250);
    }, 3500);
  }

  /** Fetch wrapper that surfaces HTTP errors as messages. */
  async function fetchJson(url, options) {
    const response = await fetch(url, Object.assign({
      headers: { "Accept": "application/json" },
    }, options || {}));
    let payload = null;
    try { payload = await response.json(); } catch (e) { /* non-JSON body */ }
    if (!response.ok) {
      const message = payload && payload.error
        ? (typeof payload.error === "string" ? payload.error : JSON.stringify(payload.error))
        : "Request failed (" + response.status + ")";
      const error = new Error(message);
      error.status = response.status;
      error.payload = payload;
      throw error;
    }
    return payload;
  }

  /** Mobile navigation toggle. */
  function initNavigation() {
    const toggle = document.querySelector("[data-nav-toggle]");
    const links = document.querySelector("[data-nav-links]");
    if (!toggle || !links) return;
    toggle.addEventListener("click", () => {
      const open = links.classList.toggle("nav-links-open");
      toggle.setAttribute("aria-expanded", open ? "true" : "false");
    });
  }

  document.addEventListener("DOMContentLoaded", initNavigation);

  return { formatMoney, escapeHtml, toast, fetchJson };
})();