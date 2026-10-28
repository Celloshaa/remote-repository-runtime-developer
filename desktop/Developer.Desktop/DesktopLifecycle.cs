using System;
using System.Diagnostics;
using System.IO;

namespace Developer.Desktop;

/// <summary>
/// Owns the visible Desktop -> Agent lifecycle invariant.
/// Closing the Desktop must not leave this package's Agent running invisibly.
/// </summary>
internal static class DesktopLifecycle
{
    public static void ShutdownOwnedAgent()
    {
        string expectedExecutable = Path.GetFullPath(
            Path.Combine(AppContext.BaseDirectory, "repository-runner.exe"));

        foreach (Process process in Process.GetProcessesByName("repository-runner"))
        {
            using (process)
            {
                try
                {
                    string? executable = process.MainModule?.FileName;
                    if (string.IsNullOrWhiteSpace(executable))
                    {
                        continue;
                    }

                    if (!StringComparer.OrdinalIgnoreCase.Equals(
                            Path.GetFullPath(executable),
                            expectedExecutable))
                    {
                        continue;
                    }

                    process.Kill();
                    process.WaitForExit(3000);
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
