$ProgressPreference = "SilentlyContinue"
hostname
$b = "https://[tailnet-host-redacted]:8443/"
$files = @("rt-filter-hi-mode.html", "index.html", "rt-filter-hi-mode/record.json")
foreach ($c in @("lp7-peak7", "eg2-sweep", "lp6-peak10")) { foreach ($l in @("ngspice", "higher", "hi")) { $files += "rt-filter-hi-mode/$c-$l.wav" } }
foreach ($c in @("switch-peak7", "switch-peak10")) { foreach ($l in @("ngspice", "hi", "twice", "four")) { $files += "rt-filter-hi-mode/$c-$l.wav" } }
foreach ($f in $files) {
  $p = Join-Path $env:TEMP ("v-" + [IO.Path]::GetFileName($f))
  $r = Invoke-WebRequest -UseBasicParsing -Uri ($b + $f) -OutFile $p -PassThru
  $h = (Get-FileHash -Algorithm SHA256 $p).Hash.ToLower()
  $bytes = [IO.File]::ReadAllBytes($p)
  $hd = [Text.Encoding]::ASCII.GetString($bytes[0..3]) + "/" + [Text.Encoding]::ASCII.GetString($bytes[8..11])
  "{0} {1} {2} {3} {4}" -f $f, $r.StatusCode, $bytes.Length, $h, $hd
}
