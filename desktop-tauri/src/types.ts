export type LookId = "dopa_max" | "dopa" | "neutral" | "sero" | "sero_max";

/** 見た目の図鑑の1つ分（Rust の look.rs の LOOKS） */
export interface LookSummary {
  look_id: LookId;
  name: string;
  title: string;
  alignment: "sero" | "dopa" | "neutral";
  /** この見た目になるドパの数値の範囲（両はしをふくむ） */
  min: number;
  max: number;
  accent_color: string;
  /** 一度でもなったことがあるか */
  seen: boolean;
}

/** きせかえアイテム（Rust の explore.rs の ITEMS）。中身はぜんぶ作り物 */
export interface ItemSummary {
  id: string;
  name: string;
  slot: "head" | "face";
  /** どちらの探検で見つかるか */
  side: "dopa" | "sero";
  /** ドパ暴走・セロ極みで出かけたときだけ見つかる */
  rare: boolean;
  owned: boolean;
}

/** 探検中のようす（出かけていなければ status.explore は null） */
export interface ExploreStatus {
  side: "dopa" | "sero";
  remaining_sec: number;
  total_sec: number;
  /** レアが見つかるかもしれない探検か */
  rare_ok: boolean;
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

export interface FocusSession {
  active: boolean;
  paused: boolean;
  total_sec: number;
  remaining_sec: number;
  reward_pt: number;
  distracted: boolean;
}

export interface DayReport {
  date: string;
  label: string;
  sero_sec: number;
  dopa_sec: number;
}

export interface AppReportItem {
  name: string;
  sec: number;
  category: "sero" | "neutral" | "dopa";
}

export interface ReportSummary {
  today_sero_sec: number;
  today_dopa_sec: number;
  week: DayReport[];
  apps: AppReportItem[];
}

export interface CustomSkinsInfo {
  enabled: boolean;
  dir: string;
  looks: Partial<Record<LookId, string>>;
  look_count: number;
  item_count: number;
}

export interface SouvenirStory {
  place: string;
  text: string;
  item_name: string;
  side: "dopa" | "sero" | string;
  rare: boolean;
  source: "adaption" | "local" | string;
  at_ts: number;
}

export interface PetStatus {
  /** いまの見た目 */
  look_id: LookId;
  name: string;
  title: string;
  description: string;
  alignment: "sero" | "dopa" | "neutral";
  accent_color: string;
  /** ドパの数値 0〜100（50 がまんなか。高いほどドパ寄り） */
  dopa_level: number;
  balance: number;
  dopa_pt: number;
  sero_pt: number;
  dopa_sec_mod: number;
  sero_sec_mod: number;
  looks: LookSummary[];
  items: ItemSummary[];
  /** いま着ているアイテムの id */
  worn: { head: string | null; face: string | null };
  explore: ExploreStatus | null;
  /** 探検1回に使うポイント */
  explore_cost: number;
  explore_trip_sec: number;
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
  /** この子の名前（空なら「この子」と呼ぶ） */
  pet_name: string;
  /** しゃべる量（少なめ / ふつう / 多め） */
  talk_level: TalkLevel;
  /** タスクバーの上に小さい部屋を出すか */
  show_taskbar: boolean;
  /** デスクトップペットが今デスクトップ上に出ているか */
  desktop_pet_shown?: boolean;
  /** カスタムスキン情報（skins/ フォルダの透過PNG） */
  custom_skins?: CustomSkinsInfo;
  /** いっしょに集中（ポモドーロ＆YouTubeブロック） */
  focus?: FocusSession;
  /** おでかけから帰ってきたときの土産話（Adaption生成） */
  souvenir?: SouvenirStory | null;
  /** きろく（今日の合計・1週間グラフ・よく使うアプリ分類） */
  report?: ReportSummary;
}

export type TalkLevel = "less" | "normal" | "more";

/** save_app_settings の戻り値 */
export interface AppSettings {
  pet_name: string;
  talk_level: TalkLevel;
  show_taskbar: boolean;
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

/** ドパ寄りのとき、再生中の動画を速くする */
export interface YoutubeSpeedSettings {
  on: boolean;
  /** 間隔の秒数（YouTube を見ている時間で数える）。10〜3600 */
  every_sec: number;
  /** 1.25 | 1.5 | 1.75 | 2 | 2.5 | 3 */
  rate: number;
  /** 元に戻すまでの秒数。0 は戻さない。それ以外は 5〜3600 */
  revert_sec: number;
}

/** ドパ寄りのとき、Shorts で次の動画へ（"all" ならふつうの動画・ホームでもおすすめを開く） */
export interface YoutubeSkipSettings {
  on: boolean;
  every_sec: number;
  scope: "shorts" | "all";
}

/** ドパ寄りのとき、再生中の動画を数秒先へとばす */
export interface YoutubeSeekSettings {
  on: boolean;
  every_sec: number;
  /** とばす秒数。1〜120 */
  seconds: number;
}

/** セロ寄りのとき、ゆっくり再生＋モノクロ */
export interface YoutubeCalmSettings {
  on: boolean;
  every_sec: number;
  /** 0.5 | 0.75 | 1（1 は速さを変えない） */
  rate: number;
  /** 画面を白黒にする */
  mono: boolean;
  /** 元に戻すまでの秒数。0 は戻さない。それ以外は 5〜3600 */
  revert_sec: number;
}

export type YoutubeKind = "speed" | "skip" | "seek" | "calm";

/** status.mischief.youtube の中身（Rust の mischief.rs の YoutubeSettings と同じ形） */
export interface YoutubeSettings {
  /** YouTube でもちょっかいを出すか（Chrome拡張を入れているときだけ効く） */
  enabled: boolean;
  /** 見た目（ドパ寄り・セロ寄り）に関係なく出す */
  any_look: boolean;
  speed: YoutubeSpeedSettings;
  skip: YoutubeSkipSettings;
  seek: YoutubeSeekSettings;
  calm: YoutubeCalmSettings;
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
  /** YouTube でのちょっかいの設定。古いアプリの status には無い */
  youtube?: YoutubeSettings;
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
