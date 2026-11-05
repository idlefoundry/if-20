# Private listening page

The owner's standing preference is a Tailscale URL for every listening preview.
The stable page is https://[tailnet-host-redacted]:8443/ .

`index.html` is the source. Run `scripts/publish-listening.sh` from any checkout
on omarchy to stage this project's page and audio under
`~/.local/share/ms20-listening`. The script needs Python 3 and ffmpeg; it never
starts ngspice or alters the reference files. It generates a browser-compatible
48 kHz, 16-bit mono listening derivative with its peak raised to about -3 dBFS.
The original 96 kHz float raw and listening files, source metadata, gain and
browser-copy hashes remain available in the served diagnostic directory.

Tailscale Serve is configured in background mode on HTTPS port 8443 for that
static directory. The exact initial setup was:

```sh
sudo tailscale serve --bg --https=8443 /home/idlewile/.local/share/ms20-listening
```

Do not reset Serve or change the existing port 443 service. Port 8443 has no
Funnel permission; it is private to the tailnet. Keep future previews on this
page, with clear status labels, browser playback and raw downloads.

Before sharing the URL, fetch the page and its actual audio from oma-laptop or
another tailnet machine. Check the returned WAV format and served SHA-256
against `diagnostic/playback.json`. The page and 144558-byte browser WAV were
verified from oma-laptop on 2026-11-05 with HTTP 200 and a matching hash.
