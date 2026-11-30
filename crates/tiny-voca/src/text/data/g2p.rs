//! The unknown-word model's tables: letters in, CMUdict symbols out. The
//! arithmetic is in `text::g2p`.

/// Letters the model knows, in the order of the embedding rows: row 0 of the
/// embedding is the blank, so letter `i` of this list is row `i + 1`.
pub static LETTERS: [&str; 27] = [
    "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s",
    "t", "u", "v", "w", "x", "y", "z", "'",
];

/// The ARPABET symbols the output layer names.
pub static SYMBOLS: [&str; 69] = [
    "AA0", "AA1", "AA2", "AE0", "AE1", "AE2", "AH0", "AH1", "AH2", "AO0", "AO1", "AO2", "AW0",
    "AW1", "AW2", "AY0", "AY1", "AY2", "B", "CH", "D", "DH", "EH0", "EH1", "EH2", "ER0", "ER1",
    "ER2", "EY0", "EY1", "EY2", "F", "G", "HH", "IH0", "IH1", "IH2", "IY0", "IY1", "IY2", "JH",
    "K", "L", "M", "N", "NG", "OW0", "OW1", "OW2", "OY0", "OY1", "OY2", "P", "R", "S", "SH", "T",
    "TH", "UH0", "UH1", "UH2", "UW0", "UW1", "UW2", "V", "W", "Y", "Z", "ZH",
];

/// One matrix: where its floats start, and its shape.
#[derive(Clone, Copy, Debug)]
pub struct Tensor {
    pub name: &'static str,
    pub offset: usize,
    pub shape: &'static [usize],
}

impl Tensor {
    pub fn values(&self) -> &'static [f32] {
        let all = crate::text::data::g2p_values();
        let count: usize = self.shape.iter().product();
        &all[self.offset..self.offset + count]
    }
}

/// Every matrix, in the order the blob holds them.
pub static TENSORS: &[Tensor] = &[
    Tensor {
        name: "embed__weight",
        offset: 0,
        shape: &[28, 64],
    },
    Tensor {
        name: "slot",
        offset: 1792,
        shape: &[2, 64],
    },
    Tensor {
        name: "gru__weight_ih_l0",
        offset: 1920,
        shape: &[381, 64],
    },
    Tensor {
        name: "gru__weight_hh_l0",
        offset: 26304,
        shape: &[381, 127],
    },
    Tensor {
        name: "gru__bias_ih_l0",
        offset: 74691,
        shape: &[381],
    },
    Tensor {
        name: "gru__bias_hh_l0",
        offset: 75072,
        shape: &[381],
    },
    Tensor {
        name: "gru__weight_ih_l0_reverse",
        offset: 75453,
        shape: &[381, 64],
    },
    Tensor {
        name: "gru__weight_hh_l0_reverse",
        offset: 99837,
        shape: &[381, 127],
    },
    Tensor {
        name: "gru__bias_ih_l0_reverse",
        offset: 148224,
        shape: &[381],
    },
    Tensor {
        name: "gru__bias_hh_l0_reverse",
        offset: 148605,
        shape: &[381],
    },
    Tensor {
        name: "gru__weight_ih_l1",
        offset: 148986,
        shape: &[381, 254],
    },
    Tensor {
        name: "gru__weight_hh_l1",
        offset: 245760,
        shape: &[381, 127],
    },
    Tensor {
        name: "gru__bias_ih_l1",
        offset: 294147,
        shape: &[381],
    },
    Tensor {
        name: "gru__bias_hh_l1",
        offset: 294528,
        shape: &[381],
    },
    Tensor {
        name: "gru__weight_ih_l1_reverse",
        offset: 294909,
        shape: &[381, 254],
    },
    Tensor {
        name: "gru__weight_hh_l1_reverse",
        offset: 391683,
        shape: &[381, 127],
    },
    Tensor {
        name: "gru__bias_ih_l1_reverse",
        offset: 440070,
        shape: &[381],
    },
    Tensor {
        name: "gru__bias_hh_l1_reverse",
        offset: 440451,
        shape: &[381],
    },
    Tensor {
        name: "out__weight",
        offset: 440832,
        shape: &[70, 254],
    },
    Tensor {
        name: "out__bias",
        offset: 458612,
        shape: &[70],
    },
];

/// A matrix by name.
pub fn tensor(name: &str) -> &'static Tensor {
    TENSORS
        .iter()
        .find(|tensor| tensor.name == name)
        .unwrap_or_else(|| panic!("no tensor named {name:?}"))
}

pub const WIDTH: usize = 64;
pub const HIDDEN: usize = 127;
pub const SLOTS: usize = 2;
pub const LAYERS: usize = 2;
pub const CONVS: usize = 0;
pub const PARAMETERS: usize = 458682;
