# License requests for existing SID measurement datasets (drafts)

These are drafts for the ticket "Requesting licenses for existing SID measurement datasets". The user posts them through the public channels listed; we never look up private email addresses. Replace `<you>` and `<repo-url>` before posting. Each message asks for CC0 first, with CC-BY 4.0 as the fallback.

---

## 1. Trurl, ltx128, reFX-Mike: 6581 combined-waveform samplings

**Channel:** a new GitHub issue on `libsidplayfp/combined-waveforms`, mentioning the contributors and linking `libsidplayfp/libsidplayfp#97`.
**Title:** License for the raw 6581 OSC3 samplings (Trurl / ltx128 / reFX-Mike)?

> Hi! I'm writing `sidra`, a clean-room, MIT/Apache-2.0 C64 + SID emulator in Rust. We'd like to use your real-chip 6581 combined-waveform OSC3 dumps (the "new" samplings referenced in #97) as measured reference data.
>
> At the moment the dumps are only available inside GPL-2.0 trees, or with no license at all, so we can't redistribute them alongside permissively licensed code. Would you be willing to release the **raw sample files** (only the data, not any code) under **CC0** (or, failing that, **CC-BY 4.0**)? A one-line reply here such as "I release my sample files X, Y under CC0" from each contributor would be enough.
>
> We'd credit you by name in our data provenance file, and would gladly share any new samplings we make under the same terms. Thanks for the measurements; they are among the very few public real-chip data for this.
>
> — <you>, <repo-url>

---

## 2. Trurl: multi-chip pulse+saw attachments on VICE bug #1887

**Channel:** a comment on https://sourceforge.net/p/vice-emu/bugs/1887/ (sign in to SourceForge).

> Hello Trurl (and Dag Lem, for the PS samples attached here),
> I'm working on `sidra`, a clean-room, MIT/Apache-2.0 SID emulator. The pulse+sawtooth sample zips attached to this ticket are the best public multi-chip data for this waveform. Would you be willing to state a license for the **attached data files**, ideally **CC0** (or **CC-BY 4.0**), so they can be vendored as test and reference data? A short reply in this ticket is enough. Credit will be given in our provenance file. Many thanks!
> — <you>

---

## 3. Antti Lankila: 6581 fc-curve collection

**Channel:** GitHub `@alankila`. Use a public issue on one of his repositories, or the contact listed on his profile.
**Subject:** License and missing files for your 6581 fc-curves collection (bel.fi/alankila/c64-sw/fc-curves)

> Hi Antti,
> your 2008–09 fc-curve collection (KruLLo, Trurl_Ext, ZrX-oMs, alankila, grue, lord_nightmare, nata; one file per 6581) is still the broadest public record of chip-to-chip cutoff variation. I'm building `sidra`, a clean-room MIT/Apache-2.0 C64/SID emulator, and would like to use it as measured reference data.
>
> Two requests:
> 1. Would you release the curve files under **CC0** (or **CC-BY 4.0**)? Where files came from other contributors, a note on who to ask would be just as helpful.
> 2. The Wayback snapshot (https://web.archive.org/web/20220703203017/https://bel.fi/alankila/c64-sw/fc-curves/) lists the directory, but most `.txt` files return 404. Do you still have the full set, including `sidtestdisk_4.0C1.d64`?
>
> Credit will go in our provenance file. Thank you!
> — <you>, <repo-url>

---

## 4. Dag Lem: reDIP-SID research data (optional)

**Channel:** a GitHub issue on `daglem/reDIP-SID`.
**Title:** Could the `research/` measurement data be dual-licensed CC0/CC-BY?

> Hi Dag, reDIP-SID's `research/` folder (e.g. `waveforms/6581wf*.dat`, `fc-curves-dac.dat`, the fc-curve fit parameters) is covered by the repository's CERN-OHL-S. For `sidra` (a clean-room MIT/Apache-2.0 emulator) we'd like to use the **6581 measurement data files you own** as reference data. Would you consider dual-licensing those data files under **CC0** or **CC-BY 4.0**? We understand that the 8580 files copied from reSID are out of scope. Thanks!
> — <you>

---

## Tracking

| # | Dataset | Channel | Sent (date) | Reply | License granted | Stored at |
|---|---------|---------|-------------|-------|-----------------|-----------|
| 1 | Combined-waveform samplings | GH combined-waveforms issue | | | | |
| 2 | #1887 pulse+saw zips | VICE SF bug #1887 | | | | |
| 3 | Lankila fc-curves | GH @alankila | | | | |
| 4 | reDIP-SID research data | GH reDIP-SID issue | | | | |

Once a license is granted: vendor the data into `data/measured/<dataset>/` with a `LICENSE` and `SOURCE.md` (URL, author, license text or reply link, date), and change the related registry entries from `fitted` to `measured`.
