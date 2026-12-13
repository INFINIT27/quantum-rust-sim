//! Device files: the hardware a program runs on, written as text.
//!
//! # Why a file
//!
//! A [`Device`] holds the measured numbers of a piece of hardware: each qubit's `T1`, `T2` and
//! readout errors, each gate's duration and error, which pairs of qubits are linked and how
//! strongly they couple. Built in Rust, a device is fixed when the program is compiled. Written as
//! a file, the same program runs on any chip by naming another file, and a chip's numbers can be
//! copied from its published calibration into a file, where they can be read and compared.
//!
//! # What a device file looks like
//!
//! Files end in `.qdev`. The format looks like a program (`.qsim`) and is read by the same lexer,
//! with the same numbers, units, arithmetic and comments, and with errors at their line and column
//! (format chosen by the owner, 2026-12-12):
//!
//! ```text
//! # A three-qubit chip.
//! measure 1us                    # how long a measurement takes
//! reset 500ns                    # how long a reset takes
//!
//! qubit 0..3 {                   # the same settings for qubits 0, 1 and 2
//!     t1 100us; t2 80us
//!     temperature 50mK; frequency 5GHz
//!     readout 2%, 4%             # misread a 0 as 1, and a 1 as 0
//!     reset_error 1%
//! }
//!
//! gate one_qubit { time 30ns; error 0.1% }         # every one-qubit gate
//! gate cnot, cz { time 300ns; error 1% published }  # a published figure, relaxation included
//!
//! link 0, 1 { zz 50kHz }         # a two-qubit gate may join 0 and 1; they couple at 50 kHz
//! link 1, 2                      # linked, with no coupling
//! ```
//!
//! An item is a word, then what it needs, then a block of **settings** in `{ }`. A setting is a
//! name and its values, separated by commas; settings are separated by `;` or line ends.
//!
//! - `measure` and `reset` (at the top): how long a measurement and a reset take.
//! - `qubit` and a list of numbers or half-open ranges (`0..3` is 0, 1 and 2, as in programs):
//!   - `t1`, `t2`: the qubit's energy-relaxation and dephasing times
//!     ([`crate::noise::relaxation`]);
//!   - `population`, the chance of `|1⟩` the qubit relaxes to, or instead `temperature` with
//!     `frequency`, from which the population follows ([`crate::physics::thermal`]);
//!   - `anharmonicity`: how much the qubit's second step differs from its first (needed only for
//!     `exchange` below);
//!   - `readout`: two chances, of reading a `0` as `1` and a `1` as `0`;
//!   - `reset_error`: the chance a reset leaves the qubit in `|1⟩`.
//! - `gate` and a list of gate names as programs call them (`x`, `cnot`, `controlled_phase`, …),
//!   or `one_qubit` or `two_qubit` for every gate of that size. A named gate takes its own
//!   settings over its group's:
//!   - `time`: how long it takes;
//!   - `error`: its average infidelity beyond relaxation, or, followed by the word `published`, a
//!     published figure that already includes the relaxation during the gate
//!     ([`GateSpec::from_published`]).
//! - `link` and two qubit numbers: a two-qubit gate may join them. Its block is optional:
//!   - `zz`: the always-on coupling `ζ/2π`, in hertz;
//!   - or `exchange`: the coupling `g/2π` between the two qubits, from which `ζ` follows by
//!     perturbation theory ([`crate::physics::coupling`]), using both qubits' `frequency` and
//!     `anharmonicity`.
//!
//! **A setting left out is the ideal value:** no `t1` means the qubit never decays, no `readout`
//! means it is read perfectly, no `population` or `temperature` means it relaxes to `|0⟩`, no `time`
//! means a gate takes no time. A `t2` left out is `2·T1`, the longest the physics allows
//! (`T2 ≤ 2·T1`, [`crate::noise::relaxation`]): no dephasing beyond what decay itself causes. A
//! gate left out entirely cannot be used; a program calling it gets an error when it runs.
//!
//! # Units and dimensions
//!
//! Programs know two kinds of quantity, plain numbers and times. A device needs more: frequencies
//! and temperatures too. Rather than a kind for each, every quantity here carries its
//! **dimension**: the power of the second and of the kelvin it is measured in. A time is `s¹`, a
//! frequency `s⁻¹` (a hertz is one per second), a temperature `K¹`, and a plain number `s⁰K⁰`.
//! Then arithmetic follows one rule each:
//!
//! - **Multiplying adds the powers, dividing subtracts them**, since `sᵃ·sᵇ = sᵃ⁺ᵇ`. So `1/5GHz`
//!   is a time (`s⁰⁻⁽⁻¹⁾ = s¹`, 0.2 ns), and a frequency times a time is a plain number (the
//!   number of cycles in that time).
//! - **Adding needs equal powers:** `1us + 5GHz` means nothing, and is an error.
//! - **A power takes plain numbers:** `2^3` is fine; `(1us)^2` would be a new dimension that no
//!   setting takes, so it is refused, as in programs.
//!
//! Each setting then states the dimension it takes, and a value of another dimension is an error
//! that names both: `t1 5GHz` says `t1` takes a time, and this is a frequency. That is the
//! dimensional analysis of programs (`compiler.rs`), extended from two kinds to any product of
//! powers.
//!
//! **Hertz, not radians per second.** A frequency in hertz counts cycles per second, and one cycle
//! is a turn of `2π` radians, so the angular rate is `ω = 2π·f`. Published figures (`ZZ` of
//! 50 kHz, a coupling of 5 MHz, a qubit at 5 GHz) are cycles per second, so a file states every
//! frequency in hertz, and the conversion to the radians per second of [`Link::zz_rad_per_s`]
//! happens here, once.
//!
//! **Percentages:** `%` written after a number with no unit divides it by 100, so `0.1%` is
//! `0.001`. A device file has no remainder operator, which programs write with the same sign.
//!
//! # Grammar
//!
//! ```text
//! file    = { item | ";" | line end }
//! item    = ("measure" | "reset") sum
//!         | "qubit" qubits block
//!         | "gate" name { "," name } block
//!         | "link" sum "," sum [ block ]
//! qubits  = range { "," range }        range = sum [ ".." sum ]
//! block   = "{" { setting | ";" | line end } "}"
//! setting = name [ sum { "," sum } ] [ name ]
//! ```
//!
//! `sum` is the arithmetic of programs (`parser.rs`). The trailing name of a setting is a word
//! qualifying it; the only one is `published`, after a gate's `error`.

use std::collections::{BTreeMap, HashMap};
use std::f64::consts::PI;

use crate::circuit::GateKind;
use crate::error::Error;
use crate::lang::compiler::TIME_UNITS;
use crate::lang::constants::MAX_DEVICE_QUBITS;
use crate::lang::lexer::{tokenize, Span, Token, TokenKind};
use crate::lang::parser::{expression, Expr};
use crate::noise::{Device, GateSpec, Link, QubitSpec, ReadoutError, Relaxation};
use crate::physics::{excited_population, zz_shift_hz};

/// How many hertz each frequency unit is. Not tunable: these are the SI prefixes (BIPM SI
/// Brochure, 9th edition, 2019, table 7). Multiplied, since `1e3`, `1e6` and `1e9` are exact in
/// floating point.
// ALGORITHM CONSTANT: SI prefixes
const FREQUENCY_UNITS: [(&str, f64); 4] = [("Hz", 1.0), ("kHz", 1e3), ("MHz", 1e6), ("GHz", 1e9)];

/// How many of each temperature unit make one kelvin. Not tunable: the SI prefixes, as above. A
/// value is divided by its count, as times are (`compiler.rs`), because `1e3` is exact and `1e-3`
/// is not. Both spellings of micro are accepted, as for times.
// ALGORITHM CONSTANT: SI prefixes
const TEMPERATURE_UNITS: [(&str, f64); 5] = [
    ("K", 1.0),
    ("mK", 1e3),
    ("uK", 1e6),
    ("µK", 1e6),
    ("μK", 1e6),
];

/// What a quantity is measured in: the powers of the second and of the kelvin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Dimension {
    seconds: i32,
    kelvin: i32,
}

impl Dimension {
    const PLAIN: Dimension = Dimension {
        seconds: 0,
        kelvin: 0,
    };
    const TIME: Dimension = Dimension {
        seconds: 1,
        kelvin: 0,
    };
    const FREQUENCY: Dimension = Dimension {
        seconds: -1,
        kelvin: 0,
    };
    const TEMPERATURE: Dimension = Dimension {
        seconds: 0,
        kelvin: 1,
    };

    /// How the dimension is named in a message.
    fn describe(self) -> String {
        match self {
            Dimension::PLAIN => "a plain number".to_string(),
            Dimension::TIME => "a time".to_string(),
            Dimension::FREQUENCY => "a frequency".to_string(),
            Dimension::TEMPERATURE => "a temperature".to_string(),
            Dimension { seconds, kelvin } => format!("a quantity in s^{seconds}·K^{kelvin}"),
        }
    }

    /// The dimension of a product: the powers add.
    fn times(self, other: Dimension) -> Dimension {
        Dimension {
            seconds: self.seconds + other.seconds,
            kelvin: self.kelvin + other.kelvin,
        }
    }

    /// The dimension of a quotient: the powers subtract.
    fn over(self, other: Dimension) -> Dimension {
        Dimension {
            seconds: self.seconds - other.seconds,
            kelvin: self.kelvin - other.kelvin,
        }
    }
}

/// A value as written: its number in SI units, its dimension, and where it starts.
#[derive(Clone, Copy, Debug)]
struct Value {
    value: f64,
    dimension: Dimension,
    span: Span,
}

/// One setting of a block: `error 1% published` is the name `error`, one value and the word
/// `published`.
#[derive(Clone, Debug)]
struct Setting {
    name: String,
    span: Span,
    values: Vec<Value>,
    word: Option<(String, Span)>,
}

/// A name in a `gate` item: one gate, or every gate of a size.
#[derive(Clone, Copy, Debug)]
enum GateName {
    One(GateKind),
    Group(usize),
}

/// Read a device file into a [`Device`]. See the module documentation for the format. Errors at
/// the first problem, as [`Error::Program`] with its line and column.
pub fn read_device(source: &str) -> Result<Device, Error> {
    let mut reader = Reader {
        tokens: percentages(tokenize(source)?),
        at: 0,
    };
    let mut file = Items::default();
    loop {
        reader.skip_separators();
        let token = reader.peek().clone();
        let word = match token.kind {
            TokenKind::End => break,
            TokenKind::Name(word) => word,
            _ => return Err(reader.unexpected("`qubit`, `gate`, `link`, `measure` or `reset`")),
        };
        reader.next();
        match word.as_str() {
            "measure" | "reset" => {
                let value = reader.value()?;
                let slot = if word == "measure" {
                    &mut file.measure
                } else {
                    &mut file.reset
                };
                if slot.is_some() {
                    return Err(token.span.error(format!("`{word}` is given twice")));
                }
                *slot = Some(value);
            }
            "qubit" => {
                let qubits = reader.qubits()?;
                let block = file.blocks.len();
                file.blocks.push(reader.block("qubit")?);
                for (q, span) in qubits {
                    if file.qubits.insert(q, (block, span)).is_some() {
                        return Err(span.error(format!("qubit {q} is described twice")));
                    }
                }
            }
            "gate" => {
                let mut names = vec![reader.gate_name()?];
                while reader.is(&TokenKind::Comma) {
                    reader.next();
                    names.push(reader.gate_name()?);
                }
                let block = file.blocks.len();
                file.blocks.push(reader.block("gate")?);
                for (name, span) in names {
                    file.gates.push((name, span, block));
                }
            }
            "link" => {
                let a = reader.qubit_number()?;
                reader.expect(
                    TokenKind::Comma,
                    "`,` and the other qubit, as in `link 0, 1`",
                )?;
                let b = reader.qubit_number()?;
                let settings = if reader.is(&TokenKind::OpenBrace) {
                    reader.block("link")?
                } else {
                    Vec::new()
                };
                file.links.push(LinkItem {
                    a,
                    b,
                    settings,
                    span: token.span,
                });
            }
            _ => {
                return Err(token.span.error(format!(
                    "`{word}` is not an item of a device file; use `qubit`, `gate`, `link`, \
                     `measure` or `reset`"
                )))
            }
        }
        reader.item_end()?;
    }
    file.build()
}

/// Every item of a file, gathered before any is built, so that a gate's published error and a
/// link's exchange coupling can use qubits described further down.
#[derive(Default)]
struct Items {
    measure: Option<Value>,
    reset: Option<Value>,
    blocks: Vec<Vec<Setting>>,
    /// Each qubit, with its block and where it was named.
    qubits: BTreeMap<usize, (usize, Span)>,
    /// Each gate name, where it was named, and its block.
    gates: Vec<(GateName, Span, usize)>,
    /// Each link.
    links: Vec<LinkItem>,
}

/// A `link` item as written: its two qubits, each with where it was named, its settings, and
/// where the item starts.
struct LinkItem {
    a: (usize, Span),
    b: (usize, Span),
    settings: Vec<Setting>,
    span: Span,
}

/// A qubit as built, with what links need of it.
struct Qubit {
    spec: QubitSpec,
    frequency: Option<f64>,
    anharmonicity: Option<f64>,
}

impl Items {
    fn build(self) -> Result<Device, Error> {
        let start = Span { line: 1, column: 1 };
        if self.qubits.is_empty() {
            return Err(start.error("a device file describes at least one qubit, as in `qubit 0`"));
        }
        for (position, (&q, &(_, span))) in self.qubits.iter().enumerate() {
            if q != position {
                return Err(span.error(format!(
                    "qubit {position} is missing: qubits are numbered from 0, with none left out"
                )));
            }
        }
        let qubits = self
            .qubits
            .values()
            .map(|&(block, span)| qubit(&self.blocks[block], span))
            .collect::<Result<Vec<Qubit>, Error>>()?;
        let gates = self.gates(&qubits)?;
        let links = self.links(&qubits)?;
        let time = |value: &Option<Value>| match value {
            None => Ok(0.0),
            Some(v) => duration(v, "this time"),
        };
        let device = Device {
            qubits: qubits.iter().map(|q| q.spec.clone()).collect(),
            gates,
            links,
            measure_seconds: time(&self.measure)?,
            reset_seconds: time(&self.reset)?,
        };
        device.check().map_err(|e| at(start, "the device", e))?;
        Ok(device)
    }

    /// Each gate kind's spec: groups first, then named gates over them.
    fn gates(&self, qubits: &[Qubit]) -> Result<HashMap<GateKind, GateSpec>, Error> {
        let mut specs = HashMap::new();
        let mut groups_seen = Vec::new();
        for &(name, span, block) in &self.gates {
            if let GateName::Group(size) = name {
                if groups_seen.contains(&size) {
                    return Err(span.error("this group of gates is given twice"));
                }
                groups_seen.push(size);
                for kind in GateKind::ALL.iter().filter(|k| k.qubits() == size) {
                    specs.insert(*kind, gate(&self.blocks[block], *kind, qubits)?);
                }
            }
        }
        let mut named = Vec::new();
        for &(name, span, block) in &self.gates {
            if let GateName::One(kind) = name {
                if named.contains(&kind) {
                    return Err(span.error(format!("gate `{}` is given twice", kind.name())));
                }
                named.push(kind);
                specs.insert(kind, gate(&self.blocks[block], kind, qubits)?);
            }
        }
        Ok(specs)
    }

    fn links(&self, qubits: &[Qubit]) -> Result<Vec<Link>, Error> {
        let mut links: Vec<Link> = Vec::new();
        for LinkItem {
            a: (a, a_span),
            b: (b, b_span),
            settings,
            span,
        } in &self.links
        {
            for (q, q_span) in [(a, a_span), (b, b_span)] {
                if *q >= qubits.len() {
                    return Err(q_span.error(format!(
                        "qubit {q} is not described in this file; there are {}",
                        qubits.len()
                    )));
                }
            }
            if a == b {
                return Err(b_span.error("a link joins two different qubits"));
            }
            if links
                .iter()
                .any(|l| (l.a, l.b) == (*a, *b) || (l.a, l.b) == (*b, *a))
            {
                return Err(span.error(format!("qubits {a} and {b} are linked twice")));
            }
            let found = lookup(settings, &["zz", "exchange"], "a link", &[])?;
            let zz_hz =
                match (found.get("zz"), found.get("exchange")) {
                    (Some(_), Some(exchange)) => return Err(exchange.span.error(
                        "give either `zz` or `exchange`, not both: the exchange coupling sets `zz`",
                    )),
                    (Some(zz), None) => one(zz, Dimension::FREQUENCY, "50kHz")?,
                    (None, Some(exchange)) => {
                        let g = one(exchange, Dimension::FREQUENCY, "5MHz")?;
                        let need = |q: usize, value: Option<f64>, name: &str| {
                            value.ok_or_else(|| {
                                exchange.span.error(format!(
                                "`exchange` works the coupling out from both qubits' `frequency` \
                                 and `anharmonicity`, and qubit {q} has no `{name}`"
                            ))
                            })
                        };
                        let (qa, qb) = (&qubits[*a], &qubits[*b]);
                        zz_shift_hz(
                            g,
                            need(*a, qa.frequency, "frequency")?,
                            need(*b, qb.frequency, "frequency")?,
                            need(*a, qa.anharmonicity, "anharmonicity")?,
                            need(*b, qb.anharmonicity, "anharmonicity")?,
                        )
                        .map_err(|e| at(exchange.span, "exchange", e))?
                    }
                    (None, None) => 0.0,
                };
            links.push(Link {
                a: *a,
                b: *b,
                zz_rad_per_s: 2.0 * PI * zz_hz,
            });
        }
        Ok(links)
    }
}

/// A qubit from its settings. See the module documentation for what each means.
fn qubit(settings: &[Setting], span: Span) -> Result<Qubit, Error> {
    let found = lookup(
        settings,
        &[
            "t1",
            "t2",
            "population",
            "temperature",
            "frequency",
            "anharmonicity",
            "readout",
            "reset_error",
        ],
        "a qubit",
        &[],
    )?;
    let time = |name: &str| -> Result<Option<f64>, Error> {
        found
            .get(name)
            .map(|s| one(s, Dimension::TIME, "100us"))
            .transpose()
    };
    let frequency_of = |name: &str, example: &str| -> Result<Option<f64>, Error> {
        found
            .get(name)
            .map(|s| one(s, Dimension::FREQUENCY, example))
            .transpose()
    };
    let t1 = time("t1")?.unwrap_or(f64::INFINITY);
    let t2 = time("t2")?.unwrap_or(2.0 * t1);
    let frequency = frequency_of("frequency", "5GHz")?;
    let anharmonicity = frequency_of("anharmonicity", "-300MHz")?;
    let population =
        match (found.get("population"), found.get("temperature")) {
            (Some(_), Some(temperature)) => return Err(temperature.span.error(
                "give either `population` or `temperature`, not both: the temperature sets the \
                 population",
            )),
            (Some(population), None) => one(population, Dimension::PLAIN, "0.5%")?,
            (None, Some(temperature)) => {
                let kelvin = one(temperature, Dimension::TEMPERATURE, "50mK")?;
                let frequency = frequency.ok_or_else(|| {
                    temperature.span.error(
                    "`temperature` needs the qubit's `frequency` too: how often a warm qubit is \
                     excited depends on how far apart its levels are",
                )
                })?;
                excited_population(frequency, kelvin)
                    .map_err(|e| at(temperature.span, "temperature", e))?
            }
            (None, None) => 0.0,
        };
    let relaxation_span = found.get("t2").or(found.get("t1")).map_or(span, |s| s.span);
    let relaxation = Relaxation::new(t1, t2, population)
        .map_err(|e| at(relaxation_span, "the relaxation", e))?;
    let readout = match found.get("readout") {
        None => ReadoutError::perfect(),
        Some(s) => {
            let [from_0, from_1] = values::<2>(s, Dimension::PLAIN, "2%, 4%")?;
            ReadoutError::new(from_0, from_1).map_err(|e| at(s.span, "readout", e))?
        }
    };
    let reset_error = match found.get("reset_error") {
        None => 0.0,
        Some(s) => chance(s, one(s, Dimension::PLAIN, "1%")?, 1.0)?,
    };
    Ok(Qubit {
        spec: QubitSpec {
            relaxation,
            readout,
            reset_error,
        },
        frequency,
        anharmonicity,
    })
}

/// A gate kind's spec from its settings. A `published` error is converted with the relaxation of
/// the gate's qubits; since one spec serves every qubit, that needs every qubit to share `T1` and
/// `T2`.
fn gate(settings: &[Setting], kind: GateKind, qubits: &[Qubit]) -> Result<GateSpec, Error> {
    let found = lookup(
        settings,
        &["time", "error"],
        "a gate",
        &[("error", "published")],
    )?;
    let seconds = match found.get("time") {
        None => 0.0,
        Some(s) => duration(&single(s)?, "a gate's time")?,
    };
    let Some(error) = found.get("error") else {
        return Ok(GateSpec {
            seconds,
            infidelity: 0.0,
        });
    };
    let size = kind.qubits();
    let largest = 1.0 - 1.0 / (1usize << size) as f64;
    let infidelity = one(error, Dimension::PLAIN, "0.1%")?;
    match &error.word {
        None => Ok(GateSpec {
            seconds,
            infidelity: chance(error, infidelity, largest)?,
        }),
        Some((_, word_span)) => {
            let first = qubits[0].spec.relaxation;
            let same = |r: &Relaxation| r.t1_s() == first.t1_s() && r.t2_s() == first.t2_s();
            if !qubits.iter().all(|q| same(&q.spec.relaxation)) {
                return Err(word_span.error(
                    "a published error is converted with its qubits' T1 and T2, and a gate has one \
                     error for every qubit, so every qubit must share T1 and T2; otherwise give the \
                     error beyond relaxation, without `published`",
                ));
            }
            GateSpec::from_published(seconds, infidelity, &vec![first; size])
                .map_err(|e| at(error.span, "the published error", e))
        }
    }
}

/// The settings by name, after checking each is one of `allowed`, appears once, and carries a
/// word only where `words` allows it (`(setting, word)`).
fn lookup<'s>(
    settings: &'s [Setting],
    allowed: &[&str],
    what: &str,
    words: &[(&str, &str)],
) -> Result<HashMap<&'s str, &'s Setting>, Error> {
    let mut found = HashMap::new();
    for s in settings {
        if !allowed.contains(&s.name.as_str()) {
            return Err(s.span.error(format!(
                "`{}` is not a setting of {what}; use {}",
                s.name,
                allowed
                    .iter()
                    .map(|a| format!("`{a}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )));
        }
        if let Some((word, span)) = &s.word {
            if !words.contains(&(s.name.as_str(), word.as_str())) {
                return Err(span.error(format!("`{word}` does not go after `{}`", s.name)));
            }
        }
        if found.insert(s.name.as_str(), s).is_some() {
            return Err(s.span.error(format!("`{}` is given twice", s.name)));
        }
    }
    Ok(found)
}

/// The one value of `setting`, of any dimension.
fn single(setting: &Setting) -> Result<Value, Error> {
    match setting.values.as_slice() {
        [value] => Ok(*value),
        _ => Err(setting
            .span
            .error(format!("`{}` takes one value", setting.name))),
    }
}

/// The one value of `setting`, which must have `dimension`; `example` shows one in a message.
fn one(setting: &Setting, dimension: Dimension, example: &str) -> Result<f64, Error> {
    let [value] = values::<1>(setting, dimension, example)?;
    Ok(value)
}

/// The `N` values of `setting`, each of `dimension`.
fn values<const N: usize>(
    setting: &Setting,
    dimension: Dimension,
    example: &str,
) -> Result<[f64; N], Error> {
    let name = &setting.name;
    let count = if N == 1 { "one value" } else { "two values" };
    if setting.values.len() != N {
        return Err(setting.span.error(format!(
            "`{name}` takes {count}, {}, such as `{name} {example}`",
            dimension.describe()
        )));
    }
    let mut out = [0.0; N];
    for (slot, v) in out.iter_mut().zip(&setting.values) {
        if v.dimension != dimension {
            return Err(v.span.error(format!(
                "`{name}` takes {}, such as `{name} {example}`, but this is {}",
                dimension.describe(),
                v.dimension.describe()
            )));
        }
        *slot = v.value;
    }
    Ok(out)
}

/// A chance from 0 to `largest`, checked at its setting.
fn chance(setting: &Setting, value: f64, largest: f64) -> Result<f64, Error> {
    if (0.0..=largest).contains(&value) {
        Ok(value)
    } else {
        Err(setting.values[0].span.error(format!(
            "`{}` is {value}; it must be from 0 to {largest}",
            setting.name
        )))
    }
}

/// A time that is not negative.
fn duration(value: &Value, what: &str) -> Result<f64, Error> {
    if value.dimension != Dimension::TIME {
        return Err(value.span.error(format!(
            "{what} takes a time, such as `300ns`, but this is {}",
            value.dimension.describe()
        )));
    }
    if value.value < 0.0 {
        return Err(value.span.error(format!("{what} cannot be negative")));
    }
    Ok(value.value)
}

/// `error`, from a check elsewhere in the library, reported at `span` and naming `what`.
fn at(span: Span, what: &str, error: Error) -> Error {
    match error {
        Error::Program { .. } => error,
        other => span.error(format!("{what}: {other}")),
    }
}

/// The value and dimension of an arithmetic expression. See the module documentation.
fn evaluate(expr: &Expr) -> Result<(f64, Dimension), Error> {
    match expr {
        Expr::Number {
            value,
            suffix,
            span,
        } => number(*value, suffix.as_deref(), *span),
        Expr::Name(reference) if reference.name == "pi" && reference.index.is_none() => {
            Ok((PI, Dimension::PLAIN))
        }
        Expr::Name(reference) => Err(reference.span.error(format!(
            "`{}` is not a number; a device file's values are numbers with their units, and `pi`",
            reference.name
        ))),
        Expr::Len(_, span) => Err(span.error("a device file has no registers, so no `len`")),
        Expr::Negate(inner, _) => {
            let (value, dimension) = evaluate(inner)?;
            Ok((-value, dimension))
        }
        Expr::Binary {
            op,
            left,
            right,
            span,
        } => {
            let ((a, da), (b, db)) = (evaluate(left)?, evaluate(right)?);
            let (value, dimension) =
                match op {
                    '+' | '-' if da != db => {
                        return Err(span.error(format!(
                            "{} and {} cannot be added",
                            da.describe(),
                            db.describe()
                        )))
                    }
                    '+' => (a + b, da),
                    '-' => (a - b, da),
                    '*' => (a * b, da.times(db)),
                    '/' => (a / b, da.over(db)),
                    '^' if da != Dimension::PLAIN || db != Dimension::PLAIN => {
                        return Err(span.error("a power takes plain numbers, without units"))
                    }
                    '^' => (a.powf(b), Dimension::PLAIN),
                    _ => return Err(span.error(
                        "a device file has no remainder: `%` written right after a number is a \
                         percentage, as in `0.1%`",
                    )),
                };
            if !value.is_finite() {
                return Err(span.error("the result is not a finite number"));
            }
            Ok((value, dimension))
        }
    }
}

/// A number and its suffix, in SI units with its dimension.
fn number(value: f64, suffix: Option<&str>, span: Span) -> Result<(f64, Dimension), Error> {
    let find =
        |table: &[(&str, f64)], unit: &str| table.iter().find(|(u, _)| *u == unit).map(|&(_, n)| n);
    let Some(unit) = suffix else {
        return Ok((value, Dimension::PLAIN));
    };
    if unit == "pi" {
        Ok((value * PI, Dimension::PLAIN))
    } else if unit == "%" {
        Ok((value / 100.0, Dimension::PLAIN))
    } else if let Some(per_second) = find(&TIME_UNITS, unit) {
        Ok((value / per_second, Dimension::TIME))
    } else if let Some(hertz) = find(&FREQUENCY_UNITS, unit) {
        Ok((value * hertz, Dimension::FREQUENCY))
    } else if let Some(per_kelvin) = find(&TEMPERATURE_UNITS, unit) {
        Ok((value / per_kelvin, Dimension::TEMPERATURE))
    } else {
        Err(span.error(format!(
            "`{unit}` is not a unit; use s, ms, us (or µs), ns; Hz, kHz, MHz, GHz; K, mK, uK; \
             % or pi"
        )))
    }
}

/// The tokens with each `%` that follows a number with no unit joined to it as that number's
/// suffix, so `0.1%` reads as one number.
fn percentages(tokens: Vec<Token>) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::with_capacity(tokens.len());
    for token in tokens {
        if token.kind == TokenKind::Percent {
            if let Some(Token {
                kind: TokenKind::Number { suffix, .. },
                ..
            }) = out.last_mut()
            {
                if suffix.is_none() {
                    *suffix = Some("%".to_string());
                    continue;
                }
            }
        }
        out.push(token);
    }
    out
}

/// A cursor over a device file's tokens.
struct Reader {
    tokens: Vec<Token>,
    at: usize,
}

impl Reader {
    fn peek(&self) -> &Token {
        &self.tokens[self.at.min(self.tokens.len() - 1)]
    }

    fn next(&mut self) -> Token {
        let token = self.peek().clone();
        if self.at < self.tokens.len() {
            self.at += 1;
        }
        token
    }

    fn is(&self, kind: &TokenKind) -> bool {
        &self.peek().kind == kind
    }

    fn unexpected(&self, wanted: &str) -> Error {
        let token = self.peek();
        token.span.error(format!(
            "expected {wanted}, found {}",
            token.kind.describe()
        ))
    }

    fn expect(&mut self, kind: TokenKind, wanted: &str) -> Result<Token, Error> {
        if self.is(&kind) {
            Ok(self.next())
        } else {
            Err(self.unexpected(wanted))
        }
    }

    fn skip_separators(&mut self) {
        while matches!(self.peek().kind, TokenKind::LineEnd | TokenKind::Semicolon) {
            self.next();
        }
    }

    /// Whether the next token ends a setting: `;`, a line end, `}` or the end of the file.
    fn at_setting_end(&self) -> bool {
        matches!(
            self.peek().kind,
            TokenKind::LineEnd | TokenKind::Semicolon | TokenKind::CloseBrace | TokenKind::End
        )
    }

    /// An item ends at a line end, a `;` or the end of the file.
    fn item_end(&mut self) -> Result<(), Error> {
        match self.peek().kind {
            TokenKind::LineEnd | TokenKind::Semicolon => {
                self.next();
                Ok(())
            }
            TokenKind::End => Ok(()),
            _ => Err(self.unexpected("the end of the line")),
        }
    }

    /// An arithmetic expression, worked out.
    fn value(&mut self) -> Result<Value, Error> {
        let span = self.peek().span;
        let expr = expression(&self.tokens, &mut self.at)?;
        let (value, dimension) = evaluate(&expr)?;
        Ok(Value {
            value,
            dimension,
            span,
        })
    }

    /// A qubit's number: a whole number below [`MAX_DEVICE_QUBITS`].
    fn qubit_number(&mut self) -> Result<(usize, Span), Error> {
        let value = self.value()?;
        Ok((whole(&value, MAX_DEVICE_QUBITS - 1)?, value.span))
    }

    /// `qubits = range { "," range }`, each number with where its range was written.
    fn qubits(&mut self) -> Result<Vec<(usize, Span)>, Error> {
        let mut qubits = Vec::new();
        loop {
            let (first, span) = self.qubit_number()?;
            if self.is(&TokenKind::DotDot) {
                self.next();
                let end = self.value()?;
                let end = whole(&end, MAX_DEVICE_QUBITS)?;
                qubits.extend((first..end).map(|q| (q, span)));
            } else {
                qubits.push((first, span));
            }
            if !self.is(&TokenKind::Comma) {
                return Ok(qubits);
            }
            self.next();
        }
    }

    /// A gate's name, or a group of gates.
    fn gate_name(&mut self) -> Result<(GateName, Span), Error> {
        let span = self.peek().span;
        let TokenKind::Name(name) = self.peek().kind.clone() else {
            return Err(self.unexpected("a gate's name, `one_qubit` or `two_qubit`"));
        };
        self.next();
        let gate = match name.as_str() {
            "one_qubit" => GateName::Group(1),
            "two_qubit" => GateName::Group(2),
            _ => match GateKind::ALL.iter().find(|k| k.name() == name) {
                Some(kind) => GateName::One(*kind),
                None => {
                    return Err(span.error(format!(
                        "`{name}` is not a gate; use one of {}, or `one_qubit` or `two_qubit`",
                        GateKind::ALL
                            .iter()
                            .map(|k| format!("`{}`", k.name()))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )))
                }
            },
        };
        Ok((gate, span))
    }

    /// `block = "{" { setting | ";" | line end } "}"`.
    fn block(&mut self, what: &str) -> Result<Vec<Setting>, Error> {
        self.expect(
            TokenKind::OpenBrace,
            &format!("`{{` to open the {what}'s settings"),
        )?;
        let mut settings = Vec::new();
        loop {
            self.skip_separators();
            match self.peek().kind {
                TokenKind::CloseBrace => {
                    self.next();
                    return Ok(settings);
                }
                TokenKind::End => return Err(self.unexpected("`}` to close the block")),
                _ => {}
            }
            let span = self.peek().span;
            let TokenKind::Name(name) = self.peek().kind.clone() else {
                return Err(self.unexpected("a setting's name"));
            };
            self.next();
            let mut values = Vec::new();
            if !self.at_setting_end() && !matches!(self.peek().kind, TokenKind::Name(_)) {
                values.push(self.value()?);
                while self.is(&TokenKind::Comma) {
                    self.next();
                    values.push(self.value()?);
                }
            }
            let word = match self.peek().kind.clone() {
                TokenKind::Name(word) => Some((word, self.next().span)),
                _ => None,
            };
            if !self.at_setting_end() {
                return Err(self.unexpected("`;`, the end of the line or `}` after the setting"));
            }
            settings.push(Setting {
                name,
                span,
                values,
                word,
            });
        }
    }
}

/// A plain whole number from 0 to `largest`.
fn whole(value: &Value, largest: usize) -> Result<usize, Error> {
    let v = value.value;
    if value.dimension != Dimension::PLAIN || v.fract() != 0.0 || v < 0.0 || v > largest as f64 {
        return Err(value.span.error(format!(
            "a qubit's number is a whole number from 0 to {largest}"
        )));
    }
    Ok(v as usize)
}

#[cfg(test)]
#[path = "../../tst/lang/device_file_tests.rs"]
mod tests;
