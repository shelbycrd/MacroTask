# Macro Builder

Open **Build** from the main window while MacroTask is idle. This feature requires a build from current source. The Builder and recorder use separate documents. Playing a recording inside Builder leaves the main window's active recording in place.

## Edit and save

- Choose a command from the dropdown and select **Add**. Edit the inserted line directly, or select **Edit line**, change its parameters, and select **Apply line**.
- Select one or more lines and use **Delete**, **Copy** to duplicate them, or **Up** and **Down** to reorder them. Select the whole block, including its closing `end`, when moving a loop or condition.
- **Undo** uses the native editor's last-edit history. **Revert** restores the last opened or saved workflow. Closing a modified draft asks whether to discard changes.
- **Save** writes a versioned `.mtw` file with embedded references. **Open** validates the entire file before replacing the draft. Opening does not start a run. A relative recording path resolves beside the last opened or saved workflow.

## Run and debug

Use a unique, exact title for `target`. Try a disposable Notepad document first. Move the Builder off the target's client area, especially with Always on top enabled.

**Run** validates the program and starts after a short delay. **Step** executes one instruction. A wait or recorded macro counts as one instruction. **Pause** waits for held input to release and preserves the remaining delay. **Resume** attempts to restore target focus. The rolling log shows line numbers and stop reasons.

Use **Stop** or your global Stop shortcut, F10 by default, to interrupt. Esc stops a running workflow when MacroTask has focus. Builder checks the selected foreground window before sending inputs and checks that mouse destinations belong to its client area.

## Commands

Write one command per line. Commands are case sensitive. Leading whitespace is allowed, and a line beginning with `#` is a comment. Coordinates use physical pixels from the target client area's top-left corner, even when the window is on a monitor to the left of or above the primary display.

| Command | Behavior |
| --- | --- |
| `target "Exact title"` | Finds and focuses a unique visible external window |
| `move x y` | Moves the cursor inside the target |
| `click x y button` | Clicks once. Use 1 for left, 2 for right, 3 for middle |
| `scroll x y ticks` | Scrolls −20 to 20 wheel ticks |
| `key vk` | Presses and releases a decimal Windows virtual-key code |
| `type "text"` | Types up to 256 UTF-16 code units. Embedded double quotes are unsupported |
| `delay ms` | Waits 0 to 600,000 milliseconds |
| `set slot value`, `add slot value` | Changes an integer variable. Slots 0–15 start at zero |
| `if var slot value` | Tests equality. Use an optional `else` and a required `end` |
| `if pixel x y RRGGBB tolerance` | Tests the visible pixel against a color |
| `loop count` | Repeats the block through `end` 1–1,000 times |
| `routine slot`, `call slot` | Defines a reusable top-level block through `end` and calls it. Slots are 0–15 |
| `macro "filename.loop"` | Plays a compatible saved recording |
| `if image id x y width height tolerance` | Tests for a unique image match |
| `waitimg id x y width height tolerance timeout` | Waits for a unique match. Timeout is in milliseconds |
| `clickimg id x y width height tolerance timeout` | Clicks the center of a unique match or stops on timeout |

Workflows allow up to 512 compiled instructions, 16 nested blocks or runtime frames, and 100,000 completed instructions per run. Image actions retry about every 120 ms for up to 60 seconds. Timeout 0 performs one search. Builder can play keyboard-only and absolute-position recordings with compatible events. It rejects recordings containing relative mouse motion because Windows pointer acceleration prevents checking the destination before dispatch. Use the original Play control for those recordings.

## Capture and match an image

1. Select **Capture ref** and confirm. Hold the cursor at the reference's top-left pixel at three seconds and at its bottom-right pixel at six seconds. Both corners are included. Use a distinctive patch up to 24 × 24 pixels.
2. Builder appends a `ref id width height RGB...` line using the first available slot from 0 to 7. Use that ID and set a target-relative search rectangle up to 192 × 192 pixels.
3. Start at tolerance 0 for exact RGB. Tolerance is mean absolute error per channel, up to 32. Multiple matching positions count as ambiguous. Display scaling, theme, animation or occlusion can prevent a match. Matching uses the captured size and visible pixels.

## Example

Replace the title with the exact title of your disposable document window. The routine types once on the second pass.

```text
target "Untitled - Notepad"
routine 0
  if var 0 2
    type "Reached the second pass."
  else
    delay 150
  end
end
loop 3
  add 0 1
  call 0
end
```

## Windows verification

Run `cargo test --offline` and build with `build.ps1`. Launch the executable and run the example in a disposable target. Check Step, Pause and F10 during a long delay. Save and reopen a workflow, then import a damaged copy and verify the current draft stays open. Exercise focus loss, a covered click point, a missing image, two identical image matches, playback of a compatible recording, and a target window on a monitor with negative desktop coordinates. Use `benchmark.ps1` for Windows startup, idle memory and CPU.
