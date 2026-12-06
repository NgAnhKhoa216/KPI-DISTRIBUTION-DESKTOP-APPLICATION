import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, type MonthResults } from "../api";
import { useApp } from "../app-context";
import { num } from "../format";
import { EXCEL_FILTER } from "../pages/Monthly";
import { ACTUAL_METRICS } from "./Actuals";
import { Badge, Button, Panel } from "./ui";

const label = (m: string) =>
  ACTUAL_METRICS.find((x) => x.key === m)?.label ?? m;

/** Nhập file "KPI nhân viên theo tháng": its TT (thực tế) columns become the month's Thực đạt. */
export function MonthResultsImport({ onDone }: { onDone: () => void }) {
  const app = useApp();
  const [file, setFile] = useState<{ path: string; data: MonthResults } | null>(
    null,
  );
  const [busy, setBusy] = useState(false);
  const period = app.period;
  if (!period) return null;
  const month = period.month.slice(0, 7);
  const ym = (d: string) => `${d.slice(5, 7)}/${d.slice(0, 4)}`;

  async function pick() {
    const path = await open({ multiple: false, filters: EXCEL_FILTER });
    if (typeof path !== "string") return;
    setBusy(true);
    try {
      setFile({ path, data: await api.previewMonthResults(period!.id, path) });
    } catch (e) {
      setFile(null);
      app.fail(e);
    } finally {
      setBusy(false);
    }
  }

  async function save() {
    if (!file) return;
    const fm = file.data.month;
    if (
      fm &&
      fm.slice(0, 7) !== month &&
      !(await app.confirm({
        title: "File khác tháng",
        body: `File là kết quả tháng ${ym(fm)}, còn kỳ đang chọn là tháng ${ym(period!.month)}. Vẫn nhập vào tháng ${ym(period!.month)}?`,
        ok: "Vẫn nhập",
      }))
    )
      return;
    setBusy(true);
    try {
      const n = await api.importMonthResults(period!.id, file.path);
      app.toast(
        `Đã nhập thực đạt của ${n} nhân viên vào tháng ${ym(period!.month)}`,
      );
      setFile(null);
      onDone();
    } catch (e) {
      app.fail(e);
    } finally {
      setBusy(false);
    }
  }

  const rows = file?.data.rows ?? [];
  const matched = rows.filter((r) => r.employee_id !== null).length;
  const metrics = rows[0]?.values.map(([m]) => m) ?? [];
  return (
    <Panel
      title="Nhập file kết quả cuối tháng"
      className="mt-4"
      actions={
        <Button onClick={pick} busy={busy && !file}>
          Chọn file…
        </Button>
      }
    >
      {!file ? (
        <p className="p-4 text-muted">
          Chọn file "KPI nhân viên theo tháng" (báo cáo có cột KH / TT / %). Cột
          TT của Số bill, các nhóm điểm và Tổng điểm sẽ thành số Thực đạt tháng{" "}
          {ym(period.month)} ở Tổng quan, thay cho nhập tay. Nhân viên khớp theo
          cột Sale của file (so với mã Sale hoặc mã NV trong app).
        </p>
      ) : (
        <div className="flex flex-col gap-3 p-4">
          <div className="flex flex-wrap items-center gap-2">
            <span className="font-semibold">{file.data.store || "File"}</span>
            {file.data.month && (
              <Badge
                tone={file.data.month.slice(0, 7) === month ? "ok" : "warn"}
              >
                Tháng {ym(file.data.month)}
              </Badge>
            )}
            <Badge tone="info">{matched} nhân viên khớp</Badge>
            {rows.length > matched && (
              <Badge tone="warn">
                {rows.length - matched} không có trong chi nhánh, sẽ bỏ qua
              </Badge>
            )}
          </div>
          <div className="max-h-80 overflow-auto rounded border border-line">
            <table className="w-full text-[13px]">
              <thead className="sticky top-0 bg-paper text-left text-muted">
                <tr>
                  <th className="px-3 py-1.5">Mã NV</th>
                  <th className="px-3 py-1.5">Nhân viên</th>
                  {metrics.map((m) => (
                    <th key={m} className="px-3 py-1.5 text-right">
                      {label(m)}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {rows.map((r) => (
                  <tr
                    key={r.code}
                    className={`border-t border-line/70 ${r.employee_id === null ? "text-muted line-through" : ""}`}
                  >
                    <td className="px-3 py-1.5">{r.code}</td>
                    <td className="px-3 py-1.5">{r.name}</td>
                    {r.values.map(([m, v]) => (
                      <td
                        key={m}
                        className="px-3 py-1.5 text-right tabular-nums"
                      >
                        {num(v)}
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <div className="flex gap-2">
            <Button
              variant="primary"
              onClick={save}
              busy={busy}
              disabled={matched === 0}
            >
              Lưu vào Thực đạt
            </Button>
            <Button variant="ghost" onClick={() => setFile(null)}>
              Huỷ
            </Button>
          </div>
        </div>
      )}
    </Panel>
  );
}
