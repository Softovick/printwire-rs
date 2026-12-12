use std::time::Duration;

use printwire::{Job, Printer, TextOptions, ROLL_58};

#[tokio::main]
async fn main() -> printwire::Result<()> {
    let printer = Printer::open(None, Duration::from_secs(20)).await?;

    let status = printer.status().await?;
    println!(
        "state={} supply={}% temp={}C paper={}",
        status.state, status.supply, status.temperature, status.paper
    );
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

    printer.close().await
}
