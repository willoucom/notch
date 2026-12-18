# Spec-driven workflow

This guide is the only reference for the specs of the application: what they are, how they are written, reviewed and validated, and how they lead to the code. Every other document points to it and does not restate it.

## Absolute rule

Together, the specs make it possible to create the whole application, with a defined functional scope and automated tests.

The process is: spec, then code, then delivery. No code without a validated spec.

## Approach

Domain-driven design gives the division of the application and its vocabulary. Spec-driven development gives the order of the work.

## Glossary

The [glossary](glossary.md) defines the terms specific to the project. A spec uses each of them with that meaning. A word used in its usual meaning, or in its Windows meaning, is not added to it.

## Families

| Family | Folder | What it describes |
| --- | --- | --- |
| Structural | `specs-v2/structural/` | The foundation of the application. The first structural spec defines the division into domains. |
| Building block | `specs-v2/building-block/` | The behavior that at least two domains share. A building block only exists if two domains share the same behavior. |
| Domain | `specs-v2/domain/` | A part of the application that answers a use case. One domain per use case, not per data source. |

Each family has its template in `specs-v2/_template/`. A spec is created from the template of its family.

## What a spec contains

### Common rules

- A spec describes the product and nothing else: no decision, no justification, no implementation, no ticket, no example.
- A spec is closed: what no requirement states is not required, and its absence is not a defect.
- A case enters a spec only if the contributor asks for it, or if evidence has established it.
- Each requirement can be carried out without interpretation.
- A part of the template that does not apply to the spec is absent.

### Requirements

Every rule of the function (`F`), rule of the display (`A`) and state change of a life cycle (`C`) is a requirement. A requirement follows the syntax of EARS (<https://alistairmavin.com/ears/>), with its clauses always in this order:

> While <precondition>, when <trigger>, the <system> shall <response>.

- The precondition and the trigger are optional; the system and the response are not.
- The system is the part that the spec describes, named as the spec names it: "the island", "the installer".
- A requirement states one response.
- A requirement that applies at all times has no keyword: "The <system> shall <response>."
- A requirement about an unwanted event uses `If … then`: "If <trigger>, then the <system> shall <response>."
- A state change gives its initial state, its trigger and its final state: "While <initial state>, when <trigger>, the <feature> shall be <final state>." The trigger is an action of the user, data received from a data source, or a due time. When the feature appears, the initial state is "none"; when it disappears, the final state is "none".

Each requirement has an identifier, unique in the spec: its letter followed by a number. In a domain, the numbering continues from one feature to the next.

### Verification

Each requirement declares how it is verified, in one of three modes:

| Mode | Meaning |
| --- | --- |
| The identifiers of its tests | Tests of the test bench validate it. |
| `Review` | The conformance review checks it in the code, because it cannot be tested automatically. |
| The name of a third-party tool | That tool carries it out with the settings of the project. It is not tested: it is the responsibility of the creator of the tool. |

Everything that our own code carries out and that can be tested automatically has at least one test.

### Tests

The tests describe what is validated, not the code.

- A test gives the requirements it validates, the fixed initial data, the action, and the expected result.
- Every test goes through the test bench, on fixed data.
- No test runs in real time: no test waits for a delay or measures over a duration. The time of a test is the one that the fixed data of the test bench sets.
- Each edge case is written in the Edge cases part, in the same form as a test, with an identifier `L`.

### Function

The function describes what the described part does: the data it receives, the requirements it applies to them, and what it produces. It describes the observable behavior, not the way to obtain it.

### Display

The display describes what the user sees and what they can do: the displayed elements, their content, their states, the possible actions and their effect.

- The spec names the elements of the design system (`design-system/README.md`); it does not describe their appearance. An element missing from the design system is added to it before a spec names it.
- No animation, no translation.

### Parts specific to a family

| Family | Parts |
| --- | --- |
| Structural | Function, Display, Tests, Edge cases |
| Building block | Interface contract, Function, Display, Tests, Edge cases |
| Domain | Use case, Data sources, Building blocks, then for each feature: Definition, Life cycle, Function, Display, Tests, Edge cases |

- **Interface contract** (building block): what the building block receives and what it produces, each piece of data with its meaning and its possible values. Its function only covers this input and this output.
- **Use case** (domain): the need of the user that the domain answers.
- **Data sources** (domain): the data sources that plug into the domain. Each one translates its data into the terms of the domain, and only appears in the requirements through the data it provides.
- **Building blocks** (domain): the building blocks that the domain uses, each as a link to its spec. The domain inherits their function and their display and does not repeat them. It can add requirements, and replace one by naming the building block and the identifier of the replaced requirement. The domain only tests its own requirements. The spec of a building block does not name the domains that use it.
- **Feature** (domain): every behavior of a domain is defined in a feature, except the one it inherits from a building block.
- **Definition** (feature): what the feature is and its scope in the domain, in one or two sentences, in the terms of the glossary. It contains no requirement.
- **Life cycle** (feature): the state changes of the feature. Its states are only defined there; the other parts refer to them by their name.

## Steps

One session does one step, except that steps 1 to 3 may share a session. The next step starts in a new session, from the documents of the repository alone.

1. **Writing.** Change the specs concerned directly, or create one from the template of its family. Check the draft against this guide before showing it. Ask the contributor about anything left open.
2. **Review.** For each spec, start one agent with the comprehension prompt, then one agent with the feasibility prompt. Show both reports to the contributor, word for word.
   - The contributor compares the comprehension report with what they meant. Each divergence, and each sentence read in more than one way, is an ambiguity, corrected in the spec. Nothing else is a defect.
   - Each item reported "blocked" by the feasibility agent is corrected in the spec.
3. **Validation** by the contributor, one spec at a time, as defined below. A spec goes through one validation, with no addition on additions. After it, no question and no interpretation are left.
4. **Code**, with the tests the spec describes. The code follows the validated spec. When the spec cannot be implemented without interpretation, the work stops and says what is missing: never work around it.

### Comprehension prompt

> Read the spec `<path>`. It is the only document you get: open no other file, follow none of its links, change nothing. The spec is closed: what no requirement states is not required.
>
> For each requirement and each test, say in your own words what you understood: what must be true of the product, and how it is verified. When a sentence allows more than one reading, give each reading and say which one you would implement. Do not report defects and do not propose changes: only state your understanding.

### Feasibility prompt

> Check that the spec `<path>` can be implemented as it is written. Read it with `specs-v2/guide.md`, `specs-v2/glossary.md`, the specs it links to, the design system and the code. Change nothing. The spec is closed: what no requirement states is not required.
>
> For each requirement and each test, answer:
>
> - "feasible", when it can be implemented without interpretation;
> - "blocked", when the spec leaves something to interpret or relies on something that neither the documents nor the code define. Say what is missing.
>
> Prove each answer with a file and a line. What the code does not contain yet, but the spec defines, is feasible. Propose no solution and no workaround.

## Validation

A committed spec is validated. A new or changed spec is never committed before its validation, which is obtained in one way only:

- Ask a question that names the file of the spec and asks for nothing but its validation. One question per spec.
- Only an affirmative answer to that question validates the spec. No other message does, whatever it approves: code, a correction, another spec, a commit, the rest of the work. An approval given before the question never counts.
- The validation covers the spec as it stands when the question is asked. Any later change to the spec requires a new question.
- In doubt, the spec is not validated: ask.

## Commits

The scope of a commit tied to a spec is the file name of the spec: `feat(clock): …`, `fix(island): …`. A commit never changes two specs.
