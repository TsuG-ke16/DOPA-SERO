//! 探検ときせかえ。
//!
//! ユーザーがためたドパポイントかセロポイントを使って、こどもを「作り物の世界」へ探検に行かせる。
//! しばらくすると、きせかえアイテムを1つ拾って帰ってくる。
//!   - ドパ探検 = ネオンの街やゲームセンターのような、にぎやかな場所（キラキラ・ゲームっぽい物）
//!   - セロ探検 = 森や原っぱのような、静かな場所（葉っぱ・どんぐりっぽい物）
//!   - めずらしいアイテムは、ドパ暴走のときのドパ探検・セロ極みのときのセロ探検でだけ見つかる
//!
//! 拾ってくるものは、ぜんぶこのファイルに書いた作り物。
//! ユーザーのファイルやフォルダを読む・一覧にする・さわることは、探検では一切しない。
//!
//! このファイルは Windows の API を使わないので、どの OS でも `cargo test` で確かめられる。

use serde::{Deserialize, Serialize};

/// 探検1回に使うポイント（1pt = その活動1分）
pub const EXPLORE_COST_PT: u64 = 5;
/// 探検から帰ってくるまでの秒数
pub const EXPLORE_TRIP_SEC: u64 = 60;
/// 両端の見た目で探検に出たとき、めずらしいアイテムが出る確率
pub const RARE_CHANCE: f64 = 0.35;

/// きせかえアイテム1つ分
#[derive(Debug, Clone, Serialize)]
pub struct ItemInfo {
    pub id: &'static str,
    pub name: &'static str,
    /// どこに付けるか "head"（頭）| "face"（顔）
    pub slot: &'static str,
    /// どちらの探検で見つかるか "dopa" | "sero"
    pub side: &'static str,
    /// めずらしいアイテムか（両端の見た目で探検したときだけ出る）
    pub rare: bool,
}

pub const ITEMS: &[ItemInfo] = &[
    // 絵はデザイン案（すりガラス案）のドット絵。public/art/items/<id>.png に、こどもと同じ大きさで置いてある
    // ── ドパ探検（にぎやか）──
    ItemInfo { id: "hat_cap", name: "キャップ", slot: "head", side: "dopa", rare: false },
    ItemInfo { id: "hat_cat", name: "ねこみみ", slot: "head", side: "dopa", rare: false },
    ItemInfo { id: "face_sun", name: "サングラス", slot: "face", side: "dopa", rare: false },
    ItemInfo { id: "face_heart", name: "ハート", slot: "face", side: "dopa", rare: false },
    ItemInfo { id: "hat_crown", name: "おうかん", slot: "head", side: "dopa", rare: true },
    ItemInfo { id: "face_star", name: "ほっぺ星", slot: "face", side: "dopa", rare: true },
    // ── セロ探検（しずか）──
    ItemInfo { id: "hat_knit", name: "ニット", slot: "head", side: "sero", rare: false },
    ItemInfo { id: "hat_ribbon", name: "リボン", slot: "head", side: "sero", rare: false },
    ItemInfo { id: "face_glasses", name: "めがね", slot: "face", side: "sero", rare: false },
    ItemInfo { id: "face_band", name: "ばんそうこう", slot: "face", side: "sero", rare: false },
    ItemInfo { id: "hat_sprout", name: "ふたば", slot: "head", side: "sero", rare: true },
    ItemInfo { id: "face_mask", name: "マスク", slot: "face", side: "sero", rare: true },
];

/// 前のバージョン（仮の絵のころ）のアイテム id を、同じ場所・同じ側・同じめずらしさの新しい id に読みかえる。
/// 保存データに前の id が残っていても、拾ったものが消えないようにするため
pub fn legacy_item_id(old: &str) -> Option<&'static str> {
    Some(match old {
        "headphones" => "hat_cap",
        "neon_cap" => "hat_cat",
        "shining_crown" => "hat_crown",
        "sparkle_glasses" => "face_sun",
        "heart_sunglasses" => "face_heart",
        "star_goggles" => "face_star",
        "acorn_hat" => "hat_knit",
        "flower_crown" => "hat_ribbon",
        "cloud_hat" => "hat_sprout",
        "round_glasses" => "face_glasses",
        "leaf_mask" => "face_band",
        "moon_glasses" => "face_mask",
        _ => return None,
    })
}

pub fn find_item(id: &str) -> Option<&'static ItemInfo> {
    ITEMS.iter().find(|i| i.id == id)
}

/// 出かけている最中の探検。アプリを閉じても続きから帰ってこられるように保存する
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Trip {
    /// "dopa" | "sero"
    pub side: String,
    /// 出発した時刻と、帰ってくる時刻（UNIX 秒）
    pub started_at: u64,
    pub return_at: u64,
    /// めずらしいアイテムが出る見た目（ドパ暴走でドパ探検・セロ極みでセロ探検）で出発したか
    pub rare_ok: bool,
}

impl Trip {
    pub fn new(side: &str, look_id: &str, now: u64) -> Self {
        let rare_ok = matches!((side, look_id), ("dopa", "dopa_max") | ("sero", "sero_max"));
        Self { side: side.to_string(), started_at: now, return_at: now + EXPLORE_TRIP_SEC, rare_ok }
    }

    /// 帰ってくるまであと何秒か
    pub fn remaining(&self, now: u64) -> u64 {
        self.return_at.saturating_sub(now)
    }

    /// 帰ってくる時刻になったか。
    /// PC の時計が出発より前に戻されたとき（started_at > now）も、待たせ続けないように帰ってくる
    pub fn is_due(&self, now: u64) -> bool {
        now >= self.return_at || now < self.started_at
    }
}

/// 0.0〜1.0 の乱数から、長さ n のどれか1つの番号を選ぶ
fn pick_index(n: usize, r: f64) -> usize {
    ((r.clamp(0.0, 0.999_999) * n as f64) as usize).min(n.saturating_sub(1))
}

/// 探検から持ち帰るアイテムを決める。
/// まだ持っていないものを優先し、その側のものを全部持っているときは、持っているものからまた拾う。
pub fn pick_item(trip: &Trip, owned: &[String], rng: &mut dyn FnMut() -> f64) -> &'static ItemInfo {
    let want_rare = trip.rare_ok && rng() < RARE_CHANCE;
    let side_items = |rare: bool| -> Vec<&'static ItemInfo> {
        ITEMS.iter().filter(|i| i.side == trip.side && i.rare == rare).collect()
    };
    let mut pool = side_items(want_rare);
    // めずらしいものを全部持っていたら、ふつうのものにする（新しいものが出るほうがうれしいため）
    if want_rare && pool.iter().all(|i| owned.iter().any(|o| o == i.id)) {
        pool = side_items(false);
    }
    let fresh: Vec<&'static ItemInfo> = pool.iter().copied().filter(|i| !owned.iter().any(|o| o == i.id)).collect();
    let pool = if fresh.is_empty() { pool } else { fresh };
    pool[pick_index(pool.len(), rng())]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seq(vals: Vec<f64>) -> impl FnMut() -> f64 {
        let mut i = 0;
        move || {
            let v = vals[i % vals.len()];
            i += 1;
            v
        }
    }

    #[test]
    fn アイテムは12個で頭と顔に6つずつ_idは重ならない() {
        assert_eq!(ITEMS.len(), 12);
        assert_eq!(ITEMS.iter().filter(|i| i.slot == "head").count(), 6);
        assert_eq!(ITEMS.iter().filter(|i| i.slot == "face").count(), 6);
        for (n, a) in ITEMS.iter().enumerate() {
            assert!(ITEMS[n + 1..].iter().all(|b| b.id != a.id && b.name != a.name), "{} が重なっている", a.id);
        }
        // めずらしいものは、それぞれの側に2つずつ
        for side in ["dopa", "sero"] {
            assert_eq!(ITEMS.iter().filter(|i| i.side == side && i.rare).count(), 2);
            assert_eq!(ITEMS.iter().filter(|i| i.side == side && !i.rare).count(), 4);
        }
    }

    #[test]
    fn めずらしいアイテムは両端の見た目で同じ側に探検したときだけ() {
        assert!(Trip::new("dopa", "dopa_max", 0).rare_ok);
        assert!(Trip::new("sero", "sero_max", 0).rare_ok);
        for (side, look) in [("dopa", "dopa"), ("dopa", "sero_max"), ("sero", "dopa_max"), ("sero", "sero"), ("dopa", "neutral")] {
            assert!(!Trip::new(side, look, 0).rare_ok, "{side} {look}");
        }
        // rare_ok でない探検では、乱数がどうでもめずらしいものは出ない
        let trip = Trip::new("dopa", "dopa", 0);
        for r in [0.0, 0.1, 0.5, 0.99] {
            assert!(!pick_item(&trip, &[], &mut seq(vec![r])).rare);
        }
    }

    #[test]
    fn 探検した側のアイテムだけを拾う() {
        for side in ["dopa", "sero"] {
            let trip = Trip::new(side, if side == "dopa" { "dopa_max" } else { "sero_max" }, 0);
            for r in [0.0, 0.2, 0.34, 0.36, 0.7, 0.999] {
                let it = pick_item(&trip, &[], &mut seq(vec![r]));
                assert_eq!(it.side, side);
            }
        }
    }

    #[test]
    fn 両端ならめずらしいアイテムが出ることがある() {
        let trip = Trip::new("sero", "sero_max", 0);
        // 1つ目の乱数がめずらしさの判定（0.1 < 0.35 なのでめずらしい）、2つ目でどれかを選ぶ
        let it = pick_item(&trip, &[], &mut seq(vec![0.1, 0.0]));
        assert!(it.rare);
        assert_eq!(it.side, "sero");
        let it = pick_item(&trip, &[], &mut seq(vec![0.9, 0.0]));
        assert!(!it.rare);
    }

    #[test]
    fn まだ持っていないものを優先し_全部持っていたら持っているものから拾う() {
        let trip = Trip::new("dopa", "dopa", 0);
        let owned: Vec<String> = vec!["hat_cap".into(), "hat_cat".into(), "face_sun".into()];
        for r in [0.0, 0.5, 0.99] {
            assert_eq!(pick_item(&trip, &owned, &mut seq(vec![r])).id, "face_heart");
        }
        let all: Vec<String> = ITEMS.iter().map(|i| i.id.to_string()).collect();
        let it = pick_item(&trip, &all, &mut seq(vec![0.5]));
        assert_eq!(it.side, "dopa");
        assert!(!it.rare);
    }

    #[test]
    fn めずらしいものを全部持っていたらふつうのものになる() {
        let trip = Trip::new("dopa", "dopa_max", 0);
        let owned: Vec<String> = vec!["hat_crown".into(), "face_star".into()];
        let it = pick_item(&trip, &owned, &mut seq(vec![0.0, 0.0]));
        assert!(!it.rare);
        assert_eq!(it.side, "dopa");
    }

    #[test]
    fn 帰る時刻と残り時間() {
        let t = Trip::new("sero", "sero", 1000);
        assert_eq!(t.return_at, 1000 + EXPLORE_TRIP_SEC);
        assert!(!t.is_due(1000));
        assert_eq!(t.remaining(1010), EXPLORE_TRIP_SEC - 10);
        assert!(t.is_due(1000 + EXPLORE_TRIP_SEC));
        assert_eq!(t.remaining(5000), 0);
        // 時計が戻されても帰ってこられる
        assert!(t.is_due(10));
    }

    #[test]
    fn 前のアイテムidは同じ場所と側の新しいidに読みかわる() {
        for old in [
            "headphones", "neon_cap", "shining_crown", "sparkle_glasses", "heart_sunglasses", "star_goggles",
            "acorn_hat", "flower_crown", "cloud_hat", "round_glasses", "leaf_mask", "moon_glasses",
        ] {
            let id = legacy_item_id(old).unwrap();
            assert!(find_item(id).is_some(), "{old} -> {id}");
        }
        assert_eq!(legacy_item_id("moon_glasses"), Some("face_mask"));
        assert_eq!(legacy_item_id("hat_cap"), None);
        // 12個がちょうど1つずつに対応する
        let mut ids: Vec<&str> = ["headphones", "neon_cap", "shining_crown", "sparkle_glasses", "heart_sunglasses", "star_goggles",
            "acorn_hat", "flower_crown", "cloud_hat", "round_glasses", "leaf_mask", "moon_glasses"]
            .iter().map(|o| legacy_item_id(o).unwrap()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), ITEMS.len());
    }
}
