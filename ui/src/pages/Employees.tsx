import { useCallback, useEffect, useState } from "react";
import {
  api,
  isManagerRole,
  type EmployeeInput,
  type EmployeeRow,
  type Role,
} from "../api";
import { useApp } from "../app-context";
import { DataTable } from "../components/DataTable";
import {
  Badge,
  Button,
  Empty,
  Field,
  Input,
  PageHeader,
  Panel,
  Select,
} from "../components/ui";
import { pct } from "../format";

const blank: EmployeeInput = { code: "", name: "", sale: "", role: "PHỤC VỤ" };

export default function Employees() {
  const app = useApp();
  const [rows, setRows] = useState<EmployeeRow[]>([]);
  const [roles, setRoles] = useState<Role[]>([]);
  const [edit, setEdit] = useState<{
    id: number | null;
    v: EmployeeInput;
  } | null>(null);
  const [newRole, setNewRole] = useState("");
  const [busy, setBusy] = useState(false);
  const storeId = app.store?.id;

  const load = useCallback(async () => {
    if (!storeId) return;
    try {
      const [e, r] = await Promise.all([
        api.listEmployees(storeId),
        api.listRoles(),
      ]);
      setRows(e);
      setRoles(r);
    } catch (e) {
      app.fail(e);
    }
  }, [storeId, app.fail]);
  useEffect(() => void load(), [load]);

  if (!storeId) return <Empty title="Chưa chọn cửa hàng" />;
  const alloc = app.view?.allocation;

  async function save() {
    if (!edit || !storeId) return;
    setBusy(true);
    try {
      await api.saveEmployee(storeId, edit.id, edit.v);
      app.toast(edit.id ? "Đã lưu nhân viên." : "Đã thêm nhân viên.");
      setEdit(null);
      await load();
      await app.reload();
    } catch (e) {
      app.fail(e);
    } finally {
      setBusy(false);
    }
  }

  async function toggle(e: EmployeeRow) {
    if (
      e.active &&
      !(await app.confirm({
        title: "Ngừng hoạt động nhân viên?",
        body: (
          <p>
            {e.name} ({e.code}) sẽ không được tạo KPI ở các lần tạo sau. KPI đã
            duyệt không thay đổi.
          </p>
        ),
        ok: "Ngừng hoạt động",
        danger: true,
      }))
    )
      return;
    try {
      await api.setEmployeeActive(e.id, !e.active);
      app.toast(
        e.active
          ? "Đã ngừng hoạt động nhân viên."
          : "Đã kích hoạt lại nhân viên.",
      );
      await load();
      await app.reload();
    } catch (err) {
      app.fail(err);
    }
  }

  async function swap() {
    if (!storeId) return;
    const ok = await app.confirm({
      title: "Đổi chỗ Mã NV và Sale?",
      body: (
        <p>
          Mọi nhân viên của chi nhánh có Sale sẽ đổi: Mã NV thành Sale, Sale
          thành Mã NV (ví dụ Mã NV 0150, Sale phonght thành Mã NV phonght, Sale
          0150). Bấm lại lần nữa để đổi về. Sau đó vào bước 3 tạo lại và duyệt
          phiên bản KPI để file xuất dùng mã mới.
        </p>
      ),
      ok: "Đổi chỗ",
    });
    if (!ok) return;
    try {
      const n = await api.swapCodeSale(storeId);
      app.toast(`Đã đổi chỗ Mã NV và Sale của ${n} nhân viên.`);
      await load();
      await app.reload();
    } catch (err) {
      app.fail(err);
    }
  }

  async function remove(e: EmployeeRow) {
    const ok = await app.confirm({
      title: `Xoá ${e.name}?`,
      body: (
        <p>
          Xoá hẳn nhân viên {e.code}. Chỉ xoá được người chưa có trong sơ đồ cây
          hay KPI nào; nếu đã có, hãy bấm Ngừng.
        </p>
      ),
      ok: "Xoá",
      danger: true,
    });
    if (!ok) return;
    try {
      await api.deleteEmployee(e.id);
      app.toast("Đã xoá nhân viên.");
      await load();
    } catch (err) {
      app.fail(err);
    }
  }

  async function removeRole(id: number, name: string) {
    if (
      !(await app.confirm({
        title: `Xoá vai trò ${name}?`,
        body: <p>Chỉ xoá được vai trò chưa có nhân viên nào.</p>,
        ok: "Xoá",
        danger: true,
      }))
    )
      return;
    try {
      await api.deleteRole(id);
      await load();
    } catch (e) {
      app.fail(e);
    }
  }

  async function addRole() {
    try {
      await api.createRole(newRole);
      setNewRole("");
      app.toast("Đã thêm vai trò.");
      await load();
    } catch (e) {
      app.fail(e);
    }
  }

  return (
    <>
      <PageHeader
        title="Nhân viên"
        description="Mã nhân viên phải khớp tên trong sơ đồ cây (không phân biệt hoa thường). Vai trò QUẢN LÝ luôn nhận 100% target ngày."
        actions={
          <>
            <Button onClick={() => void swap()}>Đổi chỗ Mã NV ↔ Sale</Button>
            <Button
              variant="primary"
              onClick={() => setEdit({ id: null, v: blank })}
            >
              Thêm nhân viên
            </Button>
          </>
        }
      />
      <div className="grid grid-cols-[minmax(0,1fr)_240px] gap-4">
        <Panel>
          <DataTable
            rows={rows}
            rowKey={(r) => r.id}
            rowClass={(r) =>
              !r.active
                ? "text-muted"
                : isManagerRole(r.role)
                  ? "bg-gold-bg"
                  : ""
            }
            columns={[
              {
                key: "code",
                header: "Mã nhân viên",
                cell: (r) => r.code,
                text: (r) => r.code,
              },
              {
                key: "name",
                header: "Tên nhân viên",
                cell: (r) => r.name,
                text: (r) => r.name,
              },
              {
                key: "sale",
                header: "Sale",
                cell: (r) => r.sale,
                text: (r) => r.sale,
              },
              {
                key: "role",
                header: "Nhóm",
                cell: (r) => r.role,
                text: (r) => r.role,
              },
              {
                key: "place",
                header: "Vị trí trong cây",
                cell: (r) => {
                  const p = alloc?.placements[r.code.toLowerCase()];
                  return p ? (
                    `${p.team}${p.leader ? " · trưởng ca" : p.shift ? ` · ${p.shift}` : ""}`
                  ) : (
                    <span className="text-muted">Chưa xếp</span>
                  );
                },
              },
              {
                key: "dt",
                header: "%dt",
                numeric: true,
                cell: (r) =>
                  isManagerRole(r.role)
                    ? "100%"
                    : pct(
                        alloc?.allocations.find(
                          (a) => a.code === r.code.toLowerCase(),
                        )?.dt_pct,
                      ),
              },
              {
                key: "bill",
                header: "%bill",
                numeric: true,
                cell: (r) =>
                  isManagerRole(r.role)
                    ? "100%"
                    : pct(
                        alloc?.allocations.find(
                          (a) => a.code === r.code.toLowerCase(),
                        )?.bill_pct,
                      ),
              },
              {
                key: "st",
                header: "Trạng thái",
                cell: (r) =>
                  r.active ? (
                    <Badge tone="ok">Đang làm</Badge>
                  ) : (
                    <Badge>Ngừng</Badge>
                  ),
              },
              {
                key: "act",
                header: "",
                cell: (r) => (
                  <div className="flex justify-end gap-1">
                    <Button
                      variant="ghost"
                      onClick={() =>
                        setEdit({
                          id: r.id,
                          v: {
                            code: r.code,
                            name: r.name,
                            sale: r.sale,
                            role: r.role,
                          },
                        })
                      }
                    >
                      Sửa
                    </Button>
                    <Button variant="ghost" onClick={() => toggle(r)}>
                      {r.active ? "Ngừng" : "Kích hoạt"}
                    </Button>
                    <Button
                      variant="ghost"
                      className="text-bad"
                      onClick={() => remove(r)}
                    >
                      Xoá
                    </Button>
                  </div>
                ),
              },
            ]}
          />
        </Panel>

        <div className="flex flex-col gap-4">
          {edit && (
            <Panel title={edit.id ? "Sửa nhân viên" : "Thêm nhân viên"}>
              <form
                className="flex flex-col gap-3 p-4"
                onSubmit={(e) => {
                  e.preventDefault();
                  void save();
                }}
              >
                <Field label="Mã nhân viên">
                  <Input
                    required
                    value={edit.v.code}
                    onChange={(e) =>
                      setEdit({
                        ...edit,
                        v: { ...edit.v, code: e.target.value },
                      })
                    }
                  />
                </Field>
                <Field label="Tên nhân viên">
                  <Input
                    required
                    value={edit.v.name}
                    onChange={(e) =>
                      setEdit({
                        ...edit,
                        v: { ...edit.v, name: e.target.value },
                      })
                    }
                  />
                </Field>
                <Field label="Mã sale" hint="Giữ nguyên số 0 ở đầu, ví dụ 0150">
                  <Input
                    value={edit.v.sale}
                    onChange={(e) =>
                      setEdit({
                        ...edit,
                        v: { ...edit.v, sale: e.target.value },
                      })
                    }
                  />
                </Field>
                <Field label="Nhóm nhân viên">
                  <Select
                    value={edit.v.role}
                    onChange={(e) =>
                      setEdit({
                        ...edit,
                        v: { ...edit.v, role: e.target.value },
                      })
                    }
                  >
                    {roles.map((r) => (
                      <option key={r.id}>{r.name}</option>
                    ))}
                  </Select>
                </Field>
                <div className="flex gap-2">
                  <Button variant="primary" type="submit" busy={busy}>
                    Lưu
                  </Button>
                  <Button type="button" onClick={() => setEdit(null)}>
                    Huỷ
                  </Button>
                </div>
                <p className="text-[12px] text-muted">
                  Xếp ca và trưởng ca ở màn hình Ca & sơ đồ cây.
                </p>
              </form>
            </Panel>
          )}
          <Panel title="Vai trò">
            <ul className="divide-y divide-line">
              {roles.map((r) => (
                <li key={r.id} className="flex items-center gap-2 px-4 py-1.5">
                  {r.name}{" "}
                  {isManagerRole(r.name) && (
                    <Badge tone="gold">100% target</Badge>
                  )}
                  {!isManagerRole(r.name) && (
                    <Button
                      variant="ghost"
                      className="ml-auto text-bad"
                      onClick={() => removeRole(r.id, r.name)}
                      aria-label={`Xoá vai trò ${r.name}`}
                    >
                      Xoá
                    </Button>
                  )}
                </li>
              ))}
            </ul>
            <div className="flex gap-2 border-t border-line p-3">
              <Input
                placeholder="Vai trò mới"
                value={newRole}
                onChange={(e) => setNewRole(e.target.value)}
                className="flex-1"
              />
              <Button onClick={addRole} disabled={!newRole.trim()}>
                Thêm
              </Button>
            </div>
          </Panel>
        </div>
      </div>
    </>
  );
}
