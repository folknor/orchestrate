// Turn the embedded master into a resolved workflow document: strip the
// authoring-only "Project variables" section, expand the `{{SHARED_*}}`
// snippets, splice in the project's `{{PROJECT_*}}` sections, then substitute
// every remaining `{{TOKEN}}` with its hardcoded or autodetected value.

use anyhow::{Result, bail};
use std::collections::BTreeMap;

/// Prose that appears identically in more than one master, held once in
/// `shared.md` so a change lands in every document that uses it. Each `# name`
/// section there is the snippet `{{SHARED_NAME}}`, and each master carries the
/// token where the text belongs, which keeps the text in position - most of
/// these introduce the command block or table directly beneath them and cannot
/// be hoisted into one appended block.
///
/// A snippet may itself contain ordinary tokens, which is why expansion runs as
/// its own pass before substitution rather than sharing the one map.
const SHARED_MD: &str = include_str!("../shared.md");

// The per-project files, `projects/<name>.md`, embedded by `build.rs` as
// `PROJECT_FILES: &[(&str, &str)]`, keyed by the project name `brokkr.toml`
// declares.
include!(concat!(env!("OUT_DIR"), "/projects.rs"));

/// Every section a project file may carry, with the value a project without it
/// gets. Section `# name` fills the token `{{PROJECT_NAME}}`. Block sections
/// default to empty and vanish from the emit; the inline ones carry a default
/// a project may override.
const PROJECT_SECTIONS: &[(&str, &str)] = &[
    ("scout", ""),
    ("gate", ""),
    ("implementer", ""),
    ("measure", ""),
    ("settle-with-user", ""),
    ("spec-extra-reads", ""),
    (
        "user-only-ex",
        "a credential, a partner test file, a ruling",
    ),
];

/// Split a markdown file into its `# name` sections, in order. Each body runs to
/// the next `# ` line, trimmed of the blank lines around it. Text before the
/// first heading, and a name used twice, are errors.
pub fn sections(md: &str) -> Result<Vec<(String, String)>> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut body: Vec<&str> = Vec::new();
    let flush = |out: &mut Vec<(String, String)>, body: &mut Vec<&str>| {
        if let Some(last) = out.last_mut() {
            last.1 = body.join("\n").trim_matches('\n').to_string();
        }
        body.clear();
    };
    for line in md.lines() {
        if let Some(name) = line.strip_prefix("# ") {
            flush(&mut out, &mut body);
            let name = name.trim().to_string();
            if out.iter().any(|(n, _)| *n == name) {
                bail!("section `# {name}` appears twice");
            }
            out.push((name, String::new()));
        } else if out.is_empty() {
            if !line.trim().is_empty() {
                bail!("text before the first `# ` section: {line:?}");
            }
        } else {
            body.push(line);
        }
    }
    flush(&mut out, &mut body);
    Ok(out)
}

/// The token a section fills: `prefix` plus the name, upper-cased, with dashes
/// as underscores.
fn section_token(prefix: &str, name: &str) -> String {
    format!("{prefix}_{}", name.to_uppercase().replace('-', "_"))
}

/// The shared snippets, keyed by token.
fn shared() -> Vec<(String, String)> {
    sections(SHARED_MD)
        .expect("shared.md parses")
        .into_iter()
        .map(|(name, body)| (section_token("SHARED", &name), body))
        .collect()
}

/// The `{{PROJECT_*}}` values for `project`: its file's sections over the
/// defaults. A section the procedure has no slot for is an error, so a typo or a
/// retired slot cannot sit in a project file doing nothing.
pub fn project_values(project: &str) -> Result<Vec<(String, String)>> {
    let mut values: Vec<(String, String)> = PROJECT_SECTIONS
        .iter()
        .map(|(name, default)| ((*name).to_string(), (*default).to_string()))
        .collect();
    if let Some((_, md)) = PROJECT_FILES.iter().find(|(name, _)| *name == project) {
        for (name, body) in sections(md)? {
            let Some(slot) = values.iter_mut().find(|(n, _)| *n == name) else {
                bail!("projects/{project}.md: no slot for section `# {name}`");
            };
            slot.1 = body;
        }
    }
    Ok(values
        .into_iter()
        .map(|(name, body)| (section_token("PROJECT", &name), body))
        .collect())
}

/// Every hunt mode, by the name `orchestrate hunt MODE` takes. The one list the
/// parser, the help text and the tests read, so a mode cannot be added to one
/// of them and missed by another.
pub const HUNT_MODES: &[(&str, &[(&str, &str)])] = &[
    ("defect", HUNT_DEFECT),
    ("design", HUNT_DESIGN),
    ("hygiene", HUNT_HYGIENE),
    ("verification", HUNT_VERIFICATION),
];

/// The mode-specific half of `hunt.master.md`. One hunt procedure serves
/// several questions - what is wrong, what is in the wrong shape or place, what
/// has more than one owner, what makes the evidence untrustworthy - and the
/// only differences are the brief put to the hunters, and how their findings
/// are consolidated and where they land. Selected by `orchestrate hunt MODE`
/// and merged over the ordinary token map. A mode's values may carry
/// `{{SHARED_*}}` tokens, expanded like the master's own.
///
/// The modes are never run as one hunt with two briefs. A hunter given both
/// returns defects: a defect is concrete and a structural claim is an argument,
/// and a reader under a mixed brief takes the cheaper of the two.
pub const HUNT_DEFECT: &[(&str, &str)] = &[
    ("HUNT_MODE", "bug-hunt"),
    (
        "HUNT_FILING",
        "Findings go into `notes/bugs-*.md`, in the shape `orchestrate resolve waves`\n\
         and `orchestrate resolve spar` expect: one document per coherent body of work,\n\
         `## ` headings per finding, full detail retained.\n\
         \n\
         Deduplicate as you file, so each finding is listed exactly once. Two hunters\n\
         over an overlapping boundary report the same thing twice, and one defect shows\n\
         up under three scopes; each is one entry, keeping the fuller writeup and naming\n\
         the other scopes it surfaced in. A finding listed twice is a finding fixed\n\
         twice - or, worse, fixed once and then hunted again from the copy.",
    ),
    (
        "HUNT_PURPOSE",
        "The standing procedure for producing the reports the resolution loops consume.\n\
         It is the phase before `orchestrate resolve waves`, which triages what it files\n\
         and hands the heaviest findings on to `orchestrate resolve spec` or\n\
         `orchestrate resolve spar`: those loops start from a document stating what is\n\
         wrong and where, and this loop is how such a document comes to exist.",
    ),
    (
        "HUNT_POSTURE_NOTE",
        "Deference in a defect hunt looks like a hunter reporting only what it could\n\
         prove without leaving the file it started in. The block is what buys the\n\
         reading that follows a value across a boundary and says the far end is wrong.",
    ),
    (
        "HUNT_BRIEF",
        "> What in this scope is wrong. What is incorrect under some input, unsafe under\n\
         > concurrency or a partial failure, in violation of a contract the repo says it\n\
         > keeps, or quietly doing something other than what its name, its signature, or\n\
         > its documentation claims.\n\
         >\n\
         > A defect is a gap between what this project already claims to do and what it\n\
         > actually does. Anything that would widen what the project claims is not a\n\
         > defect, however good an idea it is. Name the claim the finding breaks - the\n\
         > description above, a documented contract, a flag, a signature, a type's own\n\
         > name - or it is not one.\n\
         \n\
         A finding is something the code does, not something it could be made to do\n\
         better. Say so, or the reports come back half full of preferences.\n\
         \n\
         The second paragraph is the one that stops the expensive failure, and it is\n\
         about absence rather than preference. A hunter under pressure to return\n\
         findings mines absence, because absence is infinitely available: there is\n\
         always a file format, a platform, an integration or a supervision story that is\n\
         not there, and each reads as a present-tense hole. Absence is a defect only\n\
         when something already promises the thing - a documented flag with no\n\
         implementation, a format the README lists and the parser does not handle, a\n\
         retry path that says it retries. Absent with nothing promising it is a feature\n\
         request wearing a defect's clothes, and it will be filed, fixed, and built,\n\
         because every stage after this one trusts that what arrived in a bug document\n\
         is a bug.\n\
         \n\
         This is what the template's opening description of the project is for, so write\n\
         it as a boundary rather than as flavor. It is the only statement of what the\n\
         project claims that every hunter is guaranteed to have, and some projects have\n\
         no README to fall back on. Say what the project does and, in the same breath,\n\
         what it deliberately does not: which formats, which platforms, which\n\
         deployment shape. The negative space is the half nobody writes down and the\n\
         half that does the work here.",
    ),
];

/// The design half of the hunt: shape and placement rather than correctness.
pub const HUNT_DESIGN: &[(&str, &str)] = &[
    ("HUNT_MODE", "design-hunt"),
    (
        "HUNT_FILING",
        "Findings are consolidated into exactly three documents, however many hunters\n\
         ran:\n\
         \n\
         - `notes/consolidations.md` - one decision answered in more than one place. The\n  \
           unit of an entry is the question, not the site: every site that answers it\n  \
           belongs to the one entry, along with where its single owner should live.\n\
         - `notes/structural.md` - shape and placement. The axes that should be types,\n  \
           and the moves, splits and rewrites, each with the payoff it buys.\n\
         - `notes/bugs.md` - the defects the hunters turned up on the way. They are not\n  \
           what you asked for, which is exactly why you invited them; they are also the\n  \
           findings a resolution loop can land immediately.\n\
         \n\
         Three documents, not one per hunter and not one per scope. A scope is how the\n\
         reading was divided up, and it is not how the work divides. A consolidation\n\
         spanning four scopes is one entry, and four hunters each reporting one end of it\n\
         are still one entry. Deduplicate across the whole hunt, not within a wave.",
    ),
    (
        "HUNT_PURPOSE",
        "The standing procedure for producing a structural reading of a codebase: where a\n\
         domain fact travels as a loose primitive, where one decision is answered\n\
         independently in several places, and where code would be better off living\n\
         somewhere else. Like the bug hunt it is a phase before something that lands\n\
         commits - `orchestrate resolve waves` for the findings that round down to\n\
         fixes, `orchestrate resolve spar`, `orchestrate resolve spec` or\n\
         `orchestrate spar` for the ones that are a rewrite - and all of those start\n\
         from a document saying what should change and where.",
    ),
    (
        "HUNT_POSTURE_NOTE",
        "This is the mode the block was written for, and it is the one where it gets\n\
         quietly ignored: a hunter that has just read a subsystem knows the argument for\n\
         the current shape better than anyone, and the block is what stops that becoming\n\
         a reason to leave it alone.",
    ),
    (
        "HUNT_BRIEF",
        "> Three things, per scope:\n\
         >\n\
         > 1. **Axes that should be types.** Domain facts travelling as a primitive - a\n\
         >    string, an integer, a float, a bool, a bare tuple, a loosely keyed map -\n\
         >    where a type would make the wrong value impossible to construct, impossible\n\
         >    to swap with a sibling of the same primitive, or impossible to mint without\n\
         >    saying where it came from. Also failures that reach an operator or a machine\n\
         >    caller only as prose, where a typed outcome would let a caller branch.\n\
         >\n\
         > 2. **Decisions made in more than one place.** Sites that each answer the same\n\
         >    domain question independently - whether something is allowed, how it is\n\
         >    classified, what unit or currency applies, whether something is proven or\n\
         >    gone, which status an outcome maps to. The answers agree today only because\n\
         >    someone kept them in step, and nothing would catch them drifting. Name the\n\
         >    question, every site answering it, whether they already disagree, and where\n\
         >    the single owner should live.\n\
         >\n\
         > 3. **Structure.** A critical review of how the scope is organised and what\n\
         >    moving code around would buy long term: boundaries that do not follow the\n\
         >    real seams, files doing several unrelated jobs, types owned by the wrong\n\
         >    crate, dependency edges pointing the wrong way, state split from the\n\
         >    behaviour acting on it, test layouts mirroring an accident rather than the\n\
         >    design.\n\
         \n\
         Two distinctions do the work, and leaving them out is what turns this hunt into\n\
         a list of duplicated helpers:\n\
         \n\
         - **Duplicated code is not the quarry; a duplicated decision is.** Two identical\n  \
           helpers are harmless. Two places that independently decide the same thing are\n  \
           not, however little code each one is.\n\
         - **A deliberate re-check of one answer is not a duplicate.** Verifying the same\n  \
           value at every chokepoint is one answer confirmed twice, not two answers made\n  \
           up separately. Two copies held in step by a pairwise-agreement test, though,\n  \
           are a finding: the copies are still there, and the test catches only the drift\n  \
           it happens to exercise.\n\
         \n\
         Questions 2 and 3 overlap - a scattered decision often exists because the\n\
         structure offers it no home - and they stay separate questions anyway. One asks\n\
         whether an answer is made in one place; the other asks whether code is in the\n\
         right place.\n\
         \n\
         If the repo has already made this move somewhere, name those commits and tell\n\
         the hunter to read them. A worked example of the change you are asking for beats\n\
         any description of it.",
    ),
];

/// The hygiene half: values with more than one owner, channels with more than
/// one implementation, policy reinvented per call site, and what production code
/// assumes about its host. Kept apart from `HUNT_DESIGN` because its findings
/// are individually small and lose every contest with a structural argument
/// when the two share a brief.
pub const HUNT_HYGIENE: &[(&str, &str)] = &[
    ("HUNT_MODE", "hygiene-hunt"),
    (
        "HUNT_PURPOSE",
        "The standing procedure for producing a hygiene reading of a codebase: the values\n\
         that have more than one owner, the channels that have more than one\n\
         implementation, the policy reinvented wherever it was needed, and what the code\n\
         assumes about the host it runs on. Its findings are small one at a time and\n\
         heavy in aggregate - an endpoint spelled in four places, a retry loop written\n\
         three ways - which is why they get a hunt of their own rather than a corner of\n\
         another one. Like the other modes it is the phase before something that lands\n\
         commits, and for these findings that is usually `orchestrate resolve waves`.",
    ),
    (
        "HUNT_POSTURE_NOTE",
        "One line of it has to be read in this mode's terms, and say so when you state\n\
         the block. Preferring structural opportunities over micro-optimisations means\n\
         do not spend the hunt making a loop faster. It does not mean passing over a\n\
         small finding, because much of what this mode asks for is small on its own -\n\
         the aggregate is the structural problem, and a hunter that filters for\n\
         significance one finding at a time returns an empty report from a scope full of\n\
         them.",
    ),
    (
        "HUNT_BRIEF",
        "> Per scope:\n\
         >\n\
         > 1. **One value, one owner.** Values that are spelled at more than one site\n\
         >    instead of being defined once and read: environment variables, tunable\n\
         >    constants and thresholds, ports, endpoints and other addresses, filesystem\n\
         >    paths and root directories, timeouts and limits, exit codes and status\n\
         >    strings. For an environment variable, the copy that matters is the\n\
         >    resolution rule - which name wins, what the fallback is, what an empty\n\
         >    value means - because a second site restates that rule field by field and\n\
         >    the two then disagree about the same process. For any of them, check\n\
         >    whether the copies have already diverged; that turns the finding from a\n\
         >    prediction into a fact.\n\
         >\n\
         > 2. **Values nobody can find, change, or trust.** The same subject as above\n\
         >    from three other directions, and none of them is duplication. A knob\n\
         >    defined exactly once, but wherever it was first needed rather than\n\
         >    somewhere a person tuning this system would look - ask what the set of\n\
         >    tunables for this scope even is, and whether anything answers that\n\
         >    question. A value with no injection point, which forces every test that\n\
         >    touches it to accept whatever it says and to wait out whatever it means.\n\
         >    And configuration read at the moment of use rather than validated once at\n\
         >    startup, which turns a typo into a failure hours in, on the path that\n\
         >    happened to be exercised first, instead of a refusal at boot.\n\
         >\n\
         > 3. **One channel, one implementation.** Output and diagnostics written\n\
         >    directly where the project has a channel for them - writes to standard\n\
         >    output or standard error that should go through the logging or output\n\
         >    path, and operator-facing text assembled ad hoc at the site instead of by\n\
         >    the code that owns how this project talks to an operator. With it, the\n\
         >    quality of what goes through the channel: levels used inconsistently for\n\
         >    the same class of event, a line that omits the identifiers someone would\n\
         >    need to act on it, a line so long nobody reads it, and the places where\n\
         >    something significant happens and nothing is logged at all.\n\
         >\n\
         > 4. **Errors.** Failures swallowed where they should travel to a caller that\n\
         >    can decide; failures that do travel but shed the context that made them\n\
         >    actionable, so what reaches an operator names no subject; and the mirror\n\
         >    of swallowing - code that aborts the process on input some caller or\n\
         >    operator controls, where a refusal was owed instead.\n\
         >\n\
         > 5. **Policy invented per call site.** One rule implemented independently\n\
         >    wherever it was needed: retry and backoff, timeout budgets, cleanup on the\n\
         >    error path, how a value coming off the wire or out of storage is validated\n\
         >    and what an unrecognised one does.\n\
         >\n\
         > 6. **Ambient dependencies production logic should have been handed.** The\n\
         >    clock, randomness, identifier generation, the environment, the working\n\
         >    directory, reached directly from production logic, since that is usually\n\
         >    what makes tests need the environment in the first place.\n\
         >\n\
         > 7. **Shared state and locking whose safety is not structural.** Shared\n\
         >    mutable state in production code whose safety rests on the order calls\n\
         >    happen to be made in today rather than on anything structural, a lock held\n\
         >    across a suspension or a blocking call, an invariant maintained by two\n\
         >    writers who have never been introduced.\n\
         >\n\
         > 8. **Unbounded growth.** Resources that can grow without bound when\n\
         >    something upstream misbehaves.\n\
         >\n\
         > 9. **Secrets or personal data in diagnostic output.** Secrets or personal\n\
         >    data that reach logs or diagnostic output.\n\
         >\n\
         > 10. **Code that is no longer load-bearing.** Modules, functions, flags and\n\
         >    configuration keys that nothing reads; a switch that has had one value\n\
         >    since it was added; a script or tool superseded by what replaced it and\n\
         >    still sitting beside it; a compatibility path for a version nobody runs.\n\
         >    This is a hygiene question rather than a tidiness one, because dead code\n\
         >    is read as live by everyone who comes after: it gets maintained, ported\n\
         >    through refactors, cited as precedent, and counted as a site in every\n\
         >    finding above. Say what tells you it is dead, since the cost of being\n\
         >    wrong here is the one deletion nobody can undo by reading.\n\
         >\n\
         > 11. **Where production code assumes it runs, and what it assumes it may\n\
         >    touch.** Production code, including code that tests share with it.\n\
         >    {{SHARED_HOST_FOOTPRINT}}\n\
         \n\
         Three things about how to read all of them:\n\
         \n\
         {{SHARED_HUNT_READING}}\n\
         - **A value that must be duplicated is a finding with an answer, not a\n  \
           non-finding.** Where a cycle, a boundary or a deployment constraint forces a\n  \
           second copy, report it with that reason, and say what keeps the copies in\n  \
           step.",
    ),
    (
        "HUNT_FILING",
        "Findings are consolidated into two documents, however many hunters ran:\n\
         \n\
         - `notes/hygiene.md` - everything the questions asked for, one entry per\n  \
           value, channel, policy, dead thing or host assumption, gathering every site\n  \
           that touches it.\n  \
           Where the entry names an enforcement rule the project could adopt, that goes\n  \
           in the entry rather than in a document of its own: a proposed gate belongs\n  \
           with the finding it mechanises, and separated from it, it becomes a wish\n  \
           list nobody can act on.\n\
         - `notes/bugs.md` - the defects the hunters turned up on the way. Question 4\n  \
           in particular surfaces real ones; a swallowed failure that is losing data\n  \
           right now is a defect, not hygiene, and belongs where the resolution loops\n  \
           will see it.\n\
         \n\
         Two documents, not one per hunter and not one per scope. A scope is how the\n\
         reading was divided up, and it is not how the work divides - a value spelled in\n\
         four packages is one entry reported by four hunters, and filing it four times is\n\
         how it gets consolidated four ways. Deduplicate across the whole hunt.",
    ),
];

/// The verification half: whether the tests, the checks and the machinery that
/// runs them give a true account of the code, and what they cost per run. Kept
/// apart from `HUNT_HYGIENE` so one hunter follows the whole trail from a test
/// file to the artifact it ran against, rather than meeting its pieces under
/// questions that each send it down a different path.
pub const HUNT_VERIFICATION: &[(&str, &str)] = &[
    ("HUNT_MODE", "verification-hunt"),
    (
        "HUNT_PURPOSE",
        "The standing procedure for producing a verification reading of a codebase:\n\
         where the tests, the checks and the machinery that runs them give a misleading\n\
         account of what the code does, get in each other's way, or cost more every run\n\
         than they need to. Its findings are small one at a time and heavy in aggregate -\n\
         a test file nothing compiles, a check that quietly stopped checking, a fixture\n\
         that sleeps out a real timeout - which is why they get a hunt of their own\n\
         rather than a corner of another one. Like the other modes it is the phase before\n\
         something that lands commits, and for these findings that is usually\n\
         `orchestrate resolve waves`.",
    ),
    (
        "HUNT_POSTURE_NOTE",
        "One line of it has to be read in this mode's terms, and say so when you state\n\
         the block. Preferring structural opportunities over micro-optimisations means\n\
         do not spend the hunt making a loop faster. It does not mean passing over a\n\
         small finding: a never-compiled test file or a generated file rewritten for\n\
         nothing is small on its own, and a hunter that filters for significance one\n\
         finding at a time returns an empty report from a scope full of them. Nor does\n\
         it mean passing over a recurring cost because it is only seconds - the check\n\
         pays it on every run.",
    ),
    (
        "HUNT_BRIEF",
        "> Per scope:\n\
         >\n\
         > 1. **Tests that prove nothing.** Two shapes. Tests that depend on the\n\
         >    environment they run in rather than on anything this repository builds -\n\
         >    utilities that happen to be installed, a language runtime, the host's\n\
         >    shell, the network, the wall clock, one developer's directory layout - or\n\
         >    that assert something about a development environment which production\n\
         >    does not share. And tests that cannot fail: an assertion both of whose\n\
         >    sides come from the same place, a setup step that silently does nothing, a\n\
         >    test that names a configuration it is not actually running under. A test\n\
         >    that cannot fail is worse than no test, because it reads as coverage.\n\
         >\n\
         > 2. **Guards and claims that have stopped holding.** Checks that fail open:\n\
         >    anything keyed on a name - a path, a pattern, an environment variable, an\n\
         >    entry in a list - that becomes a silent no-op when the name stops matching\n\
         >    what it was written for, and reports nothing when it does. And claims\n\
         >    nothing enforces: invariants asserted in comments, in durable\n\
         >    documentation, or in a commit message, where nothing in the build would\n\
         >    notice them becoming false. Say which of those are checkable, and which\n\
         >    are false today. Documentation that restates a list the code generates is\n\
         >    the same finding in another medium.\n\
         >\n\
         > 3. **The test suite as a system.** Question 1 asks whether one test proves\n\
         >    anything; this one asks what the tests do to each other and to the time\n\
         >    it takes to run them. State that is process-wide and shared by every test\n\
         >    in the binary: environment variable writes, global loggers and runtimes\n\
         >    that the first caller configures for everyone after it, singletons a\n\
         >    later test cannot reset. That kind of state is sound while each test owns\n\
         >    its process and stops being sound the day the tests are merged. Tests\n\
         >    that sleep out real timeouts, leases and poll intervals where a paused or\n\
         >    injected clock would step past them. Harness and binary layout that makes\n\
         >    a focused run start every test binary in the package. Test files that\n\
         >    the build never compiles, because discovery is off and nothing declares\n\
         >    them, which no coverage report notices. Fixtures that leak a handle, a\n\
         >    subscription or a child process into the next test. And anything that\n\
         >    makes the build itself redo work for nothing, such as a generated file\n\
         >    rewritten with identical bytes and a new mtime, or a check whose cost\n\
         >    grows faster than the tree. With it, tests that need another binary this\n\
         >    project builds and get it by invoking the build tool themselves, often\n\
         >    under a different profile, configuration or feature set from the one\n\
         >    the standard check builds in. That means a second full build per run, a\n\
         >    test exercising an artifact other than the one the check produced, and\n\
         >    contention over the build directory with the run that started it. Say\n\
         >    how the test should find the binary the standard build already made.\n\
         >    Say what each one costs per run where you can, since the cost is what\n\
         >    the fix gets weighed against.\n\
         >\n\
         > 4. **What the tests reach that they should have been handed.** The ambient\n\
         >    dependencies that tests, fixtures and harnesses reach directly - the\n\
         >    clock, randomness, identifier generation, the environment, the working\n\
         >    directory. The same dependencies reached directly from production logic\n\
         >    that should have been handed them, which forces every test of that logic\n\
         >    to depend on its surroundings. And production values with no injection\n\
         >    point, which force every test that touches them to accept whatever they\n\
         >    say and to wait out whatever they mean. Shared mutable state in the test\n\
         >    machinery: state whose safety rests on the order calls happen to be made\n\
         >    in today rather than on anything structural, a lock held across a\n\
         >    suspension or a blocking call, an invariant maintained by two writers who\n\
         >    have never been introduced. And test-only shortcuts that production code\n\
         >    can still reach.\n\
         >\n\
         > 5. **Where the tests assume they run, and what they assume they may\n\
         >    touch.** Tests, fixtures, harnesses and the build and check machinery,\n\
         >    including production code whose behaviour their results depend on.\n\
         >    {{SHARED_HOST_FOOTPRINT}}\n\
         \n\
         Two things about how to read all of them:\n\
         \n\
         {{SHARED_HUNT_READING}}",
    ),
    (
        "HUNT_FILING",
        "Findings are consolidated into two documents, however many hunters ran:\n\
         \n\
         - `notes/verification.md` - everything the questions asked for, one entry per\n  \
           test, guard, claim, fixture, harness or build mechanism, gathering every site\n  \
           that touches it.\n  \
           Where the entry names an enforcement rule the project could adopt, that goes\n  \
           in the entry rather than in a document of its own: a proposed gate belongs\n  \
           with the finding it mechanises, and separated from it, it becomes a wish\n  \
           list nobody can act on.\n\
         - `notes/bugs.md` - the defects the hunters turned up on the way. A test that\n  \
           cannot fail often stands in front of one: the behaviour it claims to cover\n  \
           is wrong, and nothing noticed.\n\
         \n\
         Two documents, not one per hunter and not one per scope. A scope is how the\n\
         reading was divided up, and it is not how the work divides - a harness helper\n\
         used by four packages is one entry reported by four hunters, and filing it four\n\
         times is how it gets fixed four ways. Deduplicate across the whole hunt.",
    ),
];

/// Remove the `## Project variables` section (heading through the blank line
/// before the next `## ` heading). The resolved emit is a concrete workflow with
/// no templating metadata.
pub fn strip_project_variables(doc: &str) -> String {
    const HEADING: &str = "## Project variables";
    let Some(start) = doc.find(HEADING) else {
        return doc.to_string();
    };
    // Find the next level-2 heading after the section start.
    let after = &doc[start + HEADING.len()..];
    let Some(rel_next) = after.find("\n## ") else {
        return doc[..start].to_string();
    };
    // +1 skips the leading '\n' so the next heading starts at column 0.
    let next = start + HEADING.len() + rel_next + 1;
    format!("{}{}", &doc[..start], &doc[next..])
}

/// Expand every `{{SHARED_*}}` snippet in place. Runs before `substitute`, so a
/// snippet may carry ordinary tokens of its own. Snippets do not nest, so one
/// pass suffices; anything left behind is caught by `substitute`'s check for an
/// unresolved token.
///
/// Snippets are stored flush left and re-indented to wherever the token sits, so
/// the same text can be a standalone paragraph in one master and a list item in
/// another. A token that follows a `- ` bullet marker indents its continuation
/// lines two further columns, to sit under the bullet's text rather than under
/// its dash. A token inside a blockquote, as in a hunt brief, carries the whole
/// `>    ` prefix onto every continuation line, blank ones included, so the
/// snippet stays inside the quote.
pub fn expand_shared(doc: &str) -> String {
    splice(doc, &shared())
}

/// Splice the project's `{{PROJECT_*}}` sections in, placed like the shared
/// snippets. An empty block section whose token stands alone on its line takes
/// the line with it, and one blank line beside it, so a project without that
/// section emits no trace of the slot.
pub fn expand_project(doc: &str, values: &[(String, String)]) -> String {
    let mut out = doc.to_string();
    for (token, text) in values.iter().filter(|(_, t)| t.is_empty()) {
        let tok = format!("{{{{{token}}}}}");
        while let Some(pos) = out.find(&tok) {
            let line_start = out[..pos].rfind('\n').map_or(0, |i| i + 1);
            let line_end = out[pos..].find('\n').map_or(out.len(), |i| pos + i);
            let line = &out[line_start..line_end];
            if line.trim_start_matches(|c: char| c.is_whitespace() || c == '>') != tok {
                out.replace_range(pos..pos + tok.len(), text);
                continue;
            }
            // Drop the line and its newline; then, if that left two blank lines
            // meeting, drop one of them.
            let mut cut_end = (line_end + 1).min(out.len());
            let blank_before = line_start == 0 || out[..line_start].ends_with("\n\n");
            if blank_before && out[cut_end..].starts_with('\n') {
                cut_end += 1;
            }
            out.replace_range(line_start..cut_end, "");
        }
    }
    let filled: Vec<(String, String)> = values
        .iter()
        .filter(|(_, t)| !t.is_empty())
        .cloned()
        .collect();
    splice(&out, &filled)
}

/// Replace every `{{TOKEN}}` in `snippets` with its text, re-indented to where
/// the token sits.
fn splice(doc: &str, snippets: &[(String, String)]) -> String {
    let mut out = doc.to_string();
    for (token, text) in snippets {
        let tok = format!("{{{{{token}}}}}");
        while let Some(pos) = out.find(&tok) {
            let line_start = out[..pos].rfind('\n').map_or(0, |i| i + 1);
            let prefix = &out[line_start..pos];
            let indent = if prefix.trim_start().starts_with("- ") {
                format!("{}  ", &prefix[..prefix.len() - prefix.trim_start().len()])
            } else {
                prefix
                    .chars()
                    .take_while(|c| c.is_whitespace() || *c == '>')
                    .collect()
            };
            let body = if indent.is_empty() {
                text.clone()
            } else {
                text.lines()
                    .enumerate()
                    .map(|(i, l)| {
                        if i == 0 {
                            l.to_string()
                        } else if l.is_empty() {
                            indent.trim_end().to_string()
                        } else {
                            format!("{indent}{l}")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            out.replace_range(pos..pos + tok.len(), &body);
        }
    }
    out
}

/// Substitute all `{{TOKEN}}` occurrences from `values`. Fails if any `{{...}}`
/// token remains afterward, catching a token the map forgot.
pub fn substitute(doc: &str, values: &BTreeMap<&str, String>) -> Result<String> {
    let mut out = doc.to_string();
    for (token, value) in values {
        out = out.replace(&format!("{{{{{token}}}}}"), value);
    }
    if let Some(pos) = out.find("{{") {
        let tail = &out[pos..];
        let end = tail.find("}}").map(|e| pos + e + 2).unwrap_or(out.len());
        bail!("unsubstituted token: {}", &out[pos..end]);
    }
    Ok(out)
}

/// The whole pipeline for one master: strip the authoring section, expand the
/// shared snippets and then the project's sections in the master and in every
/// `extra` value, merge `extra` over the standing map for `project`, and
/// substitute.
pub fn resolve(master: &str, project: &str, extra: &[(&str, &str)]) -> Result<String> {
    let values = project_values(project)?;
    let mut map = token_map(project);
    for (key, value) in extra {
        map.insert(key, expand_project(&expand_shared(value), &values));
    }
    let doc = expand_project(&expand_shared(&strip_project_variables(master)), &values);
    substitute(&doc, &map)
}

/// The standing token map: the autodetected project name. Everything else a
/// project sets comes from its file, through `expand_project`.
pub fn token_map(project: &str) -> BTreeMap<&str, String> {
    BTreeMap::from([("PROJECT", project.to_string())])
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn strips_project_variables_section() {
        let doc =
            "# Title\n\nintro\n\n## Project variables\n\n| a | b |\n\ntext\n\n## Roles\n\nbody\n";
        let out = strip_project_variables(doc);
        assert!(
            !out.contains("Project variables"),
            "section not stripped: {out:?}"
        );
        assert!(out.contains("## Roles"), "following section lost: {out:?}");
        assert!(out.contains("intro"), "preceding content lost: {out:?}");
        assert!(
            out.contains("## Roles\n\nbody"),
            "Roles must sit flush: {out:?}"
        );
    }

    #[test]
    fn substitutes_known_tokens() {
        let mut map = BTreeMap::new();
        map.insert("PROJECT", "gpt-x".to_string());
        let out = substitute("model is {{PROJECT}}.", &map).expect("known token resolves");
        assert_eq!(out, "model is gpt-x.");
    }

    #[test]
    fn shared_snippet_expands() {
        let out = expand_shared("a {{SHARED_LAUNCH}} b");
        assert!(out.contains("no-pipes"), "snippet not expanded: {out:?}");
        assert!(!out.contains("{{SHARED_LAUNCH}}"), "token left: {out:?}");
    }

    #[test]
    fn shared_snippet_indents_under_a_bullet() {
        let out = expand_shared("- {{SHARED_LAUNCH}}");
        let second = out.lines().nth(1).expect("snippet spans several lines");
        assert!(
            second.starts_with("  ") && !second.starts_with("   "),
            "continuation must sit under the bullet text: {second:?}"
        );
    }

    #[test]
    fn shared_snippet_flush_left_stays_flush() {
        let out = expand_shared("{{SHARED_LAUNCH}}");
        for line in out.lines() {
            assert!(
                !line.starts_with(' '),
                "flush-left placement must not indent: {line:?}"
            );
        }
    }

    #[test]
    fn unsubstituted_token_is_an_error() {
        let map = BTreeMap::new();
        let err = substitute("{{MISSING}}", &map).expect_err("missing token is an error");
        assert!(err.to_string().contains("{{MISSING}}"), "err: {err}");
    }

    #[test]
    fn embedded_resolve_spec_master_fully_resolves() {
        assert_resolves(crate::RESOLVE_SPEC);
    }

    #[test]
    fn embedded_resolve_waves_master_fully_resolves() {
        assert_resolves(crate::RESOLVE_WAVES);
    }

    #[test]
    fn embedded_resolve_spar_master_fully_resolves() {
        assert_resolves(crate::RESOLVE_SPAR);
    }

    #[test]
    fn embedded_hunt_master_resolves_in_every_mode() {
        for (_, mode) in HUNT_MODES {
            assert_resolves_with(crate::HUNT, mode);
        }
    }

    /// A snippet embedded in a brief must stay inside the brief's blockquote,
    /// or the hunter reads the rest of the question as the orchestrator's prose.
    #[test]
    fn a_snippet_in_a_brief_stays_quoted() {
        let out = expand_shared(">    lead\n>    {{SHARED_HOST_FOOTPRINT}}\n\nafter");
        let quoted: Vec<&str> = out.lines().take_while(|l| !l.is_empty()).collect();
        assert!(quoted.len() > 2, "snippet did not expand: {out:?}");
        for line in &quoted {
            assert!(line.starts_with(">    "), "line left the quote: {line:?}");
        }
    }

    /// The host-and-footprint list is the one item both hygiene and
    /// verification carry, each for its own subject.
    #[test]
    fn hygiene_and_verification_both_carry_the_host_footprint() {
        for mode in [HUNT_HYGIENE, HUNT_VERIFICATION] {
            assert!(emit(crate::HUNT, mode).contains("NUMA topology"));
        }
    }

    /// Every mode set must fill exactly the same tokens, or one mode resolves
    /// and another bails on whatever the master asked for and it forgot.
    #[test]
    fn hunt_modes_fill_the_same_tokens() {
        let keys = |set: &[(&str, &str)]| -> Vec<String> {
            let mut k: Vec<String> = set.iter().map(|(k, _)| (*k).to_string()).collect();
            k.sort();
            k
        };
        for (name, mode) in HUNT_MODES {
            assert_eq!(keys(HUNT_DEFECT), keys(mode), "mode {name}");
        }
    }

    #[test]
    fn embedded_spar_master_fully_resolves() {
        assert_resolves(crate::SPAR);
    }

    /// Every emitted document, each hunt mode included.
    pub(crate) fn every_emit() -> Vec<String> {
        let mut out: Vec<String> = [
            crate::RESOLVE_SPEC,
            crate::RESOLVE_WAVES,
            crate::RESOLVE_SPAR,
            crate::SPAR,
        ]
        .into_iter()
        .map(|m| emit(m, &[]))
        .collect();
        for (_, mode) in HUNT_MODES {
            out.push(emit(crate::HUNT, mode));
        }
        out
    }

    /// Every document sends the agent to `review config`, since that is the only
    /// place the available providers and profiles are resolved.
    #[test]
    fn every_emit_sends_the_agent_to_review_config() {
        for doc in every_emit() {
            assert!(
                doc.contains("run `review config`"),
                "missing review config: {doc}"
            );
        }
    }

    /// Every document launches `review`, so every one carries the harness
    /// timeout workaround, and none keeps a blanket ban that contradicts it.
    #[test]
    fn every_emit_carries_the_bash_timeout_rule() {
        for doc in every_emit() {
            assert!(
                doc.contains("`timeout: 18000000`"),
                "missing the bash timeout rule"
            );
            assert!(
                !doc.contains("Never set a timeout on anything."),
                "blanket timeout ban contradicts the rule"
            );
        }
    }

    /// `review` still accepts its old spellings with a warning, so a master that
    /// kept one would run and nothing would notice. Every fresh launch pins a
    /// provider, since a configured default may fan out to several. And no launch
    /// passes an archetype: the brief is the whole instruction, so a persona
    /// configured elsewhere would be a hidden one.
    #[test]
    fn every_launch_uses_current_review_syntax() {
        for doc in every_emit() {
            for stale in [
                "--profile",
                "--session",
                "review bare",
                "review bugs",
                "review goal",
                "review resume",
            ] {
                assert!(!doc.contains(stale), "stale review syntax {stale:?}");
            }
            for line in doc.lines().filter(|l| l.contains("| review ")) {
                assert!(
                    !line.contains(" -a ") && !line.contains("--archetype"),
                    "launch with an archetype: {line:?}"
                );
                if line.contains("| review message") {
                    continue;
                }
                assert!(
                    line.contains("--provider "),
                    "launch without --provider: {line:?}"
                );
            }
        }
    }

    /// The user names the model for every role, so no document may name one
    /// itself. Spar's partner is a codex session by design, which is a provider
    /// and not a Claude model, so spar passes too.
    #[test]
    fn no_emit_names_a_claude_model() {
        for doc in every_emit() {
            let lower = doc.to_lowercase();
            for model in ["opus", "sonnet", "fable", "haiku", "agent("] {
                assert!(!lower.contains(model), "names a model: {model:?}");
            }
        }
    }

    /// Every loop that launches Claude agents carries the report-file rule.
    /// Spar is exempt: its only partner is a codex session.
    #[test]
    fn every_loop_carries_the_report_file_rule() {
        let mut loops: Vec<String> = [
            crate::RESOLVE_SPEC,
            crate::RESOLVE_WAVES,
            crate::RESOLVE_SPAR,
        ]
        .into_iter()
        .map(|m| emit(m, &[]))
        .collect();
        for (_, mode) in HUNT_MODES {
            loops.push(emit(crate::HUNT, mode));
        }
        for doc in loops {
            assert!(
                doc.contains("## A Claude agent writes its own report to disk"),
                "missing the report-file rule"
            );
        }
    }

    #[test]
    fn sections_split_on_level_one_headings() {
        let got = sections("\n# a\n\nfirst\n## kept\n\n# b-c\nsecond\n").expect("parses");
        assert_eq!(
            got,
            vec![
                ("a".to_string(), "first\n## kept".to_string()),
                ("b-c".to_string(), "second".to_string()),
            ]
        );
        assert_eq!(section_token("PROJECT", "b-c"), "PROJECT_B_C");
    }

    #[test]
    fn sections_refuse_stray_text_and_duplicates() {
        assert!(sections("stray\n# a\n").is_err());
        assert!(sections("# a\nx\n# a\ny\n").is_err());
    }

    /// Every project file parses and carries only sections the procedure has a
    /// slot for, and every slot is used by some emitted document, so neither a
    /// typo in a project file nor a slot no master reads survives the gate.
    #[test]
    fn project_files_fill_only_real_slots() {
        for (name, _) in PROJECT_FILES {
            project_values(name).expect("project file has only known sections");
        }
        let raw: Vec<String> = [
            crate::RESOLVE_SPEC,
            crate::RESOLVE_WAVES,
            crate::RESOLVE_SPAR,
            crate::SPAR,
            crate::HUNT,
        ]
        .into_iter()
        .map(expand_shared)
        .collect();
        for (slot, _) in PROJECT_SECTIONS {
            let tok = format!("{{{{{}}}}}", section_token("PROJECT", slot));
            assert!(
                raw.iter().any(|doc| doc.contains(&tok)),
                "no master uses {tok}"
            );
        }
    }

    #[test]
    fn an_empty_slot_leaves_no_trace() {
        let values = vec![("PROJECT_X".to_string(), String::new())];
        assert_eq!(expand_project("a\n\n{{PROJECT_X}}\n\nb", &values), "a\n\nb");
        assert_eq!(
            expand_project("- a\n{{PROJECT_X}}\n- b", &values),
            "- a\n- b"
        );
    }

    #[test]
    fn a_filled_slot_is_placed_like_a_snippet() {
        let values = vec![("PROJECT_X".to_string(), "one\ntwo".to_string())];
        assert_eq!(expand_project("- {{PROJECT_X}}", &values), "- one\n  two");
    }

    /// Every known project resolves every document, its sections spliced in.
    #[test]
    fn every_project_resolves_every_document() {
        for (project, _) in PROJECT_FILES {
            for master in [
                crate::RESOLVE_SPEC,
                crate::RESOLVE_WAVES,
                crate::RESOLVE_SPAR,
                crate::SPAR,
            ] {
                resolve(master, project, &[]).expect("resolves");
            }
            for (_, mode) in HUNT_MODES {
                resolve(crate::HUNT, project, mode).expect("resolves");
            }
        }
    }

    fn emit(master: &str, extra: &[(&str, &str)]) -> String {
        resolve(master, "orchestrate", extra).expect("master should fully resolve")
    }

    /// An embedded master must carry no token the map does not fill, and must
    /// emit plain ascii.
    fn assert_resolves(master: &str) {
        assert_resolves_with(master, &[]);
    }

    fn assert_resolves_with(master: &str, extra: &[(&str, &str)]) {
        let out = emit(master, extra);
        assert!(!out.contains("Project variables"));
        // Output is pure ascii: no escapes, and no gremlin characters (em-dash,
        // smart quotes) that a hand edit to a master could smuggle in.
        assert!(!out.contains('\x1b'), "output must carry no ANSI escapes");
        if let Some(ch) = out.chars().find(|c| !c.is_ascii()) {
            panic!("non-ascii character in emitted document: {ch:?}");
        }
    }
}
