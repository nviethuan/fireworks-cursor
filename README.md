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

Workflow `.github/workflows/release.yml` build mỗi kiến trúc trên runner native của
nó (`macos-15` cho Apple Silicon, `macos-15-intel` cho Intel) và tạo GitHub Release
với 4 asset:

| File | Dùng để |
|---|---|
| `MacFireworks-<version>-arm64.dmg` | cài tay trên Apple Silicon |
| `MacFireworks-<version>-x64.dmg` | cài tay trên Mac Intel |
| `MacFireworks-<version>-arm64.zip` | app tự cập nhật (Apple Silicon) |
| `MacFireworks-<version>-x64.zip` | app tự cập nhật (Mac Intel) |

Có thể chạy lại bằng tay: Actions → release → Run workflow (nhập tag).

### Ký Developer ID và notarize (bắt buộc)

Release chỉ được phát hành khi đã ký bằng **Developer ID Application** và notarize.
Không có secrets thì job `build` **dừng ngay** với lỗi `Thiếu secrets: …` và không có
release nào được tạo — workflow không bao giờ phát hành bản ký ad-hoc.
Ngoại lệ duy nhất: chạy tay (Actions → release → Run workflow) và tick **`allow_adhoc`**.
Khi đó build ký ad-hoc, release bị đánh dấu **prerelease** với tên `<tag> (unsigned)`,
`/releases/latest` bỏ qua prerelease nên app không tự cập nhật lên bản đó. Push tag
luôn fail cứng nếu thiếu secrets (input này không có tác dụng với push tag).

Chạy lại **cùng tag** không cần xoá gì: nếu release của tag đã tồn tại (ví dụ bản
`(unsigned)` từ lần `allow_adhoc`), job `publish` cập nhật tại chỗ — đổi title (bỏ
`(unsigned)`), tắt prerelease, thay asset cùng tên file và gỡ khối cảnh báo unsigned
khỏi release notes. Vì vậy có secrets rồi thì chỉ cần chạy lại workflow cho đúng tag
đó là bản phát hành chuyển thành ký Developer ID + notarize.

Chạy lại bằng **Re-run all jobs** (không phải chỉ re-run job `publish`): re-run riêng
`publish` không có output `signed` của `build`, nên job đó fail kèm hướng dẫn thay vì
đoán là bản unsigned và hạ release đã ký xuống prerelease.

Lý do: macOS nhớ quyền Accessibility / Input Monitoring theo *yêu cầu chữ ký* của app.
Bản ad-hoc có yêu cầu là cdhash, đổi mỗi lần build, nên cài `.dmg`/`.zip` bản mới là
mất quyền và cả hiệu ứng click lẫn tiếng click tắt. Chữ ký Developer ID giữ nguyên
yêu cầu giữa các version nên quyền đã cấp vẫn dùng được sau khi cập nhật.

Thêm các secrets trong Settings → Secrets and variables → Actions:

| Secret | Giá trị |
|---|---|
| `MACOS_CERT_P12` | chứng chỉ Developer ID Application (.p12) dạng base64 |
| `MACOS_CERT_PASSWORD` | mật khẩu của file .p12 |
| `MACOS_SIGNING_IDENTITY` | `Developer ID Application: Ten (TEAMID)` |
| `APPLE_ID` | Apple ID dùng để notarize |
| `APPLE_TEAM_ID` | Team ID |
| `MACOS_NOTARY_PASSWORD` | app-specific password cho notarytool |

Workflow kiểm tra từng bước và fail nếu sai: `MACOS_SIGNING_IDENTITY` phải bắt đầu bằng
`Developer ID Application: `, chứng chỉ phải có trong keychain sau khi import, bundle
phải ký đúng chứng chỉ đó kèm hardened runtime (`flags=…runtime`), `codesign --verify
--strict` phải qua, `notarytool … --wait` phải Accepted, và `spctl --assess` phải báo
`Notarized Developer ID`.

Cài tay trên máy mình thì không cần secrets: `./package.sh` tự dò chứng chỉ có trong
keychain (hoặc nhận `CODESIGN_IDENTITY`) và ký bằng chứng chỉ đó. Khi đổi chứng chỉ
(hoặc ký ad-hoc) thì phải cấp lại quyền trong System Settings → Privacy & Security.

### Mở bản unsigned (ad-hoc) vừa tải về

Bản phát hành bằng `allow_adhoc` bị Gatekeeper chặn ở lần mở đầu tiên với hộp thoại
*“MacFireworks.app” Not Opened — Apple could not verify “MacFireworks.app” is free of
malware*. Đây là hành vi bình thường của app chưa notarize, không phải app hỏng.

- Mở bằng chuột phải vào `MacFireworks.app` → **Open** → **Open**, hoặc vào
  System Settings → Privacy & Security → **Open Anyway**.
- Hoặc bỏ cờ cách ly trước khi mở:
  `xattr -dr com.apple.quarantine /Applications/MacFireworks.app`
  (với file tải về: `xattr -d com.apple.quarantine ~/Downloads/MacFireworks-*-arm64.dmg`).

Sau đó macOS sẽ hỏi lại Accessibility / Input Monitoring vì chữ ký ad-hoc đổi theo từng
build. Muốn không gặp lại: dùng bản ký Developer ID + notarize, hoặc tự build bằng
`./package.sh` (app tự build không bị gắn cờ cách ly, không bị Gatekeeper chặn).

### Tự kiểm tra bản mới

- Bấm icon ✦ trên menu bar để mở menu: *Settings…*, *Check for updates automatically*
  (tick, mặc định bật), *Check for updates…*, *Quit Mac Fireworks*. Panel settings chỉ
  còn hiệu ứng (skin, dot ở con trỏ, click effect, âm thanh).
- Khi tick *Check for updates automatically*, app hỏi GitHub Releases 8 giây sau khi
  khởi động và tối thiểu 12 giờ một lần (mốc lần cuối lưu trong `NSUserDefaults`).
- Có bản mới → hỏi *Cập nhật ngay*; app tải file `.zip` đúng kiến trúc, thay
  `MacFireworks.app` đang chạy (giữ bản cũ làm backup, lùi lại nếu lỗi) rồi mở lại.
  Nếu không ghi được vào thư mục chứa app, app mở trang tải để cài bằng tay.
- Không thêm thư viện mạng nào: app gọi `curl` có sẵn của macOS.
- Bản tải về được **ký lại** bằng đúng danh tính của app đang chạy trước khi thay
  bundle (`resign_staged` trong `src/update.rs`), nên quyền Accessibility / Input
  Monitoring đã cấp vẫn khớp yêu cầu chữ ký. Máy không có chứng chỉ nào thì bản mới
  vẫn ad-hoc và sẽ phải cấp lại quyền.
- Bản phát hành trên GitHub luôn ký Developer ID + notarize, nên cài tay `.dmg` cũng
  không làm mất quyền.

### Windows / Linux

Mã nguồn hiện chỉ dành cho macOS: cửa sổ overlay dùng AppKit (`cocoa`), bắt chuột bằng
`CGEventTap`, phát tiếng bằng `NSSound`, lưu tuỳ chọn bằng `NSUserDefaults`. Muốn có bản
Windows/Linux cần viết lại phần nền tảng (hook chuột + cửa sổ trong suốt + phát âm
thanh) rồi mới thêm target vào matrix của workflow.
