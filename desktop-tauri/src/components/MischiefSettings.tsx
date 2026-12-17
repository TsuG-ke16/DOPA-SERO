import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  BedDouble,
  Footprints,
  Gamepad2,
  Globe,
  Leaf,
  MessageCircle,
  MoveVertical,
  Save,
  Wind,
  Zap,
} from "lucide-react";
import type { LucideIcon } from "lucide-react";
import type { GameEntry, MischiefFrequency, MischiefKind, MischiefStatus, PetStatus } from "../types";

/**
 * 設定タブの「ドパる・セロる」セクション。
 *
 * 保存は HTTP ではなく Tauri コマンド save_mischief_settings で送る
 * （ローカルの HTTP API はブラウザのページからも届きうるので、
 *   ゲームの起動先などを外から書きかえられないようにするため）。
 * 起動先を読むのも同じ理由で Tauri コマンド get_mischief_game（status にはゲームの名前しか入っていない）。
 */

/** 種類ごとの表示用の情報。id と既定値は Rust の mischief.rs と同じにしてある */
export const MISCHIEF_KINDS: {
  id: MischiefKind;
  side: "doparu" | "seroru";
  label: string;
  desc: string;
  /** 強め（ゲージが底のときだけ選ばれる） */
  strong: boolean;
  /** 何も保存されていないときのオン/オフ */
  defaultOn: boolean;
  icon: LucideIcon;
}[] = [
  { id: "bounce", side: "doparu", label: "タイトルバーでぴょんぴょん", desc: "近くのウィンドウのタイトルバーに乗って跳ねる", strong: false, defaultOn: true, icon: MoveVertical },
  { id: "edge_flail", side: "doparu", label: "画面のはしでじたばた", desc: "画面のはしまで歩いていって、じたばたする", strong: false, defaultOn: true, icon: Footprints },
  { id: "game_invite", side: "doparu", label: "ゲームにさそう", desc: "「ゲームしよ？」と聞く。開くのは「あそぶ」を押したときだけ", strong: false, defaultOn: true, icon: Gamepad2 },
  { id: "browser_dive", side: "doparu", label: "ブラウザに飛びこむ", desc: "見ているページにキャラが入っていく", strong: true, defaultOn: false, icon: Globe },
  { id: "lie_down", side: "seroru", label: "ウィンドウの上で寝そべる", desc: "近くのウィンドウの上に乗って、ごろんとする", strong: false, defaultOn: true, icon: BedDouble },
  { id: "slow_talk", side: "seroru", label: "のんびり話しかける", desc: "その場に座って、のろのろ話しかける", strong: false, defaultOn: true, icon: MessageCircle },
  { id: "breathing", side: "seroru", label: "いっしょに深呼吸", desc: "「深呼吸しよ？」と聞く。「する」を押したら吹き出しで合図する", strong: true, defaultOn: false, icon: Wind },
];

const FREQUENCIES: [MischiefFrequency, string][] = [
  ["calm", "おとなしい"],
  ["normal", "ふつう"],
  ["wild", "やんちゃ"],
];

/** 入力欄の中身（保存するまでは status とは別に持つ） */
interface Form {
  enabled: boolean;
  frequency: MischiefFrequency;
  kinds: Record<MischiefKind, boolean>;
  gameName: string;
  gameTarget: string;
}

/**
 * status（と get_mischief_game で読んだゲーム）から入力欄の中身を作る。
 * game は status の名前と同じときだけ使う（読んだあとで別の画面から変わっていたら、古い起動先を出さないため）
 */
function formFromStatus(m: MischiefStatus, game: GameEntry | null): Form {
  const kinds = {} as Record<MischiefKind, boolean>;
  for (const k of MISCHIEF_KINDS) kinds[k.id] = m.kinds[k.id] ?? k.defaultOn;
  const sameGame = game !== null && m.game !== null && game.name === m.game.name;
  return {
    enabled: m.enabled,
    frequency: m.frequency,
    kinds,
    gameName: m.game?.name ?? "",
    gameTarget: sameGame ? game.target : "",
  };
}

export function MischiefSettings({ status, onSaved }: { status: PetStatus; onSaved: () => Promise<void> }) {
  const m = status.mischief;
  // 保存されているゲーム（起動先つき）。status には名前しか無いので、Tauri コマンドで読む
  const [savedGame, setSavedGame] = useState<GameEntry | null>(null);
  const [form, setForm] = useState<Form>(() => formFromStatus(m, null));
  // 入力をいじったか。いじっている間は、1秒ごとの status で入力欄を上書きしない
  const [dirty, setDirty] = useState(false);
  const [saving, setSaving] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  // ゲームの名前が変わったら（最初の表示も含む）、起動先を読み直す
  const gameName = m.game?.name ?? null;
  useEffect(() => {
    let alive = true;
    invoke<GameEntry | null>("get_mischief_game")
      .then((g) => {
        if (alive) setSavedGame(g ?? null);
      })
      .catch(() => {});
    return () => {
      alive = false; // 読んでいる間に画面が切りかわったら、古い結果は使わない
    };
  }, [gameName]);

  // ステージタブのボタンでオン/オフが変わったときなどに、入力欄を合わせる
  const serverKey = JSON.stringify(formFromStatus(m, savedGame));
  useEffect(() => {
    if (!dirty) setForm(JSON.parse(serverKey) as Form);
  }, [serverKey, dirty]);

  // 「保存しました」は数秒で消す
  useEffect(() => {
    if (!message) return;
    const t = setTimeout(() => setMessage(null), 3000);
    return () => clearTimeout(t);
  }, [message]);

  const edit = (patch: Partial<Form>) => {
    setForm((f) => ({ ...f, ...patch }));
    setDirty(true);
    setError(null);
  };

  const setKind = (id: MischiefKind, on: boolean) => edit({ kinds: { ...form.kinds, [id]: on } });

  const handleSave = async () => {
    if (saving) return; // 二重押し防止
    const name = form.gameName.trim();
    const target = form.gameTarget.trim();
    // 片方だけ入っているときは、Rust に送る前に止める（両方空 = 登録解除）
    if ((name === "") !== (target === "")) {
      setError("ゲームの名前と起動先は、両方入れてください（両方空にすると登録解除）");
      return;
    }
    setSaving(true);
    setError(null);
    setMessage(null);
    try {
      // Rust の引数名は settings。中身のキーは Rust 側の決まり（enabled / frequency / kinds / game）に合わせる
      const saved = await invoke<MischiefStatus>("save_mischief_settings", {
        settings: {
          enabled: form.enabled,
          frequency: form.frequency,
          kinds: form.kinds,
          game: name === "" ? null : { name, target },
        },
      });
      // 戻り値（status と同じ形）には起動先が無いので、いま送った内容を保存済みのゲームとして使う
      const sent: GameEntry | null = name === "" ? null : { name, target };
      setSavedGame(sent);
      setForm(formFromStatus(saved, sent));
      setDirty(false);
      setMessage(name === "" && m.game ? "保存しました（ゲームの登録を解除しました）" : "保存しました");
      await onSaved();
    } catch (e) {
      // Rust の Err(String) はそのまま文字列で返ってくる（検証のエラーは日本語）
      setError(typeof e === "string" ? e : "保存に失敗しました");
    } finally {
      setSaving(false);
    }
  };

  const hasGame = form.gameName.trim() !== "" && form.gameTarget.trim() !== "";

  const column = (side: "doparu" | "seroru") => {
    const isDopa = side === "doparu";
    const gauge = isDopa ? m.shigeki : m.ochitsuki;
    return (
      <div
        className={`rounded-xl border p-2.5 flex flex-col gap-1.5 bg-gradient-to-b shadow-[inset_0_1px_0_rgba(255,255,255,0.08)] ${
          isDopa ? "border-pink-400/25 from-pink-500/[0.08] to-transparent" : "border-emerald-400/25 from-emerald-500/[0.08] to-transparent"
        }`}
      >
        <div className="flex items-center justify-between">
          <span className={`text-xs font-bold inline-flex items-center gap-1 ${isDopa ? "text-pink-300" : "text-emerald-300"}`}>
            {isDopa ? <Zap className="w-3.5 h-3.5" /> : <Leaf className="w-3.5 h-3.5" />}
            {isDopa ? "ドパる" : "セロる"}
          </span>
          {/* いまのゲージ。50 を切るとちょっかいを出しはじめる */}
          <span className="text-[10px] text-slate-400 inline-flex items-center gap-1.5" title="50 を切ると、ちょっかいを出すことがあります">
            {isDopa ? "刺激" : "落ち着き"}
            <span className="w-14 h-1.5 rounded-full bg-slate-800 overflow-hidden">
              <span
                className={`block h-full rounded-full ${isDopa ? "bg-pink-400" : "bg-emerald-400"}`}
                style={{ width: `${Math.max(0, Math.min(100, gauge))}%` }}
              />
            </span>
            <span className="w-6 text-right text-slate-300">{gauge}</span>
          </span>
        </div>

        {MISCHIEF_KINDS.filter((k) => k.side === side).map((k) => {
          const Icon = k.icon;
          return (
            <div key={k.id} className="flex items-center gap-2 py-0.5">
              <Icon className={`w-3.5 h-3.5 shrink-0 ${isDopa ? "text-pink-300/80" : "text-emerald-300/80"}`} />
              <div className="flex-1 min-w-0">
                <div className="flex flex-wrap items-center gap-1 text-[11px] font-bold text-slate-200">
                  {k.label}
                  {k.strong && <Badge>ゲージが底のときだけ</Badge>}
                  {k.id === "browser_dive" && <Badge>Chrome拡張が必要</Badge>}
                  {k.id === "game_invite" && !hasGame && <Badge>ゲームの登録が必要</Badge>}
                </div>
                <div className="text-[10px] text-slate-500 truncate" title={k.desc}>
                  {k.desc}
                </div>
              </div>
              <Switch
                on={form.kinds[k.id]}
                onChange={(on) => setKind(k.id, on)}
                label={k.label}
                onClass={isDopa ? "bg-pink-500" : "bg-emerald-500"}
              />
            </div>
          );
        })}
      </div>
    );
  };

  return (
    <section className="rounded-xl bg-white/[0.04] border border-white/10 p-3 flex flex-col gap-3">
      <div className="flex items-center justify-between gap-3">
        <div>
          <div className="text-xs font-bold text-slate-200 inline-flex items-center gap-1.5">
            <Zap className="w-3.5 h-3.5 text-pink-400" />
            <Leaf className="w-3.5 h-3.5 -ml-1 text-emerald-400" />
            ドパる・セロる
            <span className="text-[10px] font-semibold text-slate-500">（これまで {m.count} 回）</span>
          </div>
          <p className="text-[11px] text-slate-400 mt-0.5">
            キャラのドーパミン・セロトニンが足りなくなると、予告してからちょっかいを出します。全画面・操作中・会議アプリのときはしません。
          </p>
        </div>
        <Switch
          on={form.enabled}
          onChange={(on) => edit({ enabled: on })}
          label="ドパる・セロる 全体のオン/オフ"
          onClass="bg-gradient-to-r from-pink-500 to-emerald-400"
        />
      </div>

      {/* 全体がオフのときも設定はいじれるが、効いていないことが分かるように薄くする */}
      <div className={`flex flex-col gap-3 transition-opacity ${form.enabled ? "" : "opacity-50"}`}>
        <div className="flex items-center gap-3">
          <span className="text-[11px] font-bold text-slate-300">頻度</span>
          <div className="inline-flex p-0.5 rounded-full bg-slate-900/70 border border-white/10">
            {FREQUENCIES.map(([id, label]) => (
              <button
                key={id}
                type="button"
                onClick={() => edit({ frequency: id })}
                className={`px-3 py-1 rounded-full text-[11px] font-bold transition cursor-pointer ${
                  form.frequency === id
                    ? "bg-white/15 text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.25)]"
                    : "text-slate-400 hover:text-slate-200"
                }`}
              >
                {label}
              </button>
            ))}
          </div>
        </div>

        <div className="grid grid-cols-2 gap-3">
          {column("doparu")}
          {column("seroru")}
        </div>

        <div className="flex flex-col gap-1">
          <span className="text-[11px] font-bold text-slate-300 inline-flex items-center gap-1">
            <Gamepad2 className="w-3.5 h-3.5 text-pink-300" /> さそうゲーム
          </span>
          <div className="grid grid-cols-12 gap-2">
            <input
              type="text"
              autoComplete="off"
              spellCheck={false}
              value={form.gameName}
              onChange={(e) => edit({ gameName: e.target.value })}
              placeholder="名前（例: スプラ）"
              aria-label="ゲームの名前"
              maxLength={20}
              className="col-span-4 px-2.5 py-1.5 rounded-lg bg-slate-900/80 border border-white/10 text-xs text-slate-100 placeholder:text-slate-500 outline-none focus:border-pink-400/60"
            />
            <input
              type="text"
              autoComplete="off"
              spellCheck={false}
              value={form.gameTarget}
              onChange={(e) => edit({ gameTarget: e.target.value })}
              placeholder="起動先（例: steam://rungameid/123456）"
              aria-label="ゲームの起動先"
              maxLength={300}
              className="col-span-8 px-2.5 py-1.5 rounded-lg bg-slate-900/80 border border-white/10 text-xs text-slate-100 placeholder:text-slate-500 outline-none focus:border-pink-400/60"
            />
          </div>
          <span className="text-[10px] text-slate-500">
            Steam のゲームは steam://rungameid/番号、ほかは .exe やショートカット(.lnk)の場所。空にすると登録解除。
          </span>
        </div>
      </div>

      <div className="flex items-center gap-3">
        <button
          type="button"
          disabled={saving || !dirty}
          onClick={handleSave}
          className="flex items-center justify-center gap-1 px-4 py-1.5 rounded-lg bg-gradient-to-r from-pink-600/85 to-emerald-600/85 hover:brightness-110 disabled:opacity-40 disabled:hover:brightness-100 text-xs font-bold cursor-pointer disabled:cursor-default"
        >
          <Save className="w-3.5 h-3.5" /> {saving ? "保存中..." : "保存"}
        </button>
        {dirty && !saving && !error && <span className="text-[11px] text-slate-400">まだ保存していません</span>}
        {message && <span className="text-[11px] font-semibold text-emerald-300">{message}</span>}
        {error && <span className="text-[11px] font-semibold text-red-400">{error}</span>}
      </div>
    </section>
  );
}

function Badge({ children }: { children: React.ReactNode }) {
  return (
    <span className="px-1.5 py-px rounded-full bg-amber-400/15 border border-amber-300/30 text-[9px] font-bold text-amber-200">
      {children}
    </span>
  );
}

/** 小さなオン/オフのスイッチ。role="switch" にして、読み上げでも状態が分かるようにする */
function Switch({
  on,
  onChange,
  label,
  onClass,
}: {
  on: boolean;
  onChange: (on: boolean) => void;
  label: string;
  onClass: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-label={label}
      title={on ? "オン" : "オフ"}
      onClick={() => onChange(!on)}
      className={`relative shrink-0 w-8 h-[18px] rounded-full border border-white/10 transition-colors cursor-pointer shadow-[inset_0_1px_2px_rgba(0,0,0,0.35)] ${
        on ? onClass : "bg-slate-700/90"
      }`}
    >
      <span
        className="absolute top-[1px] left-[1px] w-[14px] h-[14px] rounded-full bg-white shadow-[0_1px_3px_rgba(0,0,0,0.4)] transition-transform"
        style={{ transform: on ? "translateX(14px)" : "none" }}
      />
    </button>
  );
}
