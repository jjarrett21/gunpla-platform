-- Block catalog writes until commit so no row is indexed with the old function mid-migration.
LOCK TABLE kits IN SHARE ROW EXCLUSIVE MODE;

-- lower() must use Unicode case rules whatever the database locale: under libc "C",
-- lower('Ν') stays 'Ν', so collate lower's argument (not its result) to pg_c_utf8.
CREATE OR REPLACE FUNCTION public.gunpla_norm(s text)
RETURNS text
LANGUAGE sql
IMMUTABLE PARALLEL SAFE STRICT
AS $$
SELECT btrim(regexp_replace(
  replace(public.gunpla_unaccent(lower(normalize(s, NFKC) COLLATE pg_catalog."pg_c_utf8")), 'ν', 'nu')
    COLLATE pg_catalog."pg_c_utf8",
  '[^[:alnum:]]+', ' ', 'g'
))
$$;

-- Re-run the search trigger so existing rows pick up the new normalization.
UPDATE kits SET name = name;
