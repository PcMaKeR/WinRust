# Starts the built Notepad with a made-up session in an empty profile, saves a PNG of its window with the menus and boxes
# it has open, and ends the process it started. It shows a window: start it on a hidden desktop.
#   python -I <hidrun.py> powershell -ExecutionPolicy Bypass -File scripts\shot-notepad.ps1 out.png [-Look dark] [-Command 92]
# -Look: light and dark are the exact Windows 11 looks, anything else is a WINRUST_STYLE (normal, win98, ...).
# -Command: ids, comma separated: a button is clicked ("91": the first menu's), anything else sent as WM_COMMAND. Never 19: it reaches other Notepads.
#   r2 is a right click on the third tab, r one on the text, k40 the key 40 (arrow down) for a menu that is open, c105 a click on a
#   button of the find card, tword types where the keyboard is.
# What was drawn last (the end of the text, a menu's last row) is sometimes missing in a picture: take it again.
param([Parameter(Mandatory)][string]$Png, [string]$Look = 'light', [int]$Tabs = 3, [int]$Active = 0, [string]$Lang = 'tr',
    [int]$Width = 900, [int]$Height = 560, [switch]$Maximized, [string]$Command)
$ErrorActionPreference = 'Stop'
$h = $null
Set-Location (Split-Path $PSScriptRoot)
if ($Command -split ',' -contains '19') { throw 'command 19 reaches other Notepads' }
cargo build -q --locked -p wintools; if ($LASTEXITCODE) { exit 1 }
Add-Type -AssemblyName System.Drawing
Add-Type 'using System; using System.Collections.Generic; using System.Runtime.InteropServices; public static class Shot {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    delegate bool Each(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out int pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, System.Text.StringBuilder s, int n);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h, int id);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int how);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint flags);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [StructLayout(LayoutKind.Sequential)] struct GUI { public int Size, Flags; public IntPtr Active, Focus, Capture, Menu, Move, Caret; public RECT At; }
    [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint thread, ref GUI g);
    public static IntPtr Focus(IntPtr h) { int p; var g = new GUI { Size = Marshal.SizeOf(typeof(GUI)) }; GetGUIThreadInfo(GetWindowThreadProcessId(h, out p), ref g); return g.Focus; }
    public static string Class(IntPtr h) { var s = new System.Text.StringBuilder(99); GetClassNameW(h, s, 99); return s.ToString(); }
    public static List<IntPtr> Of(int pid) { // the visible windows of a process, the lowest first
        var all = new List<IntPtr>();
        EnumWindows((h, l) => { int p; GetWindowThreadProcessId(h, out p); if (p == pid && IsWindowVisible(h)) all.Insert(0, h); return true; }, IntPtr.Zero);
        return all; } }'
[void][Shot]::SetProcessDPIAware()

$root = Join-Path ([IO.Path]::GetTempPath()) "wr-shot-notepad-$PID"
$env:APPDATA = "$root\roaming"; $env:LOCALAPPDATA = "$root\local"; $env:WINRUST_TEST_ROOT = $root # the last one: lang.txt of a debug build
$session = "$env:LOCALAPPDATA\WinRust\notepad-session"
[void](New-Item -ItemType Directory -Force $session, $env:APPDATA, "$root\WinRust")
$put = { param($to, $text) [IO.File]::WriteAllText($to, $text) } # UTF-8 without a BOM
& $put "$root\WinRust\lang.txt" $Lang
$env:WINRUST_STYLE = $null
if ($Look -in 'light', 'dark') { & $put "$env:LOCALAPPDATA\WinRust\notepad-settings.txt" "theme=$Look`r`n" } else { $env:WINRUST_STYLE = $Look }
$u = { param($s) [Text.RegularExpressions.Regex]::Unescape($s) } # this file stays ASCII
$names = 'Toplant\u0131 notlar\u0131.txt', '', 'Al\u0131\u015fveri\u015f listesi.txt', 'config.ini', 'Yaz tatili i\u00e7in yap\u0131lacaklar ve g\u00f6r\u00fclecek yerler.txt', 'README.md', '', 'hosts', 'g\u00fcnl\u00fck.log'
$text = & $u 'Pazartesi 10:00\r\nB\u00fct\u00e7e, \u015fube a\u00e7\u0131l\u0131\u015f\u0131 ve \u00f6\u011fle yeme\u011fi.\r\n\r\nPijamal\u0131 hasta ya\u011f\u0131z \u015fof\u00f6re \u00e7abucak g\u00fcvendi.\r\n'
$lines = @("v1`t$Active")
for ($i = 1; $i -le $Tabs; $i++) {
    $name = & $u $names[($i - 1) % $names.Count]
    if ($name) { $name = "$root\$name"; & $put $name $text } # an unchanged tab is read from its file
    $changed = [int](-not $name -or $i % 4 -eq 0)
    & $put "$session\tab-$i.txt" $text
    $lines += $i, 0, 'utf8', 0, $changed, $name.Replace('\', '\\') -join "`t"
}
& $put "$session\session.tsv" (($lines -join "`n") + "`n")

$p = Start-Process 'target\debug\wintools.exe' 'notepad' -NoNewWindow -PassThru
try {
    for ($i = 0; $i -lt 50 -and -not $h; $i++) { Start-Sleep -Milliseconds 100; $h = [Shot]::Of($p.Id) | Where-Object { [Shot]::Class($_) -eq 'wintools-notepad' } }
    if (-not $h) { throw 'Notepad showed no window' }
    Start-Sleep -Milliseconds 500 # it puts itself in place while it opens
    [void][Shot]::ShowWindow($h, 9) # SW_RESTORE: it may have been closed maximized
    [void][Shot]::SetWindowPos($h, 0, 100, 60, $Width, $Height, 0x14) # SWP_NOZORDER | SWP_NOACTIVATE
    if ($Maximized) { [void][Shot]::ShowWindow($h, 3) }
    foreach ($one in $Command -split ',' -ne '') {
        Start-Sleep -Milliseconds 300
        $id = [int]($one -replace '\D')
        $on = if ($one -eq 'r') { 1 } else { 200 + $id } # all texts have the id 1, the first tab's is found
        if ($one -like 'r*') { [void][Shot]::PostMessageW([Shot]::GetDlgItem($h, $on), 0x7B, 0, 0x640118); continue } # WM_CONTEXTMENU at 280, 100
        if ($one -like 't*') { $one.Substring(1).ToCharArray() | ForEach-Object { [void][Shot]::PostMessageW([Shot]::Focus($h), 0x102, [int]$_, 0) }; continue } # WM_CHAR
        if ($one -like 'c*') { [void][Shot]::PostMessageW([Shot]::GetDlgItem([Shot]::GetDlgItem($h, 30605), $id), 0xF5, 0, 0); continue }
        if ($one -like 'k*') { [void][Shot]::PostMessageW($h, 0x100, $id, 0); continue } # WM_KEYDOWN
        $button = if ($id -ge 90) { [Shot]::GetDlgItem($h, $id) } else { 0 } # 90 and up are buttons or commands without a control
        [void]$(if ($button -ne 0) { [Shot]::PostMessageW($button, 0xF5, 0, 0) } else { [Shot]::PostMessageW($h, 0x111, $id, 0) }) # BM_CLICK
    }
    Start-Sleep -Milliseconds 900
    $shots = foreach ($one in [Shot]::Of($p.Id)) {
        $r = New-Object Shot+RECT
        [void][Shot]::GetWindowRect($one, [ref]$r)
        if ($r.R -le $r.L -or $r.B -le $r.T -or [Shot]::Class($one) -eq 'SysShadow') { continue } # a menu's shadow would come out black
        $bmp = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T)
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        $dc = $g.GetHdc()
        [void][Shot]::PrintWindow($one, $dc, 2) # PW_RENDERFULLCONTENT
        $g.ReleaseHdc($dc); $g.Dispose()
        @{ R = $r; Bmp = $bmp }
    }
    $l = ($shots.R.L | Measure-Object -Minimum).Minimum; $t = ($shots.R.T | Measure-Object -Minimum).Minimum
    $all = New-Object System.Drawing.Bitmap ([int](($shots.R.R | Measure-Object -Maximum).Maximum - $l)), ([int](($shots.R.B | Measure-Object -Maximum).Maximum - $t))
    $g = [System.Drawing.Graphics]::FromImage($all)
    foreach ($s in $shots) { $g.DrawImageUnscaled($s.Bmp, $s.R.L - $l, $s.R.T - $t) }
    $g.Dispose()
    $all.Save($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Png))
    "saved $Png"
} finally {
    if (-not $p.HasExited) { Stop-Process -Id $p.Id; $p.WaitForExit() } # not WM_CLOSE: that saves the window's place in HKCU
    Remove-Item -Recurse -Force $root
}
