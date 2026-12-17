// メインのウィンドウ = この子の部屋（すりガラス案）。
//
// 数字やゲージは出さず、部屋の中のものでようすを見せる。
//   たなの2つのびん … ドパ・セロのポイント（中身の高さとラベルの数字）
//   クローゼット     … さわると「きがえ」の小窓が開く
//   ドア             … さわると「おでかけ」（ポイントを使う）。出かけている間はドアが開いたまま
//   天井の電球・まど・モニター … 見た目（5段階）で明かりが変わる
// 歯車で、設定の別ウィンドウを開く。
import { useEffect, useRef, useState } from "react";
import type { CSSProperties, ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Heart } from "lucide-react";
import { fetchStatus, sendAction } from "./api";
import type { ItemSummary, LookId, PetStatus } from "./types";
import { AdoptScreen } from "./components/AdoptScreen";
import { DebugPanel } from "./components/DebugPanel";
import { PetSprite } from "./pet/PetSprite";
import { GlassBox, useLookClock } from "./room/Glass";
import {
  FONT_DOT,
  FONT_UI,
  INK,
  INK_SUB,
  LOOK_DOT,
  LOOK_LABEL,
  PLAIN_GLASS,
  ROOM_IMG,
  ROOM_LINE,
  SKY,
  WALL,
  asLook,
  bulbLight,
  dopaJar,
  glass,
  isSeroSide,
  itemUrl,
  roomTint,
  screenLight,
  seroJar,
} from "./room/theme";

/** 部屋の絵の大きさ（room.png と同じ） */
const ROOM_W = 736;
const ROOM_H = 412;
/** ウィンドウの見出しの高さ */
const HEADER_H = 46;
/** 新しいセリフを吹き出しに出しておく時間（ミリ秒）。すぎたら見た目ごとのひとことに戻す */
const LINE_MS = 9000;

export default function App() {
  const [status, setStatus] = useState<PetStatus | null>(null);
  const [closetOpen, setClosetOpen] = useState(false);
  const [debugOpen, setDebugOpen] = useState(false);
  /** 部屋の下に少しだけ出すお知らせ（出かけられなかったときなど） */
  const [note, setNote] = useState<string | null>(null);

  const refresh = async () => {
    const s = await fetchStatus();
    if (s) setStatus(s);
  };

  useEffect(() => {
    refresh();
    const id = setInterval(refresh, 1000);
    return () => clearInterval(id);
  }, []);

  useEffect(() => {
    if (!note) return;
    const t = setTimeout(() => setNote(null), 3500);
    return () => clearTimeout(t);
  }, [note]);

  // 開発者向け隠しショートカット: Ctrl+Shift+D で Debug パネルを開閉（キャラクリックでは開かない）
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "d") {
        e.preventDefault();
        setDebugOpen((prev) => !prev);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const look: LookId = asLook(status?.look_id);
  const { a, bob } = useLookClock(look);
  const g = glass(look, a);

  // 「本当にこの子を飼いますか？」に答える前か。
  // === false で比べるのは、古いバックエンド（adopted が無い）で確認画面に閉じこめないため
  const needsAdopt = status?.adopted === false;
  const title = status?.pet_name ? `${status.pet_name}の部屋` : "この子の部屋";

  // ✕：タスクバーの小さい部屋を出しているときは、そこから戻せるので隠す。
  // 出していないとき（と確認画面の間）は隠すと戻せなくなるので、最小化にする（Windows のタスクバーから戻せる）
  const closeWindow = () => {
    const w = getCurrentWindow();
    const canHide = !!status && !needsAdopt && status.show_taskbar !== false;
    (canHide ? w.hide() : w.minimize()).catch(() => {});
  };

  const openSettings = () => {
    invoke("open_settings_window").catch(() => {});
  };

  const handleHeaderMouseDown = (e: React.MouseEvent<HTMLElement>) => {
    if (e.button !== 0) return;
    if ((e.target as HTMLElement).closest("button, input, a")) return;
    getCurrentWindow().startDragging().catch(() => {});
  };

  const handleKid = async () => {
    await sendAction("pet");
    await refresh();
  };

  return (
    <div className="w-full h-full" style={{ fontFamily: FONT_UI, color: INK }}>
      <GlassBox g={g} radius={26} style={{ width: "100%", height: "100%", overflow: "hidden" }}>
        {/* 見出し（ここをつかんでウィンドウを動かす） */}
        <header
          data-tauri-drag-region
          onMouseDown={handleHeaderMouseDown}
          className="absolute left-0 right-0 top-0 flex items-center justify-between px-4 cursor-move select-none"
          style={{ height: HEADER_H }}
        >
          <div data-tauri-drag-region className="flex items-center gap-2 min-w-0">
            <span data-tauri-drag-region className="text-[14px] font-extrabold truncate">
              {title}
            </span>
            {status && !needsAdopt && (
              <span
                data-tauri-drag-region
                className="text-[11px] font-bold px-2.5 py-0.5 rounded-full bg-white/80"
                style={{ boxShadow: `inset 0 0 0 1.5px ${LOOK_DOT[look]}`, color: INK_SUB }}
              >
                {LOOK_LABEL[look]}
              </span>
            )}
          </div>
          <div className="flex items-center gap-1.5">
            {status && !needsAdopt && (
              <RoundButton onClick={openSettings} title="せってい" dot={!!status.update_info?.available}>
                <GearIcon />
              </RoundButton>
            )}
            <RoundButton onClick={closeWindow} title="とじる">
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round">
                <path d="M6 6l12 12M18 6L6 18" />
              </svg>
            </RoundButton>
          </div>
        </header>

        {/* 部屋 */}
        <div
          className="absolute overflow-hidden"
          style={{ left: 12, right: 12, top: HEADER_H, bottom: 12, borderRadius: 18, background: WALL[look] }}
        >
          {!status ? (
            <div className="w-full h-full flex items-center justify-center text-[13px] font-bold" style={{ color: INK_SUB }}>
              よびだし中…
            </div>
          ) : needsAdopt ? (
            // 確認画面は暗い背景のつくりなので、部屋の上に暗い幕をしいて出す
            <div className="w-full h-full bg-[#0b1020]/95 text-slate-100">
              <AdoptScreen onAdopted={refresh} />
            </div>
          ) : (
            <Room
              status={status}
              look={look}
              a={a}
              bob={bob}
              onKid={handleKid}
              onCloset={() => setClosetOpen(true)}
              onNote={setNote}
              onRefresh={refresh}
            />
          )}

          {status && !needsAdopt && closetOpen && (
            <Closet status={status} look={look} bob={bob} onClose={() => setClosetOpen(false)} onRefresh={refresh} onNote={setNote} />
          )}

          {/* お知らせ（ひとやすみ中はずっと出しておく） */}
          {status && !needsAdopt && (note || status.paused) && (
            <div
              className="absolute z-30 text-center text-[12px] font-bold py-1 rounded-full pointer-events-none"
              style={{ bottom: 10, left: ROOM_W / 2 - 100, width: 200, background: "rgba(36, 28, 58, 0.78)", color: "#fff" }}
            >
              {note ?? "ひとやすみ中（せっていで戻せます）"}
            </div>
          )}
        </div>

        {debugOpen && status && <DebugPanel status={status} onStatus={setStatus} onHide={() => setDebugOpen(false)} />}
      </GlassBox>
    </div>
  );
}

// ───────── 部屋の中 ─────────

function Room({
  status,
  look,
  a,
  bob,
  onKid,
  onCloset,
  onNote,
  onRefresh,
}: {
  status: PetStatus;
  look: LookId;
  a: number;
  bob: number;
  onKid: () => void;
  onCloset: () => void;
  onNote: (s: string) => void;
  onRefresh: () => Promise<void>;
}) {
  const away = !!status.explore;
  const [screenBg, screenGlow] = screenLight(look, a);
  const [tintMul, tintAdd] = roomTint(look, a);
  const dj = dopaJar(look, a);
  const sj = seroJar(look);
  const line = useRoomLine(status, look);
  const [going, setGoing] = useState(false);

  // マウスカーソルの方を向いて眺める + 多彩なモーション（なでられ喜び・伸び・きょろきょろ・ぴょんっ）
  const [facing, setFacing] = useState<1 | -1>(1);
  const [gazeTilt, setGazeTilt] = useState(0);
  const [gazeStretch, setGazeStretch] = useState(1);
  const [roomMotion, setRoomMotion] = useState<"idle" | "happy" | "stretch" | "sway" | "hop">("idle");
  const [hearts, setHearts] = useState<{ id: number; dx: number }[]>([]);
  const motionTimerRef = useRef<number | null>(null);

  useEffect(() => {
    if (away) return;
    const tricks: ("stretch" | "sway" | "hop")[] = ["stretch", "sway", "hop"];
    const id = window.setInterval(() => {
      setRoomMotion((cur) => {
        if (cur !== "idle") return cur;
        const pick = tricks[Math.floor(Math.random() * tricks.length)];
        if (motionTimerRef.current) window.clearTimeout(motionTimerRef.current);
        motionTimerRef.current = window.setTimeout(() => setRoomMotion("idle"), 1400);
        return pick;
      });
    }, 5500);
    return () => {
      window.clearInterval(id);
      if (motionTimerRef.current) window.clearTimeout(motionTimerRef.current);
    };
  }, [away]);

  const handleRoomMouseMove = (e: React.MouseEvent<HTMLDivElement>) => {
    if (away) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const mx = e.clientX - rect.left;
    const my = e.clientY - rect.top;
    // こどもの中心 (left: 384 + 64 = 448, top: 236 + 64 = 300)
    const dx = mx - 448;
    const dy = my - 300;
    if (dx < -12) setFacing(-1);
    else if (dx > 12) setFacing(1);
    // マウス方向へさりげなく首を傾げる（上の方を見ていれば少し伸びる）
    const tilt = Math.max(-7, Math.min(7, (dx / 240) * 6));
    setGazeTilt(tilt);
    setGazeStretch(dy < -50 ? 1.04 : 1);
  };

  const handleRoomMouseLeave = () => {
    setGazeTilt(0);
    setGazeStretch(1);
  };

  const handleKidClick = () => {
    setRoomMotion("happy");
    if (motionTimerRef.current) window.clearTimeout(motionTimerRef.current);
    motionTimerRef.current = window.setTimeout(() => setRoomMotion("idle"), 650);
    const baseId = Date.now();
    const burst = [
      { id: baseId, dx: -16 },
      { id: baseId + 1, dx: 18 },
    ];
    setHearts((prev) => [...prev.slice(-4), ...burst]);
    window.setTimeout(() => {
      setHearts((prev) => prev.filter((h) => h.id !== baseId && h.id !== baseId + 1));
    }, 900);
    onKid();
  };

  const motionClass =
    roomMotion === "happy"
      ? "animate-pet-happy"
      : roomMotion === "stretch"
        ? "animate-pet-stretch"
        : roomMotion === "sway"
          ? "animate-pet-sway"
          : roomMotion === "hop"
            ? "animate-pet-mini-hop"
            : "animate-pet-idle-soft";

  // おでかけはセロ側の見た目ならセロ、それ以外（まんなか・ドパ側）はドパのポイントを使う
  const side: "dopa" | "sero" = isSeroSide(look) ? "sero" : "dopa";
  const sideLabel = side === "dopa" ? "ドパ" : "セロ";
  const have = side === "dopa" ? status.dopa_pt : status.sero_pt;
  const cost = status.explore_cost;
  const canGo = !away && have >= cost;
  const doorTag = away ? "おでかけ中" : canGo ? `おでかけ（${sideLabel}${cost}）` : `${sideLabel}がたりない`;

  const goOut = async () => {
    if (away || going) return;
    if (!canGo) {
      onNote(`${sideLabel}があと${cost - have}たりないよ`);
      return;
    }
    setGoing(true);
    const r = await sendAction("explore_start", { side });
    if (!r || r.ok !== true) onNote(typeof r?.error === "string" ? r.error : "いまは出かけられないみたい");
    await onRefresh();
    setGoing(false);
  };

  return (
    <div
      className="absolute left-0 top-0"
      style={{ width: ROOM_W, height: ROOM_H }}
      onMouseMove={handleRoomMouseMove}
      onMouseLeave={handleRoomMouseLeave}
    >
      {/* 部屋の絵の下にしく層（まどの外、モニターの画面、びんの中身）。部屋の絵のその場所はすけている */}
      <div className="absolute" style={{ left: 212, top: 44, width: 140, height: 108, background: SKY[look] }} />
      <div className="absolute" style={{ left: 512, top: 168, width: 84, height: 56, background: screenBg, boxShadow: screenGlow }} />
      <Jar x={524} value={status.dopa_pt} fill={dj} />
      <Jar x={572} value={status.sero_pt} fill={sj} />

      <img src={ROOM_IMG.room} alt="" draggable={false} className="pixelated absolute left-0 top-0" style={{ width: ROOM_W, height: ROOM_H }} />
      {away && (
        <>
          <img src={ROOM_IMG.doorOpen} alt="" draggable={false} className="pixelated absolute left-0 top-0" style={{ width: ROOM_W, height: ROOM_H }} />
          <div
            className="absolute pointer-events-none"
            style={{ left: 632, top: 52, width: 88, height: 288, background: "radial-gradient(ellipse at center, rgba(255, 230, 150, 0.55), rgba(255, 230, 150, 0) 70%)" }}
          />
        </>
      )}

      {/* 部屋ぜんたいの明かり */}
      <div className="absolute inset-0 pointer-events-none" style={{ background: tintMul, mixBlendMode: "multiply" }} />
      {tintAdd !== "none" && <div className="absolute inset-0 pointer-events-none" style={{ background: tintAdd, mixBlendMode: "screen" }} />}

      {/* 天井の電球 */}
      {Array.from({ length: 15 }, (_, i) => {
        const col = 8 + 12 * i;
        const [bg, glow] = bulbLight(look, a, i);
        return (
          <div
            key={i}
            className="absolute pointer-events-none"
            style={{
              left: col * 4 - 2,
              top: (4 + (Math.floor(col / 12) % 2) + 1) * 4,
              width: 8,
              height: 11,
              background: bg,
              borderRadius: "3px 3px 5px 5px",
              boxShadow: `inset 0 0 0 2px rgba(29, 22, 48, 0.55)${glow === "none" ? "" : `, ${glow}`}`,
            }}
          />
        );
      })}

      {/* びんのラベル（数字） */}
      <JarLabel center={542} text={`ドパ ${status.dopa_pt}`} />
      <JarLabel center={590} text={`セロ ${status.sero_pt}`} />

      {/* クローゼット */}
      <Hotspot left={14} top={36} width={154} height={312} title="きがえる" onClick={onCloset}>
        <Tag top={150} maxWidth={146}>
          きがえる
        </Tag>
      </Hotspot>

      {/* ドア */}
      <Hotspot left={620} top={40} width={112} height={312} title={doorTag} onClick={goOut} disabled={away || going}>
        <Tag top={150} maxWidth={104} dim={!canGo && !away}>
          {doorTag}
        </Tag>
      </Hotspot>

      {away ? (
        <div
          className="absolute text-center rounded-2xl py-2 pointer-events-none"
          style={{ left: 362, top: 250, width: 172, background: "rgba(255, 255, 255, 0.86)", fontFamily: FONT_DOT }}
        >
          <div className="text-[15px]">おでかけ中…</div>
          <div className="text-[11px]" style={{ color: INK_SUB, fontFamily: FONT_UI }}>
            すぐ帰ってくるよ
          </div>
        </div>
      ) : (
        <>
          <button
            type="button"
            onClick={handleKidClick}
            title="なでる"
            className="absolute cursor-pointer bg-transparent border-0 p-0"
            style={{ left: 384, top: 236, width: 128, height: 128 }}
          >
            <div className={`w-full h-full ${motionClass}`}>
              <PetSprite
                lookId={look}
                frame={bob}
                worn={status.worn}
                alt="この子"
                className="w-full h-full"
                style={{
                  transform: `rotate(${gazeTilt.toFixed(1)}deg) scaleY(${gazeStretch}) scaleX(${facing})`,
                  transformOrigin: "50% 100%",
                  transition: "transform 160ms ease-out",
                }}
              />
            </div>
            {hearts.map((h) => (
              <Heart
                key={h.id}
                className="animate-heart-pop absolute top-4 left-1/2 w-5 h-5 text-pink-400 fill-pink-400 pointer-events-none"
                style={{ marginLeft: h.dx }}
              />
            ))}
          </button>
          {line && (
            <div
              className="absolute text-center px-2.5 py-1.5 pointer-events-none"
              style={{
                left: 372,
                top: 188,
                width: 152,
                fontFamily: FONT_DOT,
                fontSize: 14,
                lineHeight: 1.3,
                background: "rgba(255, 255, 255, 0.86)",
                borderRadius: 12,
                boxShadow: "0 4px 12px rgba(36, 28, 58, 0.18)",
                transform: "translateY(-100%)",
                // 長いセリフは2行までにして、それより後は「…」にする
                display: "-webkit-box",
                WebkitLineClamp: 2,
                WebkitBoxOrient: "vertical",
                overflow: "hidden",
              }}
            >
              {line}
            </div>
          )}
        </>
      )}
    </div>
  );
}

/**
 * こどもの頭の上に出すひとこと。
 * 新しいセリフ（status.dialogue_seq が進んだとき）はしばらく出して、そのあとは見た目ごとのひとことに戻す
 */
function useRoomLine(status: PetStatus, look: LookId): string {
  const [fresh, setFresh] = useState(false);
  const firstSeq = useRef<number | null>(null);
  const seq = status.dialogue_seq;
  useEffect(() => {
    // 開いた直後に、前からあったセリフを新しいものとして出さない
    if (firstSeq.current === null) {
      firstSeq.current = seq;
      return;
    }
    if (seq === firstSeq.current) return;
    setFresh(true);
    const t = setTimeout(() => setFresh(false), LINE_MS);
    return () => clearTimeout(t);
  }, [seq]);
  return fresh && status.dialogue ? status.dialogue : ROOM_LINE[look];
}

function Jar({ x, value, fill }: { x: number; value: number; fill: { bg: string; glow: string } }) {
  // ポイントが少なくても、びんの底が少し見えるように 8% より下にはしない
  const pct = Math.min(100, Math.max(8, Math.round((value / 200) * 100)));
  const h = Math.round((52 * pct) / 100);
  return (
    <div
      className="absolute transition-all duration-500"
      style={{ left: x, top: 100 - h, width: 36, height: h, background: fill.bg, boxShadow: fill.glow, borderRadius: "2px 2px 6px 6px" }}
    />
  );
}

/** びんのラベル。center はびんのまんなかの x。数字がふえても、びんのまんなかからはみ出さずに広がる */
function JarLabel({ center, text }: { center: number; text: string }) {
  return (
    <div
      className="absolute text-center text-[11px] font-bold rounded-full pointer-events-none whitespace-nowrap"
      style={{
        left: center,
        top: 138,
        minWidth: 44,
        padding: "0 5px",
        transform: "translateX(-50%)",
        background: "rgba(255, 255, 255, 0.9)",
        color: INK,
        lineHeight: "16px",
      }}
    >
      {text}
    </div>
  );
}

function Hotspot({
  left,
  top,
  width,
  height,
  title,
  onClick,
  disabled,
  children,
}: {
  left: number;
  top: number;
  width: number;
  height: number;
  title: string;
  onClick: () => void;
  disabled?: boolean;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      title={title}
      onClick={onClick}
      disabled={disabled}
      className="group absolute rounded-xl bg-transparent border-0 p-0 cursor-pointer disabled:cursor-default hover:bg-white/10 disabled:hover:bg-transparent transition-colors"
      style={{ left, top, width, height }}
    >
      {children}
    </button>
  );
}

/** ものの名前の札。はみ出しそうなときは2行にする（ドアの「おでかけ（ドパ5）」など） */
function Tag({ top, maxWidth, dim, children }: { top: number; maxWidth: number; dim?: boolean; children: ReactNode }) {
  return (
    <span
      className="absolute left-1/2 -translate-x-1/2 w-max text-center leading-tight text-[12px] font-bold px-2.5 py-0.5 rounded-[10px] opacity-90 group-hover:opacity-100"
      style={{
        top,
        maxWidth,
        background: dim ? "rgba(255, 255, 255, 0.7)" : "rgba(255, 255, 255, 0.92)",
        color: dim ? INK_SUB : INK,
        boxShadow: "0 2px 8px rgba(36, 28, 58, 0.2)",
      }}
    >
      {children}
    </span>
  );
}

// ───────── きがえの小窓 ─────────

function Closet({
  status,
  look,
  bob,
  onClose,
  onRefresh,
  onNote,
}: {
  status: PetStatus;
  look: LookId;
  bob: number;
  onClose: () => void;
  onRefresh: () => Promise<void>;
  onNote: (s: string) => void;
}) {
  const owned = status.items.filter((it) => it.owned).length;
  const [busy, setBusy] = useState(false);
  const closeRef = useRef<HTMLButtonElement>(null);

  // onClose は部屋が描きなおされるたびに新しくなるので、ref で持つ（フォーカスを毎秒うばわないように）
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;

  // 開いたら ✕ にフォーカスを置き、Esc で閉じる（キーボードでも使えるように）
  useEffect(() => {
    closeRef.current?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onCloseRef.current();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const isWorn = (it: ItemSummary) => status.worn[it.slot] === it.id;

  const tap = async (it: ItemSummary) => {
    if (!it.owned || busy) return;
    setBusy(true);
    const r = isWorn(it) ? await sendAction("take_off", { slot: it.slot }) : await sendAction("wear_item", { item_id: it.id });
    if (!r || r.ok !== true) onNote(typeof r?.error === "string" ? r.error : "うまく着られなかった");
    await onRefresh();
    setBusy(false);
  };

  return (
    // まわりをさわると閉じる
    <div className="absolute inset-0 z-20" onClick={onClose}>
      <GlassBox g={PLAIN_GLASS} radius={20} style={{ position: "absolute", left: 180, top: 60, width: 392, padding: 14 }}>
        <div onClick={(e) => e.stopPropagation()} role="dialog" aria-modal="true" aria-label="きがえ">
          <div className="flex items-center justify-between mb-2.5">
            <span className="text-[14px] font-extrabold">
              きがえ {owned} / {status.items.length}
            </span>
            <button
              ref={closeRef}
              type="button"
              onClick={onClose}
              title="とじる"
              className="w-7 h-7 rounded-full flex items-center justify-center cursor-pointer hover:bg-black/5"
              style={{ color: INK_SUB }}
            >
              ✕
            </button>
          </div>
          <div className="flex gap-3">
            <div
              className="shrink-0 flex items-center justify-center"
              style={{ width: 96, height: 96, borderRadius: 16, background: "rgba(255, 255, 255, 0.7)" }}
            >
              <PetSprite lookId={look} frame={bob} worn={status.worn} alt="" className="w-24 h-24" />
            </div>
            <div className="grid gap-1.5" style={{ gridTemplateColumns: "repeat(4, 50px)" }}>
              {status.items.map((it) => (
                <ItemButton key={it.id} item={it} worn={isWorn(it)} onClick={() => tap(it)} />
              ))}
            </div>
          </div>
          <div className="mt-2.5 text-[11px]" style={{ color: INK_SUB }}>
            さわると着る・もう一度で外す。？はおでかけで見つかる
          </div>
        </div>
      </GlassBox>
    </div>
  );
}

function ItemButton({ item, worn, onClick }: { item: ItemSummary; worn: boolean; onClick: () => void }) {
  const style: CSSProperties = {
    width: 50,
    height: 50,
    borderRadius: 12,
    overflow: "hidden",
    position: "relative",
    border: worn ? "2px solid #e2337d" : "2px solid transparent",
    background: item.owned ? "rgba(255, 255, 255, 0.9)" : "rgba(36, 28, 58, 0.06)",
  };
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={!item.owned}
      title={item.owned ? `${item.name}${worn ? "（着ている）" : ""}` : "まだ見つけていない"}
      aria-pressed={worn}
      className="cursor-pointer disabled:cursor-default p-0"
      style={style}
    >
      {item.owned ? (
        // アイテムの絵はこどもと同じ大きさで顔の位置に描いてあるので、少し大きくしてまんなかに寄せる
        <img
          src={itemUrl(item.id)}
          alt={item.name}
          draggable={false}
          className="pixelated"
          style={{ width: 62, height: 62, margin: -6, maxWidth: "none" }}
        />
      ) : (
        <span className="absolute left-0 right-0 text-center font-bold" style={{ top: 13, fontSize: 18, color: "#a39cbb" }}>
          ？
        </span>
      )}
    </button>
  );
}

// ───────── 小さな部品 ─────────

function RoundButton({ onClick, title, dot, children }: { onClick: () => void; title: string; dot?: boolean; children: ReactNode }) {
  return (
    <button
      type="button"
      onClick={onClick}
      title={title}
      className="relative w-8 h-8 rounded-full flex items-center justify-center cursor-pointer bg-white/70 hover:bg-white transition-colors"
      style={{ color: INK, boxShadow: "0 1px 4px rgba(36, 28, 58, 0.15)" }}
    >
      {children}
      {dot && <span className="absolute top-0.5 right-0.5 w-2 h-2 rounded-full bg-[#e2337d]" />}
    </button>
  );
}

function GearIcon() {
  return (
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round">
      <circle cx="12" cy="12" r="3" />
      <path d="M12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M4.9 19.1L7 17M17 7l2.1-2.1" />
    </svg>
  );
}
