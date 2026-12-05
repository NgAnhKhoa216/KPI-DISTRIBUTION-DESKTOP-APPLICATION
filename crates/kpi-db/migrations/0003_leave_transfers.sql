-- Nhân viên nghỉ: from start_date to end_date the KPI of from_employee goes to to_employee.
-- Changes are allowed only up to day 15 of the month (checked by the app).
create table leave_transfers (
    id               bigint generated always as identity primary key,
    period_id        bigint not null references monthly_kpi_periods (id) on delete cascade,
    from_employee_id bigint not null references employees (id),
    to_employee_id   bigint not null references employees (id),
    start_date       date not null,
    end_date         date not null,
    created_at       timestamptz not null default now(),
    check (from_employee_id <> to_employee_id),
    check (start_date <= end_date)
);
create index leave_transfers_period_idx on leave_transfers (period_id);
