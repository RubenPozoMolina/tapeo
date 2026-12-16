/* Tapeo administration: order status updates and cost report rendering. */
"use strict";

(() => {
  const STATUSES = ["received", "preparing", "ready", "delivered", "cancelled"];

  document.addEventListener("DOMContentLoaded", () => {
    initOrderStatusForms();
    initReportsPage();
  });

  // ----------------------------------------------------------- order status

  function initOrderStatusForms() {
    document.querySelectorAll("[data-status-form]").forEach((form) => {
      form.addEventListener("submit", submitStatusChange);
    });
  }

  async function submitStatusChange(event) {
    event.preventDefault();
    const form = event.currentTarget;
    const row = form.closest("tr[data-order-id]");
    const select = form.querySelector("[data-status-select]");
    if (!row || !select) return;

    const orderId = row.dataset.orderId;
    const body = new URLSearchParams();
    body.set("status", select.value);
    const csrf = form.querySelector("input[name='_csrf']");
    if (csrf) body.set("_csrf", csrf.value);

    const button = form.querySelector("button");
    if (button) button.disabled = true;

    try {
      const response = await fetch("/admin/orders/" + encodeURIComponent(orderId) + "/status", {
        method: "POST",
        headers: { "Content-Type": "application/x-www-form-urlencoded" },
        body: body.toString(),
      });
      if (!response.ok) {
        const payload = await response.json().catch(() => null);
        throw new Error(payload && payload.error ? payload.error : "Status update failed");
      }
      Tapeo.toast("Order " + row.querySelector(".data-cell").textContent + " → " + select.value);
      row.dataset.status = select.value;
      const badge = row.querySelector("[data-status-badge]");
      if (badge) {
        badge.className = "badge badge-" + select.value;
        badge.textContent = select.value;
      }
      const tbody = document.querySelector("[data-orders-body]");
      if (tbody && !tbody.querySelector("[data-order-id]")) {
        tbody.innerHTML = "<tr class=\"data-empty-row\"><td colspan=\"7\">No orders yet.</td></tr>";
      }
    } catch (error) {
      Tapeo.toast(error.message, true);
    } finally {
      if (button) button.disabled = false;
    }
  }

  // ----------------------------------------------------------------- reports

  function initReportsPage() {
    const body = document.body;
    if (!body || body.dataset.hasReport !== "true") return;

    let report = null;
    try {
      report = JSON.parse(body.dataset.reportJson || "{}");
    } catch (e) {
      report = null;
    }
    if (!report || !report.totals) return;

    renderTotals(report.totals);
    renderDayTable(report.by_day || []);
    renderBarChart(document.querySelector("[data-report-by-product]"), report.by_product || [], "revenue");
    renderBarChart(document.querySelector("[data-report-by-category]"), report.by_category || [], "revenue");

    // Keep the CSV export link in sync with the selected range.
    const csvLink = document.querySelector("[data-csv-link]");
    const form = document.querySelector("[data-report-form]");
    if (csvLink && form) {
      const syncCsvLink = () => {
        const from = form.querySelector("#from");
        const to = form.querySelector("#to");
        const params = new URLSearchParams();
        if (from && from.value) params.set("from", from.value);
        if (to && to.value) params.set("to", to.value);
        const query = params.toString();
        csvLink.href = "/api/reports/cost/csv" + (query ? "?" + query : "");
      };
      form.addEventListener("submit", () => setTimeout(syncCsvLink, 0));

      // Quick ranges: today / last 7 days / last 30 days fill the date inputs.
      form.querySelectorAll("[data-range-days]").forEach((button) => {
        button.addEventListener("click", () => {
          const days = Number(button.dataset.rangeDays);
          const from = form.querySelector("#from");
          const to = form.querySelector("#to");
          const now = new Date();
          const today = now.toISOString().slice(0, 10);
          if (from) from.value = days === 0 ? today : isoDaysAgo(days);
          if (to) to.value = today;
          form.submit();
        });
      });
    }
  }

  /** Returns the date string `days` days before today (YYYY-MM-DD). */
  function isoDaysAgo(days) {
    const date = new Date();
    date.setDate(date.getDate() - days);
    return date.toISOString().slice(0, 10);
  }

  function renderTotals(totals) {
    setText("[data-total-cost]", Tapeo.formatMoney(totals.cost));
    setText("[data-total-revenue]", Tapeo.formatMoney(totals.revenue));
    const margin = Number(totals.revenue) - Number(totals.cost);
    const marginElement = document.querySelector("[data-total-margin]");
    if (marginElement) {
      marginElement.textContent = Tapeo.formatMoney(margin);
      marginElement.classList.toggle("kpi-value-negative", margin < 0);
      marginElement.classList.toggle("kpi-value-positive", margin >= 0);
    }
  }

  function setText(selector, text) {
    const element = document.querySelector(selector);
    if (element) element.textContent = text;
  }

  function renderDayTable(rows) {
    const tbody = document.querySelector("[data-report-by-day]");
    if (!tbody) return;
    if (!rows.length) {
      tbody.innerHTML = "<tr class=\"data-empty-row\"><td colspan=\"5\">No data for the selected range.</td></tr>";
      return;
    }
    tbody.innerHTML = rows.map((row) => `
      <tr>
        <td>${Tapeo.escapeHtml(row.label)}</td>
        <td>${row.quantity}</td>
        <td>${Tapeo.formatMoney(row.cost)}</td>
        <td>${Tapeo.formatMoney(row.revenue)}</td>
        <td>${Tapeo.formatMoney(Number(row.revenue) - Number(row.cost))}</td>
      </tr>`).join("");
  }

  function renderBarChart(container, rows, valueKey) {
    if (!container) return;
    if (!rows.length) {
      container.innerHTML = "<p class=\"empty-state-text\">No data for the selected range.</p>";
      return;
    }
    const max = rows.reduce((largest, row) => Math.max(largest, Number(row[valueKey]) || 0), 0);
    container.innerHTML = rows.map((row) => {
      const value = Number(row[valueKey]) || 0;
      const width = max > 0 ? Math.round((value / max) * 100) : 0;
      return `
        <div class="bar-row" title="${Tapeo.escapeHtml(row.label)}: ${Tapeo.formatMoney(value)}">
          <span class="bar-label">${Tapeo.escapeHtml(row.label)} (${row.quantity})</span>
          <span class="bar-track"><span class="bar-fill bar-fill-positive" style="width:${width}%"></span></span>
          <span class="bar-value">${Tapeo.formatMoney(value)}</span>
        </div>`;
    }).join("");
  }
})();