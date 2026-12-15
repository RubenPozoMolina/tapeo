-- Migration 002: Seed menu data
-- Inserts sample categories, products, and ingredient costs
-- Admin user is created/updated by the application with password from environment

-- ============================================================================
-- Categories
-- ============================================================================

INSERT INTO categories (name, description, display_order) VALUES
    ('Starters', 'Delicious appetizers to begin your meal', 1),
    ('Burgers', 'Gourmet burgers made with premium ingredients', 2),
    ('Pizza', 'Wood-fired pizzas with fresh toppings', 3),
    ('Bowls', 'Healthy and filling grain bowls', 4),
    ('Sides', 'Perfect accompaniments to your main', 5),
    ('Drinks', 'Refreshing beverages', 6),
    ('Desserts', 'Sweet treats to finish your meal', 7)
ON CONFLICT (name) DO NOTHING;

-- ============================================================================
-- Products
-- ============================================================================

-- Starters
INSERT INTO products (category_id, name, description, unit_cost, sale_price, available, display_order) VALUES
    ((SELECT id FROM categories WHERE name = 'Starters'),
     'Crispy Calamari',
     'Golden fried squid rings served with lemon aioli and marinara sauce',
     4.50, 12.00, true, 1),

    ((SELECT id FROM categories WHERE name = 'Starters'),
     'Garlic Bread',
     'Toasted baguette with garlic butter and fresh parsley',
     1.50, 5.00, true, 2),

    ((SELECT id FROM categories WHERE name = 'Starters'),
     'Bruschetta Trio',
     'Three varieties: classic tomato, mushroom, and olive tapenade',
     3.00, 9.50, true, 3),

    ((SELECT id FROM categories WHERE name = 'Starters'),
     'Soup of the Day',
     'Ask about our chef''s daily creation',
     2.00, 6.50, true, 4),

    -- Burgers
    ((SELECT id FROM categories WHERE name = 'Burgers'),
     'Classic Cheeseburger',
     'Beef patty with cheddar, lettuce, tomato, and house sauce',
     5.00, 14.00, true, 1),

    ((SELECT id FROM categories WHERE name = 'Burgers'),
     'BBQ Bacon Burger',
     'Beef patty with bacon, cheddar, BBQ sauce, and onion rings',
     7.50, 17.00, true, 2),

    ((SELECT id FROM categories WHERE name = 'Burgers'),
     'Mushroom Swiss',
     'Beef patty with sautéed mushrooms and melted Swiss cheese',
     6.00, 15.50, true, 3),

    ((SELECT id FROM categories WHERE name = 'Burgers'),
     'Veggie Delight',
     'Plant-based patty with avocado, sprouts, and herb mayo',
     5.50, 14.50, true, 4),

    ((SELECT id FROM categories WHERE name = 'Burgers'),
     'Spicy Jalapeño',
     'Beef patty with pepper jack, jalapeños, and chipotle mayo',
     6.00, 15.00, true, 5),

    -- Pizza
    ((SELECT id FROM categories WHERE name = 'Pizza'),
     'Margherita',
     'San Marzano tomato sauce, fresh mozzarella, and basil',
     4.00, 12.00, true, 1),

    ((SELECT id FROM categories WHERE name = 'Pizza'),
     'Pepperoni',
     'Classic pepperoni with mozzarella and tomato sauce',
     5.00, 14.00, true, 2),

    ((SELECT id FROM categories WHERE name = 'Pizza'),
     'Vegetariana',
     'Bell peppers, mushrooms, onions, olives, and tomatoes',
     4.50, 13.50, true, 3),

    ((SELECT id FROM categories WHERE name = 'Pizza'),
     'Quattro Formaggi',
     'Four cheese blend: mozzarella, gorgonzola, parmesan, and fontina',
     6.00, 16.00, true, 4),

    ((SELECT id FROM categories WHERE name = 'Pizza'),
     'Prosciutto e Funghi',
     'Ham, mushrooms, mozzarella, and tomato sauce',
     5.50, 15.00, true, 5),

    -- Bowls
    ((SELECT id FROM categories WHERE name = 'Bowls'),
     'Mediterranean Quinoa Bowl',
     'Quinoa, chickpeas, cucumber, tomato, feta, and lemon tahini',
     4.00, 13.00, true, 1),

    ((SELECT id FROM categories WHERE name = 'Bowls'),
     'Thai Peanut Bowl',
     'Rice noodles, edamame, carrots, cabbage, and peanut sauce',
     3.50, 12.50, true, 2),

    ((SELECT id FROM categories WHERE name = 'Bowls'),
     'Korean BBQ Bowl',
     'Bulgogi beef, rice, kimchi, pickled vegetables, and gochujang',
     6.00, 16.50, true, 3),

    ((SELECT id FROM categories WHERE name = 'Bowls'),
     'Buddha Bowl',
     'Roasted chickpeas, sweet potato, avocado, kale, and tahini dressing',
     4.50, 13.50, true, 4),

    -- Sides
    ((SELECT id FROM categories WHERE name = 'Sides'),
     'Truffle Fries',
     'Crispy fries with truffle oil and parmesan',
     1.50, 6.00, true, 1),

    ((SELECT id FROM categories WHERE name = 'Sides'),
     'Onion Rings',
     'Beer-battered thick-cut onion rings with ranch',
     1.50, 5.50, true, 2),

    ((SELECT id FROM categories WHERE name = 'Sides'),
     'Caesar Salad',
     'Romaine, parmesan, croutons, and house Caesar dressing',
     2.00, 7.00, true, 3),

    ((SELECT id FROM categories WHERE name = 'Sides'),
     'Coleslaw',
     'Creamy house-made coleslaw',
     0.75, 3.50, true, 4),

    -- Drinks
    ((SELECT id FROM categories WHERE name = 'Drinks'),
     'Craft Soda',
     'Selection of house-made artisan sodas',
     0.50, 3.50, true, 1),

    ((SELECT id FROM categories WHERE name = 'Drinks'),
     'Fresh Lemonade',
     'Freshly squeezed with mint',
     0.75, 4.00, true, 2),

    ((SELECT id FROM categories WHERE name = 'Drinks'),
     'Iced Tea',
     'House blend black or green tea',
     0.40, 3.00, true, 3),

    ((SELECT id FROM categories WHERE name = 'Drinks'),
     'Sparkling Water',
     'Premium sparkling mineral water',
     0.50, 3.50, true, 4),

    ((SELECT id FROM categories WHERE name = 'Drinks'),
     'Cold Brew Coffee',
     'Slow-steeped for 18 hours',
     1.00, 4.50, true, 5),

    -- Desserts
    ((SELECT id FROM categories WHERE name = 'Desserts'),
     'Chocolate Brownie',
     'Warm fudge brownie with vanilla ice cream',
     1.50, 7.00, true, 1),

    ((SELECT id FROM categories WHERE name = 'Desserts'),
     'Tiramisu',
     'Classic Italian coffee-flavoured dessert',
     2.50, 8.00, true, 2),

    ((SELECT id FROM categories WHERE name = 'Desserts'),
     'Gelato Trio',
     'Three scoops of artisan gelato - ask for flavours',
     1.50, 6.50, true, 3),

    ((SELECT id FROM categories WHERE name = 'Desserts'),
     'Apple Crumble',
     'Warm spiced apple crumble with custard',
     2.00, 7.50, true, 4),

    -- Temporarily unavailable item for testing
    ((SELECT id FROM categories WHERE name = 'Burgers'),
     'Royal Truffle Burger',
     'Wagyu beef with truffle aioli - currently unavailable',
     12.00, 24.00, false, 6);

-- ============================================================================
-- Product Ingredient Costs
-- ============================================================================

-- Burgers ingredients
INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Proteins'), 3.00 
FROM products WHERE name = 'Classic Cheeseburger';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Dairy'), 0.50 
FROM products WHERE name = 'Classic Cheeseburger';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Vegetables'), 0.30 
FROM products WHERE name = 'Classic Cheeseburger';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Grains'), 0.40 
FROM products WHERE name = 'Classic Cheeseburger';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Condiments'), 0.30 
FROM products WHERE name = 'Classic Cheeseburger';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Proteins'), 3.50 
FROM products WHERE name = 'BBQ Bacon Burger';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Dairy'), 0.50 
FROM products WHERE name = 'BBQ Bacon Burger';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Vegetables'), 0.20 
FROM products WHERE name = 'BBQ Bacon Burger';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Grains'), 0.50 
FROM products WHERE name = 'BBQ Bacon Burger';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Condiments'), 0.30 
FROM products WHERE name = 'BBQ Bacon Burger';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Packaging'), 0.50 
FROM products WHERE name = 'BBQ Bacon Burger';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Proteins'), 3.00 
FROM products WHERE name = 'Veggie Delight';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Vegetables'), 1.00 
FROM products WHERE name = 'Veggie Delight';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Grains'), 0.80 
FROM products WHERE name = 'Veggie Delight';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Condiments'), 0.40 
FROM products WHERE name = 'Veggie Delight';

-- Pizza ingredients
INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Dairy'), 2.00 
FROM products WHERE name = 'Margherita';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Vegetables'), 0.50 
FROM products WHERE name = 'Margherita';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Grains'), 1.00 
FROM products WHERE name = 'Margherita';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Proteins'), 2.50 
FROM products WHERE name = 'Pepperoni';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Dairy'), 2.00 
FROM products WHERE name = 'Pepperoni';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Vegetables'), 0.50 
FROM products WHERE name = 'Pepperoni';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Grains'), 1.00 
FROM products WHERE name = 'Pepperoni';

-- Bowls ingredients
INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Vegetables'), 2.00 
FROM products WHERE name = 'Mediterranean Quinoa Bowl';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Proteins'), 1.00 
FROM products WHERE name = 'Mediterranean Quinoa Bowl';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Dairy'), 0.50 
FROM products WHERE name = 'Mediterranean Quinoa Bowl';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Grains'), 0.50 
FROM products WHERE name = 'Mediterranean Quinoa Bowl';

-- Sides ingredients
INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Vegetables'), 0.50 
FROM products WHERE name = 'Truffle Fries';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Dairy'), 0.50 
FROM products WHERE name = 'Truffle Fries';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Condiments'), 0.30 
FROM products WHERE name = 'Truffle Fries';

-- Drinks ingredients
INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Condiments'), 0.20 
FROM products WHERE name = 'Craft Soda';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Packaging'), 0.30 
FROM products WHERE name = 'Craft Soda';

-- Desserts ingredients
INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Dairy'), 0.80 
FROM products WHERE name = 'Chocolate Brownie';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Grains'), 0.30 
FROM products WHERE name = 'Chocolate Brownie';

INSERT INTO product_ingredients (product_id, ingredient_category, cost) 
SELECT id, (SELECT id FROM ingredient_categories WHERE name = 'Condiments'), 0.20 
FROM products WHERE name = 'Chocolate Brownie';
