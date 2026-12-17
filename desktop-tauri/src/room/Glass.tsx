// すりガラスの箱と、見た目に合わせて動く「時計」（虹の回転角とはねるコマ）
import { useEffect, useState } from "react";
import type { CSSProperties, ReactNode } from "react";
import type { LookId } from "../types";
import { BOB_MS, SPIN_SPEED, glassBoxStyle, glassRingStyle } from "./theme";
import type { GlassLook } from "./theme";

/**
 * 虹の回転角（a）と、こどものはねるコマ（bob: 0 か 1）。
 * 光が止まっている見た目（まんなか・セロ側）のときは、角度のための時計は動かさない
 */
export function useLookClock(look: LookId): { a: number; bob: number } {
  const [tick, setTick] = useState(0);
  const [bob, setBob] = useState(0);
  const speed = SPIN_SPEED[look];
  useEffect(() => {
    if (speed === 0) return;
    const id = setInterval(() => setTick((t) => (t + 1) % 360000), 50);
    return () => clearInterval(id);
  }, [speed]);
  useEffect(() => {
    const id = setInterval(() => setBob((b) => (b + 1) % 2), BOB_MS[look]);
    return () => clearInterval(id);
  }, [look]);
  return { a: (tick * speed) % 360, bob };
}

export function GlassBox({
  g,
  radius,
  style,
  className,
  children,
}: {
  g: GlassLook;
  radius: number;
  style?: CSSProperties;
  className?: string;
  children?: ReactNode;
}) {
  return (
    <div className={className} style={{ ...glassBoxStyle(g, radius), ...style }}>
      {children}
      <div style={glassRingStyle(g, radius)} />
    </div>
  );
}
