# Spike reports

This directory holds one report per spike row of [IMPLEMENTATION_PLAN section 2](../architecture/IMPLEMENTATION_PLAN.md), written from [TEMPLATE.md](TEMPLATE.md) when the spike has run (plan 2.1 "Record per run"). The rules for the spike code itself are in [spikes/README.md](../../spikes/README.md). A report is named after its qualified row ID with the slash written as a hyphen, for example `F1-SP-16.md`; this naming is a convention set here, not by a record, and the qualified ID with its slash is the ID of record inside each report. Reports hold results only: no working notes and no personal names (PD-58).

A spike report is gate evidence: a row's status stays "not run" until its report exists (plan Conventions), and a passing gate needs a named regression case in TESTING_STRATEGY (plan 2.7). Any pull request that touches `docs/spikes/` needs maintainer approval (ADR 0047 item 6), and an approval counts only for the head commit it was given on.
