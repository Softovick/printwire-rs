# printwire-rs

**English:** [README.md](README.md) · **Русский**

Rust-набор для драйверов принтеров. Первый драйвер — для мини-принтера
**MXW01 / FunPrint** (BLE-термопечать; также продаётся как C9, X1, X2, C17 и
другие клоны семейства V5X).

У этого принтера **нет COM-порта и системного драйвера**: он доступен только
как BLE GATT. Крейт `printwire` работает с ним напрямую: автопоиск, статус,
батарея, версия прошивки, печать с проверкой контрольной суммы, UTF-8-текст,
изображения с дизерингом, 16-уровневый серый и раскладка этикеток.

[![CI](https://github.com/softovick/printwire-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/softovick/printwire-rs/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

## Принтер

<p align="center">
  <img src="assets/mxw01-ru.svg" alt="Стилизованный MXW01 BLE-термопринтер" width="640">
</p>

Проверенный экземпляр — **MXW01 / FunPrint** с BLE. Это клоны без единого
производителя и официальной страницы; экземпляр для тестов куплен по
[этому объявлению на Ozon](https://www.ozon.ru/product/mini-printer-5086709327-termotransfernyy-monohromnyy-5538669832/).
Иллюстрация обезличенная, не фото продавца.

## Документация

- [Архитектура и добавление драйверов/транспортов](docs/ru/architecture.md)
- [Протокол MXW01](docs/ru/protocol-mxw01.md)
- [Руководство по печати: текст, изображения, бумага, этикетки](docs/ru/printing.md)
- Справка API: `cargo doc --no-deps --open`

## Структура репозитория

```text
src/mxw01/      первый драйвер: MXW01 / FunPrint по BLE
src/bitmap.rs   общий упакованный битмап
src/paper.rs    пресеты носителей и свой Paper
src/render.rs   текст, изображения, дизеринг, квантование 4bpp
src/main.rs     CLI printwire
docs/           архитектура, протокол и руководство по печати
```

Будущие модели принтеров и транспорты COM/USB добавляются соседними модулями;
имя крейта и CLI при этом не меняется.

## Возможности

- Автопоиск по имени, MAC-адресу, рекламируемому сервису `AF30` или известным
  именам семейства MXW01.
- Статус: состояние, питание, температура головки, код ошибки, наличие бумаги.
- Процент батареи (`AB`; не путать с просадкой питания в статусе).
- Версия прошивки и тип принтера.
- Интенсивность печати (не выше `0xC0`), отмена, подача бумаги, keepalive.
- Завершение печати проверяется по CRC-8, который принтер возвращает в
  уведомлении `AA`.
- UTF-8-текст со встроенным шрифтом Go (латиница, греческий, кириллица),
  переносом, выравниванием, псевдожирным и вертикальным центрированием на
  этикетке.
- PNG, JPEG и GIF: contain/crop/stretch, поворот, инверсия, порог,
  дизеринг Floyd–Steinberg или Atkinson, опциональный 4bpp 16-уровневый серый.
- Пресеты рулонов и вырубных этикеток, включая узкие 40/30 мм.

Проверено на MXW01 с прошивкой `1.9.3.1.2`.

## Установка

```toml
[dependencies]
printwire = "0.1"
```

или из репозитория:

```bash
cargo add --git https://github.com/softovick/printwire-rs
```

Нужен Rust 1.80+. На Linux нужны зависимости BlueZ:
`sudo apt install libdbus-1-dev pkg-config`.

## Быстрый старт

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

### Изображения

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

`ImageOptions { gray: true, .. }` включает родной 16-уровневый 4bpp-режим.
Для логотипов и QR лучше `Dither::None` с явным `threshold`.

### Этикетки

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

Этикетки позиционные: у принтера **нет датчика зазора**. Перед печатью
совместите первую этикетку с головкой; дальше драйвер добавляет `gap` строк
из пресета. Для одной этикетки используйте `print_label`.

## CLI

```bash
cargo install --path .
# или: cargo run --release -- ...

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

Общие флаги: `--addr` (имя или MAC) и `--timeout` (таймаут скана в секундах).
Полный список: `printwire --help`.

## Пресеты бумаги

| Пресет | Носитель | Ширина печати | Высота этикетки | Зазор |
|---|---|---:|---:|---:|
| `ROLL_58` | рулон 58 мм | 384 точки (48 мм) | — | — |
| `ROLL_50` | рулон 50 мм | 384 точки (48 мм) | — | — |
| `ROLL_40` | рулон 40 мм | 320 точек | — | — |
| `ROLL_30` | рулон 30 мм | 240 точек | — | — |
| `LABEL_50X30` | этикетки 50 × 30 мм | 384 точки | 240 | 16 |
| `LABEL_40X30` | этикетки 40 × 30 мм | 320 точек | 240 | 16 |
| `LABEL_30X20` | этикетки 30 × 20 мм | 240 точек | 160 | 16 |

Головка фиксирована на 384 точки (8 точек/мм, 203 dpi). Узкие носители
центрируются с белыми полями. Свои форматы описываются через `Paper`.

## Протокол

| Параметр | Значение |
|---|---|
| Рекламируемый сервис | `AF30` |
| GATT-сервис | `AE30` |
| Управление | `AE01`, write without response |
| Уведомления | `AE02`, notify |
| Данные изображения | `AE03`, write without response |
| Кадр | `22 21 cmd 00 len_le payload crc8 ff` |
| CRC | полином `0x07`, init `0`, без отражения |
| Растр | 1bpp 48 байт/строку, LSB первый; 4bpp 192 байта/строку, старший ниббл первый |
| Разрешение | 8 точек/мм |

Последовательность печати: `A9` (строки, `0x30`, режим) → растр в `AE03` →
`AD` flush → `AA` завершение. Режим `0x00` — обычный 1bpp (используется
здесь), `0x01` оставляет удлинённый хвост на прошивке `1.9.3.1.2`, `0x02` —
4bpp серый, `0x03` — этикетка с зазором. Один раз запустите `printwire
calibrate` на ленте с зазорами: `B2`
обучает шаг, затем `A3` позиционирует к первому зазору. Payload `AA`:
`00 <crc8(растра)> <crc8(растра)>`; драйвер сравнивает его с отправленным.

Статус индексируется по кадру, а не по payload: состояние `[6]`, питание
`[9]`, температура `[10]`, флаг ошибки `[12]`, бумага `[15]` (индексы payload
`0,3,4,6,9`). Пустой рулон может оставить флаг ошибки нулевым, при этом
принтер принимает и подтверждает весь растр, поэтому бумага проверяется
первой.

## Аппаратные замечания

- Сначала закройте **FunPrint** на телефоне: принтер принимает одно
  подключение и не виден, пока телефон подключён.
- Не сопрягайте и не добавляйте его как принтер ОС. COM-порта нет;
  подключение идёт через BLE, как в этом крейте.
- Принтер засыпает примерно через десять минут **без подключения**. Скан его
  не будит; только кнопка. `keep_alive` сбрасывает таймер.
- Значение питания в статусе — не процент заряда: оно проседает под нагрузкой.
  Для `AB` используйте `battery()`.
- Интенсивность выше `0xC0` отклоняется ради ресурса головки. Драйвер также
  останавливается при 45 °C.
- Подача реализована пустыми строками растра (8 точек/мм) — точно и без
  грубой единицы `A3` у принтера.

## Разработка

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Тесты покрывают кадры, CRC, разбор статуса, упаковку битмапа, раскладку
UTF-8/кириллицы, дизеринг, упаковку 4bpp и пресеты бумаги. Аппаратные тесты
намеренно не входят в CI, потому что расходуют бумагу.

## Лицензия

MIT. Встроенный шрифт Go Regular — copyright (c) 2016 Bigelow & Holmes Inc.,
распространяется по собственной BSD-лицензии; см.
`assets/LICENSE-Go-Font.txt`.
