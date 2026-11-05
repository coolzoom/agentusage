import type { UsageWindow } from "./types";

export function countdown(iso: string | null, now: number): string | null {
  if (!iso) return null;
  const ms = new Date(iso).getTime() - now;
  if (ms <= 0) return "即将重置";
  const m = Math.floor(ms / 60000);
  const d = Math.floor(m / 1440);
  const h = Math.floor((m % 1440) / 60);
  const mm = m % 60;
  if (d > 0) return `${d}天${h}小时`;
  if (h > 0) return `${h}小时${mm}分`;
  return `${mm}分钟`;
}

export function dateLabel(iso: string | null): string | null {
  if (!iso) return null;
  const d = new Date(iso);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getMonth() + 1}/${d.getDate()} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

const fmtNum = (n: number) => (Number.isInteger(n) ? n.toLocaleString() : n.toLocaleString(undefined, { maximumFractionDigits: 2 }));

export function amount(w: UsageWindow): string {
  if (w.unit === "percent") return `${fmtNum(w.used_percent ?? 0)}%`;
  const f = (n: number) => (w.unit === "usd" ? `$${n.toFixed(2)}` : fmtNum(n));
  const unit = w.unit === "credits" ? " credits" : w.unit === "requests" ? " 次" : "";
  if (w.used == null) return "";
  return w.limit != null ? `${f(w.used)} / ${f(w.limit)}${unit}` : `${f(w.used)}${unit}`;
}

export const kindLabel: Record<UsageWindow["kind"], string> = {
  session: "会话窗口",
  daily: "日",
  weekly: "周",
  monthly: "月",
  billing_cycle: "计费周期",
  pack: "资源包",
  balance: "余额",
};

export function level(p: number | null): "ok" | "warn" | "crit" {
  if (p == null) return "ok";
  return p >= 95 ? "crit" : p >= 80 ? "warn" : "ok";
}

export function ago(iso: string, now: number): string {
  const s = Math.max(0, Math.round((now - new Date(iso).getTime()) / 1000));
  if (s < 60) return "刚刚";
  if (s < 3600) return `${Math.floor(s / 60)} 分钟前`;
  return `${Math.floor(s / 3600)} 小时前`;
}
