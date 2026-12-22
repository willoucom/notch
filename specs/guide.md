# Spec-driven workflow

This guide is the only reference for the specs of the application: what they are, how they are written, reviewed and validated, and how they lead to the code. Every other document points to it and does not restate it.

## Absolute rule

Together, the specs make it possible to create the whole application, with a defined functional scope and automated tests.

The process is: spec, then code, then delivery. No code without a validated spec. The code that draws an element of the design system follows the design system, which is its spec.

## Approach

Domain-driven design gives the division of the application and its vocabulary. Spec-driven development gives the order of the work.

## Glossary

The [glossary](glossary.md) defines the terms specific to the project. A spec uses each of them with that meaning. A word used in its usual meaning, or in the meaning that the platform of the application gives it, is not added to it.

## Terms of the method

A spec uses each of these terms with this meaning, in every project.

| Term | Meaning |
| --- | --- |
| Spec | The document that describes a part of the application. |
| Family | A category of specs: structural or domain. |
| Structural | The family of the specs that describe the foundation of the application. |
| Foundation | The technologies of the application, the location of its files and its base components. |
| Base component | A part of the foundation with an observable behavior, that the application needs when it has no domain. |
| Domain | A business domain of the application: the use cases that work on the same data, in the same terms. Also the family of the specs that each describe one. |
| Data source | What provides data to a domain from outside the application, and translates them into the terms of this domain. |
| Feature | A part of a domain whose states change independently of the other parts of this domain. |
| Use case | A need of the user that the application answers. |
| Design system | The rules, in `design-system/README.md`, that describe every visual element of the application, with its appearance and the rules of its use. |
| Test bench | The tool that runs the application without human intervention, on fixed data. |

## Families

The families form a hierarchy, from the lowest level to the highest.

| Level | Family | Folder | What it describes |
| --- | --- | --- | --- |
| 1 | Structural | `specs/structural/` | The foundation of the application. |
| 2 | Domain | `specs/domain/` | A business domain of the application. One domain per business domain, not per data source: two data sources that provide the same data plug into the same domain. |

A part of the application with an observable behavior that is not a domain belongs to the family that these questions give, in this order:

1. If the application needs the part when it has no domain, the part is structural.
2. Otherwise, if a single domain uses the part, the part belongs to the spec of this domain.
3. Otherwise, if several domains use the part, each of them states in its spec the requirements it needs: the part has no spec of its own.
4. Otherwise, the application has no use for the part: it has no spec and no code.

Code that several domains share without an observable behavior of its own, such as the client of an API, has no spec: a structural spec states its technology and the location of its files.

Example, in an organizer application:

- The main window holds what the domains display. The application needs it when it has no domain: it is structural.
- The user consults, creates and moves their events: the Calendar domain answers these use cases. Google Calendar and Outlook Calendar are two data sources of this domain, not two domains.
- The client of the APIs of Google Calendar and Outlook Calendar has no spec.

A structural spec relies only on structural specs. A domain relies on structural specs, and never on another domain. A spec links to each spec it relies on.

Each family has its template, `_template.md`, in its folder. A spec is created from the template of its family.

## What a spec contains

### Common rules

- A spec describes the product and nothing else: no justification, no implementation, no ticket, no example. Only a structural spec states decisions, in its Decisions part: the technologies of the application and the location of its files.
- A spec is closed: what no requirement states is not required, and its absence is not a defect.
- A case enters a spec only if the contributor asks for it.
- Each requirement can be carried out without interpretation.
- A part of the template that does not apply to the spec is absent.

### Requirements

Every decision of a structural spec (`D`), rule of the function (`F`), rule of the display (`A`) and state change of a life cycle (`C`) is a requirement. A requirement follows the syntax of EARS (<https://alistairmavin.com/ears/>), with its clauses always in this order:

> While [precondition], when [trigger], the [system] shall [response].

- The precondition and the trigger are optional; the system and the response are not.
- The system is the part that the spec describes, named as the spec names it: "the calendar", "the main window".
- A requirement states one response.
- A requirement that applies at all times has no keyword: "The [system] shall [response]."
- A requirement about an unwanted event uses `If … then`: "If [trigger], then the [system] shall [response]."
- A state change gives its initial state, its trigger and its final state: "While [initial state], when [trigger], the [system] shall be [final state]." The system is the part that has the states: a base component or a feature. The trigger is an action of the user, data received, or a due time. When the part appears, the initial state is "none"; when it disappears, the final state is "none".

Each requirement, test and edge case has an identifier, unique in the spec: its letter followed by a number. In a domain, the numbering of each letter continues from one feature to the next.

Examples, in the feature Event of the Calendar domain, whose states are Displayed and none:

- **C1.** While none, when the data source provides an event, the event shall be Displayed. Verification: T1.
- **C2.** While Displayed, when the data source deletes the event, the event shall be none. Verification: T2.
- **F1.** The calendar shall display the times of the events in the 24-hour format. Verification: T1.
- **F2.** While an event is Displayed, when the user selects it, the calendar shall display its end time. Verification: T3.
- **F3.** If the data source provides an event without a title, then the calendar shall display it with the title `No title`. Verification: T4.
- **A1.** While an event is Displayed, the calendar shall display it as a card of the design system, with its title and its start time. Verification: T1.

### Verification

Each requirement declares how it is verified, in one of three modes:

| Mode | Meaning | Example |
| --- | --- | --- |
| The identifiers of its tests and edge cases | Tests of the test bench validate it. | `Verification: T1, L2.` |
| `Review` | Step 5, Conformance review, checks it in the code, because it cannot be tested automatically. | `Verification: Review.` |
| The name of a third-party tool | That tool carries it out with the settings of the project. It is not tested: step 5, Conformance review, checks the settings. | `Verification: Inno Setup.` |

Everything that our own code carries out and that can be tested automatically has at least one test, except the appearance of the elements of the design system, which step 5, Conformance review, checks.

### Tests

The tests describe what is validated, not the code.

- A test gives the requirements it validates, the fixed initial data, the action, and the expected result.
- Every test goes through the test bench, on fixed data.
- No test runs in real time: no test waits for a delay or measures over a duration. The time of a test is the one that the fixed data of the test bench sets.
- An edge case is a test whose fixed data are at a limit of their possible values, or outside them. It is written in the Edge cases part, in the same form as a test, with an identifier `L`.

Example, which validates C1, F1 and A1 of the examples of requirements:

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | C1, F1, A1 | Date of the test bench: Monday 2 March 2026; the week of 2 March 2026 is displayed; no event | The data source provides the event `Dentist`, on 3 March 2026 from 14:00 to 15:00 | The day of 3 March 2026 contains a card with `Dentist` and `14:00` |

### Function

The function describes what the described part does: the data it receives, the requirements it applies to them, and what it produces. It describes the observable behavior, not the way to obtain it.

### Display

The display describes what the user sees and what they can do: the displayed elements, their content, their states, the possible actions and their effect.

- The design system is not code: a structural spec states the technology that draws it. A spec names the elements of the design system and does not describe their appearance. An element missing from the design system is added to it before a spec names it.
- What the application does with an element is a behavior, described by a spec: the data it displays, their order, the effect of an action of the user.

  Example: the week grid is a control of the design system. That the calendar displays each event in the day of its start date is a requirement of the Calendar domain.

### Parts specific to a family

| Family | Parts |
| --- | --- |
| Structural | Decisions, Life cycle, Function, Display, Tests, Edge cases |
| Domain | Use cases, Data sources, then for each feature: Definition, Life cycle, Function, Display, Tests, Edge cases |

- **Decisions** (structural): the technologies of the application and the location of its files. A decision is a requirement that applies at all times: "**D1.** The application shall be written in Rust. Verification: `Review`."
- **Use cases** (domain): the needs of the user that the domain answers.
- **Data sources** (domain): the data sources that plug into the domain. Each one only appears in the requirements through the data it provides.
- **Feature** (domain): every behavior of a domain is defined in a feature. Two parts whose states always change together are one feature.

  Example: in the Calendar domain, an event appears and disappears when the data source provides or deletes it, while the displayed week changes when the user selects another week. Event and Week are two features.
- **Definition** (feature): what the feature is and its scope in the domain, in one or two sentences, in the terms of the method and of the glossary. It contains no requirement.
- **Life cycle** (structural, feature): the state changes of the described part. Its states are only defined there; the other parts refer to them by their name.

## Steps

One session does one step, except that steps 1 to 3 may share a session. The next step starts in a new session, from the documents of the repository alone.

1. **Writing.** Change the specs concerned directly, or create one from the template of its family. Check the draft against this guide before showing it. Ask the contributor about anything left open.
2. **Review.** For each spec, start one agent with the comprehension prompt, then one agent with the feasibility prompt. Show both reports to the contributor, word for word.
   - The contributor compares the comprehension report with what they meant. Each divergence is an ambiguity, corrected in the spec. A sentence read in more than one way is corrected in the spec only when the contributor judges that one of its readings would lead to a wrong implementation; its other readings are not defects. A correction first narrows or removes the sentence that allowed the wrong reading; it adds a requirement only when the behavior the contributor meant is stated nowhere. Nothing else is a defect.
   - Each item reported "blocked" by the feasibility agent is corrected in the spec.
   - After the corrections, step 2 starts again on the corrected spec, until neither report gives anything to correct.
3. **Validation** by the contributor, one spec at a time, as defined below. After it, no question and no interpretation are left.
4. **Code**, with the tests the spec describes. The code follows the validated spec. When the spec cannot be implemented without interpretation, the work stops and says what is missing: never work around it.
5. **Conformance review.** Start one agent with the conformance prompt. Show its report to the contributor, word for word. Each item reported "not conformant" is corrected in the code; when the spec is what must change, the work goes back to step 1.
6. **Delivery.** The spec, its code and its tests enter the main branch together, in one change, after step 5.

### Comprehension prompt

> Read the spec `<path>`, with the section Terms of the method of `specs/guide.md` and with `specs/glossary.md` for the meaning of its terms. These are the only texts you get: read no other section of `specs/guide.md`, open no other file, follow none of the links of the spec, change nothing. The spec is closed: what no requirement states is not required.
>
> For each requirement and each test, say in your own words what you understood: what must be true of the product, and how it is verified. When a sentence allows more than one reading, give each reading and say which one you would implement. Do not report defects and do not propose changes: only state your understanding.

### Feasibility prompt

> Check that the spec `<path>` can be implemented as it is written. Read it with `specs/guide.md`, `specs/glossary.md`, the specs it links to, the design system and the code. Change nothing. The spec is closed: what no requirement states is not required.
>
> For each requirement and each test, answer:
>
> - "feasible", when it can be implemented without interpretation;
> - "blocked", when the spec leaves something to interpret or relies on something that neither the documents nor the code define. Say what is missing.
>
> Prove each answer with a file and a line. What the code does not contain yet, but the spec defines, is feasible. Propose no solution and no workaround.

### Conformance prompt

> Check that the code carries out the spec `<path>`. Read the spec with `specs/guide.md`, `specs/glossary.md`, the specs it links to, the design system and the code. Run the test bench with the command that `AGENTS.md` gives. Change nothing else.
>
> Answer "conformant" or "not conformant", and say what differs when it is not:
>
> - for each test and each edge case of the spec: a test of the test bench has the same fixed data, the same action and the same expected result, and it passes;
> - for each requirement whose verification is `Review`: the code carries it out as it is written;
> - for each requirement whose verification is a third-party tool: the settings of the project make this tool carry it out;
> - for each element of the design system that `<path>` names, or that it describes when `<path>` is the design system: the code that draws it follows the rules of the design system.
>
> Prove each answer with a file and a line. Propose no solution.

## Validation

A committed spec is validated. A new or changed spec is never committed before its validation, which is obtained in one way only:

- Ask a question that names the file of the spec and asks for nothing but its validation. One question per spec.
- Only an affirmative answer to that question validates the spec. No other message does, whatever it approves: code, a correction, another spec, a commit, the rest of the work. An approval given before the question never counts.
- The validation covers the spec as it stands when the question is asked. Any later change to the spec requires a new question.
- In doubt, the spec is not validated: ask.
- The design system is validated in the same way: a new or changed `design-system/README.md` is never committed before its validation.
- The glossary is validated in the same way. Each spec that uses a changed term goes through steps 2 and 3 again.

## Commits

The scope of a commit tied to a spec is the file name of the spec: `feat(calendar): …`, `fix(main-window): …`. A commit never changes two specs. A commit that changes the design system has the scope `design-system`, and changes no spec.
