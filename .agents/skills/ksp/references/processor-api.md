# Processor and symbol API

Sources: [overview](https://kotlinlang.org/docs/ksp-overview.html) and [symbol model](https://kotlinlang.org/docs/ksp-additional-details.html).

Entry points:
- `SymbolProcessorProvider.create(environment)` -> one processor instance
- `SymbolProcessor.process(resolver)` -> deferred `List<KSAnnotated>`
- `finish()` -> successful finalization
- `onError()` -> cleanup after reported/thrown error

Environment provides options, Kotlin version, code generator, logger, and platform info. Resolver exposes source/generated symbols and declarations.

Prefer narrow roots:
- `getSymbolsWithAnnotation(fqName)` for annotations
- `getClassDeclarationByName()` for one known type
- `getDeclarationsFromPackage()` for a defined package contract
- `getAllFiles()` only for genuinely global processing
- `getNewFiles()` for files generated in the prior round

KSP models declarations/types, not expressions/statements. It reads Java and Kotlin through one model, but language differences remain.

Resolution is explicit and expensive: inspect `KSTypeReference.element`/referenced names before `resolve()`. After resolution handle `KSType.isError`, declaration/type parameters, arguments/variance/star projections, nullability, aliases, flexible/platform types, expect/actual, visibility, local/anonymous declarations, and missing `qualifiedName`/`containingFile`.

Use `validate()` only as broad convenience. Define the exact required properties; defer only source symbols that can become valid from later generated files. Classpath/library error types cannot be fixed by another source-generation round.

Diagnostics use `KSPLogger.error/warn/info` and attach the closest offending `KSNode`. Avoid dumping symbol/source content that may contain secrets.

## Backing fields (introduced in KSP 2.3.12)

KSP 2.3.12 explicitly models Kotlin/Java backing fields for properties ([#2873](https://github.com/google/ksp/issues/2873)). New behavior is opt-in so existing processors are not broken.

After opt-in, observe:
- `Resolver.getSymbolsWithAnnotation` returns a `KSBackingField` when the annotation targets a field (previously a `KSProperty`).
- `Resolver.effectiveJavaModifiers` returns fewer modifiers for a `KSPropertyDeclaration` that has a backing field, since JVM-specific annotations attach to the backing field; call it on the property's `KSBackingField` for JVM modifiers.
- Java fields are modeled as properties with backing fields; some modifiers move to the backing field.
- `KSBackingField.property` identifies the owning property; don't substitute the field declaration's name/identity for that property's declaration.

Historical KSP 2.3.12 opt-in required both steps simultaneously (neither alone was supported); retain this branch only for processors intentionally supporting that release:
1. Create the `SymbolProcessor`, call `environment.registerProcessorForNewFeatures(processor)` exactly once, then return that same instance from the provider. The registration takes the processor, not a no-argument opt-in.
2. move `KSVisitor` implementations to `KSVisitorNext`; if extending a KSP-provided visitor, extend `KSTopDownVisitor(enableNewFeatures = true)` and override `visitBackingField`.

Sources: [KSP 2.3.12 release](https://github.com/google/ksp/releases/tag/2.3.12), [registration API](https://github.com/google/ksp/blob/a3c38590913b863cc6b73b41d54ff8afa625f642/api/src/main/kotlin/com/google/devtools/ksp/processing/SymbolProcessorEnvironment.kt), [visitor contract](https://github.com/google/ksp/blob/a3c38590913b863cc6b73b41d54ff8afa625f642/api/src/main/kotlin/com/google/devtools/ksp/visitor/KSTopDownVisitor.kt).

## Current KSP 2.3.14 API features and visitors

Override `SymbolProcessor.apiFeatures` with one immutable value initialized when the provider creates the processor. Defaults disable both features. Enable only features the processor handles; to handle both:

```kotlin
import com.google.devtools.ksp.buildApiFeatures

// Inside the SymbolProcessor implementation; initialize once, not in a computed getter.
override val apiFeatures = buildApiFeatures {
    enableBackingFields = true
    enableContextParameters = true
}
```

The builder returns an immutable `ApiFeatures`; its mutable receiver must not escape the builder action. Configuration is per processor, not global. Do not recreate/mutate feature configuration during rounds: changes are not guaranteed to propagate. `SymbolProcessorEnvironment.registerProcessorForNewFeatures` is deprecated in favor of this property; do not combine the old registration recipe with new current-release code.

Pass that same processor `apiFeatures` object to every KSP-provided visitor used by it, for example `KSTopDownVisitor<Unit, Unit>(apiFeatures)`. The Boolean `enableNewFeatures` constructor and no-argument constructor are deprecated; the Boolean constructor configures backing fields only and leaves context parameters disabled. Do not call `buildApiFeatures` separately inside each visitor.

Override `visitBackingField` and `visitContextParameter` when their semantics matter, and call the corresponding `super` method when preserving recursive traversal. `KSTopDownVisitor` traverses property backing fields and function/property context parameters only under their respective flags; calling those visit methods with the feature disabled throws. Its context-parameter visit traverses the parameter's type. The released deprecation text describes moving direct `KSVisitorNext` implementations back to `KSVisitor` as upcoming work, not an already completed removal; do not discard the historical compatibility path prematurely.

Read `KSFunctionDeclaration.contextParameters` and `KSPropertyDeclaration.contextParameters` as `List<KSContextParameter>`, distinct from function value parameters and extension receivers. A `KSContextParameter` is `KSAnnotated`, has nullable `name: KSName?`, and a non-null `type: KSTypeReference`; support unnamed parameters and resolve/check their types under the usual error-type policy. Keep the backing-field annotation/modifier ownership rules above when that feature is enabled.

Sources: [processor property](https://github.com/google/ksp/blob/2.3.14/api/src/main/kotlin/com/google/devtools/ksp/processing/SymbolProcessor.kt), [feature lifetime](https://github.com/google/ksp/blob/2.3.14/api/src/main/kotlin/com/google/devtools/ksp/ApiFeatures.kt), [builder](https://github.com/google/ksp/blob/2.3.14/api/src/main/kotlin/com/google/devtools/ksp/ApiFeaturesBuilder.kt), [visitor](https://github.com/google/ksp/blob/2.3.14/api/src/main/kotlin/com/google/devtools/ksp/visitor/KSTopDownVisitor.kt), [context parameter](https://github.com/google/ksp/blob/2.3.14/api/src/main/kotlin/com/google/devtools/ksp/symbol/KSContextParameter.kt), [function](https://github.com/google/ksp/blob/2.3.14/api/src/main/kotlin/com/google/devtools/ksp/symbol/KSFunctionDeclaration.kt), [property](https://github.com/google/ksp/blob/2.3.14/api/src/main/kotlin/com/google/devtools/ksp/symbol/KSPropertyDeclaration.kt).
