import type { AllocationView, ShiftConfig } from "../api";
import { money, num, pct } from "../format";
import { useState } from "react";
import { Button, Input } from "./ui";

const LABEL: Record<string, string> = {
  "9-19": "Ca 9h - 19h",
  "12-22": "Ca 12h - 22h",
  "14-24": "Ca 14h - 24h",
  "18-4": "Ca 18h - 4h",
  "21-7": "Ca 21h - 7h",
};
export const shiftLabel = (code: string) => LABEL[code] ?? `Ca ${code}`;

/** `So do`!A7:G12. B, C, G are editable; D, E, F and derived G come from the engine preview. */
export function ShiftTable({
  shifts,
  onChange,
  preview,
}: {
  shifts: ShiftConfig[];
  onChange?: (s: ShiftConfig[]) => void;
  preview: AllocationView | null;
}) {
  const set = (i: number, patch: Partial<ShiftConfig>) =>
    onChange?.(shifts.map((s, j) => (j === i ? { ...s, ...patch } : s)));
  const numIn = (v: number, f: (x: number) => void, step = "any") => (
    <Input
      type="number"
      step={step}
      min={0}
      value={Number.isFinite(v) ? v : ""}
      onChange={(e) => f(e.target.value === "" ? NaN : Number(e.target.value))}
      className="num w-24"
      disabled={!onChange}
    />
  );
  const total = preview?.shift_totals.pct;
  const [code, setCode] = useState("");
  const newCode = code.trim().replace(/\s+/g, "");
  const canAdd = newCode !== "" && !shifts.some((s) => s.code === newCode);
  return (
    <div className="overflow-x-auto">
      <table className="w-full min-w-[860px]">
        <thead className="bg-paper text-[12px] text-ink-soft">
          <tr>
            <th className="px-3 py-2 text-left">Ca làm việc</th>
            <th className="px-3 py-2 text-right">Số lượng</th>
            <th className="px-3 py-2 text-right">% mỗi NV</th>
            <th className="px-3 py-2 text-right">Tổng % ca</th>
            <th className="px-3 py-2 text-right">KH doanh thu / NV</th>
            <th className="px-3 py-2 text-right">KH doanh thu ca</th>
            <th className="px-3 py-2 text-right">KH TBB</th>
            {onChange && <th />}
          </tr>
        </thead>
        <tbody>
          {shifts.map((s, i) => {
            const r = preview?.shift_results.find((x) => x.code === s.code);
            return (
              <tr key={s.code} className="border-t border-line/70">
                <td className="whitespace-nowrap px-3 py-1.5 font-medium">
                  {shiftLabel(s.code)}
                </td>
                <td className="px-3 py-1.5 text-right">
                  {numIn(s.headcount, (x) => set(i, { headcount: x }), "1")}
                </td>
                <td className="whitespace-nowrap px-3 py-1.5 text-right">
                  {numIn(+(s.pct * 100).toFixed(10), (x) =>
                    set(i, { pct: x / 100 }),
                  )}
                  <span className="ml-1 text-muted">%</span>
                </td>
                <td className="num px-3 py-1.5">{pct(r?.total_pct)}</td>
                <td className="num px-3 py-1.5">
                  {r ? money(r.revenue_per_employee) : "–"}
                </td>
                <td className="num px-3 py-1.5">
                  {r ? money(r.revenue_total) : "–"}
                </td>
                <td className="whitespace-nowrap px-3 py-1.5 text-right">
                  {s.tbb === null ? (
                    <span
                      className="num"
                      title="Suy ra như công thức G10/G11 để TBB bình quân = Tbb tháng"
                    >
                      {r ? num(r.tbb, 0) : "–"}{" "}
                      <span className="text-muted">(tự tính)</span>
                    </span>
                  ) : (
                    numIn(s.tbb, (x) => set(i, { tbb: x }))
                  )}
                  {onChange && (
                    <Button
                      variant="ghost"
                      className="ml-1"
                      onClick={() =>
                        set(i, {
                          tbb: s.tbb === null ? Math.round(r?.tbb ?? 0) : null,
                        })
                      }
                    >
                      {s.tbb === null ? "Nhập" : "Tự tính"}
                    </Button>
                  )}
                </td>
                {onChange && (
                  <td className="px-2">
                    <Button
                      variant="ghost"
                      onClick={() => onChange(shifts.filter((_, j) => j !== i))}
                      aria-label={`Xoá ${shiftLabel(s.code)}`}
                    >
                      Xoá
                    </Button>
                  </td>
                )}
              </tr>
            );
          })}
        </tbody>
        <tfoot>
          <tr className="border-t border-line bg-paper font-semibold">
            <td className="px-3 py-2">Tổng</td>
            <td className="num px-3 py-2">
              {num(preview?.shift_totals.headcount, 0)}
            </td>
            <td />
            <td
              className={`num px-3 py-2 ${total !== undefined && Math.abs(total - 1) > 1e-9 ? "text-bad" : ""}`}
            >
              {pct(total)}
            </td>
            <td />
            <td className="num px-3 py-2">
              {preview ? money(preview.shift_totals.revenue) : "–"}
            </td>
            <td />
            {onChange && <td />}
          </tr>
          {onChange && (
            <tr className="border-t border-line">
              <td colSpan={8} className="px-3 py-2">
                <form
                  className="flex items-center gap-2"
                  onSubmit={(e) => {
                    e.preventDefault();
                    if (!canAdd) return;
                    onChange([
                      ...shifts,
                      { code: newCode, headcount: 0, pct: 0, tbb: null },
                    ]);
                    setCode("");
                  }}
                >
                  <Input
                    aria-label="Giờ ca mới"
                    placeholder="Giờ ca, VD 10-20"
                    value={code}
                    onChange={(e) => setCode(e.target.value)}
                    className="w-40"
                  />
                  <Button type="submit" disabled={!canAdd}>
                    Thêm ca
                  </Button>
                </form>
              </td>
            </tr>
          )}
        </tfoot>
      </table>
    </div>
  );
}
