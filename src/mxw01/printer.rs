use std::time::Duration;

use btleplug::api::{Characteristic, Peripheral as _, WriteType};
use btleplug::platform::Peripheral;
use futures_util::StreamExt;
use tokio::sync::broadcast;
use tokio::task::JoinHandle;
use tokio::time::sleep;

use crate::bitmap::{Bitmap, WIDTH};
use crate::mxw01::device::find_peripheral;
use crate::mxw01::protocol::*;
use crate::mxw01::status::{parse_status, Status};
use crate::paper::{Paper, ROLL_58};
use crate::render::{render_image_file, render_text, ImageOptions, TextOptions};
use crate::{Error, Result};

pub const DEFAULT_INTENSITY: u8 = 0x5D;
pub const MAX_INTENSITY: u8 = 0xC0;
pub const DEFAULT_FEED: i32 = 80;
pub const DEFAULT_MAX_TEMPERATURE: i32 = 45;

#[derive(Clone, Debug)]
pub struct Job {
    pub paper: Paper,
    pub intensity: u8,
    /// Extra dots after continuous printing. 0 selects 80, negative disables.
    pub feed: i32,
    /// Per-row pacing. None selects 12 ms (1bpp) or 15 ms (4bpp).
    pub pacing: Option<Duration>,
    /// Celsius; 0 selects 45.
    pub max_temperature: i32,
}

impl Job {
    pub fn new(paper: Paper) -> Self {
        Self {
            paper,
            intensity: DEFAULT_INTENSITY,
            feed: DEFAULT_FEED,
            pacing: None,
            max_temperature: DEFAULT_MAX_TEMPERATURE,
        }
    }

    fn normalized(&self) -> Self {
        let mut job = self.clone();
        if job.paper.width_mm == 0.0 && job.paper.printable_width == 0 {
            job.paper = ROLL_58;
        }
        if job.intensity == 0 {
            job.intensity = DEFAULT_INTENSITY;
        }
        if job.max_temperature == 0 {
            job.max_temperature = DEFAULT_MAX_TEMPERATURE;
        }
        job
    }
}

impl Default for Job {
    fn default() -> Self {
        Self::new(ROLL_58)
    }
}

/// A connected printer.
pub struct Printer {
    peripheral: Peripheral,
    control: Characteristic,
    notify: Characteristic,
    data: Characteristic,
    tx: broadcast::Sender<Notification>,
    pump: Option<JoinHandle<()>>,
}

impl Printer {
    /// Scans for a printer and connects.
    pub async fn open(target: Option<&str>, timeout: Duration) -> Result<Self> {
        let (_, peripheral) = find_peripheral(target, timeout).await?;
        Self::connect(peripheral).await
    }

    async fn connect(peripheral: Peripheral) -> Result<Self> {
        peripheral.connect().await?;
        peripheral.discover_services().await?;
        let chars = peripheral.characteristics();
        let find = |uuid: &str| chars.iter().find(|c| c.uuid.to_string() == uuid).cloned();
        let control = find(CONTROL_UUID)
            .ok_or_else(|| Error::Unsupported("control characteristic not found".to_string()))?;
        let notify = find(NOTIFY_UUID)
            .ok_or_else(|| Error::Unsupported("notify characteristic not found".to_string()))?;
        let data = find(DATA_UUID)
            .ok_or_else(|| Error::Unsupported("data characteristic not found".to_string()))?;
        let service = control.service_uuid.to_string();
        if service != SERVICE_UUID && service != SERVICE_UUID_ALT {
            return Err(Error::Unsupported(format!(
                "unexpected printer service {service}"
            )));
        }

        peripheral.subscribe(&notify).await?;
        let mut stream = peripheral.notifications().await?;
        let (tx, _) = broadcast::channel(64);
        let tx_task = tx.clone();
        let pump = tokio::spawn(async move {
            while let Some(value) = stream.next().await {
                if let Some(n) = parse_notification(&value.value) {
                    let _ = tx_task.send(n);
                }
            }
        });

        Ok(Self {
            peripheral,
            control,
            notify,
            data,
            tx,
            pump: Some(pump),
        })
    }

    /// Reads the printer state.
    pub async fn status(&self) -> Result<Status> {
        let payload = self
            .request(CMD_STATUS, &[0], Duration::from_secs(3))
            .await?;
        parse_status(&payload)
    }

    /// Reads the battery percentage (command AB). The status supply value is
    /// not a charge percentage: it sags while the head draws power.
    pub async fn battery(&self) -> Result<u8> {
        let payload = self
            .request(CMD_BATTERY, &[0], Duration::from_secs(3))
            .await?;
        payload
            .first()
            .copied()
            .ok_or_else(|| Error::Unsupported("empty battery reply".to_string()))
    }

    /// Reads the firmware version.
    pub async fn version(&self) -> Result<String> {
        let mut payload = self
            .request(CMD_VERSION, &[0], Duration::from_secs(3))
            .await?;
        if let Some(i) = payload.iter().position(|&b| b == 0) {
            payload.truncate(i);
        }
        Ok(String::from_utf8_lossy(&payload).into_owned())
    }

    /// Reads the printer type code.
    pub async fn print_type(&self) -> Result<u8> {
        let payload = self
            .request(CMD_PRINT_TYPE, &[0], Duration::from_secs(3))
            .await?;
        payload
            .first()
            .copied()
            .ok_or_else(|| Error::Unsupported("empty print-type reply".to_string()))
    }

    /// Sets print-head energy (0..=192).
    pub async fn set_intensity(&self, value: u8) -> Result<()> {
        if value > MAX_INTENSITY {
            return Err(Error::Unsupported(format!(
                "intensity 0x{value:02x} > 0x{MAX_INTENSITY:02x}"
            )));
        }
        self.write_control(CMD_INTENSITY, &[value]).await?;
        sleep(Duration::from_millis(100)).await;
        Ok(())
    }

    /// Asks the printer to cancel the current job.
    pub async fn cancel(&self) -> Result<()> {
        self.write_control(CMD_CANCEL, &[0]).await?;
        sleep(Duration::from_millis(100)).await;
        Ok(())
    }

    /// Resets the ten-minute sleep timer by reading status at the interval.
    /// The future never returns unless a status read fails; abort the task to
    /// stop it.
    pub async fn keep_alive(&self, interval: Duration) -> Result<()> {
        loop {
            sleep(interval).await;
            self.status().await?;
        }
    }

    /// Advances continuous paper by millimetres.
    pub async fn feed(&self, mm: f32) -> Result<()> {
        if mm <= 0.0 {
            return Err(Error::Unsupported(format!("feed {mm} mm")));
        }
        let lines = (mm * 8.0).ceil() as usize;
        let bm = Bitmap::new(lines, false);
        let mut job = Job::new(ROLL_58);
        job.feed = -1;
        self.print_job(&bm, &job).await
    }

    /// Renders UTF-8 text and prints it.
    pub async fn print_text(&self, text: &str, opt: &TextOptions, job: Job) -> Result<()> {
        let job = job.normalized();
        let bm = render_text(text, opt, job.paper)?;
        self.print_bitmap(&bm, job).await
    }

    /// Renders an image and prints it.
    pub async fn print_image(
        &self,
        img: &image::DynamicImage,
        opt: &ImageOptions,
        job: Job,
    ) -> Result<()> {
        let job = job.normalized();
        let bm = crate::render::render_image(img, opt, job.paper)?;
        self.print_bitmap(&bm, job).await
    }

    /// Decodes and prints an image file.
    pub async fn print_image_file(
        &self,
        path: &std::path::Path,
        opt: &ImageOptions,
        job: Job,
    ) -> Result<()> {
        let job = job.normalized();
        let bm = render_image_file(path, opt, job.paper)?;
        self.print_bitmap(&bm, job).await
    }

    /// Prints a prepared bitmap. With label paper it is centered on one label
    /// and the gap is appended.
    pub async fn print_bitmap(&self, bm: &Bitmap, job: Job) -> Result<()> {
        if bm.height == 0 {
            return Err(Error::Unsupported("empty bitmap".to_string()));
        }
        let job = job.normalized();
        if job.paper.is_label() {
            return self.print_label(bm, job).await;
        }
        let feed = if job.feed == 0 {
            DEFAULT_FEED
        } else {
            job.feed
        };
        let mut bm = bm.clone();
        if feed > 0 {
            bm.append_blank(feed as usize);
        }
        self.print_job(&bm, &job).await
    }

    /// Prints one label in gap mode. The printer learns the pitch during
    /// calibration and stops at the next gap; no blank gap rows are sent.
    pub async fn print_label(&self, bm: &Bitmap, job: Job) -> Result<()> {
        let job = job.normalized();
        if !job.paper.is_label() {
            return Err(Error::Unsupported(format!(
                "paper {:?} is not a label medium",
                job.paper.name
            )));
        }
        let out = bm.center_label(job.paper.label_height)?;
        let mut job = job;
        job.feed = -1;
        self.print_job(&out, &job).await
    }

    /// Learns the label pitch and positions to the first gap. Requires label
    /// paper with gaps; on continuous paper the printer cannot finish learning.
    pub async fn calibrate(&self) -> Result<()> {
        let mut rx = self.tx.subscribe();
        self.write_raw(&CALIBRATE_FRAME).await?;
        let ack = wait_for(&mut rx, CMD_LEARN, Duration::from_secs(30)).await?;
        if !ack.is_empty() && ack[0] != 0 {
            return Err(Error::Refused {
                command: CMD_LEARN,
                payload: ack,
            });
        }
        sleep(Duration::from_millis(700)).await;
        self.write_raw(&POSITION_FRAME).await?;
        Ok(())
    }

    /// Prints `count` labels, calling `render` for each index.
    pub async fn print_labels<F>(&self, count: usize, job: Job, mut render: F) -> Result<()>
    where
        F: FnMut(usize) -> Result<Bitmap>,
    {
        if count == 0 {
            return Err(Error::Unsupported(
                "label count must be positive".to_string(),
            ));
        }
        let job = job.normalized();
        if !job.paper.is_label() {
            return Err(Error::Unsupported(format!(
                "paper {:?} is not a label medium",
                job.paper.name
            )));
        }
        for i in 0..count {
            let bm = render(i)?;
            self.print_label(&bm, job.clone()).await?;
        }
        Ok(())
    }

    async fn print_job(&self, bm: &Bitmap, job: &Job) -> Result<()> {
        if bm.height > u16::MAX as usize {
            return Err(Error::Unsupported(format!(
                "{} lines exceeds the protocol limit",
                bm.height
            )));
        }
        if bm.data.len() != bm.height * bm.row_bytes() {
            return Err(Error::Unsupported(format!(
                "bitmap data has {} bytes, want {}",
                bm.data.len(),
                bm.height * bm.row_bytes()
            )));
        }

        let status = self.status().await?;
        if let Some(err) = status.error() {
            return Err(err);
        }
        if status.temperature > job.max_temperature {
            return Err(Error::TooHot(status.temperature));
        }
        self.set_intensity(job.intensity).await?;

        let label = job.paper.is_label();
        let (mode, tail) = print_mode(bm.gray, label);
        let lines = bm.height;
        let mut rx = self.tx.subscribe();
        self.write_control_tail(
            CMD_PRINT,
            &[lines as u8, (lines >> 8) as u8, (WIDTH / 8) as u8, mode],
            tail,
        )
        .await?;
        let ack = wait_for(&mut rx, CMD_PRINT, Duration::from_secs(3)).await?;
        if ack.first() != Some(&0) {
            return Err(Error::Refused {
                command: CMD_PRINT,
                payload: ack,
            });
        }

        let pace = job
            .pacing
            .unwrap_or_else(|| Duration::from_millis(if bm.gray { 15 } else { 12 }));
        let checksum = self.stream(bm, pace).await?;

        let mut rx = self.tx.subscribe();
        self.write_control_tail(CMD_FLUSH, &[0], tail).await?;
        let per_line = if bm.gray { 40 } else { 15 };
        let timeout = Duration::from_secs(10) + Duration::from_millis(lines as u64 * per_line);
        let done = wait_for(&mut rx, CMD_COMPLETE, timeout).await?;
        if done.len() < 2 || done[0] != 0 {
            return Err(Error::Refused {
                command: CMD_COMPLETE,
                payload: done,
            });
        }
        if done[1] != checksum {
            return Err(Error::Checksum {
                sent: checksum,
                reported: done[1],
            });
        }
        Ok(())
    }

    async fn stream(&self, bm: &Bitmap, pace: Duration) -> Result<u8> {
        let row_bytes = bm.row_bytes();
        let mut checksum = 0u8;
        for row in bm.data.chunks_exact(row_bytes) {
            for chunk in row.chunks(48) {
                self.write_data(chunk).await?;
                for &b in chunk {
                    checksum = crc8_update(checksum, b);
                }
            }
            sleep(pace).await;
        }
        Ok(checksum)
    }

    async fn write_data(&self, chunk: &[u8]) -> Result<()> {
        let mut last = None;
        for attempt in 0..3 {
            match self
                .peripheral
                .write(&self.data, chunk, WriteType::WithoutResponse)
                .await
            {
                Ok(()) => return Ok(()),
                Err(e) => last = Some(e),
            }
            sleep(Duration::from_millis(10 * (attempt + 1))).await;
        }
        Err(last.unwrap().into())
    }

    async fn write_control(&self, command: u8, payload: &[u8]) -> Result<()> {
        self.write_control_tail(command, payload, 0xFF).await
    }

    async fn write_control_tail(&self, command: u8, payload: &[u8], tail: u8) -> Result<()> {
        self.write_raw(&frame_with_tail(command, payload, tail))
            .await
    }

    async fn write_raw(&self, bytes: &[u8]) -> Result<()> {
        self.peripheral
            .write(&self.control, bytes, WriteType::WithoutResponse)
            .await?;
        Ok(())
    }

    async fn request(&self, command: u8, payload: &[u8], timeout: Duration) -> Result<Vec<u8>> {
        let mut rx = self.tx.subscribe();
        self.write_control(command, payload).await?;
        wait_for(&mut rx, command, timeout).await
    }

    /// Disconnects and stops the notification pump.
    pub async fn close(mut self) -> Result<()> {
        if let Some(pump) = self.pump.take() {
            pump.abort();
        }
        let _ = self.peripheral.unsubscribe(&self.notify).await;
        self.peripheral.disconnect().await?;
        Ok(())
    }
}

fn print_mode(gray: bool, label: bool) -> (u8, u8) {
    let mode = if gray {
        MODE_4BPP
    } else if label {
        MODE_LABEL_GAP
    } else {
        MODE_1BPP
    };
    (mode, 0x00)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_print_uses_gap_mode_and_zero_tail() {
        assert_eq!(print_mode(false, true), (MODE_LABEL_GAP, 0x00));
        assert_eq!(print_mode(false, false), (MODE_1BPP, 0x00));
        assert_eq!(print_mode(true, true), (MODE_4BPP, 0x00));
    }
}

impl Drop for Printer {
    fn drop(&mut self) {
        if let Some(pump) = self.pump.take() {
            pump.abort();
        }
    }
}

async fn wait_for(
    rx: &mut broadcast::Receiver<Notification>,
    command: u8,
    timeout: Duration,
) -> Result<Vec<u8>> {
    let deadline = tokio::time::Instant::now() + timeout;
    loop {
        let now = tokio::time::Instant::now();
        if now >= deadline {
            return Err(Error::Timeout(command));
        }
        match tokio::time::timeout(deadline - now, rx.recv()).await {
            Ok(Ok(n)) if n.command == command => return Ok(n.payload),
            Ok(Ok(_)) | Ok(Err(broadcast::error::RecvError::Lagged(_))) => continue,
            Ok(Err(broadcast::error::RecvError::Closed)) => return Err(Error::NotConnected),
            Err(_) => return Err(Error::Timeout(command)),
        }
    }
}
