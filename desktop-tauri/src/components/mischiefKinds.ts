// ドパる・セロるの種類の一覧（設定ウィンドウと Debug 画面で使う）
import { BedDouble, Footprints, Gamepad2, Globe, MessageCircle, MoveVertical, Wind } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import type { MischiefFrequency, MischiefKind } from "../types";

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
