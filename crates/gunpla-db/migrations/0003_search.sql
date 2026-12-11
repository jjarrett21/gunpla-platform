CREATE EXTENSION IF NOT EXISTS pg_trgm;
CREATE EXTENSION IF NOT EXISTS unaccent;

CREATE OR REPLACE FUNCTION gunpla_unaccent(text)
RETURNS text
LANGUAGE sql
IMMUTABLE PARALLEL SAFE STRICT
AS $$
SELECT public.unaccent('unaccent', $1)
$$;

-- Like regexp_replace(s, '[^[:alnum:]]+', ' ', 'g') on a UTF-8 locale database (keeps kana/kanji).
CREATE OR REPLACE FUNCTION gunpla_norm_alnum_spaced(s text)
RETURNS text
LANGUAGE plpgsql
IMMUTABLE PARALLEL SAFE STRICT
AS $$
DECLARE
  result text := '';
  i int := 1;
  c text;
  sep_run boolean := false;
BEGIN
  WHILE i <= length(s) LOOP
    c := substr(s, i, 1);
    IF (
      (length(convert_to(c, 'UTF8')) > 1 AND c <> U&'\30FB')
      OR c ~ '[[:alnum:]]'
    ) THEN
      IF sep_run AND result <> '' AND right(result, 1) <> ' ' THEN
        result := result || ' ';
      END IF;
      sep_run := false;
      result := result || c;
    ELSE
      sep_run := true;
    END IF;
    i := i + 1;
  END LOOP;
  RETURN btrim(result);
END;
$$;

CREATE OR REPLACE FUNCTION gunpla_norm(s text)
RETURNS text
LANGUAGE sql
IMMUTABLE PARALLEL SAFE STRICT
AS $$
SELECT gunpla_norm_alnum_spaced(
  replace(
    gunpla_unaccent(lower(normalize(s, NFKC))),
    E'ν',
    'nu'
  )
)
$$;

ALTER TABLE kits
  ADD COLUMN search_words TEXT NOT NULL DEFAULT '',
  ADD COLUMN search_compact TEXT NOT NULL DEFAULT '';

CREATE OR REPLACE FUNCTION kits_search_tg_fn()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
  NEW.search_words := gunpla_norm(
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