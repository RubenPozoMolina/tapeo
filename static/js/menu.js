/* Tapeo menu page: loads the menu, filters it, manages the cart and checkout. */
"use strict";

(() => {
  /** Loaded menu: array of categories with products. */
  let categories = [];
  let activeCategory = null;
  let searchTerm = "";

  document.addEventListener("DOMContentLoaded", () => {
    loadMenu();
    initSearch();
    initCheckoutForm();
  });

  // ------------------------------------------------------------- menu load

  async function loadMenu() {
    try {
      const payload = await Tapeo.fetchJson("/api/menu");
      categories = payload.categories || [];
      renderChips();
      renderMenu();
    } catch (error) {
      renderMenuError(error.message);
      Tapeo.toast("Could not load the menu. Try again later.", true);
    }
  }

  // ------------------------------------------------------------------ chips

  function renderChips() {
    const row = document.querySelector("[data-chip-row]");
    if (!row) return;
    const chips = ["<button class=\"chip\" type=\"button\" data-chip=\"all\" aria-pressed=\"false\">All</button>"]
      .concat(categories.map((category) =>
        `<button class="chip" type="button" data-chip="${category.id}" aria-pressed="false">${Tapeo.escapeHtml(category.name)}</button>`
      ));
    row.innerHTML = chips.join("");
    row.addEventListener("click", (event) => {
      const chip = event.target.closest("[data-chip]");
      if (!chip) return;
      const wasActive = chip.classList.contains("chip-active");
      activeCategory = chip.dataset.chip === "all" ? null : Number(chip.dataset.chip);
      selectChip(chip);
      renderMenu();
      if (wasActive) {
        // The filter did not change, but the list is genuinely reloaded from
        // the server; confirm that with a toast so the click always gives
        // visible feedback instead of looking like a dead control.
        refreshMenuFromServer();
        Tapeo.toast("Menu refreshed.");
      }
    });
    selectChip(row.querySelector("[data-chip=all]"));
  }

  /**
   * Re-fetches the menu from the server and re-renders. Used when the user
   * clicks the already active filter chip: the visible result is unchanged,
   * but the list is genuinely refreshed, so the control never looks dead.
   */
  function refreshMenuFromServer() {
    return loadMenu();
  }

  /** Highlights the filter chip for the currently active category. */
  function selectChip(chip) {
    const row = document.querySelector("[data-chip-row]");
    if (!row) return;
    row.querySelectorAll(".chip").forEach((element) => {
      const active = element === chip;
      element.classList.toggle("chip-active", active);
      element.setAttribute("aria-pressed", active ? "true" : "false");
    });
  }

  // --------------------------------------------------------------- menu grid

  function visibleCategories() {
    const term = searchTerm.trim().toLowerCase();
    return categories
      .filter((category) => activeCategory === null || category.id === activeCategory)
      .map((category) => ({
        ...category,
        products: category.products.filter((product) =>
          !term || product.name.toLowerCase().includes(term)
          || (product.description || "").toLowerCase().includes(term)
        ),
      }))
      .filter((category) => category.products.length > 0);
  }

  function renderMenu() {
    const section = document.querySelector("#menu-sections");
    if (!section) return;
    const visible = visibleCategories();

    if (!categories.length) {
      section.innerHTML = "<div class=\"empty-state\"><p>The menu is not available yet. Please check back soon.</p></div>";
      return;
    }
    if (!visible.length) {
      section.innerHTML = "<div class=\"empty-state\"><p>No dishes match your search.</p></div>";
      return;
    }

    section.innerHTML = visible.map((category) => `
      <section class="menu-category" aria-labelledby="category-${category.id}">
        <h2 class="section-title" id="category-${category.id}">${Tapeo.escapeHtml(category.name)}</h2>
        ${category.description ? `<p class="section-text">${Tapeo.escapeHtml(category.description)}</p>` : ""}
        <div class="products-grid">
          ${category.products.map(productCard).join("")}
        </div>
      </section>`).join("");

    section.querySelectorAll("[data-add]").forEach((button) => {
      button.addEventListener("click", () => {
        const productId = Number(button.dataset.add);
        const product = findProduct(productId);
        if (!product || product.available === false) return;
        TapeoCart.add(product, 1);
        Tapeo.toast(product.name + " added to the cart.");
      });
    });
  }

  function productCard(product) {
    const unavailable = product.available === false;
    return `
      <article class="product-card ${unavailable ? "product-card-unavailable" : ""}">
        <div class="product-media" aria-hidden="true">${Tapeo.escapeHtml(product.name.charAt(0))}</div>
        <div class="product-body">
          <h3 class="product-name">${Tapeo.escapeHtml(product.name)}
            ${unavailable ? "<span class=\"badge badge-unavailable\">Unavailable</span>" : ""}
          </h3>
          ${product.description ? `<p class="product-description">${Tapeo.escapeHtml(product.description)}</p>` : ""}
          <div class="product-footer">
            <span class="product-price">${Tapeo.formatMoney(product.price)}</span>
            <button class="add-button" type="button" data-add="${product.id}"
                    ${unavailable ? "disabled" : ""}
                    aria-label="Add ${Tapeo.escapeHtml(product.name)} to the cart">+</button>
          </div>
        </div>
      </article>`;
  }

  function findProduct(productId) {
    for (const category of categories) {
      const product = category.products.find((entry) => entry.id === productId);
      if (product) return product;
    }
    return null;
  }

  function renderMenuError(message) {
    const section = document.querySelector("#menu-sections");
    if (section) {
      section.innerHTML = "<div class=\"error-state\"><p>Could not load the menu: " +
        Tapeo.escapeHtml(message) + "</p><p><button class=\"btn btn-primary\" type=\"button\" onclick=\"location.reload()\">Retry</button></p></div>";
    }
  }

  // ------------------------------------------------------------------ search

  function initSearch() {
    const input = document.querySelector("[data-menu-search]");
    if (!input) return;
    input.addEventListener("input", () => {
      searchTerm = input.value;
      renderMenu();
    });
  }

  // ---------------------------------------------------------------- checkout

  function initCheckoutForm() {
    const form = document.querySelector("[data-checkout-form]");
    if (!form) return;
    renderTimeSlots();
    form.addEventListener("submit", submitOrder);
    document.addEventListener("tapeo:cart-changed", updateCheckoutAvailability);
    updateCheckoutAvailability();
  }

  function updateCheckoutAvailability() {
    const section = document.querySelector(".checkout-section");
    const button = document.querySelector("[data-submit-button]");
    const hasItems = TapeoCart.count() > 0;
    if (section) section.hidden = !hasItems;
    if (button) button.disabled = !hasItems;
  }

  function renderTimeSlots() {
    const container = document.querySelector("[data-time-slots]");
    const hiddenInput = document.querySelector("[data-pickup-value]");
    if (!container) return;

    const slots = [];
    const now = new Date();
    // Start at the next full 15 minutes, at least 15 minutes ahead.
    const start = new Date(now.getTime() + 15 * 60 * 1000);
    start.setMinutes(Math.ceil(start.getMinutes() / 15) * 15, 0, 0);
    for (let i = 0; i < 16; i += 1) {
      slots.push(new Date(start.getTime() + i * 15 * 60 * 1000));
    }

    container.innerHTML = slots.map((slot, index) => `
      <button class="time-slot" type="button" data-slot="${toLocalInputValue(slot)}"
              aria-pressed="false">${formatSlotLabel(slot)}${index === 0 ? "" : ""}</button>`).join("");

    container.addEventListener("click", (event) => {
      const button = event.target.closest("[data-slot]");
      if (!button) return;
      container.querySelectorAll(".time-slot").forEach((element) => {
        element.classList.remove("time-slot-active");
        element.setAttribute("aria-pressed", "false");
      });
      button.classList.add("time-slot-active");
      button.setAttribute("aria-pressed", "true");
      if (hiddenInput) hiddenInput.value = button.dataset.slot;
      clearFieldError("pickup_time");
    });
  }

  function toLocalInputValue(date) {
    const pad = (n) => String(n).padStart(2, "0");
    return date.getFullYear() + "-" + pad(date.getMonth() + 1) + "-" + pad(date.getDate())
      + "T" + pad(date.getHours()) + ":" + pad(date.getMinutes());
  }

  function formatSlotLabel(date) {
    return date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hour12: false });
  }

  async function submitOrder(event) {
    event.preventDefault();
    clearAllErrors();

    const items = TapeoCart.read();
    if (!items.length) {
      Tapeo.toast("Your cart is empty.", true);
      return;
    }

    const submission = {
      customer_name: valueOf("customer_name"),
      customer_phone: valueOf("customer_phone"),
      pickup_time: valueOf("pickup_time"),
      notes: valueOf("notes"),
      items: items.map((item) => ({ product_id: item.id, quantity: item.qty })),
    };

    const button = document.querySelector("[data-submit-button]");
    setSubmitting(button, true);

    try {
      const payload = await Tapeo.fetchJson("/api/orders", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(submission),
      });
      TapeoCart.clear();
      window.location.href = "/order/" + encodeURIComponent(payload.order_number);
    } catch (error) {
      setSubmitting(button, false);
      handleValidationError(error);
    }
  }

  function valueOf(name) {
    const element = document.querySelector("[name='" + name + "']");
    return element ? element.value.trim() : "";
  }

  function setSubmitting(button, submitting) {
    if (!button) return;
    button.disabled = submitting;
    button.textContent = submitting ? "Placing order…" : "Place order";
  }

  function handleValidationError(error) {
    const fields = error.payload && error.payload.fields;
    if (fields && typeof fields === "object" && !Array.isArray(fields)) {
      Object.entries(fields).forEach(([fieldName, message]) => showFieldError(fieldName, message));
      Tapeo.toast("Please correct the highlighted fields.", true);
      return;
    }
    const formError = document.querySelector("[data-form-error]");
    if (formError) {
      formError.textContent = error.message || "The order could not be placed.";
      formError.hidden = false;
    }
    Tapeo.toast(error.message || "The order could not be placed.", true);
  }

  function showFieldError(fieldName, message) {
    const paragraph = document.querySelector("[data-error-for='" + fieldName + "']");
    if (paragraph) {
      paragraph.textContent = message;
      paragraph.hidden = false;
    }
    const input = document.querySelector("[name='" + fieldName + "']");
    if (input) input.setAttribute("aria-invalid", "true");
  }

  function clearFieldError(fieldName) {
    const paragraph = document.querySelector("[data-error-for='" + fieldName + "']");
    if (paragraph) {
      paragraph.textContent = "";
      paragraph.hidden = true;
    }
    const input = document.querySelector("[name='" + fieldName + "']");
    if (input) input.removeAttribute("aria-invalid");
  }

  function clearAllErrors() {
    ["customer_name", "customer_phone", "pickup_time", "notes"].forEach(clearFieldError);
    const formError = document.querySelector("[data-form-error]");
    if (formError) { formError.textContent = ""; formError.hidden = true; }
  }
})();