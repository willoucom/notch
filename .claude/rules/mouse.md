# Mouse and input

Never run anything that moves the mouse cursor or sends keyboard or mouse input without asking the user first and waiting for their go-ahead, saying how long it lasts. Scripts never move the cursor: `scripts/measure.ps1` drives the island with `notch.exe` arguments instead, and can run without asking.
