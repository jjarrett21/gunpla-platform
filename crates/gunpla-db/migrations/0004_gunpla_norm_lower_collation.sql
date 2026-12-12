-- Apply explicit Unicode collation to lower() and map Greek nu to ASCII before search indexing.
CREATE OR REPLACE FUNCTION public.gunpla_norm(s text)
RETURNS text
LANGUAGE sql
IMMUTABLE PARALLEL SAFE STRICT
AS $$
SELECT btrim(regexp_replace(
  replace(
    replace(public.gunpla_unaccent(lower(normalize(s, NFKC)) COLLATE pg_catalog."pg_c_utf8"), 'ν', 'nu'),
    'Ν', 'nu'
  ) COLLATE pg_catalog."pg_c_utf8",
  '[^[:alnum:]]+', ' ', 'g'
))
$$;

UPDATE kits SET name = name;
