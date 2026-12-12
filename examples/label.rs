use std::time::Duration;

use printwire::{Job, Printer, TextOptions, LABEL_50X30};

#[tokio::main]
async fn main() -> printwire::Result<()> {
    let printer = Printer::open(None, Duration::from_secs(20)).await?;
    let paper = LABEL_50X30;
    printer
        .print_labels(3, Job::new(paper), |i| {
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
    printer.close().await
}
