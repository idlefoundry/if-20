# Security

The IF-20 is an audio plug-in and desktop application: it runs inside your host (or on its
own), reads and writes its presets library, its `settings.toml` and, in the desktop
application, its session folder, and reads the skin packs in its skins folder. It never
downloads or runs code, and it connects to nothing unless you ask it to, in these three ways:

- **The update check** (SETTINGS > UPDATES, only when you press it). It runs the system's own
  `curl` to ask GitHub's API for this repository's latest release
  (`https://api.github.com/repos/idlefoundry/if-20/releases/latest`); nothing is sent but that
  request, with `IF-20/<version>` as its user agent. Nothing is checked unasked. A newer
  release's DOWNLOAD opens its installer's page in your browser, for you to run yourself; the
  IF-20 never downloads or installs it.
- **Agents** (the desktop application only; SETTINGS > AGENTS, off by default, kept in
  `settings.toml` as `[agents] allow = true`). Once allowed, the application listens on a
  private local socket (a 0600 socket in a 0700 folder on Unix; an AF_UNIX socket in the
  user's temporary folder on Windows), never on a network port. The `if20-mcp` bridge, which an MCP
  client starts, forwards the client's requests to it, and they move the parameters as the
  mouse would. A plug-in in a host never listens.
- **COPY SOUND and PASTE SOUND** run the system's clipboard tool to write or read the sound as
  text: `pbcopy` and `pbpaste` on macOS, `clip` and PowerShell's `Get-Clipboard` on Windows,
  and `wl-copy` and `wl-paste`, `xclip` or `xsel` on Linux. Only when you click them.

Skin packs, preset files, pasted sounds, agents' requests and a host's saved state are treated
as untrusted input. A pasted sound is refused whole unless every part of it is the IF-20's (no
unknown setting, no cable between jacks that do not exist), and an agent's request is checked
against what the tool takes before anything moves. A skin pack is checked by
`plugin-kit-skin-pack` (no link followed, no path outside the pack, nothing executable, every
file within its size limits) before anything in it is used, and a preset or state that does not
parse is skipped rather than half loaded.

If you find a security problem (for example a preset file, pasted sound, skin pack, agent's
request or host's saved state that makes it crash, read or write outside its folders, or run
anything), please report it privately through GitHub's **Security › Report a vulnerability**
on this repository (<https://github.com/idlefoundry/if-20/security/advisories/new>) rather
than in a public issue. Fixes go into the latest release.
