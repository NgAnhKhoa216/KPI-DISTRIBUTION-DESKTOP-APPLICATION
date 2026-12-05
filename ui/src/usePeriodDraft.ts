import { useEffect, useState } from "react";
import {
  api,
  type AllocationView,
  type MonthlyParams,
  type ShiftConfig,
  type Tree,
} from "./api";
import { useApp } from "./app-context";

/**
 * Unsaved edits of a period's B2:B4, shift table and tree. Each change is sent to the Rust engine
 * (`preview_allocation`) so the screen shows the impact before saving.
 */
export function usePeriodDraft() {
  const app = useApp();
  const v = app.view;
  const [params, setParams] = useState<MonthlyParams | null>(null);
  const [shifts, setShifts] = useState<ShiftConfig[]>([]);
  const [tree, setTree] = useState<Tree | null>(null);
  const [preview, setPreview] = useState<AllocationView | null>(null);
  const [dirty, setDirty] = useState(false);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!v) return;
    setParams(v.params);
    setShifts(v.shifts);
    setTree(v.tree);
    setPreview(v.allocation);
    setDirty(false);
  }, [v]);

  useEffect(() => {
    if (!dirty || !params || !tree) return;
    const t = setTimeout(() => {
      api
        .previewAllocation(params, shifts, tree)
        .then(setPreview)
        .catch(app.fail);
    }, 250);
    return () => clearTimeout(t);
  }, [dirty, params, shifts, tree, app.fail]);

  const touch =
    <T>(set: (x: T) => void) =>
    (x: T) => {
      set(x);
      setDirty(true);
    };

  async function save() {
    if (!v || !params || !tree) return;
    setSaving(true);
    try {
      await api.savePeriodSetup(v.period.id, params, shifts, tree);
      app.toast("Đã lưu cấu hình tháng.");
      await app.reload();
    } catch (e) {
      app.fail(e);
    } finally {
      setSaving(false);
    }
  }

  function reset() {
    if (!v) return;
    setParams(v.params);
    setShifts(v.shifts);
    setTree(v.tree);
    setPreview(v.allocation);
    setDirty(false);
  }

  return {
    params,
    shifts,
    tree,
    preview,
    dirty,
    saving,
    setParams: touch(setParams),
    setShifts: touch(setShifts),
    setTree: touch(setTree),
    save,
    reset,
  };
}
