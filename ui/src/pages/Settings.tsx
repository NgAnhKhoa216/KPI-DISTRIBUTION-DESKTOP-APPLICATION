import { useEffect, useState } from "react";
import { api, type Settings } from "../api";
import { useApp } from "../app-context";
import { Button, Field, Input, PageHeader, Panel } from "../components/ui";

export default function SettingsPage() {
  const app = useApp();
  const [s, setS] = useState<Settings | null>(null);
  const [url, setUrl] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    api
      .getSettings()
      .then((x) => {
        setS(x);
        setUrl(x.database_url || "postgres://kpi:kpi@localhost:5432/kpi");
      })
      .catch(app.fail);
  }, [app.fail]);

  async function save() {
    setBusy(true);
    try {
      await api.saveSettings(url.trim());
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

  return (
    <>
      <PageHeader title="Cài đặt" description="Kết nối PostgreSQL. Cấu trúc dữ liệu được cập nhật tự động mỗi lần kết nối." />
      <Panel title="Cơ sở dữ liệu" className="max-w-2xl">
        <div className="flex flex-col gap-4 p-4">
          <Field label="Chuỗi kết nối PostgreSQL" hint="Dạng postgres://người_dùng:mật_khẩu@máy_chủ:5432/tên_csdl">
            <Input value={url} onChange={(e) => setUrl(e.target.value)} spellCheck={false} className="font-mono" />
          </Field>
          <div className="flex items-center gap-3">
            <Button variant="primary" onClick={save} busy={busy} disabled={!url.trim()}>
              Kết nối và lưu
            </Button>
            <span className={app.connected ? "text-ok" : "text-muted"}>{app.connected ? "Đang kết nối" : "Chưa kết nối"}</span>
          </div>
          {s && <p className="text-[12px] text-muted">File cấu hình: {s.config_path}</p>}
        </div>
      </Panel>
    </>
  );
}
