use std::path::PathBuf;
use std::time::Duration;

use clap::{Parser, Subcommand};

use printwire::{Dither, Fit, ImageOptions, Job, Paper, Printer, TextAlign, TextOptions};

#[derive(Parser)]
#[command(
    name = "printwire",
    version,
    about = "Printer driver toolkit (MXW01 driver)"
)]
struct Cli {
    /// BLE name or MAC address (default: first MXW01 found)
    #[arg(long, global = true)]
    addr: Option<String>,
    /// Scan timeout in seconds
    #[arg(long, global = true, default_value_t = 20)]
    timeout: u64,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Scan for BLE devices
    Scan {
        #[arg(long)]
        all: bool,
        #[arg(long, default_value_t = 10)]
        timeout: u64,
    },
    /// Show state, supply, temperature and paper
    Status,
    /// Show battery percentage
    Battery,
    /// Show firmware version
    Version,
    /// Learn label pitch and position to the first gap
    Calibrate,
    /// Print text
    Text {
        #[arg(long, default_value = "roll58")]
        paper: String,
        #[arg(long, default_value_t = 12.0)]
        size: f32,
        #[arg(long)]
        bold: bool,
        #[arg(long, default_value = "left")]
        align: String,
        #[arg(long, default_value_t = 1)]
        copies: usize,
        #[arg(long, default_value_t = 93)]
        intensity: u8,
        #[arg(long, default_value_t = 80)]
        feed: i32,
        #[arg(trailing_var_arg = true)]
        text: Vec<String>,
    },
    /// Print an image (PNG, JPEG, GIF)
    Image {
        file: PathBuf,
        #[arg(long, default_value = "roll58")]
        paper: String,
        #[arg(long, default_value = "floyd")]
        dither: String,
        #[arg(long, default_value_t = 128)]
        threshold: u8,
        /// Fit: contain, cover, stretch or none (1:1)
        #[arg(long, default_value = "contain")]
        fit: String,
        #[arg(long, default_value_t = 0)]
        rotate: u32,
        #[arg(long)]
        gray: bool,
        #[arg(long)]
        invert: bool,
        #[arg(long, default_value_t = 1)]
        copies: usize,
        #[arg(long, default_value_t = 93)]
        intensity: u8,
        #[arg(long, default_value_t = 80)]
        feed: i32,
    },
    /// Advance continuous paper
    Feed {
        #[arg(long, default_value_t = 20.0)]
        mm: f32,
    },
    /// Keep the printer awake with periodic status reads
    Keepalive {
        #[arg(long, default_value_t = 300)]
        interval: u64,
    },
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    match cli.command {
        Command::Scan { all, timeout } => {
            let devices = printwire::scan(Duration::from_secs(timeout)).await?;
            for d in devices {
                if !all && !d.is_printer() {
                    continue;
                }
                let mark = if d.is_printer() { "*" } else { " " };
                println!(
                    "{mark} {:20} {:17} {:4} dBm  {}",
                    d.name,
                    d.address,
                    d.rssi,
                    d.services.join(",")
                );
            }
        }
        Command::Status => {
            let printer = open(cli.addr.as_deref(), cli.timeout).await?;
            let status = printer.status().await?;
            println!("state:       {}", status.state);
            println!("supply:      {}% (sags under load)", status.supply);
            println!("temperature: {} C", status.temperature);
            println!("paper:       {}", status.paper);
            println!("error:       0x{:02x}", status.error_code);
            printer.close().await?;
            if let Some(err) = status.error() {
                return Err(err.into());
            }
        }
        Command::Battery => {
            let printer = open(cli.addr.as_deref(), cli.timeout).await?;
            println!("{}%", printer.battery().await?);
            printer.close().await?;
        }
        Command::Version => {
            let printer = open(cli.addr.as_deref(), cli.timeout).await?;
            println!("{}", printer.version().await?);
            printer.close().await?;
        }
        Command::Calibrate => {
            let printer = open(cli.addr.as_deref(), cli.timeout).await?;
            printer.calibrate().await?;
            printer.close().await?;
            println!("calibrated");
        }
        Command::Text {
            paper,
            size,
            bold,
            align,
            copies,
            intensity,
            feed,
            text,
        } => {
            let paper = Paper::by_name(&paper)?;
            let body = if text.is_empty() {
                "Hello from Rust!\nMXW01 / FunPrint".to_string()
            } else {
                text.join(" ")
            };
            let opt = TextOptions {
                size_pt: size,
                bold,
                align: parse_align(&align),
                ..TextOptions::default()
            };
            let mut job = Job::new(paper);
            job.intensity = intensity;
            job.feed = feed;

            let printer = open(cli.addr.as_deref(), cli.timeout).await?;
            if copies > 1 {
                if !paper.is_label() {
                    return Err("--copies > 1 requires label paper".into());
                }
                printer
                    .print_labels(copies, job, |_| printwire::render_text(&body, &opt, paper))
                    .await?;
            } else {
                printer.print_text(&body, &opt, job).await?;
            }
            printer.close().await?;
        }
        Command::Image {
            file,
            paper,
            dither,
            threshold,
            fit,
            rotate,
            gray,
            invert,
            copies,
            intensity,
            feed,
        } => {
            let paper = Paper::by_name(&paper)?;
            let opt = ImageOptions {
                dither: parse_dither(&dither)?,
                threshold,
                fit: parse_fit(&fit)?,
                rotate,
                gray,
                invert,
                ..ImageOptions::default()
            };
            let mut job = Job::new(paper);
            job.intensity = intensity;
            job.feed = feed;

            let img = image::open(&file)?;
            let printer = open(cli.addr.as_deref(), cli.timeout).await?;
            if copies > 1 {
                if !paper.is_label() {
                    return Err("--copies > 1 requires label paper".into());
                }
                printer
                    .print_labels(copies, job, |_| printwire::render_image(&img, &opt, paper))
                    .await?;
            } else {
                printer.print_image(&img, &opt, job).await?;
            }
            printer.close().await?;
        }
        Command::Feed { mm } => {
            let printer = open(cli.addr.as_deref(), cli.timeout).await?;
            printer.feed(mm).await?;
            printer.close().await?;
        }
        Command::Keepalive { interval } => {
            let printer = open(cli.addr.as_deref(), cli.timeout).await?;
            println!("keepalive every {interval}s; Ctrl-C to stop");
            tokio::select! {
                result = printer.keep_alive(Duration::from_secs(interval)) => result?,
                _ = tokio::signal::ctrl_c() => {}
            }
            printer.close().await?;
        }
    }
    Ok(())
}

async fn open(addr: Option<&str>, timeout: u64) -> Result<Printer, printwire::Error> {
    Printer::open(addr, Duration::from_secs(timeout)).await
}

fn parse_align(value: &str) -> TextAlign {
    match value {
        "center" => TextAlign::Center,
        "right" => TextAlign::Right,
        _ => TextAlign::Left,
    }
}

fn parse_dither(value: &str) -> Result<Dither, Box<dyn std::error::Error>> {
    match value {
        "floyd" | "floyd-steinberg" | "" => Ok(Dither::FloydSteinberg),
        "atkinson" => Ok(Dither::Atkinson),
        "none" => Ok(Dither::None),
        other => Err(format!("unknown dither {other:?}").into()),
    }
}

fn parse_fit(value: &str) -> Result<Fit, Box<dyn std::error::Error>> {
    match value {
        "contain" | "" => Ok(Fit::Contain),
        "cover" => Ok(Fit::Cover),
        "stretch" => Ok(Fit::Stretch),
        "none" | "exact" => Ok(Fit::Exact),
        other => Err(format!("unknown fit {other:?}").into()),
    }
}
