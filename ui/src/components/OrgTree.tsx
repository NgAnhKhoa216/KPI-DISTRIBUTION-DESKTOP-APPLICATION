import { useEffect, useRef } from "react";
import type { ActualRow, Tree } from "../api";
import { isManagerRole } from "../api";
import { num } from "../format";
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
  top,
}: {
  code: string | null;
  rows: ActualRow[];
  metric: Key;
  boss?: string;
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

/** Sơ đồ cây: manager, then each team leader with their members, showing actual / target. */
export function OrgTree({
  tree,
  rows,
  metric,
}: {
  tree: Tree;
  rows: ActualRow[];
  metric: Key;
}) {
  const name = (c: string | null) =>
    rows.find((x) => x.code.toLowerCase() === c?.toLowerCase())?.name ??
    c ??
    "";
  const manager =
    tree.manager ?? rows.find((r) => isManagerRole(r.role))?.code ?? null;
  // open centred on the manager when the chart is wider than the panel
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = box.current;
    if (el) el.scrollLeft = (el.scrollWidth - el.clientWidth) / 2;
  }, []);
  return (
    <div ref={box} className="org overflow-x-auto px-4 py-5">
      <ul className="mx-auto w-max">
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
                  />
                  {team.members.some((m) => m.employee) && (
                    <ul>
                      {team.members
                        .filter((m) => m.employee)
                        .map((m, j) => (
                          <li key={j}>
                            <Card
                              code={m.employee}
                              rows={rows}
                              metric={metric}
                              boss={team.leader ? name(team.leader) : undefined}
                            />
                          </li>
                        ))}
                    </ul>
                  )}
                </li>
              ))}
            </ul>
          )}
        </li>
      </ul>
    </div>
  );
}
