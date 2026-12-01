---
name: agent-skills-standard
description: "Audits Agent Skills packages/commits, counts GPT-5.6 context tokens, and implements client support. Use for skill create/update gates, token deltas, package/spec/portability audits, catalog migration, or client discovery/activation/resource loading. Don't use for third-party install/update, AGENTS.md rules, or session-friction mining."
compatibility: "Python 3.11+; PyYAML for audit-package.py; tiktoken>=0.14 for count-context.py."
metadata:
  category: "agent-tooling"
  source: "https://agentskills.io/home"
  sourceVersion: "agentskills/agentskills@217be548739f21d6008915c29aefe320ea1a90af"
  createdBy: "github-copilot/gpt-5.6-sol"
  createdAt: "2026-08-30T11:28:53+02:00"
  updatedBy: "github-copilot/gpt-6.1-sol"
  updatedAt: "2026-11-17T21:25:29+01:00"
---

# Agent Skills standard

PATHS: resources resolve from the activated package. `<skill-directory>` below = that package path; target repositories are separate. Never assume bundled scripts exist in the target's `scripts/`.

## 1. Route

- create: `skill-creator` -> 2,3,5,6
- revise: domain edit -> 2,3,5,6
- package audit: 2,3
- catalog migration: 2,3(all),4
- client implementation: 2,4,5
- repo commit with skill changes: 6
- third-party install/update: `npx skills`; STOP unless audit requested

## 2. Pin spec

1. READ current [spec](https://agentskills.io/specification).
2. RECORD immutable revision; compare `metadata.sourceVersion` (baseline only).
3. SEPARATE shared fields from client extensions (`context`, hooks, invocation controls).

## 3. Audit+count package

1. READ `references/package-spec.md`.
2. RUN:
   ```bash
   python3 <skill-directory>/scripts/audit-package.py path/to/skill
   skills-ref validate path/to/skill  # iff installed
   ```
3. CHECK: spec errors; package integrity; coherent scope; decisions; done criteria; progressive disclosure; root-relative resources.
4. Any created/changed `SKILL.md`, direct `references/*`, or direct `assets/*` -> RUN from skill repository:
   ```bash
   python3 <skill-directory>/scripts/count-context.py --root . --baseline HEAD path/to/skill
   ```
5. RECORD encoding, core/resource/total tokens, baseline, delta. New package baseline=0. Local count=`o200k_base` ordinary text; provider framing/tools excluded.
6. Trigger/output concerns -> READ `references/evaluation.md`.
7. OUT: copy `assets/audit-report.md`; include package, spec revision, token count+delta, exact results, warnings, unverified clients.

## 4. Catalog/client

### Catalog migration

1. INVENTORY `(name, packageRoot, scope, source)` for every `SKILL.md`.
2. COLLISION: deterministic precedence; project > user; report winner+shadowed.
3. MOVE whole package, including referenced resources.
4. KEEP shared metadata values strings; client config outside shared frontmatter unless supported extension.
5. VALIDATE all packages+links; exercise discovery+activation per client.

### Client implementation

1. READ `references/client-lifecycle.md`.
2. DEFINE scopes+precedence+trust. Include `.agents/skills/` for interoperability.
3. BOUND scan roots/depth/count/size; skip VCS/dependencies/build/cache.
4. STRICT YAML first; diagnostics retained. Skip unparseable or empty-description package. Compatibility fallback only after strict failure.
5. DISCLOSE catalog only: `name`, `description`, activation locator/id.
6. ACTIVATE by file read or enum-constrained tool; return package root.
7. LOAD resources JIT; normalize path; enforce root containment+normal approvals.
8. SUPPORT explicit activation, list, diagnostics, reload, disable, trust.

## 5. Behavioral proof

1. Fresh client session: multiple valid packages + malformed fixture.
2. ASSERT startup=catalog metadata only; match loads intended body/resource once; near-miss no load.
3. ASSERT collision precedence+diagnostic; untrusted/invalid content never enters model context.
4. ASSERT missing resource, malformed YAML, empty description, symlink escape => actionable failure.
5. ASSERT reload handles add/change/delete. Measure catalog+activated size; enforce limits.
6. Trigger/output eval -> READ `references/evaluation.md`; compare with no-skill/previous baseline.

## 6. Commit gate

1. INSPECT status+full diff; enumerate created/changed/renamed/deleted packages+catalog effects.
2. RUN each changed package:
   ```bash
   python3 <skill-directory>/scripts/audit-package.py path/to/skill --strict
   python3 <skill-directory>/scripts/count-context.py --root . --baseline HEAD path/to/skill
   ```
3. RECORD final encoding, token total, baseline, delta; recalculate after every later AI-facing edit.
4. RUN repo metadata validator + local-link checker.
5. Catalog changed -> update it; RUN:
   ```bash
   npx skills add . --list
   ```
6. REQUIRE final-file behavioral proof.
7. CHECK metadata policy: `category` first; `source`, `sourceVersion`, `createdBy`, `createdAt`, `updatedBy`, `updatedAt`.
8. CHECK staged diff: secrets, generated/cache files, broken/untracked resources, unrelated edits.
9. COMMIT only after audits, token count, discovery, links, metadata, behavior, staged diff pass; use repo convention.

## Fail

- spec newer than baseline -> read delta first
- PyYAML absent -> disposable install OR `skills-ref validate`; no line parser
- `skills-ref` != client -> report both; classify deliberate compatibility
- duplicate name -> no silent winner
- resource escapes root -> reject absent explicit trusted policy
- activation unobservable -> instrument before grading
- host cannot exercise path -> finish reachable checks; mark unverified
