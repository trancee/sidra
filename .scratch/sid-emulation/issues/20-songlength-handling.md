# Songlength handling: where tune durations come from

Type: grilling
Status: open
Blocked by: 

## Question

How does sidra decide how long each **Subtune** plays? Precedence between HVSC v5 embedded song lengths (stripped from the payload but parsed), an HVSC `Songlengths.md5` database (where it is found: CLI flag, `$SIDRA_SONGLENGTHS`, next to the tune, browser upload/IndexedDB; old vs new MD5 variant and which bytes are hashed), the default duration when none is known, millisecond precision, fade-out, and loop/repeat behaviour in `play` vs `render`.
