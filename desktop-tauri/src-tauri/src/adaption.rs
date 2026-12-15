//! Native Rust client for Adaption Labs Responses API (https://api.prod.adaptionlabs.ai/api/v1/responses).

use std::fs;
use std::path::Path;
use std::time::Duration;

use rand::Rng;
use serde_json::{json, Value};

const ADAPTION_ENDPOINT: &str = "https://api.prod.adaptionlabs.ai/api/v1/responses";
pub const DEFAULT_MODEL: &str = "gemma-4-26b-a4b-it";

const SYSTEM_INSTRUCTIONS: &str = r#"あなたはWindowsタスクバーに常駐する育成キャラ「ドパガキ＆セロガキ」の頭脳です。
プレイヤーがPCで使っているアプリ・ゲーム履歴と現在の状態（セロ寄り=穏やか集中 / ドパ寄り=ハイテンション刺激中毒）に合わせて、
キャラクターの「二つ名」「趣味タグ」「今の状況に刺さる一言セリフ」「フレネミー発動時の煽り」を適応させてください。

必ず以下のJSONオブジェクトのみを出力してください（前後に余計な文章や説明を書かないこと）:
{
  "persona_title": "16文字以内のユニークな二つ名（例: 深夜のランク沼ドパガキ / 穏やかPythonセロガキ）",
  "hobbies": ["趣味タグ1", "趣味タグ2", "趣味タグ3"],
  "dialogue": "42文字以内でキャラになりきった日本語の一言セリフ",
  "frenemy_line": "36文字以内でフレネミー発動時の短い煽り・おせっかいメッセージ",
  "frenemy_cooldown_sec": 45
}"#;

#[derive(Debug, Clone)]
pub struct AdaptionConfig {
    pub api_key: String,
    pub model: String,
}

impl AdaptionConfig {
    pub fn load(data_dir: &Path) -> Self {
        load_dotenv(&data_dir.join(".env"));
        let api_key = std::env::var("ADAPTION_API_KEY").unwrap_or_default().trim().to_string();
        let model = std::env::var("ADAPTION_MODEL")
            .unwrap_or_else(|_| DEFAULT_MODEL.to_string())
            .trim()
            .to_string();
        Self {
            api_key,
            model: if model.is_empty() { DEFAULT_MODEL.to_string() } else { model },
        }
    }

    pub fn enabled(&self) -> bool {
        !self.api_key.is_empty()
    }
}

fn load_dotenv(path: &Path) {
    let Ok(raw) = fs::read_to_string(path) else {
        return;
    };
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim();
            let val = v.trim().trim_matches('"').trim_matches('\'');
            if !key.is_empty() && std::env::var(key).is_err() {
                std::env::set_var(key, val);
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct AdaptionObservation {
    pub activity: String,
    pub form_name: String,
    pub alignment: String,
    pub balance: f64,
    pub current_app: String,
    pub previous_app: String,
    pub top_apps: Vec<(String, u64)>,
    pub streak_sec: u64,
    pub event_context: String,
    pub recent_dialogues: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct AdaptionAdvice {
    pub persona_title: String,
    pub hobbies: Vec<String>,
    pub dialogue: String,
    pub frenemy_line: String,
    pub frenemy_cooldown_sec: Option<f64>,
}

fn clean_text(s: &str, max_chars: usize) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .chars()
        .take(max_chars)
        .collect()
}

fn extract_json_object(raw: &str) -> Option<Value> {
    let start = raw.find('{')?;
    let end = raw.rfind('}')?;
    if end <= start {
        return None;
    }
    serde_json::from_str(&raw[start..=end]).ok()
}

fn parse_advice(raw: &str) -> Option<AdaptionAdvice> {
    let v = extract_json_object(raw)?;
    let obj = v.as_object()?;
    let persona_title = clean_text(obj.get("persona_title").and_then(|x| x.as_str()).unwrap_or(""), 24);
    let hobbies: Vec<String> = obj
        .get("hobbies")
        .and_then(|x| x.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str())
                .map(|s| clean_text(s.trim_start_matches('#'), 14))
                .filter(|s| !s.is_empty())
                .take(4)
                .collect()
        })
        .unwrap_or_default();
    let dialogue = clean_text(obj.get("dialogue").and_then(|x| x.as_str()).unwrap_or(""), 70);
    let frenemy_line = clean_text(obj.get("frenemy_line").and_then(|x| x.as_str()).unwrap_or(""), 60);
    let frenemy_cooldown_sec = obj
        .get("frenemy_cooldown_sec")
        .and_then(|x| x.as_f64())
        .map(|c| c.clamp(15.0, 300.0));

    if persona_title.is_empty() && hobbies.is_empty() && dialogue.is_empty() {
        return None;
    }
    Some(AdaptionAdvice {
        persona_title,
        hobbies,
        dialogue,
        frenemy_line,
        frenemy_cooldown_sec,
    })
}

pub fn local_fallback(obs: &AdaptionObservation) -> AdaptionAdvice {
    let joined = obs
        .top_apps
        .iter()
        .map(|(n, _)| n.to_lowercase())
        .collect::<Vec<_>>()
        .join(" ");
    let mut hobbies = Vec::new();
    if ["valorant", "apex", "overwatch", "cs2", "fortnite"].iter().any(|k| joined.contains(k)) {
        hobbies.push("FPS".to_string());
    }
    if ["minecraft", "terraria", "factorio", "palworld"].iter().any(|k| joined.contains(k)) {
        hobbies.push("クラフト".to_string());
    }
    if ["code.exe", "cursor", "antigravity", "github", "python", "rust"].iter().any(|k| joined.contains(k)) {
        hobbies.push("コーディング".to_string());
    }
    if ["youtube", "tiktok", "twitch", "niconico", "shorts"].iter().any(|k| joined.contains(k)) {
        hobbies.push("動画視聴".to_string());
    }
    if hobbies.is_empty() {
        hobbies.push("PC観察".to_string());
    }

    let primary = hobbies[0].clone();
    let mut rng = rand::rng();

    let dialogue = match obs.event_context.as_str() {
        "reishou" => {
            let pool = [
                format!("😏 へー、まだ{primary}やってるんだ（笑） 必死でえらいねｗ"),
                format!("😏 今日も{primary}に時間溶かしてるの、完成度高いね（棒）"),
                format!("😏 おっ、{primary}ガチ勢じゃんｗ まあ無理しない方がいいよ"),
            ];
            pool[rng.random_range(0..pool.len())].clone()
        }
        "pet_clicked" => {
            if obs.alignment == "dopa" {
                let pool = [
                    format!("うおっなでんなよ！{primary}の集中切れるだろ！（もっとやって）"),
                    format!("くすぐってぇな！！{primary}の続きやろうぜ！！"),
                    format!("ナデナデRTA始まった！？{primary}よりテンション上がるぜ！"),
                ];
                pool[rng.random_range(0..pool.len())].clone()
            } else {
                let pool = [
                    format!("えへへ、ありがとう！{primary}も頑張れそうだよ♪"),
                    format!("なでなで最高〜！{primary}がはかどるね。"),
                    format!("ふふ、心がぽかぽかするよ。{primary}も一歩ずつだね。"),
                ];
                pool[rng.random_range(0..pool.len())].clone()
            }
        }
        _ => {
            if obs.alignment == "dopa" {
                format!("{primary}の刺激たまんねぇ！！もっとやろうぜ！！")
            } else if obs.alignment == "sero" {
                format!("{primary}いい感じだね。深呼吸して続けよう。")
            } else {
                format!("いまは{primary}が気になってるよ〜。")
            }
        }
    };

    let persona_title = if obs.alignment == "dopa" {
        format!("{primary}沼ドパガキ")
    } else if obs.alignment == "sero" {
        format!("穏やか{primary}セロガキ")
    } else {
        format!("{primary}見習いガキ")
    };

    AdaptionAdvice {
        persona_title,
        hobbies: hobbies.into_iter().take(3).collect(),
        dialogue,
        frenemy_line: String::new(),
        frenemy_cooldown_sec: None,
    }
}

pub async fn fetch_adaption_advice(
    client: &reqwest::Client,
    cfg: &AdaptionConfig,
    obs: &AdaptionObservation,
) -> AdaptionAdvice {
    if !cfg.enabled() {
        return local_fallback(obs);
    }

    let top_summary = if obs.top_apps.is_empty() {
        "まだ記録が少ない".to_string()
    } else {
        obs.top_apps
            .iter()
            .map(|(n, s)| {
                if *s >= 60 {
                    format!("{n}({}分)", (*s / 60).max(1))
                } else {
                    format!("{n}({s}秒)")
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    };

    let event_hint = match obs.event_context.as_str() {
        "pet_clicked" => "プレイヤーがキャラクターをクリックして頭をなでてくれました！なでられた嬉しさやツンデレ反応を、最近の趣味・ゲーム/作業と絡めて返してください。",
        "reishou" => "【冷笑モード発動】達観したジト目・ニヤリ顔で、プレイヤーの今の行動や趣味・アプリ切り替えをユーモラスに冷笑する一言を返してください。dialogueの先頭に😏を付けてください。",
        "evolved" => "キャラクターが新しく進化した瞬間です！進化の喜びを語ってください。",
        "app_switched" => "プレイヤーが作業・ゲームを切り替えたところです。",
        _ => "定期チェックです。",
    };

    let recent_hint = if obs.recent_dialogues.is_empty() {
        String::new()
    } else {
        format!(
            "\n直近に言ったセリフ（これらとは別の新しい言い回しにして）: {}",
            obs.recent_dialogues.join(" / ")
        )
    };

    let user_prompt = format!(
        "イベント: {event_hint}\n現在の形態: {} (alignment={}, balance={:.1})\n今の活動判定: {} (連続{}秒)\n直前の切り替え: {} -> {}\nよく使うソフト/ゲーム上位: {top_summary}{recent_hint}\nこのプレイヤーのPC生活に染まったキャラとしてJSONのみ返してください。",
        obs.form_name,
        obs.alignment,
        obs.balance,
        obs.activity,
        obs.streak_sec,
        if obs.previous_app.is_empty() { "なし" } else { &obs.previous_app },
        if obs.current_app.is_empty() { "なし" } else { &obs.current_app },
    );

    let is_stack = cfg.model.starts_with("stack/") || cfg.model.starts_with("stack:");
    let mut body = json!({
        "model": cfg.model,
        "instructions": SYSTEM_INSTRUCTIONS,
        "input": user_prompt,
        "max_output_tokens": 1024,
        "temperature": 0.9,
    });
    if is_stack {
        body["agentic_memory"] = json!(true);
        body["self_improvement"] = json!(true);
    }

    let res = client
        .post(ADAPTION_ENDPOINT)
        .bearer_auth(&cfg.api_key)
        .timeout(Duration::from_secs(15))
        .json(&body)
        .send()
        .await;

    let Ok(resp) = res else {
        return local_fallback(obs);
    };
    if !resp.status().is_success() {
        return local_fallback(obs);
    }
    let Ok(v) = resp.json::<Value>().await else {
        return local_fallback(obs);
    };

    let mut text = v
        .get("output_text")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();

    if text.trim().is_empty() {
        if let Some(arr) = v.get("output").and_then(|x| x.as_array()) {
            let mut parts = Vec::new();
            for item in arr {
                let itype = item.get("type").and_then(|x| x.as_str()).unwrap_or("");
                if let Some(content) = item.get("content").and_then(|x| x.as_array()) {
                    for blk in content {
                        let btype = blk.get("type").and_then(|x| x.as_str()).unwrap_or("");
                        if (itype == "message" || btype == "output_text") && btype != "reasoning_text" {
                            if let Some(t) = blk.get("text").and_then(|x| x.as_str()) {
                                parts.push(t.to_string());
                            }
                        }
                    }
                }
            }
            text = parts.join("\n");
        }
    }

    parse_advice(&text).unwrap_or_else(|| local_fallback(obs))
}
