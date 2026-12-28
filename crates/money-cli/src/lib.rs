//! The `torso-money` command line. Amounts are decimal text, never floats, and `--json` prints them
//! as strings.

use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use serde::Serialize;
use torso_money::fx::{Rate, cross, triangulate};
use torso_money::tax::{
    Prices, RoundingLevel, TaxLine, TaxPolicy, TaxRate, calculate, net_for_gross,
};
use torso_money::{
    Currency, Decimal, Money, Rounding, RoundingMode, allocate, cash, parse_decimal,
};

/// The `torso-money` command line.
#[derive(Parser)]
#[command(
    name = "torso-money",
    version,
    about = "Exact money maths on decimal amounts: rounding, cash rounding, splits, tax and FX.",
    styles = torso_cli_support::STYLES,
    arg_required_else_help = true,
    after_help = torso_cli_support::examples(&[
        ("Look up a currency by code or number", "torso-money currency EUR"),
        ("Round to the minor unit", "torso-money round 2.675 USD --mode half-up"),
        ("Round a cash total by the local rules", "torso-money cash 17.97 CHF --region CH"),
        ("Split a bill three ways with no lost cents", "torso-money split 100.00 EUR --parts 3"),
        ("Tax for an invoice in a JSON file", "torso-money tax invoice.json --level group"),
        ("Convert at a rate you give", "torso-money convert 100 EUR --rate EUR/USD=1.0832"),
    ]),
)]
pub struct Cli {
    /// Print JSON instead of text (amounts as strings).
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

impl std::fmt::Debug for Cli {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cli").finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum Mode {
    /// Ties to the even neighbour (banker's rounding).
    HalfEven,
    /// Ties away from zero.
    HalfUp,
    /// Ties towards zero.
    HalfDown,
    /// Ties towards positive infinity.
    HalfCeiling,
    /// Ties towards negative infinity.
    HalfFloor,
    /// Away from zero.
    Up,
    /// Towards zero (truncate).
    Down,
    /// Towards positive infinity.
    Ceiling,
    /// Towards negative infinity.
    Floor,
}

impl From<Mode> for RoundingMode {
    fn from(m: Mode) -> Self {
        match m {
            Mode::HalfEven => Self::HalfEven,
            Mode::HalfUp => Self::HalfUp,
            Mode::HalfDown => Self::HalfDown,
            Mode::HalfCeiling => Self::HalfCeiling,
            Mode::HalfFloor => Self::HalfFloor,
            Mode::Up => Self::Up,
            Mode::Down => Self::Down,
            Mode::Ceiling => Self::Ceiling,
            Mode::Floor => Self::Floor,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum Level {
    /// Round the tax on each line.
    Line,
    /// Round once per rate, over the lines that have it (the EU's VAT per rate).
    Group,
    /// Round once, on the whole invoice.
    Total,
}

#[derive(Subcommand)]
enum Command {
    /// An ISO 4217 currency, or every one with --list.
    #[command(after_help = torso_cli_support::examples(&[
        ("By code or by number", "torso-money currency 978"),
        ("Every current currency", "torso-money currency --list"),
        ("Legal tender in Switzerland", "torso-money currency --region CH"),
    ]))]
    Currency {
        /// A code (EUR) or a numeric code (978).
        #[arg(value_name = "CODE")]
        code: Option<String>,
        /// List the current currencies (with --historic, all of them).
        #[arg(long)]
        list: bool,
        /// Include withdrawn currencies in --list.
        #[arg(long)]
        historic: bool,
        /// Only those legal tender in this region (ISO 3166 alpha-2).
        #[arg(long)]
        region: Option<String>,
    },
    /// Rounds an amount: to the minor unit, to --places, or to an --increment.
    #[command(after_help = torso_cli_support::examples(&[
        ("To the cent, ties away from zero", "torso-money round 2.675 USD --mode half-up"),
        ("To three places", "torso-money round 2.6754 USD --places 3"),
        ("To the nearest 0.05", "torso-money round 1.024 CHF --increment 0.05"),
    ]))]
    Round {
        /// The amount, as decimal text: `2.675`.
        amount: String,
        /// An ISO 4217 code: `USD`.
        currency: String,
        /// How to round.
        #[arg(long, value_enum, default_value = "half-even")]
        mode: Mode,
        /// Round to this many decimal places instead of the currency's minor unit.
        #[arg(long, conflicts_with = "increment")]
        places: Option<u32>,
        /// Round to a multiple of this instead: `0.05`.
        #[arg(long)]
        increment: Option<String>,
    },
    /// Rounds a cash total by the rules for its currency and region.
    #[command(after_help = torso_cli_support::examples(&[
        ("Swiss cash rounds to 0.05", "torso-money cash 17.97 CHF --region CH"),
        ("Every cash rule and its source", "torso-money cash --rules"),
    ]))]
    Cash {
        /// The total, as decimal text.
        #[arg(required_unless_present = "rules")]
        amount: Option<String>,
        /// An ISO 4217 code.
        #[arg(required_unless_present = "rules")]
        currency: Option<String>,
        /// ISO 3166 alpha-2 (EUR rounding is per country: FI, NL, BE, IE, IT, SK).
        #[arg(long)]
        region: Option<String>,
        /// Override the rule's tie handling.
        #[arg(long, value_enum)]
        mode: Option<Mode>,
        /// List every cash rule with its source instead.
        #[arg(long)]
        rules: bool,
    },
    /// Splits an amount into equal parts, or by --ratios, with no lost or extra cents.
    #[command(after_help = torso_cli_support::examples(&[
        ("Three equal parts", "torso-money split 100.00 EUR --parts 3"),
        ("By ratios", "torso-money split 1000 JPY --ratios 1,2,3"),
        ("In cash, to the nearest 0.05", "torso-money split 10.00 CHF --parts 3 --unit 0.05"),
    ]))]
    Split {
        /// The amount, as decimal text.
        amount: String,
        /// An ISO 4217 code.
        currency: String,
        /// Number of equal parts.
        #[arg(long, conflicts_with = "ratios")]
        parts: Option<usize>,
        /// Comma-separated ratios: 1,1,2 or 0.25,0.75.
        #[arg(long, value_delimiter = ',')]
        ratios: Option<Vec<String>>,
        /// Allocate in multiples of this (0.05 for cash) instead of the minor unit.
        #[arg(long)]
        unit: Option<String>,
    },
    /// Calculates tax from a JSON file (or - for stdin): {"rates": [...], "lines": [...]}.
    #[command(after_help = torso_cli_support::examples(&[
        ("Rounding once per rate", "torso-money tax invoice.json --level group"),
        ("Prices that include tax, from stdin", "torso-money tax - --inclusive < receipt.json"),
    ]))]
    Tax {
        /// The JSON file, or - for stdin.
        #[arg(value_name = "FILE")]
        input: PathBuf,
        /// Line amounts include tax.
        #[arg(long)]
        inclusive: bool,
        /// Where tax is rounded.
        #[arg(long, value_enum, default_value = "line")]
        level: Level,
        /// How to round.
        #[arg(long, value_enum, default_value = "half-up")]
        mode: Mode,
    },
    /// The net price that gives exactly this gross price.
    #[command(after_help = torso_cli_support::examples(&[
        ("A £10.00 shelf price at 20% VAT", "torso-money net-for 10.00 GBP --rates 20"),
        ("Two stacked rates", "torso-money net-for 11.50 CAD --rates 5,9.975"),
    ]))]
    NetFor {
        /// The gross price, as decimal text.
        gross: String,
        /// An ISO 4217 code.
        currency: String,
        /// Percentages, comma-separated: 20, or 5,9.975.
        #[arg(long, value_delimiter = ',', required = true)]
        rates: Vec<String>,
        /// How to round.
        #[arg(long, value_enum, default_value = "half-up")]
        mode: Mode,
    },
    /// Converts with a rate you give: --rate EUR/USD=1.0832.
    #[command(after_help = torso_cli_support::examples(&[
        ("At one rate", "torso-money convert 100 EUR --rate EUR/USD=1.0832"),
        (
            "Triangulated through the euro, the EU way",
            "torso-money convert 100 DEM --rate EUR/DEM=1.95583 --via EUR/FRF=6.55957 \
             --intermediate-places 3",
        ),
    ]))]
    Convert {
        /// The amount, as decimal text.
        amount: String,
        /// Its ISO 4217 code.
        currency: String,
        /// BASE/QUOTE=RATE (1 BASE = RATE QUOTE).
        #[arg(long, value_parser = rate, value_name = "BASE/QUOTE=RATE")]
        rate: Rate,
        /// Then through a second rate sharing a currency (triangulation).
        #[arg(long, value_parser = rate, value_name = "BASE/QUOTE=RATE")]
        via: Option<Rate>,
        /// Decimal places for the amount in the shared currency (EU rule: 3).
        #[arg(long, requires = "via")]
        intermediate_places: Option<u32>,
        /// How to round.
        #[arg(long, value_enum, default_value = "half-up")]
        mode: Mode,
    },
    /// The cross rate from two rates sharing a currency.
    #[command(after_help = torso_cli_support::examples(&[
        ("The USD/GBP rate from two euro rates", "torso-money cross EUR/USD=1.0832 EUR/GBP=0.8571"),
    ]))]
    Cross {
        /// The first rate: BASE/QUOTE=RATE.
        #[arg(value_parser = rate, value_name = "BASE/QUOTE=RATE")]
        first: Rate,
        /// The second rate, sharing a currency with the first.
        #[arg(value_parser = rate, value_name = "BASE/QUOTE=RATE")]
        second: Rate,
        /// Significant digits in the result.
        #[arg(long, default_value_t = 6)]
        digits: u32,
        /// How to round.
        #[arg(long, value_enum, default_value = "half-even")]
        mode: Mode,
    },
}

fn rate(s: &str) -> Result<Rate, String> {
    let (pair, value) = s.split_once('=').ok_or("expected BASE/QUOTE=RATE")?;
    let (b, q) = pair.split_once('/').ok_or("expected BASE/QUOTE=RATE")?;
    let c = |x: &str| Currency::from_code(x).map_err(|e| e.to_string());
    Rate::new(
        c(b)?,
        c(q)?,
        parse_decimal(value).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

fn money(amount: &str, currency: &str) -> Result<Money> {
    Money::parse(amount, currency).with_context(|| format!("{amount} {currency}"))
}

fn decimal(s: &str) -> Result<Decimal> {
    parse_decimal(s).with_context(|| s.to_owned())
}

struct Out {
    json: bool,
    w: io::StdoutLock<'static>,
}

impl Out {
    fn emit<T: Serialize>(&mut self, value: &T, text: impl FnOnce() -> String) -> Result<()> {
        if self.json {
            serde_json::to_writer_pretty(&mut self.w, value)?;
            writeln!(self.w)?;
        } else {
            writeln!(self.w, "{}", text())?;
        }
        Ok(())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CurrencyOut {
    code: &'static str,
    numeric: Option<String>,
    name: &'static str,
    minor_units: Option<u8>,
    withdrawn: Option<&'static str>,
    regions: &'static [&'static str],
}

impl From<Currency> for CurrencyOut {
    fn from(c: Currency) -> Self {
        Self {
            code: c.code(),
            numeric: c.numeric().map(|n| format!("{n:03}")),
            name: c.name(),
            minor_units: c.minor_units(),
            withdrawn: c.withdrawn(),
            regions: c.regions(),
        }
    }
}

fn currency_line(c: &CurrencyOut) -> String {
    let minor = c.minor_units.map_or("N.A.".to_owned(), |m| m.to_string());
    let status = c
        .withdrawn
        .map_or(String::new(), |w| format!(" (withdrawn {w})"));
    format!(
        "{} {} {} — {} minor units{status}",
        c.code,
        c.numeric.as_deref().unwrap_or("---"),
        c.name,
        minor
    )
}

/// Runs a parsed command line, printing any error.
pub fn run(cli: Cli) -> ExitCode {
    let out = Out {
        json: cli.json,
        w: io::stdout().lock(),
    };
    if let Err(e) = execute(cli.command, out) {
        let _ = writeln!(io::stderr(), "torso-money: {e:#}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[allow(clippy::too_many_lines)] // One arm per command.
fn execute(command: Command, mut out: Out) -> Result<()> {
    match command {
        Command::Currency {
            code,
            list,
            historic,
            region,
        } => {
            if list || region.is_some() {
                let all: Vec<CurrencyOut> = match &region {
                    Some(r) => Currency::for_region(r).map(Into::into).collect(),
                    None => Currency::all()
                        .filter(|c| historic || !c.is_historic())
                        .map(Into::into)
                        .collect(),
                };
                out.emit(&all, || {
                    all.iter().map(currency_line).collect::<Vec<_>>().join("\n")
                })
            } else {
                let Some(code) = code else {
                    bail!("give a currency code, or --list")
                };
                let c = match code.parse::<u16>() {
                    Ok(n) => Currency::from_numeric(n)?,
                    Err(_) => Currency::from_code(&code.to_ascii_uppercase())?,
                };
                let c = CurrencyOut::from(c);
                out.emit(&c, || currency_line(&c))
            }
        }
        Command::Round {
            amount,
            currency,
            mode,
            places,
            increment,
        } => {
            let m = money(&amount, &currency)?;
            let r = match (places, increment) {
                (Some(p), _) => m.round_with(Rounding::places(p, mode.into()))?,
                (None, Some(i)) => m.round_to(decimal(&i)?, mode.into())?,
                (None, None) => m.round(mode.into())?,
            };
            out.emit(&r, || r.to_string())
        }
        Command::Cash {
            amount,
            currency,
            region,
            mode,
            rules,
        } => {
            if rules {
                let all = cash::CashRule::all();
                return out.emit(&all, || {
                    all.iter()
                        .map(|r| {
                            format!(
                                "{} {:<3} {:>5} since {} — {}",
                                r.currency,
                                r.region.unwrap_or("*"),
                                r.increment,
                                r.since.unwrap_or("?"),
                                r.source
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                });
            }
            let (Some(amount), Some(currency)) = (amount, currency) else {
                bail!("give an amount and a currency, or --rules");
            };
            let r = cash::cash_round(
                &money(&amount, &currency)?,
                region.as_deref(),
                mode.map(Into::into),
            )?;
            out.emit(&r, || match r.rule {
                Some(rule) => format!(
                    "{} (rounding {}; to {} — {})",
                    r.total,
                    r.adjustment.amount_string(),
                    rule.increment,
                    rule.source
                ),
                None => format!("{} (cash isn't rounded here)", r.total),
            })
        }
        Command::Split {
            amount,
            currency,
            parts,
            ratios,
            unit,
        } => {
            let m = money(&amount, &currency)?;
            let unit = unit.as_deref().map(decimal).transpose()?;
            let shares = match (parts, ratios) {
                (Some(n), _) => allocate::split(&m, n, unit)?,
                (None, Some(r)) => {
                    let r = r.iter().map(|s| decimal(s)).collect::<Result<Vec<_>>>()?;
                    allocate::by_ratios(&m, &r, unit)?
                }
                (None, None) => bail!("give --parts or --ratios"),
            };
            out.emit(&shares, || {
                shares
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("\n")
            })
        }
        Command::Tax {
            input,
            inclusive,
            level,
            mode,
        } => {
            #[derive(serde::Deserialize)]
            struct Input {
                rates: Vec<TaxRate>,
                lines: Vec<TaxLine>,
            }
            let mut text = String::new();
            if input.as_os_str() == "-" {
                io::stdin().read_to_string(&mut text)?;
            } else {
                text =
                    std::fs::read_to_string(&input).with_context(|| input.display().to_string())?;
            }
            let i: Input = serde_json::from_str(&text).context("tax input")?;
            let policy = TaxPolicy {
                prices: if inclusive {
                    Prices::Inclusive
                } else {
                    Prices::Exclusive
                },
                level: match level {
                    Level::Line => RoundingLevel::Line,
                    Level::Group => RoundingLevel::Group,
                    Level::Total => RoundingLevel::Total,
                },
                mode: mode.into(),
            };
            let r = calculate(&i.lines, &i.rates, &policy)?;
            out.emit(&r, || {
                let mut s: Vec<String> = r
                    .rates
                    .iter()
                    .map(|t| {
                        format!(
                            "{:<12} {:>6} % on {:>14}  {:>12}",
                            t.rate,
                            t.percent,
                            t.base.amount_string(),
                            t.tax.amount_string()
                        )
                    })
                    .collect();
                s.push(format!("net   {}", r.net));
                s.push(format!("tax   {}", r.tax));
                s.push(format!("gross {}", r.gross));
                s.join("\n")
            })
        }
        Command::NetFor {
            gross,
            currency,
            rates,
            mode,
        } => {
            let rates = rates
                .iter()
                .enumerate()
                .map(|(i, p)| Ok(TaxRate::new(format!("r{i}"), decimal(p)?)))
                .collect::<Result<Vec<_>>>()?;
            let r = net_for_gross(&money(&gross, &currency)?, &rates, mode.into())?;
            out.emit(&r, || match &r {
                Some(n) => n.to_string(),
                None => format!("no net price gives exactly {gross} {currency}"),
            })
        }
        Command::Convert {
            amount,
            currency,
            rate,
            via,
            intermediate_places,
            mode,
        } => {
            let m = money(&amount, &currency)?;
            let r = match via {
                Some(v) => triangulate(
                    &m,
                    &rate,
                    &v,
                    intermediate_places.map(|p| Rounding::places(p, mode.into())),
                    mode.into(),
                )?,
                None => rate.convert(&m, mode.into())?,
            };
            out.emit(&r, || r.to_string())
        }
        Command::Cross {
            first,
            second,
            digits,
            mode,
        } => {
            let r = cross(&first, &second, digits, mode.into())?;
            out.emit(&r, || format!("{}/{}={}", r.base, r.quote, r.rate))
        }
    }
}
