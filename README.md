# Flanker

A light, fast web browser with Brave-level ad blocking, sleeping tabs and a Liquid Glass look.

- **Windows** (main version): Rust on Microsoft Edge WebView2. Code in `flanker/`, ad blocking in `spike/`.
- **Mac** (test build): Swift on Safari's engine, sharing the same interface (`flanker/ui`). Code in `mac/`.
  Every change builds a fresh `Flanker.dmg` on GitHub; get it from the **mac-test** release.

## Installing the Mac test build

1. Download `Flanker.dmg` from the mac-test release and open it.
2. Drag Flanker into Applications.
3. The first time only: right-click Flanker in Applications and choose **Open**
   (on newer macOS: System Settings, Privacy & Security, **Open Anyway**).
   This is needed because the test build is not notarised by Apple.

## Licence

GPL-3.0. Flanker includes uBlock Origin's scriptlets and filter lists, which are GPL-3.0. See NOTICE.md.
