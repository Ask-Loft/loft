---
kind: fixed
---
A merge that drops a branch's change of a record's kind now says so, with a conflict over `recordKind`.

When two branches turned one record into two different kinds, such as a Driver into an Option and
into a Consequence, the merge kept the original kind and dropped both changes without a word. It
still keeps that kind, and now names all three for you to settle. An earlier `loft` cannot read
the file until you do.
