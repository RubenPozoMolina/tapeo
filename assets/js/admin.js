/* Tapeo - Admin Area JavaScript */

/**
 * Update order status
 * @param {number} orderId - Order ID
 * @param {string} newStatus - New status value
 */
async function updateOrderStatus(orderId, newStatus) {
    const csrfToken = getCsrfToken();
    
    if (!csrfToken) {
        showToast('CSRF token missing', 'error');
        return;
    }

    const formData = new FormData();
    formData.append('status', newStatus);
    formData.append('csrf_token', csrfToken);

    try {
        const response = await fetch(`/admin/orders/${orderId}`, {
            method: 'POST',
            body: formData
        });

        const result = await response.json();

        if (result.success || response.ok) {
            showToast('Order status updated', 'success');
            // Reload order row or page
            setTimeout(() => {
                window.location.href = '/admin/orders';
            }, 1000);
        } else {
            throw new Error(result.error || 'Failed to update status');
        }
    } catch (error) {
        showToast(error.message, 'error');
    }
}

/**
 * Get CSRF token from page
 * @returns {string} CSRF token
 */
function getCsrfToken() {
    const hiddenInput = document.getElementById('csrf_token');
    return hiddenInput ? hiddenInput.value : '';
}

/**
 * Initialize date range picker
 * @param {number} defaultDays - Default number of days to show (default: 30)
 */
function initDateRange(defaultDays = 30) {
    const startDate = document.getElementById('start_date');
    const endDate = document.getElementById('end_date');

    if (startDate && endDate) {
        // Set default end date to today
        const today = new Date();
        endDate.value = formatDate(today);

        // Set default start date to N days ago
        const startDateObj = new Date();
        startDateObj.setDate(today.getDate() - defaultDays);
        startDate.value = formatDate(startDateObj);
    }
}

/**
 * Format date to YYYY-MM-DD
 * @param {Date} date - Date to format
 * @returns {string} Formatted date string
 */
function formatDate(date) {
    const year = date.getFullYear();
    const month = String(date.getMonth() + 1).padStart(2, '0');
    const day = String(date.getDate()).padStart(2, '0');
    return `${year}-${month}-${day}`;
}

/**
 * Show toast notification (admin version)
 * @param {string} message - Message
 * @param {string} type - Type (success, error, warning, info)
 */
function showToast(message, type = 'info') {
    // Reuse the global showToast if available
    if (typeof window.showToast === 'function') {
        window.showToast(message, type);
    } else {
        const toast = document.createElement('div');
        toast.className = `toast toast-${type}`;
        toast.textContent = message;
        toast.style.cssText = `
            position: fixed;
            bottom: 20px;
            right: 20px;
            padding: 16px 24px;
            border-radius: 8px;
            background: ${type === 'success' ? '#4CAF50' : type === 'error' ? '#D32F2F' : '#2196F3'};
            color: white;
            z-index: 9999;
            box-shadow: 0 4px 6px rgba(0,0,0,0.1);
            animation: slideIn 0.3s ease;
        `;

        document.body.appendChild(toast);

        setTimeout(() => {
            toast.style.animation = 'slideOut 0.3s ease';
            setTimeout(() => toast.remove(), 300);
        }, 3000);
    }
}

/**
 * Show order details in modal
 * @param {number} orderId - Order ID
 */
async function showOrderItems(orderId) {
    try {
        const response = await fetch(`/admin/orders/${orderId}`);
        const html = await response.text();
        
        const modal = document.getElementById('order-items-modal');
        const content = document.getElementById('order-items-content');
        
        if (modal && content) {
            // Parse the order details from response
            content.innerHTML = '<p>Order details loading...</p>';
            modal.style.display = 'flex';
        }
    } catch (error) {
        showToast('Failed to load order details', 'error');
    }
}

/**
 * Close modal
 */
function closeModal() {
    const modal = document.getElementById('order-items-modal');
    if (modal) {
        modal.style.display = 'none';
    }
}

/**
 * Filter orders by status
 * @param {string} status - Status to filter by
 */
function filterOrdersByStatus(status) {
    const rows = document.querySelectorAll('.orders-table tbody tr');
    
    rows.forEach(row => {
        const statusCell = row.querySelector('.orders-table td:last-child') || 
                          row.querySelector('.status');
        
        if (statusCell) {
            const cellStatus = statusCell.textContent.trim().toLowerCase();
            if (status === 'all' || cellStatus === status) {
                row.style.display = '';
            } else {
                row.style.display = 'none';
            }
        }
    });
}

/**
 * Initialize order status dropdowns
 */
function initOrderStatusDropdowns() {
    document.querySelectorAll('[data-order-status-select]').forEach(select => {
        select.addEventListener('change', function() {
            const orderId = this.dataset.orderId;
            const newStatus = this.value;
            
            if (orderId && newStatus) {
                updateOrderStatus(parseInt(orderId), newStatus);
            }
        });
    });
}

/**
 * Initialize CSV export
 */
function initCsvExport() {
    const exportLink = document.querySelector('a[href*="export.csv"]');
    if (exportLink) {
        exportLink.addEventListener('click', function(e) {
            // Already handled by server - just show loading state
            this.textContent = 'Exporting...';
        });
    }
}

/**
 * Initialize admin functionality
 */
document.addEventListener('DOMContentLoaded', function() {
    // Initialize date range
    initDateRange(30);
    
    // Initialize order status dropdowns
    initOrderStatusDropdowns();
    
    // Initialize CSV export
    initCsvExport();
    
    // Add confirmation for destructive actions
    document.querySelectorAll('[data-confirm]').forEach(element => {
        element.addEventListener('click', function(e) {
            const message = this.dataset.confirm || 'Are you sure?';
            if (!confirm(message)) {
                e.preventDefault();
            }
        });
    });
    
    // Status change select boxes
    document.querySelectorAll('[data-status-select]').forEach(select => {
        select.addEventListener('change', function() {
            const orderId = this.dataset.orderId;
            const newStatus = this.value;
            
            if (orderId && newStatus) {
                updateOrderStatus(parseInt(orderId), newStatus);
            }
        });
    });
});
