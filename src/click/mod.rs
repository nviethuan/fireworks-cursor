//! Hiệu ứng khi click. Mỗi hiệu ứng nằm trong một file riêng để dễ thêm/bỏ:
//!
//! * `ripple.rs` — sóng nước lan ra từ điểm click (Core Graphics)
//!
//! Muốn bỏ một hiệu ứng: xoá file tương ứng, xoá `pub mod` ở đây, xoá nhánh
//! trong `spawn()`/`update()`/`draw()`/`bounds()`/`clear()` và mục trong
//! `CLICK_MENU` ở `main.rs`.

pub mod ripple;

/// Vùng cần vẽ lại, toạ độ Cocoa toàn cục: (x0, y0, x1, y1)
pub type Bounds = (f64, f64, f64, f64);

/// Một cửa sổ overlay đang vẽ frame này.
pub struct Frame {
    pub offset_x: f64,
    pub offset_y: f64,
}

/// Gọi khi click, theo hiệu ứng đang chọn (trừ pháo hoa và Off).
pub fn spawn(effect: u8, x: f64, y: f64) {
    if effect == crate::CLICK_RIPPLE {
        ripple::spawn(x, y);
    }
}

/// Cập nhật mọi hiệu ứng (main thread, mỗi frame một lần).
pub fn update(dt: f64) {
    ripple::update(dt);
}

/// Vẽ phần Core Graphics của các hiệu ứng (bên trong `drawRect`).
pub fn draw(frame: &Frame) {
    ripple::draw(frame);
}

/// Vùng cần làm sạch/vẽ lại của tất cả hiệu ứng (toạ độ Cocoa toàn cục).
pub fn bounds() -> Option<Bounds> {
    ripple::bounds()
}

/// Có hiệu ứng click nào đang chạy không.
pub fn animating() -> bool {
    ripple::animating()
}

/// Xoá sạch mọi thứ (khi đổi hiệu ứng hoặc tắt).
pub fn clear() {
    ripple::clear();
}

/// Hình chữ nhật (Cocoa) của một điểm ± bán kính.
pub fn square_around(x: f64, y: f64, radius: f64) -> Bounds {
    (x - radius, y - radius, x + radius, y + radius)
}
