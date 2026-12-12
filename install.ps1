# Installs tippani-mcp on Windows: downloads this computer's build from the latest GitHub release, checks it against
# SHA256SUMS, then runs `tippani-mcp install`.
#   irm https://github.com/helperapps/tippani-mcp/releases/latest/download/install.ps1 | iex
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$base = if ($env:TIPPANI_MCP_BASE) { $env:TIPPANI_MCP_BASE } else { 'https://github.com/helperapps/tippani-mcp/releases/latest/download' }
$arch = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x64' }
$name = "tippani-mcp-windows-$arch.exe"
$tmp = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid())
New-Item -ItemType Directory $tmp | Out-Null
try {
  $exe = Join-Path $tmp 'tippani-mcp.exe'
  $sums = Join-Path $tmp 'SHA256SUMS'
  Invoke-WebRequest "$base/$name" -OutFile $exe -UseBasicParsing
  Invoke-WebRequest "$base/SHA256SUMS" -OutFile $sums -UseBasicParsing
  $want = Get-Content $sums | ForEach-Object { $f = $_ -split '\s+'; if ($f[1] -eq $name) { $f[0] } } | Select-Object -First 1
  $got = (Get-FileHash $exe -Algorithm SHA256).Hash.ToLower()
  if (-not $want -or $want -ne $got) { throw "tippani-mcp: the download doesn't match SHA256SUMS" }
  & $exe install
  if ($LASTEXITCODE) { exit $LASTEXITCODE }
} finally {
  Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
