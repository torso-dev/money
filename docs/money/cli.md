# Command line

You need [Rust](https://rust-lang.org/tools/install/) 1.99 or later to install it:

```sh
$ cargo install --git https://github.com/torso-dev/money --locked torso-money-cli
```

```sh
$ torso-money split 100.00 EUR --parts 3
$ torso-money cash 17.97 CHF --region CH
$ torso-money tax invoice.json --level group
$ torso-money convert 100 EUR --rate EUR/USD=1.0832
```

`tax` reads the lines and rates from a file, or from standard input with `-`:

```json title="invoice.json"
{
  "rates": [{ "id": "vat", "percent": "20" }],
  "lines": [{ "amount": { "amount": "9.99", "currency": "GBP" }, "rates": ["vat"] }]
}
```

`--json` prints JSON, with amounts as strings. `torso-money --help` lists every command, and
`torso-money <command> --help` has examples.
