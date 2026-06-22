<#
.SYNOPSIS
    Installs Miracle Dashboard as a Windows service via WinSW.

.DESCRIPTION
    Copies the daemon binary, config, and WinSW wrapper to the target
    directory, then registers and starts the service. Run this from an
    Administrator PowerShell prompt.

.PARAMETER InstallDir
    Target installation directory. Defaults to "C:\Program Files\Miracle Dashboard".

.PARAMETER WinSWSource
    Path to WinSW-x64.exe. Defaults to ".\WinSW-x64.exe" in the current directory.

.EXAMPLE
    .\install-service.ps1

.EXAMPLE
    .\install-service.ps1 -InstallDir "D:\Services\Miracle Dashboard"
#>

param(
  [string]$InstallDir = "C:\Program Files\Miracle Dashboard",
  [string]$WinSWSource = ".\WinSW-x64.exe"
)

# Require admin
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $isAdmin) {
  Write-Error "This script must be run as Administrator."
  exit 1
}

# Resolve paths
$scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$projectRoot = Resolve-Path "$scriptRoot\..\.."
$daemonSource = "$projectRoot\target\release\daemon.exe"
$configSource  = "$projectRoot\config.example.toml"
$xmlSource     = "$scriptRoot\miracle-dashboard.xml"

# Validate sources
foreach ($path in @($daemonSource, $configSource, $xmlSource, $WinSWSource)) {
  if (-not (Test-Path $path)) {
    Write-Error "Required file not found: $path"
    exit 1
  }
}

# Create install directory
if (-not (Test-Path $InstallDir)) {
  New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
}

# Copy files
Write-Host "Copying files to $InstallDir ..."
Copy-Item -Path $daemonSource   -Destination "$InstallDir\daemon.exe"           -Force
Copy-Item -Path $configSource   -Destination "$InstallDir\config.toml"          -Force
Copy-Item -Path $xmlSource      -Destination "$InstallDir\miracle-dashboard.xml" -Force
Copy-Item -Path $WinSWSource    -Destination "$InstallDir\miracle-dashboard.exe" -Force

# Register service
Write-Host "Registering service ..."
& "$InstallDir\miracle-dashboard.exe" install
if ($LASTEXITCODE -ne 0) {
  Write-Error "Service registration failed (exit code: $LASTEXITCODE)."
  exit 1
}

# Start service
Write-Host "Starting service ..."
& "$InstallDir\miracle-dashboard.exe" start
if ($LASTEXITCODE -ne 0) {
  Write-Error "Service start failed (exit code: $LASTEXITCODE)."
  exit 1
}

Write-Host "Miracle Dashboard service installed and started successfully." -ForegroundColor Green
