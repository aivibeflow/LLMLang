# U135 allocation diagnostic

Post-baseline follow-up to [protocol](protocol.md), unified-spg-scale c1.
At N=100 the excess live peak for one of four index calls is exactly
1,310,720 bytes above the other calls in each arm. Is this a retained
capacity change on a common path? Run one additional literal and proof
arm from the same driver at N=100 with a Linux/glibc test-only trace
for a successful reallocation growing by exactly 1,310,720 bytes.
Record the first matching stack as relative executable offsets and
resolve via addr2line. Require the same semantic and audit checks, with
300 s per arm and no timing comparison. Missing or different attribution
leaves the mechanism open. No changes to the original observations.
