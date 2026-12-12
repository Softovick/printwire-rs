use crate::{Error, Result};

/// Printer operating state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Idle,
    Printing,
    Feeding,
    Ejecting,
    Unknown(u8),
}

impl From<u8> for State {
    fn from(v: u8) -> Self {
        match v {
            0 => State::Idle,
            1 => State::Printing,
            2 => State::Feeding,
            3 => State::Ejecting,
            other => State::Unknown(other),
        }
    }
}

impl std::fmt::Display for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            State::Idle => write!(f, "idle"),
            State::Printing => write!(f, "printing"),
            State::Feeding => write!(f, "feeding"),
            State::Ejecting => write!(f, "ejecting"),
            State::Unknown(v) => write!(f, "unknown({v})"),
        }
    }
}

/// Status returned by command A1.
#[derive(Clone, Debug)]
pub struct Status {
    pub state: State,
    /// Supply reading, 0..100 at rest. It sags under load; use `battery()` for
    /// the charge percentage.
    pub supply: u8,
    pub temperature: i32,
    pub error_code: u8,
    pub paper: bool,
    pub raw: Vec<u8>,
}

impl Status {
    /// Returns the first error indicated by the status. Paper is checked
    /// before the error flag: an empty roll can leave the flag at zero while
    /// the printer still accepts the whole image buffer.
    pub fn error(&self) -> Option<Error> {
        if !self.paper {
            return Some(Error::NoPaper);
        }
        match self.error_code {
            0 => None,
            0x01 | 0x09 => Some(Error::NoPaper),
            0x04 => Some(Error::Overheated),
            0x08 => Some(Error::LowBattery),
            code => Some(Error::PrinterError(code)),
        }
    }
}

pub(crate) fn parse_status(payload: &[u8]) -> Result<Status> {
    if payload.len() < 9 {
        return Err(Error::Unsupported(format!(
            "short status payload ({} bytes)",
            payload.len()
        )));
    }
    Ok(Status {
        state: State::from(payload[0]),
        supply: payload[3],
        temperature: payload[4] as i32,
        error_code: payload[6],
        paper: payload.len() < 10 || payload[9] == 0,
        raw: payload.to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_status_and_paper() {
        let st = parse_status(&[0, 0, 0, 100, 21, 0, 0, 0, 0x82, 0]).unwrap();
        assert_eq!(st.state, State::Idle);
        assert_eq!(st.supply, 100);
        assert_eq!(st.temperature, 21);
        assert!(st.paper);
        assert!(st.error().is_none());

        let st = parse_status(&[0, 0, 0, 100, 21, 0, 0, 0, 0, 7]).unwrap();
        assert!(!st.paper);
        assert!(matches!(st.error(), Some(Error::NoPaper)));
    }
}
