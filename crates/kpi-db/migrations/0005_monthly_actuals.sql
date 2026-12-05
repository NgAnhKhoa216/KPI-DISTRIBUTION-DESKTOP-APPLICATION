-- Thực đạt cuối tháng, typed in by the user, per employee and KPI field (KpiValues field name).
create table monthly_actuals (
    period_id   bigint not null references monthly_kpi_periods (id) on delete cascade,
    employee_id bigint not null references employees (id) on delete cascade,
    metric      text not null check (metric in ('bill_count', 'points_drink', 'points_combo', 'points_gift', 'points_food',
                                                'qty_drink', 'qty_combo', 'qty_gift', 'qty_food')),
    value       double precision not null check (value >= 0),
    primary key (period_id, employee_id, metric)
);
create index monthly_actuals_employee_idx on monthly_actuals (employee_id);
