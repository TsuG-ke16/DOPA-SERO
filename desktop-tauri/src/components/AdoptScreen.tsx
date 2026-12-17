import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Heart } from "lucide-react";
import { lookSpriteUrl } from "../pet/art";

/**
 * 初回起動の「本当にこの子を飼いますか？」画面。
 *
 * 「はい」と答えるまで、Rust 側は前に出ているアプリを見ない（同意の前に読まないため）。
 * 答えは HTTP ではなく Tauri コマンド adopt_pet で送る
 * （ローカルの HTTP API はブラウザのページからも届きうるので、勝手に「はい」にされないように）。
 */

/** 「いいえ」のあと、しょんぼりを見せてからアプリを閉じるまでの時間（ミリ秒） */
const GOODBYE_MS = 2500;

export function AdoptScreen({ onAdopted }: { onAdopted: () => Promise<void> }) {
  const [frame, setFrame] = useState(0);
  // "ask" = 聞いている / "yes" = はいを送信中 / "bye" = いいえ（しょんぼり中）
  const [phase, setPhase] = useState<"ask" | "yes" | "bye">("ask");
  const [error, setError] = useState<string | null>(null);

  // こどもの2枚の画像を交互に出す
  useEffect(() => {
    const id = setInterval(() => setFrame((f) => (f + 1) % 2), 520);
    return () => clearInterval(id);
  }, []);

  // 「いいえ」：少し待ってから終了。待たずに閉じると、しょんぼりが見えないため
  useEffect(() => {
    if (phase !== "bye") return;
    const t = setTimeout(() => {
      invoke("adopt_pet", { accept: false }).catch(() => {});
    }, GOODBYE_MS);
    return () => clearTimeout(t);
  }, [phase]);

  const handleYes = async () => {
    if (phase !== "ask") return; // 二重押し防止
    setPhase("yes");
    setError(null);
    try {
      await invoke("adopt_pet", { accept: true });
      // status を読み直すと adopted が true になり、ふつうの画面に切りかわる
      await onAdopted();
    } catch (e) {
      setError(typeof e === "string" ? e : "うまくいきませんでした。もう一度押してみてください");
      setPhase("ask");
    }
  };

  const sad = phase === "bye";

  return (
    <div className="relative w-full h-full flex items-center justify-center overflow-hidden">
      {/* 背景のぼんやりした光（ドパのピンクとセロの緑）。透明ウィンドウでも色で奥行きを出す */}
      <div className="pointer-events-none absolute -top-16 -left-10 w-72 h-72 rounded-full bg-pink-500/20 blur-3xl" />
      <div className="pointer-events-none absolute -bottom-20 -right-10 w-72 h-72 rounded-full bg-emerald-400/20 blur-3xl" />

      {/* Liquid Glass 風のカード：半透明のグラデーション＋上辺のハイライト＋やわらかい影 */}
      <div className="relative w-[500px] max-w-full rounded-[28px] border border-white/15 bg-gradient-to-b from-white/[0.12] to-white/[0.04] px-7 pt-6 pb-5 flex flex-col items-center text-center shadow-[inset_0_1px_0_rgba(255,255,255,0.28),0_18px_40px_rgba(0,0,0,0.45)]">
        <div className="pointer-events-none absolute inset-x-6 top-px h-12 rounded-t-[28px] bg-gradient-to-b from-white/[0.10] to-transparent" />

        {/* こども（まんなかの見た目）。いいえ のときは傾いて沈んで暗くなる（しょんぼり） */}
        <div className="relative h-28 w-28 flex items-end justify-center">
          <div className={sad ? "" : "animate-egg-wiggle"}>
            <img
              src={lookSpriteUrl("neutral", frame)}
              alt="こども"
              draggable={false}
              className="pixelated w-24 h-24 drop-shadow-[0_8px_14px_rgba(0,0,0,0.55)] transition-all duration-700 ease-out"
              style={{
                transform: sad ? "rotate(-16deg) translateY(10px)" : "none",
                filter: sad ? "brightness(0.55) saturate(0.6)" : "none",
              }}
            />
          </div>
          <div className="absolute bottom-0 w-16 h-2.5 rounded-full bg-black/45 blur-[2px]" />
        </div>

        {sad ? (
          <p className="mt-6 mb-8 text-base font-bold text-slate-300">……そっか。またね</p>
        ) : (
          <>
            <h1 className="mt-4 text-lg font-extrabold tracking-wide text-white">本当にこの子を飼いますか？</h1>
            <p className="mt-1 text-[13px] text-slate-300">パソコンの中で、いっしょに暮らすことになります</p>

            <div className="mt-5 flex items-center gap-3">
              <button
                type="button"
                disabled={phase !== "ask"}
                onClick={() => setPhase("bye")}
                className="min-w-[104px] px-5 py-2 rounded-full border border-white/15 bg-white/[0.07] text-sm font-bold text-slate-200 shadow-[inset_0_1px_0_rgba(255,255,255,0.18)] hover:bg-white/[0.12] active:scale-95 transition cursor-pointer disabled:opacity-40 disabled:cursor-default"
              >
                いいえ
              </button>
              <button
                type="button"
                disabled={phase !== "ask"}
                onClick={handleYes}
                className="min-w-[104px] px-5 py-2 rounded-full bg-gradient-to-r from-pink-500 to-emerald-400 text-sm font-extrabold text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.4),0_6px_16px_rgba(236,72,153,0.3)] hover:brightness-110 active:scale-95 transition cursor-pointer disabled:opacity-60 disabled:cursor-default inline-flex items-center justify-center gap-1.5"
              >
                <Heart className="w-4 h-4 fill-white/90" />
                {phase === "yes" ? "…" : "はい"}
              </button>
            </div>

            {error && <div className="mt-2 text-[11px] font-semibold text-red-400">{error}</div>}

            {/* 何を見て育つかは正確に書く。classify_window はタイトルも見ているし、
                ペットはウィンドウの位置、ゲージやちょっかいは最後の操作からの時間も使うので、全部書く。
                AIモードのときだけアプリ名が外（Adaption）に出ることも、隠さず書いておく */}
            <p className="mt-5 text-[11px] leading-relaxed text-slate-400">
              この子は、前に出ているアプリの名前とウィンドウのタイトル、画面に出ているウィンドウの位置、最後に操作してからの時間を見て育ちます。
              <br />
              ファイルの中身や、打った文字は読みません。
              <br />
              探検で持ち帰るきせかえは作り物で、ファイルやフォルダを見たり、さわったりはしません。
              <br />
              AIモード（Adaption のキー）を設定したときだけ、アプリの名前を Adaption に送ります。
            </p>
          </>
        )}
      </div>
    </div>
  );
}
