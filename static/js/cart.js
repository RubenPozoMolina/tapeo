/* Tapeo cart: localStorage-backed cart shared by the menu page and home.
   Exposes TapeoCart API used by menu.js and home.js. */
"use strict";

const TapeoCart = (() => {
  const STORAGE_KEY = "tapeo.cart.v1";
  const MAX_QTY = 100;

  /** Reads the cart: array of {id, name, price, qty}. */
  function read() {
    try {
      const raw = localStorage.getItem(STORAGE_KEY);
      const items = raw ? JSON.parse(raw) : [];
      return Array.isArray(items) ? items.filter(validItem) : [];
    } catch (e) {
      return [];
    }
  }

  function validItem(item) {
    return item && Number.isInteger(item.id) && typeof item.name === "string"
      && Number.isFinite(Number(item.price)) && Number.isInteger(item.qty) && item.qty > 0;
  }

  function write(items) {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(items));
    } catch (e) { /* storage unavailable */ }
    renderCount();
    document.dispatchEvent(new CustomEvent("tapeo:cart-changed"));
  }

  function add(product, quantity) {
    const qty = Math.max(1, Math.min(MAX_QTY, quantity || 1));
    const items = read();
    const existing = items.find((item) => item.id === product.id);
    if (existing) {
      existing.qty = Math.min(MAX_QTY, existing.qty + qty);
    } else {
      items.push({
        id: product.id,
        name: product.name,
        price: Number(product.price),
        qty: qty,
      });
    }
    write(items);
  }

  function setQuantity(productId, qty) {
    const items = read();
    const item = items.find((entry) => entry.id === productId);
    if (!item) return;
    item.qty = Math.max(0, Math.min(MAX_QTY, qty));
    write(items.filter((entry) => entry.qty > 0));
  }

  function remove(productId) {
    write(read().filter((item) => item.id !== productId));
  }

  function clear() {
    write([]);
  }

  function total() {
    return read().reduce((sum, item) => sum + item.price * item.qty, 0);
  }

  function count() {
    return read().reduce((sum, item) => sum + item.qty, 0);
  }

  // ------------------------------------------------------------- rendering

  function renderCount() {
    document.querySelectorAll("[data-cart-count]").forEach((element) => {
      const quantity = count();
      element.textContent = String(quantity);
      element.hidden = quantity === 0;
    });
  }

  function cartLines() {
    return read().map((item) => `
      <div class="cart-item" data-cart-line="${item.id}">
        <span class="cart-item-name">${Tapeo.escapeHtml(item.name)}</span>
        <span class="qty-stepper" role="group" aria-label="Quantity of ${Tapeo.escapeHtml(item.name)}">
          <button class="qty-stepper-button" type="button" data-cart-dec="${item.id}" aria-label="Remove one">−</button>
          <span class="qty-stepper-value">${item.qty}</span>
          <button class="qty-stepper-button" type="button" data-cart-inc="${item.id}" aria-label="Add one">+</button>
        </span>
        <span class="cart-item-total">${Tapeo.formatMoney(item.price * item.qty)}</span>
        <button class="cart-item-remove" type="button" data-cart-remove="${item.id}" aria-label="Remove ${Tapeo.escapeHtml(item.name)}">Remove</button>
      </div>`).join("");
  }

  function renderDrawer() {
    const container = document.querySelector("[data-cart-items]");
    if (!container) return;
    const items = read();
    container.innerHTML = items.length
      ? cartLines()
      : "<p class=\"empty-state-text\">Your cart is empty. Add something tasty from the menu.</p>";
    document.querySelectorAll("[data-cart-total]").forEach((element) => {
      element.textContent = Tapeo.formatMoney(total());
    });
  }

  function renderSummary() {
    const container = document.querySelector("[data-summary-items]");
    if (!container) return;
    const items = read();
    container.innerHTML = items.length
      ? items.map((item) => `
          <div class="cart-item">
            <span class="cart-item-name">${Tapeo.escapeHtml(item.name)} × ${item.qty}</span>
            <span class="cart-item-total">${Tapeo.formatMoney(item.price * item.qty)}</span>
          </div>`).join("")
      : "<p class=\"empty-state-text\">Your cart is empty.</p>";
    document.querySelectorAll("[data-summary-total]").forEach((element) => {
      element.textContent = Tapeo.formatMoney(total());
    });
  }

  // ------------------------------------------------------------ drawer UI

  /** The element that opened the drawer, so focus can be returned to it. */
  let drawerTrigger = null;

  function openDrawer() {
    const drawer = document.querySelector("[data-cart-drawer]");
    const overlay = document.querySelector("[data-cart-overlay]");
    if (!drawer || !drawer.hidden) return;
    renderDrawer();
    drawerTrigger = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    drawer.hidden = false;
    drawer.classList.add("cart-drawer-open");
    if (overlay) { overlay.hidden = false; overlay.classList.add("cart-overlay-visible"); }
    const firstButton = drawer.querySelector("button");
    if (firstButton) firstButton.focus();
  }

  function closeDrawer() {
    const drawer = document.querySelector("[data-cart-drawer]");
    const overlay = document.querySelector("[data-cart-overlay]");
    if (!drawer || drawer.hidden) return;
    drawer.classList.remove("cart-drawer-open");
    drawer.hidden = true;
    if (overlay) {
      overlay.classList.remove("cart-overlay-visible");
      overlay.hidden = true;
    }
    if (drawerTrigger && document.contains(drawerTrigger)) drawerTrigger.focus();
    drawerTrigger = null;
  }

  function initUi() {
    document.querySelectorAll("[data-cart-open]").forEach((button) => {
      button.addEventListener("click", openDrawer);
    });
    document.querySelectorAll("[data-cart-close]").forEach((button) => {
      button.addEventListener("click", closeDrawer);
    });
    const overlay = document.querySelector("[data-cart-overlay]");
    if (overlay) overlay.addEventListener("click", closeDrawer);
    document.addEventListener("keydown", (event) => {
      if (event.key !== "Escape") return;
      const drawer = document.querySelector("[data-cart-drawer]");
      if (drawer && !drawer.hidden) closeDrawer();
    });

    // Delegated quantity controls in the drawer.
    document.addEventListener("click", (event) => {
      const target = event.target.closest("[data-cart-inc], [data-cart-dec], [data-cart-remove]");
      if (!target) return;
      if (target.dataset.cartInc) {
        const items = read();
        const item = items.find((entry) => entry.id === Number(target.dataset.cartInc));
        if (item) TapeoCart.setQuantity(item.id, item.qty + 1);
      } else if (target.dataset.cartDec) {
        const items = read();
        const item = items.find((entry) => entry.id === Number(target.dataset.cartDec));
        if (item) TapeoCart.setQuantity(item.id, item.qty - 1);
      } else if (target.dataset.cartRemove) {
        TapeoCart.remove(Number(target.dataset.cartRemove));
      }
      renderDrawer();
      renderSummary();
    });

    document.addEventListener("tapeo:cart-changed", renderSummary);
    renderCount();
    renderSummary();
  }

  document.addEventListener("DOMContentLoaded", initUi);

  return { read, add, setQuantity, remove, clear, total, count, openDrawer, closeDrawer };
})();