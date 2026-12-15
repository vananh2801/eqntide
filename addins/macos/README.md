# Office integrations on macOS

The [standard installation](../../README.md#macos) sets up both Office suites and the per-user login bridge. Quit Office and WPS before making changes. For a per-user installation, replace `/Applications` with `~/Applications`.

```bash
scripts="/Applications/EqnTide.app/Contents/Resources/scripts"
bash "$scripts/install-addin.sh" --office   # Word and PowerPoint only
bash "$scripts/install-addin.sh" --wps      # WPS Writer and Presentation only
```

These individual options leave the login bridge unchanged. Run EqnTide or use `bash "$scripts/install-bridge-service.sh"` to start it at login. Updates refresh only installed integrations.

**First launch.** Compare the archive's SHA-256 with the checksum on the official release page. If macOS cannot verify the developer, try opening the app once, then use **System Settings → Privacy & Security → Open Anyway** only if you trust the download. The installer also checks that `eqntide-cli` can run before registering it at login. If macOS blocks the CLI, review the same prompt for that executable and rerun setup. Stop if macOS reports malware or a damaged download. See [Apple's guidance](https://support.apple.com/en-us/102445).

Run `bash "$scripts/install-addin.sh" --uninstall` to remove both suites and the login bridge. Add `--office` or `--wps` to remove just that suite.

**Microsoft Office for Mac is experimental.** The installer uses the default Office startup folders under `~/Library/Group Containers/UBF8T346G9.Office/User Content.localized/Startup.localized/` and installs an AppleScriptTask handler and Python helper under each host's `~/Library/Application Scripts/` directory. If the tab is missing, check the configured Word Startup folder or load `PowerPoint/EqnTide.ppam` through **Tools → PowerPoint Add-ins**. Follow your organization's macro policy. The installer and Office buttons locate Python 3.9+ at runtime, checking Homebrew and python.org before the system interpreter.

- **Word** supports insertion, editing and toggling in editable main text with Track Changes off. Double-click an inline EMF with embedded MathType equation data or a supported MathType OLE object to open it in EqnTide Desktop. Double-clicking native math stays in Word. Use **Edit Equation** to open native math in EqnTide or if Word does not deliver the double-click. Select one delimited LaTeX expression to convert it to native math.
- **PowerPoint** inserts an editable PNG at slide center. Select the entire EqnTide picture to edit it or toggle it to LaTeX. To convert back, select a standalone text box containing one delimited expression. Grouped, rotated, linked, and animated objects are outside this workflow.
- **Verification** should use a disposable document and slide. In each app, toggle `$x+\$5$` to an equation and back, then check that the dollar sign stays escaped. Insert and edit a fraction, cancel an edit, toggle it to LaTeX and back, then reopen the saved file and edit again. Office host behavior needs verification on a real Mac.
