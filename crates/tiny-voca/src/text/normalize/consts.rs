//! The word lists the rewriting rules compare against.

/// A word list larger than this is searched as a slice; the lists here hold a
/// few dozen entries each.
pub fn has(list: &[&str], word: &str) -> bool {
    list.contains(&word)
}

/// Capitals read letter by letter although they also spell a word.
pub const INITIALISMS: &[&str] = &[
    "us", "it", "ai", "id", "un", "eu", "uk", "la", "ad", "bc", "am", "pm", "os", "pe", "pa", "ma",
    "led", "sat", "rip", "er",
];

/// Sounds written without a vowel: a hiss, a snore, a sigh.
pub const SOUNDS: &[&str] = &[
    "sh", "shh", "ss", "zz", "hm", "hmm", "mm", "tsk", "psst", "pfft", "hmph", "psh", "pssh",
];

/// Apostrophes that start a word rather than close one.
pub const LEADING_APOSTROPHE: &[&str] = &[
    "'em", "'tis", "'twas", "'til", "'cause", "'bout", "'round", "'n",
];

/// Words a letter may label: "Plan A", "vitamin A".
pub const LABELLED: &[&str] = &[
    "plan",
    "vitamin",
    "grade",
    "type",
    "option",
    "class",
    "section",
    "part",
    "team",
    "group",
    "exhibit",
    "appendix",
    "point",
    "model",
    "series",
    "hepatitis",
    "level",
];

/// After these words a roman numeral is a count, not a name: "World War II".
pub const CARDINAL_AFTER: &[&str] = &[
    "war", "chapter", "part", "book", "volume", "act", "scene", "section", "phase", "type",
    "class", "level", "stage", "title", "article", "appendix", "world",
];

/// Words that may open a sentence after an abbreviation's full stop.
pub const SENTENCE_STARTERS: &[&str] = &[
    "the", "he", "she", "it", "i", "we", "they", "this", "that", "there", "but", "and", "in", "on",
    "at", "a", "an", "if", "when", "what", "why", "how", "who", "my", "our", "you", "then", "so",
    "now", "after", "before", "however",
];

/// Capitals that are a word, not a model number before a figure.
pub const CAPITAL_WORDS: &[&str] = &[
    "in", "on", "at", "to", "of", "by", "or", "is", "as", "if", "no", "so", "we", "he", "my", "me",
    "do", "go", "up", "an", "am", "pm", "be", "it", "us", "the", "and", "for", "but", "not", "all",
];

/// Words that open a clause, after which a comparison needs no "is".
pub const CLAUSE_OPENERS: &[&str] = &[
    "if",
    "elif",
    "while",
    "when",
    "whenever",
    "where",
    "whether",
    "that",
    "because",
    "since",
    "as",
    "and",
    "or",
    "but",
    "so",
    "then",
    "think",
    "thinks",
    "thought",
    "know",
    "knows",
    "say",
    "says",
    "said",
    "suppose",
    "assume",
    "means",
    "implies",
    "hence",
    "thus",
    "therefore",
    "although",
    "though",
    "unless",
    "until",
    "once",
    "else",
    "also",
    "clearly",
    "obviously",
    "indeed",
    "here",
    "now",
    "again",
    "first",
    "next",
    "finally",
    "similarly",
    "otherwise",
    "however",
    "moreover",
];

/// Words that say what the number after them is.
pub const PHONE_WORDS: &[&str] = &[
    "call",
    "dial",
    "ring",
    "phone",
    "telephone",
    "tel",
    "mobile",
    "cell",
    "fax",
    "hotline",
    "text",
    "sms",
    "whatsapp",
];

pub const PHONE_LINKS: &[&str] = &[
    "to", "on", "at", "or", "us", "me", "him", "her", "them", "back",
];

pub const PIN_WORDS: &[&str] = &[
    "code",
    "pin",
    "extension",
    "ext",
    "passcode",
    "password",
    "zip",
    "postcode",
    "cvv",
    "cvc",
    "otp",
];

pub const STRONG_WORDS: &[&str] = &[
    "number",
    "id",
    "reference",
    "ref",
    "serial",
    "account",
    "tracking",
    "booking",
    "confirmation",
];

pub const WEAK_WORDS: &[&str] = &[
    "order",
    "ticket",
    "invoice",
    "case",
    "claim",
    "policy",
    "receipt",
    "transaction",
    "parcel",
    "shipment",
    "container",
    "payment",
    "reservation",
    "membership",
    "customer",
    "batch",
    "lot",
    "item",
    "job",
    "issue",
    "bug",
    "request",
];

pub const LINK_WORDS: &[&str] = &[
    "is",
    "was",
    "are",
    "were",
    "ends",
    "ending",
    "in",
    "with",
    "starts",
    "starting",
    "begins",
    "beginning",
];

/// Plurals that do not make a figure an amount.
pub const NOT_COUNTED: &[&str] = &[
    "is", "was", "has", "does", "goes", "ships", "arrives", "departs", "leaves", "shows", "needs",
    "blocks", "remains", "includes", "contains", "says", "reads", "starts", "ends", "closes",
    "opens", "runs", "takes", "comes", "this", "his", "its", "us", "as", "yes", "plus", "minus",
    "less",
];

pub const NUMBERED: &[&str] = &[
    "ref",
    "reference",
    "serial",
    "account",
    "order",
    "invoice",
    "tracking",
    "part",
    "model",
    "phone",
    "tel",
    "fax",
    "id",
    "room",
    "flight",
    "case",
    "ticket",
    "policy",
    "licence",
    "license",
    "booking",
    "customer",
    "vat",
    "tax",
    "reg",
    "registration",
];

pub const DATE_BEFORE: &[&str] = &[
    "on",
    "dated",
    "due",
    "until",
    "till",
    "by",
    "since",
    "from",
    "before",
    "after",
    "for",
    "shipped",
    "delivered",
    "arriving",
    "arrives",
    "arrive",
    "arrived",
    "expires",
    "expired",
    "ends",
    "ending",
    "starts",
    "starting",
    "begins",
    "beginning",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "mon",
    "tue",
    "tues",
    "wed",
    "thu",
    "thur",
    "thurs",
    "fri",
    "sat",
    "sun",
];

pub const CLASSIC_FRACTIONS: &[u128] = &[2, 3, 4, 5, 6, 8, 10, 16, 32, 64, 100];

pub const RATIO_WORDS: &[&str] = &[
    "ratio",
    "ratios",
    "scale",
    "odds",
    "aspect",
    "mix",
    "split",
    "proportion",
];

pub const DURATION_WORDS: &[&str] = &[
    "lasted",
    "took",
    "duration",
    "runtime",
    "recording",
    "video",
    "clip",
    "track",
    "lap",
    "pace",
    "length",
    "long",
];

pub const CLOCK_WORDS: &[&str] = &[
    "window",
    "slot",
    "open",
    "opens",
    "opening",
    "hours",
    "shift",
    "session",
    "served",
    "service",
    "available",
    "booked",
    "appointment",
    "delivery",
    "arrive",
    "arrives",
    "arriving",
];

/// Words just before a figure that make it a year.
pub const YEAR_CONTEXT: &[&str] = &[
    "in", "since", "by", "from", "until", "till", "before", "after", "during", "around", "circa",
    "of", "year", "early", "late", "mid", "summer", "winter", "spring", "fall", "autumn", "class",
];

/// Short words an address may keep as words rather than name letter by letter.
pub const SHORT_WORDS: &[&str] = &[
    "my", "to", "in", "on", "of", "go", "up", "no", "do", "me", "we", "us", "it", "is", "at", "by",
    "be", "so", "or", "an", "as", "if", "he", "hi", "ok",
];

/// Roman numerals that stand for a number, not a name.
pub fn roman(text: &str) -> Option<u128> {
    Some(match text {
        "II" => 2,
        "III" => 3,
        "IV" => 4,
        "VI" => 6,
        "VII" => 7,
        "VIII" => 8,
        "IX" => 9,
        "XI" => 11,
        "XII" => 12,
        "XIII" => 13,
        "XIV" => 14,
        "XV" => 15,
        "XVI" => 16,
        "XVIII" => 18,
        "XX" => 20,
        _ => return None,
    })
}

pub const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Month number from its first three letters, lower case.
pub fn month_number(text: &str) -> Option<usize> {
    let key: String = text.chars().take(3).collect::<String>().to_lowercase();
    MONTHS
        .iter()
        .position(|name| name.to_lowercase().starts_with(&key.to_lowercase()))
        .map(|index| index + 1)
}

/// Long and short month names, longest first: `"Sept|Sep|Jan|..."`.
pub const MONTH_NAMES: &[&str] = &[
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
    "Jan",
    "Feb",
    "Mar",
    "Apr",
    "Jun",
    "Jul",
    "Aug",
    "Sept",
    "Sep",
    "Oct",
    "Nov",
    "Dec",
];

pub const DAY_NAMES: &[(&str, &str)] = &[
    ("mon", "Monday"),
    ("tue", "Tuesday"),
    ("wed", "Wednesday"),
    ("thu", "Thursday"),
    ("fri", "Friday"),
    ("sat", "Saturday"),
    ("sun", "Sunday"),
];

pub const DAY_RANGE_NAMES: &[&str] = &[
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
    "Thurs",
    "Thur",
    "Tues",
    "Mon",
    "Tue",
    "Wed",
    "Thu",
    "Fri",
    "Sat",
    "Sun",
];

pub const ZONES: &[&str] = &[
    "ET", "CT", "MT", "PT", "EST", "EDT", "CST", "CDT", "MST", "MDT", "PST", "PDT", "GMT", "UTC",
    "BST", "CET", "CEST", "IST", "AEST", "AEDT", "JST",
];

pub const SIZES: &[&str] = &["XXXL", "XXL", "XXS", "XL", "XS", "S", "M", "L"];

pub const LENGTHS: &[&str] = &[
    "mm", "cm", "km", "m", "ft", "in", "inch", "inches", "feet", "foot", "metres", "meters",
    "metre", "meter", "yards", "yard", "yd", "px", "pixels", "pixel",
];

/// Before a number these mean a version.
pub const VERSIONED: &[&str] = &[
    "version",
    "ver",
    "release",
    "firmware",
    "patch",
    "kernel",
    "build",
    "python",
    "node",
    "nodejs",
    "ios",
    "ipados",
    "macos",
    "watchos",
    "tvos",
    "android",
    "chrome",
    "firefox",
    "safari",
    "java",
    "php",
    "ruby",
    "rust",
    "swift",
    "kotlin",
    "golang",
    "django",
    "rails",
    "react",
    "angular",
    "vue",
    "docker",
    "kubernetes",
    "ubuntu",
    "debian",
    "fedora",
    "windows",
    "linux",
    "postgres",
    "postgresql",
    "mysql",
    "redis",
    "numpy",
    "pytorch",
    "tensorflow",
    "cuda",
    "xcode",
    "gcc",
    "clang",
    "unity",
    "minecraft",
    "typescript",
    "bluetooth",
    "usb",
    "hdmi",
    "opengl",
    "vulkan",
    "directx",
    "upgrade",
    "upgrades",
    "upgraded",
    "update",
    "updates",
    "updated",
    "downgrade",
    "downgrades",
    "downgraded",
];

/// Words whose accent is the only sign of how they are read.
pub fn accent_decides(word: &str) -> Option<&'static str> {
    Some(match word {
        "résumé" | "resumé" => "R EH1 Z AH0 M EY2",
        "exposé" => "EH2 K S P OW0 Z EY1",
        "rosé" => "R OW0 Z EY1",
        "pâté" => "P AA0 T EY1",
        "maté" => "M AA1 T EY2",
        "saké" => "S AA1 K EY2",
        "lamé" => "L AA0 M EY1",
        _ => return None,
    })
}

/// Signs that stand for a word.
pub fn symbol_word(symbol: char) -> Option<&'static str> {
    Some(match symbol {
        '&' => "and",
        '@' => "at",
        '+' => "plus",
        '=' => "equals",
        '%' => "percent",
        '\u{00d7}' => "times",
        '\u{00f7}' => "divided by",
        '\u{00b1}' => "plus or minus",
        '\u{00a9}' => "copyright",
        '\u{00a7}' => "section",
        '\u{00b0}' => "degrees",
        '\u{2265}' => "greater than or equal to",
        '\u{2264}' => "less than or equal to",
        '\u{2260}' => "not equal to",
        '\u{2248}' => "approximately",
        '\u{221e}' => "infinity",
        '\u{221a}' => "square root of",
        '\u{03c0}' => "pi",
        _ => return None,
    })
}

pub fn separator_word(symbol: char) -> Option<&'static str> {
    Some(match symbol {
        '.' => "dot",
        '/' => "slash",
        '@' => "at",
        '-' => "dash",
        '_' => "underscore",
        ':' => "colon",
        '=' => "equals",
        '&' => "and",
        '+' => "plus",
        _ => return None,
    })
}

/// `(one, many, cent, cents)` for a currency sign or code.
pub fn currency(symbol: &str) -> Option<(&'static str, &'static str, &'static str, &'static str)> {
    Some(match symbol {
        "$" | "USD" => ("dollar", "dollars", "cent", "cents"),
        "\u{00a3}" | "GBP" => ("pound", "pounds", "penny", "pence"),
        "\u{20ac}" | "EUR" => ("euro", "euros", "cent", "cents"),
        "\u{00a5}" | "JPY" => ("yen", "yen", "", ""),
        "\u{20b9}" | "INR" => ("rupee", "rupees", "paisa", "paise"),
        "CHF" => ("Swiss franc", "Swiss francs", "centime", "centimes"),
        "CAD" => ("Canadian dollar", "Canadian dollars", "cent", "cents"),
        "AUD" => ("Australian dollar", "Australian dollars", "cent", "cents"),
        "CNY" => ("yuan", "yuan", "", ""),
        _ => return None,
    })
}

pub const CURRENCY_CODES: &[&str] = &[
    "USD", "EUR", "GBP", "JPY", "INR", "CHF", "CAD", "AUD", "CNY",
];

pub fn scale_letter(letter: &str) -> Option<&'static str> {
    Some(match letter {
        "k" => "thousand",
        "m" => "million",
        "b" => "billion",
        "bn" => "billion",
        "t" => "trillion",
        _ => return None,
    })
}
