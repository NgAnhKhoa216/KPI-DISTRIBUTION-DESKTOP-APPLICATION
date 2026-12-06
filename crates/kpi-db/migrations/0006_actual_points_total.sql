-- Tổng điểm thực đạt, as the month-end result report gives it (its TT also counts bonus points:
-- bill thêm, OUTSIDE, khen/chê), so it is stored rather than summed.
alter table monthly_actuals drop constraint monthly_actuals_metric_check;
alter table monthly_actuals add constraint monthly_actuals_metric_check
    check (metric in ('bill_count', 'points_drink', 'points_combo', 'points_gift', 'points_food', 'points_total',
                      'qty_drink', 'qty_combo', 'qty_gift', 'qty_food'));
