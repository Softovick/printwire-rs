# MXW01 protocol

**English** · [Русский](ru/protocol-mxw01.md)

This is the wire protocol used by the `mxw01` module. It was verified against
an MXW01 with firmware `1.9.3.1.2`.

## GATT

| UUID | Use |
|---|---|
| `0000af30-…` | advertised service |
| `0000ae30-…` | actual GATT service |
| `0000ae01-…` | control, write without response |
| `0000ae02-…` | notifications |
| `0000ae03-…` | raster data, write without response |

The printer advertises `AF30` but exposes `AE30`. Discovery must accept both.
Scanning with an `AE30` service filter finds nothing.

## Command frame

```text
22 21 | cmd | 00 | len_le(2) | payload | crc8(payload) | tail
```

CRC-8 uses polynomial `0x07`, initial value `0`, no reflection. The check
vector `123456789` gives `F4`. Control commands use `ff` as the tail; print
commands (`A9`, `AD`) and label calibration (`B2`) use `00`.

## Notifications

```text
22 21 | cmd | status | len_le(2) | payload | 00
```

There is one tail byte `0x00`, not a CRC and not a `0xFF` footer. Some
implementations wait for a byte that never arrives.

## Commands

| ID | Direction | Payload | Meaning |
|---|---|---|---|
| `A1` | send | `00` | read status |
| `A1` | receive | status payload | status response |
| `A2` | send | intensity | set head energy, `0..0xC0` |
| `A3` | send | units LE16 | coarse paper feed; zero positions to the next gap |
| `A9` | send | lines LE16, `30`, mode | print request |
| `A9` | receive | `00` | request accepted |
| `AA` | receive | `00 crc crc` | printing finished; CRC-8 of received raster |
| `AB` | send/receive | `00` / percent | battery |
| `AC` | send | `00` | cancel |
| `AD` | send | `00` | raster complete |
| `B0` | send/receive | `00` / type | printer type |
| `B1` | send/receive | `00` / version | firmware version |
| `B2` | send/receive | `00` / `00` | learn label pitch (gap calibration) |

`A3` is not used for continuous feed: one unit is about 1.5 mm (12 rows),
which is coarse and model-dependent. Blank raster rows at 8 dots/mm handle
continuous spacing. For labels, `B2` learns the pitch and `A3` with a zero
payload positions to the next gap.

## Status payload

Frame offsets (payload = frame offset minus 6):

| Payload | Frame | Meaning |
|---:|---:|---|
| 0 | 6 | state: 0 idle, 1 printing, 2 feeding, 3 ejecting |
| 3 | 9 | supply reading; sags under load, not a charge percentage |
| 4 | 10 | head temperature in °C |
| 6 | 12 | error flag: 0 ok, 1/9 no paper, 4 overheat, 8 low battery |
| 9 | 15 | paper: 0 loaded, 7 empty |

An empty roll can leave the error flag at `0` while the printer accepts the
whole image and returns a correct checksum. Check paper first, then the error
flag. Use `AB` for battery percentage.

## Raster and modes

| Mode | Meaning | Row size |
|---|---|---:|
| `00` | 1bpp, normal (used for continuous paper) | 48 bytes |
| `01` | 1bpp, longer paper tail on 1.9.3.1.2 | 48 bytes |
| `02` | 4bpp, 16 gray levels | 192 bytes |
| `03` | 1bpp, gap label (used for label paper) | 48 bytes |

1bpp: bit 0 is the leftmost pixel, set bit is ink.

4bpp: two pixels per byte, the left pixel in the high nibble; `0` is white and
`15` is black. The printer consumes 4bpp data more slowly; the driver uses
15 ms per row and a larger completion timeout.

`A9` payload: `lines_le16, 0x30, mode`. `0x30` is the row width in bytes
(48), not a magic constant.

## Print sequence

```text
A2 intensity
A1 status → check paper, error, temperature
A9 request → wait for A9 00
AE03 rows in 48-byte chunks, ~12 ms/row (1bpp) or ~15 ms/row (4bpp)
AD flush
AA completion → compare payload[1] with crc8(all raster bytes)
```

The data characteristic is written without response, so there is no per-row
acknowledgement. The `AA` checksum is the only end-to-end confirmation. The
driver computes it while sending and refuses to claim success on a mismatch.

## Timing and reliability

- Write chunks of at most 48 bytes.
- 12 ms per 1bpp row is the proven pace; 15 ms for 4bpp.
- Retry a failed write up to three times with backoff.
- Completion timeout: `10 s + 40 ms/row` for 4bpp, `10 s + 15 ms/row` for
  1bpp.
- Head temperature above 45 °C stops a new job.
- Intensity above `0xC0` is refused.

## Hardware behavior

- The printer sleeps after about ten minutes without a connection. Scanning
  does not reset the timer; a connection does.
- Gap labels use the printer's gap sensor. Calibrate with `B2`, wait for its
  reply, then send `A3` with a zero payload; printing uses mode `03`. Without
  gap paper the printer cannot complete calibration.
- Print width is fixed at 384 dots, 8 dots/mm (203 dpi); printable width is
  48 mm.
