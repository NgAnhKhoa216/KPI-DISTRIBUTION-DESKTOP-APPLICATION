import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import {
  api,
  errorText,
  type PeriodRow,
  type PeriodView,
  type Store,
} from "./api";
import { Button } from "./components/ui";

type Toast = { id: number; tone: "ok" | "bad"; text: string };
type Confirm = {
  title: string;
  body: ReactNode;
  ok: string;
  danger?: boolean;
  resolve: (v: boolean) => void;
};

type Ctx = {
  connected: boolean | null;
  setConnected: (v: boolean) => void;
  stores: Store[];
  store: Store | null;
  setStoreId: (id: number) => void;
  periods: PeriodRow[];
  period: PeriodRow | null;
  setPeriodId: (id: number) => void;
  /** Full period data from Rust (allocation, targets, warnings, history). */
  view: PeriodView | null;
  loadingView: boolean;
  reload: (select?: { storeId?: number; periodId?: number }) => Promise<void>;
  toast: (text: string, tone?: "ok" | "bad") => void;
  fail: (e: unknown) => void;
  confirm: (c: Omit<Confirm, "resolve">) => Promise<boolean>;
};

const AppCtx = createContext<Ctx | null>(null);
export const useApp = () => useContext(AppCtx)!;

export function AppProvider({ children }: { children: ReactNode }) {
  const [connected, setConnected] = useState<boolean | null>(null);
  const [stores, setStores] = useState<Store[]>([]);
  const [storeId, setStoreIdState] = useState<number | null>(
    () => Number(localStorage.getItem("storeId")) || null,
  );
  const [periods, setPeriods] = useState<PeriodRow[]>([]);
  const [periodId, setPeriodIdState] = useState<number | null>(
    () => Number(localStorage.getItem("periodId")) || null,
  );
  const [view, setView] = useState<PeriodView | null>(null);
  const [loadingView, setLoadingView] = useState(false);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [dialog, setDialog] = useState<Confirm | null>(null);
  const seq = useRef(0);

  const toast = useCallback((text: string, tone: "ok" | "bad" = "ok") => {
    const id = ++seq.current;
    setToasts((t) => [...t, { id, tone, text }]);
    setTimeout(
      () => setToasts((t) => t.filter((x) => x.id !== id)),
      tone === "bad" ? 9000 : 4000,
    );
  }, []);
  const fail = useCallback((e: unknown) => toast(errorText(e), "bad"), [toast]);
  const confirm = useCallback(
    (c: Omit<Confirm, "resolve">) =>
      new Promise<boolean>((resolve) => setDialog({ ...c, resolve })),
    [],
  );

  const reload = useCallback(
    async (select?: { storeId?: number; periodId?: number }) => {
      try {
        const s = await api.listStores();
        setStores(s);
        const sid =
          select?.storeId ??
          (s.some((x) => x.id === storeId) ? storeId : (s[0]?.id ?? null));
        setStoreIdState(sid);
        if (sid === null) {
          setPeriods([]);
          setView(null);
          return;
        }
        const ps = await api.listPeriods(sid);
        setPeriods(ps);
        const pid =
          select?.periodId ??
          (ps.some((x) => x.id === periodId) ? periodId : (ps[0]?.id ?? null));
        setPeriodIdState(pid);
        if (pid === null) {
          setView(null);
          return;
        }
        setLoadingView(true);
        setView(await api.getPeriod(sid, pid));
      } catch (e) {
        fail(e);
      } finally {
        setLoadingView(false);
      }
    },
    [storeId, periodId, fail],
  );

  useEffect(() => {
    api
      .getSettings()
      .then((s) => setConnected(s.connected))
      .catch(() => setConnected(false));
  }, []);
  useEffect(() => {
    if (connected) void reload();
    // reload only when the connection changes; selection changes call reload themselves
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [connected]);
  useEffect(() => {
    if (storeId) localStorage.setItem("storeId", String(storeId));
    if (periodId) localStorage.setItem("periodId", String(periodId));
  }, [storeId, periodId]);

  const value: Ctx = {
    connected,
    setConnected,
    stores,
    store: stores.find((s) => s.id === storeId) ?? null,
    setStoreId: (id) => void reload({ storeId: id }),
    periods,
    period: periods.find((p) => p.id === periodId) ?? null,
    setPeriodId: (id) => void reload({ periodId: id }),
    view,
    loadingView,
    reload,
    toast,
    fail,
    confirm,
  };

  return (
    <AppCtx.Provider value={value}>
      {children}
      <div
        className="pointer-events-none fixed right-4 bottom-4 z-50 flex w-96 flex-col gap-2"
        aria-live="polite"
      >
        {toasts.map((t) => (
          <div
            key={t.id}
            role={t.tone === "bad" ? "alert" : "status"}
            className={`pointer-events-auto rounded border-l-4 bg-white px-4 py-3 shadow-lg ${t.tone === "bad" ? "border-bad" : "border-ok"}`}
          >
            <div className="font-semibold">
              {t.tone === "bad" ? "Lỗi" : "Hoàn tất"}
            </div>
            <div className="mt-0.5 text-muted">{t.text}</div>
          </div>
        ))}
      </div>
      {dialog && (
        <div
          className="fixed inset-0 z-40 flex items-center justify-center bg-ink/30"
          role="dialog"
          aria-modal="true"
          aria-labelledby="dlg-title"
        >
          <div className="w-[480px] rounded-xl border border-line bg-white shadow-xl">
            <h2
              id="dlg-title"
              className="border-b border-line px-5 py-3 text-[15px] font-semibold"
            >
              {dialog.title}
            </h2>
            <div className="px-5 py-4">{dialog.body}</div>
            <div className="flex justify-end gap-2 border-t border-line bg-paper px-5 py-3">
              <Button
                onClick={() => {
                  dialog.resolve(false);
                  setDialog(null);
                }}
              >
                Huỷ
              </Button>
              <Button
                autoFocus
                variant={dialog.danger ? "danger" : "primary"}
                onClick={() => {
                  dialog.resolve(true);
                  setDialog(null);
                }}
              >
                {dialog.ok}
              </Button>
            </div>
          </div>
        </div>
      )}
    </AppCtx.Provider>
  );
}
