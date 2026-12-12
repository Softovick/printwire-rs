use thiserror::Error;

/// Errors returned by the driver.
#[derive(Debug, Error)]
pub enum Error {
    #[error("Bluetooth: {0}")]
    Ble(#[from] btleplug::Error),
    #[error("image: {0}")]
    Image(#[from] image::ImageError),
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("no Bluetooth adapter")]
    NoAdapter,
    #[error("printer not found (powered on? disconnected from the phone app?)")]
    NotFound,
    #[error("no paper")]
    NoPaper,
    #[error("print head overheated")]
    Overheated,
    #[error("low battery")]
    LowBattery,
    #[error("printer error 0x{0:02x}")]
    PrinterError(u8),
    #[error("print head too hot: {0} C")]
    TooHot(i32),
    #[error("timeout waiting for command 0x{0:02x}")]
    Timeout(u8),
    #[error("print checksum mismatch: sent 0x{sent:02x}, printer reports 0x{reported:02x}")]
    Checksum { sent: u8, reported: u8 },
    #[error("printer refused command 0x{command:02x}: {payload:02x?}")]
    Refused { command: u8, payload: Vec<u8> },
    #[error("content does not fit on the label")]
    TooTall,
    #[error("unsupported value: {0}")]
    Unsupported(String),
    #[error("not connected")]
    NotConnected,
    #[error("font: {0}")]
    Font(String),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
