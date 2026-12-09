import { useCallback, useEffect, useState } from "react";
import { api, type EmployeeRow, type LeaderMove, type Tree } from "../api";
import { useApp } from "../app-context";
import { dateLabel } from "../format";
import { Button, Input, Panel, Select } from "./ui";

/** Trưởng ca luân chuyển chi nhánh khác: from a date their members join the ticked leaders' teams. */
export function LeaderMoves({
  periodId,
  month,
  tree,
}: {
  periodId: number;
  month: string;
  tree: Tree;
}) {
  const app = useApp();
  const [rows, setRows] = useState<(LeaderMove & { id: number })[] | null>(
    null,
  );
  const [emps, setEmps] = useState<EmployeeRow[]>([]);
  const last = new Date(
    Number(month.slice(0, 4)),
    Number(month.slice(5, 7)),
    0,
  ).getDate();
  const end = `${month.slice(0, 8)}${String(last).padStart(2, "0")}`;
  const [leader, setLeader] = useState("");
  const [start, setStart] = useState(month);
  const [to, setTo] = useState<string[]>([]);
  const [members, setMembers] = useState<[string, string][]>([]);
  const [busy, setBusy] = useState(false);

  const load = useCallback(
    () => api.listMoves(periodId).then(setRows).catch(app.fail),
    [periodId, app.fail],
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
  const leaders = tree.teams.flatMap((t) => (t.leader ? [t.leader] : []));
  const teamOf = (l: string) =>
    tree.teams
      .find((t) => t.leader === l)
      ?.members.flatMap((s) => (s.employee ? [s.employee] : [])) ?? [];
  // members shared out in turn among the ticked leaders
  const share = (l: string, ls: string[]) =>
    setMembers(
      ls.length
        ? teamOf(l).map((m, i): [string, string] => [m, ls[i % ls.length]])
        : [],
    );
  const pickLeader = (l: string) => {
    const ls = leaders.filter((x) => x !== l);
    setLeader(l);
    setTo(ls);
    share(l, ls);
  };
  const tick = (l: string, on: boolean) => {
    const ls = leaders.filter((x) => (x === l ? on : to.includes(x)));
    setTo(ls);
    share(leader, ls);
  };

  async function add() {
    setBusy(true);
    try {
      await api.addMove(periodId, { leader, start, members });
      app.toast(
        `Đã ghi ${name(leader)} chuyển đi từ ${dateLabel(start)}. Bấm Tạo KPI để áp dụng.`,
      );
      setLeader("");
      setMembers([]);
      await load();
    } catch (e) {
      app.fail(e);
    } finally {
      setBusy(false);
    }
  }
  async function remove(id: number) {
    try {
      await api.deleteMove(id);
      await load();
    } catch (e) {
      app.fail(e);
    }
  }

  if (!rows || leaders.length < 2) return null;
  return (
    <Panel className="mt-3" title="Trưởng ca luân chuyển chi nhánh khác">
      <p className="px-4 pt-2 text-muted">
        Từ ngày chuyển đi, trưởng ca không còn KPI ở chi nhánh này. KPI các
        trưởng ca còn lại vẫn bằng tổng nhóm gốc trong sơ đồ cây (khớp cây trên
        web công ty); người nhận chỉ hiện trên sơ đồ cây để theo dõi.
      </p>
      {rows.length > 0 && (
        <ul className="divide-y divide-line">
          {rows.map((r) => (
            <li key={r.id} className="flex items-center gap-3 px-4 py-2">
              <span>
                <b>{name(r.leader)}</b> chuyển đi từ {dateLabel(r.start)}:{" "}
                {r.members
                  .map(([m, l]) => `${name(m)} → ${name(l)}`)
                  .join(", ")}
              </span>
              <Button
                variant="ghost"
                className="ml-auto"
                onClick={() => void remove(r.id)}
              >
                Xoá
              </Button>
            </li>
          ))}
        </ul>
      )}
      <form
        className="flex flex-wrap items-center gap-2 border-t border-line px-4 py-3"
        onSubmit={(e) => {
          e.preventDefault();
          void add();
        }}
      >
        <Select
          required
          aria-label="Trưởng ca luân chuyển"
          value={leader}
          onChange={(e) => pickLeader(e.target.value)}
          className="w-56"
        >
          <option value="">Trưởng ca chuyển đi…</option>
          {leaders
            .filter((l) => !rows.some((r) => r.leader === l))
            .map((l) => (
              <option key={l} value={l}>
                {l} · {name(l)}
              </option>
            ))}
        </Select>
        <span className="text-muted">từ ngày</span>
        <Input
          required
          type="date"
          min={month}
          max={end}
          value={start}
          onChange={(e) => setStart(e.target.value)}
          className="w-40"
        />
        {leader && (
          <div className="basis-full space-y-2">
            <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
              <span className="text-muted">Trưởng ca nhận:</span>
              {leaders
                .filter((l) => l !== leader)
                .map((l) => (
                  <label key={l} className="flex items-center gap-2">
                    <input
                      type="checkbox"
                      checked={to.includes(l)}
                      onChange={(ev) => tick(l, ev.target.checked)}
                    />
                    {l} · {name(l)}
                  </label>
                ))}
            </div>
            {members.length === 0 ? (
              <p className="text-muted">
                {teamOf(leader).length
                  ? "Chọn ít nhất một trưởng ca nhận."
                  : "Trưởng ca này chưa có nhân viên trong sơ đồ cây."}
              </p>
            ) : (
              <div className="grid grid-cols-2 gap-x-4 gap-y-1">
                {members.map(([m, l], i) => (
                  <label key={m} className="flex items-center gap-2">
                    <span className="w-48 shrink-0 truncate">
                      {m} · {name(m)}
                    </span>
                    <span className="whitespace-nowrap text-muted">
                      vào nhóm
                    </span>
                    <Select
                      value={l}
                      onChange={(e) =>
                        setMembers(
                          members.map((x, j) =>
                            j === i ? [m, e.target.value] : x,
                          ),
                        )
                      }
                      className="min-w-0 flex-1"
                    >
                      {to.map((t) => (
                        <option key={t} value={t}>
                          {t} · {name(t)}
                        </option>
                      ))}
                    </Select>
                  </label>
                ))}
              </div>
            )}
          </div>
        )}
        <Button
          variant="primary"
          type="submit"
          busy={busy}
          disabled={!leader || members.length === 0}
        >
          Thêm
        </Button>
      </form>
    </Panel>
  );
}
