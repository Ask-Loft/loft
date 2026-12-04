---
kind: changed
---
Token totals are written in `yardtokens/3`, which counts an Assembly's requests by cycle, task and gate round, and keeps each provider and every other count.

A `yardtokens/2` file reads as before, and the next request counted into it writes it in
`yardtokens/3`. Cache writes by lifetime, web searches and fetches, thinking tokens and tool calls
are kept where the host reports them. The page's token sums add these counts and the sums by spec
node, and an Assembly's read names every model its agents ran on.
