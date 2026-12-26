<#
.SYNOPSIS
Rip the CyberStorm CD's music tracks to WAV files, and hash them.
.DESCRIPTION
Run on Windows with the CD in a drive. Reads the table of contents and each audio track raw (20 sectors at a time,
retrying a failed read), writes trackNN.wav files and cd-audio.sha256. The same reads Revival's installer makes
(src/cdrom.rs). The WAV files are for checking Revival's music, and never go into the repo.
.PARAMETER Drive
The CD drive's letter with its colon (default G:).
.PARAMETER Dest
Where the WAV files go (default cd-audio under CYBERSTORM_GAME_DIR, else under games\cyberstorm in your home folder).
.EXAMPLE
pwsh tools/pc/rip-audio.ps1 -Drive D:
#>
param([string]$Drive = 'G:', [string]$Dest = (Join-Path $(if ($env:CYBERSTORM_GAME_DIR) { $env:CYBERSTORM_GAME_DIR } else { Join-Path $HOME 'games\cyberstorm' }) 'cd-audio'))
$ErrorActionPreference = 'Stop'
$dest = $Dest
New-Item -ItemType Directory -Force -Path $dest | Out-Null
Add-Type -TypeDefinition @'
using System; using System.IO; using System.Runtime.InteropServices; using Microsoft.Win32.SafeHandles;
public static class CdRip {
  [DllImport("kernel32.dll", SetLastError=true, CharSet=CharSet.Unicode)]
  static extern SafeFileHandle CreateFile(string n, uint a, uint s, IntPtr sec, uint c, uint f, IntPtr t);
  [DllImport("kernel32.dll", SetLastError=true)]
  static extern bool DeviceIoControl(SafeFileHandle h, uint code, byte[] i, uint il, byte[] o, uint ol, out uint r, IntPtr ov);
  public static int[] Toc(string drive) {
    var h = CreateFile(@"\\.\" + drive, 0x80000000, 3, IntPtr.Zero, 3, 0, IntPtr.Zero);
    if (h.IsInvalid) throw new Exception("open failed " + Marshal.GetLastWin32Error());
    var buf = new byte[804]; uint got;
    if (!DeviceIoControl(h, 0x00024000, null, 0, buf, (uint)buf.Length, out got, IntPtr.Zero)) throw new Exception("toc failed " + Marshal.GetLastWin32Error());
    int first = buf[2], last = buf[3]; int n = last - first + 2; var lba = new int[n*2];
    for (int i = 0; i < n; i++) { int o = 4 + i*8; lba[i*2] = buf[o+1] & 4; lba[i*2+1] = (buf[o+5]*60 + buf[o+6])*75 + buf[o+7] - 150; }
    h.Close(); return lba; }
  public static string Rip(string drive, int startLba, int sectors, string outPath) {
    var h = CreateFile(@"\\.\" + drive, 0x80000000, 3, IntPtr.Zero, 3, 0, IntPtr.Zero);
    if (h.IsInvalid) throw new Exception("open failed " + Marshal.GetLastWin32Error());
    const int chunk = 20; var outb = new byte[chunk*2352]; var inb = new byte[16]; int done = 0; int errs = 0;
    using (var fs = new FileStream(outPath, FileMode.Create)) {
      long dataBytes = (long)sectors*2352; var w = new BinaryWriter(fs);
      w.Write(new[]{'R','I','F','F'}); w.Write((uint)(36+dataBytes)); w.Write(new[]{'W','A','V','E'});
      w.Write(new[]{'f','m','t',' '}); w.Write(16u); w.Write((ushort)1); w.Write((ushort)2); w.Write(44100u); w.Write(176400u); w.Write((ushort)4); w.Write((ushort)16);
      w.Write(new[]{'d','a','t','a'}); w.Write((uint)dataBytes);
      while (done < sectors) { int n = Math.Min(chunk, sectors-done);
        long off = (long)(startLba+done)*2048; BitConverter.GetBytes(off).CopyTo(inb,0); BitConverter.GetBytes((uint)n).CopyTo(inb,8); BitConverter.GetBytes(2u).CopyTo(inb,12);
        uint got; bool ok = DeviceIoControl(h, 0x0002403E, inb, 16, outb, (uint)(n*2352), out got, IntPtr.Zero);
        if (!ok) { errs++; if (errs > 50) throw new Exception("raw read failed at sector " + (startLba+done) + " err " + Marshal.GetLastWin32Error()); System.Threading.Thread.Sleep(50); continue; }
        fs.Write(outb, 0, (int)got); done += n; }
    }
    h.Close(); return "sectors " + sectors + " retries " + errs; } }
'@
$lba = [CdRip]::Toc($Drive)
$n = $lba.Length / 2
$tracks = @(); for ($i = 0; $i -lt $n; $i++) { $tracks += [pscustomobject]@{ idx=$i; data=($lba[$i*2] -ne 0); lba=$lba[$i*2+1] } }
$tracks | Format-Table | Out-String
for ($i = 0; $i -lt $n-1; $i++) {
  if ($tracks[$i].data) { continue }
  $tn = $i + 1; $start = $tracks[$i].lba; $len = $tracks[$i+1].lba - $start
  $out = "$dest\track{0:00}.wav" -f $tn
  "track $tn lba $start len $len sectors ($([math]::Round($len/75.0,1)) s) -> $out"
  [CdRip]::Rip($Drive, $start, $len, $out)
}
Get-ChildItem $dest | Select-Object Length, Name | Format-Table -AutoSize | Out-String
Get-FileHash "$dest\*.wav" -Algorithm SHA256 | ForEach-Object { "$($_.Hash)  $(Split-Path -Leaf $_.Path)" } | Tee-Object "$dest\cd-audio.sha256"
