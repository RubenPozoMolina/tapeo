/* Tapeo - Public Area JavaScript */

/**
 * Cart management using localStorage
 */
const Cart = {
    key: 'tapeo_cart',

    get: function() {
        try {
            const data = localStorage.getItem(this.key);
            return data ? JSON.parse(data) : [];
        } catch (e) {
            console.error('Error reading cart:', e);
            return [];
        }
    },

    set: function(items) {
        try {
            localStorage.setItem(this.key, JSON.stringify(items));
            this.updateUI();
        } catch (e) {
            console.error('Error saving cart:', e);
            showToast('Failed to save cart', 'error');
        }
    },

    add: function(productId, productName, unitPrice, quantity = 1) {
        const items = this.get();
        const existingIndex = items.findIndex(item => item.productId === productId);

        if (existingIndex >= 0) {
            items[existingIndex].quantity += quantity;
        } else {
            items.push({
                productId,
                productName,
                unitPrice,
                quantity
            });
        }

        this.set(items);
        showToast(`Added ${productName} to cart`, 'success');
    },

    remove: function(productId) {
        const items = this.get();
        const item = items.find(i => i.productId === productId);
        
        items.splice(items.findIndex(i => i.productId === productId), 1);
        this.set(items);

        if (item) {
            showToast(`Removed ${item.productName} from cart`, 'info');
        }
    },

    updateQuantity: function(productId, quantity) {
        const items = this.get();
        const item = items.find(i => i.productId === productId);

        if (item) {
            if (quantity <= 0) {
                this.remove(productId);
            } else {
                item.quantity = quantity;
                this.set(items);
            }
        }
    },

    getTotal: function() {
        const items = this.get();
        return items.reduce((sum, item) => sum + (item.unitPrice * item.quantity), 0);
    },

    getItemCount: function() {
        const items = this.get();
        return items.reduce((sum, item) => sum + item.quantity, 0);
    },

    clear: function() {
        this.set([]);
        showToast('Cart cleared', 'info');
    },

    updateUI: function() {
        // Update cart count in UI if exists
        const cartCount = document.querySelector('[data-cart-count]');
        if (cartCount) {
            const count = this.getItemCount();
            cartCount.textContent = count;
            cartCount.style.display = count > 0 ? 'inline-block' : 'none';
        }

        // Update cart items display
        const cartItemsContainer = document.getElementById('cart-items');
        if (cartItemsContainer) {
            const items = this.get();
            
            if (items.length === 0) {
                cartItemsContainer.innerHTML = '<div class="cart-empty"><p>Your cart is empty</p></div>';
            } else {
                let html = '';
                items.forEach(item => {
                    html += `
                        <div class="cart-item" data-product-id="${item.productId}">
                            <div class="cart-item-info">
                                <span class="cart-item-name">${escapeHtml(item.productName)}</span>
                                <span class="cart-item-price">${formatCurrency(item.unitPrice)}</span>
                            </div>
                            <div class="cart-item-quantity">
                                <button onclick="Cart.updateQuantity(${item.productId}, ${item.quantity - 1})">−</button>
                                <span>${item.quantity}</span>
                                <button onclick="Cart.updateQuantity(${item.productId}, ${item.quantity + 1})">+</button>
                                <button class="cart-item-remove" onclick="Cart.remove(${item.productId})">×</button>
                            </div>
                        </div>
                    `;
                });
                cartItemsContainer.innerHTML = html;
            }

            // Update total
            const cartTotal = document.getElementById('cart-total');
            if (cartTotal) {
                cartTotal.textContent = formatCurrency(this.getTotal());
            }
        }
    }
};

/**
 * Cart drawer control
 */
const CartDrawer = {
    open: function() {
        const drawer = document.querySelector('.cart-drawer');
        if (drawer) {
            drawer.classList.add('open');
            document.body.style.overflow = 'hidden';
        }
    },

    close: function() {
        const drawer = document.querySelector('.cart-drawer');
        if (drawer) {
            drawer.classList.remove('open');
            document.body.style.overflow = '';
        }
    },

    toggle: function() {
        const drawer = document.querySelector('.cart-drawer');
        if (drawer && drawer.classList.contains('open')) {
            this.close();
        } else {
            this.open();
        }
    }
};

/**
 * Checkout modal control
 */
const CheckoutModal = {
    open: function() {
        const items = Cart.get();
        if (items.length === 0) {
            showToast('Your cart is empty', 'error');
            return;
        }

        const modal = document.querySelector('.checkout-modal');
        if (modal) {
            modal.classList.add('open');
        }
    },

    close: function() {
        const modal = document.querySelector('.checkout-modal');
        if (modal) {
            modal.classList.remove('open');
        }
    }
};

/**
 * Add to cart handler
 */
function addToCart(productId, productName, unitPrice, quantity = 1) {
    if (typeof unitPrice === 'string') {
        unitPrice = parseFloat(unitPrice);
    }
    Cart.add(productId, productName, unitPrice, quantity);
}

/**
 * Remove from cart handler
 */
function removeFromCart(productId) {
    Cart.remove(productId);
}

/**
 * Initialize public page functionality
 */
document.addEventListener('DOMContentLoaded', function() {
    // Update cart UI
    Cart.updateUI();

    // Add event listeners for add-to-cart buttons
    document.querySelectorAll('.add-to-cart').forEach(button => {
        button.addEventListener('click', function() {
            const productId = parseInt(this.dataset.productId);
            const productName = this.dataset.productName || 'Product';
            const quantity = parseInt(this.dataset.quantity) || 1;
            
            // Get price from the card
            const card = this.closest('.product-card');
            const priceElement = card.querySelector('.price');
            let unitPrice = 1;
            
            if (priceElement) {
                const priceText = priceElement.textContent.replace(/[^0-9.]/g, '');
                unitPrice = parseFloat(priceText) || 1;
            }
            
            addToCart(productId, productName, unitPrice, quantity);
        });
    });

    // Cart drawer toggle buttons
    document.querySelectorAll('[data-toggle-cart]').forEach(button => {
        button.addEventListener('click', () => CartDrawer.toggle());
    });

    // Cart close button
    document.querySelectorAll('.cart-close').forEach(button => {
        button.addEventListener('click', () => CartDrawer.close());
    });

    // Checkout open button
    document.querySelectorAll('[data-open-checkout]').forEach(button => {
        button.addEventListener('click', () => {
            CartDrawer.close();
            setTimeout(() => CheckoutModal.open(), 200);
        });
    });

    // Checkout form submission
    const checkoutForm = document.querySelector('#checkout-form');
    if (checkoutForm) {
        checkoutForm.addEventListener('submit', async function(e) {
            e.preventDefault();

            const formData = new FormData();
            formData.append('customer_name', document.getElementById('customer_name').value);
            formData.append('phone', document.getElementById('phone').value);
            formData.append('pickup_time', document.getElementById('pickup_time').value);
            formData.append('notes', document.getElementById('notes').value || '');
            formData.append('csrf_token', getCsrfToken());

            // Get products from cart
            const items = Cart.get();
            const products = items.map(item => ({
                product_id: item.productId,
                quantity: item.quantity
            }));
            formData.append('products', JSON.stringify(products));

            // Show loading state
            const submitBtn = this.querySelector('button[type="submit"]');
            const originalText = submitBtn.textContent;
            submitBtn.disabled = true;
            submitBtn.textContent = 'Processing...';

            try {
                const response = await fetch('/checkout', {
                    method: 'POST',
                    body: formData
                });

                const result = await response.json();

                if (result.success) {
                    CheckoutModal.close();
                    Cart.clear();
                    window.location.href = `/order/${result.order_number}`;
                } else {
                    throw new Error(result.message || 'Failed to place order');
                }
            } catch (error) {
                showToast(error.message || 'Failed to place order', 'error');
                submitBtn.disabled = false;
                submitBtn.textContent = originalText;
            }
        });
    }

    // Close modals on outside click
    document.querySelectorAll('.checkout-modal, .modal').forEach(modal => {
        modal.addEventListener('click', function(e) {
            if (e.target === this) {
                this.classList.remove('open');
                document.body.style.overflow = '';
            }
        });
    });

    // Keyboard navigation
    document.addEventListener('keydown', function(e) {
        if (e.key === 'Escape') {
            CheckoutModal.close();
            CartDrawer.close();
        }
    });
});
