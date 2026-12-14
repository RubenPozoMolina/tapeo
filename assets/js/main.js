/* Tapeo - Common JavaScript Utilities */

/**
 * Format currency value
 * @param {number} value - Currency value in cents or whole units
 * @param {string} currency - Currency symbol (default: €)
 * @returns {string} Formatted currency string
 */
function formatCurrency(value, currency = '€') {
    if (typeof value === 'string') {
        value = parseFloat(value);
    }
    return currency + value.toFixed(2);
}

/**
 * Escape HTML special characters
 * @param {string} str - String to escape
 * @returns {string} Escaped string
 */
function escapeHtml(str) {
    if (typeof str !== 'string') return str;
    const div = document.createElement('div');
    div.textContent = str;
    return div.innerHTML;
}

/**
 * Show a toast notification
 * @param {string} message - Message to display
 * @param {string} type - Type (success, error, warning, info)
 * @param {number} duration - Duration in milliseconds (default: 3000)
 */
function showToast(message, type = 'info', duration = 3000) {
    const toast = document.createElement('div');
    toast.className = `toast toast-${type}`;
    toast.textContent = message;
    toast.style.cssText = `
        position: fixed;
        bottom: 20px;
        right: 20px;
        padding: 16px 24px;
        border-radius: 8px;
        background: ${type === 'success' ? '#4CAF50' : type === 'error' ? '#D32F2F' : type === 'warning' ? '#FF9800' : '#2196F3'};
        color: white;
        z-index: 9999;
        box-shadow: 0 4px 6px rgba(0,0,0,0.1);
        animation: slideIn 0.3s ease;
    `;

    document.body.appendChild(toast);

    setTimeout(() => {
        toast.style.animation = 'slideOut 0.3s ease';
        setTimeout(() => toast.remove(), 300);
    }, duration);
}

/**
 * Close all modals
 */
function closeAllModals() {
    document.querySelectorAll('.modal, .modal.open').forEach(modal => {
        modal.style.display = 'none';
        modal.classList.remove('open');
    });
    document.querySelectorAll('.cart-drawer').forEach(drawer => {
        drawer.classList.remove('open');
    });
}

/**
 * Debounce function
 * @param {Function} func - Function to debounce
 * @param {number} wait - Wait time in milliseconds
 * @returns {Function} Debounced function
 */
function debounce(func, wait = 300) {
    let timeout;
    return function executedFunction(...args) {
        clearTimeout(timeout);
        timeout = setTimeout(() => func.apply(this, args), wait);
    };
}

/**
 * Get CSRF token from form data
 * @returns {string} CSRF token value
 */
function getCsrfToken() {
    const hiddenInput = document.getElementById('csrf_token');
    if (hiddenInput) {
        return hiddenInput.value;
    }
    // Also check form inputs with name="csrf_token"
    const tokenInput = document.querySelector('input[name="csrf_token"]');
    return tokenInput ? tokenInput.value : '';
}

/**
 * Initialize tooltips
 */
function initTooltips() {
    const tooltips = document.querySelectorAll('[data-tooltip]');
    tooltips.forEach(el => {
        el.addEventListener('mouseenter', (e) => {
            const tooltip = document.createElement('div');
            tooltip.className = 'tooltip';
            tooltip.textContent = el.getAttribute('data-tooltip');
            tooltip.style.cssText = `
                position: absolute;
                background: var(--color-text, #333);
                color: white;
                padding: 4px 8px;
                border-radius: 4px;
                font-size: 12px;
                z-index: 1000;
                pointer-events: none;
            `;
            tooltip.style.left = e.pageX + 10 + 'px';
            tooltip.style.top = e.pageY + 10 + 'px';
            document.body.appendChild(tooltip);

            el._tooltip = tooltip;
        });

        el.addEventListener('mouseleave', () => {
            if (el._tooltip) {
                el._tooltip.remove();
                el._tooltip = null;
            }
        });
    });
}

/**
 * Add keyboard event listeners for accessibility
 */
function initKeyboardNavigation() {
    document.addEventListener('keydown', (e) => {
        // Close modals on Escape
        if (e.key === 'Escape') {
            closeAllModals();
        }

        // Access form fields with Alt + letter
        if (e.altKey) {
            const letter = e.key.toLowerCase();
            // Can be extended for custom shortcuts
        }
    });
}

/**
 * Initialize accessibility features
 */
function initAccessibility() {
    // Focus trap for modals
    document.addEventListener('keydown', function(e) {
        const modal = document.querySelector('.modal.open') || document.querySelector('.modal[style*="display: flex"]');
        if (!modal) return;

        const focusable = modal.querySelectorAll('button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])');
        const firstFocusable = focusable[0];
        const lastFocusable = focusable[focusable.length - 1];

        if (e.key === 'Tab') {
            if (e.shiftKey) {
                if (document.activeElement === firstFocusable) {
                    e.preventDefault();
                    lastFocusable.focus();
                }
            } else {
                if (document.activeElement === lastFocusable) {
                    e.preventDefault();
                    firstFocusable.focus();
                }
            }
        }
    });
}

/**
 * Initialize all utilities
 */
document.addEventListener('DOMContentLoaded', function() {
    initTooltips();
    initKeyboardNavigation();
    initAccessibility();
});

// Export functions if module system is used
if (typeof module !== 'undefined' && module.exports) {
    module.exports = {
        formatCurrency,
        escapeHtml,
        showToast,
        closeAllModals,
        debounce,
        getCsrfToken
    };
}
