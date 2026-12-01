# Bind and run Cucumber scenarios

## Select the runner and glue

1. Inspect the project's dependency lock, runner config, and invocation in CI. For Cucumber.js, use the installed `@cucumber/cucumber`; match its support-code loading mode (`import` for ESM, `require` for CommonJS when explicit loading is needed). For Cucumber-JVM, inspect the test engine, feature selectors/resources, and glue packages; use the repository's Gradle/Maven task. Other Gherkin runners implement their own discovery, table transforms, hook APIs, and CLI options. Confirm them against the installed release rather than translating flags by name.
2. Compare the **expanded step text** with the whole registered glue set, irrespective of `Given`, `When`, or `Then`. Prefer a literal phrase or a narrow [Cucumber Expression](https://cucumber.io/docs/cucumber/cucumber-expressions): `{int}` for integers, `{string}` for quoted fields, `{word}` for a single word. Use regex when a matching constraint needs it; do not mix regex constructs and expression syntax in one pattern. Use a named parameter type when a recurring domain value needs one canonical conversion. Avoid catch-all placeholders that overlap existing definitions.
3. Accept converted parameters first, in order, followed by the Data Table or Doc String argument if present. In Cucumber.js use `hashes()` for a header/rows table and `rowsHash()` for a two-column key/value table. Use the runner's APIs to convert fields and keep the semantic values in the feature. Cucumber-JVM table conversions are a separate contract.
4. Group glue by domain concept; share adapters and helpers directly, not by calling another step by text. Put mutable context in a scenario-scoped World or dependency scope. The Cucumber.js sample uses `function` to access World via `this`; an arrow does not receive that binding (the pinned runner also exposes a `world` helper during steps/hooks). Allocate resources per scenario, or namespace them so parallel runs cannot collide. Keep business-visible preconditions in `Given`; use hooks for infrastructure and cleanup that tolerate partial setup. Await the action and use assertions that throw or reject: `return false` is not a mismatch assertion.

## Validate selection, matching, and behavior

- Start with one file or scenario line via the existing runner. Inspect the effective feature paths, profiles, glue and tag expressions when it selects zero cases. Tags on `Feature`, `Rule`, and `Scenario Outline` apply to descendants; tags on `Examples` apply to its expanded rows. Use tags with actual consumers, such as a smoke lane or conditional hook. Confirm which rows ran after filtering.
- On Cucumber.js, `--dry-run` loads support code and enumerates matches without executing steps or hooks. Its exit status alone is not proof: undefined and ambiguous steps are reported but do not cause failure in dry run. Read diagnostics and counts. Use a real run to verify assertions and cleanup. For another runner, use its version-specific equivalent, if available.
- Run a case alone, then run related cases together when changing shared glue, hooks, selection, or state. Exercise the parallel mode only when the project uses or is adopting it. A run that depends on scenario order is an isolation defect. Fix that dependency rather than adding sleeps or retries.
- For CI, invoke the checked-in runner with the pinned dependency set, explicit selection and existing reporter. Treat unexpected pending/skipped/undefined/ambiguous results and zero selected scenarios as failures. Keep reports local or as authorized CI artifacts; sanitize attachments and logs before sharing.

## Run the bundled Cucumber.js example

Copy `assets/reservations.feature`, `assets/reservations.cjs` and `assets/reservations-steps.cjs` into the same empty disposable directory; run these commands **from that copy**, not the skill or target repository. Use a Node version supported by `@cucumber/cucumber` 13.3.0 (22, 24, or 26+).

```sh
npm install --ignore-scripts --no-save --no-package-lock @cucumber/cucumber@13.3.0
./node_modules/.bin/cucumber-js --require reservations-steps.cjs reservations.feature --dry-run --format summary
./node_modules/.bin/cucumber-js --require reservations-steps.cjs reservations.feature --format summary
```

Expect four scenarios selected: three outline rows exercising below, at, and above available stock, plus a separate scenario asserting the exact multiline confirmation. The real run must pass all four. For assertion sensitivity, change only the expected remaining quantity from `0` to `1` for the exact-stock row in the disposable copy; require that case to fail on its `Then`, not on discovery or setup. Do not retain the changed copy. The example uses its own small reservation implementation, not the consumer application's service.

Sources: [step definitions](https://cucumber.io/docs/cucumber/step-definitions), [API and hooks](https://cucumber.io/docs/cucumber/api/), [step organization](https://cucumber.io/docs/gherkin/step-organization), [anti-patterns](https://cucumber.io/docs/guides/anti-patterns), Cucumber.js 13.3.0 [configuration](https://github.com/cucumber/cucumber-js/blob/v13.3.0/docs/configuration.md), [World](https://github.com/cucumber/cucumber-js/blob/v13.3.0/docs/support_files/world.md), [Data Table API](https://github.com/cucumber/cucumber-js/blob/v13.3.0/docs/support_files/data_table_interface.md), [filtering](https://github.com/cucumber/cucumber-js/blob/v13.3.0/docs/filtering.md), and [dry run](https://github.com/cucumber/cucumber-js/blob/v13.3.0/docs/dry_run.md).
