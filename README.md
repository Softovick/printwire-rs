# printwire-rs

**English** · [Русский](README.ru.md)

Rust toolkit for printer drivers. The first driver is for **MXW01 / FunPrint** mini Bluetooth thermal printers (also
sold as C9, X1, X2, C17 and other V5X-family rebrands).

That printer has **no serial port and no OS driver**: it exposes a BLE GATT
service. This crate talks to it directly and provides autodiscovery, status,
battery, firmware version, reliable checksum-verified printing, UTF-8 text,
images with dithering, 16-level grayscale and label layouts.

[![CI](https://github.com/softovick/printwire-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/softovick/printwire-rs/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

## Hardware

<p align="center">
  <img src="assets/mxw01-en.svg" alt="Stylized MXW01 BLE thermal printer" width="640">
</p>

The tested unit is an **MXW01 / FunPrint** BLE thermal printer. These are
unbranded rebrands, so there is no single manufacturer page. The unit used for
testing was bought from [this Ozon listing](https://www.ozon.ru/product/mini-printer-5086709327-termotransfernyy-monohromnyy-5538669832/)
(Russian marketplace). The illustration is generic, not a vendor photo.

## Documentation

- [Architecture and adding drivers/transports](docs/architecture.md)
- [MXW01 wire protocol](docs/protocol-mxw01.md)
- [Printing guide: text, images, paper, labels](docs/printing.md)
- API reference: `cargo doc --no-deps --open`

## Repository layout

```text
src/mxw01/      first driver: MXW01 / FunPrint over BLE
src/bitmap.rs   shared packed bitmap
src/paper.rs    media presets and custom Paper
src/render.rs   text, images, dithering, 4bpp quantization
src/main.rs     printwire CLI
docs/           architecture, protocol and printing guide
```

Future printer models and COM/USB transports are added as sibling modules; the
crate and CLI names do not change.

## Features

- Autodiscovery by name, MAC address, advertised `AF30` service or known
  MXW01-family names.
- Status: state, supply, head temperature, error code, paper presence.
- Battery percentage (`AB`, separate from the sagging status supply value).
- Firmware version and printer type.
- Print intensity (capped at `0xC0`), cancel, feed, keepalive.
- Print completion is verified against the CRC-8 echoed in the `AA`
  notification.
- UTF-8 text with an embedded Go font (Latin, Greek, Cyrillic), wrapping,
  alignment, synthetic bold and label-aware vertical centering.
- PNG, JPEG and GIF images, fit/crop/stretch, rotation, inversion, threshold,
  Floyd–Steinberg or Atkinson dithering, optional 4bpp 16-level grayscale.
- Continuous-roll and die-cut label presets, including narrower 40/30 mm
  media.

Tested on an MXW01 with firmware `1.9.3.1.2`.

## Install

```toml
[dependencies]
printwire = "0.1"
```

or from this repository:

```bash
cargo add --git https://github.com/softovick/printwire-rs
```

Requires Rust 1.80+. On Linux, BlueZ build dependencies are needed:
`sudo apt install libdbus-1-dev pkg-config`.

## Quick start

```rust
use std::time::Duration;

use printwire::{Job, Printer, TextOptions, ROLL_58};

#[tokio::main]
async fn main() -> printwire::Result<()> {
    let printer = Printer::open(None, Duration::from_secs(20)).await?;

    let status = printer.status().await?;
    println!("{}, {} C, paper={}", status.state, status.temperature, status.paper);
    if let Some(err) = status.error() {
        return Err(err);
    }

    printer
        .print_text(
            "Hello from Rust!\nПривет, MXW01!",
            &TextOptions {
                size_pt: 14.0,
                align: printwire::TextAlign::Center,
                ..TextOptions::default()
            },
            Job::new(ROLL_58),
        )
        .await?;

    printer.close().await?;
    Ok(())
}
```

### Images

```rust
use printwire::{Dither, Fit, ImageOptions, Job, ROLL_58};

let opt = ImageOptions {
    dither: Dither::FloydSteinberg,
    fit: Fit::Contain,
    ..ImageOptions::default()
};
printer
    .print_image_file(std::path::Path::new("photo.png"), &opt, Job::new(ROLL_58))
    .await?;
```

Use `ImageOptions { gray: true, .. }` for the printer's native 16-level 4bpp
mode. `Dither::None` with `threshold` is better for logos and QR codes.

### Labels

```rust
use printwire::{Job, TextOptions, LABEL_50X30};

let paper = LABEL_50X30;
let job = Job::new(paper);
printer
    .print_labels(3, job, |i| {
        printwire::render_text(
            &format!("Label {}", i + 1),
            &TextOptions {
                size_pt: 12.0,
                align: printwire::TextAlign::Center,
                ..TextOptions::default()
            },
            paper,
        )
    })
    .await?;
```

Labels are positional: the printer has **no gap sensor**. Align the first
label under the head before printing; subsequent labels are spaced by the
preset's `gap` rows. For a single label use `print_label`.

## CLI

```bash
cargo install --path .
# or: cargo run --release -- ...

printwire scan
printwire status
printwire battery
printwire version
printwire text --paper label50x30 --size 12 --align center "Привет!"
printwire image --paper roll58 --dither floyd photo.png
printwire image --gray --fit cover poster.jpg
printwire feed --mm 20
printwire keepalive --interval 300
```

Common flags: `--addr` (name or MAC) and `--timeout` (scan timeout in seconds).
Run `printwire --help` for the full list.

## Paper presets

| Preset | Media | Printable width | Label height | Gap |
|---|---|---:|---:|---:|
| `ROLL_58` | 58 mm continuous | 384 dots (48 mm) | — | — |
| `ROLL_50` | 50 mm continuous | 384 dots (48 mm) | — | — |
| `ROLL_40` | 40 mm continuous | 320 dots | — | — |
| `ROLL_30` | 30 mm continuous | 240 dots | — | — |
| `LABEL_50X30` | 50 × 30 mm labels | 384 dots | 240 | 16 |
| `LABEL_40X30` | 40 × 30 mm labels | 320 dots | 240 | 16 |
| `LABEL_30X20` | 30 × 20 mm labels | 240 dots | 160 | 16 |

The head is fixed at 384 dots (8 dots/mm, 203 dpi). Narrower media are rendered
centered with white margins. Custom media can be described with `Paper`.

## Protocol

| Item | Value |
|---|---|
| Advertised service | `AF30` |
| GATT service | `AE30` |
| Control | `AE01`, write without response |
| Notifications | `AE02`, notify |
| Image data | `AE03`, write without response |
| Frame | `22 21 cmd 00 len_le payload crc8 ff` |
| CRC | poly `0x07`, init `0`, no reflection |
| Raster | 1bpp 48 bytes/row, LSB first; 4bpp 192 bytes/row, high nibble first |
| Resolution | 8 dots/mm |

Printing sequence: `A9` request (lines, `0x30`, mode) → raster on
`AE03` → `AD` flush → `AA` completion. Mode `0x00` is the normal 1bpp mode
(used here), `0x01` leaves a longer paper tail on firmware `1.9.3.1.2`, `0x02`
is 4bpp grayscale, and `0x03` is gap-label mode. Run `printwire calibrate` once
on gap paper: it sends `B2` to learn the
pitch, then `A3` to position to the first gap. The `AA` payload is
`00 <crc8(raster)> <crc8(raster)>`; the driver compares it to what it sent.

The status frame is indexed on the frame, not the payload: state `[6]`, supply
`[9]`, temperature `[10]`, error flag `[12]`, paper `[15]` (payload indices
`0,3,4,6,9`). An empty roll can leave the error flag at zero while the printer
accepts and acknowledges the whole image, so paper is checked first.

## Hardware notes

- Close **FunPrint** on the phone first; the printer accepts one connection and
  is invisible while the phone is connected.
- Do not pair or add it as an OS printer. There is no COM port; connect through
  BLE as this crate does.
- The printer sleeps after about ten minutes **without a connection**. Scanning
  does not wake it; only the button does. `keep_alive` resets the timer.
- The status supply value is not a charge percentage; it sags under load. Use
  `battery()` for `AB`.
- Intensity above `0xC0` is refused to protect the head. The driver also stops
  at 45 °C.
- Feeding is implemented as blank raster rows (8 dots/mm), which is exact and
  avoids the printer's coarse `A3` feed unit.

## Development

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Unit tests cover framing, CRC, status parsing, bitmap packing, UTF-8/Cyrillic
text layout, dithering, 4bpp packing and paper presets. Hardware integration
tests are intentionally not part of CI because they consume paper.

## License

MIT. The embedded Go Regular font is copyright (c) 2016 Bigelow & Holmes Inc.
and distributed under its own BSD-style license; see
`assets/LICENSE-Go-Font.txt`.
