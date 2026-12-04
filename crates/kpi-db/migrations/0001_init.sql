-- KPI distribution schema (Phase 2). Numbers are double precision so stored values equal the
-- engine's f64 results (and Excel) bit for bit.

create table users (
    id            bigint generated always as identity primary key,
    username      text not null unique,
    display_name  text not null,
    password_hash text,
    active        boolean not null default true,
    created_at    timestamptz not null default now()
);

create table stores (
    id         bigint generated always as identity primary key,
    code       text not null unique,          -- output column store_code, e.g. '7' (D8)
    name       text not null,
    active     boolean not null default true,
    created_at timestamptz not null default now()
);

-- QUẢN LÝ is recognised by name (Rule B); more roles can be added freely.
create table employee_roles (
    id   bigint generated always as identity primary key,
    name text not null unique
);
insert into employee_roles (name) values ('QUẢN LÝ'), ('GIÁM SÁT'), ('PHỤC VỤ');

create table employees (
    id         bigint generated always as identity primary key,
    store_id   bigint not null references stores (id),
    code       text not null,                 -- employee_code (Mã order)
    name       text not null,
    sale_code  text not null default '',      -- text: keeps leading zeros ('0150')
    role_id    bigint not null references employee_roles (id),
    active     boolean not null default true,
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now()
);
-- VLOOKUP is case-insensitive (D5), so codes are unique ignoring case.
create unique index employees_store_code_uq on employees (store_id, lower(code));
create index employees_role_idx on employees (role_id);

create table shifts (
    id         bigint generated always as identity primary key,
    code       text not null unique,          -- '9-19', '18-4', ...
    label      text not null,                 -- 'Ca 9h - 19h'
    sort_order int not null default 0
);
insert into shifts (code, label, sort_order) values
    ('9-19', 'Ca 9h - 19h', 1), ('12-22', 'Ca 12h - 22h', 2), ('14-24', 'Ca 14h - 24h', 3),
    ('18-4', 'Ca 18h - 4h', 4), ('21-7', 'Ca 21h - 7h', 5);

create table monthly_kpi_periods (
    id         bigint generated always as identity primary key,
    store_id   bigint not null references stores (id),
    month      date not null check (extract(day from month) = 1),
    created_at timestamptz not null default now(),
    unique (store_id, month)
);

-- So do!B2:B4 (inputs) and B1/C2 (computed by the engine, stored for display).
create table monthly_store_targets (
    period_id      bigint primary key references monthly_kpi_periods (id) on delete cascade,
    vong_tua       double precision not null check (vong_tua >= 0),
    tbb            double precision not null check (tbb >= 0),
    qua            double precision not null check (qua >= 0),
    revenue_target double precision not null,
    monthly_bills  double precision not null,
    updated_at     timestamptz not null default now()
);

-- So do!A7:G11 for one period. tbb null = derived like G10/G11.
create table period_shift_configs (
    period_id bigint not null references monthly_kpi_periods (id) on delete cascade,
    shift_id  bigint not null references shifts (id),
    headcount double precision not null check (headcount >= 0),
    pct       double precision not null check (pct >= 0),
    tbb       double precision check (tbb > 0),
    primary key (period_id, shift_id)
);
create index period_shift_configs_shift_idx on period_shift_configs (shift_id);

-- So do!A16:C32 for one period: the tree. Per period, so later months never change earlier ones.
create table employee_shift_assignments (
    id          bigint generated always as identity primary key,
    period_id   bigint not null references monthly_kpi_periods (id) on delete cascade,
    team_kind   text not null check (team_kind in ('MANAGER', 'MORNING', 'EVENING', 'NIGHT')),
    team_order  int not null,
    position    text not null check (position in ('MANAGER', 'LEADER', 'MEMBER')),
    slot_order  int not null,
    shift_id    bigint references shifts (id),
    employee_id bigint references employees (id),   -- null = empty slot
    check ((position = 'MEMBER') = (shift_id is not null)),
    check ((position = 'MANAGER') = (team_kind = 'MANAGER')),
    unique (period_id, team_order, slot_order)
);
-- An employee sits in at most one slot per period (scenario 7).
create unique index employee_shift_assignments_emp_uq
    on employee_shift_assignments (period_id, employee_id) where employee_id is not null;
create index employee_shift_assignments_emp_idx on employee_shift_assignments (employee_id);
create index employee_shift_assignments_shift_idx on employee_shift_assignments (shift_id);

create table import_history (
    id          bigint generated always as identity primary key,
    store_id    bigint not null references stores (id),
    period_id   bigint references monthly_kpi_periods (id),
    kind        text not null check (kind in ('DAILY_TARGETS', 'MONTHLY_WORKBOOK', 'EMPLOYEES')),
    file_name   text not null,
    file_sha256 text,
    row_count   int not null default 0,
    status      text not null check (status in ('OK', 'WARNING', 'FAILED')),
    warnings    jsonb not null default '[]',
    imported_by bigint references users (id),
    imported_at timestamptz not null default now()
);
create index import_history_period_idx on import_history (period_id);
create index import_history_store_idx on import_history (store_id);
create index import_history_user_idx on import_history (imported_by);

-- Taget ngay, one row per day per import. Each import is kept, so a calculation always points at
-- the exact rows it used; the period's current targets are those of its latest non-FAILED import.
create table daily_store_targets (
    id                   bigint generated always as identity primary key,
    period_id            bigint not null references monthly_kpi_periods (id) on delete cascade,
    store_id             bigint not null references stores (id),
    target_date          date not null,
    import_id            bigint not null references import_history (id),
    revenue_total        double precision not null,  -- C
    revenue_category     double precision not null,  -- D
    revenue_combo        double precision not null,  -- E
    points_drink         double precision not null,  -- F
    points_food          double precision not null,  -- G
    points_combo         double precision not null,  -- H
    points_combo_night   double precision not null,  -- I
    points_combo_morning double precision not null,  -- J
    points_combo_regular double precision not null,  -- K
    qty_combo_night      double precision not null,  -- L
    qty_combo_morning    double precision not null,  -- M
    qty_combo_regular    double precision not null,  -- N
    qty_food             double precision not null,  -- O
    qty_drink            double precision not null,  -- P
    qty_gift             double precision not null,  -- Q
    points_gift          double precision not null,  -- R
    points_category      double precision not null,  -- S
    bill_count           double precision not null,  -- T
    points_ice_cream     double precision not null,  -- U
    points_pizza         double precision not null,  -- V
    points_popcorn       double precision not null,  -- W
    unique (import_id, target_date)
);
create index daily_store_targets_period_idx on daily_store_targets (period_id, target_date);
create index daily_store_targets_store_idx on daily_store_targets (store_id);

-- One KPI generation run. Versions accumulate; at most one APPROVED per period.
create table calculation_history (
    id             bigint generated always as identity primary key,
    period_id      bigint not null references monthly_kpi_periods (id),
    version        int not null,
    status         text not null check (status in ('PREVIEW', 'APPROVED', 'SUPERSEDED')),
    engine_version text not null,
    inputs         jsonb not null,               -- params, shift table, tree as used
    warnings       jsonb not null default '[]',
    created_by     bigint references users (id),
    created_at     timestamptz not null default now(),
    approved_by    bigint references users (id),
    approved_at    timestamptz,
    unique (period_id, version)
);
create unique index calculation_history_one_approved
    on calculation_history (period_id) where status = 'APPROVED';
create index calculation_history_created_by_idx on calculation_history (created_by);
create index calculation_history_approved_by_idx on calculation_history (approved_by);

-- So do!L/M snapshot per calculation: %dt and %bill kept as two fields.
create table employee_allocation_percentages (
    id             bigint generated always as identity primary key,
    calculation_id bigint not null references calculation_history (id) on delete cascade,
    employee_id    bigint not null references employees (id),
    dt_pct         double precision not null,
    bill_pct       double precision not null,
    unique (calculation_id, employee_id)
);
create index employee_allocation_percentages_emp_idx on employee_allocation_percentages (employee_id);

-- KPI target nhân viên ngày. Text columns are snapshots so history never changes.
create table daily_employee_kpis (
    id                    bigint generated always as identity primary key,
    calculation_id        bigint not null references calculation_history (id) on delete cascade,
    employee_id           bigint not null references employees (id),
    daily_store_target_id bigint not null references daily_store_targets (id),
    allocation_id         bigint references employee_allocation_percentages (id), -- null for QUẢN LÝ
    target_date           date not null,
    store_code            text not null,
    store_name            text not null,
    employee_code         text not null,
    employee_name         text not null,
    employee_sale         text not null,
    employee_role_name    text not null,
    bill_count_target     double precision not null,
    bia_drink             double precision not null,
    combo                 double precision not null,
    gift                  double precision not null,
    food                  double precision not null,
    bia_drink_qty         double precision not null,
    combo_qty             double precision not null,
    gift_qty              double precision not null,
    food_qty              double precision not null,
    tree_rule_warning     text not null default '',
    unique (calculation_id, employee_id, target_date)   -- scenario 10
);
create index daily_employee_kpis_emp_date_idx on daily_employee_kpis (employee_id, target_date);
create index daily_employee_kpis_target_idx on daily_employee_kpis (daily_store_target_id);
create index daily_employee_kpis_alloc_idx on daily_employee_kpis (allocation_id);

-- Approved results are frozen (scenario 12).
create function forbid_approved_change() returns trigger language plpgsql as $$
begin
    if exists (select 1 from calculation_history
               where id = old.calculation_id and status in ('APPROVED', 'SUPERSEDED')) then
        raise exception 'calculation % is approved and cannot be modified', old.calculation_id;
    end if;
    return case when tg_op = 'DELETE' then old else new end;
end $$;
create trigger daily_employee_kpis_frozen before update or delete on daily_employee_kpis
    for each row execute function forbid_approved_change();
create trigger employee_allocation_percentages_frozen before update or delete on employee_allocation_percentages
    for each row execute function forbid_approved_change();

create table audit_logs (
    id         bigint generated always as identity primary key,
    user_id    bigint references users (id),
    action     text not null,
    entity     text not null,
    entity_id  bigint,
    details    jsonb not null default '{}',
    created_at timestamptz not null default now()
);
create index audit_logs_entity_idx on audit_logs (entity, entity_id);
create index audit_logs_user_idx on audit_logs (user_id);
