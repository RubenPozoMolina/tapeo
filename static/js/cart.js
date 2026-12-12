/**
 * Tapeo - Shopping Cart JavaScript
 * 
 * Handles cart management with localStorage and AJAX updates.
 */

(function() {
    'use strict';

    // Cart item storage key
    const CART_STORAGE_KEY = 'tapeo_cart';

    /**
     * Get cart from localStorage
     * @returns {Array} Cart items
     */
    function getCart() {
        try {
            const cartJson = localStorage.getItem(CART_STORAGE_KEY);
            return cartJson ? JSON.parse(cartJson) : [];
        } catch (e) {
            console.error('Failed to parse cart:', e);
            return [];
        }
    }

    /**
     * Save cart to localStorage
     * @param {Array} cart - Cart items to save
     */
    function saveCart(cart) {
        try {
            localStorage.setItem(CART_STORAGE_KEY, JSON.stringify(cart));
        } catch (e) {
            console.error('Failed to save cart:', e);
        }
    }

    /**
     * Add item to cart
     * @param {number} productId - Product ID
     * @param {string} productName - Product name
     * @param {number} price - Product price
     */
    function addToCart(productId, productName, price) {
        const cart = getCart();
        const existingItem = cart.find(item => item.productId === productId);

        if (existingItem) {
            existingItem.quantity += 1;
        } else {
            cart.push({
                productId: productId,
                productName: productName,
                price: parseFloat(price),
                quantity: 1
            });
        }

        saveCart(cart);
        updateCartUI();
    }

    /**
     * Remove item from cart
     * @param {number} productId - Product ID to remove
     */
    function removeFromCart(productId) {
        const cart = getCart();
        const newCart = cart.filter(item => item.productId !== productId);
        saveCart(newCart);
        updateCartUI();
    }

    /**
     * Update item quantity in cart
     * @param {number} productId - Product ID
     * @param {number} quantity - New quantity
     */
    function updateQuantity(productId, quantity) {
        const cart = getCart();
        const item = cart.find(item => item.productId === productId);

        if (item) {
            if (quantity <= 0) {
                removeFromCart(productId);
            } else {
                item.quantity = quantity;
                saveCart(cart);
                updateCartUI();
            }
        }
    }

    /**
     * Update cart display on pages with cart items
     */
    function updateCartUI() {
        const cart = getCart();
        const cartItemsContainer = document.querySelector('.cart-items');
        const cartTotalElement = document.querySelector('.cart-total .total');
        const cartCountElement = document.querySelector('.cart-count');

        // Update cart count in header
        if (cartCountElement) {
            const totalItems = cart.reduce((sum, item) => sum + item.quantity, 0);
            cartCountElement.textContent = totalItems > 0 ? ` (${totalItems})` : '';
        }

        // Update cart items display (on cart page)
        if (cartItemsContainer && cartItemsContainer.closest('.cart-page')) {
            updateCartPageDisplay(cart, cartItemsContainer, cartTotalElement);
        }
    }

    /**
     * Update the cart page display
     * @param {Array} cart - Cart items
     * @param {HTMLElement} container - Container element
     * @param {HTMLElement} totalElement - Total display element
     */
    function updateCartPageDisplay(cart, container, totalElement) {
        if (cart.length === 0) {
            container.innerHTML = '<p>Your cart is empty. <a href="/menu">Browse the menu</a>.</p>';
            if (totalElement) {
                totalElement.textContent = '$0.00';
            }
            return;
        }

        let html = '';
        let total = 0;

        cart.forEach(item => {
            const itemTotal = item.price * item.quantity;
            total += itemTotal;

            html += `
                <article class="cart-item">
                    <h3>${escapeHtml(item.productName)}</h3>
                    <div class="quantity-controls">
                        <button class="decrease" data-id="${item.productId}" aria-label="Decrease quantity">−</button>
                        <span>${item.quantity} x $${item.price.toFixed(2)}</span>
                        <button class="increase" data-id="${item.productId}" aria-label="Increase quantity">+</button>
                    </div>
                    <span class="item-total">$${itemTotal.toFixed(2)}</span>
                </article>
            `;
        });

        container.innerHTML = html;
        if (totalElement) {
            totalElement.textContent = `$${total.toFixed(2)}`;
        }

        // Reattach event listeners
        attachQuantityListeners();
    }

    /**
     * Attach event listeners to quantity buttons
     */
    function attachQuantityListeners() {
        document.querySelectorAll('.decrease').forEach(button => {
            button.addEventListener('click', function() {
                const productId = parseInt(this.dataset.id);
                const cart = getCart();
                const item = cart.find(i => i.productId === productId);
                if (item) {
                    updateQuantity(productId, item.quantity - 1);
                }
            });
        });

        document.querySelectorAll('.increase').forEach(button => {
            button.addEventListener('click', function() {
                const productId = parseInt(this.dataset.id);
                const cart = getCart();
                const item = cart.find(i => i.productId === productId);
                if (item) {
                    updateQuantity(productId, item.quantity + 1);
                }
            });
        });
    }

    /**
     * Escape HTML to prevent XSS
     * @param {string} str - String to escape
     * @returns {string} Escaped string
     */
    function escapeHtml(str) {
        const div = document.createElement('div');
        div.textContent = str;
        return div.innerHTML;
    }

    /**
     * Clear cart
     */
    function clearCart() {
        localStorage.removeItem(CART_STORAGE_KEY);
        updateCartUI();
    }

    /**
     * Get total items in cart
     * @returns {number} Total item count
     */
    function getCartCount() {
        const cart = getCart();
        return cart.reduce((sum, item) => sum + item.quantity, 0);
    }

    /**
     * Get total cart value
     * @returns {number} Total value
     */
    function getCartTotal() {
        const cart = getCart();
        return cart.reduce((sum, item) => sum + (item.price * item.quantity), 0);
    }

    // Public API
    window.TapeoCart = {
        getCart: getCart,
        addToCart: addToCart,
        removeFromCart: removeFromCart,
        updateQuantity: updateQuantity,
        clearCart: clearCart,
        getCartCount: getCartCount,
        getCartTotal: getCartTotal,
        updateCartUI: updateCartUI
    };

    // Initialize on page load
    document.addEventListener('DOMContentLoaded', function() {
        updateCartUI();
    });

    // Add to cart form handlers
    document.addEventListener('DOMContentLoaded', function() {
        const addToCartForms = document.querySelectorAll('form[action="/cart"]');
        
        addToCartForms.forEach(function(form) {
            form.addEventListener('submit', function(e) {
                e.preventDefault();
                
                const productId = this.querySelector('input[name="product_id"]').value;
                const quantity = parseInt(this.querySelector('input[name="quantity"]').value) || 1;
                
                // Get product info from the product card
                const productCard = this.closest('.product');
                const productName = productCard.querySelector('h3').textContent;
                const priceText = productCard.querySelector('.price').textContent;
                const price = parseFloat(priceText.replace('$', ''));
                
                // Add to cart multiple times for quantity
                for (let i = 0; i < quantity; i++) {
                    addToCart(parseInt(productId), productName, price);
                }
                
                // Show feedback
                showFeedback('Added to cart!');
                
                // Optional: redirect to cart or stay on menu
                // window.location.href = '/cart';
            });
        });
    });

    /**
     * Show temporary feedback message
     * @param {string} message - Message to show
     */
    function showFeedback(message) {
        // Remove existing feedback
        const existing = document.querySelector('.cart-feedback');
        if (existing) existing.remove();

        // Create feedback element
        const feedback = document.createElement('div');
        feedback.className = 'cart-feedback';
        feedback.textContent = message;
        feedback.style.cssText = `
            position: fixed;
            bottom: 20px;
            right: 20px;
            background: #27ae60;
            color: white;
            padding: 1rem 1.5rem;
            border-radius: 4px;
            box-shadow: 0 4px 8px rgba(0,0,0,0.2);
            z-index: 1000;
            animation: fadeIn 0.3s;
        `;

        document.body.appendChild(feedback);

        // Remove after 2 seconds
        setTimeout(() => {
            feedback.style.animation = 'fadeOut 0.3s';
            setTimeout(() => feedback.remove(), 300);
        }, 2000);
    }

    // Add CSS for feedback animation
    const style = document.createElement('style');
    style.textContent = `
        @keyframes fadeIn {
            from { opacity: 0; transform: translateY(10px); }
            to { opacity: 1; transform: translateY(0); }
        }
        @keyframes fadeOut {
            from { opacity: 1; transform: translateY(0); }
            to { opacity: 0; transform: translateY(-10px); }
        }
    `;
    document.head.appendChild(style);

})();
