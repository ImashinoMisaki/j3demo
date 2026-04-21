ALTER TABLE runtime_report_snapshots
ADD COLUMN report_r2_key TEXT;

CREATE UNIQUE INDEX IF NOT EXISTS idx_runtime_report_snapshots_report_r2_key
ON runtime_report_snapshots (report_r2_key)
WHERE report_r2_key IS NOT NULL;
