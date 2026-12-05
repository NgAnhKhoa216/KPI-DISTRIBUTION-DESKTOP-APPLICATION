import { useCallback, useEffect, useState } from "react";
import {
  api,
  isManagerRole,
  METRICS,
  type Actuals as ActualsData,
  type ActualRow,
  type KpiValues,
} from "../api";
import { useApp } from "../app-context";
import { num } from "../format";
import { Badge, Empty, Input, Panel } from "./ui";

type Key = keyof KpiValues;
const HEADLINE: Key[] = [
  "bill_count",
  "points_drink",
  "points_combo",
  "points_gift",
  "points_food",
];

/** % achieved, or null when there is no target to compare with. */
const ratio = (r: ActualRow, k: Key) => {
  const t = r.target?.[k];
  const a = r.actual[k];
  return t && a !== undefined ? a / t : null;
};
/** "1.500" and "1.500,5" (Vietnamese grouping) as well as "1500.5". */
export const parseVn = (raw: string) => {
  const s = raw.replace(/\s/g, "");
  if (s.includes(",")) return Number(s.replace(/\./g, "").replace(",", "."));
  return Number(/^\d{1,3}(\.\d{3})+$/.test(s) ? s.replace(/\./g, "") : s);
};
const tone = (p: number) =>
  p >= 1 ? "bg-ok" : p >= 0.8 ? "bg-warn" : "bg-bad";
const text = (p: number) =>
  p >= 1 ? "text-ok" : p >= 0.8 ? "text-warn" : "text-bad";

function Meter({ p }: { p: number | null }) {
  if (p === null) return <div className="text-right text-muted">–</div>;
  return (
    <div className="flex items-center justify-end gap-2">
      <div
        className="h-1.5 w-24 overflow-hidden rounded-full bg-line"
        role="meter"
        aria-valuenow={Math.round(p * 100)}
        aria-valuemin={0}
        aria-valuemax={100}
      >
        <div
          className={`h-full rounded-full ${tone(p)}`}
          style={{ width: `${Math.min(p, 1) * 100}%` }}
        />
      </div>
      <span className={`num w-14 font-semibold ${text(p)}`}>
        {num(p * 100, 1)}%
      </span>
    </div>
  );
}

/** Thực đạt cuối tháng: typed in per employee, compared with the month total of their KPI. */
export function Actuals({ periodId }: { periodId: number }) {
  const app = useApp();
  const [data, setData] = useState<ActualsData | null>(null);
  const [metric, setMetric] = useState<Key>("bill_count");
  const load = useCallback(
    () => api.getActuals(periodId).then(setData).catch(app.fail),
    [periodId, app.fail],
  );
  useEffect(() => {
    void load();
  }, [load]);

  async function save(r: ActualRow, raw: string) {
    const value = raw.trim() === "" ? null : parseVn(raw);
    if (value !== null && (!Number.isFinite(value) || value < 0))
      return app.fail("Thực đạt phải là số không âm");
    if (value === (r.actual[metric] ?? null)) return;
    try {
      await api.setActual(periodId, r.employee_id, metric, value);
      await load();
    } catch (e) {
      app.fail(e);
    }
  }

  if (!data) return null;
  if (!data.rows.length)
    return (
      <Panel className="mb-4" title="Thực đạt cuối tháng">
        <Empty title="Chưa có KPI để so">
          Tạo KPI ở bước 3, rồi nhập thực đạt của từng nhân viên vào đây vào
          cuối tháng.
        </Empty>
      </Panel>
    );

  const store = data.rows.find((r) => isManagerRole(r.role));
  const label = METRICS.find((m) => m.key === metric)!.label;
  return (
    <>
      {store && (
        <div className="mb-4 grid grid-cols-5 gap-3">
          {HEADLINE.map((k) => {
            const p = ratio(store, k);
            return (
              <button
                key={k}
                onClick={() => setMetric(k)}
                className={`rounded-lg border bg-white px-4 py-3 text-left transition-colors ${metric === k ? "border-act ring-2 ring-act/15" : "border-line hover:border-act/40"}`}
              >
                <div className="text-[12px] text-muted">
                  {METRICS.find((m) => m.key === k)!.label}
                </div>
                <div
                  className={`mt-1 text-[22px] tabular-nums font-semibold ${p === null ? "text-ink" : text(p)}`}
                >
                  {p === null ? "–" : `${num(p * 100, 1)}%`}
                </div>
                <div className="text-[12px] text-muted tabular-nums">
                  {store.actual[k] !== undefined
                    ? num(store.actual[k]!, 0)
                    : "chưa nhập"}{" "}
                  / {num(store.target?.[k] ?? 0, 0)}
                </div>
              </button>
            );
          })}
        </div>
      )}
      <Panel
        className="mb-4"
        title={`Thực đạt cuối tháng: ${label}`}
        actions={
          <>
            {data.version && (
              <Badge tone={data.version[1] === "APPROVED" ? "ok" : "info"}>
                Target theo phiên bản {data.version[0]}
                {data.version[1] === "APPROVED"
                  ? " (đã duyệt)"
                  : " (chưa duyệt)"}
              </Badge>
            )}
          </>
        }
      >
        <div
          className="flex flex-wrap gap-1 border-b border-line px-4 py-2"
          role="tablist"
          aria-label="Chỉ số"
        >
          {METRICS.map((m) => (
            <button
              key={m.key}
              role="tab"
              aria-selected={metric === m.key}
              onClick={() => setMetric(m.key)}
              className={`rounded-full px-3 py-1 text-[12px] font-medium ${metric === m.key ? "bg-ink text-white" : "text-ink-soft hover:bg-paper"}`}
            >
              {m.label}
            </button>
          ))}
        </div>
        <table className="w-full">
          <thead className="text-[12px] text-ink-soft">
            <tr>
              <th className="px-4 py-2 text-left font-medium">Nhân viên</th>
              <th className="px-4 py-2 text-right font-medium">Target tháng</th>
              <th className="px-4 py-2 text-right font-medium">Thực đạt</th>
              <th className="px-4 py-2 text-right font-medium">% đạt</th>
            </tr>
          </thead>
          <tbody>
            {data.rows.map((r) => (
              <tr
                key={r.employee_id}
                className={`border-t border-line/70 ${isManagerRole(r.role) ? "bg-gold-bg" : ""}`}
              >
                <td className="px-4 py-1.5">
                  <div className="font-medium">{r.name}</div>
                  <div className="text-[12px] text-muted">
                    {r.code} ·{" "}
                    {isManagerRole(r.role)
                      ? "Quản lý: thực đạt cả cửa hàng"
                      : r.role}
                  </div>
                </td>
                <td className="num px-4 py-1.5">
                  {r.target ? num(r.target[metric], 1) : "–"}
                </td>
                <td className="px-4 py-1.5 text-right">
                  <Input
                    key={`${r.employee_id}-${metric}-${r.actual[metric] ?? ""}`}
                    aria-label={`Thực đạt ${label} của ${r.name}`}
                    inputMode="decimal"
                    defaultValue={r.actual[metric] ?? ""}
                    placeholder="Nhập"
                    onBlur={(e) => void save(r, e.target.value)}
                    onKeyDown={(e) =>
                      e.key === "Enter" && (e.target as HTMLInputElement).blur()
                    }
                    className="num w-28"
                  />
                </td>
                <td className="px-4 py-1.5">
                  <Meter p={ratio(r, metric)} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        <p className="border-t border-line px-4 py-2 text-[12px] text-muted">
          Gõ số rồi bấm Enter hoặc chuyển ô để lưu. Xoá trống ô để bỏ giá trị.
        </p>
      </Panel>
    </>
  );
}
