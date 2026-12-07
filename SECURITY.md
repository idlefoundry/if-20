# Security

The IF-20 is an audio plug-in and desktop application: it runs inside your host (or on its
own), reads and writes its presets library, its `settings.toml` and, in the desktop
application, its session folder, and reads the skin packs in its skins folder. It never
connects to the internet, and it never downloads or runs anything.

Skin packs, preset files and a host's saved state are treated as untrusted input: a skin pack
is checked by `plugin-kit-skin-pack` (no link followed, no path outside the pack, nothing
executable, every file within its size limits) before anything in it is used, and a preset or
state that does not parse is skipped rather than half loaded.

If you find a security problem (for example a preset file, skin pack or host's saved state
that makes it crash, read or write outside its folders, or run anything), please report it
privately through GitHub's **Security › Report a vulnerability** on this repository
(<https://github.com/idlefoundry/if-20/security/advisories/new>) rather than in a public
issue. Fixes go into the latest release.
