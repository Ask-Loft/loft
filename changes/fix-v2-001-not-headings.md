---
kind: fixed
---
Loft no longer reports list items, quotes, table rows or link definitions before a thematic break as headings when checking bodies or importing v1 exports.

Headings inside list items and block quotes now count. A multiline heading is reported on the text line just above its underline. A lone carriage return can end a Markdown block without advancing the body line number, so `V2-009` also reports constructs that follow it.
