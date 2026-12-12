# Copia

A clipboard history for the macOS menu bar that stays locked until you unlock it with Touch ID or your Mac password. Everything you copy is kept, encrypted on disk, and one shortcut brings it back.

<img src="design/screenshot.png" width="460" alt="Copia's history panel">

## What it does

- Keeps text, links, images and files you copy, newest first.
- Search as you type. Every word you type has to match, so "invoice pdf" finds `Invoice-2026-11.pdf`.
- Shift-Command-V opens the panel from any app. Arrow keys pick an item, Enter pastes it into the app you were in.
- To change the shortcut, click it at the top of the panel and press the new one. It needs Command, Control or Option. Escape cancels. If another app has already registered that combination as a global shortcut, Copia says so and keeps the old one. It can't see shortcuts that an app only handles while it's in front, so the new shortcut takes over from those.
- Pin items with Command-P so they never fall off the end of the history. Tab switches between all items and pinned ones.
- Locked by default. Opening the panel asks for Touch ID, or your Mac password if Touch ID isn't available.
- Locks again after you've been idle for a while (1, 5, 15, 30 or 60 minutes, set in the footer), when the Mac sleeps, and when the screen locks.
- Never saves what password managers mark as secret. Items flagged `org.nspasteboard.ConcealedType` or `org.nspasteboard.TransientType` are skipped.
- Lives in the menu bar only, with an optional "Open at login" switch.

## Install

Download `Copia-0.1.0.zip` from the [latest release](https://github.com/mrguamos/copia/releases/latest), unzip it and move Copia to Applications. It needs macOS 13 or later on Apple Silicon.

The app isn't notarized by Apple yet, so the first launch takes a detour:

1. Double-click Copia. macOS refuses to open it.
2. Open System Settings > Privacy & Security, scroll down, and click "Open Anyway" next to the message about Copia.
3. Confirm. Copia appears in the menu bar.

After that it opens like any other app.

The first time you press Enter on an item, macOS asks you to allow Copia in System Settings > Privacy & Security > Accessibility. Copia needs that to send Command-V to the app you were in. Until you allow it, Enter only copies the item and you paste it yourself.

## Build from source

You need macOS 13 or later, Xcode (for the macOS SDK and the Metal compiler) and Rust.

```sh
git clone https://github.com/mrguamos/copia.git
cd copia
./bundle.sh
```

`bundle.sh` builds a release binary, wraps it in `Copia.app`, signs it and copies it to `/Applications`.

### Keeping permissions across rebuilds

By default the app is signed ad hoc, and macOS treats every rebuild as a new app. It then asks for Accessibility again, and the Keychain asks whether Copia may read its own key. To avoid that, sign with a certificate of your own:

1. In Keychain Access, open Certificate Assistant > Create a Certificate. Pick any name and set Certificate Type to "Code Signing".
2. Put that name in a file called `.sign-identity` in the repo (it's gitignored), or export it as `COPIA_SIGN_IDENTITY`.

## How it works

Copia checks the clipboard's change counter a few times a second and saves each new item to `~/Library/Application Support/Copia/items`. Each item is its own file, encrypted with XChaCha20-Poly1305 under a random 256-bit key. The key is created on first launch and kept in your login Keychain as "Copia history key". Images are stored as two files: a small preview that loads when you unlock, and the full picture that's only read when you paste it.

Copia keeps recording while it's locked, since that's when most copying happens. New items go straight to disk encrypted. Locking clears the decrypted history from memory and the panel shows nothing but the unlock button.

Being locked protects your history from someone using your unlocked Mac. It doesn't protect against software running as you: any app you run could ask the Keychain for the key, the same way it could read your clipboard directly.

History holds the last 500 unpinned items. Pinned items don't count toward that and are never removed. Copying something that's already in the history moves it back to the top.

Pasting writes the item back to the clipboard, returns focus to the app you came from and sends Command-V. Copia has no network code.

The Apple framework code (clipboard, Touch ID, Keychain, the shortcut) is Objective-C in `shim/`. The UI is Rust with [GPUI](https://www.gpui.rs) in `src/`.

## Limitations

- Rich text is saved as plain text.
- Images bigger than 50 MB aren't saved.
- Only tested on Apple Silicon.

## Development

```sh
cargo test --lib
cargo run --example screenshot -- design/screenshot.png
```

The tests cover encryption round trips and how duplicates and pins are merged. The screenshot example renders the panel offscreen with sample data (pass `locked` as a second argument for the locked view). `examples/icon.rs` and `design/make_icon.py` regenerate the app icon.

## License

MIT. The icons in `assets/icons` are from [Lucide](https://lucide.dev), under the ISC license in `assets/LICENSE-LUCIDE`.
