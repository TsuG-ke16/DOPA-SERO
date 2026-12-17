export interface FormSummary {
  form_id: string;
  name: string;
  stage: number;
  alignment: "sero" | "dopa" | "neutral";
  accent_color: string;
}

export interface TopAppItem {
  name: string;
  sec: number;
}

export interface UpdateInfo {
  current_version: string;
  latest_version: string;
  available: boolean;
  download_url: string;
  asset_name: string;
  release_url: string;
  status: "idle" | "checking" | "available" | "up_to_date" | "downloading" | "installing" | "error";
  error: string;
}

export type AdaptionKeySource = "settings" | "env" | "none";
export type AdaptionModelSource = "settings" | "env" | "default";

/** save_adaption_settings の戻り値（Rust の AdaptionConfig::summary_json）。キー本体は来ない */
export interface AdaptionSummary {
  enabled: boolean;
  key_source: AdaptionKeySource;
  key_hint: string;
  model: string;
  model_source: AdaptionModelSource;
}

export interface PetStatus {
  form_id: string;
  name: string;
  title: string;
  description: string;
  alignment: "sero" | "dopa" | "neutral";
  stage: number;
  accent_color: string;
  balance: number;
  dopa_pt: number;
  sero_pt: number;
  dopa_sec_mod: number;
  sero_sec_mod: number;
  total_pt: number;
  point_diff: number;
  required_diff: number;
  dopa_pct: number;
  sero_pct: number;
  evo_ratio: number;
  evo_remaining: string;
  activity: "sero" | "dopa" | "neutral" | "idle";
  process_name: string;
  window_title: string;
  reason: string;
  paused: boolean;
  frenemy_enabled: boolean;
  frenemy_count: number;
  dialogue: string;
  dialogue_accent: string;
  dialogue_seq: number;
  persona_title: string;
  hobbies: string[];
  unlocked_forms: string[];
  all_forms: FormSummary[];
  top_apps: TopAppItem[];
  today_sero_sec: number;
  today_dopa_sec: number;
  adaption_enabled: boolean;
  adaption_model: string;
  /** モデル名の出どころ: 設定タブ / .env・環境変数 / 既定（adaption_default_model） */
  adaption_model_source: AdaptionModelSource;
  /** アプリの既定モデル名（Rust の DEFAULT_MODEL） */
  adaption_default_model: string;
  /** APIキーの出どころ: 設定タブ / .env・環境変数 / なし（ローカルモード） */
  adaption_key_source: AdaptionKeySource;
  /** 末尾4文字だけのマスク表示（例: ••••abcd）。キー本体は来ない */
  adaption_key_hint: string;
  /** 初回の「本当にこの子を飼いますか？」に「はい」と答えたか。false の間は観察もしない */
  adopted: boolean;
  /** ドパる・セロるの設定とゲージ */
  mischief: MischiefStatus;
  /** いまデスクトップに出している吹き出し（無ければ null） */
  bubble: Bubble | null;
  update_info?: UpdateInfo;
}

/** ドパる・セロるの種類 id（Rust の mischief.rs と同じ文字列） */
export type MischiefKind =
  | "bounce"
  | "edge_flail"
  | "game_invite"
  | "browser_dive"
  | "lie_down"
  | "slow_talk"
  | "breathing";

/** どのくらいの頻度でちょっかいを出すか（おとなしい / ふつう / やんちゃ） */
export type MischiefFrequency = "calm" | "normal" | "wild";

/** 設定タブで登録するゲーム。target は steam:// や .exe の場所など */
export interface GameEntry {
  name: string;
  target: string;
}

/** status.mischief の中身（save_mischief_settings の戻り値も同じ形） */
export interface MischiefStatus {
  /** 全体のオン/オフ（= frenemy_enabled） */
  enabled: boolean;
  frequency: MischiefFrequency;
  /** 種類ごとのオン/オフ。id が無いときは既定値として扱う */
  kinds: Partial<Record<MischiefKind, boolean>>;
  /**
   * 登録したゲーム。status は HTTP でブラウザからも読めるので名前だけ
   * （起動先はユーザー名入りのパスになりうるので出さない）。
   * 起動先は Tauri コマンド get_mischief_game で読む（戻り値は GameEntry | null）
   */
  game: { name: string } | null;
  /** 刺激（ドーパミン）ゲージ 0〜100。整数 */
  shigeki: number;
  /** 落ち着き（セロトニン）ゲージ 0〜100。整数 */
  ochitsuki: number;
  /** いま起きている最中のもの（無ければ null） */
  active: {
    kind: MischiefKind;
    side: "doparu" | "seroru";
    phase: "notice" | "action" | "end";
  } | null;
  /** ドパる・セロるした回数（= frenemy_count） */
  count: number;
}

/** 吹き出しのボタン。id はそのまま bubble_answer の choice として送る */
export interface BubbleButton {
  id: "later" | "play" | "decline" | "breathe";
  label: string;
}

/** デスクトップの吹き出し（status.bubble と "pet-bubble" イベントの中身） */
export interface Bubble {
  id: number;
  text: string;
  /** ふちの色。ドパる #EC4899 / セロる #10B981 */
  accent: string;
  buttons: BubbleButton[];
  /** true なら文字をゆっくり出す（のろのろ話す slow_talk 用） */
  slow: boolean;
}
