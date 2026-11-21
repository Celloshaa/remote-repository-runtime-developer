using System.Diagnostics;

namespace Developer.Desktop;

/// <summary>
/// Owns the visible Developer -> internal Runner lifecycle invariant.
/// Only the exact resolver-authorized core.runner process may be normalized or terminated.
/// </summary>
internal static class DesktopLifecycle
{
    public static void ShutdownOwnedAgent(DesktopConfiguration configuration)
    {
        var expectedExecutable = Path.GetFullPath(configuration.RunnerExecutable);
        var processName = Path.GetFileNameWithoutExtension(expectedExecutable);
        if (string.IsNullOrWhiteSpace(processName))
            throw new InvalidOperationException("Developer core.runner has no process identity.");

        foreach (var process in Process.GetProcessesByName(processName))
        {
            using (process)
            {
                try
                {
                    var executable = process.MainModule?.FileName;
                    if (string.IsNullOrWhiteSpace(executable))
                        continue;
                    if (!StringComparer.OrdinalIgnoreCase.Equals(
                            Path.GetFullPath(executable),
                            expectedExecutable))
                    {
                        continue;
                    }

                    process.Kill(entireProcessTree: true);
                    process.WaitForExit();
                }
                catch (InvalidOperationException)
                {
                    // Process exited between enumeration and inspection.
                }
                catch (System.ComponentModel.Win32Exception)
                {
                    // A process we do not own or cannot inspect is never terminated.
                }
            }
        }
    }
}
