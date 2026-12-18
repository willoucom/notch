# [Name of the domain]

## Use case

[The need of the user, in one or two sentences]

## Data sources

| Data source | Data provided, in the terms of the domain |
| --- | --- |
| [data source] | [data] |

## Building blocks

- [optional part: link to the spec of each building block used]

## Feature: [name]

### Definition

[What the feature is and its scope in the domain, in one or two sentences]

### Life cycle

| State change | Initial state | Trigger | Final state |
| --- | --- | --- | --- |
| C1 | [state] | [action of the user, data received or due time] | [state] |

### Function

#### Data received

| Data | Origin | Possible values |
| --- | --- | --- |
| [data] | [where it comes from] | [values] |

#### Rules

- **F1.** [condition, then observable result]

#### Data produced

| Data | Possible values |
| --- | --- |
| [data] | [values] |

### Display

#### Elements

| Rule | Display condition | Design system element | Content | Element state |
| --- | --- | --- | --- | --- |
| A1 | [state of the feature or condition] | [element] | [content] | [state] |

#### Actions

| Rule | Condition | User action | Effect |
| --- | --- | --- | --- |
| A2 | [state of the feature or condition] | [action] | [effect] |

### Tests

| Test | Rules and state changes | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | [validated rules and state changes] | [initial data] | [action] | [result] |

Rules and state changes that a third-party tool carries out: [optional part: rules and state changes]

Rules and state changes that cannot be tested automatically: [rules and state changes]

#### Edge cases

| Test | Rules and state changes | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| L1 | [validated rules and state changes] | [initial data] | [action] | [result] |
