export type WindowKind = "session" | "daily" | "weekly" | "monthly" | "billing_cycle" | "pack" | "balance";
export type Unit = "percent" | "credits" | "requests" | "usd";

export interface UsageWindow {
  label: string;
  kind: WindowKind;
  unit: Unit;
  used: number | null;
  limit: number | null;
  used_percent: number | null;
  resets_at: string | null;
  note?: string;
}

export type Status =
  | { type: "ok" }
  | { type: "stale"; message: string }
  | { type: "not_logged_in"; message: string }
  | { type: "error"; message: string };

export interface ProviderUsage {
  id: string;
  name: string;
  account: string | null;
  plan: string | null;
  source: string | null;
  status: Status;
  windows: UsageWindow[];
  updated_at: string;
}

export interface MonitorSettings {
  enabled: boolean;
  watched: string[];
  auto_nudge: string[];
  interval_secs: number;
  stall_minutes: number;
  nudge_delay_secs: number;
  nudge_text: string;
  max_nudges: number;
  cooldown_minutes: number;
}

export interface Settings {
  disabled: string[];
  refresh_minutes: number;
  trae_region: "auto" | "cn" | "global";
  show_tray_percent: boolean;
  pin_panel: boolean;
  panel_height: number | null;
  order: string[];
  monitor: MonitorSettings;
  whip_action: WhipAction | "random";
}

export type SessionState = "running" | "idle" | "stalled" | "stopped";

export interface WatchedSession {
  agent: string;
  id: string;
  cwd: string | null;
  title: string | null;
  state: SessionState;
  reason: string;
  last_activity: number;
  nudges: number;
  pending_nudge_at: number | null;
  dismissed: boolean;
  cooldown_until: number | null;
}

export interface WatchEvent {
  at: number;
  agent: string;
  session: string;
  kind: string;
  detail: string;
}

export interface WatchdogView {
  sessions: WatchedSession[];
  events: WatchEvent[];
  ax_trusted: boolean;
  watchable: [string, string][];
}

export interface SettingsView {
  settings: Settings;
  tokens: Record<string, boolean>;
  providers: [string, string][];
}

export interface BallNudge {
  supported: boolean;
  monitoring: boolean;
  nudged: string[];
  failed: string[];
}

export interface WhipResult {
  agent: string;
  result: BallNudge;
}

export type WhipAction = "whip" | "slap" | "spank";
export type WhipReason = "lazy" | "interrupted" | "dumb" | "mistake";

export interface WhipStart {
  agent: string;
  action: WhipAction;
}

export interface WhipRecord {
  at: number;
  agent: string;
  action: WhipAction;
  reason: WhipReason;
  sessions: number;
}

export interface AgentRank {
  agent: string;
  total: number;
  by_reason: Partial<Record<WhipReason, number>>;
  by_action: Partial<Record<WhipAction, number>>;
  last_at: number;
}

export interface WhipStats {
  ranking: AgentRank[];
  recent: WhipRecord[];
}
