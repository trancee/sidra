---
name: gherkin
description: "Authors, reviews, and runs Gherkin executable specifications with Cucumber. Use when turning business rules into Given/When/Then scenarios, choosing Rule, Background, Scenario Outline, Data Tables or Doc Strings, wiring step definitions, or diagnosing missing, ambiguous, or flaky scenarios. Don't use for generic test design, unit-test structure, or UI automation without Gherkin."
compatibility: "Gherkin authoring is runner-independent; verify grammar features and glue with the project's installed runner. Bundled example uses Cucumber.js 13.3.0, Node.js 22, 24, or 26+, and npm."
metadata:
  category: "testing-quality"
  source: "https://cucumber.io/docs/gherkin/reference"
  sourceVersion: "Cucumber BDD and Gherkin reference (unversioned, checked 2026-11-20); Cucumber.js v13.3.0@4f2123366dfd5b9b030fb0010ada23752d710b14"
  createdBy: "github-copilot/gpt-6.2-sol"
  createdAt: "2026-11-20T13:52:10+01:00"
  updatedBy: "github-copilot/gpt-6.2-sol"
  updatedAt: "2026-11-20T13:52:10+01:00"
---

# BDD with Gherkin and Cucumber

## 1. Discover the rule

1. Classify the task: formulate specifications, review existing examples, automate approved examples, or diagnose a failing runner. Resolve skill references from this package; run the consumer's commands from its project root.
2. Read the acceptance criteria, existing features, and public contract. Identify the actor, triggering event, preconditions, observable result, and a contrasting boundary or refusal. For changed behavior, distinguish current behavior from the desired rule; existing code is not proof of intent.
3. Ask a focused question only if a decision changes an expected result and the sources cannot settle it. Do not invent thresholds, permissions, time rules, or error outcomes. Use the project's domain vocabulary. Route ordinary test-phase design to `arrange-act-assert` and test-first sequencing to `tdd`.

Gate: every proposed outcome follows from a named rule or is explicitly identified as unresolved.

## 2. Formulate independent examples

1. Organize a `.feature` file around one capability; name scenarios by the condition and outcome that distinguish them. Use `Rule` to group cases when it clarifies the contract.
2. State decisive context in `Given`, one focal event in `When`, and concrete public results in `Then`. Keep necessary ordered actions if the sequence itself is the behavior. Assert related consequences of that behavior without folding in an unrelated workflow. Hide selectors, transport mechanics, and fixture setup behind glue unless they are the contract under test.
3. Use a short `Background` only for readable preconditions shared by every scenario in scope. Use a `Scenario Outline` when changing the data still exercises the same rule and step flow. Use a Data Table or Doc String to supply a structured or multiline argument to one step. Read [formulation.md](references/formulation.md) for scope, substitution, escaping, and localization. Use [reservations.feature](assets/reservations.feature) as a concrete model, not as the consumer's requirements.

Gate: examples can be understood and run in isolation; all expected values and scenario-critical inputs are visible.

## 3. Bind only the requested behavior

1. For specification-only work, validate grammar and expected expansion with the project's parser if available, then stop; report unbound steps separately from syntax. For automation or diagnosis, read [automation.md](references/automation.md) for runner selection, step matching, state, and CI.
2. Reuse an existing definition only when it has the same meaning and side effects. Keep expressions narrow: matching ignores the step keyword, so changing `Given` to `When` cannot resolve ambiguity. Move reusable mechanics into ordinary helpers rather than calling steps by text.
3. Keep mutable state and fixtures scenario-scoped. Drive the real public seam, await completion, and assert actual results against the expected values in the feature. Preserve domain preconditions in visible steps and keep infrastructure teardown in hooks.

Gate: every expanded step has a single intended binding; the assertion observes the system, not its inputs or fixture.

## 4. Verify and report

1. Confirm the effective selection and expanded case count. A dry run checks loading and matching, not behavior; read its diagnostics even on exit zero. Execute the narrowest real scenarios covering the change. If shared glue or fixtures changed, also run the affected scenarios together.
2. Check both the expected outcome and any required unchanged state on refusal. For a newly added assertion, use the known failure or a controlled counterexample to confirm it can reject an incorrect outcome. Follow the bundled example procedure in [automation.md](references/automation.md) when no consumer runner is available and the task calls for demonstrating execution.
3. Report the rule, selected cases/rows, exact runner command and outcome, and any unbound, skipped, or unexecuted scope. Do not present drafted specifications or dry-run results as passing acceptance tests.

## Error Handling

- Parse error or missing scenario -> inspect dialect, section headers, `Rule` scope, `Examples` rows, effective paths, profiles, and tags. Check a concrete feature or row before widening the selection.
- Undefined step -> confirm glue loaded; compare expanded text, expression, parameter quoting and transformation. Generate a snippet only as a starting point for real glue.
- Ambiguous step -> identify all matching expressions across registered glue; consolidate equivalent definitions or narrow their phrases. Renaming a step keyword does not change matching.
- Matched but unexpectedly green -> check the `Then` uses an assertion that throws/rejects and the step observes the result of the focal action. Cucumber does not treat an ordinary returned `false` as an assertion failure.
- Passes alone, fails as a suite -> find shared state, colliding resources, or missing completion/cleanup. Do not mask the dependency with retries or sleeps.
