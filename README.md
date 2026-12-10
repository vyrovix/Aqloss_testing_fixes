## This is not the official repository. Please visit https://github.com/nokarin-dev/Aqloss
Here I test my low-quality ideas of a fork of Aqloss. Changes here are mostly created with AI before being reviewed and edited by me. Don't use this repo unless you have a good reason why; it's designed for testing purposes only.

![Aqloss Banner](assets/banner/github_banner.png)

<div align="center">

[![Release](https://img.shields.io/github/v/release/nokarin-dev/aqloss?style=for-the-badge&color=4F8EF7)](https://github.com/nokarin-dev/aqloss/releases/latest)
[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg?style=for-the-badge)](LICENSE)
[![Flutter](https://img.shields.io/badge/Flutter-3.47-02569B?style=for-the-badge&logo=flutter)](https://flutter.dev)
[![Platform](https://img.shields.io/badge/platform-Linux-02569B?style=for-the-badge)](#download)

[![Total Downloads](https://img.shields.io/github/downloads/nokarin-dev/aqloss/total?style=for-the-badge&logoColor=%3D&color=3471eb)](https://github.com/nokarin-dev/aqloss/releases)
[![Latest Downloads](https://img.shields.io/github/downloads/nokarin-dev/aqloss/latest/total?style=for-the-badge&color=3d47d4)](https://github.com/nokarin-dev/aqloss/releases/latest)
[![Nightly Downloads](https://img.shields.io/github/downloads/nokarin-dev/aqloss/nightly/total?style=for-the-badge&color=3d47d4)](https://github.com/nokarin-dev/aqloss/releases/nightly)

[![Nightly Status](https://img.shields.io/github/actions/workflow/status/nokarin-dev/aqloss/nightly.yml?style=for-the-badge&label=nightly%20build&color=22316e)](https://github.com/nokarin-dev/aqloss/actions/workflows/nightly.yml)
[![Test Status](https://img.shields.io/github/actions/workflow/status/nokarin-dev/aqloss/ci.yml?style=for-the-badge&label=test%20build&color=22316e)](https://github.com/nokarin-dev/aqloss/actions/workflows/ci.yml)

</div>

---

> [!NOTE]
> Linux is the currently supported platform. The Dart UI and Rust audio core remain separated from the Linux host so other desktop and mobile hosts can be restored later.

Linux can use **ALSA Exclusive** mode to send the stream straight to the device (no OS mixer). Volume, EQ, ReplayGain, and the rest of the DSP stay off in that mode - that's the point. Shared mode goes through the mixer. Bit-perfect still needs a DAC/driver that won't resample behind your back.

---

## Screenshot
<div align="center">

| Playing (Default) | Library Detail (Default) | Library Grid (Default)
| --- | --- | --- |
| ![Playing](assets/preview/playing.png) | ![Library_Detail](assets/preview/library_detail.png) | ![Library_Grid](assets/preview/library_grid.png) |

| Playing (M3) | Library Detail (M3) | Library Grid (M3) |
| --- | --- | --- |
| ![Playing-M3](assets/preview/playing-M3.png) | ![Library_Detail-M3](assets/preview/library_detail-M3.png) | ![Library_Grid-M3](assets/preview/library_grid-M3.png) |

</div>

---

## Formats

DSD (`.dsf` / `.dff`) is not supported. Symphonia has no DSD decoder, and I'm not adding a second path for it. AC-3 and E-AC-3 are the exception: Linux packages include a small ffmpeg. A local build uses ffmpeg from PATH. Output is downmixed to stereo.

| Format | Extensions | Notes |
| --- | --- | --- |
| FLAC | `.flac` | lossless, up to 32-bit / 384 kHz |
| WAV / AIFF | `.wav` `.aiff` `.aif` | PCM |
| ALAC | `.m4a` | lossless |
| MP3 | `.mp3` | |
| AAC | `.aac` `.m4a` | |
| AC-3 / E-AC-3 | `.m4a` | bundled ffmpeg, downmixed to stereo |
| Vorbis | `.ogg` | |
| Opus | `.opus` | libopus via Symphonia adapter |
| WavPack | `.wv` | lossless |

---

## Download

GitHub [releases](https://github.com/nokarin-dev/aqloss/releases/latest) (Linux `.deb` / `.rpm` / AppImage / tarball). The existing Flathub listing is not currently built by this fork while its manifest is migrated to the Rust Linux host.

The standalone portable archive also requires the system GTK, audio backend, and Opus runtime libraries.

A rolling [nightly](https://github.com/nokarin-dev/aqloss/releases/tag/nightly) from main has the same Linux packages.

No AUR package yet. They closed new account registration, so I can't upload `aqloss-bin` until that opens again. Use GitHub releases until then.



---

## Build

The root `Cargo.toml` is the single source of truth for Aqloss: its edition, minimum Rust version, dependencies, and build profiles. The only other `Cargo.toml` belongs to the vendored Symphonia FLAC patch under `rust/vendor/`; it is a third-party crate manifest, not another Aqloss package. Rust dependencies are fetched by Cargo; Flutter dependencies are fetched by the build script. Install Flutter stable and Rust 1.89 or newer. The build automatically detects the sibling `../Flutter` SDK in the recommended `Project/VF-Aqloss` + `Project/Flutter` layout; otherwise add `flutter` to `PATH` or set `FLUTTER_ROOT`.

The selected Cargo profile controls both the Rust build and the Flutter build mode:

| Command | Rust profile | Flutter mode | Result |
| --- | --- | --- | --- |
| `cargo run --profile debug` | `debug` | debug | Builds and launches Aqloss |
| `cargo run --profile release` | `release` | release | Builds and launches Aqloss |
| `cargo run --profile fullnative` | `fullnative` | release | Builds and launches Aqloss |
| `cargo build --profile debug` | `debug` | debug | Builds a runnable app directory without launching it |
| `cargo build --profile release` | `release` | release | Builds a runnable app directory without launching it |
| `cargo build --profile fullnative` | `fullnative` | release | Builds a runnable app directory without launching it |

After `cargo build`, launch the executable in the corresponding profile directory, for example `target/fullnative/Aqloss`. The Flutter runtime is staged alongside it: `data/` contains the ICU data and Flutter assets, `lib/` contains the Flutter engine and (for release builds) the AOT app library, and `libaqloss_rust_core.so` is beside the executable. This directory can be copied or used as the application directory; it does not require Flutter to be installed on the machine that runs the built application.

The build script follows custom Cargo profile `inherits` settings when selecting Flutter debug or release mode. To create the conventional bundle directory used by the Linux packaging scripts after a fullnative build, run:

```bash
bash .github/scripts/stage-linux-bundle.sh target/fullnative build/linux/x64/release/bundle
```

For code-generation changes, also install and run `flutter_rust_bridge_codegen` as described in the contributing documentation.

Cargo handles Rust crates, but it cannot bundle the platform's native development libraries. Linux builds still need the GTK 3, audio-backend, Opus, pkg-config, and libclang development packages. On Debian/Ubuntu:

```bash
sudo apt install gcc make libc6-dev libclang-dev pkg-config libgtk-3-dev liblzma-dev \
  libasound2-dev libpipewire-0.3-dev libpulse-dev libopus-dev
```

On Gentoo, install GTK 3, the corresponding native audio libraries, `media-libs/opus`,
GCC, Make, and LLVM/Clang's `libclang` development files (used by Rust PipeWire
bindings). To use PipeWire as the sound server, enable its `sound-server` USE flag first:

```bash
sudo mkdir -p /etc/portage/package.use
echo 'media-video/pipewire sound-server' | sudo tee /etc/portage/package.use/aqloss
sudo emerge --ask media-video/pipewire media-video/wireplumber media-libs/libpulse media-libs/opus
```

WirePlumber manages the PipeWire audio graph. Aqloss uses CPAL's native PipeWire
backend when PipeWire has a usable default output, then PulseAudio, then ALSA. If
using PulseAudio instead, its server (`media-sound/pulseaudio-daemon`) must be running;
`media-libs/libpulse` is only the client library.

---

## Last.fm / ListenBrainz

Both live under Settings → Integrations. Last.fm needs an API account because this repo is public and I don't ship a key - create one at [last.fm/api/account/create](https://www.last.fm/api/account/create) and paste it in settings. ListenBrainz uses your own user token.

Lua/webhook plugins: see [docs/plugin.md](docs/plugin.md).

---

## Translations

Read [translations.md](docs/translations.md).

---

## Support

- International: [Ko-fi](https://ko-fi.com/nokarin), [Buy Me a Coffee](https://www.buymeacoffee.com/nokarin), [Open Collective](https://opencollective.com/nokarin), [thanks.dev](https://thanks.dev/u/gh/nokarin-dev)
- Indonesia: [Trakteer](https://trakteer.id/nokarin), [Tako](https://tako.id/nokarin)

Also in Settings → Support.

---

## License

```
Aqloss
Copyright © 2025-2026 nokarin-dev

This program is free software: you can redistribute it and/or modify
it under the terms of the GNU General Public License as published by
the Free Software Foundation, either version 3 of the License, or
(at your option) any later version.

This program is distributed in the hope that it will be useful,
but WITHOUT ANY WARRANTY; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
GNU General Public License for more details.

You should have received a copy of the GNU General Public License
along with this program. If not, see <https://www.gnu.org/licenses/>.
```
