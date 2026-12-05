import type { PageId } from "../App";
import { teamLabel } from "../api";
import { useApp } from "../app-context";
import { Actuals } from "../components/Actuals";
import {
  Badge,
  Button,
  Empty,
  Fact,
  Loading,
  PageHeader,
  Panel,
  STATUS,
  Warnings,
} from "../components/ui";
import { dateTime, money, monthLabel, num, pct } from "../format";

export default function Dashboard({ go }: { go: (p: PageId) => void }) {
  const { store, view, loadingView, stores, period } = useApp();
  if (!stores.length)
    return (
      <Panel>
        <Empty title="Chưa có dữ liệu">
          <p className="mb-3">
            Import workbook Chia KPI.xlsx để tạo cửa hàng, nhân viên, ca và
            target tháng.
          </p>
          <Button variant="primary" onClick={() => go("monthly")}>
            Import workbook
          </Button>
        </Empty>
      </Panel>
    );
  if (!view)
    return loadingView ? (
      <Loading />
    ) : (
      <Empty title="Chưa có kỳ KPI">
        Tạo tháng mới ở bước 1 "Nhập dữ liệu tháng".
      </Empty>
    );

  const a = view.allocation;
  const latest = view.calculations[0];
  const approved = view.calculations.find((c) => c.status === "APPROVED");
  const teams = view.tree.teams.map((t, i) => ({
    label: teamLabel(t),
    people: (t.leader ? 1 : 0) + t.members.filter((m) => m.employee).length,
    dt: a.nodes.find((n) => n.position === "Leader" && n.team === i)?.dt_pct,
  }));
  const total100 = Math.abs(a.tree_total_pct - 1) < 1e-9;

  return (
    <>
      <PageHeader
        title={`${store?.name ?? ""}`}
        description={`${monthLabel(view.params.month)} · ${view.days_in_month} ngày`}
      />

      <div className="mb-4 grid grid-cols-5 divide-x divide-line rounded-xl border border-line bg-white">
        <Fact label="Target doanh thu tháng" value={money(a.targets.revenue)} />
        <Fact label="Tổng bill tháng" value={num(a.targets.bills, 0)} />
        <Fact label="Nhân viên đang làm" value={view.employee_count} />
        <Fact
          label="Tổng % phân bổ sơ đồ cây"
          value={
            <span className={total100 ? "" : "text-bad"}>
              {pct(a.tree_total_pct, 2)}
            </span>
          }
          sub={total100 ? "Đủ 100%" : "Phải bằng 100%"}
        />
        <Fact
          label="KPI ngày"
          value={
            approved ? (
              <Badge tone="ok">Đã duyệt</Badge>
            ) : latest ? (
              <Badge tone="info">Chờ duyệt</Badge>
            ) : (
              <Badge>Chưa tạo</Badge>
            )
          }
          sub={
            latest
              ? `Phiên bản ${latest.version} · ${dateTime(latest.created_at)}`
              : `${view.days.length}/${view.days_in_month} ngày có target`
          }
        />
      </div>

      {period && <Actuals key={period.id} periodId={period.id} />}

      <div className="grid grid-cols-2 gap-4">
        <Panel title="Nhân viên theo ca">
          <table className="w-full">
            <tbody>
              <tr className="border-b border-line/70 bg-gold-bg">
                <td className="border-l-4 border-gold px-4 py-2 font-semibold">
                  Quản lý
                </td>
                <td className="px-4 py-2">{view.tree.manager ?? "–"}</td>
                <td className="num px-4 py-2 font-semibold">
                  100% target ngày
                </td>
              </tr>
              {teams.map((t) => (
                <tr key={t.label} className="border-b border-line/70">
                  <td className="px-4 py-2 font-semibold">{t.label}</td>
                  <td className="px-4 py-2">{t.people} người</td>
                  <td className="num px-4 py-2">{pct(t.dt, 3)}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <div className="px-4 py-2">
            <Button variant="ghost" onClick={() => go("shifts")}>
              Mở sơ đồ ca
            </Button>
          </div>
        </Panel>

        <Panel title={`Cảnh báo dữ liệu (${view.warnings.length})`}>
          <Warnings
            items={view.warnings}
            empty="Dữ liệu tháng hợp lệ: đủ ngày, đủ phân bổ, tổng khớp target."
          />
        </Panel>

        <Panel title="Lịch sử tạo KPI" className="col-span-2">
          {view.calculations.length ? (
            <table className="w-full">
              <thead className="bg-paper text-left text-[12px] text-ink-soft">
                <tr>
                  <th className="px-4 py-2">Phiên bản</th>
                  <th className="px-4 py-2">Trạng thái</th>
                  <th className="px-4 py-2">Tạo lúc</th>
                  <th className="px-4 py-2">Duyệt lúc</th>
                  <th className="px-4 py-2 text-right">Số dòng</th>
                </tr>
              </thead>
              <tbody>
                {view.calculations.map((c) => (
                  <tr key={c.id} className="border-t border-line/70">
                    <td className="px-4 py-2">#{c.version}</td>
                    <td className="px-4 py-2">
                      <Badge tone={STATUS[c.status].tone}>
                        {STATUS[c.status].label}
                      </Badge>
                    </td>
                    <td className="px-4 py-2">{dateTime(c.created_at)}</td>
                    <td className="px-4 py-2">
                      {c.approved_at ? dateTime(c.approved_at) : "–"}
                    </td>
                    <td className="num px-4 py-2">{c.row_count}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          ) : (
            <Empty title="Chưa tạo KPI ngày cho tháng này">
              <Button variant="primary" onClick={() => go("daily")}>
                Tạo KPI ngày
              </Button>
            </Empty>
          )}
        </Panel>
      </div>
    </>
  );
}
