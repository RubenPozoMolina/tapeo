/**
 * Tapeo - Main application module
 * Shared functionality across the application
 */

// Utility: Escape HTML to prevent XSS
export function escapeHtml(str) {
    const div = document.createElement('div');
    div.textContent = str;
    return div.innerHTML;
}

// Utility: Show error message
export function showError(message) {
    // Create or find error container
    let errorContainer = document.getElementById('error-message');
    if (!errorContainer) {
        errorContainer = document.createElement('div');
        errorContainer.id = 'error-message';
        errorContainer.className = 'error-message';
        const firstForm = document.querySelector('form');
        if (firstForm) {
            firstForm.insertBefore(errorContainer, firstForm.firstChild);
        }
    }
    
    errorContainer.textContent = message;
    errorContainer.style.display = 'block';
    
    // Hide after 5 seconds
    setTimeout(() => {
        errorContainer.style.display = 'none';
    }, 5000);
}

// Utility: Show success message
export function showSuccess(message) {
    let successContainer = document.getElementById('success-message');
    if (!successContainer) {
        successContainer = document.createElement('div');
        successContainer.id = 'success-message';
        successContainer.style.cssText = `
            background-color: #e8f5e9;
            color: #388e3c;
            padding: 1rem;
            border-radius: 4px;
            margin-bottom: 1rem;
            display: none;
        `;
        const firstForm = document.querySelector('form');
        if (firstForm) {
            firstForm.insertBefore(successContainer, firstForm.firstChild);
        }
    }
    
    successContainer.textContent = message;
    successContainer.style.display = 'block';
}

// Utility: Format currency
export function formatCurrency(amount) {
    return new Intl.NumberFormat('en-US', {
        style: 'currency',
        currency: 'USD'
    }).format(amount);
}

// Initialize when DOM is ready
document.addEventListener('DOMContentLoaded', () => {
    console.log('Tapeo application initialized');
});
