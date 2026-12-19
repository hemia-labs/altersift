ALTER TABLE public.invoices RENAME COLUMN customer_name TO display_name;
ALTER TABLE public.invoices ALTER COLUMN total_cents TYPE bigint;
