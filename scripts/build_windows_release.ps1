#Requires -Version 5.1
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$SourceTree,
    [Parameter(Mandatory=$true)][string]$SourceManifestPath,
    [Parameter(Mandatory=$true)][string]$OutputRoot,
    [Parameter(Mandatory=$true)][string]$TargetDir,
    [Parameter(Mandatory=$true)][string]$RuntimeDir,
    [string]$PythonExe,
    [Parameter(Mandatory=$true)][string]$NpmCmd,
    [Parameter(Mandatory=$true)][string]$CargoExe,
    [Parameter(Mandatory=$true)][string]$TauriCmd,
    [ValidateRange(1, 14400)][int]$TimeoutSeconds = 600,
    [ValidateSet('validate-only','timeout')][string]$SelfTest,
    [switch]$ValidateOnly
)
Set-StrictMode -Version 2.0
$ErrorActionPreference = 'Stop'
function Assert-NativeDirectory([string]$Path, [string]$Name, [bool]$MustExist=$true) {
    if ($Path.StartsWith('\\') -or $Path -notmatch '^[A-Za-z]:\\') { throw "$Name must be a native absolute Windows path" }
    $full = [IO.Path]::GetFullPath($Path)
    if (-not (Test-Path -LiteralPath $full -PathType Container)) {
        if ($MustExist) { throw "$Name does not exist: $full" }
        return $full
    }
    $item = Get-Item -LiteralPath $full -Force
    if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) { throw "$Name must not be a link/reparse point: $full" }
    return $full
}
function Read-Json([string]$Path) { return Get-Content -LiteralPath $Path -Raw -Encoding UTF8 | ConvertFrom-Json }
function Assert-PlainFile([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { throw "Missing required file: $Path" }
    $item = Get-Item -LiteralPath $Path -Force
    if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) { throw "Linked/reparse file refused: $Path" }
    return $item
}
function Invoke-Bounded([string]$Name, [string]$FilePath, [string[]]$Arguments, [string]$WorkingDirectory, [string]$LogDirectory, [int]$Seconds) {
    $stdout = Join-Path $LogDirectory ($Name + '.stdout.log')
    $stderr = Join-Path $LogDirectory ($Name + '.stderr.log')
    $job = New-Object Noetome.TextInvokeJob
    $process = $null
    $failure = $null
    try {
        Add-Type -AssemblyName System.Net
        foreach ($proxyName in @('HTTP_PROXY','http_proxy','HTTPS_PROXY','https_proxy','ALL_PROXY','all_proxy','NO_PROXY','no_proxy')) {
            if (Test-Path (Join-Path 'Env:' $proxyName)) { Remove-Item (Join-Path 'Env:' $proxyName) }
        }
        $process = Start-Process -FilePath $FilePath -ArgumentList $Arguments -WorkingDirectory $WorkingDirectory -RedirectStandardOutput $stdout -RedirectStandardError $stderr -NoNewWindow -PassThru
        $job.Assign($process)
        $started = [DateTime]::UtcNow
        $timedOut = $false
        while (-not $process.WaitForExit(100)) {
            if (([DateTime]::UtcNow - $started).TotalSeconds -ge $Seconds) { $timedOut = $true; break }
        }
        if ($timedOut) {
            $process.Refresh()
            $timeoutPid = $process.Id
            Write-Warning ('BUILD_TIMEOUT_PID step=' + $Name + ' pid=' + $timeoutPid)
            $job.Terminate()
            if (-not $job.WaitEmpty(5000)) { throw "BUILD_TIMEOUT_UNCONFIRMED step=$Name timeout=$Seconds pid=$timeoutPid" }
            $process.Refresh()
            if (-not $process.HasExited -or (Get-Process -Id $timeoutPid -ErrorAction SilentlyContinue)) { throw "BUILD_TIMEOUT_CHILD_ALIVE step=$Name pid=$timeoutPid" }
            throw "BUILD_TIMEOUT step=$Name timeout=$Seconds logs=$LogDirectory pid=$timeoutPid"
        }
        if ($process.ExitCode -ne 0) { throw "BUILD_FAILED step=$Name exit=$($process.ExitCode) logs=$LogDirectory" }
        return [pscustomobject]@{step=$Name;exit_code=0;stdout=$stdout;stderr=$stderr}
    } catch {
        $failure = $_
        throw
    } finally {
        if ($null -ne $process) { $process.Dispose() }
        try { $job.Dispose() } catch {
            [IO.File]::AppendAllText($stderr, [Environment]::NewLine + ('JOB_DISPOSE_FAILED ' + $_.Exception.Message), [Text.Encoding]::UTF8)
            if ($null -eq $failure) { throw }
        }
    }
}
if ($env:OS -ne 'Windows_NT') { throw 'BUILD_WINDOWS_REQUIRED' }
$SourceTree = Assert-NativeDirectory $SourceTree 'SourceTree'
$TargetDir = Assert-NativeDirectory $TargetDir 'TargetDir' $false
$OutputRoot = Assert-NativeDirectory $OutputRoot 'OutputRoot' $false
$SourceManifestPath = [IO.Path]::GetFullPath($SourceManifestPath)
if ($SourceManifestPath.StartsWith('\\') -or $SourceManifestPath -notmatch '^[A-Za-z]:\\') { throw 'SourceManifestPath must be a native absolute Windows path, not UNC' }
$manifestItem = Assert-PlainFile $SourceManifestPath
$sourcePrefix = $SourceTree.TrimEnd('\') + '\'
if ($SourceManifestPath.StartsWith($sourcePrefix, [StringComparison]::OrdinalIgnoreCase)) { throw 'SourceManifestPath must be outside SourceTree, including every nested directory' }
if ($TargetDir.TrimEnd('\') -eq $SourceTree.TrimEnd('\') -or $TargetDir.StartsWith($sourcePrefix, [StringComparison]::OrdinalIgnoreCase) -or $SourceTree.StartsWith($TargetDir.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase)) { throw 'TargetDir must not collide with or contain SourceTree' }
if ($OutputRoot.TrimEnd('\') -eq $SourceTree.TrimEnd('\') -or $OutputRoot.StartsWith($sourcePrefix, [StringComparison]::OrdinalIgnoreCase) -or $SourceTree.StartsWith($OutputRoot.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase)) { throw 'OutputRoot must not collide with or contain SourceTree' }
if ($OutputRoot.TrimEnd('\') -eq $TargetDir.TrimEnd('\') -or $OutputRoot.StartsWith($TargetDir.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase) -or $TargetDir.StartsWith($OutputRoot.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase)) { throw 'OutputRoot and TargetDir must not overlap' }
if (Test-Path -LiteralPath $TargetDir) { throw 'TargetDir already exists; never reuse or overwrite a target' }
$RuntimeDir = Assert-NativeDirectory $RuntimeDir 'RuntimeDir'
if (Test-Path -LiteralPath (Join-Path $SourceTree '.git')) { throw 'SourceTree must be an isolated snapshot without .git' }
if (Test-Path -LiteralPath (Join-Path $SourceTree 'node_modules')) {
    $nodeModules = Get-Item -LiteralPath (Join-Path $SourceTree 'node_modules') -Force
    if (($nodeModules.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) { throw 'Linked node_modules is not an isolated dependency directory' }
}
if (Test-Path -LiteralPath $OutputRoot) { throw 'OutputRoot already exists; never overwrite release output' }
$manifest = Read-Json $SourceManifestPath
if ($manifest.schema_version -ne 1 -or $manifest.commit -cnotmatch '^[0-9a-f]{40}$' -or $manifest.files -isnot [Array]) { throw 'SOURCE_MANIFEST_SCHEMA' }
$seen = @{}
foreach ($entry in $manifest.files) {
    $relative = [string]$entry.path
    if ($relative -match '^[\\/]' -or $relative -match '^[A-Za-z]:' -or $relative.Contains('..') -or $relative.Contains('\') -or $relative.EndsWith('/') -or $seen.ContainsKey($relative)) { throw "SOURCE_MANIFEST_PATH:$relative" }
    $seen[$relative] = $true
    $file = Assert-PlainFile (Join-Path $SourceTree ($relative.Replace('/', '\')))
    $bytes = [IO.File]::ReadAllBytes($file.FullName)
    if ($bytes.Length -ne [long]$entry.bytes) { throw "SOURCE_SIZE_MISMATCH:$relative" }
    $hash = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($hash -cne [string]$entry.sha256) { throw "SOURCE_SHA256_MISMATCH:$relative" }
}
foreach ($required in @('package.json','package-lock.json','Cargo.toml','crates/noetome-desktop/tauri.conf.json','crates/noetome-desktop/tauri.install.conf.json','scripts/prepare_windows_installer_payload.ps1','sidecars/pdf_parser/runtime-lock.json')) {
    if (-not $seen.ContainsKey($required)) { throw "SOURCE_MANIFEST_INCOMPLETE:$required" }
}
$sourceFileCount = 0
Get-ChildItem -LiteralPath $SourceTree -Recurse -Force -File | ForEach-Object {
    $sourceFileCount++
    $relative = $_.FullName.Substring($SourceTree.TrimEnd('\').Length + 1).Replace('\', '/')
    if (-not $seen.ContainsKey($relative)) { throw "SOURCE_MANIFEST_UNKNOWN_FILE:$relative" }
}
if ($sourceFileCount -ne $seen.Count) { throw "SOURCE_MANIFEST_FILE_COUNT:$sourceFileCount/$($seen.Count)" }
$version = [string](Read-Json (Join-Path $SourceTree 'package.json')).version
$cargo = Get-Content -LiteralPath (Join-Path $SourceTree 'Cargo.toml') -Raw
if ($cargo -notmatch '(?m)^version = "([^"]+)"' -or $Matches[1] -ne $version) { throw 'PRODUCT_VERSION_MISMATCH' }
$installConfig = Join-Path $SourceTree 'crates\noetome-desktop\tauri.install.conf.json'
foreach ($name in @('tauri.conf.json','tauri.install.conf.json')) {
    if ([string](Read-Json (Join-Path $SourceTree ('crates/noetome-desktop/' + $name))).version -ne $version) { throw 'PRODUCT_VERSION_MISMATCH' }
}
$payloadRelative = Join-Path 'target' 'windows-installer-payload'
$payload = Join-Path $SourceTree $payloadRelative
$installResources = [string]@((Read-Json $installConfig).bundle.resources.PSObject.Properties.Name)
if ($installResources -cne '../../target/windows-installer-payload/') { throw 'TAURI_PAYLOAD_BINDING' }
$runtimePython = Join-Path $RuntimeDir 'python\python.exe'
$runtimeReceipt = Join-Path $RuntimeDir 'runtime-receipt.json'
Assert-PlainFile $runtimePython | Out-Null
Assert-PlainFile $runtimeReceipt | Out-Null
if ([string](Read-Json $runtimeReceipt).identity.python_version -ne '3.12.14') { throw 'PDF_RUNTIME_IDENTITY' }
if ($PythonExe) { Assert-PlainFile ([IO.Path]::GetFullPath($PythonExe)) | Out-Null } else { $PythonExe = $runtimePython }
$npm = [IO.Path]::GetFullPath($NpmCmd)
$cargoExe = [IO.Path]::GetFullPath($CargoExe)
$tauri = [IO.Path]::GetFullPath($TauriCmd)
foreach ($tool in @($npm,$cargoExe,$tauri)) {
    if ($tool.StartsWith('\\') -or $tool -notmatch '^[A-Za-z]:\\') { throw 'Build tools must use native absolute Windows paths' }
    Assert-PlainFile $tool | Out-Null
}
. (Join-Path $PSScriptRoot 'text_api_support.ps1')
$contained = $true
$plan = @(
    @{name='npm-ci';file=$npm;arguments=@('ci','--ignore-scripts')},
    @{name='web-build';file=$npm;arguments=@('run','web:build')},
    @{name='cli-build';file=$cargoExe;arguments=@('build','-p','noetome-cli','--release','--locked')},
    @{name='desktop-build';file=$cargoExe;arguments=@('build','-p','noetome-desktop','--release','--locked','--features','custom-protocol')}
)
if ($ValidateOnly -or $SelfTest -eq 'validate-only') {
    [pscustomobject]@{schema_version=1;status='validated_only';source_commit=$manifest.commit;source_files=$manifest.files.Count;product_version=$version;target_dir=$TargetDir;payload_dir=$payload;runtime_python=$runtimePython;steps=@($plan.name + @('payload','tauri-installer'));real_build_started=$false} | ConvertTo-Json -Depth 5
    exit 0
}
New-Item -ItemType Directory -Path $OutputRoot | Out-Null
$logs = Join-Path $OutputRoot 'logs'
New-Item -ItemType Directory -Path $logs | Out-Null
if ($SelfTest -eq 'timeout') {
    $cmd = Join-Path $env:SystemRoot 'System32\cmd.exe'
    Invoke-Bounded 'selftest-timeout' $cmd @('/d','/c','ping','-n','30','127.0.0.1') $SourceTree $logs 1 | Out-Null
    throw 'BUILD_SELFTEST_FAILED: timeout returned success instead of BUILD_TIMEOUT'
}
$previousTarget = $env:CARGO_TARGET_DIR
try {
    $env:CARGO_TARGET_DIR = $TargetDir
    foreach ($step in $plan) { Invoke-Bounded $step.name $step.file $step.arguments $SourceTree $logs $TimeoutSeconds | Out-Null }
    $payloadScript = Join-Path $SourceTree 'scripts\prepare_windows_installer_payload.ps1'
    Invoke-Bounded 'payload' 'powershell.exe' @('-NoProfile','-ExecutionPolicy','Bypass','-File',$payloadScript,'-CliBinary',(Join-Path $TargetDir 'release\noetome.exe'),'-RuntimeDir',$RuntimeDir,'-SourceCommit',$manifest.commit,'-OutputDir',$payload) $SourceTree $logs $TimeoutSeconds | Out-Null
    Invoke-Bounded 'tauri-installer' $tauri @('build','--config',$installConfig) $SourceTree $logs $TimeoutSeconds | Out-Null
    [pscustomobject]@{schema_version=1;status='built_not_installed';source_commit=$manifest.commit;output_root=$OutputRoot} | ConvertTo-Json
} finally { $env:CARGO_TARGET_DIR = $previousTarget }
