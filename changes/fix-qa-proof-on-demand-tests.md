---
kind: fixed
---

QA no longer counts a criterion as proven when every linked test is marked on demand.

The page and Ship brief flag those tests even when other tests can prove the criterion.
A JavaScript or TypeScript test registered with only a name counts as unfinished.
Record a new `trace` view to pick up the markers. Earlier views keep their results.
