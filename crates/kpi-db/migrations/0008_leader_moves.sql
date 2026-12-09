-- Trưởng ca luân chuyển chi nhánh khác: from start_date the leader has no KPI in this store and
-- each of their members joins the team of to_leader.
create table leader_moves (
    id                 bigint generated always as identity primary key,
    period_id          bigint not null references monthly_kpi_periods (id) on delete cascade,
    leader_employee_id bigint not null references employees (id),
    start_date         date not null,
    created_at         timestamptz not null default now(),
    unique (period_id, leader_employee_id)
);
create table leader_move_members (
    move_id            bigint not null references leader_moves (id) on delete cascade,
    member_employee_id bigint not null references employees (id),
    to_leader_employee_id bigint not null references employees (id),
    primary key (move_id, member_employee_id)
);
