-- LOCAL ONLY: idempotent published build for E2E journeys 1 and 5 (kit 642).
-- Run with ON_ERROR_STOP (npm run e2e:seed-local does): one transaction, all or nothing.
BEGIN;

DO $$
BEGIN
  IF current_database() <> 'gunpla_catalog' THEN
    RAISE EXCEPTION 'refusing to seed: expected database gunpla_catalog, got %', current_database();
  END IF;
  -- inet_server_addr() is NULL only over a Unix socket, i.e. a server on this machine.
  IF inet_server_addr() IS NOT NULL THEN
    RAISE EXCEPTION 'refusing to seed: connected over TCP (%), local Unix socket required', inet_server_addr();
  END IF;
END $$;

DELETE FROM step_images WHERE kit_id = 642;
DELETE FROM steps WHERE kit_id = 642;

INSERT INTO steps (kit_id, seq, part, step_no, page_no, x, y, w, h, confidence, model)
SELECT 642, gs, 0, gs + 1, 1, 0.1, 0.1, 0.2, 0.2, 1.0, 'e2e'
FROM generate_series(0, 4) AS gs;

INSERT INTO step_images (kit_id, seq, width_px, height_px, object_key)
VALUES
  (642, 0, 800, 600, 'kits/642/steps/0-e2e00000.webp'),
  (642, 1, 800, 600, 'kits/642/steps/1-e2e00001.webp'),
  (642, 2, 800, 600, 'kits/642/steps/2-e2e00002.webp'),
  (642, 3, 800, 600, 'kits/642/steps/3-e2e00003.webp'),
  (642, 4, 800, 600, 'kits/642/steps/4-e2e00004.webp');

-- Keep the first publication time on re-runs.
UPDATE kits SET manual_ready_at = now() WHERE id = 642 AND manual_ready_at IS NULL;

COMMIT;
