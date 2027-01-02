# Android test app

A small app that shows the real chat screens of `src/messaging/ui` on a phone, with the pretended people of
the desktop app, and a screen with text in twelve scripts and an empty field for each. It has no network, no
keys and saves nothing. People install it on real phones to check Rune: keyboards, TalkBack, battery and size.

## Build

Needs the Android SDK (`ANDROID_HOME`) with build-tools and a platform, the NDK, a JDK and `kotlinc`, and
the Rust target of the phone, for example `rustup target add aarch64-linux-android`.

```sh
cargo xtask android build arm64-v8a release   # target/android/alkanet-devices-release-arm64-v8a.apk
cargo xtask android build x86_64 debug        # for an emulator, can be inspected
cargo xtask android check target/android/alkanet-devices-release-arm64-v8a.apk release
cargo xtask android features                  # the Rune features that a phone gets
```

`cargo xtask android build` installs Rune's build tool from the commit in the root `Cargo.toml` into
`target/android/tool`, and uses the Kotlin host of the same commit, without its video player, which downloads
over HTTP. A release build is minified, has no symbol table, and is checked: no permission, not debuggable, no network classes, no
inspection socket and no developer tools, at most 40 MB. The first build takes many minutes and several GB in
`target/android`; delete that folder afterwards on a shared machine.

## Install and run

```sh
adb install -r target/android/alkanet-devices-release-arm64-v8a.apk
adb shell am start -n alkanet.devices/dev.rune.RuneActivity
```

The chats open on top. Back closes the open chat, then the chats, and shows the text samples.

A debug build listens for the inspector on `localabstract:rune-inspect`. Reach it over USB:

```sh
adb forward tcp:9222 localabstract:rune-inspect
```

A release build never opens that socket, even when the launch asks for it with
`--es dev.rune.INSPECT_SOCKET localabstract:rune-inspect`.

## What CI checks

`.github/workflows/android.yml` builds release APKs for `arm64-v8a`, `armeabi-v7a` and `x86_64`, and a debug
APK for `x86_64`, and checks them. `emulator.py` then starts the app on Android 8.0 (API 26) and Android 14
(API 34) emulators: the chat list has TalkBack labels, text typed with `adb shell input text` arrives in the
composer, the debug build answers on the inspection socket and the release build does not. It takes the
screenshots of the chat list, a conversation and the samples, light and dark.

## What the emulator checks do not cover

1. Real keyboards: Gboard, Samsung Keyboard, SwiftKey, composition of Korean, Japanese and Chinese, and
   suggestions. `adb shell input text` types plain ASCII, one word: on Android 14 with the on-screen
   keyboard open, a space typed this way loses the rest of the text, so the check types no space.
2. TalkBack by ear: whether the labels make sense when read aloud, and the order in which they are read.
3. Battery, memory, start time and dropped frames on a real phone.
4. Fonts and drawing on a real graphics driver. The emulator draws in software.
5. The chat screens always use the dark theme. Only the samples follow the system.
6. Screen sizes other than one phone. The emulators use a 411 dp wide phone screen (Pixel 6), where the
   chat screens show one screen at a time. Small phones, tablets and folding phones are not checked.
