//! MXW01 / FunPrint BLE thermal printer driver.

pub mod device;
pub mod printer;
pub mod protocol;
pub mod status;

pub use device::{find, scan, Device};
pub use printer::{
    Job, Printer, DEFAULT_FEED, DEFAULT_INTENSITY, DEFAULT_MAX_TEMPERATURE, MAX_INTENSITY,
};
pub use status::{State, Status};
