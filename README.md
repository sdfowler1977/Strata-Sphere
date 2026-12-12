# Strata-Sphere

Use a phone to control a computer running [Strata](https://github.com/Niko1221/Strata). A paired computer owns its model library, GPU settings, tools and tasks. Phone & API chat uses the RLLM phone runtime for local Gemini Nano and separate phone connections.

## Connect a computer

1. Install the signed Strata-Sphere APK on Android. Choose a computer on the same private LAN or sign both devices into Tailscale. Keep the host awake.
2. On Windows x64 run **Strata-Sphere-Setup-x64.exe**. It installs the upstream desktop for your account if missing. If Strata already runs, the smaller **Strata-Sphere-Companion-x64.exe** installs just the remote controls. Keep the companion console open. The Windows packages are unsigned. Verify the package against the supplied SHA256SUMS.txt before opening it.
3. If using a portable companion instead, start the Strata desktop first. On Linux mark your matching binary executable. Run the binary without arguments for interactive setup. Choose the private network interface. The companion tries the packaged desktop port 47831 and then the development port 8791. The engine's inference port is separate.
4. On the phone open **☰ → Remote**. Choose your computer. In the computer's companion window type `pair` or use the separate terminal command below. Transfer the complete private link to the phone, then tap **Verify & save**. If you travel, use the Tailscale link first. A discovered computer still needs first-time verification.
5. Open **☰ → Strata models**. Choose **Use in chat** on a running model or use **API models** for a saved provider. **Chat** is for direct conversation. Agent modes follow the selected desktop harness.
6. **☰ → GPUs & loading** reads the host hardware and available settings. A prepared model has **Configure load** for card roles, resource profile, vision and layer splits. **Expert settings** saves changes on the desktop. Many changes take effect only the next time the model loads. An independent inference service keeps control of its own running model.
7. **Download models** shows the host catalog. Review the quant, disk and memory estimates before choosing **Download** or **Download & load**. Strata can unload active models when it begins an installation.
8. Tap the speed in chat to see host analytics. The latest completed request is labeled separately from live output. Missing prompt speed or first-token timing means the host did not supply a value.

## Model sharing

Under **App settings → Model sharing** you can inspect or change the desktop’s own API sharing, pause API traffic or set a serving key. Changing a key affects existing clients. Sharing is separate from the paired companion. If enabled, Strata uses its actual shared address and port. On an untrusted network, avoid exposing an unauthenticated HTTP model server.

To use another computer's model from the selected desktop, open **Strata APIs → Add API**, select OpenAI Chat, and enter the reachable base URL ending in `/v1`. Add its key if required, tap **Find models**, then save the desired model. To connect straight from Android, choose **Remote → Connect directly**. A shared inference endpoint supports chat. Desktop administration needs a paired companion.

## Phone features and approvals

Remote control of the desktop and on-device chat do not require Android USB or wireless debugging. For on-device chat open **☰ → Phone & API chat**, tap the model selector, then **Add a new LLM → Built-in → AICore / Gemini Nano**. Availability depends on the phone and its system components.

Allow each Android permission for the feature you choose. Microphone is for voice, calendar is for events, and file selection can ask for access to a document or folder. To let the app interact with other apps on a Samsung phone, look under **Settings → Accessibility → Installed apps → Strata-Sphere**. Review the service description before turning it on. If Android restricts a trusted sideloaded installation, open **Settings → Apps → Strata-Sphere → ⋮ → Allow restricted settings** if available, then return to Accessibility. This permission can expose screen content and let the service act on your behalf.

Only enable Developer options for a task that needs Android debugging. On Samsung, in **Settings → About phone → Software information**, tap **Build number** seven times. For USB, enable **USB debugging**, connect the trusted computer and verify the displayed computer fingerprint. For wireless debugging, join Wi-Fi and use **Developer options → Wireless debugging → Pair device with pairing code**. Android debugging approval and Strata-Sphere computer pairing are separate. Turn debugging off when finished. Keep passwords, pairing secrets and private notifications out of recordings.

See [Android restricted settings](https://support.google.com/android/answer/12623953?hl=en), [Android debugging](https://developer.android.com/tools/adb) and [Gemini Nano](https://developer.android.com/ai/gemini-nano).

## Connection details

The first pairing code grants access to the companion, including whatever agent modes Strata permits. Keep it private. The companion binds to selected private IPv4 addresses. LAN announcements and same-account Android Tailscale notifications contain a host name, a port and a key-derived identifier. Allow TCP 38472 for connections and UDP 38473 for discovery on the intended private network. Manual links work without discovery. Never forward the ports to the public internet.

Run these commands in separate terminals, substituting your actual private addresses.

```powershell
.\Strata-Sphere-windows-x64.exe probe
.\Strata-Sphere-windows-x64.exe serve 192.168.1.20:38472,100.75.10.20:38472 47831
.\Strata-Sphere-windows-x64.exe pair 100.75.10.20:38472
```

Android Keystore protects saved links. Each request uses a fresh challenge with AES-256-GCM framing. The client can switch verified routes before sending the request. If a reply is interrupted, inspect the task or model list before repeating the operation. The protocol has not had an independent security review.

The companion stores keys in `%LOCALAPPDATA%\.strata-sphere` on Windows or `~/.strata-sphere` on Linux. Removing a phone link forgets it on that phone. To revoke all pairs, stop all companion processes, move `peer.key` out of the directory, then restart and pair again. Protect `history.key` separately. The companion keeps encrypted recent phone conversations, restores up to 32 sessions at startup and leaves native desktop transcripts under Strata’s control. Stopping the companion disconnects remote access. Stop active tasks separately.

## Current scope

Desktop controls include selecting workspaces, following and steering live turns, answering questions, handling approvals, listing and running saved schedules, MCP connections, model jobs and settings reported by Strata. The app does not yet mirror every desktop feature. Native folder pickers, advanced engine tuning and complete desktop transcript synchronization remain incomplete. The phone runtime’s RLLM self-updater is disconnected because the APK has a separate signing identity. Update this build manually.

## Building

The controller uses Rust and Android platform bindings. The phone integration uses the RLLM Android core, original widgets, assets and AI Core libraries. There is no WebView. For this build the matching RLLM source revision was `0b1bb9b09c3ac268ce86826b558bdf85f5713593`.

- Run `cargo test --offline` and `cargo build --release --offline`.
- On Windows ARM64, use PowerShell 7.4+, Visual Studio and the Windows MSVC and Linux musl targets for both architectures. Run `./scripts/build-desktop.ps1` and `./scripts/test-jni.ps1`.
- For full Windows setup, run `./scripts/build-windows-setup.ps1 -StrataInstaller <path>` with the pinned [upstream Windows x64 installer](https://github.com/Niko1221/Strata/releases/tag/v0.2.29). The script verifies its checksum and both packages after extraction.
- For Android use JDK 17, API 35, NDK r28c, platform build tools and the ARM64 and x86-64 Android Rust targets. Run `./scripts/build-android.ps1 -Source <RLLM-root> -Stage <matching-RLLM-Android-build>`. The staging directory must supply the AI Core manifest, libraries, resource archives, packaged assets and both compiled libclient.so files. Preserve the independent signing key in `%LOCALAPPDATA%\Strata-Sphere-Signing` for upgrades. The password file uses Windows current-user DPAPI.
- Build outputs go to `dist`. The app name stays Strata-Sphere. Android uses an internal build code for upgrades.
