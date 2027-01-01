# Runs the installer like a person would: reads its window, presses Install or Update, and says how it ended.
param([Parameter(Mandatory)][string]$Setup, [string]$Picture)
$ErrorActionPreference = 'Stop'
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class SetupWindow {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr h, int id);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint c);
  [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  static IntPtr Find() { return FindWindowW("WinLoafSetup", "WinLoaf Notch"); }
  static string Text(IntPtr h) { var s = new StringBuilder(900); GetWindowTextW(h, s, 900); return s.ToString().Trim(); }
  public static bool Has(int id) { var h = Find(); return h != IntPtr.Zero && GetDlgItem(h, id) != IntPtr.Zero; }
  public static string Part(int id) { var h = Find(); return h == IntPtr.Zero ? "" : Text(GetDlgItem(h, id)); }
  public static void Press(int id) { PostMessageW(GetDlgItem(Find(), id), 0xF5, IntPtr.Zero, IntPtr.Zero); }
  public static string All() { var o = ""; for (var c = GetWindow(Find(), 5); c != IntPtr.Zero; c = GetWindow(c, 2)) o += "  " + Text(c) + "\n"; return o; }
}
'@
$program = Start-Process $Setup -PassThru
for ($i = 0; $i -lt 100 -and -not [SetupWindow]::Has(1); $i++) { Start-Sleep -Milliseconds 100 }
[SetupWindow]::All()
[SetupWindow]::Press(1)
$clock = [Diagnostics.Stopwatch]::StartNew(); $last = ''; $result = ''
while ($clock.Elapsed.TotalMinutes -lt 6 -and -not $program.HasExited) {
    Start-Sleep -Milliseconds 100
    $now = "$([SetupWindow]::Part(1000)) | $([SetupWindow]::Part(1001))"
    if ($now -ne $last -and $now -ne ' | ') { '{0,6:N1} s  {1}' -f $clock.Elapsed.TotalSeconds, $now; $last = $now }
    # The result has a button to close it. The question before it has one to install as well.
    if ([SetupWindow]::Has(2) -and -not [SetupWindow]::Has(1) -and -not $result) {
        $result = [SetupWindow]::Part(1000)
        if ($Picture) {
            Start-Sleep 12
            Add-Type -AssemblyName System.Windows.Forms, System.Drawing
            $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
            $image = New-Object System.Drawing.Bitmap $b.Width, $b.Height
            [System.Drawing.Graphics]::FromImage($image).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
            $image.Save($Picture)
        }
        [SetupWindow]::Press(2)
    }
}
"result: $result"
"running: $((Get-Process seelen-ui, slu-service, winloaf-helper -ErrorAction SilentlyContinue).Name -join ', ')"
if ($result -ne 'The notch is ready') { exit 1 }
