import { useEffect, useRef, useState } from "react";
import type { ActualRow, LeaderMove, Tree } from "../api";
import { api, isManagerRole } from "../api";
import { dateLabel, num } from "../format";
import { actualOf, labelOf, ratio, targetOf, text, type Key } from "./Actuals";

/** % ring: violet arc over a grey track, the % in the middle. */
function Ring({ p }: { p: number | null }) {
  const deg = Math.min(p ?? 0, 1) * 360;
  const color =
    p === null
      ? "#e2e1ec"
      : p >= 1
        ? "#12865a"
        : p >= 0.8
          ? "#b7791f"
          : "#d23f57";
  return (
    <div
      className="grid size-10 shrink-0 place-items-center rounded-full"
      style={{ background: `conic-gradient(${color} ${deg}deg, #e2e1ec 0)` }}
      role="meter"
      aria-valuenow={p === null ? undefined : Math.round(p * 100)}
    >
      <div
        className={`grid size-8 place-items-center rounded-full bg-white text-[10px] font-semibold tabular-nums ${p === null ? "text-muted" : text(p)}`}
      >
        {p === null ? "–" : `${Math.round(p * 100)}%`}
      </div>
    </div>
  );
}

function Card({
  code,
  rows,
  metric,
  boss,
  note,
  top,
}: {
  code: string | null;
  rows: ActualRow[];
  metric: Key;
  boss?: string;
  /** Luân chuyển: "Chuyển đi từ …" / "Từ … sang nhóm …". */
  note?: string;
  top?: boolean;
}) {
  const r = rows.find((x) => x.code.toLowerCase() === code?.toLowerCase());
  if (!code || !r)
    return (
      <div className="w-44 rounded-lg border border-dashed border-line bg-white/60 px-3 py-2 text-[12px] text-muted">
        {code ? `${code} (chưa có KPI)` : "Trống"}
      </div>
    );
  const a = actualOf(r, metric);
  const t = targetOf(r, metric);
  return (
    <div
      className={`w-44 rounded-lg border border-line border-t-4 bg-white px-3 py-2 text-left shadow-sm ${top || isManagerRole(r.role) ? "border-t-gold" : "border-t-act"}`}
    >
      <div className="truncate text-[12px] font-semibold" title={r.name}>
        {r.name}
      </div>
      <div className="truncate text-[11px] text-muted">
        {r.code} · {r.role}
      </div>
      {boss && (
        <div className="truncate text-[10px] text-act">Quản lý: {boss}</div>
      )}
      {note && (
        <div
          className="text-[10px] font-semibold leading-tight text-bad"
          title={note}
        >
          {note}
        </div>
      )}
      <div className="mt-1.5 flex items-center gap-2 rounded bg-paper px-2 py-1">
        <div className="min-w-0 flex-1">
          <div className="text-[10px] uppercase text-muted">
            {labelOf(metric)}
          </div>
          <div className="text-[11px] leading-tight tabular-nums">
            <b>{a === undefined ? "–" : num(a, 1)}</b>
            <span className="text-muted">
              {" "}
              / {t === undefined ? "–" : num(t, 1)}
            </span>
          </div>
        </div>
        <Ring p={ratio(r, metric)} />
      </div>
    </div>
  );
}

/** Nhánh phụ: members a leader receives from a moved leader's team, from the move date. */
function Received({
  from,
  start,
  names,
}: {
  from: string;
  start: string;
  names: string[];
}) {
  return (
    <div className="w-44 rounded-lg border border-dashed border-act bg-white px-3 py-2 text-left text-[11px]">
      <div className="font-semibold text-act">Nhận từ nhóm {from}</div>
      <div className="text-muted">
        từ ngày {dateLabel(start)} · không cộng vào KPI
      </div>
      {/* divs, not ul/li: .org styles every ul/li as a tree branch */}
      <div className="mt-1">
        {names.map((n) => (
          <div key={n} className="truncate">
            • {n}
          </div>
        ))}
      </div>
    </div>
  );
}

/** Sơ đồ cây: manager, then each team leader with their members, showing actual / target.
 * Trưởng ca luân chuyển: the moved leader is marked, and each receiving leader gets a side branch
 * with the members received and the date. */
export function OrgTree({
  tree,
  rows,
  metric,
  periodId,
}: {
  tree: Tree;
  rows: ActualRow[];
  metric: Key;
  periodId: number;
}) {
  const [moves, setMoves] = useState<LeaderMove[]>([]);
  useEffect(() => {
    api
      .listMoves(periodId)
      .then(setMoves)
      .catch(() => setMoves([]));
  }, [periodId]);
  const same = (a: string | null, b: string | null) =>
    !!a && !!b && a.toLowerCase() === b.toLowerCase();
  const name = (c: string | null) =>
    rows.find((x) => x.code.toLowerCase() === c?.toLowerCase())?.name ??
    c ??
    "";
  const manager =
    tree.manager ?? rows.find((r) => isManagerRole(r.role))?.code ?? null;
  // open centred on the manager when the chart is wider than the panel
  const box = useRef<HTMLDivElement>(null);
  const [zoom, setZoom] = useState(1);
  const clamp = (z: number) =>
    Math.min(2, Math.max(0.3, Math.round(z * 10) / 10));
  useEffect(() => {
    const el = box.current;
    if (el) el.scrollLeft = (el.scrollWidth - el.clientWidth) / 2;
  }, []);
  // mouse wheel zooms the chart (non-passive so the page does not scroll too)
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      setZoom((z) => clamp(z * (e.deltaY < 0 ? 1.1 : 1 / 1.1)));
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, []);
  return (
    <div className="relative">
      <div className="absolute right-3 top-2 z-10 flex items-center gap-1 rounded-lg border border-line bg-white/90 px-1 py-0.5 text-[12px] shadow-sm">
        <button
          type="button"
          className="size-6 rounded hover:bg-paper"
          onClick={() => setZoom((z) => clamp(z - 0.1))}
          aria-label="Thu nhỏ"
        >
          −
        </button>
        <button
          type="button"
          className="num w-11 rounded hover:bg-paper"
          onClick={() => setZoom(1)}
          title="Lăn chuột trên sơ đồ để phóng to / thu nhỏ; bấm để về 100%"
        >
          {Math.round(zoom * 100)}%
        </button>
        <button
          type="button"
          className="size-6 rounded hover:bg-paper"
          onClick={() => setZoom((z) => clamp(z + 0.1))}
          aria-label="Phóng to"
        >
          +
        </button>
      </div>
      <div ref={box} className="org max-h-[70vh] overflow-auto px-4 py-5">
        <ul className="mx-auto w-max" style={{ zoom }}>
          <li>
            <Card code={manager} rows={rows} metric={metric} top />
            {tree.teams.length > 0 && (
              <ul>
                {tree.teams.map((team, i) => (
                  <li key={i}>
                    <Card
                      code={team.leader}
                      rows={rows}
                      metric={metric}
                      boss={manager ? name(manager) : undefined}
                      note={(() => {
                        const m = moves.find((x) =>
                          same(x.leader, team.leader),
                        );
                        return m
                          ? `Chuyển đi từ ${dateLabel(m.start)}`
                          : undefined;
                      })()}
                    />
                    {(team.members.some((m) => m.employee) ||
                      moves.some((x) =>
                        x.members.some(([, to]) => same(to, team.leader)),
                      )) && (
                      <ul>
                        {team.members
                          .filter((m) => m.employee)
                          .map((m, j) => (
                            <li key={j}>
                              <Card
                                code={m.employee}
                                rows={rows}
                                metric={metric}
                                boss={
                                  team.leader ? name(team.leader) : undefined
                                }
                                note={(() => {
                                  const mv = moves.find((x) =>
                                    same(x.leader, team.leader),
                                  );
                                  const to = mv?.members.find(([c]) =>
                                    same(c, m.employee),
                                  )?.[1];
                                  return mv && to
                                    ? `Từ ${dateLabel(mv.start)} sang nhóm ${name(to)}`
                                    : undefined;
                                })()}
                              />
                            </li>
                          ))}
                        {moves.flatMap((mv) => {
                          const got = mv.members.filter(([, to]) =>
                            same(to, team.leader),
                          );
                          return got.length
                            ? [
                                <li key={`mv-${mv.leader}`}>
                                  <Received
                                    from={name(mv.leader)}
                                    start={mv.start}
                                    names={got.map(([c]) => name(c))}
                                  />
                                </li>,
                              ]
                            : [];
                        })}
                      </ul>
                    )}
                  </li>
                ))}
              </ul>
            )}
          </li>
        </ul>
      </div>
    </div>
  );
}
