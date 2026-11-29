# Interface contract

TinySquosh uses warm paper tones, forest-green actions and system type. The
default text size is 16px. Appearance settings preserve the user's font size and
theme across sessions. Counts, dimensions and byte sizes use tabular numbers.

The empty workspace opens on the drop target. It names the supported formats
and import limits and offers a file picker and a local sample batch. The alpine
print on the drop target is the first JPEG in that batch. The application bundles
the artwork and processes the sample through the same encoders as imported files.

After import, the drop target becomes a compact strip. The header offers ZIP
export, and the summary totals completed files. The list keeps selection,
processing state and file actions together. The inspector compares the current
draft with the original and applies changes to the selected files. At 1000px and
below, choosing a file moves focus to the inspector beneath the list.

The header provides workspace, archive and settings navigation. The footer shows
local processing and the agent connection status. Dialogs support keyboard focus
and Escape. Async announcements describe outcomes without reading the list on
every poll. Reduced motion keeps all controls and images visible at rest.
