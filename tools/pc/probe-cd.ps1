<#
.SYNOPSIS
List the CD drives Windows sees and the disc in each.
.DESCRIPTION
Run on Windows before copy-cd.ps1 or rip-audio.ps1 to find the drive letter of the CyberStorm CD.
.EXAMPLE
pwsh tools/pc/probe-cd.ps1
#>
$ErrorActionPreference = 'Continue'
Get-CimInstance Win32_CDROMDrive | Select-Object Drive, Name, MediaLoaded, VolumeName | Format-Table -AutoSize | Out-String
Get-Volume | Where-Object DriveType -eq 'CD-ROM' | Select-Object DriveLetter, FileSystemLabel, Size, FileSystem | Format-Table -AutoSize | Out-String
