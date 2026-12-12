use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont};
use image::{imageops, DynamicImage, GrayImage, Luma};

use crate::bitmap::{Bitmap, WIDTH};
use crate::paper::Paper;
use crate::{Error, Result};

static FONT: &[u8] = include_bytes!("../assets/Go-Regular.ttf");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

/// Text rendering options.
#[derive(Clone, Debug)]
pub struct TextOptions {
    pub size_pt: f32,
    pub bold: bool,
    pub align: TextAlign,
    pub line_spacing: f32,
    pub margin: usize,
    pub threshold: u8,
}

impl Default for TextOptions {
    fn default() -> Self {
        Self {
            size_pt: 12.0,
            bold: false,
            align: TextAlign::Left,
            line_spacing: 1.2,
            margin: 8,
            threshold: 128,
        }
    }
}

/// Renders UTF-8 text on the paper. For labels the result is exactly one label
/// tall and the text is centered vertically.
pub fn render_text(text: &str, opt: &TextOptions, paper: Paper) -> Result<Bitmap> {
    let font = FontRef::try_from_slice(FONT).map_err(|e| Error::Font(e.to_string()))?;
    let size_pt = if opt.size_pt > 0.0 { opt.size_pt } else { 12.0 };
    let px = size_pt * 203.0 / 72.0;
    let scale = PxScale::from(px);
    let scaled = font.as_scaled(scale);

    let margin = opt.margin as f32;
    let max_width = paper.printable() as f32 - 2.0 * margin;
    if max_width <= 0.0 {
        return Err(Error::Unsupported(format!(
            "paper {:?} has no printable width",
            paper.name
        )));
    }

    let measure = |s: &str| -> f32 {
        let w: f32 = s.chars().map(|c| scaled.h_advance(font.glyph_id(c))).sum();
        if opt.bold {
            w + 1.0
        } else {
            w
        }
    };
    let lines = wrap_text(text, max_width, measure);

    let ascent = scaled.ascent();
    let descent = scaled.descent();
    let spacing = if opt.line_spacing > 0.0 {
        opt.line_spacing
    } else {
        1.2
    };
    let line_height = (ascent - descent) * spacing;
    let content_height = line_height * lines.len() as f32;
    let mut height = content_height + 2.0 * margin;
    if paper.is_label() {
        if content_height > paper.label_height as f32 - 2.0 * margin {
            return Err(Error::TooTall);
        }
        height = paper.label_height as f32;
    }
    let height = height.max(1.0) as u32;
    let mut img = GrayImage::from_pixel(WIDTH as u32, height, Luma([255]));

    let left = (WIDTH - paper.printable()) as f32 / 2.0 + margin;
    let top = if paper.is_label() {
        (paper.label_height as f32 - content_height) / 2.0
    } else {
        margin
    };

    for (i, line) in lines.iter().enumerate() {
        let width = measure(line);
        let x = match opt.align {
            TextAlign::Left => left,
            TextAlign::Center => left + (max_width - width) / 2.0,
            TextAlign::Right => left + max_width - width,
        };
        let baseline = top + ascent + i as f32 * line_height;
        let mut cursor = x;
        for ch in line.chars() {
            draw_char(&font, scale, ch, cursor, baseline, &mut img);
            if opt.bold {
                draw_char(&font, scale, ch, cursor + 1.0, baseline, &mut img);
            }
            cursor += scaled.h_advance(font.glyph_id(ch));
        }
    }

    let img_opt = ImageOptions {
        threshold: opt.threshold,
        dither: Dither::None,
        ..ImageOptions::default()
    };
    Ok(bitmap_from_gray(&img, &img_opt))
}

fn draw_char(font: &FontRef, scale: PxScale, ch: char, x: f32, baseline: f32, img: &mut GrayImage) {
    let glyph = font
        .glyph_id(ch)
        .with_scale_and_position(scale, point(x, baseline));
    let Some(outlined) = font.outline_glyph(glyph) else {
        return;
    };
    let bounds = outlined.px_bounds();
    outlined.draw(|gx, gy, coverage| {
        let px = bounds.min.x as i32 + gx as i32;
        let py = bounds.min.y as i32 + gy as i32;
        if px < 0 || py < 0 || px as u32 >= img.width() || py as u32 >= img.height() {
            return;
        }
        let p = img.get_pixel_mut(px as u32, py as u32);
        p.0[0] = ((p.0[0] as f32) * (1.0 - coverage)).round() as u8;
    });
}

fn wrap_text<F: Fn(&str) -> f32>(text: &str, limit: f32, measure: F) -> Vec<String> {
    let text = text.replace("\r\n", "\n");
    let mut out = Vec::new();
    for para in text.split('\n') {
        let words: Vec<&str> = para.split_whitespace().collect();
        if words.is_empty() {
            out.push(String::new());
            continue;
        }
        let mut line = String::new();
        for mut word in words {
            while measure(word) > limit {
                if !line.is_empty() {
                    out.push(std::mem::take(&mut line));
                }
                let cut = split_word(word, limit, &measure);
                out.push(word[..cut].to_string());
                word = &word[cut..];
            }
            if line.is_empty() {
                line.push_str(word);
            } else if measure(&format!("{line} {word}")) <= limit {
                line.push(' ');
                line.push_str(word);
            } else {
                out.push(std::mem::take(&mut line));
                line.push_str(word);
            }
        }
        out.push(line);
    }
    out
}

fn split_word<F: Fn(&str) -> f32>(word: &str, limit: f32, measure: &F) -> usize {
    let mut cut = 0;
    for (i, _) in word.char_indices().skip(1) {
        if measure(&word[..i]) <= limit {
            cut = i;
        } else {
            break;
        }
    }
    if cut == 0 {
        word.chars().next().map(char::len_utf8).unwrap_or(0)
    } else {
        cut
    }
}

/// Dithering method.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dither {
    FloydSteinberg,
    Atkinson,
    None,
}

/// How an image is fitted into the printable area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Contain,
    Cover,
    Stretch,
    /// Print 1:1 without scaling or implicit margins. The image must be at
    /// most 384 dots wide; a label must be at most one label tall. Narrower
    /// images are centered with white margins.
    Exact,
}

/// Image rendering options.
#[derive(Clone, Debug)]
pub struct ImageOptions {
    pub dither: Dither,
    pub threshold: u8,
    pub invert: bool,
    /// Clockwise rotation: 0, 90, 180 or 270.
    pub rotate: u32,
    pub fit: Fit,
    /// Use the printer's 16-level 4bpp mode.
    pub gray: bool,
    pub margin: usize,
}

impl Default for ImageOptions {
    fn default() -> Self {
        Self {
            dither: Dither::FloydSteinberg,
            threshold: 128,
            invert: false,
            rotate: 0,
            fit: Fit::Contain,
            gray: false,
            margin: 8,
        }
    }
}

/// Renders an image on the paper. For labels the result is exactly one label
/// tall.
pub fn render_image(img: &DynamicImage, opt: &ImageOptions, paper: Paper) -> Result<Bitmap> {
    if opt.rotate % 90 != 0 || opt.rotate > 270 {
        return Err(Error::Unsupported(format!("rotation {}", opt.rotate)));
    }
    let gray = flatten_to_gray(img);
    let gray = match opt.rotate {
        0 => gray,
        90 => imageops::rotate90(&gray),
        180 => imageops::rotate180(&gray),
        _ => imageops::rotate270(&gray),
    };

    if opt.fit == Fit::Exact {
        return render_exact(&gray, opt, paper);
    }

    let margin = opt.margin as f32;
    let box_width = paper.printable() as f32 - 2.0 * margin;
    let box_height = if paper.is_label() {
        paper.label_height as f32 - 2.0 * margin
    } else {
        0.0
    };
    if box_width <= 0.0 || (paper.is_label() && box_height <= 0.0) {
        return Err(Error::Unsupported(format!(
            "paper {:?} has no printable area",
            paper.name
        )));
    }

    let scaled = fit_image(&gray, box_width, box_height, opt.fit);
    let height = if paper.is_label() {
        paper.label_height as f32
    } else {
        scaled.height() as f32 + 2.0 * margin
    };
    let mut canvas = GrayImage::from_pixel(WIDTH as u32, height.max(1.0) as u32, Luma([255]));
    let x = (WIDTH - scaled.width() as usize) / 2;
    let y = if paper.is_label() {
        (height as usize - scaled.height() as usize) / 2
    } else {
        opt.margin
    };
    imageops::replace(&mut canvas, &scaled, x as i64, y as i64);

    Ok(bitmap_from_gray(&canvas, opt))
}

fn render_exact(gray: &GrayImage, opt: &ImageOptions, paper: Paper) -> Result<Bitmap> {
    let w = gray.width() as usize;
    let h = gray.height() as usize;
    let limit = paper.printable();
    if w > limit {
        return Err(Error::Unsupported(format!(
            "image is {w} dots wide, paper allows {limit}"
        )));
    }
    let height = if paper.is_label() {
        if h > paper.label_height {
            return Err(Error::TooTall);
        }
        paper.label_height
    } else {
        h
    };
    let mut canvas = GrayImage::from_pixel(WIDTH as u32, height.max(1) as u32, Luma([255]));
    let x = (WIDTH - w) / 2;
    let y = if paper.is_label() {
        (height - h) / 2
    } else {
        0
    };
    imageops::replace(&mut canvas, gray, x as i64, y as i64);
    Ok(bitmap_from_gray(&canvas, opt))
}

/// Opens an image file and renders it.
pub fn render_image_file(
    path: &std::path::Path,
    opt: &ImageOptions,
    paper: Paper,
) -> Result<Bitmap> {
    let img = image::open(path)?;
    render_image(&img, opt, paper)
}

fn flatten_to_gray(img: &DynamicImage) -> GrayImage {
    let rgba = img.to_rgba8();
    let mut buf = Vec::with_capacity((rgba.width() * rgba.height()) as usize);
    for p in rgba.pixels() {
        let a = p[3] as u32;
        let r = (p[0] as u32 * a + 255 * (255 - a)) / 255;
        let g = (p[1] as u32 * a + 255 * (255 - a)) / 255;
        let b = (p[2] as u32 * a + 255 * (255 - a)) / 255;
        buf.push(((299 * r + 587 * g + 114 * b) / 1000) as u8);
    }
    GrayImage::from_raw(rgba.width(), rgba.height(), buf).expect("buffer matches image size")
}

fn fit_image(src: &GrayImage, box_width: f32, box_height: f32, fit: Fit) -> GrayImage {
    let w = src.width() as f32;
    let h = src.height() as f32;
    if w == 0.0 || h == 0.0 {
        return src.clone();
    }
    let (sx, sy) = match fit {
        Fit::Cover => {
            let bh = if box_height > 0.0 { box_height } else { h };
            let s = (box_width / w).max(bh / h);
            (s, s)
        }
        Fit::Stretch => {
            let bh = if box_height > 0.0 { box_height } else { h };
            (box_width / w, bh / h)
        }
        Fit::Contain => {
            let mut s = box_width / w;
            if box_height > 0.0 && h * s > box_height {
                s = box_height / h;
            }
            (s, s)
        }
        Fit::Exact => (1.0, 1.0),
    };
    let nw = ((w * sx).round() as u32).max(1);
    let nh = ((h * sy).round() as u32).max(1);
    let scaled = imageops::resize(src, nw, nh, imageops::FilterType::Lanczos3);

    if fit == Fit::Cover && box_height > 0.0 {
        let bw = box_width.round() as u32;
        let bh = box_height.round() as u32;
        if scaled.width() > bw || scaled.height() > bh {
            let x0 = scaled.width().saturating_sub(bw) / 2;
            let y0 = scaled.height().saturating_sub(bh) / 2;
            return imageops::crop_imm(&scaled, x0, y0, bw, bh).to_image();
        }
    }
    scaled
}

/// Converts a grayscale canvas to a packed bitmap, applying threshold,
/// dithering, inversion and (optionally) 4bpp quantization.
pub fn bitmap_from_gray(img: &GrayImage, opt: &ImageOptions) -> Bitmap {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let threshold = if opt.threshold == 0 {
        128
    } else {
        opt.threshold as i32
    };
    let mut buf: Vec<i32> = img
        .pixels()
        .map(|p| {
            let v = p.0[0] as i32;
            if opt.invert {
                255 - v
            } else {
                v
            }
        })
        .collect();

    let mut out = Bitmap::new(h, opt.gray);
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if opt.gray {
                let level = ((buf[i] + 8) / 17).clamp(0, 15);
                let target = level * 17;
                let err = buf[i] - target;
                out.set_gray(x, y, (15 - level) as u8);
                if opt.dither != Dither::None {
                    spread(&mut buf, w, h, x, y, err, opt.dither);
                }
                continue;
            }
            let target = if buf[i] < threshold { 0 } else { 255 };
            let err = buf[i] - target;
            if target == 0 {
                out.set(x, y);
            }
            if opt.dither != Dither::None {
                spread(&mut buf, w, h, x, y, err, opt.dither);
            }
        }
    }
    out
}

fn spread(buf: &mut [i32], w: usize, h: usize, x: usize, y: usize, err: i32, d: Dither) {
    let points: &[(isize, isize, i32)] = if d == Dither::Atkinson {
        &[
            (1, 0, 1),
            (2, 0, 1),
            (-1, 1, 1),
            (0, 1, 1),
            (1, 1, 1),
            (0, 2, 1),
        ]
    } else {
        &[(1, 0, 7), (-1, 1, 3), (0, 1, 5), (1, 1, 1)]
    };
    let denom = if d == Dither::Atkinson { 8 } else { 16 };
    for &(dx, dy, num) in points {
        let nx = x as isize + dx;
        let ny = y as isize + dy;
        if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
            buf[ny as usize * w + nx as usize] += err * num / denom;
        }
    }
}
