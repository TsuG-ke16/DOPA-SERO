// 設定のウィンドウ（?view=settings）。部屋の歯車から開く。
//
// 上のチップ（この子 / ドパる・セロる / AI / アプリ）を押すと、その場所までスクロールする。
// スイッチや選ぶボタンは、押したらすぐ保存する（保存ボタンは無い）。
// 文字を入れる所（なまえ・APIキー・モデル・ゲーム）だけ、「かえる」で開いて「ほぞん」で保存する。
import { useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { fetchStatus, sendAction } from "../api";
import type {
  AppSettings,
  GameEntry,
  MischiefFrequency,
  MischiefKind,
  MischiefStatus,
  PetStatus,
  TalkLevel,
  YoutubeCalmSettings,
  YoutubeKind,
  YoutubeSeekSettings,
  YoutubeSettings,
  YoutubeSkipSettings,
  YoutubeSpeedSettings,
} from "../types";
import {
  FREQUENCIES,
  MISCHIEF_KINDS,
  YOUTUBE_DEFAULTS,
  YOUTUBE_KINDS,
  YT_CALM_RATES,
  YT_EVERY,
  YT_REVERT,
  YT_SEEK_SECONDS,
  YT_SKIP_SCOPES,
  YT_SPEED_RATES,
  YT_LIMITS,
} from "../components/mischiefKinds";
import { GlassBox, useLookClock } from "../room/Glass";
import { FONT_UI, INK, INK_SUB, asLook, settingsGlass } from "../room/theme";

type SectionId = "kid" | "mischief" | "app";
const SECTIONS: [SectionId, string][] = [
  ["kid", "この子"],
  ["mischief", "ドパガキの暴走"],
  ["app", "アプリ"],
];

const TALK: [TalkLevel, string][] = [
  ["less", "少なめ"],
  ["normal", "ふつう"],
  ["more", "多め"],
];

/** Rust の Err(String) はそのまま文字列で返ってくる */
const errText = (e: unknown, fallback: string) => (typeof e === "string" ? e : fallback);

export function SettingsView() {
  const [status, setStatus] = useState<PetStatus | null>(null);
  const [active, setActive] = useState<SectionId>("kid");
  const [toast, setToast] = useState<{ text: string; bad: boolean } | null>(null);
  const bodyRef = useRef<HTMLDivElement>(null);
  const sectionRefs = useRef<Partial<Record<SectionId, HTMLElement | null>>>({});

  const refresh = async () => {
    const s = await fetchStatus();
    if (s) setStatus(s);
  };

  useEffect(() => {
    refresh();
    const id = setInterval(refresh, 1500);
    return () => clearInterval(id);
  }, []);

  useEffect(() => {
    if (!toast) return;
    const t = setTimeout(() => setToast(null), 3000);
    return () => clearTimeout(t);
  }, [toast]);

  const look = asLook(status?.look_id);
  const { a } = useLookClock(look);
  const g = settingsGlass(look, a);

  const say = (text: string) => setToast({ text, bad: false });
  const fail = (text: string) => setToast({ text, bad: true });

  const close = () => {
    getCurrentWindow().hide().catch(() => {});
  };

  const jump = (id: SectionId) => {
    setActive(id);
    sectionRefs.current[id]?.scrollIntoView({ behavior: "smooth", block: "start" });
  };

  // スクロールしたら、いま見えている場所のチップを光らせる
  const onScroll = () => {
    const body = bodyRef.current;
    if (!body) return;
    const top = body.getBoundingClientRect().top;
    let current: SectionId = "kid";
    for (const [id] of SECTIONS) {
      const el = sectionRefs.current[id];
      if (el && el.getBoundingClientRect().top - top <= 24) current = id;
    }
    setActive(current);
  };

  const handleHeaderMouseDown = (e: React.MouseEvent<HTMLElement>) => {
    if (e.button !== 0) return;
    if ((e.target as HTMLElement).closest("button, input, a")) return;
    getCurrentWindow().startDragging().catch(() => {});
  };

  const saveApp = async (patch: Partial<AppSettings>) => {
    try {
      await invoke<AppSettings>("save_app_settings", { settings: patch });
      await refresh();
      return true;
    } catch (e) {
      fail(errText(e, "保存できませんでした"));
      return false;
    }
  };

  return (
    <div className="w-full h-full p-1" style={{ fontFamily: FONT_UI, color: INK }}>
      <GlassBox g={g} radius={24} style={{ width: "100%", height: "100%", overflow: "hidden", display: "flex", flexDirection: "column" }}>
        <header onMouseDown={handleHeaderMouseDown} className="shrink-0 px-5 pt-4 pb-2 cursor-move select-none">
          <div className="flex items-center justify-between">
            <span className="text-[17px] font-extrabold">せってい</span>
            <button
              type="button"
              onClick={close}
              title="とじる"
              className="w-8 h-8 rounded-full flex items-center justify-center cursor-pointer bg-black/5 hover:bg-black/10"
              style={{ color: INK_SUB }}
            >
              ✕
            </button>
          </div>
          <div className="flex flex-wrap gap-1.5 mt-2.5">
            {SECTIONS.map(([id, label]) => (
              <button
                key={id}
                type="button"
                onClick={() => jump(id)}
                className="px-3 py-1 rounded-full text-[12px] font-bold cursor-pointer transition-colors"
                style={active === id ? { background: INK, color: "#fff" } : { background: "rgba(36, 28, 58, 0.07)", color: INK_SUB }}
              >
                {label}
              </button>
            ))}
          </div>
        </header>

        <div ref={bodyRef} onScroll={onScroll} className="flex-1 overflow-y-auto px-5 pb-6">
          {!status ? (
            <div className="py-10 text-center text-[13px]" style={{ color: INK_SUB }}>
              よびだし中…
            </div>
          ) : (
            <>
              <Section id="kid" title="この子" refs={sectionRefs}>
                <NameRow status={status} onSave={(name) => saveApp({ pet_name: name })} />
                <Row label="しゃべる量" desc="多めにすると、ひとりごとがふえます">
                  <Seg
                    options={TALK}
                    value={status.talk_level}
                    onChange={async (v) => {
                      if (await saveApp({ talk_level: v })) say("しゃべる量をかえました");
                    }}
                  />
                </Row>
                <Row label="ひとやすみ" desc="オンのあいだは、ようすを見るのも、ポイントがたまるのも止まります">
                  <Switch
                    on={status.paused}
                    label="ひとやすみ"
                    onChange={async () => {
                      await sendAction("toggle_pause");
                      await refresh();
                    }}
                  />
                </Row>
              </Section>

              <Section id="mischief" title="ドパガキの暴走・セロる" refs={sectionRefs}>
                {status.mischief ? (
                  <MischiefRows m={status.mischief} onSaved={refresh} say={say} fail={fail} />
                ) : (
                  <div className="text-[12px] py-2" style={{ color: INK_SUB }}>
                    このバージョンでは使えません
                  </div>
                )}
              </Section>

              <Section id="app" title="アプリ" refs={sectionRefs}>
                <AppRows status={status} onSaved={refresh} saveApp={saveApp} say={say} fail={fail} />
              </Section>
            </>
          )}
        </div>

        {toast && (
          <div
            className="absolute left-1/2 -translate-x-1/2 bottom-3 max-w-[90%] px-3.5 py-1.5 rounded-full text-[12px] font-bold text-white text-center pointer-events-none"
            style={{ background: toast.bad ? "rgba(200, 40, 80, 0.92)" : "rgba(36, 28, 58, 0.85)" }}
          >
            {toast.text}
          </div>
        )}
      </GlassBox>
    </div>
  );
}

// ───────── この子 ─────────

function NameRow({ status, onSave }: { status: PetStatus; onSave: (name: string) => Promise<boolean> }) {
  const [editing, setEditing] = useState(false);
  const [text, setText] = useState("");
  const name = status.pet_name;

  const start = () => {
    setText(name);
    setEditing(true);
  };
  const save = async () => {
    if (await onSave(text)) setEditing(false);
  };

  return (
    <Row label="なまえ" desc={editing ? "12文字まで。空にすると「この子」とよびます" : undefined}>
      {editing ? (
        <div className="flex items-center gap-1.5">
          <TextInput value={text} onChange={setText} maxLength={12} placeholder="この子" width={120} onEnter={save} autoFocus />
          <SmallButton onClick={save} primary>
            ほぞん
          </SmallButton>
          <SmallButton onClick={() => setEditing(false)}>やめる</SmallButton>
        </div>
      ) : (
        <div className="flex items-center gap-2">
          <span className="text-[13px] font-bold">{name || "（なし）"}</span>
          <SmallButton onClick={start}>かえる</SmallButton>
        </div>
      )}
    </Row>
  );
}

// ───────── ドパる・セロる ─────────

/** YouTube の設定のうち、変えたところだけ（speed などの中も一部だけでよい） */
type YoutubePatch = {
  enabled?: boolean;
  any_look?: boolean;
  speed?: Partial<YoutubeSpeedSettings>;
  skip?: Partial<YoutubeSkipSettings>;
  seek?: Partial<YoutubeSeekSettings>;
  calm?: Partial<YoutubeCalmSettings>;
};

/** 今の値に変えたところを重ねる（1段下まで）。古いアプリの status で seek などが無くても既定値で埋める */
const mergeYoutube = (cur: YoutubeSettings, p: YoutubePatch): YoutubeSettings => ({
  enabled: p.enabled ?? cur.enabled,
  any_look: p.any_look ?? cur.any_look ?? YOUTUBE_DEFAULTS.any_look,
  speed: { ...YOUTUBE_DEFAULTS.speed, ...cur.speed, ...p.speed },
  skip: { ...YOUTUBE_DEFAULTS.skip, ...cur.skip, ...p.skip },
  seek: { ...YOUTUBE_DEFAULTS.seek, ...cur.seek, ...p.seek },
  calm: { ...YOUTUBE_DEFAULTS.calm, ...cur.calm, ...p.calm },
});

function MischiefRows({
  m,
  onSaved,
  say,
  fail,
}: {
  m: MischiefStatus;
  onSaved: () => Promise<void>;
  say: (s: string) => void;
  fail: (s: string) => void;
}) {
  const [busy, setBusy] = useState(false);

  const kindOn = (id: MischiefKind) => m.kinds[id] ?? MISCHIEF_KINDS.find((k) => k.id === id)?.defaultOn ?? false;
  const yt = mergeYoutube(m.youtube ?? YOUTUBE_DEFAULTS, {});

  // ゲーム（"game"）は送らない。送らないときは Rust 側で今のゲームのまま残る。
  // youtube は今の値に変えたところを重ねて、全部そろえて送る
  const save = async (patch: {
    enabled?: boolean;
    frequency?: MischiefFrequency;
    kinds?: Partial<Record<MischiefKind, boolean>>;
    youtube?: YoutubePatch;
  }) => {
    if (busy) return;
    setBusy(true);
    const kinds: Partial<Record<MischiefKind, boolean>> = {};
    for (const k of MISCHIEF_KINDS) kinds[k.id] = kindOn(k.id);
    try {
      await invoke<MischiefStatus>("save_mischief_settings", {
        settings: {
          enabled: patch.enabled ?? m.enabled,
          frequency: patch.frequency ?? m.frequency,
          kinds: { ...kinds, ...patch.kinds },
          youtube: mergeYoutube(yt, patch.youtube ?? {}),
        },
      });
      await onSaved();
    } catch (e) {
      fail(errText(e, "保存できませんでした"));
    } finally {
      setBusy(false);
    }
  };

  const kindRows = (side: "doparu" | "seroru") =>
    MISCHIEF_KINDS.filter((k) => k.side === side).map((k) => (
      <Row
        key={k.id}
        label={
          <span className="inline-flex items-center gap-1.5">
            {k.label}
            {k.strong && <Badge>つよめ</Badge>}
          </span>
        }
        desc={k.desc}
        indent
      >
        <Switch on={kindOn(k.id)} label={k.label} disabled={busy} onChange={(on) => save({ kinds: { [k.id]: on } })} />
      </Row>
    ));

  return (
    <>
      <Row label="ちょっかいを出す" desc="する前に吹き出しで予告します。全画面・操作中・会議アプリのときはしません">
        <Switch on={m.enabled} label="ちょっかいを出す" disabled={busy} onChange={(on) => save({ enabled: on })} />
      </Row>
      {/* 全体がオフのときも設定はいじれるが、効いていないことが分かるように薄くする */}
      <div className={`transition-opacity ${m.enabled ? "" : "opacity-50"}`}>
        <Row label="ちょっかいの多さ">
          <Seg options={FREQUENCIES} value={m.frequency} disabled={busy} onChange={(v) => save({ frequency: v })} />
        </Row>
        <SubHead color="#e2337d">ドパガキの暴走</SubHead>
        {kindRows("doparu")}
        <SubHead color="#2f9e6e">セロる</SubHead>
        {kindRows("seroru")}
        <YoutubeRows yt={yt} busy={busy} save={(p) => save({ youtube: p })} say={say} fail={fail} />
        <GameRow m={m} onSaved={onSaved} say={say} fail={fail} />
      </div>
    </>
  );
}

/**
 * YouTube でのちょっかい（Chrome拡張がページの中で予告してから動かす）。
 * 種類がオンのときだけ細かい行を出す。種類ごとに「今すぐ試す」で1回だけ出せる（撮影のとき用）
 */
function YoutubeRows({
  yt,
  busy,
  save,
  say,
  fail,
}: {
  yt: YoutubeSettings;
  busy: boolean;
  save: (p: YoutubePatch) => void;
  say: (s: string) => void;
  fail: (s: string) => void;
}) {
  const [trying, setTrying] = useState(false);

  // 「今すぐ試す」：拡張に合図を出す。拡張は、間隔や見た目に関係なく、予告から1回やる
  const tryNow = async (id: YoutubeKind, label: string) => {
    if (trying) return;
    setTrying(true);
    try {
      await invoke("try_youtube_mischief", { kind: id });
      say(`「${label}」を送りました。10秒以内に YouTube を前に出してね`);
    } catch (e) {
      fail(errText(e, "送れませんでした"));
    } finally {
      setTrying(false);
    }
  };

  /**
   * 細かい行1つ（字下げ2段、下の段に出す）。よく使う値はボタンで、それ以外は右の欄に数字で入れる。
   * ボタンに無い値を入れたときは、どのボタンも選ばれていない見え方になり、数字の欄に今の値が出る
   */
  const numRow = (
    label: string,
    desc: string | undefined,
    options: [string, string][],
    value: number,
    limit: (typeof YT_LIMITS)[keyof typeof YT_LIMITS],
    onSave: (v: number) => void,
  ) => (
    <Row label={label} desc={desc} indent={2} stack>
      <div className="flex flex-wrap items-center gap-2">
        <Seg options={options} value={String(value)} disabled={busy} onChange={(v) => onSave(Number(v))} />
        <NumberInput value={value} limit={limit} disabled={busy} onCommit={onSave} onError={fail} />
      </div>
    </Row>
  );
  const every = (id: YoutubeKind) =>
    numRow("間隔", "YouTube を見ている時間で数えます", YT_EVERY, yt[id].every_sec, YT_LIMITS.every, (v) => save({ [id]: { every_sec: v } }));
  const revert = (id: "speed" | "calm") =>
    numRow("元に戻す", "0秒にすると戻しません", YT_REVERT, yt[id].revert_sec, YT_LIMITS.revert, (v) => save({ [id]: { revert_sec: v } }));

  const kindRow = (id: YoutubeKind) => {
    const k = YOUTUBE_KINDS.find((x) => x.id === id)!;
    return (
      <Row label={k.label} desc={k.desc} indent>
        <div className="flex items-center gap-2">
          <SmallButton onClick={() => tryNow(id, k.label)} disabled={trying}>
            今すぐ試す
          </SmallButton>
          <Switch on={yt[id].on} label={k.label} disabled={busy} onChange={(on) => save({ [id]: { on } })} />
        </div>
      </Row>
    );
  };

  return (
    <>
      <SubHead color="#d93a3a">YouTube</SubHead>
      <Row label="YouTubeでもちょっかいを出す" desc="Chrome拡張を入れているときだけ。やる前にページの中で予告して、「やめて」で止められます" indent>
        <Switch on={yt.enabled} label="YouTubeでもちょっかいを出す" disabled={busy} onChange={(on) => save({ enabled: on })} />
      </Row>
      {/* YouTube 全体がオフのときも設定はいじれるが、効いていないことが分かるように薄くする */}
      <div className={`transition-opacity ${yt.enabled ? "" : "opacity-50"}`}>
        <Row label="見た目に関係なく出す" desc="オフなら、ドパの種類はドパ寄り、セロの種類はセロ寄りのときだけ出ます" indent>
          <Switch on={yt.any_look} label="見た目に関係なく出す" disabled={busy} onChange={(any_look) => save({ any_look })} />
        </Row>
        {kindRow("speed")}
        {yt.speed.on && (
          <>
            {every("speed")}
            {numRow("速さ", undefined, YT_SPEED_RATES, yt.speed.rate, YT_LIMITS.speedRate, (v) => save({ speed: { rate: v } }))}
            {revert("speed")}
          </>
        )}
        {kindRow("skip")}
        {yt.skip.on && (
          <>
            {every("skip")}
            <Row label="場所" indent={2} stack>
              <Seg options={YT_SKIP_SCOPES} value={yt.skip.scope} disabled={busy} onChange={(v) => save({ skip: { scope: v } })} />
            </Row>
          </>
        )}
        {kindRow("seek")}
        {yt.seek.on && (
          <>
            {every("seek")}
            {numRow("とばす秒数", undefined, YT_SEEK_SECONDS, yt.seek.seconds, YT_LIMITS.seek, (v) => save({ seek: { seconds: v } }))}
          </>
        )}
        {kindRow("calm")}
        {yt.calm.on && (
          <>
            {every("calm")}
            {numRow("速さ", "1倍にすると速さは変えません", YT_CALM_RATES, yt.calm.rate, YT_LIMITS.calmRate, (v) => save({ calm: { rate: v } }))}
            <Row label="白黒" indent={2}>
              <Switch on={yt.calm.mono} label="白黒" disabled={busy} onChange={(mono) => save({ calm: { mono } })} />
            </Row>
            {revert("calm")}
          </>
        )}
      </div>
    </>
  );
}

function GameRow({
  m,
  onSaved,
  say,
  fail,
}: {
  m: MischiefStatus;
  onSaved: () => Promise<void>;
  say: (s: string) => void;
  fail: (s: string) => void;
}) {
  const [editing, setEditing] = useState(false);
  const [name, setName] = useState("");
  const [target, setTarget] = useState("");
  const [saving, setSaving] = useState(false);

  // 起動先は status に入っていない（ユーザー名入りのパスになりうるので）。開くときに Tauri コマンドで読む
  const start = async () => {
    let saved: GameEntry | null = null;
    try {
      saved = await invoke<GameEntry | null>("get_mischief_game");
    } catch {
      saved = null;
    }
    setName(saved?.name ?? "");
    setTarget(saved?.target ?? "");
    setEditing(true);
  };

  const send = async (game: GameEntry | null) => {
    if (saving) return;
    setSaving(true);
    try {
      await invoke<MischiefStatus>("save_mischief_settings", {
        settings: { enabled: m.enabled, frequency: m.frequency, kinds: m.kinds, game },
      });
      await onSaved();
      setEditing(false);
      say(game ? "ゲームを登録しました" : "ゲームの登録をやめました");
    } catch (e) {
      fail(errText(e, "保存できませんでした"));
    } finally {
      setSaving(false);
    }
  };

  const save = () => {
    const n = name.trim();
    const t = target.trim();
    // 片方だけ入っているときは、Rust に送る前に止める（両方空 = 登録解除）
    if ((n === "") !== (t === "")) {
      fail("名前と起動先は、両方入れてください");
      return;
    }
    send(n === "" ? null : { name: n, target: t });
  };

  return (
    <div className="py-2.5 border-t" style={{ borderColor: "rgba(36, 28, 58, 0.08)" }}>
      <div className="flex items-center justify-between gap-3">
        <div className="min-w-0">
          <div className="text-[13px] font-bold">さそうゲーム</div>
          <div className="text-[11px] mt-0.5" style={{ color: INK_SUB }}>
            「ゲームにさそう」で開くゲーム。開くのは「あそぶ」を押したときだけ
          </div>
        </div>
        {!editing && (
          <div className="flex items-center gap-2 shrink-0">
            <span className="text-[12px] font-bold max-w-[110px] truncate">{m.game?.name ?? "なし"}</span>
            <SmallButton onClick={start}>えらぶ</SmallButton>
          </div>
        )}
      </div>
      {editing && (
        <div className="mt-2 flex flex-col gap-1.5">
          <TextInput value={name} onChange={setName} maxLength={20} placeholder="名前（例: スプラ）" autoFocus />
          <TextInput value={target} onChange={setTarget} maxLength={300} placeholder="起動先（例: steam://rungameid/123456）" />
          <div className="text-[10px]" style={{ color: INK_SUB }}>
            Steam のゲームは steam://rungameid/番号、ほかは .exe やショートカット(.lnk)の場所
          </div>
          <div className="flex gap-1.5">
            <SmallButton onClick={save} primary disabled={saving}>
              ほぞん
            </SmallButton>
            {m.game && (
              <SmallButton onClick={() => send(null)} disabled={saving}>
                登録をやめる
              </SmallButton>
            )}
            <SmallButton onClick={() => setEditing(false)}>やめる</SmallButton>
          </div>
        </div>
      )}
    </div>
  );
}

// ───────── アプリ ─────────

function AppRows({
  status,
  onSaved,
  saveApp,
  say,
  fail,
}: {
  status: PetStatus;
  onSaved: () => Promise<void>;
  saveApp: (patch: Partial<AppSettings>) => Promise<boolean>;
  say: (s: string) => void;
  fail: (s: string) => void;
}) {
  // 「パソコンを起動したら開く」は Windows の設定に入っているので、status ではなくコマンドで読む
  const [autostart, setAutostart] = useState<boolean | null>(null);
  const [confirmReset, setConfirmReset] = useState(false);

  useEffect(() => {
    invoke<boolean>("get_autostart")
      .then(setAutostart)
      .catch(() => setAutostart(false));
  }, []);

  const toggleAutostart = async (on: boolean) => {
    try {
      setAutostart(await invoke<boolean>("set_autostart", { enabled: on }));
      say(on ? "パソコンを起動したら開きます" : "起動したときに開くのをやめました");
    } catch (e) {
      fail(errText(e, "切りかえられませんでした"));
    }
  };

  const u = status.update_info;
  const updateText = !u
    ? ""
    : u.status === "checking"
      ? "たしかめ中…"
      : u.status === "downloading"
        ? "ダウンロード中…"
        : u.status === "installing"
          ? "入れかえ中…"
          : u.status === "error"
            ? "たしかめられませんでした"
            : u.available
              ? `v${u.latest_version} があります`
              : u.status === "up_to_date"
                ? "いちばん新しいです"
                : "";

  const reset = async () => {
    // 消す操作なので、ブラウザからも届く HTTP ではなく Tauri コマンドで送る
    try {
      await invoke("reset_growth");
      say("さいしょからにしました");
    } catch (e) {
      fail(errText(e, "やりなおせませんでした"));
    }
    setConfirmReset(false);
    await onSaved();
  };

  return (
    <>
      <Row label="パソコンを起動したら開く">
        <Switch on={!!autostart} label="パソコンを起動したら開く" disabled={autostart === null} onChange={toggleAutostart} />
      </Row>
      <Row label="タスクバーに小さい部屋を出す" desc="オフにすると、部屋の ✕ は最小化になります">
        <Switch
          on={status.show_taskbar}
          label="タスクバーに小さい部屋を出す"
          onChange={async (on) => {
            if (await saveApp({ show_taskbar: on })) say(on ? "小さい部屋を出しました" : "小さい部屋をしまいました");
          }}
        />
      </Row>
      <Row
        label="カスタムスキン（ローカルPNG）"
        desc={`本体 ${status.custom_skins?.look_count ?? 0}件 / アイテム ${status.custom_skins?.item_count ?? 0}件（透過PNGを入れるだけ）`}
      >
        <div className="flex items-center gap-2">
          <SmallButton
            onClick={() =>
              invoke<string>("open_skins_folder")
                .then(() => say("スキンフォルダを開きました"))
                .catch(() => fail("フォルダを開けませんでした"))
            }
          >
            フォルダを開く
          </SmallButton>
          <Switch
            on={status.custom_skins?.enabled ?? true}
            label="カスタムスキンを有効にする"
            onChange={(on) => {
              invoke<boolean>("set_custom_skins_enabled", { enabled: on })
                .then(() => {
                  say(on ? "カスタムスキンをオンにしました" : "標準スキンに戻しました");
                  onSaved();
                })
                .catch(() => fail("切り替えに失敗しました"));
            }}
          />
        </div>
      </Row>
      <Row label="バージョン" desc={updateText || undefined}>
        <div className="flex items-center gap-2">
          <span className="text-[12px] font-bold">v{u?.current_version ?? "?"}</span>
          {u?.available ? (
            <SmallButton primary disabled={u.status === "downloading" || u.status === "installing"} onClick={() =>
                invoke<boolean>("apply_update")
                  .catch(() => false)
                  .then((ok) => {
                    if (!ok) fail("あたらしくできませんでした");
                    return onSaved();
                  })
              }>
              あたらしくする
            </SmallButton>
          ) : (
            <SmallButton disabled={u?.status === "checking"} onClick={() => sendAction("check_update").then(onSaved)}>
              たしかめる
            </SmallButton>
          )}
        </div>
      </Row>
      <Row label="アプリをおわる" desc="小さい部屋とデスクトップのこの子もいっしょに消えます">
        <SmallButton onClick={() => invoke("quit_app").catch(() => {})}>おわる</SmallButton>
      </Row>

      <div className="mt-3 rounded-2xl p-3" style={{ background: "rgba(226, 51, 125, 0.07)" }}>
        {confirmReset ? (
          <>
            <div className="text-[13px] font-bold" style={{ color: "#c0265f" }}>
              ほんとうに、さいしょからにしますか？
            </div>
            <div className="text-[11px] mt-0.5 mb-2" style={{ color: INK_SUB }}>
              ポイントも、集めたきせかえも消えて、もとに戻せません
            </div>
            <div className="flex gap-1.5">
              <SmallButton danger onClick={reset}>
                消してやりなおす
              </SmallButton>
              <SmallButton onClick={() => setConfirmReset(false)}>やめる</SmallButton>
            </div>
          </>
        ) : (
          <>
            <button
              type="button"
              onClick={() => setConfirmReset(true)}
              className="text-[13px] font-bold cursor-pointer hover:underline"
              style={{ color: "#c0265f" }}
            >
              さいしょからそだてなおす
            </button>
            <div className="text-[11px] mt-0.5" style={{ color: INK_SUB }}>
              ポイントも、集めたきせかえも消えます。押すと確認が出ます
            </div>
          </>
        )}
      </div>
    </>
  );
}

// ───────── 部品 ─────────

function Section({
  id,
  title,
  refs,
  children,
}: {
  id: SectionId;
  title: string;
  refs: React.MutableRefObject<Partial<Record<SectionId, HTMLElement | null>>>;
  children: ReactNode;
}) {
  return (
    <section
      ref={(el) => {
        refs.current[id] = el;
      }}
      className="pt-4"
    >
      <h2 className="text-[12px] font-extrabold tracking-wide mb-1" style={{ color: INK_SUB }}>
        {title}
      </h2>
      <div className="rounded-2xl px-3.5" style={{ background: "rgba(255, 255, 255, 0.7)", boxShadow: "inset 0 0 0 1px rgba(36, 28, 58, 0.06)" }}>
        {children}
      </div>
    </section>
  );
}

/**
 * indent は true で1段（8px）、数を書くとその段数ぶん字下げする（YouTube の細かい行は 2）。
 * stack なら、右側（選ぶボタンなど）をラベルの下の段に出す（選択肢が多くて横に入りきらないとき）
 */
function Row({
  label,
  desc,
  indent,
  stack,
  children,
}: {
  label: ReactNode;
  desc?: string;
  indent?: boolean | number;
  stack?: boolean;
  children?: ReactNode;
}) {
  const pad = indent === true ? 8 : typeof indent === "number" ? indent * 8 : 0;
  return (
    <div
      className={`flex ${stack ? "flex-col items-start gap-1.5" : "items-center justify-between gap-3"} py-2.5 border-t first:border-t-0`}
      style={{ borderColor: "rgba(36, 28, 58, 0.08)", paddingLeft: pad }}
    >
      <div className="min-w-0">
        <div className="text-[13px] font-bold">{label}</div>
        {desc && (
          <div className="text-[11px] mt-0.5 leading-snug" style={{ color: INK_SUB }}>
            {desc}
          </div>
        )}
      </div>
      <div className="shrink-0">{children}</div>
    </div>
  );
}

function SubHead({ color, children }: { color: string; children: ReactNode }) {
  return (
    <div className="pt-3 pb-0.5 text-[12px] font-extrabold border-t" style={{ color, borderColor: "rgba(36, 28, 58, 0.08)" }}>
      {children}
    </div>
  );
}

function Badge({ children }: { children: ReactNode }) {
  return (
    <span className="px-1.5 py-px rounded-full text-[10px] font-bold" style={{ background: "rgba(255, 176, 46, 0.2)", color: "#9a5b00" }}>
      {children}
    </span>
  );
}

/** オン/オフのスイッチ。role="switch" にして、読み上げでも状態が分かるようにする */
function Switch({ on, onChange, label, disabled }: { on: boolean; onChange: (on: boolean) => void; label: string; disabled?: boolean }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!on)}
      className="relative cursor-pointer disabled:cursor-default disabled:opacity-50 transition-colors"
      style={{
        width: 44,
        height: 26,
        borderRadius: 13,
        background: on ? "linear-gradient(90deg, #ff5fa2, #e2337d)" : "rgba(36, 28, 58, 0.18)",
      }}
    >
      <span
        className="absolute rounded-full bg-white transition-transform"
        style={{ top: 3, left: 3, width: 20, height: 20, boxShadow: "0 1px 3px rgba(0, 0, 0, 0.3)", transform: on ? "translateX(18px)" : "none" }}
      />
    </button>
  );
}

/** いくつかから1つ選ぶボタン（少なめ / ふつう / 多め など） */
function Seg<T extends string>({
  options,
  value,
  onChange,
  disabled,
}: {
  options: [T, string][];
  value: T;
  onChange: (v: T) => void;
  disabled?: boolean;
}) {
  return (
    <div className="inline-flex p-0.5 rounded-full" style={{ background: "rgba(36, 28, 58, 0.07)" }}>
      {options.map(([id, label]) => (
        <button
          key={id}
          type="button"
          onClick={() => id !== value && onChange(id)}
          aria-pressed={id === value}
          disabled={disabled}
          className="px-2.5 py-1 rounded-full text-[11px] font-bold cursor-pointer disabled:cursor-default transition-colors"
          style={id === value ? { background: "#fff", color: INK, boxShadow: "0 1px 4px rgba(36, 28, 58, 0.15)" } : { color: INK_SUB }}
        >
          {label}
        </button>
      ))}
    </div>
  );
}

function SmallButton({
  onClick,
  primary,
  danger,
  disabled,
  children,
}: {
  onClick: () => void;
  primary?: boolean;
  danger?: boolean;
  disabled?: boolean;
  children: ReactNode;
}) {
  const style = danger
    ? { background: "#e2337d", color: "#fff" }
    : primary
      ? { background: INK, color: "#fff" }
      : { background: "rgba(36, 28, 58, 0.08)", color: INK };
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      className="px-3 py-1 rounded-full text-[12px] font-bold cursor-pointer disabled:cursor-default disabled:opacity-40 hover:brightness-110 whitespace-nowrap"
      style={style}
    >
      {children}
    </button>
  );
}

/**
 * 数字を入れる小さな欄（右に単位）。打っている間は保存せず、Enter か欄から出たときに確かめて保存する。
 * 範囲の外・数字でないときは、わけを出して元の値にもどす（Rust 側でも同じ範囲で確かめている）
 */
function NumberInput({
  value,
  limit,
  disabled,
  onCommit,
  onError,
}: {
  value: number;
  limit: { min: number; max: number; unit: string; decimals: number; zeroOk?: boolean; hint: string };
  disabled?: boolean;
  onCommit: (v: number) => void;
  onError: (msg: string) => void;
}) {
  const [draft, setDraft] = useState(String(value));
  // 保存できた・ボタンで変えたなど、外から値が変わったら欄も合わせる
  useEffect(() => setDraft(String(value)), [value]);

  const commit = () => {
    const text = draft.trim();
    if (text === String(value)) return;
    const n = Number(text);
    const f = 10 ** limit.decimals;
    const v = Math.round(n * f) / f;
    const ok = text !== "" && Number.isFinite(n) && ((limit.zeroOk && v === 0) || (v >= limit.min && v <= limit.max));
    if (!ok) {
      onError(limit.hint);
      setDraft(String(value));
      return;
    }
    setDraft(String(v));
    if (v !== value) onCommit(v);
  };

  return (
    <span className="inline-flex items-center gap-1">
      <input
        type="text"
        inputMode="decimal"
        autoComplete="off"
        spellCheck={false}
        value={draft}
        disabled={disabled}
        aria-label={limit.hint}
        onChange={(e) => setDraft(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => {
          if (e.key === "Enter") (e.target as HTMLInputElement).blur();
          if (e.key === "Escape") {
            setDraft(String(value));
            (e.target as HTMLInputElement).blur();
          }
        }}
        className="px-2 py-1 rounded-xl text-[12px] text-right font-bold outline-none focus:ring-2 focus:ring-[#e2337d]/40 disabled:opacity-50"
        style={{ width: 56, background: "#fff", color: INK, boxShadow: "inset 0 0 0 1px rgba(36, 28, 58, 0.15)" }}
      />
      <span className="text-[11px] font-bold" style={{ color: INK_SUB }}>
        {limit.unit}
      </span>
    </span>
  );
}

function TextInput({
  value,
  onChange,
  placeholder,
  maxLength,
  width,
  password,
  autoFocus,
  onEnter,
}: {
  value: string;
  onChange: (v: string) => void;
  placeholder?: string;
  maxLength?: number;
  width?: number;
  password?: boolean;
  autoFocus?: boolean;
  onEnter?: () => void;
}) {
  return (
    <input
      type={password ? "password" : "text"}
      autoComplete="off"
      spellCheck={false}
      autoFocus={autoFocus}
      value={value}
      maxLength={maxLength}
      placeholder={placeholder}
      onChange={(e) => onChange(e.target.value)}
      onKeyDown={(e) => {
        if (e.key === "Enter" && onEnter) onEnter();
      }}
      className="px-2.5 py-1.5 rounded-xl text-[12px] outline-none focus:ring-2 focus:ring-[#e2337d]/40"
      style={{ width: width ?? "100%", background: "#fff", color: INK, boxShadow: "inset 0 0 0 1px rgba(36, 28, 58, 0.15)" }}
    />
  );
}
