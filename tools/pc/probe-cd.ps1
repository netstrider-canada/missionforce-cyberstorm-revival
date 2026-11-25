$ErrorActionPreference = 'Continue'
"host: $env:COMPUTERNAME  user: $env:USERNAME"
Get-CimInstance Win32_CDROMDrive | Select-Object Drive, Name, MediaLoaded, VolumeName | Format-Table -AutoSize | Out-String
Get-Volume | Where-Object DriveType -eq 'CD-ROM' | Select-Object DriveLetter, FileSystemLabel, Size, FileSystem | Format-Table -AutoSize | Out-String
