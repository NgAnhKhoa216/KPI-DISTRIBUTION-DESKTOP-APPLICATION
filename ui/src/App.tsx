import { useState } from "react";
import { AppProvider, useApp } from "./app-context";
import { Select, Spinner } from "./components/ui";
import { monthLabel } from "./format";
import Dashboard from "./pages/Dashboard";
import Employees from "./pages/Employees";
import Shifts from "./pages/Shifts";
import Monthly from "./pages/Monthly";
import DailyKpi from "./pages/DailyKpi";
import Review from "./pages/Review";
import ExportCenter from "./pages/ExportCenter";
import SettingsPage from "./pages/Settings";

export type PageId = "dashboard" | "employees" | "shifts" | "monthly" | "daily" | "review" | "export" | "settings";

const NAV: { id: PageId; label: string; group: string }[] = [
  { id: "dashboard", label: "Tổng quan", group: "Theo dõi" },
  { id: "monthly", label: "Cấu hình tháng", group: "Thiết lập" },
  { id: "employees", label: "Nhân viên", group: "Thiết lập" },
  { id: "shifts", label: "Ca & sơ đồ cây", group: "Thiết lập" },
  { id: "daily", label: "Tạo KPI ngày", group: "KPI" },
  { id: "review", label: "Xem KPI", group: "KPI" },
  { id: "export", label: "Xuất Excel", group: "KPI" },
  { id: "settings", label: "Cài đặt", group: "Hệ thống" },
];

export default function App() {
  return (
    <AppProvider>
      <Shell />
    </AppProvider>
  );
}

function Shell() {
  const app = useApp();
  const [page, setPage] = useState<PageId>("dashboard");
  const current = app.connected === false ? "settings" : page;

  return (
    <div className="flex h-full">
      <nav className="flex w-56 shrink-0 flex-col bg-ink text-white/85" aria-label="Điều hướng chính">
        <div className="px-5 pt-5 pb-4">
          <div className="text-[15px] font-semibold text-white">Chia KPI</div>
          <div className="text-[12px] text-white/60">KPI nhân viên theo ngày</div>
        </div>
        {[...new Set(NAV.map((n) => n.group))].map((g) => (
          <div key={g} className="mb-2">
            <div className="px-5 py-1 text-[11px] text-white/45">{g}</div>
            {NAV.filter((n) => n.group === g).map((n) => (
              <button
                key={n.id}
                onClick={() => setPage(n.id)}
                aria-current={current === n.id ? "page" : undefined}
                className={`block w-full border-l-[3px] px-5 py-1.5 text-left ${
                  current === n.id ? "border-gold bg-white/10 font-semibold text-white" : "border-transparent hover:bg-white/5"
                }`}
              >
                {n.label}
              </button>
            ))}
          </div>
        ))}
        <div className="mt-auto px-5 py-4 text-[11px] text-white/55">
          {app.connected ? "● Đã kết nối CSDL" : app.connected === false ? "○ Chưa kết nối CSDL" : "Đang kết nối…"}
        </div>
      </nav>

      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex h-12 shrink-0 items-center gap-3 border-b border-line bg-white px-6">
          <span className="text-muted">Cửa hàng</span>
          <Select
            aria-label="Chọn cửa hàng"
            value={app.store?.id ?? ""}
            onChange={(e) => app.setStoreId(Number(e.target.value))}
            disabled={!app.stores.length}
            className="w-64"
          >
            {!app.stores.length && <option value="">Chưa có cửa hàng</option>}
            {app.stores.map((s) => (
              <option key={s.id} value={s.id}>
                {s.name} ({s.code})
              </option>
            ))}
          </Select>
          <span className="ml-3 text-muted">Kỳ KPI</span>
          <Select
            aria-label="Chọn tháng"
            value={app.period?.id ?? ""}
            onChange={(e) => app.setPeriodId(Number(e.target.value))}
            disabled={!app.periods.length}
            className="w-40"
          >
            {!app.periods.length && <option value="">Chưa có tháng</option>}
            {app.periods.map((p) => (
              <option key={p.id} value={p.id}>
                {monthLabel(p.month)}
              </option>
            ))}
          </Select>
          {app.loadingView && <Spinner small />}
        </header>
        <main className="min-h-0 flex-1 overflow-auto px-6 py-5">
          {current === "dashboard" && <Dashboard go={setPage} />}
          {current === "employees" && <Employees />}
          {current === "shifts" && <Shifts />}
          {current === "monthly" && <Monthly go={setPage} />}
          {current === "daily" && <DailyKpi go={setPage} />}
          {current === "review" && <Review />}
          {current === "export" && <ExportCenter />}
          {current === "settings" && <SettingsPage />}
        </main>
      </div>
    </div>
  );
}
