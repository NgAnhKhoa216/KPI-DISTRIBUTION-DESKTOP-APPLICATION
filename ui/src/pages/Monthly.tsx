import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import type { PageId } from "../App";
import { api, TEAM_LABEL, type MonthlyParams, type WorkbookPreview } from "../api";
import { useApp } from "../app-context";
import { ShiftTable } from "../components/ShiftTable";
import { Badge, Button, Fact, Field, Input, PageHeader, Panel, Warnings } from "../components/ui";
import { money, monthLabel, num } from "../format";
import { usePeriodDraft } from "../usePeriodDraft";

export const EXCEL_FILTER = [{ name: "Excel", extensions: ["xlsx", "xlsm", "xls", "ods"] }];

export default function Monthly({ go }: { go: (p: PageId) => void }) {
  const app = useApp();
  const d = usePeriodDraft();
  const [wb, setWb] = useState<{ path: string; p: WorkbookPreview } | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [nm, setNm] = useState<{ month: string; vong_tua: string; tbb: string; qua: string }>({ month: "", vong_tua: "", tbb: "", qua: "" });

  async function pickWorkbook() {
    const path = await open({ multiple: false, filters: EXCEL_FILTER });
    if (typeof path !== "string") return;
    setBusy("read");
    try {
      setWb({ path, p: await api.previewWorkbook(path) });
    } catch (e) {
      app.fail(e);
    } finally {
      setBusy(null);
    }
  }

  async function importWorkbook() {
    if (!wb) return;
    const ok = await app.confirm({
      title: "Lưu dữ liệu từ workbook?",
      body: (
        <p>
          {monthLabel(wb.p.data.params.month)} của {wb.p.data.store_name}: cập nhật {wb.p.data.employees.length} nhân viên, target tháng, bảng ca, sơ đồ cây và {wb.p.daily.file.days.length} ngày target.
          File gốc chỉ được đọc, không bị sửa.
        </p>
      ),
      ok: "Lưu vào ứng dụng",
    });
    if (!ok) return;
    setBusy("import");
    try {
      const r = await api.importWorkbook(wb.path);
      app.toast(r.daily.status === "FAILED" ? "Đã lưu cấu hình, nhưng target ngày bị từ chối. Xem cảnh báo." : "Đã import workbook.", r.daily.status === "FAILED" ? "bad" : "ok");
      setWb(null);
      await app.reload({ storeId: r.store_id, periodId: r.period_id });
    } catch (e) {
      app.fail(e);
    } finally {
      setBusy(null);
    }
  }

  async function createMonth() {
    if (!app.store) return;
    setBusy("create");
    try {
      const params: MonthlyParams = { month: `${nm.month}-01`, vong_tua: Number(nm.vong_tua), tbb: Number(nm.tbb), qua: Number(nm.qua) };
      const id = await api.createPeriod(app.store.id, params);
      app.toast(`Đã tạo ${monthLabel(params.month)}. Bảng ca và sơ đồ cây được chép từ tháng trước.`);
      await app.reload({ periodId: id });
    } catch (e) {
      app.fail(e);
    } finally {
      setBusy(null);
    }
  }

  const setP = (k: "vong_tua" | "tbb" | "qua", v: string) => d.params && d.setParams({ ...d.params, [k]: v === "" ? NaN : Number(v) });

  return (
    <>
      <PageHeader title="Cấu hình tháng" description="Import workbook, tạo tháng mới, chỉnh target tháng và bảng ca. Mọi con số được tính bởi engine Rust." />

      <div className="mb-4 grid grid-cols-2 gap-4">
        <Panel title="Import workbook Chia KPI" actions={<Button onClick={pickWorkbook} busy={busy === "read"}>Chọn file Excel…</Button>}>
          {!wb ? (
            <p className="px-4 py-3 text-muted">
              Đọc sheet So do, Taget ngay và danh sách nhân viên ở KPI target nhân viên ngày. Hỗ trợ .xlsx, .xls, .ods. Bạn xem trước rồi mới lưu.
            </p>
          ) : (
            <div>
              <div className="grid grid-cols-3 divide-x divide-line border-b border-line">
                <Fact label="Cửa hàng" value={<span className="text-[15px]">{wb.p.data.store_name ?? "–"}</span>} sub={`Mã ${wb.p.data.store_code ?? "–"}`} />
                <Fact label="Tháng" value={<span className="text-[15px]">{monthLabel(wb.p.data.params.month)}</span>} sub={`${wb.p.daily.file.days.length} ngày target`} />
                <Fact label="Target doanh thu" value={<span className="text-[15px]">{money(wb.p.allocation.targets.revenue)}</span>} sub={`${num(wb.p.allocation.targets.bills, 0)} bill`} />
              </div>
              <div className="px-4 py-2 text-muted">
                {wb.p.data.employees.length} nhân viên · Quản lý: {wb.p.data.tree.manager ?? "–"} ·{" "}
                {wb.p.data.tree.teams.map((t) => `${TEAM_LABEL[t.kind]} ${t.members.filter((m) => m.employee).length + (t.leader ? 1 : 0)} người`).join(" · ")}
              </div>
              <Warnings items={[...wb.p.daily.file.issues, ...wb.p.daily.warnings, ...wb.p.allocation.warnings]} empty="Workbook hợp lệ." />
              <div className="flex gap-2 border-t border-line px-4 py-3">
                <Button variant="primary" onClick={importWorkbook} busy={busy === "import"}>
                  Lưu vào ứng dụng
                </Button>
                <Button onClick={() => setWb(null)}>Bỏ qua</Button>
                {!wb.p.daily.importable && <Badge tone="bad">Target ngày sẽ bị từ chối</Badge>}
              </div>
            </div>
          )}
        </Panel>

        <Panel title="Tạo tháng mới">
          <form
            className="grid grid-cols-2 gap-3 p-4"
            onSubmit={(e) => {
              e.preventDefault();
              void createMonth();
            }}
          >
            <Field label="Tháng">
              <Input type="month" required value={nm.month} onChange={(e) => setNm({ ...nm, month: e.target.value })} />
            </Field>
            <Field label="Vòng tua (bill/giờ)">
              <Input type="number" step="any" min={0} required value={nm.vong_tua} onChange={(e) => setNm({ ...nm, vong_tua: e.target.value })} />
            </Field>
            <Field label="Tbb (doanh thu TB/bill)">
              <Input type="number" step="any" min={0} required value={nm.tbb} onChange={(e) => setNm({ ...nm, tbb: e.target.value })} />
            </Field>
            <Field label="Quà">
              <Input type="number" step="any" min={0} required value={nm.qua} onChange={(e) => setNm({ ...nm, qua: e.target.value })} />
            </Field>
            <div className="col-span-2">
              <Button variant="primary" type="submit" busy={busy === "create"} disabled={!app.store}>
                Tạo tháng
              </Button>
            </div>
          </form>
        </Panel>
      </div>

      {app.view && d.params && (
        <>
          <Panel
            className="mb-4"
            title={`Target ${monthLabel(d.params.month)}`}
            actions={
              <>
                {d.dirty && <Badge tone="warn">Chưa lưu</Badge>}
                <Button onClick={d.reset} disabled={!d.dirty}>
                  Hoàn tác
                </Button>
                <Button variant="primary" onClick={d.save} busy={d.saving} disabled={!d.dirty}>
                  Lưu cấu hình
                </Button>
              </>
            }
          >
            <div className="grid grid-cols-[repeat(3,180px)_1fr_1fr] items-end gap-4 p-4">
              <Field label="Vòng tua (B2)">
                <Input type="number" step="any" value={Number.isFinite(d.params.vong_tua) ? d.params.vong_tua : ""} onChange={(e) => setP("vong_tua", e.target.value)} />
              </Field>
              <Field label="Tbb (B3)">
                <Input type="number" step="any" value={Number.isFinite(d.params.tbb) ? d.params.tbb : ""} onChange={(e) => setP("tbb", e.target.value)} />
              </Field>
              <Field label="Quà (B4)">
                <Input type="number" step="any" value={Number.isFinite(d.params.qua) ? d.params.qua : ""} onChange={(e) => setP("qua", e.target.value)} />
              </Field>
              <Fact label="Target doanh thu tháng (B1)" value={d.preview ? money(d.preview.targets.revenue) : "–"} />
              <Fact label="Tổng bill tháng (C2)" value={d.preview ? num(d.preview.targets.bills, 2) : "–"} />
            </div>
          </Panel>
          <div className="grid grid-cols-[minmax(0,2fr)_minmax(0,1fr)] gap-4">
            <Panel title="Phân bổ theo ca" actions={<Button variant="ghost" onClick={() => go("shifts")}>Sơ đồ cây</Button>}>
              <ShiftTable shifts={d.shifts} onChange={d.setShifts} preview={d.preview} />
            </Panel>
            <Panel title="Kiểm tra">
              <Warnings items={d.dirty ? (d.preview?.warnings ?? []) : app.view.warnings} />
            </Panel>
          </div>
        </>
      )}
    </>
  );
}
