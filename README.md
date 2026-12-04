# SecondScreen

An independent Windows host and embedded tablet/browser viewer. Rust, native desktop controls, one portable host EXE, no account or cloud relay. GPLv3-licensed; not affiliated with Duet.

Version 0.4.4 remembers the main window's position and size and applies the selected appearance to the Windows title bar. See [what changed in v0.4.4](release/notes/0.4.4.md).

The experimental virtual-display backend and driver sources remain available. Default builds remain mirroring/synthetic-only. The opt-in backend creates a genuine IddCx monitor after tablet approval and streams that target's surfaces; Windows desktop arrangement stays under your control. The complete driver could not be built here because WDK is absent, so real desktop extension is not yet verified. See [driver build/status](driver/README.md) and [validation](docs/DRIVER_VALIDATION.md).

## What is implemented

- Windows primary-monitor capture through GDI, aspect-preserving scaling, JPEG encoding and authenticated HTTP frame delivery. A moving synthetic source exercises the same encoder and transport without reading the screen.
- Optional IddCx/UMDF source with monitor arrival/departure, owner-file IOCTLs, two-slot D3D11 readback, bounded BGRA frames and a reader watchdog. No driver installation, signing, registration or topology changes are performed by the host/build scripts.
- Embedded responsive viewer with a pairing form, host approval, connection state, full screen, resolution indicator and disconnect. No browser installation, external scripts, fonts or CDN.
- One viewer per host, a random 10-character pairing code, five pairing attempts per minute globally, a 256-bit session token bound to the viewer IP, a fixed approval deadline and idle expiry.
- A focused Connect screen with display choice, picture presets and pairing steps. Exact resolution, JPEG quality, port and 5–20 FPS controls are under Picture & network details. Closing the host stops sharing; no hidden tray sharing is introduced.
- Updates settings with the installed version, manual **Check for updates**, a persistent startup-check opt-out and **Download and install** with progress, digest checking, replacement helper and restart.

**Network limitation:** the viewer uses unencrypted HTTP. Pairing prevents casual unauthorized viewing, but does not protect frames or credentials from network observers or an active attacker. Use a trusted private LAN only. There is no TLS, internet relay, USB transport, remote input or unattended sharing. Do not port-forward this service. The host requires acknowledgment of this limitation before starting.

## Build

Windows x64 is the supported packaging target. Use Rust 1.95 or newer with the MSVC toolchain and the Visual C++ build tools. Node 22+ is used only for the viewer tests; it is not needed by the installed application.

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets -j 2 -- -D warnings
cargo test --locked -j 2
node --test tests/viewer.test.cjs
./scripts/package.ps1 -Offline
```

Omit `-Offline` on a clean development computer that needs dependencies. Cargo uses two jobs and a repository-local `target` directory. Packaging links the MSVC runtime statically and produces `dist/SecondScreen-v0.4.4.exe` and `dist/SHA256SUMS`. Ship the license notices alongside the EXE. To build the experimental selector, use `./scripts/package.ps1 -Offline -VirtualDisplay`. The display driver has a separate build.

`./scripts/generate-notices.ps1 -Offline` regenerates the locked Windows dependency inventory and available code/font license texts. The inventory explicitly marks upstream archives missing standalone code-license texts. Resolve those notices and review font attribution before public distribution; this local build is not a publication-ready release.

## Use after manual validation

1. Launch the packaged EXE. Sharing starts off; startup update checking runs in the background unless disabled in **Settings → Updates**.
2. In **Connect**, select **Test connection** first. Enter the computer's RFC1918 private LAN IPv4 address. The default `127.0.0.1` is local to the host and cannot be opened on a tablet. IPv6, hostnames and wildcard binding are not supported.
3. Choose a picture preset; detailed controls are optional. Acknowledge the HTTP limitation and click **Start sharing**. Firewall access, if needed, must be configured by the user; the application does not alter firewall rules.
4. On a tablet on the same trusted network, open the exact `http://IP:PORT` address shown. Enter the code within five minutes. Check the requesting IP on the host and click **Approve viewer and start capture**.
5. For mirroring, stop, choose **Mirror monitor**, start again and pair again. Only approval starts capture. Dimensions are limits, not a physical display mode change; aspect ratio is retained without upscaling.
6. Use **Disconnect** in either application to revoke access, or **Stop sharing** to close the listener. The last frame is cleared on disconnect. An abandoned viewer expires after 15 seconds without authenticated requests; a pending request has a 60-second maximum approval window.

Open **Settings** to choose **Language** (English, Русский, Français, Deutsch, Español, Italiano) and **Appearance → Light / Dark**. Changes apply immediately and save automatically. The tablet viewer has matching language and appearance selectors above its pairing form; its choices are saved in that browser independently of the host. English and Dark remain the defaults for existing installations. No restart or re-pairing is required when changing either preference.

The startup animation shows a steel monitor and tablet: a window glides from the monitor to the tablet, whose screen comes on as the desktop extends across both, and the app opens from the tablet's screen. Click, tap or press a key to go straight to the app. **Show splash screen on launch** in **Settings** applies both when starting SecondScreen and when relaunching it from a shortcut or its EXE to reopen a minimized window. An already visible window is focused without replaying the animation. Clearing the setting or turning off animations in Windows opens the app immediately. SecondScreen saves its splash preference separately from the startup update setting.

SecondScreen remembers the main window's last normal position and size when it closes. It fits the restored window into the available work area after display or scaling changes. Settings is a tab in the main window and shares its placement.

Connection settings are saved by **Save settings** and immediately when changing the startup-update toggle. Storage: `%LOCALAPPDATA%/SecondScreen/settings.json`. Tokens and pairing codes are never persisted. Stream changes apply on the next start. A browser reload requires pairing again.

## Updates and distribution status

The canonical repository is [siarheisinelnikau/second-screen](https://github.com/siarheisinelnikau/second-screen). A missing repository/release, network error or rate limit is shown as an unavailable check, not as an up-to-date installation. Startup failures remain on the Updates page without a dialog.

Only stable semantic versions and the official Windows x64 asset `SecondScreen-vVERSION.exe` are accepted. A matching SHA-256 checksum entry or valid GitHub asset digest is required, HTTPS redirects stay HTTPS, file size is bounded and the PE architecture is checked. Installation is always initiated by the user. Keep the portable EXE in a writable folder: the application will not elevate. The helper waits for a verified parent process to exit before replacing it, keeps a recovery backup, attempts rollback if replacement/relaunch fails and leaves settings untouched. The installed filename is preserved. See [update design and recovery](docs/ARCHITECTURE.md#portable-updates).

## Extended display status

The `virtual-display` feature implements `ExtendedDisplayProvider` with real device IOCTLs and an independent Windows display source. Its corresponding driver code, INF and WDK project are in [driver](driver/README.md). It reports one monitor only after approval, and removes it on disconnect, file cleanup, power-down or reader timeout. The user chooses Extend in Windows during future device testing; the app never rearranges displays automatically. The [protocol guide](docs/VIRTUAL_DISPLAY.md) and [driver validation record](docs/DRIVER_VALIDATION.md) document what is implemented and what remains untested. A missing driver produces an error, with no mirroring fallback.

## Screenshots

The Settings captures show the Windows host using isolated profiles at 100% scale. Run `./scripts/render-previews.ps1` to render interface previews through the shared CPU rasterizer.

![The SecondScreen startup animation: a window has landed on the tablet, whose screen now extends the desktop](docs/screenshots/startup.png)

![Connect screen in dark mode with the optional virtual-display build](docs/screenshots/connect.png)

![Settings in Dark appearance with language, startup screen and update controls](docs/screenshots/updates.png)

![Settings in Light appearance](docs/screenshots/settings-light.png)

## Verification

For v0.3.0, formatting and strict Clippy passed for the default and `virtual-display` configurations. Default Rust tests passed (13 library and 2 host tests); the feature-enabled all-target suite passed (16 library and 2 host tests). Two socket-binding tests remained deliberately ignored. The synthetic C++ driver-core tests and explicit Rust mailbox-decoding fixture also passed. All 5 viewer tests passed, including immediate preference changes, browser persistence, catalog coverage and the existing approval/revocation checks. Catalog tests cover all 138 messages in six languages, parameter preservation and legacy settings migration. A headless egui regression confirms that explicit Light/Dark choices retain their custom palette through opposite Windows theme inputs and repeated mode changes. No native application, browser, LAN listener, real capture source, driver or updater was launched for these checks.

The v0.3.0 portable default build passed optimized compilation and static package inspection: Windows x64 GUI subsystem, statically linked MSVC runtime, versioned executable and matching SHA-256 checksum. All embedded icon variants from 16 to 256 pixels loaded successfully through the Windows resource API without executing the application; the 32-pixel resource was visually inspected. These package checks do not certify native-window/taskbar integration, translated layout, device behavior or settled visible/minimized performance.

The synthetic tests cover pairing/approval, token revocation, expiry, request bounds, cross-origin/Host rejection, JPEG encode/decode, the complete in-memory HTTP route and persistent update opt-out. Node tests exercise the viewer's approval gate, Authorization header and frame cleanup with an artificial DOM. A separate loopback TCP integration test is opt-in because this development sandbox denied loopback connections:

```powershell
cargo test --locked --lib loopback_synthetic_transport -- --ignored --nocapture
```

That command uses loopback and synthetic pixels. See [mirroring validation](docs/VALIDATION.md), [driver validation](docs/DRIVER_VALIDATION.md), [architecture](docs/ARCHITECTURE.md), and [third-party notices](THIRD_PARTY_NOTICES.md).

The v0.2.0 experimental host package built successfully (8,135,168 bytes). `python scripts/inspect_pe.py dist/SecondScreen-v0.2.0.exe` passed x64 GUI PE/import/digest checks without executing it. Python is an optional development tool. The driver tests separately compile the SDK readback module and verify the actual C++ mailbox output with Rust; this does not replace a complete WDK build/device check.


## Shared updates and CPU host audit

Build this repository beside `rust-auto-updator`: the core is a local path dependency at `../rust-auto-updator/crates/rust-auto-updator`. CI/package environments must provision both siblings; the shared core has not been published to a registry by this change. The host retains its persisted startup opt-out, manual check and explicit Download and install action. Network selection, verification, progress, staging, replacement, rollback and cleanup now use that core. Packages keep `SecondScreen-vVERSION.exe` and `SHA256SUMS`; earlier GitHub digest-only metadata remains supported.

The control window uses egui software rasterization and softbuffer's Win32 GDI path. It creates no OpenGL or DirectX context. The experimental virtual-display driver uses D3D independently for its required capture surfaces. The host sleeps without a repaint deadline, reuses its bitmap for unchanged expose events and suppresses layout/raster/present while minimized. Background pairing and host commands still run. Closing the host stops sharing; there is no tray mode or tray icon to configure.

After packaging, `./scripts/inspect-icons.ps1` renders the embedded 16–256 pixel icons directly from the EXE resources. Set `SECOND_SCREEN_RENDER_METRICS` to write aggregate logic, layout, raster and present counts on normal exit. For a bounded test on Windows, run the packaged executable with `--diagnose-render <isolated-profile-directory> <report.json>`. It opens the host without a startup update check, samples visible idle, resize, minimized and restored states, writes the counters and exits. Set `SECOND_SCREEN_DIAGNOSTIC_ACTIVATE` to `minimized` or `hidden` to trigger an ordinary second process from that state and then once more while the window is visible.
