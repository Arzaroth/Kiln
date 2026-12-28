---
name: Kiln
description: A compact Omarchy bar panel for choosing and measuring local model configurations.
typography:
  heading:
    fontWeight: 700
  route-value:
    fontWeight: 700
  primary:
    fontWeight: 700
spacing:
  socket-gap: "6px"
  section: "10px"
  row-inset: "12px"
  route-inset: "43px"
components:
  panel:
    width: "484px"
  socket:
    size: "12px"
  route:
    typography: "{typography.route-value}"
    height: "61px"
    padding: "0 {spacing.row-inset} 0 {spacing.route-inset}"
  option:
    height: "40px"
    padding: "0 {spacing.row-inset}"
  primary:
    typography: "{typography.primary}"
    height: "48px"
    padding: "0 {spacing.row-inset}"
  measurement:
    height: "72px"
    padding: "0 {spacing.row-inset}"
  meter:
    height: "5px"
  port:
    width: "72px"
  inventory:
    height: "62px"
---

# Kiln design system

## Overview

**The patch bay**

Read the launcher from top to bottom. A line connects the engine, model and frontend. When configuring an engine, performance settings take the third position. The action directly below the line tells you what the current combination can do.

Open a choice and the route folds into a single line above the list. You can compare options, check memory and return to launch without leaving the bar panel.

**Key characteristics**

- One connected route with three choices.
- A visible distinction between the cursor and the selected value.
- Measurements with units alongside a visual comparison.

## Colors

Omarchy supplies the popup surface and palette. The same roles apply across desktop themes.

| Qt role | Use |
| --- | --- |
| `Commons.Color.popups.text` | Names and values. Use 76% opacity for launcher details and 90% for manager details. |
| `Commons.Color.accent` | Sockets, cursor outlines, primary actions, free memory and measured throughput. |
| `Commons.Color.urgent` | An unavailable router, errors, blocked states and removal controls. Include the affected name or status. |

## Typography

Use `Style.font.family` throughout. The bold `heading` names the page. A bold `subtitle` names each manager item. In the launcher, use `body` for options and actions, with bold for route values, the cursor row and the primary action. Use `bodySmall` for units, settings and dependencies. The manager uses `caption` for keyboard hints.

Keep both ends of a long launcher identifier visible by eliding the middle. Wrap the confirmation summary and explanatory text. Render runtime and catalog names as plain text.

## Layout

[Widget.qml](Widget.qml) fits the panel to the available screen, with a content height limit of 680 logical pixels. The dimensions above are logical pixels before `Style.space` scaling. Use a single column with a fixed header and a scrolling list. Leave requirements and service access below the launcher list.

On picker pages, give the model the widest slot in the route summary. Inside list rows, reserve up to 40% of the width for the trailing detail. Keep the name and its detail on the same row in English and French.

## Elevation & Depth

Rows sit flat on the popup surface. In [Studio.qml](Studio.qml), hover or cursor focus adds 11% accent to the row. The primary action starts at 12% and reaches 23% on hover or focus. A one-pixel outline follows the cursor. Disabled rows retain their position at 48% opacity.

## Shapes

Use circular sockets with a two-unit stroke and a vertical connector of the same width. Launcher rows have square corners. The manager uses `Style.cornerRadius` for inventory rows and a smaller circular dot beside each status.

## Components

- **Route.** Each row pairs a small field name with a bold value. A chevron opens its picker. Fill the socket at the cursor. In the horizontal summary, fill the socket for the field being edited.
- **Picker.** A filled socket at the right marks the selected option. Moving the cursor changes the outline and bold text while the marker stays with the selection.
- **Primary action.** Use a verb and a right arrow. On review, replace the route summary with the target and consequences. Put Cancel first.
- **Memory meter.** When total memory is available, show 40 segments under the device name. Accent marks free memory. Show the free amount alongside the name when known.
- **Run comparison.** Pair the model and run settings with throughput in tok/s. Scale the line below each run against the fastest run in the list. Keep time to first token in milliseconds.
- **Local port.** Place the editable number beside the fixed loopback address. Show the client requirements alongside it.
- **Inventory.** [Manager.qml](Manager.qml) pairs a name and facts with status text and inline actions. The selected row has a 14% accent fill and an outline. An active transfer adds a progress line below the text.

## Do's and Don'ts

### Do

- **Do** keep setup, launch and run comparisons inside the same bar panel.
- **Do** keep the selection marker on the chosen option as the cursor moves.

### Don't

- **Don't** hard-code the simulated theme's palette or type sizes.
- **Don't** rely on the length of a line alone to communicate throughput.
