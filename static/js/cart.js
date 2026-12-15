// Tapeo - Cart Management
// Handles shopping cart functionality with localStorage persistence

(function() {
    'use strict';

    // Cart state
    let cart = [];
    
    // DOM elements
    let cartBtn = document.getElementById('header-cart-btn');
    let cartDrawer = document.getElementById('cart-drawer');
    let cartOverlay = document.getElementById('cart-overlay');
    let cartClose = document.getElementById('cart-close');
    let cartCount = document.getElementById('header-cart-count');
    let cartDrawerItems = document.getElementById('cart-drawer-items');
    let cartDrawerEmpty = document.getElementById('cart-drawer-empty');
    let cartSubtotal = document.getElementById('cart-subtotal');
    
    // =========================================
    // Cart Functions
    // =========================================
    
    function initCart() {
        // Load cart from localStorage
        loadCart();
        updateCartUI();
        setupEventListeners();
    }
    
    function loadCart() {
        try {
            const saved = localStorage.getItem('tapeo_cart');
            if (saved) {
                cart = JSON.parse(saved);
            }
        } catch (e) {
            console.error('Failed to load cart:', e);
            cart = [];
        }
    }
    
    function saveCart() {
        try {
            localStorage.setItem('tapeo_cart', JSON.stringify(cart));
        } catch (e) {
            console.error('Failed to save cart:', e);
        }
    }
    
    function addToCart(productId, productName, price) {
        const existingItem = cart.find(item => item.productId === productId);
        
        if (existingItem) {
            existingItem.quantity += 1;
        } else {
            cart.push({
                productId: productId,
                name: productName,
                price: parseFloat(price),
                quantity: 1
            });
        }
        
        saveCart();
        updateCartUI();
        showToast('Added to cart', 'success');
    }
    
    function removeFromCart(productId) {
        cart = cart.filter(item => item.productId !== productId);
        saveCart();
        updateCartUI();
    }
    
    function updateQuantity(productId, newQuantity) {
        if (newQuantity <= 0) {
            removeFromCart(productId);
            return;
        }
        
        const item = cart.find(item => item.productId === productId);
        if (item) {
            item.quantity = newQuantity;
            saveCart();
            updateCartUI();
        }
    }
    
    function clearCart() {
        cart = [];
        saveCart();
        updateCartUI();
    }
    
    function getTotalItems() {
        return cart.reduce((sum, item) => sum + item.quantity, 0);
    }
    
    function getTotalAmount() {
        return cart.reduce((sum, item) => sum + (item.price * item.quantity), 0);
    }
    
    // =========================================
    // UI Functions
    // =========================================
    
    function updateCartUI() {
        const totalItems = getTotalItems();
        const totalAmount = getTotalAmount();
        
        // Update cart badge
        if (cartCount) {
            cartCount.textContent = totalItems;
            cartCount.style.display = totalItems > 0 ? 'flex' : 'none';
        }
        
        // Update cart drawer
        if (cartDrawerItems && cartDrawerEmpty) {
            if (cart.length === 0) {
                cartDrawerItems.style.display = 'none';
                cartDrawerEmpty.classList.remove('hidden');
            } else {
                cartDrawerEmpty.classList.add('hidden');
                cartDrawerItems.style.display = 'block';
                renderCartItems();
            }
        }
        
        // Update subtotal
        if (cartSubtotal) {
            cartSubtotal.textContent = formatMoney(totalAmount);
        }
    }
    
    function renderCartItems() {
        if (!cartDrawerItems) return;
        
        let html = '<div class="cart-items">';
        
        cart.forEach(item => {
            html += `
                <div class="cart-item" data-product-id="${item.productId}">
                    <div class="cart-item-info">
                        <h4 class="cart-item-name">${escapeHtml(item.name)}</h4>
                        <span class="cart-item-price">${formatMoney(item.price)}</span>
                    </div>
                    <div class="cart-item-controls">
                        <button class="cart-quantity-btn minus" onclick="updateQuantity(${item.productId}, ${item.quantity - 1})">-</button>
                        <span class="cart-quantity">${item.quantity}</span>
                        <button class="cart-quantity-btn plus" onclick="updateQuantity(${item.productId}, ${item.quantity + 1})">+</button>
                    </div>
                    <button class="cart-remove-btn" onclick="removeFromCart(${item.productId})">
                        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                            <path d="M18 6L6 18M6 6l12 12"/>
                        </svg>
                    </button>
                </div>
            `;
        });
        
        html += '</div>';
        cartDrawerItems.innerHTML = html;
    }
    
    function openCart() {
        if (cartDrawer && cartOverlay) {
            cartDrawer.classList.add('open');
            cartOverlay.classList.add('open');
            document.body.style.overflow = 'hidden';
        }
    }
    
    function closeCart() {
        if (cartDrawer && cartOverlay) {
            cartDrawer.classList.remove('open');
            cartOverlay.classList.remove('open');
            document.body.style.overflow = '';
        }
    }
    
    function formatMoney(amount) {
        return '$' + amount.toFixed(2);
    }
    
    function escapeHtml(text) {
        const div = document.createElement('div');
        div.textContent = text;
        return div.innerHTML;
    }
    
    // =========================================
    // Toast Notifications
    // =========================================
    
    function showToast(message, type = 'success') {
        const toast = document.createElement('div');
        toast.className = `toast toast-${type}`;
        toast.textContent = message;
        toast.style.cssText = `
            position: fixed;
            bottom: 20px;
            left: 50%;
            transform: translateX(-50%);
            background: ${type === 'success' ? 'var(--color-success)' : 'var(--color-error)'};
            color: white;
            padding: 12px 24px;
            border-radius: 8px;
            font-weight: 500;
            z-index: 10000;
            animation: fadeInOut 2s ease forwards;
        `;
        
        document.body.appendChild(toast);
        
        setTimeout(() => {
            toast.remove();
        }, 2000);
    }
    
    // =========================================
    // Event Listeners
    // =========================================
    
    function setupEventListeners() {
        // Add to cart buttons
        document.querySelectorAll('.btn-add').forEach(btn => {
            btn.addEventListener('click', function() {
                const productId = this.getAttribute('data-product-id');
                const productName = this.getAttribute('data-product-name');
                const price = this.getAttribute('data-product-price');
                
                if (productId && productName && price) {
                    addToCart(parseInt(productId), productName, price);
                }
            });
        });
        
        // Cart drawer toggle
        if (cartBtn) {
            cartBtn.addEventListener('click', openCart);
        }
        
        if (cartClose) {
            cartClose.addEventListener('click', closeCart);
        }
        
        if (cartOverlay) {
            cartOverlay.addEventListener('click', closeCart);
        }
        
        // Escape key to close cart
        document.addEventListener('keydown', function(e) {
            if (e.key === 'Escape') {
                closeCart();
            }
        });
        
        // Initialize quantity controls in cart
        document.addEventListener('click', function(e) {
            if (e.target.classList.contains('cart-quantity-btn')) {
                const container = e.target.parentElement;
                const productId = container.parentElement.dataset.productId;
                const quantity = parseInt(container.querySelector('.cart-quantity').textContent);
                const isPlus = e.target.classList.contains('plus');
                
                updateQuantity(parseInt(productId), isPlus ? quantity + 1 : quantity - 1);
            }
            
            if (e.target.closest('.cart-remove-btn')) {
                const container = e.target.closest('.cart-item');
                const productId = container.dataset.productId;
                removeFromCart(parseInt(productId));
            }
        });
    }
    
    // =========================================
    // Product Filtering
    // =========================================
    
    function setupProductFilters() {
        const chips = document.querySelectorAll('.chip');
        
        chips.forEach(chip => {
            chip.addEventListener('click', function() {
                const category = this.getAttribute('data-category');
                
                // Update active chip
                chips.forEach(c => c.classList.remove('chip-active'));
                this.classList.add('chip-active');
                
                // Filter products
                filterProducts(category);
            });
        });
    }
    
    function filterProducts(category) {
        const products = document.querySelectorAll('.product-card');
        
        products.forEach(product => {
            if (category === 'all') {
                product.style.display = '';
            } else {
                const productCategory = product.getAttribute('data-category');
                if (productCategory === category) {
                    product.style.display = '';
                } else {
                    product.style.display = 'none';
                }
            }
        });
    }
    
    // =========================================
    // Search
    // =========================================
    
    function setupSearch() {
        const searchInput = document.getElementById('menu-search');
        
        if (searchInput) {
            let searchTimeout;
            searchInput.addEventListener('input', function() {
                clearTimeout(searchTimeout);
                searchTimeout = setTimeout(() => {
                    filterBySearch(this.value);
                }, 300);
            });
        }
    }
    
    function filterBySearch(query) {
        const products = document.querySelectorAll('.product-card');
        const lowerQuery = query.toLowerCase();
        
        products.forEach(product => {
            const name = product.querySelector('.product-name');
            const description = product.querySelector('.product-description');
            
            if (name && description) {
                const nameText = name.textContent.toLowerCase();
                const descText = description.textContent.toLowerCase();
                
                if (nameText.includes(lowerQuery) || descText.includes(lowerQuery)) {
                    product.style.display = '';
                } else {
                    product.style.display = 'none';
                }
            }
        });
        
        // Show/hide empty state
        const emptyState = document.getElementById('empty-state');
        if (emptyState) {
            const visibleProducts = [...products].filter(p => p.style.display !== 'none');
            emptyState.classList.toggle('hidden', visibleProducts.length > 0);
        }
    }
    
    // =========================================
    // Mobile Navigation
    // =========================================
    
    function setupMobileNav() {
        const navToggle = document.getElementById('nav-toggle');
        const navMenu = document.getElementById('nav-menu');
        
        if (navToggle && navMenu) {
            navToggle.addEventListener('click', function() {
                navMenu.classList.toggle('open');
            });
        }
    }
    
    // =========================================
    // Expose to global scope
    // =========================================
    
    window.Cart = {
        addToCart: addToCart,
        removeFromCart: removeFromCart,
        clearCart: clearCart,
        openCart: openCart,
        closeCart: closeCart,
        getTotalItems: getTotalItems,
        getTotalAmount: getTotalAmount
    };
    
    // Initialize
    document.addEventListener('DOMContentLoaded', function() {
        initCart();
        setupProductFilters();
        setupSearch();
        setupMobileNav();
    });
    
})();
