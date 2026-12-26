using Microsoft.UI.Xaml;

namespace Tonus.App;

public partial class App : Application
{
    private Window? _window;

    public App()
    {
        InitializeComponent();
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        var cliArgs = Environment.GetCommandLineArgs();
        _window = new MainWindow(cliArgs);
        _window.Activate();
    }
}
