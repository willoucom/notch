# Spec writing guide

## Common rules

- A spec describes the product and nothing else: no decision, no justification, no implementation, no ticket, no example.
- The [glossary](glossary.md) defines only the terms specific to the project. A spec uses each of them with that meaning. A word used in its usual meaning, or in its Windows meaning, is not added to it.
- A spec follows the template of its family, stored in `specs-v2/_template/`. Each text in square brackets is replaced there by the content of the spec. A part without content, unless it is optional, holds the word "None".
- Each rule can be carried out without interpretation.
- Each rule, each state change and each test has an identifier, unique in the spec: `C` for a state change, `F` for a rule of the function, `A` for a rule of the display, `T` for a test, `L` for an edge case, followed by a number. In a domain, the numbering continues from one feature to the next.
- A case enters a spec only if the user asks for it, or if evidence has established it.
- Together, the specs make it possible to create the whole application.

## Family and folder

| Family | Folder | What it describes |
| --- | --- | --- |
| Structural | `specs-v2/structural/` | The foundation of the application. The first structural spec defines the division into domains. |
| Building block | `specs-v2/building-block/` | The behavior that at least two domains share. A building block only exists if two domains share the same behavior. |
| Domain | `specs-v2/domain/` | A part of the application that answers a use case. One domain per use case, not per data source. |

The island belongs to the structural family; what is displayed in the island belongs to a domain.

## Parts specific to a family

### Interface contract (building block)

- **Input**: the data that the building block receives.
- **Output**: what it produces.

Each piece of data has its meaning and its possible values.

### Use case (domain)

The need of the user that the domain answers.

### Data sources (domain)

The data sources that plug into the domain. Each one translates its data into the terms of the domain.

### Building blocks (domain)

The building blocks that the domain uses, each as a link to its spec. This part is optional: it is removed from a domain that uses none. The spec of a building block does not name the domains that use it.

- The domain inherits all the behavior of the building block: its function and its display apply to the domain. The domain does not repeat them.
- The domain can extend this behavior by adding rules, and override it by replacing a rule. A rule that replaces another one names the building block and the identifier of the replaced rule. The rules that are not replaced apply as they are.
- The feature that uses the building block names it in its rules. It defines the data it gives to the building block and what it does with the output, according to its interface contract.
- The rules of the building block are tested in its spec. The domain only tests its own rules, including those that extend or override the building block, and its state changes.

### Feature (domain)

A domain is divided into features. Every behavior of a domain is defined in a feature, except the behavior it inherits from a building block. Each feature has its Definition, its Life cycle, and its Function, Display and Tests parts.

#### Definition

What the feature is and its scope in the domain, in one or two sentences, in the terms of the glossary. The Definition contains no rule.

#### Life cycle

The state changes of the feature. Each one gives the initial state, the trigger and the final state. The trigger is an action of the user, data received from a data source or a due time.

- When the feature appears, the initial state is "None". When it disappears, the final state is "None".
- The states of the feature are only defined in the Life cycle. The other parts refer to them by their name.

## Function

The function describes what the described part does: the data it receives, the rules it applies to them and what it produces.

- It describes the observable behavior, not the way to obtain it.
- A rule gives a condition and its observable result.
- In a domain, each rule belongs to a feature. A data source only appears there through the data it provides, in the terms of the domain.
- In a building block, the function only covers the input and the output of its interface contract.

## Display

The display describes what the user sees and what they can do: the displayed elements, their content, their states, the possible actions and their effect.

- Each displayed element and each possible action is a rule of the display.
- The spec names the elements of the design system, stored in `design-system/`; it does not describe their appearance. An element missing from the design system is added to it before the spec names it.
- No animation, no translation.

## Tests

The tests describe what is validated, not the code.

- Each rule of the function and of the display, and each state change of the life cycle, has at least one test when our own code carries it out. What a third-party tool carries out, such as Inno Setup, is not tested: it is the responsibility of its creator. A rule, or a part of a rule, without a test is marked as such, with the reason: a third-party tool carries it out, or it cannot be tested automatically.
- A test gives the rules and the state changes it validates, the fixed initial data, the action, and the expected result.
- Every test goes through the test bench, on fixed data.
- No test runs in real time: no test waits for a delay or measures over a duration. The time of a test is the one that the fixed data of the test bench sets.

### Edge cases

Each edge case is written in the Edge cases part, in the same form as a test.
