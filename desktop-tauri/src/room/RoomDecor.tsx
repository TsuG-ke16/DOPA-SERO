// 案A：ドパ寄り・セロ寄りの見た目に応じて部屋に重ねるドット絵の内装小物。
// ベースの部屋（room.png: 736x412, 4pxドット基準）の家具・クリック位置を崩さずに、
// 空いている壁・床・窓辺・マグカップの上などに小物を出し入れして生活感を出す。
import type { LookId } from "../types";
import type { TimePhase } from "./timeOfDay";

const INK = "#1d1630";

/** 窓の外（left: 212, top: 44, width: 140, height: 108）のドット絵の雲・夕日・月と星 */
export function WindowSkyOverlay({ phase }: { phase: TimePhase }) {
  if (phase === "morning" || phase === "day") {
    return (
      <svg
        width="140"
        height="108"
        viewBox="0 0 35 27"
        className="pixelated absolute inset-0 pointer-events-none"
      >
        {/* ふわっと浮かぶ白いドット雲 */}
        <rect x="4" y="6" width="8" height="2" fill="#ffffff" opacity="0.88" />
        <rect x="6" y="4" width="5" height="2" fill="#ffffff" opacity="0.88" />
        <rect x="20" y="10" width="9" height="2" fill="#ffffff" opacity="0.82" />
        <rect x="22" y="8" width="5" height="2" fill="#ffffff" opacity="0.82" />
      </svg>
    );
  }
  if (phase === "evening") {
    return (
      <svg
        width="140"
        height="108"
        viewBox="0 0 35 27"
        className="pixelated absolute inset-0 pointer-events-none"
      >
        {/* 沈みゆく夕日 */}
        <rect x="13" y="14" width="6" height="6" fill="#fff0b3" />
        <rect x="14" y="13" width="4" height="8" fill="#ffe082" />
        <rect x="12" y="15" width="8" height="4" fill="#ffe082" />
        {/* 夕焼け雲 */}
        <rect x="3" y="8" width="9" height="2" fill="#ffb8a2" opacity="0.85" />
        <rect x="23" y="11" width="8" height="2" fill="#ff9ea8" opacity="0.8" />
      </svg>
    );
  }
  // night / late_night: 三日月とまたたく星
  return (
    <svg
      width="140"
      height="108"
      viewBox="0 0 35 27"
      className="pixelated absolute inset-0 pointer-events-none"
    >
      {/* 三日月 */}
      <rect x="23" y="4" width="4" height="1" fill="#fef08a" />
      <rect x="22" y="5" width="3" height="1" fill="#fef08a" />
      <rect x="22" y="6" width="2" height="3" fill="#fef08a" />
      <rect x="22" y="9" width="3" height="1" fill="#fef08a" />
      <rect x="23" y="10" width="4" height="1" fill="#fef08a" />
      {/* 星 */}
      <rect x="5" y="5" width="1" height="1" fill="#ffffff" />
      <rect x="11" y="9" width="1" height="1" fill="#fef08a" />
      <rect x="7" y="14" width="1" height="1" fill="#bae6fd" />
      <rect x="17" y="6" width="1" height="1" fill="#ffffff" />
      <rect x="29" y="12" width="1" height="1" fill="#fef08a" />
      <rect x="14" y="16" width="1" height="1" fill="#ffffff" opacity="0.8" />
    </svg>
  );
}

/** 深夜のおやすみ演出（ベッド横のやさしい常夜灯の光＋ぷかぷか浮かぶ Zzz） */
export function SleepZzz({ left, top }: { left: number; top: number }) {
  return (
    <div className="absolute pointer-events-none select-none" style={{ left, top }}>
      <span
        className="absolute text-[15px] font-black animate-bounce"
        style={{
          left: 0,
          top: 10,
          color: "#dbeafe",
          textShadow: "0 2px 6px rgba(15, 23, 42, 0.85)",
          animationDuration: "2.2s",
        }}
      >
        Z
      </span>
      <span
        className="absolute text-[12px] font-black animate-bounce"
        style={{
          left: 16,
          top: -2,
          color: "#bfdbfe",
          textShadow: "0 2px 6px rgba(15, 23, 42, 0.85)",
          animationDuration: "2.2s",
          animationDelay: "0.4s",
        }}
      >
        z
      </span>
      <span
        className="absolute text-[10px] font-black animate-bounce"
        style={{
          left: 28,
          top: -12,
          color: "#93c5fd",
          textShadow: "0 2px 6px rgba(15, 23, 42, 0.85)",
          animationDuration: "2.2s",
          animationDelay: "0.8s",
        }}
      >
        z
      </span>
    </div>
  );
}

export function RoomDecor({ look, a }: { look: LookId; a: number }) {
  const isDopa = look === "dopa" || look === "dopa_max";
  const isDopaMax = look === "dopa_max";
  const isSero = look === "sero" || look === "sero_max";
  const isSeroMax = look === "sero_max";

  if (!isDopa && !isSero) return null;

  return (
    <div className="absolute inset-0 pointer-events-none overflow-hidden">
      {/* ───── ドパ寄り / ドパ暴走：ネオン・エナドリ・スマホ・RGB ───── */}
      {isDopa && (
        <>
          {/* 窓と棚の間の空き壁：ネオンポスター（left: 380, top: 64） */}
          <svg
            width="68"
            height="84"
            viewBox="0 0 17 21"
            className="pixelated absolute"
            style={{
              left: 380,
              top: 64,
              filter: isDopaMax
                ? "drop-shadow(0 0 8px rgba(255, 63, 164, 0.72))"
                : "drop-shadow(0 0 4px rgba(35, 200, 255, 0.45))",
            }}
          >
            {/* フレーム */}
            <rect x="0" y="0" width="17" height="21" fill={INK} />
            <rect x="1" y="1" width="15" height="19" fill="#17102c" />
            {/* 内側ネオン枠 */}
            <rect x="2" y="2" width="13" height="1" fill="#ff3fa4" />
            <rect x="2" y="18" width="13" height="1" fill="#23c8ff" />
            <rect x="2" y="2" width="1" height="17" fill="#ff3fa4" />
            <rect x="14" y="2" width="1" height="17" fill="#23c8ff" />
            {/* 稲妻モチーフ */}
            <rect x="9" y="4" width="3" height="2" fill="#ffe14d" />
            <rect x="8" y="6" width="3" height="2" fill="#ffe14d" />
            <rect x="6" y="8" width="6" height="2" fill="#ffe14d" />
            <rect x="8" y="10" width="3" height="2" fill="#ff8cc1" />
            <rect x="7" y="12" width="3" height="2" fill="#ff8cc1" />
            <rect x="6" y="14" width="2" height="2" fill="#23c8ff" />
            {/* 上部の小さなアクセントドット */}
            <rect x="4" y="4" width="1" height="1" fill="#23c8ff" />
            <rect x="12" y="15" width="1" height="1" fill="#ff3fa4" />
          </svg>

          {/* デスク天板下のRGBテープライト */}
          <div
            className="absolute"
            style={{
              left: 484,
              top: 242,
              width: 128,
              height: 4,
              background: `linear-gradient(90deg, hsl(${(a * 2) % 360} 100% 60%), hsl(${(a * 2 + 120) % 360} 100% 60%), hsl(${(a * 2 + 240) % 360} 100% 60%))`,
              boxShadow: isDopaMax
                ? "0 2px 12px rgba(255, 63, 164, 0.75)"
                : "0 2px 6px rgba(35, 200, 255, 0.45)",
              opacity: isDopaMax ? 0.95 : 0.72,
            }}
          />

          {/* 床：エナジードリンク缶（デスク足元） */}
          <svg
            width="24"
            height="32"
            viewBox="0 0 6 8"
            className="pixelated absolute"
            style={{ left: 556, top: 350 }}
          >
            <rect x="1" y="0" width="4" height="1" fill={INK} />
            <rect x="0" y="1" width="6" height="6" fill={INK} />
            <rect x="1" y="7" width="4" height="1" fill={INK} />
            <rect x="1" y="1" width="4" height="1" fill="#cbd5e1" />
            <rect x="1" y="2" width="4" height="4" fill="#18122b" />
            <rect x="2" y="3" width="2" height="2" fill="#23c8ff" />
            <rect x="3" y="2" width="1" height="1" fill="#ff3fa4" />
            <rect x="1" y="6" width="4" height="1" fill="#ff3fa4" />
          </svg>

          {/* 床：光るスマホ（ラグの左横） */}
          <svg
            width="28"
            height="16"
            viewBox="0 0 7 4"
            className="pixelated absolute"
            style={{
              left: 300,
              top: 372,
              filter: "drop-shadow(0 0 5px rgba(35, 200, 255, 0.7))",
            }}
          >
            <rect x="0" y="0" width="7" height="4" fill={INK} />
            <rect x="1" y="1" width="5" height="2" fill="#23c8ff" />
            <rect x="2" y="1" width="2" height="1" fill="#ffffff" />
            <rect x="4" y="2" width="2" height="1" fill="#ff3fa4" />
          </svg>

          {/* ドパ暴走（dopa_max）追加：ネオンサイン・倒れたエナドリ缶・コントローラー・キラキラ */}
          {isDopaMax && (
            <>
              {/* 壁上部のミニネオンバー */}
              <div
                className="absolute rounded-full"
                style={{
                  left: 386,
                  top: 46,
                  width: 56,
                  height: 6,
                  background: "linear-gradient(90deg, #ff3fa4, #ffe14d, #23c8ff)",
                  boxShadow: "0 0 12px rgba(255, 63, 164, 0.85)",
                }}
              />

              {/* 倒れたエナドリ缶（ベッドの左手前） */}
              <svg
                width="32"
                height="20"
                viewBox="0 0 8 5"
                className="pixelated absolute"
                style={{ left: 188, top: 366 }}
              >
                <rect x="1" y="0" width="6" height="5" fill={INK} />
                <rect x="0" y="1" width="1" height="3" fill={INK} />
                <rect x="7" y="1" width="1" height="3" fill={INK} />
                <rect x="1" y="1" width="1" height="3" fill="#cbd5e1" />
                <rect x="2" y="1" width="4" height="3" fill="#18122b" />
                <rect x="3" y="2" width="2" height="1" fill="#ff3fa4" />
                <rect x="6" y="1" width="1" height="3" fill="#3ee08f" />
              </svg>

              {/* ゲームコントローラー（ベッド下あたり） */}
              <svg
                width="36"
                height="20"
                viewBox="0 0 9 5"
                className="pixelated absolute"
                style={{ left: 244, top: 374 }}
              >
                <rect x="1" y="0" width="7" height="4" fill={INK} />
                <rect x="0" y="1" width="9" height="3" fill={INK} />
                <rect x="0" y="4" width="3" height="1" fill={INK} />
                <rect x="6" y="4" width="3" height="1" fill={INK} />
                <rect x="1" y="1" width="7" height="2" fill="#2d2252" />
                <rect x="2" y="2" width="1" height="1" fill="#23c8ff" />
                <rect x="6" y="1" width="1" height="1" fill="#ff3fa4" />
                <rect x="7" y="2" width="1" height="1" fill="#ffe14d" />
              </svg>

              {/* 部屋に散るネオンのドット粒子 */}
              {[
                { left: 204, top: 176, color: "#ff3fa4" },
                { left: 368, top: 182, color: "#23c8ff" },
                { left: 462, top: 148, color: "#ffe14d" },
                { left: 538, top: 132, color: "#ff3fa4" },
              ].map((dot, idx) => (
                <div
                  key={idx}
                  className="absolute animate-pulse"
                  style={{
                    left: dot.left,
                    top: dot.top,
                    width: 6,
                    height: 6,
                    background: dot.color,
                    boxShadow: `0 0 8px ${dot.color}`,
                    animationDelay: `${idx * 220}ms`,
                  }}
                />
              ))}
            </>
          )}
        </>
      )}

      {/* ───── セロ寄り / セロ極み：木漏れ日・観葉植物・ボタニカル額・湯気 ───── */}
      {isSero && (
        <>
          {/* 窓から斜めに差し込むやわらかい木漏れ日 */}
          <div
            className="absolute"
            style={{
              left: 190,
              top: 44,
              width: 220,
              height: 310,
              background: isSeroMax
                ? "linear-gradient(155deg, rgba(255, 250, 214, 0.34) 0%, rgba(190, 245, 212, 0.16) 55%, rgba(255, 255, 255, 0) 100%)"
                : "linear-gradient(155deg, rgba(255, 250, 220, 0.22) 0%, rgba(205, 245, 222, 0.08) 55%, rgba(255, 255, 255, 0) 100%)",
              clipPath: "polygon(12% 0%, 74% 0%, 100% 100%, 26% 100%)",
            }}
          />

          {/* 空き壁：木製フレームのボタニカルアート（left: 382, top: 68） */}
          <svg
            width="64"
            height="72"
            viewBox="0 0 16 18"
            className="pixelated absolute"
            style={{ left: 382, top: 68 }}
          >
            <rect x="0" y="0" width="16" height="18" fill={INK} />
            <rect x="1" y="1" width="14" height="16" fill="#c79563" />
            <rect x="2" y="2" width="12" height="14" fill="#f7f4e8" />
            {/* 葉っぱ */}
            <rect x="7" y="4" width="2" height="10" fill="#2e8b67" />
            <rect x="5" y="5" width="2" height="2" fill="#4cc38a" />
            <rect x="9" y="6" width="2" height="2" fill="#4cc38a" />
            <rect x="4" y="8" width="3" height="2" fill="#3da878" />
            <rect x="9" y="9" width="3" height="2" fill="#3da878" />
            <rect x="5" y="11" width="2" height="2" fill="#4cc38a" />
            <rect x="9" y="12" width="2" height="1" fill="#4cc38a" />
          </svg>

          {/* 床：観葉植物の鉢植え（クローゼットとベッドのすき間） */}
          <svg
            width="44"
            height="64"
            viewBox="0 0 11 16"
            className="pixelated absolute"
            style={{ left: 168, top: 298 }}
          >
            {/* 葉のシルエット */}
            <rect x="4" y="0" width="3" height="1" fill={INK} />
            <rect x="2" y="1" width="7" height="1" fill={INK} />
            <rect x="1" y="2" width="9" height="4" fill={INK} />
            <rect x="2" y="6" width="7" height="2" fill={INK} />
            <rect x="4" y="8" width="3" height="2" fill={INK} />
            {/* 葉の色 */}
            <rect x="4" y="1" width="3" height="1" fill="#5fd69c" />
            <rect x="2" y="2" width="7" height="3" fill="#3da878" />
            <rect x="3" y="2" width="2" height="2" fill="#7be5b0" />
            <rect x="6" y="3" width="2" height="2" fill="#5fd69c" />
            <rect x="3" y="5" width="5" height="2" fill="#2e8b67" />
            <rect x="5" y="7" width="1" height="3" fill="#2e8b67" />
            {/* 鉢 */}
            <rect x="2" y="10" width="7" height="2" fill={INK} />
            <rect x="3" y="12" width="5" height="4" fill={INK} />
            <rect x="3" y="11" width="5" height="1" fill="#d98c5f" />
            <rect x="4" y="12" width="3" height="3" fill="#c2744a" />
          </svg>

          {/* デスクのマグカップ（left: 584, top: 228）から立ちのぼる温かい湯気 */}
          <svg
            width="24"
            height="28"
            viewBox="0 0 6 7"
            className="pixelated absolute animate-pulse"
            style={{ left: 584, top: 198, opacity: 0.78 }}
          >
            <rect x="1" y="5" width="1" height="2" fill="#ffffff" />
            <rect x="2" y="3" width="1" height="2" fill="#ffffff" />
            <rect x="1" y="1" width="1" height="2" fill="#e6fff4" />
            <rect x="4" y="4" width="1" height="2" fill="#ffffff" />
            <rect x="3" y="2" width="1" height="2" fill="#e6fff4" />
            <rect x="4" y="0" width="1" height="2" fill="#ffffff" />
          </svg>

          {/* セロ極み（sero_max）追加：窓辺のつる植物・アロマランタン・光の粒 */}
          {isSeroMax && (
            <>
              {/* 窓の上から垂れる小さなツタ */}
              <svg
                width="160"
                height="28"
                viewBox="0 0 40 7"
                className="pixelated absolute"
                style={{ left: 196, top: 36 }}
              >
                <rect x="1" y="0" width="2" height="3" fill="#3da878" />
                <rect x="2" y="3" width="2" height="2" fill="#5fd69c" />
                <rect x="1" y="5" width="2" height="2" fill="#2e8b67" />
                <rect x="36" y="0" width="2" height="3" fill="#3da878" />
                <rect x="35" y="3" width="2" height="2" fill="#5fd69c" />
                <rect x="37" y="4" width="2" height="2" fill="#2e8b67" />
              </svg>

              {/* 床の小さなアロマランタン（デスク足元） */}
              <svg
                width="28"
                height="32"
                viewBox="0 0 7 8"
                className="pixelated absolute"
                style={{
                  left: 554,
                  top: 350,
                  filter: "drop-shadow(0 0 8px rgba(134, 239, 172, 0.65))",
                }}
              >
                <rect x="2" y="0" width="3" height="1" fill={INK} />
                <rect x="1" y="1" width="5" height="6" fill={INK} />
                <rect x="0" y="7" width="7" height="1" fill={INK} />
                <rect x="2" y="1" width="3" height="1" fill="#d9a066" />
                <rect x="2" y="2" width="3" height="4" fill="#fef3c7" />
                <rect x="3" y="3" width="1" height="2" fill="#86efac" />
                <rect x="2" y="6" width="3" height="1" fill="#c79563" />
              </svg>

              {/* 木漏れ日の中のやさしい光の粒 */}
              {[
                { left: 244, top: 144 },
                { left: 292, top: 196 },
                { left: 332, top: 248 },
                { left: 370, top: 162 },
              ].map((dot, idx) => (
                <div
                  key={idx}
                  className="absolute rounded-full animate-pulse"
                  style={{
                    left: dot.left,
                    top: dot.top,
                    width: 6,
                    height: 6,
                    background: "#fef9c3",
                    boxShadow: "0 0 8px rgba(254, 249, 195, 0.9)",
                    animationDelay: `${idx * 350}ms`,
                  }}
                />
              ))}
            </>
          )}
        </>
      )}
    </div>
  );
}
