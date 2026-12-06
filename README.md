# Fireworks-cursor

<p align="center">
  <img src="demo/demo.gif" alt="Demo App" width="500">
</p>

## Âm thanh

Các file trong `assets/` được cắt lại (mono, 44.1 kHz, 16-bit) cho vừa một lần click:

| File | Nguồn |
|---|---|
| `click.wav` | CC0 |
| `pop.wav` | Mixkit – “Bubble pop up alert notification” |
| `chime.wav` | Mixkit – “Relaxing bell chime” |
| `firework.wav` | Mixkit – “Clear firework explosions” |
| `boom.wav` | Mixkit – “Short explosion” |

Mixkit Free License: dùng được cho cả mục đích thương mại, không cần ghi công.

## Phiên bản và cập nhật

Version chỉ nằm một chỗ: `version` trong `Cargo.toml`. Tag phát hành là `v` + version
dó (`version = "0.2.0"` ↔ tag `v0.2.0`) — workflow release sẽ từ chối nếu hai bên lệch.

App cũng in version khi chạy `MacFireworks.app/Contents/MacOS/mac_fireworks --version`.

### Phát hành

```bash
# 1. tăng version trong Cargo.toml, ví dụ 0.2.0
# 2. commit rồi tag đúng version và push
git tag v0.2.0
git push origin v0.2.0
```

Workflow `.github/workflows/release.yml` build cả hai kiến trúc trên runner macOS
Apple Silicon (build chéo Intel) và tạo GitHub Release với 4 asset:

| File | Dùng để |
|---|---|
| `MacFireworks-<version>-arm64.dmg` | cài tay trên Apple Silicon |
| `MacFireworks-<version>-x64.dmg` | cài tay trên Mac Intel |
| `MacFireworks-<version>-arm64.zip` | app tự cập nhật (Apple Silicon) |
| `MacFireworks-<version>-x64.zip` | app tự cập nhật (Mac Intel) |

Có thể chạy lại bằng tay: Actions → release → Run workflow (nhập tag).

**Ký và notarize (tuỳ chọn).** Không có secrets thì app được ký ad-hoc, người tải sẽ
phải chuột phải → Open. Muốn bản phát hành mở được bình thường, thêm các secrets:

| Secret | Giá trị |
|---|---|
| `MACOS_CERT_P12` | chứng chỉ Developer ID Application (.p12) dạng base64 |
| `MACOS_CERT_PASSWORD` | mật khẩu của file .p12 |
| `MACOS_SIGNING_IDENTITY` | `Developer ID Application: Ten (TEAMID)` |
| `APPLE_ID` | Apple ID dùng để notarize |
| `APPLE_TEAM_ID` | Team ID |
| `MACOS_NOTARY_PASSWORD` | app-specific password cho notarytool |

### Tự kiểm tra bản mới

- Mở panel settings (bấm icon ✦ trên menu bar) sẽ thấy version, ô
  *Check for updates automatically* (mặc định bật) và nút *Check for updates*.
- Khi bật, app hỏi GitHub Releases 8 giây sau khi khởi động và tối thiểu 12 giờ một lần
  (mốc lần cuối lưu trong `NSUserDefaults`).
- Có bản mới → hỏi *Cập nhật ngay*; app tải file `.zip` đúng kiến trúc, thay
  `MacFireworks.app` đang chạy (giữ bản cũ làm backup, lùi lại nếu lỗi) rồi mở lại.
  Nếu không ghi được vào thư mục chứa app, app mở trang tải để cài bằng tay.
- Không thêm thư viện mạng nào: app gọi `curl` có sẵn của macOS.
- Sau khi cập nhật, macOS có thể hỏi lại quyền Accessibility / Input Monitoring vì
  code signature đổi (với chứng chỉ Developer ID ổn định thì không).

### Windows / Linux

Mã nguồn hiện chỉ dành cho macOS: cửa sổ overlay dùng AppKit (`cocoa`), bắt chuột bằng
`CGEventTap`, phát tiếng bằng `NSSound`, lưu tuỳ chọn bằng `NSUserDefaults`. Muốn có bản
Windows/Linux cần viết lại phần nền tảng (hook chuột + cửa sổ trong suốt + phát âm
thanh) rồi mới thêm target vào matrix của workflow.
