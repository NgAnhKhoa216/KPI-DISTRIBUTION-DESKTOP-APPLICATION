-- Nhân viên nghỉ: a leave day's KPI is split evenly among several recipients.
create table leave_transfer_recipients (
    transfer_id bigint not null references leave_transfers (id) on delete cascade,
    employee_id bigint not null references employees (id),
    primary key (transfer_id, employee_id)
);
create index leave_transfer_recipients_employee_idx on leave_transfer_recipients (employee_id);
insert into leave_transfer_recipients (transfer_id, employee_id) select id, to_employee_id from leave_transfers;
alter table leave_transfers drop column to_employee_id;
