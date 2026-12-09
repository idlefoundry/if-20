"""A self-contained A/B/C listening page: MP3s at 256 kbps under `./audio/` (relative URLs only),
one card per clip with its tracks switchable in place at the same playback position, an iOS
Safari audio unlock on the first gesture, and the scorecard's figures beside each clip.

    from listen_page import build
    build(out_dir, title, intro_html, clips)

`clips`: a list of `{"title", "subtitle", "notes", "tracks": [{"label", "key", "samples"}]}`, the
samples float arrays at 48 kHz. Each clip's tracks share one gain (the loudest track's peak at
-1 dBFS), so level differences between models stay audible.
"""

from __future__ import annotations

import html
import json
import re
import subprocess
import tempfile
from pathlib import Path

import numpy as np

SR = 48000


def _slug(s: str) -> str:
    return re.sub(r"[^a-z0-9]+", "-", s.lower()).strip("-")


def _mp3(x: np.ndarray, path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    pcm = np.clip(x, -1.0, 1.0)
    pcm16 = (pcm * 32767.0).astype("<i2")
    with tempfile.NamedTemporaryFile(suffix=".raw") as f:
        f.write(pcm16.tobytes())
        f.flush()
        subprocess.run(
            ["ffmpeg", "-loglevel", "error", "-y", "-f", "s16le", "-ar", str(SR), "-ac", "1", "-i", f.name,
             "-codec:a", "libmp3lame", "-b:a", "256k", str(path)],
            check=True,
        )


def build(out_dir, title: str, intro_html: str, clips: list) -> Path:
    out = Path(out_dir)
    (out / "audio").mkdir(parents=True, exist_ok=True)
    cards = []
    for ci, c in enumerate(clips):
        peak = max(float(np.max(np.abs(t["samples"]))) for t in c["tracks"]) + 1e-12
        g = 10 ** (-1 / 20) / peak
        srcs = []
        for t in c["tracks"]:
            name = f"audio/{ci + 1:02d}-{_slug(c['title'])}-{t['key']}.mp3"
            x = np.concatenate([np.zeros(int(0.03 * SR)), g * np.asarray(t["samples"], dtype=np.float64), np.zeros(int(0.15 * SR))])
            _mp3(x, out / name)
            srcs.append({"label": t["label"], "key": t["key"], "src": "./" + name})
        cards.append({"title": c["title"], "subtitle": c.get("subtitle", ""), "notes": c.get("notes", ""), "tracks": srcs})
    page = TEMPLATE.replace("__TITLE__", html.escape(title)).replace("__INTRO__", intro_html).replace(
        "__DATA__", json.dumps(cards).replace("</", "<\\/"))
    (out / "index.html").write_text(page)
    return out / "index.html"


TEMPLATE = r"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>__TITLE__</title>
<style>
:root { --bg:#f6f5f1; --card:#ffffff; --ink:#1d1d1b; --muted:#5f5e58; --line:#e2e0d8; --accent:#b6421c; --on:#1d1d1b; --onink:#fff; }
@media (prefers-color-scheme: dark) { :root { --bg:#141412; --card:#1e1e1b; --ink:#ecebe6; --muted:#a3a198; --line:#34332e; --accent:#ef7a4d; --on:#ecebe6; --onink:#141412; } }
* { box-sizing:border-box; }
body { margin:0; background:var(--bg); color:var(--ink); font:16px/1.5 system-ui,-apple-system,"Segoe UI",sans-serif; }
main { max-width:860px; margin:0 auto; padding:28px 16px 64px; }
h1 { font-size:1.6rem; margin:0 0 6px; letter-spacing:-0.01em; }
.intro { color:var(--muted); margin-bottom:20px; }
.intro table { border-collapse:collapse; font-size:0.85rem; margin:10px 0; width:100%; display:block; overflow-x:auto; }
.intro th, .intro td { border-bottom:1px solid var(--line); padding:4px 8px; text-align:right; white-space:nowrap; }
.intro th:first-child, .intro td:first-child { text-align:left; }
.card { background:var(--card); border:1px solid var(--line); border-radius:12px; padding:16px; margin:14px 0; }
.card h2 { font-size:1.05rem; margin:0; }
.sub { color:var(--muted); font-size:0.88rem; margin:2px 0 10px; }
.row { display:flex; flex-wrap:wrap; gap:8px; align-items:center; }
button { font:inherit; font-size:0.92rem; border:1px solid var(--line); background:transparent; color:var(--ink); border-radius:999px; padding:7px 14px; cursor:pointer; min-height:40px; }
button.on { background:var(--on); color:var(--onink); border-color:var(--on); }
button.play { border-color:var(--accent); color:var(--accent); font-weight:600; }
.notes { color:var(--muted); font-size:0.85rem; margin-top:10px; }
.hint { font-size:0.85rem; color:var(--muted); }
</style>
</head>
<body>
<main>
<h1>__TITLE__</h1>
<div class="intro">__INTRO__</div>
<p class="hint">Pick a version, press play, and switch versions while it plays: playback continues at the same point. Each clip's versions share one gain.</p>
<div id="cards"></div>
</main>
<script>
const CARDS = __DATA__;
let unlocked = false;
function unlock() {
  if (unlocked) return;
  unlocked = true;
  try {
    const Ctx = window.AudioContext || window.webkitAudioContext;
    if (Ctx) { const ctx = new Ctx(); const b = ctx.createBuffer(1, 1, 22050); const s = ctx.createBufferSource(); s.buffer = b; s.connect(ctx.destination); if (s.start) s.start(0); if (ctx.resume) ctx.resume(); }
  } catch (e) {}
  document.querySelectorAll("audio").forEach(a => { try { a.load(); } catch (e) {} });
}
["touchstart", "touchend", "mousedown", "keydown"].forEach(ev => document.addEventListener(ev, unlock, { once: true, passive: true }));
let current = null;
function stopAll(except) {
  document.querySelectorAll("audio").forEach(a => { if (a !== except) { a.pause(); } });
  document.querySelectorAll("button.play").forEach(b => b.textContent = "Play");
}
const root = document.getElementById("cards");
CARDS.forEach((c, ci) => {
  const card = document.createElement("section"); card.className = "card";
  const h = document.createElement("h2"); h.textContent = c.title; card.appendChild(h);
  if (c.subtitle) { const s = document.createElement("div"); s.className = "sub"; s.textContent = c.subtitle; card.appendChild(s); }
  const row = document.createElement("div"); row.className = "row"; card.appendChild(row);
  const play = document.createElement("button"); play.className = "play"; play.textContent = "Play"; row.appendChild(play);
  const audios = c.tracks.map(t => { const a = new Audio(); a.preload = "auto"; a.src = t.src; a.setAttribute("playsinline", ""); card.appendChild(a); return a; });
  let sel = 0;
  const btns = c.tracks.map((t, ti) => {
    const b = document.createElement("button"); b.textContent = t.label; if (ti === 0) b.className = "on";
    b.addEventListener("click", () => {
      unlock();
      const was = audios[sel]; const playing = !was.paused; const pos = was.currentTime;
      sel = ti; btns.forEach((x, xi) => x.className = xi === ti ? "on" : "");
      if (playing) { was.pause(); const a = audios[sel]; try { a.currentTime = pos; } catch (e) {} stopAll(a); a.play(); play.textContent = "Stop"; current = a; }
    });
    row.appendChild(b); return b;
  });
  audios.forEach(a => a.addEventListener("ended", () => { play.textContent = "Play"; }));
  play.addEventListener("click", () => {
    unlock();
    const a = audios[sel];
    if (!a.paused) { a.pause(); a.currentTime = 0; play.textContent = "Play"; return; }
    stopAll(a); a.currentTime = 0; const p = a.play(); if (p && p.catch) p.catch(() => {}); play.textContent = "Stop"; current = a;
  });
  if (c.notes) { const n = document.createElement("div"); n.className = "notes"; n.innerHTML = c.notes; card.appendChild(n); }
  root.appendChild(card);
});
</script>
</body>
</html>
"""
