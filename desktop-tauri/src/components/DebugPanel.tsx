// 隠しのデバッグ画面。部屋のこどもを10回さわると出る（ハッカソンのデモ用）。
// 中身は前のバージョンの Debug タブそのまま。部屋の上にかぶせて出す
import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Brain, Egg, FastForward, Flame, Globe, Leaf, Meh, Monitor, PawPrint, RefreshCw, RotateCcw, SkipForward, EyeOff, Wrench, X, Zap } from "lucide-react";
import { fetchStatus, sendAction } from "../api";
import type { PetStatus } from "../types";
import { TIME_PHASES, type TimeOverride } from "../room/timeOfDay";
import { MISCHIEF_KINDS } from "./mischiefKinds";

export function DebugPanel({
  status,
  onStatus,
  onHide,
  timeOverride = "auto",
  onTimeOverride,
}: {
  status: PetStatus;
  onStatus: (s: PetStatus) => void;
  onHide: () => void;
  timeOverride?: TimeOverride;
  onTimeOverride?: (t: TimeOverride) => void;
}) {
  // ドパる・セロるボタンの結果（うまくいかなかったときに見えるように）
  const [debugNote, setDebugNote] = useState<string | null>(null);

  const refreshStatus = async () => {
    const s = await fetchStatus();
    if (s) onStatus(s);
  };
  const runAction = async (action: string, extra: Record<string, unknown> = {}) => {
    await sendAction(action, extra);
    await refreshStatus();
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
    // adopted が false になると、部屋の代わりに確認画面が出る
    onHide();
    await refreshStatus();
  };

  return (
    <div className="absolute inset-0 z-50 overflow-y-auto rounded-[26px] bg-[#0b1020]/96 p-4 text-slate-100">
      <div className="flex items-center justify-between mb-3">
        <span className="text-xs font-extrabold tracking-wide">Debug</span>
        <button onClick={onHide} title="とじる" className="p-1 rounded-md text-slate-400 hover:text-white hover:bg-white/10 cursor-pointer">
          <X className="w-4 h-4" />
        </button>
      </div>
    <div className="grid grid-cols-12 gap-4">
      <div className="col-span-6 rounded-xl bg-white/[0.04] border border-white/10 p-3 flex flex-col justify-between">
        <div>
          <div className="flex items-center justify-between mb-2">
            <div className="flex items-center gap-1.5 text-xs font-bold text-slate-200">
              <Wrench className="w-3.5 h-3.5 text-cyan-400" />
              ドパの数値を変える
            </div>
            <button
              onClick={onHide}
              className="text-[10px] px-2 py-0.5 rounded bg-slate-800 hover:bg-slate-700 text-slate-400 hover:text-slate-200 cursor-pointer"
            >
              Debugを隠す
            </button>
          </div>
          {/* 5つの見た目に1回で行けるように、それぞれのまんなかあたりの数値にする */}
          <div className="grid grid-cols-5 gap-1.5 mb-1.5">
            {status.looks.map((l) => (
              <button
                key={l.look_id}
                onClick={() => runAction("debug_set_level", { level: Math.round((l.min + l.max) / 2) })}
                style={{ backgroundColor: `${l.accent_color}cc` }}
                className="py-1.5 px-1 rounded-lg text-[10px] font-bold text-white hover:brightness-110 transition cursor-pointer"
              >
                {l.name}
              </button>
            ))}
          </div>
          <button
            onClick={() => runAction("debug_finish_trip")}
            disabled={!status.explore}
            className="w-full mb-2.5 py-1.5 rounded-lg text-xs font-bold bg-slate-800 hover:bg-slate-700 disabled:opacity-40 border border-white/10 cursor-pointer inline-flex items-center justify-center gap-1"
          >
            <FastForward className="w-3.5 h-3.5" /> 探検からすぐ帰ってこさせる
          </button>

          {onTimeOverride && (
            <div className="mb-2.5">
              <div className="text-[11px] text-slate-400 mb-1">時間帯プレビュー（部屋の光・睡眠）:</div>
              <div className="grid grid-cols-6 gap-1">
                {TIME_PHASES.map((tp) => (
                  <button
                    key={tp.id}
                    type="button"
                    onClick={() => onTimeOverride(tp.id)}
                    className={`py-1 px-1 rounded-md text-[10px] font-bold cursor-pointer transition ${
                      timeOverride === tp.id
                        ? "bg-indigo-500 text-white"
                        : "bg-slate-800 hover:bg-slate-700 text-slate-300"
                    }`}
                  >
                    {tp.label}
                  </button>
                ))}
              </div>
            </div>
          )}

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
              onClick={() => invoke("reset_growth").catch(() => {}).then(refreshStatus)}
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
    </div>
  );
}
