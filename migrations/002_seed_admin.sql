-- Seed admin user
-- Password will be replaced with actual hash
INSERT INTO users (username, password_hash) 
VALUES ('{{admin_username}}', '{{admin_password_hash}}')
ON CONFLICT (username) DO NOTHING;
