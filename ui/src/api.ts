// Typed wrappers over the Rust commands (src-tauri/src/commands.rs).
// No calculations here: every number shown in the UI comes back from the Rust engine.
import { invoke } from "@tauri-apps/api/core";

export type Store = { id: number; code: string; name: string; rooms: number };
export type Role = { id: number; name: string };
export type EmployeeRow = {
  id: number;
  code: string;
  name: string;
  sale: string;
  role: string;
  active: boolean;
};
export type EmployeeInput = {
  code: string;
  name: string;
  sale: string;
  role: string;
};

export type MonthlyParams = {
  month: string;
  vong_tua: number;
  tbb: number;
  qua: number;
  rooms: number;
};
export type ShiftConfig = {
  code: string;
  headcount: number;
  pct: number;
  tbb: number | null;
};
export type TeamKind = "Morning" | "Evening" | "Night";
export type Slot = { shift: string; employee: string | null };
export type Team = {
  kind: TeamKind;
  name: string;
  leader: string | null;
  members: Slot[];
};
export type Tree = { manager: string | null; teams: Team[] };

/** Nhân viên nghỉ: from `start` to `end` the KPI of `from` is split evenly among `to`. */
export type LeaveTransfer = {
  from: string;
  to: string[];
  start: string;
  end: string;
};
export type Transfers = {
  rows: (LeaveTransfer & { id: number })[];
  deadline: string;
  locked: boolean;
};

/** Trưởng ca luân chuyển: from `start` the leader leaves; each member [code, new leader] joins that team. */
export type LeaderMove = {
  leader: string;
  start: string;
  members: [string, string][];
};

/** Thực đạt cuối tháng vs the month total of the KPI version (approved, else latest). */
export type ActualRow = {
  employee_id: number;
  code: string;
  name: string;
  role: string;
  target: KpiValues | null;
  /** KpiValues fields plus points_total (Tổng điểm). */
  actual: Partial<Record<keyof KpiValues | "points_total", number>>;
  /** Team leader: `actual` is the sum of their team, not typed in. */
  team_sum: boolean;
};
export type Actuals = { version: [number, string] | null; rows: ActualRow[] };

/** One person of the month-end result report, matched to an employee of the store. */
export type MonthResultRow = {
  code: string;
  sale: string;
  name: string;
  values: [keyof KpiValues | "points_total", number][];
  employee_id: number | null;
};
export type MonthResults = {
  store: string;
  /** "2026-11-01", from the report's Tháng column. */
  month: string | null;
  rows: MonthResultRow[];
};

export type PeriodRow = MonthlyParams & {
  id: number;
  store_id: number;
  revenue_target: number;
  monthly_bills: number;
};
export type ShiftResult = {
  code: string;
  total_pct: number;
  revenue_per_employee: number;
  revenue_total: number;
  tbb: number;
};
export type NodeAllocation = {
  position: "Manager" | "Leader" | "Member";
  team: number | null;
  shift: string | null;
  employee: string | null;
  dt_pct: number;
  revenue: number;
  bills: number;
  bill_pct: number | null;
};
export type Placement = { team: string; shift: string | null; leader: boolean };
export type AllocationView = {
  targets: { revenue: number; bills: number };
  shift_results: ShiftResult[];
  shift_totals: { headcount: number; pct: number; revenue: number };
  nodes: NodeAllocation[];
  allocations: { code: string; dt_pct: number; bill_pct: number }[];
  tree_total_pct: number;
  placements: Record<string, Placement>;
  warnings: string[];
};

export type DailyStoreTarget = { date: string } & Record<string, number>;
export type KpiValues = {
  bill_count: number;
  points_drink: number;
  points_combo: number;
  points_gift: number;
  points_food: number;
  qty_drink: number;
  qty_combo: number;
  qty_gift: number;
  qty_food: number;
};
export type ImportRow = {
  id: number;
  file_name: string;
  status: string;
  row_count: number;
  warnings: unknown[];
  imported_at: string;
};
export type CalculationRow = {
  id: number;
  version: number;
  status: "PREVIEW" | "APPROVED" | "SUPERSEDED";
  engine_version: string;
  warnings: unknown[];
  created_at: string;
  approved_at: string | null;
  row_count: number;
};
export type PeriodView = {
  period: PeriodRow;
  days_in_month: number;
  params: MonthlyParams;
  shifts: ShiftConfig[];
  tree: Tree;
  allocation: AllocationView;
  days: { target: DailyStoreTarget; kpi: KpiValues }[];
  employee_count: number;
  warnings: string[];
  imports: ImportRow[];
  calculations: CalculationRow[];
};
export type DailyEmployeeKpi = {
  target_date: string;
  store_code: string;
  store_name: string;
  employee_code: string;
  employee_name: string;
  employee_sale: string;
  employee_role_name: string;
  kpi: KpiValues;
  tree_rule_warning: string;
};
/** How one field of Taget ngay was found: "đã chọn" (by the user), "tên" (same name), "vị trí" (template column), "" (not found). */
export type ColumnMatch = {
  field: string;
  col: number | null;
  header: string;
  how: string;
};
export type DailyTargetsFile = {
  store_name: string | null;
  days: DailyStoreTarget[];
  issues: string[];
  columns: ColumnMatch[];
  headers: [number, string][];
};
export type DailyPreview = {
  file: DailyTargetsFile;
  warnings: string[];
  importable: boolean;
};
export type WorkbookPreview = {
  data: {
    store_code: string | null;
    store_name: string | null;
    params: MonthlyParams;
    shifts: ShiftConfig[];
    tree: Tree;
    employees: { code: string; name: string; sale: string; role: string }[];
    daily: DailyTargetsFile;
  };
  allocation: AllocationView;
  daily: DailyPreview;
};
export type ImportResult = {
  import_id: number;
  status: "OK" | "WARNING" | "FAILED";
  warnings: unknown[];
};
export type MonthImport = {
  store_id: number;
  period_id: number;
  created_period: boolean;
  employees: number;
  daily: ImportResult;
};
export type GenerateResult = {
  id: number;
  version: number;
  rows: number;
  warnings: string[];
};
export type Settings = {
  /** empty = built-in database */
  database_url: string;
  connected: boolean;
  error: string | null;
  data_dir: string;
  config_path: string;
  log_dir: string;
  backup_dir: string;
};
export type ExportKind = "template" | "employee" | "summary";

export const api = {
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (databaseUrl: string) =>
    invoke<void>("save_settings", { databaseUrl }),
  listStores: () => invoke<Store[]>("list_stores"),
  createStore: (code: string, name: string, rooms: number) =>
    invoke<number>("create_store", { code, name, rooms }),
  updateStore: (storeId: number, code: string, name: string) =>
    invoke<void>("update_store", { storeId, code, name }),
  listRoles: () => invoke<Role[]>("list_roles"),
  createRole: (name: string) => invoke<number>("create_role", { name }),
  listEmployees: (storeId: number) =>
    invoke<EmployeeRow[]>("list_employees", { storeId }),
  saveEmployee: (storeId: number, id: number | null, emp: EmployeeInput) =>
    invoke<number>("save_employee", { storeId, id, emp }),
  setEmployeeActive: (id: number, active: boolean) =>
    invoke<void>("set_employee_active", { id, active }),
  swapCodeSale: (storeId: number) =>
    invoke<number>("swap_code_sale", { storeId }),
  listPeriods: (storeId: number) =>
    invoke<PeriodRow[]>("list_periods", { storeId }),
  createPeriod: (storeId: number, params: MonthlyParams) =>
    invoke<number>("create_period", { storeId, params }),
  listTransfers: (periodId: number, month: string) =>
    invoke<Transfers>("list_transfers", { periodId, month }),
  addTransfer: (periodId: number, transfer: LeaveTransfer) =>
    invoke<number>("add_transfer", { periodId, transfer }),
  deleteTransfer: (id: number) => invoke<void>("delete_transfer", { id }),
  listMoves: (periodId: number) =>
    invoke<(LeaderMove & { id: number })[]>("list_moves", { periodId }),
  addMove: (periodId: number, moved: LeaderMove) =>
    invoke<number>("add_move", { periodId, moved }),
  deleteMove: (id: number) => invoke<void>("delete_move", { id }),
  deleteStore: (storeId: number) => invoke<void>("delete_store", { storeId }),
  deletePeriod: (periodId: number) =>
    invoke<void>("delete_period", { periodId }),
  deleteEmployee: (id: number) => invoke<void>("delete_employee", { id }),
  deleteRole: (id: number) => invoke<void>("delete_role", { id }),
  deleteCalculation: (id: number) => invoke<void>("delete_calculation", { id }),
  getActuals: (periodId: number) =>
    invoke<Actuals>("get_actuals", { periodId }),
  setActual: (
    periodId: number,
    employeeId: number,
    metric: keyof KpiValues | "points_total",
    value: number | null,
  ) => invoke<void>("set_actual", { periodId, employeeId, metric, value }),
  previewMonthResults: (periodId: number, path: string) =>
    invoke<MonthResults>("preview_month_results", { periodId, path }),
  importMonthResults: (periodId: number, path: string) =>
    invoke<number>("import_month_results", { periodId, path }),
  copyPeriodSetup: (fromPeriodId: number, toPeriodId: number) =>
    invoke<void>("copy_period_setup", { fromPeriodId, toPeriodId }),
  getPeriod: (storeId: number, periodId: number) =>
    invoke<PeriodView>("get_period", { storeId, periodId }),
  previewAllocation: (
    params: MonthlyParams,
    shifts: ShiftConfig[],
    tree: Tree,
  ) => invoke<AllocationView>("preview_allocation", { params, shifts, tree }),
  savePeriodSetup: (
    periodId: number,
    params: MonthlyParams,
    shifts: ShiftConfig[],
    tree: Tree,
  ) => invoke<void>("save_period_setup", { periodId, params, shifts, tree }),
  previewWorkbook: (path: string) =>
    invoke<WorkbookPreview>("preview_workbook", { path }),
  importWorkbook: (path: string) =>
    invoke<MonthImport>("import_workbook", { path }),
  previewDailyTargets: (path: string, month: string) =>
    invoke<DailyPreview>("preview_daily_targets", { path, month }),
  importDailyTargets: (periodId: number, path: string) =>
    invoke<ImportResult>("import_daily_targets", { periodId, path }),
  generateKpis: (periodId: number) =>
    invoke<GenerateResult>("generate_kpis", { periodId }),
  approveCalculation: (calcId: number, confirmReplace: boolean) =>
    invoke<void>("approve_calculation", { calcId, confirmReplace }),
  loadKpis: (calcId: number) =>
    invoke<DailyEmployeeKpi[]>("load_kpis", { calcId }),
  exportExcel: (
    calcId: number,
    kind: ExportKind,
    employeeCode: string | null,
    path: string,
  ) => invoke<number>("export_excel", { calcId, kind, employeeCode, path }),
  backupDb: (path: string) => invoke<void>("backup_db", { path }),
  restoreDb: (path: string) => invoke<void>("restore_db", { path }),
  setDailyColumn: (field: string, header: string | null) =>
    invoke<void>("set_daily_column", { field, header }),
};

/** The 9 output metrics, in the order of the output sheet (columns H..P). Short labels for the screen; the Excel export keeps the original headers. */
export const METRICS: {
  key: keyof KpiValues;
  label: string;
  group: "bill" | "points" | "qty";
}[] = [
  { key: "bill_count", label: "Số bill", group: "bill" },
  { key: "points_drink", label: "Điểm Bia/TU", group: "points" },
  { key: "points_combo", label: "Điểm Combo", group: "points" },
  { key: "points_gift", label: "Điểm Quà", group: "points" },
  { key: "points_food", label: "Điểm Thức ăn", group: "points" },
  { key: "qty_drink", label: "SL Bia/TU", group: "qty" },
  { key: "qty_combo", label: "SL Combo", group: "qty" },
  { key: "qty_gift", label: "SL Quà", group: "qty" },
  { key: "qty_food", label: "SL Thức ăn", group: "qty" },
];

export const TEAM_LABEL: Record<TeamKind, string> = {
  Morning: "Ca sáng",
  Evening: "Ca tối",
  Night: "Ca khuya",
};
export const teamLabel = (t: Team) => t.name.trim() || TEAM_LABEL[t.kind];
export const MANAGER_ROLE = "QUẢN LÝ";

/** Display only: the backend decides who is a manager; this mirrors it for row styling. */
export const isManagerRole = (r: string) =>
  r.normalize("NFC").trim().toUpperCase() === MANAGER_ROLE;

export const errorText = (e: unknown) =>
  typeof e === "string"
    ? e
    : e instanceof Error
      ? e.message
      : JSON.stringify(e);
