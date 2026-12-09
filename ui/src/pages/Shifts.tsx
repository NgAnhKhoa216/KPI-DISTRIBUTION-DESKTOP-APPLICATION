import { useEffect, useState } from "react";
import {
  api,
  teamLabel,
  type EmployeeRow,
  type NodeAllocation,
  type Team,
  type Tree,
} from "../api";
import { useApp } from "../app-context";
import { shiftLabel, ShiftTable } from "../components/ShiftTable";
import {
  Badge,
  Button,
  Empty,
  Input,
  Loading,
  PageHeader,
  Panel,
  Select,
  Warnings,
} from "../components/ui";
import { money, num, pct } from "../format";
import { usePeriodDraft } from "../usePeriodDraft";

const DEFAULT_TREE: Tree = {
  manager: null,
  teams: [
    {
      kind: "Morning",
      name: "Ca sáng",
      leader: null,
      members: [
        { shift: "9-19", employee: null },
        { shift: "12-22", employee: null },
        { shift: "14-24", employee: null },
      ],
    },
    {
      kind: "Evening",
      name: "Ca tối",
      leader: null,
      members: [
        { shift: "21-7", employee: null },
        { shift: "18-4", employee: null },
      ],
    },
    {
      kind: "Night",
      name: "Ca khuya",
      leader: null,
      members: [
        { shift: "21-7", employee: null },
        { shift: "18-4", employee: null },
      ],
    },
  ],
};

export default function Shifts() {
  const app = useApp();
  const d = usePeriodDraft();
  const [emps, setEmps] = useState<EmployeeRow[]>([]);
  useEffect(() => {
    if (app.store)
      api
        .listEmployees(app.store.id)
        .then((e) => setEmps(e.filter((x) => x.active)))
        .catch(app.fail);
  }, [app.store, app.fail]);

  if (!app.view)
    return app.loadingView ? (
      <Loading />
    ) : (
      <Empty title="Chưa có kỳ KPI">
        Tạo tháng ở bước 1 "Nhập dữ liệu tháng" trước.
      </Empty>
    );
  if (!d.tree || !d.params) return <Loading />;
  const tree = d.tree;

  // nodes come back in sheet order: manager, then each team's leader followed by its members
  const nodeOf: NodeAllocation[][] = [];
  let k = 1;
  for (const t of tree.teams) {
    nodeOf.push(d.preview?.nodes.slice(k, k + 1 + t.members.length) ?? []);
    k += 1 + t.members.length;
  }
  const placed = new Set(
    [
      tree.manager,
      ...tree.teams.flatMap((t) => [
        t.leader,
        ...t.members.map((m) => m.employee),
      ]),
    ]
      .filter(Boolean)
      .map((c) => c!.toLowerCase()),
  );
  const setTeam = (i: number, t: Team) =>
    d.setTree({ ...tree, teams: tree.teams.map((x, j) => (j === i ? t : x)) });

  const pick = (
    value: string | null,
    onPick: (v: string | null) => void,
    label: string,
  ) => (
    <Select
      aria-label={label}
      value={value ?? ""}
      onChange={(e) => onPick(e.target.value || null)}
      className="w-full min-w-0"
    >
      <option value="">(trống)</option>
      {emps
        .filter(
          (e) =>
            e.code.toLowerCase() === value?.toLowerCase() ||
            !placed.has(e.code.toLowerCase()),
        )
        .map((e) => (
          <option key={e.id} value={e.code}>
            {e.code} · {e.name}
          </option>
        ))}
      {value &&
        !emps.some((e) => e.code.toLowerCase() === value.toLowerCase()) && (
          <option value={value}>{value} (không có trong danh sách)</option>
        )}
    </Select>
  );
  const figures = (n?: NodeAllocation) => (
    <div className="num mt-1.5 grid grid-cols-3 gap-1 text-[11px]">
      {[
        ["%dt", n?.employee ? pct(n.dt_pct, 3) : "–", "% doanh thu"],
        ["Bill tháng", n?.employee ? num(n.bills, 1) : "–", "Số bill tháng"],
        ["%bill", n?.employee ? pct(n.bill_pct, 3) : "–", "% bill"],
      ].map(([k, v, t]) => (
        <span
          key={k}
          title={t}
          className="flex items-baseline justify-between gap-1 rounded bg-paper px-1.5 py-0.5"
        >
          <span className="text-muted">{k}</span>
          <b className="font-semibold text-ink">{v}</b>
        </span>
      ))}
    </div>
  );
  const manager = d.preview?.nodes[0];

  return (
    <>
      <PageHeader
        title="Ca & sơ đồ cây"
        description="Xếp nhân viên vào ca. %dt và %bill được tính lại ngay khi bạn thay đổi; bấm Lưu để áp dụng cho tháng này."
        actions={
          <>
            {d.dirty && <Badge tone="warn">Chưa lưu</Badge>}
            <Button onClick={d.reset} disabled={!d.dirty}>
              Hoàn tác
            </Button>
            <Button
              variant="primary"
              onClick={d.save}
              busy={d.saving}
              disabled={!d.dirty}
            >
              Lưu sơ đồ
            </Button>
          </>
        }
      />

      {d.shifts.length === 0 && (
        <Panel className="mb-4">
          <Empty title="Tháng này chưa có bảng ca">
            Thêm ca ở bảng ca phía dưới, hoặc vào bước 1 "Nhập dữ liệu tháng",
            mục Phân bổ theo ca, chọn "Chép ca & sơ đồ từ tháng…".
          </Empty>
        </Panel>
      )}

      {!tree.teams.length && (
        <Panel className="mb-4">
          <Empty title="Tháng này chưa có sơ đồ cây">
            <Button onClick={() => d.setTree(DEFAULT_TREE)}>
              Tạo sơ đồ 3 ca mặc định
            </Button>
          </Empty>
        </Panel>
      )}

      <div className="mb-4 flex items-center gap-4 rounded-xl border border-line border-l-4 border-l-gold bg-gold-bg px-4 py-3">
        <div className="w-40 font-semibold">Quản lý</div>
        <div className="w-80">
          {pick(
            tree.manager,
            (v) => d.setTree({ ...tree, manager: v }),
            "Quản lý",
          )}
        </div>
        <div className="text-[#6b4f10]">
          Nhận 100% target ngày của cửa hàng ở mọi chỉ số, không nhân %dt hay
          %bill.
          {manager && (
            <span className="num ml-2 text-muted">
              Doanh thu sơ đồ: {money(manager.revenue)}
            </span>
          )}
        </div>
      </div>

      <div className="mb-4 grid grid-cols-3 gap-4">
        {tree.teams.map((t, i) => (
          <Panel
            key={i}
            className="border-t-4 border-t-act shadow-sm"
            title={
              <Input
                aria-label="Tên nhóm ca"
                value={t.name}
                placeholder={teamLabel(t)}
                onChange={(e) => setTeam(i, { ...t, name: e.target.value })}
                className="w-36 font-semibold"
              />
            }
            actions={
              <>
                <span className="num rounded-full bg-act/10 px-2 py-0.5 text-[12px] font-semibold text-act">
                  {pct(nodeOf[i]?.[0]?.dt_pct, 3)} dt
                </span>
                <Button
                  variant="ghost"
                  onClick={() =>
                    d.setTree({
                      ...tree,
                      teams: tree.teams.filter((_, j) => j !== i),
                    })
                  }
                  aria-label="Xoá nhóm ca"
                  className="whitespace-nowrap"
                >
                  Xoá nhóm
                </Button>
              </>
            }
          >
            <div className="border-b border-line px-4 py-2">
              <Select
                aria-label="Cách tính bill"
                title="Ca sáng: bill = doanh thu / KH TBB của ca. Ca khác: chia phần bill còn lại sau các nhóm ca sáng, theo tỉ lệ doanh thu."
                value={t.kind === "Morning" ? "Morning" : "Rest"}
                onChange={(e) =>
                  setTeam(i, {
                    ...t,
                    kind:
                      e.target.value === "Morning"
                        ? "Morning"
                        : t.kind === "Morning"
                          ? "Evening"
                          : t.kind,
                  })
                }
                className="w-full"
              >
                <option value="Morning">
                  Bill theo KH TBB của ca (như ca sáng)
                </option>
                <option value="Rest">
                  Chia bill còn lại (như ca tối, ca khuya)
                </option>
              </Select>
            </div>
            <div className="border-b border-l-4 border-line border-l-act bg-act/5 px-4 py-3">
              <div className="mb-1.5 flex items-center gap-2">
                <span className="rounded-full bg-act px-2 py-0.5 text-[11px] font-semibold text-white">
                  ★ Trưởng ca
                </span>
                <span className="text-[11px] text-muted">
                  KPI = tổng nhân viên trong nhóm
                </span>
              </div>
              {pick(
                t.leader,
                (v) => setTeam(i, { ...t, leader: v }),
                `Trưởng ${teamLabel(t)}`,
              )}
              {figures(nodeOf[i]?.[0])}
            </div>
            <ul className="divide-y divide-line">
              {t.members.map((m, j) => (
                <li key={j} className="px-4 py-2.5 hover:bg-paper/50">
                  <div className="mb-1.5 flex items-center gap-2">
                    <span className="grid size-5 shrink-0 place-items-center rounded-full bg-line text-[10px] font-semibold text-ink-soft">
                      {j + 1}
                    </span>
                    <Select
                      aria-label="Ca"
                      value={m.shift}
                      onChange={(e) =>
                        setTeam(i, {
                          ...t,
                          members: t.members.map((x, y) =>
                            y === j ? { ...x, shift: e.target.value } : x,
                          ),
                        })
                      }
                      className="w-36"
                    >
                      {d.shifts.map((s) => (
                        <option key={s.code} value={s.code}>
                          PV {shiftLabel(s.code).replace("Ca ", "")}
                        </option>
                      ))}
                    </Select>
                    <Button
                      variant="ghost"
                      className="ml-auto"
                      onClick={() =>
                        setTeam(i, {
                          ...t,
                          members: t.members.filter((_, y) => y !== j),
                        })
                      }
                      aria-label="Xoá vị trí"
                    >
                      Xoá
                    </Button>
                  </div>
                  {pick(
                    m.employee,
                    (v) =>
                      setTeam(i, {
                        ...t,
                        members: t.members.map((x, y) =>
                          y === j ? { ...x, employee: v } : x,
                        ),
                      }),
                    "Nhân viên",
                  )}
                  {figures(nodeOf[i]?.[1 + j])}
                </li>
              ))}
            </ul>
            <div className="px-4 py-2">
              <Button
                variant="ghost"
                onClick={() =>
                  setTeam(i, {
                    ...t,
                    members: [
                      ...t.members,
                      {
                        shift: d.shifts[d.shifts.length - 1]?.code ?? "18-4",
                        employee: null,
                      },
                    ],
                  })
                }
              >
                Thêm vị trí
              </Button>
            </div>
          </Panel>
        ))}
      </div>

      <div className="mb-4">
        <Button
          onClick={() =>
            d.setTree({
              ...tree,
              teams: [
                ...tree.teams,
                {
                  kind: "Evening",
                  name: `Ca ${tree.teams.length + 1}`,
                  leader: null,
                  members: [],
                },
              ],
            })
          }
        >
          Thêm nhóm ca (trưởng ca)
        </Button>
      </div>

      <Panel className="mb-4" title="Kiểm tra phân bổ">
        <Warnings
          items={d.preview?.warnings ?? []}
          empty={`Tổng %dt sơ đồ = ${pct(d.preview?.tree_total_pct, 4)}.`}
        />
      </Panel>
      <Panel title="Bảng ca (% phân bổ)">
        <ShiftTable
          shifts={d.shifts}
          onChange={d.setShifts}
          preview={d.preview}
        />
      </Panel>
    </>
  );
}
