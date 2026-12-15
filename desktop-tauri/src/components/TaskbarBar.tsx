import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { fetchStatus, spriteUrl } from "../api";
import type { PetStatus } from "../types";

export function TaskbarBar() {
  const [status, setStatus] = useState<PetStatus | null>(null);
  const [frame, setFrame] = useState(0);
  const [walkX, setWalkX] = useState(28);
  const [dir, setDir] = useState<1 | -1>(1);
  const pressRef = useRef<{ x: number; y: number; dragged: boolean } | null>(null);

  useEffect(() => {
    const load = () => fetchStatus().then((s) => s && setStatus(s));
    load();
    const id = setInterval(load, 1500);
    return () => clearInterval(id);
  }, []);

  useEffect(() => {
    const isDopa = status?.alignment === "dopa";
    const id = setInterval(() => {
      setFrame((f) => (f + 1) % 2);
      if (!status || status.paused || status.form_id === "egg") return;
      setWalkX((prev) => {
        const speed = isDopa ? 4 : 1.5;
        let next = prev + dir * speed;
        if (next >= 62) {
          setDir(-1);
          next = 62;
        } else if (next <= 8) {
          setDir(1);
          next = 8;
        }
        return next;
      });
    }, isDopa ? 140 : 240);
    return () => clearInterval(id);
  }, [status?.alignment, status?.paused, status?.form_id, dir]);

  const isDopa = status?.alignment === "dopa";
  const isSero = status?.alignment === "sero";
  const borderGrad = isDopa
    ? "from-pink-500 via-fuchsia-500 to-cyan-400"
    : isSero
      ? "from-emerald-400 via-teal-400 to-sky-400"
      : "from-sky-400 via-indigo-400 to-purple-400";

  const knobLeft = status ? `${Math.max(4, Math.min(96, 100 - status.dopa_pct))}%` : "50%";

  const handleMouseDown = (e: React.MouseEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    pressRef.current = { x: e.screenX, y: e.screenY, dragged: false };
  };

  const handleMouseMove = (e: React.MouseEvent<HTMLDivElement>) => {
    const p = pressRef.current;
    if (!p || p.dragged) return;
    if (Math.hypot(e.screenX - p.x, e.screenY - p.y) >= 6) {
      p.dragged = true;
      getCurrentWindow().startDragging().catch(() => {});
    }
  };

  const handleMouseUp = () => {
    const p = pressRef.current;
    pressRef.current = null;
    if (p && !p.dragged) {
      invoke("toggle_main_window").catch(() => {});
    }
  };

  return (
    <div
      onMouseDown={handleMouseDown}
      onMouseMove={handleMouseMove}
      onMouseUp={handleMouseUp}
      title="クリックで詳細を開閉 / ドラッグで移動"
      className={`w-full h-full p-[1.5px] rounded-xl bg-gradient-to-r ${borderGrad} cursor-pointer shadow-lg`}
    >
      <div className="w-full h-full rounded-[10.5px] bg-[#0b1020]/95 backdrop-blur-md flex items-center overflow-hidden px-2 gap-2.5">
        {/* Mini walking stage */}
        <div className="relative w-[96px] h-[38px] rounded-lg overflow-hidden bg-[#120b29] border border-white/10 shrink-0">
          {isDopa && (
            <div className="absolute inset-x-0 bottom-0 h-5 synth-grid opacity-70" />
          )}
          {isSero && (
            <div className="absolute inset-x-0 bottom-0 h-3 bg-gradient-to-t from-emerald-600/60 to-transparent" />
          )}
          {status && (
            <img
              src={spriteUrl(status.form_id, frame)}
              alt={status.name}
              style={{ left: `${walkX}px` }}
              className={`pixelated absolute bottom-0.5 w-8 h-8 transition-[left] duration-150 ${
                dir < 0 && status.form_id !== "egg" ? "-scale-x-100" : ""
              }`}
              draggable={false}
            />
          )}
        </div>

        {/* Right HUD */}
        <div className="flex-1 min-w-0 flex flex-col justify-center gap-1 pr-1">
          <div className="flex items-center justify-between text-[10px] font-bold tracking-tight">
            <span className="truncate text-slate-100">
              {status?.name ?? "接続中..."}
            </span>
            <span
              className={
                status?.activity === "dopa"
                  ? "text-pink-400"
                  : status?.activity === "sero"
                    ? "text-emerald-400"
                    : "text-slate-400"
              }
            >
              {status?.paused
                ? "PAUSE"
                : status?.activity === "dopa"
                  ? "⚡DOPA"
                  : status?.activity === "sero"
                    ? "🌿SERO"
                    : "IDLE"}
            </span>
          </div>

          {/* Gradient balance bar */}
          <div className="relative h-2 rounded-full bg-slate-800 overflow-visible">
            <div className="absolute inset-0 rounded-full bg-gradient-to-r from-pink-500 via-purple-500/70 to-emerald-400 opacity-90" />
            <div
              style={{ left: knobLeft }}
              className="absolute top-1/2 -translate-x-1/2 -translate-y-1/2 w-2.5 h-3.5 rounded-full bg-cyan-200 border border-slate-950 shadow-[0_0_8px_rgba(34,211,238,0.9)] transition-[left] duration-300"
            />
          </div>

          <div className="flex items-center justify-between text-[9px] font-semibold">
            <span className="text-pink-400">DOPA {status?.dopa_pct ?? 50}%</span>
            <span className="text-emerald-400">SERO {status?.sero_pct ?? 50}%</span>
          </div>
        </div>
      </div>
    </div>
  );
}
