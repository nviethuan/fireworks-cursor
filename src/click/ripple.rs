//! Water ripple: sóng nước lan ra từ điểm click.
//!
//! Mỗi cú click tạo vài vòng tròn đồng tâm nở dần, mảnh dần rồi tan, cộng một
//! đốm sáng nhỏ ở tâm như giọt nước vừa chạm mặt nước. Vẽ hoàn toàn bằng Core
//! Graphics trên cửa sổ overlay nên không cần chụp màn hình (không cần quyền
//! Screen Recording).
//!
//! Muốn bỏ: xoá file này + `pub mod ripple;` trong `click/mod.rs`.

use crate::click::{square_around, Bounds, Frame};
use std::sync::Mutex;

/// Tuổi thọ vòng ngoài (giây); mỗi vòng trong ngắn hơn [`RING_LIFE_STEP`].
const LIFE: f64 = 1.0;
const RING_LIFE_STEP: f64 = 0.05;
/// Số vòng sóng của một cú click và khoảng trễ giữa hai vòng liên tiếp.
/// Nhiều vòng hơn -> cảm giác mặt nước bị khuấy; ít vòng -> một cú nhỏ giọt gọn.
const RINGS: usize = 4;
const RING_DELAY: f64 = 0.075;
/// Bán kính lớn nhất của vòng ngoài (point): sóng lan xa hay gần.
const MAX_RADIUS: f64 = 88.0;
const MAX_HITS: usize = 8;

struct Hit {
    x: f64,
    y: f64,
    age: f64,
}

static HITS: Mutex<Vec<Hit>> = Mutex::new(Vec::new());

fn hits() -> std::sync::MutexGuard<'static, Vec<Hit>> {
    match HITS.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

pub fn spawn(x: f64, y: f64) {
    let mut list = hits();
    while list.len() >= MAX_HITS {
        list.remove(0);
    }
    list.push(Hit { x, y, age: 0.0 });
}

pub fn update(dt: f64) {
    let mut list = hits();
    list.retain_mut(|hit| {
        hit.age += dt;
        hit.age < LIFE
    });
}

pub fn clear() {
    hits().clear();
}

/// Có cú click nào đang lan sóng không (để overlay không hạ frame rate).
pub fn animating() -> bool {
    !hits().is_empty()
}

pub fn bounds() -> Option<Bounds> {
    let list = hits();
    let mut union: Option<Bounds> = None;
    for hit in list.iter() {
        let b = square_around(hit.x, hit.y, MAX_RADIUS + 14.0);
        union = Some(match union {
            Some(u) => (u.0.min(b.0), u.1.min(b.1), u.2.max(b.2), u.3.max(b.3)),
            None => b,
        });
    }
    union
}

/// Bán kính, độ mờ và độ dày của vòng thứ `ring` ở tuổi `age`.
/// `None` khi vòng chưa ra đời hoặc đã tan.
fn ring_shape(age: f64, ring: usize) -> Option<(f64, f64, f64)> {
    let age = age - ring as f64 * RING_DELAY;
    if age <= 0.0 {
        return None;
    }
    // Vòng trong tắt sớm hơn để cuối đời không dồn thành một cục dày.
    let life = (LIFE - ring as f64 * RING_LIFE_STEP).max(0.2);
    let t = age / life;
    if t >= 1.0 {
        return None;
    }
    // Nở rất nhanh lúc đầu rồi chậm dần: năng lượng toả ra mặt nước.
    let radius = 4.0 + (MAX_RADIUS - ring as f64 * 10.0) * t.powf(0.55);
    let fade = (1.0 - t).powi(2);
    // Sóng mỏng dần khi lan xa (bớt năng lượng).
    let width = (1.2 + 2.8 * (1.0 - t)) * (1.0 - 0.10 * ring as f64);
    Some((radius, fade, width))
}

/// Vẽ các vòng sóng. `stroke_circle`/`fill_oval` nhận toạ độ trong cửa sổ
/// overlay nên phải trừ gốc cửa sổ (`frame`) khỏi toạ độ toàn cục.
pub fn draw(frame: &Frame) {
    for hit in hits().iter() {
        let cx = hit.x - frame.offset_x;
        let cy = hit.y - frame.offset_y;

        for ring in 0..RINGS {
            let Some((radius, fade, width)) = ring_shape(hit.age, ring) else {
                continue;
            };
            // Máng tối ngay phía trong đỉnh sóng: mặt nước trông như bị lõm xuống.
            let trough = (radius - width * 0.55).max(1.0);
            // Đỉnh sáng hơi lệch ra ngoài thân sóng, giống ánh sáng bắt mép nước.
            let crest = radius + width * 0.15;

            // Quầng sáng lan mềm quanh đỉnh sóng
            crate::stroke_circle(cx, cy, radius, 0.42, 0.76, 1.0, 0.07 * fade, width * 3.2);
            crate::stroke_circle(cx, cy, trough, 0.14, 0.38, 0.62, 0.12 * fade, width * 0.7);
            // Thân sóng xanh nhạt
            crate::stroke_circle(cx, cy, radius, 0.72, 0.92, 1.0, 0.28 * fade, width);
            // Đỉnh sóng trắng, mảnh và sáng
            crate::stroke_circle(cx, cy, crest, 1.0, 1.0, 1.0, 0.72 * fade, width * 0.45);
        }

        // Giọt nước chạm mặt nước: đốm sáng nhỏ loé lên rồi tan.
        let splash = (hit.age / 0.22).clamp(0.0, 1.0);
        if splash < 1.0 {
            let alpha = (1.0 - splash) * 0.8;
            crate::fill_oval(cx, cy, 2.0 + 4.0 * splash, 0.85, 0.95, 1.0, alpha * 0.35);
            crate::fill_oval(cx, cy, 1.0 + 1.6 * splash, 1.0, 1.0, 1.0, alpha);
        }
    }
}
