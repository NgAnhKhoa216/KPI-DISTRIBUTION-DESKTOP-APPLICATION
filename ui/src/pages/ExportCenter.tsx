import { useEffect, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { api, type EmployeeRow, type ExportKind } from "../api";
import { useApp } from "../app-context";
import type { PageId } from "../App";
import { MonthResultsImport } from "../components/MonthResultsImport";
import {
  Button,
  Empty,
  Field,
  Loading,
  PageHeader,
  Panel,
  Select,
  STATUS,
} from "../components/ui";

const KINDS: { kind: ExportKind; title: string; text: string; file: string }[] =
  [
    {
      kind: "template",
      title: "File import KPI nhân viên",
      text: "Đúng mẫu sheet KPI target nhân viên ngày: tiêu đề, dòng mã cột, mỗi nhân viên mỗi ngày một dòng.",
      file: "KPI target nhan vien ngay",
    },
    {
      kind: "summary",
      title: "Tổng hợp tháng",
      text: "Mỗi nhân viên một dòng: tổng 9 chỉ số trong tháng và số ngày.",
      file: "Tong hop KPI thang",
    },
    {
      kind: "employee",
      title: "KPI một nhân viên",
      text: "Cùng mẫu file import, chỉ gồm các ngày của nhân viên được chọn.",
      file: "KPI nhan vien",
    },
  ];

export default function ExportCenter({ go }: { go: (p: PageId) => void }) {
  const app = useApp();
  const v = app.view;
  const calcs = v?.calculations ?? [];
  const [calcId, setCalcId] = useState<number | null>(null);
  const [emp, setEmp] = useState("");
  const [emps, setEmps] = useState<EmployeeRow[]>([]);
  const [busy, setBusy] = useState<ExportKind | null>(null);
  const chosen =
    calcs.find((c) => c.id === calcId) ??
    calcs.find((c) => c.status === "APPROVED") ??
    calcs[0];

  useEffect(() => {
    if (app.store)
      api.listEmployees(app.store.id).then(setEmps).catch(app.fail);
  }, [app.store, app.fail]);

  if (!v)
    return app.loadingView ? <Loading /> : <Empty title="Chưa có kỳ KPI" />;
  const importer = <MonthResultsImport onDone={() => go("dashboard")} />;
  if (!chosen)
    return (
      <>
        <Empty title="Chưa có KPI để xuất">
          Tạo KPI ở bước 3 "Tạo &amp; duyệt KPI".
        </Empty>
        {importer}
      </>
    );

  async function run(kind: ExportKind, base: string) {
    const ym = v!.params.month.slice(0, 7);
    const path = await save({
      defaultPath: `${base} ${ym}${kind === "employee" ? ` ${emp}` : ""}.xlsx`,
      filters: [{ name: "Excel", extensions: ["xlsx"] }],
    });
    if (!path) return;
    setBusy(kind);
    try {
      const n = await api.exportExcel(
        chosen!.id,
        kind,
        kind === "employee" ? emp : null,
        path,
      );
      app.toast(`Đã xuất ${n} dòng ra ${path}`);
    } catch (e) {
      app.fail(e);
    } finally {
      setBusy(null);
    }
  }

  return (
    <>
      <PageHeader
        title="Xuất Excel"
        description="File xuất là file mới; ứng dụng không bao giờ ghi đè workbook gốc đã import."
      />
      <Panel className="mb-4">
        <div className="flex items-end gap-4 p-4">
          <Field label="Phiên bản KPI">
            <Select
              value={chosen.id}
              onChange={(e) => setCalcId(Number(e.target.value))}
              className="w-72"
            >
              {calcs.map((c) => (
                <option key={c.id} value={c.id}>
                  #{c.version} · {STATUS[c.status].label} · {c.row_count} dòng
                </option>
              ))}
            </Select>
          </Field>
          {chosen.status !== "APPROVED" && (
            <p className="pb-1.5 text-warn">Phiên bản này chưa được duyệt.</p>
          )}
        </div>
      </Panel>
      <div className="grid grid-cols-3 gap-4">
        {KINDS.map((k) => (
          <Panel key={k.kind} title={k.title}>
            <div className="flex flex-col gap-3 p-4">
              <p className="text-muted">{k.text}</p>
              {k.kind === "employee" && (
                <Select
                  aria-label="Nhân viên"
                  value={emp}
                  onChange={(e) => setEmp(e.target.value)}
                >
                  <option value="">Chọn nhân viên…</option>
                  {emps.map((e) => (
                    <option key={e.id} value={e.code}>
                      {e.code} · {e.name}
                    </option>
                  ))}
                </Select>
              )}
              <div>
                <Button
                  variant="primary"
                  onClick={() => run(k.kind, k.file)}
                  busy={busy === k.kind}
                  disabled={k.kind === "employee" && !emp}
                >
                  Xuất file…
                </Button>
              </div>
            </div>
          </Panel>
        ))}
      </div>
      {importer}
    </>
  );
}
