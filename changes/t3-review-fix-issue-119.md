---
kind: fixed
---
A merge no longer refuses a record that two branches turn into different kinds, or change into one kind apart.

For example, when one branch turns a decision's Driver into a Consequence and the other rewrites
the Driver, the merge used to stop with "the field `statement` is required". It now keeps one
version of the field, with a conflict for you to settle. A record that both branches add or change
into one kind also no longer conflicts over fields on which they agree.
