---
kind: added
---
Each branch's Yard Log keeps where the branch stands in git in `.yard/<branch>/git.yaml`, and connected mode sends it to Yard Server.

A write that records an Act saves the commit the branch's head names, its base and their merge
base, once the branch has a commit and only where they changed, whether or not connected mode is
on. In connected mode the file goes as a record of its own kind, `record: git`, in the same batch
as the versions of blocks. `loft merge-driver` takes the copy saved later; an older `loft` meets
two changed copies as a conflict.
