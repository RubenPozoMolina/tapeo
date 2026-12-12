/**
 * Tapeo - Admin Panel JavaScript
 * 
 * Handles admin-specific interactions and AJAX functionality.
 */

(function() {
    'use strict';

    /**
     * Confirm status change before submitting
     * @param {Event} event - Form submit event
     * @param {string} orderId - Order ID
     * @param {string} newStatus - New status
     */
    function confirmStatusChange(event, orderId, newStatus) {
        const statusLabels = {
            'received': 'change to Received',
            'preparing': 'change to Preparing',
            'ready': 'change to Ready',
            'delivered': 'change to Delivered',
            'cancelled': 'CANCEL'
        };

        const message = `Are you sure you want to ${statusLabels[newStatus] || 'update'} order ${orderId}?`;
        
        if (!confirm(message)) {
            event.preventDefault();
            return false;
        }

        // Add loading state
        const submitButton = event.target.querySelector('button[type="submit"]');
        if (submitButton) {
            submitButton.disabled = true;
            submitButton.textContent = 'Updating...';
        }

        return true;
    }

    /**
     * Search orders by customer name or order number
     * @param {Event} event - Form submit event
     */
    function searchOrders(event) {
        event.preventDefault();

        const form = event.target;
        const query = form.querySelector('input[name="search"]').value.trim().toLowerCase();
        
        if (!query) {
            return;
        }

        // Filter visible order rows
        document.querySelectorAll('.orders-table tbody tr').forEach(function(row) {
            const orderNumber = row.querySelector('td:first-child').textContent.toLowerCase();
            const customerName = row.querySelector('td:nth-child(2)').textContent.toLowerCase();
            
            if (orderNumber.includes(query) || customerName.includes(query)) {
                row.style.display = '';
            } else {
                row.style.display = 'none';
            }
        });

        // Show message if no results
        const visibleRows = document.querySelectorAll('.orders-table tbody tr[style=""]');
        const totalRows = document.querySelectorAll('.orders-table tbody tr');
        
        if (visibleRows.length === 0 && totalRows.length > 0) {
            showNotification('No orders found matching your search.', 'info');
        }
    }

    /**
     * Show notification message
     * @param {string} message - Message to display
     * @param {string} type - Notification type (success, error, info)
     */
    function showNotification(message, type) {
        const notifications = document.querySelector('.notifications');
        if (!notifications) {
            return;
        }

        const notification = document.createElement('div');
        notification.className = `notification notification-${type}`;
        notification.textContent = message;
        
        notification.style.cssText = `
            padding: 1rem;
            margin-bottom: 1rem;
            border-radius: 4px;
            border-left: 4px solid;
            animation: slideIn 0.3s;
        `;

        // Set colors based on type
        const colors = {
            success: { bg: '#d4edda', border: '#28a745', color: '#155724' },
            error: { bg: '#f8d7da', border: '#dc3545', color: '#721c24' },
            info: { bg: '#d1ecf1', border: '#17a2b8', color: '#0c5460' }
        };

        const color = colors[type] || colors.info;
        notification.style.background = color.bg;
        notification.style.borderColor = color.border;
        notification.style.color = color.color;
        notification.style.borderLeftColor = color.border;

        notifications.appendChild(notification);

        // Remove after 5 seconds
        setTimeout(() => {
            notification.style.animation = 'slideOut 0.3s';
            setTimeout(() => notification.remove(), 300);
        }, 5000);
    }

    /**
     * Export orders to CSV
     * @param {string} format - Export format
     */
    function exportOrders(format) {
        // This would typically be handled by the backend
        // For now, create a simple link and trigger download
        const link = document.createElement('a');
        link.href = `/admin/reports/${format}.csv`;
        link.download = `tapeo_orders_${format}_${getCurrentDate()}.csv`;
        document.body.appendChild(link);
        link.click();
        document.body.removeChild(link);
    }

    /**
     * Get current date for filename
     * @returns {string} Date string
     */
    function getCurrentDate() {
        const now = new Date();
        const year = now.getFullYear();
        const month = String(now.getMonth() + 1).padStart(2, '0');
        const day = String(now.getDate()).padStart(2, '0');
        return `${year}${month}${day}`;
    }

    /**
     * Set minimum date on date input to today
     * @param {HTMLInputElement} input - Date input element
     */
    function setMinDate(input) {
        const today = new Date();
        const year = today.getFullYear();
        const month = String(today.getMonth() + 1).padStart(2, '0');
        const day = String(today.getDate()).padStart(2, '0');
        input.min = `${year}-${month}-${day}`;
    }

    /**
     * Initialize date pickers
     */
    function initDatePickers() {
        document.querySelectorAll('input[type="date"]').forEach(function(input) {
            // Set max date to today + 30 days
            const maxDate = new Date();
            maxDate.setDate(maxDate.getDate() + 30);
            const year = maxDate.getFullYear();
            const month = String(maxDate.getMonth() + 1).padStart(2, '0');
            const day = String(maxDate.getDate()).padStart(2, '0');
            input.max = `${year}-${month}-${day}`;
        });
    }

    /**
     * Initialize status change confirmation
     */
    function initStatusChange() {
        document.querySelectorAll('form.status-form').forEach(function(form) {
            form.addEventListener('submit', function(event) {
                const statusSelect = this.querySelector('select[name="status"]');
                if (statusSelect) {
                    const newStatus = statusSelect.value;
                    confirmStatusChange(event, null, newStatus);
                }
            });
        });
    }

    /**
     * Initialize order search
     */
    function initOrderSearch() {
        const searchForm = document.querySelector('form#orderSearch');
        if (searchForm) {
            searchForm.addEventListener('submit', searchOrders);
        }
    }

    /**
     * Initialize export buttons
     */
    function initExportButtons() {
        document.querySelectorAll('.export-btn').forEach(function(button) {
            button.addEventListener('click', function(event) {
                event.preventDefault();
                const format = this.dataset.format || 'by_day';
                exportOrders(format);
            });
        });
    }

    // Animation CSS
    const css = document.createElement('style');
    css.textContent = `
        @keyframes slideIn {
            from { opacity: 0; transform: translateX(100%); }
            to { opacity: 1; transform: translateX(0); }
        }
        @keyframes slideOut {
            from { opacity: 1; transform: translateX(0); }
            to { opacity: 0; transform: translateX(100%); }
        }
        .notification {
            position: fixed;
            bottom: 20px;
            right: 20px;
            z-index: 1000;
        }
        .notifications {
            position: fixed;
            bottom: 0;
            right: 0;
            padding: 1rem;
            z-index: 1000;
        }
    `;
    document.head.appendChild(css);

    // Initialize on page load
    document.addEventListener('DOMContentLoaded', function() {
        initStatusChange();
        initOrderSearch();
        initExportButtons();
        initDatePickers();

        // Add notifications container if not exists
        if (!document.querySelector('.notifications')) {
            const container = document.createElement('div');
            container.className = 'notifications';
            document.body.appendChild(container);
        }
    });

    // Public API
    window.TapeoAdmin = {
        showNotification: showNotification,
        exportOrders: exportOrders,
        confirmStatusChange: confirmStatusChange
    };

})();
