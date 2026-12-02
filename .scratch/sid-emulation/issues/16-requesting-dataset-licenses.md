# Requesting licences for existing SID measurement datasets

Type: task
Status: resolved
Blocked by:

## Question

HITL: the agent drafts, the user sends. Ask the authors of existing real-chip datasets for an explicit permissive licence (ideally CC0, else CC-BY) so the data can be vendored and used as `measured` parameters: Trurl, ltx128 and reFX-Mike (6581 combined-waveform OSC3 dumps, incl. the VICE bug #1887 attachments), and Antti Lankila (6581 fc-curve collection, ~15–20 chips; also ask for the files missing from the Wayback archive). Record replies, granted licences, and where the data was stored. Not blocking: the fitted model is the fallback.

## Answer

**Drafted, not sent** (2026-12-01; the user chose to hold them).

- Four public-channel requests are drafted in [assets/16-licence-requests.md](../assets/16-licence-requests.md), each asking for CC0 first and CC-BY 4.0 as the fallback, for the data files only:
  1. Trurl, ltx128 and reFX-Mike, via a `libsidplayfp/combined-waveforms` issue;
  2. a comment on VICE bug #1887;
  3. Antti Lankila (`@alankila`), about the fc-curves and the files missing from the archive;
  4. Dag Lem, via a `reDIP-SID` issue.
- Only public channels are used; no private addresses were looked up. The asset includes a tracking table and the vendoring rule: data goes in `data/measured/<dataset>/` with `LICENSE` and `SOURCE.md`, and the registry entries are re-tagged from `fitted` to `measured`.
- Nothing on the map waits for this, because the fitted model is the baseline. Sending moves to "Not yet specified" as optional, at the user's discretion.
