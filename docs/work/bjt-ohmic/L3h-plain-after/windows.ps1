param([Parameter(Mandatory=$true)][string]$Run, [int]$ExistingPid = 0, [switch]$KitOwnsLocks)
$ErrorActionPreference = 'Stop'
Set-Location $Run
# Same Windows file locks as plugin-kit-spice, plus a process CPU limit.
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Limits {
 [StructLayout(LayoutKind.Sequential)] public struct Basic {
  public long PerProcessUserTimeLimit, PerJobUserTimeLimit;
  public uint LimitFlags;
  public UIntPtr MinimumWorkingSetSize, MaximumWorkingSetSize;
  public uint ActiveProcessLimit;
  public UIntPtr Affinity;
  public uint PriorityClass, SchedulingClass;
 }
 [StructLayout(LayoutKind.Sequential)] public struct IO {
  public ulong ReadOperationCount, WriteOperationCount, OtherOperationCount;
  public ulong ReadTransferCount, WriteTransferCount, OtherTransferCount;
 }
 [StructLayout(LayoutKind.Sequential)] public struct Extended {
  public Basic BasicLimitInformation; public IO IoInfo;
  public UIntPtr ProcessMemoryLimit, JobMemoryLimit, PeakProcessMemoryUsed, PeakJobMemoryUsed;
 }
 [StructLayout(LayoutKind.Sequential)] public struct Overlap {
  public UIntPtr Internal, InternalHigh; public uint Offset, OffsetHigh; public IntPtr Event;
 }
 [DllImport("kernel32.dll", SetLastError=true)] public static extern IntPtr CreateJobObject(IntPtr a, string n);
 [DllImport("kernel32.dll", SetLastError=true)] public static extern bool SetInformationJobObject(IntPtr j, int c, ref Extended e, uint n);
 [DllImport("kernel32.dll", SetLastError=true)] public static extern bool QueryInformationJobObject(IntPtr j, int c, ref Extended e, uint n, IntPtr length);
 [DllImport("kernel32.dll", SetLastError=true)] public static extern bool AssignProcessToJobObject(IntPtr j, IntPtr p);
 [DllImport("kernel32.dll")] public static extern bool CloseHandle(IntPtr h);
 [DllImport("kernel32.dll", SetLastError=true)] public static extern bool LockFileEx(IntPtr h, uint f, uint r, uint lo, uint hi, ref Overlap o);
 public static bool Lock(IntPtr h, uint f) {
  var o = new Overlap(); return LockFileEx(h, f, 0, UInt32.MaxValue, UInt32.MaxValue, ref o);
 }
}
'@
$cache = Join-Path $env:USERPROFILE '.cache'
$slots = Join-Path $cache 'ngspice-slots'
[IO.Directory]::CreateDirectory($slots) | Out-Null
$timing = $null
$slot = $null
if (-not $KitOwnsLocks) {
$timing = [IO.File]::Open((Join-Path $cache 'daw-timing.lock'), 'OpenOrCreate', 'ReadWrite', 'ReadWrite')
if (-not [Limits]::Lock($timing.SafeFileHandle.DangerousGetHandle(), 0)) { throw 'timing lock failed' }
while ($null -eq $slot) {
 for ($i=0; $i -lt 4; $i++) {
  $candidate = [IO.File]::Open((Join-Path $slots "slot-$i.lock"), 'OpenOrCreate', 'ReadWrite', 'ReadWrite')
  if ([Limits]::Lock($candidate.SafeFileHandle.DangerousGetHandle(), 3)) { $slot = $candidate; break }
  $candidate.Dispose()
 }
 if ($null -eq $slot) { Start-Sleep -Milliseconds 250 }
}
}
$job = [Limits]::CreateJobObject([IntPtr]::Zero, $null)
try {
 $limit = New-Object Limits+Extended
 $basic = New-Object Limits+Basic
 $basic.PerProcessUserTimeLimit = 1200L * 10000000L
 # CPU time, below-normal priority, and kill this owned child if its job closes.
 $basic.LimitFlags = 0x2022
 $basic.PriorityClass = 0x4000
 $limit.BasicLimitInformation = $basic
 if (-not [Limits]::SetInformationJobObject($job, 9, [ref]$limit, [Runtime.InteropServices.Marshal]::SizeOf($limit))) { throw 'CPU limit failed' }
 $actual = New-Object Limits+Extended
 if (-not [Limits]::QueryInformationJobObject($job, 9, [ref]$actual, [Runtime.InteropServices.Marshal]::SizeOf($actual), [IntPtr]::Zero)) { throw 'CPU limit query failed' }
 if ($actual.BasicLimitInformation.PerProcessUserTimeLimit -ne 1200L * 10000000L -or $actual.BasicLimitInformation.LimitFlags -ne 0x2022) { throw 'CPU limit not installed' }
 [ordered]@{user_cpu_limit_seconds=1200; flags=$basic.LimitFlags; priority_class='BelowNormal'; attached_existing_pid=$ExistingPid} | ConvertTo-Json | Set-Content -Encoding ASCII limits.json
 $info = New-Object Diagnostics.ProcessStartInfo
 $info.FileName = 'C:\Spice64\bin\ngspice_con.exe'
 $info.Arguments = '-b -o ngspice.log circuit.cir'
 $info.WorkingDirectory = $Run
 $info.UseShellExecute = $false
 $info.CreateNoWindow = $true
 if ($ExistingPid -eq 0) {
  $process = [Diagnostics.Process]::Start($info)
 } else {
  $process = [Diagnostics.Process]::GetProcessById($ExistingPid)
 }
 $process.PriorityClass = 'BelowNormal'
 if (-not [Limits]::AssignProcessToJobObject($job, $process.Handle)) { throw 'job assignment failed' }
 $start = [Diagnostics.Stopwatch]::StartNew()
 $process.WaitForExit()
 $record = [ordered]@{
  machine = $env:COMPUTERNAME
  pid = $process.Id
  command = "$($info.FileName) $($info.Arguments)"
  cpu_limit_seconds = 1200
  cpu_limit_basis = 'Windows job per-process user CPU'
  user_cpu_seconds = $process.UserProcessorTime.TotalSeconds
  system_cpu_seconds = $process.PrivilegedProcessorTime.TotalSeconds
  child_cpu_seconds = $process.TotalProcessorTime.TotalSeconds
  child_exit_status = $process.ExitCode
  wall_seconds = $start.Elapsed.TotalSeconds
 }
 if ($ExistingPid -eq 0) {
  $record | ConvertTo-Json | Set-Content -Encoding ASCII windows-accounting.json
  "$($record.user_cpu_seconds) $($record.system_cpu_seconds)" | Set-Content -Encoding ASCII child-cpu.txt
  "$($process.ExitCode)" | Set-Content -Encoding ASCII child-status.txt
 } else {
  $record | ConvertTo-Json | Set-Content -Encoding ASCII limits-attachment.json
 }
} finally {
 [Limits]::CloseHandle($job) | Out-Null
 if ($null -ne $slot) { $slot.Dispose() }
 if ($null -ne $timing) { $timing.Dispose() }
}
