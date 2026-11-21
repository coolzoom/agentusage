import { useEffect, useRef, useState } from "react";
import type { PointerEvent as ReactPointerEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Settings, SettingsView } from "../types";

const TOKEN_HINT: Record<string, string> = {
  claude: "claude.ai Cookie 或 sessionKey",
  cursor: "WorkosCursorSessionToken 值或完整 Cookie",
  trae: "Cloud-IDE-JWT token",
  codebuddy: "Access Token (Bearer)，与 WorkBuddy 通用",
  workbuddy: "Access Token (Bearer)，与 CodeBuddy 通用",
  qoder: "qoder.com / qoder.com.cn Cookie",
};

export function SettingsPanel({ onClose }: { onClose: () => void }) {
  const [view, setView] = useState<SettingsView | null>(null);
  const [order, setOrder] = useState<string[]>([]);
  const [dragId, setDragId] = useState<string | null>(null);
  const [tokens, setTokens] = useState<Record<string, string>>({});
  const [msg, setMsg] = useState("");
  const listRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    invoke<SettingsView>("get_settings").then((v) => {
      setView(v);
      setOrder(v.providers.map(([id]) => id));
    });
  }, []);
  if (!view) return null;
  const s = view.settings;
  const names = Object.fromEntries(view.providers);
  const update = (patch: Partial<Settings>) => setView({ ...view, settings: { ...s, ...patch } });
  const toggle = (id: string) =>
    update({ disabled: s.disabled.includes(id) ? s.disabled.filter((d) => d !== id) : [...s.disabled, id] });

  // Pointer-based reordering (HTML5 drag & drop is unreliable inside the Tauri webview).
  const startDrag = (id: string, e: ReactPointerEvent) => {
    e.preventDefault();
    setDragId(id);
    const move = (ev: PointerEvent) => {
      const rows = Array.from(listRef.current?.querySelectorAll<HTMLElement>("[data-id]") ?? []);
      const target = rows.find((r) => {
        const b = r.getBoundingClientRect();
        return ev.clientY >= b.top && ev.clientY <= b.bottom;
      })?.dataset.id;
      if (!target || target === id) return;
      setOrder((o) => {
        const from = o.indexOf(id);
        const to = o.indexOf(target);
        if (from < 0 || to < 0) return o;
        const n = [...o];
        n.splice(from, 1);
        n.splice(to, 0, id);
        return n;
      });
    };
    const up = () => {
      setDragId(null);
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const save = async () => {
    await invoke("save_settings", { settings: { ...s, order } });
    for (const [id, token] of Object.entries(tokens)) await invoke("set_token", { id, token });
    setMsg("已保存");
    await invoke("refresh", { force: true });
    onClose();
  };

  return (
    <div className="settings">
      <h3>显示的 Agent（拖动 ☰ 排序）</h3>
      <div ref={listRef}>
      {order.map((id) => (
        <div key={id} data-id={id} className={`row sortable ${dragId === id ? "dragging" : ""}`}>
          <div className="row-head">
            <span className="handle" title="拖动排序" onPointerDown={(e) => startDrag(id, e)}>
              ☰
            </span>
            <label>
              <input type="checkbox" checked={!s.disabled.includes(id)} onChange={() => toggle(id)} /> {names[id]}
            </label>
          </div>
          {TOKEN_HINT[id] && (
            <input
              className="token"
              type="password"
              placeholder={view.tokens[id] ? "已保存手动凭据（留空清除需输入空格）" : `可选：${TOKEN_HINT[id]}`}
              value={tokens[id] ?? ""}
              onChange={(e) => setTokens({ ...tokens, [id]: e.target.value })}
            />
          )}
        </div>
      ))}
      </div>
      <h3>其他</h3>
      <div className="row">
        <label>刷新间隔（分钟）</label>
        <input type="number" min={1} max={120} value={s.refresh_minutes} onChange={(e) => update({ refresh_minutes: Number(e.target.value) || 5 })} />
      </div>
      <div className="row">
        <label>Trae 区域</label>
        <select value={s.trae_region} onChange={(e) => update({ trae_region: e.target.value as Settings["trae_region"] })}>
          <option value="auto">自动</option>
          <option value="cn">国内 trae.cn</option>
          <option value="global">海外 trae.ai</option>
        </select>
      </div>
      <div className="row">
        <label>鞭策动作（左键点悬浮条 agent）</label>
        <select value={s.whip_action} onChange={(e) => update({ whip_action: e.target.value as Settings["whip_action"] })}>
          <option value="whip">抽鞭子</option>
          <option value="slap">巴掌打脸</option>
          <option value="spank">打屁股</option>
          <option value="random">随机</option>
        </select>
      </div>
      <div className="row">
        <label>
          <input type="checkbox" checked={s.show_tray_percent} onChange={(e) => update({ show_tray_percent: e.target.checked })} /> 菜单栏显示最高用量 %
        </label>
      </div>
      <p className="muted small">手动凭据保存在系统钥匙串。自动模式读取各 app 本地登录态与浏览器 Cookie，首次可能弹出钥匙串授权，选择「始终允许」。</p>
      <div className="actions">
        <span className="muted small">{msg}</span>
        <button onClick={onClose}>取消</button>
        <button className="primary" onClick={save}>
          保存
        </button>
      </div>
    </div>
  );
}
