CREATE TABLE public.invoices (
    id bigint PRIMARY KEY,
    customer_name text NOT NULL,
    total_cents integer NOT NULL
);
