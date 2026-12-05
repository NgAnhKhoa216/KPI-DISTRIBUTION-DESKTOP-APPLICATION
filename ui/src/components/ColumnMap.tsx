import { useState } from "react";
import { api, type DailyTargetsFile } from "../api";
import { useApp } from "../app-context";
import { Badge, Select } from "./ui";

const letter = (c: number) => {
  let s = "";
  for (let n = c + 1; n > 0; n = Math.floor((n - 1) / 26))
    s = String.fromCharCode(65 + ((n - 1) % 26)) + s;
  return s;
};

/**
 * Which column of the file holds each field of Taget ngay. Columns are found by name (case, accents
 * and abbreviations like "SL" ignored), else by their position in the original template. The user can
 * pick another column; the choice is remembered for later files. `onChange` re-reads the file.
 */
export function ColumnMap({
  file,
  onChange,
}: {
  file: DailyTargetsFile;
  onChange: () => void;
}) {
  const app = useApp();
  const [all, setAll] = useState(false);
  const unsure = file.columns.filter((m) => m.how !== "tên");
  const rows = all ? file.columns : unsure;

  async function pick(field: string, value: string) {
    try {
      await api.setDailyColumn(field, value === "" ? null : value);
      onChange();
    } catch (e) {
      app.fail(e);
    }
  }

  return (
    <div className="border-t border-line px-4 py-3">
      <div className="flex items-center gap-3">
        <b>Ghép cột Taget ngay</b>
        <span className="text-muted">
          {file.columns.length - unsure.length}/{file.columns.length} cột khớp
          theo tên
          {unsure.length > 0 &&
            ", còn lại theo vị trí hoặc do bạn chọn: kiểm tra bên dưới"}
        </span>
        <button
          className="ml-auto text-act hover:underline"
          onClick={() => setAll(!all)}
        >
          {all ? "Chỉ cột cần kiểm tra" : "Xem tất cả cột"}
        </button>
      </div>
      {rows.length > 0 && (
        <table className="mt-2 w-full">
          <tbody>
            {rows.map((m) => (
              <tr key={m.field} className="border-t border-line/60">
                <td className="w-1/3 py-1.5 pr-3">{m.field}</td>
                <td className="py-1.5 pr-3">
                  <Select
                    aria-label={`Cột cho ${m.field}`}
                    value={m.col === null ? "" : m.header}
                    onChange={(e) => void pick(m.field, e.target.value)}
                    className="w-72"
                  >
                    <option value="">
                      {m.col === null ? "Chọn cột…" : "Tự động"}
                    </option>
                    {file.headers.map(([c, h]) => (
                      <option key={c} value={h}>
                        {letter(c)} · {h}
                      </option>
                    ))}
                  </Select>
                </td>
                <td className="w-28 py-1.5">
                  {m.how === "tên" && <Badge tone="ok">theo tên</Badge>}
                  {m.how === "vị trí" && <Badge tone="warn">theo vị trí</Badge>}
                  {m.how === "đã chọn" && <Badge tone="ok">bạn đã chọn</Badge>}
                  {m.how === "" && <Badge tone="bad">chưa có</Badge>}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}
