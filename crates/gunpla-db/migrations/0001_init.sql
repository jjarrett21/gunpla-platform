CREATE TABLE kits (
    id BIGINT PRIMARY KEY,
    name TEXT NOT NULL,
    name_en TEXT,
    product_code TEXT NOT NULL,
    brand TEXT NOT NULL,
    series TEXT NOT NULL,
    grade TEXT,
    is_gunpla BOOLEAN NOT NULL,
    release_date TEXT,
    image_url TEXT NOT NULL,
    pdf_url TEXT,
    page_count BIGINT,
    crawled_at TIMESTAMPTZ NOT NULL
);

CREATE INDEX kits_is_gunpla_release_date_idx ON kits (is_gunpla, release_date);

CREATE TABLE pages (
    kit_id BIGINT NOT NULL REFERENCES kits (id) ON DELETE CASCADE,
    page_no BIGINT NOT NULL,
    width_px BIGINT NOT NULL,
    height_px BIGINT NOT NULL,
    image_path TEXT NOT NULL,
    PRIMARY KEY (kit_id, page_no)
);

CREATE TABLE steps (
    kit_id BIGINT NOT NULL REFERENCES kits (id) ON DELETE CASCADE,
    page_no BIGINT NOT NULL,
    step_no BIGINT NOT NULL,
    x DOUBLE PRECISION NOT NULL,
    y DOUBLE PRECISION NOT NULL,
    w DOUBLE PRECISION NOT NULL,
    h DOUBLE PRECISION NOT NULL,
    confidence DOUBLE PRECISION NOT NULL,
    model TEXT NOT NULL,
    PRIMARY KEY (kit_id, page_no, step_no)
);