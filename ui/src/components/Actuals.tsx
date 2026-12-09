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
import { OrgTree } from "./OrgTree";
import { Badge, Empty, Input, Panel } from "./ui";

export type Key = keyof KpiValues | "points_total";
const POINTS: (keyof KpiValues)[] = [
  "points_drink",
  "points_combo",
  "points_gift",
  "points_food",
];
/** METRICS with Tổng điểm after Điểm Thức ăn. */
export const ACTUAL_METRICS: { key: Key; label: string }[] = [
  ...METRICS.filter((m) => m.group !== "qty"),
  { key: "points_total", label: "Tổng điểm" },
  ...METRICS.filter((m) => m.group === "qty"),
];
const HEADLINE: Key[] = [
  "bill_count",
  "points_drink",
  "points_combo",
  "points_gift",
  "points_food",
  "points_total",
];
export const labelOf = (k: Key) =>
  ACTUAL_METRICS.find((m) => m.key === k)!.label;

/** Tổng điểm target = the four point targets, like the report's KH. */
export const targetOf = (r: ActualRow, k: Key) =>
  !r.target
    ? undefined
    : k === "points_total"
      ? POINTS.reduce((s, p) => s + r.target![p], 0)
      : r.target[k];
/** Tổng điểm as stored (imported: points + bill thêm + OUTSIDE), else the four points summed. */
export const actualOf = (r: ActualRow, k: Key) => {
  if (k !== "points_total" || r.actual.points_total !== undefined)
    return r.actual[k];
  const typed = POINTS.filter((p) => r.actual[p] !== undefined);
  return typed.length ? typed.reduce((s, p) => s + r.actual[p]!, 0) : undefined;
};

/** % achieved, or null when there is no target to compare with. */
export const ratio = (r: ActualRow, k: Key) => {
  const t = targetOf(r, k);
  const a = actualOf(r, k);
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
export const text = (p: number) =>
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
  const [asTree, setAsTree] = useState(false);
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
    if (value === (actualOf(r, metric) ?? null)) return;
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
  const label = labelOf(metric);
  return (
    <>
      {store && (
        <div className="mb-4 grid grid-cols-6 gap-3">
          {HEADLINE.map((k) => {
            const p = ratio(store, k);
            return (
              <button
                key={k}
                onClick={() => setMetric(k)}
                className={`rounded-lg border bg-white px-4 py-3 text-left transition-colors ${metric === k ? "border-act ring-2 ring-act/15" : "border-line hover:border-act/40"}`}
              >
                <div className="text-[12px] text-muted">{labelOf(k)}</div>
                <div
                  className={`mt-1 text-[22px] tabular-nums font-semibold ${p === null ? "text-ink" : text(p)}`}
                >
                  {p === null ? "–" : `${num(p * 100, 1)}%`}
                </div>
                <div className="text-[12px] text-muted tabular-nums">
                  {actualOf(store, k) !== undefined
                    ? num(actualOf(store, k)!, 0)
                    : "chưa nhập"}{" "}
                  / {num(targetOf(store, k) ?? 0, 0)}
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
            <div className="flex rounded-full border border-line p-0.5 text-[12px]">
              {[
                ["Bảng", false],
                ["Sơ đồ cây", true],
              ].map(([l, v]) => (
                <button
                  key={String(l)}
                  onClick={() => setAsTree(v as boolean)}
                  aria-pressed={asTree === v}
                  className={`rounded-full px-3 py-0.5 font-medium ${asTree === v ? "bg-ink text-white" : "text-ink-soft hover:bg-paper"}`}
                >
                  {l}
                </button>
              ))}
            </div>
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
          {ACTUAL_METRICS.map((m) => (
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
        {asTree && app.view ? (
          <OrgTree
            tree={app.view.tree}
            rows={data.rows}
            metric={metric}
            periodId={periodId}
          />
        ) : (
          <table className="w-full">
            <thead className="text-[12px] text-ink-soft">
              <tr>
                <th className="px-4 py-2 text-left font-medium">Nhân viên</th>
                <th className="px-4 py-2 text-right font-medium">
                  Target tháng
                </th>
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
                    {r.target ? num(targetOf(r, metric)!, 1) : "–"}
                  </td>
                  <td className="px-4 py-1.5 text-right">
                    {r.team_sum ? (
                      <div className="num pr-3" title="Tổng thực đạt của nhóm">
                        {actualOf(r, metric) !== undefined
                          ? num(actualOf(r, metric)!, 2)
                          : "–"}
                        <div className="text-[11px] text-muted">tổng nhóm</div>
                      </div>
                    ) : (
                      <Input
                        key={`${r.employee_id}-${metric}-${actualOf(r, metric) ?? ""}`}
                        aria-label={`Thực đạt ${label} của ${r.name}`}
                        inputMode="decimal"
                        defaultValue={actualOf(r, metric) ?? ""}
                        placeholder="Nhập"
                        onBlur={(e) => void save(r, e.target.value)}
                        onKeyDown={(e) =>
                          e.key === "Enter" &&
                          (e.target as HTMLInputElement).blur()
                        }
                        className="num w-28"
                      />
                    )}
                  </td>
                  <td className="px-4 py-1.5">
                    <Meter p={ratio(r, metric)} />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
        <p className="border-t border-line px-4 py-2 text-[12px] text-muted">
          Gõ số rồi bấm Enter hoặc chuyển ô để lưu. Xoá trống ô để bỏ giá trị.
          Trưởng nhóm = tổng thực đạt của nhóm mình (tự cộng).
        </p>
      </Panel>
    </>
  );
}
