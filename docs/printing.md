# Printing guide

**English** · [Русский](ru/printing.md)

## Text

```rust
let bm = printwire::render_text(
    "Привет, MXW01!\nHello",
    &printwire::TextOptions {
        size_pt: 12.0,
        align: printwire::TextAlign::Center,
        ..printwire::TextOptions::default()
    },
    printwire::ROLL_58,
)?;
```

Options:

- `size_pt` — points at 203 dpi; zero selects 12.
- `bold` — synthetic bold, does not require another font.
- `align` — `TextAlign::{Left, Center, Right}`.
- `line_spacing` — multiplier, zero selects 1.2.
- `margin` — dots, default 8.
- `threshold` — antialiasing cutoff, default 128.

The embedded Go font covers Latin, Greek and Cyrillic. Text is wrapped at word
boundaries; overlong words are split by character. Explicit `\n` starts a new
line.

For a label, the resulting bitmap is exactly one label tall and the text block
is centered vertically. For continuous paper, the bitmap contains margins;
`print_text` appends the configured feed.

## Images

```rust
let opt = printwire::ImageOptions {
    dither: printwire::Dither::FloydSteinberg,
    fit: printwire::Fit::Contain,
    ..printwire::ImageOptions::default()
};
printer
    .print_image_file(std::path::Path::new("photo.png"), &opt, printwire::Job::new(printwire::ROLL_58))
    .await?;
```

- Input: PNG, JPEG or GIF.
- `dither`: `FloydSteinberg` (default), `Atkinson`, `None`.
- `fit`: `Contain` (default), `Cover`, `Stretch`.
- `rotate`: clockwise `0`, `90`, `180`, `270`.
- `invert`: swap black and white.
- `gray`: use the printer's 4bpp 16-level mode instead of 1bpp dithering.
- `margin`: dots inside the printable area.

For logos and QR codes use `Dither::None` with a fixed threshold; for photos use
Floyd–Steinberg or the native gray mode. `Cover` crops the center; `Contain`
keeps the whole image; `Stretch` does not preserve aspect ratio.

### Pre-rendered labels and QR codes

If the image is already the final label bitmap, use `Fit::Exact`:

```rust
let opt = printwire::ImageOptions {
    fit: printwire::Fit::Exact,
    dither: printwire::Dither::None,
    ..printwire::ImageOptions::default()
};
printer
    .print_image_file(
        std::path::Path::new("label.png"),
        &opt,
        printwire::Job::new(printwire::LABEL_50X30),
    )
    .await?;
```

CLI:

```powershell
printwire image --paper label50x30 --fit none --dither none label.png
printwire image --paper label50x30 --fit none --dither none --copies 3 label.png
```

`Fit::Exact` does no resampling and adds no margins. The image must be at most
384 dots wide and, for a label, at most one label tall. Narrower images are
centered; shorter label images are centered vertically. The label gap is added
by `print_label`/`print_image`, so do not include it in the source image.

### Exact canvas sizes

At 8 dots/mm, the canvas for a pre-rendered image is:

| Paper | Canvas, px | Notes |
|---|---:|---|
| `LABEL_50X30` | 384 × 240 | 48 mm printable × 30 mm; do not add the 2 mm gap |
| `LABEL_40X30` | 320 × 240 | 40 mm × 30 mm |
| `LABEL_30X20` | 240 × 160 | 30 mm × 20 mm |
| `ROLL_58` / `ROLL_50` | ≤384 × any | height is free; `Job.feed` adds paper after the image |
| `ROLL_40` | ≤320 × any | narrower head area, centered |
| `ROLL_30` | ≤240 × any | narrower head area, centered |

`LABEL_50X30` is a 50 mm-wide label, but the head prints 384 dots = 48 mm;
the remaining width is outside the head. Compose the image at 384 × 240, not
400 × 240. An image wider than the printable width is an error in exact mode,
not an implicit crop.

Generate QR codes at their final pixel size with quiet zones and pure
black/white pixels. Any resampling ruins module widths; do not use `Contain`
or `Stretch` for QR.

## Paper presets

| Preset | Media | Printable width | Label height | Gap | Exact canvas |
|---|---|---:|---:|---:|---|
| `ROLL_58` | 58 mm roll | 384 | — | — | ≤384 × any |
| `ROLL_50` | 50 mm roll | 384 | — | — | ≤384 × any |
| `ROLL_40` | 40 mm roll | 320 | — | — | ≤320 × any |
| `ROLL_30` | 30 mm roll | 240 | — | — | ≤240 × any |
| `LABEL_50X30` | 50×30 mm | 384 | 240 | 16 | 384 × 240 |
| `LABEL_40X30` | 40×30 mm | 320 | 240 | 16 | 320 × 240 |
| `LABEL_30X20` | 30×20 mm | 240 | 160 | 16 | 240 × 160 |

The head is fixed at 384 dots. Narrower media are centered with white margins;
do not scale the whole page to 384 dots.

Custom media:

```rust
let paper = printwire::Paper {
    name: "label60x40",
    width_mm: 60.0,
    printable_width: 384,
    label_height: 320, // 40 mm × 8 dots/mm
    gap: 16,           // 2 mm
};
assert_eq!(paper.printable(), 384);
```

`Paper::printable()` clamps to the 384-dot head.

## Labels

```rust
let paper = printwire::LABEL_50X30;
printer
    .print_labels(3, printwire::Job::new(paper), |i| {
        printwire::render_text(
            &format!("Label {}", i + 1),
            &printwire::TextOptions {
                size_pt: 12.0,
                align: printwire::TextAlign::Center,
                ..printwire::TextOptions::default()
            },
            paper,
        )
    })
    .await?;
```

There is **no gap sensor**. Align the first label under the head before
printing; the driver emits `label_height + gap` rows per label. The gap is
appended after every label, including the last, so the next label starts at the
head.

`print_label` handles one label; `print_labels` renders and prints a batch.
`print_bitmap` with label paper routes to the same path.

## Job settings

```rust
let mut job = printwire::Job::new(printwire::ROLL_58);
job.intensity = 0x5D;
job.feed = 80;
job.pacing = Some(std::time::Duration::from_millis(12));
job.max_temperature = 45;
```

- `feed`: extra dots after continuous printing; `0` selects 80, negative
  disables it. Ignored for labels.
- `pacing`: per-row delay; `None` selects 12 ms (1bpp) or 15 ms (4bpp).
- `max_temperature`: refuse to start above this head temperature.

`feed(mm)` prints blank rows to advance paper by an exact number of
millimetres.

## Failure behavior

- No paper, error flag, or hot head: refused before any raster is sent.
- Transfer write failure: retried, then cancelled; no false success.
- `AA` checksum mismatch: `Error::Checksum`; the paper may contain a truncated
  or corrupted job.
- `AD` without `AA`: timeout; the printer may still be printing. Do not
  immediately resend.
