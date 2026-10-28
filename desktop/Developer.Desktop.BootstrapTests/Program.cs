using System.Text;
using Developer.Desktop;

var outputChannel = Path.Combine(AppContext.BaseDirectory, "channel.json");
var tempRoot = Path.Combine(Path.GetTempPath(), "developer-desktop-bootstrap-" + Guid.NewGuid().ToString("N"));
var install = Path.Combine(tempRoot, "install.json");
Directory.CreateDirectory(tempRoot);

try
{
    var bom = new UTF8Encoding(encoderShouldEmitUTF8Identifier: true);
    File.WriteAllText(
        outputChannel,
        """
        {
          "state_root": "DeveloperBootstrapTest",
          "slug": "desktop-test",
          "preferred_port": 59999,
          "display_name": "Developer Bootstrap Test"
        }
        """,
        bom);
    File.WriteAllText(
        install,
        """
        {
          "state_version": 2,
          "instance": "desktop-test",
          "slug": "desktop-test",
          "listen": "127.0.0.1:59999"
        }
        """,
        bom);

    var channel = ChannelConfiguration.Load();
    var configuration = DesktopConfiguration.Load(["--config-dir", tempRoot]);

    if (channel.Slug != "desktop-test")
        throw new InvalidOperationException($"Unexpected channel slug {channel.Slug}.");
    if (configuration.Slug != "desktop-test")
        throw new InvalidOperationException($"Unexpected instance slug {configuration.Slug}.");
    if (configuration.Listen != "127.0.0.1:59999")
        throw new InvalidOperationException($"Unexpected listen address {configuration.Listen}.");

    Console.WriteLine("BOOTSTRAP_BOM_JSON=PASS");
}
finally
{
    try { File.Delete(outputChannel); } catch { }
    try { Directory.Delete(tempRoot, recursive: true); } catch { }
}
