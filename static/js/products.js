/* Tapeo administration: product management (search, filters, sorting,
   pagination, create/edit modal, availability toggle, archive/restore). */
"use strict";

(() => {
  const state = {
    categories: [],
    csrf: "",
    search: "",
    categoryId: "",
    availability: "",
    sort: "",
    direction: "asc",
    page: 1,
    perPage: 20,
    editingId: null, // null = create mode
    pendingAction: null, // confirmation dialog callback
  };

  document.addEventListener("DOMContentLoaded", init);

  function init() {
    state.csrf = document.body.dataset.csrf || "";
    try {
      state.categories = JSON.parse(document.body.dataset.categories || "[]");
    } catch (e) {
      state.categories = [];
    }

    fillCategoryFilters();
    bindToolbar();
    bindModal();
    bindConfirm();
    loadProducts();
  }

  // ------------------------------------------------------------- toolbar

  function fillCategoryFilters() {
    const filterSelect = document.querySelector("[data-category-filter]");
    const formSelect = document.querySelector("[data-form-category]");
    if (!filterSelect) return;
    for (const category of state.categories) {
      const option = document.createElement("option");
      option.value = String(category.id);
      option.textContent = category.name + (category.hidden ? " (hidden)" : "");
      filterSelect.appendChild(option.cloneNode(true));
      if (formSelect) formSelect.appendChild(option);
    }
  }

  function bindToolbar() {
    const search = document.querySelector("[data-search-input]");
    if (search) {
      let debounce = null;
      search.addEventListener("input", () => {
        clearTimeout(debounce);
        debounce = setTimeout(() => {
          state.search = search.value.trim();
          state.page = 1;
          loadProducts();
        }, 250);
      });
    }
    const categoryFilter = document.querySelector("[data-category-filter]");
    if (categoryFilter) {
      categoryFilter.addEventListener("change", () => {
        state.categoryId = categoryFilter.value;
        state.page = 1;
        loadProducts();
      });
    }
    const availabilityFilter = document.querySelector("[data-availability-filter]");
    if (availabilityFilter) {
      availabilityFilter.addEventListener("change", () => {
        state.availability = availabilityFilter.value;
        state.page = 1;
        loadProducts();
      });
    }
    document.querySelectorAll("[data-sort]").forEach((button) => {
      button.addEventListener("click", () => {
        const column = button.dataset.sort;
        if (state.sort === column) {
          state.direction = state.direction === "asc" ? "desc" : "asc";
        } else {
          state.sort = column;
          state.direction = "asc";
        }
        updateSortIndicators();
        loadProducts();
      });
    });
    const newButton = document.querySelector("[data-new-product]");
    if (newButton) newButton.addEventListener("click", () => openProductModal(null));
    const retry = document.querySelector("[data-retry]");
    if (retry) retry.addEventListener("click", loadProducts);
    const prev = document.querySelector("[data-prev-page]");
    if (prev) prev.addEventListener("click", () => { if (state.page > 1) { state.page -= 1; loadProducts(); } });
    const next = document.querySelector("[data-next-page]");
    if (next) next.addEventListener("click", () => { state.page += 1; loadProducts(); });
  }

  function updateSortIndicators() {
    document.querySelectorAll("[data-sort]").forEach((button) => {
      const arrow = button.querySelector(".sort-arrow");
      if (!arrow) return;
      if (button.dataset.sort === state.sort) {
        arrow.textContent = state.direction === "asc" ? "▲" : "▼";
        button.setAttribute("aria-sort", state.direction === "asc" ? "ascending" : "descending");
      } else {
        arrow.textContent = "";
        button.removeAttribute("aria-sort");
      }
    });
  }

  // ------------------------------------------------------------- loading

  async function loadProducts() {
    hideError();
    showLoading();
    const params = new URLSearchParams();
    if (state.search) params.set("q", state.search);
    if (state.categoryId) params.set("category_id", state.categoryId);
    if (state.availability) params.set("availability", state.availability);
    if (state.sort) {
      params.set("sort", state.sort);
      params.set("direction", state.direction);
    }
    params.set("page", String(state.page));

    try {
      const payload = await Tapeo.fetchJson("/api/products?" + params.toString());
      renderProducts(payload.products || []);
    } catch (error) {
      showError(error.message);
    }
  }

  function showLoading() {
    const tbody = document.querySelector("[data-products-body]");
    if (tbody) {
      tbody.innerHTML =
        "<tr class=\"data-empty-row\"><td colspan=\"7\"><span class=\"skeleton\">Loading products&hellip;</span></td></tr>";
    }
    const empty = document.querySelector("[data-products-empty]");
    if (empty) empty.hidden = true;
  }

  function showError(message) {
    const container = document.querySelector("[data-products-error]");
    const text = document.querySelector("[data-products-error-text]");
    if (text) text.textContent = message;
    if (container) container.hidden = false;
    const tbody = document.querySelector("[data-products-body]");
    if (tbody) tbody.innerHTML = "";
  }

  function hideError() {
    const container = document.querySelector("[data-products-error]");
    if (container) container.hidden = true;
  }

  // ------------------------------------------------------------- rendering

  function renderProducts(products) {
    const tbody = document.querySelector("[data-products-body]");
    const empty = document.querySelector("[data-products-empty]");
    const summary = document.querySelector("[data-products-summary]");
    if (!tbody) return;

    if (!products.length) {
      tbody.innerHTML = "";
      if (empty) empty.hidden = false;
      if (summary) summary.textContent = "";
      updatePagination([]);
      return;
    }
    if (empty) empty.hidden = true;
    tbody.innerHTML = products.map(productRow).join("");
    if (summary) {
      summary.textContent =
        products.length + " product" + (products.length === 1 ? "" : "s") + " shown";
    }
    updatePagination(products);
    bindRowActions();
  }

  function productRow(product) {
    const archived = Boolean(product.archived);
    const available = Boolean(product.available) && !archived;
    const margin = Number(product.sale_price) - Number(product.unit_cost);
    const availabilityBadge = archived
      ? "<span class=\"badge badge-cancelled\">Archived</span>"
      : available
        ? "<span class=\"badge badge-ready\">Available</span>"
        : "<span class=\"badge badge-unavailable\">Unavailable</span>";

    const escape = Tapeo.escapeHtml;
    let actions;
    if (archived) {
      actions =
        "<button class=\"btn btn-sm btn-secondary\" type=\"button\" data-restore data-id=\"" + product.id +
        "\" data-name=\"" + escape(product.name) + "\" aria-label=\"Restore " + escape(product.name) + "\">Restore</button>";
    } else {
      actions =
        "<button class=\"btn btn-sm btn-secondary\" type=\"button\" data-edit data-id=\"" + product.id +
        "\" aria-label=\"Edit " + escape(product.name) + "\">Edit</button>" +
        "<button class=\"btn btn-sm " + (available ? "btn-danger" : "btn-secondary") +
        "\" type=\"button\" data-toggle data-id=\"" + product.id + "\" data-available=\"" + (available ? "false" : "true") +
        "\" data-name=\"" + escape(product.name) + "\" aria-label=\"" + (available ? "Disable " : "Enable ") + escape(product.name) +
        "\">" + (available ? "Disable" : "Enable") + "</button>" +
        "<button class=\"btn btn-sm btn-danger\" type=\"button\" data-delete data-id=\"" + product.id +
        "\" data-name=\"" + escape(product.name) + "\" aria-label=\"Delete " + escape(product.name) + "\">Delete</button>";
    }

    return (
      "<tr class=\"data-row\" data-product-id=\"" + product.id + "\">" +
      "<td class=\"data-cell\">" + escape(product.name) + "</td>" +
      "<td class=\"data-cell\"><span class=\"badge badge-category\">" + escape(product.category_name) + "</span></td>" +
      "<td class=\"data-cell numeric\">" + Tapeo.formatMoney(product.unit_cost) + "</td>" +
      "<td class=\"data-cell numeric\">" + Tapeo.formatMoney(product.sale_price) + "</td>" +
      "<td class=\"data-cell numeric\">" + Tapeo.formatMoney(margin) + "</td>" +
      "<td class=\"data-cell\">" + availabilityBadge + "</td>" +
      "<td class=\"data-cell actions-cell\">" + actions + "</td>" +
      "</tr>"
    );
  }

  function updatePagination(products) {
    const container = document.querySelector("[data-products-pagination]");
    const status = document.querySelector("[data-pagination-status]");
    const prev = document.querySelector("[data-prev-page]");
    const next = document.querySelector("[data-next-page]");
    if (!container) return;
    const hasMore = products.length === state.perPage;
    container.hidden = false;
    if (status) status.textContent = "Page " + state.page;
    if (prev) prev.disabled = state.page <= 1;
    if (next) next.disabled = !hasMore;
  }

  function bindRowActions() {
    document.querySelectorAll("[data-edit]").forEach((button) => {
      button.addEventListener("click", () => openProductModal(Number(button.dataset.id)));
    });
    document.querySelectorAll("[data-toggle]").forEach((button) => {
      button.addEventListener("click", () => toggleAvailability(button));
    });
    document.querySelectorAll("[data-delete]").forEach((button) => {
      button.addEventListener("click", () => confirmDelete(button));
    });
    document.querySelectorAll("[data-restore]").forEach((button) => {
      button.addEventListener("click", () => restoreProduct(button));
    });
  }

  // ------------------------------------------------------------- mutations

  async function toggleAvailability(button) {
    const id = button.dataset.id;
    const willBeAvailable = button.dataset.available === "true";
    button.disabled = true;
    try {
      await requestProduct(
        "/api/products/" + encodeURIComponent(id) + "/availability",
        { available: willBeAvailable ? "1" : "0" },
        "PATCH"
      );
      Tapeo.toast((willBeAvailable ? "Enabled" : "Disabled") + " " + button.dataset.name);
      loadProducts();
    } catch (error) {
      Tapeo.toast(error.message, true);
    } finally {
      button.disabled = false;
    }
  }

  function confirmDelete(button) {
    openConfirm(
      "Delete product",
      "Delete “" + button.dataset.name + "”? If any order contains this product it will be archived instead of deleted, so historical reports stay correct.",
      "Delete",
      async () => {
        try {
          const payload = await requestProduct("/api/products/" + encodeURIComponent(button.dataset.id), {}, "DELETE");
          if (payload && payload.action === "archived") {
            Tapeo.toast("“" + button.dataset.name + "” was archived (it appears in orders).");
          } else {
            Tapeo.toast("“" + button.dataset.name + "” deleted.");
          }
          loadProducts();
        } catch (error) {
          Tapeo.toast(error.message, true);
        }
      }
    );
  }

  async function restoreProduct(button) {
    button.disabled = true;
    try {
      await requestProduct("/api/products/" + encodeURIComponent(button.dataset.id) + "/restore", {}, "POST");
      Tapeo.toast("“" + button.dataset.name + "” restored.");
      loadProducts();
    } catch (error) {
      Tapeo.toast(error.message, true);
    } finally {
      button.disabled = false;
    }
  }

  /** Sends a form-encoded mutation with the CSRF token; returns parsed JSON. */
  async function requestProduct(url, fields, method) {
    const body = new URLSearchParams(fields);
    body.set("_csrf", state.csrf);
    const response = await fetch(url, {
      method: method,
      headers: {
        "Content-Type": "application/x-www-form-urlencoded",
        "X-CSRF-Token": state.csrf,
      },
      body: body.toString(),
    });
    let payload = null;
    try { payload = await response.json(); } catch (e) { /* empty body */ }
    if (!response.ok) {
      const error = new Error(payload && payload.error ? String(payload.error) : "Request failed (" + response.status + ")");
      error.status = response.status;
      error.payload = payload;
      throw error;
    }
    return payload;
  }

  // ------------------------------------------------------------- product modal

  function bindModal() {
    const form = document.querySelector("[data-product-form]");
    if (form) form.addEventListener("submit", submitProductForm);
    document.querySelectorAll("[data-product-modal] [data-modal-close]").forEach((button) => {
      button.addEventListener("click", closeProductModal);
    });
    const overlay = document.querySelector("[data-product-modal]");
    if (overlay) {
      overlay.addEventListener("click", (event) => {
        if (event.target === overlay) closeProductModal();
      });
    }
    document.addEventListener("keydown", (event) => {
      if (event.key !== "Escape") return;
      const productModal = document.querySelector("[data-product-modal]");
      if (productModal && !productModal.hidden) closeProductModal();
      const confirmModal = document.querySelector("[data-confirm-modal]");
      if (confirmModal && !confirmModal.hidden) closeConfirm();
    });
  }

  function openProductModal(productId) {
    state.editingId = productId;
    const form = document.querySelector("[data-product-form]");
    const title = document.querySelector("[data-modal-title]");
    clearFormErrors(form);
    const levelError = document.querySelector("[data-form-level-error]");
    if (levelError) levelError.hidden = true;

    if (productId === null) {
      if (title) title.textContent = "New product";
      form.reset();
      form.querySelector("[data-form-id]").value = "";
      form.querySelector("[data-form-available]").checked = true;
      form.querySelector("[data-form-category]").value = "";
    } else {
      if (title) title.textContent = "Edit product";
      fillProductForm(productId);
    }
    const modal = document.querySelector("[data-product-modal]");
    if (modal) modal.hidden = false;
    const nameInput = form.querySelector("#product-name");
    if (nameInput) nameInput.focus();
  }

  function fillProductForm(productId) {
    // Fetch the current list and locate the product (the API is the source).
    // Search across both active and archived products.
    const search = Promise.resolve(Tapeo.fetchJson("/api/products?page=1"))
      .catch(() => ({ products: [] }));
    search
      .then((payload) => (payload.products || []).filter((p) => p.id === productId)[0])
      .then((product) => {
        if (!product) return;
        const form = document.querySelector("[data-product-form]");
        form.querySelector("[data-form-id]").value = String(product.id);
        form.querySelector("#product-name").value = product.name;
        form.querySelector("#product-description").value = product.description || "";
        form.querySelector("[data-form-category]").value = String(product.category_id);
        form.querySelector("#product-unit-cost").value = product.unit_cost;
        form.querySelector("#product-sale-price").value = product.sale_price;
        form.querySelector("#product-display-order").value = String(product.display_order);
        form.querySelector("[data-form-available]").checked = Boolean(product.available);
      })
      .catch((error) => Tapeo.toast(error.message, true));
  }

  function closeProductModal() {
    const modal = document.querySelector("[data-product-modal]");
    if (modal) modal.hidden = true;
    state.editingId = null;
  }

  async function submitProductForm(event) {
    event.preventDefault();
    const form = event.currentTarget;
    clearFormErrors(form);
    const submitButton = form.querySelector("[data-submit-button]");
    if (submitButton) submitButton.disabled = true;

    const fields = {
      name: form.querySelector("#product-name").value,
      description: form.querySelector("#product-description").value,
      category_id: form.querySelector("[data-form-category]").value,
      unit_cost: form.querySelector("#product-unit-cost").value,
      sale_price: form.querySelector("#product-sale-price").value,
      display_order: form.querySelector("#product-display-order").value,
      available: form.querySelector("[data-form-available]").checked ? "1" : "0",
    };

    const editingId = state.editingId;
    const url = editingId === null ? "/api/products" : "/api/products/" + encodeURIComponent(editingId);
    const method = editingId === null ? "POST" : "PUT";

    try {
      await requestProduct(url, fields, method);
      Tapeo.toast(editingId === null ? "Product created." : "Product saved.");
      closeProductModal();
      loadProducts();
    } catch (error) {
      applyFieldErrors(form, error.payload);
    } finally {
      if (submitButton) submitButton.disabled = false;
    }
  }

  /** Shows per-field validation messages returned by the server. */
  function applyFieldErrors(form, payload) {
    const fields = payload && payload.fields ? payload.fields : null;
    if (!fields) {
      const levelError = form.querySelector("[data-form-level-error]");
      if (levelError) {
        levelError.textContent = (payload && payload.error) || "The request failed.";
        levelError.hidden = false;
      }
      return;
    }
    for (const [name, message] of Object.entries(fields)) {
      const errorElement = form.querySelector("[data-error-for=\"" + name + "\"]");
      if (errorElement) {
        errorElement.textContent = message;
        errorElement.hidden = false;
      }
      const input = form.querySelector("[name=\"" + name + "\"], [data-form-" + name + "]");
      if (input && input.setAttribute) input.setAttribute("aria-invalid", "true");
    }
    const firstError = form.querySelector(".field-error:not([hidden])");
    if (firstError) {
      const input = firstError.parentElement && firstError.parentElement.querySelector("input, select, textarea");
      if (input) input.focus();
    }
  }

  function clearFormErrors(form) {
    if (!form) return;
    form.querySelectorAll(".field-error").forEach((element) => {
      element.textContent = "";
      element.hidden = true;
    });
    form.querySelectorAll("[aria-invalid]").forEach((element) => element.removeAttribute("aria-invalid"));
  }

  // ------------------------------------------------------------- confirm dialog

  function bindConfirm() {
    document.querySelectorAll("[data-confirm-modal] [data-confirm-cancel]").forEach((button) => {
      button.addEventListener("click", closeConfirm);
    });
    const overlay = document.querySelector("[data-confirm-modal]");
    if (overlay) {
      overlay.addEventListener("click", (event) => {
        if (event.target === overlay) closeConfirm();
      });
    }
    const accept = document.querySelector("[data-confirm-accept]");
    if (accept) {
      accept.addEventListener("click", () => {
        const action = state.pendingAction;
        closeConfirm();
        if (action) action();
      });
    }
  }

  function openConfirm(title, text, acceptLabel, onAccept) {
    const titleElement = document.querySelector("#confirm-title");
    const textElement = document.querySelector("[data-confirm-text]");
    const acceptButton = document.querySelector("[data-confirm-accept]");
    if (titleElement) titleElement.textContent = title;
    if (textElement) textElement.textContent = text;
    if (acceptButton) acceptButton.textContent = acceptLabel;
    state.pendingAction = onAccept;
    const modal = document.querySelector("[data-confirm-modal]");
    if (modal) modal.hidden = false;
    if (acceptButton) acceptButton.focus();
  }

  function closeConfirm() {
    state.pendingAction = null;
    const modal = document.querySelector("[data-confirm-modal]");
    if (modal) modal.hidden = true;
  }
})();