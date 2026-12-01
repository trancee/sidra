# Formulating Gherkin examples

Use the official [BDD practices](https://cucumber.io/docs/bdd/) to discover rules and examples before automating them. Start with one ordinary example and one boundary or rejection that could change the rule. Use different scenarios when the cause, expected outcome, or stakeholder explanation changes. Keep genuine sequences together when their ordering is the behavior (for example, two attempts for an idempotency rule); intermediate UI mechanics do not make a journey.

## Choose the structure

| Construct | Use it for | Check |
| --- | --- | --- |
| `Feature:` | One capability per `.feature` file | Title identifies the capability; description adds rationale only when needed. Descriptions are not executable steps. |
| `Rule:` | A named business rule with its examples | The runner supports `Rule` (Gherkin 6+). Subsequent scenarios belong to the rule until the next `Rule` or end of file; dedenting does not end a rule. |
| `Background:` | Short setup that readers need for every scenario in the enclosing Feature or Rule | One per scope, before its scenarios. It runs after scenario `Before` hooks; Feature setup also applies to scenarios inside Rules, before their Rule setup. Keep rule-defining inputs visible where they vary. |
| `Scenario:` | An independent concrete example | Default for one case or cases that tell different stories. `Example:` is an alias. |
| `Scenario Outline:` + `Examples:` | The same rule and step flow over multiple meaningful input/output tuples | Each data row becomes a separate scenario. Use matching `<column>` headers; substitution occurs before step matching, including in multiline arguments. Check every expanded row, including empty cells and quoting. |
| Data Table | One step needs a structured record or collection | It is one argument, not a series of scenarios. Put headers on a collection of records; use key/value rows for a single record if the runner's chosen transform expects them. |
| Doc String | A multiline payload, message, or document whose content matters to the contract | Pass it as one argument; indentation past the opening delimiter is preserved after dedenting. A content-type label is not schema validation. |

See the [Gherkin reference](https://cucumber.io/docs/gherkin/reference) for exact grammar. Use colons on section headers, not after step keywords (`Given: a patron` is wrong; `Given a patron with this profile:` is valid). Match the project's dialect; put a [supported language declaration](https://cucumber.io/docs/gherkin/languages) on the first line when the file needs to declare it explicitly. In table cells, escape newline as `\n`, pipe as `\|`, and backslash as `\\`. When expanding a table or Doc String within an outline, inspect its final values instead of assuming they match the raw examples text.

## Review the language

- `Given`: name the facts that make this example distinct. Put the available stock in the example, not in an invisible hook, when quantity drives the rule.
- `When`: use one focal event by default. Keep action inputs on the action when that reads naturally; for example, “the patron requests 3 copies” is clearer than preparing a separate request in `Given` solely to enforce a style rule.
- `Then`: specify a public outcome with a concrete expected value or stable domain status. In a service contract, response status/fields or a published event can be the public result; SQL rows, locators, and private calls are usually not. A refusal may also need to prove that no stock or credit was consumed.
- `And` / `But`: continue the current phase where natural. They do not create another matching namespace.

## Source choices

[Cucumber](https://cucumber.io/docs/) controls grammar and automation semantics. The [OpenCode example](https://github.com/angelo-v/opencode-playground/blob/main/.opencode/skills/bdd-gherkin/SKILL.md) informs domain language and focused scenarios; the [QA Skills example](https://qaskills.sh/skills/qaskills/bdd-gherkin-patterns) informs isolation and CI. Treat one focal event, short Backgrounds, sparse tags, and targeted questions as defaults, not grammar requirements. Neither secondary example determines runner flags or APIs.
