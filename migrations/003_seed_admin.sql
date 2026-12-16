-- Initial administrator. The {{ADMIN_USERNAME}} and {{ADMIN_PASSWORD_HASH}}
-- placeholders are replaced at startup by the migration runner: the password
-- hash is computed with Argon2id from the ADMIN_PASSWORD environment
-- variable. No secret is ever stored in the repository. Idempotent.

INSERT INTO staff_users (username, password_hash)
SELECT '{{ADMIN_USERNAME}}', '{{ADMIN_PASSWORD_HASH}}'
WHERE NOT EXISTS (SELECT 1 FROM staff_users WHERE LOWER(username) = LOWER('{{ADMIN_USERNAME}}'));