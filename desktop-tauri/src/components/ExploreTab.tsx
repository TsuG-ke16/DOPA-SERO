// たんけんタブ：ポイントを使ってこどもを探検に出し、持ち帰ったアイテムで、きせかえをする。
// 探検はぜんぶ作り物。こどもはパソコンの中のファイルやフォルダを見たり、さわったりしない
import { useState } from "react";
import { Backpack, Compass, Gift, Leaf, Shirt, Sparkles, Timer, Zap } from "lucide-react";
import { sendAction } from "../api";
import type { ItemSummary, PetStatus } from "../types";
import { ItemArt } from "../pet/ItemArt";
import { PetSprite } from "../pet/PetSprite";

function mmss(sec: number): string {
  const s = Math.max(0, Math.floor(sec));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

export function ExploreTab({ status, frame, onChanged }: { status: PetStatus; frame: number; onChanged: () => Promise<void> }) {
  const [note, setNote] = useState<string | null>(null);
  const trip = status.explore;
  const cost = status.explore_cost;
  const owned = status.items.filter((i) => i.owned);

  const run = async (action: string, extra: Record<string, unknown>) => {
    const res = await sendAction(action, extra);
    if (res && res.ok === false && typeof res.error === "string") {
      setNote(res.error);
    } else if (!res) {
      setNote("アプリとつながりませんでした");
    } else {
      setNote(null);
    }
    await onChanged();
  };

  // いまの見た目で出かけると、レアが見つかるかもしれない（ドパ暴走でドパ探検・セロ極みでセロ探検）
  const rareHint = (side: "dopa" | "sero") =>
    (side === "dopa" && status.look_id === "dopa_max") || (side === "sero" && status.look_id === "sero_max");

  const goButton = (side: "dopa" | "sero") => {
    const isDopa = side === "dopa";
    const have = isDopa ? status.dopa_pt : status.sero_pt;
    const short = have < cost;
    return (
      <button
        disabled={!!trip || short}
        onClick={() => run("explore_start", { side })}
        title={short ? `${isDopa ? "ドパ" : "セロ"}ポイントが ${cost}pt いります` : undefined}
        className={`relative flex-1 rounded-xl border px-3 py-2.5 text-left transition cursor-pointer disabled:cursor-not-allowed disabled:opacity-45 backdrop-blur-md ${
          isDopa
            ? "bg-pink-500/12 border-pink-300/35 hover:bg-pink-500/22"
            : "bg-emerald-500/12 border-emerald-300/35 hover:bg-emerald-500/22"
        }`}
      >
        <div className={`flex items-center gap-1.5 text-xs font-extrabold ${isDopa ? "text-pink-200" : "text-emerald-200"}`}>
          {isDopa ? <Zap className="w-3.5 h-3.5" /> : <Leaf className="w-3.5 h-3.5" />}
          {isDopa ? "キラキラを探しに行く" : "森のほうへ行く"}
        </div>
        <div className="text-[10px] text-slate-300 mt-0.5">
          {isDopa ? "ドパ" : "セロ"}ポイント {cost}pt（いま {have}pt）
        </div>
        {rareHint(side) && (
          <span className="absolute top-1.5 right-2 text-[9px] font-bold text-amber-200 inline-flex items-center gap-0.5">
            <Sparkles className="w-2.5 h-2.5" /> レアのチャンス
          </span>
        )}
      </button>
    );
  };

  const itemCard = (it: ItemSummary) => {
    const wearing = status.worn[it.slot] === it.id;
    return (
      <button
        key={it.id}
        disabled={!it.owned}
        onClick={() => (wearing ? run("take_off", { slot: it.slot }) : run("wear_item", { item_id: it.id }))}
        title={it.owned ? (wearing ? "クリックで外す" : "クリックで着せる") : "まだ見つけていません"}
        className={`relative rounded-lg border p-1.5 flex flex-col items-center gap-0.5 transition cursor-pointer disabled:cursor-default ${
          wearing
            ? "bg-white/15 border-white/50 shadow-[0_0_12px_rgba(255,255,255,0.18)]"
            : it.owned
              ? "bg-white/[0.05] border-white/15 hover:bg-white/10"
              : "bg-slate-950/50 border-white/5"
        }`}
      >
        <div className="w-11 h-7 flex items-center justify-center">
          {it.owned ? (
            <ItemArt id={it.id} className="max-w-full max-h-full" />
          ) : (
            <span className="text-slate-600 text-sm font-bold">？</span>
          )}
        </div>
        <span className={`text-[9px] leading-tight truncate max-w-full ${it.owned ? "text-slate-100 font-bold" : "text-slate-500"}`}>
          {it.owned ? it.name : "？？？"}
        </span>
        {it.rare && <Sparkles className="absolute top-1 right-1 w-2.5 h-2.5 text-amber-300" />}
        {wearing && <span className="absolute top-0.5 left-1 text-[8px] font-bold text-white/90">着てる</span>}
      </button>
    );
  };

  return (
    <div className="grid grid-cols-12 gap-4 h-full">
      {/* 左：こどもと探検 */}
      <div className="col-span-5 flex flex-col gap-3">
        <div className="relative flex-1 rounded-xl bg-gradient-to-b from-white/[0.07] to-white/[0.02] border border-white/15 backdrop-blur-xl flex flex-col items-center justify-center overflow-hidden">
          {trip ? (
            <div className="flex flex-col items-center gap-2 text-center px-3">
              <Backpack className={`w-10 h-10 ${trip.side === "dopa" ? "text-pink-300" : "text-emerald-300"} animate-float-slow`} />
              <div className="text-sm font-extrabold text-slate-100">たんけん中…</div>
              <div className="text-[11px] text-slate-300 inline-flex items-center gap-1">
                <Timer className="w-3 h-3" /> {trip.remaining_sec > 0 ? `あと ${mmss(trip.remaining_sec)} で帰ってくるよ` : "もうすぐ帰ってくるよ"}
              </div>
              <div className="w-40 h-1.5 rounded-full bg-slate-800 overflow-hidden">
                <div
                  className={`h-full ${trip.side === "dopa" ? "bg-pink-400" : "bg-emerald-400"} transition-all duration-700`}
                  style={{ width: `${Math.round((1 - trip.remaining_sec / Math.max(1, trip.total_sec)) * 100)}%` }}
                />
              </div>
              {trip.rare_ok && <div className="text-[10px] text-amber-200">レアが見つかるかも</div>}
            </div>
          ) : (
            <>
              <PetSprite lookId={status.look_id} frame={frame} worn={status.worn} className="w-28 h-28 animate-float-slow" alt={status.name} />
              <div className="text-[11px] font-bold text-slate-200 mt-1">{status.name}</div>
            </>
          )}
        </div>
        <div className="flex gap-2">
          {goButton("dopa")}
          {goButton("sero")}
        </div>
        {note && <div className="text-[11px] text-amber-200">{note}</div>}
      </div>

      {/* 右：きせかえ */}
      <div className="col-span-7 rounded-xl bg-white/[0.04] border border-white/10 backdrop-blur-xl p-3 flex flex-col">
        <div className="flex items-center justify-between mb-2">
          <span className="text-xs font-bold text-slate-200 inline-flex items-center gap-1.5">
            <Shirt className="w-3.5 h-3.5 text-cyan-300" /> きせかえ
          </span>
          <span className="text-[11px] font-bold text-cyan-200 inline-flex items-center gap-1">
            <Gift className="w-3 h-3" /> {owned.length} / {status.items.length}
          </span>
        </div>
        <div className="grid grid-cols-6 gap-1.5">{status.items.map(itemCard)}</div>
        <div className="mt-auto pt-2 text-[10px] leading-snug text-slate-400 flex gap-1.5">
          <Compass className="w-3 h-3 shrink-0 mt-0.5 text-slate-500" />
          <span>
            探検で見つけるものは、ぜんぶ作り物です。こどもはパソコンの中のファイルやフォルダを見たり、さわったりしません。
            クリックで着せる・外す。頭と顔に1つずつ着られます。
          </span>
        </div>
      </div>
    </div>
  );
}
