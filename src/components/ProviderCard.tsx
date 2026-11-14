import type { ProviderUsage } from "../types";
import { ago } from "../format";
import { UsageBar } from "./UsageBar";

const COLORS: Record<string, string> = {
  codex: "#10a37f",
  claude: "#d97757",
  cursor: "#6b7280",
  devin: "#2563eb",
  trae: "#22c55e",
  codebuddy: "#006eff",
  workbuddy: "#7c3aed",
  qoder: "#e11d48",
};

export function ProviderCard({ u, now, alerts }: { u: ProviderUsage; now: number; alerts: number }) {
  const s = u.status;
  const bad = s.type === "not_logged_in" || s.type === "error";
  return (
    <section className={`card ${bad ? "dim" : ""}`}>
      <header className="card-head">
        <span className="dot" style={{ background: COLORS[u.id] ?? "#888" }} />
        <span className="name">{u.name}</span>
        {alerts > 0 && <span className="watch-alert" title={`监工：${alerts} 个会话疑似停止`}>⚠{alerts}</span>}
        {u.plan && <span className="plan">{u.plan}</span>}
        <span className="spacer" />
        <span className="muted small" title={u.source ?? ""}>
          {ago(u.updated_at, now)}
        </span>
      </header>
      {u.account && <div className="account muted small">{u.account}</div>}
      {s.type !== "ok" && <div className={`status ${s.type}`}>{s.message}</div>}
      {u.windows.map((w, i) => (
        <UsageBar key={i} w={w} now={now} />
      ))}
      {!bad && u.windows.length === 0 && s.type === "ok" && <div className="muted small">无用量数据</div>}
    </section>
  );
}
