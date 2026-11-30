using Microsoft.UI.Xaml;

namespace Sample;

public partial class App : Application
{
    private Window? window;

    public App()
    {
        Check.Tests.Guard();
        InitializeComponent();
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        window = new MainWindow();
        window.Activate();
    }
}
