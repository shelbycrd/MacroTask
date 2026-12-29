# Using MacroTask

[Back to README](../README.md)

## Getting started

Download the executable or portable ZIP from [GitHub Releases](https://github.com/shelbycrd/MacroTask/releases/latest). Extract the ZIP into a writable folder if needed. Close any older running instance, then launch MacroTask.

The executable is unsigned, so Windows may display a publisher or reputation warning. Before running it, compare the SHA-256 hash with the release's `SHA256SUMS.txt`:

```powershell
Get-FileHash .\MacroTask.exe -Algorithm SHA256
```

## Controls

| Control | What it does |
| --- | --- |
| Record (F8) | Start or stop recording |
| Play (F9) | Start or stop playback |
| Stop (F10) | Stop recording or playback |
| Speed | 0.5×, 1×, 2× or 4× |
| Repeat | Unlimited (default), 1, 2, 5 or 10 runs |
| Settings | Configure shortcuts, always-on-top, Windows startup, and open/save recordings |
| Build (current source) | Open [Macro Builder](builder.md) |
| Edit (current source) | Inspect or edit the active recording while idle |
| Pause / Resume (current source) | Suspend playback between gestures, preserving the remaining delay |
| Clicker (current source) | Open the independent Auto Clicker panel |

The editor, pause controls and recent list require a build from current source. They are absent from the v0.1.1 download.

Playback starts after a brief launch delay. Repeats have a 250 ms gap. The active Record or Play button becomes Stop.

During playback the status shows events sent in this run and, for finite repeats, the run number. **Pause** waits for held keys or buttons to be released. While **Pausing** is displayed, playback can still send events until that gesture ends or the run finishes. **Cancel** withdraws a pending pause. Use **Stop** for immediate interruption, including while paused. Minimizing ends playback.

**Resume** returns focus to the previous window when possible. Check your target first. The remaining delay continues without another launch countdown. The next event can be immediate.

## Editing a recording

1. Record or open a macro and select **Edit**. Rows show event number, elapsed milliseconds, delay since the previous event and action. Keyboard numbers are Windows virtual-key codes. Use Prev and Next for 64-event pages or the outer buttons to jump to the first or last event.
2. Select an event, enter a whole number of milliseconds and choose **Set delay**. Later events and the recording endpoint shift together. Total time cannot exceed 24 hours.
3. **Delete** removes a matching press and release together, or a single movement or scroll. Other timestamps stay fixed. Anchors, ambiguous pairs and deletions leaving no events are blocked. Review movements after removing a drag.
4. **Trim start** shifts the first event to zero. **Trim end** removes the final idle delay and keeps the final cursor correction at the last action. It refuses to shorten a held input.
5. **Undo** backs out one edit. **Revert** restores the recording from when the editor opened. Escape, Cancel or closing the editor discards the session. **Apply** keeps changes in memory. Use **Settings → Save recording** to write a separate copy. Edited legacy recordings use the duration-aware format when timing or event data changes.

In Settings, choose a path and press **Reopen** to replace the in-memory recording. Save any edits first. The list keeps up to three distinct successful opens or saves in memory until exit. Selecting a path alone has no effect. Reopening never starts playback.

## Settings and recordings

Use the gear button to change the global shortcuts. Record and Play must have different shortcuts; Stop can share either. Unavailable or invalid shortcuts display an error. Select Save settings to keep preferences across restarts. Settings are stored in `MacroTask.settings` beside the executable.

Recordings are not automatically saved. Use Settings to save or open a `.loop` file. Existing supported legacy recordings can still be opened.

## Windows startup and notification area (current source build)

In **Settings**, check **Run on Windows startup** to launch MacroTask at your next Windows sign-in, without showing its main window. This checkbox takes effect immediately and is OFF by default. Uncheck it to remove the current-user startup entry; no administrator access or installer is necessary. Windows may independently disable startup apps or delay them. If you move the portable executable, open Settings in the new location, turn startup off and back on to update its path. Disable startup before deleting the executable.

Minimize the main window to the notification area (check the hidden-icons arrow if necessary). Double-click the MacroTask icon or right-click and select **Open** to restore. Select **Exit** from the tray menu or close the main window with **X** to quit completely. Minimizing or quitting stops recording, playback and clicking; any recording kept in memory is lost on exit unless saved. Global shortcuts and input hooks are inactive while hidden, and re-enabled when Open restores the window. No macro starts automatically. A second ordinary launch opens the existing instance instead of starting another. If Windows cannot register the tray icon, MacroTask keeps or restores a visible window.

## Auto Clicker (current source build)

Open **Clicker** on the main toolbar. Choose an interval from 10 ms to one hour (milliseconds or whole seconds), left/right/middle button, single/double action, and a count (0 = continuous). Current-cursor mode follows the pointer; fixed mode locks to the first eligible click position. A double action counts as one action with two clicks.

Choose a distinct start/stop shortcut (default F6), then Save settings or Start. There is a half-second preparation delay. Move over a harmless target before starting. The clicker pauses over MacroTask's own windows, rejects unavailable shortcuts or invalid settings, and stops on input failure. Stop with the shortcut, the configured macro Stop key, the Stop button, Escape while the panel is focused, or by closing the panel. Recording and playback are unavailable while the clicker is open.

Only ordinary preferences are saved to `MacroTask.clicker.settings` beside the executable. Opening the panel or launching MacroTask never starts clicking. The published v0.1.1 download does not include the current-source Clicker.

## Accuracy and privacy

MacroTask combines raw mouse movement and absolute cursor anchors, preserving recorded timing from start to stop. When queued mouse input arrives after a later keyboard event, it is ordered by Windows source timestamps before saving; events within the same Windows tick retain delivery order. Playback preserves the initial and final pauses in current `.loop` files, subject to OS scheduling and input restrictions. For best results, record using the shortcut while focused on the target window. Keep the display arrangement, pointer settings, application layout and camera sensitivity unchanged.

Playback is not guaranteed to work identically in cursor-locked, elevated or protected applications. Multi-monitor/high-DPI behavior and physical stop latency have not been fully validated. Test in a harmless target window first.

Recording requires explicit activation. Native input listeners are prepared while MacroTask is open, but ordinary idle events are discarded without building a recording. MacroTask does not upload input, and recordings remain in memory until saved. Saved macros are unencrypted and can contain sensitive keystrokes, so never record passwords or share private recordings. Use automation only where permitted by the target application.
