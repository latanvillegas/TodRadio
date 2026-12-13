-- Native installation: create an application account separately with a unique
-- secret and grant only the required permissions on this database. Never use root
-- in DATABASE_URL. Compose provisions the account via MYSQL_* variables instead.
CREATE DATABASE IF NOT EXISTS radio CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;
