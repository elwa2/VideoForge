//! The homograph table: which sense of a word spelled alike is meant.
//!
//! The classifier weights are the ones the reference was trained with.

/// One reading of a word.
#[derive(Clone, Copy, Debug)]
pub struct Sense {
    pub id: &'static str,
    /// How the sense takes sentence stress: `v` a verb, `n` a noun, `o` other.
    pub role: &'static str,
    pub phones: &'static str,
}

/// A linear classifier over the neighbouring words.
#[derive(Clone, Copy, Debug)]
pub struct Model {
    /// `noun-verb` for the pooled model, `senses` for one of its own.
    pub kind: &'static str,
    /// One bias per sense (one entry when the sense is a role).
    pub bias: &'static [f64],
    /// One weight table per sense; empty when the sense is a role.
    pub weights: &'static [&'static [(&'static str, f64)]],
}

/// Every reading of one spelling.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub word: &'static str,
    pub senses: &'static [Sense],
    pub model: Model,
}

/// The bias of the pooled model that decides the verb reading.
pub const POOLED_BIAS: f64 = -2.0459;

/// The feature weights every noun-or-verb word shares.
/// The pooled feature weights, one per feature name. The values are the ones
/// the classifier was trained with, so a short decimal here is a weight and not
/// an approximation of a mathematical constant.
#[allow(clippy::approx_constant)]
pub static POOLED: &[(&str, f64)] = &[
    ("cap", -2.3791),
    ("first", -0.0013),
    ("tn1=ADV", 0.0326),
    ("tn1=BE", -1.9895),
    ("tn1=CAP", 0.829),
    ("tn1=CONJ", -0.3262),
    ("tn1=DET", 2.2059),
    ("tn1=ED", -0.5811),
    ("tn1=HAVE", -0.5379),
    ("tn1=LY", 1.5112),
    ("tn1=OBJ", 7.4895),
    ("tn1=POS", 2.2855),
    ("tn1=POSS", 5.0781),
    ("tn1=PREP", -0.9661),
    ("tn1=PUNCT", -0.699),
    ("tn1=S", -0.5612),
    ("tn1=SUBJ", 1.5861),
    ("tn1=TO", -0.518),
    ("tn1=W", -0.2529),
    ("tn1n2=CAP+CAP", -1.067),
    ("tn1n2=CAP+PREP", 0.2951),
    ("tn1n2=CAP+PUNCT", -0.0392),
    ("tn1n2=CAP+TO", 0.244),
    ("tn1n2=CAP+W", -0.6209),
    ("tn1n2=CONJ+W", -0.8776),
    ("tn1n2=DET+S", 0.4925),
    ("tn1n2=DET+SUBJ", -0.3513),
    ("tn1n2=DET+W", 1.5442),
    ("tn1n2=ED+PREP", -0.3539),
    ("tn1n2=ING+PUNCT", -0.4339),
    ("tn1n2=LY+PREP", 0.4924),
    ("tn1n2=PREP+DET", 0.3162),
    ("tn1n2=PREP+S", -0.7325),
    ("tn1n2=PUNCT+CAP", 0.0839),
    ("tn1n2=PUNCT+CONJ", -0.1019),
    ("tn1n2=PUNCT+ED", 0.0468),
    ("tn1n2=PUNCT+PREP", -0.1972),
    ("tn1n2=PUNCT+W", -0.2283),
    ("tn1n2=S+DET", -0.2897),
    ("tn1n2=S+PUNCT", -0.1665),
    ("tn1n2=S+TO", 0.4195),
    ("tn1n2=S+W", -0.2766),
    ("tn1n2=SUBJ+PUNCT", 0.2412),
    ("tn1n2=TO+DET", -0.7581),
    ("tn1n2=W+DET", 0.843),
    ("tn1n2=W+PUNCT", -0.2504),
    ("tn1n2=W+S", 0.6466),
    ("tn1n2=W+TO", -0.0649),
    ("tn1n2=W+W", 0.6605),
    ("tn2=ADV", 0.2338),
    ("tn2=BE", -1.5298),
    ("tn2=ED", -0.537),
    ("tn2=HAVE", -0.6655),
    ("tn2=LY", -0.1787),
    ("tn2=MODAL", -1.4938),
    ("tn2=POS", 0.5558),
    ("tn2=PUNCT", -0.4414),
    ("tn2=S", 0.2707),
    ("tn2=SUBJ", -0.5764),
    ("tn2=TO", 0.4385),
    ("tn2=W", 0.2501),
    ("tp1=<s>", -0.5995),
    ("tp1=ADV", 0.5648),
    ("tp1=BE", -1.5174),
    ("tp1=CONJ", 0.5358),
    ("tp1=DET", -3.0969),
    ("tp1=DO", 1.2311),
    ("tp1=ED", -1.2476),
    ("tp1=HAVE", -0.8374),
    ("tp1=ING", -2.0053),
    ("tp1=LY", 1.1058),
    ("tp1=MODAL", 6.171),
    ("tp1=NEG", 0.7247),
    ("tp1=NUM", -0.7705),
    ("tp1=POS", -1.4653),
    ("tp1=POSS", -3.4859),
    ("tp1=PREP", -2.7183),
    ("tp1=S", 1.4298),
    ("tp1=SUBJ", 4.7497),
    ("tp1=TO", 4.4197),
    ("tp1=W", -1.6407),
    ("tp1n1=<s>+CAP", -0.5351),
    ("tp1n1=<s>+PUNCT", 0.0968),
    ("tp1n1=ADV+PREP", 0.4385),
    ("tp1n1=CAP+CAP", 0.1395),
    ("tp1n1=CAP+PUNCT", -0.3045),
    ("tp1n1=CONJ+CAP", 0.2994),
    ("tp1n1=CONJ+PREP", -0.0389),
    ("tp1n1=CONJ+S", 0.0089),
    ("tp1n1=CONJ+SUBJ", 0.0221),
    ("tp1n1=CONJ+W", -0.2556),
    ("tp1n1=DET+CONJ", -0.9335),
    ("tp1n1=DET+DET", 0.4123),
    ("tp1n1=DET+PREP", -0.3091),
    ("tp1n1=DET+S", 0.722),
    ("tp1n1=LY+PREP", 1.0064),
    ("tp1n1=LY+PUNCT", -0.6799),
    ("tp1n1=PUNCT+PREP", -0.0484),
    ("tp1n1=PUNCT+PUNCT", 0.0138),
    ("tp1n1=PUNCT+S", -0.3554),
    ("tp1n1=PUNCT+W", -0.828),
    ("tp1n1=S+PREP", 0.0226),
    ("tp1n1=S+PUNCT", -0.8279),
    ("tp1n1=S+S", 0.278),
    ("tp1n1=TO+CONJ", 0.6379),
    ("tp1n1=TO+PREP", 0.3896),
    ("tp1n1=W+CONJ", 0.1217),
    ("tp1n1=W+DET", -0.2229),
    ("tp1n1=W+PREP", -0.172),
    ("tp1n1=W+PUNCT", -1.2626),
    ("tp1n1=W+TO", 0.0798),
    ("tp2=<s>", -0.4257),
    ("tp2=ADV", 0.4309),
    ("tp2=BE", -0.5828),
    ("tp2=CAP", 0.1227),
    ("tp2=CONJ", 0.3637),
    ("tp2=DET", -1.5678),
    ("tp2=DO", 0.9146),
    ("tp2=ED", -0.3802),
    ("tp2=HAVE", -0.3374),
    ("tp2=ING", -0.4404),
    ("tp2=MODAL", 2.9652),
    ("tp2=NUM", -0.994),
    ("tp2=PREP", -0.4665),
    ("tp2=PUNCT", -0.0086),
    ("tp2=S", 0.6809),
    ("tp2=SUBJ", 0.7849),
    ("tp2=TO", 1.1335),
    ("tp2=W", -0.0177),
    ("tp2p1=<s>+<s>", -0.0558),
    ("tp2p1=<s>+S", 2.2948),
    ("tp2p1=ADV+PREP", 2.5939),
    ("tp2p1=BE+ADV", -0.1237),
    ("tp2p1=CAP+CAP", 0.0169),
    ("tp2p1=CAP+S", -0.6684),
    ("tp2p1=CONJ+CAP", 0.8386),
    ("tp2p1=DET+ADV", -1.5337),
    ("tp2p1=DET+LY", -0.051),
    ("tp2p1=DET+PUNCT", -1.2407),
    ("tp2p1=DET+S", 1.4817),
    ("tp2p1=DET+W", 0.8899),
    ("tp2p1=DO+NEG", 3.196),
    ("tp2p1=HAVE+W", -0.4077),
    ("tp2p1=POSS+S", 0.2465),
    ("tp2p1=PREP+CAP", -0.0257),
    ("tp2p1=PREP+DET", -0.7828),
    ("tp2p1=PUNCT+DET", 0.6797),
    ("tp2p1=PUNCT+W", -0.1968),
    ("tp2p1=S+ADV", 1.7247),
    ("tp2p1=S+DET", 2.1968),
    ("tp2p1=S+LY", 0.3408),
    ("tp2p1=SUBJ+BE", -0.0894),
    ("tp2p1=TO+DET", -0.185),
    ("tp2p1=TO+LY", 0.2195),
    ("tp2p1=W+PUNCT", -0.6525),
    ("tp2p1=W+TO", -0.4806),
    ("tp2p1=W+W", -0.3634),
];

/// Words whose regular -s form is a homograph too.
pub static PLURAL_BASES: &[&str] = &[
    "abstract",
    "addict",
    "advocate",
    "affiliate",
    "aggregate",
    "alternate",
    "animate",
    "appropriate",
    "approximate",
    "articulate",
    "associate",
    "attribute",
    "blessed",
    "buffet",
    "combine",
    "compact",
    "compound",
    "conduct",
    "conflict",
    "conglomerate",
    "conjugate",
    "conscript",
    "console",
    "consort",
    "construct",
    "consummate",
    "contest",
    "contract",
    "contrast",
    "converse",
    "convert",
    "convict",
    "coordinate",
    "decrease",
    "defect",
    "degenerate",
    "delegate",
    "deliberate",
    "desert",
    "deviate",
    "discard",
    "discharge",
    "discount",
    "document",
    "duplicate",
    "elaborate",
    "entrance",
    "escort",
    "estimate",
    "expatriate",
    "exploit",
    "export",
    "expose",
    "extract",
    "fragment",
    "frequent",
    "graduate",
    "impact",
    "implant",
    "implement",
    "import",
    "incense",
    "incline",
    "increase",
    "increment",
    "initiate",
    "insert",
    "instrument",
    "insult",
    "interchange",
    "intimate",
    "invert",
    "invite",
    "laminate",
    "learned",
    "moderate",
    "moped",
    "object",
    "ornament",
    "overthrow",
    "perfect",
    "perfume",
    "permit",
    "pervert",
    "pigment",
    "postulate",
    "precipitate",
    "predicate",
    "present",
    "produce",
    "project",
    "protest",
    "rebel",
    "record",
    "recount",
    "refund",
    "refuse",
    "reject",
    "resume",
    "retard",
    "separate",
    "subject",
    "subordinate",
    "supplement",
    "suspect",
    "syndicate",
    "tear",
    "transplant",
    "transport",
    "upset",
];

/// Every homograph, sorted by spelling.
pub static WORDS: &[Entry] = &[
    Entry {
        word: "abstract",
        senses: &[
            Sense {
                id: "adj-nou",
                role: "n",
                phones: "ˈæ b s t ɹ æ k t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "æ b s t ɹ ˈæ k t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-1.4232],
            weights: &[],
        },
    },
    Entry {
        word: "abuse",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ɐ b j ˈuː s",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɐ b j ˈuː z",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.2386],
            weights: &[&[("tn1=PREP", -0.0354), ("w=of", -0.125)]],
        },
    },
    Entry {
        word: "abuses",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ɐ b j ˈuː s ᵻ z",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɐ b j ˈuː z ᵻ z",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[
                ("tn1=CAP", 0.4892),
                ("tn1=PREP", -0.1999),
                ("tp1=S", -0.7026),
                ("w=her", 0.8644),
                ("w=in", -2.7782),
                ("w=of", -0.2066),
                ("w=on", 0.5553),
            ]],
        },
    },
    Entry {
        word: "addict",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈæ d ɪ k t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɐ d ˈɪ k t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[],
        },
    },
    Entry {
        word: "advocate",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈæ d v ə k ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ˈæ d v ə k ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.4232],
            weights: &[&[
                ("n1=for", 0.7444),
                ("n1=of", -0.4639),
                ("tn1=W", 0.4732),
                ("tp2p1=W+CONJ", 1.0504),
                ("w=such", 0.286),
            ]],
        },
    },
    Entry {
        word: "affect",
        senses: &[
            Sense {
                id: "nou-psy",
                role: "o",
                phones: "ˈæ f ɛ k t",
            },
            Sense {
                id: "affect",
                role: "o",
                phones: "ɐ f ˈɛ k t",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, 2.1135],
            weights: &[
                &[],
                &[
                    ("tn1=DET", 0.8624),
                    ("tn1=W", 0.9653),
                    ("tn2=W", 1.32),
                    ("w=positive", -1.064),
                    ("w=processing", -1.0641),
                    ("w=to", -0.5173),
                    ("w=with", -1.5969),
                ],
            ],
        },
    },
    Entry {
        word: "affiliate",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ɐ f ˈɪ l ɪ ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɐ f ˈɪ l ɪ ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.2702],
            weights: &[&[("tn1=CAP", -0.0366), ("tp1=CAP", -1.4108)]],
        },
    },
    Entry {
        word: "aged",
        senses: &[
            Sense {
                id: "adj",
                role: "n",
                phones: "ˈeɪ dʒ ɪ d",
            },
            Sense {
                id: "aged",
                role: "o",
                phones: "ˈeɪ dʒ d",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, 1.8989],
            weights: &[
                &[],
                &[
                    ("p2=,", -0.4261),
                    ("tn1=NUM", 1.8997),
                    ("tn2=W", -1.6882),
                    ("tp1=PUNCT", 1.0739),
                    ("tp2=PUNCT", -0.0192),
                ],
            ],
        },
    },
    Entry {
        word: "aggregate",
        senses: &[
            Sense {
                id: "adj-nou",
                role: "n",
                phones: "ˈæ ɡ ɹ ə ɡ ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ˈæ ɡ ɹ ə ɡ eɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.1582],
            weights: &[&[
                ("tn1=PREP", 0.0221),
                ("tn1=PUNCT", 1.6356),
                ("w=on", -0.6165),
            ]],
        },
    },
    Entry {
        word: "alternate",
        senses: &[
            Sense {
                id: "adj-nou",
                role: "n",
                phones: "ˈɔː l t ɚ n ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ˈɔː l t ɚ n ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[("tn1=PREP", 1.9202), ("tn1=S", -0.5842), ("tn1=W", -0.5308)]],
        },
    },
    Entry {
        word: "analyses",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ɐ n ˈæ l ɪ s ˌiː z",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ˈæ n ə l ˌaɪ z ᵻ z",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[
                ("tn1=PREP", -0.0544),
                ("tn1=W", 0.2106),
                ("tn2=S", 0.4328),
                ("tp1=W", 0.0076),
                ("tp2p1=PUNCT+DET", 0.1538),
                ("w=and", 0.5906),
                ("w=of", -0.9975),
                ("w=the", 1.9568),
                ("w=to", -1.303),
            ]],
        },
    },
    Entry {
        word: "animate",
        senses: &[
            Sense {
                id: "adj-nou",
                role: "n",
                phones: "ˈæ n ɪ m ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ˈæ n ɪ m ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.756],
            weights: &[&[
                ("n2=.", 0.2447),
                ("tp1n1=PUNCT+PUNCT", 2.8412),
                ("tp2=CONJ", 0.2856),
                ("w=and", 1.4201),
                ("w=inanimate", -1.0124),
                ("w=nouns", -2.7755),
                ("w=the", 0.0564),
            ]],
        },
    },
    Entry {
        word: "appropriate",
        senses: &[
            Sense {
                id: "adj",
                role: "n",
                phones: "ɐ p ɹ ˈoʊ p ɹ ɪ ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɐ p ɹ ˈoʊ p ɹ ɪ ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-1.2222],
            weights: &[&[("w=and", -0.6521), ("w=the", -0.4891)]],
        },
    },
    Entry {
        word: "approximate",
        senses: &[
            Sense {
                id: "adj-nou",
                role: "n",
                phones: "ɐ p ɹ ˈɑː k s ɪ m ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɐ p ɹ ˈɑː k s ɪ m ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[("w=to", 0.5854)]],
        },
    },
    Entry {
        word: "articulate",
        senses: &[
            Sense {
                id: "adj",
                role: "n",
                phones: "ɑːɹ t ˈɪ k j ʊ l ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɑːɹ t ˈɪ k j ʊ l ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.2485],
            weights: &[&[
                ("tn1=DET", 1.5659),
                ("tn2=S", 0.1389),
                ("tp1=W", 0.938),
                ("tp2=DET", 0.3182),
                ("w=rather", 1.1517),
                ("w=the", 0.1256),
                ("w=to", 1.4538),
            ]],
        },
    },
    Entry {
        word: "associate",
        senses: &[
            Sense {
                id: "adj-nou",
                role: "n",
                phones: "ɐ s ˈoʊ s ɪ ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɐ s ˈoʊ s ɪ ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.0377],
            weights: &[&[
                ("p1=to", -0.0505),
                ("tp1=TO", -0.0001),
                ("w=to", -1.1947),
                ("w=with", 3.3409),
            ]],
        },
    },
    Entry {
        word: "attribute",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈæ t ɹ ɪ b j ˌuː t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɐ t ɹ ˈɪ b j uː t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[
                ("tn1=DET", 0.1997),
                ("w=of", 0.6248),
                ("w=people", 0.9925),
                ("w=to", 2.9715),
            ]],
        },
    },
    Entry {
        word: "august",
        senses: &[
            Sense {
                id: "adj",
                role: "n",
                phones: "ɔː ɡ ˈʌ s t",
            },
            Sense {
                id: "august",
                role: "o",
                phones: "ˈɔː ɡ ə s t",
            },
            Sense {
                id: "nam",
                role: "o",
                phones: "ˈaʊ ɡ ʊ s t",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[-1.0989, 0.0, -0.9983],
            weights: &[
                &[("cap", -3.3198)],
                &[
                    ("cap", 2.0546),
                    ("p1=in", 0.2391),
                    ("tn1=CAP", -0.7363),
                    ("tn1=NUM", 0.9208),
                    ("tn1=PUNCT", 0.6581),
                    ("tn1=W", -1.6522),
                    ("tp1=CAP", -2.5493),
                    ("tp1=PREP", 0.8633),
                    ("tp1=W", -0.1918),
                    ("w=a", -0.5888),
                    ("w=to", 0.099),
                ],
                &[
                    ("cap", -0.9461),
                    ("p1=in", -0.3846),
                    ("tn1=CAP", 0.4667),
                    ("tn1=NUM", -0.3512),
                    ("tn1=PUNCT", -0.7681),
                    ("tn1=W", 0.2433),
                    ("tp1=CAP", 2.3558),
                    ("tp1=PREP", -0.7542),
                    ("tp1=W", 0.6002),
                    ("w=a", 0.5688),
                    ("w=is", 0.5984),
                    ("w=to", -0.1947),
                ],
            ],
        },
    },
    Entry {
        word: "axes",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈæ k s iː z",
            },
            Sense {
                id: "nou-vrb",
                role: "o",
                phones: "ˈæ k s ᵻ z",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, 0.0],
            weights: &[
                &[],
                &[
                    ("n1=,", 1.9447),
                    ("n1=.", -0.0002),
                    ("n1=of", -0.9912),
                    ("n2=the", -0.4257),
                    ("p1=with", -0.5326),
                    ("tn1=CONJ", 1.6081),
                    ("tn1=PREP", -0.5018),
                    ("tn1n2=PUNCT+</s>", -0.3212),
                    ("tn1n2=W+PREP", 0.0485),
                    ("tn2=PREP", 0.1236),
                    ("tn2=PUNCT", -0.128),
                    ("tn2=W", -0.2739),
                    ("tp1=W", -0.0554),
                    ("tp1n1=W+PUNCT", -1.043),
                    ("tp2=PREP", -0.3958),
                    ("tp2p1=DET+W", -0.6666),
                    ("tp2p1=PUNCT+W", -0.0423),
                    ("w=a", -0.5673),
                    ("w=and", 0.4178),
                    ("w=are", -1.0853),
                    ("w=battle", 0.4046),
                    ("w=been", 1.1459),
                    ("w=found", 0.3953),
                    ("w=hand", 1.4434),
                    ("w=of", -0.0181),
                    ("w=stone", 0.7517),
                    ("w=three", -0.0084),
                    ("w=were", 0.4546),
                    ("w=with", -0.2894),
                ],
            ],
        },
    },
    Entry {
        word: "bass",
        senses: &[
            Sense {
                id: "bass",
                role: "o",
                phones: "b ˈeɪ s",
            },
            Sense {
                id: "corp",
                role: "o",
                phones: "b ˈæ s",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, -2.463],
            weights: &[
                &[],
                &[
                    ("cap", 0.4053),
                    ("n1=,", 1.0512),
                    ("tn1=W", -0.8322),
                    ("tn2=W", 3.7946),
                    ("tp1n1=W+PUNCT", 0.9143),
                    ("tp2p1=CONJ+W", 1.1261),
                    ("w=on", -0.2952),
                ],
            ],
        },
    },
    Entry {
        word: "blessed",
        senses: &[
            Sense {
                id: "adj",
                role: "n",
                phones: "b l ˈɛ s ɪ d",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "b l ˈɛ s t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[3.8304],
            weights: &[&[
                ("tn1=CAP", -1.5734),
                ("tn1=CONJ", 1.8327),
                ("tn1=PREP", 3.4327),
                ("tn1n2=CAP+CAP", -0.5754),
                ("tn2=S", -0.3107),
                ("tp1=BE", 0.335),
                ("w=the", -0.4856),
            ]],
        },
    },
    Entry {
        word: "bologna",
        senses: &[
            Sense {
                id: "geo",
                role: "o",
                phones: "b ə l ˈoʊ n j ə",
            },
            Sense {
                id: "bologna",
                role: "o",
                phones: "b ə l ˈoʊ n i",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, 0.0],
            weights: &[&[], &[("cap", -4.4773)]],
        },
    },
    Entry {
        word: "bow",
        senses: &[
            Sense {
                id: "nou-knot",
                role: "o",
                phones: "b ˈoʊ",
            },
            Sense {
                id: "nou-ship",
                role: "o",
                phones: "b ˈaʊ",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, 0.0],
            weights: &[
                &[],
                &[
                    ("cap", -1.1189),
                    ("n1=.", 0.1451),
                    ("n2=</s>", 0.166),
                    ("n2=stern", 0.8309),
                    ("n2=the", -0.1985),
                    ("p1=a", -0.8012),
                    ("p1=bulbous", 0.0001),
                    ("p1=the", 0.9125),
                    ("p2=,", -1.3116),
                    ("p2=in", 0.0408),
                    ("p2=of", -0.9055),
                    ("tn1=PUNCT", -0.832),
                    ("tn1=W", 1.1978),
                    ("tn1n2=PUNCT+</s>", 0.1795),
                    ("tn2=</s>", 0.3013),
                    ("tn2=ING", 0.7026),
                    ("tn2=PREP", -0.0871),
                    ("tn2=W", -0.0161),
                    ("tp1n1=DET+W", 0.0476),
                    ("tp1n1=W+PREP", 1.1761),
                    ("tp2p1=S+PREP", 0.1517),
                    ("tp2p1=W+DET", 1.1324),
                    ("w=a", 0.1062),
                    ("w=and", -0.1183),
                    ("w=arrow", -0.5654),
                    ("w=began", -0.145),
                    ("w=bulbous", 0.026),
                    ("w=by", -0.1991),
                    ("w=her", 1.2871),
                    ("w=stern", 0.1539),
                    ("w=to", 0.1322),
                    ("w=two", 0.171),
                    ("w=with", -0.5472),
                ],
            ],
        },
    },
    Entry {
        word: "buffet",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "b ə f ˈeɪ",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "b ˈʌ f ɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[("cap", 1.535), ("tn1=PUNCT", 2.016)]],
        },
    },
    Entry {
        word: "celtic",
        senses: &[
            Sense {
                id: "adj-nou-sports",
                role: "o",
                phones: "s ˈɛ l t ɪ k",
            },
            Sense {
                id: "celtic",
                role: "o",
                phones: "k ˈɛ l t ɪ k",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, 0.0],
            weights: &[
                &[],
                &[
                    ("n1=\"", -0.3944),
                    ("p1=for", -0.4006),
                    ("tn1=CAP", 1.3551),
                    ("tn1=PREP", -1.1369),
                    ("tn1=PUNCT", -0.092),
                    ("tn1=S", 1.0933),
                    ("tn1=W", 0.679),
                    ("tn1n2=PUNCT+</s>", -0.4472),
                    ("tn1n2=PUNCT+PUNCT", -0.3461),
                    ("tn1n2=S+W", -0.9009),
                    ("tn2=CONJ", 0.3047),
                    ("tn2=PUNCT", 0.8833),
                    ("tp1=DET", 0.2659),
                    ("tp1=PREP", -0.3465),
                    ("tp1n1=DET+W", 0.9212),
                    ("tp2=CAP", -0.6507),
                    ("tp2=DET", 0.3479),
                    ("w=as", -0.7458),
                    ("w=at", -0.2145),
                    ("w=his", -0.8049),
                    ("w=league", -0.9908),
                    ("w=of", 1.6415),
                    ("w=with", -0.1941),
                ],
            ],
        },
    },
    Entry {
        word: "close",
        senses: &[
            Sense {
                id: "adj-nou",
                role: "n",
                phones: "k l ˈoʊ s",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "k l ˈoʊ z",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[
                ("n1=.", 0.1493),
                ("n1=to", -0.0028),
                ("n2=</s>", 0.3607),
                ("p1=the", 0.6636),
                ("p2=at", 0.2526),
                ("tn1=PREP", 0.2561),
                ("tn1=TO", -0.5417),
                ("tn1=W", -0.1547),
                ("tn1n2=PREP+DET", 0.1611),
                ("tn1n2=PUNCT+</s>", 0.1836),
                ("tn2=</s>", 0.4755),
                ("tp1=DET", 2.7533),
                ("w=at", 3.6621),
            ]],
        },
    },
    Entry {
        word: "combine",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "k ˈɑː m b aɪ n",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "k ə m b ˈaɪ n",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[4.8159],
            weights: &[&[("tp1=DET", 0.5897)]],
        },
    },
    Entry {
        word: "compact",
        senses: &[
            Sense {
                id: "adj-nou",
                role: "n",
                phones: "k ˈɑː m p æ k t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "k ə m p ˈæ k t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-1.4258],
            weights: &[],
        },
    },
    Entry {
        word: "compound",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "k ˈɑː m p aʊ n d",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "k ə m p ˈaʊ n d",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[("tn1=DET", 0.307)]],
        },
    },
    Entry {
        word: "compress",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "k ˈɑː m p ɹ ɛ s",
            },
            Sense {
                id: "compress",
                role: "o",
                phones: "k ə m p ɹ ˈɛ s",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, 1.7188],
            weights: &[
                &[],
                &[
                    ("cap", -0.7845),
                    ("p1=to", 0.1723),
                    ("tn1=DET", 0.6114),
                    ("tn2=W", 1.2931),
                    ("tp1=PUNCT", -0.1787),
                    ("tp1=TO", 0.9235),
                    ("w=and", 0.5191),
                    ("w=in", -0.3431),
                ],
            ],
        },
    },
    Entry {
        word: "conduct",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "k ˈɑː n d ə k t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "k ə n d ˈʌ k t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.887],
            weights: &[&[
                ("n2=,", 0.9176),
                ("tn1=W", 2.0793),
                ("tn2=PUNCT", 0.1754),
                ("w=and", 0.4426),
                ("w=to", 1.2826),
            ]],
        },
    },
    Entry {
        word: "confines",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "k ˈɑː n f aɪ n z",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "k ə n f ˈaɪ n z",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.7004],
            weights: &[&[
                ("p2=<s>", 0.2753),
                ("tp2=<s>", 0.6297),
                ("tp2p1=<s>+CAP", 0.6949),
                ("w=a", 1.3904),
            ]],
        },
    },
    Entry {
        word: "conflict",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "k ˈɑː n f l ɪ k t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "k ə n f l ˈɪ k t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[],
        },
    },
    Entry {
        word: "conglomerate",
        senses: &[
            Sense {
                id: "adj-nou",
                role: "n",
                phones: "k ə ŋ ɡ l ˈɑː m ɚ ɹ ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "k ə ŋ ɡ l ˈɑː m ɚ ɹ ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-1.3141],
            weights: &[],
        },
    },
    Entry {
        word: "conjugate",
        senses: &[
            Sense {
                id: "adj-nou",
                role: "n",
                phones: "k ˈɑː n dʒ ə ɡ ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "k ˈɑː n dʒ ə ɡ ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.3299],
            weights: &[],
        },
    },
    Entry {
        word: "conscript",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "k ˈɑː n s k ɹ ɪ p t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "k ə n s k ɹ ˈɪ p t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[("tn2=PUNCT", -0.1715)]],
        },
    },
    Entry {
        word: "console",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "k ˈɑː n s oʊ l",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "k ə n s ˈoʊ l",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.3017],
            weights: &[],
        },
    },
    Entry {
        word: "consort",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "k ˈɑː n s ɔːɹ t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "k ə n s ˈɔːɹ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-1.0312],
            weights: &[],
        },
    },
    Entry {
        word: "construct",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "k ˈɑː n s t ɹ ə k t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "k ə n s t ɹ ˈʌ k t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[2.9231],
            weights: &[&[("tn1=S", 0.4748)]],
        },
    },
    Entry {
        word: "consummate",
        senses: &[
            Sense {
                id: "adj",
                role: "n",
                phones: "k ˈɑː n s ə m ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "k ˈɑː n s ə m ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[
                ("p2=and", 0.4225),
                ("tp1=CAP", 0.8112),
                ("tp2p1=CONJ+CAP", 0.5906),
                ("w=that", 0.1432),
            ]],
        },
    },
    Entry {
        word: "content",
        senses: &[
            Sense {
                id: "adj-nou-vrb",
                role: "o",
                phones: "k ə n t ˈɛ n t",
            },
            Sense {
                id: "nou",
                role: "n",
                phones: "k ˈɑː n t ɛ n t",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, 3.7839],
            weights: &[&[], &[("tp1=W", 0.0003)]],
        },
    },
    Entry {
        word: "contest",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "k ˈɑː n t ɛ s t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "k ə n t ˈɛ s t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[("tp2=W", 0.3988), ("w=to", 0.0215)]],
        },
    },
    Entry {
        word: "contract",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "k ˈɑː n t ɹ æ k t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "k ə n t ɹ ˈæ k t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[("w=a", -0.5108), ("w=and", 0.4768)]],
        },
    },
    Entry {
        word: "contrast",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "k ˈɑː n t ɹ æ s t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "k ə n t ɹ ˈæ s t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[],
        },
    },
    Entry {
        word: "converse",
        senses: &[
            Sense {
                id: "adj-nou",
                role: "n",
                phones: "k ˈɑː n v ɚ s",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "k ə n v ˈɜː s",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[1.1591],
            weights: &[&[
                ("n1=.", 0.0093),
                ("n2=</s>", 0.0138),
                ("tn1=PREP", 1.8614),
                ("tn1=PUNCT", 0.6872),
                ("tn1n2=PUNCT+</s>", 0.0335),
                ("tp1=W", 1.4599),
                ("tp2=W", 0.9733),
                ("w=and", 0.3024),
            ]],
        },
    },
    Entry {
        word: "convert",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "k ˈɑː n v ɚ t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "k ə n v ˈɜː t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[2.8394],
            weights: &[&[
                ("tp1=CAP", -1.706),
                ("tp2=S", 0.8561),
                ("w=a", -0.235),
                ("w=into", 1.0107),
                ("w=to", 0.647),
            ]],
        },
    },
    Entry {
        word: "convict",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "k ˈɑː n v ɪ k t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "k ə n v ˈɪ k t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[],
        },
    },
    Entry {
        word: "coordinate",
        senses: &[
            Sense {
                id: "adj-nou",
                role: "n",
                phones: "k oʊ ˈɔːɹ d ɪ n ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "k oʊ ˈɔːɹ d ɪ n ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[1.2383],
            weights: &[&[
                ("tn1=PUNCT", 0.4302),
                ("w=and", 1.7973),
                ("w=helped", 0.5834),
                ("w=to", 0.3208),
            ]],
        },
    },
    Entry {
        word: "correlate",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "k ˈɔː ɹ əl ə t",
            },
            Sense {
                id: "nou-vrb",
                role: "o",
                phones: "k ˈɔː ɹ ə l ˌeɪ t",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, 0.847],
            weights: &[
                &[],
                &[
                    ("n1=in", -1.5399),
                    ("n1=with", 0.9018),
                    ("p1=neural", -0.0085),
                    ("tn1=W", 0.5253),
                    ("tp1=W", -1.1368),
                    ("w=neural", -0.5861),
                    ("w=not", 0.2444),
                    ("w=to", 2.0844),
                    ("w=with", 1.7693),
                ],
            ],
        },
    },
    Entry {
        word: "decrease",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "d ˈiː k ɹ iː s",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "d ᵻ k ɹ ˈiː s",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[1.8055],
            weights: &[&[
                ("n1=in", -0.0154),
                ("tn1=W", 0.6988),
                ("tp2=W", 0.2771),
                ("w=and", 1.2818),
                ("w=pressure", 0.5654),
            ]],
        },
    },
    Entry {
        word: "defect",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "d ˈiː f ɛ k t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "d ᵻ f ˈɛ k t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[("tn1=PUNCT", 0.4175), ("tp1=W", -0.4394), ("w=to", 1.3903)]],
        },
    },
    Entry {
        word: "degenerate",
        senses: &[
            Sense {
                id: "adj-nou",
                role: "n",
                phones: "d ᵻ dʒ ˈɛ n ɚ ɹ ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "d ᵻ dʒ ˈɛ n ɚ ɹ ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[("tp1=S", 3.1339)]],
        },
    },
    Entry {
        word: "delegate",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "d ˈɛ l ə ɡ ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "d ˈɛ l ə ɡ ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[],
        },
    },
    Entry {
        word: "deliberate",
        senses: &[
            Sense {
                id: "adj",
                role: "n",
                phones: "d ᵻ l ˈɪ b ɚ ɹ ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "d ᵻ l ˈɪ b ɚ ɹ ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.8233],
            weights: &[],
        },
    },
    Entry {
        word: "desert",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "d ˈɛ z ɚ t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "d ᵻ z ˈɜː t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-2.3],
            weights: &[],
        },
    },
    Entry {
        word: "deviate",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "d ˈiː v ɪ ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "d ˈiː v ɪ ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[4.456],
            weights: &[&[("tn1=PREP", 2.2926)]],
        },
    },
    Entry {
        word: "diagnoses",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "d aɪə ɡ n ˈoʊ s i z",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "d aɪə ɡ n ˈoʊ s ᵻ z",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.5346],
            weights: &[&[
                ("tn2=PREP", 0.9903),
                ("tp2=DET", 0.0485),
                ("tp2=S", 0.0895),
                ("tp2=W", -0.21),
            ]],
        },
    },
    Entry {
        word: "diffuse",
        senses: &[
            Sense {
                id: "adj",
                role: "n",
                phones: "d ɪ f j ˈuː s",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "d ɪ f j ˈuː z",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[
                ("n2=the", 0.8518),
                ("tn1=PREP", 1.7933),
                ("tn1=W", -0.7432),
                ("w=its", -0.8957),
                ("w=membranes", 0.8939),
                ("w=to", 2.1772),
            ]],
        },
    },
    Entry {
        word: "discard",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "d ˈɪ s k ɑːɹ d",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "d ɪ s k ˈɑːɹ d",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[3.2689],
            weights: &[&[("tp1=PUNCT", 1.6935)]],
        },
    },
    Entry {
        word: "discharge",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "d ˈɪ s tʃ ɑːɹ dʒ",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "d ɪ s tʃ ˈɑːɹ dʒ",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[
                ("p1=and", 0.0457),
                ("w=and", 0.6339),
                ("w=sea", 1.0031),
                ("w=the", 0.647),
                ("w=to", 0.5898),
            ]],
        },
    },
    Entry {
        word: "discount",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "d ˈɪ s k aʊ n t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "d ɪ s k ˈaʊ n t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-1.0279],
            weights: &[],
        },
    },
    Entry {
        word: "document",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "d ˈɑː k j ʊ m ə n t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "d ˈɑː k j ʊ m ˌɛ n t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[("tn1=S", 0.2065), ("w=to", 1.7204)]],
        },
    },
    Entry {
        word: "dove",
        senses: &[
            Sense {
                id: "dove",
                role: "o",
                phones: "d ˈʌ v",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "d ˈoʊ v",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, -1.6196],
            weights: &[
                &[],
                &[
                    ("tn1=PREP", 1.9864),
                    ("tn1=PUNCT", -0.2724),
                    ("tn1n2=PREP+DET", 0.3933),
                    ("tp1=DET", -0.847),
                    ("tp1=PUNCT", -0.1945),
                    ("w=the", -0.7337),
                ],
            ],
        },
    },
    Entry {
        word: "duplicate",
        senses: &[
            Sense {
                id: "adj-nou",
                role: "n",
                phones: "d ˈuː p l ɪ k ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "d ˈuː p l ɪ k ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[("tn2=S", -0.369), ("w=and", -0.4913), ("w=the", -0.5299)]],
        },
    },
    Entry {
        word: "elaborate",
        senses: &[
            Sense {
                id: "adj",
                role: "n",
                phones: "ɪ l ˈæ b ɚ ɹ ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɪ l ˈæ b ɚ ɹ ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-1.7982],
            weights: &[],
        },
    },
    Entry {
        word: "entrance",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɛ n t ɹ ə n s",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɛ n t ɹ ˈæ n s",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.0253],
            weights: &[],
        },
    },
    Entry {
        word: "escort",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɛ s k ɔːɹ t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɛ s k ˈɔːɹ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[("w=to", 0.2512)]],
        },
    },
    Entry {
        word: "estimate",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɛ s t ɪ m ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ˈɛ s t ɪ m ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.8174],
            weights: &[&[("n1=of", -0.0954), ("w=and", 0.9096), ("w=million", 0.0228)]],
        },
    },
    Entry {
        word: "excuse",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ɛ k s k j ˈuː s",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɛ k s k j ˈuː z",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[],
        },
    },
    Entry {
        word: "expatriate",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ɛ k s p ˈeɪ t ɹ ɪ ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɛ k s p ˈeɪ t ɹ ɪ ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.8968],
            weights: &[],
        },
    },
    Entry {
        word: "exploit",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɛ k s p l ɔɪ t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɛ k s p l ˈɔɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[2.292],
            weights: &[&[("tn1=W", 1.4139)]],
        },
    },
    Entry {
        word: "export",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɛ k s p oːɹ t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɛ k s p ˈoːɹ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[("tn2=CAP", 1.1816), ("w=to", 1.5427)]],
        },
    },
    Entry {
        word: "expose",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˌɛ k s p oʊ z ˈeɪ",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɛ k s p ˈoʊ z",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[4.8197],
            weights: &[&[("tn1=S", 1.2553)]],
        },
    },
    Entry {
        word: "extract",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɛ k s t ɹ æ k t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɛ k s t ɹ ˈæ k t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[1.2617],
            weights: &[&[("tn1=S", 0.8543), ("w=to", 0.3602)]],
        },
    },
    Entry {
        word: "fragment",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "f ɹ ˈæ ɡ m ə n t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "f ɹ æ ɡ m ˈɛ n t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[],
        },
    },
    Entry {
        word: "frequent",
        senses: &[
            Sense {
                id: "adj",
                role: "n",
                phones: "f ɹ ˈiː k w ə n t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "f ɹ ɪ k w ˈɛ n t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-1.3123],
            weights: &[],
        },
    },
    Entry {
        word: "graduate",
        senses: &[
            Sense {
                id: "adj-nou",
                role: "n",
                phones: "ɡ ɹ ˈæ dʒ uː ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɡ ɹ ˈæ dʒ uː ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[
                ("tn1=W", -1.4364),
                ("tn2=PREP", -0.0919),
                ("w=and", -0.2704),
            ]],
        },
    },
    Entry {
        word: "house",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "h ˈaʊ s",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "h ˈaʊ z",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[],
        },
    },
    Entry {
        word: "impact",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɪ m p æ k t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɪ m p ˈæ k t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.4225],
            weights: &[],
        },
    },
    Entry {
        word: "implant",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɪ m p l æ n t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɪ m p l ˈæ n t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[("w=others", 0.3373)]],
        },
    },
    Entry {
        word: "implement",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɪ m p l ə m ə n t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ˈɪ m p l ə m ˌɛ n t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[2.4252],
            weights: &[&[("tn1=W", 0.2051), ("w=and", 0.5111)]],
        },
    },
    Entry {
        word: "import",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɪ m p oːɹ t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɪ m p ˈoːɹ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[("w=from", 0.0728), ("w=to", 0.8431)]],
        },
    },
    Entry {
        word: "incense",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɪ n s ɛ n s",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɪ n s ˈɛ n s",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-2.2693],
            weights: &[],
        },
    },
    Entry {
        word: "incline",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɪ ŋ k l aɪ n",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɪ ŋ k l ˈaɪ n",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[("tn1n2=TO+W", 1.5038), ("tp1=W", 1.2796)]],
        },
    },
    Entry {
        word: "increase",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɪ ŋ k ɹ iː s",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɪ ŋ k ɹ ˈiː s",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[1.672],
            weights: &[&[
                ("tn1=PREP", -0.3878),
                ("tn1=W", 1.3402),
                ("tn2=W", 0.5638),
                ("tp2=W", 0.7385),
                ("w=and", 0.1276),
            ]],
        },
    },
    Entry {
        word: "increment",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɪ ŋ k ɹ ə m ə n t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ˈɪ ŋ k ɹ ə m ˌɛ n t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[
                ("p1=then", 0.8303),
                ("tp1=ADV", 0.3399),
                ("tp2p1=S+S", 0.6282),
                ("w=then", 0.6473),
            ]],
        },
    },
    Entry {
        word: "initiate",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ɪ n ˈɪ ʃ ɪ ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɪ n ˈɪ ʃ ɪ ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[3.3647],
            weights: &[],
        },
    },
    Entry {
        word: "insert",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɪ n s ɜː t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɪ n s ˈɜː t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[2.6477],
            weights: &[&[
                ("cap", 3.3561),
                ("n1=,", 1.7937),
                ("p1=,", 0.131),
                ("tp1=CAP", -0.6906),
                ("tp1=PUNCT", 0.1015),
                ("w=a", -0.9248),
                ("w=and", 0.2643),
                ("w=are", 0.3226),
                ("w=is", -0.8648),
                ("w=or", 0.9148),
            ]],
        },
    },
    Entry {
        word: "instrument",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɪ n s t ɹ ə m ə n t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ˈɪ n s t ɹ ə m ˌɛ n t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-1.5123],
            weights: &[],
        },
    },
    Entry {
        word: "insult",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɪ n s ʌ l t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɪ n s ˈʌ l t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[("tn1=CAP", 0.7639), ("w=to", 0.245)]],
        },
    },
    Entry {
        word: "interchange",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɪ n t ɚ tʃ ˌeɪ n dʒ",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ˌɪ n t ɚ tʃ ˈeɪ n dʒ",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.1171],
            weights: &[],
        },
    },
    Entry {
        word: "intimate",
        senses: &[
            Sense {
                id: "adj",
                role: "n",
                phones: "ˈɪ n t ɪ m ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ˈɪ n t ɪ m ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-1.2482],
            weights: &[],
        },
    },
    Entry {
        word: "intrigue",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɪ n t ɹ ɪ ɡ",
            },
            Sense {
                id: "nou-vrb",
                role: "o",
                phones: "ɪ n t ɹ ˈiː ɡ",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, -2.2022],
            weights: &[
                &[],
                &[
                    ("p1=to", 0.4253),
                    ("tn1=PUNCT", -1.3016),
                    ("tn2=PUNCT", 1.7017),
                    ("tp1=TO", 1.4468),
                    ("tp1=W", -0.3776),
                    ("tp2=DET", 0.1606),
                    ("w=of", -1.0977),
                ],
            ],
        },
    },
    Entry {
        word: "invalid",
        senses: &[
            Sense {
                id: "adj",
                role: "n",
                phones: "ɪ n v ˈæ l ɪ d",
            },
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɪ n v əl ɪ d",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, -2.2695],
            weights: &[
                &[],
                &[
                    ("cap", 0.5383),
                    ("n2=the", 0.227),
                    ("p2=a", 1.4097),
                    ("tn2=W", -0.6494),
                    ("tp1=BE", -0.5924),
                    ("tp1=DET", 2.9202),
                    ("tp1=POSS", 0.0335),
                    ("tp1n1=DET+PREP", 0.5838),
                    ("tp1n1=DET+PUNCT", 0.9869),
                    ("tp1n1=DET+W", -1.4506),
                    ("tp1n1=POSS+W", 0.7722),
                    ("tp2=W", 0.226),
                    ("tp2p1=W+POSS", 0.695),
                    ("w=he", 0.0229),
                    ("w=her", 0.203),
                    ("w=to", 0.5427),
                ],
            ],
        },
    },
    Entry {
        word: "invert",
        senses: &[
            Sense {
                id: "adj-nou",
                role: "n",
                phones: "ˈɪ n v ɚ t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɪ n v ˈɜː t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[2.5922],
            weights: &[&[
                ("cap", 0.5552),
                ("n1=sugar", -0.9297),
                ("tp1=PUNCT", 0.8629),
                ("tp2=W", 0.5131),
                ("w=a", -0.7931),
                ("w=as", 0.8548),
                ("w=of", 1.6477),
                ("w=sugar", -0.5558),
            ]],
        },
    },
    Entry {
        word: "invite",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɪ n v aɪ t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɪ n v ˈaɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[2.2544],
            weights: &[&[
                ("tn1=W", 0.8134),
                ("tn2=S", 0.2035),
                ("tn2=W", -0.0514),
                ("w=and", 0.2557),
            ]],
        },
    },
    Entry {
        word: "isolate",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈaɪ s əl ə t",
            },
            Sense {
                id: "isolate",
                role: "o",
                phones: "ˈaɪ s ə l ˌeɪ t",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, 0.0],
            weights: &[
                &[],
                &[
                    ("p1=to", 0.9665),
                    ("p2=a", -0.0169),
                    ("tn1=DET", 1.3071),
                    ("tn1=PREP", -0.1644),
                    ("tn1=S", 0.3905),
                    ("tn2=S", 0.393),
                    ("tn2=W", 0.4537),
                    ("tp1=TO", 0.0843),
                    ("tp1=W", -2.5788),
                    ("tp2=DET", -1.1791),
                    ("tp2=W", 0.5774),
                    ("w=from", 0.2089),
                    ("w=in", 0.3103),
                    ("w=they", 0.4931),
                    ("w=to", 2.0333),
                    ("w=with", -0.0693),
                ],
            ],
        },
    },
    Entry {
        word: "jesus",
        senses: &[
            Sense {
                id: "jesus",
                role: "o",
                phones: "dʒ ˈiː z ə s",
            },
            Sense {
                id: "es",
                role: "o",
                phones: "h eɪ s ˈuː s",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, -3.7371],
            weights: &[
                &[],
                &[
                    ("tp1n1=W+CAP", 2.0292),
                    ("w=for", 1.3986),
                    ("w=of", -0.1475),
                ],
            ],
        },
    },
    Entry {
        word: "job",
        senses: &[
            Sense {
                id: "bible",
                role: "o",
                phones: "dʒ ˈoʊ b",
            },
            Sense {
                id: "job",
                role: "o",
                phones: "dʒ ˈɑː b",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, 1000000.0],
            weights: &[],
        },
    },
    Entry {
        word: "laminate",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "l ˈæ m ɪ n ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "l ˈæ m ɪ n ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.3864],
            weights: &[],
        },
    },
    Entry {
        word: "lead",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "l ˈɛ d",
            },
            Sense {
                id: "nou-vrb",
                role: "o",
                phones: "l ˈiː d",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, 1.2397],
            weights: &[
                &[],
                &[
                    ("first", -0.0302),
                    ("n1=roles", 0.0475),
                    ("n1=to", 1.244),
                    ("p1=<s>", -0.0211),
                    ("p1=the", 1.5303),
                    ("tn1=BE", -3.0491),
                    ("tn1=DET", 0.4039),
                    ("tn1=ED", -0.0013),
                    ("tn1=TO", 0.0953),
                    ("tn1=W", 0.7875),
                    ("tn2=PUNCT", 0.8273),
                    ("tn2=W", 0.1367),
                    ("tp1=<s>", -0.1429),
                    ("tp1=PREP", -0.5247),
                    ("tp1n1=CAP+PUNCT", -1.6296),
                    ("tp2=DET", 0.0248),
                    ("tp2=PREP", 0.2708),
                    ("tp2p1=<s>+<s>", -0.0138),
                    ("w=of", -1.4478),
                    ("w=red", -0.3899),
                    ("w=roles", 0.0134),
                    ("w=the", 0.2734),
                    ("w=to", 0.5064),
                    ("w=were", -0.2525),
                ],
            ],
        },
    },
    Entry {
        word: "learned",
        senses: &[
            Sense {
                id: "adj",
                role: "n",
                phones: "l ˈɜː n ɪ d",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "l ˈɜː n d",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[5.3875],
            weights: &[&[
                ("tn1=S", -0.0131),
                ("tn1=W", 0.237),
                ("tn1n2=S+PREP", -0.0747),
                ("tp1=DET", 1.5177),
                ("w=and", -0.6358),
                ("w=it", 0.235),
                ("w=the", 0.558),
            ]],
        },
    },
    Entry {
        word: "live",
        senses: &[
            Sense {
                id: "adj",
                role: "n",
                phones: "l ˈaɪ v",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "l ˈɪ v",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.5332],
            weights: &[&[
                ("n1=in", 2.1724),
                ("tn1=LY", 0.0986),
                ("tn1=PREP", 0.4525),
                ("tn1=W", -0.3904),
                ("tn2=PREP", -0.2527),
                ("tn2=W", 0.0514),
                ("tp2=CAP", 0.1566),
                ("w=in", 1.8919),
                ("w=two", 0.9876),
            ]],
        },
    },
    Entry {
        word: "lives",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "l ˈaɪ v z",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "l ˈɪ v z",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[2.4926],
            weights: &[&[
                ("n1=in", 1.099),
                ("n1=on", 0.3569),
                ("p2=<s>", 0.1897),
                ("tn1=PREP", 0.9524),
                ("tp2=<s>", 0.6529),
                ("tp2=DET", 2.5636),
                ("tp2=S", -0.5611),
                ("w=in", 0.6375),
                ("w=of", -0.5849),
                ("w=sisters", -0.4628),
                ("w=their", -0.6091),
                ("w=where", 0.4337),
                ("w=with", 0.3457),
            ]],
        },
    },
    Entry {
        word: "mate",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "m ˈɑː t eɪ",
            },
            Sense {
                id: "mate",
                role: "o",
                phones: "m ˈeɪ t",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, 3.7842],
            weights: &[],
        },
    },
    Entry {
        word: "minute",
        senses: &[
            Sense {
                id: "adj",
                role: "n",
                phones: "m aɪ n ˈuː t",
            },
            Sense {
                id: "minute",
                role: "o",
                phones: "m ˈɪ n ɪ t",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, 2.3994],
            weights: &[
                &[],
                &[
                    ("tn1=W", -0.7621),
                    ("tp1=PUNCT", 2.0219),
                    ("tp1=W", 0.9849),
                    ("tp1n1=DET+W", -0.9854),
                    ("tp1n1=PREP+W", -2.6316),
                    ("w=is", -1.3055),
                    ("w=the", 0.0011),
                ],
            ],
        },
    },
    Entry {
        word: "misuse",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "m ɪ s j ˈuː s",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "m ɪ s j ˈuː z",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[("tn1=PREP", -0.7173), ("tn1=W", 0.7709), ("w=of", -0.5362)]],
        },
    },
    Entry {
        word: "mobile",
        senses: &[
            Sense {
                id: "mobile",
                role: "o",
                phones: "m ˈoʊ b əl",
            },
            Sense {
                id: "geo",
                role: "o",
                phones: "m oʊ b ˈiː l",
            },
            Sense {
                id: "nou-art",
                role: "o",
                phones: "m ˈoʊ b iː l",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[3.3899, -3.3899, -1000000.0],
            weights: &[
                &[
                    ("cap", -0.8729),
                    ("tn1=PUNCT", -0.228),
                    ("tn1=W", 0.2457),
                    ("tp1=PREP", -0.0274),
                    ("tp2=CAP", -1.0705),
                    ("w=of", -0.0162),
                    ("w=the", 0.0059),
                ],
                &[
                    ("cap", 0.8729),
                    ("tn1=PUNCT", 0.228),
                    ("tn1=W", -0.2457),
                    ("tp1=PREP", 0.0274),
                    ("tp2=CAP", 1.0705),
                    ("w=of", 0.0162),
                    ("w=the", -0.0059),
                ],
                &[],
            ],
        },
    },
    Entry {
        word: "moderate",
        senses: &[
            Sense {
                id: "adj-nou",
                role: "n",
                phones: "m ˈɑː d ɚ ɹ ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "m ˈɑː d ɚ ɹ ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-2.0892],
            weights: &[&[("tp2=W", -1.4834)]],
        },
    },
    Entry {
        word: "moped",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "m ˈoʊ p ɛ d",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "m ˈoʊ p t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.6152],
            weights: &[],
        },
    },
    Entry {
        word: "mouth",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "m ˈaʊ θ",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "m ˈaʊ ð",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[],
        },
    },
    Entry {
        word: "nestle",
        senses: &[
            Sense {
                id: "nam",
                role: "o",
                phones: "n ˈɛ s l i",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "n ˈɛ s əl",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, 0.821],
            weights: &[
                &[],
                &[
                    ("cap", -4.8328),
                    ("p2=<s>", -0.4082),
                    ("tn1=PREP", 0.0083),
                    ("tn1n2=PREP+DET", 0.0343),
                    ("tp1=S", 0.1924),
                    ("tp2=<s>", -2.2373),
                    ("w=and", 0.1986),
                ],
            ],
        },
    },
    Entry {
        word: "object",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɑː b dʒ ɛ k t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ə b dʒ ˈɛ k t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.0958],
            weights: &[],
        },
    },
    Entry {
        word: "ornament",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈɔːɹ n ə m ə n t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ˈɔːɹ n ə m ˌɛ n t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.605],
            weights: &[&[("tp1=CONJ", -0.2638)]],
        },
    },
    Entry {
        word: "overthrow",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈoʊ v ɚ θ ɹ ˌoʊ",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ˌoʊ v ɚ θ ɹ ˈoʊ",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[("w=and", 0.0392), ("w=to", 2.3046)]],
        },
    },
    Entry {
        word: "pasty",
        senses: &[
            Sense {
                id: "adj",
                role: "n",
                phones: "p ˈeɪ s t i",
            },
            Sense {
                id: "nou",
                role: "n",
                phones: "p ˈæ s t i",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, 0.265],
            weights: &[
                &[],
                &[
                    ("cap", 0.0961),
                    ("n2=.", -0.8336),
                    ("p1=the", 1.07),
                    ("tn1=W", -1.2005),
                    ("tn2=W", -0.731),
                    ("tp1=CAP", 2.3366),
                    ("tp1=DET", 1.4056),
                    ("tp1=PUNCT", 0.0692),
                    ("tp2=BE", -0.2509),
                    ("tp2=DET", 1.7276),
                    ("w=is", -0.1915),
                    ("w=products", -0.0998),
                    ("w=the", 0.401),
                ],
            ],
        },
    },
    Entry {
        word: "perfect",
        senses: &[
            Sense {
                id: "adj",
                role: "n",
                phones: "p ˈɜː f ɛ k t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "p ɚ f ˈɛ k t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.791],
            weights: &[],
        },
    },
    Entry {
        word: "perfume",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "p ˈɜː f j uː m",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "p ɚ f j ˈuː m",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.1505],
            weights: &[],
        },
    },
    Entry {
        word: "permit",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "p ˈɜː m ɪ t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "p ɚ m ˈɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[1.6055],
            weights: &[&[("tp1=S", 0.9875), ("w=of", 0.1926)]],
        },
    },
    Entry {
        word: "pervert",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "p ˈɜː v ɚ t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "p ɚ v ˈɜː t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[("w=the", 0.8871)]],
        },
    },
    Entry {
        word: "pigment",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "p ˈɪ ɡ m ə n t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "p ɪ ɡ m ˈɛ n t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.8014],
            weights: &[],
        },
    },
    Entry {
        word: "polish",
        senses: &[
            Sense {
                id: "geo",
                role: "o",
                phones: "p ˈoʊ l ɪ ʃ",
            },
            Sense {
                id: "polish",
                role: "o",
                phones: "p ˈɑː l ɪ ʃ",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, 0.0],
            weights: &[
                &[],
                &[
                    ("cap", -4.2652),
                    ("p2=<s>", -0.3353),
                    ("tn1=W", -0.3047),
                    ("tp2=<s>", -0.2069),
                ],
            ],
        },
    },
    Entry {
        word: "postulate",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "p ˈɑː s tʃ əl ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "p ˈɑː s tʃ ə l ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.5313],
            weights: &[&[("tp1=S", 0.8861)]],
        },
    },
    Entry {
        word: "precipitate",
        senses: &[
            Sense {
                id: "adj-nou",
                role: "n",
                phones: "p ɹ ɪ s ˈɪ p ɪ ɾ ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "p ɹ ɪ s ˈɪ p ɪ t ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[1.6847],
            weights: &[&[
                ("tn1=W", 1.4355),
                ("w=a", -0.5385),
                ("w=and", 1.4685),
                ("w=barium", 0.3849),
                ("w=that", -1.2313),
            ]],
        },
    },
    Entry {
        word: "predicate",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "p ɹ ˈɛ d ɪ k ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "p ɹ ˈɛ d ɪ k ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.5296],
            weights: &[],
        },
    },
    Entry {
        word: "present",
        senses: &[
            Sense {
                id: "adj-nou",
                role: "n",
                phones: "p ɹ ˈɛ z ə n t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "p ɹ ᵻ z ˈɛ n t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.3451],
            weights: &[&[("w=in", -0.7651), ("w=with", 0.9538)]],
        },
    },
    Entry {
        word: "produce",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "p ɹ ˈoʊ d uː s",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "p ɹ ə d ˈuː s",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[3.2498],
            weights: &[],
        },
    },
    Entry {
        word: "progress",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "p ɹ ˈɑː ɡ ɹ ɛ s",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "p ɹ ə ɡ ɹ ˈɛ s",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[
                ("n2=the", 0.6779),
                ("tn1=PREP", -1.0081),
                ("tn1=PUNCT", 0.2195),
                ("tn2=DET", 1.6529),
                ("tp1=S", 0.4983),
                ("tp1n1=S+PUNCT", 2.3993),
                ("w=as", 0.4898),
            ]],
        },
    },
    Entry {
        word: "project",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "p ɹ ˈɑː dʒ ɛ k t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "p ɹ ə dʒ ˈɛ k t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[],
        },
    },
    Entry {
        word: "protest",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "p ɹ ˈoʊ t ɛ s t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "p ɹ ə t ˈɛ s t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[],
        },
    },
    Entry {
        word: "ravel",
        senses: &[
            Sense {
                id: "nam",
                role: "o",
                phones: "ɹ ə v ˈɛ l",
            },
            Sense {
                id: "nou",
                role: "n",
                phones: "ɹ ˈæ v əl",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, -2.4847],
            weights: &[&[], &[("cap", -1.846)]],
        },
    },
    Entry {
        word: "read",
        senses: &[
            Sense {
                id: "past",
                role: "o",
                phones: "ɹ ˈɛ d",
            },
            Sense {
                id: "present",
                role: "o",
                phones: "ɹ ˈiː d",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, 0.3195],
            weights: &[
                &[],
                &[
                    ("cap", 1.1231),
                    ("n1=the", 0.2502),
                    ("n2=the", -0.4753),
                    ("n2=write", 0.1929),
                    ("p1=also", -0.5193),
                    ("p1=he", -0.049),
                    ("p1=to", 0.6309),
                    ("p2=,", -1.888),
                    ("tn1=DET", 0.4086),
                    ("tn1=PREP", -0.6246),
                    ("tn2=ADV", 1.6577),
                    ("tn2=CAP", -0.5068),
                    ("tn2=S", 0.4909),
                    ("tp1=BE", -1.9933),
                    ("tp1=MODAL", 1.342),
                    ("tp1=SUBJ", -1.2926),
                    ("tp1=TO", 1.4452),
                    ("tp1=W", 0.0334),
                    ("tp1n1=PUNCT+W", -0.5571),
                    ("tp2=BE", -0.8439),
                    ("tp2=MODAL", 0.8244),
                    ("tp2=PREP", 0.1362),
                    ("tp2p1=DO+NEG", 0.087),
                    ("tp2p1=SUBJ+ADV", -0.6786),
                    ("w=a", 0.0215),
                    ("w=and", 0.0657),
                    ("w=as", 0.2383),
                    ("w=be", -0.4351),
                    ("w=by", -0.139),
                    ("w=he", -0.4189),
                    ("w=its", 0.5206),
                    ("w=on", -0.6018),
                    ("w=the", -0.151),
                    ("w=to", 0.1999),
                    ("w=write", 0.11),
                ],
            ],
        },
    },
    Entry {
        word: "reading",
        senses: &[
            Sense {
                id: "en",
                role: "o",
                phones: "ɹ ˈiː d ɪ ŋ",
            },
            Sense {
                id: "geo",
                role: "o",
                phones: "ɹ ˈɛ d ɪ ŋ",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, -3.5824],
            weights: &[&[], &[("cap", 6.2904)]],
        },
    },
    Entry {
        word: "rebel",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ɹ ˈɛ b əl",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɹ ᵻ b ˈɛ l",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.0121],
            weights: &[],
        },
    },
    Entry {
        word: "record",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ɹ ˈɛ k ɚ d",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɹ ᵻ k ˈɔːɹ d",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[],
        },
    },
    Entry {
        word: "recount",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ɹ ˈiː k aʊ n t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɹ ᵻ k ˈaʊ n t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[1.4237],
            weights: &[&[
                ("tn1n2=PREP+DET", 0.3032),
                ("tp2=PREP", 1.75),
                ("w=from", 0.1584),
                ("w=he", 0.0186),
                ("w=of", 1.8627),
            ]],
        },
    },
    Entry {
        word: "refund",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ɹ ˈiː f ʌ n d",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɹ ᵻ f ˈʌ n d",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[],
        },
    },
    Entry {
        word: "refuse",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ɹ ˈɛ f j uː s",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɹ ᵻ f j ˈuː z",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[2.3718],
            weights: &[&[
                ("cap", 0.4878),
                ("n1=to", 1.4828),
                ("tn1=PUNCT", 0.7423),
                ("tn1=TO", 1.5402),
                ("tn1=W", -0.4851),
                ("tn2=CAP", 0.4415),
                ("tp1=PUNCT", 0.795),
                ("w=the", 1.0147),
            ]],
        },
    },
    Entry {
        word: "reject",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ɹ ˈiː dʒ ɛ k t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɹ ᵻ dʒ ˈɛ k t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[3.7819],
            weights: &[&[("tn2=CAP", 0.2139), ("w=the", 0.2116)]],
        },
    },
    Entry {
        word: "rerelease",
        senses: &[
            Sense {
                id: "rerelease",
                role: "o",
                phones: "ɹ ˈiə ɹ ə l ˌiː s",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɹ ˌiə ɹ ə l ˈiː s",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, -2.1165],
            weights: &[
                &[],
                &[
                    ("p1=to", 1.9787),
                    ("tn1=PREP", -0.6945),
                    ("tn1=PUNCT", -0.1691),
                    ("tp1=DET", -0.2498),
                    ("tp1=TO", 1.2617),
                    ("w=a", -0.1369),
                    ("w=the", -1.1077),
                    ("w=to", 2.0792),
                ],
            ],
        },
    },
    Entry {
        word: "resume",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ɹ ˈɛ z ə m ˌeɪ",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɹ ᵻ z ˈuː m",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[3.202],
            weights: &[&[("tn1=ING", 0.2006)]],
        },
    },
    Entry {
        word: "retard",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ɹ ˈiː t ɑːɹ d",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ɹ ᵻ t ˈɑːɹ d",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[2.9004],
            weights: &[&[
                ("tn1=W", 1.9878),
                ("tp1=PUNCT", -0.0618),
                ("tp1=W", 1.1149),
                ("tp2=W", 0.6665),
                ("w=a", -0.6521),
            ]],
        },
    },
    Entry {
        word: "rodeo",
        senses: &[
            Sense {
                id: "geo",
                role: "o",
                phones: "ɹ oʊ d ˈeɪ oʊ",
            },
            Sense {
                id: "rodeo",
                role: "o",
                phones: "ɹ ˈoʊ d ɪ ˌoʊ",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, 3.3466],
            weights: &[
                &[],
                &[
                    ("n1=,", -0.4021),
                    ("p1=del", -1.4939),
                    ("tp2p1=CAP+W", -1.5572),
                    ("w=del", -0.0945),
                ],
            ],
        },
    },
    Entry {
        word: "row",
        senses: &[
            Sense {
                id: "1",
                role: "o",
                phones: "ɹ ˈoʊ",
            },
            Sense {
                id: "2",
                role: "o",
                phones: "ɹ ˈaʊ",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, -1000000.0],
            weights: &[],
        },
    },
    Entry {
        word: "sake",
        senses: &[
            Sense {
                id: "jp",
                role: "o",
                phones: "s ˈɑː k eɪ",
            },
            Sense {
                id: "sake",
                role: "o",
                phones: "s ˈeɪ k",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, -1.5781],
            weights: &[
                &[],
                &[
                    ("p2=for", 2.086),
                    ("tp1=PREP", -0.1808),
                    ("w=are", -0.1788),
                    ("w=for", 3.697),
                ],
            ],
        },
    },
    Entry {
        word: "separate",
        senses: &[
            Sense {
                id: "adj",
                role: "n",
                phones: "s ˈɛ p ɚ ɹ ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "s ˈɛ p ɚ ɹ ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.1908],
            weights: &[],
        },
    },
    Entry {
        word: "sow",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "s ˈaʊ",
            },
            Sense {
                id: "sow",
                role: "o",
                phones: "s ˈoʊ",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, 0.0],
            weights: &[
                &[],
                &[
                    ("cap", -1.0132),
                    ("n1=,", 0.1666),
                    ("p1=to", 0.0266),
                    ("p2=the", -0.4073),
                    ("tn1=S", -0.1982),
                    ("tn1=W", 0.4926),
                    ("tn1n2=PUNCT+PUNCT", -1.267),
                    ("tn2=PREP", 0.2795),
                    ("tn2=S", 0.9062),
                    ("tn2=W", 0.3987),
                    ("tp1=CAP", -0.0118),
                    ("tp1=CONJ", 0.4021),
                    ("tp1=DET", -2.3168),
                    ("tp1=PUNCT", -0.3474),
                    ("tp1=SUBJ", 1.3059),
                    ("tp1=TO", 2.559),
                    ("tp1=W", -0.3511),
                    ("w=in", 0.4334),
                    ("w=plow", 0.0525),
                    ("w=reap", 1.1023),
                ],
            ],
        },
    },
    Entry {
        word: "subject",
        senses: &[
            Sense {
                id: "adj-nou",
                role: "n",
                phones: "s ˈʌ b dʒ ɛ k t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "s ə b dʒ ˈɛ k t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-1.7854],
            weights: &[],
        },
    },
    Entry {
        word: "subordinate",
        senses: &[
            Sense {
                id: "adj-nou",
                role: "n",
                phones: "s ə b ˈɔːɹ d ɪ n ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "s ə b ˈɔːɹ d ɪ n ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.3507],
            weights: &[&[("tn1=S", -0.9328)]],
        },
    },
    Entry {
        word: "supplement",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "s ˈʌ p l ə m ə n t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "s ˈʌ p l ə m ˌɛ n t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.4311],
            weights: &[&[("p1=that", 0.2073), ("tp2p1=S+DET", 0.541)]],
        },
    },
    Entry {
        word: "suspect",
        senses: &[
            Sense {
                id: "adj-nou",
                role: "n",
                phones: "s ˈʌ s p ɛ k t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "s ə s p ˈɛ k t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.9786],
            weights: &[&[("tn1=DET", 0.6479)]],
        },
    },
    Entry {
        word: "syndicate",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "s ˈɪ n d ɪ k ə t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "s ˈɪ n d ɪ k ˌeɪ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[],
        },
    },
    Entry {
        word: "tear",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "t ˈɪɹ",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "t ˈɛɹ",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[3.57],
            weights: &[&[
                ("cap", 0.1526),
                ("tn1=PREP", 0.8405),
                ("tn1=S", -0.7196),
                ("tn1n2=PUNCT+S", 0.4728),
                ("tn2=DET", 0.7506),
                ("tn2=POS", 0.3234),
                ("tp2=W", 1.1215),
                ("w=a", 1.8769),
                ("w=and", -0.1958),
                ("w=gas", -4.9365),
                ("w=he", 0.0479),
                ("w=on", 1.6189),
                ("w=the", 0.3044),
                ("w=was", 0.2349),
            ]],
        },
    },
    Entry {
        word: "transform",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "t ɹ ˈæ n s f ɔːɹ m",
            },
            Sense {
                id: "transform",
                role: "o",
                phones: "t ɹ æ n s f ˈɔːɹ m",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, 0.0],
            weights: &[
                &[],
                &[
                    ("p1=to", 1.1021),
                    ("p2=the", -0.1111),
                    ("tn1=PUNCT", -0.82),
                    ("tn2=W", 0.6763),
                    ("tp1=CAP", -0.792),
                    ("tp1=MODAL", 0.6594),
                    ("tp1=TO", 1.3088),
                    ("tp1=W", -0.5971),
                    ("tp2=DET", -1.032),
                    ("w=and", 0.5308),
                    ("w=fourier", -0.6977),
                    ("w=into", 2.5148),
                    ("w=is", -1.3963),
                    ("w=to", 0.5493),
                ],
            ],
        },
    },
    Entry {
        word: "transplant",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "t ɹ ˈæ n s p l æ n t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "t ɹ æ n s p l ˈæ n t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[("tn1=S", -0.4211)]],
        },
    },
    Entry {
        word: "transport",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "t ɹ ˈæ n s p oːɹ t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "t ɹ æ n s p ˈoːɹ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[-0.0593],
            weights: &[&[("tn2=CONJ", 0.7197), ("tp2=W", -0.2861)]],
        },
    },
    Entry {
        word: "upset",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "ˈʌ p s ɛ t",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "ə p s ˈɛ t",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[
                ("p1=was", 0.1023),
                ("p2=<s>", 0.5889),
                ("tn2=W", 0.1647),
                ("tp1=CAP", 0.076),
                ("tp1n1=BE+PREP", 1.5371),
                ("tp1n1=BE+PUNCT", 1.8533),
                ("tp2=<s>", 0.6883),
                ("tp2=BE", -0.7052),
                ("w=in", 1.865),
                ("w=that", -1.5572),
                ("w=the", 1.5008),
                ("w=was", 0.967),
                ("w=with", -0.0303),
            ]],
        },
    },
    Entry {
        word: "use",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "j ˈuː s",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "j ˈuː z",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.8581],
            weights: &[&[
                ("n1=.", -0.0025),
                ("n2=</s>", -0.058),
                ("tn1=W", 1.0201),
                ("tn1n2=PUNCT+</s>", -0.0018),
                ("tn2=</s>", -0.1052),
                ("tp1=S", 1.1462),
                ("tp2=S", 0.6539),
                ("tp2=W", -0.3045),
                ("w=the", 0.9995),
            ]],
        },
    },
    Entry {
        word: "uses",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "j ˈuː s ᵻ z",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "j ˈuː z ᵻ z",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[4.9809],
            weights: &[&[
                ("tn1=PREP", -2.0),
                ("tn1=S", 0.3249),
                ("tn1=W", 0.4896),
                ("tn2=PUNCT", 1.0271),
                ("tp1=CAP", 0.1426),
                ("tp2=DET", 0.6556),
            ]],
        },
    },
    Entry {
        word: "wind",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "w ˈɪ n d",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "w ˈaɪ n d",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[("tn1=W", 0.1599), ("tn2=S", -1.3768)]],
        },
    },
    Entry {
        word: "winds",
        senses: &[
            Sense {
                id: "nou",
                role: "n",
                phones: "w ˈɪ n d z",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "w ˈaɪ n d z",
            },
        ],
        model: Model {
            kind: "noun-verb",
            bias: &[0.0],
            weights: &[&[
                ("n1=through", 4.0711),
                ("n1=up", 0.093),
                ("tp2=DET", 0.25),
                ("tp2p1=DET+W", 1.2695),
                ("w=the", 0.5108),
            ]],
        },
    },
    Entry {
        word: "wound",
        senses: &[
            Sense {
                id: "nou-vrb",
                role: "o",
                phones: "w ˈuː n d",
            },
            Sense {
                id: "vrb",
                role: "v",
                phones: "w ˈaʊ n d",
            },
        ],
        model: Model {
            kind: "senses",
            bias: &[0.0, -0.8634],
            weights: &[
                &[],
                &[
                    ("n1=on", 0.6389),
                    ("n1=up", 2.4926),
                    ("tn1=PREP", 0.7285),
                    ("tn1=W", 1.3481),
                    ("tn2=BE", -0.2465),
                    ("tp1=DET", -1.9609),
                    ("tp1=S", 0.0614),
                    ("tp1=W", -1.7887),
                    ("tp1n1=S+PREP", 0.1973),
                    ("tp2p1=W+S", 0.0609),
                    ("w=a", -0.1854),
                    ("w=and", -0.962),
                    ("w=coil", 1.3397),
                    ("w=of", -0.1924),
                    ("w=to", -0.2797),
                    ("w=with", 0.9452),
                ],
            ],
        },
    },
];

/// The entry for a spelling.
pub fn lookup(word: &str) -> Option<&'static Entry> {
    WORDS
        .binary_search_by(|entry| entry.word.cmp(word))
        .ok()
        .map(|index| &WORDS[index])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_sorted_and_complete() {
        for pair in WORDS.windows(2) {
            assert!(
                pair[0].word < pair[1].word,
                "{:?} is out of order",
                pair[0].word
            );
        }
        // `covers` searches this one with `binary_search`.
        for pair in PLURAL_BASES.windows(2) {
            assert!(pair[0] < pair[1], "{:?} is out of order", pair[0]);
        }
        assert_eq!(WORDS.len(), 162);
        assert_eq!(PLURAL_BASES.len(), 110);
        for entry in WORDS {
            assert!(!entry.senses.is_empty(), "{} has no senses", entry.word);
            for sense in entry.senses {
                assert!(!sense.phones.is_empty(), "{} {}", entry.word, sense.id);
            }
        }
    }
}
