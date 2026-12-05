-- Approved KPI rows stay frozen, except when the user deletes the whole month or store
-- (the app sets app.allow_delete for that one transaction).
create or replace function forbid_approved_change() returns trigger language plpgsql as $$
begin
    if tg_op = 'DELETE' and current_setting('app.allow_delete', true) = 'on' then
        return old;
    end if;
    if exists (select 1 from calculation_history
               where id = old.calculation_id and status in ('APPROVED', 'SUPERSEDED')) then
        raise exception 'calculation % is approved and cannot be modified', old.calculation_id;
    end if;
    return case when tg_op = 'DELETE' then old else new end;
end $$;
