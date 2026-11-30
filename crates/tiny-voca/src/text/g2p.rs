//! The unknown-word model: letters in, CMUdict symbols out.
//!
//! Letter embeddings, a bidirectional GRU of two layers, and a CTC output layer
//! read greedily. The weights are in [`super::data::g2p`]. The convolution
//! block the reference can carry is absent from the shipped weights; a
//! checkpoint that has one is rejected at compile time rather than silently
//! skipping it.

use super::data::g2p;
use super::normalize::letters;
use crate::ops;

const _: () = assert!(
    g2p::CONVS == 0,
    "the forward pass here has no convolution block"
);

/// Columns of the output layer: the CTC blank plus one per symbol.
const OUTPUTS: usize = g2p::SYMBOLS.len() + 1;

fn letters() -> &'static [&'static str] {
    &g2p::LETTERS
}

/// The letter id the embedding is indexed by; 0 is the blank.
fn id_of(letter: char) -> Option<usize> {
    letters()
        .iter()
        .position(|candidate| *candidate == letter.to_string())
        .map(|index| index + 1)
}

/// The forward pass.
fn logits(letters_text: &str) -> Vec<f32> {
    let slots = g2p::SLOTS;
    let width = g2p::WIDTH;
    let hidden = g2p::HIDDEN;
    let ids: Vec<usize> = letters_text
        .chars()
        .map(|character| {
            id_of(character).unwrap_or_else(|| panic!("{character:?} is not a letter of the model"))
        })
        .collect();
    let frames = ids.len();
    if frames == 0 {
        return Vec::new();
    }
    let embedding = g2p::tensor("embed__weight").values();
    let slot = g2p::tensor("slot").values();
    // `x[t * slots + s] = embedding[id] + slot[s]`.
    let mut x = vec![0.0f32; frames * slots * width];
    for (frame, id) in ids.iter().enumerate() {
        for position in 0..slots {
            let source = id * width;
            let offset = (frame * slots + position) * width;
            for column in 0..width {
                x[offset + column] = embedding[source + column] + slot[position * width + column];
            }
        }
    }
    let rows = frames * slots;

    for layer in 0..g2p::LAYERS {
        let input = if layer == 0 { width } else { hidden * 2 };
        let mut directions: Vec<Vec<f32>> = Vec::with_capacity(2);
        for (suffix, reverse) in [("", false), ("_reverse", true)] {
            let weight_ih = g2p::tensor(&format!("gru__weight_ih_l{layer}{suffix}")).values();
            let weight_hh = g2p::tensor(&format!("gru__weight_hh_l{layer}{suffix}")).values();
            let bias_ih = g2p::tensor(&format!("gru__bias_ih_l{layer}{suffix}")).values();
            let bias_hh = g2p::tensor(&format!("gru__bias_hh_l{layer}{suffix}")).values();
            let mut inputs = vec![0.0f32; rows * hidden * 3];
            ops::linear(&x, rows, input, weight_ih, bias_ih, hidden * 3, &mut inputs);
            let mut out = vec![0.0f32; rows * hidden];
            let mut state = vec![0.0f32; hidden];
            let mut recurrent = vec![0.0f32; hidden * 3];
            let order: Vec<usize> = if reverse {
                (0..rows).rev().collect()
            } else {
                (0..rows).collect()
            };
            for step in order {
                // `recurrent = weight_hh @ state + bias_hh`.
                for gate in 0..hidden * 3 {
                    let row = &weight_hh[gate * hidden..(gate + 1) * hidden];
                    recurrent[gate] = ops::dot(row, &state) + bias_hh[gate];
                }
                let at = step * hidden;
                let in_at = step * hidden * 3;
                for unit in 0..hidden {
                    let reset = sigmoid(inputs[in_at + unit] + recurrent[unit]);
                    let update = sigmoid(inputs[in_at + hidden + unit] + recurrent[hidden + unit]);
                    let candidate = (inputs[in_at + 2 * hidden + unit]
                        + reset * recurrent[2 * hidden + unit])
                        .tanh();
                    state[unit] = (1.0 - update) * candidate + update * state[unit];
                }
                out[at..at + hidden].copy_from_slice(&state);
            }
            directions.push(out);
        }
        // The two directions side by side.
        let mut joined = vec![0.0f32; rows * hidden * 2];
        for row in 0..rows {
            let target = row * hidden * 2;
            joined[target..target + hidden]
                .copy_from_slice(&directions[0][row * hidden..(row + 1) * hidden]);
            joined[target + hidden..target + hidden * 2]
                .copy_from_slice(&directions[1][row * hidden..(row + 1) * hidden]);
        }
        x = joined;
    }

    let weight = g2p::tensor("out__weight").values();
    let bias = g2p::tensor("out__bias").values();
    debug_assert_eq!(g2p::tensor("out__weight").shape, &[OUTPUTS, hidden * 2]);
    debug_assert_eq!(g2p::tensor("out__bias").shape, &[OUTPUTS]);
    let mut out = vec![0.0f32; rows * OUTPUTS];
    ops::linear(&x, rows, hidden * 2, weight, bias, OUTPUTS, &mut out);
    out
}

fn sigmoid(value: f32) -> f32 {
    1.0 / (1.0 + (-value).exp())
}

/// The word reduced to the letters the model knows.
///
/// A letter that is only accented keeps its plain form; a letter that is a
/// different letter with a stroke or a ligature (`ß`, `æ`, `ø`) is dropped, as
/// the reference's decomposition leaves it outside the alphabet the model knows.
pub fn spellable(word: &str) -> String {
    let lower = word.to_lowercase();
    let mut out = String::new();
    for character in lower.chars() {
        if id_of(character).is_some() {
            out.push(character);
            continue;
        }
        if let Some(plain) = letters::unaccent(character) {
            for character in plain.chars() {
                if id_of(character).is_some() {
                    out.push(character);
                }
            }
        }
    }
    out.trim_matches('\'').to_string()
}

/// The model's reading of a word: symbols of [`super::data::g2p::SYMBOLS`].
pub fn predict(word: &str) -> Vec<&'static str> {
    let spelling = spellable(word);
    if spelling.is_empty() {
        return Vec::new();
    }
    let frames = logits(&spelling);
    let columns = OUTPUTS;
    let rows = frames.len() / columns;
    let mut out = Vec::new();
    let mut previous = 0usize;
    for row in 0..rows {
        let scores = &frames[row * columns..(row + 1) * columns];
        let mut best = 0usize;
        for (index, score) in scores.iter().enumerate() {
            if *score > scores[best] {
                best = index;
            }
        }
        if best != previous && best != 0 {
            out.push(g2p::SYMBOLS[best - 1]);
        }
        previous = best;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "reference-fixtures")]
    use std::path::Path;

    #[test]
    fn the_blob_holds_every_parameter() {
        let total: usize = g2p::TENSORS
            .iter()
            .map(|tensor| tensor.shape.iter().product::<usize>())
            .sum();
        assert_eq!(total, g2p::PARAMETERS);
        assert_eq!(g2p::PARAMETERS, 458_682);
    }

    #[test]
    fn an_accent_is_dropped_and_an_apostrophe_trimmed() {
        assert_eq!(spellable("café"), "cafe");
        assert_eq!(spellable("'ello'"), "ello");
        assert_eq!(spellable("naïve"), "naive");
        // A letter that is a different letter with a stroke is not "the same
        // letter with an accent", so it is dropped rather than expanded.
        assert_eq!(spellable("straße"), "strae");
        assert_eq!(spellable("søren"), "sren");
    }

    #[test]
    fn the_last_symbol_of_the_output_layer_can_be_chosen() {
        // Row 0 is the CTC blank; the 69 symbols follow it, so the layer has
        // 70 rows and the last of them (`ZH`) must be reachable.
        assert_eq!(predict("beige"), vec!["B", "EY1", "ZH"]);
        assert_eq!(predict("garage"), vec!["G", "ER0", "AA1", "ZH"]);
    }

    /// Compares against the reference's table of words the model produced a
    /// pronunciation for: the word and the symbols, one pair per row.
    #[test]
    #[cfg(feature = "reference-fixtures")]
    fn matches_the_reference_table() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("dev")
            .join("fixtures-dizione")
            .join("g2p.tsv");
        let table = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let mut compared = 0;
        let mut failures = Vec::new();
        for line in table.lines().skip(1) {
            if line.is_empty() {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            let (word, spelling, arpabet) = (fields[0], fields[1], fields[2]);
            if spellable(word) != spelling {
                failures.push(format!(
                    "{word}: spelling {:?} vs {spelling:?}",
                    spellable(word)
                ));
            }
            let got = predict(word).join(" ");
            if got != arpabet {
                failures.push(format!("{word}: {got:?} vs {arpabet:?}"));
            }
            compared += 1;
        }
        assert!(compared > 10, "only {compared} words");
        assert!(
            failures.is_empty(),
            "{} of {compared} words differ:\n  {}",
            failures.len(),
            failures.join("\n  ")
        );
    }
}
