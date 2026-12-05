import { useMemo, useState, type ReactNode } from "react";
import { Button, Input } from "./ui";

export type Column<T> = {
  key: string;
  header: ReactNode;
  cell: (row: T) => ReactNode;
  /** Text used by the search box. */
  text?: (row: T) => string;
  numeric?: boolean;
  className?: string;
};

/** Dense table with search and pagination. Filtering only hides rows; it never changes values. */
export function DataTable<T>({
  rows,
  columns,
  rowKey,
  pageSize = 50,
  search = true,
  rowClass,
  toolbar,
  empty = "Không có dữ liệu.",
}: {
  rows: T[];
  columns: Column<T>[];
  rowKey: (row: T) => string | number;
  pageSize?: number;
  search?: boolean;
  rowClass?: (row: T) => string;
  toolbar?: ReactNode;
  empty?: string;
}) {
  const [q, setQ] = useState("");
  const [page, setPage] = useState(0);
  const filtered = useMemo(() => {
    const needle = q.trim().toLowerCase();
    if (!needle) return rows;
    return rows.filter((r) =>
      columns.some((c) => c.text?.(r).toLowerCase().includes(needle)),
    );
  }, [rows, columns, q]);
  const pages = Math.max(1, Math.ceil(filtered.length / pageSize));
  const p = Math.min(page, pages - 1);
  const view = filtered.slice(p * pageSize, (p + 1) * pageSize);

  return (
    <div>
      {(search || toolbar) && (
        <div className="flex flex-wrap items-center gap-2 border-b border-line px-4 py-2">
          {search && (
            <Input
              type="search"
              placeholder="Tìm kiếm…"
              aria-label="Tìm kiếm"
              value={q}
              onChange={(e) => {
                setQ(e.target.value);
                setPage(0);
              }}
              className="w-64"
            />
          )}
          {toolbar}
        </div>
      )}
      <div className="overflow-auto">
        <table className="w-full border-collapse">
          <thead className="sticky top-0 bg-paper">
            <tr>
              {columns.map((c) => (
                <th
                  key={c.key}
                  className={`border-b border-line px-3 py-2 text-[12px] font-semibold text-ink-soft ${c.numeric ? "text-right" : "text-left"} ${c.className ?? ""}`}
                >
                  {c.header}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {view.map((r) => (
              <tr
                key={rowKey(r)}
                className={`border-b border-line/70 hover:bg-act/[0.03] ${rowClass?.(r) ?? ""}`}
              >
                {columns.map((c) => (
                  <td
                    key={c.key}
                    className={`whitespace-nowrap px-3 py-1.5 ${c.numeric ? "num" : ""} ${c.className ?? ""}`}
                  >
                    {c.cell(r)}
                  </td>
                ))}
              </tr>
            ))}
            {!view.length && (
              <tr>
                <td colSpan={columns.length} className="px-4 py-6 text-muted">
                  {empty}
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
      <div className="flex items-center justify-between px-4 py-2 text-muted">
        <span>
          {filtered.length} dòng
          {filtered.length !== rows.length && ` (lọc từ ${rows.length})`}
        </span>
        {pages > 1 && (
          <div className="flex items-center gap-2">
            <Button
              onClick={() => setPage(p - 1)}
              disabled={p === 0}
              aria-label="Trang trước"
            >
              ‹
            </Button>
            <span>
              Trang {p + 1}/{pages}
            </span>
            <Button
              onClick={() => setPage(p + 1)}
              disabled={p >= pages - 1}
              aria-label="Trang sau"
            >
              ›
            </Button>
          </div>
        )}
      </div>
    </div>
  );
}
