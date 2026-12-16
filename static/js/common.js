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

  // ----------------------------------------------------------- dialog manager

  /**
   * Single owner of dialog behaviour for the whole application: at most one
   * dialog open at a time, Escape / Cancel / close icon / backdrop close it,
   * focus moves into the dialog on open and back to the trigger element on
   * close, and focus is trapped while a dialog is open. Every dialog overlay
   * must carry `data-dialog` to take part. A confirmation dialog opened over
   * another dialog stacks on top; Escape closes only the topmost one, so the
   * form underneath is never lost.
   */
  const DialogManager = (() => {
    /** Stack of open dialogs, each paired with the element that opened it. */
    const stack = [];

    function topmost() {
      return stack.length > 0 ? stack[stack.length - 1].overlay : null;
    }

    /** Closes every open dialog and returns focus to the original trigger. */
    function closeAll() {
      while (stack.length > 0) closeTopmost();
    }

    function closeTopmost() {
      if (stack.length === 0) return;
      const { overlay, trigger } = stack.pop();
      overlay.hidden = true;
      if (trigger && document.contains(trigger)) trigger.focus();
    }

    function isOpen(overlay) {
      return stack.some((entry) => entry.overlay === overlay);
    }

    function openDialog(overlay, focusSelector) {
      if (!overlay || overlay.hidden === false && isOpen(overlay)) return;
      // Only one dialog may be open at a time: close anything else first.
      closeAll();
      const trigger = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      overlay.hidden = false;
      stack.push({ overlay, trigger });
      const focusTarget = focusSelector
        ? overlay.querySelector(focusSelector)
        : overlay.querySelector("[autofocus], input:not([type=hidden]), textarea, select, button");
      if (focusTarget) focusTarget.focus();
    }

    function bindGlobal() {
      document.addEventListener("keydown", (event) => {
        if (event.key === "Escape") {
          if (stack.length > 0) {
            event.stopPropagation();
            closeTopmost();
          }
          return;
        }
        if (event.key !== "Tab") return;
        const dialog = topmost();
        if (!dialog) return;
        // Simple focus trap: keep Tab inside the topmost open dialog.
        const focusables = Array.from(dialog.querySelectorAll(
          'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])'
        )).filter((el) => el.offsetParent !== null);
        if (focusables.length === 0) return;
        const first = focusables[0];
        const last = focusables[focusables.length - 1];
        if (event.shiftKey && document.activeElement === first) {
          event.preventDefault();
          last.focus();
        } else if (!event.shiftKey && document.activeElement === last) {
          event.preventDefault();
          first.focus();
        } else if (!dialog.contains(document.activeElement)) {
          event.preventDefault();
          first.focus();
        }
      });

      // Backdrop click and explicit close buttons (data-dialog-close).
      document.addEventListener("click", (event) => {
        const target = event.target;
        if (!(target instanceof Element)) return;
        if (target.matches("[data-dialog]") && isOpen(target)) {
          target.hidden = true;
          const entry = stack.find((item) => item.overlay === target);
          if (entry) {
            stack.splice(stack.indexOf(entry), 1);
            if (entry.trigger && document.contains(entry.trigger)) entry.trigger.focus();
          }
          return;
        }
        const closer = target.closest("[data-dialog-close]");
        if (closer) {
          const overlay = closer.closest("[data-dialog]");
          if (overlay) closeTopmost();
        }
      });
    }

    return { openDialog, closeAll, closeTopmost, isOpen, bindGlobal };
  })();

  document.addEventListener("DOMContentLoaded", () => {
    initNavigation();
    DialogManager.bindGlobal();
  });

  return {
    formatMoney,
    escapeHtml,
    toast,
    fetchJson,
    openDialog: DialogManager.openDialog,
    closeDialogs: DialogManager.closeAll,
    closeTopDialog: DialogManager.closeTopmost,
  };
})();