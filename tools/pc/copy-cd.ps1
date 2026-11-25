$ErrorActionPreference = 'Continue'
$dest = 'E:\games\cyberstorm\cd-pristine'
New-Item -ItemType Directory -Force -Path $dest | Out-Null
"--- ver.txt ---"; Get-Content G:\ver.txt
"--- robocopy ---"
robocopy G:\ $dest /E /COPY:DT /R:2 /W:2 /NP /NFL /NDL | Select-Object -Last 12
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
[Cd]::Toc('G:')
