CREATE EXTENSION IF NOT EXISTS pg_trgm;
CREATE EXTENSION IF NOT EXISTS unaccent;

CREATE OR REPLACE FUNCTION public.gunpla_unaccent(text)
RETURNS text
LANGUAGE sql
IMMUTABLE PARALLEL SAFE STRICT
AS $$
SELECT public.unaccent('public.unaccent'::regdictionary, $1)
$$;

-- pg_c_utf8 makes [:alnum:] Unicode-aware (keeps kana/kanji) whatever the database locale is.
CREATE OR REPLACE FUNCTION public.gunpla_norm(s text)
RETURNS text
LANGUAGE sql
IMMUTABLE PARALLEL SAFE STRICT
AS $$
SELECT btrim(regexp_replace(
  replace(public.gunpla_unaccent(lower(normalize(s, NFKC))), 'ν', 'nu')
    COLLATE pg_catalog."pg_c_utf8",
  '[^[:alnum:]]+', ' ', 'g'
))
$$;

ALTER TABLE kits
  ADD COLUMN search_words TEXT NOT NULL DEFAULT '',
  ADD COLUMN search_compact TEXT NOT NULL DEFAULT '';

CREATE OR REPLACE FUNCTION kits_search_tg_fn()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
  NEW.search_words := public.gunpla_norm(
    concat_ws(' ', NEW.name_en, NEW.name, NEW.product_code, NEW.grade, NEW.series)
  );
  NEW.search_compact := replace(NEW.search_words, ' ', '');
  RETURN NEW;
END;
$$;

CREATE TRIGGER kits_search_tg
  BEFORE INSERT OR UPDATE ON kits
  FOR EACH ROW
  EXECUTE FUNCTION kits_search_tg_fn();

UPDATE kits SET name = name;

CREATE INDEX kits_search_words_trgm ON kits USING gin (search_words gin_trgm_ops);
CREATE INDEX kits_search_compact_trgm ON kits USING gin (search_compact gin_trgm_ops);