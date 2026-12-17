//! こどもの見た目（5段階）と「ドパの数値」。
//!
//! キャラはこども1人だけで、進化はしない。PCの使い方でドパの数値（0〜100）が上下し、
//! その数値で見た目が5段階のどれかに決まる。数値は行ったり来たりするので、見た目も行ったり来たりする。
//!   - ドパ寄りの画面（動画・ゲーム・SNS）を見ている間は数値が上がる
//!   - セロ寄りの画面（作業・調べもの）を見ている間は数値が下がる
//!   - どちらでもない・離席中は、ゆっくり 50（まんなか）に戻っていく
//!
//! しきい値は学習データ（ai-training/build_dataset.py の STATES）と同じ:
//!   90以上=ドパ暴走 / 65〜89=ドパ寄り / 36〜64=まんなか / 11〜35=セロ寄り / 10以下=セロ極み
//!
//! このファイルは crate:: も外部のクレートも使わないので、どの OS でも単体でテストできる。

pub struct LookInfo {
    pub look_id: &'static str,
    pub name: &'static str,
    /// 画面に出す短い説明（例「ドパの数値 90〜100」）
    pub title: &'static str,
    /// "dopa" | "sero" | "neutral"（ドパる・セロるの側や、歩く速さに使う）
    pub alignment: &'static str,
    /// ドパ側ほど大きい。セロ極み=-2 … ドパ暴走=2
    pub rank: i8,
    /// この見た目になるドパの数値の範囲（整数に丸めた値で、両はしを含む）
    pub min: u8,
    pub max: u8,
    pub accent_color: &'static str,
    pub description: &'static str,
}

/// ドパ側から順に並べる
pub const LOOKS: &[LookInfo] = &[
    LookInfo {
        look_id: "dopa_max",
        name: "ドパ暴走",
        title: "ドパの数値 90〜100",
        alignment: "dopa",
        rank: 2,
        min: 90,
        max: 100,
        accent_color: "#FF1E8E",
        description: "ドパがありえないくらい多い。ネオンみたいに光って、しゃべりも大げさになる。",
    },
    LookInfo {
        look_id: "dopa",
        name: "ドパ寄り",
        title: "ドパの数値 65〜89",
        alignment: "dopa",
        rank: 1,
        min: 65,
        max: 89,
        accent_color: "#EC4899",
        description: "目がギラギラして、そわそわ。ショート動画が見たい。",
    },
    LookInfo {
        look_id: "neutral",
        name: "まんなか",
        title: "ドパの数値 36〜64",
        alignment: "neutral",
        rank: 0,
        min: 36,
        max: 64,
        accent_color: "#F59E0B",
        description: "ふつうのこども。気が散りやすい。",
    },
    LookInfo {
        look_id: "sero",
        name: "セロ寄り",
        title: "ドパの数値 11〜35",
        alignment: "sero",
        rank: -1,
        min: 11,
        max: 35,
        accent_color: "#10B981",
        description: "おっとり。頭のわかばがピンとしている。",
    },
    LookInfo {
        look_id: "sero_max",
        name: "セロ極み",
        title: "ドパの数値 0〜10",
        alignment: "sero",
        rank: -2,
        min: 0,
        max: 10,
        accent_color: "#0D9488",
        description: "落ち着きすぎて、仙人ごっこ中。",
    },
];

/// ドパの数値の最初の値（まんなか）
pub const LEVEL_START: f64 = 50.0;
/// ドパ寄り・セロ寄りの画面を1秒見ると、数値がどれだけ動くか（30秒で1）
pub const LEVEL_PER_SEC: f64 = 1.0 / 30.0;
/// どちらでもない・離席中に、1秒で 50 へ戻る量（3分で1）
pub const LEVEL_DRIFT_PER_SEC: f64 = 1.0 / 180.0;
/// 見た目のさかい目でパタパタ切り替わらないように、今の見た目の範囲を
/// これだけはみ出すまでは見た目を変えない
pub const HYSTERESIS: f64 = 2.0;

pub fn find_look(id: &str) -> &'static LookInfo {
    LOOKS.iter().find(|l| l.look_id == id).unwrap_or(&LOOKS[2])
}

pub fn is_look_id(id: &str) -> bool {
    LOOKS.iter().any(|l| l.look_id == id)
}

/// ドパの数値から見た目を決める（さかい目のゆとりは考えない）
pub fn look_for(level: f64) -> &'static LookInfo {
    let l = level.clamp(0.0, 100.0).round() as u8;
    LOOKS.iter().find(|x| l >= x.min && l <= x.max).unwrap_or(&LOOKS[2])
}

/// 今の見た目 current のまま、数値が level になったときの見た目。
/// 今の範囲から HYSTERESIS 以上はみ出したときだけ変える
pub fn next_look(current: &str, level: f64) -> &'static LookInfo {
    let cur = find_look(current);
    let level = level.clamp(0.0, 100.0);
    // 範囲は整数（両はしを含む）なので、四捨五入で同じ見た目になる幅は min-0.5 〜 max+0.5
    let lo = cur.min as f64 - 0.5 - HYSTERESIS;
    let hi = cur.max as f64 + 0.5 + HYSTERESIS;
    if is_look_id(current) && level >= lo && level < hi {
        cur
    } else {
        look_for(level)
    }
}

/// 活動 activity（"dopa" | "sero" | "neutral" | "idle"）を dt 秒続けたあとのドパの数値
pub fn step_level(level: f64, activity: &str, dt: f64) -> f64 {
    let next = match activity {
        "dopa" => level + dt * LEVEL_PER_SEC,
        "sero" => level - dt * LEVEL_PER_SEC,
        _ => {
            let d = dt * LEVEL_DRIFT_PER_SEC;
            if level > LEVEL_START {
                (level - d).max(LEVEL_START)
            } else {
                (level + d).min(LEVEL_START)
            }
        }
    };
    next.clamp(0.0, 100.0)
}

/// 見た目が prev から next に変わったときに使うセリフの場面。
/// ドパ側に動いたら look_to_dopa、セロ側に動いたら look_to_sero（どちらも「変わったあと」の見た目が話す）
pub fn change_scene(prev: &str, next: &str) -> &'static str {
    if find_look(next).rank > find_look(prev).rank {
        "look_to_dopa"
    } else {
        "look_to_sero"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn しきい値は学習データと同じ() {
        let cases = [
            (100.0, "dopa_max"),
            (90.0, "dopa_max"),
            (89.0, "dopa"),
            (65.0, "dopa"),
            (64.0, "neutral"),
            (50.0, "neutral"),
            (36.0, "neutral"),
            (35.0, "sero"),
            (11.0, "sero"),
            (10.0, "sero_max"),
            (0.0, "sero_max"),
            // はみ出した値も端の見た目になる
            (-5.0, "sero_max"),
            (130.0, "dopa_max"),
        ];
        for (lv, id) in cases {
            assert_eq!(look_for(lv).look_id, id, "level {lv}");
        }
    }

    #[test]
    fn 範囲は0から100まで隙間なく重ならずにつながる() {
        for l in 0..=100u8 {
            assert_eq!(LOOKS.iter().filter(|x| l >= x.min && l <= x.max).count(), 1, "{l}");
        }
        // ドパ側から順で、rank も順に下がる
        for w in LOOKS.windows(2) {
            assert!(w[0].rank > w[1].rank);
            assert_eq!(w[0].min, w[1].max + 1);
        }
    }

    #[test]
    fn さかい目ではゆとりを越えるまで見た目を変えない() {
        // まんなか(36〜64) から上へ：64.5 以上で四捨五入すると 65 だが、ゆとり 2 を越える 66.5 までは変えない
        assert_eq!(next_look("neutral", 65.0).look_id, "neutral");
        assert_eq!(next_look("neutral", 66.4).look_id, "neutral");
        assert_eq!(next_look("neutral", 66.5).look_id, "dopa");
        // ドパ寄りから戻るときも同じ
        assert_eq!(next_look("dopa", 63.0).look_id, "dopa");
        assert_eq!(next_look("dopa", 62.4).look_id, "neutral");
        // 一気に飛んだら、その数値の見た目になる
        assert_eq!(next_look("sero_max", 95.0).look_id, "dopa_max");
        // 知らない id（昔の保存データの形態名など）は、その数値の見た目にする
        assert_eq!(next_look("teen_dopa", 50.0).look_id, "neutral");
        assert_eq!(next_look("egg", 5.0).look_id, "sero_max");
    }

    #[test]
    fn 両端の見た目には端まで行ける() {
        assert_eq!(next_look("dopa", 100.0).look_id, "dopa_max");
        assert_eq!(next_look("sero", 0.0).look_id, "sero_max");
        assert_eq!(next_look("dopa_max", 100.0).look_id, "dopa_max");
        assert_eq!(next_look("sero_max", 0.0).look_id, "sero_max");
    }

    #[test]
    fn 数値はドパで上がりセロで下がり_ほかは50へ戻る() {
        assert!((step_level(50.0, "dopa", 30.0) - 51.0).abs() < 1e-9);
        assert!((step_level(50.0, "sero", 30.0) - 49.0).abs() < 1e-9);
        assert!((step_level(60.0, "neutral", 180.0) - 59.0).abs() < 1e-9);
        assert!((step_level(40.0, "idle", 180.0) - 41.0).abs() < 1e-9);
        // 50 を通りこさない
        assert_eq!(step_level(50.2, "idle", 1000.0), 50.0);
        assert_eq!(step_level(49.8, "neutral", 1000.0), 50.0);
        // 0〜100 からはみ出さない
        assert_eq!(step_level(99.9, "dopa", 1000.0), 100.0);
        assert_eq!(step_level(0.1, "sero", 1000.0), 0.0);
    }

    #[test]
    fn 変わった向きで場面を選ぶ() {
        assert_eq!(change_scene("neutral", "dopa"), "look_to_dopa");
        assert_eq!(change_scene("dopa", "dopa_max"), "look_to_dopa");
        assert_eq!(change_scene("dopa_max", "dopa"), "look_to_sero");
        assert_eq!(change_scene("sero_max", "sero"), "look_to_dopa");
        assert_eq!(change_scene("neutral", "sero"), "look_to_sero");
        // 一気に飛んでも、向きで決まる
        assert_eq!(change_scene("sero_max", "dopa_max"), "look_to_dopa");
    }
}
