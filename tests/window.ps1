# Drives the real window through UI Automation, without the mouse, the keyboard or focus changes. Steps run in order:
#   shot:<file.png>   press:<name prefix>   type:<text>   tree[:<max>]   wait:<ms>   size
param([int]$ProcessId, [Parameter(ValueFromRemainingArguments)] [string[]]$Steps)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class W {
  public delegate bool P(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(P p, IntPtr l);
  [DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(IntPtr h, out int pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  public struct R { public int L, T, Rt, B; }
  public static IntPtr Find(int pid) { IntPtr f = IntPtr.Zero; EnumWindows((h, l) => { int p; GetWindowThreadProcessId(h, out p); if (p == pid && IsWindowVisible(h)) { f = h; return false; } return true; }, IntPtr.Zero); return f; }
}
'@
[void][W]::SetProcessDpiAwarenessContext([IntPtr]-4)
$h = [W]::Find($ProcessId); if ($h -eq [IntPtr]::Zero) { 'NO WINDOW'; exit 2 }
$root = [Windows.Automation.AutomationElement]::FromHandle($h); $any = [Windows.Automation.Condition]::TrueCondition
function All { $root.FindAll('Descendants', $any) }
foreach ($s in $Steps) {
  $k, $v = $s -split ':', 2
  switch ($k) {
    'wait' { Start-Sleep -Milliseconds $v }
    'size' { $r = New-Object W+R; [void][W]::GetWindowRect($h, [ref]$r); "$($r.Rt - $r.L)x$($r.B - $r.T)" }
    'tree' { $n = if ($v) { [int]$v } else { 60 }; All | Select-Object -First $n | ForEach-Object { "$($_.Current.ControlType.ProgrammaticName.Split('.')[1]) | $($_.Current.Name)".Substring(0, [Math]::Min(120, "$($_.Current.ControlType.ProgrammaticName.Split('.')[1]) | $($_.Current.Name)".Length)) } }
    'press' {
      for ($try = 0; $try -lt 12; $try++) { $e = All | Where-Object { $_.Current.Name -like "$v*" } | Select-Object -First 1; if ($e) { break }; Start-Sleep -Milliseconds 300 }
      if (-not $e) { "NOT FOUND $v"; continue }
      $done = $false
      foreach ($p in $e.GetSupportedPatterns()) { $x = $e.GetCurrentPattern($p); switch -Wildcard ($p.ProgrammaticName) { 'Invoke*' { $x.Invoke(); $done = $true } 'Toggle*' { $x.Toggle(); $done = $true } 'SelectionItem*' { $x.Select(); $done = $true } }; if ($done) { break } }
      if (-not $done) { "NO ACTION on $v" }
    }
    'type' { $e = All | Where-Object { $_.Current.ControlType -eq [Windows.Automation.ControlType]::Edit } | Select-Object -First 1; try { $e.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).SetValue($v) } catch { "TYPE FAILED $($_.Exception.Message)" } }
    'shot' {
      $r = New-Object W+R; [void][W]::GetWindowRect($h, [ref]$r); $b = New-Object Drawing.Bitmap ($r.Rt - $r.L), ($r.B - $r.T); $g = [Drawing.Graphics]::FromImage($b); $dc = $g.GetHdc()
      [void][W]::PrintWindow($h, $dc, 2); $g.ReleaseHdc($dc); $b.Save($v); $g.Dispose(); $b.Dispose()
    }
  }
}
