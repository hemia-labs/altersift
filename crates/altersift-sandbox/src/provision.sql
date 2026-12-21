-- This script is bundled with the binary. Only the bootstrap login runs it.
CREATE ROLE altersift_migrator LOGIN NOINHERIT;
-- Keep statements and user-defined messages out of Docker's server logs.
ALTER ROLE altersift_migrator SET log_min_messages = 'panic';
ALTER ROLE altersift_migrator SET log_min_error_statement = 'panic';
CREATE ROLE altersift_reader LOGIN NOINHERIT;
ALTER ROLE altersift_reader SET default_transaction_read_only = on;

-- Bind the whole identifier list as data, including commas and embedded quotes.
\getenv schemas ALTERSIFT_SEARCH_PATH
BEGIN;
SELECT pg_catalog.set_config('search_path', :'schemas', true) AS configured_path \gset
ALTER ROLE altersift_migrator SET search_path FROM CURRENT;
ALTER ROLE altersift_reader SET search_path FROM CURRENT;
ALTER ROLE altersift_migrator SET statement_timeout FROM CURRENT;
ALTER ROLE altersift_reader SET statement_timeout FROM CURRENT;
ALTER ROLE altersift_migrator SET lock_timeout FROM CURRENT;
ALTER ROLE altersift_reader SET lock_timeout FROM CURRENT;
COMMIT;

REVOKE ALL ON DATABASE postgres, template1, template0 FROM PUBLIC;
CREATE DATABASE baseline;
CREATE DATABASE candidate;
REVOKE ALL ON DATABASE baseline, candidate FROM PUBLIC;
GRANT CONNECT, CREATE, TEMPORARY ON DATABASE baseline, candidate TO altersift_migrator;
GRANT CONNECT ON DATABASE baseline, candidate TO altersift_reader;

\connect baseline postgres
\ir privileges.sql
\connect candidate postgres
\ir privileges.sql
