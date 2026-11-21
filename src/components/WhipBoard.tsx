import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { SettingsView, WhipStats } from "../types";
import { WHIP_ACTIONS, WHIP_REASONS, dateLabel } from "../format";

const PERIODS: [string, number | null][] = [
  ["今天", 1],
  ["7 天", 7],
  ["全部", null],
];
const MEDALS = ["🥇", "🥈", "🥉"];
const reasonLabel = Object.fromEntries(WHIP_REASONS);

export function WhipBoard({ onClose }: { onClose: () => void }) {
  const [days, setDays] = useState<number | null>(7);
  const [stats, setStats] = useState<WhipStats | null>(null);
  const [names, setNames] = useState<Record<string, string>>({});
  const [icons, setIcons] = useState<Record<string, string>>({});

  useEffect(() => {
    const load = () => invoke<WhipStats>("get_whip_stats", { days }).then(setStats);
    load();
    const sub = listen("whips-updated", load);
    return () => void sub.then((f) => f());
  }, [days]);

  useEffect(() => {
    invoke<SettingsView>("get_settings").then((v) => {
      setNames(Object.fromEntries(v.providers));
      invoke<Record<string, string>>("agent_icons", { ids: v.providers.map(([id]) => id) }).then(setIcons);
    });
  }, []);

  const clear = async () => {
    if (!confirm("清空全部挨打记录？")) return;
    await invoke("clear_whip_log");
  };

  const top = stats?.ranking[0]?.total ?? 0;
  const iso = (ms: number) => new Date(ms).toISOString();

  return (
    <div className="settings whipboard">
      <div className="wb-head">
        <h3>挨打排行榜</h3>
        <span className="spacer" />
        {PERIODS.map(([label, d]) => (
          <button key={label} className={`wb-tab ${days === d ? "active" : ""}`} onClick={() => setDays(d)}>
            {label}
          </button>
        ))}
      </div>
      {!stats || stats.ranking.length === 0 ? (
        <div className="empty muted">还没有人挨打。左键点悬浮条上的 agent 开打。</div>
      ) : (
        stats.ranking.map((r, i) => (
          <div key={r.agent} className="wb-row">
            <span className="wb-rank">{MEDALS[i] ?? i + 1}</span>
            {icons[r.agent] ? <img className="wb-icon" src={icons[r.agent]} alt="" /> : <span className="wb-icon letter">{(names[r.agent] ?? r.agent).slice(0, 1)}</span>}
            <div className="wb-main">
              <div className="wb-line">
                <b>{names[r.agent] ?? r.agent}</b>
                <span className="muted small">最近 {dateLabel(iso(r.last_at))}</span>
                <span className="spacer" />
                <b className="wb-total">{r.total} 次</b>
              </div>
              <div className="bar">
                <div className="fill crit" style={{ width: `${(r.total / top) * 100}%` }} />
              </div>
              <div className="wb-chips">
                {WHIP_REASONS.filter(([id]) => r.by_reason[id as keyof typeof r.by_reason]).map(([id, label]) => (
                  <span key={id} className="chip">
                    {label} {r.by_reason[id as keyof typeof r.by_reason]}
                  </span>
                ))}
                {Object.entries(r.by_action).map(([id, n]) => (
                  <span key={id} className="chip">
                    {WHIP_ACTIONS[id] ?? id} {n}
                  </span>
                ))}
              </div>
            </div>
          </div>
        ))
      )}
      {stats && stats.recent.length > 0 && (
        <>
          <h3>最近记录</h3>
          {stats.recent.map((r) => (
            <div key={`${r.at}-${r.agent}`} className="watch-event small">
              <span className="muted">{dateLabel(iso(r.at))}</span> {names[r.agent] ?? r.agent} 因「{reasonLabel[r.reason] ?? r.reason}」被{WHIP_ACTIONS[r.action] ?? r.action}（{r.sessions} 个会话）
            </div>
          ))}
        </>
      )}
      <div className="actions">
        <span className="muted small" />
        <button onClick={clear} disabled={!stats?.recent.length}>
          清空
        </button>
        <button onClick={onClose}>关闭</button>
      </div>
    </div>
  );
}
