<#
.SYNOPSIS
Copy the CyberStorm CD, untouched, into the game copy's cd-pristine folder, and hash it.
.DESCRIPTION
Run on Windows with the CD in a drive. Copies every file with robocopy, writes cd-pristine.sha256 beside the folder,
prints the hashes of the key files and the disc's table of contents. The result is the cd-pristine/ folder the
game tier reads (tools/game-dir.sh); copy it to the Linux machine's CYBERSTORM_GAME_DIR. Nothing here goes into the repo.
.PARAMETER Drive
The CD drive's letter with its colon (default G:).
.PARAMETER Dest
Where the copy goes (default cd-pristine under CYBERSTORM_GAME_DIR, else under games\cyberstorm in your home folder).
.EXAMPLE
pwsh tools/pc/copy-cd.ps1 -Drive D: -Dest C:\cyberstorm\cd-pristine
#>
param([string]$Drive = 'G:', [string]$Dest = (Join-Path $(if ($env:CYBERSTORM_GAME_DIR) { $env:CYBERSTORM_GAME_DIR } else { Join-Path $HOME 'games\cyberstorm' }) 'cd-pristine'))
$ErrorActionPreference = 'Continue'
$dest = $Dest
New-Item -ItemType Directory -Force -Path $dest | Out-Null
"--- ver.txt ---"; if (Test-Path "$Drive\ver.txt") { Get-Content "$Drive\ver.txt" } else { "(none on this disc; the Extra CD has none)" }
"--- robocopy ---"
robocopy "$Drive\" $dest /E /COPY:DT /R:2 /W:2 /NP /NFL /NDL | Select-Object -Last 12
"--- hashes ---"
$files = Get-ChildItem $dest -Recurse -File
$files | Get-FileHash -Algorithm SHA256 | ForEach-Object { "$($_.Hash)  $($_.Path.Substring($dest.Length+1))" } | Set-Content "$dest\..\cd-pristine.sha256"
"hashed $($files.Count) files, $(($files | Measure-Object Length -Sum).Sum) bytes"
"--- CSTORM folder ---"
Get-ChildItem "$dest\CSTORM" -Force | Select-Object Length, LastWriteTime, Name | Format-Table -AutoSize | Out-String
"--- ENGLISH folder ---"
Get-ChildItem "$dest\ENGLISH" | Select-Object Length, Name | Format-Table -AutoSize | Out-String
"--- key hashes ---"
Get-FileHash "$dest\CSTORM\CSTORM.EXE","$dest\CSTORM\CWARSDLL.DLL","$dest\ENGLISH\*" -Algorithm SHA256 -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Hash)  $($_.Path)" }
"--- TOC ---"
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using Microsoft.Win32.SafeHandles;
public static class Cd {
  [DllImport("kernel32.dll", SetLastError=true, CharSet=CharSet.Unicode)]
  static extern SafeFileHandle CreateFile(string n, uint a, uint s, IntPtr sec, uint c, uint f, IntPtr t);
  [DllImport("kernel32.dll", SetLastError=true)]
  static extern bool DeviceIoControl(SafeFileHandle h, uint code, IntPtr i, uint il, byte[] o, uint ol, out uint r, IntPtr ov);
  public static string Toc(string drive) {
    var h = CreateFile(@"\\.\" + drive, 0x80000000, 3, IntPtr.Zero, 3, 0, IntPtr.Zero);
    if (h.IsInvalid) return "open failed " + Marshal.GetLastWin32Error();
    var buf = new byte[804]; uint got;
    if (!DeviceIoControl(h, 0x00024000, IntPtr.Zero, 0, buf, (uint)buf.Length, out got, IntPtr.Zero)) return "ioctl failed " + Marshal.GetLastWin32Error();
    int first = buf[2], last = buf[3]; var sb = new System.Text.StringBuilder();
    sb.AppendLine("tracks " + first + ".." + last);
    for (int i = 0; i <= last - first + 1; i++) { int o = 4 + i*8; int ctl = buf[o+1] & 0x0F; int tn = buf[o+2];
      sb.AppendLine("track " + tn + (tn==0xAA?" (leadout)":"") + " " + ((ctl & 4)!=0 ? "DATA " : "AUDIO") + " at " + buf[o+5] + ":" + buf[o+6].ToString("00") + "." + buf[o+7].ToString("00")); }
    return sb.ToString(); } }
'@
[Cd]::Toc($Drive)
