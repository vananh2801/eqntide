# Proposal

## Why

WPS Writer can lower the first letter typed after an inserted equation when the user moves left and then right across it. The reporter verified that the v1.6.2 release types normally on the same workflow.

## What Changes

- Give the text immediately following a newly inserted inline equation a normal typing baseline after keyboard re-entry.
- Verify the first typed character in native WPS and preserve intentional formatting around the insertion.

## Capabilities

### New Capabilities

### Modified Capabilities

- `office-inline-equation-formatting` gains an explicit WPS keyboard re-entry case for the first typed character.

## Impact

WPS Writer insertion, its formatting tests and native acceptance coverage.
