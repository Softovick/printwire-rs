# Architecture

**English** · [Русский](ru/architecture.md)

`printwire-rs` is a printer-driver toolkit. The first driver is the `mxw01`
module; the crate and CLI names are independent of the printer model and the
transport.

## Layers

| Layer | Modules | Responsibility |
|---|---|---|
| CLI | `src/main.rs` | subcommands, flags, human-readable output |
| Driver | `mxw01::printer`, `mxw01::device`, `mxw01::protocol`, `mxw01::status` | discovery, BLE connection, commands, status, print jobs |
| Raster | `bitmap`, `paper`, `render` | media layout, text, image scaling, dithering, 1bpp/4bpp packing |
| Transport | `mxw01::device` via `btleplug` | BLE GATT scan/connect/read/write/notify |

The driver currently owns its transport because BLE is the only transport that
exists. When a second transport or printer family is added, do not force it
through the MXW01 module.

## Repository layout

```text
src/mxw01/      MXW01 / FunPrint driver (BLE protocol, status, printing)
src/bitmap.rs   shared packed bitmap
src/paper.rs    media presets and custom Paper
src/render.rs   text, images, dithering, 4bpp quantization
src/main.rs     printwire CLI
docs/           architecture, protocol and printing guide
```

Future drivers should be sibling modules, for example:

```text
src/mxw01/      MXW01 over BLE
src/escpos/     ESC/POS over COM or USB
src/labelife/   another label-printer family
src/transport/  optional shared COM/USB/BLE helpers
```

## Print pipeline

```text
text/image
   ↓ render_text / render_image
Bitmap (384 dots wide, 1bpp or 4bpp)
   ↓ print_bitmap / print_text / print_image
status check → intensity → A9 request → AE03 raster → AD flush → AA checksum
   ↓
paper
```

`Bitmap` is always a full 384-dot row; narrower media are represented by white
margins. Rows are packed differently for each mode:

- 1bpp: 48 bytes/row, bit 0 is the leftmost pixel, set bit is ink.
- 4bpp: 192 bytes/row, two pixels per byte, left pixel in the high nibble,
  `0` white and `15` black.

## Adding a printer family

1. Create a module, for example `src/foo/`.
2. Implement discovery/connection, status, and a print-bitmap equivalent.
3. Reuse `Bitmap` and `Paper` only if the new head is also 384 dots wide.
   A different width needs a new raster type; do not bend `Paper` and silently
   crop.
4. Keep the model-specific wire protocol inside the new module. Shared code
   should contain layout and image processing, not printer quirks.
5. Add an example and tests that do not need hardware. Hardware tests stay
   opt-in.

There is no common `Driver` trait yet. Adding one before the second driver
would guess at the wrong shape; introduce it when the second implementation
shows which methods are genuinely shared.

## Adding a COM/USB transport

A serial or USB transport does not need BLE scanning or notifications. Keep the
transport in its own module and let the printer driver consume a byte stream or
a small command/response interface. The MXW01 notification pump is BLE-specific
and should not be copied into a serial driver.

## Concurrency

`Printer` is **not safe for concurrent print jobs**. Status reads and prints
share one connection and one notification stream; run one job at a time. Use a
`Mutex` or a single owner task if several callers need the printer.

`keep_alive` loops until the task is aborted. Do not start a print while it is
issuing status requests on the same connection.

Notifications are forwarded by one background task to a `tokio::sync::broadcast`
channel. `wait_for` subscribes before sending a command, so a fast reply cannot
be missed.

## Errors

`printwire::Error` distinguishes:

- `NoPaper`, `Overheated`, `LowBattery`: printer state.
- `TooHot`: driver refused to start because of head temperature.
- `Checksum`: the printer acknowledged the job but reported a different raster
  CRC.
- `Timeout`: no matching notification.
- `Refused`: the printer refused a command; the payload is included.

Paper is checked before the error flag. An empty roll can leave the error flag
at zero while the printer still accepts and acknowledges the whole image.
