import { useState } from "react";
import { BarChart3, Clock, Pause, Play, ShieldCheck, Square, X } from "lucide-react";
import { sendAction } from "../api";
import { PetSprite } from "../pet/PetSprite";
import { GlassBox } from "../room/Glass";
import { INK, INK_SUB, PLAIN_GLASS } from "../room/theme";
import type { LookId, PetStatus } from "../types";

function fmtHm(sec: number): string {
  const s = Math.max(0, Math.floor(sec));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  if (h > 0) return `${h}時間${String(m).padStart(2, "0")}分`;
  return `${m}分`;
}

function fmtMmSs(sec: number): string {
  const s = Math.max(0, Math.floor(sec));
  const m = Math.floor(s / 60);
  const r = s % 60;
  return `${String(m).padStart(2, "0")}:${String(r).padStart(2, "0")}`;
}

const NEXT_CAT: Record<"sero" | "neutral" | "dopa", "sero" | "neutral" | "dopa"> = {
  sero: "neutral",
  neutral: "dopa",
  dopa: "sero",
};

const CAT_STYLE: Record<"sero" | "neutral" | "dopa", { label: string; bg: string; fg: string }> = {
  sero: { label: "セロ", bg: "#d1fae5", fg: "#047857" },
  neutral: { label: "ふつう", bg: "#e0e7ff", fg: "#4338ca" },
  dopa: { label: "ドパ", bg: "#fce7f3", fg: "#be185d" },
};

export function FocusReportModal({
  mode,
  status,
  look,
  bob,
  onChangeMode,
  onClose,
  onRefresh,
}: {
  mode: "focus" | "report";
  status: PetStatus;
  look: LookId;
  bob: number;
  onChangeMode: (m: "focus" | "report") => void;
  onClose: () => void;
  onRefresh: () => Promise<void>;
}) {
  const [selectedMin, setSelectedMin] = useState<number>(25);
  const [busy, setBusy] = useState(false);

  const focus = status.focus ?? {
    active: false,
    paused: false,
    total_sec: 25 * 60,
    remaining_sec: 25 * 60,
    reward_pt: 25,
    distracted: false,
  };
  const report = status.report ?? {
    today_sero_sec: status.today_sero_sec,
    today_dopa_sec: status.today_dopa_sec,
    week: [],
    apps: [],
  };

  const totalSec = focus.active ? Math.max(1, focus.total_sec) : selectedMin * 60;
  const remSec = focus.active ? focus.remaining_sec : selectedMin * 60;
  const elapsedMin = Math.floor((totalSec - remSec) / 60);
  const pct = focus.active ? Math.max(0, Math.min(1, (totalSec - remSec) / totalSec)) : 0;
  const r = 68;
  const circ = 2 * Math.PI * r;
  const dashOffset = circ * (1 - pct);

  const run = async (action: string, extra: Record<string, unknown> = {}) => {
    setBusy(true);
    await sendAction(action, extra);
    await onRefresh();
    setBusy(false);
  };

  const maxDayTotal = Math.max(
    60,
    ...report.week.map((d) => d.sero_sec + d.dopa_sec)
  );

  return (
    <div className="absolute inset-0 z-20 flex items-center justify-center bg-slate-950/20 backdrop-blur-[2px]" onClick={onClose}>
      <GlassBox
        g={PLAIN_GLASS}
        radius={22}
        style={{ width: 420, maxHeight: 382, padding: 16, color: INK, overflow: "hidden" }}
      >
        <div
          onClick={(e) => e.stopPropagation()}
          role="dialog"
          aria-modal="true"
          className="no-scrollbar overflow-y-auto"
          style={{ maxHeight: 350 }}
        >
          {/* Header + Mode Switch */}
          <div className="flex items-center justify-between mb-3">
            <div className="flex items-center gap-1.5 bg-slate-200/70 p-1 rounded-full">
              <button
                type="button"
                onClick={() => onChangeMode("focus")}
                className={`px-3 py-1 rounded-full text-[12px] font-extrabold inline-flex items-center gap-1 cursor-pointer transition ${
                  mode === "focus" ? "bg-teal-700 text-white shadow-sm" : "text-slate-600 hover:text-slate-900"
                }`}
              >
                <Clock className="w-3.5 h-3.5" />
                いっしょに集中
              </button>
              <button
                type="button"
                onClick={() => onChangeMode("report")}
                className={`px-3 py-1 rounded-full text-[12px] font-extrabold inline-flex items-center gap-1 cursor-pointer transition ${
                  mode === "report" ? "bg-teal-700 text-white shadow-sm" : "text-slate-600 hover:text-slate-900"
                }`}
              >
                <BarChart3 className="w-3.5 h-3.5" />
                きろく
              </button>
            </div>
            <button
              type="button"
              onClick={onClose}
              title="とじる"
              className="w-7 h-7 rounded-full flex items-center justify-center cursor-pointer hover:bg-black/5"
              style={{ color: INK_SUB }}
            >
              <X className="w-4 h-4" />
            </button>
          </div>

          {mode === "focus" ? (
            /* ── いっしょに集中 ── */
            <div className="flex flex-col items-center">
              <div className="text-[11px] font-semibold mb-2 flex items-center gap-1.5" style={{ color: "#0f766e" }}>
                <ShieldCheck className="w-3.5 h-3.5" />
                {focus.active
                  ? focus.distracted
                    ? "ドパ系アプリを検知中…しょんぼりしてるよ"
                    : "セロガキがとなりで見守り中（YouTubeブロックON）"
                  : "タイマー中は Chrome拡張が YouTube をブロックして見守ります"}
              </div>

              {/* 円形タイマー */}
              <div className="relative flex items-center justify-center my-1" style={{ width: 156, height: 156 }}>
                <svg width="156" height="156" className="-rotate-90">
                  <circle cx="78" cy="78" r={r} fill="none" stroke="#dbeafe" strokeWidth="9" />
                  <circle
                    cx="78"
                    cy="78"
                    r={r}
                    fill="none"
                    stroke={focus.distracted ? "#ec4899" : "#10b981"}
                    strokeWidth="9"
                    strokeLinecap="round"
                    strokeDasharray={circ}
                    strokeDashoffset={dashOffset}
                    style={{ transition: "stroke-dashoffset 400ms ease" }}
                  />
                </svg>
                <div className="absolute inset-0 flex flex-col items-center justify-center">
                  <PetSprite
                    lookId={focus.active ? "sero" : look}
                    frame={bob}
                    worn={status.worn}
                    customSkins={status.custom_skins}
                    alt=""
                    className="w-12 h-12 -mt-1"
                  />
                  <div className="text-[26px] font-black tracking-tight leading-none" style={{ color: "#134e4a" }}>
                    {fmtMmSs(remSec)}
                  </div>
                  <div className="text-[10px] font-semibold mt-1" style={{ color: INK_SUB }}>
                    {focus.active ? `${Math.round(totalSec / 60)}分のうち ${elapsedMin}分すぎた` : `ごほうび: セロ +${selectedMin}pt`}
                  </div>
                </div>
              </div>

              {/* 時間選択 (15 / 25 / 50分) */}
              {!focus.active && (
                <div className="grid grid-cols-3 gap-2 w-full mt-2">
                  {[15, 25, 50].map((m) => (
                    <button
                      key={m}
                      type="button"
                      onClick={() => setSelectedMin(m)}
                      className={`py-1.5 rounded-full text-[12px] font-extrabold cursor-pointer transition ${
                        selectedMin === m ? "bg-teal-700 text-white" : "bg-white/90 text-slate-700 hover:bg-teal-50"
                      }`}
                    >
                      {m}分
                    </button>
                  ))}
                </div>
              )}

              {/* アクションボタン */}
              <div className="grid grid-cols-2 gap-2 w-full mt-2.5">
                {!focus.active ? (
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => run("focus_start", { minutes: selectedMin })}
                    className="col-span-2 py-2 rounded-full bg-teal-700 hover:bg-teal-600 text-white text-[13px] font-extrabold inline-flex items-center justify-center gap-1.5 cursor-pointer transition"
                  >
                    <Play className="w-4 h-4 fill-current" />
                    {selectedMin}分の集中をはじめる
                  </button>
                ) : (
                  <>
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => run("focus_toggle_pause")}
                      className="py-2 rounded-full bg-teal-700 hover:bg-teal-600 text-white text-[12px] font-extrabold inline-flex items-center justify-center gap-1 cursor-pointer transition"
                    >
                      {focus.paused ? <Play className="w-3.5 h-3.5" /> : <Pause className="w-3.5 h-3.5" />}
                      {focus.paused ? "さいかい" : "一時停止"}
                    </button>
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => run("focus_stop")}
                      className="py-2 rounded-full bg-white/90 hover:bg-rose-50 text-slate-700 text-[12px] font-extrabold inline-flex items-center justify-center gap-1 cursor-pointer transition border border-slate-200"
                    >
                      <Square className="w-3.5 h-3.5" />
                      やめる
                    </button>
                  </>
                )}
              </div>
            </div>
          ) : (
            /* ── きろく（レポート） ── */
            <div className="flex flex-col gap-2.5">
              {/* 今日のセロ・ドパ */}
              <div className="grid grid-cols-2 gap-2">
                <div className="rounded-2xl bg-white/90 px-3 py-2 border border-emerald-200/80">
                  <div className="text-[11px] font-bold text-emerald-700">きょうのセロ</div>
                  <div className="text-[20px] font-black text-slate-900 leading-tight mt-0.5">
                    {fmtHm(report.today_sero_sec)}
                  </div>
                </div>
                <div className="rounded-2xl bg-white/90 px-3 py-2 border border-pink-200/80">
                  <div className="text-[11px] font-bold text-pink-600">きょうのドパ</div>
                  <div className="text-[20px] font-black text-slate-900 leading-tight mt-0.5">
                    {fmtHm(report.today_dopa_sec)}
                  </div>
                </div>
              </div>

              {/* この1週間（積み上げ棒グラフ） */}
              <div className="rounded-2xl bg-white/90 p-3 border border-slate-200/80">
                <div className="flex items-center justify-between mb-2">
                  <span className="text-[12px] font-extrabold text-slate-800">この1週間</span>
                  <span className="text-[10px] font-bold text-slate-500 flex items-center gap-2">
                    <span className="inline-flex items-center gap-1">
                      <span className="w-2 h-2 rounded-full bg-emerald-500" />セロ
                    </span>
                    <span className="inline-flex items-center gap-1">
                      <span className="w-2 h-2 rounded-full bg-pink-500" />ドパ
                    </span>
                  </span>
                </div>
                <div className="grid grid-cols-7 gap-2 items-end h-[76px]">
                  {report.week.map((day) => {
                    const total = day.sero_sec + day.dopa_sec;
                    const barH = total > 0 ? Math.max(10, Math.round((total / maxDayTotal) * 58)) : 6;
                    const seroH = total > 0 ? Math.round((day.sero_sec / total) * barH) : 0;
                    const dopaH = total > 0 ? Math.max(0, barH - seroH) : 0;
                    return (
                      <div key={day.date} className="flex flex-col items-center gap-1" title={`${day.date}: セロ ${fmtHm(day.sero_sec)} / ドパ ${fmtHm(day.dopa_sec)}`}>
                        <div className="w-6 rounded-md overflow-hidden flex flex-col justify-end bg-slate-100" style={{ height: 58 }}>
                          {total > 0 ? (
                            <>
                              {dopaH > 0 && <div style={{ height: dopaH, background: "#ec4899" }} />}
                              {seroH > 0 && <div style={{ height: seroH, background: "#10b981" }} />}
                            </>
                          ) : (
                            <div style={{ height: 4, background: "#e2e8f0" }} />
                          )}
                        </div>
                        <span className="text-[10px] font-bold text-slate-600">{day.label}</span>
                      </div>
                    );
                  })}
                </div>
              </div>

              {/* よく使うアプリ（タップで分類をなおせる） */}
              <div className="rounded-2xl bg-white/90 p-3 border border-slate-200/80">
                <div className="flex items-baseline justify-between mb-1.5">
                  <span className="text-[12px] font-extrabold text-slate-800">よく使うアプリ</span>
                  <span className="text-[10px] font-semibold text-slate-500">タップで分類をなおせる</span>
                </div>
                {report.apps.length === 0 ? (
                  <div className="text-[11px] text-slate-400 py-2 text-center">まだ記録がありません</div>
                ) : (
                  <div className="no-scrollbar flex flex-col gap-1.5 max-h-[120px] overflow-y-auto">
                    {report.apps.map((app) => {
                      const st = CAT_STYLE[app.category] ?? CAT_STYLE.neutral;
                      return (
                        <div key={app.name} className="flex items-center justify-between text-[12px]">
                          <span className="font-bold text-slate-800 truncate max-w-[180px]">{app.name}</span>
                          <div className="flex items-center gap-2 shrink-0">
                            <span className="text-[11px] font-semibold text-slate-500">{fmtHm(app.sec)}</span>
                            <button
                              type="button"
                              disabled={busy}
                              onClick={() =>
                                run("set_app_override", {
                                  app: app.name,
                                  category: NEXT_CAT[app.category],
                                })
                              }
                              className="px-2.5 py-0.5 rounded-full text-[11px] font-extrabold cursor-pointer transition hover:opacity-80"
                              style={{ background: st.bg, color: st.fg }}
                              title="クリックで セロ / ふつう / ドパ を切り替え"
                            >
                              {st.label}
                            </button>
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>
            </div>
          )}
        </div>
      </GlassBox>
    </div>
  );
}
