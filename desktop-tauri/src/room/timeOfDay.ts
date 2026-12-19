// 時間帯による部屋の変化（朝・昼・夕方・夜・深夜のおやすみタイム）
// 「パソコンの中に住む」体験を作るための空・照明・睡眠判定。
import type { LookId } from "../types";

export type TimePhase = "morning" | "day" | "evening" | "night" | "late_night";
// デバッグ画面の「時間帯プレビュー」用。auto のときは今の時刻で決める
export type TimeOverride = "auto" | TimePhase;

export const TIME_PHASES: { id: TimeOverride; label: string }[] = [
  { id: "auto", label: "自動" },
  { id: "morning", label: "朝" },
  { id: "day", label: "昼" },
  { id: "evening", label: "夕方" },
  { id: "night", label: "夜" },
  { id: "late_night", label: "深夜(寝る)" },
];

export function getTimePhase(hour: number): TimePhase {
  if (hour >= 6 && hour < 11) return "morning";
  if (hour >= 11 && hour < 17) return "day";
  if (hour >= 17 && hour < 20) return "evening";
  if (hour >= 20 && hour < 23) return "night";
  return "late_night"; // 23:00 - 5:59
}

/** 深夜に寝ているか（集中モード中やドパ暴走中は起きている！） */
export function isPetSleeping(phase: TimePhase, look: LookId, focusActive: boolean): boolean {
  if (phase !== "late_night") return false;
  if (focusActive) return false;
  if (look === "dopa_max") return false;
  return true;
}

/** 時間帯ごとの窓の外の空グラデーション */
export const TIME_SKY: Record<TimePhase, string> = {
  morning: "linear-gradient(180deg, #9dd8ff 0%, #d8f2ff 62%, #ffe7cc 100%)",
  day: "linear-gradient(180deg, #6cc4ff 0%, #bfe8ff 65%, #e8f8ff 100%)",
  evening: "linear-gradient(180deg, #5d4a9c 0%, #e07b82 48%, #ffbe73 100%)",
  night: "linear-gradient(180deg, #13193b 0%, #242f66 65%, #374382 100%)",
  late_night: "linear-gradient(180deg, #090d24 0%, #141b40 65%, #1d2654 100%)",
};

/** 時間帯ごとの部屋全体の空気フィルター（夕方＝西日、夜＝落ち着き、深夜＝消灯） */
export const TIME_ROOM_OVERLAY: Record<TimePhase, { bg: string; blend: "multiply" | "normal" }> = {
  morning: { bg: "rgba(255, 250, 236, 0.06)", blend: "normal" },
  day: { bg: "transparent", blend: "normal" },
  evening: { bg: "rgba(255, 168, 102, 0.16)", blend: "multiply" },
  night: { bg: "rgba(28, 36, 86, 0.24)", blend: "multiply" },
  late_night: { bg: "rgba(12, 16, 44, 0.56)", blend: "normal" },
};

export function sleepLine(look: LookId): string {
  switch (look) {
    case "sero_max":
      return "すぴー… ぐっすり…";
    case "sero":
      return "おやすみ… すぅ…";
    case "dopa":
      return "むにゃ… もういっかい…";
    default:
      return "すぴー…";
  }
}
