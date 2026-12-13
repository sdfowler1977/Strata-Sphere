# Strata-Sphere for Android

[Download the signed APK](https://github.com/sdfowler1977/Strata-Sphere/releases/latest/download/Strata-Sphere.apk) · [Windows and Linux companions](https://github.com/sdfowler1977/Strata-Sphere/releases/latest) · [Watch the one-minute tour](https://github.com/sdfowler1977/Strata-Sphere/releases/latest/download/Strata-Sphere.mp4)

Strata-Sphere is an independent companion for [Strata](https://github.com/Niko1221/Strata). Pick where you want the work to happen.

**Public testing build.** Desktop control needs Strata Desktop and one matching companion. For phone-only use, install just the APK. Check the [release notes and checksums](https://github.com/sdfowler1977/Strata-Sphere/releases/latest) before installing. Windows executables are unsigned.

Watch [pairing and remote chat](https://github.com/sdfowler1977/Strata-Sphere/releases/latest/download/Strata-Sphere-Remote.mp4) or [AICore setup](https://github.com/sdfowler1977/Strata-Sphere/releases/latest/download/Strata-Sphere-AICore.mp4). Keep private links and API keys out of screenshots and issue reports.

| What you want | Where to start | What you need |
| --- | --- | --- |
| Follow a desktop task or reply to an approval | ☰ → Remote | Strata and its companion on your computer |
| Chat with a shared model | ☰ → Remote → Connect directly | A reachable model endpoint |
| Run Gemini Nano on Android | ☰ → Phone & API chat | A supported device with AICore available |
| Chat with your provider | Phone & API chat → model selector → Add a new LLM → Configure | Your API details |
| Handle a website check | ☰ → Web & browser → Automatic CAPTCHA handling | Your usual browser |

In Phone & API chat, automatic handling is on by default. Searches try an available alternate source first. If a site still needs a human check, choose **Open in browser**, complete the check, and return to the app. It retries once. Some websites limit verification to that browser. Choose **Continue without this source** to let the agent work with other evidence. Remote Strata sessions use the server's own web tools.

## Install the APK

Download **Strata-Sphere.apk** from the project's release. This signed package contains 64-bit ARM and x86 Android libraries. Its declared minimum is Android 8. Gemini Nano has narrower device support. Verify the package hash before opening the APK and follow Android’s prompts. Keep Android security scanning on. If you allow your file manager to install apps, you can turn that setting back off afterward. For future updates, open **☰ → Updates**.

## Set up Gemini Nano

1. Choose **☰ → Phone & API chat**. Tap the model selector just above the message box. If you have already saved the on-device model, select it.
2. Otherwise choose **Add a new LLM → Built-in → AICore / Gemini Nano**. Keep the default agent or pick a profile. Choose how this model may be used.
3. Scroll down to **Check AICore availability**. When the runtime shows **AVAILABLE**, tap **Save** and select the connection. No pairing or API key is necessary.
4. Ask “Translate Good morning into Italian. Only the phrase.” Our demo phone answered “Buongiorno.”

If Android is downloading the model, let it finish. If the model stays unavailable, check system updates and [Google’s device support](https://developers.google.com/ml-kit/genai/prompt/android). You can still use a desktop or API independently.

## Add a provider or attach a file

Under **Configure**, pick OpenAI Chat / Responses, Local server / Ollama, Anthropic Messages or Gemini. Select a profile and scroll down to enter the provider URL, exact model ID and key if required. Tap **Save**. A phone’s localhost points to the phone itself. For a computer on your network, use its reachable address. Prefer HTTPS for remote providers.

Use **+ → Attach image or file** with a model that supports that content. A remote provider may receive your prompt and attachments and charge for requests. Check the target before sending.

## Connect a computer

1. Install the signed Strata-Sphere APK on Android. Choose a computer on the same private LAN or sign both devices into Tailscale. Keep the host awake.
2. Install Strata Desktop from [its publisher](https://github.com/Niko1221/Strata/releases). On Windows, run **Strata-Sphere-Companion-x64.exe** for an Intel or AMD PC, or **Strata-Sphere-Companion-arm64.exe** for Windows on Arm. Alternatively use the portable Windows or Linux file matching your processor. Keep the companion open. The Windows packages are unsigned. Verify the source and compare the file hash with SHA256SUMS.txt before opening one.
3. If using a portable companion instead, start the Strata desktop first. On Linux mark your matching binary executable. Run the binary without arguments for interactive setup. Choose the private network interface. The companion tries the packaged desktop port 47831 and then the development port 8791. The engine's inference port is separate.
4. On the phone open **☰ → Remote**. Tap **Pair** beside the computer, or scroll to **Pair a computer**. In the Windows companion window type **pair** and press Enter. In the portable companion type **pair** at its startup prompt. Copy the entire private link for your route, paste it in **Private connection code** and tap **Verify & save**. Choose the Tailscale link to connect away from home. A discovered name alone does not establish a trusted connection.
5. Open **☰ → Strata models**. Choose **Use in chat** on a running model or use **API models** for a saved provider. **Chat** is for direct conversation. Agent modes follow the selected desktop harness.
6. **☰ → GPUs & loading** reads the host hardware and available settings. A prepared model has **Configure load** for card roles, resource profile, vision and layer splits. **Expert settings** saves changes on the desktop. Many changes take effect only the next time the model loads. An independent inference service keeps control of its own running model.
7. **Download models** shows the host catalog. Review the quant, disk and memory estimates before choosing **Download** or **Download & load**. Strata can unload active models when it begins an installation.
8. Tap the speed in chat to see host analytics. The latest completed request is labeled separately from live output. Missing prompt speed or first-token timing means the host did not supply a value.

## First connection test

After pairing, choose a host with an existing model. Under **Strata models → Running engine**, tap **Use in chat**. Ask “Name the largest planet in one word.” Check for Jupiter and tap the speed in chat to see the host's latest report.

If you see **No verified reply**, confirm the computer is awake and the companion is running. Check whether the link is for your current LAN or Tailscale route. A discovered name alone does not confirm pairing. Use the current full private link. If you use the portable companion, enter **pair** when prompted during startup or use the second terminal command below. Switch hosts with **☰ → Remote → Open**.

Android permissions include optional capabilities for broad file access, installed apps, usage, installation, microphone, calendar, notifications and foreground services. Declaring a permission does not grant it automatically. Review each request for the feature you intend to use.

For desktop work, open **Workspace** and select the intended workspace on that host. Start a task in an agent mode or open an available conversation. Follow its output and send additional instructions. Check which computer and action each question or approval concerns. If you reconnect after an interruption, check the task before repeating an action.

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

Desktop controls include selecting workspaces, following and steering live turns, answering questions, handling approvals, listing and running saved schedules, MCP connections, model jobs and settings reported by Strata.

## Tune a model

Install the updated companion on the Strata computer and the matching APK on Android. Open **☰ → Strata models → Tune model** on a prepared quant. This uses the desktop's native tuner. A standalone inference endpoint provides chat only.

- Pick the resource profile and vision setting for the load you intend to use. Choose **Quick** or **Thorough**, then **Chat** or **Coding**. Small answer differences are optional.
- **Start tuning** runs a benchmark on the computer. Strata unloads running models during a benchmark. Finish active requests first. The phone shows progress, measurements, results and a stop button.
- Reopen **Tune model** for the same quant to recheck, switch, rename, turn off or undo saved presets. Reload the model to use the result. **Expert settings** edits individual settings. **GPUs & loading** configures card placement and layer splits.

## Folders and conversations

**Workspace → Choose on computer** opens Strata’s native folder picker on the desktop. If you are away from the computer, enter an absolute path on that host instead. **Strata models → Models folder** shows the storage plan before you select an action. Starting empty sets aside existing model configurations. Changing storage can stop running models.

**History** fetches saved desktop messages. Use **Older messages** and **Newer messages** for long conversations. When you send through the paired companion, completed phone turns are saved to Strata’s chat store. The companion checks for conflicting edits and reports sync problems. Original desktop message metadata is preserved when appending. The phone displays the message text and live activity. Rich desktop artifacts and tool cards may render differently. Previously truncated messages can only be recovered if the desktop still has them.

## Independent Android updates

Install this signed APK once over your earlier copy. Open **☰ → Updates** to turn automatic updates on or choose **Check now**. Automatic checks are off by default. When enabled, the app checks on launch, downloads a newer APK in the background and opens Android's installer on the next launch. Follow Android's installation prompt if requested.

The update source is this project's public GitHub release. Strata-Sphere checks the asset digest, Android package, signing identity and build code. RLLM, the desktop companion, Strata Desktop and the inference engine have separate releases. Changing any of those does not update this APK.

## Building

The controller uses Rust and Android platform bindings. The phone integration uses the RLLM Android core, original widgets, assets and AI Core libraries. There is no WebView. For this build the matching RLLM source revision was `f63025d4a5fb2213d2f673e23abeb67208473c8e`.

- Run `cargo test --offline` and `cargo build --release --offline`.
- On Windows ARM64, use PowerShell 7.4+, Visual Studio and the Windows MSVC and Linux musl targets for both architectures. Run `./scripts/build-desktop.ps1` and `./scripts/test-jni.ps1`.
- For full Windows setup, run `./scripts/build-windows-setup.ps1 -StrataInstaller <path>` with the pinned [upstream Windows x64 installer](https://github.com/Niko1221/Strata/releases/tag/v0.2.30). The script checks the upstream checksum and verifies extracted payloads for both x64 and ARM64. It builds a companion-only installer and a full setup for each. The full ARM64 setup bundles the x64 desktop for Windows on Arm with x64 emulation.
- For Android use JDK 17, API 35, NDK r28c, platform build tools and the ARM64 and x86-64 Android Rust targets. Run `./scripts/build-android.ps1 -Source <RLLM-root> -Stage <matching-RLLM-Android-build>`. The staging directory must supply the AI Core manifest, libraries, resource archives, packaged assets and both compiled libclient.so files. The script checks the pinned source revision and both library digests. Update these pins explicitly when reviewing a shared-core change. Preserve the independent signing key in `%LOCALAPPDATA%\Strata-Sphere-Signing` for upgrades. The password file uses Windows current-user DPAPI.
- Build outputs go to `dist`. The app name stays Strata-Sphere. Android uses an internal build code for upgrades.
