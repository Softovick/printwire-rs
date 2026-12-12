use image::{DynamicImage, GrayImage};
use printwire::mxw01::protocol;
use printwire::{
    Bitmap, Dither, Fit, ImageOptions, Paper, TextOptions, LABEL_30X20, LABEL_40X30, LABEL_50X30,
    ROLL_58,
};

#[test]
fn frame_and_crc() {
    assert_eq!(
        protocol::frame(protocol::CMD_STATUS, &[0]),
        vec![0x22, 0x21, 0xA1, 0x00, 0x01, 0x00, 0x00, 0x00, 0xFF]
    );
    assert_eq!(protocol::crc8(b"123456789"), 0xF4);
}

#[test]
fn notification() {
    let n = protocol::parse_notification(&[0x22, 0x21, 0xA1, 3, 2, 0, 0x11, 0x22, 0]).unwrap();
    assert_eq!(n.command, protocol::CMD_STATUS);
    assert_eq!(n.payload, vec![0x11, 0x22]);
    assert!(protocol::parse_notification(&[0x22, 0x21, 0xA1, 0, 9, 0]).is_none());
}

#[test]
fn bitmap_packing() {
    let mut b = Bitmap::new(2, false);
    b.set(0, 0);
    b.set(8, 0);
    b.set(383, 1);
    assert_eq!(b.data[0], 1);
    assert_eq!(b.data[1], 1);
    assert_ne!(b.data[48 + 47] & 0x80, 0);

    let mut g = Bitmap::new(1, true);
    g.set_gray(0, 0, 15);
    g.set_gray(1, 0, 3);
    assert_eq!(g.data[0], 0xF3);
}

#[test]
fn text_has_cyrillic() {
    let bm =
        printwire::render_text("Привет, мир!\nMXW01", &TextOptions::default(), ROLL_58).unwrap();
    assert!(bm.height > 40);
    assert_eq!(bm.data.len(), bm.height * 48);
    let black: u32 = bm.data.iter().map(|v| v.count_ones()).sum();
    assert!(black > 200, "only {black} black pixels");
}

#[test]
fn text_fits_label() {
    let bm = printwire::render_text(
        "Label",
        &TextOptions {
            size_pt: 10.0,
            ..TextOptions::default()
        },
        LABEL_50X30,
    )
    .unwrap();
    assert_eq!(bm.height, LABEL_50X30.label_height);
    assert!(
        printwire::render_text(&"X\n".repeat(40), &TextOptions::default(), LABEL_30X20).is_err()
    );
}

#[test]
fn image_dither_and_gray() {
    let mut img = GrayImage::new(200, 100);
    for (x, _, p) in img.enumerate_pixels_mut() {
        p.0[0] = (x * 255 / 199) as u8;
    }
    let img = DynamicImage::ImageLuma8(img);
    let bm = printwire::render_image(
        &img,
        &ImageOptions {
            dither: Dither::FloydSteinberg,
            ..ImageOptions::default()
        },
        ROLL_58,
    )
    .unwrap();
    assert_eq!(bm.height, 200);
    assert_eq!(bm.data.len(), bm.height * 48);
    let again = printwire::render_image(
        &img,
        &ImageOptions {
            dither: Dither::FloydSteinberg,
            ..ImageOptions::default()
        },
        ROLL_58,
    )
    .unwrap();
    assert_eq!(bm.data, again.data);

    let gray = printwire::render_image(
        &img,
        &ImageOptions {
            gray: true,
            ..ImageOptions::default()
        },
        ROLL_58,
    )
    .unwrap();
    assert!(gray.gray);
    assert_eq!(gray.data.len(), gray.height * 192);

    let rotated = printwire::render_image(
        &img,
        &ImageOptions {
            rotate: 90,
            fit: Fit::Contain,
            ..ImageOptions::default()
        },
        ROLL_58,
    )
    .unwrap();
    assert_eq!(rotated.height, 752);
}

#[test]
fn paper_presets() {
    let p = Paper::by_name("label40x30").unwrap();
    assert_eq!(p.printable_width, 320);
    assert_eq!(p.label_height, 240);
    assert_eq!(
        Paper {
            width_mm: 50.0,
            printable_width: 0,
            label_height: 0,
            gap: 0,
            name: "x"
        }
        .printable(),
        384
    );
}

#[test]
fn rows_are_384_wide() {
    let bm = Bitmap::new(1, false);
    assert_eq!(bm.data.len(), 48);
    let bm = Bitmap::new(1, true);
    assert_eq!(bm.data.len(), 192);
}

#[test]
fn exact_image_no_scaling() {
    let mut img = GrayImage::new(384, 240);
    for y in 0..240 {
        for x in 0..384 {
            img.put_pixel(x, y, image::Luma([if x < 192 { 0 } else { 255 }]));
        }
    }
    let img = DynamicImage::ImageLuma8(img);
    let bm = printwire::render_image(
        &img,
        &ImageOptions {
            fit: Fit::Exact,
            dither: Dither::None,
            ..ImageOptions::default()
        },
        LABEL_50X30,
    )
    .unwrap();
    assert_eq!(bm.height, 240);
    assert_eq!(bm.data.len(), 240 * 48);
    assert_ne!(bm.data[0] & 1, 0);
    assert_eq!(bm.data[47] & 0x80, 0);

    let wide = DynamicImage::ImageLuma8(GrayImage::new(400, 10));
    assert!(printwire::render_image(
        &wide,
        &ImageOptions {
            fit: Fit::Exact,
            ..ImageOptions::default()
        },
        ROLL_58
    )
    .is_err());

    let too_wide_for_label = DynamicImage::ImageLuma8(GrayImage::new(384, 10));
    assert!(printwire::render_image(
        &too_wide_for_label,
        &ImageOptions {
            fit: Fit::Exact,
            ..ImageOptions::default()
        },
        LABEL_40X30
    )
    .is_err());
}
