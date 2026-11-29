-- portal-migration: d6e7f8a9b0c1 -> e7f8a9b0c1d2
BEGIN;

-- The FioTransfer machines that report in with `POST /api/live-work/heartbeat`: one row per
-- machine (its own `client_id`), overwritten by each heartbeat. `lanes` is the folders it last
-- said it keeps in step, as it sent them.
CREATE TABLE fiotransfer_clients (
    id uuid NOT NULL,
    name character varying(255) NOT NULL,
    app_version character varying(64) NOT NULL,
    platform character varying(64) NOT NULL,
    lanes jsonb DEFAULT '[]'::jsonb NOT NULL,
    first_seen_at timestamp with time zone DEFAULT now() NOT NULL,
    last_seen_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT fiotransfer_clients_pkey PRIMARY KEY (id)
);

UPDATE alembic_version SET version_num='e7f8a9b0c1d2' WHERE alembic_version.version_num = 'd6e7f8a9b0c1';

COMMIT;
