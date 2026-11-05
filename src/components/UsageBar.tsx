import type { UsageWindow } from "../types";
import { amount, countdown, dateLabel, kindLabel, level } from "../format";

export function UsageBar({ w, now }: { w: UsageWindow; now: number }) {
  const p = w.used_percent;
  const cd = countdown(w.resets_at, now);
  const verb = w.kind === "pack" || w.note === "到期" ? "后到期" : "后重置";
  const extraNote = w.note && !["到期", "周期重置", "每月重置"].includes(w.note) ? w.note : null;
  return (
    <div className="win">
      <div className="win-head">
        <span className="win-label">
          {w.label}
          <span className="chip">{kindLabel[w.kind]}</span>
        </span>
        <span className="win-amount">
          {amount(w)}
          {p != null && w.unit !== "percent" && <span className="muted"> · {p.toFixed(0)}%</span>}
        </span>
      </div>
      {p != null && (
        <div className="bar">
          <div className={`fill ${level(p)}`} style={{ width: `${Math.max(p, 1.5)}%` }} />
        </div>
      )}
      {(cd || extraNote) && (
        <div className="win-reset muted">
          {cd && `${cd} ${verb} · ${dateLabel(w.resets_at)}`}
          {cd && extraNote && " · "}
          {extraNote}
        </div>
      )}
    </div>
  );
}
