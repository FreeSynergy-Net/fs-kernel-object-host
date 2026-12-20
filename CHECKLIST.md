# fs-kernel-object-host: checklist

What is left to complete this repo. Design: the object-layer cut (step 0 review first).

- [ ] Step 0: trait review of `RecordWord`, `ObjectHost`, `items@1` and the kind sheet shape (both advisors) gives YES
- [ ] Step 1: serve the recipe, workflow and person kind sheets with New / Edit / Delete / Restore from one place, no module code
- [ ] Gate: no kind name inside host code; old-stock list of hand-written create/update/delete handlers only shrinks
- [ ] Full test and security review before V1 (door and permission code)
