# JSON policy

Source: [JSON overview](https://kotlinlang.org/docs/serialization-configure-json-serialization.html) and exact [Json API](https://kotlinlang.org/api/kotlinx.serialization/kotlinx-serialization-json/kotlinx.serialization.json/-json/).

Create named policy instances at system boundaries:
```kotlin
@OptIn(kotlinx.serialization.ExperimentalSerializationApi::class)
val wireJson = Json {
    ignoreUnknownKeys = true
    encodeDefaults = true
    explicitNulls = false
    classDiscriminator = "type"
    exceptionsWithDebugInfo = false
}
```

In the current API, `JsonException`, `exceptionsWithDebugInfo`, and `maxNestingDepth` require `ExperimentalSerializationApi` opt-in; keep opt-ins local. `JsonNamingStrategy` is stable since 1.12.0. `JsonException` is the base for JSON-specific encoding/decoding failures and exposes `shortMessage` and optional developer `hint`; decoding failures can include path context. In 1.13.0, the broad interception/wrapping of serializer exceptions introduced in 1.12.0 was reverted: test custom serializer and model-constructor failures during encode/decode, and do not assume all failures are `JsonException` or contain JSON-path context. Debug-input configuration does not sanitize arbitrary user-thrown exceptions.

## Decision table

- `ignoreUnknownKeys`: rolling compatibility for additive writers; can hide misspellings/forbidden input
- `encodeDefaults`: canonical payload includes defaults versus compact omission
- `explicitNulls`: encode null fields or omit; changes distinction seen by other consumers
- `coerceInputValues`: map certain invalid/null enum values to defaults/null; can hide producer defects
- `isLenient`: accept nonstandard JSON; avoid at untrusted strict boundaries
- `allowSpecialFloatingPointValues`: permits NaN/infinities, nonstandard interoperability risk
- `allowStructuredMapKeys`: encodes nonprimitive keys as arrays, changing shape
- `prettyPrint`: presentation only but changes exact bytes/signatures
- `classDiscriminator`: public polymorphic field name; must not collide
- `namingStrategy`: bulk wire-name transformation; migration-sensitive
- `serializersModule`: contextual/polymorphic registrations
- `exceptionsWithDebugInfo`: controls inclusion of user input in exception messages
- `maxNestingDepth` (experimental): maximum nested-structure depth during JSON deserialization; select and test the boundary policy explicitly

Default values are versioned behavior; configure explicitly for long-lived external protocols when stability matters.

## Boundaries

Since 1.12.0, JSON decoding limits maximum nesting depth and reports excessive nesting as `JsonDecodingException`; configure the experimental `JsonBuilder.maxNestingDepth` when the boundary needs an explicit depth policy. Retain external size/rate/resource limits where needed. Avoid logging raw payload or exception debug fragments. Test duplicate keys, unknown keys, Unicode, extreme numbers, malformed input, nesting at and beyond the selected limit, and platform I/O APIs. JVM stream/kotlinx-io/Okio integrations can be experimental; check platform labels. `JsonElement.toString` performance improved in 1.13.0; retain golden output assertions rather than assuming permission for wire drift.
