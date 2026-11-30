-- portal-migration: e7f8a9b0c1d2 -> f8a9b0c1d2e3
BEGIN;

-- Whether download pages suggest FioTransfer to the people they're sent to (#114). On unless
-- Settings → FioTransfer turns it off.
ALTER TABLE app_settings ADD COLUMN fiotransfer_suggest boolean DEFAULT true NOT NULL;

UPDATE alembic_version SET version_num='f8a9b0c1d2e3' WHERE alembic_version.version_num = 'e7f8a9b0c1d2';

COMMIT;
