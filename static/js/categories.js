/* Tapeo administration: category management (create, rename, reorder,
   hide/show, delete only when empty). */
"use strict";

(() => {
  const state = {
    csrf: "",
    editingId: null,
    pendingAction: null,
  };

  document.addEventListener("DOMContentLoaded", init);

  function init() {
    state.csrf = document.body.dataset.csrf || "";
    bindCreateForm();
    bindModal();
    bindConfirm();
    loadCategories();
  }

  // ------------------------------------------------------------- loading

  async function loadCategories() {
    hideError();
    showLoading();
    try {
      // Categories arrive embedded in the page; refresh through the products
      // API is not possible, so re-fetch the page data from the embedded JSON.
      const categories = JSON.parse(document.body.dataset.categories || "[]");
      renderCategories(categories);
    } catch (e) {
      showError("Cannot read the category list.");
    }
  }

  function showLoading() {
    const tbody = document.querySelector("[data-categories-body]");
    if (tbody) {
      tbody.innerHTML =
        "<tr class=\"data-empty-row\"><td colspan=\"6\"><span class=\"skeleton\">Loading categories&hellip;</span></td></tr>";
    }
    const empty = document.querySelector("[data-categories-empty]");
    if (empty) empty.hidden = true;
  }

  function showError(message) {
    const container = document.querySelector("[data-categories-error]");
    const text = document.querySelector("[data-categories-error-text]");
    if (text) text.textContent = message;
    if (container) container.hidden = false;
    const tbody = document.querySelector("[data-categories-body]");
    if (tbody) tbody.innerHTML = "";
  }

  function hideError() {
    const container = document.querySelector("[data-categories-error]");
    if (container) container.hidden = true;
  }

  // ------------------------------------------------------------- rendering

  function renderCategories(categories) {
    const tbody = document.querySelector("[data-categories-body]");
    const empty = document.querySelector("[data-categories-empty]");
    if (!tbody) return;

    if (!categories.length) {
      tbody.innerHTML = "";
      if (empty) empty.hidden = false;
      return;
    }
    if (empty) empty.hidden = true;
    tbody.innerHTML = categories.map(categoryRow).join("");
    bindRowActions();
  }

  function categoryRow(category) {
    const escape = Tapeo.escapeHtml;
    const visibility = category.hidden
      ? "<span class=\"badge badge-cancelled\">Hidden</span>"
      : "<span class=\"badge badge-ready\">Visible</span>";
    const countText =
      category.product_count === 1 ? "1 product" : category.product_count + " products";
    return (
      "<tr class=\"data-row\" data-category-id=\"" + category.id + "\">" +
      "<td class=\"data-cell\">" + escape(category.name) + "</td>" +
      "<td class=\"data-cell\">" + escape(category.description || "") + "</td>" +
      "<td class=\"data-cell numeric\">" + countText + "</td>" +
      "<td class=\"data-cell numeric\">" + category.display_order + "</td>" +
      "<td class=\"data-cell\">" + visibility + "</td>" +
      "<td class=\"data-cell actions-cell\">" +
      "<button class=\"btn btn-sm btn-secondary\" type=\"button\" data-edit-category data-id=\"" + category.id +
      "\" aria-label=\"Edit " + escape(category.name) + "\">Edit</button>" +
      "<button class=\"btn btn-sm " + (category.hidden ? "btn-secondary" : "btn-danger") +
      "\" type=\"button\" data-hide-category data-id=\"" + category.id +
      "\" data-hidden=\"" + (category.hidden ? "true" : "false") + "\" data-name=\"" + escape(category.name) +
      "\" data-description=\"" + escape(category.description || "") +
      "\" data-order=\"" + category.display_order +
      "\" aria-label=\"" + (category.hidden ? "Show " : "Hide ") + escape(category.name) + "\">" +
      (category.hidden ? "Show" : "Hide") + "</button>" +
      "<button class=\"btn btn-sm btn-danger\" type=\"button\" data-delete-category data-id=\"" + category.id +
      "\" data-name=\"" + escape(category.name) + "\" data-count=\"" + category.product_count +
      "\" aria-label=\"Delete " + escape(category.name) + "\">Delete</button>" +
      "</td></tr>"
    );
  }

  function bindRowActions() {
    document.querySelectorAll("[data-edit-category]").forEach((button) => {
      button.addEventListener("click", () => openCategoryModal(Number(button.dataset.id)));
    });
    document.querySelectorAll("[data-hide-category]").forEach((button) => {
      button.addEventListener("click", () => toggleHidden(button));
    });
    document.querySelectorAll("[data-delete-category]").forEach((button) => {
      button.addEventListener("click", () => confirmDelete(button));
    });
  }

  // ------------------------------------------------------------- mutations

  /** Sends a form-encoded mutation with the CSRF token; returns parsed JSON. */
  async function requestCategory(url, fields, method) {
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

  function bindCreateForm() {
    const form = document.querySelector("[data-category-create]");
    if (!form) return;
    form.addEventListener("submit", async (event) => {
      event.preventDefault();
      clearFormErrors(form);
      const button = form.querySelector("[data-category-create-button]");
      if (button) button.disabled = true;
      try {
        await requestCategory("/api/categories", {
          name: form.querySelector("#new-category-name").value,
          display_order: form.querySelector("#new-category-order").value,
        }, "POST");
        Tapeo.toast("Category created.");
        form.reset();
        form.querySelector("#new-category-order").value = "0";
        reloadPage();
      } catch (error) {
        applyFieldErrors(form, error.payload);
      } finally {
        if (button) button.disabled = false;
      }
    });
  }

  async function toggleHidden(button) {
    // data-hidden reflects the current state: the new value is the inverse.
    const hidden = button.dataset.hidden !== "true";
    button.disabled = true;
    try {
      // The update endpoint validates the full form (name, display order),
      // so the quick toggle must resubmit the category's current values
      // together with the new visibility flag.
      await requestCategory("/api/categories/" + encodeURIComponent(button.dataset.id), {
        name: button.dataset.name,
        description: button.dataset.description || "",
        display_order: button.dataset.order || "0",
        hidden: hidden ? "1" : "0",
      }, "PUT");
      Tapeo.toast((hidden ? "Showing" : "Hid") + " category “" + button.dataset.name + "”.");
      reloadPage();
    } catch (error) {
      Tapeo.toast(error.message, true);
    } finally {
      button.disabled = false;
    }
  }

  function confirmDelete(button) {
    const count = Number(button.dataset.count || "0");
    if (count > 0) {
      Tapeo.toast("Category “" + button.dataset.name + "” cannot be deleted: " + count + " product(s) still use it.", true);
      return;
    }
    openConfirm(
      "Delete category",
      "Delete the category “" + button.dataset.name + "”? This cannot be undone.",
      "Delete",
      async () => {
        try {
          await requestCategory("/api/categories/" + encodeURIComponent(button.dataset.id), {}, "DELETE");
          Tapeo.toast("Category “" + button.dataset.name + "” deleted.");
          reloadPage();
        } catch (error) {
          Tapeo.toast(error.message, true);
        }
      }
    );
  }

  /** Full reload keeps the embedded data (and CSRF) consistent. */
  function reloadPage() {
    window.location.reload();
  }

  // ------------------------------------------------------------- modal

  function bindModal() {
    const form = document.querySelector("[data-category-form]");
    if (form) form.addEventListener("submit", submitCategoryForm);
    document.querySelectorAll("[data-category-modal] [data-modal-close]").forEach((button) => {
      button.addEventListener("click", closeModal);
    });
    const overlay = document.querySelector("[data-category-modal]");
    if (overlay) {
      overlay.addEventListener("click", (event) => {
        if (event.target === overlay) closeModal();
      });
    }
  }

  function openCategoryModal(categoryId) {
    state.editingId = categoryId;
    const categories = JSON.parse(document.body.dataset.categories || "[]");
    const category = categories.filter((c) => c.id === categoryId)[0];
    if (!category) return;

    const form = document.querySelector("[data-category-form]");
    clearFormErrors(form);
    const levelError = form.querySelector("[data-form-level-error]");
    if (levelError) levelError.hidden = true;

    form.querySelector("[data-form-id]").value = String(category.id);
    form.querySelector("#category-name").value = category.name;
    form.querySelector("#category-description").value = category.description || "";
    form.querySelector("#category-order").value = String(category.display_order);
    form.querySelector("[data-form-hidden]").checked = Boolean(category.hidden);
    const title = form.querySelector(".modal-title");
    if (title) title.textContent = "Edit category: " + category.name;

    const modal = document.querySelector("[data-category-modal]");
    if (modal) Tapeo.openDialog(modal, "#category-name");
  }

  function closeModal() {
    const modal = document.querySelector("[data-category-modal]");
    if (modal && !modal.hidden) {
      Tapeo.closeTopDialog();
    } else {
      Tapeo.closeDialogs();
    }
    state.editingId = null;
  }

  async function submitCategoryForm(event) {
    event.preventDefault();
    const form = event.currentTarget;
    clearFormErrors(form);
    const submitButton = form.querySelector("[data-submit-button]");
    if (submitButton) submitButton.disabled = true;

    const fields = {
      name: form.querySelector("#category-name").value,
      description: form.querySelector("#category-description").value,
      display_order: form.querySelector("#category-order").value,
      hidden: form.querySelector("[data-form-hidden]").checked ? "1" : "0",
    };

    try {
      await requestCategory("/api/categories/" + encodeURIComponent(state.editingId), fields, "PUT");
      Tapeo.toast("Category saved.");
      closeModal();
      reloadPage();
    } catch (error) {
      applyFieldErrors(form, error.payload);
    } finally {
      if (submitButton) submitButton.disabled = false;
    }
  }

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
      const input = form.querySelector("[name=\"" + name + "\"]");
      if (input && input.setAttribute) input.setAttribute("aria-invalid", "true");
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
    if (modal) Tapeo.openDialog(modal, "[data-confirm-accept]");
  }

  function closeConfirm() {
    state.pendingAction = null;
    const modal = document.querySelector("[data-confirm-modal]");
    if (modal && !modal.hidden) Tapeo.closeTopDialog();
  }
})();