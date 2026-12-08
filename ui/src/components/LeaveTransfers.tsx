import { useCallback, useEffect, useState } from "react";
import { api, type EmployeeRow, type Transfers } from "../api";
import { useApp } from "../app-context";
import { dateLabel } from "../format";
import { Badge, Button, Input, Panel, Select } from "./ui";

/** Nhân viên nghỉ: their KPI on the leave days is split evenly among the ticked recipients. Editable up to day 15 of the month. */
export function LeaveTransfers({
  periodId,
  month,
}: {
  periodId: number;
  month: string;
}) {
  const app = useApp();
  const [t, setT] = useState<Transfers | null>(null);
  const [emps, setEmps] = useState<EmployeeRow[]>([]);
  const last = new Date(
    Number(month.slice(0, 4)),
    Number(month.slice(5, 7)),
    0,
  ).getDate();
  const end = `${month.slice(0, 8)}${String(last).padStart(2, "0")}`;
  const [f, setF] = useState({
    from: "",
    to: [] as string[],
    start: month,
    end,
  });
  const [busy, setBusy] = useState(false);

  const load = useCallback(
    () => api.listTransfers(periodId, month).then(setT).catch(app.fail),
    [periodId, month, app.fail],
  );
  useEffect(() => {
    void load();
  }, [load]);
  useEffect(() => {
    if (app.store)
      api.listEmployees(app.store.id).then(setEmps).catch(app.fail);
  }, [app.store, app.fail]);

  const name = (code: string) =>
    emps.find((e) => e.code.toLowerCase() === code.toLowerCase())?.name ?? code;
  const pickable = emps.filter(
    (e) => e.role.trim().toUpperCase() !== "QUẢN LÝ",
  );
  // team leaders never receive: their KPI is the sum of their team
  const leaders = new Set(
    (app.view?.tree.teams ?? []).flatMap((t) =>
      t.leader ? [t.leader.toLowerCase()] : [],
    ),
  );
  const canReceive = (e: EmployeeRow, from: string) =>
    e.active && e.code !== from && !leaders.has(e.code.toLowerCase());
  const recipients = pickable.filter((e) => canReceive(e, f.from));
  const names = (codes: string[]) => codes.map(name).join(", ");
  const tick = (code: string, on: boolean) =>
    setF({
      ...f,
      to: on ? [...f.to, code] : f.to.filter((c) => c !== code),
    });

  async function add() {
    setBusy(true);
    try {
      await api.addTransfer(periodId, f);
      app.toast(
        `Đã chia KPI của ${name(f.from)} cho ${f.to.length} người. Bấm Tạo KPI để áp dụng.`,
      );
      setF({ ...f, from: "", to: [] });
      await load();
    } catch (e) {
      app.fail(e);
    } finally {
      setBusy(false);
    }
  }
  async function remove(id: number) {
    try {
      await api.deleteTransfer(id);
      await load();
    } catch (e) {
      app.fail(e);
    }
  }

  if (!t) return null;
  return (
    <Panel
      className="mt-3"
      title="Nhân viên nghỉ: chia KPI cho người khác"
      actions={
        t.locked ? (
          <Badge tone="bad">Đã chốt {dateLabel(t.deadline)}</Badge>
        ) : (
          <Badge tone="warn">Sửa được đến hết {dateLabel(t.deadline)}</Badge>
        )
      }
    >
      {t.rows.length > 0 && (
        <ul className="divide-y divide-line">
          {t.rows.map((r) => (
            <li key={r.id} className="flex items-center gap-3 px-4 py-2">
              <span>
                <b>{name(r.from)}</b> nghỉ {dateLabel(r.start)} –{" "}
                {dateLabel(r.end)}: KPI chia đều cho{" "}
                {r.to.length > 1 && `${r.to.length} người: `}
                <b>{names(r.to)}</b>
              </span>
              {!t.locked && (
                <Button
                  variant="ghost"
                  className="ml-auto"
                  onClick={() => void remove(r.id)}
                >
                  Xoá
                </Button>
              )}
            </li>
          ))}
        </ul>
      )}
      {t.locked ? (
        t.rows.length === 0 && (
          <p className="px-4 py-2 text-muted">
            Không có nhân viên nghỉ trong tháng này.
          </p>
        )
      ) : (
        <form
          className="flex flex-wrap items-center gap-2 border-t border-line px-4 py-3"
          onSubmit={(e) => {
            e.preventDefault();
            void add();
          }}
        >
          <Select
            required
            aria-label="Nhân viên nghỉ"
            value={f.from}
            // every other active employee ticked by default: "chia đều cho tất cả còn lại"
            onChange={(e) =>
              setF({
                ...f,
                from: e.target.value,
                to: pickable
                  .filter((p) => canReceive(p, e.target.value))
                  .map((p) => p.code),
              })
            }
            className="w-56"
          >
            <option value="">Nhân viên nghỉ…</option>
            {pickable.map((e) => (
              <option key={e.id} value={e.code}>
                {e.code} · {e.name}
              </option>
            ))}
          </Select>
          <span className="text-muted">từ</span>
          <Input
            required
            type="date"
            min={month}
            max={end}
            value={f.start}
            onChange={(e) => setF({ ...f, start: e.target.value })}
            className="w-40"
          />
          <span className="text-muted">đến</span>
          <Input
            required
            type="date"
            min={f.start}
            max={end}
            value={f.end}
            onChange={(e) => setF({ ...f, end: e.target.value })}
            className="w-40"
          />
          {f.from && (
            <div className="basis-full">
              <div className="mb-1.5 flex items-center gap-3 text-muted">
                <span>
                  Chia đều cho ({f.to.length}/{recipients.length} người)
                </span>
                <Button
                  variant="ghost"
                  onClick={() =>
                    setF({
                      ...f,
                      to:
                        f.to.length === recipients.length
                          ? []
                          : recipients.map((e) => e.code),
                    })
                  }
                >
                  {f.to.length === recipients.length
                    ? "Bỏ chọn tất cả"
                    : "Chọn tất cả"}
                </Button>
              </div>
              <div className="grid grid-cols-3 gap-x-4 gap-y-1">
                {recipients.map((e) => (
                  <label key={e.id} className="flex items-center gap-2">
                    <input
                      type="checkbox"
                      checked={f.to.includes(e.code)}
                      onChange={(ev) => tick(e.code, ev.target.checked)}
                    />
                    <span className="truncate">
                      {e.code} · {e.name}
                    </span>
                  </label>
                ))}
              </div>
            </div>
          )}
          <Button
            variant="primary"
            type="submit"
            busy={busy}
            disabled={!f.from || f.to.length === 0}
          >
            Thêm
          </Button>
        </form>
      )}
    </Panel>
  );
}
