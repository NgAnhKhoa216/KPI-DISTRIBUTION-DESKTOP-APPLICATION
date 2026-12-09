import { useState } from "react";
import { AppProvider, useApp } from "./app-context";
import { api } from "./api";
import { Button, Input, Select, Spinner } from "./components/ui";
import { monthLabel } from "./format";
import Dashboard from "./pages/Dashboard";
import Employees from "./pages/Employees";
import Shifts from "./pages/Shifts";
import Monthly from "./pages/Monthly";
import DailyKpi from "./pages/DailyKpi";
import Review from "./pages/Review";
import ExportCenter from "./pages/ExportCenter";
import SettingsPage from "./pages/Settings";

export type PageId =
  | "dashboard"
  | "employees"
  | "shifts"
  | "monthly"
  | "daily"
  | "review"
  | "export"
  | "settings";

/** Steps 1-4 are the monthly routine, in order; the rest is looked at or changed when needed. */
const NAV: { id: PageId; label: string; step?: number; group: string }[] = [
  { id: "dashboard", label: "Tổng quan", group: "" },
  { id: "monthly", label: "Nhập dữ liệu tháng", step: 1, group: "Hằng tháng" },
  { id: "shifts", label: "Ca & sơ đồ cây", step: 2, group: "Hằng tháng" },
  { id: "daily", label: "Tạo & duyệt KPI", step: 3, group: "Hằng tháng" },
  { id: "export", label: "Xuất Excel", step: 4, group: "Hằng tháng" },
  { id: "review", label: "Xem KPI", group: "Tra cứu" },
  { id: "employees", label: "Nhân viên", group: "Tra cứu" },
  { id: "settings", label: "Cài đặt", group: "Tra cứu" },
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
      <nav
        className="flex w-60 shrink-0 flex-col bg-gradient-to-b from-night to-night-2 text-white/80"
        aria-label="Điều hướng chính"
      >
        <div className="flex items-center gap-3 px-5 pt-5 pb-5">
          <div
            className="flex h-9 w-9 items-center justify-center rounded-lg bg-act text-[15px] font-bold text-white"
            aria-hidden
          >
            K
          </div>
          <div>
            <div className="text-[15px] font-bold text-white">Chia KPI</div>
            <div className="text-[12px] text-white/60">
              KPI nhân viên theo ngày
            </div>
          </div>
        </div>
        {[...new Set(NAV.map((n) => n.group))].map((g) => (
          <div key={g} className="mb-2">
            {g && (
              <div className="px-5 pt-3 pb-1 text-[12px] font-medium text-white/45">
                {g}
              </div>
            )}
            {NAV.filter((n) => n.group === g).map((n) => (
              <button
                key={n.id}
                onClick={() => setPage(n.id)}
                aria-current={current === n.id ? "page" : undefined}
                className={`mx-2 flex w-[calc(100%-1rem)] items-center gap-2.5 rounded-lg px-3 py-2 text-left transition-colors ${
                  current === n.id
                    ? "bg-white/12 font-semibold text-white"
                    : "hover:bg-white/6"
                }`}
              >
                <span
                  className={`flex h-5 w-5 shrink-0 items-center justify-center rounded-full text-[11px] font-semibold ${n.step ? (current === n.id ? "bg-act text-white" : "bg-white/12 text-white/80") : ""}`}
                  aria-hidden
                >
                  {n.step ?? ""}
                </span>
                {n.label}
              </button>
            ))}
          </div>
        ))}
        <div className="mt-auto px-5 py-4 text-[11px] text-white/55">
          {app.connected
            ? "● Đã kết nối CSDL"
            : app.connected === false
              ? "○ Chưa kết nối CSDL"
              : "Đang kết nối…"}
        </div>
      </nav>

      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex h-14 shrink-0 items-center gap-3 border-b border-line bg-white px-6">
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
          <NewStore />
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
          {current === "export" && <ExportCenter go={setPage} />}
          {current === "settings" && <SettingsPage />}
        </main>
      </div>
    </div>
  );
}

/** "Chi nhánh…": edit the selected store (mã, tên), add a store, or delete the selected one. */
function NewStore() {
  const app = useApp();
  const [open, setOpen] = useState(false);
  const [f, setF] = useState({ code: "", name: "", rooms: "24" });
  const [cur, setCur] = useState({ code: "", name: "" });
  const [busy, setBusy] = useState(false);
  const toggle = () => {
    if (!open && app.store)
      setCur({ code: app.store.code, name: app.store.name });
    setOpen(!open);
  };
  async function rename() {
    const s = app.store;
    if (!s) return;
    setBusy(true);
    try {
      await api.updateStore(s.id, cur.code, cur.name);
      app.toast(
        `Đã lưu chi nhánh ${cur.name.trim()}. Tạo lại phiên bản KPI để file xuất dùng tên mới.`,
      );
      setOpen(false);
      await app.reload({ storeId: s.id });
    } catch (e) {
      app.fail(e);
    } finally {
      setBusy(false);
    }
  }
  async function removeStore() {
    const s = app.store;
    if (!s) return;
    const ok = await app.confirm({
      title: `Xoá chi nhánh ${s.name}?`,
      body: (
        <p>
          Xoá hẳn chi nhánh {s.name} ({s.code}) cùng toàn bộ nhân viên, các
          tháng và mọi phiên bản KPI, kể cả bản đã duyệt. Không hoàn tác được;
          nên Sao lưu trước ở màn hình Cài đặt.
        </p>
      ),
      ok: "Xoá chi nhánh",
      danger: true,
    });
    if (!ok) return;
    try {
      await api.deleteStore(s.id);
      app.toast(`Đã xoá chi nhánh ${s.name}.`);
      setOpen(false);
      await app.reload({});
    } catch (e) {
      app.fail(e);
    }
  }

  async function save() {
    setBusy(true);
    try {
      const id = await api.createStore(f.code, f.name, Number(f.rooms));
      app.toast(`Đã thêm chi nhánh ${f.name.trim()}.`);
      setOpen(false);
      setF({ code: "", name: "", rooms: "24" });
      await app.reload({ storeId: id });
    } catch (e) {
      app.fail(e);
    } finally {
      setBusy(false);
    }
  }
  return (
    <div className="relative">
      <Button variant="ghost" onClick={toggle} disabled={!app.connected}>
        Chi nhánh…
      </Button>
      {open && (
        <div className="absolute left-0 top-10 z-20 grid w-80 gap-3 rounded-xl border border-line bg-white p-3 shadow-lg">
          {app.store && (
            <form
              className="grid gap-2 border-b border-line pb-3"
              onSubmit={(e) => {
                e.preventDefault();
                void rename();
              }}
            >
              <div className="font-semibold">Sửa chi nhánh đang chọn</div>
              <label className="grid gap-1 text-muted">
                Mã chi nhánh (cột store_code)
                <Input
                  required
                  value={cur.code}
                  onChange={(e) => setCur({ ...cur, code: e.target.value })}
                />
              </label>
              <label className="grid gap-1 text-muted">
                Tên chi nhánh (cột store_name, VD ICOOL Dương Bá Trạc)
                <Input
                  required
                  value={cur.name}
                  onChange={(e) => setCur({ ...cur, name: e.target.value })}
                />
              </label>
              <Button
                variant="primary"
                type="submit"
                busy={busy}
                className="justify-self-start"
              >
                Lưu
              </Button>
            </form>
          )}
          <form
            className="grid gap-2"
            onSubmit={(e) => {
              e.preventDefault();
              void save();
            }}
          >
            <div className="font-semibold">Thêm chi nhánh</div>
            <Input
              required
              placeholder="Mã chi nhánh (VD 8)"
              value={f.code}
              onChange={(e) => setF({ ...f, code: e.target.value })}
            />
            <Input
              required
              placeholder="Tên chi nhánh"
              value={f.name}
              onChange={(e) => setF({ ...f, name: e.target.value })}
            />
            <label className="flex items-center gap-2 text-muted">
              Số phòng
              <Input
                required
                type="number"
                min={1}
                step={1}
                value={f.rooms}
                onChange={(e) => setF({ ...f, rooms: e.target.value })}
                className="w-24"
              />
            </label>
            <div className="flex gap-2">
              <Button variant="primary" type="submit" busy={busy}>
                Thêm
              </Button>
              <Button type="button" onClick={() => setOpen(false)}>
                Huỷ
              </Button>
            </div>
            {app.store && (
              <Button
                type="button"
                variant="ghost"
                className="justify-self-start text-bad"
                onClick={removeStore}
              >
                Xoá chi nhánh {app.store.name}…
              </Button>
            )}
          </form>
        </div>
      )}
    </div>
  );
}
