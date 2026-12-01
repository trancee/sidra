# Serialization change: [boundary]

## Versions and platform
- Kotlin/compiler plugin:
- runtime/format modules:
- targets/build variant/shrinker:

## Wire contract
- format/instance/options:
- producer/consumer versions:
- trust/privacy limits:

| field/type | serialized name/number | type/null/default | required/emitted | evolution rule |
|---|---|---|---|---|
| | | | | |

## Serializers
- generated/custom/contextual/polymorphic:
- descriptor/module/discriminator registrations:

## Compatibility proof
| payload/schema version | reader version | expected | observed |
|---|---|---|---|
| | | | |

## Tests
- canonical golden encode:
- old fixture decode:
- invalid/unknown/null/boundary cases, including selected JSON nesting limit and boundary tests:
- independent format implementation/fuzz:
- custom serializer/constructor exception propagation and sanitized logs:
- ProtoBuf unknown-field relay preservation / CBOR unsigned-label-tag fixtures, when applicable:
- minified release:

## Conclusion and limitations
- supported compatibility directions:
- rejected inputs:
- experimental/unverified platform or format:
