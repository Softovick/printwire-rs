//! Printer driver toolkit. The first supported device is the MXW01 / FunPrint
//! BLE thermal printer; future drivers can add COM, USB and other transports
//! as sibling modules.
//!
//! The MXW01 driver lives in [`mxw01`]. Its public types are re-exported here
//! for convenience:
//!
//! ```no_run
//! # async fn run() -> printwire::Result<()> {
//! use std::time::Duration;
//! use printwire::{Job, Printer, TextOptions, ROLL_58};
//!
//! let printer = Printer::open(None, Duration::from_secs(20)).await?;
//! printer
//!     .print_text("Hello from Rust!", &TextOptions::default(), Job::new(ROLL_58))
//!     .await?;
//! printer.close().await?;
//! # Ok(())
//! # }
//! ```

pub mod bitmap;
pub mod error;
pub mod mxw01;
pub mod paper;
pub mod render;

pub use bitmap::Bitmap;
pub use error::{Error, Result};
pub use mxw01::{
    find, scan, Device, Job, Printer, State, Status, DEFAULT_FEED, DEFAULT_INTENSITY,
    DEFAULT_MAX_TEMPERATURE, MAX_INTENSITY,
};
pub use paper::{Paper, LABEL_30X20, LABEL_40X30, LABEL_50X30, ROLL_30, ROLL_40, ROLL_50, ROLL_58};
pub use render::{
    bitmap_from_gray, render_image, render_image_file, render_text, Dither, Fit, ImageOptions,
    TextAlign, TextOptions,
};
