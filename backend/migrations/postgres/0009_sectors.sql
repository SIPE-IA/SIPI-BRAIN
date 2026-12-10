-- Spec 011: business sector of each company record.
CREATE TABLE sectors (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 3 AND 40),
    description TEXT NOT NULL DEFAULT '',
    created_by_system BOOLEAN NOT NULL DEFAULT false,
    created_at TEXT NOT NULL,
    merged_into TEXT REFERENCES sectors(id)
);

CREATE UNIQUE INDEX sectors_name ON sectors (lower(name));

INSERT INTO sectors (id, name, description, created_at) VALUES
    ('salud', 'Salud', 'Hospitales, clínicas, equipos e insumos médicos, pacientes', '2026-12-10T00:00:00Z'),
    ('banca', 'Banca y finanzas', 'Cuentas, pagos, créditos, seguros, conciliación', '2026-12-10T00:00:00Z'),
    ('comercio', 'Comercio', 'Venta minorista y mayorista, catálogos, pedidos, inventario', '2026-12-10T00:00:00Z'),
    ('manufactura', 'Manufactura', 'Producción en planta, órdenes de fabricación, calidad', '2026-12-10T00:00:00Z'),
    ('sector-publico', 'Sector público', 'Trámites y servicios de entidades del Estado', '2026-12-10T00:00:00Z');

-- Append-only: the newest row of a record is its current sector; NULL means unclassified.
CREATE TABLE record_sector_assignments (
    id BIGSERIAL PRIMARY KEY,
    record_id TEXT NOT NULL REFERENCES records(id),
    revision_id TEXT NOT NULL REFERENCES revisions(id),
    sector_id TEXT REFERENCES sectors(id),
    source TEXT NOT NULL CHECK (source IN ('auto', 'manual')),
    assigned_by TEXT NOT NULL,
    assigned_at TEXT NOT NULL
);

CREATE INDEX record_sector_assignments_record ON record_sector_assignments (record_id, id DESC);
