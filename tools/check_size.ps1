# Kiem tra dung luong repo; neu > 10GB thi cargo clean (roi xoa work/ neu van > 10GB).
param([double]$LimitGB = 10)
$root = Split-Path -Parent $PSScriptRoot
function Get-SizeGB($p) {
    if (-not (Test-Path $p)) { return 0 }
    [math]::Round(((Get-ChildItem $p -Recurse -File -Force -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum) / 1GB, 3)
}
$size = Get-SizeGB $root
Write-Host "Repo size: $size GB (limit $LimitGB GB)"
if ($size -gt $LimitGB) {
    Write-Host "Over limit -> cargo clean"
    if (Test-Path (Join-Path $root 'Cargo.toml')) { Push-Location $root; cargo clean; Pop-Location }
    $size = Get-SizeGB $root
    Write-Host "After cargo clean: $size GB"
    if ($size -gt $LimitGB) {
        # xoa cac thu muc build phu (target-pdf*, ...) truoc, vi work/ (baseline KCC) mat ~10 phut de dung lai
        Get-ChildItem $root -Directory -Filter 'target-*' | ForEach-Object { Write-Host "Removing $($_.Name)"; Remove-Item $_.FullName -Recurse -Force }
        $size = Get-SizeGB $root
        Write-Host "After removing target-*: $size GB"
    }
    if ($size -gt $LimitGB -and (Test-Path (Join-Path $root 'work'))) {
        Write-Host "Still over -> removing work/"
        Remove-Item (Join-Path $root 'work') -Recurse -Force
        $size = Get-SizeGB $root
        Write-Host "After removing work/: $size GB"
    }
    Write-Host "CLEANED. Ghi vao WORKLOG.md"
} else { Write-Host "OK" }
