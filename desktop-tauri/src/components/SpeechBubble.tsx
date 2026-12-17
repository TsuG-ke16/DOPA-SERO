import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import { fetchStatus } from "../api";
import type { Bubble, BubbleButton } from "../types";

/**
 * キャラの頭の上に出す吹き出し（"bubble" ウィンドウの中身）。
 *
 * ウィンドウの位置と表示/非表示は Rust 側（desktop_pet.rs）が決める。
 * ここでやるのは
 *   - 吹き出しの中身を受け取る（"pet-bubble" イベント ＋ 取りこぼし用に2秒ごとの status）
 *   - 文字を1文字ずつ出す
 *   - ボタンが押されたら Rust に答えを送る（HTTP ではなく Tauri コマンド）
 * だけ。
 *
 * 透明ウィンドウなので backdrop-filter で後ろはぼけない。
 * だから「すりガラス」は半透明の白いグラデーションと上辺のハイライトで表現している。
 */

/**
 * ウィンドウの大きさは中身ぴったりにする。
 * 透明な部分もウィンドウなので、大きいままだと透明なところで下のアプリへのクリックをふさいでしまう。
 * 逆に小さいと長いセリフ（{game} 入りで約50字・4行）の上が切れる。だから中身の高さを測って合わせる。
 * 幅は tauri.conf.json の "bubble" と同じ。
 */
const WIN_W = 240;
/** 吹き出しの箱の下に足す高さ：しっぽの分（下の pb-[9px] と同じ） */
const TAIL_SPACE = 9;
/** 箱の上に足す高さ：影（box-shadow のぼかし）が切れない分 */
const SHADOW_SPACE = 10;
/** 高さの上限・下限（変な値で巨大なウィンドウにならないように） */
const MIN_H = 40;
const MAX_H = 320;

/** 1文字を出す間隔（ミリ秒）。slow_talk のときはのろのろ */
const TYPE_MS = 35;
const TYPE_MS_SLOW = 140;

/** "#EC4899" → "rgba(236,72,153,a)"。変な値が来たら灰色にする */
function withAlpha(hex: string, a: number): string {
  const m = /^#([0-9a-f]{6})$/i.exec(hex.trim());
  const n = m ? parseInt(m[1], 16) : 0x64748b;
  return `rgba(${(n >> 16) & 255},${(n >> 8) & 255},${n & 255},${a})`;
}

/** 中身が同じ吹き出しか（同じなら state を差しかえず、文字送りをやり直さないため） */
function sameBubble(a: Bubble | null, b: Bubble | null): boolean {
  if (a === null || b === null) return a === b;
  return (
    a.id === b.id &&
    a.text === b.text &&
    a.slow === b.slow &&
    a.accent === b.accent &&
    JSON.stringify(a.buttons) === JSON.stringify(b.buttons)
  );
}

/** 「あとで」系ではないボタンを目立たせる（押してほしい方をはっきりさせるため） */
function isPrimary(b: BubbleButton): boolean {
  return b.id !== "later" && b.id !== "decline";
}

export function SpeechBubble() {
  const [bubble, setBubble] = useState<Bubble | null>(null);
  // 文字送りの進み具合。key（id と文字）といっしょに持つことで、
  // 新しい吹き出しに変わった瞬間に前の進み具合で一瞬全文が見える、のを防ぐ
  const [typing, setTyping] = useState({ key: "", n: 0 });
  // 答えを送った吹き出しの id（二重押し防止）
  const [answeredId, setAnsweredId] = useState<number | null>(null);
  // イベントが届いた回数。古い status で新しい吹き出しを上書きしないために使う
  const eventSeq = useRef(0);
  // 高さを測る相手（吹き出しの箱としっぽ）と、最後にウィンドウに設定した高さ
  const boxRef = useRef<HTMLDivElement | null>(null);
  const lastH = useRef(0);

  const apply = (b: Bubble | null) => setBubble((prev) => (sameBubble(prev, b) ? prev : b));

  // Rust から中身が変わったときに届く
  useEffect(() => {
    const unlisten = listen<Bubble | null>("pet-bubble", (e) => {
      eventSeq.current += 1;
      apply(e.payload ?? null);
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  // イベントを取りこぼしたとき用に、2秒に1回 status でも合わせる
  useEffect(() => {
    const load = async () => {
      const seqAtStart = eventSeq.current;
      const s = await fetchStatus();
      // 読んでいる間にイベントが来ていたら、そっちのほうが新しいので使わない
      if (!s || eventSeq.current !== seqAtStart) return;
      apply(s.bubble ?? null);
    };
    load();
    const id = setInterval(load, 2000);
    return () => clearInterval(id);
  }, []);

  // 中身の高さが変わったら、ウィンドウをその高さにする。
  // ResizeObserver は「要素の大きさが変わったとき」だけ呼ばれるので、毎フレーム測るより軽い。
  // 測るのは箱の offsetHeight（出てくるときの拡大アニメ＝transform の影響を受けない値）。
  // ウィンドウの位置（下端をペットの頭にそろえる）は Rust 側が大きさを読み直して合わせる
  useEffect(() => {
    const el = boxRef.current;
    if (!el) return;
    const fit = () => {
      const h = Math.min(MAX_H, Math.max(MIN_H, Math.ceil(el.offsetHeight) + TAIL_SPACE + SHADOW_SPACE));
      if (h === lastH.current) return;
      lastH.current = h;
      getCurrentWindow()
        .setSize(new LogicalSize(WIN_W, h))
        .catch(() => {
          lastH.current = 0; // 失敗したら次の変化でもう一度ためす
        });
    };
    fit();
    const ro = new ResizeObserver(fit);
    ro.observe(el);
    return () => ro.disconnect();
  }, [bubble?.id]);

  const key = bubble ? `${bubble.id}:${bubble.text}` : "";
  // Array.from で分けると、絵文字などの2つぶんの文字も途中で切れない
  const chars = bubble ? Array.from(bubble.text) : [];
  const shown = typing.key === key ? typing.n : 0;

  // 1文字ずつ出す
  useEffect(() => {
    if (!bubble || shown >= chars.length) return;
    const t = setTimeout(
      () => setTyping({ key, n: shown + 1 }),
      bubble.slow ? TYPE_MS_SLOW : TYPE_MS,
    );
    return () => clearTimeout(t);
  }, [key, shown, chars.length, bubble?.slow]);

  if (!bubble) return null;

  const accent = bubble.accent;
  const locked = answeredId === bubble.id;

  const answer = (choice: BubbleButton["id"]) => {
    if (locked) return;
    setAnsweredId(bubble.id);
    // 古い吹き出しへの答えは Rust 側が無視するので、ここでは送るだけ
    invoke("bubble_answer", { bubbleId: bubble.id, choice }).catch(() => {});
  };

  // 下の色はしっぽと同じにして、つなぎ目を目立たなくする
  const bottomColor = "rgba(238,243,255,0.95)";

  return (
    // 中身を下寄せにする。ウィンドウの高さは上の useEffect で中身に合わせるので、
    // 合わせ終わるまでの一瞬だけ上に透明な余白ができても、下端（しっぽ）の位置は変わらない
    <div className="w-full h-full flex flex-col justify-end items-center px-1.5 pb-[9px] select-none">
      <div key={bubble.id} ref={boxRef} className="relative max-w-full animate-bubble-pop">
        <div
          className="relative rounded-[18px] px-3 pt-2 pb-2 min-w-[72px] max-w-[226px]"
          style={{
            // いちばん上の層がアクセント色のうっすらした色味、下の層が白いすりガラス
            background: `radial-gradient(120% 90% at 0% 0%, ${withAlpha(accent, 0.16)}, transparent 62%), linear-gradient(180deg, rgba(255,255,255,0.96) 0%, ${bottomColor} 100%)`,
            border: `1px solid ${withAlpha(accent, 0.55)}`,
            boxShadow: `inset 0 1px 0 rgba(255,255,255,0.95), 0 4px 12px rgba(15,23,42,0.22)`,
          }}
        >
          {/* 上辺のハイライト（ガラスのつや） */}
          <div className="pointer-events-none absolute inset-x-2.5 top-px h-[45%] rounded-t-[16px] bg-gradient-to-b from-white/85 to-white/0" />

          <p className="relative text-[12px] leading-[1.45] font-semibold text-slate-800 break-words">
            {chars.slice(0, shown).join("")}
            {/* まだ出していない文字も透明で置いておく（文字送りの途中で吹き出しの大きさが変わらないように） */}
            <span className="text-transparent">{chars.slice(shown).join("")}</span>
          </p>

          {bubble.buttons.length > 0 && (
            <div className="relative mt-1.5 flex justify-center gap-1.5">
              {bubble.buttons.map((b) => {
                const primary = isPrimary(b);
                return (
                  <button
                    key={b.id}
                    type="button"
                    disabled={locked}
                    onClick={() => answer(b.id)}
                    className="px-3 py-[3px] rounded-full text-[11px] font-bold transition cursor-pointer hover:brightness-105 active:scale-95 disabled:opacity-50 disabled:cursor-default disabled:active:scale-100"
                    style={
                      primary
                        ? {
                            background: `linear-gradient(180deg, ${withAlpha(accent, 0.95)}, ${withAlpha(accent, 0.8)})`,
                            color: "#fff",
                            boxShadow: `inset 0 1px 0 rgba(255,255,255,0.45), 0 2px 6px ${withAlpha(accent, 0.35)}`,
                          }
                        : {
                            background: "rgba(255,255,255,0.75)",
                            color: "#334155",
                            border: `1px solid ${withAlpha(accent, 0.45)}`,
                            boxShadow: "inset 0 1px 0 rgba(255,255,255,0.9)",
                          }
                    }
                  >
                    {b.label}
                  </button>
                );
              })}
            </div>
          )}
        </div>

        {/* 下向きのしっぽ。ふちの線に少しかぶせて、箱との境目を消す */}
        <svg
          width="16"
          height="9"
          viewBox="0 0 16 9"
          className="absolute left-1/2 -translate-x-1/2 top-[calc(100%-1.5px)]"
          aria-hidden
        >
          <path d="M0 0 L8 8.5 L16 0 Z" fill={bottomColor} />
          <path d="M0.5 0 L8 8 L15.5 0" fill="none" stroke={withAlpha(accent, 0.55)} strokeWidth="1" />
        </svg>
      </div>
    </div>
  );
}
