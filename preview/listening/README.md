# Private listening page

The owner's standing preference is a private HTTPS URL on the local network for
every listening preview. The stable page is https://[local-host]:8443/ .

`index.html` is the source. Run `scripts/publish-listening.sh` from any checkout
on the Linux workstation to stage this project's page and audio under
`~/.local/share/ms20-listening`. The script needs Python 3 and ffmpeg; it never
starts ngspice or alters the reference files. It generates a browser-compatible
48 kHz, 16-bit mono listening derivative with its peak raised to about -3 dBFS.
The original 96 kHz float raw and listening files, source metadata, gain and
browser-copy hashes remain available in the served diagnostic directory.

A private HTTPS static file server runs in background mode on port 8443 for that
static directory (`~/.local/share/ms20-listening`), leaving the existing port 443
service intact. Port 8443 is private to the local network. Keep future previews
on this page, with clear status labels, browser playback and raw downloads.

Before sharing the URL, fetch the page and its actual audio from a second machine
on the local network. Check the returned WAV format and served SHA-256
against `diagnostic/playback.json`. The page and 144558-byte browser WAV were
verified from a second machine on 2026-11-05 with HTTP 200 and a matching hash.
