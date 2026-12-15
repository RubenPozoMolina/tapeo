-- Seed initial menu data

-- Insert categories
INSERT INTO categories (id, name, description, sort_order) VALUES
    (1, 'Starters', 'Delicious appetizers to begin your meal', 1),
    (2, 'Main Courses', 'Hearty main dishes', 2),
    (3, 'Pizza', 'Freshly baked artisan pizzas', 3),
    (4, 'Sides', 'Perfect accompaniments', 4),
    (5, 'Beverages', 'Refreshing drinks', 5),
    (6, 'Desserts', 'Sweet treats to end your meal', 6)
ON CONFLICT (id) DO NOTHING;

-- Ensure sequences are set correctly
SELECT setval('categories_id_seq', 6, true);

-- Insert products - Starters
INSERT INTO products (id, category_id, name, description, price, unit_cost, available, sort_order) VALUES
    (1, 1, 'Garlic Bread', 'Freshly baked bread with garlic butter and herbs', 4.50, 1.20, true, 1),
    (2, 1, 'Mozzarella Sticks', 'Crispy golden sticks with marinara sauce', 6.95, 2.00, true, 2),
    (3, 1, 'Chicken Wings', 'Spicy buffalo wings with blue cheese dip', 8.95, 2.80, true, 3),
    (4, 1, 'Bruschetta', 'Toasted bread with tomatoes, basil and olive oil', 5.50, 1.50, true, 4),
    (5, 1, 'Calamari', 'Crispy fried squid rings with lemon aioli', 9.50, 3.00, true, 5),
    (6, 1, 'Soup of the Day', 'Ask your server for today''s selection', 4.95, 1.30, false, 6)
ON CONFLICT (id) DO NOTHING;

-- Insert products - Main Courses
INSERT INTO products (id, category_id, name, description, price, unit_cost, available, sort_order) VALUES
    (7, 2, 'Grilled Chicken Salad', 'Mixed greens, grilled chicken, cherry tomatoes, balsamic dressing', 11.95, 3.50, true, 1),
    (8, 2, 'Caesar Salad', 'Crisp romaine, parmesan, croutons, house Caesar dressing', 9.95, 2.80, true, 2),
    (9, 2, 'Fish & Chips', 'Beer-battered cod with thick-cut chips and tartar sauce', 14.95, 5.00, true, 3),
    (10, 2, 'Beef Burger', 'Angus beef patty with cheese, lettuce, tomato, special sauce', 13.95, 4.50, true, 4),
    (11, 2, 'Vegetable Wrap', 'Grilled vegetables, hummus, mixed greens in a tortilla', 10.50, 3.20, true, 5),
    (12, 2, 'Pasta Primavera', 'Fettuccine with seasonal vegetables in garlic butter sauce', 12.50, 3.80, true, 6)
ON CONFLICT (id) DO NOTHING;

-- Insert products - Pizza
INSERT INTO products (id, category_id, name, description, price, unit_cost, available, sort_order) VALUES
    (13, 3, 'Margherita', 'Classic tomato sauce, fresh mozzarella, basil', 10.95, 3.20, true, 1),
    (14, 3, 'Pepperoni', 'Tomato sauce, mozzarella, pepperoni slices', 12.95, 3.80, true, 2),
    (15, 3, 'Vegetarian', 'Tomato sauce, mozzarella, mushrooms, peppers, onions, olives', 11.95, 3.50, true, 3),
    (16, 3, 'BBQ Chicken', 'BBQ sauce, mozzarella, chicken, red onions, cilantro', 13.95, 4.20, true, 4),
    (17, 3, 'Hawaiian', 'Tomato sauce, mozzarella, ham, pineapple', 12.50, 3.60, true, 5),
    (18, 3, 'Meat Lovers', 'Tomato sauce, mozzarella, pepperoni, sausage, bacon, ham', 14.95, 5.00, true, 6)
ON CONFLICT (id) DO NOTHING;

-- Insert products - Sides
INSERT INTO products (id, category_id, name, description, price, unit_cost, available, sort_order) VALUES
    (19, 4, 'French Fries', 'Crispy golden thick-cut fries', 3.95, 0.80, true, 1),
    (20, 4, 'Onion Rings', 'Beer-battered onion rings with ranch dip', 4.95, 1.20, true, 2),
    (21, 4, 'Coleslaw', 'Creamy cabbage slaw', 2.95, 0.60, true, 3),
    (22, 4, 'Mashed Potatoes', 'Creamy mashed potatoes with gravy', 3.50, 0.90, true, 4),
    (23, 4, 'Green Beans', 'Steamed green beans with almond slivers', 3.95, 1.00, true, 5)
ON CONFLICT (id) DO NOTHING;

-- Insert products - Beverages
INSERT INTO products (id, category_id, name, description, price, unit_cost, available, sort_order) VALUES
    (24, 5, 'Soft Drink', 'Coke, Diet Coke, Sprite, Fanta (can)', 2.50, 0.50, true, 1),
    (25, 5, 'Fresh Water', 'Bottled water 500ml', 1.95, 0.30, true, 2),
    (26, 5, 'Iced Tea', 'Freshly brewed sweet or unsweetened iced tea', 3.50, 0.70, true, 3),
    (27, 5, 'Milkshake', 'Vanilla, chocolate or strawberry', 4.95, 1.50, true, 4),
    (28, 5, 'Coffee', 'Freshly brewed coffee', 2.95, 0.40, true, 5),
    (29, 5, 'Orange Juice', 'Freshly squeezed orange juice', 3.95, 0.90, true, 6)
ON CONFLICT (id) DO UPDATED;

-- Insert products - Desserts
INSERT INTO products (id, category_id, name, description, price, unit_cost, available, sort_order) VALUES
    (30, 6, 'Chocolate Lava Cake', 'Warm chocolate cake with molten center, ice cream', 7.95, 2.00, true, 1),
    (31, 6, 'Tiramisu', 'Classic Italian coffee-flavored dessert', 6.95, 1.80, true, 2),
    (32, 6, 'Cheesecake', 'New York style cheesecake with berry compote', 6.50, 1.60, true, 3),
    (33, 6, 'Ice Cream Sundae', 'Three scoops with chocolate sauce and whipped cream', 5.95, 1.80, true, 4),
    (34, 6, 'Gelato', 'Artisan Italian ice cream - ask for flavors', 4.95, 1.20, true, 5)
ON CONFLICT (id) DO NOTHING;

-- Reset products sequence
SELECT setval('products_id_seq', 34, true);
