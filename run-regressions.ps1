param(
  [switch]$SilentOutput,
  [switch]$SkipBuild,
  [switch]$Offline,
  [string]$QaOutput
)
$ErrorActionPreference = 'Stop'
$src = $PSScriptRoot
if (-not $QaOutput) {
  $QaOutput = Join-Path ([System.IO.Path]::GetTempPath()) ("WaveDesk-QA-" + [guid]::NewGuid().ToString('N'))
}
$qa = [System.IO.Path]::GetFullPath($QaOutput)
if (Test-Path -LiteralPath $qa) {
  if (Get-ChildItem -LiteralPath $qa -Force | Select-Object -First 1) {
    throw 'QA output must be empty; the test never deletes existing files.'
  }
}
New-Item -ItemType Directory -Path $qa -Force | Out-Null
$cargo = (Get-Command cargo -ErrorAction Stop).Source
Push-Location $src
try {
  $flags = @('--release','--locked')
  if ($Offline) { $flags += '--offline' }
  if (-not $SkipBuild) {
    & $cargo build @flags
    if ($LASTEXITCODE -ne 0) { throw 'Cargo build failed' }
    & $cargo test @flags
    if ($LASTEXITCODE -ne 0) { throw 'Cargo tests failed' }
  }
  $metadataArgs = @('metadata','--format-version','1','--no-deps','--locked')
  if ($Offline) { $metadataArgs += '--offline' }
  $meta = (& $cargo @metadataArgs | ConvertFrom-Json)
  if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed' }
  $binary = Join-Path $meta.target_directory 'release\wavedesk-recorder.exe'
  if (-not (Test-Path -LiteralPath $binary)) { throw 'Release executable not found; build for the host Windows MSVC target.' }
} finally { Pop-Location }
$exe = Join-Path $qa 'WaveDeskRecorder.exe'
Copy-Item -LiteralPath $binary -Destination $exe
$fixture = Join-Path $src 'tests\fixtures\regression-fixture.m4a'
Copy-Item -LiteralPath $fixture -Destination (Join-Path $qa 'regression-fixture.m4a')
$synth = Join-Path $qa 'QA-Synthetic'
New-Item -ItemType Directory -Path $synth | Out-Null
for($i=1;$i -le 20;$i++) {
  Copy-Item -LiteralPath $fixture -Destination (Join-Path $synth ('Fixture-{0:00}.m4a' -f $i))
}
$before = (Get-FileHash -LiteralPath $fixture).Hash
$testArgs = @('--regression','--ui-self-test','--empty-ui-test','--preview-offscreen')
if ($SilentOutput) { $testArgs += '--silent-output-test' }
foreach($arg in $testArgs) {
  $proc = Start-Process -FilePath $exe -ArgumentList $arg -WindowStyle Hidden -PassThru
  if (-not $proc.WaitForExit(20000)) {
    Stop-Process -Id $proc.Id -ErrorAction SilentlyContinue
    throw "Test timed out: $arg"
  }
  if ($proc.ExitCode -ne 0) { throw "Test failed: $arg exit=$($proc.ExitCode)" }
  Write-Output "PASS process $arg"
}
if ((Get-FileHash -LiteralPath $fixture).Hash -ne $before) { throw 'Synthetic fixture changed' }
$headless = Get-Content (Join-Path $qa 'regression-release.txt') -Raw
$ui = Get-Content (Join-Path $qa 'qa-result-release.txt') -Raw
$empty = Get-Content (Join-Path $qa 'empty-release.txt') -Raw
if ($headless -notmatch 'REGRESSION_OK' -or $headless -match 'FAIL') { throw 'Headless regressions failed' }
if ($ui -notmatch 'drops=0 valid=true' -or $ui -notmatch 'UI_REGRESSION_OK' -or $ui -match 'FAIL') { throw 'UI regressions failed' }
if ($empty -notmatch 'EMPTY_GLOBAL_SPACE pass=true') { throw 'Empty global Space failed' }
if ($SilentOutput -and (Get-Content (Join-Path $qa 'silent-output-release.txt') -Raw) -notmatch 'pass=true') { throw 'Silent output test failed' }
$headless
$ui
$empty
if ($SilentOutput) { Get-Content (Join-Path $qa 'silent-output-release.txt') }
& python (Join-Path $src 'tests\verify_visuals.py') $qa
if ($LASTEXITCODE -ne 0) { throw 'Native visual regression failed' }
Write-Output "ALL_WAVEDESK_REGRESSIONS_PASS; QA artifacts: $qa"
