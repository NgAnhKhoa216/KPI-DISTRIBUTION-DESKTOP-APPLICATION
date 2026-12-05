import { useEffect, useMemo, useState } from "react";
import { api, isManagerRole, METRICS, type DailyEmployeeKpi } from "../api";
import { useApp } from "../app-context";
import { DataTable } from "../components/DataTable";
import {
  Badge,
  Empty,
  Field,
  Input,
  Loading,
  PageHeader,
  Panel,
  Select,
  STATUS,
} from "../components/ui";
import { dateLabel, num, pct } from "../format";

type Group = "all" | "bill" | "points" | "qty";

export default function Review() {
  const app = useApp();
  const v = app.view;
  const calcs = v?.calculations ?? [];
  const [calcId, setCalcId] = useState<number | null>(null);
  const [rows, setRows] = useState<DailyEmployeeKpi[] | null>(null);
  const [f, setF] = useState({
    date: "",
    code: "",
    role: "",
    team: "",
    group: "all" as Group,
  });
  const [sel, setSel] = useState<DailyEmployeeKpi | null>(null);

  const chosen =
    calcs.find((c) => c.id === calcId) ??
    calcs.find((c) => c.status === "APPROVED") ??
    calcs[0];
  useEffect(() => {
    setRows(null);
    setSel(null);
    if (chosen) api.loadKpis(chosen.id).then(setRows).catch(app.fail);
  }, [chosen, app.fail]);

  const placement = (code: string) =>
    v?.allocation.placements[code.toLowerCase()];
  const filtered = useMemo(
    () =>
      (rows ?? []).filter(
        (r) =>
          (!f.date || r.target_date === f.date) &&
          (!f.code ||
            r.employee_code.toLowerCase().includes(f.code.toLowerCase())) &&
          (!f.role || r.employee_role_name === f.role) &&
          (!f.team ||
            (placement(r.employee_code)?.team ?? "Chưa xếp") === f.team),
      ),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [rows, f, v],
  );

  if (!v)
    return app.loadingView ? <Loading /> : <Empty title="Chưa có kỳ KPI" />;
  if (!calcs.length)
    return (
      <Empty title="Chưa có KPI cho tháng này">
        Tạo KPI ở bước 3 "Tạo &amp; duyệt KPI".
      </Empty>
    );

  const metrics = METRICS.filter(
    (m) => f.group === "all" || m.group === f.group,
  );
  const roles = [...new Set((rows ?? []).map((r) => r.employee_role_name))];
  const dates = v.days.map((d) => d.target.date);
  const storeDay = sel && v.days.find((d) => d.target.date === sel.target_date);
  const alloc =
    sel &&
    v.allocation.allocations.find(
      (a) => a.code === sel.employee_code.toLowerCase(),
    );

  return (
    <>
      <PageHeader
        title="Xem KPI"
        description="Lọc và đối chiếu KPI từng nhân viên với target cửa hàng của ngày đó. Chọn một dòng để xem chi tiết."
      />
      <Panel className="mb-4">
        <div className="grid grid-cols-6 gap-3 p-4">
          <Field label="Phiên bản">
            <Select
              value={chosen?.id}
              onChange={(e) => setCalcId(Number(e.target.value))}
            >
              {calcs.map((c) => (
                <option key={c.id} value={c.id}>
                  #{c.version} · {STATUS[c.status].label}
                </option>
              ))}
            </Select>
          </Field>
          <Field label="Ngày">
            <Select
              value={f.date}
              onChange={(e) => setF({ ...f, date: e.target.value })}
            >
              <option value="">Tất cả</option>
              {dates.map((d) => (
                <option key={d} value={d}>
                  {dateLabel(d)}
                </option>
              ))}
            </Select>
          </Field>
          <Field label="Mã nhân viên">
            <Input
              value={f.code}
              onChange={(e) => setF({ ...f, code: e.target.value })}
              placeholder="vd. ducth"
            />
          </Field>
          <Field label="Nhóm nhân viên">
            <Select
              value={f.role}
              onChange={(e) => setF({ ...f, role: e.target.value })}
            >
              <option value="">Tất cả</option>
              {roles.map((r) => (
                <option key={r}>{r}</option>
              ))}
            </Select>
          </Field>
          <Field label="Ca">
            <Select
              value={f.team}
              onChange={(e) => setF({ ...f, team: e.target.value })}
            >
              <option value="">Tất cả</option>
              {["Quản lý", "Ca sáng", "Ca tối", "Ca khuya", "Chưa xếp"].map(
                (t) => (
                  <option key={t}>{t}</option>
                ),
              )}
            </Select>
          </Field>
          <Field label="Nhóm chỉ số">
            <Select
              value={f.group}
              onChange={(e) => setF({ ...f, group: e.target.value as Group })}
            >
              <option value="all">Tất cả</option>
              <option value="bill">Số bill</option>
              <option value="points">Điểm</option>
              <option value="qty">Sản lượng</option>
            </Select>
          </Field>
        </div>
      </Panel>

      <div
        className={`grid gap-4 ${sel ? "grid-cols-[minmax(0,1fr)_360px]" : "grid-cols-[minmax(0,1fr)]"}`}
      >
        <Panel>
          {!rows ? (
            <Loading />
          ) : (
            <DataTable
              rows={filtered}
              rowKey={(r) => `${r.employee_code}|${r.target_date}`}
              rowClass={(r) =>
                `cursor-pointer ${isManagerRole(r.employee_role_name) ? "bg-gold-bg" : ""} ${sel === r ? "outline-2 -outline-offset-2 outline-act" : ""}`
              }
              columns={[
                {
                  key: "d",
                  header: "Ngày",
                  cell: (r) => (
                    <button className="text-left" onClick={() => setSel(r)}>
                      {dateLabel(r.target_date)}
                    </button>
                  ),
                },
                {
                  key: "c",
                  header: "Mã NV",
                  cell: (r) => r.employee_code,
                  text: (r) => r.employee_code,
                },
                {
                  key: "n",
                  header: "Tên nhân viên",
                  cell: (r) => (
                    <span onClick={() => setSel(r)}>{r.employee_name}</span>
                  ),
                  text: (r) => r.employee_name,
                },
                { key: "g", header: "Nhóm", cell: (r) => r.employee_role_name },
                {
                  key: "t",
                  header: "Ca",
                  cell: (r) => placement(r.employee_code)?.team ?? "–",
                },
                ...metrics.map((m) => ({
                  key: m.key,
                  header: m.label,
                  numeric: true,
                  cell: (r: DailyEmployeeKpi) => num(r.kpi[m.key]),
                })),
              ]}
            />
          )}
        </Panel>

        {sel && storeDay && (
          <Panel
            title={`${sel.employee_name} · ${dateLabel(sel.target_date)}`}
            actions={
              <button onClick={() => setSel(null)} aria-label="Đóng">
                ✕
              </button>
            }
          >
            <div className="px-4 py-2">
              {isManagerRole(sel.employee_role_name) ? (
                <Badge tone="gold">QUẢN LÝ: 100% target ngày</Badge>
              ) : (
                <span className="text-muted">
                  %dt {pct(alloc?.dt_pct)} · %bill {pct(alloc?.bill_pct)}
                </span>
              )}
            </div>
            <table className="w-full">
              <thead className="bg-paper text-[12px] text-ink-soft">
                <tr>
                  <th className="px-4 py-2 text-left">Chỉ số</th>
                  <th className="px-4 py-2 text-right">Cửa hàng</th>
                  <th className="px-4 py-2 text-right">Nhân viên</th>
                </tr>
              </thead>
              <tbody>
                {METRICS.map((m) => (
                  <tr key={m.key} className="border-t border-line/70">
                    <td className="px-4 py-1.5">{m.label}</td>
                    <td className="num px-4 py-1.5 text-muted">
                      {num(storeDay.kpi[m.key])}
                    </td>
                    <td className="num px-4 py-1.5 font-semibold">
                      {num(sel.kpi[m.key], 4)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
            {!isManagerRole(sel.employee_role_name) && (
              <p className="px-4 py-3 text-[12px] text-muted">
                Sản lượng QUÀ TẶNG của nhân viên lấy theo Điểm QUÀ × %dt, giữ
                đúng công thức workbook gốc (điểm D1 trong đặc tả).
              </p>
            )}
          </Panel>
        )}
      </div>
    </>
  );
}
