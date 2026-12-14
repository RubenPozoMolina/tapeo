-- Seed menu categories
INSERT INTO categories (id, name, sort_order) VALUES
  (1, 'Burgers', 1),
  (2, 'Pizzas', 2),
  (3, 'Salads', 3),
  (4, 'Asian', 4),
  (5, 'Desserts', 5),
  (6, 'Beverages', 6)
ON CONFLICT (id) DO NOTHING;

-- Seed products
INSERT INTO products (id, category_id, name, description, price, cost, available, sort_order) VALUES
  (1, 1, 'Classic Burger', 'Juicy beef patty with lettuce and tomato', 8.99, 3.50, true, 1),
  (2, 1, 'Cheese Burger', 'Classic burger with extra cheese', 9.99, 3.80, true, 2),
  (3, 1, 'Chicken Burger', 'Grilled chicken with mayo', 9.49, 3.60, true, 3),
  (4, 2, 'Cheese Pizza', 'Mozzarella and tomato sauce', 12.99, 4.50, true, 1),
  (5, 2, 'Pepperoni Pizza', 'Pepperoni and mozzarella', 14.99, 5.00, true, 2),
  (6, 2, 'Veggie Pizza', 'Mixed vegetables and cheese', 13.99, 4.80, true, 3),
  (7, 3, 'Caesar Salad', 'Romaine, parmesan, caesar dressing', 9.99, 3.50, true, 1),
  (8, 3, 'Greek Salad', 'Olives, feta, cucumber, tomato', 10.99, 3.80, true, 2),
  (9, 3, 'Caesar Chicken Salad', 'Caesar salad with grilled chicken', 12.99, 4.20, true, 3),
  (10, 4, 'Pad Thai', 'Rice noodles with shrimp and peanuts', 11.99, 4.00, true, 1),
  (11, 4, 'Thai Green Curry', 'Coconut curry with vegetables', 12.99, 4.50, true, 2),
  (12, 5, 'Chocolate Cake', 'Rich chocolate cake', 6.99, 2.50, true, 1),
  (13, 5, 'Tiramisu', 'Coffee-flavored Italian dessert', 7.99, 2.80, true, 2),
  (14, 6, 'Cola', 'Classic soft drink', 2.99, 1.00, true, 1),
  (15, 6, 'Orange Juice', 'Fresh squeezed orange juice', 3.99, 1.50, true, 2)
ON CONFLICT (id) DO NOTHING;
