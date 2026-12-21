-- Default privileges apply separately in each database.
REVOKE ALL ON SCHEMA public FROM PUBLIC;
GRANT USAGE, CREATE ON SCHEMA public TO altersift_migrator;
GRANT USAGE ON SCHEMA public TO altersift_reader;
ALTER DEFAULT PRIVILEGES FOR ROLE altersift_migrator
    GRANT USAGE ON SCHEMAS TO altersift_reader;
ALTER DEFAULT PRIVILEGES FOR ROLE altersift_migrator
    GRANT SELECT ON TABLES TO altersift_reader;
ALTER DEFAULT PRIVILEGES FOR ROLE altersift_migrator
    REVOKE EXECUTE ON ROUTINES FROM PUBLIC;
