# mode

bug-hunt

# reference-docs

{{SHARED_HUNT_REFERENCE_DOCS}}

# filing

Findings go into `notes/bugs-*.md`, in the shape `orchestrate resolve waves`
and `orchestrate resolve spar` expect: one document per coherent body of work,
`## ` headings per finding, full detail retained.

Deduplicate as you file, so each finding is listed exactly once. Two hunters
over an overlapping boundary report the same thing twice, and one defect shows
up under three scopes; each is one entry, keeping the fuller writeup and naming
the other scopes it surfaced in. A finding listed twice is a finding fixed
twice - or, worse, fixed once and then hunted again from the copy.

# purpose

The standing procedure for producing the reports the resolution loops consume.
It is the phase before `orchestrate resolve waves`, which triages what it files
and hands the heaviest findings on to `orchestrate resolve spec` or
`orchestrate resolve spar`: those loops start from a document stating what is
wrong and where, and this loop is how such a document comes to exist.

# posture-note

Deference in a defect hunt looks like a hunter reporting only what it could
prove without leaving the file it started in. The block is what buys the
reading that follows a value across a boundary and says the far end is wrong.

# brief

> What in this scope is wrong. What is incorrect under some input, unsafe under
> concurrency or a partial failure, in violation of a contract the repo says it
> keeps, or quietly doing something other than what its name, its signature, or
> its documentation claims.
>
> A defect is a gap between what this project already claims to do and what it
> actually does. Anything that would widen what the project claims is not a
> defect, however good an idea it is. Name the claim the finding breaks - the
> description above, a documented contract, a flag, a signature, a type's own
> name - or it is not one.

A finding is something the code does, not something it could be made to do
better. Say so, or the reports come back half full of preferences.

The second paragraph is the one that stops the expensive failure, and it is
about absence rather than preference. A hunter under pressure to return
findings mines absence, because absence is infinitely available: there is
always a file format, a platform, an integration or a supervision story that is
not there, and each reads as a present-tense hole. Absence is a defect only
when something already promises the thing - a documented flag with no
implementation, a format the README lists and the parser does not handle, a
retry path that says it retries. Absent with nothing promising it is a feature
request wearing a defect's clothes, and it will be filed, fixed, and built,
because every stage after this one trusts that what arrived in a bug document
is a bug.

This is what the template's opening description of the project is for, so write
it as a boundary rather than as flavor. It is the only statement of what the
project claims that every hunter is guaranteed to have, and some projects have
no README to fall back on. Say what the project does and, in the same breath,
what it deliberately does not: which formats, which platforms, which
deployment shape. The negative space is the half nobody writes down and the
half that does the work here.
