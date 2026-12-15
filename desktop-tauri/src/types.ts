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
  pending_frenemy: { id: number; type: string; text: string } | null;
  update_info?: UpdateInfo;
}
