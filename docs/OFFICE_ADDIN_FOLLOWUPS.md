# Office add-in follow-up probes

These items are outside `harden-office-addin-mutations`. The core change does not
claim to fix metadata compatibility or exact request-byte budgets. Native probes
remain untested; the reproducible observations below are mocked evidence only.

Run from the repository root:

```sh
node tests/wps/probe_office_followups.js
```

## FU01: case-sensitive metadata interoperability

The mock simulates a host returning uppercase Tag values. Input LaTeX
`\frac{a}{B}` reads back as `\FRAC{A}{B}` when Tags are preferred. Removing Tags
allows AlternativeText to preserve the original case in this mock. Native
PowerPoint/WPS Tag casing, missing-Tag behavior and interchange are unverified.

Create a separate metadata-compatibility change with this reproduction:

1. Insert a picture with mixed-case LaTeX and MathML identifiers.
2. Read Tags and AlternativeText independently; then remove Tags in a fixture copy.
3. Edit, save/reopen and exchange the PPTX between PowerPoint and WPS on both OSes.
4. Record original/stored/read-back metadata byte-for-byte, app builds and evidence.

Acceptance: preserve case-sensitive math exactly; select a reliable authoritative
payload and support legacy records without trusting normalized Tags; verify
missing/corrupt Tags and corrupt AlternativeText safely; keep ordinary pictures
and unsupported OMML untouched. Define migration and fallback behavior before
changing the format or promising interoperability.

## FU02: UTF-8 and a single oversized conversion item

For 200 escaped CJK characters in the mocked payload, the current estimator
returns 554 bytes while JSON actually uses 669 UTF-8 bytes. A single oversized
ASCII item is still placed in one chunk: 2,097,224 item bytes against a 2,097,152
chunk limit, before the outer request envelope. No live bridge request or native
host test was made by this probe.

Create a separate byte-budget change with this reproduction:

1. Measure complete serialized requests including action/source/operation fields.
2. Compare ASCII, CJK, surrogate pairs, quotes, backslashes and XML payloads near
   the WPS/VBA and bridge limits.
3. Submit an item exceeding each cap and record the bridge response and add-in
   summary; repeat with a small valid item before and after it.

Acceptance: compute actual UTF-8 bytes including the envelope; never emit an
oversized chunk; explicitly reject or route a single oversized item without
splitting its equation payload; preserve bounded concurrency, IDs, 422 isolation,
source content and accurate counts. Verify the same policy in both WPS hosts and
both VBA macros before changing the advertised limits.
