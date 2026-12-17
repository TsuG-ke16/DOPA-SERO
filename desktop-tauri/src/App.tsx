import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  BarChart3,
  BookOpen,
  Brain,
  ChevronDown,
  Download,
  Egg,
  EyeOff,
  FastForward,
  Flame,
  Globe,
  Heart,
  KeyRound,
  Leaf,
  Meh,
  Minus,
  Monitor,
  PawPrint,
  Pause,
  Play,
  Power,
  RefreshCw,
  RotateCcw,
  Save,
  Scale,
  SkipForward,
  Sparkles,
  Trash2,
  Wrench,
  Zap,
} from "lucide-react";
import { fetchStatus, formatDuration, sendAction, spriteUrl } from "./api";
import type { AdaptionModelSource, AdaptionSummary, PetStatus } from "./types";
import { AdoptScreen } from "./components/AdoptScreen";
import { MISCHIEF_KINDS, MischiefSettings } from "./components/MischiefSettings";

type TabId = "stage" | "stats" | "settings" | "debug";

export default function App() {
  const [status, setStatus] = useState<PetStatus | null>(null);
  const [tab, setTab] = useState<TabId>("stage");
  const [debugUnlocked, setDebugUnlocked] = useState(false);
  const [stageClicks, setStageClicks] = useState(0);
  const [frame, setFrame] = useState(0);
  const [hearts, setHearts] = useState<number[]>([]);
  // デバッグタブのドパる・セロるボタンの結果（うまくいかなかったときに見えるように）
  const [debugNote, setDebugNote] = useState<string | null>(null);

  useEffect(() => {
    const load = async () => {
      const s = await fetchStatus();
      if (s) setStatus(s);
    };
    load();
    const id = setInterval(load, 1000);
    return () => clearInterval(id);
  }, []);

  useEffect(() => {
    const ms = status?.alignment === "dopa" ? 240 : 420;
    const id = setInterval(() => setFrame((f) => (f + 1) % 2), ms);
    return () => clearInterval(id);
  }, [status?.alignment]);

  const handlePet = async () => {
    const id = Date.now();
    setHearts((prev) => [...prev.slice(-4), id]);
    setTimeout(() => setHearts((prev) => prev.filter((x) => x !== id)), 900);

    if (!debugUnlocked) {
      const next = stageClicks + 1;
      if (next >= 10) {
        setDebugUnlocked(true);
        setStageClicks(0);
        setTab("debug");
      } else {
        setStageClicks(next);
      }
    }

    await sendAction("pet");
    const s = await fetchStatus();
    if (s) setStatus(s);
  };

  const runAction = async (action: string, extra: Record<string, unknown> = {}) => {
    await sendAction(action, extra);
    const s = await fetchStatus();
    if (s) setStatus(s);
  };

  const refreshStatus = async () => {
    const s = await fetchStatus();
    if (s) setStatus(s);
  };

  // ドパる・セロるのデバッグ用（Tauri コマンド）。Rust 側の Err はそのまま見せる
  const runDebugMischief = async (kind: string, label: string) => {
    try {
      await invoke("debug_mischief", { kind });
      setDebugNote(`${label} を送りました`);
    } catch (e) {
      setDebugNote(typeof e === "string" ? e : `${label} に失敗しました`);
    }
    await refreshStatus();
  };

  const resetAdoption = async () => {
    try {
      await invoke("debug_reset_adoption");
    } catch (e) {
      setDebugNote(typeof e === "string" ? e : "確認画面に戻せませんでした");
    }
    // adopted が false になると、タブの代わりに確認画面が出る
    setTab("stage");
    await refreshStatus();
  };

  const hideWindow = () => {
    getCurrentWindow().hide().catch(() => {});
  };

  const minimizeWindow = () => {
    getCurrentWindow().minimize().catch(() => {});
  };

  const quitApp = () => {
    invoke("quit_app").catch(() => {});
  };

  const handleHeaderMouseDown = (e: React.MouseEvent<HTMLElement>) => {
    if (e.button !== 0) return;
    const target = e.target as HTMLElement;
    if (target.closest("button, nav, input, a")) return;
    getCurrentWindow().startDragging().catch(() => {});
  };

  const isDopa = status?.alignment === "dopa";
  const isSero = status?.alignment === "sero";
  // 「本当にこの子を飼いますか？」に答える前か。
  // === false で比べるのは、古いバックエンド（adopted が無い）で確認画面に閉じこめないため
  const needsAdopt = status?.adopted === false;

  const frameGrad = isDopa
    ? "from-pink-500 via-fuchsia-500 to-cyan-400"
    : isSero
      ? "from-emerald-400 via-teal-400 to-sky-400"
      : "from-sky-400 via-indigo-500 to-pink-400";

  const modeBadge = isDopa
    ? { text: "DOPA MODE", cls: "bg-pink-500/20 text-pink-300 border-pink-400/40" }
    : isSero
      ? { text: "SERO MODE", cls: "bg-emerald-500/20 text-emerald-300 border-emerald-400/40" }
      : { text: "NEUTRAL", cls: "bg-sky-500/20 text-sky-300 border-sky-400/40" };

  const evoPct = Math.round((status?.evo_ratio ?? 0) * 100);
  const diff = status?.point_diff ?? 0;
  const reqDiff = status?.required_diff ?? 2;

  return (
    <div className={`w-full h-full p-[1.5px] rounded-2xl bg-gradient-to-br ${frameGrad} shadow-2xl`}>
      <div className="relative w-full h-full rounded-[14.5px] bg-[#0b1020]/96 backdrop-blur-xl flex flex-col overflow-hidden text-slate-100">
        {/* Custom Draggable Header */}
        <header
          data-tauri-drag-region
          onMouseDown={handleHeaderMouseDown}
          className="h-12 px-4 flex items-center justify-between border-b border-white/10 bg-white/[0.02] shrink-0 cursor-move"
        >
          <div data-tauri-drag-region className="flex items-center gap-2.5">
            {status && (
              <img
                src={spriteUrl(status.form_id, 0)}
                alt=""
                className="pixelated w-6 h-6 rounded"
                draggable={false}
              />
            )}
            <span data-tauri-drag-region className="font-extrabold tracking-wide text-sm text-white">
              DOPA vs SERO
            </span>
            {!needsAdopt && (
              <span className={`text-[10px] font-bold px-2.5 py-0.5 rounded-full border ${modeBadge.cls}`}>
                {modeBadge.text}
              </span>
            )}
          </div>

          {/* Center Tabs (Debug tab is hidden until stage is clicked 10 times) */}
          {/* 確認画面の間はタブを出さない（答える前にほかの画面へ行けないように） */}
          <nav
            className={`flex items-center gap-1 bg-slate-900/80 p-1 rounded-lg border border-white/10 ${
              needsAdopt ? "invisible" : ""
            }`}
          >
            {(
              [
                ["stage", "Stage"],
                ["stats", "Stats & Dex"],
                ["settings", "設定"],
                ...(debugUnlocked ? ([["debug", "Debug"]] as [TabId, string][]) : []),
              ] as [TabId, string][]
            ).map(([id, label]) => (
              <button
                key={id}
                onClick={() => setTab(id)}
                className={`px-3 py-1 rounded-md text-xs font-semibold transition cursor-pointer ${
                  tab === id
                    ? isDopa
                      ? "bg-pink-500/25 text-pink-200 border border-pink-400/40"
                      : "bg-emerald-500/25 text-emerald-200 border border-emerald-400/40"
                    : "text-slate-400 hover:text-slate-200"
                }`}
              >
                {label}
              </button>
            ))}
          </nav>

          {/* Window Controls */}
          <div className="flex items-center gap-1">
            <button
              onClick={minimizeWindow}
              className="p-1.5 rounded-md text-slate-400 hover:text-white hover:bg-white/10 transition cursor-pointer"
              title="最小化"
            >
              <Minus className="w-4 h-4" />
            </button>
            {/* 確認画面の間はミニバーもキャラも出ていないので、隠すと戻せなくなる。だから出さない */}
            {!needsAdopt && (
              <button
                onClick={hideWindow}
                className="p-1.5 rounded-md text-slate-400 hover:text-cyan-300 hover:bg-cyan-500/20 transition cursor-pointer"
                title="ウィンドウを隠す（タスクバー常駐は継続）"
              >
                <ChevronDown className="w-4 h-4" />
              </button>
            )}
            <button
              onClick={quitApp}
              className="p-1.5 rounded-md text-slate-400 hover:text-white hover:bg-red-500/70 transition cursor-pointer"
              title="アプリを完全終了"
            >
              <Power className="w-4 h-4" />
            </button>
          </div>
        </header>

        {/* Auto-Update Notification Banner */}
        {status?.update_info?.available && (
          <div className="px-4 py-1.5 bg-gradient-to-r from-sky-600/35 via-indigo-600/35 to-pink-600/35 border-b border-sky-400/30 flex items-center justify-between text-xs shrink-0">
            <span className="font-bold text-sky-100 flex items-center gap-1.5">
              <Download className="w-3.5 h-3.5 text-sky-300" />
              新バージョン v{status.update_info.latest_version} が利用可能です（現在 v{status.update_info.current_version}）
            </span>
            <button
              disabled={status.update_info.status === "downloading"}
              onClick={() => runAction("apply_update")}
              className="px-3 py-1 rounded-md bg-sky-500 hover:bg-sky-400 disabled:opacity-60 text-slate-950 font-extrabold text-[11px] transition cursor-pointer"
            >
              {status.update_info.status === "downloading" ? "ダウンロード中..." : "今すぐアップデート"}
            </button>
          </div>
        )}

        {/* Body Content */}
        <main className="flex-1 overflow-y-auto p-4">
          {!status ? (
            <div className="w-full h-full flex flex-col items-center justify-center gap-2 text-slate-400 text-sm">
              <Sparkles className="w-6 h-6 animate-pulse text-pink-400" />
              <span>バックエンド（127.0.0.1:18429）に接続中...</span>
            </div>
          ) : needsAdopt ? (
            /* === 初回の「本当にこの子を飼いますか？」 === */
            <AdoptScreen onAdopted={refreshStatus} />
          ) : tab === "stage" ? (
            /* === STAGE TAB === */
            <div className="h-full grid grid-cols-12 gap-4">
              {/* Left Column: Pixel Art Stage */}
              <div
                onClick={handlePet}
                title="クリックでなでる（Adaption APIが反応）"
                className={`col-span-6 relative rounded-xl overflow-hidden border cursor-pointer flex flex-col items-center justify-center ${
                  isDopa
                    ? "bg-gradient-to-b from-[#17092e] via-[#260b47] to-[#130624] border-pink-500/40 shadow-[inset_0_0_40px_rgba(236,72,153,0.18)]"
                    : isSero
                      ? "bg-gradient-to-b from-[#082f49] via-[#0c4a6e] to-[#064e3b] border-emerald-400/40 shadow-[inset_0_0_40px_rgba(16,185,129,0.18)]"
                      : "bg-gradient-to-b from-[#111827] via-[#1e293b] to-[#0f172a] border-sky-400/30"
                }`}
              >
                <div className="absolute top-3 left-3 z-10 px-3 py-1 rounded-full bg-slate-950/65 backdrop-blur-md border border-white/15 text-xs font-bold text-slate-100">
                  {status.name} • Stage {status.stage}
                </div>

                <div className="absolute top-3 right-3 z-10 px-2.5 py-1 rounded-full bg-slate-950/65 backdrop-blur-md border border-white/10 text-[10px] font-bold">
                  {status.paused ? (
                    <span className="text-slate-400 inline-flex items-center gap-1">
                      <Pause className="w-2.5 h-2.5" /> PAUSED
                    </span>
                  ) : status.activity === "dopa" ? (
                    <span className="text-pink-400 inline-flex items-center gap-1">
                      <Zap className="w-2.5 h-2.5" /> DOPA 検知中
                    </span>
                  ) : status.activity === "sero" ? (
                    <span className="text-emerald-400 inline-flex items-center gap-1">
                      <Leaf className="w-2.5 h-2.5" /> SERO 検知中
                    </span>
                  ) : (
                    <span className="text-slate-300">様子見中</span>
                  )}
                </div>

                {isDopa ? (
                  <>
                    <div className="absolute top-[22%] w-36 h-36 rounded-full bg-gradient-to-b from-amber-300 via-pink-500 to-fuchsia-700 opacity-80 blur-[0.5px]" />
                    <div className="absolute top-[41%] w-40 h-1 bg-[#260b47]" />
                    <div className="absolute top-[45%] w-40 h-1.5 bg-[#220a3f]" />
                    <div className="absolute top-[50%] w-40 h-2 bg-[#1c0834]" />
                    <div className="absolute inset-x-0 bottom-0 h-[44%] overflow-hidden border-t border-pink-400/70 bg-[#1a0730]/80">
                      <div className="w-[140%] -ml-[20%] h-full synth-grid" />
                    </div>
                  </>
                ) : isSero ? (
                  <>
                    <div className="absolute top-10 right-10 w-16 h-16 rounded-full bg-amber-300/90 shadow-[0_0_32px_rgba(253,224,71,0.65)]" />
                    <div className="absolute -bottom-16 -left-10 w-[130%] h-40 rounded-[50%] bg-emerald-700/75 border-t-2 border-emerald-400/60" />
                  </>
                ) : (
                  <div className="absolute inset-x-0 bottom-0 h-24 bg-slate-900/60 border-t border-sky-400/30" />
                )}

                <div className="relative z-10 flex flex-col items-center mt-8">
                  <img
                    src={spriteUrl(status.form_id, frame)}
                    alt={status.name}
                    className={`pixelated w-36 h-36 drop-shadow-[0_10px_18px_rgba(0,0,0,0.6)] ${
                      isDopa ? "animate-bounce-dopa" : "animate-float-slow"
                    }`}
                    draggable={false}
                  />
                  <div className="w-24 h-3 rounded-full bg-black/45 blur-[2px] -mt-2" />
                </div>

                {/* Floating SVG Hearts on Click */}
                {hearts.map((id) => (
                  <Heart
                    key={id}
                    className="animate-heart-pop absolute z-20 top-1/3 right-1/3 w-6 h-6 text-pink-400 fill-pink-400 pointer-events-none"
                  />
                ))}

                <div className="absolute bottom-2.5 right-3 z-10 text-[10px] text-slate-300/80">
                  クリックでなでる
                </div>
              </div>

              {/* Right Column: Speech Bubble + Points Card */}
              <div className="col-span-6 flex flex-col gap-3">
                <div className="rounded-xl bg-white/[0.04] border border-white/10 p-3 flex items-stretch gap-3 min-h-[76px]">
                  <div
                    style={{ backgroundColor: status.dialogue_accent || status.accent_color }}
                    className="w-1.5 rounded-full shrink-0"
                  />
                  <div className="flex-1 flex flex-col justify-center">
                    <div className="text-[10px] font-bold text-slate-400 mb-0.5">
                      {status.persona_title || status.name}
                    </div>
                    <p className="text-[13px] leading-snug font-medium text-slate-100">
                      {status.dialogue}
                    </p>
                  </div>
                </div>

                <div className="flex-1 rounded-xl bg-white/[0.04] border border-white/10 p-3.5 flex flex-col justify-between">
                  {/* Hobby Pills */}
                  <div className="flex flex-wrap items-center gap-1.5">
                    {(status.hobbies.length > 0 ? status.hobbies : ["PC観察"]).map((tag) => (
                      <span
                        key={tag}
                        className="px-2.5 py-0.5 rounded-full bg-slate-800/90 border border-white/10 text-[11px] font-semibold text-slate-200"
                      >
                        #{tag}
                      </span>
                    ))}
                  </div>

                  {/* Point Cards (1 min = 1 pt) */}
                  <div className="my-1.5">
                    <div className="grid grid-cols-2 gap-2">
                      <div className="rounded-lg bg-pink-500/10 border border-pink-400/30 px-2.5 py-2">
                        <div className="flex items-center justify-between text-[10px] font-bold text-pink-300">
                          <span className="inline-flex items-center gap-1">
                            <Zap className="w-3 h-3" /> DOPA PT
                          </span>
                          <span className="text-pink-400/80">あと {60 - status.dopa_sec_mod}秒</span>
                        </div>
                        <div className="text-xl font-extrabold text-pink-300 leading-tight mt-0.5">
                          {status.dopa_pt} <span className="text-xs font-bold text-pink-400/80">pt</span>
                        </div>
                        <div className="h-1 rounded-full bg-slate-800 overflow-hidden mt-1.5">
                          <div
                            style={{ width: `${Math.round((status.dopa_sec_mod / 60) * 100)}%` }}
                            className="h-full bg-pink-400 transition-all duration-300"
                          />
                        </div>
                      </div>

                      <div className="rounded-lg bg-emerald-500/10 border border-emerald-400/30 px-2.5 py-2">
                        <div className="flex items-center justify-between text-[10px] font-bold text-emerald-300">
                          <span className="inline-flex items-center gap-1">
                            <Leaf className="w-3 h-3" /> SERO PT
                          </span>
                          <span className="text-emerald-400/80">あと {60 - status.sero_sec_mod}秒</span>
                        </div>
                        <div className="text-xl font-extrabold text-emerald-300 leading-tight mt-0.5">
                          {status.sero_pt} <span className="text-xs font-bold text-emerald-400/80">pt</span>
                        </div>
                        <div className="h-1 rounded-full bg-slate-800 overflow-hidden mt-1.5">
                          <div
                            style={{ width: `${Math.round((status.sero_sec_mod / 60) * 100)}%` }}
                            className="h-full bg-emerald-400 transition-all duration-300"
                          />
                        </div>
                      </div>
                    </div>

                    <div className="mt-1.5 px-2.5 py-1 rounded-md bg-slate-900/70 border border-white/10 text-[10px] font-semibold text-slate-300 flex items-center justify-center gap-1.5">
                      {Math.abs(diff) < reqDiff ? (
                        <>
                          <Scale className="w-3 h-3 text-sky-400" />
                          <span>差 {Math.abs(diff)} pt（差 {reqDiff} pt 未満 → ふつう／バランス系）</span>
                        </>
                      ) : diff > 0 ? (
                        <>
                          <Leaf className="w-3 h-3 text-emerald-400" />
                          <span>セロが +{diff} pt リード中（セロ系ルート）</span>
                        </>
                      ) : (
                        <>
                          <Zap className="w-3 h-3 text-pink-400" />
                          <span>ドパが +{Math.abs(diff)} pt リード中（ドパ系ルート）</span>
                        </>
                      )}
                    </div>
                  </div>

                  {/* Evolution Progress */}
                  <div className="mb-2">
                    <div className="flex items-center justify-between text-[11px] mb-1">
                      <span className="font-bold text-slate-300 tracking-wide">EVOLUTION PROGRESS</span>
                      <span className="font-bold text-slate-200">{evoPct}%</span>
                    </div>
                    <div className="h-2 rounded-full bg-slate-800 overflow-hidden">
                      <div
                        style={{ width: `${evoPct}%` }}
                        className={`h-full rounded-full transition-all duration-500 bg-gradient-to-r ${
                          isDopa ? "from-pink-500 to-amber-300" : "from-emerald-400 to-cyan-400"
                        }`}
                      />
                    </div>
                    <div className="text-[10px] text-slate-400 mt-1 flex justify-between">
                      <span>{status.evo_remaining}</span>
                      <span className="truncate max-w-[160px] text-slate-500">
                        {status.process_name || "監視待機中"}
                      </span>
                    </div>
                  </div>

                  {/* 4 Quick Action Buttons */}
                  {/* ドパる・セロるのボタンは文字が長いので、少し広くしている */}
                  <div className="grid grid-cols-[1fr_1fr_1.8fr_1fr] gap-1.5 pt-1">
                    <button
                      onClick={handlePet}
                      className="flex items-center justify-center gap-1 py-1.5 rounded-lg bg-slate-800/90 hover:bg-pink-500/25 border border-white/10 text-[11px] font-bold transition cursor-pointer"
                    >
                      <Heart className="w-3.5 h-3.5 text-pink-400" />
                      Pet
                    </button>
                    <button
                      onClick={() => runAction("reishou")}
                      className="flex items-center justify-center gap-1 py-1.5 rounded-lg bg-slate-800/90 hover:bg-indigo-500/25 border border-white/10 text-[11px] font-bold transition cursor-pointer"
                    >
                      <Meh className="w-3.5 h-3.5 text-indigo-400" />
                      冷笑
                    </button>
                    <button
                      onClick={() => runAction("toggle_frenemy")}
                      title={`ドパる・セロる（いまは${status.frenemy_enabled ? "オン" : "オフ"}）`}
                      aria-pressed={status.frenemy_enabled}
                      className={`flex items-center justify-center gap-1.5 px-1.5 py-1.5 rounded-lg border text-[11px] font-bold whitespace-nowrap transition cursor-pointer ${
                        status.frenemy_enabled
                          ? "bg-gradient-to-r from-pink-500/20 to-emerald-500/20 border-pink-300/40 text-pink-100"
                          : "bg-slate-800/90 border-white/10 text-slate-400"
                      }`}
                    >
                      {/* 小さなスイッチの形で、オン/オフを色だけでなく形でも分かるようにする */}
                      <span
                        className={`relative w-5 h-3 rounded-full shrink-0 transition-colors ${
                          status.frenemy_enabled ? "bg-pink-400" : "bg-slate-600"
                        }`}
                      >
                        <span
                          className={`absolute top-[2px] w-2 h-2 rounded-full bg-white transition-all ${
                            status.frenemy_enabled ? "left-[10px]" : "left-[2px]"
                          }`}
                        />
                      </span>
                      ドパる・セロる
                    </button>
                    <button
                      onClick={() => runAction("toggle_pause")}
                      className="flex items-center justify-center gap-1 py-1.5 rounded-lg bg-slate-800/90 hover:bg-white/10 border border-white/10 text-[11px] font-bold transition cursor-pointer"
                    >
                      {status.paused ? (
                        <Play className="w-3.5 h-3.5 text-emerald-400" />
                      ) : (
                        <Pause className="w-3.5 h-3.5" />
                      )}
                      {status.paused ? "再開" : "停止"}
                    </button>
                  </div>
                </div>
              </div>
            </div>
          ) : tab === "stats" ? (
            /* === STATS & ENCYCLOPEDIA TAB === */
            <div className="grid grid-cols-12 gap-4 h-full">
              <div className="col-span-7 rounded-xl bg-white/[0.04] border border-white/10 p-3 flex flex-col">
                <div className="flex items-center justify-between mb-2">
                  <span className="text-xs font-bold text-slate-200 inline-flex items-center gap-1.5">
                    <BookOpen className="w-3.5 h-3.5 text-cyan-400" /> 進化図鑑
                  </span>
                  <span className="text-[11px] font-bold text-cyan-300">
                    {status.unlocked_forms.length} / {status.all_forms.length} 解放
                  </span>
                </div>
                <div className="grid grid-cols-4 gap-2 flex-1">
                  {status.all_forms.map((f) => {
                    const open = status.unlocked_forms.includes(f.form_id);
                    return (
                      <div
                        key={f.form_id}
                        style={{ borderColor: open ? `${f.accent_color}66` : "rgba(255,255,255,0.08)" }}
                        className={`rounded-lg border p-1.5 flex flex-col items-center justify-center ${
                          open ? "bg-slate-800/70" : "bg-slate-950/60"
                        }`}
                      >
                        <img
                          src={spriteUrl(f.form_id, 0)}
                          alt={f.name}
                          className={`pixelated w-9 h-9 ${open ? "" : "brightness-0 opacity-35"}`}
                          draggable={false}
                        />
                        <span
                          className={`text-[9px] mt-1 truncate max-w-full ${
                            open ? "text-slate-100 font-bold" : "text-slate-500"
                          }`}
                        >
                          {open ? f.name : "？？？"}
                        </span>
                      </div>
                    );
                  })}
                </div>
              </div>

              <div className="col-span-5 flex flex-col gap-3">
                <div className="rounded-xl bg-white/[0.04] border border-white/10 p-3">
                  <div className="text-xs font-bold text-slate-200 mb-2 inline-flex items-center gap-1.5">
                    <BarChart3 className="w-3.5 h-3.5 text-sky-400" /> 今日の記録
                  </div>
                  <div className="flex justify-between text-xs font-bold mb-1">
                    <span className="text-emerald-400 inline-flex items-center gap-1">
                      <Leaf className="w-3 h-3" /> セロ: {formatDuration(status.today_sero_sec)}
                    </span>
                    <span className="text-pink-400 inline-flex items-center gap-1">
                      <Zap className="w-3 h-3" /> ドパ: {formatDuration(status.today_dopa_sec)}
                    </span>
                  </div>
                  <div className="text-[11px] text-slate-400 mt-1 inline-flex items-center gap-1">
                    <Zap className="w-3 h-3 text-pink-400" />
                    <Leaf className="w-3 h-3 -ml-1 text-emerald-400" /> 通算ドパる・セロる:{" "}
                    <b className="text-pink-300">{status.frenemy_count}回</b>
                  </div>
                </div>

                <div className="flex-1 rounded-xl bg-white/[0.04] border border-white/10 p-3">
                  <div className="text-xs font-bold text-slate-200 mb-2 inline-flex items-center gap-1.5">
                    <Brain className="w-3.5 h-3.5 text-indigo-400" /> Adaption 学習ログ
                  </div>
                  <div className="space-y-2">
                    {status.top_apps.length === 0 ? (
                      <div className="text-xs text-slate-500">まだ利用履歴がありません</div>
                    ) : (
                      status.top_apps.map((item, idx) => {
                        const maxSec = Math.max(1, status.top_apps[0].sec);
                        const w = Math.max(8, Math.round((item.sec / maxSec) * 100));
                        return (
                          <div key={item.name} className="text-[11px]">
                            <div className="flex justify-between mb-0.5">
                              <span className="truncate text-slate-200 max-w-[140px]">{item.name}</span>
                              <span className="text-slate-400">{formatDuration(item.sec)}</span>
                            </div>
                            <div className="h-1.5 rounded-full bg-slate-800 overflow-hidden">
                              <div
                                style={{ width: `${w}%` }}
                                className={`h-full rounded-full ${
                                  idx === 0 && isDopa ? "bg-pink-500" : "bg-emerald-400"
                                }`}
                              />
                            </div>
                          </div>
                        );
                      })
                    )}
                  </div>
                </div>
              </div>
            </div>
          ) : tab === "settings" ? (
            /* === SETTINGS TAB === */
            <SettingsTab status={status} onSaved={refreshStatus} />
          ) : (
            /* === DEBUG TAB === */
            /* ボタンが増えて1画面に入らないので h-full をつけず、main の中でスクロールさせる */
            <div className="grid grid-cols-12 gap-4">
              <div className="col-span-6 rounded-xl bg-white/[0.04] border border-white/10 p-3 flex flex-col justify-between">
                <div>
                  <div className="flex items-center justify-between mb-2">
                    <div className="flex items-center gap-1.5 text-xs font-bold text-slate-200">
                      <Wrench className="w-3.5 h-3.5 text-cyan-400" />
                      形態の即変身
                    </div>
                    <button
                      onClick={() => {
                        setDebugUnlocked(false);
                        setTab("stage");
                      }}
                      className="text-[10px] px-2 py-0.5 rounded bg-slate-800 hover:bg-slate-700 text-slate-400 hover:text-slate-200 cursor-pointer"
                    >
                      Debugを隠す
                    </button>
                  </div>
                  <div className="grid grid-cols-2 gap-1.5 mb-3">
                    <button
                      onClick={() => runAction("debug_set_form", { form_id: "teen_sero" })}
                      className="py-1.5 px-2 rounded-lg text-xs font-bold text-white bg-emerald-600/80 hover:bg-emerald-500 transition cursor-pointer inline-flex items-center justify-center gap-1"
                    >
                      <Leaf className="w-3.5 h-3.5" /> セロガキ
                    </button>
                    <button
                      onClick={() => runAction("debug_set_form", { form_id: "teen_dopa" })}
                      className="py-1.5 px-2 rounded-lg text-xs font-bold text-white bg-pink-600/80 hover:bg-pink-500 transition cursor-pointer inline-flex items-center justify-center gap-1"
                    >
                      <Zap className="w-3.5 h-3.5" /> ドパガキ
                    </button>
                    <button
                      onClick={() => runAction("debug_set_form", { form_id: "final_sero" })}
                      className="py-1.5 px-2 rounded-lg text-xs font-bold text-white bg-teal-600/80 hover:bg-teal-500 transition cursor-pointer inline-flex items-center justify-center gap-1"
                    >
                      <Sparkles className="w-3.5 h-3.5" /> 悟りセロガキ
                    </button>
                    <button
                      onClick={() => runAction("debug_set_form", { form_id: "final_dopa" })}
                      className="py-1.5 px-2 rounded-lg text-xs font-bold text-white bg-fuchsia-600/80 hover:bg-fuchsia-500 transition cursor-pointer inline-flex items-center justify-center gap-1"
                    >
                      <Flame className="w-3.5 h-3.5" /> 限界ドパガキ
                    </button>
                  </div>

                  <div className="text-[11px] text-slate-400 mb-1.5 flex items-center gap-2">
                    <span>ポイント加算テスト:</span>
                    <span className="text-pink-300 inline-flex items-center gap-0.5">
                      <Zap className="w-3 h-3" /> {status.dopa_pt}pt
                    </span>
                    <span className="text-emerald-300 inline-flex items-center gap-0.5">
                      <Leaf className="w-3 h-3" /> {status.sero_pt}pt
                    </span>
                  </div>
                  <div className="grid grid-cols-4 gap-1.5">
                    <button
                      onClick={() => runAction("debug_add_points", { kind: "dopa", points: 1 })}
                      className="py-1.5 rounded-lg bg-pink-600/80 hover:bg-pink-500 text-[11px] font-bold cursor-pointer inline-flex items-center justify-center gap-0.5"
                    >
                      <Zap className="w-3 h-3" /> +1
                    </button>
                    <button
                      onClick={() => runAction("debug_add_points", { kind: "dopa", points: 5 })}
                      className="py-1.5 rounded-lg bg-fuchsia-600/80 hover:bg-fuchsia-500 text-[11px] font-bold cursor-pointer inline-flex items-center justify-center gap-0.5"
                    >
                      <Zap className="w-3 h-3" /> +5
                    </button>
                    <button
                      onClick={() => runAction("debug_add_points", { kind: "sero", points: 1 })}
                      className="py-1.5 rounded-lg bg-emerald-600/80 hover:bg-emerald-500 text-[11px] font-bold cursor-pointer inline-flex items-center justify-center gap-0.5"
                    >
                      <Leaf className="w-3 h-3" /> +1
                    </button>
                    <button
                      onClick={() => runAction("debug_add_points", { kind: "sero", points: 5 })}
                      className="py-1.5 rounded-lg bg-teal-600/80 hover:bg-teal-500 text-[11px] font-bold cursor-pointer inline-flex items-center justify-center gap-0.5"
                    >
                      <Leaf className="w-3 h-3" /> +5
                    </button>
                  </div>
                </div>

                <div className="pt-2 border-t border-white/10 space-y-1.5">
                  <div className="text-[11px] text-slate-400 inline-flex items-center gap-1">
                    <Brain className="w-3 h-3 text-indigo-400" /> Adaption:{" "}
                    {status.adaption_enabled ? `接続OK (${status.adaption_model})` : "ローカルモード"}
                  </div>
                  <div className="grid grid-cols-2 gap-1.5">
                    <button
                      onClick={() => runAction("adapt_now")}
                      className="flex items-center justify-center gap-1 py-1.5 rounded-lg bg-blue-600/80 hover:bg-blue-500 text-xs font-bold cursor-pointer"
                    >
                      <Brain className="w-3.5 h-3.5" /> 趣味更新
                    </button>
                    <button
                      onClick={() => runAction("reishou")}
                      className="flex items-center justify-center gap-1 py-1.5 rounded-lg bg-indigo-600/80 hover:bg-indigo-500 text-xs font-bold cursor-pointer"
                    >
                      <Meh className="w-3.5 h-3.5" /> 今すぐ冷笑
                    </button>
                  </div>
                  <div className="grid grid-cols-2 gap-1.5">
                    <button
                      onClick={() => runAction("check_update")}
                      className="flex items-center justify-center gap-1 py-1.5 rounded-lg bg-slate-800 hover:bg-sky-500/30 border border-white/10 text-[11px] text-sky-200 cursor-pointer"
                    >
                      <RefreshCw className="w-3 h-3" />
                      更新確認 (v{status.update_info?.current_version ?? "1.0.0"})
                    </button>
                    <button
                      onClick={() => runAction("reset_growth")}
                      className="flex items-center justify-center gap-1 py-1.5 rounded-lg bg-slate-800 hover:bg-red-500/30 border border-white/10 text-[11px] text-slate-300 cursor-pointer"
                    >
                      <RotateCcw className="w-3 h-3" /> リセット
                    </button>
                  </div>
                </div>
              </div>

              <div className="col-span-6 rounded-xl bg-white/[0.04] border border-white/10 p-3 flex flex-col gap-1.5">
                {/* キャラを呼び出す（デスクトップペットの試作用） */}
                <div className="flex items-center gap-1.5 text-xs font-bold text-slate-200 mb-1">
                  <PawPrint className="w-3.5 h-3.5 text-sky-300" />
                  キャラを呼び出す
                </div>
                <div className="grid grid-cols-2 gap-1.5 mb-2">
                  <button
                    onClick={() => invoke("desktop_pet_summon").catch(() => {})}
                    title="デスクトップペットをオンにして、カーソルがある画面の真ん中に出します"
                    className="flex items-center justify-center gap-1 py-1.5 rounded-lg bg-sky-700/80 hover:bg-sky-600 text-xs font-bold cursor-pointer"
                  >
                    <Monitor className="w-3.5 h-3.5 shrink-0" /> デスクトップに呼ぶ
                  </button>
                  <button
                    onClick={() => runAction("yt_command", { command: "browser_pet" })}
                    title="Chrome拡張に合図を送り、いま見ているページにキャラを出します"
                    className="flex items-center justify-center gap-1 py-1.5 rounded-lg bg-indigo-700/80 hover:bg-indigo-600 text-xs font-bold cursor-pointer"
                  >
                    <Globe className="w-3.5 h-3.5 shrink-0" /> ブラウザに呼ぶ (拡張)
                  </button>
                  <button
                    onClick={() => invoke("desktop_pet_jump").catch(() => {})}
                    title="いちばん近い乗れるウィンドウへ乗りにいかせます。見つけたウィンドウの一覧は npm run tauri dev のターミナルに出ます"
                    className="col-span-2 flex items-center justify-center gap-1 py-1.5 rounded-lg bg-violet-700/80 hover:bg-violet-600 text-xs font-bold cursor-pointer"
                  >
                    <PawPrint className="w-3.5 h-3.5 shrink-0" /> 近くのウィンドウに乗せる
                  </button>
                </div>
                {/* YouTube 拡張の手動テスト（ここで押したときだけ動く） */}
                <div className="flex items-center gap-1.5 text-xs font-bold text-slate-200 mb-1">
                  <Globe className="w-3.5 h-3.5 text-rose-300" />
                  YouTube 拡張のテスト
                </div>
                <button
                  onClick={() => runAction("yt_command", { command: "sero_calm" })}
                  className="text-left px-3 py-1.5 rounded-lg bg-cyan-700/80 hover:bg-cyan-600 text-xs font-bold cursor-pointer flex items-center gap-1.5"
                >
                  <EyeOff className="w-3.5 h-3.5 shrink-0" /> YouTubeを 0.75倍速＆モノクロ化 (拡張)
                </button>
                <button
                  onClick={() => runAction("yt_command", { command: "speed_2x" })}
                  className="text-left px-3 py-1.5 rounded-lg bg-orange-600/80 hover:bg-orange-500 text-xs font-bold cursor-pointer flex items-center gap-1.5"
                >
                  <FastForward className="w-3.5 h-3.5 shrink-0" /> YouTube動画を 2倍速 (拡張)
                </button>
                <button
                  onClick={() => runAction("yt_command", { command: "scroll_shorts" })}
                  className="text-left px-3 py-1.5 rounded-lg bg-rose-600/80 hover:bg-rose-500 text-xs font-bold cursor-pointer flex items-center gap-1.5"
                >
                  <SkipForward className="w-3.5 h-3.5 shrink-0" /> Shortsスクロール / おすすめ再生 (拡張)
                </button>
              </div>

              {/* ドパる・セロるのテスト。条件・確率・待ち時間を無視して今すぐ始める（Tauri コマンド） */}
              {status.mischief && (
                <div className="col-span-12 rounded-xl bg-white/[0.04] border border-white/10 p-3 flex flex-col gap-2">
                  <div className="flex items-center justify-between">
                    <div className="flex items-center gap-1.5 text-xs font-bold text-slate-200">
                      <Flame className="w-3.5 h-3.5 text-pink-400" />
                      ドパる・セロる 即発動
                    </div>
                    <div className="flex items-center gap-3 text-[11px] font-bold">
                      <span className="text-pink-300 inline-flex items-center gap-1">
                        <Zap className="w-3 h-3" /> 刺激 {status.mischief.shigeki}
                      </span>
                      <span className="text-emerald-300 inline-flex items-center gap-1">
                        <Leaf className="w-3 h-3" /> 落ち着き {status.mischief.ochitsuki}
                      </span>
                      <span className="text-slate-400 font-semibold">
                        {status.mischief.active
                          ? `実行中: ${status.mischief.active.kind}（${status.mischief.active.phase}）`
                          : "実行中: なし"}
                      </span>
                    </div>
                  </div>
                  <div className="grid grid-cols-4 gap-1.5">
                    {MISCHIEF_KINDS.map((k) => {
                      const Icon = k.icon;
                      return (
                        <button
                          key={k.id}
                          onClick={() => runDebugMischief(k.id, k.label)}
                          title={k.desc}
                          className={`px-2 py-1.5 rounded-lg text-[11px] font-bold cursor-pointer flex items-center gap-1.5 ${
                            k.side === "doparu"
                              ? "bg-pink-600/75 hover:bg-pink-500"
                              : "bg-emerald-600/75 hover:bg-emerald-500"
                          }`}
                        >
                          <Icon className="w-3.5 h-3.5 shrink-0" />
                          <span className="truncate">今すぐ: {k.label}</span>
                        </button>
                      );
                    })}
                    <button
                      onClick={() => runDebugMischief("drain", "ゲージを空にする")}
                      title="刺激と落ち着きのゲージを両方 0 にします"
                      className="px-2 py-1.5 rounded-lg bg-slate-800 hover:bg-amber-500/30 border border-white/10 text-[11px] font-bold text-amber-200 cursor-pointer"
                    >
                      ゲージを空にする
                    </button>
                  </div>
                  <div className="flex items-center justify-between gap-2">
                    <button
                      onClick={resetAdoption}
                      title="adopted を false に戻して、初回の「本当にこの子を飼いますか？」を出します"
                      className="px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-sky-500/30 border border-white/10 text-[11px] font-bold text-sky-200 cursor-pointer inline-flex items-center gap-1.5"
                    >
                      <Egg className="w-3.5 h-3.5" /> 確認画面をもう一度出す
                    </button>
                    {debugNote && <span className="text-[11px] text-slate-400 truncate">{debugNote}</span>}
                  </div>
                </div>
              )}
            </div>
          )}
        </main>
      </div>
    </div>
  );
}

/** モデル名の出どころの表示名（status.adaption_model_source / summary.model_source） */
const MODEL_SOURCE_LABEL: Record<AdaptionModelSource, string> = {
  settings: "設定タブ",
  env: ".env",
  default: "既定",
};

/* === 設定タブ: Adaption API のキーとモデル名 === */
function SettingsTab({ status, onSaved }: { status: PetStatus; onSaved: () => Promise<void> }) {
  // 入力欄の中身。APIキーは保存に成功したらすぐ空にする（state に残し続けない）
  const [apiKey, setApiKey] = useState("");
  const [model, setModel] = useState("");
  const [saving, setSaving] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  // 「保存しました」は数秒で消す
  useEffect(() => {
    if (!message) return;
    const t = setTimeout(() => setMessage(null), 3000);
    return () => clearTimeout(t);
  }, [message]);

  const source = status.adaption_key_source;
  const hasSavedKey = source === "settings";
  // 「設定したモデルを消す」は設定タブで保存したモデルがあるときだけ出す
  const hasSavedModel = status.adaption_model_source === "settings";
  const canSave = !saving && (apiKey.trim() !== "" || model.trim() !== "");

  // Rust 側の save_adaption_settings に送る値のルール:
  //   apiKey:   文字列 → 新しいキーとして保存 / null → 今のキーのまま
  //   model:    ""     → 保存したモデルを消す（.env のモデル → 既定の順に戻る） / 文字列 → 保存 / null → 今のまま
  //   clearKey: true   → 保存したキーを消す（.env にキーがあればそちらに戻る）
  // ※ Rust の引数 api_key / clear_key は、JS からは apiKey / clearKey（camelCase）で渡す
  // doneText は関数も渡せる（保存後の実際の状態＝戻り値の summary を使って文言を作るため）
  const submit = async (
    apiKeyArg: string | null,
    modelArg: string | null,
    clearKey: boolean,
    doneText: string | ((summary: AdaptionSummary) => string),
  ) => {
    if (saving) return; // 二重押し防止
    setSaving(true);
    setError(null);
    setMessage(null);
    try {
      const summary = await invoke<AdaptionSummary>("save_adaption_settings", {
        apiKey: apiKeyArg,
        model: modelArg,
        clearKey,
      });
      setApiKey("");
      setModel("");
      setMessage(typeof doneText === "function" ? doneText(summary) : doneText);
      await onSaved();
    } catch (e) {
      // Rust の Err(String) はそのまま文字列で返ってくる
      setError(typeof e === "string" ? e : "保存に失敗しました");
    } finally {
      setSaving(false);
    }
  };

  const handleSave = () => {
    const k = apiKey.trim();
    const m = model.trim();
    // 空欄は「変更なし」なので null を送る
    submit(k === "" ? null : k, m === "" ? null : m, false, "保存しました");
  };

  const statusLine =
    source === "settings"
      ? `設定画面のキーを使用中 (${status.adaption_key_hint})`
      : source === "env"
        ? `.env のキーを使用中 (${status.adaption_key_hint})`
        : "未設定（ローカルモードで動きます）";

  return (
    // Adaption の設定の下に、ドパる・セロるの設定を並べる（入りきらないぶんは main の中でスクロール）
    <div className="flex flex-col gap-4">
      <div className="grid grid-cols-12 gap-4">
        <div className="col-span-7 rounded-xl bg-white/[0.04] border border-white/10 p-3 flex flex-col gap-3">
          <div>
            <div className="text-xs font-bold text-slate-200 mb-1.5 inline-flex items-center gap-1.5">
              <KeyRound className="w-3.5 h-3.5 text-indigo-400" /> Adaption API
            </div>
            <div
              className={`text-[11px] font-semibold ${
                source === "none" ? "text-slate-400" : "text-emerald-300"
              }`}
            >
              {statusLine}
            </div>
            <div className="text-[11px] text-slate-400 mt-0.5">
              使用中のモデル: <span className="text-slate-200">{status.adaption_model}</span>{" "}
              <span className="text-slate-500">({MODEL_SOURCE_LABEL[status.adaption_model_source]})</span>
            </div>
          </div>

          <label className="flex flex-col gap-1">
            <span className="text-[11px] font-bold text-slate-300">APIキー</span>
            <input
              type="password"
              autoComplete="off"
              spellCheck={false}
              value={apiKey}
              onChange={(e) => setApiKey(e.target.value)}
              placeholder={hasSavedKey ? "保存済み（変えるときだけ入力）" : "APIキーを貼り付け"}
              className="px-2.5 py-1.5 rounded-lg bg-slate-900/80 border border-white/10 text-xs text-slate-100 placeholder:text-slate-500 outline-none focus:border-indigo-400/60"
            />
          </label>

          {/* ボタンを含むので label ではなく div にしている */}
          <div className="flex flex-col gap-1">
            <span className="text-[11px] font-bold text-slate-300 flex items-center justify-between">
              <span>モデル名（任意）</span>
              {hasSavedModel && (
                <button
                  type="button"
                  disabled={saving}
                  onClick={() =>
                    submit(null, "", false, (s) =>
                      // 消したあとは .env のモデル、それも無ければ既定のモデルになる
                      `設定したモデルを消しました（いまは ${s.model_source === "env" ? ".env の" : "既定の"} ${s.model} を使用）`,
                    )
                  }
                  className="text-[10px] px-2 py-0.5 rounded bg-slate-800 hover:bg-slate-700 disabled:opacity-40 text-slate-400 hover:text-slate-200 cursor-pointer disabled:cursor-default"
                >
                  設定したモデルを消す
                </button>
              )}
            </span>
            <input
              type="text"
              autoComplete="off"
              spellCheck={false}
              value={model}
              onChange={(e) => setModel(e.target.value)}
              placeholder={status.adaption_model}
              aria-label="モデル名"
              className="px-2.5 py-1.5 rounded-lg bg-slate-900/80 border border-white/10 text-xs text-slate-100 placeholder:text-slate-500 outline-none focus:border-indigo-400/60"
            />
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={!canSave}
              onClick={handleSave}
              className="flex items-center justify-center gap-1 px-4 py-1.5 rounded-lg bg-indigo-600/85 hover:bg-indigo-500 disabled:opacity-40 disabled:hover:bg-indigo-600/85 text-xs font-bold cursor-pointer disabled:cursor-default"
            >
              <Save className="w-3.5 h-3.5" /> {saving ? "保存中..." : "保存"}
            </button>
            {hasSavedKey && (
              <button
                type="button"
                disabled={saving}
                onClick={() => submit(null, null, true, "保存したキーを消しました")}
                className="flex items-center justify-center gap-1 px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-red-500/30 border border-white/10 disabled:opacity-40 text-[11px] text-slate-300 cursor-pointer disabled:cursor-default"
              >
                <Trash2 className="w-3 h-3" /> 保存したキーを消す
              </button>
            )}
          </div>

          {message && <div className="text-[11px] font-semibold text-emerald-300">{message}</div>}
          {error && <div className="text-[11px] font-semibold text-red-400">{error}</div>}
        </div>

        <div className="col-span-5 rounded-xl bg-white/[0.04] border border-white/10 p-3 flex flex-col gap-2 text-[11px] leading-relaxed text-slate-400">
          <div className="text-xs font-bold text-slate-200">キーの保存について</div>
          <p>
            キーはこのPCのアプリ用データフォルダ（%APPDATA%\com.dopasero.pet）の{" "}
            <span className="text-slate-200">adaption_settings.json</span> にだけ保存されます。exe
            やインストーラーには入りません。
          </p>
          <p>設定画面で保存したキーは .env のキーより優先されます。保存するとすぐ反映され、再起動はいりません。</p>
          <p>
            モデル名を空のままにすると、.env の ADAPTION_MODEL、それも無ければ既定の{" "}
            <span className="text-slate-200">{status.adaption_default_model}</span> を使います。
          </p>
          <p>キーが無いときは、ネットにつながずにローカルモードで動きます。</p>
        </div>
      </div>

      {/* mischief が無い（古いバックエンド）ときは出さない */}
      {status.mischief && <MischiefSettings status={status} onSaved={onSaved} />}
    </div>
  );
}
