// Display formatting only (vi-VN separators). Values themselves come from Rust unchanged.
const nf = (d: number) =>
  new Intl.NumberFormat("vi-VN", {
    maximumFractionDigits: d,
    minimumFractionDigits: 0,
  });
const cache = new Map<number, Intl.NumberFormat>();
export function num(v: number | null | undefined, digits = 2): string {
  if (v === null || v === undefined || Number.isNaN(v)) return "–";
  if (!cache.has(digits)) cache.set(digits, nf(digits));
  return cache.get(digits)!.format(v);
}
export const money = (v: number) => num(v, 0) + " đ";
export const pct = (v: number | null | undefined, digits = 4) =>
  v === null || v === undefined ? "–" : num(v * 100, digits) + "%";
export const monthLabel = (iso: string) => {
  const [y, m] = iso.split("-");
  return `Tháng ${Number(m)}/${y}`;
};
export const dateLabel = (iso: string) => {
  const [y, m, d] = iso.split("-");
  return `${d}/${m}/${y}`;
};
export const dateTime = (iso: string) => new Date(iso).toLocaleString("vi-VN");
