-- Số phòng (the literal 24 in So do!B1/C2) and free-form shift teams.
-- Columns are nullable so backups made before this migration restore unchanged; null = 24 rooms,
-- or the default team name.
alter table stores add column rooms double precision check (rooms > 0);
alter table monthly_store_targets add column rooms double precision check (rooms > 0);
alter table employee_shift_assignments add column team_name text;
