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
  pending_frenemy: { id: number; type: string; text: string } | null;
  update_info?: UpdateInfo;
}
