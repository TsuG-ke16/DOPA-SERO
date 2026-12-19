// ドパる・セロるの種類の一覧（設定ウィンドウと Debug 画面で使う）
import { BedDouble, Footprints, Gamepad2, Globe, MessageCircle, MoveVertical, Wind } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import type { MischiefFrequency, MischiefKind, YoutubeKind, YoutubeSettings } from "../types";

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

export const FREQUENCIES: [MischiefFrequency, string][] = [
  ["calm", "おとなしい"],
  ["normal", "ふつう"],
  ["wild", "やんちゃ"],
];

// ───────── YouTube（Chrome拡張が動かす） ─────────

/** 何も保存されていないときの値。Rust の mischief.rs の YoutubeSettings::default と同じにしてある */
export const YOUTUBE_DEFAULTS: YoutubeSettings = {
  enabled: true,
  any_look: false,
  speed: { on: true, every_sec: 600, rate: 2, revert_sec: 60 },
  skip: { on: true, every_sec: 600, scope: "shorts" },
  seek: { on: true, every_sec: 600, seconds: 5 },
  calm: { on: true, every_sec: 600, rate: 0.75, mono: true, revert_sec: 60 },
};

/** YouTube のちょっかいの種類ごとの表示用の情報。並び順は設定画面の表示順 */
export const YOUTUBE_KINDS: { id: YoutubeKind; label: string; desc: string }[] = [
  { id: "speed", label: "速くする", desc: "ドパ寄りのとき、見ている動画を速くする" },
  { id: "skip", label: "次の動画へ", desc: "ドパ寄りのとき、Shortsを次へスクロールする" },
  { id: "seek", label: "数秒とばす", desc: "ドパ寄りのとき、見ている動画を少し先へとばす" },
  { id: "calm", label: "ゆっくり＋モノクロ", desc: "セロ寄りのとき、ゆっくり再生にして画面を白黒にする" },
];

// 選ぶボタン（Seg）は文字列で値を持つので、数の選択肢も文字列にしておく（保存するときに Number にもどす）

/** 間隔。YouTube を見ている時間で数える。撮影用に短くもできる。Rust 側は 10〜3600 秒を受け付ける */
export const YT_EVERY: [string, string][] = [
  ["10", "10秒"],
  ["30", "30秒"],
  ["60", "1分"],
  ["180", "3分"],
  ["600", "10分"],
  ["1800", "30分"],
];

export const YT_SPEED_RATES: [string, string][] = [
  ["1.25", "1.25倍"],
  ["1.5", "1.5倍"],
  ["2", "2倍"],
  ["2.5", "2.5倍"],
  ["3", "3倍"],
];

export const YT_CALM_RATES: [string, string][] = [
  ["0.5", "0.5倍"],
  ["0.75", "0.75倍"],
  ["1", "変えない"],
];

/** 元に戻すまで。0 は戻さない。Rust 側は 5〜3600 秒を受け付ける */
export const YT_REVERT: [string, string][] = [
  ["0", "戻さない"],
  ["10", "10秒"],
  ["30", "30秒"],
  ["60", "1分"],
  ["180", "3分"],
];

/** とばす秒数。Rust 側は 1〜120 秒を受け付ける */
export const YT_SEEK_SECONDS: [string, string][] = [
  ["5", "5秒"],
  ["10", "10秒"],
  ["15", "15秒"],
  ["30", "30秒"],
];

export const YT_SKIP_SCOPES: [YoutubeSettings["skip"]["scope"], string][] = [
  ["shorts", "Shortsだけ"],
  ["all", "ふつうの動画も"],
];

/**
 * 数字で入れるときの範囲。Rust の mischief.rs（YT_EVERY_MIN など）と同じにしてある。
 * decimals は小数の桁数（倍率は第2位まで、秒は整数）、zeroOk は 0（戻さない）も受け付けるか、hint はまちがえたときの文
 */
export const YT_LIMITS = {
  every: { min: 10, max: 3600, unit: "秒", decimals: 0, hint: "間隔は 10〜3600 秒の間で入れてね" },
  revert: { min: 5, max: 3600, unit: "秒", decimals: 0, zeroOk: true, hint: "元に戻すまでは 0（戻さない）か 5〜3600 秒で入れてね" },
  seek: { min: 1, max: 120, unit: "秒", decimals: 0, hint: "とばす秒数は 1〜120 秒の間で入れてね" },
  speedRate: { min: 1.05, max: 4, unit: "倍", decimals: 2, hint: "速くするときの速さは 1.05〜4 倍の間で入れてね" },
  calmRate: { min: 0.25, max: 1, unit: "倍", decimals: 2, hint: "ゆっくりの速さは 0.25〜1 倍の間で入れてね" },
} as const;
