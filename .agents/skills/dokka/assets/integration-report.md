# Dokka: [scope]

## Runtime and versions
- runner/build tool/JVM:
- Dokka mode/version/plugins:
- Kotlin/Gradle/AGP or Maven versions:

## Documentation contract
- modules/source sets/platforms:
- visibility/deprecation/generated policy:
- undocumented warning policy:
- include files/samples:
- source/external links:

## Output and publication
- formats/tasks or goals:
- output directories/customization:
- aggregation edges/module paths:
- archive/classifier/publication:

## Proof
| scenario | expected | observed |
|---|---|---|
| generation | entry page and intended modules | |
| seeded undocumented API | warning/failure per policy | |
| links and samples | resolve/render; ambiguous KDoc links use the unconditional 2.3.0 resolver; Javadoc snippets/Markdown render where used | |
| repeated generation | stable/up-to-date; configuration-cache reuse and DGP v2 Project Isolation where enabled | |
| local publication | intended archive/classifier | |

## Migration and limitations
- removed DGP v1 APIs/helpers and ineffective K2/old KDoc-resolution flags (2.3.0):
- Alpha/experimental/unverified behavior:
