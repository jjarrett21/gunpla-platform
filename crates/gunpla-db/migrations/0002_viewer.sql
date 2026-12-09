DELETE FROM steps;

ALTER TABLE steps DROP CONSTRAINT steps_pkey;

ALTER TABLE steps ADD COLUMN seq INT NOT NULL;
ALTER TABLE steps ADD COLUMN part SMALLINT NOT NULL DEFAULT 0;

ALTER TABLE steps ADD PRIMARY KEY (kit_id, page_no, step_no, part);

CREATE TABLE step_images (
    kit_id BIGINT NOT NULL REFERENCES kits (id) ON DELETE CASCADE,
    seq INT NOT NULL,
    width_px INT NOT NULL,
    height_px INT NOT NULL,
    object_key TEXT NOT NULL,
    PRIMARY KEY (kit_id, seq)
);

CREATE TABLE page_images (
    kit_id BIGINT NOT NULL REFERENCES kits (id) ON DELETE CASCADE,
    page_no BIGINT NOT NULL,
    width_px INT NOT NULL,
    height_px INT NOT NULL,
    object_key TEXT NOT NULL,
    PRIMARY KEY (kit_id, page_no)
);

ALTER TABLE kits ADD COLUMN manual_ready_at TIMESTAMPTZ NULL;