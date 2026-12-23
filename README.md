# WaveDesk Recorder

A small, local, native Windows voice recorder written in Rust. WaveDesk combines quick startup, real audio visualization and a familiar three-pane recorder interface without a web runtime.

## Features

- Local WAV recording (16-bit PCM) using a selected or default Windows input device.
- Recent recordings list and in-app WAV and AAC-in-M4A playback, pause, seek and restart.
- Fixed-position, live spectrum bars during recording; full-file waveform with synchronized playback cursor.
- Space: stop and save while recording, otherwise toggle playback of the selected recording. Repeat key events are ignored.
- Dark native UI, smooth list hover, thin proportional scroll thumb, wheel, drag and keyboard navigation.
- No accounts, analytics, cloud services or runtime Internet connection.

Current UI control labels are Simplified Chinese; the application name and documentation are English.

## Requirements and installation

Windows 10 or 11, x64, a Windows-compatible recording/output device. Download a trusted release or build from source. Extract the executable into a writable folder and run it. The app does not require administrator rights or an installer.

New recordings are saved under the **Recordings** folder alongside the executable. Existing compatible recordings in the standard Documents recording folders can be listed and played without rewriting them. Keep the executable and its Recordings folder together when moving it. This is a separate application, not a patch or replacement of Microsoft system files.

### Build from source

1. Install Rust using the stable x86_64-pc-windows-msvc toolchain.
2. Install Visual Studio Build Tools with Desktop development with C++ and the Windows SDK.
3. Open a Visual Studio Developer PowerShell or x64 Native Tools Command Prompt, and run:

```powershell
cargo build --release --locked
cargo test --release --locked
```

The executable is created at `target\release\wavedesk-recorder.exe`. For portable use, copy it to a writable directory as `WaveDeskRecorder.exe`. The Windows SDK resource compiler embeds the original project icon and app metadata. The program uses Windows system APIs and Rust crates; it intentionally targets MSVC on Windows.

### Regression tests

With Python 3 available for screenshot pixel checks, run this from the developer shell:

```powershell
.\run-regressions.ps1
```

Use `-SilentOutput` to additionally exercise the actual Windows output device using only zero-valued PCM samples, without changing system volume or playing audible audio. Tests generate synthetic WAV recordings, use the included synthetic AAC fixture, and launch offscreen native UI windows. They do not capture the physical microphone or read personal recording folders. With dependencies already cached, use `-Offline`.

The regression suite checks recording data integrity, waveform timing, silence, file decode, seek, pause, EOF restart, global Space handling, empty list behavior, hover and scrollbar behavior. Output artifacts are written to a new temporary folder.

### Known limitations

- Audio playback currently supports PCM WAV and AAC in an M4A container. Other formats are not guaranteed.
- Files are local and decoded into memory for playback. Very long files may consume more memory.
- The timeline estimates audible position using the output callback's playback timestamp; hardware buffering can vary.
- No cloud sync, editing, transcript, automatic microphone capture, or loop playback.

## License

The original application code and icon are MIT-licensed. See [LICENSE](LICENSE). Third-party dependencies retain their own licenses; see [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) and the accompanying license texts. The project does not contain Microsoft app source, private assets, or personal recordings.
