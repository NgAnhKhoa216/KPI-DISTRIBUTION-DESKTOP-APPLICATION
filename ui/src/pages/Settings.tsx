import { useEffect, useState } from "react";
import { open, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { api, type Settings } from "../api";
import { useApp } from "../app-context";
import { Button, Field, Input, PageHeader, Panel } from "../components/ui";

export default function SettingsPage() {
  const app = useApp();
  const [s, setS] = useState<Settings | null>(null);
  const [url, setUrl] = useState("");
  const [external, setExternal] = useState(false);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    api
      .getSettings()
      .then((x) => {
        setS(x);
        setExternal(x.database_url !== "");
        setUrl(x.database_url || "postgres://kpi:kpi@localhost:5432/kpi");
      })
      .catch(app.fail);
  }, [app.fail]);

  async function save() {
    setBusy(true);
    try {
      await api.saveSettings(external ? url.trim() : "");
      app.setConnected(true);
      app.toast("Đã kết nối và cập nhật cấu trúc cơ sở dữ liệu.");
      await app.reload();
      setS(await api.getSettings());
    } catch (e) {
      app.fail(e);
    } finally {
      setBusy(false);
    }
  }

  const BACKUP_FILTER = [{ name: "Sao lưu Chia KPI", extensions: ["json"] }];

  async function backup() {
    const today = new Date().toISOString().slice(0, 10);
    const path = await saveDialog({
      defaultPath: `chia-kpi-backup-${today}.json`,
      filters: BACKUP_FILTER,
    });
    if (!path) return;
    setBusy(true);
    try {
      await api.backupDb(path);
      app.toast(`Đã sao lưu toàn bộ dữ liệu vào ${path}`);
    } catch (e) {
      app.fail(e);
    } finally {
      setBusy(false);
    }
  }

  async function restore() {
    const path = await open({
      multiple: false,
      filters: BACKUP_FILTER,
      defaultPath: s?.backup_dir,
    });
    if (!path) return;
    const ok = await app.confirm({
      title: "Khôi phục từ bản sao lưu?",
      body: (
        <p>
          Toàn bộ dữ liệu hiện tại (cửa hàng, nhân viên, các tháng, KPI đã
          duyệt) sẽ bị thay bằng nội dung file {path}. Nên sao lưu dữ liệu hiện
          tại trước. Nếu file không hợp lệ, dữ liệu hiện tại được giữ nguyên.
        </p>
      ),
      ok: "Khôi phục",
      danger: true,
    });
    if (!ok) return;
    setBusy(true);
    try {
      await api.restoreDb(path);
      app.toast("Đã khôi phục dữ liệu.");
      await app.reload();
    } catch (e) {
      app.fail(e);
    } finally {
      setBusy(false);
    }
  }

  return (
    <>
      <PageHeader
        title="Cài đặt"
        description="Cơ sở dữ liệu của ứng dụng. Cấu trúc dữ liệu được cập nhật tự động mỗi lần kết nối."
      />
      <Panel title="Cơ sở dữ liệu" className="max-w-2xl">
        <div className="flex flex-col gap-4 p-4">
          <label className="flex items-start gap-2">
            <input
              type="radio"
              name="db"
              checked={!external}
              onChange={() => setExternal(false)}
              className="mt-1"
            />
            <span>
              <b>CSDL tích hợp</b> (mặc định): PostgreSQL chạy kèm ứng dụng trên
              máy này, không cần cài đặt gì.
              {s && (
                <span className="block text-[12px] text-muted">
                  Dữ liệu lưu tại {s.data_dir}\pgdata
                </span>
              )}
            </span>
          </label>
          <label className="flex items-start gap-2">
            <input
              type="radio"
              name="db"
              checked={external}
              onChange={() => setExternal(true)}
              className="mt-1"
            />
            <span>
              <b>PostgreSQL riêng</b>: dùng chung một máy chủ CSDL cho nhiều
              máy.
            </span>
          </label>
          {external && (
            <Field
              label="Chuỗi kết nối PostgreSQL"
              hint="Dạng postgres://người_dùng:mật_khẩu@máy_chủ:5432/tên_csdl"
            >
              <Input
                value={url}
                onChange={(e) => setUrl(e.target.value)}
                spellCheck={false}
                className="font-mono"
              />
            </Field>
          )}
          <div className="flex items-center gap-3">
            <Button
              variant="primary"
              onClick={save}
              busy={busy}
              disabled={external && !url.trim()}
            >
              Kết nối và lưu
            </Button>
            <span className={app.connected ? "text-ok" : "text-muted"}>
              {app.connected ? "Đang kết nối" : "Chưa kết nối"}
            </span>
          </div>
          {s?.error && <p className="text-bad">{s.error}</p>}
          {s && (
            <p className="text-[12px] text-muted">
              File cấu hình: {s.config_path}
            </p>
          )}
        </div>
      </Panel>
      <Panel title="Sao lưu và khôi phục" className="mt-4 max-w-2xl">
        <div className="flex flex-col gap-3 p-4">
          <p className="text-muted">
            Sao lưu toàn bộ dữ liệu ra một file .json. Khôi phục thay toàn bộ dữ
            liệu hiện tại bằng file đó.
          </p>
          <p className="rounded bg-ok/10 px-3 py-2 text-[13px] text-ok">
            Tự động sao lưu mỗi lần mở và đóng ứng dụng (giữ 30 bản mới nhất)
            vào thư mục Documents, nằm ngoài thư mục cài đặt nên cập nhật hay
            cài lại ứng dụng đều không mất. Nếu sau khi cài lại dữ liệu trống,
            ứng dụng tự nạp lại bản sao lưu mới nhất.
            {s && <span className="mt-1 block break-all">{s.backup_dir}</span>}
          </p>
          <div className="flex items-center gap-3">
            <Button onClick={backup} busy={busy} disabled={!app.connected}>
              Sao lưu…
            </Button>
            <Button onClick={restore} busy={busy} disabled={!app.connected}>
              Khôi phục…
            </Button>
          </div>
          {s && (
            <p className="text-[12px] text-muted">Nhật ký (log): {s.log_dir}</p>
          )}
        </div>
      </Panel>
    </>
  );
}
