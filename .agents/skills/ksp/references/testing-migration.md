# Testing and migration

Sources: [quickstart](https://kotlinlang.org/docs/ksp-quickstart.html), [kapt migration](https://kotlinlang.org/docs/ksp-kapt-migration.html), [FAQ](https://kotlinlang.org/docs/ksp-faq.html), [KSP 2.3.14 release](https://github.com/google/ksp/releases/tag/2.3.14), and historical [KSP 2.3.12 release](https://github.com/google/ksp/releases/tag/2.3.12).

## Processor test pyramid

1. pure model/name/type-render helpers with exhaustive edge cases
2. KSP2 processor invocation/integration fixture containing annotation + processor/provider service + consumer
3. compile generated Kotlin/Java and execute representative consumer
4. diagnostic tests for malformed/unsupported/error/deferred symbols
5. multi-processor/multi-round generated dependency
6. incremental add/change/remove/rename/option/classpath matrix versus clean output
7. KMP/Android target/variant tasks and packaged processor JAR service entry

Assert generated API/behavior and diagnostics, not implementation visitation order. Text snapshots help review but compilation is required.

For current feature opt-in, test backing-field annotation/modifier ownership and named/unnamed function/property context parameters using the same immutable `apiFeatures` in the processor and visitors. Keep a default-disabled case and any explicitly supported historical 2.3.12 registration path separate.

Cover affected 2.3.14 symbol regressions: annotation applications with no arguments still expose vararg parameters in `KSAnnotation.arguments`; array-typed `KSAnnotation.defaultArguments` no longer get a JVM-only fallback empty array; type-alias bounds in `KSTypeParameter.bounds` preserve the corrected type-argument behavior. Compare platform models rather than normalizing away differences in generator code.

For relevant build defects, test concurrent KSP executions reading library symbols (fixed handler-cleanup regression), and incremental invocations with no dirty files that legitimately skip processor execution. External side effects must not be required for a successful no-change build.

## kapt migration

Inventory each `kapt`/`annotationProcessor` dependency and confirm that exact library/version supports KSP. Migrate one processor family at a time:
- apply KSP2 plugin
- move only supported processor dependency to exact `ksp*` configuration
- preserve required runtime/annotation dependencies and processor options
- compare generated API/diagnostics/runtime behavior and clean/incremental builds
- migrate all changed generated callers
- remove that processor's kapt configuration; retain kapt only for other unsupported processors

A Java annotation processor is not automatically a KSP processor.

## KSP1 migration

KSP 2.3.0 decoupled versioning from Kotlin and stopped being a compiler plugin; current KSP has removed KSP1. Replace old `<kotlin>-<ksp>` versions, remove `ksp.useKSP2` toggles/compiler-daemon debug paths, verify KSP2 API behavior differences/error types, and move heap/debug configuration to Gradle daemon.
