# torso-money (CLI)

See [docs/money/cli.md](../../docs/money/cli.md) for how to install it.

```sh
torso-money currency EUR                      # or 978, --list, --region CH
torso-money round 2.675 USD --mode half-up    # 2.68 USD; or --places 3, --increment 0.05
torso-money cash 17.97 CHF --region CH        # 17.95 CHF, with the rule it used
torso-money cash --rules                      # every cash rounding rule and its source
torso-money split 100.00 EUR --parts 3        # 33.34, 33.33, 33.33
torso-money split 1000 JPY --ratios 1,2,3     # 167, 333, 500
torso-money split 10.00 CHF --parts 3 --unit 0.05
torso-money tax invoice.json --level group    # {"rates": [...], "lines": [...]}
torso-money tax - --inclusive < receipt.json
torso-money net-for 10.00 GBP --rates 20      # 8.33 GBP
torso-money convert 100 EUR --rate EUR/USD=1.0832
torso-money convert 100 DEM --rate EUR/DEM=1.95583 --via EUR/FRF=6.55957 --intermediate-places 3
torso-money cross EUR/USD=1.0832 EUR/GBP=0.8571 --digits 6
```

`--json` prints JSON, with amounts as strings. `--mode` is `half-even`, `half-up`, `half-down`,
`half-ceiling`, `half-floor`, `up`, `down`, `ceiling` or `floor`. The default is `half-even` for
`round` and `cross`, the rule's own for `cash`, and `half-up` for the rest.
