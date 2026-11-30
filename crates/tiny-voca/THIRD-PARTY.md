# Third-party notices

This crate embeds data built from other people's work. That data is compiled
into the binary, so these notices have to be distributed with it; they are not
compiled in, and a binary built here does not carry them by itself.

## CMUdict — the pronunciation dictionary

`src/text/data/lexicon.tsv` is a dictionary built from CMUdict: one spelling and
its pronunciation per line, converted to the inventory phones this crate uses.
The pronunciations reach this crate through dizione's built lexicon; they come
from `cmudict.dict` at:

    repository  https://github.com/cmusphinx/cmudict
    commit      74790861f652b15e4ac49015a90074ad62a27690
    file        cmudict.dict (3,618,488 bytes)
    sha256      81917843c7f44ce2b094ac63873c2c7a4cf802040792c455ba3ca406891c3d22

    Copyright (C) 1993-2015 Carnegie Mellon University. All rights reserved.

    Redistribution and use in source and binary forms, with or without
    modification, are permitted provided that the following conditions
    are met:

    1. Redistributions of source code must retain the above copyright
       notice, this list of conditions and the following disclaimer.
       The contents of this file are deemed to be source code.

    2. Redistributions in binary form must reproduce the above copyright
       notice, this list of conditions and the following disclaimer in
       the documentation and/or other materials provided with the
       distribution.

    This work was supported in part by funding from the Defense Advanced
    Research Projects Agency, the Office of Naval Research and the National
    Science Foundation of the United States of America, and by member
    companies of the Carnegie Mellon Sphinx Speech Consortium. We acknowledge
    the contributions of many volunteers to the expansion and improvement of
    this dictionary.

    THIS SOFTWARE IS PROVIDED BY CARNEGIE MELLON UNIVERSITY ``AS IS'' AND
    ANY EXPRESSED OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO,
    THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR
    PURPOSE ARE DISCLAIMED.  IN NO EVENT SHALL CARNEGIE MELLON UNIVERSITY
    NOR ITS EMPLOYEES BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
    SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
    LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
    DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
    THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
    (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
    OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

## Wikipedia Homograph Data — the sense list

The sense list in `src/text/data/homographs.rs` comes from the Wikipedia
Homograph Data. So does the sense list that the hand-written
`src/text/data/homograph_fixes.txt` and `homograph_rules.txt` refer to.

    repository  https://github.com/google-research-datasets/WikipediaHomographData
    commit      8f008f021e88f8b71118a27ae655f1f3121162bc
    file        data/wordids.tsv
    license     Apache License 2.0

    Copyright Google Inc.

The full licence text is in [`LICENSE`](LICENSE) at the root of this
repository. The classifier's prior and its feature weights are not from this
dataset: they are dizione's, under the licence in the next section.

## dizione — the front end this port follows

Everything else under `src/text/data/` is dizione's: the hand-written tables
`abbreviations.txt`, `chat.txt`, `endings.txt`, `exceptions.txt`,
`function_words.txt`, `homograph_fixes.txt`, `homograph_rules.txt`,
`letters.txt`, `phrases.txt` and `units.txt`; the homograph classifier's prior
and feature weights in `homographs.rs`; and the letter-to-sound model in
`g2p.rs` and `g2p.bin`. `align.tsv` is dizione's built `align.json`, a table of
phone-to-letter-run log probabilities, written out as rows.

`homograph_fixes.txt` stays in the tree as the reference for how the senses are
said; the build does not read it, and it is not compiled in.

    dizione: text to phonemes for English
    Copyright 2026 Muhammed Nazeem
    https://github.com/n4ze3m/dizione
    License: Apache-2.0

Changes made: the arrays were copied out of `g2p.npz` into one flat
little-endian float32 blob with a manifest of offsets and shapes, and the JSON
homograph bundle was written out as Rust statics. The trained values are
unchanged.

## tiny-voca — the model

    tiny-voca: a 4.5M-parameter two-voice English text-to-speech model
    Copyright 2026 Muhammed Nazeem
    https://huggingface.co/n4ze3m/tiny-voca
    License: Apache-2.0

`src/weights/weights.bin` is the checkpoint converted to a flat float32 blob in
name order; the parameter values are unchanged. See [`NOTICE`](NOTICE).

## Training data of the model

The dataset tiny-voca was trained on is licensed CC BY 4.0. That licence covers
the dataset, not the trained weights. The dataset's title and authors are not
recorded in this repository; the attribution and the licence link are on the
model card:

    https://huggingface.co/n4ze3m/tiny-voca

A redistribution of this crate has to carry that attribution alongside these
notices.
