use crate::{Error, Result};

/// A physical medium. `printable_width` is the number of head dots that land
/// on media; the rest of the 384-dot row stays white.
#[derive(Clone, Copy, Debug)]
pub struct Paper {
    pub name: &'static str,
    pub width_mm: f32,
    pub printable_width: usize,
    pub label_height: usize,
    pub gap: usize,
}

impl Paper {
    pub fn printable(&self) -> usize {
        let dots = if self.printable_width == 0 {
            (self.width_mm * 8.0) as usize
        } else {
            self.printable_width
        };
        dots.min(384)
    }

    pub fn is_label(&self) -> bool {
        self.label_height > 0
    }

    pub fn by_name(name: &str) -> Result<Self> {
        match name {
            "roll58" | "roll-58" | "58" => Ok(ROLL_58),
            "roll50" | "roll-50" | "50" => Ok(ROLL_50),
            "roll40" | "roll-40" | "40" => Ok(ROLL_40),
            "roll30" | "roll-30" | "30" => Ok(ROLL_30),
            "label50x30" | "50x30" => Ok(LABEL_50X30),
            "label40x30" | "40x30" => Ok(LABEL_40X30),
            "label30x20" | "30x20" => Ok(LABEL_30X20),
            other => Err(Error::Unsupported(format!("unknown paper {other:?}"))),
        }
    }
}

pub const ROLL_58: Paper = Paper {
    name: "roll58",
    width_mm: 58.0,
    printable_width: 384,
    label_height: 0,
    gap: 0,
};

pub const ROLL_50: Paper = Paper {
    name: "roll50",
    width_mm: 50.0,
    printable_width: 384,
    label_height: 0,
    gap: 0,
};

pub const ROLL_40: Paper = Paper {
    name: "roll40",
    width_mm: 40.0,
    printable_width: 320,
    label_height: 0,
    gap: 0,
};

pub const ROLL_30: Paper = Paper {
    name: "roll30",
    width_mm: 30.0,
    printable_width: 240,
    label_height: 0,
    gap: 0,
};

pub const LABEL_50X30: Paper = Paper {
    name: "label50x30",
    width_mm: 50.0,
    printable_width: 384,
    label_height: 240,
    gap: 16,
};

pub const LABEL_40X30: Paper = Paper {
    name: "label40x30",
    width_mm: 40.0,
    printable_width: 320,
    label_height: 240,
    gap: 16,
};

pub const LABEL_30X20: Paper = Paper {
    name: "label30x20",
    width_mm: 30.0,
    printable_width: 240,
    label_height: 160,
    gap: 16,
};
