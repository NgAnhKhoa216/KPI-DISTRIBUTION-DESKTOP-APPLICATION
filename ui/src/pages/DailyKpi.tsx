import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import type { PageId } from "../App";
import {
  api,
  isManagerRole,
  METRICS,
  type DailyEmployeeKpi,
  type DailyPreview,
} from "../api";
import { useApp } from "../app-context";
import { ColumnMap } from "../components/ColumnMap";
import { LeaveTransfers } from "../components/LeaveTransfers";
import { LeaderMoves } from "../components/LeaderMoves";
import { DataTable } from "../components/DataTable";
import {
  Badge,
  Button,
  Empty,
  Loading,
  PageHeader,
  Panel,
  STATUS,
  Warnings,
} from "../components/ui";
import { dateLabel, dateTime, monthLabel, num } from "../format";
import { EXCEL_FILTER } from "./Monthly";

const DAY_COLS: { key: string; label: string }[] = [
  { key: "revenue_total", label: "Doanh thu tổng" },
  { key: "points_drink", label: "Điểm Thức uống" },
  { key: "points_food", label: "Điểm Thức ăn" },
  { key: "points_combo", label: "Điểm Combo" },
  { key: "points_gift", label: "Điểm Quà" },
  { key: "qty_drink", label: "SL Thức uống" },
  { key: "qty_gift", label: "SL Quà" },
  { key: "bill_count", label: "Số bill" },
];

function Step({
  n,
  title,
  done,
  children,
}: {
  n: number;
  title: string;
  done?: boolean;
  children: React.ReactNode;
}) {
  return (
    <section className="relative border-l-2 border-line pb-6 pl-8 last:border-transparent">
      <span
        className={`absolute -left-[13px] top-0 flex h-6 w-6 items-center justify-center rounded-full text-[12px] font-semibold ${done ? "bg-ok text-white" : "border-2 border-act bg-white text-act"}`}
        aria-hidden
      >
        {done ? "✓" : n}
      </span>
      <h2 className="mb-2 text-[15px] font-semibold">
        <span className="sr-only">Bước {n}: </span>
        {title}
      </h2>
      {children}
    </section>
  );
}

export default function DailyKpi({ go }: { go: (p: PageId) => void }) {
  const app = useApp();
  const v = app.view;
  const [file, setFile] = useState<{ path: string; p: DailyPreview } | null>(
    null,
  );
  const [busy, setBusy] = useState<string | null>(null);
  const [rows, setRows] = useState<DailyEmployeeKpi[] | null>(null);
  const [genWarnings, setGenWarnings] = useState<string[] | null>(null);
  const latest = v?.calculations[0];

  useEffect(() => {
    setRows(null);
    if (latest) api.loadKpis(latest.id).then(setRows).catch(app.fail);
  }, [latest, app.fail]);

  if (!v)
    return app.loadingView ? (
      <Loading />
    ) : (
      <Empty title="Chưa có kỳ KPI">
        Chọn cửa hàng và tháng ở thanh trên, hoặc tạo tháng ở bước 1 "Nhập dữ
        liệu tháng".
      </Empty>
    );
  const approved = v.calculations.find((c) => c.status === "APPROVED");

  async function read(path: string) {
    if (!v) return;
    setBusy("read");
    try {
      setFile({ path, p: await api.previewDailyTargets(path, v.params.month) });
    } catch (e) {
      app.fail(e);
    } finally {
      setBusy(null);
    }
  }

  async function pick() {
    const path = await open({ multiple: false, filters: EXCEL_FILTER });
    if (typeof path === "string") await read(path);
  }

  async function saveImport() {
    if (!file || !v) return;
    setBusy("import");
    try {
      const r = await api.importDailyTargets(v.period.id, file.path);
      app.toast(
        r.status === "FAILED"
          ? "Target ngày bị từ chối, không lưu dòng nào."
          : `Đã lưu target ngày (${STATUS[r.status].label.toLowerCase()}).`,
        r.status === "FAILED" ? "bad" : "ok",
      );
      setFile(null);
      await app.reload();
    } catch (e) {
      app.fail(e);
    } finally {
      setBusy(null);
    }
  }

  async function generate() {
    if (!v) return;
    setBusy("gen");
    try {
      const r = await api.generateKpis(v.period.id);
      setGenWarnings(r.warnings);
      app.toast(
        `Đã tạo phiên bản ${r.version}: ${r.rows} dòng KPI (bản xem trước).`,
      );
      await app.reload();
    } catch (e) {
      app.fail(e);
    } finally {
      setBusy(null);
    }
  }

  async function removePreview() {
    if (!latest) return;
    if (
      !(await app.confirm({
        title: `Xoá phiên bản ${latest.version}?`,
        body: (
          <p>
            Bản xem trước này bị xoá; bản đã duyệt và các phiên bản khác giữ
            nguyên.
          </p>
        ),
        ok: "Xoá",
        danger: true,
      }))
    )
      return;
    setBusy("delete");
    try {
      await api.deleteCalculation(latest.id);
      setRows(null);
      await app.reload();
    } catch (e) {
      app.fail(e);
    } finally {
      setBusy(null);
    }
  }

  async function approve() {
    if (!latest || !v) return;
    const replace = !!approved;
    const ok = await app.confirm({
      title: replace ? "Thay thế bản KPI đã duyệt?" : "Duyệt KPI tháng?",
      body: (
        <div className="flex flex-col gap-2">
          <p>
            Phiên bản {latest.version} · {latest.row_count} dòng ·{" "}
            {monthLabel(v.params.month)}.
          </p>
          {replace && (
            <p className="text-warn">
              Tháng này đã có phiên bản{" "}
              {v.calculations.find((c) => c.id === approved!.id)?.version} được
              duyệt. Bản đó sẽ chuyển sang “Đã thay thế”, dữ liệu của nó được
              giữ nguyên.
            </p>
          )}
          <p className="text-muted">
            Sau khi duyệt, các dòng KPI không thể sửa hay xoá.
          </p>
        </div>
      ),
      ok: replace ? "Duyệt và thay thế" : "Duyệt",
    });
    if (!ok) return;
    setBusy("approve");
    try {
      await api.approveCalculation(latest.id, replace);
      app.toast(`Đã duyệt phiên bản ${latest.version}.`);
      await app.reload();
    } catch (e) {
      app.fail(e);
    } finally {
      setBusy(null);
    }
  }

  const lastImport = v.imports[0];
  const hasDays = v.days.length > 0;

  return (
    <>
      <PageHeader
        title="Tạo & duyệt KPI"
        description={`${app.store?.name} · ${monthLabel(v.params.month)}. Quản lý nhận 100% target ngày; nhân viên khác nhận target × %dt, số bill × %bill.`}
      />
      <div className="max-w-[1200px] pl-3">
        <Step n={1} title="Import target ngày" done={hasDays && !file}>
          <Panel
            actions={
              <Button onClick={pick} busy={busy === "read"}>
                {hasDays ? "Import file khác…" : "Chọn file Excel…"}
              </Button>
            }
            title={
              lastImport ? (
                <span className="font-normal">
                  Lần import gần nhất:{" "}
                  <Badge tone={STATUS[lastImport.status].tone}>
                    {STATUS[lastImport.status].label}
                  </Badge>{" "}
                  {dateTime(lastImport.imported_at)} · {v.days.length}/
                  {v.days_in_month} ngày
                </span>
              ) : (
                "Chưa import target ngày"
              )
            }
          >
            {file && (
              <>
                <Warnings
                  items={[...file.p.file.issues, ...file.p.warnings]}
                  empty={`${file.p.file.days.length} ngày hợp lệ, đủ tháng.`}
                />
                <ColumnMap
                  file={file.p.file}
                  onChange={() => void read(file.path)}
                />
                <DataTable
                  search={false}
                  pageSize={31}
                  rows={file.p.file.days}
                  rowKey={(d) => d.date}
                  columns={[
                    {
                      key: "date",
                      header: "Ngày",
                      cell: (d) => dateLabel(d.date),
                    },
                    ...DAY_COLS.map((c) => ({
                      key: c.key,
                      header: c.label,
                      numeric: true,
                      cell: (d: (typeof file.p.file.days)[0]) => num(d[c.key]),
                    })),
                  ]}
                />
                <div className="flex items-center gap-2 border-t border-line px-4 py-3">
                  <Button
                    variant="primary"
                    onClick={saveImport}
                    busy={busy === "import"}
                    disabled={!file.p.importable}
                  >
                    Lưu target ngày
                  </Button>
                  <Button onClick={() => setFile(null)}>Bỏ qua</Button>
                  {!file.p.importable && (
                    <span className="text-bad">
                      File có ngày trùng, ngoài tháng hoặc số không hợp lệ: sửa
                      file rồi import lại.
                    </span>
                  )}
                </div>
              </>
            )}
          </Panel>
        </Step>

        <Step
          n={2}
          title="Kiểm tra cấu hình nhân viên và ca"
          done={!v.warnings.length}
        >
          <Panel>
            <div className="px-4 py-2 text-muted">
              {v.employee_count} nhân viên đang làm · tổng %dt sơ đồ cây{" "}
              {num(v.allocation.tree_total_pct * 100, 4)}%
            </div>
            <Warnings
              items={v.warnings}
              empty="Không có cảnh báo: đủ ngày, mọi nhân viên có %dt và %bill, tổng khớp target tháng."
            />
          </Panel>
          {app.period && (
            <>
              <LeaveTransfers
                key={app.period.id}
                periodId={app.period.id}
                month={v.params.month}
              />
              <LeaderMoves
                key={`m${app.period.id}`}
                periodId={app.period.id}
                month={v.params.month}
                tree={v.tree}
              />
            </>
          )}
        </Step>

        <Step n={3} title="Tạo KPI (bản xem trước)" done={!!latest}>
          <div className="flex items-center gap-3">
            <Button
              variant="primary"
              onClick={generate}
              busy={busy === "gen"}
              disabled={!hasDays}
            >
              {latest ? "Tạo lại phiên bản mới" : "Tạo KPI ngày"}
            </Button>
            <span className="text-muted">
              Mỗi lần tạo là một phiên bản mới; phiên bản cũ và bản đã duyệt
              không bị thay đổi.
            </span>
          </div>
          {genWarnings && genWarnings.length > 0 && (
            <Panel className="mt-3" title="Cảnh báo khi tạo">
              <Warnings items={genWarnings} />
            </Panel>
          )}
        </Step>

        <Step
          n={4}
          title="Xem trước kết quả"
          done={latest?.status === "APPROVED"}
        >
          {!latest ? (
            <p className="text-muted">Chưa có phiên bản nào.</p>
          ) : !rows ? (
            <Loading />
          ) : (
            <Panel
              title={
                <span>
                  Phiên bản {latest.version}{" "}
                  <Badge tone={STATUS[latest.status].tone}>
                    {STATUS[latest.status].label}
                  </Badge>
                </span>
              }
              actions={
                <Button variant="ghost" onClick={() => go("review")}>
                  Mở màn hình Xem KPI
                </Button>
              }
            >
              <DataTable
                rows={rows}
                rowKey={(r) => `${r.employee_code}|${r.target_date}`}
                pageSize={30}
                rowClass={(r) =>
                  isManagerRole(r.employee_role_name) ? "bg-gold-bg" : ""
                }
                columns={[
                  {
                    key: "d",
                    header: "Ngày",
                    cell: (r) => dateLabel(r.target_date),
                    text: (r) => r.target_date,
                  },
                  {
                    key: "c",
                    header: "Mã NV",
                    cell: (r) => r.employee_code,
                    text: (r) => r.employee_code,
                  },
                  {
                    key: "n",
                    header: "Tên nhân viên",
                    cell: (r) => r.employee_name,
                    text: (r) => r.employee_name,
                  },
                  {
                    key: "g",
                    header: "Nhóm",
                    cell: (r) => r.employee_role_name,
                    text: (r) => r.employee_role_name,
                  },
                  ...METRICS.map((m) => ({
                    key: m.key,
                    header: m.label,
                    numeric: true,
                    cell: (r: DailyEmployeeKpi) => num(r.kpi[m.key]),
                  })),
                ]}
              />
            </Panel>
          )}
        </Step>

        <Step n={5} title="Duyệt" done={latest?.status === "APPROVED"}>
          <div className="flex items-center gap-3">
            <Button
              variant="primary"
              onClick={approve}
              busy={busy === "approve"}
              disabled={latest?.status !== "PREVIEW"}
            >
              Duyệt phiên bản {latest?.version ?? ""}
            </Button>
            {latest?.status === "PREVIEW" && (
              <Button
                variant="ghost"
                className="text-bad"
                onClick={removePreview}
                busy={busy === "delete"}
              >
                Xoá bản xem trước
              </Button>
            )}
            {approved && (
              <span className="text-muted">
                Đang dùng: phiên bản {approved.version}, duyệt{" "}
                {dateTime(approved.approved_at!)}
              </span>
            )}
          </div>
        </Step>

        <Step n={6} title="Xuất Excel">
          <Button onClick={() => go("export")} disabled={!latest}>
            Mở Xuất Excel
          </Button>
        </Step>
      </div>
    </>
  );
}
